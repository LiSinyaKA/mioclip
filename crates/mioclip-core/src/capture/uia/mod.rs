//! UI Automation capture path — the only one that yields real text geometry.
//!
//! Ported from selection-hook's `GetTextViaUIAutomation`, `TryGetTextViaTextPattern`
//! and `SetTextRangeCoordinates` (`src/windows/selection_hook.cc`), MIT,
//! (c) 2025 0xfullex. See the NOTICE file at the repository root.
//!
//! Two things here are not provided by the `uiautomation` crate and go against
//! raw COM: `GetBoundingRectangles`, and `GetAttributeValue` for a property id
//! that isn't in the crate's `TextAttribute` enum.

use uiautomation::controls::ControlType;
use uiautomation::patterns::UITextPattern;
use uiautomation::{UIAutomation, UIElement};
use windows::Win32::UI::Accessibility::{IUIAutomationElement, UIA_PATTERN_ID};

use crate::types::CaptureMethod;

mod editability;
mod range;

pub use editability::{
    is_control_type_and_pattern_editable, is_element_editable, is_url_like_value,
};
use editability::{is_web_document_element, is_web_element};
use range::{finish, range_is_readonly_at_point, try_text_pattern};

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
pub(super) enum RangeRead {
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

    /// Query only the leaf UIA control type at a screen point (no ancestor walk or TextPattern).
    pub fn control_type_at(&self, point: crate::types::Point) -> Option<ControlType> {
        let pt = uiautomation::types::Point::new(point.x, point.y);
        self.automation
            .element_from_point(pt)
            .ok()
            .and_then(|el| el.get_control_type().ok())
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
        attempt.control_type = resolve_fallback_control_type(cursor_ct, attempt.control_type);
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
pub(super) fn text_pattern(element: &UIElement) -> Option<UITextPattern> {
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

fn resolve_fallback_control_type(
    cursor_ct: Option<ControlType>,
    focus_ct: Option<ControlType>,
) -> Option<ControlType> {
    if matches!(
        cursor_ct,
        Some(ControlType::Text | ControlType::Edit | ControlType::Document | ControlType::Group)
    ) {
        return cursor_ct;
    }
    if cursor_ct.is_some()
        && matches!(
            focus_ct,
            None | Some(ControlType::Document | ControlType::Window | ControlType::Pane)
        )
    {
        return cursor_ct;
    }
    focus_ct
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

    #[test]
    fn fallback_control_type_prefers_text_bearing_cursor_over_stale_focus() {
        assert_eq!(
            resolve_fallback_control_type(Some(ControlType::Text), Some(ControlType::Button)),
            Some(ControlType::Text)
        );
        assert_eq!(
            resolve_fallback_control_type(Some(ControlType::Edit), Some(ControlType::Button)),
            Some(ControlType::Edit)
        );
        assert_eq!(
            resolve_fallback_control_type(
                Some(ControlType::ScrollBar),
                Some(ControlType::Document)
            ),
            Some(ControlType::ScrollBar)
        );
        assert_eq!(
            resolve_fallback_control_type(Some(ControlType::Pane), Some(ControlType::Button)),
            Some(ControlType::Button)
        );
    }
}
