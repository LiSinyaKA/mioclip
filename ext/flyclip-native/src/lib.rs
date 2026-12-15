//! The NSH adapter keeps selection text and execution in the shared Rust runtime.
mod extensions;
mod install;
use flyclip_core::{AppCaptureMode, AppRule, Place, win};
use flyclip_runtime::{
    action_runner,
    capture::{self, Message, Shared},
    catalog,
    settings::{self, Settings},
    types::*,
};
use nsh_core::prelude::*;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, atomic::Ordering},
};
use windows::Win32::UI::{
    HiDpi::GetDpiForWindow,
    WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId},
};

#[native_module("flyclip-native")]
fn native(registry: &mut Registry) {
    registry.module::<Toolbar>();
}
/// FlyClip selection and settings controller.
#[module]
pub struct Toolbar;

struct Model {
    prefs: Settings,
    shared: Arc<Shared>,
    entries: Vec<flyclip_ext::registry::ExtensionEntry>,
    actions: Arc<Vec<Offer>>,
    options: Arc<HashMap<String, String>>,
    buttons: Vec<LiveButton>,
    source: isize,
    event: String,
    revision: u32,
    started: bool,
}

static MODEL: LazyLock<Mutex<Model>> = LazyLock::new(|| {
    let mut prefs = settings::config_path()
        .map(|path| Settings::load(&path).0)
        .unwrap_or_default();
    let shared = Shared::new(
        prefs.auto_trigger,
        prefs.clipboard_fallback,
        prefs.hold_trigger,
        prefs.hold_trigger_ms,
        prefs.app_rules.clone(),
    );
    let (entries, actions) = catalog::load_all(&prefs);
    let options = catalog::flatten_options(&entries, &prefs.extension_options);
    let started = prefs.auto_trigger && capture::spawn(shared.clone(), deliver).is_ok();
    if !started {
        prefs.auto_trigger = false;
    }
    Mutex::new(Model {
        prefs,
        shared,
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
    fn dismiss(&mut self) {
        self.buttons.clear();
        self.source = 0;
        self.event = "hide".into();
        self.shared.set_bar_hwnd(0);
    }
    fn snapshot(&self) -> String {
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
        json!({"language":self.prefs.language,"appearance":self.prefs.theme,"offset":self.prefs.bar_offset,"hotkey":self.prefs.hotkey,
        "updatePriority":self.prefs.extra.get("update priority").and_then(|v|v.as_str()).filter(|s|*s=="official").unwrap_or("mirror"),
        "shortcutEnabled":self.prefs.extra.get("shortcut enabled").and_then(|v|v.as_bool()).unwrap_or(false),
        "accent":self.prefs.extra.get("accent").and_then(|v|v.as_str()).unwrap_or("blue"),
        "material":self.prefs.extra.get("window material").and_then(|v|v.as_str()).unwrap_or("window"),
        "auto":self.prefs.auto_trigger,"hold":self.prefs.hold_trigger,"fallback":self.prefs.clipboard_fallback,"delay":self.prefs.hold_trigger_ms,"extensions":entries,"apps":rules,"sites":self.prefs.excluded_urls}).to_string()
    }
    fn change(&mut self, key: &str, value: &str, enabled: bool) -> Result<(), String> {
        let mut next = self.prefs.clone();
        let value = value.trim();
        match key {
            "refresh" => {}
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
            "hold" => next.hold_trigger = enabled,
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
        if matches!(key, "app" | "mode") {
            self.shared.update_app_rules(next.app_rules.clone());
        }
        if matches!(
            key,
            "extension" | "reorder" | "options" | "separator" | "refresh"
        ) {
            let (entries, actions) = catalog::load_all(&next);
            self.options = Arc::new(catalog::flatten_options(&entries, &next.extension_options));
            self.actions = Arc::new(actions);
            self.entries = entries;
        }
        self.prefs = next;
        Ok(())
    }
}
fn deliver(event: Message) {
    let mut m = MODEL.lock().unwrap();
    let Message::Show(s, hotkey) = event else {
        m.dismiss();
        return;
    };
    if (!hotkey && !m.prefs.auto_trigger) || !catalog::allowed(&m.prefs, &s, hotkey) {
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
        labels.push(json!({"title":offer.action.title,"icon":offer.custom_icon.as_ref().or(offer.action.icon.as_ref()),"separator":separator}));
        buttons.push(button);
        separator = false;
    }
    if buttons.is_empty() {
        m.dismiss();
        return;
    }

    let anchor = s
        .anchor(m.prefs.bar_offset)
        .unwrap_or_else(|| flyclip_core::Anchor::at(s.mouse_end, Place::Below));
    // SAFETY: no ownership of the source window, invalid handles return zero.
    let scale = unsafe { GetDpiForWindow(win::to_hwnd(s.hwnd)) }.max(96) as f64 / 96.;
    let y = if anchor.place == Place::Above && anchor.avoid_top as f64 > 48. * scale {
        anchor.avoid_top as f64 / scale - 44.
    } else {
        anchor.avoid_bottom as f64 / scale
    };
    let rev = m.revision.wrapping_add(1);
    m.event = json!({"x":anchor.x as f64/scale,"y":y,"labels":labels,"rev":rev}).to_string();
    m.revision = rev;
    m.buttons = buttons;
    m.source = s.hwnd;
}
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
    /// Open only the configured extension folder, never a caller-supplied path.
    pub fn open_folder() -> bool {
        let Some(path) = settings::extensions_dir() else {
            return false;
        };
        std::fs::create_dir_all(&path).is_ok()
            && std::process::Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .is_ok()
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
                    if let Ok(hwnd) = FindWindowW(None, windows::core::w!("FlyClip Actions")) {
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
    /// Execute a current button and return whether to keep the toolbar visible.
    pub fn run(revision: u32, index: u32) -> bool {
        let mut m = MODEL.lock().unwrap();
        if m.revision != revision || win::foreground_window() != Some(win::to_hwnd(m.source)) {
            return false;
        }
        let Some(button) = m.buttons.get(index as usize) else {
            return false;
        };
        let job = button.job(&m.actions, &m.options);
        let stay = job.actions[job.index].action.stay_visible;
        if !stay {
            m.dismiss();
        }
        let modifiers = flyclip_exec::current_modifiers();
        std::thread::spawn(move || action_runner::run_job(job, modifiers));
        stay
    }
}
