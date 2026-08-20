//! Transient desktop startup HUD notification with hardware-accelerated smooth alpha & motion.

use std::time::{Duration, Instant};

use crate::bar::monitor_near;
use crate::rgba_const;
use crate::win;
use flyclip_core::Rect;
use gpui::{
    App, Context, FontWeight, SharedString, Window, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, div, img, point, prelude::*, px, size,
};

const HUD_W: f32 = 410.0;
const HUD_H: f32 = 76.0;

const HUD_BG: gpui::Rgba = rgba_const(0x1c1c20fc);
const HUD_BORDER: gpui::Rgba = rgba_const(0x3b82f680);
const ICON_BG: gpui::Rgba = rgba_const(0x28282df5);
const ICON_BORDER: gpui::Rgba = rgba_const(0x3b82f666);
const TEXT_PRIMARY: gpui::Rgba = rgba_const(0xffffffff);
const TEXT_MUTED: gpui::Rgba = rgba_const(0x9ca3afeb);
const BADGE_BG: gpui::Rgba = rgba_const(0x10b98126);
const BADGE_BORDER: gpui::Rgba = rgba_const(0x10b98159);
const BADGE_DOT: gpui::Rgba = rgba_const(0x10b981ff);
const BADGE_TEXT: gpui::Rgba = rgba_const(0x34d399ff);
const TRACK_BG: gpui::Rgba = rgba_const(0x27272a80);
const PROGRESS_BAR: gpui::Rgba = rgba_const(0x3b82f6cc);

pub struct StartupHudView {
    title: SharedString,
    badge: SharedString,
    subtitle: SharedString,
    progress: f32,
}

impl StartupHudView {
    pub fn new(title: String, badge: String, subtitle: String) -> Self {
        Self {
            title: title.into(),
            badge: badge.into(),
            subtitle: subtitle.into(),
            progress: 0.0,
        }
    }

    pub fn set_progress(&mut self, progress: f32, cx: &mut Context<Self>) {
        self.progress = progress;
        cx.notify();
    }
}

impl Render for StartupHudView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // Countdown progress bar shrinks from 1.0 (full) down to 0.0 (empty) as time elapses
        let countdown_ratio = (1.0 - self.progress).clamp(0.0, 1.0);
        let progress_w = (HUD_W * countdown_ratio).max(0.0);

        div()
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(14.0))
            .bg(HUD_BG)
            .border_1()
            .border_color(HUD_BORDER)
            .shadow_xl()
            .overflow_hidden()
            .child(
                // Main content area
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(14.0))
                    .gap(px(12.0))
                    .child(
                        // App Icon container with glowing accent border
                        div()
                            .size(px(46.0))
                            .rounded(px(10.0))
                            .bg(ICON_BG)
                            .border_1()
                            .border_color(ICON_BORDER)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(img("flyclip_icon.png").size(px(32.0)).rounded(px(6.0))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(3.0))
                            .child(
                                // Top row: Title + Glowing Status Badge
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(TEXT_PRIMARY)
                                            .child(self.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(4.0))
                                            .px(px(6.0))
                                            .py(px(1.5))
                                            .rounded(px(4.0))
                                            .bg(BADGE_BG)
                                            .border_1()
                                            .border_color(BADGE_BORDER)
                                            .child(div().size(px(5.5)).rounded_full().bg(BADGE_DOT))
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(BADGE_TEXT)
                                                    .child(self.badge.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                // Subtitle
                                div()
                                    .text_size(px(11.5))
                                    .text_color(TEXT_MUTED)
                                    .child(self.subtitle.clone()),
                            ),
                    ),
            )
            .child(
                // Bottom animated countdown progress bar
                div().h(px(2.5)).w_full().bg(TRACK_BG).child(
                    div()
                        .h(px(2.5))
                        .w(px(progress_w))
                        .bg(PROGRESS_BAR)
                        .rounded_full(),
                ),
            )
    }
}

pub struct StartupHud;

impl StartupHud {
    /// Show a transient HUD on startup and animate it smoothly before fading out.
    pub fn show(
        cx: &mut App,
        title: String,
        badge: String,
        subtitle: String,
    ) -> anyhow::Result<()> {
        let view = cx.new(|_| StartupHudView::new(title, badge, subtitle));

        let pt = flyclip_core::win::cursor_pos();
        let (work, dpi) = monitor_near(pt).unwrap_or((
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            96,
        ));

        let scale = dpi as f32 / 96.0;
        let w = (HUD_W * scale).round() as i32;
        let h = (HUD_H * scale).round() as i32;

        let work_w = work.right - work.left;
        let work_h = work.bottom - work.top;
        let base_x = work.left + (work_w - w).max(0) / 2;
        // Position at 40% height of the work area for ideal HUD visual presence
        let base_y = work.top + ((work_h - h).max(0) * 40) / 100;

        let handle = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(gpui::Bounds {
                    origin: point(px(-32000.0), px(-32000.0)),
                    size: size(px(HUD_W), px(HUD_H)),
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
                    win::make_layered_window(hwnd);
                    win::park_offscreen(hwnd);
                    view.clone()
                }
            },
        )?;

        let hwnd = handle.update(cx, |_, window, _| {
            win::hwnd_of(window).expect("native handle")
        })?;

        // Smooth animation pipeline:
        // 1. Fade-in & glide down (0..200ms, alpha: 0->255, y: -12->0)
        // 2. Stable display & countdown (200..1750ms, alpha: 255)
        // 3. Fade-out & glide up (1750..2100ms, alpha: 255->0, y: 0->-8)
        // 4. Hide & destroy native window and purge decoded image cache
        cx.spawn(async move |cx| {
            let start = Instant::now();
            let total_ms = 2100.0f32;
            let fade_in_ms = 200.0f32;
            let fade_out_start_ms = 1750.0f32;

            let mut last_y = i32::MIN;

            loop {
                let elapsed = start.elapsed().as_secs_f32() * 1000.0;
                if elapsed >= total_ms {
                    win::hide_native(hwnd);
                    let _ = cx.update(|cx| {
                        let _ = handle.update(cx, |_, window, _| {
                            window.remove_window();
                        });
                        gpui::ImageSource::remove_asset(&"flyclip_icon.png".into(), cx);
                    });
                    break;
                }

                let (alpha, y_offset) = if elapsed < fade_in_ms {
                    let progress = (elapsed / fade_in_ms).clamp(0.0, 1.0);
                    let ease = 1.0 - (1.0 - progress).powi(3);
                    let a = (255.0 * ease).round() as u8;
                    let y = (-12.0 * (1.0 - ease)).round() as i32;
                    (a, y)
                } else if elapsed < fade_out_start_ms {
                    (255u8, 0i32)
                } else {
                    let progress = ((elapsed - fade_out_start_ms) / (total_ms - fade_out_start_ms))
                        .clamp(0.0, 1.0);
                    let ease = progress * progress;
                    let a = (255.0 * (1.0 - ease)).round() as u8;
                    let y = (-8.0 * ease).round() as i32;
                    (a, y)
                };

                let curr_y = base_y + y_offset;
                if curr_y != last_y {
                    last_y = curr_y;
                    win::show_without_activating(hwnd, base_x, curr_y, w, h);
                }
                win::set_window_alpha(hwnd, alpha);

                let progress_val = (elapsed / total_ms).clamp(0.0, 1.0);
                let updated = cx.update(|cx| {
                    handle.update(cx, |view, _, cx| {
                        view.set_progress(progress_val, cx);
                    })
                });

                if updated.is_err() {
                    break;
                }

                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
            }
        })
        .detach();

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_startup_hud_view_initialization() {
        let view = StartupHudView::new(
            "FlyClip".into(),
            "已启动到后台托盘".into(),
            "选中文本即刻弹出动作栏".into(),
        );
        assert_eq!(view.title.as_ref(), "FlyClip");
        assert_eq!(view.badge.as_ref(), "已启动到后台托盘");
        assert_eq!(view.subtitle.as_ref(), "选中文本即刻弹出动作栏");
        assert_eq!(view.progress, 0.0);
    }

    #[test]
    fn test_startup_hud_countdown_progress_bounds() {
        let mut view = StartupHudView::new("FlyClip".into(), "".into(), "".into());

        // Negative progress clamp
        view.progress = -0.5;
        let countdown_ratio = (1.0 - view.progress).clamp(0.0, 1.0);
        assert_eq!(countdown_ratio, 1.0);

        // Midpoint progress
        view.progress = 0.4;
        let countdown_ratio = (1.0 - view.progress).clamp(0.0, 1.0);
        assert!((countdown_ratio - 0.6).abs() < 1e-5);

        // Full progress (1.0)
        view.progress = 1.0;
        let countdown_ratio = (1.0 - view.progress).clamp(0.0, 1.0);
        assert_eq!(countdown_ratio, 0.0);

        // Overshoot progress (> 1.0)
        view.progress = 1.5;
        let countdown_ratio = (1.0 - view.progress).clamp(0.0, 1.0);
        assert_eq!(countdown_ratio, 0.0);
    }

    #[test]
    fn test_hud_placement_under_constrained_work_area() {
        // Constrained screen (e.g. tiny 300x200 work area vs 410x76 HUD)
        let work = Rect {
            left: 0,
            top: 0,
            right: 300,
            bottom: 200,
        };
        let w = 410;
        let h = 76;
        let work_w = work.right - work.left;
        let work_h = work.bottom - work.top;

        let base_x = work.left + (work_w - w).max(0) / 2;
        let base_y = work.top + ((work_h - h).max(0) * 40) / 100;

        assert_eq!(base_x, 0);
        assert_eq!(base_y, 49); // (200 - 76) * 40 / 100 = 124 * 40 / 100 = 49
    }
}
