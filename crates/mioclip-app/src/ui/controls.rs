//! Reusable styled controls built on `nsh-base` matching `src/ui/controls.tsx` and `ButtonTooltip.tsx`.

use std::rc::Rc;

use nsh_base::{
    ButtonElement, SelectEntry, SelectItem, TooltipElement, button, dialog, select, switch, theme,
    tooltip,
};
use nsh_core::prelude::*;

use crate::ui::icons::{IconName, icon};
use crate::ui::surface::{is_win_acrylic, text_primary};

pub fn button_tooltip(label: impl IntoReactive<SharedString>) -> TooltipElement {
    tooltip()
        .placement(Placement::Bottom)
        .delay(260.0)
        .offset(px(6.0))
        .max_w(px(320.0))
        .min_h(px(26.0))
        .justify_center()
        .rounded(px(7.0))
        .px(px(9.0))
        .py_1()
        .bg(rgb(0x1A1A1C))
        .border_1()
        .border_color(rgb(0xFFFFFF).opacity(0.16))
        .shadow_md()
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(0xF0F0F2)),
        )
}

pub fn apple_switch(
    small: bool,
    a11y_label: impl IntoReactive<SharedString>,
    checked: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let (track_w, track_h, thumb_sz, shift) = if small {
        (34.0, 20.0, 16.0, 14.0)
    } else {
        (42.0, 24.0, 20.0, 18.0)
    };
    let label_rx = a11y_label.into_reactive();
    let checked_rx = checked.into_reactive();
    let disabled_rx = disabled.into_reactive();
    let success = move || theme().color("success").unwrap_or_else(|| theme().primary);

    switch()
        .checked(move || checked_rx.get())
        .disabled(move || disabled_rx.get())
        .accessibility_label(move || Some(label_rx.get()))
        .on_change(move |val: &bool| on_change(*val))
        .track_class("disabled:opacity-45")
        .thumb_class(
            "group-active/nsh-switch:scale-x-125 motion-reduce:group-active/nsh-switch:scale-x-100",
        )
        .track_style(move |s| {
            let base = s
                .w(px(track_w))
                .h(px(track_h))
                .rounded_full()
                .p(px(2.0))
                .bg(AdaptiveColor::new(
                    rgb(0xE5E5EA),
                    rgb(0xFFFFFF).opacity(0.18),
                ))
                .checked(move |s| s.bg(success));
            if reduce_motion() {
                base.transition_none()
            } else {
                base.transition_colors().duration(200.0)
            }
        })
        .thumb_style(move |s| {
            let base = s
                .w(px(thumb_sz))
                .h(px(thumb_sz))
                .rounded_full()
                .bg(rgb(0xFFFFFF))
                .shadow_xs()
                .origin_left()
                .checked(move |s| s.origin_right().translate_x(px(shift)));
            if reduce_motion() {
                base.transition_none()
            } else {
                base.transition_transform().duration(200.0)
            }
        })
}

#[derive(Clone, PartialEq, Eq)]
pub struct SegmentedOption {
    pub value: SharedString,
    pub label: SharedString,
}

impl SegmentedOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

pub fn apple_segmented(
    small: bool,
    width: Option<f32>,
    options: Vec<SegmentedOption>,
    selected_value: impl Fn() -> SharedString + 'static,
    disabled: impl Fn() -> bool + 'static,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let selected_fn: Rc<dyn Fn() -> SharedString> = Rc::new(selected_value);
    let disabled_fn: Rc<dyn Fn() -> bool> = Rc::new(disabled);
    let on_change: Rc<dyn Fn(&str)> = Rc::new(on_change);
    let options_for_pill = options.clone();
    let options_for_layout = options.clone();

    let track_width = signal(0.0_f32);
    let pill_x = animated_value(0.0_f32);
    let padding = 3.0_f32;
    let count = options.len().max(1) as f32;

    let pill_width = move || {
        let w = track_width.get();
        if w <= padding * 2.0 {
            0.0
        } else {
            (w - padding * 2.0) / count
        }
    };

    let selected_for_effect = selected_fn.clone();
    effect(move || {
        let cur = selected_for_effect();
        let idx = options_for_pill
            .iter()
            .position(|o| o.value == cur)
            .unwrap_or(0) as f32;
        let pw = pill_width();
        if pw > 0.0 {
            if reduce_motion() {
                pill_x.set(idx * pw);
            } else {
                let spring = Spring::from_stiffness(380.0).damping_ratio(0.86);
                let _ = pill_x.spring(idx * pw, spring);
            }
        }
    });

    let height = if small { 30.0 } else { 34.0 };
    let selected_for_layout = selected_fn.clone();

    let mut track = view()
        .relative()
        .flex_row()
        .items_center()
        .h(px(height))
        .rounded(px(10.0))
        .p(px(padding))
        .bg(AdaptiveColor::new(
            rgb(0x000000).opacity(0.06),
            rgb(0x000000).opacity(0.28),
        ))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.04),
            rgb(0xFFFFFF).opacity(0.07),
        ))
        .on_layout(move |ev: &Bounds<Points>| {
            let w = ev.size.width.0;
            if (w - track_width.get_untracked()).abs() > 0.5 {
                track_width.set(w);
                let cur = selected_for_layout();
                let idx = options_for_layout
                    .iter()
                    .position(|o| o.value == cur)
                    .unwrap_or(0) as f32;
                let pw = (w - padding * 2.0) / count;
                pill_x.set(idx * pw);
            }
        });

    if let Some(w) = width {
        track = track.w(px(w));
    }

    let disabled_style_fn = disabled_fn.clone();
    track = track.style_when(move || disabled_style_fn(), |s| s.opacity(0.55));

    let pill = view()
        .pointer_events(PointerEvents::None)
        .absolute()
        .top(px(padding))
        .bottom(px(padding))
        .left(px(padding))
        .rounded(px(7.0))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.05),
            rgb(0xFFFFFF).opacity(0.13),
        ))
        .shadow_xs()
        .bg(move || {
            if is_win_acrylic() {
                AdaptiveColor::new(rgb(0xFFFFFF).opacity(0.72), rgb(0xFFFFFF).opacity(0.18))
            } else {
                AdaptiveColor::rgb(0xFFFFFF, 0x48484C)
            }
        })
        .w(move || px(pill_width()))
        .bind_translate_x(&pill_x);

    track = track.child(when(move || pill_width() > 0.0, move || pill.clone()));

    for opt in options {
        let val = opt.value.clone();
        let val_active = val.clone();
        let val_press = val.clone();
        let sel_a = selected_fn.clone();
        let sel_b = selected_fn.clone();
        let dis_press = disabled_fn.clone();
        let on_ch = on_change.clone();

        let is_active = move || sel_a() == val_active;
        let is_active_text = move || sel_b() == val;

        track = track.child(
            view()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .px_2()
                .role(AccessibilityRole::Tab)
                .accessible(true)
                .label(opt.label.clone())
                .style_when(
                    move || pill_width() <= 0.0 && is_active(),
                    |s| {
                        s.bg(move || {
                            if is_win_acrylic() {
                                AdaptiveColor::new(
                                    rgb(0xFFFFFF).opacity(0.72),
                                    rgb(0xFFFFFF).opacity(0.18),
                                )
                            } else {
                                AdaptiveColor::rgb(0xFFFFFF, 0x3A3A3D)
                            }
                        })
                    },
                )
                .on_press(move || {
                    if !dis_press() {
                        on_ch(val_press.as_ref());
                    }
                })
                .child(
                    text(opt.label)
                        .text_size(px(if small { 12.0 } else { 13.0 }))
                        .number_of_lines(1)
                        .style_with(move |s| {
                            if is_active_text() {
                                s.font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_primary())
                            } else {
                                s.font_weight(FontWeight::MEDIUM)
                                    .text_color(AdaptiveColor::rgb(0x515156, 0x98989D))
                            }
                        })
                        .hover(|s| s.text_color(AdaptiveColor::rgb(0x1D1D1F, 0xF5F5F7))),
                ),
        );
    }

    track
}

pub fn apple_select(
    items: Vec<SelectItem>,
    value: impl Fn() -> SharedString + 'static,
    a11y_label: impl IntoReactive<SharedString>,
    disabled: impl IntoReactive<bool>,
    width: Option<f32>,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let items_title = items.clone();
    let val_fn: Rc<dyn Fn() -> SharedString> = Rc::new(value);
    let val_trigger = val_fn.clone();
    let val_prop = val_fn.clone();
    let val_item = val_fn.clone();

    let mut trigger_view = view()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .border_1()
        .shadow_2xs()
        .bg(move || {
            if is_win_acrylic() {
                AdaptiveColor::new(rgb(0xFFFFFF).opacity(0.58), rgb(0xFFFFFF).opacity(0.10))
            } else {
                AdaptiveColor::new(rgb(0xFFFFFF), rgb(0xFFFFFF).opacity(0.11))
            }
        })
        .border_color(move || {
            if is_win_acrylic() {
                AdaptiveColor::new(rgb(0x000000).opacity(0.09), rgb(0xFFFFFF).opacity(0.13))
            } else {
                AdaptiveColor::new(rgb(0x000000).opacity(0.12), rgb(0xFFFFFF).opacity(0.13))
            }
        })
        .hover(|s| {
            s.bg(move || {
                if is_win_acrylic() {
                    AdaptiveColor::new(rgb(0xFFFFFF).opacity(0.76), rgb(0xFFFFFF).opacity(0.15))
                } else {
                    AdaptiveColor::new(rgb(0xFAFAFC), rgb(0xFFFFFF).opacity(0.15))
                }
            })
        })
        .child(
            text(move || {
                let cur = val_trigger();
                items_title
                    .iter()
                    .find(|i| i.value == cur)
                    .map(|i| i.title.clone())
                    .unwrap_or(cur)
            })
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(text_primary)
            .number_of_lines(1),
        )
        .child(icon(IconName::ChevronDown, 13.0, 1.8, move || {
            theme().muted_foreground
        }));

    if let Some(w) = width {
        trigger_view = trigger_view.w(px(w));
    }

    let a11y_rx = a11y_label.into_reactive();
    let disabled_rx = disabled.into_reactive();
    let disabled_style_rx = disabled_rx.clone();
    trigger_view = trigger_view.style_with(move |s| {
        if disabled_style_rx.get() {
            s.opacity(0.55)
        } else {
            s
        }
    });

    select()
        .items(items)
        .value(move || Some(val_prop()))
        .disabled(move || disabled_rx.get())
        .accessibility_label(move || Some(a11y_rx.get()))
        .on_change(move |next: &Option<SharedString>| {
            if let Some(v) = next {
                on_change(v.as_ref());
            }
        })
        .popup_style(|s| {
            s.rounded(px(11.0))
                .p_1()
                .min_w(px(130.0))
                .border_1()
                .bg(AdaptiveColor::new(
                    rgb(0xFFFFFF).opacity(0.95),
                    rgb(0x2C2C2E).opacity(0.95),
                ))
                .border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.09),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
                .shadow_lg()
        })
        .item_class("rounded-[7px] px-2.5 py-1.5 text-[12.5px] text-foreground focus:bg-black/[0.08] dark:focus:bg-white/[0.14] selected:font-semibold flex-row items-center justify-between")
        .trigger(trigger_view)
        .render_item(move |item: &SelectEntry| {
            let item_val = item.value.clone();
            let val_check = val_item.clone();
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .w_full()
                .child(text(item.title.clone()).text_size(px(12.5)).text_color(text_primary))
                .child(when(
                    move || val_check() == item_val,
                    || icon(IconName::Check, 13.0, 1.8, move || theme().primary),
                ))
        })
}

pub fn style_toolbar_button(b: ButtonElement) -> ButtonElement {
    b.h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.10),
            rgb(0xFFFFFF).opacity(0.13),
        ))
        .bg(AdaptiveColor::new(
            rgb(0xFFFFFF).opacity(0.85),
            rgb(0xFFFFFF).opacity(0.09),
        ))
        .shadow_2xs()
        .hover(|s| {
            s.bg(AdaptiveColor::new(
                rgb(0x000000).opacity(0.05),
                rgb(0xFFFFFF).opacity(0.14),
            ))
        })
        .active(|s| s.opacity(0.75))
        .disabled_style(|s| s.opacity(0.35))
        .focus_visible(|s| s.border_color(move || theme().primary))
}

pub fn style_toolbar_view(v: View) -> View {
    v.h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.10),
            rgb(0xFFFFFF).opacity(0.13),
        ))
        .bg(AdaptiveColor::new(
            rgb(0xFFFFFF).opacity(0.85),
            rgb(0xFFFFFF).opacity(0.09),
        ))
        .shadow_2xs()
        .hover(|s| {
            s.bg(AdaptiveColor::new(
                rgb(0x000000).opacity(0.05),
                rgb(0xFFFFFF).opacity(0.14),
            ))
        })
        .active(|s| s.opacity(0.75))
        .focus_visible(|s| s.border_color(move || theme().primary))
}

pub fn toolbar_icon_button(
    icon_name: IconName,
    label: impl IntoReactive<SharedString>,
    disabled: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = label.into_reactive();
    let label_a11y = label_rx.clone();
    let label_tip = label_rx;
    let disabled_rx = disabled.into_reactive();
    style_toolbar_button(button())
        .w(px(32.0))
        .accessibility_label(move || Some(label_a11y.get()))
        .disabled(move || disabled_rx.get())
        .on_press(on_press)
        .tooltip(button_tooltip(label_tip))
        .child(icon(icon_name, 15.0, 1.9, move || theme().foreground))
}

pub fn choice(
    icon_name: Option<IconName>,
    label: impl IntoReactive<SharedString>,
    selected: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let selected_rx = selected.into_reactive();
    let disabled_rx = disabled.into_reactive();
    let sel_prop = selected_rx.clone();
    let sel_bg = selected_rx.clone();
    let sel_hover = selected_rx.clone();
    let sel_icon = selected_rx.clone();
    let sel_text = selected_rx;

    button()
        .selected(move || sel_prop.get())
        .disabled(move || disabled_rx.get())
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .disabled_style(|s| s.opacity(0.35))
        .focus_visible(|s| s.border_color(move || theme().primary))
        .hover(move |s| {
            if sel_hover.get() {
                s.opacity(0.90)
            } else {
                s.bg(move || theme().muted)
            }
        })
        .active(|s| s.opacity(0.78))
        .style_with(move |s| {
            if sel_bg.get() {
                s.bg(move || theme().primary)
                    .border_color(move || theme().primary)
            } else {
                s.border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.10),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
                .bg(AdaptiveColor::new(
                    rgb(0xFFFFFF).opacity(0.80),
                    rgb(0xFFFFFF).opacity(0.08),
                ))
            }
        })
        .child(icon_name.map(move |name| {
            icon(name, 14.0, 1.8, move || {
                if sel_icon.get() {
                    theme().primary_foreground
                } else {
                    theme().muted_foreground
                }
            })
        }))
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if sel_text.get() {
                        theme().primary_foreground
                    } else {
                        theme().foreground
                    }
                }),
        )
}

pub fn setting_row(
    label: impl IntoReactive<SharedString>,
    detail: impl IntoReactive<SharedString>,
    checked: impl IntoReactive<bool>,
    on_change: impl Fn(bool) + 'static,
) -> View {
    let label_rx = label.into_reactive();
    let label_a11y = label_rx.clone();
    view()
        .flex_row()
        .items_center()
        .gap_5()
        .px(px(14.0))
        .py(px(10.0))
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(
                    text(label_rx)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(detail)
                        .text_size(px(11.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(apple_switch(false, label_a11y, checked, false, on_change))
}

pub fn icon_button(
    icon_name: IconName,
    label: impl IntoReactive<SharedString>,
    active: impl IntoReactive<bool>,
    danger: bool,
    disabled: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = label.into_reactive();
    let label_a11y = label_rx.clone();
    let label_tip = label_rx.clone();
    let disabled_rx = disabled.into_reactive();
    let active_rx = active.into_reactive();

    button()
        .accessibility_label(move || Some(label_a11y.get()))
        .disabled(move || disabled_rx.get())
        .on_press(on_press)
        .tooltip(button_tooltip(label_tip))
        .w_8()
        .h_8()
        .items_center()
        .justify_center()
        .rounded_lg()
        .hover(|s| {
            s.bg(AdaptiveColor::new(
                rgb(0x000000).opacity(0.06),
                rgb(0xFFFFFF).opacity(0.10),
            ))
        })
        .active(|s| s.opacity(0.6))
        .disabled_style(|s| s.opacity(0.25))
        .focus_visible(|s| s.bg(move || theme().muted))
        .child(icon(icon_name, 15.0, 1.8, move || {
            if active_rx.get() {
                theme().primary
            } else if danger {
                theme().destructive
            } else {
                theme().muted_foreground
            }
        }))
}

pub fn modal_dialog<E: IntoElement + 'static>(
    open: impl Fn() -> bool + 'static,
    on_close: impl Fn() + 'static,
    content: impl Fn() -> E + 'static,
) -> impl IntoElement {
    let on_close: Rc<dyn Fn()> = Rc::new(on_close);
    when(open, move || {
        let close_cancel = on_close.clone();
        let close_backdrop = on_close.clone();
        dialog()
            .animation(ModalAnimation::Fade)
            .on_cancel(move || close_cancel())
            .flex_1()
            .relative()
            .items_center()
            .justify_center()
            .child(
                view()
                    .absolute()
                    .inset(px(0.0))
                    .bg(AdaptiveColor::new(
                        rgb(0x000000).opacity(0.30),
                        rgb(0x000000).opacity(0.45),
                    ))
                    .on_press(move || close_backdrop()),
            )
            .child(
                view()
                    .pointer_events(PointerEvents::BoxNone)
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .child(content()),
            )
    })
}
