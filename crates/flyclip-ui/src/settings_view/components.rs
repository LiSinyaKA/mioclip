//! Shared UI Components and Helpers for Settings View.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::i18n::Language;
use crate::theme::ThemeMode;

use super::SettingsView;

impl SettingsView {
    pub(crate) fn page_title(&self, title: impl Into<gpui::SharedString>) -> impl IntoElement {
        div()
            .text_size(px(20.0))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(self.theme.text_primary)
            .child(title.into())
    }

    pub(crate) fn heading(
        &self,
        title: impl Into<gpui::SharedString>,
        subtitle: impl Into<gpui::SharedString>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let title = title.into();
        let subtitle = subtitle.into();
        div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .flex_1()
            .min_w(px(0.0))
            .child(
                div()
                    .text_size(px(20.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(t.text_primary)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(t.text_secondary)
                    .child(subtitle),
            )
    }

    pub(crate) fn card(&self, children: Vec<gpui::AnyElement>) -> impl IntoElement {
        let t = &self.theme;
        let mut col = div()
            .flex()
            .flex_col()
            .p(px(16.0))
            .rounded(px(12.0))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.card_border);

        for (idx, row) in children.into_iter().enumerate() {
            if idx > 0 {
                col = col.child(
                    div()
                        .my(px(12.0))
                        .h(px(1.0))
                        .w_full()
                        .bg(t.card_border)
                        .into_any_element(),
                );
            }
            col = col.child(row);
        }

        col
    }

    pub(crate) fn toggle_row(
        &self,
        id_str: &str,
        title: impl Into<gpui::SharedString>,
        description: impl Into<gpui::SharedString>,
        on: bool,
        callback: impl Fn(&mut Self, &mut Context<Self>) + 'static + Copy,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = &self.theme;
        let title = title.into();
        let description = description.into();

        div()
            .id(gpui::SharedString::from(format!("row-toggle-{id_str}")))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_secondary)
                            .child(description.to_string()),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            callback(this, cx);
                        }),
                    )
                    .child(self.render_switch(on)),
            )
            .into_any_element()
    }

    pub(crate) fn render_switch(&self, on: bool) -> impl IntoElement {
        let t = &self.theme;
        let track_bg = if on { t.track_on } else { t.track_off };

        div()
            .w(px(38.0))
            .h(px(22.0))
            .rounded(px(11.0))
            .bg(track_bg)
            .relative()
            .flex()
            .items_center()
            .p(px(2.0))
            .child(
                div()
                    .size(px(18.0))
                    .rounded(px(9.0))
                    .bg(t.thumb)
                    .map(|s| if on { s.ml(px(16.0)) } else { s.ml(px(0.0)) }),
            )
    }

    pub(crate) fn theme_dropdown(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let t = &self.theme;
        let i = &self.i18n;

        let options = [
            (ThemeMode::System, i.theme_system(), "🖥️"),
            (ThemeMode::Dark, i.theme_dark(), "🌙"),
            (ThemeMode::Light, i.theme_light(), "☀️"),
        ];

        let (_cur_mode, cur_label, cur_icon) = options
            .iter()
            .find(|(m, _, _)| *m == self.theme_mode)
            .cloned()
            .unwrap_or((ThemeMode::System, i.theme_system(), "🖥️"));

        let is_open = self.theme_menu_open;

        let mut dropdown = div().id("theme-dropdown-container").relative().w(px(180.0));

        let trigger = div()
            .id("theme-dropdown-trigger")
            .px(px(12.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(t.input_bg)
            .border_1()
            .border_color(if is_open { t.accent } else { t.card_border })
            .hover(|h| h.border_color(t.card_border_hover))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.theme_menu_open = !this.theme_menu_open;
                    this.lang_menu_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().text_size(px(13.0)).child(cur_icon))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(cur_label),
                    ),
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
                .id("theme-dropdown-menu")
                .p(px(4.0))
                .rounded(px(8.0))
                .bg(t.card_bg)
                .border_1()
                .border_color(t.card_border)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(2.0));

            for (mode, label, icon) in options {
                let active = self.theme_mode == mode;
                menu = menu.child(
                    div()
                        .id(gpui::SharedString::from(format!(
                            "theme-opt-{}",
                            mode.as_str()
                        )))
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
                                this.theme_menu_open = false;
                                (this.on_set_theme)(mode, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_size(px(13.0)).child(icon))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(if active {
                                            gpui::FontWeight::BOLD
                                        } else {
                                            gpui::FontWeight::NORMAL
                                        })
                                        .text_color(if active { t.accent } else { t.text_primary })
                                        .child(label),
                                ),
                        )
                        .children(if active {
                            Some(div().text_size(px(12.0)).text_color(t.accent).child("✓"))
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
                        .right_0()
                        .mt(px(4.0))
                        .w(px(180.0))
                        .child(menu),
                )
                .with_priority(1),
            );
        }

        dropdown.into_any_element()
    }

    pub(crate) fn lang_dropdown(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let t = &self.theme;
        let i = &self.i18n;

        let options = [
            (Language::System, i.lang_system(), "🌐", "Auto"),
            (Language::Zh, i.lang_zh(), "🇨🇳", "zh-CN"),
            (Language::En, i.lang_en(), "🇺🇸", "en-US"),
        ];

        let (_cur_lang, cur_label, cur_icon, _) = options
            .iter()
            .find(|(l, _, _, _)| *l == self.language)
            .cloned()
            .unwrap_or((Language::System, i.lang_system(), "🌐", "Auto"));

        let is_open = self.lang_menu_open;

        let mut dropdown = div().id("lang-dropdown-container").relative().w(px(180.0));

        let trigger = div()
            .id("lang-dropdown-trigger")
            .px(px(12.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(t.input_bg)
            .border_1()
            .border_color(if is_open { t.accent } else { t.card_border })
            .hover(|h| h.border_color(t.card_border_hover))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.lang_menu_open = !this.lang_menu_open;
                    this.theme_menu_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().text_size(px(13.0)).child(cur_icon))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(cur_label),
                    ),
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
                .id("lang-dropdown-menu")
                .p(px(4.0))
                .rounded(px(8.0))
                .bg(t.card_bg)
                .border_1()
                .border_color(t.card_border)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(2.0));

            for (lang, label, icon, code) in options {
                let active = self.language == lang;
                menu = menu.child(
                    div()
                        .id(gpui::SharedString::from(format!(
                            "lang-opt-{}",
                            lang.as_str()
                        )))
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
                                this.lang_menu_open = false;
                                (this.on_set_language)(lang, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_size(px(13.0)).child(icon))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(if active {
                                            gpui::FontWeight::BOLD
                                        } else {
                                            gpui::FontWeight::NORMAL
                                        })
                                        .text_color(if active { t.accent } else { t.text_primary })
                                        .child(label),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(if active { t.accent } else { t.text_muted })
                                .child(if active { "✓" } else { code }),
                        ),
                );
            }

            dropdown = dropdown.child(
                gpui::deferred(
                    div()
                        .absolute()
                        .top_full()
                        .right_0()
                        .mt(px(4.0))
                        .w(px(180.0))
                        .child(menu),
                )
                .with_priority(1),
            );
        }

        dropdown.into_any_element()
    }
}
