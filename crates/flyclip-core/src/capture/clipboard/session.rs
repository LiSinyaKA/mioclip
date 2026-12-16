use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetOpenClipboardWindow, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_TEXT, CF_UNICODETEXT};

use super::{OPEN_ATTEMPTS, OPEN_RETRY_MS, OPEN_SPIN_ATTEMPTS, sleep_ms};

/// Holds the clipboard open for as long as it lives.
///
/// The clipboard is a global lock; leaving it open blocks every other app on
/// the desktop, so this exists to make the close unmissable.
pub(super) struct ClipboardSession;

impl ClipboardSession {
    /// Take the clipboard, waiting for whoever has it.
    ///
    /// The retry is the whole point. Without it a single unlucky moment — the
    /// app we just told to copy still holding its own write open, or a
    /// clipboard manager reading what it wrote — makes a restore fail, and a
    /// failed restore leaves the user with an *empty* clipboard, because
    /// [`ClipboardBackup::capture`] emptied it on the way in. That is the one
    /// outcome this module exists to prevent.
    pub(super) fn open() -> Option<Self> {
        Self::open_with(OPEN_ATTEMPTS)
    }

    pub(super) fn open_with(attempts: u32) -> Option<Self> {
        let started = std::time::Instant::now();
        // Sampled on the first failure, while whoever it is still has it. Asking
        // afterwards is useless — by then the holder is us.
        let mut blocked_by: Option<String> = None;

        for attempt in 0..attempts {
            // SAFETY: opens the clipboard for this thread; the RAII guard below
            // is what closes it.
            if unsafe { OpenClipboard(None) }.is_ok() {
                if let Some(holder) = &blocked_by {
                    tracing::debug!(
                        attempt,
                        waited_ms = started.elapsed().as_millis() as u64,
                        %holder,
                        "clipboard was busy, got it on a retry"
                    );
                }
                return Some(Self);
            }
            if blocked_by.is_none() {
                blocked_by = Some(holder_name());
            }
            if attempt < OPEN_SPIN_ATTEMPTS {
                // Hands the rest of this timeslice to whoever holds it, which
                // is exactly who we are waiting for.
                std::thread::yield_now();
            } else {
                // Jitter: 1, 2 or 3 ms, cycling. Enough to drift out of phase
                // with anything polling on a fixed timer of its own.
                sleep_ms(OPEN_RETRY_MS + (attempt as u64 % 3) - 1);
            }
        }
        tracing::debug!(
            waited_ms = started.elapsed().as_millis() as u64,
            holder = %blocked_by.unwrap_or_else(holder_name),
            "gave up waiting for the clipboard"
        );
        None
    }
}

/// The window currently holding the clipboard open, if any.
///
/// A bare handle, because this is cheap enough to ask on every failed attempt
/// whereas resolving the process behind it is not. `None` covers both "nobody
/// has it" and "whoever has it opened the clipboard with a null window", which
/// is legal and which this module itself does.
pub(crate) fn holder_window() -> Option<windows::Win32::Foundation::HWND> {
    // SAFETY: returns the window holding the clipboard, or null.
    match unsafe { GetOpenClipboardWindow() } {
        Ok(hwnd) if !hwnd.is_invalid() => Some(hwnd),
        _ => None,
    }
}

/// Who currently owns the clipboard, for diagnostics.
///
/// Worth the extra call: "the clipboard is busy" is not actionable, whereas
/// naming the program holding it points straight at the culprit — usually a
/// clipboard manager the user forgot was running.
pub(crate) fn holder_name() -> String {
    match holder_window() {
        Some(hwnd) => {
            crate::win::process_name(hwnd).unwrap_or_else(|| format!("hwnd {:?}", hwnd.0))
        }
        None => "unknown".into(),
    }
}

/// Whether the advice below has already been given this session.
static WARNED_ABOUT_HOLDER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// A wait long enough to be a policy rather than bad luck, in milliseconds.
const SLOW_HOLD_MS: u64 = 300;

/// Say, once, when another program's clipboard handling is what makes a
/// selection slow.
///
/// Narrower than it looks. The usual cause of a one-second read is the
/// delayed-rendering standoff described on [`coax_owner_to_render`], which is
/// ours to avoid and no longer worth complaining about. What is left is a
/// program that gets to the clipboard before we do and keeps it for the whole
/// of its own read: we cannot render around that, because the owner's callback
/// is blocked on *their* lock, not on anything we hold.
///
/// Once per session, because it is advice and not an event: repeating it on
/// every selection would bury the log it exists to explain.
pub(crate) fn note_slow_holder(waited_ms: u64, holder: &str) {
    if waited_ms < SLOW_HOLD_MS || holder == "unknown" {
        return;
    }
    if WARNED_ABOUT_HOLDER.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    tracing::warn!(
        waited_ms,
        holder,
        "{holder} took the clipboard first and kept it for {waited_ms} ms. Actions in apps \
         that have no accessible text will take about that long to run until its clipboard \
         sharing or history feature is turned off — while it holds the lock, the app that \
         owns the text cannot hand it over."
    );
}

impl Drop for ClipboardSession {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

/// Read the clipboard as text, preferring Unicode and falling back to ANSI.
pub fn read_text() -> Option<String> {
    let _session = ClipboardSession::open()?;
    read_text_locked()
}

/// The same, for a caller that already holds the clipboard.
///
/// Split out because `OpenClipboard` is not documented as re-entrant, and the
/// RAII guard would close the caller's session on the way out.
///
/// ## Why this is timed
///
/// `GetClipboardData` is not a memory read. If the owning app put the format on
/// the clipboard *for delayed rendering* — a promise rather than the data — this
/// call sends `WM_RENDERFORMAT` to that app and blocks until it answers, with
/// the clipboard held open the whole time. Some apps answer by calling
/// `OpenClipboard`, which the documentation forbids and which then blocks
/// against the very lock we are holding; they retry for about a second, give
/// up, and answer anyway.
///
/// `super::ole` sidesteps that entirely and is tried first. This is the
/// fallback, so the timing stays: if it is ever slow, this says so.
pub(super) fn read_text_locked() -> Option<String> {
    let started = std::time::Instant::now();
    let text = read_text_inner();
    let elapsed = started.elapsed().as_millis() as u64;
    if elapsed > 50 {
        tracing::warn!(
            took_ms = elapsed,
            "the app took this long to hand over the copied text (delayed rendering)"
        );
    }
    text
}

fn read_text_inner() -> Option<String> {
    // Unicode first, ANSI only if it is absent. Which of the two is asked for
    // makes no difference to the cost: against an app that renders on demand,
    // whichever is requested *first* pays for the render and the other is then
    // free. Measured while this was still the primary path — CF_TEXT first cost
    // 982 ms and CF_UNICODETEXT 0 ms, and swapping the order swapped the
    // numbers exactly.
    if let Ok(handle) = unsafe { GetClipboardData(CF_UNICODETEXT.0 as u32) } {
        let hglobal = HGLOBAL(handle.0);
        let ptr = unsafe { GlobalLock(hglobal) } as *const u16;
        if !ptr.is_null() {
            // SAFETY: CF_UNICODETEXT is contractually NUL-terminated UTF-16.
            let mut len = 0usize;
            while unsafe { *ptr.add(len) } != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
            let _ = unsafe { GlobalUnlock(hglobal) };
            return Some(text);
        }
    }

    let handle = unsafe { GetClipboardData(CF_TEXT.0 as u32) }.ok()?;
    let hglobal = HGLOBAL(handle.0);
    let ptr = unsafe { GlobalLock(hglobal) } as *const u8;
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let wide_len = unsafe { MultiByteToWideChar(CP_ACP, Default::default(), bytes, None) };
    let text = if wide_len > 0 {
        let mut buf = vec![0u16; wide_len as usize];
        unsafe { MultiByteToWideChar(CP_ACP, Default::default(), bytes, Some(&mut buf)) };
        Some(String::from_utf16_lossy(&buf))
    } else {
        None
    };
    let _ = unsafe { GlobalUnlock(hglobal) };
    text
}

/// Put plain text on the clipboard.
///
/// Writes only `CF_UNICODETEXT`; Windows synthesises the ANSI and OEM variants
/// from it, which is why those are on the skip list when backing up.
pub fn write_text(text: &str) -> bool {
    let Some(_session) = ClipboardSession::open() else {
        return false;
    };
    let _ = unsafe { EmptyClipboard() };

    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(hglobal) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) }) else {
        return false;
    };
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        let _ = unsafe { GlobalFree(Some(hglobal)) };
        return false;
    }
    // SAFETY: just allocated for exactly this many UTF-16 units.
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr as *mut u16, wide.len());
        let _ = GlobalUnlock(hglobal);
    }

    // The system takes ownership on success, so the handle is only ours to free
    // when the call fails.
    if unsafe { SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hglobal.0))) }.is_err() {
        let _ = unsafe { GlobalFree(Some(hglobal)) };
        return false;
    }
    true
}
