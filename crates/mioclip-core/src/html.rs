//! Minimal zero-dependency HTML-to-Markdown converter for clipboard `CF_HTML` selections.

/// Converts a UTF-8 HTML fragment (such as a browser or Word clipboard selection)
/// into clean Markdown text.
pub fn html_to_markdown(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut list_stack: Vec<ListKind> = Vec::new();
    let mut link_hrefs: Vec<String> = Vec::new();
    let mut in_pre = false;
    let mut in_code = false;
    let mut in_skip = 0usize; // <script> / <style> nesting
    let mut pos = 0usize;
    let bytes = html.as_bytes();

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            let Some(rel_end) = html[pos + 1..].find('>') else {
                break;
            };
            let tag_raw = html[pos + 1..pos + 1 + rel_end].trim();
            pos += rel_end + 2;

            // Skip HTML comments
            if tag_raw.starts_with("!--") {
                continue;
            }

            let is_close = tag_raw.starts_with('/');
            let body = if is_close {
                tag_raw[1..].trim()
            } else {
                tag_raw.trim_end_matches('/').trim()
            };
            let name_end = body
                .find(|c: char| c.is_ascii_whitespace() || c == '/')
                .unwrap_or(body.len());
            let tag = body[..name_end].to_ascii_lowercase();
            let attrs = if name_end < body.len() {
                &body[name_end..]
            } else {
                ""
            };

            match tag.as_str() {
                "script" | "style" | "head" | "noscript" => {
                    if is_close {
                        in_skip = in_skip.saturating_sub(1);
                    } else if !tag_raw.ends_with('/') {
                        in_skip += 1;
                    }
                }
                _ if in_skip > 0 => {}
                "br" => out.push('\n'),
                "hr" => {
                    ensure_block_break(&mut out);
                    out.push_str("---\n\n");
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let level = (tag.as_bytes()[1] - b'0') as usize;
                    if is_close {
                        ensure_block_break(&mut out);
                    } else {
                        ensure_block_break(&mut out);
                        for _ in 0..level {
                            out.push('#');
                        }
                        out.push(' ');
                    }
                }
                "p" | "div" | "section" | "article" | "header" | "footer" | "tr" => {
                    if is_close {
                        ensure_block_break(&mut out);
                    } else if !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                }
                "blockquote" => {
                    if is_close {
                        ensure_block_break(&mut out);
                    } else {
                        ensure_block_break(&mut out);
                        out.push_str("> ");
                    }
                }
                "ul" => {
                    if is_close {
                        list_stack.pop();
                        if list_stack.is_empty() {
                            ensure_block_break(&mut out);
                        }
                    } else {
                        if list_stack.is_empty() && !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        list_stack.push(ListKind::Unordered);
                    }
                }
                "ol" => {
                    if is_close {
                        list_stack.pop();
                        if list_stack.is_empty() {
                            ensure_block_break(&mut out);
                        }
                    } else {
                        if list_stack.is_empty() && !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        list_stack.push(ListKind::Ordered(1));
                    }
                }
                "li" => {
                    if is_close {
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                    } else {
                        if !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        let indent = list_stack.len().saturating_sub(1) * 2;
                        for _ in 0..indent {
                            out.push(' ');
                        }
                        match list_stack.last_mut() {
                            Some(ListKind::Ordered(n)) => {
                                out.push_str(&format!("{n}. "));
                                *n += 1;
                            }
                            _ => out.push_str("- "),
                        }
                    }
                }
                "pre" => {
                    if is_close {
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push_str("```\n\n");
                        in_pre = false;
                    } else {
                        ensure_block_break(&mut out);
                        out.push_str("```\n");
                        in_pre = true;
                    }
                }
                "code" => {
                    if !in_pre {
                        out.push('`');
                    }
                    in_code = !is_close;
                }
                "strong" | "b" => out.push_str("**"),
                "em" | "i" => out.push('*'),
                "del" | "s" | "strike" => out.push_str("~~"),
                "a" => {
                    if is_close {
                        if let Some(href) = link_hrefs.pop() {
                            if !href.is_empty() {
                                out.push_str("](");
                                out.push_str(&href);
                                out.push(')');
                            }
                        }
                    } else {
                        let href = attr_value(attrs, "href").unwrap_or_default();
                        if !href.is_empty() {
                            out.push('[');
                        }
                        link_hrefs.push(href);
                    }
                }
                "img" if !is_close => {
                    let src = attr_value(attrs, "src").unwrap_or_default();
                    let alt = attr_value(attrs, "alt").unwrap_or_default();
                    if !src.is_empty() {
                        out.push_str(&format!("![{alt}]({src})"));
                    }
                }
                "td" | "th" if is_close => out.push_str(" | "),
                _ => {}
            }
            continue;
        }

        let next_lt = html[pos..].find('<').map_or(html.len(), |i| pos + i);
        let chunk = &html[pos..next_lt];
        pos = next_lt;
        if in_skip > 0 {
            continue;
        }
        let decoded = decode_entities(chunk);
        if in_pre || in_code {
            out.push_str(&decoded);
        } else {
            collapse_whitespace_into(&decoded, &mut out);
        }
    }

    normalize_blank_lines(&out)
}

#[derive(Debug, Clone, Copy)]
enum ListKind {
    Unordered,
    Ordered(usize),
}

fn ensure_block_break(out: &mut String) {
    if out.is_empty() {
        return;
    }
    if out.ends_with("\n\n") {
        return;
    }
    if out.ends_with('\n') {
        out.push('\n');
    } else {
        out.push_str("\n\n");
    }
}

fn collapse_whitespace_into(s: &str, out: &mut String) {
    let mut prev_ws = out.is_empty() || out.ends_with([' ', '\n', '\t']);
    for ch in s.chars() {
        if ch.is_whitespace() && ch != '\u{00A0}' {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(if ch == '\u{00A0}' { ' ' } else { ch });
            prev_ws = false;
        }
    }
}

fn normalize_blank_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut blank_run = 0usize;
    for line in s.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() {
            blank_run += 1;
            if blank_run == 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    out.trim().to_owned()
}

fn attr_value(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let needle = format!("{name}=");
    let idx = lower.find(&needle)?;
    let rest = attrs[idx + needle.len()..].trim_start();
    let raw = if let Some(after_q) = rest.strip_prefix('"') {
        after_q.split('"').next()?
    } else if let Some(after_q) = rest.strip_prefix('\'') {
        after_q.split('\'').next()?
    } else {
        rest.split_whitespace().next()?
    };
    Some(decode_entities(raw))
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < s.len() {
        if s.as_bytes()[i] == b'&'
            && let Some(semi_rel) = s[i + 1..].find(';')
            && semi_rel <= 12
        {
            let entity = &s[i + 1..i + 1 + semi_rel];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                i += semi_rel + 2;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::html_to_markdown;

    #[test]
    fn converts_headings_inline_links_lists_and_entities() {
        let html = r#"<style>.x{color:red}</style><h1>Title</h1><p>Hello <b>world</b> &amp; <a href="https://example.com?a=1&amp;b=2">Docs</a></p><ul><li>One</li><li>Two</li></ul><pre><code>let x = 1 &lt; 2;</code></pre>"#;
        let md = html_to_markdown(html);
        assert!(md.contains("# Title"));
        assert!(md.contains("Hello **world** & [Docs](https://example.com?a=1&b=2)"));
        assert!(md.contains("- One\n- Two"));
        assert!(md.contains("```\nlet x = 1 < 2;\n```"));
        assert!(!md.contains("color:red"));
    }

    #[test]
    fn converts_ordered_list_blockquote_and_image() {
        let html = r#"<blockquote>Quote</blockquote><ol><li>First</li><li>Second</li></ol><img src="https://x.test/a.png" alt="Logo">"#;
        let md = html_to_markdown(html);
        assert!(md.contains("> Quote"));
        assert!(md.contains("1. First\n2. Second"));
        assert!(md.contains("![Logo](https://x.test/a.png)"));
    }
}
