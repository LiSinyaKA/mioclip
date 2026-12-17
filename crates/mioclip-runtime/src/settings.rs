//! Settings, on disk.
//!
//! `%LOCALAPPDATA%\com.unifan.mioclip\settings.json`. Three properties matter more than the
//! schema itself:
//!
//! * **A crash mid-write must not lose the file.** Written to a temporary
//!   sibling and renamed over the original, which is atomic on NTFS.
//! * **An older build must not eat a newer build's settings.** Keys we do not
//!   recognise are kept verbatim and written back untouched, so downgrading and
//!   upgrading again is lossless.
//! * **A corrupt file must not stop the program starting.** It gets moved aside
//!   and defaults take over — with a warning, never silently.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// Bumped when a change needs migrating rather than merely defaulting.
pub const CURRENT_VERSION: u64 = 1;

/// Visual feedback mode shown after clicking an action button on the floating toolbar.
/// Serialized as an integer in `settings.json` for forward extensibility:
/// `0` = Off (close immediately without confirmation feedback),
/// `1` = Confirmation Capsule (default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ClickFeedback {
    Off = 0,
    #[default]
    Capsule = 1,
}

impl ClickFeedback {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Off),
            1 => Some(Self::Capsule),
            _ => None,
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Whether selecting text pops the bar by itself. Off means passive mode:
    /// nothing appears until the hotkey is pressed.
    pub auto_trigger: bool,
    /// The clipboard capture tier. The only one that perturbs global state, so
    /// the user gets to refuse it.
    pub clipboard_fallback: bool,
    /// Whether holding the button still pops a paste-flavoured bar. Like
    /// PopClip's long-press trigger; part of the automatic family, so it also
    /// needs `auto_trigger` on.
    pub hold_trigger: bool,
    /// How long the button must be held still, in milliseconds.
    pub hold_trigger_ms: u32,
    pub start_with_windows: bool,
    /// Passive-mode capture hotkey, in `global-hotkey` syntax.
    pub hotkey: String,
    /// Extra space between the selection and the bar, in physical pixels.
    ///
    /// Added to the built-in gap, and allowed to be negative for anyone who
    /// wants the bar tighter than the default. Bounded so a stray digit in the
    /// file cannot park the bar off the edge of the screen.
    pub bar_offset: i32,
    /// Display-and-composition order of extensions, by identifier. Extensions
    /// missing from the list sort after it, alphabetically; unknown names are
    /// kept so the list survives installs and uninstalls.
    pub extension_order: Vec<String>,
    /// Identifiers the user has turned off. The file on disk stays untouched;
    /// this is the switch, not a deletion.
    pub disabled_extensions: Vec<String>,
    /// Option values the user has set, by extension identifier then option
    /// identifier. Anything absent uses the option's declared default.
    pub extension_options:
        std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    /// Online update source URLs for extensions installed via online packages.
    pub extension_sources: std::collections::HashMap<String, String>,
    /// Custom icon or display overrides for extensions (ext_id -> icon_name or "text").
    pub extension_icons: std::collections::HashMap<String, String>,
    /// List of application capture strategy rules.
    pub app_rules: Vec<mioclip_core::AppRule>,
    /// List of website / domain rules excluded from automatic selection popup.
    pub excluded_urls: Vec<String>,
    /// UI Theme mode: 0 = System, 1 = Dark, 2 = Light.
    pub theme: u8,
    /// UI Language: 0 = System, 1 = Zh, 2 = En.
    pub language: u8,
    /// Toolbar click feedback mode: 0 = Off, 1 = Confirmation Capsule (default).
    pub click_feedback: ClickFeedback,
    /// Every key we did not recognise, preserved as-is.
    pub extra: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_trigger: true,
            clipboard_fallback: true,
            hold_trigger: true,
            // PopClip's default; documented in their guide as the threshold
            // after which a still hold pops the bar.
            hold_trigger_ms: 500,
            start_with_windows: false,
            // Ctrl+Alt+C, the obvious choice, is already taken by several
            // common screenshot and dictionary tools on a Chinese Windows
            // install. Any default can collide, so the UI reports it when this
            // one does rather than failing quietly.
            hotkey: "Ctrl+Alt+Q".into(),
            bar_offset: 0,
            extension_order: vec![
                "mioclip.open-link".into(),
                "mioclip.search".into(),
                "mioclip.copy".into(),
                "mioclip.paste".into(),
                "mioclip.upper".into(),
                "mioclip.lower".into(),
            ],
            disabled_extensions: vec!["mioclip.upper".into(), "mioclip.lower".into()],
            extension_options: std::collections::HashMap::new(),
            extension_sources: std::collections::HashMap::new(),
            extension_icons: std::collections::HashMap::new(),
            app_rules: Vec::new(),
            excluded_urls: Vec::new(),
            theme: 0,
            language: 0,
            click_feedback: ClickFeedback::default(),
            extra: Map::new(),
        }
    }
}

/// Keys this build owns. Anything else in the file belongs to `extra`.
const KNOWN: &[&str] = &[
    "version",
    "auto trigger",
    "clipboard fallback",
    "start with windows",
    "hotkey",
    "bar offset",
    "hold trigger",
    "hold trigger ms",
    "extension order",
    "disabled extensions",
    "extension options",
    "extension sources",
    "extension icons",
    "app rules",
    "excluded urls",
    "theme",
    "language",
    "click feedback",
];

/// How far the bar may be pushed from the selection, either way.
const MAX_BAR_OFFSET: i64 = 200;
/// Bounds for the long-press threshold: below 150 ms the bar would fire on
/// ordinary pauses, above 2 s nobody would wait for it.
const MIN_HOLD_MS: u32 = 150;
const MAX_HOLD_MS: u32 = 2_000;

/// Special value indicating an extension should force-display its text title.
pub const CUSTOM_ICON_TEXT: &str = "text";
/// Alias for force-displaying text title (no icon).
pub const CUSTOM_ICON_NONE: &str = "none";

impl Settings {
    /// Cleanly remove all persisted configurations associated with an extension ID.
    pub fn remove_extension(&mut self, id: &str) {
        self.extension_order.retain(|x| x != id);
        self.disabled_extensions.retain(|x| x != id);
        self.extension_options.remove(id);
        self.extension_sources.remove(id);
        self.extension_icons.remove(id);
    }
}

impl Settings {
    /// Read settings out of a parsed JSON object.
    ///
    /// A key of the wrong type falls back to the default and says so. Refusing
    /// to start over one bad value would be the wrong trade for a tray app the
    /// user expects to be running already.
    pub fn from_value(value: &Value) -> (Self, Vec<String>) {
        let mut settings = Self::default();
        let mut warnings = Vec::new();

        let Some(map) = value.as_object() else {
            warnings.push("settings file is not a JSON object; using defaults".into());
            return (settings, warnings);
        };

        if let Some(version) = map.get("version").and_then(Value::as_u64)
            && version > CURRENT_VERSION
        {
            warnings.push(format!(
                "settings were written by a newer version ({version} > {CURRENT_VERSION}); \
                 unknown keys will be preserved but not honoured"
            ));
        }

        let mut boolean = |key: &str, target: &mut bool| match map.get(key) {
            None => {}
            Some(Value::Bool(b)) => *target = *b,
            Some(other) => warnings.push(format!(
                "{key:?} should be true or false, found {other}; using {target}"
            )),
        };
        boolean("auto trigger", &mut settings.auto_trigger);
        boolean("clipboard fallback", &mut settings.clipboard_fallback);
        boolean("start with windows", &mut settings.start_with_windows);
        boolean("hold trigger", &mut settings.hold_trigger);

        let mut string_list = |key: &str, target: &mut Vec<String>| match map.get(key) {
            None => {}
            Some(Value::Array(items)) => {
                let mut names = Vec::new();
                for item in items {
                    match item.as_str() {
                        Some(name) => names.push(name.to_string()),
                        None => {
                            warnings.push(format!(
                                "{key:?} should hold strings, found {item}; skipping that entry"
                            ));
                        }
                    }
                }
                target.clone_from(&names);
            }
            Some(other) => warnings.push(format!(
                "{key:?} should be a list of strings, found {other}; using the previous value"
            )),
        };
        string_list("extension order", &mut settings.extension_order);
        string_list("disabled extensions", &mut settings.disabled_extensions);

        if let Some(rules_val) = map.get("app rules")
            && let Ok(rules) =
                serde_json::from_value::<Vec<mioclip_core::AppRule>>(rules_val.clone())
        {
            settings.app_rules = rules;
        }
        string_list("excluded urls", &mut settings.excluded_urls);

        match map.get("extension options") {
            None => {}
            Some(Value::Object(per_extension)) => {
                for (extension, value) in per_extension {
                    let Value::Object(fields) = value else {
                        warnings.push(format!(
                            "\"extension options\".{extension:?} should hold string values; skipping it"
                        ));
                        continue;
                    };
                    let entry = settings
                        .extension_options
                        .entry(extension.clone())
                        .or_default();
                    for (key, value) in fields {
                        match value.as_str() {
                            Some(text) => {
                                entry.insert(key.clone(), text.to_string());
                            }
                            None => warnings.push(format!(
                                "\"extension options\".{extension:?}.{key:?} should be a string; skipping it"
                            )),
                        }
                    }
                }
            }
            Some(other) => warnings.push(format!(
                "\"extension options\" should be an object of objects, found {other}"
            )),
        }

        match map.get("extension sources") {
            None => {}
            Some(Value::Object(sources)) => {
                for (id, url_val) in sources {
                    if let Some(url_str) = url_val.as_str() {
                        settings
                            .extension_sources
                            .insert(id.clone(), url_str.to_string());
                    }
                }
            }
            Some(other) => warnings.push(format!(
                "\"extension sources\" should be an object of strings, found {other}"
            )),
        }

        match map.get("extension icons") {
            None => {}
            Some(Value::Object(icons)) => {
                for (id, icon_val) in icons {
                    if let Some(icon_str) = icon_val.as_str() {
                        settings
                            .extension_icons
                            .insert(id.clone(), icon_str.to_string());
                    }
                }
            }
            Some(other) => warnings.push(format!(
                "\"extension icons\" should be an object of strings, found {other}"
            )),
        }

        match map.get("hotkey") {
            None => {}
            Some(Value::String(s)) => settings.hotkey = s.trim().to_string(),
            Some(other) => warnings.push(format!(
                "\"hotkey\" should be a string, found {other}; using {:?}",
                settings.hotkey
            )),
        }

        match map.get("hold trigger ms") {
            None => {}
            Some(Value::Number(n)) => match n.as_u64() {
                Some(v) if (MIN_HOLD_MS as u64..=MAX_HOLD_MS as u64).contains(&v) => {
                    settings.hold_trigger_ms = v as u32
                }
                Some(v) => warnings.push(format!(
                    "\"hold trigger ms\" of {v} is outside {MIN_HOLD_MS}..={MAX_HOLD_MS}; using {}",
                    settings.hold_trigger_ms
                )),
                None => warnings.push(format!(
                    "\"hold trigger ms\" should be a whole number, found {n}; using {}",
                    settings.hold_trigger_ms
                )),
            },
            Some(other) => warnings.push(format!(
                "\"hold trigger ms\" should be a number, found {other}; using {}",
                settings.hold_trigger_ms
            )),
        }

        match map.get("bar offset") {
            None => {}
            Some(Value::Number(n)) => match n.as_i64() {
                Some(v) if v.abs() <= MAX_BAR_OFFSET => settings.bar_offset = v as i32,
                Some(v) => warnings.push(format!(
                    "\"bar offset\" of {v} is beyond ±{MAX_BAR_OFFSET}; using {}",
                    settings.bar_offset
                )),
                None => warnings.push(format!(
                    "\"bar offset\" should be a whole number, found {n}; using {}",
                    settings.bar_offset
                )),
            },
            Some(other) => warnings.push(format!(
                "\"bar offset\" should be a number, found {other}; using {}",
                settings.bar_offset
            )),
        }

        match map.get("theme") {
            None => {}
            Some(Value::Number(n)) => match n.as_u64() {
                Some(v @ 0..=2) => settings.theme = v as u8,
                _ => warnings.push(format!(
                    "\"theme\" should be 0 (System), 1 (Dark), or 2 (Light), found {n}; using {}",
                    settings.theme
                )),
            },
            Some(other) => warnings.push(format!(
                "\"theme\" should be an integer, found {other}; using {}",
                settings.theme
            )),
        }

        match map.get("language") {
            None => {}
            Some(Value::Number(n)) => match n.as_u64() {
                Some(v @ 0..=2) => settings.language = v as u8,
                _ => warnings.push(format!(
                    "\"language\" should be 0 (System), 1 (Chinese), or 2 (English), found {n}; using {}",
                    settings.language
                )),
            },
            Some(other) => warnings.push(format!(
                "\"language\" should be an integer, found {other}; using {}",
                settings.language
            )),
        }

        match map.get("click feedback") {
            None => {}
            Some(Value::Number(n)) => match n
                .as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .and_then(ClickFeedback::from_u8)
            {
                Some(mode) => settings.click_feedback = mode,
                None => warnings.push(format!(
                    "\"click feedback\" should be 0 (Off) or 1 (Capsule), found {n}; using {}",
                    settings.click_feedback.as_u8()
                )),
            },
            Some(other) => warnings.push(format!(
                "\"click feedback\" should be an integer, found {other}; using {}",
                settings.click_feedback.as_u8()
            )),
        }

        settings.extra = map
            .iter()
            .filter(|(k, _)| !KNOWN.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        (settings, warnings)
    }

    pub fn to_value(&self) -> Value {
        let mut map = match json!({
            "version": CURRENT_VERSION,
            "auto trigger": self.auto_trigger,
            "clipboard fallback": self.clipboard_fallback,
            "start with windows": self.start_with_windows,
            "hotkey": self.hotkey,
            "bar offset": self.bar_offset,
            "hold trigger": self.hold_trigger,
            "hold trigger ms": self.hold_trigger_ms,
            "extension order": self.extension_order,
            "disabled extensions": self.disabled_extensions,
            "extension options": self.extension_options,
            "extension sources": self.extension_sources,
            "extension icons": self.extension_icons,
            "app rules": self.app_rules,
            "excluded urls": self.excluded_urls,
            "theme": self.theme,
            "language": self.language,
            "click feedback": self.click_feedback.as_u8(),
        }) {
            Value::Object(map) => map,
            _ => unreachable!("json! of an object literal"),
        };
        // Appended last, and never allowed to shadow a key we own: a stale
        // value from a future version must not override this build's answer.
        for (key, value) in &self.extra {
            map.entry(key.clone()).or_insert_with(|| value.clone());
        }
        Value::Object(map)
    }

    /// Only these keys may cross devices. Unclassified fields stay local.
    fn shared(key: &str) -> bool {
        matches!(
            key,
            "version"
                | "auto trigger"
                | "hold trigger"
                | "hold trigger ms"
                | "bar offset"
                | "extension order"
                | "disabled extensions"
                | "extension icons"
                | "theme"
                | "language"
                | "click feedback"
                | "accent"
                | "window material"
        )
    }

    /// The only export intended for synchronization.
    pub fn sync_value(&self) -> Value {
        let mut value = self.to_value();
        value
            .as_object_mut()
            .unwrap()
            .retain(|key, _| Self::shared(key));
        value
    }

    fn local_value(&self) -> Value {
        let mut value = self.to_value();
        value
            .as_object_mut()
            .unwrap()
            .retain(|key, _| !Self::shared(key));
        value
    }

    fn combine(mut shared: Value, local: Value) -> Value {
        let map = shared.as_object_mut().unwrap();
        map.retain(|key, _| Self::shared(key));
        if let Value::Object(local) = local {
            map.extend(local.into_iter().filter(|(key, _)| !Self::shared(key)));
        }
        shared
    }

    pub fn load(path: &Path) -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let shared = Self::read_file(path, &mut warnings);
        let local = Self::read_file(&path.with_file_name("locals.json"), &mut warnings);
        let (settings, validation) = Self::from_value(&Self::combine(shared, local));
        warnings.extend(validation);
        (settings, warnings)
    }

    fn read_file(path: &Path, warnings: &mut Vec<String>) -> Value {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return json!({}),
            Err(e) => {
                warnings.push(format!("could not read {}: {e}", path.display()));
                return json!({});
            }
        };

        match serde_json::from_str::<Value>(&text) {
            Ok(value @ Value::Object(_)) => value,
            Ok(_) => {
                warnings.push(format!("{} must contain a JSON object", path.display()));
                json!({})
            }
            Err(e) => {
                // Keep the bad file. It is the user's configuration, and the
                // only copy of whatever they typed that we failed to parse.
                let backup = path.with_extension("json.bad");
                let moved = std::fs::rename(path, &backup).is_ok();
                let mut warning = format!("{} is not valid JSON: {e}", path.display());
                if moved {
                    warning.push_str(&format!("; moved to {}", backup.display()));
                }
                warnings.push(warning);
                json!({})
            }
        }
    }

    /// Each file is replaced atomically. Device-only changes leave the sync file untouched.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::write_file(&path.with_file_name("locals.json"), &self.local_value())?;
        Self::write_file(path, &self.sync_value())
    }

    fn write_file(path: &Path, value: &Value) -> std::io::Result<()> {
        match std::fs::read(path) {
            Ok(old) if serde_json::from_slice::<Value>(&old).as_ref().ok() == Some(value) => {
                return Ok(());
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let text = serde_json::to_string_pretty(value)?;

        // Same directory as the target, so the rename stays within one volume
        // and therefore stays atomic.
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, text)?;
        std::fs::rename(&temp, path)
    }
}

pub const PORTABLE_MARKER_FILE: &str = "mioclip.portable";

/// Returns true if MioClip is running in portable mode.
///
/// Portable mode is activated by any of:
/// 1. Command-line flag `--portable`
/// 2. Environment variable `MIOCLIP_PORTABLE=1`
/// 3. `mioclip.portable` marker file next to executable
/// 4. An existing `data/` folder next to executable
pub fn is_portable() -> bool {
    if std::env::args().any(|arg| arg == "--portable") {
        return true;
    }
    if let Ok(val) = std::env::var("MIOCLIP_PORTABLE")
        && (matches!(val.as_str(), "1" | "true" | "TRUE" | "True")
            || val.eq_ignore_ascii_case("true"))
    {
        return true;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        return exe_dir.join(PORTABLE_MARKER_FILE).is_file() || exe_dir.join("data").is_dir();
    }
    false
}

pub const APP_ID: &str = "com.unifan.mioclip";

/// Keep user data outside the application directory replaced by NSH updates.
pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|local| PathBuf::from(local).join(APP_ID))
}

pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("settings.json"))
}

/// Where extensions are looked for.
pub fn extensions_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("extensions"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_a_first_run_not_an_error() {
        let (settings, warnings) = Settings::load(Path::new("does/not/exist.json"));
        assert_eq!(settings, Settings::default());
        assert!(warnings.is_empty());
    }

    #[test]
    fn known_keys_are_read() {
        let (settings, warnings) = Settings::from_value(&json!({
            "version": 1,
            "auto trigger": false,
            "clipboard fallback": false,
            "start with windows": true,
            "hotkey": "Ctrl+Shift+Space",
        }));
        assert!(!settings.auto_trigger);
        assert!(!settings.clipboard_fallback);
        assert!(settings.start_with_windows);
        assert_eq!(settings.hotkey, "Ctrl+Shift+Space");
        assert!(warnings.is_empty());
    }

    #[test]
    fn absent_keys_keep_their_defaults() {
        let (settings, warnings) = Settings::from_value(&json!({ "version": 1 }));
        assert_eq!(settings, Settings::default());
        assert!(settings.app_rules.is_empty());
        assert!(warnings.is_empty());
    }

    /// The point of `extra`: a downgrade followed by an upgrade must not lose
    /// whatever the newer build was storing.
    #[test]
    fn unknown_keys_survive_a_round_trip() {
        let original = json!({
            "version": 1,
            "auto trigger": false,
            "future feature": { "nested": [1, 2] },
        });
        let (settings, _) = Settings::from_value(&original);
        let written = settings.to_value();
        assert_eq!(written["future feature"], original["future feature"]);
        assert_eq!(written["auto trigger"], json!(false));
    }

    /// A stale value from a future version must not win over this build's.
    #[test]
    fn extra_cannot_shadow_a_key_we_own() {
        let mut settings = Settings {
            auto_trigger: true,
            ..Settings::default()
        };
        settings
            .extra
            .insert("auto trigger".into(), json!("nonsense"));
        assert_eq!(settings.to_value()["auto trigger"], json!(true));
    }

    #[test]
    fn a_wrong_type_warns_and_falls_back() {
        let (settings, warnings) = Settings::from_value(&json!({ "auto trigger": "yes" }));
        assert!(settings.auto_trigger, "kept the default");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("auto trigger"));
    }

    #[test]
    fn the_bar_offset_is_read_and_may_be_negative() {
        let (settings, warnings) = Settings::from_value(&json!({ "bar offset": -6 }));
        assert_eq!(settings.bar_offset, -6);
        assert!(warnings.is_empty());
    }

    /// A stray digit should not park the bar off the edge of the screen.
    #[test]
    fn an_absurd_bar_offset_is_refused() {
        let (settings, warnings) = Settings::from_value(&json!({ "bar offset": 99999 }));
        assert_eq!(settings.bar_offset, 0);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn a_fractional_bar_offset_is_refused() {
        let (settings, warnings) = Settings::from_value(&json!({ "bar offset": 4.5 }));
        assert_eq!(settings.bar_offset, 0);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn an_empty_hotkey_is_accepted_for_disabling_the_hotkey() {
        let (settings, warnings) = Settings::from_value(&json!({ "hotkey": "  " }));
        assert_eq!(settings.hotkey, "");
        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn invalid_theme_and_language_are_refused_with_warnings() {
        let (settings, warnings) = Settings::from_value(&json!({
            "theme": 257,
            "language": -5
        }));
        assert_eq!(settings.theme, 0);
        assert_eq!(settings.language, 0);
        assert_eq!(warnings.len(), 2);

        let (settings_str, warnings_str) = Settings::from_value(&json!({
            "theme": "rainbow",
            "language": "klingon"
        }));
        assert_eq!(settings_str.theme, 0);
        assert_eq!(settings_str.language, 0);
        assert_eq!(warnings_str.len(), 2);

        let (settings_valid, warnings_valid) = Settings::from_value(&json!({
            "theme": 1,
            "language": 1
        }));
        assert_eq!(settings_valid.theme, 1);
        assert_eq!(settings_valid.language, 1);
        assert!(warnings_valid.is_empty());
    }

    #[test]
    fn a_newer_version_warns_but_still_loads() {
        let (settings, warnings) = Settings::from_value(&json!({
            "version": CURRENT_VERSION + 1,
            "auto trigger": false,
        }));
        assert!(!settings.auto_trigger);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn a_non_object_file_falls_back_to_defaults() {
        let (settings, warnings) = Settings::from_value(&json!([1, 2, 3]));
        assert_eq!(settings, Settings::default());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn sync_cannot_read_or_override_local_fields() {
        let (settings, _) = Settings::from_value(&json!({
            "hotkey":"Ctrl+Alt+T", "update priority":"official", "future field":true,
            "extension options":{"demo":{"token":"private"}}, "theme":1, "accent":"purple"
        }));
        let shared = settings.sync_value();
        for key in [
            "extension options",
            "extension sources",
            "hotkey",
            "update priority",
            "app rules",
            "excluded urls",
            "future field",
        ] {
            assert!(shared.get(key).is_none());
        }
        assert_eq!(shared["accent"], "purple");
        let mut local = settings.local_value();
        assert!(local.get("theme").is_none());
        assert_eq!(local["future field"], true);
        local["theme"] = json!(1);
        let merged = Settings::combine(
            json!({"theme":2,"hotkey":"bad","extension options":{},"injected":1}),
            local,
        );
        assert_eq!(merged["theme"], 2);
        assert_eq!(merged["hotkey"], "Ctrl+Alt+T");
        assert_eq!(merged["extension options"]["demo"]["token"], "private");
        assert!(merged.get("injected").is_none());
    }

    #[test]
    fn save_then_load_is_the_identity() {
        let dir = std::env::temp_dir().join("mioclip-settings-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        let mut original = Settings {
            auto_trigger: false,
            clipboard_fallback: false,
            hold_trigger: false,
            hold_trigger_ms: 750,
            start_with_windows: true,
            hotkey: "Ctrl+Alt+X".into(),
            bar_offset: -4,
            extension_order: vec!["mioclip.paste".into(), "a.popclipext".into()],
            disabled_extensions: vec!["b.popclipext".into()],
            extension_options: [(
                "com.mioclip.search".into(),
                [("engine".into(), "google".into())].into(),
            )]
            .into(),
            extension_sources: std::collections::HashMap::new(),
            extension_icons: [("com.example.translate".into(), "translate".into())].into(),
            app_rules: vec![
                mioclip_core::AppRule::disabled("photoshop.exe"),
                mioclip_core::AppRule::pure_uia("excel.exe"),
            ],
            excluded_urls: vec!["figma.com".into(), "*.notion.site".into()],
            theme: 1,
            language: 1,
            click_feedback: ClickFeedback::Off,
            extra: Map::new(),
        };
        original.extra.insert("scratch".into(), json!(7));

        original.save(&path).expect("save");
        let (loaded, warnings) = Settings::load(&path);
        assert_eq!(loaded, original);
        assert!(warnings.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_file_is_moved_aside_rather_than_deleted() {
        let dir = std::env::temp_dir().join("mioclip-settings-corrupt");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{ not json").expect("write");

        let (settings, warnings) = Settings::load(&path);
        assert_eq!(settings, Settings::default());
        assert_eq!(warnings.len(), 1);
        assert!(dir.join("settings.json.bad").is_file());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_remove_extension() {
        let mut settings = Settings::default();
        let id = "com.test.ext";
        settings.extension_order.push(id.into());
        settings.disabled_extensions.push(id.into());
        settings
            .extension_options
            .insert(id.into(), [("key".into(), "val".into())].into());
        settings
            .extension_sources
            .insert(id.into(), "https://example.com".into());
        settings
            .extension_icons
            .insert(id.into(), "translate".into());

        settings.remove_extension(id);

        assert!(!settings.extension_order.contains(&id.to_string()));
        assert!(!settings.disabled_extensions.contains(&id.to_string()));
        assert!(!settings.extension_options.contains_key(id));
        assert!(!settings.extension_sources.contains_key(id));
        assert!(!settings.extension_icons.contains_key(id));
    }

    #[test]
    fn click_feedback_serializes_as_integer_enum_and_validates() {
        let def = Settings::default();
        assert_eq!(def.click_feedback, ClickFeedback::Capsule);
        assert_eq!(def.click_feedback.as_u8(), 1);
        assert_eq!(def.to_value()["click feedback"], json!(1));
        assert_eq!(def.sync_value()["click feedback"], json!(1));

        let (off, off_warnings) = Settings::from_value(&json!({ "click feedback": 0 }));
        assert_eq!(off.click_feedback, ClickFeedback::Off);
        assert!(off_warnings.is_empty());
        assert_eq!(off.to_value()["click feedback"], json!(0));

        let (capsule, cap_warnings) = Settings::from_value(&json!({ "click feedback": 1 }));
        assert_eq!(capsule.click_feedback, ClickFeedback::Capsule);
        assert!(cap_warnings.is_empty());

        let (bad_num, bad_num_warnings) = Settings::from_value(&json!({ "click feedback": 99 }));
        assert_eq!(bad_num.click_feedback, ClickFeedback::Capsule);
        assert_eq!(bad_num_warnings.len(), 1);

        let (bad_type, bad_type_warnings) =
            Settings::from_value(&json!({ "click feedback": "capsule" }));
        assert_eq!(bad_type.click_feedback, ClickFeedback::Capsule);
        assert_eq!(bad_type_warnings.len(), 1);
    }
}
