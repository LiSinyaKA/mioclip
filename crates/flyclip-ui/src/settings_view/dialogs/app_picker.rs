//! Running Application Picker Modal Overlay and Sub-components.

use gpui::{Context, IntoElement, MouseButton, Window, div, prelude::*, px};

use crate::i18n::I18n;
use crate::rgba_const;
use crate::theme::Theme;

use super::super::SettingsView;
use super::super::types::{RunningAppInfo, SettingsTooltip};

impl SettingsView {
    pub(crate) fn filtered_running_apps(&self, query: &str) -> Vec<RunningAppInfo> {
        let mut filtered: Vec<_> = self
            .running_apps
            .iter()
            .filter(|app| {
                if query.is_empty() {
                    true
                } else {
                    app.process_name_lower.contains(query)
                        || app.window_title.to_lowercase().contains(query)
                }
            })
            .cloned()
            .collect();

        // Sort: unconfigured apps first, then alphabetically by process name
        let configured_set: std::collections::HashSet<String> = self
            .app_rules
            .iter()
            .map(|r| r.pattern.to_ascii_lowercase())
            .collect();

        filtered.sort_by(|a, b| {
            let a_ex = configured_set.contains(&a.process_name_lower)
                || configured_set.contains(
                    a.process_name_lower
                        .strip_suffix(".exe")
                        .unwrap_or(&a.process_name_lower),
                );
            let b_ex = configured_set.contains(&b.process_name_lower)
                || configured_set.contains(
                    b.process_name_lower
                        .strip_suffix(".exe")
                        .unwrap_or(&b.process_name_lower),
                );
            match (a_ex, b_ex) {
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                _ => a.process_name_lower.cmp(&b.process_name_lower),
            }
        });

        filtered
    }

    pub(crate) fn app_picker_dialog_overlay(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let query = self.app_picker_search.read(cx).text().trim().to_lowercase();
        let filtered = self.filtered_running_apps(&query);

        div()
            .id("app-picker-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.app_picker_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("app-picker-modal")
                    .w(px(540.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .p(px(20.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .child(self.app_picker_header(t, i, cx))
                    .child(self.app_picker_search_bar(t, *i, window, cx))
                    .child(self.app_picker_list_box(&filtered, t, i, cx))
                    .child(self.app_picker_footer(t, i, cx)),
            )
    }

    pub(crate) fn app_picker_header(
        &self,
        t: &Theme,
        i: &I18n,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child(i.picker_title()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child(i.picker_desc()),
                    ),
            )
            .child(
                div()
                    .id("app-picker-close-btn")
                    .size(px(28.0))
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
                            this.app_picker_open = false;
                            cx.notify();
                        }),
                    )
                    .child("✕"),
            )
    }

    pub(crate) fn app_picker_search_bar(
        &self,
        t: &Theme,
        i: I18n,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let search_focused = self
            .app_picker_search
            .read(cx)
            .focus_handle
            .is_focused(window);
        let search_focus_handle = self.app_picker_search.read(cx).focus_handle.clone();

        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .id("app-picker-search-bar")
                    .track_focus(&search_focus_handle)
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .bg(t.input_bg)
                    .border_1()
                    .border_color(if search_focused {
                        t.accent
                    } else {
                        t.card_border
                    })
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            this.app_picker_search.update(cx, |input, cx| {
                                input.focus_handle.focus(window, cx);
                                input.start_blink(cx);
                                input.on_mouse_down(event.position, cx);
                            });
                        }),
                    )
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        this.app_picker_search.update(cx, |input, cx| {
                            input.handle_key_down(event, window, cx);
                        });
                    }))
                    .child(div().text_size(px(13.0)).child("🔍"))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.5))
                            .text_color(t.text_primary)
                            .child(self.app_picker_search.clone()),
                    ),
            )
            .child(
                div()
                    .id("app-picker-toggle-show-all")
                    .tooltip(move |_window, cx| {
                        let label = i.picker_show_all_tooltip();
                        cx.new(|_| SettingsTooltip::new(label)).into()
                    })
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(if self.app_picker_show_all {
                        t.accent_subtle
                    } else {
                        t.input_bg
                    })
                    .border_1()
                    .border_color(if self.app_picker_show_all {
                        t.accent
                    } else {
                        t.card_border
                    })
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.app_picker_show_all = !this.app_picker_show_all;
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
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(if self.app_picker_show_all {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if self.app_picker_show_all {
                                t.accent
                            } else {
                                t.text_secondary
                            })
                            .child(format!(
                                "{} {}",
                                if self.app_picker_show_all {
                                    "☑"
                                } else {
                                    "☐"
                                },
                                i.picker_show_all_toggle()
                            )),
                    ),
            )
    }

    pub(crate) fn app_picker_list_box(
        &self,
        filtered: &[RunningAppInfo],
        t: &Theme,
        i: &I18n,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("app-picker-list-box")
            .h(px(260.0))
            .overflow_y_scroll()
            .bg(t.input_bg)
            .border_1()
            .border_color(t.card_border)
            .rounded(px(8.0))
            .p(px(6.0))
            .child({
                if self.app_picker_loading {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(div().text_size(px(14.0)).child("⏳"))
                        .child(i.picker_loading())
                        .into_any_element()
                } else if filtered.is_empty() {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(i.picker_no_results())
                        .into_any_element()
                } else {
                    let mut list = div().flex().flex_col().gap(px(4.0));
                    for app in filtered {
                        list = list.child(self.app_picker_item(app, t, i, cx));
                    }
                    list.into_any_element()
                }
            })
    }

    pub(crate) fn app_picker_item(
        &self,
        app: &RunningAppInfo,
        t: &Theme,
        i: &I18n,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p_name = app.process_name.clone();
        let p_name_clone = p_name.clone();
        let w_title = app.window_title.clone();
        let is_already_added = self.is_app_excluded(&p_name);

        div()
            .id(gpui::SharedString::from(format!("modal-pick-{}", p_name)))
            .p(px(8.0))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.card_border)
            .hover(|h| h.bg(t.hover_overlay).border_color(t.card_border_hover))
            .rounded(px(7.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(div().text_size(px(15.0)).child("🪟"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.5))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(p_name.clone()),
                            )
                            .children(if !w_title.is_empty() {
                                Some(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child(w_title),
                                )
                            } else {
                                None
                            }),
                    ),
            )
            .child({
                if is_already_added {
                    div()
                        .id(gpui::SharedString::from(format!(
                            "already-added-{}",
                            p_name
                        )))
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .bg(t.track_off)
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.text_muted)
                        .child(i.picker_already_added())
                } else {
                    div()
                        .id(gpui::SharedString::from(format!(
                            "btn-pick-add-{}",
                            p_name_clone
                        )))
                        .px(px(12.0))
                        .py(px(4.5))
                        .rounded(px(5.0))
                        .bg(t.accent)
                        .hover(|h| h.bg(t.accent_hover))
                        .cursor_pointer()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgba_const(0xffffffff))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                (this.on_add_excluded_app)(p_name_clone.clone(), cx);
                            }),
                        )
                        .child(i.picker_add_btn())
                }
            })
    }

    pub(crate) fn app_picker_footer(
        &self,
        t: &Theme,
        i: &I18n,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .id("app-picker-browse-btn")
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
                            this.app_picker_open = false;
                            cx.notify();
                        }),
                    )
                    .child(i.browse_exe()),
            )
            .child(
                div()
                    .id("app-picker-done-btn")
                    .px(px(16.0))
                    .py(px(6.5))
                    .bg(t.accent)
                    .hover(|h| h.bg(t.accent_hover))
                    .rounded(px(7.0))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(rgba_const(0xffffffff))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.app_picker_open = false;
                            cx.notify();
                        }),
                    )
                    .child(i.picker_done_btn()),
            )
    }
}
