//! flyclip: select text anywhere on Windows, get an action bar.
//!
//! Lives in the tray. Startup is deliberately ordered:
//!
//! 1. claim single-instance, or hand off to the copy already running
//! 2. load settings, reconciling them with the registry where the two overlap
//! 3. start the GPUI event loop, and build everything else *inside* it
//!
//! Step 3 is not stylistic. GPUI owns the thread and its message pump, and the
//! tray, the hotkey manager and the beacon window all need the thread whose
//! pump dispatches to them — which does not exist until the loop is running.

// A tray app should not flash a console window. Kept in debug builds so
// `scripts/dev.ps1` can show the log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(
    clippy::type_complexity,
    clippy::collapsible_if,
    clippy::let_unit_value,
    clippy::permissions_set_readonly_false
)]

mod app;
mod autostart;
mod capture;
mod downloader;
mod icon;
mod protocol;
mod settings;
mod single;
mod tray;
pub(crate) mod updater;

use settings::Settings;

fn main() -> anyhow::Result<()> {
    let log_path = init_tracing();
    if let Some(path) = &log_path {
        tracing::info!("log: {}", path.display());
    }

    std::panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Box<Any>".into()
        };
        let msg = format!("PANIC at {location}: {payload}\nBacktrace:\n{backtrace:?}\n");
        tracing::error!("{msg}");
        if let Some(dir) = settings::config_dir() {
            let _ = std::fs::write(dir.join("panic.log"), &msg);
        }
        eprintln!("{msg}");
    }));

    let args: Vec<String> = std::env::args().collect();
    let invocation_arg = args.iter().skip(1).find(|arg| {
        let trimmed = arg.trim().trim_matches('"');
        if trimmed.starts_with("flyclip://") {
            return true;
        }
        let lower = trimmed.to_lowercase();
        lower
            .rsplit_once('.')
            .map(|(_, ext)| {
                matches!(
                    ext,
                    "flyclipextz" | "flyclipext" | "popclipextz" | "popclipext"
                )
            })
            .unwrap_or(false)
    });

    let Some(_claim) = single::claim() else {
        if let Some(arg) = invocation_arg {
            tracing::info!("forwarding invocation argument to running instance: {arg}");
            single::forward_to_existing(arg);
        } else {
            tracing::info!("flyclip is already running; raising its window");
            single::raise_existing();
        }
        return Ok(());
    };

    // Clean up stale update temporary downloads
    updater::cleanup_stale_updates();

    // Auto-register flyclip:// protocol and .flyclipextz file association in Windows registry
    if let Err(e) = protocol::register() {
        tracing::warn!(
            "could not register flyclip:// URL scheme or file associations in registry: {e}"
        );
    }

    if let Some(arg) = invocation_arg {
        protocol::handle_arg(arg);
    }

    let (mut settings, warnings) = load_settings();
    for warning in &warnings {
        tracing::warn!("{warning}");
    }

    // The registry is the truth about autostart; the settings file is only a
    // record of what we last asked for. They drift whenever the user edits the
    // Startup tab in Task Manager, and the registry has to win.
    let registered = autostart::is_enabled();
    if registered != settings.start_with_windows {
        tracing::info!(
            registered,
            recorded = settings.start_with_windows,
            "autostart differs from the settings file; trusting the registry"
        );
        settings.start_with_windows = registered;
    }

    // Write the file out on a first run, before anything has changed. The
    // hotkey is only editable by hand for now, and telling someone to edit a
    // file that does not exist is not a useful instruction.
    if let Some(path) = settings::config_path()
        && !path.exists()
        && let Err(e) = settings.save(&path)
    {
        tracing::warn!("could not create {}: {e}", path.display());
    }

    tracing::info!("extensions: {}", app::extensions_dir_display());

    let shared = capture::Shared::new(
        settings.auto_trigger,
        settings.clipboard_fallback,
        settings.hold_trigger,
        settings.hold_trigger_ms,
        settings.app_rules.clone(),
    );
    if let Err(e) = capture::spawn(shared.clone(), app::deliver) {
        anyhow::bail!("could not start the capture thread: {e}");
    }

    install_console_handler();

    gpui_kit::application()
        .with_assets(flyclip_ui::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            cx.set_quit_mode(gpui::QuitMode::Explicit);
            if let Err(e) = app::build(cx, settings, shared) {
                tracing::error!("could not start the app: {e}");
                cx.quit();
            }
        });
    Ok(())
}

/// Make Ctrl+C in the console quit the way the tray's Quit does.
///
/// Without this the default handler kills the process outright, which exits
/// with `STATUS_CONTROL_C_EXIT`. Cargo then reports "process didn't exit
/// successfully" and cmd asks whether to terminate the batch job — an alarming
/// pair of messages for what was a deliberate quit, and noise that would hide a
/// real crash. Only meaningful in a debug build, where there is a console at
/// all; harmless otherwise.
fn install_console_handler() {
    use windows::Win32::System::Console::SetConsoleCtrlHandler;
    use windows::core::BOOL;

    unsafe extern "system" fn handler(_event: u32) -> BOOL {
        // Returns immediately — a handler that takes more than a few seconds is
        // killed along with the process it was trying to shut down cleanly.
        app::post(app::Event::Quit);
        // Handled: suppress the default, which is to terminate.
        BOOL(1)
    }

    // SAFETY: registering a handler function with static lifetime.
    if let Err(e) = unsafe { SetConsoleCtrlHandler(Some(handler), true) } {
        tracing::debug!("no console control handler: {e}");
    }
}

fn load_settings() -> (Settings, Vec<String>) {
    match settings::config_path() {
        Some(path) => Settings::load(&path),
        None => (
            Settings::default(),
            vec!["APPDATA is not set; settings will not be saved".into()],
        ),
    }
}

/// Console plus a file next to the settings.
///
/// The file is not a convenience. A tray app's console is invisible in the
/// build people actually run, and asking someone to select a console's
/// scrollback by hand — or piping it through a shell that turns stderr into
/// errors and the file into UTF-16 — is how diagnosing anything here has gone
/// wrong before. The program knows where its own log should go.
fn init_tracing() -> Option<std::path::PathBuf> {
    use tracing_subscriber::prelude::*;

    let default_filter = if cfg!(debug_assertions) {
        "flyclip=debug,flyclip_exec=debug,flyclip_js=debug,flyclip_ext=info,flyclip_core=info"
    } else {
        "flyclip=info,flyclip_exec=info,flyclip_js=info,flyclip_ext=warn,flyclip_core=warn"
    };

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| default_filter.into());

    let console = tracing_subscriber::fmt::layer().with_target(true);

    let path = settings::config_dir().map(|dir| dir.join("flyclip.log"));
    let file = path.as_ref().and_then(|path| {
        std::fs::create_dir_all(path.parent()?).ok()?;
        // Truncated per run rather than appended: what matters is the session
        // being asked about, and an unbounded log on a program that runs all
        // day is its own problem.
        std::fs::File::create(path).ok()
    });

    let wrote_to = file.is_some().then(|| path.clone()).flatten();
    tracing_subscriber::registry()
        .with(filter)
        .with(console)
        .with(file.map(|file| {
            tracing_subscriber::fmt::layer()
                .with_target(false)
                // No escape codes in a file someone is going to open in an
                // editor and paste from.
                .with_ansi(false)
                .with_writer(file)
        }))
        .init();

    wrote_to
}
