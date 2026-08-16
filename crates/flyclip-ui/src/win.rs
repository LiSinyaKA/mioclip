//! Win32 window behaviour that GPUI does not expose.
//!
//! GPUI gives us the borderless, transparent, topmost popup declaratively, but
//! not "never take focus" — and that one is non-negotiable for an action bar.
//! Activating the bar would deselect the text in the source app, which is the
//! whole thing the bar exists to act on.
//!
//! It also has no notion of hiding a window without destroying it: closing a
//! GPUI window drops it from the app. The bar is created once and then shown
//! and hidden purely through Win32, which GPUI's Windows backend tolerates
//! because it tracks state through the ordinary window messages.
//!
//! So we reach through the raw window handle and drive the styles ourselves.
//! This layer has to exist regardless of UI toolkit.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY, DwmSetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST,
    IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

/// Extract the native handle from a GPUI window.
pub fn hwnd_of(window: &gpui::Window) -> Option<HWND> {
    // Explicit trait call: `Window` also has an inherent `window_handle()`
    // returning GPUI's own id-based handle, which would otherwise win method
    // resolution and mislead.
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return None;
    };
    match handle.as_raw() {
        RawWindowHandle::Win32(w) => Some(HWND(w.hwnd.get() as *mut _)),
        other => {
            tracing::error!("unexpected window handle variant on Windows: {other:?}");
            None
        }
    }
}

/// Mark a window as never taking focus.
///
/// * `WS_EX_NOACTIVATE` — clicking it does not activate it, and it stays out of
///   the activation order.
/// * `WS_EX_TOOLWINDOW` — keeps it out of Alt-Tab and the taskbar.
/// * `WS_EX_TOPMOST` — above ordinary windows, since it must overlay whatever
///   the user is reading.
///
/// Must be paired with a `MA_NOACTIVATE` response to `WM_MOUSEACTIVATE` for
/// clicks to be fully inert; that part still needs subclassing.
pub fn make_non_activating(hwnd: HWND) {
    let current = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let wanted = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0 as isize;
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, current | wanted) };
    suppress_border(hwnd);
    suppress_shadow(hwnd);
}

/// Stop DWM drawing its own non-client rendering around the window.
///
/// Windows 11 outlines every top-level window in a one-pixel system *border*
/// and lays a soft rectangular *shadow* behind it — a square frame around our
/// rounded bar, twice over. Disabling non-client rendering removes both in
/// one call; older Windows ignores the call harmlessly.
pub fn suppress_shadow(hwnd: HWND) {
    // DWMWA_NCRENDERING_POLICY = 1, DWMNCRP_DISABLED = 2.
    let policy: u32 = 2;
    // SAFETY: passes the attribute and a pointer to one u32 by value.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const u32 as *const _,
            size_of::<u32>() as u32,
        )
    };
}

/// Ask DWM not to draw its own border around the window.
///
/// Windows 11 outlines every top-level window in a one-pixel system frame —
/// a *square* frame, which reads as a stray rectangle around our rounded
/// pill. `DWMWA_COLOR_NONE` turns it off; older Windows ignores the call
/// harmlessly (the attribute does not exist there).
pub fn suppress_border(hwnd: HWND) {
    // `DWMWA_COLOR_NONE` as a plain COLORRF value: the windows crate only
    // ships the constant name, not the value, for this attribute.
    const COLOR_NONE: u32 = 0xFFFF_FFFE;
    let none = COLOR_NONE;
    // SAFETY: passes the attribute and a pointer to one COLORREF by value.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &none as *const u32 as *const _,
            size_of::<u32>() as u32,
        )
    };
}

/// Read back a window's extended styles, for verifying the above took effect.
pub fn ex_style(hwnd: HWND) -> WINDOW_EX_STYLE {
    WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32)
}

/// Show a window without giving it focus, and pin it above the rest.
pub fn show_without_activating(hwnd: HWND) {
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    // Re-asserted on every show: another topmost window appearing later would
    // otherwise sit above the bar.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

/// Hide a window at the Win32 level.
///
/// Deliberately not a GPUI close: that destroys the window and everything
/// attached to it. The bar lives once and is only ever hidden here.
pub fn hide_native(hwnd: HWND) {
    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
}

/// Park a window far outside any monitor.
///
/// Used between creation and the first real show, so the frame the toolkit
/// paints on creation is never visible.
pub fn park_offscreen(hwnd: HWND) {
    const FAR_AWAY: i32 = -32000;
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            FAR_AWAY,
            FAR_AWAY,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

/// What the system actually thinks of a window: where it is, whether it is on
/// screen, and which of the styles we care about are set.
///
/// For diagnosing the case where every call succeeded and nothing appeared.
pub fn describe(hwnd: HWND) -> ((i32, i32, i32, i32), bool, String) {
    let mut rect = windows::Win32::Foundation::RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();

    let ex = ex_style(hwnd);
    let mut styles = Vec::new();
    for (flag, name) in [
        (WS_EX_TOPMOST, "topmost"),
        (WS_EX_NOACTIVATE, "noactivate"),
        (WS_EX_TOOLWINDOW, "toolwindow"),
    ] {
        if ex.0 & flag.0 != 0 {
            styles.push(name);
        }
    }
    (
        (rect.left, rect.top, rect.right, rect.bottom),
        visible,
        styles.join("+"),
    )
}

/// Current foreground window as a comparable value.
pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}
