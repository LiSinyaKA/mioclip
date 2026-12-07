//! Extension Custom Icon / Appearance Dialog Overlay.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px, svg};

use crate::i18n::Language;
use crate::rgba_const;

use super::super::SettingsView;
use super::super::types::{CustomIconDialogState, SettingsTooltip};

impl SettingsView {
    pub(crate) fn custom_icon_dialog_overlay(
        &self,
        state: &CustomIconDialogState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;
        let ext_index = state.ext_index;
        let use_icon = state.use_icon;
        let selected_icon_id = state.selected_icon_id.clone();
        let ext_name = state.ext_name.clone();
        let original_title = state.original_title.clone();

        // Live preview button
        let preview_button: gpui::AnyElement = if use_icon {
            let icon = crate::bar_view::named_icon(&selected_icon_id)
                .unwrap_or(crate::bar_view::Icon::Translate);
            let content: gpui::AnyElement = if let Some(path) = icon.path() {
                svg()
                    .path(path)
                    .size(px(17.0))
                    .text_color(crate::bar_view::ICON)
                    .into_any_element()
            } else {
                div()
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(crate::bar_view::ICON)
                    .child(icon.glyph().unwrap_or('?').to_string())
                    .into_any_element()
            };
            div()
                .size(px(crate::bar_view::BUTTON))
                .rounded(px(crate::bar_view::BUTTON_RADIUS))
                .flex()
                .items_center()
                .justify_center()
                .bg(crate::bar_view::PILL_BG)
                .border_1()
                .border_color(crate::bar_view::PILL_BORDER)
                .child(content)
                .into_any_element()
        } else {
            div()
                .h(px(crate::bar_view::BUTTON))
                .px(px(9.0))
                .rounded(px(crate::bar_view::BUTTON_RADIUS))
                .flex()
                .items_center()
                .justify_center()
                .bg(crate::bar_view::PILL_BG)
                .border_1()
                .border_color(crate::bar_view::PILL_BORDER)
                .text_size(px(13.0))
                .text_color(crate::bar_view::TEXT)
                .child(original_title)
                .into_any_element()
        };

        div()
            .id("custom-icon-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.custom_icon_dialog = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("custom-icon-dialog-modal")
                    .w(px(520.0))
                    .max_h(px(640.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        // Header
                        div()
                            .p(px(18.0))
                            .border_b_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .size(px(36.0))
                                            .rounded(px(8.0))
                                            .bg(t.accent_subtle)
                                            .border_1()
                                            .border_color(t.accent)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .path("icons/palette.svg")
                                                    .size(px(18.0))
                                                    .text_color(t.accent),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(15.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(i.dialog_appearance_title()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(t.text_muted)
                                                    .child(ext_name),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(28.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(14.0))
                                    .text_color(t.text_muted)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.custom_icon_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("✕"),
                            ),
                    )
                    .child(
                        // Body
                        div()
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                // Compact Horizontal Live Preview Strip
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div().flex().items_center().gap(px(6.0)).child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.text_secondary)
                                                .child(i.dialog_preview()),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .px(px(crate::bar_view::PADDING))
                                            .h(px(crate::bar_view::BAR_H))
                                            .rounded(px(crate::bar_view::PILL_RADIUS))
                                            .bg(crate::bar_view::PILL_BG)
                                            .border_1()
                                            .border_color(crate::bar_view::PILL_BORDER)
                                            .child(preview_button),
                                    ),
                            )
                            .child(
                                // Mode Selector Cards
                                div()
                                    .flex()
                                    .gap(px(10.0))
                                    .child(
                                        // Text Title Mode
                                        div()
                                            .flex_1()
                                            .p(px(10.0))
                                            .rounded(px(8.0))
                                            .bg(if !use_icon {
                                                t.accent_subtle
                                            } else {
                                                t.card_bg
                                            })
                                            .border_1()
                                            .border_color(if !use_icon {
                                                t.accent
                                            } else {
                                                t.card_border
                                            })
                                            .cursor_pointer()
                                            .hover(|h| h.border_color(t.accent))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(state) =
                                                        &mut this.custom_icon_dialog
                                                    {
                                                        state.use_icon = false;
                                                        cx.notify();
                                                    }
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(if !use_icon {
                                                        t.accent
                                                    } else {
                                                        t.text_primary
                                                    })
                                                    .flex().items_center().gap(px(5.)).child(crate::assets::ui_icon("icons/type.svg", 15., t.text_secondary)).child(i.dialog_mode_text()),
                                            )
                                            .child(
                                                div()
                                                    .mt(px(2.0))
                                                    .text_size(px(11.0))
                                                    .text_color(t.text_muted)
                                                    .child(i.dialog_mode_text_desc()),
                                            ),
                                    )
                                    .child(
                                        // Icon Mode
                                        div()
                                            .flex_1()
                                            .p(px(10.0))
                                            .rounded(px(8.0))
                                            .bg(if use_icon { t.accent_subtle } else { t.card_bg })
                                            .border_1()
                                            .border_color(if use_icon {
                                                t.accent
                                            } else {
                                                t.card_border
                                            })
                                            .cursor_pointer()
                                            .hover(|h| h.border_color(t.accent))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(state) =
                                                        &mut this.custom_icon_dialog
                                                    {
                                                        state.use_icon = true;
                                                        cx.notify();
                                                    }
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(if use_icon {
                                                        t.accent
                                                    } else {
                                                        t.text_primary
                                                    })
                                                    .flex().items_center().gap(px(5.)).child(crate::assets::ui_icon("icons/palette.svg", 15., t.text_secondary)).child(i.dialog_mode_icon()),
                                            )
                                            .child(
                                                div()
                                                    .mt(px(2.0))
                                                    .text_size(px(11.0))
                                                    .text_color(t.text_muted)
                                                    .child(i.dialog_mode_icon_desc()),
                                            ),
                                    ),
                            )
                            .children(if use_icon {
                                Some(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.text_secondary)
                                                .child(i.dialog_icon_library()),
                                        )
                                        .child(
                                            // Icon Grid (scrollable)
                                            div()
                                                .id("custom-icon-library-scroll-grid")
                                                .h(px(195.0))
                                                .overflow_y_scroll()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(8.0))
                                                .p(px(10.0))
                                                .rounded(px(8.0))
                                                .bg(t.bg)
                                                .border_1()
                                                .border_color(t.card_border)
                                                .children(
                                                    crate::bar_view::LIBRARY_ICONS.iter().map(
                                                        |lib_icon| {
                                                            let is_selected =
                                                                selected_icon_id == lib_icon.id;
                                                            let icon_id = lib_icon.id.to_string();
                                                            let icon_name =
                                                                if self.language == Language::Zh {
                                                                    lib_icon.name_zh
                                                                } else {
                                                                    lib_icon.name_en
                                                                };
                                                            let icon_elem: gpui::AnyElement =
                                                                if let Some(path) =
                                                                    lib_icon.icon.path()
                                                                {
                                                                    svg()
                                                                        .path(path)
                                                                        .size(px(18.0))
                                                                        .text_color(
                                                                            if is_selected {
                                                                                t.accent
                                                                            } else {
                                                                                t.text_primary
                                                                            },
                                                                        )
                                                                        .into_any_element()
                                                                } else {
                                                                    div()
                                                                    .text_size(px(15.0))
                                                                    .font_weight(
                                                                        gpui::FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(if is_selected {
                                                                        t.accent
                                                                    } else {
                                                                        t.text_primary
                                                                    })
                                                                    .child(
                                                                        lib_icon
                                                                            .icon
                                                                            .glyph()
                                                                            .unwrap_or('?')
                                                                            .to_string(),
                                                                    )
                                                                    .into_any_element()
                                                                };

                                                            div()
                                                                .id(gpui::SharedString::from(
                                                                    format!(
                                                                        "custom-icon-btn-{icon_id}"
                                                                    ),
                                                                ))
                                                                .size(px(40.0))
                                                                .rounded(px(8.0))
                                                                .bg(if is_selected {
                                                                    t.accent_subtle
                                                                } else {
                                                                    t.card_bg
                                                                })
                                                                .border_1()
                                                                .border_color(if is_selected {
                                                                    t.accent
                                                                } else {
                                                                    t.card_border
                                                                })
                                                                .hover(|h| {
                                                                    h.border_color(t.accent)
                                                                        .bg(t.card_hover)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .tooltip(move |_window, cx| {
                                                                    cx.new(|_| {
                                                                        SettingsTooltip::new(
                                                                            icon_name.to_string(),
                                                                        )
                                                                    })
                                                                    .into()
                                                                })
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            if let Some(state) =
                                                                            &mut this
                                                                                .custom_icon_dialog
                                                                            {
                                                                                state.selected_icon_id =
                                                                                    icon_id.clone();
                                                                                cx.notify();
                                                                            }
                                                                        },
                                                                    ),
                                                                )
                                                                .child(icon_elem)
                                                        },
                                                    ),
                                                ),
                                        ),
                                )
                            } else {
                                None
                            }),
                    )
                    .child(
                        // Footer
                        div()
                            .p(px(16.0))
                            .border_t_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                // Reset button
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.custom_icon_dialog = None;
                                            (this.on_set_extension_icon)(ext_index, None, cx);
                                            cx.notify();
                                        }),
                                    )
                                    .child(i.dialog_reset()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        // Cancel button
                                        div()
                                            .px(px(14.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .bg(t.bg)
                                            .border_1()
                                            .border_color(t.card_border)
                                            .hover(|h| h.bg(t.hover_overlay))
                                            .cursor_pointer()
                                            .text_size(px(12.5))
                                            .text_color(t.text_primary)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.custom_icon_dialog = None;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(i.dialog_cancel()),
                                    )
                                    .child(
                                        // Save button
                                        div()
                                            .px(px(16.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .bg(t.primary_action)
                                            .hover(|h| h.bg(t.primary_action_hover))
                                            .cursor_pointer()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(gpui::white())
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    let override_val = if use_icon {
                                                        Some(selected_icon_id.clone())
                                                    } else {
                                                        Some(
                                                            crate::bar_view::CUSTOM_ICON_TEXT
                                                                .to_string(),
                                                        )
                                                    };
                                                    this.custom_icon_dialog = None;
                                                    (this.on_set_extension_icon)(
                                                        ext_index,
                                                        override_val,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                }),
                                            )
                                            .child(i.dialog_save()),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
