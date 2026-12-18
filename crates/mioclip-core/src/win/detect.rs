//! Environment-variable path expansion and Windows application installation detection.

use std::path::Path;

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{PCWSTR, PWSTR};

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            // SAFETY: handle opened successfully via RegOpenKeyExW.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn lookup_env(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name)
        && !v.is_empty()
    {
        return Some(v);
    }
    std::env::vars()
        .find(|(k, v)| k.eq_ignore_ascii_case(name) && !v.is_empty())
        .map(|(_, v)| v)
}

/// Expands `%VAR%` placeholders using process environment variables (case-insensitive on Windows).
pub fn expand_env_vars(template: &str) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let var_name = &after[..end];
            if !var_name.is_empty()
                && !var_name.contains(['\\', '/', ' '])
                && let Some(val) = lookup_env(var_name)
            {
                out.push_str(&val);
                rest = &after[end + 1..];
                continue;
            }
            out.push('%');
            rest = after;
        } else {
            out.push('%');
            rest = after;
            break;
        }
    }
    out.push_str(rest);
    out
}

fn existing_file(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return None;
    }
    Path::new(trimmed).is_file().then(|| trimmed.to_string())
}

fn clean_display_icon(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if let Some(quoted) = s.strip_prefix('"')
        && let Some(end) = quoted.find('"')
    {
        s = &quoted[..end];
    } else if let Some((path_part, idx_part)) = s.rsplit_once(',')
        && idx_part
            .trim()
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-')
    {
        s = path_part.trim();
    }
    if !s.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    existing_file(s)
}

fn open_reg_key(root: HKEY, subkey: &str) -> Option<RegKey> {
    let wide = to_wide(subkey);
    let mut handle = HKEY::default();
    let status =
        unsafe { RegOpenKeyExW(root, PCWSTR(wide.as_ptr()), Some(0), KEY_READ, &mut handle) };
    (status.0 == 0).then_some(RegKey(handle))
}

fn query_reg_string(key: &RegKey, value_name: Option<&str>) -> Option<String> {
    let wide_name = value_name.map(to_wide);
    let name_ptr = wide_name
        .as_ref()
        .map_or_else(PCWSTR::null, |v| PCWSTR(v.as_ptr()));
    let mut ty = REG_VALUE_TYPE::default();
    let mut byte_len: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name_ptr,
            None,
            Some(&mut ty),
            None,
            Some(&mut byte_len),
        )
    };
    if status.0 != 0 || byte_len == 0 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
        return None;
    }
    let word_len = (byte_len as usize).div_ceil(2);
    let mut buf = vec![0u16; word_len];
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name_ptr,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr().cast()),
            Some(&mut byte_len),
        )
    };
    if status.0 != 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let raw = String::from_utf16_lossy(&buf[..len]);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(if ty == REG_EXPAND_SZ {
        expand_env_vars(trimmed)
    } else {
        trimmed.to_string()
    })
}

fn detect_via_app_paths(executable: &str) -> Option<String> {
    let subkey = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{executable}");
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Some(key) = open_reg_key(root, &subkey)
            && let Some(val) = query_reg_string(&key, None)
            && let Some(path) = existing_file(&val)
        {
            return Some(path);
        }
    }
    None
}

fn matches_app_name(text: &str, patterns_lower: &[String]) -> bool {
    let lower = text.to_ascii_lowercase();
    patterns_lower.iter().any(|p| lower.contains(p))
}

fn detect_via_uninstall(app_names: &[String], executable: Option<&str>) -> Option<String> {
    let patterns_lower: Vec<String> = app_names
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if patterns_lower.is_empty() {
        return None;
    }

    let roots = [
        (
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ];

    for (root, base_path) in roots {
        let Some(base_key) = open_reg_key(root, base_path) else {
            continue;
        };
        let mut idx: u32 = 0;
        let mut name_buf = [0u16; 260];
        loop {
            let mut name_len = name_buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    base_key.0,
                    idx,
                    Some(PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status.0 != 0 {
                break;
            }
            idx += 1;

            let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let Some(sub_key) = open_reg_key(base_key.0, &sub_name) else {
                continue;
            };
            let display_name = query_reg_string(&sub_key, Some("DisplayName")).unwrap_or_default();
            if !matches_app_name(&display_name, &patterns_lower)
                && !matches_app_name(&sub_name, &patterns_lower)
            {
                continue;
            }

            if let Some(exe) = executable
                && let Some(loc) = query_reg_string(&sub_key, Some("InstallLocation"))
            {
                let candidate = Path::new(loc.trim().trim_matches('"')).join(exe);
                if candidate.is_file() {
                    return Some(candidate.to_string_lossy().into_owned());
                }
            }
            if let Some(icon) = query_reg_string(&sub_key, Some("DisplayIcon"))
                && let Some(path) = clean_display_icon(&icon)
            {
                return Some(path);
            }
        }
    }
    None
}

/// Detects an installed executable declaratively via environment variables,
/// Windows Registry (`App Paths` / `Uninstall`), and `%ENV%`-expanded candidate paths.
pub fn detect_installed_executable(
    env_vars: &[String],
    app_names: &[String],
    executable: Option<&str>,
    candidates: &[String],
) -> Option<String> {
    for var in env_vars {
        if let Some(val) = lookup_env(var) {
            let expanded = expand_env_vars(&val);
            if let Some(path) = existing_file(&expanded) {
                return Some(path);
            }
        }
    }

    if let Some(exe) = executable.filter(|s| !s.trim().is_empty())
        && let Some(path) = detect_via_app_paths(exe.trim())
    {
        return Some(path);
    }

    if let Some(path) = detect_via_uninstall(app_names, executable.filter(|s| !s.trim().is_empty()))
    {
        return Some(path);
    }

    for candidate in candidates {
        let expanded = expand_env_vars(candidate);
        if let Some(path) = existing_file(&expanded) {
            return Some(path);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_known_env_vars_and_keeps_unknown_placeholders() {
        let var_name = format!("MIOCLIP_DETECT_TEST_{}", std::process::id());
        // SAFETY: unique process-scoped test env var name.
        unsafe { std::env::set_var(&var_name, r"C:\Tools\Demo") };
        let input = format!("%{var_name}%\\App.exe;%UNKNOWN_MIOCLIP_VAR%\\Keep");
        let lower_input = format!("%{}%\\App.exe", var_name.to_ascii_lowercase());
        assert_eq!(
            expand_env_vars(&input),
            r"C:\Tools\Demo\App.exe;%UNKNOWN_MIOCLIP_VAR%\Keep"
        );
        assert_eq!(expand_env_vars(&lower_input), r"C:\Tools\Demo\App.exe");
        unsafe { std::env::remove_var(&var_name) };
    }

    #[test]
    fn detects_executable_from_env_or_candidate_paths() {
        let dir = std::env::temp_dir().join(format!("mioclip_detect_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let exe = dir.join("SampleApp.exe");
        std::fs::write(&exe, b"stub").unwrap();
        let exe_str = exe.to_string_lossy().into_owned();

        let found_candidate = detect_installed_executable(
            &["MIOCLIP_NONEXISTENT_ENV".into()],
            &[],
            None,
            &[r"C:\nonexistent\missing.exe".into(), exe_str.clone()],
        );
        assert_eq!(found_candidate.as_deref(), Some(exe_str.as_str()));

        let var_name = format!("MIOCLIP_EXE_TEST_{}", std::process::id());
        unsafe { std::env::set_var(&var_name, &exe_str) };
        let found_env =
            detect_installed_executable(std::slice::from_ref(&var_name), &[], None, &[]);
        assert_eq!(found_env.as_deref(), Some(exe_str.as_str()));
        unsafe { std::env::remove_var(&var_name) };

        let _ = std::fs::remove_dir_all(&dir);
    }
}
