//! Rule subscription management section & dialogs matching `src/ui/RuleSubscriptions.tsx`.

use std::{collections::HashSet, rc::Rc};

use nsh_base::{PopoverEvent, button, popover, theme};
use nsh_core::{
    file_dialog::FileFilter,
    picker::{FilePickRequest, PickedStatus},
    prelude::*,
};

use crate::{
    backend::{AppBackend, RuleSubscriptionView, SubProbePreview},
    i18n::{t_owned, tr},
    ui::{
        controls::choice,
        icons::{IconName, icon},
        surface::{apple_card, text_muted, text_primary},
    },
};

mod card;
mod dialogs;

use card::render_sub_card;

pub const OFFICIAL_RULES_URL: &str =
    "https://raw.githubusercontent.com/mioclip/mioclip-rules/main/rules/official.json";
pub const OFFICIAL_RULES_REPO_URL: &str = "https://github.com/mioclip/mioclip-rules";
const MAX_RULE_FILE_BYTES: usize = 2 * 1024 * 1024;

pub fn parse_error_info(raw: &str) -> (Option<String>, String) {
    let trimmed = raw.trim();
    if let Some(after_open) = trimmed.strip_prefix('[')
        && let Some((code, rest)) = after_open.split_once(']')
    {
        let code_trimmed = code.trim();
        if !code_trimmed.is_empty() {
            return (Some(code_trimmed.to_owned()), rest.trim().to_owned());
        }
    }
    (None, trimmed.to_owned())
}

pub(super) fn format_mode_label(mode: Option<&str>) -> Option<SharedString> {
    match mode? {
        "disabled" => Some(t_owned("完全静默")),
        "pure_uia" => Some(t_owned("无感取词")),
        "aggressive" => Some(t_owned("剪贴板增强")),
        _ => None,
    }
}

fn initial_preview_selection(sub: &RuleSubscriptionView) -> HashSet<String> {
    sub.rules
        .iter()
        .filter(|r| r.status == "supported" && r.enabled)
        .map(|r| r.id.clone())
        .collect()
}

#[derive(Clone)]
pub struct RuleSubscriptionController {
    owner: Owner,
    backend: Rc<dyn AppBackend>,
    on_refresh: Rc<dyn Fn()>,
    on_open_about: Rc<dyn Fn()>,
    pub menu_open: Signal<bool>,
    pub busy: Signal<bool>,
    pub syncing_id: Signal<Option<String>>,
    pub drop_hover: Signal<bool>,
    pub message: Signal<Option<(bool, String)>>,
    pub add_open: Signal<bool>,
    pub add_url: Signal<String>,
    pub add_error: Signal<Option<String>>,
    pub preview: Signal<Option<SubProbePreview>>,
    pub preview_selected: Signal<HashSet<String>>,
    pub edit_target: Signal<Option<(String, String, String)>>, // (id, name, url)
    pub edit_busy: Signal<bool>,
    pub edit_error: Signal<Option<String>>,
    pub compat_target: Signal<Option<RuleSubscriptionView>>,
    pub delete_target: Signal<Option<(String, String)>>, // (id, name)
    pub expanded_subs: Signal<HashSet<String>>,
}

impl RuleSubscriptionController {
    pub fn new(
        backend: Rc<dyn AppBackend>,
        on_refresh: impl Fn() + 'static,
        on_open_about: impl Fn() + 'static,
    ) -> Self {
        Self {
            owner: Owner::current(),
            backend,
            on_refresh: Rc::new(on_refresh),
            on_open_about: Rc::new(on_open_about),
            menu_open: signal(false),
            busy: signal(false),
            syncing_id: signal(None),
            drop_hover: signal(false),
            message: signal(None),
            add_open: signal(false),
            add_url: signal(String::new()),
            add_error: signal(None),
            preview: signal(None),
            preview_selected: signal(HashSet::new()),
            edit_target: signal(None),
            edit_busy: signal(false),
            edit_error: signal(None),
            compat_target: signal(None),
            delete_target: signal(None),
            expanded_subs: signal(HashSet::new()),
        }
    }

    fn spawn_task(&self, fut: impl std::future::Future<Output = ()> + 'static) {
        self.owner.run(|| {
            spawn(fut);
        });
    }

    pub fn open_link_prompt(&self, initial_url: Option<String>) {
        self.menu_open.set(false);
        self.message.set(None);
        self.add_error.set(None);
        self.add_url.set(initial_url.unwrap_or_default());
        self.add_open.set(true);
    }

    pub fn restore_official(&self) {
        if self.busy.get_untracked() {
            return;
        }
        self.probe_source("url", OFFICIAL_RULES_URL.to_owned());
    }

    pub fn choose_local_file(&self) {
        if self.busy.get_untracked() {
            return;
        }
        let me = self.clone();
        self.menu_open.set(false);
        self.message.set(None);
        self.spawn_task(async move {
            let req = FilePickRequest::new(false, 1)
                .filter(FileFilter::new("MioClip Rules", ["miocliprules", "json"]));
            let picked = pick_files(req).await;
            let Some(file) = picked.into_iter().next() else {
                return;
            };
            if file.status != PickedStatus::Read || file.data.len() > MAX_RULE_FILE_BYTES {
                let _ = me.message.try_set(Some((
                    true,
                    tr("规则文件过大", "Rule file is too large").to_owned(),
                )));
                return;
            }
            match std::str::from_utf8(&file.data) {
                Ok(raw_json) => me.probe_source("file", raw_json.to_owned()),
                Err(_) => {
                    let _ = me.message.try_set(Some((
                        true,
                        tr("规则文件必须为 UTF-8 文本", "Rule file must be UTF-8 text").to_owned(),
                    )));
                }
            }
        });
    }

    pub fn submit_add_url(&self) {
        if self.busy.get_untracked() {
            return;
        }
        let url = self.add_url.get_untracked().trim().to_owned();
        if url.is_empty() {
            self.add_error.set(Some(
                tr("请输入订阅链接", "Enter a subscription URL").to_owned(),
            ));
            return;
        }
        let me = self.clone();
        self.busy.set(true);
        self.add_error.set(None);
        self.spawn_task(async move {
            let res = me.backend.probe_subscription("url".to_owned(), url).await;
            let _ = me.busy.try_set(false);
            match res {
                Ok(prev) => {
                    let ids = initial_preview_selection(&prev.subscription);
                    let _ = me.preview_selected.try_set(ids);
                    let _ = me.add_open.try_set(false);
                    let _ = me.add_url.try_set(String::new());
                    let _ = me.add_error.try_set(None);
                    let _ = me.preview.try_set(Some(prev));
                }
                Err(err) => {
                    let _ = me.add_error.try_set(Some(err));
                }
            }
        });
    }

    pub fn submit_edit_url(&self, sub_id: String, raw_url: String) {
        if self.edit_busy.get_untracked() {
            return;
        }
        let next_url = raw_url.trim().to_owned();
        if next_url.is_empty() {
            self.edit_error.set(Some(
                tr("请输入订阅链接", "Enter a subscription URL").to_owned(),
            ));
            return;
        }
        let me = self.clone();
        self.edit_busy.set(true);
        self.edit_error.set(None);
        self.spawn_task(async move {
            let res = me
                .backend
                .mutate_subscription("setUrl".to_owned(), sub_id, next_url, true)
                .await;
            let _ = me.edit_busy.try_set(false);
            match res {
                Ok(()) => {
                    let _ = me.edit_target.try_set(None);
                    let _ = me.edit_error.try_set(None);
                    (me.on_refresh)();
                }
                Err(err) => {
                    let _ = me.edit_error.try_set(Some(err));
                }
            }
        });
    }

    pub fn probe_source(&self, kind: &str, value: String) {
        if self.busy.get_untracked() {
            return;
        }
        let me = self.clone();
        let kind_owned = kind.to_owned();
        let _ = self.busy.try_set(true);
        let _ = self.message.try_set(None);
        self.spawn_task(async move {
            let res = me.backend.probe_subscription(kind_owned, value).await;
            let _ = me.busy.try_set(false);
            match res {
                Ok(prev) => {
                    let ids = initial_preview_selection(&prev.subscription);
                    let _ = me.preview_selected.try_set(ids);
                    let _ = me.preview.try_set(Some(prev));
                }
                Err(err) => {
                    let _ = me.message.try_set(Some((true, err)));
                }
            }
        });
    }

    pub fn confirm_preview(&self, accept: bool) {
        let Some(prev) = self.preview.get_untracked() else {
            return;
        };
        let selected: Vec<String> = self.preview_selected.get_untracked().into_iter().collect();
        self.preview.set(None);
        let payload = if accept {
            serde_json::to_string(&selected).unwrap_or_else(|_| "[]".to_owned())
        } else {
            String::new()
        };
        let err = self
            .backend
            .confirm_subscription(prev.ticket, payload, accept);
        if !err.is_empty() {
            self.message.set(Some((true, err)));
        } else if accept {
            self.message.set(Some((
                false,
                tr(
                    format!("已订阅 {}", prev.subscription.name).as_str(),
                    format!("Subscribed to {}", prev.subscription.name).as_str(),
                )
                .to_owned(),
            )));
            (self.on_refresh)();
        }
    }

    pub fn sync(&self, sub_id: &str, force: bool) {
        if self.syncing_id.get_untracked().is_some() {
            return;
        }
        let me = self.clone();
        let id = sub_id.to_owned();
        self.syncing_id.set(Some(if id.is_empty() {
            "__all__".to_owned()
        } else {
            id.clone()
        }));
        self.message.set(None);
        self.spawn_task(async move {
            let res = me.backend.sync_subscriptions(id, force).await;
            let _ = me.syncing_id.try_set(None);
            match res {
                Ok(done) => {
                    if done.changed {
                        (me.on_refresh)();
                    }
                }
                Err(err) => {
                    if force {
                        let _ = me.message.try_set(Some((true, err)));
                    }
                }
            }
        });
    }

    pub fn mutate(&self, action: &str, id: &str, value: &str, enabled: bool) {
        let me = self.clone();
        let act = action.to_owned();
        let id_s = id.to_owned();
        let val_s = value.to_owned();
        let _ = self.message.try_set(None);
        self.spawn_task(async move {
            let res = me
                .backend
                .mutate_subscription(act, id_s, val_s, enabled)
                .await;
            match res {
                Ok(()) => (me.on_refresh)(),
                Err(err) => {
                    let _ = me.message.try_set(Some((true, err)));
                }
            }
        });
    }

    pub fn handle_dropped_uris(&self, uris: &[String], links: &[String]) {
        self.drop_hover.set(false);
        if self.busy.get_untracked() {
            return;
        }
        if uris.len() + links.len() != 1 {
            self.message.set(Some((
                true,
                tr(
                    "请一次拖入一个规则文件或订阅链接。",
                    "Drop one ruleset file or URL at a time.",
                )
                .to_owned(),
            )));
            return;
        }
        if let Some(uri) = uris.first() {
            let clean = uri.split('?').next().unwrap_or(uri).to_ascii_lowercase();
            if clean.ends_with(".miocliprules") || clean.ends_with(".json") {
                self.probe_source("drop", uri.clone());
            } else {
                self.message.set(Some((
                    true,
                    tr(
                        "请拖入 .json 或 .miocliprules 规则文件",
                        "Drop a .json or .miocliprules rule file",
                    )
                    .to_owned(),
                )));
            }
            return;
        }
        if let Some(link) = links.first() {
            self.probe_source("url", link.clone());
        }
    }

    pub fn section<F>(&self, get_subs: F) -> View
    where
        F: Fn() -> Vec<RuleSubscriptionView> + Clone + 'static,
    {
        let me_help = self.clone();
        let me_sync = self.clone();
        let me_sync_lbl = self.clone();
        let me_menu = self.clone();
        let me_menu_change = self.clone();
        let me_add = self.clone();
        let me_file = self.clone();
        let me_body = self.clone();
        let me_drop_enter = self.clone();
        let me_drop_leave = self.clone();
        let me_drop = self.clone();

        let add_menu = popover()
            .open(move || Some(me_menu.menu_open.get()))
            .on_open_change(move |ev: &PopoverEvent| {
                if let PopoverEvent::OpenChange(next, _) = ev {
                    me_menu_change.menu_open.set(*next);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::Start)
            .offset(px(5.0))
            .popup_style(|s| {
                s.rounded(px(12.0))
                    .p(px(4.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .shadow_lg()
            })
            .trigger(
                button()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().card)
                    .hover(|s| s.bg(move || theme().muted))
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .accessibility_label(move || Some(t_owned("添加订阅")))
                    .child(icon(IconName::Plus, 14.0, 1.8, move || theme().primary))
                    .child(
                        text(|| t_owned("添加订阅"))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_primary),
                    )
                    .child(icon(IconName::ChevronDown, 12.0, 1.8, text_muted)),
            )
            .child(
                view()
                    .gap(px(4.0))
                    .child(choice(
                        Some(IconName::Globe),
                        move || SharedString::from(tr("从链接订阅", "Subscribe from URL")),
                        false,
                        false,
                        move || me_add.open_link_prompt(None),
                    ))
                    .child(choice(
                        Some(IconName::Folder),
                        move || {
                            SharedString::from(tr(
                                "导入本地规则 (.json)",
                                "Import local file (.json)",
                            ))
                        },
                        false,
                        false,
                        move || me_file.choose_local_file(),
                    )),
            );

        let get_subs_btn = get_subs.clone();
        let me_restore_top = self.clone();

        let top_bar = view()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(add_menu)
            .child(choice(
                Some(IconName::RotateCcw),
                move || {
                    if me_sync_lbl.syncing_id.get().is_some() {
                        SharedString::from(tr("同步中…", "Syncing…"))
                    } else {
                        t_owned("全部同步")
                    }
                },
                false,
                false,
                move || me_sync.sync("", true),
            ))
            .child(when(
                move || {
                    !get_subs_btn().iter().any(|s| {
                        s.id == "mioclip-official"
                            || s.id == "official"
                            || s.url.as_deref().is_some_and(|u| {
                                u.contains("mioclip-rules") || u.contains("MioClipRules")
                            })
                    })
                },
                move || {
                    let m_rest = me_restore_top.clone();
                    choice(
                        Some(IconName::Shield),
                        move || SharedString::from(tr("恢复官方订阅", "Restore official rules")),
                        false,
                        false,
                        move || m_rest.restore_official(),
                    )
                },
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
                    .accessibility_label(move || Some(t_owned("官方规则库")))
                    .on_press(|| drop(open_url(OFFICIAL_RULES_REPO_URL)))
                    .child(icon(IconName::ExternalLink, 13.0, 1.8, move || {
                        theme().primary_foreground
                    }))
                    .child(
                        text(|| t_owned("官方规则库"))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().primary_foreground),
                    ),
            );

        let me_hover_box = self.clone();
        view()
            .test_id("rules-sub-drop")
            .style_with(move |s| {
                if me_hover_box.drop_hover.get() {
                    s.bg(move || theme().muted.opacity(0.6))
                        .rounded(px(12.0))
                        .p_1()
                } else {
                    s
                }
            })
            .gap(px(12.0))
            .on_file_drag_enter(move |ev: &FileDragEvent| {
                let has_rules = ev.uris.iter().any(|u| {
                    let c = u.split('?').next().unwrap_or(u).to_ascii_lowercase();
                    c.ends_with(".miocliprules") || c.ends_with(".json")
                }) || !ev.links.is_empty();
                if has_rules {
                    me_drop_enter.drop_hover.set(true);
                }
            })
            .on_file_drag_leave(move |_: &()| {
                me_drop_leave.drop_hover.set(false);
            })
            .on_file_drop(move |ev: &FileDropEvent| {
                me_drop.handle_dropped_uris(&ev.uris, &ev.links);
            })
            .child(top_bar)
            .child(when(
                move || me_help.drop_hover.get(),
                || {
                    view()
                        .p_3()
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(move || theme().primary.opacity(0.40))
                        .bg(move || theme().primary.opacity(0.10))
                        .child(
                            text(|| {
                                SharedString::from(tr(
                                    "松开以检查 .json 规则清单或订阅链接",
                                    "Drop to inspect rule manifest or URL",
                                ))
                            })
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().primary),
                        )
                },
            ))
            .child(when(
                move || me_body.message.get().is_some(),
                move || {
                    let m_txt = me_body.clone();
                    let m_col = me_body.clone();
                    let m_upg_vis = me_body.clone();
                    let m_upg_act = me_body.clone();
                    let warn_col = move || {
                        theme()
                            .color("warning")
                            .unwrap_or_else(|| AdaptiveColor::new(rgb(0xB45309), rgb(0xFBBF24)))
                    };
                    view()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(move || theme().border)
                        .bg(move || theme().muted)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || {
                                let msg = m_txt
                                    .message
                                    .get()
                                    .map(|(_, s)| parse_error_info(&s).1)
                                    .unwrap_or_default();
                                SharedString::from(msg)
                            })
                            .flex_1()
                            .text_size(px(12.5))
                            .style_with(move |s| {
                                let is_upgrade = m_col.message.get().is_some_and(|(e, st)| {
                                    e && parse_error_info(&st).0.as_deref()
                                        == Some("UPGRADE_REQUIRED")
                                });
                                if is_upgrade {
                                    s.font_weight(FontWeight::MEDIUM).text_color(warn_col())
                                } else {
                                    s.text_color(text_primary())
                                }
                            }),
                        )
                        .child(when(
                            move || {
                                m_upg_vis.message.get().is_some_and(|(is_err, s)| {
                                    is_err && parse_error_info(&s).0.as_deref() == Some("UPGRADE_REQUIRED")
                                })
                            },
                            move || {
                                let m = m_upg_act.clone();
                                choice(
                                    None,
                                    || t_owned("检查应用更新"),
                                    true,
                                    false,
                                    move || (m.on_open_about)(),
                                )
                            },
                        ))
                },
            ))
            .child(dynamic({
                let me_list = self.clone();
                let get_subs_list = get_subs;
                move || {
                    let subs = get_subs_list();
                    let _ = crate::i18n::language();
                    untracked(|| {
                        if subs.is_empty() {
                            return apple_card(
                                t_owned("规则订阅"),
                                None::<SharedString>,
                                Some(IconName::Globe),
                                None,
                                None,
                                text(|| {
                                    SharedString::from(tr(
                                        "暂无已订阅的规则集。你可以恢复官方规则集或通过链接导入社区规则。",
                                        "No rule subscriptions yet. Restore the official ruleset or subscribe via URL.",
                                    ))
                                })
                                .py_2()
                                .text_size(px(13.0))
                                .text_color(text_muted),
                            )
                            .into_element();
                        }

                        let mut col = view().gap(px(12.0));
                        for sub in subs {
                            col = col.child(render_sub_card(&me_list, sub));
                        }
                        col.into_element()
                    })
                }
            }))
    }

    pub fn dialogs(&self) -> impl IntoElement {
        view()
            .child(self.add_url_dialog())
            .child(self.preview_dialog())
            .child(self.edit_url_dialog())
            .child(self.compat_dialog())
            .child(self.delete_dialog())
    }
}

#[derive(Debug, Clone)]
pub struct SiteRuleHelpExample {
    pub pattern: &'static str,
    pub note_zh: &'static str,
    pub note_en: &'static str,
}

pub const SITE_EXAMPLES: &[SiteRuleHelpExample] = &[
    SiteRuleHelpExample {
        pattern: "figma.com",
        note_zh: "仅匹配主域名",
        note_en: "Exact domain",
    },
    SiteRuleHelpExample {
        pattern: "*.figma.com",
        note_zh: "包含所有子域名",
        note_en: "Domain and subdomains",
    },
    SiteRuleHelpExample {
        pattern: "!docs.figma.com",
        note_zh: "例外放行",
        note_en: "Exception",
    },
    SiteRuleHelpExample {
        pattern: "figma.com/design/*",
        note_zh: "仅匹配指定路径",
        note_en: "Only matching paths",
    },
];

pub fn normalize_rule_app_pattern(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(name) = trimmed.rsplit(['\\', '/']).next() {
        name.to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn format_site_examples_note(ex: &SiteRuleHelpExample) -> SharedString {
    SharedString::from(tr(ex.note_zh, ex.note_en))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_error_info_extracts_code_and_message() {
        assert_eq!(
            parse_error_info("[UPGRADE_REQUIRED] 需要升级 MioClip"),
            (
                Some("UPGRADE_REQUIRED".to_owned()),
                "需要升级 MioClip".to_owned()
            )
        );
        assert_eq!(
            parse_error_info("  [CODE]   some details  "),
            (Some("CODE".to_owned()), "some details".to_owned())
        );
        assert_eq!(
            parse_error_info("plain error"),
            (None, "plain error".to_owned())
        );
    }
}
