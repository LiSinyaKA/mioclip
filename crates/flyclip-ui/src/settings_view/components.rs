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

    fn segmented_choice<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        choices: [(T, Option<&'static str>, String); 3],
        selected: T,
        cx: &Context<Self>,
        select: fn(&mut Self, T, &mut gpui::App),
    ) -> gpui::AnyElement {
        let t = &self.theme;
        let mut bar = div()
            .flex()
            .items_center()
            .p(px(3.))
            .gap(px(2.))
            .rounded(px(9.))
            .bg(t.hover_overlay);
        for (index, (value, icon, label)) in choices.into_iter().enumerate() {
            let active = selected == value;
            let hover = t.hover_overlay;
            let segment = div()
                .id((id, index))
                .h(px(28.))
                .px(px(10.))
                .rounded(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(5.))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                })
                .when(active, |s| {
                    s.bg(t.card_bg)
                        .shadow_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                })
                .when(!active, |s| s.hover(move |s| s.bg(hover)))
                .children(icon.map(|path| {
                    crate::assets::ui_icon(
                        path,
                        13.,
                        if active {
                            t.text_primary
                        } else {
                            t.text_secondary
                        },
                    )
                }))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !active {
                        select(this, value, cx);
                    }
                }));
            bar = bar.child(segment);
        }
        bar.into_any_element()
    }

    pub(crate) fn theme_selector(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let i = &self.i18n;
        self.segmented_choice(
            "appearance-mode",
            [
                (
                    ThemeMode::System,
                    Some("icons/monitor.svg"),
                    i.theme_system(),
                ),
                (ThemeMode::Dark, Some("icons/moon.svg"), i.theme_dark()),
                (ThemeMode::Light, Some("icons/sun.svg"), i.theme_light()),
            ],
            self.theme_mode,
            cx,
            |this, value, cx| (this.on_set_theme)(value, cx),
        )
    }
    pub(crate) fn language_selector(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let i = &self.i18n;
        self.segmented_choice(
            "language-choice",
            [
                (Language::System, Some("icons/globe.svg"), i.lang_system()),
                (Language::Zh, None, i.lang_zh()),
                (Language::En, None, i.lang_en()),
            ],
            self.language,
            cx,
            |this, value, cx| (this.on_set_language)(value, cx),
        )
    }
}
