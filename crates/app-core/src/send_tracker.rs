//! Toolkit-free state and rules for the sends of this run (`SendTracker.qml`).
//!
//! The module owns the send records, engine phase rules, coverage of copies and mirrors, preview
//! asking, Outbox/list summaries and the timer plan. QML keeps the visual `View`, Qt timers,
//! clock reads (`now` is passed in), signals, QML object identity and the list's displayed
//! projection.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A Sending shorter than this is an offline probe, not a try.
pub const OFFLINE_PROBE: i64 = 400;
/// A card retires this long after its message left when its copy never came.
pub const RETIRE_AFTER: i64 = 24 * 3600 * 1000;
/// How long an entry in the thread list stays after its record went.
pub const LIST_LIFE: i64 = 24 * 60 * 60 * 1000;
/// How long a launched reply waits for the preview of what left.
pub const LIST_WAIT: i64 = 400;
/// The id of the main tracker view.
pub const MAIN_VIEW: &str = "0";

fn num_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|number| number.trunc() as i64))
}

fn field_i64(value: &Value, key: &str, default: i64) -> i64 {
    value.get(key).and_then(num_i64).unwrap_or(default)
}

fn field_opt_i64(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(|item| {
        if item.is_null() {
            None
        } else {
            num_i64(item)
        }
    })
}

fn field_str(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn field_truthy(value: &Value, key: &str) -> bool {
    value.get(key).map(js_truthy).unwrap_or(false)
}

fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn parse_array(value: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(value)
        .ok()
        .and_then(|parsed| parsed.as_array().cloned())
        .unwrap_or_default()
}

fn parse_value(value: &str) -> Value {
    serde_json::from_str(value).unwrap_or(Value::Null)
}

fn format_now_option(ms: i64) -> Option<i64> {
    if ms < 0 { None } else { Some(ms) }
}

/// The options of a send that the record keeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    #[serde(default)]
    pub archive: bool,
    #[serde(default)]
    pub at: Option<i64>,
}

/// One send of this run, exactly the field shape QML and tests expect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub key: i64,
    pub mode: String,
    pub origin: String,
    pub slot: String,
    pub kind: String,
    pub account: i64,
    pub thread: i64,
    pub reply_to: i64,
    pub draft_id: String,
    pub state: Value,
    pub options: Options,
    pub undo_ms: i64,
    pub outbox: i64,
    pub newer_than: i64,
    pub deadline: i64,
    pub held_ms: i64,
    pub held: bool,
    pub undoing: String,
    pub undone_draft: Value,
    pub refused_text: String,
    pub seen_row: bool,
    pub row_state: String,
    pub sending_since: i64,
    pub attempts: i64,
    pub launched_at: i64,
    pub message_id: String,
    pub reply: i64,
    pub sent_date: i64,
    pub delivered_at: i64,
    pub archived: bool,
    pub detached: bool,
    pub phase: String,
    pub shown: String,
    pub presented: String,
    pub last_look: String,
    pub preview: Value,
    pub preview_failed: bool,
    pub seen_copy: i64,
    pub seen_copy_loading: bool,
    pub base_ids: Vec<i64>,
    pub copy_id: i64,
    pub copy_thread: i64,
    pub copy_loading: bool,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            key: 0,
            mode: "now".into(),
            origin: String::new(),
            slot: String::new(),
            kind: String::new(),
            account: -1,
            thread: -1,
            reply_to: -1,
            draft_id: String::new(),
            state: Value::Null,
            options: Options::default(),
            undo_ms: 0,
            outbox: -1,
            newer_than: -1,
            deadline: -1,
            held_ms: -1,
            held: false,
            undoing: String::new(),
            undone_draft: Value::Null,
            refused_text: String::new(),
            seen_row: false,
            row_state: String::new(),
            sending_since: 0,
            attempts: 0,
            launched_at: 0,
            message_id: String::new(),
            reply: -1,
            sent_date: 0,
            delivered_at: 0,
            archived: false,
            detached: false,
            phase: "submitting".into(),
            shown: "submitting".into(),
            presented: String::new(),
            last_look: "sending".into(),
            preview: Value::Null,
            preview_failed: false,
            seen_copy: -1,
            seen_copy_loading: true,
            base_ids: Vec::new(),
            copy_id: -1,
            copy_thread: -1,
            copy_loading: false,
        }
    }
}

/// A row's status in the thread list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowStatus {
    pub status: String,
    pub seconds: Option<i64>,
    has_seconds: bool,
}

impl RowStatus {
    fn plain(status: &str) -> Self {
        Self {
            status: status.into(),
            seconds: None,
            has_seconds: false,
        }
    }

    fn countdown(seconds: Option<i64>) -> Self {
        Self {
            status: "countdown".into(),
            seconds,
            has_seconds: true,
        }
    }
}

impl Serialize for RowStatus {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut size = 1;
        if self.has_seconds {
            size += 1;
        }
        let mut state = serializer.serialize_struct("RowStatus", size)?;
        state.serialize_field("status", &self.status)?;
        if self.has_seconds {
            state.serialize_field("seconds", &self.seconds)?;
        }
        state.end()
    }
}

/// One outgoing card item in the reader's stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingItem {
    pub kind: String,
    pub key: String,
    pub message_id: i64,
    pub at: i64,
}

/// One entry of the list's working sending state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListEntry {
    pub thread: i64,
    pub account: i64,
    pub date: i64,
    pub snippet: String,
    pub files: bool,
    #[serde(rename = "messageId")]
    pub message_id: String,
    #[serde(rename = "draftKey")]
    pub draft_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListKept {
    pub entry: ListEntry,
    pub at: i64,
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListParts {
    pub snippet: String,
    pub files: bool,
}

/// The timer requests of the tracker. Each generation asks QML to restart or stop its timer.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerPlan {
    pub edge_ms: Option<f64>,
    pub edge_generation: u64,
    pub tick_ms: Option<f64>,
    pub tick_generation: u64,
    pub list_ms: Option<f64>,
    pub list_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownUpdate {
    pub id: String,
    pub covered_ids: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewUpdate {
    pub id: String,
    pub asked: Vec<i64>,
    pub forgotten: Vec<i64>,
    pub previews_asked: BTreeMap<String, bool>,
}

/// The side effects of one method, in the shapes the bridge forwards to QML.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Effects {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub undo: Vec<i64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hold: Vec<(i64, bool)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub released: Vec<Record>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub copy_found: Vec<(i64, i64)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub list_preview_wanted: Vec<i64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<ShownUpdate>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub previews: Vec<PreviewUpdate>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub schedule: bool,
}

/// One method result plus its side effects.
#[derive(Debug, Clone)]
pub struct Outcome<T> {
    pub value: T,
    pub effects: Effects,
}

impl<T> Outcome<T> {
    pub fn new(value: T, effects: Effects) -> Self {
        Self { value, effects }
    }
}

/// The Via name of how the person undid a send.
pub fn via_for(how: &str) -> &'static str {
    match how {
        "toast" => "toast",
        "z" => "shortcut",
        "card" => "message_card",
        "outbox" => "button",
        _ => "",
    }
}

pub fn is_reply(kind: &str) -> bool {
    matches!(kind, "reply" | "replyAll" | "replyList")
}

pub fn held_of(row: &Value) -> i64 {
    match row.get("heldMs") {
        None => -1,
        Some(value) if value.is_null() => -1,
        Some(value) => num_i64(value).unwrap_or(-1),
    }
}

fn row_state(row: Option<&Value>) -> &str {
    row.and_then(|row| row.get("state"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn account_state(account: Option<&Value>) -> &str {
    account
        .and_then(|account| account.get("state"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn account_submit_blocked(account: Option<&Value>) -> bool {
    account
        .and_then(|account| account.get("blocked"))
        .and_then(|blocked| blocked.get("submit"))
        .map(js_truthy)
        .unwrap_or(false)
}

/// The engine phase of `r`, from its row, outcome, account and the time `at`.
pub fn ep(
    r: &Record,
    row: Option<&Value>,
    outcome: Option<&Value>,
    account: Option<&Value>,
    at: i64,
) -> String {
    if !r.refused_text.is_empty() {
        return "refused".into();
    }
    let outcome_undone = outcome
        .and_then(|outcome| outcome.get("how"))
        .and_then(Value::as_str)
        == Some("undone");
    if outcome_undone || !r.undone_draft.is_null() || account.is_none() {
        return "undone".into();
    }
    if outcome
        .and_then(|outcome| outcome.get("how"))
        .and_then(Value::as_str)
        == Some("sent")
        || r.delivered_at > 0
    {
        return "sent".into();
    }
    if r.mode == "later" {
        return if r.outbox < 0 { "submitting" } else { "scheduled" }.into();
    }
    if r.outbox < 0 {
        return "submitting".into();
    }
    let Some(row) = row else {
        return if r.seen_row && r.undoing.is_empty() {
            "sent"
        } else {
            "submitting"
        }
        .into();
    };
    if row_state(Some(row)) == "failed" {
        return "failed".into();
    }
    let offline = account_state(account) == "offline";
    if row_state(Some(row)) == "sending" {
        return if offline && at - r.sending_since < OFFLINE_PROBE {
            "queued"
        } else {
            "sending"
        }
        .into();
    }
    let undo_window = row.get("undoWindow").map(js_truthy).unwrap_or(false);
    let send_at = field_i64(row, "sendAtMs", i64::MIN);
    if r.undo_ms > 0 && undo_window && (held_of(row) >= 0 || at < send_at) {
        return "pending".into();
    }
    if account_state(account) == "signIn" {
        return "auth".into();
    }
    if account_submit_blocked(account) {
        return "blocked".into();
    }
    if offline {
        return "queued".into();
    }
    if r.attempts >= 1 {
        return "retrying".into();
    }
    if r.undo_ms > 0 {
        "overdue".into()
    } else {
        "waiting".into()
    }
}

/// What shows for a record's phase.
pub fn target(r: &Record) -> &'static str {
    match r.phase.as_str() {
        "submitting" => {
            if r.outbox >= 0 && r.undo_ms <= 0 {
                "sending"
            } else {
                "pending"
            }
        }
        "pending" | "overdue" => "pending",
        "waiting" | "sending" | "retrying" => "sending",
        "queued" => "queued",
        "auth" | "blocked" | "failed" => "failed",
        "sent" => "delivered",
        "undone" => {
            if !r.undoing.is_empty() {
                "unfolding"
            } else {
                "removed"
            }
        }
        "scheduled" => "scheduled",
        _ => "gone",
    }
}

/// How long `r`'s undo window has left now, in ms.
pub fn left_ms(r: &Record, now: i64) -> i64 {
    if r.undo_ms <= 0 {
        return 0;
    }
    if r.held_ms >= 0 {
        r.held_ms
    } else {
        (r.deadline - now).max(0)
    }
}

/// The seconds a countdown shows, as its pill counts them.
pub fn seconds_left(r: &Record, now: i64) -> i64 {
    let total = (r.undo_ms as f64 / 1000.0).floor() as i64;
    let left = (left_ms(r, now) as f64 / 1000.0).ceil() as i64;
    total.min(left)
}

/// A card's time slot at rest.
pub fn status_of(r: &Record) -> String {
    match r.phase.as_str() {
        "sending" => {
            if r.attempts >= 1 {
                "retrying".into()
            } else {
                "sending".into()
            }
        }
        "retrying" => "retrying".into(),
        "queued" => "queued".into(),
        "auth" | "blocked" | "failed" => "failed".into(),
        "sent" => {
            if r.shown == "delivered" {
                "time".into()
            } else if r.shown == "delivering" {
                "sent".into()
            } else {
                r.last_look.clone()
            }
        }
        "undone" => {
            if r.row_state == "failed" {
                "failed".into()
            } else {
                "sending".into()
            }
        }
        _ => "sending".into(),
    }
}

/// A card's light at rest.
pub fn edge_of(r: &Record) -> String {
    if r.phase == "sent" && (r.shown == "delivering" || r.shown == "delivered") {
        return "sent".into();
    }
    match status_of(r).as_str() {
        "sending" | "retrying" => "sending".into(),
        "queued" => "queued".into(),
        "failed" => "failed".into(),
        _ => "".into(),
    }
}

/// A failed card's note, or null.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Banner {
    pub kind: String,
    pub account: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

/// The copy of a record once known, else -1.
pub fn copy_of(r: Option<&Record>) -> i64 {
    let Some(r) = r else {
        return -1;
    };
    if r.copy_id >= 0 {
        r.copy_id
    } else {
        r.seen_copy
    }
}

fn preview_view(r: &Record) -> Option<&Value> {
    let view = r.preview.get("view")?;
    if js_truthy(view) { Some(view) } else { None }
}

/// Whether `r` shows as its own card.
pub fn has_card(r: &Record) -> bool {
    r.mode == "now"
        && is_reply(&r.kind)
        && r.launched_at > 0
        && js_truthy(&r.preview)
        && (r.reply >= 0
            || r.preview
                .get("thread")
                .and_then(num_i64)
                .is_some_and(|thread| thread >= 0))
}

fn message_id(message: &Value) -> Option<i64> {
    message.get("id").and_then(num_i64)
}

fn message_num(message: &Value, key: &str) -> Option<f64> {
    message
        .get(key)
        .and_then(|value| value.as_f64().or_else(|| value.as_i64().map(|n| n as f64)))
}

fn message_truthy(message: &Value, key: &str) -> bool {
    message.get(key).map(js_truthy).unwrap_or(false)
}

#[derive(Debug, Clone)]
struct ViewState {
    id: String,
    thread: i64,
    messages: Vec<Value>,
    messages_version: u64,
    shown_version: u64,
    has_reader: bool,
    is_main: bool,
    covered_ids: String,
    previews_asked: BTreeSet<i64>,
}

impl ViewState {
    fn main() -> Self {
        Self {
            id: MAIN_VIEW.into(),
            thread: -1,
            messages: Vec::new(),
            messages_version: 0,
            shown_version: 0,
            has_reader: false,
            is_main: true,
            covered_ids: String::new(),
            previews_asked: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct ListState {
    sending: String,
    kept: BTreeMap<i64, ListKept>,
    parts: BTreeMap<i64, ListParts>,
    asked: BTreeMap<i64, bool>,
    done: BTreeMap<i64, bool>,
}

impl ListState {
    fn new() -> Self {
        Self {
            sending: "[]".into(),
            kept: BTreeMap::new(),
            parts: BTreeMap::new(),
            asked: BTreeMap::new(),
            done: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct TimerState {
    edge_ms: Option<f64>,
    edge_generation: u64,
    tick_ms: Option<f64>,
    tick_generation: u64,
    list_ms: Option<f64>,
    list_generation: u64,
}

impl TimerState {
    fn plan(&self) -> TimerPlan {
        TimerPlan {
            edge_ms: self.edge_ms,
            edge_generation: self.edge_generation,
            tick_ms: self.tick_ms,
            tick_generation: self.tick_generation,
            list_ms: self.list_ms,
            list_generation: self.list_generation,
        }
    }
}

/// Every derived output QML reads. The bridge compares this snapshot to its previous one, so
/// QML properties change only when their value changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Outputs {
    pub records: Vec<Record>,
    pub revision: i64,
    pub asked: BTreeMap<i64, String>,
    pub row_status: BTreeMap<i64, RowStatus>,
    pub outgoing: BTreeMap<i64, Vec<OutgoingItem>>,
    pub held_outbox: i64,
    pub undoable: Option<Record>,
    pub unacked_waiting: i64,
    pub quiet_count: i64,
    pub copies_told: BTreeMap<i64, i64>,
    pub list_sending: String,
    pub list_kept: BTreeMap<i64, ListKept>,
    pub list_parts: BTreeMap<i64, ListParts>,
    pub list_asked: BTreeMap<i64, bool>,
    pub list_done: BTreeMap<i64, bool>,
    pub quit_hold: bool,
    pub hourly_running: bool,
    pub timers: TimerPlan,
}

/// The send tracker state.
pub struct Tracker {
    rows: Vec<Value>,
    done: Vec<Value>,
    account_states: Vec<Value>,
    accounts: Vec<Value>,
    hover_outbox: i64,
    quit_hold: bool,
    retire_after: i64,
    records: Vec<Record>,
    revision: i64,
    asked: BTreeMap<i64, String>,
    row_status: BTreeMap<i64, RowStatus>,
    outgoing: BTreeMap<i64, Vec<OutgoingItem>>,
    copies_told: BTreeMap<i64, i64>,
    views: Vec<ViewState>,
    list: ListState,
    timers: TimerState,
}

impl Default for Tracker {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
struct SeenCopy {
    id: i64,
    loading: bool,
}

struct ViewMatch {
    view_id: String,
    messages: Vec<Value>,
    cards: Vec<Record>,
    covered: HashSet<i64>,
    seen: BTreeMap<i64, SeenCopy>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoneResult {
    pub record: Option<Record>,
    pub via: String,
}

impl Tracker {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            done: Vec::new(),
            account_states: Vec::new(),
            accounts: Vec::new(),
            hover_outbox: -1,
            quit_hold: false,
            retire_after: RETIRE_AFTER,
            records: Vec::new(),
            revision: 0,
            asked: BTreeMap::new(),
            row_status: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            copies_told: BTreeMap::new(),
            views: vec![ViewState::main()],
            list: ListState::new(),
            timers: TimerState::default(),
        }
    }

    // ---- Inputs ----

    pub fn set_rows(&mut self, rows: Vec<Value>) {
        self.rows = rows;
    }

    pub fn set_account_states(&mut self, states: Vec<Value>) {
        self.account_states = states;
    }

    pub fn set_accounts(&mut self, accounts: Vec<Value>) {
        self.accounts = accounts;
    }

    pub fn set_hover_outbox(&mut self, outbox: i64) {
        self.hover_outbox = outbox;
    }

    pub fn set_retire_after(&mut self, ms: i64) {
        self.retire_after = ms;
    }

    pub fn set_view(
        &mut self,
        id: &str,
        thread: i64,
        messages_json: &str,
        has_reader: bool,
        is_main: bool,
        messages_changed: bool,
    ) {
        let messages = parse_array(messages_json);
        if let Some(view) = self.views.iter_mut().find(|view| view.id == id) {
            view.thread = thread;
            view.has_reader = has_reader;
            view.is_main = is_main || id == MAIN_VIEW;
            if messages_changed || view.messages != messages {
                view.messages = messages;
                view.messages_version += 1;
            }
        } else {
            self.views.push(ViewState {
                id: id.to_owned(),
                thread,
                messages,
                messages_version: 1,
                shown_version: 0,
                has_reader,
                is_main: is_main || id == MAIN_VIEW,
                covered_ids: String::new(),
                previews_asked: BTreeSet::new(),
            });
        }
    }

    // ---- Record lookup ----

    pub fn record_for(&self, key: i64) -> Option<&Record> {
        self.records.iter().find(|record| record.key == key)
    }

    pub fn record_of(&self, outbox: i64) -> Option<&Record> {
        if outbox < 0 {
            return None;
        }
        self.records.iter().find(|record| record.outbox == outbox)
    }

    pub fn tracks(&self, outbox: i64) -> bool {
        self.record_of(outbox).is_some()
    }

    pub fn submitting(&self, key: i64) -> bool {
        self.records
            .iter()
            .any(|record| record.key == key && !record.detached)
    }

    pub fn pill_for(&self, slot: &str) -> Option<&Record> {
        for record in self.records.iter().rev() {
            if record.slot != slot || record.mode != "now" || !record.undoing.is_empty() {
                continue;
            }
            if record.phase == "pending" {
                return Some(record);
            }
            if record.presented == "pill"
                && matches!(
                    target(record),
                    "sending" | "queued" | "failed" | "delivered"
                )
                && record.shown != "delivered"
                && record.shown != "removed"
            {
                return Some(record);
            }
        }
        None
    }

    pub fn outgoing_for(&self, thread: i64) -> Vec<OutgoingItem> {
        self.outgoing.get(&thread).cloned().unwrap_or_default()
    }

    pub fn account_for(&self, id: i64) -> Option<Value> {
        if !self
            .accounts
            .iter()
            .any(|account| field_i64(account, "id", i64::MIN) == id)
        {
            return None;
        }
        Some(
            self.account_states
                .iter()
                .find(|state| field_i64(state, "id", i64::MIN) == id)
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new())),
        )
    }

    fn row_for(&self, id: i64) -> Option<&Value> {
        self.rows
            .iter()
            .find(|row| field_i64(row, "id", i64::MIN) == id)
    }

    fn outcome_for(&self, id: i64) -> Option<&Value> {
        self.done
            .iter()
            .find(|outcome| field_i64(outcome, "id", i64::MIN) == id)
    }

    pub fn banner_of(&self, r: &Record) -> Option<Banner> {
        if r.phase == "auth" {
            return Some(Banner {
                kind: "auth".into(),
                account: r.account,
                ..Banner::default()
            });
        }
        if r.phase == "blocked" {
            let reason = self
                .account_for(r.account)
                .as_ref()
                .and_then(|account| account.get("blocked"))
                .and_then(|blocked| blocked.get("submit"))
                .and_then(|submit| submit.get("reason"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let waits = reason == "adminConsent" || reason == "trustChanged";
            return Some(Banner {
                kind: "blocked".into(),
                account: r.account,
                reason: Some(reason),
                waits: Some(waits),
                address: None,
            });
        }
        if r.phase != "failed" {
            return None;
        }
        let failure = self
            .row_for(r.outbox)
            .and_then(|row| row.get("failure"))
            .filter(|failure| !failure.is_null());
        Some(Banner {
            kind: failure
                .and_then(|failure| failure.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("other")
                .to_owned(),
            account: r.account,
            reason: None,
            waits: None,
            address: Some(
                failure
                    .and_then(|failure| failure.get("address"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            ),
        })
    }

    pub fn cardless(&self, r: &Record) -> bool {
        let reader = self
            .views
            .iter()
            .find(|view| view.id == MAIN_VIEW)
            .is_some_and(|view| view.has_reader);
        if r.mode != "now" || !is_reply(&r.kind) || r.preview_failed || !reader {
            return true;
        }
        if js_truthy(&r.preview) && r.reply < 0 {
            let thread = r.preview.get("thread").and_then(num_i64).unwrap_or(0);
            return thread < 0;
        }
        false
    }

    pub fn copy_of_record(&self, r: &Record) -> i64 {
        copy_of(Some(r))
    }

    pub fn resolve(&self, id: i64) -> i64 {
        if id > -2 {
            return id;
        }
        let copy = copy_of(self.record_of(-id - 1));
        if copy >= 0 { copy } else { id }
    }

    pub fn reply_target(&self, thread: i64) -> i64 {
        let items = self.outgoing_for(thread);
        items
            .last()
            .map(|item| self.resolve(item.message_id))
            .unwrap_or(-1)
    }

    pub fn holds_reply_bar(&self, thread: i64) -> bool {
        self.records.iter().any(|r| {
            r.mode == "now"
                && is_reply(&r.kind)
                && r.thread == thread
                && r.shown != "delivered"
                && r.shown != "removed"
        })
    }

    pub fn retired(&self, r: &Record, now: i64) -> bool {
        if self.views.iter().any(|view| view.thread == r.thread) {
            return false;
        }
        if r.copy_thread >= 0 && r.copy_thread != r.thread {
            return true;
        }
        let loaded = if r.copy_id >= 0 {
            !r.copy_loading
        } else {
            !r.seen_copy_loading
        };
        if copy_of(Some(r)) >= 0 && loaded {
            return true;
        }
        now - if r.delivered_at != 0 {
            r.delivered_at
        } else {
            r.launched_at
        } >= self.retire_after
    }

    // ---- Coverage and previews ----

    fn match_in(&self, view: &ViewState, live: &[Record]) -> ViewMatch {
        let messages = view.messages.clone();
        let mut covered: HashSet<i64> = HashSet::new();
        for message in &messages {
            if message_truthy(message, "draft") {
                let Some(draft_key) = message.get("draft_key").and_then(Value::as_str) else {
                    continue;
                };
                if draft_key.is_empty() {
                    continue;
                }
                if live
                    .iter()
                    .any(|r| !r.draft_id.is_empty() && r.draft_id == draft_key)
                {
                    if let Some(id) = message_id(message) {
                        covered.insert(id);
                    }
                }
            }
        }
        let cards: Vec<Record> = live
            .iter()
            .filter(|r| has_card(r) && r.thread == view.thread)
            .cloned()
            .collect();
        let mut seen: BTreeMap<i64, SeenCopy> = BTreeMap::new();
        let mut unmatched: Vec<Record> = Vec::new();
        for r in &cards {
            let same: Vec<&Value> = if r.message_id.is_empty() {
                Vec::new()
            } else {
                messages
                    .iter()
                    .filter(|message| {
                        message.get("message_id").and_then(Value::as_str)
                            == Some(r.message_id.as_str())
                    })
                    .collect()
            };
            for message in &same {
                if let Some(id) = message_id(message) {
                    covered.insert(id);
                }
            }
            if let Some(exact) = same.iter().find(|message| !message_truthy(message, "draft")) {
                if let Some(id) = message_id(exact) {
                    seen.insert(
                        r.key,
                        SeenCopy {
                            id,
                            loading: message_truthy(exact, "loading"),
                        },
                    );
                }
            } else if r.copy_id >= 0 {
                covered.insert(r.copy_id);
            } else if r.sent_date > 0 {
                unmatched.push(r.clone());
            }
        }
        let mut candidates: Vec<Value> = messages
            .iter()
            .filter(|message| {
                message.get("from").and_then(Value::as_str) == Some("You")
                    && !message_truthy(message, "draft")
                    && !message_id(message).is_some_and(|id| covered.contains(&id))
            })
            .cloned()
            .collect();
        candidates.sort_by(|a, b| {
            message_num(a, "date")
                .unwrap_or(f64::NAN)
                .total_cmp(&message_num(b, "date").unwrap_or(f64::NAN))
        });
        unmatched.sort_by(|a, b| (a.sent_date as f64).total_cmp(&(b.sent_date as f64)));
        for r in unmatched {
            let at = candidates.iter().position(|message| {
                let id = message_id(message).unwrap_or(i64::MIN);
                let date = message_num(message, "date");
                !r.base_ids.contains(&id)
                    && date.is_some_and(|date| (date - r.sent_date as f64).abs() <= 300.0)
            });
            if let Some(at) = at {
                let message = candidates.remove(at);
                if let Some(id) = message_id(&message) {
                    seen.insert(
                        r.key,
                        SeenCopy {
                            id,
                            loading: message_truthy(&message, "loading"),
                        },
                    );
                }
            }
        }
        ViewMatch {
            view_id: view.id.clone(),
            messages,
            cards,
            covered,
            seen,
        }
    }

    fn publish_cover_impl(&mut self, now: i64, format_now: Option<i64>, effects: &mut Effects) {
        let live: Vec<Record> = self
            .records
            .iter()
            .filter(|record| record.mode == "now")
            .cloned()
            .collect();
        let matches: Vec<ViewMatch> = self
            .views
            .iter()
            .map(|view| self.match_in(view, &live))
            .collect();
        let mut seen: BTreeMap<i64, SeenCopy> = BTreeMap::new();
        for found in &matches {
            for (key, copy) in &found.seen {
                match seen.get(key) {
                    None => {
                        seen.insert(*key, copy.clone());
                    }
                    Some(current)
                        if current.id == copy.id && current.loading && !copy.loading =>
                    {
                        seen.insert(*key, copy.clone());
                    }
                    _ => {}
                }
            }
        }
        let needs_update = self.records.iter().any(|r| {
            seen.get(&r.key)
                .is_some_and(|copy| copy.id != r.seen_copy || copy.loading != r.seen_copy_loading)
        });
        if needs_update {
            let mut list = self.records.clone();
            for record in &mut list {
                if let Some(copy) = seen.get(&record.key) {
                    record.seen_copy = copy.id;
                    record.seen_copy_loading = copy.loading;
                }
            }
            self.set_records(list, now, format_now, effects);
        }
        for found in &matches {
            let mut covered = found.covered.clone();
            for r in &found.cards {
                if let Some(current) = self.records.iter().find(|record| record.key == r.key) {
                    let copy = copy_of(Some(current));
                    if copy >= 0 {
                        covered.insert(copy);
                    }
                }
            }
            let mut ids: Vec<i64> = found
                .messages
                .iter()
                .filter_map(message_id)
                .filter(|id| covered.contains(id))
                .collect();
            ids.sort_unstable();
            let ids_text = ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",");
            if let Some(view) = self.views.iter_mut().find(|view| view.id == found.view_id) {
                if ids_text != view.covered_ids || view.messages_version != view.shown_version {
                    view.covered_ids = ids_text.clone();
                    view.shown_version = view.messages_version;
                    effects.shown.push(ShownUpdate {
                        id: view.id.clone(),
                        covered_ids: ids_text,
                    });
                }
            }
        }
        self.tell_copies_impl(effects);
    }

    fn tell_copies_impl(&mut self, effects: &mut Effects) {
        let mut told: BTreeMap<i64, i64> = BTreeMap::new();
        for record in &self.records {
            let copy = copy_of(Some(record));
            if record.outbox < 0 || copy < 0 {
                continue;
            }
            told.insert(record.outbox, copy);
            if !self.copies_told.contains_key(&record.outbox) {
                effects.copy_found.push((-(record.outbox + 1), copy));
            }
        }
        if told != self.copies_told {
            self.copies_told = told;
        }
    }

    fn ask_previews_of(&mut self, id: &str, effects: &mut Effects) {
        let Some(index) = self.views.iter().position(|view| view.id == id) else {
            return;
        };
        if !self.views[index].has_reader {
            return;
        }
        let mut asked = self.views[index].previews_asked.clone();
        let thread = self.views[index].thread;
        let is_main = self.views[index].is_main || id == MAIN_VIEW;
        let mut changed = false;
        let mut ask: Vec<i64> = Vec::new();
        let mut forget: Vec<i64> = Vec::new();
        for record in &self.records {
            if record.mode != "now"
                || !is_reply(&record.kind)
                || record.outbox < 0
                || asked.contains(&record.outbox)
            {
                continue;
            }
            if !is_main && record.thread != thread {
                continue;
            }
            asked.insert(record.outbox);
            changed = true;
            ask.push(record.outbox);
        }
        let present: HashSet<i64> = self.records.iter().map(|record| record.outbox).collect();
        let remove: Vec<i64> = asked
            .iter()
            .copied()
            .filter(|outbox| !present.contains(outbox))
            .collect();
        for outbox in remove {
            asked.remove(&outbox);
            changed = true;
            forget.push(outbox);
        }
        if changed {
            self.views[index].previews_asked = asked.clone();
            effects.previews.push(PreviewUpdate {
                id: id.to_owned(),
                asked: ask,
                forgotten: forget,
                previews_asked: self.views[index]
                    .previews_asked
                    .iter()
                    .map(|outbox| (outbox.to_string(), true))
                    .collect(),
            });
        }
    }

    fn ask_previews_impl(&mut self, effects: &mut Effects) {
        let ids: Vec<String> = self.views.iter().map(|view| view.id.clone()).collect();
        for id in ids {
            self.ask_previews_of(&id, effects);
        }
    }

    // ---- Record mutations ----

    fn set_records(
        &mut self,
        list: Vec<Record>,
        now: i64,
        format_now: Option<i64>,
        effects: &mut Effects,
    ) {
        self.records = list;
        self.revision += 1;
        effects.schedule = true;
        self.list_sync_impl(now, format_now, effects);
    }

    fn modify_record(
        &mut self,
        key: i64,
        now: i64,
        format_now: Option<i64>,
        effects: &mut Effects,
        apply: impl FnOnce(&mut Record),
    ) -> Option<Record> {
        let index = self.records.iter().position(|record| record.key == key)?;
        let before = self.records[index].clone();
        let mut next = before.clone();
        apply(&mut next);
        if next == before {
            return Some(before);
        }
        let returned = next.clone();
        let mut list = self.records.clone();
        list[index] = next;
        self.set_records(list, now, format_now, effects);
        Some(returned)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        &mut self,
        state: Value,
        options: Options,
        origin: &str,
        slot: &str,
        undo_ms: i64,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<Record> {
        let kind = field_str(&state, "kind");
        let thread = state
            .get("thread")
            .and_then(|value| if value.is_null() { None } else { num_i64(value) })
            .unwrap_or(-1);
        let reply_to = if is_reply(&kind) {
            field_i64(&state, "message", -1)
        } else {
            -1
        };
        let draft_id = state
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let base_ids = if thread >= 0 {
            self.views
                .iter()
                .find(|view| view.thread == thread && !view.messages.is_empty())
                .map(|view| view.messages.iter().filter_map(message_id).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let newer_than = self
            .rows
            .iter()
            .filter_map(|row| num_i64(row.get("id")?))
            .max()
            .unwrap_or(-1);
        let has_at = options.at.is_some();
        let record = Record {
            key: field_i64(&state, "key", 0),
            mode: if has_at { "later" } else { "now" }.into(),
            origin: origin.to_owned(),
            slot: slot.to_owned(),
            kind,
            account: field_i64(&state, "account", -1),
            thread,
            reply_to,
            draft_id,
            state,
            options: Options {
                archive: options.archive,
                at: options.at,
            },
            undo_ms: if has_at { 0 } else { undo_ms },
            outbox: -1,
            newer_than,
            deadline: -1,
            held_ms: -1,
            held: false,
            undoing: String::new(),
            undone_draft: Value::Null,
            refused_text: String::new(),
            seen_row: false,
            row_state: String::new(),
            sending_since: 0,
            attempts: 0,
            launched_at: 0,
            message_id: String::new(),
            reply: -1,
            sent_date: 0,
            delivered_at: 0,
            archived: false,
            detached: false,
            phase: "submitting".into(),
            shown: "submitting".into(),
            presented: String::new(),
            last_look: "sending".into(),
            preview: Value::Null,
            preview_failed: false,
            seen_copy: -1,
            seen_copy_loading: true,
            base_ids,
            copy_id: -1,
            copy_thread: -1,
            copy_loading: false,
        };
        let result = record.clone();
        let mut effects = Effects::default();
        let mut list = self.records.clone();
        list.push(record);
        self.set_records(list, now, format_now, &mut effects);
        Outcome::new(result, effects)
    }

    pub fn acked(
        &mut self,
        key: i64,
        outbox: i64,
        send_at_ms: i64,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<Option<Record>> {
        let mut effects = Effects::default();
        let Some(record) = self.record_for(key) else {
            return Outcome::new(None, effects);
        };
        if record.outbox >= 0 {
            return Outcome::new(None, effects);
        }
        let undoing = !record.undoing.is_empty();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.outbox = outbox;
            record.deadline = send_at_ms;
        });
        if undoing {
            effects.undo.push(outbox);
        }
        let result = self.record_for(key).cloned();
        Outcome::new(result, effects)
    }

    pub fn refused(
        &mut self,
        key: i64,
        text: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<Option<Record>> {
        let mut effects = Effects::default();
        let Some(mut last) = self.record_for(key).cloned() else {
            return Outcome::new(None, effects);
        };
        last.refused_text = text.to_owned();
        last.phase = "refused".into();
        self.retire(&last, now, format_now, &mut effects);
        Outcome::new(Some(last), effects)
    }

    pub fn undo(
        &mut self,
        outbox: i64,
        via: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<bool> {
        let mut effects = Effects::default();
        if let Some(record) = self.record_of(outbox) {
            if !record.undoing.is_empty() {
                return Outcome::new(false, effects);
            }
            let key = record.key;
            self.modify_record(key, now, format_now, &mut effects, |record| {
                record.undoing = via.to_owned();
            });
        } else {
            if self.asked.contains_key(&outbox) {
                return Outcome::new(false, effects);
            }
            self.asked.insert(outbox, via.to_owned());
        }
        effects.undo.push(outbox);
        Outcome::new(true, effects)
    }

    pub fn undo_submitting(
        &mut self,
        key: i64,
        via: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<bool> {
        let mut effects = Effects::default();
        let Some(record) = self.record_for(key) else {
            return Outcome::new(false, effects);
        };
        if !record.undoing.is_empty() || record.outbox >= 0 {
            return Outcome::new(false, effects);
        }
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.undoing = via.to_owned();
        });
        Outcome::new(true, effects)
    }

    pub fn undone(
        &mut self,
        outbox: i64,
        draft: Value,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<UndoneResult> {
        let mut effects = Effects::default();
        let Some(record) = self.record_of(outbox).cloned() else {
            let via = self.asked.get(&outbox).cloned().unwrap_or_default();
            self.forget(outbox);
            return Outcome::new(UndoneResult { record: None, via }, effects);
        };
        let key = record.key;
        let via = record.undoing.clone();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.undone_draft = draft;
        });
        let result = UndoneResult {
            record: self.record_for(key).cloned(),
            via,
        };
        Outcome::new(result, effects)
    }

    pub fn undo_failed(
        &mut self,
        outbox: i64,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<Option<Record>> {
        let mut effects = Effects::default();
        self.forget(outbox);
        let Some(before) = self.record_of(outbox).cloned() else {
            return Outcome::new(None, effects);
        };
        if !before.undoing.is_empty() {
            self.modify_record(before.key, now, format_now, &mut effects, |record| {
                record.undoing.clear();
            });
        }
        Outcome::new(Some(before), effects)
    }

    pub fn delivered(
        &mut self,
        outbox: i64,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<bool> {
        let mut effects = Effects::default();
        let Some(record) = self.record_of(outbox).cloned() else {
            return Outcome::new(false, effects);
        };
        self.modify_record(record.key, now, format_now, &mut effects, |record| {
            record.delivered_at = now;
        });
        Outcome::new(true, effects)
    }

    pub fn detach(&mut self, key: i64, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.detached = true;
        });
        Outcome::new((), effects)
    }

    pub fn mark_shown(
        &mut self,
        key: i64,
        shown: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.shown = shown.to_owned();
        });
        Outcome::new((), effects)
    }

    pub fn mark_archived(
        &mut self,
        key: i64,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.archived = true;
        });
        Outcome::new((), effects)
    }

    pub fn mark_presented(
        &mut self,
        key: i64,
        presented: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.presented = presented.to_owned();
        });
        Outcome::new((), effects)
    }

    pub fn move_slot(
        &mut self,
        key: i64,
        slot: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<Option<Record>> {
        let mut effects = Effects::default();
        self.modify_record(key, now, format_now, &mut effects, |record| {
            record.slot = slot.to_owned();
        });
        Outcome::new(self.record_for(key).cloned(), effects)
    }

    pub fn release(&mut self, key: i64, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        if self.record_for(key).is_some() {
            let list: Vec<Record> = self
                .records
                .iter()
                .filter(|record| record.key != key)
                .cloned()
                .collect();
            self.set_records(list, now, format_now, &mut effects);
        }
        Outcome::new((), effects)
    }

    pub fn forget(&mut self, outbox: i64) {
        self.asked.remove(&outbox);
    }

    fn retire(
        &mut self,
        last: &Record,
        now: i64,
        format_now: Option<i64>,
        effects: &mut Effects,
    ) {
        let list: Vec<Record> = self
            .records
            .iter()
            .filter(|record| record.key != last.key)
            .cloned()
            .collect();
        self.set_records(list, now, format_now, effects);
        effects.released.push(last.clone());
    }

    // ---- Holds, observe, progress ----

    fn observe(&self, r: &Record, at: i64) -> Record {
        let row = if r.outbox >= 0 {
            self.row_for(r.outbox)
        } else {
            None
        };
        let outcome = if r.outbox >= 0 {
            self.outcome_for(r.outbox)
        } else {
            None
        };
        let account = self.account_for(r.account);
        let mut seen = r.clone();
        if let Some(row) = row {
            if !r.seen_row {
                seen.seen_row = true;
            }
            let send_at = field_i64(row, "sendAtMs", r.deadline);
            if send_at != r.deadline {
                seen.deadline = send_at;
            }
            let held = held_of(row);
            if held != r.held_ms {
                seen.held_ms = held;
            }
            let message_id = field_str(row, "messageId");
            if message_id != r.message_id {
                seen.message_id = message_id;
            }
            let reply = field_i64(row, "reply", -1);
            if reply != r.reply {
                seen.reply = reply;
            }
            if field_truthy(row, "sentDate") {
                if let Some(sent_date) = field_opt_i64(row, "sentDate") {
                    if sent_date != r.sent_date {
                        seen.sent_date = sent_date;
                    }
                }
            }
            let state = field_str(row, "state");
            if state != r.row_state {
                seen.row_state = state.clone();
                if state == "sending" {
                    seen.sending_since = at;
                } else if r.row_state == "sending"
                    && state == "queued"
                    && !(account_state(account.as_ref()) == "offline"
                        && at - r.sending_since < OFFLINE_PROBE)
                {
                    seen.attempts = r.attempts + 1;
                }
            }
        }
        if let Some(outcome) = outcome {
            if outcome.get("how").and_then(Value::as_str) == Some("sent")
                && field_truthy(outcome, "date")
            {
                if let Some(date) = field_opt_i64(outcome, "date") {
                    if date != r.sent_date {
                        seen.sent_date = date;
                    }
                }
            }
            let copy = outcome.get("copy").filter(|copy| !copy.is_null());
            let copy_message = copy
                .and_then(|copy| field_opt_i64(copy, "message"))
                .unwrap_or(-1);
            if copy_message != r.copy_id {
                seen.copy_id = copy_message;
            }
            let copy_thread = copy
                .and_then(|copy| field_opt_i64(copy, "thread"))
                .unwrap_or(-1);
            if copy_thread != r.copy_thread {
                seen.copy_thread = copy_thread;
            }
            let copy_loading = copy
                .and_then(|copy| copy.get("loading"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if copy_loading != r.copy_loading {
                seen.copy_loading = copy_loading;
            }
        }
        let phase = ep(&seen, row, outcome, account.as_ref(), at);
        let mut target_record = seen.clone();
        target_record.phase = phase.clone();
        let launches = seen.launched_at == 0
            && matches!(
                target(&target_record),
                "sending" | "queued" | "failed" | "delivered"
            );
        if phase == seen.phase && !launches {
            return seen;
        }
        let old_phase = seen.phase.clone();
        let old_status = status_of(&seen);
        let mut next = seen;
        next.phase = phase.clone();
        if phase == "sent" && old_phase != "sent" {
            next.last_look = old_status;
        }
        if launches {
            next.launched_at = at;
        }
        next
    }

    fn with_holds(&self, r: Record, effects: &mut Effects) -> Record {
        if r.mode != "now" || r.outbox < 0 {
            return r;
        }
        if r.phase != "pending" {
            if r.held {
                let mut next = r;
                next.held = false;
                return next;
            }
            return r;
        }
        let want = r.outbox == self.hover_outbox || self.quit_hold;
        if want == r.held {
            return r;
        }
        effects.hold.push((r.outbox, want));
        let mut next = r;
        next.held = want;
        next
    }

    fn over(&self, r: &Record, now: i64) -> bool {
        if r.mode != "now" {
            return r.phase == "sent" || (r.phase == "undone" && r.undoing.is_empty());
        }
        if r.phase == "undone" {
            return r.undoing.is_empty() && (r.shown == "removed" || !r.detached);
        }
        r.phase == "sent"
            && r.shown == "delivered"
            && (self.cardless(r) || (has_card(r) && self.retired(r, now)))
    }

    pub fn hold_for_quit(&mut self, now: i64, format_now: Option<i64>) -> Outcome<()> {
        self.quit_hold = true;
        let mut outcome = self.sync(now, format_now);
        outcome.value = ();
        outcome
    }

    pub fn release_quit_holds(
        &mut self,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<Vec<Record>> {
        let mut effects = Effects::default();
        if !self.quit_hold {
            return Outcome::new(Vec::new(), effects);
        }
        self.quit_hold = false;
        let held: Vec<i64> = self
            .records
            .iter()
            .filter(|r| r.held && r.phase == "pending" && r.outbox != self.hover_outbox)
            .map(|r| r.key)
            .collect();
        let sync_outcome = self.sync(now, format_now);
        effects = sync_outcome.effects;
        let result = held
            .into_iter()
            .filter_map(|key| self.record_for(key).cloned())
            .collect();
        Outcome::new(result, effects)
    }

    pub fn held_outboxes(&self) -> Vec<i64> {
        self.records
            .iter()
            .filter(|r| r.held && r.phase == "pending")
            .map(|r| r.outbox)
            .collect()
    }

    // ---- Sync, publish and plan ----

    pub fn sync(&mut self, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        if !self.records.is_empty() {
            let mut seen = Vec::with_capacity(self.records.len());
            for record in self.records.clone() {
                let observed = self.observe(&record, now);
                let held = self.with_holds(observed, &mut effects);
                seen.push(held);
            }
            if seen != self.records {
                self.records = seen;
                self.revision += 1;
                self.list_sync_impl(now, format_now, &mut effects);
            }
            let retire_list: Vec<Record> = self
                .records
                .iter()
                .filter(|record| self.over(record, now))
                .cloned()
                .collect();
            for record in retire_list {
                self.retire(&record, now, format_now, &mut effects);
            }
        }
        self.publish_impl(now, format_now, &mut effects);
        self.plan_impl(now);
        Outcome::new((), effects)
    }

    fn publish_impl(&mut self, now: i64, format_now: Option<i64>, effects: &mut Effects) {
        let live: Vec<Record> = self
            .records
            .iter()
            .filter(|record| record.mode == "now")
            .cloned()
            .collect();
        self.publish_cover_impl(now, format_now, effects);
        let status = self.rows_of(&live, now);
        if status != self.row_status {
            self.row_status = status;
        }
        let mut outgoing: BTreeMap<i64, Vec<OutgoingItem>> = BTreeMap::new();
        for record in live.iter().filter(|record| has_card(record)) {
            outgoing
                .entry(record.thread)
                .or_default()
                .push(OutgoingItem {
                    kind: "outgoing".into(),
                    key: format!("o{}", record.outbox),
                    message_id: -(record.outbox + 1),
                    at: record.launched_at,
                });
        }
        if outgoing != self.outgoing {
            self.outgoing = outgoing;
        }
        self.ask_previews_impl(effects);
    }

    fn rows_of(&self, live: &[Record], now: i64) -> BTreeMap<i64, RowStatus> {
        fn rank(status: &str) -> i32 {
            match status {
                "notSent" => 4,
                "sending" => 3,
                "queued" => 2,
                "countdown" => 1,
                _ => 0,
            }
        }
        fn name(target: &str) -> Option<&'static str> {
            match target {
                "pending" => Some("countdown"),
                "sending" => Some("sending"),
                "queued" => Some("queued"),
                "failed" => Some("notSent"),
                _ => None,
            }
        }
        let mut out: BTreeMap<i64, RowStatus> = BTreeMap::new();
        for record in live {
            let target = target(record);
            let back = target == "unfolding" && record.shown == "pending";
            let status = if back { Some("countdown") } else { name(target) };
            let Some(status) = status else {
                continue;
            };
            if !is_reply(&record.kind) || record.thread < 0 || record.phase == "submitting" {
                continue;
            }
            let item = if status != "countdown" {
                RowStatus::plain(status)
            } else {
                let seconds = if record.phase == "pending" {
                    Some(seconds_left(record, now))
                } else if back {
                    self.row_status
                        .get(&record.thread)
                        .and_then(|old| old.seconds)
                } else {
                    None
                };
                RowStatus::countdown(seconds)
            };
            let replace = match out.get(&record.thread) {
                None => true,
                Some(old) => {
                    let sooner = old.status == "countdown"
                        && status == "countdown"
                        && item.seconds.unwrap_or(0) < old.seconds.unwrap_or(0);
                    rank(status) > rank(&old.status) || sooner
                }
            };
            if replace {
                out.insert(record.thread, item);
            }
        }
        out
    }

    pub fn publish(&mut self, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        self.publish_impl(now, format_now, &mut effects);
        Outcome::new((), effects)
    }

    pub fn publish_cover(&mut self, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        self.publish_cover_impl(now, format_now, &mut effects);
        Outcome::new((), effects)
    }

    fn plan_impl(&mut self, now: i64) {
        let mut edge = f64::INFINITY;
        let mut tick = f64::INFINITY;
        for record in &self.records {
            if record.mode != "now" || record.outbox < 0 {
                continue;
            }
            if record.phase == "pending" && record.held_ms < 0 {
                edge = edge.min(record.deadline as f64);
                let left = (record.deadline - now).max(0);
                let tick_left = left - (((left as f64 / 1000.0).ceil() as i64) - 1) * 1000;
                tick = tick.min(tick_left as f64);
            }
            if record.row_state == "sending" && record.phase == "queued" {
                edge = edge.min((record.sending_since + OFFLINE_PROBE) as f64);
            }
        }
        self.timers.edge_generation += 1;
        self.timers.tick_generation += 1;
        if edge.is_finite() {
            self.timers.edge_ms = Some((edge - now as f64 + 1.0).max(1.0));
        } else {
            self.timers.edge_ms = None;
        }
        if tick.is_finite() {
            self.timers.tick_ms = Some(tick.max(16.0));
        } else {
            self.timers.tick_ms = None;
        }
    }

    pub fn plan(&mut self, now: i64) -> Outcome<()> {
        self.plan_impl(now);
        Outcome::new((), Effects::default())
    }

    // ---- Events from the reader ----

    pub fn previewed(
        &mut self,
        outbox: i64,
        json: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        let Some(record) = self.record_of(outbox).cloned() else {
            return Outcome::new((), effects);
        };
        let answer = parse_value(json);
        if !answer.get("view").map(js_truthy).unwrap_or(false) {
            self.modify_record(record.key, now, format_now, &mut effects, |record| {
                record.preview_failed = true;
            });
            return Outcome::new((), effects);
        }
        let mut preview = Map::new();
        for key in ["pendingId", "messageId", "thread", "view"] {
            if let Some(value) = answer.get(key) {
                preview.insert(key.into(), value.clone());
            }
        }
        self.modify_record(record.key, now, format_now, &mut effects, |record| {
            record.preview = Value::Object(preview);
        });
        Outcome::new((), effects)
    }

    pub fn messages_follow(&mut self, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        self.publish_cover_impl(now, format_now, &mut effects);
        if !self.records.is_empty() {
            effects.schedule = true;
        }
        Outcome::new((), effects)
    }

    pub fn add_view(
        &mut self,
        id: &str,
        thread: i64,
        messages_json: &str,
        has_reader: bool,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        let messages = parse_array(messages_json);
        self.views.retain(|view| view.id != id);
        self.views.push(ViewState {
            id: id.to_owned(),
            thread,
            messages,
            messages_version: 1,
            shown_version: 0,
            has_reader,
            is_main: false,
            covered_ids: String::new(),
            previews_asked: BTreeSet::new(),
        });
        self.publish_cover_impl(now, format_now, &mut effects);
        if !self.records.is_empty() {
            effects.schedule = true;
        }
        self.ask_previews_impl(&mut effects);
        Outcome::new((), effects)
    }

    pub fn remove_view(&mut self, id: &str, _now: i64, _format_now: Option<i64>) -> Outcome<()> {
        self.views.retain(|view| view.id != id);
        let mut effects = Effects::default();
        if !self.records.is_empty() {
            effects.schedule = true;
        }
        Outcome::new((), effects)
    }

    pub fn ask_previews(&mut self) -> Outcome<()> {
        let mut effects = Effects::default();
        self.ask_previews_impl(&mut effects);
        Outcome::new((), effects)
    }

    // ---- Thread list of replies on their way ----

    fn listed(&self, r: &Record) -> bool {
        (r.reply >= 0 || r.reply_to >= 0)
            && r.thread >= 0
            && r.launched_at > 0
            && !self.list.done.contains_key(&r.outbox)
            && r.shown != "submitting"
            && r.shown != "pending"
    }

    pub fn parts_of(&self, r: &Record) -> Option<ListParts> {
        if let Some(parts) = self.list.parts.get(&r.outbox) {
            return Some(parts.clone());
        }
        let view = preview_view(r)?;
        let snippet = view
            .get("snippet")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let files = view
            .get("attachments")
            .and_then(Value::as_array)
            .is_some_and(|files| !files.is_empty());
        Some(ListParts { snippet, files })
    }

    pub fn list_entry(&self, r: &Record, format_now: Option<i64>) -> ListEntry {
        let parts = self.parts_of(r);
        let outcome = self.outcome_for(r.outbox);
        let date = if r.phase == "sent" && r.sent_date > 0 {
            r.sent_date
        } else {
            let base = format_now.unwrap_or(r.launched_at);
            (base as f64 / 1000.0).floor() as i64
        };
        let message_id = if !r.message_id.is_empty() {
            r.message_id.clone()
        } else {
            outcome
                .and_then(|outcome| outcome.get("messageId"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let files = parts.as_ref().map_or_else(
            || {
                r.state
                    .get("attachments")
                    .and_then(Value::as_array)
                    .is_some_and(|files| !files.is_empty())
            },
            |parts| parts.files,
        );
        ListEntry {
            thread: r.thread,
            account: r.account,
            date,
            snippet: parts.map_or_else(String::new, |parts| parts.snippet),
            files,
            message_id,
            draft_key: r.draft_id.clone(),
        }
    }

    fn list_sync_impl(&mut self, now: i64, format_now: Option<i64>, effects: &mut Effects) {
        let mut kept = self.list.kept.clone();
        let mut asked: Vec<i64> = Vec::new();
        for record in self.records.clone() {
            if record.outbox < 0 || record.mode != "now" || !is_reply(&record.kind) {
                continue;
            }
            if record.phase == "undone" || record.phase == "refused" {
                kept.remove(&record.outbox);
                continue;
            }
            if self.parts_of(&record).is_none() && !self.list.asked.contains_key(&record.outbox) {
                asked.push(record.outbox);
            }
            if self.listed(&record) {
                kept.insert(
                    record.outbox,
                    ListKept {
                        entry: self.list_entry(&record, format_now),
                        at: record.launched_at,
                        known: self.parts_of(&record).is_some(),
                    },
                );
            }
        }
        let mut next: Option<i64> = None;
        let mut shown: Vec<ListEntry> = Vec::new();
        let ids: Vec<i64> = kept.keys().copied().collect();
        for id in ids {
            let outcome = self.outcome_for(id).cloned();
            let remove = {
                let item = kept.get(&id).expect("kept id");
                let outcome = outcome.as_ref();
                let undone = outcome
                    .and_then(|outcome| outcome.get("how"))
                    .and_then(Value::as_str)
                    == Some("undone");
                let moved = outcome
                    .and_then(|outcome| outcome.get("copy"))
                    .filter(|copy| js_truthy(copy))
                    .map(|copy| {
                        copy.get("thread").and_then(num_i64).unwrap_or(i64::MIN)
                            != item.entry.thread
                    })
                    .unwrap_or(false);
                self.list.done.contains_key(&id)
                    || now - item.at >= LIST_LIFE
                    || undone
                    || moved
            };
            if remove {
                kept.remove(&id);
                continue;
            }
            if let Some(parts) = self.list.parts.get(&id).cloned() {
                if let Some(item) = kept.get_mut(&id) {
                    if !item.known {
                        item.known = true;
                        item.entry.snippet = parts.snippet;
                        item.entry.files = parts.files;
                    }
                }
            }
            let item = kept.get(&id).expect("kept id");
            if item.known || now - item.at >= LIST_WAIT {
                shown.push(item.entry.clone());
            } else {
                next = Some(
                    next.map_or(item.at + LIST_WAIT, |value| value.min(item.at + LIST_WAIT)),
                );
            }
            next = Some(next.map_or(item.at + LIST_LIFE, |value| value.min(item.at + LIST_LIFE)));
        }
        let live: HashSet<i64> = self.records.iter().map(|record| record.outbox).collect();
        let keep_id = |id: i64| kept.contains_key(&id) || live.contains(&id);
        self.list.parts.retain(|id, _| keep_id(*id));
        self.list.done.retain(|id, _| keep_id(*id));
        self.list.asked.retain(|id, _| keep_id(*id));
        for id in &asked {
            self.list.asked.insert(*id, true);
        }
        if kept != self.list.kept {
            self.list.kept = kept;
        }
        let json = serde_json::to_string(&shown).unwrap_or_else(|_| "[]".into());
        if json != self.list.sending {
            self.list.sending = json;
        }
        self.timers.list_generation += 1;
        if let Some(next) = next {
            self.timers.list_ms = Some((next - now).max(1) as f64);
        } else {
            self.timers.list_ms = None;
        }
        for id in asked {
            effects.list_preview_wanted.push(id);
        }
    }

    pub fn list_sync(&mut self, now: i64, format_now: Option<i64>) -> Outcome<()> {
        let mut effects = Effects::default();
        self.list_sync_impl(now, format_now, &mut effects);
        Outcome::new((), effects)
    }

    pub fn list_previewed(
        &mut self,
        outbox: i64,
        json: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        let answer = parse_value(json);
        let view = answer.get("view");
        if !view.map(js_truthy).unwrap_or(false) || self.list.parts.contains_key(&outbox) {
            return Outcome::new((), effects);
        }
        let view = view.expect("view");
        let snippet = view
            .get("snippet")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let files = view
            .get("attachments")
            .and_then(Value::as_array)
            .is_some_and(|files| !files.is_empty());
        self.list
            .parts
            .insert(outbox, ListParts { snippet, files });
        self.list_sync_impl(now, format_now, &mut effects);
        Outcome::new((), effects)
    }

    pub fn list_converged(
        &mut self,
        thread: i64,
        message_id: &str,
        now: i64,
        format_now: Option<i64>,
    ) -> Outcome<()> {
        let mut effects = Effects::default();
        let id = self.list.kept.iter().find_map(|(id, item)| {
            (item.entry.thread == thread && item.entry.message_id == message_id).then_some(*id)
        });
        let Some(id) = id else {
            return Outcome::new((), effects);
        };
        self.list.done.insert(id, true);
        self.list_sync_impl(now, format_now, &mut effects);
        Outcome::new((), effects)
    }

    // ---- Derived outputs ----

    pub fn outputs(&self) -> Outputs {
        let held_outbox = self
            .records
            .iter()
            .rev()
            .find(|r| r.held && r.phase == "pending")
            .map_or(-1, |r| r.outbox);
        let undoable = self
            .records
            .iter()
            .rev()
            .find(|r| r.mode == "now" && r.undoing.is_empty() && target(r) == "pending")
            .cloned();
        let live: Vec<&Record> = self.records.iter().filter(|r| r.mode == "now").collect();
        let acked = live
            .iter()
            .filter(|r| r.outbox >= 0 && r.phase == "submitting")
            .count() as i64;
        let unacked: Vec<Record> = live
            .iter()
            .filter(|r| r.outbox < 0)
            .map(|r| (*r).clone())
            .collect();
        let unlinked = self.unlinked_rows(&unacked).len() as i64;
        let unacked_waiting = acked + (unacked.len() as i64 - unlinked).max(0);
        let quiet = self
            .rows
            .iter()
            .filter(|row| {
                let id = field_i64(row, "id", i64::MIN);
                let Some(record) = self.records.iter().find(|record| record.outbox == id) else {
                    return false;
                };
                matches!(target(record), "pending" | "sending")
            })
            .count() as i64;
        let unacked_all: Vec<Record> = self
            .records
            .iter()
            .filter(|r| r.mode == "now" && r.outbox < 0)
            .cloned()
            .collect();
        let quiet_count = quiet
            + (unacked_all.len() as i64).min(self.unlinked_rows(&unacked_all).len() as i64);
        Outputs {
            records: self.records.clone(),
            revision: self.revision,
            asked: self.asked.clone(),
            row_status: self.row_status.clone(),
            outgoing: self.outgoing.clone(),
            held_outbox,
            undoable,
            unacked_waiting,
            quiet_count,
            copies_told: self.copies_told.clone(),
            list_sending: self.list.sending.clone(),
            list_kept: self.list.kept.clone(),
            list_parts: self.list.parts.clone(),
            list_asked: self.list.asked.clone(),
            list_done: self.list.done.clone(),
            quit_hold: self.quit_hold,
            hourly_running: self.records.iter().any(|r| r.phase == "sent"),
            timers: self.timers.plan(),
        }
    }

    fn unlinked_rows(&self, unacked: &[Record]) -> Vec<&Value> {
        if unacked.is_empty() {
            return Vec::new();
        }
        let after = unacked
            .iter()
            .map(|record| record.newer_than)
            .min()
            .unwrap_or(-1);
        self.rows
            .iter()
            .filter(|row| {
                let id = field_i64(row, "id", i64::MIN);
                id > after && !self.records.iter().any(|record| record.outbox == id)
            })
            .collect()
    }

    pub fn set_done(&mut self, done: Vec<Value>, now: i64, format_now_ms: i64) -> Outcome<()> {
        self.done = done;
        let mut effects = Effects::default();
        self.list_sync_impl(now, format_now_option(format_now_ms), &mut effects);
        Outcome::new((), effects)
    }

    pub fn outputs_list_kept(&self) -> &BTreeMap<i64, ListKept> {
        &self.list.kept
    }

    pub fn list_sending(&self) -> &str {
        &self.list.sending
    }

    pub fn revision(&self) -> i64 {
        self.revision
    }

    pub fn quit_hold(&self) -> bool {
        self.quit_hold
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn rows_of_for(&self, live: &[Record], now: i64) -> BTreeMap<i64, RowStatus> {
        self.rows_of(live, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reply(key: i64) -> Value {
        json!({ "key": key, "kind": "reply", "account": 1, "thread": 7, "message": 70,
                "draftId": format!("d{key}"), "subject": "Re: Car" })
    }

    fn message(key: i64) -> Value {
        json!({ "key": key, "kind": "new", "account": 1, "thread": -1, "message": -1,
                "draftId": format!("d{key}"), "subject": "Car" })
    }

    fn row(id: i64, state: &str, fields: Value) -> Value {
        let mut value = json!({
            "id": id, "account": 1, "messageId": format!("m{id}@example.com"), "reply": 70,
            "subject": "Re: Car", "to": ["Lina"], "sendAt": 0, "sendAtMs": 100_010_000,
            "undoWindow": state == "queued", "heldMs": null, "sentDate": null, "state": state,
            "reason": "", "failure": null, "scheduled": false, "cancelOnReply": false
        });
        if let (Some(target), Some(extra)) = (value.as_object_mut(), fields.as_object()) {
            for (key, entry) in extra {
                target.insert(key.clone(), entry.clone());
            }
        }
        value
    }

    fn outcome(id: i64, how: &str, date: Option<i64>) -> Value {
        json!({ "id": id, "account": 1, "messageId": format!("m{id}@example.com"), "how": how,
                "atMs": 0, "date": date, "copy": null })
    }

    fn tracker() -> Tracker {
        let mut t = Tracker::new();
        t.set_accounts(vec![json!({ "id": 1 })]);
        t.set_account_states(vec![json!({ "id": 1, "state": "idle", "blocked": {} })]);
        t
    }

    #[test]
    fn phase_rules_and_via_names() {
        let mut r = Record::default();
        r.kind = "reply".into();
        r.mode = "now".into();
        r.undo_ms = 10_940;
        r.outbox = 5;
        r.phase = "submitting".into();
        let account = json!({ "id": 1, "state": "idle", "blocked": {} });
        let row_value = row(5, "queued", json!({ "sendAtMs": 1000 }));
        assert_eq!(ep(&r, Some(&row_value), None, Some(&account), 500), "pending");
        assert_eq!(ep(&r, Some(&row_value), None, Some(&account), 1500), "overdue");
        let mut signing = account.clone();
        signing["state"] = json!("signIn");
        assert_eq!(ep(&r, Some(&row_value), None, Some(&signing), 1500), "auth");
        assert_eq!(ep(&r, Some(&row_value), None, None, 500), "undone");
        assert_eq!(target(&r), "pending");
        r.undo_ms = 0;
        r.outbox = 5;
        assert_eq!(target(&r), "sending");
        r.outbox = -1;
        assert_eq!(target(&r), "pending");
        assert_eq!(via_for("toast"), "toast");
        assert_eq!(via_for("z"), "shortcut");
        assert_eq!(via_for("card"), "message_card");
        assert_eq!(via_for("outbox"), "button");
        assert_eq!(via_for("delete"), "");
        assert!(is_reply("replyAll") && is_reply("replyList") && !is_reply("forward"));
        assert_eq!(seconds_left(&Record { undo_ms: 10_940, deadline: 5000, ..Default::default() }, 0), 5);
        assert_eq!(hold(&row(1, "queued", json!({ "heldMs": 1200 }))), 1200);
        assert_eq!(hold(&row(1, "queued", json!({ "heldMs": null }))), -1);
    }

    fn hold(row: &Value) -> i64 {
        held_of(row)
    }

    #[test]
    fn six_orders_end_same_sent_record() {
        for order in [
            ["ack", "row", "out"],
            ["ack", "out", "row"],
            ["row", "ack", "out"],
            ["row", "out", "ack"],
            ["out", "ack", "row"],
            ["out", "row", "ack"],
        ] {
            let mut t = tracker();
            let now = 100_000;
            t.begin(reply(1), Options::default(), "reply", "flow", 10_940, now, None);
            for fact in order {
                match fact {
                    "ack" => {
                        t.acked(1, 5, now + 10_000, now, None);
                    }
                    "row" => t.set_rows(vec![row(5, "sending", json!({}))]),
                    _ => {
                        t.rows_push_test(outcome(5, "sent", Some(1_765_900_000)));
                    }
                }
                t.sync(now, None);
            }
            t.set_rows(Vec::new());
            t.mark_shown(1, "delivered", now, None);
            let out = t.sync(now, None);
            let released: Vec<&Record> = out.effects.released.iter().collect();
            assert_eq!(t.records().len(), 0);
            assert_eq!(released.len(), 1);
            assert_eq!(released[0].key, 1);
            assert_eq!(released[0].outbox, 5);
            assert_eq!(released[0].phase, "sent");
            assert_eq!(released[0].sent_date, 1_765_900_000);
            assert!(out.effects.undo.is_empty());
            assert!(out.effects.hold.is_empty());
            let outputs = t.outputs();
            assert_eq!(outputs.unacked_waiting, 0);
            assert_eq!(outputs.quiet_count, 0);
        }
    }

    #[test]
    fn undos_and_holds() {
        let now = 100_000;
        let mut t = tracker();
        t.begin(message(4), Options::default(), "sheet", "flow", 10_940, now, None);
        t.acked(4, 10, now + 10_000, now, None);
        t.set_rows(vec![row(10, "queued", json!({ "sendAtMs": now + 10_000 }))]);
        t.sync(now, None);
        assert_eq!(t.record_for(4).unwrap().phase, "pending");
        let undo = t.undo(10, "toast", now, None);
        assert!(undo.value);
        assert_eq!(undo.effects.undo, vec![10]);
        assert_eq!(t.record_for(4).unwrap().undoing, "toast");
        assert!(!t.undo(10, "z", now, None).value);
        let failed = t.undo_failed(10, now, None);
        assert_eq!(failed.value.unwrap().undoing, "toast");
        assert_eq!(t.record_for(4).unwrap().undoing, "");
        t.sync(now, None);
        assert_eq!(t.record_for(4).unwrap().phase, "pending");
        t.set_hover_outbox(10);
        let held = t.sync(now, None);
        assert_eq!(held.effects.hold, vec![(10, true)]);
        assert_eq!(t.outputs().held_outbox, 10);
        let quit = t.hold_for_quit(now, None);
        assert!(quit.effects.hold.is_empty());
        t.set_hover_outbox(-1);
        let released = t.release_quit_holds(now, None);
        assert_eq!(released.effects.hold, vec![(10, false)]);
        assert_eq!(released.value.len(), 1);
        assert_eq!(released.value[0].outbox, 10);
    }

    #[test]
    fn offline_probe_and_timers() {
        let mut t = tracker();
        t.set_account_states(vec![json!({ "id": 1, "state": "offline", "blocked": {} })]);
        let now = 100_000;
        t.begin(message(14), Options::default(), "sheet", "flow", 0, now, None);
        t.acked(14, 23, -1, now, None);
        t.set_rows(vec![row(23, "sending", json!({ "undoWindow": false }))]);
        t.sync(now, None);
        assert_eq!(t.record_for(14).unwrap().phase, "queued");
        let timers = t.outputs().timers;
        assert_eq!(timers.edge_ms, Some((now + 400 - now + 1) as f64));
        t.set_rows(vec![row(23, "queued", json!({ "undoWindow": false }))]);
        t.sync(now, None);
        assert_eq!(t.record_for(14).unwrap().phase, "queued");
        assert_eq!(t.record_for(14).unwrap().attempts, 0);
        let at = now + 401;
        t.set_rows(vec![row(23, "sending", json!({ "undoWindow": false }))]);
        t.sync(at, None);
        assert_eq!(t.record_for(14).unwrap().phase, "queued");
        t.sync(at + 400, None);
        assert_eq!(t.record_for(14).unwrap().phase, "sending");
        t.set_rows(vec![row(23, "queued", json!({ "undoWindow": false }))]);
        t.sync(at + 400, None);
        assert_eq!(t.record_for(14).unwrap().attempts, 1);
        assert_eq!(t.record_for(14).unwrap().phase, "queued");
    }

    #[test]
    fn counts_before_ack_and_after_link() {
        let mut t = tracker();
        t.set_rows(vec![row(20, "failed", json!({ "reason": "550 No such user" }))]);
        let now = 100_000;
        t.begin(message(11), Options::default(), "sheet", "flow", 10_940, now, None);
        let out = t.outputs();
        assert_eq!(out.unacked_waiting, 1);
        assert_eq!(out.quiet_count, 0);
        t.set_rows(vec![
            row(20, "failed", json!({ "reason": "550 No such user" })),
            row(21, "queued", json!({})),
        ]);
        let out = t.outputs();
        assert_eq!(out.unacked_waiting, 0);
        assert_eq!(out.quiet_count, 1);
        t.acked(11, 21, now + 10_000, now, None);
        t.sync(now, None);
        let out = t.outputs();
        assert_eq!(out.unacked_waiting, 0);
        assert_eq!(out.quiet_count, 1);
    }

    #[test]
    fn cover_copies_and_cards() {
        let mut t = tracker();
        t.set_view(
            MAIN_VIEW,
            7,
            &serde_json::to_string(&json!([
                { "id": 41, "draft": true, "draft_key": "d12" },
                { "id": 42, "draft": false, "draft_key": null },
                { "id": 43, "draft": true, "draft_key": "another" }
            ]))
            .unwrap(),
            true,
            true,
            true,
        );
        let now = 100_000;
        let out = t.begin(reply(12), Options::default(), "reply", "flow", 10_940, now, None);
        assert!(out.effects.schedule);
        let out = t.messages_follow(now, None);
        let update = out.effects.shown.iter().find(|u| u.id == MAIN_VIEW).unwrap();
        assert_eq!(update.covered_ids, "41");
        assert_eq!(t.records().len(), 1);
        t.acked(12, 10, -1, now, None);
        t.previewed(
            10,
            &serde_json::to_string(&json!({
                "outbox": 10, "pendingId": -11, "messageId": "x", "thread": 7,
                "view": { "id": -11 }
            }))
            .unwrap(),
            now,
            None,
        );
        t.set_rows(vec![row(10, "sending", json!({ "reply": 3, "messageId": "a@example.test" }))]);
        t.sync(now, None);
        assert_eq!(t.rows_of_for(&t.records().to_vec(), now)[&7].status, "sending");
        assert_eq!(t.outgoing_for(7).len(), 1);
        // A draft with the send's Message-ID is covered, never the copy.
        let out = t.publish_cover(now, None);
        assert!(out.effects.shown.is_empty());
        assert_eq!(t.record_for(12).unwrap().phase, "sending");
        assert_eq!(t.resolve(-11), -11);
    }

    #[test]
    fn list_entries_and_convergence() {
        let mut t = tracker();
        let now = 1_765_900_000_000;
        t.set_view(
            MAIN_VIEW,
            7,
            &serde_json::to_string(&json!([])).unwrap(),
            true,
            true,
            true,
        );
        let out = t.begin(reply(1), Options::default(), "reply", "flow", 0, now, Some(now));
        let _ = out;
        t.acked(1, 10, -1, now, Some(now));
        t.previewed(
            10,
            &serde_json::to_string(&json!({
                "outbox": 10, "pendingId": -11, "messageId": "m@example.com", "thread": 7,
                "view": { "id": -11, "snippet": "Hello", "attachments": [] }
            }))
            .unwrap(),
            now,
            Some(now),
        );
        t.set_rows(vec![row(10, "sending", json!({ "messageId": "m@example.com" }))]);
        t.sync(now, Some(now));
        t.mark_shown(1, "launched", now, Some(now));
        let out = t.outputs();
        let entry = &out.list_kept[&10];
        assert_eq!(entry.entry.thread, 7);
        assert_eq!(entry.entry.message_id, "m@example.com");
        assert_eq!(entry.entry.snippet, "Hello");
        assert_eq!(entry.entry.files, false);
        assert!(entry.known);
        assert!(out.list_sending.contains("m@example.com"));
        let out = t.list_converged(7, "m@example.com", now, Some(now));
        let _ = out;
        assert!(t.outputs().list_done.contains_key(&10));
        assert_eq!(t.outputs().list_sending, "[]");
    }
}

#[cfg(test)]
impl Tracker {
    fn rows_push_test(&mut self, value: Value) {
        self.done.push(value);
    }
}
