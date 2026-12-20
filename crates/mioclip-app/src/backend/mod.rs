//! Pure Rust backend owning selection capture, action execution, settings, stats, and subscriptions.

pub mod backup;
pub mod extensions;
pub mod install;
pub mod protocol;
pub mod stats;
pub mod sub_bridge;

mod types;

pub use types::*;

use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    future::Future,
    io::{self, Write},
    path::PathBuf,
    pin::Pin,
    sync::{Arc, LazyLock, Mutex, Once, atomic::Ordering},
};

use mioclip_core::{AppCaptureMode, AppRule, Place, manifest::CompiledRules, win};
use mioclip_runtime::{
    action_runner,
    capture::{self, Message, Shared},
    catalog,
    settings::{self, Settings},
    subscriptions::SubscriptionManager,
    types::*,
};
use nsh_core::prelude::blocking;
use serde_json::json;
#[cfg(windows)]
use windows::Win32::UI::{
    HiDpi::GetDpiForWindow,
    WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId},
};

pub type LocalBoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Abstract controller interface separating UI logic from Win32 hooks and filesystem/network state.
pub trait AppBackend: Send + Sync + 'static {
    fn snapshot(&self) -> AppSnapshot;
    fn change(&self, key: &str, value: &str, enabled: bool) -> String;
    fn trigger(&self) -> bool;
    fn poll(&self) -> String;
    fn dismiss(&self);
    fn copy_text(&self, text: &str) -> bool {
        let _ = text;
        true
    }
    fn run(&self, revision: u32, index: u32) -> String;
    fn run_async(&self, revision: u32, index: u32) -> LocalBoxFuture<'static, String> {
        let outcome = self.run(revision, index);
        Box::pin(async move { outcome })
    }
    fn wait_event(&self) -> LocalBoxFuture<'static, Result<String, String>>;
    fn open_folder(&self) -> bool;
    fn running_apps(&self, all: bool) -> Vec<String>;
    fn take_launch_args(&self) -> Vec<String>;
    fn trim_memory(&self);
    fn usage_stats(&self, range: &str) -> UsageReport;
    fn pick_file_path(&self, filters: String) -> LocalBoxFuture<'static, String>;
    fn prepare_install(
        &self,
        kind: String,
        value: String,
    ) -> LocalBoxFuture<'static, Result<InstallPreview, String>>;
    fn finish_install(
        &self,
        ticket: String,
        confirm: bool,
    ) -> LocalBoxFuture<'static, Result<(), String>>;
    fn prepare_update_all(&self) -> LocalBoxFuture<'static, Result<BatchUpdatePreview, String>>;
    fn finish_update_all(
        &self,
        ticket: String,
        confirm: bool,
    ) -> LocalBoxFuture<'static, Result<BatchUpdateResult, String>>;
    fn uninstall_extension(&self, id: String) -> LocalBoxFuture<'static, Result<(), String>>;
    fn probe_subscription(
        &self,
        kind: String,
        value: String,
    ) -> LocalBoxFuture<'static, Result<SubProbePreview, String>>;
    fn confirm_subscription(&self, ticket: String, selected_json: String, confirm: bool) -> String;
    fn sync_subscriptions(
        &self,
        id: String,
        force: bool,
    ) -> LocalBoxFuture<'static, Result<SyncResult, String>>;
    fn mutate_subscription(
        &self,
        action: String,
        id: String,
        value: String,
        enabled: bool,
    ) -> LocalBoxFuture<'static, Result<(), String>>;
    fn pick_save_backup_path(&self, default_name: String) -> LocalBoxFuture<'static, String> {
        let _ = default_name;
        Box::pin(async { String::new() })
    }
    fn export_local_backup(
        &self,
        path: String,
        include_secrets: bool,
    ) -> LocalBoxFuture<'static, Result<BackupSummary, String>> {
        let _ = (path, include_secrets);
        Box::pin(async { Err("Not supported".into()) })
    }
    fn inspect_local_backup(
        &self,
        path: String,
    ) -> LocalBoxFuture<'static, Result<BackupPreview, String>> {
        let _ = path;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn restore_local_backup(
        &self,
        path: String,
    ) -> LocalBoxFuture<'static, Result<BackupRestoreReport, String>> {
        let _ = path;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn load_cloud_sync_config(&self) -> CloudSyncPublicConfig {
        CloudSyncPublicConfig {
            active_provider: "webdav".into(),
            webdav: WebDavPublicConfig {
                remote_dir: "/MioClip".into(),
                include_secrets: true,
                ..Default::default()
            },
            s3: S3PublicConfig {
                region: "auto".into(),
                prefix: "mioclip".into(),
                path_style: true,
                include_secrets: true,
                ..Default::default()
            },
        }
    }
    fn save_cloud_sync_config(
        &self,
        input: SaveCloudSyncInput,
    ) -> LocalBoxFuture<'static, Result<CloudSyncPublicConfig, String>> {
        let _ = input;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn test_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<CloudTestReport, String>> {
        let _ = provider;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn upload_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<CloudUploadReport, String>> {
        let _ = provider;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn inspect_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<BackupPreview, String>> {
        let _ = provider;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn restore_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<BackupRestoreReport, String>> {
        let _ = provider;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn clear_cloud_sync(&self, provider: String) -> LocalBoxFuture<'static, Result<(), String>> {
        let _ = provider;
        Box::pin(async { Err("Not supported".into()) })
    }
    fn open_data_dir(&self) -> Result<(), String> {
        Ok(())
    }
}

pub(crate) type PopupAnchor = (f64, f64, &'static str, isize);
pub(crate) type BarFrame = (Vec<LiveButton>, Vec<serde_json::Value>);

pub(crate) enum PreparedAction {
    StayImmediate,
    RunJob {
        job: mioclip_runtime::types::Job,
        modifiers: mioclip_ext::keycombo::Modifiers,
        stay: bool,
        needs_deferred_wait: bool,
        anchor: Option<PopupAnchor>,
        prev_view: BarFrame,
    },
    RunMenuItem {
        item: mioclip_exec::MenuItem,
        can_paste: bool,
        process: String,
        policy: mioclip_core::manifest::ProcessActionPolicy,
        modifiers: mioclip_ext::keycombo::Modifiers,
        anchor: Option<PopupAnchor>,
        prev_view: BarFrame,
    },
    OpenDeferredSubmenu {
        offer: Arc<Offer>,
        options: Arc<HashMap<String, String>>,
        selection: mioclip_core::Selection,
        policy: mioclip_core::manifest::ProcessActionPolicy,
        source_hwnd: isize,
        prev_view: BarFrame,
    },
}

pub(crate) struct Model {
    pub(crate) prefs: Settings,
    pub(crate) subs: SubscriptionManager,
    pub(crate) compiled_rules: Arc<CompiledRules>,
    pub(crate) shared: Arc<Shared>,
    pub(crate) stats: stats::UsageStats,
    pub(crate) entries: Vec<mioclip_ext::registry::ExtensionEntry>,
    pub(crate) actions: Arc<Vec<Offer>>,
    pub(crate) options: Arc<HashMap<String, String>>,
    pub(crate) buttons: Vec<LiveButton>,
    pub(crate) current_labels: Vec<serde_json::Value>,
    pub(crate) bar_stack: Vec<BarFrame>,
    pub(crate) last_selection: Option<mioclip_core::Selection>,
    pub(crate) source: isize,
    pub(crate) last_anchor: Option<PopupAnchor>,
    pub(crate) event: String,
    pub(crate) revision: u32,
    pub(crate) started: bool,
}

const DEFAULT_DEBUG_FILTER: &str = "mioclip_app=debug,mioclip_runtime=debug,mioclip_core=debug,mioclip_exec=debug,mioclip_ext=info";

struct TeeWriter(Option<Arc<Mutex<File>>>);

impl Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Some(file) = &self.0
            && let Ok(mut guard) = file.lock()
        {
            let _ = guard.write_all(buf);
            let _ = guard.flush();
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Some(file) = &self.0
            && let Ok(mut guard) = file.lock()
        {
            let _ = guard.flush();
        }
        Ok(())
    }
}

static TRACING_INIT: Once = Once::new();

pub(crate) fn init_tracing() {
    TRACING_INIT.call_once(|| {
        let rust_log = std::env::var("RUST_LOG")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let debug_flag = std::env::var("MIOCLIP_DEBUG")
            .ok()
            .map(|s| s.trim().to_ascii_lowercase())
            .is_some_and(|s| !s.is_empty() && s != "0" && s != "false");

        let filter = match rust_log {
            Some(spec) => tracing_subscriber::EnvFilter::try_new(&spec)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(DEFAULT_DEBUG_FILTER)),
            None if debug_flag => tracing_subscriber::EnvFilter::new(DEFAULT_DEBUG_FILTER),
            None => return,
        };

        let log_path: Option<PathBuf> = settings::local_dir().map(|dir| dir.join("mioclip.log"));
        let file = log_path.as_ref().and_then(|path| {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(path)
                .ok()
                .map(|f| Arc::new(Mutex::new(f)))
        });

        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(move || TeeWriter(file.clone()))
            .try_init();

        tracing::info!(log_file = ?log_path, "MioClip debug tracing initialized");
    });
}

fn sync_extension_language(lang_mode: u8) {
    let code = match lang_mode {
        1 => "zh-cn",
        2 => "en",
        _ if mioclip_core::system_is_chinese() => "zh-cn",
        _ => "en",
    };
    mioclip_ext::set_preferred_language(code);
}

pub(crate) static MODEL: LazyLock<Mutex<Model>> = LazyLock::new(|| {
    init_tracing();
    protocol::register_if_packaged();
    let mut prefs = settings::config_path()
        .map(|path| Settings::load(&path).0)
        .unwrap_or_default();
    sync_extension_language(prefs.language);
    let subs = SubscriptionManager::load();
    let compiled_rules = Arc::new(subs.compile(&prefs));
    let shared = Shared::new(
        prefs.auto_trigger,
        prefs.clipboard_fallback,
        prefs.hold_trigger,
        prefs.hold_trigger_ms,
        prefs.app_rules.clone(),
    );
    shared.update_compiled_rules(Arc::clone(&compiled_rules));
    let (entries, actions) = catalog::load_all(&prefs);
    let options = catalog::flatten_options(&entries, &prefs.merged_extension_options());
    let want_hook = prefs.auto_trigger || prefs.hold_trigger;
    let started = want_hook && capture::spawn(shared.clone(), deliver).is_ok();
    if want_hook && !started {
        prefs.auto_trigger = false;
        prefs.hold_trigger = false;
        shared.auto_trigger.store(false, Ordering::Release);
        shared.hold_trigger.store(false, Ordering::Release);
    }
    let stats = stats::UsageStats::load();
    Mutex::new(Model {
        prefs,
        subs,
        compiled_rules,
        shared,
        stats,
        entries,
        actions: Arc::new(actions),
        options: Arc::new(options),
        buttons: vec![],
        current_labels: vec![],
        bar_stack: vec![],
        last_selection: None,
        source: 0,
        last_anchor: None,
        event: String::new(),
        revision: 0,
        started,
    })
});

impl Model {
    pub(crate) fn is_english(&self) -> bool {
        self.prefs.language == 2 || (self.prefs.language == 0 && !mioclip_core::system_is_chinese())
    }

    pub(crate) fn refresh_rules(&mut self) {
        let compiled = Arc::new(self.subs.compile(&self.prefs));
        self.compiled_rules = Arc::clone(&compiled);
        self.shared.update_compiled_rules(compiled);
    }

    pub(crate) fn reload_after_restore(&mut self) {
        let prefs = settings::config_path()
            .map(|path| Settings::load(&path).0)
            .unwrap_or_default();
        sync_extension_language(prefs.language);
        self.subs = SubscriptionManager::load();
        self.shared
            .auto_trigger
            .store(prefs.auto_trigger, Ordering::Release);
        self.shared
            .hold_trigger
            .store(prefs.hold_trigger, Ordering::Release);
        self.shared
            .clipboard_fallback
            .store(prefs.clipboard_fallback, Ordering::Release);
        self.shared
            .hold_ms
            .store(prefs.hold_trigger_ms, Ordering::Release);
        let want_hook = prefs.auto_trigger || prefs.hold_trigger;
        if want_hook && !self.started && capture::spawn(self.shared.clone(), deliver).is_ok() {
            self.started = true;
        }
        if let Ok(mut lock) = self.shared.app_rules.write() {
            *lock = prefs.app_rules.clone();
        }
        let (entries, actions) = catalog::load_all(&prefs);
        self.options = Arc::new(catalog::flatten_options(
            &entries,
            &prefs.merged_extension_options(),
        ));
        self.actions = Arc::new(actions);
        self.entries = entries;
        self.prefs = prefs;
        self.refresh_rules();
        self.dismiss();
        mioclip_core::hook::MouseHook::wake();
    }

    fn dismiss(&mut self) {
        let was_active = self.source != 0 || !self.buttons.is_empty();
        self.buttons.clear();
        self.current_labels.clear();
        self.bar_stack.clear();
        self.last_selection = None;
        self.source = 0;
        self.shared.set_bar_hwnd(0);
        if was_active {
            self.event = "hide".into();
            EVENT_WAITER.notify();
        } else {
            self.event.clear();
        }
    }

    fn snapshot_json(&mut self) -> serde_json::Value {
        let entries: Vec<_> = self
            .entries
            .iter()
            .map(|e| extensions::describe(e, &self.prefs))
            .collect();
        let rules: Vec<_> = self
            .prefs
            .app_rules
            .iter()
            .map(|r| json!({"pattern": r.pattern, "mode": r.mode.as_str()}))
            .collect();
        let subscriptions = self.subs.describe_all(self.is_english());
        let mut preview = Vec::new();
        let mut separator = false;
        for offer in self.actions.iter() {
            if offer.is_separator {
                separator = !preview.is_empty();
                continue;
            }
            preview.push(offer_label(offer, separator, false));
            separator = false;
        }
        let today_stats = self.stats.today_summary(stats::LocalNow::now());
        json!({
            "language": self.prefs.language,
            "appearance": self.prefs.theme,
            "clickFeedback": self.prefs.click_feedback.as_u8(),
            "cloudProvider": self.prefs.cloud_provider.as_u8(),
            "offset": self.prefs.bar_offset,
            "hotkey": self.prefs.hotkey,
            "updatePriority": self.prefs.extra.get("update priority").and_then(|v| v.as_str()).filter(|s| *s == "official").unwrap_or("mirror"),
            "shortcutEnabled": self.prefs.extra.get("shortcut enabled").and_then(|v| v.as_bool()).unwrap_or(false),
            "accent": self.prefs.extra.get("accent").and_then(|v| v.as_str()).unwrap_or("blue"),
            "material": self.prefs.extra.get("window material").and_then(|v| v.as_str()).unwrap_or("window"),
            "silentStart": self.prefs.extra.get("silent start").and_then(|v| v.as_bool()).unwrap_or(false),
            "auto": self.prefs.auto_trigger,
            "hold": self.prefs.hold_trigger,
            "fallback": self.prefs.clipboard_fallback,
            "delay": self.prefs.hold_trigger_ms,
            "extensions": entries,
            "preview": preview,
            "apps": rules,
            "sites": self.prefs.excluded_urls,
            "subscriptions": subscriptions,
            "activeRuleCount": self.compiled_rules.active_rule_count(),
            "todayStats": today_stats,
        })
    }

    pub(crate) fn change(&mut self, key: &str, value: &str, enabled: bool) -> Result<(), String> {
        let mut next = self.prefs.clone();
        let value = value.trim();
        match key {
            "refresh" => {}
            "silentStart" => {
                next.extra.insert("silent start".into(), json!(enabled));
            }
            "separator" => {
                if enabled {
                    for entry in &self.entries {
                        let id = entry_id(entry);
                        if !next.extension_order.contains(&id) {
                            next.extension_order.push(id);
                        }
                    }
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| e.to_string())?
                        .as_nanos();
                    next.extension_order
                        .push(format!("{SEPARATOR_ID_PREFIX}{stamp}"));
                } else if self
                    .entries
                    .iter()
                    .any(|e| is_separator(e) && entry_id(e) == value)
                {
                    next.extension_order.retain(|id| id != value);
                } else {
                    return Err("Unknown separator".into());
                }
            }
            "mode" => {
                let (name, mode): (String, String) =
                    serde_json::from_str(value).map_err(|_| "Invalid rule")?;
                let rule = next
                    .app_rules
                    .iter_mut()
                    .find(|r| r.pattern == name)
                    .ok_or("Unknown application")?;
                rule.mode = match mode.as_str() {
                    "disabled" => AppCaptureMode::Disabled,
                    "pure_uia" => AppCaptureMode::PureUia,
                    "aggressive" => AppCaptureMode::Aggressive,
                    _ => return Err("Unknown capture mode".into()),
                };
            }
            "reorder" => {
                let (id, target): (String, usize) =
                    serde_json::from_str(value).map_err(|_| "Invalid order")?;
                extensions::move_to(&self.entries, &mut next, &id, target)?;
            }
            "options" => extensions::edit(&self.entries, &mut next, value)?,
            "icon" => extensions::set_icon(&self.entries, &mut next, value)?,
            "auto" => {
                if enabled && !self.started {
                    capture::spawn(self.shared.clone(), deliver).map_err(|e| e.to_string())?;
                    self.started = true;
                }
                next.auto_trigger = enabled;
            }
            "appearance" | "language" => {
                let mode = value
                    .parse::<u8>()
                    .ok()
                    .filter(|m| *m <= 2)
                    .ok_or("Invalid preference")?;
                if key == "appearance" {
                    next.theme = mode;
                } else {
                    next.language = mode;
                    sync_extension_language(next.language);
                }
            }
            "clickFeedback" => {
                let mode = value
                    .parse::<u8>()
                    .ok()
                    .and_then(mioclip_runtime::settings::ClickFeedback::from_u8)
                    .ok_or("Invalid preference")?;
                next.click_feedback = mode;
            }
            "cloudProvider" => {
                let mode = mioclip_runtime::settings::CloudProvider::parse_str(value)
                    .ok_or("Invalid cloud provider")?;
                next.cloud_provider = mode;
            }
            "updatePriority" if matches!(value, "mirror" | "official") => {
                next.extra.insert("update priority".into(), json!(value));
            }
            "accent" if matches!(value, "blue" | "graphite" | "purple" | "orange" | "green") => {
                next.extra.insert("accent".into(), json!(value));
            }
            "material" if matches!(value, "window" | "hud" | "none") => {
                next.extra.insert("window material".into(), json!(value));
            }
            "offset" => {
                next.bar_offset = value
                    .parse::<i32>()
                    .ok()
                    .filter(|i| (-200..=200).contains(i))
                    .ok_or("Invalid offset")?;
            }
            "shortcut" if !value.is_empty() || !enabled => {
                next.hotkey = value.trim().to_string();
                next.extra.insert(
                    "shortcut enabled".into(),
                    json!(enabled && !next.hotkey.is_empty()),
                );
            }
            "hold" => {
                if enabled && !self.started {
                    capture::spawn(self.shared.clone(), deliver).map_err(|e| e.to_string())?;
                    self.started = true;
                }
                next.hold_trigger = enabled;
            }
            "fallback" => next.clipboard_fallback = enabled,
            "delay" => {
                next.hold_trigger_ms = value
                    .parse()
                    .ok()
                    .filter(|v| (200..=2000).contains(v))
                    .ok_or("长按时长应为 200 到 2000 毫秒")?;
            }
            "extension"
                if self
                    .entries
                    .iter()
                    .any(|e| entry_id(e) == value && e.error.is_none()) =>
            {
                next.disabled_extensions.retain(|id| id != value);
                if !enabled {
                    next.disabled_extensions.push(value.into());
                }
            }
            "site" if !value.is_empty() => {
                next.excluded_urls.retain(|v| v != value);
                if enabled {
                    next.excluded_urls.push(value.into());
                }
            }
            "app" if !value.is_empty() => {
                if !enabled {
                    next.app_rules.retain(|r| r.pattern != value);
                } else if let Some(rule) = next
                    .app_rules
                    .iter_mut()
                    .find(|r| r.pattern.eq_ignore_ascii_case(value))
                {
                    rule.mode = match rule.mode {
                        AppCaptureMode::Disabled => AppCaptureMode::PureUia,
                        AppCaptureMode::PureUia => AppCaptureMode::Aggressive,
                        AppCaptureMode::Aggressive => AppCaptureMode::Disabled,
                    };
                } else {
                    next.app_rules.push(AppRule::disabled(value));
                }
            }
            _ => return Err("无法应用该设置".into()),
        }
        next.save(&settings::config_path().ok_or("找不到配置目录")?)
            .map_err(|e| e.to_string())?;
        self.dismiss();
        self.shared
            .auto_trigger
            .store(next.auto_trigger, Ordering::Release);
        self.shared
            .hold_trigger
            .store(next.hold_trigger, Ordering::Release);
        self.shared
            .clipboard_fallback
            .store(next.clipboard_fallback, Ordering::Release);
        self.shared
            .hold_ms
            .store(next.hold_trigger_ms, Ordering::Release);
        mioclip_core::hook::MouseHook::wake();
        let update_rules = matches!(key, "app" | "mode" | "site");
        if matches!(
            key,
            "language" | "extension" | "reorder" | "options" | "icon" | "separator" | "refresh"
        ) {
            let (entries, actions) = catalog::load_all(&next);
            self.options = Arc::new(catalog::flatten_options(
                &entries,
                &next.merged_extension_options(),
            ));
            self.actions = Arc::new(actions);
            self.entries = entries;
        }
        self.prefs = next;
        if update_rules {
            self.refresh_rules();
        }
        Ok(())
    }

    fn emit_bar_view(
        &mut self,
        buttons: Vec<LiveButton>,
        labels: Vec<serde_json::Value>,
    ) -> bool {
        let Some((x, y, place, _)) = self.last_anchor else {
            return false;
        };
        let rev = self.revision.wrapping_add(1);
        self.revision = rev;
        self.buttons = buttons;
        self.current_labels = labels.clone();
        self.event = json!({
            "x": x,
            "y": y,
            "place": place,
            "labels": labels,
            "rev": rev,
        })
        .to_string();
        EVENT_WAITER.notify();
        true
    }

    fn push_submenu_view(
        &mut self,
        prev_view: BarFrame,
        child_buttons: Vec<LiveButton>,
        mut child_labels: Vec<serde_json::Value>,
    ) -> bool {
        if child_buttons.is_empty() || self.last_anchor.is_none() {
            return false;
        }
        let back_title = if self.is_english() { "Back" } else { "返回" };
        let back_btn = LiveButton {
            target: mioclip_runtime::types::LiveAction::Back,
            text: String::new(),
            full_text: String::new(),
            process: child_buttons[0].process.clone(),
            deferred: None,
            can_paste: child_buttons[0].can_paste,
            can_cut: child_buttons[0].can_cut,
        };
        let back_label = json!({
            "title": back_title,
            "icon": "chevronLeft",
            "separator": false,
            "deferredWait": false,
            "hasSubmenu": false,
            "isBack": true,
        });
        if let Some(first) = child_labels.first_mut().and_then(serde_json::Value::as_object_mut) {
            first.insert("separator".into(), json!(true));
        }
        let mut buttons = Vec::with_capacity(child_buttons.len() + 1);
        buttons.push(back_btn);
        buttons.extend(child_buttons);
        let mut labels = Vec::with_capacity(child_labels.len() + 1);
        labels.push(back_label);
        labels.extend(child_labels);
        self.bar_stack.push(prev_view);
        self.emit_bar_view(buttons, labels)
    }

    fn build_submenu_entries(
        raw_children: Vec<Option<LiveButton>>,
        actions: &[Offer],
    ) -> (Vec<LiveButton>, Vec<serde_json::Value>) {
        let mut buttons = Vec::new();
        let mut labels = Vec::new();
        let mut sep = false;
        for entry in raw_children {
            let Some(btn) = entry else {
                sep = !buttons.is_empty();
                continue;
            };
            let Some(offer) = btn.offer(actions) else {
                continue;
            };
            labels.push(offer_label(offer, sep, false));
            buttons.push(btn);
            sep = false;
        }
        (buttons, labels)
    }

    fn prepare_action(&mut self, revision: u32, index: u32) -> Option<PreparedAction> {
        let fg = win::foreground_window();
        if self.revision != revision || fg != Some(win::to_hwnd(self.source)) {
            return None;
        }
        let button = self.buttons.get(index as usize)?.clone();
        let prev_view = (self.buttons.clone(), self.current_labels.clone());
        let source_snap = win::window_snapshot(win::to_hwnd(self.source), Some(&button.process));
        let policy = self.compiled_rules.action_policy_for_window(&source_snap);
        let modifiers = mioclip_exec::current_modifiers();
        let anchor = self.last_anchor;

        match &button.target {
            mioclip_runtime::types::LiveAction::Back => {
                if let Some((prev_buttons, prev_labels)) = self.bar_stack.pop() {
                    self.emit_bar_view(prev_buttons, prev_labels);
                    return Some(PreparedAction::StayImmediate);
                }
                return None;
            }
            mioclip_runtime::types::LiveAction::DynamicMenuItem { extension_id, item } => {
                self.stats.record_extension(extension_id, stats::LocalNow::now());
                self.buttons.clear();
                self.current_labels.clear();
                self.bar_stack.clear();
                self.last_selection = None;
                self.source = 0;
                self.shared.set_bar_hwnd(0);
                if self.event == "hide" {
                    self.event.clear();
                }
                #[cfg(windows)]
                unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                }
                return Some(PreparedAction::RunMenuItem {
                    item: item.clone(),
                    can_paste: button.can_paste,
                    process: button.process,
                    policy,
                    modifiers,
                    anchor,
                    prev_view,
                });
            }
            mioclip_runtime::types::LiveAction::Top(_)
            | mioclip_runtime::types::LiveAction::Inline(_) => {}
        }

        let offer = button.offer(&self.actions)?.clone();
        if matches!(
            offer.action.kind,
            mioclip_ext::runtime::CompiledKind::Submenu { .. }
        ) {
            if button.deferred.is_some()
                && let Some(sel) = self.last_selection.clone()
            {
                return Some(PreparedAction::OpenDeferredSubmenu {
                    offer: Arc::new(offer),
                    options: Arc::clone(&self.options),
                    selection: sel,
                    policy,
                    source_hwnd: self.source,
                    prev_view,
                });
            }
            if let Some(sel) = self.last_selection.clone() {
                let raw = catalog::match_submenu_children(&sel, &offer, &self.options);
                let (c_btns, c_lbls) = Self::build_submenu_entries(raw, &self.actions);
                if !c_btns.is_empty() && self.push_submenu_view(prev_view, c_btns, c_lbls) {
                    return Some(PreparedAction::StayImmediate);
                }
            }
            return None;
        }

        let job = button.job_with_action_policy(&self.actions, &self.options, policy);
        self.stats
            .record_extension(&offer.extension_id, stats::LocalNow::now());
        let stay = offer.action.stay_visible;
        let needs_deferred_wait = job.deferred.is_some()
            && !action_runner::is_direct_keystroke_builtin(&offer.action, &job.policy);
        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
            let _ = AllowSetForegroundWindow(ASFW_ANY);
        }
        if !stay {
            self.buttons.clear();
            self.current_labels.clear();
            self.bar_stack.clear();
            self.last_selection = None;
            self.source = 0;
            self.shared.set_bar_hwnd(0);
            if self.event == "hide" {
                self.event.clear();
            }
        }
        Some(PreparedAction::RunJob {
            job,
            modifiers,
            stay,
            needs_deferred_wait,
            anchor,
            prev_view,
        })
    }
}

fn deliver_feedback(
    anchor: Option<PopupAnchor>,
    prev_view: Option<BarFrame>,
    feedback: action_runner::ActionFeedback,
) {
    let Some((x, y, place, source_hwnd)) = anchor else {
        return;
    };
    #[cfg(windows)]
    if win::foreground_window() != Some(win::to_hwnd(source_hwnd)) {
        return;
    }
    match feedback {
        action_runner::ActionFeedback::Menu {
            extension_id,
            items,
        } => {
            if items.is_empty() {
                return;
            }
            let mut m = MODEL.lock().unwrap();
            m.last_anchor = Some((x, y, place, source_hwnd));
            m.source = source_hwnd;
            let base_prev = prev_view.unwrap_or_else(|| (Vec::new(), Vec::new()));
            let proc_name = base_prev
                .0
                .first()
                .map(|b| b.process.clone())
                .unwrap_or_default();
            let can_paste = base_prev.0.first().is_some_and(|b| b.can_paste);
            let can_cut = base_prev.0.first().is_some_and(|b| b.can_cut);
            let mut child_buttons = Vec::with_capacity(items.len());
            let mut child_labels = Vec::with_capacity(items.len());
            for item in items {
                let icon = item
                    .icon
                    .clone()
                    .unwrap_or_else(|| format!("text:{}", item.title));
                let sep = item.separator;
                let title = item.title.clone();
                child_buttons.push(LiveButton {
                    target: mioclip_runtime::types::LiveAction::DynamicMenuItem {
                        extension_id: extension_id.clone(),
                        item,
                    },
                    text: String::new(),
                    full_text: String::new(),
                    process: proc_name.clone(),
                    deferred: None,
                    can_paste,
                    can_cut,
                });
                child_labels.push(json!({
                    "title": title,
                    "icon": icon,
                    "separator": sep,
                    "deferredWait": false,
                    "hasSubmenu": false,
                    "isBack": false,
                }));
            }
            m.push_submenu_view(base_prev, child_buttons, child_labels);
        }
        action_runner::ActionFeedback::Result { text, pastable } => {
            let mut m = MODEL.lock().unwrap();
            let rev = m.revision.wrapping_add(1);
            m.revision = rev;
            m.buttons.clear();
            m.current_labels.clear();
            m.bar_stack.clear();
            m.last_selection = None;
            m.source = source_hwnd;
            m.shared.set_bar_hwnd(0);
            m.event = json!({
                "kind": "result",
                "x": x,
                "y": y,
                "place": place,
                "rev": rev,
                "text": text,
                "ok": true,
                "pastable": pastable,
            })
            .to_string();
            EVENT_WAITER.notify();
        }
        action_runner::ActionFeedback::Error { message } => {
            let mut m = MODEL.lock().unwrap();
            let rev = m.revision.wrapping_add(1);
            m.revision = rev;
            m.buttons.clear();
            m.current_labels.clear();
            m.bar_stack.clear();
            m.last_selection = None;
            m.source = source_hwnd;
            m.shared.set_bar_hwnd(0);
            m.event = json!({
                "kind": "result",
                "x": x,
                "y": y,
                "place": place,
                "rev": rev,
                "text": message,
                "ok": false,
                "pastable": false,
            })
            .to_string();
            EVENT_WAITER.notify();
        }
    }
}

fn offer_label(offer: &Offer, separator: bool, deferred_wait: bool) -> serde_json::Value {
    json!({
        "title": offer.action.title,
        "icon": offer.custom_icon.as_ref().or(offer.action.icon.as_ref()),
        "separator": separator,
        "deferredWait": deferred_wait,
        "hasSubmenu": matches!(
            offer.action.kind,
            mioclip_ext::runtime::CompiledKind::Submenu { .. }
        ),
        "isBack": false,
    })
}

fn deliver(event: Message) {
    let mut m = MODEL.lock().unwrap();
    let Message::Show(s, hotkey) = event else {
        m.dismiss();
        return;
    };
    let trigger_ok = hotkey
        || if s.is_hold() {
            m.prefs.hold_trigger
        } else {
            m.prefs.auto_trigger
        };
    if !trigger_ok || !catalog::allowed_with_rules(&m.compiled_rules, &s, hotkey) {
        tracing::debug!(
            process = %s.process,
            trigger_ok,
            hotkey,
            is_hold = s.is_hold(),
            "deliver suppressed by trigger/rules"
        );
        m.dismiss();
        return;
    }
    let mut buttons = Vec::new();
    let mut labels = Vec::new();
    let mut separator = false;
    let deferred_policy = s.deferred.then(|| {
        let source_snap = win::window_snapshot(win::to_hwnd(s.hwnd), Some(&s.process));
        m.compiled_rules.action_policy_for_window(&source_snap)
    });
    for item in catalog::match_actions(&s, &m.actions, &m.options) {
        let Some(button) = item else {
            separator = !buttons.is_empty();
            continue;
        };
        let Some(offer) = button.offer(&m.actions) else {
            continue;
        };
        let deferred_wait = button.deferred.is_some()
            && deferred_policy
                .as_ref()
                .is_some_and(|p| !action_runner::is_direct_keystroke_builtin(&offer.action, p));
        labels.push(offer_label(offer, separator, deferred_wait));
        buttons.push(button);
        separator = false;
    }
    if buttons.is_empty() {
        tracing::debug!(
            process = %s.process,
            chars = s.text.chars().count(),
            deferred = s.deferred,
            is_editable = s.is_editable,
            "deliver suppressed: no matching actions"
        );
        m.dismiss();
        return;
    }

    let anchor = s
        .anchor(m.prefs.bar_offset)
        .unwrap_or_else(|| mioclip_core::Anchor::at(s.mouse_end, Place::Below));
    #[cfg(windows)]
    // SAFETY: no ownership of the source window, invalid handles return zero.
    let scale = unsafe { GetDpiForWindow(win::to_hwnd(s.hwnd)) }.max(96) as f64 / 96.;
    #[cfg(not(windows))]
    let scale = 1.0_f64;
    let placed_above = anchor.place == Place::Above && anchor.avoid_top as f64 > 42. * scale;
    let y = if placed_above {
        anchor.avoid_top as f64 / scale - 38.
    } else if anchor.place == Place::Above
        && s.pos_level != mioclip_core::PosLevel::SelFull
        && (anchor.avoid_bottom - s.mouse_end.y) as f64 > 240. * scale
    {
        (s.mouse_end.y as f64 + (16 + m.prefs.bar_offset) as f64) / scale
    } else {
        anchor.avoid_bottom as f64 / scale
    };
    let trigger = if hotkey {
        stats::PopupTrigger::Hotkey
    } else if s.is_hold() {
        stats::PopupTrigger::Hold
    } else {
        stats::PopupTrigger::Selection
    };
    let rev = m.revision.wrapping_add(1);
    let anchor_x = anchor.x as f64 / scale;
    let place_str = if placed_above { "above" } else { "below" };
    m.last_anchor = Some((anchor_x, y, place_str, s.hwnd));
    m.bar_stack.clear();
    m.current_labels = labels.clone();
    m.last_selection = Some((*s).clone());
    m.event = json!({
        "x": anchor_x,
        "y": y,
        "place": place_str,
        "labels": labels,
        "rev": rev
    })
    .to_string();
    m.revision = rev;
    m.buttons = buttons;
    m.source = s.hwnd;
    m.stats.record_popup(trigger, stats::LocalNow::now());
    tracing::debug!(
        process = %s.process,
        method = ?s.method,
        deferred = s.deferred,
        chars = s.text.chars().count(),
        buttons = m.buttons.len(),
        rev,
        "deliver showing bar"
    );
    EVENT_WAITER.notify();
}

struct EventWaiterState {
    notified: bool,
    waker: Option<std::task::Waker>,
}

struct EventWaiter(Mutex<EventWaiterState>);

impl EventWaiter {
    const fn new() -> Self {
        Self(Mutex::new(EventWaiterState {
            notified: false,
            waker: None,
        }))
    }

    fn notify(&self) {
        let waker = {
            let mut st = self.0.lock().unwrap();
            st.notified = true;
            st.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    }

    fn wait(&self) -> WaitEventFuture<'_> {
        WaitEventFuture(self)
    }
}

struct WaitEventFuture<'a>(&'a EventWaiter);

impl Future for WaitEventFuture<'_> {
    type Output = ();

    fn poll(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let mut st = self.0.0.lock().unwrap();
        if st.notified {
            st.notified = false;
            std::task::Poll::Ready(())
        } else {
            st.waker = Some(cx.waker().clone());
            std::task::Poll::Pending
        }
    }
}

static EVENT_WAITER: EventWaiter = EventWaiter::new();

pub(crate) fn parse_filter_extensions(filters: &str) -> Vec<String> {
    let raw: Vec<String> = serde_json::from_str::<Vec<String>>(filters)
        .unwrap_or_else(|_| filters.split(',').map(str::to_owned).collect());
    raw.into_iter()
        .map(|s| {
            s.trim()
                .trim_matches(|c| matches!(c, '"' | '\'' | '[' | ']'))
                .trim_start_matches("*.")
                .trim_start_matches('.')
                .to_ascii_lowercase()
        })
        .filter(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
        .collect()
}

/// Live Windows desktop backend connected to `MODEL` and Win32 hooks.
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveBackend;

impl AppBackend for LiveBackend {
    fn snapshot(&self) -> AppSnapshot {
        let val = MODEL.lock().unwrap().snapshot_json();
        serde_json::from_value(val).unwrap_or_default()
    }

    fn change(&self, key: &str, value: &str, enabled: bool) -> String {
        MODEL
            .lock()
            .unwrap()
            .change(key, value, enabled)
            .err()
            .unwrap_or_default()
    }

    fn trigger(&self) -> bool {
        let mut m = MODEL.lock().unwrap();
        if !m.started {
            if capture::spawn(m.shared.clone(), deliver).is_err() {
                return false;
            }
            m.started = true;
        }
        tracing::debug!("hotkey capture requested");
        m.shared.request_hotkey_capture();
        true
    }

    fn poll(&self) -> String {
        let mut m = MODEL.lock().unwrap();
        if m.source != 0 {
            if win::foreground_window() != Some(win::to_hwnd(m.source)) {
                m.dismiss();
            } else if m.shared.bar_hwnd.load(Ordering::Acquire) == 0 {
                #[cfg(windows)]
                // SAFETY: only register our own non-activating tool window.
                unsafe {
                    if let Ok(hwnd) = FindWindowW(None, windows::core::w!("MioClip Actions")) {
                        let mut pid = 0;
                        GetWindowThreadProcessId(hwnd, Some(&mut pid));
                        if pid == std::process::id() {
                            m.shared.set_bar_hwnd(hwnd.0 as isize);
                        }
                    }
                }
            }
        }
        std::mem::take(&mut m.event)
    }

    fn dismiss(&self) {
        MODEL.lock().unwrap().dismiss();
    }

    fn copy_text(&self, text: &str) -> bool {
        mioclip_core::capture::clipboard::write_text(text)
    }

    fn run(&self, revision: u32, index: u32) -> String {
        let Some(prepared) = MODEL.lock().unwrap().prepare_action(revision, index) else {
            return "ignored".into();
        };
        match prepared {
            PreparedAction::StayImmediate => "stay".into(),
            PreparedAction::RunJob {
                job,
                modifiers,
                stay,
                anchor,
                prev_view,
                ..
            } => {
                std::thread::spawn(move || {
                    let pv = Some(prev_view);
                    action_runner::run_job_with_callbacks(
                        job,
                        modifiers,
                        |_| {},
                        move |fb| deliver_feedback(anchor, pv, fb),
                    );
                });
                if stay { "stay".into() } else { "done".into() }
            }
            PreparedAction::RunMenuItem {
                item,
                can_paste,
                process,
                policy,
                modifiers,
                anchor,
                prev_view,
            } => {
                std::thread::spawn(move || {
                    let pv = Some(prev_view);
                    action_runner::run_menu_item_with_callbacks(
                        &item,
                        can_paste,
                        &process,
                        policy,
                        modifiers,
                        move |fb| deliver_feedback(anchor, pv, fb),
                    );
                });
                "done".into()
            }
            PreparedAction::OpenDeferredSubmenu {
                offer,
                options,
                mut selection,
                policy,
                source_hwnd,
                prev_view,
            } => {
                std::thread::spawn(move || {
                    let Some(text) = mioclip_core::fetch_deferred_text_with_shortcut(
                        policy.staged_write_ms,
                        policy.copy_shortcut,
                    ) else {
                        return;
                    };
                    #[cfg(windows)]
                    if win::foreground_window() != Some(win::to_hwnd(source_hwnd)) {
                        return;
                    }
                    selection.text = text;
                    selection.deferred = false;
                    let mut m = MODEL.lock().unwrap();
                    let raw = catalog::match_submenu_children(&selection, &offer, &options);
                    let (c_btns, c_lbls) = Model::build_submenu_entries(raw, &m.actions);
                    if !c_btns.is_empty() {
                        m.last_selection = Some(selection);
                        m.push_submenu_view(prev_view, c_btns, c_lbls);
                    }
                });
                "stay".into()
            }
        }
    }

    fn run_async(&self, revision: u32, index: u32) -> LocalBoxFuture<'static, String> {
        let prepared = MODEL.lock().unwrap().prepare_action(revision, index);
        Box::pin(async move {
            let Some(prepared) = prepared else {
                return "ignored".into();
            };
            match prepared {
                PreparedAction::StayImmediate => "stay".into(),
                PreparedAction::RunMenuItem {
                    item,
                    can_paste,
                    process,
                    policy,
                    modifiers,
                    anchor,
                    prev_view,
                } => {
                    std::thread::spawn(move || {
                        let pv = Some(prev_view);
                        action_runner::run_menu_item_with_callbacks(
                            &item,
                            can_paste,
                            &process,
                            policy,
                            modifiers,
                            move |fb| deliver_feedback(anchor, pv, fb),
                        );
                    });
                    "done".into()
                }
                PreparedAction::OpenDeferredSubmenu {
                    offer,
                    options,
                    mut selection,
                    policy,
                    source_hwnd,
                    prev_view,
                } => {
                    let (tx, rx) = async_channel::bounded::<&'static str>(1);
                    std::thread::spawn(move || {
                        let Some(text) = mioclip_core::fetch_deferred_text_with_shortcut(
                            policy.staged_write_ms,
                            policy.copy_shortcut,
                        ) else {
                            let _ = tx.send_blocking("empty");
                            return;
                        };
                        #[cfg(windows)]
                        if win::foreground_window() != Some(win::to_hwnd(source_hwnd)) {
                            let _ = tx.send_blocking("empty");
                            return;
                        }
                        selection.text = text;
                        selection.deferred = false;
                        let mut m = MODEL.lock().unwrap();
                        let raw = catalog::match_submenu_children(&selection, &offer, &options);
                        let (c_btns, c_lbls) = Model::build_submenu_entries(raw, &m.actions);
                        if !c_btns.is_empty() {
                            m.last_selection = Some(selection);
                            m.push_submenu_view(prev_view, c_btns, c_lbls);
                            let _ = tx.send_blocking("stay");
                        } else {
                            let _ = tx.send_blocking("empty");
                        }
                    });
                    rx.recv().await.unwrap_or("empty").to_owned()
                }
                PreparedAction::RunJob {
                    job,
                    modifiers,
                    stay,
                    needs_deferred_wait,
                    anchor,
                    prev_view,
                } => {
                    if !needs_deferred_wait {
                        std::thread::spawn(move || {
                            let pv = Some(prev_view);
                            action_runner::run_job_with_callbacks(
                                job,
                                modifiers,
                                |_| {},
                                move |fb| deliver_feedback(anchor, pv, fb),
                            );
                        });
                        return if stay { "stay".into() } else { "done".into() };
                    }
                    let (tx, rx) = async_channel::bounded::<&'static str>(1);
                    std::thread::spawn(move || {
                        let pv = Some(prev_view);
                        action_runner::run_job_with_callbacks(
                            job,
                            modifiers,
                            move |ok| {
                                let code = if !ok {
                                    "empty"
                                } else if stay {
                                    "stay"
                                } else {
                                    "done"
                                };
                                let _ = tx.send_blocking(code);
                            },
                            move |fb| deliver_feedback(anchor, pv, fb),
                        );
                    });
                    rx.recv().await.unwrap_or("empty").to_owned()
                }
            }
        })
    }

    fn wait_event(&self) -> LocalBoxFuture<'static, Result<String, String>> {
        Box::pin(async move {
            loop {
                {
                    let mut m = MODEL.lock().unwrap();
                    if !m.event.is_empty() {
                        return Ok(std::mem::take(&mut m.event));
                    }
                }
                EVENT_WAITER.wait().await;
            }
        })
    }

    fn open_folder(&self) -> bool {
        let Some(path) = settings::extensions_dir() else {
            return false;
        };
        mioclip_exec::open_dir_in_default_manager(path)
    }

    fn running_apps(&self, all: bool) -> Vec<String> {
        let mut names: Vec<_> = win::enumerate_running_gui_apps(all)
            .into_iter()
            .map(|app| app.process_name)
            .collect();
        names.sort_by_key(|s| s.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        names
    }

    fn take_launch_args(&self) -> Vec<String> {
        protocol::take_initial_links()
    }

    fn trim_memory(&self) {
        mioclip_core::win::trim_working_set();
    }

    fn usage_stats(&self, range: &str) -> UsageReport {
        let val = MODEL
            .lock()
            .unwrap()
            .stats
            .query_range(range, stats::LocalNow::now());
        serde_json::from_value(val).unwrap_or_default()
    }

    fn pick_file_path(&self, filters: String) -> LocalBoxFuture<'static, String> {
        Box::pin(async move {
            #[cfg(windows)]
            {
                blocking(move || {
                    let exts = parse_filter_extensions(&filters);
                    let mut filter_utf16: Vec<u16> = Vec::new();
                    if !exts.is_empty() {
                        let pattern = exts
                            .iter()
                            .map(|e| format!("*.{e}"))
                            .collect::<Vec<_>>()
                            .join(";");
                        let label = format!("Files ({pattern})");
                        filter_utf16.extend(label.encode_utf16());
                        filter_utf16.push(0);
                        filter_utf16.extend(pattern.encode_utf16());
                        filter_utf16.push(0);
                    }
                    filter_utf16.extend("All Files (*.*)\0*.*\0".encode_utf16());
                    filter_utf16.push(0);

                    let mut file_buf = vec![0u16; 4096];
                    let mut ofn = windows::Win32::UI::Controls::Dialogs::OPENFILENAMEW {
                        lStructSize: std::mem::size_of::<
                            windows::Win32::UI::Controls::Dialogs::OPENFILENAMEW,
                        >() as u32,
                        lpstrFilter: windows::core::PCWSTR(filter_utf16.as_ptr()),
                        lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
                        nMaxFile: file_buf.len() as u32,
                        Flags: windows::Win32::UI::Controls::Dialogs::OFN_FILEMUSTEXIST
                            | windows::Win32::UI::Controls::Dialogs::OFN_PATHMUSTEXIST
                            | windows::Win32::UI::Controls::Dialogs::OFN_NOCHANGEDIR,
                        ..Default::default()
                    };
                    // SAFETY: filter_utf16 and file_buf outlive synchronous GetOpenFileNameW.
                    let ok = unsafe {
                        windows::Win32::UI::Controls::Dialogs::GetOpenFileNameW(&mut ofn).as_bool()
                    };
                    if ok {
                        let len = file_buf
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(file_buf.len());
                        String::from_utf16_lossy(&file_buf[..len])
                    } else {
                        String::new()
                    }
                })
                .await
                .unwrap_or_default()
            }
            #[cfg(not(windows))]
            {
                let _ = filters;
                String::new()
            }
        })
    }

    fn prepare_install(
        &self,
        kind: String,
        value: String,
    ) -> LocalBoxFuture<'static, Result<InstallPreview, String>> {
        Box::pin(async move {
            let raw =
                blocking(move || install::prepare(&kind, value).map_err(|e| format!("{e:#}")))
                    .await
                    .map_err(|e| e.to_string())??;
            serde_json::from_str(&raw).map_err(|e| e.to_string())
        })
    }

    fn finish_install(
        &self,
        ticket: String,
        confirm: bool,
    ) -> LocalBoxFuture<'static, Result<(), String>> {
        Box::pin(async move {
            blocking(move || install::finish(&ticket, confirm).map_err(|e| format!("{e:#}")))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn prepare_update_all(&self) -> LocalBoxFuture<'static, Result<BatchUpdatePreview, String>> {
        Box::pin(async move {
            let raw = blocking(|| install::prepare_update_all().map_err(|e| format!("{e:#}")))
                .await
                .map_err(|e| e.to_string())??;
            serde_json::from_str(&raw).map_err(|e| e.to_string())
        })
    }

    fn finish_update_all(
        &self,
        ticket: String,
        confirm: bool,
    ) -> LocalBoxFuture<'static, Result<BatchUpdateResult, String>> {
        Box::pin(async move {
            let raw = blocking(move || {
                install::finish_update_all(&ticket, confirm).map_err(|e| format!("{e:#}"))
            })
            .await
            .map_err(|e| e.to_string())??;
            serde_json::from_str(&raw).map_err(|e| e.to_string())
        })
    }

    fn uninstall_extension(&self, id: String) -> LocalBoxFuture<'static, Result<(), String>> {
        Box::pin(async move {
            blocking(move || install::uninstall(&id).map_err(|e| format!("{e:#}")))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn probe_subscription(
        &self,
        kind: String,
        value: String,
    ) -> LocalBoxFuture<'static, Result<SubProbePreview, String>> {
        Box::pin(async move {
            let raw = sub_bridge::probe(kind, value).await?;
            serde_json::from_str(&raw).map_err(|e| e.to_string())
        })
    }

    fn confirm_subscription(&self, ticket: String, selected_json: String, confirm: bool) -> String {
        sub_bridge::confirm(ticket, selected_json, confirm)
    }

    fn sync_subscriptions(
        &self,
        id: String,
        force: bool,
    ) -> LocalBoxFuture<'static, Result<SyncResult, String>> {
        Box::pin(async move {
            let raw = sub_bridge::sync(id, force).await?;
            serde_json::from_str(&raw).map_err(|e| e.to_string())
        })
    }

    fn mutate_subscription(
        &self,
        action: String,
        id: String,
        value: String,
        enabled: bool,
    ) -> LocalBoxFuture<'static, Result<(), String>> {
        Box::pin(async move {
            let _ = sub_bridge::mutate(action, id, value, enabled).await?;
            Ok(())
        })
    }

    fn pick_save_backup_path(&self, default_name: String) -> LocalBoxFuture<'static, String> {
        Box::pin(async move {
            blocking(move || backup::pick_save_backup_path(&default_name))
                .await
                .unwrap_or_default()
        })
    }

    fn export_local_backup(
        &self,
        path: String,
        include_secrets: bool,
    ) -> LocalBoxFuture<'static, Result<BackupSummary, String>> {
        Box::pin(async move {
            blocking(move || backup::export_local(&path, include_secrets))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn inspect_local_backup(
        &self,
        path: String,
    ) -> LocalBoxFuture<'static, Result<BackupPreview, String>> {
        Box::pin(async move {
            blocking(move || backup::inspect_local(&path))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn restore_local_backup(
        &self,
        path: String,
    ) -> LocalBoxFuture<'static, Result<BackupRestoreReport, String>> {
        Box::pin(async move {
            blocking(move || backup::restore_local(&path))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn load_cloud_sync_config(&self) -> CloudSyncPublicConfig {
        backup::load_public_config()
    }

    fn save_cloud_sync_config(
        &self,
        input: SaveCloudSyncInput,
    ) -> LocalBoxFuture<'static, Result<CloudSyncPublicConfig, String>> {
        Box::pin(async move {
            blocking(move || backup::save_config(input))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn test_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<CloudTestReport, String>> {
        Box::pin(async move {
            blocking(move || backup::test_cloud(&provider))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn upload_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<CloudUploadReport, String>> {
        Box::pin(async move {
            blocking(move || backup::upload_cloud(&provider))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn inspect_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<BackupPreview, String>> {
        Box::pin(async move {
            blocking(move || backup::inspect_cloud(&provider))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn restore_cloud_sync(
        &self,
        provider: String,
    ) -> LocalBoxFuture<'static, Result<BackupRestoreReport, String>> {
        Box::pin(async move {
            blocking(move || backup::restore_cloud(&provider))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn clear_cloud_sync(&self, provider: String) -> LocalBoxFuture<'static, Result<(), String>> {
        Box::pin(async move {
            blocking(move || backup::clear_cloud(&provider))
                .await
                .map_err(|e| e.to_string())?
        })
    }

    fn open_data_dir(&self) -> Result<(), String> {
        backup::open_data_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::parse_filter_extensions;

    #[test]
    fn parse_filter_extensions_handles_json_and_csv() {
        assert_eq!(parse_filter_extensions("[\"exe\"]"), vec!["exe"]);
        assert_eq!(
            parse_filter_extensions(".mioclipextz, zip"),
            vec!["mioclipextz", "zip"]
        );
        assert_eq!(
            parse_filter_extensions("[\".json\", \"*.miocliprules\"]"),
            vec!["json", "miocliprules"]
        );
    }
}
