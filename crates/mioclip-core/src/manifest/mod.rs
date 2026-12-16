//! Declarative rule manifest parser, forward-compatibility validator, and compiled lookup engine.

mod compile;
mod schema;
#[cfg(test)]
mod tests;
mod validate;

pub use compile::*;
pub use schema::*;
pub use validate::*;

/// Current application version used for `minAppVersion` checks.
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Highest `mioclip.rules/vN` major schema version supported by this build.
pub const MAX_SUPPORTED_SCHEMA_MAJOR: u32 = 1;
/// Highest rule-item `apiVersion` supported by this build.
pub const MAX_SUPPORTED_RULE_API_VERSION: u32 = 1;
/// Maximum allowed byte size for a single rule manifest JSON payload (2 MB).
pub const MAX_MANIFEST_BYTES: usize = 2 * 1024 * 1024;
