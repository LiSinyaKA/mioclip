//! Embedded assets: the icon set, baked into the binary.
//!
//! GPUI loads SVGs through an [`AssetSource`]; shipping one that answers from
//! `include_bytes!` keeps flyclip a single file with no resources on disk.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

/// Every icon this build knows about, as `(path, bytes)`.
const ICONS: &[(&str, &[u8])] = &[
    (
        "icons/close.svg",
        include_bytes!("../assets/icons/close.svg"),
    ),
    (
        "flyclip_icon.png",
        include_bytes!("../../../assets/flyclip_icon.png"),
    ),
    ("icons/copy.svg", include_bytes!("../assets/icons/copy.svg")),
    (
        "icons/paste.svg",
        include_bytes!("../assets/icons/paste.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../assets/icons/search.svg"),
    ),
    ("icons/link.svg", include_bytes!("../assets/icons/link.svg")),
    ("icons/mail.svg", include_bytes!("../assets/icons/mail.svg")),
    ("icons/home.svg", include_bytes!("../assets/icons/home.svg")),
    ("icons/grid.svg", include_bytes!("../assets/icons/grid.svg")),
    (
        "icons/sliders.svg",
        include_bytes!("../assets/icons/sliders.svg"),
    ),
    ("icons/info.svg", include_bytes!("../assets/icons/info.svg")),
    (
        "icons/folder.svg",
        include_bytes!("../assets/icons/folder.svg"),
    ),
    (
        "icons/trash.svg",
        include_bytes!("../assets/icons/trash.svg"),
    ),
    (
        "icons/refresh.svg",
        include_bytes!("../assets/icons/refresh.svg"),
    ),
    (
        "icons/palette.svg",
        include_bytes!("../assets/icons/palette.svg"),
    ),
    (
        "icons/translate.svg",
        include_bytes!("../assets/icons/translate.svg"),
    ),
    (
        "icons/sparkles.svg",
        include_bytes!("../assets/icons/sparkles.svg"),
    ),
    ("icons/edit.svg", include_bytes!("../assets/icons/edit.svg")),
    ("icons/chat.svg", include_bytes!("../assets/icons/chat.svg")),
    ("icons/code.svg", include_bytes!("../assets/icons/code.svg")),
    (
        "icons/terminal.svg",
        include_bytes!("../assets/icons/terminal.svg"),
    ),
    (
        "icons/calculator.svg",
        include_bytes!("../assets/icons/calculator.svg"),
    ),
    (
        "icons/globe.svg",
        include_bytes!("../assets/icons/globe.svg"),
    ),
    ("icons/star.svg", include_bytes!("../assets/icons/star.svg")),
    ("icons/pin.svg", include_bytes!("../assets/icons/pin.svg")),
    ("icons/tag.svg", include_bytes!("../assets/icons/tag.svg")),
    ("icons/book.svg", include_bytes!("../assets/icons/book.svg")),
    ("icons/zap.svg", include_bytes!("../assets/icons/zap.svg")),
    (
        "icons/rocket.svg",
        include_bytes!("../assets/icons/rocket.svg"),
    ),
    ("icons/lock.svg", include_bytes!("../assets/icons/lock.svg")),
    (
        "icons/wrench.svg",
        include_bytes!("../assets/icons/wrench.svg"),
    ),
    ("icons/bot.svg", include_bytes!("../assets/icons/bot.svg")),
    (
        "icons/file-text.svg",
        include_bytes!("../assets/icons/file-text.svg"),
    ),
    (
        "icons/share.svg",
        include_bytes!("../assets/icons/share.svg"),
    ),
    (
        "icons/download.svg",
        include_bytes!("../assets/icons/download.svg"),
    ),
    (
        "icons/compass.svg",
        include_bytes!("../assets/icons/compass.svg"),
    ),
    ("icons/wand.svg", include_bytes!("../assets/icons/wand.svg")),
    (
        "icons/scissors.svg",
        include_bytes!("../assets/icons/scissors.svg"),
    ),
    (
        "icons/qr-code.svg",
        include_bytes!("../assets/icons/qr-code.svg"),
    ),
    (
        "icons/highlighter.svg",
        include_bytes!("../assets/icons/highlighter.svg"),
    ),
    (
        "icons/clock.svg",
        include_bytes!("../assets/icons/clock.svg"),
    ),
    (
        "icons/calendar.svg",
        include_bytes!("../assets/icons/calendar.svg"),
    ),
    (
        "icons/quote.svg",
        include_bytes!("../assets/icons/quote.svg"),
    ),
    (
        "icons/list-todo.svg",
        include_bytes!("../assets/icons/list-todo.svg"),
    ),
    (
        "icons/brain.svg",
        include_bytes!("../assets/icons/brain.svg"),
    ),
    ("icons/hash.svg", include_bytes!("../assets/icons/hash.svg")),
    ("icons/send.svg", include_bytes!("../assets/icons/send.svg")),
    (
        "icons/bookmark.svg",
        include_bytes!("../assets/icons/bookmark.svg"),
    ),
    ("icons/key.svg", include_bytes!("../assets/icons/key.svg")),
    (
        "icons/database.svg",
        include_bytes!("../assets/icons/database.svg"),
    ),
    (
        "icons/braces.svg",
        include_bytes!("../assets/icons/braces.svg"),
    ),
    (
        "icons/image.svg",
        include_bytes!("../assets/icons/image.svg"),
    ),
    (
        "icons/shield.svg",
        include_bytes!("../assets/icons/shield.svg"),
    ),
    (
        "icons/external-link.svg",
        include_bytes!("../assets/icons/external-link.svg"),
    ),
    (
        "icons/monitor.svg",
        include_bytes!("../assets/icons/monitor.svg"),
    ),
    ("icons/moon.svg", include_bytes!("../assets/icons/moon.svg")),
    ("icons/sun.svg", include_bytes!("../assets/icons/sun.svg")),
    ("icons/plus.svg", include_bytes!("../assets/icons/plus.svg")),
    (
        "icons/external.svg",
        include_bytes!("../assets/icons/external.svg"),
    ),
    (
        "icons/hourglass.svg",
        include_bytes!("../assets/icons/hourglass.svg"),
    ),
    (
        "icons/checkbox.svg",
        include_bytes!("../assets/icons/checkbox.svg"),
    ),
    (
        "icons/checkbox-on.svg",
        include_bytes!("../assets/icons/checkbox-on.svg"),
    ),
    ("icons/type.svg", include_bytes!("../assets/icons/type.svg")),
    (
        "icons/chevron-down.svg",
        include_bytes!("../assets/icons/chevron-down.svg"),
    ),
    (
        "icons/chevron-up.svg",
        include_bytes!("../assets/icons/chevron-up.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../assets/icons/check.svg"),
    ),
    (
        "icons/extensions.svg",
        include_bytes!("../assets/icons/extensions.svg"),
    ),
    (
        "icons/error.svg",
        include_bytes!("../assets/icons/error.svg"),
    ),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(known, _)| *known == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(known, _)| known.starts_with(path))
            .map(|(known, _)| SharedString::from(*known))
            .collect())
    }
}

pub(crate) fn ui_icon(path: &'static str, size: f32, color: gpui::Rgba) -> gpui::Svg {
    use gpui::Styled;
    gpui::svg()
        .path(path)
        .size(gpui::px(size))
        .text_color(color)
        .flex_shrink_0()
}
