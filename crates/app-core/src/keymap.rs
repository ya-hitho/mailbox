//! Toolkit-free keymap dispatch, recording and undo state.
//!
//! QML reads a [`KeymapState`] snapshot and sends the same key and action calls that
//! `KeymapEngine` exposed before; Rune will call the same methods when its keyboard layer lands.

use mailbox_keymap::{
    Keymap, Sequence, add_json, check_json, press_json, press_text, problems_json, refusal_json,
    table_json,
};

/// What the UI shows after a keymap change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapState {
    /// Every action's keys, as JSON (`mailbox_keymap::table_json`).
    pub table: String,
    /// The person's own keys in the saved form; empty for none.
    pub saved: String,
    /// The chosen preset as the app saves it; empty for none chosen.
    pub saved_preset: String,
    /// Whether the last act can be undone.
    pub can_undo: bool,
}

/// One keymap session: the current map plus the copy that undo restores.
#[derive(Debug, Clone)]
pub struct KeymapSession {
    map: Keymap,
    before: Option<Keymap>,
}

impl Default for KeymapSession {
    fn default() -> Self {
        Self::new()
    }
}

impl KeymapSession {
    pub fn new() -> Self {
        Self {
            map: Keymap::new(),
            before: None,
        }
    }

    pub fn state(&self) -> KeymapState {
        KeymapState {
            table: table_json(&self.map),
            saved: self.map.saved(),
            saved_preset: self.map.saved_preset().to_owned(),
            can_undo: self.before.is_some(),
        }
    }

    /// Loads the person's saved preset and keys. A preset this version does not have falls back
    /// to the default; entries that no longer work stay listed in the table's `problems`.
    pub fn load(&mut self, preset: &str, saved: &str) {
        self.map = Keymap::load(preset, saved);
        self.before = None;
    }

    /// The keys of the person's own that work now and would not with the preset `id`.
    pub fn preset_clashes(&self, id: &str) -> String {
        problems_json(&self.map.preset_clashes(id))
    }

    pub fn set_preset(&mut self, id: &str) -> bool {
        let before = self.map.clone();
        if !self.map.set_preset(id) {
            return false;
        }
        self.before = Some(before);
        true
    }

    pub fn add(&mut self, action: &str, keys: &str, replace: bool) -> String {
        let before = self.map.clone();
        let result = self.map.add(action, keys, replace);
        if result.is_ok() {
            self.before = replace.then_some(before);
        }
        add_json(&result)
    }

    pub fn remove(&mut self, action: &str, keys: &str) -> String {
        let before = self.map.clone();
        let result = self.map.remove(action, keys);
        if result.is_ok() {
            self.before = Some(before);
        }
        refusal_json(&result)
    }

    pub fn check(&self, action: &str, keys: &str) -> String {
        let result = self.map.check(action, keys);
        check_json(&result)
    }

    pub fn press_text(&self, key: i32, modifiers: i32) -> String {
        press_json(&press_text(key, modifiers))
    }

    pub fn presses(&self, keys: &str) -> String {
        let presses = Sequence::parse(keys)
            .map(|keys| keys.presses())
            .unwrap_or_default();
        serde_json::to_string(&presses).expect("strings serialize")
    }

    pub fn remove_problem(&mut self, position: i32) -> bool {
        let before = self.map.clone();
        let Ok(position) = usize::try_from(position) else {
            return false;
        };
        if self.map.remove_problem(position).is_none() {
            return false;
        }
        self.before = Some(before);
        true
    }

    pub fn clear_problems(&mut self) {
        let before = self.map.clone();
        self.map.clear_problems();
        self.before = Some(before);
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.before.take() else {
            return false;
        };
        self.map = before;
        true
    }

    pub fn drop_undo(&mut self) {
        self.before = None;
    }

    pub fn clashes(&self, action: &str, keys: &str) -> String {
        let found = match Sequence::parse(keys) {
            Ok(keys) => self.map.clashes(action, &keys),
            Err(_) => Vec::new(),
        };
        serde_json::to_string(&found).expect("clashes serialize")
    }

    pub fn reset(&mut self, action: &str) {
        let before = self.map.clone();
        self.map.reset(action);
        self.before = Some(before);
    }

    pub fn reset_all(&mut self) {
        let before = self.map.clone();
        self.map.reset_all();
        self.before = Some(before);
    }

    pub fn matches(&self, action: &str, key: i32, modifiers: i32) -> bool {
        self.map.matches(action, key, modifiers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_check_undo_and_reset_round_trip() {
        let mut session = KeymapSession::new();
        session.load("", "");
        let added = session.add("mail.archive", "Y", true);
        assert!(added.contains("\"ok\":true"), "{added}");
        assert!(session.state().saved.contains("\"Y\""));
        let clash = session.check("mail.star", "Y");
        assert!(clash.contains("\"ok\":false"), "{clash}");
        assert!(session.state().can_undo);
        assert!(session.undo());
        assert!(!session.state().saved.contains("\"Y\""));
        assert!(!session.state().can_undo);
    }

    #[test]
    fn load_keeps_unreadable_entries_as_problems() {
        let mut session = KeymapSession::new();
        session.load("", "[{\"action\":\"gone.action\",\"keys\":\"Y\"}]");
        let state = session.state();
        assert!(state.table.contains("gone.action"));
        session.clear_problems();
        assert!(session.state().can_undo);
    }
}
