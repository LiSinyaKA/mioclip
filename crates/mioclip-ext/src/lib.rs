//! mioclip extension model: config parsing, matching, actions.

pub mod config;
pub mod detect;
pub mod key;
pub mod keycombo;
pub mod list_item;
pub mod matching;
pub mod model;
pub mod registry;
pub mod requirement;
pub mod runtime;
pub mod snippet;
pub use mioclip_core::tld;
pub mod url;

pub use config::{Format, LoadedConfig};
pub use keycombo::{Chord, Key, KeyStep, Modifiers};
pub use matching::{Match, Matcher};
pub use model::{
    Action, ActionKind, Extension, KeyCombo, ListFieldDef, ListFieldKind, OptionDef, OptionType,
    PathDetect, ScriptSource, Step, set_preferred_language, user_language,
};
pub use registry::{ExtensionEntry, ExtensionState};
pub use requirement::{Requirement, Requirements};
pub use runtime::{
    Compiled, CompiledAction, CompiledKind, compile_action, compile_extension, compile_extension_in,
};
pub use url::UrlFlags;
