//! flyclip end to end: select text anywhere, get a bar, click an action.
//!
//! The first vertical slice through all four crates. The actions are built from
//! the typed extension model and run through the real executor, so the demo
//! exercises exactly the path a package extension will take.
//!
//!     cargo run -p flyclip-ui --example demo

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flyclip_core::hook::MouseHook;
use flyclip_core::{Engine, Event, GestureDetector, Selection, win as core_win};
use flyclip_ext::requirement::Context;
use flyclip_ext::{CompiledAction, Extension, compile_extension};
use flyclip_ui::Bar;

/// What the capture thread hands to the UI thread.
enum Message {
    Show(Box<Selection>),
    Dismiss,
}

/// Crossing the thread boundary.
///
/// A queue plus `invoke_from_event_loop` rather than a polling timer: the UI
/// thread stays asleep until there is something to do, and `Selection` never
/// has to be smuggled through a closure that must be `Send`.
static QUEUE: Mutex<Vec<Message>> = Mutex::new(Vec::new());

thread_local! {
    /// UI-thread-owned state. Slint components are not `Send`, so this is the
    /// only place they may live.
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

/// One button currently on the bar.
struct LiveButton {
    /// Index into `Ui::actions`. Stored explicitly because the visible buttons
    /// are a filtered view of the actions — using the button's own position
    /// to index the action list would fire the wrong one as soon as any action
    /// failed to match.
    action: usize,
    /// What this button acts on. Requirement narrowing means it is often not
    /// the selection: a `url` action gets just the link.
    text: String,
    /// The selection in full, for actions and steps that want the original.
    full_text: String,
}

struct Ui {
    bar: Bar,
    /// Shared with the worker threads that run actions, so a click does not
    /// have to clone the compiled regexes to get off the UI thread.
    actions: Arc<Vec<CompiledAction>>,
    options: Arc<HashMap<String, String>>,
    live: Vec<LiveButton>,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "flyclip_core=warn,flyclip_ext=warn".into()),
        )
        .with_target(false)
        .init();

    let actions = demo_actions()?;
    UI.with(|slot| -> anyhow::Result<()> {
        let bar = Bar::new()?;
        bar.on_activated(|index| {
            // Everything the action needs, lifted out of the UI-thread state
            // and into owned values, before anything blocking starts.
            let job = UI.with(|slot| {
                let borrow = slot.borrow();
                let ui = borrow.as_ref()?;
                let button = ui.live.get(index as usize)?;
                let action = ui.actions.get(button.action)?;
                println!("→ {} :: {}", action.title, button.text);
                if !action.stay_visible {
                    ui.bar.hide();
                }
                Some(Job {
                    actions: Arc::clone(&ui.actions),
                    options: Arc::clone(&ui.options),
                    index: button.action,
                    text: button.text.clone(),
                    full_text: button.full_text.clone(),
                })
            });
            if let Some(job) = job {
                run_action(job);
            }
        });

        *slot.borrow_mut() = Some(Ui {
            bar,
            actions: Arc::new(actions),
            options: Arc::new(HashMap::new()),
            live: Vec::new(),
        });
        Ok(())
    })?;

    println!("flyclip demo — select text anywhere. Ctrl+C to quit.\n");

    // Slint creates its native window lazily once the event loop is running.
    // Realize it from an event-loop callback, before the capture thread can
    // deliver a selection, while the user is not selecting anything.
    let realize_timer = slint::Timer::default();
    realize_timer.start(
        slint::TimerMode::SingleShot,
        Duration::from_millis(1),
        || {
            let result = UI.with(|slot| {
                slot.borrow_mut()
                    .as_mut()
                    .expect("UI initialized before event loop")
                    .bar
                    .realize()
            });
            if let Err(e) = result {
                eprintln!("could not realize action bar: {e}");
                let _ = slint::quit_event_loop();
                return;
            }
            if let Err(e) = std::thread::Builder::new()
                .name("flyclip-capture".into())
                .spawn(capture_loop)
            {
                eprintln!("could not start capture thread: {e}");
                let _ = slint::quit_event_loop();
            }
        },
    );

    slint::run_event_loop_until_quit()?;
    Ok(())
}

/// Owns the COM apartment and the blocking clipboard tier. Never the UI thread.
fn capture_loop() {
    let engine = Engine::new();
    let mut detector = GestureDetector::new(core_win::double_click_time_ms());

    let (_hook, events) = match MouseHook::start() {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("could not install the mouse hook: {e}");
            return;
        }
    };

    for raw in events {
        let message = match detector.on_event(raw) {
            Some(Event::Dismiss) => Some(Message::Dismiss),
            Some(Event::Trigger(trigger)) => {
                if !core_win::selection_allowed() {
                    continue;
                }
                engine
                    .capture(&trigger, false)
                    .map(|s| Message::Show(Box::new(s)))
            }
            None => None,
        };

        if let Some(message) = message {
            QUEUE.lock().unwrap().push(message);
            let _ = slint::invoke_from_event_loop(drain);
        }
    }
}

/// Runs on the UI thread, woken by the capture thread.
fn drain() {
    let messages = std::mem::take(&mut *QUEUE.lock().unwrap());
    UI.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(ui) = borrow.as_mut() else { return };
        for message in messages {
            match message {
                Message::Dismiss => ui.bar.hide(),
                Message::Show(selection) => show(ui, &selection),
            }
        }
    });
}

fn show(ui: &mut Ui, selection: &Selection) {
    let context = Context {
        options: &ui.options,
        ..Context::default()
    };

    let mut labels = Vec::new();
    ui.live.clear();
    for (index, action) in ui.actions.iter().enumerate() {
        if let Some(hit) = action
            .matcher
            .evaluate(&selection.text, &selection.process, &context)
        {
            labels.push(action.title.clone());
            ui.live.push(LiveButton {
                action: index,
                text: hit.matched,
                full_text: selection.text.clone(),
            });
        }
    }

    if labels.is_empty() {
        ui.bar.hide();
        return;
    }

    let preview: String = selection.text.chars().take(40).collect();
    println!(
        "{} · {:?} · {} chars: {preview}",
        selection.process,
        selection.method,
        selection.text.chars().count()
    );

    ui.bar.set_actions(&labels);
    let anchor = selection.anchor().unwrap_or(flyclip_core::Anchor {
        point: core_win::cursor_pos(),
        place: flyclip_core::Place::Below,
    });
    if let Err(e) = ui.bar.show_at(anchor) {
        eprintln!("could not show the bar: {e}");
    }
}

/// Build the demo's actions through the same model/runtime boundary used by
/// package extensions. This keeps the demo useful while the package loader is
/// still being integrated.
fn demo_actions() -> anyhow::Result<Vec<CompiledAction>> {
    let root = serde_json::json!({
        "name": "flyclip built-ins",
        "actions": [
            { "title": "复制", "command": "copy" },
            { "title": "搜索", "url": "https://www.bing.com/search?q={flyclip text}", "clean query": true },
            { "title": "打开链接", "url": "{flyclip text}", "requirements": ["url"] },
            { "title": "发邮件", "command": "mail", "requirements": ["email"] },
            // A transform plus an `after` step: together they replace what the
            // user selected. Neither half does anything useful alone.
            { "title": "大写", "command": "upper", "after": "paste-result" },
            { "title": "小写", "command": "lower", "after": "paste-result" }
        ]
    });
    let built = Extension::from_value(&root)?;
    for warning in &built.warnings {
        eprintln!("config warning: {warning}");
    }
    let compiled = compile_extension(&built.extension)?;
    for warning in &compiled.warnings {
        eprintln!("compile warning: {warning}");
    }
    Ok(compiled.actions)
}

/// Everything a click needs, owned, so the action can leave the UI thread.
struct Job {
    actions: Arc<Vec<CompiledAction>>,
    options: Arc<HashMap<String, String>>,
    index: usize,
    text: String,
    full_text: String,
}

/// Run an action on a worker thread.
///
/// Not on the event loop, and not optional: `restore pasteboard` sleeps, a
/// paste waits on the target app, and a script host will wait on a subprocess.
/// Blocking here would freeze the bar, and — if the target app were flyclip
/// itself — deadlock outright.
fn run_action(job: Job) {
    // The modifiers have to be read now, on the click, not inside the worker:
    // by the time the thread starts the user has let go.
    let modifiers = flyclip_exec::current_modifiers();

    let spawned = std::thread::Builder::new()
        .name("flyclip-action".into())
        .spawn(move || {
            let Some(action) = job.actions.get(job.index) else {
                return;
            };
            let invocation = flyclip_exec::Invocation {
                full_text: &job.full_text,
                matched: &job.text,
                options: &job.options,
                modifiers,
                // Assumed until the capture layer can report it; the cost of
                // being wrong is a `paste-result` that only copies.
                can_paste: true,
            };
            match flyclip_exec::run(action, &invocation) {
                Ok(flyclip_exec::Effect::None) => {}
                Ok(effect) => println!("(the UI would now: {effect:?})"),
                Err(e) => eprintln!("{}: {e}", action.title),
            }
        });
    if let Err(e) = spawned {
        eprintln!("could not start the action thread: {e}");
    }
}
