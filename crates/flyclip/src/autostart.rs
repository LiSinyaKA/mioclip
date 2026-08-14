//! Start with Windows.
//!
//! The `Run` key under `HKEY_CURRENT_USER`, not a scheduled task and not the
//! Startup folder. Per-user so it needs no elevation, and visible in Task
//! Manager's Startup tab where a user who wants it gone will look first.

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR, w};

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE_NAME: PCWSTR = w!("flyclip");

/// Holds a registry key open for as long as it lives.
struct Key(HKEY);

impl Key {
    fn open(access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<Self> {
        let mut key = HKEY::default();
        // SAFETY: writes one HKEY out; the constant path is a valid PCWSTR.
        let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, access, &mut key) };
        status.is_ok().then_some(Self(key))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful RegOpenKeyExW.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Whether flyclip is registered to start with Windows.
pub fn is_enabled() -> bool {
    let Some(key) = Key::open(KEY_READ) else {
        return false;
    };
    // SAFETY: querying for existence only — no output buffer, so nothing to
    // size or read back.
    let status = unsafe { RegQueryValueExW(key.0, VALUE_NAME, None, None, None, None) };
    status != ERROR_FILE_NOT_FOUND
}

/// Register or unregister. Errors are reported, never fatal: failing to set an
/// autostart entry is not a reason to refuse to run.
pub fn set(enabled: bool) -> anyhow::Result<()> {
    let Some(key) = Key::open(KEY_READ | KEY_WRITE) else {
        anyhow::bail!("could not open the Run key for writing");
    };

    if !enabled {
        // SAFETY: valid key handle and value name.
        let status = unsafe { RegDeleteValueW(key.0, VALUE_NAME) };
        if status.is_err() && status != ERROR_FILE_NOT_FOUND {
            anyhow::bail!("could not remove the autostart entry: {status:?}");
        }
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    // Quoted: the path routinely contains spaces, and an unquoted `Run` value
    // with spaces is the classic unquoted-service-path hijack.
    let command = HSTRING::from(format!("\"{}\"", exe.display()));

    // The trailing NUL is part of the stored data for REG_SZ; a value without
    // it reads back with junk appended in some tools.
    let bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(
            command.as_ptr() as *const u8,
            (command.len() + 1) * size_of::<u16>(),
        )
    };

    // SAFETY: `bytes` borrows `command`, which outlives the call.
    let status = unsafe { RegSetValueExW(key.0, VALUE_NAME, None, REG_SZ, Some(bytes)) };
    if status.is_err() {
        anyhow::bail!("could not write the autostart entry: {status:?}");
    }
    Ok(())
}
