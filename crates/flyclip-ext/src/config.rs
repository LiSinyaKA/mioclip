//! Loading extension config files.
//!
//! Every supported format is parsed into a `serde_json::Value`, then has its
//! keys normalised in one pass, and only then is deserialised into typed
//! structs. Normalising on the untyped tree is what lets a single set of
//! structs accept `RequiredApps`, `requiredApps` and `required apps` without
//! any per-field annotation.

use std::path::Path;

use serde_json::{Map, Value};

use crate::key;

/// Config file formats, in the resolution order flyclip uses.
///
/// PopClip documents the set but not what happens when a package contains more
/// than one, and none of its 217 official extensions does. flyclip fixes the
/// order here and warns when it has to choose.
const CANDIDATES: &[(&str, Format)] = &[
    ("Config.json", Format::Json),
    ("Config.yaml", Format::Yaml),
    ("Config.yml", Format::Yaml),
    ("Config.plist", Format::Plist),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Yaml,
    /// Apple XML property list. Supported for importing PopClip extensions,
    /// where it is the most common format by some margin.
    Plist,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("no Config file found in {0}")]
    NotFound(String),
    #[error("reading {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("parsing {path} as {format:?}: {message}")]
    Parse {
        path: String,
        format: Format,
        message: String,
    },
    #[error("{path}: top level must be a mapping, found {found}")]
    NotAMapping { path: String, found: &'static str },
}

/// A config file located and parsed, with its keys normalised.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub value: Value,
    pub format: Format,
    pub path: String,
    /// Non-fatal problems worth showing the user.
    pub warnings: Vec<String>,
}

/// Find and load the config file inside an extension package directory.
pub fn load_package(dir: &Path) -> Result<LoadedConfig, ConfigError> {
    let present: Vec<_> = CANDIDATES
        .iter()
        .filter(|(name, _)| dir.join(name).is_file())
        .collect();

    let Some((name, format)) = present.first().copied() else {
        return Err(ConfigError::NotFound(dir.display().to_string()));
    };

    let mut warnings = Vec::new();
    if present.len() > 1 {
        let others: Vec<_> = present[1..].iter().map(|(n, _)| *n).collect();
        warnings.push(format!(
            "package has several config files; using {name} and ignoring {}",
            others.join(", ")
        ));
    }

    let mut loaded = load_file(&dir.join(name), *format)?;
    loaded.warnings.splice(0..0, warnings);
    Ok(loaded)
}

/// Load one config file of a known format.
pub fn load_file(path: &Path, format: Format) -> Result<LoadedConfig, ConfigError> {
    let display = path.display().to_string();
    let text_or_bytes = std::fs::read(path).map_err(|source| ConfigError::Io {
        path: display.clone(),
        source,
    })?;

    let raw = match format {
        Format::Json => serde_json::from_slice::<Value>(&text_or_bytes).map_err(|e| {
            ConfigError::Parse {
                path: display.clone(),
                format,
                message: e.to_string(),
            }
        })?,
        Format::Yaml => {
            let text = String::from_utf8_lossy(&text_or_bytes);
            yaml_serde::from_str::<Value>(&text).map_err(|e| ConfigError::Parse {
                path: display.clone(),
                format,
                message: e.to_string(),
            })?
        }
        Format::Plist => {
            let value =
                plist::Value::from_reader_xml(std::io::Cursor::new(&text_or_bytes)).map_err(
                    |e| ConfigError::Parse {
                        path: display.clone(),
                        format,
                        message: e.to_string(),
                    },
                )?;
            plist_to_json(value)
        }
    };

    if !raw.is_object() {
        return Err(ConfigError::NotAMapping {
            path: display,
            found: type_name(&raw),
        });
    }

    Ok(LoadedConfig {
        value: normalize_keys(raw),
        format,
        path: display,
        warnings: Vec::new(),
    })
}

/// Rewrite every mapping key in the tree through [`key::normalize`].
///
/// Applied everywhere rather than only at the top level, because actions and
/// options are nested and use the same flexible spellings.
pub fn normalize_keys(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                // An empty normalisation means the key was punctuation only;
                // keeping the original avoids collapsing several such keys onto
                // each other.
                let normalized = match key::normalize(&k) {
                    n if n.is_empty() => k,
                    n => n,
                };
                out.insert(normalized, normalize_keys(v));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(normalize_keys).collect()),
        other => other,
    }
}

/// Convert a property list into the common JSON value tree.
///
/// `Data`, `Date` and `Uid` have no JSON counterpart. None of them can appear
/// in a meaningful config field, so they degrade to strings rather than
/// failing the whole file — `_Signature.plist` aside, they show up only in
/// stray metadata.
fn plist_to_json(value: plist::Value) -> Value {
    match value {
        plist::Value::String(s) => Value::String(s),
        plist::Value::Boolean(b) => Value::Bool(b),
        plist::Value::Integer(i) => i
            .as_signed()
            .map(Value::from)
            .or_else(|| i.as_unsigned().map(Value::from))
            .unwrap_or(Value::Null),
        plist::Value::Real(f) => serde_json::Number::from_f64(f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        plist::Value::Array(items) => Value::Array(items.into_iter().map(plist_to_json).collect()),
        plist::Value::Dictionary(dict) => Value::Object(
            dict.into_iter()
                .map(|(k, v)| (k, plist_to_json(v)))
                .collect(),
        ),
        plist::Value::Data(bytes) => Value::String(format!("<{} bytes>", bytes.len())),
        plist::Value::Date(d) => Value::String(format!("{d:?}")),
        plist::Value::Uid(u) => Value::String(u.get().to_string()),
        _ => Value::Null,
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "a mapping",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalises_nested_keys() {
        let input = json!({
            "Extension Name": "Say",
            "Actions": [
                { "Regular Expression": "^x$", "Image File": "a.png" }
            ],
            "Options": [
                { "Option Identifier": "voice", "Option Type": "string" }
            ]
        });

        assert_eq!(
            normalize_keys(input),
            json!({
                "name": "Say",
                "actions": [{ "regex": "^x$", "icon": "a.png" }],
                "options": [{ "identifier": "voice", "type": "string" }]
            })
        );
    }

    #[test]
    fn leaves_values_untouched() {
        let input = json!({ "Title": "Keep This Casing", "count": 3, "flag": true });
        assert_eq!(
            normalize_keys(input),
            json!({ "title": "Keep This Casing", "count": 3, "flag": true })
        );
    }

    /// A key that normalises to nothing would collide with every other such
    /// key, so it is left as it was.
    #[test]
    fn punctuation_only_keys_are_preserved() {
        let input = json!({ "___": 1 });
        assert_eq!(normalize_keys(input), json!({ "___": 1 }));
    }

    #[test]
    fn parses_json_and_normalises() {
        let dir = tempdir();
        std::fs::write(
            dir.join("Config.json"),
            r#"{ "Extension Name": "Test", "popclipVersion": 4151 }"#,
        )
        .unwrap();

        let loaded = load_package(&dir).unwrap();
        assert_eq!(loaded.format, Format::Json);
        assert_eq!(loaded.value["name"], "Test");
        assert_eq!(loaded.value["popclip version"], 4151);
    }

    #[test]
    fn parses_yaml_and_normalises() {
        let dir = tempdir();
        std::fs::write(
            dir.join("Config.yaml"),
            "name: Say\nshell script: echo hi\nrequirements: [text]\n",
        )
        .unwrap();

        let loaded = load_package(&dir).unwrap();
        assert_eq!(loaded.format, Format::Yaml);
        assert_eq!(loaded.value["name"], "Say");
        assert_eq!(loaded.value["shell script"], "echo hi");
    }

    #[test]
    fn parses_plist_and_normalises() {
        let dir = tempdir();
        std::fs::write(
            dir.join("Config.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Extension Name</key><string>Wikipedia</string>
  <key>Required Software Version</key><integer>693</integer>
  <key>Preserve Aspect</key><true/>
</dict></plist>"#,
        )
        .unwrap();

        let loaded = load_package(&dir).unwrap();
        assert_eq!(loaded.format, Format::Plist);
        assert_eq!(loaded.value["name"], "Wikipedia");
        assert_eq!(loaded.value["popclip version"], 693);
        assert_eq!(loaded.value["preserve aspect"], true);
    }

    #[test]
    fn warns_when_several_config_files_are_present() {
        let dir = tempdir();
        std::fs::write(dir.join("Config.json"), r#"{"name":"a"}"#).unwrap();
        std::fs::write(dir.join("Config.yaml"), "name: b\n").unwrap();

        let loaded = load_package(&dir).unwrap();
        assert_eq!(loaded.format, Format::Json);
        assert_eq!(loaded.warnings.len(), 1);
        assert!(loaded.warnings[0].contains("Config.yaml"));
    }

    #[test]
    fn missing_config_is_an_error() {
        let dir = tempdir();
        assert!(matches!(
            load_package(&dir),
            Err(ConfigError::NotFound(_))
        ));
    }

    #[test]
    fn non_mapping_top_level_is_rejected() {
        let dir = tempdir();
        std::fs::write(dir.join("Config.json"), "[1, 2, 3]").unwrap();
        assert!(matches!(
            load_package(&dir),
            Err(ConfigError::NotAMapping { .. })
        ));
    }

    fn tempdir() -> std::path::PathBuf {
        // Deterministic per-test directory keyed on the thread name, so tests
        // stay independent without pulling in a temp-dir crate.
        let name = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .replace("::", "_");
        let dir = std::env::temp_dir().join(format!("flyclip_cfg_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
