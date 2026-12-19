use mioclip_ext::{model::OptionType, registry::ExtensionEntry};
use mioclip_runtime::{
    catalog,
    settings::Settings,
    types::{entry_id, is_builtin, is_separator},
};
use serde_json::{Value, json};
use std::collections::HashMap;

pub const MAX_CUSTOM_ICON_BYTES: usize = crate::ui::icons::MAX_INLINE_SVG_BYTES;

#[cfg(test)]
mod tests;

pub fn describe(entry: &ExtensionEntry, settings: &Settings) -> Value {
    let id = entry_id(entry);
    let stored = settings.extension_options.get(&id);
    let ext = entry.extension.as_ref();
    let fields: Vec<_> = ext
        .into_iter()
        .flat_map(|e| &e.options)
        .map(|def| {
            let mut item = json!({
                "id": def.identifier,
                "label": def.label.as_ref().unwrap_or(&def.identifier),
                "hint": def.description,
            });
            let kind = match &def.kind {
                OptionType::String { multiline } => {
                    if *multiline {
                        "multiline"
                    } else {
                        "text"
                    }
                }
                OptionType::Path { filters, .. } => {
                    item["filters"] = Value::Array(filters.iter().map(|v| json!(v)).collect());
                    "path"
                }
                OptionType::Boolean => "toggle",
                OptionType::Multiple { values, labels } => {
                    item["choices"] = Value::Array(
                        values
                            .iter()
                            .enumerate()
                            .map(
                                |(i, v)| json!({ "value": v, "label": labels.get(i).unwrap_or(v) }),
                            )
                            .collect(),
                    );
                    "choice"
                }
                OptionType::Secret => "secret",
                OptionType::Heading => "heading",
            };
            item["kind"] = json!(kind);
            if matches!(def.kind, OptionType::Secret) {
                let is_configured = stored
                    .and_then(|m| m.get(&def.identifier))
                    .is_some_and(|v| !v.trim().is_empty());
                item["configured"] = json!(is_configured);
            } else if !matches!(def.kind, OptionType::Heading) {
                item["value"] = json!(catalog::option_value(def, stored));
            }
            item
        })
        .collect();
    let default_icon = ext
        .and_then(|e| e.icon.as_ref())
        .or_else(|| ext.and_then(|e| e.actions.first().and_then(|a| a.icon.as_ref())));
    let custom_icon = settings.extension_icons.get(&id);
    let icon = custom_icon.or(default_icon);
    json!({
        "version": ext.and_then(|e| e.version.as_ref()),
        "online": settings.extension_sources.contains_key(&id),
        "id": id,
        "name": entry.name,
        "enabled": entry.is_enabled(),
        "builtin": is_builtin(entry),
        "error": entry.error,
        "separator": is_separator(entry),
        "icon": icon,
        "customIcon": custom_icon,
        "defaultIcon": default_icon,
        "description": ext.and_then(|e| e.description.as_ref()),
        "fields": fields,
    })
}

pub fn move_to(
    entries: &[ExtensionEntry],
    prefs: &mut Settings,
    id: &str,
    target: usize,
) -> Result<(), String> {
    let mut ids: Vec<_> = entries.iter().map(entry_id).collect();
    let from = ids.iter().position(|v| v == id).ok_or("找不到扩展")?;
    if target >= ids.len() {
        return Err("无效的目标位置".into());
    }
    let item = ids.remove(from);
    ids.insert(target, item);
    // Keep the saved positions of packages that are temporarily unavailable.
    let mut remaining = ids.iter();
    for slot in &mut prefs.extension_order {
        if ids.contains(slot)
            && let Some(next) = remaining.next()
        {
            *slot = next.clone();
        }
    }
    prefs.extension_order.extend(remaining.cloned());
    Ok(())
}

pub fn edit(entries: &[ExtensionEntry], prefs: &mut Settings, payload: &str) -> Result<(), String> {
    let (id, changes): (String, HashMap<String, String>) =
        serde_json::from_str(payload).map_err(|_| "选项格式无效")?;
    let ext = entries
        .iter()
        .find(|e| entry_id(e) == id)
        .and_then(|e| e.extension.as_ref())
        .ok_or("找不到扩展")?;
    let mut clear_keys = Vec::new();
    let mut normalized_changes = HashMap::with_capacity(changes.len());
    for (key, value) in changes {
        let def = ext
            .options
            .iter()
            .find(|o| o.identifier == key)
            .ok_or("未知选项")?;
        let valid = match &def.kind {
            OptionType::String { .. } | OptionType::Path { .. } | OptionType::Secret => true,
            OptionType::Boolean => matches!(value.as_str(), "0" | "1"),
            OptionType::Multiple { values, .. } => values.contains(&value),
            OptionType::Heading => false,
        };
        if !valid {
            return Err(format!("选项无效：{key}"));
        }
        if matches!(def.kind, OptionType::Secret) {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                clear_keys.push(key);
            } else {
                normalized_changes.insert(key, trimmed.to_owned());
            }
        } else {
            normalized_changes.insert(key, value);
        }
    }
    let entry = prefs.extension_options.entry(id).or_default();
    for key in clear_keys {
        entry.remove(&key);
    }
    entry.extend(normalized_changes);
    Ok(())
}

pub fn set_icon(
    entries: &[ExtensionEntry],
    prefs: &mut Settings,
    payload: &str,
) -> Result<(), String> {
    let (id, raw_icon): (String, String) =
        serde_json::from_str(payload).map_err(|_| "图标设置格式无效")?;
    let entry = entries
        .iter()
        .find(|e| entry_id(e) == id)
        .ok_or("找不到扩展")?;
    if is_separator(entry) {
        return Err("分隔线不支持自定义图标".into());
    }
    let icon = raw_icon.trim();
    if icon.is_empty() {
        prefs.extension_icons.remove(&id);
        return Ok(());
    }
    let lower = icon.to_ascii_lowercase();
    if lower.starts_with("<svg") {
        if icon.len() > MAX_CUSTOM_ICON_BYTES {
            return Err("SVG 图标不能超过 4 KB".into());
        }
        if !lower.contains("</svg>") {
            return Err("SVG 图标格式无效".into());
        }
    } else if icon.len() > 128 {
        return Err("图标名称过长".into());
    }
    prefs.extension_icons.insert(id, icon.to_string());
    Ok(())
}
