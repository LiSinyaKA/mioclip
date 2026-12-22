//! Live diagnostic for the capture engine.
//!
//! Installs the real mouse hook, so it behaves exactly as mioclip will: select
//! text anywhere and the captured result is printed, including the anchor the
//! action bar would use. Failures print the focused element instead, which is
//! how you work out *why* a given app yields nothing.
//!
//!     cargo run -p mioclip-core --example spike

#[cfg(windows)]
mod win_main {
    use mioclip_core::hook::MouseHook;
    use mioclip_core::{Engine, Event, GestureDetector, PosLevel, win};
    use uiautomation::UIAutomation;

    pub(super) fn main() -> anyhow::Result<()> {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "mioclip_core=warn".into()),
            )
            .with_target(false)
            .init();

        let engine = Engine::new();
        let probe = UIAutomation::new().ok();
        let mut detector = GestureDetector::new(win::double_click_time_ms());

        // Held for the process lifetime; dropping it unhooks.
        let (_hook, events) = MouseHook::start()?;

        println!("mioclip spike — drag, double-click or shift-click to select text");
        println!(
            "double-click time: {} ms · Ctrl+C to quit\n",
            win::double_click_time_ms()
        );

        for raw in events {
            let Some(Event::Trigger(trigger)) = detector.on_event(raw) else {
                continue;
            };

            if !win::selection_allowed() {
                println!("· suppressed (full-screen or presentation mode)\n");
                continue;
            }

            match engine.capture(&trigger, false) {
                Some(s) => {
                    let preview: String = s.text.chars().take(60).collect();
                    let more = if s.text.chars().count() > 60 {
                        "…"
                    } else {
                        ""
                    };
                    println!(
                        "┌─ {:?} · {} · {} chars",
                        trigger.kind,
                        s.process,
                        s.text.chars().count()
                    );
                    println!("│  {preview}{more}");
                    println!("│  method={:?} pos={:?}", s.method, s.pos_level);
                    if s.pos_level == PosLevel::SelFull {
                        println!(
                            "│  rect ({},{})→({},{})",
                            s.start_top.x, s.start_top.y, s.end_bottom.x, s.end_bottom.y
                        );
                    }
                    match s.anchor(0) {
                        Some(a) => println!(
                            "└─ bar {:?} @ x={} clear of {}..{}\n",
                            a.place, a.x, a.avoid_top, a.avoid_bottom
                        ),
                        None => println!("└─ bar @ cursor\n"),
                    }
                }
                None => {
                    println!(
                        "┌─ {:?} · {} · NO TEXT",
                        trigger.kind,
                        win::foreground_window()
                            .and_then(win::process_name)
                            .unwrap_or_else(|| "<none>".into())
                    );
                    println!("└─ focus: {}\n", describe_focus(probe.as_ref()));
                }
            }
        }

        Ok(())
    }

    /// Describe the focused UIA element and whether it offers the patterns we need.
    ///
    /// This separates "UIA cannot see the element at all" from "element is visible
    /// but exposes no TextPattern", which point at completely different fixes.
    fn describe_focus(automation: Option<&UIAutomation>) -> String {
        let Some(automation) = automation else {
            return "<no UIA>".into();
        };
        let Ok(el) = automation.get_focused_element() else {
            return "<no focused element>".into();
        };

        let name: String = el.get_name().unwrap_or_default().chars().take(30).collect();
        let class = el.get_classname().unwrap_or_default();
        let control = el
            .get_control_type()
            .map(|c| format!("{c:?}"))
            .unwrap_or_else(|_| "?".into());
        let has_text = el
            .get_pattern::<uiautomation::patterns::UITextPattern>()
            .is_ok();

        format!("{control} class={class:?} name={name:?} TextPattern={has_text}")
    }
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    win_main::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("spike is a Windows-only diagnostic example.");
}
