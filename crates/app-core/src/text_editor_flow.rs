//! Toolkit-free state and rules for `TextEditorFlow.qml`: the composer's sessions in the
//! person's own text editor.
//!
//! QML keeps the `TextEditor` calls, editor fields, popups, focus and the localized words.
//! This module owns the session map and its transitions, the banner and Send decisions, the
//! plain-text loss list, the check and outcome plans and the sweep plan.

use serde_json::{Map, Value, json};

use crate::compose::rich::Rich;

/// The session status values shared with QML.
pub const STATUS_WRITING: &str = "writing";
pub const STATUS_HANDED_OFF: &str = "handedOff";
pub const STATUS_NOT_STARTED: &str = "notStarted";

fn parse_value(json: &str) -> Value {
    serde_json::from_str(json).unwrap_or(Value::Null)
}

fn parse_object(json: &str) -> Map<String, Value> {
    match parse_value(json) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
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

fn js_strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
        (Value::String(x), Value::String(y)) => x == y,
        _ => false,
    }
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

fn field_str(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(other) if !other.is_null() => js_string(other),
        _ => String::new(),
    }
}

/// The session key of a composer state, when `state.draftId` is truthy (as in QML).
fn draft_key(state: &Value) -> Option<String> {
    let draft = state.get("draftId")?;
    js_truthy(draft).then(|| js_string(draft))
}

fn status_of(session: &Value) -> Option<&str> {
    session.get("status").and_then(Value::as_str)
}

fn session_for<'a>(sessions: &'a Map<String, Value>, state: &Value) -> Option<&'a Value> {
    let key = draft_key(state)?;
    sessions.get(&key).filter(|session| js_truthy(session))
}

/// `sessions[draftId] ?? null` for a truthy `draftId`, else `null`.
pub fn session_of(sessions_json: &str, draft_id: &str) -> String {
    if draft_id.is_empty() {
        return "null".into();
    }
    let sessions = parse_object(sessions_json);
    let value = match sessions.get(draft_id) {
        Some(value) if !value.is_null() => value.clone(),
        _ => Value::Null,
    };
    to_json(value)
}

/// A shallow copy of `sessions` with `draft_id` set to `session`, or deleted for a falsy one.
pub fn set_session(sessions_json: &str, draft_id: &str, session_json: &str) -> String {
    let mut sessions = parse_object(sessions_json);
    let session = parse_value(session_json);
    if js_truthy(&session) {
        sessions.insert(draft_id.to_owned(), session);
    } else {
        sessions.remove(draft_id);
    }
    to_json(Value::Object(sessions))
}

/// Whether the draft's editor session locks its composer.
pub fn locked(sessions_json: &str, state_json: &str) -> bool {
    let sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    match session_for(&sessions, &state) {
        Some(session) => status_of(session) != Some(STATUS_NOT_STARTED),
        None => false,
    }
}

/// Why Send waits: JSON `{ kind: "none" | "pressDone" | "quit", name? }`.
pub fn send_reason(sessions_json: &str, state_json: &str) -> String {
    let sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    let decision = match session_for(&sessions, &state) {
        None => json!({ "kind": "none" }),
        Some(session) if status_of(session) == Some(STATUS_NOT_STARTED) => json!({ "kind": "none" }),
        Some(session) if status_of(session) == Some(STATUS_HANDED_OFF) => {
            json!({ "kind": "pressDone" })
        }
        Some(session) => json!({ "kind": "quit", "name": field_str(session, "name") }),
    };
    to_json(decision)
}

/// The composer banner: JSON `{ kind: "none" | "problem" | "handedOff" | "writing", ... }`.
pub fn notice(sessions_json: &str, state_json: &str) -> String {
    let sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    let decision = match session_for(&sessions, &state) {
        None => json!({ "kind": "none" }),
        Some(session) if status_of(session) == Some(STATUS_NOT_STARTED) => {
            json!({ "kind": "problem", "problem": field_str(session, "problem") })
        }
        Some(session) if status_of(session) == Some(STATUS_HANDED_OFF) => {
            json!({ "kind": "handedOff", "subject": field_str(session, "subject") })
        }
        Some(session) => json!({ "kind": "writing", "name": field_str(session, "name") }),
    };
    to_json(decision)
}

/// The notification tone token: "danger" for an editor that did not start, else empty.
pub fn notice_tone(sessions_json: &str, state_json: &str) -> &'static str {
    let sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    let status = session_for(&sessions, &state).and_then(status_of);
    if status == Some(STATUS_NOT_STARTED) {
        "danger"
    } else {
        ""
    }
}

/// The notification icon token: `alert` for an editor that did not start, else `square-code`.
pub fn notice_icon(sessions_json: &str, state_json: &str) -> &'static str {
    let sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    let status = session_for(&sessions, &state).and_then(status_of);
    if status == Some(STATUS_NOT_STARTED) {
        "alert"
    } else {
        "square-code"
    }
}

/// The banner action token: "settings", "done", "editHere", or empty.
pub fn notice_action(sessions_json: &str, state_json: &str) -> &'static str {
    let sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    match session_for(&sessions, &state).and_then(status_of) {
        Some(STATUS_NOT_STARTED) => "settings",
        Some(STATUS_HANDED_OFF) => "done",
        Some(STATUS_WRITING) => "editHere",
        _ => "",
    }
}

/// The banner action's plan: JSON `{ action, draftId?, sessions? }`.
pub fn act_plan(sessions_json: &str, state_json: &str) -> String {
    let mut sessions = parse_object(sessions_json);
    let state = parse_value(state_json);
    let Some(key) = draft_key(&state) else {
        return json!({ "action": "none" }).to_string();
    };
    let Some(session) = sessions
        .get(&key)
        .filter(|session| js_truthy(session))
        .cloned()
    else {
        return json!({ "action": "none" }).to_string();
    };
    sessions.remove(&key);
    let action = match status_of(&session) {
        Some(STATUS_NOT_STARTED) => "settings",
        Some(STATUS_HANDED_OFF) => "focusSend",
        _ => "focusEditor",
    };
    to_json(json!({
        "action": action,
        "draftId": key,
        "sessions": sessions,
    }))
}

/// Whether the plain-text question proceeds once answered.
pub fn answer_proceed(proceed: bool, has_ask: bool, has_state: bool) -> bool {
    proceed && has_ask && has_state
}

/// What plain text loses: JSON `{ marks, links, images: [{ name }] }`.
fn loss_details(html: &str, shown_ids_json: &str, state_json: &str) -> Value {
    let (marks, links) = Rich::parse(html).formats();
    let shown = match parse_value(shown_ids_json) {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    let state = parse_value(state_json);
    let inline_files = match state.get("inlineFiles") {
        Some(Value::Array(files)) => files.clone(),
        _ => Vec::new(),
    };
    let images: Vec<Value> = inline_files
        .iter()
        .filter(|file| {
            let original = file.get("original").is_some_and(js_truthy);
            let shown_match = file
                .get("contentId")
                .is_some_and(|id| shown.iter().any(|shown_id| js_strict_eq(shown_id, id)));
            !original && shown_match
        })
        .map(|file| {
            let name = match file.get("name") {
                Some(Value::String(text)) => text.clone(),
                Some(other) if js_truthy(other) => js_string(other),
                _ => String::new(),
            };
            json!({ "name": name })
        })
        .collect();
    json!({ "marks": marks, "links": links, "images": images })
}

fn loss_is_empty(loss: &Value) -> bool {
    let marks_empty = loss
        .get("marks")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    let links = loss.get("links").and_then(Value::as_u64).unwrap_or(0);
    let images_empty = loss
        .get("images")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    marks_empty && links == 0 && images_empty
}

/// The plain-text loss of `editor.format.html()`, filtered by its shown image ids.
pub fn loss_info(html: &str, shown_ids_json: &str, state_json: &str) -> String {
    to_json(loss_details(html, shown_ids_json, state_json))
}

/// The decision of "Write in <editor>": JSON `{ action, sessions?, loss? }`.
///
/// `problem` is the localized sentence for a failed check.
#[allow(clippy::too_many_arguments)]
pub fn request_plan(
    sessions_json: &str,
    state_json: &str,
    on: bool,
    check_json: &str,
    name: &str,
    subject: &str,
    plain_text: bool,
    editor_html: &str,
    shown_ids_json: &str,
    problem: &str,
) -> String {
    if !on {
        return json!({ "action": "none" }).to_string();
    }
    let state = parse_value(state_json);
    if state.is_null() {
        return json!({ "action": "none" }).to_string();
    }
    let Some(key) = draft_key(&state) else {
        return json!({ "action": "none" }).to_string();
    };
    let mut sessions = parse_object(sessions_json);
    if let Some(session) = sessions.get(&key).filter(|session| js_truthy(session)) {
        if status_of(session) != Some(STATUS_NOT_STARTED) {
            return json!({ "action": "none" }).to_string();
        }
    }
    let check = parse_value(check_json);
    if check.get("ok") == Some(&Value::Bool(false)) {
        sessions.insert(
            key,
            json!({
                "status": STATUS_NOT_STARTED,
                "before": "",
                "name": name,
                "subject": subject,
                "problem": problem,
            }),
        );
        return to_json(json!({
            "action": "notStarted",
            "sessions": sessions,
        }));
    }
    if !plain_text {
        let loss = loss_details(editor_html, shown_ids_json, state_json);
        if !loss_is_empty(&loss) {
            return to_json(json!({ "action": "askPlain", "loss": loss }));
        }
        return json!({ "action": "setPlain" }).to_string();
    }
    json!({ "action": "start" }).to_string()
}

/// The writing session for `start(host)`: JSON `{ open, draftId?, text?, sessions? }`.
pub fn start_plan(
    sessions_json: &str,
    state_json: &str,
    text: &str,
    name: &str,
    subject: &str,
) -> String {
    let state = parse_value(state_json);
    if state.is_null() {
        return json!({ "open": false }).to_string();
    }
    let Some(key) = draft_key(&state) else {
        return json!({ "open": false }).to_string();
    };
    let mut sessions = parse_object(sessions_json);
    sessions.insert(
        key.clone(),
        json!({
            "status": STATUS_WRITING,
            "before": text,
            "name": name,
            "subject": subject,
            "problem": "",
        }),
    );
    to_json(json!({
        "open": true,
        "draftId": key,
        "text": text,
        "sessions": sessions,
    }))
}

/// The structured problem of `detail` for a session: JSON `{ kind, ... }`.
pub fn problem_detail(session_json: &str, detail_json: &str) -> String {
    let session = parse_value(session_json);
    let detail = parse_value(detail_json);
    let kind = detail
        .get("problem")
        .and_then(Value::as_str)
        .unwrap_or("");
    let name = field_str(&session, "name");
    let subject = field_str(&session, "subject");
    let decision = match kind {
        "notFound" => {
            let program = match detail.get("program") {
                Some(Value::String(text)) => text.clone(),
                Some(other) if !other.is_null() => js_string(other),
                _ => String::new(),
            };
            json!({ "kind": "notFound", "program": program })
        }
        "noWait" => json!({ "kind": "noWait", "subject": subject }),
        "noTerminal" => json!({ "kind": "noTerminal", "subject": subject }),
        "empty" => json!({ "kind": "empty" }),
        "unreadable" => json!({ "kind": "unreadable" }),
        _ => json!({ "kind": "general", "name": name }),
    };
    to_json(decision)
}

/// The sessions left after a composer stops holding a draft: JSON
/// `{ stop: [draftId], changed, sessions }`.
pub fn sweep_plan(sessions_json: &str, live_draft_ids_json: &str) -> String {
    let sessions = parse_object(sessions_json);
    let live = match parse_value(live_draft_ids_json) {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    let mut remaining = Map::new();
    let mut stop = Vec::new();
    let mut changed = false;
    for (id, session) in &sessions {
        let is_live = live.iter().any(|value| match value {
            Value::String(text) => text == id,
            _ => false,
        });
        if is_live {
            remaining.insert(id.clone(), session.clone());
            continue;
        }
        changed = true;
        if status_of(session) != Some(STATUS_NOT_STARTED) {
            stop.push(Value::String(id.clone()));
        }
    }
    to_json(json!({
        "stop": stop,
        "changed": changed,
        "sessions": remaining,
    }))
}

/// Whether a save fills the composer: its draft has a session and its text differs.
pub fn saved_load(sessions_json: &str, draft_id: &str, current_text: &str, text: &str) -> bool {
    if draft_id.is_empty() {
        return false;
    }
    let sessions = parse_object(sessions_json);
    let has_session = sessions
        .get(draft_id)
        .is_some_and(|session| js_truthy(session));
    has_session && current_text != text
}

/// Marks a session as handed off: JSON `{ changed, sessions? }`.
pub fn handed_off_plan(sessions_json: &str, draft_id: &str) -> String {
    if draft_id.is_empty() {
        return json!({ "changed": false }).to_string();
    }
    let mut sessions = parse_object(sessions_json);
    let Some(session) = sessions
        .get(draft_id)
        .filter(|session| js_truthy(session))
        .cloned()
    else {
        return json!({ "changed": false }).to_string();
    };
    let mut next = session.as_object().cloned().unwrap_or_default();
    next.insert("status".into(), json!(STATUS_HANDED_OFF));
    sessions.insert(draft_id.to_owned(), Value::Object(next));
    to_json(json!({ "changed": true, "sessions": sessions }))
}

/// The end of a session: JSON `{ action, sessions?, before?, subject? }`.
///
/// `problem` is the localized sentence for an editor that did not start.
pub fn ended_plan(
    sessions_json: &str,
    draft_id: &str,
    outcome: &str,
    host_present: bool,
    problem: &str,
) -> String {
    if draft_id.is_empty() {
        return json!({ "action": "missing" }).to_string();
    }
    let mut sessions = parse_object(sessions_json);
    let Some(session) = sessions
        .get(draft_id)
        .filter(|session| js_truthy(session))
        .cloned()
    else {
        return json!({ "action": "missing" }).to_string();
    };
    if outcome == "notStarted" {
        let mut next = session.as_object().cloned().unwrap_or_default();
        next.insert("status".into(), json!(STATUS_NOT_STARTED));
        next.insert("problem".into(), json!(problem));
        sessions.insert(draft_id.to_owned(), Value::Object(next));
        return to_json(json!({
            "action": "notStarted",
            "sessions": sessions,
        }));
    }
    sessions.remove(draft_id);
    let action = if !host_present {
        "none"
    } else {
        match outcome {
            "done" => "done",
            "failed" => "failed",
            "tooLarge" => "tooLarge",
            _ => "none",
        }
    };
    let mut plan = Map::new();
    plan.insert("action".into(), json!(action));
    plan.insert("sessions".into(), Value::Object(sessions));
    if action == "failed" {
        plan.insert("before".into(), json!(field_str(&session, "before")));
        plan.insert("subject".into(), json!(field_str(&session, "subject")));
    }
    to_json(Value::Object(plan))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(draft_id: &str) -> String {
        json!({ "draftId": draft_id }).to_string()
    }

    fn session(status: &str, before: &str, name: &str, subject: &str, problem: &str) -> Value {
        json!({
            "status": status,
            "before": before,
            "name": name,
            "subject": subject,
            "problem": problem,
        })
    }

    #[test]
    fn session_of_requires_a_truthy_id_and_null_defaults() {
        let sessions = json!({
            "one": session(STATUS_WRITING, "a", "sh", "Sh", ""),
            "empty": Value::Null,
        })
        .to_string();
        assert_eq!(
            parse_value(&session_of(&sessions, "one")),
            session(STATUS_WRITING, "a", "sh", "Sh", "")
        );
        assert_eq!(parse_value(&session_of(&sessions, "")), Value::Null);
        assert_eq!(parse_value(&session_of(&sessions, "missing")), Value::Null);
        assert_eq!(parse_value(&session_of(&sessions, "empty")), Value::Null);
    }

    #[test]
    fn set_session_copies_and_removes() {
        let sessions = json!({ "one": session(STATUS_WRITING, "a", "sh", "Sh", "") }).to_string();
        let added = set_session(
            &sessions,
            "two",
            &session(STATUS_NOT_STARTED, "", "sh", "Sh", "why").to_string(),
        );
        let value = parse_value(&added);
        assert_eq!(value["one"], session(STATUS_WRITING, "a", "sh", "Sh", ""));
        assert_eq!(value["two"], session(STATUS_NOT_STARTED, "", "sh", "Sh", "why"));
        let removed = set_session(&added, "one", "null");
        let value = parse_value(&removed);
        assert!(value.get("one").is_none());
        assert!(value.get("two").is_some());
        // A falsy session deletes, as in QML.
        let cleared = set_session(&removed, "two", "false");
        assert_eq!(parse_value(&cleared), json!({}));
    }

    #[test]
    fn locked_is_true_only_for_a_running_session() {
        let sessions = json!({
            "writing": session(STATUS_WRITING, "a", "sh", "Sh", ""),
            "handed": session(STATUS_HANDED_OFF, "a", "sh", "Sh", ""),
            "failed": session(STATUS_NOT_STARTED, "", "sh", "Sh", "no"),
            "unknown": { "status": "other" },
        })
        .to_string();
        assert!(locked(&sessions, &state("writing")));
        assert!(locked(&sessions, &state("handed")));
        assert!(!locked(&sessions, &state("failed")));
        assert!(locked(&sessions, &state("unknown")));
        assert!(!locked(&sessions, &state("none")));
        assert!(!locked(&sessions, "null"));
        assert!(!locked(&sessions, "{}"));
    }

    #[test]
    fn send_reason_names_the_wait() {
        let sessions = json!({
            "writing": session(STATUS_WRITING, "a", "nvim", "Nvim", ""),
            "handed": session(STATUS_HANDED_OFF, "a", "nvim", "Nvim", ""),
            "failed": session(STATUS_NOT_STARTED, "", "nvim", "Nvim", "no"),
        })
        .to_string();
        assert_eq!(
            parse_value(&send_reason(&sessions, &state("writing"))),
            json!({ "kind": "quit", "name": "nvim" })
        );
        assert_eq!(
            parse_value(&send_reason(&sessions, &state("handed"))),
            json!({ "kind": "pressDone" })
        );
        assert_eq!(
            parse_value(&send_reason(&sessions, &state("failed"))),
            json!({ "kind": "none" })
        );
        assert_eq!(
            parse_value(&send_reason(&sessions, &state("missing"))),
            json!({ "kind": "none" })
        );
    }

    #[test]
    fn notice_reports_each_status() {
        let sessions = json!({
            "writing": session(STATUS_WRITING, "a", "nvim", "Nvim", ""),
            "handed": session(STATUS_HANDED_OFF, "a", "nvim", "Nvim", ""),
            "failed": session(STATUS_NOT_STARTED, "", "nvim", "Nvim", "could not start"),
        })
        .to_string();
        assert_eq!(
            parse_value(&notice(&sessions, &state("writing"))),
            json!({ "kind": "writing", "name": "nvim" })
        );
        assert_eq!(
            parse_value(&notice(&sessions, &state("handed"))),
            json!({ "kind": "handedOff", "subject": "Nvim" })
        );
        assert_eq!(
            parse_value(&notice(&sessions, &state("failed"))),
            json!({ "kind": "problem", "problem": "could not start" })
        );
        assert_eq!(
            parse_value(&notice(&sessions, &state("missing"))),
            json!({ "kind": "none" })
        );
    }

    #[test]
    fn notice_tone_icon_and_action_follow_status() {
        let sessions = json!({
            "writing": session(STATUS_WRITING, "a", "nvim", "Nvim", ""),
            "handed": session(STATUS_HANDED_OFF, "a", "nvim", "Nvim", ""),
            "failed": session(STATUS_NOT_STARTED, "", "nvim", "Nvim", "no"),
        })
        .to_string();
        assert_eq!(notice_tone(&sessions, &state("failed")), "danger");
        assert_eq!(notice_icon(&sessions, &state("failed")), "alert");
        assert_eq!(notice_action(&sessions, &state("failed")), "settings");
        assert_eq!(notice_action(&sessions, &state("handed")), "done");
        assert_eq!(notice_action(&sessions, &state("writing")), "editHere");
        assert_eq!(notice_tone(&sessions, &state("writing")), "");
        assert_eq!(notice_icon(&sessions, &state("writing")), "square-code");
        assert_eq!(notice_action(&sessions, &state("missing")), "");
        assert_eq!(notice_icon(&sessions, &state("missing")), "square-code");
    }

    #[test]
    fn act_plan_removes_the_session_and_picks_the_follow_up() {
        let sessions = json!({
            "writing": session(STATUS_WRITING, "a", "nvim", "Nvim", ""),
            "handed": session(STATUS_HANDED_OFF, "a", "nvim", "Nvim", ""),
            "failed": session(STATUS_NOT_STARTED, "", "nvim", "Nvim", "no"),
        })
        .to_string();
        let plan = parse_value(&act_plan(&sessions, &state("failed")));
        assert_eq!(plan["action"], "settings");
        assert!(plan["sessions"].get("failed").is_none());
        assert!(plan["sessions"].get("writing").is_some());

        let plan = parse_value(&act_plan(&sessions, &state("handed")));
        assert_eq!(plan["action"], "focusSend");
        assert_eq!(plan["draftId"], "handed");
        assert!(plan["sessions"].get("handed").is_none());

        let plan = parse_value(&act_plan(&sessions, &state("writing")));
        assert_eq!(plan["action"], "focusEditor");
        assert_eq!(plan["draftId"], "writing");

        assert_eq!(
            parse_value(&act_plan(&sessions, &state("missing"))),
            json!({ "action": "none" })
        );
        assert_eq!(
            parse_value(&act_plan(&sessions, "null")),
            json!({ "action": "none" })
        );
    }

    #[test]
    fn request_plan_rejects_off_missing_locked_and_failed() {
        assert_eq!(
            parse_value(&request_plan("{}", &state("d"), false, "{}", "sh", "Sh", true, "", "[]", "")),
            json!({ "action": "none" })
        );
        assert_eq!(
            parse_value(&request_plan("{}", "null", true, "{}", "sh", "Sh", true, "", "[]", "")),
            json!({ "action": "none" })
        );
        let locked_sessions =
            json!({ "d": session(STATUS_WRITING, "a", "sh", "Sh", "") }).to_string();
        assert_eq!(
            parse_value(&request_plan(&locked_sessions, &state("d"), true, "{}", "sh", "Sh", true, "", "[]", "")),
            json!({ "action": "none" })
        );
        let failed = parse_value(&request_plan(
            "{}",
            &state("d"),
            true,
            r#"{"ok":false,"problem":"notFound","program":"nope"}"#,
            "sh",
            "Sh",
            false,
            "<b>x</b>",
            "[]",
            "Mailbox could not start “nope”",
        ));
        assert_eq!(failed["action"], "notStarted");
        assert_eq!(
            failed["sessions"]["d"],
            session(STATUS_NOT_STARTED, "", "sh", "Sh", "Mailbox could not start “nope”")
        );
    }

    #[test]
    fn request_plan_asks_for_formatted_text_or_goes_plain_first() {
        let state_json = json!({
            "draftId": "d",
            "inlineFiles": [
                { "contentId": "img-1", "name": "a.png" },
                { "contentId": "orig", "name": "old.png", "original": true },
            ],
        })
        .to_string();
        let html = r#"<p><b>Hi</b> <i>there</i> <a href="https://example.com">link</a></p>"#;
        let plan = parse_value(&request_plan(
            "{}",
            &state_json,
            true,
            r#"{"ok":true,"name":"sh"}"#,
            "sh",
            "Sh",
            false,
            html,
            r#"["img-1"]"#,
            "",
        ));
        assert_eq!(plan["action"], "askPlain");
        assert_eq!(plan["loss"]["marks"], json!(["bold", "italic"]));
        assert_eq!(plan["loss"]["links"], 1);
        assert_eq!(plan["loss"]["images"], json!([{ "name": "a.png" }]));

        let plain = parse_value(&request_plan(
            "{}",
            &state_json,
            true,
            r#"{"ok":true,"name":"sh"}"#,
            "sh",
            "Sh",
            false,
            "<p>plain</p>",
            "[]",
            "",
        ));
        assert_eq!(plain, json!({ "action": "setPlain" }));

        let already_plain = parse_value(&request_plan(
            "{}",
            &state_json,
            true,
            r#"{"ok":true,"name":"sh"}"#,
            "sh",
            "Sh",
            true,
            "",
            "[]",
            "",
        ));
        assert_eq!(already_plain, json!({ "action": "start" }));
    }

    #[test]
    fn loss_info_lists_marks_links_and_visible_inline_images() {
        let state_json = json!({
            "inlineFiles": [
                { "contentId": "img-1", "name": "a.png" },
                { "contentId": "img-2", "name": "" },
                { "contentId": "orig", "name": "old.png", "original": true },
                { "contentId": "hidden", "name": "hidden.png" },
                { "contentId": "img-1", "name": "dup.png", "original": false },
            ],
        })
        .to_string();
        let html = r#"<p><b>bold</b> <u>under</u> <s>strike</s> <code>code</code> <a href="https://example.com">x</a></p>"#;
        let loss = parse_value(&loss_info(html, r#"["img-1","img-2"]"#, &state_json));
        assert_eq!(loss["marks"], json!(["bold", "underline", "strike", "code"]));
        assert_eq!(loss["links"], 1);
        assert_eq!(
            loss["images"],
            json!([{ "name": "a.png" }, { "name": "" }, { "name": "dup.png" }])
        );
        assert_eq!(
            parse_value(&loss_info("<p>plain</p>", "[]", "null")),
            json!({ "marks": [], "links": 0, "images": [] })
        );
    }

    #[test]
    fn answer_proceed_requires_all_three_parts() {
        assert!(answer_proceed(true, true, true));
        assert!(!answer_proceed(false, true, true));
        assert!(!answer_proceed(true, false, true));
        assert!(!answer_proceed(true, true, false));
    }

    #[test]
    fn start_plan_writes_the_running_session() {
        let sessions =
            json!({ "old": session(STATUS_WRITING, "x", "sh", "Sh", "") }).to_string();
        let plan = parse_value(&start_plan(&sessions, &state("d"), "hello", "sh", "Sh"));
        assert_eq!(plan["open"], true);
        assert_eq!(plan["draftId"], "d");
        assert_eq!(plan["text"], "hello");
        assert_eq!(
            plan["sessions"]["d"],
            session(STATUS_WRITING, "hello", "sh", "Sh", "")
        );
        assert!(plan["sessions"].get("old").is_some());
        assert_eq!(
            parse_value(&start_plan(&sessions, "null", "hello", "sh", "Sh")),
            json!({ "open": false })
        );
        assert_eq!(
            parse_value(&start_plan(&sessions, "{}", "hello", "sh", "Sh")),
            json!({ "open": false })
        );
    }

    #[test]
    fn problem_detail_maps_the_check_reasons() {
        let s = json!({ "name": "nvim", "subject": "Nvim" }).to_string();
        assert_eq!(
            parse_value(&problem_detail(&s, r#"{"problem":"notFound","program":"nope"}"#)),
            json!({ "kind": "notFound", "program": "nope" })
        );
        assert_eq!(
            parse_value(&problem_detail(&s, r#"{"problem":"noWait"}"#)),
            json!({ "kind": "noWait", "subject": "Nvim" })
        );
        assert_eq!(
            parse_value(&problem_detail(&s, r#"{"problem":"noTerminal"}"#)),
            json!({ "kind": "noTerminal", "subject": "Nvim" })
        );
        assert_eq!(
            parse_value(&problem_detail(&s, r#"{"problem":"empty"}"#)),
            json!({ "kind": "empty" })
        );
        assert_eq!(
            parse_value(&problem_detail(&s, r#"{"problem":"unreadable"}"#)),
            json!({ "kind": "unreadable" })
        );
        assert_eq!(
            parse_value(&problem_detail(&s, "not json")),
            json!({ "kind": "general", "name": "nvim" })
        );
        assert_eq!(
            parse_value(&problem_detail(&s, r#"{"problem":"other"}"#)),
            json!({ "kind": "general", "name": "nvim" })
        );
    }

    #[test]
    fn sweep_plan_stops_and_removes_only_missing_drafts() {
        let sessions = json!({
            "live": session(STATUS_WRITING, "a", "sh", "Sh", ""),
            "failed": session(STATUS_NOT_STARTED, "", "sh", "Sh", "no"),
            "writing": session(STATUS_WRITING, "a", "sh", "Sh", ""),
            "handed": session(STATUS_HANDED_OFF, "a", "sh", "Sh", ""),
        })
        .to_string();
        let plan = parse_value(&sweep_plan(&sessions, r#"["live","failed"]"#));
        assert_eq!(plan["changed"], true);
        assert_eq!(plan["stop"], json!(["writing", "handed"]));
        assert!(plan["sessions"].get("live").is_some());
        assert!(plan["sessions"].get("failed").is_some());
        assert!(plan["sessions"].get("writing").is_none());
        assert!(plan["sessions"].get("handed").is_none());

        let clean = parse_value(&sweep_plan(&sessions, r#"["live","failed","writing","handed"]"#));
        assert_eq!(clean["changed"], false);
        assert_eq!(clean["stop"], json!([]));
        assert_eq!(clean["sessions"].as_object().map_or(0, |m| m.len()), 4);

        let numerical = parse_value(&sweep_plan(&sessions, r#"[1]"#));
        assert_eq!(numerical["changed"], true);
        assert_eq!(numerical["stop"], json!(["live", "writing", "handed"]));
    }

    #[test]
    fn saved_load_needs_a_session_and_new_text() {
        let sessions =
            json!({ "d": session(STATUS_WRITING, "a", "sh", "Sh", ""), "zero": false }).to_string();
        assert!(saved_load(&sessions, "d", "old", "new"));
        assert!(!saved_load(&sessions, "d", "same", "same"));
        assert!(!saved_load(&sessions, "missing", "old", "new"));
        assert!(!saved_load(&sessions, "zero", "old", "new"));
        assert!(!saved_load(&sessions, "", "old", "new"));
    }

    #[test]
    fn handed_off_plan_keeps_the_other_fields() {
        let sessions =
            json!({ "d": session(STATUS_WRITING, "before", "sh", "Sh", "note") }).to_string();
        let plan = parse_value(&handed_off_plan(&sessions, "d"));
        assert_eq!(plan["changed"], true);
        assert_eq!(
            plan["sessions"]["d"],
            session(STATUS_HANDED_OFF, "before", "sh", "Sh", "note")
        );
        assert_eq!(
            parse_value(&handed_off_plan(&sessions, "missing")),
            json!({ "changed": false })
        );
        assert_eq!(
            parse_value(&handed_off_plan(&sessions, "")),
            json!({ "changed": false })
        );
    }

    #[test]
    fn ended_plan_handles_each_outcome_and_missing_host() {
        let sessions = json!({
            "d": session(STATUS_WRITING, "before text", "sh", "Sh", ""),
            "failed": session(STATUS_NOT_STARTED, "", "sh", "Sh", "old"),
        })
        .to_string();

        let plan = parse_value(&ended_plan(&sessions, "d", "notStarted", false, "new problem"));
        assert_eq!(plan["action"], "notStarted");
        assert_eq!(
            plan["sessions"]["d"],
            session(STATUS_NOT_STARTED, "before text", "sh", "Sh", "new problem")
        );
        assert!(plan["sessions"].get("failed").is_some());

        let plan = parse_value(&ended_plan(&sessions, "d", "done", true, ""));
        assert_eq!(plan["action"], "done");
        assert!(plan["sessions"].get("d").is_none());

        let plan = parse_value(&ended_plan(&sessions, "d", "failed", true, ""));
        assert_eq!(plan["action"], "failed");
        assert_eq!(plan["before"], "before text");
        assert_eq!(plan["subject"], "Sh");
        assert!(plan["sessions"].get("d").is_none());

        let plan = parse_value(&ended_plan(&sessions, "d", "failed", false, ""));
        assert_eq!(plan["action"], "none");
        assert!(plan["sessions"].get("d").is_none());

        let plan = parse_value(&ended_plan(&sessions, "d", "tooLarge", true, ""));
        assert_eq!(plan["action"], "tooLarge");

        let plan = parse_value(&ended_plan(&sessions, "d", "other", true, ""));
        assert_eq!(plan["action"], "none");
        assert!(plan["sessions"].get("d").is_none());

        assert_eq!(
            parse_value(&ended_plan(&sessions, "missing", "done", true, "")),
            json!({ "action": "missing" })
        );
        assert_eq!(
            parse_value(&ended_plan(&sessions, "", "done", true, "")),
            json!({ "action": "missing" })
        );
    }
}
