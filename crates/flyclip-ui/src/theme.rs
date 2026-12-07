//! Semantic Theme Tokens for FlyClip (Dark & Light & System).

use crate::rgba_const;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeMode {
    pub fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Dark,
            2 => Self::Light,
            _ => Self::System,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::System => 0,
            Self::Dark => 1,
            Self::Light => 2,
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" | "1" => Self::Dark,
            "light" | "2" => Self::Light,
            _ => Self::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub is_dark: bool,
    pub bg: gpui::Rgba,
    pub sidebar_bg: gpui::Rgba,
    pub card_bg: gpui::Rgba,
    pub card_hover: gpui::Rgba,
    pub card_border: gpui::Rgba,
    pub card_border_hover: gpui::Rgba,
    pub text_primary: gpui::Rgba,
    pub text_secondary: gpui::Rgba,
    pub text_muted: gpui::Rgba,
    /// Filled primary actions, paired with white text in both appearances.
    pub primary_action: gpui::Rgba,
    pub primary_action_hover: gpui::Rgba,
    pub accent: gpui::Rgba,
    pub accent_hover: gpui::Rgba,
    pub accent_subtle: gpui::Rgba,
    pub success: gpui::Rgba,
    pub success_subtle: gpui::Rgba,
    pub danger: gpui::Rgba,
    pub danger_subtle: gpui::Rgba,
    pub input_bg: gpui::Rgba,
    pub input_border: gpui::Rgba,
    pub hover_overlay: gpui::Rgba,
    pub active_overlay: gpui::Rgba,
    pub track_on: gpui::Rgba,
    pub track_off: gpui::Rgba,
    pub thumb: gpui::Rgba,
    pub pill_bg: gpui::Rgba,
    pub pill_border: gpui::Rgba,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: rgba_const(0x1c1c1eff),
            sidebar_bg: rgba_const(0x161618ff),
            card_bg: rgba_const(0x242426ff),
            card_hover: rgba_const(0x353537ff),
            card_border: rgba_const(0x414143ff),
            card_border_hover: rgba_const(0x59595cff),
            text_primary: rgba_const(0xf5f5f7ff),
            text_secondary: rgba_const(0xc6c6c8ff),
            text_muted: rgba_const(0xaeaeaaff),
            primary_action: rgba_const(0x1964baff),
            primary_action_hover: rgba_const(0x206fc7ff),
            accent: rgba_const(0x79797fff),
            accent_hover: rgba_const(0x68686eff),
            accent_subtle: rgba_const(0xffffff18),
            success: rgba_const(0x10b981ff),
            success_subtle: rgba_const(0x10b98126),
            danger: rgba_const(0xef4444ff),
            danger_subtle: rgba_const(0xef444426),
            input_bg: rgba_const(0x242426ff),
            input_border: rgba_const(0x555558ff),
            hover_overlay: rgba_const(0xffffff0d),
            active_overlay: rgba_const(0xffffff18),
            track_on: rgba_const(0x30d158ff),
            track_off: rgba_const(0x57575aff),
            thumb: rgba_const(0xffffffff),
            pill_bg: rgba_const(0x1c1e27f2),
            pill_border: rgba_const(0xffffff1f),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: rgba_const(0xf5f5f7ff),
            sidebar_bg: rgba_const(0xededf0ff),
            card_bg: rgba_const(0xffffffff),
            card_hover: rgba_const(0xf4f4f2ff),
            card_border: rgba_const(0xdededdff),
            card_border_hover: rgba_const(0xc5c5c2ff),
            text_primary: rgba_const(0x202022ff),
            text_secondary: rgba_const(0x515154ff),
            text_muted: rgba_const(0x646467ff),
            primary_action: rgba_const(0x0066ccff),
            primary_action_hover: rgba_const(0x005ab5ff),
            accent: rgba_const(0x45454cff),
            accent_hover: rgba_const(0x37373cff),
            accent_subtle: rgba_const(0x0000000c),
            success: rgba_const(0x059669ff),
            success_subtle: rgba_const(0x0596691f),
            danger: rgba_const(0xdc2626ff),
            danger_subtle: rgba_const(0xdc26261f),
            input_bg: rgba_const(0xffffffff),
            input_border: rgba_const(0xbebebcff),
            hover_overlay: rgba_const(0x0000000a),
            active_overlay: rgba_const(0x00000014),
            track_on: rgba_const(0x34c759ff),
            track_off: rgba_const(0xbababbff),
            thumb: rgba_const(0xffffffff),
            pill_bg: rgba_const(0xfffffffa),
            pill_border: rgba_const(0x00000014),
        }
    }

    pub fn for_mode(mode: ThemeMode, system_dark: bool) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
            ThemeMode::System => {
                if system_dark {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
        }
    }
}
