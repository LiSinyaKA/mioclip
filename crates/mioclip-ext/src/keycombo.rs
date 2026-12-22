//! Key Press actions: parsing key combos into chords Windows can synthesise.
//!
//! Pure translation only — no input is sent from here, so the whole thing is
//! testable on any host. `mioclip-exec` turns the result into `SendInput` calls.
//!
//! Three separate input forms all land in the same [`Chord`]:
//!
//! * the readable string form, `command shift =`
//! * a hex macOS virtual key code inside that string, `0x74`
//! * the legacy plist form, `{key code: 51, modifiers: 1048576}`
//!
//! The last two are macOS key codes from Apple's `Events.h`, so both need the
//! same translation table.
//!
//! ## How the modifiers map
//!
//! ⌘ is the modifier Mac apps use for their primary shortcuts — ⌘B is bold,
//! ⌘V is paste. Its Windows counterpart in that role is Ctrl, not the Windows
//! key, so `command` maps to Ctrl. That leaves Mac's ⌃ with nowhere else to go,
//! and it also maps to Ctrl; a combo naming both collapses and says so in a
//! warning. Native mioclip extensions can write `ctrl`, `alt` and `win`
//! directly and skip the translation entirely.

use std::time::Duration;

use crate::model::KeyCombo;

//=============================================================================
// Windows virtual key codes
//=============================================================================
//
// Spelled out rather than pulled from the `windows` crate: this module has no
// other reason to depend on it, and staying free of that dependency is what
// lets the tables be tested without a Windows host.

const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_CAPITAL: u16 = 0x14;
const VK_ESCAPE: u16 = 0x1B;
const VK_SPACE: u16 = 0x20;
const VK_PRIOR: u16 = 0x21;
const VK_NEXT: u16 = 0x22;
const VK_END: u16 = 0x23;
const VK_HOME: u16 = 0x24;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_INSERT: u16 = 0x2D;
const VK_DELETE: u16 = 0x2E;
const VK_NUMPAD0: u16 = 0x60;
const VK_MULTIPLY: u16 = 0x6A;
const VK_ADD: u16 = 0x6B;
const VK_SUBTRACT: u16 = 0x6D;
const VK_DECIMAL: u16 = 0x6E;
const VK_DIVIDE: u16 = 0x6F;
const VK_F1: u16 = 0x70;
const VK_F17: u16 = 0x80;
const VK_VOLUME_MUTE: u16 = 0xAD;
const VK_VOLUME_DOWN: u16 = 0xAE;
const VK_VOLUME_UP: u16 = 0xAF;
const VK_OEM_1: u16 = 0xBA; // ;:
const VK_OEM_PLUS: u16 = 0xBB; // =+
const VK_OEM_COMMA: u16 = 0xBC; // ,<
const VK_OEM_MINUS: u16 = 0xBD; // -_
const VK_OEM_PERIOD: u16 = 0xBE; // .>
const VK_OEM_2: u16 = 0xBF; // /?
const VK_OEM_3: u16 = 0xC0; // `~
const VK_OEM_4: u16 = 0xDB; // [{
const VK_OEM_5: u16 = 0xDC; // \|
const VK_OEM_6: u16 = 0xDD; // ]}
const VK_OEM_7: u16 = 0xDE; // '"

//=============================================================================
// Types
//=============================================================================

/// Modifier keys held down for the duration of a chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

fn current_platform() -> crate::model::Platform {
    if cfg!(target_os = "macos") {
        crate::model::Platform::MacOS
    } else if cfg!(target_os = "linux") {
        crate::model::Platform::Linux
    } else {
        crate::model::Platform::Windows
    }
}

impl Modifiers {
    /// Read a Cocoa `NSEventModifierFlags` mask, as found in legacy plist
    /// configs and in the `modifier flags` script variable.
    ///
    /// Bits outside the four we translate — caps lock, function, the numeric
    /// keypad flag — are ignored rather than reported: they describe the
    /// keyboard's state, not a modifier the action asked us to hold.
    pub fn from_cocoa(mask: i64) -> (Self, Vec<String>) {
        Self::from_cocoa_for(mask, current_platform())
    }

    /// Translate a Cocoa modifier mask using the target platform's primary-modifier rules.
    /// On macOS, `COMMAND` maps to `win` (Cmd) and `CONTROL` stays `ctrl`.
    /// On Windows/Linux, both map to `ctrl` and combining both emits a warning.
    pub fn from_cocoa_for(mask: i64, platform: crate::model::Platform) -> (Self, Vec<String>) {
        const SHIFT: i64 = 1 << 17;
        const CONTROL: i64 = 1 << 18;
        const OPTION: i64 = 1 << 19;
        const COMMAND: i64 = 1 << 20;

        let mut warnings = Vec::new();
        let (ctrl, win) = if platform == crate::model::Platform::MacOS {
            (mask & CONTROL != 0, mask & COMMAND != 0)
        } else {
            if mask & COMMAND != 0 && mask & CONTROL != 0 {
                warnings.push(collapse_warning());
            }
            (mask & (COMMAND | CONTROL) != 0, false)
        };
        (
            Self {
                ctrl,
                alt: mask & OPTION != 0,
                shift: mask & SHIFT != 0,
                win,
            },
            warnings,
        )
    }

    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

/// The non-modifier half of a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A character as printed on the key cap.
    ///
    /// Left unresolved on purpose: the virtual key behind `;`, `+` or `z`
    /// depends on the user's active keyboard layout, and only the sender knows
    /// what that is. [`us_layout`] is the fallback when it cannot ask.
    Char(char),
    /// An already-resolved Windows virtual key. Function keys, arrows and the
    /// numeric keypad sit at fixed codes on every layout.
    Vk(u16),
}

/// One key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub modifiers: Modifiers,
    pub key: Key,
}

/// One entry in a `key combos` sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStep {
    Press(Chord),
    /// `wait 50`. Some apps need a moment to open a panel before the next chord
    /// means anything.
    Wait(Duration),
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyComboError {
    #[error("empty key combo")]
    Empty,
    #[error("unknown modifier {0:?}")]
    UnknownModifier(String),
    #[error("unknown key {0:?}")]
    UnknownKey(String),
    #[error("{0:?} is a modifier, not a key to press")]
    ModifierAsKey(&'static str),
    #[error("{0:?} is not on a Windows numeric keypad")]
    NotOnNumpad(String),
    #[error("macOS key code {0:#04x} has no Windows equivalent")]
    UnmappedKeyCode(u16),
    #[error("{0:?} is not a number of milliseconds")]
    BadWait(String),
}

fn collapse_warning() -> String {
    "key combo names both command and control; both map to Ctrl on Windows, so \
     the chord collapses to one Ctrl"
        .to_string()
}

//=============================================================================
// Compilation
//=============================================================================

/// Translate an action's key combos into a sequence to play back.
///
/// All-or-nothing: one unparseable entry fails the whole action. A key sequence
/// is a script — `command space`, `wait 50`, `command v` only does the right
/// thing intact. Dropping the broken step would leave the rest firing into
/// whatever happened to have focus.
pub fn compile(combos: &[KeyCombo]) -> Result<(Vec<KeyStep>, Vec<String>), KeyComboError> {
    let mut steps = Vec::with_capacity(combos.len());
    let mut warnings = Vec::new();
    for combo in combos {
        match combo {
            KeyCombo::Named(raw) => {
                let (step, mut w) = parse_step(raw)?;
                steps.push(step);
                warnings.append(&mut w);
            }
            KeyCombo::MacKeyCode {
                key_code,
                modifiers,
            } => {
                let code = u16::try_from(*key_code)
                    .map_err(|_| KeyComboError::UnmappedKeyCode(u16::MAX))?;
                let key = mac_key_code(code)?;
                let (modifiers, mut w) = Modifiers::from_cocoa(*modifiers);
                steps.push(KeyStep::Press(Chord { modifiers, key }));
                warnings.append(&mut w);
            }
        }
    }
    Ok((steps, warnings))
}

/// Parse one entry of a `key combos` array: either `wait <ms>` or a chord.
pub fn parse_step(raw: &str) -> Result<(KeyStep, Vec<String>), KeyComboError> {
    if let Some(rest) = raw.trim().strip_prefix("wait") {
        // `waitress` is a key name, not a wait: require a separator.
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            let ms: u64 = rest
                .trim()
                .parse()
                .map_err(|_| KeyComboError::BadWait(rest.trim().to_string()))?;
            return Ok((KeyStep::Wait(Duration::from_millis(ms)), Vec::new()));
        }
    }
    let (chord, warnings) = parse_chord(raw)?;
    Ok((KeyStep::Press(chord), warnings))
}

/// Parse the `<modifiers> <key>` string form for the current compiling OS.
pub fn parse_chord(raw: &str) -> Result<(Chord, Vec<String>), KeyComboError> {
    parse_chord_for(raw, current_platform())
}

/// Parse the `<modifiers> <key>` string form using `platform`'s primary-modifier rules.
/// `primary`, `mod`, `command`, and `cmd` map to `win` (Cmd) on macOS and `ctrl` on
/// Windows/Linux.
pub fn parse_chord_for(
    raw: &str,
    platform: crate::model::Platform,
) -> Result<(Chord, Vec<String>), KeyComboError> {
    let mut tokens: Vec<&str> = raw.split_whitespace().collect();
    let key_token = tokens
        .pop()
        .ok_or(KeyComboError::Empty)?
        .to_ascii_lowercase();

    let is_macos = platform == crate::model::Platform::MacOS;
    let mut modifiers = Modifiers::default();
    let mut numpad = false;
    let (mut saw_command, mut saw_control) = (false, false);
    for token in tokens {
        match token.to_ascii_lowercase().as_str() {
            "primary" | "mod" | "command" | "cmd" => {
                if is_macos {
                    modifiers.win = true;
                } else {
                    modifiers.ctrl = true;
                    saw_command = true;
                }
            }
            "control" | "ctrl" => {
                modifiers.ctrl = true;
                saw_control = true;
            }
            "option" | "opt" | "alt" => modifiers.alt = true,
            "shift" => modifiers.shift = true,
            "win" | "super" | "meta" => modifiers.win = true,
            "numpad" => numpad = true,
            other => return Err(KeyComboError::UnknownModifier(other.to_string())),
        }
    }

    let mut warnings = Vec::new();
    if !is_macos && saw_command && saw_control {
        warnings.push(collapse_warning());
    }

    let key = if numpad {
        Key::Vk(numpad_key(&key_token).ok_or(KeyComboError::NotOnNumpad(key_token.clone()))?)
    } else {
        resolve_key(&key_token)?
    };
    Ok((Chord { modifiers, key }, warnings))
}

/// A key token: a hex macOS code, a key name, or a single character.
fn resolve_key(token: &str) -> Result<Key, KeyComboError> {
    if let Some(hex) = token.strip_prefix("0x") {
        let code = u16::from_str_radix(hex, 16)
            .map_err(|_| KeyComboError::UnknownKey(token.to_string()))?;
        return mac_key_code(code);
    }
    if let Some(vk) = named_key(token) {
        return Ok(Key::Vk(vk));
    }
    let mut chars = token.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => Ok(Key::Char(ch)),
        _ => Err(KeyComboError::UnknownKey(token.to_string())),
    }
}

/// Key names. The first group is PopClip's documented set; the rest are
/// mioclip additions for keys a Windows extension will reach for.
fn named_key(name: &str) -> Option<u16> {
    if let Some(digits) = name.strip_prefix('f')
        && let Ok(n) = digits.parse::<u16>()
        && (1..=24).contains(&n)
    {
        return Some(VK_F1 + n - 1);
    }
    Some(match name {
        "return" => VK_RETURN,
        "space" => VK_SPACE,
        // Mac's Delete key is the one above Return: Backspace on a PC. The key
        // labelled Del on a PC is Mac's "forward delete".
        "delete" => VK_BACK,
        "escape" => VK_ESCAPE,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,

        "enter" => VK_RETURN,
        "backspace" => VK_BACK,
        "del" | "forwarddelete" => VK_DELETE,
        "esc" => VK_ESCAPE,
        "tab" => VK_TAB,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" | "pgup" => VK_PRIOR,
        "pagedown" | "pgdn" => VK_NEXT,
        "insert" | "ins" => VK_INSERT,
        "capslock" => VK_CAPITAL,
        _ => return None,
    })
}

/// The numeric keypad. Layout-independent, so these resolve here rather than
/// waiting for the sender.
fn numpad_key(token: &str) -> Option<u16> {
    if let Some(digit) = token.chars().next().filter(|c| c.is_ascii_digit())
        && token.len() == 1
    {
        return Some(VK_NUMPAD0 + (digit as u16 - '0' as u16));
    }
    Some(match token {
        "/" | "divide" => VK_DIVIDE,
        "*" | "multiply" => VK_MULTIPLY,
        "+" | "plus" => VK_ADD,
        "-" | "minus" => VK_SUBTRACT,
        "." | "decimal" => VK_DECIMAL,
        // Numpad Enter shares VK_RETURN and is told apart by the extended-key
        // flag, which the sender adds.
        "enter" | "return" => VK_RETURN,
        _ => return None,
    })
}

//=============================================================================
// macOS virtual key codes
//=============================================================================

/// Translate a macOS virtual key code from Apple's `Events.h`.
///
/// The `kVK_ANSI_*` codes identify a *physical* key by the label it carries on
/// a US keyboard, and Apple documents that another layout may put that label
/// elsewhere. So they translate to [`Key::Char`] — "the key printed with this
/// character" — and get resolved against the user's own layout later. Only the
/// layout-independent keys resolve straight to a virtual key.
fn mac_key_code(code: u16) -> Result<Key, KeyComboError> {
    // The modifier keys themselves. Naming one as the key to press is a config
    // error worth reporting rather than silently pressing nothing.
    if let Some(name) = match code {
        0x36 | 0x37 => Some("command"),
        0x38 | 0x3C => Some("shift"),
        0x3A | 0x3D => Some("option"),
        0x3B | 0x3E => Some("control"),
        0x3F => Some("function"),
        _ => None,
    } {
        return Err(KeyComboError::ModifierAsKey(name));
    }

    if let Some(ch) = mac_ansi_char(code) {
        return Ok(Key::Char(ch));
    }
    let vk = match code {
        0x24 => VK_RETURN,
        0x30 => VK_TAB,
        0x31 => VK_SPACE,
        0x33 => VK_BACK, // kVK_Delete is Backspace
        0x35 => VK_ESCAPE,
        0x39 => VK_CAPITAL,
        0x40 => VK_F17,
        0x48 => VK_VOLUME_UP,
        0x49 => VK_VOLUME_DOWN,
        0x4A => VK_VOLUME_MUTE,
        0x4F => VK_F17 + 1, // F18
        0x50 => VK_F17 + 2, // F19
        0x5A => VK_F17 + 3, // F20
        0x60 => VK_F1 + 4,  // F5
        0x61 => VK_F1 + 5,
        0x62 => VK_F1 + 6,
        0x63 => VK_F1 + 2, // F3
        0x64 => VK_F1 + 7,
        0x65 => VK_F1 + 8,
        0x67 => VK_F1 + 10, // F11
        0x69 => VK_F1 + 12, // F13
        0x6A => VK_F1 + 15, // F16
        0x6B => VK_F1 + 13, // F14
        0x6D => VK_F1 + 9,  // F10
        0x6F => VK_F1 + 11, // F12
        0x71 => VK_F1 + 14, // F15
        // The Mac Help key occupies the position a PC keyboard gives Insert.
        // Windows has a VK_HELP, but nothing is bound to it.
        0x72 => VK_INSERT,
        0x73 => VK_HOME,
        0x74 => VK_PRIOR,
        0x75 => VK_DELETE, // kVK_ForwardDelete
        0x76 => VK_F1 + 3, // F4
        0x77 => VK_END,
        0x78 => VK_F1 + 1, // F2
        0x79 => VK_NEXT,
        0x7A => VK_F1,
        0x7B => VK_LEFT,
        0x7C => VK_RIGHT,
        0x7D => VK_DOWN,
        0x7E => VK_UP,

        // Keypad.
        0x41 => VK_DECIMAL,
        0x43 => VK_MULTIPLY,
        0x45 => VK_ADD,
        0x4B => VK_DIVIDE,
        0x4C => VK_RETURN, // keypad Enter
        0x4E => VK_SUBTRACT,
        0x52..=0x59 => VK_NUMPAD0 + (code - 0x52),
        0x5B => VK_NUMPAD0 + 8,
        0x5C => VK_NUMPAD0 + 9,

        // Deliberately unmapped, each for a reason:
        //   0x47 keypad Clear  — sits where NumLock does, but pressing NumLock
        //                        would toggle the keypad instead of clearing
        //   0x51 keypad Equals — a PC keypad has no `=`
        //   0x0A ISO Section, 0x5D–0x68 JIS — keys absent from a US keyboard
        _ => return Err(KeyComboError::UnmappedKeyCode(code)),
    };
    Ok(Key::Vk(vk))
}

/// The `kVK_ANSI_*` block, by the character printed on a US keyboard.
fn mac_ansi_char(code: u16) -> Option<char> {
    Some(match code {
        0x00 => 'a',
        0x01 => 's',
        0x02 => 'd',
        0x03 => 'f',
        0x04 => 'h',
        0x05 => 'g',
        0x06 => 'z',
        0x07 => 'x',
        0x08 => 'c',
        0x09 => 'v',
        0x0B => 'b',
        0x0C => 'q',
        0x0D => 'w',
        0x0E => 'e',
        0x0F => 'r',
        0x10 => 'y',
        0x11 => 't',
        0x12 => '1',
        0x13 => '2',
        0x14 => '3',
        0x15 => '4',
        0x16 => '6',
        0x17 => '5',
        0x18 => '=',
        0x19 => '9',
        0x1A => '7',
        0x1B => '-',
        0x1C => '8',
        0x1D => '0',
        0x1E => ']',
        0x1F => 'o',
        0x20 => 'u',
        0x21 => '[',
        0x22 => 'i',
        0x23 => 'p',
        0x25 => 'l',
        0x26 => 'j',
        0x27 => '\'',
        0x28 => 'k',
        0x29 => ';',
        0x2A => '\\',
        0x2B => ',',
        0x2C => '/',
        0x2D => 'n',
        0x2E => 'm',
        0x2F => '.',
        0x32 => '`',
        _ => return None,
    })
}

//=============================================================================
// Layout fallback
//=============================================================================

/// Resolve a character on a US keyboard: the virtual key, and whether Shift is
/// needed to produce it.
///
/// The fallback for when the active layout cannot be consulted. `VkKeyScanW`
/// answers the same question for the user's real layout and is what
/// `mioclip-exec` tries first.
pub fn us_layout(ch: char) -> Option<(u16, bool)> {
    if ch.is_ascii_lowercase() {
        return Some((ch.to_ascii_uppercase() as u16, false));
    }
    if ch.is_ascii_uppercase() {
        return Some((ch as u16, true));
    }
    if ch.is_ascii_digit() {
        return Some((ch as u16, false));
    }
    Some(match ch {
        ' ' => (VK_SPACE, false),
        ')' => ('0' as u16, true),
        '!' => ('1' as u16, true),
        '@' => ('2' as u16, true),
        '#' => ('3' as u16, true),
        '$' => ('4' as u16, true),
        '%' => ('5' as u16, true),
        '^' => ('6' as u16, true),
        '&' => ('7' as u16, true),
        '*' => ('8' as u16, true),
        '(' => ('9' as u16, true),
        ';' => (VK_OEM_1, false),
        ':' => (VK_OEM_1, true),
        '=' => (VK_OEM_PLUS, false),
        '+' => (VK_OEM_PLUS, true),
        ',' => (VK_OEM_COMMA, false),
        '<' => (VK_OEM_COMMA, true),
        '-' => (VK_OEM_MINUS, false),
        '_' => (VK_OEM_MINUS, true),
        '.' => (VK_OEM_PERIOD, false),
        '>' => (VK_OEM_PERIOD, true),
        '/' => (VK_OEM_2, false),
        '?' => (VK_OEM_2, true),
        '`' => (VK_OEM_3, false),
        '~' => (VK_OEM_3, true),
        '[' => (VK_OEM_4, false),
        '{' => (VK_OEM_4, true),
        '\\' => (VK_OEM_5, false),
        '|' => (VK_OEM_5, true),
        ']' => (VK_OEM_6, false),
        '}' => (VK_OEM_6, true),
        '\'' => (VK_OEM_7, false),
        '"' => (VK_OEM_7, true),
        _ => return None,
    })
}

/// Virtual keys that need `KEYEVENTF_EXTENDEDKEY` to be recognised for what
/// they are: the grey navigation block, rather than its numeric-keypad twin.
pub fn is_extended(vk: u16) -> bool {
    matches!(
        vk,
        VK_INSERT
            | VK_DELETE
            | VK_HOME
            | VK_END
            | VK_PRIOR
            | VK_NEXT
            | VK_LEFT
            | VK_RIGHT
            | VK_UP
            | VK_DOWN
            | VK_DIVIDE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(raw: &str) -> Chord {
        parse_chord(raw).unwrap().0
    }

    fn mods(ctrl: bool, alt: bool, shift: bool, win: bool) -> Modifiers {
        Modifiers {
            ctrl,
            alt,
            shift,
            win,
        }
    }

    #[test]
    fn command_maps_to_ctrl() {
        let c = parse_chord_for("command b", crate::model::Platform::Windows)
            .unwrap()
            .0;
        assert_eq!(c.modifiers, mods(true, false, false, false));
        assert_eq!(c.key, Key::Char('b'));
    }

    #[test]
    fn the_key_is_not_case_sensitive() {
        assert_eq!(chord("command B"), chord("command b"));
        assert_eq!(chord("COMMAND b"), chord("command b"));
    }

    #[test]
    fn a_bare_key_needs_no_modifiers() {
        let c = chord("f1");
        assert!(c.modifiers.is_empty());
        assert_eq!(c.key, Key::Vk(VK_F1));
    }

    #[test]
    fn modifiers_accumulate() {
        assert_eq!(
            chord("option shift .").modifiers,
            mods(false, true, true, false)
        );
    }

    #[test]
    fn windows_native_modifiers_are_accepted() {
        assert_eq!(chord("win r").modifiers, mods(false, false, false, true));
        assert_eq!(
            chord("ctrl alt del").modifiers,
            mods(true, true, false, false)
        );
    }

    /// Both map to Ctrl, so the user has to be told the chord is not what the
    /// config asked for.
    #[test]
    fn command_plus_control_collapses_with_a_warning() {
        let (c, warnings) =
            parse_chord_for("command control +", crate::model::Platform::Windows).unwrap();
        assert_eq!(c.modifiers, mods(true, false, false, false));
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn primary_modifier_maps_per_platform() {
        use crate::model::Platform;
        for alias in ["primary", "mod", "command", "cmd"] {
            let (win_c, _) = parse_chord_for(&format!("{alias} c"), Platform::Windows).unwrap();
            assert_eq!(win_c.modifiers, mods(true, false, false, false));
            let (lin_c, _) = parse_chord_for(&format!("{alias} c"), Platform::Linux).unwrap();
            assert_eq!(lin_c.modifiers, mods(true, false, false, false));
            let (mac_c, _) = parse_chord_for(&format!("{alias} c"), Platform::MacOS).unwrap();
            assert_eq!(mac_c.modifiers, mods(false, false, false, true));
        }

        let (mac_both, mac_warn) = parse_chord_for("command control c", Platform::MacOS).unwrap();
        assert_eq!(mac_both.modifiers, mods(true, false, false, true));
        assert!(mac_warn.is_empty());

        let (cocoa_mac, cocoa_mac_warn) =
            Modifiers::from_cocoa_for((1 << 18) | (1 << 20), Platform::MacOS);
        assert_eq!(cocoa_mac, mods(true, false, false, true));
        assert!(cocoa_mac_warn.is_empty());

        let (cocoa_win, cocoa_win_warn) =
            Modifiers::from_cocoa_for((1 << 18) | (1 << 20), Platform::Windows);
        assert_eq!(cocoa_win, mods(true, false, false, false));
        assert_eq!(cocoa_win_warn.len(), 1);
    }

    #[test]
    fn mac_delete_is_backspace_and_del_is_forward_delete() {
        assert_eq!(chord("delete").key, Key::Vk(VK_BACK));
        assert_eq!(chord("del").key, Key::Vk(VK_DELETE));
    }

    #[test]
    fn f_keys_run_to_f24() {
        assert_eq!(chord("f20").key, Key::Vk(VK_F1 + 19));
        assert_eq!(chord("f24").key, Key::Vk(VK_F1 + 23));
        assert!(parse_chord("f25").is_err());
    }

    #[test]
    fn numpad_resolves_immediately() {
        assert_eq!(chord("option numpad /").key, Key::Vk(VK_DIVIDE));
        assert_eq!(chord("numpad 7").key, Key::Vk(VK_NUMPAD0 + 7));
        assert_eq!(
            parse_chord("numpad z"),
            Err(KeyComboError::NotOnNumpad("z".into()))
        );
    }

    #[test]
    fn hex_codes_are_mac_key_codes() {
        // 0x74 is kVK_PageUp, the example from PopClip's own documentation.
        assert_eq!(chord("0x74").key, Key::Vk(VK_PRIOR));
    }

    #[test]
    fn ansi_key_codes_become_characters_for_layout_resolution() {
        // kVK_ANSI_A. Not VK 'A': on a French layout that physical key is Q.
        assert_eq!(mac_key_code(0x00).unwrap(), Key::Char('a'));
        assert_eq!(mac_key_code(0x18).unwrap(), Key::Char('='));
    }

    #[test]
    fn naming_a_modifier_as_the_key_is_an_error() {
        assert_eq!(
            mac_key_code(0x37),
            Err(KeyComboError::ModifierAsKey("command"))
        );
    }

    #[test]
    fn key_codes_with_no_windows_equivalent_are_reported() {
        assert_eq!(
            mac_key_code(0x47),
            Err(KeyComboError::UnmappedKeyCode(0x47))
        );
    }

    #[test]
    fn unknown_modifiers_and_keys_are_rejected() {
        assert_eq!(
            parse_chord("hyper b"),
            Err(KeyComboError::UnknownModifier("hyper".into()))
        );
        assert_eq!(
            parse_chord("command nope"),
            Err(KeyComboError::UnknownKey("nope".into()))
        );
        assert_eq!(parse_chord("   "), Err(KeyComboError::Empty));
    }

    #[test]
    fn wait_steps_parse_as_delays() {
        assert_eq!(
            parse_step("wait 50").unwrap().0,
            KeyStep::Wait(Duration::from_millis(50))
        );
        assert!(matches!(parse_step("wait"), Err(KeyComboError::BadWait(_))));
    }

    /// `wait` is only a delay when it stands alone; it is also a perfectly good
    /// key name prefix.
    #[test]
    fn wait_needs_a_word_boundary() {
        assert!(matches!(
            parse_step("waitx"),
            Err(KeyComboError::UnknownKey(_))
        ));
    }

    #[test]
    fn a_sequence_compiles_in_order() {
        let combos = vec![
            KeyCombo::Named("command space".into()),
            KeyCombo::Named("wait 50".into()),
            KeyCombo::Named("command v".into()),
        ];
        let (steps, warnings) = compile(&combos).unwrap();
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[1], KeyStep::Wait(Duration::from_millis(50)));
        assert!(warnings.is_empty());
    }

    /// One bad step fails the whole action; see `compile`.
    #[test]
    fn a_broken_step_fails_the_sequence() {
        let combos = vec![
            KeyCombo::Named("command v".into()),
            KeyCombo::Named("command nope".into()),
        ];
        assert!(compile(&combos).is_err());
    }

    #[test]
    fn the_legacy_plist_form_carries_cocoa_modifiers() {
        // kVK_Delete with ⌘ held: the official Delete extension.
        let combos = vec![KeyCombo::MacKeyCode {
            key_code: 51,
            modifiers: 1 << 20,
        }];
        let (steps, _) = compile(&combos).unwrap();
        let expected_mods = if cfg!(target_os = "macos") {
            mods(false, false, false, true)
        } else {
            mods(true, false, false, false)
        };
        assert_eq!(
            steps[0],
            KeyStep::Press(Chord {
                modifiers: expected_mods,
                key: Key::Vk(VK_BACK),
            })
        );
    }

    #[test]
    fn cocoa_masks_ignore_state_only_flags() {
        // Caps lock and the numeric-keypad flag describe the keyboard, not the
        // chord.
        let (m, warnings) = Modifiers::from_cocoa((1 << 16) | (1 << 21) | (1 << 17));
        assert_eq!(m, mods(false, false, true, false));
        assert!(warnings.is_empty());
    }

    #[test]
    fn us_layout_infers_shift_for_shifted_characters() {
        assert_eq!(us_layout('='), Some((VK_OEM_PLUS, false)));
        assert_eq!(us_layout('+'), Some((VK_OEM_PLUS, true)));
        assert_eq!(us_layout('b'), Some((b'B' as u16, false)));
        assert_eq!(us_layout('中'), None);
    }
}
