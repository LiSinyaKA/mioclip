//! Core value types for a captured selection.
//!
//! Coordinates are **physical screen pixels** throughout. Converting to logical
//! units is the UI layer's job, since only it knows the target monitor's DPI.

/// Which capture strategy produced the text.
///
/// Numbering mirrors `selection-hook` so debug output is comparable against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureMethod {
    #[default]
    None = 0,
    /// UI Automation `TextPattern`. The only path that yields real geometry.
    UiAutomation = 1,
    /// UIA `LegacyIAccessible` pattern on the focused element.
    LegacyAccessible = 2,
    /// Raw MSAA `IAccessible::get_accSelection`.
    Accessible = 3,
    /// Synthesised Ctrl+C, read from the clipboard. Last resort.
    Clipboard = 99,
}

/// How much positional information we actually have.
///
/// Callers must branch on this rather than assuming the geometry fields are
/// populated: the clipboard fallback can never know where the text is on screen,
/// so it always degrades to a mouse-derived level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PosLevel {
    /// Nothing usable. Fall back to the current cursor position.
    #[default]
    None = 0,
    /// A single mouse point (e.g. double-click to select a word).
    MouseSingle = 1,
    /// Mouse-down and mouse-up points (a drag).
    MouseDual = 2,
    /// Real text-range corners from `GetBoundingRectangles`.
    SelFull = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Squared distance. Squared so thresholds stay in integer arithmetic —
    /// every comparison against it squares the threshold instead of taking a
    /// root, which keeps the results exact.
    pub fn distance_sq(self, other: Self) -> i64 {
        let dx = (self.x - other.x) as i64;
        let dy = (self.y - other.y) as i64;
        dx * dx + dy * dy
    }
}

/// Screen rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    /// Whether the window moved or resized between two samples.
    ///
    /// All four edges are compared, not just the origin: a resize with a pinned
    /// top-left (dragging the bottom-right corner) moves no origin at all, yet
    /// is just as surely not a text selection.
    pub fn moved_beyond(self, other: Self, tolerance: i32) -> bool {
        (self.left - other.left).abs() > tolerance
            || (self.top - other.top).abs() > tolerance
            || (self.right - other.right).abs() > tolerance
            || (self.bottom - other.bottom).abs() > tolerance
    }
}

/// Where the action bar should sit relative to [`Anchor::point`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Bar's top edge goes at the anchor.
    Below,
    /// Bar's bottom edge goes at the anchor.
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub point: Point,
    pub place: Place,
}

/// Gap in physical px between the selection and the bar.
const BAR_GAP_TEXT: i32 = 4;
/// Larger gap when anchoring off the mouse, to clear the cursor glyph.
const BAR_GAP_MOUSE: i32 = 16;

/// A captured text selection plus everything needed to place a bar next to it.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub text: String,
    pub method: CaptureMethod,
    pub pos_level: PosLevel,

    /// Text-range corners. Meaningful only when `pos_level == SelFull`.
    pub start_top: Point,
    pub start_bottom: Point,
    pub end_top: Point,
    pub end_bottom: Point,

    /// Mouse-down / mouse-up points of the gesture that triggered capture.
    pub mouse_start: Point,
    pub mouse_end: Point,

    /// Foreground process executable basename, lowercased (e.g. `"chrome.exe"`).
    pub process: String,
    /// Foreground window handle at capture time, as a raw pointer value.
    pub hwnd: isize,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// True when the gesture ran top-to-bottom (or left-to-right on one line).
    ///
    /// Drag direction decides which end of the selection the bar hangs off:
    /// dragging down means the user's attention — and cursor — ended at the
    /// bottom, so the bar goes there rather than jumping back to the start.
    fn dragged_forward(&self) -> bool {
        match self.mouse_end.y.cmp(&self.mouse_start.y) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => self.mouse_end.x >= self.mouse_start.x,
        }
    }

    /// Best anchor for the action bar, or `None` when the caller should fall
    /// back to the live cursor position.
    pub fn anchor(&self) -> Option<Anchor> {
        match self.pos_level {
            PosLevel::None => None,

            PosLevel::SelFull => Some(if self.dragged_forward() {
                Anchor {
                    point: Point::new(self.end_bottom.x, self.end_bottom.y + BAR_GAP_TEXT),
                    place: Place::Below,
                }
            } else {
                Anchor {
                    point: Point::new(self.start_top.x, self.start_top.y - BAR_GAP_TEXT),
                    place: Place::Above,
                }
            }),

            PosLevel::MouseDual | PosLevel::MouseSingle => {
                let p = self.mouse_end;
                Some(if self.dragged_forward() {
                    Anchor {
                        point: Point::new(p.x, p.y + BAR_GAP_MOUSE),
                        place: Place::Below,
                    }
                } else {
                    Anchor {
                        point: Point::new(p.x, p.y - BAR_GAP_MOUSE),
                        place: Place::Above,
                    }
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(pos_level: PosLevel) -> Selection {
        Selection {
            text: "hello".into(),
            pos_level,
            start_top: Point::new(100, 200),
            start_bottom: Point::new(100, 220),
            end_top: Point::new(300, 200),
            end_bottom: Point::new(300, 220),
            ..Default::default()
        }
    }

    #[test]
    fn none_level_defers_to_cursor() {
        assert!(sel(PosLevel::None).anchor().is_none());
    }

    #[test]
    fn forward_drag_hangs_bar_below_selection_end() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(100, 205);
        s.mouse_end = Point::new(300, 215);

        let a = s.anchor().unwrap();
        assert_eq!(a.place, Place::Below);
        assert_eq!(a.point, Point::new(300, 224));
    }

    #[test]
    fn backward_drag_hangs_bar_above_selection_start() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(300, 215);
        s.mouse_end = Point::new(100, 205);

        let a = s.anchor().unwrap();
        assert_eq!(a.place, Place::Above);
        assert_eq!(a.point, Point::new(100, 196));
    }

    #[test]
    fn same_line_drag_counts_as_forward() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(100, 210);
        s.mouse_end = Point::new(300, 210);

        assert_eq!(s.anchor().unwrap().place, Place::Below);
    }

    #[test]
    fn double_click_anchors_off_the_mouse_not_the_stale_text_rect() {
        let mut s = sel(PosLevel::MouseSingle);
        s.mouse_start = Point::new(150, 500);
        s.mouse_end = Point::new(150, 500);

        let a = s.anchor().unwrap();
        assert_eq!(a.place, Place::Below);
        assert_eq!(a.point, Point::new(150, 516));
    }

    #[test]
    fn whitespace_only_selection_is_empty() {
        let mut s = sel(PosLevel::SelFull);
        s.text = "  \r\n\t ".into();
        assert!(s.is_empty());
    }
}
