//! Animated sidebar navigation canvas icons.

use nsh_core::{
    canvas::{LineCap, LineJoin},
    element::{AnimatedValue, CanvasArg, Painter, Radians},
    prelude::*,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavGlyph {
    Gauge,
    Layers,
    Filter,
    Chart,
    Settings,
    Info,
}

const GEAR_PATH: &str = "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.79 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z";

pub fn nav_icon(
    glyph: NavGlyph,
    active: impl Fn() -> bool + 'static,
    replay: Signal<u64>,
    col: impl Fn() -> Hsla + 'static,
) -> CanvasView {
    let val: AnimatedValue = animated_value(0.0);
    let was_active = stored(untracked(&active));
    let last_replay = stored(0_u64);

    effect(move || {
        let is_active = active();
        let tick = replay.get();
        let became_active = !was_active.with(|v| *v) && is_active;
        let replayed = tick != last_replay.with(|v| *v);
        was_active.with(|v| *v = is_active);
        last_replay.with(|v| *v = tick);

        if reduce_motion() {
            val.set(0.0);
            return;
        }
        if !became_active && !replayed {
            return;
        }
        val.set(0.0);
        match glyph {
            NavGlyph::Gauge => {
                let _ = val.keyframes(
                    [
                        Keyframe::at(0.0, 0.0),
                        Keyframe::at(0.32, -1.55),
                        Keyframe::at(0.72, 0.48),
                        Keyframe::at(0.88, -0.14),
                        Keyframe::at(1.0, 0.0),
                    ],
                    KeyframeTiming::new(520.0),
                );
            }
            NavGlyph::Settings => {
                let end = val.timing(std::f32::consts::FRAC_PI_2, 460.0, Easing::EaseInOut);
                let val_reset = val;
                spawn(async move {
                    if end.await {
                        val_reset.set(0.0);
                    }
                });
            }
            _ => {
                let _ = val.keyframes(
                    [
                        Keyframe::at(0.0, 0.0),
                        Keyframe::at(0.42, 1.0),
                        Keyframe::at(0.76, -0.18),
                        Keyframe::at(1.0, 0.0),
                    ],
                    KeyframeTiming::new(460.0),
                );
            }
        }
    });

    canvas(move || {
        let c = col();
        let scale = 17.0_f32 / 24.0;
        let mut p = Painter::new()
            .scale(scale, scale)
            .stroke_color(c)
            .fill_color(c)
            .line_width(1.8)
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round);

        match glyph {
            NavGlyph::Gauge => {
                p = p
                    .stroke_svg("M3.34 19a10 10 0 1 1 17.32 0")
                    .translate(12.0, 14.0)
                    .rotate(&val)
                    .stroke_svg("M0 0l4 -4")
                    .begin_path()
                    .arc(0.0, 0.0, 1.5, Radians(0.0), Radians(std::f32::consts::TAU))
                    .fill();
            }
            NavGlyph::Layers => {
                let neg2 = val.mul(-2.0);
                let pos2 = val.mul(2.0);
                p = p
                    .save()
                    .translate(0.0, CanvasArg::from(&neg2))
                    .stroke_svg("M12 3l9 4.5-9 4.5-9-4.5Z")
                    .restore()
                    .stroke_svg("M3 12l9 4.5 9-4.5")
                    .translate(0.0, CanvasArg::from(&pos2))
                    .stroke_svg("M3 16.5L12 21l9-4.5");
            }
            NavGlyph::Filter => {
                let pos3 = val.mul(3.0);
                p = p
                    .stroke_svg("M3 4h18l-7 9v8l-4-2v-6Z")
                    .translate(0.0, CanvasArg::from(&pos3))
                    .stroke_svg("M9 7h6");
            }
            NavGlyph::Chart => {
                let neg2 = val.mul(-2.0);
                let pos15 = val.mul(1.5);
                p = p
                    .stroke_svg("M6 20v-6")
                    .save()
                    .translate(0.0, CanvasArg::from(&neg2))
                    .stroke_svg("M12 20V5")
                    .restore()
                    .translate(0.0, CanvasArg::from(&pos15))
                    .stroke_svg("M18 20v-10");
            }
            NavGlyph::Settings => {
                p = p
                    .translate(12.0, 12.0)
                    .rotate(&val)
                    .translate(-12.0, -12.0)
                    .stroke_svg(GEAR_PATH)
                    .begin_path()
                    .arc(
                        12.0,
                        12.0,
                        3.2,
                        Radians(0.0),
                        Radians(std::f32::consts::TAU),
                    )
                    .stroke();
            }
            NavGlyph::Info => {
                let neg25 = val.mul(-2.5);
                p = p
                    .begin_path()
                    .arc(
                        12.0,
                        12.0,
                        9.0,
                        Radians(0.0),
                        Radians(std::f32::consts::TAU),
                    )
                    .stroke()
                    .stroke_svg("M12 12v4")
                    .translate(0.0, CanvasArg::from(&neg25))
                    .begin_path()
                    .arc(12.0, 8.0, 1.1, Radians(0.0), Radians(std::f32::consts::TAU))
                    .fill();
            }
        }
        p
    })
    .size(px(17.0))
}
