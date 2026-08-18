//! The settings window: dark, four pages, everything on one screen per page.
//!
//! State is pushed in by the app through the setters; intents flow back out
//! through the callbacks set at construction. The view owns nothing but what
//! it draws.

use gpui::{App, Context, MouseButton, SharedString, Window, div, prelude::*, px, svg};

use crate::rgba_const;

const BG: gpui::Rgba = rgba_const(0x17181cff);
const CARD: gpui::Rgba = rgba_const(0x232429ff);
const CARD_BORDER: gpui::Rgba = rgba_const(0x34363eff);
const TEXT: gpui::Rgba = rgba_const(0xe8e9edff);
const SECONDARY: gpui::Rgba = rgba_const(0x9aa0abff);
const MUTED: gpui::Rgba = rgba_const(0x6b7280ff);
const ACCENT: gpui::Rgba = rgba_const(0x4c7dffef);
const DANGER: gpui::Rgba = rgba_const(0xe5534bff);
const TRACK_OFF: gpui::Rgba = rgba_const(0x3a3c44ff);
const HOVER: gpui::Rgba = rgba_const(0xffffff0d);
const SELECTED: gpui::Rgba = rgba_const(0xffffff14);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Extensions,
    General,
    About,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionKind {
    Builtin,
    Local,
    Online { source_url: String },
}

/// One row of the extension list.
#[derive(Clone, Debug)]
pub struct ExtensionRow {
    pub name: String,
    pub detail: String,
    pub enabled: bool,
    pub failed: bool,
    pub kind: ExtensionKind,
    /// The options this extension declares, resolved to their current values.
    pub options: Vec<OptionField>,
}

impl ExtensionRow {
    pub fn is_builtin(&self) -> bool {
        matches!(self.kind, ExtensionKind::Builtin)
    }

    pub fn is_online(&self) -> bool {
        matches!(self.kind, ExtensionKind::Online { .. })
    }
}

/// One option control, mirroring the extension's declared option type.
#[derive(Clone, Debug)]
pub struct OptionField {
    pub id: String,
    pub label: String,
    /// Stored value or declared default. Booleans are `"1"` / `"0"`.
    pub value: String,
    pub kind: OptionFieldKind,
}

#[derive(Clone, Debug)]
pub enum OptionFieldKind {
    Toggle,
    /// A fixed set of values, each with a display label.
    Choice {
        values: Vec<String>,
        labels: Vec<String>,
    },
    Text {
        multiline: bool,
    },
    /// Free text, never echoed into the settings file in plain sight… is the
    /// ambition; today it is an ordinary text field.
    Secret,
}

type Callback = Box<dyn Fn(&mut App) + 'static>;

/// A top-level notification banner shown inside the settings view.
#[derive(Clone, Debug)]
pub struct Banner {
    pub message: String,
    pub is_error: bool,
}

/// An extension install request to present as an interactive confirmation dialog.
#[derive(Clone, Debug)]
pub struct InstallDialog {
    pub name: String,
    pub id: Option<String>,
    pub source: String,
    pub is_snippet: bool,
    pub is_installing: bool,
    pub progress: Option<f32>,
    pub progress_label: String,
}

pub struct SettingsView {
    pub version: SharedString,
    pub auto_trigger: bool,
    pub clipboard_fallback: bool,
    pub hold_trigger: bool,
    pub start_with_windows: bool,
    pub clipboard_stood_down: bool,
    pub hotkey: String,
    pub hotkey_active: bool,
    pub bar_offset: i32,
    pub action_count: usize,
    pub extensions: Vec<ExtensionRow>,
    pub install_dialog: Option<InstallDialog>,
    pub delete_dialog: Option<usize>,
    pub banner: Option<Banner>,
    page: Page,
    on_toggle_auto: Callback,
    on_toggle_fallback: Callback,
    on_toggle_hold: Callback,
    on_toggle_autostart: Callback,
    on_open_extensions: Callback,
    on_toggle_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    /// Move extension `index` by `delta` slots (−1 up, +1 down).
    on_move_extension: Box<dyn Fn(usize, i32, &mut App) + 'static>,
    on_set_option: Box<dyn Fn(usize, String, String, &mut App) + 'static>,
    on_confirm_install: Callback,
    on_cancel_install: Callback,
    on_delete_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    on_update_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    /// The row whose options panel is open, if any.
    expanded_options: Option<usize>,
    /// Text inputs already subscribed for changes — one subscription per
    /// field, created on the frame the input first renders.
    subscribed_text: std::collections::HashSet<String>,
}

pub struct SettingsCallbacks {
    pub toggle_auto: Callback,
    pub toggle_fallback: Callback,
    pub toggle_hold: Callback,
    pub toggle_autostart: Callback,
    pub open_extensions: Callback,
    pub toggle_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    /// Move extension `index` by `delta` slots (−1 up, +1 down).
    pub move_extension: Box<dyn Fn(usize, i32, &mut App) + 'static>,
    /// Set extension `index`'s option `id` to `value`.
    pub set_option: Box<dyn Fn(usize, String, String, &mut App) + 'static>,
    pub confirm_install: Callback,
    pub cancel_install: Callback,
    pub delete_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub update_extension: Box<dyn Fn(usize, &mut App) + 'static>,
}

impl SettingsView {
    pub fn new(version: &str, callbacks: SettingsCallbacks) -> Self {
        Self {
            version: version.into(),
            auto_trigger: true,
            clipboard_fallback: true,
            hold_trigger: true,
            start_with_windows: false,
            clipboard_stood_down: false,
            hotkey: String::new(),
            hotkey_active: false,
            bar_offset: 0,
            action_count: 0,
            extensions: Vec::new(),
            install_dialog: None,
            delete_dialog: None,
            banner: None,
            page: Page::Overview,
            on_toggle_auto: callbacks.toggle_auto,
            on_toggle_fallback: callbacks.toggle_fallback,
            on_toggle_hold: callbacks.toggle_hold,
            on_toggle_autostart: callbacks.toggle_autostart,
            on_open_extensions: callbacks.open_extensions,
            on_toggle_extension: callbacks.toggle_extension,
            on_move_extension: callbacks.move_extension,
            on_set_option: callbacks.set_option,
            on_confirm_install: callbacks.confirm_install,
            on_cancel_install: callbacks.cancel_install,
            on_delete_extension: callbacks.delete_extension,
            on_update_extension: callbacks.update_extension,
            expanded_options: None,
            subscribed_text: std::collections::HashSet::new(),
        }
    }

    pub fn set_install_dialog(&mut self, dialog: Option<InstallDialog>, cx: &mut Context<Self>) {
        self.install_dialog = dialog;
        cx.notify();
    }

    pub fn set_banner(&mut self, banner: Option<Banner>, cx: &mut Context<Self>) {
        self.banner = banner;
        cx.notify();
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let base = div()
            .size_full()
            .flex()
            .bg(BG)
            .text_color(TEXT)
            .child(self.sidebar(cx))
            .child(
                div()
                    .id("page-scroll")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .overflow_y_scroll()
                    .p(px(28.0))
                    .children(self.banner_element(cx))
                    .child(self.content(window, cx)),
            );

        if let Some(dialog) = self.install_dialog.clone() {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.install_dialog_overlay(&dialog, cx))
        } else if let Some(index) = self.delete_dialog {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.delete_dialog_overlay(index, cx))
        } else {
            div().size_full().child(base)
        }
    }
}

impl SettingsView {
    fn install_dialog_overlay(
        &self,
        dialog: &InstallDialog,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let name = dialog.name.clone();
        let id_label = dialog
            .id
            .clone()
            .unwrap_or_else(|| "未指定唯一标识".to_string());
        let source_label = dialog.source.clone();
        let is_snippet = dialog.is_snippet;

        div()
            .id("install-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0daa))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| {
                cx.stop_propagation();
            }))
            .child(
                div()
                    .id("install-dialog-modal")
                    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .w(px(460.0))
                    .bg(CARD)
                    .border_1()
                    .border_color(CARD_BORDER)
                    .rounded(px(16.0))
                    .p(px(24.0))
                    .shadow_lg()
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
                                    .bg(rgba_const(0x4c7dff22))
                                    .border_1()
                                    .border_color(ACCENT)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(svg().path("icons/grid.svg").size(px(20.0)).text_color(ACCENT)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("安装扩展确认"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(SECONDARY)
                                            .child("检测到来自浏览器的扩展一键安装请求"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .p(px(14.0))
                            .bg(rgba_const(0x1a1b20ff))
                            .border_1()
                            .border_color(rgba_const(0x2d303aff))
                            .rounded(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(13.0))
                                    .child(div().text_color(MUTED).child("扩展名称"))
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(TEXT)
                                            .child(name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(MUTED).child("扩展 ID"))
                                    .child(div().text_color(SECONDARY).child(id_label)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(MUTED).child("安装来源"))
                                    .child(div().text_color(ACCENT).child(source_label)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(SECONDARY)
                            .child(if is_snippet {
                                "确认后将把该扩展写入本地扩展目录，并在划词工具栏中即时生效。"
                            } else {
                                "确认后将从官方源下载最新包并自动配置更新源，在划词工具栏中即时生效。"
                            }),
                    )
                    .child(if dialog.is_installing {
                        let pct = dialog.progress.unwrap_or(0.0).clamp(0.0, 1.0);
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .pt(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.5))
                                    .child(
                                        div()
                                            .text_color(ACCENT)
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(dialog.progress_label.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_color(SECONDARY)
                                            .child(format!("{:.0}%", pct * 100.0)),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(7.0))
                                    .bg(rgba_const(0x2d303aff))
                                    .rounded(px(4.0))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .bg(ACCENT)
                                            .rounded(px(4.0))
                                            .w(px(pct * 412.0)),
                                    ),
                            )
                    } else {
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .pt(px(6.0))
                            .child(
                                div()
                                    .id("cancel-install-btn")
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(rgba_const(0x2a2c35ff))
                                    .hover(|s| s.bg(rgba_const(0x353844ff)))
                                    .text_size(px(13.0))
                                    .text_color(TEXT)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            (this.on_cancel_install)(cx);
                                        }),
                                    )
                                    .child("取消"),
                            )
                            .child(
                                div()
                                    .id("confirm-install-btn")
                                    .px(px(18.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(ACCENT)
                                    .hover(|s| s.bg(rgba_const(0x5c8affff)))
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgba_const(0xffffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            if let Some(d) = this.install_dialog.as_mut() {
                                                d.is_installing = true;
                                                d.progress = Some(0.0);
                                                d.progress_label = "正在连接下载源...".to_string();
                                                cx.notify();
                                            }
                                            (this.on_confirm_install)(cx);
                                        }),
                                    )
                                    .child("确认安装"),
                            )
                    }),
            )
    }

    fn banner_element(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let banner = self.banner.as_ref()?;
        let bg_color = if banner.is_error {
            rgba_const(0xe5534b25)
        } else {
            rgba_const(0x2da44e25)
        };
        let border_color = if banner.is_error {
            DANGER
        } else {
            rgba_const(0x2da44eff)
        };
        let icon_text = if banner.is_error { "⚠️" } else { "✅" };
        let msg = banner.message.clone();

        Some(
            div()
                .id("settings-banner")
                .flex()
                .items_center()
                .justify_between()
                .px(px(16.0))
                .py(px(12.0))
                .bg(bg_color)
                .border_1()
                .border_color(border_color)
                .rounded(px(10.0))
                .shadow_sm()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(div().text_size(px(15.0)).child(icon_text))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(TEXT)
                                .child(msg),
                        ),
                )
                .child(
                    div()
                        .id("close-banner")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .text_size(px(12.0))
                        .text_color(SECONDARY)
                        .hover(|h| h.bg(HOVER).text_color(TEXT))
                        .cursor_pointer()
                        .child("关闭")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.banner = None;
                                cx.notify();
                            }),
                        ),
                ),
        )
    }

    fn delete_dialog_overlay(&self, index: usize, cx: &Context<Self>) -> impl IntoElement {
        let name = self
            .extensions
            .get(index)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "扩展".into());

        div()
            .id("delete-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0daa))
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
                    .id("delete-dialog-modal")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .w(px(420.0))
                    .bg(CARD)
                    .border_1()
                    .border_color(CARD_BORDER)
                    .rounded(px(16.0))
                    .p(px(24.0))
                    .shadow_lg()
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
                                    .bg(rgba_const(0xe5534b22))
                                    .border_1()
                                    .border_color(DANGER)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/trash.svg")
                                            .size(px(20.0))
                                            .text_color(DANGER),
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
                                            .child("卸载扩展"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(SECONDARY)
                                            .child("此操作将永久删除本地扩展文件"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .p(px(14.0))
                            .bg(rgba_const(0x1a1b20ff))
                            .border_1()
                            .border_color(rgba_const(0x2d303aff))
                            .rounded(px(10.0))
                            .text_size(px(13.0))
                            .text_color(TEXT)
                            .child(format!(
                                "确定要彻底卸载扩展【{}】吗？卸载后该扩展的划词动作将立即移除。",
                                name
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .pt(px(6.0))
                            .child(
                                div()
                                    .id("cancel-delete-btn")
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(rgba_const(0x2a2c35ff))
                                    .hover(|s| s.bg(rgba_const(0x353844ff)))
                                    .text_size(px(13.0))
                                    .text_color(TEXT)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.delete_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("取消"),
                            )
                            .child(
                                div()
                                    .id("confirm-delete-btn")
                                    .px(px(18.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(DANGER)
                                    .hover(|s| s.bg(rgba_const(0xf0655dff)))
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgba_const(0xffffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.delete_dialog = None;
                                            this.expanded_options = None;
                                            cx.notify();
                                            (this.on_delete_extension)(index, cx);
                                        }),
                                    )
                                    .child("确认卸载"),
                            ),
                    ),
            )
    }
}

/// A small navigation icon.
fn nav_icon(path: &'static str, tint: gpui::Rgba) -> impl IntoElement {
    svg().path(path).size(px(15.0)).text_color(tint)
}

/// Booleans travel as the strings the matching tier compares against.
fn toggle_value(on: &bool) -> String {
    if *on { "0" } else { "1" }.to_string()
}

/// A toggle in the shape Windows users know, drawn from primitives.
///
/// Purely visual: the enclosing interactive element owns the click.
fn switch(on: bool) -> impl IntoElement {
    div()
        .w(px(38.0))
        .h(px(22.0))
        .flex()
        .items_center()
        .px(px(3.0))
        .rounded(px(11.0))
        .map(|s| {
            if on {
                s.justify_end()
            } else {
                s.justify_start()
            }
        })
        .bg(if on { ACCENT } else { TRACK_OFF })
        .child(
            div()
                .size(px(16.0))
                .rounded_full()
                .bg(rgba_const(0xffffffff)),
        )
}

impl SettingsView {
    fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let items: &[(&'static str, &'static str, Page)] = &[
            ("icons/home.svg", "概览", Page::Overview),
            ("icons/grid.svg", "扩展", Page::Extensions),
            ("icons/sliders.svg", "常规", Page::General),
            ("icons/info.svg", "关于", Page::About),
        ];

        let mut nav = div().flex().flex_col().gap(px(2.0));
        for (icon, label, page) in items {
            let selected = self.page == *page;
            nav = nav.child(
                div()
                    .id(*label)
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .map(|s| {
                        if selected {
                            s.bg(SELECTED)
                        } else {
                            s.hover(|h| h.bg(HOVER))
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.set_page(*page, cx);
                        }),
                    )
                    .child(nav_icon(icon, if selected { TEXT } else { SECONDARY }))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(if selected { TEXT } else { SECONDARY })
                            .child(*label),
                    ),
            );
        }

        div()
            .w(px(190.0))
            .h_full()
            .flex()
            .flex_col()
            .px(px(14.0))
            .py(px(18.0))
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(21.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("flyclip"),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(MUTED)
                    .child("划词动作条"),
            )
            .child(div().h(px(18.0)))
            .child(nav)
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(MUTED)
                    .child(format!("v{}", self.version)),
            )
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.page {
            Page::Overview => self.overview(cx).into_any_element(),
            Page::Extensions => self.extensions(window, cx).into_any_element(),
            Page::General => self.general(cx).into_any_element(),
            Page::About => self.about().into_any_element(),
        }
    }

    fn heading(&self, title: &str, subtitle: &str) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(20.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(SECONDARY)
                    .child(subtitle.to_string()),
            )
    }

    fn card(&self, children: Vec<gpui::AnyElement>) -> impl IntoElement {
        let mut card = div()
            .bg(CARD)
            .border_1()
            .border_color(CARD_BORDER)
            .rounded(px(10.0))
            .px(px(16.0))
            .py(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0));
        for child in children {
            card = card.child(child);
        }
        card
    }

    fn overview(&self, cx: &Context<Self>) -> impl IntoElement {
        let stat = |label: &str, value: String| {
            div()
                .flex_1()
                .bg(CARD)
                .border_1()
                .border_color(CARD_BORDER)
                .rounded(px(10.0))
                .px(px(16.0))
                .py(px(14.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(SECONDARY)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(value),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(self.heading("概览", "flyclip 正在后台运行。"))
            .child(self.card(vec![
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(if self.auto_trigger {
                                        "自动划词已启用"
                                    } else {
                                        "自动划词已暂停"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(SECONDARY)
                                    .child(if self.auto_trigger {
                                        "选择文本后显示动作条"
                                    } else {
                                        "按快捷键或从托盘重新启用"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("overview-auto")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    (this.on_toggle_auto)(cx);
                                }),
                            )
                            .child(switch(self.auto_trigger)),
                    )
                .into_any_element(),
            ]))
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(stat("可用动作", self.action_count.to_string()))
                    .child(stat(
                        "已启用扩展",
                        format!(
                            "{}/{}",
                            self.extensions.iter().filter(|e| e.enabled).count(),
                            self.extensions.len()
                        ),
                    ))
                    .child(stat(
                        "划词快捷键",
                        if self.hotkey_active {
                            self.hotkey.clone()
                        } else {
                            format!("{}（未生效）", self.hotkey)
                        },
                    )),
            )
    }

    fn extensions(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap(px(8.0));
        let rows = self.extensions.clone();
        for (index, row) in rows.iter().enumerate() {
            let movable_up = index > 0;
            let movable_down = index + 1 < self.extensions.len();
            let has_options = !row.options.is_empty() && !row.failed;

            let up = div()
                .id(("ext-up", index))
                .w(px(20.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .text_size(px(11.0))
                .map(|s| {
                    if movable_up {
                        s.text_color(SECONDARY)
                            .hover(|h| h.bg(HOVER).text_color(TEXT))
                    } else {
                        s.text_color(MUTED)
                    }
                })
                .child("↑")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        (this.on_move_extension)(index, -1, cx);
                    }),
                );

            let down = div()
                .id(("ext-down", index))
                .w(px(20.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .text_size(px(11.0))
                .map(|s| {
                    if movable_down {
                        s.text_color(SECONDARY)
                            .hover(|h| h.bg(HOVER).text_color(TEXT))
                    } else {
                        s.text_color(MUTED)
                    }
                })
                .child("↓")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        (this.on_move_extension)(index, 1, cx);
                    }),
                );

            // Opens (and closes) the options panel. A click here must not
            // toggle the extension, hence the stop_propagation.
            let gear = has_options.then(|| {
                div()
                    .id(("ext-opts", index))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .text_size(px(11.5))
                    .text_color(SECONDARY)
                    .hover(|h| h.bg(HOVER).text_color(TEXT))
                    .child(if self.expanded_options == Some(index) {
                        "收起"
                    } else {
                        "选项"
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.expanded_options = if this.expanded_options == Some(index) {
                                None
                            } else {
                                Some(index)
                            };
                            cx.notify();
                        }),
                    )
            });

            let badge = match &row.kind {
                ExtensionKind::Builtin => div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .bg(rgba_const(0xffffff0d))
                    .text_size(px(10.5))
                    .text_color(MUTED)
                    .child("内置"),
                ExtensionKind::Local => div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .bg(rgba_const(0x6e768122))
                    .text_size(px(10.5))
                    .text_color(SECONDARY)
                    .child("本地"),
                ExtensionKind::Online { .. } => div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .bg(rgba_const(0x2da44e20))
                    .text_size(px(10.5))
                    .text_color(rgba_const(0x3fb950ff))
                    .child("在线"),
            };

            // Update button for online extensions
            let update_btn = row.is_online().then(|| {
                div()
                    .id(("ext-update", index))
                    .w(px(26.0))
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .bg(rgba_const(0x2da44e18))
                    .hover(|h| h.bg(rgba_const(0x2da44e35)))
                    .child(
                        svg()
                            .path("icons/refresh.svg")
                            .size(px(13.0))
                            .text_color(rgba_const(0x3fb950ff)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            (this.on_update_extension)(index, cx);
                        }),
                    )
            });

            // Delete / Uninstall button for user-installed extensions (not built-in)
            let trash = (!row.is_builtin()).then(|| {
                div()
                    .id(("ext-del", index))
                    .w(px(26.0))
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .bg(rgba_const(0xe5534b1a))
                    .hover(|h| h.bg(rgba_const(0xe5534b35)))
                    .child(
                        svg()
                            .path("icons/trash.svg")
                            .size(px(14.0))
                            .text_color(DANGER),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.delete_dialog = Some(index);
                            cx.notify();
                        }),
                    )
            });

            list = list.child(
                div()
                    .id(("extension", index))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .px(px(14.0))
                    .py(px(11.0))
                    .bg(CARD)
                    .border_1()
                    .border_color(CARD_BORDER)
                    .rounded(px(10.0))
                    .hover(|h| h.bg(HOVER))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            (this.on_toggle_extension)(index, cx);
                        }),
                    )
                    .child(up)
                    .child(down)
                    .child(
                        div()
                            .flex_1()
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
                                            .text_size(px(13.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if row.failed { DANGER } else { TEXT })
                                            .child(row.name.clone()),
                                    )
                                    .child(badge),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(SECONDARY)
                                    .child(row.detail.clone()),
                            ),
                    )
                    .children(gear)
                    .children(update_btn)
                    .children(trash)
                    .child(if row.failed {
                        div().child("")
                    } else {
                        div().child(switch(row.enabled))
                    }),
            );

            if self.expanded_options == Some(index) && has_options {
                list = list.child(self.options_panel(index, window, cx));
            }
        }

        if self.extensions.is_empty() {
            list = list.child(
                div()
                    .py(px(24.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(SECONDARY)
                    .child("还没有扩展。把扩展的 JSON 放进扩展目录即可。"),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(self.heading("扩展", "以 JSON 文件安装的额外动作。"))
            .child(
                div().flex().justify_end().child(
                    div()
                        .id("open-extensions")
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .bg(ACCENT)
                        .hover(|h| h.bg(rgba_const(0x6b97ffff)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                (this.on_open_extensions)(cx);
                            }),
                        )
                        .child(nav_icon("icons/folder.svg", rgba_const(0xffffffff)))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgba_const(0xffffffff))
                                .child("打开扩展目录"),
                        ),
                ),
            )
            .child(list)
    }

    fn general(&self, cx: &Context<Self>) -> impl IntoElement {
        // Which switch a row belongs to, so the click handler can be a plain
        // `Copy` capture instead of borrowing the callback out of `self`.
        #[derive(Clone, Copy)]
        enum Setting {
            Auto,
            Fallback,
            Hold,
            Autostart,
        }
        use Setting::{Auto, Autostart, Fallback, Hold};

        let row = |title: &str, detail: &str, on: bool, setting: Setting| {
            div()
                .id(match setting {
                    Auto => "gen-auto",
                    Fallback => "gen-fallback",
                    Hold => "gen-hold",
                    Autostart => "gen-autostart",
                })
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(title.to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(SECONDARY)
                                .child(detail.to_string()),
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| match setting {
                        Auto => (this.on_toggle_auto)(cx),
                        Fallback => (this.on_toggle_fallback)(cx),
                        Hold => (this.on_toggle_hold)(cx),
                        Autostart => (this.on_toggle_autostart)(cx),
                    }),
                )
                .child(switch(on))
        };

        let info = |label: &str, value: String| {
            div()
                .flex()
                .items_center()
                .child(div().flex_1().text_size(px(13.5)).child(label.to_string()))
                .child(div().text_size(px(13.0)).text_color(SECONDARY).child(value))
        };

        let mut rows = vec![
            row(
                "自动划词",
                "选中文字后立即弹出动作条",
                self.auto_trigger,
                Auto,
            )
            .into_any_element(),
            row(
                "剪贴板捕获",
                "在应用不配合时回退用剪贴板读取选区",
                self.clipboard_fallback,
                Fallback,
            )
            .into_any_element(),
            row(
                "长按弹出",
                "在任意位置按住鼠标左键约半秒，弹出粘贴动作条",
                self.hold_trigger,
                Hold,
            )
            .into_any_element(),
            row(
                "开机自启",
                "登录 Windows 时自动运行",
                self.start_with_windows,
                Autostart,
            )
            .into_any_element(),
            info("划词快捷键", self.hotkey.clone()).into_any_element(),
            info("动作条偏移", format!("{} px", self.bar_offset)).into_any_element(),
        ];

        if !self.hotkey_active {
            rows.push(
                div()
                    .text_size(px(12.0))
                    .text_color(DANGER)
                    .child(format!(
                        "快捷键 {} 未能注册：可能已被其他程序占用。可在设置文件中修改。",
                        self.hotkey
                    ))
                    .into_any_element(),
            );
        }
        if self.clipboard_stood_down {
            rows.push(
                div()
                    .text_size(px(12.0))
                    .text_color(DANGER)
                    .child("有程序正占用剪贴板，剪贴板捕获暂时不可用。")
                    .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(self.heading("常规", "什么时候弹出，以及用什么方式读取选区。"))
            .child(self.card(rows))
    }

    /// The expanded options panel under a row: one control per declared
    /// option, writing back through `on_set_option`.
    fn options_panel(
        &mut self,
        ext_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(row) = self.extensions.get(ext_index).cloned() else {
            return div().into_any_element();
        };

        let mut panel = div()
            .mx(px(6.0))
            .px(px(14.0))
            .py(px(10.0))
            .bg(CARD)
            .border_1()
            .border_color(CARD_BORDER)
            .rounded(px(10.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

        for field in &row.options {
            let label = div()
                .w(px(120.0))
                .flex()
                .flex_none()
                .items_center()
                .text_size(px(12.5))
                .text_color(SECONDARY)
                .child(field.label.clone());

            let control: gpui::AnyElement = match &field.kind {
                OptionFieldKind::Toggle => {
                    let on = field.value == "1";
                    let id = field.id.clone();
                    div()
                        .id(gpui::SharedString::from(format!(
                            "opt-toggle-{ext_index}-{}",
                            field.id
                        )))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                (this.on_set_option)(ext_index, id.clone(), toggle_value(&on), cx);
                            }),
                        )
                        .child(switch(on))
                        .into_any_element()
                }

                OptionFieldKind::Choice { values, labels } => {
                    let mut chips = div().flex().flex_wrap().gap(px(6.0));
                    for (value_index, value) in values.iter().enumerate() {
                        let selected = *value == field.value;
                        let label_text = labels
                            .get(value_index)
                            .cloned()
                            .unwrap_or_else(|| value.clone());
                        let value = value.clone();
                        chips = chips.child(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "opt-chip-{ext_index}-{}-{value_index}",
                                    field.id
                                )))
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(7.0))
                                .text_size(px(12.0))
                                .map(|s| {
                                    if selected {
                                        s.bg(ACCENT).text_color(rgba_const(0xffffffff))
                                    } else {
                                        s.bg(TRACK_OFF)
                                            .text_color(SECONDARY)
                                            .hover(|h| h.text_color(TEXT))
                                    }
                                })
                                .child(label_text)
                                .on_mouse_down(MouseButton::Left, {
                                    let field_id = field.id.clone();
                                    cx.listener(move |this, _, _, cx| {
                                        (this.on_set_option)(
                                            ext_index,
                                            field_id.clone(),
                                            value.clone(),
                                            cx,
                                        );
                                    })
                                }),
                        );
                    }
                    chips.into_any_element()
                }

                OptionFieldKind::Text { .. } | OptionFieldKind::Secret => {
                    let multiline = matches!(field.kind, OptionFieldKind::Text { multiline: true });
                    // Keyed by extension slot + option id, so the editing
                    // state survives re-renders (which happen on every write).
                    let key: gpui::SharedString =
                        format!("opt-input-{ext_index}-{}", field.id).into();
                    let element_id = gpui::ElementId::Name(key.clone());
                    let initial = field.value.clone();
                    let state = gpui_elements::editable_text::EditableTextState::use_keyed_init(
                        element_id.clone(),
                        window,
                        cx,
                        move |_, _| {
                            gpui_elements::editable_text::StringStorage::from(initial.clone())
                        },
                    );

                    // One subscription per field, on the frame it first appears.
                    if self.subscribed_text.insert(key.to_string()) {
                        let id = field.id.clone();
                        cx.subscribe(
                            &state,
                            move |this,
                                  state,
                                  _: &gpui_elements::editable_text::TextChanged,
                                  cx| {
                                let text = state.read(cx).as_str().to_string();
                                (this.on_set_option)(ext_index, id.clone(), text, cx);
                            },
                        )
                        .detach();
                    }

                    gpui_elements::editable_text::text_input(element_id)
                        .state(state.downgrade())
                        .multiline(multiline)
                        .placeholder("未设置")
                        .placeholder_color(gpui::hsla(0.0, 0.0, 0.63, 1.0))
                        .h(if multiline { px(72.0) } else { px(28.0) })
                        .px(px(8.0))
                        .border_1()
                        .border_color(CARD_BORDER)
                        .rounded(px(7.0))
                        .text_size(px(12.5))
                        .into_any_element()
                }
            };

            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(label)
                    .child(control),
            );
        }

        panel.into_any_element()
    }

    fn about(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(self.heading("关于", "选中文本，即刻动作。"))
            .child(self.card(vec![
                div()
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(format!("flyclip v{}", self.version))
                    .into_any_element(),
                div()
                    .text_size(px(12.5))
                    .text_color(SECONDARY)
                    .child("Windows 划词动作条，界面由 GPUI 渲染。")
                    .into_any_element(),
                div()
                    .text_size(px(12.5))
                    .text_color(SECONDARY)
                    .child("github.com/flyclip/flyclip")
                    .into_any_element(),
            ]))
    }
}
