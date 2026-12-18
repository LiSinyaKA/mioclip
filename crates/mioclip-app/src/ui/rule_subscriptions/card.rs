//! Rule subscription card, individual rule row, and detail popover.

use std::rc::Rc;

use nsh_base::{PopoverEvent, button, popover, theme};
use nsh_core::prelude::*;

use crate::{
    backend::{RuleItemView, RuleSubscriptionView},
    i18n::{t_owned, tr},
    ui::{
        controls::{apple_switch, button_tooltip, icon_button},
        icons::{IconName, icon},
        surface::{apple_card_spaced, format_local_timestamp, text_muted, text_primary},
    },
};

use super::{RuleSubscriptionController, format_mode_label, parse_error_info};

pub(super) fn render_sub_card(
    ctrl: &RuleSubscriptionController,
    sub: RuleSubscriptionView,
) -> View {
    let sub_id = sub.id.clone();
    let exp_sig = ctrl.expanded_subs;
    let id_check = sub.id.clone();
    let is_expanded: Rc<dyn Fn() -> bool> = Rc::new(move || exp_sig.get().contains(&id_check));

    let m_toggle = ctrl.clone();
    let id_toggle = sub.id.clone();

    let m_sync = ctrl.clone();
    let id_sync = sub.id.clone();

    let m_edit = ctrl.clone();
    let sub_for_edit = sub.clone();

    let m_del = ctrl.clone();
    let id_del = sub.id.clone();
    let name_del = sub.name.clone();

    let m_compat = ctrl.clone();
    let sub_compat = sub.clone();
    let sub_compat_row = sub.clone();

    let id_expand_toggle = sub.id.clone();
    let exp_lbl = is_expanded.clone();
    let exp_icon = is_expanded.clone();
    let exp_tip: Rc<dyn Fn() -> SharedString> = Rc::new(move || {
        if exp_lbl() {
            t_owned("收起")
        } else {
            SharedString::from(tr("展开规则", "Expand rules"))
        }
    });
    let exp_a11y = exp_tip.clone();
    let exp_tt = exp_tip;

    let ver_lbl = if sub.version.is_empty() {
        "—".to_owned()
    } else {
        sub.version.clone()
    };
    let right_controls = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            view()
                .px_2()
                .py(px(2.0))
                .rounded_full()
                .bg(move || theme().muted)
                .child(
                    text(format!(
                        "v{ver_lbl} · {}/{}",
                        sub.active_count, sub.total_count
                    ))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child((!sub.is_local).then(|| {
            icon_button(
                IconName::RotateCcw,
                SharedString::from(tr("立即同步", "Sync now")),
                false,
                false,
                move || m_sync.syncing_id.get().is_some(),
                move || m_sync.sync(&id_sync, true),
            )
        }))
        .child((!sub.is_local).then(|| {
            icon_button(
                IconName::Edit,
                SharedString::from(tr("修改订阅地址", "Edit URL")),
                false,
                false,
                false,
                move || {
                    m_edit.edit_error.set(None);
                    m_edit.edit_busy.set(false);
                    m_edit.edit_target.set(Some((
                        sub_for_edit.id.clone(),
                        sub_for_edit.name.clone(),
                        sub_for_edit.url.clone().unwrap_or_default(),
                    )));
                },
            )
        }))
        .child(icon_button(
            IconName::Trash,
            SharedString::from(format!("{} {}", t_owned("移除"), sub.name)),
            false,
            true,
            false,
            move || {
                m_del
                    .delete_target
                    .set(Some((id_del.clone(), name_del.clone())))
            },
        ))
        .child(apple_switch(
            false,
            SharedString::from(sub.name.clone()),
            sub.enabled,
            false,
            move |next| m_toggle.mutate("toggle", &id_toggle, "", next),
        ))
        .child(
            button()
                .accessibility_label(move || Some(exp_a11y()))
                .tooltip(button_tooltip(move || exp_tt()))
                .on_press(move || {
                    exp_sig.update(|set| {
                        if set.contains(&id_expand_toggle) {
                            set.remove(&id_expand_toggle);
                        } else {
                            set.insert(id_expand_toggle.clone());
                        }
                    });
                })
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
                .focus_visible(|s| s.bg(move || theme().muted))
                .child(dynamic(move || {
                    if exp_icon() {
                        icon(IconName::ChevronUp, 15.0, 1.8, text_muted).into_element()
                    } else {
                        icon(IconName::ChevronDown, 15.0, 1.8, text_muted).into_element()
                    }
                })),
        );

    let has_compat_issue =
        sub.last_error_code.as_deref() == Some("UPGRADE_REQUIRED") || sub.incompatible_count > 0;
    let subtitle_txt = if !sub.description.is_empty() {
        sub.description.clone()
    } else if let Some(u) = &sub.url {
        u.clone()
    } else {
        tr("本地导入规则集", "Local rule file").to_owned()
    };

    let meta_row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_wrap()
        .child(
            sub.author
                .as_deref()
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .map(|a| {
                    text(format!("{} {a}", tr("作者", "By")))
                        .text_size(px(11.5))
                        .text_color(text_muted)
                }),
        )
        .child(
            text(if let Some(ts) = sub.last_synced_ms {
                format!(
                    "· {} {}",
                    tr("上次同步", "Last synced"),
                    format_local_timestamp(ts)
                )
            } else {
                format!("· {}", tr("内置初始缓存", "Seed cache"))
            })
            .text_size(px(11.5))
            .text_color(text_muted),
        );

    let sub_compat_click = sub_compat;
    let compat_banner = has_compat_issue.then(|| {
        let msg = if sub.last_error_code.as_deref() == Some("UPGRADE_REQUIRED") {
            tr(
                "新版本规则需要升级 MioClip（当前仍在使用旧版可用规则）",
                "Updated ruleset requires a newer MioClip version (cached rules remain active)",
            )
            .to_owned()
        } else if crate::i18n::english() {
            format!(
                "{} rule(s) require a newer MioClip version",
                sub.incompatible_count
            )
        } else {
            format!("有 {} 条规则需升级 MioClip 后启用", sub.incompatible_count)
        };
        let warn_col = move || {
            theme()
                .color("warning")
                .unwrap_or_else(|| AdaptiveColor::new(rgb(0xB45309), rgb(0xFBBF24)))
        };
        button()
            .accessibility_label(move || Some(t_owned("需升级应用")))
            .on_press(move || m_compat.compat_target.set(Some(sub_compat_click.clone())))
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_lg()
            .border_1()
            .border_color(move || warn_col().opacity(0.30))
            .bg(move || warn_col().opacity(0.15))
            .hover(|s| s.opacity(0.90))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(icon(IconName::ShieldAlert, 15.0, 1.8, warn_col))
                    .child(
                        text(msg)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(warn_col)
                            .number_of_lines(1),
                    ),
            )
            .child(
                text(|| SharedString::from(tr("查看详情", "Details")))
                    .flex_shrink_0()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(warn_col),
            )
    });

    let err_line = sub
        .last_error
        .as_ref()
        .filter(|_| sub.last_error_code.as_deref() != Some("UPGRADE_REQUIRED"))
        .map(|err| {
            let clean = parse_error_info(err).1;
            text(format!("{}{clean}", tr("同步失败：", "Sync failed: ")))
                .text_size(px(12.0))
                .text_color(move || theme().destructive)
        });

    let rules_vec = sub.rules;
    let sub_enabled = sub.enabled;
    let ctrl_rules = ctrl.clone();
    let rules_list = when(
        move || is_expanded(),
        move || {
            let mut rcol = view().pt_1();
            for rule in &rules_vec {
                rcol = rcol.child(render_sub_rule_row(
                    &ctrl_rules,
                    &sub_compat_row,
                    &sub_id,
                    sub_enabled,
                    rule,
                ));
            }
            rcol
        },
    );

    let body = view()
        .gap_2()
        .child(meta_row)
        .child(compat_banner)
        .child(err_line)
        .child(rules_list);

    apple_card_spaced(
        sub.name,
        Some(SharedString::from(subtitle_txt)),
        Some(IconName::Globe),
        None,
        Some(right_controls.into_element()),
        Some(8.0),
        body,
    )
}

fn render_sub_rule_row(
    ctrl: &RuleSubscriptionController,
    sub_compat: &RuleSubscriptionView,
    sub_id: &str,
    sub_enabled: bool,
    rule: &RuleItemView,
) -> View {
    let m = ctrl.clone();
    let sid = sub_id.to_owned();
    let rid = rule.id.clone();
    let m_compat = ctrl.clone();
    let sub_for_badge = sub_compat.clone();
    let incompatible = rule.status != "supported";
    let disabled = !sub_enabled || incompatible;
    let checked = sub_enabled && rule.enabled && !incompatible;
    let compat_lbl = if rule.status == "upgrade_required" {
        t_owned("需升级应用")
    } else {
        SharedString::from(tr("不支持", "Unsupported"))
    };
    let mode_badge = format_mode_label(rule.mode.as_deref());

    view()
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view()
                .flex_row()
                .min_h(px(40.0))
                .items_center()
                .gap_2()
                .px_1()
                .py_1()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            text(rule.name.clone())
                                .min_w(px(0.0))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(text_primary)
                                .number_of_lines(1),
                        )
                        .child(rule_kind_badge(&rule.kind))
                        .child(mode_badge.map(|mlbl| {
                            view()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(move || theme().primary.opacity(0.12))
                                .flex_shrink_0()
                                .child(
                                    text(mlbl)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || theme().primary),
                                )
                        }))
                        .child(incompatible.then(|| {
                            let warn_col = move || {
                                theme().color("warning").unwrap_or_else(|| {
                                    AdaptiveColor::new(rgb(0xB45309), rgb(0xFBBF24))
                                })
                            };
                            button()
                                .flex_shrink_0()
                                .on_press(move || {
                                    m_compat.compat_target.set(Some(sub_for_badge.clone()));
                                })
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(move || warn_col().opacity(0.15))
                                .child(
                                    text(compat_lbl.clone())
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(warn_col),
                                )
                        })),
                )
                .child(rule_item_help_popover(rule))
                .child(apple_switch(
                    false,
                    SharedString::from(rule.name.clone()),
                    checked,
                    disabled,
                    move |next| m.mutate("toggleRule", &sid, &rid, next),
                )),
        )
}

pub(super) fn rule_item_help_popover(rule: &RuleItemView) -> View {
    let incompatible = rule.status != "supported";
    let has_details =
        !rule.description.is_empty() || !rule.summary.is_empty() || rule.compat_reason.is_some();
    if !has_details {
        return view().w_7().h_7().flex_shrink_0();
    }

    let open = signal(false);
    let r_name = rule.name.clone();
    let r_kind = rule.kind.clone();
    let r_mode = format_mode_label(rule.mode.as_deref());
    let r_desc = rule.description.clone();
    let r_summary = rule.summary.clone();
    let r_compat = rule.compat_reason.clone();

    let trig = button()
        .w_7()
        .h_7()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().muted))
        .focus_visible(|s| s.bg(move || theme().muted))
        .style_when(move || open.get(), |s| s.bg(move || theme().muted))
        .accessibility_label(SharedString::from(format!(
            "{}: {}",
            tr("规则说明", "Rule details"),
            r_name
        )))
        .child(icon(IconName::AlertCircle, 15.0, 1.8, move || {
            if incompatible {
                theme()
                    .color("warning")
                    .unwrap_or_else(|| AdaptiveColor::new(rgb(0xB45309), rgb(0xFBBF24)))
            } else {
                theme().muted_foreground
            }
        }));

    view().child(
        popover()
            .open(move || Some(open.get()))
            .on_open_change(move |ev: &PopoverEvent| {
                if let PopoverEvent::OpenChange(next, _) = ev {
                    open.set(*next);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::End)
            .offset(px(6.0))
            .popup_style(|s| {
                s.w(px(320.0))
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_lg()
            })
            .trigger(trig)
            .child(
                view()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(r_name)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_primary),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .flex_shrink_0()
                                    .child(rule_kind_badge_sized(&r_kind, 11.0))
                                    .child(r_mode.map(|mlbl| {
                                        view()
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .bg(move || theme().primary.opacity(0.12))
                                            .child(
                                                text(mlbl)
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(move || theme().primary),
                                            )
                                    })),
                            ),
                    )
                    .child(
                        (!r_desc.is_empty())
                            .then(|| text(r_desc).text_size(px(12.5)).text_color(text_muted)),
                    )
                    .child((!r_summary.is_empty()).then(|| {
                        view()
                            .gap_1()
                            .pt(px(2.0))
                            .child(
                                text(|| SharedString::from(tr("匹配目标", "Matched targets")))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_muted),
                            )
                            .child(
                                view()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded_lg()
                                    .bg(move || theme().muted)
                                    .child(
                                        text(r_summary)
                                            .text_size(px(12.0))
                                            .text_color(text_primary),
                                    ),
                            )
                    }))
                    .child(r_compat.map(|reason| {
                        let warn_col = move || {
                            theme()
                                .color("warning")
                                .unwrap_or_else(|| AdaptiveColor::new(rgb(0xB45309), rgb(0xFBBF24)))
                        };
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded_lg()
                            .border_1()
                            .border_color(move || warn_col().opacity(0.30))
                            .bg(move || warn_col().opacity(0.15))
                            .child(icon(IconName::ShieldAlert, 14.0, 1.8, warn_col))
                            .child(
                                text(reason)
                                    .flex_1()
                                    .text_size(px(12.0))
                                    .text_color(warn_col),
                            )
                    })),
            ),
    )
}

pub(super) fn rule_kind_badge(kind: &str) -> View {
    rule_kind_badge_sized(kind, 10.5)
}

pub(super) fn rule_kind_badge_sized(kind: &str, text_px: f32) -> View {
    let lbl = if kind == "adapter" || kind == "deep_adapter" {
        t_owned("深度适配")
    } else if kind == "app" {
        SharedString::from(tr("应用", "App"))
    } else if kind == "website" || kind == "site" {
        t_owned("网址")
    } else {
        SharedString::from(tr("扩展规则", "Future"))
    };
    view()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .bg(move || theme().muted)
        .flex_shrink_0()
        .child(
            text(lbl)
                .text_size(px(text_px))
                .font_weight(FontWeight::MEDIUM)
                .text_color(text_muted),
        )
}
