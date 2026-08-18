//! The action bar's face: a dark pill of icon buttons, PopClip-style.
//!
//! Geometry lives here too, mirrored by the estimates in [`crate::bar`]: the
//! pill is `BAR_H` logical pixels tall, every icon button a `BUTTON` square,
//! text buttons sized from their label.

use gpui::{App, Context, MouseButton, Window, div, prelude::*, px, svg};

use crate::rgba_const;

/// Bar height in logical pixels.
pub const BAR_H: f32 = 40.0;
/// Corner radius of the bar itself — PopClip-scale, the same as a button's
/// highlight, not the concentric "padding added" radius.
pub const PILL_RADIUS: f32 = 8.0;
/// Icon button hit area.
pub const BUTTON: f32 = 32.0;
/// Corner radius of a button's hover/press highlight.
pub const BUTTON_RADIUS: f32 = 8.0;
/// Pill edge padding, and the gap between neighbouring buttons.
pub const PADDING: f32 = 4.0;
pub const GAP: f32 = 2.0;

const PILL_BG: gpui::Rgba = rgba_const(0x2b2b2ef2);
const PILL_BORDER: gpui::Rgba = rgba_const(0xffffff1c);
const ICON: gpui::Rgba = rgba_const(0xf0f0f2ff);
const HOVER: gpui::Rgba = rgba_const(0xffffff24);
const PRESSED: gpui::Rgba = rgba_const(0xffffff40);
const TEXT: gpui::Rgba = rgba_const(0xeceef2f2);

/// An icon the bar knows how to draw.
///
/// The two case transforms draw a letter rather than a picture — PopClip does
/// the same, and a styled "A" says "uppercase" better than any glyph could.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Copy,
    Paste,
    Search,
    Link,
    Mail,
    Upper,
    Lower,
}

impl Icon {
    pub fn path(self) -> Option<&'static str> {
        match self {
            Self::Copy => Some("icons/copy.svg"),
            Self::Paste => Some("icons/paste.svg"),
            Self::Search => Some("icons/search.svg"),
            Self::Link => Some("icons/link.svg"),
            Self::Mail => Some("icons/mail.svg"),
            Self::Upper | Self::Lower => None,
        }
    }

    pub fn glyph(self) -> Option<char> {
        match self {
            Self::Upper => Some('A'),
            Self::Lower => Some('a'),
            _ => None,
        }
    }
}

/// One button on the bar.
#[derive(Clone, Debug)]
pub struct BarEntry {
    pub title: String,
    pub icon: Option<Icon>,
    /// Built-in actions are drawn as icons and grouped before extension ones;
    /// extensions get text buttons, set off by a separator.
    pub builtin: bool,
    /// A visual separator line between buttons on the bar.
    pub is_separator: bool,
}

impl BarEntry {
    pub fn action(title: String, icon: Option<Icon>, builtin: bool) -> Self {
        Self {
            title,
            icon,
            builtin,
            is_separator: false,
        }
    }

    pub fn separator() -> Self {
        Self {
            title: String::new(),
            icon: None,
            builtin: false,
            is_separator: true,
        }
    }
}

/// Resolve an action's `icon` DSL string, if it names something we can draw.
pub fn named_icon(name: &str) -> Option<Icon> {
    match name.trim().to_ascii_lowercase().as_str() {
        "copy" => Some(Icon::Copy),
        "paste" => Some(Icon::Paste),
        "search" => Some(Icon::Search),
        "link" | "url" | "globe" => Some(Icon::Link),
        "mail" | "email" => Some(Icon::Mail),
        "upper" | "uppercase" => Some(Icon::Upper),
        "lower" | "lowercase" => Some(Icon::Lower),
        _ => None,
    }
}

pub struct BarView {
    entries: Vec<BarEntry>,
    on_click: Option<Box<dyn Fn(usize, &mut Window, &mut App) + 'static>>,
    /// Reports hover enter/leave per button with the button's title, so the
    /// app can park a tooltip window under the bar. (GPUI's own tooltips draw
    /// inside this window, which is exactly the size of the pill — nowhere
    /// for a tooltip to go.)
    on_hover: Option<Box<dyn Fn(Option<String>, &mut App) + 'static>>,
}

impl BarView {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            on_click: None,
            on_hover: None,
        }
    }

    pub fn set_entries(&mut self, entries: Vec<BarEntry>, cx: &mut Context<Self>) {
        self.entries = entries;
        cx.notify();
    }

    /// Wire the click handler once the owning state exists.
    pub fn set_on_click(&mut self, on_click: Box<dyn Fn(usize, &mut Window, &mut App) + 'static>) {
        self.on_click = Some(on_click);
    }

    /// Wire the hover reporter once the owning state exists.
    pub fn set_on_hover(&mut self, on_hover: Box<dyn Fn(Option<String>, &mut App) + 'static>) {
        self.on_hover = Some(on_hover);
    }
}

impl Render for BarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut pill = div()
            .size_full()
            .flex()
            .items_center()
            .px(px(PADDING))
            .gap(px(GAP))
            .rounded(px(PILL_RADIUS))
            .bg(PILL_BG)
            .border_1()
            .border_color(PILL_BORDER);

        let mut btn_idx = 0;
        for entry in self.entries.clone().iter() {
            if entry.is_separator {
                pill = pill.child(
                    div()
                        .h(px(18.0))
                        .w(px(1.0))
                        .bg(rgba_const(0xffffff28))
                        .mx(px(2.0)),
                );
            } else {
                pill = pill.child(self.button(btn_idx, entry, cx));
                btn_idx += 1;
            }
        }

        pill
    }
}

impl BarView {
    /// Render one clickable action button.
    ///
    /// `button_index` represents the zero-based index among active clickable buttons
    /// (excluding visual separators), which maps 1:1 to the live button action handlers.
    fn button(
        &self,
        button_index: usize,
        entry: &BarEntry,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let title = entry.title.clone();
        let hover_title = title.clone();
        let base = div()
            .id(("bar-button", button_index))
            .h(px(BUTTON))
            .rounded(px(BUTTON_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(HOVER))
            .active(|s| s.bg(PRESSED))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if let Some(on_hover) = &this.on_hover {
                    let t = hovered.then(|| hover_title.clone());
                    on_hover(t, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if let Some(on_click) = &this.on_click {
                        on_click(button_index, window, cx);
                    }
                }),
            );

        match entry.icon {
            Some(icon) => {
                let content: gpui::AnyElement = if let Some(path) = icon.path() {
                    svg()
                        .path(path)
                        .size(px(17.0))
                        .text_color(ICON)
                        .into_any_element()
                } else {
                    // The case glyphs: the letter itself, semibold.
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(ICON)
                        .child(icon.glyph().unwrap_or('?').to_string())
                        .into_any_element()
                };
                base.size(px(BUTTON)).child(content)
            }
            None => base
                .px(px(9.0))
                .text_size(px(13.0))
                .text_color(TEXT)
                .child(title),
        }
    }
}

/// Estimated on-screen width of the bar holding these entries, logical pixels.
///
/// A deliberate mirror of the layout above, kept as an estimate because the
/// window must be sized *before* it is placed — see [`crate::bar::Bar`].
pub fn estimate_width(entries: &[BarEntry]) -> f32 {
    let mut width = PADDING * 2.0;
    for (i, entry) in entries.iter().enumerate() {
        if i > 0 {
            width += GAP;
        }
        if entry.is_separator {
            width += 5.0;
        } else {
            width += match entry.icon {
                Some(_) => BUTTON,
                None => text_width(&entry.title),
            };
        }
    }
    width.max(48.0)
}

fn text_width(label: &str) -> f32 {
    // CJK glyphs are near-square at this size; counting them double is the
    // conservative direction — under-counting would clip the last button.
    let units: f32 = label
        .chars()
        .map(|c| if (c as u32) > 0x2E80 { 2.0 } else { 1.0 })
        .sum();
    units * 7.0 + 18.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_separator_bar_entry() {
        let sep = BarEntry::separator();
        assert!(sep.is_separator);
        assert_eq!(sep.title, "");
        assert_eq!(sep.icon, None);

        let act = BarEntry::action("Copy".into(), Some(Icon::Copy), true);
        assert!(!act.is_separator);
        assert_eq!(act.title, "Copy");
    }

    #[test]
    fn test_estimate_width_with_separator() {
        let entries = vec![
            BarEntry::action("Copy".into(), Some(Icon::Copy), true),
            BarEntry::separator(),
            BarEntry::action("Paste".into(), Some(Icon::Paste), true),
        ];
        let width = estimate_width(&entries);
        let expected = PADDING * 2.0 + BUTTON + GAP + 5.0 + GAP + BUTTON;
        assert_eq!(width, expected);
    }
}
