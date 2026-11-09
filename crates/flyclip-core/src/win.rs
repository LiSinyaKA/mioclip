//! Thin Win32 helpers shared across capture paths.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use windows::Win32::Foundation::{CloseHandle, HWND, MAX_PATH};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::{
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId,
};

use crate::types::Point;

/// How long a notification-state answer is reused.
///
/// The query is not free and the states it detects (a game going full-screen,
/// a presentation starting) change on human timescales, so the original caches
/// for ten seconds and so do we.
const NOTIFICATION_STATE_CACHE_MS: u64 = 10_000;

pub fn foreground_window() -> Option<HWND> {
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_invalid()).then_some(hwnd)
}

pub fn double_click_time_ms() -> u32 {
    unsafe { GetDoubleClickTime() }
}

/// Whether now is a reasonable moment to pop a bar at the user.
///
/// Suppressed while a full-screen D3D app or a presentation is running: in both
/// cases a floating window is at best unwanted and at worst disruptive.
/// Deliberately does *not* suppress on `QUNS_BUSY`, matching the original —
/// that state is common enough that honouring it would make the feature feel
/// broken.
pub fn selection_allowed() -> bool {
    static LAST_CHECK_MS: AtomicU64 = AtomicU64::new(0);
    static LAST_RESULT: AtomicBool = AtomicBool::new(true);

    let now = unsafe { GetTickCount64() };
    let last = LAST_CHECK_MS.load(Ordering::Relaxed);

    // `now < last` can only mean another thread just refreshed; either way the
    // cached answer is current enough.
    if last != 0 && now.saturating_sub(last) < NOTIFICATION_STATE_CACHE_MS {
        return LAST_RESULT.load(Ordering::Relaxed);
    }

    let allowed = match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => state != QUNS_RUNNING_D3D_FULL_SCREEN && state != QUNS_PRESENTATION_MODE,
        // If the state cannot be determined, allow — failing closed here would
        // silently disable the whole feature.
        Err(_) => true,
    };

    LAST_RESULT.store(allowed, Ordering::Relaxed);
    LAST_CHECK_MS.store(now, Ordering::Relaxed);
    allowed
}

/// Milliseconds since boot, on the same clock `MSLLHOOKSTRUCT.time` uses.
///
/// Truncated to `u32` deliberately: it has to be directly comparable with
/// [`RawMouseEvent::time_ms`](crate::RawMouseEvent), which wraps every ~49.7
/// days. Comparisons must be wrapping.
pub fn tick_count() -> u32 {
    (unsafe { GetTickCount64() }) as u32
}

pub fn cursor_pos() -> Point {
    let mut p = windows::Win32::Foundation::POINT::default();
    // A failure here means no desktop input state to read; origin is as good a
    // fallback as any and callers treat it as a hint, not a guarantee.
    let _ = unsafe { GetCursorPos(&mut p) };
    Point::new(p.x, p.y)
}

/// Executable basename of the window's owning process, lowercased.
///
/// Used for the per-app allow/block lists, so it deliberately normalises case:
/// the same binary shows up as both `Chrome.exe` and `chrome.exe` in practice.
pub fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }

    // LIMITED_INFORMATION is the weakest right that still allows the query, so
    // this keeps working against processes we can't otherwise touch.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;

    let mut buf = [0u16; MAX_PATH as usize];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    let _ = unsafe { CloseHandle(handle) };
    ok.ok()?;

    let full = String::from_utf16_lossy(&buf[..len as usize]);
    let base = full.rsplit(['\\', '/']).next()?;
    (!base.is_empty()).then(|| base.to_ascii_lowercase())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningApp {
    pub process_name: String,
    pub window_title: String,
}

/// Returns the window text/title of a window, falling back to its root ancestor if the child window has no title.
pub fn window_title(hwnd: HWND) -> String {
    let mut title_buf = [0u16; 512];
    let mut len =
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut title_buf) };
    if len == 0 {
        let root_hwnd = unsafe {
            let ancestor = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
            );
            if ancestor.0.is_null() { hwnd } else { ancestor }
        };
        if root_hwnd != hwnd {
            len = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(root_hwnd, &mut title_buf)
            };
        }
    }
    if len > 0 {
        String::from_utf16_lossy(&title_buf[..len as usize])
            .trim()
            .to_string()
    } else {
        String::new()
    }
}

/// Checks if a window or control is likely editable (supports Paste / Cut).
pub fn is_window_editable(hwnd: HWND, process: &str) -> bool {
    let proc_lower = process.to_ascii_lowercase();
    let stem = proc_lower.strip_suffix(".exe").unwrap_or(&proc_lower);

    // 1. Pure text editors, IDEs and programmer tools where the entire client area is an editable document
    let is_editor = matches!(
        stem,
        // Windows & Classic / Lightweight Text Editors
        "notepad"
            | "notepad++"
            | "notepad--"
            | "notepad2"
            | "notepad3"
            | "notepad4"
            | "notepadnext"
            | "emeditor"
            | "emed64"
            | "emed32"
            | "editplus"
            | "ultraedit"
            | "uex"
            | "uex64"
            | "sublime_text"
            | "textpad"
            | "geany"
            | "kate"
            | "scite"
            | "cudatext"
            | "bowpad"
            | "hbuilderx"
            | "hx"
            // Modern Code Editors & Terminals
            | "code"
            | "vscodium"
            | "cursor"
            | "windsurf"
            | "zed"
            | "neovide"
            | "gvim"
            | "nvim"
            | "emacs"
            | "windowsterminal"
            // IDEs (Visual Studio & JetBrains)
            | "devenv"
            | "clion"
            | "clion64"
            | "idea"
            | "idea64"
            | "pycharm"
            | "pycharm64"
            | "webstorm"
            | "webstorm64"
            | "goland"
            | "goland64"
            | "rider"
            | "rider64"
            | "rustrover"
            | "rustrover64"
            | "datagrip"
            | "datagrip64"
            | "rubymine"
            | "rubymine64"
            | "studio64"
            | "fleet"
    );
    if is_editor {
        return true;
    }

    // Web browsers default to read-only at the top-level window level; fine-grained
    // in-page input box editability must be determined via UIA element inspection.
    if is_browser_process(process) {
        return false;
    }

    // Desktop, Taskbar and File Managers are shell containers and never editable as a whole window
    if is_desktop_or_taskbar_window(hwnd) || is_file_manager_process(process) {
        return false;
    }

    // Check Win32 focus window class within the window's own GUI thread
    let thread_id =
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, None) };
    let mut thread_info = windows::Win32::UI::WindowsAndMessaging::GUITHREADINFO {
        cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::GUITHREADINFO>()
            as u32,
        ..Default::default()
    };
    let target_hwnd = if thread_id != 0
        && unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetGUIThreadInfo(thread_id, &mut thread_info)
        }
        .is_ok()
        && !thread_info.hwndFocus.is_invalid()
    {
        thread_info.hwndFocus
    } else {
        hwnd
    };

    if is_desktop_or_taskbar_window(target_hwnd) || is_image_viewer_window(target_hwnd) {
        return false;
    }

    if let Some(class_lower) = get_hwnd_class_name(target_hwnd) {
        if class_lower == "_wwg" {
            return true;
        }
        let is_edit_class = match class_lower.as_str() {
            "edit" => true,
            s if s.starts_with("richedit") || s.contains("scintilla") || s.contains("editor") => {
                true
            }
            _ => false,
        };
        if is_edit_class {
            let style = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(
                    target_hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWL_STYLE,
                )
            } as u32;
            const ES_READONLY: u32 = 0x0800;
            return (style & ES_READONLY) == 0;
        }
    }

    false
}

/// Returns the Win32 window handle under a screen point.
pub fn window_from_point(point: crate::types::Point) -> HWND {
    let pt = windows::Win32::Foundation::POINT {
        x: point.x,
        y: point.y,
    };
    unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt) }
}

/// Awakens a dormant Chromium/Electron accessibility provider on a window if needed.
///
/// Chromium and Electron windows (such as newly opened popup windows like Feishu's
/// Image Viewer) keep their accessibility tree dormant until a client sends
/// `WM_GETOBJECT` (`OBJID_CLIENT`). Guarded by `LAST_WOKEN_HWND` so repeated
/// queries against the same window cost nothing.
pub fn wake_chromium_uia(hwnd: HWND) {
    use std::sync::atomic::AtomicIsize;
    use windows::core::Interface;

    static LAST_WOKEN_HWND: AtomicIsize = AtomicIsize::new(0);

    if hwnd.is_invalid() || hwnd.0.is_null() {
        return;
    }
    let key = hwnd.0 as isize;
    if LAST_WOKEN_HWND.load(Ordering::Relaxed) == key {
        return;
    }

    let is_chromium = get_hwnd_class_name(hwnd).is_some_and(|c| c.starts_with("chrome_"));
    if !is_chromium {
        return;
    }

    LAST_WOKEN_HWND.store(key, Ordering::Relaxed);
    const OBJID_CLIENT: u32 = 0xFFFFFFFC;
    let mut _acc: Option<windows::Win32::UI::Accessibility::IAccessible> = None;
    let _ = unsafe {
        windows::Win32::UI::Accessibility::AccessibleObjectFromWindow(
            hwnd,
            OBJID_CLIENT,
            &windows::Win32::UI::Accessibility::IAccessible::IID,
            &mut _acc as *mut _ as *mut _,
        )
    };
}

fn is_image_viewer_class_name(class_lower: &str) -> bool {
    matches!(
        class_lower,
        "imagepreviewwnd"
            | "wechatimagepreviewwnd"
            | "mmui::imagepreviewwindow"
            | "photo_lightweight_viewer"
            | "photos_photoviewer"
            | "qimageview"
            | "imagepreview"
    )
}

fn is_image_viewer_title(title: &str) -> bool {
    let t = title.trim();
    if t.is_empty() {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "图片查看器"
            | "图片预览"
            | "查看图片"
            | "图片查看"
            | "媒体查看器"
            | "image viewer"
            | "image preview"
            | "media viewer"
            | "photo viewer"
    )
}

/// Checks whether the process is a dedicated standalone image viewer application.
pub fn is_image_viewer_process(process: &str) -> bool {
    let p = process.to_ascii_lowercase();
    let stem = p.strip_suffix(".exe").unwrap_or(&p);
    matches!(
        stem,
        "microsoft.photos"
            | "photos"
            | "honeyview"
            | "imageglass"
            | "irfanview"
            | "i_view64"
            | "i_view32"
            | "xnview"
            | "xnviewmp"
            | "fsviewer"
            | "nomacs"
            | "jpegview"
            | "qview"
            | "massigra"
    )
}

/// Checks if an HWND belongs to a dedicated image/media preview window
/// (e.g. Feishu's "图片查看器", WeChat's `ImagePreviewWnd`, Windows Photo Viewer).
pub fn is_image_viewer_window(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return false;
    }
    if let Some(c) = get_hwnd_class_name(hwnd)
        && is_image_viewer_class_name(&c)
    {
        return true;
    }
    let root = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        )
    };
    if !root.is_invalid()
        && !root.0.is_null()
        && root != hwnd
        && let Some(root_class) = get_hwnd_class_name(root)
        && is_image_viewer_class_name(&root_class)
    {
        return true;
    }
    if let Some(proc) = process_name(hwnd)
        && is_image_viewer_process(&proc)
    {
        return true;
    }
    let title = window_title(hwnd);
    is_image_viewer_title(&title)
}

/// Converts a raw isize pointer handle to a Win32 HWND.
pub fn to_hwnd(raw: isize) -> HWND {
    windows::Win32::Foundation::HWND(raw as *mut _)
}

static IBEAM_CURSOR: std::sync::LazyLock<isize> = std::sync::LazyLock::new(|| unsafe {
    windows::Win32::UI::WindowsAndMessaging::LoadCursorW(
        None,
        windows::Win32::UI::WindowsAndMessaging::IDC_IBEAM,
    )
    .map(|c| c.0 as isize)
    .unwrap_or(0)
});

/// Checks if the cursor handle matches the Windows standard I-beam (text edit) cursor.
pub fn is_cursor_ibeam(cursor: isize) -> bool {
    cursor != 0 && cursor == *IBEAM_CURSOR
}

/// Checks if the Win32 window at a specific screen point is an editable control.
pub fn is_point_window_editable(point: crate::types::Point, process: &str) -> bool {
    let pt = windows::Win32::Foundation::POINT {
        x: point.x,
        y: point.y,
    };
    let child_hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt) };
    if child_hwnd.is_invalid() || child_hwnd.0.is_null() {
        return false;
    }
    if is_desktop_or_taskbar_window(child_hwnd) {
        return false;
    }
    let child_process = process_name(child_hwnd).unwrap_or_else(|| process.to_string());
    if is_file_manager_process(&child_process) {
        // In file managers, only explicit Edit controls (e.g. rename box or address bar) are editable
        if let Some(class_lower) = get_hwnd_class_name(child_hwnd)
            && (class_lower == "edit" || class_lower.starts_with("richedit"))
        {
            let style = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(
                    child_hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWL_STYLE,
                )
            } as u32;
            const ES_READONLY: u32 = 0x0800;
            return (style & ES_READONLY) == 0;
        }
        return false;
    }
    is_window_editable(child_hwnd, &child_process)
}

fn get_hwnd_class_name(hwnd: HWND) -> Option<String> {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return None;
    }
    let mut class_buf = [0u16; 256];
    let len =
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetClassNameW(hwnd, &mut class_buf) };
    if len > 0 {
        Some(String::from_utf16_lossy(&class_buf[..len as usize]).to_ascii_lowercase())
    } else {
        None
    }
}

fn is_desktop_or_taskbar_root_class(class_lower: &str) -> bool {
    matches!(
        class_lower,
        "progman" | "workerw" | "shell_traywnd" | "shell_secondarytraywnd"
    )
}

/// Checks if an HWND belongs to the Windows Desktop or Taskbar.
pub fn is_desktop_or_taskbar_window(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return false;
    }
    if let Some(c) = get_hwnd_class_name(hwnd)
        && is_desktop_or_taskbar_root_class(&c)
    {
        return true;
    }
    let root = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        )
    };
    if !root.is_invalid()
        && !root.0.is_null()
        && root != hwnd
        && let Some(root_class) = get_hwnd_class_name(root)
        && is_desktop_or_taskbar_root_class(&root_class)
    {
        return true;
    }
    false
}

/// Checks if an HWND belongs to a recognized file manager (Explorer, Total Commander, etc.).
pub fn is_file_manager_window(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return false;
    }
    if let Some(proc) = process_name(hwnd)
        && is_file_manager_process(&proc)
    {
        return true;
    }
    let root = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        )
    };
    if !root.is_invalid()
        && !root.0.is_null()
        && root != hwnd
        && let Some(proc) = process_name(root)
    {
        return is_file_manager_process(&proc);
    }
    false
}

/// Checks if a screen point is located on the Windows Desktop or Taskbar.
pub fn is_point_desktop_or_taskbar(point: crate::types::Point) -> bool {
    let pt = windows::Win32::Foundation::POINT {
        x: point.x,
        y: point.y,
    };
    let child_hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt) };
    if !child_hwnd.is_invalid() && is_desktop_or_taskbar_window(child_hwnd) {
        return true;
    }
    false
}

pub const SYSTEM_PROCESSES: &[&str] = &[
    "",
    "[system process]",
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "dwm.exe",
    "conhost.exe",
    "ctfmon.exe",
    "runtimebroker.exe",
    "searchindexer.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "securityhealthservice.exe",
    "smartscreen.exe",
    "wmpnetwk.exe",
    "spoolsv.exe",
    "msmpeng.exe",
    "audiodg.exe",
    "dashost.exe",
    "flyclip.exe",
    "dllhost.exe",
    "wmiprvse.exe",
    "systemsettings.exe",
    "applicationframehost.exe",
];

static SYSTEM_PROCESS_SET: std::sync::LazyLock<HashSet<&'static str>> =
    std::sync::LazyLock::new(|| SYSTEM_PROCESSES.iter().copied().collect());

#[inline]
fn is_system_proc(name: &str) -> bool {
    let p = name.trim().to_ascii_lowercase();
    SYSTEM_PROCESS_SET.contains(p.as_str())
}

/// Enumerate running desktop applications using ToolHelp32 process snapshot & window enumeration.
/// If `include_all` is false, only returns applications with visible window titles.
pub fn enumerate_running_gui_apps(include_all: bool) -> Vec<RunningApp> {
    use std::collections::HashMap;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let mut pid_to_title = HashMap::<u32, String>::new();

    // 1. Gather visible or top-level window titles mapped to PID
    unsafe extern "system" fn enum_win_proc(
        hwnd: HWND,
        lparam: windows::Win32::Foundation::LPARAM,
    ) -> windows::core::BOOL {
        let map_ref = unsafe { &mut *(lparam.0 as *mut HashMap<u32, String>) };

        let mut pid: u32 = 0;
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
        };
        if pid == 0 {
            return true.into();
        }

        let title = window_title(hwnd);
        if !title.is_empty()
            && title != "Program Manager"
            && title != "Windows 输入体验"
            && title != "Windows Input Experience"
        {
            // Prefer longer / more informative titles for the same PID
            map_ref
                .entry(pid)
                .and_modify(|existing| {
                    if title.len() > existing.len() {
                        *existing = title.clone();
                    }
                })
                .or_insert(title);
        }

        true.into()
    }

    let _ = unsafe {
        windows::Win32::UI::WindowsAndMessaging::EnumWindows(
            Some(enum_win_proc),
            windows::Win32::Foundation::LPARAM(&mut pid_to_title as *mut _ as isize),
        )
    };

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    let mut apps_map = HashMap::<String, RunningApp>::new();

    if let Ok(handle) = snapshot {
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if unsafe { Process32FirstW(handle, &mut entry) }.is_ok() {
            loop {
                let null_pos = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..null_pos])
                    .trim()
                    .to_ascii_lowercase();

                if !is_system_proc(&exe_name) {
                    let title = pid_to_title
                        .remove(&entry.th32ProcessID)
                        .unwrap_or_default();
                    if include_all || !title.is_empty() {
                        apps_map
                            .entry(exe_name.clone())
                            .and_modify(|existing| {
                                if existing.window_title.is_empty() && !title.is_empty() {
                                    existing.window_title = title.clone();
                                }
                            })
                            .or_insert_with(|| RunningApp {
                                process_name: exe_name,
                                window_title: title,
                            });
                    }
                }

                if unsafe { Process32NextW(handle, &mut entry) }.is_err() {
                    break;
                }
            }
        }
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(handle) };
    }

    let mut list: Vec<RunningApp> = apps_map.into_values().collect();
    // Sort: apps with window titles first, then alphabetically
    list.sort_by(|a, b| {
        let a_has_title = !a.window_title.is_empty();
        let b_has_title = !b.window_title.is_empty();
        match (a_has_title, b_has_title) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.process_name.cmp(&b.process_name),
        }
    });

    list
}

/// Whether the process is a recognized web browser.
pub fn is_browser_process(process: &str) -> bool {
    let p = process.to_ascii_lowercase();
    let stem = p.strip_suffix(".exe").unwrap_or(&p);
    matches!(
        stem,
        "chrome"
            | "msedge"
            | "brave"
            | "firefox"
            | "arc"
            | "vivaldi"
            | "opera"
            | "operagx"
            | "zen"
            | "waterfox"
            | "librewolf"
            | "floorp"
            | "tor"
            | "icecat"
            | "palemoon"
            | "mullvadbrowser"
            | "chromium"
            | "thorium"
            | "360se"
            | "360chrome"
            | "360chrome_x64"
            | "qqbrowser"
            | "sogouexplorer"
            | "2345explorer"
            | "maxthon"
            | "centbrowser"
            | "yandex"
            | "whale"
            | "coccoc"
            | "catsxp"
            | "slimjet"
            | "quark"
            | "ucbrowser"
            | "duckduckgo"
            | "sidekick"
            | "googlechrome"
            | "google-chrome"
            | "iexplore"
    ) || stem.ends_with("browser")
}

/// Checks if a window belongs to a web browser by process name.
pub fn is_browser_window(_hwnd: HWND, process_name: &str) -> bool {
    is_browser_process(process_name)
}

/// Whether the process is a recognized file manager / shell process where dragging items represents file operations rather than text selection.
pub fn is_file_manager_process(process: &str) -> bool {
    let p = process.to_ascii_lowercase();
    let stem = p.strip_suffix(".exe").unwrap_or(&p);
    matches!(
        stem,
        "explorer"
            | "totalcmd"
            | "totalcmd64"
            | "dopus"
            | "directoryopus"
            | "onecommander"
            | "files"
            | "xyplorer"
            | "q-dir"
            | "tablacus"
            | "freecommander"
            | "clover"
            | "xplorer2"
            | "xplorer2_64"
            | "xplorer2_uc"
            | "doublecmd"
            | "speedcommander"
            | "altap"
    )
}

const BROWSER_URL_CACHE_MAX_SIZE: usize = 16;
const BROWSER_URL_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(10);

struct BrowserUrlCacheEntry {
    url: Option<String>,
    window_title: String,
    timestamp: std::time::Instant,
}

static BROWSER_URL_CACHE: LazyLock<Mutex<HashMap<isize, BrowserUrlCacheEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Tries to read the active address bar URL from a browser window via UI Automation (with smart title + TTL caching).
#[allow(clippy::collapsible_if)]
pub fn active_browser_url(hwnd: HWND, process_name: &str) -> Option<String> {
    let root_hwnd = unsafe {
        let ancestor = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        );
        if ancestor.0.is_null() { hwnd } else { ancestor }
    };

    if !is_browser_window(root_hwnd, process_name) {
        return None;
    }

    let hwnd_key = root_hwnd.0 as isize;
    let query_start = std::time::Instant::now();
    let current_title = window_title(root_hwnd);

    // 1. Check per-window title + TTL cache (0ms instant return if page title hasn't changed)
    {
        let cache = BROWSER_URL_CACHE.lock().unwrap();
        if let Some(entry) = cache.get(&hwnd_key) {
            if entry.window_title == current_title
                && query_start.duration_since(entry.timestamp) < BROWSER_URL_CACHE_TTL
            {
                return entry.url.clone();
            }
        }
    }

    // 2. Query via UIA
    let url = active_browser_url_uncached(root_hwnd, process_name);

    // 3. Store in cache (guarded against concurrent older writes) & keep bounded to MAX_SIZE
    {
        let mut cache = BROWSER_URL_CACHE.lock().unwrap();
        let should_insert = match cache.get(&hwnd_key) {
            Some(existing) => existing.timestamp <= query_start,
            None => true,
        };
        if should_insert {
            cache.insert(
                hwnd_key,
                BrowserUrlCacheEntry {
                    url: url.clone(),
                    window_title: current_title,
                    timestamp: query_start,
                },
            );
        }

        if cache.len() > BROWSER_URL_CACHE_MAX_SIZE {
            if let Some(oldest_key) = cache
                .iter()
                .min_by_key(|(_, e)| e.timestamp)
                .map(|(&k, _)| k)
            {
                cache.remove(&oldest_key);
            }
        }
    }
    url
}

/// Queries the active URL from the browser's address bar via UI Automation.
///
/// Employs a multi-stage search strategy:
/// 1. Awakens dormant Chromium accessibility providers via `AccessibleObjectFromWindow`.
/// 2. FastPath 0: Searches only within top-level `ToolBar` controls (bypassing full document DOM in < 1ms).
/// 3. FastPath 1: Uses targeted browser AutomationIds (`addressEditBox`, `urlbar-input`, `view_1020`).
/// 4. FastPath 2: Uses standard localized name lookups (e.g. "Address and search bar", "地址和搜索栏").
/// 5. Path 3: Checks the currently focused element.
fn active_browser_url_uncached(root_hwnd: HWND, process_name: &str) -> Option<String> {
    // Wake up Chromium accessibility provider if dormant
    use windows::core::Interface;
    let mut _acc: Option<windows::Win32::UI::Accessibility::IAccessible> = None;
    const OBJID_CLIENT: u32 = 0xFFFFFFFC; // -4i32 as u32
    let _ = unsafe {
        windows::Win32::UI::Accessibility::AccessibleObjectFromWindow(
            root_hwnd,
            OBJID_CLIENT,
            &windows::Win32::UI::Accessibility::IAccessible::IID,
            &mut _acc as *mut _ as *mut _,
        )
    };

    let uia = match uiautomation::UIAutomation::new()
        .or_else(|_| uiautomation::UIAutomation::new_direct())
    {
        Ok(u) => u,
        Err(e) => {
            tracing::debug!(error = ?e, "active_browser_url_uncached: UIAutomation init failed");
            return None;
        }
    };

    let root = match uia
        .element_from_handle(uiautomation::types::Handle::from(root_hwnd.0 as isize))
    {
        Ok(r) => r,
        Err(e) => {
            tracing::debug!(error = ?e, "active_browser_url_uncached: element_from_handle failed");
            return None;
        }
    };

    fn clean_url_candidate(val: &str) -> Option<String> {
        let v = val
            .trim()
            .trim_matches(['"', '\'', '<', '>', '(', ')', '[', ']', '`']);
        if v.is_empty() {
            return None;
        }
        if let Some((scheme, _)) = v.split_once(':')
            && matches!(
                scheme,
                "http" | "https" | "file" | "about" | "chrome" | "edge" | "brave"
            )
        {
            return Some(v.to_string());
        }
        let host_part = v.split(['/', ':', '?', '#']).next().unwrap_or(v);
        if matches!(host_part, "localhost" | "127.0.0.1") {
            return Some(format!("http://{v}"));
        }
        // Validate domain format with IANA TLD & File extension disambiguation
        if host_part.contains('.')
            && !v.contains(' ')
            && !host_part.chars().all(|c| c.is_ascii_digit() || c == '.')
            && host_part.chars().any(|c| c.is_ascii_alphabetic())
        {
            let labels: Vec<&str> = host_part.split('.').collect();
            if let Some(&last_label) = labels.last() {
                let tld = last_label.to_ascii_lowercase();
                if crate::tld::is_iana_tld(&tld) {
                    let has_path = v.contains('/') || v.contains('?') || v.contains('#');
                    if !crate::tld::is_file_or_code_extension(&tld) || has_path {
                        return Some(format!("https://{v}"));
                    }
                }
            }
        }
        None
    }

    fn extract_url_from_text(text: &str) -> Option<String> {
        let trimmed = text.trim();
        if let Some(url) = clean_url_candidate(trimmed) {
            return Some(url);
        }
        for part in trimmed.split_whitespace() {
            if let Some(url) = clean_url_candidate(part) {
                return Some(url);
            }
        }
        None
    }

    fn is_address_bar_element(ele: &uiautomation::UIElement) -> bool {
        if let Ok(id) = ele.get_automation_id() {
            let id_lower = id.to_ascii_lowercase();
            match id_lower.as_str() {
                "addresseditbox" | "urlbar-input" | "view_1020" => return true,
                s if s.contains("omnibox") || s.contains("address") || s.contains("urlbar") => {
                    return true;
                }
                _ => {}
            }
        }
        if let Ok(name) = ele.get_name() {
            let name_lower = name.to_ascii_lowercase();
            if name_lower.contains("address and search")
                || name_lower.contains("地址和搜索")
                || name_lower.contains("地址与搜索")
                || name_lower.contains("地址栏")
                || name_lower.contains("search or enter address")
                || name_lower.contains("输入网址")
                || name_lower.contains("address bar")
            {
                return true;
            }
        }
        false
    }

    fn extract_url_from_element(ele: &uiautomation::UIElement) -> Option<String> {
        // 1. Check Value properties (where address bar URLs are stored)
        if let Ok(url_variant) = ele.get_property_value(uiautomation::types::UIProperty::ValueValue)
            && let Ok(url) = url_variant.get_string()
            && let Some(clean) = extract_url_from_text(&url)
        {
            return Some(clean);
        }
        if let Ok(val_pattern) = ele.get_pattern::<uiautomation::patterns::UIValuePattern>()
            && let Ok(val) = val_pattern.get_value()
            && let Some(clean) = extract_url_from_text(&val)
        {
            return Some(clean);
        }
        if let Ok(legacy) = ele.get_pattern::<uiautomation::patterns::UILegacyIAccessiblePattern>()
            && let Ok(val) = legacy.get_value()
            && let Some(clean) = extract_url_from_text(&val)
        {
            return Some(clean);
        }
        if let Ok(url_variant) =
            ele.get_property_value(uiautomation::types::UIProperty::LegacyIAccessibleValue)
            && let Ok(url) = url_variant.get_string()
            && let Some(clean) = extract_url_from_text(&url)
        {
            return Some(clean);
        }

        // 2. Only check Name/HelpText if the element is explicitly identified as an Address Bar
        if is_address_bar_element(ele) {
            if let Ok(name) = ele.get_name()
                && let Some(clean) = extract_url_from_text(&name)
            {
                return Some(clean);
            }
            if let Ok(url_variant) =
                ele.get_property_value(uiautomation::types::UIProperty::HelpText)
                && let Ok(url) = url_variant.get_string()
                && let Some(clean) = extract_url_from_text(&url)
            {
                return Some(clean);
            }
        }

        None
    }

    let p = process_name.to_ascii_lowercase();
    let stem = p.strip_suffix(".exe").unwrap_or(&p);

    // Fast path 0: Search within Top-Level ToolBar / Controls (Bypasses the entire Web Document DOM in < 1ms!)
    if let Ok(tb_cond) = uia.create_property_condition(
        uiautomation::types::UIProperty::ControlType,
        (uiautomation::types::ControlType::ToolBar as i32).into(),
        None,
    ) {
        let toolbars_res = root
            .find_all(uiautomation::types::TreeScope::Children, &tb_cond)
            .and_then(|tbs| {
                if tbs.is_empty() {
                    root.find_all(uiautomation::types::TreeScope::Descendants, &tb_cond)
                } else {
                    Ok(tbs)
                }
            });

        if let Ok(toolbars) = toolbars_res
            && let Ok(edit_cond) = uia.create_property_condition(
                uiautomation::types::UIProperty::ControlType,
                (uiautomation::types::ControlType::Edit as i32).into(),
                None,
            )
        {
            let mut candidate_url = None;
            for tb in &toolbars {
                if let Ok(edits) =
                    tb.find_all(uiautomation::types::TreeScope::Descendants, &edit_cond)
                {
                    for edit in &edits {
                        if is_address_bar_element(edit) {
                            if let Some(url) = extract_url_from_element(edit) {
                                return Some(url);
                            }
                        } else if candidate_url.is_none() {
                            candidate_url = extract_url_from_element(edit);
                        }
                    }
                }
            }
            if let Some(url) = candidate_url {
                return Some(url);
            }
        }
    }

    // Fast path 1: Process-specific targeted Address Bar AutomationIds
    let targeted_ids: &[&str] = match stem {
        "msedge" => &["addressEditBox"],
        s if s.contains("firefox") || matches!(s, "zen" | "waterfox" | "librewolf" | "floorp") => {
            &["urlbar-input"]
        }
        _ => &["view_1020", "addressEditBox", "urlbar-input"],
    };

    for &auto_id in targeted_ids {
        if let Ok(cond) = uia.create_property_condition(
            uiautomation::types::UIProperty::AutomationId,
            auto_id.into(),
            None,
        ) && let Ok(ele) = root.find_first(uiautomation::types::TreeScope::Descendants, &cond)
            && let Some(url) = extract_url_from_element(&ele)
        {
            return Some(url);
        }
    }

    // Fast path 2: Check known address bar names directly (Google Chrome / Brave / Opera)
    const ADDRESS_BAR_NAMES: &[&str] = &[
        "Address and search bar",
        "地址和搜索栏",
        "地址栏和搜索栏",
        "Search or enter address",
        "输入网址或搜索",
    ];
    for &name in ADDRESS_BAR_NAMES {
        if let Ok(cond) =
            uia.create_property_condition(uiautomation::types::UIProperty::Name, name.into(), None)
            && let Ok(ele) = root.find_first(uiautomation::types::TreeScope::Descendants, &cond)
            && let Some(url) = extract_url_from_element(&ele)
        {
            return Some(url);
        }
    }

    // Path 3: Check focused element if user is currently in address bar
    if let Ok(focused) = uia.get_focused_element()
        && let Some(url) = extract_url_from_element(&focused)
    {
        return Some(url);
    }

    None
}

/// Trims the process working set memory, telling the Windows OS to reclaim unused and idle pages.
pub fn trim_working_set() {
    unsafe {
        let process = windows::Win32::System::Threading::GetCurrentProcess();
        let _ = windows::Win32::System::Threading::SetProcessWorkingSetSize(
            process,
            usize::MAX,
            usize::MAX,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_desktop_invalid_window_check() {
        let invalid = HWND::default();
        assert!(!is_desktop_or_taskbar_window(invalid));
        assert!(!is_file_manager_window(invalid));
        assert!(!is_window_editable(invalid, "explorer.exe"));
        assert!(!is_point_window_editable(
            crate::types::Point::new(-99999, -99999),
            "explorer.exe"
        ));
    }

    #[test]
    fn test_desktop_root_class_names() {
        assert!(is_desktop_or_taskbar_root_class("progman"));
        assert!(is_desktop_or_taskbar_root_class("workerw"));
        assert!(is_desktop_or_taskbar_root_class("shell_traywnd"));
        assert!(is_desktop_or_taskbar_root_class("shell_secondarytraywnd"));
        assert!(!is_desktop_or_taskbar_root_class("syslistview32"));
        assert!(!is_desktop_or_taskbar_root_class("notepad"));
        assert!(!is_desktop_or_taskbar_root_class("edit"));
    }

    #[test]
    fn test_file_manager_and_desktop_not_editable() {
        let invalid = HWND::default();
        assert!(!is_window_editable(invalid, "explorer.exe"));
        assert!(!is_window_editable(invalid, "totalcmd64.exe"));
        assert!(!is_window_editable(invalid, "dopus.exe"));
    }

    #[test]
    fn test_file_manager_process_check() {
        assert!(is_file_manager_process("explorer.exe"));
        assert!(is_file_manager_process("EXPLORER.EXE"));
        assert!(is_file_manager_process("totalcmd64.exe"));
        assert!(is_file_manager_process("dopus.exe"));
        assert!(is_file_manager_process("clover.exe"));
        assert!(is_file_manager_process("xplorer2_64.exe"));
        assert!(is_file_manager_process("doublecmd.exe"));
        assert!(!is_file_manager_process("notepad.exe"));
        assert!(!is_file_manager_process("chrome.exe"));
    }

    #[test]
    fn test_image_viewer_detection() {
        let invalid = HWND::default();
        assert!(!is_image_viewer_window(invalid));
        assert!(is_image_viewer_class_name("imagepreviewwnd"));
        assert!(is_image_viewer_class_name("photo_lightweight_viewer"));
        assert!(!is_image_viewer_class_name("chrome_widgetwin_1"));
        assert!(is_image_viewer_title("图片查看器"));
        assert!(is_image_viewer_title("Image Viewer"));
        assert!(is_image_viewer_title("查看图片"));
        assert!(!is_image_viewer_title("飞书"));
        assert!(!is_image_viewer_title("图片查看器.md - Visual Studio Code"));
        assert!(is_image_viewer_process("Honeyview.exe"));
        assert!(is_image_viewer_process("ImageGlass.exe"));
        assert!(!is_image_viewer_process("feishu.exe"));
    }
}
