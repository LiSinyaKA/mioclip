//! Floating action bar buttons, preview bar, confirmation pill & overlay transitions.

use std::{cell::RefCell, rc::Rc, time::Duration};

use nsh_base::{button, theme};
use nsh_core::canvas::LineCap;
use nsh_core::element::{AnimatedValue, Painter, Radians};
use nsh_core::prelude::*;

use crate::backend::ActionOffer;
use crate::i18n::{english, t_owned};
use crate::ui::controls::button_tooltip;
use crate::ui::icons::{IconName, icon, resolve_icon_name, svg_icon, valid_inline_svg};
use crate::ui::surface::text_primary;

pub const BAR_HEIGHT: f32 = 38.0;
pub const BAR_PAD_X: f32 = 16.0;
pub const BAR_PAD_TOP: f32 = 12.0;
pub const BAR_PAD_BOTTOM: f32 = 18.0;
pub const CONFIRM_PILL_MIN_WIDTH: f32 = 136.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPlace {
    Above,
    Below,
}

impl BarPlace {
    pub fn parse(raw: Option<&str>) -> Self {
        if raw == Some("above") {
            Self::Above
        } else {
            Self::Below
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionBarState {
    pub x: f64,
    pub y: f64,
    pub rev: u32,
    pub place: BarPlace,
    pub labels: Vec<ActionOffer>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResultBubbleState {
    pub x: f64,
    pub y: f64,
    pub rev: u32,
    pub place: BarPlace,
    pub text: String,
    pub ok: bool,
    pub pastable: bool,
}

impl Default for ActionBarState {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            rev: 0,
            place: BarPlace::Below,
            labels: Vec::new(),
        }
    }
}

pub fn custom_text_caption(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if !trimmed
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("text:"))
    {
        return None;
    }
    let rest = &trimmed[5..];
    let label: String = rest.trim().chars().take(16).collect();
    (!label.is_empty()).then_some(label)
}

fn is_text_forced(raw: Option<&str>) -> bool {
    let Some(trimmed) = raw.map(str::trim) else {
        return false;
    };
    trimmed.eq_ignore_ascii_case("text")
        || trimmed.eq_ignore_ascii_case("none")
        || custom_text_caption(raw).is_some()
}

fn icon_for(action: &ActionOffer) -> Option<IconName> {
    if is_text_forced(action.icon.as_deref()) {
        None
    } else {
        resolve_icon_name(action.icon.as_deref())
    }
}

fn has_vector_icon(action: &ActionOffer) -> bool {
    valid_inline_svg(action.icon.as_deref()).is_some() || icon_for(action).is_some()
}

fn action_caption(action: &ActionOffer) -> String {
    if let Some(cap) = custom_text_caption(action.icon.as_deref()) {
        return cap;
    }
    match action.icon.as_deref().map(str::trim) {
        Some("upper") => "AB".into(),
        Some("lower") => "ab".into(),
        _ => action.title.clone(),
    }
}

pub fn action_width(action: &ActionOffer) -> f32 {
    if action.is_back {
        24.0
    } else if has_vector_icon(action) {
        28.0
    } else {
        let cap = action_caption(action);
        let text_w: f32 = cap
            .chars()
            .map(|c| if (c as u32) > 127 { 13.5 } else { 7.8 })
            .sum();
        (10.0 + text_w).round().min(132.0)
    }
}

pub fn bar_width(items: &[ActionOffer]) -> f32 {
    items.iter().fold(6.0, |w, a| {
        w + action_width(a) + if a.separator { 5.0 } else { 0.0 }
    })
}

pub fn confirm_label_for(action: Option<&ActionOffer>) -> String {
    let en = english();
    let Some(action) = action else {
        return if en { "Done" } else { "已完成" }.into();
    };
    let icon = action.icon.as_deref().unwrap_or("").to_ascii_lowercase();
    let title_low = action.title.trim().to_ascii_lowercase();
    if icon == "copy" || title_low == "复制" || title_low == "copy" {
        return if en { "Copied" } else { "已复制" }.into();
    }
    if icon == "cut" || icon == "scissors" || title_low == "剪切" || title_low == "cut" {
        return if en { "Cut" } else { "已剪切" }.into();
    }
    if icon == "paste" || title_low == "粘贴" || title_low == "paste" {
        return if en { "Pasted" } else { "已粘贴" }.into();
    }
    if icon == "search" || title_low == "搜索" || title_low == "search" {
        return if en { "Searched" } else { "已搜索" }.into();
    }
    if icon == "link" || title_low == "打开链接" || title_low == "open link" {
        return if en { "Opened" } else { "已打开" }.into();
    }
    if icon == "mail" || title_low == "发邮件" || title_low == "send email" {
        return if en { "Composing" } else { "已撰写" }.into();
    }
    if icon == "upper" || title_low == "大写" || title_low == "uppercase" {
        return if en { "Uppercased" } else { "已转大写" }.into();
    }
    if icon == "lower" || title_low == "小写" || title_low == "lowercase" {
        return if en { "Lowercased" } else { "已转小写" }.into();
    }
    if icon == "translate"
        || icon == "st"
        || action.title.contains("翻译")
        || title_low.contains("translate")
    {
        return if en { "Translating" } else { "已发送翻译" }.into();
    }
    if en { "Done" } else { "已完成" }.into()
}

pub fn confirmation_pill(label: impl IntoReactive<SharedString>, anim: Option<&Motion>) -> View {
    let mut v = view()
        .h(px(35.0))
        .px(px(12.0))
        .rounded_full()
        .bg(AdaptiveColor::new(
            rgb(0xFFFFFF).opacity(0.97),
            rgb(0x242426).opacity(0.96),
        ))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.08),
            rgb(0xFFFFFF).opacity(0.14),
        ))
        .shadow_xl()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            view()
                .w(px(18.0))
                .h(px(18.0))
                .rounded_full()
                .bg(AdaptiveColor::rgb(0x34C759, 0x30D158))
                .items_center()
                .justify_center()
                .child(icon(IconName::Check, 11.5, 3.0, rgb(0xFFFFFF))),
        )
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .letter_spacing(px(-0.13))
                .text_color(text_primary),
        );
    if let Some(m) = anim {
        v = v.bind_motion(m);
    }
    v
}

const RESULT_MAX_DISPLAY_CHARS: usize = 240;
const RESULT_MAX_DISPLAY_LINES: usize = 6;

fn result_display_text(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let line_truncated = lines.len() > RESULT_MAX_DISPLAY_LINES;
    let joined = if line_truncated {
        lines[..RESULT_MAX_DISPLAY_LINES].join("\n")
    } else {
        raw.to_owned()
    };
    if joined.chars().count() <= RESULT_MAX_DISPLAY_CHARS {
        return if line_truncated {
            format!("{joined}…")
        } else {
            joined
        };
    }
    let mut out: String = joined.chars().take(RESULT_MAX_DISPLAY_CHARS).collect();
    out.push('…');
    out
}

pub fn result_bubble_size(state: &ResultBubbleState) -> (f32, f32) {
    let display = result_display_text(&state.text);
    let mut max_line_px = 0.0_f32;
    let mut explicit_lines = 0usize;
    for line in display.lines() {
        explicit_lines += 1;
        let line_px: f32 = line
            .chars()
            .map(|c| if (c as u32) > 127 { 13.0 } else { 7.6 })
            .sum();
        max_line_px = max_line_px.max(line_px);
    }
    explicit_lines = explicit_lines.max(1);
    let extra_w = if state.ok { 84.0 } else { 66.0 };
    let card_w = (max_line_px + extra_w).ceil().clamp(176.0, 380.0);
    let content_w = (card_w - extra_w).max(80.0);
    let mut wrapped_lines = 0usize;
    for line in display.lines() {
        let line_px: f32 = line
            .chars()
            .map(|c| if (c as u32) > 127 { 13.0 } else { 7.6 })
            .sum();
        wrapped_lines += ((line_px / content_w).ceil() as usize).max(1);
    }
    let total_lines = wrapped_lines.max(explicit_lines).clamp(1, 6);
    let card_h = if total_lines == 1 {
        BAR_HEIGHT
    } else {
        (total_lines as f32 * 19.0 + 22.0).max(BAR_HEIGHT)
    };
    (card_w, card_h)
}

fn bubble_icon_btn(
    ic: IconName,
    tip: SharedString,
    tid: &'static str,
    on_press: impl Fn() + 'static,
) -> View {
    view().child(
        button()
            .test_id(tid)
            .accessibility_label(tip.clone())
            .tooltip(button_tooltip(tip))
            .w(px(28.0))
            .h(px(28.0))
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .hover(|s| {
                s.bg(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.07),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
            })
            .active(|s| {
                s.bg(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.13),
                    rgb(0xFFFFFF).opacity(0.18),
                ))
            })
            .on_press(on_press)
            .child(icon(ic, 14.5, 2.0, move || theme().popover_foreground)),
    )
}

pub fn result_bubble(
    state: ResultBubbleState,
    on_copy: impl Fn(String) + 'static,
    on_close: impl Fn() + 'static,
    anim: Option<&Motion>,
) -> View {
    let (card_w, card_h) = result_bubble_size(&state);
    let en = english();
    let copy_tip: SharedString = if en { "Copy" } else { "复制" }.into();
    let close_tip: SharedString = if en { "Close" } else { "关闭" }.into();
    let display_text = result_display_text(&state.text);
    let text_to_copy = state.text;

    let mut v = view()
        .test_id("result-bubble")
        .w(px(card_w))
        .min_h(px(card_h))
        .px(px(12.0))
        .py(px(7.0))
        .rounded(px(11.0))
        .bg(AdaptiveColor::new(
            rgb(0xFFFFFF).opacity(0.96),
            rgb(0x242426).opacity(0.95),
        ))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.08),
            rgb(0xFFFFFF).opacity(0.13),
        ))
        .shadow_xl()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child((!state.ok).then(|| {
            icon(IconName::AlertCircle, 15.0, 2.0, move || {
                theme().destructive
            })
        }))
        .child(
            text(display_text)
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .style_with(move |s| {
                    if state.ok {
                        s.text_color(text_primary)
                    } else {
                        s.text_color(move || theme().destructive)
                    }
                }),
        )
        .child(state.ok.then(|| {
            bubble_icon_btn(IconName::Copy, copy_tip, "result-copy-btn", move || {
                on_copy(text_to_copy.clone());
            })
        }))
        .child(bubble_icon_btn(
            IconName::X,
            close_tip,
            "result-close-btn",
            on_close,
        ));

    if let Some(m) = anim {
        v = v.bind_motion(m);
    }
    v
}

pub fn action_spinner() -> CanvasView {
    let angle: AnimatedValue = animated_value(0.0);
    let alive = stored(true);
    let owner = Owner::current();

    if !reduce_motion() {
        owner.run(|| {
            spawn(async move {
                while alive.try_with(|v| *v).unwrap_or(false) {
                    angle.set(0.0);
                    if !angle
                        .timing(std::f32::consts::TAU, 750.0, Easing::Linear)
                        .await
                    {
                        break;
                    }
                }
            });
        });
    }
    cleanup(move || {
        let _ = alive.try_with(|v| *v = false);
    });

    canvas(move || {
        let head = color(theme().primary);
        let track = head.opacity(0.22);
        Painter::new()
            .line_width(2.0)
            .line_cap(LineCap::Round)
            .stroke_color(track)
            .begin_path()
            .arc(8.0, 8.0, 5.8, Radians(0.0), Radians(std::f32::consts::TAU))
            .stroke()
            .stroke_color(head)
            .translate(8.0, 8.0)
            .rotate(&angle)
            .begin_path()
            .arc(
                0.0,
                0.0,
                5.8,
                Radians(-std::f32::consts::FRAC_PI_2),
                Radians(-std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * 0.32),
            )
            .stroke()
    })
    .size(px(16.0))
}

pub type PendingActionState = (Signal<Option<usize>>, Signal<Option<usize>>);

pub fn action_button(
    index: usize,
    action: ActionOffer,
    pending_state: Option<PendingActionState>,
    show_confirm: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let press_motion = motion();
    let confirmed = signal(false);
    let pressing = stored(false);
    let confirm_token = stored(0_u64);
    let deferred_wait = action.deferred_wait;
    let has_submenu = action.has_submenu;
    let is_back = action.is_back;
    let w = action_width(&action);
    let has_sep = action.separator;
    let inline_svg = valid_inline_svg(action.icon.as_deref());
    let resolved_icon = icon_for(&action);
    let is_vec = inline_svg.is_some() || resolved_icon.is_some();
    let cap = action_caption(&action);
    let title: SharedString = t_owned(&action.title);

    let pending_sig = pending_state.map(|(p, _)| p);
    let loading_sig = pending_state.map(|(_, l)| l);
    let is_any_pending = move || pending_sig.is_some_and(|s| s.try_get().flatten().is_some());
    let is_any_pending_untracked =
        move || pending_sig.is_some_and(|s| untracked(|| s.try_get()).flatten().is_some());
    let is_this_loading = move || loading_sig.is_some_and(|s| s.try_get().flatten() == Some(index));
    let is_other_loading = move || {
        loading_sig
            .and_then(|s| s.try_get().flatten())
            .is_some_and(|active| active != index)
    };

    let normal_inner = move || -> AnyElement {
        if is_vec {
            let svg_for_branch = inline_svg.clone();
            when(
                move || confirmed.get(),
                || {
                    icon(IconName::Check, 16.0, 2.5, move || {
                        theme().primary_foreground
                    })
                },
            )
            .otherwise(move || {
                if let Some(svg_str) = &svg_for_branch {
                    svg_icon(svg_str.clone(), 16.5, move || theme().popover_foreground)
                        .into_element()
                } else if let Some(name) = resolved_icon {
                    icon(name, 16.5, 2.0, move || theme().popover_foreground).into_element()
                } else {
                    view().into_element()
                }
            })
            .into_element()
        } else {
            text(cap.clone())
                .text_size(px(12.0))
                .number_of_lines(1)
                .style_with(move |s| {
                    if confirmed.get() {
                        s.font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().primary_foreground)
                    } else {
                        s.text_color(move || theme().popover_foreground)
                    }
                })
                .into_element()
        }
    };
    let inner = when(is_this_loading, action_spinner)
        .otherwise(normal_inner)
        .into_element();

    view()
        .flex_row()
        .items_center()
        .child(has_sep.then(|| {
            view()
                .h(px(16.0))
                .w(px(1.0))
                .mx(px(2.0))
                .bg(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.09),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
        }))
        .child(
            button()
                .accessibility_label(title.clone())
                .selected(move || confirmed.get())
                .tooltip(button_tooltip(title))
                .w(px(w))
                .h(px(32.0))
                .items_center()
                .justify_center()
                .rounded(px(7.5))
                .focus_visible(|s| s.border_1().border_color(move || theme().primary))
                .hover(move |s| {
                    if confirmed.get() {
                        s.bg(move || theme().primary)
                    } else if is_any_pending() {
                        s
                    } else {
                        s.bg(AdaptiveColor::new(
                            rgb(0x000000).opacity(0.07),
                            rgb(0xFFFFFF).opacity(0.12),
                        ))
                    }
                })
                .active(move |s| {
                    if confirmed.get() {
                        s.bg(move || theme().primary)
                    } else if is_any_pending() {
                        s
                    } else {
                        s.bg(AdaptiveColor::new(
                            rgb(0x000000).opacity(0.13),
                            rgb(0xFFFFFF).opacity(0.18),
                        ))
                    }
                })
                .style_when(move || confirmed.get(), |s| s.bg(move || theme().primary))
                .style_when(is_this_loading, |s| {
                    s.bg(move || theme().primary.opacity(0.12))
                })
                .style_when(is_other_loading, |s| s.opacity(0.45))
                .on_press_down(move || {
                    if is_any_pending_untracked() {
                        return;
                    }
                    pressing.with(|p| *p = true);
                    if !reduce_motion() {
                        let spec =
                            MotionSpec::new(KeyframeTiming::new(50.0).easing(Easing::EaseOut))
                                .values(MotionChannel::ScaleX, [1.0, 0.88])
                                .values(MotionChannel::ScaleY, [1.0, 0.88]);
                        let _ = press_motion.play(spec);
                    }
                })
                .on_press_up(move || {
                    let was = pressing.with(|p| std::mem::replace(p, false));
                    if !was || reduce_motion() {
                        return;
                    }
                    let spec = MotionSpec::new(KeyframeTiming::new(100.0).easing(Easing::EaseOut))
                        .values(MotionChannel::ScaleX, [0.88, 1.0])
                        .values(MotionChannel::ScaleY, [0.88, 1.0]);
                    let _ = press_motion.play(spec);
                })
                .on_press(move || {
                    pressing.with(|p| *p = false);
                    if is_any_pending_untracked() {
                        return;
                    }
                    if show_confirm() && !deferred_wait && !has_submenu && !is_back {
                        confirmed.set(true);
                        let tok = confirm_token.with(|t| {
                            *t += 1;
                            *t
                        });
                        spawn(async move {
                            timer(Duration::from_millis(240)).await;
                            if confirm_token.try_with(|t| *t == tok).unwrap_or(false) {
                                let _ = confirmed.try_set(false);
                            }
                        });
                        if !reduce_motion() {
                            let spec =
                                MotionSpec::new(KeyframeTiming::new(140.0).easing(Easing::EaseOut))
                                    .values(MotionChannel::ScaleX, [0.88, 1.05, 1.0])
                                    .values(MotionChannel::ScaleY, [0.88, 1.05, 1.0]);
                            let _ = press_motion.play(spec);
                        }
                    }
                    on_press();
                })
                .child(
                    view()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .bind_motion(&press_motion)
                        .child(inner),
                )
                .child(has_submenu.then(|| {
                    view()
                        .absolute()
                        .right(px(3.0))
                        .bottom(px(3.0))
                        .w(px(3.5))
                        .h(px(3.5))
                        .rounded_full()
                        .bg(AdaptiveColor::new(
                            rgb(0x000000).opacity(0.42),
                            rgb(0xFFFFFF).opacity(0.48),
                        ))
                })),
        )
}

pub fn action_toolbar(
    actions: Vec<ActionOffer>,
    preview: bool,
    click_feedback: impl Fn() -> u8 + 'static,
    test_id: Option<&'static str>,
    outer_motion: Option<Motion>,
    pending_state: Option<PendingActionState>,
    on_action: impl Fn(usize) + 'static,
) -> View {
    let click_feedback: Rc<dyn Fn() -> u8> = Rc::new(click_feedback);
    let on_action: Rc<dyn Fn(usize)> = Rc::new(on_action);
    let preview_confirm = signal(None::<SharedString>);
    let preview_motion = motion();
    let preview_token = stored(0_u64);
    let preview_owner = Owner::current();
    cleanup(move || preview_motion.stop());

    let actions_rc = Rc::new(actions);

    let build_pill = Rc::new(move |wrapping: bool, m_opt: Option<Motion>| {
        let mut pill = view()
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(px(10.0))
            .bg(AdaptiveColor::new(
                rgb(0xFFFFFF).opacity(0.96),
                rgb(0x242426).opacity(0.95),
            ))
            .border_1()
            .border_color(AdaptiveColor::new(
                rgb(0x000000).opacity(0.08),
                rgb(0xFFFFFF).opacity(0.13),
            ))
            .px(px(2.0))
            .py(px(2.0))
            .shadow_xl();

        if wrapping {
            pill = pill.flex_wrap();
        } else {
            pill = pill.h(px(BAR_HEIGHT));
        }
        if let Some(tid) = test_id {
            pill = pill.test_id(tid);
        }
        if let Some(m) = m_opt {
            pill = pill.bind_motion(&m);
        }

        for (index, act) in actions_rc.iter().enumerate() {
            let cf = click_feedback.clone();
            let cf_click = click_feedback.clone();
            let cb = on_action.clone();
            let acts_copy = actions_rc.clone();
            pill = pill.child(action_button(
                index,
                act.clone(),
                pending_state,
                move || cf() != 0,
                move || {
                    if preview && cf_click() == 1 {
                        let lbl: SharedString = confirm_label_for(acts_copy.get(index)).into();
                        preview_confirm.set(Some(lbl));
                        if !reduce_motion() {
                            preview_motion.value(MotionChannel::Opacity).set(0.75);
                            preview_motion.value(MotionChannel::ScaleX).set(0.92);
                            preview_motion.value(MotionChannel::ScaleY).set(0.92);
                            let spec =
                                MotionSpec::new(KeyframeTiming::new(140.0).easing(Easing::EaseOut))
                                    .track(
                                        MotionChannel::Opacity,
                                        [
                                            Keyframe::at(0.0, 0.75),
                                            Keyframe::at(0.65, 1.0),
                                            Keyframe::at(1.0, 1.0),
                                        ],
                                    )
                                    .track(
                                        MotionChannel::ScaleX,
                                        [
                                            Keyframe::at(0.0, 0.92),
                                            Keyframe::at(0.65, 1.03),
                                            Keyframe::at(1.0, 1.0),
                                        ],
                                    )
                                    .track(
                                        MotionChannel::ScaleY,
                                        [
                                            Keyframe::at(0.0, 0.92),
                                            Keyframe::at(0.65, 1.03),
                                            Keyframe::at(1.0, 1.0),
                                        ],
                                    );
                            let _ = preview_motion.play(spec);
                        }
                        let tok = preview_token.with(|t| {
                            *t += 1;
                            *t
                        });
                        preview_owner.run(|| {
                            spawn(async move {
                                timer(Duration::from_millis(650)).await;
                                if preview_token.try_with(|t| *t == tok).unwrap_or(false) {
                                    let _ = preview_confirm.try_set(None);
                                }
                            });
                        });
                    }
                    cb(index);
                },
            ));
        }
        pill
    });

    if preview {
        let build_pill_fallback = build_pill.clone();
        view()
            .min_h(px(BAR_HEIGHT))
            .items_center()
            .justify_center()
            .child(
                when(
                    move || preview_confirm.get().is_some(),
                    move || {
                        confirmation_pill(
                            move || preview_confirm.get().unwrap_or_default(),
                            Some(&preview_motion),
                        )
                    },
                )
                .otherwise(move || build_pill_fallback(true, outer_motion)),
            )
    } else {
        build_pill(false, outer_motion)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExitVariant {
    Confirm,
    Dismiss,
}

pub struct ExitRequest {
    pub delay_ms: Option<u64>,
    pub variant: ExitVariant,
    pub place: BarPlace,
    pub confirm_text: Option<String>,
    pub on_done: Box<dyn FnOnce() + 'static>,
}

struct ControllerHandlers {
    id: u64,
    enter: Rc<dyn Fn(BarPlace)>,
    exit: Rc<dyn Fn(ExitRequest)>,
    cancel: Rc<dyn Fn()>,
    begin_pending: Rc<dyn Fn(usize)>,
    clear_pending: Rc<dyn Fn()>,
}

#[derive(Clone)]
pub struct SelectionBarController {
    bound: Rc<RefCell<Option<ControllerHandlers>>>,
}

impl Default for SelectionBarController {
    fn default() -> Self {
        Self {
            bound: Rc::new(RefCell::new(None)),
        }
    }
}

impl SelectionBarController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn play_enter(&self, place: BarPlace) {
        let enter = self.bound.borrow().as_ref().map(|h| Rc::clone(&h.enter));
        if let Some(enter) = enter {
            enter(place);
        }
    }

    pub fn play_exit(&self, req: ExitRequest) {
        let exit = self.bound.borrow().as_ref().map(|h| Rc::clone(&h.exit));
        if let Some(exit) = exit {
            exit(req);
        } else {
            (req.on_done)();
        }
    }

    pub fn cancel_exit(&self) {
        let cancel = self.bound.borrow().as_ref().map(|h| Rc::clone(&h.cancel));
        if let Some(cancel) = cancel {
            cancel();
        }
    }

    pub fn begin_pending(&self, index: usize) {
        let begin = self
            .bound
            .borrow()
            .as_ref()
            .map(|h| Rc::clone(&h.begin_pending));
        if let Some(begin) = begin {
            begin(index);
        }
    }

    pub fn clear_pending(&self) {
        let clear = self
            .bound
            .borrow()
            .as_ref()
            .map(|h| Rc::clone(&h.clear_pending));
        if let Some(clear) = clear {
            clear();
        }
    }
}

pub fn selection_bar_overlay(
    actions: Signal<ActionBarState>,
    result: Signal<Option<ResultBubbleState>>,
    controller: SelectionBarController,
    click_feedback: impl Fn() -> u8 + 'static,
    on_action: impl Fn(usize) + 'static,
    on_copy_result: impl Fn(String) + 'static,
    on_close_result: impl Fn() + 'static,
) -> View {
    let click_feedback: Rc<dyn Fn() -> u8> = Rc::new(click_feedback);
    let on_action: Rc<dyn Fn(usize)> = Rc::new(on_action);
    let on_copy_result: Rc<dyn Fn(String)> = Rc::new(on_copy_result);
    let on_close_result: Rc<dyn Fn()> = Rc::new(on_close_result);

    let overlay_owner = Owner::current();
    let confirm_label = signal(None::<SharedString>);
    let bar_motion = motion();
    let enter_offset = |place: BarPlace| if place == BarPlace::Above { 4.0 } else { -4.0 };
    let initial_place = actions.get_untracked().place;
    if reduce_motion() {
        bar_motion.reset();
    } else {
        bar_motion.value(MotionChannel::Opacity).set(0.15);
        bar_motion
            .value(MotionChannel::TranslateY)
            .set(enter_offset(initial_place));
        bar_motion.value(MotionChannel::ScaleX).set(0.94);
        bar_motion.value(MotionChannel::ScaleY).set(0.94);
    }

    let exiting = stored(false);
    let exit_variant = stored(None::<ExitVariant>);
    let exit_token = stored(0_u64);
    let pending_idx = signal(None::<usize>);
    let loading_idx = signal(None::<usize>);
    let pending_token = stored(0_u64);

    let clear_pending = move || {
        let _ = pending_token.try_with(|t| *t += 1);
        let _ = pending_idx.try_set(None);
        let _ = loading_idx.try_set(None);
    };

    let begin_pending = move |idx: usize| {
        let _ = pending_idx.try_set(Some(idx));
        let _ = loading_idx.try_set(None);
        let Some(tok) = pending_token.try_with(|t| {
            *t += 1;
            *t
        }) else {
            return;
        };
        overlay_owner.run(|| {
            spawn(async move {
                timer(Duration::from_millis(150)).await;
                if pending_token.try_with(|t| *t == tok).unwrap_or(false)
                    && untracked(|| pending_idx.try_get()).flatten() == Some(idx)
                {
                    let _ = loading_idx.try_set(Some(idx));
                }
            });
        });
    };

    let play_enter = move |place: BarPlace| {
        clear_pending();
        let _ = confirm_label.try_set(None);
        let _ = exiting.try_with(|e| *e = false);
        let _ = exit_variant.try_with(|v| *v = None);
        if exit_token.try_with(|t| *t += 1).is_none() {
            return;
        }
        if reduce_motion() {
            bar_motion.reset();
            return;
        }
        let from_y = enter_offset(place);
        bar_motion.value(MotionChannel::Opacity).set(0.15);
        bar_motion.value(MotionChannel::TranslateY).set(from_y);
        bar_motion.value(MotionChannel::ScaleX).set(0.94);
        bar_motion.value(MotionChannel::ScaleY).set(0.94);
        let spec = MotionSpec::new(KeyframeTiming::new(110.0).easing(Easing::EaseOut))
            .values(MotionChannel::Opacity, [0.15, 1.0])
            .values(MotionChannel::TranslateY, [from_y, 0.0])
            .values(MotionChannel::ScaleX, [0.94, 1.0])
            .values(MotionChannel::ScaleY, [0.94, 1.0]);
        let _ = bar_motion.play(spec);
    };

    let play_exit = move |req: ExitRequest| {
        clear_pending();
        let Some(already) = exiting.try_with(|e| *e) else {
            (req.on_done)();
            return;
        };
        let prev_var = exit_variant.try_with(|v| *v).flatten();
        if already
            && !(req.variant == ExitVariant::Confirm && prev_var == Some(ExitVariant::Dismiss))
        {
            return;
        }
        let _ = exiting.try_with(|e| *e = true);
        let _ = exit_variant.try_with(|v| *v = Some(req.variant));
        let Some(tok) = exit_token.try_with(|t| {
            *t += 1;
            *t
        }) else {
            (req.on_done)();
            return;
        };
        let on_done_slot = Rc::new(RefCell::new(Some(req.on_done)));
        let finish = move || {
            let still = exit_token.try_with(|t| *t == tok).unwrap_or(false)
                && exiting.try_with(|e| *e).unwrap_or(false);
            if still && let Some(cb) = on_done_slot.borrow_mut().take() {
                cb();
            }
        };

        if req.variant == ExitVariant::Confirm {
            let lbl: SharedString = req
                .confirm_text
                .unwrap_or_else(|| confirm_label_for(None))
                .into();
            let _ = confirm_label.try_set(Some(lbl));
            if !reduce_motion() {
                bar_motion.stop();
                bar_motion.value(MotionChannel::Opacity).set(0.75);
                bar_motion.value(MotionChannel::TranslateY).set(0.0);
                bar_motion.value(MotionChannel::ScaleX).set(0.9);
                bar_motion.value(MotionChannel::ScaleY).set(0.9);
                let pop_spec = MotionSpec::new(KeyframeTiming::new(140.0).easing(Easing::EaseOut))
                    .track(
                        MotionChannel::Opacity,
                        [
                            Keyframe::at(0.0, 0.75),
                            Keyframe::at(0.65, 1.0),
                            Keyframe::at(1.0, 1.0),
                        ],
                    )
                    .track(
                        MotionChannel::TranslateY,
                        [Keyframe::at(0.0, 0.0), Keyframe::at(1.0, 0.0)],
                    )
                    .track(
                        MotionChannel::ScaleX,
                        [
                            Keyframe::at(0.0, 0.9),
                            Keyframe::at(0.65, 1.03),
                            Keyframe::at(1.0, 1.0),
                        ],
                    )
                    .track(
                        MotionChannel::ScaleY,
                        [
                            Keyframe::at(0.0, 0.9),
                            Keyframe::at(0.65, 1.03),
                            Keyframe::at(1.0, 1.0),
                        ],
                    );
                let _ = bar_motion.play(pop_spec);
            } else {
                bar_motion.reset();
            }
            let hold_ms = req
                .delay_ms
                .unwrap_or(if reduce_motion() { 240 } else { 360 });
            let place = req.place;
            overlay_owner.run(|| {
                spawn(async move {
                    timer(Duration::from_millis(hold_ms)).await;
                    let still = exit_token.try_with(|t| *t == tok).unwrap_or(false)
                        && exiting.try_with(|e| *e).unwrap_or(false);
                    if !still {
                        return;
                    }
                    if !reduce_motion() {
                        let end_y = if place == BarPlace::Above { 6.0 } else { -6.0 };
                        let out_spec =
                            MotionSpec::new(KeyframeTiming::new(130.0).easing(Easing::EaseIn))
                                .values(MotionChannel::Opacity, [1.0, 0.0])
                                .values(MotionChannel::TranslateY, [0.0, end_y])
                                .values(MotionChannel::ScaleX, [1.0, 0.95])
                                .values(MotionChannel::ScaleY, [1.0, 0.95]);
                        let _ = bar_motion.play(out_spec);
                        timer(Duration::from_millis(145)).await;
                    }
                    finish();
                });
            });
            return;
        }

        if reduce_motion() {
            finish();
            return;
        }
        let dismiss_spec = MotionSpec::new(KeyframeTiming::new(80.0).easing(Easing::EaseIn))
            .values(MotionChannel::Opacity, [1.0, 0.0])
            .values(MotionChannel::TranslateY, [0.0, 0.0])
            .values(MotionChannel::ScaleX, [1.0, 0.96])
            .values(MotionChannel::ScaleY, [1.0, 0.96]);
        let _ = bar_motion.play(dismiss_spec);
        overlay_owner.run(|| {
            spawn(async move {
                timer(Duration::from_millis(90)).await;
                finish();
            });
        });
    };

    let cancel_exit = move || {
        clear_pending();
        let _ = confirm_label.try_set(None);
        let _ = exiting.try_with(|e| *e = false);
        let _ = exit_variant.try_with(|v| *v = None);
        let _ = exit_token.try_with(|t| *t += 1);
    };

    static NEXT_BIND_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let bind_id = NEXT_BIND_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *controller.bound.borrow_mut() = Some(ControllerHandlers {
        id: bind_id,
        enter: Rc::new(play_enter),
        exit: Rc::new(play_exit),
        cancel: Rc::new(cancel_exit),
        begin_pending: Rc::new(begin_pending),
        clear_pending: Rc::new(clear_pending),
    });

    spawn(async move {
        if !exiting.try_with(|e| *e).unwrap_or(true)
            && let Some(place) = untracked(|| actions.try_get()).map(|s| s.place)
        {
            play_enter(place);
        }
    });

    let bound_cleanup = Rc::clone(&controller.bound);
    cleanup(move || {
        clear_pending();
        let _ = exit_token.try_with(|t| *t += 1);
        bar_motion.stop();
        let mut slot = bound_cleanup.borrow_mut();
        if slot.as_ref().is_some_and(|h| h.id == bind_id) {
            *slot = None;
        }
    });

    view()
        .flex_1()
        .pointer_events(PointerEvents::BoxNone)
        .items_center()
        .justify_start()
        .pl(px(BAR_PAD_X))
        .pr(px(BAR_PAD_X))
        .pt(px(BAR_PAD_TOP))
        .pb(px(BAR_PAD_BOTTOM))
        .child(
            when(
                move || confirm_label.get().is_some(),
                move || {
                    confirmation_pill(
                        move || confirm_label.get().unwrap_or_default(),
                        Some(&bar_motion),
                    )
                },
            )
            .otherwise(move || {
                let cf = click_feedback.clone();
                let cb = on_action.clone();
                let on_cp = on_copy_result.clone();
                let on_cl = on_close_result.clone();
                dynamic(move || {
                    if let Some(res) = result.get() {
                        let cp = on_cp.clone();
                        let cl = on_cl.clone();
                        return result_bubble(
                            res,
                            move |txt| cp(txt),
                            move || cl(),
                            Some(&bar_motion),
                        )
                        .into_element();
                    }
                    let current = actions.get();
                    let _ = crate::i18n::language();
                    let cf_inner = cf.clone();
                    let cb_inner = cb.clone();
                    untracked(move || {
                        action_toolbar(
                            current.labels,
                            false,
                            move || cf_inner(),
                            None,
                            Some(bar_motion),
                            Some((pending_idx, loading_idx)),
                            move |idx| cb_inner(idx),
                        )
                        .into_element()
                    })
                })
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_text_caption_handles_multibyte_utf8_without_panic() {
        assert_eq!(custom_text_caption(Some("中文长标题测试")), None);
        assert_eq!(custom_text_caption(Some("🚀✨🔥🎉")), None);
        assert_eq!(
            custom_text_caption(Some("  TEXT:译AI🚀  ")),
            Some("译AI🚀".to_owned())
        );
        assert_eq!(custom_text_caption(Some("text:   ")), None);
    }

    #[test]
    fn result_display_text_truncates_long_and_multiline_cjk_safely() {
        let short = "zhōng wén";
        assert_eq!(result_display_text(short), short);

        let long_cjk = "汉".repeat(300);
        let cut = result_display_text(&long_cjk);
        assert!(cut.ends_with('…'));
        assert_eq!(cut.chars().count(), RESULT_MAX_DISPLAY_CHARS + 1);

        let many_lines = (1..=10)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let cut_lines = result_display_text(&many_lines);
        assert!(cut_lines.ends_with('…'));
        assert_eq!(cut_lines.lines().count(), RESULT_MAX_DISPLAY_LINES);
    }
}
