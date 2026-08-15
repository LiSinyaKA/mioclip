//! The action bar window: placement, showing, hiding.

use flyclip_core::{Anchor, Place, Point, Rect};
use slint::ComponentHandle;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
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

    /// The bar's size in physical pixels on a monitor of the given DPI.
    ///
    /// The size itself is in logical units and comes from `set_actions`; only
    /// the scaling is per-monitor, and the caller supplies it for the monitor
    /// the bar is about to appear on.
    fn physical_size(&self, dpi: u32) -> (i32, i32) {
        let (width, height) = self.size.get();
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
