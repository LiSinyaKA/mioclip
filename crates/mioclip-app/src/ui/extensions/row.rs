//! Extension row layout, drag-to-reorder handle, and inline expand trigger.

use std::{collections::HashMap, rc::Rc};

use nsh_base::{button, theme};
use nsh_core::{element::TouchClaim, prelude::*};

use crate::{
    backend::{AppBackend, ExtensionItem},
    i18n::{t_owned, tr},
    ui::{
        controls::{apple_switch, button_tooltip, icon_button},
        icon_picker::{IconPickerState, IconPickerTarget},
        icons::{IconName, icon},
        installer::InstallerController,
        surface::text_muted,
    },
};

use super::{DragReorderState, extension_glyph, extension_source_badge};

const DRAG_ROW_STEP_PX: f32 = 52.0;

pub(super) struct RowCtx {
    pub(super) ext: ExtensionItem,
    pub(super) row_idx: usize,
    pub(super) enabled_pos: Option<usize>,
    pub(super) full_idx: usize,
    pub(super) enabled_full_indices: Rc<Vec<usize>>,
    pub(super) sortable: bool,
    pub(super) backend: Rc<dyn AppBackend>,
    pub(super) installer: InstallerController,
    pub(super) picker_state: IconPickerState,
    pub(super) drag_state: DragReorderState,
    pub(super) expanded_id: Signal<Option<String>>,
    pub(super) drafts: Signal<HashMap<String, String>>,
    pub(super) option_error: Signal<Option<String>>,
    pub(super) delete_target: Signal<Option<(String, String)>>,
    pub(super) on_change: crate::ui::ChangeCallback,
}

pub(super) fn render_extension_row(ctx: RowCtx) -> View {
    let ext = ctx.ext;
    let ext_id = ext.id.clone();

    if ext.separator {
        let on_sep_rm = ctx.on_change.clone();
        let id_sep = ext.id.clone();
        return render_row_shell(
            &ext,
            ctx.row_idx,
            ctx.enabled_pos,
            ctx.full_idx,
            &ctx.enabled_full_indices,
            ctx.sortable,
            &ctx.drag_state,
            &ctx.on_change,
            view()
                .flex_row()
                .min_h(px(54.0))
                .items_center()
                .justify_between()
                .px_1()
                .py_2()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            view()
                                .w(px(30.0))
                                .h(px(30.0))
                                .rounded(px(8.0))
                                .items_center()
                                .justify_center()
                                .mr_2()
                                .bg(AdaptiveColor::new(
                                    rgb(0x000000).opacity(0.045),
                                    rgb(0xFFFFFF).opacity(0.09),
                                ))
                                .child(extension_glyph(&ext, ext.enabled, 16.0)),
                        )
                        .child(
                            text(|| t_owned("分隔线"))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        ),
                )
                .child(icon_button(
                    IconName::Trash,
                    t_owned("移除"),
                    false,
                    true,
                    false,
                    move || on_sep_rm("separator", &id_sep, false),
                )),
        );
    }

    let id_expand_check = ext.id.clone();
    let is_expanded: Rc<dyn Fn() -> bool> =
        Rc::new(move || ctx.expanded_id.get().as_deref() == Some(id_expand_check.as_str()));

    let id_toggle = ext.id.clone();
    let on_toggle_ext = ctx.on_change.clone();
    let has_err = ext.error.is_some();
    let ext_checked = ext.enabled;

    let picker_st = ctx.picker_state;
    let picker_tgt = IconPickerTarget {
        id: ext.id.clone(),
        title: ext.name.clone(),
        icon: ext.icon.clone().or_else(|| ext.custom_icon.clone()),
        custom_icon: ext.custom_icon.clone(),
        default_icon: ext.default_icon.clone(),
    };
    let picker_st_btn = ctx.picker_state;
    let picker_tgt_btn = picker_tgt.clone();

    let inst_upd = ctx.installer.clone();
    let id_upd = ext.id.clone();
    let name_upd = ext.name.clone();

    let id_del = ext.id.clone();
    let name_del = ext.name.clone();
    let del_sig = ctx.delete_target;

    let ext_for_expand = ext.clone();
    let expand_sig = ctx.expanded_id;
    let drafts_sig = ctx.drafts;
    let err_sig = ctx.option_error;

    let icon_box_name = ext.name.clone();
    let icon_box = button()
        .accessibility_label(move || {
            Some(SharedString::from(format!(
                "{} {}",
                t_owned("自定义图标"),
                t_owned(&icon_box_name)
            )))
        })
        .tooltip(button_tooltip(t_owned("自定义图标")))
        .on_press(move || picker_st.open(picker_tgt.clone()))
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(8.0))
        .items_center()
        .justify_center()
        .mr_2()
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.06),
            rgb(0xFFFFFF).opacity(0.09),
        ))
        .bg(AdaptiveColor::new(
            rgb(0x000000).opacity(0.045),
            rgb(0xFFFFFF).opacity(0.09),
        ))
        .hover(|s| {
            s.border_color(move || theme().primary.opacity(0.45))
                .bg(move || theme().primary.opacity(0.08))
        })
        .active(|s| s.opacity(0.75))
        .child(extension_glyph(&ext, ext.enabled, 16.0));

    let err_box = view()
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(8.0))
        .items_center()
        .justify_center()
        .mr_2()
        .bg(AdaptiveColor::new(
            rgb(0x000000).opacity(0.045),
            rgb(0xFFFFFF).opacity(0.09),
        ))
        .child(extension_glyph(&ext, ext.enabled, 16.0));

    let subtitle = if let Some(err) = &ext.error {
        text(err.clone())
            .text_size(px(11.5))
            .text_color(move || theme().destructive)
            .number_of_lines(1)
    } else if ext.builtin {
        text(|| t_owned("内置动作"))
            .text_size(px(11.5))
            .text_color(move || theme().muted_foreground)
            .number_of_lines(1)
    } else {
        let ver_prefix = ext
            .version
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(|v| format!("v{} · ", v.trim_start_matches(['v', 'V'])))
            .unwrap_or_default();
        text(format!("{ver_prefix}{}", ext.id))
            .text_size(px(11.5))
            .text_color(move || theme().muted_foreground)
            .number_of_lines(1)
    };

    let title_muted = !ext.enabled && ext.error.is_none();

    let header_row = view()
        .flex_row()
        .min_h(px(54.0))
        .items_center()
        .px_1()
        .py_2()
        .gap_1()
        .child(if has_err {
            err_box.into_element()
        } else {
            icon_box.into_element()
        })
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .min_w(px(0.0))
                        .child(
                            text(t_owned(&ext.name))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || {
                                    if title_muted {
                                        theme().foreground.opacity(0.75)
                                    } else {
                                        theme().foreground
                                    }
                                })
                                .number_of_lines(1),
                        )
                        .child(extension_source_badge(&ext)),
                )
                .child(subtitle),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child((!has_err && ext.online).then(|| {
                    icon_button(
                        IconName::Download,
                        SharedString::from(tr("检查更新", "Check for updates")),
                        false,
                        false,
                        false,
                        move || inst_upd.update_one(id_upd.clone(), name_upd.clone()),
                    )
                }))
                .child((!has_err).then(|| {
                    icon_button(
                        IconName::Palette,
                        t_owned("更换图标"),
                        false,
                        false,
                        false,
                        move || picker_st_btn.open(picker_tgt_btn.clone()),
                    )
                    .test_id(&format!("icon-btn-{}", ext.id))
                }))
                .child((!has_err).then(|| {
                    let is_exp_lbl = is_expanded.clone();
                    let is_exp_act = is_expanded.clone();
                    icon_button(
                        if ext.fields.is_empty() {
                            IconName::Info
                        } else {
                            IconName::Sliders
                        },
                        move || {
                            if is_exp_lbl() {
                                t_owned("收起")
                            } else {
                                t_owned("说明与设置")
                            }
                        },
                        move || is_exp_act(),
                        false,
                        false,
                        move || {
                            err_sig.set(None);
                            let same = expand_sig.get_untracked().as_deref()
                                == Some(ext_for_expand.id.as_str());
                            if !same && !drafts_sig.get_untracked().is_empty() {
                                return;
                            }
                            if same {
                                expand_sig.set(None);
                            } else {
                                expand_sig.set(Some(ext_for_expand.id.clone()));
                            }
                            drafts_sig.set(HashMap::new());
                        },
                    )
                    .test_id(&format!("expand-{}", ext.id))
                }))
                .child((!ext.builtin).then(|| {
                    icon_button(
                        IconName::Trash,
                        t_owned("删除扩展"),
                        false,
                        true,
                        false,
                        move || del_sig.set(Some((id_del.clone(), name_del.clone()))),
                    )
                    .test_id(&format!("delete-{}", ext.id))
                }))
                .child((!has_err).then(|| {
                    apple_switch(false, t_owned(&ext.name), ext_checked, false, move |next| {
                        on_toggle_ext("extension", &id_toggle, next)
                    })
                })),
        );

    let ext_panel = ext.clone();
    let backend_opt = ctx.backend.clone();
    let inst_opt = ctx.installer.clone();
    let on_save_opt = ctx.on_change.clone();

    let id_panel_check = ext_id.clone();
    let is_panel_open = move || ctx.expanded_id.get().as_deref() == Some(id_panel_check.as_str());
    let panel_indent_px = if ctx.sortable { 18.0 } else { 38.0 };

    let content = view().child(header_row).child(when(is_panel_open, move || {
        view().ml(px(panel_indent_px)).pr_3().pb_4().gap_3().child(
            super::options::render_options_panel(
                ext_panel.clone(),
                backend_opt.clone(),
                inst_opt.clone(),
                ctx.picker_state,
                ctx.expanded_id,
                ctx.drafts,
                ctx.option_error,
                on_save_opt.clone(),
            ),
        )
    }));

    render_row_shell(
        &ext,
        ctx.row_idx,
        ctx.enabled_pos,
        ctx.full_idx,
        &ctx.enabled_full_indices,
        ctx.sortable,
        &ctx.drag_state,
        &ctx.on_change,
        content,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_row_shell(
    ext: &ExtensionItem,
    row_idx: usize,
    enabled_pos: Option<usize>,
    full_idx: usize,
    enabled_full_indices: &Rc<Vec<usize>>,
    sortable: bool,
    drag: &DragReorderState,
    on_change: &crate::ui::ChangeCallback,
    body: impl IntoElement,
) -> View {
    let ext_id = ext.id.clone();
    let id_for_border = ext.id.clone();
    let drag_border = drag.clone();
    let indent_px = if sortable { 46.0 } else { 38.0 };

    let mut inner_row = view().flex_row().items_start().style_with(move |s| {
        let is_dragging = drag_border.dragging_id.get().as_deref() == Some(id_for_border.as_str());
        let is_hover = enabled_pos.is_some()
            && drag_border.hover_enabled_idx.get() == enabled_pos
            && drag_border.dragging_id.get().is_some();
        if is_dragging || is_hover {
            s.rounded(px(8.0)).bg(move || theme().card).shadow_md()
        } else {
            s
        }
    });

    if let Some(en_pos) = enabled_pos
        && sortable
    {
        let drag_g = drag.clone();
        let drag_m = drag.clone();
        let drag_r = drag.clone();
        let drag_t = drag.clone();
        let id_g = ext_id.clone();
        let id_r = ext_id.clone();
        let indices_m = enabled_full_indices.clone();
        let indices_r = enabled_full_indices.clone();
        let on_reorder = on_change.clone();

        let grip = view()
            .test_id(&format!("grip-{ext_id}"))
            .accessible(true)
            .label(move || t_owned("拖动调整工具条顺序"))
            .w_7()
            .h_9()
            .mt(px(9.0))
            .items_center()
            .justify_center()
            .rounded_md()
            .hover(|s| s.bg(move || theme().muted))
            .claim_touches(TouchClaim::on_start())
            .on_responder_grant(move |_: &ResponderEvent| {
                drag_g.dragging_id.set(Some(id_g.clone()));
                drag_g.hover_enabled_idx.set(Some(en_pos));
            })
            .on_responder_move(move |ev: &ResponderEvent| {
                let steps = (ev.gesture.delta.y.0 / DRAG_ROW_STEP_PX).round() as isize;
                let max_idx = indices_m.len().saturating_sub(1) as isize;
                let target = (en_pos as isize + steps).clamp(0, max_idx) as usize;
                if drag_m.hover_enabled_idx.get_untracked() != Some(target) {
                    drag_m.hover_enabled_idx.set(Some(target));
                }
            })
            .on_responder_release(move |ev: &ResponderEvent| {
                let steps = (ev.gesture.delta.y.0 / DRAG_ROW_STEP_PX).round() as isize;
                let max_idx = indices_r.len().saturating_sub(1) as isize;
                let target_en = (en_pos as isize + steps).clamp(0, max_idx) as usize;
                drag_r.dragging_id.set(None);
                drag_r.hover_enabled_idx.set(None);
                if target_en != en_pos {
                    let target_full = indices_r.get(target_en).copied().unwrap_or(full_idx);
                    if let Ok(payload) = serde_json::to_string(&(id_r.clone(), target_full)) {
                        on_reorder("reorder", &payload, true);
                    }
                }
            })
            .on_responder_terminate(move |_: &ResponderEvent| {
                drag_t.dragging_id.set(None);
                drag_t.hover_enabled_idx.set(None);
            })
            .child(icon(IconName::Grip, 17.0, 1.8, text_muted));
        inner_row = inner_row.child(grip);
    }

    inner_row = inner_row.child(view().flex_1().min_w(px(0.0)).child(body));

    view()
        .child((row_idx > 0).then(|| {
            view()
                .ml(px(indent_px))
                .h(px(1.0))
                .bg(move || theme().border)
        }))
        .child(inner_row)
}
