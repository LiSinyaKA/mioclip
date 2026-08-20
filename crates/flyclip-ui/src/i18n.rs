//! Localization (i18n) for FlyClip, powered by `rust-i18n` and external YAML locale files.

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

    pub fn locale(self, system_is_zh: bool) -> &'static str {
        if self.is_chinese(system_is_zh) {
            "zh-CN"
        } else {
            "en"
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct I18n {
    pub locale: &'static str,
}

impl I18n {
    pub fn new(lang: Language, system_is_zh: bool) -> Self {
        Self {
            locale: lang.locale(system_is_zh),
        }
    }

    pub fn is_zh(&self) -> bool {
        self.locale.starts_with("zh")
    }

    /// Online extension marketplace URL localized for the current active language.
    pub fn extension_market_url(&self) -> &'static str {
        if self.is_zh() {
            "https://flyclip-app.github.io/zh/extensions/"
        } else {
            "https://flyclip-app.github.io/extensions/"
        }
    }

    /// Official website URL localized for the current active language.
    pub fn official_website_url(&self) -> &'static str {
        if self.is_zh() {
            "https://flyclip-app.github.io/zh/"
        } else {
            "https://flyclip-app.github.io"
        }
    }

    #[inline]
    pub fn t(&self, key: &str) -> String {
        rust_i18n::t!(key, locale = self.locale).into_owned()
    }

    // Navigation
    pub fn nav_overview(&self) -> String {
        self.t("nav.overview")
    }
    pub fn nav_extensions(&self) -> String {
        self.t("nav.extensions")
    }
    pub fn nav_rules(&self) -> String {
        self.t("nav.rules")
    }
    pub fn nav_general(&self) -> String {
        self.t("nav.general")
    }
    pub fn nav_about(&self) -> String {
        self.t("nav.about")
    }

    // Common / Buttons
    pub fn enabled(&self) -> String {
        self.t("common.enabled")
    }
    pub fn disabled(&self) -> String {
        self.t("common.disabled")
    }
    pub fn options(&self) -> String {
        self.t("common.options")
    }
    pub fn cancel(&self) -> String {
        self.t("common.cancel")
    }
    pub fn confirm(&self) -> String {
        self.t("common.confirm")
    }
    pub fn delete(&self) -> String {
        self.t("common.delete")
    }
    pub fn delete_extension(&self) -> String {
        self.t("common.delete_extension")
    }
    pub fn install(&self) -> String {
        self.t("common.install")
    }
    pub fn update(&self) -> String {
        self.t("common.update")
    }
    pub fn update_extension(&self) -> String {
        self.t("common.update_extension")
    }
    pub fn uninstall(&self) -> String {
        self.t("common.uninstall")
    }
    pub fn drag_to_reorder(&self) -> String {
        self.t("common.drag_to_reorder")
    }

    // Overview Page
    pub fn overview_title(&self) -> String {
        self.t("overview.title")
    }
    pub fn status_running(&self) -> String {
        self.t("overview.status_running")
    }
    pub fn status_running_desc(&self) -> String {
        self.t("overview.status_running_desc")
    }
    pub fn status_paused_desc(&self) -> String {
        self.t("overview.status_paused_desc")
    }
    pub fn stat_extensions(&self) -> String {
        self.t("overview.stat_extensions")
    }
    pub fn stat_actions(&self) -> String {
        self.t("overview.stat_actions")
    }
    pub fn stat_mode(&self) -> String {
        self.t("overview.stat_mode")
    }
    pub fn mode_auto(&self) -> String {
        self.t("overview.mode_auto")
    }
    pub fn mode_passive(&self) -> String {
        self.t("overview.mode_passive")
    }
    pub fn ext_active(&self) -> String {
        self.t("overview.ext_active")
    }
    pub fn actions_compiled(&self) -> String {
        self.t("overview.actions_compiled")
    }
    pub fn rules_active(&self) -> String {
        self.t("overview.rules_active")
    }
    pub fn preview_selection_title(&self) -> String {
        self.t("overview.preview_selection_title")
    }
    pub fn preview_selection_desc(&self) -> String {
        self.t("overview.preview_selection_desc")
    }
    pub fn preview_hold_title(&self) -> String {
        self.t("overview.preview_hold_title")
    }
    pub fn preview_hold_desc(&self) -> String {
        self.t("overview.preview_hold_desc")
    }
    pub fn preview_search(&self) -> String {
        self.t("overview.preview_search")
    }
    pub fn preview_translate(&self) -> String {
        self.t("overview.preview_translate")
    }
    pub fn preview_paste(&self) -> String {
        self.t("overview.preview_paste")
    }
    pub fn no_active_extensions(&self) -> String {
        self.t("overview.no_active_extensions")
    }
    pub fn no_active_paste_extensions(&self) -> String {
        self.t("overview.no_active_paste_extensions")
    }

    // Extensions Page
    pub fn ext_title(&self) -> String {
        self.t("extensions.title")
    }
    pub fn search_placeholder(&self) -> String {
        self.t("extensions.search_placeholder")
    }
    pub fn filter_all(&self) -> String {
        self.t("extensions.filter_all")
    }
    pub fn filter_translation(&self) -> String {
        self.t("extensions.filter_translation")
    }
    pub fn filter_search_ai(&self) -> String {
        self.t("extensions.filter_search_ai")
    }
    pub fn filter_text(&self) -> String {
        self.t("extensions.filter_text")
    }
    pub fn filter_dev(&self) -> String {
        self.t("extensions.filter_dev")
    }
    pub fn open_ext_folder(&self) -> String {
        self.t("extensions.open_folder")
    }
    pub fn visit_ext_market(&self) -> String {
        self.t("extensions.explore_market")
    }
    pub fn tag_builtin(&self) -> String {
        self.t("extensions.tag_builtin")
    }
    pub fn tag_online(&self) -> String {
        self.t("extensions.tag_online")
    }
    pub fn tag_local(&self) -> String {
        self.t("extensions.tag_local")
    }
    pub fn tag_separator(&self) -> String {
        self.t("extensions.tag_separator")
    }
    pub fn add_separator(&self) -> String {
        self.t("extensions.add_separator")
    }
    pub fn separator_title(&self) -> String {
        self.t("extensions.separator_title")
    }
    pub fn separator_desc(&self) -> String {
        self.t("extensions.separator_desc")
    }
    pub fn delete_separator(&self) -> String {
        self.t("extensions.delete_separator")
    }
    pub fn move_up(&self) -> String {
        self.t("extensions.move_up")
    }
    pub fn move_down(&self) -> String {
        self.t("extensions.move_down")
    }
    pub fn view_details(&self) -> String {
        self.t("extensions.view_details")
    }
    pub fn customize_appearance(&self) -> String {
        self.t("extensions.customize_appearance")
    }
    pub fn customize_appearance_tooltip(&self) -> String {
        self.t("extensions.customize_appearance_tooltip")
    }
    pub fn dialog_appearance_title(&self) -> String {
        self.t("extensions.dialog_appearance_title")
    }
    pub fn dialog_appearance_subtitle(&self) -> String {
        self.t("extensions.dialog_appearance_subtitle")
    }
    pub fn dialog_display_mode(&self) -> String {
        self.t("extensions.dialog_display_mode")
    }
    pub fn dialog_mode_text(&self) -> String {
        self.t("extensions.dialog_mode_text")
    }
    pub fn dialog_mode_text_desc(&self) -> String {
        self.t("extensions.dialog_mode_text_desc")
    }
    pub fn dialog_mode_icon(&self) -> String {
        self.t("extensions.dialog_mode_icon")
    }
    pub fn dialog_mode_icon_desc(&self) -> String {
        self.t("extensions.dialog_mode_icon_desc")
    }
    pub fn dialog_icon_library(&self) -> String {
        self.t("extensions.dialog_icon_library")
    }
    pub fn dialog_preview(&self) -> String {
        self.t("extensions.dialog_preview")
    }
    pub fn dialog_reset(&self) -> String {
        self.t("extensions.dialog_reset")
    }
    pub fn dialog_save(&self) -> String {
        self.t("extensions.dialog_save")
    }
    pub fn dialog_cancel(&self) -> String {
        self.t("extensions.dialog_cancel")
    }

    // General Page
    pub fn gen_title(&self) -> String {
        self.t("general.title")
    }
    pub fn group_trigger(&self) -> String {
        self.t("general.group_trigger")
    }
    pub fn auto_trigger_label(&self) -> String {
        self.t("general.auto_trigger_label")
    }
    pub fn auto_trigger_desc(&self) -> String {
        self.t("general.auto_trigger_desc")
    }
    pub fn hold_trigger_label(&self) -> String {
        self.t("general.hold_trigger_label")
    }
    pub fn hold_trigger_desc(&self) -> String {
        self.t("general.hold_trigger_desc")
    }
    pub fn fallback_label(&self) -> String {
        self.t("general.fallback_label")
    }
    pub fn fallback_desc(&self) -> String {
        self.t("general.fallback_desc")
    }
    pub fn group_hotkey(&self) -> String {
        self.t("general.group_hotkey")
    }
    pub fn hotkey_label(&self) -> String {
        self.t("general.hotkey_label")
    }
    pub fn hotkey_desc(&self) -> String {
        self.t("general.hotkey_desc")
    }
    pub fn hotkey_recording_prompt(&self) -> String {
        self.t("general.hotkey_recording_prompt")
    }
    pub fn hotkey_click_to_record(&self) -> String {
        self.t("general.hotkey_click_to_record")
    }
    pub fn hotkey_reset(&self) -> String {
        self.t("general.hotkey_reset")
    }
    pub fn hotkey_status_active(&self) -> String {
        self.t("general.hotkey_status_active")
    }
    pub fn hotkey_status_conflict(&self) -> String {
        self.t("general.hotkey_status_conflict")
    }
    pub fn hotkey_status_disabled(&self) -> String {
        self.t("general.hotkey_status_disabled")
    }
    pub fn group_appearance(&self) -> String {
        self.t("general.group_appearance")
    }
    pub fn theme_label(&self) -> String {
        self.t("general.theme_label")
    }
    pub fn theme_mode_label(&self) -> String {
        self.t("general.theme_mode_label")
    }
    pub fn theme_mode_desc(&self) -> String {
        self.t("general.theme_mode_desc")
    }
    pub fn theme_dark(&self) -> String {
        self.t("general.theme_dark")
    }
    pub fn theme_light(&self) -> String {
        self.t("general.theme_light")
    }
    pub fn theme_system(&self) -> String {
        self.t("general.theme_system")
    }
    pub fn lang_label(&self) -> String {
        self.t("general.lang_label")
    }
    pub fn lang_desc(&self) -> String {
        self.t("general.lang_desc")
    }
    pub fn lang_zh(&self) -> String {
        self.t("general.lang_zh")
    }
    pub fn lang_en(&self) -> String {
        self.t("general.lang_en")
    }
    pub fn lang_system(&self) -> String {
        self.t("general.lang_system")
    }
    pub fn bar_offset_label(&self) -> String {
        self.t("general.bar_offset_label")
    }
    pub fn bar_offset_desc(&self) -> String {
        self.t("general.bar_offset_desc")
    }
    pub fn group_system(&self) -> String {
        self.t("general.group_system")
    }
    pub fn autostart_label(&self) -> String {
        self.t("general.autostart_label")
    }
    pub fn autostart_desc(&self) -> String {
        self.t("general.autostart_desc")
    }

    // About Page
    pub fn about_title(&self) -> String {
        self.t("about.title")
    }
    pub fn about_tagline(&self) -> String {
        self.t("about.tagline")
    }
    pub fn about_version(&self) -> String {
        self.t("about.version")
    }
    pub fn about_license(&self) -> String {
        self.t("about.license")
    }
    pub fn about_website(&self) -> String {
        self.t("about.website")
    }
    pub fn about_repo(&self) -> String {
        self.t("about.repo")
    }
    pub fn about_market(&self) -> String {
        self.t("about.market")
    }

    // Dialogs
    pub fn install_title(&self) -> String {
        self.t("dialog.install_title")
    }
    pub fn install_warning(&self) -> String {
        self.t("dialog.install_warning")
    }
    pub fn install_source_online(&self) -> String {
        self.t("dialog.source_online")
    }
    pub fn install_source_local(&self, name: &str) -> String {
        rust_i18n::t!("dialog.source_local", locale = self.locale, name = name).into_owned()
    }
    pub fn install_source_snippet(&self) -> String {
        self.t("dialog.source_snippet")
    }
    pub fn delete_title(&self) -> String {
        self.t("dialog.delete_title")
    }
    pub fn delete_warning(&self) -> String {
        self.t("dialog.delete_warning")
    }

    // Banners
    pub fn banner_installed(&self, name: &str) -> String {
        rust_i18n::t!("banner.installed", locale = self.locale, name = name).into_owned()
    }
    pub fn banner_install_network_failed(&self, name: &str) -> String {
        rust_i18n::t!(
            "banner.install_network_failed",
            locale = self.locale,
            name = name
        )
        .into_owned()
    }
    pub fn banner_install_io_failed(&self, name: &str) -> String {
        rust_i18n::t!(
            "banner.install_io_failed",
            locale = self.locale,
            name = name
        )
        .into_owned()
    }
    pub fn banner_uninstalled(&self, name: &str) -> String {
        rust_i18n::t!("banner.uninstalled", locale = self.locale, name = name).into_owned()
    }
    pub fn banner_uninstall_failed(&self, name: &str) -> String {
        rust_i18n::t!("banner.uninstall_failed", locale = self.locale, name = name).into_owned()
    }

    // Rules Page
    pub fn rules_title(&self) -> String {
        self.t("rules.title")
    }
    pub fn rules_subtitle(&self) -> String {
        self.t("rules.subtitle")
    }
    pub fn tab_apps(&self) -> String {
        self.t("rules.tab_apps")
    }
    pub fn tab_websites(&self) -> String {
        self.t("rules.tab_websites")
    }
    pub fn excluded_apps_title(&self) -> String {
        self.t("rules.excluded_apps_title")
    }
    pub fn excluded_apps_desc(&self) -> String {
        self.t("rules.excluded_apps_desc")
    }
    pub fn mode_disabled(&self) -> String {
        self.t("rules.mode_disabled")
    }
    pub fn mode_disabled_desc(&self) -> String {
        self.t("rules.mode_disabled_desc")
    }
    pub fn mode_pure_uia(&self) -> String {
        self.t("rules.mode_pure_uia")
    }
    pub fn mode_pure_uia_desc(&self) -> String {
        self.t("rules.mode_pure_uia_desc")
    }
    pub fn mode_aggressive(&self) -> String {
        self.t("rules.mode_aggressive")
    }
    pub fn mode_aggressive_desc(&self) -> String {
        self.t("rules.mode_aggressive_desc")
    }
    pub fn add_app_button(&self) -> String {
        self.t("rules.add_app_button")
    }
    pub fn add_app_placeholder(&self) -> String {
        self.t("rules.add_app_placeholder")
    }
    pub fn running_apps_label(&self) -> String {
        self.t("rules.running_apps_label")
    }
    pub fn browse_exe(&self) -> String {
        self.t("rules.browse_exe")
    }
    pub fn no_excluded_apps(&self) -> String {
        self.t("rules.no_excluded_apps")
    }
    pub fn picker_title(&self) -> String {
        self.t("rules.picker_title")
    }
    pub fn picker_desc(&self) -> String {
        self.t("rules.picker_desc")
    }
    pub fn picker_search_placeholder(&self) -> String {
        self.t("rules.picker_search_placeholder")
    }
    pub fn picker_loading(&self) -> String {
        self.t("rules.picker_loading")
    }
    pub fn picker_no_results(&self) -> String {
        self.t("rules.picker_no_results")
    }
    pub fn picker_already_added(&self) -> String {
        self.t("rules.picker_already_added")
    }
    pub fn picker_add_btn(&self) -> String {
        self.t("rules.picker_add_btn")
    }
    pub fn picker_done_btn(&self) -> String {
        self.t("rules.picker_done_btn")
    }
    pub fn picker_show_all_toggle(&self) -> String {
        self.t("rules.picker_show_all_toggle")
    }
    pub fn picker_show_all_tooltip(&self) -> String {
        self.t("rules.picker_show_all_tooltip")
    }
    pub fn excluded_urls_title(&self) -> String {
        self.t("rules.excluded_urls_title")
    }
    pub fn excluded_urls_desc(&self) -> String {
        self.t("rules.excluded_urls_desc")
    }
    pub fn add_url_button(&self) -> String {
        self.t("rules.add_url_button")
    }
    pub fn add_url_placeholder(&self) -> String {
        self.t("rules.add_url_placeholder")
    }
    pub fn no_excluded_urls(&self) -> String {
        self.t("rules.no_excluded_urls")
    }
    pub fn remove_rule_tooltip(&self) -> String {
        self.t("rules.remove_rule_tooltip")
    }
    pub fn rule_syntax_title(&self) -> String {
        self.t("rules.rule_syntax_title")
    }
    pub fn rule_syntax_1(&self) -> String {
        self.t("rules.rule_syntax_1")
    }
    pub fn rule_syntax_2(&self) -> String {
        self.t("rules.rule_syntax_2")
    }
    pub fn rule_syntax_3(&self) -> String {
        self.t("rules.rule_syntax_3")
    }
    pub fn rule_syntax_4(&self) -> String {
        self.t("rules.rule_syntax_4")
    }
    pub fn type_whitelist(&self) -> String {
        self.t("rules.type_whitelist")
    }
    pub fn type_wildcard(&self) -> String {
        self.t("rules.type_wildcard")
    }
    pub fn type_exact(&self) -> String {
        self.t("rules.type_exact")
    }

    // Update Dialog & Page
    pub fn update_check_button(&self) -> String {
        self.t("update.check_button")
    }
    pub fn update_checking(&self) -> String {
        self.t("update.checking")
    }
    pub fn update_already_latest(&self) -> String {
        self.t("update.already_latest")
    }
    pub fn update_found_new(&self) -> String {
        self.t("update.found_new")
    }
    pub fn update_current_version(&self) -> String {
        self.t("update.current_version")
    }
    pub fn update_latest_version(&self) -> String {
        self.t("update.latest_version")
    }
    pub fn update_release_notes(&self) -> String {
        self.t("update.release_notes")
    }
    pub fn update_update_now(&self) -> String {
        self.t("update.update_now")
    }
    pub fn update_downloading(&self) -> String {
        self.t("update.downloading")
    }
    pub fn update_open_release_page(&self) -> String {
        self.t("update.open_release_page")
    }
    pub fn update_install_and_restart(&self) -> String {
        self.t("update.install_and_restart")
    }
    pub fn update_later(&self) -> String {
        self.t("update.later")
    }
    pub fn update_failed(&self) -> String {
        self.t("update.failed")
    }
    pub fn update_portable_mode_badge(&self) -> String {
        self.t("update.portable_mode_badge")
    }
    pub fn update_portable_mode_desc(&self) -> String {
        self.t("update.portable_mode_desc")
    }
    pub fn update_download_portable_zip(&self) -> String {
        self.t("update.download_portable_zip")
    }
    pub fn update_no_release_notes(&self) -> String {
        self.t("update.no_release_notes")
    }
    pub fn update_ready_to_install_desc(&self) -> String {
        self.t("update.ready_to_install_desc")
    }

    // Startup HUD Notification
    pub fn startup_hud_title(&self) -> String {
        self.t("startup_hud.title")
    }
    pub fn startup_hud_status_active(&self) -> String {
        self.t("startup_hud.status_active")
    }
    pub fn startup_hud_desc(&self, hotkey: &str) -> String {
        if hotkey.trim().is_empty() {
            self.t("startup_hud.desc_default")
        } else {
            rust_i18n::t!(
                "startup_hud.desc_with_hotkey",
                locale = self.locale,
                hotkey = hotkey
            )
            .into_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_i18n_resolutions() {
        let zh = I18n::new(Language::Zh, false);
        let en = I18n::new(Language::En, true);

        assert_eq!(zh.nav_overview(), "概览");
        assert_eq!(en.nav_overview(), "Overview");

        assert_eq!(zh.autostart_label(), "开机时自动启动 FlyClip");
        assert_eq!(en.autostart_label(), "Launch FlyClip on system startup");

        assert_eq!(
            zh.banner_installed("Translation"),
            "扩展【Translation】已成功安装并启用！"
        );
        assert_eq!(
            en.banner_installed("Translation"),
            "Extension \"Translation\" successfully installed and enabled!"
        );

        // Startup HUD localization
        assert_eq!(zh.startup_hud_title(), "FlyClip");
        assert_eq!(en.startup_hud_title(), "FlyClip");
        assert_eq!(zh.startup_hud_status_active(), "已启动到后台托盘");
        assert_eq!(en.startup_hud_status_active(), "Started in Background Tray");
        assert!(zh.startup_hud_desc("Ctrl+Alt+Q").contains("Ctrl+Alt+Q"));
        assert!(en.startup_hud_desc("Ctrl+Alt+Q").contains("Ctrl+Alt+Q"));

        // URL localization
        assert_eq!(
            zh.extension_market_url(),
            "https://flyclip-app.github.io/zh/extensions/"
        );
        assert_eq!(
            en.extension_market_url(),
            "https://flyclip-app.github.io/extensions/"
        );
        assert_eq!(
            zh.official_website_url(),
            "https://flyclip-app.github.io/zh/"
        );
        assert_eq!(en.official_website_url(), "https://flyclip-app.github.io");
    }
}
