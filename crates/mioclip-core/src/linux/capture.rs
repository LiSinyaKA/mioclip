//! Linux selection capture engine: zero-perturbation `PRIMARY` selection first, then guarded `CLIPBOARD` fallback.

#[path = "clipboard.rs"]
pub mod clipboard;
#[path = "../capture/text.rs"]
pub mod text;

use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::hook::gesture::{Trigger, TriggerKind};
use crate::manifest::{CompiledRules, EditablePolicy};
use crate::rules::AppCaptureMode;
use crate::types::{CaptureMethod, Place, PosLevel, Selection};
use crate::win;

pub struct Engine {
    clipboard_enabled: bool,
    rules: Arc<CompiledRules>,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            clipboard_enabled: false,
            rules: Arc::new(CompiledRules::default()),
        }
    }

    pub fn set_clipboard_enabled(&mut self, enabled: bool) {
        self.clipboard_enabled = enabled;
    }

    pub fn set_app_rules(&mut self, rules: Vec<crate::rules::AppRule>) {
        self.rules = Arc::new(CompiledRules::from_local(&rules, &[]));
    }

    pub fn set_compiled_rules(&mut self, rules: Arc<CompiledRules>) {
        self.rules = rules;
    }

    pub fn capture(&self, trigger: &Trigger, triggered_by_user: bool) -> Option<Selection> {
        let hwnd = win::foreground_window().unwrap_or_default();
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

        let fg_snap = win::window_snapshot(hwnd, Some(&process));
        let trigger_snap = (!trigger_hwnd.is_invalid() && trigger_hwnd != hwnd)
            .then(|| win::window_snapshot(trigger_hwnd, None));
        let point_hwnd = {
            let (hit, is_overlay) = win::hit_test_window(trigger.mouse_end);
            if is_overlay {
                win::to_hwnd(win::OVERLAY_WINDOW_TOKEN)
            } else {
                win::to_hwnd(hit)
            }
        };
        let point_snap = (!point_hwnd.is_invalid() && point_hwnd != hwnd)
            .then(|| win::window_snapshot(point_hwnd, None));
        let start_hwnd = {
            let (hit, is_overlay) = win::hit_test_window(trigger.mouse_start);
            if is_overlay {
                win::to_hwnd(win::OVERLAY_WINDOW_TOKEN)
            } else {
                win::to_hwnd(hit)
            }
        };
        let start_snap = if start_hwnd == point_hwnd {
            point_snap.clone()
        } else {
            (!start_hwnd.is_invalid() && start_hwnd != hwnd)
                .then(|| win::window_snapshot(start_hwnd, None))
        };

        let drag_overshot_window =
            trigger.kind == TriggerKind::Drag && !point_hwnd.is_invalid() && point_hwnd != hwnd;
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

        if !triggered_by_user && !is_ibeam {
            if win::is_desktop_or_panel_window(hwnd)
                || (!start_hwnd.is_invalid() && win::is_desktop_or_panel_window(start_hwnd))
                || (!drag_overshot_window
                    && !point_hwnd.is_invalid()
                    && win::is_desktop_or_panel_window(point_hwnd))
                || (!trigger_hwnd.is_invalid() && win::is_desktop_or_panel_window(trigger_hwnd))
            {
                tracing::debug!(process = %process, "gesture on Linux desktop/panel with non-IBeam cursor; ignoring");
                return None;
            }
            if !trigger.saw_ibeam && profile.suppress_non_ibeam {
                return None;
            }
            if !profile.client_insets.is_zero()
                && (!win::is_point_inside_client_insets(
                    hwnd,
                    trigger.mouse_start,
                    profile.client_insets,
                ) || (trigger.kind != TriggerKind::Drag
                    && !win::is_point_inside_client_insets(
                        hwnd,
                        trigger.mouse_end,
                        profile.client_insets,
                    )))
            {
                return None;
            }
        }

        if !triggered_by_user && profile.is_trigger_disabled(trigger.kind) {
            return None;
        }
        if !triggered_by_user && profile.mode == Some(AppCaptureMode::Disabled) {
            return None;
        }

        let prefer_place = match profile.prefer_place {
            crate::manifest::BarPlacePolicy::Below => Some(Place::Below),
            crate::manifest::BarPlacePolicy::Above => Some(Place::Above),
            _ => None,
        };

        let is_editable = match profile.editable {
            EditablePolicy::Never => false,
            EditablePolicy::Always => true,
            _ => is_ibeam || trigger.saw_ibeam,
        };

        if trigger.kind == TriggerKind::Hold {
            if !is_editable {
                return None;
            }
            return Some(Selection {
                text: String::new(),
                html: None,
                deferred: false,
                method: CaptureMethod::None,
                pos_level: PosLevel::MouseSingle,
                mouse_start: trigger.mouse_start,
                mouse_end: trigger.mouse_end,
                process,
                hwnd: hwnd.0,
                trigger_kind: Some(TriggerKind::Hold),
                is_editable: true,
                prefer_place,
                ..Default::default()
            });
        }

        // Tier 1: zero-perturbation PRIMARY selection.
        if let Some((raw_text, html)) = capture_via_primary(triggered_by_user) {
            let cleaned = text::clean(&raw_text);
            if text::is_meaningful(&cleaned) {
                return Some(Selection {
                    text: cleaned,
                    html,
                    deferred: false,
                    method: CaptureMethod::UiAutomation,
                    pos_level: trigger.fallback_pos_level,
                    mouse_start: trigger.mouse_start,
                    mouse_end: trigger.mouse_end,
                    process,
                    hwnd: hwnd.0,
                    trigger_kind: Some(trigger.kind),
                    is_editable,
                    prefer_place,
                    ..Default::default()
                });
            }
        }

        // Tier 2: auto-copy detection or guarded CLIPBOARD fallback.
        let auto_copied = trigger.clipboard_sequence != 0
            && clipboard::change_count() != trigger.clipboard_sequence;
        let allow_fallback = triggered_by_user
            || auto_copied
            || ((self.clipboard_enabled || profile.mode == Some(AppCaptureMode::Aggressive))
                && profile.mode != Some(AppCaptureMode::PureUia)
                && (is_ibeam || trigger.saw_ibeam || trigger.kind == TriggerKind::DoubleClick));

        if !allow_fallback {
            return None;
        }

        let (raw_text, html) =
            clipboard::capture_via_clipboard(profile.copy_shortcut, trigger.clipboard_sequence)?;
        let cleaned = text::clean(&raw_text);
        if !text::is_meaningful(&cleaned) {
            return None;
        }

        Some(Selection {
            text: cleaned,
            html,
            deferred: false,
            method: CaptureMethod::Clipboard,
            pos_level: trigger.fallback_pos_level,
            mouse_start: trigger.mouse_start,
            mouse_end: trigger.mouse_end,
            process,
            hwnd: hwnd.0,
            trigger_kind: Some(trigger.kind),
            is_editable,
            prefer_place,
            ..Default::default()
        })
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

fn capture_via_primary(triggered_by_user: bool) -> Option<(String, Option<String>)> {
    if triggered_by_user {
        let raw = clipboard::read_primary_text()?;
        return text::is_meaningful(&text::clean(&raw))
            .then(|| (raw, clipboard::read_primary_html()));
    }

    let (down_seq, up_seq) = crate::linux::hook::gesture_primary_seq_pair();
    let mut changed = up_seq != down_seq;
    if !changed {
        let deadline = Instant::now() + Duration::from_millis(45);
        while Instant::now() < deadline {
            if clipboard::primary_change_count() != down_seq {
                changed = true;
                break;
            }
            sleep(Duration::from_millis(5));
        }
    }
    if !changed {
        return None;
    }

    let raw = clipboard::read_primary_text()?;
    text::is_meaningful(&text::clean(&raw)).then(|| (raw, clipboard::read_primary_html()))
}

pub fn fetch_deferred_text(_process: &str) -> Option<String> {
    clipboard::capture_via_clipboard(crate::manifest::CopyShortcut::CtrlC, 0).map(|(t, _)| t)
}

pub fn fetch_deferred_text_with(
    _staged_write_ms: Option<u32>,
    allow_ctrl_c: bool,
) -> Option<String> {
    let shortcut = if allow_ctrl_c {
        crate::manifest::CopyShortcut::CtrlC
    } else {
        crate::manifest::CopyShortcut::None
    };
    clipboard::capture_via_clipboard(shortcut, 0).map(|(t, _)| t)
}

pub fn fetch_deferred_text_with_shortcut(
    _staged_write_ms: Option<u32>,
    copy_shortcut: crate::manifest::CopyShortcut,
) -> Option<String> {
    clipboard::capture_via_clipboard(copy_shortcut, 0).map(|(t, _)| t)
}

pub fn fetch_deferred_selection_with_shortcut(
    _staged_write_ms: Option<u32>,
    copy_shortcut: crate::manifest::CopyShortcut,
) -> Option<(String, Option<String>)> {
    clipboard::capture_via_clipboard(copy_shortcut, 0)
}
