//! Centered PopClip-style modal dialog for extension options and folder management.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use nsh_base::{button, theme};
use nsh_core::{element::input, prelude::*};

use crate::{
    backend::{AppBackend, ExtensionItem, ExtensionSourceView},
    i18n::{english, t_owned, tr},
    ui::{
        controls::{apple_switch, button_tooltip, choice, icon_button, modal_dialog},
        icon_picker::{IconPickerState, IconPickerTarget},
        icons::{IconName, icon},
        installer::InstallerController,
        surface::{text_muted, text_primary},
    },
};

use super::{extension_glyph, extension_source_badge};

const MAX_FOLDER_DEPTH: usize = 4;

fn folder_depth(all: &[ExtensionItem], id: &str) -> usize {
    let mut depth = 0usize;
    let mut cur = id;
    let mut seen = HashSet::new();
    while seen.insert(cur) {
        if let Some(parent) = all
            .iter()
            .find(|e| e.id == cur)
            .and_then(|e| e.parent_folder.as_deref())
        {
            depth += 1;
            cur = parent;
            if depth >= MAX_FOLDER_DEPTH + 1 {
                break;
            }
        } else {
            break;
        }
    }
    depth
}

fn is_ancestor_or_self(all: &[ExtensionItem], maybe_ancestor: &str, node_id: &str) -> bool {
    if maybe_ancestor == node_id {
        return true;
    }
    let mut cur = node_id;
    let mut seen = HashSet::new();
    while seen.insert(cur) {
        let Some(parent) = all
            .iter()
            .find(|e| e.id == cur)
            .and_then(|e| e.parent_folder.as_deref())
        else {
            return false;
        };
        if parent == maybe_ancestor {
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

#[allow(clippy::too_many_arguments)]
pub(super) fn extension_settings_modal<F>(
    get_extensions: F,
    backend: Rc<dyn AppBackend>,
    installer: InstallerController,
    on_refresh: Rc<dyn Fn()>,
    picker_state: IconPickerState,
    settings_modal_id: Signal<Option<String>>,
    collapsed_folders: Signal<HashSet<String>>,
    drafts: Signal<HashMap<String, String>>,
    option_error: Signal<Option<String>>,
    delete_target: Signal<Option<(String, String)>>,
    on_change: crate::ui::ChangeCallback,
) -> impl IntoElement
where
    F: Fn() -> Vec<ExtensionItem> + Clone + 'static,
{
    let source_view = signal(None::<ExtensionSourceView>);
    let close_modal = move || {
        settings_modal_id.set(None);
        source_view.set(None);
        drafts.set(HashMap::new());
        option_error.set(None);
    };

    modal_dialog(
        move || settings_modal_id.get().is_some(),
        close_modal,
        move || {
            let get_exts = get_extensions.clone();
            let backend = backend.clone();
            let installer = installer.clone();
            let on_refresh = on_refresh.clone();
            let on_change = on_change.clone();
            dynamic(move || {
                if let Some(src) = source_view.get() {
                    return render_source_viewer_card(src, backend.clone(), installer.clone(), source_view)
                        .into_element();
                }
                let Some(target_id) = settings_modal_id.get() else {
                    return view().into_element();
                };
                let all = get_exts();
                let Some(ext) = all.iter().find(|e| e.id == target_id).cloned() else {
                    return view().into_element();
                };
                let _ = crate::i18n::language();
                if ext.folder {
                    render_folder_modal_card(
                        ext,
                        all,
                        get_exts.clone(),
                        picker_state,
                        settings_modal_id,
                        collapsed_folders,
                        drafts,
                        option_error,
                        on_change.clone(),
                    )
                    .into_element()
                } else {
                    render_extension_modal_card(
                        ext,
                        backend.clone(),
                        installer.clone(),
                        on_refresh.clone(),
                        source_view,
                        picker_state,
                        settings_modal_id,
                        drafts,
                        option_error,
                        delete_target,
                        on_change.clone(),
                    )
                    .into_element()
                }
            })
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn render_extension_modal_card(
    ext: ExtensionItem,
    backend: Rc<dyn AppBackend>,
    installer: InstallerController,
    on_refresh: Rc<dyn Fn()>,
    source_view: Signal<Option<ExtensionSourceView>>,
    picker_state: IconPickerState,
    settings_modal_id: Signal<Option<String>>,
    drafts: Signal<HashMap<String, String>>,
    option_error: Signal<Option<String>>,
    delete_target: Signal<Option<(String, String)>>,
    on_change: crate::ui::ChangeCallback,
) -> View {
    let picker_tgt = IconPickerTarget {
        id: ext.id.clone(),
        title: ext.name.clone(),
        icon: ext.icon.clone().or_else(|| ext.custom_icon.clone()),
        custom_icon: ext.custom_icon.clone(),
        default_icon: ext.default_icon.clone(),
    };
    let ver_caption = ext
        .version
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(|v| format!("v{} · ", v.trim_start_matches(['v', 'V'])))
        .unwrap_or_default();

    let id_upd = ext.id.clone();
    let name_upd = ext.name.clone();
    let inst_upd = installer.clone();

    let id_del = ext.id.clone();
    let name_del = ext.name.clone();
    let id_src = ext.id.clone();
    let backend_src = backend.clone();
    let inst_src = installer.clone();
    let id_dup = ext.id.clone();
    let backend_dup = backend.clone();
    let inst_dup = installer.clone();
    let refresh_dup = on_refresh;

    let id_toggle = ext.id.clone();
    let on_toggle = on_change.clone();

    let header = view()
        .flex_row()
        .items_center()
        .px_4()
        .py_3()
        .gap(px(10.0))
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            button()
                .test_id("modal-icon-btn")
                .accessibility_label(move || Some(t_owned("更换图标")))
                .tooltip(button_tooltip(t_owned("更换图标")))
                .w(px(32.0))
                .h(px(32.0))
                .flex_shrink_0()
                .rounded(px(8.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.04),
                    rgb(0xFFFFFF).opacity(0.08),
                ))
                .hover(|s| s.border_color(move || theme().primary.opacity(0.5)))
                .items_center()
                .justify_center()
                .on_press(move || picker_state.open(picker_tgt.clone()))
                .child(extension_glyph(&ext, true, 18.0)),
        )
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
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(text_primary)
                                .number_of_lines(1),
                        )
                        .child(extension_source_badge(&ext)),
                )
                .child(
                    text(format!("{ver_caption}{}", ext.id))
                        .text_size(px(11.0))
                        .text_color(text_muted)
                        .number_of_lines(1),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .flex_shrink_0()
                .child(ext.online.then(|| {
                    icon_button(
                        IconName::Download,
                        SharedString::from(tr("检查更新", "Check for updates")),
                        false,
                        false,
                        false,
                        move || inst_upd.update_one(id_upd.clone(), name_upd.clone()),
                    )
                }))
                .child((!ext.builtin).then(|| {
                    icon_button(
                        IconName::Code,
                        t_owned("查看源码"),
                        false,
                        false,
                        false,
                        move || match backend_src.extension_source(&id_src) {
                            Ok(src) => source_view.set(Some(src)),
                            Err(err) => inst_src.set_error(err),
                        },
                    )
                    .test_id("modal-view-source")
                }))
                .child((!ext.builtin).then(|| {
                    icon_button(
                        IconName::Copy,
                        t_owned("创建副本"),
                        false,
                        false,
                        false,
                        move || match backend_dup.duplicate_extension(&id_dup) {
                            Ok(new_id) => {
                                refresh_dup();
                                settings_modal_id.set(Some(new_id));
                                inst_dup.set_info(t_owned("已创建扩展副本").to_string());
                            }
                            Err(err) => inst_dup.set_error(err),
                        },
                    )
                    .test_id("modal-duplicate-ext")
                }))
                .child((!ext.builtin).then(|| {
                    icon_button(
                        IconName::Trash,
                        t_owned("删除扩展"),
                        false,
                        true,
                        false,
                        move || delete_target.set(Some((id_del.clone(), name_del.clone()))),
                    )
                    .test_id(&format!("delete-{}", ext.id))
                }))
                .child(apple_switch(
                    true,
                    t_owned(&ext.name),
                    ext.enabled,
                    false,
                    move |next| on_toggle("extension", &id_toggle, next),
                )),
        );

    let body = scroll()
        .max_h(px(400.0))
        .child(
            view().p_4().gap_3().child(super::options::render_options_panel(
                ext,
                backend,
                installer,
                picker_state,
                settings_modal_id,
                drafts,
                option_error,
                on_change,
            )),
        );

    let footer = view()
        .flex_row()
        .items_center()
        .justify_end()
        .px_4()
        .py_3()
        .gap_2()
        .border_t_1()
        .border_color(move || theme().border)
        .child(
            choice(
                None,
                || t_owned("关闭"),
                false,
                false,
                move || {
                    settings_modal_id.set(None);
                    drafts.set(HashMap::new());
                    option_error.set(None);
                },
            )
            .test_id("settings-modal-close"),
        );

    view()
        .test_id("ext-settings-modal")
        .w(px(440.0))
        .max_w(relative(0.92))
        .rounded(px(12.0))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.12),
            rgb(0xFFFFFF).opacity(0.16),
        ))
        .bg(move || theme().popover)
        .shadow_2xl()
        .overflow_hidden()
        .child(header)
        .child(body)
        .child(footer)
}

fn render_source_viewer_card(
    src: ExtensionSourceView,
    backend: Rc<dyn AppBackend>,
    installer: InstallerController,
    source_view: Signal<Option<ExtensionSourceView>>,
) -> View {
    let active_idx = signal(0_usize);
    let files = src.files.clone();
    let snippet_opt = src.snippet.clone();
    let backend_cp = backend.clone();
    let inst_cp = installer.clone();
    let files_cp = files.clone();
    let backend_snip = backend;
    let inst_snip = installer;

    let mut tabs_row = view().flex_row().flex_wrap().gap_1();
    for (idx, f) in files.iter().enumerate() {
        let fname = f.name.clone();
        tabs_row = tabs_row.child(
            choice(
                None,
                SharedString::from(fname),
                false,
                false,
                move || active_idx.set(idx),
            )
            .style_when(
                move || active_idx.get() == idx,
                |s| s.border_color(move || theme().primary),
            ),
        );
    }

    view()
        .test_id("ext-source-viewer")
        .w(px(560.0))
        .max_w(relative(0.94))
        .rounded(px(12.0))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.12),
            rgb(0xFFFFFF).opacity(0.16),
        ))
        .bg(move || theme().popover)
        .shadow_2xl()
        .overflow_hidden()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon(IconName::Code, 15.0, 2.0, text_primary))
                        .child(
                            text(SharedString::from(format!(
                                "{} · {}",
                                t_owned("查看源码"),
                                t_owned(&src.name)
                            )))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_primary),
                        ),
                )
                .child(choice(None, || t_owned("返回"), false, false, move || {
                    source_view.set(None);
                })),
        )
        .child(
            view()
                .p_4()
                .gap_3()
                .child(tabs_row)
                .child(
                    scroll()
                        .max_h(px(360.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(move || theme().border)
                        .bg(AdaptiveColor::new(rgb(0xF6F6F8), rgb(0x161618)))
                        .p_3()
                        .child(
                            text(move || {
                                let i = active_idx.get();
                                files
                                    .get(i)
                                    .map(|f| f.content.clone())
                                    .unwrap_or_default()
                            })
                            .text_size(px(11.5))
                            .text_color(text_primary),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .px_4()
                .py_3()
                .border_t_1()
                .border_color(move || theme().border)
                .child(snippet_opt.map(|snip| {
                    choice(
                        Some(IconName::Copy),
                        || t_owned("复制为 Snippet"),
                        false,
                        false,
                        move || {
                            if backend_snip.copy_text(&snip) {
                                inst_snip.set_info(t_owned("已复制").to_string());
                            }
                        },
                    )
                }))
                .child(choice(
                    Some(IconName::Copy),
                    || t_owned("复制源码"),
                    true,
                    false,
                    move || {
                        let i = active_idx.get_untracked();
                        if let Some(f) = files_cp.get(i)
                            && backend_cp.copy_text(&f.content)
                        {
                            inst_cp.set_info(t_owned("已复制").to_string());
                        }
                    },
                )),
        )
}

#[allow(clippy::too_many_arguments)]
fn render_folder_modal_card<F>(
    folder: ExtensionItem,
    all: Vec<ExtensionItem>,
    get_extensions: F,
    picker_state: IconPickerState,
    settings_modal_id: Signal<Option<String>>,
    collapsed_folders: Signal<HashSet<String>>,
    drafts: Signal<HashMap<String, String>>,
    option_error: Signal<Option<String>>,
    on_change: crate::ui::ChangeCallback,
) -> View
where
    F: Fn() -> Vec<ExtensionItem> + Clone + 'static,
{
    let folder_id = folder.id.clone();
    let folder_name = folder.name.clone();
    let folder_items = folder.folder_items.clone();
    let my_depth = folder_depth(&all, &folder_id);
    let can_create_sub = my_depth + 1 < MAX_FOLDER_DEPTH;
    let parent_id = folder.parent_folder.clone();
    let grandparent_id = parent_id
        .as_deref()
        .and_then(|pid| all.iter().find(|e| e.id == pid))
        .and_then(|p| p.parent_folder.clone());

    let picker_tgt = IconPickerTarget {
        id: folder.id.clone(),
        title: folder.name.clone(),
        icon: folder.icon.clone().or_else(|| Some("folder".into())),
        custom_icon: folder.custom_icon.clone(),
        default_icon: Some("folder".into()),
    };

    let id_del = folder_id.clone();
    let on_del = on_change.clone();
    let id_toggle = folder_id.clone();
    let on_toggle = on_change.clone();
    let item_count = folder_items.len();
    let count_lbl = if english() {
        format!("{item_count} item{}", if item_count == 1 { "" } else { "s" })
    } else {
        format!("{item_count} 项")
    };

    let header = view()
        .flex_row()
        .items_center()
        .px_4()
        .py_3()
        .gap(px(10.0))
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            button()
                .test_id("modal-icon-btn")
                .accessibility_label(move || Some(t_owned("更换图标")))
                .tooltip(button_tooltip(t_owned("更换图标")))
                .w(px(32.0))
                .h(px(32.0))
                .flex_shrink_0()
                .rounded(px(8.0))
                .border_1()
                .border_color(move || theme().primary.opacity(0.25))
                .bg(move || theme().primary.opacity(0.10))
                .hover(|s| s.border_color(move || theme().primary.opacity(0.5)))
                .items_center()
                .justify_center()
                .on_press(move || picker_state.open(picker_tgt.clone()))
                .child(extension_glyph(&folder, true, 18.0)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(folder_name.clone())
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_primary)
                        .number_of_lines(1),
                )
                .child(
                    text(format!("{} · {count_lbl}", tr("文件夹", "Folder")))
                        .text_size(px(11.0))
                        .text_color(text_muted),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .flex_shrink_0()
                .child(
                    icon_button(
                        IconName::Trash,
                        SharedString::from(tr("删除文件夹", "Delete folder")),
                        false,
                        true,
                        false,
                        move || {
                            settings_modal_id.set(None);
                            on_del("folderDelete", &id_del, false);
                        },
                    )
                    .test_id(&format!("delete-{folder_id}")),
                )
                .child(apple_switch(
                    true,
                    folder_name.clone(),
                    folder.enabled,
                    false,
                    move |next| on_toggle("extension", &id_toggle, next),
                )),
        );

    let draft_name = signal(folder_name);
    let fid_ren = folder_id.clone();
    let on_ren = on_change.clone();
    let fid_sub = folder_id.clone();
    let on_sub = on_change.clone();
    let get_exts_sub = get_extensions;
    let fid_out = folder_id.clone();
    let on_out = on_change.clone();

    let mut body_inner = view()
        .p_4()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    input()
                        .test_id(&format!("folder-name-{folder_id}"))
                        .flex_1()
                        .min_w(px(0.0))
                        .h(px(30.0))
                        .rounded_md()
                        .border_1()
                        .border_color(move || theme().border)
                        .bg(move || theme().card)
                        .px(px(10.0))
                        .text_size(px(12.5))
                        .text_color(move || theme().foreground)
                        .placeholder(tr("文件夹名称", "Folder name"))
                        .value(move || draft_name.get())
                        .on_change(move |v: &str| draft_name.set(v.to_owned())),
                )
                .child(choice(
                    None,
                    || SharedString::from(tr("保存名称", "Save name")),
                    false,
                    false,
                    move || {
                        let val = draft_name.get_untracked();
                        if let Ok(payload) = serde_json::to_string(&(fid_ren.clone(), val)) {
                            on_ren("folderRename", &payload, true);
                        }
                    },
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_wrap()
                .child(can_create_sub.then(|| {
                    choice(
                        Some(IconName::FolderPlus),
                        || SharedString::from(tr("新建子文件夹", "New subfolder")),
                        false,
                        false,
                        move || {
                            let before: HashSet<String> = get_exts_sub()
                                .into_iter()
                                .filter(|e| e.folder)
                                .map(|e| e.id)
                                .collect();
                            on_sub("folderCreate", &fid_sub, true);
                            collapsed_folders.update(|s| {
                                s.remove(&fid_sub);
                            });
                            if let Some(new_id) = get_exts_sub()
                                .into_iter()
                                .find(|e| e.folder && !before.contains(&e.id))
                                .map(|e| e.id)
                            {
                                settings_modal_id.set(Some(new_id));
                            }
                        },
                    )
                    .test_id(&format!("folder-new-sub-{folder_id}"))
                }))
                .child(parent_id.is_some().then(|| {
                    choice(
                        Some(IconName::ArrowUp),
                        || SharedString::from(tr("移到上一级", "Move up a level")),
                        false,
                        false,
                        move || {
                            let payload = serde_json::json!({
                                "id": fid_out,
                                "parentId": grandparent_id,
                                "index": 0,
                            });
                            on_out("treeMove", &payload.to_string(), true);
                        },
                    )
                    .test_id(&format!("folder-outdent-{folder_id}"))
                })),
        );

    if folder_items.is_empty() {
        body_inner = body_inner.child(
            text(|| {
                SharedString::from(tr(
                    "添加扩展或子文件夹后，划词时悬停该按钮即可逐层横向展开。",
                    "Add extensions or subfolders to open them in cascading horizontal bars.",
                ))
            })
            .text_size(px(12.0))
            .text_color(text_muted),
        );
    } else {
        let mut list_card = view()
            .rounded(px(8.0))
            .border_1()
            .border_color(move || theme().border)
            .bg(move || theme().card)
            .px_2()
            .py_1();
        for (pos, cid) in folder_items.iter().enumerate() {
            let Some(child_ext) = all.iter().find(|e| &e.id == cid) else {
                continue;
            };
            let up_items = folder_items.clone();
            let dn_items = folder_items.clone();
            let rm_items = folder_items.clone();
            let fid_u = folder_id.clone();
            let fid_d = folder_id.clone();
            let fid_r = folder_id.clone();
            let on_u = on_change.clone();
            let on_d = on_change.clone();
            let on_r = on_change.clone();
            let can_up = pos > 0;
            let can_dn = pos + 1 < folder_items.len();
            let rm_id = cid.clone();
            let child_title: SharedString = if child_ext.folder {
                SharedString::from(child_ext.name.clone())
            } else {
                t_owned(&child_ext.name)
            };
            list_card = list_card.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .h(px(30.0))
                    .px_1()
                    .child(extension_glyph(child_ext, true, 14.0))
                    .child(
                        text(child_title)
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.5))
                            .text_color(text_primary)
                            .number_of_lines(1),
                    )
                    .child(icon_button(
                        IconName::ArrowUp,
                        SharedString::from(tr("上移", "Move up")),
                        false,
                        false,
                        !can_up,
                        move || {
                            if !can_up {
                                return;
                            }
                            let mut next = up_items.clone();
                            next.swap(pos, pos - 1);
                            if let Ok(p) = serde_json::to_string(&(fid_u.clone(), next)) {
                                on_u("folderItems", &p, true);
                            }
                        },
                    ))
                    .child(icon_button(
                        IconName::ArrowDown,
                        SharedString::from(tr("下移", "Move down")),
                        false,
                        false,
                        !can_dn,
                        move || {
                            if !can_dn {
                                return;
                            }
                            let mut next = dn_items.clone();
                            next.swap(pos, pos + 1);
                            if let Ok(p) = serde_json::to_string(&(fid_d.clone(), next)) {
                                on_d("folderItems", &p, true);
                            }
                        },
                    ))
                    .child(icon_button(
                        IconName::X,
                        SharedString::from(tr("移出文件夹", "Remove from folder")),
                        false,
                        true,
                        false,
                        move || {
                            let mut next = rm_items.clone();
                            next.retain(|x| x != &rm_id);
                            if let Ok(p) = serde_json::to_string(&(fid_r.clone(), next)) {
                                on_r("folderItems", &p, true);
                            }
                        },
                    )),
            );
        }
        body_inner = body_inner.child(list_card);
    }

    let available: Vec<&ExtensionItem> = all
        .iter()
        .filter(|e| {
            !e.separator
                && e.error.is_none()
                && !folder_items.iter().any(|x| x == &e.id)
                && !is_ancestor_or_self(&all, &e.id, &folder_id)
                && (!e.folder
                    || my_depth + 1 + folder_subtree_height(&all, &e.id) < MAX_FOLDER_DEPTH)
        })
        .collect();
    if !available.is_empty() {
        let mut chips = view().flex_row().flex_wrap().gap(px(6.0));
        for cand in available {
            let mut next = folder_items.clone();
            next.push(cand.id.clone());
            let fid_add = folder_id.clone();
            let cand_id = cand.id.clone();
            let on_add = on_change.clone();
            let chip_label: SharedString = if cand.folder {
                SharedString::from(cand.name.clone())
            } else {
                t_owned(&cand.name)
            };
            chips = chips.child(
                button()
                    .test_id(&format!("folder-add-{folder_id}-{cand_id}"))
                    .h(px(26.0))
                    .px(px(8.0))
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().card)
                    .hover(|s| s.border_color(move || theme().primary.opacity(0.45)))
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .on_press(move || {
                        if let Ok(p) = serde_json::to_string(&(fid_add.clone(), next.clone())) {
                            on_add("folderItems", &p, true);
                        }
                    })
                    .child(icon(
                        if cand.folder {
                            IconName::Folder
                        } else {
                            IconName::Plus
                        },
                        11.0,
                        2.1,
                        move || theme().primary,
                    ))
                    .child(
                        text(chip_label)
                            .text_size(px(11.5))
                            .text_color(move || theme().foreground)
                            .number_of_lines(1),
                    ),
            );
        }
        body_inner = body_inner.child(
            view()
                .gap(px(6.0))
                .child(
                    text(|| SharedString::from(tr("添加扩展或子文件夹", "Add extensions or folders")))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(text_muted),
                )
                .child(chips),
        );
    }

    let footer = view()
        .flex_row()
        .items_center()
        .justify_end()
        .px_4()
        .py_3()
        .gap_2()
        .border_t_1()
        .border_color(move || theme().border)
        .child(
            choice(
                None,
                || t_owned("关闭"),
                false,
                false,
                move || {
                    settings_modal_id.set(None);
                    drafts.set(HashMap::new());
                    option_error.set(None);
                },
            )
            .test_id("settings-modal-close"),
        );

    view()
        .test_id("ext-settings-modal")
        .w(px(440.0))
        .max_w(relative(0.92))
        .rounded(px(12.0))
        .border_1()
        .border_color(AdaptiveColor::new(
            rgb(0x000000).opacity(0.12),
            rgb(0xFFFFFF).opacity(0.16),
        ))
        .bg(move || theme().popover)
        .shadow_2xl()
        .overflow_hidden()
        .child(header)
        .child(scroll().max_h(px(400.0)).child(body_inner))
        .child(footer)
}
