//! Detecting and normalising the entities `requirements` can narrow text to.
//!
//! These carry the side effects that make PopClip's matching model work:
//! selecting `go to apple.com` with the `url` requirement hands the action
//! `https://apple.com`, not the original sentence.

use std::sync::LazyLock;

use fancy_regex::Regex;

/// A web URL, with the scheme optional.
///
/// Bare hosts count, because the whole point of the `url` requirement is to
/// recognise `apple.com` in running prose and expand it. The two-character
/// minimum on the last label keeps ordinary sentence punctuation (`e.g.`) out,
/// but cannot keep everything out: `Node.js` and `file.rs` do match. PopClip
/// has the same blind spot, and tightening it with a TLD list would trade one
/// class of error for another.
static URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:https?://)?(?:[a-z0-9](?:[a-z0-9\-]*[a-z0-9])?\.)+[a-z]{2,}(?::\d{1,5})?(?:/[^\s]*)?",
    )
    .expect("URL pattern is valid")
});

/// Pragmatic email shape. Not RFC 5322 — that grammar admits addresses no one
/// writes and would match far more of a sentence than intended.
static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}\b").expect("email pattern is valid")
});

/// All web URLs in the text, in order.
pub fn find_urls(text: &str) -> Vec<&str> {
    URL.find_iter(text)
        .filter_map(|m| m.ok())
        .map(|m| m.as_str())
        .collect()
}

/// All email addresses in the text, in order.
pub fn find_emails(text: &str) -> Vec<&str> {
    EMAIL
        .find_iter(text)
        .filter_map(|m| m.ok())
        .map(|m| m.as_str())
        .collect()
}

/// Give a URL an explicit scheme.
///
/// `https` rather than `http`: a bare host almost always means the secure site,
/// and guessing wrong the other way sends the user's text over plaintext.
pub fn normalize_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

/// Whether the whole text is one URL and nothing else.
pub fn is_only_url(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    matches!(URL.find(trimmed), Ok(Some(m)) if m.start() == 0 && m.end() == trimmed.len())
}

/// Expand a path the way a shell would, without touching the filesystem.
///
/// Handles the two spellings Windows users actually type — `%VAR%` and a
/// leading `~` — plus `.`/`..` segments. Purely lexical, so it is testable and
/// gives the same answer for paths that do not exist.
pub fn expand_path(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');

    let mut expanded = expand_env_vars(trimmed);

    if let Some(rest) = expanded.strip_prefix('~')
        && let Ok(home) = std::env::var("USERPROFILE")
    {
        let rest = rest.trim_start_matches(['/', '\\']);
        expanded = if rest.is_empty() {
            home
        } else {
            format!("{home}\\{rest}")
        };
    }

    collapse_dot_segments(&expanded)
}

/// Replace `%NAME%` with the environment variable's value.
///
/// An undefined variable is left verbatim rather than blanked: turning
/// `%TYPO%\file` into `\file` would silently point at the drive root.
fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) if !name.is_empty() => out.push_str(&value),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                return out;
            }
        }
    }

    out.push_str(rest);
    out
}

/// Resolve `.` and `..` segments lexically, preserving the path's prefix.
fn collapse_dot_segments(path: &str) -> String {
    let sep = if path.contains('\\') { '\\' } else { '/' };

    // UNC and drive prefixes must survive intact; only the part after them is
    // subject to `..` collapsing.
    let (prefix, body) = if let Some(rest) = path.strip_prefix(r"\\") {
        (r"\\", rest)
    } else if path.len() >= 2 && path.as_bytes()[1] == b':' {
        path.split_at(2)
    } else {
        ("", path)
    };

    let leading_sep = body.starts_with(['/', '\\']);
    let mut parts: Vec<&str> = Vec::new();
    for segment in body.split(['/', '\\']) {
        match segment {
            "" | "." => continue,
            ".." => {
                // A `..` that would escape the prefix is dropped, matching how
                // the filesystem treats `C:\..`.
                if parts.pop().is_none() && prefix.is_empty() && !leading_sep {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }

    let sep_str = sep.to_string();
    let joined = parts.join(&sep_str);

    // The separator is reinstated only where the original body had one. A UNC
    // prefix already carries its own, and `C:relative\path` legitimately has
    // none — adding one there would silently change which directory it means.
    match (prefix, leading_sep) {
        ("", false) => joined,
        ("", true) => format!("{sep_str}{joined}"),
        (p, false) => format!("{p}{joined}"),
        (p, true) => format!("{p}{sep_str}{joined}"),
    }
}

/// Whether the text names a file or directory that exists right now.
///
/// Existence is part of the requirement, not a nicety: PopClip's `path`
/// requirement is documented as "must exist on the local file system", which is
/// what stops every sentence containing a backslash from looking like a path.
pub fn path_exists(expanded: &str) -> bool {
    !expanded.is_empty() && std::path::Path::new(expanded).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_bare_hosts_in_prose() {
        assert_eq!(find_urls("go to apple.com"), vec!["apple.com"]);
    }

    #[test]
    fn finds_full_urls_with_paths_and_queries() {
        assert_eq!(
            find_urls("see https://example.com/a/b?c=d#e for details"),
            vec!["https://example.com/a/b?c=d#e"]
        );
    }

    #[test]
    fn finds_several_urls() {
        assert_eq!(
            find_urls("apple.com and https://rust-lang.org"),
            vec!["apple.com", "https://rust-lang.org"]
        );
    }

    #[test]
    fn ignores_sentence_punctuation() {
        assert!(find_urls("e.g. this is a sentence.").is_empty());
        assert!(find_urls("no urls here at all").is_empty());
    }

    #[test]
    fn accepts_a_port() {
        assert_eq!(
            find_urls("http://localhost.dev:8080/x"),
            vec!["http://localhost.dev:8080/x"]
        );
    }

    #[test]
    fn adds_https_to_a_bare_host() {
        assert_eq!(normalize_url("apple.com"), "https://apple.com");
    }

    #[test]
    fn leaves_an_existing_scheme_alone() {
        assert_eq!(normalize_url("http://a.com"), "http://a.com");
        assert_eq!(normalize_url("HTTPS://a.com"), "HTTPS://a.com");
    }

    #[test]
    fn recognises_text_that_is_only_a_url() {
        assert!(is_only_url("https://apple.com"));
        assert!(is_only_url("  apple.com  "));
        assert!(!is_only_url("go to apple.com"));
        assert!(!is_only_url("apple.com and more"));
        assert!(!is_only_url(""));
    }

    #[test]
    fn finds_emails() {
        assert_eq!(find_emails("write to a.b@example.com now"), vec!["a.b@example.com"]);
        assert_eq!(find_emails("x@y.co, z@w.org"), vec!["x@y.co", "z@w.org"]);
        assert!(find_emails("no address here").is_empty());
    }

    #[test]
    fn collapses_dot_segments_keeping_the_drive() {
        assert_eq!(expand_path(r"C:\a\b\..\c"), r"C:\a\c");
        assert_eq!(expand_path(r"C:\a\.\b"), r"C:\a\b");
    }

    #[test]
    fn keeps_unc_prefix() {
        assert_eq!(expand_path(r"\\server\share\a\..\b"), r"\\server\share\b");
    }

    /// `C:\..` has nowhere to go up to, and the filesystem treats it as the
    /// root rather than an error.
    #[test]
    fn dot_dot_cannot_escape_the_drive() {
        assert_eq!(expand_path(r"C:\..\..\x"), r"C:\x");
    }

    /// A drive-relative path means "the current directory on that drive",
    /// which is not the same place as the drive root.
    #[test]
    fn drive_relative_paths_keep_their_shape() {
        assert_eq!(expand_path(r"C:a"), r"C:a");
    }

    #[test]
    fn collapsing_to_nothing_leaves_the_drive_root() {
        assert_eq!(expand_path(r"C:\.."), r"C:\");
    }

    #[test]
    fn strips_surrounding_quotes() {
        assert_eq!(expand_path("\"C:\\a\\b\""), r"C:\a\b");
    }

    #[test]
    fn expands_a_defined_env_var() {
        // SAFETY: single-threaded test process; no other thread reads the env.
        unsafe { std::env::set_var("FLYCLIP_TEST_DIR", r"C:\testroot") };
        assert_eq!(expand_path(r"%FLYCLIP_TEST_DIR%\file.txt"), r"C:\testroot\file.txt");
    }

    /// Blanking an unknown variable would turn `%TYPO%\file` into `\file`,
    /// which points at the drive root — worse than leaving it unresolved.
    #[test]
    fn leaves_an_unknown_env_var_verbatim() {
        assert_eq!(
            expand_path(r"%FLYCLIP_NOT_SET_ANYWHERE%\file"),
            r"%FLYCLIP_NOT_SET_ANYWHERE%\file"
        );
    }

    #[test]
    fn unpaired_percent_is_not_an_expansion() {
        assert_eq!(expand_path(r"50%\off"), r"50%\off");
    }

    #[test]
    fn existence_check_is_real() {
        let temp = std::env::temp_dir();
        assert!(path_exists(temp.to_str().unwrap()));
        assert!(!path_exists(r"C:\this\does\not\exist\anywhere\at\all"));
        assert!(!path_exists(""));
    }
}
