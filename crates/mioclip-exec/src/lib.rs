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
pub mod shell;
pub mod steps;

#[cfg(windows)]
mod open;
#[cfg(windows)]
mod send;

use std::collections::HashMap;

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
    /// Resolved option values, by identifier.
    pub options: &'a HashMap<String, String>,
    /// Modifier keys held when the button was clicked.
    pub modifiers: Modifiers,
    /// Whether the source app can accept a paste. Governs whether
    /// `paste-result` pastes or falls back to copying.
    pub can_paste: bool,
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
    },
    /// A tick or a cross.
    ShowStatus {
        ok: bool,
    },
    /// Show the bar again for the same selection.
    Reappear,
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
    let result = perform(action, inv)?;
    match action.after {
        Some(step) => steps::after(step, result.as_deref(), inv, action.restore_pasteboard),
        None => Ok(Effect::None),
    }
}

/// The action itself. `Some` is text for the `after` step to work with.
fn perform(action: &CompiledAction, inv: &Invocation<'_>) -> Result<Option<String>, ExecError> {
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
            Ok(None)
        }

        CompiledKind::Keys { steps } => {
            let unresolved = send::play(steps);
            if unresolved > 0 {
                tracing::warn!(
                    unresolved,
                    "some chords have no key on the active keyboard layout"
                );
            }
            Ok(None)
        }

        CompiledKind::Builtin { command } => run_builtin(builtin::parse(command)?, inv),

        // A label. Several official extensions exist only to compute and show
        // a value, so this is a legitimate action, not a stub.
        CompiledKind::Display => Ok(None),

        CompiledKind::Shell {
            source,
            interpreter,
            stdin,
        } => shell::run(
            source,
            interpreter.as_deref(),
            stdin.as_deref(),
            action.base.as_deref(),
            action.identifier.as_deref(),
            inv,
        ),

        CompiledKind::JavaScript { source } => javascript::run(
            source,
            action.base.as_deref(),
            action.identifier.as_deref(),
            inv,
        ),
        CompiledKind::Module { .. } => Err(ExecError::NotImplemented("JavaScript module")),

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
}
