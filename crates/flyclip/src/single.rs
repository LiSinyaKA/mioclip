//! One flyclip at a time, plus IPC forwarding for URL Scheme invocations.
//!
//! Two parts that have to work together: a named mutex proves whether anyone
//! else is already running, and a hidden window gives that first instance a
//! way to hear about it. Starting flyclip twice should raise the window that
//! already exists or pass incoming `flyclip://` URLs via `WM_COPYDATA`.

use std::sync::OnceLock;

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowW, HWND_BROADCAST, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SendMessageW, WINDOW_EX_STYLE, WM_CLOSE, WM_COPYDATA, WM_ENDSESSION,
    WM_QUERYENDSESSION, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, PCWSTR, w};

/// Standard Win32 COPYDATASTRUCT layout for cross-process string passing.
#[repr(C)]
struct CopyData {
    dw_data: usize,
    cb_data: u32,
    lp_data: *mut std::ffi::c_void,
}

/// Session-scoped, not `Global\`: flyclip is a per-user tray app, and two users
/// signed in at once should each get their own.
const MUTEX_NAME: PCWSTR = w!(r"Local\flyclip-single-instance");
const WINDOW_CLASS: PCWSTR = w!("FlyclipBeacon");
const WINDOW_TITLE: &str = "flyclip-beacon-window";

/// A cross-process message id, the same number in every instance because it is
/// derived from a string the whole system agrees on.
fn raise_message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: a pure registration call against a static string.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("FlyclipRaiseMainWindow")) })
}

/// Held for the lifetime of the process. Dropping it releases the claim.
pub struct Claim(#[allow(dead_code)] windows::Win32::Foundation::HANDLE);

// SAFETY: a mutex HANDLE is process-wide and has no thread affinity. The only
// thing done with it is closing it at exit.
unsafe impl Send for Claim {}

/// Try to become *the* flyclip.
///
/// `None` means another instance already holds the claim; the caller should
/// [`raise_existing`] or forward arguments and exit.
pub fn claim() -> Option<Claim> {
    // SAFETY: creates or opens the named mutex; the handle is ours to close.
    let handle = unsafe { CreateMutexW(None, true, MUTEX_NAME) }.ok()?;
    // The handle is valid either way — what distinguishes the cases is whether
    // the object already existed, which is only readable from the last error.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return None;
    }
    Some(Claim(handle))
}

/// Forward incoming command line arguments (e.g. `flyclip://...`) to the running instance.
pub fn forward_to_existing(payload: &str) {
    let window_title = HSTRING::from(WINDOW_TITLE);
    let target = unsafe { FindWindowW(WINDOW_CLASS, PCWSTR(window_title.as_ptr())) };

    if let Ok(hwnd) = target
        && !hwnd.is_invalid()
    {
        let bytes = payload.as_bytes();
        let copy_data = CopyData {
            dw_data: 0x464C5943, // 'FLYC'
            cb_data: bytes.len() as u32,
            lp_data: bytes.as_ptr() as *mut _,
        };

        unsafe {
            SendMessageW(
                hwnd,
                WM_COPYDATA,
                Some(WPARAM(0)),
                Some(LPARAM(&copy_data as *const _ as isize)),
            );
        }
    } else {
        raise_existing();
    }
}

/// Ask the running instance to show its window.
pub fn raise_existing() {
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), raise_message(), WPARAM(0), LPARAM(0)) };
}

/// What to run, on the UI thread, when a second instance asks to be let in.
static ON_RAISE: OnceLock<fn()> = OnceLock::new();

/// A hidden top-level window that exists only to hear the raise message and WM_COPYDATA.
pub struct Beacon(#[allow(dead_code)] HWND);

impl Beacon {
    /// Create it. Must be called on the thread that runs the message loop.
    pub fn create(on_raise: fn()) -> anyhow::Result<Self> {
        let _ = ON_RAISE.set(on_raise);

        let instance = unsafe { GetModuleHandleW(None) }?;

        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        };
        unsafe { RegisterClassW(&class) };

        let window_title = HSTRING::from(WINDOW_TITLE);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                WINDOW_CLASS,
                PCWSTR(window_title.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }?;
        Ok(Self(hwnd))
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA {
        let cds = unsafe { &*(l.0 as *const CopyData) };
        if !cds.lp_data.is_null() && cds.cb_data > 0 {
            let slice = unsafe {
                std::slice::from_raw_parts(cds.lp_data as *const u8, cds.cb_data as usize)
            };
            if let Ok(text) = std::str::from_utf8(slice) {
                crate::protocol::handle_arg(text);
            }
        }
        if let Some(handler) = ON_RAISE.get() {
            (*handler)();
        }
        return LRESULT(1);
    }

    if msg == raise_message() {
        if let Some(handler) = ON_RAISE.get() {
            (*handler)();
        }
        return LRESULT(0);
    }

    if msg == WM_CLOSE {
        std::process::exit(0);
    }

    if msg == WM_QUERYENDSESSION {
        return LRESULT(1);
    }

    if msg == WM_ENDSESSION {
        if w.0 != 0 {
            std::process::exit(0);
        }
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

const _: () = {
    assert!(WS_EX_TOOLWINDOW.0 == WINDOW_EX_STYLE(0x0000_0080).0);
};
