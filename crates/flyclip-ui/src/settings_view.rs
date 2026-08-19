//! The settings window: modern, themed, bilingual, inspired by Zed / Raycast / Navop.

use gpui::{
    App, Context, Entity, FocusHandle, MouseButton, Render, SharedString, Window, div, prelude::*,
    px, svg,
};

use crate::i18n::{I18n, Language};
use crate::rgba_const;
use crate::theme::{Theme, ThemeMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Extensions,
    Rules,
    General,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RulesTab {
    #[default]
    Apps,
    Websites,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningAppInfo {
    pub process_name: String,
    pub process_name_lower: String,
    pub window_title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionKind {
    Builtin,
    Local,
    Online { source_url: String },
    Separator,
}

/// Information about one action inside an extension, used for dynamic live preview and execution.
#[derive(Clone, Debug)]
pub struct ExtensionActionInfo {
    pub title: String,
    pub icon_name: Option<String>,
    pub is_paste: bool,
}

/// One row of the extension list.
#[derive(Clone, Debug)]
pub struct ExtensionRow {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub enabled: bool,
    pub failed: bool,
    pub kind: ExtensionKind,
    /// The options this extension declares, resolved to their current values.
    pub options: Vec<OptionField>,
    /// The individual actions provided by this extension.
    pub actions: Vec<ExtensionActionInfo>,
    /// Custom icon ID or "text" override, if configured by user.
    pub custom_icon: Option<String>,
}

/// State for the Custom Icon & Appearance Dialog.
#[derive(Clone, Debug)]
pub struct CustomIconDialogState {
    pub ext_index: usize,
    pub ext_name: String,
    pub original_title: String,
    /// Whether user selected "Icon" mode (true) vs "Text Title" mode (false)
    pub use_icon: bool,
    /// Currently selected library icon ID
    pub selected_icon_id: String,
}

impl ExtensionRow {
    pub fn is_builtin(&self) -> bool {
        matches!(self.kind, ExtensionKind::Builtin)
    }

    pub fn is_online(&self) -> bool {
        matches!(self.kind, ExtensionKind::Online { .. })
    }

    pub fn is_separator(&self) -> bool {
        matches!(self.kind, ExtensionKind::Separator)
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
    Choice {
        values: Vec<String>,
        labels: Vec<String>,
    },
    Text {
        multiline: bool,
    },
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

/// A native tooltip view rendered in the root overlay layer.
pub struct SettingsTooltip {
    text: SharedString,
}

impl SettingsTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl Render for SettingsTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(rgba_const(0x1a1a1cf6))
            .border_1()
            .border_color(rgba_const(0x3b82f666))
            .shadow_lg()
            .text_size(px(11.5))
            .text_color(rgba_const(0xffffffff))
            .whitespace_nowrap()
            .child(self.text.clone())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateDialogState {
    UpdateAvailable {
        current_version: String,
        latest_version: String,
        release_notes: String,
        html_url: String,
        installer_url: Option<String>,
        portable_url: Option<String>,
        is_portable: bool,
    },
    Downloading {
        latest_version: String,
        percent: Option<f32>,
        status: String,
    },
    ReadyToInstall {
        installer_path: String,
    },
    UpToDate {
        version: String,
    },
    Error(String),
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
    pub excluded_apps: Vec<String>,
    pub excluded_urls: Vec<String>,
    pub running_apps: Vec<RunningAppInfo>,
    pub app_picker_open: bool,
    pub app_picker_show_all: bool,
    pub app_picker_loading: bool,
    pub rules_tab: RulesTab,
    pub app_input: Entity<crate::text_input::TextInput>,
    pub url_input: Entity<crate::text_input::TextInput>,
    pub app_picker_search: Entity<crate::text_input::TextInput>,
    theme: Theme,
    i18n: I18n,
    page: Page,
    on_toggle_auto: Callback,
    on_toggle_fallback: Callback,
    on_toggle_hold: Callback,
    on_toggle_autostart: Callback,
    on_open_extensions: Callback,
    on_toggle_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    on_reorder_extension: Box<dyn Fn(usize, usize, &mut App) + 'static>,
    on_set_option: Box<dyn Fn(usize, String, String, &mut App) + 'static>,
    on_set_extension_icon: Box<dyn Fn(usize, Option<String>, &mut App) + 'static>,
    on_confirm_install: Callback,
    on_cancel_install: Callback,
    on_delete_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    on_update_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    on_add_separator: Callback,
    on_add_excluded_app: Box<dyn Fn(String, &mut App) + 'static>,
    on_remove_excluded_app: Box<dyn Fn(usize, &mut App) + 'static>,
    on_add_excluded_url: Box<dyn Fn(String, &mut App) + 'static>,
    on_remove_excluded_url: Box<dyn Fn(usize, &mut App) + 'static>,
    on_browse_exe_app: Box<dyn Fn(&mut App) + 'static>,
    on_set_theme: Box<dyn Fn(ThemeMode, &mut App) + 'static>,
    on_set_language: Box<dyn Fn(Language, &mut App) + 'static>,
    on_set_bar_offset: Box<dyn Fn(i32, &mut App) + 'static>,
    on_set_hotkey: Box<dyn Fn(String, &mut App) + 'static>,
    on_check_update: Callback,
    on_download_update: Box<dyn Fn(String, String, &mut App) + 'static>,
    on_install_update: Box<dyn Fn(String, &mut App) + 'static>,
    on_open_release_url: Box<dyn Fn(String, &mut App) + 'static>,
}

pub struct SettingsCallbacks {
    pub toggle_auto: Callback,
    pub toggle_fallback: Callback,
    pub toggle_hold: Callback,
    pub toggle_autostart: Callback,
    pub open_extensions: Callback,
    pub toggle_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub reorder_extension: Box<dyn Fn(usize, usize, &mut App) + 'static>,
    pub set_option: Box<dyn Fn(usize, String, String, &mut App) + 'static>,
    pub set_extension_icon: Box<dyn Fn(usize, Option<String>, &mut App) + 'static>,
    pub confirm_install: Callback,
    pub cancel_install: Callback,
    pub delete_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub update_extension: Box<dyn Fn(usize, &mut App) + 'static>,
    pub add_separator: Callback,
    pub add_excluded_app: Box<dyn Fn(String, &mut App) + 'static>,
    pub remove_excluded_app: Box<dyn Fn(usize, &mut App) + 'static>,
    pub add_excluded_url: Box<dyn Fn(String, &mut App) + 'static>,
    pub remove_excluded_url: Box<dyn Fn(usize, &mut App) + 'static>,
    pub browse_exe_app: Box<dyn Fn(&mut App) + 'static>,
    pub set_theme: Box<dyn Fn(ThemeMode, &mut App) + 'static>,
    pub set_language: Box<dyn Fn(Language, &mut App) + 'static>,
    pub set_bar_offset: Box<dyn Fn(i32, &mut App) + 'static>,
    pub set_hotkey: Box<dyn Fn(String, &mut App) + 'static>,
    pub check_update: Callback,
    pub download_update: Box<dyn Fn(String, String, &mut App) + 'static>,
    pub install_update: Box<dyn Fn(String, &mut App) + 'static>,
    pub open_release_url: Box<dyn Fn(String, &mut App) + 'static>,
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
            clipboard_fallback: true,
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
            excluded_apps: Vec::new(),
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

    /// Checks if a process name is already present in excluded_apps.
    pub fn is_app_excluded(&self, process_name: &str) -> bool {
        flyclip_core::contains_ignore_case(&self.excluded_apps, process_name)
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
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;

        let base = div()
            .size_full()
            .flex()
            .bg(theme.bg)
            .text_color(theme.text_primary)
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

impl SettingsView {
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
        let rules_count = self.excluded_apps.len() + self.excluded_urls.len();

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

    fn page_title(&self, title: impl Into<gpui::SharedString>) -> impl IntoElement {
        let t = &self.theme;
        let title = title.into();
        div().flex().flex_col().flex_1().min_w(px(0.0)).child(
            div()
                .text_size(px(20.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(t.text_primary)
                .child(title),
        )
    }

    fn heading(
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

    fn card(&self, children: Vec<gpui::AnyElement>) -> impl IntoElement {
        let t = &self.theme;
        div()
            .p(px(16.0))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.card_border)
            .rounded(px(12.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .children(children)
    }

    fn toggle_row(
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

    fn render_switch(&self, on: bool) -> impl IntoElement {
        let t = &self.theme;
        let track_bg = if on { t.track_on } else { t.track_off };

        div()
            .w(px(38.0))
            .h(px(22.0))
            .p(px(2.0))
            .rounded_full()
            .bg(track_bg)
            .flex()
            .items_center()
            .map(|s| {
                if on {
                    s.justify_end()
                } else {
                    s.justify_start()
                }
            })
            .child(div().size(px(18.0)).rounded_full().bg(t.thumb).shadow_sm())
    }

    // ==========================================
    // OVERVIEW PAGE
    // ==========================================
    fn overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let enabled_exts = self.extensions.iter().filter(|e| e.enabled).count();
        let total_exts = self.extensions.len();

        let stat_card = |icon: &'static str, label: String, tooltip_text: String, value: String| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .p(px(14.0))
                .bg(t.card_bg)
                .border_1()
                .border_color(t.card_border)
                .rounded(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(t.text_secondary)
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .id("stat-ext-info")
                                        .tooltip(move |_window, cx| {
                                            cx.new(|_| SettingsTooltip::new(tooltip_text.clone()))
                                                .into()
                                        })
                                        .size(px(18.0))
                                        .rounded(px(4.0))
                                        .hover(|h| h.bg(t.hover_overlay))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/info.svg")
                                                .size(px(12.0))
                                                .text_color(t.text_muted),
                                        ),
                                ),
                        )
                        .child(
                            svg()
                                .path(icon)
                                .size(px(16.0))
                                .text_color(t.accent)
                                .flex_shrink_0(),
                        ),
                )
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(value),
                )
        };

        let toggle_card =
            |id_str: &'static str,
             label: String,
             desc: String,
             enabled: bool,
             callback: Box<dyn Fn(&mut Self, &mut Context<Self>) + 'static>| {
                div()
                    .id(gpui::SharedString::from(format!(
                        "overview-toggle-{id_str}"
                    )))
                    .flex_1()
                    .min_w(px(0.0))
                    .p(px(14.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|h| h.bg(t.hover_overlay))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            callback(this, cx);
                        }),
                    )
                    // Row 1: Label + Info Tooltip Button
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!("info-btn-{id_str}")))
                                    .tooltip(move |_window, cx| {
                                        cx.new(|_| SettingsTooltip::new(desc.clone())).into()
                                    })
                                    .size(px(18.0))
                                    .rounded(px(4.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .path("icons/info.svg")
                                            .size(px(12.0))
                                            .text_color(t.text_muted),
                                    ),
                            ),
                    )
                    // Row 2: Toggle Switch (left) + Status Text (right)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.render_switch(enabled))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(if enabled {
                                        t.text_primary
                                    } else {
                                        t.text_muted
                                    })
                                    .child(if enabled { i.enabled() } else { i.disabled() }),
                            ),
                    )
            };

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

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(self.page_title(i.overview_title()))
            .child(
                // 3 Top Cards: Auto-Trigger Toggle Card, Hold-Trigger Toggle Card, Extension Count Card
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.0))
                    // Card 1: Auto Text Selection Toggle Card
                    .child(toggle_card(
                        "auto",
                        i.auto_trigger_label(),
                        i.auto_trigger_desc(),
                        self.auto_trigger,
                        Box::new(|this, cx| (this.on_toggle_auto)(cx)),
                    ))
                    // Card 2: Hold Trigger Toggle Card
                    .child(toggle_card(
                        "hold",
                        i.hold_trigger_label(),
                        i.hold_trigger_desc(),
                        self.hold_trigger,
                        Box::new(|this, cx| (this.on_toggle_hold)(cx)),
                    ))
                    // Card 3: Mounted Extensions Count Card
                    .child(stat_card(
                        "icons/extensions.svg",
                        i.stat_extensions(),
                        i.ext_active(),
                        format!("{enabled_exts} / {total_exts}"),
                    )),
            )
            .child(
                // 1. Text Selection Mode Preview Card
                div()
                    .p(px(16.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(i.preview_selection_title()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(i.preview_selection_desc()),
                            ),
                    )
                    .child(
                        div()
                            .py(px(16.0))
                            .rounded(px(8.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if selection_buttons.is_empty() {
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.text_muted)
                                    .child(i.no_active_extensions())
                                    .into_any_element()
                            } else {
                                div()
                                    .h(px(40.0))
                                    .px(px(4.0))
                                    .bg(rgba_const(0x2b2b2ef2))
                                    .border_1()
                                    .border_color(rgba_const(0xffffff1c))
                                    .rounded(px(8.0))
                                    .shadow_lg()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .children(selection_buttons)
                                    .into_any_element()
                            }),
                    ),
            )
            .child(
                // 2. Long-Press / Paste Mode Preview Card
                div()
                    .p(px(16.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(i.preview_hold_title()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(i.preview_hold_desc()),
                            ),
                    )
                    .child(
                        div()
                            .py(px(16.0))
                            .rounded(px(8.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if hold_buttons.is_empty() {
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.text_muted)
                                    .child(i.no_active_paste_extensions())
                                    .into_any_element()
                            } else {
                                div()
                                    .h(px(40.0))
                                    .px(px(4.0))
                                    .bg(rgba_const(0x2b2b2ef2))
                                    .border_1()
                                    .border_color(rgba_const(0xffffff1c))
                                    .rounded(px(8.0))
                                    .shadow_lg()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .children(hold_buttons)
                                    .into_any_element()
                            }),
                    ),
            )
    }

    // ==========================================
    // EXTENSIONS HUB PAGE
    // ==========================================
    fn extensions_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.clone();
        let i = self.i18n;

        let query = self.search_input.read(cx).text().trim().to_lowercase();

        let mut matching_indices = Vec::new();
        for (index, row) in self.extensions.iter().enumerate() {
            if !query.is_empty() {
                let match_name = row.name.to_lowercase().contains(&query);
                let match_detail = row.detail.to_lowercase().contains(&query);
                if !match_name && !match_detail {
                    continue;
                }
            }
            matching_indices.push(index);
        }

        let mut list = div().flex().flex_col().gap(px(10.0));

        for &index in matching_indices.iter() {
            // Show drop indicator before this card
            if let Some(hover_idx) = self.drag_hover_index {
                if hover_idx == index {
                    list = list.child(div().h(px(3.0)).w_full().bg(t.accent).rounded(px(2.0)));
                }
            }

            list = list.child(self.extension_card(index, window, cx));
        }

        // Drop indicator at the end
        if let Some(hover_idx) = self.drag_hover_index {
            if hover_idx >= matching_indices.len() {
                list = list.child(div().h(px(3.0)).w_full().bg(t.accent).rounded(px(2.0)));
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(self.page_title(i.ext_title()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-add-separator")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.border_color(t.card_border_hover))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(t.text_primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_add_separator)(cx);
                                        }),
                                    )
                                    .child("➕")
                                    .child(i.add_separator()),
                            )
                            .child(
                                div()
                                    .id("btn-open-ext-folder")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.border_color(t.card_border_hover))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(t.text_primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_open_extensions)(cx);
                                        }),
                                    )
                                    .child("📂")
                                    .child(i.open_ext_folder()),
                            )
                            .child(
                                div()
                                    .id("btn-explore-market")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(t.accent)
                                    .hover(|h| h.bg(t.accent_hover))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgba_const(0xffffffff))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|_, _, _, _| {
                                            let _ = flyclip_exec::open_url(
                                                "https://flyclip-app.github.io/extensions/",
                                            );
                                        }),
                                    )
                                    .child("🚀")
                                    .child(i.visit_ext_market()),
                            ),
                    ),
            )
            .child({
                let is_search_focused = self.search_input.read(cx).focus_handle.is_focused(window);
                let has_query = !self.search_input.read(cx).text().is_empty();
                let search_focus_handle = self.search_input.read(cx).focus_handle.clone();

                div()
                    .id("ext-search-input")
                    .track_focus(&search_focus_handle)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(if is_search_focused {
                        t.accent
                    } else {
                        t.card_border
                    })
                    .rounded(px(9.0))
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            this.search_input.update(cx, |input, cx| {
                                input.focus_handle.focus(window, cx);
                                input.start_blink(cx);
                                input.on_mouse_down(event.position, cx);
                            });
                        }),
                    )
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        this.search_input.update(cx, |input, cx| {
                            input.handle_key_down(event, window, cx);
                        });
                    }))
                    .child(svg().path("icons/search.svg").size(px(15.0)).text_color(
                        if is_search_focused {
                            t.accent
                        } else {
                            t.text_muted
                        },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(t.text_primary)
                            .child(self.search_input.clone()),
                    )
                    .children(if has_query {
                        Some(
                            div()
                                .id("btn-clear-search")
                                .px(px(4.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .hover(|h| h.bg(t.hover_overlay))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .text_color(t.text_muted)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.search_input.update(cx, |input, cx| {
                                            input.clear(cx);
                                        });
                                    }),
                                )
                                .child("✕"),
                        )
                    } else {
                        None
                    })
            })
            .child(list)
    }

    fn extension_card(
        &mut self,
        index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = self.theme.clone();
        let i = self.i18n;

        let Some(row) = self.extensions.get(index).cloned() else {
            return div().into_any_element();
        };

        let has_options = !row.options.is_empty();
        let enabled = row.enabled;
        let is_builtin = row.is_builtin();
        let is_online = row.is_online();
        let is_sep = row.is_separator();

        let tag_label = match row.kind {
            ExtensionKind::Builtin => i.tag_builtin(),
            ExtensionKind::Online { .. } => i.tag_online(),
            ExtensionKind::Local => i.tag_local(),
            ExtensionKind::Separator => i.tag_separator(),
        };

        let initial_char = row.name.chars().next().unwrap_or('★');

        // Check if this card is being dragged
        let is_dragging = self.dragging_extension == Some(index);

        let card_container = div()
            .id(gpui::SharedString::from(format!("ext-card-{index}")))
            .bg(t.card_bg)
            .border_1()
            .border_color(if is_dragging { t.accent } else { t.card_border })
            .rounded(px(10.0))
            .flex()
            .items_center()
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.dragging_extension.is_some() && this.drag_hover_index != Some(index) {
                    this.drag_hover_index = Some(index);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if let Some(from) = this.dragging_extension.take() {
                        let to = this.drag_hover_index.take().unwrap_or(index);
                        if from != to {
                            (this.on_reorder_extension)(from, to, cx);
                        }
                        this.drag_hover_index = None;
                        cx.notify();
                    }
                }),
            );

        let top_row = div()
            .h(px(56.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .flex_1()
            .min_w(px(0.0))
            .child(
                // Drag handle
                div()
                    .id(gpui::SharedString::from(format!("drag-handle-{index}")))
                    .tooltip(move |_window, cx| {
                        let label = i.drag_to_reorder();
                        cx.new(|_| SettingsTooltip::new(label)).into()
                    })
                    .flex_shrink_0()
                    .size(px(28.0))
                    .rounded(px(6.0))
                    .hover(|h| h.bg(t.hover_overlay))
                    .cursor_grab()
                    .active(|a| a.cursor_grabbing())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.5))
                    .text_color(if is_dragging { t.accent } else { t.text_muted })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.dragging_extension = Some(index);
                            this.drag_hover_index = Some(index);
                            cx.notify();
                        }),
                    )
                    .child("⋮⋮"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        // Extension Icon Badge
                        if is_sep {
                            div()
                                .size(px(32.0))
                                .flex_shrink_0()
                                .rounded(px(7.0))
                                .bg(t.bg)
                                .border_1()
                                .border_color(t.card_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(div().w(px(2.0)).h(px(16.0)).bg(t.accent).rounded(px(1.0)))
                        } else {
                            div()
                                .size(px(32.0))
                                .flex_shrink_0()
                                .rounded(px(7.0))
                                .bg(t.accent_subtle)
                                .border_1()
                                .border_color(t.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(14.0))
                                .text_color(t.accent)
                                .child(initial_char.to_string())
                        },
                    )
                    .child(
                        // Extension name and tag
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(if is_sep {
                                        i.separator_title()
                                    } else {
                                        row.name.clone()
                                    }),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .text_size(px(10.5))
                                    .text_color(t.text_muted)
                                    .child(tag_label),
                            ),
                    ),
            )
            .child(
                // Right controls
                if is_sep {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!("delete-btn-{index}")))
                                .tooltip(move |_window, cx| {
                                    let label = i.delete_separator();
                                    cx.new(|_| SettingsTooltip::new(label)).into()
                                })
                                .size(px(30.0))
                                .rounded(px(6.0))
                                .hover(|h| h.bg(t.danger_subtle))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        (this.on_delete_extension)(index, cx);
                                    }),
                                )
                                .child(
                                    svg()
                                        .path("icons/trash.svg")
                                        .size(px(18.0))
                                        .text_color(t.danger),
                                ),
                        )
                } else {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .children(if has_options {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("options-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.options();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.options_dialog = Some(index);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/sliders.svg")
                                            .size(px(18.0))
                                            .text_color(t.text_secondary),
                                    ),
                            )
                        } else {
                            None
                        })
                        .children(if is_online {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("update-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.update_extension();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            (this.on_update_extension)(index, cx);
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/refresh.svg")
                                            .size(px(18.0))
                                            .text_color(t.accent),
                                    ),
                            )
                        } else {
                            None
                        })
                        .children(if !is_builtin {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("appearance-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.customize_appearance_tooltip();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.open_custom_icon_dialog(index, cx);
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/palette.svg")
                                            .size(px(18.0))
                                            .text_color(t.text_secondary),
                                    ),
                            )
                        } else {
                            None
                        })
                        .children(if !is_builtin {
                            Some(
                                div()
                                    .id(gpui::SharedString::from(format!("delete-btn-{index}")))
                                    .tooltip(move |_window, cx| {
                                        let label = i.delete_extension();
                                        cx.new(|_| SettingsTooltip::new(label)).into()
                                    })
                                    .size(px(30.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.danger_subtle))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.delete_dialog = Some(index);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/trash.svg")
                                            .size(px(18.0))
                                            .text_color(t.danger),
                                    ),
                            )
                        } else {
                            None
                        })
                        .child(
                            // Info button (shows description tooltip)
                            div()
                                .id(gpui::SharedString::from(format!("info-btn-{index}")))
                                .tooltip(move |_window, cx| {
                                    let label = i.view_details();
                                    cx.new(|_| SettingsTooltip::new(label)).into()
                                })
                                .size(px(30.0))
                                .flex_shrink_0()
                                .rounded(px(6.0))
                                .hover(|h| h.bg(t.hover_overlay))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.showing_description_index = Some(index);
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    svg()
                                        .path("icons/info.svg")
                                        .size(px(18.0))
                                        .text_color(t.text_muted),
                                ),
                        )
                        .child(
                            // Toggle switch - moved to rightmost position
                            div()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        (this.on_toggle_extension)(index, cx);
                                    }),
                                )
                                .child(self.render_switch(enabled)),
                        )
                },
            );

        card_container.child(top_row).into_any_element()
    }

    // ==========================================
    // GENERAL PREFERENCES PAGE
    // ==========================================
    fn theme_dropdown(&self, cx: &Context<Self>) -> gpui::AnyElement {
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

    fn lang_dropdown(&self, cx: &Context<Self>) -> gpui::AnyElement {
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

    // ==========================================
    // RULES MANAGEMENT PAGE (WITH TABS)
    // ==========================================
    fn rules_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                            .child(format!("{}", self.excluded_apps.len())),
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

    fn rules_apps_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                                        .child(format!("{}", self.excluded_apps.len())),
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
                if self.excluded_apps.is_empty() {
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
                    for (idx, app) in self.excluded_apps.iter().enumerate() {
                        let app_str = app.clone();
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

    fn rules_websites_page(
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

    // ==========================================
    // GENERAL PREFERENCES PAGE
    // ==========================================
    fn general(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                                                        (this.on_set_bar_offset)(
                                                            cur_offset - 2,
                                                            cx,
                                                        );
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
                                                        (this.on_set_bar_offset)(
                                                            cur_offset + 2,
                                                            cx,
                                                        );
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

    // ==========================================
    // ABOUT PAGE
    // ==========================================
    fn about(&self, cx: &mut Context<Self>) -> impl IntoElement {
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

    // ==========================================
    // DIALOG OVERLAYS
    // ==========================================
    fn install_dialog_overlay(
        &self,
        dialog: &InstallDialog,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let name = dialog.name.clone();
        let id_label = dialog
            .id
            .clone()
            .unwrap_or_else(|| "com.flyclip.extension".to_string());
        let source_label = dialog.source.clone();

        div()
            .id("install-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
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
                    .id("install-dialog-modal")
                    .w(px(460.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .p(px(24.0))
                    .shadow_xl()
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
                                    .bg(t.accent_subtle)
                                    .border_1()
                                    .border_color(t.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/grid.svg")
                                            .size(px(20.0))
                                            .text_color(t.accent),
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
                                            .text_color(t.text_primary)
                                            .child(i.install_title()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(t.text_secondary)
                                            .child(i.install_warning()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .p(px(14.0))
                            .bg(t.bg)
                            .border_1()
                            .border_color(t.card_border)
                            .rounded(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(13.0))
                                    .child(div().text_color(t.text_secondary).child("Name"))
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(t.text_secondary).child("ID"))
                                    .child(div().text_color(t.text_muted).child(id_label)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(t.text_secondary).child("Source"))
                                    .child(div().text_color(t.accent).child(source_label)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("btn-cancel-install")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(7.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.border_color(t.card_border_hover))
                                    .cursor_pointer()
                                    .text_size(px(13.0))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_cancel_install)(cx);
                                        }),
                                    )
                                    .child(i.cancel()),
                            )
                            .child(
                                div()
                                    .id("btn-confirm-install")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(7.0))
                                    .bg(t.accent)
                                    .hover(|h| h.bg(t.accent_hover))
                                    .cursor_pointer()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgba_const(0xffffffff))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            (this.on_confirm_install)(cx);
                                        }),
                                    )
                                    .child(i.confirm()),
                            ),
                    ),
            )
    }

    fn delete_dialog_overlay(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let ext_name = self
            .extensions
            .get(index)
            .map(|e| e.name.clone())
            .unwrap_or_default();

        div()
            .id("delete-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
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
                    .w(px(400.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .p(px(22.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.danger)
                            .child(i.delete_title()),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(t.text_secondary)
                            .child(format!("{}【{}】？", i.delete_warning(), ext_name)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.delete_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(i.cancel()),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.danger)
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgba_const(0xffffffff))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.delete_dialog = None;
                                            (this.on_delete_extension)(index, cx);
                                        }),
                                    )
                                    .child(i.delete()),
                            ),
                    ),
            )
    }

    fn description_tooltip_overlay(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;

        let Some(row) = self.extensions.get(index) else {
            return div().into_any_element();
        };

        div()
            .id("description-tooltip-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.showing_description_index = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(400.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(12.0))
                    .p(px(16.0))
                    .shadow_xl()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .child(row.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(t.text_secondary)
                                            .child(row.detail.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .size(px(24.0))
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
                                            cx.stop_propagation();
                                            this.showing_description_index = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("✕"),
                            ),
                    ),
            )
            .into_any_element()
    }

    // ==========================================
    // RUNNING APP PICKER MODAL (MODULAR SUB-COMPONENTS)
    // ==========================================
    fn filtered_running_apps(&self, query: &str) -> Vec<RunningAppInfo> {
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

        // Sort: unexcluded apps first, then alphabetically by process name
        let excluded_set: std::collections::HashSet<String> = self
            .excluded_apps
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();

        filtered.sort_by(|a, b| {
            let a_ex = excluded_set.contains(&a.process_name_lower);
            let b_ex = excluded_set.contains(&b.process_name_lower);
            match (a_ex, b_ex) {
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                _ => a.process_name_lower.cmp(&b.process_name_lower),
            }
        });

        filtered
    }

    fn app_picker_dialog_overlay(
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

    fn app_picker_header(&self, t: &Theme, i: &I18n, cx: &mut Context<Self>) -> impl IntoElement {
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

    fn app_picker_search_bar(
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

    fn app_picker_list_box(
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

    fn app_picker_item(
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

    fn app_picker_footer(&self, t: &Theme, i: &I18n, cx: &mut Context<Self>) -> impl IntoElement {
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

    fn options_dialog_overlay(
        &mut self,
        ext_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let Some(row) = self.extensions.get(ext_index).cloned() else {
            return div().into_any_element();
        };

        div()
            .id("options-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.options_dialog = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("options-dialog-modal")
                    .w(px(500.0))
                    .max_h(px(600.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .child(
                        // Header
                        div()
                            .p(px(20.0))
                            .border_b_1()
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
                                            .bg(t.accent_subtle)
                                            .border_1()
                                            .border_color(t.accent)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(14.0))
                                            .text_color(t.accent)
                                            .child(row.name.chars().next().unwrap_or('⚙').to_string()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(15.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(format!("{} - {}", row.name, i.options())),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(t.text_secondary)
                                                    .child(row.detail.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-close-options")
                                    .size(px(28.0))
                                    .rounded(px(6.0))
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(16.0))
                                    .text_color(t.text_muted)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.options_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("✕"),
                            ),
                    )
                    .child(
                        // Options content
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .p(px(20.0))
                            .max_h(px(400.0))
                            .overflow_hidden()
                            .children({
                                let mut options_list = Vec::new();
                                for field in &row.options {
                                    let field_row = div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(field.label.clone()),
                                        )
                                        .child({
                                            let control: gpui::AnyElement = match &field.kind {
                                                OptionFieldKind::Toggle => {
                                                    let on = field.value == "1";
                                                    let id = field.id.clone();
                                                    div()
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                let new_val = if on { "0" } else { "1" };
                                                                (this.on_set_option)(
                                                                    ext_index,
                                                                    id.clone(),
                                                                    new_val.to_string(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child(self.render_switch(on))
                                                        .into_any_element()
                                                }

                                                OptionFieldKind::Choice { values, labels } => {
                                                    let opt_key = format!("{}:{}", row.id, field.id);
                                                    let is_open = self.open_option_dropdown.as_deref() == Some(&opt_key);

                                                    let selected_index = values.iter().position(|v| v == &field.value);
                                                    let current_label = selected_index
                                                        .and_then(|idx| labels.get(idx).cloned())
                                                        .unwrap_or_else(|| field.value.clone());

                                                    let mut dropdown = div()
                                                        .id(gpui::ElementId::Name(
                                                            format!("opt-dd-cnt-{ext_index}-{}", field.id).into(),
                                                        ))
                                                        .relative()
                                                        .w_full();

                                                    let opt_key_for_toggle = opt_key.clone();
                                                    let trigger = div()
                                                        .id(gpui::ElementId::Name(
                                                            format!("opt-dd-trig-{ext_index}-{}", field.id).into(),
                                                        ))
                                                        .h(px(36.0))
                                                        .px(px(12.0))
                                                        .rounded(px(8.0))
                                                        .bg(t.input_bg)
                                                        .border_1()
                                                        .border_color(if is_open { t.accent } else { t.input_border })
                                                        .hover(|h| h.border_color(t.card_border_hover))
                                                        .cursor_pointer()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(10.0))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                if this.open_option_dropdown.as_deref() == Some(&opt_key_for_toggle)
                                                                {
                                                                    this.open_option_dropdown = None;
                                                                } else {
                                                                    this.open_option_dropdown = Some(opt_key_for_toggle.clone());
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                                .text_color(t.text_primary)
                                                                .truncate()
                                                                .child(current_label),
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
                                                            .id(gpui::ElementId::Name(
                                                                format!("opt-dd-menu-{ext_index}-{}", field.id).into(),
                                                            ))
                                                            .p(px(4.0))
                                                            .rounded(px(8.0))
                                                            .bg(t.card_bg)
                                                            .border_1()
                                                            .border_color(t.card_border)
                                                            .shadow_lg()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0));

                                                        for (value_index, value) in values.iter().enumerate() {
                                                            let is_selected = value == &field.value;
                                                            let label_text = labels
                                                                .get(value_index)
                                                                .cloned()
                                                                .unwrap_or_else(|| value.clone());
                                                            let val = value.clone();
                                                            let f_id = field.id.clone();

                                                            menu = menu.child(
                                                                div()
                                                                    .id(gpui::ElementId::Name(
                                                                        format!("opt-item-{ext_index}-{}-{value_index}", field.id)
                                                                            .into(),
                                                                    ))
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
                                                                            this.open_option_dropdown = None;
                                                                            (this.on_set_option)(
                                                                                ext_index,
                                                                                f_id.clone(),
                                                                                val.clone(),
                                                                                cx,
                                                                            );
                                                                            cx.notify();
                                                                        }),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_size(px(13.0))
                                                                            .font_weight(if is_selected {
                                                                                gpui::FontWeight::BOLD
                                                                            } else {
                                                                                gpui::FontWeight::NORMAL
                                                                            })
                                                                            .text_color(if is_selected {
                                                                                t.accent
                                                                            } else {
                                                                                t.text_primary
                                                                            })
                                                                            .child(label_text),
                                                                    )
                                                                    .children(if is_selected {
                                                                        Some(
                                                                            div()
                                                                                .text_size(px(12.0))
                                                                                .text_color(t.accent)
                                                                                .child("✓"),
                                                                        )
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
                                                                    .left_0()
                                                                    .mt(px(4.0))
                                                                    .w_full()
                                                                    .child(menu),
                                                            )
                                                            .with_priority(1),
                                                        );
                                                    }

                                                    dropdown.into_any_element()
                                                }

                                                OptionFieldKind::Text { .. } | OptionFieldKind::Secret => {
                                                    let is_secret = matches!(field.kind, OptionFieldKind::Secret);
                                                    let opt_key = format!("{}:{}", row.id, field.id);
                                                    let not_set_str = i.hotkey_status_disabled();

                                                    let input_entity = if let Some(existing) = self.option_inputs.get(&opt_key) {
                                                        let current_val = existing.read(cx).text().to_string();
                                                        if existing.read(cx).is_secret != is_secret {
                                                            existing.update(cx, |input, cx| {
                                                                input.set_secret(is_secret, cx);
                                                            });
                                                        }
                                                        if !existing.read(cx).focus_handle.is_focused(window)
                                                            && current_val != field.value
                                                        {
                                                            existing.update(cx, |input, cx| {
                                                                input.set_text_silent(field.value.clone(), cx);
                                                            });
                                                        }
                                                        existing.clone()
                                                    } else {
                                                        let val = field.value.clone();
                                                        let entity = cx.new(|cx| {
                                                            let mut ti = crate::text_input::TextInput::new(not_set_str, cx);
                                                            ti.set_secret(is_secret, cx);
                                                            ti.set_text_silent(val, cx);
                                                            ti
                                                        });
                                                        let ext_idx = ext_index;
                                                        let f_id = field.id.clone();
                                                        cx.subscribe(
                                                            &entity,
                                                            move |this, _, event: &crate::text_input::TextInputEvent, cx| {
                                                                if let crate::text_input::TextInputEvent::Change(text) = event {
                                                                    (this.on_set_option)(ext_idx, f_id.clone(), text.clone(), cx);
                                                                }
                                                            },
                                                        )
                                                        .detach();
                                                        self.option_inputs.insert(opt_key.clone(), entity.clone());
                                                        entity
                                                    };

                                                    let is_focused = input_entity.read(cx).focus_handle.is_focused(window);
                                                    let focus_handle = input_entity.read(cx).focus_handle.clone();
                                                    let input_for_click = input_entity.clone();
                                                    let input_for_key = input_entity.clone();

                                                    div()
                                                        .id(gpui::ElementId::Name(
                                                            format!("opt-input-box-{ext_index}-{}", field.id).into(),
                                                        ))
                                                        .track_focus(&focus_handle)
                                                        .w_full()
                                                        .h(px(36.0))
                                                        .px(px(12.0))
                                                        .bg(t.input_bg)
                                                        .border_1()
                                                        .border_color(if is_focused { t.accent } else { t.input_border })
                                                        .rounded(px(8.0))
                                                        .cursor_text()
                                                        .flex()
                                                        .items_center()
                                                        .text_size(px(13.0))
                                                        .text_color(t.text_primary)
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |_this, event: &gpui::MouseDownEvent, window, cx| {
                                                                input_for_click.update(cx, |inp, cx| {
                                                                    inp.focus_handle.focus(window, cx);
                                                                    inp.start_blink(cx);
                                                                    inp.on_mouse_down(event.position, cx);
                                                                });
                                                            }),
                                                        )
                                                        .on_key_down(cx.listener(
                                                            move |_this, event: &gpui::KeyDownEvent, window, cx| {
                                                                input_for_key.update(cx, |inp, cx| {
                                                                    inp.handle_key_down(event, window, cx);
                                                                });
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .flex()
                                                                .items_center()
                                                                .child(input_entity.clone()),
                                                        )
                                                        .into_any_element()
                                                }
                                            };
                                            control
                                        });

                                    options_list.push(field_row.into_any_element());
                                }
                                options_list
                            }),
                    ),
            )
            .into_any_element()
    }

    fn custom_icon_dialog_overlay(
        &self,
        state: &CustomIconDialogState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;
        let ext_index = state.ext_index;
        let use_icon = state.use_icon;
        let selected_icon_id = state.selected_icon_id.clone();
        let ext_name = state.ext_name.clone();
        let original_title = state.original_title.clone();

        // Live preview button
        let preview_button: gpui::AnyElement = if use_icon {
            let icon = crate::bar_view::named_icon(&selected_icon_id)
                .unwrap_or(crate::bar_view::Icon::Translate);
            let content: gpui::AnyElement = if let Some(path) = icon.path() {
                svg()
                    .path(path)
                    .size(px(17.0))
                    .text_color(crate::bar_view::ICON)
                    .into_any_element()
            } else {
                div()
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(crate::bar_view::ICON)
                    .child(icon.glyph().unwrap_or('?').to_string())
                    .into_any_element()
            };
            div()
                .size(px(crate::bar_view::BUTTON))
                .rounded(px(crate::bar_view::BUTTON_RADIUS))
                .flex()
                .items_center()
                .justify_center()
                .bg(crate::bar_view::PILL_BG)
                .border_1()
                .border_color(crate::bar_view::PILL_BORDER)
                .child(content)
                .into_any_element()
        } else {
            div()
                .h(px(crate::bar_view::BUTTON))
                .px(px(9.0))
                .rounded(px(crate::bar_view::BUTTON_RADIUS))
                .flex()
                .items_center()
                .justify_center()
                .bg(crate::bar_view::PILL_BG)
                .border_1()
                .border_color(crate::bar_view::PILL_BORDER)
                .text_size(px(13.0))
                .text_color(crate::bar_view::TEXT)
                .child(original_title)
                .into_any_element()
        };

        div()
            .id("custom-icon-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x0a0b0dbb))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.custom_icon_dialog = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("custom-icon-dialog-modal")
                    .w(px(520.0))
                    .max_h(px(640.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .rounded(px(14.0))
                    .shadow_xl()
                    .flex()
                    .flex_col()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        // Header
                        div()
                            .p(px(18.0))
                            .border_b_1()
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
                                            .bg(t.accent_subtle)
                                            .border_1()
                                            .border_color(t.accent)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .path("icons/palette.svg")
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
                                                    .text_size(px(15.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(i.dialog_appearance_title()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(t.text_muted)
                                                    .child(ext_name),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(28.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(14.0))
                                    .text_color(t.text_muted)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.custom_icon_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("✕"),
                            ),
                    )
                    .child(
                        // Body
                        div()
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                // Compact Horizontal Live Preview Strip
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div().flex().items_center().gap(px(6.0)).child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.text_secondary)
                                                .child(i.dialog_preview()),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .px(px(crate::bar_view::PADDING))
                                            .h(px(crate::bar_view::BAR_H))
                                            .rounded(px(crate::bar_view::PILL_RADIUS))
                                            .bg(crate::bar_view::PILL_BG)
                                            .border_1()
                                            .border_color(crate::bar_view::PILL_BORDER)
                                            .child(preview_button),
                                    ),
                            )
                            .child(
                                // Mode Selector Cards
                                div()
                                    .flex()
                                    .gap(px(10.0))
                                    .child(
                                        // Text Title Mode
                                        div()
                                            .flex_1()
                                            .p(px(10.0))
                                            .rounded(px(8.0))
                                            .bg(if !use_icon {
                                                t.accent_subtle
                                            } else {
                                                t.card_bg
                                            })
                                            .border_1()
                                            .border_color(if !use_icon {
                                                t.accent
                                            } else {
                                                t.card_border
                                            })
                                            .cursor_pointer()
                                            .hover(|h| h.border_color(t.accent))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(state) =
                                                        &mut this.custom_icon_dialog
                                                    {
                                                        state.use_icon = false;
                                                        cx.notify();
                                                    }
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(if !use_icon {
                                                        t.accent
                                                    } else {
                                                        t.text_primary
                                                    })
                                                    .child(format!("🔤 {}", i.dialog_mode_text())),
                                            )
                                            .child(
                                                div()
                                                    .mt(px(2.0))
                                                    .text_size(px(11.0))
                                                    .text_color(t.text_muted)
                                                    .child(i.dialog_mode_text_desc()),
                                            ),
                                    )
                                    .child(
                                        // Icon Mode
                                        div()
                                            .flex_1()
                                            .p(px(10.0))
                                            .rounded(px(8.0))
                                            .bg(if use_icon { t.accent_subtle } else { t.card_bg })
                                            .border_1()
                                            .border_color(if use_icon {
                                                t.accent
                                            } else {
                                                t.card_border
                                            })
                                            .cursor_pointer()
                                            .hover(|h| h.border_color(t.accent))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(state) =
                                                        &mut this.custom_icon_dialog
                                                    {
                                                        state.use_icon = true;
                                                        cx.notify();
                                                    }
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(if use_icon {
                                                        t.accent
                                                    } else {
                                                        t.text_primary
                                                    })
                                                    .child(format!("🎨 {}", i.dialog_mode_icon())),
                                            )
                                            .child(
                                                div()
                                                    .mt(px(2.0))
                                                    .text_size(px(11.0))
                                                    .text_color(t.text_muted)
                                                    .child(i.dialog_mode_icon_desc()),
                                            ),
                                    ),
                            )
                            .children(if use_icon {
                                Some(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.text_secondary)
                                                .child(i.dialog_icon_library()),
                                        )
                                        .child(
                                            // Icon Grid (scrollable)
                                            div()
                                                .id("custom-icon-library-scroll-grid")
                                                .h(px(195.0))
                                                .overflow_y_scroll()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(8.0))
                                                .p(px(10.0))
                                                .rounded(px(8.0))
                                                .bg(t.bg)
                                                .border_1()
                                                .border_color(t.card_border)
                                                .children(
                                                    crate::bar_view::LIBRARY_ICONS.iter().map(
                                                        |lib_icon| {
                                                            let is_selected =
                                                                selected_icon_id == lib_icon.id;
                                                            let icon_id = lib_icon.id.to_string();
                                                            let icon_name =
                                                                if self.language == Language::Zh {
                                                                    lib_icon.name_zh
                                                                } else {
                                                                    lib_icon.name_en
                                                                };
                                                            let icon_elem: gpui::AnyElement =
                                                                if let Some(path) =
                                                                    lib_icon.icon.path()
                                                                {
                                                                    svg()
                                                                        .path(path)
                                                                        .size(px(18.0))
                                                                        .text_color(
                                                                            if is_selected {
                                                                                t.accent
                                                                            } else {
                                                                                t.text_primary
                                                                            },
                                                                        )
                                                                        .into_any_element()
                                                                } else {
                                                                    div()
                                                                    .text_size(px(15.0))
                                                                    .font_weight(
                                                                        gpui::FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(if is_selected {
                                                                        t.accent
                                                                    } else {
                                                                        t.text_primary
                                                                    })
                                                                    .child(
                                                                        lib_icon
                                                                            .icon
                                                                            .glyph()
                                                                            .unwrap_or('?')
                                                                            .to_string(),
                                                                    )
                                                                    .into_any_element()
                                                                };

                                                            div()
                                                                .id(gpui::SharedString::from(
                                                                    format!(
                                                                        "custom-icon-btn-{icon_id}"
                                                                    ),
                                                                ))
                                                                .size(px(40.0))
                                                                .rounded(px(8.0))
                                                                .bg(if is_selected {
                                                                    t.accent_subtle
                                                                } else {
                                                                    t.card_bg
                                                                })
                                                                .border_1()
                                                                .border_color(if is_selected {
                                                                    t.accent
                                                                } else {
                                                                    t.card_border
                                                                })
                                                                .hover(|h| {
                                                                    h.border_color(t.accent)
                                                                        .bg(t.card_hover)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .tooltip(move |_window, cx| {
                                                                    cx.new(|_| {
                                                                        SettingsTooltip::new(
                                                                            icon_name.to_string(),
                                                                        )
                                                                    })
                                                                    .into()
                                                                })
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            if let Some(state) =
                                                                            &mut this
                                                                                .custom_icon_dialog
                                                                        {
                                                                            state.selected_icon_id =
                                                                                icon_id.clone();
                                                                            cx.notify();
                                                                        }
                                                                        },
                                                                    ),
                                                                )
                                                                .child(icon_elem)
                                                        },
                                                    ),
                                                ),
                                        ),
                                )
                            } else {
                                None
                            }),
                    )
                    .child(
                        // Footer
                        div()
                            .p(px(16.0))
                            .border_t_1()
                            .border_color(t.card_border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                // Reset button
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.custom_icon_dialog = None;
                                            (this.on_set_extension_icon)(ext_index, None, cx);
                                            cx.notify();
                                        }),
                                    )
                                    .child(i.dialog_reset()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        // Cancel button
                                        div()
                                            .px(px(14.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .bg(t.bg)
                                            .border_1()
                                            .border_color(t.card_border)
                                            .hover(|h| h.bg(t.hover_overlay))
                                            .cursor_pointer()
                                            .text_size(px(12.5))
                                            .text_color(t.text_primary)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.custom_icon_dialog = None;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(i.dialog_cancel()),
                                    )
                                    .child(
                                        // Save button
                                        div()
                                            .px(px(16.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .bg(t.accent)
                                            .hover(|h| h.bg(t.accent_hover))
                                            .cursor_pointer()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(gpui::white())
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    let override_val = if use_icon {
                                                        Some(selected_icon_id.clone())
                                                    } else {
                                                        Some(
                                                            crate::bar_view::CUSTOM_ICON_TEXT
                                                                .to_string(),
                                                        )
                                                    };
                                                    this.custom_icon_dialog = None;
                                                    (this.on_set_extension_icon)(
                                                        ext_index,
                                                        override_val,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                }),
                                            )
                                            .child(i.dialog_save()),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_hotkey_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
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

    fn update_dialog_overlay(
        &self,
        state: &UpdateDialogState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let i = &self.i18n;

        let content = match state {
            UpdateDialogState::UpdateAvailable {
                current_version,
                latest_version,
                release_notes,
                html_url,
                installer_url,
                portable_url,
                is_portable,
            } => {
                let html_url_clone = html_url.clone();
                let inst_url_clone = installer_url.clone();
                let port_url_clone = portable_url.clone();
                let latest_ver_clone = latest_version.clone();
                let is_port = *is_portable;

                div()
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
                                    .bg(t.accent_subtle)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/sparkles.svg")
                                            .size(px(22.0))
                                            .text_color(t.accent),
                                    ),
                            )
                            .child(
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
                                                    .text_size(px(16.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(i.update_found_new()),
                                            )
                                            .children(if is_port {
                                                Some(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(4.0))
                                                        .bg(t.accent_subtle)
                                                        .text_size(px(11.0))
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(t.accent)
                                                        .child(i.update_portable_mode_badge()),
                                                )
                                            } else {
                                                None
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(t.text_secondary)
                                            .child(format!(
                                                "v{} → v{}",
                                                current_version, latest_version
                                            )),
                                    ),
                            ),
                    )
                    .children(if is_port {
                        Some(
                            div()
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(t.bg)
                                .border_1()
                                .border_color(t.card_border)
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .child(i.update_portable_mode_desc()),
                        )
                    } else {
                        None
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(i.update_release_notes()),
                            )
                            .child(
                                div()
                                    .id("update-notes-scroll")
                                    .p(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(t.bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .max_h(px(160.0))
                                    .overflow_y_scroll()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(if release_notes.trim().is_empty() {
                                        i.update_no_release_notes()
                                    } else {
                                        release_notes.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .items_center()
                            .gap(px(10.0))
                            .pt(px(6.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.update_dialog = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(i.update_later()),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(t.card_bg)
                                    .border_1()
                                    .border_color(t.card_border)
                                    .hover(|h| h.bg(t.hover_overlay))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .text_color(t.text_primary)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            (this.on_open_release_url)(html_url_clone.clone(), cx);
                                        }),
                                    )
                                    .child(i.update_open_release_page()),
                            )
                            .children(if is_port {
                                let download_target =
                                    port_url_clone.unwrap_or_else(|| html_url.clone());
                                Some(
                                    div()
                                        .px(px(14.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(t.accent)
                                        .hover(|h| h.bg(t.accent_hover))
                                        .cursor_pointer()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgba_const(0xffffffff))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                (this.on_open_release_url)(
                                                    download_target.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(i.update_download_portable_zip()),
                                )
                            } else {
                                inst_url_clone.map(|inst_url| {
                                    div()
                                        .px(px(14.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(t.accent)
                                        .hover(|h| h.bg(t.accent_hover))
                                        .cursor_pointer()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgba_const(0xffffffff))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                (this.on_download_update)(
                                                    inst_url.clone(),
                                                    latest_ver_clone.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(i.update_update_now())
                                })
                            }),
                    )
            }
            UpdateDialogState::Downloading {
                latest_version,
                percent,
                status,
            } => {
                let pct = percent.unwrap_or(0.0).clamp(0.0, 1.0);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child(format!(
                                        "{} (v{})",
                                        i.update_downloading(),
                                        latest_version
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.accent)
                                    .child(format!("{:.0}%", pct * 100.0)),
                            ),
                    )
                    .child(
                        div()
                            .h(px(8.0))
                            .w_full()
                            .rounded(px(4.0))
                            .bg(t.input_border)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(pct))
                                    .rounded(px(4.0))
                                    .bg(t.accent),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_secondary)
                            .child(status.clone()),
                    )
            }
            UpdateDialogState::ReadyToInstall { installer_path } => {
                let path_clone = installer_path.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                svg()
                                    .path("icons/check.svg")
                                    .size(px(24.0))
                                    .text_color(t.success),
                            )
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child(i.update_install_and_restart()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_secondary)
                            .child(i.update_ready_to_install_desc()),
                    )
                    .child(
                        div().flex().justify_end().gap(px(10.0)).child(
                            div()
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(t.success)
                                .cursor_pointer()
                                .text_size(px(12.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgba_const(0xffffffff))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        (this.on_install_update)(path_clone.clone(), cx);
                                    }),
                                )
                                .child(i.update_install_and_restart()),
                        ),
                    )
            }
            UpdateDialogState::UpToDate { version } => div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .items_center()
                .child(
                    div()
                        .size(px(48.0))
                        .rounded(px(24.0))
                        .bg(t.success_subtle)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path("icons/check.svg")
                                .size(px(24.0))
                                .text_color(t.success),
                        ),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(i.update_already_latest()),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(format!("FlyClip v{}", version)),
                )
                .child(
                    div()
                        .px(px(16.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(t.accent)
                        .hover(|h| h.bg(t.accent_hover))
                        .cursor_pointer()
                        .text_size(px(12.5))
                        .text_color(rgba_const(0xffffffff))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.update_dialog = None;
                                cx.notify();
                            }),
                        )
                        .child(i.confirm()),
                ),
            UpdateDialogState::Error(err) => div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            svg()
                                .path("icons/error.svg")
                                .size(px(22.0))
                                .text_color(t.danger),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.danger)
                                .child(i.update_failed()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_secondary)
                        .child(err.clone()),
                )
                .child(
                    div().flex().justify_end().child(
                        div()
                            .px(px(14.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(t.card_border)
                            .hover(|h| h.bg(t.hover_overlay))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .text_color(t.text_secondary)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.update_dialog = None;
                                    cx.notify();
                                }),
                            )
                            .child(i.cancel()),
                    ),
                ),
        };

        div()
            .id("update-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba_const(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(460.0))
                    .p(px(24.0))
                    .rounded(px(12.0))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.card_border)
                    .shadow_lg()
                    .child(content),
            )
    }
}

fn format_hotkey_from_event(event: &gpui::KeyDownEvent) -> Option<String> {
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
