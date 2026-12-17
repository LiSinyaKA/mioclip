//! Selection capture: strategies plus the fallback chain that sequences them.

pub mod clipboard;
pub mod ole;
pub mod text;
pub mod uia;

use std::sync::Arc;

use crate::hook::gesture::Trigger;
use crate::manifest::{CompiledRules, EditablePolicy, EffectiveWindowProfile};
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
    rules: Arc<CompiledRules>,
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
            clipboard: clipboard::ClipboardTier,
            clipboard_enabled: false,
            rules: Arc::new(CompiledRules::default()),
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

    /// Set application capture strategy rules (local rules only).
    pub fn set_app_rules(&mut self, rules: Vec<crate::rules::AppRule>) {
        self.rules = Arc::new(CompiledRules::from_local(&rules, &[]));
    }

    /// Set the unified compiled ruleset (user overrides + active subscriptions).
    pub fn set_compiled_rules(&mut self, rules: Arc<CompiledRules>) {
        self.rules = rules;
    }

    /// Capture the selection a completed gesture just produced.
    ///
    /// `triggered_by_user` marks an explicit user-driven capture (e.g. hotkey)
    /// rather than an automatic gesture. It relaxes the clipboard tier's guards, since an explicit
    /// request carries intent that an automatic mouse drag does not.
    pub fn capture(&self, trigger: &Trigger, triggered_by_user: bool) -> Option<Selection> {
        let hwnd = win::foreground_window()?;
        let trigger_hwnd = win::to_hwnd(trigger.hwnd);
        if !triggered_by_user
            && (win::is_current_process_window(hwnd)
                || win::is_current_process_window(trigger_hwnd))
        {
            tracing::debug!("gesture inside MioClip's own window; ignoring");
            return None;
        }
        let process = win::process_name(hwnd).unwrap_or_default();
        let is_ibeam =
            win::is_cursor_ibeam(trigger.down_cursor) || win::is_cursor_ibeam(trigger.up_cursor);

        let point_hwnd = win::window_from_point(trigger.mouse_end);
        let start_hwnd = win::window_from_point(trigger.mouse_start);
        let drag_overshot_window = trigger.kind == crate::hook::gesture::TriggerKind::Drag
            && !point_hwnd.is_invalid()
            && !win::same_root_window(point_hwnd, hwnd);

        let fg_snap = win::window_snapshot(hwnd, Some(&process));
        let snap_other = |h: windows::Win32::Foundation::HWND| {
            (h != hwnd && !h.is_invalid() && !h.0.is_null()).then(|| win::window_snapshot(h, None))
        };
        let trigger_snap = snap_other(trigger_hwnd);
        let point_snap = snap_other(point_hwnd);
        let start_snap = if start_hwnd == point_hwnd {
            point_snap.clone()
        } else {
            snap_other(start_hwnd)
        };
        let effective_point_snap = if drag_overshot_window {
            start_snap.as_ref()
        } else {
            point_snap.as_ref()
        };

        let profile = self.rules.resolve_capture_profile(
            &fg_snap,
            trigger_snap.as_ref(),
            effective_point_snap,
            start_snap.as_ref(),
            effective_point_snap,
        );

        // When triggered by user hotkey, bypass gesture heuristics and proceed to capture.
        if !triggered_by_user && !is_ibeam {
            if win::is_desktop_or_taskbar_window(hwnd)
                || (!start_hwnd.is_invalid() && win::is_desktop_or_taskbar_window(start_hwnd))
                || (!drag_overshot_window
                    && !point_hwnd.is_invalid()
                    && win::is_desktop_or_taskbar_window(point_hwnd))
                || (trigger.hwnd != 0 && win::is_desktop_or_taskbar_window(trigger_hwnd))
            {
                tracing::debug!(
                    process = %process,
                    "gesture on Windows Desktop or Taskbar with non-IBeam cursor; ignoring"
                );
                return None;
            }

            if profile.suppress_non_ibeam {
                tracing::debug!(
                    process = %process,
                    "gesture suppressed by rule with non-IBeam cursor; ignoring"
                );
                return None;
            }

            if !profile.client_insets.is_zero()
                && (!win::is_point_inside_client_insets(
                    hwnd,
                    trigger.mouse_start,
                    profile.client_insets,
                ) || (trigger.kind != crate::hook::gesture::TriggerKind::Drag
                    && !win::is_point_inside_client_insets(
                        hwnd,
                        trigger.mouse_end,
                        profile.client_insets,
                    )))
            {
                tracing::debug!(
                    process = %process,
                    "non-IBeam gesture outside adapter clientInsets; ignoring"
                );
                return None;
            }
        }

        if !triggered_by_user && profile.is_trigger_disabled(trigger.kind) {
            tracing::debug!(
                process = %process,
                kind = ?trigger.kind,
                "gesture trigger suppressed by rule"
            );
            return None;
        }

        if profile.mode == Some(crate::rules::AppCaptureMode::Disabled) && !triggered_by_user {
            tracing::info!(process = %process, "selection suppressed by disabled app rule");
            return None;
        }

        let prefer_place = match profile.prefer_place {
            crate::manifest::BarPlacePolicy::Below => Some(crate::types::Place::Below),
            crate::manifest::BarPlacePolicy::Above => Some(crate::types::Place::Above),
            _ => None,
        };

        // Fast path for Hold gestures: no selected text to extract.
        if trigger.kind == crate::hook::gesture::TriggerKind::Hold {
            let (is_editable, is_uia) = self.resolve_editability(
                hwnd,
                trigger,
                trigger_hwnd,
                point_hwnd,
                &process,
                &profile,
                is_ibeam,
            );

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
                prefer_place,
                mouse_start: trigger.mouse_start,
                mouse_end: trigger.mouse_end,
                process,
                hwnd: hwnd.0 as isize,
                trigger_kind: Some(trigger.kind),
                ..Default::default()
            });
        }

        // Auto-copy adapter path (e.g. terminals publishing selection directly on release)
        if let Some(auto_ms) = profile.auto_copy_ms.filter(|&ms| ms > 0)
            && !triggered_by_user
            && win::same_root_window(trigger_hwnd, hwnd)
            && trigger.clipboard_sequence != 0
            && profile.mode != Some(crate::rules::AppCaptureMode::PureUia)
            && (self.clipboard_enabled
                || profile.mode == Some(crate::rules::AppCaptureMode::Aggressive))
            && let Some(text) = clipboard::read_auto_copy(trigger, auto_ms)
        {
            let (is_editable, _) = self.resolve_editability(
                hwnd,
                trigger,
                trigger_hwnd,
                point_hwnd,
                &process,
                &profile,
                is_ibeam,
            );
            return Some(Selection {
                text,
                is_editable,
                prefer_place,
                process,
                hwnd: hwnd.0 as isize,
                mouse_start: trigger.mouse_start,
                mouse_end: trigger.mouse_end,
                trigger_kind: Some(trigger.kind),
                method: CaptureMethod::Clipboard,
                pos_level: trigger.fallback_pos_level,
                ..Default::default()
            });
        }

        let attempt = if profile.uia_skip {
            uia::UiaAttempt::default()
        } else {
            let uia_point = if drag_overshot_window {
                trigger.mouse_start
            } else {
                trigger.mouse_end
            };
            match &self.uia {
                Some(uia) => uia.capture(uia_point),
                None => uia::UiaAttempt::default(),
            }
        };

        let is_editable = if profile.editable == EditablePolicy::Never {
            false
        } else {
            attempt
                .outcome
                .as_ref()
                .map(|o| o.is_editable)
                .unwrap_or_else(|| {
                    self.resolve_editability(
                        hwnd,
                        trigger,
                        trigger_hwnd,
                        point_hwnd,
                        &process,
                        &profile,
                        is_ibeam,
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
            prefer_place,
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

        let allow_synthetic_keys = if !profile.allow_ctrl_c {
            false
        } else {
            match profile.mode {
                Some(crate::rules::AppCaptureMode::PureUia) => false,
                Some(crate::rules::AppCaptureMode::Aggressive) => true,
                _ => {
                    self.clipboard_enabled
                        && self.clipboard.should_attempt(
                            trigger,
                            attempt.control_type,
                            triggered_by_user,
                            profile.suppress_non_ibeam,
                            profile.cursor_exempt,
                        )
                }
            }
        };

        if allow_synthetic_keys
            && let Some(text) = self
                .clipboard
                .fetch_on_demand_with(profile.staged_write_ms, profile.copy_shortcut)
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

        if trigger.kind == crate::hook::gesture::TriggerKind::DoubleClick {
            if is_editable {
                tracing::debug!(
                    process = %process,
                    "double click in editable area with no selection; offering paste"
                );
                return Some(Selection {
                    text: String::new(),
                    deferred: false,
                    method: if profile.uia_skip {
                        CaptureMethod::Clipboard
                    } else {
                        CaptureMethod::UiAutomation
                    },
                    pos_level: trigger.fallback_pos_level,
                    is_editable: true,
                    ..base
                });
            }
            tracing::debug!("double click yielded no selection on non-editable control; declined");
            return None;
        }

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

        let text_cursor = is_ibeam
            || (profile.cursor_exempt
                && (!win::is_standard_non_text_cursor(trigger.down_cursor)
                    || !win::is_standard_non_text_cursor(trigger.up_cursor)));

        if profile.allow_deferred
            && !allow_synthetic_keys
            && text_cursor
            && !is_drag_on_scrollbar_or_control
        {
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

        None
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_editability(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        trigger: &Trigger,
        trigger_hwnd: windows::Win32::Foundation::HWND,
        point_hwnd: windows::Win32::Foundation::HWND,
        process: &str,
        profile: &EffectiveWindowProfile,
        is_ibeam: bool,
    ) -> (bool, bool) {
        match profile.editable {
            EditablePolicy::Never => (false, false),
            EditablePolicy::Always => (true, false),
            EditablePolicy::Win32EditOnly => (win::is_win32_edit_only(point_hwnd), false),
            EditablePolicy::ClientCursors => {
                let matched = win::same_root_window(point_hwnd, hwnd)
                    && (trigger.hwnd == 0 || win::same_root_window(trigger_hwnd, hwnd))
                    && win::cursor_matches(trigger.down_cursor, &profile.editable_cursors)
                    && win::cursor_matches(trigger.up_cursor, &profile.editable_cursors)
                    && (!profile.client_area_only
                        || win::is_client_point(point_hwnd, trigger.mouse_end));
                (matched, false)
            }
            EditablePolicy::Default | EditablePolicy::Unknown => {
                if !profile.is_browser
                    && (win::is_window_editable(hwnd, process)
                        || win::is_point_window_editable(trigger.mouse_end, process))
                {
                    return (true, false);
                }
                if profile.uia_skip {
                    return (is_ibeam, false);
                }
                if let Some(uia) = self.uia.as_ref() {
                    match uia.point_editability(trigger.mouse_end, is_ibeam) {
                        uia::PointEditability::Editable => (true, true),
                        uia::PointEditability::ReadOnly => (false, false),
                        uia::PointEditability::Opaque => (is_ibeam, false),
                    }
                } else {
                    (is_ibeam, false)
                }
            }
        }
    }
}

/// Read the text of a deferred selection without an [`Engine`].
pub fn fetch_deferred_text(_process: &str) -> Option<String> {
    clipboard::ClipboardTier.fetch_on_demand(None, true)
}

/// Read the text of a deferred selection using rule-supplied clipboard policy.
pub fn fetch_deferred_text_with(
    staged_write_ms: Option<u32>,
    allow_ctrl_c: bool,
) -> Option<String> {
    clipboard::ClipboardTier.fetch_on_demand(staged_write_ms, allow_ctrl_c)
}

/// Read the text of a deferred selection using a rule-configured copy shortcut.
pub fn fetch_deferred_text_with_shortcut(
    staged_write_ms: Option<u32>,
    copy_shortcut: crate::manifest::CopyShortcut,
) -> Option<String> {
    clipboard::ClipboardTier.fetch_on_demand_with(staged_write_ms, copy_shortcut)
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
