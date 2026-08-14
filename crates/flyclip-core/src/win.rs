//! Thin Win32 helpers shared across capture paths.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use windows::Win32::Foundation::{CloseHandle, HWND, MAX_PATH};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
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
