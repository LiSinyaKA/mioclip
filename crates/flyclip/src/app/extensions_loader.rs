//! Extension loading, JSON parsing, option flattening, and action list composition.

use std::path::{Path, PathBuf};

use flyclip_ext::CompiledAction;
use flyclip_ext::registry::ExtensionEntry;
use flyclip_ui::{BarEntry, Icon, named_icon};

use crate::settings;
#[cfg(test)]
use crate::settings::Settings;

use super::types::{entry_id, is_separator};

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
            let current = flyclip_runtime::catalog::option_value(def, stored);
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

pub use flyclip_runtime::catalog::flatten_options;
pub use flyclip_runtime::catalog::{builtin_entries, compose, load_all};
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
