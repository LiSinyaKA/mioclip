//! Everything that lives on the GPUI main thread.
//!
//! GPUI owns the thread and its message pump; every other source of events —
//! the capture thread, tray callbacks, hotkeys, a second instance's beacon —
//! reaches the app by pushing onto one async channel, whose receiving task is
//! spawned inside the GPUI run loop. Nothing outside this thread ever touches
//! app state directly.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use flyclip_core::{Anchor, Place, Selection, win as core_win};
use flyclip_ext::registry::{self, ExtensionEntry};
use flyclip_ext::requirement::Context;
use flyclip_ext::{CompiledAction, Extension, compile_extension_in};
use flyclip_ui::settings_view::SettingsCallbacks;
use flyclip_ui::{Bar, BarEntry, Icon, SettingsView, Tooltip, named_icon};
use gpui::{App, TitlebarOptions, WindowBounds, WindowKind, WindowOptions, prelude::*};

use crate::capture::{Message, Shared};
use crate::settings::{self, Settings};
use crate::tray::{Command, Tray};

/// The identity an extension is known by in settings: identifier when it has
/// one, display name otherwise.
fn entry_id(entry: &ExtensionEntry) -> String {
    entry
        .identifier
        .clone()
        .unwrap_or_else(|| entry.name.clone())
}

fn is_separator(entry: &ExtensionEntry) -> bool {
    entry_id(entry).starts_with("flyclip.separator")
}

/// One action on offer, plus where it came from.
struct Offer {
    action: CompiledAction,
    builtin: bool,
    is_separator: bool,
    custom_icon: Option<String>,
}

/// Everything the UI thread owns, as one GPUI entity.
pub struct AppFrame {
    bar: Bar,
    tooltip: Tooltip,
    settings_window: Option<gpui::WindowHandle<SettingsView>>,
    /// The gpui id of the settings window, to notice its closing.
    settings_id: Option<gpui::WindowId>,
    tray: Tray,
    /// Both exist purely to stay alive: the beacon window listens for a second
    /// instance, and dropping the hotkey manager unregisters the hotkey.
    _beacon: crate::single::Beacon,
    _hotkey: Option<global_hotkey::GlobalHotKeyManager>,
    /// Every action currently on offer, in extension order. Rebuilt whenever
    /// an extension is toggled or moved.
    actions: Arc<Vec<Offer>>,
    options: Arc<HashMap<String, String>>,
    live: Vec<LiveButton>,
    settings: Settings,
    shared: Arc<Shared>,
    /// The extension list as the settings window shows it: built-ins first,
    /// then the installed ones, both ordered by the user's saved order.
    extensions: Vec<ExtensionEntry>,
    pending_install: Option<crate::protocol::InstallRequest>,
}

/// Wrap a frame method as a settings-window callback: upgrade the weak
/// handle, run the method, ignore a frame that is already gone.
fn reenter(
    weak: gpui::WeakEntity<AppFrame>,
    method: impl Fn(&mut AppFrame, &mut gpui::Context<AppFrame>) + 'static,
) -> impl Fn(&mut App) + 'static {
    move |cx: &mut App| {
        let _ = weak.update(cx, |frame, cx| method(frame, cx));
    }
}

/// One button currently on the bar.
struct LiveButton {
    /// Index into `AppFrame::actions`. Stored explicitly because the visible
    /// buttons are a filtered view — using a button's own position to index
    /// the action list would fire the wrong one as soon as any action failed
    /// to match.
    action: usize,
    /// What this button acts on: narrowed by requirements, then by regex.
    text: String,
    full_text: String,
    /// The source process, for scripts that branch on the app.
    process: String,
    /// The text is not read yet; this button must fetch it before running.
    ///
    /// Carries the process because that is the only thing the fetch needs and
    /// the foreground window may well have changed by the time it happens.
    deferred: Option<String>,
}

/// What every other thread hands to this one.
pub enum Event {
    Show(Box<Selection>, bool),
    Dismiss,
    /// A tray menu choice.
    Command(Command),
    /// A second instance asked for the window.
    Raise,
    /// A request to install an extension via URL scheme.
    RequestInstall(crate::protocol::InstallRequest),
    /// The passive-mode hotkey was pressed.
    Hotkey,
    /// Ctrl+C in the debug console.
    Quit,
}

/// The one channel every thread posts to.
static EVENTS: OnceLock<async_channel::Sender<Event>> = OnceLock::new();

/// Post an event to the UI thread. Safe from any thread, and from window
/// procedures: `try_send` on an unbounded channel never blocks.
pub fn post(event: Event) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.try_send(event);
    }
}

/// The capture thread's sink: plain `fn` because the capture crate refuses
/// closures at its boundary.
pub fn deliver(message: Message) {
    match message {
        Message::Show(selection, is_hotkey) => post(Event::Show(selection, is_hotkey)),
        Message::Dismiss => post(Event::Dismiss),
    }
}

/// What a second instance asks for. A plain `fn` so it can be handed to the
/// beacon window without capturing anything.
pub fn raise() {
    post(Event::Raise);
}

/// Build everything, on the GPUI thread, inside the run loop.
pub fn build(cx: &mut App, settings: Settings, shared: Arc<Shared>) -> anyhow::Result<()> {
    let (tx, rx) = async_channel::unbounded::<Event>();
    EVENTS.set(tx).ok();

    // The bar first: its HWND is what the capture thread needs to tell a click
    // on the bar from a click anywhere else.
    let bar = Bar::open(cx)?;
    shared.set_bar_hwnd(bar.hwnd().0 as isize);
    let tooltip = Tooltip::open(cx)?;

    let tray = Tray::create(settings.auto_trigger)?;
    let beacon = crate::single::Beacon::create(raise)?;
    let hotkey = register_hotkey(&settings.hotkey);

    let is_zh = match flyclip_ui::Language::from_u8(settings.language) {
        flyclip_ui::Language::System => flyclip_core::system_is_chinese(),
        flyclip_ui::Language::Zh => true,
        flyclip_ui::Language::En => false,
    };
    flyclip_ext::set_preferred_language(if is_zh { "zh" } else { "en" });

    let (extensions, actions) = load_all(&settings);
    let options = flatten_options(&extensions, &settings.extension_options);

    let frame = cx.new(|_| AppFrame {
        bar,
        tooltip,
        settings_window: None,
        settings_id: None,
        tray,
        _beacon: beacon,
        _hotkey: hotkey,
        actions: Arc::new(actions),
        options: Arc::new(options),
        live: Vec::new(),
        settings,
        shared,
        extensions,
        pending_install: None,
    });

    // Bar clicks run on this thread's state; wire the handler now that the
    // entity exists.
    let bar_view = frame.read(cx).bar.view().clone();
    let weak = frame.downgrade();
    bar_view.update(cx, |view, _| {
        view.set_on_click(Box::new(move |index, _window, cx| {
            let _ = weak.update(cx, |frame, cx| frame.bar_clicked(index, cx));
        }));
    });

    // Hover whispers the button's title in a tooltip window under the bar.
    let bar_view = frame.read(cx).bar.view().clone();
    let weak = frame.downgrade();
    bar_view.update(cx, |view, _| {
        view.set_on_hover(Box::new(move |title, cx| {
            let _ = weak.update(cx, |frame, cx| frame.bar_hover_changed(title, cx));
        }));
    });

    // Forget the settings window when the user closes it, so the next Show
    // opens a fresh one instead of updating a dead handle.
    let weak = frame.downgrade();
    cx.on_window_closed(move |cx, id| {
        let _ = weak.update(cx, |frame: &mut AppFrame, _| {
            if frame.settings_id == Some(id) {
                frame.settings_window = None;
                frame.settings_id = None;
            }
        });
    })
    .detach();

    // The drain task: asleep until something posts.
    //
    // It owns the only strong reference to the frame. Every other holder —
    // bar clicks, the settings window's callbacks, this loop — goes through a
    // weak handle, and GPUI releases an entity nobody holds strongly on the
    // next effect flush. Without this line that release happens the moment
    // `build` returns, and every event after the first flush is silently
    // dropped: no bar, no tray commands, no raised windows.
    let weak = frame.downgrade();
    cx.spawn(async move |cx| {
        let _frame = frame;
        while let Ok(event) = rx.recv().await {
            if weak
                .update(cx, |frame, cx| frame.handle(event, cx))
                .is_err()
            {
                break;
            }
        }
    })
    .detach();

    Ok(())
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
            post(Event::Hotkey);
        }
    }));
    tracing::info!("passive capture hotkey: {spec}");
    Some(manager)
}

impl AppFrame {
    fn handle(&mut self, event: Event, cx: &mut gpui::Context<AppFrame>) {
        match event {
            Event::Dismiss => {
                tracing::debug!("dismissed");
                self.tooltip.hide();
                self.bar.hide();
            }
            Event::Show(selection, is_hotkey) => self.show_bar(&selection, is_hotkey, cx),
            Event::Command(command) => self.command(command, cx),
            Event::Raise => self.show_main(cx),
            Event::RequestInstall(req) => self.show_install_dialog(req, cx),
            Event::Hotkey => self.shared.request_hotkey_capture(),
            Event::Quit => cx.quit(),
        }
    }

    fn command(&mut self, command: Command, cx: &mut gpui::Context<AppFrame>) {
        match command {
            Command::ShowMain => self.show_main(cx),
            Command::ToggleAuto => self.set_auto_trigger(!self.settings.auto_trigger, cx),
            Command::OpenExtensions => self.open_extensions_dir(),
            Command::CheckUpdate => {
                self.show_main(cx);
                self.check_update(cx);
            }
            Command::Quit => cx.quit(),
        }
    }

    /// Match the selection against every action and show the survivors.
    fn show_bar(
        &mut self,
        selection: &Selection,
        is_hotkey: bool,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        // A stale tooltip from the previous selection must not outlive it.
        self.tooltip.hide();

        if !is_hotkey {
            // 1. Check Excluded Applications rule
            if flyclip_core::matches_excluded_app(&selection.process, &self.settings.excluded_apps)
            {
                tracing::info!(
                    process = %selection.process,
                    "selection suppressed by excluded apps rule"
                );
                return;
            }

            // 2. Check Excluded Websites / URLs rule via browser address bar & window title
            let hwnd = windows::Win32::Foundation::HWND(selection.hwnd as *mut _);
            if flyclip_core::win::is_browser_window(hwnd, &selection.process) {
                let url = flyclip_core::win::active_browser_url(hwnd, &selection.process);
                let window_title = flyclip_core::win::window_title(hwnd);

                tracing::debug!(
                    process = %selection.process,
                    url = ?url,
                    title = %window_title,
                    rules = ?self.settings.excluded_urls,
                    "checking browser page exclusion"
                );

                if flyclip_core::is_browser_page_excluded(
                    url.as_deref(),
                    &window_title,
                    &self.settings.excluded_urls,
                ) {
                    tracing::info!(
                        url = ?url,
                        title = %window_title,
                        "selection suppressed by excluded browser website rule"
                    );
                    return;
                }
            }

            // 3. Check Excluded Websites / URLs rule directly on explicit URL selections
            if (selection.text.starts_with("http://")
                || selection.text.starts_with("https://")
                || selection.text.starts_with("file:///"))
                && flyclip_core::is_url_excluded(&selection.text, &self.settings.excluded_urls)
            {
                tracing::info!(
                    text = %selection.text,
                    "selection suppressed by excluded url rule"
                );
                return;
            }
        }

        if selection.deferred {
            tracing::debug!(
                process = %selection.process,
                "selection arrived (non-UIA app detected, using deferred mode: text will be captured upon action click)"
            );
        } else {
            tracing::debug!(
                process = %selection.process,
                method = ?selection.method,
                pos_level = ?selection.pos_level,
                chars = selection.text.chars().count(),
                text = %selection.text,
                mouse = ?(
                    selection.mouse_start.x, selection.mouse_start.y,
                    selection.mouse_end.x, selection.mouse_end.y,
                ),
                text_rect = ?(
                    selection.start_top.x, selection.start_top.y,
                    selection.end_bottom.x, selection.end_bottom.y,
                ),
                "selection arrived (UIA text captured immediately)"
            );
        }
        let context = Context {
            options: &self.options,
            ..Context::default()
        };

        let mut raw_entries: Vec<(BarEntry, Option<LiveButton>)> = Vec::new();

        if selection.deferred {
            // When text capture is deferred (non-UIA apps like WeChat/Notepad++),
            // only offer general text actions (Copy, Search, Translate, etc.).
            // Do not show specialized actions like "Open Link", "Email", "Path",
            // or regex-matched tools on arbitrary non-URL text.
            for (index, offer) in self.actions.iter().enumerate() {
                if offer.is_separator {
                    raw_entries.push((BarEntry::separator(), None));
                } else if offer.action.matcher.is_unconditional_text()
                    && offer.action.matcher.app_allows(&selection.process)
                {
                    raw_entries.push((
                        entry_for(&offer.action, offer.builtin, offer.custom_icon.as_deref()),
                        Some(LiveButton {
                            action: index,
                            text: String::new(),
                            full_text: String::new(),
                            process: selection.process.clone(),
                            deferred: Some(selection.process.clone()),
                        }),
                    ));
                }
            }
        } else {
            for (index, offer) in self.actions.iter().enumerate() {
                if offer.is_separator {
                    raw_entries.push((BarEntry::separator(), None));
                } else {
                    let Some(hit) = offer.action.matcher.evaluate(
                        &selection.text,
                        &selection.process,
                        &context,
                    ) else {
                        continue;
                    };
                    raw_entries.push((
                        entry_for(&offer.action, offer.builtin, offer.custom_icon.as_deref()),
                        Some(LiveButton {
                            action: index,
                            text: hit.matched,
                            full_text: selection.text.clone(),
                            process: selection.process.clone(),
                            deferred: None,
                        }),
                    ));
                }
            }
        }

        // Collapse adjacent, leading, and trailing separators
        let (entries, live) = collapse_separators(raw_entries);
        self.live = live;

        if entries.is_empty() {
            tracing::debug!("no action matched this selection; nothing to show");
            self.tooltip.hide();
            self.bar.hide();
            return;
        }

        let shown = entries.len();
        self.bar.set_actions(entries, cx);
        let anchor = selection
            .anchor(self.settings.bar_offset)
            .unwrap_or_else(|| Anchor::at(core_win::cursor_pos(), Place::Below));
        self.bar.show_at(anchor);
        tracing::debug!(
            actions = shown,
            text = %selection.text,
            chars = selection.text.chars().count(),
            x = anchor.x,
            avoid = ?(anchor.avoid_top, anchor.avoid_bottom),
            place = ?anchor.place,
            "bar shown"
        );
    }

    /// A button was hovered, or the hover left the bar. The tooltip follows.
    fn bar_hover_changed(&mut self, title: Option<String>, cx: &mut gpui::Context<AppFrame>) {
        match title {
            // Hiding the bar does not fire the hover-leave the tooltip would
            // need, so anything that changes the bar hides the tooltip too —
            // here, on clicks, on dismiss, on a new selection.
            Some(title) => {
                self.tooltip.show_below(self.bar.placed_rect(), &title, cx);
            }
            None => self.tooltip.hide(),
        }
    }

    /// A bar button was clicked.
    ///
    /// Lifts everything the action needs into owned values, then leaves the UI
    /// thread. Running here would freeze the bar — and if the target app
    /// happened to be flyclip itself, deadlock outright.
    fn bar_clicked(&mut self, index: usize, _cx: &mut gpui::Context<AppFrame>) {
        let job = {
            let Some(button) = self.live.get(index) else {
                return;
            };
            if self.actions.get(button.action).is_none() {
                return;
            };
            if !self.actions[button.action].action.stay_visible {
                self.tooltip.hide();
                self.bar.hide();
            }
            Job {
                actions: Arc::clone(&self.actions),
                options: Arc::clone(&self.options),
                index: button.action,
                text: button.text.clone(),
                full_text: button.full_text.clone(),
                deferred: button.deferred.clone(),
                process: button.process.clone(),
            }
        };

        tracing::debug!(
            action = %job.actions[job.index].action.title,
            text = %job.text,
            full_text = %job.full_text,
            process = %job.process,
            "executing extension action"
        );

        // Read now, on the click: by the time the worker starts the user has
        // let go.
        let modifiers = flyclip_exec::current_modifiers();
        let spawned = std::thread::Builder::new()
            .name("flyclip-action".into())
            .spawn(move || run_job(job, modifiers));
        if let Err(e) = spawned {
            tracing::warn!("could not start the action thread: {e}");
        }
    }

    fn show_main(&mut self, cx: &mut gpui::Context<AppFrame>) {
        // Checked on the way in rather than watched continuously: it can only
        // become true while capturing, and this is the moment the user is
        // actually looking at the setting it explains.
        let stood_down = flyclip_core::capture::clipboard::stood_down();

        // Already open: refresh and raise it. A window hidden behind others is
        // the common case when a second instance is started.
        if let Some(handle) = self.settings_window.as_ref() {
            let _ = handle.update(cx, |view, window, cx| {
                view.clipboard_stood_down = stood_down;
                self.publish(view, cx);
                window.activate_window();
            });
            return;
        }

        // Every callback re-enters through the frame's entity, so the window
        // can be rebuilt at any time without the wiring changing.
        let weak = cx.entity().downgrade();
        let view = cx.new(|cx| {
            SettingsView::new(
                env!("CARGO_PKG_VERSION"),
                SettingsCallbacks {
                    toggle_auto: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_auto_trigger(!frame.settings.auto_trigger, cx)
                    })),
                    toggle_fallback: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_clipboard_fallback(!frame.settings.clipboard_fallback, cx)
                    })),
                    toggle_hold: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_hold_trigger(!frame.settings.hold_trigger, cx)
                    })),
                    toggle_autostart: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_start_with_windows(!frame.settings.start_with_windows, cx)
                    })),
                    open_extensions: Box::new(reenter(weak.clone(), |frame, _| {
                        frame.open_extensions_dir()
                    })),
                    toggle_extension: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.toggle_extension(index, cx));
                        }
                    }),
                    reorder_extension: Box::new({
                        let weak = weak.clone();
                        move |from, to, cx: &mut App| {
                            let _ =
                                weak.update(cx, |frame, cx| frame.reorder_extension(from, to, cx));
                        }
                    }),
                    set_option: Box::new({
                        let weak = weak.clone();
                        move |index, option, value, cx: &mut App| {
                            let _ = weak
                                .update(cx, |frame, cx| frame.set_option(index, option, value, cx));
                        }
                    }),
                    set_extension_icon: Box::new({
                        let weak = weak.clone();
                        move |index, icon, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.set_extension_icon(index, icon, cx);
                            });
                        }
                    }),
                    confirm_install: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.confirm_install(cx)
                    })),
                    cancel_install: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.cancel_install(cx)
                    })),
                    delete_extension: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.delete_extension(index, cx));
                        }
                    }),
                    update_extension: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.update_extension(index, cx));
                        }
                    }),
                    add_separator: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.add_separator(cx)
                    })),
                    set_theme: Box::new({
                        let weak = weak.clone();
                        move |mode, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_theme(mode, cx));
                        }
                    }),
                    set_language: Box::new({
                        let weak = weak.clone();
                        move |lang, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_language(lang, cx));
                        }
                    }),
                    set_bar_offset: Box::new({
                        let weak = weak.clone();
                        move |offset, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_bar_offset(offset, cx));
                        }
                    }),
                    add_excluded_app: Box::new({
                        let weak = weak.clone();
                        move |app, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.add_excluded_app(app, cx));
                        }
                    }),
                    remove_excluded_app: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ =
                                weak.update(cx, |frame, cx| frame.remove_excluded_app(index, cx));
                        }
                    }),
                    add_excluded_url: Box::new({
                        let weak = weak.clone();
                        move |url, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.add_excluded_url(url, cx));
                        }
                    }),
                    remove_excluded_url: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ =
                                weak.update(cx, |frame, cx| frame.remove_excluded_url(index, cx));
                        }
                    }),
                    browse_exe_app: Box::new({
                        let weak = weak.clone();
                        move |cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.browse_exe_app(cx));
                        }
                    }),
                    set_hotkey: Box::new({
                        let weak = weak.clone();
                        move |spec, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_hotkey(spec, cx));
                        }
                    }),
                    check_update: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.check_update(cx);
                    })),
                    download_update: Box::new({
                        let weak = weak.clone();
                        move |url, ver, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.download_update(url, ver, cx);
                            });
                        }
                    }),
                    install_update: Box::new({
                        let weak = weak.clone();
                        move |path, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.install_update(path, cx);
                            });
                        }
                    }),
                    open_release_url: Box::new({
                        let weak = weak.clone();
                        move |url, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.open_release_url(url, cx);
                            });
                        }
                    }),
                },
                flyclip_core::system_is_dark(),
                flyclip_core::system_is_chinese(),
                cx,
            )
        });
        view.update(cx, |view, cx| self.publish(view, cx));

        let bounds = gpui::Bounds::centered(None, gpui::size(gpui::px(920.0), gpui::px(640.0)), cx);
        let handle = match cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("flyclip".into()),
                    ..Default::default()
                }),
                focus: true,
                show: true,
                kind: WindowKind::Normal,
                ..Default::default()
            },
            |_, _| view.clone(),
        ) {
            Ok(handle) => handle,
            Err(e) => {
                tracing::error!("could not open the settings window: {e}");
                return;
            }
        };
        self.settings_id = Some(handle.window_id());
        self.settings_window = Some(handle);
    }

    fn show_install_dialog(
        &mut self,
        req: crate::protocol::InstallRequest,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        self.pending_install = Some(req.clone());
        self.show_main(cx);

        let is_snippet = req.data.is_some();
        let source_desc = if req.url.is_some() {
            "官方在线扩展包 (.flyclipextz)".to_string()
        } else {
            "内联 YAML 代码片段".to_string()
        };

        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let _ = handle.update(cx, |view, window, cx| {
                        view.set_install_dialog(
                            Some(flyclip_ui::InstallDialog {
                                name: req.name.clone(),
                                id: req.id.clone(),
                                source: source_desc,
                                is_snippet,
                                is_installing: false,
                                progress: None,
                                progress_label: String::new(),
                            }),
                            cx,
                        );
                        window.activate_window();
                    });
                }
            });
        });
    }

    fn confirm_install(&mut self, cx: &mut gpui::Context<AppFrame>) {
        let Some(req) = self.pending_install.clone() else {
            return;
        };

        let Some(ext_dir) = settings::extensions_dir() else {
            return;
        };
        let _ = std::fs::create_dir_all(&ext_dir);

        let ext_name = req.name.clone();
        let ext_id = req.id.clone().unwrap_or_else(|| req.name.clone());

        if let Some(url) = req.url {
            let filename = format!("{}.flyclipextz", req.name);
            let dest = ext_dir.join(&filename);
            let url_clone = url.clone();
            let dest_clone = dest.clone();

            let (tx, rx) = async_channel::unbounded::<crate::downloader::DownloadProgress>();

            // Spawn native Rust streaming download thread
            std::thread::spawn(move || {
                let res =
                    crate::downloader::download_file_streaming(&url_clone, &dest_clone, move |p| {
                        let _ = tx.send_blocking(p);
                    });
                if let Err(e) = res {
                    tracing::error!("download failed: {e}");
                }
            });

            // Listen to progress on UI thread
            cx.spawn(async move |weak, cx| {
                while let Ok(progress) = rx.recv().await {
                    let _ = cx.update(|cx| {
                        let _ = weak.update(cx, |frame, cx| {
                            if let Some(handle) = frame.settings_window.as_ref() {
                                let _ = handle.update(cx, |view, _, cx| {
                                    if let Some(d) = view.install_dialog.as_mut() {
                                        d.is_installing = true;
                                        d.progress = progress.percent;
                                        d.progress_label = progress.status.clone();
                                        cx.notify();
                                    }
                                });
                            }
                        });
                    });
                }

                // Download finished, complete installation
                let _ = cx.update(|cx| {
                    let _ = weak.update(cx, |frame, cx| {
                        frame.pending_install = None;
                        let success = dest.exists();
                        if success {
                            frame
                                .settings
                                .extension_sources
                                .insert(ext_id.clone(), url.clone());
                            frame.persist();
                        }

                        // Reload all extensions into runtime and UI
                        let (extensions, actions) = load_all(&frame.settings);
                        let options =
                            flatten_options(&extensions, &frame.settings.extension_options);
                        frame.extensions = extensions;
                        frame.actions = Arc::new(actions);
                        frame.options = Arc::new(options);
                        frame.reload_actions();

                        if let Some(handle) = frame.settings_window.as_ref() {
                            let i18n = flyclip_ui::I18n::new(
                                flyclip_ui::Language::from_u8(frame.settings.language),
                                flyclip_core::system_is_chinese(),
                            );
                            let banner = if success {
                                flyclip_ui::Banner {
                                    message: i18n.banner_installed(&ext_name),
                                    is_error: false,
                                }
                            } else {
                                flyclip_ui::Banner {
                                    message: i18n.banner_install_network_failed(&ext_name),
                                    is_error: true,
                                }
                            };

                            let _ = handle.update(cx, |view, window, cx| {
                                view.set_install_dialog(None, cx);
                                view.set_banner(Some(banner), cx);
                                view.set_page(flyclip_ui::Page::Extensions, cx);
                                frame.publish(view, cx);
                                window.activate_window();
                            });
                        }
                    });
                });
            })
            .detach();
        } else if let Some(content) = req.data {
            self.pending_install = None;
            let folder = ext_dir.join(format!("{}.flyclipext", req.name));
            let _ = std::fs::create_dir_all(&folder);
            let config_file = folder.join("Config.yaml");
            let install_success = if let Err(e) = std::fs::write(&config_file, content) {
                tracing::error!("could not write snippet to {}: {e}", config_file.display());
                false
            } else {
                tracing::info!(
                    "extension snippet installed successfully at {}",
                    config_file.display()
                );
                true
            };

            // Reload all extensions into runtime and UI
            let (extensions, actions) = load_all(&self.settings);
            let options = flatten_options(&extensions, &self.settings.extension_options);
            self.extensions = extensions;
            self.actions = Arc::new(actions);
            self.options = Arc::new(options);
            self.reload_actions();

            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |frame, cx| {
                    if let Some(handle) = frame.settings_window.as_ref() {
                        let i18n = flyclip_ui::I18n::new(
                            flyclip_ui::Language::from_u8(frame.settings.language),
                            flyclip_core::system_is_chinese(),
                        );
                        let banner = if install_success {
                            flyclip_ui::Banner {
                                message: i18n.banner_installed(&ext_name),
                                is_error: false,
                            }
                        } else {
                            flyclip_ui::Banner {
                                message: i18n.banner_install_io_failed(&ext_name),
                                is_error: true,
                            }
                        };

                        let _ = handle.update(cx, |view, window, cx| {
                            view.set_install_dialog(None, cx);
                            view.set_banner(Some(banner), cx);
                            view.set_page(flyclip_ui::Page::Extensions, cx);
                            frame.publish(view, cx);
                            window.activate_window();
                        });
                    }
                });
            });
        }
    }

    fn update_extension(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };
        let id = entry_id(entry);
        let Some(source_url) = self.settings.extension_sources.get(&id).cloned() else {
            return;
        };

        let req = crate::protocol::InstallRequest {
            name: entry.name.clone(),
            url: Some(source_url),
            data: None,
            id: Some(id),
        };

        self.show_install_dialog(req, cx);
    }

    fn cancel_install(&mut self, cx: &mut gpui::Context<AppFrame>) {
        self.pending_install = None;
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let _ = handle.update(cx, |view, _, cx| {
                        view.set_install_dialog(None, cx);
                    });
                }
            });
        });
    }

    /// Add a separator item into the extensions list.
    fn add_separator(&mut self, cx: &mut gpui::Context<AppFrame>) {
        static SEPARATOR_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let seq = SEPARATOR_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let unique_id = format!("flyclip.separator.{nanos}_{seq}");
        let entry = ExtensionEntry {
            path: std::path::PathBuf::new(),
            name: "Separator".into(),
            identifier: Some(unique_id.clone()),
            state: flyclip_ext::registry::ExtensionState::Enabled,
            action_count: 0,
            warnings: Vec::new(),
            error: None,
            extension: None,
        };
        self.extensions.push(entry);
        self.settings.extension_order = self.extensions.iter().map(entry_id).collect();
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    fn delete_extension(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };

        let id = entry_id(entry);

        if is_separator(entry) {
            self.extensions.remove(index);
            self.settings.remove_extension(&id);
            self.persist();
            self.reload_actions();
            self.refresh_settings_window(cx);
            return;
        }

        if is_builtin(entry) {
            return;
        }

        let path = entry.path.clone();
        let id = entry_id(entry);
        let ext_name = entry.name.clone();

        tracing::info!("uninstalling extension: {} ({})", ext_name, path.display());

        let remove_res = remove_path_recursive(&path);
        let mut deletion_ok = remove_res.is_ok();

        // Also clean up any lingering archive files or matching directories in the same folder
        if let Some(parent) = path.parent() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let _ = std::fs::remove_file(parent.join(format!("{stem}.flyclipextz")));
                let _ = std::fs::remove_file(parent.join(format!("{stem}.popclipextz")));
                let _ = remove_path_recursive(&parent.join(format!("{stem}.flyclipext")));
                let _ = remove_path_recursive(&parent.join(format!("{stem}.popclipext")));
            }
            let _ = std::fs::remove_file(parent.join(format!("{}.flyclipextz", entry.name)));
            let _ = std::fs::remove_file(parent.join(format!("{}.popclipextz", entry.name)));
            let _ = remove_path_recursive(&parent.join(format!("{}.flyclipext", entry.name)));
            let _ = remove_path_recursive(&parent.join(format!("{}.popclipext", entry.name)));
            if let Some(ref ext_id) = entry.identifier {
                let _ = std::fs::remove_file(parent.join(format!("{ext_id}.flyclipextz")));
                let _ = std::fs::remove_file(parent.join(format!("{ext_id}.popclipextz")));
                let _ = remove_path_recursive(&parent.join(format!("{ext_id}.flyclipext")));
                let _ = remove_path_recursive(&parent.join(format!("{ext_id}.popclipext")));
            }
        }

        if path.exists() {
            deletion_ok = false;
        }

        if deletion_ok {
            // Clean up settings references
            self.settings.remove_extension(&id);
            self.persist();
        }

        // Reload extensions
        let (extensions, actions) = load_all(&self.settings);
        let options = flatten_options(&extensions, &self.settings.extension_options);
        self.extensions = extensions;
        self.actions = Arc::new(actions);
        self.options = Arc::new(options);
        self.reload_actions();

        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let i18n = flyclip_ui::I18n::new(
                        flyclip_ui::Language::from_u8(frame.settings.language),
                        flyclip_core::system_is_chinese(),
                    );
                    let banner = if deletion_ok {
                        flyclip_ui::Banner {
                            message: i18n.banner_uninstalled(&ext_name),
                            is_error: false,
                        }
                    } else {
                        flyclip_ui::Banner {
                            message: i18n.banner_uninstall_failed(&ext_name),
                            is_error: true,
                        }
                    };

                    let _ = handle.update(cx, |view, window, cx| {
                        view.delete_dialog = None;
                        view.set_banner(Some(banner), cx);
                        view.set_page(flyclip_ui::Page::Extensions, cx);
                        frame.publish(view, cx);
                        window.activate_window();
                    });
                }
            });
        });
    }

    fn set_auto_trigger(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        self.settings.auto_trigger = enabled;
        self.shared
            .auto_trigger
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.tray.set_auto_trigger(enabled);
        self.refresh_settings_window(cx);
        self.persist();
    }

    fn set_clipboard_fallback(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        self.settings.clipboard_fallback = enabled;
        self.shared
            .clipboard_fallback
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.refresh_settings_window(cx);
        self.persist();
    }

    fn check_update(&mut self, cx: &mut gpui::Context<AppFrame>) {
        if let Some(handle) = self.settings_window.as_ref() {
            let _ = handle.update(cx, |view, _window, cx| {
                view.update_checking = true;
                cx.notify();
            });
        }

        let (tx, rx) =
            async_channel::unbounded::<Result<Option<crate::updater::UpdateInfo>, String>>();
        let current_version = env!("CARGO_PKG_VERSION");

        std::thread::spawn(move || {
            let res = crate::updater::check_update(current_version).map_err(|e| e.to_string());
            let _ = tx.send_blocking(res);
        });

        let current_version_str = current_version.to_string();
        cx.spawn(async move |weak, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let _ = weak.update(cx, |frame, cx| {
                        if let Some(handle) = frame.settings_window.as_ref() {
                            let _ = handle.update(cx, |view, _window, cx| {
                                view.update_checking = false;
                                match res {
                                    Ok(Some(info)) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::UpdateAvailable {
                                                current_version: info.current_version,
                                                latest_version: info.latest_version,
                                                release_notes: info.release_notes,
                                                html_url: info.html_url,
                                                installer_url: info.installer_url,
                                                portable_url: info.portable_url,
                                                is_portable: crate::settings::is_portable(),
                                            });
                                    }
                                    Ok(None) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::UpToDate {
                                                version: current_version_str.clone(),
                                            });
                                    }
                                    Err(err) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::Error(err));
                                    }
                                }
                                cx.notify();
                            });
                        }
                    });
                });
            }
        })
        .detach();
    }

    fn download_update(
        &mut self,
        url: String,
        latest_version: String,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        let dest =
            crate::updater::update_download_dest(&format!("flyclip-v{latest_version}-setup.exe"));

        if let Some(handle) = self.settings_window.as_ref() {
            let _ = handle.update(cx, |view, _window, cx| {
                view.update_dialog = Some(flyclip_ui::UpdateDialogState::Downloading {
                    latest_version: latest_version.clone(),
                    percent: Some(0.0),
                    status: "正在建立连接...".to_string(),
                });
                cx.notify();
            });
        }

        let (tx, rx) =
            async_channel::unbounded::<Result<crate::downloader::DownloadProgress, String>>();
        let dest_clone = dest.clone();
        let latest_ver = latest_version.clone();

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let res = crate::downloader::download_file_streaming(&url, &dest_clone, move |p| {
                let _ = tx_prog.send_blocking(Ok(p));
            });
            if let Err(e) = res {
                let _ = tx.send_blocking(Err(e.to_string()));
            }
        });

        cx.spawn(async move |weak, cx| {
            while let Ok(msg) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let _ = weak.update(cx, |frame, cx| {
                        if let Some(handle) = frame.settings_window.as_ref() {
                            let _ = handle.update(cx, |view, _window, cx| {
                                match msg {
                                    Ok(prog) => {
                                        if prog.percent == Some(1.0) {
                                            view.update_dialog = Some(
                                                flyclip_ui::UpdateDialogState::ReadyToInstall {
                                                    installer_path: dest.display().to_string(),
                                                },
                                            );
                                        } else {
                                            view.update_dialog =
                                                Some(flyclip_ui::UpdateDialogState::Downloading {
                                                    latest_version: latest_ver.clone(),
                                                    percent: prog.percent,
                                                    status: prog.status,
                                                });
                                        }
                                    }
                                    Err(err) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::Error(err));
                                    }
                                }
                                cx.notify();
                            });
                        }
                    });
                });
            }
        })
        .detach();
    }

    fn install_update(&mut self, installer_path: String, cx: &mut gpui::Context<AppFrame>) {
        let path = std::path::PathBuf::from(installer_path);
        if let Err(e) = crate::updater::launch_installer(&path) {
            tracing::error!("failed to launch installer: {e}");
            if let Some(handle) = self.settings_window.as_ref() {
                let _ = handle.update(cx, |view, _window, cx| {
                    view.update_dialog = Some(flyclip_ui::UpdateDialogState::Error(e.to_string()));
                    cx.notify();
                });
            }
        } else {
            // Exit cleanly so setup can replace executable files smoothly
            cx.quit();
        }
    }

    fn open_release_url(&mut self, url: String, _cx: &mut gpui::Context<AppFrame>) {
        let _ = flyclip_exec::open_url(&url);
    }

    fn set_start_with_windows(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        match crate::autostart::set(enabled) {
            Ok(()) => {
                self.settings.start_with_windows = enabled;
                self.persist();
            }
            // Leave the switch where it was: showing it on when the registry
            // says otherwise would be a lie the user acts on.
            Err(e) => tracing::warn!("could not change the autostart entry: {e}"),
        }
        self.refresh_settings_window(cx);
    }

    fn toggle_extension(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        let Some(entry) = self.extensions.get_mut(index) else {
            return;
        };
        // A failed package has no working state to switch into.
        if matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed) {
            return;
        }
        let id = entry_id(entry);
        let enabling = !entry.is_enabled();

        if enabling {
            entry.enable();
        } else {
            entry.disable();
        }
        // The switch is recorded in the settings file, not in the package:
        // the user's disk stays as they installed it. Built-ins go through
        // the same list — their identifiers are all flyclip's own.
        if enabling {
            self.settings.disabled_extensions.retain(|n| *n != id);
        } else {
            self.settings.disabled_extensions.push(id);
        }
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    /// Reorder an extension from its current index `from` to target insertion slot `to`.
    fn reorder_extension(&mut self, from: usize, to: usize, cx: &mut gpui::Context<AppFrame>) {
        if from >= self.extensions.len() || to > self.extensions.len() || from == to {
            return;
        }
        let item = self.extensions.remove(from);
        let insert_idx = if from < to {
            (to - 1).min(self.extensions.len())
        } else {
            to.min(self.extensions.len())
        };
        self.extensions.insert(insert_idx, item);
        self.settings.extension_order = self.extensions.iter().map(entry_id).collect();
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    /// Recompose the action list from the extension entries, in their order.
    ///
    /// Called whenever that order changes, so the next selection offers the
    /// buttons in the arrangement the user just chose. Anything the current
    /// bar is showing is dropped: its buttons index into the old list.
    fn reload_actions(&mut self) {
        // Options feed matching (`option-foo=bar`) and URL expansion, so they
        // are recomputed alongside the action list they help decide.
        self.options = Arc::new(flatten_options(
            &self.extensions,
            &self.settings.extension_options,
        ));
        self.actions = Arc::new(compose(&self.extensions, &self.settings.extension_icons));
        self.live.clear();
        self.tooltip.hide();
        self.bar.hide();
    }

    /// An extension option changed: store it, and let the matching pipeline
    /// see the new value on the next selection.
    fn set_option(
        &mut self,
        index: usize,
        option: String,
        value: String,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };
        let id = entry_id(entry);
        self.settings
            .extension_options
            .entry(id)
            .or_default()
            .insert(option, value);
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    fn set_extension_icon(
        &mut self,
        index: usize,
        icon: Option<String>,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };
        let id = entry_id(entry);
        match icon {
            Some(ic) if !ic.trim().is_empty() => {
                self.settings.extension_icons.insert(id, ic);
            }
            _ => {
                self.settings.extension_icons.remove(&id);
            }
        }
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    fn set_hold_trigger(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        self.settings.hold_trigger = enabled;
        self.shared
            .hold_trigger
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.refresh_settings_window(cx);
        self.persist();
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
        if let Err(e) = flyclip_exec::open_url(&dir.to_string_lossy()) {
            tracing::warn!("could not open {}: {e}", dir.display());
        }
    }

    fn set_theme(&mut self, mode: flyclip_ui::ThemeMode, cx: &mut gpui::Context<AppFrame>) {
        self.settings.theme = mode.as_u8();
        self.refresh_settings_window(cx);
        self.persist();
    }

    fn set_language(&mut self, lang: flyclip_ui::Language, cx: &mut gpui::Context<AppFrame>) {
        self.settings.language = lang.as_u8();
        let is_zh = match lang {
            flyclip_ui::Language::System => flyclip_core::system_is_chinese(),
            flyclip_ui::Language::Zh => true,
            flyclip_ui::Language::En => false,
        };
        flyclip_ext::set_preferred_language(if is_zh { "zh" } else { "en" });

        let (extensions, actions) = load_all(&self.settings);
        self.extensions = extensions;
        self.actions = Arc::new(actions);
        self.options = Arc::new(flatten_options(
            &self.extensions,
            &self.settings.extension_options,
        ));

        self.refresh_settings_window(cx);
        self.persist();
    }

    fn set_bar_offset(&mut self, offset: i32, cx: &mut gpui::Context<AppFrame>) {
        self.settings.bar_offset = offset.clamp(-200, 200);
        self.refresh_settings_window(cx);
        self.persist();
    }

    fn set_hotkey(&mut self, spec: String, cx: &mut gpui::Context<AppFrame>) {
        let clean = spec.trim().to_string();

        // If the hotkey has not changed and is already active, do nothing
        if self.settings.hotkey == clean && self._hotkey.is_some() {
            return;
        }

        tracing::info!("updating passive capture hotkey to: {:?}", clean);

        // Release the old hotkey from the OS first so re-registering won't self-conflict
        drop(self._hotkey.take());

        self._hotkey = if clean.is_empty() {
            None
        } else {
            register_hotkey(&clean)
        };

        self.settings.hotkey = clean;
        self.persist();
        self.refresh_settings_window(cx);
    }

    fn add_excluded_app(&mut self, app: String, cx: &mut gpui::Context<AppFrame>) {
        let clean = app.trim().to_ascii_lowercase();
        if clean.is_empty() {
            return;
        }
        if !self
            .settings
            .excluded_apps
            .iter()
            .any(|a| a.eq_ignore_ascii_case(&clean))
        {
            self.settings.excluded_apps.push(clean);
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    fn remove_excluded_app(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        if index < self.settings.excluded_apps.len() {
            self.settings.excluded_apps.remove(index);
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    fn add_excluded_url(&mut self, url: String, cx: &mut gpui::Context<AppFrame>) {
        let clean = url.trim().to_string();
        if clean.is_empty() {
            return;
        }
        if !self
            .settings
            .excluded_urls
            .iter()
            .any(|u| u.eq_ignore_ascii_case(&clean))
        {
            self.settings.excluded_urls.push(clean);
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    fn remove_excluded_url(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        if index < self.settings.excluded_urls.len() {
            self.settings.excluded_urls.remove(index);
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    fn browse_exe_app(&mut self, cx: &mut gpui::Context<AppFrame>) {
        let is_zh = flyclip_ui::Language::from_u8(self.settings.language)
            .is_chinese(flyclip_core::system_is_chinese());

        let title = if is_zh {
            "选择要排除的应用程序 (.exe)"
        } else {
            "Select Application to Exclude (.exe)"
        };

        let dialog = rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter("Executable (*.exe)", &["exe"])
            .pick_file();

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            if let Some(file) = dialog.await {
                let path = file.path();
                if let Some(file_name) = path.file_name().and_then(|f| f.to_str()) {
                    let exe_name = file_name.to_ascii_lowercase();
                    let _ = weak.update(cx, |frame, cx| {
                        frame.add_excluded_app(exe_name, cx);
                    });
                }
            }
        })
        .detach();
    }

    /// Push the whole of the current state into the settings view.
    fn publish(&self, view: &mut SettingsView, cx: &mut gpui::Context<SettingsView>) {
        let sys_dark = flyclip_core::system_is_dark();
        let sys_zh = flyclip_core::system_is_chinese();
        let i18n = flyclip_ui::I18n::new(
            flyclip_ui::Language::from_u8(self.settings.language),
            sys_zh,
        );
        let is_zh = flyclip_ui::Language::from_u8(self.settings.language).is_chinese(sys_zh);

        view.auto_trigger = self.settings.auto_trigger;
        view.clipboard_fallback = self.settings.clipboard_fallback;
        view.hold_trigger = self.settings.hold_trigger;
        view.start_with_windows = self.settings.start_with_windows;
        view.hotkey = self.settings.hotkey.clone();
        view.bar_offset = self.settings.bar_offset;
        view.hotkey_active = self._hotkey.is_some();
        view.action_count = self.actions.len();
        view.set_theme_mode(
            flyclip_ui::ThemeMode::from_u8(self.settings.theme),
            sys_dark,
            cx,
        );
        view.set_language(
            flyclip_ui::Language::from_u8(self.settings.language),
            sys_zh,
            cx,
        );
        view.excluded_apps = self.settings.excluded_apps.clone();
        view.excluded_urls = self.settings.excluded_urls.clone();
        view.extensions = self
            .extensions
            .iter()
            .map(|entry| {
                let id = entry_id(entry);
                let kind = if is_separator(entry) {
                    flyclip_ui::ExtensionKind::Separator
                } else if is_builtin(entry) {
                    flyclip_ui::ExtensionKind::Builtin
                } else if let Some(url) = self.settings.extension_sources.get(&id) {
                    flyclip_ui::ExtensionKind::Online {
                        source_url: url.clone(),
                    }
                } else {
                    flyclip_ui::ExtensionKind::Local
                };

                let stored = self.settings.extension_options.get(&id);
                let custom_icon = self.settings.extension_icons.get(&id).cloned();
                let mut row = describe_row(entry, kind, custom_icon, &i18n, is_zh);
                // Fill the current option values in place; describe_row alone
                // cannot see the settings.
                if row.options.is_empty() {
                    row.options = option_fields(entry, &stored);
                } else {
                    for field in &mut row.options {
                        if let Some(value) = stored.and_then(|m| m.get(&field.id)) {
                            field.value = value.clone();
                        }
                    }
                }
                row
            })
            .collect();
        let active_ids: Vec<String> = self.extensions.iter().map(entry_id).collect();
        view.prune_option_inputs(&active_ids);
        view.clipboard_stood_down = flyclip_core::capture::clipboard::stood_down();
        cx.notify();
    }

    fn refresh_settings_window(&self, cx: &mut gpui::Context<AppFrame>) {
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let _ = handle.update(cx, |view, _, cx| {
                        frame.publish(view, cx);
                    });
                }
            });
        });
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

struct Job {
    actions: Arc<Vec<Offer>>,
    options: Arc<HashMap<String, String>>,
    index: usize,
    text: String,
    full_text: String,
    deferred: Option<String>,
    /// The source process, when known — passed through to scripts.
    process: String,
}

/// The action thread's body, split out so the borrow on the frame ends before
/// it starts.
fn run_job(job: Job, modifiers: flyclip_ext::keycombo::Modifiers) {
    let Some(action) = job.actions.get(job.index).map(|offer| &offer.action) else {
        return;
    };

    // A deferred selection's text is read here and nowhere else. This is the
    // thread to do it on: it belongs to nothing, and the wait — which can be a
    // second when another program is sitting on the clipboard — falls after
    // the click rather than before the bar.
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
                text = %text,
                "read the deferred selection on click"
            );

            // The button was offered without knowing what it would act on, so
            // the requirement it carries has not been checked yet. Checking it
            // now is the difference between declining and doing the wrong
            // thing confidently — opening a search for something that was
            // never a URL, say.
            let context = Context {
                options: &job.options,
                ..Context::default()
            };
            match action.matcher.evaluate(&text, process, &context) {
                Some(hit) => (text, hit.matched),
                None => {
                    tracing::info!("{}: does not apply to this selection", action.title);
                    return;
                }
            }
        }
    };

    tracing::debug!(
        action = %action.title,
        matched = %matched,
        full_text = %full_text,
        options = ?job.options,
        "executing action with payload"
    );

    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }

    let invocation = flyclip_exec::Invocation {
        full_text: &full_text,
        matched: &matched,
        options: &job.options,
        modifiers,
        // Assumed until the capture layer can report it; the cost of being
        // wrong is a `paste-result` that only copies.
        can_paste: true,
        // The process the selection came from, for scripts that branch on the
        // source app.
        process: &job.process,
    };
    match flyclip_exec::run(action, &invocation) {
        Ok(flyclip_exec::Effect::None) => {
            tracing::info!(action = %action.title, "action completed successfully");
        }
        Ok(effect) => tracing::info!(action = %action.title, ?effect, "action returned effect"),
        Err(e) => tracing::error!(action = %action.title, error = %e, "action execution failed"),
    }
}

/// The bar entry an action becomes.
fn entry_for(action: &CompiledAction, builtin: bool, custom_icon: Option<&str>) -> BarEntry {
    let icon = match custom_icon {
        Some(crate::settings::CUSTOM_ICON_TEXT) | Some(crate::settings::CUSTOM_ICON_NONE) => None,
        Some(name) if !name.trim().is_empty() => named_icon(name).or_else(|| {
            tracing::warn!(
                "custom icon '{}' not found for action '{}', falling back",
                name,
                action.title
            );
            guess_icon(action)
        }),
        _ => action
            .icon
            .as_deref()
            .and_then(named_icon)
            .or_else(|| guess_icon(action)),
    };
    BarEntry::action(action.title.clone(), icon, builtin)
}

/// Icons for actions that did not name one.
fn guess_icon(action: &CompiledAction) -> Option<Icon> {
    use flyclip_ext::runtime::CompiledKind;
    match &action.kind {
        CompiledKind::Builtin { command } => match command.as_str() {
            "copy" => Some(Icon::Copy),
            "paste" => Some(Icon::Paste),
            "mail" => Some(Icon::Mail),
            "upper" => Some(Icon::Upper),
            "lower" => Some(Icon::Lower),
            _ => None,
        },
        _ => None,
    }
}

/// Describe an extension for the list in the settings window.
fn describe_row(
    entry: &ExtensionEntry,
    kind: flyclip_ui::ExtensionKind,
    custom_icon: Option<String>,
    i18n: &flyclip_ui::I18n,
    is_zh: bool,
) -> flyclip_ui::ExtensionRow {
    if is_separator(entry) {
        return flyclip_ui::ExtensionRow {
            id: entry_id(entry),
            name: i18n.separator_title(),
            detail: i18n.separator_desc(),
            enabled: true,
            failed: false,
            kind: flyclip_ui::ExtensionKind::Separator,
            options: Vec::new(),
            actions: Vec::new(),
            custom_icon: None,
        };
    }

    let mut detail = match &entry.state {
        flyclip_ext::registry::ExtensionState::Failed => entry.error.clone().unwrap_or_else(|| {
            if is_zh {
                "无法加载".into()
            } else {
                "Failed to load".into()
            }
        }),
        _ => {
            if let Some(desc) = entry
                .extension
                .as_ref()
                .and_then(|ext| ext.description.as_ref())
                .filter(|d| !d.trim().is_empty())
            {
                desc.clone()
            } else if is_zh {
                format!("{} 个动作", entry.action_count)
            } else if entry.action_count == 1 {
                "1 action".into()
            } else {
                format!("{} actions", entry.action_count)
            }
        }
    };

    if !matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed)
        && !entry.warnings.is_empty()
    {
        if is_zh {
            detail.push_str(&format!(" · {} 条警告", entry.warnings.len()));
        } else if entry.warnings.len() == 1 {
            detail.push_str(" · 1 warning");
        } else {
            detail.push_str(&format!(" · {} warnings", entry.warnings.len()));
        }
    }

    let mut actions = action_infos(entry);
    if let Some(ci) = &custom_icon {
        for act in &mut actions {
            if ci == crate::settings::CUSTOM_ICON_TEXT || ci == crate::settings::CUSTOM_ICON_NONE {
                act.icon_name = None;
            } else {
                act.icon_name = Some(ci.clone());
            }
        }
    }

    flyclip_ui::ExtensionRow {
        id: entry_id(entry),
        name: entry.name.clone(),
        detail,
        enabled: entry.is_enabled(),
        failed: matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed),
        kind,
        options: option_fields(entry, &None),
        actions,
        custom_icon,
    }
}

fn action_infos(entry: &ExtensionEntry) -> Vec<flyclip_ui::ExtensionActionInfo> {
    use flyclip_ext::model::ActionKind;
    use flyclip_ext::requirement::Requirement;

    let Some(extension) = &entry.extension else {
        return Vec::new();
    };

    extension
        .actions
        .iter()
        .map(|action| {
            let icon_name = action.icon.clone().or_else(|| match &action.kind {
                ActionKind::Builtin { command } => match command.as_str() {
                    "copy" => Some("copy".into()),
                    "paste" => Some("paste".into()),
                    "mail" => Some("mail".into()),
                    "upper" => Some("upper".into()),
                    "lower" => Some("lower".into()),
                    _ => None,
                },
                _ => None,
            });

            let is_paste = match &action.kind {
                ActionKind::Builtin { command } if command == "paste" => true,
                _ => action
                    .requirements
                    .specs()
                    .iter()
                    .any(|s| s.requirement == Requirement::Paste),
            };

            flyclip_ui::ExtensionActionInfo {
                title: action.title.clone().unwrap_or_else(|| entry.name.clone()),
                icon_name,
                is_paste,
            }
        })
        .collect()
}

/// The option controls an extension's panel shows, current values resolved
/// against what the user has set (falling back to declared defaults).
fn option_fields(
    entry: &ExtensionEntry,
    stored: &Option<&std::collections::HashMap<String, String>>,
) -> Vec<flyclip_ui::OptionField> {
    use flyclip_ext::model::OptionType;
    use flyclip_ui::OptionFieldKind;

    let Some(extension) = &entry.extension else {
        return Vec::new();
    };
    let stored = stored.map(|m| m as &std::collections::HashMap<String, String>);
    extension
        .options
        .iter()
        .filter_map(|def| {
            let current = stored
                .and_then(|m| m.get(&def.identifier))
                .cloned()
                .or_else(|| def.default_value.clone())
                .or_else(|| match &def.kind {
                    OptionType::Multiple { values, .. } => values.first().cloned(),
                    OptionType::Boolean => Some("0".to_string()),
                    _ => None,
                })
                .unwrap_or_default();
            let kind = match &def.kind {
                OptionType::Boolean => OptionFieldKind::Toggle,
                OptionType::Multiple { values, labels } => OptionFieldKind::Choice {
                    values: values.clone(),
                    labels: labels.clone(),
                },
                OptionType::String { multiline } => OptionFieldKind::Text {
                    multiline: *multiline,
                },
                OptionType::Secret => OptionFieldKind::Secret,
                OptionType::Heading => return None,
            };
            Some(flyclip_ui::OptionField {
                id: def.identifier.clone(),
                label: def.label.clone().unwrap_or_else(|| def.identifier.clone()),
                value: current,
                kind,
            })
        })
        .collect()
}

/// The flat options map the matcher and the URL tier see: every option of
/// every enabled extension, stored value or declared default.
fn flatten_options(
    entries: &[ExtensionEntry],
    stored: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
) -> HashMap<String, String> {
    let mut flat = HashMap::new();
    for entry in entries {
        if !entry.is_enabled() {
            continue;
        }
        let per = stored.get(&entry_id(entry));
        for field in option_fields(entry, &per) {
            flat.insert(field.id, field.value);
        }
    }
    flat
}

/// Everything the bar can offer, assembled from the built-ins plus whatever
/// is installed, in the user's saved order.
///
/// A broken extension becomes a failed entry in the list and nothing more.
/// Refusing to start because one config on disk is malformed would be the
/// worst possible failure mode for a program that lives in the tray.
fn load_all(settings: &Settings) -> (Vec<ExtensionEntry>, Vec<Offer>) {
    // The built-ins come first the way PopClip's do: one entry per action,
    // each switchable and movable on its own, not one bundled pseudo-entry.
    let mut entries = builtin_entries();

    if let Some(dir) = settings::extensions_dir()
        && dir.is_dir()
    {
        match registry::scan_directory(&dir) {
            Ok(scanned) => entries.extend(scanned),
            Err(e) => tracing::warn!("could not scan {}: {e}", dir.display()),
        }
    }

    // Restore user-saved separators from settings.extension_order
    for id in &settings.extension_order {
        if id.starts_with("flyclip.separator.") {
            entries.push(ExtensionEntry {
                path: std::path::PathBuf::new(),
                name: "Separator".into(),
                identifier: Some(id.clone()),
                state: flyclip_ext::registry::ExtensionState::Enabled,
                action_count: 0,
                warnings: Vec::new(),
                error: None,
                extension: None,
            });
        }
    }

    // Apply the user's off-switches…
    for entry in &mut entries {
        if !matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed)
            && settings.disabled_extensions.contains(&entry_id(entry))
        {
            entry.disable();
        }
    }
    // …and their order. Anything the order does not mention keeps its place
    // after everything it does, alphabetically as the scan sorted it.
    let position = |entry: &ExtensionEntry| {
        settings
            .extension_order
            .iter()
            .position(|id| id == &entry_id(entry))
    };
    entries.sort_by_key(|entry| (position(entry), entry.name.to_lowercase()));

    let actions = compose(&entries, &settings.extension_icons);
    (entries, actions)
}

/// Whether an entry is one of flyclip's own: built-ins carry no path, having
/// come from the embedded configs rather than a package on disk.
fn is_builtin(entry: &ExtensionEntry) -> bool {
    entry.path.as_os_str().is_empty() && !is_separator(entry)
}

/// Compile the enabled entries, in order, into the bar's action list.
fn compose(
    entries: &[ExtensionEntry],
    custom_icons: &std::collections::HashMap<String, String>,
) -> Vec<Offer> {
    let mut actions = Vec::new();
    for entry in entries {
        if is_separator(entry) {
            actions.push(Offer {
                action: CompiledAction::separator(),
                builtin: false,
                is_separator: true,
                custom_icon: None,
            });
            continue;
        }
        if !entry.is_enabled() {
            continue;
        }
        let Some(extension) = &entry.extension else {
            continue;
        };
        let id = entry_id(entry);
        let custom_icon = custom_icons.get(&id).cloned();
        // Built-ins have no package directory; `script file` references in
        // them would be a flyclip bug, not a user's package.
        let base = (!is_builtin(entry)).then_some(entry.path.as_path());
        match compile_extension_in(extension, base) {
            Ok(compiled) => {
                for warning in &compiled.warnings {
                    tracing::warn!("{}: {warning}", entry.name);
                }
                let builtin = is_builtin(entry);
                actions.extend(compiled.actions.into_iter().map(|action| Offer {
                    action,
                    builtin,
                    is_separator: false,
                    custom_icon: custom_icon.clone(),
                }));
            }
            Err(e) => tracing::warn!("{}: {e}", entry.name),
        }
    }
    actions
}

/// The built-in actions, one entry each — the way PopClip ships Copy, Paste
/// and Search as individually managed extensions.
///
/// Each goes through the same JSON → model → compile pipeline a package
/// extension goes through, so the built-ins double as a check that the model
/// can express what we ask users to express.
///
/// Paste leads: the long-press gesture exists to make it one hold away.
fn builtin_entries() -> Vec<ExtensionEntry> {
    const CONFIGS: &[(&str, &str)] = &[
        (
            "flyclip.paste",
            r#"{ "name": { "en": "Paste", "zh": "粘贴" }, "description": { "en": "Paste text from clipboard", "zh": "粘贴剪贴板文本" }, "actions": [{ "title": { "en": "Paste", "zh": "粘贴" }, "icon": "paste", "command": "paste", "requirements": ["paste"] }] }"#,
        ),
        (
            "flyclip.copy",
            r#"{ "name": { "en": "Copy", "zh": "复制" }, "description": { "en": "Copy selected text to clipboard", "zh": "复制所选文本到剪贴板" }, "actions": [{ "title": { "en": "Copy", "zh": "复制" }, "icon": "copy", "command": "copy" }] }"#,
        ),
        (
            "flyclip.search",
            r#"{ "name": { "en": "Search", "zh": "搜索" }, "description": { "en": "Search selected text with Bing", "zh": "使用 Bing 搜索所选文本" }, "actions": [{ "title": { "en": "Search", "zh": "搜索" }, "icon": "search", "url": "https://www.bing.com/search?q={flyclip text}", "clean query": true }] }"#,
        ),
        (
            "flyclip.open-link",
            r#"{ "name": { "en": "Open Link", "zh": "打开链接" }, "description": { "en": "Open URL in default browser", "zh": "在默认浏览器中打开网址" }, "actions": [{ "title": { "en": "Open Link", "zh": "打开链接" }, "icon": "link", "url": "{flyclip text}", "requirements": ["url"] }] }"#,
        ),
        (
            "flyclip.mail",
            r#"{ "name": { "en": "Send Email", "zh": "发邮件" }, "description": { "en": "Compose email to selected address", "zh": "向所选邮箱地址撰写邮件" }, "actions": [{ "title": { "en": "Send Email", "zh": "发邮件" }, "icon": "mail", "command": "mail", "requirements": ["email"] }] }"#,
        ),
        (
            "flyclip.upper",
            r#"{ "name": { "en": "Uppercase", "zh": "大写" }, "description": { "en": "Convert text to uppercase", "zh": "将选中文本转换为大写" }, "actions": [{ "title": { "en": "Uppercase", "zh": "大写" }, "icon": "upper", "command": "upper", "after": "paste-result" }] }"#,
        ),
        (
            "flyclip.lower",
            r#"{ "name": { "en": "Lowercase", "zh": "小写" }, "description": { "en": "Convert text to lowercase", "zh": "将选中文本转换为小写" }, "actions": [{ "title": { "en": "Lowercase", "zh": "小写" }, "icon": "lower", "command": "lower", "after": "paste-result" }] }"#,
        ),
    ];

    CONFIGS
        .iter()
        .filter_map(|(identifier, config)| {
            let value: serde_json::Value = match serde_json::from_str(config) {
                Ok(value) => value,
                Err(e) => {
                    tracing::error!("built-in {identifier} does not parse: {e}");
                    return None;
                }
            };
            match Extension::from_value(&value) {
                Ok(built) => Some(ExtensionEntry {
                    path: PathBuf::new(),
                    identifier: Some((*identifier).into()),
                    state: flyclip_ext::registry::ExtensionState::Enabled,
                    warnings: built.warnings,
                    error: None,
                    name: built.extension.name.clone(),
                    action_count: built.extension.actions.len(),
                    extension: Some(built.extension),
                }),
                Err(e) => {
                    tracing::error!("built-in {identifier} does not build: {e}");
                    None
                }
            }
        })
        .collect()
}

/// Where extensions live, for the log line at startup.
pub fn extensions_dir_display() -> String {
    settings::extensions_dir()
        .as_deref()
        .map(PathBuf::from)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<APPDATA not set>".into())
}

/// Recursively removes a file or directory, clearing read-only permissions if needed on Windows.
fn remove_path_recursive(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    if path.is_dir() {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(metadata) = std::fs::metadata(&p) {
                    let mut perms = metadata.permissions();
                    if perms.readonly() {
                        perms.set_readonly(false);
                        let _ = std::fs::set_permissions(&p, perms);
                    }
                }
                if p.is_dir() {
                    let _ = remove_path_recursive(&p);
                } else {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        std::fs::remove_dir(path)
    } else {
        if let Ok(metadata) = std::fs::metadata(path) {
            let mut perms = metadata.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
        std::fs::remove_file(path)
    }
}

/// Collapse adjacent, leading, and trailing separators from a sequence of raw entries.
fn collapse_separators(
    raw_entries: Vec<(BarEntry, Option<LiveButton>)>,
) -> (Vec<BarEntry>, Vec<LiveButton>) {
    let mut entries = Vec::new();
    let mut live = Vec::new();
    let mut prev_was_separator = true; // Drop leading separators

    for (entry, live_btn) in raw_entries {
        if entry.is_separator {
            if !prev_was_separator {
                entries.push(entry);
                prev_was_separator = true;
            }
        } else if let Some(btn) = live_btn {
            entries.push(entry);
            live.push(btn);
            prev_was_separator = false;
        }
    }

    if let Some(last) = entries.last() {
        if last.is_separator {
            entries.pop();
        }
    }

    (entries, live)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_btn(title: &str, action_idx: usize) -> (BarEntry, Option<LiveButton>) {
        (
            BarEntry::action(title.into(), None, false),
            Some(LiveButton {
                action: action_idx,
                text: title.into(),
                full_text: title.into(),
                process: "test.exe".into(),
                deferred: None,
            }),
        )
    }

    fn dummy_sep() -> (BarEntry, Option<LiveButton>) {
        (BarEntry::separator(), None)
    }

    #[test]
    fn test_collapse_adjacent_separators() {
        let raw = vec![
            dummy_sep(),
            dummy_sep(),
            dummy_btn("Copy", 0),
            dummy_sep(),
            dummy_sep(),
            dummy_sep(),
            dummy_btn("Paste", 1),
            dummy_sep(),
            dummy_sep(),
        ];

        let (entries, live) = collapse_separators(raw);
        assert_eq!(entries.len(), 3);
        assert!(!entries[0].is_separator);
        assert_eq!(entries[0].title, "Copy");
        assert!(entries[1].is_separator);
        assert!(!entries[2].is_separator);
        assert_eq!(entries[2].title, "Paste");

        assert_eq!(live.len(), 2);
        assert_eq!(live[0].action, 0);
        assert_eq!(live[1].action, 1);
    }

    #[test]
    fn test_collapse_only_separators() {
        let raw = vec![dummy_sep(), dummy_sep(), dummy_sep()];
        let (entries, live) = collapse_separators(raw);
        assert!(entries.is_empty());
        assert!(live.is_empty());
    }

    #[test]
    fn test_collapse_no_separators() {
        let raw = vec![
            dummy_btn("Copy", 0),
            dummy_btn("Search", 1),
            dummy_btn("Paste", 2),
        ];
        let (entries, live) = collapse_separators(raw);
        assert_eq!(entries.len(), 3);
        assert_eq!(live.len(), 3);
    }

    #[test]
    fn test_collapse_interspersed_separators() {
        let raw = vec![
            dummy_btn("A", 0),
            dummy_sep(),
            dummy_btn("B", 1),
            dummy_sep(),
            dummy_btn("C", 2),
        ];
        let (entries, live) = collapse_separators(raw);
        assert_eq!(entries.len(), 5);
        assert!(!entries[0].is_separator);
        assert!(entries[1].is_separator);
        assert!(!entries[2].is_separator);
        assert!(entries[3].is_separator);
        assert!(!entries[4].is_separator);
        assert_eq!(live.len(), 3);
    }

    #[test]
    fn test_entry_for_custom_icon() {
        use flyclip_ext::runtime::{CompiledAction, CompiledKind};

        let action = CompiledAction {
            title: "Translate".into(),
            identifier: None,
            icon: Some("translate".into()),
            matcher: flyclip_ext::matching::Matcher::default(),
            kind: CompiledKind::Builtin {
                command: "translate".into(),
            },
            before: None,
            after: None,
            stay_visible: false,
            restore_pasteboard: false,
            base: None,
        };

        // 1. Default (no override) -> uses action's icon
        let entry = entry_for(&action, false, None);
        assert_eq!(entry.title, "Translate");
        assert_eq!(entry.icon, Some(Icon::Translate));

        // 2. Custom icon "sparkles" -> overrides to Sparkles
        let entry = entry_for(&action, false, Some("sparkles"));
        assert_eq!(entry.title, "Translate");
        assert_eq!(entry.icon, Some(Icon::Sparkles));

        // 3. Custom override "text" -> forces icon to None (text mode)
        let entry = entry_for(&action, false, Some("text"));
        assert_eq!(entry.title, "Translate");
        assert_eq!(entry.icon, None);

        // 4. Custom override "none" -> forces icon to None
        let entry = entry_for(&action, false, Some("none"));
        assert_eq!(entry.title, "Translate");
        assert_eq!(entry.icon, None);
    }
}
