//! Playing back key chords through `SendInput`.
//!
//! The translation from config text to [`Chord`] happens in `flyclip-ext`; this
//! is only the part that needs Windows.

use std::thread::sleep;

use flyclip_ext::keycombo::{self, Chord, Key, KeyStep, Modifiers};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT, VkKeyScanW,
};

/// The four modifier virtual keys, in the order a hand would press them.
const CTRL: u16 = 0x11;
const ALT: u16 = 0x12;
const SHIFT: u16 = 0x10;
const WIN: u16 = 0x5B;
const RWIN: u16 = 0x5C;

/// Which modifiers are held right now.
///
/// Read at the moment the bar button is clicked: Alt selects a verbatim search,
/// and scripts get the whole set as `modifier flags`.
///
/// Ctrl, Alt and Shift each have a virtual key that means "either side"; the
/// Windows key does not, so both of its keys have to be asked about.
pub fn current_modifiers() -> Modifiers {
    Modifiers {
        ctrl: is_down(CTRL),
        alt: is_down(ALT),
        shift: is_down(SHIFT),
        win: is_down(WIN) || is_down(RWIN),
    }
}

/// Play a key sequence into whatever currently has focus.
///
/// Returns the number of chords that could not be resolved to a key on the
/// active layout. Those are skipped rather than aborting: unlike a parse error,
/// which means the config is wrong, this means one character does not exist on
/// this particular keyboard, and the rest of the sequence is still what the
/// user asked for.
pub fn play(steps: &[KeyStep]) -> usize {
    let mut unresolved = 0;
    for step in steps {
        match step {
            KeyStep::Wait(duration) => sleep(*duration),
            KeyStep::Press(chord) => {
                if !press(chord) {
                    unresolved += 1;
                }
            }
        }
    }
    unresolved
}

/// Send one chord. `false` means the key does not exist on this layout.
fn press(chord: &Chord) -> bool {
    let Some((vk, implied)) = resolve(chord.key) else {
        tracing::warn!(?chord, "no key on the active layout produces this character");
        return false;
    };

    let held = Modifiers {
        ctrl: chord.modifiers.ctrl || implied.ctrl,
        alt: chord.modifiers.alt || implied.alt,
        shift: chord.modifiers.shift || implied.shift,
        win: chord.modifiers.win,
    };

    let mut inputs: Vec<INPUT> = Vec::with_capacity(10);

    // A modifier the user happens to be holding — Alt, most likely, since
    // holding it while clicking is what selects a verbatim search — would turn
    // this chord into a different one. Let go of the ones the chord does not
    // want. Deliberately not pressed again afterwards: synthesising a key down
    // the user never released leaves the desktop in a state nothing will undo.
    for (vk_mod, wanted) in [
        (CTRL, held.ctrl),
        (ALT, held.alt),
        (SHIFT, held.shift),
        (WIN, held.win),
    ] {
        if !wanted && is_down(vk_mod) {
            inputs.push(key_input(vk_mod, true));
        }
    }

    for (vk_mod, wanted) in [
        (CTRL, held.ctrl),
        (ALT, held.alt),
        (SHIFT, held.shift),
        (WIN, held.win),
    ] {
        if wanted {
            inputs.push(key_input(vk_mod, false));
        }
    }

    inputs.push(key_input(vk, false));
    inputs.push(key_input(vk, true));

    // Release in the reverse order they went down, the way a hand would.
    for (vk_mod, wanted) in [
        (WIN, held.win),
        (SHIFT, held.shift),
        (ALT, held.alt),
        (CTRL, held.ctrl),
    ] {
        if wanted {
            inputs.push(key_input(vk_mod, true));
        }
    }

    // SAFETY: a slice of well-formed INPUT records with the size the API asks
    // for. SendInput does not retain the buffer.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        tracing::warn!(
            sent,
            expected = inputs.len(),
            "SendInput was blocked partway through; UIPI most likely"
        );
    }
    true
}

/// Find the virtual key that produces a character on the *user's* layout.
///
/// `VkKeyScanW` is the whole point of deferring [`Key::Char`] this long: on a
/// German layout `z` and `y` are swapped and `+` is its own key, so a US table
/// would press the wrong thing. The table is only the fallback for when the
/// layout has no such key at all.
fn resolve(key: Key) -> Option<(u16, Modifiers)> {
    let ch = match key {
        Key::Vk(vk) => return Some((vk, Modifiers::default())),
        Key::Char(ch) => ch,
    };

    let mut utf16 = [0u16; 2];
    let encoded = ch.encode_utf16(&mut utf16);
    if encoded.len() == 1 {
        // SAFETY: a plain value-in, value-out query against the active layout.
        let scan = unsafe { VkKeyScanW(encoded[0]) };
        if scan != -1 {
            let state = (scan >> 8) as u8;
            return Some((
                (scan as u16) & 0x00FF,
                Modifiers {
                    shift: state & 0x01 != 0,
                    ctrl: state & 0x02 != 0,
                    alt: state & 0x04 != 0,
                    win: false,
                },
            ));
        }
    }

    keycombo::us_layout(ch).map(|(vk, shift)| {
        (
            vk,
            Modifiers {
                shift,
                ..Modifiers::default()
            },
        )
    })
}

fn is_down(vk: u16) -> bool {
    // SAFETY: reads the async key state for a virtual key code.
    (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
}

fn key_input(vk: u16, up: bool) -> INPUT {
    let mut flags = if up {
        KEYEVENTF_KEYUP
    } else {
        Default::default()
    };
    if keycombo::is_extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

// Compile-time proof that the codes spelled out above are the ones the API
// means. They are written as literals so `flyclip-ext` can share the tables
// without depending on the `windows` crate.
const _: () = {
    assert!(CTRL == VK_CONTROL.0);
    assert!(ALT == VK_MENU.0);
    assert!(SHIFT == VK_SHIFT.0);
    assert!(WIN == VK_LWIN.0);
};
