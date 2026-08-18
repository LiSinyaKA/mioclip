//! Embedded assets: the icon set, baked into the binary.
//!
//! GPUI loads SVGs through an [`AssetSource`]; shipping one that answers from
//! `include_bytes!` keeps flyclip a single file with no resources on disk.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

/// Every icon this build knows about, as `(path, bytes)`.
const ICONS: &[(&str, &[u8])] = &[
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
