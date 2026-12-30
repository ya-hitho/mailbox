//! Pure keymap clash, refusal, conversion and recording-key rules.

use super::data::*;
use rune::{Key, KeyEvent};

/// One clash between a key and another action's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub kind: ClashKind,
    pub action: &'static str,
    pub keys: String,
    pub built_in: bool,
    pub narrower: bool,
    pub shorter: bool,
}

impl Clash {
    pub fn blocks(&self) -> bool {
        self.kind != ClashKind::Shadow
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClashKind {
    Conflict,
    Prefix,
    Shadow,
}

impl ClashKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Conflict => "conflict",
            Self::Prefix => "prefix",
            Self::Shadow => "shadow",
        }
    }
}

/// Why a recorded key or add request was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyboardError {
    NotRecording,
    EmptyKey,
    InvalidKeys(String),
    TooMany,
    Reserved(String),
    System(String),
    OneStepOnly { action: String, key: String },
    TypesText(String),
    Duplicate { action: String, key: String },
    Clashes { key: String, clashes: Vec<Clash> },
    Save(String),
    UnknownAction(String),
    NoConflict,
}

impl KeyboardError {
    pub fn message(&self) -> String {
        match self {
            Self::NotRecording => "Start a recording first.".into(),
            Self::EmptyKey => "Press a key first.".into(),
            Self::InvalidKeys(keys) => {
                format!("Mailbox cannot use {}. Press another key.", display_key(keys))
            }
            Self::TooMany => "A key can have four presses at most.".into(),
            Self::Reserved(key) => {
                format!("{} belongs to text fields and lists. Press another key.", display_key(key))
            }
            Self::System(key) => {
                format!("Your desktop uses {}. Press another key.", display_key(key))
            }
            Self::OneStepOnly { action, key } => format!(
                "{} takes one press, not {}. Press one key.",
                action_label(action),
                display_key(key)
            ),
            Self::TypesText(key) => {
                format!("{} types text while you write. Add Ctrl or Alt.", display_key(key))
            }
            Self::Duplicate { action, key } => format!(
                "{} has {} already. Press another key.",
                action_label(action),
                display_key(key)
            ),
            Self::Clashes { key, clashes } => {
                let names: Vec<&str> = clashes
                    .iter()
                    .filter(|clash| clash.blocks())
                    .map(|clash| action_label(clash.action))
                    .collect();
                format!(
                    "{} is already used by {}. Press another key.",
                    display_key(key),
                    names.join(", ")
                )
            }
            Self::Save(message) => message.clone(),
            Self::UnknownAction(action) => format!("Mailbox does not have the action {action}."),
            Self::NoConflict => "No key conflict is waiting.".into(),
        }
    }
}

/// One key of the person's own that works.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserBinding {
    pub action: &'static str,
    pub keys: String,
}

/// One key of the person's own that a preset sets aside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetAside {
    pub action: &'static str,
    pub keys: String,
    pub blocked_by: &'static str,
    pub blocked_keys: String,
}

/// One key chip shown on an action row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyChip {
    pub keys: String,
    pub built_in: bool,
}

/// What the recorder is waiting for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    pub action: &'static str,
    pub presses: Vec<String>,
}

/// The action-free conflict offer shown while recording a key that clashes only with the
/// person's own keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictOffer {
    MoveHere,
    ReplaceIt,
    ReplaceThem,
}

impl ConflictOffer {
    pub const fn label(self) -> &'static str {
        match self {
            Self::MoveHere => "Move it here",
            Self::ReplaceIt => "Replace it",
            Self::ReplaceThem => "Replace them",
        }
    }
}

/// One pending clash between a recorded key and the person's own keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingConflict {
    pub action: &'static str,
    pub keys: String,
    pub clashes: Vec<Clash>,
    pub offer: ConflictOffer,
}

/// The result of resolving a pending conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictOutcome {
    pub action: &'static str,
    pub keys: String,
    pub offer: ConflictOffer,
    pub removed: Vec<UserBinding>,
    pub moved_aside: Vec<SetAside>,
}

/// Why a saved or set-aside key is a problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemReason {
    Unreadable,
    UnknownAction,
    DidNotLoad,
    Aside,
}

impl ProblemReason {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::UnknownAction => "unknown_action",
            Self::DidNotLoad => "did_not_load",
            Self::Aside => "aside",
        }
    }
}

/// One key that does not work, that did not load, or that the current preset sets aside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardProblem {
    pub action: String,
    pub keys: String,
    pub reason: ProblemReason,
    pub blocked_by: Option<String>,
    pub blocked_keys: String,
}

impl KeyboardProblem {
    pub fn is_aside(&self) -> bool {
        self.reason == ProblemReason::Aside
    }

    pub fn reason_label(&self) -> &'static str {
        match self.reason {
            ProblemReason::Unreadable => "Saved keys could not be read",
            ProblemReason::UnknownAction => "Unknown action",
            ProblemReason::DidNotLoad => "Key did not load",
            ProblemReason::Aside => "Key set aside",
        }
    }
}

/// What the problems have in common: all set aside, none loaded, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    Load,
    Aside,
    Mixed,
}

/// One line in the Reset all dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetEntryKind {
    Own,
    Aside,
    Load,
    UnknownAction,
}

/// One key that Reset all removes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResetEntry {
    pub action: String,
    pub keys: String,
    pub kind: ResetEntryKind,
}

/// The pending Reset all confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResetPrompt {
    pub entries: Vec<ResetEntry>,
    pub unreadable: bool,
}

/// The pending preset switch confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetPrompt {
    pub preset: &'static str,
    pub clashes: Vec<SetAside>,
}

/// Save state shown in the header and footer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveStatus {
    Idle,
    Dirty,
    Saving,
    Saved(String),
    Error(String),
}

impl SaveStatus {
    pub fn message(&self) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Dirty => "Unsaved changes".into(),
            Self::Saving => "Saving keyboard shortcuts".into(),
            Self::Saved(message) | Self::Error(message) => message.clone(),
        }
    }
}

/// The preset, saved keys and raw JSON the host persists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardSave {
    pub preset: String,
    pub saved: String,
}

pub fn blocking_clash_with(
    binding: &UserBinding,
    working: &[UserBinding],
    preset: &Preset,
) -> Option<Clash> {
    let Some(def) = find_action(binding.action) else {
        return None;
    };
    let mut clashes = Vec::new();
    for other in ACTIONS {
        for other_keys in preset.keys_of(other) {
            if other.id == def.id && canon_presses(other_keys) == canon_presses(&binding.keys) {
                continue;
            }
            if let Some(clash) =
                clash_between(def, &binding.keys, other, other_keys, true)
            {
                if clash.blocks() {
                    clashes.push(clash);
                }
            }
        }
    }
    for other in working {
        if let Some(other_def) = find_action(other.action) {
            if let Some(clash) = clash_between(
                def,
                &binding.keys,
                other_def,
                &other.keys,
                false,
            ) {
                if clash.blocks() {
                    clashes.push(clash);
                }
            }
        }
    }
    clashes.sort_by_key(|clash| (clash.kind, !clash.built_in));
    clashes.into_iter().next()
}

pub fn clash_between(
    def_a: &'static ActionDef,
    keys_a: &str,
    def_b: &'static ActionDef,
    keys_b: &str,
    built_in: bool,
) -> Option<Clash> {
    let a = canon_presses(keys_a);
    let b = canon_presses(keys_b);
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let same = a == b;
    let a_prefix = a.len() < b.len() && b.starts_with(&a);
    let b_prefix = b.len() < a.len() && a.starts_with(&b);
    if !same && !a_prefix && !b_prefix {
        return None;
    }
    let prefix = a_prefix || b_prefix;
    let shorter = a_prefix;
    let mut worst: Option<(ClashKind, bool)> = None;
    for scope_a in def_a.scopes {
        for scope_b in def_b.scopes {
            if !scope_a.overlaps(*scope_b) {
                continue;
            }
            let found = if prefix {
                (ClashKind::Prefix, false)
            } else {
                let (narrow, wide) = if scope_a.level() >= scope_b.level() {
                    (*scope_a, *scope_b)
                } else {
                    (*scope_b, *scope_a)
                };
                if narrow.level() > wide.level() && narrow.claims_keys() {
                    (ClashKind::Shadow, scope_a.level() > scope_b.level())
                } else {
                    (ClashKind::Conflict, false)
                }
            };
            if worst.is_none_or(|w| found.0 < w.0) {
                worst = Some(found);
            }
        }
    }
    let (kind, narrower) = worst?;
    Some(Clash {
        kind,
        action: def_b.id,
        keys: keys_b.to_owned(),
        built_in,
        narrower,
        shorter,
    })
}

pub fn parse_presses(keys: &str) -> Result<Vec<String>, KeyboardError> {
    let keys = keys.trim();
    if keys.is_empty() {
        return Err(KeyboardError::EmptyKey);
    }
    let mut presses = Vec::new();
    for raw in keys.split(',') {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err(KeyboardError::InvalidKeys(keys.to_owned()));
        }
        presses.push(canon_key(raw));
    }
    Ok(presses)
}

pub fn canon_presses(keys: &str) -> Vec<String> {
    keys.split(',')
        .map(|press| canon_key(press))
        .filter(|press| !press.is_empty())
        .collect()
}

pub fn canon_key(raw: &str) -> String {
    let (mods, key) = split_press(raw);
    let key = match key.to_lowercase().as_str() {
        "return" => "enter".to_owned(),
        "del" => "delete".to_owned(),
        "escape" => "esc".to_owned(),
        "pageup" => "pgup".to_owned(),
        "pagedown" => "pgdown".to_owned(),
        "ins" => "insert".to_owned(),
        other => other.to_owned(),
    };
    let mut parts: Vec<&str> = Vec::new();
    for wanted in ["ctrl", "alt", "shift", "meta"] {
        if mods.iter().any(|m| m == wanted) && !parts.contains(&wanted) {
            parts.push(wanted);
        }
    }
    if parts.is_empty() {
        key
    } else {
        format!("{}+{}", parts.join("+"), key)
    }
}

pub fn split_press(raw: &str) -> (Vec<String>, String) {
    let text = raw.trim();
    if text == "+" {
        return (Vec::new(), "+".into());
    }
    if let Some(prefix) = text.strip_suffix("++") {
        let mods = prefix
            .split('+')
            .map(|part| mod_name(part))
            .filter(|part| !part.is_empty())
            .collect();
        return (mods, "+".into());
    }
    if let Some((left, right)) = text.rsplit_once('+') {
        let mods = left
            .split('+')
            .map(|part| mod_name(part))
            .filter(|part| !part.is_empty())
            .collect();
        return (mods, right.trim().to_owned());
    }
    (Vec::new(), text.to_owned())
}

pub fn mod_name(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "ctrl" | "control" | "cmd" | "command" => "ctrl".into(),
        "alt" | "option" | "opt" => "alt".into(),
        "shift" => "shift".into(),
        "meta" | "super" | "win" | "logo" => "meta".into(),
        _ => String::new(),
    }
}

pub fn press_types_text(press: &str) -> bool {
    let (mods, key) = split_press(press);
    if mods.iter().any(|m| matches!(m.as_str(), "ctrl" | "alt" | "meta")) {
        return false;
    }
    key == " " || key.eq_ignore_ascii_case("space") || key.chars().count() == 1
}

/// A key sequence as a readable hint (`G then I` is shown as `G I` in search).
pub fn hint_of(keys: &str) -> String {
    keys.split(',')
        .map(|press| {
            press
                .trim()
                .split('+')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A key sequence as a chip label (`G,M` becomes `G M`).
pub fn display_key(keys: &str) -> String {
    keys.split(',')
        .map(str::trim)
        .filter(|press| !press.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn press_from_event(event: &KeyEvent) -> Option<String> {
    let mut mods: Vec<&str> = Vec::new();
    let mut ctrl = event.mods.ctrl || event.mods.cmd;
    if event.mods.alt {
        mods.push("Alt");
    }
    if event.mods.shift {
        mods.push("Shift");
    }
    if event.mods.logo {
        mods.push("Meta");
    }
    let key = match &event.key {
        Key::Text(text) => {
            let text = text.as_str();
            if text == " " || text == "Space" {
                "Space".to_owned()
            } else if text.chars().count() == 1 {
                let ch = text.chars().next()?;
                ch.to_uppercase().collect::<String>()
            } else {
                return None;
            }
        }
        Key::Command(ch) => {
            ctrl = true;
            ch.to_uppercase().collect::<String>()
        }
        Key::Enter => "Enter".into(),
        Key::Escape => "Esc".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Delete".into(),
        Key::Left => "Left".into(),
        Key::Right => "Right".into(),
        Key::Up => "Up".into(),
        Key::Down => "Down".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PgUp".into(),
        Key::PageDown => "PgDown".into(),
        Key::Function(number) => format!("F{number}"),
        _ => return None,
    };
    let mut parts: Vec<&str> = Vec::new();
    if ctrl {
        parts.push("Ctrl");
    }
    parts.extend(mods);
    if parts.is_empty() {
        Some(key)
    } else {
        Some(format!("{}+{}", parts.join("+"), key))
    }
}
