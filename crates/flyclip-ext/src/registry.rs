//! Extension discovery and import status.
//!
//! The settings UI consumes this module instead of parsing package directories
//! itself. A broken package becomes one failed entry, never a failed app start.

use std::path::{Path, PathBuf};

use crate::config;
use crate::model::{Built, Extension};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionState {
    Enabled,
    Disabled,
    Failed,
}

#[derive(Debug, Clone)]
pub struct ExtensionEntry {
    pub path: PathBuf,
    pub name: String,
    pub identifier: Option<String>,
    pub state: ExtensionState,
    pub action_count: usize,
    pub warnings: Vec<String>,
    pub error: Option<String>,
    pub extension: Option<Extension>,
}

impl ExtensionEntry {
    pub fn is_enabled(&self) -> bool {
        self.state == ExtensionState::Enabled
    }

    pub fn disable(&mut self) {
        if self.state == ExtensionState::Enabled {
            self.state = ExtensionState::Disabled;
        }
    }

    pub fn enable(&mut self) {
        if self.state == ExtensionState::Disabled {
            self.state = ExtensionState::Enabled;
        }
    }
}

/// Scan one directory for `*.flyclipext` packages.
///
/// A package is a directory, matching PopClip's bundle layout. Files and
/// unrelated directories are ignored. Results are sorted by display name so
/// the UI does not jump around between scans.
pub fn scan_directory(root: &Path) -> std::io::Result<Vec<ExtensionEntry>> {
    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    for item in std::fs::read_dir(root)? {
        let path = item?.path();
        if !path.is_dir()
            || !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".flyclipext") || name.ends_with(".popclipext"))
        {
            continue;
        }
        entries.push(load_entry(path));
    }

    entries.sort_by_cached_key(|entry| entry.name.to_ascii_lowercase());
    Ok(entries)
}

/// Load one package into a displayable management entry.
pub fn load_entry(path: PathBuf) -> ExtensionEntry {
    match config::load_package(&path) {
        Ok(loaded) => match Extension::from_value(&loaded.value) {
            Ok(Built { extension, warnings }) => ExtensionEntry {
                path,
                name: extension.name.clone(),
                identifier: extension.identifier.clone(),
                state: ExtensionState::Enabled,
                action_count: extension.actions.len(),
                warnings: loaded
                    .warnings
                    .into_iter()
                    .chain(warnings)
                    .collect(),
                error: None,
                extension: Some(extension),
            },
            Err(error) => failed_entry(path, error.to_string()),
        },
        Err(error) => failed_entry(path, error.to_string()),
    }
}

fn failed_entry(path: PathBuf, error: String) -> ExtensionEntry {
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Broken extension")
        .to_string();
    ExtensionEntry {
        path,
        name,
        identifier: None,
        state: ExtensionState::Failed,
        action_count: 0,
        warnings: Vec::new(),
        error: Some(error),
        extension: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scans_only_extension_directories() {
        let root = tempdir("scan");
        fs::create_dir(root.join("Ignored")).unwrap();
        fs::write(root.join("not-an-extension.txt"), "x").unwrap();
        fs::create_dir(root.join("Good.flyclipext")).unwrap();
        fs::write(
            root.join("Good.flyclipext/Config.json"),
            r#"{"name":"Good","url":"https://example.com"}"#,
        )
        .unwrap();

        let entries = scan_directory(&root).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Good");
        assert_eq!(entries[0].action_count, 1);
        assert!(entries[0].is_enabled());
    }

    #[test]
    fn broken_package_is_reported_not_panicked() {
        let root = tempdir("broken");
        let path = root.join("Broken.flyclipext");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("Config.json"), "not json").unwrap();

        let entries = scan_directory(&root).unwrap();
        assert_eq!(entries[0].state, ExtensionState::Failed);
        assert!(entries[0].error.is_some());
    }

    #[test]
    fn disabled_entry_can_be_toggled() {
        let root = tempdir("toggle");
        let path = root.join("Toggle.flyclipext");
        fs::create_dir(&path).unwrap();
        fs::write(
            path.join("Config.json"),
            r#"{"name":"Toggle","url":"https://example.com"}"#,
        )
        .unwrap();

        let mut entry = load_entry(path);
        entry.disable();
        assert!(!entry.is_enabled());
        entry.enable();
        assert!(entry.is_enabled());
    }

    fn tempdir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("flyclip_registry_{name}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }
}
