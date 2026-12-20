//! Parser for on-screen installable `# popclip` / `# mioclip` YAML snippets
//! and `// #popclip` / `// #mioclip` JavaScript module snippets.

use serde_json::Value;

use crate::config;
use crate::model::{ActionKind, Extension};

/// A validated snippet ready to be staged as a `.mioclipext` package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSnippet {
    pub name: String,
    pub identifier: Option<String>,
    pub config_yaml: String,
    pub module_js: Option<String>,
}

/// Attempts to parse a `# popclip` / `# mioclip` YAML snippet or a
/// `// #popclip` / `// #mioclip` JavaScript module snippet from selected text.
/// Returns `None` rapidly if the selection does not start with a snippet marker.
pub fn parse_snippet(raw: &str) -> Option<ParsedSnippet> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 256 * 1024 {
        return None;
    }
    let first_line = trimmed.lines().next()?.trim();
    let low = first_line.to_ascii_lowercase();

    if is_yaml_marker(&low) {
        return parse_yaml_snippet(trimmed);
    }
    if is_js_marker(&low) {
        return parse_js_snippet(trimmed);
    }
    None
}

fn is_yaml_marker(low: &str) -> bool {
    matches!(low, "# popclip" | "#popclip" | "# mioclip" | "#mioclip")
        || low.starts_with("# popclip ")
        || low.starts_with("#popclip ")
        || low.starts_with("# mioclip ")
        || low.starts_with("#mioclip ")
}

fn is_js_marker(low: &str) -> bool {
    matches!(
        low,
        "// #popclip"
            | "// # popclip"
            | "//#popclip"
            | "// #mioclip"
            | "// # mioclip"
            | "//#mioclip"
    ) || low.starts_with("// #popclip ")
        || low.starts_with("// # popclip ")
        || low.starts_with("// #mioclip ")
        || low.starts_with("// # mioclip ")
}

fn has_runnable_action(ext: &Extension) -> bool {
    ext.actions
        .iter()
        .any(|a| !matches!(a.kind, ActionKind::Unsupported { .. }))
}

fn parse_yaml_snippet(trimmed: &str) -> Option<ParsedSnippet> {
    let loaded = config::parse_str(trimmed, config::Format::Yaml, "snippet").ok()?;
    let built = Extension::from_value(&loaded.value).ok()?;
    if !has_runnable_action(&built.extension) {
        return None;
    }
    Some(ParsedSnippet {
        name: built.extension.name,
        identifier: built.extension.identifier,
        config_yaml: trimmed.to_owned(),
        module_js: None,
    })
}

fn parse_js_snippet(trimmed: &str) -> Option<ParsedSnippet> {
    let mut lines = trimmed.lines();
    let _marker = lines.next()?;

    let mut header_lines: Vec<String> = Vec::new();
    let mut body_lines: Vec<&str> = Vec::new();
    let mut in_header = true;

    for line in lines {
        if in_header {
            let t = line.trim_start();
            if let Some(after) = t.strip_prefix("//") {
                let content = after.strip_prefix(' ').unwrap_or(after);
                header_lines.push(content.to_owned());
                continue;
            }
            in_header = false;
        }
        body_lines.push(line);
    }

    let js_body = if body_lines.iter().any(|l| !l.trim().is_empty()) {
        body_lines.join("\n")
    } else {
        return None;
    };

    let header_raw = header_lines.join("\n");
    let header_trimmed = header_raw.trim();

    let mut config_val = if header_trimmed.is_empty() {
        Value::Object(serde_json::Map::new())
    } else if let Ok(loaded) = config::parse_str(header_trimmed, config::Format::Yaml, "snippet") {
        loaded.value
    } else if let Ok(loaded) = config::parse_str(header_trimmed, config::Format::Json, "snippet") {
        loaded.value
    } else {
        Value::Object(serde_json::Map::new())
    };

    let obj = config_val.as_object_mut()?;
    if !obj.contains_key("name")
        && let Some(inferred) = infer_js_name(&js_body)
    {
        obj.insert("name".into(), Value::String(inferred));
    }
    if !obj.contains_key("module") {
        obj.insert("module".into(), Value::String("module.js".into()));
    }

    let mut yaml = String::new();
    for (k, v) in obj.iter() {
        if let Ok(serialized) = serde_json::to_string(v) {
            yaml.push_str(&format!("{k}: {serialized}\n"));
        }
    }

    let built = Extension::from_value(&config_val).ok()?;
    if !has_runnable_action(&built.extension) {
        return None;
    }

    Some(ParsedSnippet {
        name: built.extension.name,
        identifier: built.extension.identifier,
        config_yaml: yaml,
        module_js: Some(js_body),
    })
}

fn infer_js_name(js: &str) -> Option<String> {
    let idx = js.find("name")?;
    let rest = js[idx + 4..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &rest[1..];
    let end = inner.find(quote)?;
    let candidate = inner[..end].trim();
    (!candidate.is_empty() && candidate.len() <= 64).then(|| candidate.to_owned())
}

#[cfg(test)]
mod tests {
    use super::parse_snippet;

    #[test]
    fn parses_yaml_popclip_and_mioclip_snippets() {
        let yaml = "# popclip\nname: Say Hi\nicon: text:Hi\njavascript: return 'hi';\n";
        let got = parse_snippet(yaml).unwrap();
        assert_eq!(got.name, "Say Hi");
        assert!(got.module_js.is_none());

        let mio = "# mioclip\nname: Upper\njavascript: return mioclip.input.text.toUpperCase();\nafter: paste-result\n";
        assert_eq!(parse_snippet(mio).unwrap().name, "Upper");
    }

    #[test]
    fn parses_js_module_snippets_with_json_or_yaml_headers() {
        let json_hdr = r#"// #popclip
// { name: Calc, entitlements: [dynamic] }
exports.actions = (input) => [{ title: input.text, code: () => popclip.copyText(input.text) }];
"#;
        let got = parse_snippet(json_hdr).unwrap();
        assert_eq!(got.name, "Calc");
        assert!(got.config_yaml.contains("module.js"));
        assert!(got.module_js.unwrap().contains("exports.actions"));

        let yaml_hdr = "// #mioclip\n// name: Dyn Demo\n// icon: sparkles\n// entitlements: [dynamic]\ndefineExtension({ actions: (input) => [] });\n";
        let got2 = parse_snippet(yaml_hdr).unwrap();
        assert_eq!(got2.name, "Dyn Demo");
        assert!(got2.module_js.unwrap().contains("defineExtension"));
    }

    #[test]
    fn ignores_regular_text() {
        assert!(parse_snippet("Hello world").is_none());
        assert!(parse_snippet("// regular comment\nconst x = 1;").is_none());
    }
}
