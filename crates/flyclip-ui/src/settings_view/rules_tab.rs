//! Rules Configuration Tab Page (Apps and Websites exclusion) for Settings View.

use gpui::{Context, IntoElement, MouseButton, Window, div, prelude::*, px};

use crate::rgba_const;

use super::SettingsView;
use super::types::{RulesTab, RunningAppInfo, SettingsTooltip};

impl SettingsView {
    pub(crate) fn rules_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme.clone();
        let i = self.i18n;
        let current_tab = self.rules_tab;

        let tab_bar = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .p(px(3.5))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.card_border)
            .rounded(px(10.0))
            .child({
                let active = current_tab == RulesTab::Apps;
                div()
                    .id("rules-tab-apps")
                    .px(px(14.0))
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .map(|s| {
                        if active {
                            s.bg(t.accent_subtle)
                                .border_1()
                                .border_color(t.accent)
                                .text_color(t.accent)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                        } else {
                            s.text_color(t.text_secondary)
                                .hover(|h| h.bg(t.hover_overlay).text_color(t.text_primary))
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.rules_tab = RulesTab::Apps;
                            cx.notify();
                        }),
                    )
                    .child(div().text_size(px(13.0)).child("🪟"))
                    .child(div().text_size(px(13.0)).child(i.tab_apps()))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded_full()
                            .bg(if active { t.accent } else { t.track_off })
                            .text_color(if active {
                                rgba_const(0xffffffff)
                            } else {
                                t.text_secondary
                            })
                            .text_size(px(10.5))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(format!("{}", self.app_rules.len())),
                    )
            })
            .child({
                let active = current_tab == RulesTab::Websites;
                div()
                    .id("rules-tab-websites")
                    .px(px(14.0))
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .map(|s| {
                        if active {
                            s.bg(t.accent_subtle)
                                .border_1()
                                .border_color(t.accent)
                                .text_color(t.accent)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                        } else {
                            s.text_color(t.text_secondary)
                                .hover(|h| h.bg(t.hover_overlay).text_color(t.text_primary))
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.rules_tab = RulesTab::Websites;
                            cx.notify();
                        }),
                    )
                    .child(div().text_size(px(13.0)).child("🌐"))
                    .child(div().text_size(px(13.0)).child(i.tab_websites()))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded_full()
                            .bg(if active { t.accent } else { t.track_off })
                            .text_color(if active {
                                rgba_const(0xffffffff)
                            } else {
                                t.text_secondary
                            })
                            .text_size(px(10.5))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(format!("{}", self.excluded_urls.len())),
                    )
            });

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(self.heading(i.rules_title(), i.rules_subtitle()))
            .child(tab_bar)
            .child(match current_tab {
                RulesTab::Apps => self.rules_apps_page(window, cx).into_any_element(),
                RulesTab::Websites => self.rules_websites_page(window, cx).into_any_element(),
            })
    }

    pub(crate) fn rules_apps_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme.clone();
        let i = self.i18n;

        let app_input_focused = self.app_input.read(cx).focus_handle.is_focused(window);
        let app_focus_handle = self.app_input.read(cx).focus_handle.clone();

        div()
            .p(px(18.0))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.card_border)
            .rounded(px(10.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div().flex().items_center().justify_between().child(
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
                                        .text_size(px(14.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(i.excluded_apps_title()),
                                )
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(t.track_off)
                                        .text_size(px(11.0))
                                        .text_color(t.text_secondary)
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .child(format!("{}", self.app_rules.len())),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_muted)
                                .child(i.excluded_apps_desc()),
                        ),
                ),
            )
            .child({
                if self.app_rules.is_empty() {
                    div()
                        .py(px(20.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(i.no_excluded_apps())
                        .into_any_element()
                } else {
                    let mut list = div().flex().flex_wrap().gap(px(8.0));
                    for (idx, rule) in self.app_rules.iter().enumerate() {
                        let app_str = rule.pattern.clone();
                        let mode = rule.mode;
                        let (mode_badge, mode_color, mode_tooltip) = match mode {
                            flyclip_core::AppCaptureMode::Disabled => {
                                (i.mode_disabled(), t.danger, i.mode_disabled_desc())
                            }
                            flyclip_core::AppCaptureMode::PureUia => {
                                (i.mode_pure_uia(), t.accent, i.mode_pure_uia_desc())
                            }
                            flyclip_core::AppCaptureMode::Aggressive => {
                                (i.mode_aggressive(), t.success, i.mode_aggressive_desc())
                            }
                        };

                        list = list.child(
                            div()
                                .id(gpui::SharedString::from(format!("app-chip-{idx}")))
                                .px(px(10.0))
                                .py(px(5.0))
                                .bg(t.input_bg)
                                .border_1()
                                .border_color(t.card_border)
                                .rounded(px(7.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_size(px(12.0)).child("🪟"))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .child(app_str),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("mode-badge-{idx}")))
                                        .cursor_pointer()
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded(px(4.0))
                                        .bg(t.track_off)
                                        .border_1()
                                        .border_color(mode_color)
                                        .text_size(px(10.5))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(mode_color)
                                        .tooltip(move |_window, cx| {
                                            let tip = mode_tooltip.clone();
                                            cx.new(|_| SettingsTooltip::new(tip)).into()
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                let next_mode = match mode {
                                                    flyclip_core::AppCaptureMode::Disabled => {
                                                        flyclip_core::AppCaptureMode::PureUia
                                                    }
                                                    flyclip_core::AppCaptureMode::PureUia => {
                                                        flyclip_core::AppCaptureMode::Aggressive
                                                    }
                                                    flyclip_core::AppCaptureMode::Aggressive => {
                                                        flyclip_core::AppCaptureMode::Disabled
                                                    }
                                                };
                                                (this.on_set_app_rule_mode)(idx, next_mode, cx);
                                            }),
                                        )
                                        .child(mode_badge),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("del-app-{idx}")))
                                        .tooltip(move |_window, cx| {
                                            let label = i.remove_rule_tooltip();
                                            cx.new(|_| SettingsTooltip::new(label)).into()
                                        })
                                        .cursor_pointer()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .hover(|h| h.text_color(t.danger))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                (this.on_remove_excluded_app)(idx, cx);
                                            }),
                                        )
                                        .child("✕"),
                                ),
                        );
                    }
                    list.into_any_element()
                }
            })
            .child(
                // Add app controls
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        // App Input
                        div()
                            .id("rule-app-input")
                            .track_focus(&app_focus_handle)
                            .flex_1()
                            .min_w(px(200.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(6.5))
                            .bg(t.input_bg)
                            .border_1()
                            .border_color(if app_input_focused {
                                t.accent
                            } else {
                                t.card_border
                            })
                            .rounded(px(7.0))
                            .cursor_text()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                                    this.app_input.update(cx, |input, cx| {
                                        input.focus_handle.focus(window, cx);
                                        input.start_blink(cx);
                                        input.on_mouse_down(event.position, cx);
                                    });
                                }),
                            )
                            .on_key_down(cx.listener(
                                |this, event: &gpui::KeyDownEvent, window, cx| {
                                    if event.keystroke.key == "enter" {
                                        let text =
                                            this.app_input.read(cx).text().trim().to_string();
                                        if !text.is_empty() {
                                            (this.on_add_excluded_app)(text, cx);
                                            this.app_input.update(cx, |input, cx| input.clear(cx));
                                        }
                                    } else {
                                        this.app_input.update(cx, |input, cx| {
                                            input.handle_key_down(event, window, cx);
                                        });
                                    }
                                },
                            ))
                            .child(div().text_size(px(12.0)).child("⌨️"))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .text_size(px(12.5))
                                    .text_color(t.text_primary)
                                    .child(self.app_input.clone()),
                            ),
                    )
                    .child(
                        // Add button
                        div()
                            .id("btn-add-app")
                            .px(px(12.0))
                            .py(px(6.5))
                            .bg(t.accent)
                            .hover(|h| h.bg(t.accent_hover))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgba_const(0xffffffff))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    let text = this.app_input.read(cx).text().trim().to_string();
                                    if !text.is_empty() {
                                        (this.on_add_excluded_app)(text, cx);
                                        this.app_input.update(cx, |input, cx| input.clear(cx));
                                    }
                                }),
                            )
                            .child(i.add_app_button()),
                    )
                    .child(
                        // Browse exe button
                        div()
                            .id("btn-browse-exe")
                            .px(px(12.0))
                            .py(px(6.5))
                            .bg(t.input_bg)
                            .border_1()
                            .border_color(t.card_border)
                            .hover(|h| h.border_color(t.card_border_hover))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    (this.on_browse_exe_app)(cx);
                                }),
                            )
                            .child(i.browse_exe()),
                    )
                    .child(
                        // Pick running apps button (opens modal dialog)
                        div()
                            .id("btn-open-running-picker-dialog")
                            .px(px(12.0))
                            .py(px(6.5))
                            .bg(t.input_bg)
                            .border_1()
                            .border_color(t.card_border)
                            .hover(|h| h.border_color(t.card_border_hover))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.app_picker_open = true;
                                    this.app_picker_loading = true;
                                    this.app_picker_search
                                        .update(cx, |input, cx| input.clear(cx));
                                    cx.notify();

                                    let show_all = this.app_picker_show_all;
                                    let bg = cx.background_executor().spawn(async move {
                                        flyclip_core::win::enumerate_running_gui_apps(show_all)
                                    });
                                    let weak = cx.entity().downgrade();
                                    cx.spawn(async move |_this, cx| {
                                        let apps = bg.await;
                                        let _ = weak.update(cx, |this, cx| {
                                            this.running_apps = apps
                                                .into_iter()
                                                .map(|a| {
                                                    let lower = a.process_name.to_ascii_lowercase();
                                                    RunningAppInfo {
                                                        process_name: a.process_name,
                                                        process_name_lower: lower,
                                                        window_title: a.window_title,
                                                    }
                                                })
                                                .collect();
                                            this.app_picker_loading = false;
                                            cx.notify();
                                        });
                                    })
                                    .detach();
                                }),
                            )
                            .child(i.running_apps_label()),
                    ),
            )
    }

    pub(crate) fn rules_websites_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme.clone();
        let i = self.i18n;

        let url_input_focused = self.url_input.read(cx).focus_handle.is_focused(window);
        let url_focus_handle = self.url_input.read(cx).focus_handle.clone();

        div()
            .p(px(18.0))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.card_border)
            .rounded(px(10.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div().flex().items_center().justify_between().child(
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
                                        .text_size(px(14.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(i.excluded_urls_title()),
                                )
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(t.track_off)
                                        .text_size(px(11.0))
                                        .text_color(t.text_secondary)
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .child(format!("{}", self.excluded_urls.len())),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_muted)
                                .child(i.excluded_urls_desc()),
                        ),
                ),
            )
            .child(
                // Syntax Help Box
                div()
                    .p(px(10.0))
                    .bg(t.input_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(7.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .child(i.rule_syntax_title())
                    .child(i.rule_syntax_1())
                    .child(i.rule_syntax_2())
                    .child(i.rule_syntax_3())
                    .child(i.rule_syntax_4()),
            )
            .child({
                if self.excluded_urls.is_empty() {
                    div()
                        .py(px(20.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(i.no_excluded_urls())
                        .into_any_element()
                } else {
                    let mut list = div().flex().flex_wrap().gap(px(8.0));
                    for (idx, rule) in self.excluded_urls.iter().enumerate() {
                        let rule_str = rule.clone();

                        let (badge_text, badge_bg, badge_color) = if rule.starts_with('!') {
                            (i.type_whitelist(), t.success_subtle, t.success)
                        } else if rule.contains('*') {
                            (i.type_wildcard(), t.accent_subtle, t.accent)
                        } else {
                            (i.type_exact(), t.track_off, t.text_secondary)
                        };

                        list = list.child(
                            div()
                                .id(gpui::SharedString::from(format!("url-chip-{idx}")))
                                .px(px(10.0))
                                .py(px(5.0))
                                .bg(t.input_bg)
                                .border_1()
                                .border_color(t.card_border)
                                .rounded(px(7.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_size(px(12.0)).child("🌐"))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .child(rule_str),
                                )
                                .child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(badge_bg)
                                        .text_size(px(10.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(badge_color)
                                        .child(badge_text),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("del-url-{idx}")))
                                        .tooltip(move |_window, cx| {
                                            let label = i.remove_rule_tooltip();
                                            cx.new(|_| SettingsTooltip::new(label)).into()
                                        })
                                        .cursor_pointer()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .hover(|h| h.text_color(t.danger))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                (this.on_remove_excluded_url)(idx, cx);
                                            }),
                                        )
                                        .child("✕"),
                                ),
                        );
                    }
                    list.into_any_element()
                }
            })
            .child(
                // Add url rule controls
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        // URL Input
                        div()
                            .id("rule-url-input")
                            .track_focus(&url_focus_handle)
                            .flex_1()
                            .min_w(px(240.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(6.5))
                            .bg(t.input_bg)
                            .border_1()
                            .border_color(if url_input_focused {
                                t.accent
                            } else {
                                t.card_border
                            })
                            .rounded(px(7.0))
                            .cursor_text()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                                    this.url_input.update(cx, |input, cx| {
                                        input.focus_handle.focus(window, cx);
                                        input.start_blink(cx);
                                        input.on_mouse_down(event.position, cx);
                                    });
                                }),
                            )
                            .on_key_down(cx.listener(
                                |this, event: &gpui::KeyDownEvent, window, cx| {
                                    if event.keystroke.key == "enter" {
                                        let text =
                                            this.url_input.read(cx).text().trim().to_string();
                                        if !text.is_empty() {
                                            (this.on_add_excluded_url)(text, cx);
                                            this.url_input.update(cx, |input, cx| input.clear(cx));
                                        }
                                    } else {
                                        this.url_input.update(cx, |input, cx| {
                                            input.handle_key_down(event, window, cx);
                                        });
                                    }
                                },
                            ))
                            .child(div().text_size(px(12.0)).child("🌐"))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .text_size(px(12.5))
                                    .text_color(t.text_primary)
                                    .child(self.url_input.clone()),
                            ),
                    )
                    .child(
                        // Add button
                        div()
                            .id("btn-add-url")
                            .px(px(12.0))
                            .py(px(6.5))
                            .bg(t.accent)
                            .hover(|h| h.bg(t.accent_hover))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgba_const(0xffffffff))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    let text = this.url_input.read(cx).text().trim().to_string();
                                    if !text.is_empty() {
                                        (this.on_add_excluded_url)(text, cx);
                                        this.url_input.update(cx, |input, cx| input.clear(cx));
                                    }
                                }),
                            )
                            .child(i.add_url_button()),
                    ),
            )
    }
}
