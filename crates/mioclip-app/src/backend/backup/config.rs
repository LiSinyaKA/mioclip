//! Local-only cloud sync configuration (`local/cloud_sync.json`).
//!
//! Stored under `local/` alongside `locals.json` and never written into
//! backup `.zip` archives so each device keeps its own cloud endpoint and
//! DPAPI-protected credentials.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::security::{protect_secret, unprotect_secret};
use crate::backend::{
    CloudSyncPublicConfig, S3PublicConfig, SaveCloudSyncInput, WebDavPublicConfig,
};

pub const CLOUD_SYNC_FILE: &str = "cloud_sync.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WebDavConfig {
    pub server_url: String,
    pub remote_dir: String,
    pub username: String,
    pub password: String,
    pub include_secrets: bool,
    pub last_synced_at_ms: u64,
    pub last_remote_bytes: Option<u64>,
}

impl Default for WebDavConfig {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            remote_dir: "/MioClip".into(),
            username: String::new(),
            password: String::new(),
            include_secrets: true,
            last_synced_at_ms: 0,
            last_remote_bytes: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub prefix: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub path_style: bool,
    pub include_secrets: bool,
    pub last_synced_at_ms: u64,
    pub last_remote_bytes: Option<u64>,
}

impl Default for S3Config {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            region: "auto".into(),
            bucket: String::new(),
            prefix: "mioclip".into(),
            access_key_id: String::new(),
            secret_access_key: String::new(),
            path_style: true,
            include_secrets: true,
            last_synced_at_ms: 0,
            last_remote_bytes: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CloudSyncConfig {
    pub active_provider: String,
    pub webdav: WebDavConfig,
    pub s3: S3Config,
}

impl Default for CloudSyncConfig {
    fn default() -> Self {
        Self {
            active_provider: "webdav".into(),
            webdav: WebDavConfig::default(),
            s3: S3Config::default(),
        }
    }
}

impl CloudSyncConfig {
    pub fn to_public(&self) -> CloudSyncPublicConfig {
        CloudSyncPublicConfig {
            active_provider: normalize_provider(&self.active_provider).to_owned(),
            webdav: WebDavPublicConfig {
                server_url: self.webdav.server_url.clone(),
                remote_dir: if self.webdav.remote_dir.trim().is_empty() {
                    "/MioClip".into()
                } else {
                    self.webdav.remote_dir.clone()
                },
                username: self.webdav.username.clone(),
                has_password: !self.webdav.password.is_empty(),
                include_secrets: self.webdav.include_secrets,
                last_synced_at_ms: self.webdav.last_synced_at_ms,
                last_remote_bytes: self.webdav.last_remote_bytes,
            },
            s3: S3PublicConfig {
                endpoint: self.s3.endpoint.clone(),
                region: if self.s3.region.trim().is_empty() {
                    "auto".into()
                } else {
                    self.s3.region.clone()
                },
                bucket: self.s3.bucket.clone(),
                prefix: self.s3.prefix.clone(),
                access_key_id: self.s3.access_key_id.clone(),
                has_secret_key: !self.s3.secret_access_key.is_empty(),
                path_style: self.s3.path_style,
                include_secrets: self.s3.include_secrets,
                last_synced_at_ms: self.s3.last_synced_at_ms,
                last_remote_bytes: self.s3.last_remote_bytes,
            },
        }
    }

    pub fn apply_input(&mut self, input: SaveCloudSyncInput) {
        self.active_provider = normalize_provider(&input.active_provider).to_owned();

        self.webdav.server_url = input.webdav_server_url.trim().to_owned();
        let wd_dir = input.webdav_remote_dir.trim();
        self.webdav.remote_dir = if wd_dir.is_empty() {
            "/MioClip".into()
        } else {
            wd_dir.to_owned()
        };
        self.webdav.username = input.webdav_username.trim().to_owned();
        if !input.webdav_password.is_empty() {
            self.webdav.password = protect_secret(&input.webdav_password);
        }
        self.webdav.include_secrets = input.webdav_include_secrets;

        self.s3.endpoint = input.s3_endpoint.trim().to_owned();
        let region = input.s3_region.trim();
        self.s3.region = if region.is_empty() {
            "auto".into()
        } else {
            region.to_owned()
        };
        self.s3.bucket = input.s3_bucket.trim().to_owned();
        self.s3.prefix = input.s3_prefix.trim().trim_matches('/').to_owned();
        self.s3.access_key_id = input.s3_access_key_id.trim().to_owned();
        if !input.s3_secret_access_key.is_empty() {
            self.s3.secret_access_key = protect_secret(&input.s3_secret_access_key);
        }
        self.s3.path_style = input.s3_path_style;
        self.s3.include_secrets = input.s3_include_secrets;
    }

    pub fn webdav_password_plain(&self) -> String {
        unprotect_secret(&self.webdav.password)
    }

    pub fn s3_secret_plain(&self) -> String {
        unprotect_secret(&self.s3.secret_access_key)
    }
}

pub fn normalize_provider(raw: &str) -> &'static str {
    if raw.trim().eq_ignore_ascii_case("s3") {
        "s3"
    } else {
        "webdav"
    }
}

pub fn config_path_in(dir: &Path) -> PathBuf {
    dir.join("local").join(CLOUD_SYNC_FILE)
}

pub fn load_from(dir: &Path) -> CloudSyncConfig {
    let path = config_path_in(dir);
    let Ok(raw) = fs::read_to_string(&path) else {
        return CloudSyncConfig::default();
    };
    serde_json::from_str::<CloudSyncConfig>(&raw).unwrap_or_default()
}

pub fn save_to(dir: &Path, cfg: &CloudSyncConfig) -> Result<(), String> {
    let path = config_path_in(dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建配置目录: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let text =
        serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化云同步配置失败: {e}"))?;
    fs::write(&tmp, text).map_err(|e| format!("写入云同步配置失败: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("保存云同步配置失败: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_preserves_existing_secret_when_input_blank() {
        let mut cfg = CloudSyncConfig::default();
        cfg.apply_input(SaveCloudSyncInput {
            active_provider: "s3".into(),
            webdav_server_url: "https://dav.example.com".into(),
            webdav_remote_dir: "".into(),
            webdav_username: "user".into(),
            webdav_password: "pw1".into(),
            webdav_include_secrets: true,
            s3_endpoint: "https://s3.example.com".into(),
            s3_region: "".into(),
            s3_bucket: "b".into(),
            s3_prefix: "/mioclip/".into(),
            s3_access_key_id: "ak".into(),
            s3_secret_access_key: "sk1".into(),
            s3_path_style: false,
            s3_include_secrets: false,
        });
        assert_eq!(cfg.webdav.remote_dir, "/MioClip");
        assert_eq!(cfg.s3.region, "auto");
        assert_eq!(cfg.s3.prefix, "mioclip");
        assert_eq!(cfg.webdav_password_plain(), "pw1");
        assert_eq!(cfg.s3_secret_plain(), "sk1");

        cfg.apply_input(SaveCloudSyncInput {
            active_provider: "webdav".into(),
            webdav_server_url: "https://dav.example.com".into(),
            webdav_remote_dir: "/Custom".into(),
            webdav_username: "user2".into(),
            webdav_password: "".into(),
            webdav_include_secrets: false,
            s3_endpoint: "https://s3.example.com".into(),
            s3_region: "us-east-1".into(),
            s3_bucket: "b".into(),
            s3_prefix: "mioclip".into(),
            s3_access_key_id: "ak".into(),
            s3_secret_access_key: "".into(),
            s3_path_style: true,
            s3_include_secrets: true,
        });
        assert_eq!(cfg.webdav.username, "user2");
        assert_eq!(cfg.webdav_password_plain(), "pw1");
        assert_eq!(cfg.s3_secret_plain(), "sk1");
        assert!(cfg.to_public().webdav.has_password);
        assert!(cfg.to_public().s3.has_secret_key);
    }
}
