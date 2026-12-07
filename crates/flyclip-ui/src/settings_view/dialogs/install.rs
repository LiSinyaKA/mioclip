//! Extension Install, Delete, and Description Tooltip Dialog Overlays.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px, svg};

use crate::rgba_const;

use super::super::SettingsView;
use super::super::types::InstallDialog;

impl SettingsView {
    pub(crate) fn install_dialog_overlay(
        &self,
        dialog: &InstallDialog,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let name = dialog.name.clone();
        let id_label = dialog
            .id
            .clone()
            .unwrap_or_else(|| "com.flyclip.extension".to_string());
        let source_label = dialog.source.clone();

        div()
            .id("install-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("install-dialog-modal")
                    .w(px(460.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .p(px(24.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .size(px(42.0))
                                    .rounded(px(10.0))
                                    .bg(t.accent_subtle)
                                    .border_1()
                                    .border_color(t.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/grid.svg")
                                            .size(px(20.0))
                                            .text_color(t.accent),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(i.install_title()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(t.text_secondary)
                                            .child(i.install_warning()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .p(px(14.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .rounded(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(13.0))
                                    .child(div().text_color(t.text_secondary).child("Name"))
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(t.text_secondary).child("ID"))
                                    .child(div().text_color(t.text_muted).child(id_label)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(t.text_secondary).child("Source"))
                                    .child(div().text_color(t.accent).child(source_label)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("btn-cancel-install")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(7.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.border_color(t.card_border_hover))
                                    .cursor_pointer()
                                    .text_size(px(13.0))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_cancel_install)(cx);
                                        }),
                                    )
                                    .child(i.cancel()),
                            )
                            .child(
                                div()
                                    .id("btn-confirm-install")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(7.0))
                                    .bg(t.primary_action)
                                    .hover(|h| h.bg(t.primary_action_hover))
                                    .cursor_pointer()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgba_const(0xffffffff))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_confirm_install)(cx);
                                        }),
                                    )
                                    .child(i.confirm()),
                            ),
                    ),
            )
    }

    pub(crate) fn delete_dialog_overlay(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let ext_name = self
            .extensions
            .get(index)
            .map(|e| e.name.clone())
            .unwrap_or_default();

        div()
            .id("delete-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .w(px(400.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .p(px(22.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.danger)
                            .child(i.delete_title()),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(t.text_secondary)
                            .child(format!("{}【{}】？", i.delete_warning(), ext_name)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.delete_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(i.cancel()),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.danger)
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgba_const(0xffffffff))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.delete_dialog = None;
                                            (this.on_delete_extension)(index, cx);
                                        }),
                                    )
                                    .child(i.delete()),
                            ),
                    ),
            )
    }

    pub(crate) fn description_tooltip_overlay(
        &self,
        index: usize,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;

        let Some(row) = self.extensions.get(index) else {
            return div().into_any_element();
        };

        div()
            .id("description-tooltip-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.showing_description = None;
                    cx.notify();
                }),
            )
            .child(
                gpui::anchored()
                    .anchor(gpui::Anchor::RightCenter)
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .w(px(400.0))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(t.card_border)
                            .rounded(px(12.0))
                            .p(px(16.0))
                            .shadow_xl()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_, _, _, cx| {
                                    cx.stop_propagation();
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .justify_between()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(14.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.text_primary)
                                                    .child(row.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .text_color(t.text_secondary)
                                                    .child(row.detail.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .size(px(24.0))
                                            .rounded(px(6.0))
                                            .hover(|h| h.bg(t.hover_overlay))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(14.0))
                                            .text_color(t.text_muted)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.showing_description = None;
                                                    cx.notify();
                                                }),
                                            )
                                            .child("✕"),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
