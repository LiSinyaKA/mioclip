//! Extension Center page matching `src/ui/ExtensionList.tsx`.

use std::{collections::HashMap, rc::Rc};

use nsh_base::{button, theme};
use nsh_core::{element::input, prelude::*};

use crate::{
    backend::{AppBackend, ExtensionItem},
    i18n::{english, t_owned, tr},
    ui::{
        action_bar::custom_text_caption,
        controls::{choice, modal_dialog, toolbar_icon_button},
        icon_picker::{IconPickerState, icon_picker_dialog},
        icons::{IconName, icon, resolve_icon_name, svg_icon, valid_inline_svg},
        installer::{InstallerController, format_bilingual_error},
        surface::{style_card_surface, text_muted, text_primary},
    },
};

mod options;
mod row;

use row::{RowCtx, render_extension_row};

#[derive(Clone)]
pub(super) struct DragReorderState {
    dragging_id: Signal<Option<String>>,
    hover_enabled_idx: Signal<Option<usize>>,
}

impl DragReorderState {
    fn new() -> Self {
        Self {
            dragging_id: signal(None),
            hover_enabled_idx: signal(None),
        }
    }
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
            theme().primary
        } else {
            theme().muted_foreground
        }
    };

    if let Some(svg_raw) = valid_inline_svg(Some(raw_icon)) {
        return svg_icon(svg_raw.to_owned(), size, tone).into_element();
    }
    if let Some(cap) = custom_text_caption(Some(raw_icon)) {
        let txt = SharedString::from(cap);
        return text(txt)
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_primary)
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
            .text_color(text_muted)
            .into_element();
    }
    if lower == "text" || lower == "none" {
        return text("Aa")
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_muted)
            .into_element();
    }
    let fallback_icon = if ext.separator {
        IconName::MoreHorizontal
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
}

pub fn extensions_page<F>(params: ExtensionListParams<F>) -> impl IntoElement
where
    F: Fn() -> Vec<ExtensionItem> + Clone + 'static,
{
    let search = signal(String::new());
    let expanded_id = signal(None::<String>);
    let drafts = signal(HashMap::<String, String>::new());
    let option_error = signal(None::<String>);
    let delete_target = signal(None::<(String, String)>);
    let deleting = signal(false);
    let delete_error = signal(None::<String>);
    let drag_state = DragReorderState::new();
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
                                                if untracked(|| expanded_id.try_get())
                                                    .flatten()
                                                    .as_deref()
                                                    == Some(id_cmp.as_str())
                                                {
                                                    let _ = expanded_id.try_set(None);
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
    let has_online = move || {
        get_exts_online()
            .iter()
            .any(|e| !e.builtin && !e.separator && e.online)
    };

    let inst_bar = params.installer.clone();
    let inst_update_all = params.installer.clone();
    let inst_update_busy = params.installer.clone();
    let on_change_sep = params.on_change.clone();
    let on_change_reload = params.on_change.clone();
    let backend_folder = params.backend.clone();

    let toolbar = view()
        .gap(px(12.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .flex_wrap()
                .child(inst_bar.add_popover(false))
                .child(toolbar_icon_button(
                    IconName::SeparatorVertical,
                    move || SharedString::from(tr("添加分隔线", "Add divider")),
                    false,
                    move || {
                        on_change_sep("separator", "", true);
                        search.set(String::new());
                    },
                ))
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
                            Some(SharedString::from(tr(
                                "打开扩展市场",
                                "Extension marketplace",
                            )))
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
                            text(|| {
                                SharedString::from(tr("打开扩展市场", "Extension marketplace"))
                            })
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

    let get_exts_body = params.get_extensions;
    let backend_rows = params.backend.clone();
    let inst_rows = params.installer.clone();
    let on_change_rows = params.on_change.clone();
    let inst_drag_enter = params.installer.clone();
    let inst_drag_leave = params.installer.clone();
    let inst_drop = params.installer.clone();

    let inst_hover = params.installer.clone();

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
            let _ = crate::i18n::language();
            let backend_rows = backend_rows.clone();
            let inst_rows = inst_rows.clone();
            let drag_state = drag_state.clone();
            let on_change_rows = on_change_rows.clone();
            untracked(move || {
                let searching = !q.is_empty();

                let mut enabled_items: Vec<(usize, ExtensionItem)> = Vec::new();
                let mut disabled_items: Vec<(usize, ExtensionItem)> = Vec::new();
                let mut enabled_full_indices: Vec<usize> = Vec::new();

                for (full_idx, item) in all.iter().enumerate() {
                    if item.enabled && item.error.is_none() {
                        enabled_full_indices.push(full_idx);
                    }
                    if searching
                        && !t_owned(&item.name).to_ascii_lowercase().contains(&q)
                        && !item.name.to_ascii_lowercase().contains(&q)
                        && !item.id.to_ascii_lowercase().contains(&q)
                        && !item
                            .description
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(&q)
                    {
                        continue;
                    }
                    if item.enabled && item.error.is_none() {
                        enabled_items.push((full_idx, item.clone()));
                    } else {
                        disabled_items.push((full_idx, item.clone()));
                    }
                }

                if searching && enabled_items.is_empty() && disabled_items.is_empty() {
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

                let enabled_full_rc = Rc::new(enabled_full_indices);
                let sortable_enabled = !searching && enabled_items.len() > 1;
                let enabled_action_count =
                    enabled_items.iter().filter(|(_, e)| !e.separator).count();

                let mut wrapper = view().gap(px(14.0));

                if !searching || !enabled_items.is_empty() {
                    let mut card = style_card_surface(view())
                        .test_id("extensions-enabled")
                        .px_3();
                    if enabled_items.is_empty() {
                        card = card.child(
                            text(|| t_owned("暂无已启用的扩展，开启下方开关即可在工具条中使用"))
                                .py_5()
                                .text_size(px(12.5))
                                .text_color(text_muted),
                        );
                    } else {
                        for (enabled_pos, (full_idx, ext)) in enabled_items.iter().enumerate() {
                            card = card.child(render_extension_row(RowCtx {
                                ext: ext.clone(),
                                row_idx: enabled_pos,
                                enabled_pos: Some(enabled_pos),
                                full_idx: *full_idx,
                                enabled_full_indices: enabled_full_rc.clone(),
                                sortable: sortable_enabled,
                                backend: backend_rows.clone(),
                                installer: inst_rows.clone(),
                                picker_state,
                                drag_state: drag_state.clone(),
                                expanded_id,
                                drafts,
                                option_error,
                                delete_target,
                                on_change: on_change_rows.clone(),
                            }));
                        }
                    }

                    wrapper = wrapper.child(
                        view()
                            .gap(px(6.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .px_1()
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(view().w(px(6.0)).h(px(6.0)).rounded_full().bg(
                                                move || {
                                                    theme()
                                                        .color("success")
                                                        .unwrap_or_else(|| theme().primary)
                                                },
                                            ))
                                            .child(
                                                text(SharedString::from(format!(
                                                    "{} · {enabled_action_count}",
                                                    t_owned("已启用"),
                                                )))
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || theme().muted_foreground),
                                            ),
                                    )
                                    .child(sortable_enabled.then(|| {
                                        text(|| t_owned("拖动调整工具条顺序"))
                                            .text_size(px(11.0))
                                            .text_color(move || {
                                                theme().muted_foreground.opacity(0.8)
                                            })
                                    })),
                            )
                            .child(card),
                    );
                }

                if !disabled_items.is_empty() {
                    let disabled_len = disabled_items.len();
                    let mut card = style_card_surface(view())
                        .test_id("extensions-disabled")
                        .px_3();
                    for (idx, (full_idx, ext)) in disabled_items.iter().enumerate() {
                        card = card.child(render_extension_row(RowCtx {
                            ext: ext.clone(),
                            row_idx: idx,
                            enabled_pos: None,
                            full_idx: *full_idx,
                            enabled_full_indices: enabled_full_rc.clone(),
                            sortable: false,
                            backend: backend_rows.clone(),
                            installer: inst_rows.clone(),
                            picker_state,
                            drag_state: drag_state.clone(),
                            expanded_id,
                            drafts,
                            option_error,
                            delete_target,
                            on_change: on_change_rows.clone(),
                        }));
                    }

                    wrapper = wrapper.child(
                        view()
                            .gap(px(6.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .px_1()
                                    .pt(px(2.0))
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                view().w(px(6.0)).h(px(6.0)).rounded_full().bg(
                                                    move || theme().muted_foreground.opacity(0.4),
                                                ),
                                            )
                                            .child(
                                                text(SharedString::from(format!(
                                                    "{} · {disabled_len}",
                                                    t_owned("未启用"),
                                                )))
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || theme().muted_foreground),
                                            ),
                                    ),
                            )
                            .child(card),
                    );
                }

                wrapper.into_element()
            })
        }))
        .child(picker_modal)
        .child(delete_modal)
}
