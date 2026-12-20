//! Running an action.
//!
//! The stage after matching: the bar decided *which* buttons to show and the
//! user clicked one, and this crate makes something happen. It is the only
//! layer allowed to touch the world — clipboard, keyboard, shell — which is why
//! it is separate from `mioclip-ext`, where everything stays a pure function of
//! its inputs.
//!
//! ## Threading
//!
//! Never call [`run`] on the UI thread. `restore pasteboard` sleeps, a paste
//! has to wait for the target app, and a script host will wait on a subprocess.
//! Anything the UI must do comes back as an [`Effect`] to be posted to the
//! event loop.

pub mod builtin;
pub mod http;
pub mod javascript;
pub mod module_rt;
pub mod shell;
pub mod steps;

#[cfg(windows)]
mod open;
#[cfg(windows)]
mod send;

use std::collections::{HashMap, HashSet};

use mioclip_ext::keycombo::Modifiers;
use mioclip_ext::model::Step;
use mioclip_ext::runtime::{CompiledAction, CompiledKind};
use mioclip_ext::url;

pub use builtin::Builtin;
#[cfg(windows)]
pub use open::{dir_in_default_manager as open_dir_in_default_manager, url as open_url};
#[cfg(windows)]
pub use send::current_modifiers;

/// Everything about the click that invoked an action.
#[derive(Debug, Clone, Copy)]
pub struct Invocation<'a> {
    /// The selection in full, before any narrowing.
    pub full_text: &'a str,
    /// What the action acts on: narrowed by `requirements`, then cut down to
    /// the `regex` match. Usually, but not always, a substring of `full_text`
    /// — a `url` requirement can add a scheme that was never selected.
    pub matched: &'a str,
    /// Optional HTML fragment captured from Windows `CF_HTML`.
    pub html: Option<&'a str>,
    /// Optional Markdown converted from `html`.
    pub markdown: Option<&'a str>,
    /// Resolved option values, by identifier.
    pub options: &'a HashMap<String, String>,
    /// Option identifiers whose declared config type is `boolean`.
    /// When `Some`, only these identifiers coerce `"0"` / `"1"` to JS booleans;
    /// numeric string/multiple options stay strings.
    pub boolean_options: Option<&'a HashSet<String>>,
    /// Option identifiers whose declared config type is `number` / `integer`.
    /// When `Some`, finite numeric strings are coerced to JS numbers.
    pub number_options: Option<&'a HashSet<String>>,
    /// List item object injected for actions expanded via `from option` (`mioclip.item`).
    pub item: Option<&'a serde_json::Value>,
    /// Modifier keys held when the button was clicked.
    pub modifiers: Modifiers,
    /// Whether the source app can accept a paste. Governs whether
    /// `paste-result` pastes or falls back to copying.
    pub can_paste: bool,
    /// Whether the source app can accept a cut.
    pub can_cut: bool,
    /// Human-readable foreground app name (e.g. `"chrome"` / `"Notepad"`).
    pub app_name: &'a str,
    /// Foreground process the selection came from, lowercased basename
    /// (`"chrome.exe"`). PopClip calls the equivalent the bundle identifier;
    /// scripts receive it as an environment variable.
    pub process: &'a str,
    /// Rule-configured copy shortcut used by `before/after: copy` steps.
    pub copy_shortcut: mioclip_core::manifest::CopyShortcut,
    /// Rule-configured paste shortcut used by `paste`, `paste-plain`, `paste-result`, and JS `mioclip.paste()`.
    pub paste_shortcut: mioclip_core::manifest::PasteShortcut,
    /// Rule-configured paste settling wait before restoring the clipboard (`None` uses default 150ms).
    pub paste_settle_ms: Option<u32>,
}

/// One clickable entry returned by JavaScript `mioclip.showMenu(items)`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MenuItem {
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub value: String,
    /// `"copy"` (default), `"paste"`, `"url"`, or `"show"`.
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub separator: bool,
}

/// What the UI must do once the action has run.
///
/// Everything needing a window ends up here, because [`run`] is on a worker
/// thread and Slint objects belong to the event loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Show the result. `pastable` means the window may offer click-to-paste.
    ShowResult {
        text: String,
        pastable: bool,
        large: bool,
        preview: bool,
    },
    /// Replace the toolbar with a dynamic submenu of clickable items.
    ShowMenu {
        items: Vec<MenuItem>,
    },
    /// A tick or a cross.
    ShowStatus {
        ok: bool,
    },
    /// Open the extension's settings dialog.
    ShowSettings,
    /// Show the bar again for the same selection.
    Reappear,
}

#[derive(Default)]
struct PerformOutcome {
    text: Option<String>,
    explicit_show: bool,
    show_large: bool,
    show_preview: bool,
    show_settings: bool,
    failure_status: bool,
    menu_items: Option<Vec<MenuItem>>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ExecError {
    #[error("unknown built-in command {0:?}")]
    UnknownBuiltin(String),
    #[error("{kind} actions cannot run on Windows: {reason}")]
    Unsupported {
        kind: &'static str,
        reason: &'static str,
    },
    #[error("{0} actions are not implemented yet")]
    NotImplemented(&'static str),
    #[error("the {step:?} step needs a result, but the action produced none")]
    NoResult { step: Step },
    #[error("nothing would open {0:?}")]
    OpenFailed(String),
    #[error("could not put text on the clipboard")]
    ClipboardWrite,
    #[error("could not start {program:?}: {detail}")]
    Spawn { program: String, detail: String },
    #[error("a script file was named but the action has no package directory")]
    MissingBase,
    #[error("script file {name:?} is missing from the package")]
    MissingScript { name: String },
    #[error("script path {0:?} was rejected (forbidden traversal or absolute path)")]
    InvalidScriptPath(String),
    #[error("the script exited with status {code}{}", .detail.as_ref().map(|d| format!(": {d}")).unwrap_or_default())]
    ScriptStatus { code: i32, detail: Option<String> },
    #[error("the script did not finish within its timeout")]
    ScriptTimeout,
    #[error("JavaScript error: {0}")]
    JavaScript(String),
    #[error("{0}")]
    Io(String),
}

/// Run an action: `before` step, the action itself, `after` step.
///
/// A failure part-way through stops the rest. Half of a `copy` → run →
/// `paste-result` sequence is worse than none of it: the user would be left
/// with a clipboard they did not ask for and no idea why.
pub fn run(action: &CompiledAction, inv: &Invocation<'_>) -> Result<Effect, ExecError> {
    if let Some(step) = action.before {
        steps::before(step, inv)?;
    }
    let outcome = perform(action, inv)?;
    if outcome.show_settings {
        return Ok(Effect::ShowSettings);
    }
    if outcome.failure_status {
        return Ok(Effect::ShowStatus { ok: false });
    }
    if let Some(items) = outcome.menu_items
        && !items.is_empty()
    {
        return Ok(Effect::ShowMenu { items });
    }
    match action.after {
        Some(step) => steps::after(step, outcome.text.as_deref(), inv, action.restore_pasteboard),
        None if outcome.explicit_show => {
            Ok(outcome.text.map_or(Effect::None, |text| Effect::ShowResult {
                text,
                pastable: outcome.show_preview && inv.can_paste,
                large: outcome.show_large,
                preview: outcome.show_preview,
            }))
        }
        None => Ok(Effect::None),
    }
}

/// Executes a single item selected from a dynamic `mioclip.showMenu(...)` submenu.
pub fn run_menu_item(item: &MenuItem, inv: &Invocation<'_>) -> Result<Effect, ExecError> {
    match item.action.trim().to_ascii_lowercase().as_str() {
        "paste" => steps::after(Step::PasteResult, Some(&item.value), inv, true),
        "url" => {
            open::url(&item.value)?;
            Ok(Effect::None)
        }
        "show" => Ok(Effect::ShowResult {
            text: item.value.clone(),
            pastable: inv.can_paste,
            large: false,
            preview: false,
        }),
        _ => steps::after(Step::CopyResult, Some(&item.value), inv, false),
    }
}

/// The action itself.
fn perform(action: &CompiledAction, inv: &Invocation<'_>) -> Result<PerformOutcome, ExecError> {
    match &action.kind {
        CompiledKind::Url { template, flags } => {
            // Holding Alt asks for an exact-phrase search; the config
            // cannot know, so it is filled in here.
            let flags = url::UrlFlags {
                verbatim: inv.modifiers.alt,
                ..*flags
            };
            let target = url::expand(template, inv.matched, inv.options, flags);
            open::url(&target)?;
            Ok(PerformOutcome::default())
        }

        CompiledKind::Keys { steps } => {
            let unresolved = send::play(steps);
            if unresolved > 0 {
                tracing::warn!(
                    unresolved,
                    "some chords have no key on the active keyboard layout"
                );
            }
            Ok(PerformOutcome::default())
        }

        CompiledKind::Builtin { command } => Ok(PerformOutcome {
            text: run_builtin(builtin::parse(command)?, inv)?,
            ..Default::default()
        }),

        // A label. Several official extensions exist only to compute and show
        // a value, so this is a legitimate action, not a stub.
        CompiledKind::Display | CompiledKind::Submenu { .. } | CompiledKind::Separator => {
            Ok(PerformOutcome::default())
        }

        CompiledKind::Shell {
            source,
            interpreter,
            stdin,
        } => Ok(PerformOutcome {
            text: shell::run(
                source,
                interpreter.as_deref(),
                stdin.as_deref(),
                action.base.as_deref(),
                action.identifier.as_deref(),
                inv,
            )?,
            ..Default::default()
        }),

        CompiledKind::JavaScript { source } => {
            let out = javascript::run_outcome(
                source,
                action.base.as_deref(),
                action.identifier.as_deref(),
                inv,
            )?;
            Ok(PerformOutcome {
                text: out.text,
                explicit_show: out.explicit_show,
                show_large: out.show_large,
                show_preview: out.show_preview,
                show_settings: out.show_settings,
                failure_status: out.failure_status,
                menu_items: out.menu_items,
            })
        }
        CompiledKind::Module { source } => {
            match module_rt::execute_module_action(
                source,
                action.base.as_deref(),
                &[0],
                action.after,
                action.restore_pasteboard,
                None,
                inv,
            )? {
                Effect::ShowResult {
                    text,
                    large,
                    preview,
                    ..
                } => Ok(PerformOutcome {
                    text: Some(text),
                    explicit_show: true,
                    show_large: large,
                    show_preview: preview,
                    ..Default::default()
                }),
                Effect::ShowMenu { items } => Ok(PerformOutcome {
                    menu_items: Some(items),
                    ..Default::default()
                }),
                Effect::ShowSettings => Ok(PerformOutcome {
                    show_settings: true,
                    ..Default::default()
                }),
                Effect::ShowStatus { ok: false } => Ok(PerformOutcome {
                    failure_status: true,
                    ..Default::default()
                }),
                _ => Ok(PerformOutcome::default()),
            }
        }

        CompiledKind::Unsupported { kind, reason } => Err(ExecError::Unsupported { kind, reason }),
    }
}

fn run_builtin(command: Builtin, inv: &Invocation<'_>) -> Result<Option<String>, ExecError> {
    if let Some(text) = command.transform(inv.matched) {
        return Ok(Some(text));
    }
    match command {
        Builtin::Copy => {
            if !mioclip_core::capture::clipboard::write_text(inv.matched) {
                return Err(ExecError::ClipboardWrite);
            }
        }
        Builtin::Cut => steps::before(Step::Cut, inv)?,
        Builtin::Paste => steps::before(Step::Paste, inv)?,
        Builtin::Open => open::url(inv.matched)?,
        Builtin::Mail => open::url(&format!("mailto:{}", inv.matched.trim()))?,
        // Every remaining variant is a transform, handled above.
        other => unreachable!("{other:?} is a transform"),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command is either a transform or handled by `run_builtin`; the
    /// `unreachable!` there depends on it, so make the split explicit.
    #[test]
    fn transforms_and_effects_partition_the_command_set() {
        for name in ["copy", "cut", "paste", "open", "mail"] {
            assert!(!Builtin::parse(name).unwrap().is_transform());
        }
        for name in ["upper", "lower", "title", "trim"] {
            let command = Builtin::parse(name).unwrap();
            assert!(command.is_transform());
            assert!(command.transform("x").is_some());
        }
    }

    #[test]
    fn an_unknown_command_names_itself() {
        assert_eq!(
            builtin::parse("frobnicate"),
            Err(ExecError::UnknownBuiltin("frobnicate".into()))
        );
    }

    #[test]
    fn javascript_show_text_emits_show_result_effect() {
        let options = HashMap::new();
        let action = CompiledAction {
            title: "Pinyin".into(),
            identifier: None,
            icon: None,
            matcher: mioclip_ext::Matcher::default(),
            kind: CompiledKind::JavaScript {
                source: mioclip_ext::ScriptSource::Inline("mioclip.showText('wén běn');".into()),
            },
            before: None,
            after: None,
            stay_visible: false,
            capture_html: false,
            restore_pasteboard: false,
            from_option: None,
            icon_field: None,
            title_field: None,
            submenu_option: None,
            auto_unwrap: true,
            submenu: Vec::new(),
            base: None,
        };
        let inv = Invocation {
            full_text: "文本",
            matched: "文本",
            html: None,
            markdown: None,
            options: &options,
            boolean_options: None,
            number_options: None,
            item: None,
            modifiers: Modifiers::default(),
            can_paste: false,
            can_cut: false,
            app_name: "notepad",
            process: "notepad.exe",
            copy_shortcut: Default::default(),
            paste_shortcut: Default::default(),
            paste_settle_ms: None,
        };
        let eff = run(&action, &inv).unwrap();
        assert_eq!(
            eff,
            Effect::ShowResult {
                text: "wén běn".into(),
                pastable: false,
                large: false,
                preview: false,
            }
        );
    }
}
