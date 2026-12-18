//! Expandable extension description and typed option form.

use std::{collections::HashMap, rc::Rc};

use nsh_base::{SelectItem, theme};
use nsh_core::{element::input, prelude::*};

use crate::{
    backend::{AppBackend, ExtensionField, ExtensionItem},
    i18n::t_owned,
    ui::{
        controls::{SegmentedOption, apple_segmented, apple_select, choice, setting_row},
        icons::IconName,
        installer::InstallerController,
        surface::{text_muted, text_primary},
    },
};

pub(super) fn render_options_panel(
    ext: ExtensionItem,
    backend: Rc<dyn AppBackend>,
    installer: InstallerController,
    _expanded_id: Signal<Option<String>>,
    drafts: Signal<HashMap<String, String>>,
    option_error: Signal<Option<String>>,
    on_change: crate::ui::ChangeCallback,
) -> View {
    let desc_raw = ext
        .description
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&ext.id);
    let mut box_view = view().gap_3().child(
        text(t_owned(desc_raw))
            .text_size(px(13.0))
            .text_color(text_muted),
    );

    for field in &ext.fields {
        box_view = box_view.child(render_option_field(
            field.clone(),
            backend.clone(),
            installer.clone(),
            drafts,
        ));
    }

    box_view = box_view.child(when(
        move || option_error.get().is_some(),
        move || {
            text(move || option_error.get().unwrap_or_default())
                .text_size(px(11.5))
                .text_color(move || theme().destructive)
        },
    ));

    let ext_save = ext;
    box_view = box_view.child(when(
        move || !drafts.get().is_empty(),
        move || {
            let ext_for_save = ext_save.clone();
            let on_save = on_change.clone();
            view()
                .flex_row()
                .gap_2()
                .child(choice(
                    None,
                    || t_owned("保存设置"),
                    true,
                    false,
                    move || {
                        let cur = drafts.get_untracked();
                        if let Ok(payload) = serde_json::to_string(&(ext_for_save.id.clone(), cur))
                        {
                            on_save("options", &payload, true);
                            option_error.set(None);
                            drafts.set(HashMap::new());
                        } else {
                            option_error.set(Some(t_owned("保存失败").to_string()));
                        }
                    },
                ))
                .child(choice(
                    None,
                    || t_owned("取消更改"),
                    false,
                    false,
                    move || {
                        option_error.set(None);
                        drafts.set(HashMap::new());
                    },
                ))
        },
    ));

    box_view
}

fn render_option_field(
    field: ExtensionField,
    backend: Rc<dyn AppBackend>,
    installer: InstallerController,
    drafts: Signal<HashMap<String, String>>,
) -> View {
    let fid = field.id.clone();
    let label_str: SharedString = t_owned(&field.label);
    let hint_text = field.hint.clone();

    if field.kind == "toggle" {
        let fid_get = fid.clone();
        let fid_set = fid;
        let default_v = field.value.unwrap_or_else(|| "0".to_owned());
        let detail = hint_text.as_deref().map(t_owned).unwrap_or_default();
        return view().gap_2().child(setting_row(
            label_str,
            detail,
            move || {
                drafts
                    .get()
                    .get(&fid_get)
                    .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                    .unwrap_or_else(|| default_v == "1" || default_v.eq_ignore_ascii_case("true"))
            },
            move |checked| {
                drafts.update(|m| {
                    m.insert(fid_set.clone(), if checked { "1" } else { "0" }.to_owned());
                });
            },
        ));
    }

    let mut col = view().gap_2().child(
        text(label_str.clone())
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_primary),
    );

    if let Some(hint) = &hint_text {
        col = col.child(
            text(t_owned(hint))
                .text_size(px(12.0))
                .text_color(text_muted),
        );
    }

    match field.kind.as_str() {
        "heading" => col,

        "choice" => {
            let choices = field.choices.unwrap_or_default();
            if choices.is_empty() {
                return col;
            }
            let use_segmented = choices.len() <= 4
                && choices
                    .iter()
                    .all(|c| t_owned(&c.label).chars().count() <= 12);
            let fid_get = fid.clone();
            let fid_set = fid;
            let default_v = field.value.unwrap_or_default();

            let control: AnyElement = if use_segmented {
                let opts: Vec<SegmentedOption> = choices
                    .into_iter()
                    .map(|c| SegmentedOption::new(c.value, t_owned(&c.label)))
                    .collect();
                apple_segmented(
                    true,
                    None,
                    opts,
                    move || {
                        SharedString::from(
                            drafts
                                .get()
                                .get(&fid_get)
                                .cloned()
                                .unwrap_or_else(|| default_v.clone()),
                        )
                    },
                    || false,
                    move |next| {
                        drafts.update(|m| {
                            m.insert(fid_set.clone(), next.to_owned());
                        });
                    },
                )
                .into_element()
            } else {
                let items: Vec<SelectItem> = choices
                    .into_iter()
                    .map(|c| SelectItem::new(c.value, t_owned(&c.label)))
                    .collect();
                apple_select(
                    items,
                    move || {
                        SharedString::from(
                            drafts
                                .get()
                                .get(&fid_get)
                                .cloned()
                                .unwrap_or_else(|| default_v.clone()),
                        )
                    },
                    label_str,
                    false,
                    None,
                    move |next| {
                        drafts.update(|m| {
                            m.insert(fid_set.clone(), next.to_owned());
                        });
                    },
                )
                .into_element()
            };

            col.child(control)
        }

        "path" => {
            let fid_get = fid.clone();
            let fid_set = fid.clone();
            let fid_browse = fid;
            let default_v = field.value.unwrap_or_default();
            let filters_json = serde_json::to_string(&field.filters.unwrap_or_default())
                .unwrap_or_else(|_| "[]".to_owned());
            col.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        input()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(36.0))
                            .px_3()
                            .rounded_md()
                            .border_1()
                            .border_color(move || theme().border)
                            .bg(move || theme().background)
                            .text_color(text_primary)
                            .label(label_str)
                            .value(move || {
                                drafts
                                    .get()
                                    .get(&fid_get)
                                    .cloned()
                                    .unwrap_or_else(|| default_v.clone())
                            })
                            .on_change(move |v: &str| {
                                drafts.update(|m| {
                                    m.insert(fid_set.clone(), v.to_owned());
                                });
                            }),
                    )
                    .child(choice(
                        Some(IconName::Folder),
                        || t_owned("浏览"),
                        false,
                        false,
                        move || {
                            let b = backend.clone();
                            let flt = filters_json.clone();
                            let fkey = fid_browse.clone();
                            installer.spawn_shell_task(async move {
                                let picked = b.pick_file_path(flt).await;
                                let trimmed = picked.trim();
                                if !trimmed.is_empty()
                                    && let Some(mut map) = untracked(|| drafts.try_get())
                                {
                                    map.insert(fkey, trimmed.to_owned());
                                    let _ = drafts.try_set(map);
                                }
                            });
                        },
                    )),
            )
        }

        "secret" => {
            let fid_get = fid.clone();
            let fid_set = fid.clone();
            let fid_clear = fid.clone();
            let fid_hint = fid;
            let configured = field.configured;
            let mut row = view().flex_row().items_center().gap_2().child(
                input()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(36.0))
                    .px_3()
                    .rounded_md()
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().background)
                    .text_color(text_primary)
                    .masked(true)
                    .placeholder(move || {
                        if configured {
                            t_owned("已配置（留空保持不变，输入新值覆盖）").to_string()
                        } else {
                            t_owned("输入密钥...").to_string()
                        }
                    })
                    .label(label_str)
                    .value(move || drafts.get().get(&fid_get).cloned().unwrap_or_default())
                    .on_change(move |v: &str| {
                        let val = v.to_owned();
                        drafts.update(|m| {
                            if val.is_empty() {
                                m.remove(&fid_set);
                            } else {
                                m.insert(fid_set.clone(), val);
                            }
                        });
                    }),
            );
            if configured {
                row = row.child(choice(
                    None,
                    || t_owned("清除"),
                    false,
                    false,
                    move || {
                        drafts.update(|m| {
                            m.insert(fid_clear.clone(), String::new());
                        });
                    },
                ));
            }
            let clear_notice = when(
                move || configured && drafts.get().get(&fid_hint).is_some_and(|v| v.is_empty()),
                || {
                    text(|| t_owned("已标记清除，保存设置后生效。"))
                        .text_size(px(11.5))
                        .text_color(text_muted)
                },
            );
            col.child(row).child(clear_notice)
        }

        "multiline" => {
            let fid_get = fid.clone();
            let fid_set = fid;
            let default_v = field.value.unwrap_or_default();
            col.child(
                input()
                    .min_h(px(36.0))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().background)
                    .text_color(text_primary)
                    .multiline(true)
                    .label(label_str)
                    .value(move || {
                        drafts
                            .get()
                            .get(&fid_get)
                            .cloned()
                            .unwrap_or_else(|| default_v.clone())
                    })
                    .on_change(move |v: &str| {
                        drafts.update(|m| {
                            m.insert(fid_set.clone(), v.to_owned());
                        });
                    }),
            )
        }

        _ => {
            let fid_get = fid.clone();
            let fid_set = fid;
            let default_v = field.value.unwrap_or_default();
            col.child(
                input()
                    .min_h(px(36.0))
                    .px_3()
                    .rounded_md()
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().background)
                    .text_color(text_primary)
                    .label(label_str)
                    .value(move || {
                        drafts
                            .get()
                            .get(&fid_get)
                            .cloned()
                            .unwrap_or_else(|| default_v.clone())
                    })
                    .on_change(move |v: &str| {
                        drafts.update(|m| {
                            m.insert(fid_set.clone(), v.to_owned());
                        });
                    }),
            )
        }
    }
}
