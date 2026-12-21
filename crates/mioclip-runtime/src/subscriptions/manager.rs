use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use mioclip_core::AppCaptureMode;
use mioclip_core::manifest::{
    CURRENT_APP_VERSION, CompiledRules, ResolvedRuleItem, ResolvedRuleManifest, RuleSupportStatus,
    is_newer_manifest_version, parse_and_validate_manifest,
};
use serde_json::{Value, json};

use crate::settings::{self, Settings};

use super::{
    DEFAULT_TTL_SEC, FetchOutcome, MAX_TTL_SEC, MIN_TTL_SEC, OFFICIAL_RULES_URL,
    OFFICIAL_SUBSCRIPTION_ID, PendingProbe, RuleSubscriptionRecord, SEED_OFFICIAL_MANIFEST,
    SubscriptionStoreFile, SyncUpdate, now_ms, write_atomic,
};

/// Typed rule summary emitted directly for UI snapshots without JSON round-trips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleItemSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub mode: Option<String>,
    pub enabled: bool,
    pub status: String,
    pub compat_reason: Option<String>,
    pub required_version: Option<String>,
    pub summary: String,
}

/// Typed subscription summary emitted directly for UI snapshots without JSON round-trips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSubscriptionSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: Option<String>,
    pub homepage: Option<String>,
    pub version: String,
    pub url: Option<String>,
    pub is_local: bool,
    pub enabled: bool,
    pub last_synced_ms: Option<u64>,
    pub last_error: Option<String>,
    pub last_error_code: Option<String>,
    pub active_count: usize,
    pub total_count: usize,
    pub incompatible_count: usize,
    pub rules: Vec<RuleItemSummary>,
}

/// Manages rule subscriptions, disk cache, and compiled runtime rules on disk.
#[derive(Debug)]
pub struct SubscriptionManager {
    base_dir: Option<PathBuf>,
    pub(super) records: Vec<RuleSubscriptionRecord>,
    pub(super) manifests: HashMap<String, ResolvedRuleManifest>,
}

impl SubscriptionManager {
    /// Loads subscriptions from `%LOCALAPPDATA%\com.unifan.mioclip` (or seeds official rules on first run).
    pub fn load() -> Self {
        Self::load_in(settings::config_dir())
    }

    /// Loads or initializes subscriptions in `base_dir` (exposed for isolated unit tests).
    pub fn load_in(base_dir: Option<PathBuf>) -> Self {
        let Some(dir) = base_dir else {
            let mut mgr = Self {
                base_dir: None,
                records: Vec::new(),
                manifests: HashMap::new(),
            };
            mgr.seed_in_memory();
            return mgr;
        };

        let index_path = dir.join("rule_subscriptions.json");
        let cache_dir = dir.join("local").join("rules_cache");

        if !index_path.exists() {
            let mut mgr = Self {
                base_dir: Some(dir),
                records: Vec::new(),
                manifests: HashMap::new(),
            };
            if let Ok(manifest) =
                parse_and_validate_manifest(SEED_OFFICIAL_MANIFEST, CURRENT_APP_VERSION)
            {
                let disabled_rule_ids = manifest
                    .items
                    .iter()
                    .filter(|i| !i.enabled_by_default)
                    .map(|i| i.id.clone())
                    .collect();
                mgr.records.push(RuleSubscriptionRecord {
                    id: OFFICIAL_SUBSCRIPTION_ID.into(),
                    url: Some(OFFICIAL_RULES_URL.into()),
                    enabled: true,
                    disabled_rule_ids,
                    etag: None,
                    last_synced_ms: None,
                    last_error: None,
                    last_error_code: None,
                });
                mgr.manifests
                    .insert(OFFICIAL_SUBSCRIPTION_ID.into(), manifest);
                let _ = write_atomic(
                    &cache_dir.join(format!("{OFFICIAL_SUBSCRIPTION_ID}.json")),
                    SEED_OFFICIAL_MANIFEST.as_bytes(),
                );
                let _ = mgr.persist_index();
            }
            return mgr;
        }

        let store: SubscriptionStoreFile = match fs::read_to_string(&index_path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(e) => {
                tracing::warn!("failed to read {}: {e}", index_path.display());
                SubscriptionStoreFile::default()
            }
        };

        let mut mgr = Self {
            base_dir: Some(dir),
            records: store.subscriptions,
            manifests: HashMap::new(),
        };

        let mut upgraded_seed = false;
        for rec in &mut mgr.records {
            let is_local = rec.url.is_none();
            let cache_path = manifest_path_in(&mgr.base_dir.clone().unwrap(), &rec.id, is_local);
            match fs::read_to_string(&cache_path) {
                Ok(raw) => match parse_and_validate_manifest(&raw, CURRENT_APP_VERSION) {
                    Ok(mut manifest) => {
                        if rec.id == OFFICIAL_SUBSCRIPTION_ID
                            && let Ok(seed) = parse_and_validate_manifest(
                                SEED_OFFICIAL_MANIFEST,
                                CURRENT_APP_VERSION,
                            )
                            && is_newer_manifest_version(&seed.version, &manifest.version)
                        {
                            manifest = seed;
                            let _ = write_atomic(&cache_path, SEED_OFFICIAL_MANIFEST.as_bytes());
                            rec.etag = None;
                            rec.last_error = None;
                            rec.last_error_code = None;
                            upgraded_seed = true;
                        }
                        let disabled: HashSet<&str> =
                            rec.disabled_rule_ids.iter().map(String::as_str).collect();
                        for item in &mut manifest.items {
                            item.enabled = item.status == RuleSupportStatus::Supported
                                && !disabled.contains(item.id.as_str());
                        }
                        mgr.manifests.insert(rec.id.clone(), manifest);
                    }
                    Err(err) => {
                        rec.last_error = Some(err.message);
                        rec.last_error_code = Some(err.code.as_str().into());
                    }
                },
                Err(_) if rec.id == OFFICIAL_SUBSCRIPTION_ID => {
                    if let Ok(mut manifest) =
                        parse_and_validate_manifest(SEED_OFFICIAL_MANIFEST, CURRENT_APP_VERSION)
                    {
                        let disabled: HashSet<&str> =
                            rec.disabled_rule_ids.iter().map(String::as_str).collect();
                        for item in &mut manifest.items {
                            item.enabled = item.status == RuleSupportStatus::Supported
                                && !disabled.contains(item.id.as_str());
                        }
                        let _ = write_atomic(&cache_path, SEED_OFFICIAL_MANIFEST.as_bytes());
                        mgr.manifests.insert(rec.id.clone(), manifest);
                    }
                }
                Err(_) => {}
            }
        }
        let _ = cache_dir;
        if upgraded_seed {
            let _ = mgr.persist_index();
        }

        mgr
    }

    fn seed_in_memory(&mut self) {
        if let Ok(manifest) =
            parse_and_validate_manifest(SEED_OFFICIAL_MANIFEST, CURRENT_APP_VERSION)
        {
            self.records.push(RuleSubscriptionRecord {
                id: OFFICIAL_SUBSCRIPTION_ID.into(),
                url: Some(OFFICIAL_RULES_URL.into()),
                enabled: true,
                disabled_rule_ids: Vec::new(),
                etag: None,
                last_synced_ms: None,
                last_error: None,
                last_error_code: None,
            });
            self.manifests
                .insert(OFFICIAL_SUBSCRIPTION_ID.into(), manifest);
        }
    }

    fn manifest_path(&self, id: &str, is_local: bool) -> Option<PathBuf> {
        self.base_dir
            .as_ref()
            .map(|d| manifest_path_in(d, id, is_local))
    }

    fn cache_path(&self, id: &str) -> Option<PathBuf> {
        self.manifest_path(id, false)
    }

    fn persist_index(&self) -> Result<(), String> {
        let Some(dir) = &self.base_dir else {
            return Ok(());
        };
        let payload = SubscriptionStoreFile {
            initialized: true,
            subscriptions: self.records.clone(),
        };
        let text = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        write_atomic(&dir.join("rule_subscriptions.json"), &text).map_err(|e| e.to_string())
    }

    /// Compiles manual local rules together with all enabled, supported subscribed rules.
    pub fn compile(&self, settings: &Settings) -> CompiledRules {
        let mut active_items: Vec<ResolvedRuleItem> = Vec::new();
        for rec in &self.records {
            if !rec.enabled {
                continue;
            }
            if let Some(manifest) = self.manifests.get(&rec.id) {
                for item in &manifest.items {
                    if item.is_active() {
                        active_items.push(item.clone());
                    }
                }
            }
        }
        CompiledRules::compile(&settings.app_rules, &settings.excluded_urls, &active_items)
    }

    /// Snapshots due (or forced/startup) sync targets so HTTP requests run outside any mutex.
    pub fn sync_targets(
        &self,
        only_id: &str,
        force: bool,
    ) -> Vec<(String, String, Option<String>)> {
        let is_startup = only_id == "@startup";
        let target_id = if is_startup { "" } else { only_id };
        let now = now_ms();
        let mut targets = Vec::new();
        for rec in &self.records {
            if !target_id.is_empty() && rec.id != target_id {
                continue;
            }
            if target_id.is_empty() && !rec.enabled {
                continue;
            }
            let Some(url) = &rec.url else {
                continue;
            };
            let has_cache = self.manifests.contains_key(&rec.id);
            if has_cache && !force && !is_startup {
                let ttl_sec = self
                    .manifests
                    .get(&rec.id)
                    .and_then(|m| m.ttl_sec)
                    .unwrap_or(DEFAULT_TTL_SEC)
                    .clamp(MIN_TTL_SEC, MAX_TTL_SEC);
                if let Some(last) = rec.last_synced_ms
                    && now.saturating_sub(last) < ttl_sec * 1_000
                {
                    continue;
                }
            }
            let etag = if has_cache { rec.etag.clone() } else { None };
            targets.push((rec.id.clone(), url.clone(), etag));
        }
        targets
    }

    /// Applies completed HTTP fetch outcomes without losing working caches on remote errors.
    pub fn apply_sync_updates(&mut self, updates: Vec<SyncUpdate>) -> bool {
        if updates.is_empty() {
            return false;
        }
        let now = now_ms();
        let mut changed = false;

        for update in updates {
            let Some(rec_idx) = self.records.iter().position(|r| r.id == update.id) else {
                continue;
            };
            match update.outcome {
                Ok(FetchOutcome::NotModified) => {
                    let rec = &mut self.records[rec_idx];
                    rec.last_synced_ms = Some(now);
                    rec.last_error = None;
                    rec.last_error_code = None;
                    changed = true;
                }
                Ok(FetchOutcome::Updated {
                    raw_json,
                    mut manifest,
                    etag,
                }) => {
                    let keep_newer_local = update.id == OFFICIAL_SUBSCRIPTION_ID
                        && self.manifests.get(&update.id).is_some_and(|existing| {
                            is_newer_manifest_version(&existing.version, &manifest.version)
                        });
                    if keep_newer_local {
                        let rec = &mut self.records[rec_idx];
                        rec.last_synced_ms = Some(now);
                        rec.last_error = None;
                        rec.last_error_code = None;
                        changed = true;
                        continue;
                    }
                    let cache_path = self.cache_path(&manifest.id);
                    if let Some(path) = cache_path {
                        let _ = write_atomic(&path, raw_json.as_bytes());
                    }
                    let rec = &mut self.records[rec_idx];
                    let disabled: HashSet<&str> =
                        rec.disabled_rule_ids.iter().map(String::as_str).collect();
                    for item in &mut manifest.items {
                        item.enabled = item.status == RuleSupportStatus::Supported
                            && !disabled.contains(item.id.as_str());
                    }
                    rec.etag = etag;
                    rec.last_synced_ms = Some(now);
                    rec.last_error = None;
                    rec.last_error_code = None;
                    let key = rec.id.clone();
                    self.manifests.insert(key, *manifest);
                    changed = true;
                }
                Err(err) => {
                    let rec = &mut self.records[rec_idx];
                    rec.last_error = Some(err.message);
                    rec.last_error_code = Some(err.code.into());
                    changed = true;
                }
            }
        }

        if changed {
            let _ = self.persist_index();
        }
        changed
    }

    /// Saves a confirmed probe result with user-selected rule IDs.
    pub fn install_probe(
        &mut self,
        mut probe: PendingProbe,
        selected_ids: Option<&[String]>,
    ) -> Result<(), String> {
        let selected_set: Option<HashSet<&str>> =
            selected_ids.map(|ids| ids.iter().map(String::as_str).collect());
        let mut disabled_rule_ids = Vec::new();
        for item in &mut probe.manifest.items {
            if item.status != RuleSupportStatus::Supported {
                item.enabled = false;
                continue;
            }
            let checked = match &selected_set {
                Some(set) => set.contains(item.id.as_str()),
                None => item.enabled_by_default,
            };
            item.enabled = checked;
            if !checked {
                disabled_rule_ids.push(item.id.clone());
            }
        }

        let id = probe.manifest.id.clone();
        let is_local = probe.source_url.is_none();
        if let Some(path) = self.manifest_path(&id, is_local) {
            write_atomic(&path, probe.raw_json.as_bytes()).map_err(|e| e.to_string())?;
        }
        if let Some(other) = self.manifest_path(&id, !is_local) {
            let _ = fs::remove_file(other);
        }

        let rec = RuleSubscriptionRecord {
            id: id.clone(),
            url: probe.source_url,
            enabled: true,
            disabled_rule_ids,
            etag: probe.etag,
            last_synced_ms: Some(now_ms()),
            last_error: None,
            last_error_code: None,
        };
        if let Some(existing) = self.records.iter_mut().find(|r| r.id == id) {
            *existing = rec;
        } else {
            self.records.push(rec);
        }
        self.manifests.insert(id, probe.manifest);
        self.persist_index()
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| "Unknown subscription".to_string())?;
        rec.enabled = enabled;
        self.persist_index()
    }

    pub fn set_rule_enabled(
        &mut self,
        sub_id: &str,
        rule_id: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == sub_id)
            .ok_or_else(|| "Unknown subscription".to_string())?;
        rec.disabled_rule_ids.retain(|id| id != rule_id);
        if !enabled {
            rec.disabled_rule_ids.push(rule_id.to_string());
        }
        if let Some(manifest) = self.manifests.get_mut(sub_id)
            && let Some(item) = manifest.items.iter_mut().find(|i| i.id == rule_id)
            && item.status == RuleSupportStatus::Supported
        {
            item.enabled = enabled;
        }
        self.persist_index()
    }

    pub fn update_url(
        &mut self,
        id: &str,
        new_url: &str,
        raw_json: String,
        mut manifest: ResolvedRuleManifest,
        etag: Option<String>,
    ) -> Result<(), String> {
        if manifest.id != id {
            return Err(format!(
                "Manifest id {:?} does not match {:?}",
                manifest.id, id
            ));
        }
        if let Some(p) = self.manifest_path(id, false) {
            write_atomic(&p, raw_json.as_bytes()).map_err(|e| e.to_string())?;
        }
        if let Some(local_old) = self.manifest_path(id, true) {
            let _ = fs::remove_file(local_old);
        }
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| "Unknown subscription".to_string())?;
        let disabled: HashSet<&str> = rec.disabled_rule_ids.iter().map(String::as_str).collect();
        for item in &mut manifest.items {
            item.enabled =
                item.status == RuleSupportStatus::Supported && !disabled.contains(item.id.as_str());
        }
        rec.url = Some(new_url.to_string());
        rec.etag = etag;
        rec.last_synced_ms = Some(now_ms());
        rec.last_error = None;
        rec.last_error_code = None;
        self.manifests.insert(id.to_string(), manifest);
        self.persist_index()
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let before = self.records.len();
        self.records.retain(|r| r.id != id);
        if self.records.len() == before {
            return Err("Unknown subscription".into());
        }
        self.manifests.remove(id);
        if let Some(path) = self.manifest_path(id, false) {
            let _ = fs::remove_file(path);
        }
        if let Some(path) = self.manifest_path(id, true) {
            let _ = fs::remove_file(path);
        }
        self.persist_index()
    }

    /// Serializes a preview payload for a newly probed subscription manifest.
    pub fn describe_probe(&self, probe: &PendingProbe, english: bool) -> Value {
        let existing = self.manifests.get(&probe.manifest.id);
        describe_manifest_fields(
            &probe.manifest,
            None,
            probe.source_url.as_deref(),
            true,
            probe.manifest.ttl_sec,
            english,
            Some(probe.ticket.as_str()),
            existing.map(|m| m.version.as_str()),
        )
    }

    /// Number of installed rule subscriptions (avoids serializing manifests just to count them).
    pub fn subscription_count(&self) -> usize {
        self.records.len()
    }

    /// Returns typed summaries for all installed subscriptions without JSON round-trips.
    pub fn describe_summaries(&self, english: bool) -> Vec<RuleSubscriptionSummary> {
        self.records
            .iter()
            .map(|rec| {
                if let Some(manifest) = self.manifests.get(&rec.id) {
                    let mut active_count = 0usize;
                    let mut incompatible_count = 0usize;
                    let mut rules = Vec::with_capacity(manifest.items.len());
                    for item in &manifest.items {
                        if item.is_active() {
                            active_count += 1;
                        }
                        if item.status != RuleSupportStatus::Supported {
                            incompatible_count += 1;
                        }
                        let status = match item.status {
                            RuleSupportStatus::Supported => "supported",
                            RuleSupportStatus::UpgradeRequired => "upgrade_required",
                            RuleSupportStatus::Unsupported => "unsupported",
                        };
                        rules.push(RuleItemSummary {
                            id: item.id.clone(),
                            name: item.name.resolve(english).to_owned(),
                            description: item
                                .description
                                .as_ref()
                                .map(|d| d.resolve(english).to_owned())
                                .unwrap_or_default(),
                            kind: item.kind.as_str().to_owned(),
                            mode: item.mode.map(|m: AppCaptureMode| m.as_str().to_owned()),
                            enabled: item.enabled,
                            status: status.to_owned(),
                            compat_reason: item.compat_reason.clone(),
                            required_version: item.required_version.clone(),
                            summary: item.summary(),
                        });
                    }
                    RuleSubscriptionSummary {
                        id: manifest.id.clone(),
                        name: manifest.name.resolve(english).to_owned(),
                        description: manifest
                            .description
                            .as_ref()
                            .map(|d| d.resolve(english).to_owned())
                            .unwrap_or_default(),
                        author: manifest.author.clone(),
                        homepage: manifest.homepage.clone(),
                        version: manifest.version.clone(),
                        url: rec.url.clone(),
                        is_local: rec.url.is_none(),
                        enabled: rec.enabled,
                        last_synced_ms: rec.last_synced_ms,
                        last_error: rec.last_error.clone(),
                        last_error_code: rec.last_error_code.clone(),
                        active_count,
                        total_count: manifest.items.len(),
                        incompatible_count,
                        rules,
                    }
                } else {
                    RuleSubscriptionSummary {
                        id: rec.id.clone(),
                        name: rec.id.clone(),
                        description: String::new(),
                        author: None,
                        homepage: None,
                        version: String::new(),
                        url: rec.url.clone(),
                        is_local: rec.url.is_none(),
                        enabled: rec.enabled,
                        last_synced_ms: rec.last_synced_ms,
                        last_error: rec.last_error.clone(),
                        last_error_code: rec.last_error_code.clone(),
                        active_count: 0,
                        total_count: 0,
                        incompatible_count: 0,
                        rules: Vec::new(),
                    }
                }
            })
            .collect()
    }

    /// Serializes all installed subscriptions for the UI snapshot.
    pub fn describe_all(&self, english: bool) -> Vec<Value> {
        self.records
            .iter()
            .map(|rec| {
                if let Some(manifest) = self.manifests.get(&rec.id) {
                    describe_manifest_fields(
                        manifest,
                        Some(rec),
                        rec.url.as_deref(),
                        rec.enabled,
                        manifest.ttl_sec,
                        english,
                        None,
                        None,
                    )
                } else {
                    json!({
                        "id": rec.id,
                        "name": rec.id,
                        "description": "",
                        "author": null,
                        "homepage": null,
                        "version": "",
                        "url": rec.url,
                        "isLocal": rec.url.is_none(),
                        "enabled": rec.enabled,
                        "lastSyncedMs": rec.last_synced_ms,
                        "lastError": rec.last_error,
                        "lastErrorCode": rec.last_error_code,
                        "activeCount": 0,
                        "totalCount": 0,
                        "incompatibleCount": 0,
                        "rules": [],
                    })
                }
            })
            .collect()
    }
}

fn manifest_path_in(dir: &std::path::Path, id: &str, is_local: bool) -> PathBuf {
    if is_local {
        dir.join("rules").join(format!("{id}.json"))
    } else {
        dir.join("local")
            .join("rules_cache")
            .join(format!("{id}.json"))
    }
}

#[allow(clippy::too_many_arguments)]
fn describe_manifest_fields(
    manifest: &ResolvedRuleManifest,
    record: Option<&RuleSubscriptionRecord>,
    url: Option<&str>,
    enabled: bool,
    _ttl_sec: Option<u64>,
    english: bool,
    ticket: Option<&str>,
    previous_version: Option<&str>,
) -> Value {
    let mut active_count = 0usize;
    let mut incompatible_count = 0usize;
    let mut rules_json = Vec::with_capacity(manifest.items.len());

    for item in &manifest.items {
        if item.is_active() {
            active_count += 1;
        }
        if item.status != RuleSupportStatus::Supported {
            incompatible_count += 1;
        }
        let status = match item.status {
            RuleSupportStatus::Supported => "supported",
            RuleSupportStatus::UpgradeRequired => "upgrade_required",
            RuleSupportStatus::Unsupported => "unsupported",
        };
        rules_json.push(json!({
            "id": item.id,
            "name": item.name.resolve(english),
            "description": item.description.as_ref().map(|d| d.resolve(english)).unwrap_or_default(),
            "kind": item.kind.as_str(),
            "mode": item.mode.map(|m: AppCaptureMode| m.as_str()),
            "enabled": if ticket.is_some() { item.enabled_by_default && item.status == RuleSupportStatus::Supported } else { item.enabled },
            "status": status,
            "compatReason": item.compat_reason,
            "requiredVersion": item.required_version,
            "summary": item.summary(),
        }));
    }

    let mut obj = json!({
        "id": manifest.id,
        "name": manifest.name.resolve(english),
        "description": manifest.description.as_ref().map(|d| d.resolve(english)).unwrap_or_default(),
        "author": manifest.author,
        "homepage": manifest.homepage,
        "version": manifest.version,
        "url": url,
        "isLocal": url.is_none(),
        "enabled": enabled,
        "lastSyncedMs": record.and_then(|r| r.last_synced_ms),
        "lastError": record.and_then(|r| r.last_error.as_deref()),
        "lastErrorCode": record.and_then(|r| r.last_error_code.as_deref()),
        "activeCount": active_count,
        "totalCount": manifest.items.len(),
        "incompatibleCount": incompatible_count,
        "rules": rules_json,
    });
    if let (Some(t), Value::Object(map)) = (ticket, &mut obj) {
        map.insert("ticket".into(), json!(t));
        map.insert("existing".into(), json!(previous_version.is_some()));
        if let Some(prev) = previous_version {
            map.insert("previousVersion".into(), json!(prev));
        }
    }
    obj
}
