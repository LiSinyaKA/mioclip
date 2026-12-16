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

/// Checks if a Win32 control's window class itself represents a non-readonly edit/editor surface.
pub fn is_win32_edit_class(hwnd: HWND) -> bool {
    let Some(class_lower) = window_class_name(hwnd) else {
        return false;
    };
    let is_edit_class = match class_lower.as_str() {
        "edit" => true,
        s if s.starts_with("richedit") || s.contains("scintilla") || s.contains("editor") => true,
        _ => false,
    };
    if !is_edit_class {
        return false;
    }
    let style = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWL_STYLE,
        )
    } as u32;
    const ES_READONLY: u32 = 0x0800;
    (style & ES_READONLY) == 0
}

/// Checks if a Win32 control is strictly an explicit `Edit` / `RichEdit` input field.
pub fn is_win32_edit_only(hwnd: HWND) -> bool {
    let Some(class_lower) = window_class_name(hwnd) else {
        return false;
    };
    if !(class_lower == "edit" || class_lower.starts_with("richedit")) {
        return false;
    }
    let style = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWL_STYLE,
        )
    } as u32;
    const ES_READONLY: u32 = 0x0800;
    (style & ES_READONLY) == 0
}

/// Checks if a window or its focused Win32 control is editable via generic Win32 class detection.
pub fn is_window_editable(hwnd: HWND, _process: &str) -> bool {
    if hwnd.is_invalid() || hwnd.0.is_null() || is_desktop_or_taskbar_window(hwnd) {
        return false;
    }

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

    if is_desktop_or_taskbar_window(target_hwnd) {
        return false;
    }

    is_win32_edit_class(target_hwnd)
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

    let is_chromium = window_class_name(hwnd).is_some_and(|c| c.starts_with("chrome_"));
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

/// Converts a raw isize pointer handle to a Win32 HWND.
pub fn to_hwnd(raw: isize) -> HWND {
    windows::Win32::Foundation::HWND(raw as *mut _)
}

/// Checks whether two HWNDs are equal or share the same `GA_ROOT` top-level window.
pub fn same_root_window(a: HWND, b: HWND) -> bool {
    if a.is_invalid() || b.is_invalid() || a.0.is_null() || b.0.is_null() {
        return false;
    }
    if a == b {
        return true;
    }
    let root_of = |h: HWND| {
        let r = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetAncestor(
                h,
                windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
            )
        };
        if r.is_invalid() || r.0.is_null() {
            h
        } else {
            r
        }
    };
    root_of(a) == root_of(b)
}

static IBEAM_CURSOR: std::sync::LazyLock<isize> = std::sync::LazyLock::new(|| unsafe {
    windows::Win32::UI::WindowsAndMessaging::LoadCursorW(
        None,
        windows::Win32::UI::WindowsAndMessaging::IDC_IBEAM,
    )
    .map(|c| c.0 as isize)
    .unwrap_or(0)
});

static ARROW_CURSOR: std::sync::LazyLock<isize> = std::sync::LazyLock::new(|| unsafe {
    windows::Win32::UI::WindowsAndMessaging::LoadCursorW(
        None,
        windows::Win32::UI::WindowsAndMessaging::IDC_ARROW,
    )
    .map(|c| c.0 as isize)
    .unwrap_or(0)
});

static STANDARD_NON_TEXT_CURSORS: std::sync::LazyLock<[isize; 10]> =
    std::sync::LazyLock::new(|| {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let load = |id| {
            unsafe { LoadCursorW(None, id) }
                .map(|c| c.0 as isize)
                .unwrap_or(0)
        };
        [
            load(IDC_ARROW),
            load(IDC_HAND),
            load(IDC_WAIT),
            load(IDC_APPSTARTING),
            load(IDC_NO),
            load(IDC_SIZEALL),
            load(IDC_SIZENS),
            load(IDC_SIZEWE),
            load(IDC_SIZENWSE),
            load(IDC_SIZENESW),
        ]
    });

/// Checks if the cursor handle matches the Windows standard I-beam (text edit) cursor.
pub fn is_cursor_ibeam(cursor: isize) -> bool {
    cursor != 0 && cursor == *IBEAM_CURSOR
}

/// Checks if the cursor handle matches the Windows standard arrow cursor.
pub fn is_cursor_arrow(cursor: isize) -> bool {
    cursor != 0 && cursor == *ARROW_CURSOR
}

/// Returns true for standard non-text system cursors (`0`, arrow, hand, wait, resize).
pub fn is_standard_non_text_cursor(cursor: isize) -> bool {
    cursor == 0 || STANDARD_NON_TEXT_CURSORS.contains(&cursor)
}

/// Checks whether a cursor handle matches any cursor kind declared in an `adapter` rule.
pub fn cursor_matches(cursor: isize, allowed: &[crate::manifest::CursorKind]) -> bool {
    use crate::manifest::CursorKind;
    allowed.iter().any(|kind| match kind {
        CursorKind::Hidden => cursor == 0,
        CursorKind::Ibeam => is_cursor_ibeam(cursor),
        CursorKind::Arrow => is_cursor_arrow(cursor),
        CursorKind::Custom => !is_standard_non_text_cursor(cursor) && !is_cursor_ibeam(cursor),
        CursorKind::Unknown => false,
    })
}

/// Checks via `WM_NCHITTEST` whether `point` lies inside `hwnd`'s `HTCLIENT` area.
pub fn is_client_point(hwnd: HWND, point: crate::types::Point) -> bool {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return false;
    }
    let lparam =
        (((point.y as i16 as u16 as usize) << 16) | (point.x as i16 as u16 as usize)) as isize;
    let mut hit = 0usize;
    let ok = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageTimeoutW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::WM_NCHITTEST,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(lparam),
            windows::Win32::UI::WindowsAndMessaging::SMTO_ABORTIFHUNG,
            30,
            Some(&mut hit),
        )
    };
    ok.0 != 0 && hit == windows::Win32::UI::WindowsAndMessaging::HTCLIENT as usize
}

/// Checks whether screen `point` falls inside `hwnd`'s root client area after applying logical 96-DPI `insets`.
pub fn is_point_inside_client_insets(
    hwnd: HWND,
    point: crate::types::Point,
    insets: crate::manifest::WindowInsets,
) -> bool {
    if insets.is_zero() || hwnd.is_invalid() || hwnd.0.is_null() {
        return true;
    }
    let root = unsafe {
        let r = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        );
        if r.is_invalid() || r.0.is_null() {
            hwnd
        } else {
            r
        }
    };
    let mut client = windows::Win32::Foundation::RECT::default();
    if unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(root, &mut client) }.is_err()
    {
        return true;
    }
    let mut origin = windows::Win32::Foundation::POINT { x: 0, y: 0 };
    if !unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(root, &mut origin) }.as_bool() {
        return true;
    }
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(root) };
    let dpi = if dpi == 0 { 96 } else { dpi as i32 };
    let scale = |logical: i32| -> i32 {
        if logical <= 0 {
            0
        } else {
            (logical.saturating_mul(dpi) + 48) / 96
        }
    };
    let left = origin.x + client.left + scale(insets.left);
    let top = origin.y + client.top + scale(insets.top);
    let right = origin.x + client.right - scale(insets.right);
    let bottom = origin.y + client.bottom - scale(insets.bottom);
    if left >= right || top >= bottom {
        return true;
    }
    point.x >= left && point.x < right && point.y >= top && point.y < bottom
}

/// Checks if the Win32 window at a specific screen point is an editable control.
pub fn is_point_window_editable(point: crate::types::Point, _process: &str) -> bool {
    let pt = windows::Win32::Foundation::POINT {
        x: point.x,
        y: point.y,
    };
    let child_hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt) };
    if child_hwnd.is_invalid() || child_hwnd.0.is_null() || is_desktop_or_taskbar_window(child_hwnd)
    {
        return false;
    }
    is_win32_edit_class(child_hwnd) || is_window_editable(child_hwnd, "")
}

/// Returns the lowercased Win32 class name of `hwnd`, if available.
pub fn window_class_name(hwnd: HWND) -> Option<String> {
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

/// Returns the lowercased Win32 class name of `hwnd`'s `GA_ROOT` ancestor.
pub fn root_window_class_name(hwnd: HWND) -> Option<String> {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return None;
    }
    let root = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        )
    };
    if root.is_invalid() || root.0.is_null() {
        return None;
    }
    window_class_name(root)
}

/// Builds a [`crate::manifest::WindowSnapshot`] for matching declarative rules against `hwnd`.
pub fn window_snapshot(hwnd: HWND, known_process: Option<&str>) -> crate::manifest::WindowSnapshot {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return crate::manifest::WindowSnapshot {
            process: known_process.unwrap_or_default().to_string(),
            ..Default::default()
        };
    }
    let process = known_process
        .map(ToString::to_string)
        .or_else(|| process_name(hwnd))
        .unwrap_or_default();
    let class_name = window_class_name(hwnd);
    let root_class_name = root_window_class_name(hwnd);
    let title = {
        let t = window_title(hwnd);
        (!t.is_empty()).then_some(t)
    };
    crate::manifest::WindowSnapshot {
        process,
        class_name,
        root_class_name,
        title,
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
    if let Some(c) = window_class_name(hwnd)
        && is_desktop_or_taskbar_root_class(&c)
    {
        return true;
    }
    if let Some(root_class) = root_window_class_name(hwnd)
        && is_desktop_or_taskbar_root_class(&root_class)
    {
        return true;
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

/// Checks whether `hwnd` / `process_name` looks like a web browser via generic engine classes or suffix.
pub fn is_browser_window(hwnd: HWND, process_name: &str) -> bool {
    let p = process_name.to_ascii_lowercase();
    let stem = p.strip_suffix(".exe").unwrap_or(&p);
    if stem.ends_with("browser") {
        return true;
    }
    let check_class = |c: &str| c.starts_with("chrome_widgetwin_") || c == "mozillawindowclass";
    window_class_name(hwnd).is_some_and(|c| check_class(&c))
        || root_window_class_name(hwnd).is_some_and(|c| check_class(&c))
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

/// Tries to read the active address bar URL from a browser window via UI Automation.
pub fn active_browser_url(hwnd: HWND, process_name: &str) -> Option<String> {
    active_browser_url_with(hwnd, process_name, &[], false)
}

/// Queries the active browser URL, using optional rule-supplied `address_bar_ids`.
#[allow(clippy::collapsible_if)]
pub fn active_browser_url_with(
    hwnd: HWND,
    process_name: &str,
    address_bar_ids: &[String],
    skip_browser_gate: bool,
) -> Option<String> {
    let root_hwnd = unsafe {
        let ancestor = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        );
        if ancestor.0.is_null() { hwnd } else { ancestor }
    };

    if !skip_browser_gate && !is_browser_window(root_hwnd, process_name) {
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
    let url = active_browser_url_uncached(root_hwnd, address_bar_ids);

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
fn active_browser_url_uncached(root_hwnd: HWND, address_bar_ids: &[String]) -> Option<String> {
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

    // Fast path 1: Rule-supplied or generic Address Bar AutomationIds
    const DEFAULT_ADDRESS_BAR_IDS: &[&str] = &["view_1020", "addressEditBox", "urlbar-input"];
    let targeted_ids: Vec<&str> = if address_bar_ids.is_empty() {
        DEFAULT_ADDRESS_BAR_IDS.to_vec()
    } else {
        address_bar_ids.iter().map(String::as_str).collect()
    };

    for auto_id in targeted_ids {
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
        assert!(!is_win32_edit_only(invalid));
        assert!(!is_win32_edit_class(invalid));
        assert!(!same_root_window(invalid, invalid));
        assert!(!is_window_editable(invalid, ""));
        assert!(!is_point_window_editable(
            crate::types::Point::new(-99999, -99999),
            ""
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
    fn test_cursor_matches_and_client_point() {
        use crate::manifest::CursorKind;
        use windows::Win32::UI::WindowsAndMessaging::{
            IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEWE, LoadCursorW,
        };
        let load = |id| unsafe { LoadCursorW(None, id) }.unwrap().0 as isize;
        let ibeam = load(IDC_IBEAM);
        let arrow = load(IDC_ARROW);
        let hand = load(IDC_HAND);
        let sizewe = load(IDC_SIZEWE);
        let allowed = [CursorKind::Ibeam, CursorKind::Arrow, CursorKind::Hidden];

        assert!(cursor_matches(0, &allowed));
        assert!(cursor_matches(ibeam, &allowed));
        assert!(cursor_matches(arrow, &allowed));
        assert!(!cursor_matches(hand, &allowed));
        assert!(!cursor_matches(sizewe, &allowed));
        assert!(!cursor_matches(0, &[CursorKind::Ibeam]));
        assert!(cursor_matches(999999, &[CursorKind::Custom]));
        assert!(!cursor_matches(ibeam, &[CursorKind::Custom]));
        assert!(!cursor_matches(arrow, &[CursorKind::Custom]));
        assert!(!is_client_point(
            HWND::default(),
            crate::types::Point::new(0, 0)
        ));
    }
}
