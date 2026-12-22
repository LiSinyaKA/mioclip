//! Runtime-facing action compilation.
//!
//! The typed model describes what an extension wants to do. This module turns
//! that description into something ready to run: regexes compiled, key combos
//! translated, flags resolved. Everything that can fail on malformed input
//! fails *here*, at load time, so a click never has to.
//!
//! `mioclip-exec` consumes the result. The split is deliberate — this crate
//! stays free of Windows, which is what keeps the whole matching and
//! translation layer testable without one.

use crate::keycombo::{self, KeyComboError, KeyStep};
use crate::matching::{Matcher, MatcherError};
use crate::model::{Action, ActionKind, Extension, ScriptSource, Step};
use crate::url::UrlFlags;

/// An action ready for the matching stage and for execution.
#[derive(Debug, Clone)]
pub struct CompiledAction {
    pub title: String,
    /// Passed to scripts so one script can serve several buttons.
    pub identifier: Option<String>,
    /// Unparsed icon DSL. The bar resolves it; keeping the string means an
    /// unsupported icon costs a placeholder, not the whole action.
    pub icon: Option<String>,
    pub matcher: Matcher,
    pub kind: CompiledKind,
    pub before: Option<Step>,
    pub after: Option<Step>,
    pub stay_visible: bool,
    pub capture_html: bool,
    pub restore_pasteboard: bool,
    pub from_option: Option<String>,
    pub icon_field: Option<String>,
    pub title_field: Option<String>,
    pub submenu_option: Option<String>,
    pub auto_unwrap: bool,
    /// Optional submenu attached alongside a primary action (opened via right-click).
    pub submenu: Vec<CompiledAction>,
    /// The package directory the action's config came from. Script *file*
    /// references resolve against it at run time; `None` for built-ins, whose
    /// scripts are mioclip's own.
    pub base: Option<std::path::PathBuf>,
}

impl CompiledAction {
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            identifier: None,
            icon: None,
            matcher: Matcher::never(),
            kind: CompiledKind::Display,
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
        }
    }
}

/// Executable action kinds currently supported by the runtime.
#[derive(Debug, Clone)]
pub enum CompiledKind {
    Url {
        template: String,
        /// `verbatim` is always false here: it depends on whether the user held
        /// Alt at click time, which the executor fills in.
        flags: UrlFlags,
    },
    Builtin {
        command: String,
    },
    Keys {
        steps: Vec<KeyStep>,
    },
    Shell {
        source: ScriptSource,
        interpreter: Option<String>,
        stdin: Option<String>,
    },
    JavaScript {
        source: ScriptSource,
    },
    Module {
        source: ScriptSource,
    },
    Display,
    Submenu {
        items: Vec<CompiledAction>,
    },
    Separator,
    Unsupported {
        kind: &'static str,
        reason: &'static str,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum CompileError {
    #[error("action {title:?}: {source}")]
    Matcher {
        title: String,
        #[source]
        source: MatcherError,
    },
    #[error("action {title:?}: {source}")]
    KeyCombo {
        title: String,
        #[source]
        source: KeyComboError,
    },
}

/// Compiled actions, plus everything we had to compromise on to get them.
#[derive(Debug)]
pub struct Compiled {
    pub actions: Vec<CompiledAction>,
    pub warnings: Vec<String>,
}

/// Compile every action, preserving order and title.
///
/// For packages use [`compile_extension_in`], so `script file` references can
/// be resolved against the package root at run time.
pub fn compile_extension(extension: &Extension) -> Result<Compiled, CompileError> {
    compile_extension_in(extension, None)
}

/// [`compile_extension`], anchored at a package directory.
pub fn compile_extension_in(
    extension: &Extension,
    base: Option<&std::path::Path>,
) -> Result<Compiled, CompileError> {
    let mut actions = Vec::with_capacity(extension.actions.len());
    let mut warnings = Vec::new();
    for action in &extension.actions {
        if !action.is_supported_on_current_os() {
            continue;
        }
        let (compiled, mut w) = compile_action_in(action, base)?;
        warnings.append(&mut w);
        if matches!(&compiled.kind, CompiledKind::Submenu { items } if items.is_empty())
            && compiled.submenu_option.is_none()
        {
            continue;
        }
        actions.push(compiled);
    }
    Ok(Compiled { actions, warnings })
}

pub fn compile_action(action: &Action) -> Result<(CompiledAction, Vec<String>), CompileError> {
    compile_action_in(action, None)
}

fn compile_action_in(
    action: &Action,
    base: Option<&std::path::Path>,
) -> Result<(CompiledAction, Vec<String>), CompileError> {
    let title = action
        .title
        .clone()
        .unwrap_or_else(|| default_title(&action.kind));
    let matcher = Matcher::from_action(action).map_err(|source| CompileError::Matcher {
        title: title.clone(),
        source,
    })?;

    let mut warnings = Vec::new();
    let kind = match &action.kind {
        ActionKind::Url {
            url,
            clean_query,
            spaces_as_plus,
        } => CompiledKind::Url {
            template: url.clone(),
            flags: UrlFlags {
                clean_query: *clean_query,
                spaces_as_plus: *spaces_as_plus,
                verbatim: false,
            },
        },
        ActionKind::Builtin { command } => CompiledKind::Builtin {
            command: command.clone(),
        },
        ActionKind::KeyCombo { combos } => {
            let (steps, mut w) =
                keycombo::compile(combos).map_err(|source| CompileError::KeyCombo {
                    title: title.clone(),
                    source,
                })?;
            warnings.append(&mut w);
            CompiledKind::Keys { steps }
        }
        ActionKind::Shell {
            source,
            interpreter,
            stdin,
        } => CompiledKind::Shell {
            source: source.clone(),
            interpreter: interpreter.clone(),
            stdin: stdin.clone(),
        },
        ActionKind::JavaScript { source } => CompiledKind::JavaScript {
            source: source.clone(),
        },
        ActionKind::Module { source } => CompiledKind::Module {
            source: source.clone(),
        },
        ActionKind::Display => CompiledKind::Display,
        ActionKind::Separator => CompiledKind::Separator,
        ActionKind::Submenu { items } => CompiledKind::Submenu {
            items: compile_submenu_items(items, base, &mut warnings)?,
        },
        ActionKind::Unsupported { kind, reason } => CompiledKind::Unsupported { kind, reason },
    };

    let compiled_submenu = if action.submenu.is_empty() {
        Vec::new()
    } else {
        compile_submenu_items(&action.submenu, base, &mut warnings)?
    };

    Ok((
        CompiledAction {
            title,
            identifier: action.identifier.clone(),
            icon: action.icon.clone(),
            matcher,
            kind,
            before: action.before,
            after: action.after,
            stay_visible: action.stay_visible,
            capture_html: action.capture_html,
            restore_pasteboard: action.restore_pasteboard,
            from_option: action.from_option.clone(),
            icon_field: action.icon_field.clone(),
            title_field: action.title_field.clone(),
            submenu_option: action.submenu_option.clone(),
            auto_unwrap: action.auto_unwrap,
            submenu: compiled_submenu,
            base: base.map(std::path::Path::to_path_buf),
        },
        warnings,
    ))
}

fn compile_submenu_items(
    items: &[Action],
    base: Option<&std::path::Path>,
    warnings: &mut Vec<String>,
) -> Result<Vec<CompiledAction>, CompileError> {
    let mut compiled_items = Vec::with_capacity(items.len());
    for child in items {
        if !child.is_supported_on_current_os() {
            continue;
        }
        let (c, mut cw) = compile_action_in(child, base)?;
        warnings.append(&mut cw);
        if matches!(&c.kind, CompiledKind::Submenu { items } if items.is_empty())
            && c.submenu_option.is_none()
        {
            continue;
        }
        if matches!(c.kind, CompiledKind::Separator) {
            if !compiled_items.is_empty()
                && !matches!(
                    compiled_items.last().map(|a: &CompiledAction| &a.kind),
                    Some(CompiledKind::Separator)
                )
            {
                compiled_items.push(c);
            }
        } else {
            compiled_items.push(c);
        }
    }
    while matches!(
        compiled_items.last().map(|a| &a.kind),
        Some(CompiledKind::Separator)
    ) {
        compiled_items.pop();
    }
    Ok(compiled_items)
}

fn default_title(kind: &ActionKind) -> String {
    match kind {
        ActionKind::Url { .. } => "Open URL".into(),
        ActionKind::Builtin { command } => command.clone(),
        ActionKind::KeyCombo { .. } => "Key action".into(),
        ActionKind::Shell { .. } => "Shell script".into(),
        ActionKind::JavaScript { .. } => "JavaScript".into(),
        ActionKind::Module { .. } => "Extension action".into(),
        ActionKind::Display => "Info".into(),
        ActionKind::Submenu { .. } => "Submenu".into(),
        ActionKind::Separator => String::new(),
        ActionKind::Unsupported { kind, .. } => (*kind).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn extension(value: serde_json::Value) -> Extension {
        crate::model::Extension::from_value(&value)
            .unwrap()
            .extension
    }

    fn compile(value: serde_json::Value) -> Compiled {
        compile_extension(&extension(value)).unwrap()
    }

    #[test]
    fn compiles_an_extension_in_declared_order() {
        let compiled = compile(json!({
            "name": "Tools",
            "actions": [
                { "title": "Search", "url": "https://example.com/?q=***" },
                { "title": "Copy", "command": "copy" }
            ]
        }));
        assert_eq!(compiled.actions.len(), 2);
        assert_eq!(compiled.actions[0].title, "Search");
        assert_eq!(compiled.actions[1].title, "Copy");
    }

    #[test]
    fn missing_title_gets_a_kind_specific_default() {
        let compiled = compile(json!({ "name": "Tools", "url": "https://example.com" }));
        assert_eq!(compiled.actions[0].title, "Open URL");
    }

    #[test]
    fn regex_compile_errors_name_the_action() {
        let ext = extension(json!({
            "name": "Broken",
            "title": "Broken regex",
            "url": "https://example.com",
            "regex": "(unclosed"
        }));
        let error = compile_extension(&ext).unwrap_err();
        assert!(error.to_string().contains("Broken regex"));
    }

    #[test]
    fn module_and_unsupported_kinds_are_retained() {
        let compiled = compile(json!({
            "name": "Mixed",
            "actions": [
                { "title": "Module", "module": "a.js" },
                { "title": "Old", "applescript": "say hi" }
            ]
        }));
        assert!(matches!(
            compiled.actions[0].kind,
            CompiledKind::Module { .. }
        ));
        assert!(matches!(
            compiled.actions[1].kind,
            CompiledKind::Unsupported { .. }
        ));
    }

    /// Key combos are translated at load time for the same reason regexes are:
    /// a config error must surface before the user has clicked anything.
    #[test]
    fn key_combos_are_translated_up_front() {
        let compiled = compile(json!({
            "name": "Bold", "title": "Bold", "key combo": "command b"
        }));
        assert!(matches!(
            &compiled.actions[0].kind,
            CompiledKind::Keys { steps } if steps.len() == 1
        ));
    }

    #[test]
    fn a_broken_key_combo_names_the_action() {
        let ext = extension(json!({
            "name": "Broken", "title": "Bad chord", "key combo": "hyper b"
        }));
        let error = compile_extension(&ext).unwrap_err();
        assert!(error.to_string().contains("Bad chord"));
    }

    #[test]
    fn translation_warnings_reach_the_caller() {
        let compiled = compile(json!({
            "name": "Odd", "key combo": "command control x"
        }));
        assert_eq!(
            compiled.warnings.len(),
            if cfg!(target_os = "macos") { 0 } else { 1 }
        );
    }

    #[test]
    fn url_flags_are_carried_across() {
        let compiled = compile(json!({
            "name": "Amazon",
            "url": "https://x/?k=***",
            "spaces as plus": true,
            "clean query": true
        }));
        assert!(matches!(
            &compiled.actions[0].kind,
            CompiledKind::Url { flags, .. }
                if flags.spaces_as_plus && flags.clean_query && !flags.verbatim
        ));
    }

    #[test]
    fn execution_metadata_survives_compilation() {
        let compiled = compile(json!({
            "name": "Swap",
            "title": "Swap",
            "identifier": "swap",
            "icon": "text:S",
            "before": "copy",
            "after": "paste-result",
            "restore pasteboard": true,
            "stay visible": true,
            "shell script": "echo hi"
        }));
        let action = &compiled.actions[0];
        assert_eq!(action.identifier.as_deref(), Some("swap"));
        assert_eq!(action.icon.as_deref(), Some("text:S"));
        assert_eq!(action.before, Some(Step::Copy));
        assert_eq!(action.after, Some(Step::PasteResult));
        assert!(action.restore_pasteboard);
        assert!(action.stay_visible);
    }

    #[test]
    fn compiles_submenu_and_cleans_redundant_separators() {
        let compiled = compile_extension_in(
            &extension(json!({
                "name": "MD",
                "submenu": [
                    { "separator": true },
                    { "title": "Bold", "key combo": "ctrl b" },
                    { "separator": true },
                    { "separator": true },
                    { "title": "Italic", "key combo": "ctrl i" },
                    { "separator": true }
                ]
            })),
            Some(std::path::Path::new("C:\\ext\\md")),
        )
        .unwrap();
        assert_eq!(compiled.actions.len(), 1);
        let CompiledKind::Submenu { items } = &compiled.actions[0].kind else {
            panic!("expected compiled submenu");
        };
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "Bold");
        assert_eq!(
            items[0].base.as_deref(),
            Some(std::path::Path::new("C:\\ext\\md"))
        );
        assert!(matches!(items[1].kind, CompiledKind::Separator));
        assert_eq!(items[2].title, "Italic");
    }

    #[test]
    fn filters_actions_and_submenu_items_by_platform_and_cleans_separators() {
        let (current_os, other_os) = if cfg!(target_os = "windows") {
            ("windows", "macos")
        } else if cfg!(target_os = "linux") {
            ("linux", "macos")
        } else {
            ("macos", "windows")
        };

        let compiled = compile(json!({
            "name": "Cross",
            "actions": [
                { "title": "OtherTop", "url": "https://other.example", "platforms": [other_os] },
                {
                    "title": "Menu",
                    "submenu": [
                        { "title": "OtherSub1", "url": "https://a.example", "platforms": [other_os] },
                        { "separator": true },
                        { "title": "CurrentSub", "url": "https://b.example", "platforms": [current_os] },
                        { "separator": true },
                        { "title": "OtherSub2", "url": "https://c.example", "platforms": [other_os] },
                        {
                            "title": "EmptyNested",
                            "submenu": [
                                { "title": "NestedOther", "url": "https://d.example", "platforms": [other_os] }
                            ]
                        }
                    ]
                }
            ]
        }));

        assert_eq!(compiled.actions.len(), 1);
        let CompiledKind::Submenu { items } = &compiled.actions[0].kind else {
            panic!("expected submenu");
        };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "CurrentSub");
    }
}
