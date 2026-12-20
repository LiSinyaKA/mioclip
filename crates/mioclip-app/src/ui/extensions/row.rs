//! Compact PopClip-style tree row layout with 3-zone drag-and-drop reordering and nesting.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use nsh_base::{button, theme};
use nsh_core::{
    element::{ClaimRequest, TouchClaim},
    prelude::*,
};

use crate::{
    backend::ExtensionItem,
    i18n::{t_owned, tr},
    ui::{
        controls::{apple_switch, button_tooltip, icon_button},
        icon_picker::{IconPickerState, IconPickerTarget},
        icons::{IconName, icon},
        installer::format_bilingual_error,
        surface::text_muted,
    },
};

use super::{DragTreeState, TreeDropTarget, TreeRow, extension_glyph};

pub(super) const DRAG_ROW_STEP_PX: f32 = 32.0;
const INDENT_STEP_PX: f32 = 20.0;
const MAX_FOLDER_DEPTH: usize = 4;

pub(super) struct RowCtx {
    pub(super) row: TreeRow,
    pub(super) all_rows: Rc<Vec<TreeRow>>,
    pub(super) all_extensions: Rc<Vec<ExtensionItem>>,
    pub(super) row_idx: usize,
    pub(super) searchable_flat: bool,
    pub(super) draggable: bool,
    pub(super) picker_state: IconPickerState,
    pub(super) drag_state: DragTreeState,
    pub(super) collapsed_folders: Signal<HashSet<String>>,
    pub(super) selected_id: Signal<Option<String>>,
    pub(super) reveal_id: Signal<Option<String>>,
    pub(super) settings_modal_id: Signal<Option<String>>,
    pub(super) drafts: Signal<HashMap<String, String>>,
    pub(super) option_error: Signal<Option<String>>,
    pub(super) delete_target: Signal<Option<(String, String)>>,
    pub(super) on_change: crate::ui::ChangeCallback,
}

fn is_descendant_of(all: &[ExtensionItem], ancestor_id: &str, candidate_id: &str) -> bool {
    if ancestor_id == candidate_id {
        return true;
    }
    let mut cur = candidate_id;
    let mut seen = HashSet::new();
    while seen.insert(cur) {
        let Some(item) = all.iter().find(|e| e.id == cur) else {
            return false;
        };
        let Some(parent) = item.parent_folder.as_deref() else {
            return false;
        };
        if parent == ancestor_id {
            return true;
        }
        cur = parent;
    }
    false
}

fn folder_subtree_height(all: &[ExtensionItem], id: &str) -> usize {
    fn inner(all: &[ExtensionItem], id: &str, seen: &mut HashSet<String>) -> usize {
        let Some(item) = all.iter().find(|e| e.id == id && e.folder) else {
            return 0;
        };
        if !seen.insert(id.to_owned()) {
            return 0;
        }
        let mut h = 0usize;
        for cid in &item.folder_items {
            if all.iter().any(|e| e.id == *cid && e.folder) {
                h = h.max(1 + inner(all, cid, seen));
            }
        }
        seen.remove(id);
        h
    }
    let mut seen = HashSet::new();
    inner(all, id, &mut seen)
}

fn compute_drop_target(
    dragging_id: &str,
    dragging_is_folder: bool,
    start_row_idx: usize,
    delta_y: f32,
    rows: &[TreeRow],
    all: &[ExtensionItem],
) -> Option<TreeDropTarget> {
    if rows.is_empty() {
        return None;
    }
    let pos_f = (start_row_idx as f32 + delta_y / DRAG_ROW_STEP_PX).max(0.0);
    let target_idx = (pos_f.floor() as usize).min(rows.len() - 1);
    let frac = (pos_f - pos_f.floor()).clamp(0.0, 1.0);
    let target = &rows[target_idx];

    if target.item.id == dragging_id {
        return None;
    }
    if dragging_is_folder && is_descendant_of(all, dragging_id, &target.item.id) {
        return None;
    }

    if target.item.folder && frac > 0.25 && frac < 0.75 {
        let can_nest = !dragging_is_folder
            || target.depth + 1 + folder_subtree_height(all, dragging_id) < MAX_FOLDER_DEPTH;
        if can_nest {
            return Some(TreeDropTarget::Into(target.item.id.clone()));
        }
    }

    let parent_depth = target.depth;
    if dragging_is_folder && parent_depth + folder_subtree_height(all, dragging_id) >= MAX_FOLDER_DEPTH {
        return None;
    }

    if frac < 0.5 {
        Some(TreeDropTarget::Before(target_idx))
    } else {
        Some(TreeDropTarget::After(target_idx))
    }
}

fn sibling_move_payload(
    dragging_id: &str,
    target: &TreeDropTarget,
    rows: &[TreeRow],
    all: &[ExtensionItem],
) -> Option<(Option<String>, usize)> {
    match target {
        TreeDropTarget::Into(fid) => Some((Some(fid.clone()), 0)),
        TreeDropTarget::Before(idx) | TreeDropTarget::After(idx) => {
            let row = rows.get(*idx)?;
            let parent_id = row.item.parent_folder.clone();
            let siblings: Vec<&str> = match parent_id.as_deref() {
                Some(pid) => all
                    .iter()
                    .find(|e| e.id == pid)
                    .map(|p| p.folder_items.iter().map(String::as_str).collect())
                    .unwrap_or_default(),
                None => all
                    .iter()
                    .filter(|e| e.parent_folder.is_none())
                    .map(|e| e.id.as_str())
                    .collect(),
            };
            let pos = siblings.iter().position(|s| *s == row.item.id)?;
            let insert_raw = if matches!(target, TreeDropTarget::After(_)) {
                pos + 1
            } else {
                pos
            };
            let self_pos = siblings.iter().position(|s| *s == dragging_id);
            let adjusted = match self_pos {
                Some(sp) if sp < insert_raw => insert_raw.saturating_sub(1),
                _ => insert_raw,
            };
            Some((parent_id, adjusted))
        }
    }
}

pub(super) fn render_extension_row(ctx: RowCtx) -> View {
    let ext = ctx.row.item.clone();
    let ext_id = ext.id.clone();
    let depth = if ctx.searchable_flat {
        0
    } else {
        ctx.row.depth
    };
    let is_folder = ext.folder;
    let is_sep = ext.separator;
    let is_collapsed = ctx.row.collapsed;
    let indent_px = depth as f32 * INDENT_STEP_PX;

    let row_idx = ctx.row_idx;
    let drag_state_bg = ctx.drag_state.clone();
    let drag_line_top = ctx.drag_state.clone();
    let drag_line_bot = ctx.drag_state.clone();
    let id_for_sel = ext_id.clone();
    let id_for_modal_hl = ext_id.clone();
    let id_for_drop = ext_id.clone();
    let id_for_drag = ext_id.clone();
    let sel_sig = ctx.selected_id;
    let modal_sig = ctx.settings_modal_id;

    let on_change = ctx.on_change.clone();

    let drag_g = ctx.drag_state.clone();
    let drag_m = ctx.drag_state.clone();
    let drag_r = ctx.drag_state.clone();
    let drag_t = ctx.drag_state.clone();
    let id_g = ext_id.clone();
    let id_m = ext_id.clone();
    let id_r = ext_id.clone();
    let rows_m = ctx.all_rows.clone();
    let rows_r = ctx.all_rows.clone();
    let all_m = ctx.all_extensions.clone();
    let all_r = ctx.all_extensions.clone();
    let collapsed_r = ctx.collapsed_folders;
    let on_move = on_change.clone();

    let should_reveal = ctx.reveal_id.get_untracked().as_deref() == Some(ext_id.as_str());
    let row_ref = should_reveal.then(element_ref);
    if should_reveal {
        ctx.reveal_id.set(None);
        if let Some(rr) = row_ref.clone() {
            spawn(async move {
                timer(Duration::from_millis(20)).await;
                rr.reveal(
                    RevealOptions::default()
                        .vertical(ScrollAlignment::Nearest)
                        .animated(true),
                );
            });
        }
    }

    let mut inner = view()
        .test_id(&format!("row-{ext_id}"))
        .flex_row()
        .items_center()
        .w_full()
        .min_w(px(0.0))
        .h(px(if is_sep { 26.0 } else { 32.0 }))
        .pl(px(8.0 + indent_px))
        .pr(px(8.0))
        .gap(px(4.0))
        .rounded(px(6.0))
        .hover(|h| {
            h.bg(AdaptiveColor::new(
                rgb(0x000000).opacity(0.04),
                rgb(0xFFFFFF).opacity(0.06),
            ))
        })
        .style_with(move |s| {
            let is_dragging =
                drag_state_bg.dragging_id.get().as_deref() == Some(id_for_drag.as_str());
            let is_into = matches!(
                drag_state_bg.drop_target.get().as_ref(),
                Some(TreeDropTarget::Into(fid)) if fid == &id_for_drop
            );
            let is_selected = sel_sig.get().as_deref() == Some(id_for_sel.as_str())
                || modal_sig.get().as_deref() == Some(id_for_modal_hl.as_str());
            let s = if is_dragging { s.opacity(0.45) } else { s };
            if is_into {
                s.border_1()
                    .border_color(move || theme().primary)
                    .bg(move || theme().primary.opacity(0.14))
            } else if is_selected {
                s.bg(move || theme().primary.opacity(0.16))
            } else {
                s
            }
        });

    if let Some(ref rr) = row_ref {
        inner = inner.element_ref(rr);
    }

    if ctx.draggable {
        inner = inner
            .claim_touches(
                TouchClaim::on_move()
                    .capture()
                    .ask(|req: &ClaimRequest| {
                        if req.event.gesture.delta.y.0.abs() > 5.0
                            || req.event.gesture.delta.x.0.abs() > 5.0
                        {
                            req.claim();
                        }
                    }),
            )
            .on_responder_grant(move |_: &ResponderEvent| {
                drag_g.dragging_id.set(Some(id_g.clone()));
                drag_g.drop_target.set(None);
            })
            .on_responder_move(move |ev: &ResponderEvent| {
                let next = compute_drop_target(
                    &id_m,
                    is_folder,
                    row_idx,
                    ev.gesture.delta.y.0,
                    &rows_m,
                    &all_m,
                );
                if drag_m.drop_target.get_untracked() != next {
                    drag_m.drop_target.set(next);
                }
            })
            .on_responder_release(move |_: &ResponderEvent| {
                let target = drag_r.drop_target.get_untracked();
                drag_r.dragging_id.set(None);
                drag_r.drop_target.set(None);
                if let Some(tgt) = target
                    && let Some((parent_id, index)) =
                        sibling_move_payload(&id_r, &tgt, &rows_r, &all_r)
                {
                    if let TreeDropTarget::Into(ref fid) = tgt {
                        collapsed_r.update(|set| {
                            set.remove(fid);
                        });
                    }
                    let payload = serde_json::json!({
                        "id": id_r,
                        "parentId": parent_id,
                        "index": index,
                    });
                    on_move("treeMove", &payload.to_string(), true);
                }
            })
            .on_responder_terminate(move |_: &ResponderEvent| {
                drag_t.dragging_id.set(None);
                drag_t.drop_target.set(None);
            });
    }

    if is_sep {
        let id_sep = ext.id.clone();
        let id_sep_sel = ext.id.clone();
        let sel_sep_sig = ctx.selected_id;
        let on_sep_rm = on_change.clone();
        inner = inner
            .child(
                view()
                    .w(px(18.0))
                    .flex_shrink_0(),
            )
            .child(
                button()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(22.0))
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .bg(rgb(0x000000).opacity(0.0))
                    .on_press(move || sel_sep_sig.set(Some(id_sep_sel.clone())))
                    .child(
                        view()
                            .flex_1()
                            .h(px(1.0))
                            .bg(move || theme().border),
                    )
                    .child(
                        text(|| t_owned("分隔线"))
                            .text_size(px(10.5))
                            .text_color(text_muted),
                    )
                    .child(
                        view()
                            .flex_1()
                            .h(px(1.0))
                            .bg(move || theme().border),
                    ),
            )
            .child(
                icon_button(
                    IconName::Trash,
                    t_owned("移除"),
                    false,
                    true,
                    false,
                    move || on_sep_rm("separator", &id_sep, false),
                )
                .w(px(22.0))
                .h(px(22.0)),
            );
    } else {
        // Disclosure chevron gutter (only non-empty folders show chevron; empty folders and leaves reserve blank space).
        let has_children = !ext.folder_items.is_empty();
        let chevron_slot: AnyElement = if is_folder && !ctx.searchable_flat && has_children {
            let fid_c = ext.id.clone();
            let collapsed_sig = ctx.collapsed_folders;
            let chevron_icon = if is_collapsed {
                IconName::ChevronRight
            } else {
                IconName::ChevronDown
            };
            button()
                .test_id(&format!("toggle-folder-{}", ext.id))
                .accessibility_label(move || {
                    Some(SharedString::from(if is_collapsed {
                        tr("展开文件夹", "Expand folder")
                    } else {
                        tr("折叠文件夹", "Collapse folder")
                    }))
                })
                .w(px(18.0))
                .h(px(22.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .hover(|s| s.bg(move || theme().muted))
                .on_press(move || {
                    collapsed_sig.update(|set| {
                        if !set.remove(&fid_c) {
                            set.insert(fid_c.clone());
                        }
                    });
                })
                .child(icon(chevron_icon, 12.0, 2.0, text_muted))
                .into_element()
        } else {
            view().w(px(18.0)).flex_shrink_0().into_element()
        };

        let has_err = ext.error.is_some();
        let active_look = ext.enabled && !has_err;
        let picker_st = ctx.picker_state;
        let picker_tgt = IconPickerTarget {
            id: ext.id.clone(),
            title: ext.name.clone(),
            icon: ext.icon.clone().or_else(|| {
                if is_folder {
                    Some("folder".into())
                } else {
                    ext.custom_icon.clone()
                }
            }),
            custom_icon: ext.custom_icon.clone(),
            default_icon: if is_folder {
                Some("folder".into())
            } else {
                ext.default_icon.clone()
            },
        };
        let icon_el: AnyElement = if has_err {
            view()
                .w(px(22.0))
                .h(px(22.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .opacity(0.55)
                .child(extension_glyph(&ext, false, 15.0))
                .into_element()
        } else {
            let ext_icon_name = ext.name.clone();
            button()
                .test_id(&format!("icon-btn-{}", ext.id))
                .accessibility_label(move || {
                    Some(SharedString::from(format!(
                        "{} {}",
                        t_owned("自定义图标"),
                        t_owned(&ext_icon_name)
                    )))
                })
                .tooltip(button_tooltip(t_owned("自定义图标")))
                .w(px(22.0))
                .h(px(22.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .hover(|s| s.bg(move || theme().muted))
                .opacity(if active_look { 1.0 } else { 0.48 })
                .on_press(move || picker_st.open(picker_tgt.clone()))
                .child(extension_glyph(&ext, active_look, 15.0))
                .into_element()
        };

        let id_row_click = ext.id.clone();
        let sel_row_sig = ctx.selected_id;
        let collapsed_row_sig = ctx.collapsed_folders;
        let display_name: SharedString = if is_folder {
            SharedString::from(ext.name.clone())
        } else {
            t_owned(&ext.name)
        };
        let err_msg = ext
            .error
            .as_deref()
            .map(format_bilingual_error);
        let err_tip = err_msg.clone();
        let title_btn = button()
            .flex_1()
            .min_w(px(0.0))
            .h(px(26.0))
            .flex_row()
            .items_center()
            .justify_start()
            .gap(px(6.0))
            .bg(rgb(0x000000).opacity(0.0))
            .on_press(move || {
                sel_row_sig.set(Some(id_row_click.clone()));
                if is_folder && !ctx.searchable_flat && has_children {
                    collapsed_row_sig.update(|set| {
                        if !set.remove(&id_row_click) {
                            set.insert(id_row_click.clone());
                        }
                    });
                }
            })
            .child(
                text(display_name)
                    .text_size(px(13.0))
                    .font_weight(if is_folder {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(move || {
                        if has_err {
                            theme().destructive
                        } else if active_look {
                            theme().foreground
                        } else {
                            theme().foreground.opacity(0.48)
                        }
                    })
                    .number_of_lines(1),
            )
            .child(err_msg.map(|msg| {
                view()
                    .min_w(px(0.0))
                    .tooltip(button_tooltip(SharedString::from(
                        err_tip.unwrap_or_else(|| msg.clone()),
                    )))
                    .child(
                        text(SharedString::from(msg))
                            .text_size(px(10.5))
                            .text_color(move || theme().destructive)
                            .number_of_lines(1),
                    )
            }));

        let id_open_modal = ext.id.clone();
        let sel_gear_sig = ctx.selected_id;
        let modal_gear_sig = ctx.settings_modal_id;
        let drafts_gear = ctx.drafts;
        let err_gear = ctx.option_error;
        let gear_icon = if is_folder || !ext.fields.is_empty() {
            IconName::Sliders
        } else {
            IconName::Info
        };
        let gear_tip = if is_folder {
            SharedString::from(tr("管理文件夹", "Manage folder"))
        } else if ext.fields.is_empty() {
            t_owned("说明")
        } else {
            t_owned("说明与设置")
        };
        let gear_btn = (!has_err).then(|| {
            icon_button(gear_icon, gear_tip, false, false, false, move || {
                err_gear.set(None);
                drafts_gear.set(HashMap::new());
                sel_gear_sig.set(Some(id_open_modal.clone()));
                modal_gear_sig.set(Some(id_open_modal.clone()));
            })
            .test_id(&format!("expand-{}", ext.id))
            .w(px(24.0))
            .h(px(22.0))
        });

        let id_toggle = ext.id.clone();
        let toggle_label = if is_folder {
            SharedString::from(ext.name.clone())
        } else {
            t_owned(&ext.name)
        };
        let on_toggle = on_change;
        let switch_el = (!has_err).then(|| {
            apple_switch(true, toggle_label, ext.enabled, false, move |next| {
                on_toggle("extension", &id_toggle, next)
            })
        });

        let id_del_err = ext.id.clone();
        let name_del_err = ext.name.clone();
        let del_sig = ctx.delete_target;
        let err_delete_btn = (has_err && !ext.builtin).then(|| {
            icon_button(
                IconName::Trash,
                t_owned("删除扩展"),
                false,
                true,
                false,
                move || del_sig.set(Some((id_del_err.clone(), name_del_err.clone()))),
            )
            .test_id(&format!("delete-{}", ext.id))
            .w(px(24.0))
            .h(px(22.0))
        });

        inner = inner
            .child(chevron_slot)
            .child(icon_el)
            .child(title_btn)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .flex_shrink_0()
                    .child(gear_btn)
                    .child(err_delete_btn)
                    .child(switch_el),
            );
    }

    let line_indent = 10.0 + indent_px;
    view()
        .relative()
        .child(when(
            move || drag_line_top.drop_target.get() == Some(TreeDropTarget::Before(row_idx)),
            move || {
                view()
                    .absolute()
                    .left(px(line_indent))
                    .right(px(8.0))
                    .top(px(-1.0))
                    .h(px(2.0))
                    .rounded_full()
                    .bg(move || theme().primary)
            },
        ))
        .child(inner)
        .child(when(
            move || drag_line_bot.drop_target.get() == Some(TreeDropTarget::After(row_idx)),
            move || {
                view()
                    .absolute()
                    .left(px(line_indent))
                    .right(px(8.0))
                    .bottom(px(-1.0))
                    .h(px(2.0))
                    .rounded_full()
                    .bg(move || theme().primary)
            },
        ))
}
