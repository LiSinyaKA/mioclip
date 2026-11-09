//! UI Automation capture path — the only one that yields real text geometry.
//!
//! Ported from selection-hook's `GetTextViaUIAutomation`, `TryGetTextViaTextPattern`
//! and `SetTextRangeCoordinates` (`src/windows/selection_hook.cc`), MIT,
//! (c) 2025 0xfullex. See the NOTICE file at the repository root.
//!
//! Two things here are not provided by the `uiautomation` crate and go against
//! raw COM: `GetBoundingRectangles`, and `GetAttributeValue` for a property id
//! that isn't in the crate's `TextAttribute` enum.

use std::ffi::c_void;
use std::ptr;

use uiautomation::controls::ControlType;
use uiautomation::patterns::{UITextPattern, UITextRange};
use uiautomation::{UIAutomation, UIElement};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
    SafeArrayUnaccessData,
};
use windows::Win32::System::Variant::{VARENUM, VT_BOOL};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationTextRange, UIA_PATTERN_ID, UIA_TEXTATTRIBUTE_ID,
};

use crate::capture::text;
use crate::types::CaptureMethod;

/// `UIA_IsSelectionActivePropertyId`. Absent from the Windows SDK headers, and
/// from the `uiautomation` crate's `TextAttribute` enum, so it is spelled out
/// here exactly as the original does.
const UIA_IS_SELECTION_ACTIVE_PROPERTY_ID: i32 = 30034;

/// `UIA_IsReadOnlyAttributeId` (from `UIAutomationClient.h`).
/// Queries whether a `UITextRange` at a given point is read-only (`true`) or
/// editable (`false`).
const UIA_IS_READONLY_ATTRIBUTE_ID: i32 = 40015;

/// `UIA_TextPattern2Id`.
///
/// The `uiautomation` crate's `UITextPattern` only ever asks for
/// `UIA_TextPatternId` (10014). It knows 10024 exists — the id is in its
/// pattern enum — but nothing requests it; the crate only casts an
/// already-obtained `IUIAutomationTextPattern` up to version two for two
/// methods, which cannot help an element that never answered the first
/// request.
///
/// An element may register only version two, and then it is invisible to every
/// strategy in this module. Fork does exactly that: focus resolves to a `Text`
/// element, and asking it for 10014 fails, which sent every selection down to
/// the clipboard tier and a second of waiting. Asking for 10024 as well is the
/// whole fix. `IUIAutomationTextPattern2` derives from
/// `IUIAutomationTextPattern`, so what comes back is usable as either.
const UIA_TEXT_PATTERN2_ID: i32 = 10024;

/// How far up the ancestor chain to hunt for a `TextPattern`.
///
/// In Chromium and Edge a container carrying `tabindex` takes UIA focus while
/// the selection is managed by an ancestor — usually the `Document` element —
/// that does support `TextPattern`. Ten levels covers the observed nesting.
const MAX_ANCESTOR_WALK: usize = 10;

/// How far up the ancestor chain to hunt for an editable container (stopping
/// immediately at `ControlType::Document | ControlType::Window`).
const MAX_EDITABLE_ANCESTOR_WALK: usize = 16;

/// Tri-state editability verdict from UI Automation at a screen point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointEditability {
    /// UIA positively identified an editable control (e.g. `Edit`, `ComboBox`,
    /// `<div contenteditable="true">`, or native editable `Document`).
    Editable,
    /// UIA resolved the inner control tree at the point (e.g. `Image`, read-only
    /// `Text` / OCR overlay, `Button`, or web `RootWebArea` `Document`) and
    /// confirmed it is NOT editable. Overrides `IDC_IBEAM` cursor heuristics.
    ReadOnly,
    /// The window is opaque to UIA (e.g. WeChat DirectUI `Pane`/`Window`).
    /// The caller should fall back to cursor/Win32 heuristics.
    Opaque,
}

/// Rects at or below this width are a collapsed caret, not a selection.
const MIN_RECT_WIDTH: f64 = 1.0;
/// Rects at or above this height are a bogus whole-viewport rect that some apps
/// report instead of per-line geometry; anchoring to one flings the bar far
/// from the text.
const MAX_RECT_HEIGHT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone)]
pub struct UiaOutcome {
    pub text: String,
    pub method: CaptureMethod,
    pub is_editable: bool,
    /// First and last valid line rects, physical screen px.
    ///
    /// Never empty: the original treats a range whose geometry can't be read as
    /// a failed capture even when its text was fine, so that the ancestor walk
    /// and then the clipboard tier still get their turn.
    pub first_rect: TextRect,
    pub last_rect: TextRect,
}

/// The result of one UIA attempt, successful or not.
///
/// `control_type` is reported even on failure, because the clipboard tier needs
/// it: an arrow cursor over a Chromium `Document` still means text, and that is
/// the only way to tell.
#[derive(Debug, Clone, Default)]
pub struct UiaAttempt {
    pub control_type: Option<ControlType>,
    pub outcome: Option<UiaOutcome>,
    /// Text that was read but could not be located on screen.
    ///
    /// The port this came from throws this away and falls through to the
    /// clipboard. That is the wrong trade here: text with no geometry is
    /// exactly what [`PosLevel`](crate::PosLevel) exists to describe, and
    /// anchoring the bar to the mouse is a far smaller loss than provoking a
    /// copy — which perturbs the whole desktop and can fail outright. Kept as a
    /// candidate rather than returned immediately, so a properly located
    /// selection from further up the tree still wins.
    pub text_only: Option<String>,
}

/// What one text range yielded.
enum RangeRead {
    /// Text and the geometry to place the bar against.
    Located(Box<UiaOutcome>),
    /// Text, but nowhere to put the bar.
    TextOnly(String),
    /// The element has no `TextPattern` at all. Distinct from `Nothing`: it
    /// means the app is opaque to this whole approach, not that the selection
    /// happened to be empty.
    NoPattern,
    Nothing,
}

/// Owns the UIA COM object. Apartment-bound: keep it on one dedicated thread.
pub struct UiaCapture {
    automation: UIAutomation,
}

impl UiaCapture {
    pub fn new() -> anyhow::Result<Self> {
        // `new()` calls CoInitializeEx and fails if this thread already joined a
        // differently-modelled apartment; `new_direct()` skips the init and
        // reuses whatever is there.
        let automation = match UIAutomation::new() {
            Ok(a) => a,
            Err(e) => {
                tracing::debug!("UIAutomation::new failed ({e}), retrying without CoInitialize");
                UIAutomation::new_direct()
                    .map_err(|e| anyhow::anyhow!("UIAutomation init failed: {e}"))?
            }
        };
        let capture = Self { automation };
        capture.warm_up();
        Ok(capture)
    }

    /// Touch the UIA machinery once, at startup, so the first selection does
    /// not pay for it.
    ///
    /// Resolving the focused element and asking it for a text pattern brings up
    /// the cross-process proxies and marshalling that every later call reuses.
    /// Doing it here costs nothing anyone is waiting for; doing it lazily puts
    /// the whole initialisation inside the first capture, which is the one the
    /// user is most likely to be judging.
    fn warm_up(&self) {
        let started = std::time::Instant::now();
        if let Ok(focused) = self.automation.get_focused_element() {
            let _ = text_pattern(&focused);
        }
        tracing::debug!(
            took_ms = started.elapsed().as_millis() as u64,
            "warmed up UI Automation"
        );
    }

    /// Checks whether the element under the mouse position is an editable control.
    pub fn is_point_editable(&self, point: crate::types::Point) -> bool {
        self.point_editability(point, false) == PointEditability::Editable
    }

    /// Evaluates the tri-state editability of the control at `point`.
    ///
    /// Distinguishes three states:
    /// - [`PointEditability::Editable`]: UIA positively identified an editable control
    ///   (`Edit`, `ComboBox`, `<div contenteditable="true">`, or native editable `Document`).
    /// - [`PointEditability::ReadOnly`]: UIA resolved the DOM/control tree at `point`
    ///   (e.g. `Image`, read-only `Text` / OCR overlay on an image, `Button`, or web
    ///   `RootWebArea` `Document`) and confirmed it is NOT editable.
    /// - [`PointEditability::Opaque`]: The window is opaque to UIA (e.g. WeChat DirectUI
    ///   `Pane`/`Window`), so the caller should fall back to cursor heuristics.
    pub fn point_editability(
        &self,
        point: crate::types::Point,
        is_ibeam: bool,
    ) -> PointEditability {
        crate::win::wake_chromium_uia(crate::win::window_from_point(point));

        let pt = uiautomation::types::Point::new(point.x, point.y);
        let Ok(element) = self.automation.element_from_point(pt) else {
            return PointEditability::Opaque;
        };
        let Ok(leaf_ct) = element.get_control_type() else {
            return PointEditability::Opaque;
        };

        // 1. Explicitly non-editable visual / UI chrome controls (images, buttons, scrollbars, etc.)
        if matches!(
            leaf_ct,
            ControlType::Image
                | ControlType::Button
                | ControlType::ScrollBar
                | ControlType::Slider
                | ControlType::ProgressBar
                | ControlType::Thumb
                | ControlType::ToolBar
                | ControlType::Menu
                | ControlType::MenuBar
                | ControlType::MenuItem
                | ControlType::Tab
                | ControlType::TabItem
                | ControlType::CheckBox
                | ControlType::RadioButton
                | ControlType::StatusBar
                | ControlType::TitleBar
                | ControlType::Separator
                | ControlType::Hyperlink
        ) {
            return PointEditability::ReadOnly;
        }

        // 2. Check the leaf element itself
        if is_element_editable(&element) {
            return PointEditability::Editable;
        }

        let mut saw_web = is_web_element(&element)
            || (leaf_ct == ControlType::Document && is_web_document_element(&element));
        let mut doc_element: Option<UIElement> = if leaf_ct == ControlType::Document {
            Some(element.clone())
        } else {
            None
        };

        // 3. Walk ancestors up to the Document / Window boundary.
        // Never treat an ancestor Document (such as Chromium's RootWebArea) as an
        // editable container: if the user is inside an input box or contenteditable
        // region, that container sits *below* the Document.
        if !matches!(leaf_ct, ControlType::Document | ControlType::Window)
            && let Ok(walker) = self.automation.get_control_view_walker()
        {
            let mut current = element.clone();
            for _ in 0..MAX_EDITABLE_ANCESTOR_WALK {
                let Ok(parent) = walker.get_parent(&current) else {
                    break;
                };
                let parent_ct = parent.get_control_type().ok();
                if is_web_element(&parent) {
                    saw_web = true;
                }
                if matches!(parent_ct, Some(ControlType::Document | ControlType::Window)) {
                    if parent_ct == Some(ControlType::Document) {
                        if is_web_document_element(&parent) {
                            saw_web = true;
                        }
                        doc_element = Some(parent);
                    }
                    break;
                }
                if is_element_editable(&parent) {
                    return PointEditability::Editable;
                }
                current = parent;
            }
        }

        // 4. Query UIA TextPattern RangeFromPoint + UIA_IsReadOnlyAttributeId (40015).
        // In Chromium, Word, RichEdit, and WPF, this inspects the exact DOM/text node
        // at `pt` and reports `Some(false)` when editable or `Some(true)` when read-only.
        let readonly_attr = range_is_readonly_at_point(&element, pt).or_else(|| {
            doc_element
                .as_ref()
                .and_then(|doc| range_is_readonly_at_point(doc, pt))
        });

        if readonly_attr == Some(false) {
            return PointEditability::Editable;
        }

        // 5. Support canvas / overlay editors (Monaco, xterm.js, or custom editors)
        // where a focused editable control contains `point` or is a tiny proxy <textarea>.
        if is_ibeam && self.is_focused_editable_for_point(point) {
            return PointEditability::Editable;
        }

        if readonly_attr == Some(true) {
            return PointEditability::ReadOnly;
        }

        // 6. If UIA resolved into a web DOM tree (not a bare dormant Window/Pane),
        // or resolved a specific read-only control, the point is definitively read-only.
        if saw_web
            && (!matches!(leaf_ct, ControlType::Window | ControlType::Pane)
                || doc_element.is_some())
        {
            return PointEditability::ReadOnly;
        }

        if matches!(
            leaf_ct,
            ControlType::Text
                | ControlType::List
                | ControlType::ListItem
                | ControlType::Tree
                | ControlType::TreeItem
                | ControlType::DataGrid
                | ControlType::DataItem
                | ControlType::Table
                | ControlType::Header
                | ControlType::HeaderItem
        ) {
            return PointEditability::ReadOnly;
        }

        PointEditability::Opaque
    }

    fn is_focused_editable_for_point(&self, point: crate::types::Point) -> bool {
        let Ok(focused) = self.automation.get_focused_element() else {
            return false;
        };
        let Ok(ct) = focused.get_control_type() else {
            return false;
        };
        if matches!(
            ct,
            ControlType::Document | ControlType::Window | ControlType::Pane
        ) {
            return false;
        }
        if !is_element_editable(&focused) {
            return false;
        }
        let Ok(rect) = focused.get_bounding_rectangle() else {
            return false;
        };
        let width = rect.get_width();
        let height = rect.get_height();
        if width > 0
            && height > 0
            && point.x >= rect.get_left()
            && point.x <= rect.get_right()
            && point.y >= rect.get_top()
            && point.y <= rect.get_bottom()
        {
            return true;
        }
        if ct == ControlType::Edit && (0..=20).contains(&width) && (0..=20).contains(&height) {
            return true;
        }
        false
    }

    /// Read the current selection, starting from whatever sits under the mouse
    /// (where the user actually interacted) and falling back to the focused element.
    ///
    /// `mouse` is where the gesture ended.
    pub fn capture(&self, mouse: crate::types::Point) -> UiaAttempt {
        let (cursor_ct, cursor_read) = self.under_cursor(mouse);
        match cursor_read {
            RangeRead::Located(outcome) => {
                return UiaAttempt {
                    control_type: cursor_ct,
                    outcome: Some(*outcome),
                    text_only: None,
                };
            }
            RangeRead::TextOnly(text) => {
                let mut attempt = self.at_focus();
                // If focus element provided geometry-located outcome, prefer it
                if attempt.outcome.is_some() {
                    return attempt;
                }
                // When both are TextOnly, prioritize cursor text (where the user actually interacted)
                attempt.text_only = Some(text);
                return attempt;
            }
            RangeRead::NoPattern | RangeRead::Nothing => {}
        }

        let mut attempt = self.at_focus();
        if cursor_ct.is_some()
            && matches!(
                attempt.control_type,
                None | Some(ControlType::Document | ControlType::Window | ControlType::Pane)
            )
        {
            attempt.control_type = cursor_ct;
        }
        attempt
    }

    /// Walk up from the element under the cursor.
    fn under_cursor(&self, mouse: crate::types::Point) -> (Option<ControlType>, RangeRead) {
        let point = uiautomation::types::Point::new(mouse.x, mouse.y);
        let Ok(element) = self.automation.element_from_point(point) else {
            tracing::debug!(x = mouse.x, y = mouse.y, "no element under the cursor");
            return (None, RangeRead::Nothing);
        };
        let leaf_ct = element.get_control_type().ok();
        tracing::debug!(control_type = ?leaf_ct, "element under the cursor");

        let mut chain_editable = is_element_editable(&element);
        let mut text_only = None;
        match try_text_pattern(&element, true, chain_editable) {
            RangeRead::Located(outcome) => return (leaf_ct, RangeRead::Located(outcome)),
            RangeRead::TextOnly(text) => text_only = Some(text),
            _ => {}
        }

        let Ok(walker) = self.automation.get_control_view_walker() else {
            return (leaf_ct, finish(text_only));
        };
        let mut current = element;
        for depth in 0..MAX_ANCESTOR_WALK {
            let Ok(parent) = walker.get_parent(&current) else {
                break;
            };
            current = parent;
            let ct = current.get_control_type().ok();
            let is_doc_or_win = matches!(ct, Some(ControlType::Document | ControlType::Window));
            if !is_doc_or_win {
                chain_editable = chain_editable || is_element_editable(&current);
            }
            match try_text_pattern(&current, false, chain_editable) {
                RangeRead::Located(outcome) => {
                    tracing::debug!("found selection {} level(s) above the cursor", depth + 1);
                    return (leaf_ct, RangeRead::Located(outcome));
                }
                RangeRead::TextOnly(text) if text_only.is_none() => text_only = Some(text),
                _ => {}
            }
            if is_doc_or_win {
                break;
            }
        }
        (leaf_ct, finish(text_only))
    }

    /// Read the current selection from the focused element, if any.
    fn at_focus(&self) -> UiaAttempt {
        let Ok(focused) = self
            .automation
            .get_focused_element()
            .inspect_err(|e| tracing::debug!("no focused element: {e}"))
        else {
            return UiaAttempt::default();
        };

        let control_type = focused.get_control_type().ok();
        let mut attempt = UiaAttempt {
            control_type,
            ..UiaAttempt::default()
        };

        tracing::debug!(?control_type, "focused element");

        let mut chain_editable = is_element_editable(&focused);
        let mut without_pattern = 0usize;
        match try_text_pattern(&focused, true, chain_editable) {
            RangeRead::Located(outcome) => {
                attempt.outcome = Some(*outcome);
                return attempt;
            }
            RangeRead::TextOnly(text) => attempt.text_only = Some(text),
            RangeRead::NoPattern => without_pattern += 1,
            RangeRead::Nothing => {}
        }

        let Ok(walker) = self.automation.get_control_view_walker() else {
            return attempt;
        };
        let mut current = focused;
        for depth in 0..MAX_ANCESTOR_WALK {
            let Ok(parent) = walker.get_parent(&current) else {
                tracing::debug!(depth, "ancestor walk ran out of parents");
                break;
            };
            current = parent;
            let ct = current.get_control_type().ok();
            let is_doc_or_win = matches!(ct, Some(ControlType::Document | ControlType::Window));
            if !is_doc_or_win {
                chain_editable = chain_editable || is_element_editable(&current);
            }
            match try_text_pattern(&current, false, chain_editable) {
                RangeRead::Located(outcome) => {
                    tracing::debug!("found selection {} level(s) above focus", depth + 1);
                    attempt.outcome = Some(*outcome);
                    return attempt;
                }
                RangeRead::TextOnly(text) if attempt.text_only.is_none() => {
                    tracing::debug!("text {} level(s) above focus, but no geometry", depth + 1);
                    attempt.text_only = Some(text);
                }
                RangeRead::NoPattern => without_pattern += 1,
                _ => {}
            }
            if is_doc_or_win {
                break;
            }
        }

        if without_pattern > 0 {
            tracing::debug!(
                elements = without_pattern,
                "no TextPattern on the focused element or any ancestor; \
                 this app is opaque to UI Automation"
            );
        }
        attempt
    }
}

/// An element's text pattern, whichever version it publishes.
///
/// Both are asked because an element may answer only one, and which one is not
/// predictable from anything else about it. See [`UIA_TEXT_PATTERN2_ID`].
fn text_pattern(element: &UIElement) -> Option<UITextPattern> {
    // An unsupported pattern comes back as an error carrying HRESULT 0 — UIA
    // returns S_OK with a null pattern pointer, and the crate has nowhere else
    // to put that.
    if let Ok(pattern) = element.get_pattern::<UITextPattern>() {
        return Some(pattern);
    }

    let raw: &IUIAutomationElement = element.as_ref();
    // SAFETY: a documented request for one pattern id; a null result is
    // reported as an error rather than handed back.
    let unknown = unsafe { raw.GetCurrentPattern(UIA_PATTERN_ID(UIA_TEXT_PATTERN2_ID)) }.ok()?;
    let pattern = UITextPattern::try_from(unknown).ok()?;
    tracing::debug!("this element publishes TextPattern2 but not TextPattern");
    Some(pattern)
}

/// Checks if a `UIValuePattern` string looks like a document URL (as exposed by
/// Chromium's `AXPlatformNodeBase::GetValueForControl` on `RootWebArea` `Document` nodes).
pub fn is_url_like_value(val: &str) -> bool {
    let v = val.trim();
    if v.is_empty() || v.contains('\n') || v.contains('\r') {
        return false;
    }
    if v.contains("://") {
        return true;
    }
    let lower = v.to_ascii_lowercase();
    lower.starts_with("about:")
        || lower.starts_with("data:")
        || lower.starts_with("blob:")
        || lower.starts_with("chrome:")
        || lower.starts_with("edge:")
        || lower.starts_with("file:")
        || lower.starts_with("javascript:")
        || lower.starts_with("devtools:")
}

fn is_web_element(element: &UIElement) -> bool {
    if let Ok(fw) = element.get_framework_id() {
        let fw_lower = fw.to_ascii_lowercase();
        if fw_lower == "chrome" || fw_lower == "gecko" {
            return true;
        }
    }
    if let Ok(cls) = element.get_classname() {
        let cls_lower = cls.to_ascii_lowercase();
        if cls_lower.contains("chrome_renderwidgethosthwnd")
            || cls_lower.contains("mozillawindowclass")
        {
            return true;
        }
    }
    false
}

/// Whether a `ControlType::Document` element is a web `RootWebArea` / `role="document"`
/// container rather than a native editable document control.
///
/// In Chromium/Electron (including Feishu and its Image Viewer), every `RootWebArea`
/// has `ControlType::Document` and implements `UIValuePattern` (`is_readonly = false`)
/// to expose the page URL. Treating it as an editable input box would misclassify
/// every pixel of every Chromium window as editable.
fn is_web_document_element(element: &UIElement) -> bool {
    if is_web_element(element) {
        return true;
    }
    if let Ok(val_pattern) = element.get_pattern::<uiautomation::patterns::UIValuePattern>()
        && let Ok(val) = val_pattern.get_value()
        && is_url_like_value(&val)
    {
        return true;
    }
    false
}

/// Pure decision function for UIA control editability based on control type and ValuePattern.
pub fn is_control_type_and_pattern_editable(
    control_type: ControlType,
    has_value_pattern: bool,
    value_is_readonly: bool,
) -> bool {
    if control_type == ControlType::Text {
        return false;
    }
    if control_type == ControlType::Edit || control_type == ControlType::ComboBox {
        return !(has_value_pattern && value_is_readonly);
    }

    // ValuePattern check only for Document (Word, WPS, rich text editors) and Custom controls.
    // List, ListItem, Pane, Group, etc. in File Explorer or Desktop frequently implement ValuePattern
    // without being text input boxes.
    if matches!(control_type, ControlType::Document | ControlType::Custom) {
        return has_value_pattern && !value_is_readonly;
    }

    false
}

/// Checks whether a UIElement represents an editable control (input box, rich text editor, IDE).
pub fn is_element_editable(element: &UIElement) -> bool {
    let Ok(ct) = element.get_control_type() else {
        return false;
    };
    if ct == ControlType::Text {
        return false;
    }
    if ct == ControlType::Document && is_web_document_element(element) {
        return false;
    }
    let default_ro = !matches!(ct, ControlType::Edit | ControlType::ComboBox);
    let (has_val, is_ro) = if matches!(
        ct,
        ControlType::Edit
            | ControlType::ComboBox
            | ControlType::Document
            | ControlType::Custom
            | ControlType::Group
    ) {
        element
            .get_pattern::<uiautomation::patterns::UIValuePattern>()
            .ok()
            .map(|p| (true, p.is_readonly().unwrap_or(default_ro)))
            .unwrap_or((false, true))
    } else {
        (false, true)
    };
    // Rich-text contenteditable containers (e.g. `<div contenteditable="true">` in
    // Feishu / Chromium / Electron) map to `ControlType::Group` and expose a
    // non-readonly `UIValuePattern` alongside `UITextPattern` (or web FrameworkId).
    // File Explorer collapsible groups expose `UIValuePattern` without `UITextPattern`.
    if ct == ControlType::Group {
        return has_val && !is_ro && (is_web_element(element) || text_pattern(element).is_some());
    }
    is_control_type_and_pattern_editable(ct, has_val, is_ro)
}

/// Try to read a selection from one element's `TextPattern`.
///
/// `allow_document_fallback` enables the second strategy: consult the whole
/// document range, but only after `IsSelectionActive` confirms something really
/// is selected — querying that attribute first is what stops this from pulling
/// the entire document every time the caret merely sits somewhere.
fn try_text_pattern(
    element: &UIElement,
    allow_document_fallback: bool,
    chain_editable: bool,
) -> RangeRead {
    let Some(pattern) = text_pattern(element) else {
        // Not logged here: on an app that supports it nowhere, this runs once
        // per ancestor and buries everything else.
        return RangeRead::NoPattern;
    };

    let mut is_editable = None;
    let mut get_editable =
        || *is_editable.get_or_insert_with(|| chain_editable || is_element_editable(element));

    let mut text_only = None;

    // First strategy: whatever GetSelection reports. Ranges are tried in order
    // and the first one carrying both text and geometry wins.
    match pattern.get_selection() {
        Ok(ranges) if !ranges.is_empty() => {
            tracing::debug!(ranges = ranges.len(), "GetSelection");
            let editable = get_editable();
            for range in &ranges {
                let range_ed = editable || (range_is_readonly(range) == Some(false));
                match range_to_outcome(range, range_ed) {
                    RangeRead::Located(outcome) => return RangeRead::Located(outcome),
                    RangeRead::TextOnly(text) if text_only.is_none() => text_only = Some(text),
                    _ => {}
                }
            }
        }
        Ok(_) => {}
        Err(e) => tracing::debug!("GetSelection failed: {e}"),
    }

    if !allow_document_fallback || matches!(element.get_control_type(), Ok(ControlType::Document)) {
        return finish(text_only);
    }

    let Ok(doc) = pattern.get_document_range() else {
        tracing::debug!("no document range");
        return finish(text_only);
    };

    let active = is_selection_active(&doc);
    tracing::debug!(active, "document range selection-active attribute");
    if active {
        let editable = get_editable();
        match range_to_outcome(&doc, editable) {
            RangeRead::Located(outcome) => return RangeRead::Located(outcome),
            RangeRead::TextOnly(text) if text_only.is_none() => text_only = Some(text),
            _ => {}
        }
    }

    finish(text_only)
}

fn finish(text_only: Option<String>) -> RangeRead {
    match text_only {
        Some(text) => RangeRead::TextOnly(text),
        None => RangeRead::Nothing,
    }
}

fn range_to_outcome(range: &UITextRange, is_editable: bool) -> RangeRead {
    let raw = match range.get_text(-1) {
        Ok(raw) => raw,
        Err(e) => {
            tracing::debug!("range has no text: {e}");
            return RangeRead::Nothing;
        }
    };
    let text = text::clean(&raw);
    if !text::is_meaningful(&text) {
        tracing::debug!(chars = text.chars().count(), "range text is not meaningful");
        return RangeRead::Nothing;
    }

    // Geometry is preferred, not mandatory. Without it the caller keeps looking
    // for a better-located range, and only settles for this if nothing else
    // turns up.
    match bounding_rects(range.as_ref()) {
        Some((first_rect, last_rect)) => RangeRead::Located(Box::new(UiaOutcome {
            text,
            method: CaptureMethod::UiAutomation,
            is_editable,
            first_rect,
            last_rect,
        })),
        None => {
            tracing::debug!(
                chars = text.chars().count(),
                "range has text but no usable geometry"
            );
            RangeRead::TextOnly(text)
        }
    }
}

/// Whether the range currently holds an active selection.
fn is_selection_active(range: &UITextRange) -> bool {
    let variant = match unsafe {
        range
            .as_ref()
            .GetAttributeValue(UIA_TEXTATTRIBUTE_ID(UIA_IS_SELECTION_ACTIVE_PROPERTY_ID))
    } {
        Ok(v) => v,
        Err(_) => return false,
    };

    // SAFETY: reading the tag before the payload, and only reading the payload
    // once the tag says it is a VARIANT_BOOL.
    unsafe {
        let inner = &variant.Anonymous.Anonymous;
        VARENUM(inner.vt.0) == VT_BOOL && inner.Anonymous.boolVal.as_bool()
    }
}

/// Queries `UIA_IsReadOnlyAttributeId` (40015) on a text range.
/// Returns `Some(true)` if read-only, `Some(false)` if editable, or `None` if unsupported/mixed.
fn range_is_readonly(range: &UITextRange) -> Option<bool> {
    let variant = unsafe {
        range
            .as_ref()
            .GetAttributeValue(UIA_TEXTATTRIBUTE_ID(UIA_IS_READONLY_ATTRIBUTE_ID))
    }
    .ok()?;

    // SAFETY: reading the tag before the payload, and only reading the payload
    // once the tag says it is a VARIANT_BOOL.
    unsafe {
        let inner = &variant.Anonymous.Anonymous;
        if VARENUM(inner.vt.0) == VT_BOOL {
            Some(inner.Anonymous.boolVal.as_bool())
        } else {
            None
        }
    }
}

/// Queries whether the text range at `pt` within `element`'s `TextPattern` is read-only.
fn range_is_readonly_at_point(element: &UIElement, pt: uiautomation::types::Point) -> Option<bool> {
    let pattern = text_pattern(element)?;
    let range = pattern.get_range_from_point(pt).ok()?;
    range_is_readonly(&range)
}

/// Ensures the SAFEARRAY from `GetBoundingRectangles` is freed on every path.
struct SafeArrayGuard(*mut SAFEARRAY);

impl Drop for SafeArrayGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { SafeArrayDestroy(self.0) };
        }
    }
}

/// Read a text range's first and last usable line rects.
///
/// `GetBoundingRectangles` hands back a flat SAFEARRAY of doubles in
/// `[left, top, width, height]` quads, one quad per rendered line.
fn bounding_rects(range: &IUIAutomationTextRange) -> Option<(TextRect, TextRect)> {
    let psa = match unsafe { range.GetBoundingRectangles() } {
        Ok(p) if !p.is_null() => p,
        _ => return None,
    };
    let guard = SafeArrayGuard(psa);

    let (lower, upper) = unsafe {
        match (
            SafeArrayGetLBound(guard.0, 1),
            SafeArrayGetUBound(guard.0, 1),
        ) {
            (Ok(l), Ok(u)) => (l, u),
            _ => return None,
        }
    };

    let count = upper.saturating_sub(lower).saturating_add(1);
    if count < 4 {
        return None;
    }

    let mut data: *mut c_void = ptr::null_mut();
    if unsafe { SafeArrayAccessData(guard.0, &mut data) }.is_err() || data.is_null() {
        return None;
    }

    // SAFETY: the array is VT_R8 per the UIA contract; we read exactly the
    // element count the bounds reported, truncated to whole quads.
    let values = unsafe { std::slice::from_raw_parts(data as *const f64, count as usize) };
    let (quads_slice, _) = values.as_chunks::<4>();
    let quads = quads_slice.len();
    let mut valid = quads_slice
        .iter()
        .filter(|q| q[2] > MIN_RECT_WIDTH && q[3] < MAX_RECT_HEIGHT)
        .map(|q| to_rect(q));

    let first = valid.next();
    // Scanning from the back rather than draining the whole iterator. With a
    // single valid rect `next` already took it and this yields None, so the
    // fallback collapses start and end onto the same rect — which is correct.
    let last = valid.next_back().or(first);

    let _ = unsafe { SafeArrayUnaccessData(guard.0) };
    if first.is_none() {
        // Tells "the app reports no geometry at all" apart from "it reports
        // geometry we rejected", which are different bugs with different fixes.
        tracing::debug!(quads, "every line rect was filtered out as implausible");
    }
    Some((first?, last?))
}

/// Convert one `[left, top, width, height]` quad.
///
/// Truncating rather than rounding, matching the original's `static_cast<LONG>`.
/// The distinction is visible on secondary monitors placed left of the primary,
/// where coordinates go negative and the two disagree by a pixel.
fn to_rect(q: &[f64]) -> TextRect {
    TextRect {
        left: q[0] as i32,
        top: q[1] as i32,
        right: (q[0] + q[2]) as i32,
        bottom: (q[1] + q[3]) as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_control_type_editability() {
        // Edit & ComboBox are always editable
        assert!(is_control_type_and_pattern_editable(
            ControlType::Edit,
            false,
            false
        ));
        assert!(is_control_type_and_pattern_editable(
            ControlType::ComboBox,
            false,
            false
        ));

        // Text is never editable
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Text,
            true,
            false
        ));

        // Document & Custom respect ValuePattern & is_readonly
        assert!(is_control_type_and_pattern_editable(
            ControlType::Document,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Document,
            true,
            true
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Document,
            false,
            false
        ));

        assert!(is_control_type_and_pattern_editable(
            ControlType::Custom,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Custom,
            true,
            true
        ));

        // Desktop / File Manager shell containers must NEVER be editable even with non-readonly ValuePattern
        assert!(!is_control_type_and_pattern_editable(
            ControlType::ListItem,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::List,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Pane,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Group,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Window,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Button,
            true,
            false
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::ScrollBar,
            true,
            false
        ));

        // Readonly Edit / ComboBox controls must not be treated as editable
        assert!(!is_control_type_and_pattern_editable(
            ControlType::Edit,
            true,
            true
        ));
        assert!(!is_control_type_and_pattern_editable(
            ControlType::ComboBox,
            true,
            true
        ));
        assert!(is_control_type_and_pattern_editable(
            ControlType::Edit,
            true,
            false
        ));
    }

    #[test]
    fn test_url_like_value_detection() {
        assert!(is_url_like_value("https://www.feishu.cn/messenger/"));
        assert!(is_url_like_value("chrome-extension://abcdef/index.html"));
        assert!(is_url_like_value("file:///C:/Users/test/image.png"));
        assert!(is_url_like_value("about:blank"));
        assert!(is_url_like_value("data:text/html,<h1>Hi</h1>"));
        assert!(is_url_like_value("blob:https://feishu.cn/1234-5678"));
        assert!(is_url_like_value("bytedance://image_viewer"));
        assert!(!is_url_like_value(""));
        assert!(!is_url_like_value("Hello world"));
        assert!(!is_url_like_value("first line\nhttps://example.com"));
    }
}
