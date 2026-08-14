//! Main window smoke test.
//!
//! Opens the settings shell directly so the UI can be iterated independently
//! from the tray and capture engine.
//!
//!     cargo run -p flyclip-ui --example main_probe

use std::time::Duration;

use flyclip_ui::{ExtensionItem, MainWindow};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

fn main() -> anyhow::Result<()> {
    let window = MainWindow::new()?;
    let extensions = vec![
        ExtensionItem {
            name: "搜索".into(),
            detail: "2 个动作 · flyclip 内置".into(),
            enabled: true,
            failed: false,
        },
        ExtensionItem {
            name: "Wikipedia".into(),
            detail: "1 个动作 · 有 1 条导入警告".into(),
            enabled: true,
            failed: false,
        },
        ExtensionItem {
            name: "Legacy macOS".into(),
            detail: "无法加载：AppleScript 不受支持".into(),
            enabled: false,
            failed: true,
        },
    ];
    window.set_extensions(ModelRc::new(VecModel::from(extensions)));
    window.set_extension_count(3);
    window.set_enabled_extension_count(2);

    window.on_navigate({
        let weak = window.as_weak();
        move |page| {
            if let Some(window) = weak.upgrade() {
                window.set_page(page);
            }
        }
    });
    window.on_toggle_enabled({
        let weak = window.as_weak();
        move || {
            if let Some(window) = weak.upgrade() {
                let enabled = window.get_enabled();
                window.set_enabled(!enabled);
            }
        }
    });
    window.on_toggle_clipboard_fallback({
        let weak = window.as_weak();
        move || {
            if let Some(window) = weak.upgrade() {
                let enabled = window.get_clipboard_fallback();
                window.set_clipboard_fallback(!enabled);
            }
        }
    });
    window.on_toggle_extension(|index| {
        eprintln!("toggle extension {index}");
    });
    window.on_import_extension(|| {
        eprintln!("import extension requested");
    });

    window.show()?;
    let timer = Timer::default();
    timer.start(TimerMode::SingleShot, Duration::from_secs(8), || {
        let _ = slint::quit_event_loop();
    });
    slint::run_event_loop_until_quit()?;
    Ok(())
}
