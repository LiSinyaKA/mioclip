//! Core types, events, and utility functions for the application frame.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use flyclip_core::Selection;
use flyclip_ext::CompiledAction;
use flyclip_ext::registry::ExtensionEntry;
use gpui::App;

use crate::capture::Message;
use crate::tray::Command;

/// The identity an extension is known by in settings: identifier when it has
/// one, display name otherwise.
pub fn entry_id(entry: &ExtensionEntry) -> String {
    entry
        .identifier
        .clone()
        .unwrap_or_else(|| entry.name.clone())
}

pub const SEPARATOR_ID_PREFIX: &str = "flyclip.separator.";

pub fn is_separator(entry: &ExtensionEntry) -> bool {
    entry_id(entry).starts_with("flyclip.separator")
}

/// Whether an entry is one of flyclip's own: built-ins carry no path, having
/// come from the embedded configs rather than a package on disk.
pub fn is_builtin(entry: &ExtensionEntry) -> bool {
    entry.path.as_os_str().is_empty() && !is_separator(entry)
}

/// One action on offer, plus where it came from.
pub struct Offer {
    pub action: CompiledAction,
    pub builtin: bool,
    pub is_separator: bool,
    pub custom_icon: Option<String>,
}

/// One button currently on the bar.
pub struct LiveButton {
    /// Index into `AppFrame::actions`. Stored explicitly because the visible
    /// buttons are a filtered view — using a button's own position to index
    /// the action list would fire the wrong one as soon as any action failed
    /// to match.
    pub action: usize,
    /// What this button acts on: narrowed by requirements, then by regex.
    pub text: String,
    pub full_text: String,
    /// The source process, for scripts that branch on the app.
    pub process: String,
    /// The text is not read yet; this button must fetch it before running.
    ///
    /// Carries the process because that is the only thing the fetch needs and
    /// the foreground window may well have changed by the time it happens.
    pub deferred: Option<String>,
    pub can_paste: bool,
    pub can_cut: bool,
}

/// What every other thread hands to this one.
pub enum Event {
    Show(Box<Selection>, bool),
    Dismiss,
    /// A tray menu choice.
    Command(Command),
    /// A second instance asked for the window.
    Raise,
    /// A request to install an extension via URL scheme.
    RequestInstall(crate::protocol::InstallRequest),
    /// The passive-mode hotkey was pressed.
    Hotkey,
    /// Ctrl+C in the debug console.
    Quit,
}

pub static MAIN_THREAD_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub static BAR_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Updates the bar HWND used by `post()` to wake up the Win32 message loop.
pub fn set_bar_hwnd(hwnd: isize) {
    BAR_HWND.store(hwnd, std::sync::atomic::Ordering::Release);
}

/// The one channel every thread posts to.
pub static EVENTS: OnceLock<async_channel::Sender<Event>> = OnceLock::new();

/// Post an event to the UI thread. Safe from any thread, and from window
/// procedures: `try_send` on an unbounded channel never blocks.
pub fn post(event: Event) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.try_send(event);
    }

    // Wake up GPUI's Win32 message pump immediately!
    // When the bar is hidden, the main UI thread sleeps in GetMessageW / MsgWaitForMultipleObjects;
    // posting a single WM_NULL wakes it up in 0.001ms instead of waiting for a 250ms timer.
    let hwnd = BAR_HWND.load(std::sync::atomic::Ordering::Acquire);
    if hwnd != 0 {
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(windows::Win32::Foundation::HWND(hwnd as *mut _)),
                windows::Win32::UI::WindowsAndMessaging::WM_NULL,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            )
        };
    } else {
        let tid = MAIN_THREAD_ID.load(std::sync::atomic::Ordering::Acquire);
        if tid != 0 {
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    tid,
                    windows::Win32::UI::WindowsAndMessaging::WM_NULL,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                )
            };
        }
    }
}

/// The capture thread's sink: plain `fn` because the capture crate refuses
/// closures at its boundary.
pub fn deliver(message: Message) {
    match message {
        Message::Show(selection, is_hotkey) => post(Event::Show(selection, is_hotkey)),
        Message::Dismiss => post(Event::Dismiss),
    }
}

/// What a second instance asks for. A plain `fn` so it can be handed to the
/// beacon window without capturing anything.
pub fn raise() {
    post(Event::Raise);
}

/// Wrap a frame method as a settings-window callback: upgrade the weak
/// handle, run the method, ignore a frame that is already gone.
pub fn reenter<T: 'static>(
    weak: gpui::WeakEntity<T>,
    method: impl Fn(&mut T, &mut gpui::Context<T>) + 'static,
) -> impl Fn(&mut App) + 'static {
    move |cx: &mut App| {
        let _ = weak.update(cx, |frame, cx| method(frame, cx));
    }
}

pub struct Job {
    pub actions: Arc<Vec<Offer>>,
    pub options: Arc<HashMap<String, String>>,
    pub index: usize,
    pub text: String,
    pub full_text: String,
    pub deferred: Option<String>,
    /// The source process, when known — passed through to scripts.
    pub process: String,
    pub can_paste: bool,
    pub can_cut: bool,
}
