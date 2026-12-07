//! Tray icon and menu.
//!
//! The tray is where flyclip lives: no taskbar button, no window on startup.
//!
//! It shares the UI thread's message pump rather than running one of its own.
//! `tray-icon` and `muda` both create ordinary windows on the calling thread,
//! and GPUI's event loop dispatches messages for every window on its thread —
//! so building the tray from inside that loop is all the integration needed.
//! A second pump was the thing to avoid, and this is how it is avoided.

use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::app;
use crate::icon;

/// What a menu entry asks the app to do.
///
/// Fieldless so it can cross the thread boundary into the event loop without
/// borrowing anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    ShowMain,
    ToggleAuto,
    OpenExtensions,
    CheckUpdate,
    Quit,
}

impl Command {
    /// Menu ids are chosen, not generated, so the handler can be a plain match
    /// instead of a map it would have to reach for across threads.
    const fn id(self) -> &'static str {
        match self {
            Self::ShowMain => "show-main",
            Self::ToggleAuto => "toggle-auto",
            Self::OpenExtensions => "open-extensions",
            Self::CheckUpdate => "check-update",
            Self::Quit => "quit",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        [
            Self::ShowMain,
            Self::ToggleAuto,
            Self::OpenExtensions,
            Self::CheckUpdate,
            Self::Quit,
        ]
        .into_iter()
        .find(|command| command.id() == id)
    }
}

pub struct Tray {
    /// Dropping a `TrayIcon` removes it from the notification area, so this is
    /// held even though nothing reads it.
    _icon: TrayIcon,
    auto: CheckMenuItem,
}

impl Tray {
    /// Build the tray. Call from inside the event loop.
    pub fn create(auto_trigger: bool) -> anyhow::Result<Self> {
        let menu = Menu::new();
        let show = MenuItem::with_id(Command::ShowMain.id(), "显示主界面", true, None);
        let auto = CheckMenuItem::with_id(
            Command::ToggleAuto.id(),
            "自动划词",
            true,
            auto_trigger,
            None,
        );
        let extensions = MenuItem::with_id(Command::OpenExtensions.id(), "扩展目录", true, None);
        let update = MenuItem::with_id(Command::CheckUpdate.id(), "检查更新", true, None);
        let quit = MenuItem::with_id(Command::Quit.id(), "退出", true, None);

        menu.append(&show)?;
        menu.append(&auto)?;
        menu.append(&extensions)?;
        menu.append(&update)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&quit)?;

        #[cfg(target_os = "windows")]
        let image = Icon::from_resource(1, Some((32, 32)))
            .or_else(|_| Icon::from_rgba(icon::rgba(), icon::SIZE, icon::SIZE))?;
        #[cfg(not(target_os = "windows"))]
        let image = Icon::from_rgba(icon::rgba(), icon::SIZE, icon::SIZE)?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("flyclip")
            .with_icon(image)
            .build()?;

        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let Some(command) = Command::from_id(event.id.as_ref()) else {
                return;
            };
            // Posted, never run here: this fires from inside a window
            // procedure, where re-entering the UI would deadlock. `post` is a
            // non-blocking try_send.
            app::post(app::Event::Command(command));
        })));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            // Left double-click is the convention for "show me the window".
            // A single click belongs to the menu.
            if let TrayIconEvent::DoubleClick {
                button: tray_icon::MouseButton::Left,
                ..
            } = event
            {
                app::post(app::Event::Raise);
            }
        }));

        Ok(Self { _icon: tray, auto })
    }

    /// Keep the tick next to 自动划词 in step with the real state, which the
    /// main window can also change.
    pub fn set_auto_trigger(&self, enabled: bool) {
        self.auto.set_checked(enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_round_trips_through_its_id() {
        for command in [
            Command::ShowMain,
            Command::ToggleAuto,
            Command::OpenExtensions,
            Command::Quit,
        ] {
            assert_eq!(Command::from_id(command.id()), Some(command));
        }
    }

    #[test]
    fn an_unknown_id_is_ignored_rather_than_guessed_at() {
        assert_eq!(Command::from_id("something-else"), None);
    }
}
