//! Custom inline SVG validation, root normalization, and rendering.

use nsh_core::{element::ImageSrc, prelude::*};

pub const MAX_INLINE_SVG_BYTES: usize = 4 * 1024;
pub const MAX_SVG_PRIMITIVES: usize = 128;

pub fn svg_icon(
    raw_svg: impl IntoReactive<SharedString>,
    size: f32,
    col: impl IntoReactive<AdaptiveColor>,
) -> Svg {
    let reactive = raw_svg.into_reactive();
    svg(move || {
        let raw = reactive.get();
        let trimmed = raw.trim();
        let normalized = normalize_svg_root(trimmed);
        ImageSrc::svg_markup(&normalized)
    })
    .size(px(size))
    .text_color(col)
}

fn normalize_svg_root(trimmed: &str) -> String {
    let Some(gt) = trimmed.find('>') else {
        return trimmed.to_owned();
    };
    let head = &trimmed[..gt];
    let head_low = head.to_ascii_lowercase();
    if !head_low.starts_with("<svg") {
        return trimmed.to_owned();
    }
    let self_closing = head.ends_with('/');
    let head_core = if self_closing {
        &head[..head.len() - 1]
    } else {
        head
    };
    let mut extras = String::new();
    if !head_low.contains("xmlns=") {
        extras.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    if !head_low.contains("viewbox=") {
        extras.push_str(" viewBox=\"0 0 24 24\"");
    }
    let body_has_explicit_color = trimmed[gt..].contains("fill=\"#")
        || trimmed[gt..].contains("fill='#")
        || trimmed[gt..].contains("fill=\"rgb")
        || trimmed[gt..].contains("stroke=\"#")
        || trimmed[gt..].contains("stroke='#")
        || trimmed[gt..].contains("stroke=\"rgb");
    if !head_low.contains("fill=") && !head_low.contains("stroke=") && !body_has_explicit_color {
        extras.push_str(" fill=\"currentColor\"");
    }
    if head_low.contains("stroke=") {
        if !head_low.contains("stroke-width=") {
            extras.push_str(" stroke-width=\"1.8\"");
        }
        if !head_low.contains("stroke-linecap=") {
            extras.push_str(" stroke-linecap=\"round\"");
        }
        if !head_low.contains("stroke-linejoin=") {
            extras.push_str(" stroke-linejoin=\"round\"");
        }
    }
    if extras.is_empty() {
        return trimmed.to_owned();
    }
    let suffix = if self_closing { "/" } else { "" };
    format!("{head_core}{extras}{suffix}{}", &trimmed[gt..])
}

pub fn is_inline_svg(value: Option<&str>) -> bool {
    let Some(raw) = value else {
        return false;
    };
    let lower = raw.trim().to_ascii_lowercase();
    lower.starts_with("<svg") && lower.contains("</svg>")
}

fn strip_svg_comments_and_ignored_blocks(raw: &str) -> String {
    let mut no_comments = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("<!--") {
        no_comments.push_str(&rest[..start]);
        let after = &rest[start + 4..];
        if let Some(end) = after.find("-->") {
            rest = &after[end + 3..];
        } else {
            rest = "";
            break;
        }
    }
    no_comments.push_str(rest);

    let mut out = no_comments;
    for tag in ["defs", "metadata", "title", "desc", "style"] {
        loop {
            let low = out.to_ascii_lowercase();
            let open_pat = format!("<{tag}");
            let close_pat = format!("</{tag}>");
            let Some(start) = low.find(&open_pat) else {
                break;
            };
            let next_ch = low.as_bytes().get(start + open_pat.len()).copied();
            if !matches!(next_ch, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')) {
                break;
            }
            if let Some(end_rel) = low[start..].find(&close_pat) {
                out.replace_range(start..start + end_rel + close_pat.len(), "");
            } else {
                break;
            }
        }
    }
    out
}

fn attr_value_ci<'a>(tag_attrs: &'a str, name: &str) -> Option<&'a str> {
    let low = tag_attrs.to_ascii_lowercase();
    let needle = format!("{name}=");
    let mut offset = 0usize;
    while let Some(idx) = low[offset..].find(&needle) {
        let pos = offset + idx;
        let boundary_ok = pos == 0 || tag_attrs.as_bytes()[pos - 1].is_ascii_whitespace();
        if boundary_ok {
            let after = tag_attrs[pos + needle.len()..].trim_start();
            if let Some(q) = after.as_bytes().first().copied()
                && (q == b'"' || q == b'\'')
                && let Some(end) = after[1..].find(q as char)
            {
                return Some(&after[1..1 + end]);
            }
        }
        offset = pos + needle.len();
    }
    None
}

fn positive_attr(tag_attrs: &str, name: &str) -> bool {
    attr_value_ci(tag_attrs, name)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .is_some_and(|n| n.is_finite() && n > 0.0)
}

fn valid_root_viewbox(root_tag: &str) -> bool {
    let Some(vb) = attr_value_ci(root_tag, "viewbox") else {
        return true;
    };
    let nums: Vec<f32> = vb
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0
}

fn valid_primitive_attrs(tag: &str, attrs: &str) -> bool {
    let fill_none =
        attr_value_ci(attrs, "fill").is_some_and(|v| v.trim().eq_ignore_ascii_case("none"));
    let stroke_none =
        attr_value_ci(attrs, "stroke").is_some_and(|v| v.trim().eq_ignore_ascii_case("none"));
    if fill_none && stroke_none {
        return false;
    }
    match tag {
        "path" => attr_value_ci(attrs, "d").is_some_and(|d| !d.trim().is_empty()),
        "circle" => positive_attr(attrs, "r"),
        "rect" => positive_attr(attrs, "width") && positive_attr(attrs, "height"),
        "ellipse" => positive_attr(attrs, "rx") && positive_attr(attrs, "ry"),
        "line" => {
            attr_value_ci(attrs, "x1").is_some()
                && attr_value_ci(attrs, "y1").is_some()
                && attr_value_ci(attrs, "x2").is_some()
                && attr_value_ci(attrs, "y2").is_some()
        }
        "polyline" | "polygon" => {
            attr_value_ci(attrs, "points").is_some_and(|p| p.trim().len() >= 4)
        }
        _ => false,
    }
}

pub fn count_svg_primitives(raw: &str) -> Option<usize> {
    let trimmed = raw.trim();
    if !is_inline_svg(Some(trimmed)) || trimmed.len() > MAX_INLINE_SVG_BYTES {
        return None;
    }
    let lower_raw = trimmed.to_ascii_lowercase();
    if lower_raw.contains("javascript:")
        || lower_raw.contains("<script")
        || lower_raw.contains("<foreignobject")
        || lower_raw.contains("<image")
        || lower_raw.contains("<use")
    {
        return None;
    }
    let cleaned = strip_svg_comments_and_ignored_blocks(trimmed);
    let low = cleaned.to_ascii_lowercase();
    if !valid_root_viewbox(&cleaned[..cleaned.find('>')?]) {
        return None;
    }
    let mut count = 0usize;
    let bytes = low.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let after_lt = i + 1;
            let trimmed_start = low[after_lt..].trim_start();
            let offset_tag = low.len() - trimmed_start.len();
            if let Some(gt_rel) = cleaned[offset_tag..].find('>') {
                let tag_body = &cleaned[offset_tag..offset_tag + gt_rel];
                let tag_low = tag_body.to_ascii_lowercase();
                if tag_low
                    .split_whitespace()
                    .skip(1)
                    .any(|tok| tok.starts_with("on") && tok.contains('='))
                {
                    return None;
                }
                for tag in [
                    "path", "circle", "ellipse", "rect", "line", "polyline", "polygon",
                ] {
                    if let Some(after) = tag_low.strip_prefix(tag)
                        && after
                            .bytes()
                            .next()
                            .is_some_and(|b| b.is_ascii_whitespace() || b == b'>' || b == b'/')
                    {
                        if valid_primitive_attrs(tag, &tag_body[tag.len()..]) {
                            count += 1;
                        }
                        break;
                    }
                }
            }
        }
        i += 1;
    }
    (1..=MAX_SVG_PRIMITIVES).contains(&count).then_some(count)
}

pub fn valid_inline_svg(raw: Option<&str>) -> Option<String> {
    let mut s = raw?.trim();
    // Strip PopClip `preserve-color` and `svg:` modifiers.
    loop {
        let low = s.to_ascii_lowercase();
        if low.starts_with("preserve-color ")
            || low.starts_with("preserve-color=1 ")
            || low.starts_with("preserve-color=0 ")
        {
            s = s.split_once(' ')?.1.trim();
        } else if low.starts_with("svg:") {
            s = s[4..].trim();
        } else {
            break;
        }
    }
    if count_svg_primitives(s).is_some() {
        return Some(s.to_owned());
    }
    synthesize_popclip_shape_icon(s)
}

fn escape_xml_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Synthesizes PopClip geometric text icons (`square filled AB`, `circle 3`,
/// `monospaced x`) into safe inline SVG markup.
fn synthesize_popclip_shape_icon(raw: &str) -> Option<String> {
    let low = raw.to_ascii_lowercase();
    let (shape, filled, mono, label) = if let Some(rest) = low.strip_prefix("square filled ") {
        let text = raw[raw.len() - rest.len()..].trim();
        ("square", true, false, text)
    } else if let Some(rest) = low.strip_prefix("square ") {
        let text = raw[raw.len() - rest.len()..].trim();
        ("square", false, false, text)
    } else if let Some(rest) = low.strip_prefix("circle filled ") {
        let text = raw[raw.len() - rest.len()..].trim();
        ("circle", true, false, text)
    } else if let Some(rest) = low.strip_prefix("circle ") {
        let text = raw[raw.len() - rest.len()..].trim();
        ("circle", false, false, text)
    } else {
        let rest = low.strip_prefix("monospaced ")?;
        let text = raw[raw.len() - rest.len()..].trim();
        ("none", false, true, text)
    };
    if label.is_empty() || label.chars().count() > 6 || label.starts_with('<') {
        return None;
    }
    let esc = escape_xml_text(label);
    let len = label.chars().count();
    let font_size = match len {
        1 => "12",
        2 => "10",
        3 => "8",
        _ => "6.5",
    };
    let family = if mono {
        " font-family=\"monospace\""
    } else {
        ""
    };
    let text_el = |fill_attr: &str| {
        format!(
            r#"<text x="12" y="12.5" text-anchor="middle" dominant-baseline="central" font-size="{font_size}" font-weight="700"{family} fill="{fill_attr}">{esc}</text>"#
        )
    };
    let svg = match (shape, filled) {
        ("square", true) => format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2.5" y="2.5" width="19" height="19" rx="5" fill="currentColor" fill-opacity="0.18" stroke="currentColor" stroke-width="1.6"/>{}</svg>"#,
            text_el("currentColor")
        ),
        ("square", false) => format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2.5" y="2.5" width="19" height="19" rx="5" fill="none" stroke="currentColor" stroke-width="1.9"/>{}</svg>"#,
            text_el("currentColor")
        ),
        ("circle", true) => format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5" fill="currentColor" fill-opacity="0.18" stroke="currentColor" stroke-width="1.6"/>{}</svg>"#,
            text_el("currentColor")
        ),
        ("circle", false) => format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5" fill="none" stroke="currentColor" stroke-width="1.9"/>{}</svg>"#,
            text_el("currentColor")
        ),
        _ => format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}</svg>"#,
            text_el("currentColor")
        ),
    };
    Some(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_inline_svg_primitives_and_size_cap() {
        let manggo_svg = r#"<svg viewBox="0 0 24 24" fill="currentColor"><rect x="1.22" y="5.44" width="3.38" height="13.31" rx="1.69"/><rect x="5.91" y="5.44" width="3.38" height="8.44" rx="1.69"/><circle cx="12" cy="17.06" r="1.73"/><rect x="14.71" y="5.44" width="3.38" height="8.44" rx="1.69"/><rect x="19.4" y="5.44" width="3.38" height="13.31" rx="1.69"/></svg>"#;
        assert_eq!(count_svg_primitives(manggo_svg), Some(5));

        let stranslate_svg = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M9 2.25V5.25M1.5 5.25H16.5M13.5 5.25Q12.8 13.5 3.75 18M5.25 9Q6.5 13 14.25 17.5M12 21.75L17.25 11.25L22.5 21.75M12.75 20.25H17.25"/></svg>"#;
        assert_eq!(count_svg_primitives(stranslate_svg), Some(1));

        let paste_plain_svg = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M9 12v-1h6v1"/><path d="M11 17h2"/><path d="M12 11v6"/></svg>"#;
        assert!(valid_inline_svg(Some(paste_plain_svg)).is_some());

        let sotto_svg = r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 1.75h7A2.75 2.75 0 0 1 14.25 4.5v5a2.75 2.75 0 0 1-2.75 2.75H7.2c-.4 0-.7.1-1.05.35L3.85 14.35c-.35.25-.75.02-.75-.4v-1.7a2.75 2.75 0 0 1-1.35-2.75v-5A2.75 2.75 0 0 1 4.5 1.75Z"/><path d="M9.7 5.05c-.43-.5-1.05-.7-1.64-.7-.94 0-1.6.52-1.6 1.25 0 1.62 3.4.94 3.4 2.73 0 .78-.74 1.29-1.7 1.29-.75 0-1.44-.28-1.91-.82"/></svg>"#;
        assert!(valid_inline_svg(Some(sotto_svg)).is_some());

        let oversized = format!(
            r#"<svg viewBox="0 0 24 24"><path d="{}"/></svg>"#,
            "M0 0 ".repeat(MAX_INLINE_SVG_BYTES / 5 + 10)
        );
        assert!(oversized.len() > MAX_INLINE_SVG_BYTES);
        assert_eq!(count_svg_primitives(&oversized), None);
    }

    #[test]
    fn rejects_empty_invalid_or_unsafe_svg_and_normalizes_root() {
        assert_eq!(
            count_svg_primitives(r#"<svg viewBox="0 0 24 24"><path/></svg>"#),
            None
        );
        assert_eq!(
            count_svg_primitives(
                r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="0"/></svg>"#
            ),
            None
        );
        assert_eq!(
            count_svg_primitives(
                r#"<svg viewBox="0 0 24 24"><path d="M0 0h24" onload="alert(1)"/></svg>"#
            ),
            None
        );
        assert_eq!(
            count_svg_primitives(
                r#"<svg viewBox="0 0 24 24"><foreignObject><div/></foreignObject><path d="M0 0h24"/></svg>"#
            ),
            None
        );

        let normalized =
            normalize_svg_root(r#"<svg viewBox="0 0 24 24"><path d="M0 0h24"/></svg>"#);
        assert!(normalized.contains(r#"xmlns="http://www.w3.org/2000/svg""#));
        assert!(normalized.contains(r#"fill="currentColor""#));

        let bare_stroke =
            normalize_svg_root(r#"<svg stroke="currentColor"><path d="M0 0h24"/></svg>"#);
        assert!(bare_stroke.contains(r#"viewBox="0 0 24 24""#));
        assert!(bare_stroke.contains(r#"stroke-width="1.8""#));
        assert!(bare_stroke.contains(r#"stroke-linecap="round""#));
        assert!(bare_stroke.contains(r#"stroke-linejoin="round""#));
    }

    #[test]
    fn parses_popclip_svg_preserve_color_and_shape_modifiers() {
        let prefixed = valid_inline_svg(Some(
            r##"preserve-color svg:<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="#3B82F6"/></svg>"##,
        ))
        .expect("should parse preserve-color svg:");
        assert!(prefixed.starts_with("<svg"));
        let norm = normalize_svg_root(&prefixed);
        assert!(norm.contains("#3B82F6"));
        assert!(!norm.contains("fill=\"currentColor\""));

        let sq = valid_inline_svg(Some("square filled AB")).expect("square filled");
        assert!(sq.contains("<rect") && sq.contains("AB"));
        let cir = valid_inline_svg(Some("circle 3")).expect("circle outline");
        assert!(cir.contains("<circle") && cir.contains(">3<"));
        let mono = valid_inline_svg(Some("monospaced px")).expect("monospaced");
        assert!(mono.contains("monospace") && mono.contains(">px<"));
    }

    #[test]
    fn accepts_official_deepl_inline_svg() {
        let deepl = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M20.907 4.93953 12.68543.18573a1.3577 1.3577 0 0 0-1.3709 0L3.09298 4.9565a1.3766 1.3766 0 0 0-.68639 1.18233v9.52646a1.3766 1.3766 0 0 0 .68639 1.19363l8.22157 4.75946.06223.03583 4.04856 2.3458-.01131-2.06106.0075-1.1446.0038.01885v-.38467c0-.23006.1188-.43371.29605-.56005l.264-.15086.12633-.06977h-.0075l4.80283-2.7795a1.3803 1.3803 0 0 0 .68639-1.19551V6.13505a1.3803 1.3803 0 0 0-.68642-1.19552m-9.85269 9.68863a1.4275 1.4275 0 0 1-.39976 1.3841 1.4086 1.4086 0 0 1-1.97054 0 1.4199 1.4199 0 0 1 0-2.06294 1.4086 1.4086 0 0 1 2.0422.07543l3.32822-1.91585.6864.38656zm5.77019-2.41367a1.4086 1.4086 0 0 1-1.97054 0 1.4256 1.4256 0 0 1-.3696-1.47837l-.0132.0075-3.7525-2.1723-.05657.05656a1.4086 1.4086 0 0 1-1.97053 0 1.4199 1.4199 0 0 1 0-2.06293 1.4086 1.4086 0 0 1 1.97242 0c.3941.37713.52422.91832.39033 1.40672l3.7808 2.20059.01886-.01886a1.4086 1.4086 0 0 1 1.97242 0 1.42746 1.42746 0 0 1 0 2.06105z"/></svg>"#;
        assert!(valid_inline_svg(Some(deepl)).is_some());
    }
}
