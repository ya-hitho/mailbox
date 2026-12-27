//! The Linux desktop system keys: the keys the desktop takes before any app sees them, and the
//! keys that type a character there.

use crate::key::{Chord, Key, Mods, Named, Sequence};

/// The keys the Linux desktops share besides Super: switch and close windows, the window menu,
/// the session's end, the virtual terminals.
const LINUX: &[&str] = &[
    "Alt+Tab",
    "Alt+Shift+Tab",
    "Alt+F4",
    "Alt+Space",
    "Ctrl+Alt+Delete",
    "Ctrl+Alt+Backspace",
    "Ctrl+Alt+F1",
    "Ctrl+Alt+F2",
    "Ctrl+Alt+F3",
    "Ctrl+Alt+F4",
    "Ctrl+Alt+F5",
    "Ctrl+Alt+F6",
    "Ctrl+Alt+F7",
    "Ctrl+Alt+F8",
    "Ctrl+Alt+F9",
    "Ctrl+Alt+F10",
    "Ctrl+Alt+F11",
    "Ctrl+Alt+F12",
];

/// The system takes one of the presses of `keys`.
pub fn takes(keys: &Sequence) -> bool {
    keys.chords().iter().any(|&chord| takes_press(chord))
}

fn takes_press(chord: Chord) -> bool {
    // Super belongs to the desktop (window tiling, Hyprland's and GNOME's own keys).
    if chord.mods.contains(Mods::META) {
        return true;
    }
    let press = Sequence::single(chord);
    LINUX.iter().any(|text| {
        Sequence::parse(text)
            .expect("a system key parses")
            .same_press(&press)
    })
}

/// The press types a character in a text field: a printable key or Space with no Ctrl, Alt or
/// Meta.
pub fn types_text(chord: Chord) -> bool {
    let typing = matches!(chord.key, Key::Char(_) | Key::Named(Named::Space));
    let mods = chord.mods.without(Mods::SHIFT);
    typing && mods.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &str) -> Chord {
        Sequence::parse(text).unwrap().chords()[0]
    }

    #[test]
    fn every_system_key_parses() {
        for text in LINUX {
            assert!(Sequence::parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn each_system_takes_its_own_keys() {
        let seq = |text| Sequence::parse(text).unwrap();
        assert!(takes(&seq("Meta+Return")));
        assert!(takes(&seq("G,Alt+F4")), "a later step counts too");
        assert!(!takes(&seq("Ctrl+Shift+Q")));
        assert!(!takes(&seq("Ctrl+Shift+L")));
    }

    #[test]
    fn alt_types_nothing() {
        assert!(!types_text(press("Alt+S")));
        assert!(types_text(press("Shift+A")));
        assert!(!types_text(press("Ctrl+Alt+S")));
    }
}
