//! Everything that lives on the UI thread.
//!
//! Slint components are not `Send`, so there is exactly one place they may
//! exist and this is it. Every other thread — capture, tray callbacks, hotkeys,
//! action execution — reaches the app by posting to the event loop, never by
//! holding a reference.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use flyclip_core::{Anchor, Place, Selection, win as core_win};
use flyclip_ext::registry::{self, ExtensionEntry, ExtensionState};
use flyclip_ext::requirement::Context;
use flyclip_ext::{CompiledAction, Extension, compile_extension};
use flyclip_ui::{Bar, ExtensionItem, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::capture::{Message, Shared};
use crate::settings::{self, Settings};
use crate::tray::{Command, Tray};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Capture-thread messages waiting for the event loop.
///
/// A queue plus `invoke_from_event_loop` rather than a polling timer: the UI
/// thread stays asleep until there is something to do.
static QUEUE: Mutex<Vec<Message>> = Mutex::new(Vec::new());

/// One button currently on the bar.
struct LiveButton {
    /// Index into `App::actions`. Stored explicitly because the visible buttons
    /// are a filtered view — using a button's own position to index the action
    /// list would fire the wrong one as soon as any action failed to match.
    action: usize,
    /// What this button acts on: narrowed by requirements, then by regex.
    text: String,
    full_text: String,
    /// The text is not read yet; this button must fetch it before running.
    ///
    /// Carries the process because that is the only thing the fetch needs and
    /// the foreground window may well have changed by the time it happens.
    deferred: Option<String>,
}

pub struct App {
    bar: Bar,
    main: MainWindow,
    tray: Tray,
    /// Both exist purely to stay alive: the beacon window listens for a second
    /// instance, and dropping the hotkey manager unregisters the hotkey.
    _beacon: crate::single::Beacon,
    _hotkey: Option<global_hotkey::GlobalHotKeyManager>,
    actions: Arc<Vec<CompiledAction>>,
    options: Arc<HashMap<String, String>>,
    live: Vec<LiveButton>,
    settings: Settings,
    shared: Arc<Shared>,
    extensions: Vec<ExtensionEntry>,
}

/// Build everything, on the thread that will run the event loop.
///
/// Called *before* the loop starts, not from inside it. Slint only materialises
/// a native window once the loop has had a turn, and a component created inside
/// a callback has not had one yet — `show()` there returns before the window
/// exists and the HWND comes back `None`. Creating the components here and
/// [`realize`]-ing them from the first callback is the sequence that works.
///
/// The tray, the beacon and the hotkey manager all want the thread whose
/// message pump dispatches to them. That is this thread either way.
pub fn build(settings: Settings, shared: Arc<Shared>) -> anyhow::Result<()> {
    let bar = Bar::new()?;
    bar.on_activated(on_bar_click);

    let main = MainWindow::new()?;
    main.set_version(env!("CARGO_PKG_VERSION").into());
    let tray = Tray::create(settings.auto_trigger, dispatch)?;
    let beacon = crate::single::Beacon::create(raise)?;
    let hotkey = register_hotkey(&settings.hotkey);

    let (extensions, actions) = load_actions();

    APP.with(|slot| {
        *slot.borrow_mut() = Some(App {
            bar,
            main,
            tray,
            _beacon: beacon,
            _hotkey: hotkey,
            actions: Arc::new(actions),
            options: Arc::new(HashMap::new()),
            live: Vec::new(),
            settings,
            shared,
            extensions,
        });
    });

    APP.with(|slot| {
        let borrow = slot.borrow();
        let app = borrow.as_ref().expect("just installed");
        wire_main_window(&app.main);
        app.publish();
    });

    Ok(())
}

/// Create the bar's native window and make it non-activating.
///
/// Must run from inside the event loop, and at startup rather than on the first
/// selection: creating the window briefly activates it, which is exactly what
/// the bar must never do while the user has something selected.
pub fn realize() {
    APP.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(app) = borrow.as_mut() else { return };
        if let Err(e) = app.bar.realize() {
            tracing::error!("could not create the action bar window: {e}");
            let _ = slint::quit_event_loop();
            return;
        }
        // The capture thread needs this to tell a click on the bar from a click
        // anywhere else; see `capture::Shared::bar_hwnd`.
        match app.bar.hwnd() {
            Some(hwnd) => app.shared.set_bar_hwnd(hwnd.0 as isize),
            None => tracing::warn!("the bar has no window handle; clicks on it will dismiss it"),
        }
    });
}

/// Register the passive-mode hotkey.
///
/// A failure here is reported and survived. The hotkey is a convenience, and
/// the most likely cause — another program already owns that combination — is
/// something the user can fix in settings without flyclip refusing to run.
fn register_hotkey(spec: &str) -> Option<global_hotkey::GlobalHotKeyManager> {
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    let hotkey: global_hotkey::hotkey::HotKey = match spec.parse() {
        Ok(hotkey) => hotkey,
        Err(e) => {
            tracing::warn!("{spec:?} is not a usable hotkey: {e}");
            return None;
        }
    };

    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(e) => {
            tracing::warn!("could not start the hotkey manager: {e}");
            return None;
        }
    };
    if let Err(e) = manager.register(hotkey) {
        tracing::warn!("could not register {spec:?}: {e}");
        return None;
    }

    GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
        // Both edges arrive; capturing on release too would fire twice.
        if event.state == HotKeyState::Pressed {
            let _ = slint::invoke_from_event_loop(request_hotkey_capture);
        }
    }));
    tracing::info!("passive capture hotkey: {spec}");
    Some(manager)
}

/// Hand a capture-thread message to the event loop.
pub fn deliver(message: Message) {
    QUEUE.lock().expect("queue mutex").push(message);
    let _ = slint::invoke_from_event_loop(drain);
}

/// Run a tray command. Called on the UI thread.
pub fn dispatch(command: Command) {
    APP.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(app) = borrow.as_mut() else { return };
        match command {
            Command::ShowMain => app.show_main(),
            Command::ToggleAuto => app.set_auto_trigger(!app.settings.auto_trigger),
            Command::OpenExtensions => app.open_extensions_dir(),
            Command::Quit => {
                let _ = slint::quit_event_loop();
            }
        }
    });
}

/// What a second instance asks for. A plain `fn` so it can be handed to the
/// beacon window without capturing anything.
pub fn raise() {
    dispatch(Command::ShowMain);
}

/// Ask the capture thread for a one-off capture. Bound to the global hotkey.
pub fn request_hotkey_capture() {
    APP.with(|slot| {
        if let Some(app) = slot.borrow().as_ref() {
            app.shared.request_hotkey_capture();
        }
    });
}

fn drain() {
    let messages = std::mem::take(&mut *QUEUE.lock().expect("queue mutex"));
    APP.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(app) = borrow.as_mut() else { return };
        for message in messages {
            match message {
                Message::Dismiss => {
                    tracing::debug!("dismissed");
                    app.bar.hide();
                }
                Message::Show(selection) => app.show_bar(&selection),
            }
        }
    });
}

impl App {
    /// Match the selection against every action and show the survivors.
    fn show_bar(&mut self, selection: &Selection) {
        tracing::debug!(
            process = %selection.process,
            method = ?selection.method,
            pos_level = ?selection.pos_level,
            chars = selection.text.chars().count(),
            deferred = selection.deferred,
            // Everything the anchor is derived from. Where the bar ends up
            // horizontally is either the centring or the screen-edge clamp, and
            // those look identical from the outside.
            mouse = ?(
                selection.mouse_start.x, selection.mouse_start.y,
                selection.mouse_end.x, selection.mouse_end.y,
            ),
            text_rect = ?(
                selection.start_top.x, selection.start_top.y,
                selection.end_bottom.x, selection.end_bottom.y,
            ),
            "selection arrived"
        );
        let context = Context {
            options: &self.options,
            ..Context::default()
        };

        let mut labels = Vec::new();
        self.live.clear();

        if selection.deferred {
            // No text, so nothing can be narrowed. Every action is offered and
            // the decision is made after the click, when the text is in hand —
            // see `on_bar_click`. Offering the unconditional ones only would be
            // tidier to look at and wrong in the case that matters: a URL
            // selected in an app like this would silently lose its "open"
            // button, which is exactly the button wanted.
            for (index, action) in self.actions.iter().enumerate() {
                labels.push(action.title.clone());
                self.live.push(LiveButton {
                    action: index,
                    text: String::new(),
                    full_text: String::new(),
                    deferred: Some(selection.process.clone()),
                });
            }
        } else {
            for (index, action) in self.actions.iter().enumerate() {
                let Some(hit) =
                    action
                        .matcher
                        .evaluate(&selection.text, &selection.process, &context)
                else {
                    continue;
                };
                labels.push(action.title.clone());
                self.live.push(LiveButton {
                    action: index,
                    text: hit.matched,
                    full_text: selection.text.clone(),
                    deferred: None,
                });
            }
        }

        if labels.is_empty() {
            tracing::debug!("no action matched this selection; nothing to show");
            self.bar.hide();
            return;
        }

        self.bar.set_actions(&labels);
        let anchor = selection
            .anchor(self.settings.bar_offset)
            .unwrap_or_else(|| Anchor::at(core_win::cursor_pos(), Place::Below));
        match self.bar.show_at(anchor) {
            Ok(()) => tracing::debug!(
                actions = labels.len(),
                x = anchor.x,
                avoid = ?(anchor.avoid_top, anchor.avoid_bottom),
                place = ?anchor.place,
                "bar shown"
            ),
            Err(e) => tracing::warn!("could not show the bar: {e}"),
        }
    }

    fn show_main(&self) {
        // Checked on the way in rather than watched continuously: it can only
        // become true while capturing, and this is the moment the user is
        // actually looking at the setting it explains.
        self.main
            .set_clipboard_stood_down(flyclip_core::capture::clipboard::stood_down());
        if let Err(e) = self.main.show() {
            tracing::warn!("could not show the main window: {e}");
            return;
        }
        // Already visible but behind something else is the common case when a
        // second instance is started, and `show` alone would not raise it.
        self.main.window().set_minimized(false);
    }

    fn set_auto_trigger(&mut self, enabled: bool) {
        self.settings.auto_trigger = enabled;
        self.shared
            .auto_trigger
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.tray.set_auto_trigger(enabled);
        self.main.set_enabled(enabled);
        self.persist();
    }

    fn set_clipboard_fallback(&mut self, enabled: bool) {
        self.settings.clipboard_fallback = enabled;
        self.shared
            .clipboard_fallback
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.main.set_clipboard_fallback(enabled);
        self.persist();
    }

    fn set_start_with_windows(&mut self, enabled: bool) {
        match crate::autostart::set(enabled) {
            Ok(()) => {
                self.settings.start_with_windows = enabled;
                self.persist();
            }
            // Leave the switch where it was: showing it on when the registry
            // says otherwise would be a lie the user acts on.
            Err(e) => tracing::warn!("could not change the autostart entry: {e}"),
        }
        self.main
            .set_start_with_windows(self.settings.start_with_windows);
    }

    fn open_extensions_dir(&self) {
        let Some(dir) = settings::extensions_dir() else {
            return;
        };
        // Created on demand: the folder is not worth making until someone goes
        // looking for it, but opening a path that does not exist just fails.
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("could not create {}: {e}", dir.display());
            return;
        }
        if let Err(e) = flyclip_exec::open_path(&dir.to_string_lossy()) {
            tracing::warn!("could not open {}: {e}", dir.display());
        }
    }

    /// Push the whole of the current state into the main window.
    fn publish(&self) {
        self.main.set_enabled(self.settings.auto_trigger);
        self.main
            .set_clipboard_fallback(self.settings.clipboard_fallback);
        self.main
            .set_start_with_windows(self.settings.start_with_windows);
        self.main.set_hotkey(self.settings.hotkey.clone().into());
        self.main.set_bar_offset(self.settings.bar_offset);
        self.main.set_hotkey_active(self._hotkey.is_some());

        let items: Vec<ExtensionItem> = self.extensions.iter().map(describe).collect();
        let enabled = self
            .extensions
            .iter()
            .filter(|e| e.is_enabled())
            .count();
        self.main.set_extension_count(self.extensions.len() as i32);
        self.main.set_enabled_extension_count(enabled as i32);
        self.main.set_extensions(ModelRc::new(VecModel::from(items)));
    }

    fn persist(&self) {
        let Some(path) = settings::config_path() else {
            tracing::warn!("APPDATA is not set; settings will not be saved");
            return;
        };
        if let Err(e) = self.settings.save(&path) {
            tracing::warn!("could not save settings to {}: {e}", path.display());
        }
    }
}

/// Describe an extension for the list in the main window.
fn describe(entry: &ExtensionEntry) -> ExtensionItem {
    let detail = match &entry.state {
        ExtensionState::Failed => entry
            .error
            .clone()
            .unwrap_or_else(|| "无法加载".into()),
        _ => {
            let mut detail = format!("{} 个动作", entry.action_count);
            if !entry.warnings.is_empty() {
                detail.push_str(&format!(" · {} 条警告", entry.warnings.len()));
            }
            detail
        }
    };
    ExtensionItem {
        name: entry.name.clone().into(),
        detail: detail.into(),
        enabled: entry.is_enabled(),
        failed: matches!(entry.state, ExtensionState::Failed),
    }
}

fn wire_main_window(window: &MainWindow) {
    window.on_navigate({
        let weak = window.as_weak();
        move |page| {
            if let Some(window) = weak.upgrade() {
                window.set_page(page);
            }
        }
    });
    window.on_toggle_enabled(|| {
        APP.with(|slot| {
            let mut borrow = slot.borrow_mut();
            if let Some(app) = borrow.as_mut() {
                app.set_auto_trigger(!app.settings.auto_trigger);
            }
        });
    });
    window.on_toggle_clipboard_fallback(|| {
        APP.with(|slot| {
            let mut borrow = slot.borrow_mut();
            if let Some(app) = borrow.as_mut() {
                app.set_clipboard_fallback(!app.settings.clipboard_fallback);
            }
        });
    });
    window.on_toggle_start_with_windows(|| {
        APP.with(|slot| {
            let mut borrow = slot.borrow_mut();
            if let Some(app) = borrow.as_mut() {
                app.set_start_with_windows(!app.settings.start_with_windows);
            }
        });
    });
    window.on_toggle_extension(|index| {
        tracing::info!(index, "enabling and disabling extensions is not wired up yet");
    });
    window.on_import_extension(|| {
        APP.with(|slot| {
            if let Some(app) = slot.borrow().as_ref() {
                app.open_extensions_dir();
            }
        });
    });
}

/// A bar button was clicked.
///
/// Lifts everything the action needs into owned values, then leaves the UI
/// thread. Running here would freeze the bar — and if the target app happened
/// to be flyclip itself, deadlock outright.
fn on_bar_click(index: i32) {
    let job = APP.with(|slot| {
        let borrow = slot.borrow();
        let app = borrow.as_ref()?;
        let button = app.live.get(index as usize)?;
        let action = app.actions.get(button.action)?;
        if !action.stay_visible {
            app.bar.hide();
        }
        Some(Job {
            actions: Arc::clone(&app.actions),
            options: Arc::clone(&app.options),
            index: button.action,
            text: button.text.clone(),
            full_text: button.full_text.clone(),
            deferred: button.deferred.clone(),
        })
    });
    let Some(job) = job else { return };

    // Read now, on the click: by the time the worker starts the user has let go.
    let modifiers = flyclip_exec::current_modifiers();
    let spawned = std::thread::Builder::new()
        .name("flyclip-action".into())
        .spawn(move || {
            let Some(action) = job.actions.get(job.index) else {
                return;
            };

            // A deferred selection's text is read here and nowhere else. This
            // is the thread to do it on: it belongs to nothing, and the wait —
            // which can be a second when another program is sitting on the
            // clipboard — falls after the click rather than before the bar.
            let (full_text, matched) = match &job.deferred {
                None => (job.full_text.clone(), job.text.clone()),
                Some(process) => {
                    let started = std::time::Instant::now();
                    let Some(text) = flyclip_core::fetch_deferred_text(process) else {
                        tracing::warn!("{}: could not read the selection", action.title);
                        return;
                    };
                    tracing::debug!(
                        took_ms = started.elapsed().as_millis() as u64,
                        chars = text.chars().count(),
                        "read the deferred selection on click"
                    );

                    // The button was offered without knowing what it would act
                    // on, so the requirement it carries has not been checked
                    // yet. Checking it now is the difference between declining
                    // and doing the wrong thing confidently — opening a search
                    // for something that was never a URL, say.
                    let context = Context {
                        options: &job.options,
                        ..Context::default()
                    };
                    match action.matcher.evaluate(&text, process, &context) {
                        Some(hit) => (text, hit.matched),
                        None => {
                            tracing::info!(
                                "{}: does not apply to this selection",
                                action.title
                            );
                            return;
                        }
                    }
                }
            };

            let invocation = flyclip_exec::Invocation {
                full_text: &full_text,
                matched: &matched,
                options: &job.options,
                modifiers,
                // Assumed until the capture layer can report it; the cost of
                // being wrong is a `paste-result` that only copies.
                can_paste: true,
            };
            match flyclip_exec::run(action, &invocation) {
                Ok(flyclip_exec::Effect::None) => {}
                Ok(effect) => tracing::info!(?effect, "result windows are not built yet"),
                Err(e) => tracing::warn!("{}: {e}", action.title),
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start the action thread: {e}");
    }
}

struct Job {
    actions: Arc<Vec<CompiledAction>>,
    options: Arc<HashMap<String, String>>,
    index: usize,
    text: String,
    full_text: String,
    deferred: Option<String>,
}

/// Everything the bar can offer: the built-ins, plus whatever is installed.
///
/// A broken extension becomes a failed entry in the list and nothing more.
/// Refusing to start because one config on disk is malformed would be the
/// worst possible failure mode for a program that lives in the tray.
fn load_actions() -> (Vec<ExtensionEntry>, Vec<CompiledAction>) {
    let mut actions = builtin_actions();
    let mut entries = Vec::new();

    if let Some(dir) = settings::extensions_dir()
        && dir.is_dir()
    {
        match registry::scan_directory(&dir) {
            Ok(scanned) => entries = scanned,
            Err(e) => tracing::warn!("could not scan {}: {e}", dir.display()),
        }
    }

    for entry in &entries {
        if !entry.is_enabled() {
            continue;
        }
        let Some(extension) = &entry.extension else {
            continue;
        };
        match compile_extension(extension) {
            Ok(compiled) => {
                for warning in &compiled.warnings {
                    tracing::warn!("{}: {warning}", entry.name);
                }
                actions.extend(compiled.actions);
            }
            Err(e) => tracing::warn!("{}: {e}", entry.name),
        }
    }

    (entries, actions)
}

/// The built-in action set, built through the same model boundary a package
/// extension goes through — so the built-ins double as a check that the model
/// can express what we ask users to express.
fn builtin_actions() -> Vec<CompiledAction> {
    let root = serde_json::json!({
        "name": "flyclip",
        "actions": [
            { "title": "复制", "command": "copy" },
            { "title": "搜索", "url": "https://www.bing.com/search?q={flyclip text}", "clean query": true },
            { "title": "打开链接", "url": "{flyclip text}", "requirements": ["url"] },
            { "title": "发邮件", "command": "mail", "requirements": ["email"] },
            { "title": "大写", "command": "upper", "after": "paste-result" },
            { "title": "小写", "command": "lower", "after": "paste-result" }
        ]
    });

    let built = match Extension::from_value(&root) {
        Ok(built) => built,
        Err(e) => {
            tracing::error!("the built-in actions do not build: {e}");
            return Vec::new();
        }
    };
    match compile_extension(&built.extension) {
        Ok(compiled) => compiled.actions,
        Err(e) => {
            tracing::error!("the built-in actions do not compile: {e}");
            Vec::new()
        }
    }
}

/// Where extensions live, for the log line at startup.
pub fn extensions_dir_display() -> String {
    settings::extensions_dir()
        .as_deref()
        .map(PathBuf::from)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<APPDATA not set>".into())
}
