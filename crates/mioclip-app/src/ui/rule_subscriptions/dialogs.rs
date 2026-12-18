//! Modal dialogs for rule subscription add URL, rule preview, URL edit, compatibility, and delete.

use nsh_base::{button, theme};
use nsh_core::{element::input, prelude::*};

use crate::{
    i18n::{t_owned, tr},
    ui::{
        controls::{choice, modal_dialog},
        icons::{IconName, icon},
        surface::{style_input_surface, text_muted, text_primary},
    },
};

use super::{
    RuleSubscriptionController,
    card::{rule_item_help_popover, rule_kind_badge_sized},
    parse_error_info,
};

fn warning_color() -> AdaptiveColor {
    theme()
        .color("warning")
        .unwrap_or_else(|| AdaptiveColor::new(rgb(0xB45309), rgb(0xFBBF24)))
}

impl RuleSubscriptionController {
    pub(super) fn add_url_dialog(&self) -> impl IntoElement {
        let m_open = self.clone();
        let m_close = self.clone();
        let m_body = self.clone();
        modal_dialog(
            move || m_open.add_open.get(),
            move || {
                if !m_close.busy.get_untracked() {
                    m_close.add_open.set(false);
                }
            },
            move || {
                let m = m_body.clone();
                let m_sub = m_body.clone();
                let m_can = m_body.clone();
                let m_err = m_body.clone();
                let m_lbl = m_body.clone();
                let m_submit = m_body.clone();
                view()
                    .w(px(450.0))
                    .max_w(relative(0.92))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_xl()
                    .p_5()
                    .gap_3()
                    .child(
                        text(|| SharedString::from(tr("从链接订阅规则集", "Subscribe via URL")))
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_primary),
                    )
                    .child(
                        text(|| {
                            SharedString::from(tr(
                                "输入 https:// 规则清单直链或 mioclip://subscribe-rules 链接。",
                                "Enter an https:// rules JSON URL or mioclip://subscribe-rules link.",
                            ))
                        })
                        .text_size(px(12.5))
                        .text_color(text_muted),
                    )
                    .child(
                        style_input_surface(input())
                            .test_id("sub-url-input")
                            .h_9()
                            .px_3()
                            .rounded_lg()
                            .text_size(px(13.0))
                            .text_color(text_primary)
                            .placeholder_color(Hsla::from(rgb(0x8E8E93)))
                            .placeholder("https://raw.githubusercontent.com/.../rules.json")
                            .label(move || SharedString::from(tr("订阅链接", "Subscription URL")))
                            .value(move || m.add_url.get())
                            .on_change(move |v: &str| {
                                m.add_url.set(v.to_owned());
                                m.add_error.set(None);
                            })
                            .on_submit(move |_: &str| m_sub.submit_add_url()),
                    )
                    .child(when(
                        move || m_err.add_error.get().is_some(),
                        move || {
                            let m_t = m_err.clone();
                            let m_u = m_err.clone();
                            let m_ua = m_err.clone();
                            view()
                                .gap_2()
                                .p_3()
                                .rounded_lg()
                                .bg(move || warning_color().opacity(0.10))
                                .border_1()
                                .border_color(move || warning_color().opacity(0.30))
                                .child(
                                    text(move || {
                                        SharedString::from(
                                            m_t.add_error
                                                .get()
                                                .map(|s| parse_error_info(&s).1)
                                                .unwrap_or_default(),
                                        )
                                    })
                                    .text_size(px(12.0))
                                    .text_color(move || theme().destructive),
                                )
                                .child(when(
                                    move || {
                                        m_u.add_error.get().is_some_and(|s| {
                                            parse_error_info(&s).0.as_deref()
                                                == Some("UPGRADE_REQUIRED")
                                        })
                                    },
                                    move || {
                                        let m = m_ua.clone();
                                        view().flex_row().justify_end().child(choice(
                                            None,
                                            || t_owned("检查应用更新"),
                                            true,
                                            false,
                                            move || {
                                                m.add_open.set(false);
                                                (m.on_open_about)();
                                            },
                                        ))
                                    },
                                ))
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(choice(
                                None,
                                || t_owned("取消"),
                                false,
                                false,
                                move || m_can.add_open.set(false),
                            ))
                            .child(choice(
                                None,
                                move || {
                                    if m_lbl.busy.get() {
                                        SharedString::from(tr("正在解析…", "Checking…"))
                                    } else {
                                        SharedString::from(tr("下一步", "Inspect"))
                                    }
                                },
                                true,
                                false,
                                move || m_submit.submit_add_url(),
                            )),
                    )
            },
        )
    }

    pub(super) fn preview_dialog(&self) -> impl IntoElement {
        let m_open = self.clone();
        let m_close = self.clone();
        let m_body = self.clone();
        modal_dialog(
            move || m_open.preview.get().is_some(),
            move || m_close.confirm_preview(false),
            move || {
                let Some(prev) = m_body.preview.get() else {
                    return view().into_element();
                };
                let sub = &prev.subscription;
                let mut rows = view().gap(px(6.0));
                for rule in &sub.rules {
                    let supported = rule.status == "supported";
                    let rid_toggle = rule.id.clone();
                    let sel_sig = m_body.preview_selected;
                    let checked_style = {
                        let r = rule.id.clone();
                        move || supported && sel_sig.get().contains(&r)
                    };
                    let checked_icon = {
                        let r = rule.id.clone();
                        move || supported && sel_sig.get().contains(&r)
                    };
                    let mut row_card = view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded_lg()
                        .border_1();
                    row_card = if supported {
                        row_card
                            .border_color(move || theme().border)
                            .hover(|s| s.bg(move || theme().muted.opacity(0.6)))
                    } else {
                        row_card
                            .border_color(move || warning_color().opacity(0.30))
                            .bg(move || warning_color().opacity(0.10))
                            .opacity(0.75)
                    };

                    rows = rows.child(
                        row_card
                            .child(
                                button()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .disabled(!supported)
                                    .on_press(move || {
                                        if !supported {
                                            return;
                                        }
                                        sel_sig.update(|set| {
                                            if set.contains(&rid_toggle) {
                                                set.remove(&rid_toggle);
                                            } else {
                                                set.insert(rid_toggle.clone());
                                            }
                                        });
                                    })
                                    .child(
                                        view()
                                            .w_4()
                                            .h_4()
                                            .flex_shrink_0()
                                            .rounded(px(4.0))
                                            .border_1()
                                            .items_center()
                                            .justify_center()
                                            .style_with(move |s| {
                                                if checked_style() {
                                                    s.bg(move || theme().primary)
                                                        .border_color(move || theme().primary)
                                                } else {
                                                    s.bg(move || theme().background)
                                                        .border_color(move || theme().border)
                                                }
                                            })
                                            .child(when(checked_icon, || {
                                                icon(IconName::Check, 11.0, 1.8, move || {
                                                    theme().primary_foreground
                                                })
                                            })),
                                    )
                                    .child(
                                        text(t_owned(&rule.name))
                                            .min_w(px(0.0))
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(text_primary)
                                            .number_of_lines(1),
                                    )
                                    .child(rule_kind_badge_sized(&rule.kind, 10.0)),
                            )
                            .child(rule_item_help_popover(rule)),
                    );
                }

                let m_no = m_body.clone();
                let m_yes = m_body.clone();
                let m_upd = m_body.clone();
                let ver_text = if prev.existing
                    && let Some(prev_v) = prev.previous_version.as_deref().filter(|p| !p.is_empty())
                {
                    format!("v{prev_v} → v{}", sub.version)
                } else {
                    format!("v{}", sub.version)
                };
                let desc_text = if !sub.description.is_empty() {
                    sub.description.clone()
                } else if let Some(u) = &sub.url {
                    u.clone()
                } else {
                    tr("本地规则文件", "Local rule file").to_owned()
                };
                let incomp_count = sub.incompatible_count;
                let is_existing = prev.existing;

                view()
                    .w(px(490.0))
                    .max_w(relative(0.92))
                    .max_h(relative(0.85))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_xl()
                    .p_5()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(sub.name.clone())
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_primary)
                                    .number_of_lines(1),
                            )
                            .child(
                                text(ver_text)
                                    .flex_shrink_0()
                                    .text_size(px(12.0))
                                    .text_color(text_muted),
                            ),
                    )
                    .child(
                        text(desc_text)
                            .text_size(px(12.5))
                            .text_color(text_muted),
                    )
                    .child((incomp_count > 0).then(|| {
                        let m_u = m_upd.clone();
                        let banner_msg = if crate::i18n::english() {
                            format!(
                                "{incomp_count} rule(s) require a newer MioClip; other rules can be installed normally."
                            )
                        } else {
                            format!(
                                "有 {incomp_count} 条规则需要更新 MioClip 后才可启用，其余规则可正常安装。"
                            )
                        };
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .p(px(10.0))
                            .rounded_lg()
                            .bg(move || warning_color().opacity(0.15))
                            .border_1()
                            .border_color(move || warning_color().opacity(0.30))
                            .child(
                                text(banner_msg)
                                    .flex_1()
                                    .text_size(px(12.0))
                                    .text_color(warning_color),
                            )
                            .child(choice(
                                None,
                                || t_owned("检查应用更新"),
                                false,
                                false,
                                move || {
                                    m_u.confirm_preview(false);
                                    (m_u.on_open_about)();
                                },
                            ))
                    }))
                    .child(scroll().max_h(px(260.0)).child(rows))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(choice(
                                None,
                                || t_owned("取消"),
                                false,
                                false,
                                move || m_no.confirm_preview(false),
                            ))
                            .child(choice(
                                None,
                                move || {
                                    if is_existing {
                                        SharedString::from(tr("确认更新订阅", "Update subscription"))
                                    } else {
                                        SharedString::from(tr("确认订阅", "Subscribe"))
                                    }
                                },
                                true,
                                false,
                                move || m_yes.confirm_preview(true),
                            )),
                    )
                    .into_element()
            },
        )
    }

    pub(super) fn edit_url_dialog(&self) -> impl IntoElement {
        let m_open = self.clone();
        let m_close = self.clone();
        let m_body = self.clone();
        modal_dialog(
            move || m_open.edit_target.get().is_some(),
            move || {
                if !m_close.edit_busy.get_untracked() {
                    m_close.edit_target.set(None);
                    m_close.edit_error.set(None);
                }
            },
            move || {
                let Some((sub_id, _sub_name, cur_url)) = m_body.edit_target.get() else {
                    return view().into_element();
                };
                let draft = signal(cur_url);
                let m_cancel = m_body.clone();
                let m_submit = m_body.clone();
                let m_save = m_body.clone();
                let m_busy_lbl = m_body.clone();
                let m_err_clr = m_body.clone();
                let m_err_vis = m_body.clone();
                let id_submit = sub_id.clone();
                let id_save = sub_id;

                view()
                    .w(px(450.0))
                    .max_w(relative(0.92))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_xl()
                    .p_5()
                    .gap_3()
                    .child(
                        text(|| SharedString::from(tr("修改订阅地址", "Edit subscription URL")))
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_primary),
                    )
                    .child(
                        style_input_surface(input())
                            .h_9()
                            .px_3()
                            .rounded_lg()
                            .text_size(px(13.0))
                            .text_color(text_primary)
                            .label(move || SharedString::from(tr("订阅地址", "Subscription URL")))
                            .value(move || draft.get())
                            .on_change(move |v: &str| {
                                draft.set(v.to_owned());
                                m_err_clr.edit_error.set(None);
                            })
                            .on_submit(move |v: &str| {
                                m_submit.submit_edit_url(id_submit.clone(), v.to_owned());
                            }),
                    )
                    .child(when(
                        move || m_err_vis.edit_error.get().is_some(),
                        move || {
                            let m_t = m_err_vis.clone();
                            let m_u = m_err_vis.clone();
                            let m_ua = m_err_vis.clone();
                            view()
                                .gap_2()
                                .child(
                                    text(move || {
                                        SharedString::from(
                                            m_t.edit_error
                                                .get()
                                                .map(|s| parse_error_info(&s).1)
                                                .unwrap_or_default(),
                                        )
                                    })
                                    .text_size(px(12.0))
                                    .text_color(move || theme().destructive),
                                )
                                .child(when(
                                    move || {
                                        m_u.edit_error.get().is_some_and(|s| {
                                            parse_error_info(&s).0.as_deref()
                                                == Some("UPGRADE_REQUIRED")
                                        })
                                    },
                                    move || {
                                        let m = m_ua.clone();
                                        view().flex_row().justify_end().child(choice(
                                            None,
                                            || t_owned("检查应用更新"),
                                            true,
                                            false,
                                            move || {
                                                m.edit_target.set(None);
                                                m.edit_error.set(None);
                                                (m.on_open_about)();
                                            },
                                        ))
                                    },
                                ))
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(choice(
                                None,
                                || t_owned("取消"),
                                false,
                                false,
                                move || {
                                    m_cancel.edit_target.set(None);
                                    m_cancel.edit_error.set(None);
                                },
                            ))
                            .child(choice(
                                None,
                                move || {
                                    if m_busy_lbl.edit_busy.get() {
                                        SharedString::from(tr("保存中…", "Saving…"))
                                    } else {
                                        SharedString::from(tr("保存并同步", "Save & sync"))
                                    }
                                },
                                true,
                                false,
                                move || {
                                    m_save.submit_edit_url(id_save.clone(), draft.get_untracked());
                                },
                            )),
                    )
                    .into_element()
            },
        )
    }

    pub(super) fn compat_dialog(&self) -> impl IntoElement {
        let m_open = self.clone();
        let m_close = self.clone();
        let m_body = self.clone();
        modal_dialog(
            move || m_open.compat_target.get().is_some(),
            move || m_close.compat_target.set(None),
            move || {
                let Some(sub) = m_body.compat_target.get() else {
                    return view().into_element();
                };
                let mut rows = view().gap(px(6.0));
                for r in sub.rules.iter().filter(|r| r.status != "supported") {
                    rows = rows.child(
                        view()
                            .p(px(10.0))
                            .rounded_lg()
                            .bg(move || warning_color().opacity(0.10))
                            .border_1()
                            .border_color(move || warning_color().opacity(0.25))
                            .gap(px(2.0))
                            .child(
                                text(format!("{} ({})", t_owned(&r.name), r.id))
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_primary),
                            )
                            .child(
                                text(r.compat_reason.clone().unwrap_or_else(|| {
                                    tr("需升级应用版本", "Requires newer MioClip").to_owned()
                                }))
                                .text_size(px(11.5))
                                .text_color(warning_color),
                            ),
                    );
                }

                let m_close_btn = m_body.clone();
                let m_upd = m_body.clone();
                let desc_txt = if sub.last_error_code.as_deref() == Some("UPGRADE_REQUIRED")
                    && let Some(err) = sub.last_error.as_deref().filter(|s| !s.is_empty())
                {
                    parse_error_info(err).1
                } else {
                    tr(
                        "此订阅包含使用新版本规则能力的条目。升级 MioClip 前，其余已兼容规则仍可继续使用。",
                        "This subscription includes rules targeting a newer MioClip release. Compatible rules continue working normally.",
                    )
                    .to_owned()
                };

                view()
                    .w(px(460.0))
                    .max_w(relative(0.92))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_xl()
                    .p_5()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(IconName::ShieldAlert, 20.0, 1.8, warning_color))
                            .child(
                                text(|| {
                                    SharedString::from(tr(
                                        "需要升级 MioClip",
                                        "MioClip update required",
                                    ))
                                })
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(text_primary),
                            ),
                    )
                    .child(text(desc_txt).text_size(px(12.5)).text_color(text_muted))
                    .child(scroll().max_h(px(220.0)).child(rows))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(choice(
                                None,
                                || SharedString::from(tr("稍后再说", "Later")),
                                false,
                                false,
                                move || m_close_btn.compat_target.set(None),
                            ))
                            .child(choice(
                                None,
                                || t_owned("检查应用更新"),
                                true,
                                false,
                                move || {
                                    m_upd.compat_target.set(None);
                                    (m_upd.on_open_about)();
                                },
                            )),
                    )
                    .into_element()
            },
        )
    }

    pub(super) fn delete_dialog(&self) -> impl IntoElement {
        let m_open = self.clone();
        let m_close = self.clone();
        let m_body = self.clone();
        modal_dialog(
            move || m_open.delete_target.get().is_some(),
            move || m_close.delete_target.set(None),
            move || {
                let Some((sub_id, sub_name)) = m_body.delete_target.get() else {
                    return view().into_element();
                };
                let m_no = m_body.clone();
                let m_yes = m_body.clone();
                let id_del = sub_id;

                view()
                    .w(px(410.0))
                    .max_w(relative(0.90))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_xl()
                    .p_5()
                    .gap_3()
                    .child(
                        text(if crate::i18n::english() {
                            format!("Remove \"{sub_name}\"?")
                        } else {
                            format!("移除订阅 \"{sub_name}\"？")
                        })
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_primary),
                    )
                    .child(
                        text(|| {
                            SharedString::from(tr(
                                "移除后将停用该订阅包含的所有规则，您可以随时重新添加。",
                                "All rules in this subscription will stop applying until subscribed again.",
                            ))
                        })
                        .text_size(px(12.5))
                        .text_color(text_muted),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(choice(
                                None,
                                || t_owned("取消"),
                                false,
                                false,
                                move || m_no.delete_target.set(None),
                            ))
                            .child(choice(
                                None,
                                || t_owned("移除"),
                                true,
                                false,
                                move || {
                                    m_yes.delete_target.set(None);
                                    m_yes.mutate("remove", &id_del, "", false);
                                },
                            )),
                    )
                    .into_element()
            },
        )
    }
}
