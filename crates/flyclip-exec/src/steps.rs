//! `before` and `after` steps.
//!
//! An action rarely stands alone. `before: copy` puts the selection where a
//! script can read it; `after: paste-result` puts the script's answer back
//! where the user was typing. PopClip's whole "replace what I selected" idiom
//! is these two strings, and nothing else.
//!
//! Only the steps that touch the clipboard or the keyboard run here. The four
//! that need a window — showing a result, showing a tick, making the bar
//! reappear — come back as an [`Effect`] for the UI thread to carry out, since
//! this code runs on a worker.

use std::thread::sleep;
use std::time::Duration;

use flyclip_core::capture::clipboard::{self, ClipboardBackup};
use flyclip_ext::keycombo::{Chord, Key, KeyStep, Modifiers};
use flyclip_ext::model::Step;

use crate::send;
use crate::{Effect, ExecError, Invocation};

/// How long a result stays readable in a result window, in characters.
/// PopClip's number; long enough to recognise, short enough not to be a
/// document viewer.
const PREVIEW_LIMIT: usize = 160;

/// How long to let the target app read the clipboard before taking it back.
///
/// `SendInput` returns as soon as the events are queued, not when the app has
/// handled them. Restoring immediately would hand the app the *old* clipboard
/// to paste. Erring long: the cost of waiting is a moment, the cost of being
/// early is pasting the wrong thing.
const PASTE_SETTLE: Duration = Duration::from_millis(150);

/// Ctrl+X / Ctrl+C / Ctrl+V, as the source app's own edit commands.
fn edit_chord(ch: char) -> KeyStep {
    KeyStep::Press(Chord {
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
        key: Key::Char(ch),
    })
}

fn press(ch: char) {
    send::play(&[edit_chord(ch)]);
}

/// Run a `before` step.
///
/// The model already rejects the steps that are not legal here, so anything
/// that arrives is one of the four clipboard commands.
pub fn before(step: Step) -> Result<(), ExecError> {
    match step {
        Step::Cut => press('x'),
        Step::Copy => press('c'),
        Step::Paste => press('v'),
        Step::PastePlain => paste_plain(),
        // Unreachable via a parsed config; treated as a no-op rather than an
        // error so a future step added to the model cannot break loading.
        other => tracing::warn!(?other, "step is not valid before an action"),
    }
    Ok(())
}

/// Run an `after` step.
///
/// `result` is what the action produced — the transform's output, or a script's
/// stdout. Steps that need it and do not have it are a config error the user
/// should see, not a silent no-op.
pub fn after(
    step: Step,
    result: Option<&str>,
    inv: &Invocation<'_>,
    restore_pasteboard: bool,
) -> Result<Effect, ExecError> {
    let need_result = |step: Step| -> Result<&str, ExecError> {
        result.ok_or(ExecError::NoResult { step })
    };

    Ok(match step {
        Step::Cut => {
            press('x');
            Effect::None
        }
        Step::Copy => {
            press('c');
            Effect::None
        }
        Step::Paste => {
            press('v');
            Effect::None
        }
        Step::PastePlain => {
            paste_plain();
            Effect::None
        }

        Step::CopyResult => {
            write(need_result(step)?)?;
            Effect::None
        }

        Step::PasteResult => {
            let text = need_result(step)?;
            // Documented fallback: with nowhere to paste, this degrades to
            // copy-result rather than throwing the result away.
            if !inv.can_paste {
                write(text)?;
                return Ok(Effect::None);
            }
            paste_text(text, restore_pasteboard)?;
            Effect::None
        }

        Step::ShowResult | Step::PreviewResult => {
            let text = need_result(step)?;
            write(text)?;
            Effect::ShowResult {
                text: truncate(text, PREVIEW_LIMIT),
                // Only a preview offers click-to-paste, and only where a paste
                // would land somewhere.
                pastable: step == Step::PreviewResult && inv.can_paste,
            }
        }

        Step::ShowStatus => Effect::ShowStatus { ok: true },

        Step::Appear => Effect::Reappear,

        // The Swap idiom: an action pastes something else, then puts what the
        // user had selected on the clipboard so they can paste it elsewhere.
        Step::CopySelection => {
            write(inv.full_text)?;
            Effect::None
        }
    })
}

/// Reduce the clipboard to plain text, then paste.
///
/// `write_text` sets only `CF_UNICODETEXT`, so re-writing what is already there
/// is exactly what "reduce to plain text" means: every rich format is dropped
/// on the way through.
fn paste_plain() {
    if let Some(text) = clipboard::read_text() {
        clipboard::write_text(&text);
    }
    press('v');
}

/// Put `text` on the clipboard and paste it, optionally giving the clipboard
/// back afterwards.
fn paste_text(text: &str, restore_pasteboard: bool) -> Result<(), ExecError> {
    if !restore_pasteboard {
        write(text)?;
        press('v');
        return Ok(());
    }

    // Read-only; `write` below is what clears the clipboard before putting the
    // result on it.
    let backup = ClipboardBackup::snapshot();
    write(text)?;
    press('v');
    sleep(PASTE_SETTLE);
    if let Some(backup) = backup {
        // Only take the clipboard back if it still holds what we just pasted.
        backup.restore(Some(text));
    } else {
        tracing::warn!("could not snapshot the clipboard; leaving the result on it");
    }
    Ok(())
}

fn write(text: &str) -> Result<(), ExecError> {
    if clipboard::write_text(text) {
        Ok(())
    } else {
        Err(ExecError::ClipboardWrite)
    }
}

/// Cut to a character count, with an ellipsis when anything was lost.
///
/// Characters, not bytes: the limit exists so the result window stays a
/// readable size, and truncating mid-codepoint would panic anyway.
fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_returned_whole() {
        assert_eq!(truncate("abc", 5), "abc");
        assert_eq!(truncate("abcde", 5), "abcde");
    }

    #[test]
    fn long_text_is_marked_as_cut() {
        assert_eq!(truncate("abcdef", 5), "abcde…");
    }

    /// Byte-wise truncation would split these and panic.
    #[test]
    fn truncation_counts_characters() {
        assert_eq!(truncate("中文中文中", 3), "中文中…");
    }
}
