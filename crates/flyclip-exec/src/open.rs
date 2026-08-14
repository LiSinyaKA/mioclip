//! Handing a URL or a path to the shell.

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

/// Ask the shell to open a target with whatever is registered for it.
///
/// `ShellExecuteW` covers http(s), custom schemes an app has registered
/// (`obsidian://`, `tot://` — a good share of the official corpus), `mailto:`,
/// and plain file paths, all through the same call.
pub fn url(target: &str) -> Result<(), crate::ExecError> {
    let verb = HSTRING::from("open");
    let target_w = HSTRING::from(target);

    // SAFETY: both strings outlive the call, and ShellExecuteW copies what it
    // needs. Passing no parent window is what a background tool should do.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };

    // The one Win32 call that reports success as a pointer-sized number above
    // 32. Below that it is an error code, and the same value would be a valid
    // instance handle from any other API — hence the odd-looking comparison.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(crate::ExecError::OpenFailed(target.to_string()))
    }
}
