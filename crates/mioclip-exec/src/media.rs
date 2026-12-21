//! Media validation and resolution for `mioclip.showImage(src, opts)`.
//!
//! Supports:
//! - Inline SVG markup (`<svg ...>...</svg>`, up to 128 KiB, sanitized against scripts/handlers)
//! - Base64 `data:image/...;base64,...` data URIs (`png`, `jpeg`, `webp`, `gif`, `svg+xml`)
//! - Local image files (`.svg`, `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, with `~`/env expansion)

use std::path::Path;

use base64::Engine as _;

pub const MAX_SHOW_SVG_BYTES: usize = 128 * 1024;
pub const MAX_SHOW_IMAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedImage {
    Svg(String),
    DataUri(String),
}

fn has_inline_event_handler(tag_low: &str) -> bool {
    tag_low
        .split_whitespace()
        .skip(1)
        .any(|tok| tok.starts_with("on") && tok.contains('='))
}

/// Validates inline SVG markup for safe native display (no scripts, foreignObject, external refs, or event handlers).
pub fn validate_safe_svg(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("SVG markup is empty".into());
    }
    if trimmed.len() > MAX_SHOW_SVG_BYTES {
        return Err(format!(
            "SVG exceeds {MAX_SHOW_SVG_BYTES} bytes limit ({} bytes)",
            trimmed.len()
        ));
    }
    let low = trimmed.to_ascii_lowercase();
    if !low.starts_with("<svg") || !low.contains("</svg>") {
        return Err("invalid SVG markup".into());
    }
    for forbidden in ["<script", "<foreignobject", "<image", "<use", "javascript:"] {
        if low.contains(forbidden) {
            return Err(format!("SVG contains forbidden construct: {forbidden}"));
        }
    }
    let bytes = low.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<'
            && let Some(gt_rel) = low[i + 1..].find('>')
        {
            let tag_body = &low[i + 1..i + 1 + gt_rel];
            if !tag_body.starts_with('/')
                && !tag_body.starts_with('!')
                && has_inline_event_handler(tag_body)
            {
                return Err("SVG contains forbidden inline event handler".into());
            }
            i = i + 1 + gt_rel + 1;
            continue;
        }
        i += 1;
    }
    Ok(trimmed.to_string())
}

fn sniff_mime(bytes: &[u8], path: &Path) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Some("png"),
        Some("jpg") | Some("jpeg") => Some("jpeg"),
        Some("webp") => Some("webp"),
        Some("gif") => Some("gif"),
        _ => None,
    }
}

/// Resolves inline SVG, `data:image/...;base64,...`, or a local image file into a validated [`ResolvedImage`].
pub fn resolve_image_source(src: &str) -> Result<ResolvedImage, String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Err("image source must not be empty".into());
    }
    if trimmed.contains('\0') {
        return Err("image source must not contain NUL bytes".into());
    }

    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("<svg") {
        return validate_safe_svg(trimmed).map(ResolvedImage::Svg);
    }

    if low.starts_with("data:image/") {
        let Some((header, payload)) = trimmed.split_once(',') else {
            return Err("invalid data URI".into());
        };
        let header_low = header.to_ascii_lowercase();
        let Some(rest) = header_low.strip_prefix("data:image/") else {
            return Err("unsupported data URI MIME type".into());
        };
        let Some(subtype) = rest.strip_suffix(";base64") else {
            return Err("only base64 image data URIs are supported".into());
        };
        let clean_b64: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&clean_b64)
            .map_err(|e| format!("invalid base64 image payload: {e}"))?;
        if decoded.len() > MAX_SHOW_IMAGE_BYTES {
            return Err(format!(
                "image exceeds {MAX_SHOW_IMAGE_BYTES} bytes limit ({} bytes)",
                decoded.len()
            ));
        }
        return match subtype {
            "svg+xml" => {
                let text = String::from_utf8(decoded)
                    .map_err(|_| "base64 SVG data is not valid UTF-8".to_string())?;
                validate_safe_svg(&text).map(ResolvedImage::Svg)
            }
            "png" | "jpeg" | "jpg" | "webp" | "gif" => {
                let mime = if subtype == "jpg" { "jpeg" } else { subtype };
                Ok(ResolvedImage::DataUri(format!(
                    "data:image/{mime};base64,{clean_b64}"
                )))
            }
            other => Err(format!("unsupported image subtype: {other}")),
        };
    }

    let expanded = mioclip_core::detect::expand_env_vars(trimmed);
    let path = Path::new(&expanded);
    let meta = std::fs::metadata(path).map_err(|e| format!("failed to access image file: {e}"))?;
    if !meta.is_file() {
        return Err("image path is not a regular file".into());
    }
    let is_svg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        if meta.len() > MAX_SHOW_SVG_BYTES as u64 {
            return Err(format!("SVG file exceeds {MAX_SHOW_SVG_BYTES} bytes limit"));
        }
        let svg_text =
            std::fs::read_to_string(path).map_err(|e| format!("failed to read SVG file: {e}"))?;
        return validate_safe_svg(&svg_text).map(ResolvedImage::Svg);
    }
    if meta.len() > MAX_SHOW_IMAGE_BYTES as u64 {
        return Err(format!(
            "image file exceeds {MAX_SHOW_IMAGE_BYTES} bytes limit"
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("failed to read image file: {e}"))?;
    let Some(mime) = sniff_mime(&bytes, path) else {
        return Err("unsupported image format (expected svg, png, jpg, webp, or gif)".into());
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(ResolvedImage::DataUri(format!(
        "data:image/{mime};base64,{encoded}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89,
    ];

    #[test]
    fn validates_inline_svg_and_rejects_unsafe_markup() {
        let safe = r##"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="#000"/></svg>"##;
        assert_eq!(
            resolve_image_source(safe).unwrap(),
            ResolvedImage::Svg(safe.into())
        );
        assert!(resolve_image_source(r#"<svg><script>alert(1)</script></svg>"#).is_err());
        assert!(resolve_image_source(r#"<svg onclick="x()"></svg>"#).is_err());
        assert!(resolve_image_source(r#"<svg><a href="javascript:alert(1)"></a></svg>"#).is_err());
        assert!(resolve_image_source(r#"<svg><foreignObject/></svg>"#).is_err());
    }

    #[test]
    fn resolves_data_uris_and_local_files() {
        let b64 = base64::engine::general_purpose::STANDARD.encode(TINY_PNG);
        let uri = format!("data:image/png;base64,{b64}");
        assert_eq!(
            resolve_image_source(&uri).unwrap(),
            ResolvedImage::DataUri(uri.clone())
        );

        let svg = r#"<svg viewBox="0 0 4 4"><rect width="4" height="4"/></svg>"#;
        let svg_b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
        assert_eq!(
            resolve_image_source(&format!("data:image/svg+xml;base64,{svg_b64}")).unwrap(),
            ResolvedImage::Svg(svg.into())
        );

        let dir = std::env::temp_dir().join(format!("mioclip_media_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png_path = dir.join("tiny.png");
        std::fs::write(&png_path, TINY_PNG).unwrap();
        assert_eq!(
            resolve_image_source(&png_path.to_string_lossy()).unwrap(),
            ResolvedImage::DataUri(uri)
        );
        let svg_path = dir.join("icon.svg");
        std::fs::write(&svg_path, svg).unwrap();
        assert_eq!(
            resolve_image_source(&svg_path.to_string_lossy()).unwrap(),
            ResolvedImage::Svg(svg.into())
        );
        assert!(resolve_image_source(&dir.join("missing.png").to_string_lossy()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
