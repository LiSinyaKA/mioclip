//! Online & local `flyclip.rules/v1` rule subscription store, mirror failover fetcher,
//! and forward-compatible manifest cache.

mod fetch;
mod manager;
#[cfg(test)]
mod tests;

pub use fetch::*;
pub use manager::*;

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicU64;
use std::time::{SystemTime, UNIX_EPOCH};

use flyclip_core::manifest::{ResolvedRuleManifest, RuleManifestError};
use serde::{Deserialize, Serialize};

/// Default official GitHub raw URL for FlyClip capture rules.
pub const OFFICIAL_RULES_URL: &str =
    "https://raw.githubusercontent.com/flyclip-app/flyclip-rules/main/rules/official.json";
/// Reserved manifest identifier of the official ruleset.
pub const OFFICIAL_SUBSCRIPTION_ID: &str = "flyclip-official";
/// Fallback cache TTL (12 hours) when a manifest omits `ttlSec`.
pub const DEFAULT_TTL_SEC: u64 = 12 * 3600;
pub(super) const MIN_TTL_SEC: u64 = 300;
pub(super) const MAX_TTL_SEC: u64 = 7 * 86_400;

pub(super) static NEXT_TICKET: AtomicU64 = AtomicU64::new(1);

/// Initial seed copy of `flyclip-official` (`flyclip.rules/v1`) so offline first runs have
/// official capture adapters immediately before the first background HTTP sync finishes.
pub const SEED_OFFICIAL_MANIFEST: &str = include_str!("seed_official.json");

/// Persisted metadata for one installed rule subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleSubscriptionRecord {
    pub id: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub disabled_rule_ids: Vec<String>,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_synced_ms: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_error_code: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct SubscriptionStoreFile {
    #[serde(default)]
    initialized: bool,
    #[serde(default)]
    subscriptions: Vec<RuleSubscriptionRecord>,
}

/// Staged subscription awaiting user confirmation & item selection.
#[derive(Debug, Clone)]
pub struct PendingProbe {
    pub ticket: String,
    pub raw_json: String,
    pub manifest: ResolvedRuleManifest,
    pub source_url: Option<String>,
    pub etag: Option<String>,
}

/// Outcome returned from network fetch of one subscription.
pub enum FetchOutcome {
    NotModified,
    Updated {
        raw_json: String,
        manifest: Box<ResolvedRuleManifest>,
        etag: Option<String>,
    },
}

/// Result of syncing a subscription on a worker thread (locks released across I/O).
pub struct SyncUpdate {
    pub id: String,
    pub outcome: Result<FetchOutcome, RuleFetchError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFetchError {
    pub code: &'static str,
    pub message: String,
}

impl RuleFetchError {
    pub(super) fn from_manifest(err: RuleManifestError) -> Self {
        Self {
            code: err.code.as_str(),
            message: err.message,
        }
    }

    pub fn format_wire(&self) -> String {
        format!("[{}] {}", self.code, self.message)
    }
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(super) fn write_atomic(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}
