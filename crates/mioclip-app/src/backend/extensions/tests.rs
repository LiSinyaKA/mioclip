use super::*;

#[test]
fn search_engine_survives_settings_round_trip() {
    let entries = catalog::builtin_entries();
    let mut prefs = Settings::default();
    let id = "mioclip.search";
    let engine = "https://duckduckgo.com/?q=";
    edit(
        &entries,
        &mut prefs,
        &json!([id, { "engine": engine }]).to_string(),
    )
    .unwrap();
    assert!(
        edit(
            &entries,
            &mut prefs,
            &json!([id, { "engine": "invalid" }]).to_string()
        )
        .is_err()
    );
    let restored = Settings::from_value(&prefs.to_value()).0;
    let entry = entries.iter().find(|e| entry_id(e) == id).unwrap();
    assert_eq!(describe(entry, &restored)["fields"][0]["value"], engine);
    assert_eq!(
        catalog::flatten_options(&entries, &restored.extension_options)["engine"],
        engine
    );
}

#[test]
fn reorder_preserves_missing_packages() {
    let entries = catalog::builtin_entries();
    let mut prefs = Settings::default();
    let mut expected: Vec<_> = entries.iter().map(entry_id).collect();
    prefs.extension_order = expected.clone();
    prefs.extension_order.insert(1, "uninstalled".into());
    assert!(move_to(&entries, &mut prefs, &expected[0], entries.len()).is_err());
    move_to(&entries, &mut prefs, &expected[1], 0).unwrap();
    expected.swap(0, 1);
    expected.insert(1, "uninstalled".into());
    assert_eq!(
        Settings::from_value(&prefs.to_value()).0.extension_order,
        expected
    );
}

#[test]
fn secret_is_not_exposed_or_overwritten() {
    let mut entries = catalog::builtin_entries();
    let entry = entries
        .iter_mut()
        .find(|e| entry_id(e) == "mioclip.search")
        .unwrap();
    entry.extension.as_mut().unwrap().options[0].kind = OptionType::Secret;
    let mut prefs = Settings::default();
    prefs
        .extension_options
        .entry(entry_id(entry))
        .or_default()
        .insert("engine".into(), "hidden-token".into());
    assert!(!describe(entry, &prefs).to_string().contains("hidden-token"));
    assert!(
        edit(
            &entries,
            &mut prefs,
            r#"["mioclip.search",{"engine":"overwrite"}]"#
        )
        .is_err()
    );
    assert!(prefs.to_value().to_string().contains("hidden-token"));
}

#[test]
fn custom_icon_validates_svg_size_and_round_trips() {
    let entries = catalog::builtin_entries();
    let mut prefs = Settings::default();
    let id = "mioclip.copy";

    set_icon(&entries, &mut prefs, &json!([id, "sparkles"]).to_string()).unwrap();
    let entry = entries.iter().find(|e| entry_id(e) == id).unwrap();
    let desc = describe(entry, &prefs);
    assert_eq!(desc["icon"], "sparkles");
    assert_eq!(desc["customIcon"], "sparkles");

    let valid_svg = r#"<svg viewBox="0 0 24 24"><path d="M5 12h14"/></svg>"#;
    set_icon(&entries, &mut prefs, &json!([id, valid_svg]).to_string()).unwrap();
    assert_eq!(describe(entry, &prefs)["icon"], valid_svg);

    let bad_svg = "<svg viewBox=\"0 0 24 24\"><path d=\"M0 0\"/>";
    assert!(set_icon(&entries, &mut prefs, &json!([id, bad_svg]).to_string()).is_err());

    let oversized_svg = format!(
        "<svg viewBox=\"0 0 24 24\"><path d=\"{}\"/></svg>",
        "M0 0 ".repeat(2000)
    );
    assert!(oversized_svg.len() > MAX_CUSTOM_ICON_BYTES);
    assert!(
        set_icon(
            &entries,
            &mut prefs,
            &json!([id, oversized_svg]).to_string()
        )
        .is_err()
    );

    set_icon(&entries, &mut prefs, &json!([id, ""]).to_string()).unwrap();
    let reset_desc = describe(entry, &prefs);
    assert!(reset_desc["customIcon"].is_null());
    assert_eq!(reset_desc["icon"], reset_desc["defaultIcon"]);
}
