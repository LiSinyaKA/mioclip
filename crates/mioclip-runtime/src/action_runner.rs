//! Extension action execution on dedicated background worker thread.

use mioclip_ext::requirement::Context;

use super::types::Job;

/// The action thread's body, split out so the borrow on the frame ends before
/// it starts.
pub fn run_job(job: Job, modifiers: mioclip_ext::keycombo::Modifiers) {
    let Some(offer) = job.actions.get(job.index) else {
        return;
    };
    let action = &offer.action;
    let effective_options: &std::collections::HashMap<String, String> = if !offer.options.is_empty()
    {
        &offer.options
    } else {
        &job.options
    };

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
                    return;
                }
            }
        }
    };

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
        Ok(effect) => tracing::info!(action = %action.title, ?effect, "action returned effect"),
        Err(e) => tracing::error!(action = %action.title, error = %e, "action execution failed"),
    }
}
