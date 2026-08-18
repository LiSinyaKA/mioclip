//! The tooltip window: what the buttons whisper when hovered.
//!
//! GPUI paints its tooltips inside the window that asked for them, and the
//! bar's window is exactly the size of its pill — a tooltip there would be
//! clipped to nothing. So the tooltip is its own window, created once and
//! hidden, shown below the bar on hover with the same never-activate
//! treatment as the bar itself.

use flyclip_core::{Point, Rect};
use gpui::{
    App, Context, Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div,
    point, prelude::*, px, size,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos,
};

use crate::bar::monitor_near;
use crate::win;

/// Tooltip bubble height in logical pixels; the window's logical width comes
/// from the text.
const TIP_H: f32 = 26.0;
/// Gap between the bar and the tooltip, physical pixels.
const GAP: i32 = 6;

const TIP_BG: gpui::Rgba = crate::rgba_const(0x1a1a1cf6);
const TIP_BORDER: gpui::Rgba = crate::rgba_const(0xffffff26);
const TIP_TEXT: gpui::Rgba = crate::rgba_const(0xf0f0f2ff);

pub struct TooltipView {
    text: gpui::SharedString,
}

impl TooltipView {
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = text.into();
        cx.notify();
    }
}

impl Render for TooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(9.0))
            .rounded(px(6.0))
            .bg(TIP_BG)
            .border_1()
            .border_color(TIP_BORDER)
            .text_size(px(12.0))
            .text_color(TIP_TEXT)
            .child(self.text.clone())
    }
}

#[derive(Clone)]
pub struct Tooltip {
    handle: gpui::WindowHandle<TooltipView>,
    hwnd: HWND,
}

impl Tooltip {
    /// Create the window, parked off screen and hidden — same dance as the
    /// bar: GPUI must believe the window is shown to render it, and Win32
    /// keeps it out of sight until wanted.
    pub fn open(cx: &mut App) -> anyhow::Result<Self> {
        let view = cx.new(|_| TooltipView {
            text: String::new().into(),
        });
        let handle = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(gpui::Bounds {
                    origin: point(px(-32000.0), px(-32000.0)),
                    size: size(px(60.0), px(TIP_H)),
                })),
                window_background: WindowBackgroundAppearance::Transparent,
                titlebar: None,
                focus: false,
                show: true,
                kind: WindowKind::PopUp,
                is_movable: false,
                ..Default::default()
            },
            {
                let view = view.clone();
                move |window, _cx| {
                    let hwnd = win::hwnd_of(window).expect("native handle in build callback");
                    win::make_non_activating(hwnd);
                    win::park_offscreen(hwnd);
                    win::hide_native(hwnd);
                    view.clone()
                }
            },
        )?;
        let hwnd = handle.update(cx, |_, window, _| {
            win::hwnd_of(window).expect("native handle")
        })?;
        Ok(Self { handle, hwnd })
    }

    /// Show `text` centred under the bar's on-screen rectangle, flipping above
    /// the bar when there is no room below.
    pub fn show_below(&self, bar: (i32, i32, i32, i32), text: &str, cx: &mut App) {
        let (logical_w, dpi) = self.measure(text, bar);
        let scale = dpi as f32 / 96.0;
        let w = (logical_w * scale).round() as i32;
        let h = (TIP_H * scale).round() as i32;

        // Which monitor the tooltip belongs to is decided by the bar, not by
        // wherever the tooltip last was.
        let centre = Point::new(bar.0 + bar.2 / 2, bar.1 + bar.3 / 2);
        let (work, _) = monitor_near(centre).unwrap_or((
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            96,
        ));

        let mut x = bar.0 + bar.2 / 2 - w / 2;
        x = x.clamp(work.left, (work.right - w).max(work.left));

        let below = bar.1 + bar.3 + GAP;
        let y = if below + h <= work.bottom {
            below
        } else {
            bar.1 - h - GAP
        };

        let _ = self.handle.update(cx, |view, window, cx| {
            view.set_text(text, cx);
            window.resize(gpui::size(px(logical_w), px(TIP_H)));
        });
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        win::show_without_activating(self.hwnd);
    }

    pub fn hide(&self) {
        win::hide_native(self.hwnd);
    }

    /// Estimated logical width and the DPI of the monitor under the bar.
    fn measure(&self, text: &str, bar: (i32, i32, i32, i32)) -> (f32, u32) {
        let centre = Point::new(bar.0 + bar.2 / 2, bar.1 + bar.3 / 2);
        let dpi = monitor_near(centre).map(|(_, dpi)| dpi).unwrap_or(96);
        // Same CJK-aware estimate the bar uses for its own buttons; generous
        // rather than exact, since the text is centred anyway.
        let units: f32 = text
            .chars()
            .map(|c| if (c as u32) > 0x2E80 { 2.0 } else { 1.0 })
            .sum();
        ((units * 6.5 + 18.0).max(24.0), dpi)
    }
}
