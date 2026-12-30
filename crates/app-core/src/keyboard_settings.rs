//! Toolkit-free state and rules for Settings › Keyboard (`KeyboardSettings.qml`).
//!
//! QML keeps the widgets, focus, layout, animations and localized wording (`qsTr`). This module
//! owns the derived key lists, text and key search, recording and key-search state, undo focus
//! routing and the structured results that QML turns into localized sentences.

use std::collections::BTreeMap;

use mailbox_keymap::Sequence;
use serde::{Deserialize, Serialize};
use serde_json::Value;

fn presses_of(keys: &str) -> Vec<String> {
    Sequence::parse(keys)
        .map(|keys| keys.presses())
        .unwrap_or_default()
}

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// One press of the recorder or key search: `{ keys, hint }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Press {
    pub keys: String,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActionKey {
    keys: String,
    hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProblemInfo {
    action: String,
    reason: String,
    aside: bool,
    presses: Vec<String>,
}

#[derive(Debug, Clone, Default)]
struct TableSnapshot {
    actions: BTreeMap<String, Vec<ActionKey>>,
    problems: Vec<ProblemInfo>,
}

impl TableSnapshot {
    fn from_json(json: &str) -> Self {
        let Ok(root) = serde_json::from_str::<Value>(json) else {
            return Self::default();
        };
        let mut actions = BTreeMap::new();
        if let Some(map) = root.get("actions").and_then(Value::as_object) {
            for (action, entry) in map {
                if let Some(keys) = entry.get("keys").and_then(Value::as_array) {
                    let list = keys
                        .iter()
                        .map(|key| ActionKey {
                            keys: key
                                .get("keys")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned(),
                            hint: key
                                .get("hint")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned(),
                        })
                        .collect();
                    actions.insert(action.clone(), list);
                }
            }
        }
        let problems = root
            .get("problems")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|problem| ProblemInfo {
                        action: problem
                            .get("action")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        reason: problem
                            .get("reason")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        aside: problem
                            .get("aside")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        presses: string_array(problem.get("presses")),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { actions, problems }
    }
}

#[derive(Debug, Clone, Default)]
struct WordsSnapshot {
    labels: BTreeMap<String, String>,
    groups: Vec<Vec<String>>,
}

impl WordsSnapshot {
    fn from_json(json: &str) -> Self {
        let Ok(root) = serde_json::from_str::<Value>(json) else {
            return Self::default();
        };
        let mut labels = BTreeMap::new();
        if let Some(map) = root.get("labels").and_then(Value::as_object) {
            for (action, label) in map {
                if let Some(label) = label.as_str() {
                    labels.insert(action.clone(), label.to_owned());
                }
            }
        }
        let groups = root
            .get("groups")
            .and_then(Value::as_array)
            .map(|groups| {
                groups
                    .iter()
                    .map(|group| string_array(Some(group)))
                    .collect()
            })
            .unwrap_or_default();
        Self { labels, groups }
    }

    fn label(&self, action: &str) -> String {
        self.labels
            .get(action)
            .cloned()
            .unwrap_or_else(|| action.to_owned())
    }
}

fn parse_saved(saved: &str) -> Vec<Value> {
    if saved.is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<Value>>(saved).unwrap_or_default()
}

/// What the problems have in common: all set aside, none loaded, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProblemKind {
    Load,
    Aside,
    Mixed,
}

/// One line of the Reset all dialog's list, before QML localizes its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResetEntry {
    pub presses: Vec<String>,
    #[serde(flatten)]
    pub kind: ResetEntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResetEntryKind {
    Own { action: String },
    UnknownAction,
    Aside { action: String },
    Load { action: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResetTitle {
    SavedKeys,
    OwnOne,
    OwnMany { own: usize },
    Mixed { own: usize, problems: usize },
    Load { own: usize, problems: usize },
    AsideOne { own: usize, problems: usize },
    AsideMany { own: usize, problems: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetBody {
    Unreadable,
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResetConfirm {
    SavedKeys,
    One,
    Many { count: usize },
}

/// The Reset all dialog state and the wording kinds QML maps to `qsTr` sentences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResetState {
    pub count: usize,
    pub kind: ProblemKind,
    pub unreadable: bool,
    pub title: ResetTitle,
    pub body: ResetBody,
    pub confirm: ResetConfirm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordOutcome {
    pub started: bool,
    pub start: Vec<Press>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemovedKey {
    pub action: String,
    pub keys: String,
    pub presses: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum ReplaceToast {
    #[serde(rename = "moved")]
    Moved {
        #[serde(rename = "keyPresses")]
        key_presses: Vec<String>,
        #[serde(rename = "targetAction")]
        target_action: String,
    },
    #[serde(rename = "added_removed")]
    AddedRemoved {
        #[serde(rename = "keyPresses")]
        key_presses: Vec<String>,
        #[serde(rename = "targetAction")]
        target_action: String,
        removed: Vec<RemovedKey>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplaceOutcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toast: Option<ReplaceToast>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoveKeyOutcome {
    pub ok: bool,
    pub presses: Vec<String>,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RemoveProblemToast {
    Aside { presses: Vec<String> },
    DidNotLoad { presses: Vec<String> },
    NoPresses,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoveProblemOutcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toast: Option<RemoveProblemToast>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClearProblemsOutcome {
    pub count: usize,
    pub kind: ProblemKind,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetPrep {
    pub ask: bool,
    pub preset: String,
    pub clashes: Vec<Value>,
    pub clash_count: usize,
    pub single_clash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetSwitchToast {
    Switched,
    OneAside,
    ManyAside,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SwitchPresetOutcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toast: Option<PresetSwitchToast>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aside: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResetAllToast {
    SavedKeys,
    Keys { count: usize },
    OneOwn,
    OwnKeys { count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResetAllOutcome {
    pub toast: ResetAllToast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonKind {
    Problems,
    Reset,
}

/// Where Undo puts the focus after a successful `Keymap.undo()`. QML executes the focus call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UndoFocus {
    Preset,
    Key {
        action: String,
        keys: String,
    },
    Row {
        action: String,
    },
    Problem {
        position: i32,
    },
    Button {
        button: ButtonKind,
        #[serde(rename = "problemsFallback")]
        problems_fallback: bool,
    },
}

/// The state and rules of Settings › Keyboard.
#[derive(Debug, Clone)]
pub struct KeyboardSettings {
    table_json: String,
    saved_json: String,
    words_json: String,
    search_text: String,
    recorder_keys_text: String,
    table: TableSnapshot,
    saved: Vec<Value>,
    words: WordsSnapshot,
    recording_action: String,
    waiting: Vec<Press>,
    key_search: bool,
    undo_focus: Option<UndoFocus>,
    revision: i32,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        Self {
            table_json: String::new(),
            saved_json: String::new(),
            words_json: String::new(),
            search_text: String::new(),
            recorder_keys_text: String::new(),
            table: TableSnapshot::default(),
            saved: Vec::new(),
            words: WordsSnapshot::default(),
            recording_action: String::new(),
            waiting: Vec::new(),
            key_search: false,
            undo_focus: None,
            revision: 0,
        }
    }
}

impl KeyboardSettings {
    pub fn new() -> Self {
        Self::default()
    }

    fn bump(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    // ---- Inputs ----

    pub fn set_table_json(&mut self, value: &str) {
        if self.table_json == value {
            return;
        }
        self.table_json = value.to_owned();
        self.table = TableSnapshot::from_json(value);
        self.bump();
    }

    pub fn set_saved_json(&mut self, value: &str) {
        if self.saved_json == value {
            return;
        }
        self.saved_json = value.to_owned();
        self.saved = parse_saved(value);
        self.bump();
    }

    pub fn set_words_json(&mut self, value: &str) {
        if self.words_json == value {
            return;
        }
        self.words_json = value.to_owned();
        self.words = WordsSnapshot::from_json(value);
        self.bump();
    }

    pub fn set_search_text(&mut self, value: &str) {
        if self.search_text == value {
            return;
        }
        self.search_text = value.to_owned();
        self.bump();
    }

    pub fn set_recorder_keys_text(&mut self, value: &str) {
        if self.recorder_keys_text == value {
            return;
        }
        self.recorder_keys_text = value.to_owned();
        self.bump();
    }

    // ---- Derived state ----

    pub fn revision(&self) -> i32 {
        self.revision
    }

    fn own_entries(&self) -> &[Value] {
        let keep = self.saved.len().saturating_sub(self.table.problems.len());
        &self.saved[..keep]
    }

    pub fn own_count(&self) -> usize {
        self.own_entries().len()
    }

    pub fn own_keys_json(&self) -> String {
        serde_json::to_string(self.own_entries()).unwrap_or_else(|_| "[]".into())
    }

    pub fn whole_problem(&self) -> bool {
        let problems = &self.table.problems;
        problems.len() == 1
            && matches!(
                problems[0].reason.as_str(),
                "saved_unreadable" | "saved_too_long"
            )
    }

    pub fn query(&self) -> String {
        if self.key_search {
            String::new()
        } else {
            self.search_text.trim().to_owned()
        }
    }

    pub fn key_query(&self) -> String {
        if self.key_search {
            self.recorder_keys_text.clone()
        } else {
            String::new()
        }
    }

    pub fn matches(&self, action: &str) -> bool {
        let Some(keys) = self.table.actions.get(action) else {
            return false;
        };
        if self.key_search {
            let key_query = self.key_query();
            return key_query.is_empty() || keys.iter().any(|key| key.keys == key_query);
        }
        let query = self.query();
        if query.is_empty() {
            return true;
        }
        let q = query.to_lowercase();
        let label = self.words.label(action).to_lowercase();
        if label.starts_with(&q) || label.contains(&format!(" {q}")) {
            return true;
        }
        keys.iter()
            .any(|key| key.hint.to_lowercase().starts_with(&q))
    }

    pub fn first_group(&self) -> i32 {
        self.words
            .groups
            .iter()
            .position(|group| group.iter().any(|action| self.matches(action)))
            .map_or(-1, |index| index as i32)
    }

    pub fn shown_count(&self) -> usize {
        self.words
            .groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter(|action| self.matches(action))
                    .count()
            })
            .sum()
    }

    fn problem_kind(&self) -> ProblemKind {
        let total = self.table.problems.len();
        let aside = self.table.problems.iter().filter(|p| p.aside).count();
        if aside == 0 {
            ProblemKind::Load
        } else if aside == total {
            ProblemKind::Aside
        } else {
            ProblemKind::Mixed
        }
    }

    pub fn reset_list(&self) -> Vec<ResetEntry> {
        let mut list: Vec<ResetEntry> = self
            .own_entries()
            .iter()
            .map(|entry| {
                let action = entry
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let keys = entry.get("keys").and_then(Value::as_str).unwrap_or("");
                ResetEntry {
                    presses: presses_of(keys),
                    kind: ResetEntryKind::Own { action },
                }
            })
            .collect();
        if !self.whole_problem() {
            for problem in &self.table.problems {
                let kind = if problem.reason == "unknown_action"
                    || !self.table.actions.contains_key(&problem.action)
                {
                    ResetEntryKind::UnknownAction
                } else if problem.aside {
                    ResetEntryKind::Aside {
                        action: problem.action.clone(),
                    }
                } else {
                    ResetEntryKind::Load {
                        action: problem.action.clone(),
                    }
                };
                list.push(ResetEntry {
                    presses: problem.presses.clone(),
                    kind,
                });
            }
        }
        list
    }

    pub fn reset_list_json(&self) -> String {
        serde_json::to_string(&self.reset_list()).unwrap_or_else(|_| "[]".into())
    }

    pub fn reset_state(&self) -> ResetState {
        let problems = &self.table.problems;
        let own = self.own_count();
        let whole = self.whole_problem();
        let unreadable = whole && own == 0;
        let kind = self.problem_kind();
        let title = if unreadable {
            ResetTitle::SavedKeys
        } else if whole || problems.is_empty() {
            if own == 1 {
                ResetTitle::OwnOne
            } else {
                ResetTitle::OwnMany { own }
            }
        } else {
            match kind {
                ProblemKind::Mixed => ResetTitle::Mixed {
                    own,
                    problems: problems.len(),
                },
                ProblemKind::Load => ResetTitle::Load {
                    own,
                    problems: problems.len(),
                },
                ProblemKind::Aside => {
                    if problems.len() == 1 {
                        ResetTitle::AsideOne {
                            own,
                            problems: 1,
                        }
                    } else {
                        ResetTitle::AsideMany {
                            own,
                            problems: problems.len(),
                        }
                    }
                }
            }
        };
        let body = if unreadable {
            ResetBody::Unreadable
        } else {
            ResetBody::Default
        };
        let count = self.reset_list().len();
        let confirm = if unreadable {
            ResetConfirm::SavedKeys
        } else if count == 1 {
            ResetConfirm::One
        } else {
            ResetConfirm::Many { count }
        };
        ResetState {
            count,
            kind,
            unreadable,
            title,
            body,
            confirm,
        }
    }

    pub fn reset_state_json(&self) -> String {
        serde_json::to_string(&self.reset_state()).unwrap_or_else(|_| "{}".into())
    }

    pub fn recording_action(&self) -> &str {
        &self.recording_action
    }

    pub fn waiting_json(&self) -> String {
        serde_json::to_string(&self.waiting).unwrap_or_else(|_| "[]".into())
    }

    pub fn key_search(&self) -> bool {
        self.key_search
    }

    pub fn wants_esc(&self) -> bool {
        !self.recording_action.is_empty() || self.key_search || !self.waiting.is_empty()
    }

    pub fn undo_focus_json(&self) -> String {
        serde_json::to_string(&self.undo_focus).unwrap_or_else(|_| "null".into())
    }

    // ---- Recording and search state ----

    pub fn record(&mut self, action: &str) -> RecordOutcome {
        if self.recording_action == action {
            return RecordOutcome {
                started: false,
                start: Vec::new(),
            };
        }
        self.recording_action = action.to_owned();
        let start = std::mem::take(&mut self.waiting);
        self.bump();
        RecordOutcome {
            started: true,
            start,
        }
    }

    pub fn cancel_recording(&mut self) -> Option<String> {
        if self.recording_action.is_empty() {
            return None;
        }
        let action = std::mem::take(&mut self.recording_action);
        self.bump();
        Some(action)
    }

    pub fn keep_accepted(&mut self, ok: bool) -> bool {
        if !ok {
            return false;
        }
        if !self.recording_action.is_empty() {
            self.recording_action.clear();
            self.bump();
        }
        true
    }

    pub fn replace_outcome(
        &mut self,
        action: &str,
        keys: &str,
        offer: &str,
        answer_json: &str,
    ) -> ReplaceOutcome {
        let answer = serde_json::from_str::<Value>(answer_json).unwrap_or(Value::Null);
        if !answer.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            return ReplaceOutcome {
                ok: false,
                toast: None,
            };
        }
        self.recording_action.clear();
        let key_presses = presses_of(keys);
        let removed: Vec<RemovedKey> = answer
            .get("removed")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| {
                        let action = item
                            .get("action")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned();
                        let keys = item
                            .get("keys")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned();
                        let presses = match item.get("presses") {
                            Some(Value::Array(_)) => string_array(item.get("presses")),
                            _ => presses_of(&keys),
                        };
                        RemovedKey {
                            action,
                            keys,
                            presses,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.undo_focus = Some(match removed.first() {
            Some(first) => UndoFocus::Key {
                action: first.action.clone(),
                keys: first.keys.clone(),
            },
            None => UndoFocus::Key {
                action: String::new(),
                keys: String::new(),
            },
        });
        self.bump();
        let toast = if offer == "move" && removed.len() == 1 {
            ReplaceToast::Moved {
                key_presses,
                target_action: action.to_owned(),
            }
        } else {
            ReplaceToast::AddedRemoved {
                key_presses,
                target_action: action.to_owned(),
                removed,
            }
        };
        ReplaceOutcome {
            ok: true,
            toast: Some(toast),
        }
    }

    pub fn remove_key(&mut self, action: &str, keys: &str, answer_json: &str) -> RemoveKeyOutcome {
        let answer = serde_json::from_str::<Value>(answer_json).unwrap_or(Value::Null);
        if !answer.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            return RemoveKeyOutcome {
                ok: false,
                presses: Vec::new(),
                action: String::new(),
            };
        }
        self.undo_focus = Some(UndoFocus::Row {
            action: action.to_owned(),
        });
        self.bump();
        RemoveKeyOutcome {
            ok: true,
            presses: presses_of(keys),
            action: action.to_owned(),
        }
    }

    pub fn remove_problem(
        &mut self,
        position: i32,
        problem_json: &str,
        changed: bool,
    ) -> RemoveProblemOutcome {
        if !changed {
            return RemoveProblemOutcome {
                ok: false,
                toast: None,
            };
        }
        let problem = serde_json::from_str::<Value>(problem_json).unwrap_or(Value::Null);
        let aside = problem
            .get("aside")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let presses = string_array(problem.get("presses"));
        let toast = if aside {
            RemoveProblemToast::Aside { presses }
        } else if presses.is_empty() {
            RemoveProblemToast::NoPresses
        } else {
            RemoveProblemToast::DidNotLoad { presses }
        };
        self.undo_focus = Some(UndoFocus::Problem { position });
        self.bump();
        RemoveProblemOutcome {
            ok: true,
            toast: Some(toast),
        }
    }

    pub fn clear_problems(&mut self) -> ClearProblemsOutcome {
        let count = self.table.problems.len();
        let kind = self.problem_kind();
        self.undo_focus = Some(UndoFocus::Button {
            button: ButtonKind::Problems,
            problems_fallback: false,
        });
        self.bump();
        ClearProblemsOutcome { count, kind }
    }

    pub fn prepare_preset(&mut self, id: &str, clashes_json: &str) -> PresetPrep {
        if !self.recording_action.is_empty() {
            self.recording_action.clear();
            self.bump();
        }
        let clashes = serde_json::from_str::<Vec<Value>>(clashes_json).unwrap_or_default();
        let clash_count = clashes.len();
        PresetPrep {
            ask: clash_count > 0,
            preset: id.to_owned(),
            clashes,
            clash_count,
            single_clash: clash_count == 1,
        }
    }

    pub fn switch_preset(&mut self, aside: i32, changed: bool) -> SwitchPresetOutcome {
        if !changed {
            return SwitchPresetOutcome {
                ok: false,
                toast: None,
                aside: None,
            };
        }
        self.undo_focus = Some(UndoFocus::Preset);
        self.bump();
        let (toast, aside) = if aside == 0 {
            (PresetSwitchToast::Switched, None)
        } else if aside == 1 {
            (PresetSwitchToast::OneAside, None)
        } else {
            (PresetSwitchToast::ManyAside, Some(aside))
        };
        SwitchPresetOutcome {
            ok: true,
            toast: Some(toast),
            aside,
        }
    }

    pub fn prepare_reset_all(&mut self) -> ResetAllOutcome {
        let own = self.own_count();
        let whole = self.whole_problem();
        let kept = if whole {
            0
        } else {
            self.table.problems.len()
        };
        let toast = if whole && own == 0 {
            ResetAllToast::SavedKeys
        } else if kept > 0 {
            ResetAllToast::Keys {
                count: own + kept,
            }
        } else if own == 1 {
            ResetAllToast::OneOwn
        } else {
            ResetAllToast::OwnKeys { count: own }
        };
        self.undo_focus = Some(UndoFocus::Button {
            button: ButtonKind::Reset,
            problems_fallback: whole && own == 0,
        });
        self.bump();
        ResetAllOutcome { toast }
    }

    pub fn set_key_search(&mut self, on: bool) -> bool {
        if self.key_search == on {
            return false;
        }
        self.key_search = on;
        if on {
            self.recording_action.clear();
            self.waiting.clear();
        }
        self.bump();
        true
    }

    pub fn clear_search(&mut self, presses_json: &str) -> bool {
        let presses = serde_json::from_str::<Vec<Press>>(presses_json).unwrap_or_default();
        let mut changed = false;
        if self.key_search && self.shown_count() == 0 && !presses.is_empty() {
            self.waiting = presses;
            changed = true;
        }
        if self.key_search {
            self.key_search = false;
            changed = true;
        }
        if changed {
            self.bump();
        }
        changed
    }

    pub fn clear_waiting(&mut self) -> bool {
        if self.waiting.is_empty() {
            return false;
        }
        self.waiting.clear();
        self.bump();
        true
    }

    #[cfg(test)]
    fn undo_focus(&self) -> Option<&UndoFocus> {
        self.undo_focus.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_keymap::{Keymap, add_json, table_json};
    use serde_json::json;

    fn words(entries: &[(&str, &str)], groups: &[&[&str]]) -> String {
        let labels: serde_json::Map<String, Value> = entries
            .iter()
            .map(|(action, label)| (action.to_string(), Value::String(label.to_string())))
            .collect();
        let groups: Vec<Value> = groups
            .iter()
            .map(|actions| {
                Value::Array(
                    actions
                        .iter()
                        .map(|action| Value::String(action.to_string()))
                        .collect(),
                )
            })
            .collect();
        json!({ "labels": labels, "groups": groups }).to_string()
    }

    fn core_with(map: &mut Keymap, words_json: &str) -> KeyboardSettings {
        let mut core = KeyboardSettings::new();
        core.set_table_json(&table_json(map));
        core.set_saved_json(&map.saved());
        core.set_words_json(words_json);
        core
    }

    #[test]
    fn own_keys_exclude_problem_entries_and_whole_problem_is_unreadable() {
        let mut map = Keymap::load(
            "",
            r#"[{"action":"mail.archive","keys":"Y"},{"action":"mail.star","keys":"A"}]"#,
        );
        let mut core = KeyboardSettings::new();
        core.set_table_json(&table_json(&map));
        core.set_saved_json(&map.saved());
        assert_eq!(core.own_count(), 2);
        assert!(!core.whole_problem());

        // A broken saved entry stays after the working ones and is sliced off.
        map = Keymap::load(
            "",
            r#"[{"action":"mail.archive","keys":"Y"},{"action":"gone.action","keys":"Z"}]"#,
        );
        core.set_table_json(&table_json(&map));
        core.set_saved_json(&map.saved());
        assert_eq!(core.own_count(), 1);
        let own: Value = serde_json::from_str(&core.own_keys_json()).unwrap();
        assert_eq!(own, json!([{ "action": "mail.archive", "keys": "Y" }]));
        assert!(!core.whole_problem());
        let list = core.reset_list();
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0].kind,
            ResetEntryKind::Own {
                action: "mail.archive".into()
            }
        );
        assert_eq!(list[0].presses, vec!["Y"]);
        assert_eq!(list[1].kind, ResetEntryKind::UnknownAction);
        assert_eq!(list[1].presses, vec!["Z"]);

        map = Keymap::load("", "[{ not json");
        core.set_table_json(&table_json(&map));
        core.set_saved_json(&map.saved());
        assert!(core.whole_problem());
        assert_eq!(core.own_count(), 0);
        let state = core.reset_state();
        assert!(state.unreadable);
        assert_eq!(state.title, ResetTitle::SavedKeys);
        assert_eq!(state.body, ResetBody::Unreadable);
        assert_eq!(state.confirm, ResetConfirm::SavedKeys);
        assert!(core.reset_list().is_empty());
    }

    #[test]
    fn text_and_key_search_follow_labels_and_pressed_keys() {
        let mut map = Keymap::new();
        map.add("mail.archive", "Y", false).unwrap();
        map.add("mail.star", "Ctrl+S", false).unwrap();
        let words = words(
            &[
                ("mail.archive", "Archive"),
                ("mail.selectDown", "Select the next"),
                ("mail.star", "Star"),
            ],
            &[&["mail.archive", "mail.star"], &["mail.selectDown"]],
        );
        let mut core = core_with(&mut map, &words);
        assert_eq!(core.first_group(), 0);
        assert_eq!(core.shown_count(), 3);

        core.set_search_text("  arch  ");
        assert_eq!(core.query(), "arch");
        assert!(core.matches("mail.archive"));
        assert!(!core.matches("mail.star"));
        assert!(!core.matches("missing.action"));
        assert_eq!(core.shown_count(), 1);
        assert_eq!(core.first_group(), 0);

        core.set_search_text("next");
        assert!(core.matches("mail.selectDown"));
        assert_eq!(core.shown_count(), 1);
        assert_eq!(core.first_group(), 1);

        // A hint starts the key text.
        core.set_search_text("E");
        assert!(core.matches("mail.archive"));
        assert_eq!(core.shown_count(), 1);

        core.set_search_text("snooze");
        assert_eq!(core.shown_count(), 0);
        assert_eq!(core.first_group(), -1);

        // Key search matches an exact pressed key sequence.
        core.set_search_text("ignored while key search");
        assert!(core.set_key_search(true));
        assert_eq!(core.query(), "");
        assert_eq!(core.key_query(), "");
        assert_eq!(core.shown_count(), 3);
        core.set_recorder_keys_text("Y");
        assert_eq!(core.key_query(), "Y");
        assert!(core.matches("mail.archive"));
        assert!(!core.matches("mail.star"));
        assert!(!core.matches("mail.selectDown"));
        assert_eq!(core.shown_count(), 1);
        assert_eq!(core.first_group(), 0);
        core.set_recorder_keys_text("Ctrl+S");
        assert!(core.matches("mail.star"));
        assert_eq!(core.shown_count(), 1);

        core.set_recorder_keys_text("Ctrl+Shift+M");
        assert_eq!(core.shown_count(), 0);
        assert!(!core.set_key_search(true));
        assert!(core.set_key_search(false));
        assert_eq!(core.query(), "ignored while key search");
    }

    #[test]
    fn record_cancel_waiting_and_key_search_state() {
        let mut map = Keymap::new();
        let words = words(&[("mail.archive", "Archive")], &[&["mail.archive"]]);
        let mut core = core_with(&mut map, &words);
        assert!(!core.wants_esc());

        // A key search with no match leaves its pressed key waiting.
        assert!(core.set_key_search(true));
        assert!(core.wants_esc());
        core.set_recorder_keys_text("Ctrl+Shift+M");
        assert_eq!(core.shown_count(), 0);
        let presses = json!([{ "keys": "Ctrl+Shift+M", "hint": "Ctrl Shift M" }]).to_string();
        assert!(core.clear_search(&presses));
        assert!(!core.key_search());
        let waiting: Value = serde_json::from_str(&core.waiting_json()).unwrap();
        assert_eq!(
            waiting,
            json!([{ "keys": "Ctrl+Shift+M", "hint": "Ctrl Shift M" }])
        );
        assert!(core.wants_esc());

        // Recording takes the waiting key as its start and clears it.
        let outcome = core.record("mail.archive");
        assert!(outcome.started);
        assert_eq!(
            outcome.start,
            vec![Press {
                keys: "Ctrl+Shift+M".into(),
                hint: "Ctrl Shift M".into()
            }]
        );
        assert_eq!(core.recording_action(), "mail.archive");
        assert_eq!(core.waiting_json(), "[]");
        assert!(!core.record("mail.archive").started);

        // Cancel clears the recording and gives back its action.
        assert_eq!(
            core.cancel_recording().as_deref(),
            Some("mail.archive")
        );
        assert_eq!(core.cancel_recording(), None);
        assert!(!core.wants_esc());

        // A key search with a match does not keep a waiting key.
        assert!(core.set_key_search(true));
        core.set_recorder_keys_text("E");
        assert!(core.shown_count() > 0);
        core.clear_search(&presses);
        assert_eq!(core.waiting_json(), "[]");

        // Starting key search cancels a recording and clears waiting.
        core.record("mail.archive");
        assert!(core.set_key_search(true));
        assert_eq!(core.recording_action(), "");
        assert_eq!(core.waiting_json(), "[]");

        // Esc clears a waiting key only when key search is on.
        core.set_key_search(false);
        core.set_recorder_keys_text("");
        core.set_key_search(true);
        core.set_recorder_keys_text("Ctrl+Shift+M");
        core.clear_search(&presses);
        assert!(core.clear_waiting());
        assert_eq!(core.waiting_json(), "[]");
        assert!(!core.clear_waiting());
    }

    #[test]
    fn keep_replace_remove_problem_and_clear_problem_results() {
        let mut map = Keymap::new();
        map.add("mail.archive", "Y", false).unwrap();
        let words = words(&[("mail.archive", "Archive")], &[&["mail.archive"]]);
        let mut core = core_with(&mut map, &words);

        // Keep refuses a failed add and clears the recording after a success.
        core.record("mail.archive");
        assert!(!core.keep_accepted(false));
        assert_eq!(core.recording_action(), "mail.archive");
        assert!(core.keep_accepted(true));
        assert_eq!(core.recording_action(), "");

        // Replace: a move names its old action; an added-and-removed names each removed key.
        core.record("mail.delete");
        let answer = add_json(&map.add("mail.delete", "Y", true)).to_string();
        let outcome = core.replace_outcome("mail.delete", "Y", "move", &answer);
        assert!(outcome.ok);
        assert_eq!(core.recording_action(), "");
        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            json!({
                "ok": true,
                "toast": {
                    "kind": "moved",
                    "keyPresses": ["Y"],
                    "targetAction": "mail.delete"
                }
            })
        );
        assert_eq!(
            core.undo_focus(),
            Some(&UndoFocus::Key {
                action: "mail.archive".into(),
                keys: "Y".into()
            })
        );

        // A refused replace leaves the recording alone.
        core.record("mail.star");
        let refused = r#"{"ok":false,"reason":"clash","clashes":[]}"#;
        assert!(!core.replace_outcome("mail.star", "E", "replace", refused).ok);
        assert_eq!(core.recording_action(), "mail.star");
        core.cancel_recording();

        // A replace that removes two keys lists them and focuses the first restored key.
        let answer = json!({
            "ok": true,
            "removed": [
                { "action": "mail.archive", "keys": "Y", "presses": ["Y"] },
                { "action": "mail.star", "keys": "Ctrl+S", "presses": ["Ctrl S"] }
            ]
        })
        .to_string();
        let outcome = core.replace_outcome("mail.delete", "Y", "replaceMany", &answer);
        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            json!({
                "ok": true,
                "toast": {
                    "kind": "added_removed",
                    "keyPresses": ["Y"],
                    "targetAction": "mail.delete",
                    "removed": [
                        { "action": "mail.archive", "keys": "Y", "presses": ["Y"] },
                        { "action": "mail.star", "keys": "Ctrl+S", "presses": ["Ctrl S"] }
                    ]
                }
            })
        );
        assert_eq!(
            core.undo_focus(),
            Some(&UndoFocus::Key {
                action: "mail.archive".into(),
                keys: "Y".into()
            })
        );

        // Remove key sets a row focus.
        let outcome = core.remove_key("mail.archive", "Y", r#"{"ok":true}"#);
        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            json!({ "ok": true, "presses": ["Y"], "action": "mail.archive" })
        );
        assert_eq!(
            core.undo_focus(),
            Some(&UndoFocus::Row {
                action: "mail.archive".into()
            })
        );
        assert!(!core.remove_key("mail.archive", "Y", r#"{"ok":false}"#).ok);

        // Problems: aside, did not load with presses, did not load without presses.
        let aside = json!({ "aside": true, "presses": ["Ctrl Shift P"] }).to_string();
        let outcome = core.remove_problem(2, &aside, true);
        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            json!({ "ok": true, "toast": { "kind": "aside", "presses": ["Ctrl Shift P"] } })
        );
        assert_eq!(core.undo_focus(), Some(&UndoFocus::Problem { position: 2 }));
        let loaded = json!({ "aside": false, "presses": ["Z"] }).to_string();
        assert_eq!(
            serde_json::to_value(&core.remove_problem(0, &loaded, true)).unwrap(),
            json!({ "ok": true, "toast": { "kind": "did_not_load", "presses": ["Z"] } })
        );
        let none = json!({ "aside": false, "presses": [] }).to_string();
        assert_eq!(
            serde_json::to_value(&core.remove_problem(1, &none, true)).unwrap(),
            json!({ "ok": true, "toast": { "kind": "no_presses" } })
        );
        assert!(!core.remove_problem(0, &none, false).ok);

        // Clear problems reports the kind and count and focuses the problems button.
        let map = Keymap::load(
            "superhuman",
            r#"[{"action":"app.commandPalette","keys":"Ctrl+Shift+P"},{"action":"mail.star","keys":"Ctrl+Nope"}]"#,
        );
        let mut mixed = core_with(&mut map.clone(), &words);
        let outcome = mixed.clear_problems();
        assert_eq!(outcome.count, 2);
        assert_eq!(outcome.kind, ProblemKind::Mixed);
        assert_eq!(
            mixed.undo_focus(),
            Some(&UndoFocus::Button {
                button: ButtonKind::Problems,
                problems_fallback: false
            })
        );
        let mut load_map = Keymap::load(
            "",
            r#"[{"action":"gone.action","keys":"Z"},{"action":"mail.star","keys":"Ctrl+Nope"}]"#,
        );
        let mut load = core_with(&mut load_map, &words);
        assert_eq!(load.clear_problems().kind, ProblemKind::Load);
    }

    #[test]
    fn preset_preparation_and_switch_results() {
        let map = Keymap::new();
        let words = words(&[("mail.archive", "Archive")], &[&["mail.archive"]]);
        let mut core = KeyboardSettings::new();
        core.set_table_json(&table_json(&map));
        core.set_saved_json(&map.saved());
        core.set_words_json(&words);

        // No clashes: no dialog, asks nothing.
        core.record("mail.archive");
        let prep = core.prepare_preset("mailbox", "[]");
        assert!(!prep.ask);
        assert_eq!(prep.preset, "mailbox");
        assert_eq!(prep.clash_count, 0);
        assert!(!prep.single_clash);
        assert_eq!(core.recording_action(), "");

        // Clashes: dialog asks and carries the clash entries and plural selection.
        let clashes = json!([
            { "action": "app.commandPalette", "presses": ["Ctrl Shift P"], "aside": true }
        ]);
        let prep = core.prepare_preset("superhuman", &clashes.to_string());
        assert!(prep.ask);
        assert_eq!(prep.clash_count, 1);
        assert!(prep.single_clash);
        let prep_json: Value =
            serde_json::from_str(&serde_json::to_string(&prep).unwrap()).unwrap();
        assert_eq!(prep_json["ask"], json!(true));
        assert_eq!(prep_json["preset"], json!("superhuman"));
        assert_eq!(prep_json["clashCount"], json!(1));
        assert_eq!(prep_json["singleClash"], json!(true));
        assert_eq!(prep_json["clashes"], clashes);

        // A switch that changed sets the preset focus and selects the careful wording.
        let outcome = core.switch_preset(0, true);
        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            json!({ "ok": true, "toast": "switched" })
        );
        assert_eq!(core.undo_focus(), Some(&UndoFocus::Preset));
        assert_eq!(
            serde_json::to_value(&core.switch_preset(1, true)).unwrap(),
            json!({ "ok": true, "toast": "one_aside" })
        );
        assert_eq!(
            serde_json::to_value(&core.switch_preset(2, true)).unwrap(),
            json!({ "ok": true, "toast": "many_aside", "aside": 2 })
        );
        assert!(!core.switch_preset(0, false).ok);
    }

    #[test]
    fn reset_all_summary_and_dialog_wording_kinds() {
        let mut map = Keymap::load("", r#"[{"action":"mail.archive","keys":"Y"}]"#);
        let words = words(
            &[
                ("mail.archive", "Archive"),
                ("mail.toggleRead", "Mark as read or unread"),
            ],
            &[&["mail.archive", "mail.toggleRead"]],
        );
        let mut core = core_with(&mut map, &words);
        assert_eq!(core.own_count(), 1);
        assert_eq!(core.prepare_reset_all().toast, ResetAllToast::OneOwn);
        assert_eq!(
            core.undo_focus(),
            Some(&UndoFocus::Button {
                button: ButtonKind::Reset,
                problems_fallback: false
            })
        );
        assert_eq!(
            serde_json::to_value(core.prepare_reset_all()).unwrap(),
            json!({ "toast": { "kind": "one_own" } })
        );
        let state = core.reset_state();
        assert_eq!(state.count, 1);
        assert_eq!(state.kind, ProblemKind::Load);
        assert!(!state.unreadable);
        assert_eq!(state.title, ResetTitle::OwnOne);
        assert_eq!(state.body, ResetBody::Default);
        assert_eq!(state.confirm, ResetConfirm::One);
        let state_json: Value = serde_json::from_str(&core.reset_state_json()).unwrap();
        assert_eq!(state_json["title"], json!({ "kind": "own_one" }));
        assert_eq!(state_json["body"], json!("default"));
        assert_eq!(state_json["confirm"], json!({ "kind": "one" }));

        // Two keys of one's own, no problems.
        map = Keymap::load(
            "",
            r#"[{"action":"mail.archive","keys":"Y"},{"action":"mail.archive","keys":"G,G"}]"#,
        );
        core.set_table_json(&table_json(&map));
        core.set_saved_json(&map.saved());
        assert_eq!(
            serde_json::to_value(core.prepare_reset_all()).unwrap(),
            json!({ "toast": { "kind": "own_keys", "count": 2 } })
        );
        let state = core.reset_state();
        assert_eq!(state.count, 2);
        assert_eq!(state.title, ResetTitle::OwnMany { own: 2 });
        assert_eq!(state.confirm, ResetConfirm::Many { count: 2 });
        assert_eq!(
            core.prepare_reset_all().toast,
            ResetAllToast::OwnKeys { count: 2 }
        );

        // Problems set aside only.
        let table = json!({
            "actions": {
                "mail.archive": { "keys": [{ "keys": "E", "hint": "E" }] },
                "mail.toggleRead": { "keys": [{ "keys": "U", "hint": "U" }] }
            },
            "problems": [
                { "action": "mail.archive", "keys": "Y", "reason": "clash", "aside": true, "presses": ["Y"] }
            ]
        })
        .to_string();
        core.set_table_json(&table);
        core.set_words_json(&words);
        core.set_saved_json(
            r#"[{"action":"mail.archive","keys":"Y"},{"action":"mail.toggleRead","keys":"Q"}]"#,
        );
        // saved len 2 - problems 1 = one working own key.
        assert_eq!(core.own_count(), 1);
        let state = core.reset_state();
        assert_eq!(state.kind, ProblemKind::Aside);
        assert_eq!(
            state.title,
            ResetTitle::AsideOne {
                own: 1,
                problems: 1
            }
        );
        assert_eq!(state.count, 2);
        assert_eq!(state.confirm, ResetConfirm::Many { count: 2 });
        let list = core.reset_list();
        assert_eq!(
            list[1].kind,
            ResetEntryKind::Aside {
                action: "mail.archive".into()
            }
        );
        assert_eq!(
            core.prepare_reset_all().toast,
            ResetAllToast::Keys { count: 2 }
        );

        // Past one problem set aside, the wording is plural.
        let table = json!({
            "actions": {
                "mail.archive": { "keys": [{ "keys": "E", "hint": "E" }] }
            },
            "problems": [
                { "action": "mail.archive", "keys": "Y", "reason": "clash", "aside": true, "presses": ["Y"] },
                { "action": "mail.archive", "keys": "Z", "reason": "clash", "aside": true, "presses": ["Z"] }
            ]
        })
        .to_string();
        core.set_table_json(&table);
        core.set_saved_json(r#"[{"action":"mail.archive","keys":"Y"}]"#);
        let state = core.reset_state();
        assert_eq!(
            state.title,
            ResetTitle::AsideMany {
                own: 0,
                problems: 2
            }
        );
        assert_eq!(state.confirm, ResetConfirm::Many { count: 2 });
        let state_json: Value = serde_json::from_str(&core.reset_state_json()).unwrap();
        assert_eq!(
            state_json["title"],
            json!({ "kind": "aside_many", "own": 0, "problems": 2 })
        );

        // Mixed loading problems and set-aside.
        let table = json!({
            "actions": {
                "mail.archive": { "keys": [{ "keys": "E", "hint": "E" }] }
            },
            "problems": [
                { "action": "mail.archive", "keys": "Y", "reason": "clash", "aside": true, "presses": ["Y"] },
                { "action": "mail.archive", "keys": "Z", "reason": "reserved", "aside": false, "presses": ["Z"] }
            ]
        })
        .to_string();
        core.set_table_json(&table);
        let state = core.reset_state();
        assert_eq!(state.kind, ProblemKind::Mixed);
        assert_eq!(state.title, ResetTitle::Mixed { own: 0, problems: 2 });

        // Whole problem: unreadable saved keys.
        let table = json!({
            "actions": {},
            "problems": [
                { "action": "", "keys": "", "reason": "saved_unreadable", "aside": false, "presses": [] }
            ]
        })
        .to_string();
        core.set_table_json(&table);
        core.set_saved_json(r#"[{"unreadable":"[{"}]"#);
        let state = core.reset_state();
        assert!(state.unreadable);
        assert_eq!(state.title, ResetTitle::SavedKeys);
        assert_eq!(state.body, ResetBody::Unreadable);
        assert_eq!(state.confirm, ResetConfirm::SavedKeys);
        assert_eq!(core.prepare_reset_all().toast, ResetAllToast::SavedKeys);
        assert_eq!(
            core.undo_focus(),
            Some(&UndoFocus::Button {
                button: ButtonKind::Reset,
                problems_fallback: true
            })
        );
        assert_eq!(
            serde_json::to_value(core.prepare_reset_all()).unwrap(),
            json!({ "toast": { "kind": "saved_keys" } })
        );
    }

    #[test]
    fn reset_list_marks_aside_keys_and_multi_press_own_keys() {
        let table = json!({
            "actions": {
                "mail.archive": { "keys": [{ "keys": "E", "hint": "E" }] }
            },
            "problems": [
                {
                    "action": "mail.archive",
                    "keys": "Y",
                    "reason": "clash",
                    "aside": true,
                    "presses": ["Y"],
                    "clash": { "kind": "conflict", "builtIn": true, "action": "mail.open", "presses": ["Y"] }
                }
            ]
        })
        .to_string();
        let mut core = KeyboardSettings::new();
        core.set_table_json(&table);
        let words = words(&[("mail.archive", "Archive")], &[&["mail.archive"]]);
        core.set_words_json(&words);
        core.set_saved_json(
            r#"[{"action":"mail.archive","keys":"G,E"},{"action":"mail.archive","keys":"Y"}]"#,
        );
        let list = core.reset_list();
        let value = serde_json::to_value(&list).unwrap();
        assert_eq!(
            value,
            json!([
                { "presses": ["G", "E"], "kind": "own", "action": "mail.archive" },
                { "presses": ["Y"], "kind": "aside", "action": "mail.archive" }
            ])
        );
        assert_eq!(core.own_count(), 1);
        assert_eq!(
            core.reset_state().title,
            ResetTitle::AsideOne {
                own: 1,
                problems: 1
            }
        );
    }
}
