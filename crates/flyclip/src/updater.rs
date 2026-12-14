//! Updates are anchored to the official repository. A manifest selects a version and
//! hashes, never an arbitrary executable URL or local destination.
use crate::downloader::DownloadProgress;
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
    process::Command,
    time::Duration,
};

const RELEASES: &str = "https://github.com/flyclip-app/flyclip/releases";
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: String,
    installer: Asset,
    portable: Asset,
}

#[derive(Deserialize)]
struct Asset {
    sha256: String,
    size: u64,
}

pub struct Update {
    pub version: String,
    pub notes: String,
    pub portable: bool,
    asset: Asset,
}

pub struct Ready {
    update: Update,
    dir: tempfile::TempDir,
}

pub fn check_update(current: &str) -> Result<Option<Update>> {
    let mut response = flyclip_exec::http::agent(Duration::from_secs(30), true)
        .get(format!("{RELEASES}/latest/download/latest.json"))
        .header("Cache-Control", "no-cache")
        .call()
        .context("无法获取版本清单 latest.json")?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_to_vec()?;
    select(&bytes, current, crate::settings::is_portable())
}

fn select(json: &[u8], current: &str, portable: bool) -> Result<Option<Update>> {
    let m: Manifest = serde_json::from_slice(json).context("无法解析版本清单")?;
    let version = Version::parse(&m.version)?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "需要正式发布版本"
    );
    if version.cmp_precedence(&Version::parse(current)?).is_le() {
        return Ok(None);
    }
    let asset = if portable { m.portable } else { m.installer };
    ensure!(
        (1..=MAX_PACKAGE).contains(&asset.size)
            && asset.sha256.len() == 64
            && asset.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
        "更新包校验信息不完整"
    );
    Ok(Some(Update {
        version: version.to_string(),
        notes: m.notes,
        portable,
        asset,
    }))
}

impl Update {
    pub fn release_url(&self) -> String {
        format!("{RELEASES}/tag/v{}", self.version)
    }
    fn package_name(&self) -> String {
        let suffix = if self.portable {
            "portable.zip"
        } else {
            "setup.exe"
        };
        format!("flyclip-v{}-windows-x86_64-{suffix}", self.version)
    }
    pub fn download(self, progress: impl FnMut(DownloadProgress)) -> Result<Ready> {
        let dir = tempfile::Builder::new()
            .prefix("flyclip-update-")
            .tempdir()?;
        let path = dir.path().join(self.package_name());
        let url = format!(
            "{RELEASES}/download/v{}/{}",
            self.version,
            self.package_name()
        );
        crate::downloader::download_limited(&url, &path, self.asset.size, progress)?;
        self.verify(&path)?;
        Ok(Ready { update: self, dir })
    }
    fn verify(&self, path: &Path) -> Result<()> {
        let mut file = File::open(path)?;
        ensure!(
            file.metadata()?.len() == self.asset.size,
            "更新包大小不匹配"
        );
        let mut hash = Sha256::new();
        io::copy(&mut file, &mut hash)?;
        ensure!(
            format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&self.asset.sha256),
            "更新包 SHA-256 校验失败"
        );
        Ok(())
    }
}

impl Ready {
    pub fn apply(self) -> Result<()> {
        let path = self.dir.path().join(self.update.package_name());
        self.update.verify(&path)?;
        if self.update.portable {
            let exe = std::env::current_exe()?;
            replace_portable(&path, &exe, |target| {
                Command::new(target)
                    .arg("--portable")
                    .arg(format!("--wait-update-parent={}", std::process::id()))
                    .spawn()?;
                Ok(())
            })
        } else {
            // Inno Setup uses the existing AppId, install location and user preferences.
            Command::new(&path)
                .arg("/NORESTART")
                .spawn()
                .context("启动安装程序失败")?;
            // Inno Setup still needs its source after we exit.
            let _installer_dir = self.dir.keep();
            Ok(())
        }
    }
}

fn replace_portable(
    package: &Path,
    exe: &Path,
    launch: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let parent = exe.parent().context("无法定位便携目录")?;
    let mut archive = zip::ZipArchive::new(File::open(package)?)?;
    let member = archive
        .by_name("flyclip.exe")
        .context("便携包缺少 flyclip.exe")?;
    let size = member.size();
    ensure!(
        member.is_file() && (1..=MAX_PACKAGE).contains(&size),
        "便携包主程序大小无效"
    );
    // Stage on the same volume. Never extract settings, extensions or user data.
    let mut stage = tempfile::NamedTempFile::new_in(parent)?;
    let written = io::copy(&mut member.take(size + 1), stage.as_file_mut())?;
    ensure!(written == size, "便携包主程序不完整");
    stage.as_file().sync_all()?;
    let stage = stage.into_temp_path();
    let backup = exe.with_extension("exe.previous");
    fs::rename(exe, &backup).context("无法备份便携版，请检查目录写入权限")?;
    if let Err(e) = fs::rename(&stage, exe)
        .map_err(anyhow::Error::from)
        .and_then(|_| launch(exe))
    {
        fs::rename(&backup, exe)
            .with_context(|| format!("无法还原程序，原文件保留在 {}", backup.display()))?;
        return Err(e.context("便携版更新失败，已恢复原程序"));
    }
    Ok(())
}

/// Wait before taking the single-instance mutex so the new copy doesn't quit immediately.
pub fn wait_for_parent() -> Result<()> {
    use windows::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0},
        System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };
    let Some(pid) =
        std::env::args().find_map(|a| a.strip_prefix("--wait-update-parent=")?.parse::<u32>().ok())
    else {
        return Ok(());
    };
    // SAFETY: the process handle is used only for waiting and closed exactly once.
    unsafe {
        let handle = match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => h,
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let status = WaitForSingleObject(handle, 30000);
        CloseHandle(handle)?;
        ensure!(status == WAIT_OBJECT_0, "等待旧版 FlyClip 退出超时");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
