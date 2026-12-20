//! Extension action execution on dedicated background worker thread.

use mioclip_core::manifest::ProcessActionPolicy;
use mioclip_ext::keycombo::Modifiers;
use mioclip_ext::model::Step;
use mioclip_ext::requirement::Context;
use mioclip_ext::runtime::{CompiledAction, CompiledKind};

use super::types::Job;

fn direct_keystroke_step(action: &CompiledAction, policy: &ProcessActionPolicy) -> Option<Step> {
    if action.before.is_some() || action.after.is_some() {
        return None;
    }
    let CompiledKind::Builtin { command } = &action.kind else {
        return None;
    };
    let cmd = command.trim();
    if cmd.eq_ignore_ascii_case("copy") {
        (!matches!(
            policy.copy_shortcut,
            mioclip_core::manifest::CopyShortcut::None
                | mioclip_core::manifest::CopyShortcut::Unknown
        ))
        .then_some(Step::Copy)
    } else if cmd.eq_ignore_ascii_case("cut") {
        Some(Step::Cut)
    } else if cmd.eq_ignore_ascii_case("paste") {
        Some(Step::Paste)
    } else {
        None
    }
}

/// Returns `true` when invoking `action` in a deferred selection only needs to
/// forward a foreground edit shortcut (`Copy` / `Cut` / `Paste`) without waiting
/// to read clipboard bytes back into MioClip.
pub fn is_direct_keystroke_builtin(action: &CompiledAction, policy: &ProcessActionPolicy) -> bool {
    direct_keystroke_step(action, policy).is_some()
}

/// UI-visible outcome produced by executing an extension action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionFeedback {
    Result {
        text: String,
        pastable: bool,
    },
    Menu {
        extension_id: String,
        items: Vec<mioclip_exec::MenuItem>,
    },
    Error {
        message: String,
    },
}

/// The action thread's body, split out so the borrow on the frame ends before
/// it starts.
pub fn run_job(job: Job, modifiers: Modifiers) {
    run_job_with_callbacks(job, modifiers, |_| {}, |_| {});
}

/// Executes `job` and notifies `on_ready(ok)` once any deferred selection fetch
/// and matcher evaluation have completed (`ok == false` if nothing matched or was
/// captured).
pub fn run_job_with_ready<F>(job: Job, modifiers: Modifiers, on_ready: F)
where
    F: FnOnce(bool),
{
    run_job_with_callbacks(job, modifiers, on_ready, |_| {});
}

/// Executes `job` with both deferred-readiness and UI feedback (`ShowResult` / error) callbacks.
pub fn run_job_with_callbacks<R, E>(job: Job, modifiers: Modifiers, on_ready: R, on_feedback: E)
where
    R: FnOnce(bool),
    E: FnOnce(ActionFeedback),
{
    let mut on_ready = Some(on_ready);
    let mut notify_ready = |ok: bool| {
        if let Some(cb) = on_ready.take() {
            cb(ok);
        }
    };

    let Some(offer) = job.active_offer() else {
        notify_ready(false);
        return;
    };
    let action = &offer.action;
    let effective_options: &std::collections::HashMap<String, String> = if !offer.options.is_empty()
    {
        &offer.options
    } else {
        &job.options
    };

    if job.deferred.is_some()
        && let Some(step) = direct_keystroke_step(action, &job.policy)
    {
        notify_ready(true);
        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
            let _ = AllowSetForegroundWindow(ASFW_ANY);
        }
        let invocation = mioclip_exec::Invocation {
            full_text: "",
            matched: "",
            options: effective_options,
            boolean_options: Some(&offer.boolean_options),
            number_options: Some(&offer.number_options),
            item: offer.item.as_deref(),
            modifiers,
            can_paste: job.can_paste,
            process: &job.process,
            copy_shortcut: job.policy.copy_shortcut,
            paste_shortcut: job.policy.paste_shortcut,
            paste_settle_ms: job.policy.paste_settle_ms,
        };
        match mioclip_exec::steps::before(step, &invocation) {
            Ok(()) => {
                tracing::info!(action = %action.title, ?step, "direct deferred keystroke completed")
            }
            Err(e) => {
                tracing::error!(action = %action.title, error = %e, "direct deferred keystroke failed")
            }
        }
        return;
    }

    // A deferred selection's text is read here and nowhere else. This is the
    // thread to do it on: it belongs to nothing, and the wait — which can be a
    // second when another program is sitting on the clipboard — falls after
    // the click rather than before the bar.
    let (full_text, matched) = match &job.deferred {
        None => (job.full_text.clone(), job.text.clone()),
        Some(process) => {
            let started = std::time::Instant::now();
            let Some(text) = mioclip_core::fetch_deferred_text_with_shortcut(
                job.policy.staged_write_ms,
                job.policy.copy_shortcut,
            ) else {
                tracing::warn!("{}: could not read the selection", action.title);
                notify_ready(false);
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
                can_paste: job.can_paste,
                can_cut: job.can_cut,
                options: effective_options,
                ..Context::default()
            };
            match action.matcher.evaluate(&text, process, &context) {
                Some(hit) => (text, hit.matched),
                None => {
                    tracing::info!("{}: does not apply to this selection", action.title);
                    notify_ready(false);
                    return;
                }
            }
        }
    };

    notify_ready(true);

    tracing::debug!(
        action = %action.title,
        matched = %matched,
        full_text = %full_text,
        options = ?effective_options,
        "executing action with payload"
    );

    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }

    let invocation = mioclip_exec::Invocation {
        full_text: &full_text,
        matched: &matched,
        options: effective_options,
        boolean_options: Some(&offer.boolean_options),
        number_options: Some(&offer.number_options),
        item: offer.item.as_deref(),
        modifiers,
        can_paste: job.can_paste,
        // The process the selection came from, for scripts that branch on the
        // source app.
        process: &job.process,
        copy_shortcut: job.policy.copy_shortcut,
        paste_shortcut: job.policy.paste_shortcut,
        paste_settle_ms: job.policy.paste_settle_ms,
    };
    match mioclip_exec::run(action, &invocation) {
        Ok(mioclip_exec::Effect::None) => {
            tracing::info!(action = %action.title, "action completed successfully");
        }
        Ok(mioclip_exec::Effect::ShowResult { text, pastable }) => {
            tracing::info!(
                action = %action.title,
                chars = text.chars().count(),
                pastable,
                "action produced UI result"
            );
            on_feedback(ActionFeedback::Result { text, pastable });
        }
        Ok(mioclip_exec::Effect::ShowMenu { items }) => {
            tracing::info!(
                action = %action.title,
                count = items.len(),
                "action produced dynamic submenu"
            );
            on_feedback(ActionFeedback::Menu {
                extension_id: offer.extension_id.clone(),
                items,
            });
        }
        Ok(effect) => tracing::info!(action = %action.title, ?effect, "action returned effect"),
        Err(e) => {
            tracing::error!(action = %action.title, error = %e, "action execution failed");
            on_feedback(ActionFeedback::Error {
                message: e.to_string(),
            });
        }
    }
}

/// Runs a single item clicked from a dynamic `mioclip.showMenu(...)` submenu.
pub fn run_menu_item_with_callbacks<E>(
    item: &mioclip_exec::MenuItem,
    can_paste: bool,
    process: &str,
    policy: ProcessActionPolicy,
    modifiers: Modifiers,
    on_feedback: E,
) where
    E: FnOnce(ActionFeedback),
{
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }

    let empty_opts = std::collections::HashMap::new();
    let inv = mioclip_exec::Invocation {
        full_text: &item.value,
        matched: &item.value,
        options: &empty_opts,
        boolean_options: None,
        number_options: None,
        item: None,
        modifiers,
        can_paste,
        process,
        copy_shortcut: policy.copy_shortcut,
        paste_shortcut: policy.paste_shortcut,
        paste_settle_ms: policy.paste_settle_ms,
    };
    match mioclip_exec::run_menu_item(item, &inv) {
        Ok(mioclip_exec::Effect::ShowResult { text, pastable }) => {
            on_feedback(ActionFeedback::Result { text, pastable });
        }
        Ok(_) => {}
        Err(e) => {
            tracing::error!(title = %item.title, error = %e, "menu item execution failed");
            on_feedback(ActionFeedback::Error {
                message: e.to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use mioclip_core::manifest::{CopyShortcut, ProcessActionPolicy};
    use mioclip_ext::matching::Matcher;

    use super::*;

    fn builtin_action(cmd: &str, before: Option<Step>, after: Option<Step>) -> CompiledAction {
        CompiledAction {
            title: cmd.to_owned(),
            identifier: None,
            icon: None,
            matcher: Matcher::default(),
            kind: CompiledKind::Builtin {
                command: cmd.to_owned(),
            },
            before,
            after,
            stay_visible: false,
            restore_pasteboard: false,
            from_option: None,
            icon_field: None,
            title_field: None,
            base: None,
        }
    }

    #[test]
    fn direct_keystroke_builtin_matches_copy_cut_paste_only() {
        let default_policy = ProcessActionPolicy::default();
        assert!(is_direct_keystroke_builtin(
            &builtin_action("copy", None, None),
            &default_policy
        ));
        assert!(is_direct_keystroke_builtin(
            &builtin_action("Cut", None, None),
            &default_policy
        ));
        assert!(is_direct_keystroke_builtin(
            &builtin_action("paste", None, None),
            &default_policy
        ));
        assert!(!is_direct_keystroke_builtin(
            &builtin_action("upper", None, None),
            &default_policy
        ));
        assert!(!is_direct_keystroke_builtin(
            &builtin_action("copy", Some(Step::Copy), None),
            &default_policy
        ));

        let no_copy = ProcessActionPolicy {
            copy_shortcut: CopyShortcut::None,
            ..Default::default()
        };
        assert!(!is_direct_keystroke_builtin(
            &builtin_action("copy", None, None),
            &no_copy
        ));
        assert!(is_direct_keystroke_builtin(
            &builtin_action("paste", None, None),
            &no_copy
        ));
    }
}
