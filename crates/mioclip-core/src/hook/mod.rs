//! Global low-level mouse hook and the gesture recognition it feeds.
//!
//! Ported from selection-hook's `MouseKeyboardHookThreadProc` and
//! `MouseHookCallback` (`src/windows/selection_hook.cc`), MIT, (c) 2025 0xfullex.
//! See the NOTICE file at the repository root.

pub mod gesture;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSORINFO, CallNextHookEx, GA_ROOT, GetAncestor, GetCursorInfo, GetForegroundWindow,
    GetMessageW, GetWindowRect, HC_ACTION, MSG, MSLLHOOKSTRUCT, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_USER,
    WM_XBUTTONDOWN, WindowFromPoint,
};

use crate::types::{Point, Rect};
use gesture::{MouseEventKind, RawMouseEvent};

/// Queue depth, matching the original's mouse queue.
///
/// The channel is bounded and events are dropped once it fills, on purpose: a
/// backed-up consumer must never stall the hook callback, because Windows
/// silently unhooks anything that overruns `LowLevelHooksTimeout` (300 ms).
pub const QUEUE_SIZE: usize = 512;

/// The hook callback is a bare `extern "system" fn` with nowhere to keep state,
/// so the sender lives here. Set once per process — mioclip runs a single hook
/// for its whole lifetime, and `OnceLock` makes that structural rather than a
/// convention someone has to remember.
static SENDER: OnceLock<SyncSender<RawMouseEvent>> = OnceLock::new();

/// Tracks left-button hold state inside the hook so idle WM_MOUSEMOVE events
/// never allocate or run Win32 queries/channel sends.
static LEFT_DOWN: AtomicBool = AtomicBool::new(false);
static DOWN_X: AtomicI32 = AtomicI32::new(0);
static DOWN_Y: AtomicI32 = AtomicI32::new(0);
static DRAG_EXCEEDED: AtomicBool = AtomicBool::new(false);
static DRAG_SAW_IBEAM: AtomicBool = AtomicBool::new(false);
static LAST_CURSOR_SAMPLE_MS: AtomicU32 = AtomicU32::new(0);

pub fn callback_hits() -> usize {
    CALLBACK_HITS.load(Ordering::Relaxed)
}

/// Times the callback has run. Diagnostic only, but it is the one number that
/// separates "the hook never fires" from "it fires and we drop the events".
static CALLBACK_HITS: AtomicUsize = AtomicUsize::new(0);

pub struct MouseHook {
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
}

impl MouseHook {
    /// Install the hook on a dedicated thread and return the event stream.
    ///
    /// Fails if called twice: the callback can only route to one receiver.
    pub fn start() -> anyhow::Result<(Self, Receiver<RawMouseEvent>)> {
        let (tx, rx) = sync_channel(QUEUE_SIZE);
        SENDER
            .set(tx)
            .map_err(|_| anyhow::anyhow!("mouse hook already installed in this process"))?;

        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("mioclip-mouse-hook".into())
            .stack_size(256 * 1024)
            .spawn(move || hook_thread(ready_tx))?;

        // The thread id is only knowable from inside the thread, and shutdown
        // needs it, so wait for the thread to report itself installed.
        let thread_id = ready_rx
            .recv()
            .map_err(|_| anyhow::anyhow!("mouse hook thread died during startup"))??;

        Ok((
            Self {
                thread_id,
                handle: Some(handle),
            },
            rx,
        ))
    }

    /// Wake the capture consumer thread immediately (e.g. for hotkey or settings updates).
    pub fn wake() {
        if let Some(tx) = SENDER.get() {
            let _ = tx.try_send(RawMouseEvent::wake());
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        // The hook thread is parked in GetMessage; posting to it is the only
        // way to wake it, and unhooking must happen on the thread that hooked.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_USER, WPARAM(0), LPARAM(0)) };
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn hook_thread(ready: std::sync::mpsc::Sender<anyhow::Result<u32>>) {
    let hook = match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) } {
        Ok(h) => h,
        Err(e) => {
            let _ = ready.send(Err(anyhow::anyhow!("SetWindowsHookEx(WH_MOUSE_LL): {e}")));
            return;
        }
    };

    if ready.send(Ok(unsafe { GetCurrentThreadId() })).is_err() {
        let _ = unsafe { UnhookWindowsHookEx(hook) };
        return;
    }

    // A low-level hook only delivers events while its owning thread pumps
    // messages, so this loop is load-bearing, not boilerplate.
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        if msg.message == WM_USER {
            break;
        }
    }

    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        CALLBACK_HITS.fetch_add(1, Ordering::Relaxed);
    }

    if code == HC_ACTION as i32
        && let Some(tx) = SENDER.get()
    {
        // SAFETY: for HC_ACTION the hook contract guarantees lparam points at an
        // MSLLHOOKSTRUCT that stays valid for the duration of this call.
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };

        if let Some(ev) = snapshot(wparam.0 as u32, info) {
            // Non-blocking by design; see QUEUE_SIZE.
            let _ = tx.try_send(ev);
        }
    }

    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Capture everything the gesture layer will need, right now.
///
/// Nothing here may be deferred to the consumer: by the time the queue drains,
/// the modifier keys, the cursor shape and the window rect have all moved on.
fn snapshot(message: u32, info: &MSLLHOOKSTRUCT) -> Option<RawMouseEvent> {
    let mut saw_ibeam = false;
    let kind = match message {
        WM_LBUTTONDOWN => {
            DOWN_X.store(info.pt.x, Ordering::Relaxed);
            DOWN_Y.store(info.pt.y, Ordering::Relaxed);
            DRAG_EXCEEDED.store(false, Ordering::Relaxed);
            DRAG_SAW_IBEAM.store(false, Ordering::Relaxed);
            LAST_CURSOR_SAMPLE_MS.store(info.time, Ordering::Relaxed);
            LEFT_DOWN.store(true, Ordering::Relaxed);
            MouseEventKind::LeftDown
        }
        WM_LBUTTONUP => {
            LEFT_DOWN.store(false, Ordering::Relaxed);
            DRAG_EXCEEDED.store(false, Ordering::Relaxed);
            saw_ibeam = DRAG_SAW_IBEAM.swap(false, Ordering::Relaxed);
            MouseEventKind::LeftUp
        }
        WM_MOUSEMOVE => {
            if !LEFT_DOWN.load(Ordering::Relaxed) {
                return None;
            }
            if !DRAG_SAW_IBEAM.load(Ordering::Relaxed) {
                let last_sample = LAST_CURSOR_SAMPLE_MS.load(Ordering::Relaxed);
                if info.time.wrapping_sub(last_sample) >= 20 {
                    LAST_CURSOR_SAMPLE_MS.store(info.time, Ordering::Relaxed);
                    if crate::win::is_cursor_ibeam(current_cursor()) {
                        DRAG_SAW_IBEAM.store(true, Ordering::Relaxed);
                    }
                }
            }
            if DRAG_EXCEEDED.load(Ordering::Relaxed) {
                return None;
            }
            let dx = i64::from(info.pt.x - DOWN_X.load(Ordering::Relaxed));
            let dy = i64::from(info.pt.y - DOWN_Y.load(Ordering::Relaxed));
            // Only forward Move once drag exceeds the 8px hold cancellation threshold.
            if dx * dx + dy * dy < 64 {
                return None;
            }
            DRAG_EXCEEDED.store(true, Ordering::Relaxed);
            MouseEventKind::Move
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            LEFT_DOWN.store(false, Ordering::Relaxed);
            DRAG_EXCEEDED.store(false, Ordering::Relaxed);
            DRAG_SAW_IBEAM.store(false, Ordering::Relaxed);
            MouseEventKind::Wheel
        }
        WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
            LEFT_DOWN.store(false, Ordering::Relaxed);
            DRAG_EXCEEDED.store(false, Ordering::Relaxed);
            DRAG_SAW_IBEAM.store(false, Ordering::Relaxed);
            MouseEventKind::OtherDown
        }
        _ => return None,
    };

    // Mouse-move fires constantly and none of the queries below mean anything
    // for it; restricting them to the left button keeps the hot path cheap.
    let is_left_button = matches!(kind, MouseEventKind::LeftDown | MouseEventKind::LeftUp);

    let (cursor, hwnd, root_hwnd, window_rect, foreground_hwnd, foreground_rect) = if is_left_button
    {
        let cursor = current_cursor();
        if kind == MouseEventKind::LeftDown && crate::win::is_cursor_ibeam(cursor) {
            DRAG_SAW_IBEAM.store(true, Ordering::Relaxed);
        }

        let fg = unsafe { GetForegroundWindow() };
        let mut fg_rect = RECT::default();
        let (foreground_hwnd, foreground_rect) =
            if !fg.is_invalid() && unsafe { GetWindowRect(fg, &mut fg_rect) }.is_ok() {
                (
                    fg.0 as isize,
                    Rect {
                        left: fg_rect.left,
                        top: fg_rect.top,
                        right: fg_rect.right,
                        bottom: fg_rect.bottom,
                    },
                )
            } else {
                (0, Rect::default())
            };

        // WindowFromPoint sees floating tool windows that GetForegroundWindow
        // misses, so it goes first.
        let mut hwnd = unsafe { WindowFromPoint(info.pt) };
        if hwnd.is_invalid() {
            hwnd = fg;
        }

        let mut rect = RECT::default();
        let window_rect = if !hwnd.is_invalid() && unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
        {
            Rect {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            }
        } else {
            // A window we cannot measure is one we cannot vouch for; report
            // no window so the same-window guard rejects the gesture.
            hwnd = HWND::default();
            Rect::default()
        };

        let root_hwnd = if !hwnd.is_invalid() && !hwnd.0.is_null() {
            let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
            if root.is_invalid() || root.0.is_null() {
                hwnd.0 as isize
            } else {
                root.0 as isize
            }
        } else {
            0
        };

        (
            cursor,
            hwnd.0 as isize,
            root_hwnd,
            window_rect,
            foreground_hwnd,
            foreground_rect,
        )
    } else {
        (0, 0, 0, Rect::default(), 0, Rect::default())
    };

    Some(RawMouseEvent {
        kind,
        point: Point::new(info.pt.x, info.pt.y),
        // From the hook struct, not GetTickCount() at drain time. Both count ms
        // since boot, but only this one reflects when the event really happened.
        time_ms: info.time,
        shift: is_left_button && key_down(VK_SHIFT.0),
        ctrl: is_left_button && key_down(VK_CONTROL.0),
        alt: is_left_button && key_down(VK_MENU.0),
        hwnd,
        root_hwnd,
        window_rect,
        foreground_hwnd,
        foreground_rect,
        cursor,
        saw_ibeam,
        clipboard_sequence: if kind == MouseEventKind::LeftUp {
            unsafe { GetClipboardSequenceNumber() }
        } else {
            0
        },
    })
}

fn current_cursor() -> isize {
    let mut ci = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetCursorInfo(&mut ci) }
        .map(|()| ci.hCursor.0 as isize)
        .unwrap_or(0)
}

fn key_down(vk: u16) -> bool {
    (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
}
