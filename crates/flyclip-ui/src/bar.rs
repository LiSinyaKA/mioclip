//! The action bar window: placement, showing, hiding.

use flyclip_core::{Anchor, Place, Point, Rect};
use slint::ComponentHandle;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos,
};

use crate::win;
use crate::{ActionBar, ActionItem};

/// Reference DPI. Windows expresses scaling relative to this.
const BASE_DPI: u32 = 96;

/// Bar geometry in logical pixels, mirroring ui/bar.slint.
const BAR_HEIGHT: f32 = 30.0;
const PADDING: f32 = 3.0;
const SPACING: f32 = 2.0;

/// Approximate rendered width of one button.
///
/// A rough measure on purpose: it only has to be close enough to place the bar
/// before Slint has laid anything out. CJK glyphs are counted double because
/// they are close to square at this size, and under-counting them would clip
/// the last button.
fn button_width(label: &str) -> f32 {
    let units: f32 = label
        .chars()
        .map(|c| if (c as u32) > 0x2E80 { 2.0 } else { 1.0 })
        .sum();
    units * 7.0 + 20.0
}

/// Compute the bar's physical top-left corner.
///
/// Pure so the fiddly parts — centring, edge flipping, clamping — can be tested
/// without a desktop. All units are physical pixels on the virtual screen, so
/// coordinates may legitimately be negative on multi-monitor setups.
pub fn place(anchor: Anchor, size: (i32, i32), work: Rect) -> Point {
    let (w, h) = size;

    // Centred on the anchor horizontally: the bar reads as belonging to the
    // text rather than hanging off one end of it.
    let mut x = anchor.point.x - w / 2;

    let mut y = match anchor.place {
        Place::Below => anchor.point.y,
        Place::Above => anchor.point.y - h,
    };

    // If the preferred side does not fit, use the other one. Flipping keeps the
    // bar next to the selection; clamping would slide it along an edge and
    // leave it pointing at nothing.
    if anchor.place == Place::Below && y + h > work.bottom {
        y = anchor.point.y - h;
    } else if anchor.place == Place::Above && y < work.top {
        y = anchor.point.y;
    }

    // Clamp as a last resort, for selections near a corner where neither side
    // fits. `max` guards the degenerate case of a work area narrower than the
    // bar, where the clamp range would otherwise be inverted.
    x = x.clamp(work.left, (work.right - w).max(work.left));
    y = y.clamp(work.top, (work.bottom - h).max(work.top));

    Point::new(x, y)
}

/// Work area (screen minus taskbar) of the monitor nearest a point.
pub fn work_area_near(point: Point) -> Option<Rect> {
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
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return None;
    }

    Some(Rect {
        left: info.rcWork.left,
        top: info.rcWork.top,
        right: info.rcWork.right,
        bottom: info.rcWork.bottom,
    })
}

/// A non-activating floating bar.
///
/// The native window is created once, up front, and thereafter shown and hidden
/// purely through Win32. Slint's own `show`/`hide` are avoided after that point
/// for two reasons found empirically: `show` resets the extended styles that
/// make the bar non-activating, and `hide` on the last window ends the event
/// loop.
pub struct Bar {
    ui: ActionBar,
    hwnd: Option<HWND>,
    /// The logical size [`set_actions`](Self::set_actions) last asked for.
    ///
    /// Held here because Slint applies a resize on its next layout pass, which
    /// has not happened yet when the bar is placed in the same callback.
    /// Reading the size back from the window at that point returns whatever it
    /// was before — observed as 10x10 against a real window of 255x38, which
    /// placed the bar as if it were tiny.
    size: std::cell::Cell<(f32, f32)>,
}

impl Bar {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            ui: ActionBar::new()?,
            hwnd: None,
            size: std::cell::Cell::new((48.0, BAR_HEIGHT)),
        })
    }

    pub fn ui(&self) -> &ActionBar {
        &self.ui
    }

    pub fn hwnd(&self) -> Option<HWND> {
        self.hwnd
    }

    /// Create and configure the native window.
    ///
    /// Must run from inside the event loop — Slint has no native window before
    /// then — and should happen at startup, while the user is not selecting
    /// anything, since the toolkit briefly activates the window on creation.
    pub fn realize(&mut self) -> anyhow::Result<()> {
        if self.hwnd.is_some() {
            return Ok(());
        }

        self.ui.show()?;
        let hwnd = win::hwnd_of(self.ui.window())
            .ok_or_else(|| anyhow::anyhow!("Slint window has no native handle"))?;

        win::make_non_activating(hwnd);
        // Park before hiding so the creation frame is painted off every
        // monitor rather than flashing wherever the toolkit chose to put it.
        win::park_offscreen(hwnd);
        win::hide_native(hwnd);

        self.hwnd = Some(hwnd);
        Ok(())
    }

    /// Position and show the bar, without disturbing the foreground window.
    pub fn show_at(&mut self, anchor: Anchor) -> anyhow::Result<()> {
        self.realize()?;
        let hwnd = self.hwnd.expect("realize sets the handle");

        let size = self.physical_size(hwnd);
        let found_monitor = work_area_near(anchor.point);
        // Falling back here puts the bar on the primary monitor no matter where
        // the user was looking, so it is worth knowing when it happens.
        let work = found_monitor.unwrap_or(Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        });
        let pos = place(anchor, size, work);

        tracing::debug!(
            width = size.0,
            height = size.1,
            monitor = found_monitor.is_some(),
            work = ?(work.left, work.top, work.right, work.bottom),
            at = ?(pos.x, pos.y),
            "placing the bar"
        );

        let _ = unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                pos.x,
                pos.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        win::show_without_activating(hwnd);

        // Read back rather than trust the calls above. A window can be at the
        // right coordinates, styled correctly, and still not on screen — zero
        // sized, clipped to another monitor, or never actually shown. Only the
        // system's own answer settles it.
        let (rect, visible, styles) = win::describe(hwnd);
        tracing::debug!(
            visible,
            rect = ?rect,
            topmost = styles.contains("topmost"),
            "bar window as the system sees it"
        );
        Ok(())
    }

    pub fn hide(&self) {
        if let Some(hwnd) = self.hwnd {
            win::hide_native(hwnd);
        }
    }

    /// Replace the buttons and resize the window to fit them.
    pub fn set_actions(&self, labels: &[String]) {
        let items: Vec<ActionItem> = labels
            .iter()
            .map(|label| ActionItem {
                label: label.as_str().into(),
            })
            .collect();
        self.ui
            .set_items(slint::ModelRc::new(slint::VecModel::from(items)));

        // Slint lays out on the next frame, so the window is sized here from
        // the same content rather than read back afterwards — show_at needs a
        // size immediately, and a stale one would misplace the bar.
        let width: f32 = (labels.iter().map(|l| button_width(l)).sum::<f32>()
            + PADDING * 2.0
            + SPACING * labels.len().saturating_sub(1) as f32)
            .max(48.0);
        self.size.set((width, BAR_HEIGHT));
        self.ui
            .window()
            .set_size(slint::LogicalSize::new(width, BAR_HEIGHT));
    }

    pub fn on_activated(&self, handler: impl Fn(i32) + 'static) {
        self.ui.on_activated(handler);
    }

    /// The bar's size in physical pixels.
    ///
    /// Slint reports logical units; the monitor the bar is about to land on may
    /// scale differently from the one it was last on, so this is re-read every
    /// time rather than cached.
    fn physical_size(&self, hwnd: HWND) -> (i32, i32) {
        let (width, height) = self.size.get();
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let scale = if dpi == 0 {
            1.0
        } else {
            dpi as f32 / BASE_DPI as f32
        };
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

    fn anchor(x: i32, y: i32, place: Place) -> Anchor {
        Anchor {
            point: Point::new(x, y),
            place,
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

    #[test]
    fn flips_up_when_it_would_fall_off_the_bottom() {
        // 20px above the work-area bottom: no room for a 36px bar below.
        let p = place(anchor(500, 1020, Place::Below), BAR, work());
        assert_eq!(p.y, 1020 - 36);
    }

    #[test]
    fn flips_down_when_it_would_fall_off_the_top() {
        let p = place(anchor(500, 10, Place::Above), BAR, work());
        assert_eq!(p.y, 10);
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
