pub(crate) mod hook;
pub(crate) mod x11;

pub(crate) fn is_wayland_session() -> bool {
    if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
        return true;
    }
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("wayland"))
}
