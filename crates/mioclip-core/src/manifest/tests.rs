use super::*;
use crate::rules::{AppCaptureMode, AppRule};

#[test]
fn manifest_major_version_requires_upgrade() {
    let raw = r#"{
          "schema": "mioclip.rules/v2",
          "id": "future-pack",
          "name": "Future Pack",
          "version": "2.0.0",
          "rules": []
        }"#;
    let err = parse_and_validate_manifest(raw, "0.1.0").unwrap_err();
    assert_eq!(err.code, RuleErrorCode::UpgradeRequired);
}

#[test]
fn manifest_min_app_version_requires_upgrade() {
    let raw = r#"{
          "schema": "mioclip.rules/v1",
          "id": "newer-app-pack",
          "name": { "zh": "新版规则", "en": "Newer Pack" },
          "version": "1.0.0",
          "minAppVersion": "9.0.0",
          "rules": []
        }"#;
    let err = parse_and_validate_manifest(raw, "0.1.0").unwrap_err();
    assert_eq!(err.code, RuleErrorCode::UpgradeRequired);
    assert_eq!(err.required_version.as_deref(), Some("9.0.0"));
}

#[test]
fn mixed_v1_manifest_keeps_healthy_rules_active_while_flagging_future_items() {
    let raw = r#"{
          "schema": "mioclip.rules/v1",
          "id": "mixed-compat",
          "name": "Mixed Rules",
          "version": "1.2.0",
          "unknownManifestField": { "ok": true },
          "rules": [
            {
              "id": "office-uia",
              "name": "Office",
              "kind": "app",
              "match": { "process": ["excel.exe"] },
              "mode": "pure_uia",
              "unknownField": 42
            },
            {
              "id": "future-api",
              "name": "Future API Rule",
              "kind": "adapter",
              "apiVersion": 2,
              "match": { "process": ["foo.exe"] },
              "adapter": { "editable": "always" }
            },
            {
              "id": "future-min-app",
              "name": "Future App Rule",
              "kind": "website",
              "minAppVersion": "9.9.0",
              "patterns": ["example.com"]
            },
            {
              "id": "future-kind",
              "name": "Unknown Kind Rule",
              "kind": "js_script",
              "script": "console.log(1)"
            }
          ]
        }"#;

    let manifest = parse_and_validate_manifest_for_platform(raw, "0.1.0", RulePlatform::Windows)
        .expect("should parse v1 manifest");
    assert_eq!(manifest.items.len(), 4);
    assert_eq!(manifest.items[0].status, RuleSupportStatus::Supported);
    assert!(manifest.items[0].is_active());
    assert_eq!(manifest.items[1].status, RuleSupportStatus::UpgradeRequired);
    assert!(!manifest.items[1].is_active());
    assert_eq!(manifest.items[2].status, RuleSupportStatus::UpgradeRequired);
    assert_eq!(manifest.items[3].status, RuleSupportStatus::UpgradeRequired);

    let compiled = CompiledRules::compile(&[], &[], &manifest.items);
    assert_eq!(
        compiled.resolve_process_mode("EXCEL.EXE"),
        Some(AppCaptureMode::PureUia)
    );
    assert_eq!(compiled.active_rule_count(), 1);
}

#[test]
fn compiled_rules_resolve_overrides_and_adapter_profiles() {
    let raw = r#"{
          "schema": "mioclip.rules/v1",
          "id": "core-adapters",
          "name": "Adapters",
          "version": "1.0.0",
          "rules": [
            {
              "id": "image-viewers",
              "name": "Images",
              "kind": "adapter",
              "match": [
                { "process": ["honeyview.exe"] },
                { "windowClass": ["wechatimagepreviewwnd"] },
                { "windowTitle": ["图片查看器"] }
              ],
              "adapter": { "editable": "never" }
            },
            {
              "id": "file-managers",
              "name": "Files",
              "kind": "adapter",
              "match": { "process": ["explorer.exe", "totalcmd64.exe"] },
              "adapter": { "suppressNonIbeam": true, "editable": "win32_edit_only" }
            },
            {
              "id": "office",
              "name": "Office",
              "kind": "app",
              "match": { "process": ["wps.exe"] },
              "mode": "pure_uia"
            },
            {
              "id": "pdf",
              "name": "PDF",
              "kind": "adapter",
              "match": { "process": ["wps.exe", "acrobat.exe"] },
              "adapter": { "cursorExempt": true, "stagedWriteMs": 135 }
            },
            {
              "id": "herdr",
              "name": "Herdr",
              "kind": "adapter",
              "match": { "process": ["herdr-app.exe"] },
              "adapter": {
                "uia": "skip",
                "autoCopyMs": 160,
                "allowCtrlC": false,
                "allowDeferred": false,
                "editable": "client_cursors",
                "editableCursors": ["ibeam", "arrow", "hidden"],
                "clientAreaOnly": true
              }
            },
            {
              "id": "editors",
              "name": "Editors",
              "kind": "adapter",
              "match": { "process": ["code.exe"] },
              "adapter": { "editable": "always" }
            }
          ]
        }"#;
    let manifest =
        parse_and_validate_manifest_for_platform(raw, "0.1.0", RulePlatform::Windows).unwrap();
    let compiled = CompiledRules::compile(
        &[AppRule::disabled("code.exe")],
        &["!docs.figma.com".into()],
        &manifest.items,
    );

    // User local rule wins over subscription
    assert_eq!(
        compiled.resolve_process_mode("code.exe"),
        Some(AppCaptureMode::Disabled)
    );

    // wps.exe gets both pure_uia and pdf staged write
    let wps = compiled.resolve_capture_profile(
        &WindowSnapshot::from_process("wps.exe"),
        None,
        None,
        None,
        None,
    );
    assert_eq!(wps.mode, Some(AppCaptureMode::PureUia));
    assert!(wps.cursor_exempt);
    assert_eq!(wps.staged_write_ms, Some(135));

    // Herdr adapter
    let herdr = compiled.resolve_capture_profile(
        &WindowSnapshot::from_process("Herdr-App.exe"),
        None,
        None,
        None,
        None,
    );
    assert!(herdr.uia_skip);
    assert_eq!(herdr.auto_copy_ms, Some(160));
    assert!(!herdr.allow_ctrl_c);
    assert!(!herdr.allow_deferred);
    assert_eq!(herdr.editable, EditablePolicy::ClientCursors);
    assert!(herdr.client_area_only);

    // Exact title "图片查看器" matches Never; "图片查看器.md - VS Code" in code.exe does not
    let viewer_snap = WindowSnapshot {
        process: "wechat.exe".into(),
        class_name: Some("wechatimagepreviewwnd".into()),
        title: Some("图片查看器".into()),
        ..Default::default()
    };
    let viewer = compiled.resolve_capture_profile(&viewer_snap, None, None, None, None);
    assert_eq!(viewer.editable, EditablePolicy::Never);

    let vscode_doc = WindowSnapshot {
        process: "code.exe".into(),
        class_name: Some("chrome_widgetwin_1".into()),
        title: Some("图片查看器.md - Visual Studio Code".into()),
        ..Default::default()
    };
    let vs = compiled.resolve_capture_profile(&vscode_doc, None, None, None, None);
    assert_eq!(vs.editable, EditablePolicy::Always);
}

#[test]
fn remote_and_office_adapters_and_unknown_place_compat() {
    let raw = r#"{
          "schema": "mioclip.rules/v1",
          "id": "office-remote",
          "name": "Office and Remote",
          "version": "1.1.0",
          "rules": [
            {
              "id": "remote-control-apps",
              "name": "Remote",
              "kind": "app",
              "match": { "process": ["gameviewer.exe", "gameviewerserver.exe"] },
              "mode": "disabled"
            },
            {
              "id": "office-docs-slides",
              "name": "Docs",
              "kind": "adapter",
              "match": { "process": ["winword.exe", "powerpnt.exe", "wps.exe", "wpp.exe"] },
              "adapter": {
                "mode": "pure_uia",
                "preferPlace": "below",
                "editable": "client_cursors",
                "editableCursors": ["ibeam"],
                "clientAreaOnly": true
              }
            },
            {
              "id": "office-spreadsheets",
              "name": "Sheets",
              "kind": "adapter",
              "match": { "process": ["excel.exe", "et.exe"] },
              "adapter": {
                "mode": "pure_uia",
                "suppressNonIbeam": true,
                "preferPlace": "below",
                "editable": "client_cursors",
                "editableCursors": ["ibeam"],
                "clientAreaOnly": true
              }
            },
            {
              "id": "future-place",
              "name": "Future Place",
              "kind": "adapter",
              "match": { "process": ["foo.exe"] },
              "adapter": { "preferPlace": "side_dock" }
            }
          ]
        }"#;
    let manifest =
        parse_and_validate_manifest_for_platform(raw, "0.1.0", RulePlatform::Windows).unwrap();
    assert_eq!(manifest.items[0].status, RuleSupportStatus::Supported);
    assert_eq!(manifest.items[1].status, RuleSupportStatus::Supported);
    assert_eq!(manifest.items[2].status, RuleSupportStatus::Supported);
    assert_eq!(manifest.items[3].status, RuleSupportStatus::UpgradeRequired);

    let compiled = CompiledRules::compile(&[], &[], &manifest.items);
    assert!(compiled.is_process_disabled("GameViewer.exe"));
    assert!(compiled.is_process_disabled("gameviewerserver.exe"));

    let word = compiled.resolve_capture_profile(
        &WindowSnapshot::from_process("WINWORD.EXE"),
        None,
        None,
        None,
        None,
    );
    assert_eq!(word.mode, Some(AppCaptureMode::PureUia));
    assert_eq!(word.prefer_place, BarPlacePolicy::Below);
    assert_eq!(word.editable, EditablePolicy::ClientCursors);
    assert_eq!(word.editable_cursors, vec![CursorKind::Ibeam]);
    assert!(word.client_area_only);
    assert!(!word.suppress_non_ibeam);

    let excel = compiled.resolve_capture_profile(
        &WindowSnapshot::from_process("EXCEL.EXE"),
        None,
        None,
        None,
        None,
    );
    assert_eq!(excel.mode, Some(AppCaptureMode::PureUia));
    assert_eq!(excel.prefer_place, BarPlacePolicy::Below);
    assert!(excel.suppress_non_ibeam);
}

#[test]
fn platform_isolation_filters_rules_and_defaults_safely() {
    let raw = r#"{
      "schema": "mioclip.rules/v1",
      "id": "multi-os",
      "name": "Multi OS",
      "version": "1.0.0",
      "platforms": ["windows"],
      "rules": [
        { "id": "win-inherited", "name": "Win", "kind": "app", "match": { "process": ["a.exe"] }, "mode": "disabled" },
        { "id": "mac-override", "name": "Mac", "kind": "app", "platforms": ["macos"], "match": { "process": ["com.apple.Preview"] }, "mode": "disabled" },
        { "id": "linux-override", "name": "Linux", "kind": "app", "platforms": ["linux"], "match": { "process": ["gedit"] }, "mode": "disabled" }
      ]
    }"#;
    let win =
        parse_and_validate_manifest_for_platform(raw, "0.1.6", RulePlatform::Windows).unwrap();
    assert_eq!(win.items.len(), 1);
    assert_eq!(win.items[0].id, "win-inherited");

    let mac = parse_and_validate_manifest_for_platform(raw, "0.1.6", RulePlatform::Macos).unwrap();
    assert_eq!(mac.items.len(), 1);
    assert_eq!(mac.items[0].id, "mac-override");

    let linux =
        parse_and_validate_manifest_for_platform(raw, "0.1.6", RulePlatform::Linux).unwrap();
    assert_eq!(linux.items.len(), 1);
    assert_eq!(linux.items[0].id, "linux-override");

    // Without top-level or item-level platforms: website applies everywhere, app defaults to Windows.
    let implicit = r#"{
      "schema": "mioclip.rules/v1",
      "id": "implicit-os",
      "name": "Implicit OS",
      "version": "1.0.0",
      "rules": [
        { "id": "site-all", "name": "Site", "kind": "website", "patterns": ["figma.com"] },
        { "id": "app-win", "name": "App", "kind": "app", "match": { "process": ["notepad.exe"] }, "mode": "pure_uia" }
      ]
    }"#;
    let mac_imp =
        parse_and_validate_manifest_for_platform(implicit, "0.1.6", RulePlatform::Macos).unwrap();
    assert_eq!(mac_imp.items.len(), 1);
    assert_eq!(mac_imp.items[0].id, "site-all");

    let win_imp =
        parse_and_validate_manifest_for_platform(implicit, "0.1.6", RulePlatform::Windows).unwrap();
    assert_eq!(win_imp.items.len(), 2);
}

#[test]
fn negative_matchers_priority_shortcuts_triggers_and_insets_work() {
    let raw = r#"{
          "schema": "mioclip.rules/v1",
          "id": "advanced-rules",
          "name": "Advanced Rules",
          "version": "1.2.0",
          "rules": [
            {
              "id": "base-terminal",
              "name": "Base Terminal",
              "kind": "adapter",
              "priority": 0,
              "match": {
                "process": ["mintty.exe", "windowsterminal.exe"],
                "excludeWindowTitle": ["*Password*"]
              },
              "adapter": {
                "allowCtrlC": false,
                "copyShortcut": "ctrl+insert",
                "pasteShortcut": "shift+insert",
                "pasteSettleMs": 220,
                "disableTriggers": ["hold"],
                "clientInsets": { "top": 40 }
              }
            },
            {
              "id": "override-terminal",
              "name": "Override Terminal",
              "kind": "adapter",
              "priority": 10,
              "match": { "process": ["windowsterminal.exe"] },
              "adapter": {
                "allowCtrlC": true,
                "copyShortcut": "ctrl+shift+c",
                "pasteShortcut": "ctrl+shift+v",
                "disableTriggers": ["double_click"],
                "clientInsets": { "top": 48 }
              }
            },
            {
              "id": "negative-only-invalid",
              "name": "Negative Only",
              "kind": "app",
              "match": { "excludeProcess": ["notepad.exe"] },
              "mode": "disabled"
            },
            {
              "id": "future-shortcut",
              "name": "Future Shortcut",
              "kind": "adapter",
              "match": { "process": ["foo.exe"] },
              "adapter": { "copyShortcut": "alt+shift+y" }
            },
            {
              "id": "future-trigger",
              "name": "Future Trigger",
              "kind": "adapter",
              "match": { "process": ["bar.exe"] },
              "adapter": { "disableTriggers": ["triple_click"] }
            },
            {
              "id": "bad-insets",
              "name": "Bad Insets",
              "kind": "adapter",
              "match": { "process": ["baz.exe"] },
              "adapter": { "clientInsets": { "top": -10 } }
            }
          ]
        }"#;

    let manifest =
        parse_and_validate_manifest_for_platform(raw, "0.1.0", RulePlatform::Windows).unwrap();
    assert_eq!(manifest.items[0].status, RuleSupportStatus::Supported);
    assert_eq!(manifest.items[1].status, RuleSupportStatus::Supported);
    assert_eq!(manifest.items[2].status, RuleSupportStatus::Unsupported);
    assert_eq!(manifest.items[3].status, RuleSupportStatus::UpgradeRequired);
    assert_eq!(manifest.items[4].status, RuleSupportStatus::UpgradeRequired);
    assert_eq!(manifest.items[5].status, RuleSupportStatus::Unsupported);

    let compiled = CompiledRules::compile(&[], &[], &manifest.items);

    let mintty = compiled.resolve_capture_profile(
        &WindowSnapshot::from_process("mintty.exe"),
        None,
        None,
        None,
        None,
    );
    // Since base-terminal has both allowCtrlC: false and copyShortcut: "ctrl+insert",
    // allowCtrlC: false keeps copy disabled while retaining its custom paste shortcut.
    assert!(!mintty.allow_ctrl_c);
    assert_eq!(mintty.copy_shortcut, CopyShortcut::None);
    assert_eq!(mintty.paste_shortcut, PasteShortcut::ShiftInsert);
    assert_eq!(mintty.paste_settle_ms, Some(220));
    assert_eq!(mintty.disable_triggers, vec![RuleTriggerKind::Hold]);
    assert_eq!(
        mintty.client_insets,
        WindowInsets {
            top: 40,
            right: 0,
            bottom: 0,
            left: 0
        }
    );

    let wt = compiled.resolve_capture_profile(
        &WindowSnapshot::from_process("windowsterminal.exe"),
        None,
        None,
        None,
        None,
    );
    assert!(wt.allow_ctrl_c);
    assert_eq!(wt.copy_shortcut, CopyShortcut::CtrlShiftC);
    assert_eq!(wt.paste_shortcut, PasteShortcut::CtrlShiftV);
    assert_eq!(wt.paste_settle_ms, Some(220));
    assert_eq!(
        wt.disable_triggers,
        vec![RuleTriggerKind::DoubleClick, RuleTriggerKind::Hold]
    );
    assert_eq!(wt.client_insets.top, 48);

    let wt_password = compiled.resolve_capture_profile(
        &WindowSnapshot {
            process: "windowsterminal.exe".into(),
            title: Some("Enter Password".into()),
            ..Default::default()
        },
        None,
        None,
        None,
        None,
    );
    // Only override-terminal matched; base-terminal was excluded by excludeWindowTitle
    assert_eq!(
        wt_password.disable_triggers,
        vec![RuleTriggerKind::DoubleClick]
    );
    assert_eq!(wt_password.paste_settle_ms, None);
}
