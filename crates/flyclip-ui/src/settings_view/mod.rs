//! The settings window: modern, themed, bilingual, modularized architecture.

use gpui::{
    App, Context, Entity, FocusHandle, MouseButton, Render, SharedString, Window, div, prelude::*,
    px, svg,
};

use crate::i18n::{I18n, Language};
use crate::rgba_const;
use crate::theme::{Theme, ThemeMode};

pub mod about_tab;
pub mod components;
pub mod dialogs;
pub mod extensions_tab;
pub mod general_tab;
pub mod overview_tab;
pub mod rules_tab;
pub mod types;

pub use types::{
    Banner, Callback, CustomIconDialogState, ExtensionActionInfo, ExtensionKind, ExtensionRow,
    InstallDialog, OptionField, OptionFieldKind, Page, RulesTab, RunningAppInfo, SettingsCallbacks,
    SettingsTooltip, UpdateDialogState,
};

pub struct SettingsView {
    pub version: SharedString,
    pub auto_trigger: bool,
    pub clipboard_fallback: bool,
    pub hold_trigger: bool,
    pub start_with_windows: bool,
    pub clipboard_stood_down: bool,
    pub hotkey: String,
    pub hotkey_active: bool,
    pub hotkey_recording: bool,
    pub hotkey_focus_handle: FocusHandle,
    pub bar_offset: i32,
    pub action_count: usize,
    pub extensions: Vec<ExtensionRow>,
    pub install_dialog: Option<InstallDialog>,
    pub delete_dialog: Option<usize>,
    pub banner: Option<Banner>,
    pub theme_mode: ThemeMode,
    pub language: Language,
    pub search_input: Entity<crate::text_input::TextInput>,
    pub option_inputs: std::collections::HashMap<String, Entity<crate::text_input::TextInput>>,
    pub open_option_dropdown: Option<String>,
    pub theme_menu_open: bool,
    pub lang_menu_open: bool,
    pub drag_hover_index: Option<usize>,
    pub dragging_extension: Option<usize>,
    pub options_dialog: Option<usize>,
    pub custom_icon_dialog: Option<CustomIconDialogState>,
    pub showing_description_index: Option<usize>,
    pub update_dialog: Option<UpdateDialogState>,
    pub update_checking: bool,
    pub app_rules: Vec<flyclip_core::AppRule>,
    pub excluded_urls: Vec<String>,
    pub running_apps: Vec<RunningAppInfo>,
    pub app_picker_open: bool,
    pub app_picker_show_all: bool,
    pub app_picker_loading: bool,
    pub rules_tab: RulesTab,
    pub app_input: Entity<crate::text_input::TextInput>,
    pub url_input: Entity<crate::text_input::TextInput>,
    pub app_picker_search: Entity<crate::text_input::TextInput>,
    pub(crate) theme: Theme,
    pub(crate) i18n: I18n,
    pub(crate) page: Page,
    pub(crate) on_toggle_auto: Callback,
    pub(crate) on_toggle_fallback: Callback,
    pub(crate) on_toggle_hold: Callback,
    pub(crate) on_toggle_autostart: Callback,
    pub(crate) on_open_extensions: Callback,
    pub(crate) on_toggle_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub(crate) on_reorder_extension: Box<dyn Fn(usize, usize, &mut App) + 'static>,
    pub(crate) on_set_option: Box<dyn Fn(usize, String, String, &mut App) + 'static>,
    pub(crate) on_set_extension_icon: Box<dyn Fn(usize, Option<String>, &mut App) + 'static>,
    pub(crate) on_confirm_install: Callback,
    pub(crate) on_cancel_install: Callback,
    pub(crate) on_delete_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub(crate) on_update_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub(crate) on_add_separator: Callback,
    pub(crate) on_add_excluded_app: Box<dyn Fn(String, &mut App) + 'static>,
    pub(crate) on_remove_excluded_app: Box<dyn Fn(usize, &mut App) + 'static>,
    pub(crate) on_set_app_rule_mode:
        Box<dyn Fn(usize, flyclip_core::AppCaptureMode, &mut App) + 'static>,
    pub(crate) on_add_excluded_url: Box<dyn Fn(String, &mut App) + 'static>,
    pub(crate) on_remove_excluded_url: Box<dyn Fn(usize, &mut App) + 'static>,
    pub(crate) on_browse_exe_app: Box<dyn Fn(&mut App) + 'static>,
    pub(crate) on_set_theme: Box<dyn Fn(ThemeMode, &mut App) + 'static>,
    pub(crate) on_set_language: Box<dyn Fn(Language, &mut App) + 'static>,
    pub(crate) on_set_bar_offset: Box<dyn Fn(i32, &mut App) + 'static>,
    pub(crate) on_set_hotkey: Box<dyn Fn(String, &mut App) + 'static>,
    pub(crate) on_check_update: Callback,
    pub(crate) on_download_update: Box<dyn Fn(String, String, &mut App) + 'static>,
    pub(crate) on_install_update: Box<dyn Fn(String, &mut App) + 'static>,
    pub(crate) on_open_release_url: Box<dyn Fn(String, &mut App) + 'static>,
    pub(crate) drop_extension: Box<dyn Fn(Vec<std::path::PathBuf>, &mut App) + 'static>,
}

impl SettingsView {
    pub fn new(
        version: &str,
        callbacks: SettingsCallbacks,
        sys_dark: bool,
        sys_zh: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme_mode = ThemeMode::System;
        let language = Language::System;
        let theme = Theme::for_mode(theme_mode, sys_dark);
        let i18n = I18n::new(language, sys_zh);
        let search_input =
            cx.new(|cx| crate::text_input::TextInput::new(i18n.search_placeholder(), cx));
        cx.subscribe(
            &search_input,
            |_this, search_input, event: &crate::text_input::TextInputEvent, cx| match event {
                crate::text_input::TextInputEvent::Change(_) => cx.notify(),
                crate::text_input::TextInputEvent::Escape => {
                    search_input.update(cx, |input, cx| input.clear(cx));
                    cx.notify();
                }
            },
        )
        .detach();

        // Helper to create and subscribe text inputs with consistent event handling
        let create_text_input = |placeholder: &str, cx: &mut Context<Self>| {
            let input = cx.new(|cx| crate::text_input::TextInput::new(placeholder, cx));
            cx.subscribe(
                &input,
                |_this, input, event: &crate::text_input::TextInputEvent, cx| match event {
                    crate::text_input::TextInputEvent::Change(_) => cx.notify(),
                    crate::text_input::TextInputEvent::Escape => {
                        input.update(cx, |input, cx| input.clear(cx));
                        cx.notify();
                    }
                },
            )
            .detach();
            input
        };

        let app_input = create_text_input(&i18n.add_app_placeholder(), cx);
        let url_input = create_text_input(&i18n.add_url_placeholder(), cx);
        let app_picker_search = create_text_input(&i18n.picker_search_placeholder(), cx);

        Self {
            version: version.into(),
            auto_trigger: true,
            clipboard_fallback: false,
            hold_trigger: true,
            start_with_windows: false,
            clipboard_stood_down: false,
            hotkey: String::new(),
            hotkey_active: false,
            hotkey_recording: false,
            hotkey_focus_handle: cx.focus_handle(),
            bar_offset: 0,
            action_count: 0,
            extensions: Vec::new(),
            install_dialog: None,
            delete_dialog: None,
            banner: None,
            theme_mode,
            language,
            search_input,
            app_input,
            url_input,
            app_picker_search,
            app_rules: Vec::new(),
            excluded_urls: Vec::new(),
            running_apps: Vec::new(),
            app_picker_open: false,
            app_picker_show_all: false,
            app_picker_loading: false,
            rules_tab: RulesTab::Apps,
            option_inputs: std::collections::HashMap::new(),
            open_option_dropdown: None,
            theme_menu_open: false,
            lang_menu_open: false,
            drag_hover_index: None,
            dragging_extension: None,
            options_dialog: None,
            custom_icon_dialog: None,
            showing_description_index: None,
            update_dialog: None,
            update_checking: false,
            theme,
            i18n,
            page: Page::Overview,
            on_toggle_auto: callbacks.toggle_auto,
            on_toggle_fallback: callbacks.toggle_fallback,
            on_toggle_hold: callbacks.toggle_hold,
            on_toggle_autostart: callbacks.toggle_autostart,
            on_open_extensions: callbacks.open_extensions,
            on_toggle_extension: callbacks.toggle_extension,
            on_reorder_extension: callbacks.reorder_extension,
            on_set_option: callbacks.set_option,
            on_set_extension_icon: callbacks.set_extension_icon,
            on_confirm_install: callbacks.confirm_install,
            on_cancel_install: callbacks.cancel_install,
            on_delete_extension: callbacks.delete_extension,
            on_update_extension: callbacks.update_extension,
            on_add_separator: callbacks.add_separator,
            on_add_excluded_app: callbacks.add_excluded_app,
            on_remove_excluded_app: callbacks.remove_excluded_app,
            on_set_app_rule_mode: callbacks.set_app_rule_mode,
            on_add_excluded_url: callbacks.add_excluded_url,
            on_remove_excluded_url: callbacks.remove_excluded_url,
            on_browse_exe_app: callbacks.browse_exe_app,
            on_set_theme: callbacks.set_theme,
            on_set_language: callbacks.set_language,
            on_set_bar_offset: callbacks.set_bar_offset,
            on_set_hotkey: callbacks.set_hotkey,
            on_check_update: callbacks.check_update,
            on_download_update: callbacks.download_update,
            on_install_update: callbacks.install_update,
            on_open_release_url: callbacks.open_release_url,
            drop_extension: callbacks.drop_extension,
        }
    }

    pub fn set_theme_mode(
        &mut self,
        mode: ThemeMode,
        system_is_dark: bool,
        cx: &mut Context<Self>,
    ) {
        self.theme_mode = mode;
        self.theme = Theme::for_mode(mode, system_is_dark);
        cx.notify();
    }

    pub fn set_language(&mut self, lang: Language, system_is_zh: bool, cx: &mut Context<Self>) {
        self.language = lang;
        self.i18n = I18n::new(lang, system_is_zh);
        self.search_input.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.search_placeholder(), cx);
        });
        self.app_input.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.add_app_placeholder(), cx);
        });
        self.url_input.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.add_url_placeholder(), cx);
        });
        self.app_picker_search.update(cx, |input, cx| {
            input.set_placeholder(self.i18n.picker_search_placeholder(), cx);
        });
        cx.notify();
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

    pub fn open_custom_icon_dialog(&mut self, ext_index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.extensions.get(ext_index) else {
            return;
        };
        let default_icon_id = crate::bar_view::DEFAULT_LIBRARY_ICON_ID.to_string();

        let (use_icon, selected_icon_id) = match &row.custom_icon {
            Some(ci)
                if ci == crate::bar_view::CUSTOM_ICON_TEXT
                    || ci == crate::bar_view::CUSTOM_ICON_NONE =>
            {
                (false, default_icon_id)
            }
            Some(ci) => {
                let icon_id = if crate::bar_view::named_icon(ci).is_some() {
                    ci.clone()
                } else {
                    default_icon_id
                };
                (true, icon_id)
            }
            None => {
                let declared_icon = row.actions.first().and_then(|a| a.icon_name.as_deref());
                match declared_icon.and_then(crate::bar_view::named_icon) {
                    Some(_) => (true, declared_icon.unwrap().to_string()),
                    None => (false, default_icon_id),
                }
            }
        };
        let original_title = row
            .actions
            .first()
            .map(|a| a.title.clone())
            .unwrap_or_else(|| row.name.clone());

        self.custom_icon_dialog = Some(CustomIconDialogState {
            ext_index,
            ext_name: row.name.clone(),
            original_title,
            use_icon,
            selected_icon_id,
        });
        cx.notify();
    }

    pub fn set_on_set_extension_icon(
        &mut self,
        callback: Box<dyn Fn(usize, Option<String>, &mut App) + 'static>,
    ) {
        self.on_set_extension_icon = callback;
    }

    /// Checks if a process name is already present in app_rules.
    pub fn is_app_excluded(&self, process_name: &str) -> bool {
        self.app_rules.iter().any(|r| {
            let p = r.pattern.trim();
            let proc_clean = process_name.trim();
            p.eq_ignore_ascii_case(proc_clean)
                || p.strip_suffix(".exe")
                    .unwrap_or(p)
                    .eq_ignore_ascii_case(proc_clean.strip_suffix(".exe").unwrap_or(proc_clean))
        })
    }

    pub fn prune_option_inputs(&mut self, active_ext_ids: &[String]) {
        self.option_inputs.retain(|k, _| {
            if let Some((id, _)) = k.rsplit_once(':') {
                active_ext_ids.iter().any(|s| s == id)
            } else {
                false
            }
        });
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let tabs = [
            (Page::Overview, i.nav_overview(), "icons/grid.svg"),
            (Page::Extensions, i.nav_extensions(), "icons/extensions.svg"),
            (Page::Rules, i.nav_rules(), "icons/sliders.svg"),
            (Page::General, i.nav_general(), "icons/home.svg"),
            (Page::About, i.nav_about(), "icons/info.svg"),
        ];

        let enabled_ext_count = self.extensions.iter().filter(|e| e.enabled).count();
        let rules_count = self.app_rules.len() + self.excluded_urls.len();

        let mut nav = div().flex().flex_col().gap(px(4.0));
        for (page, label, icon) in tabs {
            let active = self.page == page;
            let theme_subtle = t.accent_subtle;
            let theme_accent = t.accent;
            let theme_hover_overlay = t.hover_overlay;
            let theme_text_sec = t.text_secondary;
            let theme_text_prim = t.text_primary;

            let row = div()
                .id(gpui::SharedString::from(format!("nav-{label}")))
                .px(px(12.0))
                .py(px(8.5))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .map(|s| {
                    if active {
                        s.bg(theme_subtle)
                            .text_color(theme_accent)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                    } else {
                        s.text_color(theme_text_sec)
                            .hover(move |h| h.bg(theme_hover_overlay).text_color(theme_text_prim))
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.page = page;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(svg().path(icon).size(px(16.0)).text_color(if active {
                            theme_accent
                        } else {
                            theme_text_sec
                        }))
                        .child(div().text_size(px(13.5)).child(label)),
                );

            let row = if page == Page::Extensions {
                row.child(
                    div()
                        .px(px(6.5))
                        .py(px(1.5))
                        .rounded_full()
                        .bg(if active { theme_accent } else { t.track_off })
                        .text_color(if active {
                            rgba_const(0xffffffff)
                        } else {
                            theme_text_sec
                        })
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(format!("{enabled_ext_count}")),
                )
            } else if page == Page::Rules && rules_count > 0 {
                row.child(
                    div()
                        .px(px(6.5))
                        .py(px(1.5))
                        .rounded_full()
                        .bg(if active { theme_accent } else { t.track_off })
                        .text_color(if active {
                            rgba_const(0xffffffff)
                        } else {
                            theme_text_sec
                        })
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(format!("{rules_count}")),
                )
            } else {
                row
            };

            nav = nav.child(row);
        }

        div()
            .w(px(190.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(t.sidebar_bg)
            .border_r_1()
            .border_color(t.card_border)
            .p(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.0))
                    .child(
                        // App Brand Header
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .px(px(4.0))
                            .child(
                                div()
                                    .size(px(32.0))
                                    .rounded(px(8.0))
                                    .bg(t.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/paste.svg")
                                            .size(px(17.0))
                                            .text_color(rgba_const(0xffffffff)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(15.0))
                                            .text_color(t.text_primary)
                                            .child("FlyClip"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(t.text_muted)
                                            .child(format!("v{}", self.version)),
                                    ),
                            ),
                    )
                    .child(nav),
            )
    }

    fn banner_element(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let banner = self.banner.as_ref()?;
        let t = &self.theme;

        let bg_color = if banner.is_error {
            t.danger_subtle
        } else {
            t.success_subtle
        };
        let border_color = if banner.is_error { t.danger } else { t.success };
        let text_color = if banner.is_error { t.danger } else { t.success };
        let icon_path = if banner.is_error {
            "icons/error.svg"
        } else {
            "icons/check.svg"
        };

        Some(
            div()
                .id("settings-banner")
                .p(px(12.0))
                .rounded(px(10.0))
                .bg(bg_color)
                .border_1()
                .border_color(border_color)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(svg().path(icon_path).size(px(16.0)).text_color(text_color))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(text_color)
                                .child(banner.message.clone()),
                        ),
                )
                .child(
                    div()
                        .id("banner-close")
                        .size(px(20.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .hover(|h| h.bg(t.hover_overlay))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.banner = None;
                                cx.notify();
                            }),
                        )
                        .child("✕"),
                ),
        )
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.page {
            Page::Overview => self.overview(cx).into_any_element(),
            Page::Extensions => self.extensions_page(window, cx).into_any_element(),
            Page::Rules => self.rules_page(window, cx).into_any_element(),
            Page::General => self.general(cx).into_any_element(),
            Page::About => self.about(cx).into_any_element(),
        }
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;

        let base = div()
            .size_full()
            .flex()
            .bg(theme.bg)
            .text_color(theme.text_primary)
            .on_drop(
                cx.listener(|this, paths: &gpui::ExternalPaths, _window, cx| {
                    (this.drop_extension)(paths.paths().to_vec(), cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.theme_menu_open
                        || this.lang_menu_open
                        || this.open_option_dropdown.is_some()
                    {
                        this.theme_menu_open = false;
                        this.lang_menu_open = false;
                        this.open_option_dropdown = None;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(from) = this.dragging_extension.take() {
                        if let Some(to) = this.drag_hover_index.take() {
                            if from != to {
                                (this.on_reorder_extension)(from, to, cx);
                            }
                        }
                        this.drag_hover_index = None;
                        cx.notify();
                    }
                }),
            );
        let modal_open = self.install_dialog.is_some()
            || self.delete_dialog.is_some()
            || self.options_dialog.is_some()
            || self.custom_icon_dialog.is_some()
            || self.showing_description_index.is_some()
            || self.app_picker_open
            || self.update_dialog.is_some();

        let mut scroll_pane = div()
            .id("page-scroll")
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(24.0))
            .children(self.banner_element(cx))
            .child(self.content(window, cx));

        if !modal_open {
            scroll_pane = scroll_pane.overflow_y_scroll();
        } else {
            scroll_pane = scroll_pane.overflow_hidden();
        }

        let base = base.child(self.sidebar(cx)).child(scroll_pane);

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
        } else if let Some(index) = self.options_dialog {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.options_dialog_overlay(index, window, cx))
        } else if let Some(state) = self.custom_icon_dialog.clone() {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.custom_icon_dialog_overlay(&state, cx))
        } else if let Some(index) = self.showing_description_index {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.description_tooltip_overlay(index, cx))
        } else if self.app_picker_open {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.app_picker_dialog_overlay(window, cx))
        } else if let Some(update) = self.update_dialog.clone() {
            div()
                .relative()
                .size_full()
                .child(base)
                .child(self.update_dialog_overlay(&update, cx))
        } else {
            div().size_full().child(base)
        }
    }
}
