//! Custom extension icon picker dialog.

use std::rc::Rc;

use nsh_base::{button, theme};
use nsh_core::{element::input, prelude::*};

use crate::{
    i18n::{english, t_owned},
    ui::{
        action_bar::custom_text_caption,
        controls::{
            SegmentedOption, apple_segmented, button_tooltip, choice, icon_button, modal_dialog,
        },
        icons::{
            ICON_CATEGORIES, IconName, MAX_INLINE_SVG_BYTES, icon, is_inline_svg,
            resolve_icon_name, svg_icon, valid_inline_svg,
        },
        surface::{text_muted, text_primary},
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPickerTarget {
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    pub custom_icon: Option<String>,
    pub default_icon: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerMode {
    #[default]
    Icon,
    Text,
    Svg,
}

impl PickerMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Icon => "icon",
            Self::Text => "text",
            Self::Svg => "svg",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "text" => Self::Text,
            "svg" => Self::Svg,
            _ => Self::Icon,
        }
    }
}

pub fn classify_icon_mode(icon_val: Option<&str>, _default_icon: Option<&str>) -> PickerMode {
    let Some(value) = icon_val.map(str::trim).filter(|s| !s.is_empty()) else {
        return PickerMode::Icon;
    };
    if is_inline_svg(Some(value)) {
        PickerMode::Svg
    } else if value.eq_ignore_ascii_case("text")
        || value.eq_ignore_ascii_case("none")
        || custom_text_caption(Some(value)).is_some()
    {
        PickerMode::Text
    } else {
        PickerMode::Icon
    }
}

pub fn derive_text_suggestions(title: &str) -> Vec<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    let mut push_unique = |cand: String| {
        let c = cand.trim().to_owned();
        if !c.is_empty() && !out.contains(&c) {
            out.push(c);
        }
    };

    let chars: Vec<char> = trimmed.chars().collect();
    if let Some(first) = chars.first() {
        push_unique(first.to_string());
    }
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.chars().count() >= 2 {
        push_unique(compact.chars().take(2).collect());
    }
    let initials: String = trimmed
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(3)
        .collect::<String>()
        .to_uppercase();
    if initials.chars().count() >= 2 {
        push_unique(initials);
    }
    out.truncate(3);
    out
}

pub type CustomIconSaveFn = Rc<dyn Fn(String)>;

#[derive(Clone, Copy)]
pub struct IconPickerState {
    pub target: Signal<Option<IconPickerTarget>>,
    pub mode: Signal<PickerMode>,
    pub selected_icon: Signal<Option<IconName>>,
    pub text_draft: Signal<String>,
    pub svg_draft: Signal<String>,
    pub icon_query: Signal<String>,
    pub custom_save: Stored<Option<CustomIconSaveFn>>,
}

impl Default for IconPickerState {
    fn default() -> Self {
        Self::new()
    }
}

impl IconPickerState {
    pub fn new() -> Self {
        Self {
            target: signal(None),
            mode: signal(PickerMode::Icon),
            selected_icon: signal(Some(IconName::Sparkles)),
            text_draft: signal(String::new()),
            svg_draft: signal(String::new()),
            icon_query: signal(String::new()),
            custom_save: stored(None),
        }
    }

    pub fn open(&self, tgt: IconPickerTarget) {
        self.custom_save.with(|slot| *slot = None);
        self.open_target(tgt);
    }

    pub fn open_with_callback(&self, tgt: IconPickerTarget, on_save: Rc<dyn Fn(String)>) {
        self.custom_save.with(|slot| *slot = Some(on_save));
        self.open_target(tgt);
    }

    fn open_target(&self, tgt: IconPickerTarget) {
        let current = tgt
            .icon
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                tgt.default_icon
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            });
        let initial_mode = classify_icon_mode(tgt.icon.as_deref(), tgt.default_icon.as_deref());
        let resolved = resolve_icon_name(tgt.icon.as_deref())
            .or_else(|| resolve_icon_name(tgt.default_icon.as_deref()));
        self.selected_icon.set(resolved);

        let initial_text = match initial_mode {
            PickerMode::Text => {
                if let Some(cap) = custom_text_caption(current) {
                    cap
                } else {
                    let raw = current.unwrap_or("");
                    if raw.eq_ignore_ascii_case("text") || raw.eq_ignore_ascii_case("none") {
                        String::new()
                    } else {
                        raw.to_owned()
                    }
                }
            }
            _ => String::new(),
        };
        self.text_draft.set(initial_text);

        let initial_svg = if let Some(c) = current.filter(|s| is_inline_svg(Some(s))) {
            c.to_owned()
        } else {
            String::new()
        };
        self.svg_draft.set(initial_svg);
        self.icon_query.set(String::new());
        self.mode.set(initial_mode);
        self.target.set(Some(tgt));
    }

    pub fn close(&self) {
        self.custom_save.with(|slot| *slot = None);
        self.target.set(None);
    }

    fn effective_icon_value(&self) -> Option<String> {
        match self.mode.get() {
            PickerMode::Icon => self.selected_icon.get().map(|n| n.camel_name().to_owned()),
            PickerMode::Text => {
                let t_str: String = self.text_draft.get().trim().chars().take(16).collect();
                if t_str.is_empty() {
                    Some("text".to_owned())
                } else {
                    Some(format!("text:{t_str}"))
                }
            }
            PickerMode::Svg => {
                let raw = self.svg_draft.get();
                valid_inline_svg(Some(&raw))
            }
        }
    }
}

pub fn icon_picker_dialog(
    state: IconPickerState,
    on_save: impl Fn(String, String) + 'static,
) -> impl IntoElement {
    let on_save: Rc<dyn Fn(String, String)> = Rc::new(on_save);
    let save_submit = on_save.clone();
    let reset_submit = on_save;

    modal_dialog(
        move || state.target.get().is_some(),
        move || state.close(),
        move || {
            let save_cb = save_submit.clone();
            let reset_cb = reset_submit.clone();
            if untracked(|| state.target.get()).is_none() {
                return view().into_element();
            }

            let can_reset = move || {
                let Some(tgt) = state.target.get() else {
                    return false;
                };
                if tgt
                    .custom_icon
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
                {
                    return true;
                }
                state.effective_icon_value().as_deref().unwrap_or("")
                    != tgt.default_icon.as_deref().unwrap_or("")
            };
            let can_save = move || match state.mode.get() {
                PickerMode::Icon => state.selected_icon.get().is_some(),
                PickerMode::Text => true,
                PickerMode::Svg => valid_inline_svg(Some(&state.svg_draft.get())).is_some(),
            };

            view()
                .w(px(476.0))
                .max_w(relative(0.92))
                .rounded(px(16.0))
                .border_1()
                .border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.10),
                    rgb(0xFFFFFF).opacity(0.14),
                ))
                .bg(move || theme().popover)
                .shadow_2xl()
                .overflow_hidden()
                // Header + inline live miniature toolbar preview
                .child(
                    view()
                        .px_5()
                        .pt_4()
                        .pb(px(14.0))
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(2.0))
                                .child(
                                    text(|| t_owned("自定义图标"))
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(text_primary),
                                )
                                .child(
                                    text(move || {
                                        state
                                            .target
                                            .get()
                                            .map(|t| t_owned(&t.title))
                                            .unwrap_or_default()
                                    })
                                    .text_size(px(12.0))
                                    .text_color(text_muted)
                                    .number_of_lines(1),
                                ),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .flex_shrink_0()
                                .child(
                                    view()
                                        .accessible(true)
                                        .label(|| t_owned("工具条实时预览"))
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .px(px(6.0))
                                        .h(px(34.0))
                                        .rounded(px(9.0))
                                        .bg(AdaptiveColor::rgb(0xFFFFFF, 0x242426))
                                        .border_1()
                                        .border_color(AdaptiveColor::new(
                                            rgb(0x000000).opacity(0.08),
                                            rgb(0xFFFFFF).opacity(0.14),
                                        ))
                                        .shadow_md()
                                        .child(
                                            view()
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .items_center()
                                                .justify_center()
                                                .opacity(0.45)
                                                .child(icon(
                                                    IconName::Search,
                                                    13.0,
                                                    2.0,
                                                    text_primary,
                                                )),
                                        )
                                        .child(view().h(px(14.0)).w(px(1.0)).bg(
                                            AdaptiveColor::new(
                                                rgb(0x000000).opacity(0.08),
                                                rgb(0xFFFFFF).opacity(0.12),
                                            ),
                                        ))
                                        .child(dynamic(move || {
                                            let Some(cur_tgt) = state.target.get() else {
                                                return view().into_element();
                                            };
                                            let _ = state.mode.get();
                                            let _ = state.selected_icon.get();
                                            let _ = state.text_draft.get();
                                            let _ = state.svg_draft.get();
                                            let _ = crate::i18n::language();
                                            untracked(|| {
                                                let val = state
                                                    .effective_icon_value()
                                                    .unwrap_or_default();
                                                let tile_bg = AdaptiveColor::new(
                                                    rgb(0x000000).opacity(0.06),
                                                    rgb(0xFFFFFF).opacity(0.12),
                                                );
                                                if let Some(parsed_svg) =
                                                    valid_inline_svg(Some(&val))
                                                {
                                                    return view()
                                                        .w(px(26.0))
                                                        .h(px(26.0))
                                                        .rounded(px(6.0))
                                                        .items_center()
                                                        .justify_center()
                                                        .bg(tile_bg)
                                                        .child(svg_icon(
                                                            parsed_svg,
                                                            15.0,
                                                            text_primary,
                                                        ))
                                                        .into_element();
                                                }
                                                let val_lower = val.trim().to_ascii_lowercase();
                                                if !val_lower.starts_with("text")
                                                    && let Some(resolved) =
                                                        resolve_icon_name(Some(&val))
                                                {
                                                    return view()
                                                        .w(px(26.0))
                                                        .h(px(26.0))
                                                        .rounded(px(6.0))
                                                        .items_center()
                                                        .justify_center()
                                                        .bg(tile_bg)
                                                        .child(icon(
                                                            resolved,
                                                            15.0,
                                                            2.0,
                                                            text_primary,
                                                        ))
                                                        .into_element();
                                                }
                                                let caption = custom_text_caption(Some(&val))
                                                    .map(SharedString::from)
                                                    .unwrap_or_else(|| match val_lower.as_str() {
                                                        "upper" => SharedString::from("AB"),
                                                        "lower" => SharedString::from("ab"),
                                                        _ => t_owned(&cur_tgt.title),
                                                    });
                                                view()
                                                    .h(px(26.0))
                                                    .px_2()
                                                    .max_w(px(92.0))
                                                    .rounded(px(6.0))
                                                    .items_center()
                                                    .justify_center()
                                                    .bg(tile_bg)
                                                    .child(
                                                        text(caption)
                                                            .text_size(px(11.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(text_primary)
                                                            .number_of_lines(1),
                                                    )
                                                    .into_element()
                                            })
                                        })),
                                )
                                .child(icon_button(
                                    IconName::X,
                                    move || t_owned("取消"),
                                    false,
                                    false,
                                    false,
                                    move || state.close(),
                                )),
                        ),
                )
                .child(view().h(px(1.0)).bg(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.06),
                    rgb(0xFFFFFF).opacity(0.08),
                )))
                // Body
                .child(
                    view()
                        .px_5()
                        .py_4()
                        .gap_3()
                        .child(dynamic(move || {
                            let _ = crate::i18n::language();
                            untracked(|| {
                                apple_segmented(
                                    true,
                                    None,
                                    vec![
                                        SegmentedOption::new("icon", t_owned("图标库")),
                                        SegmentedOption::new("text", t_owned("文字")),
                                        SegmentedOption::new("svg", "SVG"),
                                    ],
                                    move || SharedString::from(state.mode.get().as_str()),
                                    || false,
                                    move |v| {
                                        state.mode.set(PickerMode::parse(v));
                                    },
                                )
                            })
                        }))
                        .child(when(
                            move || state.mode.get() == PickerMode::Icon,
                            move || render_icon_mode(state),
                        ))
                        .child(when(
                            move || state.mode.get() == PickerMode::Text,
                            move || render_text_mode(state),
                        ))
                        .child(when(
                            move || state.mode.get() == PickerMode::Svg,
                            move || render_svg_mode(state),
                        )),
                )
                // Footer
                .child(
                    view()
                        .px_5()
                        .py(px(14.0))
                        .border_t_1()
                        .border_color(AdaptiveColor::new(
                            rgb(0x000000).opacity(0.06),
                            rgb(0xFFFFFF).opacity(0.08),
                        ))
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .bg(AdaptiveColor::new(
                            rgb(0x000000).opacity(0.015),
                            rgb(0xFFFFFF).opacity(0.02),
                        ))
                        .child(choice(
                            Some(IconName::RotateCcw),
                            || t_owned("恢复默认"),
                            false,
                            move || !can_reset(),
                            move || {
                                if !can_reset() {
                                    return;
                                }
                                let Some(cur) = state.target.get_untracked() else {
                                    return;
                                };
                                let custom = state.custom_save.with(|slot| slot.clone());
                                if let Some(cb) = custom {
                                    cb(String::new());
                                } else {
                                    reset_cb(cur.id, String::new());
                                }
                                state.close();
                            },
                        ))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(choice(
                                    None,
                                    || t_owned("取消"),
                                    false,
                                    false,
                                    move || state.close(),
                                ))
                                .child(choice(
                                    None,
                                    || t_owned("保存"),
                                    can_save,
                                    move || !can_save(),
                                    move || {
                                        if !can_save() {
                                            return;
                                        }
                                        let Some(cur) = state.target.get_untracked() else {
                                            return;
                                        };
                                        let val = match state.mode.get_untracked() {
                                            PickerMode::Icon => {
                                                let Some(n) = state.selected_icon.get_untracked()
                                                else {
                                                    return;
                                                };
                                                n.camel_name().to_owned()
                                            }
                                            PickerMode::Text => {
                                                let t_val: String = state
                                                    .text_draft
                                                    .get_untracked()
                                                    .trim()
                                                    .chars()
                                                    .take(16)
                                                    .collect();
                                                if t_val.is_empty() {
                                                    "text".to_owned()
                                                } else {
                                                    format!("text:{t_val}")
                                                }
                                            }
                                            PickerMode::Svg => {
                                                let Some(svg) = valid_inline_svg(Some(
                                                    &state.svg_draft.get_untracked(),
                                                )) else {
                                                    return;
                                                };
                                                svg
                                            }
                                        };
                                        let custom = state.custom_save.with(|slot| slot.clone());
                                        if let Some(cb) = custom {
                                            cb(val);
                                        } else {
                                            save_cb(cur.id, val);
                                        }
                                        state.close();
                                    },
                                )),
                        ),
                )
                .into_element()
        },
    )
}

fn render_icon_mode(state: IconPickerState) -> View {
    view()
        .gap(px(10.0))
        .child(
            input()
                .h_8()
                .px_3()
                .rounded(px(8.0))
                .border_1()
                .border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.10),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
                .bg(move || theme().background)
                .text_size(px(12.5))
                .text_color(text_primary)
                .placeholder_color(Hsla::from(rgb(0x8E8E93)))
                .placeholder(move || t_owned("搜索图标…").to_string())
                .label(move || t_owned("搜索图标…"))
                .value(move || state.icon_query.get())
                .on_change(move |v: &str| state.icon_query.set(v.to_owned())),
        )
        .child(scroll().h(px(236.0)).child(dynamic(move || {
            let q = state.icon_query.get().trim().to_ascii_lowercase();
            let en = english();
            untracked(|| {
                let mut total_matches = 0_usize;
                let mut cats_col = view().gap_3().pr_1();

                for cat in ICON_CATEGORIES {
                    let matching: Vec<IconName> = cat
                        .icons
                        .iter()
                        .copied()
                        .filter(|name| {
                            if q.is_empty() {
                                return true;
                            }
                            name.camel_name().to_ascii_lowercase().contains(&q)
                                || name.kebab_name().contains(&q)
                                || name.keywords().to_ascii_lowercase().contains(&q)
                        })
                        .collect();
                    if matching.is_empty() {
                        continue;
                    }
                    total_matches += matching.len();
                    let cat_title: SharedString = if en { cat.en } else { cat.zh }.into();
                    let mut grid = view().flex_row().flex_wrap().gap(px(6.0));
                    for name in matching {
                        let is_sel = move || state.selected_icon.get() == Some(name);
                        grid = grid.child(
                            button()
                                .test_id(&format!("picker-icon-{}", name.camel_name()))
                                .accessibility_label(Some(SharedString::from(name.camel_name())))
                                .tooltip(button_tooltip(SharedString::from(name.camel_name())))
                                .w(px(38.0))
                                .h(px(38.0))
                                .items_center()
                                .justify_center()
                                .rounded(px(9.0))
                                .border_1()
                                .selected(is_sel)
                                .on_press(move || state.selected_icon.set(Some(name)))
                                .style_with(move |s| {
                                    if is_sel() {
                                        s.bg(move || theme().primary.opacity(0.12))
                                            .border_color(move || theme().primary)
                                    } else {
                                        s.bg(move || theme().background.opacity(0.8)).border_color(
                                            AdaptiveColor::new(
                                                rgb(0x000000).opacity(0.06),
                                                rgb(0xFFFFFF).opacity(0.08),
                                            ),
                                        )
                                    }
                                })
                                .hover(move |s| {
                                    if is_sel() {
                                        s.bg(move || theme().primary.opacity(0.12))
                                    } else {
                                        s.bg(move || theme().muted)
                                    }
                                })
                                .child(icon(name, 17.0, 2.0, move || {
                                    if is_sel() {
                                        theme().primary
                                    } else {
                                        theme().foreground
                                    }
                                })),
                        );
                    }
                    cats_col = cats_col.child(
                        view()
                            .gap(px(6.0))
                            .child(
                                text(cat_title)
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_muted),
                            )
                            .child(grid),
                    );
                }

                if total_matches == 0 {
                    cats_col = cats_col.child(
                        view().h(px(200.0)).items_center().justify_center().child(
                            text(|| t_owned("无匹配图标"))
                                .text_size(px(12.5))
                                .text_color(text_muted),
                        ),
                    );
                }
                cats_col
            })
        })))
}

fn render_text_mode(state: IconPickerState) -> View {
    view()
        .gap_3()
        .py_1()
        .child(
            input()
                .test_id("icon-text-input")
                .h_9()
                .px_3()
                .rounded(px(8.0))
                .border_1()
                .border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.10),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
                .bg(move || theme().background)
                .text_size(px(13.0))
                .text_color(text_primary)
                .placeholder_color(Hsla::from(rgb(0x8E8E93)))
                .placeholder(move || {
                    t_owned("留空则显示扩展名称，或输入简短文字（如 译、AI）").to_string()
                })
                .label(move || t_owned("自定义显示文字"))
                .max_length(16)
                .value(move || state.text_draft.get())
                .on_change(move |v: &str| state.text_draft.set(v.to_owned())),
        )
        .child(
            text(|| t_owned("留空将显示扩展完整名称，建议 1–4 个字符以保持工具条紧凑。"))
                .text_size(px(12.0))
                .text_color(text_muted),
        )
        .child(dynamic(move || {
            let title_str = state
                .target
                .get()
                .map(|t| t_owned(&t.title).to_string())
                .unwrap_or_default();
            let _ = crate::i18n::language();
            untracked(|| {
                let suggestions = derive_text_suggestions(&title_str);
                let mut chips = view().flex_row().flex_wrap().gap(px(6.0));
                chips = chips.child(choice(
                    None,
                    || t_owned("使用扩展名称"),
                    move || state.text_draft.get().trim().is_empty(),
                    false,
                    move || state.text_draft.set(String::new()),
                ));
                for cand in suggestions {
                    let cand_lbl: SharedString = cand.clone().into();
                    let cand_set = cand.clone();
                    let cand_sel = cand;
                    chips = chips.child(choice(
                        None,
                        cand_lbl,
                        move || state.text_draft.get().trim() == cand_sel,
                        false,
                        move || state.text_draft.set(cand_set.clone()),
                    ));
                }
                chips
            })
        }))
}

fn render_svg_mode(state: IconPickerState) -> View {
    let invalid_svg = move || {
        let s = state.svg_draft.get();
        !s.trim().is_empty() && valid_inline_svg(Some(&s)).is_none()
    };
    let size_label = move || {
        let kb = state.svg_draft.get().trim().len() as f32 / 1024.0;
        let max_kb = MAX_INLINE_SVG_BYTES as f32 / 1024.0;
        SharedString::from(format!("{kb:.1} / {max_kb:.1} KB"))
    };

    view()
        .gap_2()
        .child(
            input()
                .test_id("icon-svg-input")
                .min_h(px(120.0))
                .max_h(px(200.0))
                .p_3()
                .rounded(px(9.0))
                .border_1()
                .border_color(AdaptiveColor::new(
                    rgb(0x000000).opacity(0.10),
                    rgb(0xFFFFFF).opacity(0.12),
                ))
                .bg(move || theme().background)
                .text_size(px(12.0))
                .font_family("monospace")
                .text_color(text_primary)
                .multiline(true)
                .placeholder_color(Hsla::from(rgb(0x8E8E93)))
                .placeholder("<svg viewBox=\"0 0 24 24\" ...>...</svg>")
                .label("SVG")
                .value(move || state.svg_draft.get())
                .on_change(move |v: &str| state.svg_draft.set(v.to_owned())),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(size_label)
                        .text_size(px(11.5))
                        .font_family("monospace")
                        .text_color(move || {
                            if invalid_svg() {
                                theme().destructive
                            } else {
                                text_muted()
                            }
                        }),
                )
                .child(when(invalid_svg, || {
                    text(|| t_owned("SVG 格式无效或超过 4 KB"))
                        .text_size(px(11.5))
                        .text_color(move || theme().destructive)
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_icon_mode_keeps_camelcase_and_iconify_as_icon() {
        assert_eq!(classify_icon_mode(Some("arrowUp"), None), PickerMode::Icon);
        assert_eq!(
            classify_icon_mode(Some("iconify:mdi:home"), None),
            PickerMode::Icon
        );
        assert_eq!(classify_icon_mode(Some("text:译"), None), PickerMode::Text);
        assert_eq!(classify_icon_mode(Some("none"), None), PickerMode::Text);
        assert_eq!(
            classify_icon_mode(
                Some(r#"<svg viewBox="0 0 24 24"><path d="M0 0h1"/></svg>"#),
                None
            ),
            PickerMode::Svg
        );
    }
}
