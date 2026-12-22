//! Pure-Rust X11 connection manager, interned atoms, and unit-tested helpers.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Mutex;

use x11rb::atom_manager;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

atom_manager! {
    pub(crate) Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_WM_PID,
        _NET_WM_NAME,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_UTILITY,
        _NET_WM_WINDOW_TYPE_TOOLBAR,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_WINDOW_TYPE_POPUP_MENU,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_STATE_SKIP_PAGER,
        _NET_WM_STATE_STICKY,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_WORKAREA,
        _NET_FRAME_EXTENTS,
        WM_CLASS,
        WM_NAME,
        WM_HINTS,
        UTF8_STRING,
        PRIMARY,
        CLIPBOARD,
        TARGETS,
        TIMESTAMP,
        MULTIPLE,
        INCR,
        MIOCLIP_SEL_PROP,
        TEXT_PLAIN_UTF8: b"text/plain;charset=utf-8",
        TEXT_HTML: b"text/html",
        IMAGE_PNG: b"image/png",
        TEXT_URI_LIST: b"text/uri-list",
        GNOME_COPIED_FILES: b"x-special/gnome-copied-files",
        RESOURCE_MANAGER,
    }
}

pub(crate) struct X11Client {
    pub conn: RustConnection,
    pub screen_num: usize,
    pub root: Window,
    pub atoms: Atoms,
}

impl X11Client {
    pub fn connect() -> Option<Self> {
        let (conn, screen_num) = RustConnection::connect(None).ok()?;
        let root = conn.setup().roots.get(screen_num)?.root;
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
        Some(Self {
            conn,
            screen_num,
            root,
            atoms,
        })
    }

    pub fn get_property_u32(&self, window: Window, property: u32) -> Option<Vec<u32>> {
        let reply = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, 4096)
            .ok()?
            .reply()
            .ok()?;
        if reply.format != 32 || reply.value.is_empty() {
            return None;
        }
        reply.value32().map(|it| it.collect())
    }

    pub fn get_property_bytes(
        &self,
        window: Window,
        property: u32,
        max_words: u32,
    ) -> Option<Vec<u8>> {
        let reply = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, max_words)
            .ok()?
            .reply()
            .ok()?;
        if reply.format != 8 || reply.value.is_empty() {
            return None;
        }
        Some(reply.value)
    }
}

static SHARED_CLIENT: Mutex<Option<X11Client>> = Mutex::new(None);

/// Runs `f` with a lazily-connected shared X11 client.
/// Returns `None` cleanly when `$DISPLAY` is unset or the X server is unreachable.
pub(crate) fn with_client<T>(f: impl FnOnce(&X11Client) -> Option<T>) -> Option<T> {
    let mut guard = SHARED_CLIENT.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = X11Client::connect();
    }
    let client = guard.as_ref()?;
    f(client)
}

/// Returns true if the XFixes cursor name represents a text selection I-beam.
pub(crate) fn is_ibeam_cursor_name(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "xterm" | "text" | "ibeam" | "i-beam" | "vertical-text" | "ibeam-cursor" | "text_cursor"
    )
}

/// Parses `Xft.dpi` from the X11 `RESOURCE_MANAGER` property string.
pub(crate) fn parse_xft_dpi(resource_manager: &str) -> Option<f64> {
    for line in resource_manager.lines() {
        let trimmed = line.trim();
        let Some((key, val)) = trimmed.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("xft.dpi")
            && let Ok(dpi) = val.trim().parse::<f64>()
            && dpi.is_finite()
            && dpi > 0.0
        {
            return Some(dpi);
        }
    }
    None
}

/// Parses an X11 `WM_CLASS` property (`instance\0class\0`) into `(instance, class)`.
pub(crate) fn parse_wm_class(raw: &[u8]) -> (Option<String>, Option<String>) {
    let mut parts = raw.split(|&b| b == 0).filter(|p| !p.is_empty());
    let instance = parts
        .next()
        .map(|b| String::from_utf8_lossy(b).trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let class = parts
        .next()
        .map(|b| String::from_utf8_lossy(b).trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    (instance, class)
}

pub(crate) fn file_uri_from_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut uri = String::with_capacity(7 + raw.len());
    uri.push_str("file://");
    for &b in raw.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(b as char);
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

pub(crate) fn format_uri_list(paths: &[&Path]) -> String {
    let mut out = String::new();
    for path in paths {
        if !out.is_empty() {
            out.push_str("\r\n");
        }
        out.push_str(&file_uri_from_path(path));
    }
    out.push_str("\r\n");
    out
}

pub(crate) fn format_gnome_copied_files(paths: &[&Path]) -> String {
    let mut out = String::from("copy");
    for path in paths {
        out.push('\n');
        out.push_str(&file_uri_from_path(path));
    }
    out
}

/// Parses Hyprland IPC `j/cursorpos` JSON (`{"x": 123, "y": 456}`).
pub(crate) fn parse_hyprland_cursor_pos(raw: &str) -> Option<crate::types::Point> {
    let v: serde_json::Value = serde_json::from_str(raw.trim()).ok()?;
    let x = v.get("x")?.as_f64()?;
    let y = v.get("y")?.as_f64()?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(crate::types::Point::new(x.round() as i32, y.round() as i32))
}

/// Parses Hyprland IPC `j/activewindow` JSON into `(process, class_name, title)`.
pub(crate) fn parse_hyprland_active_window(
    raw: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    let v: serde_json::Value = serde_json::from_str(raw.trim()).ok()?;
    let class = v
        .get("class")
        .and_then(|c| c.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let title = v
        .get("title")
        .and_then(|t| t.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let process = v
        .get("pid")
        .and_then(|p| p.as_u64())
        .and_then(|pid| {
            let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
            let name = comm.trim();
            (!name.is_empty()).then(|| name.to_ascii_lowercase())
        })
        .or_else(|| class.clone())
        .unwrap_or_default();
    if process.is_empty() && class.is_none() && title.is_none() {
        return None;
    }
    Some((process, class, title))
}

fn hyprland_query(command: &[u8]) -> Option<String> {
    use std::io::{Read as _, Write as _};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let his = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let his = his.trim();
    if his.is_empty() {
        return None;
    }
    let mut candidates = Vec::with_capacity(2);
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        candidates.push(
            std::path::PathBuf::from(runtime_dir)
                .join("hypr")
                .join(his)
                .join(".socket.sock"),
        );
    }
    candidates.push(
        std::path::PathBuf::from("/tmp/hypr")
            .join(his)
            .join(".socket.sock"),
    );

    let timeout = Some(Duration::from_millis(150));
    for path in candidates {
        let Ok(mut stream) = UnixStream::connect(&path) else {
            continue;
        };
        let _ = stream.set_read_timeout(timeout);
        let _ = stream.set_write_timeout(timeout);
        if stream.write_all(command).is_err() {
            continue;
        }
        let mut buf = Vec::with_capacity(512);
        if stream.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
            // Stream drops immediately here to avoid stalling Hyprland IPC.
            return String::from_utf8(buf).ok();
        }
    }
    None
}

pub(crate) fn hyprland_cursor_pos() -> Option<crate::types::Point> {
    parse_hyprland_cursor_pos(&hyprland_query(b"j/cursorpos")?)
}

pub(crate) fn hyprland_active_window() -> Option<(String, Option<String>, Option<String>)> {
    parse_hyprland_active_window(&hyprland_query(b"j/activewindow")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_text_ibeam_cursor_names_only() {
        for name in [
            "xterm",
            "TEXT",
            "ibeam",
            "i-beam",
            "vertical-text",
            "ibeam-cursor",
            "text_cursor",
        ] {
            assert!(is_ibeam_cursor_name(name), "{name} should be I-beam");
        }
        for name in [
            "",
            "left_ptr",
            "hand2",
            "sb_h_double_arrow",
            "watch",
            "default",
        ] {
            assert!(!is_ibeam_cursor_name(name), "{name} should not be I-beam");
        }
    }

    #[test]
    fn parses_xft_dpi_from_resource_manager() {
        assert_eq!(
            parse_xft_dpi("Xcursor.size: 24\nXft.dpi:\t144\n"),
            Some(144.0)
        );
        assert_eq!(parse_xft_dpi("xft.dpi: 120.5"), Some(120.5));
        assert_eq!(parse_xft_dpi("Xft.dpi: -1"), None);
        assert_eq!(parse_xft_dpi("Xcursor.size: 24"), None);
    }

    #[test]
    fn parses_wm_class_nul_delimited_pair() {
        assert_eq!(
            parse_wm_class(b"Navigator\0Firefox\0"),
            (Some("navigator".into()), Some("firefox".into()))
        );
        assert_eq!(parse_wm_class(b"Code\0"), (Some("code".into()), None));
        assert_eq!(parse_wm_class(b""), (None, None));
    }

    #[test]
    fn formats_uri_list_and_gnome_copied_files() {
        let paths = [Path::new("/tmp/a b/测试.gif"), Path::new("/tmp/two.gif")];
        assert_eq!(
            format_uri_list(&paths),
            "file:///tmp/a%20b/%E6%B5%8B%E8%AF%95.gif\r\nfile:///tmp/two.gif\r\n"
        );
        assert_eq!(
            format_gnome_copied_files(&paths),
            "copy\nfile:///tmp/a%20b/%E6%B5%8B%E8%AF%95.gif\nfile:///tmp/two.gif"
        );
    }

    #[test]
    fn parses_hyprland_cursor_pos_json() {
        assert_eq!(
            parse_hyprland_cursor_pos(r#"{"x": 420.6, "y": 199.2}"#),
            Some(crate::types::Point::new(421, 199))
        );
        assert_eq!(parse_hyprland_cursor_pos("{}"), None);
        assert_eq!(parse_hyprland_cursor_pos("not json"), None);
    }

    #[test]
    fn parses_hyprland_active_window_json() {
        assert_eq!(
            parse_hyprland_active_window(r#"{"class":"Alacritty","title":"zsh","pid":0}"#),
            Some((
                "alacritty".into(),
                Some("alacritty".into()),
                Some("zsh".into())
            ))
        );
        assert_eq!(parse_hyprland_active_window("{}"), None);
    }
}
