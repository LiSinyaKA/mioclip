//! Subscription bridge helpers keeping HTTP I/O outside the `MODEL` mutex.

use std::sync::Mutex;

use flyclip_runtime::subscriptions::{self, FetchOutcome, PendingProbe, SyncUpdate};
use serde_json::json;

use super::MODEL;

static PENDING_PROBE: Mutex<Option<PendingProbe>> = Mutex::new(None);

fn update_priority_and_lang() -> (String, bool) {
    let m = MODEL.lock().unwrap();
    let priority = m
        .prefs
        .extra
        .get("update priority")
        .and_then(|v| v.as_str())
        .filter(|s| *s == "official")
        .unwrap_or("mirror")
        .to_string();
    (priority, m.is_english())
}

pub async fn probe(kind: String, value: String) -> Result<String, String> {
    let (priority, english) = update_priority_and_lang();
    let probed = nsh_core::prelude::blocking(move || {
        subscriptions::probe_raw_source(&kind, &value, &priority)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.format_wire())?;

    let preview = {
        let m = MODEL.lock().unwrap();
        m.subs.describe_probe(&probed, english).to_string()
    };
    *PENDING_PROBE.lock().unwrap() = Some(probed);
    Ok(preview)
}

pub fn confirm(ticket: String, selected_json: String, confirm: bool) -> String {
    let mut guard = PENDING_PROBE.lock().unwrap();
    let Some(probe) = guard.take() else {
        return if confirm {
            "Subscription preview expired".into()
        } else {
            String::new()
        };
    };
    if probe.ticket != ticket {
        return if confirm {
            "Subscription preview expired".into()
        } else {
            String::new()
        };
    }
    drop(guard);
    if !confirm {
        return String::new();
    }

    let selected: Option<Vec<String>> = if selected_json.trim().is_empty() {
        None
    } else {
        match serde_json::from_str(&selected_json) {
            Ok(ids) => Some(ids),
            Err(e) => return format!("Invalid selection payload: {e}"),
        }
    };

    let mut m = MODEL.lock().unwrap();
    if let Err(e) = m.subs.install_probe(probe, selected.as_deref()) {
        return e;
    }
    m.refresh_rules();
    String::new()
}

pub async fn sync(id: String, force: bool) -> Result<String, String> {
    let (targets, priority) = {
        let m = MODEL.lock().unwrap();
        let priority = m
            .prefs
            .extra
            .get("update priority")
            .and_then(|v| v.as_str())
            .filter(|s| *s == "official")
            .unwrap_or("mirror")
            .to_string();
        (m.subs.sync_targets(&id, force), priority)
    };

    if targets.is_empty() {
        return Ok(json!({ "changed": false }).to_string());
    }

    let updates = nsh_core::prelude::blocking(move || {
        targets
            .into_iter()
            .map(|(sub_id, url, etag)| SyncUpdate {
                id: sub_id,
                outcome: subscriptions::fetch_manifest(&url, etag.as_deref(), force, &priority),
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;

    let mut m = MODEL.lock().unwrap();
    let changed = m.subs.apply_sync_updates(updates);
    if changed {
        m.refresh_rules();
    }
    Ok(json!({ "changed": changed }).to_string())
}

pub async fn mutate(
    action: String,
    id: String,
    value: String,
    enabled: bool,
) -> Result<String, String> {
    match action.as_str() {
        "toggle" => {
            let mut m = MODEL.lock().unwrap();
            m.subs.set_enabled(&id, enabled)?;
            m.refresh_rules();
            Ok(String::new())
        }
        "toggleRule" => {
            let mut m = MODEL.lock().unwrap();
            m.subs.set_rule_enabled(&id, &value, enabled)?;
            m.refresh_rules();
            Ok(String::new())
        }
        "remove" => {
            let mut m = MODEL.lock().unwrap();
            m.subs.remove(&id)?;
            m.refresh_rules();
            Ok(String::new())
        }
        "setUrl" => {
            let clean_url =
                subscriptions::normalize_subscription_input(&value).map_err(|e| e.format_wire())?;
            let (priority, _) = update_priority_and_lang();
            let fetch_url = clean_url.clone();
            let outcome = nsh_core::prelude::blocking(move || {
                subscriptions::fetch_manifest(&fetch_url, None, true, &priority)
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.format_wire())?;

            let FetchOutcome::Updated {
                raw_json,
                manifest,
                etag,
            } = outcome
            else {
                return Err("Unexpected 304 on URL update".into());
            };
            let mut m = MODEL.lock().unwrap();
            m.subs
                .update_url(&id, &clean_url, raw_json, *manifest, etag)?;
            m.refresh_rules();
            Ok(String::new())
        }
        _ => Err("Unknown subscription action".into()),
    }
}
