//! The `requirements` array: parsing, evaluation, and the text narrowing that
//! some of them perform.
//!
//! Evaluation is a fold, not a filter. Each requirement is checked against the
//! *working* text, and four of them replace it — so `[url]` against
//! `go to apple.com` leaves `https://apple.com` behind for the regex, and then
//! for the action itself.

use std::collections::HashMap;

use crate::detect;

/// One condition an action places on the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requirement {
    /// Some text is selected. The default when `requirements` is omitted.
    Text,
    /// Text is selected and the app can cut.
    Cut,
    /// The app can paste.
    Paste,
    /// The selection supports rich text.
    Formatting,
    /// Selection carries HTML / Markdown rich content.
    Html,
    /// Exactly one web URL. Narrows to it.
    Url,
    /// The whole selection is one web URL. Narrows to it.
    IsUrl,
    /// One or more web URLs. Does not narrow.
    Urls,
    /// Exactly one email address. Narrows to it.
    Email,
    /// One or more email addresses. Does not narrow.
    Emails,
    /// An existing local path. Narrows to the expanded form.
    Path,
    /// An existing local regular file. Narrows to the expanded form.
    File,
    /// An existing local directory. Narrows to the expanded form.
    Folder,
    /// An extension option equals a value. Booleans arrive as `"1"` / `"0"`.
    Option { id: String, value: String },
}

/// A requirement plus whether it is negated with a leading `!`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub negated: bool,
    pub requirement: Requirement,
}

/// What the app can currently do, and what the extension is configured to.
pub struct Context<'a> {
    pub can_cut: bool,
    pub can_paste: bool,
    pub has_formatting: bool,
    pub html: Option<&'a str>,
    /// Option values by identifier. Callers must have already rendered booleans
    /// as `"1"` / `"0"`, which is the form `option-<id>=<value>` compares to.
    pub options: &'a HashMap<String, String>,
}

impl Default for Context<'static> {
    fn default() -> Self {
        static NONE: LazyOptions = LazyOptions;
        Self {
            can_cut: true,
            can_paste: true,
            has_formatting: false,
            html: None,
            options: NONE.get(),
        }
    }
}

struct LazyOptions;
impl LazyOptions {
    fn get(&self) -> &'static HashMap<String, String> {
        static EMPTY: std::sync::LazyLock<HashMap<String, String>> =
            std::sync::LazyLock::new(HashMap::new);
        &EMPTY
    }
}

/// Result of checking one requirement.
enum Outcome {
    Unmet,
    Met,
    /// Met, and the working text becomes this.
    Narrowed(String),
}

/// An ordered set of requirements, evaluated as a conjunction.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Requirements(Vec<Spec>);

impl Requirements {
    /// The implicit value when a config omits `requirements`.
    pub fn default_text() -> Self {
        Self(vec![Spec {
            negated: false,
            requirement: Requirement::Text,
        }])
    }

    pub fn specs(&self) -> &[Spec] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns true if this requirement set only requires general text/copy/formatting
    /// (no specialized data types like Url, Email, Path, or Options).
    pub fn is_unconditional_text(&self) -> bool {
        self.0.iter().all(|spec| {
            !spec.negated
                && matches!(
                    spec.requirement,
                    Requirement::Text
                        | Requirement::Cut
                        | Requirement::Formatting
                        | Requirement::Html
                )
        })
    }

    /// Checks only `option-*` requirements against `options`, ignoring selection text
    /// and runtime context (useful for static previews like the Overview toolbar).
    pub fn options_allow(&self, options: &HashMap<String, String>) -> bool {
        self.0.iter().all(|spec| match &spec.requirement {
            Requirement::Option { id, value } => {
                let matched = options.get(id).is_some_and(|v| v == value);
                matched != spec.negated
            }
            _ => true,
        })
    }

    /// Returns true when this requirement set can match in deferred mode, where
    /// selected text is not read yet while `options`, `can_paste`, and `can_cut` are known.
    pub fn matches_deferred(&self, ctx: &Context) -> bool {
        self.0.iter().all(|spec| match &spec.requirement {
            Requirement::Text | Requirement::Formatting | Requirement::Html => !spec.negated,
            Requirement::Paste => ctx.can_paste != spec.negated,
            Requirement::Cut => ctx.can_cut != spec.negated,
            Requirement::Option { id, value } => {
                let matched = ctx.options.get(id).is_some_and(|v| v == value);
                matched != spec.negated
            }
            Requirement::Url
            | Requirement::Urls
            | Requirement::IsUrl
            | Requirement::Email
            | Requirement::Emails
            | Requirement::Path
            | Requirement::File
            | Requirement::Folder => false,
        })
    }

    /// Parse the raw strings, collecting a warning for anything unrecognised.
    ///
    /// An unknown requirement makes the action never match. Hiding an action is
    /// recoverable; showing one whose precondition was silently dropped is not
    /// — it could paste into the wrong place or fire against the wrong text.
    pub fn parse<S: AsRef<str>>(values: &[S]) -> (Self, Vec<String>) {
        let mut specs = Vec::with_capacity(values.len());
        let mut warnings = Vec::new();

        for raw in values {
            let raw = raw.as_ref().trim();
            let (negated, body) = match raw.strip_prefix('!') {
                Some(rest) => (true, rest.trim()),
                None => (false, raw),
            };

            match parse_one(&body.to_ascii_lowercase()) {
                Parsed::Known(requirement) => specs.push(Spec {
                    negated,
                    requirement,
                }),
                Parsed::Legacy(requirement, note) => {
                    warnings.push(note);
                    specs.push(Spec {
                        negated,
                        requirement,
                    });
                }
                Parsed::Unknown => {
                    warnings.push(format!(
                        "unknown requirement {raw:?}; the action will never appear"
                    ));
                    specs.push(Spec {
                        negated: false,
                        requirement: Requirement::Option {
                            id: String::new(),
                            value: "\u{0}never".into(),
                        },
                    });
                }
            }
        }

        (Self(specs), warnings)
    }

    /// Evaluate against a selection, returning the narrowed text.
    ///
    /// `None` means the action should not appear at all.
    pub fn evaluate(&self, text: &str, ctx: &Context) -> Option<String> {
        let mut working = text.to_string();

        for spec in &self.0 {
            let outcome = check(&spec.requirement, &working, ctx);
            match (spec.negated, outcome) {
                // A negated requirement asserts absence, so it deliberately
                // does not narrow: there is nothing it matched to narrow to.
                (true, Outcome::Unmet) => {}
                (true, _) => return None,
                (false, Outcome::Unmet) => return None,
                (false, Outcome::Met) => {}
                (false, Outcome::Narrowed(narrowed)) => working = narrowed,
            }
        }

        Some(working)
    }
}

enum Parsed {
    Known(Requirement),
    /// Recognised, but not part of any documented vocabulary.
    Legacy(Requirement, String),
    Unknown,
}

fn parse_one(lower: &str) -> Parsed {
    use Requirement::*;

    if let Some(rest) = lower.strip_prefix("option-") {
        return match rest.split_once('=') {
            Some((id, value)) => Parsed::Known(Option {
                id: id.to_string(),
                value: value.to_string(),
            }),
            None => Parsed::Unknown,
        };
    }

    match lower {
        "text" => Parsed::Known(Text),
        // Documented as a synonym kept for backward compatibility.
        "copy" => Parsed::Known(Text),
        "cut" => Parsed::Known(Cut),
        "paste" => Parsed::Known(Paste),
        "formatting" => Parsed::Known(Formatting),
        "html" | "markdown" => Parsed::Known(Html),
        "url" => Parsed::Known(Url),
        "isurl" => Parsed::Known(IsUrl),
        "urls" => Parsed::Known(Urls),
        "email" => Parsed::Known(Email),
        "emails" => Parsed::Known(Emails),
        "path" => Parsed::Known(Path),
        "file" => Parsed::Known(File),
        "folder" | "dir" | "directory" => Parsed::Known(Folder),
        // Present in five shipped PopClip extensions but in none of its docs.
        // Treated as the documented equivalents, with a warning so the guess is
        // visible rather than silent.
        "httpurl" => Parsed::Legacy(
            Url,
            "requirement \"httpurl\" is undocumented; treating it as \"url\"".into(),
        ),
        "httpurls" => Parsed::Legacy(
            Urls,
            "requirement \"httpurls\" is undocumented; treating it as \"urls\"".into(),
        ),
        _ => Parsed::Unknown,
    }
}

fn clean_path_candidate(text: &str) -> &str {
    text.trim().trim_matches(['"', '\'', '`']).trim()
}

fn check(requirement: &Requirement, text: &str, ctx: &Context) -> Outcome {
    use Requirement::*;

    let met = |b: bool| if b { Outcome::Met } else { Outcome::Unmet };

    match requirement {
        Text => met(!text.trim().is_empty()),
        Cut => met(!text.trim().is_empty() && ctx.can_cut),
        Paste => met(ctx.can_paste),
        Formatting => met(ctx.has_formatting),
        Html => met(ctx.html.is_some_and(|h| !h.trim().is_empty())),

        Url => match detect::find_urls(text).as_slice() {
            [one] => Outcome::Narrowed(detect::normalize_validated_url(one)),
            _ => Outcome::Unmet,
        },
        IsUrl => {
            if detect::is_only_url(text) {
                Outcome::Narrowed(detect::normalize_validated_url(text.trim()))
            } else {
                Outcome::Unmet
            }
        }
        Urls => met(!detect::find_urls(text).is_empty()),

        Email => match detect::find_emails(text).as_slice() {
            [one] => Outcome::Narrowed((*one).to_string()),
            _ => Outcome::Unmet,
        },
        Emails => met(!detect::find_emails(text).is_empty()),

        Path => {
            let expanded = detect::expand_path(clean_path_candidate(text));
            if detect::path_exists(&expanded) {
                Outcome::Narrowed(expanded)
            } else {
                Outcome::Unmet
            }
        }
        File => {
            let expanded = detect::expand_path(clean_path_candidate(text));
            if detect::path_is_file(&expanded) {
                Outcome::Narrowed(expanded)
            } else {
                Outcome::Unmet
            }
        }
        Folder => {
            let expanded = detect::expand_path(clean_path_candidate(text));
            if detect::path_is_dir(&expanded) {
                Outcome::Narrowed(expanded)
            } else {
                Outcome::Unmet
            }
        }

        Option { id, value } => met(ctx.options.get(id).is_some_and(|v| v == value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context<'static> {
        Context::default()
    }

    fn opts(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn parse(values: &[&str]) -> Requirements {
        let (r, warnings) = Requirements::parse(values);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        r
    }

    #[test]
    fn text_is_the_implicit_default() {
        let r = Requirements::default_text();
        assert_eq!(r.evaluate("hello", &ctx()).as_deref(), Some("hello"));
        assert_eq!(r.evaluate("   ", &ctx()), None);
    }

    #[test]
    fn empty_requirements_always_match() {
        let r = parse(&[]);
        assert_eq!(r.evaluate("", &ctx()).as_deref(), Some(""));
    }

    /// The headline behaviour: a requirement rewrites the text the action sees.
    #[test]
    fn url_narrows_and_adds_a_scheme() {
        let r = parse(&["url"]);
        assert_eq!(
            r.evaluate("去看看 apple.com 吧", &ctx()).as_deref(),
            Some("https://apple.com")
        );
    }

    #[test]
    fn url_requires_exactly_one() {
        let r = parse(&["url"]);
        assert_eq!(r.evaluate("a.com and b.com", &ctx()), None);
        assert_eq!(r.evaluate("no links here", &ctx()), None);
    }

    #[test]
    fn urls_accepts_several_and_does_not_narrow() {
        let r = parse(&["urls"]);
        assert_eq!(
            r.evaluate("a.com and b.com", &ctx()).as_deref(),
            Some("a.com and b.com")
        );
    }

    #[test]
    fn isurl_demands_the_whole_selection() {
        let r = parse(&["isurl"]);
        assert_eq!(
            r.evaluate("  apple.com ", &ctx()).as_deref(),
            Some("https://apple.com")
        );
        assert_eq!(r.evaluate("go to apple.com", &ctx()), None);
    }

    #[test]
    fn email_narrows_to_the_address() {
        let r = parse(&["email"]);
        assert_eq!(
            r.evaluate("mail me at a@b.com please", &ctx()).as_deref(),
            Some("a@b.com")
        );
    }

    #[test]
    fn path_narrows_to_the_expanded_form() {
        let temp = std::env::temp_dir();
        let sep = std::path::MAIN_SEPARATOR;
        let dot_seg = format!("{sep}.{sep}");
        let messy = format!("{}{dot_seg}", temp.display());
        let r = parse(&["path"]);
        let got = r.evaluate(&messy, &ctx()).expect("temp dir exists");
        assert!(!got.contains(&dot_seg), "should have collapsed: {got}");
    }

    #[test]
    fn path_requires_the_file_to_exist() {
        let r = parse(&["path"]);
        assert_eq!(r.evaluate(r"C:\nope\nope\nope", &ctx()), None);
    }

    #[test]
    fn negation_inverts_without_narrowing() {
        let r = parse(&["!isurl"]);
        // Not a URL, so the negated requirement passes and text is untouched.
        assert_eq!(
            r.evaluate("just words", &ctx()).as_deref(),
            Some("just words")
        );
        assert_eq!(r.evaluate("https://a.com", &ctx()), None);
    }

    #[test]
    fn requirements_are_conjunctive() {
        let r = parse(&["text", "url"]);
        assert_eq!(
            r.evaluate("see apple.com", &ctx()).as_deref(),
            Some("https://apple.com")
        );
        assert_eq!(r.evaluate("   ", &ctx()), None);
    }

    #[test]
    fn cut_and_paste_consult_the_app() {
        let mut c = ctx();
        c.can_cut = false;
        assert_eq!(parse(&["cut"]).evaluate("x", &c), None);

        c.can_cut = true;
        assert_eq!(parse(&["cut"]).evaluate("x", &c).as_deref(), Some("x"));

        c.can_paste = false;
        assert_eq!(parse(&["paste"]).evaluate("x", &c), None);
    }

    #[test]
    fn option_gating_compares_strings() {
        let options = opts(&[("bold", "1"), ("style", "compact")]);
        let c = Context {
            options: &options,
            ..Context::default()
        };

        assert!(parse(&["option-bold=1"]).evaluate("x", &c).is_some());
        assert!(parse(&["option-bold=0"]).evaluate("x", &c).is_none());
        assert!(parse(&["option-style=compact"]).evaluate("x", &c).is_some());
        assert!(parse(&["option-missing=1"]).evaluate("x", &c).is_none());
    }

    #[test]
    fn copy_is_a_synonym_for_text() {
        assert_eq!(parse(&["copy"]).specs()[0].requirement, Requirement::Text);
    }

    #[test]
    fn undocumented_httpurl_maps_to_url_with_a_warning() {
        let (r, warnings) = Requirements::parse(&["httpurl"]);
        assert_eq!(r.specs()[0].requirement, Requirement::Url);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("httpurl"));
    }

    /// Silently ignoring an unrecognised requirement would show an action whose
    /// precondition was dropped, so it is made unsatisfiable instead.
    #[test]
    fn unknown_requirement_hides_the_action() {
        let (r, warnings) = Requirements::parse(&["nonsense"]);
        assert_eq!(warnings.len(), 1);
        assert_eq!(r.evaluate("anything", &ctx()), None);
    }

    #[test]
    fn malformed_option_requirement_is_unknown() {
        let (_, warnings) = Requirements::parse(&["option-noequals"]);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn parsing_tolerates_whitespace_and_case() {
        let r = parse(&["  URL  ", "! ISURL "]);
        assert_eq!(r.specs()[0].requirement, Requirement::Url);
        assert!(r.specs()[1].negated);
        assert_eq!(r.specs()[1].requirement, Requirement::IsUrl);
    }

    #[test]
    fn options_allow_and_matches_deferred_evaluate_context_and_options() {
        let r = parse(&["text", "paste", "option-mode=1", "!option-hide=1"]);
        let ok_opts = opts(&[("mode", "1"), ("hide", "0")]);
        let bad_opts = opts(&[("mode", "0"), ("hide", "0")]);
        let hidden_opts = opts(&[("mode", "1"), ("hide", "1")]);

        assert!(r.options_allow(&ok_opts));
        assert!(!r.options_allow(&bad_opts));
        assert!(!r.options_allow(&hidden_opts));

        let editable_ok = Context {
            can_paste: true,
            can_cut: true,
            options: &ok_opts,
            ..Context::default()
        };
        let readonly_ok = Context {
            can_paste: false,
            can_cut: false,
            options: &ok_opts,
            ..Context::default()
        };
        let editable_bad = Context {
            can_paste: true,
            can_cut: true,
            options: &bad_opts,
            ..Context::default()
        };
        assert!(r.matches_deferred(&editable_ok));
        assert!(!r.matches_deferred(&readonly_ok));
        assert!(!r.matches_deferred(&editable_bad));

        // Specialized data requirements cannot match before text is read.
        assert!(!parse(&["url"]).matches_deferred(&editable_ok));
        assert!(!parse(&["email"]).matches_deferred(&editable_ok));
        assert!(!parse(&["path"]).matches_deferred(&editable_ok));
        assert!(!parse(&["file"]).matches_deferred(&editable_ok));
        assert!(!parse(&["folder"]).matches_deferred(&editable_ok));
        assert!(parse(&["cut"]).matches_deferred(&editable_ok));
        assert!(!parse(&["cut"]).matches_deferred(&readonly_ok));
    }

    #[test]
    fn file_and_folder_requirements_distinguish_and_trim() {
        let dir = std::env::temp_dir().join(format!("mioclip_req_path_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("demo.txt");
        std::fs::write(&file, b"hello").unwrap();

        let wrapped_file = format!("  `{}`  ", file.display());
        let wrapped_dir = format!("  \"{}\"  ", dir.display());

        assert!(parse(&["file"]).evaluate(&wrapped_file, &ctx()).is_some());
        assert!(parse(&["folder"]).evaluate(&wrapped_file, &ctx()).is_none());
        assert!(parse(&["folder"]).evaluate(&wrapped_dir, &ctx()).is_some());
        assert!(parse(&["dir"]).evaluate(&wrapped_dir, &ctx()).is_some());
        assert!(
            parse(&["directory"])
                .evaluate(&wrapped_dir, &ctx())
                .is_some()
        );
        assert!(parse(&["file"]).evaluate(&wrapped_dir, &ctx()).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
