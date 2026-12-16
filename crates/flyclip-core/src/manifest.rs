//! Declarative rule manifest parser, forward-compatibility validator, and compiled lookup engine.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::rules::{AppCaptureMode, AppRule, glob_match, matches_excluded_app};

/// Current application version used for `minAppVersion` checks.
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Highest `flyclip.rules/vN` major schema version supported by this build.
pub const MAX_SUPPORTED_SCHEMA_MAJOR: u32 = 1;
/// Highest rule-item `apiVersion` supported by this build.
pub const MAX_SUPPORTED_RULE_API_VERSION: u32 = 1;
/// Maximum allowed byte size for a single rule manifest JSON payload (2 MB).
pub const MAX_MANIFEST_BYTES: usize = 2 * 1024 * 1024;

fn default_one() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

/// Localized display string supporting plain text or `{ zh, en }` translations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LocalizedText {
    Plain(String),
    Map {
        #[serde(default)]
        zh: Option<String>,
        #[serde(default)]
        en: Option<String>,
    },
}

impl LocalizedText {
    /// Returns true if no non-empty localized text is present.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Plain(s) => s.trim().is_empty(),
            Self::Map { zh, en } => {
                zh.as_deref().is_none_or(|s| s.trim().is_empty())
                    && en.as_deref().is_none_or(|s| s.trim().is_empty())
            }
        }
    }

    /// Resolves the best string for Chinese (`english = false`) or English (`english = true`).
    pub fn resolve(&self, english: bool) -> String {
        match self {
            Self::Plain(s) => s.trim().to_string(),
            Self::Map { zh, en } => {
                let primary = if english { en } else { zh };
                let fallback = if english { zh } else { en };
                primary
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or_else(|| fallback.as_deref().map(str::trim).filter(|s| !s.is_empty()))
                    .unwrap_or_default()
                    .to_string()
            }
        }
    }
}

/// Rule category within a `flyclip.rules/v1` manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Website,
    App,
    Adapter,
    #[serde(other)]
    Unknown,
}

impl RuleKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Website => "website",
            Self::App => "app",
            Self::Adapter => "adapter",
            Self::Unknown => "unknown",
        }
    }
}

/// Capture strategy mode declared in an `app` or `adapter` rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleCaptureMode {
    Disabled,
    PureUia,
    Aggressive,
    #[serde(other)]
    Unknown,
}

impl RuleCaptureMode {
    pub fn to_app_mode(self) -> Option<AppCaptureMode> {
        match self {
            Self::Disabled => Some(AppCaptureMode::Disabled),
            Self::PureUia => Some(AppCaptureMode::PureUia),
            Self::Aggressive => Some(AppCaptureMode::Aggressive),
            Self::Unknown => None,
        }
    }
}

/// UI Automation policy for `adapter` rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiaPolicy {
    #[default]
    Default,
    Skip,
    #[serde(other)]
    Unknown,
}

/// Point editability override policy for `adapter` rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditablePolicy {
    #[default]
    Default,
    Always,
    Never,
    Win32EditOnly,
    ClientCursors,
    #[serde(other)]
    Unknown,
}

/// Recognized Win32 cursor shapes for `EditablePolicy::ClientCursors`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorKind {
    Ibeam,
    Arrow,
    Hidden,
    Custom,
    #[serde(other)]
    Unknown,
}

/// Preferred vertical placement relative to the selection for `adapter` rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarPlacePolicy {
    #[default]
    Auto,
    Below,
    Above,
    #[serde(other)]
    Unknown,
}

/// Shortcut keystroke injected when copying selected text on clipboard fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyShortcut {
    #[default]
    #[serde(alias = "ctrl+c", alias = "ctrl_c", alias = "default")]
    CtrlC,
    #[serde(
        alias = "ctrl+insert",
        alias = "ctrl_insert",
        alias = "ctrl+ins",
        alias = "ctrl_ins"
    )]
    CtrlInsert,
    #[serde(alias = "ctrl+shift+c", alias = "ctrl_shift_c")]
    CtrlShiftC,
    None,
    #[serde(other)]
    Unknown,
}

/// Shortcut keystroke injected when pasting into a target application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteShortcut {
    #[default]
    #[serde(alias = "ctrl+v", alias = "ctrl_v", alias = "default")]
    CtrlV,
    #[serde(
        alias = "shift+insert",
        alias = "shift_insert",
        alias = "shift+ins",
        alias = "shift_ins"
    )]
    ShiftInsert,
    #[serde(alias = "ctrl+shift+v", alias = "ctrl_shift_v")]
    CtrlShiftV,
    #[serde(other)]
    Unknown,
}

/// Mouse gesture trigger kinds that an `adapter` rule can selectively suppress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleTriggerKind {
    Drag,
    DoubleClick,
    ShiftClick,
    Hold,
    #[serde(other)]
    Unknown,
}

impl RuleTriggerKind {
    #[cfg(windows)]
    pub fn matches_trigger(self, kind: crate::hook::gesture::TriggerKind) -> bool {
        use crate::hook::gesture::TriggerKind;
        matches!(
            (self, kind),
            (Self::Drag, TriggerKind::Drag)
                | (Self::DoubleClick, TriggerKind::DoubleClick)
                | (Self::ShiftClick, TriggerKind::ShiftClick)
                | (Self::Hold, TriggerKind::Hold)
        )
    }
}

/// Logical 96-DPI insets from the root window's client edges defining active regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInsets {
    #[serde(default)]
    pub top: i32,
    #[serde(default)]
    pub right: i32,
    #[serde(default)]
    pub bottom: i32,
    #[serde(default)]
    pub left: i32,
}

impl WindowInsets {
    pub fn is_zero(self) -> bool {
        self.top == 0 && self.right == 0 && self.bottom == 0 && self.left == 0
    }

    pub fn has_negative(self) -> bool {
        self.top < 0 || self.right < 0 || self.bottom < 0 || self.left < 0
    }
}

/// Resolved clipboard & keystroke policy applied when capturing or executing actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessActionPolicy {
    pub staged_write_ms: Option<u32>,
    pub allow_ctrl_c: bool,
    pub copy_shortcut: CopyShortcut,
    pub paste_shortcut: PasteShortcut,
    pub paste_settle_ms: Option<u32>,
}

impl Default for ProcessActionPolicy {
    fn default() -> Self {
        Self {
            staged_write_ms: None,
            allow_ctrl_c: true,
            copy_shortcut: CopyShortcut::CtrlC,
            paste_shortcut: PasteShortcut::CtrlV,
            paste_settle_ms: None,
        }
    }
}

/// Single window-matching conjunction clause with optional negative exclusions.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleMatchClause {
    #[serde(default)]
    pub process: Vec<String>,
    #[serde(default)]
    pub window_class: Vec<String>,
    #[serde(default)]
    pub window_title: Vec<String>,
    #[serde(default)]
    pub exclude_process: Vec<String>,
    #[serde(default)]
    pub exclude_window_class: Vec<String>,
    #[serde(default)]
    pub exclude_window_title: Vec<String>,
}

/// Runtime metadata sampled from a Win32 window for matching rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub process: String,
    pub class_name: Option<String>,
    pub root_class_name: Option<String>,
    pub title: Option<String>,
}

impl WindowSnapshot {
    pub fn from_process(process: impl Into<String>) -> Self {
        Self {
            process: process.into(),
            ..Default::default()
        }
    }
}

fn match_value_list(value: &str, patterns: &[String]) -> bool {
    let clean = value.trim();
    if clean.is_empty() {
        return false;
    }
    patterns.iter().any(|p| {
        let pat = p.trim();
        if pat.is_empty() {
            return false;
        }
        if pat.contains('*') || pat.contains('?') {
            glob_match(pat, clean)
        } else {
            clean.eq_ignore_ascii_case(pat)
        }
    })
}

fn has_non_empty(list: &[String]) -> bool {
    list.iter().any(|s| !s.trim().is_empty())
}

fn snap_class_matches(snap: &WindowSnapshot, patterns: &[String]) -> bool {
    snap.class_name
        .as_deref()
        .is_some_and(|c| match_value_list(c, patterns))
        || snap
            .root_class_name
            .as_deref()
            .is_some_and(|c| match_value_list(c, patterns))
}

fn snap_title_matches(snap: &WindowSnapshot, patterns: &[String]) -> bool {
    snap.title
        .as_deref()
        .is_some_and(|t| match_value_list(t, patterns))
}

impl RuleMatchClause {
    pub fn is_empty(&self) -> bool {
        // Require at least one positive condition so negative-only filters cannot match the entire OS.
        !has_non_empty(&self.process)
            && !has_non_empty(&self.window_class)
            && !has_non_empty(&self.window_title)
    }

    pub fn matches(&self, snap: &WindowSnapshot) -> bool {
        if self.is_empty() {
            return false;
        }
        if has_non_empty(&self.process) && !matches_excluded_app(&snap.process, &self.process) {
            return false;
        }
        if has_non_empty(&self.window_class) && !snap_class_matches(snap, &self.window_class) {
            return false;
        }
        if has_non_empty(&self.window_title) && !snap_title_matches(snap, &self.window_title) {
            return false;
        }
        if has_non_empty(&self.exclude_process)
            && matches_excluded_app(&snap.process, &self.exclude_process)
        {
            return false;
        }
        if has_non_empty(&self.exclude_window_class)
            && snap_class_matches(snap, &self.exclude_window_class)
        {
            return false;
        }
        if has_non_empty(&self.exclude_window_title)
            && snap_title_matches(snap, &self.exclude_window_title)
        {
            return false;
        }
        true
    }

    /// Returns true if this clause could match the given process alone (ignoring class/title clauses).
    pub fn matches_process_only(&self, process: &str) -> bool {
        has_non_empty(&self.process)
            && !has_non_empty(&self.window_class)
            && !has_non_empty(&self.window_title)
            && !has_non_empty(&self.exclude_window_class)
            && !has_non_empty(&self.exclude_window_title)
            && !matches_excluded_app(process, &self.exclude_process)
            && matches_excluded_app(process, &self.process)
    }
}

/// Window matcher accepting either one clause or a list of OR-clauses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RuleMatcher {
    One(RuleMatchClause),
    Any(Vec<RuleMatchClause>),
}

impl RuleMatcher {
    pub fn clauses(&self) -> &[RuleMatchClause] {
        match self {
            Self::One(single) => std::slice::from_ref(single),
            Self::Any(list) => list.as_slice(),
        }
    }

    pub fn is_empty(&self) -> bool {
        let clauses = self.clauses();
        clauses.is_empty() || clauses.iter().all(RuleMatchClause::is_empty)
    }

    pub fn matches(&self, snap: &WindowSnapshot) -> bool {
        self.clauses().iter().any(|c| c.matches(snap))
    }

    pub fn matches_process(&self, process: &str) -> bool {
        let snap = WindowSnapshot::from_process(process);
        self.clauses()
            .iter()
            .any(|c| !c.process.is_empty() && matches_excluded_app(&snap.process, &c.process))
    }

    pub fn summary(&self) -> String {
        let mut procs = Vec::new();
        let mut class_count = 0usize;
        let mut title_count = 0usize;
        for c in self.clauses() {
            procs.extend(c.process.iter().cloned());
            class_count += c.window_class.len();
            title_count += c.window_title.len();
        }
        let mut parts = Vec::new();
        if let Some(first) = procs.first() {
            if procs.len() == 1 {
                parts.push(first.clone());
            } else {
                parts.push(format!("{first} +{}", procs.len() - 1));
            }
        }
        if class_count > 0 {
            parts.push(format!("{class_count} class"));
        }
        if title_count > 0 {
            parts.push(format!("{title_count} title"));
        }
        parts.join(" · ")
    }
}

/// Declarative capture & editability behavior attached to an `adapter` rule.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterSpec {
    #[serde(default)]
    pub mode: Option<RuleCaptureMode>,
    #[serde(default)]
    pub uia: UiaPolicy,
    #[serde(default)]
    pub editable: EditablePolicy,
    #[serde(default)]
    pub editable_cursors: Vec<CursorKind>,
    #[serde(default)]
    pub client_area_only: Option<bool>,
    #[serde(default)]
    pub client_insets: Option<WindowInsets>,
    #[serde(default)]
    pub suppress_non_ibeam: Option<bool>,
    #[serde(default)]
    pub cursor_exempt: Option<bool>,
    #[serde(default)]
    pub disable_triggers: Vec<RuleTriggerKind>,
    #[serde(default)]
    pub staged_write_ms: Option<u32>,
    #[serde(default)]
    pub auto_copy_ms: Option<u32>,
    #[serde(default)]
    pub allow_ctrl_c: Option<bool>,
    #[serde(default)]
    pub allow_deferred: Option<bool>,
    #[serde(default)]
    pub copy_shortcut: Option<CopyShortcut>,
    #[serde(default)]
    pub paste_shortcut: Option<PasteShortcut>,
    #[serde(default)]
    pub paste_settle_ms: Option<u32>,
    #[serde(default)]
    pub is_browser: bool,
    #[serde(default)]
    pub prefer_place: BarPlacePolicy,
    #[serde(default)]
    pub address_bar_ids: Vec<String>,
    #[serde(default)]
    pub title_suffixes: Vec<String>,
}

/// Raw JSON representation of one rule item inside a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRuleItem {
    #[serde(default)]
    pub id: String,
    pub name: LocalizedText,
    #[serde(default)]
    pub description: Option<LocalizedText>,
    pub kind: RuleKind,
    #[serde(default = "default_one")]
    pub api_version: u32,
    #[serde(default)]
    pub min_app_version: Option<String>,
    #[serde(default = "default_true")]
    pub enabled_by_default: bool,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub patterns: Vec<String>,
    #[serde(default, rename = "match")]
    pub matcher: Option<RuleMatcher>,
    #[serde(default)]
    pub mode: Option<RuleCaptureMode>,
    #[serde(default)]
    pub adapter: Option<AdapterSpec>,
}

/// Raw JSON representation of a `flyclip.rules/v1` subscription manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRuleManifest {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub id: String,
    pub name: LocalizedText,
    #[serde(default)]
    pub description: Option<LocalizedText>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub min_app_version: Option<String>,
    #[serde(default)]
    pub ttl_sec: Option<u64>,
    #[serde(default)]
    pub rules: Vec<RawRuleItem>,
}

/// Per-rule compatibility outcome so newer rules never break healthy sibling rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleSupportStatus {
    Supported,
    UpgradeRequired,
    Unsupported,
}

/// Structured manifest validation error code for UI & subscription diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleErrorCode {
    TooLarge,
    InvalidJson,
    InvalidSchema,
    UpgradeRequired,
    MissingField,
    InvalidIdentifier,
}

impl RuleErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TooLarge => "TOO_LARGE",
            Self::InvalidJson => "INVALID_JSON",
            Self::InvalidSchema => "INVALID_SCHEMA",
            Self::UpgradeRequired => "UPGRADE_REQUIRED",
            Self::MissingField => "MISSING_FIELD",
            Self::InvalidIdentifier => "INVALID_IDENTIFIER",
        }
    }
}

/// Error returned when an entire rule manifest cannot be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleManifestError {
    pub code: RuleErrorCode,
    pub message: String,
    pub required_version: Option<String>,
}

impl std::fmt::Display for RuleManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for RuleManifestError {}

/// Validated rule item ready for display and runtime compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRuleItem {
    pub id: String,
    pub name: LocalizedText,
    pub description: Option<LocalizedText>,
    pub kind: RuleKind,
    pub api_version: u32,
    pub enabled_by_default: bool,
    pub priority: i32,
    pub enabled: bool,
    pub status: RuleSupportStatus,
    pub compat_reason: Option<String>,
    pub required_version: Option<String>,
    pub patterns: Vec<String>,
    pub matcher: Option<RuleMatcher>,
    pub mode: Option<AppCaptureMode>,
    pub adapter: Option<AdapterSpec>,
}

impl ResolvedRuleItem {
    pub fn is_active(&self) -> bool {
        self.enabled && self.status == RuleSupportStatus::Supported
    }

    pub fn summary(&self) -> String {
        if self.kind == RuleKind::Website {
            if let Some(first) = self.patterns.first() {
                if self.patterns.len() == 1 {
                    return first.clone();
                }
                return format!("{first} +{}", self.patterns.len() - 1);
            }
            return String::new();
        }
        self.matcher
            .as_ref()
            .map(RuleMatcher::summary)
            .unwrap_or_default()
    }
}

/// Validated rule manifest paired with per-item compatibility status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRuleManifest {
    pub schema: String,
    pub id: String,
    pub name: LocalizedText,
    pub description: Option<LocalizedText>,
    pub author: Option<String>,
    pub homepage: Option<String>,
    pub version: String,
    pub updated_at: Option<String>,
    pub min_app_version: Option<String>,
    pub ttl_sec: Option<u64>,
    pub items: Vec<ResolvedRuleItem>,
}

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
    let Some(ver_str) = trimmed.strip_prefix("flyclip.rules/v") else {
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

fn app_upgrade_needed(min_app_version: Option<&str>, current_app_version: &str) -> Option<String> {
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

/// Parses and validates a `flyclip.rules/v1` manifest JSON string against `app_version`.
///
/// Manifest-level incompatibility (`schema > v1` or manifest `minAppVersion > app_version`)
/// returns `Err(RuleErrorCode::UpgradeRequired)`. Item-level incompatibility marks only the
/// affected item as `UpgradeRequired` or `Unsupported` while keeping healthy sibling items usable.
pub fn parse_and_validate_manifest(
    raw_json: &str,
    app_version: &str,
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
                "Rule format {} requires a newer version of FlyClip (supports up to v{})",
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
            format!("This ruleset requires FlyClip v{req} or newer (current: v{app_version})"),
            Some(req),
        ));
    }

    let mut seen_ids = HashSet::new();
    let mut items = Vec::with_capacity(raw.rules.len());

    for item in raw.rules {
        let item_id = item.id.trim().to_string();
        let (status, compat_reason, required_version, resolved_mode) =
            resolve_item_status(&item, &item_id, &mut seen_ids, app_version);

        items.push(ResolvedRuleItem {
            id: item_id,
            name: item.name,
            description: item.description,
            kind: item.kind,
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
            Some(format!("Requires FlyClip v{req} or newer")),
            Some(req),
            None,
        );
    }

    match item.kind {
        RuleKind::Unknown => (
            RuleSupportStatus::UpgradeRequired,
            Some("Uses a rule type from a newer FlyClip version".into()),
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
                    Some("Uses a capture mode from a newer FlyClip version".into()),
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
                    Some("Uses adapter capabilities from a newer FlyClip version".into()),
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

/// Effective runtime behavior resolved for the current foreground/target window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveWindowProfile {
    pub mode: Option<AppCaptureMode>,
    pub uia_skip: bool,
    pub editable: EditablePolicy,
    pub editable_cursors: Vec<CursorKind>,
    pub client_area_only: bool,
    pub client_insets: WindowInsets,
    pub suppress_non_ibeam: bool,
    pub cursor_exempt: bool,
    pub disable_triggers: Vec<RuleTriggerKind>,
    pub staged_write_ms: Option<u32>,
    pub auto_copy_ms: Option<u32>,
    pub allow_ctrl_c: bool,
    pub allow_deferred: bool,
    pub copy_shortcut: CopyShortcut,
    pub paste_shortcut: PasteShortcut,
    pub paste_settle_ms: Option<u32>,
    pub is_browser: bool,
    pub prefer_place: BarPlacePolicy,
    pub address_bar_ids: Vec<String>,
    pub title_suffixes: Vec<String>,
}

impl Default for EffectiveWindowProfile {
    fn default() -> Self {
        Self {
            mode: None,
            uia_skip: false,
            editable: EditablePolicy::Default,
            editable_cursors: Vec::new(),
            client_area_only: false,
            client_insets: WindowInsets::default(),
            suppress_non_ibeam: false,
            cursor_exempt: false,
            disable_triggers: Vec::new(),
            staged_write_ms: None,
            auto_copy_ms: None,
            allow_ctrl_c: true,
            allow_deferred: true,
            copy_shortcut: CopyShortcut::CtrlC,
            paste_shortcut: PasteShortcut::CtrlV,
            paste_settle_ms: None,
            is_browser: false,
            prefer_place: BarPlacePolicy::Auto,
            address_bar_ids: Vec::new(),
            title_suffixes: Vec::new(),
        }
    }
}

impl EffectiveWindowProfile {
    #[cfg(windows)]
    pub fn is_trigger_disabled(&self, kind: crate::hook::gesture::TriggerKind) -> bool {
        self.disable_triggers
            .iter()
            .any(|rule_kind| rule_kind.matches_trigger(kind))
    }

    pub fn action_policy(&self) -> ProcessActionPolicy {
        ProcessActionPolicy {
            staged_write_ms: self.staged_write_ms,
            allow_ctrl_c: self.allow_ctrl_c,
            copy_shortcut: self.copy_shortcut,
            paste_shortcut: self.paste_shortcut,
            paste_settle_ms: self.paste_settle_ms,
        }
    }
}

#[derive(Debug, Clone)]
struct CompiledAppEntry {
    priority: i32,
    matcher: RuleMatcher,
    mode: Option<AppCaptureMode>,
    adapter: Option<AdapterSpec>,
}

/// Unified compiled ruleset merging user manual rules with active subscribed manifests.
#[derive(Debug, Clone, Default)]
pub struct CompiledRules {
    local_apps: Vec<AppRule>,
    subscribed_rules: Vec<CompiledAppEntry>,
    website_patterns: Vec<String>,
    active_rule_count: usize,
}

impl CompiledRules {
    pub fn from_local(local_apps: &[AppRule], local_sites: &[String]) -> Self {
        Self::compile(local_apps, local_sites, &[])
    }

    pub fn compile(
        local_apps: &[AppRule],
        local_sites: &[String],
        subscribed: &[ResolvedRuleItem],
    ) -> Self {
        let mut subscribed_rules = Vec::new();
        let mut website_patterns: Vec<String> = local_sites
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let mut active_subscribed = 0usize;

        for item in subscribed {
            if !item.is_active() {
                continue;
            }
            active_subscribed += 1;
            match item.kind {
                RuleKind::Website => {
                    for p in &item.patterns {
                        let clean = p.trim();
                        if !clean.is_empty() {
                            website_patterns.push(clean.to_string());
                        }
                    }
                }
                RuleKind::App | RuleKind::Adapter => {
                    if let Some(matcher) = &item.matcher {
                        subscribed_rules.push(CompiledAppEntry {
                            priority: item.priority,
                            matcher: matcher.clone(),
                            mode: item.mode,
                            adapter: item.adapter.clone(),
                        });
                    }
                }
                RuleKind::Unknown => {}
            }
        }

        // Highest explicit priority wins first while preserving manifest order for ties.
        subscribed_rules.sort_by(|a, b| b.priority.cmp(&a.priority));

        Self {
            local_apps: local_apps.to_vec(),
            subscribed_rules,
            website_patterns,
            active_rule_count: local_apps.len() + local_sites.len() + active_subscribed,
        }
    }

    pub fn website_patterns(&self) -> &[String] {
        &self.website_patterns
    }

    pub fn active_rule_count(&self) -> usize {
        self.active_rule_count
    }

    /// Resolves capture mode for a process (manual user app rules take priority over subscriptions).
    pub fn resolve_process_mode(&self, process: &str) -> Option<AppCaptureMode> {
        if let Some(mode) = crate::rules::match_app_rule(process, &self.local_apps) {
            return Some(mode);
        }
        let snap = WindowSnapshot::from_process(process);
        self.subscribed_rules
            .iter()
            .find(|r| r.mode.is_some() && r.matcher.matches(&snap))
            .and_then(|r| r.mode)
    }

    pub fn is_process_disabled(&self, process: &str) -> bool {
        self.resolve_process_mode(process) == Some(AppCaptureMode::Disabled)
    }

    /// Resolves clipboard staging delay, copy allowance, and copy/paste shortcuts for a window.
    pub fn action_policy_for_window(&self, snap: &WindowSnapshot) -> ProcessActionPolicy {
        self.resolve_capture_profile(snap, None, None, None, None)
            .action_policy()
    }

    /// Resolves clipboard & keystroke policy for a process basename when no HWND snapshot is needed.
    pub fn action_policy_for_process(&self, process: &str) -> ProcessActionPolicy {
        let snap = WindowSnapshot::from_process(process);
        self.action_policy_for_window(&snap)
    }

    /// Resolves clipboard staging delay and `Ctrl+C` allowance for deferred/button fetches.
    pub fn clipboard_policy_for_process(&self, process: &str) -> (Option<u32>, bool) {
        let policy = self.action_policy_for_process(process);
        (policy.staged_write_ms, policy.allow_ctrl_c)
    }

    pub fn browser_adapter_for(&self, snap: &WindowSnapshot) -> Option<(Vec<String>, Vec<String>)> {
        let mut matched = false;
        let mut address_bar_ids = Vec::new();
        let mut title_suffixes = Vec::new();
        for entry in &self.subscribed_rules {
            if let Some(spec) = &entry.adapter
                && spec.is_browser
                && entry.matcher.matches(snap)
            {
                matched = true;
                address_bar_ids.extend(spec.address_bar_ids.iter().cloned());
                title_suffixes.extend(spec.title_suffixes.iter().cloned());
            }
        }
        matched.then_some((address_bar_ids, title_suffixes))
    }

    /// Resolves the full capture & editability profile across foreground, trigger, point, start, and end windows.
    pub fn resolve_capture_profile(
        &self,
        fg: &WindowSnapshot,
        trigger: Option<&WindowSnapshot>,
        point: Option<&WindowSnapshot>,
        start: Option<&WindowSnapshot>,
        end: Option<&WindowSnapshot>,
    ) -> EffectiveWindowProfile {
        let mut profile = EffectiveWindowProfile {
            mode: crate::rules::match_app_rule(&fg.process, &self.local_apps),
            ..Default::default()
        };

        let mut uia_decided = false;
        let mut suppress_non_ibeam_opt: Option<bool> = None;
        let mut cursor_exempt_opt: Option<bool> = None;
        let mut client_area_only_opt: Option<bool> = None;
        let mut allow_deferred_opt: Option<bool> = None;
        let mut copy_policy_decided = false;
        let mut copy_shortcut_opt: Option<CopyShortcut> = None;
        let mut paste_shortcut_opt: Option<PasteShortcut> = None;
        let mut insets_decided = false;

        for entry in &self.subscribed_rules {
            let fg_match = entry.matcher.matches(fg);

            if let Some(spec) = &entry.adapter {
                // Non-IBeam suppression spans foreground/trigger/start/end so dragging out of file lists works.
                if let Some(suppress) = spec.suppress_non_ibeam
                    && suppress_non_ibeam_opt.is_none()
                    && (fg_match
                        || trigger.is_some_and(|s| entry.matcher.matches(s))
                        || start.is_some_and(|s| entry.matcher.matches(s))
                        || end.is_some_and(|s| entry.matcher.matches(s)))
                {
                    suppress_non_ibeam_opt = Some(suppress);
                }

                // Read-only `never` override applies if ANY hovered/foreground/trigger window matches
                // (e.g. a floating image preview child or modal popup).
                if spec.editable == EditablePolicy::Never
                    && (fg_match
                        || trigger.is_some_and(|s| entry.matcher.matches(s))
                        || point.is_some_and(|s| entry.matcher.matches(s)))
                {
                    profile.editable = EditablePolicy::Never;
                }
            }

            if !fg_match {
                continue;
            }

            if profile.mode.is_none()
                && let Some(m) = entry.mode
            {
                profile.mode = Some(m);
            }

            let Some(spec) = &entry.adapter else {
                continue;
            };

            if !uia_decided && spec.uia != UiaPolicy::Default {
                profile.uia_skip = spec.uia == UiaPolicy::Skip;
                uia_decided = true;
            }
            if cursor_exempt_opt.is_none() {
                cursor_exempt_opt = spec.cursor_exempt;
            }
            if client_area_only_opt.is_none() {
                client_area_only_opt = spec.client_area_only;
            }
            if allow_deferred_opt.is_none() {
                allow_deferred_opt = spec.allow_deferred;
            }
            if !copy_policy_decided && (spec.allow_ctrl_c.is_some() || spec.copy_shortcut.is_some())
            {
                copy_policy_decided = true;
                if spec.allow_ctrl_c == Some(false)
                    || spec.copy_shortcut == Some(CopyShortcut::None)
                {
                    profile.allow_ctrl_c = false;
                    copy_shortcut_opt = Some(CopyShortcut::None);
                } else {
                    profile.allow_ctrl_c = true;
                    copy_shortcut_opt = Some(spec.copy_shortcut.unwrap_or(CopyShortcut::CtrlC));
                }
            }
            if paste_shortcut_opt.is_none() {
                paste_shortcut_opt = spec.paste_shortcut;
            }
            if profile.paste_settle_ms.is_none() {
                profile.paste_settle_ms = spec.paste_settle_ms;
            }
            if !insets_decided && let Some(insets) = spec.client_insets {
                profile.client_insets = insets;
                insets_decided = true;
            }
            for trigger_kind in &spec.disable_triggers {
                if *trigger_kind != RuleTriggerKind::Unknown
                    && !profile.disable_triggers.contains(trigger_kind)
                {
                    profile.disable_triggers.push(*trigger_kind);
                }
            }
            if spec.is_browser {
                profile.is_browser = true;
                profile
                    .address_bar_ids
                    .extend(spec.address_bar_ids.iter().cloned());
                profile
                    .title_suffixes
                    .extend(spec.title_suffixes.iter().cloned());
            }
            if profile.staged_write_ms.is_none() {
                profile.staged_write_ms = spec.staged_write_ms;
            }
            if profile.auto_copy_ms.is_none() {
                profile.auto_copy_ms = spec.auto_copy_ms;
            }
            if profile.prefer_place == BarPlacePolicy::Auto
                && spec.prefer_place != BarPlacePolicy::Auto
            {
                profile.prefer_place = spec.prefer_place;
            }
            if profile.editable == EditablePolicy::Default
                && spec.editable != EditablePolicy::Default
            {
                profile.editable = spec.editable;
                if spec.editable == EditablePolicy::ClientCursors {
                    profile.editable_cursors = spec.editable_cursors.clone();
                }
            }
        }

        profile.suppress_non_ibeam = suppress_non_ibeam_opt.unwrap_or(false);
        profile.cursor_exempt = cursor_exempt_opt.unwrap_or(false);
        profile.client_area_only = client_area_only_opt.unwrap_or(false);
        profile.allow_deferred = allow_deferred_opt.unwrap_or(true);
        if let Some(shortcut) = copy_shortcut_opt {
            profile.copy_shortcut = shortcut;
        }
        if let Some(shortcut) = paste_shortcut_opt {
            profile.paste_shortcut = shortcut;
        }

        profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_major_version_requires_upgrade() {
        let raw = r#"{
          "schema": "flyclip.rules/v2",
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
          "schema": "flyclip.rules/v1",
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
          "schema": "flyclip.rules/v1",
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

        let manifest = parse_and_validate_manifest(raw, "0.1.0").expect("should parse v1 manifest");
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
          "schema": "flyclip.rules/v1",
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
        let manifest = parse_and_validate_manifest(raw, "0.1.0").unwrap();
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
          "schema": "flyclip.rules/v1",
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
        let manifest = parse_and_validate_manifest(raw, "0.1.0").unwrap();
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
    fn negative_matchers_priority_shortcuts_triggers_and_insets_work() {
        let raw = r#"{
          "schema": "flyclip.rules/v1",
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

        let manifest = parse_and_validate_manifest(raw, "0.1.0").unwrap();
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
}
