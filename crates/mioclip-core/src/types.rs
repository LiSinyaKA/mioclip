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

/// Where to put the bar: a band it must not cover, and a preferred side.
///
/// Deliberately not a single point. A point is only meaningful for one of the
/// two sides, and the bar has to be able to flip when the preferred side does
/// not fit — flipping around a point computed for "below" swings the bar back
/// over the very text it was clearing. Observed at the bottom of a screen: the
/// bar landed exactly on the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    /// Where the bar is centred horizontally.
    pub x: i32,
    /// Top of the region to keep clear — the selection, less its gap.
    pub avoid_top: i32,
    /// Bottom of the same region, plus its gap.
    pub avoid_bottom: i32,
    /// Which side to use when both fit.
    pub place: Place,
}

impl Anchor {
    /// An anchor around a single point, for callers with nothing to avoid.
    pub fn at(point: Point, place: Place) -> Self {
        Self {
            x: point.x,
            avoid_top: point.y,
            avoid_bottom: point.y,
            place,
        }
    }
}

/// Gap in physical px between the selection and the bar.
const BAR_GAP_TEXT: i32 = 4;
/// Larger gap when anchoring off the mouse, to clear the cursor glyph.
const BAR_GAP_MOUSE: i32 = 16;
/// Assumed line height when the capture layer reported no text geometry.
const TYPICAL_LINE_HEIGHT: i32 = 20;

/// A captured text selection plus everything needed to place a bar next to it.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub text: String,
    /// Optional rich HTML fragment captured alongside `text` (from Windows `CF_HTML`).
    pub html: Option<String>,
    /// Whether `text` is still unread.
    ///
    /// There is a selection — the cursor was over text and the app is one we
    /// can provoke a copy from — but reading it has been put off until someone
    /// asks for it. `text` is empty and must not be treated as the answer.
    ///
    /// # Why the text is not simply read
    ///
    /// Reading it means synthesising a copy and waiting for the clipboard, and
    /// on a desktop where anything else watches the clipboard that wait is
    /// about a second — a fixed window between the copying app and the watcher,
    /// which nothing on this side can shorten. Paying it before the bar appears
    /// makes every selection in such an app feel broken.
    ///
    /// Nothing about the bar needs the text: its position comes from the
    /// gesture, and its buttons can be offered unfiltered. Only *running* an
    /// action needs it, and by then the user has clicked, which both proves
    /// they want it and hides the wait behind their own reaction time. Most
    /// selections are never acted on at all, so most of the time the cost is
    /// never paid — and the user's clipboard is never disturbed either.
    pub deferred: bool,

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
    /// The gesture kind that provoked this selection, if known.
    pub trigger_kind: Option<crate::hook::gesture::TriggerKind>,
    /// Whether the selection occurred in an editable control (e.g. input box, text editor).
    pub is_editable: bool,
    /// Optional placement side override from an `adapter` rule.
    pub prefer_place: Option<Place>,
}

impl Selection {
    /// Whether this selection was triggered by a mouse-hold gesture.
    pub fn is_hold(&self) -> bool {
        self.trigger_kind == Some(crate::hook::gesture::TriggerKind::Hold)
    }

    /// Whether the target selection supports pasting (editable control or hold gesture).
    pub fn can_paste(&self) -> bool {
        self.is_hold() || self.is_editable
    }

    /// Whether the target selection supports cutting (must be editable and not hold).
    pub fn can_cut(&self) -> bool {
        self.is_editable && !self.is_hold()
    }

    /// Whether there is nothing here worth showing a bar for.
    ///
    /// A [deferred](Self::deferred) selection or a [hold](Self::is_hold) is *not* empty.
    pub fn is_empty(&self) -> bool {
        if self.is_hold() || self.can_paste() {
            return false;
        }
        !self.deferred && self.text.trim().is_empty()
    }

    /// True when the gesture ran top-to-bottom, or left-to-right on one line.
    ///
    /// Drag direction decides which end of the selection the bar hangs off:
    /// dragging down means the user's attention — and cursor — ended at the
    /// bottom, so the bar goes there rather than jumping back to the start.
    ///
    /// The vertical comparison has to tolerate a wobble. A hand dragging along
    /// a line of text does not travel level, and an exact comparison hands the
    /// decision to a stray pixel: a left-to-right drag that ended 10 px above
    /// where it started was read as backwards, and the bar appeared at the far
    /// end of the selection from the cursor. Below one line of travel the
    /// gesture cannot have changed line, so `x` decides.
    fn dragged_forward(&self) -> bool {
        let dy = self.mouse_end.y - self.mouse_start.y;
        if dy.abs() <= self.line_height() {
            return self.mouse_end.x >= self.mouse_start.x;
        }
        dy > 0
    }

    /// Height of the selection's first line, when it is known.
    ///
    /// Only meaningful alongside `SelFull` geometry; the fallback covers the
    /// mouse-only levels and any app that reports a degenerate rect.
    fn line_height(&self) -> i32 {
        let measured = self.start_bottom.y - self.start_top.y;
        if measured > 0 {
            measured
        } else {
            TYPICAL_LINE_HEIGHT
        }
    }

    /// Best anchor for the action bar, or `None` when the caller should fall
    /// back to the live cursor position.
    ///
    /// `extra_gap` is the user's own spacing preference, added to the built-in
    /// gap rather than replacing it: the two cases genuinely need different
    /// minimums — text can be hugged closely, the mouse needs room for the
    /// cursor glyph — and a single absolute number would have to be wrong for
    /// one of them.
    pub fn anchor(&self, extra_gap: i32) -> Option<Anchor> {
        match self.pos_level {
            PosLevel::None => None,

            // Anchored to the text itself. The drag direction decides only
            // which side is *preferred* — the band to avoid is the whole
            // selection either way, so a flip at the edge of the screen still
            // clears the text.
            PosLevel::SelFull => {
                let gap = BAR_GAP_TEXT + extra_gap;
                let forward = self.dragged_forward();
                Some(Anchor {
                    x: if forward {
                        self.end_bottom.x
                    } else {
                        self.start_top.x
                    },
                    avoid_top: self.start_top.y.min(self.end_top.y) - gap,
                    avoid_bottom: self.start_bottom.y.max(self.end_bottom.y) + gap,
                    place: self.prefer_place.unwrap_or(if forward {
                        Place::Below
                    } else {
                        Place::Above
                    }),
                })
            }

            // Anchored near the release cursor: forward drags hang below the
            // selection, upward/backward drags hang above `avoid_top` so the
            // bar stays close to the cursor rather than jumping to the bottom
            // of a tall selection.
            PosLevel::MouseDual => {
                let gap = BAR_GAP_MOUSE + extra_gap;
                let forward = self.dragged_forward();
                Some(Anchor {
                    x: self.mouse_end.x,
                    avoid_top: self.mouse_start.y.min(self.mouse_end.y) - gap,
                    avoid_bottom: self.mouse_start.y.max(self.mouse_end.y) + gap,
                    place: self.prefer_place.unwrap_or(if forward {
                        Place::Below
                    } else {
                        Place::Above
                    }),
                })
            }
            PosLevel::MouseSingle => {
                let gap = BAR_GAP_MOUSE + extra_gap;
                Some(Anchor {
                    x: self.mouse_end.x,
                    avoid_top: self.mouse_end.y - gap,
                    avoid_bottom: self.mouse_end.y + gap,
                    place: self.prefer_place.unwrap_or(Place::Below),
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
        assert!(sel(PosLevel::None).anchor(0).is_none());
    }

    #[test]
    fn forward_drag_hangs_bar_below_selection_end() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(100, 205);
        s.mouse_end = Point::new(300, 215);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Below);
        assert_eq!((a.x, a.avoid_bottom), (300, 224));
    }

    #[test]
    fn backward_drag_hangs_bar_above_selection_start() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(300, 215);
        s.mouse_end = Point::new(100, 205);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Above);
        assert_eq!((a.x, a.avoid_top), (100, 196));
    }

    #[test]
    fn same_line_drag_counts_as_forward() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(100, 210);
        s.mouse_end = Point::new(300, 210);

        assert_eq!(s.anchor(0).unwrap().place, Place::Below);
    }

    /// From a real log: dragging left to right along one line, ending 10 px
    /// above where it started. An exact y comparison called that backwards and
    /// anchored the bar to the *left* end of the selection, far from the cursor.
    #[test]
    fn a_wobble_upward_does_not_reverse_a_left_to_right_drag() {
        let mut s = sel(PosLevel::SelFull);
        s.start_top = Point::new(-1451, 588);
        s.start_bottom = Point::new(-1451, 617);
        s.end_top = Point::new(-905, 588);
        s.end_bottom = Point::new(-905, 617);
        s.mouse_start = Point::new(-1449, 599);
        s.mouse_end = Point::new(-907, 589);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Below);
        assert_eq!(a.x, -905, "the end the cursor finished at");
    }

    /// The tolerance is one line, so a genuine move onto another line still
    /// reads as backwards.
    #[test]
    fn a_drag_up_a_whole_line_still_reads_as_backward() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(300, 240); // one line below start_top
        s.mouse_end = Point::new(100, 205);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Above);
        assert_eq!(a.x, 100);
    }

    #[test]
    fn double_click_anchors_off_the_mouse_not_the_stale_text_rect() {
        let mut s = sel(PosLevel::MouseSingle);
        s.mouse_start = Point::new(150, 500);
        s.mouse_end = Point::new(150, 500);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Below);
        assert_eq!((a.x, a.avoid_bottom), (150, 516));
    }

    /// Dragging upward/backward should hang the bar above the top of the
    /// selection (near the release cursor) rather than hundreds of pixels below.
    #[test]
    fn an_upward_mouse_drag_hangs_above_the_release_cursor() {
        let mut s = sel(PosLevel::MouseDual);
        s.mouse_start = Point::new(300, 500); // pressed at the bottom
        s.mouse_end = Point::new(100, 480); // released at the top

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Above);
        assert_eq!(
            (a.x, a.avoid_top),
            (100, 464),
            "above y=480, near the release cursor, not below y=500"
        );

        let mut tall = sel(PosLevel::MouseDual);
        tall.mouse_start = Point::new(1200, 950);
        tall.mouse_end = Point::new(460, 465);

        let b = tall.anchor(0).unwrap();
        assert_eq!(b.place, Place::Above);
        assert_eq!((b.x, b.avoid_top), (460, 449));
    }

    #[test]
    fn a_downward_mouse_drag_hangs_below_the_release_cursor() {
        let mut s = sel(PosLevel::MouseDual);
        s.mouse_start = Point::new(100, 460);
        s.mouse_end = Point::new(300, 500);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.place, Place::Below);
        assert_eq!((a.x, a.avoid_bottom), (300, 516));
    }

    #[test]
    fn the_user_gap_adds_to_the_built_in_one() {
        let mut s = sel(PosLevel::MouseDual);
        s.mouse_start = Point::new(100, 500);
        s.mouse_end = Point::new(100, 500);
        assert_eq!(s.anchor(10).unwrap().avoid_bottom, 500 + 16 + 10);

        let mut t = sel(PosLevel::SelFull);
        t.mouse_start = Point::new(100, 205);
        t.mouse_end = Point::new(300, 215);
        assert_eq!(t.anchor(10).unwrap().avoid_bottom, 220 + 4 + 10);
    }

    /// The band covers the whole selection, not just the end it hangs off, so
    /// that a flip at the edge of the screen still clears the text.
    #[test]
    fn the_avoided_band_spans_the_whole_selection() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(100, 205);
        s.mouse_end = Point::new(300, 215);

        let a = s.anchor(0).unwrap();
        assert_eq!(a.avoid_top, 200 - 4, "above the first line");
        assert_eq!(a.avoid_bottom, 220 + 4, "below the last line");
    }

    #[test]
    fn whitespace_only_selection_is_empty() {
        let mut s = sel(PosLevel::SelFull);
        s.text = "  \r\n\t ".into();
        assert!(s.is_empty());
    }

    /// The trap this guards: a deferred selection carries no text yet, and
    /// anything that reads that as "nothing was selected" drops every selection
    /// in the apps the deferred path exists for.
    #[test]
    fn a_deferred_selection_is_unread_not_empty() {
        let s = Selection {
            text: String::new(),
            deferred: true,
            pos_level: PosLevel::MouseDual,
            ..Default::default()
        };
        assert!(!s.is_empty());
    }

    /// The bar has to be placeable before the text exists — that is the whole
    /// point of deferring. Position comes from the gesture, which is known.
    #[test]
    fn a_deferred_selection_can_still_be_anchored() {
        let mut s = Selection {
            deferred: true,
            pos_level: PosLevel::MouseDual,
            ..Default::default()
        };
        s.mouse_start = Point::new(300, 480);
        s.mouse_end = Point::new(100, 500);

        let a = s.anchor(0).expect("the gesture is enough to place the bar");
        assert_eq!((a.x, a.avoid_bottom), (100, 516));
    }

    #[test]
    fn a_hold_selection_is_not_empty() {
        let s = Selection {
            text: String::new(),
            deferred: false,
            trigger_kind: Some(crate::hook::gesture::TriggerKind::Hold),
            ..Default::default()
        };
        assert!(s.is_hold());
        assert!(!s.is_empty());
    }

    #[test]
    fn a_hold_with_text_is_still_a_hold() {
        let s = Selection {
            text: "some text".into(),
            deferred: false,
            trigger_kind: Some(crate::hook::gesture::TriggerKind::Hold),
            ..Default::default()
        };
        assert!(s.is_hold());
        assert!(!s.is_empty());
    }

    #[test]
    fn test_selection_can_paste_and_can_cut() {
        // Read-only webpage selection: can_paste and can_cut must be false
        let readonly_sel = Selection {
            text: "read only text from github or wikipedia".into(),
            is_editable: false,
            ..Default::default()
        };
        assert!(!readonly_sel.can_paste());
        assert!(!readonly_sel.can_cut());

        // Editable input field selection: can_paste and can_cut must be true
        let editable_sel = Selection {
            text: "editable text in input or editor".into(),
            is_editable: true,
            ..Default::default()
        };
        assert!(editable_sel.can_paste());
        assert!(editable_sel.can_cut());

        // Hold gesture: can_paste must be true, can_cut false (since nothing selected to cut)
        let hold_sel = Selection {
            text: String::new(),
            is_editable: false,
            trigger_kind: Some(crate::hook::gesture::TriggerKind::Hold),
            ..Default::default()
        };
        assert!(hold_sel.can_paste());
        assert!(!hold_sel.can_cut());

        // Editable input field Hold gesture: can_paste must be true, can_cut false
        let editable_hold = Selection {
            text: String::new(),
            is_editable: true,
            trigger_kind: Some(crate::hook::gesture::TriggerKind::Hold),
            ..Default::default()
        };
        assert!(editable_hold.can_paste());
        assert!(!editable_hold.can_cut());

        // Empty selection in editable input field (e.g. double click on empty insertion point):
        // can_paste is true, and is_empty() must be false so the Paste button can be shown
        let empty_editable = Selection {
            text: String::new(),
            is_editable: true,
            trigger_kind: Some(crate::hook::gesture::TriggerKind::DoubleClick),
            ..Default::default()
        };
        assert!(empty_editable.can_paste());
        assert!(!empty_editable.is_empty());

        // Empty selection in non-editable area: is_empty() is true
        let empty_non_editable = Selection {
            text: String::new(),
            is_editable: false,
            trigger_kind: Some(crate::hook::gesture::TriggerKind::DoubleClick),
            ..Default::default()
        };
        assert!(!empty_non_editable.can_paste());
        assert!(empty_non_editable.is_empty());
    }

    #[test]
    fn prefer_place_overrides_backward_drag_above_placement() {
        let mut s = sel(PosLevel::SelFull);
        s.mouse_start = Point::new(300, 215);
        s.mouse_end = Point::new(100, 205);
        assert_eq!(s.anchor(0).unwrap().place, Place::Above);

        s.prefer_place = Some(Place::Below);
        assert_eq!(s.anchor(0).unwrap().place, Place::Below);
    }
}
