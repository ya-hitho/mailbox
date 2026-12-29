//! Toolkit-free state and decisions for `SendStage.qml` (docs/adr/0028).
//!
//! The module owns the per-send play bookkeeping (`plays`, `running` derived from active steps)
//! and every rule that picks the next step of a send: the card or pill path, the fold and unfold
//! decisions, the countdown plan, wake timing, hand scroll and finish plans, and undo/reverse
//! state. QML keeps the item tree, geometry mapping, animations and shell, `ShaderEffectSource`
//! stills, timers, QML object identity, localized strings and the imperative QML mutations. The
//! input records are plain JSON snapshots; results are JSON descriptors with an ordered `ops`
//! list for the QML wrappers to apply.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value, json};

/// A card's page waits this long at most; then the card comes with a fade.
pub const PAGE_WAIT_MS: i64 = 400;
/// Another fold or unfold has the shell: this one waits this long before it asks again.
pub const FOLD_WAIT_MS: i64 = 50;
/// The list keeps its updates while its rows slide, at most this long.
pub const INBOX_HOLD_MS: i64 = 700;
/// A frame that never comes (a window that stopped drawing) holds no step back.
pub const GRAB_WAIT_MS: i64 = 500;

fn js_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number
            .as_f64()
            .is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

fn value_f64(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key)
}

fn field_bool(value: &Value, key: &str) -> bool {
    js_truthy(field(value, key))
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    value_f64(field(value, key)).unwrap_or(default)
}

fn field_i64(value: &Value, key: &str, default: i64) -> i64 {
    field_f64(value, key, default as f64).trunc() as i64
}

fn field_str<'a>(value: &'a Value, key: &str) -> &'a str {
    field(value, key).and_then(Value::as_str).unwrap_or("")
}

fn field_string(value: &Value, key: &str) -> String {
    field_str(value, key).to_owned()
}

fn ctx_bool(ctx: &Value, key: &str) -> bool {
    field_bool(ctx, key)
}

fn ctx_str<'a>(ctx: &'a Value, key: &str) -> &'a str {
    field_str(ctx, key)
}

fn ctx_f64(ctx: &Value, key: &str, default: f64) -> f64 {
    field_f64(ctx, key, default)
}

fn json_number(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        json!(number as i64)
    } else {
        serde_json::Number::from_f64(number)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn key_value_from_f64(key: f64) -> Value {
    json_number(key)
}

fn key_id_from_value(value: &Value) -> String {
    if let Some(number) = value_f64(Some(value)) {
        if number.fract() == 0.0 {
            format!("{}", number as i64)
        } else {
            format!("{number}")
        }
    } else if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        if let Ok(number) = trimmed.parse::<i64>() {
            number.to_string()
        } else if let Ok(number) = trimmed.parse::<f64>() {
            if number.fract() == 0.0 {
                format!("{}", number as i64)
            } else {
                format!("{number}")
            }
        } else {
            trimmed.to_owned()
        }
    } else {
        serde_json::to_string(value).unwrap_or_else(|_| "null".into())
    }
}

fn key_id_from_key(key: f64) -> String {
    if key.fract() == 0.0 {
        format!("{}", key as i64)
    } else {
        format!("{key}")
    }
}

/// One send's motion state, exactly the field shape QML and tests expect.
#[derive(Debug, Clone)]
struct Play {
    key_value: Value,
    step: String,
    shown: String,
    ack_at: i64,
    undo_at: i64,
    reversed: bool,
    jump: bool,
    at_end: bool,
    launch_at: i64,
    showing: String,
    waits_restore: bool,
    restored: bool,
    has_card: bool,
}

impl Play {
    fn new(key_value: Value) -> Self {
        Self {
            key_value,
            step: String::new(),
            shown: String::new(),
            ack_at: 0,
            undo_at: 0,
            reversed: false,
            jump: false,
            at_end: false,
            launch_at: 0,
            showing: String::new(),
            waits_restore: false,
            restored: false,
            has_card: false,
        }
    }

    fn to_value(&self) -> Value {
        json!({
            "key": self.key_value,
            "step": self.step,
            "shown": self.shown,
            "ackAt": self.ack_at,
            "undoAt": self.undo_at,
            "reversed": self.reversed,
            "jump": self.jump,
            "card": Value::Null,
            "atEnd": self.at_end,
            "launchAt": self.launch_at,
            "showing": self.showing,
            "waitsRestore": self.waits_restore,
            "host": Value::Null,
            "restored": self.restored,
        })
    }
}

/// A record snapshot passed from QML (`SendTracker.records`).
#[derive(Debug, Clone, Default)]
struct Rec {
    key: f64,
    key_value: Value,
    mode: String,
    origin: String,
    slot: String,
    kind: String,
    thread: i64,
    reply: i64,
    preview_thread: i64,
    archive: bool,
    outbox: i64,
    undoing: String,
    shown: String,
    presented: String,
    archived: bool,
    target: String,
}

impl Rec {
    fn parse(value: &Value) -> Option<Self> {
        if value.is_null() {
            return None;
        }
        let object = value.as_object()?;
        let key = value_f64(object.get("key"))?;
        Some(Self {
            key,
            key_value: key_value_from_f64(key),
            mode: field_string(value, "mode"),
            origin: field_string(value, "origin"),
            slot: field_string(value, "slot"),
            kind: field_string(value, "kind"),
            thread: field_i64(value, "thread", -1),
            reply: field_i64(value, "reply", -1),
            preview_thread: field_i64(value, "previewThread", -1),
            archive: field_bool(value, "archive"),
            outbox: field_i64(value, "outbox", -1),
            undoing: field_string(value, "undoing"),
            shown: field_string(value, "shown"),
            presented: field_string(value, "presented"),
            archived: field_bool(value, "archived"),
            target: field_string(value, "target"),
        })
    }

    fn id(&self) -> String {
        key_id_from_value(&self.key_value)
    }
}

fn parse_records(json_text: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(json_text)
        .ok()
        .and_then(|parsed| parsed.as_array().cloned())
        .unwrap_or_default()
}

fn parse_optional_record(json_text: &str) -> Option<Rec> {
    let value: Value = serde_json::from_str(json_text).unwrap_or(Value::Null);
    Rec::parse(&value)
}

fn parse_context(json_text: &str) -> Value {
    serde_json::from_str(json_text).unwrap_or(Value::Null)
}

/// The card or pill path decision: a same-account reply in the thread on screen, in a reader that
/// shows and a visible window, has its own card.
fn card_path(rec: &Rec, thread: f64, reader_shows: bool, window_visible: bool) -> bool {
    rec.origin != "window"
        && crate::send_tracker::is_reply(&rec.kind)
        && (rec.reply >= 0 || rec.preview_thread >= 0)
        && !rec.archive
        && (rec.thread as f64) == thread
        && reader_shows
        && window_visible
}

fn card_path_ctx(rec: &Rec, ctx: &Value) -> bool {
    card_path(
        rec,
        ctx_f64(ctx, "thread", -1.0),
        ctx_bool(ctx, "readerShows"),
        ctx_bool(ctx, "windowVisible"),
    )
}

/// Whether a target's change is news the person must see even after the pill closed.
pub fn news(target: &str) -> bool {
    target == "failed" || target == "queued"
}

/// The pill step that shows `target`.
pub fn pill_step_for(target: &str) -> &'static str {
    match target {
        "sending" => "retext",
        "queued" => "queuedPill",
        "failed" => "failPill",
        "delivered" => "sentPill",
        "removed" => "leave",
        _ => "",
    }
}

/// The wake plan for a step that waits until `at`.
pub fn wake_plan(wake_running: bool, wake_due: f64, at: f64, now: f64) -> Value {
    if wake_running && wake_due <= at {
        return json!({"set": false});
    }
    let interval = (at - now).max(1.0);
    json!({"set": true, "due": at, "intervalMs": interval})
}

/// The countdown plan of the visible pills.
pub fn countdown_plan(slots: &[Value]) -> Value {
    let mut updates = Vec::new();
    let mut next: Option<i64> = None;
    for (index, slot) in slots.iter().enumerate() {
        if field_bool(slot, "skip") {
            continue;
        }
        let has_record = field_bool(slot, "hasRecord");
        let undo_ms = field_i64(slot, "undoMs", 0);
        let undoing = field_string(slot, "undoing");
        let target = field_string(slot, "target");
        if !has_record || undo_ms <= 0 || !undoing.is_empty() || target != "pending" {
            updates.push(json!({"index": index, "active": false, "held": false}));
            continue;
        }
        let left = field_i64(slot, "leftMs", 0);
        let held_ms = field_i64(slot, "heldMs", -1);
        let fold_ms = field_i64(slot, "foldMs", 0);
        let quit_hold = field_bool(slot, "quitHold");
        updates.push(json!({
            "index": index,
            "active": true,
            "held": quit_hold,
            "countdownWindow": undo_ms - fold_ms,
            "countdownLeft": left,
        }));
        if left > 0 && held_ms < 0 {
            let rem = left % 1000;
            let step = if rem == 0 { 1000 } else { rem };
            next = Some(next.map_or(step, |current| current.min(step)));
        }
    }
    match next {
        Some(step) => json!({"updates": updates, "stop": false, "intervalMs": step + 1}),
        None => json!({"updates": updates, "stop": true}),
    }
}

/// Whether a hand scroll during a rise ends the step at once.
pub fn scroll_finish(steps: &[Value]) -> bool {
    steps
        .iter()
        .filter_map(Value::as_str)
        .any(|step| step == "rise" || step == "directRise")
}

/// Holds the `plays` map and `running` count of a stage, plus the decision rules.
#[derive(Debug, Clone, Default)]
pub struct Stage {
    plays: BTreeMap<String, Play>,
}

impl Stage {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> Value {
        let mut plays = Map::new();
        for (id, play) in &self.plays {
            plays.insert(id.clone(), play.to_value());
        }
        let running = self
            .plays
            .values()
            .filter(|play| !play.step.is_empty())
            .count();
        json!({"plays": Value::Object(plays), "running": running})
    }

    fn ensure(&mut self, key_value: &Value) -> &mut Play {
        let id = key_id_from_value(key_value);
        self.plays
            .entry(id)
            .or_insert_with(|| Play::new(key_value.clone()))
    }

    fn play_mut(&mut self, key_value: &Value) -> &mut Play {
        self.ensure(key_value)
    }

    fn shown_of(&self, key_value: &Value, record_shown: &str) -> String {
        let id = key_id_from_value(key_value);
        match self.plays.get(&id).map(|play| play.shown.as_str()) {
            Some(shown) if !shown.is_empty() => shown.to_owned(),
            _ => record_shown.to_owned(),
        }
    }

    fn mark_play(&mut self, key_value: &Value, shown: &str) -> Value {
        let value = {
            let play = self.ensure(key_value);
            play.shown = shown.to_owned();
            play.key_value.clone()
        };
        json!({"op": "mark", "key": value, "shown": shown})
    }

    fn begin_step(&mut self, key_value: &Value, name: &str, showing: Option<&str>) {
        let play = self.ensure(key_value);
        play.step = name.to_owned();
        if let Some(showing) = showing {
            play.showing = showing.to_owned();
        }
    }

    fn end_step_by_value(&mut self, key_value: &Value) {
        let id = key_id_from_value(key_value);
        if let Some(play) = self.plays.get_mut(&id) {
            play.step.clear();
        }
    }

    fn present_op(rec: &Rec, how: &str) -> Value {
        json!({
            "op": "present",
            "key": rec.key_value,
            "how": how,
            "needed": rec.presented != how,
        })
    }

    fn archive_ops(&self, rec: &Rec, ops: &mut Vec<Value>) {
        if rec.archive && !rec.archived && rec.undoing.is_empty() && rec.target != "unfolding" {
            ops.push(json!({
                "op": "archive",
                "key": rec.key_value,
                "thread": rec.thread as f64,
            }));
        }
    }

    fn launched_internal(&mut self, rec: &Rec, ctx: &Value, ops: &mut Vec<Value>) {
        if crate::send_tracker::is_reply(&rec.kind)
            && rec.thread >= 0
            && ctx_bool(ctx, "listPresent")
            && ctx_bool(ctx, "inboxPresent")
        {
            ops.push(json!({"op": "holdInbox"}));
        }
        ops.push(self.mark_play(&rec.key_value, "launched"));
    }

    fn hands_over(&self, rec: &Rec, target: &str, ctx: &Value) -> bool {
        let slot_is_flow = rec.slot == ctx_str(ctx, "flowSlot");
        if slot_is_flow || ctx_bool(ctx, "slotVisible") || !news(target) {
            return false;
        }
        true
    }

    fn pill_end(&self, rec: &Rec, target: &str, ctx: &Value) -> (bool, Vec<Value>) {
        let slot_is_flow = rec.slot == ctx_str(ctx, "flowSlot");
        let mut ops = Vec::new();
        if slot_is_flow && !ctx_bool(ctx, "windowVisible") {
            return (false, ops);
        }
        if !slot_is_flow && !ctx_bool(ctx, "slotVisible") {
            return (true, ops);
        }
        let toast_visible = ctx_bool(ctx, "toastVisible");
        let toast_eq = ctx_bool(ctx, "toastOutboxEq");
        if toast_visible && !toast_eq {
            if news(target) {
                ops.push(json!({"op": "pillCovered", "slot": rec.slot}));
            }
        } else if toast_visible || news(target) {
            if ctx_bool(ctx, "hasParts") {
                ops.push(json!({
                    "op": "partsJump",
                    "key": rec.key_value,
                    "slot": rec.slot,
                    "target": target,
                }));
            }
        }
        (true, ops)
    }

    fn restore_now_internal(
        &mut self,
        rec: Option<&Rec>,
        host_present: bool,
        ctx: &Value,
        ops: &mut Vec<Value>,
    ) -> (bool, bool, bool, bool) {
        let quiet = ctx_bool(ctx, "pillShows");
        let Some(rec) = rec else {
            return (quiet, false, false, false);
        };
        ops.push(self.mark_play(&rec.key_value, "removed"));
        let waits = !host_present;
        if waits {
            let play = self.play_mut(&rec.key_value);
            play.waits_restore = true;
        }
        (quiet, waits, host_present, host_present)
    }

    // ---- Stage state ----

    pub fn sync(&mut self, records_json: &str) -> Value {
        let records = parse_records(records_json);
        let mut live = HashSet::new();
        let mut advance = Vec::new();
        for value in &records {
            let Some(rec) = Rec::parse(value) else {
                continue;
            };
            live.insert(rec.id());
            if rec.mode == "now" {
                advance.push(rec.key_value);
            }
        }
        self.plays
            .retain(|id, play| live.contains(id) || !play.step.is_empty());
        json!({"state": self.state(), "advance": advance})
    }

    pub fn ensure_play(&mut self, key: f64) -> Value {
        let value = key_value_from_f64(key);
        self.play_mut(&value);
        json!({"state": self.state()})
    }

    pub fn shown_of_bridge(&self, key: f64, record_shown: &str) -> String {
        let value = key_value_from_f64(key);
        self.shown_of(&value, record_shown)
    }

    pub fn mark(&mut self, key: f64, shown: &str) -> Value {
        let value = key_value_from_f64(key);
        let op = self.mark_play(&value, shown);
        json!({"state": self.state(), "ops": [op]})
    }

    pub fn clear_shown_if(&mut self, key: f64, shown: &str) -> Value {
        let id = key_id_from_key(key);
        if let Some(play) = self.plays.get_mut(&id) {
            if play.shown == shown {
                play.shown.clear();
            }
        }
        json!({"state": self.state()})
    }

    pub fn present(&self, record_json: &str, how: &str) -> Value {
        let rec = parse_optional_record(record_json);
        let needed = rec.is_some_and(|rec| rec.presented != how);
        json!({"state": self.state(), "needed": needed})
    }

    pub fn launched(&mut self, record_json: &str, ctx_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        self.launched_internal(&rec, &ctx, &mut ops);
        json!({"state": self.state(), "ops": ops})
    }

    pub fn advance(&mut self, record_json: &str, _ctx_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "needJump": false, "next": "", "target": "", "shown": ""});
        };
        let (has_step, need_jump, shown) = {
            let play = self.play_mut(&rec.key_value);
            let has_step = !play.step.is_empty();
            let mut need_jump = false;
            if has_step {
                let shown = self_shown(play, &rec.shown);
                (true, false, shown)
            } else {
                if play.jump {
                    play.jump = false;
                    need_jump = true;
                }
                let shown = self_shown(play, &rec.shown);
                (false, need_jump, shown)
            }
        };
        if has_step {
            return json!({
                "state": self.state(),
                "needJump": false,
                "next": "",
                "target": rec.target,
                "shown": shown,
            });
        }
        let next = if shown == "submitting" {
            "submitted"
        } else if shown == "pending" || shown == "unfolding" {
            "counting"
        } else if shown != "removed" {
            "afterLaunch"
        } else {
            ""
        };
        json!({
            "state": self.state(),
            "needJump": need_jump,
            "next": next,
            "target": rec.target,
            "shown": shown,
        })
    }

    pub fn jump(&mut self, record_json: &str, target: &str, shown: &str, ctx_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "handled": false, "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        let handled;
        if shown == "submitting"
            || target == shown
            || target == "pending"
            || target == "unfolding"
        {
            handled = false;
        } else if card_path_ctx(&rec, &ctx) && ctx_bool(&ctx, "cardPresent") {
            ops.push(Self::present_op(&rec, "card"));
            if ctx_bool(&ctx, "pillShows") {
                ops.push(json!({"op": "pillsJump", "key": rec.key_value, "target": "gone"}));
            }
            ops.push(self.mark_play(&rec.key_value, target));
            handled = true;
        } else {
            ops.push(Self::present_op(&rec, "pill"));
            if self.hands_over(&rec, target, &ctx) {
                ops.push(json!({"op": "handsOver", "key": rec.key_value}));
                handled = true;
            } else {
                let (pill_end_ok, mut end_ops) = self.pill_end(&rec, target, &ctx);
                ops.append(&mut end_ops);
                if !pill_end_ok {
                    handled = true;
                } else {
                    ops.push(self.mark_play(&rec.key_value, target));
                    handled = true;
                }
            }
        }
        json!({"state": self.state(), "handled": handled, "ops": ops})
    }

    pub fn submitted(&mut self, record_json: &str, target: &str, _ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none"});
        };
        let ctx = parse_context(_ctx_json);
        if rec.outbox < 0
            || !rec.undoing.is_empty()
            || !matches!(target, "pending" | "sending" | "queued" | "failed" | "delivered")
        {
            return json!({"state": self.state(), "kind": "none"});
        }
        if rec.origin == "window" {
            return json!({"state": self.state(), "kind": "windowPill", "target": target});
        }
        let play = self.play_mut(&rec.key_value);
        if play.ack_at == 0 {
            play.ack_at = now;
        }
        let ack_at = play.ack_at;
        if rec.origin != "window"
            && crate::send_tracker::is_reply(&rec.kind)
            && rec.reply < 0
            && rec.preview_thread < 0
            && now < ack_at + PAGE_WAIT_MS
        {
            return json!({"state": self.state(), "kind": "wake", "at": ack_at + PAGE_WAIT_MS});
        }
        if target != "pending" && card_path_ctx(&rec, &ctx) {
            return json!({"state": self.state(), "kind": "directRise"});
        }
        json!({
            "state": self.state(),
            "kind": "fold",
            "sending": target != "pending",
        })
    }

    pub fn counting(&mut self, record_json: &str, target: &str, _ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(_ctx_json);
        let mut ops = Vec::new();
        let (reversed_now, undo_press, mark_unfolding) = {
            let play = self.play_mut(&rec.key_value);
            let mut reversed_now = false;
            if play.undo_at != 0
                && !play.reversed
                && rec.undoing.is_empty()
                && target != "unfolding"
                && target != "removed"
            {
                play.reversed = true;
                reversed_now = true;
            }
            let mut undo_press = false;
            if target == "pending" {
                if !rec.undoing.is_empty() && rec.undoing != "delete" && play.undo_at == 0 {
                    play.undo_at = now;
                    undo_press = true;
                }
            } else if target == "unfolding" && rec.origin != "window" {
                if play.undo_at == 0 {
                    play.undo_at = now;
                    undo_press = true;
                }
            }
            let mark_unfolding = target == "unfolding"
                && rec.origin != "window"
                && self_shown(play, &rec.shown) != "unfolding";
            (reversed_now, undo_press, mark_unfolding)
        };
        if reversed_now {
            ops.push(json!({
                "op": "reverseVisual",
                "slot": rec.slot,
                "needed": ctx_bool(&ctx, "pillShows") && ctx_bool(&ctx, "motion"),
            }));
        }
        if target == "pending" {
            if undo_press {
                ops.push(json!({
                    "op": "undoPressVisual",
                    "slot": rec.slot,
                    "needed": ctx_bool(&ctx, "pillShows") && ctx_bool(&ctx, "motion"),
                }));
            }
            return json!({"state": self.state(), "kind": "none", "ops": ops});
        }
        if target == "unfolding" && rec.origin != "window" {
            if undo_press {
                ops.push(json!({
                    "op": "undoPressVisual",
                    "slot": rec.slot,
                    "needed": ctx_bool(&ctx, "pillShows") && ctx_bool(&ctx, "motion"),
                }));
            }
            if mark_unfolding {
                ops.push(self.mark_play(&rec.key_value, "unfolding"));
            }
            return json!({"state": self.state(), "kind": "unfold", "ops": ops});
        }
        if target == "removed" {
            return json!({
                "state": self.state(),
                "kind": "pillStep",
                "name": "leave",
                "target": target,
                "ops": ops,
            });
        }
        json!({"state": self.state(), "kind": "launch", "target": target, "ops": ops})
    }

    pub fn after_launch(
        &mut self,
        record_json: &str,
        target: &str,
        shown: &str,
        ctx_json: &str,
    ) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        if target == shown || target == "gone" {
            return json!({"state": self.state(), "kind": "none", "ops": ops});
        }
        if target == "unfolding" && rec.presented != "card" {
            if rec.origin == "window" {
                return json!({"state": self.state(), "kind": "none", "ops": ops});
            }
            return json!({"state": self.state(), "kind": "unfold", "ops": ops});
        }
        let card = rec.presented == "card" && ctx_bool(&ctx, "cardPresent");
        if target == "unfolding" {
            let restored = self.play_mut(&rec.key_value).restored;
            if restored {
                let host_present = ctx_bool(&ctx, "hostPresent");
                let (quiet, waits, focus, release) =
                    self.restore_now_internal(Some(&rec), host_present, &ctx, &mut ops);
                return json!({
                    "state": self.state(),
                    "kind": "restoreNow",
                    "ops": ops,
                    "quietClose": quiet,
                    "waitsRestore": waits,
                    "focusBack": focus,
                    "releaseLater": release,
                });
            }
            self.play_mut(&rec.key_value).restored = true;
            if !card {
                return json!({
                    "state": self.state(),
                    "kind": "restoreForEdit",
                    "card": false,
                    "target": target,
                    "ops": ops,
                });
            }
            return json!({
                "state": self.state(),
                "kind": "restoreForEdit",
                "card": true,
                "target": target,
                "ops": ops,
            });
        }
        if card {
            if target == "delivered" {
                ops.push(self.mark_play(&rec.key_value, "delivering"));
                self.begin_step(&rec.key_value, "sentCard", Some(target));
                return json!({
                    "state": self.state(),
                    "kind": "part",
                    "name": "sentCard",
                    "target": target,
                    "ops": ops,
                });
            }
            if target == "removed" {
                ops.push(json!({"op": "paneStay"}));
                self.begin_step(&rec.key_value, "removeCard", Some(target));
                return json!({
                    "state": self.state(),
                    "kind": "part",
                    "name": "removeCard",
                    "target": target,
                    "ops": ops,
                });
            }
            let banner = (target == "failed") != (shown == "failed");
            if banner {
                ops.push(json!({"op": "paneStay"}));
            }
            if news(target) && (!ctx_bool(&ctx, "cardOnScreen") || !ctx_bool(&ctx, "windowActive")) {
                if ctx_bool(&ctx, "canShowFailures")
                    && !(ctx_bool(&ctx, "stageToastVisible") && !ctx_bool(&ctx, "flowToastOutboxEq"))
                {
                    ops.push(json!({
                        "op": "newsPill",
                        "key": rec.key_value,
                        "target": target,
                    }));
                }
            }
            let at_end = self.play_mut(&rec.key_value).at_end;
            self.begin_step(&rec.key_value, "restate", Some(target));
            return json!({
                "state": self.state(),
                "kind": "part",
                "name": "restate",
                "target": target,
                "atEnd": banner && at_end,
                "ops": ops,
            });
        }
        if (target == "failed" || target == "queued")
            && rec.slot == ctx_str(&ctx, "flowSlot")
            && !ctx_bool(&ctx, "canShowFailures")
        {
            return json!({"state": self.state(), "kind": "none", "ops": ops});
        }
        json!({
            "state": self.state(),
            "kind": "pillStep",
            "name": pill_step_for(target),
            "target": target,
            "ops": ops,
        })
    }

    pub fn pill_step(
        &mut self,
        record_json: &str,
        name: &str,
        target: &str,
        ctx_json: &str,
    ) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        ops.push(Self::present_op(&rec, "pill"));
        let hands = self.hands_over(&rec, target, &ctx);
        if hands {
            ops.push(json!({"op": "handsOver", "key": rec.key_value}));
            return json!({
                "state": self.state(),
                "kind": "none",
                "handsOver": true,
                "connectParts": false,
                "ops": ops,
            });
        }
        let slot_is_flow = rec.slot == ctx_str(&ctx, "flowSlot");
        let shows = ctx_bool(&ctx, "toastVisible") && ctx_bool(&ctx, "toastOutboxEq");
        let news_target = news(target);
        let motion_in_slot = if slot_is_flow {
            ctx_bool(&ctx, "motion")
        } else {
            ctx_bool(&ctx, "slotVisible")
        };
        let can_show = !name.is_empty()
            && ctx_bool(&ctx, "hasParts")
            && (shows || (news_target && !ctx_bool(&ctx, "toastVisible")))
            && motion_in_slot;
        if !can_show {
            let (ok, mut end_ops) = self.pill_end(&rec, target, &ctx);
            ops.append(&mut end_ops);
            if ok {
                ops.push(self.mark_play(&rec.key_value, target));
            }
            return json!({
                "state": self.state(),
                "kind": "none",
                "handsOver": false,
                "connectParts": true,
                "ops": ops,
            });
        }
        if name == "retext" {
            self.launched_internal(&rec, &ctx, &mut ops);
        }
        self.begin_step(&rec.key_value, name, Some(target));
        json!({
            "state": self.state(),
            "kind": "part",
            "name": name,
            "target": target,
            "slot": rec.slot,
            "handsOver": false,
            "connectParts": true,
            "ops": ops,
        })
    }

    pub fn launch(&mut self, record_json: &str, target: &str, ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let flow_slot = ctx_str(&ctx, "flowSlot");
        if rec.slot != flow_slot {
            return json!({
                "state": self.state(),
                "kind": "pillStep",
                "name": pill_step_for(target),
                "target": target,
                "ops": [],
            });
        }
        let mut ops = Vec::new();
        let play = self.play_mut(&rec.key_value);
        if play.launch_at == 0 {
            play.launch_at = now;
            let should_launch = ctx_bool(&ctx, "pillShows")
                && ctx_bool(&ctx, "motion")
                && !play.reversed;
            if should_launch {
                self.begin_step(&rec.key_value, "launch", Some(""));
                return json!({
                    "state": self.state(),
                    "kind": "part",
                    "name": "launch",
                    "target": "",
                    "ops": ops,
                });
            }
        }
        let launch_at = self.play_mut(&rec.key_value).launch_at;
        if !card_path_ctx(&rec, &ctx) {
            return json!({
                "state": self.state(),
                "kind": "launchPill",
                "target": target,
                "ops": ops,
            });
        }
        let card_present = ctx_bool(&ctx, "cardPresent");
        let card_page_ready = ctx_bool(&ctx, "cardPageReady");
        if (!card_present || !card_page_ready) && now < launch_at + PAGE_WAIT_MS {
            return json!({
                "state": self.state(),
                "kind": "wake",
                "at": launch_at + PAGE_WAIT_MS,
                "ops": ops,
            });
        }
        if !card_present {
            return json!({
                "state": self.state(),
                "kind": "launchPill",
                "target": target,
                "ops": ops,
            });
        }
        ops.push(Self::present_op(&rec, "card"));
        let has_next = ctx_bool(&ctx, "hasNext");
        let next_key = ctx_f64(&ctx, "nextKey", -1.0);
        let next_is_self = has_next && (next_key - rec.key).abs() < f64::EPSILON;
        let owns = !has_next || next_is_self;
        let pill_shows = ctx_bool(&ctx, "pillShows");
        let at_end = self.play_mut(&rec.key_value).at_end;
        let reversed = self.play_mut(&rec.key_value).reversed;
        if owns
            && pill_shows
            && card_page_ready
            && !reversed
            && ctx_bool(&ctx, "motion")
            && (at_end || ctx_bool(&ctx, "cardInView"))
        {
            self.launched_internal(&rec, &ctx, &mut ops);
            ops.push(json!({"op": "paneStay"}));
            self.begin_step(&rec.key_value, "rise", Some(target));
            return json!({
                "state": self.state(),
                "kind": "part",
                "name": "rise",
                "target": target,
                "atEnd": at_end,
                "ops": ops,
            });
        }
        if pill_shows {
            if has_next && !next_is_self {
                ops.push(json!({
                    "op": "pillsJumpKey",
                    "key": next_key,
                    "target": ctx_str(&ctx, "nextTarget"),
                }));
            } else {
                ops.push(json!({"op": "pillsLeaveMain", "key": rec.key_value}));
            }
        }
        self.launched_internal(&rec, &ctx, &mut ops);
        ops.push(json!({"op": "paneStay"}));
        self.begin_step(&rec.key_value, "arrive", Some(target));
        json!({
            "state": self.state(),
            "kind": "part",
            "name": "arrive",
            "target": target,
            "ops": ops,
        })
    }

    pub fn launch_pill(
        &mut self,
        record_json: &str,
        target: &str,
        ctx_json: &str,
    ) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        if self.play_mut(&rec.key_value).has_card {
            ops.push(json!({"op": "revealCard", "key": rec.key_value}));
        }
        if news(target) && !ctx_bool(&ctx, "canShowFailures") {
            return json!({"state": self.state(), "kind": "none", "ops": ops});
        }
        json!({
            "state": self.state(),
            "kind": "pillStep",
            "name": pill_step_for(target),
            "target": target,
            "ops": ops,
        })
    }

    pub fn direct_rise(&mut self, record_json: &str, ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        {
            let play = self.play_mut(&rec.key_value);
            if play.launch_at == 0 {
                play.launch_at = now;
            }
        }
        let launch_at = self.play_mut(&rec.key_value).launch_at;
        let card_present = ctx_bool(&ctx, "cardPresent");
        let page_ready = ctx_bool(&ctx, "cardPageReady");
        if (!card_present || !page_ready) && now < launch_at + PAGE_WAIT_MS {
            return json!({
                "state": self.state(),
                "kind": "wake",
                "at": launch_at + PAGE_WAIT_MS,
                "ops": ops,
            });
        }
        ops.push(Self::present_op(&rec, "card"));
        let target = rec.target.clone();
        if !card_present || !page_ready || !ctx_bool(&ctx, "motion") {
            ops.push(json!({"op": "leaveAnswered", "key": rec.key_value}));
            if card_present {
                self.launched_internal(&rec, &ctx, &mut ops);
                ops.push(json!({"op": "paneStay"}));
                self.begin_step(&rec.key_value, "arrive", Some(target.as_str()));
                return json!({
                    "state": self.state(),
                    "kind": "part",
                    "name": "arrive",
                    "target": target,
                    "ops": ops,
                });
            }
            ops.push(json!({"op": "flowShowPill", "key": rec.key_value, "quiet": true}));
            self.launched_internal(&rec, &ctx, &mut ops);
            return json!({
                "state": self.state(),
                "kind": "launchPill",
                "target": target,
                "ops": ops,
            });
        }
        self.launched_internal(&rec, &ctx, &mut ops);
        ops.push(json!({"op": "paneStay"}));
        self.begin_step(&rec.key_value, "directRise", Some(target.as_str()));
        json!({
            "state": self.state(),
            "kind": "part",
            "name": "directRise",
            "target": target,
            "atEnd": self.play_mut(&rec.key_value).at_end,
            "ops": ops,
        })
    }

    pub fn card_added(&mut self, record_json: &str, ctx_json: &str, _now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        let (shown, launching) = {
            let play = self.play_mut(&rec.key_value);
            play.has_card = true;
            let shown = self_shown(play, &rec.shown);
            let launching = shown == "submitting" || shown == "pending";
            (shown, launching)
        };
        if launching && card_path_ctx(&rec, &ctx) {
            let pane_at_end = ctx_bool(&ctx, "paneAtYEnd");
            let play = self.play_mut(&rec.key_value);
            play.jump = false;
            play.at_end = pane_at_end;
            return json!({
                "state": self.state(),
                "kind": "adopt",
                "shown": shown,
                "ops": ops,
            });
        }
        if launching {
            return json!({
                "state": self.state(),
                "kind": "appear",
                "shown": shown,
                "ops": ops,
            });
        }
        let has_step = !self.play_mut(&rec.key_value).step.is_empty();
        if rec.origin == "window" || rec.presented != "pill" || has_step {
            return json!({"state": self.state(), "kind": "none", "shown": shown, "ops": ops});
        }
        if !ctx_bool(&ctx, "pillShows") {
            ops.push(Self::present_op(&rec, "card"));
            return json!({"state": self.state(), "kind": "present", "shown": shown, "ops": ops});
        }
        if ctx_bool(&ctx, "motion") {
            self.play_mut(&rec.key_value).jump = false;
            ops.push(json!({"op": "pillsLeaveMain", "key": rec.key_value}));
            ops.push(Self::present_op(&rec, "card"));
            self.launched_internal(&rec, &ctx, &mut ops);
            ops.push(json!({"op": "paneStay"}));
            let target = rec.target.clone();
            self.begin_step(&rec.key_value, "arrive", Some(target.as_str()));
            return json!({
                "state": self.state(),
                "kind": "part",
                "name": "arrive",
                "target": target,
                "ops": ops,
            });
        }
        json!({"state": self.state(), "kind": "none", "shown": shown, "ops": ops})
    }

    pub fn fold(&mut self, record_json: &str, sending: bool, ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let from_present = ctx_bool(&ctx, "fromPresent");
        let moves = from_present && ctx_bool(&ctx, "motion");
        if moves && (ctx_bool(&ctx, "carriedPresent") || ctx_bool(&ctx, "toastClosing")) {
            return json!({"state": self.state(), "kind": "wake", "at": now + FOLD_WAIT_MS, "ops": []});
        }
        if !moves {
            let mut ops = vec![json!({"op": "flowLeave", "key": rec.key_value})];
            if !from_present {
                self.archive_ops(&rec, &mut ops);
                self.begin_step(&rec.key_value, "enter", Some(""));
                return json!({
                    "state": self.state(),
                    "kind": "part",
                    "name": "enter",
                    "target": "",
                    "ops": ops,
                });
            }
            ops.push(json!({
                "op": "pillsJump",
                "key": rec.key_value,
                "target": if sending { "sending" } else { "pending" },
            }));
            return json!({
                "state": self.state(),
                "kind": "folded",
                "sending": sending,
                "ops": ops,
            });
        }
        let name = if sending { "foldToSending" } else { "fold" };
        self.begin_step(&rec.key_value, name, None);
        json!({
            "state": self.state(),
            "kind": "startFold",
            "reduced": ctx_bool(&ctx, "motionScaleZero"),
            "ops": [],
        })
    }

    pub fn folded(&mut self, record_json: &str, sending: bool, ctx_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "countdown": false, "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = Vec::new();
        self.archive_ops(&rec, &mut ops);
        if sending {
            ops.push(Self::present_op(&rec, "pill"));
            self.launched_internal(&rec, &ctx, &mut ops);
        } else {
            ops.push(self.mark_play(&rec.key_value, "pending"));
        }
        json!({"state": self.state(), "countdown": true, "ops": ops})
    }

    pub fn fold_go(&mut self, record_json: &str, ctx_json: &str) -> Value {
        let ctx = parse_context(ctx_json);
        let rec = parse_optional_record(record_json);
        let cancel = rec
            .as_ref()
            .is_none_or(|rec| !rec.undoing.is_empty());
        if cancel {
            return json!({"state": self.state(), "kind": "cancel", "ops": []});
        }
        let reply = ctx_str(&ctx, "carriedOrigin") == "reply";
        let reduced = ctx_bool(&ctx, "motionScaleZero");
        json!({
            "state": self.state(),
            "kind": "proceed",
            "reply": reply,
            "reduced": reduced,
            "ops": [],
        })
    }

    pub fn archive(&self, record_json: &str, _ctx_json: &str) -> Value {
        let mut ops = Vec::new();
        if let Some(rec) = parse_optional_record(record_json) {
            self.archive_ops(&rec, &mut ops);
        }
        json!({"state": self.state(), "ops": ops})
    }

    pub fn pill_end_plan(&mut self, record_json: &str, target: &str, ctx_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "ok": false, "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let (ok, ops) = self.pill_end(&rec, target, &ctx);
        json!({"state": self.state(), "ok": ok, "ops": ops})
    }

    pub fn window_pill(
        &mut self,
        record_json: &str,
        target: &str,
        ctx_json: &str,
    ) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let mut ops = vec![
            json!({"op": "flowLeave", "key": rec.key_value}),
            Self::present_op(&rec, "pill"),
        ];
        self.archive_ops(&rec, &mut ops);
        let slot_is_flow = rec.slot == ctx_str(&ctx, "flowSlot");
        if !slot_is_flow && !ctx_bool(&ctx, "slotVisible") {
            let shown = if target == "pending" { "pending" } else { "launched" };
            ops.push(self.mark_play(&rec.key_value, shown));
            return json!({"state": self.state(), "kind": "done", "countdown": false, "ops": ops});
        }
        if ctx_bool(&ctx, "motion") {
            self.begin_step(&rec.key_value, "enter", Some(""));
            return json!({
                "state": self.state(),
                "kind": "part",
                "name": "enter",
                "target": "",
                "slot": rec.slot,
                "ops": ops,
            });
        }
        let name = if target == "pending" { "pending" } else { "sending" };
        ops.push(json!({
            "op": "partsJump",
            "key": rec.key_value,
            "slot": rec.slot,
            "target": name,
        }));
        let shown = if target == "pending" { "pending" } else { "launched" };
        ops.push(self.mark_play(&rec.key_value, shown));
        json!({"state": self.state(), "kind": "done", "countdown": true, "ops": ops})
    }

    pub fn undo_press(&mut self, record_json: &str, ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "press": false});
        };
        let ctx = parse_context(ctx_json);
        self.play_mut(&rec.key_value).undo_at = now;
        json!({
            "state": self.state(),
            "press": ctx_bool(&ctx, "pillShows") && ctx_bool(&ctx, "motion"),
        })
    }

    pub fn reverse(&mut self, record_json: &str, ctx_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "animate": false});
        };
        let ctx = parse_context(ctx_json);
        self.play_mut(&rec.key_value).reversed = true;
        json!({
            "state": self.state(),
            "animate": ctx_bool(&ctx, "pillShows") && ctx_bool(&ctx, "motion"),
        })
    }

    pub fn unfold(&mut self, record_json: &str, ctx_json: &str, now: i64) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "kind": "none", "ops": []});
        };
        let ctx = parse_context(ctx_json);
        let moves = ctx_bool(&ctx, "pillShows") && ctx_bool(&ctx, "motion");
        if moves && ctx_bool(&ctx, "carriedPresent") {
            return json!({"state": self.state(), "kind": "wake", "at": now + FOLD_WAIT_MS, "ops": []});
        }
        if !moves {
            return json!({"state": self.state(), "kind": "restore", "ops": []});
        }
        self.begin_step(&rec.key_value, "unfold", None);
        json!({
            "state": self.state(),
            "kind": "startUnfold",
            "reduced": ctx_bool(&ctx, "motionScaleZero"),
            "ops": [],
        })
    }

    pub fn unfold_go_start(&self, record_json: &str, ctx_json: &str) -> Value {
        let ctx = parse_context(ctx_json);
        let rec = parse_optional_record(record_json);
        let wants_answered = rec.as_ref().is_some_and(|rec| {
            rec.origin == "reply"
                && (rec.thread as f64) == ctx_f64(&ctx, "thread", -1.0)
                && ctx_bool(&ctx, "hasStack")
        });
        let undim = !ctx_bool(&ctx, "sheetVisible");
        json!({
            "state": self.state(),
            "hasRecord": rec.is_some(),
            "wantsAnswered": wants_answered,
            "undim": undim,
            "reduced": ctx_bool(&ctx, "motionScaleZero"),
        })
    }

    pub fn unfold_go_plan(&mut self, key: f64, record_json: &str, ctx_json: &str) -> Value {
        let ctx = parse_context(ctx_json);
        let rec = parse_optional_record(record_json);
        let host_kind = ctx_str(&ctx, "hostKind");
        if host_kind == "none" {
            let key_value = key_value_from_f64(key);
            let id = key_id_from_value(&key_value);
            let had_play = self.plays.contains_key(&id);
            let mut ops = Vec::new();
            let mut quiet = false;
            let mut waits = false;
            let mut focus = false;
            let mut release = false;
            let mut restore = false;
            if had_play {
                self.end_step_by_value(&key_value);
                if let Some(rec) = rec.as_ref() {
                    restore = true;
                    let (q, w, f, r) =
                        self.restore_now_internal(Some(rec), false, &ctx, &mut ops);
                    quiet = q;
                    waits = w;
                    focus = f;
                    release = r;
                }
            }
            return json!({
                "state": self.state(),
                "kind": "none",
                "restore": restore,
                "ops": ops,
                "quietClose": quiet,
                "waitsRestore": waits,
                "focusBack": focus,
                "releaseLater": release,
            });
        }
        let undim = ctx_bool(&ctx, "undim");
        let reduced = ctx_bool(&ctx, "motionScaleZero");
        let origin = if host_kind == "sheet" { "sheet" } else { "reply" };
        let answered_unfold = origin == "reply"
            && ctx_bool(&ctx, "answeredPresent")
            && ctx_bool(&ctx, "answeredMatch");
        json!({
            "state": self.state(),
            "kind": "host",
            "origin": origin,
            "holdReader": origin == "reply",
            "dim": origin == "sheet" && undim,
            "answeredUnfold": answered_unfold,
            "reduced": reduced,
            "ops": [],
        })
    }

    pub fn end_step(&mut self, key: f64) -> Value {
        let key_value = key_value_from_f64(key);
        self.end_step_by_value(&key_value);
        json!({"state": self.state()})
    }

    pub fn begin_part(&mut self, key: f64, name: &str, target: &str) -> Value {
        let key_value = key_value_from_f64(key);
        self.begin_step(&key_value, name, Some(target));
        json!({"state": self.state()})
    }

    pub fn restore_now(
        &mut self,
        record_json: &str,
        host_present: bool,
        ctx_json: &str,
    ) -> Value {
        let ctx = parse_context(ctx_json);
        let rec = parse_optional_record(record_json);
        let mut ops = Vec::new();
        let (quiet, waits, focus, release) =
            self.restore_now_internal(rec.as_ref(), host_present, &ctx, &mut ops);
        json!({
            "state": self.state(),
            "ops": ops,
            "quietClose": quiet,
            "waitsRestore": waits,
            "focusBack": focus,
            "releaseLater": release,
        })
    }

    pub fn part_landed(&mut self, key: &str, name: &str, record_json: &str) -> Value {
        let id = key_id_from_value(&Value::String(key.to_owned()));
        let Some(play) = self.plays.get(&id).cloned() else {
            return json!({"state": self.state(), "ignore": true, "ops": [], "soon": false});
        };
        if play.step != name {
            return json!({"state": self.state(), "ignore": true, "ops": [], "soon": false});
        }
        self.end_step_by_value(&play.key_value);
        let rec = parse_optional_record(record_json);
        let mut ops = Vec::new();
        let mut kind = "none";
        if let Some(rec) = rec.as_ref() {
            if name != "launch" {
                if name == "enter" {
                    kind = "entered";
                } else if name == "failedEdit" {
                    kind = "restoreNow";
                } else if name == "leave" || name == "removeCard" {
                    ops.push(self.mark_play(&rec.key_value, "removed"));
                } else if matches!(name, "rise" | "directRise" | "arrive")
                    && matches!(play.showing.as_str(), "delivered" | "failed")
                {
                    ops.push(self.mark_play(&rec.key_value, "launched"));
                } else {
                    ops.push(self.mark_play(&rec.key_value, &play.showing));
                }
            }
        }
        json!({
            "state": self.state(),
            "ignore": false,
            "kind": kind,
            "ops": ops,
            "soon": true,
            "key": rec.as_ref().map_or(play.key_value.clone(), |rec| rec.key_value.clone()),
        })
    }

    pub fn entered(&mut self, record_json: &str) -> Value {
        let Some(rec) = parse_optional_record(record_json) else {
            return json!({"state": self.state(), "ops": []});
        };
        let shown = if rec.target == "pending" { "pending" } else { "launched" };
        let op = self.mark_play(&rec.key_value, shown);
        json!({"state": self.state(), "ops": [op]})
    }

    pub fn revision(&mut self, records_json: &str, pane_at_y_end: bool) -> Value {
        let records = parse_records(records_json);
        for value in &records {
            let Some(rec) = Rec::parse(value) else {
                continue;
            };
            let id = rec.id();
            let Some(play) = self.plays.get(&id).cloned() else {
                continue;
            };
            if play.has_card
                && play.step.is_empty()
                && rec.presented == "card"
                && ((rec.target == "failed") != (self_shown(&play, &rec.shown) == "failed"))
            {
                if let Some(play) = self.plays.get_mut(&id) {
                    play.at_end = pane_at_y_end;
                }
            }
        }
        json!({"state": self.state()})
    }

    pub fn restored(&mut self, candidates_json: &str, ctx_json: &str) -> Value {
        let candidates = parse_records(candidates_json);
        let ctx = parse_context(ctx_json);
        let reply_draft = field(&ctx, "replyDraftId").and_then(Value::as_str);
        let sheet_draft = field(&ctx, "sheetDraftId").and_then(Value::as_str);
        let mut release = Vec::new();
        for value in &candidates {
            let Some(key) = value_f64(field(value, "key")) else {
                continue;
            };
            let draft_id = field_str(value, "draftId");
            let id = key_id_from_key(key);
            let Some(play) = self.plays.get(&id).cloned() else {
                continue;
            };
            if !play.waits_restore {
                continue;
            }
            let has_holder = reply_draft == Some(draft_id) || sheet_draft == Some(draft_id);
            if !has_holder {
                continue;
            }
            if let Some(play) = self.plays.get_mut(&id) {
                play.waits_restore = false;
            }
            release.push(play.key_value);
        }
        json!({"state": self.state(), "release": release})
    }

    pub fn finish(&mut self, has_carried: bool, carried_key: f64) -> Value {
        let mut entered_keys = Vec::new();
        let mut end_carried = false;
        let ids: Vec<String> = self.plays.keys().cloned().collect();
        let carried_id = key_id_from_key(carried_key);
        for id in ids {
            let Some(mut play) = self.plays.get(&id).cloned() else {
                continue;
            };
            play.jump = true;
            let step = play.step.clone();
            if !step.is_empty() {
                if has_carried && id == carried_id {
                    end_carried = true;
                }
                play.step.clear();
            }
            if step == "enter" {
                entered_keys.push(play.key_value.clone());
            }
            self.plays.insert(id, play);
        }
        json!({
            "state": self.state(),
            "enteredKeys": entered_keys,
            "endCarried": end_carried,
        })
    }
}

fn self_shown(play: &Play, record_shown: &str) -> String {
    if play.shown.is_empty() {
        record_shown.to_owned()
    } else {
        play.shown.clone()
    }
}

// ---- Bridge entry points ----

pub fn sync(stage: &mut Stage, records_json: &str) -> String {
    to_json(stage.sync(records_json))
}

pub fn card_path_bridge(
    record_json: &str,
    thread: f64,
    reader_shows: bool,
    window_visible: bool,
) -> bool {
    parse_optional_record(record_json)
        .is_some_and(|rec| card_path(&rec, thread, reader_shows, window_visible))
}

pub fn wake_plan_bridge(wake_running: bool, wake_due: f64, at: f64, now: f64) -> String {
    to_json(wake_plan(wake_running, wake_due, at, now))
}

pub fn countdown_bridge(slots_json: &str) -> String {
    let slots = parse_records(slots_json);
    to_json(countdown_plan(&slots))
}

pub fn scroll_finish_bridge(steps_json: &str) -> bool {
    let steps = parse_records(steps_json);
    scroll_finish(&steps)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record(key: i64, kind: &str, origin: &str) -> Value {
        json!({
            "key": key,
            "mode": "now",
            "origin": origin,
            "slot": "0",
            "kind": kind,
            "thread": 7,
            "reply": 4,
            "previewThread": -1,
            "archive": false,
            "outbox": 20,
            "undoing": "",
            "shown": "submitting",
            "presented": "",
            "archived": false,
            "draftId": "d1",
            "target": "pending",
            "undoMs": 5000,
            "heldMs": -1
        })
    }

    fn ctx() -> Value {
        json!({
            "thread": 7,
            "readerShows": true,
            "windowVisible": true,
            "windowActive": true,
            "motion": true,
            "motionScaleZero": false,
            "canShowFailures": true,
            "flowSlot": "0",
            "slotVisible": true,
            "toastVisible": true,
            "toastOutboxEq": true,
            "toastClosing": false,
            "hasParts": true,
            "pillShows": false,
            "stageToastVisible": false,
            "flowToastOutboxEq": false,
            "cardPresent": false,
            "cardPageReady": false,
            "cardInView": false,
            "cardOnScreen": false,
            "carriedPresent": false,
            "hostPresent": false,
            "listPresent": true,
            "inboxPresent": true,
            "paneAtYEnd": true,
            "sheetVisible": false,
            "hasStack": true,
            "hasNext": false,
            "nextKey": -1,
            "nextTarget": ""
        })
    }

    #[test]
    fn target_mapping_and_news() {
        assert_eq!(pill_step_for("sending"), "retext");
        assert_eq!(pill_step_for("queued"), "queuedPill");
        assert_eq!(pill_step_for("failed"), "failPill");
        assert_eq!(pill_step_for("delivered"), "sentPill");
        assert_eq!(pill_step_for("removed"), "leave");
        assert_eq!(pill_step_for("pending"), "");
        assert_eq!(pill_step_for("unknown"), "");
        assert!(news("failed"));
        assert!(news("queued"));
        assert!(!news("delivered"));
        assert!(!news("removed"));
    }

    #[test]
    fn card_path_rules() {
        let r = parse_optional_record(&record(1, "reply", "reply").to_string()).unwrap();
        assert!(card_path(&r, 7.0, true, true));
        assert!(!card_path(&r, 7.0, false, true));
        assert!(!card_path(&r, 7.0, true, false));
        assert!(!card_path(&r, 8.0, true, true));
        let window = parse_optional_record(&record(1, "reply", "window").to_string()).unwrap();
        assert!(!card_path(&window, 7.0, true, true));
        let one = parse_optional_record(&record(1, "new", "reply").to_string()).unwrap();
        assert!(!card_path(&one, 7.0, true, true));
        let mut reply = record(1, "reply", "reply");
        reply["reply"] = json!(9);
        let r = parse_optional_record(&reply.to_string()).unwrap();
        assert!(card_path(&r, 7.0, true, true));
        let mut preview = record(1, "reply", "reply");
        preview["previewThread"] = json!(9);
        let r = parse_optional_record(&preview.to_string()).unwrap();
        assert!(card_path(&r, 7.0, true, true));
        let mut archived = record(1, "reply", "reply");
        archived["archive"] = json!(true);
        let r = parse_optional_record(&archived.to_string()).unwrap();
        assert!(!card_path(&r, 7.0, true, true));
    }

    #[test]
    fn wake_plan_keeps_earlier_wake() {
        assert_eq!(
            wake_plan(true, 100.0, 200.0, 50.0),
            json!({"set": false})
        );
        assert_eq!(
            wake_plan(true, 200.0, 150.0, 100.0),
            json!({"set": true, "due": 150.0, "intervalMs": 50.0})
        );
        assert_eq!(
            wake_plan(false, 0.0, 100.0, 200.0),
            json!({"set": true, "due": 100.0, "intervalMs": 1.0})
        );
    }

    #[test]
    fn countdown_plan_updates_active_pills_and_timer() {
        let slots = vec![
            json!({"skip": true}),
            json!({
                "hasRecord": true, "undoMs": 5000, "undoing": "", "target": "pending",
                "leftMs": 2400, "heldMs": -1, "foldMs": 940, "quitHold": true
            }),
            json!({
                "hasRecord": true, "undoMs": 0, "undoing": "", "target": "sending",
                "leftMs": 0, "heldMs": -1, "foldMs": 0, "quitHold": false
            }),
            json!({
                "hasRecord": true, "undoMs": 5000, "undoing": "", "target": "pending",
                "leftMs": 1200, "heldMs": -1, "foldMs": 940, "quitHold": false
            }),
            json!({
                "hasRecord": true, "undoMs": 5000, "undoing": "", "target": "pending",
                "leftMs": 3000, "heldMs": 3000, "foldMs": 0, "quitHold": false
            }),
        ];
        let plan = countdown_plan(&slots);
        assert_eq!(plan["stop"], json!(false));
        assert_eq!(plan["intervalMs"], json!(201));
        let updates = plan["updates"].as_array().unwrap();
        assert_eq!(updates.len(), 4);
        assert_eq!(updates[0]["active"], json!(true));
        assert_eq!(updates[0]["held"], json!(true));
        assert_eq!(updates[0]["countdownWindow"], json!(4060));
        assert_eq!(updates[0]["countdownLeft"], json!(2400));
        assert_eq!(updates[1]["active"], json!(false));
        assert_eq!(updates[1]["held"], json!(false));
        assert_eq!(updates[2]["active"], json!(true));
        assert_eq!(updates[2]["held"], json!(false));
        assert!(countdown_plan(&[json!({
            "hasRecord": true, "undoMs": 5000, "undoing": "", "target": "pending",
            "leftMs": 0, "heldMs": -1, "foldMs": 0, "quitHold": false
        })])["stop"].as_bool().unwrap());
    }

    #[test]
    fn sync_tracks_live_keys_and_advances_now_only() {
        let mut stage = Stage::new();
        let first = record(1, "reply", "reply");
        let later = {
            let mut r = record(2, "new", "sheet");
            r["mode"] = json!("later");
            r
        };
        let d = stage.sync(&serde_json::to_string(&vec![first.clone(), later.clone()]).unwrap());
        assert_eq!(d["advance"], json!([1]));
        let mut with_step = first.clone();
        with_step["key"] = json!(3);
        let d = stage.sync(&serde_json::to_string(&vec![with_step.clone(), later.clone()]).unwrap());
        assert_eq!(d["advance"], json!([3]));
        let mut c = ctx();
        c["motion"] = json!(false);
        let d = stage.fold(&with_step.to_string(), false, &c.to_string(), 100);
        assert_eq!(d["kind"], json!("part"));
        let keep = stage.sync(&serde_json::to_string(&vec![later]).unwrap());
        let plays = keep["state"]["plays"].as_object().unwrap();
        assert!(plays.contains_key("3"));
        assert!(!plays.contains_key("1"));
        assert_eq!(keep["state"]["running"], json!(1));
    }

    #[test]
    fn advance_picks_submitted_counting_after_launch_and_jump() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["shown"] = json!("submitting");
        r["target"] = json!("pending");
        let d = stage.advance(&r.to_string(), &ctx().to_string());
        assert_eq!(d["next"], json!("submitted"));
        assert_eq!(d["needJump"], json!(false));
        let play = stage.ensure_play(1.0);
        assert_eq!(play["state"]["plays"]["1"]["step"], json!(""));

        r["shown"] = json!("pending");
        let d = stage.advance(&r.to_string(), &ctx().to_string());
        assert_eq!(d["next"], json!("counting"));

        r["shown"] = json!("failed");
        let d = stage.advance(&r.to_string(), &ctx().to_string());
        assert_eq!(d["next"], json!("afterLaunch"));

        r["shown"] = json!("removed");
        let d = stage.advance(&r.to_string(), &ctx().to_string());
        assert_eq!(d["next"], json!(""));

        stage.begin_part(1.0, "fold", "pending");
        r["shown"] = json!("submitting");
        let d = stage.advance(&r.to_string(), &ctx().to_string());
        assert_eq!(d["next"], json!(""));
    }

    #[test]
    fn submitted_window_reply_wait_and_paths() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["reply"] = json!(-1);
        r["target"] = json!("sending");
        let mut c = ctx();
        c["windowVisible"] = json!(true);
        let d = stage.submitted(&r.to_string(), "sending", &c.to_string(), 1000);
        assert_eq!(d["kind"], json!("wake"));
        assert_eq!(d["state"]["plays"]["1"]["ackAt"], json!(1000));
        let d = stage.submitted(&r.to_string(), "sending", &c.to_string(), 1400);
        assert_eq!(d["kind"], json!("fold"));
        assert_eq!(d["sending"], json!(true));

        r["target"] = json!("pending");
        r["reply"] = json!(-1);
        let d = stage.submitted(&r.to_string(), "pending", &c.to_string(), 1200);
        assert_eq!(d["kind"], json!("wake"));
        assert_eq!(d["at"], json!(1400));
        let d = stage.submitted(&r.to_string(), "pending", &c.to_string(), 1400);
        assert_eq!(d["kind"], json!("fold"));
        assert_eq!(d["sending"], json!(false));

        r["reply"] = json!(11);
        r["target"] = json!("sending");
        let d = stage.submitted(&r.to_string(), "sending", &c.to_string(), 1500);
        assert_eq!(d["kind"], json!("directRise"));

        let window = {
            let mut w = record(2, "reply", "window");
            w["slot"] = json!("1");
            w["target"] = json!("pending");
            w
        };
        let d = stage.submitted(&window.to_string(), "pending", &c.to_string(), 1500);
        assert_eq!(d["kind"], json!("windowPill"));

        let mut no_outbox = record(3, "reply", "reply");
        no_outbox["outbox"] = json!(-1);
        assert_eq!(
            stage.submitted(&no_outbox.to_string(), "pending", &c.to_string(), 1500)["kind"],
            json!("none")
        );
        let mut undoing = record(4, "reply", "reply");
        undoing["undoing"] = json!("z");
        assert_eq!(
            stage.submitted(&undoing.to_string(), "pending", &c.to_string(), 1500)["kind"],
            json!("none")
        );
    }

    #[test]
    fn counting_handles_reverse_undo_unfold_leave_and_launch() {
        let mut stage = Stage::new();
        let mut r = record(1, "new", "sheet");
        r["origin"] = json!("sheet");
        r["undoMs"] = json!(5000);
        r["target"] = json!("pending");
        let mut c = ctx();
        c["pillShows"] = json!(true);
        c["motion"] = json!(true);

        stage.ensure_play(1.0);
        let mut pressed = r.clone();
        pressed["undoing"] = json!("z");
        let d = stage.counting(&pressed.to_string(), "pending", &c.to_string(), 100);
        assert_eq!(d["kind"], json!("none"));
        assert_eq!(d["state"]["plays"]["1"]["undoAt"], json!(100));
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "undoPressVisual" && op["needed"] == true));

        let mut late = r.clone();
        late["target"] = json!("sending");
        let d = stage.counting(&late.to_string(), "sending", &c.to_string(), 900);
        assert_eq!(d["kind"], json!("launch"));
        assert_eq!(d["state"]["plays"]["1"]["reversed"], json!(true));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "reverseVisual"));

        let mut unfolding = record(2, "new", "sheet");
        unfolding["target"] = json!("unfolding");
        let d = stage.counting(&unfolding.to_string(), "unfolding", &c.to_string(), 200);
        assert_eq!(d["kind"], json!("unfold"));
        assert_eq!(d["state"]["plays"]["2"]["undoAt"], json!(200));
        assert_eq!(d["state"]["plays"]["2"]["shown"], json!("unfolding"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "undoPressVisual"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "mark" && op["shown"] == "unfolding"));

        let d = stage.counting(&r.to_string(), "removed", &c.to_string(), 300);
        assert_eq!(d["kind"], json!("pillStep"));
        assert_eq!(d["name"], json!("leave"));
    }

    #[test]
    fn after_launch_card_and_pill_decisions() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["presented"] = json!("card");
        let mut c = ctx();
        c["cardPresent"] = json!(true);
        let d = stage.after_launch(&r.to_string(), "delivered", "sending", &c.to_string());
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("sentCard"));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("delivering"));
        assert_eq!(d["state"]["plays"]["1"]["step"], json!("sentCard"));
        assert_eq!(d["state"]["plays"]["1"]["showing"], json!("delivered"));

        let mut r2 = record(2, "reply", "reply");
        r2["presented"] = json!("card");
        let d = stage.after_launch(&r2.to_string(), "removed", "delivered", &c.to_string());
        assert_eq!(d["name"], json!("removeCard"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "paneStay"));

        let mut r3 = record(3, "reply", "reply");
        r3["presented"] = json!("card");
        let _ = stage.card_added(&r3.to_string(), &c.to_string(), 0);
        stage.end_step(3.0);
        c["cardOnScreen"] = json!(true);
        let d = stage.after_launch(&r3.to_string(), "failed", "sending", &c.to_string());
        assert_eq!(d["name"], json!("restate"));
        assert_eq!(d["atEnd"], json!(true));
        c["cardOnScreen"] = json!(false);
        let d = stage.after_launch(&r3.to_string(), "failed", "sending", &c.to_string());
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "newsPill"));

        let mut r4 = record(4, "reply", "reply");
        r4["presented"] = json!("card");
        c["canShowFailures"] = json!(false);
        let d = stage.after_launch(&r4.to_string(), "failed", "sending", &c.to_string());
        assert_eq!(d["atEnd"], json!(false));

        let r5 = record(5, "new", "sheet");
        let d = stage.after_launch(&r5.to_string(), "delivered", "sending", &c.to_string());
        assert_eq!(d["kind"], json!("pillStep"));
        assert_eq!(d["name"], json!("sentPill"));
        let mut c2 = ctx();
        c2["canShowFailures"] = json!(false);
        let d = stage.after_launch(&r5.to_string(), "failed", "sending", &c2.to_string());
        assert_eq!(d["kind"], json!("none"));

        assert_eq!(
            stage.after_launch(&r5.to_string(), "sending", "sending", &c.to_string())["kind"],
            json!("none")
        );
        assert_eq!(
            stage.after_launch(&r5.to_string(), "gone", "sending", &c.to_string())["kind"],
            json!("none")
        );
    }

    #[test]
    fn after_launch_unfold_and_restore_paths() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["presented"] = json!("pill");
        let d = stage.after_launch(&r.to_string(), "unfolding", "delivered", &ctx().to_string());
        assert_eq!(d["kind"], json!("unfold"));

        let mut rc = record(2, "reply", "reply");
        rc["presented"] = json!("card");
        let mut c = ctx();
        c["cardPresent"] = json!(true);
        let d = stage.after_launch(&rc.to_string(), "unfolding", "failed", &c.to_string());
        assert_eq!(d["kind"], json!("restoreForEdit"));
        assert_eq!(d["card"], json!(true));
        assert_eq!(d["state"]["plays"]["2"]["restored"], json!(true));
        c["hostPresent"] = json!(true);
        let d = stage.after_launch(&rc.to_string(), "unfolding", "failed", &c.to_string());
        assert_eq!(d["kind"], json!("restoreNow"));
        assert_eq!(d["focusBack"], json!(true));
        assert_eq!(d["releaseLater"], json!(true));
        assert_eq!(d["state"]["plays"]["2"]["shown"], json!("removed"));
        c["hostPresent"] = json!(false);
        let d = stage.after_launch(&rc.to_string(), "unfolding", "failed", &c.to_string());
        assert_eq!(d["waitsRestore"], json!(true));
        assert_eq!(d["state"]["plays"]["2"]["waitsRestore"], json!(true));
    }

    #[test]
    fn jump_and_pill_end_handover() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["presented"] = json!("card");
        let mut c = ctx();
        c["cardPresent"] = json!(true);
        c["pillShows"] = json!(true);
        let d = stage.jump(&r.to_string(), "delivered", "sending", &c.to_string());
        assert_eq!(d["handled"], json!(true));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("delivered"));
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "present" && op["how"] == "card"));
        assert!(ops.iter().any(|op| op["op"] == "pillsJump" && op["target"] == "gone"));
        assert!(ops.iter().any(|op| op["op"] == "mark" && op["shown"] == "delivered"));

        assert_eq!(
            stage.jump(&r.to_string(), "pending", "pending", &c.to_string())["handled"],
            json!(false)
        );

        let mut c2 = ctx();
        c2["windowVisible"] = json!(false);
        let d = stage.pill_end_plan(&r.to_string(), "failed", &c2.to_string());
        assert_eq!(d["ok"], json!(false));
        let mut c3 = ctx();
        c3["toastOutboxEq"] = json!(false);
        let d = stage.pill_end_plan(&r.to_string(), "failed", &c3.to_string());
        assert_eq!(d["ok"], json!(true));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "pillCovered"));
        let d = stage.pill_end_plan(&r.to_string(), "failed", &ctx().to_string());
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "partsJump" && op["target"] == "failed"));
        let mut w = record(2, "reply", "window");
        w["slot"] = json!("2");
        let mut c4 = ctx();
        c4["slotVisible"] = json!(false);
        let d = stage.jump(&w.to_string(), "failed", "sending", &c4.to_string());
        assert_eq!(d["handled"], json!(true));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "handsOver"));
        assert!(d["ops"].as_array().unwrap().iter().all(|op| op["op"] != "mark"));
    }

    #[test]
    fn pill_step_conditions_and_handover() {
        let mut stage = Stage::new();
        let r = record(1, "new", "sheet");
        let mut c = ctx();
        c["pillShows"] = json!(true);
        let mut w = record(2, "new", "window");
        w["slot"] = json!("2");
        let mut cw = ctx();
        cw["slotVisible"] = json!(false);
        let d = stage.pill_step(&w.to_string(), "failPill", "failed", &cw.to_string());
        assert_eq!(d["handsOver"], json!(true));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "handsOver"));

        let mut reply = record(3, "reply", "sheet");
        reply["thread"] = json!(7);
        let d = stage.pill_step(&reply.to_string(), "retext", "sending", &c.to_string());
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("retext"));
        assert_eq!(d["state"]["plays"]["3"]["shown"], json!("launched"));
        assert_eq!(d["state"]["plays"]["3"]["showing"], json!("sending"));
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "present" && op["how"] == "pill"));
        assert!(ops.iter().any(|op| op["op"] == "holdInbox"));
        assert!(ops.iter().any(|op| op["op"] == "mark" && op["shown"] == "launched"));

        c["motion"] = json!(false);
        c["pillShows"] = json!(false);
        let d = stage.pill_step(&r.to_string(), "sentPill", "delivered", &c.to_string());
        assert_eq!(d["kind"], json!("none"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "mark" && op["shown"] == "delivered"));
    }

    #[test]
    fn launch_paths_and_pill_launch() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["presented"] = json!("pill");
        let mut c = ctx();
        c["pillShows"] = json!(true);
        c["motion"] = json!(true);
        let d = stage.launch(&r.to_string(), "delivered", &c.to_string(), 100);
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("launch"));
        assert_eq!(d["state"]["plays"]["1"]["launchAt"], json!(100));
        assert_eq!(d["state"]["plays"]["1"]["step"], json!("launch"));

        let new = record(2, "new", "sheet");
        let mut other = new.clone();
        other["slot"] = json!("9");
        let d = stage.launch(&other.to_string(), "sending", &ctx().to_string(), 100);
        assert_eq!(d["kind"], json!("pillStep"));
        assert_eq!(d["name"], json!("retext"));

        stage.end_step(1.0);
        let mut c3 = ctx();
        c3["pillShows"] = json!(false);
        c3["cardPresent"] = json!(false);
        r["presented"] = json!("card");
        let d = stage.launch(&r.to_string(), "delivered", &c3.to_string(), 200);
        assert_eq!(d["kind"], json!("wake"));
        let d = stage.launch(&r.to_string(), "delivered", &c3.to_string(), 500);
        assert_eq!(d["kind"], json!("launchPill"));
        assert_eq!(d["state"]["plays"]["1"]["launchAt"], json!(100));

        let mut c4 = ctx();
        c4["pillShows"] = json!(true);
        c4["cardPresent"] = json!(true);
        c4["cardPageReady"] = json!(true);
        c4["cardInView"] = json!(true);
        stage.end_step(1.0);
        let d = stage.launch(&r.to_string(), "delivered", &c4.to_string(), 250);
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("rise"));
        assert_eq!(d["state"]["plays"]["1"]["step"], json!("rise"));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("launched"));
        assert_eq!(d["state"]["plays"]["1"]["showing"], json!("delivered"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "paneStay"));

        r["shown"] = json!("sending");
        let _ = stage.card_added(&r.to_string(), &c4.to_string(), 0);
        let d = stage.launch_pill(&r.to_string(), "failed", &c4.to_string());
        assert_eq!(d["kind"], json!("pillStep"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "revealCard"));
        c4["canShowFailures"] = json!(false);
        let d = stage.launch_pill(&r.to_string(), "failed", &c4.to_string());
        assert_eq!(d["kind"], json!("none"));
    }

    #[test]
    fn direct_rise_paths() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        let mut c = ctx();
        c["cardPresent"] = json!(false);
        let d = stage.direct_rise(&r.to_string(), &c.to_string(), 100);
        assert_eq!(d["kind"], json!("wake"));
        let d = stage.direct_rise(&r.to_string(), &c.to_string(), 500);
        assert_eq!(d["kind"], json!("launchPill"));
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "leaveAnswered"));
        assert!(ops.iter().any(|op| op["op"] == "flowShowPill" && op["quiet"] == true));
        assert!(ops.iter().any(|op| op["op"] == "mark" && op["shown"] == "launched"));

        r["key"] = json!(2);
        r["presented"] = json!("card");
        let mut c2 = ctx();
        c2["cardPresent"] = json!(true);
        c2["cardPageReady"] = json!(true);
        let d = stage.direct_rise(&r.to_string(), &c2.to_string(), 100);
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("directRise"));
        assert_eq!(d["state"]["plays"]["2"]["step"], json!("directRise"));
        assert_eq!(d["state"]["plays"]["2"]["shown"], json!("launched"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "paneStay"));
        c2["motion"] = json!(false);
        r["key"] = json!(3);
        let d = stage.direct_rise(&r.to_string(), &c2.to_string(), 100);
        assert_eq!(d["name"], json!("arrive"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "leaveAnswered"));
    }

    #[test]
    fn card_added_paths() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["shown"] = json!("submitting");
        let mut c = ctx();
        c["cardPresent"] = json!(true);
        c["paneAtYEnd"] = json!(true);
        let d = stage.card_added(&r.to_string(), &c.to_string(), 100);
        assert_eq!(d["kind"], json!("adopt"));
        assert_eq!(d["state"]["plays"]["1"]["atEnd"], json!(true));

        let one = record(2, "new", "sheet");
        let d = stage.card_added(&one.to_string(), &c.to_string(), 100);
        assert_eq!(d["kind"], json!("appear"));

        let mut later = record(3, "reply", "reply");
        later["shown"] = json!("sending");
        later["presented"] = json!("pill");
        let mut c2 = ctx();
        c2["pillShows"] = json!(true);
        c2["motion"] = json!(true);
        let d = stage.card_added(&later.to_string(), &c2.to_string(), 100);
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("arrive"));
        assert_eq!(d["state"]["plays"]["3"]["step"], json!("arrive"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "pillsLeaveMain"));
        stage.end_step(3.0);
        let mut c3 = ctx();
        c3["pillShows"] = json!(false);
        let d = stage.card_added(&later.to_string(), &c3.to_string(), 100);
        assert_eq!(d["kind"], json!("present"));
        let mut win = record(4, "reply", "window");
        win["shown"] = json!("sending");
        win["presented"] = json!("pill");
        let d = stage.card_added(&win.to_string(), &c2.to_string(), 100);
        assert_eq!(d["kind"], json!("none"));
    }

    #[test]
    fn fold_paths_and_go() {
        let mut stage = Stage::new();
        let r = record(1, "new", "sheet");
        let mut c = ctx();
        c["fromPresent"] = json!(true);
        c["motion"] = json!(true);
        c["motionScaleZero"] = json!(false);
        c["carriedPresent"] = json!(true);
        let d = stage.fold(&r.to_string(), false, &c.to_string(), 1000);
        assert_eq!(d["kind"], json!("wake"));
        assert_eq!(d["at"], json!(1050));

        c["carriedPresent"] = json!(false);
        let d = stage.fold(&r.to_string(), true, &c.to_string(), 1000);
        assert_eq!(d["kind"], json!("startFold"));
        assert_eq!(d["reduced"], json!(false));
        assert_eq!(d["state"]["plays"]["1"]["step"], json!("foldToSending"));

        let mut r2 = record(2, "reply", "reply");
        r2["archive"] = json!(true);
        r2["thread"] = json!(7);
        let mut c2 = ctx();
        c2["fromPresent"] = json!(false);
        let d = stage.fold(&r2.to_string(), false, &c2.to_string(), 1000);
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("enter"));
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "flowLeave"));
        assert!(ops.iter().any(|op| op["op"] == "archive"));
        assert_eq!(d["state"]["plays"]["2"]["step"], json!("enter"));

        let r3 = record(3, "new", "sheet");
        let mut c3 = ctx();
        c3["fromPresent"] = json!(true);
        c3["motion"] = json!(false);
        let d = stage.fold(&r3.to_string(), false, &c3.to_string(), 1000);
        assert_eq!(d["kind"], json!("folded"));
        assert_eq!(d["sending"], json!(false));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "flowLeave"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "pillsJump" && op["target"] == "pending"));

        assert_eq!(
            stage.fold_go("null", &c.to_string())["kind"],
            json!("cancel")
        );
        let mut c4 = ctx();
        c4["carriedOrigin"] = json!("reply");
        c4["motionScaleZero"] = json!(false);
        let d = stage.fold_go(&r.to_string(), &c4.to_string());
        assert_eq!(d["kind"], json!("proceed"));
        assert_eq!(d["reply"], json!(true));
        assert_eq!(d["reduced"], json!(false));
        c4["motionScaleZero"] = json!(true);
        let d = stage.fold_go(&r.to_string(), &c4.to_string());
        assert_eq!(d["reduced"], json!(true));
        let mut undoing = r.clone();
        undoing["undoing"] = json!("z");
        let d = stage.fold_go(&undoing.to_string(), &c4.to_string());
        assert_eq!(d["kind"], json!("cancel"));
    }

    #[test]
    fn folded_archive_window_pill_and_undo() {
        let mut stage = Stage::new();
        let mut r = record(1, "new", "sheet");
        r["archive"] = json!(true);
        r["thread"] = json!(7);
        let c = ctx();
        let d = stage.folded(&r.to_string(), true, &c.to_string());
        assert_eq!(d["countdown"], json!(true));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("launched"));
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "archive"));
        assert!(ops.iter().any(|op| op["op"] == "present" && op["how"] == "pill"));
        assert!(ops.iter().any(|op| op["op"] == "mark" && op["shown"] == "launched"));
        let d = stage.folded(&r.to_string(), false, &c.to_string());
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("pending"));
        let mut skip = r.clone();
        skip["archived"] = json!(true);
        let d = stage.archive(&skip.to_string(), &c.to_string());
        assert!(d["ops"].as_array().unwrap().is_empty());
        skip["archived"] = json!(false);
        skip["undoing"] = json!("z");
        assert!(stage.archive(&skip.to_string(), &c.to_string())["ops"].as_array().unwrap().is_empty());
        skip["undoing"] = json!("");
        skip["target"] = json!("unfolding");
        assert!(stage.archive(&skip.to_string(), &c.to_string())["ops"].as_array().unwrap().is_empty());

        r["origin"] = json!("window");
        r["slot"] = json!("1");
        let mut cw = ctx();
        cw["slotVisible"] = json!(false);
        let d = stage.window_pill(&r.to_string(), "pending", &cw.to_string());
        assert_eq!(d["kind"], json!("done"));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("pending"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "mark" && op["shown"] == "pending"));
        cw["slotVisible"] = json!(true);
        cw["motion"] = json!(true);
        let d = stage.window_pill(&r.to_string(), "sending", &cw.to_string());
        assert_eq!(d["kind"], json!("part"));
        assert_eq!(d["name"], json!("enter"));
        assert_eq!(d["state"]["plays"]["1"]["step"], json!("enter"));
        cw["motion"] = json!(false);
        let d = stage.window_pill(&r.to_string(), "sending", &cw.to_string());
        assert_eq!(d["kind"], json!("done"));
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "partsJump" && op["target"] == "sending"));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("launched"));

        let mut up = record(2, "new", "sheet");
        up["key"] = json!(2);
        let mut cu = ctx();
        cu["pillShows"] = json!(true);
        cu["motion"] = json!(true);
        let d = stage.undo_press(&up.to_string(), &cu.to_string(), 500);
        assert_eq!(d["press"], json!(true));
        assert_eq!(d["state"]["plays"]["2"]["undoAt"], json!(500));
        cu["motion"] = json!(false);
        let d = stage.reverse(&up.to_string(), &cu.to_string());
        assert_eq!(d["animate"], json!(false));
        assert_eq!(d["state"]["plays"]["2"]["reversed"], json!(true));
    }

    #[test]
    fn unfold_paths_and_unfold_go_plans() {
        let mut stage = Stage::new();
        let r = record(1, "new", "sheet");
        let mut c = ctx();
        c["pillShows"] = json!(true);
        c["motion"] = json!(true);
        c["carriedPresent"] = json!(true);
        let d = stage.unfold(&r.to_string(), &c.to_string(), 1000);
        assert_eq!(d["kind"], json!("wake"));
        assert_eq!(d["at"], json!(1050));
        c["carriedPresent"] = json!(false);
        let d = stage.unfold(&r.to_string(), &c.to_string(), 1000);
        assert_eq!(d["kind"], json!("startUnfold"));
        assert_eq!(d["reduced"], json!(false));
        assert_eq!(d["state"]["plays"]["1"]["step"], json!("unfold"));
        c["motion"] = json!(false);
        let d = stage.unfold(&r.to_string(), &c.to_string(), 1000);
        assert_eq!(d["kind"], json!("restore"));
        stage.begin_part(1.0, "unfold", "");

        let mut reply = record(2, "reply", "reply");
        reply["thread"] = json!(7);
        let mut cr = ctx();
        cr["sheetVisible"] = json!(false);
        cr["motionScaleZero"] = json!(false);
        let d = stage.unfold_go_start(&reply.to_string(), &cr.to_string());
        assert_eq!(d["wantsAnswered"], json!(true));
        assert_eq!(d["undim"], json!(true));
        assert_eq!(d["reduced"], json!(false));
        reply["thread"] = json!(8);
        let d = stage.unfold_go_start(&reply.to_string(), &cr.to_string());
        assert_eq!(d["wantsAnswered"], json!(false));

        cr["hostKind"] = json!("none");
        let d = stage.unfold_go_plan(1.0, &r.to_string(), &cr.to_string());
        assert_eq!(d["state"]["plays"]["1"]["step"], json!(""));
        assert_eq!(d["restore"], json!(true));
        assert_eq!(d["waitsRestore"], json!(true));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("removed"));

        let mut ch = ctx();
        ch["hostKind"] = json!("reply");
        ch["undim"] = json!(false);
        ch["answeredPresent"] = json!(true);
        ch["answeredMatch"] = json!(true);
        ch["motionScaleZero"] = json!(false);
        let d = stage.unfold_go_plan(2.0, &reply.to_string(), &ch.to_string());
        assert_eq!(d["origin"], json!("reply"));
        assert_eq!(d["holdReader"], json!(true));
        assert_eq!(d["dim"], json!(false));
        assert_eq!(d["answeredUnfold"], json!(true));
        assert_eq!(d["reduced"], json!(false));
        ch["hostKind"] = json!("sheet");
        ch["undim"] = json!(true);
        let d = stage.unfold_go_plan(2.0, &reply.to_string(), &ch.to_string());
        assert_eq!(d["origin"], json!("sheet"));
        assert_eq!(d["holdReader"], json!(false));
        assert_eq!(d["dim"], json!(true));
        assert_eq!(d["answeredUnfold"], json!(false));
    }

    #[test]
    fn restore_now_and_part_landed_bookkeeping() {
        let mut stage = Stage::new();
        let r = record(1, "reply", "reply");
        let mut c = ctx();
        c["pillShows"] = json!(true);
        let d = stage.restore_now(&r.to_string(), false, &c.to_string());
        assert_eq!(d["quietClose"], json!(true));
        assert_eq!(d["waitsRestore"], json!(true));
        assert_eq!(d["focusBack"], json!(false));
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("removed"));
        assert_eq!(d["state"]["plays"]["1"]["waitsRestore"], json!(true));
        let d = stage.restore_now(&r.to_string(), true, &c.to_string());
        assert_eq!(d["focusBack"], json!(true));
        assert_eq!(d["releaseLater"], json!(true));
        assert_eq!(d["waitsRestore"], json!(false));

        stage.ensure_play(2.0);
        stage.begin_part(2.0, "sentCard", "delivered");
        let mut r2 = record(2, "reply", "reply");
        r2["key"] = json!(2);
        let d = stage.part_landed("2", "sentCard", &r2.to_string());
        assert_eq!(d["ignore"], json!(false));
        assert_eq!(d["kind"], json!("none"));
        assert_eq!(d["state"]["plays"]["2"]["shown"], json!("delivered"));
        assert_eq!(d["state"]["plays"]["2"]["step"], json!(""));
        assert_eq!(d["soon"], json!(true));
        let d = stage.part_landed("2", "other", &r.to_string());
        assert_eq!(d["ignore"], json!(true));

        stage.ensure_play(3.0);
        stage.begin_part(3.0, "enter", "");
        let mut r3 = record(3, "new", "sheet");
        r3["key"] = json!(3);
        let d = stage.part_landed("3", "enter", &r3.to_string());
        assert_eq!(d["kind"], json!("entered"));
        stage.ensure_play(4.0);
        stage.begin_part(4.0, "leave", "removed");
        let mut r4 = record(4, "new", "sheet");
        r4["key"] = json!(4);
        let d = stage.part_landed("4", "leave", &r4.to_string());
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "mark" && op["shown"] == "removed"));
        stage.ensure_play(5.0);
        stage.begin_part(5.0, "rise", "delivered");
        let mut r5 = record(5, "reply", "reply");
        r5["key"] = json!(5);
        let d = stage.part_landed("5", "rise", &r5.to_string());
        assert!(d["ops"].as_array().unwrap().iter().any(|op| op["op"] == "mark" && op["shown"] == "launched"));
        stage.ensure_play(6.0);
        stage.begin_part(6.0, "failedEdit", "unfolding");
        let mut r6 = record(6, "reply", "reply");
        r6["key"] = json!(6);
        let d = stage.part_landed("6", "failedEdit", &r6.to_string());
        assert_eq!(d["kind"], json!("restoreNow"));
        assert_eq!(d["state"]["plays"]["6"]["step"], json!(""));
        assert_eq!(d["soon"], json!(true));
    }

    #[test]
    fn entered_revision_and_restored() {
        let mut stage = Stage::new();
        let mut r = record(1, "reply", "reply");
        r["target"] = json!("pending");
        let d = stage.entered(&r.to_string());
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("pending"));
        r["target"] = json!("sending");
        let d = stage.entered(&r.to_string());
        assert_eq!(d["state"]["plays"]["1"]["shown"], json!("launched"));
        assert!(stage.entered("null")["ops"].as_array().unwrap().is_empty());

        stage.ensure_play(2.0);
        let mut card = record(2, "reply", "reply");
        card["presented"] = json!("card");
        card["shown"] = json!("sending");
        card["target"] = json!("failed");
        let mut c = ctx();
        c["paneAtYEnd"] = json!(true);
        let _ = stage.card_added(&card.to_string(), &c.to_string(), 100);
        stage.end_step(2.0);
        let d = stage.revision(&serde_json::to_string(&vec![card.clone()]).unwrap(), false);
        assert_eq!(d["state"]["plays"]["2"]["atEnd"], json!(false));
        let d = stage.revision(&serde_json::to_string(&vec![card]).unwrap(), true);
        assert_eq!(d["state"]["plays"]["2"]["atEnd"], json!(true));

        stage.ensure_play(3.0);
        let mut rr = record(3, "reply", "reply");
        rr["key"] = json!(3);
        rr["draftId"] = json!("d3");
        let d = stage.restore_now(&rr.to_string(), false, &ctx().to_string());
        assert_eq!(d["state"]["plays"]["3"]["waitsRestore"], json!(true));
        let candidates = vec![json!({"key": 3, "draftId": "d3"})];
        let mut cc = ctx();
        cc["replyDraftId"] = Value::Null;
        cc["sheetDraftId"] = json!("d3");
        let d = stage.restored(&serde_json::to_string(&candidates).unwrap(), &cc.to_string());
        assert_eq!(d["release"], json!([3]));
        assert_eq!(d["state"]["plays"]["3"]["waitsRestore"], json!(false));
        stage.ensure_play(3.0);
        let d = stage.restore_now(&rr.to_string(), false, &ctx().to_string());
        assert_eq!(d["state"]["plays"]["3"]["waitsRestore"], json!(true));
        cc["sheetDraftId"] = json!("other");
        let d = stage.restored(&serde_json::to_string(&candidates).unwrap(), &cc.to_string());
        assert_eq!(d["release"], json!([]));
    }

    #[test]
    fn finish_ends_steps_entered_and_carried() {
        let mut stage = Stage::new();
        stage.ensure_play(1.0);
        let mut r1 = record(1, "new", "sheet");
        r1["key"] = json!(1);
        let mut c = ctx();
        c["fromPresent"] = json!(false);
        stage.fold(&r1.to_string(), false, &c.to_string(), 100);
        assert_eq!(stage.ensure_play(1.0)["state"]["running"], json!(1));
        stage.ensure_play(2.0);
        stage.ensure_play(3.0);
        stage.begin_part(3.0, "fold", "");
        let d = stage.finish(true, 3.0);
        assert_eq!(d["endCarried"], json!(true));
        assert_eq!(d["enteredKeys"], json!([1]));
        assert_eq!(d["state"]["running"], json!(0));
        for key in ["1", "2", "3"] {
            assert_eq!(d["state"]["plays"][key]["step"], json!(""));
            assert_eq!(d["state"]["plays"][key]["jump"], json!(true));
        }
    }

    #[test]
    fn scroll_finish_and_bad_inputs() {
        assert!(scroll_finish(&[json!("fold"), json!("rise")]));
        assert!(scroll_finish(&[json!("directRise")]));
        assert!(!scroll_finish(&[json!("fold"), json!("arrive")]));
        assert!(!scroll_finish(&[]));

        let mut stage = Stage::new();
        let _ = parse_optional_record("{");
        assert_eq!(parse_context("{"), Value::Null);
        assert!(parse_records("nope").is_empty());
        assert!(stage.sync("{").get("state").is_some());
        assert!(stage.advance("null", "null").get("next").is_some());
        assert!(stage.jump("{", "x", "y", "z").get("handled").is_some());
        assert!(stage.submitted("null", "pending", "null", 0).get("kind").is_some());
        assert!(stage.counting("null", "pending", "null", 0).get("kind").is_some());
        assert!(stage.after_launch("null", "failed", "sending", "null").get("kind").is_some());
        assert!(stage.pill_step("null", "retext", "sending", "null").get("kind").is_some());
        assert!(stage.launch("null", "sending", "null", 0).get("kind").is_some());
        assert!(stage.launch_pill("null", "failed", "null").get("kind").is_some());
        assert!(stage.direct_rise("null", "null", 0).get("kind").is_some());
        assert!(stage.card_added("null", "null", 0).get("kind").is_some());
        assert!(stage.fold("null", false, "null", 0).get("kind").is_some());
        assert!(stage.folded("null", false, "null").get("ops").is_some());
        assert!(stage.fold_go("null", "null").get("kind").is_some());
        assert!(stage.archive("null", "null").get("ops").is_some());
        assert!(stage.pill_end_plan("null", "failed", "null").get("ok").is_some());
        assert!(stage.window_pill("null", "pending", "null").get("kind").is_some());
        assert!(stage.undo_press("null", "null", 0).get("press").is_some());
        assert!(stage.reverse("null", "null").get("animate").is_some());
        assert!(stage.unfold("null", "null", 0).get("kind").is_some());
        assert!(stage.unfold_go_start("null", "null").get("wantsAnswered").is_some());
        assert!(stage.unfold_go_plan(1.0, "null", "null").get("kind").is_some());
        assert!(stage.restore_now("null", false, "null").get("ops").is_some());
        assert!(stage.part_landed("x", "y", "null").get("ignore").is_some());
        assert!(stage.entered("null").get("ops").is_some());
        assert!(stage.revision("null", false).get("state").is_some());
        assert!(stage.restored("null", "null").get("release").is_some());
        assert!(stage.finish(false, -1.0).get("state").is_some());
        assert_eq!(countdown_plan(&[]), json!({"updates": [], "stop": true}));
    }
}
