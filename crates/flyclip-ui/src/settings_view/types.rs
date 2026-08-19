//! Types, enums, and data structs for the Settings View.

use gpui::{App, IntoElement, Render, SharedString, Window, div, prelude::*, px};

use crate::i18n::Language;
use crate::rgba_const;
use crate::theme::ThemeMode;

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

pub type Callback = Box<dyn Fn(&mut App) + 'static>;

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
    pub text: SharedString,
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
    pub set_app_rule_mode: Box<dyn Fn(usize, flyclip_core::AppCaptureMode, &mut App) + 'static>,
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
    pub drop_extension: Box<dyn Fn(Vec<std::path::PathBuf>, &mut App) + 'static>,
}
