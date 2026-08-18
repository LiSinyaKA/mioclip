//! Open URL actions: turning a template into a URL.
//!
//! Faithful to PopClip's documented behaviour, because 76 of the 199 actions in
//! the official corpus are URL actions and they are the single biggest group we
//! can carry across unchanged.
//!
//! Two decisions the source material leaves open, settled here from the corpus
//! rather than guessed at:
//!
//! * **Option values are inserted verbatim, not URL-encoded.** Every real use of
//!   `{popclip option ...}` in the corpus is structural — a hostname
//!   (`https://{popclip option site}/search?q=***`), a path segment
//!   (`glosbe.com/{option src}/{option dst}/`), a custom scheme's authority
//!   (`tot://{option page}/append`). Encoding them would break all of those.
//! * **An unrecognised `{...}` is left alone.** A template is not ours to
//!   rewrite; a brace that means something to the target site must survive.

use std::borrow::Cow;
use std::collections::HashMap;

/// The per-action flags that change how text is inserted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UrlFlags {
    /// Replace newlines and tabs with spaces, then collapse runs of spaces.
    pub clean_query: bool,
    /// Encode spaces as `+` rather than `%20`. Some search engines (Amazon,
    /// eBay) only understand the former.
    pub spaces_as_plus: bool,
    /// The user held Alt when clicking. PopClip wraps the text in double quotes
    /// so search engines treat it as an exact phrase.
    pub verbatim: bool,
}

/// Expand a URL template.
///
/// `text` is the matched text — already narrowed by `requirements` and by any
/// `regex`. It is trimmed and percent-encoded here; callers pass it raw.
pub fn expand(
    template: &str,
    text: &str,
    options: &HashMap<String, String>,
    flags: UrlFlags,
) -> String {
    let inserted = encode(&prepare(text, flags), flags.spaces_as_plus);

    let mut out = String::with_capacity(template.len() + inserted.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < template.len() {
        if bytes[i..].starts_with(b"***") {
            out.push_str(&inserted);
            i += 3;
            continue;
        }
        // `find` is relative to the slice, so `end` is an offset from `i`.
        if bytes[i] == b'{'
            && let Some(end) = template[i..].find('}')
            && let Some(value) = placeholder(&template[i + 1..i + end], &inserted, options)
        {
            out.push_str(&value);
            i += end + 1;
            continue;
        }
        // Not a placeholder. Advance by a whole character: a template may well
        // contain non-ASCII, and byte indices must stay on char boundaries.
        let ch = template[i..].chars().next().expect("i is a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Resolve the inside of a `{...}` pair, or `None` to leave it verbatim.
fn placeholder<'a>(
    inner: &str,
    text: &'a str,
    options: &'a HashMap<String, String>,
) -> Option<Cow<'a, str>> {
    // Both spellings, so imported configs need no rewriting.
    let rest = inner
        .strip_prefix("flyclip ")
        .or_else(|| inner.strip_prefix("popclip "))?
        .trim();

    if rest == "text" {
        return Some(Cow::Borrowed(text));
    }
    let id = rest.strip_prefix("option ")?.trim();
    // An option the extension never declared resolves to empty rather than
    // leaving the braces in the URL: a half-substituted template is worse than
    // a missing value, which the target site can at least report sensibly.
    Some(Cow::Borrowed(
        options.get(id).map(String::as_str).unwrap_or(""),
    ))
}

/// Everything done to the text before encoding.
fn prepare(text: &str, flags: UrlFlags) -> Cow<'_, str> {
    let trimmed = text.trim();
    let cleaned: Cow<'_, str> = if flags.clean_query {
        Cow::Owned(clean_query(trimmed))
    } else {
        Cow::Borrowed(trimmed)
    };
    if flags.verbatim {
        Cow::Owned(format!("\"{cleaned}\""))
    } else {
        cleaned
    }
}

/// Newlines and tabs become spaces; runs of spaces collapse to one.
///
/// Only the three characters PopClip documents. Deliberately not `char::
/// is_whitespace`: collapsing non-breaking spaces would silently change text
/// the user selected on purpose.
fn clean_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for ch in text.chars() {
        if matches!(ch, ' ' | '\t' | '\n' | '\r') {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    out
}

const HEX: [u8; 16] = *b"0123456789ABCDEF";

/// Percent-encode everything outside RFC 3986's unreserved set.
///
/// Conservative on purpose. The text is being spliced into an arbitrary
/// position in a URL — query, path segment, fragment — and each of those has a
/// different set of characters that would change the URL's structure. Encoding
/// all of them is the only choice that is safe everywhere.
fn encode(text: &str, spaces_as_plus: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for &byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' if spaces_as_plus => out.push('+'),
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0f) as usize] as char);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    fn plain(template: &str, text: &str) -> String {
        expand(template, text, &HashMap::new(), UrlFlags::default())
    }

    #[test]
    fn both_text_placeholders_work() {
        assert_eq!(plain("https://x/?q=***", "hi"), "https://x/?q=hi");
        assert_eq!(
            plain("https://x/?q={popclip text}", "hi"),
            "https://x/?q=hi"
        );
        assert_eq!(
            plain("https://x/?q={flyclip text}", "hi"),
            "https://x/?q=hi"
        );
    }

    #[test]
    fn text_is_trimmed_then_encoded() {
        assert_eq!(plain("***", "  a b  "), "a%20b");
        assert_eq!(plain("***", "中文"), "%E4%B8%AD%E6%96%87");
    }

    #[test]
    fn every_occurrence_is_replaced() {
        assert_eq!(plain("***/{popclip text}/***", "a"), "a/a/a");
    }

    /// Structural options: the whole reason they are not encoded.
    #[test]
    fn options_are_inserted_verbatim() {
        let opts = options(&[("site", "www.google.com")]);
        assert_eq!(
            expand(
                "https://{popclip option site}/search?q=***",
                "a b",
                &opts,
                UrlFlags::default()
            ),
            "https://www.google.com/search?q=a%20b"
        );
    }

    #[test]
    fn an_undeclared_option_resolves_to_empty() {
        assert_eq!(
            plain("https://x/{popclip option nope}y", "a"),
            "https://x/y"
        );
    }

    #[test]
    fn unrecognised_braces_survive() {
        assert_eq!(plain("https://x/{id}/***", "a"), "https://x/{id}/a");
        assert_eq!(
            plain("https://x/{popclip wat}", "a"),
            "https://x/{popclip wat}"
        );
        assert_eq!(plain("https://x/{unclosed", "a"), "https://x/{unclosed");
    }

    #[test]
    fn spaces_as_plus_only_affects_spaces() {
        let flags = UrlFlags {
            spaces_as_plus: true,
            ..UrlFlags::default()
        };
        assert_eq!(
            expand("***", "a b+c", &HashMap::new(), flags),
            "a+b%2Bc",
            "a literal plus must still be encoded, or it would read as a space"
        );
    }

    #[test]
    fn clean_query_collapses_whitespace() {
        let flags = UrlFlags {
            clean_query: true,
            ..UrlFlags::default()
        };
        assert_eq!(
            expand("***", "one\r\n\ttwo   three", &HashMap::new(), flags),
            "one%20two%20three"
        );
    }

    #[test]
    fn without_clean_query_newlines_are_encoded_as_is() {
        assert_eq!(plain("***", "a\nb"), "a%0Ab");
    }

    #[test]
    fn verbatim_wraps_the_text_in_quotes() {
        let flags = UrlFlags {
            verbatim: true,
            ..UrlFlags::default()
        };
        assert_eq!(expand("***", "a b", &HashMap::new(), flags), "%22a%20b%22");
    }

    /// A template is not necessarily ASCII, and the scanner indexes by byte.
    #[test]
    fn non_ascii_templates_do_not_split_characters() {
        assert_eq!(plain("https://x/搜索?q=***", "a"), "https://x/搜索?q=a");
    }
}
