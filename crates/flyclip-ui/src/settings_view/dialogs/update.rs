//! Software Update Dialog Overlay.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px, svg};

use crate::rgba_const;

use super::super::SettingsView;
use super::super::types::UpdateDialogState;

impl SettingsView {
    pub(crate) fn update_dialog_overlay(
        &self,
        state: &UpdateDialogState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let content = match state {
            UpdateDialogState::UpdateAvailable {
                current_version,
                latest_version,
                release_notes,
                html_url,
                installer_url,
                portable_url,
                is_portable,
            } => {
                let html_url_clone = html_url.clone();
                let inst_url_clone = installer_url.clone();
                let port_url_clone = portable_url.clone();
                let latest_ver_clone = latest_version.clone();
                let is_port = *is_portable;

                div()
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
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/sparkles.svg")
                                            .size(px(22.0))
                                            .text_color(t.accent),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(16.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(i.update_found_new()),
                                            )
                                            .children(if is_port {
                                                Some(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(4.0))
                                                        .bg(t.accent_subtle)
                                                        .text_size(px(11.0))
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(t.accent)
                                                        .child(i.update_portable_mode_badge()),
                                                )
                                            } else {
                                                None
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(t.text_secondary)
                                            .child(format!(
                                                "v{} → v{}",
                                                current_version, latest_version
                                            )),
                                    ),
                            ),
                    )
                    .children(if is_port {
                        Some(
                            div()
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(t.bg)
                                .border_1()
                                .border_color(t.card_border)
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .child(i.update_portable_mode_desc()),
                        )
                    } else {
                        None
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(i.update_release_notes()),
                            )
                            .child(
                                div()
                                    .id("update-notes-scroll")
                                    .p(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .max_h(px(160.0))
                                    .overflow_y_scroll()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(if release_notes.trim().is_empty() {
                                        i.update_no_release_notes()
                                    } else {
                                        release_notes.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .items_center()
                            .gap(px(10.0))
                            .pt(px(6.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.update_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(i.update_later()),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_primary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            (this.on_open_release_url)(html_url_clone.clone(), cx);
                                        }),
                                    )
                                    .child(i.update_open_release_page()),
                            )
                            .children(if is_port {
                                let download_target =
                                    port_url_clone.unwrap_or_else(|| html_url.clone());
                                Some(
                                    div()
                                        .px(px(14.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(t.primary_action)
                                        .hover(|h| h.bg(t.primary_action_hover))
                                        .cursor_pointer()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgba_const(0xffffffff))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                (this.on_open_release_url)(
                                                    download_target.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(i.update_download_portable_zip()),
                                )
                            } else {
                                inst_url_clone.map(|inst_url| {
                                    div()
                                        .px(px(14.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(t.primary_action)
                                        .hover(|h| h.bg(t.primary_action_hover))
                                        .cursor_pointer()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgba_const(0xffffffff))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                (this.on_download_update)(
                                                    inst_url.clone(),
                                                    latest_ver_clone.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(i.update_update_now())
                                })
                            }),
                    )
            }
            UpdateDialogState::Downloading {
                latest_version,
                percent,
                status,
            } => {
                let pct = percent.unwrap_or(0.0).clamp(0.0, 1.0);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child(format!(
                                        "{} (v{})",
                                        i.update_downloading(),
                                        latest_version
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.accent)
                                    .child(format!("{:.0}%", pct * 100.0)),
                            ),
                    )
                    .child(
                        div()
                            .h(px(8.0))
                            .w_full()
                            .rounded(px(4.0))
                            .bg(t.input_border)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(pct))
                                    .rounded(px(4.0))
                                    .bg(t.accent),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_secondary)
                            .child(status.clone()),
                    )
            }
            UpdateDialogState::ReadyToInstall { installer_path } => {
                let path_clone = installer_path.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                svg()
                                    .path("icons/check.svg")
                                    .size(px(24.0))
                                    .text_color(t.success),
                            )
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child(i.update_install_and_restart()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_secondary)
                            .child(i.update_ready_to_install_desc()),
                    )
                    .child(
                        div().flex().justify_end().gap(px(10.0)).child(
                            div()
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(t.success)
                                .cursor_pointer()
                                .text_size(px(12.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgba_const(0xffffffff))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        (this.on_install_update)(path_clone.clone(), cx);
                                    }),
                                )
                                .child(i.update_install_and_restart()),
                        ),
                    )
            }
            UpdateDialogState::UpToDate { version } => div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .items_center()
                .child(
                    div()
                        .size(px(48.0))
                        .rounded(px(24.0))
                        .bg(t.success_subtle)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path("icons/check.svg")
                                .size(px(24.0))
                                .text_color(t.success),
                        ),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(i.update_already_latest()),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(format!("FlyClip v{}", version)),
                )
                .child(
                    div()
                        .px(px(16.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(t.primary_action)
                        .hover(|h| h.bg(t.primary_action_hover))
                        .cursor_pointer()
                        .text_size(px(12.5))
                        .text_color(rgba_const(0xffffffff))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.update_dialog = None;
                                cx.notify();
                            }),
                        )
                        .child(i.confirm()),
                ),
            UpdateDialogState::Error(err) => div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            svg()
                                .path("icons/error.svg")
                                .size(px(22.0))
                                .text_color(t.danger),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.danger)
                                .child(i.update_failed()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_secondary)
                        .child(err.clone()),
                )
                .child(
                    div().flex().justify_end().child(
                        div()
                            .px(px(14.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(t.card_border)
                            .hover(|h| h.bg(t.hover_overlay))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .text_color(t.text_secondary)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.update_dialog = None;
                                    cx.notify();
                                }),
                            )
                            .child(i.cancel()),
                    ),
                ),
        };

        div()
            .id("update-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(460.0))
                    .p(px(24.0))
                    .rounded(px(12.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .shadow_lg()
                    .child(content),
            )
    }
}
