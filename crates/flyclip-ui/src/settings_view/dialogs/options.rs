//! Extension Options Configuration Dialog Overlay.

use gpui::{Context, IntoElement, MouseButton, Window, div, prelude::*, px};

use crate::rgba_const;

use super::super::SettingsView;
use super::super::types::OptionFieldKind;

impl SettingsView {
    pub(crate) fn options_dialog_overlay(
        &mut self,
        ext_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let Some(row) = self.extensions.get(ext_index).cloned() else {
            return div().into_any_element();
        };

        div()
            .id("options-dialog-backdrop")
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
                    this.options_dialog = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("options-dialog-modal")
                    .w(px(500.0))
                    .max_h(px(600.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .child(
                        // Header
                        div()
                            .p(px(20.0))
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
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(14.0))
                                            .text_color(t.accent)
                                            .child(row.name.chars().next().unwrap_or('⚙').to_string()),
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
                                                    .child(format!("{} - {}", row.name, i.options())),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(t.text_secondary)
                                                    .child(row.detail.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-close-options")
                                    .size(px(28.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(16.0))
                                    .text_color(t.text_muted)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.options_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("✕"),
                            ),
                    )
                    .child(
                        // Options content
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .p(px(20.0))
                            .max_h(px(400.0))
                            .overflow_hidden()
                            .children({
                                let mut options_list = Vec::new();
                                for field in &row.options {
                                    let field_row = div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(field.label.clone()),
                                        )
                                        .child({
                                            let control: gpui::AnyElement = match &field.kind {
                                                OptionFieldKind::Toggle => {
                                                    let on = field.value == "1";
                                                    let id = field.id.clone();
                                                    div()
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                let new_val = if on { "0" } else { "1" };
                                                                (this.on_set_option)(
                                                                    ext_index,
                                                                    id.clone(),
                                                                    new_val.to_string(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child(self.render_switch(on))
                                                        .into_any_element()
                                                }

                                                OptionFieldKind::Choice { values, labels } => {
                                                    let opt_key = format!("{}:{}", row.id, field.id);
                                                    let is_open = self.open_option_dropdown.as_deref() == Some(&opt_key);

                                                    let selected_index = values.iter().position(|v| v == &field.value);
                                                    let current_label = selected_index
                                                        .and_then(|idx| labels.get(idx).cloned())
                                                        .unwrap_or_else(|| field.value.clone());

                                                    let mut dropdown = div()
                                                        .id(gpui::ElementId::Name(
                                                            format!("opt-dd-cnt-{ext_index}-{}", field.id).into(),
                                                        ))
                                                        .relative()
                                                        .w_full();

                                                    let opt_key_for_toggle = opt_key.clone();
                                                    let trigger = div()
                                                        .id(gpui::ElementId::Name(
                                                            format!("opt-dd-trig-{ext_index}-{}", field.id).into(),
                                                        ))
                                                        .h(px(36.0))
                                                        .px(px(12.0))
                                                        .rounded(px(8.0))
                                                        .bg(t.input_bg)
                                                        .border_1()
                                                        .border_color(if is_open { t.accent } else { t.input_border })
                                                        .hover(|h| h.border_color(t.card_border_hover))
                                                        .cursor_pointer()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(10.0))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                if this.open_option_dropdown.as_deref() == Some(&opt_key_for_toggle)
                                                                {
                                                                    this.open_option_dropdown = None;
                                                                } else {
                                                                    this.open_option_dropdown = Some(opt_key_for_toggle.clone());
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                                .text_color(t.text_primary)
                                                                .truncate()
                                                                .child(current_label),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .text_color(t.text_muted)
                                                                .child(if is_open { "▲" } else { "▼" }),
                                                        );

                                                    dropdown = dropdown.child(trigger);

                                                    if is_open {
                                                        let mut menu = div()
                                                            .id(gpui::ElementId::Name(
                                                                format!("opt-dd-menu-{ext_index}-{}", field.id).into(),
                                                            ))
                                                            .p(px(4.0))
                                                            .rounded(px(8.0))
                                                            .bg(t.card_bg)
                                                            .border_1()
                                                            .border_color(t.card_border)
                                                            .shadow_lg()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0));

                                                        for (value_index, value) in values.iter().enumerate() {
                                                            let is_selected = value == &field.value;
                                                            let label_text = labels
                                                                .get(value_index)
                                                                .cloned()
                                                                .unwrap_or_else(|| value.clone());
                                                            let val = value.clone();
                                                            let f_id = field.id.clone();

                                                            menu = menu.child(
                                                                div()
                                                                    .id(gpui::ElementId::Name(
                                                                        format!("opt-item-{ext_index}-{}-{value_index}", field.id)
                                                                            .into(),
                                                                    ))
                                                                    .px(px(10.0))
                                                                    .py(px(6.0))
                                                                    .rounded(px(6.0))
                                                                    .hover(|h| h.bg(t.hover_overlay))
                                                                    .cursor_pointer()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.open_option_dropdown = None;
                                                                            (this.on_set_option)(
                                                                                ext_index,
                                                                                f_id.clone(),
                                                                                val.clone(),
                                                                                cx,
                                                                            );
                                                                            cx.notify();
                                                                        }),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_size(px(13.0))
                                                                            .font_weight(if is_selected {
                                                                                gpui::FontWeight::BOLD
                                                                            } else {
                                                                                gpui::FontWeight::NORMAL
                                                                            })
                                                                            .text_color(if is_selected {
                                                                                t.accent
                                                                            } else {
                                                                                t.text_primary
                                                                            })
                                                                            .child(label_text),
                                                                    )
                                                                    .children(if is_selected {
                                                                        Some(
                                                                            div()
                                                                                .text_size(px(12.0))
                                                                                .text_color(t.accent)
                                                                                .child("✓"),
                                                                        )
                                                                    } else {
                                                                        None
                                                                    }),
                                                            );
                                                        }

                                                        dropdown = dropdown.child(
                                                            gpui::deferred(
                                                                div()
                                                                    .absolute()
                                                                    .top_full()
                                                                    .left_0()
                                                                    .mt(px(4.0))
                                                                    .w_full()
                                                                    .child(menu),
                                                            )
                                                            .with_priority(1),
                                                        );
                                                    }

                                                    dropdown.into_any_element()
                                                }

                                                OptionFieldKind::Text { .. } | OptionFieldKind::Secret => {
                                                    let is_secret = matches!(field.kind, OptionFieldKind::Secret);
                                                    let opt_key = format!("{}:{}", row.id, field.id);
                                                    let not_set_str = i.hotkey_status_disabled();

                                                    let input_entity = if let Some(existing) = self.option_inputs.get(&opt_key) {
                                                        let current_val = existing.read(cx).text().to_string();
                                                        if existing.read(cx).is_secret != is_secret {
                                                            existing.update(cx, |input, cx| {
                                                                input.set_secret(is_secret, cx);
                                                            });
                                                        }
                                                        if !existing.read(cx).focus_handle.is_focused(window)
                                                            && current_val != field.value
                                                        {
                                                            existing.update(cx, |input, cx| {
                                                                input.set_text_silent(field.value.clone(), cx);
                                                            });
                                                        }
                                                        existing.clone()
                                                    } else {
                                                        let val = field.value.clone();
                                                        let entity = cx.new(|cx| {
                                                            let mut ti = crate::text_input::TextInput::new(not_set_str, cx);
                                                            ti.set_secret(is_secret, cx);
                                                            ti.set_text_silent(val, cx);
                                                            ti
                                                        });
                                                        let ext_idx = ext_index;
                                                        let f_id = field.id.clone();
                                                        cx.subscribe(
                                                            &entity,
                                                            move |this, _, event: &crate::text_input::TextInputEvent, cx| {
                                                                if let crate::text_input::TextInputEvent::Change(text) = event {
                                                                    (this.on_set_option)(ext_idx, f_id.clone(), text.clone(), cx);
                                                                }
                                                            },
                                                        )
                                                        .detach();
                                                        self.option_inputs.insert(opt_key.clone(), entity.clone());
                                                        entity
                                                    };

                                                    let is_focused = input_entity.read(cx).focus_handle.is_focused(window);
                                                    let focus_handle = input_entity.read(cx).focus_handle.clone();
                                                    let input_for_click = input_entity.clone();
                                                    let input_for_key = input_entity.clone();

                                                    div()
                                                        .id(gpui::ElementId::Name(
                                                            format!("opt-input-box-{ext_index}-{}", field.id).into(),
                                                        ))
                                                        .track_focus(&focus_handle)
                                                        .w_full()
                                                        .h(px(36.0))
                                                        .px(px(12.0))
                                                        .bg(t.input_bg)
                                                        .border_1()
                                                        .border_color(if is_focused { t.accent } else { t.input_border })
                                                        .rounded(px(8.0))
                                                        .cursor_text()
                                                        .flex()
                                                        .items_center()
                                                        .text_size(px(13.0))
                                                        .text_color(t.text_primary)
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |_this, event: &gpui::MouseDownEvent, window, cx| {
                                                                input_for_click.update(cx, |inp, cx| {
                                                                    inp.focus_handle.focus(window, cx);
                                                                    inp.start_blink(cx);
                                                                    inp.on_mouse_down(event.position, cx);
                                                                });
                                                            }),
                                                        )
                                                        .on_key_down(cx.listener(
                                                            move |_this, event: &gpui::KeyDownEvent, window, cx| {
                                                                input_for_key.update(cx, |inp, cx| {
                                                                    inp.handle_key_down(event, window, cx);
                                                                });
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .flex()
                                                                .items_center()
                                                                .child(input_entity.clone()),
                                                        )
                                                        .into_any_element()
                                                }
                                            };
                                            control
                                        });

                                    options_list.push(field_row.into_any_element());
                                }
                                options_list
                            }),
                    ),
            )
            .into_any_element()
    }
}
