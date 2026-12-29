//! `SendTrackerCore`: the QML adapter for `mailbox_app_core::send_tracker`.
//!
//! The send records, phase rules, coverage, preview asking, list summaries and timer plan live
//! in `app-core`. This bridge converts JSON and result envelopes. QML keeps the visual `View`,
//! timers, clock reads, signals and object identity.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type SendTrackerCore = super::SendTrackerCoreRust;

        #[qinvokable]
        #[cxx_name = "setRows"]
        fn set_rows(self: Pin<&mut SendTrackerCore>, json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setDone"]
        fn set_done(
            self: Pin<&mut SendTrackerCore>,
            json: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "setAccountStates"]
        fn set_account_states(self: Pin<&mut SendTrackerCore>, json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setAccounts"]
        fn set_accounts(self: Pin<&mut SendTrackerCore>, json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setHoverOutbox"]
        fn set_hover_outbox(self: Pin<&mut SendTrackerCore>, outbox: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "setRetireAfter"]
        fn set_retire_after(self: Pin<&mut SendTrackerCore>, ms: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "updateView"]
        fn update_view(
            self: Pin<&mut SendTrackerCore>,
            id: &QString,
            thread: f64,
            messages_json: &QString,
            has_reader: bool,
            is_main: bool,
            messages_changed: bool,
        );
        #[qinvokable]
        #[cxx_name = "addView"]
        fn add_view(
            self: Pin<&mut SendTrackerCore>,
            id: &QString,
            thread: f64,
            messages_json: &QString,
            has_reader: bool,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "removeView"]
        fn remove_view(
            self: Pin<&mut SendTrackerCore>,
            id: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "messagesFollow"]
        fn messages_follow(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "askPreviews"]
        fn ask_previews(self: Pin<&mut SendTrackerCore>) -> QString;
        #[qinvokable]
        #[cxx_name = "previewed"]
        fn previewed(
            self: Pin<&mut SendTrackerCore>,
            outbox: f64,
            json: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;

        #[qinvokable]
        fn begin(
            self: Pin<&mut SendTrackerCore>,
            state_json: &QString,
            options_json: &QString,
            origin: &QString,
            slot: &QString,
            undo_ms: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn acked(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            outbox: f64,
            send_at_ms: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn refused(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            text: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn undo(
            self: Pin<&mut SendTrackerCore>,
            outbox: f64,
            via: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "undoSubmitting"]
        fn undo_submitting(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            via: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn undone(
            self: Pin<&mut SendTrackerCore>,
            outbox: f64,
            draft: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "undoFailed"]
        fn undo_failed(
            self: Pin<&mut SendTrackerCore>,
            outbox: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn delivered(
            self: Pin<&mut SendTrackerCore>,
            outbox: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn detach(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "markShown"]
        fn mark_shown(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            shown: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "markArchived"]
        fn mark_archived(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "markPresented"]
        fn mark_presented(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            presented: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "moveSlot"]
        fn move_slot(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            slot: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn release(
            self: Pin<&mut SendTrackerCore>,
            key: f64,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "holdForQuit"]
        fn hold_for_quit(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "releaseQuitHolds"]
        fn release_quit_holds(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn sync(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn publish(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "publishCover"]
        fn publish_cover(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        fn plan(self: Pin<&mut SendTrackerCore>, now_ms: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "listSync"]
        fn list_sync(
            self: Pin<&mut SendTrackerCore>,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "listPreviewed"]
        fn list_previewed(
            self: Pin<&mut SendTrackerCore>,
            outbox: f64,
            json: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "listConverged"]
        fn list_converged(
            self: Pin<&mut SendTrackerCore>,
            thread: f64,
            message_id: &QString,
            now_ms: f64,
            format_now_ms: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "recordFor"]
        fn record_for(self: &SendTrackerCore, key: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "recordOf"]
        fn record_of(self: &SendTrackerCore, outbox: f64) -> QString;
        #[qinvokable]
        fn tracks(self: &SendTrackerCore, outbox: f64) -> bool;
        #[qinvokable]
        fn submitting(self: &SendTrackerCore, key: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "pillFor"]
        fn pill_for(self: &SendTrackerCore, slot: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "outgoingFor"]
        fn outgoing_for(self: &SendTrackerCore, thread: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "leftMs"]
        fn left_ms(self: &SendTrackerCore, record_json: &QString, now_ms: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "secondsLeft"]
        fn seconds_left(self: &SendTrackerCore, record_json: &QString, now_ms: f64) -> f64;
        #[qinvokable]
        fn target(self: &SendTrackerCore, record_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "isReply"]
        fn is_reply(self: &SendTrackerCore, kind: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "viaFor"]
        fn via_for(self: &SendTrackerCore, how: &QString) -> QString;
        #[qinvokable]
        fn ep(
            self: &SendTrackerCore,
            record_json: &QString,
            row_json: &QString,
            outcome_json: &QString,
            account_json: &QString,
            at_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "heldOf"]
        fn held_of(self: &SendTrackerCore, row_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "hasCard"]
        fn has_card(self: &SendTrackerCore, record_json: &QString) -> bool;
        #[qinvokable]
        fn cardless(self: &SendTrackerCore, record_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "statusOf"]
        fn status_of(self: &SendTrackerCore, record_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "edgeOf"]
        fn edge_of(self: &SendTrackerCore, record_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "bannerOf"]
        fn banner_of(self: &SendTrackerCore, record_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "copyOf"]
        fn copy_of(self: &SendTrackerCore, record_json: &QString) -> f64;
        #[qinvokable]
        fn resolve(self: &SendTrackerCore, id: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "replyTarget"]
        fn reply_target(self: &SendTrackerCore, thread: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "holdsReplyBar"]
        fn holds_reply_bar(self: &SendTrackerCore, thread: f64) -> bool;
        #[qinvokable]
        fn retired(self: &SendTrackerCore, record_json: &QString, now_ms: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "heldOutboxes"]
        fn held_outboxes(self: &SendTrackerCore) -> QString;
        #[qinvokable]
        #[cxx_name = "accountFor"]
        fn account_for(self: &SendTrackerCore, id: f64) -> QString;
    }
}

use std::collections::BTreeMap;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::send_tracker::{self as rules, Effects, Options, Record, Tracker};
use serde::Serialize;
use serde_json::{Map, Value};

pub struct SendTrackerCoreRust {
    tracker: Tracker,
    outputs: rules::Outputs,
}

impl Default for SendTrackerCoreRust {
    fn default() -> Self {
        let tracker = Tracker::new();
        let outputs = tracker.outputs();
        Self { tracker, outputs }
    }
}

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn json_text<T: Serialize>(value: &T) -> QString {
    text(serde_json::to_string(value).unwrap_or_else(|_| "null".into()))
}

fn now_i64(value: f64) -> i64 {
    value as i64
}

fn format_now(value: f64) -> Option<i64> {
    if value < 0.0 { None } else { Some(value as i64) }
}

fn parse_array(value: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(value)
        .ok()
        .and_then(|parsed| parsed.as_array().cloned())
        .unwrap_or_default()
}

fn parse_record(value: &str) -> Option<Record> {
    serde_json::from_str::<Record>(value).ok()
}

fn parse_optional_value(value: &str) -> Option<Value> {
    let parsed = serde_json::from_str::<Value>(value).ok()?;
    if parsed.is_null() { None } else { Some(parsed) }
}

fn map_string<T: Serialize>(map: &BTreeMap<i64, T>) -> Value {
    let mut out = Map::new();
    for (key, value) in map {
        out.insert(key.to_string(), serde_json::to_value(value).unwrap_or(Value::Null));
    }
    Value::Object(out)
}

fn map_string_value<T: Serialize>(map: &BTreeMap<i64, T>) -> Value {
    map_string(map)
}

fn diff_outputs(old: &rules::Outputs, new: &rules::Outputs) -> Map<String, Value> {
    let mut out = Map::new();
    if old.records != new.records {
        out.insert(
            "records".into(),
            serde_json::to_value(&new.records).unwrap_or(Value::Null),
        );
    }
    if old.revision != new.revision {
        out.insert("revision".into(), Value::from(new.revision));
    }
    if old.asked != new.asked {
        let mut asked = Map::new();
        for (key, via) in &new.asked {
            asked.insert(key.to_string(), Value::String(via.clone()));
        }
        out.insert("asked".into(), Value::Object(asked));
    }
    if old.row_status != new.row_status {
        out.insert("rowStatus".into(), map_string(&new.row_status));
    }
    if old.outgoing != new.outgoing {
        out.insert("outgoing".into(), map_string(&new.outgoing));
    }
    if old.held_outbox != new.held_outbox {
        out.insert("heldOutbox".into(), Value::from(new.held_outbox));
    }
    if old.undoable != new.undoable {
        out.insert(
            "undoable".into(),
            serde_json::to_value(&new.undoable).unwrap_or(Value::Null),
        );
    }
    if old.unacked_waiting != new.unacked_waiting {
        out.insert("unackedWaiting".into(), Value::from(new.unacked_waiting));
    }
    if old.quiet_count != new.quiet_count {
        out.insert("quietCount".into(), Value::from(new.quiet_count));
    }
    if old.copies_told != new.copies_told {
        let mut told = Map::new();
        for (key, copy) in &new.copies_told {
            told.insert(key.to_string(), Value::from(*copy));
        }
        out.insert("copiesTold".into(), Value::Object(told));
    }
    if old.list_sending != new.list_sending {
        out.insert(
            "listSending".into(),
            Value::String(new.list_sending.clone()),
        );
    }
    if old.list_kept != new.list_kept {
        out.insert("listKept".into(), map_string(&new.list_kept));
    }
    if old.list_parts != new.list_parts {
        out.insert("listParts".into(), map_string(&new.list_parts));
    }
    if old.list_asked != new.list_asked {
        out.insert("listAsked".into(), map_string_value(&new.list_asked));
    }
    if old.list_done != new.list_done {
        out.insert("listDone".into(), map_string_value(&new.list_done));
    }
    if old.quit_hold != new.quit_hold {
        out.insert("quitHold".into(), Value::Bool(new.quit_hold));
    }
    if old.hourly_running != new.hourly_running {
        out.insert("hourlyRunning".into(), Value::Bool(new.hourly_running));
    }
    if old.timers != new.timers {
        out.insert(
            "timers".into(),
            serde_json::to_value(&new.timers).unwrap_or(Value::Null),
        );
    }
    out
}

fn finish(
    core: &mut SendTrackerCoreRust,
    result: Value,
    effects: Effects,
) -> QString {
    let new_outputs = core.tracker.outputs();
    let changed = diff_outputs(&core.outputs, &new_outputs);
    core.outputs = new_outputs;
    let mut envelope = Map::new();
    envelope.insert("result".into(), result);
    envelope.insert(
        "effects".into(),
        serde_json::to_value(&effects).unwrap_or(Value::Null),
    );
    envelope.insert("outputs".into(), Value::Object(changed));
    text(serde_json::to_string(&Value::Object(envelope)).unwrap_or_else(|_| "{}".into()))
}

fn record_json(record: Option<&Record>) -> QString {
    json_text(&record)
}

impl qobject::SendTrackerCore {
    fn set_rows(self: Pin<&mut Self>, json: &QString) -> QString {
        let rows = parse_array(&json.to_string());
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        rust.tracker.set_rows(rows);
        finish(&mut rust, Value::Null, Effects::default())
    }

    fn set_done(self: Pin<&mut Self>, json: &QString, now_ms: f64, format_now_ms: f64) -> QString {
        let done = parse_array(&json.to_string());
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.set_done(done, now_i64(now_ms), now_i64(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn set_account_states(self: Pin<&mut Self>, json: &QString) -> QString {
        let states = parse_array(&json.to_string());
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        rust.tracker.set_account_states(states);
        finish(&mut rust, Value::Null, Effects::default())
    }

    fn set_accounts(self: Pin<&mut Self>, json: &QString) -> QString {
        let accounts = parse_array(&json.to_string());
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        rust.tracker.set_accounts(accounts);
        finish(&mut rust, Value::Null, Effects::default())
    }

    fn set_hover_outbox(self: Pin<&mut Self>, outbox: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        rust.tracker.set_hover_outbox(now_i64(outbox));
        finish(&mut rust, Value::Null, Effects::default())
    }

    fn set_retire_after(self: Pin<&mut Self>, ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        rust.tracker.set_retire_after(now_i64(ms));
        finish(&mut rust, Value::Null, Effects::default())
    }

    fn update_view(
        self: Pin<&mut Self>,
        id: &QString,
        thread: f64,
        messages_json: &QString,
        has_reader: bool,
        is_main: bool,
        messages_changed: bool,
    ) {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        rust.tracker.set_view(
            &id.to_string(),
            now_i64(thread),
            &messages_json.to_string(),
            has_reader,
            is_main,
            messages_changed,
        );
    }

    fn add_view(
        self: Pin<&mut Self>,
        id: &QString,
        thread: f64,
        messages_json: &QString,
        has_reader: bool,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.add_view(
            &id.to_string(),
            now_i64(thread),
            &messages_json.to_string(),
            has_reader,
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn remove_view(self: Pin<&mut Self>, id: &QString, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.remove_view(
            &id.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn messages_follow(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .messages_follow(now_i64(now_ms), format_now(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn ask_previews(self: Pin<&mut Self>) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.ask_previews();
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn previewed(
        self: Pin<&mut Self>,
        outbox: f64,
        json: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.previewed(
            now_i64(outbox),
            &json.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    #[allow(clippy::too_many_arguments)]
    fn begin(
        self: Pin<&mut Self>,
        state_json: &QString,
        options_json: &QString,
        origin: &QString,
        slot: &QString,
        undo_ms: f64,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let state: Value = serde_json::from_str(&state_json.to_string()).unwrap_or(Value::Null);
        let options: Options =
            serde_json::from_str(&options_json.to_string()).unwrap_or_default();
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.begin(
            state,
            options,
            &origin.to_string(),
            &slot.to_string(),
            now_i64(undo_ms),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn acked(
        self: Pin<&mut Self>,
        key: f64,
        outbox: f64,
        send_at_ms: f64,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.acked(
            now_i64(key),
            now_i64(outbox),
            now_i64(send_at_ms),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn refused(
        self: Pin<&mut Self>,
        key: f64,
        text: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.refused(
            now_i64(key),
            &text.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn undo(
        self: Pin<&mut Self>,
        outbox: f64,
        via: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.undo(
            now_i64(outbox),
            &via.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Bool(outcome.value), outcome.effects)
    }

    fn undo_submitting(
        self: Pin<&mut Self>,
        key: f64,
        via: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.undo_submitting(
            now_i64(key),
            &via.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Bool(outcome.value), outcome.effects)
    }

    fn undone(
        self: Pin<&mut Self>,
        outbox: f64,
        draft: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.undone(
            now_i64(outbox),
            Value::String(draft.to_string()),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn undo_failed(self: Pin<&mut Self>, outbox: f64, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.undo_failed(
            now_i64(outbox),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn delivered(self: Pin<&mut Self>, outbox: f64, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.delivered(
            now_i64(outbox),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Bool(outcome.value), outcome.effects)
    }

    fn detach(self: Pin<&mut Self>, key: f64, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.detach(
            now_i64(key),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn mark_shown(
        self: Pin<&mut Self>,
        key: f64,
        shown: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.mark_shown(
            now_i64(key),
            &shown.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn mark_archived(self: Pin<&mut Self>, key: f64, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.mark_archived(
            now_i64(key),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn mark_presented(
        self: Pin<&mut Self>,
        key: f64,
        presented: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.mark_presented(
            now_i64(key),
            &presented.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn move_slot(
        self: Pin<&mut Self>,
        key: f64,
        slot: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.move_slot(
            now_i64(key),
            &slot.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn release(self: Pin<&mut Self>, key: f64, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.release(
            now_i64(key),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn hold_for_quit(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .hold_for_quit(now_i64(now_ms), format_now(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn release_quit_holds(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .release_quit_holds(now_i64(now_ms), format_now(format_now_ms));
        let result = serde_json::to_value(&outcome.value).unwrap_or(Value::Null);
        finish(&mut rust, result, outcome.effects)
    }

    fn sync(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .sync(now_i64(now_ms), format_now(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn publish(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .publish(now_i64(now_ms), format_now(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn publish_cover(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .publish_cover(now_i64(now_ms), format_now(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn plan(self: Pin<&mut Self>, now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.plan(now_i64(now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn list_sync(self: Pin<&mut Self>, now_ms: f64, format_now_ms: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust
            .tracker
            .list_sync(now_i64(now_ms), format_now(format_now_ms));
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn list_previewed(
        self: Pin<&mut Self>,
        outbox: f64,
        json: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.list_previewed(
            now_i64(outbox),
            &json.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn list_converged(
        self: Pin<&mut Self>,
        thread: f64,
        message_id: &QString,
        now_ms: f64,
        format_now_ms: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        let outcome = rust.tracker.list_converged(
            now_i64(thread),
            &message_id.to_string(),
            now_i64(now_ms),
            format_now(format_now_ms),
        );
        finish(&mut rust, Value::Null, outcome.effects)
    }

    fn record_for(&self, key: f64) -> QString {
        record_json(self.rust().tracker.record_for(now_i64(key)))
    }

    fn record_of(&self, outbox: f64) -> QString {
        record_json(self.rust().tracker.record_of(now_i64(outbox)))
    }

    fn tracks(&self, outbox: f64) -> bool {
        self.rust().tracker.tracks(now_i64(outbox))
    }

    fn submitting(&self, key: f64) -> bool {
        self.rust().tracker.submitting(now_i64(key))
    }

    fn pill_for(&self, slot: &QString) -> QString {
        record_json(self.rust().tracker.pill_for(&slot.to_string()))
    }

    fn outgoing_for(&self, thread: f64) -> QString {
        json_text(&self.rust().tracker.outgoing_for(now_i64(thread)))
    }

    fn left_ms(&self, record_json: &QString, now_ms: f64) -> f64 {
        parse_record(&record_json.to_string())
            .map(|record| rules::left_ms(&record, now_i64(now_ms)))
            .unwrap_or(0) as f64
    }

    fn seconds_left(&self, record_json: &QString, now_ms: f64) -> f64 {
        parse_record(&record_json.to_string())
            .map(|record| rules::seconds_left(&record, now_i64(now_ms)))
            .unwrap_or(0) as f64
    }

    fn target(&self, record_json: &QString) -> QString {
        parse_record(&record_json.to_string()).map_or_else(
            || text("gone".into()),
            |record| text(rules::target(&record).into()),
        )
    }

    fn is_reply(&self, kind: &QString) -> bool {
        rules::is_reply(&kind.to_string())
    }

    fn via_for(&self, how: &QString) -> QString {
        text(rules::via_for(&how.to_string()).into())
    }

    fn ep(
        &self,
        record_json: &QString,
        row_json: &QString,
        outcome_json: &QString,
        account_json: &QString,
        at_ms: f64,
    ) -> QString {
        let Some(record) = parse_record(&record_json.to_string()) else {
            return QString::default();
        };
        let row = parse_optional_value(&row_json.to_string());
        let outcome = parse_optional_value(&outcome_json.to_string());
        let account = parse_optional_value(&account_json.to_string());
        text(rules::ep(
            &record,
            row.as_ref(),
            outcome.as_ref(),
            account.as_ref(),
            now_i64(at_ms),
        ))
    }

    fn held_of(&self, row_json: &QString) -> f64 {
        parse_optional_value(&row_json.to_string())
            .map(|row| rules::held_of(&row))
            .unwrap_or(-1) as f64
    }

    fn has_card(&self, record_json: &QString) -> bool {
        parse_record(&record_json.to_string()).is_some_and(|record| rules::has_card(&record))
    }

    fn cardless(&self, record_json: &QString) -> bool {
        parse_record(&record_json.to_string())
            .is_none_or(|record| self.rust().tracker.cardless(&record))
    }

    fn status_of(&self, record_json: &QString) -> QString {
        parse_record(&record_json.to_string())
            .map(|record| text(rules::status_of(&record)))
            .unwrap_or_default()
    }

    fn edge_of(&self, record_json: &QString) -> QString {
        parse_record(&record_json.to_string())
            .map(|record| text(rules::edge_of(&record)))
            .unwrap_or_default()
    }

    fn banner_of(&self, record_json: &QString) -> QString {
        match parse_record(&record_json.to_string()) {
            Some(record) => json_text(&self.rust().tracker.banner_of(&record)),
            None => text("null".into()),
        }
    }

    fn copy_of(&self, record_json: &QString) -> f64 {
        parse_record(&record_json.to_string())
            .map_or(-1, |record| rules::copy_of(Some(&record))) as f64
    }

    fn resolve(&self, id: f64) -> f64 {
        self.rust().tracker.resolve(now_i64(id)) as f64
    }

    fn reply_target(&self, thread: f64) -> f64 {
        self.rust().tracker.reply_target(now_i64(thread)) as f64
    }

    fn holds_reply_bar(&self, thread: f64) -> bool {
        self.rust().tracker.holds_reply_bar(now_i64(thread))
    }

    fn retired(&self, record_json: &QString, now_ms: f64) -> bool {
        parse_record(&record_json.to_string())
            .is_some_and(|record| self.rust().tracker.retired(&record, now_i64(now_ms)))
    }

    fn held_outboxes(&self) -> QString {
        json_text(&self.rust().tracker.held_outboxes())
    }

    fn account_for(&self, id: f64) -> QString {
        json_text(&self.rust().tracker.account_for(now_i64(id)))
    }
}
