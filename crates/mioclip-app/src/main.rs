//! Standalone Pure Rust NSH entrypoint for MioClip.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
fn main() -> impl std::process::Termination {
    use nsh_core::platform::Appearance;
    use nsh_platform_windows::{AppOptions, AppSource, Limits, Root, run_app};

    mioclip_app::ensure_app_initialized();

    let root = Root::of::<mioclip_app::App>()
        .app_id("com.unifan.mioclip")
        .capabilities(mioclip_app::app_capabilities());

    run_app(
        AppSource::Rust(root),
        AppOptions {
            title: "MioClip".to_owned(),
            app_id: "com.unifan.mioclip".to_owned(),
            size: (960, 660),
            appearance: Appearance::System,
            limits: Limits::standalone(),
            single_instance: true,
            login_item: true,
            notifications: true,
            ..Default::default()
        },
    )
}

#[cfg(target_os = "macos")]
fn main() -> impl std::process::Termination {
    use nsh_core::platform::Appearance;
    use nsh_platform_macos::{AppOptions, AppSource, Limits, Root, run_app};

    mioclip_app::ensure_app_initialized();

    let root = Root::of::<mioclip_app::App>()
        .app_id("com.unifan.mioclip")
        .capabilities(mioclip_app::app_capabilities());

    run_app(
        AppSource::Rust(root),
        AppOptions {
            title: "MioClip".to_owned(),
            app_id: "com.unifan.mioclip".to_owned(),
            size: (960, 660),
            appearance: Appearance::System,
            limits: Limits::standalone(),
            keep_alive_on_close: true,
            login_item: true,
            notifications: true,
            ..Default::default()
        },
    )
}

#[cfg(target_os = "linux")]
fn main() -> impl std::process::Termination {
    use nsh_core::platform::Appearance;
    use nsh_platform_linux::{AppOptions, AppSource, Limits, Root, run_app};

    mioclip_app::ensure_app_initialized();

    let root = Root::of::<mioclip_app::App>()
        .app_id("com.unifan.mioclip")
        .capabilities(mioclip_app::app_capabilities());

    run_app(
        AppSource::Rust(root),
        AppOptions {
            title: "MioClip".to_owned(),
            app_id: "com.unifan.mioclip".to_owned(),
            size: (960, 660),
            appearance: Appearance::System,
            limits: Limits::standalone(),
            single_instance: true,
            login_item: true,
            notifications: true,
            schemes: vec!["mioclip".to_owned()],
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
compile_error!("mioclip-app currently targets Windows, macOS, and Linux.");
