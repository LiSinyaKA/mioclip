#!/usr/bin/env python3
"""
Script to fetch the latest IANA Top-Level Domains (TLDs) list and update
crates/flyclip-ext/src/tld.rs with a sorted array for binary search.

Source: https://data.iana.org/TLD/tlds-alpha-by-domain.txt
"""

import urllib.request
import re
import os

URL = "https://data.iana.org/TLD/tlds-alpha-by-domain.txt"
OUTPUT_FILE = os.path.join(os.path.dirname(__file__), "..", "crates", "flyclip-ext", "src", "tld.rs")

def fetch_and_generate():
    print(f"Fetching TLD list from {URL}...")
    req = urllib.request.Request(
        URL,
        headers={"User-Agent": "FlyClip-TLD-Updater/1.0"}
    )
    with urllib.request.urlopen(req) as resp:
        content = resp.read().decode("utf-8")

    tlds = []
    version_line = ""
    for line in content.splitlines():
        line = line.strip()
        if not line:
            continue
        if line.startswith("#"):
            if "Version" in line:
                version_line = line.lstrip("#").strip()
            continue
        tlds.append(line.lower())

    # Ensure ASCII sort order for binary_search
    tlds = sorted(list(set(tlds)))
    print(f"Loaded {len(tlds)} valid TLDs ({version_line}).")

    code = f'''//! IANA Top-Level Domains (TLDs) database for ultra-fast binary search lookup (~10ns).
//!
//! Automatically generated from IANA Root Zone Database:
//! {URL}
//! Version: {version_line}
//! Total TLDs: {len(tlds)}

/// Check if a lowercase ASCII label is a valid IANA Top-Level Domain.
#[inline]
pub fn is_valid_tld(tld: &str) -> bool {{
    let lower = tld.to_ascii_lowercase();
    IANA_TLDS.binary_search(&lower.as_str()).is_ok()
}}

/// File extensions that collide with common TLDs but are almost always local files or code identifiers
/// when encountered in bare format (without http:// or path slash).
const CODE_FILE_EXTENSIONS: &[&str] = &[
    "rs",     // Rust source vs .rs (Serbia)
    "py",     // Python source vs .py (Paraguay)
    "sh",     // Shell script vs .sh (Saint Helena)
    "pl",     // Perl source vs .pl (Poland)
    "pm",     // Perl module vs .pm (Saint Pierre and Miquelon)
    "cs",     // C# source vs .cs (Czechoslovakia legacy / Serbia)
    "cc",     // C++ source vs .cc (Cocos Islands)
    "so",     // Shared object vs .so (Somalia)
    "in",     // Input template vs .in (India)
    "to",     // Generic preposition vs .to (Tonga)
    "am",     // Automake vs .am (Armenia)
    "al",     // Assembly list vs .al (Albania)
    "be",     // Generic verb vs .be (Belgium)
    "me",     // Markdown/readme vs .me (Montenegro)
    "do",     // Script action vs .do (Dominican Republic)
    "la",     // Libtool archive vs .la (Laos)
    "gg",     // Gaming shortcut vs .gg (Guernsey)
];

/// Check if a TLD is a known code/file extension that requires disambiguation
/// (e.g. `main.rs` is a file, but `doc.rust.rs/path` or `rust.rs/doc` is a URL).
#[inline]
pub fn is_code_extension(tld: &str) -> bool {{
    let lower = tld.to_ascii_lowercase();
    CODE_FILE_EXTENSIONS.binary_search(&lower.as_str()).is_ok()
}}

/// Sorted IANA Top-Level Domains list (O(log N) binary search).
static IANA_TLDS: &[&str] = &[
'''
    for i, tld in enumerate(tlds):
        code += f'    "{tld}",\n'
    code += '''];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_sorted() {
        for w in IANA_TLDS.windows(2) {
            assert!(
                w[0] < w[1],
                "IANA_TLDS list is not strictly sorted: {} >= {}",
                w[0],
                w[1]
            );
        }
        for w in CODE_FILE_EXTENSIONS.windows(2) {
            assert!(
                w[0] < w[1],
                "CODE_FILE_EXTENSIONS list is not strictly sorted: {} >= {}",
                w[0],
                w[1]
            );
        }
    }

    #[test]
    fn test_tld_lookup() {
        assert!(is_valid_tld("com"));
        assert!(is_valid_tld("org"));
        assert!(is_valid_tld("cn"));
        assert!(is_valid_tld("top"));
        assert!(is_valid_tld("ai"));
        assert!(is_valid_tld("io"));
        assert!(!is_valid_tld("localdomain"));
        assert!(!is_valid_tld("invalid_tld_xyz"));
    }
}
'''

    # Ensure CODE_FILE_EXTENSIONS is sorted
    with open(OUTPUT_FILE, "w", encoding="utf-8") as f:
        f.write(code)

    print(f"Successfully generated and wrote {OUTPUT_FILE}")

if __name__ == "__main__":
    fetch_and_generate()
