//! The NSH adapter keeps selection text and execution in the shared Rust runtime.
mod extensions;
mod install;
mod protocol;
mod stats;
mod sub_bridge;
use mioclip_core::{AppCaptureMode, AppRule, Place, manifest::CompiledRules, win};
use mioclip_runtime::{
    action_runner,
    capture::{self, Message, Shared},
    catalog,
    settings::{self, Settings},
    subscriptions::SubscriptionManager,
    types::*,
};
use nsh_core::prelude::*;
use serde_json::json;
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, atomic::Ordering},
};
use windows::Win32::UI::{
    HiDpi::GetDpiForWindow,
    WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId},
};

#[native_module("mioclip-native")]
fn native(registry: &mut Registry) {
    registry.module::<Toolbar>();
}
/// MioClip selection and settings controller.
#[module]
pub struct Toolbar;

struct Model {
    prefs: Settings,
    subs: SubscriptionManager,
    compiled_rules: Arc<CompiledRules>,
    shared: Arc<Shared>,
    stats: stats::UsageStats,
    entries: Vec<mioclip_ext::registry::ExtensionEntry>,
    actions: Arc<Vec<Offer>>,
    options: Arc<HashMap<String, String>>,
    buttons: Vec<LiveButton>,
    source: isize,
    event: String,
    revision: u32,
    started: bool,
}

const DEFAULT_DEBUG_FILTER: &str = "mioclip_native=debug,mioclip_runtime=debug,mioclip_core=debug,mioclip_exec=debug,mioclip_ext=info";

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

fn init_tracing() {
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

    let log_path: Option<PathBuf> =
        settings::config_path().and_then(|p| p.parent().map(|dir| dir.join("mioclip.log")));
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
}

static MODEL: LazyLock<Mutex<Model>> = LazyLock::new(|| {
    init_tracing();
    protocol::register_if_packaged();
    let mut prefs = settings::config_path()
        .map(|path| Settings::load(&path).0)
        .unwrap_or_default();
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
    let options = catalog::flatten_options(&entries, &prefs.extension_options);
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
        source: 0,
        event: String::new(),
        revision: 0,
        started,
    })
});
impl Model {
    fn is_english(&self) -> bool {
        self.prefs.language == 2 || (self.prefs.language == 0 && !mioclip_core::system_is_chinese())
    }

    fn refresh_rules(&mut self) {
        let compiled = Arc::new(self.subs.compile(&self.prefs));
        self.compiled_rules = Arc::clone(&compiled);
        self.shared.update_compiled_rules(compiled);
    }

    fn dismiss(&mut self) {
        let was_active = self.source != 0 || !self.buttons.is_empty();
        self.buttons.clear();
        self.source = 0;
        self.shared.set_bar_hwnd(0);
        if was_active {
            self.event = "hide".into();
            EVENT_WAITER.notify();
        } else {
            self.event.clear();
        }
    }
    fn snapshot(&mut self) -> String {
        let entries: Vec<_> = self
            .entries
            .iter()
            .map(|e| extensions::describe(e, &self.prefs))
            .collect();
        let rules: Vec<_> = self
            .prefs
            .app_rules
            .iter()
            .map(|r| json!({"pattern":r.pattern,"mode":r.mode.as_str()}))
            .collect();
        let subscriptions = self.subs.describe_all(self.is_english());
        let mut preview = Vec::new();
        let mut separator = false;
        for offer in self.actions.iter() {
            if offer.is_separator {
                separator = !preview.is_empty();
                continue;
            }
            preview.push(offer_label(offer, separator));
            separator = false;
        }
        let today_stats = self.stats.today_summary(stats::LocalNow::now());
        json!({"language":self.prefs.language,"appearance":self.prefs.theme,"clickFeedback":self.prefs.click_feedback.as_u8(),"offset":self.prefs.bar_offset,"hotkey":self.prefs.hotkey,
        "updatePriority":self.prefs.extra.get("update priority").and_then(|v|v.as_str()).filter(|s|*s=="official").unwrap_or("mirror"),
        "shortcutEnabled":self.prefs.extra.get("shortcut enabled").and_then(|v|v.as_bool()).unwrap_or(false),
        "accent":self.prefs.extra.get("accent").and_then(|v|v.as_str()).unwrap_or("blue"),
        "material":self.prefs.extra.get("window material").and_then(|v|v.as_str()).unwrap_or("window"),
        "silentStart":self.prefs.extra.get("silent start").and_then(|v|v.as_bool()).unwrap_or(false),
        "auto":self.prefs.auto_trigger,"hold":self.prefs.hold_trigger,"fallback":self.prefs.clipboard_fallback,"delay":self.prefs.hold_trigger_ms,"extensions":entries,"preview":preview,"apps":rules,"sites":self.prefs.excluded_urls,"subscriptions":subscriptions,"activeRuleCount":self.compiled_rules.active_rule_count(),
        "todayStats":today_stats}).to_string()
    }
    fn change(&mut self, key: &str, value: &str, enabled: bool) -> Result<(), String> {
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
                next.auto_trigger = enabled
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
                    .ok_or("Invalid offset")?
            }
            "shortcut" if !value.is_empty() => {
                next.hotkey = value.to_string();
                next.extra.insert("shortcut enabled".into(), json!(enabled));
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
                    .ok_or("长按时长应为 200 到 2000 毫秒")?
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
                    next.app_rules.retain(|r| r.pattern != value)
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
            "extension" | "reorder" | "options" | "icon" | "separator" | "refresh"
        ) {
            let (entries, actions) = catalog::load_all(&next);
            self.options = Arc::new(catalog::flatten_options(&entries, &next.extension_options));
            self.actions = Arc::new(actions);
            self.entries = entries;
        }
        self.prefs = next;
        if update_rules {
            self.refresh_rules();
        }
        Ok(())
    }
}
fn offer_label(offer: &mioclip_runtime::types::Offer, separator: bool) -> serde_json::Value {
    json!({
        "title": offer.action.title,
        "icon": offer.custom_icon.as_ref().or(offer.action.icon.as_ref()),
        "separator": separator,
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
    for item in catalog::match_actions(&s, &m.actions, &m.options) {
        let Some(button) = item else {
            separator = !buttons.is_empty();
            continue;
        };
        let offer = &m.actions[button.action];
        labels.push(offer_label(offer, separator));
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
    // SAFETY: no ownership of the source window, invalid handles return zero.
    let scale = unsafe { GetDpiForWindow(win::to_hwnd(s.hwnd)) }.max(96) as f64 / 96.;
    let placed_above = anchor.place == Place::Above && anchor.avoid_top as f64 > 47. * scale;
    let y = if placed_above {
        anchor.avoid_top as f64 / scale - 43.
    } else if anchor.place == Place::Above
        && s.pos_level != mioclip_core::PosLevel::SelFull
        && (anchor.avoid_bottom - s.mouse_end.y) as f64 > 240. * scale
    {
        // Tall upward mouse-only selection hit the top edge of the screen: stay just below
        // the cursor rather than jumping hundreds of pixels down to the start of the drag.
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
    m.event = json!({
        "x": anchor.x as f64 / scale,
        "y": y,
        "place": if placed_above { "above" } else { "below" },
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

impl std::future::Future for WaitEventFuture<'_> {
    type Output = ();

    fn poll(
        self: std::pin::Pin<&mut Self>,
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
#[module]
impl Toolbar {
    /// Inspect a downloaded or local package before asking the user to confirm.
    pub async fn prepare_install(kind: String, value: String) -> Result<String, String> {
        blocking(move || install::prepare(&kind, value).map_err(|e| format!("{e:#}")))
            .await
            .map_err(|e| e.to_string())?
    }
    /// Commit only the staged package displayed in the confirmation dialog.
    pub async fn finish_install(ticket: String, confirm: bool) -> Result<(), String> {
        blocking(move || install::finish(&ticket, confirm).map_err(|e| format!("{e:#}")))
            .await
            .map_err(|e| e.to_string())?
    }
    /// Check all cloud-installed extensions concurrently and stage upgrades.
    pub async fn prepare_update_all() -> Result<String, String> {
        blocking(|| install::prepare_update_all().map_err(|e| format!("{e:#}")))
            .await
            .map_err(|e| e.to_string())?
    }
    /// Commit or discard staged batch cloud extension updates.
    pub async fn finish_update_all(ticket: String, confirm: bool) -> Result<String, String> {
        blocking(move || install::finish_update_all(&ticket, confirm).map_err(|e| format!("{e:#}")))
            .await
            .map_err(|e| e.to_string())?
    }
    /// Permanently delete an external extension folder and its persisted preferences.
    pub async fn uninstall_extension(id: String) -> Result<(), String> {
        blocking(move || install::uninstall(&id).map_err(|e| format!("{e:#}")))
            .await
            .map_err(|e| e.to_string())?
    }
    /// Open only the configured extension folder, never a caller-supplied path.
    pub fn open_folder() -> bool {
        let Some(path) = settings::extensions_dir() else {
            return false;
        };
        mioclip_exec::open_dir_in_default_manager(path)
    }
    /// List GUI process names without exposing window titles to the interface.
    pub fn running_apps(all: bool) -> String {
        let mut names: Vec<_> = win::enumerate_running_gui_apps(all)
            .into_iter()
            .map(|app| app.process_name)
            .collect();
        names.sort_by_key(|s| s.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        json!(names).to_string()
    }
    /// Read the public preferences and registered actions.
    pub fn snapshot() -> String {
        MODEL.lock().unwrap().snapshot()
    }
    /// Persist one setting in the profile. Returns an error message on failure.
    pub fn change(key: String, value: String, enabled: bool) -> String {
        MODEL
            .lock()
            .unwrap()
            .change(&key, &value, enabled)
            .err()
            .unwrap_or_default()
    }
    /// Capture the current selection even when automatic selection is paused.
    pub fn trigger() -> bool {
        let mut m = MODEL.lock().unwrap();
        if !m.started {
            if capture::spawn(m.shared.clone(), deliver).is_err() {
                return false;
            }
            m.started = true;
        }
        m.shared.request_hotkey_capture();
        true
    }
    /// Drain the pending show or dismiss message.
    pub fn poll() -> String {
        let mut m = MODEL.lock().unwrap();
        if m.source != 0 {
            if win::foreground_window() != Some(win::to_hwnd(m.source)) {
                m.dismiss();
            } else if m.shared.bar_hwnd.load(Ordering::Acquire) == 0 {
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
    /// Release the current selection.
    pub fn dismiss() {
        MODEL.lock().unwrap().dismiss();
    }
    /// Execute a current button and return `"done"`, `"stay"`, or `"ignored"`.
    pub fn run(revision: u32, index: u32) -> String {
        let mut m = MODEL.lock().unwrap();
        let fg = win::foreground_window();
        if m.revision != revision || fg != Some(win::to_hwnd(m.source)) {
            #[cfg(debug_assertions)]
            eprintln!(
                "[mioclip] Toolbar::run ignored: reason=rev_or_fg revision={revision} current_rev={} fg={fg:?} source={:#x} buttons_len={} index={index}",
                m.revision,
                m.source,
                m.buttons.len(),
            );
            return "ignored".into();
        }
        let Some(button) = m.buttons.get(index as usize) else {
            #[cfg(debug_assertions)]
            eprintln!(
                "[mioclip] Toolbar::run ignored: reason=missing_button revision={revision} current_rev={} fg={fg:?} source={:#x} buttons_len={} index={index}",
                m.revision,
                m.source,
                m.buttons.len(),
            );
            return "ignored".into();
        };
        let source_snap = win::window_snapshot(win::to_hwnd(m.source), Some(&button.process));
        let policy = m.compiled_rules.action_policy_for_window(&source_snap);
        let job = button.job_with_action_policy(&m.actions, &m.options, policy);
        let ext_id = m.actions[button.action].extension_id.clone();
        m.stats.record_extension(&ext_id, stats::LocalNow::now());
        let stay = job.actions[job.index].action.stay_visible;
        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
            if let Err(e) = AllowSetForegroundWindow(ASFW_ANY) {
                #[cfg(debug_assertions)]
                eprintln!("[mioclip] Toolbar::run AllowSetForegroundWindow(ASFW_ANY) failed: {e}");
                let _ = e;
            }
        }
        if !stay {
            // App.tsx owns the animated close after displaying button confirmation feedback;
            // clearing model state directly avoids racing with a redundant `hide` event.
            m.buttons.clear();
            m.source = 0;
            m.shared.set_bar_hwnd(0);
            if m.event == "hide" {
                m.event.clear();
            }
        }
        let modifiers = mioclip_exec::current_modifiers();
        std::thread::spawn(move || action_runner::run_job(job, modifiers));
        if stay { "stay".into() } else { "done".into() }
    }
    /// Drain deep-link URLs or file paths passed on cold startup.
    pub fn take_launch_args() -> String {
        json!(protocol::take_initial_links()).to_string()
    }
    /// Fetch and validate a rule subscription source before user confirmation.
    pub async fn probe_subscription(kind: String, value: String) -> Result<String, String> {
        sub_bridge::probe(kind, value).await
    }
    /// Install a staged rule subscription with the user's selected rule IDs.
    pub fn confirm_subscription(ticket: String, selected_json: String, confirm: bool) -> String {
        sub_bridge::confirm(ticket, selected_json, confirm)
    }
    /// Synchronize one subscription or all due subscriptions when `id` is empty.
    pub async fn sync_subscriptions(id: String, force: bool) -> Result<String, String> {
        sub_bridge::sync(id, force).await
    }
    /// Toggle, update URL, or remove a rule subscription or individual rule.
    pub async fn mutate_subscription(
        action: String,
        id: String,
        value: String,
        enabled: bool,
    ) -> Result<String, String> {
        sub_bridge::mutate(action, id, value, enabled).await
    }
    /// Wait asynchronously until the next show or hide toolbar event arrives.
    pub async fn wait_event() -> Result<String, String> {
        loop {
            {
                let mut m = MODEL.lock().unwrap();
                if !m.event.is_empty() {
                    return Ok(std::mem::take(&mut m.event));
                }
            }
            EVENT_WAITER.wait().await;
        }
    }
    /// Hint the OS to reclaim idle working-set pages when entering the tray.
    pub fn trim_memory() {
        mioclip_core::win::trim_working_set();
    }
    /// Query pre-aggregated popup and extension usage statistics (`today`, `7d`, `30d`, `6m`).
    pub fn usage_stats(range: String) -> String {
        MODEL
            .lock()
            .unwrap()
            .stats
            .query_range(&range, stats::LocalNow::now())
            .to_string()
    }
    /// Open a native file picker and return the selected file path, or empty string if cancelled.
    pub async fn pick_file_path(filters: String) -> String {
        nsh_core::prelude::blocking(move || {
            let exts: Vec<String> = filters
                .split(',')
                .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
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
}
