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
    #[cfg(target_os = "macos")]
    {
        let escaped = default_name.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("POSIX path of (choose file name default name \"{escaped}\")");
        std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default()
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--save",
                "--confirm-overwrite",
                &format!("--filename={default_name}"),
            ])
            .output()
            && out.status.success()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return path;
            }
        }
        std::process::Command::new("kdialog")
            .args(["--getsavefilename", default_name])
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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
        let subs_count = model.subs.subscription_count();
        archive::create_backup_bytes(&dir, &model.prefs, subs_count, include_secrets)?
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
    let report = archive::restore_backup_bytes(&dir, &bytes)?;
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
        let subs_count = model.subs.subscription_count();
        archive::create_backup_bytes(&dir, &model.prefs, subs_count, include_secrets)?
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
        let rep = archive::restore_backup_bytes(&dir, &bytes)?;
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

#[cfg(target_os = "windows")]
fn normalize_path_for_shell(path: &Path) -> std::path::PathBuf {
    let raw = path.to_string_lossy();
    let trimmed = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.into_owned()
    };
    std::path::PathBuf::from(trimmed.replace('/', "\\"))
}

#[cfg(not(target_os = "windows"))]
fn normalize_path_for_shell(path: &Path) -> std::path::PathBuf {
    path.to_path_buf()
}

#[cfg(target_os = "windows")]
struct ComStaGuard {
    initialized: bool,
}

#[cfg(target_os = "windows")]
impl ComStaGuard {
    fn enter() -> Self {
        use windows::Win32::System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
        };
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self {
            initialized: hr.is_ok(),
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ComStaGuard {
    fn drop(&mut self) {
        if self.initialized {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

fn spawn_file_manager_worker(task: impl FnOnce() + Send + 'static) -> Result<(), String> {
    std::thread::Builder::new()
        .name("open-file-manager".to_owned())
        .spawn(move || {
            if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)) {
                tracing::error!("打开文件管理器后台线程异常: {:?}", err);
            }
        })
        .map(|_| ())
        .map_err(|e| format!("启动打开目录线程失败: {e}"))
}

#[cfg(target_os = "windows")]
fn to_wide_null(s: &std::ffi::OsStr) -> Result<Vec<u16>, std::io::Error> {
    use std::os::windows::ffi::OsStrExt;
    let mut wide: Vec<u16> = s.encode_wide().collect();
    if wide.contains(&0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "path contains NUL byte",
        ));
    }
    wide.push(0);
    Ok(wide)
}

fn open_dir_in_default_manager_blocking(path: &Path) {
    if let Err(err) = fs::create_dir_all(path) {
        tracing::warn!("创建数据目录失败: path={} err={}", path.display(), err);
    }
    let normalized = normalize_path_for_shell(path);
    if !normalized.exists() {
        tracing::warn!("无法打开不存在的目录: {}", normalized.display());
        return;
    }

    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;
        use windows::core::PCWSTR;

        let _com = ComStaGuard::enter();
        let shell_res = to_wide_null(normalized.as_os_str()).map(|target| {
            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let hinst = unsafe {
                ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOW,
                )
            };
            hinst.0 as isize
        });
        match shell_res {
            Ok(code) if code > 32 => return,
            Ok(code) => {
                tracing::warn!(
                    "默认方式打开目录失败，回退资源管理器: path={} code={code}",
                    normalized.display()
                );
            }
            Err(err) => {
                tracing::warn!(
                    "构造目录路径失败，回退资源管理器: path={} err={err}",
                    normalized.display()
                );
            }
        }
        if let Err(spawn_err) = std::process::Command::new("explorer")
            .arg(&normalized)
            .spawn()
        {
            tracing::warn!(
                "explorer 打开目录失败: path={} err={spawn_err}",
                normalized.display()
            );
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Err(err) = std::process::Command::new("open").arg(&normalized).spawn() {
            tracing::warn!("open 打开目录失败: path={} err={err}", normalized.display());
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Err(err) = std::process::Command::new("xdg-open")
            .arg(&normalized)
            .spawn()
        {
            tracing::warn!(
                "xdg-open 打开目录失败: path={} err={err}",
                normalized.display()
            );
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = normalized;
    }
}

/// Opens the MioClip data directory in the user's default file manager on a detached
/// COM STA worker thread so third-party file managers work and the UI never blocks.
pub fn open_data_dir() -> Result<(), String> {
    let dir = require_config_dir()?;
    spawn_file_manager_worker(move || open_dir_in_default_manager_blocking(&dir))
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::normalize_path_for_shell;

    #[test]
    fn normalize_path_for_shell_strips_verbatim_and_normalizes_slashes() {
        assert_eq!(
            normalize_path_for_shell(std::path::Path::new(
                r"\\?\C:\Users\demo/AppData/Local\com.unifan.mioclip"
            )),
            std::path::PathBuf::from(r"C:\Users\demo\AppData\Local\com.unifan.mioclip")
        );
        assert_eq!(
            normalize_path_for_shell(std::path::Path::new(r"\\?\UNC\server\share/mioclip")),
            std::path::PathBuf::from(r"\\server\share\mioclip")
        );
    }
}
