use std::collections::HashSet;

use crate::rules::AppCaptureMode;

use super::schema::*;
use super::{MAX_MANIFEST_BYTES, MAX_SUPPORTED_RULE_API_VERSION, MAX_SUPPORTED_SCHEMA_MAJOR};

fn is_valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if !(2..=64).contains(&bytes.len()) {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(*b, b'.' | b'_' | b'-'))
}

fn parse_schema_major(schema: &str) -> Result<u32, RuleManifestError> {
    let trimmed = schema.trim();
    let Some(ver_str) = trimmed.strip_prefix("mioclip.rules/v") else {
        return Err(RuleManifestError {
            code: RuleErrorCode::InvalidSchema,
            message: format!("Unsupported rule manifest schema: {trimmed:?}"),
            required_version: None,
        });
    };
    let major: u32 = ver_str.parse().map_err(|_| RuleManifestError {
        code: RuleErrorCode::InvalidSchema,
        message: format!("Invalid rule manifest schema version: {trimmed:?}"),
        required_version: None,
    })?;
    if major == 0 {
        return Err(RuleManifestError {
            code: RuleErrorCode::InvalidSchema,
            message: "Schema major version must be >= 1".into(),
            required_version: None,
        });
    }
    Ok(major)
}

fn parse_semver_lenient(raw: &str) -> Option<semver::Version> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    if clean.is_empty() {
        return None;
    }
    if let Ok(v) = semver::Version::parse(clean) {
        return Some(v);
    }
    let mut parts = clean.split('.');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(maj), Some(min), None) => semver::Version::parse(&format!("{maj}.{min}.0")).ok(),
        (Some(maj), None, None) => semver::Version::parse(&format!("{maj}.0.0")).ok(),
        _ => None,
    }
}

/// Returns `true` when `candidate` parses as a strictly newer manifest version than `current`.
pub fn is_newer_manifest_version(candidate: &str, current: &str) -> bool {
    matches!(
        (parse_semver_lenient(candidate), parse_semver_lenient(current)),
        (Some(c), Some(cur)) if c > cur
    )
}

pub fn app_upgrade_needed(
    min_app_version: Option<&str>,
    current_app_version: &str,
) -> Option<String> {
    let req_raw = min_app_version?.trim();
    if req_raw.is_empty() {
        return None;
    }
    let Some(req) = parse_semver_lenient(req_raw) else {
        return Some(req_raw.to_string());
    };
    let cur =
        parse_semver_lenient(current_app_version).unwrap_or_else(|| semver::Version::new(0, 1, 0));
    (req > cur).then(|| req.to_string())
}

fn manifest_err(
    code: RuleErrorCode,
    message: impl Into<String>,
    required_version: Option<String>,
) -> RuleManifestError {
    RuleManifestError {
        code,
        message: message.into(),
        required_version,
    }
}

fn parse_platforms(raw: &[String]) -> Vec<RulePlatform> {
    let mut out = Vec::new();
    for entry in raw {
        if let Some(p) = RulePlatform::parse(entry)
            && !out.contains(&p)
        {
            out.push(p);
        }
    }
    out
}

/// Parses and validates a `mioclip.rules/v1` manifest JSON string against `app_version`
/// for the current operating system.
pub fn parse_and_validate_manifest(
    raw_json: &str,
    app_version: &str,
) -> Result<ResolvedRuleManifest, RuleManifestError> {
    parse_and_validate_manifest_for_platform(raw_json, app_version, RulePlatform::current())
}

/// Parses and validates a `mioclip.rules/v1` manifest JSON string for a specific `platform`.
///
/// Rules whose effective `platforms` do not include `platform` are skipped cleanly.
/// Precedence: item `platforms` -> manifest `platforms` -> default (`website`: all OSes,
/// `app`/`adapter`: `["windows"]` for backwards compatibility with older manifests).
pub fn parse_and_validate_manifest_for_platform(
    raw_json: &str,
    app_version: &str,
    platform: RulePlatform,
) -> Result<ResolvedRuleManifest, RuleManifestError> {
    if raw_json.len() > MAX_MANIFEST_BYTES {
        return Err(manifest_err(
            RuleErrorCode::TooLarge,
            format!("Rule manifest exceeds {} bytes", MAX_MANIFEST_BYTES),
            None,
        ));
    }

    let raw: RawRuleManifest = serde_json::from_str(raw_json).map_err(|e| {
        manifest_err(
            RuleErrorCode::InvalidJson,
            format!("Invalid rule manifest JSON: {e}"),
            None,
        )
    })?;

    if raw.schema.trim().is_empty() {
        return Err(manifest_err(
            RuleErrorCode::MissingField,
            "Missing required field: schema",
            None,
        ));
    }

    let major = parse_schema_major(&raw.schema)?;
    if major > MAX_SUPPORTED_SCHEMA_MAJOR {
        return Err(manifest_err(
            RuleErrorCode::UpgradeRequired,
            format!(
                "Rule format {} requires a newer version of MioClip (supports up to v{})",
                raw.schema.trim(),
                MAX_SUPPORTED_SCHEMA_MAJOR
            ),
            raw.min_app_version.clone(),
        ));
    }

    let id = raw.id.trim().to_string();
    if !is_valid_id(&id) {
        return Err(manifest_err(
            RuleErrorCode::InvalidIdentifier,
            format!("Invalid manifest id: {id:?}"),
            None,
        ));
    }
    if raw.name.is_empty() {
        return Err(manifest_err(
            RuleErrorCode::MissingField,
            "Missing required field: name",
            None,
        ));
    }
    let version = raw.version.trim().to_string();
    if version.is_empty() {
        return Err(manifest_err(
            RuleErrorCode::MissingField,
            "Missing required field: version",
            None,
        ));
    }

    if let Some(req) = app_upgrade_needed(raw.min_app_version.as_deref(), app_version) {
        return Err(manifest_err(
            RuleErrorCode::UpgradeRequired,
            format!("This ruleset requires MioClip v{req} or newer (current: v{app_version})"),
            Some(req),
        ));
    }

    let manifest_platforms = parse_platforms(&raw.platforms);
    let mut seen_ids = HashSet::new();
    let mut items = Vec::with_capacity(raw.rules.len());

    for item in raw.rules {
        let effective_platforms = if !item.platforms.is_empty() {
            parse_platforms(&item.platforms)
        } else if !manifest_platforms.is_empty() {
            manifest_platforms.clone()
        } else if item.kind == RuleKind::Website {
            vec![
                RulePlatform::Windows,
                RulePlatform::Macos,
                RulePlatform::Linux,
            ]
        } else {
            vec![RulePlatform::Windows]
        };
        if !effective_platforms.contains(&platform) {
            continue;
        }
        let item_id = item.id.trim().to_string();
        let (status, compat_reason, required_version, resolved_mode) =
            resolve_item_status(&item, &item_id, &mut seen_ids, app_version);

        items.push(ResolvedRuleItem {
            id: item_id,
            name: item.name,
            description: item.description,
            kind: item.kind,
            platforms: effective_platforms,
            api_version: item.api_version,
            enabled_by_default: item.enabled_by_default,
            priority: item.priority,
            enabled: item.enabled_by_default && status == RuleSupportStatus::Supported,
            status,
            compat_reason,
            required_version,
            patterns: item.patterns,
            matcher: item.matcher,
            mode: resolved_mode,
            adapter: item.adapter,
        });
    }

    Ok(ResolvedRuleManifest {
        schema: raw.schema,
        id,
        name: raw.name,
        description: raw.description,
        author: raw.author,
        homepage: raw.homepage,
        version,
        updated_at: raw.updated_at,
        min_app_version: raw.min_app_version,
        ttl_sec: raw.ttl_sec,
        items,
    })
}

fn resolve_item_status(
    item: &RawRuleItem,
    item_id: &str,
    seen_ids: &mut HashSet<String>,
    app_version: &str,
) -> (
    RuleSupportStatus,
    Option<String>,
    Option<String>,
    Option<AppCaptureMode>,
) {
    if !is_valid_id(item_id) {
        return (
            RuleSupportStatus::Unsupported,
            Some(format!("Invalid rule id {item_id:?}")),
            None,
            None,
        );
    }
    if !seen_ids.insert(item_id.to_string()) {
        return (
            RuleSupportStatus::Unsupported,
            Some(format!("Duplicate rule id {item_id:?}")),
            None,
            None,
        );
    }
    if item.name.is_empty() {
        return (
            RuleSupportStatus::Unsupported,
            Some("Rule name is required".into()),
            None,
            None,
        );
    }
    if item.api_version > MAX_SUPPORTED_RULE_API_VERSION {
        return (
            RuleSupportStatus::UpgradeRequired,
            Some(format!(
                "Requires rule API v{} (current build supports v{})",
                item.api_version, MAX_SUPPORTED_RULE_API_VERSION
            )),
            item.min_app_version.clone(),
            None,
        );
    }
    if let Some(req) = app_upgrade_needed(item.min_app_version.as_deref(), app_version) {
        return (
            RuleSupportStatus::UpgradeRequired,
            Some(format!("Requires MioClip v{req} or newer")),
            Some(req),
            None,
        );
    }

    match item.kind {
        RuleKind::Unknown => (
            RuleSupportStatus::UpgradeRequired,
            Some("Uses a rule type from a newer MioClip version".into()),
            item.min_app_version.clone(),
            None,
        ),
        RuleKind::Website => {
            if item.patterns.iter().all(|p| p.trim().is_empty()) {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("Website rule has no URL patterns".into()),
                    None,
                    None,
                );
            }
            (RuleSupportStatus::Supported, None, None, None)
        }
        RuleKind::App => {
            let Some(matcher) = &item.matcher else {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("App rule requires a match block".into()),
                    None,
                    None,
                );
            };
            if matcher.is_empty() {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("App rule match block is empty".into()),
                    None,
                    None,
                );
            }
            match item.mode {
                Some(RuleCaptureMode::Unknown) => (
                    RuleSupportStatus::UpgradeRequired,
                    Some("Uses a capture mode from a newer MioClip version".into()),
                    item.min_app_version.clone(),
                    None,
                ),
                Some(m) => (RuleSupportStatus::Supported, None, None, m.to_app_mode()),
                None => (
                    RuleSupportStatus::Unsupported,
                    Some("App rule requires mode".into()),
                    None,
                    None,
                ),
            }
        }
        RuleKind::Adapter => {
            let Some(matcher) = &item.matcher else {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("Adapter rule requires a match block".into()),
                    None,
                    None,
                );
            };
            if matcher.is_empty() {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("Adapter rule match block is empty".into()),
                    None,
                    None,
                );
            }
            let Some(spec) = &item.adapter else {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("Adapter rule requires an adapter block".into()),
                    None,
                    None,
                );
            };
            if spec.mode == Some(RuleCaptureMode::Unknown)
                || spec.uia == UiaPolicy::Unknown
                || spec.editable == EditablePolicy::Unknown
                || spec.prefer_place == BarPlacePolicy::Unknown
                || spec.editable_cursors.contains(&CursorKind::Unknown)
                || spec.copy_shortcut == Some(CopyShortcut::Unknown)
                || spec.paste_shortcut == Some(PasteShortcut::Unknown)
                || spec.disable_triggers.contains(&RuleTriggerKind::Unknown)
            {
                return (
                    RuleSupportStatus::UpgradeRequired,
                    Some("Uses adapter capabilities from a newer MioClip version".into()),
                    item.min_app_version.clone(),
                    None,
                );
            }
            if spec.client_insets.is_some_and(WindowInsets::has_negative) {
                return (
                    RuleSupportStatus::Unsupported,
                    Some("Adapter clientInsets values must be non-negative".into()),
                    None,
                    None,
                );
            }
            let mode = spec.mode.and_then(RuleCaptureMode::to_app_mode);
            (RuleSupportStatus::Supported, None, None, mode)
        }
    }
}
