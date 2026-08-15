//! Clipboard fallback — the last resort when no accessibility API yields text.
//!
//! Ported from selection-hook's `GetTextViaClipboard`, `SendCopyKey`,
//! `ShouldProcessViaClipboard`, `ShouldKeyInterruptViaClipboard`
//! (`src/windows/selection_hook.cc`) and `src/windows/lib/clipboard.cc`,
//! MIT, (c) 2025 0xfullex. See the NOTICE file at the repository root.
//!
//! # This blocks
//!
//! Worst case is roughly a second: half of it polling for the target app to
//! respond, the rest waiting for the clipboard lock itself when something else
//! is holding it. It must never run on
//! a UI thread: synthesising Ctrl+C and then waiting for the target app to
//! respond, while that app is waiting on the same thread, is a deadlock. Cherry
//! Studio ships exactly that bug in its Electron main process.
//!
//! # This is destructive
//!
//! It makes the foreground app copy over the user's clipboard, then puts the
//! original back. Every early return after the app has copied has to restore,
//! which is why the flow below looks repetitive.
//!
//! It deliberately does **not** clear the clipboard first, though the code this
//! was ported from does. Clearing fires `WM_CLIPBOARDUPDATE`, which wakes every
//! clipboard manager on the desktop into grabbing the clipboard lock -- so the
//! act of clearing is itself what makes putting it back fail. Worse, if the app
//! then declines to copy, the user has lost their clipboard in exchange for
//! nothing at all. Nothing needed the clearing: a copy is detected by the
//! sequence number moving, which happens on any write regardless.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, LPARAM, WPARAM};
use windows::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
use windows::Win32::Graphics::Gdi::{
    DeleteEnhMetaFile, GetEnhMetaFileBits, HENHMETAFILE, SetEnhMetaFileBits,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, CountClipboardFormats, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardOwner, GetClipboardSequenceNumber, GetOpenClipboardWindow, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DSPBITMAP, CF_DSPENHMETAFILE, CF_DSPMETAFILEPICT, CF_DSPTEXT,
    CF_ENHMETAFILE, CF_GDIOBJFIRST, CF_GDIOBJLAST, CF_LOCALE, CF_METAFILEPICT, CF_OEMTEXT,
    CF_OWNERDISPLAY, CF_PALETTE, CF_PRIVATEFIRST, CF_PRIVATELAST, CF_TEXT, CF_UNICODETEXT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VK_CONTROL, VK_INSERT, VK_MENU, VK_RCONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_ARROW, IDC_HAND, IDC_IBEAM, LoadCursorW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    WM_RENDERFORMAT,
};

use uiautomation::controls::ControlType;

use crate::hook::gesture::Trigger;

/// Polling granularity while waiting for the target app to fill the clipboard,
/// once the dense phase below is over.
const POLL_INTERVAL_MS: u64 = 2;
/// How long to wait for the app to act on the copy key.
///
/// Ctrl+Insert gets the shorter budget: it is tried first, and failing it costs
/// only a second attempt with Ctrl+C. Ctrl+C is the one that has to work.
const CTRL_INSERT_BUDGET: std::time::Duration = std::time::Duration::from_millis(100);
const CTRL_C_BUDGET: std::time::Duration = std::time::Duration::from_millis(200);
/// How long to spin rather than sleep while waiting for that response.
///
/// Noticing the app's write late is not a harmless few milliseconds. The
/// instant it closes the clipboard, every clipboard manager on the desktop has
/// been woken by the same change and is reaching for the lock — and whoever
/// gets there first decides what the wait costs everybody. Reaching it first
/// means an app that renders its text on demand renders with no lock held, in
/// no time at all; reaching it second can mean waiting out the winner's own
/// timeout, measured here at ~990 ms.
///
/// `sleep` cannot be trusted below the system timer granularity — ask for 2 ms
/// and Windows may give 4 — so a sleeping poll shows up to that race five to
/// ten milliseconds late, which is enough to lose it. Spinning costs one core
/// for the handful of milliseconds an app takes to answer a copy key.
const RESPONSE_SPIN: std::time::Duration = std::time::Duration::from_millis(30);
/// Settling time after the sequence number moves, before reading.
///
/// Only for apps that write the clipboard in stages; there is no general one.
/// See the note at the call site.
///
/// Acrobat publishes plain text first and then overwrites it with RTF; reading
/// at the first change gets a torn result.
const STAGED_WRITE_SETTLE_MS: u64 = 135;
/// User-intent poll: up to 5 rounds of 40 ms.
const INTENT_POLL_ROUNDS: u32 = 5;
const INTENT_POLL_INTERVAL_MS: u64 = 40;
/// How many times to ask for the clipboard before giving up.
///
/// `OpenClipboard` fails immediately when another process holds the lock rather
/// than waiting for it, and holders are common: the app we just told to copy is
/// still writing, or a clipboard manager woke up to read what it wrote. One
/// attempt is not enough — and the cost of losing is the user's clipboard, so
/// the budget is generous.
const OPEN_ATTEMPTS: u32 = 60;
/// Base gap between attempts, in milliseconds.
///
/// Short and jittered, both on purpose. A clipboard manager that polls on its
/// own timer can stay in lockstep with a fixed retry interval, so the two never
/// overlap and the wait looks like a solid block of contention when it is
/// really just two alarm clocks ringing in phase. Varying the gap breaks that;
/// sampling densely catches whatever gaps do exist.
const OPEN_RETRY_MS: u64 = 2;
/// Attempts made without sleeping at all before the sleeping starts.
///
/// `thread::sleep` cannot be trusted below the system timer granularity: ask
/// for 2 ms on Windows and you may well wait 15. Asking for a millisecond in a
/// loop therefore does not sample densely — it samples *sparsely* while
/// claiming otherwise, and the elapsed time this module reports would be
/// dominated by the sleeps rather than by the holder. Yielding instead costs
/// microseconds, so the first stretch of attempts genuinely is dense: a holder
/// that lets go within a few milliseconds is caught immediately.
const OPEN_SPIN_ATTEMPTS: u32 = 40;
/// A restore that failed inline gets handed to a background thread with a much
/// larger budget. It is not on the path to showing the bar, so it can afford to
/// wait out a clipboard manager that holds the lock for seconds at a time.
///
/// Each round samples the lock densely rather than once: a manager that polls
/// the clipboard every few milliseconds is unlocked most of the time, and a
/// single attempt per round can miss every open window by pure aliasing.
const RESTORE_ROUNDS: u32 = 40;
const RESTORE_ROUND_ATTEMPTS: u32 = 25;
const RESTORE_INTERVAL_MS: u64 = 50;
/// Budget for the one acquisition that both reads the result and gives the
/// clipboard back. Much larger than a plain open, for two reasons: failing it
/// costs the whole capture, and it is measured against a real desktop where a
/// clipboard manager took ~1.3 s to let go after every change. Under that, the
/// choice is a late bar or no bar at all.
///
/// Costs only this thread. Nothing on the UI side is waiting, and the hook's
/// queue holds discrete button events — not motion — so a second and a half of
/// backlog is a handful of entries in a 512-slot channel.
const TAKE_RESULT_ATTEMPTS: u32 = 900;
/// After this many clipboards we could not give back, stop provoking copies.
///
/// Some desktops have a program on them that holds the clipboard so persistently
/// that this tier cannot be run safely at all. Coverage is worth less than the
/// user's clipboard, so flyclip stands down and says so rather than continuing
/// to take things it cannot put back.
const MAX_LOST_RESTORES: u32 = 2;

/// Consecutive restores that never completed. Process-wide, because it is a
/// property of the desktop rather than of any one capture.
static LOST_RESTORES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The clipboard sequence number our own last write produced.
///
/// Putting the user's clipboard back is itself a clipboard change, and the very
/// next capture would otherwise read that as "the user copied something" and
/// hand back their *old* clipboard instead of the new selection. Observed in
/// the wild: a selection of four characters reported as seventy-five.
static OUR_SEQUENCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Record that the clipboard now holds something we put there.
fn mark_ours() {
    OUR_SEQUENCE.store(sequence_number(), std::sync::atomic::Ordering::Release);
}

/// Whether the clipboard has changed since the trigger by any hand but ours.
fn changed_by_someone_else(since: u32) -> bool {
    let now = sequence_number();
    now != since && now != OUR_SEQUENCE.load(std::sync::atomic::Ordering::Acquire)
}

/// Whether this tier has stood down after losing too many clipboards.
pub fn stood_down() -> bool {
    LOST_RESTORES.load(std::sync::atomic::Ordering::Relaxed) >= MAX_LOST_RESTORES
}

const VK_C: i32 = b'C' as i32;
const VK_X: i32 = b'X' as i32;
const VK_V: i32 = b'V' as i32;

/// Apps where the cursor-shape gate is bypassed.
///
/// PDF and office viewers draw their own cursors, so the shape never matches
/// the system I-beam even directly over selectable text.
const DEFAULT_CURSOR_DETECT_EXEMPT: &[&str] = &["acrobat.exe", "wps.exe", "cajviewer.exe"];

/// Apps that write the clipboard in more than one stage.
const DEFAULT_STAGED_WRITE: &[&str] = &[
    "acrobat.exe",
    "wps.exe",
    "cajviewer.exe",
    "foxitphantom.exe",
];

/// Which key combination to synthesise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyKey {
    /// Tried first: fewer apps bind it to something else, so it is less likely
    /// to trigger an unrelated command.
    CtrlInsert,
    CtrlC,
}

pub struct ClipboardTier {
    cursor_detect_exempt: Vec<String>,
    staged_write: Vec<String>,
}

impl Default for ClipboardTier {
    fn default() -> Self {
        Self {
            cursor_detect_exempt: DEFAULT_CURSOR_DETECT_EXEMPT
                .iter()
                .map(|s| s.to_string())
                .collect(),
            staged_write: DEFAULT_STAGED_WRITE.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl ClipboardTier {
    /// Whether it is worth disturbing the clipboard at all.
    ///
    /// The gate is the cursor shape at press and release. An I-beam at either
    /// end means the user was over text. An arrow or hand is ambiguous — it
    /// happens over Chromium content too — so the focused control type breaks
    /// the tie. Anything else was not a text selection.
    ///
    /// `control_type` is the focused element's type as observed during the UIA
    /// attempt; pass `None` if that never ran.
    pub fn should_attempt(
        &self,
        trigger: &Trigger,
        process: &str,
        control_type: Option<ControlType>,
        triggered_by_user: bool,
    ) -> bool {
        // Something on this desktop holds the clipboard open and we have
        // already failed to give it back more than once. Refusing costs
        // coverage; continuing costs the user their clipboard.
        if stood_down() {
            return false;
        }

        // A hotkey-driven capture has no gesture behind it, so there is no
        // cursor shape to reason about. Trust the user's explicit request.
        if triggered_by_user {
            return true;
        }

        let ibeam = load_cursor(IDC_IBEAM);
        let arrow = load_cursor(IDC_ARROW);
        let hand = load_cursor(IDC_HAND);

        if trigger.down_cursor == ibeam || trigger.up_cursor == ibeam {
            return true;
        }

        if trigger.up_cursor != arrow && trigger.up_cursor != hand {
            return in_list(process, &self.cursor_detect_exempt);
        }

        // Arrow or hand. Chromium reports these over ordinary page text, so
        // allow the control types it uses: Group is Chrome DevTools, Document
        // and Text are ordinary pages.
        matches!(
            control_type,
            Some(ControlType::Group | ControlType::Document | ControlType::Text)
        )
    }

    /// Make the foreground app copy its selection, and read it back.
    ///
    /// Returns `None` whenever anything looks off — a held modifier, an
    /// unresponsive app, an empty result. The clipboard is restored on every
    /// path that got as far as clearing it.
    pub fn capture(&self, trigger: &Trigger, process: &str, triggered_by_user: bool) -> Option<String> {
        let started = std::time::Instant::now();
        if !triggered_by_user {
            match self.wait_for_user_idle(trigger) {
                IdleCheck::Proceed => {}
                IdleCheck::Abort => return None,
                // The user copied during the gesture. What they chose beats
                // anything we would synthesise, and taking it means never
                // touching their clipboard at all.
                IdleCheck::UseExisting(text) => return Some(text),
            }
        }

        let idle_ms = started.elapsed().as_millis() as u64;
        self.provoke_and_read(process, idle_ms)
    }

    /// Provoke a copy and read it, with no gesture to reason about.
    ///
    /// For the deferred path: the bar is already on screen and the user has
    /// clicked one of its buttons, so their intent is not in question and the
    /// guards that exist to infer it have nothing left to decide. This is also
    /// the only moment the clipboard gets disturbed at all — a selection nobody
    /// acts on never reaches here.
    pub fn fetch_on_demand(&self, process: &str) -> Option<String> {
        self.provoke_and_read(process, 0)
    }

    fn provoke_and_read(&self, process: &str, idle_ms: u64) -> Option<String> {
        let started = std::time::Instant::now();

        // Deliberately not the MFC `WM_COMMAND`/`ID_EDIT_COPY` route, which
        // reads cleaner but crashes JetBrains IDEs.
        let snapshot_started = std::time::Instant::now();
        let backup = ClipboardBackup::snapshot()?;
        let snapshot_ms = snapshot_started.elapsed().as_millis() as u64;
        let staged = in_list(process, &self.staged_write);

        // Staged-write apps skip Ctrl+Insert: their multi-stage writes make the
        // short poll budget unreliable, and a false negative costs a round trip.
        let result = if !staged
            && let Some(text) = self.try_copy(CopyKey::CtrlInsert, &backup, false)
        {
            Some(text)
        } else {
            self.try_copy(CopyKey::CtrlC, &backup, staged)
        };

        // The whole point of this breakdown: when the tier is slow, say which
        // part of it was slow. Guessing at that has cost more time than any
        // other question in this module.
        tracing::debug!(
            total_ms = started.elapsed().as_millis() as u64,
            idle_ms,
            snapshot_ms,
            got_text = result.is_some(),
            "clipboard tier finished"
        );
        result
    }

    /// Poll until the user is demonstrably not mid-copy/cut/paste themselves.
    fn wait_for_user_idle(&self, trigger: &Trigger) -> IdleCheck {
        let (mut saw_ctrl, mut saw_cxv) = (false, false);
        let mut released = false;

        for _ in 0..INTENT_POLL_ROUNDS {
            if changed_by_someone_else(trigger.clipboard_sequence) {
                return match read_text() {
                    Some(text) if !text.is_empty() => IdleCheck::UseExisting(text),
                    _ => IdleCheck::Abort,
                };
            }

            let ctrl = key_down(VK_CONTROL.0 as i32);
            let cxv = key_down(VK_C) || key_down(VK_X) || key_down(VK_V);
            if !ctrl && !cxv {
                released = true;
                break;
            }

            // Accumulated across rounds rather than tested per round: the two
            // keys of a chord are rarely down in the same 40 ms sample.
            saw_ctrl |= ctrl;
            saw_cxv |= cxv;
            sleep_ms(INTENT_POLL_INTERVAL_MS);
        }

        // Ran out of rounds with keys still held.
        if !released {
            return IdleCheck::Abort;
        }
        // Keys were released, but a copy/cut/paste chord went by on the way.
        if saw_ctrl && saw_cxv {
            return IdleCheck::Abort;
        }
        IdleCheck::Proceed
    }

    fn try_copy(&self, key: CopyKey, backup: &ClipboardBackup, staged: bool) -> Option<String> {
        let is_last_attempt = key == CopyKey::CtrlC;

        // Re-checked before every synthesis, not just once up front: the user
        // can reach for Ctrl at any point during the half-second this takes.
        // Nothing has been written yet, so there is nothing to put back.
        if key_down(VK_CONTROL.0 as i32) {
            return None;
        }

        let before = sequence_number();
        let sent_at = std::time::Instant::now();
        send_copy_key(key);

        let polls = match key {
            CopyKey::CtrlInsert => CTRL_INSERT_BUDGET,
            CopyKey::CtrlC => CTRL_C_BUDGET,
        };
        let mut changed = false;
        while sent_at.elapsed() < polls {
            if sequence_number() != before {
                changed = true;
                break;
            }
            // Dense at first, then sparse. See `RESPONSE_SPIN`: the first few
            // milliseconds are the ones worth paying for.
            if sent_at.elapsed() < RESPONSE_SPIN {
                std::thread::yield_now();
            } else {
                sleep_ms(POLL_INTERVAL_MS);
            }
        }

        if !changed {
            // The most common reason for a well-behaved app to yield nothing:
            // it simply did not act on the key. Logged because from the outside
            // it is indistinguishable from "nothing was selected".
            tracing::debug!(?key, "the app did not write the clipboard");
            // No restore: the clipboard was never cleared and the app wrote
            // nothing, so it still holds exactly what the user put there. This
            // is the path that used to lose people's clipboards.
            return None;
        }

        tracing::debug!(
            ?key,
            responded_ms = sent_at.elapsed().as_millis() as u64,
            "the app wrote the clipboard"
        );

        if staged {
            sleep_ms(STAGED_WRITE_SETTLE_MS);
        }

        // No blanket settling delay here, deliberately.
        //
        // Waiting for the app to "finish writing" is something the read already
        // does by itself: the clipboard stays locked until the writer closes
        // it, so a read that succeeds is by construction reading a finished
        // write. Sleeping first buys nothing — and costs the race.
        //
        // The instant the writer closes is contended. Every clipboard manager
        // on the desktop has just been woken by the same change and is reaching
        // for the same lock, and whoever gets there first is the one that makes
        // a delayed-rendering app render. If they do that the old way, holding
        // the lock across the render, everyone behind them waits out the app's
        // internal timeout — a measured ~970 ms. Ten milliseconds of politeness
        // here is enough to lose that race. Apps that genuinely write in more
        // than one session are the real exception, and they are handled above
        // by name.

        // Only on the Ctrl+C path, matching the original. Once Ctrl+Insert has
        // produced content there is nothing to gain by discarding it.
        if is_last_attempt && key_down(VK_CONTROL.0 as i32) {
            // No text was read, so there is nothing to check the clipboard
            // against; restore unconditionally.
            backup.restore(None);
            return None;
        }

        backup
            .read_result_and_restore()
            .filter(|t| !t.is_empty())
    }
}

/// Outcome of the pre-copy user-intent check.
enum IdleCheck {
    Proceed,
    /// The user's own clipboard content, already good enough to return.
    UseExisting(String),
    Abort,
}

/// Synthesise the copy shortcut.
///
/// Releases any held Alt or Shift first: leaving them down turns Ctrl+C into
/// Ctrl+Alt+C or Ctrl+Shift+C, which many apps bind to something else entirely.
/// Uses the *right* Ctrl, so an app watching for left-Ctrl chords sees nothing
/// unusual.
fn send_copy_key(key: CopyKey) {
    let ctrl_held = key_down(VK_CONTROL.0 as i32);

    // The user is already copying. Anything we send would fight them.
    if ctrl_held && key_down(VK_C) {
        return;
    }

    let vk = match key {
        CopyKey::CtrlInsert => VK_INSERT.0,
        CopyKey::CtrlC => VK_C as u16,
    };

    let mut inputs: Vec<INPUT> = Vec::with_capacity(6);
    if key_down(VK_MENU.0 as i32) {
        inputs.push(key_input(VK_MENU.0, true));
    }
    if key_down(VK_SHIFT.0 as i32) {
        inputs.push(key_input(VK_SHIFT.0, true));
    }
    if !ctrl_held {
        inputs.push(key_input(VK_RCONTROL.0, false));
    }
    inputs.push(key_input(vk, false));
    inputs.push(key_input(vk, true));
    if !ctrl_held {
        inputs.push(key_input(VK_RCONTROL.0, true));
    }

    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

//=============================================================================
// Clipboard primitives
//=============================================================================

/// Holds the clipboard open for as long as it lives.
///
/// The clipboard is a global lock; leaving it open blocks every other app on
/// the desktop, so this exists to make the close unmissable.
struct ClipboardSession;

impl ClipboardSession {
    /// Take the clipboard, waiting for whoever has it.
    ///
    /// The retry is the whole point. Without it a single unlucky moment — the
    /// app we just told to copy still holding its own write open, or a
    /// clipboard manager reading what it wrote — makes a restore fail, and a
    /// failed restore leaves the user with an *empty* clipboard, because
    /// [`ClipboardBackup::capture`] emptied it on the way in. That is the one
    /// outcome this module exists to prevent.
    fn open() -> Option<Self> {
        Self::open_with(OPEN_ATTEMPTS)
    }

    fn open_with(attempts: u32) -> Option<Self> {
        let started = std::time::Instant::now();
        // Sampled on the first failure, while whoever it is still has it. Asking
        // afterwards is useless — by then the holder is us.
        let mut blocked_by: Option<String> = None;

        for attempt in 0..attempts {
            // SAFETY: opens the clipboard for this thread; the RAII guard below
            // is what closes it.
            if unsafe { OpenClipboard(None) }.is_ok() {
                if let Some(holder) = &blocked_by {
                    tracing::debug!(
                        attempt,
                        waited_ms = started.elapsed().as_millis() as u64,
                        %holder,
                        "clipboard was busy, got it on a retry"
                    );
                }
                return Some(Self);
            }
            if blocked_by.is_none() {
                blocked_by = Some(holder_name());
            }
            if attempt < OPEN_SPIN_ATTEMPTS {
                // Hands the rest of this timeslice to whoever holds it, which
                // is exactly who we are waiting for.
                std::thread::yield_now();
            } else {
                // Jitter: 1, 2 or 3 ms, cycling. Enough to drift out of phase
                // with anything polling on a fixed timer of its own.
                sleep_ms(OPEN_RETRY_MS + (attempt as u64 % 3) - 1);
            }
        }
        tracing::debug!(
            waited_ms = started.elapsed().as_millis() as u64,
            holder = %blocked_by.unwrap_or_else(holder_name),
            "gave up waiting for the clipboard"
        );
        None
    }
}

/// The window currently holding the clipboard open, if any.
///
/// A bare handle, because this is cheap enough to ask on every failed attempt
/// whereas resolving the process behind it is not. `None` covers both "nobody
/// has it" and "whoever has it opened the clipboard with a null window", which
/// is legal and which this module itself does.
pub(crate) fn holder_window() -> Option<windows::Win32::Foundation::HWND> {
    // SAFETY: returns the window holding the clipboard, or null.
    match unsafe { GetOpenClipboardWindow() } {
        Ok(hwnd) if !hwnd.is_invalid() => Some(hwnd),
        _ => None,
    }
}

/// Who currently owns the clipboard, for diagnostics.
///
/// Worth the extra call: "the clipboard is busy" is not actionable, whereas
/// naming the program holding it points straight at the culprit — usually a
/// clipboard manager the user forgot was running.
pub(crate) fn holder_name() -> String {
    match holder_window() {
        Some(hwnd) => {
            crate::win::process_name(hwnd).unwrap_or_else(|| format!("hwnd {:?}", hwnd.0))
        }
        None => "unknown".into(),
    }
}

/// Whether the advice below has already been given this session.
static WARNED_ABOUT_HOLDER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// A wait long enough to be a policy rather than bad luck, in milliseconds.
const SLOW_HOLD_MS: u64 = 300;

/// Say, once, when another program's clipboard handling is what makes a
/// selection slow.
///
/// Narrower than it looks. The usual cause of a one-second read is the
/// delayed-rendering standoff described on [`coax_owner_to_render`], which is
/// ours to avoid and no longer worth complaining about. What is left is a
/// program that gets to the clipboard before we do and keeps it for the whole
/// of its own read: we cannot render around that, because the owner's callback
/// is blocked on *their* lock, not on anything we hold.
///
/// Once per session, because it is advice and not an event: repeating it on
/// every selection would bury the log it exists to explain.
pub(crate) fn note_slow_holder(waited_ms: u64, holder: &str) {
    if waited_ms < SLOW_HOLD_MS || holder == "unknown" {
        return;
    }
    if WARNED_ABOUT_HOLDER.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    tracing::warn!(
        waited_ms,
        holder,
        "{holder} took the clipboard first and kept it for {waited_ms} ms. Selections will \
         sometimes be about that slow until its clipboard sharing or history feature is \
         turned off — while it holds the lock, the app that owns the text cannot hand it over."
    );
}

impl Drop for ClipboardSession {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

#[derive(Clone)]
struct FormatEntry {
    format: u32,
    data: Vec<u8>,
}

/// Ask the clipboard's owner to turn its promise into bytes, holding no lock.
///
/// # The whole delayed-rendering problem, and why this is the fix
///
/// An app may put a format on the clipboard as a *promise* rather than as data.
/// The bytes are produced when somebody asks: `GetClipboardData` sends
/// `WM_RENDERFORMAT` to the owner and blocks until it answers — with the
/// clipboard held open by the asker for the whole exchange, because that is
/// what `GetClipboardData` requires.
///
/// The documentation tells the owner not to call `OpenClipboard` in that
/// handler. Plenty of apps do it anyway, Fork among them. Their call cannot
/// succeed, because the asker is holding the very lock they want, so they spin
/// on it — measured at ~985 ms — give up, and only then hand the text over.
///
/// The cost therefore falls on whoever asks *first*, and it falls once: after
/// the render the format holds real bytes and every later read is free. That is
/// why the same selection took 20 ms or 990 ms with nothing else changing, and
/// why blaming whichever program happened to hold the lock kept leading
/// nowhere — winning that race only moves the second from "waiting for them" to
/// "waiting inside our own fetch".
///
/// Sending the message ourselves, before anyone opens the clipboard, breaks the
/// standoff at its root: the owner's `OpenClipboard` succeeds immediately,
/// because there is nothing to conflict with.
///
/// Harmless where it is not needed. An owner that promised nothing ignores the
/// message; one that follows the documentation calls `SetClipboardData` without
/// opening the clipboard, which fails, leaving the promise exactly as it was
/// for the ordinary path to render the slow way. The only app it changes
/// anything for is the one that would otherwise cost a second.
fn coax_owner_to_render() {
    // SAFETY: returns the window that last set the clipboard, or null.
    let Ok(owner) = (unsafe { GetClipboardOwner() }) else {
        return;
    };
    if owner.is_invalid() {
        return;
    }

    let started = std::time::Instant::now();
    let mut ignored = 0usize;
    // SAFETY: a documented message to a window that has, by definition, just
    // set the clipboard. `ABORTIFHUNG` and the timeout are what keep a wedged
    // app from becoming our problem — this runs on the capture thread, and the
    // whole point is to be quick.
    unsafe {
        SendMessageTimeoutW(
            owner,
            WM_RENDERFORMAT,
            WPARAM(CF_UNICODETEXT.0 as usize),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            RENDER_TIMEOUT_MS,
            Some(&mut ignored),
        )
    };

    let took_ms = started.elapsed().as_millis() as u64;
    if took_ms > 1 {
        tracing::debug!(took_ms, "asked the clipboard owner to render its text");
    }
}

/// How long to give the owner to render before going ahead without it.
///
/// Short, because the answer is all-or-nothing. An app that is free to render
/// does it in single-digit milliseconds; an app that cannot — because its
/// message loop is already blocked serving somebody else's read — will not
/// manage it in any timeout worth waiting for. Measured against Fork with a
/// clipboard-syncing tool running: 400 ms produced a timeout every single
/// time. Waiting longer buys nothing and delays the fallback.
const RENDER_TIMEOUT_MS: u32 = 150;

/// A snapshot of every restorable clipboard format.
pub struct ClipboardBackup {
    formats: Vec<FormatEntry>,
}

impl ClipboardBackup {
    /// Snapshot every restorable format, leaving the clipboard untouched.
    ///
    /// Read-only on purpose; see the note on clearing in the module docs. The
    /// caller decides whether anything was actually overwritten, and only then
    /// is a [`restore`](Self::restore) owed.
    ///
    /// Public because `restore pasteboard` wants the same guarantee: put the
    /// user's data back exactly, images and custom formats included, once we
    /// are done borrowing the clipboard.
    pub fn snapshot() -> Option<Self> {
        let _session = ClipboardSession::open()?;

        let mut formats = Vec::new();
        if unsafe { CountClipboardFormats() } > 0 {
            let mut format = 0u32;
            loop {
                format = unsafe { EnumClipboardFormats(format) };
                if format == 0 {
                    break;
                }
                if is_skipped_format(format) {
                    continue;
                }
                if let Some(entry) = read_format(format) {
                    formats.push(entry);
                }
            }
        }

        Some(Self { formats })
    }

    /// Put the user's data back.
    ///
    /// Only owed once something has actually overwritten the clipboard. Tries
    /// inline first, so the common case is done before the bar appears; if the
    /// lock is held, the snapshot goes to a background thread rather than being
    /// dropped on the floor. Losing the user's clipboard is the one outcome
    /// this module must never produce, and a restore that lands a second late
    /// beats one that never lands.
    /// Read what the app copied and give the user their clipboard back, under a
    /// single acquisition.
    ///
    /// Taking the lock once rather than twice halves the exposure to whatever
    /// else on the desktop wants it, and welds the two outcomes together: if
    /// the text came back, the clipboard is already restored. Two separate
    /// acquisitions could — and on a desktop with a clipboard manager running,
    /// did — win the first and lose the second.
    pub fn read_result_and_restore(&self) -> Option<String> {
        // Before anyone takes the lock: if the app answered our copy key with a
        // promise rather than with bytes, this is where that promise becomes
        // bytes, cheaply. Doing it after opening the clipboard is what costs a
        // second. See `coax_owner_to_render`.
        coax_owner_to_render();

        // Read through OLE first, holding no lock. An app that renders its text
        // on demand may want the clipboard itself to do that, and holding it
        // while asking is what turns a read into a second-long standoff. See
        // `super::ole`.
        let started = std::time::Instant::now();
        let via_ole = crate::capture::ole::read_text();
        tracing::debug!(
            took_ms = started.elapsed().as_millis() as u64,
            got_text = via_ole.is_some(),
            "OLE clipboard read"
        );
        if via_ole.is_some() {
            self.restore(via_ole.as_deref());
            return via_ole;
        }

        // OLE had nothing to offer. Fall back to the Win32 path, which is
        // slower against a delayed-rendering app but works where OLE is not
        // available at all.
        let started = std::time::Instant::now();
        if let Some(_session) = ClipboardSession::open_with(TAKE_RESULT_ATTEMPTS) {
            tracing::debug!(
                waited_ms = started.elapsed().as_millis() as u64,
                "acquired the clipboard to read the result"
            );
            let text = read_text_locked();
            tracing::debug!(
                chars = text.as_ref().map_or(0, |t| t.chars().count()),
                "read back what the app copied"
            );
            // Whatever is here is what we just provoked, so there is nothing to
            // check it against; put the user's data back over the top.
            if !self.formats.is_empty() {
                // `EmptyClipboard` is not free. It sends `WM_DESTROYCLIPBOARD`
                // to whichever app currently owns the clipboard and waits for
                // it — the same round trip, to the same app, that makes
                // delayed rendering slow. Timed separately so a slow restore is
                // never again mistaken for a slow read.
                let emptied = std::time::Instant::now();
                // SAFETY: the clipboard is open and ours.
                let _ = unsafe { EmptyClipboard() };
                let empty_ms = emptied.elapsed().as_millis() as u64;

                let writing = std::time::Instant::now();
                for entry in &self.formats {
                    if entry.format == CF_ENHMETAFILE.0 as u32 {
                        restore_metafile(entry);
                    } else {
                        restore_global(entry);
                    }
                }
                tracing::debug!(
                    empty_ms,
                    write_ms = writing.elapsed().as_millis() as u64,
                    formats = self.formats.len(),
                    "restored the clipboard"
                );
            }
            mark_ours();
            LOST_RESTORES.store(0, std::sync::atomic::Ordering::Relaxed);
            return text;
        }

        // Never got in. No text to show, and the clipboard still holds the copy
        // we provoked, so the restore is still owed.
        tracing::warn!(
            holder = %holder_name(),
            "could not read the copied text; restoring the clipboard in the background"
        );
        self.restore_later(None);
        None
    }

    pub fn restore(&self, provoked: Option<&str>) {
        if self.formats.is_empty() {
            return;
        }
        match write_back(&self.formats, provoked, OPEN_ATTEMPTS) {
            Restored::Done => {
                LOST_RESTORES.store(0, std::sync::atomic::Ordering::Relaxed);
                return;
            }
            Restored::Superseded => {
                tracing::info!("the clipboard has been set by someone else; leaving it alone");
                return;
            }
            Restored::Busy => {}
        }

        tracing::warn!(
            holder = %holder_name(),
            "clipboard is busy; retrying the restore in the background"
        );
        self.restore_later(provoked);
    }

    /// Hand the snapshot to a thread that keeps trying.
    fn restore_later(&self, provoked: Option<&str>) {
        let formats = self.formats.clone();
        let provoked = provoked.map(str::to_owned);
        let spawned = std::thread::Builder::new()
            .name("flyclip-clipboard-restore".into())
            .spawn(move || background_restore(formats, provoked));
        if spawned.is_err() {
            tracing::error!("could not start the restore thread; the clipboard is not ours to fix");
            note_lost_restore();
        }
    }
}

/// How a restore attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Restored {
    Done,
    /// Could not take the clipboard in the time allowed.
    Busy,
    /// The clipboard no longer holds what we put there, so someone has set it
    /// deliberately since. Not ours to overwrite.
    Superseded,
}

/// Take the clipboard and write every backed-up format into it.
///
/// `provoked` is the text we expect to find — what the app copied on our
/// prompting. Finding something else means a human chose it, and their choice
/// outranks the stale snapshot we are holding.
///
/// Best-effort per format: one that fails is skipped rather than aborting the
/// rest, since a partial restore still beats none.
fn write_back(formats: &[FormatEntry], provoked: Option<&str>, attempts: u32) -> Restored {
    let Some(_session) = ClipboardSession::open_with(attempts) else {
        return Restored::Busy;
    };

    // Checked under the lock we already hold, and by content rather than by
    // sequence number. A clipboard manager that mirrors every change bumps the
    // sequence constantly, so counting changes cannot tell "the user copied
    // something" apart from "another program echoed what we did".
    if let Some(expected) = provoked
        && let Some(current) = read_text_locked()
        && current != expected
    {
        return Restored::Superseded;
    }

    // SAFETY: the clipboard is open and ours; SetClipboardData requires it to
    // have been emptied first.
    let _ = unsafe { EmptyClipboard() };

    for entry in formats {
        if entry.format == CF_ENHMETAFILE.0 as u32 {
            restore_metafile(entry);
        } else {
            restore_global(entry);
        }
    }
    mark_ours();
    Restored::Done
}

/// Keep trying to give the user their clipboard back.
///
/// Stops if the clipboard comes to hold something other than the copy we
/// provoked: that is a deliberate choice by someone, and ours is now stale.
/// Same rule as the pre-copy intent check -- whatever the user chose wins.
fn background_restore(formats: Vec<FormatEntry>, provoked: Option<String>) {
    let started = std::time::Instant::now();
    for _ in 0..RESTORE_ROUNDS {
        sleep_ms(RESTORE_INTERVAL_MS);

        match write_back(&formats, provoked.as_deref(), RESTORE_ROUND_ATTEMPTS) {
            Restored::Done => {
                tracing::info!(
                    after_ms = started.elapsed().as_millis() as u64,
                    "clipboard restored"
                );
                LOST_RESTORES.store(0, std::sync::atomic::Ordering::Relaxed);
                return;
            }
            Restored::Superseded => {
                tracing::info!("the clipboard has been set by someone else; leaving it alone");
                return;
            }
            Restored::Busy => {}
        }
    }
    tracing::error!(
        formats = formats.len(),
        holder = %holder_name(),
        "gave up restoring the clipboard; it still holds what we made the app copy"
    );
    note_lost_restore();
}

/// Record a clipboard we could not give back, and stand the tier down once that
/// has happened often enough to be a pattern rather than bad luck.
fn note_lost_restore() {
    let lost = LOST_RESTORES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if lost == MAX_LOST_RESTORES {
        tracing::error!(
            holder = %holder_name(),
            "could not return the clipboard {lost} times; the clipboard fallback is now off \
             for this session. Something on this desktop is holding the clipboard open. \
             Selections will still work wherever UI Automation can read them."
        );
    }
}

fn read_format(format: u32) -> Option<FormatEntry> {
    // Enhanced metafiles are a GDI handle, not an HGLOBAL, so GlobalSize would
    // report 0 and GlobalLock would be undefined behaviour.
    if format == CF_ENHMETAFILE.0 as u32 {
        let handle = unsafe { GetClipboardData(format) }.ok()?;
        let emf = HENHMETAFILE(handle.0);
        let size = unsafe { GetEnhMetaFileBits(emf, None) };
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        unsafe { GetEnhMetaFileBits(emf, Some(&mut data)) };
        return Some(FormatEntry { format, data });
    }

    let handle = unsafe { GetClipboardData(format) }.ok()?;
    let hglobal = HGLOBAL(handle.0);
    // A non-HGLOBAL handle reports 0 here, which is the safe way to detect one.
    let size = unsafe { GlobalSize(hglobal) };
    if size == 0 {
        return None;
    }

    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: GlobalSize reported this many readable bytes behind the lock.
    let data = unsafe { std::slice::from_raw_parts(ptr as *const u8, size) }.to_vec();
    let _ = unsafe { GlobalUnlock(hglobal) };

    Some(FormatEntry { format, data })
}

fn restore_global(entry: &FormatEntry) {
    let Ok(hglobal) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, entry.data.len()) }) else {
        return;
    };
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        let _ = unsafe { GlobalFree(Some(hglobal)) };
        return;
    }
    // SAFETY: just allocated with exactly this length.
    unsafe {
        std::ptr::copy_nonoverlapping(entry.data.as_ptr(), ptr as *mut u8, entry.data.len());
        let _ = GlobalUnlock(hglobal);
    }

    // On success the system takes ownership; on failure it is still ours.
    if unsafe { SetClipboardData(entry.format, Some(HANDLE(hglobal.0))) }.is_err() {
        let _ = unsafe { GlobalFree(Some(hglobal)) };
    }
}

fn restore_metafile(entry: &FormatEntry) {
    let emf = unsafe { SetEnhMetaFileBits(&entry.data) };
    if emf.is_invalid() {
        return;
    }
    if unsafe { SetClipboardData(entry.format, Some(HANDLE(emf.0))) }.is_err() {
        // A GDI handle: DeleteEnhMetaFile, never GlobalFree.
        let _ = unsafe { DeleteEnhMetaFile(Some(emf)) };
    }
}

/// Formats that must not be backed up.
///
/// Three separate reasons, all of which would corrupt a restore: Windows
/// synthesises some formats from others and will regenerate them; some have
/// handles that are never HGLOBAL; and private/GDI ranges have
/// application-defined handle types that cannot safely be locked.
fn is_skipped_format(format: u32) -> bool {
    let f = format as u16;
    if matches!(
        f,
        f if f == CF_TEXT.0
            || f == CF_OEMTEXT.0
            || f == CF_LOCALE.0
            || f == CF_BITMAP.0
            || f == CF_PALETTE.0
            || f == CF_METAFILEPICT.0
            || f == CF_OWNERDISPLAY.0
            || f == CF_DSPTEXT.0
            || f == CF_DSPBITMAP.0
            || f == CF_DSPMETAFILEPICT.0
            || f == CF_DSPENHMETAFILE.0
    ) {
        return true;
    }
    (format >= CF_PRIVATEFIRST.0 as u32 && format <= CF_PRIVATELAST.0 as u32)
        || (format >= CF_GDIOBJFIRST.0 as u32 && format <= CF_GDIOBJLAST.0 as u32)
}

/// Read the clipboard as text, preferring Unicode and falling back to ANSI.
pub fn read_text() -> Option<String> {
    let _session = ClipboardSession::open()?;
    read_text_locked()
}

/// The same, for a caller that already holds the clipboard.
///
/// Split out because `OpenClipboard` is not documented as re-entrant, and the
/// RAII guard would close the caller's session on the way out.
///
/// ## Why this is timed
///
/// `GetClipboardData` is not a memory read. If the owning app put the format on
/// the clipboard *for delayed rendering* — a promise rather than the data — this
/// call sends `WM_RENDERFORMAT` to that app and blocks until it answers, with
/// the clipboard held open the whole time. Some apps answer by calling
/// `OpenClipboard`, which the documentation forbids and which then blocks
/// against the very lock we are holding; they retry for about a second, give
/// up, and answer anyway.
///
/// `super::ole` sidesteps that entirely and is tried first. This is the
/// fallback, so the timing stays: if it is ever slow, this says so.
fn read_text_locked() -> Option<String> {
    let started = std::time::Instant::now();
    let text = read_text_inner();
    let elapsed = started.elapsed().as_millis() as u64;
    if elapsed > 50 {
        tracing::warn!(
            took_ms = elapsed,
            "the app took this long to hand over the copied text (delayed rendering)"
        );
    }
    text
}

fn read_text_inner() -> Option<String> {
    // Unicode first, ANSI only if it is absent. Which of the two is asked for
    // makes no difference to the cost: against an app that renders on demand,
    // whichever is requested *first* pays for the render and the other is then
    // free. Measured while this was still the primary path — CF_TEXT first cost
    // 982 ms and CF_UNICODETEXT 0 ms, and swapping the order swapped the
    // numbers exactly.
    if let Ok(handle) = unsafe { GetClipboardData(CF_UNICODETEXT.0 as u32) } {
        let hglobal = HGLOBAL(handle.0);
        let ptr = unsafe { GlobalLock(hglobal) } as *const u16;
        if !ptr.is_null() {
            // SAFETY: CF_UNICODETEXT is contractually NUL-terminated UTF-16.
            let mut len = 0usize;
            while unsafe { *ptr.add(len) } != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
            let _ = unsafe { GlobalUnlock(hglobal) };
            return Some(text);
        }
    }

    let handle = unsafe { GetClipboardData(CF_TEXT.0 as u32) }.ok()?;
    let hglobal = HGLOBAL(handle.0);
    let ptr = unsafe { GlobalLock(hglobal) } as *const u8;
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let wide_len = unsafe { MultiByteToWideChar(CP_ACP, Default::default(), bytes, None) };
    let text = if wide_len > 0 {
        let mut buf = vec![0u16; wide_len as usize];
        unsafe { MultiByteToWideChar(CP_ACP, Default::default(), bytes, Some(&mut buf)) };
        Some(String::from_utf16_lossy(&buf))
    } else {
        None
    };
    let _ = unsafe { GlobalUnlock(hglobal) };
    text
}

/// Whether a process name matches any entry in a filter list.
///
/// Substring matching, faithful to the original: an entry of `"acrobat"`
/// matches `acrobat.exe`. Convenient for users writing filters by hand, but it
/// means short entries match broadly — worth remembering when exposing these
/// lists in settings.
fn in_list(process: &str, list: &[String]) -> bool {
    if list.is_empty() {
        return false;
    }
    let lower = process.to_ascii_lowercase();
    list.iter().any(|item| lower.contains(item.as_str()))
}

/// Put plain text on the clipboard.
///
/// Writes only `CF_UNICODETEXT`; Windows synthesises the ANSI and OEM variants
/// from it, which is why those are on the skip list when backing up.
pub fn write_text(text: &str) -> bool {
    let Some(_session) = ClipboardSession::open() else {
        return false;
    };
    let _ = unsafe { EmptyClipboard() };

    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(hglobal) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) }) else {
        return false;
    };
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        let _ = unsafe { GlobalFree(Some(hglobal)) };
        return false;
    }
    // SAFETY: just allocated for exactly this many UTF-16 units.
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr as *mut u16, wide.len());
        let _ = GlobalUnlock(hglobal);
    }

    // The system takes ownership on success, so the handle is only ours to free
    // when the call fails.
    if unsafe { SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hglobal.0))) }.is_err() {
        let _ = unsafe { GlobalFree(Some(hglobal)) };
        return false;
    }
    true
}

fn sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

fn key_down(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

fn load_cursor(name: windows::core::PCWSTR) -> isize {
    unsafe { LoadCursorW(None, name) }
        .map(|c| c.0 as isize)
        .unwrap_or(0)
}

fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn empty_filter_list_matches_nothing() {
        assert!(!in_list("chrome.exe", &[]));
    }

    #[test]
    fn filter_matches_exact_name() {
        assert!(in_list("acrobat.exe", &list(&["acrobat.exe"])));
    }

    #[test]
    fn filter_is_case_insensitive() {
        assert!(in_list("Acrobat.EXE", &list(&["acrobat.exe"])));
    }

    /// Substring semantics, matching the original. Documented as a test because
    /// it is surprising and users writing filters will rely on it.
    #[test]
    fn filter_matches_on_substring() {
        assert!(in_list("acrobat.exe", &list(&["acrobat"])));
        assert!(in_list("foxitphantom.exe", &list(&["foxit"])));
    }

    /// The flip side of substring matching: a short entry over-matches.
    #[test]
    fn short_filter_entries_over_match() {
        assert!(in_list("notacrobat.exe", &list(&["acrobat"])));
    }

    #[test]
    fn filter_rejects_unrelated_process() {
        assert!(!in_list("chrome.exe", &list(&["acrobat.exe", "wps.exe"])));
    }

    #[test]
    fn synthesized_text_formats_are_skipped() {
        // Windows regenerates these from CF_UNICODETEXT, so backing them up
        // would duplicate data and can corrupt the restore.
        assert!(is_skipped_format(CF_TEXT.0 as u32));
        assert!(is_skipped_format(CF_OEMTEXT.0 as u32));
        assert!(is_skipped_format(CF_LOCALE.0 as u32));
    }

    #[test]
    fn synthesized_image_formats_are_skipped() {
        assert!(is_skipped_format(CF_BITMAP.0 as u32));
        assert!(is_skipped_format(CF_PALETTE.0 as u32));
        assert!(is_skipped_format(CF_METAFILEPICT.0 as u32));
    }

    #[test]
    fn private_and_gdi_ranges_are_skipped() {
        assert!(is_skipped_format(CF_PRIVATEFIRST.0 as u32));
        assert!(is_skipped_format(CF_PRIVATELAST.0 as u32));
        assert!(is_skipped_format(CF_GDIOBJFIRST.0 as u32));
        assert!(is_skipped_format(CF_GDIOBJLAST.0 as u32));
    }

    #[test]
    fn formats_we_must_preserve_are_not_skipped() {
        assert!(!is_skipped_format(CF_UNICODETEXT.0 as u32));
        assert!(!is_skipped_format(CF_ENHMETAFILE.0 as u32));
        // Registered formats (RTF, HTML Format, …) live above 0xC000.
        assert!(!is_skipped_format(0xC001));
    }
}
