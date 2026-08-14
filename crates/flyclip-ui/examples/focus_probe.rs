//! Does the action bar ever steal focus?
//!
//! The question that decides whether Slint is viable for flyclip: if the bar
//! activates, the source app's selection is gone and every action that depends
//! on it breaks.
//!
//! Mechanical rather than visual — the foreground window is sampled after every
//! show and hide, across several cycles, because the real usage pattern is
//! repeated showing rather than one long-lived window.
//!
//!     cargo run -p flyclip-ui --example focus_probe

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use flyclip_core::{Anchor, Place, Point};
use flyclip_ui::{Bar, win};
use windows::Win32::UI::WindowsAndMessaging::{WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST};

const STEP_MS: u64 = 250;

struct Probe {
    bar: RefCell<Bar>,
    baseline: isize,
    step: Cell<usize>,
    log: RefCell<Vec<(String, isize)>>,
}

impl Probe {
    fn sample(&self, what: &str) {
        self.log
            .borrow_mut()
            .push((what.to_string(), win::foreground()));
    }
}

fn main() -> anyhow::Result<()> {
    let cursor = flyclip_core::win::cursor_pos();

    // Deliberately awkward positions: one ordinary, one hard against the
    // bottom of the work area to exercise the edge flip, one far left.
    let anchors = [
        Anchor {
            point: cursor,
            place: Place::Below,
        },
        Anchor {
            point: Point::new(cursor.x, cursor.y + 4000),
            place: Place::Below,
        },
        Anchor {
            point: Point::new(cursor.x - 4000, cursor.y),
            place: Place::Above,
        },
    ];

    let probe = Rc::new(Probe {
        bar: RefCell::new(Bar::new()?),
        baseline: win::foreground(),
        step: Cell::new(0),
        log: RefCell::new(Vec::new()),
    });

    println!("baseline foreground: {:#x}", probe.baseline);
    println!("running {} show/hide cycles\n", anchors.len());

    let timer = slint::Timer::default();
    {
        let probe = probe.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(STEP_MS),
            move || {
                let step = probe.step.get();
                probe.step.set(step + 1);
                eprintln!("[tick {step}]");

                let cycle = step / 2;
                if cycle >= anchors.len() {
                    report(&probe);
                    let _ = slint::quit_event_loop();
                    return;
                }

                if step.is_multiple_of(2) {
                    match probe.bar.borrow_mut().show_at(anchors[cycle]) {
                        Ok(()) => eprintln!("  shown at cycle {cycle}"),
                        Err(e) => eprintln!("  show_at failed: {e}"),
                    }
                    probe.sample(&format!("after show #{}", cycle + 1));
                } else {
                    probe.bar.borrow().hide();
                    probe.sample(&format!("after hide #{}", cycle + 1));
                }
            },
        );
    }

    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn report(probe: &Probe) {
    let bar_hwnd = probe.bar.borrow().hwnd().map(|h| h.0 as isize).unwrap_or(0);

    println!("--- foreground window ---");
    println!("{:<18} {:#x}", "baseline", probe.baseline);
    let mut stolen = false;
    let mut drifted = false;
    for (what, fg) in probe.log.borrow().iter() {
        let note = if *fg == bar_hwnd && bar_hwnd != 0 {
            stolen = true;
            "  <-- THE BAR"
        } else if *fg != probe.baseline {
            drifted = true;
            "  <-- changed"
        } else {
            ""
        };
        println!("{what:<18} {fg:#x}{note}");
    }
    println!("{:<18} {:#x}", "the bar itself", bar_hwnd);

    println!("\n--- extended styles ---");
    match probe.bar.borrow().hwnd() {
        Some(h) => {
            let style = win::ex_style(h);
            for (name, bit) in [
                ("WS_EX_NOACTIVATE", WS_EX_NOACTIVATE),
                ("WS_EX_TOOLWINDOW", WS_EX_TOOLWINDOW),
                ("WS_EX_TOPMOST", WS_EX_TOPMOST),
            ] {
                println!(
                    "{name:<18} {}",
                    if style.0 & bit.0 != 0 { "set" } else { "MISSING" }
                );
            }
        }
        None => println!("no native window was ever created"),
    }

    println!("\n--- verdict ---");
    if stolen {
        println!("FAIL: the bar took focus at least once.");
        println!("Next: winit's `with_active(false)` via BackendBuilder's");
        println!("window-attributes hook, so the window is never activated at all.");
    } else if drifted {
        println!("INCONCLUSIVE: foreground moved, but never to the bar.");
        println!("Something else activated mid-probe; rerun without touching input.");
    } else {
        println!("OK: foreground never moved across any cycle.");
        println!("Slint is viable for the action bar.");
    }
}
