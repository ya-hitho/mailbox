//! Keymap dispatch for Rune key events.
//!
//! The keymap crate owns the bindings and sequences. Here a Rune key event becomes a keymap
//! chord, and the active scopes decide which action a chord (or a two-step sequence) runs.

use mailbox_keymap::{ActionDef, ACTIONS, Chord, Key as MapKey, Keymap, Mods as MapMods, Named, Scope};

/// The keymap and the incomplete sequence of a multi-step key.
pub struct Dispatcher {
    map: Keymap,
    steps: Vec<Chord>,
}

/// What a key press did in the keymap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dispatch {
    /// A complete key ran this action.
    Action(String),
    /// The press is the first step of a longer sequence.
    Pending,
    /// No binding matched.
    None,
}

impl Default for Dispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Dispatcher {
    pub fn new() -> Self {
        Self {
            map: Keymap::new(),
            steps: Vec::new(),
        }
    }

    /// Loads the saved preset and the person's own keys.
    pub fn load(preset: &str, saved: &str) -> Self {
        Self {
            map: Keymap::load(preset, saved),
            steps: Vec::new(),
        }
    }

    pub fn map(&self) -> &Keymap {
        &self.map
    }

    pub fn clear_steps(&mut self) {
        self.steps.clear();
    }

    pub fn has_steps(&self) -> bool {
        !self.steps.is_empty()
    }

    /// Feeds one press. `scopes` are the places that have the keys now (App is not needed).
    pub fn press(&mut self, chord: Chord, scopes: &[Scope]) -> Dispatch {
        let mut pending = None;
        let mut exact = None;
        for binding in self.map.bindings() {
            let Some(def) = action_def(binding.action) else {
                continue;
            };
            if !def.scopes.iter().any(|scope| scopes.contains(scope)) {
                continue;
            }
            let chords = binding.keys.chords();
            if chords.len() <= self.steps.len() {
                continue;
            }
            let prefix_matches = self
                .steps
                .iter()
                .zip(chords.iter())
                .all(|(step, chord)| step.same_press(*chord));
            if !prefix_matches {
                continue;
            }
            let at = self.steps.len();
            if chords[at].same_press(chord) {
                if chords.len() == at + 1 {
                    exact = Some(binding.action.to_owned());
                    break;
                }
                pending = Some(());
            }
        }
        if let Some(action) = exact {
            self.steps.clear();
            return Dispatch::Action(action);
        }
        if pending.is_some() {
            self.steps.push(chord);
            return Dispatch::Pending;
        }
        // A wrong second press cancels the sequence and is tried as a fresh press.
        if !self.steps.is_empty() {
            self.steps.clear();
            return self.press(chord, scopes);
        }
        Dispatch::None
    }
}

fn action_def(id: &str) -> Option<&'static ActionDef> {
    ACTIONS.iter().find(|def| def.id == id)
}

/// The keymap chord of a Rune key event.
pub fn chord_from_event(event: &rune::KeyEvent) -> Option<Chord> {
    let mut mods = MapMods::NONE;
    if event.mods.cmd || event.mods.ctrl {
        mods = mods.with(MapMods::CTRL);
    }
    if event.mods.alt {
        mods = mods.with(MapMods::ALT);
    }
    if event.mods.shift {
        mods = mods.with(MapMods::SHIFT);
    }
    if event.mods.logo {
        mods = mods.with(MapMods::META);
    }
    let key = match &event.key {
        rune::Key::Text(text) => {
            if text == " " || text == "Space" {
                MapKey::Named(Named::Space)
            } else {
                let mut chars = text.chars();
                let ch = chars.next()?;
                if chars.next().is_some() {
                    return None;
                }
                MapKey::Char(ch.to_ascii_uppercase())
            }
        }
        rune::Key::Command(ch) => {
            mods = mods.with(MapMods::CTRL);
            MapKey::Char(ch.to_ascii_uppercase())
        }
        rune::Key::Enter => MapKey::Named(Named::Enter),
        rune::Key::Escape => MapKey::Named(Named::Esc),
        rune::Key::Tab => MapKey::Named(Named::Tab),
        rune::Key::Backspace => MapKey::Named(Named::Backspace),
        rune::Key::Insert => MapKey::Named(Named::Insert),
        rune::Key::Delete => MapKey::Named(Named::Delete),
        rune::Key::Home => MapKey::Named(Named::Home),
        rune::Key::End => MapKey::Named(Named::End),
        rune::Key::PageUp => MapKey::Named(Named::PageUp),
        rune::Key::PageDown => MapKey::Named(Named::PageDown),
        rune::Key::Left => MapKey::Named(Named::Left),
        rune::Key::Up => MapKey::Named(Named::Up),
        rune::Key::Right => MapKey::Named(Named::Right),
        rune::Key::Down => MapKey::Named(Named::Down),
        rune::Key::ContextMenu => MapKey::Named(Named::Menu),
        rune::Key::Function(number) => MapKey::F(*number),
        _ => return None,
    };
    // Shift Tab arrives as Tab with Shift held; the keymap names it Shift+Tab (Backtab).
    Some(Chord { mods, key })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{KeyEvent, Mods};

    fn press(key: rune::Key, mods: Mods) -> Chord {
        chord_from_event(&KeyEvent { key, mods }).expect("a chord")
    }

    #[test]
    fn single_key_runs_mail_action() {
        let mut map = Dispatcher::load("", "");
        let action = map.press(press(rune::Key::Text("c".into()), Mods::NONE), &[Scope::App, Scope::Mail]);
        assert_eq!(action, Dispatch::Action("mail.compose".into()));
    }

    #[test]
    fn command_key_uses_ctrl() {
        let mut map = Dispatcher::load("", "");
        let action = map.press(press(rune::Key::Command('k'), Mods::CMD), &[Scope::App, Scope::Mail]);
        assert_eq!(action, Dispatch::Action("app.commandPalette".into()));
    }

    #[test]
    fn two_step_sequence_waits_for_second_press() {
        let mut map = Dispatcher::load("", "");
        let first = map.press(press(rune::Key::Text("g".into()), Mods::NONE), &[Scope::App, Scope::Mail]);
        assert_eq!(first, Dispatch::Pending);
        assert!(map.has_steps());
        let second = map.press(press(rune::Key::Text("i".into()), Mods::NONE), &[Scope::App, Scope::Mail]);
        assert_eq!(second, Dispatch::Action("mail.goInbox".into()));
        assert!(!map.has_steps());
    }

    #[test]
    fn scope_limits_actions() {
        let mut map = Dispatcher::load("", "");
        let mail = map.press(press(rune::Key::Text("c".into()), Mods::NONE), &[Scope::App]);
        assert_eq!(mail, Dispatch::None);
        let calendar = map.press(press(rune::Key::Text("t".into()), Mods::NONE), &[Scope::App, Scope::Calendar]);
        assert_eq!(calendar, Dispatch::Action("calendar.today".into()));
    }

    #[test]
    fn saved_key_replaces_preset() {
        let mut map = Dispatcher::load("", "[{\"action\":\"mail.archive\",\"keys\":\"Y\"}]");
        let y = map.press(press(rune::Key::Text("y".into()), Mods::NONE), &[Scope::App, Scope::Mail]);
        assert_eq!(y, Dispatch::Action("mail.archive".into()));
    }

    #[test]
    fn shifted_letter_does_not_match_plain_key() {
        let mut map = Dispatcher::load("", "");
        let action = map.press(press(rune::Key::Text("c".into()), Mods::SHIFT), &[Scope::App, Scope::Mail]);
        assert_eq!(action, Dispatch::None);
    }
}
