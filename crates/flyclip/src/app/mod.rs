//! Everything that lives on the GPUI main thread.
//!
//! GPUI owns the thread and its message pump; every other source of events —
//! the capture thread, tray callbacks, hotkeys, a second instance's beacon —
//! reaches the app by pushing onto one async channel, whose receiving task is
//! spawned inside the GPUI run loop. Nothing outside this thread ever touches
//! app state directly.

pub use flyclip_runtime::action_runner;
pub mod bar_controller;
pub mod extensions_loader;
pub mod settings_controller;
pub mod types;
pub mod updater_controller;

use std::collections::HashMap;
use std::sync::Arc;

use flyclip_ext::registry::ExtensionEntry;
use flyclip_ui::{Bar, SettingsView, Tooltip};
use gpui::{App, prelude::*};

use crate::capture::Shared;
use crate::settings::Settings;
use crate::tray::{Command, Tray};

pub use extensions_loader::extensions_dir_display;
pub use types::{Event, Offer, deliver, post, raise};

use extensions_loader::{flatten_options, load_all};
use types::{EVENTS, LiveButton};

/// Everything the UI thread owns, as one GPUI entity.
pub struct AppFrame {
    update: updater_controller::State,
    pub(crate) bar: Bar,
    pub(crate) tooltip: Option<Tooltip>,
    pub(crate) settings_window: Option<gpui::WindowHandle<SettingsView>>,
    /// The gpui id of the settings window, to notice its closing.
    pub(crate) settings_id: Option<gpui::WindowId>,
    pub(crate) tray: Tray,
    /// Both exist purely to stay alive: the beacon window listens for a second
    /// instance, and dropping the hotkey manager unregisters the hotkey.
    pub(crate) _beacon: crate::single::Beacon,
    pub(crate) _hotkey: Option<global_hotkey::GlobalHotKeyManager>,
    /// Every action currently on offer, in extension order. Rebuilt whenever
    /// an extension is toggled or moved.
    pub(crate) actions: Arc<Vec<Offer>>,
    pub(crate) options: Arc<HashMap<String, String>>,
    pub(crate) live: Vec<LiveButton>,
    pub(crate) settings: Settings,
    pub(crate) shared: Arc<Shared>,
    /// The extension list as the settings window shows it: built-ins first,
    /// then the installed ones, both ordered by the user's saved order.
    pub(crate) extensions: Vec<ExtensionEntry>,
    pub(crate) pending_install: Option<crate::protocol::InstallRequest>,
    pub(crate) trim_generation: usize,
}

/// Register the passive-mode hotkey.
///
/// A failure here is reported and survived. The hotkey is a convenience, and
/// the most likely cause — another program already owns that combination — is
/// something the user can fix in settings without flyclip refusing to run.
pub(crate) fn register_hotkey(spec: &str) -> Option<global_hotkey::GlobalHotKeyManager> {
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

/// Build everything, on the GPUI thread, inside the run loop.
pub fn build(cx: &mut App, settings: Settings, shared: Arc<Shared>) -> anyhow::Result<()> {
    let (tx, rx) = async_channel::unbounded::<Event>();
    EVENTS.set(tx).ok();
    types::MAIN_THREAD_ID.store(
        unsafe { windows::Win32::System::Threading::GetCurrentThreadId() },
        std::sync::atomic::Ordering::Release,
    );

    // The bar first: its HWND is what the capture thread needs to tell a click
    // on the bar from a click anywhere else, and what `types::post` uses to wake up the UI thread.
    let bar = Bar::open(cx)?;
    let bar_hwnd = bar.hwnd().0 as isize;
    shared.set_bar_hwnd(bar_hwnd);
    types::set_bar_hwnd(bar_hwnd);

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
        tooltip: None,
        update: Default::default(),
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
        trim_generation: 0,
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
                flyclip_core::win::trim_working_set();
            }
        });
    })
    .detach();

    // Show animated startup HUD notification ("已启动到后台托盘")
    let (hud_title, hud_badge, hud_subtitle) = {
        let frame_ref = frame.read(cx);
        let i18n = flyclip_ui::I18n::new(
            flyclip_ui::Language::from_u8(frame_ref.settings.language),
            flyclip_core::system_is_chinese(),
        );
        let title = i18n.startup_hud_title();
        let badge = i18n.startup_hud_status_active();
        let subtitle = i18n.startup_hud_desc(&frame_ref.settings.hotkey);
        (title, badge, subtitle)
    };

    if let Err(e) = flyclip_ui::StartupHud::show(cx, hud_title, hud_badge, hud_subtitle) {
        tracing::warn!("could not show startup hud: {e}");
    }

    // Pre-warm the tooltip window during idle (2s after startup) so first hover has 0 latency.
    let weak = frame.downgrade();
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(2000))
            .await;
        let _ = weak.update(cx, |frame, cx| {
            if frame.tooltip.is_none() {
                match Tooltip::open(cx) {
                    Ok(tip) => frame.tooltip = Some(tip),
                    Err(e) => tracing::warn!("could not pre-warm tooltip window: {e}"),
                }
            }
        });
    })
    .detach();

    // Trim initial working set once HUD animation, UI initialization and GPU pipelines settle.
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(2800))
            .await;
        flyclip_core::win::trim_working_set();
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

impl AppFrame {
    pub(crate) fn handle(&mut self, event: Event, cx: &mut gpui::Context<AppFrame>) {
        match event {
            Event::Dismiss => {
                tracing::debug!("dismissed");
                if let Some(tooltip) = &self.tooltip {
                    tooltip.hide();
                }
                self.bar.hide();

                // Debounce working set trim by 3 seconds to avoid system-call churn on rapid interactions
                self.trim_generation = self.trim_generation.wrapping_add(1);
                let target_gen = self.trim_generation;
                cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(3))
                        .await;
                    let _ = cx.update(|cx| {
                        let _ = weak.update(cx, |frame, _| {
                            if frame.trim_generation == target_gen
                                && frame.settings_window.is_none()
                            {
                                flyclip_core::win::trim_working_set();
                            }
                        });
                    });
                })
                .detach();
            }
            Event::Show(selection, is_hotkey) => {
                // Invalidate any pending debounced working set trim
                self.trim_generation = self.trim_generation.wrapping_add(1);
                self.show_bar(&selection, is_hotkey, cx);
            }
            Event::Command(command) => self.command(command, cx),
            Event::Raise => self.show_main(cx),
            Event::RequestInstall(req) => self.show_install_dialog(req, cx),
            Event::Hotkey => self.shared.request_hotkey_capture(),
            Event::Quit => cx.quit(),
        }
    }

    pub(crate) fn command(&mut self, command: Command, cx: &mut gpui::Context<AppFrame>) {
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
}

#[cfg(test)]
mod tests {
    use super::bar_controller::collapse_separators;
    use super::extensions_loader::entry_for;
    use super::types::LiveButton;
    use flyclip_ui::{BarEntry, Icon};

    fn dummy_btn(title: &str, action_idx: usize) -> (BarEntry, Option<LiveButton>) {
        (
            BarEntry::action(title.into(), None, false),
            Some(LiveButton {
                action: action_idx,
                text: title.into(),
                full_text: title.into(),
                process: "test.exe".into(),
                deferred: None,
                can_paste: true,
                can_cut: true,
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
