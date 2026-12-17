//! Handing a URL or a path to the shell.

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

/// Ask the shell to open a target with whatever is registered for it.
///
/// `ShellExecuteW` covers http(s), custom schemes an app has registered
/// (`obsidian://`, `tot://` — a good share of the official corpus), `mailto:`,
/// and plain file paths. Bare domain URLs (e.g. `github.com`) are automatically
/// normalized with an `https://` scheme before launching.
pub fn url(target: &str) -> Result<(), crate::ExecError> {
    let target = target.trim();
    if target.is_empty() {
        return Err(crate::ExecError::OpenFailed(String::new()));
    }

    let normalized = mioclip_ext::detect::normalize_url(target);

    let verb = HSTRING::from("open");
    let target_w = HSTRING::from(&normalized);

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
        Err(crate::ExecError::OpenFailed(normalized))
    }
}

fn normalize_path_for_shell(path: &std::path::Path) -> std::path::PathBuf {
    let raw = path.to_string_lossy();
    let trimmed = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.into_owned()
    };
    std::path::PathBuf::from(trimmed.replace('/', r"\"))
}

struct ComStaGuard {
    initialized: bool,
}

impl ComStaGuard {
    fn enter() -> Self {
        // ShellExecuteExW invokes COM shell extensions (e.g. third-party file managers);
        // STA + OLE1DDE disabled prevents deadlocks/reentrancy on background threads.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self {
            initialized: hr.is_ok(),
        }
    }
}

impl Drop for ComStaGuard {
    fn drop(&mut self) {
        if self.initialized {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn open_dir_blocking(path: &std::path::Path) {
    if let Err(err) = std::fs::create_dir_all(path) {
        tracing::warn!("创建目录失败: path={} err={err}", path.display());
    }
    let normalized = normalize_path_for_shell(path);
    if !normalized.exists() {
        tracing::warn!("无法打开不存在的目录: {}", normalized.display());
        return;
    }

    let _com = ComStaGuard::enter();
    let path_w = HSTRING::from(normalized.as_os_str());
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: PCWSTR::null(),
        lpFile: PCWSTR(path_w.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    // SAFETY: `sei` fields point to `path_w` which stays alive across this synchronous call.
    let shell_ok = unsafe { ShellExecuteExW(&mut sei) }.is_ok() && sei.hInstApp.0 as isize > 32;
    if !shell_ok {
        tracing::warn!(
            "默认文件管理器打开目录失败，回退至 explorer.exe: path={} code={}",
            normalized.display(),
            sei.hInstApp.0 as isize
        );
        if let Err(err) = std::process::Command::new("explorer.exe")
            .arg(&normalized)
            .spawn()
        {
            tracing::warn!(
                "explorer.exe 打开目录失败: path={} err={err}",
                normalized.display()
            );
        }
    }
}

/// Open a directory using Windows' default file manager (respecting third-party managers
/// like Directory Opus, Total Commander, Files, etc.) on an isolated background thread
/// so slow or hung shell extensions never freeze the UI thread.
pub fn dir_in_default_manager(path: std::path::PathBuf) -> bool {
    std::thread::Builder::new()
        .name("open-file-manager".to_string())
        .spawn(move || {
            if let Err(err) =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| open_dir_blocking(&path)))
            {
                tracing::error!("打开文件管理器后台线程异常: {:?}", err);
            }
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::normalize_path_for_shell;
    use std::path::{Path, PathBuf};

    #[test]
    fn test_normalize_path_for_shell() {
        assert_eq!(
            normalize_path_for_shell(Path::new(r"\\?\C:\Users\demo/.agents\skills")),
            PathBuf::from(r"C:\Users\demo\.agents\skills")
        );
        assert_eq!(
            normalize_path_for_shell(Path::new(r"\\?\UNC\server\share\ext")),
            PathBuf::from(r"\\server\share\ext")
        );
        assert_eq!(
            normalize_path_for_shell(Path::new("D:/foo/bar")),
            PathBuf::from(r"D:\foo\bar")
        );
    }
}
