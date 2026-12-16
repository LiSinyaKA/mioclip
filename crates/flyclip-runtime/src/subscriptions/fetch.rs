use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

use flyclip_core::manifest::{
    CURRENT_APP_VERSION, MAX_MANIFEST_BYTES, RuleErrorCode, parse_and_validate_manifest,
};

use super::{FetchOutcome, NEXT_TICKET, PendingProbe, RuleFetchError};

/// Extracts `url=...` when passed a `flyclip://subscribe-rules?url=...` deep link.
pub fn normalize_subscription_input(raw: &str) -> Result<String, RuleFetchError> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Subscription URL is empty".into(),
        });
    }
    if let Some(rest) = trimmed.strip_prefix("flyclip://") {
        let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
        if !matches!(action.trim_matches('/'), "subscribe-rules" | "rules") {
            return Err(RuleFetchError {
                code: "INVALID_URL",
                message: "Unsupported flyclip:// action".into(),
            });
        }
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=')
                && k == "url"
            {
                let decoded = percent_decode(v);
                return validate_http_url(decoded.trim());
            }
        }
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Missing url parameter in flyclip://subscribe-rules link".into(),
        });
    }
    validate_http_url(trimmed)
}

fn percent_decode(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let mut it = s.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            if let (Some(h1), Some(h2)) = (it.next(), it.next())
                && let Ok(val) = u8::from_str_radix(&format!("{}{}", h1 as char, h2 as char), 16)
            {
                bytes.push(val);
                continue;
            }
        } else if b == b'+' {
            bytes.push(b' ');
            continue;
        }
        bytes.push(b);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Validates an external subscription URL (`https://...`, or localhost HTTP for tests).
pub fn validate_http_url(raw: &str) -> Result<String, RuleFetchError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains(char::is_whitespace)
        || trimmed.contains('#')
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Invalid subscription URL".into(),
        });
    }
    let after_scheme = if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        let host = rest.split(['/', ':']).next().unwrap_or_default();
        if host != "127.0.0.1" && host != "localhost" {
            return Err(RuleFetchError {
                code: "INVALID_URL",
                message: "Subscription URL must use HTTPS".into(),
            });
        }
        rest
    } else {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Subscription URL must start with https://".into(),
        });
    };

    let authority = after_scheme.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Subscription URL must not include credentials or empty host".into(),
        });
    }
    Ok(trimmed.to_string())
}

/// Builds mirror/direct candidate URLs respecting `updatePriority` (`"mirror"` or `"official"`).
pub fn candidate_urls(url: &str, update_priority: &str) -> Vec<String> {
    let is_github = url.starts_with("https://raw.githubusercontent.com/")
        || url.starts_with("https://github.com/");
    if !is_github {
        return vec![url.to_string()];
    }
    let gh1 = format!("https://gh-proxy.com/{url}");
    let gh2 = format!("https://gh-proxy.org/{url}");
    if update_priority == "official" {
        vec![url.to_string(), gh1, gh2]
    } else {
        vec![gh1, gh2, url.to_string()]
    }
}

/// Fetches and validates a manifest from `url` with mirror failover and ETag support.
pub fn fetch_manifest(
    url: &str,
    etag: Option<&str>,
    force: bool,
    update_priority: &str,
) -> Result<FetchOutcome, RuleFetchError> {
    let clean_url = validate_http_url(url)?;
    let candidates = candidate_urls(&clean_url, update_priority);
    let agent = flyclip_exec::http::agent(Duration::from_secs(15), false);
    let mut last_err = RuleFetchError {
        code: "NETWORK_ERROR",
        message: "Failed to fetch subscription".into(),
    };

    for candidate in candidates {
        let mut req = agent.get(&candidate);
        if !force && let Some(tag) = etag.filter(|s| !s.is_empty()) {
            req = req.header("If-None-Match", tag);
        }
        match req.call() {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                if status == 304 {
                    return Ok(FetchOutcome::NotModified);
                }
                if !(200..300).contains(&status) {
                    last_err = RuleFetchError {
                        code: "NETWORK_ERROR",
                        message: format!("HTTP {status}"),
                    };
                    continue;
                }
                let next_etag = resp
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string);
                let bytes = match resp
                    .body_mut()
                    .with_config()
                    .limit((MAX_MANIFEST_BYTES + 1) as u64)
                    .read_to_vec()
                {
                    Ok(b) => b,
                    Err(e) => {
                        last_err = RuleFetchError {
                            code: "NETWORK_ERROR",
                            message: e.to_string(),
                        };
                        continue;
                    }
                };
                if bytes.len() > MAX_MANIFEST_BYTES {
                    return Err(RuleFetchError {
                        code: RuleErrorCode::TooLarge.as_str(),
                        message: format!("Rule manifest exceeds {MAX_MANIFEST_BYTES} bytes"),
                    });
                }
                let raw_json = match String::from_utf8(bytes) {
                    Ok(s) => s,
                    Err(_) => {
                        return Err(RuleFetchError {
                            code: RuleErrorCode::InvalidJson.as_str(),
                            message: "Manifest is not valid UTF-8".into(),
                        });
                    }
                };
                // Version / schema errors must surface immediately instead of retrying mirrors.
                let manifest = parse_and_validate_manifest(&raw_json, CURRENT_APP_VERSION)
                    .map_err(RuleFetchError::from_manifest)?;
                return Ok(FetchOutcome::Updated {
                    raw_json,
                    manifest: Box::new(manifest),
                    etag: next_etag,
                });
            }
            Err(e) => {
                last_err = RuleFetchError {
                    code: "NETWORK_ERROR",
                    message: e.to_string(),
                };
            }
        }
    }

    Err(last_err)
}

/// Probes a URL (`https://` or `flyclip://`) or local file content without saving it yet.
pub fn probe_raw_source(
    kind: &str,
    value: &str,
    update_priority: &str,
) -> Result<PendingProbe, RuleFetchError> {
    let ticket = format!("sub-{}", NEXT_TICKET.fetch_add(1, Ordering::Relaxed));
    match kind {
        "url" => {
            let source_url = normalize_subscription_input(value)?;
            let outcome = fetch_manifest(&source_url, None, true, update_priority)?;
            let FetchOutcome::Updated {
                raw_json,
                manifest,
                etag,
            } = outcome
            else {
                return Err(RuleFetchError {
                    code: "NETWORK_ERROR",
                    message: "Unexpected 304 on fresh fetch".into(),
                });
            };
            Ok(PendingProbe {
                ticket,
                raw_json,
                manifest: *manifest,
                source_url: Some(source_url),
                etag,
            })
        }
        "file" | "drop" => {
            let raw_json = if kind == "drop" {
                read_dropped_json_uri(value)?
            } else {
                if value.len() > MAX_MANIFEST_BYTES {
                    return Err(RuleFetchError {
                        code: RuleErrorCode::TooLarge.as_str(),
                        message: format!("Rule file exceeds {MAX_MANIFEST_BYTES} bytes"),
                    });
                }
                value.to_string()
            };
            let manifest = parse_and_validate_manifest(&raw_json, CURRENT_APP_VERSION)
                .map_err(RuleFetchError::from_manifest)?;
            Ok(PendingProbe {
                ticket,
                raw_json,
                manifest,
                source_url: None,
                etag: None,
            })
        }
        _ => Err(RuleFetchError {
            code: "INVALID_REQUEST",
            message: "Unsupported subscription source kind".into(),
        }),
    }
}

fn read_dropped_json_uri(raw_uri: &str) -> Result<String, RuleFetchError> {
    let trimmed = raw_uri.trim();
    let path = if let Some(rest) = trimmed.strip_prefix("file:///") {
        let decoded = percent_decode(rest).replace('/', "\\");
        PathBuf::from(decoded)
    } else if trimmed.starts_with("file://") {
        return Err(RuleFetchError {
            code: "INVALID_REQUEST",
            message: "Expected a local file".into(),
        });
    } else {
        PathBuf::from(trimmed)
    };
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext != "json" || !path.is_file() {
        return Err(RuleFetchError {
            code: "INVALID_REQUEST",
            message: "Please drop a local .json rule file".into(),
        });
    }
    let meta = fs::metadata(&path).map_err(|e| RuleFetchError {
        code: "INVALID_REQUEST",
        message: e.to_string(),
    })?;
    if meta.len() > MAX_MANIFEST_BYTES as u64 {
        return Err(RuleFetchError {
            code: RuleErrorCode::TooLarge.as_str(),
            message: format!("Rule file exceeds {MAX_MANIFEST_BYTES} bytes"),
        });
    }
    fs::read_to_string(&path).map_err(|e| RuleFetchError {
        code: RuleErrorCode::InvalidJson.as_str(),
        message: e.to_string(),
    })
}
