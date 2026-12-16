//! Extension action execution on dedicated background worker thread.

use flyclip_ext::requirement::Context;

use super::types::Job;

/// The action thread's body, split out so the borrow on the frame ends before
/// it starts.
pub fn run_job(job: Job, modifiers: flyclip_ext::keycombo::Modifiers) {
    let Some(action) = job.actions.get(job.index).map(|offer| &offer.action) else {
        return;
    };

    // A deferred selection's text is read here and nowhere else. This is the
    // thread to do it on: it belongs to nothing, and the wait — which can be a
    // second when another program is sitting on the clipboard — falls after
    // the click rather than before the bar.
    let (full_text, matched) = match &job.deferred {
        None => (job.full_text.clone(), job.text.clone()),
        Some(process) => {
            let started = std::time::Instant::now();
            let Some(text) = flyclip_core::fetch_deferred_text_with_shortcut(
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
                options: &job.options,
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
        options = ?job.options,
        "executing action with payload"
    );

    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }

    let invocation = flyclip_exec::Invocation {
        full_text: &full_text,
        matched: &matched,
        options: &job.options,
        modifiers,
        can_paste: job.can_paste,
        // The process the selection came from, for scripts that branch on the
        // source app.
        process: &job.process,
        copy_shortcut: job.policy.copy_shortcut,
        paste_shortcut: job.policy.paste_shortcut,
        paste_settle_ms: job.policy.paste_settle_ms,
    };
    match flyclip_exec::run(action, &invocation) {
        Ok(flyclip_exec::Effect::None) => {
            tracing::info!(action = %action.title, "action completed successfully");
        }
        Ok(effect) => tracing::info!(action = %action.title, ?effect, "action returned effect"),
        Err(e) => tracing::error!(action = %action.title, error = %e, "action execution failed"),
    }
}
