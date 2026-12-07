//! Rules Configuration Tab Page (Apps and Websites exclusion) for Settings View.

use gpui::{Context, IntoElement, MouseButton, Window, div, prelude::*, px};

use crate::rgba_const;

use super::SettingsView;
use super::types::{RulesTab, RunningAppInfo, SettingsTooltip};

impl SettingsView {
    fn submit_app_rule(
        &mut self,
        state: &gpui::Entity<gpui_kit::component::input::InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = state.read(cx).value().trim().to_owned();
        if !text.is_empty() {
            (self.on_add_excluded_app)(text, cx);
            state.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }
    fn submit_url_rule(
        &mut self,
        state: &gpui::Entity<gpui_kit::component::input::InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = state.read(cx).value().trim().to_owned();
        if !text.is_empty() {
            (self.on_add_excluded_url)(text, cx);
            state.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }
    pub(crate) fn rules_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme.clone();
        let (rule_ink, rule_tint) = rule_colors(t.is_dark);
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
                            s.bg(rule_tint)
                                .border_1()
                                .border_color(rule_ink)
                                .text_color(rule_ink)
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
                    .child(div().text_size(px(13.0)).child(crate::assets::ui_icon(
                        "icons/monitor.svg",
                        15.0,
                        t.text_secondary,
                    )))
                    .child(div().text_size(px(13.0)).child(i.tab_apps()))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded_full()
                            .bg(if active { rule_ink } else { t.track_off })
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
                            s.bg(rule_tint)
                                .border_1()
                                .border_color(rule_ink)
                                .text_color(rule_ink)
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
                    .child(div().text_size(px(13.0)).child(crate::assets::ui_icon(
                        "icons/globe.svg",
                        15.0,
                        t.text_secondary,
                    )))
                    .child(div().text_size(px(13.0)).child(i.tab_websites()))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded_full()
                            .bg(if active { rule_ink } else { t.track_off })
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
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(t.text_secondary)
                    .child(i.rules_subtitle()),
            )
            .child(div().flex().child(tab_bar))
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
        let (rule_ink, _) = rule_colors(t.is_dark);
        let i = self.i18n;

        use gpui_kit::component::input::{Input, InputEvent, InputState};
        let placeholder = i.add_app_placeholder();
        let state = if let Some(state) = &self.app_input {
            if state.read(cx).presentation().placeholder().as_ref() != placeholder {
                state.update(cx, |state, cx| {
                    state.set_placeholder(placeholder, window, cx)
                });
            }
            state.clone()
        } else {
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe_in(
                &state,
                window,
                |this, state, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.submit_app_rule(state, window, cx);
                    }
                },
            )
            .detach();
            self.app_input = Some(state.clone());
            state
        };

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
                                (i.mode_pure_uia(), rule_ink, i.mode_pure_uia_desc())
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
                                .child(div().text_size(px(12.0)).child(crate::assets::ui_icon(
                                    "icons/monitor.svg",
                                    15.0,
                                    t.text_secondary,
                                )))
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
                                        .bg(gpui::Rgba {
                                            a: 0.10,
                                            ..mode_color
                                        })
                                        .border_1()
                                        .border_color(gpui::Rgba {
                                            a: 0.35,
                                            ..mode_color
                                        })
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
                                        .child(crate::assets::ui_icon(
                                            "icons/close.svg",
                                            11.,
                                            t.text_secondary,
                                        )),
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
                    .child(div().flex_1().min_w(px(200.0)).child(Input::new(&state)))
                    .child(
                        // Add button
                        div()
                            .id("btn-add-app")
                            .px(px(12.0))
                            .py(px(6.5))
                            .bg(t.primary_action)
                            .hover(|h| h.bg(t.primary_action_hover))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgba_const(0xffffffff))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.submit_app_rule(&state, window, cx)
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
                                cx.listener(|this, _, window, cx| {
                                    use gpui_kit::component::input::{InputEvent, InputState};
                                    let search = cx.new(|cx| {
                                        InputState::new(window, cx)
                                            .placeholder(this.i18n.picker_search_placeholder())
                                    });
                                    cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                                        if matches!(event, InputEvent::Change) {
                                            cx.notify();
                                        }
                                    })
                                    .detach();
                                    this.app_picker_search = Some(search);
                                    this.app_picker_open = true;
                                    this.app_picker_loading = true;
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
        let (rule_ink, rule_tint) = rule_colors(t.is_dark);
        let i = self.i18n;

        use gpui_kit::component::input::{Input, InputEvent, InputState};
        let placeholder = i.add_url_placeholder();
        let state = if let Some(state) = &self.url_input {
            if state.read(cx).presentation().placeholder().as_ref() != placeholder {
                state.update(cx, |state, cx| {
                    state.set_placeholder(placeholder, window, cx)
                });
            }
            state.clone()
        } else {
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe_in(
                &state,
                window,
                |this, state, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.submit_url_rule(state, window, cx);
                    }
                },
            )
            .detach();
            self.url_input = Some(state.clone());
            state
        };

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
                            (i.type_wildcard(), rule_tint, rule_ink)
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
                                .child(div().text_size(px(12.0)).child(crate::assets::ui_icon(
                                    "icons/globe.svg",
                                    15.0,
                                    t.text_secondary,
                                )))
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
                                        .child(crate::assets::ui_icon(
                                            "icons/close.svg",
                                            11.,
                                            t.text_secondary,
                                        )),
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
                    .child(div().flex_1().min_w(px(200.0)).child(Input::new(&state)))
                    .child(
                        // Add button
                        div()
                            .id("btn-add-url")
                            .px(px(12.0))
                            .py(px(6.5))
                            .bg(t.primary_action)
                            .hover(|h| h.bg(t.primary_action_hover))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgba_const(0xffffffff))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.submit_url_rule(&state, window, cx)
                                }),
                            )
                            .child(i.add_url_button()),
                    ),
            )
    }
}

fn rule_colors(dark: bool) -> (gpui::Rgba, gpui::Rgba) {
    if dark {
        (rgba_const(0x9ac4ffff), rgba_const(0x76aaff28))
    } else {
        (rgba_const(0x205bafff), rgba_const(0x3478db15))
    }
}
