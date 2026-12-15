use super::*;

#[test]
fn search_engine_survives_settings_round_trip() {
    let entries = catalog::builtin_entries();
    let mut prefs = Settings::default();
    let id = "flyclip.search";
    let engine = "https://duckduckgo.com/?q=";
    edit(
        &entries,
        &mut prefs,
        &json!([id,{"engine":engine}]).to_string(),
    )
    .unwrap();
    assert!(
        edit(
            &entries,
            &mut prefs,
            &json!([id,{"engine":"invalid"}]).to_string()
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
        .find(|e| entry_id(e) == "flyclip.search")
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
            r#"["flyclip.search",{"engine":"overwrite"}]"#
        )
        .is_err()
    );
    assert!(prefs.to_value().to_string().contains("hidden-token"));
}
