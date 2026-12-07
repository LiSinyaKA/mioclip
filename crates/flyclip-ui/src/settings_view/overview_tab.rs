//! Overview Tab Page for Settings View.

use gpui::{Context, IntoElement, div, prelude::*, px, svg};

use crate::rgba_const;

use super::SettingsView;
use super::types::{ExtensionActionInfo, Page};
use gpui_kit::component::{button::Button, switch::Switch};

impl SettingsView {
    pub(crate) fn overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let enabled_exts = self.extensions.iter().filter(|e| e.enabled).count();
        let total_exts = self.extensions.len();

        let mock_icon_btn = |path: &'static str| {
            div()
                .size(px(32.0))
                .rounded(px(8.0))
                .hover(|h| h.bg(rgba_const(0xffffff24)))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(path)
                        .size(px(17.0))
                        .text_color(rgba_const(0xf0f0f2ff)),
                )
        };

        let mock_glyph_btn = |glyph: char| {
            div()
                .size(px(32.0))
                .rounded(px(8.0))
                .hover(|h| h.bg(rgba_const(0xffffff24)))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgba_const(0xf0f0f2ff))
                        .child(glyph.to_string()),
                )
        };

        let mock_text_btn = |label: String| {
            div()
                .h(px(32.0))
                .px(px(9.0))
                .rounded(px(8.0))
                .hover(|h| h.bg(rgba_const(0xffffff24)))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgba_const(0xeceef2f2))
                .child(label)
        };

        let mock_separator = || {
            div()
                .h(px(18.0))
                .w(px(1.0))
                .bg(rgba_const(0xffffff28))
                .mx(px(2.0))
                .into_any_element()
        };

        let render_preview_btn = |act: &ExtensionActionInfo| -> gpui::AnyElement {
            if let Some(icon_str) = act.icon_name.as_deref() {
                if let Some(icon) = crate::bar_view::named_icon(icon_str) {
                    if let Some(path) = icon.path() {
                        return mock_icon_btn(path).into_any_element();
                    } else if let Some(glyph) = icon.glyph() {
                        return mock_glyph_btn(glyph).into_any_element();
                    }
                }
            }
            mock_text_btn(act.title.clone()).into_any_element()
        };

        let collapse_preview = |raw: Vec<Option<gpui::AnyElement>>| -> Vec<gpui::AnyElement> {
            let mut result = Vec::new();
            let mut prev_was_sep = true;
            for item in raw {
                match item {
                    None => {
                        if !prev_was_sep {
                            result.push(mock_separator());
                            prev_was_sep = true;
                        }
                    }
                    Some(btn) => {
                        result.push(btn);
                        prev_was_sep = false;
                    }
                }
            }
            if prev_was_sep && !result.is_empty() {
                result.pop();
            }
            result
        };

        // 1. Collect all enabled actions and separators in their EXACT live user-configured order
        let mut raw_selection = Vec::new();
        for ext in self
            .extensions
            .iter()
            .filter(|e| (e.enabled || e.is_separator()) && !e.failed)
        {
            if ext.is_separator() {
                raw_selection.push(None);
            } else {
                for act in &ext.actions {
                    raw_selection.push(Some(render_preview_btn(act)));
                }
            }
        }
        let selection_buttons = collapse_preview(raw_selection);

        // 2. Collect paste actions and separators in their EXACT live user-configured order
        let mut raw_hold = Vec::new();
        for ext in self
            .extensions
            .iter()
            .filter(|e| (e.enabled || e.is_separator()) && !e.failed)
        {
            if ext.is_separator() {
                raw_hold.push(None);
            } else {
                for act in &ext.actions {
                    if act.is_paste {
                        raw_hold.push(Some(render_preview_btn(act)));
                    }
                }
            }
        }
        let hold_buttons = collapse_preview(raw_hold);

        let group = |title: String,
                     description: String,
                     control: Switch,
                     actions: Vec<gpui::AnyElement>,
                     empty: String| {
            let preview = if actions.is_empty() {
                div()
                    .text_size(px(13.))
                    .text_color(t.text_muted)
                    .child(empty)
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(2.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .bg(rgba_const(0x2b2b2eff))
                    .children(actions)
                    .into_any_element()
            };
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .bg(t.card_bg)
                        .rounded(px(12.))
                        .border_1()
                        .border_color(t.card_border)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap(px(8.))
                                .p(px(16.))
                                .child(control)
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(t.text_secondary)
                                        .child(description),
                                ),
                        )
                        .child(div().h(px(1.)).bg(t.card_border))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .p(px(20.))
                                .child(preview),
                        ),
                )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(group(
                i.preview_selection_title(),
                i.auto_trigger_desc(),
                Switch::new("overview-auto")
                    .color(t.track_on)
                    .label(i.auto_trigger_label())
                    .checked(self.auto_trigger)
                    .on_click(cx.listener(|this, _, _, cx| (this.on_toggle_auto)(cx))),
                selection_buttons,
                i.no_active_extensions(),
            ))
            .child(group(
                i.preview_hold_title(),
                i.hold_trigger_desc(),
                Switch::new("overview-hold")
                    .color(t.track_on)
                    .label(i.hold_trigger_label())
                    .checked(self.hold_trigger)
                    .on_click(cx.listener(|this, _, _, cx| (this.on_toggle_hold)(cx))),
                hold_buttons,
                i.no_active_paste_extensions(),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(t.text_secondary)
                            .child(format!(
                                "{}  {} / {}",
                                i.ext_active(),
                                enabled_exts,
                                total_exts
                            )),
                    )
                    .child(
                        Button::new("overview-extensions")
                            .label(i.nav_extensions())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.set_page(Page::Extensions, cx)),
                            ),
                    ),
            )
    }
}
