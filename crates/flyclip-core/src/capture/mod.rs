//! Selection capture: strategies plus the fallback chain that sequences them.

pub mod clipboard;
pub mod ole;
pub mod text;
pub mod uia;

use crate::hook::gesture::Trigger;
use crate::types::{CaptureMethod, PosLevel, Point, Selection};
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

        let base = Selection {
            mouse_start: trigger.mouse_start,
            mouse_end: trigger.mouse_end,
            process: process.clone(),
            hwnd: hwnd.0 as isize,
            ..Default::default()
        };

        let attempt = match &self.uia {
            // Where the gesture ended, so the tree can be searched from the
            // control the user was actually pointing at.
            Some(uia) => uia.capture(trigger.mouse_end),
            None => uia::UiaAttempt::default(),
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

        if !self.clipboard_enabled {
            return None;
        }
        if !self
            .clipboard
            .should_attempt(trigger, &process, attempt.control_type, triggered_by_user)
        {
            tracing::debug!("clipboard tier declined for {process}");
            return None;
        }

        let Some(text) = self.clipboard.capture(trigger, &process, triggered_by_user) else {
            tracing::debug!("clipboard tier yielded nothing for {process}");
            return None;
        };

        // No geometry is knowable here — the text was never located on screen,
        // only copied — so the bar anchors off the gesture instead.
        Some(Selection {
            text,
            method: CaptureMethod::Clipboard,
            pos_level: trigger.fallback_pos_level,
            ..base
        })
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
