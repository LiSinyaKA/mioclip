//! flyclip: select text anywhere on Windows, get an action bar.
//!
//! Lives in the tray. Startup is deliberately ordered:
//!
//! 1. claim single-instance, or hand off to the copy already running
//! 2. load settings, reconciling them with the registry where the two overlap
//! 3. start the event loop, and build everything else *inside* it
//!
//! Step 3 is not stylistic. Slint creates native windows lazily, and the tray,
//! the hotkey manager and the beacon window all need the thread that pumps
//! their messages — which does not exist until the loop is running.

// A tray app should not flash a console window. Kept in debug builds so
// `scripts/dev.ps1` can show the log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod capture;
mod icon;
mod settings;
mod single;
mod tray;

use settings::Settings;

fn main() -> anyhow::Result<()> {
    let log_path = init_tracing();
    if let Some(path) = &log_path {
        tracing::info!("log: {}", path.display());
    }

    let Some(_claim) = single::claim() else {
        // Not an error: double-clicking the icon of a program already running
        // should show its window, and that is what this does.
        tracing::info!("flyclip is already running; raising its window");
        single::raise_existing();
        return Ok(());
    };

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

    let shared = capture::Shared::new(settings.auto_trigger, settings.clipboard_fallback);
    if let Err(e) = capture::spawn(shared.clone(), app::deliver) {
        anyhow::bail!("could not start the capture thread: {e}");
    }

    app::build(settings, shared)?;

    // The bar's native window has to wait for the loop to own the thread; see
    // `app::build`. A one-shot timer is the earliest callback Slint will run.
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(1),
        app::realize,
    );

    install_console_handler();

    // Not `run_event_loop`: hiding the last window would otherwise end the
    // process, and flyclip spends most of its life with no window shown.
    slint::run_event_loop_until_quit()?;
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
        let _ = slint::quit_event_loop();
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

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "flyclip=info,flyclip_core=warn,flyclip_ext=warn".into());

    let console = tracing_subscriber::fmt::layer().with_target(false);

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
