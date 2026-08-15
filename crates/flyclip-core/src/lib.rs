//! flyclip selection capture engine (Windows).

pub mod types;

#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod hook;
#[cfg(windows)]
pub mod win;

pub use types::{Anchor, CaptureMethod, Place, PosLevel, Point, Rect, Selection};

#[cfg(windows)]
pub use capture::{Engine, fetch_deferred_text};
#[cfg(windows)]
pub use hook::MouseHook;
#[cfg(windows)]
pub use hook::gesture::{
    Event, GestureDetector, MouseEventKind, RawMouseEvent, Trigger, TriggerKind,
};
