//! Localization (i18n) for FlyClip.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    System,
    Zh,
    En,
}

impl Language {
    pub fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Zh,
            2 => Self::En,
            _ => Self::System,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::System => 0,
            Self::Zh => 1,
            Self::En => 2,
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh-hans" | "1" => Self::Zh,
            "en" | "en-us" | "2" => Self::En,
            _ => Self::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Zh => "zh",
            Self::En => "en",
        }
    }

    pub fn is_chinese(self, system_is_zh: bool) -> bool {
        match self {
            Self::Zh => true,
            Self::En => false,
            Self::System => system_is_zh,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct I18n {
    pub is_zh: bool,
}

impl I18n {
    pub fn new(lang: Language, system_is_zh: bool) -> Self {
        Self {
            is_zh: lang.is_chinese(system_is_zh),
        }
    }

    pub fn t<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.is_zh { zh } else { en }
    }

    // Navigation
    pub fn nav_overview(&self) -> &'static str {
        self.t("概览", "Overview")
    }
    pub fn nav_extensions(&self) -> &'static str {
        self.t("扩展中心", "Extensions")
    }
    pub fn nav_rules(&self) -> &'static str {
        self.t("规则管理", "Rules")
    }
    pub fn nav_general(&self) -> &'static str {
        self.t("常规设置", "General")
    }
    pub fn nav_about(&self) -> &'static str {
        self.t("关于", "About")
    }

    // Common / Buttons
    pub fn enabled(&self) -> &'static str {
        self.t("已启用", "Enabled")
    }
    pub fn disabled(&self) -> &'static str {
        self.t("已禁用", "Disabled")
    }
    pub fn options(&self) -> &'static str {
        self.t("配置选项", "Options")
    }
    pub fn cancel(&self) -> &'static str {
        self.t("取消", "Cancel")
    }
    pub fn confirm(&self) -> &'static str {
        self.t("确认", "Confirm")
    }
    pub fn delete(&self) -> &'static str {
        self.t("删除", "Delete")
    }
    pub fn delete_extension(&self) -> &'static str {
        self.t("删除扩展", "Delete Extension")
    }
    pub fn install(&self) -> &'static str {
        self.t("安装", "Install")
    }
    pub fn update(&self) -> &'static str {
        self.t("检查更新", "Check Update")
    }
    pub fn update_extension(&self) -> &'static str {
        self.t("更新扩展", "Update Extension")
    }
    pub fn uninstall(&self) -> &'static str {
        self.t("卸载", "Uninstall")
    }

    // Overview Page
    pub fn overview_title(&self) -> &'static str {
        self.t("系统运行概览", "System Overview")
    }
    pub fn overview_subtitle(&self) -> &'static str {
        self.t(
            "查看 FlyClip 实时捕获状态与扩展挂载统计",
            "Real-time selection capture status and extension metrics",
        )
    }
    pub fn status_running(&self) -> &'static str {
        self.t("正在运行", "Active")
    }
    pub fn status_running_desc(&self) -> &'static str {
        self.t("划词即刻触发动作栏", "Ready on text selection")
    }
    pub fn stat_extensions(&self) -> &'static str {
        self.t("已挂载扩展", "Extensions")
    }
    pub fn stat_actions(&self) -> &'static str {
        self.t("可用动作", "Actions")
    }
    pub fn stat_mode(&self) -> &'static str {
        self.t("触发模式", "Trigger Mode")
    }
    pub fn mode_auto(&self) -> &'static str {
        self.t("自动划词", "Auto-Pop")
    }
    pub fn mode_passive(&self) -> &'static str {
        self.t("热键被动", "Manual Hotkey")
    }
    pub fn quick_preview(&self) -> &'static str {
        self.t("动作条样式预览", "Action Bar Preview")
    }
    pub fn quick_preview_desc(&self) -> &'static str {
        self.t(
            "选中文本后在鼠标上方浮现的快捷操作胶囊",
            "Interactive action pill appearing right above selected text",
        )
    }

    // Extensions Page
    pub fn ext_title(&self) -> &'static str {
        self.t("扩展与动作管理", "Extensions Hub")
    }
    pub fn ext_subtitle(&self) -> &'static str {
        self.t(
            "启用、排序、配置或探索丰富的官方与社区扩展",
            "Enable, reorder, configure, and discover extensions",
        )
    }
    pub fn search_placeholder(&self) -> &'static str {
        self.t(
            "搜索扩展名称、ID 或描述...",
            "Search extensions by name or keywords...",
        )
    }
    pub fn filter_all(&self) -> &'static str {
        self.t("全部", "All")
    }
    pub fn filter_translation(&self) -> &'static str {
        self.t("翻译词典", "Translation")
    }
    pub fn filter_search_ai(&self) -> &'static str {
        self.t("搜索与 AI", "Search & AI")
    }
    pub fn filter_text(&self) -> &'static str {
        self.t("文本工具", "Text Tools")
    }
    pub fn filter_dev(&self) -> &'static str {
        self.t("开发工具", "Developer")
    }
    pub fn open_ext_folder(&self) -> &'static str {
        self.t("打开扩展目录", "Open Folder")
    }
    pub fn visit_ext_market(&self) -> &'static str {
        self.t("探索在线扩展市场", "Explore Market")
    }
    pub fn tag_builtin(&self) -> &'static str {
        self.t("内置", "Builtin")
    }
    pub fn tag_online(&self) -> &'static str {
        self.t("在线包", "Online")
    }
    pub fn tag_local(&self) -> &'static str {
        self.t("本地", "Local")
    }
    pub fn move_up(&self) -> &'static str {
        self.t("上移", "Move Up")
    }
    pub fn move_down(&self) -> &'static str {
        self.t("下移", "Move Down")
    }

    // General Page
    pub fn gen_title(&self) -> &'static str {
        self.t("常规偏好设置", "General Preferences")
    }
    pub fn gen_subtitle(&self) -> &'static str {
        self.t(
            "个性化调整触发行为、全局热键、外观与系统集成",
            "Customize triggers, hotkeys, appearance and system startup",
        )
    }
    pub fn group_trigger(&self) -> &'static str {
        self.t("选区与触发机制", "Selection & Trigger Behavior")
    }
    pub fn auto_trigger_label(&self) -> &'static str {
        self.t(
            "鼠标划词后自动弹出动作条",
            "Auto-pop bar upon text selection",
        )
    }
    pub fn auto_trigger_desc(&self) -> &'static str {
        self.t("鼠标拖拽选择文本后立即在选区上方弹出动作条；关闭后进入被动模式，需按全局热键唤出", "Automatically display the action bar when dragging to select text. When disabled, press hotkey to trigger.")
    }
    pub fn hold_trigger_label(&self) -> &'static str {
        self.t(
            "长按鼠标悬停触发粘贴条",
            "Still-hold cursor to trigger paste bar",
        )
    }
    pub fn hold_trigger_desc(&self) -> &'static str {
        self.t(
            "在可输入区域鼠标按住不动超过阈值时，自动弹出包含粘贴动作的快捷栏",
            "Hold cursor still on editable fields to pop up paste-flavoured action bar.",
        )
    }
    pub fn fallback_label(&self) -> &'static str {
        self.t("剪贴板 OLE 捕获兜底", "Clipboard OLE fallback capture")
    }
    pub fn fallback_desc(&self) -> &'static str {
        self.t("在无法通过 UI Automation 读取选区的特殊软件中，临时借用剪贴板取词并自动恢复原内容", "Use synthetic clipboard copy as fallback for non-UIA applications and restore previous clipboard.")
    }

    pub fn group_hotkey(&self) -> &'static str {
        self.t("全局快捷键", "Global Hotkey")
    }
    pub fn hotkey_label(&self) -> &'static str {
        self.t("被动唤醒热键", "Passive trigger hotkey")
    }
    pub fn hotkey_desc(&self) -> &'static str {
        self.t(
            "在任意应用中选中文本后按下该热键，强制唤出动作条",
            "Press this hotkey anywhere to forcibly capture selection and pop bar.",
        )
    }

    pub fn group_appearance(&self) -> &'static str {
        self.t("外观与主题", "Appearance & Theme")
    }
    pub fn theme_label(&self) -> &'static str {
        self.t("界面主题", "Color Theme")
    }
    pub fn theme_dark(&self) -> &'static str {
        self.t("深色模式", "Dark Mode")
    }
    pub fn theme_light(&self) -> &'static str {
        self.t("浅色模式", "Light Mode")
    }
    pub fn theme_system(&self) -> &'static str {
        self.t("跟随系统", "System Sync")
    }
    pub fn lang_label(&self) -> &'static str {
        self.t("显示语言", "Display Language")
    }
    pub fn lang_zh(&self) -> &'static str {
        "简体中文"
    }
    pub fn lang_en(&self) -> &'static str {
        "English"
    }
    pub fn lang_system(&self) -> &'static str {
        self.t("跟随系统", "System Language")
    }
    pub fn bar_offset_label(&self) -> &'static str {
        self.t("动作条垂直偏移量", "Bar Vertical Offset")
    }
    pub fn bar_offset_desc(&self) -> &'static str {
        self.t(
            "微调动作条相对于选区文字的垂直距离（单位：像素）",
            "Fine-tune vertical spacing between selection and action bar in pixels.",
        )
    }

    pub fn group_system(&self) -> &'static str {
        self.t("系统与启动", "System Integration")
    }
    pub fn autostart_label(&self) -> &'static str {
        self.t("开机时自动启动 FlyClip", "Launch FlyClip on system startup")
    }
    pub fn autostart_desc(&self) -> &'static str {
        self.t(
            "登录 Windows 时在后台静默启动并常驻任务栏托盘",
            "Start silently in the system tray when logging into Windows.",
        )
    }

    // About Page
    pub fn about_title(&self) -> &'static str {
        self.t("关于 FlyClip", "About FlyClip")
    }
    pub fn about_tagline(&self) -> &'static str {
        self.t(
            "现代 Windows 极速划词动作增强工具，跨平台开源 PopClip 体验",
            "A blazing-fast, modern selection action enhancement tool for Windows.",
        )
    }
    pub fn about_version(&self) -> &'static str {
        self.t("当前版本", "Current Version")
    }
    pub fn about_license(&self) -> &'static str {
        self.t("开源许可", "License")
    }
    pub fn about_website(&self) -> &'static str {
        self.t("官方网站", "Official Website")
    }
    pub fn about_repo(&self) -> &'static str {
        self.t("GitHub 仓库", "GitHub Repository")
    }
    pub fn about_market(&self) -> &'static str {
        self.t("官方扩展中心", "Extensions Market")
    }

    // Dialogs
    pub fn install_title(&self) -> &'static str {
        self.t("安装扩展确认", "Install Extension Confirmation")
    }
    pub fn install_warning(&self) -> &'static str {
        self.t(
            "扩展将获得执行脚本与调用网络/命令行的权限，请确认来源可信：",
            "The extension may execute scripts and make network/command calls. Verify its trust:",
        )
    }
    pub fn delete_title(&self) -> &'static str {
        self.t("卸载扩展确认", "Uninstall Extension Confirmation")
    }
    pub fn delete_warning(&self) -> &'static str {
        self.t(
            "确定要从本地移除该扩展吗？该操作不可撤销。",
            "Are you sure you want to remove this extension? This action cannot be undone.",
        )
    }

    // Banners
    pub fn banner_installed(&self, name: &str) -> String {
        if self.is_zh {
            format!("扩展【{}】已成功安装并启用！", name)
        } else {
            format!("Extension \"{}\" successfully installed and enabled!", name)
        }
    }
    pub fn banner_install_network_failed(&self, name: &str) -> String {
        if self.is_zh {
            format!("扩展【{}】安装失败，请检查网络连接或扩展源。", name)
        } else {
            format!(
                "Failed to install extension \"{}\". Please check your network or extension source.",
                name
            )
        }
    }
    pub fn banner_install_io_failed(&self, name: &str) -> String {
        if self.is_zh {
            format!("扩展【{}】安装失败，请检查文件写入权限。", name)
        } else {
            format!(
                "Failed to install extension \"{}\". Please check file write permissions.",
                name
            )
        }
    }
    pub fn banner_uninstalled(&self, name: &str) -> String {
        if self.is_zh {
            format!("扩展【{}】已彻底卸载。", name)
        } else {
            format!("Extension \"{}\" successfully uninstalled.", name)
        }
    }
    pub fn banner_uninstall_failed(&self, name: &str) -> String {
        if self.is_zh {
            format!("扩展【{}】卸载失败，文件可能被占用或无删除权限。", name)
        } else {
            format!(
                "Failed to uninstall extension \"{}\". The file might be in use or lack permissions.",
                name
            )
        }
    }

    // Drag and drop
    pub fn drag_to_reorder(&self) -> &'static str {
        self.t("拖动排序", "Drag to reorder")
    }

    // Rules Page
    pub fn rules_title(&self) -> &'static str {
        self.t("规则管理", "Rules")
    }
    pub fn rules_subtitle(&self) -> &'static str {
        self.t(
            "设置排除应用与网站，避免自动划词弹窗打扰（快捷键始终有效）",
            "Configure apps and websites where FlyClip should not appear automatically (hotkey always works)",
        )
    }
    pub fn tab_apps(&self) -> &'static str {
        self.t("应用规则", "Applications")
    }
    pub fn tab_websites(&self) -> &'static str {
        self.t("网址规则", "Websites")
    }
    pub fn excluded_apps_title(&self) -> &'static str {
        self.t("排除的应用", "Excluded Applications")
    }
    pub fn excluded_apps_desc(&self) -> &'static str {
        self.t(
            "在这些应用中选中文本或长按时不会自动弹出工具条，使用全局快捷键仍可呼出。",
            "FlyClip will not appear automatically in these applications. Manual shortcut still works.",
        )
    }
    pub fn add_app_button(&self) -> &'static str {
        self.t("添加应用", "Add App")
    }
    pub fn add_app_placeholder(&self) -> &'static str {
        self.t(
            "输入进程名 (如 code 或 photoshop)",
            "Enter process name (e.g. code or photoshop)",
        )
    }
    pub fn running_apps_label(&self) -> &'static str {
        self.t("从运行中的应用选择...", "Select from Running Apps...")
    }
    pub fn browse_exe(&self) -> &'static str {
        self.t("📂 浏览 .exe 文件...", "📂 Browse .exe file...")
    }
    pub fn no_excluded_apps(&self) -> &'static str {
        self.t("暂无排除的应用，所有应用均可自动划词弹窗", "No excluded applications. All apps trigger automatically.")
    }
    pub fn picker_title(&self) -> &'static str {
        self.t("选择要排除的应用程序", "Select Application to Exclude")
    }
    pub fn picker_desc(&self) -> &'static str {
        self.t(
            "从当前正在运行的桌面应用中选择，或使用上方搜索框过滤：",
            "Pick from currently running desktop applications or filter by name:",
        )
    }
    pub fn picker_search_placeholder(&self) -> &'static str {
        self.t("搜索应用名称或进程名 (如 code, wechat)...", "Search app name or process...")
    }
    pub fn picker_loading(&self) -> &'static str {
        self.t("正在扫描运行中的应用...", "Scanning running applications...")
    }
    pub fn picker_no_results(&self) -> &'static str {
        self.t("未找到匹配的运行中应用", "No matching running applications found")
    }
    pub fn picker_already_added(&self) -> &'static str {
        self.t("已排除", "Excluded")
    }
    pub fn picker_add_btn(&self) -> &'static str {
        self.t("+ 添加", "+ Add")
    }
    pub fn picker_done_btn(&self) -> &'static str {
        self.t("完成", "Done")
    }
    pub fn picker_show_all_toggle(&self) -> &'static str {
        self.t("包含后台进程", "Include Background Processes")
    }
    pub fn picker_show_all_tooltip(&self) -> &'static str {
        self.t(
            "开启后显示所有运行中的后台进程；默认关闭仅显示有窗口的桌面应用",
            "Show all running background processes. Default shows only desktop apps with windows",
        )
    }
    pub fn excluded_urls_title(&self) -> &'static str {
        self.t("排除的网站与网址规则", "Excluded Websites & URLs")
    }
    pub fn excluded_urls_desc(&self) -> &'static str {
        self.t(
            "在这些网页或在线编辑器中划词时静默，防止与网页原生菜单冲突。",
            "Suppresses automatic popup on these websites and domain patterns to avoid conflicts.",
        )
    }
    pub fn add_url_button(&self) -> &'static str {
        self.t("添加规则", "Add Rule")
    }
    pub fn add_url_placeholder(&self) -> &'static str {
        self.t(
            "输入域名或规则 (如 figma.com, *.notion.site, !docs.figma.com)",
            "Enter domain or pattern (e.g. figma.com, *.notion.site, !docs.figma.com)",
        )
    }
    pub fn no_excluded_urls(&self) -> &'static str {
        self.t("暂无排除的网址规则", "No excluded website rules.")
    }
    pub fn remove_rule_tooltip(&self) -> &'static str {
        self.t("移除此规则", "Remove this rule")
    }
}
