//! Theme presets and appearance synchronization matching `src/ui/theme.ts`.

use nsh_base::tokens_of;
use nsh_core::prelude::*;

use crate::i18n::set_language;
use crate::ui::surface::{WindowMaterial, set_material};

pub const BASE_THEME_JSON: &str = include_str!("../../../../theme.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccentPresetId {
    #[default]
    Blue,
    Graphite,
    Purple,
    Orange,
    Green,
}

impl AccentPresetId {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "graphite" => Self::Graphite,
            "purple" => Self::Purple,
            "orange" => Self::Orange,
            "green" => Self::Green,
            _ => Self::Blue,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Graphite => "graphite",
            Self::Purple => "purple",
            Self::Orange => "orange",
            Self::Green => "green",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AccentPreset {
    pub id: AccentPresetId,
    pub label: &'static str,
    pub swatch_light: u32,
    pub swatch_dark: u32,
    pub primary_light: &'static str,
    pub primary_dark: &'static str,
}

pub const ACCENT_PRESETS: &[AccentPreset] = &[
    AccentPreset {
        id: AccentPresetId::Blue,
        label: "蓝色",
        swatch_light: 0x007AFF,
        swatch_dark: 0x0A84FF,
        primary_light: "#007AFF",
        primary_dark: "#0A84FF",
    },
    AccentPreset {
        id: AccentPresetId::Graphite,
        label: "石墨灰",
        swatch_light: 0x6E6E73,
        swatch_dark: 0x8E8E93,
        primary_light: "#636366",
        primary_dark: "#7C7C82",
    },
    AccentPreset {
        id: AccentPresetId::Purple,
        label: "紫色",
        swatch_light: 0x8764B8,
        swatch_dark: 0xA183CB,
        primary_light: "#8764B8",
        primary_dark: "#A183CB",
    },
    AccentPreset {
        id: AccentPresetId::Orange,
        label: "橙色",
        swatch_light: 0xFF9500,
        swatch_dark: 0xFF9F0A,
        primary_light: "#D97706",
        primary_dark: "#FF9F0A",
    },
    AccentPreset {
        id: AccentPresetId::Green,
        label: "绿色",
        swatch_light: 0x28A745,
        swatch_dark: 0x30D158,
        primary_light: "#248A3D",
        primary_dark: "#30D158",
    },
];

pub fn apply_accent_theme(accent_id: AccentPresetId) {
    let preset = ACCENT_PRESETS
        .iter()
        .find(|p| p.id == accent_id)
        .unwrap_or(&ACCENT_PRESETS[0]);

    let json = if preset.id == AccentPresetId::Blue {
        BASE_THEME_JSON.to_owned()
    } else if let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(BASE_THEME_JSON) {
        if let Some(css_vars) = doc.get_mut("cssVars").and_then(|v| v.as_object_mut()) {
            if let Some(light) = css_vars.get_mut("light").and_then(|v| v.as_object_mut()) {
                for key in ["primary", "ring", "sidebar-primary", "sidebar-ring"] {
                    light.insert(key.into(), serde_json::json!(preset.primary_light));
                }
            }
            if let Some(dark) = css_vars.get_mut("dark").and_then(|v| v.as_object_mut()) {
                for key in ["primary", "ring", "sidebar-primary", "sidebar-ring"] {
                    dark.insert(key.into(), serde_json::json!(preset.primary_dark));
                }
            }
        }
        doc.to_string()
    } else {
        BASE_THEME_JSON.to_owned()
    };

    if let Ok(toks) = tokens_of(Some(&json)) {
        set_tokens(toks);
    }
}

pub fn apply_appearance(language: u8, appearance: u8, material_str: &str, accent_str: &str) {
    set_language(language);
    set_material(WindowMaterial::parse(material_str));
    let scheme = match appearance {
        1 => Appearance::Dark,
        2 => Appearance::Light,
        _ => Appearance::System,
    };
    set_color_scheme(scheme);
    apply_accent_theme(AccentPresetId::parse(accent_str));
}
