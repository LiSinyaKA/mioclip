//! In-app update checker and installer launcher.
//!
//! Queries the GitHub Releases API for the latest release, compares semantic
//! versions, and extracts download URLs for portable zip and installer packages.

use anyhow::{Context, Result};
use semver::Version;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const GITHUB_RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/flyclip-app/flyclip/releases/latest";
pub const GITHUB_RELEASES_FALLBACK_API: &str =
    "https://api.github.com/repos/flyclip/flyclip/releases/latest";
pub const GITHUB_RELEASES_WEB_URL: &str = "https://github.com/flyclip-app/flyclip/releases/latest";

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub html_url: String,
    pub installer_url: Option<String>,
    pub installer_name: Option<String>,
    pub portable_url: Option<String>,
    pub portable_name: Option<String>,
}

/// Cleans up any stale `.part` or installer binaries in the Temp `flyclip-update` directory.
pub fn cleanup_stale_updates() {
    let update_dir = std::env::temp_dir().join("flyclip-update");
    if update_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&update_dir);
    }
}

/// Parses a version string into a `semver::Version`, stripping any leading 'v'.
fn parse_version(s: &str) -> Option<Version> {
    let clean = s.trim().trim_start_matches('v');
    Version::parse(clean).ok()
}

/// Compares two semver strings (with or without 'v' prefix) and returns true if `remote` is strictly newer than `current`.
pub fn is_newer_version(current: &str, remote: &str) -> bool {
    if let (Some(c_ver), Some(r_ver)) = (parse_version(current), parse_version(remote)) {
        return r_ver > c_ver;
    }

    let current_clean = current.trim().trim_start_matches('v');
    let remote_clean = remote.trim().trim_start_matches('v');

    let parse_parts = |s: &str| -> Vec<u32> {
        s.split(['.', '-', '+'])
            .filter_map(|p| p.parse::<u32>().ok())
            .collect()
    };

    let c_parts = parse_parts(current_clean);
    let r_parts = parse_parts(remote_clean);

    let max_len = c_parts.len().max(r_parts.len());
    for i in 0..max_len {
        let c = c_parts.get(i).copied().unwrap_or(0);
        let r = r_parts.get(i).copied().unwrap_or(0);
        if r > c {
            return true;
        } else if r < c {
            return false;
        }
    }

    // When numeric components are equal, a release without prerelease suffix is newer than a prerelease version.
    let c_has_prerelease = current_clean.contains('-');
    let r_has_prerelease = remote_clean.contains('-');
    if c_has_prerelease && !r_has_prerelease {
        return true;
    }

    false
}

/// Fetch latest release metadata from GitHub API with 30s timeout and automatic fallback.
pub fn fetch_latest_release() -> Result<ReleaseInfo> {
    let agent = format!("FlyClip-Updater/{}", env!("CARGO_PKG_VERSION"));

    let client = flyclip_exec::http::agent(std::time::Duration::from_secs(30), true);
    let resp = match client
        .get(GITHUB_RELEASES_LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", &agent)
        .call()
    {
        Ok(r) => r,
        Err(_) => client
            .get(GITHUB_RELEASES_FALLBACK_API)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", &agent)
            .call()
            .map_err(|e| anyhow::anyhow!("检查更新网络请求失败: {e}"))?,
    };

    let release: ReleaseInfo = serde_json::from_reader(resp.into_body().into_reader())
        .context("解析 GitHub Release 响应数据失败")?;
    Ok(release)
}

/// Inspects release metadata and builds `UpdateInfo` if an update is available.
pub fn check_update(current_version: &str) -> Result<Option<UpdateInfo>> {
    let release = fetch_latest_release()?;

    if !is_newer_version(current_version, &release.tag_name) {
        return Ok(None);
    }

    let mut installer_url = None;
    let mut installer_name = None;
    let mut portable_url = None;
    let mut portable_name = None;

    for asset in &release.assets {
        let name_lower = asset.name.to_ascii_lowercase();
        if name_lower.ends_with(".exe")
            && (name_lower.contains("setup") || name_lower.contains("installer"))
        {
            installer_url = Some(asset.browser_download_url.clone());
            installer_name = Some(asset.name.clone());
        } else if name_lower.ends_with(".zip") && name_lower.contains("portable") {
            portable_url = Some(asset.browser_download_url.clone());
            portable_name = Some(asset.name.clone());
        }
    }

    // Fallback: any .exe or .zip asset if specific setup/portable names not matched
    if installer_url.is_none() {
        for asset in &release.assets {
            let name_lower = asset.name.to_ascii_lowercase();
            if name_lower.ends_with(".exe") {
                installer_url = Some(asset.browser_download_url.clone());
                installer_name = Some(asset.name.clone());
                break;
            }
        }
    }

    let html_url = if release.html_url.is_empty() {
        GITHUB_RELEASES_WEB_URL.to_string()
    } else {
        release.html_url
    };

    Ok(Some(UpdateInfo {
        current_version: current_version.to_string(),
        latest_version: release.tag_name,
        release_notes: release.body.unwrap_or_default(),
        html_url,
        installer_url,
        installer_name,
        portable_url,
        portable_name,
    }))
}

/// Returns the destination file path for downloading an update installer in system Temp directory.
pub fn update_download_dest(filename: &str) -> PathBuf {
    std::env::temp_dir().join("flyclip-update").join(filename)
}

/// Launches the downloaded installer executable in a separate process.
pub fn launch_installer(installer_path: &Path) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x00000008;

        std::process::Command::new(installer_path)
            .creation_flags(DETACHED_PROCESS)
            .spawn()
            .with_context(|| format!("启动安装程序失败: {}", installer_path.display()))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new(installer_path)
            .spawn()
            .with_context(|| format!("启动安装程序失败: {}", installer_path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison() {
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("v0.1.0", "v0.2.0"));
        assert!(is_newer_version("v0.1.0", "v1.0.0"));
        assert!(is_newer_version("0.1.0-alpha", "0.1.0"));
        assert!(is_newer_version("0.1.0-beta.1", "0.1.0-beta.2"));
        assert!(is_newer_version("0.1.0-beta.2", "0.1.0"));

        assert!(!is_newer_version("0.1.1", "0.1.0"));
        assert!(!is_newer_version("v0.1.0", "v0.1.0"));
        assert!(!is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v1.2.3", "1.2.3"));
        assert!(!is_newer_version("0.1.0-beta.2", "0.1.0-beta.1"));
    }

    #[test]
    fn test_asset_matching() {
        let release = ReleaseInfo {
            tag_name: "v0.2.0".to_string(),
            html_url: "https://github.com/flyclip-app/flyclip/releases/tag/v0.2.0".to_string(),
            body: Some("## New Features\n- In-app updates".to_string()),
            assets: vec![
                ReleaseAsset {
                    name: "flyclip-v0.2.0-windows-x86_64-setup.exe".to_string(),
                    browser_download_url: "https://example.com/setup.exe".to_string(),
                    size: 1024000,
                },
                ReleaseAsset {
                    name: "flyclip-v0.2.0-windows-x86_64-portable.zip".to_string(),
                    browser_download_url: "https://example.com/portable.zip".to_string(),
                    size: 819200,
                },
                ReleaseAsset {
                    name: "SHA256SUMS.txt".to_string(),
                    browser_download_url: "https://example.com/sha256.txt".to_string(),
                    size: 128,
                },
            ],
        };

        assert!(is_newer_version("0.1.0", &release.tag_name));
    }
}
