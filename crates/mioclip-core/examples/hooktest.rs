//! Non-destructive check that the hook plumbing actually delivers events.
//!
//! Injects relative cursor movement and counts what arrives. Deliberately never
//! synthesises a button press, so running it cannot disturb what is on screen.
//!
//!     cargo run -p mioclip-core --example hooktest

#[cfg(windows)]
mod win_main {
    use std::time::Duration;

    use mioclip_core::hook::{MouseHook, callback_hits};
    use mioclip_core::{MouseEventKind, win};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
    };

    /// Nudge the cursor by a relative delta through the real input stream.
    ///
    /// `SendInput` rather than `SetCursorPos`: the latter repositions the cursor
    /// without necessarily passing through the low-level hook chain, which would
    /// make this test prove nothing.
    fn nudge(dx: i32, dy: i32) {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    }

    pub(super) fn main() -> anyhow::Result<()> {
        let origin = win::cursor_pos();
        println!(
            "installing WH_MOUSE_LL … (cursor at {},{})",
            origin.x, origin.y
        );

        let (_hook, events) = MouseHook::start()?;
        println!("hook installed, nudging cursor\n");

        for i in 0..12 {
            nudge(if i % 2 == 0 { 4 } else { -4 }, 0);
            std::thread::sleep(Duration::from_millis(25));
        }
        std::thread::sleep(Duration::from_millis(250));

        let (mut moves, mut others) = (0usize, 0usize);
        while let Ok(ev) = events.try_recv() {
            match ev.kind {
                MouseEventKind::Move => moves += 1,
                _ => others += 1,
            }
        }

        println!("callback ran {} time(s)", callback_hits());
        println!("received {moves} move event(s), {others} other event(s)");

        if callback_hits() == 0 {
            println!("\nFAIL: callback never ran — hook thread is not pumping messages.");
            std::process::exit(1);
        }
        if moves == 0 {
            println!("\nFAIL: callback ran but nothing reached the channel.");
            std::process::exit(1);
        }
        println!("\nOK: hook thread, message pump and channel are all live.");
        Ok(())
    }
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    win_main::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("hooktest is a Windows-only diagnostic example.");
}
