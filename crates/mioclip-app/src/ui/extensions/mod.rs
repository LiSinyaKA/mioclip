//! Extension Center page.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use nsh_base::{PopoverEvent, button, popover, theme};
use nsh_core::{element::input, prelude::*};

use crate::{
    backend::{AppBackend, ExtensionItem},
    i18n::{english, t_owned, tr},
    ui::{
        action_bar::custom_text_caption,
        controls::{
            button_tooltip, choice, modal_dialog, style_toolbar_button, toolbar_icon_button,
        },
        icon_picker::{IconPickerState, icon_picker_dialog},
        icons::{IconName, icon, resolve_icon_name, svg_icon, valid_inline_svg},
        installer::{InstallerController, format_bilingual_error},
        surface::{style_card_surface, text_muted, text_primary},
    },
};

mod list_option;
mod options;
mod row;
mod settings_modal;

use row::{RowCtx, render_extension_row};
use settings_modal::extension_settings_modal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TreeDropTarget {
    Before(usize),
    Into(String),
    After(usize),
}

#[derive(Clone)]
pub(super) struct DragTreeState {
    dragging_id: Signal<Option<String>>,
    drop_target: Signal<Option<TreeDropTarget>>,
}

impl DragTreeState {
    fn new() -> Self {
        Self {
            dragging_id: signal(None),
            drop_target: signal(None),
        }
    }
}

#[derive(Clone)]
pub(super) struct TreeRow {
    pub(super) item: ExtensionItem,
    pub(super) depth: usize,
    pub(super) collapsed: bool,
}

fn flatten_roots<'a>(
    all: &[ExtensionItem],
    roots: impl IntoIterator<Item = &'a ExtensionItem>,
    collapsed: &HashSet<String>,
) -> Vec<TreeRow> {
    fn push_subtree(
        by_id: &HashMap<&str, &ExtensionItem>,
        item: &ExtensionItem,
        depth: usize,
        collapsed: &HashSet<String>,
        visiting: &mut HashSet<String>,
        out: &mut Vec<TreeRow>,
    ) {
        if depth > 4 || !visiting.insert(item.id.clone()) {
            return;
        }
        let is_collapsed = item.folder && collapsed.contains(&item.id);
        out.push(TreeRow {
            item: item.clone(),
            depth,
            collapsed: is_collapsed,
        });
        if item.folder && !is_collapsed {
            for cid in &item.folder_items {
                if let Some(child) = by_id.get(cid.as_str()) {
                    push_subtree(by_id, child, depth + 1, collapsed, visiting, out);
                }
            }
        }
        visiting.remove(&item.id);
    }

    let by_id: HashMap<&str, &ExtensionItem> = all.iter().map(|e| (e.id.as_str(), e)).collect();
    let mut out = Vec::with_capacity(all.len());
    let mut visiting = HashSet::new();
    for item in roots {
        push_subtree(&by_id, item, 0, collapsed, &mut visiting, &mut out);
    }
    out
}

pub fn extension_glyph(ext: &ExtensionItem, active: bool, size: f32) -> AnyElement {
    let fallback_name = if ext.id == "mioclip.open-link" {
        "link"
    } else if let Some(rest) = ext.id.strip_prefix("mioclip.") {
        rest
    } else {
        ext.id.as_str()
    };
    let raw_icon = ext
        .icon
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_name);
    let tone = move || {
        if active {
            theme().foreground
        } else {
            theme().muted_foreground
        }
    };

    if let Some(svg_raw) = valid_inline_svg(Some(raw_icon)) {
        return svg_icon(svg_raw.to_owned(), size, tone).into_element();
    }
    if let Some((prefix, name)) = crate::backend::iconify::parse_iconify_id(Some(raw_icon)) {
        if let Some(svg_raw) = crate::backend::iconify::get_cached_svg(&prefix, &name) {
            return svg_icon(svg_raw, size, tone).into_element();
        }
        crate::backend::iconify::prefetch_iconify_icon(&prefix, &name);
        let fallback_icon = resolve_icon_name(Some(raw_icon)).unwrap_or(if ext.separator {
            IconName::MoreHorizontal
        } else if ext.folder {
            IconName::Folder
        } else {
            IconName::Code
        });
        return dynamic(move || {
            let _ = crate::backend::iconify::icon_cache_revision();
            if let Some(svg_raw) = crate::backend::iconify::get_cached_svg(&prefix, &name) {
                svg_icon(svg_raw, size, tone).into_element()
            } else {
                icon(fallback_icon, size, 2.0, tone).into_element()
            }
        })
        .into_element();
    }
    if let Some(cap) = custom_text_caption(Some(raw_icon)) {
        let txt = SharedString::from(cap);
        return text(txt)
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tone)
            .number_of_lines(1)
            .into_element();
    }
    if let Some(icon_name) = resolve_icon_name(Some(raw_icon)) {
        return icon(icon_name, size, 2.0, tone).into_element();
    }
    let lower = raw_icon.trim().to_ascii_lowercase();
    if lower == "upper" || lower == "lower" {
        return text(if lower == "upper" { "AB" } else { "ab" })
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tone)
            .into_element();
    }
    if lower == "text" || lower == "none" {
        return text("Aa")
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tone)
            .into_element();
    }
    let fallback_icon = if ext.separator {
        IconName::MoreHorizontal
    } else if ext.folder {
        IconName::Folder
    } else {
        IconName::Code
    };
    icon(fallback_icon, size, 2.0, tone).into_element()
}

pub fn extension_source_badge(ext: &ExtensionItem) -> impl IntoElement {
    let is_builtin = ext.builtin;
    let is_cloud = !is_builtin && ext.online;
    let badge_icon = if is_builtin {
        IconName::Package
    } else if is_cloud {
        IconName::Cloud
    } else {
        IconName::Folder
    };
    let label_key = if is_builtin {
        "内置"
    } else if is_cloud {
        "云端"
    } else {
        "本地"
    };
    let a11y_key = if is_builtin {
        "内置扩展"
    } else if is_cloud {
        "云端扩展"
    } else {
        "本地扩展"
    };

    view()
        .accessible(true)
        .label(move || t_owned(a11y_key))
        .flex_row()
        .items_center()
        .gap_1()
        .px(px(6.0))
        .h(px(18.0))
        .rounded_full()
        .flex_shrink_0()
        .bg(move || {
            if is_cloud {
                theme().primary.opacity(0.10)
            } else if is_builtin {
                AdaptiveColor::new(rgb(0x000000).opacity(0.045), rgb(0xFFFFFF).opacity(0.075))
            } else {
                AdaptiveColor::new(rgb(0x000000).opacity(0.055), rgb(0xFFFFFF).opacity(0.09))
            }
        })
        .child(icon(badge_icon, 10.5, 2.1, move || {
            if is_cloud {
                theme().primary
            } else {
                theme().muted_foreground
            }
        }))
        .child(
            text(move || t_owned(label_key))
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if is_cloud {
                        theme().primary
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

#[derive(Clone)]
pub struct ExtensionListParams<F> {
    pub backend: Rc<dyn AppBackend>,
    pub installer: InstallerController,
    pub on_change: crate::ui::ChangeCallback,
    pub on_refresh_snapshot: Rc<dyn Fn()>,
    pub get_extensions: F,
    pub open_settings_id: Signal<Option<String>>,
}

pub fn extensions_page<F>(params: ExtensionListParams<F>) -> impl IntoElement
where
    F: Fn() -> Vec<ExtensionItem> + Clone + 'static,
{
    let search = signal(String::new());
    let settings_modal_id = params.open_settings_id;
    let collapsed_folders = signal(HashSet::<String>::new());
    let disabled_collapsed = signal(false);
    let add_menu_open = signal(false);
    let selected_id = signal(None::<String>);
    let reveal_id = signal(None::<String>);
    let drafts = signal(HashMap::<String, String>::new());
    let option_error = signal(None::<String>);
    let delete_target = signal(None::<(String, String)>);
    let deleting = signal(false);
    let delete_error = signal(None::<String>);
    let drag_state = DragTreeState::new();
    let picker_state = IconPickerState::new();

    let on_change_picker = params.on_change.clone();
    let picker_modal = icon_picker_dialog(picker_state, move |ext_id, value| {
        if let Ok(payload) = serde_json::to_string(&(ext_id, value)) {
            on_change_picker("icon", &payload, true);
        }
    });

    let backend_del = params.backend.clone();
    let refresh_del = params.on_refresh_snapshot.clone();
    let inst_del = params.installer.clone();
    let delete_modal = modal_dialog(
        move || delete_target.get().is_some(),
        move || {
            if !deleting.get_untracked() {
                delete_target.set(None);
                delete_error.set(None);
            }
        },
        move || {
            let Some((del_id, del_name)) = delete_target.get() else {
                return view().into_element();
            };
            let del_name_hdr = del_name.clone();
            let b = backend_del.clone();
            let r = refresh_del.clone();
            let inst = inst_del.clone();
            view()
                .w(px(400.0))
                .max_w(relative(0.92))
                .rounded(px(16.0))
                .border_1()
                .border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.10),
                    rgb(0xFFFFFF).opacity(0.14),
                ))
                .bg(move || theme().popover)
                .shadow_2xl()
                .p_5()
                .gap(px(14.0))
                .child(
                    view()
                        .gap_1()
                        .child(
                            text(move || {
                                SharedString::from(if english() {
                                    format!("Delete \"{}\"?", t_owned(&del_name_hdr))
                                } else {
                                    format!("删除「{}」？", t_owned(&del_name_hdr))
                                })
                            })
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_primary),
                        )
                        .child(
                            text(del_id.clone())
                                .text_size(px(11.5))
                                .font_family("monospace")
                                .text_color(text_muted)
                                .number_of_lines(1),
                        ),
                )
                .child(
                    text(|| t_owned("将移除该扩展的本地文件及全部个人配置，此操作无法撤销。"))
                        .text_size(px(13.0))
                        .text_color(text_muted),
                )
                .child(when(
                    move || delete_error.get().is_some(),
                    move || {
                        text(move || SharedString::from(delete_error.get().unwrap_or_default()))
                            .text_size(px(12.0))
                            .text_color(move || theme().destructive)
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
                            move || deleting.get(),
                            move || {
                                delete_target.set(None);
                                delete_error.set(None);
                            },
                        ))
                        .child(
                            button()
                                .accessibility_label(move || Some(t_owned("确认删除")))
                                .h(px(30.0))
                                .px_3()
                                .rounded(px(8.0))
                                .items_center()
                                .justify_center()
                                .bg(AdaptiveColor::rgb(0xFF3B30, 0xFF453A))
                                .hover(|s| s.opacity(0.90))
                                .active(|s| s.opacity(0.80))
                                .disabled(move || deleting.get())
                                .disabled_style(|s| s.opacity(0.45))
                                .on_press(move || {
                                    deleting.set(true);
                                    delete_error.set(None);
                                    let b = b.clone();
                                    let r = r.clone();
                                    let inst = inst.clone();
                                    let inst_task = inst.clone();
                                    let id = del_id.clone();
                                    let name = del_name.clone();
                                    inst_task.spawn_shell_task(async move {
                                        let id_cmp = id.clone();
                                        let res = b.uninstall_extension(id).await;
                                        let _ = deleting.try_set(false);
                                        match res {
                                            Ok(()) => {
                                                let _ = delete_target.try_set(None);
                                                let _ = delete_error.try_set(None);
                                                if untracked(|| settings_modal_id.try_get())
                                                    .flatten()
                                                    .as_deref()
                                                    == Some(id_cmp.as_str())
                                                {
                                                    let _ = settings_modal_id.try_set(None);
                                                    let _ = drafts.try_set(HashMap::new());
                                                }
                                                inst.set_info(format!(
                                                    "{} {name}",
                                                    tr("已删除", "Deleted")
                                                ));
                                                r();
                                            }
                                            Err(err) => {
                                                let _ = delete_error
                                                    .try_set(Some(format_bilingual_error(&err)));
                                            }
                                        }
                                    });
                                })
                                .child(
                                    text(move || {
                                        if deleting.get() {
                                            t_owned("正在删除…")
                                        } else {
                                            t_owned("确认删除")
                                        }
                                    })
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(|| AdaptiveColor::from(rgb(0xFFFFFF))),
                                ),
                        ),
                )
                .into_element()
        },
    );

    let get_exts_online = params.get_extensions.clone();
    let get_exts_new_folder = params.get_extensions.clone();
    let get_exts_new_sep = params.get_extensions.clone();
    let has_online = move || {
        get_exts_online()
            .iter()
            .any(|e| !e.builtin && !e.separator && e.online)
    };

    let inst_bar = params.installer.clone();
    let inst_update_all = params.installer.clone();
    let inst_update_busy = params.installer.clone();
    let on_change_sep = params.on_change.clone();
    let on_change_folder = params.on_change.clone();
    let on_change_reload = params.on_change.clone();
    let backend_folder = params.backend.clone();

    let add_menu = popover()
        .open(move || Some(add_menu_open.get()))
        .on_open_change(move |ev: &PopoverEvent| {
            if let PopoverEvent::OpenChange(next, _) = ev {
                add_menu_open.set(*next);
            }
        })
        .placement(Placement::Bottom)
        .align(Align::Start)
        .offset(px(5.0))
        .popup_style(|s| {
            s.rounded(px(8.0))
                .p(px(4.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().popover)
                .shadow_lg()
        })
        .trigger(
            style_toolbar_button(button())
                .test_id("ext-add-menu")
                .flex_row()
                .gap(px(2.0))
                .px_2()
                .accessibility_label(move || Some(SharedString::from(tr("新建", "New"))))
                .tooltip(button_tooltip(move || {
                    SharedString::from(tr("新建", "New"))
                }))
                .child(icon(IconName::Plus, 15.0, 2.0, move || theme().foreground))
                .child(icon(IconName::ChevronDown, 11.0, 1.8, move || {
                    theme().muted_foreground
                })),
        )
        .child(
            view()
                .gap(px(4.0))
                .child(
                    choice(
                        Some(IconName::FolderPlus),
                        move || SharedString::from(tr("新建文件夹", "New folder")),
                        false,
                        false,
                        move || {
                            add_menu_open.set(false);
                            let before_list = get_exts_new_folder();
                            let before_ids: std::collections::HashSet<String> = before_list
                                .iter()
                                .filter(|e| e.folder)
                                .map(|e| e.id.clone())
                                .collect();
                            let anchor = selected_id.get_untracked().filter(|sid| {
                                before_list.iter().any(|e| {
                                    &e.id == sid
                                        && (e.separator || (e.enabled && e.error.is_none()))
                                })
                            });
                            let payload = anchor
                                .map(|a| serde_json::json!({ "after": a }).to_string())
                                .unwrap_or_default();
                            on_change_folder("folderCreate", &payload, true);
                            search.set(String::new());
                            if let Some(new_id) = get_exts_new_folder()
                                .into_iter()
                                .find(|e| e.folder && !before_ids.contains(&e.id))
                                .map(|e| e.id)
                            {
                                selected_id.set(Some(new_id.clone()));
                                reveal_id.set(Some(new_id));
                            }
                        },
                    )
                    .test_id("ext-new-folder-btn"),
                )
                .child(
                    choice(
                        Some(IconName::SeparatorVertical),
                        move || SharedString::from(tr("新建分隔符", "New divider")),
                        false,
                        false,
                        move || {
                            add_menu_open.set(false);
                            let before_list = get_exts_new_sep();
                            let before_ids: std::collections::HashSet<String> = before_list
                                .iter()
                                .filter(|e| e.separator)
                                .map(|e| e.id.clone())
                                .collect();
                            let anchor = selected_id.get_untracked().filter(|sid| {
                                before_list.iter().any(|e| {
                                    &e.id == sid
                                        && (e.separator || (e.enabled && e.error.is_none()))
                                })
                            });
                            on_change_sep("separator", anchor.as_deref().unwrap_or(""), true);
                            search.set(String::new());
                            if let Some(new_id) = get_exts_new_sep()
                                .into_iter()
                                .find(|e| e.separator && !before_ids.contains(&e.id))
                                .map(|e| e.id)
                            {
                                selected_id.set(Some(new_id.clone()));
                                reveal_id.set(Some(new_id));
                            }
                        },
                    )
                    .test_id("ext-new-separator-btn"),
                ),
        );

    let toolbar = view()
        .gap(px(12.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .flex_wrap()
                .child(add_menu)
                .child(toolbar_icon_button(
                    IconName::Folder,
                    move || SharedString::from(tr("打开扩展目录", "Open folder")),
                    false,
                    move || {
                        backend_folder.open_folder();
                    },
                ))
                .child(toolbar_icon_button(
                    IconName::CloudDownload,
                    move || t_owned("更新所有云端扩展"),
                    move || !has_online() || inst_update_busy.is_busy(),
                    move || inst_update_all.prepare_update_all(),
                ))
                .child(toolbar_icon_button(
                    IconName::RotateCcw,
                    move || t_owned("重新加载本地扩展"),
                    false,
                    move || on_change_reload("refresh", "", true),
                ))
                .child(view().flex_1())
                .child(inst_bar.add_popover(false))
                .child(
                    button()
                        .h(px(32.0))
                        .px_3()
                        .rounded(px(8.0))
                        .bg(move || theme().primary)
                        .hover(|s| s.opacity(0.90))
                        .active(|s| s.opacity(0.80))
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .accessibility_label(move || {
                            Some(SharedString::from(tr("获取扩展", "Get extensions")))
                        })
                        .on_press(|| {
                            let url = if crate::i18n::english() {
                                "https://mioclip.github.io/extensions/"
                            } else {
                                "https://mioclip.github.io/zh/extensions/"
                            };
                            drop(open_url(url));
                        })
                        .child(icon(IconName::Layers, 14.0, 2.0, move || {
                            theme().primary_foreground
                        }))
                        .child(
                            text(|| SharedString::from(tr("获取扩展", "Get extensions")))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().primary_foreground),
                        ),
                ),
        )
        .child(
            view().flex_row().child(
                input()
                    .test_id("ext-search")
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(36.0))
                    .rounded_md()
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().card)
                    .px_3()
                    .text_size(px(13.0))
                    .text_color(move || theme().foreground)
                    .placeholder_color(Hsla::from(rgb(0x8E8E93)))
                    .placeholder(|| t_owned("搜索名称或扩展 ID").to_string())
                    .value(move || search.get())
                    .on_change(move |v: &str| search.set(v.to_owned())),
            ),
        );

    let get_exts_body = params.get_extensions.clone();
    let get_exts_modal = params.get_extensions;
    let backend_rows = params.backend.clone();
    let backend_modal = params.backend.clone();
    let inst_rows = params.installer.clone();
    let inst_modal = params.installer.clone();
    let on_change_rows = params.on_change.clone();
    let on_change_modal = params.on_change.clone();
    let inst_drag_enter = params.installer.clone();
    let inst_drag_leave = params.installer.clone();
    let inst_drop = params.installer.clone();

    let inst_hover = params.installer.clone();

    let settings_modal = extension_settings_modal(
        get_exts_modal,
        backend_modal,
        inst_modal,
        params.on_refresh_snapshot.clone(),
        picker_state,
        settings_modal_id,
        drafts,
        option_error,
        delete_target,
        on_change_modal,
    );

    view()
        .test_id("extension-drop")
        .min_h(px(410.0))
        .rounded(px(12.0))
        .style_with(move |s| {
            if inst_hover.hover.get() {
                s.border_1()
                    .border_color(move || theme().primary.opacity(0.45))
                    .bg(move || theme().primary.opacity(0.05))
            } else {
                s
            }
        })
        .gap(px(12.0))
        .on_file_drag_enter(move |ev: &FileDragEvent| {
            let valid = ev.uris.len() + ev.links.len() == 1
                && (ev.uris.iter().any(|u| {
                    let c = u.split('?').next().unwrap_or(u).to_ascii_lowercase();
                    c.ends_with(".mioclipextz")
                        || c.ends_with(".popclipextz")
                        || c.ends_with(".zip")
                }) || ev.links.iter().any(|l| {
                    let lower = l.to_ascii_lowercase();
                    lower.starts_with("http://") || lower.starts_with("https://")
                }));
            if valid {
                inst_drag_enter.hover.set(true);
            }
        })
        .on_file_drag_leave(move |_: &()| inst_drag_leave.hover.set(false))
        .on_file_drop(move |ev: &FileDropEvent| inst_drop.handle_dropped_uris(&ev.uris, &ev.links))
        .child(toolbar)
        .child(params.installer.status_strip())
        .child(dynamic(move || {
            let all = get_exts_body();
            let q = search.get().trim().to_ascii_lowercase();
            let collapsed = collapsed_folders.get();
            let inactive_collapsed = disabled_collapsed.get();
            let _ = crate::i18n::language();
            let _ = &backend_rows;
            let _ = &inst_rows;
            let drag_state = drag_state.clone();
            let on_change_rows = on_change_rows.clone();
            untracked(move || {
                let searching = !q.is_empty();
                let all_rc = Rc::new(all.clone());

                if searching {
                    let rows: Vec<TreeRow> = all
                        .iter()
                        .filter(|item| {
                            !item.separator
                                && (t_owned(&item.name).to_ascii_lowercase().contains(&q)
                                    || item.name.to_ascii_lowercase().contains(&q)
                                    || item.id.to_ascii_lowercase().contains(&q)
                                    || item
                                        .description
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_ascii_lowercase()
                                        .contains(&q))
                        })
                        .map(|item| TreeRow {
                            item: item.clone(),
                            depth: 0,
                            collapsed: false,
                        })
                        .collect();

                    if rows.is_empty() {
                        return style_card_surface(view())
                            .px_3()
                            .child(
                                text(|| t_owned("没有匹配的扩展"))
                                    .py_6()
                                    .text_size(px(13.0))
                                    .text_color(text_muted),
                            )
                            .into_element();
                    }

                    let rows_rc = Rc::new(rows);
                    let mut card = style_card_surface(view())
                        .test_id("extensions-enabled")
                        .px(px(6.0))
                        .py(px(6.0))
                        .gap(px(1.0));
                    for (row_idx, row) in rows_rc.iter().enumerate() {
                        card = card.child(render_extension_row(RowCtx {
                            row: row.clone(),
                            all_rows: rows_rc.clone(),
                            all_extensions: all_rc.clone(),
                            row_idx,
                            searchable_flat: true,
                            draggable: false,
                            picker_state,
                            drag_state: drag_state.clone(),
                            collapsed_folders,
                            selected_id,
                            reveal_id,
                            settings_modal_id,
                            drafts,
                            option_error,
                            delete_target,
                            on_change: on_change_rows.clone(),
                        }));
                    }
                    return card.into_element();
                }

                let active_roots: Vec<&ExtensionItem> = all
                    .iter()
                    .filter(|item| {
                        item.parent_folder.is_none()
                            && (item.separator || (item.enabled && item.error.is_none()))
                    })
                    .collect();
                let inactive_roots: Vec<&ExtensionItem> = all
                    .iter()
                    .filter(|item| {
                        item.parent_folder.is_none()
                            && !item.separator
                            && (!item.enabled || item.error.is_some())
                    })
                    .collect();
                let inactive_count = inactive_roots.len();
                let enabled_rows = Rc::new(flatten_roots(&all, active_roots, &collapsed));
                let disabled_rows = Rc::new(flatten_roots(&all, inactive_roots, &collapsed));

                let active_count = all
                    .iter()
                    .filter(|e| !e.separator && !e.folder && e.enabled && e.error.is_none())
                    .count();

                let mut active_card = style_card_surface(view())
                    .test_id("extensions-enabled")
                    .px(px(6.0))
                    .py(px(6.0))
                    .gap(px(1.0));
                if enabled_rows.is_empty() {
                    active_card = active_card.child(
                        text(|| t_owned("暂无已启用的扩展，开启下方开关即可在工具条中使用"))
                            .py_5()
                            .px_2()
                            .text_size(px(12.5))
                            .text_color(text_muted),
                    );
                } else {
                    for (row_idx, row) in enabled_rows.iter().enumerate() {
                        active_card = active_card.child(render_extension_row(RowCtx {
                            row: row.clone(),
                            all_rows: enabled_rows.clone(),
                            all_extensions: all_rc.clone(),
                            row_idx,
                            searchable_flat: false,
                            draggable: true,
                            picker_state,
                            drag_state: drag_state.clone(),
                            collapsed_folders,
                            selected_id,
                            reveal_id,
                            settings_modal_id,
                            drafts,
                            option_error,
                            delete_target,
                            on_change: on_change_rows.clone(),
                        }));
                    }
                }

                let mut container = view().gap(px(14.0)).child(
                    view()
                        .gap(px(6.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_1()
                                .child(
                                    text(SharedString::from(format!(
                                        "{} · {active_count}",
                                        t_owned("已启用"),
                                    )))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().muted_foreground),
                                )
                                .child(
                                    text(|| {
                                        SharedString::from(tr(
                                            "拖动调整顺序或拖入文件夹",
                                            "Drag to reorder or nest into folders",
                                        ))
                                    })
                                    .text_size(px(11.0))
                                    .text_color(move || theme().muted_foreground.opacity(0.8)),
                                ),
                        )
                        .child(active_card),
                );

                if !disabled_rows.is_empty() {
                    let toggle_btn = button()
                        .test_id("extensions-disabled-toggle")
                        .accessibility_label(move || {
                            Some(SharedString::from(format!(
                                "{} · {inactive_count}",
                                t_owned("未启用")
                            )))
                        })
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .px_1()
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .bg(rgb(0x000000).opacity(0.0))
                        .hover(|s| s.bg(move || theme().muted.opacity(0.5)))
                        .on_press(move || {
                            disabled_collapsed.update(|v| *v = !*v);
                        })
                        .child(icon(
                            if inactive_collapsed {
                                IconName::ChevronRight
                            } else {
                                IconName::ChevronDown
                            },
                            12.0,
                            2.0,
                            text_muted,
                        ))
                        .child(
                            text(SharedString::from(format!(
                                "{} · {inactive_count}",
                                t_owned("未启用"),
                            )))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().muted_foreground),
                        );

                    let mut inactive_section = view()
                        .gap(px(6.0))
                        .child(view().flex_row().items_center().child(toggle_btn));
                    if !inactive_collapsed {
                        let mut inactive_card = style_card_surface(view())
                            .test_id("extensions-disabled")
                            .px(px(6.0))
                            .py(px(6.0))
                            .gap(px(1.0));
                        for (row_idx, row) in disabled_rows.iter().enumerate() {
                            inactive_card = inactive_card.child(render_extension_row(RowCtx {
                                row: row.clone(),
                                all_rows: disabled_rows.clone(),
                                all_extensions: all_rc.clone(),
                                row_idx,
                                searchable_flat: false,
                                draggable: false,
                                picker_state,
                                drag_state: drag_state.clone(),
                                collapsed_folders,
                                selected_id,
                                reveal_id,
                                settings_modal_id,
                                drafts,
                                option_error,
                                delete_target,
                                on_change: on_change_rows.clone(),
                            }));
                        }
                        inactive_section = inactive_section.child(inactive_card);
                    }
                    container = container.child(inactive_section);
                }

                container.into_element()
            })
        }))
        .child(settings_modal)
        .child(picker_modal)
        .child(delete_modal)
}
