//! Spike: prove the load-bearing gpui behaviours before rewriting the bar.
//!
//! 1. a `PopUp` window can be created transparent, unfocused, parked offscreen
//! 2. `WS_EX_NOACTIVATE` can be applied through the raw handle, and the window
//!    still receives clicks and repaints
//! 3. Win32-level show / hide / reposition drives the window without gpui ever
//!    seeing a close, and gpui repaints after each show
//! 4. a tray icon created on the main thread keeps working inside gpui's
//!    message pump
//!
//! While running, the bar reappears near the cursor every few seconds; the
//! console logs what the system thinks of the window at each step.

use std::time::Duration;

use gpui::{
    App, Bounds, Context, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, div, point, prelude::*, px, rgba, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
    SetWindowPos, ShowWindow,
};

const BAR: (f32, f32) = (300.0, 44.0);

struct SpikeBar {
    clicks: usize,
}

impl Render for SpikeBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks;
        let button = |id: &'static str| {
            div()
                .id(id)
                .size(px(32.))
                .rounded(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .hover(|s| s.bg(rgba(0xffffff2e)))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, _, _| this.clicks += 1),
                )
                .child(div().size(px(16.)).bg(rgba(0xffffffe8)))
        };

        div().size_full().flex().items_center().child(
            div()
                .flex()
                .items_center()
                .h(px(40.0))
                .px_2()
                .gap_1()
                .rounded(px(20.0))
                .bg(rgba(0x2b2b2ef2))
                .border_1()
                .border_color(rgba(0xffffff1a))
                .shadow_lg()
                .child(button("copy"))
                .child(button("search"))
                .child(div().w_px().h(px(20.)).bg(rgba(0xffffff33)))
                .child(button("open"))
                .child(
                    div()
                        .px_2()
                        .text_size(px(13.))
                        .text_color(rgba(0xffffffe0))
                        .child(format!("{clicks} 次点击")),
                ),
        )
    }
}

fn hwnd_of(window: &Window) -> Option<HWND> {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return None;
    };
    match handle.as_raw() {
        RawWindowHandle::Win32(w) => Some(HWND(w.hwnd.get() as *mut _)),
        _ => None,
    }
}

fn main() {
    tracing_subscriber::fmt::init();

    gpui_kit::application().run(|cx: &mut App| {
        // 4. the tray shares gpui's pump: same thread, ordinary message window.
        let menu = muda::Menu::new();
        let quit = muda::MenuItem::with_id("quit", "退出 spike", true, None);
        menu.append(&quit).unwrap();
        let icon = tray_icon::Icon::from_rgba(vec![40u8; 32 * 32 * 4], 32, 32).unwrap();
        let tray = tray_icon::TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("flyclip spike")
            .with_icon(icon)
            .build()
            .unwrap();
        muda::MenuEvent::set_event_handler(Some(std::sync::Arc::new(|event: muda::MenuEvent| {
            if event.id.as_ref() == "quit" {
                println!("tray quit clicked; pump is alive");
            }
        })));
        std::mem::forget(tray);

        let offscreen = Bounds {
            origin: point(px(-32000.0), px(-32000.0)),
            size: size(px(BAR.0), px(BAR.1)),
        };
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(offscreen)),
                    window_background: WindowBackgroundAppearance::Transparent,
                    titlebar: None,
                    focus: false,
                    show: true,
                    kind: WindowKind::PopUp,
                    is_movable: false,
                    ..Default::default()
                },
                |window, cx| {
                    // 1+2. patch the styles gpui does not expose, before the
                    // first frame can flash anywhere.
                    if let Some(hwnd) = hwnd_of(window) {
                        let current = unsafe {
                            windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                                hwnd,
                                windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE,
                            )
                        };
                        let wanted =
                            (windows::Win32::UI::WindowsAndMessaging::WS_EX_NOACTIVATE).0 as isize;
                        unsafe {
                            windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                                hwnd,
                                windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE,
                                current | wanted,
                            )
                        };
                    }
                    cx.new(|_| SpikeBar { clicks: 0 })
                },
            )
            .unwrap();

        let hwnd = handle
            .update(cx, |_, window, _| hwnd_of(window).expect("native handle"))
            .unwrap();

        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        };

        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(3000))
                    .await;

                let mut cursor = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut cursor);
                };
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        cursor.x,
                        cursor.y + 24,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                };
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                };
                println!("shown at {:?}", (cursor.x, cursor.y));

                cx.background_executor()
                    .timer(Duration::from_millis(1600))
                    .await;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                };
                println!("hidden");
            }
        })
        .detach();
    });
}
