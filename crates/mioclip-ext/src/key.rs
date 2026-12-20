//! Config key normalisation.
//!
//! PopClip accepts a config key in essentially any casing, plus a set of
//! historical aliases. Extension authors rely on this heavily — the same field
//! appears as `RequiredApps`, `requiredApps` and `required apps` across the
//! official extensions — so a parser that only accepts one spelling would
//! reject most real configs.
//!
//! Three steps, in order:
//!
//! 1. Split into words and rejoin lowercase, space-separated.
//! 2. Drop a leading `extension` or `option` word.
//! 3. Apply the alias table.

/// Historical spellings mapped to their canonical form.
///
/// Ordered as `(alias, canonical)`. Kept as a slice rather than a map because
/// it is small and searched once per key at load time.
const ALIASES: &[(&str, &str)] = &[
    ("apple script", "applescript"),
    ("apple script call", "applescript call"),
    ("apple script file", "applescript file"),
    ("blocked apps", "excluded apps"),
    ("collapse option", "submenu option"),
    ("flatten single", "auto unwrap"),
    ("flip horizontal", "flip x"),
    ("flip vertical", "flip y"),
    ("id", "identifier"),
    ("image file", "icon"),
    ("java script", "javascript"),
    ("java script file", "javascript file"),
    ("js", "javascript"),
    ("lang", "language"),
    ("mac os version", "macos version"),
    ("min app version", "mioclip version"),
    ("min mio clip version", "mioclip version"),
    ("min mioclip version", "mioclip version"),
    ("minimum mio clip version", "mioclip version"),
    ("minimum mioclip version", "mioclip version"),
    ("mio clip version", "mioclip version"),
    ("params", "parameters"),
    ("pass html", "capture html"),
    ("platform", "platforms"),
    ("pop clip version", "popclip version"),
    ("preserve image color", "preserve color"),
    ("regular expression", "regex"),
    ("required mio clip version", "mioclip version"),
    ("required mioclip version", "mioclip version"),
    ("required os version", "macos version"),
    ("required software version", "popclip version"),
    ("script interpreter", "interpreter"),
];

/// Word prefixes that older PopClip versions expected and that are now dropped.
const DROPPED_PREFIXES: &[&str] = &["extension", "option"];

/// Normalise one config key.
///
/// ```
/// use mioclip_ext::key::normalize;
/// assert_eq!(normalize("Extension Image File"), "icon");
/// assert_eq!(normalize("requiredApps"), "required apps");
/// ```
pub fn normalize(raw: &str) -> String {
    let words = split_words(raw);
    if words.is_empty() {
        return String::new();
    }

    // Only strip when something follows: `options` splits to a single word
    // `options`, which must survive, and a bare `option` would too.
    let words = match words.split_first() {
        Some((first, rest)) if !rest.is_empty() && DROPPED_PREFIXES.contains(&first.as_str()) => {
            rest.to_vec()
        }
        _ => words,
    };

    let joined = words.join(" ");
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == joined)
        .map(|(_, canonical)| (*canonical).to_string())
        .unwrap_or(joined)
}

/// Split an identifier into lowercase words.
///
/// Boundaries: any of `_ - . space`, a lower-to-upper transition, and the last
/// capital of a run that is followed by a lowercase letter — so `HTTPServer`
/// becomes `http server` rather than `h t t p server` or `httpserver`.
fn split_words(raw: &str) -> Vec<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut words = Vec::new();
    let mut current = String::new();

    for (i, &c) in chars.iter().enumerate() {
        if matches!(c, '_' | '-' | '.' | ' ') {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }

        if c.is_uppercase() && !current.is_empty() {
            let prev = chars[i - 1];
            let next_is_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            // Boundary either when coming out of lowercase or digits, or when
            // leaving an acronym run into a new capitalised word.
            if !prev.is_uppercase() || next_is_lower {
                words.push(std::mem::take(&mut current));
            }
        }

        current.extend(c.to_lowercase());
    }

    if !current.is_empty() {
        words.push(current);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_every_casing_convention() {
        // The exact set the docs promise are equivalent.
        for spelling in [
            "required apps",
            "Required Apps",
            "requiredApps",
            "RequiredApps",
            "required_apps",
            "required-apps",
            "REQUIRED_APPS",
        ] {
            assert_eq!(normalize(spelling), "required apps", "for {spelling:?}");
        }
    }

    #[test]
    fn worked_example_from_the_docs() {
        // Extension Image File → extension image file → image file → icon
        assert_eq!(normalize("Extension Image File"), "icon");
    }

    #[test]
    fn strips_extension_and_option_prefixes() {
        assert_eq!(normalize("Extension Name"), "name");
        assert_eq!(normalize("Option Identifier"), "identifier");
        assert_eq!(normalize("Option Value Labels"), "value labels");
    }

    /// `options` is one word, not the prefix plus something, so it must survive
    /// intact — a naive `starts_with("option")` would eat it.
    #[test]
    fn options_survives_prefix_stripping() {
        assert_eq!(normalize("options"), "options");
        assert_eq!(normalize("Options"), "options");
    }

    /// A bare prefix with nothing after it has nothing to strip down to.
    #[test]
    fn bare_prefix_is_left_alone() {
        assert_eq!(normalize("extension"), "extension");
        assert_eq!(normalize("option"), "option");
    }

    #[test]
    fn applies_alias_table() {
        assert_eq!(normalize("Regular Expression"), "regex");
        assert_eq!(normalize("js"), "javascript");
        assert_eq!(normalize("Java Script File"), "javascript file");
        assert_eq!(normalize("Required Software Version"), "popclip version");
        assert_eq!(normalize("Required MioClip Version"), "mioclip version");
        assert_eq!(normalize("minAppVersion"), "mioclip version");
        assert_eq!(normalize("mioclipVersion"), "mioclip version");
        assert_eq!(normalize("mioclip version"), "mioclip version");
        assert_eq!(normalize("Pass HTML"), "capture html");
        assert_eq!(normalize("Blocked Apps"), "excluded apps");
        assert_eq!(normalize("id"), "identifier");
    }

    /// Aliases are matched after prefix stripping, so a prefixed alias resolves
    /// too — this is the `Extension Image File` path generalised.
    #[test]
    fn alias_applies_after_prefix_strip() {
        assert_eq!(normalize("Option Regular Expression"), "regex");
    }

    #[test]
    fn handles_camel_case_from_real_configs() {
        assert_eq!(normalize("popclipVersion"), "popclip version");
        assert_eq!(normalize("captureHtml"), "capture html");
        assert_eq!(normalize("keyCombo"), "key combo");
        assert_eq!(normalize("stayVisible"), "stay visible");
        assert_eq!(normalize("valueLabels"), "value labels");
        assert_eq!(normalize("macosVersion"), "macos version");
        assert_eq!(normalize("shellScriptFile"), "shell script file");
    }

    /// An acronym run should stay one word, splitting only where a new
    /// capitalised word begins.
    #[test]
    fn keeps_acronyms_together() {
        assert_eq!(normalize("captureHTML"), "capture html");
        assert_eq!(normalize("HTTPServer"), "http server");
        assert_eq!(normalize("URL"), "url");
    }

    #[test]
    fn single_words_pass_through() {
        for w in ["name", "icon", "identifier", "actions", "regex", "url"] {
            assert_eq!(normalize(w), w);
        }
    }

    #[test]
    fn tolerates_junk_input() {
        assert_eq!(normalize(""), "");
        assert_eq!(normalize("   "), "");
        assert_eq!(normalize("___"), "");
    }

    #[test]
    fn digits_do_not_create_spurious_words() {
        assert_eq!(normalize("base64Variant"), "base64 variant");
    }
}
