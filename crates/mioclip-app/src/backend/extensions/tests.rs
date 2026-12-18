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
fn secret_is_not_exposed_and_can_be_updated_or_cleared() {
    let mut entries = catalog::builtin_entries();
    let idx = entries
        .iter()
        .position(|e| entry_id(e) == "mioclip.search")
        .unwrap();
    entries[idx].extension.as_mut().unwrap().options[0].kind = OptionType::Secret;
    let mut prefs = Settings::default();
    prefs
        .extension_options
        .entry(entry_id(&entries[idx]))
        .or_default()
        .insert("engine".into(), "hidden-token".into());
    let desc = describe(&entries[idx], &prefs);
    assert!(!desc.to_string().contains("hidden-token"));
    assert_eq!(desc["fields"][0]["configured"], true);
    assert!(desc["fields"][0]["value"].is_null());

    edit(
        &entries,
        &mut prefs,
        r#"["mioclip.search",{"engine":"  sk-new-secret  "}]"#,
    )
    .unwrap();
    let updated_desc = describe(&entries[idx], &prefs);
    assert!(!updated_desc.to_string().contains("sk-new-secret"));
    assert_eq!(updated_desc["fields"][0]["configured"], true);
    assert_eq!(
        catalog::flatten_options(&entries, &prefs.extension_options)["engine"],
        "sk-new-secret"
    );

    edit(&entries, &mut prefs, r#"["mioclip.search",{"engine":""}]"#).unwrap();
    let cleared_desc = describe(&entries[idx], &prefs);
    assert_eq!(cleared_desc["fields"][0]["configured"], false);
    assert!(
        !prefs
            .extension_options
            .get("mioclip.search")
            .unwrap()
            .contains_key("engine")
    );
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
