//! flyclip user interface: the action bar and the settings window, on GPUI.
#![allow(clippy::type_complexity, clippy::collapsible_if)]

rust_i18n::i18n!("locales", fallback = "en");

pub mod assets;
pub mod bar;
pub mod bar_view;
pub mod i18n;
pub mod settings_view;
pub mod startup_hud;
pub mod text_input;
pub mod theme;
pub mod tooltip;
pub mod win;

pub use bar::Bar;
pub use bar_view::{BarEntry, BarView, Icon, named_icon};
pub use i18n::{I18n, Language};
pub use settings_view::{
    Banner, ExtensionActionInfo, ExtensionKind, ExtensionRow, InstallDialog, OptionField,
    OptionFieldKind, Page, RunningAppInfo, SettingsCallbacks, SettingsView, UpdateDialogState,
};
pub use startup_hud::StartupHud;
pub use text_input::TextInput;
pub use theme::{Theme, ThemeMode};
pub use tooltip::Tooltip;

/// [`gpui::rgba`], as a `const fn` — GPUI's own is not, and colour tables want
/// to live in constants.
pub(crate) const fn rgba_const(hex: u32) -> gpui::Rgba {
    let [r, g, b, a] = hex.to_be_bytes();
    gpui::Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
}
