//! About & Software Updates Tab Page for Settings View.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px, svg};

use crate::rgba_const;

use super::SettingsView;

impl SettingsView {
    pub(crate) fn about(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let link_card = |icon: &'static str, title: String, url: &'static str| {
            div()
                .p(px(14.0))
                .rounded(px(10.0))
                .bg(t.card_bg)
                .border_1()
                .border_color(t.card_border)
                .hover(|h| h.border_color(t.accent))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    let _ = flyclip_exec::open_url(url);
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(div().text_size(px(16.0)).child(icon))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(title),
                        ),
                )
                .child(div().text_size(px(12.0)).text_color(t.accent).child("↗"))
        };

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                // Hero Banner
                div()
                    .p(px(24.0))
                    .rounded(px(14.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .size(px(48.0))
                                    .rounded(px(12.0))
                                    .bg(t.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/paste.svg")
                                            .size(px(24.0))
                                            .text_color(rgba_const(0xffffffff)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(20.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child("FlyClip"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(t.accent)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(format!("Release v{}", self.version)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(t.text_secondary)
                            .child(i.about_tagline()),
                    ),
            )
            .child(
                // Software Update Card
                div()
                    .p(px(16.0))
                    .rounded(px(12.0))
                    .bg(t.card_bg)
                    .border_1()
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
                                    .bg(t.bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/refresh.svg")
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
                                            .text_size(px(14.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .child(i.update_check_button()),
                                    )
                                    .child(
                                        div().text_size(px(12.0)).text_color(t.text_muted).child(
                                            format!(
                                                "{}: v{}",
                                                i.update_current_version(),
                                                self.version
                                            ),
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("check-updates-btn")
                            .px(px(14.0))
                            .py(px(7.0))
                            .rounded(px(7.0))
                            .bg(t.accent)
                            .hover(|h| h.bg(t.accent_hover))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgba_const(0xffffffff))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.update_checking = true;
                                    cx.notify();
                                    (this.on_check_update)(cx);
                                }),
                            )
                            .child(if self.update_checking {
                                i.update_checking()
                            } else {
                                i.update_check_button()
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(link_card(
                        "🌐",
                        i.about_website(),
                        "https://flyclip-app.github.io",
                    ))
                    .child(link_card(
                        "🧩",
                        i.about_market(),
                        "https://flyclip-app.github.io/extensions/",
                    ))
                    .child(link_card(
                        "💻",
                        i.about_repo(),
                        "https://github.com/flyclip-app/flyclip",
                    ))
                    .child(link_card(
                        "📜",
                        i.about_license(),
                        "https://github.com/flyclip-app/flyclip/blob/main/LICENSE",
                    )),
            )
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(10.0))
                    .bg(t.bg)
                    .text_size(px(12.0))
                    .text_color(t.text_muted)
                    .flex()
                    .justify_between()
                    .child("Built with Rust, GPUI, and QuickJS")
                    .child("GPL-3.0 License © 2026 FlyClip Contributors"),
            )
    }
}
