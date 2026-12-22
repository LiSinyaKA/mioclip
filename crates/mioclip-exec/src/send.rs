//! Playing back key chords through the OS input API (`SendInput` on Windows,
//! `CGEventPost` on macOS).
//!
//! The translation from config text to [`Chord`] happens in `mioclip-ext`; this
//! is only the platform-specific emitter.

#[cfg(windows)]
mod imp {
    use std::thread::sleep;

    use mioclip_ext::keycombo::{self, Chord, Key, KeyStep, Modifiers};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT,
        VkKeyScanW,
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
            tracing::warn!(
                ?chord,
                "no key on the active layout produces this character"
            );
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
    // means. They are written as literals so `mioclip-ext` can share the tables
    // without depending on the `windows` crate.
    const _: () = {
        assert!(CTRL == VK_CONTROL.0);
        assert!(ALT == VK_MENU.0);
        assert!(SHIFT == VK_SHIFT.0);
        assert!(WIN == VK_LWIN.0);
    };
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_long, c_void};
    use std::ptr;
    use std::thread::sleep;

    use mioclip_ext::keycombo::{Chord, Key, KeyStep, Modifiers};

    type CGEventRef = *mut c_void;
    type CGEventSourceRef = *const c_void;
    type CGEventFlags = u64;
    type CGEventTapLocation = u32;
    type CGEventSourceStateID = i32;
    type CGKeyCode = u16;

    const K_CG_HID_EVENT_TAP: CGEventTapLocation = 0;
    const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE: CGEventSourceStateID = 0;
    const K_CG_EVENT_FLAG_MASK_SHIFT: CGEventFlags = 0x0002_0000;
    const K_CG_EVENT_FLAG_MASK_CONTROL: CGEventFlags = 0x0004_0000;
    const K_CG_EVENT_FLAG_MASK_ALTERNATE: CGEventFlags = 0x0008_0000;
    const K_CG_EVENT_FLAG_MASK_COMMAND: CGEventFlags = 0x0010_0000;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state_id: CGEventSourceStateID) -> CGEventFlags;
        fn CGEventCreateKeyboardEvent(
            source: CGEventSourceRef,
            virtual_key: CGKeyCode,
            key_down: bool,
        ) -> CGEventRef;
        fn CGEventSetFlags(event: CGEventRef, flags: CGEventFlags);
        fn CGEventKeyboardSetUnicodeString(
            event: CGEventRef,
            string_length: c_long,
            unicode_string: *const u16,
        );
        fn CGEventPost(tap: CGEventTapLocation, event: CGEventRef);
    }

    pub fn current_modifiers() -> Modifiers {
        let flags =
            unsafe { CGEventSourceFlagsState(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE) };
        Modifiers {
            ctrl: (flags & K_CG_EVENT_FLAG_MASK_CONTROL) != 0,
            alt: (flags & K_CG_EVENT_FLAG_MASK_ALTERNATE) != 0,
            shift: (flags & K_CG_EVENT_FLAG_MASK_SHIFT) != 0,
            win: (flags & K_CG_EVENT_FLAG_MASK_COMMAND) != 0,
        }
    }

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

    fn cg_flags(mods: Modifiers) -> CGEventFlags {
        let mut flags = 0;
        if mods.ctrl {
            flags |= K_CG_EVENT_FLAG_MASK_CONTROL;
        }
        if mods.alt {
            flags |= K_CG_EVENT_FLAG_MASK_ALTERNATE;
        }
        if mods.shift {
            flags |= K_CG_EVENT_FLAG_MASK_SHIFT;
        }
        if mods.win {
            flags |= K_CG_EVENT_FLAG_MASK_COMMAND;
        }
        flags
    }

    fn post_key(keycode: CGKeyCode, flags: CGEventFlags, unicode: Option<&[u16]>) -> bool {
        let down = unsafe { CGEventCreateKeyboardEvent(ptr::null(), keycode, true) };
        let up = unsafe { CGEventCreateKeyboardEvent(ptr::null(), keycode, false) };
        if down.is_null() || up.is_null() {
            if !down.is_null() {
                unsafe { CFRelease(down) };
            }
            if !up.is_null() {
                unsafe { CFRelease(up) };
            }
            return false;
        }
        unsafe {
            CGEventSetFlags(down, flags);
            CGEventSetFlags(up, flags);
            if let Some(u) = unicode {
                CGEventKeyboardSetUnicodeString(down, u.len() as c_long, u.as_ptr());
                CGEventKeyboardSetUnicodeString(up, u.len() as c_long, u.as_ptr());
            }
            CGEventPost(K_CG_HID_EVENT_TAP, down);
            CGEventPost(K_CG_HID_EVENT_TAP, up);
            CFRelease(down);
            CFRelease(up);
        }
        true
    }

    fn press(chord: &Chord) -> bool {
        if let Key::Char(ch) = chord.key
            && !ch.is_ascii()
            && chord.modifiers.is_empty()
        {
            let mut buf = [0u16; 2];
            let encoded = ch.encode_utf16(&mut buf);
            return post_key(0, 0, Some(encoded));
        }

        let Some((keycode, implied_shift)) = resolve_macos(chord.key) else {
            tracing::warn!(?chord, "no macOS keycode mapping for key");
            return false;
        };
        let mut mods = chord.modifiers;
        if implied_shift {
            mods.shift = true;
        }
        post_key(keycode, cg_flags(mods), None)
    }

    fn resolve_macos(key: Key) -> Option<(CGKeyCode, bool)> {
        match key {
            Key::Char(ch) => char_to_keycode(ch),
            Key::Vk(vk) => vk_to_keycode(vk).map(|kc| (kc, false)),
        }
    }

    fn char_to_keycode(ch: char) -> Option<(CGKeyCode, bool)> {
        let lower = ch.to_ascii_lowercase();
        let shift = ch.is_ascii_uppercase();
        let kc = match lower {
            'a' => 0x00,
            's' => 0x01,
            'd' => 0x02,
            'f' => 0x03,
            'h' => 0x04,
            'g' => 0x05,
            'z' => 0x06,
            'x' => 0x07,
            'c' => 0x08,
            'v' => 0x09,
            'b' => 0x0B,
            'q' => 0x0C,
            'w' => 0x0D,
            'e' => 0x0E,
            'r' => 0x0F,
            'y' => 0x10,
            't' => 0x11,
            '1' => 0x12,
            '2' => 0x13,
            '3' => 0x14,
            '4' => 0x15,
            '6' => 0x16,
            '5' => 0x17,
            '=' => 0x18,
            '9' => 0x19,
            '7' => 0x1A,
            '-' => 0x1B,
            '8' => 0x1C,
            '0' => 0x1D,
            ']' => 0x1E,
            'o' => 0x1F,
            'u' => 0x20,
            '[' => 0x21,
            'i' => 0x22,
            'p' => 0x23,
            'l' => 0x25,
            'j' => 0x26,
            '\'' => 0x27,
            'k' => 0x28,
            ';' => 0x29,
            '\\' => 0x2A,
            ',' => 0x2B,
            '/' => 0x2C,
            'n' => 0x2D,
            'm' => 0x2E,
            '.' => 0x2F,
            ' ' => 0x31,
            '`' => 0x32,
            '\r' | '\n' => 0x24,
            '\t' => 0x30,
            '!' => return Some((0x12, true)),
            '@' => return Some((0x13, true)),
            '#' => return Some((0x14, true)),
            '$' => return Some((0x15, true)),
            '%' => return Some((0x17, true)),
            '^' => return Some((0x16, true)),
            '&' => return Some((0x1A, true)),
            '*' => return Some((0x1C, true)),
            '(' => return Some((0x19, true)),
            ')' => return Some((0x1D, true)),
            '_' => return Some((0x1B, true)),
            '+' => return Some((0x18, true)),
            '{' => return Some((0x21, true)),
            '}' => return Some((0x1E, true)),
            '|' => return Some((0x2A, true)),
            ':' => return Some((0x29, true)),
            '"' => return Some((0x27, true)),
            '<' => return Some((0x2B, true)),
            '>' => return Some((0x2F, true)),
            '?' => return Some((0x2C, true)),
            '~' => return Some((0x32, true)),
            _ => return None,
        };
        Some((kc, shift))
    }

    fn vk_to_keycode(vk: u16) -> Option<CGKeyCode> {
        let kc = match vk {
            0x08 => 0x33, // Backspace -> Delete
            0x09 => 0x30, // Tab
            0x0D => 0x24, // Return
            0x14 => 0x39, // CapsLock
            0x1B => 0x35, // Escape
            0x20 => 0x31, // Space
            0x21 => 0x74, // PageUp
            0x22 => 0x79, // PageDown
            0x23 => 0x77, // End
            0x24 => 0x73, // Home
            0x25 => 0x7B, // Left
            0x26 => 0x7E, // Up
            0x27 => 0x7C, // Right
            0x28 => 0x7D, // Down
            0x2E => 0x75, // ForwardDelete
            0x30..=0x39 => {
                let ch = (vk as u8) as char;
                return char_to_keycode(ch).map(|(c, _)| c);
            }
            0x41..=0x5A => {
                let ch = (vk as u8 as char).to_ascii_lowercase();
                return char_to_keycode(ch).map(|(c, _)| c);
            }
            0x60 => 0x52, // Numpad 0
            0x61 => 0x53,
            0x62 => 0x54,
            0x63 => 0x55,
            0x64 => 0x56,
            0x65 => 0x57,
            0x66 => 0x58,
            0x67 => 0x59,
            0x68 => 0x5B,
            0x69 => 0x5C,
            0x6A => 0x43, // Multiply
            0x6B => 0x45, // Add
            0x6D => 0x4E, // Subtract
            0x6E => 0x41, // Decimal
            0x6F => 0x4B, // Divide
            0x70 => 0x7A, // F1
            0x71 => 0x78, // F2
            0x72 => 0x63, // F3
            0x73 => 0x76, // F4
            0x74 => 0x60, // F5
            0x75 => 0x61, // F6
            0x76 => 0x62, // F7
            0x77 => 0x64, // F8
            0x78 => 0x65, // F9
            0x79 => 0x6D, // F10
            0x7A => 0x67, // F11
            0x7B => 0x6F, // F12
            0x7C => 0x69, // F13
            0x7D => 0x6B, // F14
            0x7E => 0x71, // F15
            0x7F => 0x6A, // F16
            0x80 => 0x40, // F17
            0xAD => 0x4A, // Mute
            0xAE => 0x49, // Volume Down
            0xAF => 0x48, // Volume Up
            0xBA => 0x29, // ;
            0xBB => 0x18, // =
            0xBC => 0x2B, // ,
            0xBD => 0x1B, // -
            0xBE => 0x2F, // .
            0xBF => 0x2C, // /
            0xC0 => 0x32, // `
            0xDB => 0x21, // [
            0xDC => 0x2A, // \
            0xDD => 0x1E, // ]
            0xDE => 0x27, // '
            _ => return None,
        };
        Some(kc)
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
mod imp {
    use mioclip_ext::keycombo::{KeyStep, Modifiers};

    pub fn current_modifiers() -> Modifiers {
        Modifiers::default()
    }

    pub fn play(steps: &[KeyStep]) -> usize {
        steps.len()
    }
}

pub use imp::{current_modifiers, play};
