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
    app_rules: Vec<crate::rules::AppRule>,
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
            clipboard_enabled: false,
            app_rules: Vec::new(),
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

    /// Set application capture strategy rules.
    pub fn set_app_rules(&mut self, rules: Vec<crate::rules::AppRule>) {
        self.app_rules = rules;
    }

    /// Capture the selection a completed gesture just produced.
    ///
    /// `triggered_by_user` marks an explicit user-driven capture (e.g. hotkey)
    /// rather than an automatic gesture. It relaxes the clipboard tier's guards, since an explicit
    /// request carries intent that an automatic mouse drag does not.
    pub fn capture(&self, trigger: &Trigger, triggered_by_user: bool) -> Option<Selection> {
        // Deliberately the foreground window rather than the gesture's own
        // hwnd: by now focus has settled, and that is what the UIA tree is
        // rooted at.
        let hwnd = win::foreground_window()?;
        let process = win::process_name(hwnd).unwrap_or_default();

        // Sample I-Beam cursor status once at entry to avoid repeated Win32 GetCursorInfo queries
        let is_ibeam =
            win::is_cursor_ibeam(trigger.down_cursor) || win::is_cursor_ibeam(trigger.up_cursor);

        // When triggered by user hotkey, bypass gesture heuristics and proceed to capture
        if !triggered_by_user {
            // If the cursor is NOT I-Beam, check if the gesture occurred on the Windows Desktop,
            // Taskbar, or in a File Manager where gestures represent file/shell manipulation.
            if !is_ibeam {
                let start_hwnd = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(
                        windows::Win32::Foundation::POINT {
                            x: trigger.mouse_start.x,
                            y: trigger.mouse_start.y,
                        },
                    )
                };
                let end_hwnd = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(
                        windows::Win32::Foundation::POINT {
                            x: trigger.mouse_end.x,
                            y: trigger.mouse_end.y,
                        },
                    )
                };
                let trigger_hwnd = win::to_hwnd(trigger.hwnd);

                // 1. Desktop or Taskbar suppression
                if win::is_desktop_or_taskbar_window(hwnd)
                    || (!start_hwnd.is_invalid() && win::is_desktop_or_taskbar_window(start_hwnd))
                    || (!end_hwnd.is_invalid() && win::is_desktop_or_taskbar_window(end_hwnd))
                    || (trigger.hwnd != 0 && win::is_desktop_or_taskbar_window(trigger_hwnd))
                {
                    tracing::debug!(
                        process = %process,
                        "gesture on Windows Desktop or Taskbar with non-IBeam cursor; ignoring"
                    );
                    return None;
                }

                // 2. File Manager suppression (Explorer, Total Commander, Directory Opus, etc.)
                if win::is_file_manager_process(&process)
                    || (!start_hwnd.is_invalid() && win::is_file_manager_window(start_hwnd))
                    || (!end_hwnd.is_invalid() && win::is_file_manager_window(end_hwnd))
                    || (trigger.hwnd != 0 && win::is_file_manager_window(trigger_hwnd))
                {
                    tracing::debug!(
                        process = %process,
                        "gesture in file manager with non-IBeam cursor (file/folder interaction); ignoring"
                    );
                    return None;
                }
            }
        }

        let app_mode = crate::rules::match_app_rule(&process, &self.app_rules);

        // 1. If this app is configured as Disabled and not triggered by user hotkey,
        // exit immediately in 0ms without performing UIA or clipboard operations.
        if app_mode == Some(crate::rules::AppCaptureMode::Disabled) && !triggered_by_user {
            tracing::info!(process = %process, "selection suppressed by disabled app rule");
            return None;
        }

        let trigger_hwnd = win::to_hwnd(trigger.hwnd);
        let point_hwnd = win::window_from_point(trigger.mouse_end);
        let is_image_viewer = win::is_image_viewer_window(hwnd)
            || (trigger.hwnd != 0 && win::is_image_viewer_window(trigger_hwnd))
            || (!point_hwnd.is_invalid() && win::is_image_viewer_window(point_hwnd));

        // Fast path for Hold gestures: there is no selected text to extract.
        // Bypassing full UIA text selection search cuts latency from 200ms+ to < 0.2ms.
        if trigger.kind == crate::hook::gesture::TriggerKind::Hold {
            let (is_editable, is_uia) = self.resolve_point_editability(
                hwnd,
                &process,
                trigger.mouse_end,
                is_ibeam,
                is_image_viewer,
            );

            if !is_editable {
                tracing::debug!(
                    process = %process,
                    x = trigger.mouse_end.x,
                    y = trigger.mouse_end.y,
                    is_ibeam,
                    is_image_viewer,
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

        let is_editable = if is_image_viewer {
            false
        } else {
            attempt
                .outcome
                .as_ref()
                .map(|o| o.is_editable)
                .unwrap_or_else(|| {
                    self.resolve_point_editability(
                        hwnd,
                        &process,
                        trigger.mouse_end,
                        is_ibeam,
                        is_image_viewer,
                    )
                    .0
                })
        };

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

        // Determine whether this application permits synthetic copy key injection:
        // - AppCaptureMode::PureUia => Strictly prohibited (always non-invasive deferred)
        // - AppCaptureMode::Aggressive => Allowed
        // - None (unconfigured app) => Respects global clipboard_fallback setting and cursor heuristics
        let allow_synthetic_keys = match app_mode {
            Some(crate::rules::AppCaptureMode::PureUia) => false,
            Some(crate::rules::AppCaptureMode::Aggressive) => true,
            _ => {
                self.clipboard_enabled
                    && self.clipboard.should_attempt(
                        trigger,
                        &process,
                        attempt.control_type,
                        triggered_by_user,
                    )
            }
        };

        if allow_synthetic_keys {
            // Fetch selected text via clipboard fallback (with snapshot & restore)
            if let Some(text) = self.clipboard.fetch_on_demand(&process)
                && !text.trim().is_empty()
            {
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
        }

        // When UIA and clipboard fallback yielded no selected text:
        // 1. DoubleClick without text selection:
        //    - In an editable area => Offer Paste-only bar (PopClip standard empty insertion point behavior).
        //    - Non-editable area => Decline completely (0 popup).
        if trigger.kind == crate::hook::gesture::TriggerKind::DoubleClick {
            if is_editable {
                tracing::debug!(
                    process = %process,
                    "double click in editable area with no selection; offering paste"
                );
                return Some(Selection {
                    text: String::new(),
                    deferred: false,
                    method: CaptureMethod::UiAutomation,
                    pos_level: trigger.fallback_pos_level,
                    is_editable: true,
                    ..base
                });
            }
            tracing::debug!("double click yielded no selection on non-editable control; declined");
            return None;
        }

        // 2. Drag / ShiftClick selection gestures:
        // When both UIA and clipboard fallback yielded no selected text:
        // A drag gesture with no selected text is only deferred if the cursor was explicitly I-Beam
        // (e.g. PureUia / Non-invasive mode in Word/Excel where text was selected but not queried upfront).
        // If the cursor was NOT I-Beam, the user was dragging a scrollbar, progress bar, slider, tab, or window element.
        let is_drag_on_scrollbar_or_control = matches!(
            attempt.control_type,
            Some(
                uiautomation::controls::ControlType::ScrollBar
                    | uiautomation::controls::ControlType::Slider
                    | uiautomation::controls::ControlType::ProgressBar
                    | uiautomation::controls::ControlType::Thumb
                    | uiautomation::controls::ControlType::Button
                    | uiautomation::controls::ControlType::Header
                    | uiautomation::controls::ControlType::HeaderItem
                    | uiautomation::controls::ControlType::TabItem
                    | uiautomation::controls::ControlType::Separator
                    | uiautomation::controls::ControlType::Image
            )
        );

        if !allow_synthetic_keys && is_ibeam && !is_drag_on_scrollbar_or_control {
            tracing::debug!(
                process = %process,
                is_ibeam,
                "UIA yielded no selection on I-Beam text drag, using non-invasive deferred capture"
            );
            return Some(Selection {
                text: String::new(),
                deferred: true,
                method: CaptureMethod::Clipboard,
                pos_level: trigger.fallback_pos_level,
                is_editable,
                ..base
            });
        }

        // On any Drag gesture where no text was captured and cursor is not I-Beam (e.g. scrollbar, progress bar),
        // always decline to prevent unwanted popup.
        None
    }

    /// Evaluates whether a screen point is editable, returning `(is_editable, via_uia)`.
    ///
    /// Order of precedence:
    /// 1. Dedicated image viewer windows (`is_image_viewer`) => strictly read-only `(false, false)`.
    /// 2. Known text/code editors or Win32 `Edit`/`RichEdit`/`Scintilla`/`_WwG` controls => `(true, false)`.
    /// 3. UIA tri-state inspection (`point_editability`):
    ///    - `Editable`: UIA verified an input box / `contenteditable` control => `(true, true)`.
    ///    - `ReadOnly`: UIA verified read-only content (e.g. `Image`, OCR text on an image,
    ///      read-only chat message or web paragraph) => `(false, false)` even if `is_ibeam` is true.
    ///    - `Opaque`: UIA cannot see inner controls (e.g. WeChat DirectUI) => falls back to `(is_ibeam, false)`.
    fn resolve_point_editability(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        process: &str,
        point: Point,
        is_ibeam: bool,
        is_image_viewer: bool,
    ) -> (bool, bool) {
        if is_image_viewer {
            return (false, false);
        }
        if win::is_window_editable(hwnd, process) || win::is_point_window_editable(point, process) {
            return (true, false);
        }
        if let Some(uia) = self.uia.as_ref() {
            match uia.point_editability(point, is_ibeam) {
                uia::PointEditability::Editable => (true, true),
                uia::PointEditability::ReadOnly => (false, false),
                uia::PointEditability::Opaque => (is_ibeam, false),
            }
        } else {
            (is_ibeam, false)
        }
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
