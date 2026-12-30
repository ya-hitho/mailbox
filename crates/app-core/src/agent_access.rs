//! Toolkit-free model rules for the access table of Settings › AI (`AgentAccessTable.qml`).
//!
//! Agent access has the shape `{ accounts: { "<id>": [action] }, later: [action],
//! mailbox: [action] }`. The table has one row per group and action, and one column per
//! account, with All and Later. This module owns the group and preset metadata, cell states,
//! aggregates, preset detection, edits and their delays. QML keeps the localized labels, the
//! layout and the motion.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One group of the table, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupMeta {
    pub key: &'static str,
    /// The action without which the group's other actions are locked; empty for Mailbox.
    pub base: &'static str,
    /// True for the Mailbox group, whose boxes live in the first column.
    pub app: bool,
    pub actions: &'static [&'static str],
}

pub static GROUPS: [GroupMeta; 3] = [
    GroupMeta {
        key: "mail",
        base: "read",
        app: false,
        actions: &[
            "read",
            "flags",
            "move",
            "trash",
            "draft",
            "signatures",
            "send",
        ],
    },
    GroupMeta {
        key: "cal",
        base: "see",
        app: false,
        actions: &["see", "add", "change", "delete", "answer", "invite"],
    },
    GroupMeta {
        key: "app",
        base: "",
        app: true,
        actions: &["appearance", "compose", "privacy"],
    },
];

/// A preset that sets the accounts now, never Later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetMeta {
    pub value: &'static str,
    pub actions: &'static [&'static str],
    pub app: &'static [&'static str],
}

pub static PRESETS: [PresetMeta; 3] = [
    PresetMeta {
        value: "read",
        actions: &["read", "see"],
        app: &[],
    },
    PresetMeta {
        value: "organize",
        actions: &["read", "flags", "move", "draft", "see"],
        app: &[],
    },
    PresetMeta {
        value: "all",
        actions: &[
            "read",
            "flags",
            "move",
            "trash",
            "draft",
            "signatures",
            "send",
            "see",
            "add",
            "change",
            "delete",
            "answer",
            "invite",
        ],
        app: &["appearance", "compose"],
    },
];

/// The access of one Agent, exactly as stored in `Agents.agentsJson`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Access {
    #[serde(default)]
    pub accounts: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub later: Vec<String>,
    #[serde(default)]
    pub mailbox: Vec<String>,
}

fn deserialize_id<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(match value {
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    })
}

/// One account column, as QML passes it in `columns`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Column {
    #[serde(default, deserialize_with = "deserialize_id")]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tone: Option<Value>,
    #[serde(default)]
    pub calendar: Option<bool>,
}

/// One table column as QML shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Col {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calendar: Option<bool>,
}

/// A box state: `cell` returns on, off, locked or na; aggregates may return mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    On,
    Off,
    Locked,
    Na,
    Mixed,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::On => "on",
            State::Off => "off",
            State::Locked => "locked",
            State::Na => "na",
            State::Mixed => "mixed",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "on" => State::On,
            "off" => State::Off,
            "locked" => State::Locked,
            "na" => State::Na,
            "mixed" => State::Mixed,
            _ => return None,
        })
    }
}

/// One table row: a group row or an action row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub key: &'static str,
    pub group: &'static str,
    pub action: bool,
}

/// A cell whose shown state changed between two accesses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellChange {
    pub r: usize,
    pub row_key: String,
    pub col: String,
}

/// What a localized note says. QML turns it into words with `qsTr`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Note {
    None,
    ActionsForRow {
        on: bool,
        count: usize,
        row: String,
    },
    ActionsForColumn {
        on: bool,
        count: usize,
        column: String,
    },
    ActionForMoreAccounts {
        on: bool,
        count: usize,
        row: String,
    },
    RowForEveryAccount {
        on: bool,
        row: String,
    },
    ActionsOffForColumn {
        count: usize,
        column: String,
    },
    PresetSet {
        preset: String,
        count: usize,
    },
}

/// The result of a click or a preset: the new access, its changed boxes, delays and note.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPlan {
    pub access: Access,
    pub changes: Vec<CellChange>,
    /// Delay of each changed box in milliseconds, keyed `"rowKey/col"`.
    pub delays: BTreeMap<String, u32>,
    pub note_delay: u32,
    pub note: Note,
}

pub fn group_meta(key: &str) -> Option<GroupMeta> {
    GROUPS.iter().copied().find(|group| group.key == key)
}

pub fn group_of(action: &str) -> Option<GroupMeta> {
    GROUPS
        .iter()
        .copied()
        .find(|group| group.actions.contains(&action))
}

/// All rows in table order: each group row, then its action rows.
pub fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    for group in GROUPS {
        out.push(Row {
            key: group.key,
            group: group.key,
            action: false,
        });
        for action in group.actions {
            out.push(Row {
                key: action,
                group: group.key,
                action: true,
            });
        }
    }
    out
}

/// The action row `key`, as QML's `rowOf`.
pub fn row_of(key: &str) -> Option<Row> {
    rows()
        .into_iter()
        .find(|row| row.action && row.key == key)
}

fn row_any(key: &str) -> Option<Row> {
    rows().into_iter().find(|row| row.key == key)
}

pub fn row_index(key: &str) -> Option<usize> {
    rows().iter().position(|row| row.key == key)
}

pub fn all_column(columns: &[Column]) -> bool {
    columns.len() > 1
}

pub fn account_keys(columns: &[Column]) -> Vec<String> {
    columns.iter().map(|column| column.id.clone()).collect()
}

pub fn col_keys(columns: &[Column]) -> Vec<String> {
    let mut keys = Vec::new();
    if all_column(columns) {
        keys.push("all".to_string());
    }
    keys.extend(account_keys(columns));
    keys.push("later".to_string());
    keys
}

/// The column of the Mailbox group's boxes: the first column.
pub fn app_col(columns: &[Column]) -> String {
    col_keys(columns).into_iter().next().unwrap_or_default()
}

/// The table's columns; the labels stay in QML.
pub fn cols(columns: &[Column], all_label: &str, later_label: &str) -> Vec<Col> {
    let mut out = Vec::new();
    if all_column(columns) {
        out.push(Col {
            key: "all".to_string(),
            name: all_label.to_string(),
            tone: None,
            calendar: None,
        });
    }
    for column in columns {
        out.push(Col {
            key: column.id.clone(),
            name: column.name.clone(),
            tone: column.tone.clone(),
            calendar: column.calendar,
        });
    }
    out.push(Col {
        key: "later".to_string(),
        name: later_label.to_string(),
        tone: None,
        calendar: Some(true),
    });
    out
}

fn column_calendar(columns: &[Column], key: &str) -> bool {
    if key == "all" || key == "later" {
        return true;
    }
    columns
        .iter()
        .find(|column| column.id == key)
        .is_none_or(|column| column.calendar.unwrap_or(true))
}

/// Whether `group` has boxes in `col`.
pub fn applies(group: &str, col: &str, columns: &[Column]) -> bool {
    match group {
        "app" => col == app_col(columns),
        "mail" => true,
        "cal" => column_calendar(columns, col),
        _ => false,
    }
}

/// The actions stored for a column (`later`, or an account's key).
pub fn have<'a>(access: &'a Access, col: &str) -> &'a [String] {
    if col == "later" {
        &access.later
    } else {
        access
            .accounts
            .get(col)
            .map_or(&[], |actions| actions.as_slice())
    }
}

/// A box's state: on, off, locked or na.
pub fn cell(access: &Access, row_key: &str, col: &str, columns: &[Column]) -> State {
    let Some(row) = row_any(row_key) else {
        return State::Na;
    };
    let Some(group) = group_meta(row.group) else {
        return State::Na;
    };
    if !applies(group.key, col, columns) {
        return State::Na;
    }
    if group.app {
        return if access.mailbox.iter().any(|key| key == row.key) {
            State::On
        } else {
            State::Off
        };
    }
    let actions = have(access, col);
    if row.key != group.base && !actions.iter().any(|key| key == group.base) {
        return State::Locked;
    }
    if actions.iter().any(|key| key == row.key) {
        State::On
    } else {
        State::Off
    }
}

/// Combines box states: na when none apply, on when all are on, off when all are off or
/// locked, mixed otherwise.
pub fn aggregate(states: &[State]) -> State {
    let mut any = false;
    let mut all_on = true;
    let mut all_off = true;
    for state in states {
        if *state == State::Na {
            continue;
        }
        any = true;
        if *state != State::On {
            all_on = false;
        }
        if !matches!(*state, State::Off | State::Locked) {
            all_off = false;
        }
    }
    if !any {
        State::Na
    } else if all_on {
        State::On
    } else if all_off {
        State::Off
    } else {
        State::Mixed
    }
}

pub fn aggregate_json(states_json: &str) -> State {
    let states: Vec<String> = serde_json::from_str(states_json).unwrap_or_default();
    let states: Vec<State> = states
        .iter()
        .filter_map(|key| State::from_key(key))
        .collect();
    aggregate(&states)
}

/// The state a box shows: group rows combine their actions; All combines the accounts now.
pub fn state(access: &Access, row_key: &str, col: &str, columns: &[Column]) -> State {
    let Some(row) = row_any(row_key) else {
        return State::Na;
    };
    let Some(group) = group_meta(row.group) else {
        return State::Na;
    };
    if group.app && !row.action {
        let states: Vec<State> = group
            .actions
            .iter()
            .map(|action| state(access, action, col, columns))
            .collect();
        return aggregate(&states);
    }
    if group.app {
        return cell(access, row_key, col, columns);
    }
    if col == "all" {
        let states: Vec<State> = account_keys(columns)
            .iter()
            .map(|key| state(access, row_key, key, columns))
            .map(|state| if state == State::Locked { State::Off } else { state })
            .collect();
        return aggregate(&states);
    }
    if !row.action {
        let states: Vec<State> = group
            .actions
            .iter()
            .map(|action| cell(access, action, col, columns))
            .collect();
        return aggregate(&states);
    }
    cell(access, row_key, col, columns)
}

pub fn copy(access: &Access) -> Access {
    access.clone()
}

pub fn set_app(access: &mut Access, key: &str, on: bool) {
    access.mailbox.retain(|item| item != key);
    if on {
        access.mailbox.push(key.to_string());
    }
}

pub fn set(access: &mut Access, col: &str, key: &str, on: bool) {
    let target = if col == "later" {
        &mut access.later
    } else {
        access.accounts.entry(col.to_string()).or_default()
    };
    target.retain(|item| item != key);
    if on {
        target.push(key.to_string());
    }
}

fn sorted(mut items: Vec<String>) -> Vec<String> {
    items.sort();
    items
}

fn borrowed(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

/// The preset the accounts now match (`read`, `organize`, `all`) or `custom`.
pub fn preset_of(access: &Access, columns: &[Column]) -> &'static str {
    let mailbox = sorted(access.mailbox.clone());
    for preset in PRESETS.iter() {
        if mailbox != sorted(borrowed(preset.app)) {
            continue;
        }
        let matches = columns.iter().all(|column| {
            let key = &column.id;
            let want: Vec<String> = preset
                .actions
                .iter()
                .filter(|action| group_of(action).is_some_and(|g| applies(g.key, key, columns)))
                .map(|action| (*action).to_string())
                .collect();
            let actions = have(access, key);
            let now: Vec<String> = actions
                .iter()
                .filter(|action| {
                    let Some(group) = group_of(action) else {
                        return false;
                    };
                    actions.iter().any(|item| item == group.base)
                        && applies(group.key, key, columns)
                })
                .cloned()
                .collect();
            sorted(want) == sorted(now)
        });
        if matches {
            return preset.value;
        }
    }
    "custom"
}

/// The boxes whose shown state differs between two accesses, in table order.
pub fn changed(before: &Access, after: &Access, columns: &[Column]) -> Vec<CellChange> {
    let cols = col_keys(columns);
    let mut out = Vec::new();
    for (r, row) in rows().iter().enumerate() {
        for col in &cols {
            if state(before, row.key, col, columns) != state(after, row.key, col, columns) {
                out.push(CellChange {
                    r,
                    row_key: row.key.to_string(),
                    col: col.clone(),
                });
            }
        }
    }
    out
}

fn delay_map(changes: &[CellChange], delay: impl Fn(&CellChange) -> u32) -> BTreeMap<String, u32> {
    changes
        .iter()
        .map(|change| (format!("{}/{}", change.row_key, change.col), delay(change)))
        .collect()
}

/// The effect of a click on `row_key` in `col`; None for an na or locked box.
pub fn activate(
    access: &Access,
    columns: &[Column],
    row_key: &str,
    col: &str,
) -> Option<EditPlan> {
    let row = row_any(row_key)?;
    let group = group_meta(row.group)?;
    let shown = state(access, row.key, col, columns);
    if matches!(shown, State::Na | State::Locked) {
        return None;
    }
    let clicked_index = row_index(row.key)?;
    let mut after = copy(access);

    if group.app {
        let turn_on = shown != State::On;
        let targets: Vec<&str> = if row.action {
            vec![row.key]
        } else {
            group.actions.to_vec()
        };
        for target in &targets {
            set_app(&mut after, target, turn_on);
        }
        let (note, note_delay) = if row.action {
            (Note::None, 0)
        } else {
            (
                Note::ActionsForRow {
                    on: turn_on,
                    count: targets.len(),
                    row: row.key.to_string(),
                },
                260,
            )
        };
        let changes = changed(access, &after, columns);
        let delays = delay_map(&changes, |change| {
            if row.action {
                0
            } else {
                (80 + 24 * (change.r as i64 - clicked_index as i64).max(0)) as u32
            }
        });
        return Some(EditPlan {
            access: after,
            changes,
            delays,
            note_delay,
            note,
        });
    }

    if col == "all" {
        let targets: Vec<&str> = if row.action {
            vec![row.key]
        } else {
            group.actions.to_vec()
        };
        let turn_on = shown != State::On;
        let mut changes_count = 0usize;
        for key in account_keys(columns) {
            for target in &targets {
                if !applies(group.key, &key, columns) {
                    continue;
                }
                let base_on = have(&after, &key).iter().any(|item| item == group.base);
                if turn_on && *target != group.base && !base_on && row.action {
                    continue;
                }
                if turn_on && !row.action && !base_on {
                    set(&mut after, &key, group.base, true);
                }
                let has = have(&after, &key).iter().any(|item| item == target);
                if has != turn_on {
                    set(&mut after, &key, target, turn_on);
                    changes_count += 1;
                }
            }
        }
        let note = if row.action {
            if changes_count > 1 {
                Note::ActionForMoreAccounts {
                    on: turn_on,
                    count: changes_count,
                    row: row.key.to_string(),
                }
            } else {
                Note::None
            }
        } else {
            Note::RowForEveryAccount {
                on: turn_on,
                row: row.key.to_string(),
            }
        };
        let order: Vec<String> = account_keys(columns)
            .into_iter()
            .filter(|key| {
                targets.iter().any(|target| {
                    state(access, target, key, columns) != state(&after, target, key, columns)
                })
            })
            .collect();
        let changes = changed(access, &after, columns);
        let delays = delay_map(&changes, |change| {
            if change.col == "all" {
                return 80;
            }
            let pos = order
                .iter()
                .position(|key| key == &change.col)
                .map_or(-1, |index| index as i64);
            let extra = if row.action {
                0
            } else {
                16 * (change.r as i64 - clicked_index as i64)
            };
            (120 + 24 * pos.max(0) + extra) as u32
        });
        return Some(EditPlan {
            access: after,
            changes,
            delays,
            note_delay: 260,
            note,
        });
    }

    if !row.action {
        let turn_on = shown != State::On;
        for action in group.actions {
            set(&mut after, col, action, turn_on);
        }
        let changes = changed(access, &after, columns);
        let delays = delay_map(&changes, |change| {
            (80 + 24 * (change.r as i64 - clicked_index as i64).max(0)) as u32
        });
        return Some(EditPlan {
            access: after,
            changes,
            delays,
            note_delay: 260,
            note: Note::ActionsForColumn {
                on: turn_on,
                count: group.actions.len(),
                column: col.to_string(),
            },
        });
    }

    let on = shown != State::On;
    set(&mut after, col, row.key, on);
    if !on && row.key == group.base {
        let others: Vec<&str> = group
            .actions
            .iter()
            .copied()
            .filter(|action| {
                *action != row.key
                    && have(&after, col).iter().any(|item| item == action)
            })
            .collect();
        for action in &others {
            set(&mut after, col, action, false);
        }
        let note = if others.is_empty() {
            Note::None
        } else {
            Note::ActionsOffForColumn {
                count: others.len(),
                column: col.to_string(),
            }
        };
        let changes = changed(access, &after, columns);
        let delays = delay_map(&changes, |change| {
            if change.row_key == row.key || change.col == "all" {
                80
            } else {
                (80 + 24 * (change.r as i64 - clicked_index as i64).max(0)) as u32
            }
        });
        return Some(EditPlan {
            access: after,
            changes,
            delays,
            note_delay: 260,
            note,
        });
    }
    let changes = changed(access, &after, columns);
    let delays = delay_map(&changes, |_| 0);
    Some(EditPlan {
        access: after,
        changes,
        delays,
        note_delay: 0,
        note: Note::None,
    })
}

/// Applies a preset to the accounts now and to the Mailbox group; Later stays.
pub fn choose_preset(access: &Access, columns: &[Column], value: &str) -> Option<EditPlan> {
    let preset = PRESETS.iter().find(|preset| preset.value == value)?;
    let mut after = copy(access);
    for column in columns {
        let actions: Vec<String> = preset
            .actions
            .iter()
            .filter(|action| {
                group_of(action).is_some_and(|group| applies(group.key, &column.id, columns))
            })
            .map(|action| (*action).to_string())
            .collect();
        after.accounts.insert(column.id.clone(), actions);
    }
    after.mailbox = borrowed(preset.app);
    let changes = changed(access, &after, columns);
    let delays = delay_map(&changes, |change| 40 + (change.r as u32) * 16);
    Some(EditPlan {
        access: after,
        changes,
        delays,
        note_delay: 300,
        note: Note::PresetSet {
            preset: value.to_string(),
            count: columns.len(),
        },
    })
}

pub fn access_from_json(json: &str) -> Access {
    serde_json::from_str(json).unwrap_or_default()
}

pub fn access_json(access: &Access) -> String {
    serde_json::to_string(access).unwrap_or_else(|_| "{}".to_string())
}

pub fn columns_from_json(json: &str) -> Vec<Column> {
    serde_json::from_str(json).unwrap_or_default()
}

/// The derived columns as JSON, with the labels QML passes in.
pub fn cols_json(columns_json: &str, all_label: &str, later_label: &str) -> String {
    let columns = columns_from_json(columns_json);
    serde_json::to_string(&cols(&columns, all_label, later_label))
        .unwrap_or_else(|_| "[]".to_string())
}

pub fn column_json(
    columns_json: &str,
    key: &str,
    all_label: &str,
    later_label: &str,
) -> Option<String> {
    let columns = columns_from_json(columns_json);
    let column = cols(&columns, all_label, later_label)
        .into_iter()
        .find(|column| column.key == key)?;
    serde_json::to_string(&column).ok()
}

fn localized_rows(groups_json: &str) -> Vec<Value> {
    let groups: Vec<Value> = serde_json::from_str(groups_json).unwrap_or_default();
    let mut out = Vec::new();
    for group in groups {
        let Some(object) = group.as_object() else {
            continue;
        };
        let key = object
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let actions: Vec<Value> = object
            .get("actions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        out.push(json!({ "group": group.clone(), "key": key, "name": name }));
        for action in actions {
            let akey = action
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let aname = action
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let ask = action
                .get("ask")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            out.push(json!({
                "group": group.clone(),
                "key": akey,
                "name": aname,
                "ask": ask,
                "action": true
            }));
        }
    }
    out
}

/// The localized rows from QML's `groups`, as JSON.
pub fn localized_rows_json(groups_json: &str) -> String {
    serde_json::to_string(&localized_rows(groups_json)).unwrap_or_else(|_| "[]".to_string())
}

/// One localized action row, as QML's `rowOf`.
pub fn localized_row_of(groups_json: &str, key: &str) -> Option<String> {
    let groups: Vec<Value> = serde_json::from_str(groups_json).ok()?;
    for group in &groups {
        let Some(actions) = group.get("actions").and_then(Value::as_array) else {
            continue;
        };
        let Some(action) = actions
            .iter()
            .find(|action| action.get("key").and_then(Value::as_str) == Some(key))
        else {
            continue;
        };
        let row = json!({
            "group": group,
            "key": key,
            "name": action.get("name").and_then(Value::as_str).unwrap_or_default(),
            "ask": action.get("ask").and_then(Value::as_str).unwrap_or_default(),
            "action": true
        });
        return serde_json::to_string(&row).ok();
    }
    None
}

/// The localized group that holds `action`, as QML's `groupOf`.
pub fn localized_group_of(groups_json: &str, action: &str) -> Option<String> {
    let groups: Vec<Value> = serde_json::from_str(groups_json).ok()?;
    for group in groups {
        let holds = group
            .get("actions")
            .and_then(Value::as_array)
            .is_some_and(|actions| {
                actions
                    .iter()
                    .any(|item| item.get("key").and_then(Value::as_str) == Some(action))
            });
        if holds {
            return serde_json::to_string(&group).ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> Vec<Column> {
        vec![
            Column {
                id: "1".to_string(),
                name: "Gmail".to_string(),
                tone: Some(json!(1)),
                calendar: Some(true),
            },
            Column {
                id: "2".to_string(),
                name: "Fastmail".to_string(),
                tone: Some(json!(2)),
                calendar: Some(true),
            },
            Column {
                id: "3".to_string(),
                name: "Work".to_string(),
                tone: Some(json!(3)),
                calendar: Some(false),
            },
        ]
    }

    fn sample() -> Access {
        Access {
            accounts: BTreeMap::from([
                (
                    "1".to_string(),
                    vec![
                        "read", "flags", "move", "trash", "draft", "signatures", "send", "see",
                        "add",
                    ]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                ),
                (
                    "2".to_string(),
                    vec!["read", "flags", "move", "draft", "see"]
                        .into_iter()
                        .map(String::from)
                        .collect(),
                ),
                (
                    "3".to_string(),
                    vec!["read", "draft"]
                        .into_iter()
                        .map(String::from)
                        .collect(),
                ),
            ]),
            later: Vec::new(),
            mailbox: Vec::new(),
        }
    }

    #[test]
    fn columns_and_rows_have_the_table_order() {
        let columns = columns();
        assert!(all_column(&columns));
        assert_eq!(account_keys(&columns), ["1", "2", "3"]);
        assert_eq!(col_keys(&columns), ["all", "1", "2", "3", "later"]);
        assert_eq!(app_col(&columns), "all");
        let cols = cols(&columns, "All", "Later");
        assert_eq!(cols.len(), 5);
        assert_eq!(cols[0].key, "all");
        assert_eq!(cols[0].name, "All");
        assert_eq!(cols[3].key, "3");
        assert_eq!(cols[3].calendar, Some(false));
        assert_eq!(cols[4].key, "later");
        assert_eq!(cols[4].calendar, Some(true));

        let rows = rows();
        assert_eq!(rows.len(), 19);
        assert_eq!(rows[0].key, "mail");
        assert!(!rows[0].action);
        assert_eq!(rows[1].key, "read");
        assert!(rows[1].action);
        assert_eq!(rows[8].key, "cal");
        assert_eq!(rows[15].key, "app");
        assert_eq!(rows[18].key, "privacy");
        assert_eq!(row_of("read").unwrap().group, "mail");
        assert_eq!(row_of("read").unwrap().action, true);
        assert!(row_of("mail").is_none());
        assert_eq!(group_of("draft").unwrap().key, "mail");
        assert_eq!(group_of("invite").unwrap().key, "cal");
        assert_eq!(group_of("privacy").unwrap().key, "app");
    }

    #[test]
    fn a_single_account_has_no_all_column() {
        let columns = vec![Column {
            id: "7".to_string(),
            name: "Gmail".to_string(),
            tone: Some(json!(1)),
            calendar: Some(true),
        }];
        assert!(!all_column(&columns));
        assert_eq!(col_keys(&columns), ["7", "later"]);
        assert_eq!(app_col(&columns), "7");
        assert_eq!(cols(&columns, "All", "Later")[0].key, "7");
        let access = Access {
            accounts: BTreeMap::from([("7".to_string(), vec!["read".to_string()])]),
            later: Vec::new(),
            mailbox: vec!["privacy".to_string()],
        };
        assert_eq!(state(&access, "privacy", "7", &columns), State::On);
        assert_eq!(state(&access, "privacy", "later", &columns), State::Na);
    }

    #[test]
    fn cell_states_include_locked_and_not_applicable() {
        let columns = columns();
        let access = sample();
        assert_eq!(cell(&access, "read", "1", &columns), State::On);
        assert_eq!(cell(&access, "trash", "3", &columns), State::Off);
        assert_eq!(cell(&access, "flags", "later", &columns), State::Locked);
        assert_eq!(cell(&access, "see", "later", &columns), State::Off);
        assert_eq!(cell(&access, "see", "3", &columns), State::Na);
        assert_eq!(cell(&access, "privacy", "1", &columns), State::Na);
        assert_eq!(cell(&access, "privacy", "all", &columns), State::Off);
        assert_eq!(
            cell(
                &Access {
                    accounts: BTreeMap::new(),
                    later: Vec::new(),
                    mailbox: vec!["privacy".to_string()],
                },
                "privacy",
                "all",
                &columns
            ),
            State::On
        );
    }

    #[test]
    fn aggregates_follow_the_table_rules() {
        assert_eq!(aggregate(&[State::Na, State::Na]), State::Na);
        assert_eq!(aggregate(&[State::On, State::On]), State::On);
        assert_eq!(aggregate(&[State::Off, State::Locked]), State::Off);
        assert_eq!(aggregate(&[State::On, State::Off]), State::Mixed);
        assert_eq!(aggregate(&[State::Na, State::On, State::Locked]), State::Mixed);
        assert_eq!(
            aggregate_json(r#"["na","on","on"]"#),
            State::On
        );
    }

    #[test]
    fn group_and_all_states_combine_their_boxes() {
        let columns = columns();
        let access = sample();
        assert_eq!(state(&access, "mail", "1", &columns), State::On);
        assert_eq!(state(&access, "mail", "2", &columns), State::Mixed);
        assert_eq!(state(&access, "mail", "all", &columns), State::Mixed);
        assert_eq!(state(&access, "cal", "3", &columns), State::Na);
        assert_eq!(state(&access, "send", "all", &columns), State::Mixed);
        assert_eq!(state(&access, "draft", "all", &columns), State::On);
    }

    #[test]
    fn preset_detection_matches_effective_access_and_ignores_later() {
        let columns = columns();
        let mut access = sample();
        assert_eq!(preset_of(&access, &columns), "custom");

        let mut read = Access::default();
        for (id, calendar) in [("1", true), ("2", true), ("3", false)] {
            let mut actions = vec!["read".to_string()];
            if calendar {
                actions.push("see".to_string());
            }
            read.accounts.insert(id.to_string(), actions);
        }
        read.later = vec!["flags".to_string()];
        assert_eq!(preset_of(&read, &columns), "read");
        // Later never decides the preset.
        read.later.clear();
        assert_eq!(preset_of(&read, &columns), "read");

        let mut all = Access::default();
        for column in &columns {
            let mut actions: Vec<String> = PRESETS[2]
                .actions
                .iter()
                .map(|action| (*action).to_string())
                .collect();
            if !column.calendar.unwrap_or(true) {
                actions.retain(|action| group_of(action).unwrap().key != "cal");
            }
            all.accounts.insert(column.id.clone(), actions);
        }
        all.mailbox = vec!["appearance".to_string(), "compose".to_string()];
        assert_eq!(preset_of(&all, &columns), "all");
        // Privacy is in no preset.
        all.mailbox.push("privacy".to_string());
        assert_eq!(preset_of(&all, &columns), "custom");

        // Stored actions under a missing base do not count.
        all.mailbox = vec!["appearance".to_string(), "compose".to_string()];
        all.accounts
            .get_mut("2")
            .unwrap()
            .retain(|action| action != "read");
        assert_eq!(preset_of(&all, &columns), "custom");
        access.mailbox = all.mailbox.clone();
        assert_eq!(preset_of(&access, &columns), "custom");
    }

    #[test]
    fn copy_set_and_set_app_edit_only_their_targets() {
        let access = sample();
        let mut copied = copy(&access);
        copied.accounts.get_mut("1").unwrap().push("invite".to_string());
        copied.later.push("read".to_string());
        copied.mailbox.push("compose".to_string());
        assert!(!access.accounts["1"].iter().any(|action| action == "invite"));
        assert!(access.later.is_empty());
        assert!(access.mailbox.is_empty());

        let mut edited = sample();
        set(&mut edited, "2", "trash", true);
        assert_eq!(edited.accounts["2"].last().unwrap(), "trash");
        set(&mut edited, "2", "trash", true);
        assert_eq!(
            edited.accounts["2"]
                .iter()
                .filter(|action| *action == "trash")
                .count(),
            1
        );
        assert_eq!(edited.accounts["2"].last().unwrap(), "trash");
        set(&mut edited, "2", "trash", false);
        assert!(!edited.accounts["2"].iter().any(|action| action == "trash"));
        set(&mut edited, "later", "read", true);
        assert_eq!(edited.later, ["read"]);
        set(&mut edited, "9", "read", true);
        assert_eq!(edited.accounts["9"], ["read"]);
        set(&mut edited, "9", "read", false);
        assert!(edited.accounts["9"].is_empty());

        set_app(&mut edited, "privacy", true);
        assert_eq!(edited.mailbox, ["privacy"]);
        set_app(&mut edited, "privacy", true);
        assert_eq!(edited.mailbox, ["privacy"]);
        set_app(&mut edited, "privacy", false);
        assert!(edited.mailbox.is_empty());
    }

    #[test]
    fn changed_lists_boxes_in_table_order() {
        let columns = columns();
        let before = sample();
        let mut after = before.clone();
        set(&mut after, "2", "read", false);
        let changes = changed(&before, &after, &columns);
        assert_eq!(
            changes
                .iter()
                .map(|change| (change.r, change.row_key.as_str(), change.col.as_str()))
                .collect::<Vec<_>>(),
            [
                (0, "mail", "2"),
                (1, "read", "all"),
                (1, "read", "2"),
                (2, "flags", "2"),
                (3, "move", "2"),
                (4, "trash", "2"),
                (5, "draft", "all"),
                (5, "draft", "2"),
                (6, "signatures", "2"),
                (7, "send", "2"),
            ]
        );
    }

    #[test]
    fn turning_the_base_off_clears_the_column_and_notes_the_count() {
        let columns = columns();
        let before = Access {
            accounts: BTreeMap::from([
                (
                    "1".to_string(),
                    vec!["read", "flags", "move", "draft", "see"]
                        .into_iter()
                        .map(String::from)
                        .collect(),
                ),
                (
                    "2".to_string(),
                    vec!["read", "flags", "move", "draft", "see"]
                        .into_iter()
                        .map(String::from)
                        .collect(),
                ),
                ("3".to_string(), vec!["read".to_string()]),
            ]),
            later: Vec::new(),
            mailbox: Vec::new(),
        };
        let plan = activate(&before, &columns, "read", "2").unwrap();
        assert_eq!(
            plan.access.accounts["2"],
            ["see"],
            "the mail boxes go and the calendar stays"
        );
        assert_eq!(
            plan.note,
            Note::ActionsOffForColumn {
                count: 3,
                column: "2".to_string()
            }
        );
        assert_eq!(plan.note_delay, 260);
        assert_eq!(plan.delays["read/2"], 80);
        assert_eq!(plan.delays["mail/2"], 80);
        assert!(plan.delays.contains_key("flags/2"));
        // A locked box changes nothing.
        assert!(activate(&before, &columns, "flags", "later").is_none());
        // Off has no note when there were no other boxes on.
        let bare = Access {
            accounts: BTreeMap::from([("2".to_string(), vec!["read".to_string()])]),
            later: Vec::new(),
            mailbox: Vec::new(),
        };
        let plan = activate(&bare, &columns, "read", "2").unwrap();
        assert_eq!(plan.note, Note::None);
        assert!(plan.access.accounts["2"].is_empty());
    }

    #[test]
    fn all_column_turns_every_applicable_account_on_and_never_later() {
        let columns = columns();
        let before = sample();
        let mut start = before.clone();
        start.later = vec!["trash".to_string()];
        let plan = activate(&start, &columns, "trash", "all").unwrap();
        assert!(plan.access.accounts["2"].iter().any(|action| action == "trash"));
        assert!(plan.access.accounts["3"].iter().any(|action| action == "trash"));
        assert_eq!(plan.access.later, ["trash"], "Later stays");
        assert_eq!(
            plan.note,
            Note::ActionForMoreAccounts {
                on: true,
                count: 2,
                row: "trash".to_string()
            }
        );
        assert_eq!(plan.note_delay, 260);
        assert_eq!(plan.delays["trash/all"], 80);
        assert_eq!(plan.delays["trash/2"], 120);
        assert_eq!(plan.delays["trash/3"], 144);

        let again = activate(&plan.access, &columns, "trash", "all").unwrap();
        assert!(!again.access.accounts["1"].iter().any(|action| action == "trash"));
        assert!(!again.access.accounts["2"].iter().any(|action| action == "trash"));
        assert!(!again.access.accounts["3"].iter().any(|action| action == "trash"));
        assert_eq!(
            again.note,
            Note::ActionForMoreAccounts {
                on: false,
                count: 3,
                row: "trash".to_string()
            }
        );
    }

    #[test]
    fn group_all_sets_the_group_and_notes_every_account() {
        let columns = columns();
        let before = sample();
        let plan = activate(&before, &columns, "mail", "all").unwrap();
        for key in ["1", "2", "3"] {
            for action in GROUPS[0].actions {
                assert!(plan.access.accounts[key].iter().any(|item| item == action));
            }
        }
        assert_eq!(
            plan.note,
            Note::RowForEveryAccount {
                on: true,
                row: "mail".to_string()
            }
        );
        assert_eq!(plan.delays["mail/all"], 80);
        assert_eq!(plan.delays["mail/2"], 120);
        assert_eq!(plan.delays["send/2"], 232);
        assert_eq!(plan.delays["send/3"], 256);
    }

    #[test]
    fn a_mailbox_group_or_action_click_sets_the_app_boxes() {
        let columns = columns();
        let before = sample();
        let plan = activate(&before, &columns, "app", "all").unwrap();
        assert_eq!(plan.access.mailbox, ["appearance", "compose", "privacy"]);
        assert_eq!(
            plan.note,
            Note::ActionsForRow {
                on: true,
                count: 3,
                row: "app".to_string()
            }
        );
        assert_eq!(plan.delays["app/all"], 80);
        assert_eq!(plan.delays["appearance/all"], 104);
        assert_eq!(plan.delays["compose/all"], 128);
        assert_eq!(plan.delays["privacy/all"], 152);

        let off = activate(&plan.access, &columns, "privacy", "all").unwrap();
        assert_eq!(off.access.mailbox, ["appearance", "compose"]);
        assert_eq!(off.note, Note::None);
        assert_eq!(off.note_delay, 0);
        assert_eq!(off.delays["privacy/all"], 0);

        let group_off = activate(&plan.access, &columns, "app", "all").unwrap();
        assert!(group_off.access.mailbox.is_empty());
        assert_eq!(
            group_off.note,
            Note::ActionsForRow {
                on: false,
                count: 3,
                row: "app".to_string()
            }
        );
    }

    #[test]
    fn column_group_turns_all_its_applicable_boxes_on_and_off() {
        let columns = columns();
        let before = Access {
            accounts: BTreeMap::from([("2".to_string(), vec!["read".to_string()])]),
            later: Vec::new(),
            mailbox: Vec::new(),
        };
        let plan = activate(&before, &columns, "cal", "2").unwrap();
        let actions = &plan.access.accounts["2"];
        assert!(actions.iter().any(|action| action == "see"));
        assert!(actions.iter().any(|action| action == "invite"));
        assert_eq!(
            plan.note,
            Note::ActionsForColumn {
                on: true,
                count: 6,
                column: "2".to_string()
            }
        );
        assert_eq!(plan.note_delay, 260);
        assert_eq!(plan.delays["cal/2"], 80);
        assert_eq!(plan.delays["see/2"], 104);
        assert_eq!(plan.delays["invite/2"], 80 + 24 * 6);

        let on = activate(&plan.access, &columns, "mail", "2").unwrap();
        assert_eq!(
            on.note,
            Note::ActionsForColumn {
                on: true,
                count: 7,
                column: "2".to_string()
            }
        );
        for action in GROUPS[0].actions {
            assert!(on.access.accounts["2"].iter().any(|item| item == action));
        }
        let off = activate(&on.access, &columns, "mail", "2").unwrap();
        assert_eq!(off.access.accounts["2"].len(), 6);
        assert!(off.access.accounts["2"].iter().all(|action| group_of(action).unwrap().key == "cal"));
        assert_eq!(
            off.note,
            Note::ActionsForColumn {
                on: false,
                count: 7,
                column: "2".to_string()
            }
        );
    }

    #[test]
    fn presets_set_the_accounts_now_and_leave_later_alone() {
        let columns = columns();
        let mut before = sample();
        before.later = vec!["read".to_string()];
        before.mailbox = vec!["privacy".to_string()];
        let plan = choose_preset(&before, &columns, "read").unwrap();
        assert_eq!(plan.access.accounts["1"], ["read", "see"]);
        assert_eq!(plan.access.accounts["2"], ["read", "see"]);
        assert_eq!(plan.access.accounts["3"], ["read"], "Work has no calendar");
        assert_eq!(plan.access.later, ["read"]);
        assert!(plan.access.mailbox.is_empty());
        assert_eq!(
            plan.note,
            Note::PresetSet {
                preset: "read".to_string(),
                count: 3
            }
        );
        assert_eq!(plan.note_delay, 300);
        assert!(plan.changes.iter().all(|change| {
            plan.delays
                .get(&format!("{}/{}", change.row_key, change.col))
                .copied()
                == Some(40 + change.r as u32 * 16)
        }));

        let all = choose_preset(&before, &columns, "all").unwrap();
        assert_eq!(all.access.mailbox, ["appearance", "compose"]);
        for action in GROUPS[0].actions {
            assert!(all.access.accounts["1"].iter().any(|item| item == action));
        }
        assert!(!all.access.accounts["1"].iter().any(|item| item == "privacy"));
        assert!(all.access.accounts["3"].iter().all(|item| item != "see"));
        assert!(choose_preset(&before, &columns, "custom").is_none());
        assert!(choose_preset(&before, &columns, "other").is_none());
    }

    #[test]
    fn json_helpers_follow_the_qml_shape() {
        let columns_json = r#"[
            {"id":1,"name":"Gmail","tone":1,"calendar":true},
            {"id":"2","name":"Work","tone":3,"calendar":false}
        ]"#;
        let columns = columns_from_json(columns_json);
        assert_eq!(columns[0].id, "1");
        assert_eq!(columns[1].id, "2");
        let json = cols_json(columns_json, "All", "Later");
        let parsed: Vec<Value> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed[0]["key"], "all");
        assert_eq!(parsed[0]["name"], "All");
        assert_eq!(parsed[1]["key"], "1");
        assert_eq!(parsed[2]["calendar"], false);
        assert_eq!(parsed[3]["key"], "later");
        assert_eq!(parsed[3]["calendar"], true);
        let col = column_json(columns_json, "2", "All", "Later").unwrap();
        let parsed: Value = serde_json::from_str(&col).unwrap();
        assert_eq!(parsed["name"], "Work");

        let groups_json = r#"[
            {"key":"mail","name":"Mail","base":"read","actions":[
                {"key":"read","name":"Search and read"}
            ]},
            {"key":"cal","name":"Calendar","base":"see","actions":[
                {"key":"see","name":"See events","ask":"Asks you"}
            ]},
            {"key":"app","name":"Mailbox","base":"","app":true,"actions":[
                {"key":"privacy","name":"Privacy and notifications"}
            ]}
        ]"#;
        let rows_json = localized_rows_json(groups_json);
        let rows: Vec<Value> = serde_json::from_str(&rows_json).unwrap();
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0]["key"], "mail");
        assert_eq!(rows[0]["name"], "Mail");
        assert_eq!(rows[1]["action"], true);
        assert_eq!(rows[1]["ask"], "");
        assert_eq!(rows[1]["group"]["name"], "Mail");
        assert_eq!(rows[2]["key"], "cal");
        assert_eq!(rows[3]["key"], "see");
        assert_eq!(rows[3]["ask"], "Asks you");
        assert_eq!(rows[4]["key"], "app");
        assert_eq!(rows[5]["key"], "privacy");
        let row: Value =
            serde_json::from_str(&localized_row_of(groups_json, "see").unwrap()).unwrap();
        assert_eq!(row["name"], "See events");
        assert!(localized_row_of(groups_json, "mail").is_none());
        let group: Value =
            serde_json::from_str(&localized_group_of(groups_json, "privacy").unwrap()).unwrap();
        assert_eq!(group["name"], "Mailbox");

        let access = access_from_json(r#"{"accounts":{"1":["read"]}}"#);
        assert_eq!(access.accounts["1"], ["read"]);
        assert!(access.later.is_empty());
        assert!(access.mailbox.is_empty());
        assert_eq!(
            access_json(&access),
            r#"{"accounts":{"1":["read"]},"later":[],"mailbox":[]}"#
        );
        assert!(access_from_json("not json").accounts.is_empty());
        assert!(columns_from_json("not json").is_empty());
    }
}
