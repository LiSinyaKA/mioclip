//! Built-in commands.
//!
//! mioclip's own action kind, selected by `command: <name>` in a config. They
//! go through exactly the same matching pipeline as an extension's actions —
//! requirements, regex, app filters — and differ only in being implemented in
//! Rust rather than a script.
//!
//! Two shapes, distinguished by what `run` returns:
//!
//! * **Effects** (`copy`, `paste`, `open`, …) act on the world and return
//!   nothing.
//! * **Transforms** (`upper`, `lower`, …) return text and do nothing else. What
//!   happens to that text is the `after` step's business, which is why
//!   `command: upper` on its own looks like it does nothing: it wants
//!   `after: paste-result`.

use crate::ExecError;

/// A command mioclip implements itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    /// Put the acted-on text on the clipboard.
    Copy,
    /// Invoke the source app's Cut.
    Cut,
    /// Invoke the source app's Paste.
    Paste,
    /// Hand the text to the shell: a URL opens in the browser, a path in
    /// whatever owns that file type.
    Open,
    /// Compose a mail to the address.
    Mail,
    Upper,
    Lower,
    /// First letter of every word capitalised, the rest lowered.
    Title,
    /// Strip leading and trailing whitespace from every line, and drop blank
    /// lines at either end.
    Trim,
}

impl Builtin {
    pub fn parse(command: &str) -> Option<Self> {
        Some(match command.trim().to_ascii_lowercase().as_str() {
            "copy" => Self::Copy,
            "cut" => Self::Cut,
            "paste" => Self::Paste,
            "open" => Self::Open,
            "mail" | "email" => Self::Mail,
            "upper" | "uppercase" => Self::Upper,
            "lower" | "lowercase" => Self::Lower,
            "title" | "titlecase" => Self::Title,
            "trim" => Self::Trim,
            _ => return None,
        })
    }

    /// Whether this command produces text for an `after` step rather than
    /// acting on the world.
    pub fn is_transform(self) -> bool {
        matches!(self, Self::Upper | Self::Lower | Self::Title | Self::Trim)
    }

    /// Apply a transform. `None` for the commands that are not transforms.
    pub fn transform(self, text: &str) -> Option<String> {
        Some(match self {
            Self::Upper => text.to_uppercase(),
            Self::Lower => text.to_lowercase(),
            Self::Title => title_case(text),
            Self::Trim => trim_lines(text),
            _ => return None,
        })
    }
}

/// Capitalise the first cased character of each whitespace-separated word.
///
/// Uses `char::to_uppercase`, so `ß` becomes `SS` and Turkish `i` behaves the
/// way Unicode says it should. Scripts without case — Chinese, Japanese — pass
/// through untouched, which is the reason this is not a byte-wise algorithm.
fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_word_start = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            at_word_start = true;
            out.push(ch);
        } else if at_word_start {
            out.extend(ch.to_uppercase());
            at_word_start = false;
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

/// Trim each line, then drop empty lines from the top and bottom.
///
/// Interior blank lines stay: they are paragraph breaks, and removing them
/// would rewrite the text rather than tidy it.
fn trim_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let start = lines.iter().position(|l| !l.is_empty()).unwrap_or(0);
    let end = lines
        .iter()
        .rposition(|l| !l.is_empty())
        .map_or(0, |i| i + 1);
    lines[start..end.max(start)].join("\n")
}

/// Resolve a command name, or say which one was not recognised.
pub fn parse(command: &str) -> Result<Builtin, ExecError> {
    Builtin::parse(command).ok_or_else(|| ExecError::UnknownBuiltin(command.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_have_the_obvious_aliases() {
        assert_eq!(Builtin::parse("Copy"), Some(Builtin::Copy));
        assert_eq!(Builtin::parse("uppercase"), Some(Builtin::Upper));
        assert_eq!(Builtin::parse(" email "), Some(Builtin::Mail));
        assert_eq!(Builtin::parse("nope"), None);
    }

    #[test]
    fn only_transforms_return_text() {
        assert_eq!(Builtin::Upper.transform("ab"), Some("AB".into()));
        assert_eq!(Builtin::Copy.transform("ab"), None);
    }

    #[test]
    fn title_case_lowers_the_rest_of_the_word() {
        assert_eq!(title_case("hello WORLD"), "Hello World");
    }

    #[test]
    fn title_case_preserves_the_original_spacing() {
        assert_eq!(title_case("a\n  b\tc"), "A\n  B\tC");
    }

    /// The reason this walks characters instead of bytes.
    #[test]
    fn case_transforms_leave_caseless_scripts_alone() {
        assert_eq!(title_case("中文 text"), "中文 Text");
        assert_eq!(Builtin::Upper.transform("straße"), Some("STRASSE".into()));
    }

    #[test]
    fn trim_strips_the_outside_and_keeps_paragraph_breaks() {
        assert_eq!(trim_lines("\n  a  \n\n  b \n \n"), "a\n\nb");
    }

    #[test]
    fn trim_of_nothing_is_nothing() {
        assert_eq!(trim_lines("   \n  \n"), "");
        assert_eq!(trim_lines(""), "");
    }
}
