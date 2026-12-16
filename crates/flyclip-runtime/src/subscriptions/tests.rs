use std::fs;

use crate::settings::Settings;
use flyclip_core::AppCaptureMode;
use flyclip_core::manifest::RuleSupportStatus;

use super::*;

#[test]
fn seed_official_manifest_parses_cleanly_with_zero_incompatibilities() {
    let dir = std::env::temp_dir().join("flyclip-subs-seed-test");
    let _ = fs::remove_dir_all(&dir);

    let mgr = SubscriptionManager::load_in(Some(dir.clone()));
    assert_eq!(mgr.records.len(), 1);
    assert_eq!(mgr.records[0].id, OFFICIAL_SUBSCRIPTION_ID);
    let manifest = &mgr.manifests[OFFICIAL_SUBSCRIPTION_ID];
    assert_eq!(manifest.items.len(), 11);
    assert!(
        manifest
            .items
            .iter()
            .all(|i| i.status == RuleSupportStatus::Supported && i.enabled)
    );

    let compiled = mgr.compile(&Settings::default());
    assert_eq!(compiled.active_rule_count(), 11);
    assert!(compiled.is_process_disabled("gameviewer.exe"));
    assert!(compiled.is_process_disabled("gameviewerserver.exe"));
    assert_eq!(
        compiled.resolve_process_mode("excel.exe"),
        Some(AppCaptureMode::PureUia)
    );
    assert_eq!(
        compiled.resolve_process_mode("winword.exe"),
        Some(AppCaptureMode::PureUia)
    );
    assert_eq!(
        compiled.clipboard_policy_for_process("acrobat.exe"),
        (Some(135), true)
    );
    assert_eq!(
        compiled.clipboard_policy_for_process("herdr-app.exe"),
        (None, false)
    );
    let mintty_policy = compiled.action_policy_for_process("mintty.exe");
    assert_eq!(
        mintty_policy.copy_shortcut,
        flyclip_core::manifest::CopyShortcut::CtrlInsert
    );
    assert_eq!(
        mintty_policy.paste_shortcut,
        flyclip_core::manifest::PasteShortcut::ShiftInsert
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn startup_sync_bypasses_ttl_while_focus_sync_respects_ttl() {
    let dir = std::env::temp_dir().join("flyclip-subs-startup-sync-test");
    let _ = fs::remove_dir_all(&dir);

    let mut mgr = SubscriptionManager::load_in(Some(dir.clone()));
    mgr.records[0].last_synced_ms = Some(now_ms());
    assert!(mgr.sync_targets("", false).is_empty());
    assert_eq!(mgr.sync_targets("@startup", false).len(), 1);
    assert_eq!(mgr.sync_targets("", true).len(), 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deleted_official_subscription_stays_deleted_across_reloads() {
    let dir = std::env::temp_dir().join("flyclip-subs-delete-test");
    let _ = fs::remove_dir_all(&dir);

    let mut mgr = SubscriptionManager::load_in(Some(dir.clone()));
    mgr.remove(OFFICIAL_SUBSCRIPTION_ID).unwrap();

    let reloaded = SubscriptionManager::load_in(Some(dir.clone()));
    assert!(reloaded.records.is_empty());
    assert_eq!(
        reloaded.compile(&Settings::default()).active_rule_count(),
        0
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn toggle_rule_and_preserve_cache_on_upgrade_required_sync_error() {
    let dir = std::env::temp_dir().join("flyclip-subs-toggle-test");
    let _ = fs::remove_dir_all(&dir);

    let mut mgr = SubscriptionManager::load_in(Some(dir.clone()));
    mgr.set_rule_enabled(OFFICIAL_SUBSCRIPTION_ID, "herdr-terminal", false)
        .unwrap();
    let compiled = mgr.compile(&Settings::default());
    assert_eq!(compiled.active_rule_count(), 10);
    assert_eq!(
        compiled.clipboard_policy_for_process("herdr-app.exe"),
        (None, true)
    );

    mgr.apply_sync_updates(vec![SyncUpdate {
        id: OFFICIAL_SUBSCRIPTION_ID.into(),
        outcome: Err(RuleFetchError {
            code: "UPGRADE_REQUIRED",
            message: "Rule format v2 requires newer FlyClip".into(),
        }),
    }]);

    let reloaded = SubscriptionManager::load_in(Some(dir.clone()));
    assert_eq!(
        reloaded.records[0].last_error_code.as_deref(),
        Some("UPGRADE_REQUIRED")
    );
    // Existing healthy cached rules continue working despite remote v2 error.
    assert_eq!(
        reloaded.compile(&Settings::default()).active_rule_count(),
        10
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deep_link_and_candidate_mirror_order() {
    let url = normalize_subscription_input(
            "flyclip://subscribe-rules?url=https%3A%2F%2Fraw.githubusercontent.com%2Fflyclip-app%2Fflyclip-rules%2Fmain%2Frules%2Fofficial.json",
        )
        .unwrap();
    assert_eq!(url, OFFICIAL_RULES_URL);

    let mirror_order = candidate_urls(&url, "mirror");
    assert!(mirror_order[0].starts_with("https://gh-proxy.com/"));
    assert!(mirror_order[1].starts_with("https://gh-proxy.org/"));
    assert_eq!(mirror_order[2], OFFICIAL_RULES_URL);

    let official_order = candidate_urls(&url, "official");
    assert_eq!(official_order[0], OFFICIAL_RULES_URL);
    assert!(official_order[1].starts_with("https://gh-proxy.com/"));
}
