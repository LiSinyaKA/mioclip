//! Extensions Management Tab Page for Settings View.

use gpui::{Context, IntoElement, MouseButton, Window, div, prelude::*, px, svg};

use crate::rgba_const;

use super::SettingsView;
use super::types::{ExtensionKind, SettingsTooltip};

impl SettingsView {
    pub(crate) fn extensions_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme.clone();
        let i = self.i18n;

        use gpui_kit::component::input::{Input, InputEvent, InputState};
        let placeholder = i.search_placeholder();
        let search = if let Some(state) = self.search_input.as_ref() {
            if state.read(cx).presentation().placeholder().as_ref() != placeholder {
                state.update(cx, |state, cx| {
                    state.set_placeholder(placeholder, window, cx)
                });
            }
            state.clone()
        } else {
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            self.search_input = Some(state.clone());
            state
        };
        let query = search.read(cx).value().trim().to_lowercase();

        let mut matching_indices = Vec::new();
        for (index, row) in self.extensions.iter().enumerate() {
            if !query.is_empty() {
                let match_name = row.name.to_lowercase().contains(&query);
                let match_detail = row.detail.to_lowercase().contains(&query);
                if !match_name && !match_detail {
                    continue;
                }
            }
            matching_indices.push(index);
        }

        let mut list = div().flex().flex_col().gap(px(10.0));

        for &index in matching_indices.iter() {
            // Show drop indicator before this card
            if let Some(hover_idx) = self.drag_hover_index {
                if hover_idx == index {
                    list = list.child(div().h(px(3.0)).w_full().bg(t.accent).rounded(px(2.0)));
                }
            }

            list = list.child(self.extension_card(index, window, cx));
        }

        // Drop indicator at the end
        if let Some(hover_idx) = self.drag_hover_index {
            if hover_idx >= self.extensions.len() {
                list = list.child(div().h(px(3.0)).w_full().bg(t.accent).rounded(px(2.0)));
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-add-separator")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.border_color(t.card_border_hover))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(t.text_primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_add_separator)(cx);
                                        }),
                                    )
                                    .child(crate::assets::ui_icon(
                                        "icons/plus.svg",
                                        15.0,
                                        t.text_secondary,
                                    ))
                                    .child(i.add_separator()),
                            )
                            .child(
                                div()
                                    .id("btn-open-ext-folder")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.border_color(t.card_border_hover))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(t.text_primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_open_extensions)(cx);
                                        }),
                                    )
                                    .child(crate::assets::ui_icon(
                                        "icons/folder.svg",
                                        15.0,
                                        t.text_secondary,
                                    ))
                                    .child(i.open_ext_folder()),
                            )
                            .child({
                                let market_url = i.extension_market_url();
                                div()
                                    .id("btn-explore-market")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(t.primary_action)
                                    .hover(|h| h.bg(t.primary_action_hover))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgba_const(0xffffffff))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, _| {
                                            let _ = flyclip_exec::open_url(market_url);
                                        }),
                                    )
                                    .child(crate::assets::ui_icon(
                                        "icons/rocket.svg",
                                        15.0,
                                        crate::rgba_const(0xffffffff),
                                    ))
                                    .child(i.visit_ext_market())
                            }),
                    ),
            )
            .child(
                div()
                    .on_key_down(cx.listener({
                        let search = search.clone();
                        move |_, event: &gpui::KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                search.update(cx, |state, cx| state.set_value("", window, cx));
                                cx.notify();
                            }
                        }
                    }))
                    .child(Input::new(&search).cleanable(true)),
            )
            .child(list)
    }

    pub(crate) fn extension_card(
        &mut self,
        index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = self.theme.clone();
        let i = self.i18n;

        let Some(row) = self.extensions.get(index).cloned() else {
            return div().into_any_element();
        };

        let has_options = !row.options.is_empty();
        let enabled = row.enabled;
        let is_builtin = row.is_builtin();
        let is_online = row.is_online();
        let is_sep = row.is_separator();

        let tag_label = match row.kind {
            ExtensionKind::Builtin => i.tag_builtin(),
            ExtensionKind::Online { .. } => i.tag_online(),
            ExtensionKind::Local => i.tag_local(),
            ExtensionKind::Separator => i.tag_separator(),
        };

        // Check if this card is being dragged
        let is_dragging = self.dragging_extension == Some(index);

        let card_container = div()
            .id(gpui::SharedString::from(format!("ext-card-{index}")))
            .bg(t.card_bg)
            .border_1()
            .border_color(if is_dragging { t.accent } else { t.card_border })
            .rounded(px(10.0))
            .flex()
            .items_center()
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.dragging_extension.is_some() && this.drag_hover_index != Some(index) {
                    this.drag_hover_index = Some(index);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if let Some(from) = this.dragging_extension.take() {
                        let to = this.drag_hover_index.take().unwrap_or(index);
                        if from != to {
                            (this.on_reorder_extension)(from, to, cx);
                        }
                        this.drag_hover_index = None;
                        cx.notify();
                    }
                }),
            );

        let top_row = div()
            .h(px(54.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .flex_1()
            .min_w(px(0.0))
            .child(
                // Drag handle
                div()
                    .id(gpui::SharedString::from(format!("drag-handle-{index}")))
                    .tooltip(move |_window, cx| {
                        let label = i.drag_to_reorder();
                        cx.new(|_| SettingsTooltip::new(label)).into()
                    })
                    .flex_shrink_0()
                    .size(px(28.0))
                    .rounded(px(6.0))
                    .hover(|h| h.bg(t.hover_overlay))
                    .cursor_grab()
                    .active(|a| a.cursor_grabbing())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.5))
                    .text_color(if is_dragging { t.accent } else { t.text_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.dragging_extension = Some(index);
                            this.drag_hover_index = Some(index);
                            cx.notify();
                        }),
                    )
                    .child("⋮⋮"),
            )
            .child(
                // Extension name and tag
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(if is_sep {
                                i.separator_title()
                            } else {
                                row.name.clone()
                            }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .text_size(px(10.5))
                            .text_color(t.text_muted)
                            .child(tag_label),
                    ),
            )
            .child(
                // Right controls
                if is_sep {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!("delete-btn-{index}")))
                                .tooltip(move |_window, cx| {
                                    let label = i.delete_separator();
                                    cx.new(|_| SettingsTooltip::new(label)).into()
                                })
                                .size(px(30.0))
                                .rounded(px(6.0))
                                .hover(|h| h.bg(t.danger_subtle))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        (this.on_delete_extension)(index, cx);
                                    }),
                                )
                                .child(
                                    svg()
                                        .path("icons/trash.svg")
                                        .size(px(18.0))
                                        .text_color(t.danger),
                                ),
                        )
                } else {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .children(if has_options {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("options-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.options();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.options_dialog = Some(index);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/sliders.svg")
                                            .size(px(18.0))
                                            .text_color(t.text_secondary),
                                    ),
                            )
                        } else {
                            None
                        })
                        .children(if is_online {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("update-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.update_extension();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            (this.on_update_extension)(index, cx);
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/refresh.svg")
                                            .size(px(18.0))
                                            .text_color(t.accent),
                                    ),
                            )
                        } else {
                            None
                        })
                        .children(if !is_builtin {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("appearance-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.customize_appearance_tooltip();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.open_custom_icon_dialog(index, cx);
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/palette.svg")
                                            .size(px(18.0))
                                            .text_color(t.text_secondary),
                                    ),
                            )
                        } else {
                            None
                        })
                        .children(if !is_builtin {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("delete-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.delete_extension();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.danger_subtle))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.delete_dialog = Some(index);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/trash.svg")
                                            .size(px(18.0))
                                            .text_color(t.danger),
                                    ),
                            )
                        } else {
                            None
                        })
                        .child(
                            // Info button (shows description tooltip)
                            {
                                let anchor = std::rc::Rc::new(std::cell::Cell::new(None));
                                let measured = anchor.clone();
                                div()
                                    .on_children_prepainted(move |bounds, _, _| {
                                        measured.set(bounds.first().map(|b| {
                                            gpui::point(b.origin.x - px(6.), b.center().y)
                                        }));
                                    })
                                    .child(
                                        div()
                                            .id(gpui::SharedString::from(format!(
                                                "info-btn-{index}"
                                            )))
                                            .tooltip(move |_window, cx| {
                                                let label = i.view_details();
                                                cx.new(|_| SettingsTooltip::new(label)).into()
                                            })
                                            .size(px(30.0))
                                            .flex_shrink_0()
                                            .rounded(px(6.0))
                                            .hover(|h| h.bg(t.hover_overlay))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.showing_description = anchor
                                                        .get()
                                                        .map(|position| (index, position));
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                svg()
                                                    .path("icons/info.svg")
                                                    .size(px(18.0))
                                                    .text_color(t.text_muted),
                                            ),
                                    )
                            },
                        )
                        .child(
                            // Toggle switch - moved to rightmost position
                            div()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        (this.on_toggle_extension)(index, cx);
                                    }),
                                )
                                .child(self.render_switch(enabled)),
                        )
                },
            );

        card_container.child(top_row).into_any_element()
    }
}
