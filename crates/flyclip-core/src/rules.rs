//! Rules engine for App & Website exclusions (Blacklist, Whitelist exceptions, Domain Wildcards).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

static REGEX_CACHE: LazyLock<Mutex<HashMap<String, Option<Arc<regex::Regex>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn get_or_compile_regex(pattern: &str) -> Option<Arc<regex::Regex>> {
    let mut cache = REGEX_CACHE.lock().unwrap();
    if let Some(re) = cache.get(pattern) {
        return re.clone();
    }
    let compiled = regex::Regex::new(pattern).ok().map(Arc::new);
    cache.insert(pattern.to_string(), compiled.clone());
    compiled
}

/// Case-insensitive search in a string collection without extra allocations.
#[inline]
pub fn contains_ignore_case(list: &[String], value: &str) -> bool {
    let v_clean = value.trim();
    list.iter()
        .any(|item| item.trim().eq_ignore_ascii_case(v_clean))
}

/// Checks if a process executable name matches any excluded application rule.
pub fn matches_excluded_app(process_name: &str, rules: &[String]) -> bool {
    if process_name.is_empty() || rules.is_empty() {
        return false;
    }

    let proc_clean = process_name.trim();
    let proc_stem = proc_clean.strip_suffix(".exe").unwrap_or(proc_clean);

    for rule in rules {
        let r = rule.trim();
        if r.is_empty() {
            continue;
        }

        let r_stem = r.strip_suffix(".exe").unwrap_or(r);

        // Wildcard match (e.g. *game*, steam*)
        if r.contains('*') || r.contains('?') {
            if glob_match(r, proc_clean) || glob_match(r, proc_stem) {
                return true;
            }
        } else {
            // Exact match (case-insensitive, tolerating with or without .exe)
            if proc_clean.eq_ignore_ascii_case(r)
                || proc_stem.eq_ignore_ascii_case(r_stem)
                || proc_clean.eq_ignore_ascii_case(&format!("{r_stem}.exe"))
            {
                return true;
            }
        }
    }

    false
}

/// Checks if a URL or Domain matches the excluded website rules.
pub fn is_url_excluded(raw_url: &str, rules: &[String]) -> bool {
    let url_trimmed = raw_url.trim();
    if url_trimmed.is_empty() || rules.is_empty() {
        return false;
    }

    let (target_host, full_no_scheme) = parse_url_components(url_trimmed);

    // 1. First pass: Whitelist Exceptions (`!` prefix)
    for rule in rules {
        let r = rule.trim();
        if let Some(exception_rule) = r.strip_prefix('!') {
            let exp = exception_rule.trim();
            if !exp.is_empty()
                && match_single_url_rule(exp, target_host, full_no_scheme, url_trimmed)
            {
                return false;
            }
        }
    }

    // 2. Second pass: Blacklist Rules
    for rule in rules {
        let r = rule.trim();
        if r.is_empty() || r.starts_with('!') {
            continue;
        }

        if match_single_url_rule(r, target_host, full_no_scheme, url_trimmed) {
            return true;
        }
    }

    false
}

/// Checks if an active browser page is excluded, consulting the detected URL
/// first, and falling back to matching against the browser window title.
pub fn is_browser_page_excluded(url: Option<&str>, window_title: &str, rules: &[String]) -> bool {
    if rules.is_empty() {
        return false;
    }

    // 1. If we have a URL from the browser, it is the most accurate source
    if let Some(u) = url {
        let u_clean = u.trim();
        if !u_clean.is_empty() {
            return is_url_excluded(u_clean, rules);
        }
    }

    // 2. Fallback: match rules against the browser window title
    let title_clean = window_title.trim();
    if title_clean.is_empty() {
        return false;
    }

    // Check whitelist exceptions first
    for rule in rules {
        let r = rule.trim();
        if let Some(exception_rule) = r.strip_prefix('!') {
            let exp = exception_rule.trim();
            let domain_part = exp
                .trim_start_matches("*.")
                .trim_start_matches('.')
                .split('/')
                .next()
                .unwrap_or(exp);
            let brand = domain_part.split('.').next().unwrap_or(domain_part);
            if !brand.is_empty() && title_contains_ignore_ascii_case(title_clean, brand) {
                return false;
            }
        }
    }

    // Check blacklist rules against title
    for rule in rules {
        let r = rule.trim();
        if r.is_empty() || r.starts_with('!') {
            continue;
        }
        let domain_part = r
            .trim_start_matches("*.")
            .trim_start_matches('.')
            .split('/')
            .next()
            .unwrap_or(r);

        // e.g. "github.com" or "figma.com"
        if title_contains_ignore_ascii_case(title_clean, domain_part) {
            return true;
        }

        // e.g. brand name like "github" from "github.com"
        let brand = domain_part.split('.').next().unwrap_or(domain_part);
        if brand.len() >= 3 && title_contains_ignore_ascii_case(title_clean, brand) {
            return true;
        }
    }

    false
}

#[inline]
fn title_contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h_bytes = haystack.as_bytes();
    let n_bytes = needle.as_bytes();
    if n_bytes.len() > h_bytes.len() {
        return false;
    }
    h_bytes
        .windows(n_bytes.len())
        .any(|w| w.eq_ignore_ascii_case(n_bytes))
}

/// Zero-allocation URL component parser returning borrowed string slices `(host, full_without_scheme)`.
#[inline]
fn parse_url_components(raw: &str) -> (&str, &str) {
    let clean = raw.trim();

    // Strip scheme
    let without_scheme = if let Some(idx) = clean.find("://") {
        &clean[idx + 3..]
    } else {
        clean
    };

    // Split host and path
    let host_part = if let Some(slash_idx) = without_scheme.find('/') {
        &without_scheme[..slash_idx]
    } else {
        without_scheme
    };

    // Strip port if present
    let host = if let Some(colon_idx) = host_part.find(':') {
        &host_part[..colon_idx]
    } else {
        host_part
    };

    (host, without_scheme)
}

fn match_single_url_rule(
    rule: &str,
    target_host: &str,
    full_no_scheme: &str,
    raw_url: &str,
) -> bool {
    let r = rule.trim();
    if r.is_empty() {
        return false;
    }

    // Regex rule (cached compilation)
    if let Some(pattern) = r.strip_prefix("regex:") {
        if let Some(re) = get_or_compile_regex(pattern.trim()) {
            return re.is_match(raw_url) || re.is_match(full_no_scheme);
        }
        return false;
    }

    // Path-based rule (e.g. figma.com/design/* or github.com/*/edit/*)
    let r_no_scheme = if let Some(idx) = r.find("://") {
        &r[idx + 3..]
    } else {
        r
    };

    if r_no_scheme.contains('/') && !r_no_scheme.ends_with('/') {
        let pattern = r_no_scheme.trim_end_matches('/');
        return glob_match(pattern, full_no_scheme) || glob_match(pattern, raw_url);
    }

    // Domain-level rule (e.g. figma.com, *.figma.com, www.figma.com)
    let domain_rule = r_no_scheme.trim_end_matches('/');

    // Wildcard subdomain: *.example.com or .example.com
    if let Some(root_domain) = domain_rule
        .strip_prefix("*.")
        .or_else(|| domain_rule.strip_prefix('.'))
    {
        let root = root_domain.trim();
        return target_host.eq_ignore_ascii_case(root)
            || target_host
                .strip_prefix("www.")
                .is_some_and(|h| h.eq_ignore_ascii_case(root))
            || target_host.ends_with(&format!(".{root}"))
            || target_host.ends_with(&format!(".{}", root.to_ascii_lowercase()));
    }

    // Generic wildcard: *notion.so* or *vscode.dev*
    if domain_rule.contains('*') || domain_rule.contains('?') {
        return glob_match(domain_rule, target_host) || glob_match(domain_rule, full_no_scheme);
    }

    // Exact domain match (e.g. figma.com)
    if target_host.eq_ignore_ascii_case(domain_rule) {
        return true;
    }

    if let Some(bare) = domain_rule.strip_prefix("www.") {
        if target_host.eq_ignore_ascii_case(bare) {
            return true;
        }
    } else if let Some(target_bare) = target_host.strip_prefix("www.") {
        if target_bare.eq_ignore_ascii_case(domain_rule) {
            return true;
        }
    }

    false
}

/// High-performance wildcard glob matcher supporting `*` and `?` (ASCII zero-alloc fast path, Unicode-safe fallback).
pub fn glob_match(pattern: &str, text: &str) -> bool {
    if pattern.is_ascii() && text.is_ascii() {
        let p = pattern.as_bytes();
        let t = text.as_bytes();

        let mut p_idx = 0;
        let mut t_idx = 0;
        let mut star_idx = None;
        let mut match_idx = 0;

        while t_idx < t.len() {
            if p_idx < p.len()
                && (p[p_idx] == b'?'
                    || p[p_idx].to_ascii_lowercase() == t[t_idx].to_ascii_lowercase())
            {
                p_idx += 1;
                t_idx += 1;
            } else if p_idx < p.len() && p[p_idx] == b'*' {
                star_idx = Some(p_idx);
                match_idx = t_idx;
                p_idx += 1;
            } else if let Some(star) = star_idx {
                p_idx = star + 1;
                match_idx += 1;
                t_idx = match_idx;
            } else {
                return false;
            }
        }

        while p_idx < p.len() && p[p_idx] == b'*' {
            p_idx += 1;
        }

        p_idx == p.len()
    } else {
        // Unicode character-aware matching
        let p: Vec<char> = pattern.chars().flat_map(|c| c.to_lowercase()).collect();
        let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();

        let mut p_idx = 0;
        let mut t_idx = 0;
        let mut star_idx = None;
        let mut match_idx = 0;

        while t_idx < t.len() {
            if p_idx < p.len() && (p[p_idx] == '?' || p[p_idx] == t[t_idx]) {
                p_idx += 1;
                t_idx += 1;
            } else if p_idx < p.len() && p[p_idx] == '*' {
                star_idx = Some(p_idx);
                match_idx = t_idx;
                p_idx += 1;
            } else if let Some(star) = star_idx {
                p_idx = star + 1;
                match_idx += 1;
                t_idx = match_idx;
            } else {
                return false;
            }
        }

        while p_idx < p.len() && p[p_idx] == '*' {
            p_idx += 1;
        }

        p_idx == p.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_matching() {
        let rules = vec![
            "photoshop.exe".to_string(),
            "code".to_string(),
            "*game*".to_string(),
        ];

        assert!(matches_excluded_app("Photoshop.exe", &rules));
        assert!(matches_excluded_app("photoshop", &rules));
        assert!(matches_excluded_app("Code.exe", &rules));
        assert!(matches_excluded_app("code", &rules));
        assert!(matches_excluded_app("MyGame_x64.exe", &rules));
        assert!(!matches_excluded_app("chrome.exe", &rules));
        assert!(!matches_excluded_app("notepad.exe", &rules));
    }

    #[test]
    fn test_exact_domain_does_not_block_subdomains() {
        // User's specific scenario: figma.com must NOT block docs.figma.com
        let rules = vec!["figma.com".to_string()];

        assert!(is_url_excluded("https://figma.com", &rules));
        assert!(is_url_excluded("https://figma.com/design/123", &rules));
        assert!(is_url_excluded("http://www.figma.com", &rules));
        assert!(is_url_excluded("figma.com", &rules));

        // Subdomains must NOT be blocked!
        assert!(!is_url_excluded("https://docs.figma.com", &rules));
        assert!(!is_url_excluded("https://docs.figma.com/guide/1", &rules));
        assert!(!is_url_excluded("https://help.figma.com", &rules));
        assert!(!is_url_excluded("https://forum.figma.com", &rules));
    }

    #[test]
    fn test_wildcard_subdomain_blocks_all() {
        let rules = vec!["*.figma.com".to_string()];

        assert!(is_url_excluded("https://figma.com", &rules));
        assert!(is_url_excluded("https://www.figma.com", &rules));
        assert!(is_url_excluded("https://docs.figma.com", &rules));
        assert!(is_url_excluded("https://app.sub.figma.com/page", &rules));
        assert!(!is_url_excluded("https://other-site.com", &rules));
    }

    #[test]
    fn test_whitelist_exception_overrides() {
        // Block all figma subdomains EXCEPT docs.figma.com
        let rules = vec!["*.figma.com".to_string(), "!docs.figma.com".to_string()];

        assert!(is_url_excluded("https://figma.com", &rules));
        assert!(is_url_excluded("https://app.figma.com", &rules));
        assert!(!is_url_excluded("https://docs.figma.com", &rules));
        assert!(!is_url_excluded("https://docs.figma.com/api", &rules));
    }

    #[test]
    fn test_path_matching() {
        let rules = vec![
            "github.com/*/edit/*".to_string(),
            "figma.com/design/*".to_string(),
        ];

        assert!(is_url_excluded(
            "https://github.com/flyclip-app/flyclip/edit/main",
            &rules
        ));
        assert!(!is_url_excluded(
            "https://github.com/flyclip-app/flyclip/issues",
            &rules
        ));
        assert!(!is_url_excluded(
            "https://github.com/flyclip-app/flyclip",
            &rules
        ));

        assert!(is_url_excluded("https://figma.com/design/xyz123", &rules));
        assert!(!is_url_excluded("https://figma.com/community", &rules));
    }

    #[test]
    fn test_browser_page_excluded() {
        let rules = vec![
            "*.github.com".to_string(),
            "!docs.figma.com".to_string(),
            "figma.com".to_string(),
        ];

        // 1. Matched via explicit URL
        assert!(is_browser_page_excluded(
            Some("https://github.com/flyclip/flyclip"),
            "flyclip repository",
            &rules
        ));

        // 2. Matched via browser window title fallback (e.g. when UIA URL is None)
        assert!(is_browser_page_excluded(
            None,
            "flyclip · GitHub - Google Chrome",
            &rules
        ));
        assert!(is_browser_page_excluded(
            None,
            "Build software better · GitHub - Microsoft Edge",
            &rules
        ));
        assert!(is_browser_page_excluded(
            None,
            "Design File – Figma - Google Chrome",
            &rules
        ));

        // 3. Whitelist exception in title
        assert!(!is_browser_page_excluded(
            None,
            "Figma Docs Guide - Google Chrome",
            &rules
        ));

        // 4. Unrelated page
        assert!(!is_browser_page_excluded(
            None,
            "Stack Overflow - Where Developers Learn",
            &rules
        ));
    }

    #[test]
    fn test_empty_and_whitespace_rules() {
        let rules = vec!["".to_string(), "   ".to_string(), "figma.com".to_string()];
        assert!(is_url_excluded("https://figma.com", &rules));
        assert!(!is_url_excluded("https://docs.figma.com", &rules));
    }

    #[test]
    fn test_case_insensitive_matching() {
        let rules = vec!["FiGmA.CoM".to_string()];
        assert!(is_url_excluded("https://figma.com", &rules));
        assert!(is_url_excluded("https://FIGMA.COM", &rules));
    }

    #[test]
    fn test_unicode_glob_matching() {
        assert!(glob_match("文*档", "文件夹文档"));
        assert!(glob_match("*.中文字体", "微软雅黑.中文字体"));
        assert!(!glob_match("文*档", "文档库图片"));
    }
}
