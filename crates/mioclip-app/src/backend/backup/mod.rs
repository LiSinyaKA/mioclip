//! Local backup/restore and WebDAV / S3 cloud sync facade.

pub mod archive;
pub mod config;
pub mod s3;
pub mod security;
pub mod webdav;

use std::fs;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use mioclip_runtime::settings;

use crate::backend::{
    BackupPreview, BackupRestoreReport, BackupSummary, CloudSyncPublicConfig, CloudTestReport,
    CloudUploadReport, MODEL, SaveCloudSyncInput,
};

struct PendingCloudArchive {
    provider: String,
    bytes: Vec<u8>,
}

static PENDING_CLOUD: LazyLock<Mutex<Option<PendingCloudArchive>>> =
    LazyLock::new(|| Mutex::new(None));

static DIRECT_AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .max_redirects(5)
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build();
    ureq::Agent::new_with_config(config)
});

static PROXIED_AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .max_redirects(5)
        .proxy(ureq::Proxy::try_from_env())
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build();
    ureq::Agent::new_with_config(config)
});

pub(super) fn agent_for(target_url: &str) -> &'static ureq::Agent {
    let is_loopback = url::Url::parse(target_url.trim())
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .is_some_and(|host| {
            let bare = host.trim_start_matches('[').trim_end_matches(']');
            bare.eq_ignore_ascii_case("localhost")
                || bare.to_ascii_lowercase().ends_with(".localhost")
                || bare
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        });
    if is_loopback {
        &DIRECT_AGENT
    } else {
        &PROXIED_AGENT
    }
}

fn require_config_dir() -> Result<std::path::PathBuf, String> {
    settings::config_dir().ok_or_else(|| "找不到 MioClip 配置目录".to_owned())
}

pub fn pick_save_backup_path(default_name: &str) -> String {
    #[cfg(windows)]
    {
        let mut filter_utf16: Vec<u16> = Vec::new();
        filter_utf16.extend("MioClip Backup (*.zip)\0*.zip\0All Files (*.*)\0*.*\0".encode_utf16());
        filter_utf16.push(0);

        let def_ext: Vec<u16> = "zip\0".encode_utf16().collect();
        let mut file_buf = vec![0u16; 4096];
        let initial: Vec<u16> = default_name.encode_utf16().collect();
        let copy_len = initial.len().min(file_buf.len() - 1);
        file_buf[..copy_len].copy_from_slice(&initial[..copy_len]);

        let mut ofn = windows::Win32::UI::Controls::Dialogs::OPENFILENAMEW {
            lStructSize: std::mem::size_of::<windows::Win32::UI::Controls::Dialogs::OPENFILENAMEW>()
                as u32,
            lpstrFilter: windows::core::PCWSTR(filter_utf16.as_ptr()),
            lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrDefExt: windows::core::PCWSTR(def_ext.as_ptr()),
            Flags: windows::Win32::UI::Controls::Dialogs::OFN_OVERWRITEPROMPT
                | windows::Win32::UI::Controls::Dialogs::OFN_PATHMUSTEXIST
                | windows::Win32::UI::Controls::Dialogs::OFN_NOCHANGEDIR,
            ..Default::default()
        };
        // SAFETY: Buffers live for the entire synchronous GetSaveFileNameW call.
        let ok =
            unsafe { windows::Win32::UI::Controls::Dialogs::GetSaveFileNameW(&mut ofn).as_bool() };
        if ok {
            let len = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            String::from_utf16_lossy(&file_buf[..len])
        } else {
            String::new()
        }
    }
    #[cfg(not(windows))]
    {
        let _ = default_name;
        String::new()
    }
}

pub fn load_public_config() -> CloudSyncPublicConfig {
    let Some(dir) = settings::config_dir() else {
        return config::CloudSyncConfig::default().to_public();
    };
    config::load_from(&dir).to_public()
}

pub fn save_config(input: SaveCloudSyncInput) -> Result<CloudSyncPublicConfig, String> {
    let dir = require_config_dir()?;
    let mut cfg = config::load_from(&dir);
    cfg.apply_input(input);
    config::save_to(&dir, &cfg)?;
    Ok(cfg.to_public())
}

pub fn export_local(path: &str, include_secrets: bool) -> Result<BackupSummary, String> {
    let dir = require_config_dir()?;
    let target = Path::new(path.trim());
    if path.trim().is_empty() {
        return Err("请选择导出文件路径".into());
    }
    let (zip_bytes, mut summary) = {
        let model = MODEL.lock().unwrap();
        let subs_count = model.subs.describe_all(false).len();
        archive::create_backup_bytes(
            &dir,
            &model.prefs,
            &model.entries,
            subs_count,
            include_secrets,
        )?
    };
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建导出目录失败: {e}"))?;
    }
    let tmp = target.with_extension("zip.tmp");
    fs::write(&tmp, &zip_bytes).map_err(|e| format!("写入备份文件失败: {e}"))?;
    fs::rename(&tmp, target).map_err(|e| format!("保存备份文件失败: {e}"))?;
    summary.saved_path = Some(target.to_string_lossy().into_owned());
    Ok(summary)
}

pub fn inspect_local(path: &str) -> Result<BackupPreview, String> {
    let bytes = fs::read(path.trim()).map_err(|e| format!("读取备份文件失败: {e}"))?;
    archive::inspect_backup_bytes("local", &bytes)
}

pub fn restore_local(path: &str) -> Result<BackupRestoreReport, String> {
    let dir = require_config_dir()?;
    let bytes = fs::read(path.trim()).map_err(|e| format!("读取备份文件失败: {e}"))?;
    let mut model = MODEL.lock().unwrap();
    let report = archive::restore_backup_bytes(&dir, &model.prefs, &model.entries, &bytes)?;
    model.reload_after_restore();
    Ok(report)
}

pub fn test_cloud(provider: &str) -> Result<CloudTestReport, String> {
    let dir = require_config_dir()?;
    let cfg = config::load_from(&dir);
    match config::normalize_provider(provider) {
        "s3" => s3::test_connection(&cfg.s3),
        _ => webdav::test_connection(&cfg.webdav),
    }
}

pub fn upload_cloud(provider: &str) -> Result<CloudUploadReport, String> {
    let dir = require_config_dir()?;
    let mut cfg = config::load_from(&dir);
    let prov = config::normalize_provider(provider);
    let include_secrets = if prov == "s3" {
        cfg.s3.include_secrets
    } else {
        cfg.webdav.include_secrets
    };

    let (zip_bytes, summary) = {
        let model = MODEL.lock().unwrap();
        let subs_count = model.subs.describe_all(false).len();
        archive::create_backup_bytes(
            &dir,
            &model.prefs,
            &model.entries,
            subs_count,
            include_secrets,
        )?
    };

    let remote_url = match prov {
        "s3" => s3::upload(&cfg.s3, &zip_bytes)?,
        _ => webdav::upload(&cfg.webdav, &zip_bytes)?,
    };

    let synced_at_ms = archive::now_millis();
    if prov == "s3" {
        cfg.s3.last_synced_at_ms = synced_at_ms;
        cfg.s3.last_remote_bytes = Some(summary.bytes);
    } else {
        cfg.webdav.last_synced_at_ms = synced_at_ms;
        cfg.webdav.last_remote_bytes = Some(summary.bytes);
    }
    let _ = config::save_to(&dir, &cfg);

    Ok(CloudUploadReport {
        provider: prov.to_owned(),
        remote_url,
        summary,
        synced_at_ms,
    })
}

pub fn inspect_cloud(provider: &str) -> Result<BackupPreview, String> {
    let dir = require_config_dir()?;
    let cfg = config::load_from(&dir);
    let prov = config::normalize_provider(provider);
    let (bytes, _) = match prov {
        "s3" => s3::download(&cfg.s3)?,
        _ => webdav::download(&cfg.webdav)?,
    };
    let preview = archive::inspect_backup_bytes(prov, &bytes)?;
    *PENDING_CLOUD.lock().unwrap() = Some(PendingCloudArchive {
        provider: prov.to_owned(),
        bytes,
    });
    Ok(preview)
}

pub fn restore_cloud(provider: &str) -> Result<BackupRestoreReport, String> {
    let dir = require_config_dir()?;
    let mut cfg = config::load_from(&dir);
    let prov = config::normalize_provider(provider);

    let cached = {
        let mut slot = PENDING_CLOUD.lock().unwrap();
        if slot.as_ref().is_some_and(|p| p.provider == prov) {
            slot.take().map(|p| p.bytes)
        } else {
            None
        }
    };
    let bytes = match cached {
        Some(b) => b,
        None => match prov {
            "s3" => s3::download(&cfg.s3)?.0,
            _ => webdav::download(&cfg.webdav)?.0,
        },
    };
    let size = bytes.len() as u64;

    let report = {
        let mut model = MODEL.lock().unwrap();
        let rep = archive::restore_backup_bytes(&dir, &model.prefs, &model.entries, &bytes)?;
        model.reload_after_restore();
        rep
    };

    let synced_at_ms = archive::now_millis();
    if prov == "s3" {
        cfg.s3.last_synced_at_ms = synced_at_ms;
        cfg.s3.last_remote_bytes = Some(size);
    } else {
        cfg.webdav.last_synced_at_ms = synced_at_ms;
        cfg.webdav.last_remote_bytes = Some(size);
    }
    let _ = config::save_to(&dir, &cfg);

    Ok(report)
}

pub fn clear_cloud(provider: &str) -> Result<(), String> {
    let dir = require_config_dir()?;
    let mut cfg = config::load_from(&dir);
    let prov = config::normalize_provider(provider);
    match prov {
        "s3" => {
            s3::delete_remote(&cfg.s3)?;
            cfg.s3.last_remote_bytes = None;
        }
        _ => {
            webdav::delete_remote(&cfg.webdav)?;
            cfg.webdav.last_remote_bytes = None;
        }
    }
    *PENDING_CLOUD.lock().unwrap() = None;
    config::save_to(&dir, &cfg)
}
