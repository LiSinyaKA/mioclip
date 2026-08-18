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

    let desc = HSTRING::from("URL:FlyClip Protocol");
    let desc_bytes: &[u8] =
        unsafe { std::slice::from_raw_parts(desc.as_ptr() as *const u8, (desc.len() + 1) * 2) };
    let _ = unsafe { RegSetValueExW(root_key.0, PCWSTR::null(), None, REG_SZ, Some(desc_bytes)) };

    let url_protocol = HSTRING::from("");
    let url_protocol_bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(
            url_protocol.as_ptr() as *const u8,
            (url_protocol.len() + 1) * 2,
        )
    };
    let _ = unsafe {
        RegSetValueExW(
            root_key.0,
            w!("URL Protocol"),
            None,
            REG_SZ,
            Some(url_protocol_bytes),
        )
    };

    // 2. Command key: HKCU\Software\Classes\flyclip\shell\open\command
    let Some(cmd_key) = Key::create(COMMAND_KEY) else {
        anyhow::bail!("could not create command registry key for flyclip protocol");
    };

    let cmd_str = HSTRING::from(format!("\"{exe_path}\" \"%1\""));
    let cmd_bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(cmd_str.as_ptr() as *const u8, (cmd_str.len() + 1) * 2)
    };
    let _ = unsafe { RegSetValueExW(cmd_key.0, PCWSTR::null(), None, REG_SZ, Some(cmd_bytes)) };

    tracing::info!("flyclip:// URL Scheme registered in Windows registry");
    Ok(())
}

/// An incoming extension installation request from a `flyclip://install-extension` URL.
#[derive(Clone, Debug)]
pub struct InstallRequest {
    pub name: String,
    pub id: Option<String>,
    pub url: Option<String>,
    pub data: Option<String>,
}

/// Handles incoming `flyclip://` protocol URLs (e.g. `flyclip://install-extension?...`).
pub fn handle_url(raw_url: &str) {
    let trimmed = raw_url.trim().trim_matches('"');
    tracing::info!("received flyclip:// protocol invocation: {trimmed}");

    if !trimmed.starts_with("flyclip://") {
        return;
    }

    let url_body = &trimmed["flyclip://".len()..];
    let (action, query) = match url_body.split_once('?') {
        Some((a, q)) => (a.trim_matches('/'), q),
        None => (url_body.trim_matches('/'), ""),
    };

    if action == "install-extension" || action == "install" {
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
