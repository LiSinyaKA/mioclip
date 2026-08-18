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

/// Returns the window text/title of a window, trimmed.
pub fn window_title(hwnd: HWND) -> String {
    let mut title_buf = [0u16; 512];
    let len =
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut title_buf) };
    if len > 0 {
        String::from_utf16_lossy(&title_buf[..len as usize])
            .trim()
            .to_string()
    } else {
        String::new()
    }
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
    ) || stem.contains("browser")
        || stem.contains("chrome")
        || stem.contains("firefox")
}

/// Checks if a window belongs to a web browser by process name or Win32 window class.
pub fn is_browser_window(hwnd: HWND, process_name: &str) -> bool {
    if is_browser_process(process_name) {
        return true;
    }

    let root_hwnd = unsafe {
        let ancestor = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        );
        if ancestor.0.is_null() { hwnd } else { ancestor }
    };

    let mut class_buf = [0u16; 256];
    let len = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetClassNameW(root_hwnd, &mut class_buf)
    };
    if len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
        if class_name == "Chrome_WidgetWin_1"
            || class_name == "MozillaWindowClass"
            || class_name.contains("Browser")
            || class_name.contains("Chrome")
        {
            return true;
        }
    }

    false
}

struct BrowserUrlCacheEntry {
    url: Option<String>,
    timestamp: std::time::Instant,
}

static BROWSER_URL_CACHE: LazyLock<Mutex<HashMap<isize, BrowserUrlCacheEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Tries to read the active address bar URL from a browser window via UI Automation (with 600ms per-window TTL caching).
#[allow(clippy::collapsible_if)]
pub fn active_browser_url(hwnd: HWND, process_name: &str) -> Option<String> {
    if !is_browser_window(hwnd, process_name) {
        return None;
    }

    let hwnd_key = hwnd.0 as isize;
    let now = std::time::Instant::now();

    // 1. Check per-window TTL cache
    {
        let cache = BROWSER_URL_CACHE.lock().unwrap();
        if let Some(entry) = cache.get(&hwnd_key) {
            if now.duration_since(entry.timestamp) < std::time::Duration::from_millis(600) {
                return entry.url.clone();
            }
        }
    }

    // 2. Query via UIA
    let url = active_browser_url_uncached(hwnd);

    // 3. Store in cache & keep bounded to 16 windows max
    {
        let mut cache = BROWSER_URL_CACHE.lock().unwrap();
        cache.insert(
            hwnd_key,
            BrowserUrlCacheEntry {
                url: url.clone(),
                timestamp: now,
            },
        );

        if cache.len() > 16 {
            if let Some((&oldest_key, _)) = cache.iter().min_by_key(|(_, e)| e.timestamp) {
                cache.remove(&oldest_key);
            }
        }
    }
    url
}

#[allow(clippy::collapsible_if)]
fn active_browser_url_uncached(hwnd: HWND) -> Option<String> {
    let uia = uiautomation::UIAutomation::new().ok()?;

    let root_hwnd = unsafe {
        let ancestor = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
        );
        if ancestor.0.is_null() { hwnd } else { ancestor }
    };

    let root = uia
        .element_from_handle(uiautomation::types::Handle::from(root_hwnd.0 as isize))
        .or_else(|_| uia.element_from_handle(uiautomation::types::Handle::from(hwnd.0 as isize)))
        .ok()?;

    fn clean_url_candidate(val: &str) -> Option<String> {
        let v = val.trim();
        if v.is_empty() {
            return None;
        }
        if v.starts_with("http://") || v.starts_with("https://") || v.starts_with("file:///") {
            return Some(v.to_string());
        }
        if v.starts_with("localhost") || v.starts_with("127.0.0.1") {
            return Some(v.to_string());
        }
        // Validate domain format (reject pure numbers like "1.2.3", require alphabetical host chars)
        if v.contains('.') && !v.contains(' ') && !v.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            let host_part = v.split(['/', ':', '?']).next().unwrap_or(v);
            if host_part.contains('.') && host_part.chars().any(|c| c.is_ascii_alphabetic()) {
                return Some(v.to_string());
            }
        }
        None
    }

    // 1. Check Document elements (which in Chrome/Edge directly carry current page URL in ValuePattern)
    if let Ok(doc_cond) = uia.create_property_condition(
        uiautomation::types::UIProperty::ControlType,
        (uiautomation::controls::ControlType::Document as i32).into(),
        None,
    ) {
        if let Ok(docs) = root.find_all(uiautomation::types::TreeScope::Descendants, &doc_cond) {
            for doc in docs {
                if let Ok(val_pattern) = doc.get_pattern::<uiautomation::patterns::UIValuePattern>()
                {
                    if let Ok(val) = val_pattern.get_value() {
                        if let Some(url) = clean_url_candidate(&val) {
                            return Some(url);
                        }
                    }
                }
            }
        }
    }

    // 2. Check Edit elements (Address Bar / Omnibox)
    if let Ok(edit_cond) = uia.create_property_condition(
        uiautomation::types::UIProperty::ControlType,
        (uiautomation::controls::ControlType::Edit as i32).into(),
        None,
    ) {
        if let Ok(edits) = root.find_all(uiautomation::types::TreeScope::Descendants, &edit_cond) {
            for edit in edits {
                if let Ok(val_pattern) =
                    edit.get_pattern::<uiautomation::patterns::UIValuePattern>()
                {
                    if let Ok(val) = val_pattern.get_value() {
                        if let Some(url) = clean_url_candidate(&val) {
                            return Some(url);
                        }
                    }
                }
                if let Ok(legacy) =
                    edit.get_pattern::<uiautomation::patterns::UILegacyIAccessiblePattern>()
                {
                    if let Ok(val) = legacy.get_value() {
                        if let Some(url) = clean_url_candidate(&val) {
                            return Some(url);
                        }
                    }
                    if let Ok(name) = legacy.get_name() {
                        for part in name.split_whitespace() {
                            if let Some(url) = clean_url_candidate(part) {
                                return Some(url);
                            }
                        }
                    }
                }
                if let Ok(text_pattern) =
                    edit.get_pattern::<uiautomation::patterns::UITextPattern>()
                {
                    if let Ok(range) = text_pattern.get_document_range() {
                        if let Ok(text) = range.get_text(-1) {
                            if let Some(url) = clean_url_candidate(&text) {
                                return Some(url);
                            }
                        }
                    }
                }
            }
        }
    }

    None
}
