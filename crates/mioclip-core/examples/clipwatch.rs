//! Does a selection tool touch the clipboard at all?
//!
//! The one question that decides how to read text out of an app that is opaque
//! to UI Automation. Every write to the clipboard bumps a system-wide counter,
//! and any process may read it, so "did that tool copy?" is answerable from
//! outside the tool — no guessing about its internals required.
//!
//!     cargo run -p mioclip-core --example clipwatch
//!
//! Leave it running, then make a selection in the app under test with the other
//! tool active.
//!
//! * A change appears → that tool provoked a copy, so the clipboard is not the
//!   obstacle and the delay we measure is avoidable.
//! * No change → it never touched the clipboard, so it reads the app some other
//!   way, and that is the path to build.

#[cfg(windows)]
mod win_main {
    use std::time::{Duration, Instant};

    use windows::Win32::System::DataExchange::{GetClipboardOwner, GetClipboardSequenceNumber};

    /// Dense enough that two writes a few milliseconds apart stay distinguishable,
    /// cheap enough to leave running.
    const POLL: Duration = Duration::from_millis(1);

    pub(super) fn main() {
        println!("Watching the clipboard. Ctrl+C to stop.\n");
        println!("Now make a selection in the app you are testing, with the other");
        println!("tool running. Watch whether anything appears below.\n");

        let started = Instant::now();
        // SAFETY: a counter read; no clipboard lock is taken and none is needed.
        let mut last = unsafe { GetClipboardSequenceNumber() };
        println!("[  0.000s] baseline sequence = {last}");

        let mut changes = 0u32;
        loop {
            // SAFETY: same counter read.
            let now = unsafe { GetClipboardSequenceNumber() };
            if now != last {
                changes += 1;
                println!(
                    "[{:>7.3}s] CHANGED  seq {last} -> {now}   set by: {}",
                    started.elapsed().as_secs_f64(),
                    owner(),
                );
                if changes == 1 {
                    println!("           ^ something copied. The clipboard IS involved.");
                }
                last = now;
            }
            std::thread::sleep(POLL);
        }
    }

    /// Which program set the clipboard, when it says.
    ///
    /// Sampled right after the change, while the winner is still the owner. A
    /// program that opened the clipboard with a null window is invisible here,
    /// which is legal and worth distinguishing from nobody having set it.
    fn owner() -> String {
        // SAFETY: returns the window that last set the clipboard, or null.
        match unsafe { GetClipboardOwner() } {
            Ok(hwnd) if !hwnd.is_invalid() => mioclip_core::win::process_name(hwnd)
                .unwrap_or_else(|| format!("hwnd {:?}", hwnd.0)),
            _ => "not saying (null owner window)".into(),
        }
    }
}

#[cfg(windows)]
fn main() {
    win_main::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("clipwatch is a Windows-only diagnostic example.");
}
