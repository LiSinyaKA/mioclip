pub mod detect;
pub mod hook;
pub mod html;
pub mod manifest;
pub mod rules;
pub mod secret;
pub mod tld;
pub mod types;

#[cfg(target_os = "macos")]
pub(crate) mod macos;

#[cfg(windows)]
pub mod capture;
#[cfg(target_os = "macos")]
#[path = "macos/capture.rs"]
pub mod capture;

#[cfg(windows)]
pub mod win;
#[cfg(target_os = "macos")]
#[path = "macos/win.rs"]
pub mod win;

pub use html::html_to_markdown;
pub use rules::{
    AppCaptureMode, AppRule, contains_ignore_case, is_browser_page_excluded, is_url_excluded,
    match_app_rule, matches_excluded_app,
};
pub use types::{Anchor, CaptureMethod, Place, Point, PosLevel, Rect, Selection};

#[cfg(any(windows, target_os = "macos"))]
pub use capture::{
    Engine, fetch_deferred_selection_with_shortcut, fetch_deferred_text, fetch_deferred_text_with,
    fetch_deferred_text_with_shortcut,
};
#[cfg(any(windows, target_os = "macos"))]
pub use hook::MouseHook;
pub use hook::gesture::{
    Event, GestureDetector, MouseEventKind, RawMouseEvent, Trigger, TriggerKind,
};

#[cfg(windows)]
pub fn system_is_chinese() -> bool {
    unsafe {
        let lang_id = windows::Win32::Globalization::GetUserDefaultUILanguage();
        (lang_id & 0x00FF) == 0x0004
    }
}

#[cfg(target_os = "macos")]
pub fn system_is_chinese() -> bool {
    macos::ffi::preferred_language_is_chinese()
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn system_is_chinese() -> bool {
    std::env::var("LANG")
        .map(|s| s.starts_with("zh"))
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn system_is_dark() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut data: u32 = 1;
    let mut size: u32 = 4;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    if res.is_ok() { data == 0 } else { true }
}

#[cfg(target_os = "macos")]
pub fn system_is_dark() -> bool {
    macos::ffi::apple_interface_is_dark()
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn system_is_dark() -> bool {
    true
}
