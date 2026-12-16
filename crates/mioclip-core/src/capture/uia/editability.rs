use uiautomation::UIElement;
use uiautomation::controls::ControlType;

use super::text_pattern;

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

pub(super) fn is_web_element(element: &UIElement) -> bool {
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
pub(super) fn is_web_document_element(element: &UIElement) -> bool {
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
