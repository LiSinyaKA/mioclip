//! Text normalisation for UIA-sourced strings.
//!
//! Kept free of COM so it can be unit-tested without a live desktop.

/// `U+FFFC OBJECT REPLACEMENT CHARACTER`.
///
/// UIA emits this wherever a non-text element is embedded inline (images,
/// buttons, form controls). Chromium additionally wraps each one in newlines,
/// so a selection spanning an inline image comes back as `"foo\n\u{FFFC}\nbar"`
/// where the user sees `"foo bar"`.
const OBJECT_REPLACEMENT: char = '\u{FFFC}';

/// Strip inline-object placeholders, collapsing the newlines Chromium pads them
/// with so we don't leave a blank line behind.
pub fn clean(raw: &str) -> String {
    if !raw.contains(OBJECT_REPLACEMENT) {
        return raw.to_string();
    }

    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();

    while let Some(c) = chars.next() {
        if c != OBJECT_REPLACEMENT {
            out.push(c);
            continue;
        }

        // Drop a newline that immediately follows the placeholder...
        if chars.peek() == Some(&'\n') {
            chars.next();
        }
        // ...and one that immediately preceded it, so the pair collapses to
        // nothing rather than to a stray empty line.
        if out.ends_with('\n') {
            out.pop();
        }
    }

    out
}

/// True when a captured string is worth showing a bar for.
///
/// Guards against control-character-only captures that some apps return for a
/// caret with no real selection.
pub fn is_meaningful(text: &str) -> bool {
    text.chars().any(|c| !c.is_whitespace() && !c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_plain_text_through_untouched() {
        assert_eq!(clean("hello world"), "hello world");
        assert_eq!(clean("多行\n文本"), "多行\n文本");
    }

    #[test]
    fn strips_bare_placeholder() {
        assert_eq!(clean("foo\u{FFFC}bar"), "foobar");
    }

    #[test]
    fn collapses_chromium_newline_padded_placeholder() {
        // What Chrome actually returns for text spanning an inline image.
        assert_eq!(clean("foo\n\u{FFFC}\nbar"), "foobar");
    }

    #[test]
    fn collapses_consecutive_placeholders() {
        assert_eq!(clean("a\n\u{FFFC}\n\u{FFFC}\nb"), "ab");
    }

    #[test]
    fn keeps_genuine_paragraph_breaks() {
        assert_eq!(clean("para one\n\npara two"), "para one\n\npara two");
    }

    #[test]
    fn placeholder_at_edges() {
        assert_eq!(clean("\u{FFFC}\nlead"), "lead");
        assert_eq!(clean("trail\n\u{FFFC}"), "trail");
        assert_eq!(clean("\u{FFFC}"), "");
    }

    #[test]
    fn meaningfulness() {
        assert!(is_meaningful("hi"));
        assert!(is_meaningful("　全角空格后有字"));
        assert!(!is_meaningful(""));
        assert!(!is_meaningful("   \t\r\n "));
        assert!(!is_meaningful("\u{0}\u{1}"));
    }
}
