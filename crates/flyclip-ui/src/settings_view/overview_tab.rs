//! Overview Tab Page for Settings View.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px, svg};

use crate::rgba_const;

use super::SettingsView;
use super::types::{ExtensionActionInfo, SettingsTooltip};

impl SettingsView {
    pub(crate) fn overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let enabled_exts = self.extensions.iter().filter(|e| e.enabled).count();
        let total_exts = self.extensions.len();

        let stat_card = |icon: &'static str, label: String, tooltip_text: String, value: String| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .p(px(14.0))
                .bg(t.card_bg)
                .border_1()
                .border_color(t.card_border)
                .rounded(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(t.text_secondary)
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .id("stat-ext-info")
                                        .tooltip(move |_window, cx| {
                                            cx.new(|_| SettingsTooltip::new(tooltip_text.clone()))
                                                .into()
                                        })
                                        .size(px(18.0))
                                        .rounded(px(4.0))
                                        .hover(|h| h.bg(t.hover_overlay))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/info.svg")
                                                .size(px(12.0))
                                                .text_color(t.text_muted),
                                        ),
                                ),
                        )
                        .child(
                            svg()
                                .path(icon)
                                .size(px(16.0))
                                .text_color(t.accent)
                                .flex_shrink_0(),
                        ),
                )
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(value),
                )
        };

        let toggle_card =
            |id_str: &'static str,
             label: String,
             desc: String,
             enabled: bool,
             callback: Box<dyn Fn(&mut Self, &mut Context<Self>) + 'static>| {
                div()
                    .id(gpui::SharedString::from(format!(
                        "overview-toggle-{id_str}"
                    )))
                    .flex_1()
                    .min_w(px(0.0))
                    .p(px(14.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|h| h.bg(t.hover_overlay))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            callback(this, cx);
                        }),
                    )
                    // Row 1: Label + Info Tooltip Button
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!("info-btn-{id_str}")))
                                    .tooltip(move |_window, cx| {
                                        cx.new(|_| SettingsTooltip::new(desc.clone())).into()
                                    })
                                    .size(px(18.0))
                                    .rounded(px(4.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .path("icons/info.svg")
                                            .size(px(12.0))
                                            .text_color(t.text_muted),
                                    ),
                            ),
                    )
                    // Row 2: Toggle Switch (left) + Status Text (right)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.render_switch(enabled))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(if enabled {
                                        t.text_primary
                                    } else {
                                        t.text_muted
                                    })
                                    .child(if enabled { i.enabled() } else { i.disabled() }),
                            ),
                    )
            };

        let mock_icon_btn = |path: &'static str| {
            div()
                .size(px(32.0))
                .rounded(px(8.0))
                .hover(|h| h.bg(rgba_const(0xffffff24)))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(path)
                        .size(px(17.0))
                        .text_color(rgba_const(0xf0f0f2ff)),
                )
        };

        let mock_glyph_btn = |glyph: char| {
            div()
                .size(px(32.0))
                .rounded(px(8.0))
                .hover(|h| h.bg(rgba_const(0xffffff24)))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgba_const(0xf0f0f2ff))
                        .child(glyph.to_string()),
                )
        };

        let mock_text_btn = |label: String| {
            div()
                .h(px(32.0))
                .px(px(9.0))
                .rounded(px(8.0))
                .hover(|h| h.bg(rgba_const(0xffffff24)))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgba_const(0xeceef2f2))
                .child(label)
        };

        let mock_separator = || {
            div()
                .h(px(18.0))
                .w(px(1.0))
                .bg(rgba_const(0xffffff28))
                .mx(px(2.0))
                .into_any_element()
        };

        let render_preview_btn = |act: &ExtensionActionInfo| -> gpui::AnyElement {
            if let Some(icon_str) = act.icon_name.as_deref() {
                if let Some(icon) = crate::bar_view::named_icon(icon_str) {
                    if let Some(path) = icon.path() {
                        return mock_icon_btn(path).into_any_element();
                    } else if let Some(glyph) = icon.glyph() {
                        return mock_glyph_btn(glyph).into_any_element();
                    }
                }
            }
            mock_text_btn(act.title.clone()).into_any_element()
        };

        let collapse_preview = |raw: Vec<Option<gpui::AnyElement>>| -> Vec<gpui::AnyElement> {
            let mut result = Vec::new();
            let mut prev_was_sep = true;
            for item in raw {
                match item {
                    None => {
                        if !prev_was_sep {
                            result.push(mock_separator());
                            prev_was_sep = true;
                        }
                    }
                    Some(btn) => {
                        result.push(btn);
                        prev_was_sep = false;
                    }
                }
            }
            if prev_was_sep && !result.is_empty() {
                result.pop();
            }
            result
        };

        // 1. Collect all enabled actions and separators in their EXACT live user-configured order
        let mut raw_selection = Vec::new();
        for ext in self
            .extensions
            .iter()
            .filter(|e| (e.enabled || e.is_separator()) && !e.failed)
        {
            if ext.is_separator() {
                raw_selection.push(None);
            } else {
                for act in &ext.actions {
                    raw_selection.push(Some(render_preview_btn(act)));
                }
            }
        }
        let selection_buttons = collapse_preview(raw_selection);

        // 2. Collect paste actions and separators in their EXACT live user-configured order
        let mut raw_hold = Vec::new();
        for ext in self
            .extensions
            .iter()
            .filter(|e| (e.enabled || e.is_separator()) && !e.failed)
        {
            if ext.is_separator() {
                raw_hold.push(None);
            } else {
                for act in &ext.actions {
                    if act.is_paste {
                        raw_hold.push(Some(render_preview_btn(act)));
                    }
                }
            }
        }
        let hold_buttons = collapse_preview(raw_hold);

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(self.page_title(i.overview_title()))
            .child(
                // 3 Top Cards: Auto-Trigger Toggle Card, Hold-Trigger Toggle Card, Extension Count Card
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.0))
                    // Card 1: Auto Text Selection Toggle Card
                    .child(toggle_card(
                        "auto",
                        i.auto_trigger_label(),
                        i.auto_trigger_desc(),
                        self.auto_trigger,
                        Box::new(|this, cx| (this.on_toggle_auto)(cx)),
                    ))
                    // Card 2: Hold Trigger Toggle Card
                    .child(toggle_card(
                        "hold",
                        i.hold_trigger_label(),
                        i.hold_trigger_desc(),
                        self.hold_trigger,
                        Box::new(|this, cx| (this.on_toggle_hold)(cx)),
                    ))
                    // Card 3: Mounted Extensions Count Card
                    .child(stat_card(
                        "icons/extensions.svg",
                        i.stat_extensions(),
                        i.ext_active(),
                        format!("{enabled_exts} / {total_exts}"),
                    )),
            )
            .child(
                // 1. Text Selection Mode Preview Card
                div()
                    .p(px(16.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(i.preview_selection_title()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(i.preview_selection_desc()),
                            ),
                    )
                    .child(
                        div()
                            .py(px(16.0))
                            .rounded(px(8.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if selection_buttons.is_empty() {
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.text_muted)
                                    .child(i.no_active_extensions())
                                    .into_any_element()
                            } else {
                                div()
                                    .h(px(40.0))
                                    .px(px(4.0))
                                    .bg(rgba_const(0x2b2b2ef2))
                                    .border_1()
                                    .border_color(rgba_const(0xffffff1c))
                                    .rounded(px(8.0))
                                    .shadow_lg()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .children(selection_buttons)
                                    .into_any_element()
                            }),
                    ),
            )
            .child(
                // 2. Long-Press / Paste Mode Preview Card
                div()
                    .p(px(16.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(i.preview_hold_title()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(i.preview_hold_desc()),
                            ),
                    )
                    .child(
                        div()
                            .py(px(16.0))
                            .rounded(px(8.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if hold_buttons.is_empty() {
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.text_muted)
                                    .child(i.no_active_paste_extensions())
                                    .into_any_element()
                            } else {
                                div()
                                    .h(px(40.0))
                                    .px(px(4.0))
                                    .bg(rgba_const(0x2b2b2ef2))
                                    .border_1()
                                    .border_color(rgba_const(0xffffff1c))
                                    .rounded(px(8.0))
                                    .shadow_lg()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .children(hold_buttons)
                                    .into_any_element()
                            }),
                    ),
            )
    }
}
