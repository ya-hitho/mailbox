//! Keyboard editor state, host trait, save and recording state.

use mailbox_app_core::keymap::KeymapSession;
use mailbox_ui_rune::Palette;
use rune::{Key, KeyEvent, TextEdit};

use super::data::*;
use super::rules::*;

/// Host state that embeds [`KeyboardState`].
pub trait KeyboardHost: 'static {
    fn keyboard(&self) -> &KeyboardState;
    fn keyboard_mut(&mut self) -> &mut KeyboardState;
    /// Override to persist the preset and saved keys. The default ignores the save.
    fn keyboard_saved(&mut self, _save: KeyboardSave) {}
}

impl KeyboardHost for KeyboardState {
    fn keyboard(&self) -> &KeyboardState {
        self
    }

    fn keyboard_mut(&mut self) -> &mut KeyboardState {
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    active_preset: &'static str,
    bindings: Vec<UserBinding>,
    set_aside: Vec<SetAside>,
    load_problems: Vec<KeyboardProblem>,
}

/// All state held by the Keyboard editor.
pub struct KeyboardState {
    pub active_preset: &'static str,
    pub bindings: Vec<UserBinding>,
    pub set_aside: Vec<SetAside>,
    pub query: TextEdit,
    pub selected_action: Option<&'static str>,
    pub recording: Option<Recording>,
    pub pending_conflict: Option<PendingConflict>,
    pub pending_preset: Option<PresetPrompt>,
    pub preset_menu_open: bool,
    pub pending_reset: Option<ResetPrompt>,
    pub key_search: bool,
    pub key_search_presses: Vec<String>,
    pub waiting_key: Option<Vec<String>>,
    pub load_problems: Vec<KeyboardProblem>,
    pub refusal: Option<KeyboardError>,
    pub record_error: Option<String>,
    pub status: SaveStatus,
    pub dirty: bool,
    pub demo: bool,
    pub load_error: Option<String>,
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardState {
    fn base(demo: bool) -> Self {
        Self {
            active_preset: DEFAULT_PRESET,
            bindings: Vec::new(),
            set_aside: Vec::new(),
            query: TextEdit::new(""),
            selected_action: ACTIONS.first().map(|def| def.id),
            recording: None,
            pending_conflict: None,
            pending_preset: None,
            preset_menu_open: false,
            pending_reset: None,
            key_search: false,
            key_search_presses: Vec::new(),
            waiting_key: None,
            load_problems: Vec::new(),
            refusal: None,
            record_error: None,
            status: SaveStatus::Idle,
            dirty: false,
            demo,
            load_error: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// In-memory state for a profile run.
    pub fn new() -> Self {
        Self::base(false)
    }

    /// Demo fixture for `--demo`: the Mailbox preset with no own keys.
    pub fn demo() -> Self {
        Self::base(true)
    }

    pub fn toggle_preset_menu(&mut self) {
        self.preset_menu_open = !self.preset_menu_open;
    }

    pub fn close_preset_menu(&mut self) {
        self.preset_menu_open = false;
    }

    pub fn active_preset_name(&self) -> &'static str {
        preset_by_id(self.active_preset).map_or("Mailbox", |preset| preset.name)
    }

    pub fn selected_def(&self) -> Option<&'static ActionDef> {
        self.selected_action.and_then(find_action)
    }

    pub fn set_query(&mut self, query: &str) {
        self.query.text = query.to_owned();
        self.apply_filter();
    }

    /// Keep the selected action inside the filtered list.
    pub fn apply_filter(&mut self) {
        let visible = self.visible_actions();
        let still_visible = self
            .selected_action
            .is_some_and(|id| visible.iter().any(|def| def.id == id));
        if !still_visible {
            self.selected_action = visible.first().map(|def| def.id);
        }
    }

    pub fn matches(&self, def: &ActionDef) -> bool {
        if self.key_search {
            if self.key_search_presses.is_empty() {
                return true;
            }
            let target: Vec<String> = self
                .key_search_presses
                .iter()
                .map(|press| canon_key(press))
                .collect();
            return self
                .keys_for(def.id)
                .iter()
                .any(|chip| canon_presses(&chip.keys) == target);
        }
        let query = self.query.text.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let label = def.label.to_lowercase();
        if label.starts_with(&query)
            || label.split_whitespace().any(|word| word.starts_with(&query))
        {
            return true;
        }
        self.keys_for(def.id)
            .iter()
            .any(|chip| hint_of(&chip.keys).to_lowercase().starts_with(&query))
    }

    pub fn visible_actions(&self) -> Vec<&'static ActionDef> {
        KeyboardSection::ALL
            .iter()
            .flat_map(|section| {
                ACTIONS
                    .iter()
                    .filter(move |def| def.section == *section && self.matches(def))
            })
            .collect()
    }

    pub fn visible_sections(&self) -> Vec<(KeyboardSection, Vec<&'static ActionDef>)> {
        KeyboardSection::ALL
            .iter()
            .filter_map(|section| {
                let list: Vec<&'static ActionDef> = ACTIONS
                    .iter()
                    .filter(|def| def.section == *section && self.matches(def))
                    .collect();
                (!list.is_empty()).then_some((*section, list))
            })
            .collect()
    }

    pub fn select_action(&mut self, action: &str) -> bool {
        let Some(def) = find_action(action) else {
            return false;
        };
        if self
            .recording
            .as_ref()
            .is_some_and(|recording| recording.action != def.id)
        {
            self.cancel_recording();
        }
        self.selected_action = Some(def.id);
        true
    }

    /// Move the selection across the visible actions, wrapping at both ends.
    pub fn move_selection(&mut self, delta: isize) {
        let visible = self.visible_actions();
        if visible.is_empty() {
            self.selected_action = None;
            return;
        }
        let at = self
            .selected_action
            .and_then(|id| visible.iter().position(|def| def.id == id))
            .unwrap_or(0) as isize;
        let next = (at + delta).rem_euclid(visible.len() as isize) as usize;
        self.selected_action = Some(visible[next].id);
    }

    /// Built-in keys of the current preset first, then the person's own.
    pub fn keys_for(&self, action: &str) -> Vec<KeyChip> {
        let Some(def) = find_action(action) else {
            return Vec::new();
        };
        let preset = preset_by_id(self.active_preset)
            .or_else(|| preset_by_id(DEFAULT_PRESET))
            .expect("the default preset exists");
        let mut chips: Vec<KeyChip> = preset
            .keys_of(def)
            .iter()
            .map(|keys| KeyChip {
                keys: (*keys).to_owned(),
                built_in: true,
            })
            .collect();
        for binding in self.bindings.iter().filter(|binding| binding.action == action) {
            chips.push(KeyChip {
                keys: binding.keys.clone(),
                built_in: false,
            });
        }
        chips
    }

    pub fn user_bindings_for(&self, action: &str) -> Vec<&UserBinding> {
        self.bindings
            .iter()
            .filter(|binding| binding.action == action)
            .collect()
    }

    /// All clashes `keys` would have on `action` in the current map, worst first.
    pub fn clashes_for(&self, action: &str, keys: &str) -> Vec<Clash> {
        let Some(def) = find_action(action) else {
            return Vec::new();
        };
        let target = canon_presses(keys);
        if target.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        if let Some(preset) = preset_by_id(self.active_preset) {
            for other in ACTIONS {
                for other_keys in preset.keys_of(other) {
                    self.consider_clash(def, &target, keys, other, other_keys, true, &mut found);
                }
            }
        }
        for binding in &self.bindings {
            if let Some(other) = find_action(binding.action) {
                self.consider_clash(
                    def,
                    &target,
                    keys,
                    other,
                    &binding.keys,
                    false,
                    &mut found,
                );
            }
        }
        found.sort_by_key(|clash| (clash.kind, !clash.built_in));
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn consider_clash(
        &self,
        def: &'static ActionDef,
        target: &[String],
        keys: &str,
        other: &'static ActionDef,
        other_keys: &str,
        built_in: bool,
        found: &mut Vec<Clash>,
    ) {
        let other_seq = canon_presses(other_keys);
        if other_seq.as_slice() == target {
            if other.id == def.id {
                return;
            }
        } else if other.id == def.id {
            let shorter = target.len() < other_seq.len() && other_seq.starts_with(target);
            let longer = other_seq.len() < target.len() && target.starts_with(&other_seq);
            if shorter || longer {
                found.push(Clash {
                    kind: ClashKind::Prefix,
                    action: def.id,
                    keys: other_keys.to_owned(),
                    built_in,
                    narrower: false,
                    shorter,
                });
            }
            return;
        }
        if let Some(clash) = clash_between(def, keys, other, other_keys, built_in) {
            found.push(clash);
        }
    }

    /// The rules of `Keymap::check`, with the same order and outcomes.
    pub fn check_keys(&self, action: &str, keys: &str) -> Result<Vec<Clash>, KeyboardError> {
        let Some(def) = find_action(action) else {
            return Err(KeyboardError::UnknownAction(action.to_owned()));
        };
        let presses = parse_presses(keys)?;
        if presses.is_empty() {
            return Err(KeyboardError::EmptyKey);
        }
        if presses.len() > 4 {
            return Err(KeyboardError::TooMany);
        }
        if presses.len() == 1 && RESERVED.iter().any(|key| canon_key(key) == presses[0]) {
            return Err(KeyboardError::Reserved(keys.to_owned()));
        }
        if presses.iter().any(|press| {
            SYSTEM.iter().any(|key| canon_key(key) == *press) || press.starts_with("meta+")
        }) {
            return Err(KeyboardError::System(keys.to_owned()));
        }
        if presses.len() > 1 && def.scopes.iter().all(|scope| !scope.takes_steps()) {
            return Err(KeyboardError::OneStepOnly {
                action: def.id.to_owned(),
                key: keys.to_owned(),
            });
        }
        if press_types_text(&presses[0]) && def.scopes.iter().all(|scope| scope.types_text()) {
            return Err(KeyboardError::TypesText(keys.to_owned()));
        }
        let target = canon_presses(keys);
        for binding in self.bindings.iter().filter(|binding| binding.action == def.id) {
            if canon_presses(&binding.keys) == target {
                return Err(KeyboardError::Duplicate {
                    action: def.id.to_owned(),
                    key: keys.to_owned(),
                });
            }
        }
        for other in ACTIONS {
            let Some(preset) = preset_by_id(self.active_preset) else {
                break;
            };
            for other_keys in preset.keys_of(other) {
                if other.id == def.id && canon_presses(other_keys) == target {
                    return Err(KeyboardError::Duplicate {
                        action: def.id.to_owned(),
                        key: keys.to_owned(),
                    });
                }
            }
        }
        let clashes = self.clashes_for(def.id, keys);
        if clashes.iter().any(Clash::blocks) {
            let blocking = clashes.into_iter().filter(Clash::blocks).collect();
            Err(KeyboardError::Clashes {
                key: keys.to_owned(),
                clashes: blocking,
            })
        } else {
            Ok(clashes)
        }
    }

    pub fn start_recording(&mut self) -> bool {
        let action = self
            .selected_action
            .or_else(|| self.visible_actions().first().map(|def| def.id))
            .or_else(|| ACTIONS.first().map(|def| def.id));
        match action {
            Some(action) => self.start_recording_for(action),
            None => false,
        }
    }

    pub fn start_recording_for(&mut self, action: &str) -> bool {
        let Some(def) = find_action(action) else {
            let error = KeyboardError::UnknownAction(action.to_owned());
            self.record_error = Some(error.message());
            self.refusal = Some(error);
            return false;
        };
        if self
            .recording
            .as_ref()
            .is_some_and(|recording| recording.action == def.id)
        {
            return false;
        }
        self.selected_action = Some(def.id);
        let initial: Vec<String> = self.waiting_key.take().unwrap_or_default();
        self.recording = Some(Recording {
            action: def.id,
            presses: initial.into_iter().take(4).collect(),
        });
        self.pending_conflict = None;
        self.key_search = false;
        self.key_search_presses.clear();
        self.refusal = None;
        self.record_error = None;
        true
    }

    pub fn record_press(&mut self, press: &str) -> bool {
        let press = press.trim();
        if press.is_empty() || press.contains(',') {
            return false;
        }
        let Some(recording) = self.recording.as_mut() else {
            return false;
        };
        if recording.presses.len() >= 4 {
            return false;
        }
        recording.presses.push(press.to_owned());
        self.pending_conflict = None;
        self.record_error = None;
        self.refusal = None;
        true
    }

    pub fn backspace_recording(&mut self) -> bool {
        self.recording
            .as_mut()
            .is_some_and(|recording| recording.presses.pop().is_some())
    }

    pub fn cancel_recording(&mut self) -> Option<&'static str> {
        let recording = self.recording.take();
        self.pending_conflict = None;
        self.record_error = None;
        self.refusal = None;
        recording.map(|recording| recording.action)
    }

    pub fn commit_recording(&mut self) -> Result<(), KeyboardError> {
        let Some(recording) = self.recording.clone() else {
            return Err(KeyboardError::NotRecording);
        };
        if recording.presses.is_empty() {
            let error = KeyboardError::EmptyKey;
            self.record_error = Some(error.message());
            self.refusal = Some(error.clone());
            return Err(error);
        }
        let keys = recording.presses.join(",");
        match self.check_keys(recording.action, &keys) {
            Ok(_) => {
                self.push_undo();
                self.bindings.push(UserBinding {
                    action: recording.action,
                    keys,
                });
                self.recording = None;
                self.pending_conflict = None;
                self.refusal = None;
                self.record_error = None;
                self.mark_dirty();
                Ok(())
            }
            Err(error) => {
                let offer = match &error {
                    KeyboardError::Clashes { clashes, .. }
                        if !clashes.is_empty()
                            && clashes
                                .iter()
                                .all(|clash| clash.blocks() && !clash.built_in && clash.action != recording.action) =>
                    {
                        Some(if clashes.len() > 1 {
                            ConflictOffer::ReplaceThem
                        } else if clashes[0].kind == ClashKind::Conflict {
                            ConflictOffer::MoveHere
                        } else {
                            ConflictOffer::ReplaceIt
                        })
                    }
                    _ => None,
                };
                if let Some(offer) = offer {
                    let clashes = match &error {
                        KeyboardError::Clashes { clashes, .. } => clashes.clone(),
                        _ => Vec::new(),
                    };
                    self.pending_conflict = Some(PendingConflict {
                        action: recording.action,
                        keys,
                        clashes,
                        offer,
                    });
                } else {
                    self.pending_conflict = None;
                    if let Some(recording) = self.recording.as_mut() {
                        recording.presses.clear();
                    }
                }
                self.record_error = Some(error.message());
                self.refusal = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Resolves the pending conflict with the chosen offer.
    pub fn resolve_conflict(&mut self, choice: ConflictOffer) -> Result<ConflictOutcome, KeyboardError> {
        let pending = self
            .pending_conflict
            .clone()
            .ok_or(KeyboardError::NoConflict)?;
        if choice != pending.offer {
            return Err(KeyboardError::NoConflict);
        }
        if !find_action(pending.action).is_some_and(|def| def.id == pending.action) {
            self.pending_conflict = None;
            return Err(KeyboardError::UnknownAction(pending.action.to_owned()));
        }
        let targets: Vec<(String, Vec<String>)> = pending
            .clashes
            .iter()
            .map(|clash| (clash.action.to_owned(), canon_presses(&clash.keys)))
            .collect();
        self.push_undo();
        let mut removed = Vec::new();
        let mut remaining = Vec::with_capacity(self.bindings.len());
        for binding in self.bindings.drain(..) {
            let matches = targets.iter().any(|(action, presses)| {
                *action == binding.action && *presses == canon_presses(&binding.keys)
            });
            if matches {
                removed.push(binding);
            } else {
                remaining.push(binding);
            }
        }
        self.bindings = remaining;
        let mut moved_aside = Vec::new();
        if choice == ConflictOffer::MoveHere {
            // Replacing an old action's key can be undone before the old binding is dropped.
            for binding in removed.clone() {
                let entry = SetAside {
                    action: binding.action,
                    keys: binding.keys,
                    blocked_by: pending.action,
                    blocked_keys: pending.keys.clone(),
                };
                moved_aside.push(entry.clone());
                self.set_aside.push(entry);
            }
        }
        self.bindings.push(UserBinding {
            action: pending.action,
            keys: pending.keys.clone(),
        });
        self.recording = None;
        self.pending_conflict = None;
        self.refusal = None;
        self.record_error = None;
        self.mark_dirty();
        Ok(ConflictOutcome {
            action: pending.action,
            keys: pending.keys,
            offer: choice,
            removed,
            moved_aside,
        })
    }

    pub fn accept_conflict(&mut self) -> Result<ConflictOutcome, KeyboardError> {
        let offer = self
            .pending_conflict
            .as_ref()
            .map(|pending| pending.offer)
            .ok_or(KeyboardError::NoConflict)?;
        self.resolve_conflict(offer)
    }

    pub fn move_conflict(&mut self) -> Result<ConflictOutcome, KeyboardError> {
        self.resolve_conflict(ConflictOffer::MoveHere)
    }

    pub fn replace_conflict(&mut self) -> Result<ConflictOutcome, KeyboardError> {
        self.resolve_conflict(ConflictOffer::ReplaceIt)
    }

    pub fn replace_all_conflicts(&mut self) -> Result<ConflictOutcome, KeyboardError> {
        self.resolve_conflict(ConflictOffer::ReplaceThem)
    }

    pub fn cancel_conflict(&mut self) -> bool {
        let pending = self.pending_conflict.take().is_some();
        if pending {
            self.cancel_recording();
        }
        pending
    }

    /// Prompt text for the open recorder.
    pub fn recording_prompt(&self) -> Option<String> {
        let recording = self.recording.as_ref()?;
        let action = action_label(recording.action);
        if let Some(pending) = &self.pending_conflict {
            return Some(format!(
                "{} is already your key for {}. Press Enter to {}, Esc to cancel.",
                display_key(&pending.keys),
                pending
                    .clashes
                    .first()
                    .map_or("another action", |clash| action_label(clash.action)),
                pending.offer.label().to_lowercase()
            ));
        }
        if recording.presses.is_empty() {
            Some(format!(
                "Press a key for {action}. Press Enter to keep, Esc to cancel."
            ))
        } else {
            Some(format!(
                "{} then Enter. Backspace removes the last press.",
                recording.presses.join(" then ")
            ))
        }
    }

    /// Prompt for a pending conflict offer, if one is open.
    pub fn conflict_prompt(&self) -> Option<String> {
        let pending = self.pending_conflict.as_ref()?;
        let action = action_label(pending.action);
        let key = display_key(&pending.keys);
        let names: Vec<&str> = pending
            .clashes
            .iter()
            .map(|clash| action_label(clash.action))
            .collect();
        Some(format!(
            "{key} is already your key for {}. Choose {} for {action}.",
            names.join(", "),
            pending.offer.label().to_lowercase()
        ))
    }

    /// Route a key event to the open recorder, key search or waiting key.
    pub fn handle_key(&mut self, event: &KeyEvent) -> bool {
        if self.recording.is_some() {
            match &event.key {
                Key::Escape => {
                    self.cancel_recording();
                    return true;
                }
                Key::Enter => {
                    if self.pending_conflict.is_some() {
                        let _ = self.accept_conflict();
                    } else {
                        let _ = self.commit_recording();
                    }
                    return true;
                }
                Key::Backspace => {
                    self.backspace_recording();
                    return true;
                }
                Key::Tab => {
                    self.record_error =
                        Some("Tab moves between controls. Press another key.".into());
                    return true;
                }
                _ => {}
            }
            match press_from_event(event) {
                Some(press) => {
                    if !self.record_press(&press) {
                        self.record_error = Some(
                            "A key can have four presses at most. Press Enter to keep these keys."
                                .into(),
                        );
                    }
                }
                None => {
                    self.record_error =
                        Some("Mailbox cannot use this key. Press another key.".into());
                }
            }
            return true;
        }
        if self.key_search {
            match &event.key {
                Key::Escape => {
                    self.set_key_search(false);
                    return true;
                }
                Key::Backspace => {
                    self.backspace_key_search();
                    return true;
                }
                _ => {}
            }
            match press_from_event(event) {
                Some(press) => {
                    if !self.add_key_search_press(&press) {
                        self.record_error =
                            Some("A key can have four presses at most.".into());
                    }
                }
                None => {
                    self.record_error =
                        Some("Mailbox cannot use this key. Press another key.".into());
                }
            }
            return true;
        }
        if self.waiting_key.is_some() && matches!(&event.key, Key::Escape) {
            self.clear_waiting();
            return true;
        }
        false
    }

    /// Turns the search field into a recorder of pressed keys.
    pub fn set_key_search(&mut self, on: bool) -> bool {
        if self.key_search == on {
            return false;
        }
        self.key_search = on;
        self.key_search_presses.clear();
        if on {
            self.cancel_recording();
            self.waiting_key = None;
            self.record_error = None;
            self.refusal = None;
        }
        self.apply_filter();
        true
    }

    pub fn add_key_search_press(&mut self, press: &str) -> bool {
        if !self.key_search {
            return false;
        }
        let press = press.trim();
        if press.is_empty() || press.contains(',') {
            return false;
        }
        if self.key_search_presses.len() >= 4 {
            return false;
        }
        self.key_search_presses.push(press.to_owned());
        self.record_error = None;
        self.apply_filter();
        true
    }

    pub fn backspace_key_search(&mut self) -> bool {
        if self.key_search_presses.pop().is_none() {
            return false;
        }
        self.apply_filter();
        true
    }

    pub fn key_search_query(&self) -> String {
        self.key_search_presses.join(",")
    }

    pub fn clear_search(&mut self) -> bool {
        let mut changed = false;
        if self.key_search && self.visible_actions().is_empty() && !self.key_search_presses.is_empty() {
            self.waiting_key = Some(self.key_search_presses.clone());
            changed = true;
        }
        if self.key_search {
            self.key_search = false;
            changed = true;
        }
        self.key_search_presses.clear();
        if !self.query.text.is_empty() {
            self.query.text.clear();
            changed = true;
        }
        self.apply_filter();
        changed
    }

    pub fn clear_waiting(&mut self) -> bool {
        self.waiting_key.take().is_some()
    }

    pub fn waiting_keys(&self) -> Option<&[String]> {
        self.waiting_key.as_deref()
    }

    /// Switch preset. Own keys that clash with a new built-in key are set aside, not lost.
    pub fn apply_preset(&mut self, id: &str) -> bool {
        let Some(preset) = preset_by_id(id) else {
            return false;
        };
        if self.active_preset == preset.id {
            return false;
        }
        self.push_undo();
        self.active_preset = preset.id;
        let all: Vec<UserBinding> = self
            .bindings
            .drain(..)
            .chain(self.set_aside.drain(..).map(|entry| UserBinding {
                action: entry.action,
                keys: entry.keys,
            }))
            .collect();
        let mut working: Vec<UserBinding> = Vec::new();
        let mut aside: Vec<SetAside> = Vec::new();
        for binding in all {
            if working.iter().any(|kept| {
                kept.action == binding.action
                    && canon_presses(&kept.keys) == canon_presses(&binding.keys)
            }) {
                continue;
            }
            match blocking_clash_with(&binding, &working, preset) {
                Some(clash) => aside.push(SetAside {
                    action: binding.action,
                    keys: binding.keys,
                    blocked_by: clash.action,
                    blocked_keys: clash.keys,
                }),
                None => working.push(binding),
            }
        }
        self.bindings = working;
        self.set_aside = aside;
        self.pending_preset = None;
        self.cancel_recording();
        self.refusal = None;
        self.record_error = None;
        self.mark_dirty();
        true
    }

    /// Own keys that switching to `id` would set aside.
    pub fn preset_clashes(&self, id: &str) -> Vec<SetAside> {
        let Some(preset) = preset_by_id(id) else {
            return Vec::new();
        };
        let mut working: Vec<UserBinding> = Vec::new();
        let mut aside = Vec::new();
        for binding in &self.bindings {
            match blocking_clash_with(binding, &working, preset) {
                Some(clash) => aside.push(SetAside {
                    action: binding.action,
                    keys: binding.keys.clone(),
                    blocked_by: clash.action,
                    blocked_keys: clash.keys,
                }),
                None => working.push(binding.clone()),
            }
        }
        aside
    }

    /// Selects a preset. A clash opens the preset dialog instead of applying it at once.
    pub fn choose_preset(&mut self, id: &str) -> bool {
        let Some(preset) = preset_by_id(id) else {
            return false;
        };
        if self.active_preset == preset.id {
            return false;
        }
        let clashes = self.preset_clashes(id);
        if clashes.is_empty() {
            self.pending_preset = None;
            return self.apply_preset(id);
        }
        self.pending_preset = Some(PresetPrompt {
            preset: preset.id,
            clashes,
        });
        self.cancel_recording();
        true
    }

    /// Confirms the open preset switch dialog and applies the preset.
    pub fn confirm_preset(&mut self) -> bool {
        let Some(prompt) = self.pending_preset.take() else {
            return false;
        };
        self.apply_preset(prompt.preset)
    }

    pub fn cancel_preset(&mut self) -> bool {
        self.pending_preset.take().is_some()
    }

    pub fn remove_user_binding(&mut self, action: &str, keys: &str) -> bool {
        let target = canon_presses(keys);
        let Some(index) = self
            .bindings
            .iter()
            .position(|binding| binding.action == action && canon_presses(&binding.keys) == target)
        else {
            return false;
        };
        self.push_undo();
        self.bindings.remove(index);
        self.mark_dirty();
        true
    }

    pub fn has_customizations(&self) -> bool {
        self.active_preset != DEFAULT_PRESET
            || !self.bindings.is_empty()
            || !self.set_aside.is_empty()
            || !self.load_problems.is_empty()
    }

    /// Every problem line: saved keys that did not load, then keys set aside.
    pub fn keyboard_problems(&self) -> Vec<KeyboardProblem> {
        let mut problems = self.load_problems.clone();
        for entry in &self.set_aside {
            problems.push(KeyboardProblem {
                action: entry.action.to_owned(),
                keys: entry.keys.clone(),
                reason: ProblemReason::Aside,
                blocked_by: Some(entry.blocked_by.to_owned()),
                blocked_keys: entry.blocked_keys.clone(),
            });
        }
        problems
    }

    pub fn problem_kind(&self) -> ProblemKind {
        let problems = self.keyboard_problems();
        let aside = problems.iter().filter(|problem| problem.is_aside()).count();
        if aside == 0 {
            ProblemKind::Load
        } else if aside == problems.len() {
            ProblemKind::Aside
        } else {
            ProblemKind::Mixed
        }
    }

    pub fn whole_problem(&self) -> bool {
        self.load_problems.len() == 1
            && self.set_aside.is_empty()
            && self.load_problems[0].reason == ProblemReason::Unreadable
    }

    /// Removes one problem line. The action's own binding stays when the problem is not that
    /// binding.
    pub fn remove_problem_at(&mut self, position: usize) -> bool {
        let load_len = self.load_problems.len();
        if position < load_len {
            self.push_undo();
            self.load_problems.remove(position);
        } else {
            let aside_at = position - load_len;
            if aside_at >= self.set_aside.len() {
                return false;
            }
            self.push_undo();
            self.set_aside.remove(aside_at);
        }
        self.cancel_recording();
        self.refusal = None;
        self.record_error = None;
        self.mark_dirty();
        true
    }

    pub fn clear_problems(&mut self) -> bool {
        if self.load_problems.is_empty() && self.set_aside.is_empty() {
            return false;
        }
        self.push_undo();
        self.load_problems.clear();
        self.set_aside.clear();
        self.cancel_recording();
        self.refusal = None;
        self.record_error = None;
        self.mark_dirty();
        true
    }

    /// The keys Reset all would remove, for its confirmation dialog.
    pub fn reset_entries(&self) -> Vec<ResetEntry> {
        let mut entries: Vec<ResetEntry> = self
            .bindings
            .iter()
            .map(|binding| ResetEntry {
                action: binding.action.to_owned(),
                keys: binding.keys.clone(),
                kind: ResetEntryKind::Own,
            })
            .collect();
        for problem in &self.load_problems {
            entries.push(ResetEntry {
                action: problem.action.clone(),
                keys: problem.keys.clone(),
                kind: match problem.reason {
                    ProblemReason::UnknownAction => ResetEntryKind::UnknownAction,
                    _ => ResetEntryKind::Load,
                },
            });
        }
        for entry in &self.set_aside {
            entries.push(ResetEntry {
                action: entry.action.to_owned(),
                keys: entry.keys.clone(),
                kind: ResetEntryKind::Aside,
            });
        }
        entries
    }

    pub fn request_reset(&mut self) -> bool {
        if !self.has_customizations() {
            self.refusal = None;
            self.record_error = None;
            self.cancel_recording();
            return false;
        }
        if self.whole_problem() {
            self.pending_reset = Some(ResetPrompt {
                entries: Vec::new(),
                unreadable: true,
            });
        } else {
            self.pending_reset = Some(ResetPrompt {
                entries: self.reset_entries(),
                unreadable: false,
            });
        }
        self.cancel_recording();
        true
    }

    pub fn confirm_reset(&mut self) -> bool {
        if self.pending_reset.take().is_none() {
            return false;
        }
        self.reset_to_default()
    }

    pub fn cancel_reset(&mut self) -> bool {
        self.pending_reset.take().is_some()
    }

    pub fn reset_to_default(&mut self) -> bool {
        if !self.has_customizations() {
            self.refusal = None;
            self.record_error = None;
            self.cancel_recording();
            return false;
        }
        self.push_undo();
        self.active_preset = DEFAULT_PRESET;
        self.bindings.clear();
        self.set_aside.clear();
        self.load_problems.clear();
        self.pending_reset = None;
        self.pending_preset = None;
        self.waiting_key = None;
        self.cancel_recording();
        self.refusal = None;
        self.record_error = None;
        self.mark_dirty();
        true
    }

    /// Loads a saved preset and key list, keeping entries that cannot load as problems.
    pub fn load_saved(&mut self, preset: &str, saved: &str) {
        self.active_preset = preset_by_id(preset).map_or(DEFAULT_PRESET, |preset| preset.id);
        self.bindings.clear();
        self.set_aside.clear();
        self.load_problems.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.pending_conflict = None;
        self.pending_preset = None;
        self.pending_reset = None;
        self.recording = None;
        self.refusal = None;
        self.record_error = None;
        self.dirty = false;
        if saved.trim().is_empty() {
            return;
        }
        if saved.len() > 64 * 1024 {
            self.load_problems.push(KeyboardProblem {
                action: String::new(),
                keys: String::new(),
                reason: ProblemReason::Unreadable,
                blocked_by: None,
                blocked_keys: String::new(),
            });
            return;
        }
        let entries: Vec<serde_json::Value> = match serde_json::from_str(saved) {
            Ok(entries) => entries,
            Err(_) => {
                self.load_problems.push(KeyboardProblem {
                    action: String::new(),
                    keys: String::new(),
                    reason: ProblemReason::Unreadable,
                    blocked_by: None,
                    blocked_keys: String::new(),
                });
                return;
            }
        };
        let Some(preset_def) = preset_by_id(self.active_preset) else {
            return;
        };
        for entry in entries {
            let Some(action) = entry.get("action").and_then(|value| value.as_str()) else {
                self.load_problems.push(KeyboardProblem {
                    action: String::new(),
                    keys: String::new(),
                    reason: ProblemReason::Unreadable,
                    blocked_by: None,
                    blocked_keys: String::new(),
                });
                continue;
            };
            let Some(keys) = entry.get("keys").and_then(|value| value.as_str()) else {
                self.load_problems.push(KeyboardProblem {
                    action: action.to_owned(),
                    keys: String::new(),
                    reason: ProblemReason::Unreadable,
                    blocked_by: None,
                    blocked_keys: String::new(),
                });
                continue;
            };
            let Some(def) = find_action(action) else {
                self.load_problems.push(KeyboardProblem {
                    action: action.to_owned(),
                    keys: keys.to_owned(),
                    reason: ProblemReason::UnknownAction,
                    blocked_by: None,
                    blocked_keys: String::new(),
                });
                continue;
            };
            if parse_presses(keys).is_err() {
                self.load_problems.push(KeyboardProblem {
                    action: def.id.to_owned(),
                    keys: keys.to_owned(),
                    reason: ProblemReason::DidNotLoad,
                    blocked_by: None,
                    blocked_keys: String::new(),
                });
                continue;
            }
            if self.bindings.iter().any(|binding| {
                binding.action == def.id && canon_presses(&binding.keys) == canon_presses(keys)
            }) {
                self.load_problems.push(KeyboardProblem {
                    action: def.id.to_owned(),
                    keys: keys.to_owned(),
                    reason: ProblemReason::DidNotLoad,
                    blocked_by: None,
                    blocked_keys: String::new(),
                });
                continue;
            }
            let binding = UserBinding {
                action: def.id,
                keys: keys.to_owned(),
            };
            match blocking_clash_with(&binding, &self.bindings, preset_def) {
                Some(clash) => self.set_aside.push(SetAside {
                    action: def.id,
                    keys: keys.to_owned(),
                    blocked_by: clash.action,
                    blocked_keys: clash.keys,
                }),
                None => self.bindings.push(binding),
            }
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            active_preset: self.active_preset,
            bindings: self.bindings.clone(),
            set_aside: self.set_aside.clone(),
            load_problems: self.load_problems.clone(),
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.active_preset = snapshot.active_preset;
        self.bindings = snapshot.bindings;
        self.set_aside = snapshot.set_aside;
        self.load_problems = snapshot.load_problems;
        self.pending_preset = None;
        self.pending_reset = None;
        self.cancel_recording();
        self.refusal = None;
        self.record_error = None;
        self.mark_dirty();
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.restore(previous);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.restore(next);
        true
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.status = SaveStatus::Dirty;
    }

    pub fn begin_save(&mut self) {
        self.status = SaveStatus::Saving;
    }

    pub fn fail_save(&mut self, message: impl Into<String>) {
        self.status = SaveStatus::Error(message.into());
    }

    pub fn clear_load_error(&mut self) {
        self.load_error = None;
    }

    /// The preset id and saved JSON for the profile store.
    pub fn save_payload(&self) -> KeyboardSave {
        let mut session = KeymapSession::new();
        session.load(self.active_preset, "");
        for binding in &self.bindings {
            let _ = session.add(binding.action, &binding.keys, false);
        }
        let state = session.state();
        KeyboardSave {
            preset: self.active_preset.to_owned(),
            saved: state.saved,
        }
    }

    pub fn save(&mut self) -> KeyboardSave {
        let payload = self.save_payload();
        self.dirty = false;
        self.recording = None;
        self.pending_conflict = None;
        self.refusal = None;
        self.record_error = None;
        let message = if self.demo {
            "Saved for this session"
        } else {
            "Keyboard shortcuts saved"
        };
        self.status = SaveStatus::Saved(message.to_owned());
        payload
    }
}

/// Render context for the Keyboard editor: palette and text scale.
#[derive(Clone, Copy)]
pub struct KeyboardContext<'a> {
    pub palette: &'a Palette,
    pub text_scale: f32,
    pub loading: bool,
}

impl<'a> KeyboardContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale: if text_scale.is_finite() && text_scale > 0.0 {
                text_scale
            } else {
                1.0
            },
            loading: false,
        }
    }

    pub fn with_loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
}
