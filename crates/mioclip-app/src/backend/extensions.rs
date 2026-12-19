use mioclip_ext::{
    model::{ListFieldKind, OptionType},
    registry::ExtensionEntry,
};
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
    let merged_stored = settings.merged_extension_options_for(&id);
    let stored = merged_stored.as_ref();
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
                OptionType::String { multiline, tokens } => {
                    if !tokens.is_empty() {
                        item["tokens"] = Value::Array(
                            tokens
                                .iter()
                                .map(|t| {
                                    json!({
                                        "token": t.token,
                                        "label": t.label,
                                        "hint": t.hint,
                                        "group": t.group,
                                    })
                                })
                                .collect(),
                        );
                    }
                    if *multiline { "multiline" } else { "text" }
                }
                OptionType::Number {
                    integer,
                    min,
                    max,
                    step,
                    unit,
                } => {
                    item["integer"] = json!(*integer);
                    item["min"] = json!(min);
                    item["max"] = json!(max);
                    item["step"] = json!(step);
                    item["unit"] = json!(unit);
                    "number"
                }
                OptionType::Range {
                    integer,
                    min,
                    max,
                    step,
                    unit,
                } => {
                    item["integer"] = json!(*integer);
                    item["min"] = json!(min);
                    item["max"] = json!(max);
                    item["step"] = json!(step);
                    item["unit"] = json!(unit);
                    "range"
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
                OptionType::List { fields, item_label } => {
                    if let Some(lbl) = item_label {
                        item["itemLabel"] = json!(lbl);
                    }
                    item["listFields"] = Value::Array(
                        fields
                            .iter()
                            .map(|f| {
                                let mut sub = json!({
                                    "id": f.identifier,
                                    "label": f.label.as_ref().unwrap_or(&f.identifier),
                                    "placeholder": f.placeholder,
                                    "defaultValue": f.default_value,
                                    "required": f.required,
                                });
                                let fkind = match &f.kind {
                                    ListFieldKind::String { multiline, tokens } => {
                                        if !tokens.is_empty() {
                                            sub["tokens"] = Value::Array(
                                                tokens
                                                    .iter()
                                                    .map(|t| {
                                                        json!({
                                                            "token": t.token,
                                                            "label": t.label,
                                                            "hint": t.hint,
                                                            "group": t.group,
                                                        })
                                                    })
                                                    .collect(),
                                            );
                                        }
                                        if *multiline { "multiline" } else { "text" }
                                    }
                                    ListFieldKind::Number {
                                        integer,
                                        min,
                                        max,
                                        step,
                                        unit,
                                    } => {
                                        sub["integer"] = json!(*integer);
                                        sub["min"] = json!(min);
                                        sub["max"] = json!(max);
                                        sub["step"] = json!(step);
                                        sub["unit"] = json!(unit);
                                        "number"
                                    }
                                    ListFieldKind::Range {
                                        integer,
                                        min,
                                        max,
                                        step,
                                        unit,
                                    } => {
                                        sub["integer"] = json!(*integer);
                                        sub["min"] = json!(min);
                                        sub["max"] = json!(max);
                                        sub["step"] = json!(step);
                                        sub["unit"] = json!(unit);
                                        "range"
                                    }
                                    ListFieldKind::Boolean => "toggle",
                                    ListFieldKind::Multiple { values, labels } => {
                                        sub["choices"] = Value::Array(
                                            values
                                                .iter()
                                                .enumerate()
                                                .map(|(i, v)| {
                                                    json!({
                                                        "value": v,
                                                        "label": labels.get(i).unwrap_or(v),
                                                    })
                                                })
                                                .collect(),
                                        );
                                        "choice"
                                    }
                                    ListFieldKind::Path { filters } => {
                                        sub["filters"] = Value::Array(
                                            filters.iter().map(|v| json!(v)).collect(),
                                        );
                                        "path"
                                    }
                                    ListFieldKind::Icon { fallback_field } => {
                                        sub["fallbackField"] = json!(fallback_field);
                                        "icon"
                                    }
                                };
                                sub["kind"] = json!(fkind);
                                sub
                            })
                            .collect(),
                    );
                    "list"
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
    let mut clear_secret_keys = Vec::new();
    let mut synced_changes = HashMap::with_capacity(changes.len());
    let mut secret_changes = HashMap::new();
    let mut local_changes = HashMap::new();
    for (key, value) in changes {
        let def = ext
            .options
            .iter()
            .find(|o| o.identifier == key)
            .ok_or("未知选项")?;
        let valid = match &def.kind {
            OptionType::String { .. } | OptionType::Path { .. } | OptionType::Secret => true,
            OptionType::Number {
                integer, min, max, ..
            } => validate_number_value(&value, *integer, *min, *max).is_ok(),
            OptionType::Range {
                integer, min, max, ..
            } => validate_number_value(&value, *integer, Some(*min), Some(*max)).is_ok(),
            OptionType::Boolean => matches!(value.as_str(), "0" | "1"),
            OptionType::Multiple { values, .. } => values.contains(&value),
            OptionType::List { fields, .. } => validate_list_payload(&value, fields).is_ok(),
            OptionType::Heading => false,
        };
        if !valid {
            if let OptionType::List { fields, .. } = &def.kind
                && let Err(msg) = validate_list_payload(&value, fields)
            {
                return Err(msg);
            }
            if let OptionType::Number {
                integer, min, max, ..
            } = &def.kind
                && let Err(msg) = validate_number_value(&value, *integer, *min, *max)
            {
                return Err(msg);
            }
            if let OptionType::Range {
                integer, min, max, ..
            } = &def.kind
                && let Err(msg) = validate_number_value(&value, *integer, Some(*min), Some(*max))
            {
                return Err(msg);
            }
            return Err(format!("选项无效：{key}"));
        }
        if matches!(def.kind, OptionType::Path { .. }) {
            local_changes.insert(key, value);
        } else if matches!(def.kind, OptionType::Secret) {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                clear_secret_keys.push(key);
            } else {
                secret_changes.insert(key, trimmed.to_owned());
            }
        } else {
            synced_changes.insert(key, value);
        }
    }

    let prune_keys = |map: &mut HashMap<String, HashMap<String, String>>, keys: &[&String]| {
        if keys.is_empty() {
            return;
        }
        if let Some(entry) = map.get_mut(&id) {
            for k in keys {
                entry.remove(*k);
            }
            if entry.is_empty() {
                map.remove(&id);
            }
        }
    };

    let synced_keys: Vec<&String> = synced_changes.keys().collect();
    let secret_keys: Vec<&String> = secret_changes
        .keys()
        .chain(clear_secret_keys.iter())
        .collect();
    let local_keys: Vec<&String> = local_changes.keys().collect();

    prune_keys(&mut prefs.extension_options, &secret_keys);
    prune_keys(&mut prefs.extension_options, &local_keys);
    prune_keys(&mut prefs.secret_extension_options, &synced_keys);
    prune_keys(&mut prefs.secret_extension_options, &local_keys);
    prune_keys(&mut prefs.local_extension_options, &synced_keys);
    prune_keys(&mut prefs.local_extension_options, &secret_keys);

    if !synced_changes.is_empty() {
        prefs
            .extension_options
            .entry(id.clone())
            .or_default()
            .extend(synced_changes);
    }
    if !clear_secret_keys.is_empty() {
        let clear_refs: Vec<&String> = clear_secret_keys.iter().collect();
        prune_keys(&mut prefs.secret_extension_options, &clear_refs);
    }
    if !secret_changes.is_empty() {
        prefs
            .secret_extension_options
            .entry(id.clone())
            .or_default()
            .extend(secret_changes);
    }
    if !local_changes.is_empty() {
        prefs
            .local_extension_options
            .entry(id)
            .or_default()
            .extend(local_changes);
    }
    Ok(())
}

fn validate_icon_value(raw: &str) -> Result<(), String> {
    let icon = raw.trim();
    if icon.is_empty() {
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
    Ok(())
}

fn validate_number_value(
    raw: &str,
    integer: bool,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let n = trimmed
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "请输入有效数字".to_owned())?;
    if integer && n.fract() != 0.0 {
        return Err("请输入整数".to_owned());
    }
    if let Some(lo) = min
        && n < lo
    {
        return Err(format!("数值不能小于 {lo}"));
    }
    if let Some(hi) = max
        && n > hi
    {
        return Err(format!("数值不能大于 {hi}"));
    }
    Ok(())
}

fn validate_list_payload(
    raw: &str,
    fields: &[mioclip_ext::model::ListFieldDef],
) -> Result<(), String> {
    const MAX_LIST_ITEMS: usize = 50;
    let items: Vec<serde_json::Map<String, Value>> =
        serde_json::from_str(raw).map_err(|_| "列表选项格式无效".to_owned())?;
    if items.len() > MAX_LIST_ITEMS {
        return Err(format!("列表条目不能超过 {MAX_LIST_ITEMS} 条"));
    }
    for item in &items {
        if let Some(en) = item.get("enabled") {
            let ok = en.is_boolean()
                || en
                    .as_str()
                    .is_some_and(|s| matches!(s, "0" | "1" | "true" | "false"));
            if !ok {
                return Err("选项无效：enabled".to_owned());
            }
        }
        for f in fields {
            let Some(val) = item.get(&f.identifier) else {
                continue;
            };
            match &f.kind {
                ListFieldKind::Multiple { values, .. } => {
                    if let Some(s) = val.as_str().map(str::trim).filter(|s| !s.is_empty())
                        && !values.iter().any(|v| v == s)
                    {
                        return Err(format!("选项无效：{}", f.identifier));
                    }
                }
                ListFieldKind::Boolean => {
                    let ok = val.is_boolean()
                        || val
                            .as_str()
                            .is_some_and(|s| matches!(s, "0" | "1" | "true" | "false"));
                    if !ok {
                        return Err(format!("选项无效：{}", f.identifier));
                    }
                }
                ListFieldKind::Number {
                    integer, min, max, ..
                } => {
                    let s = match val {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        _ => return Err(format!("选项无效：{}", f.identifier)),
                    };
                    validate_number_value(&s, *integer, *min, *max)?;
                }
                ListFieldKind::Range {
                    integer, min, max, ..
                } => {
                    let s = match val {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        _ => return Err(format!("选项无效：{}", f.identifier)),
                    };
                    validate_number_value(&s, *integer, Some(*min), Some(*max))?;
                }
                ListFieldKind::Icon { .. } => {
                    if let Some(s) = val.as_str() {
                        validate_icon_value(s)?;
                    }
                }
                ListFieldKind::String { .. } | ListFieldKind::Path { .. } => {}
            }
        }
    }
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
    validate_icon_value(icon)?;
    prefs.extension_icons.insert(id, icon.to_string());
    Ok(())
}
