//! Pure Rust NSH frontend & native backend for MioClip.

pub mod backend;
pub mod i18n;
pub mod ui;
pub mod updater;

use std::{
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc, LazyLock, Mutex, Once,
        atomic::{AtomicU64, Ordering},
    },
};

use nsh_core::prelude::*;

use crate::{
    backend::{ActionOffer, AppBackend, AppSnapshot, LiveBackend},
    i18n::{set_language, t_owned},
    ui::{
        action_bar::{
            ActionBarState, BarPlace, ExitRequest, ExitVariant, SelectionBarController,
            action_toolbar, selection_bar_overlay,
        },
        controls::button_tooltip,
        icons::{IconName, icon},
        shell::{ShellConfig, mioclip_shell},
        startup_hud::startup_hud_surface,
        surface::text_primary,
        update_card::update_card,
    },
    updater::{NshUpdaterDriver, UpdateDriver, UpdatePriority, UpdaterController, wall_clock_ms},
};

#[native_module("mioclip-app")]
fn register_module(registry: &mut nsh_core::element::Registry) {
    registry.register::<App>();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Props)]
pub struct EmptyProps {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Props)]
pub struct TestHostProps {
    pub id: u64,
}

type BoxedFixtureFactory = Box<dyn FnOnce() -> AnyElement + Send>;

static TEST_FIXTURES: LazyLock<Mutex<HashMap<u64, BoxedFixtureFactory>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_TEST_FIXTURE_ID: AtomicU64 = AtomicU64::new(1);
static APP_INIT: Once = Once::new();

pub fn ensure_app_initialized() {
    APP_INIT.call_once(|| {
        backend::init_tracing();
        backend::protocol::register_if_packaged();
    });
}

/// Live application entrypoint component.
#[component]
pub fn App() -> impl IntoElement {
    ensure_app_initialized();
    mioclip_shell(ShellConfig {
        backend: Rc::new(LiveBackend),
        updater_driver: Arc::new(NshUpdaterDriver::default()),
        initial_tab: 0,
        headless_mode: false,
    })
}

/// Builds the full UI shell with an injected backend and update driver (for integration testing).
pub fn build_app_with_backend(
    backend: Rc<dyn AppBackend>,
    updater_driver: Arc<dyn UpdateDriver>,
    initial_tab: usize,
) -> impl IntoElement {
    mioclip_shell(ShellConfig {
        backend,
        updater_driver,
        initial_tab,
        headless_mode: true,
    })
}

/// Registers a `Send` element factory across threads for [`TestHost`], returning its unique ID.
pub fn register_test_fixture<E: IntoElement + 'static>(
    factory: impl FnOnce() -> E + Send + 'static,
) -> u64 {
    let id = NEXT_TEST_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    TEST_FIXTURES
        .lock()
        .unwrap()
        .insert(id, Box::new(move || factory().into_element()));
    id
}

#[component]
pub fn TestHost(props: TestHostProps, _cx: Scope<NoEvent>) -> impl IntoElement {
    let id = props.id;
    let el = TEST_FIXTURES.lock().unwrap().remove(&id);
    match el {
        Some(f) => f(),
        None => view().into_element(),
    }
}

#[component]
pub fn AboutFixture(_props: EmptyProps, _cx: Scope<NoEvent>) -> impl IntoElement {
    set_language(1);
    let ctrl = UpdaterController::new(Arc::new(NshUpdaterDriver::default()), wall_clock_ms, || {
        UpdatePriority::Mirror
    });
    view()
        .p(px(16.0))
        .child(update_card(ctrl, || "mirror".to_owned(), Rc::new(|_| {})))
}

#[component]
pub fn ToolbarFixture(_props: EmptyProps, _cx: Scope<NoEvent>) -> impl IntoElement {
    set_language(1);
    let actions = vec![
        ActionOffer {
            title: "复制".to_owned(),
            icon: Some("copy".to_owned()),
            separator: false,
            deferred_wait: false,
            has_submenu: false,
            is_back: false,
        },
        ActionOffer {
            title: "搜索".to_owned(),
            icon: Some("search".to_owned()),
            separator: false,
            deferred_wait: false,
            has_submenu: false,
            is_back: false,
        },
    ];
    let pressed = signal(0_u64);
    view()
        .p(px(16.0))
        .gap(px(8.0))
        .child(action_toolbar(
            actions,
            true,
            || 1,
            Some("toolbar-preview"),
            None,
            None,
            move |_| {
                pressed.update(|n| *n += 1);
            },
        ))
        .child(text(move || format!("pressed:{}", pressed.get())))
}

#[component]
pub fn StartupHudFixture(_props: EmptyProps, _cx: Scope<NoEvent>) -> impl IntoElement {
    set_language(1);
    let opened = signal(false);
    view()
        .p(px(16.0))
        .gap(px(8.0))
        .child(startup_hud_surface(
            t_owned("选中文本即刻弹出工具条"),
            None,
            move || opened.set(true),
        ))
        .child(when(move || opened.get(), || text("hud-opened")))
}

#[component]
pub fn SelectionBarOverlayFixture(_props: EmptyProps, _cx: Scope<NoEvent>) -> impl IntoElement {
    set_language(1);
    let actions = signal(ActionBarState {
        x: 100.0,
        y: 100.0,
        rev: 1,
        place: BarPlace::Below,
        labels: vec![ActionOffer {
            title: "复制".to_owned(),
            icon: Some("copy".to_owned()),
            separator: false,
            deferred_wait: false,
            has_submenu: false,
            is_back: false,
        }],
    });
    let ctrl = SelectionBarController::new();
    let done = signal(false);
    view()
        .w(px(360.0))
        .h(px(140.0))
        .child(when(
            move || !done.get(),
            move || {
                let ctrl_inner = ctrl.clone();
                let ctrl_click = ctrl.clone();
                selection_bar_overlay(
                    actions,
                    signal(None),
                    ctrl_inner,
                    || 1,
                    move |_| {
                        ctrl_click.play_exit(ExitRequest {
                            delay_ms: Some(600),
                            variant: ExitVariant::Confirm,
                            place: BarPlace::Below,
                            confirm_text: Some("已复制".to_owned()),
                            on_done: Box::new(move || {
                                let _ = done.try_set(true);
                            }),
                        });
                    },
                    |_| {},
                    || {},
                )
            },
        ))
        .child(when(move || done.get(), || text("overlay-done")))
}

#[component]
pub fn TooltipFixture(_props: EmptyProps, _cx: Scope<NoEvent>) -> impl IntoElement {
    set_language(1);
    view().p(px(24.0)).child(
        nsh_base::button()
            .test_id("tip-target")
            .tooltip(button_tooltip(t_owned("复制")))
            .child(icon(IconName::Copy, 15.0, 1.8, text_primary))
            .child(text("TooltipTarget")),
    )
}

pub fn app_capabilities() -> nsh_core::access::Capabilities {
    let mut caps = nsh_core::access::Capabilities::all();
    let mut win = nsh_core::access::WindowsGrant::default();
    win.overlay = true;
    caps.windows = Some(win);
    caps
}

pub fn default_test_snapshot() -> AppSnapshot {
    AppSnapshot::default()
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use nsh_core::{
        access::{Access, Capabilities},
        desktop::{
            Backdrop, WindowAttributes, WindowFrameStyle, WindowKind, WindowLevel,
            WindowPointerEvents,
        },
    };

    use super::app_capabilities;

    #[test]
    fn app_capabilities_allow_selection_bar_overlay() {
        let mut attrs = WindowAttributes::for_kind(WindowKind::Overlay);
        attrs.transparent = Some(true);
        attrs.shadow = Some(false);
        attrs.focusable = Some(false);
        attrs.activate = Some(false);
        attrs.taskbar = Some(false);
        attrs.resizable = Some(false);
        attrs.frame = Some(WindowFrameStyle::None);
        attrs.backdrop = Some(Backdrop::None);
        attrs.level = Some(WindowLevel::Floating);
        attrs.pointer_events = Some(WindowPointerEvents::BoxNone);

        let restricted = Access {
            declared: Capabilities::all(),
            granted: None,
        };
        assert!(
            restricted
                .check_window(WindowKind::Overlay, &attrs, 1)
                .is_err()
        );

        let allowed = Access {
            declared: app_capabilities(),
            granted: None,
        };
        assert!(allowed.check_window(WindowKind::Overlay, &attrs, 1).is_ok());
    }

    #[test]
    fn embedded_app_icon_is_valid_png_data_uri() {
        let uri = crate::ui::sidebar::app_icon_uri();
        let encoded = uri
            .strip_prefix("data:image/png;base64,")
            .expect("app_icon_uri must be a PNG data URI");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("app_icon_uri must decode as valid base64");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(!crate::ui::sidebar::app_icon().is_empty());
    }
}
