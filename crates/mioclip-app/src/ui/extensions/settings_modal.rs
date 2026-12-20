//! Centered PopClip-style modal dialog for extension options and folder management.

use std::{collections::HashMap, rc::Rc};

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

#[allow(clippy::too_many_arguments)]
pub(super) fn extension_settings_modal<F>(
    get_extensions: F,
    backend: Rc<dyn AppBackend>,
    installer: InstallerController,
    on_refresh: Rc<dyn Fn()>,
    picker_state: IconPickerState,
    settings_modal_id: Signal<Option<String>>,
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
                        picker_state,
                        settings_modal_id,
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

fn render_folder_modal_card(
    folder: ExtensionItem,
    picker_state: IconPickerState,
    settings_modal_id: Signal<Option<String>>,
    drafts: Signal<HashMap<String, String>>,
    option_error: Signal<Option<String>>,
    on_change: crate::ui::ChangeCallback,
) -> View {
    let folder_id = folder.id.clone();
    let folder_name = folder.name.clone();
    let item_count = folder.folder_items.len();

    let picker_tgt = IconPickerTarget {
        id: folder.id.clone(),
        title: folder.name.clone(),
        icon: folder.icon.clone().or_else(|| Some("folder".into())),
        custom_icon: folder.custom_icon.clone(),
        default_icon: Some("folder".into()),
    };

    let id_del = folder_id.clone();
    let on_del = on_change.clone();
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
        );

    let draft_name = signal(folder_name);
    let fid_ren = folder_id.clone();
    let on_ren = on_change;

    let body_inner = view().p_4().child(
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
        .w(px(380.0))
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
        .child(body_inner)
        .child(footer)
}
