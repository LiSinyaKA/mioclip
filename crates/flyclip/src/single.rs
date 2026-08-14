//! One flyclip at a time.
//!
//! Two parts that have to work together: a named mutex proves whether anyone
//! else is already running, and a hidden window gives that first instance a
//! way to hear about it. Starting flyclip twice should raise the window that
//! already exists, not put a second icon in the tray.

use std::sync::OnceLock;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_BROADCAST, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, WINDOW_EX_STYLE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, PCWSTR, w};

/// Session-scoped, not `Global\`: flyclip is a per-user tray app, and two users
/// signed in at once should each get their own.
const MUTEX_NAME: PCWSTR = w!(r"Local\flyclip-single-instance");
const WINDOW_CLASS: PCWSTR = w!("FlyclipBeacon");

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
/// [`raise_existing`] and exit.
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

/// Ask the running instance to show its window.
///
/// Broadcast rather than addressed, because finding the other process's window
/// would mean guessing at a title. A registered message id is the supported way
/// to do this: no other application will have the same number.
pub fn raise_existing() {
    // SAFETY: posting a registered message with no pointer payload is safe to
    // broadcast; receivers that do not know the id ignore it.
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), raise_message(), WPARAM(0), LPARAM(0)) };
}

/// What to run, on the UI thread, when a second instance asks to be let in.
static ON_RAISE: OnceLock<fn()> = OnceLock::new();

/// A hidden top-level window that exists only to hear the raise message.
///
/// Top-level and not message-only: `HWND_MESSAGE` windows are excluded from
/// broadcasts, which is the one thing this window is for. `WS_EX_TOOLWINDOW`
/// and never being shown keep it out of the taskbar and Alt-Tab.
pub struct Beacon(#[allow(dead_code)] HWND);

impl Beacon {
    /// Create it. Must be called on the thread that runs the message loop —
    /// Slint's event loop pumps every window on its thread, this one included.
    pub fn create(on_raise: fn()) -> anyhow::Result<Self> {
        let _ = ON_RAISE.set(on_raise);

        // SAFETY: the module handle of the running executable.
        let instance = unsafe { GetModuleHandleW(None) }?;

        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        };
        // SAFETY: every pointer in the class outlives the call. Re-registering
        // the same class fails harmlessly, which is why the result is ignored.
        unsafe { RegisterClassW(&class) };

        // SAFETY: creating a window from a registered class with no parent.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                WINDOW_CLASS,
                PCWSTR(HSTRING::from("flyclip").as_ptr()),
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
    if msg == raise_message() {
        if let Some(handler) = ON_RAISE.get() {
            let handler = *handler;
            // Posted rather than called: this runs inside a window procedure,
            // and re-entering the UI from there is how event loops deadlock.
            let _ = slint::invoke_from_event_loop(handler);
        }
        return LRESULT(0);
    }
    // SAFETY: the default handler for a window we own.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

const _: () = {
    // WS_EX_TOOLWINDOW must survive the cast the API signature asks for.
    assert!(WS_EX_TOOLWINDOW.0 == WINDOW_EX_STYLE(0x0000_0080).0);
};
