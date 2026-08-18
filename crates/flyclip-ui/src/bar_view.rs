//! The action bar's face: a dark pill of icon buttons, PopClip-style.
//!
//! Geometry lives here too, mirrored by the estimates in [`crate::bar`]: the
//! pill is `BAR_H` logical pixels tall, every icon button a `BUTTON` square,
//! text buttons sized from their label.

use gpui::{App, Context, MouseButton, Window, div, prelude::*, px, svg};

use crate::rgba_const;

/// Bar height in logical pixels.
pub const BAR_H: f32 = 40.0;
/// Corner radius of the bar itself — PopClip-scale, the same as a button's
/// highlight, not the concentric "padding added" radius.
pub const PILL_RADIUS: f32 = 8.0;
/// Icon button hit area.
pub const BUTTON: f32 = 32.0;
/// Corner radius of a button's hover/press highlight.
pub const BUTTON_RADIUS: f32 = 8.0;
/// Pill edge padding, and the gap between neighbouring buttons.
pub const PADDING: f32 = 4.0;
pub const GAP: f32 = 2.0;

pub const PILL_BG: gpui::Rgba = rgba_const(0x2b2b2ef2);
pub const PILL_BORDER: gpui::Rgba = rgba_const(0xffffff1c);
pub const ICON: gpui::Rgba = rgba_const(0xf0f0f2ff);
pub const HOVER: gpui::Rgba = rgba_const(0xffffff24);
pub const PRESSED: gpui::Rgba = rgba_const(0xffffff40);
pub const TEXT: gpui::Rgba = rgba_const(0xeceef2f2);

/// Value representing text title display mode (no icon).
pub const CUSTOM_ICON_TEXT: &str = "text";
/// Alias for force-displaying text title (no icon).
pub const CUSTOM_ICON_NONE: &str = "none";

/// An icon the bar knows how to draw.
///
/// The two case transforms draw a letter rather than a picture — PopClip does
/// the same, and a styled "A" says "uppercase" better than any glyph could.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Copy,
    Paste,
    Search,
    Link,
    Mail,
    Translate,
    Sparkles,
    Bot,
    Edit,
    FileText,
    Chat,
    Code,
    Terminal,
    Calculator,
    Globe,
    Compass,
    Share,
    Download,
    Star,
    Pin,
    Tag,
    Book,
    Zap,
    Rocket,
    Lock,
    Wrench,
    Wand,
    Scissors,
    QrCode,
    Highlighter,
    Clock,
    Calendar,
    Quote,
    ListTodo,
    Brain,
    Hash,
    Send,
    Bookmark,
    Key,
    Database,
    Braces,
    Image,
    Shield,
    ExternalLink,
    Refresh,
    Trash,
    Upper,
    Lower,
}

impl Icon {
    pub fn path(self) -> Option<&'static str> {
        match self {
            Self::Copy => Some("icons/copy.svg"),
            Self::Paste => Some("icons/paste.svg"),
            Self::Search => Some("icons/search.svg"),
            Self::Link => Some("icons/link.svg"),
            Self::Mail => Some("icons/mail.svg"),
            Self::Translate => Some("icons/translate.svg"),
            Self::Sparkles => Some("icons/sparkles.svg"),
            Self::Bot => Some("icons/bot.svg"),
            Self::Edit => Some("icons/edit.svg"),
            Self::FileText => Some("icons/file-text.svg"),
            Self::Chat => Some("icons/chat.svg"),
            Self::Code => Some("icons/code.svg"),
            Self::Terminal => Some("icons/terminal.svg"),
            Self::Calculator => Some("icons/calculator.svg"),
            Self::Globe => Some("icons/globe.svg"),
            Self::Compass => Some("icons/compass.svg"),
            Self::Share => Some("icons/share.svg"),
            Self::Download => Some("icons/download.svg"),
            Self::Star => Some("icons/star.svg"),
            Self::Pin => Some("icons/pin.svg"),
            Self::Tag => Some("icons/tag.svg"),
            Self::Book => Some("icons/book.svg"),
            Self::Zap => Some("icons/zap.svg"),
            Self::Rocket => Some("icons/rocket.svg"),
            Self::Lock => Some("icons/lock.svg"),
            Self::Wrench => Some("icons/wrench.svg"),
            Self::Wand => Some("icons/wand.svg"),
            Self::Scissors => Some("icons/scissors.svg"),
            Self::QrCode => Some("icons/qr-code.svg"),
            Self::Highlighter => Some("icons/highlighter.svg"),
            Self::Clock => Some("icons/clock.svg"),
            Self::Calendar => Some("icons/calendar.svg"),
            Self::Quote => Some("icons/quote.svg"),
            Self::ListTodo => Some("icons/list-todo.svg"),
            Self::Brain => Some("icons/brain.svg"),
            Self::Hash => Some("icons/hash.svg"),
            Self::Send => Some("icons/send.svg"),
            Self::Bookmark => Some("icons/bookmark.svg"),
            Self::Key => Some("icons/key.svg"),
            Self::Database => Some("icons/database.svg"),
            Self::Braces => Some("icons/braces.svg"),
            Self::Image => Some("icons/image.svg"),
            Self::Shield => Some("icons/shield.svg"),
            Self::ExternalLink => Some("icons/external-link.svg"),
            Self::Refresh => Some("icons/refresh.svg"),
            Self::Trash => Some("icons/trash.svg"),
            Self::Upper | Self::Lower => None,
        }
    }

    pub fn glyph(self) -> Option<char> {
        match self {
            Self::Upper => Some('A'),
            Self::Lower => Some('a'),
            _ => None,
        }
    }
}

/// Metadata for an icon selectable in the icon library picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibraryIconInfo {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub icon: Icon,
}

pub const LIBRARY_ICONS: &[LibraryIconInfo] = &[
    LibraryIconInfo {
        id: "translate",
        name_zh: "翻译",
        name_en: "Translate",
        icon: Icon::Translate,
    },
    LibraryIconInfo {
        id: "sparkles",
        name_zh: "AI / 智能",
        name_en: "AI / Smart",
        icon: Icon::Sparkles,
    },
    LibraryIconInfo {
        id: "bot",
        name_zh: "机器人 / 助手",
        name_en: "Bot / Assistant",
        icon: Icon::Bot,
    },
    LibraryIconInfo {
        id: "search",
        name_zh: "搜索",
        name_en: "Search",
        icon: Icon::Search,
    },
    LibraryIconInfo {
        id: "edit",
        name_zh: "编辑 / 铅笔",
        name_en: "Edit / Pencil",
        icon: Icon::Edit,
    },
    LibraryIconInfo {
        id: "file-text",
        name_zh: "文档 / 笔记",
        name_en: "Document / Note",
        icon: Icon::FileText,
    },
    LibraryIconInfo {
        id: "chat",
        name_zh: "对话 / 消息",
        name_en: "Chat / Message",
        icon: Icon::Chat,
    },
    LibraryIconInfo {
        id: "code",
        name_zh: "代码",
        name_en: "Code",
        icon: Icon::Code,
    },
    LibraryIconInfo {
        id: "terminal",
        name_zh: "终端 / 运行",
        name_en: "Terminal",
        icon: Icon::Terminal,
    },
    LibraryIconInfo {
        id: "calculator",
        name_zh: "计算器",
        name_en: "Calculator",
        icon: Icon::Calculator,
    },
    LibraryIconInfo {
        id: "globe",
        name_zh: "网页 / 浏览",
        name_en: "Web / Globe",
        icon: Icon::Globe,
    },
    LibraryIconInfo {
        id: "compass",
        name_zh: "指南针 / 导航",
        name_en: "Compass / Nav",
        icon: Icon::Compass,
    },
    LibraryIconInfo {
        id: "share",
        name_zh: "分享",
        name_en: "Share",
        icon: Icon::Share,
    },
    LibraryIconInfo {
        id: "download",
        name_zh: "下载",
        name_en: "Download",
        icon: Icon::Download,
    },
    LibraryIconInfo {
        id: "link",
        name_zh: "链接",
        name_en: "Link",
        icon: Icon::Link,
    },
    LibraryIconInfo {
        id: "copy",
        name_zh: "复制",
        name_en: "Copy",
        icon: Icon::Copy,
    },
    LibraryIconInfo {
        id: "mail",
        name_zh: "邮件",
        name_en: "Mail",
        icon: Icon::Mail,
    },
    LibraryIconInfo {
        id: "book",
        name_zh: "词典 / 书籍",
        name_en: "Book / Dict",
        icon: Icon::Book,
    },
    LibraryIconInfo {
        id: "zap",
        name_zh: "闪电 / 快捷",
        name_en: "Fast / Zap",
        icon: Icon::Zap,
    },
    LibraryIconInfo {
        id: "rocket",
        name_zh: "火箭 / 效率",
        name_en: "Rocket",
        icon: Icon::Rocket,
    },
    LibraryIconInfo {
        id: "star",
        name_zh: "收藏 / 标记",
        name_en: "Star",
        icon: Icon::Star,
    },
    LibraryIconInfo {
        id: "pin",
        name_zh: "固定 / 图钉",
        name_en: "Pin",
        icon: Icon::Pin,
    },
    LibraryIconInfo {
        id: "tag",
        name_zh: "标签",
        name_en: "Tag",
        icon: Icon::Tag,
    },
    LibraryIconInfo {
        id: "lock",
        name_zh: "加密 / 安全",
        name_en: "Lock / Security",
        icon: Icon::Lock,
    },
    LibraryIconInfo {
        id: "wrench",
        name_zh: "工具箱",
        name_en: "Tool",
        icon: Icon::Wrench,
    },
    LibraryIconInfo {
        id: "wand",
        name_zh: "魔法提炼 / AI",
        name_en: "Magic / Wand",
        icon: Icon::Wand,
    },
    LibraryIconInfo {
        id: "scissors",
        name_zh: "剪切 / 裁剪",
        name_en: "Scissors / Cut",
        icon: Icon::Scissors,
    },
    LibraryIconInfo {
        id: "qr-code",
        name_zh: "二维码",
        name_en: "QR Code",
        icon: Icon::QrCode,
    },
    LibraryIconInfo {
        id: "highlighter",
        name_zh: "高亮 / 标注",
        name_en: "Highlighter",
        icon: Icon::Highlighter,
    },
    LibraryIconInfo {
        id: "clock",
        name_zh: "时间 / 定时",
        name_en: "Clock / Time",
        icon: Icon::Clock,
    },
    LibraryIconInfo {
        id: "calendar",
        name_zh: "日历 / 日期",
        name_en: "Calendar / Date",
        icon: Icon::Calendar,
    },
    LibraryIconInfo {
        id: "quote",
        name_zh: "引用 / 引号",
        name_en: "Quote",
        icon: Icon::Quote,
    },
    LibraryIconInfo {
        id: "list-todo",
        name_zh: "待办 / 清单",
        name_en: "Todo / List",
        icon: Icon::ListTodo,
    },
    LibraryIconInfo {
        id: "brain",
        name_zh: "思考 / 分析",
        name_en: "Brain / Think",
        icon: Icon::Brain,
    },
    LibraryIconInfo {
        id: "hash",
        name_zh: "统计 / 计数",
        name_en: "Hash / Count",
        icon: Icon::Hash,
    },
    LibraryIconInfo {
        id: "send",
        name_zh: "发送 / 推送",
        name_en: "Send / Push",
        icon: Icon::Send,
    },
    LibraryIconInfo {
        id: "bookmark",
        name_zh: "书签 / 标记",
        name_en: "Bookmark",
        icon: Icon::Bookmark,
    },
    LibraryIconInfo {
        id: "key",
        name_zh: "密钥 / 密码",
        name_en: "Key / Secret",
        icon: Icon::Key,
    },
    LibraryIconInfo {
        id: "database",
        name_zh: "数据库 / 表格",
        name_en: "Database / SQL",
        icon: Icon::Database,
    },
    LibraryIconInfo {
        id: "braces",
        name_zh: "JSON / 括号",
        name_en: "Braces / JSON",
        icon: Icon::Braces,
    },
    LibraryIconInfo {
        id: "image",
        name_zh: "图片 / OCR",
        name_en: "Image / OCR",
        icon: Icon::Image,
    },
    LibraryIconInfo {
        id: "shield",
        name_zh: "安全 / 防护",
        name_en: "Shield / Safe",
        icon: Icon::Shield,
    },
    LibraryIconInfo {
        id: "external-link",
        name_zh: "外部链接 / 打开",
        name_en: "External Link",
        icon: Icon::ExternalLink,
    },
    LibraryIconInfo {
        id: "refresh",
        name_zh: "刷新 / 更新",
        name_en: "Refresh / Update",
        icon: Icon::Refresh,
    },
    LibraryIconInfo {
        id: "trash",
        name_zh: "删除 / 垃圾桶",
        name_en: "Trash / Delete",
        icon: Icon::Trash,
    },
    LibraryIconInfo {
        id: "upper",
        name_zh: "大写转换 (A)",
        name_en: "Uppercase (A)",
        icon: Icon::Upper,
    },
    LibraryIconInfo {
        id: "lower",
        name_zh: "小写转换 (a)",
        name_en: "Lowercase (a)",
        icon: Icon::Lower,
    },
];

/// Default icon ID when preselecting an icon in the icon picker.
pub const DEFAULT_LIBRARY_ICON_ID: &str = LIBRARY_ICONS[0].id;

/// One button on the bar.
#[derive(Clone, Debug)]
pub struct BarEntry {
    pub title: String,
    pub icon: Option<Icon>,
    /// Built-in actions are drawn as icons and grouped before extension ones;
    /// extensions get text buttons, set off by a separator.
    pub builtin: bool,
    /// A visual separator line between buttons on the bar.
    pub is_separator: bool,
}

impl BarEntry {
    pub fn action(title: String, icon: Option<Icon>, builtin: bool) -> Self {
        Self {
            title,
            icon,
            builtin,
            is_separator: false,
        }
    }

    pub fn separator() -> Self {
        Self {
            title: String::new(),
            icon: None,
            builtin: false,
            is_separator: true,
        }
    }
}

/// Resolve an action's `icon` DSL string, if it names something we can draw.
pub fn named_icon(name: &str) -> Option<Icon> {
    match name.trim().to_ascii_lowercase().as_str() {
        "copy" | "clipboard" => Some(Icon::Copy),
        "paste" => Some(Icon::Paste),
        "search" | "find" => Some(Icon::Search),
        "link" | "url" => Some(Icon::Link),
        "mail" | "email" => Some(Icon::Mail),
        "translate" | "fanyi" | "language" => Some(Icon::Translate),
        "sparkles" | "ai" | "gpt" => Some(Icon::Sparkles),
        "bot" | "robot" | "assistant" => Some(Icon::Bot),
        "edit" | "pencil" | "write" => Some(Icon::Edit),
        "file-text" | "doc" | "document" | "note" => Some(Icon::FileText),
        "chat" | "message" | "comment" => Some(Icon::Chat),
        "code" | "script" => Some(Icon::Code),
        "terminal" | "cmd" | "shell" | "bash" => Some(Icon::Terminal),
        "calculator" | "calc" | "math" => Some(Icon::Calculator),
        "globe" | "web" | "internet" | "browser" => Some(Icon::Globe),
        "compass" | "nav" | "explore" => Some(Icon::Compass),
        "share" => Some(Icon::Share),
        "download" | "save" => Some(Icon::Download),
        "star" | "favorite" => Some(Icon::Star),
        "pin" => Some(Icon::Pin),
        "tag" | "label" => Some(Icon::Tag),
        "book" | "dict" | "dictionary" | "read" => Some(Icon::Book),
        "zap" | "flash" | "bolt" | "fast" => Some(Icon::Zap),
        "rocket" | "launch" | "speed" => Some(Icon::Rocket),
        "lock" | "security" | "password" => Some(Icon::Lock),
        "wrench" | "tool" | "settings" | "fix" => Some(Icon::Wrench),
        "wand" | "magic" | "summarize" | "summary" => Some(Icon::Wand),
        "scissors" | "cut" => Some(Icon::Scissors),
        "qr" | "qrcode" | "qr-code" | "barcode" => Some(Icon::QrCode),
        "highlighter" | "highlight" | "marker" => Some(Icon::Highlighter),
        "clock" | "time" | "timer" => Some(Icon::Clock),
        "calendar" | "date" | "schedule" => Some(Icon::Calendar),
        "quote" | "quotes" => Some(Icon::Quote),
        "todo" | "list" | "task" | "checklist" | "list-todo" => Some(Icon::ListTodo),
        "brain" | "think" | "mind" => Some(Icon::Brain),
        "hash" | "count" | "number" => Some(Icon::Hash),
        "send" | "push" | "publish" => Some(Icon::Send),
        "bookmark" | "mark" => Some(Icon::Bookmark),
        "key" | "secret" | "token" => Some(Icon::Key),
        "database" | "db" | "sql" => Some(Icon::Database),
        "braces" | "json" | "brackets" => Some(Icon::Braces),
        "image" | "img" | "picture" | "photo" | "ocr" => Some(Icon::Image),
        "shield" | "safe" | "protect" => Some(Icon::Shield),
        "open" | "external" | "external-link" => Some(Icon::ExternalLink),
        "refresh" | "update" | "reload" | "sync" => Some(Icon::Refresh),
        "trash" | "delete" | "remove" => Some(Icon::Trash),
        "upper" | "uppercase" => Some(Icon::Upper),
        "lower" | "lowercase" => Some(Icon::Lower),
        _ => None,
    }
}

pub struct BarView {
    entries: Vec<BarEntry>,
    on_click: Option<Box<dyn Fn(usize, &mut Window, &mut App) + 'static>>,
    /// Reports hover enter/leave per button with the button's title, so the
    /// app can park a tooltip window under the bar. (GPUI's own tooltips draw
    /// inside this window, which is exactly the size of the pill — nowhere
    /// for a tooltip to go.)
    on_hover: Option<Box<dyn Fn(Option<String>, &mut App) + 'static>>,
}

impl Default for BarView {
    fn default() -> Self {
        Self::new()
    }
}

impl BarView {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            on_click: None,
            on_hover: None,
        }
    }

    pub fn set_entries(&mut self, entries: Vec<BarEntry>, cx: &mut Context<Self>) {
        self.entries = entries;
        cx.notify();
    }

    /// Wire the click handler once the owning state exists.
    pub fn set_on_click(&mut self, on_click: Box<dyn Fn(usize, &mut Window, &mut App) + 'static>) {
        self.on_click = Some(on_click);
    }

    /// Wire the hover reporter once the owning state exists.
    pub fn set_on_hover(&mut self, on_hover: Box<dyn Fn(Option<String>, &mut App) + 'static>) {
        self.on_hover = Some(on_hover);
    }
}

impl Render for BarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut pill = div()
            .size_full()
            .flex()
            .items_center()
            .px(px(PADDING))
            .gap(px(GAP))
            .rounded(px(PILL_RADIUS))
            .bg(PILL_BG)
            .border_1()
            .border_color(PILL_BORDER);

        let mut btn_idx = 0;
        for entry in self.entries.clone().iter() {
            if entry.is_separator {
                pill = pill.child(
                    div()
                        .h(px(18.0))
                        .w(px(1.0))
                        .bg(rgba_const(0xffffff28))
                        .mx(px(2.0)),
                );
            } else {
                pill = pill.child(self.button(btn_idx, entry, cx));
                btn_idx += 1;
            }
        }

        pill
    }
}

impl BarView {
    /// Render one clickable action button.
    ///
    /// `button_index` represents the zero-based index among active clickable buttons
    /// (excluding visual separators), which maps 1:1 to the live button action handlers.
    fn button(
        &self,
        button_index: usize,
        entry: &BarEntry,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let title = entry.title.clone();
        let hover_title = title.clone();
        let base = div()
            .id(("bar-button", button_index))
            .h(px(BUTTON))
            .rounded(px(BUTTON_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(HOVER))
            .active(|s| s.bg(PRESSED))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if let Some(on_hover) = &this.on_hover {
                    let t = hovered.then(|| hover_title.clone());
                    on_hover(t, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if let Some(on_click) = &this.on_click {
                        on_click(button_index, window, cx);
                    }
                }),
            );

        match entry.icon {
            Some(icon) => {
                let content: gpui::AnyElement = if let Some(path) = icon.path() {
                    svg()
                        .path(path)
                        .size(px(17.0))
                        .text_color(ICON)
                        .into_any_element()
                } else {
                    // The case glyphs: the letter itself, semibold.
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(ICON)
                        .child(icon.glyph().unwrap_or('?').to_string())
                        .into_any_element()
                };
                base.size(px(BUTTON)).child(content)
            }
            None => base
                .px(px(9.0))
                .text_size(px(13.0))
                .text_color(TEXT)
                .child(title),
        }
    }
}

/// Estimated on-screen width of the bar holding these entries, logical pixels.
///
/// A deliberate mirror of the layout above, kept as an estimate because the
/// window must be sized *before* it is placed — see [`crate::bar::Bar`].
pub fn estimate_width(entries: &[BarEntry]) -> f32 {
    let mut width = PADDING * 2.0;
    for (i, entry) in entries.iter().enumerate() {
        if i > 0 {
            width += GAP;
        }
        if entry.is_separator {
            width += 5.0;
        } else {
            width += match entry.icon {
                Some(_) => BUTTON,
                None => text_width(&entry.title),
            };
        }
    }
    width.max(48.0)
}

fn text_width(label: &str) -> f32 {
    // CJK glyphs are near-square at this size; counting them double is the
    // conservative direction — under-counting would clip the last button.
    let units: f32 = label
        .chars()
        .map(|c| if (c as u32) > 0x2E80 { 2.0 } else { 1.0 })
        .sum();
    units * 7.0 + 18.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_separator_bar_entry() {
        let sep = BarEntry::separator();
        assert!(sep.is_separator);
        assert_eq!(sep.title, "");
        assert_eq!(sep.icon, None);

        let act = BarEntry::action("Copy".into(), Some(Icon::Copy), true);
        assert!(!act.is_separator);
        assert_eq!(act.title, "Copy");
    }

    #[test]
    fn test_estimate_width_with_separator() {
        let entries = vec![
            BarEntry::action("Copy".into(), Some(Icon::Copy), true),
            BarEntry::separator(),
            BarEntry::action("Paste".into(), Some(Icon::Paste), true),
        ];
        let width = estimate_width(&entries);
        let expected = PADDING * 2.0 + BUTTON + GAP + 5.0 + GAP + BUTTON;
        assert_eq!(width, expected);
    }
}
