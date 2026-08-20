//! Windows URL Scheme protocol registration and handling (flyclip://).
//!
//! Registers the `flyclip://` protocol in the Windows registry under
//! `HKEY_CURRENT_USER\Software\Classes\flyclip`. When a user clicks a
//! `flyclip://install-extension` link in a browser, Windows executes or
//! notifies FlyClip to download/install the extension.

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR, w};

const PROTOCOL_ROOT: PCWSTR = w!(r"Software\Classes\flyclip");
const COMMAND_KEY: PCWSTR = w!(r"Software\Classes\flyclip\shell\open\command");

struct Key(HKEY);

impl Key {
    fn create(path: PCWSTR) -> Option<Self> {
        let mut key = HKEY::default();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path,
                Some(0),
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                None,
                &mut key,
                None,
            )
        };
        status.is_ok().then_some(Self(key))
    }
}

impl Key {
    fn set_str(&self, name: PCWSTR, val: &str) {
        let hstr = HSTRING::from(val);
        let bytes: &[u8] =
            unsafe { std::slice::from_raw_parts(hstr.as_ptr() as *const u8, (hstr.len() + 1) * 2) };
        let _ = unsafe { RegSetValueExW(self.0, name, None, REG_SZ, Some(bytes)) };
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Automatically registers the `flyclip://` URL scheme in the Windows registry.
pub fn register() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let exe_path = exe.display().to_string();

    // 1. Root protocol key: HKCU\Software\Classes\flyclip
    let Some(root_key) = Key::create(PROTOCOL_ROOT) else {
        anyhow::bail!("could not create registry key for flyclip protocol");
    };
    root_key.set_str(PCWSTR::null(), "URL:FlyClip Protocol");
    root_key.set_str(w!("URL Protocol"), "");

    // 2. Command key: HKCU\Software\Classes\flyclip\shell\open\command
    let Some(cmd_key) = Key::create(COMMAND_KEY) else {
        anyhow::bail!("could not create command registry key for flyclip protocol");
    };
    let open_cmd = format!("\"{exe_path}\" \"%1\"");
    cmd_key.set_str(PCWSTR::null(), &open_cmd);

    // 3. File association: HKCU\Software\Classes\.flyclipextz -> FlyClip.ExtensionPackage
    if let Some(ext_key) = Key::create(w!(r"Software\Classes\.flyclipextz")) {
        ext_key.set_str(PCWSTR::null(), "FlyClip.ExtensionPackage");
    }

    if let Some(prog_key) = Key::create(w!(r"Software\Classes\FlyClip.ExtensionPackage")) {
        prog_key.set_str(PCWSTR::null(), "FlyClip Extension Package");
    }

    if let Some(icon_key) =
        Key::create(w!(r"Software\Classes\FlyClip.ExtensionPackage\DefaultIcon"))
    {
        let icon_str = format!("\"{exe_path}\",0");
        icon_key.set_str(PCWSTR::null(), &icon_str);
    }

    if let Some(file_cmd_key) = Key::create(w!(
        r"Software\Classes\FlyClip.ExtensionPackage\shell\open\command"
    )) {
        file_cmd_key.set_str(PCWSTR::null(), &open_cmd);
    }

    tracing::info!(
        "flyclip:// protocol and .flyclipextz file association registered in Windows registry"
    );
    Ok(())
}

/// An incoming extension installation request from a `flyclip://install-extension` URL, snippet, or local package.
#[derive(Clone, Debug)]
pub struct InstallRequest {
    pub name: String,
    pub id: Option<String>,
    pub url: Option<String>,
    pub data: Option<String>,
    pub file_path: Option<std::path::PathBuf>,
}

/// Handles an incoming argument string (URL scheme or file path).
pub fn handle_arg(raw: &str) {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.starts_with("flyclip://") {
        handle_url(trimmed);
    } else {
        let path = std::path::Path::new(trimmed);
        let lower = trimmed.to_lowercase();
        let is_ext_suffix = lower
            .rsplit_once('.')
            .map(|(_, ext)| {
                matches!(
                    ext,
                    "flyclipextz" | "flyclipext" | "popclipextz" | "popclipext"
                )
            })
            .unwrap_or(false);
        if path.exists() || is_ext_suffix {
            handle_path(path);
        } else {
            crate::app::post(crate::app::Event::Raise);
        }
    }
}

/// Handles incoming local `.flyclipextz` package files or `.flyclipext` folders in a background thread.
pub fn handle_path(path: &std::path::Path) {
    handle_paths(vec![path.to_path_buf()]);
}

/// Handles incoming local `.flyclipextz` package files or `.flyclipext` folders in a background thread.
///
/// If multiple paths are passed, FlyClip processes and opens an installation confirmation
/// for the first valid extension package to avoid concurrent modal dialog collisions.
pub fn handle_paths(paths: Vec<std::path::PathBuf>) {
    std::thread::spawn(move || {
        let valid_exts: Vec<_> = paths
            .into_iter()
            .filter(|path| {
                path.file_name()
                    .and_then(|f| f.to_str())
                    .is_some_and(|name| {
                        let has_ext_suffix = name
                            .to_lowercase()
                            .rsplit_once('.')
                            .map(|(_, ext)| {
                                matches!(
                                    ext,
                                    "flyclipextz" | "flyclipext" | "popclipextz" | "popclipext"
                                )
                            })
                            .unwrap_or(false);
                        let has_config = path.is_dir()
                            && (path.join("Config.yaml").exists()
                                || path.join("Config.json").exists()
                                || path.join("Config.plist").exists());
                        has_ext_suffix || has_config
                    })
            })
            .collect();

        if valid_exts.len() > 1 {
            tracing::info!(
                "multiple extension packages dropped ({}); opening confirmation for the first package: {}",
                valid_exts.len(),
                valid_exts[0].display()
            );
        }

        if let Some(path) = valid_exts.into_iter().next() {
            tracing::info!(
                "inspecting extension package in background: {}",
                path.display()
            );
            let (name, id) = match flyclip_ext::registry::inspect_package(&path) {
                Ok(meta) => meta,
                Err(e) => {
                    tracing::warn!(
                        "could not inspect extension package {}: {e}",
                        path.display()
                    );
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Extension")
                        .to_string();
                    (stem, None)
                }
            };

            let req = InstallRequest {
                name,
                id,
                url: None,
                data: None,
                file_path: Some(path),
            };
            crate::app::post(crate::app::Event::RequestInstall(req));
        }
    });
}

/// Handles incoming `flyclip://` protocol URLs (e.g. `flyclip://install-extension?...`).
pub fn handle_url(raw_url: &str) {
    let trimmed = raw_url.trim().trim_matches('"');
    tracing::info!("received flyclip:// protocol invocation: {trimmed}");

    let Some(url_body) = trimmed.strip_prefix("flyclip://") else {
        return;
    };

    let (action, query) = match url_body.split_once('?') {
        Some((a, q)) => (a.trim_matches('/'), q),
        None => (url_body.trim_matches('/'), ""),
    };

    if matches!(action, "install-extension" | "install") {
        let req = parse_install_query(query);
        crate::app::post(crate::app::Event::RequestInstall(req));
    } else {
        crate::app::post(crate::app::Event::Raise);
    }
}

fn parse_install_query(query: &str) -> InstallRequest {
    let mut target_url: Option<String> = None;
    let mut raw_data: Option<String> = None;
    let mut ext_name: Option<String> = None;
    let mut ext_id: Option<String> = None;

    for pair in query.split('&') {
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, urlencoding_decode(v)),
            None => continue,
        };

        match k {
            "url" => target_url = Some(v),
            "data" => raw_data = Some(v),
            "name" => ext_name = Some(v),
            "id" => ext_id = Some(v),
            _ => {}
        }
    }

    InstallRequest {
        name: ext_name.unwrap_or_else(|| "Extension".into()),
        id: ext_id,
        url: target_url,
        data: raw_data,
        file_path: None,
    }
}

fn urlencoding_decode(s: &str) -> String {
    let mut bytes = Vec::new();
    let mut chars = s.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let h1 = chars.next();
            let h2 = chars.next();
            if let (Some(c1), Some(c2)) = (h1, h2) {
                if let Ok(num) = u8::from_str_radix(&format!("{}{}", c1 as char, c2 as char), 16) {
                    bytes.push(num);
                    continue;
                }
            }
        } else if b == b'+' {
            bytes.push(b' ');
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8_lossy(&bytes).to_string()
}
