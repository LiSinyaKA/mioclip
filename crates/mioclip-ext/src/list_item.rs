//! Display resolution and validation helpers for generic `type: list` items.

use std::path::Path;

use serde_json::{Map, Value};

use crate::model::{ListFieldDef, ListFieldKind};

/// Collapse newlines/whitespace and take a compact short caption suitable for a toolbar pill.
pub fn derive_short_caption(raw: &str) -> Option<String> {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut out = String::new();
    let mut weight = 0.0_f32;
    for ch in trimmed.chars() {
        let w = if ch.is_ascii() { 0.55 } else { 1.0 };
        if !out.is_empty() && (weight + w > 4.05 || out.chars().count() >= 8) {
            break;
        }
        out.push(ch);
        weight += w;
    }
    (!out.is_empty()).then_some(out)
}

/// Returns `true` unless `item["enabled"]` is explicitly `false`, `"0"`, or `"false"`.
pub fn list_item_is_enabled(item: &Map<String, Value>) -> bool {
    match item.get("enabled") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            !(trimmed == "0" || trimmed.eq_ignore_ascii_case("false"))
        }
        _ => true,
    }
}

/// Returns `true` when every `required` field in `fields` has a non-empty value on `item`.
pub fn list_item_satisfies_required(fields: &[ListFieldDef], item: &Map<String, Value>) -> bool {
    fields.iter().all(|f| {
        if !f.required {
            return true;
        }
        match f.kind {
            ListFieldKind::Boolean => match item.get(&f.identifier) {
                Some(Value::Bool(b)) => *b,
                Some(Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
                _ => false,
            },
            ListFieldKind::Number { .. } | ListFieldKind::Range { .. } => {
                match item.get(&f.identifier) {
                    Some(Value::Number(n)) => n.as_f64().is_some_and(f64::is_finite),
                    Some(Value::String(s)) => s.trim().parse::<f64>().is_ok_and(f64::is_finite),
                    _ => false,
                }
            }
            _ => item
                .get(&f.identifier)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty()),
        }
    })
}

fn field_display_text(def: &ListFieldDef, item: &Map<String, Value>) -> Option<String> {
    let owned_num = match (&def.kind, item.get(&def.identifier)?) {
        (ListFieldKind::Number { .. } | ListFieldKind::Range { .. }, Value::Number(n)) => {
            Some(n.to_string())
        }
        _ => None,
    };
    let raw = match owned_num.as_deref() {
        Some(s) => s.trim(),
        None => item.get(&def.identifier)?.as_str()?.trim(),
    };
    if raw.is_empty() {
        return None;
    }
    match &def.kind {
        ListFieldKind::String { .. }
        | ListFieldKind::Number { .. }
        | ListFieldKind::Range { .. } => Some(raw.to_owned()),
        ListFieldKind::Multiple { values, labels } => {
            if let Some(pos) = values.iter().position(|v| v == raw)
                && let Some(lbl) = labels
                    .get(pos)
                    .map(String::as_str)
                    .filter(|s| !s.trim().is_empty())
            {
                return Some(lbl.trim().to_owned());
            }
            Some(raw.to_owned())
        }
        ListFieldKind::Path { .. } => {
            let p = Path::new(raw);
            let stem = p
                .file_stem()
                .or_else(|| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or(raw)
                .trim();
            (!stem.is_empty()).then(|| stem.to_owned())
        }
        ListFieldKind::Boolean | ListFieldKind::Icon { .. } => None,
    }
}

fn lookup_field_text(
    fields: &[ListFieldDef],
    item: &Map<String, Value>,
    target_id: &str,
) -> Option<String> {
    if let Some(def) = fields.iter().find(|f| f.identifier == target_id) {
        return field_display_text(def, item);
    }
    item.get(target_id)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn find_fallback_text(
    fields: &[ListFieldDef],
    item: &Map<String, Value>,
    preferred_id: Option<&str>,
) -> Option<String> {
    if let Some(id) = preferred_id
        && let Some(txt) = lookup_field_text(fields, item, id)
    {
        return Some(txt);
    }

    for pred in [
        (|k: &ListFieldKind| matches!(k, ListFieldKind::String { .. }))
            as fn(&ListFieldKind) -> bool,
        (|k: &ListFieldKind| matches!(k, ListFieldKind::Multiple { .. }))
            as fn(&ListFieldKind) -> bool,
        (|k: &ListFieldKind| matches!(k, ListFieldKind::Path { .. })) as fn(&ListFieldKind) -> bool,
        (|k: &ListFieldKind| {
            matches!(
                k,
                ListFieldKind::Number { .. } | ListFieldKind::Range { .. }
            )
        }) as fn(&ListFieldKind) -> bool,
    ] {
        for def in fields {
            if pred(&def.kind)
                && let Some(txt) = field_display_text(def, item)
            {
                return Some(txt);
            }
        }
    }
    None
}

fn truncate_tooltip_line(raw: &str) -> String {
    let first_line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(raw.trim());
    let mut chars = first_line.chars();
    let head: String = chars.by_ref().take(60).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// Resolve `(icon_dsl, tooltip_title)` for a list item using the 4-level fallback chain:
/// 1. Explicit non-empty icon in `icon_field_override` or the first `icon` sub-field.
/// 2. Text from `title_field_override` / `Icon.fallback_field`, else first non-empty
///    `string` -> `multiple` label -> `path` filename stem, rendered as `text:<short>`.
/// 3. Parent extension `fallback_icon` (for lists without any displayable text, e.g. pure boolean items).
/// 4. Numeric index pill `text:#<index + 1>`.
pub fn resolve_list_item_display(
    fields: &[ListFieldDef],
    item: &Map<String, Value>,
    fallback_icon: Option<&str>,
    index: usize,
    icon_field_override: Option<&str>,
    title_field_override: Option<&str>,
) -> (Option<String>, String) {
    let icon_def = icon_field_override
        .and_then(|id| fields.iter().find(|f| f.identifier == id))
        .or_else(|| {
            fields
                .iter()
                .find(|f| matches!(f.kind, ListFieldKind::Icon { .. }))
        });
    let icon_field_id = icon_field_override.or_else(|| icon_def.map(|f| f.identifier.as_str()));
    let explicit_icon = icon_field_id
        .and_then(|id| item.get(id))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let schema_fallback_field = icon_def.and_then(|f| match &f.kind {
        ListFieldKind::Icon { fallback_field } => fallback_field.as_deref(),
        _ => None,
    });

    let preferred_text_field = title_field_override.or(schema_fallback_field);
    let fallback_text = find_fallback_text(fields, item, preferred_text_field);

    let title = if let Some(txt) = &fallback_text {
        truncate_tooltip_line(txt)
    } else if let Some(ic) = explicit_icon
        && let Some(rest) = ic
            .get(5..)
            .filter(|_| ic.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("text:")))
        && !rest.trim().is_empty()
    {
        truncate_tooltip_line(rest)
    } else {
        format!("#{}", index + 1)
    };

    let resolved_icon = if let Some(ic) = explicit_icon {
        Some(ic.to_owned())
    } else if let Some(cap) = fallback_text.as_deref().and_then(derive_short_caption) {
        Some(format!("text:{cap}"))
    } else if let Some(ext_ic) = fallback_icon.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ext_ic.to_owned())
    } else {
        Some(format!("text:#{}", index + 1))
    };

    (resolved_icon, title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fields_icon_content() -> Vec<ListFieldDef> {
        vec![
            ListFieldDef {
                identifier: "icon".into(),
                label: None,
                placeholder: None,
                default_value: None,
                required: false,
                kind: ListFieldKind::Icon {
                    fallback_field: Some("content".into()),
                },
            },
            ListFieldDef {
                identifier: "content".into(),
                label: None,
                placeholder: None,
                default_value: None,
                required: true,
                kind: ListFieldKind::String {
                    multiline: true,
                    tokens: Vec::new(),
                },
            },
        ]
    }

    #[test]
    fn resolves_explicit_icon_and_cjk_short_caption_fallback() {
        let fields = fields_icon_content();
        let explicit = json!({ "icon": "clock", "content": "{{datetime}}" })
            .as_object()
            .unwrap()
            .clone();
        let (ic, title) =
            resolve_list_item_display(&fields, &explicit, Some("fileText"), 0, None, None);
        assert_eq!(ic.as_deref(), Some("clock"));
        assert_eq!(title, "{{datetime}}");

        let zh = json!({ "icon": "", "content": "  会议纪要：\n{{time}} " })
            .as_object()
            .unwrap()
            .clone();
        let (ic, title) = resolve_list_item_display(&fields, &zh, Some("fileText"), 1, None, None);
        assert_eq!(ic.as_deref(), Some("text:会议纪要"));
        assert_eq!(title, "会议纪要：");
    }

    #[test]
    fn falls_back_through_multiple_path_parent_icon_and_index() {
        let multi_fields = vec![
            ListFieldDef {
                identifier: "icon".into(),
                label: None,
                placeholder: None,
                default_value: None,
                required: false,
                kind: ListFieldKind::Icon {
                    fallback_field: None,
                },
            },
            ListFieldDef {
                identifier: "mode".into(),
                label: None,
                placeholder: None,
                default_value: None,
                required: false,
                kind: ListFieldKind::Multiple {
                    values: vec!["fast".into(), "accurate".into()],
                    labels: vec!["快速模式".into(), "精准".into()],
                },
            },
        ];
        let item_multi = json!({ "icon": "", "mode": "accurate" })
            .as_object()
            .unwrap()
            .clone();
        let (ic, title) =
            resolve_list_item_display(&multi_fields, &item_multi, Some("sparkles"), 0, None, None);
        assert_eq!(ic.as_deref(), Some("text:精准"));
        assert_eq!(title, "精准");

        let path_fields = vec![ListFieldDef {
            identifier: "exe".into(),
            label: None,
            placeholder: None,
            default_value: None,
            required: false,
            kind: ListFieldKind::Path { filters: vec![] },
        }];
        let sample_path = if cfg!(windows) {
            r"C:\Apps\Sotto.exe"
        } else {
            "/Applications/Sotto.app"
        };
        let item_path = json!({ "exe": sample_path }).as_object().unwrap().clone();
        let (ic, title) =
            resolve_list_item_display(&path_fields, &item_path, Some("sparkles"), 0, None, None);
        assert_eq!(ic.as_deref(), Some("text:Sotto"));
        assert_eq!(title, "Sotto");

        let bool_fields = vec![ListFieldDef {
            identifier: "flag".into(),
            label: None,
            placeholder: None,
            default_value: None,
            required: false,
            kind: ListFieldKind::Boolean,
        }];
        let item_bool = json!({ "flag": true }).as_object().unwrap().clone();
        let (ic, title) =
            resolve_list_item_display(&bool_fields, &item_bool, Some("sparkles"), 2, None, None);
        assert_eq!(ic.as_deref(), Some("sparkles"));
        assert_eq!(title, "#3");

        let (ic_no_ext, title_no_ext) =
            resolve_list_item_display(&bool_fields, &item_bool, None, 2, None, None);
        assert_eq!(ic_no_ext.as_deref(), Some("text:#3"));
        assert_eq!(title_no_ext, "#3");
    }

    #[test]
    fn required_fields_filter_empty_items() {
        let fields = fields_icon_content();
        let empty = json!({ "icon": "clock", "content": "   " })
            .as_object()
            .unwrap()
            .clone();
        assert!(!list_item_satisfies_required(&fields, &empty));

        let ok = json!({ "content": "hello" }).as_object().unwrap().clone();
        assert!(list_item_satisfies_required(&fields, &ok));
    }

    #[test]
    fn list_item_enabled_flag_and_number_fallback() {
        assert!(list_item_is_enabled(
            &json!({}).as_object().unwrap().clone()
        ));
        assert!(list_item_is_enabled(
            &json!({ "enabled": true }).as_object().unwrap().clone()
        ));
        assert!(!list_item_is_enabled(
            &json!({ "enabled": false }).as_object().unwrap().clone()
        ));
        assert!(!list_item_is_enabled(
            &json!({ "enabled": "0" }).as_object().unwrap().clone()
        ));
        assert!(!list_item_is_enabled(
            &json!({ "enabled": "false" }).as_object().unwrap().clone()
        ));

        let num_fields = vec![ListFieldDef {
            identifier: "port".into(),
            label: None,
            placeholder: None,
            default_value: None,
            required: true,
            kind: ListFieldKind::Number {
                integer: true,
                min: Some(1.0),
                max: Some(65535.0),
                step: Some(1.0),
                unit: None,
            },
        }];
        let item_num = json!({ "port": 8080 }).as_object().unwrap().clone();
        assert!(list_item_satisfies_required(&num_fields, &item_num));
        let (ic, title) = resolve_list_item_display(&num_fields, &item_num, None, 0, None, None);
        assert_eq!(ic.as_deref(), Some("text:8080"));
        assert_eq!(title, "8080");
    }
}
