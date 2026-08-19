//! General Preferences Tab Page for Settings View.

use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::rgba_const;

use super::SettingsView;

impl SettingsView {
    pub(crate) fn general(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let cur_offset = self.bar_offset;

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(self.page_title(i.gen_title()))
            .child(
                // Trigger section
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(i.group_trigger()),
                    )
                    .child(self.card(vec![
                        self.toggle_row(
                            "auto-gen",
                            i.auto_trigger_label(),
                            i.auto_trigger_desc(),
                            self.auto_trigger,
                            |this, cx| (this.on_toggle_auto)(cx),
                            cx,
                        ),
                        self.toggle_row(
                            "hold-gen",
                            i.hold_trigger_label(),
                            i.hold_trigger_desc(),
                            self.hold_trigger,
                            |this, cx| (this.on_toggle_hold)(cx),
                            cx,
                        ),
                        self.toggle_row(
                            "fallback-gen",
                            i.fallback_label(),
                            i.fallback_desc(),
                            self.clipboard_fallback,
                            |this, cx| (this.on_toggle_fallback)(cx),
                            cx,
                        ),
                    ])),
            )
            .child(
                // Hotkey section
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(i.group_hotkey()),
                    )
                    .child(self.card(vec![self.render_hotkey_card(cx)])),
            )
            .child(
                // Appearance & Theme section
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(i.group_appearance()),
                    )
                    .child(self.card(vec![
                        // Row 1: Theme Dropdown
                        div()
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
                                            .child(i.theme_mode_label()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(t.text_secondary)
                                            .child(i.theme_mode_desc()),
                                    ),
                            )
                            .child(div().flex_shrink_0().child(self.theme_dropdown(cx)))
                            .into_any_element(),
                        // Row 2: Language Dropdown
                        div()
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
                                            .child(i.lang_label()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(t.text_secondary)
                                            .child(i.lang_desc()),
                                    ),
                            )
                            .child(div().flex_shrink_0().child(self.lang_dropdown(cx)))
                            .into_any_element(),
                        // Row 3: Bar Offset
                        div()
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
                                            .child(i.bar_offset_label()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(t.text_secondary)
                                            .child(i.bar_offset_desc()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .size(px(26.0))
                                            .rounded(px(6.0))
                                            .bg(t.bg)
                                            .border_1()
                                            .border_color(t.card_border)
                                            .hover(|h| h.border_color(t.card_border_hover))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .text_color(t.text_primary)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    (this.on_set_bar_offset)(cur_offset - 2, cx);
                                                }),
                                            )
                                            .child("-"),
                                    )
                                    .child(
                                        div()
                                            .w(px(50.0))
                                            .flex()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(format!("{cur_offset} px")),
                                    )
                                    .child(
                                        div()
                                            .size(px(26.0))
                                            .rounded(px(6.0))
                                            .bg(t.bg)
                                            .border_1()
                                            .border_color(t.card_border)
                                            .hover(|h| h.border_color(t.card_border_hover))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .text_color(t.text_primary)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    (this.on_set_bar_offset)(cur_offset + 2, cx);
                                                }),
                                            )
                                            .child("+"),
                                    ),
                            )
                            .into_any_element(),
                    ])),
            )
            .child(
                // System Integration
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(i.group_system()),
                    )
                    .child(self.card(vec![self.toggle_row(
                        "autostart-gen",
                        i.autostart_label(),
                        i.autostart_desc(),
                        self.start_with_windows,
                        |this, cx| (this.on_toggle_autostart)(cx),
                        cx,
                    )])),
            )
    }

    pub(crate) fn render_hotkey_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let t = &self.theme;
        let i = self.i18n;
        let is_recording = self.hotkey_recording;
        let hotkey_str = if self.hotkey.is_empty() {
            i.hotkey_status_disabled().to_string()
        } else {
            self.hotkey.clone()
        };
        let is_default = self.hotkey == "Ctrl+Alt+Q";

        let theme_accent = self.theme.accent;
        let theme_accent_subtle = self.theme.accent_subtle;
        let theme_hover_overlay = self.theme.hover_overlay;
        let theme_text_primary = self.theme.text_primary;

        let status_badge = if self.hotkey.is_empty() {
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(t.track_off)
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(t.text_muted))
                .child(i.hotkey_status_disabled())
        } else if self.hotkey_active {
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(rgba_const(0x22c55e18))
                .border_1()
                .border_color(rgba_const(0x22c55e40))
                .text_size(px(11.0))
                .text_color(rgba_const(0x22c55eff))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded_full()
                        .bg(rgba_const(0x22c55eff)),
                )
                .child(i.hotkey_status_active())
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(rgba_const(0xef444418))
                .border_1()
                .border_color(rgba_const(0xef444440))
                .text_size(px(11.0))
                .text_color(rgba_const(0xef4444ff))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded_full()
                        .bg(rgba_const(0xef4444ff)),
                )
                .child(i.hotkey_status_conflict())
        };

        let control_content: gpui::AnyElement = if is_recording {
            div()
                .id("hotkey-recorder")
                .track_focus(&self.hotkey_focus_handle)
                .on_key_down(
                    cx.listener(|this, event: &gpui::KeyDownEvent, _window, cx| {
                        let raw_key = event.keystroke.key.to_lowercase();
                        if raw_key == "escape" {
                            this.hotkey_recording = false;
                            cx.notify();
                            return;
                        }
                        if (raw_key == "backspace" || raw_key == "delete")
                            && !event.keystroke.modifiers.control
                            && !event.keystroke.modifiers.alt
                            && !event.keystroke.modifiers.shift
                        {
                            (this.on_set_hotkey)(String::new(), cx);
                            this.hotkey_recording = false;
                            cx.notify();
                            return;
                        }
                        if let Some(combo) = format_hotkey_from_event(event) {
                            (this.on_set_hotkey)(combo, cx);
                            this.hotkey_recording = false;
                            cx.notify();
                        }
                    }),
                )
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .bg(t.accent_subtle)
                        .border_2()
                        .border_color(t.accent)
                        .text_size(px(12.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.accent)
                        .child(i.hotkey_recording_prompt()),
                )
                .child(
                    div()
                        .id("btn-cancel-hotkey-record")
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .bg(t.track_off)
                        .text_size(px(12.0))
                        .text_color(t.text_secondary)
                        .cursor_pointer()
                        .hover(move |h| h.bg(theme_hover_overlay).text_color(theme_text_primary))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.hotkey_recording = false;
                                cx.notify();
                            }),
                        )
                        .child(i.cancel()),
                )
                .into_any_element()
        } else {
            let mut container = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(status_badge)
                .child(
                    div()
                        .id("btn-edit-hotkey")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .bg(t.bg)
                        .border_1()
                        .border_color(t.card_border)
                        .cursor_pointer()
                        .hover(move |h| h.border_color(theme_accent).bg(theme_accent_subtle))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.hotkey_recording = true;
                                this.hotkey_focus_handle.focus(window, cx);
                                cx.notify();
                            }),
                        )
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.accent)
                                .child(hotkey_str),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.text_muted)
                                .child("✎"),
                        ),
                );

            if !is_default {
                container = container.child(
                    div()
                        .id("btn-reset-hotkey")
                        .px(px(9.0))
                        .py(px(5.5))
                        .rounded(px(6.0))
                        .bg(t.track_off)
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .cursor_pointer()
                        .hover(move |h| h.bg(theme_hover_overlay).text_color(theme_text_primary))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                (this.on_set_hotkey)("Ctrl+Alt+Q".to_string(), cx);
                                this.hotkey_recording = false;
                                cx.notify();
                            }),
                        )
                        .child(i.hotkey_reset()),
                );
            }

            container.into_any_element()
        };

        div()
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
                            .child(i.hotkey_label()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_secondary)
                            .child(i.hotkey_desc()),
                    ),
            )
            .child(control_content)
            .into_any_element()
    }
}

pub(crate) fn format_hotkey_from_event(event: &gpui::KeyDownEvent) -> Option<String> {
    let raw_key = event.keystroke.key.to_lowercase();

    // Ignore lone modifier key presses
    match raw_key.as_str() {
        "control" | "ctrl" | "alt" | "option" | "shift" | "win" | "super" | "command" | "meta"
        | "menu" => {
            return None;
        }
        _ => {}
    }

    let mut parts = Vec::new();
    if event.keystroke.modifiers.control {
        parts.push("Ctrl");
    }
    if event.keystroke.modifiers.alt {
        parts.push("Alt");
    }
    if event.keystroke.modifiers.shift {
        parts.push("Shift");
    }
    if event.keystroke.modifiers.platform {
        parts.push("Super");
    }

    let mapped_key = match raw_key.as_str() {
        "space" => "Space".to_string(),
        "tab" => "Tab".to_string(),
        "enter" | "return" => "Enter".to_string(),
        "insert" => "Insert".to_string(),
        "delete" => "Delete".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        "up" | "arrowup" => "ArrowUp".to_string(),
        "down" | "arrowdown" => "ArrowDown".to_string(),
        "left" | "arrowleft" => "ArrowLeft".to_string(),
        "right" | "arrowright" => "ArrowRight".to_string(),
        k if k.starts_with('f') && k[1..].chars().all(|c| c.is_ascii_digit()) => k.to_uppercase(),
        k if k.len() == 1 => k.to_uppercase(),
        other => {
            let mut c = other.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        }
    };

    if mapped_key.is_empty() {
        return None;
    }

    // Require either at least one modifier or an F-key to avoid globally intercepting a bare letter
    let is_f_key =
        mapped_key.starts_with('F') && mapped_key[1..].chars().all(|c| c.is_ascii_digit());
    if parts.is_empty() && !is_f_key {
        return None;
    }

    parts.push(&mapped_key);
    Some(parts.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{KeyDownEvent, Keystroke, Modifiers};

    fn make_key_event(key: &str, ctrl: bool, alt: bool, shift: bool, win: bool) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke {
                modifiers: Modifiers {
                    control: ctrl,
                    alt,
                    shift,
                    platform: win,
                    function: false,
                },
                key: key.to_string(),
                key_char: None,
            },
            is_held: false,
            prefer_character_input: false,
        }
    }

    #[test]
    fn test_hotkey_formatting_combinations() {
        // Ctrl+Alt+Q
        let ev = make_key_event("q", true, true, false, false);
        assert_eq!(
            format_hotkey_from_event(&ev),
            Some("Ctrl+Alt+Q".to_string())
        );

        // Alt+Space
        let ev = make_key_event("space", false, true, false, false);
        assert_eq!(format_hotkey_from_event(&ev), Some("Alt+Space".to_string()));

        // Ctrl+Shift+K
        let ev = make_key_event("k", true, false, true, false);
        assert_eq!(
            format_hotkey_from_event(&ev),
            Some("Ctrl+Shift+K".to_string())
        );

        // F12 without modifiers
        let ev = make_key_event("f12", false, false, false, false);
        assert_eq!(format_hotkey_from_event(&ev), Some("F12".to_string()));

        // Lone modifier should return None
        let ev = make_key_event("control", true, false, false, false);
        assert_eq!(format_hotkey_from_event(&ev), None);

        let ev = make_key_event("alt", false, true, false, false);
        assert_eq!(format_hotkey_from_event(&ev), None);

        // Bare letter without modifiers should return None (safety)
        let ev = make_key_event("a", false, false, false, false);
        assert_eq!(format_hotkey_from_event(&ev), None);
    }
}
