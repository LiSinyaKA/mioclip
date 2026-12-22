//! How long does this desktop hold the clipboard?
//!
//! The capture chain's slow path is not the copying — it is getting the
//! clipboard *back* afterwards to read what the app wrote. `OpenClipboard`
//! takes a single global lock, and any program watching the clipboard grabs
//! that lock the moment anything changes. If one of them holds it for a second,
//! every selection in an app without UI Automation support is a second late,
//! and no amount of tuning inside mioclip changes that.
//!
//! This measures it directly: change the clipboard, then race to get it back,
//! and name whoever got there first. No text selection or particular app
//! required — the pathology, if there is one, is a property of the machine.
//!
//!     cargo run -p mioclip-core --example clipprobe

#[cfg(windows)]
mod win_main {
    use std::time::{Duration, Instant};

    use mioclip_core::capture::clipboard::write_text;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetOpenClipboardWindow, OpenClipboard,
    };

    const ROUNDS: usize = 10;
    /// Long enough to expose a pathological holder without hanging the probe.
    const GIVE_UP: Duration = Duration::from_secs(5);
    /// How long the real capture path takes to come back for the clipboard after
    /// the app has written it: a couple of sequence-number polls plus the settle.
    ///
    /// Measured with this gap, not without it. Watchers are woken by a posted
    /// message, so racing them the instant the write completes wins every time and
    /// proves nothing — the real path arrives late enough for them to be holding it
    /// already, and that is the moment worth timing.
    const REAL_PATH_GAP: Duration = Duration::from_millis(14);

    struct Round {
        waited: Duration,
        holder: Option<String>,
    }

    pub(super) fn main() {
        println!("mioclip clipboard probe\n");
        println!("Changing the clipboard {ROUNDS} times and timing how long it takes");
        println!("to get it back each time.\n");
        println!("Your clipboard will be overwritten with a marker string.\n");

        let mut rounds = Vec::new();
        for round in 0..ROUNDS {
            // The change is what wakes every clipboard watcher on the desktop; the
            // race starts the instant we let go.
            if !write_text(&format!("mioclip clipboard probe {round}")) {
                println!("round {round}: could not write to the clipboard at all");
                continue;
            }
            std::thread::sleep(REAL_PATH_GAP);
            rounds.push(reacquire());
            // Let things settle, so each round measures one wake-up rather than the
            // tail of the last.
            std::thread::sleep(Duration::from_millis(300));
        }

        report(&rounds);
        check_ole();
    }

    /// Verify the OLE read path against known content.
    ///
    /// It is the path the capture chain now prefers, and a silent failure there
    /// would just look like the old slowness coming back.
    fn check_ole() {
        println!(
            "
--- OLE read path ---"
        );
        let marker = "mioclip OLE check 中文 42";
        if !write_text(marker) {
            println!("  could not set the clipboard; skipping");
            return;
        }
        let started = Instant::now();
        match mioclip_core::capture::ole::read_text() {
            Some(text) if text == marker => {
                println!(
                    "  ok, {} ms, round-tripped exactly",
                    started.elapsed().as_millis()
                );
            }
            Some(text) => println!("  MISMATCH: wrote {marker:?}, read {text:?}"),
            None => println!("  FAILED: the OLE path returned nothing"),
        }
    }

    /// Take the clipboard back, timing it and noting who was in the way.
    fn reacquire() -> Round {
        let started = Instant::now();
        let mut holder = None;

        while started.elapsed() < GIVE_UP {
            // SAFETY: opens the clipboard for this thread; closed immediately below.
            if unsafe { OpenClipboard(None) }.is_ok() {
                // SAFETY: we hold it.
                let _ = unsafe { CloseClipboard() };
                return Round {
                    waited: started.elapsed(),
                    holder,
                };
            }
            if holder.is_none() {
                holder = current_holder();
            }
            std::thread::yield_now();
        }

        Round {
            waited: started.elapsed(),
            holder,
        }
    }

    fn current_holder() -> Option<String> {
        // SAFETY: returns the window holding the clipboard, or null.
        let hwnd: HWND = unsafe { GetOpenClipboardWindow() }.ok()?;
        if hwnd.is_invalid() {
            return None;
        }
        mioclip_core::win::process_name(hwnd)
    }

    fn report(rounds: &[Round]) {
        if rounds.is_empty() {
            println!("no measurements taken");
            return;
        }

        let mut waits: Vec<u128> = rounds.iter().map(|r| r.waited.as_millis()).collect();
        waits.sort_unstable();
        let worst = *waits.last().expect("non-empty");
        let median = waits[waits.len() / 2];

        println!("--- results ---");
        for (i, round) in rounds.iter().enumerate() {
            let holder = round.holder.as_deref().unwrap_or("-");
            println!(
                "  round {i:>2}  {:>5} ms   {holder}",
                round.waited.as_millis()
            );
        }
        println!("\n  median {median} ms, worst {worst} ms");

        println!("\n--- what this means ---");
        if worst < 20 {
            println!("  Nothing is fighting for the clipboard. If a selection is still");
            println!("  slow, the delay is somewhere else and this is not the cause.");
        } else if worst < 200 {
            println!("  Something is watching the clipboard but letting go promptly.");
            println!("  Noticeable, not the difference between instant and a second.");
        } else {
            let culprits: Vec<&str> = {
                let mut seen: Vec<&str> =
                    rounds.iter().filter_map(|r| r.holder.as_deref()).collect();
                seen.sort_unstable();
                seen.dedup();
                seen
            };
            println!("  A program on this desktop is holding the clipboard for a long");
            println!("  time after every change. Every capture that has to fall back to");
            println!("  copying waits exactly this long, and no change inside mioclip");
            println!("  can avoid it — the lock is global and exclusive.");
            if culprits.is_empty() {
                println!("\n  The holder could not be identified: it takes the clipboard");
                println!("  without an owning window, which service processes do.");
                println!("  The usual suspect is Windows' own clipboard history.");
            } else {
                println!("\n  Holding it: {}", culprits.join(", "));
            }
            println!("\n  Worth trying, in order:");
            println!("    1. Settings > System > Clipboard > Clipboard history: off");
            println!("    2. Quit any clipboard manager, remote-desktop or sync tool");
            println!("    3. Re-run this probe to confirm the number came down");
        }
    }
}

#[cfg(windows)]
fn main() {
    win_main::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("clipprobe is a Windows-only diagnostic example.");
}
