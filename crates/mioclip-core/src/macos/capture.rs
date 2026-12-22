//! macOS selection capture engine: `AXUIElement` first, then `NSPasteboard` fallback.

#[path = "clipboard.rs"]
pub mod clipboard;
#[path = "../capture/text.rs"]
pub mod text;

use std::ptr;
use std::sync::Arc;

use crate::hook::gesture::{Trigger, TriggerKind};
use crate::macos::ffi::{
    AXUIElementCopyParameterizedAttributeValue, AXUIElementCreateApplication,
    AXUIElementCreateSystemWide, AXUIElementIsAttributeSettable, AXValueCreate, AXValueGetValue,
    CFArrayGetCount, CFArrayGetTypeID, CFArrayGetValueAtIndex, CFGetTypeID, CFRange, CFRetain,
    CFStringCreateWithSubstring, CFStringGetLength, CFStringGetTypeID, CFTypeRef, CGRect, CfGuard,
    K_AX_ERROR_SUCCESS, K_AX_VALUE_CFRANGE_TYPE, K_AX_VALUE_CGRECT_TYPE, ax_copy_attr,
    ax_copy_string, cf_string, cf_to_string, cf_to_string_or_number,
};
use crate::manifest::CompiledRules;
use crate::types::{CaptureMethod, Point, PosLevel, Selection};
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
        let fg_snap = win::window_snapshot(hwnd, Some(&process));
        let profile = self
            .rules
            .resolve_capture_profile(&fg_snap, None, None, None, None);

        win::wake_chromium_uia(hwnd);

        let is_ibeam =
            win::is_cursor_ibeam(trigger.down_cursor) || win::is_cursor_ibeam(trigger.up_cursor);

        let prefer_place = match profile.prefer_place {
            crate::manifest::BarPlacePolicy::Below => Some(crate::types::Place::Below),
            crate::manifest::BarPlacePolicy::Above => Some(crate::types::Place::Above),
            _ => None,
        };

        let pid = hwnd.0 as i32;
        if trigger.kind == TriggerKind::Hold {
            let is_editable = ax_focused_element(pid)
                .map(|el| ax_element_is_editable(el.as_ptr().cast_mut()))
                .unwrap_or(false)
                || win::edit_menu_enabled(pid, win::EditMenuItem::Paste) == Some(true);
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
                is_editable,
                prefer_place,
                ..Default::default()
            });
        }

        if !triggered_by_user && !is_ibeam && !trigger.saw_ibeam && profile.suppress_non_ibeam {
            return None;
        }

        // Tier 1: macOS Accessibility API (`AXUIElement`) — zero clipboard perturbation.
        if win::accessibility_trusted()
            && let Some(ax_sel) = capture_via_ax(trigger, pid, &process, hwnd.0, prefer_place)
        {
            return Some(ax_sel);
        }

        // Tier 2: Auto-copy detection / `AXMenuBar` Copy & `NSPasteboard` fallback.
        let copy_menu_enabled = win::edit_menu_enabled(pid, win::EditMenuItem::Copy);
        if !triggered_by_user && copy_menu_enabled == Some(false) {
            return None;
        }

        let auto_copied = trigger.clipboard_sequence != 0
            && clipboard::change_count() != trigger.clipboard_sequence;
        let allow_fallback = triggered_by_user
            || auto_copied
            || (self.clipboard_enabled
                && (copy_menu_enabled == Some(true)
                    || is_ibeam
                    || trigger.saw_ibeam
                    || trigger.kind == TriggerKind::DoubleClick));

        if !allow_fallback {
            return None;
        }

        let (raw_text, html) = clipboard::capture_via_clipboard(
            pid,
            fg_snap.class_name.as_deref(),
            profile.copy_shortcut,
            trigger.clipboard_sequence,
        )?;
        let cleaned = text::clean(&raw_text);
        if !text::is_meaningful(&cleaned) {
            return None;
        }
        let is_editable = ax_focused_element(pid)
            .map(|el| ax_element_is_editable(el.as_ptr().cast_mut()))
            .unwrap_or(false)
            || win::edit_menu_enabled(pid, win::EditMenuItem::Paste) == Some(true);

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

fn ax_focused_element(pid: i32) -> Option<CfGuard> {
    if pid > 0
        && let Some(app) = CfGuard::new(unsafe { AXUIElementCreateApplication(pid) })
        && let Some(focused) = ax_copy_attr(app.as_ptr().cast_mut(), "AXFocusedUIElement")
    {
        return Some(focused);
    }
    if let Some(sys) = CfGuard::new(unsafe { AXUIElementCreateSystemWide() })
        && let Some(focused) = ax_copy_attr(sys.as_ptr().cast_mut(), "AXFocusedUIElement")
    {
        return Some(focused);
    }
    if pid > 0
        && let Some(app) = CfGuard::new(unsafe { AXUIElementCreateApplication(pid) })
    {
        return ax_copy_attr(app.as_ptr().cast_mut(), "AXFocusedWindow");
    }
    None
}

fn ax_copy_selected_text_via_value_range(el: *mut std::ffi::c_void) -> Option<String> {
    let val_guard = ax_copy_attr(el, "AXValue")?;
    if unsafe { CFGetTypeID(val_guard.as_ptr()) != CFStringGetTypeID() } {
        return None;
    }
    let range_guard = ax_copy_attr(el, "AXSelectedTextRange")?;
    let mut range = CFRange::default();
    let ok = unsafe {
        AXValueGetValue(
            range_guard.as_ptr(),
            K_AX_VALUE_CFRANGE_TYPE,
            (&mut range as *mut CFRange).cast(),
        )
    };
    if !ok || range.length <= 0 {
        return None;
    }
    let total_len = unsafe { CFStringGetLength(val_guard.as_ptr()) };
    if total_len <= 0 {
        return None;
    }
    // Clamp strictly before CFStringCreateWithSubstring; out-of-range CFRange aborts the process.
    let loc = range.location.clamp(0, total_len - 1);
    let len = range.length.min(total_len - loc);
    if len <= 0 {
        return None;
    }
    let sub = CfGuard::new(unsafe {
        CFStringCreateWithSubstring(
            ptr::null(),
            val_guard.as_ptr(),
            CFRange {
                location: loc,
                length: len,
            },
        )
    })?;
    cf_to_string(sub.as_ptr())
}

fn ax_copy_selected_text_via_marker(el: *mut std::ffi::c_void) -> Option<String> {
    let range = ax_copy_attr(el, "AXSelectedTextMarkerRange")?;
    let param_attr = cf_string("AXStringForTextMarkerRange")?;
    let mut result: CFTypeRef = ptr::null();
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeValue(
            el,
            param_attr.as_ptr(),
            range.as_ptr(),
            &mut result,
        )
    };
    if err != K_AX_ERROR_SUCCESS {
        return None;
    }
    let val = CfGuard::new(result)?;
    cf_to_string(val.as_ptr())
}

fn extract_selected_text(el: *mut std::ffi::c_void) -> Option<String> {
    if let Some(val) = ax_copy_attr(el, "AXSelectedText")
        && let Some(s) = cf_to_string_or_number(val.as_ptr()).filter(|s| !s.is_empty())
    {
        return Some(s);
    }
    if let Some(s) = ax_copy_selected_text_via_value_range(el).filter(|s| !s.is_empty()) {
        return Some(s);
    }
    ax_copy_selected_text_via_marker(el).filter(|s| !s.is_empty())
}

fn ax_find_selected_text(focused: &CfGuard) -> Option<(CfGuard, String)> {
    let root = focused.as_ptr().cast_mut();
    // Strategy 1: focused element directly.
    if let Some(s) = extract_selected_text(root)
        && text::is_meaningful(&text::clean(&s))
    {
        let retained = unsafe { CFRetain(focused.as_ptr()) };
        return CfGuard::new(retained).map(|g| (g, s));
    }

    // Strategy 2: direct children (capped at 64).
    if let Some(children) = ax_copy_attr(root, "AXChildren")
        && unsafe { CFGetTypeID(children.as_ptr()) == CFArrayGetTypeID() }
    {
        let count = (unsafe { CFArrayGetCount(children.as_ptr()) }).min(64);
        for i in 0..count {
            let child = unsafe { CFArrayGetValueAtIndex(children.as_ptr(), i) };
            if child.is_null() {
                continue;
            }
            if let Some(s) = extract_selected_text(child.cast_mut())
                && text::is_meaningful(&text::clean(&s))
            {
                let retained = unsafe { CFRetain(child) };
                return CfGuard::new(retained).map(|g| (g, s));
            }
        }
    }

    // Strategy 3: walk up ancestors up to 10 levels (Chromium issue #18 — selection on AXWebArea).
    let mut current = CfGuard::new(unsafe { CFRetain(focused.as_ptr()) })?;
    for _ in 0..10 {
        let Some(parent) = ax_copy_attr(current.as_ptr().cast_mut(), "AXParent") else {
            break;
        };
        if let Some(s) = extract_selected_text(parent.as_ptr().cast_mut())
            && text::is_meaningful(&text::clean(&s))
        {
            return Some((parent, s));
        }
        current = parent;
    }

    None
}

fn ax_element_is_editable(el: *mut std::ffi::c_void) -> bool {
    if let Some(role) = ax_copy_string(el, "AXRole")
        && matches!(
            role.as_str(),
            "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField"
        )
    {
        return true;
    }
    let Some(attr) = cf_string("AXValue") else {
        return false;
    };
    let mut settable = false;
    let err = unsafe { AXUIElementIsAttributeSettable(el, attr.as_ptr(), &mut settable) };
    err == K_AX_ERROR_SUCCESS && settable
}

fn ax_bounds_for(el: *mut std::ffi::c_void, range_attr: &str, bounds_attr: &str) -> Option<CGRect> {
    let range = ax_copy_attr(el, range_attr)?;
    let param_attr = cf_string(bounds_attr)?;
    let mut result: CFTypeRef = ptr::null();
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeValue(
            el,
            param_attr.as_ptr(),
            range.as_ptr(),
            &mut result,
        )
    };
    if err != K_AX_ERROR_SUCCESS {
        return None;
    }
    let val = CfGuard::new(result)?;
    let mut rect = CGRect::default();
    let ok = unsafe {
        AXValueGetValue(
            val.as_ptr(),
            K_AX_VALUE_CGRECT_TYPE,
            (&mut rect as *mut CGRect).cast(),
        )
    };
    ok.then_some(rect)
}

fn is_sane_selection_rect(r: CGRect, mouse_end: Point) -> bool {
    if !r.origin.x.is_finite()
        || !r.origin.y.is_finite()
        || !r.size.width.is_finite()
        || !r.size.height.is_finite()
    {
        return false;
    }
    if r.size.width <= 0.0
        || r.size.height <= 0.0
        || r.size.width > 3000.0
        || r.size.height > 1200.0
    {
        return false;
    }
    let mx = f64::from(mouse_end.x);
    let my = f64::from(mouse_end.y);
    if mx != 0.0 || my != 0.0 {
        let clamped_x = mx.clamp(r.origin.x, r.origin.x + r.size.width);
        let clamped_y = my.clamp(r.origin.y, r.origin.y + r.size.height);
        let dx = mx - clamped_x;
        let dy = my - clamped_y;
        if dx * dx + dy * dy > 450.0 * 450.0 {
            return false;
        }
    }
    true
}

fn ax_selection_bounds(el: *mut std::ffi::c_void, mouse_end: Point) -> Option<CGRect> {
    ax_bounds_for(el, "AXSelectedTextRange", "AXBoundsForRange")
        .filter(|r| is_sane_selection_rect(*r, mouse_end))
        .or_else(|| {
            ax_bounds_for(
                el,
                "AXSelectedTextMarkerRange",
                "AXBoundsForTextMarkerRange",
            )
            .filter(|r| is_sane_selection_rect(*r, mouse_end))
        })
}

fn is_sane_char_rect(r: CGRect, mouse_end: Point) -> bool {
    if !r.origin.x.is_finite()
        || !r.origin.y.is_finite()
        || !r.size.width.is_finite()
        || !r.size.height.is_finite()
    {
        return false;
    }
    if r.size.width <= 1.0 || r.size.height <= 0.0 || r.size.height >= 100.0 {
        return false;
    }
    let mx = f64::from(mouse_end.x);
    let my = f64::from(mouse_end.y);
    if mx != 0.0 || my != 0.0 {
        let clamped_x = mx.clamp(r.origin.x, r.origin.x + r.size.width);
        let clamped_y = my.clamp(r.origin.y, r.origin.y + r.size.height);
        let dx = mx - clamped_x;
        let dy = my - clamped_y;
        if dx * dx + dy * dy > 450.0 * 450.0 {
            return false;
        }
    }
    true
}

fn ax_bounds_for_cf_range(el: *mut std::ffi::c_void, range: CFRange) -> Option<CGRect> {
    let range_val = CfGuard::new(unsafe {
        AXValueCreate(K_AX_VALUE_CFRANGE_TYPE, (&range as *const CFRange).cast())
    })?;
    let param_attr = cf_string("AXBoundsForRange")?;
    let mut result: CFTypeRef = ptr::null();
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeValue(
            el,
            param_attr.as_ptr(),
            range_val.as_ptr(),
            &mut result,
        )
    };
    if err != K_AX_ERROR_SUCCESS {
        return None;
    }
    let val = CfGuard::new(result)?;
    let mut rect = CGRect::default();
    let ok = unsafe {
        AXValueGetValue(
            val.as_ptr(),
            K_AX_VALUE_CGRECT_TYPE,
            (&mut rect as *mut CGRect).cast(),
        )
    };
    ok.then_some(rect)
}

fn ax_selection_corners(
    el: *mut std::ffi::c_void,
    mouse_end: Point,
) -> Option<(Point, Point, Point, Point)> {
    // Strategy 1: first & last character bounds give exact multi-line start/end corners.
    if let Some(range_val) = ax_copy_attr(el, "AXSelectedTextRange") {
        let mut range = CFRange::default();
        let ok = unsafe {
            AXValueGetValue(
                range_val.as_ptr(),
                K_AX_VALUE_CFRANGE_TYPE,
                (&mut range as *mut CFRange).cast(),
            )
        };
        if ok
            && range.length > 0
            && let (Some(first), Some(last)) = (
                ax_bounds_for_cf_range(
                    el,
                    CFRange {
                        location: range.location,
                        length: 1,
                    },
                ),
                ax_bounds_for_cf_range(
                    el,
                    CFRange {
                        location: range.location + range.length - 1,
                        length: 1,
                    },
                ),
            )
            && is_sane_char_rect(first, mouse_end)
            && is_sane_char_rect(last, mouse_end)
        {
            return Some((
                Point::new(first.origin.x.round() as i32, first.origin.y.round() as i32),
                Point::new(
                    first.origin.x.round() as i32,
                    (first.origin.y + first.size.height).round() as i32,
                ),
                Point::new(
                    (last.origin.x + last.size.width).round() as i32,
                    last.origin.y.round() as i32,
                ),
                Point::new(
                    (last.origin.x + last.size.width).round() as i32,
                    (last.origin.y + last.size.height).round() as i32,
                ),
            ));
        }
    }

    // Strategy 2: whole-range bounds fallback (AXSelectedTextRange / AXSelectedTextMarkerRange).
    let r = ax_selection_bounds(el, mouse_end)?;
    let left = r.origin.x.round() as i32;
    let top = r.origin.y.round() as i32;
    let right = (r.origin.x + r.size.width).round() as i32;
    let bottom = (r.origin.y + r.size.height).round() as i32;
    Some((
        Point::new(left, top),
        Point::new(left, bottom),
        Point::new(right, top),
        Point::new(right, bottom),
    ))
}

fn capture_via_ax(
    trigger: &Trigger,
    pid: i32,
    process: &str,
    hwnd: isize,
    prefer_place: Option<crate::types::Place>,
) -> Option<Selection> {
    let focused_guard = ax_focused_element(pid)?;
    let (matched_guard, raw) = ax_find_selected_text(&focused_guard)?;
    let el = matched_guard.as_ptr().cast_mut();
    let cleaned = text::clean(&raw);
    if !text::is_meaningful(&cleaned) {
        return None;
    }
    let is_editable = ax_element_is_editable(el)
        || ax_element_is_editable(focused_guard.as_ptr().cast_mut())
        || win::edit_menu_enabled(pid, win::EditMenuItem::Paste) == Some(true);
    let (pos_level, start_top, start_bottom, end_top, end_bottom) =
        if let Some((st, sb, et, eb)) = ax_selection_corners(el, trigger.mouse_end) {
            (PosLevel::SelFull, st, sb, et, eb)
        } else {
            (
                trigger.fallback_pos_level,
                Point::default(),
                Point::default(),
                Point::default(),
                Point::default(),
            )
        };

    Some(Selection {
        text: cleaned,
        html: None,
        deferred: false,
        method: CaptureMethod::UiAutomation,
        pos_level,
        start_top,
        start_bottom,
        end_top,
        end_bottom,
        mouse_start: trigger.mouse_start,
        mouse_end: trigger.mouse_end,
        process: process.to_string(),
        hwnd,
        trigger_kind: Some(trigger.kind),
        is_editable,
        prefer_place,
    })
}

fn frontmost_pid_and_bundle() -> (i32, Option<String>) {
    let pid = win::foreground_window().map_or(0, |w| w.0 as i32);
    let bid = win::bundle_id(pid);
    (pid, bid)
}

pub fn fetch_deferred_text(_process: &str) -> Option<String> {
    let (pid, bid) = frontmost_pid_and_bundle();
    clipboard::capture_via_clipboard(pid, bid.as_deref(), crate::manifest::CopyShortcut::CtrlC, 0)
        .map(|(t, _)| t)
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
    let (pid, bid) = frontmost_pid_and_bundle();
    clipboard::capture_via_clipboard(pid, bid.as_deref(), shortcut, 0).map(|(t, _)| t)
}

pub fn fetch_deferred_text_with_shortcut(
    _staged_write_ms: Option<u32>,
    copy_shortcut: crate::manifest::CopyShortcut,
) -> Option<String> {
    let (pid, bid) = frontmost_pid_and_bundle();
    clipboard::capture_via_clipboard(pid, bid.as_deref(), copy_shortcut, 0).map(|(t, _)| t)
}

pub fn fetch_deferred_selection_with_shortcut(
    _staged_write_ms: Option<u32>,
    copy_shortcut: crate::manifest::CopyShortcut,
) -> Option<(String, Option<String>)> {
    let (pid, bid) = frontmost_pid_and_bundle();
    clipboard::capture_via_clipboard(pid, bid.as_deref(), copy_shortcut, 0)
}
