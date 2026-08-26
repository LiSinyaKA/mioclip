//! Extension loading, JSON parsing, option flattening, and action list composition.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use flyclip_ext::registry::{self, ExtensionEntry};
use flyclip_ext::{CompiledAction, Extension, compile_extension_in};
use flyclip_ui::{BarEntry, Icon, named_icon};

use crate::settings::{self, Settings};

use super::types::{Offer, SEPARATOR_ID_PREFIX, entry_id, is_builtin, is_separator};

/// Where extensions live, for the log line at startup.
pub fn extensions_dir_display() -> String {
    settings::extensions_dir()
        .as_deref()
        .map(PathBuf::from)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<APPDATA not set>".into())
}

/// Recursively removes a file or directory, clearing read-only permissions if needed on Windows.
pub fn remove_path_recursive(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    if path.is_dir() {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(metadata) = std::fs::metadata(&p) {
                    let mut perms = metadata.permissions();
                    if perms.readonly() {
                        perms.set_readonly(false);
                        let _ = std::fs::set_permissions(&p, perms);
                    }
                }
                if p.is_dir() {
                    let _ = remove_path_recursive(&p);
                } else {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        std::fs::remove_dir(path)
    } else {
        if let Ok(metadata) = std::fs::metadata(path) {
            let mut perms = metadata.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
        std::fs::remove_file(path)
    }
}

/// The bar entry an action becomes.
pub fn entry_for(action: &CompiledAction, builtin: bool, custom_icon: Option<&str>) -> BarEntry {
    let icon = match custom_icon {
        Some(crate::settings::CUSTOM_ICON_TEXT) | Some(crate::settings::CUSTOM_ICON_NONE) => None,
        Some(name) if !name.trim().is_empty() => named_icon(name).or_else(|| {
            tracing::warn!(
                "custom icon '{}' not found for action '{}', falling back",
                name,
                action.title
            );
            guess_icon(action)
        }),
        _ => action
            .icon
            .as_deref()
            .and_then(named_icon)
            .or_else(|| guess_icon(action)),
    };
    BarEntry::action(action.title.clone(), icon, builtin)
}

/// Icons for actions that did not name one.
pub fn guess_icon(action: &CompiledAction) -> Option<Icon> {
    use flyclip_ext::runtime::CompiledKind;
    match &action.kind {
        CompiledKind::Builtin { command } => match command.as_str() {
            "copy" => Some(Icon::Copy),
            "paste" => Some(Icon::Paste),
            "mail" => Some(Icon::Mail),
            "open" => Some(Icon::ExternalLink),
            "upper" => Some(Icon::Upper),
            "lower" => Some(Icon::Lower),
            _ => None,
        },
        _ => None,
    }
}

/// Describe an extension for the list in the settings window.
pub fn describe_row(
    entry: &ExtensionEntry,
    kind: flyclip_ui::ExtensionKind,
    custom_icon: Option<String>,
    i18n: &flyclip_ui::I18n,
    is_zh: bool,
) -> flyclip_ui::ExtensionRow {
    if is_separator(entry) {
        return flyclip_ui::ExtensionRow {
            id: entry_id(entry),
            name: i18n.separator_title(),
            detail: i18n.separator_desc(),
            enabled: true,
            failed: false,
            kind: flyclip_ui::ExtensionKind::Separator,
            options: Vec::new(),
            actions: Vec::new(),
            custom_icon: None,
        };
    }

    let mut detail = match &entry.state {
        flyclip_ext::registry::ExtensionState::Failed => entry.error.clone().unwrap_or_else(|| {
            if is_zh {
                "无法加载".into()
            } else {
                "Failed to load".into()
            }
        }),
        _ => {
            if let Some(desc) = entry
                .extension
                .as_ref()
                .and_then(|ext| ext.description.as_ref())
                .filter(|d| !d.trim().is_empty())
            {
                desc.clone()
            } else if is_zh {
                format!("{} 个动作", entry.action_count)
            } else if entry.action_count == 1 {
                "1 action".into()
            } else {
                format!("{} actions", entry.action_count)
            }
        }
    };

    if !matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed)
        && !entry.warnings.is_empty()
    {
        if is_zh {
            detail.push_str(&format!(" · {} 条警告", entry.warnings.len()));
        } else if entry.warnings.len() == 1 {
            detail.push_str(" · 1 warning");
        } else {
            detail.push_str(&format!(" · {} warnings", entry.warnings.len()));
        }
    }

    let mut actions = action_infos(entry);
    if let Some(ci) = &custom_icon {
        for act in &mut actions {
            match ci.as_str() {
                crate::settings::CUSTOM_ICON_TEXT | crate::settings::CUSTOM_ICON_NONE => {
                    act.icon_name = None;
                }
                _ => {
                    act.icon_name = Some(ci.clone());
                }
            }
        }
    }

    flyclip_ui::ExtensionRow {
        id: entry_id(entry),
        name: entry.name.clone(),
        detail,
        enabled: entry.is_enabled(),
        failed: matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed),
        kind,
        options: option_fields(entry, &None),
        actions,
        custom_icon,
    }
}

pub fn action_infos(entry: &ExtensionEntry) -> Vec<flyclip_ui::ExtensionActionInfo> {
    use flyclip_ext::model::ActionKind;
    use flyclip_ext::requirement::Requirement;

    let Some(extension) = &entry.extension else {
        return Vec::new();
    };

    extension
        .actions
        .iter()
        .map(|action| {
            let icon_name = action.icon.clone().or_else(|| match &action.kind {
                ActionKind::Builtin { command } => match command.as_str() {
                    "copy" => Some("copy".into()),
                    "paste" => Some("paste".into()),
                    "mail" => Some("mail".into()),
                    "open" => Some("open".into()),
                    "upper" => Some("upper".into()),
                    "lower" => Some("lower".into()),
                    _ => None,
                },
                _ => None,
            });

            let is_paste = match &action.kind {
                ActionKind::Builtin { command } if command == "paste" => true,
                _ => action
                    .requirements
                    .specs()
                    .iter()
                    .any(|s| s.requirement == Requirement::Paste),
            };

            flyclip_ui::ExtensionActionInfo {
                title: action.title.clone().unwrap_or_else(|| entry.name.clone()),
                icon_name,
                is_paste,
            }
        })
        .collect()
}

/// The option controls an extension's panel shows, current values resolved
/// against what the user has set (falling back to declared defaults).
pub fn option_fields(
    entry: &ExtensionEntry,
    stored: &Option<&std::collections::HashMap<String, String>>,
) -> Vec<flyclip_ui::OptionField> {
    use flyclip_ext::model::OptionType;
    use flyclip_ui::OptionFieldKind;

    let Some(extension) = &entry.extension else {
        return Vec::new();
    };
    let stored = stored.map(|m| m as &std::collections::HashMap<String, String>);
    extension
        .options
        .iter()
        .filter_map(|def| {
            let current = stored
                .and_then(|m| m.get(&def.identifier))
                .cloned()
                .or_else(|| def.default_value.clone())
                .or_else(|| match &def.kind {
                    OptionType::Multiple { values, .. } => values.first().cloned(),
                    OptionType::Boolean => Some("0".to_string()),
                    _ => None,
                })
                .unwrap_or_default();
            let kind = match &def.kind {
                OptionType::Boolean => OptionFieldKind::Toggle,
                OptionType::Multiple { values, labels } => OptionFieldKind::Choice {
                    values: values.clone(),
                    labels: labels.clone(),
                },
                OptionType::String { multiline } => OptionFieldKind::Text {
                    multiline: *multiline,
                },
                OptionType::Secret => OptionFieldKind::Secret,
                OptionType::Heading => return None,
            };
            Some(flyclip_ui::OptionField {
                id: def.identifier.clone(),
                label: def.label.clone().unwrap_or_else(|| def.identifier.clone()),
                value: current,
                kind,
            })
        })
        .collect()
}

/// The flat options map the matcher and the URL tier see: every option of
/// every enabled extension, stored value or declared default.
pub fn flatten_options(
    entries: &[ExtensionEntry],
    stored: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
) -> HashMap<String, String> {
    let mut flat = HashMap::new();
    for entry in entries {
        if !entry.is_enabled() {
            continue;
        }
        let per = stored.get(&entry_id(entry));
        for field in option_fields(entry, &per) {
            flat.insert(field.id, field.value);
        }
    }
    flat.shrink_to_fit();
    flat
}

/// Everything the bar can offer, assembled from the built-ins plus whatever
/// is installed, in the user's saved order.
///
/// A broken extension becomes a failed entry in the list and nothing more.
/// Refusing to start because one config on disk is malformed would be the
/// worst possible failure mode for a program that lives in the tray.
pub fn load_all(settings: &Settings) -> (Vec<ExtensionEntry>, Vec<Offer>) {
    // The built-ins come first the way PopClip's do: one entry per action,
    // each switchable and movable on its own, not one bundled pseudo-entry.
    let mut entries = builtin_entries();

    if let Some(dir) = settings::extensions_dir()
        && dir.is_dir()
    {
        match registry::scan_directory(&dir) {
            Ok(scanned) => entries.extend(scanned),
            Err(e) => tracing::warn!("could not scan {}: {e}", dir.display()),
        }
    }

    // Restore user-saved separators from settings.extension_order
    for id in &settings.extension_order {
        if id.starts_with(SEPARATOR_ID_PREFIX) {
            entries.push(ExtensionEntry {
                path: std::path::PathBuf::new(),
                name: "Separator".into(),
                identifier: Some(id.clone()),
                state: flyclip_ext::registry::ExtensionState::Enabled,
                action_count: 0,
                warnings: Vec::new(),
                error: None,
                extension: None,
            });
        }
    }

    // Apply the user's off-switches…
    for entry in &mut entries {
        if !matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed)
            && settings.disabled_extensions.contains(&entry_id(entry))
        {
            entry.disable();
        }
    }
    // …and their order. Anything explicitly ordered comes first in that order;
    // unlisted extensions follow at the end, sorted alphabetically by name.
    let position = |entry: &ExtensionEntry| {
        (
            settings
                .extension_order
                .iter()
                .position(|id| id == &entry_id(entry))
                .unwrap_or(usize::MAX),
            entry.name.to_lowercase(),
        )
    };
    entries.sort_by_key(|entry| position(entry));
    entries.shrink_to_fit();

    let actions = compose(&entries, &settings.extension_icons);
    (entries, actions)
}

/// Compile the enabled entries, in order, into the bar's action list.
pub fn compose(
    entries: &[ExtensionEntry],
    custom_icons: &std::collections::HashMap<String, String>,
) -> Vec<Offer> {
    let mut actions = Vec::new();
    for entry in entries {
        if is_separator(entry) {
            actions.push(Offer {
                action: CompiledAction::separator(),
                builtin: false,
                is_separator: true,
                custom_icon: None,
            });
            continue;
        }
        if !entry.is_enabled() {
            continue;
        }
        let Some(extension) = &entry.extension else {
            continue;
        };
        let id = entry_id(entry);
        let custom_icon = custom_icons.get(&id).cloned();
        // Built-ins have no package directory; `script file` references in
        // them would be a flyclip bug, not a user's package.
        let base = (!is_builtin(entry)).then_some(entry.path.as_path());
        match compile_extension_in(extension, base) {
            Ok(compiled) => {
                for warning in &compiled.warnings {
                    tracing::warn!("{}: {warning}", entry.name);
                }
                let builtin = is_builtin(entry);
                actions.extend(compiled.actions.into_iter().map(|action| Offer {
                    action,
                    builtin,
                    is_separator: false,
                    custom_icon: custom_icon.clone(),
                }));
            }
            Err(e) => tracing::warn!("{}: {e}", entry.name),
        }
    }
    actions.shrink_to_fit();
    actions
}

/// The built-in actions, one entry each — the way PopClip ships Copy, Paste
/// and Search as individually managed extensions.
///
/// Each goes through the same JSON → model → compile pipeline a package
/// extension goes through, so the built-ins double as a check that the model
/// can express what we ask users to express.
///
/// Paste leads: the long-press gesture exists to make it one hold away.
pub fn builtin_entries() -> Vec<ExtensionEntry> {
    const CONFIGS: &[(&str, &str)] = &[
        (
            "flyclip.open-link",
            r#"{ "name": { "en": "Open Link", "zh": "打开链接" }, "description": { "en": "Open URL in default browser", "zh": "在默认浏览器中打开网址" }, "actions": [{ "title": { "en": "Open Link", "zh": "打开链接" }, "icon": "link", "command": "open", "requirements": ["url"] }] }"#,
        ),
        (
            "flyclip.search",
            r#"{ "name": { "en": "Search", "zh": "搜索" }, "description": { "en": "Search selected text with chosen search engine", "zh": "使用自选搜索引擎搜索所选文本" }, "options": [{ "identifier": "engine", "label": { "en": "Search Engine", "zh": "搜索引擎" }, "type": "multiple", "values": ["https://www.bing.com/search?q=", "https://www.google.com/search?q=", "https://www.baidu.com/s?wd=", "https://duckduckgo.com/?q="], "value labels": ["Bing", "Google", "Baidu (百度)", "DuckDuckGo"], "default value": "https://www.bing.com/search?q=" }], "actions": [{ "title": { "en": "Search", "zh": "搜索" }, "icon": "search", "url": "{flyclip option engine}{flyclip text}", "clean query": true }] }"#,
        ),
        (
            "flyclip.copy",
            r#"{ "name": { "en": "Copy", "zh": "复制" }, "description": { "en": "Copy selected text to clipboard", "zh": "复制所选文本到剪贴板" }, "actions": [{ "title": { "en": "Copy", "zh": "复制" }, "icon": "copy", "command": "copy" }] }"#,
        ),
        (
            "flyclip.paste",
            r#"{ "name": { "en": "Paste", "zh": "粘贴" }, "description": { "en": "Paste text from clipboard", "zh": "粘贴剪贴板文本" }, "actions": [{ "title": { "en": "Paste", "zh": "粘贴" }, "icon": "paste", "command": "paste", "requirements": ["paste"] }] }"#,
        ),
        (
            "flyclip.upper",
            r#"{ "name": { "en": "Uppercase", "zh": "大写" }, "description": { "en": "Convert text to uppercase", "zh": "将选中文本转换为大写" }, "actions": [{ "title": { "en": "Uppercase", "zh": "大写" }, "icon": "upper", "command": "upper", "after": "paste-result" }] }"#,
        ),
        (
            "flyclip.lower",
            r#"{ "name": { "en": "Lowercase", "zh": "小写" }, "description": { "en": "Convert text to lowercase", "zh": "将选中文本转换为小写" }, "actions": [{ "title": { "en": "Lowercase", "zh": "小写" }, "icon": "lower", "command": "lower", "after": "paste-result" }] }"#,
        ),
        (
            "flyclip.mail",
            r#"{ "name": { "en": "Send Email", "zh": "发邮件" }, "description": { "en": "Compose email to selected address", "zh": "向所选邮箱地址撰写邮件" }, "actions": [{ "title": { "en": "Send Email", "zh": "发邮件" }, "icon": "mail", "command": "mail", "requirements": ["email"] }] }"#,
        ),
    ];

    CONFIGS
        .iter()
        .filter_map(|(identifier, config)| {
            let value: serde_json::Value = match serde_json::from_str(config) {
                Ok(value) => value,
                Err(e) => {
                    tracing::error!("built-in {identifier} does not parse: {e}");
                    return None;
                }
            };
            match Extension::from_value(&value) {
                Ok(built) => Some(ExtensionEntry {
                    path: PathBuf::new(),
                    identifier: Some((*identifier).into()),
                    state: flyclip_ext::registry::ExtensionState::Enabled,
                    warnings: built.warnings,
                    error: None,
                    name: built.extension.name.clone(),
                    action_count: built.extension.actions.len(),
                    extension: Some(built.extension),
                }),
                Err(e) => {
                    tracing::error!("built-in {identifier} does not build: {e}");
                    None
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_extension_order_matches_expected() {
        let builtin_ids: Vec<String> = builtin_entries().iter().map(entry_id).collect();
        let expected = vec![
            "flyclip.open-link",
            "flyclip.search",
            "flyclip.copy",
            "flyclip.paste",
            "flyclip.upper",
            "flyclip.lower",
            "flyclip.mail",
        ];
        assert_eq!(builtin_ids, expected);

        let settings = Settings::default();
        let (entries, _) = load_all(&settings);
        let ids: Vec<String> = entries.iter().map(entry_id).collect();

        // The default built-ins must be sorted in the expected order at the front,
        // followed by any installed on-disk third party extensions.
        assert!(ids.len() >= expected.len());
        assert_eq!(&ids[..expected.len()], &expected[..]);
    }
}
