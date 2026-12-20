use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use crate::{
    settings::{self, Settings},
    types::*,
};
use mioclip_core::Selection;
use mioclip_ext::list_item::{
    list_item_is_enabled, list_item_satisfies_required, resolve_list_item_display,
};
use mioclip_ext::model::ListFieldKind;
use mioclip_ext::registry::{self, ExtensionEntry};
use mioclip_ext::requirement::Context;
use mioclip_ext::{CompiledAction, Extension, OptionType, compile_extension_in};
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
                state: mioclip_ext::registry::ExtensionState::Enabled,
                action_count: 0,
                warnings: Vec::new(),
                error: None,
                extension: None,
            });
        }
    }

    // Apply the user's off-switches…
    for entry in &mut entries {
        if !matches!(entry.state, mioclip_ext::registry::ExtensionState::Failed)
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

    let actions = compose(
        &entries,
        &settings.extension_icons,
        &settings.merged_extension_options(),
    );
    (entries, actions)
}

fn resolve_extension_options(
    extension: &Extension,
    stored: Option<&HashMap<String, String>>,
) -> Arc<HashMap<String, String>> {
    let mut map = HashMap::new();
    for def in &extension.options {
        if !matches!(def.kind, mioclip_ext::model::OptionType::Heading) {
            map.insert(def.identifier.clone(), option_value(def, stored));
        }
    }
    map.shrink_to_fit();
    Arc::new(map)
}

fn resolve_boolean_options(extension: &Extension) -> Arc<HashSet<String>> {
    let mut set: HashSet<String> = extension
        .options
        .iter()
        .filter(|def| matches!(def.kind, mioclip_ext::model::OptionType::Boolean))
        .map(|def| def.identifier.clone())
        .collect();
    set.shrink_to_fit();
    Arc::new(set)
}

fn resolve_number_options(extension: &Extension) -> Arc<HashSet<String>> {
    let mut set: HashSet<String> = extension
        .options
        .iter()
        .filter(|def| {
            matches!(
                def.kind,
                OptionType::Number { .. } | OptionType::Range { .. }
            )
        })
        .map(|def| def.identifier.clone())
        .collect();
    set.shrink_to_fit();
    Arc::new(set)
}

/// Compile the enabled entries, in order, into the bar's action list.
pub fn compose(
    entries: &[ExtensionEntry],
    custom_icons: &std::collections::HashMap<String, String>,
    stored_options: &HashMap<String, HashMap<String, String>>,
) -> Vec<Offer> {
    let mut actions = Vec::new();
    for entry in entries {
        if is_separator(entry) {
            actions.push(Offer {
                extension_id: String::new(),
                action: CompiledAction::separator(),
                builtin: false,
                is_separator: true,
                custom_icon: None,
                options: Arc::default(),
                boolean_options: Arc::default(),
                number_options: Arc::default(),
                item: None,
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
        let ext_options = resolve_extension_options(extension, stored_options.get(&id));
        let bool_options = resolve_boolean_options(extension);
        let num_options = resolve_number_options(extension);
        // Built-ins have no package directory; `script file` references in
        // them would be a mioclip bug, not a user's package.
        let base = (!is_builtin(entry)).then_some(entry.path.as_path());
        match compile_extension_in(extension, base) {
            Ok(compiled) => {
                for warning in &compiled.warnings {
                    tracing::warn!("{}: {warning}", entry.name);
                }
                let builtin = is_builtin(entry);
                let ext_fallback_icon = custom_icon.as_deref().or(extension.icon.as_deref());
                for action in compiled.actions {
                    if action.from_option.is_some() {
                        actions.extend(expand_from_option(
                            action,
                            extension,
                            &id,
                            &ext_options,
                            &bool_options,
                            &num_options,
                            ext_fallback_icon,
                            builtin,
                        ));
                    } else {
                        actions.push(Offer {
                            extension_id: id.clone(),
                            action,
                            builtin,
                            is_separator: false,
                            custom_icon: custom_icon.clone(),
                            options: Arc::clone(&ext_options),
                            boolean_options: Arc::clone(&bool_options),
                            number_options: Arc::clone(&num_options),
                            item: None,
                        });
                    }
                }
            }
            Err(e) => tracing::warn!("{}: {e}", entry.name),
        }
    }
    actions.shrink_to_fit();
    actions
}

fn normalize_item_for_js(
    fields: &[mioclip_ext::model::ListFieldDef],
    item: &mut serde_json::Map<String, serde_json::Value>,
) {
    use serde_json::Value;
    item.insert("enabled".to_owned(), Value::Bool(true));
    for f in fields {
        let Some(val) = item.get_mut(&f.identifier) else {
            continue;
        };
        match f.kind {
            ListFieldKind::Boolean => {
                if let Some(s) = val.as_str() {
                    let b = s.trim() == "1" || s.trim().eq_ignore_ascii_case("true");
                    *val = Value::Bool(b);
                }
            }
            ListFieldKind::Number { integer, .. } | ListFieldKind::Range { integer, .. } => {
                if let Some(s) = val.as_str().map(str::trim).filter(|s| !s.is_empty())
                    && let Ok(n) = s.parse::<f64>()
                    && n.is_finite()
                {
                    if integer && n.fract() == 0.0 && n >= i64::MIN as f64 && n <= i64::MAX as f64 {
                        *val = Value::Number((n as i64).into());
                    } else if let Some(num) = serde_json::Number::from_f64(n) {
                        *val = Value::Number(num);
                    }
                }
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn expand_from_option(
    compiled_action: CompiledAction,
    ext: &Extension,
    ext_id: &str,
    ext_options: &Arc<HashMap<String, String>>,
    bool_options: &Arc<HashSet<String>>,
    num_options: &Arc<HashSet<String>>,
    extension_fallback_icon: Option<&str>,
    builtin: bool,
) -> Vec<Offer> {
    let Some(opt_id) = compiled_action.from_option.clone() else {
        return Vec::new();
    };
    let Some(opt_def) = ext.options.iter().find(|o| o.identifier == opt_id) else {
        tracing::warn!(extension = %ext_id, option = %opt_id, "from option references unknown option");
        return Vec::new();
    };
    let OptionType::List { fields, .. } = &opt_def.kind else {
        tracing::warn!(extension = %ext_id, option = %opt_id, "from option must reference a list option");
        return Vec::new();
    };
    let raw_json = ext_options.get(&opt_id).map(String::as_str).unwrap_or("[]");
    let items: Vec<serde_json::Map<String, serde_json::Value>> =
        match serde_json::from_str(raw_json) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(
                    extension = %ext_id,
                    option = %opt_id,
                    error = %e,
                    "invalid list option JSON"
                );
                return Vec::new();
            }
        };

    let fallback_icon = extension_fallback_icon.or(compiled_action.icon.as_deref());
    let mut out = Vec::new();
    for (idx, mut item_map) in items.into_iter().enumerate() {
        if !list_item_is_enabled(&item_map) || !list_item_satisfies_required(fields, &item_map) {
            continue;
        }
        let (resolved_icon, resolved_title) = resolve_list_item_display(
            fields,
            &item_map,
            fallback_icon,
            out.len(),
            compiled_action.icon_field.as_deref(),
            compiled_action.title_field.as_deref(),
        );
        let mut cloned = compiled_action.clone();
        cloned.title = resolved_title;
        cloned.icon = resolved_icon;
        if cloned.identifier.is_none() {
            cloned.identifier = Some(format!("{opt_id}:{idx}"));
        }
        normalize_item_for_js(fields, &mut item_map);
        out.push(Offer {
            extension_id: ext_id.to_owned(),
            action: cloned,
            builtin,
            is_separator: false,
            custom_icon: None,
            options: Arc::clone(ext_options),
            boolean_options: Arc::clone(bool_options),
            number_options: Arc::clone(num_options),
            item: Some(Arc::new(serde_json::Value::Object(item_map))),
        });
    }
    out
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
            "mioclip.open-link",
            r#"{ "name": { "en": "Open Link", "zh": "打开链接" }, "description": { "en": "Open URL in default browser", "zh": "在默认浏览器中打开网址" }, "actions": [{ "title": { "en": "Open Link", "zh": "打开链接" }, "icon": "link", "command": "open", "requirements": ["url"] }] }"#,
        ),
        (
            "mioclip.search",
            r#"{ "name": { "en": "Search", "zh": "搜索" }, "description": { "en": "Search selected text with chosen search engine", "zh": "使用自选搜索引擎搜索所选文本" }, "options": [{ "identifier": "engine", "label": { "en": "Search Engine", "zh": "搜索引擎" }, "type": "multiple", "values": ["https://www.bing.com/search?q=", "https://www.google.com/search?q=", "https://www.baidu.com/s?wd=", "https://duckduckgo.com/?q="], "value labels": ["Bing", "Google", "Baidu (百度)", "DuckDuckGo"], "default value": "https://www.bing.com/search?q=" }], "actions": [{ "title": { "en": "Search", "zh": "搜索" }, "icon": "search", "url": "{mioclip option engine}{mioclip text}", "clean query": true }] }"#,
        ),
        (
            "mioclip.copy",
            r#"{ "name": { "en": "Copy", "zh": "复制" }, "description": { "en": "Copy selected text to clipboard", "zh": "复制所选文本到剪贴板" }, "actions": [{ "title": { "en": "Copy", "zh": "复制" }, "icon": "copy", "command": "copy" }] }"#,
        ),
        (
            "mioclip.paste",
            r#"{ "name": { "en": "Paste", "zh": "粘贴" }, "description": { "en": "Paste text from clipboard", "zh": "粘贴剪贴板文本" }, "actions": [{ "title": { "en": "Paste", "zh": "粘贴" }, "icon": "paste", "command": "paste", "requirements": ["paste"] }] }"#,
        ),
        (
            "mioclip.upper",
            r#"{ "name": { "en": "Uppercase", "zh": "大写" }, "description": { "en": "Convert text to uppercase", "zh": "将选中文本转换为大写" }, "actions": [{ "title": { "en": "Uppercase", "zh": "大写" }, "icon": "upper", "command": "upper", "after": "paste-result" }] }"#,
        ),
        (
            "mioclip.lower",
            r#"{ "name": { "en": "Lowercase", "zh": "小写" }, "description": { "en": "Convert text to lowercase", "zh": "将选中文本转换为小写" }, "actions": [{ "title": { "en": "Lowercase", "zh": "小写" }, "icon": "lower", "command": "lower", "after": "paste-result" }] }"#,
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
                    state: mioclip_ext::registry::ExtensionState::Enabled,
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

pub fn allowed(settings: &Settings, selection: &Selection, is_hotkey: bool) -> bool {
    let compiled = mioclip_core::manifest::CompiledRules::from_local(
        &settings.app_rules,
        &settings.excluded_urls,
    );
    allowed_with_rules(&compiled, selection, is_hotkey)
}

/// Checks selection eligibility against the unified compiled ruleset (manual overrides + subscriptions).
pub fn allowed_with_rules(
    rules: &mioclip_core::manifest::CompiledRules,
    selection: &Selection,
    is_hotkey: bool,
) -> bool {
    if !is_hotkey {
        if rules.is_process_disabled(&selection.process) {
            tracing::info!(
                process = %selection.process,
                "selection suppressed by disabled app rule"
            );
            return false;
        }

        let website_patterns = rules.website_patterns();
        if !website_patterns.is_empty() {
            let hwnd = windows::Win32::Foundation::HWND(selection.hwnd as *mut _);
            let snap = mioclip_core::win::window_snapshot(hwnd, Some(&selection.process));
            let adapter_info = rules.browser_adapter_for(&snap);
            let is_adapter_browser = adapter_info.is_some();
            let is_browser = is_adapter_browser
                || mioclip_core::win::is_browser_window(hwnd, &selection.process);

            if is_browser {
                let (address_bar_ids, title_suffixes) = adapter_info.unwrap_or_default();
                let window_title = snap
                    .title
                    .unwrap_or_else(|| mioclip_core::win::window_title(hwnd));

                if mioclip_core::rules::is_browser_page_excluded_with(
                    None,
                    &window_title,
                    website_patterns,
                    &title_suffixes,
                ) {
                    tracing::info!(
                        title = %window_title,
                        "selection suppressed by excluded browser website rule (matched window title)"
                    );
                    return false;
                }

                let url = mioclip_core::win::active_browser_url_with(
                    hwnd,
                    &selection.process,
                    &address_bar_ids,
                    is_adapter_browser,
                );
                if mioclip_core::rules::is_browser_page_excluded_with(
                    url.as_deref(),
                    &window_title,
                    website_patterns,
                    &title_suffixes,
                ) {
                    tracing::info!(
                        url = ?url,
                        title = %window_title,
                        "selection suppressed by excluded browser website rule"
                    );
                    return false;
                }
            }
        }
    }

    true
}

pub fn match_actions(
    selection: &Selection,
    actions: &[Offer],
    options: &HashMap<String, String>,
) -> Vec<Option<LiveButton>> {
    let mut raw_entries: Vec<Option<LiveButton>> = Vec::new();

    if selection.deferred {
        // When text capture is deferred (non-UIA apps like WeChat/Notepad++),
        // only offer general text actions (Copy, Search, Translate, etc.).
        // Do not show specialized actions like "Open Link", "Email", "Path",
        // or regex-matched tools on arbitrary non-URL text.
        for (index, offer) in actions.iter().enumerate() {
            if offer.is_separator {
                raw_entries.push(None);
            } else if offer.action.matcher.is_unconditional_text()
                && offer.action.matcher.app_allows(&selection.process)
            {
                raw_entries.push(Some(LiveButton {
                    target: crate::types::LiveAction::Top(index),
                    text: String::new(),
                    full_text: String::new(),
                    process: selection.process.clone(),
                    deferred: Some(selection.process.clone()),
                    can_paste: selection.can_paste(),
                    can_cut: selection.can_cut(),
                }));
            }
        }
    } else {
        for (index, offer) in actions.iter().enumerate() {
            if offer.is_separator {
                raw_entries.push(None);
            } else {
                let effective_options = if !offer.options.is_empty() {
                    &offer.options
                } else {
                    options
                };
                let offer_ctx = Context {
                    can_cut: selection.can_cut(),
                    can_paste: selection.can_paste(),
                    options: effective_options,
                    ..Context::default()
                };
                let Some(hit) =
                    offer
                        .action
                        .matcher
                        .evaluate(&selection.text, &selection.process, &offer_ctx)
                else {
                    continue;
                };
                if matches!(
                    offer.action.kind,
                    mioclip_ext::runtime::CompiledKind::Submenu { .. }
                ) {
                    let children = match_submenu_children(selection, offer, options);
                    if !children.iter().any(Option::is_some) {
                        continue;
                    }
                }
                raw_entries.push(Some(LiveButton {
                    target: crate::types::LiveAction::Top(index),
                    text: hit.matched,
                    full_text: selection.text.clone(),
                    process: selection.process.clone(),
                    deferred: None,
                    can_paste: selection.can_paste(),
                    can_cut: selection.can_cut(),
                }));
            }
        }
    }

    raw_entries
}

/// Evaluates the child entries of a static YAML `submenu:` action against `selection`.
/// Preserves separators (dropping leading/trailing/consecutive ones).
pub fn match_submenu_children(
    selection: &Selection,
    parent_offer: &Offer,
    global_options: &HashMap<String, String>,
) -> Vec<Option<LiveButton>> {
    let mioclip_ext::runtime::CompiledKind::Submenu { items } = &parent_offer.action.kind else {
        return Vec::new();
    };
    let effective_options = if !parent_offer.options.is_empty() {
        &parent_offer.options
    } else {
        global_options
    };
    let offer_ctx = Context {
        can_cut: selection.can_cut(),
        can_paste: selection.can_paste(),
        options: effective_options,
        ..Context::default()
    };

    let mut out: Vec<Option<LiveButton>> = Vec::new();
    let mut pending_sep = false;

    for child in items {
        if matches!(child.kind, mioclip_ext::runtime::CompiledKind::Separator) {
            if out.iter().any(Option::is_some) {
                pending_sep = true;
            }
            continue;
        }
        let Some(hit) = child
            .matcher
            .evaluate(&selection.text, &selection.process, &offer_ctx)
        else {
            continue;
        };
        let child_offer = Arc::new(Offer {
            extension_id: parent_offer.extension_id.clone(),
            action: child.clone(),
            builtin: parent_offer.builtin,
            is_separator: false,
            custom_icon: None,
            options: Arc::clone(&parent_offer.options),
            boolean_options: Arc::clone(&parent_offer.boolean_options),
            number_options: Arc::clone(&parent_offer.number_options),
            item: parent_offer.item.clone(),
        });
        if matches!(
            child.kind,
            mioclip_ext::runtime::CompiledKind::Submenu { .. }
        ) {
            let nested = match_submenu_children(selection, &child_offer, global_options);
            if !nested.iter().any(Option::is_some) {
                continue;
            }
        }
        if pending_sep {
            out.push(None);
            pending_sep = false;
        }
        out.push(Some(LiveButton {
            target: crate::types::LiveAction::Inline(child_offer),
            text: hit.matched,
            full_text: selection.text.clone(),
            process: selection.process.clone(),
            deferred: None,
            can_paste: selection.can_paste(),
            can_cut: selection.can_cut(),
        }));
    }

    out
}

pub fn option_value(
    def: &mioclip_ext::model::OptionDef,
    stored: Option<&HashMap<String, String>>,
) -> String {
    use mioclip_ext::model::OptionType;
    if let Some(val) = stored
        .and_then(|m| m.get(&def.identifier))
        .filter(|v| !v.trim().is_empty())
    {
        return match &def.kind {
            OptionType::Path { .. } => mioclip_core::win::expand_env_vars(val),
            _ => val.clone(),
        };
    }

    match &def.kind {
        OptionType::Path { detect, .. } => mioclip_core::win::detect_installed_executable(
            &detect.env,
            &detect.app_names,
            detect.executable.as_deref(),
            &detect.candidates,
        )
        .or_else(|| {
            def.default_value
                .as_deref()
                .or_else(|| detect.candidates.first().map(String::as_str))
                .map(mioclip_core::win::expand_env_vars)
        })
        .unwrap_or_default(),
        OptionType::Multiple { values, .. } => def
            .default_value
            .clone()
            .or_else(|| values.first().cloned())
            .unwrap_or_default(),
        OptionType::Boolean => def.default_value.clone().unwrap_or_else(|| "0".to_string()),
        OptionType::List { .. } => def
            .default_value
            .clone()
            .unwrap_or_else(|| "[]".to_string()),
        OptionType::Range { min, integer, .. } => def.default_value.clone().unwrap_or_else(|| {
            if *integer {
                format!("{}", min.round() as i64)
            } else {
                let s = format!("{min:.6}");
                let trimmed = s.trim_end_matches('0').trim_end_matches('.');
                if trimmed == "-0" || trimmed.is_empty() {
                    "0".to_owned()
                } else {
                    trimmed.to_owned()
                }
            }
        }),
        _ => def.default_value.clone().unwrap_or_default(),
    }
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
        let Some(extension) = &entry.extension else {
            continue;
        };
        for def in &extension.options {
            if !matches!(def.kind, mioclip_ext::model::OptionType::Heading) {
                flat.insert(def.identifier.clone(), option_value(def, per));
            }
        }
    }
    flat.shrink_to_fit();
    flat
}

#[cfg(test)]
mod tests {
    use super::*;
    use mioclip_ext::registry::ExtensionState;

    #[test]
    fn compose_isolates_same_named_options_across_extensions() {
        let make_entry = |id: &str, exe_default: &str, action_default: &str| -> ExtensionEntry {
            let val = serde_json::json!({
                "name": id,
                "identifier": id,
                "options": [
                    { "identifier": "exe_path", "type": "string", "default value": exe_default },
                    { "identifier": "action", "type": "string", "default value": action_default }
                ],
                "actions": [{ "title": id, "url": "https://example.com/?q={mioclip text}" }]
            });
            let built = Extension::from_value(&val).unwrap();
            ExtensionEntry {
                path: PathBuf::from(format!("{id}.mioclipext")),
                identifier: Some(id.into()),
                state: ExtensionState::Enabled,
                warnings: Vec::new(),
                error: None,
                name: built.extension.name.clone(),
                action_count: built.extension.actions.len(),
                extension: Some(built.extension),
            }
        };

        let entries = vec![
            make_entry("ext.manggo", r"C:\Manggo\Manggo.exe", "selection-text"),
            make_entry(
                "ext.stranslate",
                r"C:\STranslate\STranslate.exe",
                "translate_force",
            ),
        ];
        let mut stored = HashMap::new();
        stored.insert(
            "ext.manggo".into(),
            HashMap::from([("exe_path".into(), r"D:\Portable\Manggo.exe".into())]),
        );

        let offers = compose(&entries, &HashMap::new(), &stored);
        assert_eq!(offers.len(), 2);
        assert_eq!(offers[0].options["exe_path"], r"D:\Portable\Manggo.exe");
        assert_eq!(offers[0].options["action"], "selection-text");
        assert_eq!(
            offers[1].options["exe_path"],
            r"C:\STranslate\STranslate.exe"
        );
        assert_eq!(offers[1].options["action"], "translate_force");
    }

    #[test]
    fn compose_expands_from_option_list_items_and_filters_empty_required() {
        let val = serde_json::json!({
            "name": "Snippets",
            "identifier": "ext.snippets",
            "icon": "fileText",
            "options": [{
                "identifier": "snippets",
                "type": "list",
                "fields": [
                    { "identifier": "icon", "type": "icon", "fallback field": "content" },
                    { "identifier": "content", "type": "string", "multiline": true, "required": true }
                ],
                "default value": [
                    { "icon": "clock", "content": "{{datetime}}" },
                    { "icon": "", "content": "  " },
                    { "icon": "", "content": "收到，谢谢！\n下一行" }
                ]
            }],
            "actions": [{
                "from option": "snippets",
                "requirements": ["paste"],
                "after": "paste-result",
                "javascript": "return mioclip.item.content;"
            }]
        });
        let built = Extension::from_value(&val).unwrap();
        let entry = ExtensionEntry {
            path: PathBuf::from("Snippets.mioclipext"),
            identifier: Some("ext.snippets".into()),
            state: ExtensionState::Enabled,
            warnings: Vec::new(),
            error: None,
            name: built.extension.name.clone(),
            action_count: built.extension.actions.len(),
            extension: Some(built.extension),
        };
        let offers = compose(&[entry], &HashMap::new(), &HashMap::new());
        assert_eq!(offers.len(), 2);
        assert_eq!(offers[0].action.icon.as_deref(), Some("clock"));
        assert_eq!(offers[0].action.title, "{{datetime}}");
        assert_eq!(offers[1].action.icon.as_deref(), Some("text:收到，谢"));
        assert_eq!(offers[1].action.title, "收到，谢谢！");
        assert_eq!(
            offers[1].item.as_ref().unwrap()["content"],
            "收到，谢谢！\n下一行"
        );
    }

    #[test]
    fn compose_skips_disabled_list_items_and_normalizes_typed_fields() {
        let val = serde_json::json!({
            "name": "TypedList",
            "identifier": "ext.typed",
            "options": [{
                "identifier": "items",
                "type": "list",
                "fields": [
                    { "identifier": "port", "type": "integer" },
                    { "identifier": "active", "type": "boolean" }
                ],
                "default value": [
                    { "enabled": false, "port": "3000", "active": "1" },
                    { "enabled": true, "port": "8080", "active": "1" }
                ]
            }],
            "actions": [{
                "from option": "items",
                "javascript": "return mioclip.item.port;"
            }]
        });
        let built = Extension::from_value(&val).unwrap();
        let entry = ExtensionEntry {
            path: PathBuf::from("TypedList.mioclipext"),
            identifier: Some("ext.typed".into()),
            state: ExtensionState::Enabled,
            warnings: Vec::new(),
            error: None,
            name: built.extension.name.clone(),
            action_count: built.extension.actions.len(),
            extension: Some(built.extension),
        };
        let offers = compose(&[entry], &HashMap::new(), &HashMap::new());
        assert_eq!(offers.len(), 1);
        let item = offers[0].item.as_ref().unwrap();
        assert_eq!(item["port"], 8080);
        assert_eq!(item["active"], true);
        assert_eq!(item["enabled"], true);
    }

    #[test]
    fn match_actions_hides_empty_submenu_and_returns_matching_children() {
        let val = serde_json::json!({
            "name": "Format",
            "submenu": [
                { "title": "Bold", "key combo": "ctrl b", "requirements": ["text", "paste"] },
                { "separator": true },
                { "title": "Copy", "command": "copy", "requirements": ["text"] }
            ]
        });
        let built = Extension::from_value(&val).unwrap();
        let entry = ExtensionEntry {
            path: PathBuf::from("Format.mioclipext"),
            identifier: Some("ext.format".into()),
            state: ExtensionState::Enabled,
            warnings: Vec::new(),
            error: None,
            name: built.extension.name.clone(),
            action_count: built.extension.actions.len(),
            extension: Some(built.extension),
        };
        let offers = compose(&[entry], &HashMap::new(), &HashMap::new());
        assert_eq!(offers.len(), 1);

        let mut sel = Selection::default();
        sel.text = "hello".into();
        sel.is_editable = false;
        let top = match_actions(&sel, &offers, &HashMap::new());
        assert_eq!(top.iter().filter(|x| x.is_some()).count(), 1);

        // Read-only selection: only "Copy" matches, so redundant separator is omitted.
        let children_ro = match_submenu_children(&sel, &offers[0], &HashMap::new());
        assert_eq!(children_ro.len(), 1);
        assert_eq!(
            children_ro[0].as_ref().unwrap().offer(&offers).unwrap().action.title,
            "Copy"
        );

        // Editable selection: Bold + separator + Copy all appear.
        sel.is_editable = true;
        let children_rw = match_submenu_children(&sel, &offers[0], &HashMap::new());
        assert_eq!(children_rw.len(), 3);
        assert!(children_rw[1].is_none());
    }
}
