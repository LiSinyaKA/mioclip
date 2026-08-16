//! The action bar window: placement, showing, hiding.
//!
//! The GPUI window is created once, off screen, and thereafter moved, shown and
//! hidden purely through Win32 — GPUI closes are final, and creation is both
//! too slow and too flashy to repeat per selection.

use flyclip_core::{Anchor, Place, Point, Rect};
use gpui::{
    App, Size, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point,
    prelude::*, px, size,
};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos,
};

use crate::win;
use crate::bar_view::{BarEntry, BarView, BAR_H};

/// Reference DPI. Windows expresses scaling relative to this.
const BASE_DPI: u32 = 96;

/// Where the window waits between selections, so the creation frame is never
/// seen on any monitor.
const OFFSCREEN: gpui::Bounds<gpui::Pixels> = gpui::Bounds {
    origin: point(px(-32000.0), px(-32000.0)),
    size: size(px(240.0), px(BAR_H)),
};

/// Compute the bar's physical top-left corner.
///
/// Pure so the fiddly parts — centring, edge flipping, clamping — can be tested
/// without a desktop. All units are physical pixels on the virtual screen, so
/// coordinates may legitimately be negative on multi-monitor setups.
pub fn place(anchor: Anchor, size: (i32, i32), work: Rect) -> Point {
    let (w, h) = size;

    // Centred on the anchor horizontally: the bar reads as belonging to the
    // text rather than hanging off one end of it.
    let mut x = anchor.x - w / 2;

    let mut y = match anchor.place {
        Place::Below => anchor.avoid_bottom,
        Place::Above => anchor.avoid_top - h,
    };

    // If the preferred side does not fit, use the other one. Flipping keeps the
    // bar next to the selection; clamping would slide it along an edge and
    // leave it pointing at nothing.
    //
    // The flip goes to the *other edge of the band*, not to the other side of
    // the same point. Reflecting around one point is what put the bar back on
    // top of a selection at the bottom of the screen: the point was the band's
    // lower edge, so flipping around it spanned the text exactly.
    if anchor.place == Place::Below && y + h > work.bottom {
        y = anchor.avoid_top - h;
    } else if anchor.place == Place::Above && y < work.top {
        y = anchor.avoid_bottom;
    }

    // Clamp as a last resort, for selections near a corner where neither side
    // fits. `max` guards the degenerate case of a work area narrower than the
    // bar, where the clamp range would otherwise be inverted.
    x = x.clamp(work.left, (work.right - w).max(work.left));
    y = y.clamp(work.top, (work.bottom - h).max(work.top));

    Point::new(x, y)
}

/// Work area (screen minus taskbar) and scaling of the monitor nearest a point.
///
/// Both come from the same monitor, and that monitor is chosen by *where the
/// bar is going*, not by where it happens to be. Asking the bar's own window
/// for its DPI answers a different question — the monitor it was last shown on
/// — and gets the size wrong for the first frame after a selection on a screen
/// that scales differently.
pub fn monitor_near(point: Point) -> Option<(Rect, u32)> {
    // SAFETY: a value-in, handle-out lookup; NEAREST never returns null.
    let monitor = unsafe {
        MonitorFromPoint(
            POINT {
                x: point.x,
                y: point.y,
            },
            MONITOR_DEFAULTTONEAREST,
        )
    };

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `cbSize` is set, as the API requires.
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return None;
    }

    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    // SAFETY: writes two u32s. Effective DPI is the one that accounts for the
    // user's scaling setting, which is what the bar has to match.
    let dpi = match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
    {
        Ok(()) if dpi_x > 0 => dpi_x,
        _ => BASE_DPI,
    };

    Some((
        Rect {
            left: info.rcWork.left,
            top: info.rcWork.top,
            right: info.rcWork.right,
            bottom: info.rcWork.bottom,
        },
        dpi,
    ))
}

/// A non-activating floating bar.
pub struct Bar {
    handle: gpui::WindowHandle<BarView>,
    view: gpui::Entity<BarView>,
    hwnd: HWND,
    /// The logical size [`set_actions`](Self::set_actions) last asked for.
    ///
    /// Held here because the physical placement in [`show_at`] needs the size
    /// the *next* frame will have, and reading it back from the window can
    /// only ever return the previous one.
    logical_size: (f32, f32),
    /// The rectangle the bar last occupied, physical: origin and size as
    /// placed by `SetWindowPos`. The tooltip hangs off this.
    placed: (i32, i32, i32, i32),
}

impl Bar {
    /// Create the window, parked off screen and hidden.
    ///
    /// `show: true` at creation is deliberate: GPUI only starts rendering a
    /// window it believes is shown, and the bar must be ready to appear with
    /// its content already drawn. The window is then hidden at the Win32
    /// level, which GPUI never hears about.
    pub fn open(cx: &mut App) -> anyhow::Result<Self> {
        let view = cx.new(|_| BarView::new());

        let handle = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(OFFSCREEN)),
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
                    let hwnd = win::hwnd_of(window)
                        .ok_or_else(|| anyhow::anyhow!("GPUI window has no native handle"))
                        .expect("the native window exists during the build callback");
                    win::make_non_activating(hwnd);
                    win::park_offscreen(hwnd);
                    win::hide_native(hwnd);
                    view.clone()
                }
            },
        )?;

        let hwnd = handle
            .update(cx, |_, window, _| win::hwnd_of(window).expect("native handle"))?;
        Ok(Self {
            handle,
            view,
            hwnd,
            logical_size: (240.0, BAR_H),
            placed: (-32000, -32000, 240, 40),
        })
    }

    pub fn view(&self) -> &gpui::Entity<BarView> {
        &self.view
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// The rectangle the bar last occupied on screen, physical pixels.
    pub fn placed_rect(&self) -> (i32, i32, i32, i32) {
        self.placed
    }

    /// Replace the buttons and resize the window to fit them.
    pub fn set_actions(&mut self, entries: Vec<BarEntry>, cx: &mut App) {
        let width = crate::bar_view::estimate_width(&entries);
        let logical = Size {
            width: px(width),
            height: px(BAR_H),
        };
        self.logical_size = (width, BAR_H);
        let _ = self.handle.update(cx, |view, window, cx| {
            view.set_entries(entries, cx);
            window.resize(logical);
        });
    }

    /// Position and show the bar, without disturbing the foreground window.
    pub fn show_at(&mut self, anchor: Anchor) {
        // Which monitor the bar belongs to is decided by the selection, so
        // sample the band's own middle rather than either edge.
        let on = Point::new(anchor.x, (anchor.avoid_top + anchor.avoid_bottom) / 2);
        let found = monitor_near(on);
        // Falling back here puts the bar on the primary monitor no matter where
        // the user was looking, so it is worth knowing when it happens.
        let (work, dpi) = found.unwrap_or((
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            BASE_DPI,
        ));
        let size = self.physical_size(dpi);
        let pos = place(anchor, size, work);

        tracing::debug!(
            width = size.0,
            height = size.1,
            dpi,
            monitor = found.is_some(),
            work = ?(work.left, work.top, work.right, work.bottom),
            at = ?(pos.x, pos.y),
            "placing the bar"
        );

        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                pos.x,
                pos.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        self.placed = (pos.x, pos.y, size.0, size.1);
        win::show_without_activating(self.hwnd);

        // Read back rather than trust the calls above. A window can be at the
        // right coordinates, styled correctly, and still not on screen — zero
        // sized, clipped to another monitor, or never actually shown. Only the
        // system's own answer settles it.
        let (rect, visible, styles) = win::describe(self.hwnd);
        tracing::debug!(
            visible,
            rect = ?rect,
            topmost = styles.contains("topmost"),
            "bar window as the system sees it"
        );
    }

    pub fn hide(&self) {
        win::hide_native(self.hwnd);
    }

    /// The bar's size in physical pixels on a monitor of the given DPI.
    ///
    /// The size itself is in logical units and comes from `set_actions`; only
    /// the scaling is per-monitor, and the caller supplies it for the monitor
    /// the bar is about to appear on.
    fn physical_size(&self, dpi: u32) -> (i32, i32) {
        let (width, height) = self.logical_size;
        let scale = dpi as f32 / BASE_DPI as f32;
        (
            (width * scale).round() as i32,
            (height * scale).round() as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: (i32, i32) = (240, 36);

    fn work() -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040, // 1080 minus a taskbar
        }
    }

    /// An anchor whose band is a single line of text `TEXT_H` tall, with `y`
    /// as the edge the preferred side hangs off.
    const TEXT_H: i32 = 20;

    fn anchor(x: i32, y: i32, place: Place) -> Anchor {
        match place {
            Place::Below => Anchor {
                x,
                avoid_top: y - TEXT_H,
                avoid_bottom: y,
                place,
            },
            Place::Above => Anchor {
                x,
                avoid_top: y,
                avoid_bottom: y + TEXT_H,
                place,
            },
        }
    }

    #[test]
    fn centres_horizontally_on_the_anchor() {
        let p = place(anchor(500, 300, Place::Below), BAR, work());
        assert_eq!(p.x, 500 - 120);
    }

    #[test]
    fn below_places_top_edge_at_the_anchor() {
        let p = place(anchor(500, 300, Place::Below), BAR, work());
        assert_eq!(p.y, 300);
    }

    #[test]
    fn above_places_bottom_edge_at_the_anchor() {
        let p = place(anchor(500, 300, Place::Above), BAR, work());
        assert_eq!(p.y, 300 - 36);
    }

    /// The bar must clear the text it flipped over, not land on it. From a
    /// real log: a selection at the bottom of the screen got a bar occupying
    /// exactly the same rows as the text.
    #[test]
    fn flips_up_clear_of_the_text_when_it_would_fall_off_the_bottom() {
        // Band 1000..1020, no room for a 36px bar below it.
        let a = anchor(500, 1020, Place::Below);
        let p = place(a, BAR, work());
        assert_eq!(p.y, 1000 - 36, "bottom edge at the top of the band");
        assert!(
            p.y + BAR.1 <= a.avoid_top,
            "the bar must end above the text, not over it"
        );
    }

    #[test]
    fn flips_down_clear_of_the_text_when_it_would_fall_off_the_top() {
        let a = anchor(500, 10, Place::Above);
        let p = place(a, BAR, work());
        assert_eq!(p.y, 30, "top edge at the bottom of the band");
        assert!(p.y >= a.avoid_bottom);
    }

    #[test]
    fn clamps_to_the_left_edge() {
        let p = place(anchor(10, 300, Place::Below), BAR, work());
        assert_eq!(p.x, 0);
    }

    #[test]
    fn clamps_to_the_right_edge() {
        let p = place(anchor(1915, 300, Place::Below), BAR, work());
        assert_eq!(p.x, 1920 - 240);
    }

    /// A monitor left of the primary has negative coordinates, and clamping
    /// must respect its bounds rather than assuming the origin is zero.
    #[test]
    fn respects_a_monitor_with_negative_coordinates() {
        let left_monitor = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let p = place(anchor(-1915, 300, Place::Below), BAR, left_monitor);
        assert_eq!(p.x, -1920);

        let p = place(anchor(-5, 300, Place::Below), BAR, left_monitor);
        assert_eq!(p.x, -240);
    }

    /// Degenerate case: a work area narrower than the bar would invert the
    /// clamp range and panic if the bounds were not ordered.
    #[test]
    fn survives_a_work_area_smaller_than_the_bar() {
        let tiny = Rect {
            left: 0,
            top: 0,
            right: 100,
            bottom: 20,
        };
        let p = place(anchor(50, 10, Place::Below), BAR, tiny);
        assert_eq!(p, Point::new(0, 0));
    }
}
