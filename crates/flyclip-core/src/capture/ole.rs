//! Reading the clipboard through OLE instead of the Win32 clipboard API.
//!
//! # Why a second way to read the clipboard exists
//!
//! `OpenClipboard` + `GetClipboardData` holds the global clipboard lock for the
//! whole read. If the source app put its data on the clipboard *for delayed
//! rendering* — a promise rather than the bytes — that fetch makes the app
//! render it, and the app is asked to do so while we are still holding the
//! lock. An app whose render handler calls `OpenClipboard` (which the
//! documentation forbids, and which plenty of apps do anyway) then blocks
//! against us until it gives up.
//!
//! Measured in Fork, a git client: every first fetch took ~980 ms, regardless
//! of the format asked for and regardless of whether four characters were
//! selected or forty-six. A constant that does not vary with the work is a
//! timeout, not the work.
//!
//! `OleGetClipboard` hands back an `IDataObject` and the transfer happens
//! through it, so the Win32 lock is not held across the render. Same data, no
//! standoff. This is the path WPF's `Clipboard.GetDataObject` takes, and the
//! reason other selection tools do not have this problem.
//!
//! # Why a thread
//!
//! OLE requires the calling thread to be in a single-threaded apartment. The
//! capture thread is already multi-threaded — `uiautomation` initialises it
//! that way — and a thread's apartment cannot be changed once chosen. A short
//! lived thread per read costs well under a millisecond, which is nothing
//! beside the second it saves, and it keeps the apartment question local.

use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_UNICODETEXT, OleGetClipboard, OleInitialize, OleUninitialize, ReleaseStgMedium,
};

/// How long to wait for the OLE read before giving up on it.
///
/// Generous: the whole point is to survive an app that is slow to render. Short
/// enough that a wedged app falls back to the Win32 path rather than hanging
/// the capture thread indefinitely.
const TIMEOUT: Duration = Duration::from_secs(3);

/// Read the clipboard as text without holding the Win32 clipboard lock.
///
/// `None` means the OLE path did not work — no text on the clipboard, OLE
/// unavailable, or the owner never answered. The caller should fall back.
pub fn read_text() -> Option<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("flyclip-ole-clipboard".into())
        .spawn(move || {
            // A failed send means the receiver timed out and moved on; the
            // result is simply dropped.
            let _ = tx.send(read_on_this_thread());
        })
        .ok()?;

    match rx.recv_timeout(TIMEOUT) {
        Ok(text) => text,
        Err(_) => {
            tracing::warn!("the OLE clipboard read did not return in time");
            None
        }
    }
}

/// The actual read. Must run on a thread of its own; see the module docs.
fn read_on_this_thread() -> Option<String> {
    // SAFETY: initialises OLE for this thread, which owns nothing else.
    if let Err(e) = unsafe { OleInitialize(None) } {
        tracing::debug!("OleInitialize failed: {e}");
        return None;
    }
    let text = with_ole();
    // SAFETY: balances the successful OleInitialize above.
    unsafe { OleUninitialize() };
    text
}

fn with_ole() -> Option<String> {
    // SAFETY: returns the clipboard's data object, or an error.
    let object: IDataObject = match unsafe { OleGetClipboard() } {
        Ok(object) => object,
        Err(e) => {
            tracing::debug!("OleGetClipboard failed: {e}");
            return None;
        }
    };

    let format = FORMATETC {
        cfFormat: CF_UNICODETEXT.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };

    // SAFETY: a well-formed FORMATETC asking for the one format and medium we
    // know how to read. This is the call that makes the owner render.
    let mut medium = match unsafe { object.GetData(&format) } {
        Ok(medium) => medium,
        Err(e) => {
            tracing::debug!("IDataObject::GetData failed: {e}");
            return None;
        }
    };

    // SAFETY: TYMED_HGLOBAL was the only medium requested, so the union holds
    // an HGLOBAL. Read before releasing.
    let text = unsafe { read_hglobal(medium.u.hGlobal) };

    // SAFETY: frees the medium exactly once, on every path.
    unsafe { ReleaseStgMedium(&mut medium) };
    text
}

/// Copy a NUL-terminated UTF-16 string out of a global memory block.
///
/// # Safety
///
/// `handle` must be an `HGLOBAL` holding NUL-terminated UTF-16, which is what
/// `CF_UNICODETEXT` on `TYMED_HGLOBAL` contractually is.
unsafe fn read_hglobal(handle: HGLOBAL) -> Option<String> {
    if handle.is_invalid() {
        return None;
    }
    let ptr = unsafe { GlobalLock(handle) } as *const u16;
    if ptr.is_null() {
        return None;
    }

    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });

    let _ = unsafe { GlobalUnlock(handle) };
    Some(text)
}
