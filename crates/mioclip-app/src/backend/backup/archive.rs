//! Portable `.zip` backup archive creation, inspection, and safe restoration.
//!
//! Archive layout (`mioclip.backup/v1`):
//! - `manifest.json`: schema, appVersion, createdAt, deviceName, includesSecrets, counts
//! - `settings.json`: shared settings (`Settings::sync_value()`)
//! - `locals_synced.json`: portable local fields (`clipboard fallback`, `extension options`,
//!   `extension sources`, `app rules`, `excluded urls`)
//! - `rule_subscriptions.json`: subscribed rules metadata (if present)
//! - `extensions/...`: installed extension directories
//!
//! Machine-local keys (`hotkey`, `shortcut enabled`, `start with windows`, `silent start`)
//! and `cloud_sync.json` / `mioclip.log` / `stats.json` / `rules_cache/` are never overwritten.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use mioclip_ext::model::OptionType;
use mioclip_ext::registry::ExtensionEntry;
use mioclip_runtime::settings::Settings;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::backend::{BackupPreview, BackupRestoreReport, BackupSummary};

pub const BACKUP_SCHEMA: &str = "mioclip.backup/v1";
pub const SYNC_ARCHIVE_FILENAME: &str = "mioclip-sync.zip";
pub const MAX_BACKUP_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

const PORTABLE_LOCAL_KEYS: &[&str] = &[
    "clipboard fallback",
    "extension options",
    "extension sources",
    "app rules",
    "excluded urls",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub schema: String,
    pub app_version: String,
    pub created_at: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub includes_secrets: bool,
    #[serde(default)]
    pub extension_count: usize,
    #[serde(default)]
    pub rule_count: usize,
    #[serde(default)]
    pub subscription_count: usize,
}

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Converts epoch ms into `(year, month, day, hour, minute, second)` UTC using Howard Hinnant's algorithm.
fn civil_utc_parts(millis: u64) -> (i64, u64, u64, i64, i64, i64) {
    let total_secs = (millis / 1000) as i64;
    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if month <= 2 { 1 } else { 0 };
    (year, month, day, hour, minute, second)
}

/// Formats epoch ms as `(ISO-8601 UTC, YYYYMMDD-HHMMSS)`.
pub fn format_utc_timestamps(millis: u64) -> (String, String) {
    let (y, m, d, h, min, s) = civil_utc_parts(millis);
    (
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}Z"),
        format!("{y:04}{m:02}{d:02}-{h:02}{min:02}{s:02}"),
    )
}

/// Formats epoch ms as AWS SigV4 `(YYYYMMDD, YYYYMMDDTHHMMSSZ)`.
pub fn format_amz_timestamps(millis: u64) -> (String, String) {
    let (y, m, d, h, min, s) = civil_utc_parts(millis);
    (
        format!("{y:04}{m:02}{d:02}"),
        format!("{y:04}{m:02}{d:02}T{h:02}{min:02}{s:02}Z"),
    )
}

pub fn default_backup_filename() -> String {
    let (_, stamp) = format_utc_timestamps(now_millis());
    format!("MioClip-Backup-{stamp}.zip")
}

fn current_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Windows".into())
}

/// Collects top-level `OptionType::Secret` option IDs per extension ID.
fn collect_secret_schema(entries: &[ExtensionEntry]) -> HashMap<String, HashSet<String>> {
    let mut map = HashMap::new();
    for entry in entries {
        let Some(ext) = entry.extension.as_ref() else {
            continue;
        };
        let ext_id = ext
            .identifier
            .clone()
            .or_else(|| entry.identifier.clone())
            .unwrap_or_else(|| {
                entry
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            });
        let top_secrets: HashSet<String> = ext
            .options
            .iter()
            .filter(|opt| matches!(opt.kind, OptionType::Secret))
            .map(|opt| opt.identifier.clone())
            .collect();
        if !top_secrets.is_empty() {
            map.insert(ext_id, top_secrets);
        }
    }
    map
}

fn strip_secrets_from_options(
    options: &HashMap<String, HashMap<String, String>>,
    entries: &[ExtensionEntry],
) -> HashMap<String, HashMap<String, String>> {
    let schema = collect_secret_schema(entries);
    let mut out = options.clone();
    for (ext_id, ext_opts) in &mut out {
        let Some(top_secrets) = schema.get(ext_id) else {
            continue;
        };
        for key in top_secrets {
            ext_opts.remove(key);
        }
    }
    out
}

fn merge_preserved_secrets(
    incoming: &mut HashMap<String, HashMap<String, String>>,
    existing: &HashMap<String, HashMap<String, String>>,
    entries: &[ExtensionEntry],
) {
    let schema = collect_secret_schema(entries);
    for (ext_id, top_secrets) in schema {
        let Some(old_opts) = existing.get(&ext_id) else {
            continue;
        };
        let target = incoming.entry(ext_id).or_default();
        for key in top_secrets {
            if let Some(old_val) = old_opts.get(&key)
                && !old_val.is_empty()
                && !target.contains_key(&key)
            {
                target.insert(key, old_val.clone());
            }
        }
    }
}

fn should_skip_file(name: &str) -> bool {
    name.eq_ignore_ascii_case(".DS_Store")
        || name.eq_ignore_ascii_case("thumbs.db")
        || name.ends_with(".tmp")
}

fn add_dir_recursive<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    opts: SimpleFileOptions,
    base: &Path,
    prefix: &str,
) -> Result<(), String> {
    if !base.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(base)
        .map_err(|e| format!("读取扩展目录失败: {e}"))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if should_skip_file(&name) {
            continue;
        }
        let path = entry.path();
        let rel = format!("{prefix}/{name}");
        if path.is_dir() {
            add_dir_recursive(zip, opts, &path, &rel)?;
        } else if path.is_file() {
            let bytes = fs::read(&path).map_err(|e| format!("读取扩展文件失败 ({rel}): {e}"))?;
            zip.start_file(&rel, opts)
                .map_err(|e| format!("写入压缩包失败 ({rel}): {e}"))?;
            zip.write_all(&bytes)
                .map_err(|e| format!("写入压缩包数据失败 ({rel}): {e}"))?;
        }
    }
    Ok(())
}

fn count_extension_dirs(ext_dir: &Path) -> usize {
    let Ok(rd) = fs::read_dir(ext_dir) else {
        return 0;
    };
    rd.filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .count()
}

fn count_subscriptions_in_file(path: &Path) -> usize {
    let Ok(raw) = fs::read_to_string(path) else {
        return 0;
    };
    serde_json::from_str::<Value>(&raw)
        .ok()
        .and_then(|v| {
            v.as_array().map(|a| a.len()).or_else(|| {
                v.get("subscriptions")
                    .and_then(|s| s.as_array())
                    .map(|a| a.len())
            })
        })
        .unwrap_or(0)
}

/// Validates that a ZIP entry name is a strictly relative path with no traversal or drive prefix.
fn sanitize_zip_path(name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(format!("备份包包含不安全路径: {name}"));
    }
    let normalized = name.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(format!("备份包包含路径穿越: {name}"));
        }
        let p = Path::new(part);
        if p.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(format!("备份包包含非法路径段: {name}"));
        }
        out.push(part);
    }
    Ok(out)
}

/// Creates a portable MioClip backup archive in memory.
pub fn create_backup_bytes(
    config_dir: &Path,
    prefs: &Settings,
    entries: &[ExtensionEntry],
    subs_count: usize,
    include_secrets: bool,
) -> Result<(Vec<u8>, BackupSummary), String> {
    let ext_dir = config_dir.join("extensions");
    let ext_count = count_extension_dirs(&ext_dir);
    let subs_file = config_dir.join("rule_subscriptions.json");
    let effective_subs_count = if subs_count > 0 {
        subs_count
    } else {
        count_subscriptions_in_file(&subs_file)
    };
    let rule_count = prefs.app_rules.len() + prefs.excluded_urls.len();
    let (created_at, _) = format_utc_timestamps(now_millis());

    let manifest = BackupManifest {
        schema: BACKUP_SCHEMA.into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        created_at: created_at.clone(),
        device_name: current_device_name(),
        includes_secrets: include_secrets,
        extension_count: ext_count,
        rule_count,
        subscription_count: effective_subs_count,
    };

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let manifest_bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| format!("序列化 manifest 失败: {e}"))?;
        zip.start_file("manifest.json", opts)
            .map_err(|e| format!("写入 manifest 失败: {e}"))?;
        zip.write_all(&manifest_bytes)
            .map_err(|e| format!("写入 manifest 数据失败: {e}"))?;

        let settings_bytes = serde_json::to_vec_pretty(&prefs.sync_value())
            .map_err(|e| format!("序列化 settings 失败: {e}"))?;
        zip.start_file("settings.json", opts)
            .map_err(|e| format!("写入 settings 失败: {e}"))?;
        zip.write_all(&settings_bytes)
            .map_err(|e| format!("写入 settings 数据失败: {e}"))?;

        let ext_options = if include_secrets {
            prefs.extension_options.clone()
        } else {
            strip_secrets_from_options(&prefs.extension_options, entries)
        };
        let locals_synced = json!({
            "clipboard fallback": prefs.clipboard_fallback,
            "extension options": ext_options,
            "extension sources": prefs.extension_sources,
            "app rules": prefs.app_rules,
            "excluded urls": prefs.excluded_urls,
        });
        let locals_bytes = serde_json::to_vec_pretty(&locals_synced)
            .map_err(|e| format!("序列化 locals_synced 失败: {e}"))?;
        zip.start_file("locals_synced.json", opts)
            .map_err(|e| format!("写入 locals_synced 失败: {e}"))?;
        zip.write_all(&locals_bytes)
            .map_err(|e| format!("写入 locals_synced 数据失败: {e}"))?;

        if subs_file.is_file() {
            let subs_bytes =
                fs::read(&subs_file).map_err(|e| format!("读取规则订阅文件失败: {e}"))?;
            zip.start_file("rule_subscriptions.json", opts)
                .map_err(|e| format!("写入规则订阅失败: {e}"))?;
            zip.write_all(&subs_bytes)
                .map_err(|e| format!("写入规则订阅数据失败: {e}"))?;
        }

        add_dir_recursive(&mut zip, opts, &ext_dir, "extensions")?;
        zip.finish().map_err(|e| format!("封装备份包失败: {e}"))?;
    }

    let bytes = cursor.into_inner();
    if bytes.len() as u64 > MAX_BACKUP_BYTES {
        return Err("备份包体积超过 64 MB 限制".into());
    }
    let summary = BackupSummary {
        bytes: bytes.len() as u64,
        created_at,
        includes_secrets: include_secrets,
        extension_count: ext_count,
        rule_count,
        subscription_count: effective_subs_count,
        saved_path: None,
    };
    Ok((bytes, summary))
}

fn read_bounded<R: Read>(reader: R, limit: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取备份条目失败 ({label}): {e}"))?;
    if buf.len() as u64 > limit {
        return Err(format!("备份条目超过大小限制 ({label})"));
    }
    Ok(buf)
}

fn validate_and_read_manifest(bytes: &[u8]) -> Result<BackupManifest, String> {
    if bytes.len() as u64 > MAX_BACKUP_BYTES {
        return Err("备份包体积超过 64 MB 限制".into());
    }
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("无效的备份 ZIP 文件: {e}"))?;

    let mut total_uncompressed = 0u64;
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("读取备份索引失败: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("读取备份条目名失败: {e}"))?
            .into_owned();
        if !name.ends_with('/') {
            let _ = sanitize_zip_path(&name)?;
        }
        total_uncompressed = total_uncompressed.saturating_add(entry.size());
        if total_uncompressed > MAX_BACKUP_BYTES {
            return Err("解压后总体积超过 64 MB 安全限制".into());
        }
    }

    let manifest_file = archive
        .by_name("manifest.json")
        .map_err(|_| "备份包缺少 manifest.json，不是有效的 MioClip 备份".to_string())?;
    let manifest_bytes = read_bounded(manifest_file, 1024 * 1024, "manifest.json")?;
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| format!("解析 manifest.json 失败: {e}"))?;
    if manifest.schema != BACKUP_SCHEMA {
        return Err(format!(
            "不支持的备份格式版本: {}（需要 {BACKUP_SCHEMA}）",
            manifest.schema
        ));
    }
    Ok(manifest)
}

/// Validates and summarizes a backup archive without modifying disk state.
pub fn inspect_backup_bytes(source: &str, bytes: &[u8]) -> Result<BackupPreview, String> {
    let manifest = validate_and_read_manifest(bytes)?;
    Ok(BackupPreview {
        source: source.to_owned(),
        app_version: manifest.app_version,
        created_at: manifest.created_at,
        device_name: manifest.device_name,
        includes_secrets: manifest.includes_secrets,
        extension_count: manifest.extension_count,
        rule_count: manifest.rule_count,
        subscription_count: manifest.subscription_count,
        bytes: bytes.len() as u64,
    })
}

fn read_json_object(path: &Path) -> Map<String, Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

fn write_json_atomic(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("序列化 JSON 失败: {e}"))?;
    fs::write(&tmp, text).map_err(|e| format!("写入临时文件失败: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("替换配置文件失败: {e}"))?;
    Ok(())
}

/// Restores a validated backup archive into `config_dir`, preserving machine-local keys
/// and existing local secrets (when the archive was exported without secrets).
pub fn restore_backup_bytes(
    config_dir: &Path,
    current_prefs: &Settings,
    current_entries: &[ExtensionEntry],
    bytes: &[u8],
) -> Result<BackupRestoreReport, String> {
    let manifest = validate_and_read_manifest(bytes)?;
    fs::create_dir_all(config_dir).map_err(|e| format!("创建配置目录失败: {e}"))?;

    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("打开备份包失败: {e}"))?;

    // 1. Read settings.json (shared settings)
    let incoming_settings: Option<Value> = archive
        .by_name("settings.json")
        .ok()
        .map(|f| read_bounded(f, MAX_ENTRY_BYTES, "settings.json"))
        .transpose()?
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .filter(|v| v.is_object());

    // 2. Read locals_synced.json (portable local keys)
    let incoming_locals: Option<Map<String, Value>> = archive
        .by_name("locals_synced.json")
        .ok()
        .map(|f| read_bounded(f, MAX_ENTRY_BYTES, "locals_synced.json"))
        .transpose()?
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        });

    // 3. Read rule_subscriptions.json if present
    let incoming_subs: Option<Vec<u8>> = archive
        .by_name("rule_subscriptions.json")
        .ok()
        .map(|f| read_bounded(f, MAX_ENTRY_BYTES, "rule_subscriptions.json"))
        .transpose()?;

    // 4. Extract extensions/ into a sibling staging folder
    let staging_ext = config_dir.join("extensions.restore.tmp");
    let backup_ext = config_dir.join("extensions.restore.prev");
    let target_ext = config_dir.join("extensions");
    if staging_ext.exists() {
        let _ = fs::remove_dir_all(&staging_ext);
    }
    if backup_ext.exists() {
        let _ = fs::remove_dir_all(&backup_ext);
    }
    let mut has_extensions_payload = false;
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("读取扩展压缩条目失败: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("读取扩展压缩条目名失败: {e}"))?
            .into_owned();
        if entry.is_dir() || !name.starts_with("extensions/") {
            continue;
        }
        let rel_full = sanitize_zip_path(&name)?;
        let rel = rel_full
            .strip_prefix("extensions")
            .map_err(|_| format!("无效扩展路径: {name}"))?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        has_extensions_payload = true;
        let out_path = staging_ext.join(rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建扩展目录失败: {e}"))?;
        }
        let data = read_bounded(entry, MAX_ENTRY_BYTES, &name)?;
        let mut f = File::create(&out_path).map_err(|e| format!("写入扩展文件失败: {e}"))?;
        f.write_all(&data)
            .map_err(|e| format!("保存扩展文件失败: {e}"))?;
    }

    // 5. Swap extensions directory atomically with rollback on failure
    // Also swap an empty staging dir when restoring a 0-extension backup so
    // extensions installed after the backup are cleanly removed.
    let should_swap_ext = has_extensions_payload || manifest.extension_count == 0;
    if should_swap_ext {
        if !has_extensions_payload {
            fs::create_dir_all(&staging_ext).map_err(|e| format!("创建空扩展目录失败: {e}"))?;
        }
        if target_ext.exists() {
            fs::rename(&target_ext, &backup_ext).map_err(|e| {
                let _ = fs::remove_dir_all(&staging_ext);
                format!("备份现有扩展目录失败: {e}")
            })?;
        }
        if let Err(e) = fs::rename(&staging_ext, &target_ext) {
            if backup_ext.exists() {
                let _ = fs::rename(&backup_ext, &target_ext);
            }
            let _ = fs::remove_dir_all(&staging_ext);
            return Err(format!("替换扩展目录失败: {e}"));
        }
        if backup_ext.exists() {
            let _ = fs::remove_dir_all(&backup_ext);
        }
    } else if staging_ext.exists() {
        let _ = fs::remove_dir_all(&staging_ext);
    }

    // 6. Write settings.json
    if let Some(settings_val) = incoming_settings {
        write_json_atomic(&config_dir.join("settings.json"), &settings_val)?;
    }

    // 7. Merge portable local keys into locals.json while preserving device-local keys & secrets
    if let Some(mut locals_in) = incoming_locals {
        let locals_path = config_dir.join("locals.json");
        let mut merged = read_json_object(&locals_path);

        if !manifest.includes_secrets
            && let Some(ext_opts_val) = locals_in.get("extension options")
            && let Ok(mut parsed_opts) = serde_json::from_value::<
                HashMap<String, HashMap<String, String>>,
            >(ext_opts_val.clone())
        {
            merge_preserved_secrets(
                &mut parsed_opts,
                &current_prefs.extension_options,
                current_entries,
            );
            if let Ok(val) = serde_json::to_value(parsed_opts) {
                locals_in.insert("extension options".into(), val);
            }
        }

        for key in PORTABLE_LOCAL_KEYS {
            if let Some(val) = locals_in.remove(*key) {
                merged.insert((*key).to_owned(), val);
            }
        }
        write_json_atomic(&locals_path, &Value::Object(merged))?;
    }

    // 8. Write rule_subscriptions.json if present and valid JSON
    if let Some(subs_raw) = incoming_subs
        && let Ok(subs_val) = serde_json::from_slice::<Value>(&subs_raw)
    {
        write_json_atomic(&config_dir.join("rule_subscriptions.json"), &subs_val)?;
    }

    Ok(BackupRestoreReport {
        extension_count: manifest.extension_count,
        rule_count: manifest.rule_count,
        subscription_count: manifest.subscription_count,
        includes_secrets: manifest.includes_secrets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ext_entry() -> ExtensionEntry {
        let yaml = r#"
name: Secret Demo
identifier: com.test.secret-demo
options:
  - identifier: api_key
    label: API Key
    type: secret
actions:
  - title: Go
    javascript: return "ok";
"#;
        let dir = tempfile::tempdir().unwrap();
        let ext_dir = dir.path().join("SecretDemo.mioclipext");
        fs::create_dir_all(&ext_dir).unwrap();
        fs::write(ext_dir.join("Config.yaml"), yaml).unwrap();
        mioclip_ext::registry::load_entry(ext_dir)
    }

    #[test]
    fn round_trip_strips_and_preserves_secrets_and_device_keys() {
        let src = tempfile::tempdir().unwrap();
        let ext_sub = src.path().join("extensions").join("SecretDemo.mioclipext");
        fs::create_dir_all(&ext_sub).unwrap();
        fs::write(ext_sub.join("Config.yaml"), "name: Demo").unwrap();
        fs::write(
            src.path().join("cloud_sync.json"),
            "{\"activeProvider\":\"s3\"}",
        )
        .unwrap();
        fs::write(src.path().join("rule_subscriptions.json"), "[]").unwrap();

        let entry = sample_ext_entry();
        let mut prefs = Settings {
            hotkey: "Ctrl+Alt+Z".into(),
            theme: 1,
            excluded_urls: vec!["figma.com".into()],
            ..Default::default()
        };
        let mut ext_opts = HashMap::new();
        ext_opts.insert("api_key".into(), "sk-secret".into());
        ext_opts.insert("note".into(), "keep-me".into());
        prefs
            .extension_options
            .insert("com.test.secret-demo".into(), ext_opts);

        let (zip_bytes, summary) =
            create_backup_bytes(src.path(), &prefs, std::slice::from_ref(&entry), 2, false)
                .unwrap();
        assert!(!summary.includes_secrets);
        assert_eq!(summary.extension_count, 1);
        assert_eq!(summary.rule_count, 1);

        // Verify cloud_sync.json is never inside the archive
        let mut z = ZipArchive::new(Cursor::new(&zip_bytes)).unwrap();
        assert!(z.by_name("cloud_sync.json").is_err());

        // Restore onto a second machine with its own hotkey and existing local secret
        let dst = tempfile::tempdir().unwrap();
        let mut dst_prefs = Settings {
            hotkey: "Ctrl+Shift+M".into(),
            ..Default::default()
        };
        let mut old_opts = HashMap::new();
        old_opts.insert("api_key".into(), "sk-local".into());
        dst_prefs
            .extension_options
            .insert("com.test.secret-demo".into(), old_opts);
        dst_prefs.save(&dst.path().join("settings.json")).unwrap();
        fs::write(dst.path().join("cloud_sync.json"), "{\"keep\":true}").unwrap();

        let report = restore_backup_bytes(
            dst.path(),
            &dst_prefs,
            std::slice::from_ref(&entry),
            &zip_bytes,
        )
        .unwrap();
        assert_eq!(report.extension_count, 1);

        let (reloaded, _) = Settings::load(&dst.path().join("settings.json"));
        assert_eq!(reloaded.theme, 1);
        assert_eq!(reloaded.hotkey, "Ctrl+Shift+M");
        assert_eq!(reloaded.excluded_urls, vec!["figma.com"]);
        let reloaded_opts = reloaded
            .extension_options
            .get("com.test.secret-demo")
            .unwrap();
        assert_eq!(reloaded_opts.get("api_key").unwrap(), "sk-local");
        assert_eq!(reloaded_opts.get("note").unwrap(), "keep-me");
        assert!(
            dst.path()
                .join("extensions/SecretDemo.mioclipext/Config.yaml")
                .is_file()
        );
        assert_eq!(
            fs::read_to_string(dst.path().join("cloud_sync.json")).unwrap(),
            "{\"keep\":true}"
        );
    }

    #[test]
    fn sanitize_zip_path_rejects_zip_slip() {
        assert!(sanitize_zip_path("../evil.txt").is_err());
        assert!(sanitize_zip_path("extensions/../../evil.txt").is_err());
        assert!(sanitize_zip_path("/etc/passwd").is_err());
        assert!(sanitize_zip_path("C:\\Windows\\system32").is_err());
        assert_eq!(
            sanitize_zip_path("extensions/Demo/Config.yaml").unwrap(),
            PathBuf::from("extensions/Demo/Config.yaml")
        );
    }

    #[test]
    fn format_timestamps_known_epoch() {
        let (iso, stamp) = format_utc_timestamps(0);
        assert_eq!(iso, "1970-01-01T00:00:00Z");
        assert_eq!(stamp, "19700101-000000");
        let (d, dt) = format_amz_timestamps(0);
        assert_eq!(d, "19700101");
        assert_eq!(dt, "19700101T000000Z");
    }

    #[test]
    fn export_mutate_restore_applies_settings_rules_subs_and_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let ext_a = dir.path().join("extensions").join("ExtA.mioclipext");
        fs::create_dir_all(&ext_a).unwrap();
        fs::write(
            ext_a.join("Config.yaml"),
            "name: ExtA\nidentifier: com.test.exta\nactions:\n  - title: A\n    javascript: return 'a';\n",
        )
        .unwrap();
        fs::write(dir.path().join("rule_subscriptions.json"), "[]").unwrap();

        let original_prefs = Settings {
            theme: 1,
            language: 2,
            bar_offset: 12,
            hotkey: "Ctrl+Alt+A".into(),
            excluded_urls: vec!["figma.com".into()],
            ..Default::default()
        };
        original_prefs
            .save(&dir.path().join("settings.json"))
            .unwrap();
        let entries_a = vec![mioclip_ext::registry::load_entry(ext_a.clone())];

        // 1. Export backup containing ExtA and original settings
        let (backup_with_ext, sum_a) =
            create_backup_bytes(dir.path(), &original_prefs, &entries_a, 0, true).unwrap();
        assert_eq!(sum_a.extension_count, 1);

        // 2. Mutate settings, rules, and add ExtB after backup
        let ext_b = dir.path().join("extensions").join("ExtB.mioclipext");
        fs::create_dir_all(&ext_b).unwrap();
        fs::write(
            ext_b.join("Config.yaml"),
            "name: ExtB\nidentifier: com.test.extb\nactions:\n  - title: B\n    javascript: return 'b';\n",
        )
        .unwrap();
        let mutated_prefs = Settings {
            theme: 2,
            language: 1,
            bar_offset: 40,
            hotkey: "Ctrl+Shift+K".into(),
            excluded_urls: vec!["example.com".into()],
            ..Default::default()
        };
        mutated_prefs
            .save(&dir.path().join("settings.json"))
            .unwrap();

        // 3. Restore backup_with_ext -> verifies settings, rules, ExtA restored, ExtB removed, hotkey preserved
        let rep =
            restore_backup_bytes(dir.path(), &mutated_prefs, &entries_a, &backup_with_ext).unwrap();
        assert_eq!(rep.extension_count, 1);
        let (reloaded, _) = Settings::load(&dir.path().join("settings.json"));
        let subs =
            mioclip_runtime::subscriptions::SubscriptionManager::load_in(Some(dir.path().into()));
        let _compiled = subs.compile(&reloaded);
        assert_eq!(reloaded.theme, 1);
        assert_eq!(reloaded.language, 2);
        assert_eq!(reloaded.bar_offset, 12);
        assert_eq!(reloaded.excluded_urls, vec!["figma.com"]);
        assert_eq!(reloaded.hotkey, "Ctrl+Shift+K");
        assert!(ext_a.join("Config.yaml").is_file());
        assert!(!ext_b.exists());

        // 4. Export & restore a 0-extension backup -> removes ExtA cleanly
        let empty_dir = tempfile::tempdir().unwrap();
        let (empty_zip, sum_empty) =
            create_backup_bytes(empty_dir.path(), &mutated_prefs, &[], 0, false).unwrap();
        assert_eq!(sum_empty.extension_count, 0);
        let rep_empty = restore_backup_bytes(dir.path(), &reloaded, &[], &empty_zip).unwrap();
        assert_eq!(rep_empty.extension_count, 0);
        assert!(!ext_a.exists());
    }
}
