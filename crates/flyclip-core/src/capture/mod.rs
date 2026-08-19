//! Selection capture: strategies plus the fallback chain that sequences them.

pub mod clipboard;
pub mod ole;
pub mod text;
pub mod uia;

use crate::hook::gesture::Trigger;
use crate::types::{CaptureMethod, Point, PosLevel, Selection};
use crate::win;

/// Runs capture strategies in order of decreasing fidelity.
///
/// Apartment-bound (it owns a COM object) and the clipboard tier blocks for up
/// to half a second, so this belongs on a dedicated capture thread — never the
/// UI thread.
pub struct Engine {
    uia: Option<uia::UiaCapture>,
    clipboard: clipboard::ClipboardTier,
    clipboard_enabled: bool,
}

impl Engine {
    pub fn new() -> Self {
        // Before anything needs it: the first clipboard read is as much a race
        // as every one after it, and should not also be paying to start a
        // thread. See `ole`.
        ole::warm_up();

        let uia = match uia::UiaCapture::new() {
            Ok(u) => Some(u),
            Err(e) => {
                // Not fatal: the clipboard tier still works, we just lose
                // geometry and have to anchor off the mouse.
                tracing::warn!("UIA unavailable, degrading to clipboard capture: {e}");
                None
            }
        };
        Self {
            uia,
            clipboard: clipboard::ClipboardTier::default(),
            clipboard_enabled: true,
        }
    }

    /// Turn the clipboard fallback off.
    ///
    /// Worth exposing to users: it is the only tier that perturbs global state,
    /// and some people would rather lose coverage than have their clipboard
    /// touched.
    pub fn set_clipboard_enabled(&mut self, enabled: bool) {
        self.clipboard_enabled = enabled;
    }

    /// Capture the selection a completed gesture just produced.
    ///
    /// `triggered_by_user` marks a hotkey-driven capture rather than an
    /// automatic one. It relaxes the clipboard tier's guards, since an explicit
    /// request carries intent that a mouse gesture does not.
    pub fn capture(&self, trigger: &Trigger, triggered_by_user: bool) -> Option<Selection> {
        // Deliberately the foreground window rather than the gesture's own
        // hwnd: by now focus has settled, and that is what the UIA tree is
        // rooted at.
        let hwnd = win::foreground_window()?;
        let process = win::process_name(hwnd).unwrap_or_default();

        // Fast path for Hold gestures: there is no selected text to extract.
        // Bypassing full UIA text selection search cuts latency from 200ms+ to < 0.2ms.
        if trigger.kind == crate::hook::gesture::TriggerKind::Hold {
            // Check signals in order of lowest latency (short-circuiting expensive UIA COM queries)
            let is_ibeam = win::is_cursor_ibeam(trigger.down_cursor)
                || win::is_cursor_ibeam(trigger.up_cursor);

            let (is_editable, is_uia) = if is_ibeam
                || win::is_window_editable(hwnd, &process)
                || win::is_point_window_editable(trigger.mouse_end, &process)
            {
                (true, false)
            } else if let Some(uia) = self.uia.as_ref() {
                if uia.is_point_editable(trigger.mouse_end) {
                    (true, true)
                } else {
                    (false, false)
                }
            } else {
                (false, false)
            };

            if !is_editable {
                tracing::debug!(
                    process = %process,
                    x = trigger.mouse_end.x,
                    y = trigger.mouse_end.y,
                    is_ibeam,
                    "Hold gesture on non-editable area; silently ignoring"
                );
                return None;
            }

            let method = if is_uia {
                CaptureMethod::UiAutomation
            } else {
                CaptureMethod::Clipboard
            };

            return Some(Selection {
                text: String::new(),
                deferred: false,
                method,
                pos_level: trigger.fallback_pos_level,
                is_editable: true,
                mouse_start: trigger.mouse_start,
                mouse_end: trigger.mouse_end,
                process,
                hwnd: hwnd.0 as isize,
                trigger_kind: Some(trigger.kind),
                ..Default::default()
            });
        }

        let attempt = match &self.uia {
            // Where the gesture ended, so the tree can be searched from the
            // control the user was actually pointing at.
            Some(uia) => uia.capture(trigger.mouse_end),
            None => uia::UiaAttempt::default(),
        };

        let is_editable = attempt
            .outcome
            .as_ref()
            .map(|o| o.is_editable)
            .unwrap_or_else(|| win::is_window_editable(hwnd, &process));

        let base = Selection {
            mouse_start: trigger.mouse_start,
            mouse_end: trigger.mouse_end,
            process: process.clone(),
            hwnd: hwnd.0 as isize,
            trigger_kind: Some(trigger.kind),
            is_editable,
            ..Default::default()
        };

        if let Some(outcome) = attempt.outcome {
            return Some(Selection {
                text: outcome.text,
                method: outcome.method,
                pos_level: PosLevel::SelFull,
                start_top: Point::new(outcome.first_rect.left, outcome.first_rect.top),
                start_bottom: Point::new(outcome.first_rect.left, outcome.first_rect.bottom),
                end_top: Point::new(outcome.last_rect.right, outcome.last_rect.top),
                end_bottom: Point::new(outcome.last_rect.right, outcome.last_rect.bottom),
                ..base
            });
        }

        // UIA read the text but could not place it. Better than the clipboard
        // tier in every way that matters: nothing global is disturbed, nothing
        // can fail halfway, and the bar merely falls back to the mouse for its
        // position — which is what `PosLevel` is for.
        if let Some(text) = attempt.text_only {
            tracing::debug!(
                process = %process,
                chars = text.chars().count(),
                "UIA text with no geometry; anchoring to the mouse"
            );
            return Some(Selection {
                text,
                method: CaptureMethod::UiAutomation,
                pos_level: trigger.fallback_pos_level,
                ..base
            });
        }

        tracing::debug!(
            process = %process,
            control_type = ?attempt.control_type,
            "UIA yielded no selection; falling through"
        );

        // TODO: MSAA path belongs here, between UIA and the clipboard.
        //
        // Do not put diagnostics here either. Walking the tree to report what
        // an app exposes cost 60 elements' worth of cross-process COM calls on
        // this thread, and against an app already slow to answer UIA that was
        // enough to stall capture entirely — no bar at all, rather than a late
        // one. `examples/a11yprobe.rs` asks the same questions out of process,
        // where the cost lands on nothing that matters.

        if !self.clipboard_enabled {
            return None;
        }
        if !self.clipboard.should_attempt(
            trigger,
            &process,
            attempt.control_type,
            triggered_by_user,
        ) {
            tracing::debug!("clipboard tier declined for {process}");
            return None;
        }

        // Fetch selected text via clipboard fallback (with snapshot & restore)
        if let Some(text) = self.clipboard.fetch_on_demand(&process) {
            if text.trim().is_empty() {
                return None;
            }
            tracing::debug!(
                process = %process,
                chars = text.chars().count(),
                "captured text via clipboard fallback"
            );
            return Some(Selection {
                text,
                deferred: false,
                method: CaptureMethod::Clipboard,
                pos_level: trigger.fallback_pos_level,
                ..base
            });
        }

        None
    }
}

/// Read the text of a deferred selection without an [`Engine`].
///
/// The engine is apartment-bound and lives on the capture thread; a click is
/// serviced somewhere else entirely. Nothing in this path needs UI Automation,
/// so it does not need the engine either.
pub fn fetch_deferred_text(process: &str) -> Option<String> {
    clipboard::ClipboardTier::default().fetch_on_demand(process)
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
