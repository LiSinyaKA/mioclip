//! The capture thread.
//!
//! Owns the COM apartment and the blocking clipboard tier, and is therefore
//! never the UI thread — see `docs/REQUIREMENTS.md` §8.2. It reads its settings
//! from atomics rather than being told about changes, so a toggle in the main
//! window never has to reach across a thread boundary to take effect.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use flyclip_core::hook::MouseHook;
use flyclip_core::hook::gesture::{Trigger, TriggerKind};
use flyclip_core::{Engine, Event, GestureDetector, PosLevel, Selection, win};

/// How often the loop wakes to look at the flags when no mouse event arrives.
///
/// Only sets the worst-case latency of a hotkey press and of a settings toggle.
/// Short enough not to be felt, long enough that an idle flyclip is idle.
const POLL: Duration = Duration::from_millis(40);

/// Settings the capture thread watches, shared with the UI thread.
#[derive(Debug, Default)]
pub struct Shared {
    /// Whether a mouse gesture pops the bar by itself.
    pub auto_trigger: AtomicBool,
    pub clipboard_fallback: AtomicBool,
    /// Whether holding the button still pops a paste-flavoured bar. Part of
    /// the auto family: it, too, requires `auto_trigger`.
    pub hold_trigger: AtomicBool,
    /// How long the button must be held still, in milliseconds.
    pub hold_ms: AtomicU32,
    /// Raised by the hotkey handler on the UI thread, cleared here.
    pub hotkey_requested: AtomicBool,
    /// The action bar's own window, published once it exists.
    ///
    /// The mouse hook is global: it sees the press that lands *on* the bar just
    /// as it sees every other one. Without knowing which window is ours, that
    /// press reads as "the user clicked somewhere else" and dismisses the bar
    /// out from under the click it was about to deliver.
    pub bar_hwnd: AtomicIsize,
}

impl Shared {
    pub fn new(
        auto_trigger: bool,
        clipboard_fallback: bool,
        hold_trigger: bool,
        hold_ms: u32,
    ) -> Arc<Self> {
        Arc::new(Self {
            auto_trigger: AtomicBool::new(auto_trigger),
            clipboard_fallback: AtomicBool::new(clipboard_fallback),
            hold_trigger: AtomicBool::new(hold_trigger),
            hold_ms: AtomicU32::new(hold_ms),
            hotkey_requested: AtomicBool::new(false),
            bar_hwnd: AtomicIsize::new(0),
        })
    }

    /// Publish the bar's window handle, once the event loop has created it.
    pub fn set_bar_hwnd(&self, hwnd: isize) {
        self.bar_hwnd.store(hwnd, Ordering::Release);
    }

    /// Ask for a one-off capture, whatever the auto-trigger setting says.
    pub fn request_hotkey_capture(&self) {
        self.hotkey_requested.store(true, Ordering::Release);
    }
}

/// What the capture thread hands to the UI thread.
pub enum Message {
    Show(Box<Selection>),
    Dismiss,
}

/// Start capturing. `sink` is called from this thread and is expected to hand
/// the message over to the event loop rather than act on it.
pub fn spawn(shared: Arc<Shared>, sink: fn(Message)) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("flyclip-capture".into())
        .spawn(move || run(&shared, sink))
        .map(|_| ())
}

fn run(shared: &Shared, sink: fn(Message)) {
    let mut engine = Engine::new();
    let mut clipboard_enabled = shared.clipboard_fallback.load(Ordering::Acquire);
    engine.set_clipboard_enabled(clipboard_enabled);

    let mut detector = GestureDetector::new(win::double_click_time_ms());

    let (_hook, events) = match MouseHook::start() {
        Ok(pair) => pair,
        Err(e) => {
            tracing::error!("could not install the mouse hook: {e}");
            return;
        }
    };

    // When the bar was last put on screen, on the hook's clock.
    //
    // A capture blocks this thread — up to a second when something else on the
    // desktop is sitting on the clipboard — and the user does not wait politely
    // through it. Every click they make meanwhile is queued behind us and would
    // otherwise dismiss the bar the instant it appears. A press that happened
    // *before* the bar existed cannot be a press that dismisses it, so the
    // comparison is against when the event happened, never when it arrived.
    let mut bar_shown_at: Option<u32> = None;

    loop {
        let wanted = shared.clipboard_fallback.load(Ordering::Acquire);
        if wanted != clipboard_enabled {
            clipboard_enabled = wanted;
            engine.set_clipboard_enabled(wanted);
            tracing::info!(enabled = wanted, "clipboard fallback toggled");
        }

        // Taken, not merely read: a second press while this one is being
        // serviced should not queue up a duplicate capture.
        if shared.hotkey_requested.swap(false, Ordering::AcqRel)
            && let Some(selection) = capture_at_cursor(&engine)
        {
            sink(Message::Show(Box::new(selection)));
        }

        // The long press lives on the poll clock: no mouse events arrive while
        // the button is held still, so the press can only be recognised here.
        if let Some(Event::Trigger(trigger)) = detector.tick(
            flyclip_core::win::tick_count(),
            shared.hold_ms.load(Ordering::Acquire),
        ) && trigger.kind == flyclip_core::hook::gesture::TriggerKind::Hold
        {
            // Part of the automatic family, like PopClip: no bar in passive
            // mode, and never when the user turned the hold off.
            if shared.auto_trigger.load(Ordering::Acquire)
                && shared.hold_trigger.load(Ordering::Acquire)
                && flyclip_core::win::selection_allowed()
                && let Some(selection) = hold_selection(&trigger)
            {
                bar_shown_at = Some(flyclip_core::win::tick_count());
                sink(Message::Show(Box::new(selection)));
            }
        }

        let raw = match events.recv_timeout(POLL) {
            Ok(raw) => raw,
            Err(RecvTimeoutError::Timeout) => continue,
            // The hook thread is gone; nothing more will ever arrive.
            Err(RecvTimeoutError::Disconnected) => break,
        };

        // Read before the detector consumes the event: the window under the
        // cursor is what says whether this press belongs to the bar.
        let on_bar = raw.hwnd != 0 && raw.hwnd == shared.bar_hwnd.load(Ordering::Acquire);

        let happened_at = raw.time_ms;

        match detector.on_event(raw) {
            // Still fed to the detector above — the press is real and its
            // bookkeeping matters — but a click on the bar must not close the
            // bar before the button has had it.
            Some(Event::Dismiss) if on_bar => {}
            Some(Event::Dismiss) => {
                if let Some(shown) = bar_shown_at
                    && stale(happened_at, shown)
                {
                    tracing::debug!(
                        age_ms = shown.wrapping_sub(happened_at),
                        "ignoring a click from before the bar existed"
                    );
                    continue;
                }
                bar_shown_at = None;
                sink(Message::Dismiss);
            }
            Some(Event::Trigger(trigger)) => {
                // Checked here rather than by not installing the hook: the
                // dismiss events above still matter in passive mode, and the
                // hook is what produces them.
                if !shared.auto_trigger.load(Ordering::Acquire) {
                    continue;
                }
                if !win::selection_allowed() {
                    continue;
                }
                let Some(selection) = engine.capture(&trigger, false) else {
                    continue;
                };

                // Measured from the mouse-up the hook stamped, not from when
                // this thread got around to it — this is the delay the user
                // actually feels, and the only number worth arguing about.
                tracing::debug!(
                    since_release_ms = win::tick_count().wrapping_sub(happened_at),
                    "capture finished"
                );
                // Stamped before the message is sent, so anything that happens
                // from here on is genuinely later than the bar.
                //
                // Deliberately *not* also checking whether the user clicked
                // during the capture. That test was here and had to go: on a
                // desktop where a capture takes a second, the user always
                // clicks — they click precisely because nothing has appeared
                // yet — and it threw away every selection that had been read
                // perfectly well. If they did start a new selection, the
                // trigger for it is right behind this one and its bar replaces
                // this one a moment later, which is the correct outcome anyway.
                bar_shown_at = Some(win::tick_count());
                sink(Message::Show(Box::new(selection)));
            }
            None => {}
        }
    }
}

/// Whether an event happened before the bar was shown.
///
/// Wrapping arithmetic: both values come from a `u32` millisecond counter that
/// rolls over about every 49.7 days, and a plain `<` would invert across it.
fn stale(happened_at: u32, bar_shown_at: u32) -> bool {
    (happened_at.wrapping_sub(bar_shown_at) as i32) < 0
}

/// The selection a long press stands for: whatever is on the clipboard.
///
/// There is no selected text to read — that is the point of the gesture — so
/// the actions offered are matched against the clipboard's contents and the
/// paste action is what the whole thing exists for. Never deferred: the text
/// is already on the clipboard, reading it again buys nothing.
fn hold_selection(trigger: &flyclip_core::hook::gesture::Trigger) -> Option<Selection> {
    let text = flyclip_core::capture::clipboard::read_text()?;
    if text.trim().is_empty() {
        return None;
    }

    let hwnd = flyclip_core::win::foreground_window();
    let process = hwnd
        .and_then(flyclip_core::win::process_name)
        .unwrap_or_default();

    Some(Selection {
        text,
        deferred: false,
        method: flyclip_core::CaptureMethod::Clipboard,
        pos_level: flyclip_core::PosLevel::MouseSingle,
        mouse_start: trigger.mouse_start,
        mouse_end: trigger.mouse_end,
        process,
        hwnd: hwnd.map(|h| h.0 as isize).unwrap_or(0),
        ..Selection::default()
    })
}

/// Capture whatever is selected right now, with no gesture behind it.
///
/// The synthetic trigger carries no cursor shapes and no clipboard sequence,
/// which would normally make the clipboard tier refuse. `triggered_by_user`
/// is what tells it to go ahead anyway: the user pressed a key to ask for this,
/// and that is stronger evidence of intent than any heuristic.
fn capture_at_cursor(engine: &Engine) -> Option<Selection> {
    let point = win::cursor_pos();
    let hwnd = win::foreground_window().map_or(0, |h| h.0 as isize);
    let trigger = Trigger {
        kind: TriggerKind::Drag,
        mouse_start: point,
        mouse_end: point,
        fallback_pos_level: PosLevel::MouseSingle,
        hwnd,
        down_cursor: 0,
        up_cursor: 0,
        clipboard_sequence: 0,
    };
    engine.capture(&trigger, true)
}

#[cfg(test)]
mod tests {
    use super::stale;

    #[test]
    fn a_click_before_the_bar_is_stale() {
        assert!(stale(1_000, 1_050));
    }

    #[test]
    fn a_click_after_the_bar_is_not() {
        assert!(!stale(1_050, 1_000));
        assert!(!stale(1_000, 1_000), "the same instant counts as after");
    }

    /// The counter rolls over about every 49.7 days. A plain `<` would decide
    /// that every event after the rollover predates a bar shown just before it,
    /// and the bar would stop dismissing until the machine rebooted.
    #[test]
    fn comparisons_survive_the_u32_rollover() {
        let before = u32::MAX - 10;
        let after = 10u32; // 20 ms later, across the wrap
        assert!(!stale(after, before), "later, despite the smaller number");
        assert!(stale(before, after), "and the reverse still reads as earlier");
    }
}
