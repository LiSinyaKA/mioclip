//! Run the parser over the real PopClip extension corpus.
//!
//! The point is not to pass — it is to find out precisely where we fall short,
//! and to keep that number visible as the model fills in. Hand-written test
//! cases confirm what we already thought; 217 configs written by other people
//! over a decade tell us what we got wrong.
//!
//!     cargo run -p mioclip-ext --example corpus [path-to-source-dir]

use std::collections::BTreeMap;
use std::path::PathBuf;

use mioclip_ext::config::{self, Format};
use mioclip_ext::model::{ActionKind, Extension};
use mioclip_ext::{Matcher, Requirements, compile_extension};
use serde_json::Value;

/// Top-level keys the model knows about, per docs/REQUIREMENTS.md.
const KNOWN_TOP_LEVEL: &[&str] = &[
    // identity and metadata
    "name",
    "icon",
    "identifier",
    "description",
    "macos version",
    "popclip version",
    "module",
    "language",
    "entitlements",
    "options",
    "show as",
    "auth service label",
    "offers multiple instances",
    // actions
    "action",
    "actions",
    "submenu",
    // action fields, valid at top level as defaults
    "title",
    "requirements",
    "regex",
    "excluded apps",
    "required apps",
    "before",
    "after",
    "app",
    "apps",
    "stay visible",
    "capture html",
    "capture rtf",
    "restore pasteboard",
    // action types
    "url",
    "clean query",
    "spaces as plus",
    "key combo",
    "key combos",
    "shell script",
    "shell script file",
    "interpreter",
    "stdin",
    "javascript",
    "javascript file",
    "applescript",
    "applescript file",
    "applescript call",
    "service name",
    "shortcut name",
    // icon transforms
    "preserve color",
    "preserve aspect",
    "flip x",
    "flip y",
    "move x",
    "move y",
    "scale",
    "rotate",
    "square",
    "circle",
    "search",
    "strike",
    "filled",
    "monospaced",
];

#[derive(Default)]
struct Tally {
    ok: usize,
    failed: usize,
    failures: Vec<String>,
}

fn main() {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".ref/popclip/source"));

    if !root.is_dir() {
        eprintln!("corpus not found at {}", root.display());
        eprintln!("expected the PopClip extensions checkout; pass a path to override");
        std::process::exit(1);
    }

    let mut by_format: BTreeMap<String, Tally> = BTreeMap::new();
    let mut unsupported = 0usize;
    let mut top_level_keys: BTreeMap<String, usize> = BTreeMap::new();
    let mut unknown_keys: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut requirement_warnings: Vec<String> = Vec::new();
    let mut regex_total = 0usize;
    let mut regex_failed: Vec<String> = Vec::new();
    let mut config_warnings: Vec<String> = Vec::new();
    let mut model_ok = 0usize;
    let mut model_failed: Vec<String> = Vec::new();
    let mut compile_ok = 0usize;
    let mut compile_failed: Vec<String> = Vec::new();
    let mut compile_warnings: Vec<String> = Vec::new();
    let mut kinds: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut unsupported_reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut model_warnings: Vec<String> = Vec::new();

    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .expect("read corpus dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();

    for dir in &dirs {
        let bundle = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?")
            .to_string();

        // Module-based extensions carry their config in a comment header inside
        // a .js/.ts file. Not yet implemented; counted separately so the pass
        // rate below is not quietly inflated by pretending they do not exist.
        if !has_supported_config(dir) {
            unsupported += 1;
            continue;
        }

        match config::load_package(dir) {
            Ok(loaded) => {
                let key = format!("{:?}", loaded.format);
                by_format.entry(key).or_default().ok += 1;

                for w in &loaded.warnings {
                    config_warnings.push(format!("{bundle}: {w}"));
                }

                if let Value::Object(map) = &loaded.value {
                    for k in map.keys() {
                        *top_level_keys.entry(k.clone()).or_default() += 1;
                        if !KNOWN_TOP_LEVEL.contains(&k.as_str()) {
                            unknown_keys
                                .entry(k.clone())
                                .or_default()
                                .push(bundle.clone());
                        }
                    }
                }

                check_rules(
                    &loaded.value,
                    &bundle,
                    &mut requirement_warnings,
                    &mut regex_total,
                    &mut regex_failed,
                );

                match Extension::from_value(&loaded.value) {
                    Ok(built) => {
                        model_ok += 1;
                        for action in &built.extension.actions {
                            let label = match &action.kind {
                                ActionKind::Url { .. } => "url",
                                ActionKind::KeyCombo { .. } => "key combo",
                                ActionKind::Shell { .. } => "shell script",
                                ActionKind::JavaScript { .. } => "javascript",
                                ActionKind::Builtin { .. } => "builtin",
                                ActionKind::Module { .. } => "js module",
                                ActionKind::Display => "display only",
                                ActionKind::Submenu { .. } => "submenu",
                                ActionKind::Separator => "separator",
                                ActionKind::Unsupported { kind, .. } => {
                                    *unsupported_reasons.entry(kind).or_default() += 1;
                                    "unsupported"
                                }
                            };
                            *kinds.entry(label).or_default() += 1;
                        }

                        // The stage after the model: regexes compiled, key
                        // combos translated to Windows chords, flags resolved.
                        // This is where a Mac key code with no counterpart here
                        // shows up, so it has to run against the real corpus
                        // rather than only against combos we thought of.
                        match compile_extension(&built.extension) {
                            Ok(compiled) => {
                                compile_ok += 1;
                                for w in compiled.warnings {
                                    compile_warnings.push(format!("{bundle}: {w}"));
                                }
                            }
                            Err(e) => compile_failed.push(format!("{bundle}: {e}")),
                        }

                        for w in built.warnings {
                            model_warnings.push(format!("{bundle}: {w}"));
                        }
                    }
                    Err(e) => model_failed.push(format!("{bundle}: {e}")),
                }
            }
            Err(e) => {
                let key = guess_format(dir);
                let tally = by_format.entry(key).or_default();
                tally.failed += 1;
                tally.failures.push(format!("{bundle}: {e}"));
            }
        }
    }

    report(
        dirs.len(),
        unsupported,
        &by_format,
        &top_level_keys,
        &unknown_keys,
        &config_warnings,
        &requirement_warnings,
        regex_total,
        &regex_failed,
    );

    println!(
        "
--- typed model ---"
    );
    println!("built {model_ok}, failed {}", model_failed.len());
    for f in &model_failed {
        println!("  FAIL {f}");
    }

    println!(
        "
--- runtime compile ---"
    );
    println!("compiled {compile_ok}, failed {}", compile_failed.len());
    for f in &compile_failed {
        println!("  FAIL {f}");
    }
    if compile_warnings.is_empty() {
        println!("no translation warnings");
    } else {
        for w in &compile_warnings {
            println!("  {w}");
        }
    }

    println!(
        "
--- action types ---"
    );
    let total_actions: usize = kinds.values().sum();
    let mut sorted: Vec<_> = kinds.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));
    for (kind, n) in sorted {
        let pct = 100.0 * *n as f64 / total_actions.max(1) as f64;
        println!("  {kind:<14} {n:>4}  {pct:>5.1}%");
    }
    println!("  {:<14} {total_actions:>4}", "total");

    if !unsupported_reasons.is_empty() {
        println!(
            "
--- why unsupported ---"
        );
        for (kind, n) in &unsupported_reasons {
            println!("  {kind:<18} {n:>3}");
        }
    }

    println!(
        "
--- model warnings (first 12 of {}) ---",
        model_warnings.len()
    );
    for w in model_warnings.iter().take(12) {
        println!("  {w}");
    }
}

fn has_supported_config(dir: &std::path::Path) -> bool {
    ["Config.json", "Config.yaml", "Config.yml"]
        .iter()
        .any(|n| dir.join(n).is_file())
}

fn guess_format(dir: &std::path::Path) -> String {
    for (name, format) in [
        ("Config.json", Format::Json),
        ("Config.yaml", Format::Yaml),
        ("Config.yml", Format::Yaml),
    ] {
        if dir.join(name).is_file() {
            return format!("{format:?}");
        }
    }
    "Unknown".into()
}

/// Walk the config's actions and exercise the matching rules on each.
fn check_rules(
    value: &Value,
    bundle: &str,
    requirement_warnings: &mut Vec<String>,
    regex_total: &mut usize,
    regex_failed: &mut Vec<String>,
) {
    let mut scopes: Vec<&Value> = vec![value];
    for key in ["action", "actions", "submenu"] {
        match value.get(key) {
            Some(Value::Array(items)) => scopes.extend(items.iter()),
            Some(one @ Value::Object(_)) => scopes.push(one),
            _ => {}
        }
    }

    for scope in scopes {
        if let Some(Value::Array(values)) = scope.get("requirements") {
            let strings: Vec<String> = values
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let (_, warnings) = Requirements::parse(&strings);
            for w in warnings {
                requirement_warnings.push(format!("{bundle}: {w}"));
            }
        }

        if let Some(Value::String(pattern)) = scope.get("regex") {
            *regex_total += 1;
            if let Err(e) = Matcher::new(Requirements::default_text()).with_regex(pattern) {
                regex_failed.push(format!("{bundle}: {e}"));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn report(
    total: usize,
    unsupported: usize,
    by_format: &BTreeMap<String, Tally>,
    top_level_keys: &BTreeMap<String, usize>,
    unknown_keys: &BTreeMap<String, Vec<String>>,
    config_warnings: &[String],
    requirement_warnings: &[String],
    regex_total: usize,
    regex_failed: &[String],
) {
    println!("PopClip corpus: {total} bundles\n");

    println!("--- parsing ---");
    let (mut ok, mut failed) = (0, 0);
    for (format, tally) in by_format {
        println!(
            "{format:<8} ok {:>3}   failed {:>3}",
            tally.ok, tally.failed
        );
        ok += tally.ok;
        failed += tally.failed;
    }
    println!(
        "{:<8} {unsupported:>6}   (deprecated Config.plist + module headers)",
        "skipped"
    );
    println!("\nparsed {ok} of {} attempted", ok + failed);

    for tally in by_format.values() {
        for f in &tally.failures {
            println!("  FAIL {f}");
        }
    }

    println!("\n--- regexes ---");
    println!("{regex_total} compiled, {} failed", regex_failed.len());
    for f in regex_failed {
        println!("  FAIL {f}");
    }

    println!("\n--- requirement warnings ---");
    if requirement_warnings.is_empty() {
        println!("none");
    } else {
        for w in requirement_warnings {
            println!("  {w}");
        }
    }

    if !config_warnings.is_empty() {
        println!("\n--- config warnings ---");
        for w in config_warnings {
            println!("  {w}");
        }
    }

    println!("\n--- top-level keys not in the model ---");
    if unknown_keys.is_empty() {
        println!("none");
    } else {
        for (k, bundles) in unknown_keys {
            let sample: Vec<_> = bundles.iter().take(3).cloned().collect();
            let more = if bundles.len() > 3 {
                format!(" +{} more", bundles.len() - 3)
            } else {
                String::new()
            };
            println!(
                "  {k:<28} {:>3}x  {}{more}",
                bundles.len(),
                sample.join(", ")
            );
        }
    }

    println!("\n--- most common keys ---");
    let mut sorted: Vec<_> = top_level_keys.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (k, n) in sorted.iter().take(15) {
        println!("  {k:<28} {n:>3}");
    }
}
