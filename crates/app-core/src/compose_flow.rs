//! Toolkit-free state and rules for `ComposeFlow.qml`: the composition, reply, forward,
//! draft and send decisions of the compose flow.
//!
//! QML keeps the window and popup objects, editor calls, timers, animations, signals and the
//! localized text (`qsTr`). This module owns the sender and recipient rules, mailto parsing,
//! signatures, snippets, mode switches, file status, send request assembly, draft selectors and
//! the action plans that decide what the flow does with its host objects.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::compose::checks::is_external;
use crate::compose::Recipient;

// ---------------------------------------------------------------------------
// JSON helpers that keep the JavaScript semantics the QML had.
// ---------------------------------------------------------------------------

pub fn parse_value(json: &str) -> Value {
    serde_json::from_str(json).unwrap_or(Value::Null)
}

fn to_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

fn parse_array(json: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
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

fn number_value(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 {
        Value::from(value as i64)
    } else {
        Value::from(value)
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

fn field_i64(value: &Value, key: &str, default: i64) -> i64 {
    value
        .get(key)
        .and_then(Value::as_f64)
        .map(|number| number as i64)
        .unwrap_or(default)
}

fn field_str(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn string_field_or_empty(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        _ => String::new(),
    }
}

fn field_array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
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

fn is_number_eq(value: Option<&Value>, number: f64) -> bool {
    value
        .and_then(Value::as_f64)
        .is_some_and(|value| value == number)
}

fn set_field(map: &mut Map<String, Value>, key: &str, value: Value) {
    map.insert(key.to_owned(), value);
}

fn clone_object(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn object_value(map: Map<String, Value>) -> Value {
    Value::Object(map)
}

// ---------------------------------------------------------------------------
// Percent decoding and names.
// ---------------------------------------------------------------------------

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// `decodeURIComponent(part)`, without throwing: a malformed escape returns `None`.
fn decode_uri_component(part: &str) -> Option<String> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            if at + 2 >= bytes.len() {
                return None;
            }
            let high = hex_value(bytes[at + 1])?;
            let low = hex_value(bytes[at + 2])?;
            out.push((high << 4) | low);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn decode_or_raw(part: &str) -> String {
    decode_uri_component(part).unwrap_or_else(|| part.to_owned())
}

/// The parts of a `mailto:` link (RFC 6068), as `ComposeFlow.mailtoFields`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MailtoFields {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
}

pub fn mailto_fields(link: &str) -> MailtoFields {
    let text = if link.len() >= 7 && link.as_bytes()[..7].eq_ignore_ascii_case(b"mailto:") {
        &link[7..]
    } else {
        link
    };
    let query = text.find('?');
    let address = query.map_or(text, |at| &text[..at]);
    let mut to = vec![decode_or_raw(address)];
    let mut cc = Vec::new();
    let mut bcc = Vec::new();
    let mut subject = Vec::new();
    let mut body = Vec::new();
    if let Some(at) = query {
        for pair in text[at + 1..].split('&') {
            let equals = pair.find('=');
            let raw_name = equals.map_or(pair, |eq| &pair[..eq]);
            let name = decode_or_raw(raw_name).to_lowercase();
            let value = equals.map_or(String::new(), |eq| decode_or_raw(&pair[eq + 1..]));
            match name.as_str() {
                "to" => to.push(value),
                "cc" => cc.push(value),
                "bcc" => bcc.push(value),
                "subject" => subject.push(value),
                "body" => body.push(value),
                _ => {}
            }
        }
    }
    let list = |values: &[String]| -> String {
        values
            .iter()
            .filter(|value| !value.trim().is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    };
    let subject = subject.first().cloned().unwrap_or_default();
    let body = body
        .first()
        .cloned()
        .unwrap_or_default()
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    MailtoFields {
        to: list(&to),
        cc: list(&cc),
        bcc: list(&bcc),
        subject,
        body,
    }
}

pub fn mailto_fields_json(link: &str) -> String {
    serde_json::to_string(&mailto_fields(link)).unwrap_or_else(|_| "null".into())
}

fn file_name_of(url: &str) -> String {
    let tail = url
        .split('/')
        .filter(|segment| !segment.is_empty())
        .last()
        .unwrap_or("");
    decode_uri_component(tail).unwrap_or_else(|| tail.to_owned())
}

pub fn file_name(url: &str) -> String {
    file_name_of(url)
}

// ---------------------------------------------------------------------------
// Senders, accounts and threads.
// ---------------------------------------------------------------------------

pub fn same_address(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

pub fn senders(accounts_json: &str) -> String {
    let accounts = parse_array(accounts_json);
    let mut all: Vec<Value> = Vec::new();
    for account in &accounts {
        let addresses = account.get("addresses").filter(|v| !v.is_null());
        let list: Vec<Value> = match addresses {
            Some(Value::Array(items)) => items.clone(),
            Some(other) => {
                if other.is_object() {
                    Vec::new()
                } else {
                    default_address(account)
                }
            }
            None => default_address(account),
        };
        for sender in list {
            let mut map = clone_object(&sender);
            if let Some(id) = account.get("id") {
                set_field(&mut map, "account", id.clone());
            } else {
                set_field(&mut map, "account", Value::Null);
            }
            if let Some(tone) = account.get("tone") {
                set_field(&mut map, "tone", tone.clone());
            } else {
                set_field(&mut map, "tone", Value::Null);
            }
            all.push(object_value(map));
        }
    }
    to_json(&Value::Array(all))
}

fn default_address(account: &Value) -> Vec<Value> {
    vec![json!({
        "address": account.get("address").cloned().unwrap_or(Value::Null),
        "name": "",
        "own": true,
        "signature": null,
    })]
}

fn sender_list(accounts_json: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(&senders(accounts_json))
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

fn sender_of_value(state: &Value, senders: &[Value]) -> Option<Value> {
    if !js_truthy(state) {
        return None;
    }
    let account = state.get("account").unwrap_or(&Value::Null);
    let mine: Vec<&Value> = senders
        .iter()
        .filter(|sender| js_strict_eq(sender.get("account").unwrap_or(&Value::Null), account))
        .collect();
    if js_truthy(state.get("from").unwrap_or(&Value::Null)) {
        let from = js_string(state.get("from").unwrap_or(&Value::Null));
        if let Some(found) = mine.iter().find(|sender| {
            same_address(
                sender.get("address").and_then(Value::as_str).unwrap_or(""),
                &from,
            )
        }) {
            return Some((*found).clone());
        }
    }
    mine.into_iter()
        .find(|sender| js_truthy(sender.get("own").unwrap_or(&Value::Null)))
        .cloned()
}

pub fn sender_of(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(state_json);
    let senders = sender_list(accounts_json);
    to_json(&sender_of_value(&state, &senders).unwrap_or(Value::Null))
}

pub fn sender_at(address: &str, accounts_json: &str) -> String {
    let senders = sender_list(accounts_json);
    let found = senders.iter().find(|sender| {
        same_address(
            sender.get("address").and_then(Value::as_str).unwrap_or(""),
            address,
        )
    });
    to_json(&found.cloned().unwrap_or(Value::Null))
}

fn account_value(id: Option<&Value>, accounts: &[Value]) -> Option<Value> {
    let id = id?;
    accounts
        .iter()
        .find(|account| js_strict_eq(account.get("id").unwrap_or(&Value::Null), id))
        .cloned()
}

pub fn account_json(id: f64, accounts_json: &str) -> String {
    let accounts = parse_array(accounts_json);
    let id = Value::from(id);
    to_json(&account_value(Some(&id), &accounts).unwrap_or(Value::Null))
}

pub fn account_at(address: &str, accounts_json: &str) -> String {
    let accounts = parse_array(accounts_json);
    let found = accounts
        .iter()
        .find(|account| account.get("address").and_then(Value::as_str) == Some(address))
        .or_else(|| accounts.first());
    to_json(&found.cloned().unwrap_or(Value::Null))
}

pub fn provider_of(id: f64, accounts_json: &str) -> String {
    let accounts = parse_array(accounts_json);
    let id = Value::from(id);
    match account_value(Some(&id), &accounts) {
        None => "Gmail".into(),
        Some(account) => {
            if field_str(&account, "signIn") == "google" {
                "Gmail".into()
            } else {
                let provider = field_str(&account, "providerName");
                if provider.is_empty() {
                    field_str(&account, "name")
                } else {
                    provider
                }
            }
        }
    }
}

pub fn with_available_sender(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(state_json);
    if !js_truthy(&state) {
        return to_json(&state);
    }
    let accounts = parse_array(accounts_json);
    let account = state.get("account");
    if is_number_eq(account, -1.0) || account_value(account, &accounts).is_some() {
        return to_json(&state);
    }
    let mut map = clone_object(&state);
    set_field(&mut map, "account", json!(-1));
    to_json(&object_value(map))
}

fn resolve_id(id: f64, records: &[Value]) -> f64 {
    if id > -2.0 {
        return id;
    }
    let outbox = (-id - 1.0) as i64;
    let record = records
        .iter()
        .find(|record| field_i64(record, "outbox", i64::MIN) == outbox);
    let Some(record) = record else {
        return id;
    };
    let copy = field_i64(record, "copyId", -1);
    let copy = if copy >= 0 {
        copy
    } else {
        field_i64(record, "seenCopy", -1)
    };
    if copy >= 0 { copy as f64 } else { id }
}

pub fn in_thread(
    id: f64,
    message: f64,
    thread_messages_json: &str,
    send_records_json: &str,
) -> bool {
    let messages = parse_array(thread_messages_json);
    if messages.is_empty() {
        return id == message && id >= 0.0;
    }
    let records = parse_array(send_records_json);
    let resolved = resolve_id(id, &records);
    messages.iter().any(|m| {
        m.as_f64()
            .is_some_and(|m| m == id || m == resolved)
    })
}

// ---------------------------------------------------------------------------
// Composition basics, signatures and snippets.
// ---------------------------------------------------------------------------

pub fn is_reply(kind: &str) -> bool {
    matches!(kind, "reply" | "replyAll" | "replyList")
}

pub fn key_of(state_json: &str) -> String {
    let state = parse_value(state_json);
    let kind = field_str(&state, "kind");
    if kind == "new" {
        let address = state.get("address").and_then(Value::as_str).unwrap_or("");
        if js_truthy(state.get("address").unwrap_or(&Value::Null)) {
            format!("new:{address}")
        } else {
            "new".into()
        }
    } else {
        let message = state.get("message").map(js_string).unwrap_or_default();
        format!(
            "{}{}",
            if is_reply(&kind) { "reply:" } else { "forward:" },
            message
        )
    }
}

pub fn typed_text(state_json: &str) -> String {
    let state = parse_value(state_json);
    let text = field_str(&state, "text");
    let suffix = state
        .get("signature")
        .and_then(|signature| signature.get("suffix"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !suffix.is_empty() && text.ends_with(suffix) {
        text[..text.len() - suffix.len()].to_owned()
    } else {
        text
    }
}

fn clone_with(state: &Value, updates: impl FnOnce(&mut Map<String, Value>)) -> Value {
    let mut map = clone_object(state);
    updates(&mut map);
    object_value(map)
}

fn recipient_email_lower(value: &Value) -> String {
    value
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase()
}

fn edited_list(state: &Value) -> Vec<String> {
    field_array(state, "editedEmails")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn recipient_array(value: &Value, key: &str) -> Vec<Value> {
    field_array(value, key).to_vec()
}

pub fn with_forwarded_files(state_json: &str) -> String {
    let state = parse_value(state_json);
    let attachments = recipient_array(&state, "attachments");
    let own: Vec<Value> = attachments
        .iter()
        .filter(|file| !js_truthy(file.get("forwarded").unwrap_or(&Value::Null)))
        .cloned()
        .collect();
    if field_str(&state, "kind") != "forward" {
        return to_json(&clone_with(&state, |map| {
            set_field(map, "attachments", Value::Array(own));
        }));
    }
    if attachments
        .iter()
        .any(|file| js_truthy(file.get("forwarded").unwrap_or(&Value::Null)))
    {
        return to_json(&state);
    }
    let files: Vec<Value> = attachments
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let mut map = clone_object(file);
            if !file.get("fileId").is_some_and(js_truthy) {
                set_field(&mut map, "fileId", Value::String(format!("stored:{index}")));
            }
            object_value(map)
        })
        .collect();
    let mut pos = files.iter().fold(
        state
            .get("nextFilePos")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64,
        |current, file| {
            let file_id = field_str(file, "fileId");
            let number = file_id
                .chars()
                .skip(7)
                .collect::<String>()
                .parse::<f64>()
                .ok()
                .map(|number| number as i64 + 1)
                .unwrap_or(0);
            current.max(number)
        },
    );
    let original_files = recipient_array(&state, "originalFiles");
    let forwarded: Vec<Value> = original_files
        .iter()
        .filter(|file| !js_truthy(file.get("contentId").unwrap_or(&Value::Null)))
        .map(|file| {
            let mut map = Map::new();
            set_field(&mut map, "fileId", Value::String(format!("stored:{pos}")));
            pos += 1;
            set_field(map_ref(&mut map), "name", file.get("name").cloned().unwrap_or(Value::Null));
            set_field(map_ref(&mut map), "mimeType", file.get("mimeType").cloned().unwrap_or(Value::Null));
            set_field(map_ref(&mut map), "size", file.get("size").cloned().unwrap_or(Value::Null));
            if let Some(source) = file.get("sourceUrl") {
                set_field(map_ref(&mut map), "sourceUrl", source.clone());
            }
            set_field(map_ref(&mut map), "state", Value::String("ready".into()));
            set_field(map_ref(&mut map), "forwarded", Value::Bool(true));
            object_value(map)
        })
        .collect();
    let mut combined = files;
    combined.extend(forwarded);
    to_json(&clone_with(&state, |map| {
        set_field(map, "attachments", Value::Array(combined));
        set_field(map, "nextFilePos", Value::from(pos));
    }))
}

// Kept simple: the closure needs two mutable borrows otherwise.
fn map_ref(map: &mut Map<String, Value>) -> &mut Map<String, Value> {
    map
}

pub fn mode_subject(state_json: &str, kind: &str) -> String {
    let state = parse_value(state_json);
    let Some(subjects) = state.get("subjects").filter(|value| js_truthy(value)) else {
        return field_str(&state, "subject");
    };
    let forward = kind == "forward";
    let from = if field_str(&state, "kind") == "forward" {
        subjects.get("forward").cloned().unwrap_or(Value::Null)
    } else {
        subjects.get("reply").cloned().unwrap_or(Value::Null)
    };
    let to = if forward {
        subjects.get("forward").cloned().unwrap_or(Value::Null)
    } else {
        subjects.get("reply").cloned().unwrap_or(Value::Null)
    };
    let from_text = js_string(&from);
    let to_text = js_string(&to);
    let subject = field_str(&state, "subject");
    if js_string(&from) == js_string(&to) || subject.trim() == from_text.trim() {
        return to_text;
    }
    let bare = strip_subject_prefix(subject.trim());
    let prefix = if forward { "Fwd: " } else { "Re: " };
    format!("{prefix}{bare}").trim().to_owned()
}

fn strip_subject_prefix(subject: &str) -> String {
    let lower = subject.to_ascii_lowercase();
    for prefix in ["fwd", "fw", "re", "aw", "wg", "sv", "vs", "tr", "antw"] {
        if lower.starts_with(prefix) {
            let mut rest = &subject[prefix.len()..];
            let trimmed = rest.trim_start();
            if let Some(after_colon) = trimmed.strip_prefix(':') {
                rest = after_colon.trim_start();
                return rest.to_owned();
            }
        }
    }
    subject.to_owned()
}

pub fn with_reply_mode(state_json: &str, kind: &str) -> String {
    let state = parse_value(state_json);
    if kind == "new" || field_str(&state, "kind") == "new" || field_str(&state, "kind") == kind {
        return to_json(&state);
    }
    let edited = edited_list(&state);
    let automatic_source: Vec<Value> = if kind == "forward" {
        Vec::new()
    } else {
        state
            .get("replies")
            .and_then(|replies| replies.get(kind))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let automatic: Vec<Value> = automatic_source
        .into_iter()
        .filter(|recipient| !edited.contains(&recipient_email_lower(recipient)))
        .collect();
    let manual: Vec<Value> = recipient_array(&state, "recipients")
        .into_iter()
        .filter(|recipient| edited.contains(&recipient_email_lower(recipient)))
        .collect();
    let loading = match state.get("loading").and_then(Value::as_str) {
        Some("failed") | Some("gone") => Value::String("body".into()),
        Some(_) => state.get("loading").cloned().unwrap_or(Value::Null),
        None => Value::Null,
    };
    let subject = mode_subject(state_json, kind);
    let next = clone_with(&state, |map| {
        set_field(map, "kind", Value::String(kind.to_owned()));
        let mut recipients = automatic;
        recipients.extend(manual);
        set_field(map, "recipients", Value::Array(recipients));
        set_field(map, "subject", Value::String(subject));
        if !loading.is_null() {
            set_field(map, "loading", loading);
        } else if state.get("loading").is_some() {
            set_field(map, "loading", Value::Null);
        }
        set_field(map, "originalError", Value::String(String::new()));
    });
    with_forwarded_files(&to_json(&next))
}

pub fn empty_state(state_json: &str) -> bool {
    let state = parse_value(state_json);
    let pending = state
        .get("pendingInputs")
        .and_then(Value::as_object)
        .map(|map| map.values().any(|value| {
            value
                .as_str()
                .is_some_and(|text| !text.trim().is_empty())
        }))
        .unwrap_or(false);
    if pending {
        return false;
    }
    if recipient_array(&state, "attachments")
        .iter()
        .any(|file| !js_truthy(file.get("forwarded").unwrap_or(&Value::Null)))
    {
        return false;
    }
    if !typed_text(state_json).trim().is_empty() {
        return false;
    }
    let kind = field_str(&state, "kind");
    if is_reply(&kind) {
        for mode in ["reply", "replyAll", "replyList"] {
            let with_mode = parse_value(&with_reply_mode(state_json, mode));
            let recipients = recipient_array(&with_mode, "recipients");
            let defaults = state
                .get("replies")
                .and_then(|replies| replies.get(mode))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if recipients.len() != defaults.len() {
                return false;
            }
            let all_match = recipients.iter().all(|recipient| {
                defaults.iter().any(|default| {
                    default.get("field") == recipient.get("field")
                        && recipient_email_lower(default) == recipient_email_lower(recipient)
                })
            });
            if !all_match {
                return false;
            }
        }
        return true;
    }
    recipient_array(&state, "recipients").is_empty()
        && (kind == "forward" || field_str(&state, "subject").trim().is_empty())
}

pub fn signature_for(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(state_json);
    let senders = sender_list(accounts_json);
    let sender = sender_of_value(&state, &senders);
    let Some(sender) = sender else {
        return "null".into();
    };
    let sig = sender.get("signature").filter(|sig| js_truthy(sig));
    let Some(sig) = sig else {
        return "null".into();
    };
    let kind = field_str(&state, "kind");
    let allowed = if kind == "new" {
        js_truthy(sig.get("forNew").unwrap_or(&Value::Null))
    } else {
        js_truthy(sig.get("forReplies").unwrap_or(&Value::Null))
    };
    if !allowed {
        return "null".into();
    }
    let below = kind != "new" && !js_truthy(sig.get("aboveQuote").unwrap_or(&Value::Null));
    to_json(&json!({
        "address": sender.get("address").cloned().unwrap_or(Value::Null),
        "stored": sig.get("stored").cloned().unwrap_or(Value::Null),
        "below": below,
        "block": true,
    }))
}

pub fn with_signature(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(state_json);
    if state.get("signature").is_some() {
        return to_json(&state);
    }
    let signature = parse_value(&signature_for(state_json, accounts_json));
    to_json(&clone_with(&state, |map| {
        set_field(map, "signature", signature);
    }))
}

/// The plan for changing From: which action the editor must take and the next state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SignatureSwapPlan {
    /// `keep`, `lock`, `remove` or `replace`.
    pub action: String,
    pub state: Value,
    pub suffix_length: usize,
}

pub fn signature_swap_plan(
    state_json: &str,
    editor_text: &str,
    accounts_json: &str,
) -> String {
    let next = parse_value(state_json);
    if js_truthy(next.get("signatureOff").unwrap_or(&Value::Null)) {
        return to_json(&serde_json::to_value(SignatureSwapPlan {
            action: "keep".into(),
            state: next,
            suffix_length: 0,
        }).unwrap_or(Value::Null));
    }
    let old = next.get("signature").cloned().filter(js_truthy);
    if let Some(old) = old
        && !js_truthy(old.get("block").unwrap_or(&Value::Null))
        && old.get("suffix").is_some_and(js_truthy)
    {
        let suffix = field_str(&old, "suffix");
        if !editor_text.ends_with(&suffix) {
            let locked = clone_with(&next, |map| {
                set_field(map, "signature", Value::Null);
                set_field(map, "signatureOff", Value::Bool(true));
            });
            return to_json(&serde_json::to_value(SignatureSwapPlan {
                action: "lock".into(),
                state: locked,
                suffix_length: 0,
            }).unwrap_or(Value::Null));
        }
        let signature = parse_value(&signature_for(state_json, accounts_json));
        let state = clone_with(&next, |map| {
            set_field(map, "signature", signature);
        });
        return to_json(&serde_json::to_value(SignatureSwapPlan {
            action: "remove".into(),
            state,
            suffix_length: suffix.encode_utf16().count(),
        }).unwrap_or(Value::Null));
    }
    let signature = parse_value(&signature_for(state_json, accounts_json));
    let state = clone_with(&next, |map| {
        set_field(map, "signature", signature);
    });
    to_json(&serde_json::to_value(SignatureSwapPlan {
        action: "replace".into(),
        state,
        suffix_length: 0,
    }).unwrap_or(Value::Null))
}

pub fn signature_use(state_json: &str) -> String {
    let state = parse_value(state_json);
    let sig = state.get("signature").filter(|sig| js_truthy(sig));
    if sig.is_none() || js_truthy(state.get("signatureOff").unwrap_or(&Value::Null)) {
        return "null".into();
    }
    let sig = sig.unwrap();
    if js_truthy(sig.get("block").unwrap_or(&Value::Null)) {
        return to_json(&json!({
            "stored": sig.get("stored").cloned().unwrap_or(Value::Null),
            "below": js_truthy(sig.get("below").unwrap_or(&Value::Null)),
        }));
    }
    to_json(&json!({
        "html": field_str(sig, "html"),
        "below": js_truthy(sig.get("below").unwrap_or(&Value::Null)),
    }))
}

pub fn block_of(state_json: &str) -> String {
    let state = parse_value(state_json);
    let sig = state.get("signature").filter(|sig| js_truthy(sig));
    match sig {
        Some(sig)
            if js_truthy(sig.get("block").unwrap_or(&Value::Null))
                && !js_truthy(state.get("signatureOff").unwrap_or(&Value::Null)) =>
        {
            to_json(sig)
        }
        _ => "null".into(),
    }
}

pub fn signature_refresh(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(state_json);
    let Some(sig) = state.get("signature").filter(|sig| js_truthy(sig)) else {
        return "null".into();
    };
    if !js_truthy(sig.get("block").unwrap_or(&Value::Null))
        || js_truthy(state.get("signatureOff").unwrap_or(&Value::Null))
    {
        return "null".into();
    }
    let senders = sender_list(accounts_json);
    let Some(sender) = sender_of_value(&state, &senders) else {
        return "null".into();
    };
    let Some(sender_sig) = sender.get("signature").filter(|sig| js_truthy(sig)) else {
        return "null".into();
    };
    if !same_address(
        sender.get("address").and_then(Value::as_str).unwrap_or(""),
        sig.get("address").and_then(Value::as_str).unwrap_or(""),
    ) {
        return "null".into();
    }
    let current = sig.get("stored");
    let new = sender_sig.get("stored");
    if current == new {
        return "null".into();
    }
    let mut updated = clone_object(sig);
    set_field(&mut updated, "stored", new.cloned().unwrap_or(Value::Null));
    to_json(&clone_with(&state, |map| {
        set_field(map, "signature", object_value(updated));
    }))
}

pub fn signature_edit_target(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(state_json);
    let senders = sender_list(accounts_json);
    let Some(sender) = sender_of_value(&state, &senders) else {
        return "null".into();
    };
    let accounts = parse_array(accounts_json);
    let account = account_value(sender.get("account"), &accounts);
    let name = sender.get("name").and_then(Value::as_str).unwrap_or("");
    let name = if !name.is_empty() {
        name.to_owned()
    } else {
        account
            .as_ref()
            .map(|account| field_str(account, "name"))
            .unwrap_or_default()
    };
    to_json(&json!({
        "account": sender.get("account").cloned().unwrap_or(Value::Null),
        "tone": sender.get("tone").cloned().unwrap_or(Value::Null),
        "address": sender.get("address").cloned().unwrap_or(Value::Null),
        "name": name,
    }))
}

pub fn parse_snippets(value: &str) -> String {
    let parsed = serde_json::from_str::<Value>(value).ok();
    match parsed {
        Some(Value::Array(items)) => to_json(&Value::Array(items)),
        _ => "[]".into(),
    }
}

pub fn snippet_rows(snippets_json: &str) -> String {
    let snippets = parse_array(snippets_json);
    let rows: Vec<Value> = snippets
        .iter()
        .map(|snippet| {
            let name = snippet.get("name").and_then(Value::as_str).unwrap_or("");
            let subject = snippet.get("subject").cloned().unwrap_or(Value::Null);
            let subject_text = if js_truthy(&subject) {
                js_string(&subject)
            } else {
                let text = snippet
                    .get("text")
                    .map(|text| if text.is_null() { String::new() } else { js_string(text) })
                    .unwrap_or_default();
                text.split('\n')
                    .find(|line| !line.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_default()
            };
            json!({
                "name": name,
                "hint": subject_text.trim(),
            })
        })
        .collect();
    to_json(&Value::Array(rows))
}

pub fn snippet_values(state_json: &str, accounts_json: &str, date_text: &str) -> String {
    let state = parse_value(state_json);
    let recipients = recipient_array(&state, "recipients");
    let to = recipients
        .iter()
        .find(|recipient| recipient.get("field").and_then(Value::as_str) == Some("to"));
    let to_name = to
        .and_then(|recipient| recipient.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let name = if !to_name.is_empty() && !to_name.contains('@') {
        to_name.trim().to_owned()
    } else {
        String::new()
    };
    let first_name = name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_owned();
    let email = to
        .and_then(|recipient| recipient.get("email"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let senders = sender_list(accounts_json);
    let my_name = sender_of_value(&state, &senders)
        .and_then(|sender| sender.get("name").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    to_json(&json!({
        "first_name": first_name,
        "name": name,
        "email": email,
        "my_name": my_name,
        "date": date_text,
    }))
}

// ---------------------------------------------------------------------------
// Mode switches, moves and recipient edits.
// ---------------------------------------------------------------------------

pub fn moved_state(state_json: &str, start_json: &str) -> String {
    let state = parse_value(state_json);
    let start = parse_value(start_json);
    let edited = edited_list(&state);
    let kind = field_str(&state, "kind");
    let automatic_source: Vec<Value> = if kind == "forward" {
        Vec::new()
    } else if kind == "replyAll" {
        recipient_array(&start, "replyAll")
    } else if kind == "replyList" && !recipient_array(&start, "replyList").is_empty() {
        recipient_array(&start, "replyList")
    } else {
        recipient_array(&start, "reply")
    };
    let automatic: Vec<Value> = automatic_source
        .into_iter()
        .filter(|recipient| !edited.contains(&recipient_email_lower(recipient)))
        .collect();
    let manual: Vec<Value> = recipient_array(&state, "recipients")
        .into_iter()
        .filter(|recipient| edited.contains(&recipient_email_lower(recipient)))
        .collect();
    let next_original_pos = next_original_position(state_json);
    let next = clone_with(&state, |map| {
        set_field(
            map,
            "message",
            start.get("message").cloned().unwrap_or(Value::Null),
        );
        let account = start.get("account").and_then(Value::as_f64).unwrap_or(-1.0);
        if account >= 0.0 {
            set_field(map, "account", number_value(account));
        }
        set_field(
            map,
            "replies",
            json!({
                "reply": start.get("reply").cloned().unwrap_or(json!([])),
                "replyAll": start.get("replyAll").cloned().unwrap_or(json!([])),
                "replyList": start.get("replyList").cloned().unwrap_or(json!([])),
            }),
        );
        set_field(
            map,
            "subjects",
            json!({
                "reply": start.get("replySubject").cloned().unwrap_or(json!("")),
                "forward": start.get("forwardSubject").cloned().unwrap_or(json!("")),
            }),
        );
        set_field(
            map,
            "subject",
            if kind == "forward" {
                start.get("forwardSubject").cloned().unwrap_or(json!(""))
            } else {
                start.get("replySubject").cloned().unwrap_or(json!(""))
            },
        );
        let mut recipients = automatic;
        recipients.extend(manual);
        set_field(map, "recipients", Value::Array(recipients));
        set_field(
            map,
            "inBcc",
            start.get("inBcc").cloned().unwrap_or(Value::Bool(false)),
        );
        if let Some(loading) = start.get("loading") {
            set_field(map, "loading", loading.clone());
        } else {
            map.remove("loading");
        }
        set_field(map, "originalError", Value::String(String::new()));
        map.remove("originalFiles");
        set_field(map, "inlineFiles", json!([]));
        set_field(map, "nextOriginalPos", Value::from(next_original_pos));
        let attachments: Vec<Value> = recipient_array(&state, "attachments")
            .into_iter()
            .filter(|file| !js_truthy(file.get("forwarded").unwrap_or(&Value::Null)))
            .collect();
        set_field(map, "attachments", Value::Array(attachments));
    });
    to_json(&next)
}

pub fn move_reply_undo_state(now_json: &str, from_json: &str) -> String {
    let now = parse_value(now_json);
    let from = parse_value(from_json);
    let mut files: Vec<Value> = recipient_array(&from, "attachments")
        .into_iter()
        .filter(|file| js_truthy(file.get("forwarded").unwrap_or(&Value::Null)))
        .collect();
    files.extend(
        recipient_array(&now, "attachments")
            .into_iter()
            .filter(|file| !js_truthy(file.get("forwarded").unwrap_or(&Value::Null))),
    );
    let mut images: Vec<Value> = recipient_array(&from, "inlineFiles")
        .into_iter()
        .filter(|file| js_truthy(file.get("original").unwrap_or(&Value::Null)))
        .collect();
    images.extend(
        recipient_array(&now, "inlineFiles")
            .into_iter()
            .filter(|file| !js_truthy(file.get("original").unwrap_or(&Value::Null))),
    );
    let next_original_pos = next_original_position(now_json);
    let state = clone_with(&now, |map| {
        for key in [
            "message",
            "kind",
            "recipients",
            "editedEmails",
            "replies",
            "subjects",
            "subject",
            "account",
            "loading",
            "originalError",
            "originalFiles",
        ] {
            if let Some(value) = from.get(key) {
                set_field(map, key, value.clone());
            } else {
                map.remove(key);
            }
        }
        set_field(map, "attachments", Value::Array(files));
        set_field(map, "inlineFiles", Value::Array(images));
        set_field(map, "nextOriginalPos", Value::from(next_original_pos));
    });
    to_json(&state)
}

pub fn edit_recipients(
    state_json: &str,
    entries_json: &str,
    field: &str,
    remove_index: i32,
) -> String {
    let state = parse_value(state_json);
    if !state.is_object() {
        return to_json(&state);
    }
    let mut recipients = recipient_array(&state, "recipients");
    let mut edited: Vec<String> = edited_list(&state);
    if remove_index >= 0 && (remove_index as usize) < recipients.len() {
        let index = remove_index as usize;
        let email = recipient_email_lower(&recipients[index]);
        if !edited.contains(&email) {
            edited.push(email);
        }
        recipients.remove(index);
    }
    let entries = parse_array(entries_json);
    for entry in entries {
        let key = recipient_email_lower(&entry);
        if !edited.contains(&key) {
            edited.push(key.clone());
        }
        let mut map = clone_object(&entry);
        set_field(&mut map, "field", Value::String(field.to_owned()));
        let recipient = object_value(map);
        let existing = recipients
            .iter()
            .position(|current| recipient_email_lower(current) == key);
        match existing {
            Some(index) => recipients[index] = recipient,
            None => recipients.push(recipient),
        }
    }
    to_json(&clone_with(&state, |map| {
        set_field(map, "recipients", Value::Array(recipients));
        set_field(
            map,
            "editedEmails",
            Value::Array(edited.into_iter().map(Value::String).collect()),
        );
    }))
}

pub fn external_of(state_json: &str, internal_domains_json: &str) -> String {
    let state = parse_value(state_json);
    let domains: Vec<String> =
        serde_json::from_str::<Vec<String>>(internal_domains_json).unwrap_or_default();
    if !js_truthy(&state) || domains.is_empty() {
        return "[]".into();
    }
    let out: Vec<Value> = recipient_array(&state, "recipients")
        .iter()
        .filter(|recipient| {
            is_external(
                recipient.get("email").and_then(Value::as_str).unwrap_or(""),
                &domains,
            )
        })
        .map(|recipient| Value::String(recipient_email_lower(recipient)))
        .collect();
    to_json(&Value::Array(out))
}

// ---------------------------------------------------------------------------
// Quotes, originals, inline images and files.
// ---------------------------------------------------------------------------

pub fn quote_kind(kind: &str) -> &'static str {
    if is_reply(kind) { "reply" } else { "forward" }
}

pub fn can_unfold(state_json: &str) -> bool {
    let state = parse_value(state_json);
    js_truthy(&state)
        && field_str(&state, "kind") != "new"
        && !is_number_eq(state.get("message"), -1.0)
        && !js_truthy(state.get("quoteInText").unwrap_or(&Value::Null))
}

pub fn needs_original(state_json: &str) -> bool {
    let state = parse_value(state_json);
    if !js_truthy(&state) {
        return false;
    }
    let kind = field_str(&state, "kind");
    if kind == "new" || is_number_eq(state.get("message"), -1.0) {
        return false;
    }
    if field_str(&state, "loading") == "nothing" {
        return false;
    }
    if js_truthy(state.get("originalFiles").unwrap_or(&Value::Null)) {
        return false;
    }
    if kind == "forward" {
        return true;
    }
    matches!(
        state.get("loading").and_then(Value::as_str),
        Some("body") | Some("files") | Some("failed")
    )
}

/// What `originalStatus` says for people; QML turns this into its localized text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OriginalStatus {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

fn original_status_value(state: &Value) -> OriginalStatus {
    if !needs_original(&to_json(state)) {
        return OriginalStatus { kind: "none".into(), text: None };
    }
    if field_str(state, "loading") == "body" {
        return OriginalStatus { kind: "downloading".into(), text: None };
    }
    if field_str(state, "kind") != "forward" {
        return OriginalStatus { kind: "none".into(), text: None };
    }
    if let Some(error) = state.get("originalError").filter(|value| js_truthy(value)) {
        return OriginalStatus {
            kind: "error".into(),
            text: Some(js_string(error)),
        };
    }
    OriginalStatus { kind: "adding".into(), text: None }
}

pub fn original_status(state_json: &str) -> String {
    let state = parse_value(state_json);
    let status = original_status_value(&state);
    match status.kind.as_str() {
        "downloading" => "downloading".into(),
        "adding" => "adding".into(),
        "error" => format!("error:{}", status.text.unwrap_or_default()),
        _ => String::new(),
    }
}

pub fn next_original_position(state_json: &str) -> i64 {
    let state = parse_value(state_json);
    let start = state
        .get("nextOriginalPos")
        .and_then(Value::as_f64)
        .unwrap_or(1_000_000.0) as i64;
    recipient_array(&state, "inlineFiles")
        .iter()
        .filter(|file| js_truthy(file.get("original").unwrap_or(&Value::Null)))
        .fold(start, |current, file| {
            let file_id = field_str(file, "fileId");
            let number = file_id
                .chars()
                .skip(7)
                .collect::<String>()
                .parse::<f64>()
                .ok()
                .map(|number| number as i64 + 1)
                .unwrap_or(0);
            current.max(number)
        })
}

pub fn next_file_position(state_json: &str) -> i64 {
    let state = parse_value(state_json);
    let mut ids: Vec<String> = recipient_array(&state, "attachments")
        .iter()
        .enumerate()
        .map(|(index, file)| {
            if let Some(id) = file.get("fileId").filter(|value| js_truthy(value)) {
                js_string(id)
            } else {
                format!("stored:{index}")
            }
        })
        .collect();
    ids.extend(
        recipient_array(&state, "inlineFiles")
            .iter()
            .filter(|file| !js_truthy(file.get("original").unwrap_or(&Value::Null)))
            .map(|file| js_string(file.get("fileId").unwrap_or(&Value::Null))),
    );
    let start = state
        .get("nextFilePos")
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as i64;
    ids.iter().fold(start, |current, id| {
        let number = id
            .chars()
            .skip(7)
            .collect::<String>()
            .parse::<f64>()
            .ok()
            .map(|number| number as i64 + 1)
            .unwrap_or(0);
        current.max(number)
    })
}

pub fn with_inline(state_json: &str, shown_ids_json: &str, pasted_images_json: &str) -> String {
    let state = parse_value(state_json);
    let shown_ids = parse_array(shown_ids_json);
    let pasted = parse_value(pasted_images_json);
    let shown: Vec<String> = shown_ids.iter().map(js_string).collect();
    let files: Vec<Value> = recipient_array(&state, "inlineFiles")
        .into_iter()
        .filter(|file| {
            let content = field_str(file, "contentId");
            if js_truthy(file.get("original").unwrap_or(&Value::Null)) {
                !js_truthy(state.get("quoteInText").unwrap_or(&Value::Null))
                    || shown.contains(&content)
            } else {
                shown.contains(&content)
            }
        })
        .collect();
    let mut files = files;
    let mut pos = next_file_position(state_json);
    for id in shown {
        let image = pasted.get(&id).filter(|image| js_truthy(image));
        if let Some(image) = image
            && !files.iter().any(|file| field_str(file, "contentId") == id)
        {
            let mut map = Map::new();
            set_field(&mut map, "fileId", Value::String(format!("stored:{pos}")));
            pos += 1;
            set_field(&mut map, "contentId", Value::String(id));
            set_field(&mut map, "name", image.get("name").cloned().unwrap_or(Value::Null));
            set_field(
                &mut map,
                "sourceUrl",
                image.get("sourceUrl").cloned().unwrap_or(Value::Null),
            );
            set_field(&mut map, "size", Value::from(0));
            set_field(&mut map, "state", Value::String("adding".into()));
            files.push(object_value(map));
        }
    }
    to_json(&clone_with(&state, |map| {
        set_field(map, "inlineFiles", Value::Array(files));
        set_field(map, "nextFilePos", Value::from(pos));
    }))
}

pub fn inline_ids(state_json: &str) -> String {
    let state = parse_value(state_json);
    let ids: Vec<Value> = recipient_array(&state, "inlineFiles")
        .iter()
        .map(|file| json!({"contentId": file.get("contentId").cloned().unwrap_or(Value::Null)}))
        .collect();
    to_json(&Value::Array(ids))
}

pub fn has_recipient(state_json: &str, pending_inputs_json: &str) -> bool {
    let state = parse_value(state_json);
    if !recipient_array(&state, "recipients").is_empty() {
        return true;
    }
    let pending = parse_value(pending_inputs_json);
    ["to", "cc", "bcc"].iter().any(|field| {
        pending
            .get(*field)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty())
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FileStatus {
    None,
    UnreadableReason { name: String },
    Unreadable,
    Adding,
    Downloading,
    OriginalError { text: String },
    OriginalAdding,
    TooLarge { limit: i64 },
    GmailBlocked,
}

pub fn file_status(
    state_json: &str,
    account_json: &str,
    send_limit: i64,
) -> String {
    let state = parse_value(state_json);
    let account = parse_value(account_json);
    let files = recipient_array(&state, "attachments");
    let mut parts = files.clone();
    parts.extend(recipient_array(&state, "inlineFiles"));
    if let Some(unreadable) = files
        .iter()
        .find(|file| file.get("state").and_then(Value::as_str) == Some("unreadable"))
    {
        if unreadable
            .get("reason")
            .is_some_and(js_truthy)
        {
            return to_json(&serde_json::to_value(FileStatus::UnreadableReason {
                name: field_str(unreadable, "name"),
            }).unwrap_or(Value::Null));
        }
        return to_json(&serde_json::to_value(FileStatus::Unreadable).unwrap_or(Value::Null));
    }
    if parts
        .iter()
        .any(|file| file.get("state").and_then(Value::as_str) == Some("adding"))
    {
        return to_json(&serde_json::to_value(FileStatus::Adding).unwrap_or(Value::Null));
    }
    let original = original_status_value(&state);
    match original.kind.as_str() {
        "downloading" => {
            return to_json(&serde_json::to_value(FileStatus::Downloading).unwrap_or(Value::Null));
        }
        "error" => {
            return to_json(&serde_json::to_value(FileStatus::OriginalError {
                text: original.text.unwrap_or_default(),
            }).unwrap_or(Value::Null));
        }
        "adding" => {
            return to_json(&serde_json::to_value(FileStatus::OriginalAdding).unwrap_or(Value::Null));
        }
        _ => {}
    }
    if !account.is_object() || parts.is_empty() {
        return to_json(&serde_json::to_value(FileStatus::None).unwrap_or(Value::Null));
    }
    let server = field_str(&account, "server");
    let gmail = field_str(&account, "provider") == "google" || server.contains("smtp.gmail.com");
    let total: f64 = parts
        .iter()
        .map(|file| {
            let size = file
                .get("size")
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN);
            4.0 * (size / 3.0).ceil()
        })
        .sum();
    if total > send_limit as f64 * 1_000_000.0 {
        return to_json(&serde_json::to_value(FileStatus::TooLarge { limit: send_limit })
            .unwrap_or(Value::Null));
    }
    if gmail
        && files.iter().any(|file| {
            let name = field_str(file, "name").trim().to_lowercase();
            BLOCKED_EXTENSIONS.iter().any(|extension| name.ends_with(extension))
        })
    {
        return to_json(&serde_json::to_value(FileStatus::GmailBlocked).unwrap_or(Value::Null));
    }
    to_json(&serde_json::to_value(FileStatus::None).unwrap_or(Value::Null))
}

const BLOCKED_EXTENSIONS: &[&str] = &[
    ".ade", ".adp", ".apk", ".appx", ".appxbundle", ".bat", ".cab", ".chm", ".cmd", ".com",
    ".cpl", ".diagcab", ".diagcfg", ".diagpkg", ".dll", ".dmg", ".ex", ".ex_", ".exe", ".hta",
    ".img", ".ins", ".iso", ".isp", ".jar", ".jnlp", ".js", ".jse", ".lib", ".lnk", ".mde",
    ".mjs", ".msc", ".msi", ".msix", ".msixbundle", ".msp", ".mst", ".nsh", ".pif", ".ps1",
    ".scr", ".sct", ".shb", ".sys", ".vb", ".vbe", ".vbs", ".vhd", ".vxd", ".wsc", ".wsf",
    ".wsh", ".xll",
];

pub fn can_send_and_archive(state_json: &str, can_archive: bool) -> bool {
    let state = parse_value(state_json);
    js_truthy(&state)
        && is_reply(&field_str(&state, "kind"))
        && field_i64(&state, "thread", 0) > 0
        && can_archive
}

// ---------------------------------------------------------------------------
// Files added by picker, drop and paste.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddFilesPlan {
    pub changed: bool,
    pub attachments: Vec<Value>,
    pub next_file_pos: i64,
    pub duplicates: Vec<DuplicateFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFile {
    pub index: usize,
    pub name: String,
}

pub fn add_files_plan(state_json: &str, urls_json: &str) -> String {
    let state = parse_value(state_json);
    let urls = parse_array(urls_json);
    let mut files: Vec<Value> = recipient_array(&state, "attachments")
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let mut map = clone_object(file);
            if !file.get("fileId").is_some_and(js_truthy) {
                set_field(&mut map, "fileId", Value::String(format!("stored:{index}")));
            }
            object_value(map)
        })
        .collect();
    let mut pos = files.iter().fold(
        state
            .get("nextFilePos")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64,
        |current, file| {
            let file_id = field_str(file, "fileId");
            let number = file_id
                .chars()
                .skip(7)
                .collect::<String>()
                .parse::<f64>()
                .ok()
                .map(|number| number as i64 + 1)
                .unwrap_or(0);
            current.max(number)
        },
    );
    let mut added = false;
    let mut duplicates = Vec::new();
    for url in urls {
        let source_url = js_string(&url);
        if !source_url.starts_with("file:") {
            continue;
        }
        if let Some(prior) = files
            .iter()
            .position(|file| field_str(file, "sourceUrl") == source_url)
        {
            duplicates.push(DuplicateFile {
                index: prior,
                name: field_str(&files[prior], "name"),
            });
            continue;
        }
        let name = file_name_of(&source_url);
        let mut map = Map::new();
        set_field(&mut map, "fileId", Value::String(format!("stored:{pos}")));
        pos += 1;
        set_field(&mut map, "name", Value::String(name));
        set_field(&mut map, "sourceUrl", Value::String(source_url));
        set_field(&mut map, "size", Value::from(0));
        set_field(&mut map, "state", Value::String("adding".into()));
        files.push(object_value(map));
        added = true;
    }
    let plan = AddFilesPlan {
        changed: added,
        attachments: files,
        next_file_pos: pos,
        duplicates,
    };
    to_json(&serde_json::to_value(plan).unwrap_or(Value::Null))
}

pub fn remove_file_plan(state_json: &str, index: i32) -> String {
    let state = parse_value(state_json);
    let files: Vec<Value> = recipient_array(&state, "attachments")
        .iter()
        .enumerate()
        .map(|(at, file)| {
            let mut map = clone_object(file);
            if !file.get("fileId").is_some_and(js_truthy) {
                set_field(&mut map, "fileId", Value::String(format!("stored:{at}")));
            }
            object_value(map)
        })
        .collect();
    let next = state
        .get("nextFilePos")
        .and_then(Value::as_f64)
        .unwrap_or(files.len() as f64);
    let kept: Vec<Value> = files
        .into_iter()
        .enumerate()
        .filter(|(at, _)| *at != index.max(0) as usize)
        .map(|(_, file)| file)
        .collect();
    to_json(&json!({
        "attachments": kept,
        "nextFilePos": number_value(next),
    }))
}

// ---------------------------------------------------------------------------
// Draft selectors and write versions.
// ---------------------------------------------------------------------------

pub fn saved_draft(id: &str, drafts_json: &str) -> String {
    if id.is_empty() {
        return "null".into();
    }
    let drafts = parse_array(drafts_json);
    let found = drafts
        .iter()
        .find(|draft| draft.get("id").map(js_string) == Some(id.to_owned()));
    to_json(&found.cloned().unwrap_or(Value::Null))
}

fn draft_in_thread(
    message: Option<&Value>,
    current_message: f64,
    thread_messages: &[Value],
    records: &[Value],
) -> bool {
    let Some(id) = message.and_then(Value::as_f64) else {
        return false;
    };
    if thread_messages.is_empty() {
        return id == current_message && id >= 0.0;
    }
    let resolved = resolve_id(id, records);
    thread_messages.iter().any(|m| {
        m.as_f64()
            .is_some_and(|m| m == id || m == resolved)
    })
}

pub fn stored_reply(
    replying: bool,
    drafts_json: &str,
    thread_messages_json: &str,
    window_states_json: &str,
    send_records_json: &str,
    message: f64,
) -> String {
    let drafts = parse_array(drafts_json);
    let thread_messages = parse_array(thread_messages_json);
    if replying || thread_messages.is_empty() {
        return "null".into();
    }
    let windows = parse_array(window_states_json);
    let records = parse_array(send_records_json);
    let found = drafts.iter().find(|draft| {
        if field_str(draft, "kind") == "new" {
            return false;
        }
        if !draft_in_thread(draft.get("message"), message, &thread_messages, &records) {
            return false;
        }
        if windows.iter().any(|state| {
            state
                .get("draftId")
                .is_some_and(|id| js_strict_eq(id, draft.get("id").unwrap_or(&Value::Null)))
        }) {
            return false;
        }
        if records.iter().any(|record| {
            record
                .get("draftId")
                .is_some_and(|id| js_string(id) == js_string(draft.get("id").unwrap_or(&Value::Null)))
        }) {
            return false;
        }
        true
    });
    to_json(&found.cloned().unwrap_or(Value::Null))
}

pub fn reply_line(
    replying: bool,
    closed_reply_json: &str,
    stored_reply_json: &str,
    drafts_json: &str,
    thread_messages_json: &str,
    send_records_json: &str,
    message: f64,
) -> String {
    if replying {
        return "null".into();
    }
    let closed = parse_value(closed_reply_json);
    let stored = parse_value(stored_reply_json);
    let thread_messages = parse_array(thread_messages_json);
    let records = parse_array(send_records_json);
    if js_truthy(&closed)
        && draft_in_thread(
            closed.get("message"),
            message,
            &thread_messages,
            &records,
        )
    {
        let mut to: Vec<Value> = Vec::new();
        for recipient in recipient_array(&closed, "recipients") {
            if recipient.get("field").and_then(Value::as_str) != Some("bcc") {
                to.push(
                    recipient
                        .get("name")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
        }
        let saved = closed
            .get("draftId")
            .map(js_string)
            .and_then(|id| {
                let found = parse_value(&saved_draft(&id, drafts_json));
                found.get("updated").cloned()
            })
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0);
        return to_json(&json!({
            "message": closed.get("message").cloned().unwrap_or(Value::Null),
            "mode": closed.get("kind").cloned().unwrap_or(Value::Null),
            "text": closed.get("text").cloned().unwrap_or(Value::Null),
            "to": to,
            "saved": number_value(saved),
        }));
    }
    if js_truthy(&stored) {
        return to_json(&json!({
            "message": stored.get("message").cloned().unwrap_or(Value::Null),
            "mode": stored.get("kind").cloned().unwrap_or(Value::Null),
            "text": stored.get("snippet").cloned().unwrap_or(Value::Null),
            "to": stored.get("to").cloned().unwrap_or(json!([])),
            "saved": stored.get("updated").cloned().unwrap_or(Value::from(0)),
        }));
    }
    "null".into()
}

pub fn shown_draft_keys(
    drafts_json: &str,
    states_json: &str,
    thread_messages_json: &str,
    send_records_json: &str,
    message: f64,
) -> String {
    let drafts = parse_array(drafts_json);
    let thread_messages = parse_array(thread_messages_json);
    let records = parse_array(send_records_json);
    let mut keys: Vec<String> = drafts
        .iter()
        .filter(|draft| {
            field_str(draft, "kind") != "new"
                && draft_in_thread(draft.get("message"), message, &thread_messages, &records)
        })
        .map(|draft| js_string(draft.get("id").unwrap_or(&Value::Null)))
        .collect();
    for state in parse_array(states_json) {
        if let Some(id) = state.get("draftId").filter(|id| js_truthy(id)) {
            keys.push(js_string(id));
        }
    }
    to_json(&Value::Array(keys.into_iter().map(Value::String).collect()))
}

pub fn covers_draft(message_json: &str, keys_json: &str) -> bool {
    let message = parse_value(message_json);
    if message.get("draft") != Some(&Value::Bool(true)) {
        return false;
    }
    let Some(key) = message.get("draft_key").filter(|key| js_truthy(key)) else {
        return false;
    };
    parse_array(keys_json).iter().any(|entry| js_strict_eq(entry, key))
}

pub fn holds_draft(message_json: &str, states_json: &str) -> bool {
    let message = parse_value(message_json);
    if message.get("draft") != Some(&Value::Bool(true)) {
        return false;
    }
    let Some(key) = message.get("draft_key").filter(|key| js_truthy(key)) else {
        return false;
    };
    parse_array(states_json).iter().any(|state| {
        state
            .get("draftId")
            .filter(|id| js_truthy(id))
            .is_some_and(|id| js_strict_eq(&Value::String(js_string(id)), key))
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditDraftPlan {
    pub action: String,
    pub state: Value,
    pub set_awaiting: bool,
    pub awaiting: Value,
}

pub fn edit_draft_plan(
    message_json: &str,
    drafts_json: &str,
    in_window: bool,
) -> String {
    let message = parse_value(message_json);
    let saved = message
        .get("draft_key")
        .map(|key| {
            let id = if let Some(text) = key.as_str() {
                text.to_owned()
            } else {
                String::new()
            };
            parse_value(&saved_draft(&id, drafts_json))
        })
        .filter(js_truthy);
    let awaiting = if in_window {
        if let Some(saved) = &saved {
            json!({"draftId": saved.get("id").cloned().unwrap_or(Value::Null), "inWindow": true})
        } else {
            json!({"serverMessage": message.get("id").cloned().unwrap_or(Value::Null), "inWindow": true})
        }
    } else {
        Value::Null
    };
    let (action, state) = if let Some(saved) = saved {
        ("resume".to_owned(), saved)
    } else {
        (
            "openServer".to_owned(),
            message.get("id").cloned().unwrap_or(Value::Null),
        )
    };
    let plan = EditDraftPlan {
        action,
        state,
        set_awaiting: in_window,
        awaiting,
    };
    to_json(&serde_json::to_value(plan).unwrap_or(Value::Null))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardDraftPlan {
    pub action: String,
    pub saved_id: Option<String>,
    pub mark_id: Option<String>,
}

pub fn discard_draft_message_plan(
    message_json: &str,
    drafts_json: &str,
    discarding_json: &str,
) -> String {
    let message = parse_value(message_json);
    let key = message
        .get("draft_key")
        .and_then(Value::as_str)
        .unwrap_or("");
    let saved = parse_value(&saved_draft(key, drafts_json));
    let plan = if saved.is_object() {
        DiscardDraftPlan {
            action: "discardSaved".into(),
            saved_id: Some(js_string(saved.get("id").unwrap_or(&Value::Null))),
            mark_id: None,
        }
    } else {
        let message_id = js_string(message.get("id").unwrap_or(&Value::Null));
        let discarding: Vec<String> = parse_array(discarding_json)
            .iter()
            .map(js_string)
            .collect();
        if discarding.contains(&message_id) {
            DiscardDraftPlan {
                action: "ignore".into(),
                saved_id: None,
                mark_id: None,
            }
        } else {
            DiscardDraftPlan {
                action: "openServer".into(),
                saved_id: None,
                mark_id: Some(message_id),
            }
        }
    };
    to_json(&serde_json::to_value(plan).unwrap_or(Value::Null))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardSavedPlan {
    pub action: String,
    pub mark: bool,
}

pub fn discard_saved_plan(
    id: &str,
    discarding_json: &str,
    has_window: bool,
) -> String {
    let discarding: Vec<String> = parse_array(discarding_json).iter().map(js_string).collect();
    let plan = if discarding.contains(&id.to_owned()) {
        DiscardSavedPlan { action: "ignore".into(), mark: false }
    } else {
        DiscardSavedPlan { action: "resume".into(), mark: !has_window }
    };
    to_json(&serde_json::to_value(plan).unwrap_or(Value::Null))
}

pub fn take_discarding(asked: &str, discarding_json: &str) -> String {
    let discarding: Vec<String> = parse_array(discarding_json).iter().map(js_string).collect();
    let found = discarding.contains(&asked.to_owned());
    let remaining: Vec<Value> = discarding
        .into_iter()
        .filter(|entry| found && entry != asked)
        .map(Value::String)
        .collect();
    to_json(&json!({
        "found": found,
        "remaining": remaining,
    }))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenLinePlan {
    pub action: String,
    pub state: Value,
    pub kind: String,
    pub message: f64,
}

pub fn open_line_plan(
    closed_reply_json: &str,
    stored_reply_json: &str,
    thread_messages_json: &str,
    send_records_json: &str,
    message: f64,
) -> String {
    let closed = parse_value(closed_reply_json);
    let thread_messages = parse_array(thread_messages_json);
    let records = parse_array(send_records_json);
    if js_truthy(&closed)
        && draft_in_thread(closed.get("message"), message, &thread_messages, &records)
    {
        return to_json(&serde_json::to_value(OpenLinePlan {
            action: "showClosed".into(),
            state: closed,
            kind: String::new(),
            message: -1.0,
        }).unwrap_or(Value::Null));
    }
    let stored = parse_value(stored_reply_json);
    if js_truthy(&stored) {
        return to_json(&serde_json::to_value(OpenLinePlan {
            action: "openStored".into(),
            state: Value::Null,
            kind: field_str(&stored, "kind"),
            message: stored.get("message").and_then(Value::as_f64).unwrap_or(-1.0),
        }).unwrap_or(Value::Null));
    }
    to_json(&serde_json::to_value(OpenLinePlan {
        action: "none".into(),
        state: Value::Null,
        kind: String::new(),
        message: -1.0,
    }).unwrap_or(Value::Null))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardLinePlan {
    pub action: String,
    pub state: Value,
    pub id: Option<String>,
}

pub fn discard_line_plan(
    closed_reply_json: &str,
    stored_reply_json: &str,
    thread_messages_json: &str,
    send_records_json: &str,
    message: f64,
) -> String {
    let closed = parse_value(closed_reply_json);
    let thread_messages = parse_array(thread_messages_json);
    let records = parse_array(send_records_json);
    if js_truthy(&closed)
        && draft_in_thread(closed.get("message"), message, &thread_messages, &records)
    {
        return to_json(&serde_json::to_value(DiscardLinePlan {
            action: "closed".into(),
            state: closed,
            id: None,
        }).unwrap_or(Value::Null));
    }
    let stored = parse_value(stored_reply_json);
    if js_truthy(&stored) {
        return to_json(&serde_json::to_value(DiscardLinePlan {
            action: "stored".into(),
            state: Value::Null,
            id: stored.get("id").map(js_string),
        }).unwrap_or(Value::Null));
    }
    to_json(&serde_json::to_value(DiscardLinePlan {
        action: "none".into(),
        state: Value::Null,
        id: None,
    }).unwrap_or(Value::Null))
}

pub fn awaits(awaiting_json: &str, asked: &str) -> bool {
    let awaiting = parse_value(awaiting_json);
    if !js_truthy(&awaiting) {
        return false;
    }
    let target = awaiting
        .get("serverMessage")
        .filter(|value| !value.is_null())
        .or_else(|| awaiting.get("draftId"));
    target.is_some_and(|value| js_string(value) == asked)
}

pub fn revision(state_json: &str, versions_json: &str) -> f64 {
    let state = parse_value(state_json);
    let versions = parse_value(versions_json);
    let state_rev = state
        .get("revision")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let id = state.get("draftId").map(js_string).unwrap_or_default();
    let version_rev = versions.get(&id).and_then(Value::as_f64).unwrap_or(0.0);
    state_rev.max(version_rev)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitPlan {
    pub action: String,
    pub version: f64,
    pub state: Value,
    pub remove: bool,
    pub versions: Value,
}

pub fn submit_plan(
    state_json: &str,
    remove: bool,
    versions_json: &str,
    accounts_json: &str,
) -> String {
    let state = parse_value(state_json);
    let id = state
        .get("draftId")
        .map(js_string)
        .unwrap_or_default();
    let versions = parse_value(versions_json);
    let has_account = {
        let accounts = parse_array(accounts_json);
        account_value(state.get("account"), &accounts).is_some()
    };
    let current_rev = revision(state_json, versions_json);
    if id.is_empty()
        || (!remove && !has_account)
        || (remove && !(current_rev > 0.0))
    {
        return to_json(&serde_json::to_value(SubmitPlan {
            action: "none".into(),
            version: 0.0,
            state,
            remove,
            versions,
        }).unwrap_or(Value::Null));
    }
    let version = current_rev + 1.0;
    let mut updated_versions = versions.as_object().cloned().unwrap_or_default();
    set_field(&mut updated_versions, &id, json!(version));
    to_json(&serde_json::to_value(SubmitPlan {
        action: if remove { "discard".into() } else { "save".into() },
        version,
        state,
        remove,
        versions: object_value(updated_versions),
    }).unwrap_or(Value::Null))
}

pub fn retry_send_kind(record_json: &str) -> String {
    let record = parse_value(record_json);
    if field_str(&record, "phase") == "blocked" {
        "blocked".into()
    } else {
        "retry".into()
    }
}

// ---------------------------------------------------------------------------
// Send, checks and scheduling.
// ---------------------------------------------------------------------------

pub fn fold_ms(origin: &str, motion_scale: f64) -> i64 {
    if origin == "window" {
        return 0;
    }
    if motion_scale > 0.0 { 940 } else { 470 }
}

pub fn undo_ms(seconds: f64, origin: &str, motion_scale: f64) -> i64 {
    if seconds > 0.0 {
        (seconds * 1000.0) as i64 + fold_ms(origin, motion_scale)
    } else {
        0
    }
}

pub fn watch_values(remind_ms: f64, cancel_on_reply: bool, has_at: bool) -> String {
    let remind = if remind_ms >= 0.0 {
        Value::from((remind_ms / 1000.0).floor() as i64)
    } else {
        Value::Null
    };
    to_json(&json!({
        "remindAt": remind,
        "cancelOnReply": has_at && cancel_on_reply,
    }))
}

pub fn typed_recipients(text: &str) -> Vec<Value> {
    Recipient::typed_list(text)
        .into_iter()
        .filter_map(|recipient| serde_json::to_value(recipient).ok())
        .collect()
}

pub fn link_recipients(cc: &str, bcc: &str) -> String {
    let mut out: Vec<Value> = Vec::new();
    for (text, field) in [(cc, "cc"), (bcc, "bcc")] {
        for recipient in typed_recipients(text) {
            let mut map = clone_object(&recipient);
            set_field(&mut map, "field", Value::String(field.to_owned()));
            out.push(object_value(map));
        }
    }
    to_json(&Value::Array(out))
}

pub fn send_check_input(state_json: &str, internal_domains_json: &str) -> String {
    let state = parse_value(state_json);
    let internal: Vec<String> =
        serde_json::from_str(internal_domains_json).unwrap_or_default();
    let inline_files = recipient_array(&state, "inlineFiles");
    let files = recipient_array(&state, "attachments").len()
        + inline_files
            .iter()
            .filter(|file| !js_truthy(file.get("original").unwrap_or(&Value::Null)))
            .count();
    let inline_ids = inline_files
        .iter()
        .map(|file| json!({"contentId": file.get("contentId").cloned().unwrap_or(Value::Null)}))
        .collect::<Vec<_>>();
    let mut map = Map::new();
    set_field(&mut map, "kind", state.get("kind").cloned().unwrap_or(Value::Null));
    set_field(&mut map, "account", state.get("account").cloned().unwrap_or(Value::Null));
    set_field(&mut map, "recipients", state.get("recipients").cloned().unwrap_or(json!([])));
    set_field(&mut map, "subject", state.get("subject").cloned().unwrap_or(json!("")));
    set_field(&mut map, "text", state.get("text").cloned().unwrap_or(json!("")));
    set_field(&mut map, "html", Value::String(string_field_or_empty(&state, "html")));
    set_field(&mut map, "plain", Value::Bool(js_truthy(state.get("plain").unwrap_or(&Value::Null))));
    set_field(&mut map, "signature", parse_value(&signature_use(state_json)));
    set_field(&mut map, "quoteInText", Value::Bool(js_truthy(state.get("quoteInText").unwrap_or(&Value::Null))));
    set_field(&mut map, "inlineFiles", Value::Array(inline_ids));
    set_field(&mut map, "files", Value::from(files));
    set_field(&mut map, "inBcc", Value::Bool(js_truthy(state.get("inBcc").unwrap_or(&Value::Null))));
    set_field(
        &mut map,
        "internal",
        Value::Array(internal.into_iter().map(Value::String).collect()),
    );
    to_json(&object_value(map))
}

pub fn send_request(
    state_json: &str,
    accounts_json: &str,
    at_seconds: f64,
    remind_at: &str,
    cancel_on_reply: bool,
    undo_ms_value: f64,
) -> String {
    let state = parse_value(state_json);
    let senders = sender_list(accounts_json);
    let sender = sender_of_value(&state, &senders);
    let inline_files = recipient_array(&state, "inlineFiles")
        .iter()
        .map(|file| json!({"contentId": file.get("contentId").cloned().unwrap_or(Value::Null)}))
        .collect::<Vec<_>>();
    let remind = if remind_at.is_empty() {
        Value::Null
    } else {
        Value::from(remind_at.parse::<f64>().unwrap_or(0.0) as i64)
    };
    let at = if at_seconds >= 0.0 {
        Value::from(at_seconds.floor() as i64)
    } else {
        Value::Null
    };
    let undo = if undo_ms_value >= 0.0 {
        Value::from(undo_ms_value.floor() as i64)
    } else {
        Value::Null
    };
    let mut map = Map::new();
    set_field(&mut map, "draftId", state.get("draftId").cloned().unwrap_or(Value::Null));
    set_field(&mut map, "kind", state.get("kind").cloned().unwrap_or(Value::Null));
    set_field(&mut map, "account", state.get("account").cloned().unwrap_or(Value::Null));
    set_field(&mut map, "recipients", state.get("recipients").cloned().unwrap_or(json!([])));
    set_field(&mut map, "subject", Value::String(string_field_or_empty(&state, "subject")));
    set_field(&mut map, "text", Value::String(string_field_or_empty(&state, "text")));
    set_field(&mut map, "html", Value::String(string_field_or_empty(&state, "html")));
    set_field(&mut map, "plain", Value::Bool(js_truthy(state.get("plain").unwrap_or(&Value::Null))));
    set_field(&mut map, "message", state.get("message").cloned().unwrap_or(json!(-1)));
    set_field(
        &mut map,
        "from",
        Value::String(
            sender
                .as_ref()
                .and_then(|sender| sender.get("address"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        ),
    );
    set_field(&mut map, "signature", parse_value(&signature_use(state_json)));
    set_field(&mut map, "quoteInText", Value::Bool(js_truthy(state.get("quoteInText").unwrap_or(&Value::Null))));
    set_field(&mut map, "inlineFiles", Value::Array(inline_files));
    set_field(&mut map, "filesAdded", Value::Bool(!needs_original(state_json)));
    set_field(&mut map, "at", at);
    set_field(&mut map, "remindAt", remind);
    set_field(&mut map, "cancelOnReply", Value::Bool(cancel_on_reply));
    set_field(&mut map, "undoMs", undo);
    to_json(&object_value(map))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModeEntry {
    pub value: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

pub fn modes_of(state_json: &str, forward_blocked: &str, labels_json: &str) -> String {
    let state = parse_value(state_json);
    let labels = parse_value(labels_json);
    let label = |key: &str, default: &str| -> String {
        labels
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_owned()
    };
    if !js_truthy(&state)
        || field_str(&state, "kind") == "new"
        || is_number_eq(state.get("message"), -1.0)
        || !js_truthy(state.get("replies").unwrap_or(&Value::Null))
    {
        return "[]".into();
    }
    let replies = state.get("replies").cloned().unwrap_or(Value::Null);
    let emails = |key: &str| -> String {
        let mut list: Vec<String> = recipient_array(&replies, key)
            .iter()
            .map(recipient_email_lower)
            .collect();
        list.sort();
        list.join(",")
    };
    let mut modes: Vec<ModeEntry> = vec![ModeEntry {
        value: "reply".into(),
        label: label("reply", "Reply"),
        disabled: None,
        reason: None,
    }];
    if emails("replyAll") != emails("reply") {
        modes.push(ModeEntry {
            value: "replyAll".into(),
            label: label("replyAll", "Reply all"),
            disabled: None,
            reason: None,
        });
    }
    if !recipient_array(&replies, "replyList").is_empty() {
        modes.push(ModeEntry {
            value: "replyList".into(),
            label: label("replyList", "Reply to list"),
            disabled: None,
            reason: None,
        });
    }
    let blocked = !forward_blocked.is_empty();
    modes.push(ModeEntry {
        value: "forward".into(),
        label: label("forward", "Forward"),
        disabled: Some(blocked && field_str(&state, "kind") != "forward"),
        reason: Some(forward_blocked.to_owned()),
    });
    to_json(&serde_json::to_value(modes).unwrap_or(Value::Null))
}

// ---------------------------------------------------------------------------
// Send state, undo, quit, failures and action plans.
// ---------------------------------------------------------------------------

pub fn unfolds_record(stage_present: bool, record_json: &str, via: &str) -> bool {
    let record = parse_value(record_json);
    stage_present
        && js_truthy(&record)
        && field_str(&record, "mode") == "now"
        && field_str(&record, "origin") != "window"
        && js_truthy(record.get("detached").unwrap_or(&Value::Null))
        && via != "delete"
}

pub fn title_key(state_json: &str) -> String {
    let state = parse_value(state_json);
    if !js_truthy(&state) {
        return String::new();
    }
    let kind = field_str(&state, "kind");
    let forwarded = state
        .get("forwardedMessage")
        .and_then(Value::as_f64)
        .is_some_and(|value| value >= 0.0);
    if kind == "forward" || forwarded {
        return "forward".into();
    }
    match kind.as_str() {
        "replyAll" => "replyAll".into(),
        "replyList" => "replyList".into(),
        _ if is_reply(&kind) => "reply".into(),
        _ => "new".into(),
    }
}

pub fn check_quit_plan(
    quit_when_sent: bool,
    outbox_json: &str,
    failures_when_quitting_json: &str,
    unacked_waiting: i64,
) -> String {
    if !quit_when_sent {
        return "none".into();
    }
    let outbox = parse_array(outbox_json);
    let recorded: Vec<f64> = parse_array(failures_when_quitting_json)
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    let unseen_failure = outbox.iter().any(|row| {
        row.get("state").and_then(Value::as_str) == Some("failed")
            && !recorded.contains(&row.get("id").and_then(Value::as_f64).unwrap_or(f64::NAN))
    });
    if unseen_failure {
        return "stop".into();
    }
    let waiting = outbox
        .iter()
        .any(|row| row.get("state").and_then(Value::as_str) != Some("failed"));
    if !waiting && unacked_waiting == 0 {
        return "quit".into();
    }
    "none".into()
}

pub fn quit_plan(
    quitting: bool,
    flush_ok: bool,
    pending: i64,
    unacked_waiting: i64,
) -> String {
    if quitting {
        return "allow".into();
    }
    if !flush_ok {
        return "refuse".into();
    }
    if pending + unacked_waiting == 0 {
        return "allow".into();
    }
    "ask".into()
}

pub fn failure_lists(
    outbox_json: &str,
    previous_json: &str,
    pending_json: &str,
    tracked_ids_json: &str,
) -> String {
    let outbox = parse_array(outbox_json);
    let previous: Vec<Value> = parse_array(previous_json);
    let failed: Vec<Value> = outbox
        .iter()
        .filter(|row| row.get("state").and_then(Value::as_str) == Some("failed"))
        .cloned()
        .collect();
    let ids: Vec<Value> = failed
        .iter()
        .map(|row| row.get("id").cloned().unwrap_or(Value::Null))
        .collect();
    let fresh: Vec<Value> = failed
        .iter()
        .filter(|row| {
            let id = row.get("id").unwrap_or(&Value::Null);
            !previous.iter().any(|old| js_strict_eq(old, id))
        })
        .cloned()
        .collect();
    let tracked: Vec<Value> = parse_array(tracked_ids_json);
    let mut pending: Vec<Value> = parse_array(pending_json)
        .into_iter()
        .filter(|row| {
            let id = row.get("id").unwrap_or(&Value::Null);
            ids.iter().any(|id_now| js_strict_eq(id_now, id))
        })
        .collect();
    for row in &fresh {
        let id = row.get("id").unwrap_or(&Value::Null);
        if !tracked.iter().any(|tracked_id| js_strict_eq(tracked_id, id)) {
            pending.push(row.clone());
        }
    }
    to_json(&json!({
        "previous": ids,
        "fresh": fresh,
        "pending": pending,
    }))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedPlan {
    pub action: String,
    pub state: Value,
    pub moving: Value,
    pub selection: String,
    pub quote_selection: bool,
    pub draft_id: String,
}

pub fn started_plan(
    awaiting_json: &str,
    started_json: &str,
    context_json: &str,
) -> String {
    let awaiting = parse_value(awaiting_json);
    let started = parse_value(started_json);
    let context = parse_value(context_json);
    if !js_truthy(&awaiting)
        || field_str(&awaiting, "kind") != field_str(&started, "kind")
        || !js_strict_eq(
            awaiting.get("message").unwrap_or(&Value::Null),
            started.get("message").unwrap_or(&Value::Null),
        )
    {
        return to_json(&serde_json::to_value(StartedPlan {
            action: "ignore".into(),
            state: Value::Null,
            moving: Value::Null,
            selection: String::new(),
            quote_selection: false,
            draft_id: String::new(),
        }).unwrap_or(Value::Null));
    }
    let moving = awaiting.get("moveFrom").cloned().filter(js_truthy);
    if let Some(moving) = moving {
        let reply_state = parse_value(
            context.get("replyFieldsJson").and_then(Value::as_str).unwrap_or("null"),
        );
        let reply_draft_id = context
            .get("replyStateJson")
            .and_then(Value::as_str)
            .map(parse_value)
            .and_then(|state| state.get("draftId").cloned());
        let same_draft = reply_draft_id.as_ref().is_some_and(|id| {
            js_strict_eq(id, moving.get("draftId").unwrap_or(&Value::Null))
        });
        if !same_draft {
            return to_json(&serde_json::to_value(StartedPlan {
                action: "clear".into(),
                state: Value::Null,
                moving,
                selection: String::new(),
                quote_selection: false,
                draft_id: String::new(),
            }).unwrap_or(Value::Null));
        }
        let moved = moved_state(
            &to_json(&reply_state),
            &to_json(&started),
        );
        return to_json(&serde_json::to_value(StartedPlan {
            action: "move".into(),
            state: parse_value(&moved),
            moving,
            selection: String::new(),
            quote_selection: false,
            draft_id: String::new(),
        }).unwrap_or(Value::Null));
    }
    let accounts_json = context
        .get("accountsJson")
        .and_then(Value::as_str)
        .unwrap_or("[]");
    let accounts = parse_array(accounts_json);
    let senders = sender_list(accounts_json);
    let last_from = context.get("lastFrom").and_then(Value::as_str).unwrap_or("");
    let thread_account = context
        .get("threadAccount")
        .and_then(Value::as_str)
        .unwrap_or("");
    let origin = awaiting.get("origin").cloned().filter(js_truthy);
    let kind = field_str(&started, "kind");
    let from_value = if kind == "new" {
        let sender = sender_list(accounts_json)
            .into_iter()
            .find(|sender| {
                same_address(
                    sender.get("address").and_then(Value::as_str).unwrap_or(""),
                    last_from,
                )
            })
            .or_else(|| account_at_value(last_from, &accounts));
        sender
    } else {
        let lookup = origin
            .as_ref()
            .and_then(|origin| origin.get("account"))
            .and_then(Value::as_str)
            .unwrap_or(thread_account);
        // `origin.account` is an address string (AppShell passes thread.account.address).
        account_at_value(lookup, &accounts)
    };
    let started_account = started.get("account").and_then(Value::as_f64).unwrap_or(-1.0);
    let account_id = if started_account >= 0.0 {
        Some(started_account)
    } else {
        from_value.as_ref().and_then(|from| {
            from.get("account")
                .or_else(|| from.get("id"))
                .and_then(Value::as_f64)
        })
    };
    let account_id = account_id.unwrap_or(-1.0);
    let from = if kind == "new" {
        from_value
            .as_ref()
            .and_then(|from| from.get("address"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    } else {
        let started_from = field_str(&started, "from");
        senders
            .iter()
            .find(|sender| {
                sender.get("account").and_then(Value::as_f64) == Some(account_id)
                    && same_address(
                        sender.get("address").and_then(Value::as_str).unwrap_or(""),
                        &started_from,
                    )
            })
            .and_then(|sender| sender.get("address").and_then(Value::as_str))
            .unwrap_or("")
            .to_owned()
    };
    let draft_id = context
        .get("draftId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let address = awaiting.get("address").and_then(Value::as_str).unwrap_or("");
    let link = awaiting.get("link").cloned().filter(js_truthy);
    let mut recipients: Vec<Value> = if !address.is_empty() {
        typed_recipients(address)
    } else if kind == "replyAll" {
        recipient_array(&started, "replyAll")
    } else if kind == "replyList" {
        recipient_array(&started, "replyList")
    } else if kind == "forward" {
        Vec::new()
    } else {
        recipient_array(&started, "reply")
    };
    if let Some(link) = &link {
        let link_recipients = parse_array(&link_recipients(
            link.get("cc").and_then(Value::as_str).unwrap_or(""),
            link.get("bcc").and_then(Value::as_str).unwrap_or(""),
        ));
        recipients.extend(link_recipients);
    }
    let thread = if kind == "new" {
        -1.0
    } else if let Some(origin) = &origin {
        origin.get("thread").and_then(Value::as_f64).unwrap_or(-1.0)
    } else {
        context
            .get("threadId")
            .and_then(Value::as_f64)
            .unwrap_or(-1.0)
    };
    let mut state = Map::new();
    set_field(&mut state, "key", context.get("key").cloned().unwrap_or(json!(1)));
    set_field(&mut state, "draftId", Value::String(draft_id.clone()));
    set_field(&mut state, "thread", number_value(thread));
    set_field(&mut state, "kind", Value::String(kind.clone()));
    set_field(&mut state, "message", started.get("message").cloned().unwrap_or(json!(-1)));
    set_field(&mut state, "address", Value::String(address.to_owned()));
    set_field(&mut state, "account", number_value(account_id));
    set_field(&mut state, "from", Value::String(from));
    set_field(
        &mut state,
        "replies",
        json!({
            "reply": started.get("reply").cloned().unwrap_or(json!([])),
            "replyAll": started.get("replyAll").cloned().unwrap_or(json!([])),
            "replyList": started.get("replyList").cloned().unwrap_or(json!([])),
        }),
    );
    set_field(
        &mut state,
        "subjects",
        json!({
            "reply": started.get("replySubject").cloned().unwrap_or(json!("")),
            "forward": started.get("forwardSubject").cloned().unwrap_or(json!("")),
        }),
    );
    set_field(&mut state, "recipients", Value::Array(recipients));
    set_field(
        &mut state,
        "ccShown",
        Value::Bool(link.as_ref().is_some_and(|link| js_truthy(link.get("cc").unwrap_or(&Value::Null)))),
    );
    set_field(
        &mut state,
        "bccShown",
        Value::Bool(link.as_ref().is_some_and(|link| js_truthy(link.get("bcc").unwrap_or(&Value::Null)))),
    );
    let link_subject = link
        .as_ref()
        .and_then(|link| link.get("subject"))
        .filter(|value| js_truthy(value));
    set_field(
        &mut state,
        "subject",
        match link_subject {
            Some(subject) => subject.clone(),
            None => started.get("subject").cloned().unwrap_or(json!("")),
        },
    );
    set_field(
        &mut state,
        "text",
        link
            .as_ref()
            .and_then(|link| link.get("body"))
            .cloned()
            .unwrap_or(json!("")),
    );
    set_field(
        &mut state,
        "plain",
        context.get("plainDefault").cloned().unwrap_or(json!(false)),
    );
    set_field(
        &mut state,
        "inBcc",
        started.get("inBcc").cloned().unwrap_or(json!(false)),
    );
    set_field(&mut state, "inWindow", Value::Bool(origin.is_some()));
    if let Some(loading) = started.get("loading") {
        set_field(&mut state, "loading", loading.clone());
    }
    let selection = awaiting
        .get("selection")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let quote_selection = !selection.is_empty() && is_reply(&kind);
    to_json(&serde_json::to_value(StartedPlan {
        action: "show".into(),
        state: object_value(state),
        moving: Value::Null,
        selection,
        quote_selection,
        draft_id,
    }).unwrap_or(Value::Null))
}

fn account_at_value(address: &str, accounts: &[Value]) -> Option<Value> {
    accounts
        .iter()
        .find(|account| account.get("address").and_then(Value::as_str) == Some(address))
        .or_else(|| accounts.first())
        .cloned()
}

pub fn attached_state(
    attached_json: &str,
    message: f64,
    in_window: bool,
    key: i64,
    draft_id: &str,
    plain_default: bool,
) -> String {
    let attached = parse_value(attached_json);
    let file = attached
        .get("file")
        .cloned()
        .unwrap_or(Value::Object(Map::new()));
    let mut file_map = clone_object(&file);
    set_field(&mut file_map, "fileId", Value::String("stored:0".into()));
    set_field(&mut file_map, "state", Value::String("ready".into()));
    let state = json!({
        "key": key,
        "draftId": draft_id,
        "thread": -1,
        "kind": "new",
        "message": -1,
        "account": attached.get("account").cloned().unwrap_or(Value::Null),
        "from": attached.get("from").cloned().unwrap_or(Value::Null),
        "forwardedMessage": number_value(message),
        "replies": {"reply": [], "replyAll": []},
        "recipients": [],
        "subject": attached.get("subject").cloned().unwrap_or(Value::Null),
        "text": "",
        "plain": plain_default,
        "attachments": [object_value(file_map)],
        "nextFilePos": 1,
        "inWindow": in_window,
    });
    to_json(&state)
}

pub fn draft_opened_plan(
    discarding_json: &str,
    awaiting_json: &str,
    asked: &str,
    draft_json: &str,
    accounts_json: &str,
) -> String {
    let discarding: Vec<String> = parse_array(discarding_json).iter().map(js_string).collect();
    let mut draft = parse_value(draft_json);
    if discarding.contains(&asked.to_owned()) {
        let remaining: Vec<Value> = discarding
            .into_iter()
            .filter(|entry| entry != asked)
            .map(Value::String)
            .collect();
        return to_json(&json!({
            "action": "discard",
            "state": draft,
            "awaitingCleared": false,
            "awaiting": Value::Null,
            "inWindow": false,
            "discarding": remaining,
        }));
    }
    let awaiting = parse_value(awaiting_json);
    let wanted = if awaits(awaiting_json, asked) {
        awaiting.clone()
    } else {
        Value::Null
    };
    let cleared = js_truthy(&wanted);
    if let Some(kind) = wanted.get("kind").and_then(Value::as_str) {
        draft = parse_value(&with_reply_mode(&to_json(&draft), kind));
    }
    let in_window = wanted
        .get("inWindow")
        .map(|value| value == &Value::Bool(true))
        .unwrap_or(false);
    let _ = accounts_json;
    to_json(&json!({
        "action": "openSaved",
        "state": draft,
        "awaitingCleared": cleared,
        "awaiting": Value::Null,
        "inWindow": in_window,
        "discarding": discarding,
    }))
}

pub fn original_text_state(state_json: &str, message: f64) -> String {
    let state = parse_value(state_json);
    if !js_truthy(&state)
        || state.get("message").and_then(Value::as_f64) != Some(message)
        || !needs_original(state_json)
    {
        return "null".into();
    }
    let forward = field_str(&state, "kind") == "forward";
    let next = clone_with(&state, |map| {
        set_field(map, "loading", Value::String("files".into()));
        if forward {
            set_field(map, "originalError", Value::String(String::new()));
        }
    });
    to_json(&next)
}

pub fn original_files_decision(
    state_json: &str,
    message: f64,
    files_raw_json: &str,
    forward_error: &str,
    reply_error: &str,
    reply_quote_missing: bool,
) -> String {
    let state = parse_value(state_json);
    if !js_truthy(&state)
        || field_str(&state, "kind") == "new"
        || state.get("message").and_then(Value::as_f64) != Some(message)
        || js_truthy(state.get("originalFiles").unwrap_or(&Value::Null))
    {
        return to_json(&json!({"action": "skip"}));
    }
    let raw = files_raw_json.to_owned();
    let parsed: Option<Vec<Value>> = if raw.is_empty() {
        None
    } else {
        serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|value| value.as_array().cloned())
    };
    let forward = field_str(&state, "kind") == "forward";
    let Some(files) = parsed else {
        let error = if forward { forward_error } else { reply_error };
        let notify = !error.is_empty()
            && !forward
            && state.get("originalError").and_then(Value::as_str) != Some(error)
            && !reply_quote_missing;
        let loading = if raw.is_empty() { "failed" } else { "gone" };
        let mut map = clone_object(&state);
        set_field(&mut map, "loading", Value::String(loading.into()));
        set_field(&mut map, "originalError", Value::String(error.to_owned()));
        return to_json(&json!({
            "action": "set",
            "state": object_value(map),
            "notify": notify.then(|| error.to_owned()).filter(|text| !text.is_empty()),
            "files": false,
            "filesEmpty": true,
            "changed": false,
            "next": Value::Null,
            "filesNext": Value::Null,
        }));
    };
    let first = next_original_position(state_json);
    let mut inline_files: Vec<Value> = files
        .iter()
        .filter(|file| js_truthy(file.get("contentId").unwrap_or(&Value::Null)))
        .enumerate()
        .map(|(index, file)| {
            let mut map = clone_object(file);
            set_field(&mut map, "fileId", Value::String(format!("stored:{}", first + index as i64)));
            set_field(&mut map, "original", Value::Bool(true));
            object_value(map)
        })
        .collect();
    let pasted: Vec<Value> = recipient_array(&state, "inlineFiles")
        .into_iter()
        .filter(|file| !js_truthy(file.get("original").unwrap_or(&Value::Null)))
        .collect();
    let mut combined = pasted;
    combined.append(&mut inline_files);
    let mut next = clone_with(&state, |map| {
        set_field(map, "loading", Value::String("nothing".into()));
        set_field(map, "originalError", Value::String(String::new()));
        set_field(map, "originalFiles", Value::Array(files.clone()));
        set_field(map, "inlineFiles", Value::Array(combined));
    });
    next = parse_value(&with_forwarded_files(&to_json(&next)));
    let revisioned = revision(&to_json(&next), "{}") > 0.0;
    to_json(&json!({
        "action": "set",
        "state": next,
        "notify": Value::Null,
        "files": true,
        "filesEmpty": files.is_empty(),
        "changed": true,
        "revisioned": revisioned,
        "filesNext": {
            "attachments": next.get("attachments").cloned().unwrap_or(json!([])),
            "nextFilePos": next.get("nextFilePos").cloned().unwrap_or(json!(0)),
        },
    }))
}

pub fn on_undone_state(
    record_json: &str,
    draft_json: &str,
    key: i64,
) -> String {
    let record = parse_value(record_json);
    let draft = parse_value(draft_json);
    let draft_id = draft.get("draftId").and_then(Value::as_str).unwrap_or("");
    if record.is_object() {
        if let Some(state) = record.get("state").filter(|state| state.is_object()) {
            return to_json(state);
        }
    }
    if !draft_id.is_empty() {
        return to_json(&draft);
    }
    let text = field_str(&draft, "text");
    to_json(&json!({
        "key": key,
        "kind": "new",
        "message": -1,
        "account": draft.get("account").cloned().unwrap_or(Value::Null),
        "replies": {"reply": [], "replyAll": []},
        "recipients": draft.get("recipients").cloned().unwrap_or(json!([])),
        "subject": draft.get("subject").cloned().unwrap_or(Value::Null),
        "text": text.strip_suffix('\n').unwrap_or(&text),
    }))
}

pub fn pill_kind(record_json: &str, target: &str, main: bool, accounts_json: &str) -> String {
    let record = parse_value(record_json);
    let subject = {
        let state = record.get("state").cloned().unwrap_or(Value::Null);
        let trimmed = field_str(&state, "subject").trim().to_owned();
        if trimmed.is_empty() { "".to_owned() } else { trimmed }
    };
    let account = record.get("account").and_then(Value::as_f64).unwrap_or(-1.0);
    let provider = provider_of(account, accounts_json);
    let kind = match target {
        "queued" => "queued",
        "failed" => "failed",
        "delivered" => "delivered",
        _ => "sending",
    };
    to_json(&json!({
        "kind": kind,
        "subject": subject,
        "provider": provider,
        "main": main,
    }))
}

// ---------------------------------------------------------------------------
// Flow state, windows, opening, closing, failures, sends and toasts.
// ---------------------------------------------------------------------------

fn context_array(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(text)) => parse_array(text),
        _ => Vec::new(),
    }
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(default)
}

pub fn outbox_counts(outbox_json: &str, unacked_waiting: f64) -> String {
    let outbox = parse_array(outbox_json);
    let waiting = outbox
        .iter()
        .filter(|row| field_str(row, "state") != "failed")
        .count() as f64
        + unacked_waiting;
    let failed = outbox
        .iter()
        .filter(|row| field_str(row, "state") == "failed")
        .count();
    to_json(&json!({
        "waiting": number_value(waiting),
        "failed": failed,
    }))
}

pub fn workspace_suspend_plan(
    has_work: bool,
    flush_ok: bool,
    sheet_visible: bool,
    has_sheet_state: bool,
) -> String {
    if has_work && !flush_ok {
        return to_json(&json!({"proceed": false, "closeSheet": false}));
    }
    to_json(&json!({
        "proceed": true,
        "closeSheet": sheet_visible && has_sheet_state,
    }))
}

pub fn workspace_restore_plan(sheet_suspended: bool, has_sheet_state: bool) -> String {
    to_json(&json!({
        "restore": sheet_suspended,
        "openSheet": sheet_suspended && has_sheet_state,
    }))
}

pub fn restored_plan(state_json: &str, key: f64) -> String {
    let state = parse_value(state_json);
    let mut map = clone_object(&state);
    set_field(&mut map, "key", number_value(key));
    if !map.contains_key("signature") {
        set_field(&mut map, "signature", Value::Null);
    }
    let needs_draft_id = !js_truthy(state.get("draftId").unwrap_or(&Value::Null));
    to_json(&json!({
        "state": object_value(map),
        "needsDraftId": needs_draft_id,
    }))
}

pub fn window_draft_index(window_draft_ids_json: &str, draft_id: &str) -> i32 {
    parse_array(window_draft_ids_json)
        .iter()
        .position(|id| js_string(id) == draft_id)
        .map(|index| index as i32)
        .unwrap_or(-1)
}

pub fn window_pool_plan(entries_json: &str, draft_id: &str) -> String {
    let entries = parse_array(entries_json);
    let reuse_match = entries.iter().position(|entry| {
        field_i64(entry, "sentOutbox", -1) >= 0 && field_str(entry, "draftId") == draft_id
    });
    let index = reuse_match
        .or_else(|| {
            entries
                .iter()
                .position(|entry| entry.get("empty") == Some(&Value::Bool(true)))
        })
        .map(|index| index as i64)
        .unwrap_or(-1);
    to_json(&json!({"index": index}))
}

pub fn window_state(state_json: &str, accounts_json: &str) -> String {
    let state = parse_value(&with_available_sender(state_json, accounts_json));
    let next = clone_with(&state, |map| {
        set_field(map, "inWindow", Value::Bool(true));
    });
    to_json(&next)
}

pub fn close_window_plan(input_json: &str) -> String {
    let input = parse_value(input_json);
    if field_i64(&input, "sentOutbox", -1) >= 0 {
        return to_json(&json!({"action": "finishSent"}));
    }
    if !js_truthy(input.get("hasState").unwrap_or(&Value::Null)) {
        return to_json(&json!({"action": "none"}));
    }
    if js_truthy(input.get("submitting").unwrap_or(&Value::Null)) {
        return to_json(&json!({
            "action": "releaseSubmitting",
            "moveSlot": js_truthy(input.get("mainShows").unwrap_or(&Value::Null)),
            "detach": true,
            "release": true,
        }));
    }
    to_json(&json!({"action": "checkDraft"}))
}

pub fn close_window_draft_plan(empty: bool, has_account: bool, flush_ok: bool) -> String {
    if empty {
        return to_json(&json!({"action": "release", "release": true}));
    }
    if !has_account {
        return to_json(&json!({"action": "failed", "problem": "account"}));
    }
    if !flush_ok {
        return to_json(&json!({"action": "failed", "problem": "save"}));
    }
    to_json(&json!({
        "action": "saved",
        "release": true,
        "showToast": true,
    }))
}

pub fn hand_over_plan(target: &str, main_shows: bool) -> String {
    if !main_shows || (target != "pending" && target != "sending") {
        return to_json(&json!({"move": false, "present": ""}));
    }
    to_json(&json!({
        "move": true,
        "present": if target == "pending" { "pill" } else { "sending" },
    }))
}

pub fn leave_plan(
    record_json: &str,
    sheet_key: f64,
    reply_key: f64,
    window_keys_json: &str,
    stage_present: bool,
) -> String {
    let record = parse_value(record_json);
    let key = field_f64(&record, "key", 0.0);
    let mode = field_str(&record, "mode");
    let sheet = sheet_key == key;
    let reply = reply_key == key;
    let window_index = parse_array(window_keys_json)
        .iter()
        .position(|entry| entry.as_f64() == Some(key))
        .map(|index| index as i64)
        .unwrap_or(-1);
    let sheet_quiet = sheet && mode == "now" && stage_present;
    to_json(&json!({
        "sheet": sheet,
        "sheetQuiet": sheet_quiet,
        "sheetClose": sheet && !sheet_quiet,
        "reply": reply,
        "windowIndex": window_index,
    }))
}

pub fn pop_out_plan(has_state: bool, submitting: bool, is_sheet: bool, is_reply: bool) -> String {
    to_json(&json!({
        "allowed": has_state && !submitting && (is_sheet || is_reply),
    }))
}

pub fn show_plan(context_json: &str) -> String {
    let context = parse_value(context_json);
    let raw_state = context.get("state").cloned().unwrap_or(Value::Null);
    let accounts_json = context
        .get("accountsJson")
        .and_then(Value::as_str)
        .unwrap_or("[]");
    let state = parse_value(&with_available_sender(&to_json(&raw_state), accounts_json));
    let draft_id = field_str(&state, "draftId");
    let window_ids = context_array(context.get("windowDraftIds"));
    if let Some(index) = window_ids
        .iter()
        .position(|id| js_string(id) == draft_id)
    {
        return to_json(&json!({
            "action": "raise",
            "state": state,
            "windowIndex": index as i64,
        }));
    }
    if js_truthy(state.get("inWindow").unwrap_or(&Value::Null)) {
        return to_json(&json!({
            "action": "window",
            "state": state,
            "windowIndex": -1,
        }));
    }
    let thread_messages_json = context
        .get("threadMessagesJson")
        .and_then(Value::as_str)
        .unwrap_or("[]");
    let send_records_json = context
        .get("sendRecordsJson")
        .and_then(Value::as_str)
        .unwrap_or("[]");
    let current_message = field_f64(&context, "currentMessage", -1.0);
    let in_thread = in_thread(
        field_f64(&state, "message", -1.0),
        current_message,
        thread_messages_json,
        send_records_json,
    );
    let account = field_f64(&state, "account", -1.0);
    let kind = field_str(&state, "kind");
    let sheet_visible = js_truthy(context.get("sheetVisible").unwrap_or(&Value::Null));
    let in_sheet = js_truthy(context.get("inSheet").unwrap_or(&Value::Null));
    if account >= 0.0 && kind != "new" && in_thread && !sheet_visible && !in_sheet {
        return to_json(&json!({
            "action": "reply",
            "state": state,
            "windowIndex": -1,
        }));
    }
    let sheet_state = context.get("sheetState").cloned().unwrap_or(Value::Null);
    let sheet_empty = js_truthy(context.get("sheetEmpty").unwrap_or(&Value::Null));
    let pop_out_sheet = js_truthy(&sheet_state)
        && field_str(&sheet_state, "draftId") != draft_id
        && !sheet_empty;
    to_json(&json!({
        "action": "sheet",
        "state": state,
        "windowIndex": -1,
        "popOutSheet": pop_out_sheet,
    }))
}

pub fn open_saved_plan(
    state_json: &str,
    beside: bool,
    send_records_json: &str,
    current_message: f64,
) -> String {
    let mut state = parse_value(state_json);
    let message = field_f64(&state, "message", 0.0);
    if message < -1.0 {
        let records = parse_array(send_records_json);
        let resolved = resolve_id(message, &records);
        state = clone_with(&state, |map| {
            set_field(map, "message", number_value(resolved));
        });
    }
    if beside {
        let next = clone_with(&state, |map| {
            set_field(map, "inWindow", Value::Bool(true));
        });
        return to_json(&json!({"action": "show", "state": next}));
    }
    let kind = field_str(&state, "kind");
    let thread = field_f64(&state, "thread", -1.0);
    let state_message = field_f64(&state, "message", -1.0);
    if is_reply(&kind) && thread > 0.0 && state_message != current_message {
        return to_json(&json!({"action": "thread", "state": state}));
    }
    to_json(&json!({"action": "show", "state": state}))
}

pub fn open_reply_check(
    kind: &str,
    message: f64,
    reply_json: &str,
    in_thread_msg: bool,
    submitting: bool,
) -> String {
    let reply = parse_value(reply_json);
    if kind == "new" || !js_truthy(&reply) || !in_thread_msg {
        return "none".into();
    }
    if submitting {
        return "ignore".into();
    }
    if field_f64(&reply, "message", f64::NAN) == message {
        return "same".into();
    }
    "commit".into()
}

pub fn open_plan(context_json: &str) -> String {
    let context = parse_value(context_json);
    let kind = field_str(&context, "kind");
    let message = field_f64(&context, "message", -1.0);
    let thread_messages = context_array(context.get("threadMessages"));
    let send_records = context_array(context.get("sendRecords"));
    let thread_messages_json = to_json(&Value::Array(thread_messages));
    let send_records_json = to_json(&Value::Array(send_records));
    let current_message = field_f64(&context, "currentMessage", -1.0);
    let in_thread_msg = in_thread(
        message,
        current_message,
        &thread_messages_json,
        &send_records_json,
    );
    let versions_json = context
        .get("versionsJson")
        .and_then(Value::as_str)
        .unwrap_or("{}");
    let mut clear_reply = false;
    let mut submit_remove = false;
    let reply = context.get("reply").cloned().unwrap_or(Value::Null);
    if kind != "new" && js_truthy(&reply) && in_thread_msg {
        let reply_message = field_f64(&reply, "message", -1.0);
        let fields = reply.get("fields").cloned().unwrap_or(Value::Null);
        if reply_message == message {
            return to_json(&json!({
                "action": "switchMode",
                "mode": kind,
                "clearReply": false,
                "submitRemove": false,
            }));
        }
        if !empty_state(&to_json(&fields)) {
            let reply_kind = field_str(&fields, "kind");
            let awaiting = json!({
                "kind": reply_kind,
                "message": number_value(message),
                "moveFrom": fields,
            });
            return to_json(&json!({
                "action": "move",
                "awaiting": awaiting,
                "startKind": reply_kind,
                "clearReply": false,
                "submitRemove": false,
            }));
        }
        clear_reply = true;
        submit_remove = revision(&to_json(&fields), versions_json) > 0.0;
    }
    let closed = context.get("closedReply").cloned().unwrap_or(Value::Null);
    if kind != "new"
        && js_truthy(&closed)
        && field_f64(&closed, "message", -2.0) == message
        && in_thread_msg
    {
        let next = parse_value(&with_reply_mode(&to_json(&closed), &kind));
        return to_json(&json!({
            "action": "showClosed",
            "state": next,
            "clearReply": clear_reply,
            "submitRemove": submit_remove,
        }));
    }
    if kind != "new" {
        let writes = context_array(context.get("writes"));
        for write in &writes {
            if js_truthy(write.get("remove").unwrap_or(&Value::Null)) {
                continue;
            }
            let state = write.get("state").cloned().unwrap_or(Value::Null);
            if field_str(&state, "kind") == "new" {
                continue;
            }
            if field_f64(&state, "message", -2.0) == message {
                let next = parse_value(&with_reply_mode(&to_json(&state), &kind));
                return to_json(&json!({
                    "action": "showWriting",
                    "state": next,
                    "clearReply": clear_reply,
                    "submitRemove": submit_remove,
                }));
            }
        }
        let drafts = context_array(context.get("drafts"));
        if let Some(saved) = drafts.iter().find(|draft| {
            field_str(draft, "kind") != "new"
                && field_f64(draft, "message", -2.0) == message
        }) {
            let saved_id = js_string(saved.get("id").unwrap_or(&Value::Null));
            let window_ids = context_array(context.get("windowDraftIds"));
            if let Some(index) = window_ids
                .iter()
                .position(|id| js_string(id) == saved_id)
            {
                return to_json(&json!({
                    "action": "raise",
                    "windowIndex": index as i64,
                    "clearReply": clear_reply,
                    "submitRemove": submit_remove,
                }));
            }
            let awaiting = json!({"draftId": saved_id, "kind": kind});
            return to_json(&json!({
                "action": "resume",
                "draftId": saved_id,
                "awaiting": awaiting,
                "clearReply": clear_reply,
                "submitRemove": submit_remove,
            }));
        }
    }
    let awaiting = json!({
        "kind": kind,
        "message": number_value(message),
        "address": field_str(&context, "address"),
        "link": context.get("link").cloned().unwrap_or(Value::Null),
        "selection": field_str(&context, "selection"),
    });
    to_json(&json!({
        "action": "start",
        "awaiting": awaiting,
        "startKind": kind,
        "clearReply": clear_reply,
        "submitRemove": submit_remove,
    }))
}

pub fn open_beside_plan(context_json: &str) -> String {
    let context = parse_value(context_json);
    let kind = field_str(&context, "kind");
    let message = field_f64(&context, "message", -1.0);
    let hosts = context_array(context.get("hosts"));
    if kind != "new" {
        let found = hosts.iter().position(|host| {
            let state = host.get("state").cloned().unwrap_or(Value::Null);
            js_truthy(&state)
                && field_str(&state, "kind") != "new"
                && field_f64(&state, "message", -2.0) == message
        });
        if let Some(index) = found {
            let host = &hosts[index];
            if js_truthy(host.get("submitting").unwrap_or(&Value::Null)) {
                return to_json(&json!({"action": "ignore"}));
            }
            if js_truthy(host.get("isWindow").unwrap_or(&Value::Null)) {
                return to_json(&json!({"action": "raise", "hostIndex": index as i64}));
            }
            return to_json(&json!({"action": "switchPopOut", "hostIndex": index as i64}));
        }
        let closed = context.get("closedReply").cloned().unwrap_or(Value::Null);
        let writing: Option<(Value, bool)> = if js_truthy(&closed)
            && field_f64(&closed, "message", -2.0) == message
        {
            Some((closed, true))
        } else {
            let writes = context_array(context.get("writes"));
            writes
                .iter()
                .find(|write| {
                    !js_truthy(write.get("remove").unwrap_or(&Value::Null))
                        && {
                            let state = write.get("state").cloned().unwrap_or(Value::Null);
                            field_str(&state, "kind") != "new"
                                && field_f64(&state, "message", -2.0) == message
                        }
                })
                .map(|write| {
                    (
                        write.get("state").cloned().unwrap_or(Value::Null),
                        false,
                    )
                })
        };
        if let Some((writing_state, from_closed)) = writing {
            let next = parse_value(&with_reply_mode(&to_json(&writing_state), &kind));
            return to_json(&json!({
                "action": "openWindow",
                "state": next,
                "clearClosed": from_closed,
            }));
        }
        let drafts = context_array(context.get("drafts"));
        if let Some(saved) = drafts.iter().find(|draft| {
            field_str(draft, "kind") != "new"
                && field_f64(draft, "message", -2.0) == message
        }) {
            let saved_id = js_string(saved.get("id").unwrap_or(&Value::Null));
            let awaiting = json!({"draftId": saved_id, "kind": kind, "inWindow": true});
            return to_json(&json!({
                "action": "resume",
                "draftId": saved_id,
                "awaiting": awaiting,
            }));
        }
    }
    let awaiting = json!({
        "kind": kind,
        "message": number_value(message),
        "address": field_str(&context, "address"),
        "link": context.get("link").cloned().unwrap_or(Value::Null),
        "selection": field_str(&context, "selection"),
        "origin": context.get("origin").cloned().unwrap_or(Value::Null),
    });
    to_json(&json!({
        "action": "start",
        "awaiting": awaiting,
        "startKind": kind,
    }))
}

pub fn reply_key_kind(
    target: f64,
    default_reply_all: bool,
    other: bool,
    can_reply_all: bool,
) -> String {
    if target == -1.0 {
        return String::new();
    }
    let all = default_reply_all != other;
    if all && can_reply_all {
        "replyAll".into()
    } else {
        "reply".into()
    }
}

pub fn reply_list_kind(target: f64, can_reply_list: bool) -> String {
    if target != -1.0 && can_reply_list {
        "replyList".into()
    } else {
        String::new()
    }
}

pub fn mode_quote_plan(next_json: &str, editor_text: &str) -> String {
    let next = parse_value(next_json);
    let kind = field_str(&next, "kind");
    let quote_kind_name = quote_kind(&kind);
    if !js_truthy(next.get("quoteInText").unwrap_or(&Value::Null)) {
        return to_json(&json!({"action": "keep", "state": next}));
    }
    let placed = next.get("quotePlaced").filter(|value| js_truthy(value));
    let Some(placed) = placed else {
        return to_json(&json!({"action": "keep", "state": next}));
    };
    let placed_kind = field_str(placed, "kind");
    if placed_kind == quote_kind_name
        || (placed_kind == "selection" && is_reply(&kind))
    {
        return to_json(&json!({"action": "keep", "state": next}));
    }
    let text = field_str(placed, "text");
    if !editor_text.ends_with(&text) {
        let cleared = clone_with(&next, |map| {
            set_field(map, "quotePlaced", Value::Null);
        });
        return to_json(&json!({"action": "clearPlaced", "state": cleared}));
    }
    let use_selection_quote =
        is_reply(&kind) && js_truthy(next.get("selectionQuote").unwrap_or(&Value::Null));
    to_json(&json!({
        "action": "replace",
        "state": next,
        "removeLength": text.encode_utf16().count() as f64,
        "quoteKind": quote_kind_name,
        "useSelectionQuote": use_selection_quote,
        "draftId": next.get("draftId").cloned().unwrap_or(Value::Null),
        "message": next.get("message").cloned().unwrap_or(Value::Null),
    }))
}

pub fn plain_text_plan(
    old_state_json: &str,
    next_state_json: &str,
    shown_ids_json: &str,
    pasted_images_json: &str,
) -> String {
    let old = parse_value(old_state_json);
    let next = parse_value(next_state_json);
    let shown: Vec<String> = parse_array(shown_ids_json)
        .iter()
        .map(js_string)
        .collect();
    let pasted = parse_value(pasted_images_json);
    let images: Vec<Value> = recipient_array(&old, "inlineFiles")
        .into_iter()
        .filter(|file| {
            !js_truthy(file.get("original").unwrap_or(&Value::Null))
                && shown.contains(&field_str(file, "contentId"))
        })
        .collect();
    if images.is_empty() {
        return to_json(&json!({
            "changed": false,
            "attachments": next.get("attachments").cloned().unwrap_or(json!([])),
            "nextFilePos": next.get("nextFilePos").cloned().unwrap_or(json!(0)),
        }));
    }
    let mut pos = next_file_position(next_state_json);
    let mut files: Vec<Value> = recipient_array(&next, "attachments");
    for image in &images {
        let number = pos;
        pos += 1;
        let content_id = field_str(image, "contentId");
        let pasted_url = pasted
            .get(&content_id)
            .and_then(|entry| entry.get("sourceUrl"))
            .cloned()
            .unwrap_or(Value::Null);
        let source_url = match image.get("sourceUrl") {
            Some(Value::Null) | None => pasted_url,
            Some(other) => other.clone(),
        };
        if !js_truthy(&source_url) {
            continue;
        }
        let mut map = Map::new();
        set_field(&mut map, "fileId", Value::String(format!("stored:{number}")));
        set_field(&mut map, "name", image.get("name").cloned().unwrap_or(Value::Null));
        set_field(&mut map, "mimeType", image.get("mimeType").cloned().unwrap_or(Value::Null));
        set_field(&mut map, "size", image.get("size").cloned().unwrap_or(Value::Null));
        set_field(&mut map, "sourceUrl", source_url);
        set_field(&mut map, "state", Value::String("adding".into()));
        files.push(object_value(map));
    }
    to_json(&json!({
        "changed": true,
        "attachments": files,
        "nextFilePos": pos,
    }))
}

pub fn draft_file_progress(
    state_json: &str,
    file_id: &str,
    name: &str,
    progress: f64,
) -> String {
    let state = parse_value(state_json);
    if !js_truthy(&state) {
        return to_json(&json!({"changed": false, "state": state}));
    }
    let files = recipient_array(&state, "attachments");
    let Some(at) = files
        .iter()
        .position(|file| field_str(file, "fileId") == file_id && field_str(file, "state") == "adding")
    else {
        return to_json(&json!({"changed": false, "state": state}));
    };
    let updated: Vec<Value> = files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            if index != at {
                return file.clone();
            }
            let mut map = clone_object(file);
            set_field(&mut map, "name", Value::String(name.to_owned()));
            set_field(&mut map, "progress", number_value(progress));
            set_field(&mut map, "zipping", Value::Bool(true));
            object_value(map)
        })
        .collect();
    let next = clone_with(&state, |map| {
        set_field(map, "attachments", Value::Array(updated));
    });
    to_json(&json!({"changed": true, "state": next}))
}

pub fn merge_saved_files(state_json: &str, saved_json: &str) -> String {
    let state = parse_value(state_json);
    let saved = parse_value(saved_json);
    if !js_truthy(&state) {
        return to_json(&state);
    }
    let next = clone_with(&state, |map| {
        for key in ["attachments", "inlineFiles"] {
            match saved.get(key) {
                Some(value) => set_field(map, key, value.clone()),
                None => {
                    map.remove(key);
                }
            }
        }
    });
    to_json(&next)
}

pub fn reply_not_submitting(has_reply: bool, submitting: bool) -> bool {
    has_reply && !submitting
}

pub fn close_reply_state(reply_json: &str, cursor: f64) -> String {
    let reply = parse_value(reply_json);
    if !js_truthy(&reply) {
        return to_json(&json!({"closedReply": Value::Null, "message": -1}));
    }
    let state = clone_with(&reply, |map| {
        set_field(map, "cursor", number_value(cursor));
    });
    let message = state.get("message").cloned().unwrap_or(json!(-1));
    let closed = if empty_state(&to_json(&state)) {
        Value::Null
    } else {
        state
    };
    to_json(&json!({"closedReply": closed, "message": message}))
}

pub fn focus_reply_target(workspace_active: bool, reply_json: &str, editor_length: f64) -> String {
    if !workspace_active {
        return "none".into();
    }
    let reply = parse_value(reply_json);
    let forward = field_str(&reply, "kind") == "forward";
    let recipients_empty = recipient_array(&reply, "recipients").is_empty();
    if forward && recipients_empty && editor_length == 0.0 {
        "to".into()
    } else {
        "body".into()
    }
}

pub fn discard_draft_target(id: &str, reply_draft_id: &str, closed_draft_id: &str) -> String {
    if !id.is_empty() && reply_draft_id == id {
        "reply".into()
    } else if !id.is_empty() && closed_draft_id == id {
        "closed".into()
    } else {
        "saved".into()
    }
}

pub fn thread_change_plan(
    reply_json: &str,
    closed_json: &str,
    thread_messages_json: &str,
    send_records_json: &str,
    current_message: f64,
) -> String {
    let reply = parse_value(reply_json);
    let closed = parse_value(closed_json);
    let close_reply = js_truthy(&reply)
        && !in_thread(
            field_f64(&reply, "message", -1.0),
            current_message,
            thread_messages_json,
            send_records_json,
        );
    let clear_closed = js_truthy(&closed)
        && !in_thread(
            field_f64(&closed, "message", -1.0),
            current_message,
            thread_messages_json,
            send_records_json,
        );
    to_json(&json!({
        "closeReply": close_reply,
        "clearClosed": clear_closed,
    }))
}

pub fn opening_reply_ready(opening_json: &str, thread_id: f64, message: f64) -> bool {
    let opening = parse_value(opening_json);
    js_truthy(&opening)
        && field_f64(&opening, "thread", f64::NAN) == thread_id
        && message >= 0.0
}

pub fn failure_hand(outbox_json: &str, sent_outbox: f64, pending_json: &str) -> String {
    let outbox = parse_array(outbox_json);
    let pending = parse_array(pending_json);
    let item = outbox
        .iter()
        .find(|row| {
            row.get("id").and_then(Value::as_f64) == Some(sent_outbox)
                && field_str(row, "state") == "failed"
        })
        .cloned();
    let Some(item) = item else {
        return to_json(&json!({"queued": false, "pending": pending}));
    };
    let id = item.get("id").cloned().unwrap_or(Value::Null);
    if pending
        .iter()
        .any(|row| js_strict_eq(row.get("id").unwrap_or(&Value::Null), &id))
    {
        return to_json(&json!({"queued": false, "pending": pending}));
    }
    let mut next = pending;
    next.push(item);
    to_json(&json!({"queued": true, "pending": next}))
}

pub fn failure_open(
    outbox_json: &str,
    id: f64,
    pending_json: &str,
    toast_error_visible: bool,
    toast_outbox: f64,
) -> String {
    let outbox = parse_array(outbox_json);
    let item = outbox
        .iter()
        .find(|row| {
            row.get("id").and_then(Value::as_f64) == Some(id)
                && field_str(row, "state") == "failed"
        })
        .cloned();
    let Some(item) = item else {
        return to_json(&json!({
            "found": false,
            "pending": parse_array(pending_json),
            "show": false,
            "closeToast": false,
            "item": Value::Null,
        }));
    };
    let pending: Vec<Value> = parse_array(pending_json)
        .into_iter()
        .filter(|row| row.get("id").and_then(Value::as_f64) != Some(id))
        .collect();
    if toast_error_visible && toast_outbox != id {
        let mut next = vec![item.clone()];
        next.extend(pending);
        return to_json(&json!({
            "found": true,
            "show": false,
            "closeToast": true,
            "item": item,
            "pending": next,
        }));
    }
    to_json(&json!({
        "found": true,
        "show": true,
        "closeToast": false,
        "item": item,
        "pending": pending,
    }))
}

pub fn failure_reopen(outbox_json: &str, toast_outbox: f64) -> String {
    let pending: Vec<Value> = parse_array(outbox_json)
        .into_iter()
        .filter(|row| {
            field_str(row, "state") == "failed"
                && row.get("id").and_then(Value::as_f64) != Some(toast_outbox)
        })
        .collect();
    to_json(&json!({"pending": pending}))
}

pub fn failure_next(can_show: bool, pending_json: &str, toast_error_visible: bool) -> String {
    let pending = parse_array(pending_json);
    if !can_show || pending.is_empty() || toast_error_visible {
        return to_json(&json!({
            "show": false,
            "item": Value::Null,
            "pending": pending,
        }));
    }
    let item = pending[0].clone();
    let rest = pending[1..].to_vec();
    to_json(&json!({
        "show": true,
        "item": item,
        "pending": rest,
    }))
}

pub fn failure_refresh_plan(
    outbox_json: &str,
    previous_json: &str,
    pending_json: &str,
    tracked_ids_json: &str,
    sending_or_quitting: bool,
    toast_error_visible: bool,
    toast_outbox: f64,
) -> String {
    let lists = parse_value(&failure_lists(
        outbox_json,
        previous_json,
        pending_json,
        tracked_ids_json,
    ));
    let fresh = lists
        .get("fresh")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let previous = lists.get("previous").cloned().unwrap_or(json!([]));
    let pending = lists.get("pending").cloned().unwrap_or(json!([]));
    let stop_quit = !fresh.is_empty() && sending_or_quitting;
    let previous_has_outbox = previous
        .as_array()
        .is_some_and(|entries| entries.iter().any(|id| id.as_f64() == Some(toast_outbox)));
    let close_toast =
        toast_error_visible && toast_outbox >= 0.0 && !previous_has_outbox;
    to_json(&json!({
        "previous": previous,
        "pending": pending,
        "stopQuit": stop_quit,
        "closeToast": close_toast,
    }))
}

pub fn sent_plan(record_json: &str, stage_present: bool) -> String {
    let record = parse_value(record_json);
    if !js_truthy(&record) {
        return to_json(&json!({"action": "ignore"}));
    }
    if js_truthy(record.get("undoing").unwrap_or(&Value::Null)) {
        return to_json(&json!({"action": "wait", "leave": false}));
    }
    let mode = field_str(&record, "mode");
    if mode == "now" && stage_present {
        return to_json(&json!({"action": "wait", "leave": false}));
    }
    let archive = record
        .get("options")
        .and_then(|options| options.get("archive"))
        .map(js_truthy)
        .unwrap_or(false);
    let thread = record.get("thread").cloned().unwrap_or(Value::Null);
    let undo_ms = field_i64(&record, "undoMs", 0);
    let (show_toast, mark) = if mode == "later" {
        ("later", "")
    } else if undo_ms == 0 {
        ("sending", "sending")
    } else {
        ("pill", "pending")
    };
    to_json(&json!({
        "action": "show",
        "leave": true,
        "archive": archive,
        "thread": thread,
        "showToast": show_toast,
        "mark": mark,
    }))
}

pub fn send_blocked(file_status_text: &str, submitting: bool, has_account: bool, locked: bool) -> bool {
    !file_status_text.is_empty() || submitting || !has_account || locked
}

pub fn send_undo_plan(at_present: bool, undo_seconds: f64, origin: &str, motion_scale: f64) -> String {
    if at_present {
        "null".into()
    } else {
        undo_ms(undo_seconds, origin, motion_scale).to_string()
    }
}

pub fn restore_send_plan(record_json: &str) -> String {
    let record = parse_value(record_json);
    let state = record.get("state").cloned().unwrap_or(Value::Null);
    let archived = js_truthy(record.get("archived").unwrap_or(&Value::Null));
    if archived && is_reply(&field_str(&state, "kind")) {
        return to_json(&json!({"action": "waitReply", "state": state}));
    }
    to_json(&json!({"action": "restore", "state": state}))
}

pub fn resume_send_plan(
    reply_key: f64,
    record_key: f64,
    reply_message: f64,
    thread_messages_json: &str,
    send_records_json: &str,
    current_message: f64,
) -> String {
    if reply_key != record_key {
        return "none".into();
    }
    if in_thread(
        reply_message,
        current_message,
        thread_messages_json,
        send_records_json,
    ) {
        "focus".into()
    } else {
        "close".into()
    }
}

pub fn undo_plan(
    record_json: &str,
    draft_json: &str,
    via: &str,
    next_key: i64,
    stage_present: bool,
) -> String {
    let record = parse_value(record_json);
    let record_truthy = js_truthy(&record);
    let wrapped = json!({"state": record.get("state").cloned().unwrap_or(Value::Null)});
    let state = parse_value(&on_undone_state(&to_json(&wrapped), draft_json, next_key));
    let draft = parse_value(draft_json);
    let has_record_state = record
        .get("state")
        .is_some_and(|state| js_truthy(state));
    let draft_id_empty = draft
        .get("draftId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .is_empty();
    let next_key_increment = !has_record_state && draft_id_empty;
    let unfolds = unfolds_record(stage_present, record_json, via);
    let archive_undone = record_truthy && js_truthy(record.get("archived").unwrap_or(&Value::Null));
    let archive_thread = record.get("thread").cloned().unwrap_or(Value::Null);
    let mut action = "restore";
    let mut release = record_truthy;
    if via == "delete" {
        action = "discard";
    } else {
        let detached = js_truthy(record.get("detached").unwrap_or(&Value::Null));
        if record_truthy && !detached {
            action = "resume";
        } else if unfolds {
            action = "waitUnfold";
            release = false;
        } else if archive_undone && is_reply(&field_str(&state, "kind")) {
            action = "waitThread";
        }
    }
    to_json(&json!({
        "state": state,
        "nextKeyIncrement": next_key_increment,
        "closeToasts": !unfolds,
        "archiveUndone": archive_undone,
        "archiveThread": archive_thread,
        "stopQuit": via != "delete",
        "release": release,
        "action": action,
    }))
}

pub fn state_account_missing(state_json: &str, accounts_json: &str) -> bool {
    let state = parse_value(state_json);
    if !js_truthy(&state) {
        return false;
    }
    let accounts = parse_array(accounts_json);
    let exists = state.get("account").is_some_and(|account| {
        account.as_f64().is_some() && account_value(Some(account), &accounts).is_some()
    });
    !exists
}

pub fn complete_recipients_should_commit(recipients_json: &str) -> bool {
    let recipients = parse_array(recipients_json);
    !recipients.is_empty()
        && recipients
            .iter()
            .all(|recipient| !js_truthy(recipient.get("invalid").unwrap_or(&Value::Null)))
}

pub fn suggest_input(state_json: &str, text: &str) -> String {
    let state = parse_value(state_json);
    if !js_truthy(&state) || text.trim().is_empty() {
        return to_json(&json!({"ok": false, "query": text, "emails": []}));
    }
    let emails: Vec<Value> = recipient_array(&state, "recipients")
        .iter()
        .map(|recipient| recipient.get("email").cloned().unwrap_or(Value::Null))
        .collect();
    to_json(&json!({"ok": true, "query": text, "emails": emails}))
}

pub fn answer_needs_selection(has_selection_of: bool, reply_json: &str, message: f64) -> bool {
    if !has_selection_of {
        return false;
    }
    let reply = parse_value(reply_json);
    !(js_truthy(&reply) && field_f64(&reply, "message", f64::NAN) == message)
}

pub fn subject_of(state_json: &str) -> String {
    let state = parse_value(state_json);
    field_str(&state, "subject").trim().to_owned()
}

pub fn quit_dialog_state(waiting: f64, failed: f64, offline: bool) -> String {
    let messages = waiting as i64 + failed as i64;
    to_json(&json!({
        "messages": messages,
        "canSendNow": !offline && waiting > 0.0,
    }))
}

pub fn quit_send_now_plan(can_send_now: bool, outbox_json: &str) -> String {
    if !can_send_now {
        return to_json(&json!({"action": "quit", "failures": []}));
    }
    let failures: Vec<Value> = parse_array(outbox_json)
        .into_iter()
        .filter(|row| field_str(row, "state") == "failed")
        .map(|row| row.get("id").cloned().unwrap_or(Value::Null))
        .collect();
    to_json(&json!({"action": "send", "failures": failures}))
}

pub fn refused_reject_dialog(
    dialog_visible: bool,
    dialog_busy: bool,
    outbox_len: f64,
    unacked_waiting: f64,
) -> bool {
    dialog_visible && !dialog_busy && outbox_len + unacked_waiting == 0.0
}

pub fn undo_failed_window(window_outboxes_json: &str, outbox: f64) -> i32 {
    parse_array(window_outboxes_json)
        .iter()
        .position(|entry| entry.as_f64() == Some(outbox))
        .map(|index| index as i32)
        .unwrap_or(-1)
}

pub fn attached_awaiting(awaiting_json: &str, message: f64) -> String {
    let awaiting = parse_value(awaiting_json);
    if !js_truthy(&awaiting)
        || awaiting.get("attachedMessage").and_then(Value::as_f64) != Some(message)
    {
        return to_json(&json!({"match": false, "inWindow": false}));
    }
    to_json(&json!({
        "match": true,
        "inWindow": js_truthy(awaiting.get("inWindow").unwrap_or(&Value::Null)),
    }))
}

pub fn toast_wait_decision(visible: bool, closing: bool, error: bool, tone: &str) -> bool {
    visible && (closing || (tone != "error" && error))
}

pub fn pill_accept(has_pill: bool, target: &str) -> bool {
    has_pill && matches!(target, "pending" | "sending" | "queued" | "failed" | "delivered")
}

pub fn pill_counts(undo_ms_value: f64, target: &str) -> bool {
    undo_ms_value > 0.0 && target == "pending"
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: i64, address: &str) -> Value {
        json!({
            "id": id,
            "name": "Work",
            "address": address,
            "tone": 2,
            "addresses": [
                {"address": address, "name": "Me", "own": true, "signature": null, "forNew": true},
                {"address": "alias@example.com", "name": "Alias", "own": false,
                 "signature": {"stored": {"v": 1}, "forNew": true, "forReplies": true, "aboveQuote": false}}
            ],
        })
    }

    #[test]
    fn mailto_decodes_the_rfc_fields_and_keeps_bad_escapes() {
        let only = mailto_fields("mailto:lina@example.com");
        assert_eq!(only, MailtoFields {
            to: "lina@example.com".into(), cc: "".into(), bcc: "".into(),
            subject: "".into(), body: "".into(),
        });
        let fields = mailto_fields("MAILTO:Lina%20Haddad%20%3Clina@example.com%3E,omar@example.com?CC=sara@example.com&cc=dana@example.com&bcc=me@example.com&subject=Dinner%20Thursday%3F&body=Line%201%0D%0ALine%202&subject=ignored&x-other=1");
        assert_eq!(fields.to, "Lina Haddad <lina@example.com>,omar@example.com");
        assert_eq!(fields.cc, "sara@example.com, dana@example.com");
        assert_eq!(fields.bcc, "me@example.com");
        assert_eq!(fields.subject, "Dinner Thursday?");
        assert_eq!(fields.body, "Line 1\nLine 2");
        let bad = mailto_fields("mailto:%E0%A4%A?subject=%zz&body&=x&&__proto__=1&constructor=2");
        assert_eq!(bad.to, "%E0%A4%A");
        assert_eq!(bad.subject, "%zz");
        assert_eq!(bad.body, "");
        assert_eq!(mailto_fields("mailto:"), MailtoFields::default());
    }

    #[test]
    fn mailto_fields_keep_key_order_for_qml_string_compare() {
        assert_eq!(
            mailto_fields_json("mailto:lina@example.com"),
            r#"{"to":"lina@example.com","cc":"","bcc":"","subject":"","body":""}"#
        );
    }

    #[test]
    fn senders_are_account_addresses_then_aliases() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let list = sender_list(&accounts);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["address"], "me@example.com");
        assert_eq!(list[1]["address"], "alias@example.com");
        assert_eq!(list[1]["account"], 4);
        assert_eq!(list[0]["tone"], 2);
        let state = json!({"account": 4, "from": "ALIAS@example.com"});
        let sender = parse_value(&sender_of(&state.to_string(), &accounts));
        assert_eq!(sender["address"], "alias@example.com");
        let state = json!({"account": 4, "from": "missing@example.com"});
        let sender = parse_value(&sender_of(&state.to_string(), &accounts));
        assert_eq!(sender["address"], "me@example.com");
        let missing = json!({"account": 9});
        assert_eq!(sender_of(&missing.to_string(), &accounts), "null");
    }

    #[test]
    fn available_sender_clears_a_missing_account() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let state = json!({"account": 4, "kind": "new"});
        assert_eq!(parse_value(&with_available_sender(&state.to_string(), &accounts)), state);
        let gone = json!({"account": 9, "kind": "new"});
        let cleared = parse_value(&with_available_sender(&gone.to_string(), &accounts));
        assert_eq!(cleared["account"], -1);
        let none = json!({"account": -1});
        assert_eq!(parse_value(&with_available_sender(&none.to_string(), &accounts)), none);
    }

    #[test]
    fn threads_resolve_pending_ids_through_send_records() {
        let messages = "[10,11]";
        assert!(in_thread(10.0, 10.0, messages, "[]"));
        assert!(!in_thread(12.0, 10.0, messages, "[]"));
        let records = json!([{"outbox": 5, "copyId": 11}]).to_string();
        let records_absent = "[]";
        let resolved = resolve_id(-6.0, &parse_array(&records));
        assert_eq!(resolved, 11.0);
        assert!(in_thread(-6.0, 10.0, messages, &records));
        assert!(!in_thread(-6.0, 10.0, messages, records_absent));
        // No list: the newest Message alone is the thread.
        assert!(in_thread(7.0, 7.0, "[]", "[]"));
        assert!(!in_thread(-1.0, -1.0, "[]", "[]"));
    }

    #[test]
    fn composition_basics_and_mode_switch_keep_hand_edits() {
        let state = json!({
            "kind": "reply",
            "message": 7,
            "account": 2,
            "subject": "Re: Plan",
            "subjects": {"reply": "Re: Plan", "forward": "Fwd: Plan"},
            "replies": {
                "reply": [{"name": "Lina", "email": "lina@example.com", "field": "to"}],
                "replyAll": [
                    {"name": "Lina", "email": "lina@example.com", "field": "to"},
                    {"name": "Omar", "email": "omar@example.com", "field": "cc"}
                ],
                "replyList": []
            },
            "recipients": [{"name": "Lina", "email": "lina@example.com", "field": "to"}],
            "attachments": [{"name": "own.txt"}],
            "originalFiles": [{"name": "a.pdf", "mimeType": "application/pdf", "size": 5, "sourceUrl": "file:///a.pdf"}],
            "loading": "files",
            "nextFilePos": 3
        });
        assert!(is_reply("replyAll"));
        assert!(!is_reply("forward"));
        assert_eq!(key_of(&state.to_string()), "reply:7");
        assert_eq!(title_key(&state.to_string()), "reply");
        assert!(empty_state(&json!({
            "kind": "reply",
            "replies": state["replies"],
            "recipients": state["replies"]["reply"],
            "subject": "Re: Plan",
            "text": ""
        }).to_string()));
        let forward = parse_value(&with_reply_mode(&state.to_string(), "forward"));
        assert_eq!(forward["kind"], "forward");
        assert_eq!(forward["subject"], "Fwd: Plan");
        assert_eq!(forward["loading"], "files");
        assert_eq!(forward["originalError"], "");
        assert_eq!(forward["recipients"].as_array().unwrap().len(), 0);
        assert_eq!(forward["attachments"].as_array().unwrap().len(), 2);
        assert_eq!(forward["attachments"][1]["forwarded"], true);
        assert_eq!(forward["nextFilePos"], 4);
        let back = parse_value(&with_reply_mode(&forward.to_string(), "reply"));
        assert_eq!(back["recipients"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn subject_modes_strip_one_prefix_and_keep_edited_words() {
        let state = json!({
            "kind": "reply", "subject": "Re: Re: Hello",
            "subjects": {"reply": "Re: Hello", "forward": "Fwd: Hello"}
        });
        assert_eq!(mode_subject(&state.to_string(), "forward"), "Fwd: Re: Hello");
        let state = json!({"kind":"reply","subject":"The numbers",
            "subjects":{"reply":"Re: Hello","forward":"Fwd: Hello"}});
        assert_eq!(mode_subject(&state.to_string(), "forward"), "Fwd: The numbers");
        let state = json!({"kind":"reply","subject":"Your receipt",
            "subjects":{"reply":"Re: Hello","forward":"Fwd: Hello"}});
        assert_eq!(mode_subject(&state.to_string(), "forward"), "Fwd: Your receipt");
    }

    #[test]
    fn signatures_follow_the_sender_and_legacy_suffixes() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let state = json!({
            "account": 4, "kind": "new", "text": "Hello\n\nSig",
            "signature": {"suffix": "\n\nSig"}
        });
        assert_eq!(typed_text(&state.to_string()), "Hello");
        assert_eq!(parse_value(&signature_for(&json!({"account": 4, "kind": "new", "from": "alias@example.com"}).to_string(), &accounts))["address"], "alias@example.com");
        assert_eq!(signature_for(&state.to_string(), &accounts), "null");
        let with = parse_value(&with_signature(&json!({"account": 4, "kind": "reply", "from": "alias@example.com", "text": ""}).to_string(), &accounts));
        assert_eq!(with["signature"]["block"], true);
        assert_eq!(with["signature"]["below"], true);
        assert_eq!(parse_value(&block_of(&with.to_string()))["address"], "alias@example.com");
        let use_ = parse_value(&signature_use(&with.to_string()));
        assert_eq!(use_["below"], true);
        assert!(use_.get("stored").is_some());
        let plan = parse_value(&signature_swap_plan(
            &json!({"account": 4, "kind": "reply", "signature": {"block": false, "suffix": "\n\nSig"}, "text": "Hi\n\nSig"}).to_string(),
            "Hi\n\nSig", &accounts));
        assert_eq!(plan["action"], "remove");
        assert_eq!(plan["suffixLength"], 5);
        let locked = parse_value(&signature_swap_plan(
            &json!({"account": 4, "kind": "reply", "signature": {"block": false, "suffix": "\n\nSig"}, "text": "Changed\n\nSig"}).to_string(),
            "Changed\n\nSig changed", &accounts));
        assert_eq!(locked["action"], "lock");
        assert_eq!(locked["state"]["signatureOff"], true);
    }

    #[test]
    fn signature_refresh_updates_only_open_blocks_and_edit_target_names() {
        let old = json!([account(4, "me@example.com")]).to_string();
        let state = json!({"account":4,"kind":"reply","from":"alias@example.com",
            "signature":{"address":"alias@example.com","block":true,"below":true,"stored":{"v":1}}});
        assert_eq!(signature_refresh(&state.to_string(), &old), "null");
        let mut accounts = json!([account(4, "me@example.com")]);
        accounts[0]["addresses"][1]["signature"]["stored"] = json!({"v": 2});
        let refreshed = parse_value(&signature_refresh(&state.to_string(), &accounts.to_string()));
        assert_eq!(refreshed["signature"]["stored"]["v"], 2);
        let target = parse_value(&signature_edit_target(&state.to_string(), &accounts.to_string()));
        assert_eq!(target["name"], "Alias");
        assert_eq!(target["account"], 4);
    }

    #[test]
    fn snippets_fill_values_and_rows_from_text_or_subject() {
        let state = json!({"account":4,"recipients":[{"field":"to","name":"Lina Haddad","email":"lina@example.com"}]});
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let values = parse_value(&snippet_values(&state.to_string(), &accounts, "2 December 2026"));
        assert_eq!(values["first_name"], "Lina");
        assert_eq!(values["name"], "Lina Haddad");
        assert_eq!(values["email"], "lina@example.com");
        assert_eq!(values["my_name"], "Me");
        assert_eq!(values["date"], "2 December 2026");
        let rows = parse_array(&snippet_rows(
            r#"[{"name":"Hi","subject":" Hello ","text":"ignored"},{"name":"Text","subject":"","text":"\n First line\nSecond"}]"#));
        assert_eq!(rows[0]["hint"], "Hello");
        assert_eq!(rows[1]["hint"], "First line");
        assert_eq!(parse_snippets("not json"), "[]");
    }

    #[test]
    fn recipient_edits_and_forwarded_files() {
        let state = json!({"recipients":[{"name":"A","email":"a@example.com","field":"to"}],"editedEmails":[]});
        let edited = parse_value(&edit_recipients(
            &state.to_string(),
            r#"[{"name":"A","email":"A@example.com","invalid":false}]"#,
            "cc", -1));
        assert_eq!(edited["recipients"][0]["field"], "cc");
        assert_eq!(edited["editedEmails"][0], "a@example.com");
        let removed = parse_value(&edit_recipients(&edited.to_string(), "[]", "to", 0));
        assert!(removed["recipients"].as_array().unwrap().is_empty());
        assert!(removed["editedEmails"].as_array().unwrap().contains(&json!("a@example.com")));

        let next = parse_value(&moved_state(
            &json!({"kind":"reply","editedEmails":["manual@example.com"],"recipients":[
                {"email":"manual@example.com","field":"to"},
                {"email":"auto@example.com","field":"to"}],
                "attachments":[{"name":"old","forwarded":true},{"name":"mine"}],"inlineFiles":[{"name":"img","original":true}],
                "nextOriginalPos": 1000005}).to_string(),
            r#"{"message":8,"account":3,"reply":[],"replyAll":[{"email":"auto@example.com"}],
                "replyList":[],"replySubject":"Re: Next","forwardSubject":"Fwd: Next",
                "inBcc":false,"loading":"files"}"#));
        assert_eq!(next["message"], 8);
        assert_eq!(next["account"], json!(3));
        assert_eq!(next["recipients"].as_array().unwrap().len(), 1);
        assert_eq!(next["recipients"][0]["email"], "manual@example.com");
        assert_eq!(next["subject"], "Re: Next");
        assert!(next.get("originalFiles").is_none());
        assert_eq!(next["attachments"].as_array().unwrap().len(), 1);
        assert_eq!(next["nextOriginalPos"], 1000005);
        let undo = parse_value(&move_reply_undo_state(
            &json!({"attachments":[{"name":"new"}],"inlineFiles":[{"name":"pasted"}]}).to_string(),
            &json!({"attachments":[{"name":"orig","forwarded":true}],"inlineFiles":[{"name":"img","original":true}],
                    "message":7,"kind":"reply","recipients":[],"editedEmails":[],"replies":{},
                    "subjects":{},"subject":"Re: Old","account":2,"loading":"files","originalError":"",
                    "originalFiles":[]}).to_string()));
        assert_eq!(undo["message"], 7);
        assert_eq!(undo["attachments"][0]["name"], "orig");
        assert_eq!(undo["attachments"][1]["name"], "new");
        assert_eq!(undo["inlineFiles"][1]["name"], "pasted");
    }

    #[test]
    fn inline_images_positions_and_original_status() {
        let state = json!({
            "kind":"reply","message":4,"loading":"body","originalFiles":null,
            "inlineFiles":[{"fileId":"stored:2","contentId":"a","original":true},
                           {"contentId":"b"}],
            "attachments":[{"fileId":"stored:5"}],"nextFilePos":1,"nextOriginalPos":1000000
        });
        assert_eq!(next_file_position(&state.to_string()), 6);
        assert_eq!(next_original_position(&state.to_string()), 1000000);
        assert!(needs_original(&state.to_string()));
        assert_eq!(original_status(&state.to_string()), "downloading");
        assert_eq!(can_unfold(&state.to_string()), true);
        let with = parse_value(&with_inline(
            &state.to_string(),
            r#"["b","c"]"#,
            r#"{"c":{"name":"cat.png","sourceUrl":"file:///c"}}"#));
        assert_eq!(with["inlineFiles"].as_array().unwrap().len(), 3);
        assert_eq!(with["inlineFiles"][2]["fileId"], "stored:6");
        assert_eq!(with["inlineFiles"][2]["state"], "adding");
        assert_eq!(with["nextFilePos"], 7);
        assert_eq!(inline_ids(&json!({"inlineFiles":[{"contentId":"a"}]}).to_string()), r#"[{"contentId":"a"}]"#);
        let forward = json!({"kind":"forward","message":4,"loading":"files","originalError":"Could not add"});
        assert_eq!(original_status(&forward.to_string()), "error:Could not add");
    }

    #[test]
    fn file_status_order_size_and_gmail_policy() {
        let state = json!({"kind":"new","account":1,"attachments":[{"name":"a.txt","size":1,"state":"adding"}]});
        let account = json!({"id":1,"server":"smtp.example.com","provider":"imap"});
        assert_eq!(parse_value(&file_status(&state.to_string(), &account.to_string(), 25))["kind"], "adding");
        let state = json!({"kind":"new","account":1,"attachments":[{"name":"a.txt","size":3,"state":"ready"}]});
        assert_eq!(parse_value(&file_status(&state.to_string(), &account.to_string(), 25))["kind"], "none");
        let state = json!({"kind":"new","account":1,"attachments":[{"name":"setup.exe","size":1,"state":"ready"}]});
        let gmail = json!({"id":1,"server":"smtp.gmail.com","provider":"google"});
        assert_eq!(parse_value(&file_status(&state.to_string(), &gmail.to_string(), 25))["kind"], "gmailBlocked");
        assert_eq!(parse_value(&file_status(&state.to_string(), &account.to_string(), 25))["kind"], "none");
        let state = json!({"kind":"new","account":1,"attachments":[{"name":"big.bin","size":1000000,"state":"ready"}]});
        let too_large = parse_value(&file_status(&state.to_string(), &account.to_string(), 1));
        assert_eq!(too_large["kind"], "tooLarge");
        assert_eq!(too_large["limit"], 1);
        let unreadable = json!({"kind":"new","attachments":[{"name":"folder","state":"unreadable","reason":"too big"}]});
        let status = parse_value(&file_status(&unreadable.to_string(), "null", 25));
        assert_eq!(status["kind"], "unreadableReason");
        assert_eq!(status["name"], "folder");
        let state = json!({"kind":"reply","message":2,"loading":"body"});
        assert_eq!(parse_value(&file_status(&state.to_string(), "null", 25))["kind"], "downloading");
    }

    #[test]
    fn file_add_dedupe_remove_and_names() {
        assert_eq!(file_name("file:///home/A%20B.pdf"), "A B.pdf");
        assert_eq!(file_name("file:///home/%zz"), "%zz");
        let state = json!({"attachments":[{"fileId":"stored:2","name":"old","sourceUrl":"file:///old"}],"nextFilePos":3});
        let plan = parse_value(&add_files_plan(
            &state.to_string(),
            r#"["file:///new%20file.txt","file:///old","https://x","file:///new%20file.txt"]"#));
        assert_eq!(plan["changed"], true);
        assert_eq!(plan["nextFilePos"], 4);
        assert_eq!(plan["attachments"].as_array().unwrap().len(), 2);
        assert_eq!(plan["attachments"][1]["name"], "new file.txt");
        assert_eq!(plan["duplicates"].as_array().unwrap().len(), 2);
        assert_eq!(plan["duplicates"][0]["index"], 0);
        let removed = parse_value(&remove_file_plan(&state.to_string(), 0));
        assert_eq!(removed["attachments"].as_array().unwrap().len(), 0);
        assert_eq!(removed["nextFilePos"], 3);
    }

    #[test]
    fn draft_selectors_filter_windows_sends_and_copies() {
        let drafts = json!([
            {"id":"d1","kind":"reply","message":-6,"snippet":"hi","to":["Lina"],"updated":5,"account":1},
            {"id":"d2","kind":"new","message":-1,"snippet":"new","updated":6}
        ]).to_string();
        let records = json!([{"outbox":5,"copyId":11,"draftId":"dx"}]).to_string();
        let stored = parse_value(&stored_reply(false, &drafts, "[11]", "[]", &records, 11.0));
        assert_eq!(stored["id"], "d1");
        assert_eq!(stored_reply(true, &drafts, "[11]", "[]", &records, 11.0), "null");
        assert_eq!(stored_reply(false, &drafts, "[11]", r#"[{"draftId":"d1"}]"#, &records, 11.0), "null");
        let records_draft = json!([{"outbox":5,"copyId":11,"draftId":"d1"}]).to_string();
        assert_eq!(stored_reply(false, &drafts, "[11]", "[]", &records_draft, 11.0), "null");
        let keys = parse_value(&shown_draft_keys(&drafts, r#"[{"draftId":"d9"}]"#, "[11]", &records, 11.0));
        assert_eq!(keys, json!(["d1", "d9"]));
        assert_eq!(saved_draft("d1", &drafts) != "null", true);
        assert_eq!(saved_draft("", &drafts), "null");
        assert!(covers_draft(r#"{"draft":true,"draft_key":"d1"}"#, r#"["d1"]"#));
        assert!(!holds_draft(r#"{"draft":true,"draft_key":7}"#, r#"[{"draftId":7}]"#));
        assert!(!holds_draft(r#"{"draft":true,"draft_key":7}"#, r#"[{"draftId":"7"}]"#));
        assert!(holds_draft(r#"{"draft":true,"draft_key":"7"}"#, r#"[{"draftId":7}]"#));
    }

    #[test]
    fn reply_line_and_open_line_use_local_then_stored_draft() {
        let drafts = json!([{"id":"d1","updated":5}]).to_string();
        let closed = json!({"message":7,"kind":"reply","text":"Hi","draftId":"d1",
            "recipients":[{"name":"Lina","field":"to"},{"name":"Bcc","field":"bcc"}]});
        let line = parse_value(&reply_line(false, &closed.to_string(), "null", &drafts, "[7]", "[]", 7.0));
        assert_eq!(line["to"], json!(["Lina"]));
        assert_eq!(line["saved"], json!(5));
        let stored = json!({"id":"d1","kind":"reply","message":7,"snippet":"soon","to":["Omar"],"updated":9});
        let plan = parse_value(&open_line_plan("null", &stored.to_string(), "[7]", "[]", 7.0));
        assert_eq!(plan["action"], "openStored");
        assert_eq!(plan["kind"], "reply");
        let discard = parse_value(&discard_line_plan(&closed.to_string(), "null", "[7]", "[]", 7.0));
        assert_eq!(discard["action"], "closed");
        assert_eq!(reply_line(false, "null", "null", &drafts, "[7]", "[]", 7.0), "null");
    }

    #[test]
    fn edit_discard_and_awaiting_plans() {
        let drafts = json!([{"id":"d1","updated":5}]).to_string();
        let message = json!({"id":9,"draft_key":"d1"});
        let plan = parse_value(&edit_draft_plan(&message.to_string(), &drafts, true));
        assert_eq!(plan["action"], "resume");
        assert_eq!(plan["awaiting"], json!({"draftId":"d1","inWindow":true}));
        let server = json!({"id":9,"draft_key":"missing"});
        let plan = parse_value(&edit_draft_plan(&server.to_string(), &drafts, false));
        assert_eq!(plan["action"], "openServer");
        assert_eq!(plan["setAwaiting"], false);
        let plan = parse_value(&discard_draft_message_plan(&server.to_string(), &drafts, "[]"));
        assert_eq!(plan["action"], "openServer");
        assert_eq!(plan["markId"], "9");
        let plan = parse_value(&discard_draft_message_plan(&server.to_string(), &drafts, r#"["9"]"#));
        assert_eq!(plan["action"], "ignore");
        let plan = parse_value(&discard_saved_plan("d1", r#"["d1"]"#, false));
        assert_eq!(plan["action"], "ignore");
        let plan = parse_value(&discard_saved_plan("d1", "[]", true));
        assert_eq!(plan["mark"], false);
        let taken = parse_value(&take_discarding("d1", r#"["d1","d2"]"#));
        assert_eq!(taken["found"], true);
        assert_eq!(taken["remaining"], json!(["d2"]));
        assert_eq!(awaits(r#"{"draftId":"d1"}"#, "d1"), true);
        assert_eq!(awaits(r#"{"serverMessage":9}"#, "9"), true);
        assert_eq!(awaits("null", "9"), false);
    }

    #[test]
    fn versions_and_submit_plan_respect_account_and_remove() {
        let versions = json!({"d1": 2}).to_string();
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let state = json!({"draftId":"d1","account":4,"revision":1});
        assert_eq!(revision(&state.to_string(), &versions), 2.0);
        let plan = parse_value(&submit_plan(&state.to_string(), false, &versions, &accounts));
        assert_eq!(plan["action"], "save");
        assert_eq!(plan["version"], 3.0);
        assert_eq!(plan["versions"]["d1"], 3.0);
        let missing = json!({"draftId":"d2","account":9});
        let blocked = parse_value(&submit_plan(&missing.to_string(), false, "{}", &accounts));
        assert_eq!(blocked["action"], "none");
        assert_eq!(blocked["version"], 0.0);
        let remove = parse_value(&submit_plan(
            &json!({"draftId":"d3","account":9,"revision":0}).to_string(), true, "{}", &accounts));
        assert_eq!(remove["action"], "none");
        let remove = parse_value(&submit_plan(
            &json!({"draftId":"d3","account":9,"revision":1}).to_string(), true, "{}", &accounts));
        assert_eq!(remove["action"], "discard");
    }

    #[test]
    fn send_inputs_and_requests_keep_the_composer_contract() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let state = json!({
            "draftId":"d1","kind":"reply","account":4,"message":7,
            "from":"alias@example.com",
            "recipients":[{"name":"Lina","email":"lina@example.com","field":"to"}],
            "subject":"Re: Plan","text":"Hi","html":"<p>Hi</p>","plain":false,
            "signature":{"block":true,"stored":{"v":1},"below":true},
            "quoteInText":false,"inlineFiles":[{"contentId":"cid1","original":true}],
            "attachments":[{"name":"a.txt","size":4}],
            "originalFiles":[],"loading":"nothing"
        });
        let input = parse_value(&send_check_input(&state.to_string(), r#"["example.com"]"#));
        assert_eq!(input["files"], 1);
        assert_eq!(input["inBcc"], false);
        assert_eq!(input["internal"], json!(["example.com"]));
        assert_eq!(input["signature"]["stored"]["v"], 1);
        let request = parse_value(&send_request(&state.to_string(), &accounts, -1.0, "", false, 5940.0));
        assert_eq!(request["from"], "alias@example.com");
        assert_eq!(request["filesAdded"], true);
        assert_eq!(request["undoMs"], 5940);
        assert_eq!(request["at"], Value::Null);
        assert_eq!(request["signature"]["below"], true);
        let request = parse_value(&send_request(&state.to_string(), &accounts, 1800000000.9, "1800000060", true, -1.0));
        assert_eq!(request["at"], 1800000000);
        assert_eq!(request["remindAt"], 1800000060);
        assert_eq!(request["cancelOnReply"], true);
        assert_eq!(request["undoMs"], Value::Null);
        assert_eq!(fold_ms("sheet", 1.0), 940);
        assert_eq!(fold_ms("sheet", 0.0), 470);
        assert_eq!(fold_ms("window", 1.0), 0);
        assert_eq!(undo_ms(5.0, "reply", 1.0), 5940);
        assert_eq!(undo_ms(0.0, "reply", 1.0), 0);
        assert_eq!(parse_value(&watch_values(59_000.0, true, true))["remindAt"], 59);
        assert_eq!(parse_value(&watch_values(-1.0, true, false))["cancelOnReply"], false);
    }

    #[test]
    fn modes_offer_reply_all_and_list_and_block_forward() {
        let state = json!({
            "kind":"reply","message":7,
            "replies":{
                "reply":[{"email":"lina@example.com"}],
                "replyAll":[{"email":"lina@example.com"},{"email":"omar@example.com"}],
                "replyList":[{"email":"list@example.com"}]
            }
        });
        let labels = json!({"reply":"Reply","replyAll":"Reply all","replyList":"Reply to list","forward":"Forward"});
        let modes = parse_array(&modes_of(&state.to_string(), "", &labels.to_string()));
        assert_eq!(modes.iter().map(|m| m["value"].as_str().unwrap()).collect::<Vec<_>>(),
                   vec!["reply", "replyAll", "replyList", "forward"]);
        assert_eq!(modes[3]["disabled"], false);
        let blocked = parse_array(&modes_of(&state.to_string(), "Wait", &labels.to_string()));
        assert_eq!(blocked[3]["disabled"], true);
        assert_eq!(blocked[3]["reason"], "Wait");
        let forward = json!({"kind":"forward","message":7,"replies":{"reply":[]}});
        let modes = parse_array(&modes_of(&forward.to_string(), "Wait", &labels.to_string()));
        assert_eq!(modes[0]["disabled"], Value::Null);
        assert_eq!(modes[1]["value"], "forward");
        assert_eq!(modes[1]["disabled"], false);
        assert_eq!(modes_of("null", "", "{}"), "[]");
    }

    #[test]
    fn start_and_attach_states_construct_the_composer_data() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let awaiting = json!({"kind":"reply","message":7,"address":"","link":null,
            "selection":"hi","origin":{"account":"me@example.com","thread":3}});
        let started = json!({
            "kind":"reply","message":7,"account":4,"from":"alias@example.com",
            "reply":[{"name":"Lina","email":"lina@example.com","field":"to"}],
            "replyAll":[{"name":"Omar","email":"omar@example.com","field":"cc"}],
            "replyList":[],"subject":"Re: Plan","replySubject":"Re: Plan","forwardSubject":"Fwd: Plan",
            "inBcc":false,"loading":"files"
        });
        let context = json!({
            "accountsJson": accounts, "lastFrom": "me@example.com", "threadAccount": "me@example.com",
            "threadId": 3, "key": 5, "draftId": "new1", "plainDefault": false
        });
        let plan = parse_value(&started_plan(&awaiting.to_string(), &started.to_string(), &context.to_string()));
        assert_eq!(plan["action"], "show");
        assert_eq!(plan["quoteSelection"], true);
        let state = &plan["state"];
        assert_eq!(state["account"], json!(4));
        assert_eq!(state["from"], "alias@example.com");
        assert_eq!(state["thread"], json!(3));
        assert_eq!(state["inWindow"], true);
        assert_eq!(state["recipients"].as_array().unwrap().len(), 1);
        assert_eq!(state["loading"], "files");
        let started_attached = parse_value(&attached_state(
            r#"{"account":4,"from":"me@example.com","subject":"Fwd: Plan","file":{"name":"a.eml","size":2}}"#,
            7.0, true, 2, "d2", false));
        assert_eq!(started_attached["forwardedMessage"], 7);
        assert_eq!(started_attached["attachments"][0]["fileId"], "stored:0");
        assert_eq!(started_attached["attachments"][0]["state"], "ready");
    }

    #[test]
    fn draft_opened_decides_discard_or_open_with_mode() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let draft = json!({"draftId":"d1","kind":"reply","message":7,"subject":"Re: Plan",
            "replies":{"replyAll":[]},"recipients":[],"text":""});
        let opened = parse_value(&draft_opened_plan(
            "[]", r#"{"draftId":"d1","kind":"forward"}"#, "d1", &draft.to_string(), &accounts));
        assert_eq!(opened["action"], "openSaved");
        assert_eq!(opened["awaitingCleared"], true);
        assert_eq!(opened["state"]["kind"], "forward");
        let discarded = parse_value(&draft_opened_plan(
            r#"["d1"]"#, "null", "d1", &draft.to_string(), &accounts));
        assert_eq!(discarded["action"], "discard");
        assert_eq!(discarded["discarding"], json!([]));
    }

    #[test]
    fn original_text_and_files_update_states_and_notes() {
        let state = json!({"kind":"reply","message":7,"loading":"body","originalError":""});
        let next = parse_value(&original_text_state(&state.to_string(), 7.0));
        assert_eq!(next["loading"], "files");
        assert_eq!(original_text_state(&state.to_string(), 8.0), "null");
        let failed = parse_value(&original_files_decision(&state.to_string(), 7.0, "", "fwd", "reply", false));
        assert_eq!(failed["action"], "set");
        assert_eq!(failed["state"]["loading"], "failed");
        assert_eq!(failed["state"]["originalError"], "reply");
        assert_eq!(failed["notify"], "reply");
        let gone = parse_value(&original_files_decision(&state.to_string(), 7.0, "null", "fwd", "reply", false));
        assert_eq!(gone["state"]["loading"], "gone");
        let files = json!([
            {"name":"img","contentId":"cid1","size":2},
            {"name":"a.pdf","mimeType":"application/pdf","size":5,"sourceUrl":"file:///a"}
        ]).to_string();
        let state = json!({"kind":"forward","message":7,"loading":"files",
            "inlineFiles":[{"name":"pasted","contentId":"p"}],"attachments":[],"nextOriginalPos":1000000});
        let done = parse_value(&original_files_decision(&state.to_string(), 7.0, &files, "fwd", "reply", false));
        assert_eq!(done["changed"], true);
        assert_eq!(done["filesEmpty"], false);
        let next = &done["state"];
        assert_eq!(next["loading"], "nothing");
        assert_eq!(next["inlineFiles"][0]["name"], "pasted");
        assert_eq!(next["inlineFiles"][1]["fileId"], "stored:1000000");
        assert_eq!(next["inlineFiles"][1]["original"], true);
        assert_eq!(next["attachments"][0]["fileId"], "stored:0");
        assert_eq!(next["attachments"][0]["forwarded"], true);
    }

    #[test]
    fn undone_state_and_pill_kinds() {
        let record = json!({"state":{"key":3,"kind":"reply","text":"Hi"}});
        let draft = json!({"draftId":"d1","text":"fallback"});
        let state = parse_value(&on_undone_state(&record.to_string(), &draft.to_string(), 9));
        assert_eq!(state["key"], 3);
        let state = parse_value(&on_undone_state("null", r#"{"account":2,"recipients":[],"subject":"S","text":"Body\n"}"#, 4));
        assert_eq!(state["key"], 4);
        assert_eq!(state["text"], "Body");
        assert_eq!(state["kind"], "new");
        let accounts = json!([{"id":4,"name":"Gmail","signIn":"google"}]).to_string();
        let record = json!({"account":4,"state":{"subject":" Plan "}});
        let pill = parse_value(&pill_kind(&record.to_string(), "failed", true, &accounts));
        assert_eq!(pill["kind"], "failed");
        assert_eq!(pill["subject"], "Plan");
        assert_eq!(pill["provider"], "Gmail");
    }

    #[test]
    fn quit_and_failure_plans() {
        let outbox = json!([{"id":1,"state":"failed"},{"id":2,"state":"queued"}]).to_string();
        assert_eq!(check_quit_plan(false, &outbox, "[]", 0), "none");
        assert_eq!(check_quit_plan(true, &outbox, "[]", 0), "stop");
        assert_eq!(check_quit_plan(true, &outbox, "[1]", 0), "none");
        assert_eq!(check_quit_plan(true, &outbox, "[1]", 1), "none");
        let only_failed = json!([{"id":1,"state":"failed"}]).to_string();
        assert_eq!(check_quit_plan(true, &only_failed, "[1]", 0), "quit");
        assert_eq!(quit_plan(true, false, 1, 0), "allow");
        assert_eq!(quit_plan(false, false, 1, 0), "refuse");
        assert_eq!(quit_plan(false, true, 0, 0), "allow");
        assert_eq!(quit_plan(false, true, 1, 0), "ask");
        let lists = parse_value(&failure_lists(&outbox, "[]", "[]", "[]"));
        assert_eq!(lists["previous"], json!([1]));
        assert_eq!(lists["fresh"].as_array().unwrap().len(), 1);
        assert_eq!(lists["pending"].as_array().unwrap().len(), 1);
        let lists = parse_value(&failure_lists(&outbox, "[1]", r#"[{"id":1}]"#, "[1]"));
        assert_eq!(lists["fresh"].as_array().unwrap().len(), 0);
        assert_eq!(lists["pending"].as_array().unwrap().len(), 1);
        assert!(unfolds_record(true, r#"{"mode":"now","origin":"sheet","detached":true}"#, "toast"));
        assert!(!unfolds_record(true, r#"{"mode":"later","origin":"sheet","detached":true}"#, "toast"));
        assert!(!unfolds_record(true, r#"{"mode":"now","origin":"sheet","detached":true}"#, "delete"));
    }

    #[test]
    fn link_recipients_split_and_label_cc_bcc() {
        let recipients = parse_array(&link_recipients("a@example.com, b@example.com", "c@example.com"));
        assert_eq!(recipients.len(), 3);
        assert_eq!(recipients[0]["field"], "cc");
        assert_eq!(recipients[2]["field"], "bcc");
    }

    #[test]
    fn input_never_panics_on_bad_json() {
        for text in ["", "null", "{", "[]", "\u{0}"] {
            let _ = mailto_fields(text);
            let _ = sender_of(text, text);
            let _ = with_available_sender(text, text);
            let _ = sender_at(text, text);
            let _ = account_json(1.0, text);
            let _ = account_at(text, text);
            let _ = in_thread(1.0, 1.0, text, text);
            let _ = key_of(text);
            let _ = typed_text(text);
            let _ = signature_for(text, text);
            let _ = with_signature(text, text);
            let _ = signature_swap_plan(text, text, text);
            let _ = signature_use(text);
            let _ = block_of(text);
            let _ = signature_refresh(text, text);
            let _ = signature_edit_target(text, text);
            let _ = snippet_rows(text);
            let _ = snippet_values(text, text, text);
            let _ = with_reply_mode(text, "forward");
            let _ = mode_subject(text, "reply");
            let _ = empty_state(text);
            let _ = with_forwarded_files(text);
            let _ = moved_state(text, text);
            let _ = move_reply_undo_state(text, text);
            let _ = edit_recipients(text, text, "to", -1);
            let _ = next_file_position(text);
            let _ = next_original_position(text);
            let _ = with_inline(text, text, text);
            let _ = inline_ids(text);
            let _ = has_recipient(text, text);
            let _ = file_status(text, text, 25);
            let _ = original_status(text);
            let _ = can_unfold(text);
            let _ = needs_original(text);
            let _ = modes_of(text, text, text);
            let _ = send_check_input(text, text);
            let _ = send_request(text, text, -1.0, "", false, 0.0);
            let _ = watch_values(0.0, false, false);
            let _ = saved_draft(text, text);
            let _ = stored_reply(true, text, text, text, text, 1.0);
            let _ = reply_line(false, text, text, text, text, text, 1.0);
            let _ = shown_draft_keys(text, text, text, text, 1.0);
            let _ = covers_draft(text, text);
            let _ = holds_draft(text, text);
            let _ = edit_draft_plan(text, text, true);
            let _ = discard_draft_message_plan(text, text, text);
            let _ = discard_saved_plan(text, text, false);
            let _ = take_discarding(text, text);
            let _ = open_line_plan(text, text, text, text, 1.0);
            let _ = discard_line_plan(text, text, text, text, 1.0);
            let _ = awaits(text, text);
            let _ = revision(text, text);
            let _ = submit_plan(text, false, text, text);
            let _ = retry_send_kind(text);
            let _ = title_key(text);
            let _ = file_name(text);
            let _ = add_files_plan(text, text);
            let _ = remove_file_plan(text, 0);
            let _ = started_plan(text, text, text);
            let _ = attached_state(text, 1.0, false, 1, text, false);
            let _ = draft_opened_plan(text, text, text, text, text);
            let _ = original_text_state(text, 1.0);
            let _ = original_files_decision(text, 1.0, text, text, text, false);
            let _ = on_undone_state(text, text, 1);
            let _ = pill_kind(text, text, false, text);
            let _ = check_quit_plan(true, text, text, 0);
            let _ = failure_lists(text, text, text, text);
            let _ = unfolds_record(true, text, text);
            let _ = link_recipients(text, text);
            let _ = parse_snippets(text);
        }
    }

    #[test]
    fn new_rules_never_panic_on_bad_json() {
        for text in ["", "null", "{", "[]", "\u{0}"] {
            let _ = outbox_counts(text, 1.0);
            let _ = window_pool_plan(text, text);
            let _ = window_state(text, text);
            let _ = close_window_plan(text);
            let _ = leave_plan(text, 0.0, 0.0, text, true);
            let _ = show_plan(text);
            let _ = open_saved_plan(text, false, text, 1.0);
            let _ = open_reply_check(text, 1.0, text, true, false);
            let _ = open_plan(text);
            let _ = open_beside_plan(text);
            let _ = mode_quote_plan(text, text);
            let _ = plain_text_plan(text, text, text, text);
            let _ = draft_file_progress(text, text, text, 0.0);
            let _ = merge_saved_files(text, text);
            let _ = close_reply_state(text, 0.0);
            let _ = focus_reply_target(true, text, 0.0);
            let _ = thread_change_plan(text, text, text, text, 1.0);
            let _ = opening_reply_ready(text, 1.0, 1.0);
            let _ = failure_hand(text, 1.0, text);
            let _ = failure_open(text, 1.0, text, true, 1.0);
            let _ = failure_reopen(text, 1.0);
            let _ = failure_next(true, text, false);
            let _ = failure_refresh_plan(text, text, text, text, true, true, 1.0);
            let _ = sent_plan(text, true);
            let _ = send_undo_plan(false, 1.0, text, 0.0);
            let _ = restore_send_plan(text);
            let _ = resume_send_plan(1.0, 1.0, 1.0, text, text, 1.0);
            let _ = undo_plan(text, text, text, 1, true);
            let _ = state_account_missing(text, text);
            let _ = complete_recipients_should_commit(text);
            let _ = suggest_input(text, text);
            let _ = answer_needs_selection(true, text, 1.0);
            let _ = subject_of(text);
            let _ = quit_dialog_state(1.0, 1.0, false);
            let _ = quit_send_now_plan(true, text);
            let _ = refused_reject_dialog(true, false, 0.0, 0.0);
            let _ = undo_failed_window(text, 1.0);
            let _ = attached_awaiting(text, 1.0);
            let _ = toast_wait_decision(true, false, false, text);
            let _ = pill_accept(true, text);
            let _ = pill_counts(1.0, text);
            let _ = window_draft_index(text, text);
        }
    }

    #[test]
    fn outbox_counts_workspace_and_restored_state() {
        let outbox = json!([
            {"id": 1, "state": "failed"},
            {"id": 2, "state": "queued"},
            {"id": 3, "state": "sending"}
        ])
        .to_string();
        let counts = parse_value(&outbox_counts(&outbox, 2.0));
        assert_eq!(counts["waiting"], 4);
        assert_eq!(counts["failed"], 1);
        assert_eq!(
            parse_value(&workspace_suspend_plan(true, false, true, true))["proceed"],
            false
        );
        let plan = parse_value(&workspace_suspend_plan(true, true, true, true));
        assert_eq!(plan["proceed"], true);
        assert_eq!(plan["closeSheet"], true);
        let plan = parse_value(&workspace_suspend_plan(false, false, false, false));
        assert_eq!(plan["proceed"], true);
        assert_eq!(parse_value(&workspace_restore_plan(true, false))["openSheet"], false);
        assert_eq!(parse_value(&workspace_restore_plan(true, true))["openSheet"], true);
        let restored = parse_value(&restored_plan(r#"{"draftId":"","message":4}"#, 7.0));
        assert_eq!(restored["state"]["key"], 7);
        assert_eq!(restored["state"]["signature"], Value::Null);
        assert_eq!(restored["needsDraftId"], true);
        let kept = parse_value(&restored_plan(
            r#"{"draftId":"d1","signature":{"block":true}}"#,
            8.0,
        ));
        assert_eq!(kept["needsDraftId"], false);
        assert_eq!(kept["state"]["signature"]["block"], true);
    }

    #[test]
    fn window_pool_state_close_handover_and_leave_plans() {
        let entries = json!([
            {"draftId": "d1", "sentOutbox": 4, "empty": false},
            {"draftId": "d2", "sentOutbox": -1, "empty": false},
            {"draftId": "", "sentOutbox": -1, "empty": true}
        ])
        .to_string();
        assert_eq!(parse_value(&window_pool_plan(&entries, "d1"))["index"], 0);
        assert_eq!(parse_value(&window_pool_plan(&entries, "d3"))["index"], 2);
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let state = parse_value(&window_state(
            &json!({"account": 9, "draftId": "d1"}).to_string(),
            &accounts,
        ));
        assert_eq!(state["account"], -1);
        assert_eq!(state["inWindow"], true);
        assert_eq!(
            parse_value(&close_window_plan(r#"{"sentOutbox":5,"hasState":true}"#))["action"],
            "finishSent"
        );
        assert_eq!(
            parse_value(&close_window_plan(r#"{"sentOutbox":-1,"hasState":false}"#))["action"],
            "none"
        );
        let sub = parse_value(&close_window_plan(
            r#"{"sentOutbox":-1,"hasState":true,"submitting":true,"mainShows":true}"#,
        ));
        assert_eq!(sub["action"], "releaseSubmitting");
        assert_eq!(sub["moveSlot"], true);
        assert_eq!(
            parse_value(&close_window_plan(
                r#"{"sentOutbox":-1,"hasState":true,"submitting":false}"#
            ))["action"],
            "checkDraft"
        );
        assert_eq!(
            parse_value(&close_window_draft_plan(true, false, false))["action"],
            "release"
        );
        let failed = parse_value(&close_window_draft_plan(false, false, true));
        assert_eq!(failed["problem"], "account");
        let saved = parse_value(&close_window_draft_plan(false, true, true));
        assert_eq!(saved["action"], "saved");
        assert_eq!(parse_value(&hand_over_plan("pending", true))["present"], "pill");
        assert_eq!(parse_value(&hand_over_plan("sending", true))["present"], "sending");
        assert_eq!(parse_value(&hand_over_plan("pending", false))["move"], false);
        let leave = parse_value(&leave_plan(
            r#"{"key":3,"mode":"now"}"#,
            3.0,
            -1.0,
            "[5]",
            true,
        ));
        assert_eq!(leave["sheet"], true);
        assert_eq!(leave["sheetQuiet"], true);
        assert_eq!(leave["reply"], false);
        let leave = parse_value(&leave_plan(
            r#"{"key":3,"mode":"later"}"#,
            7.0,
            3.0,
            "[5,3]",
            false,
        ));
        assert_eq!(leave["reply"], true);
        assert_eq!(leave["windowIndex"], 1);
        assert_eq!(parse_value(&pop_out_plan(true, false, false, true))["allowed"], true);
        assert_eq!(parse_value(&pop_out_plan(true, true, true, false))["allowed"], false);
        assert_eq!(window_draft_index(r#"["a","b"]"#, "b"), 1);
        assert_eq!(window_draft_index(r#"["a","b"]"#, "c"), -1);
    }

    #[test]
    fn show_open_and_beside_plans() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        let state = json!({"draftId": "d1", "kind": "reply", "message": 7, "account": 4, "thread": 3});
        let plan = parse_value(&show_plan(
            &json!({
                "state": state,
                "accountsJson": accounts,
                "windowDraftIds": ["d1"],
                "threadMessagesJson": "[7]",
                "sendRecordsJson": "[]",
                "currentMessage": 7.0
            })
            .to_string(),
        ));
        assert_eq!(plan["action"], "raise");
        assert_eq!(plan["windowIndex"], 0);
        let plan = parse_value(&show_plan(
            &json!({
                "state": {"draftId":"d2","kind":"reply","message":7,"account":4,"inWindow":true},
                "accountsJson": accounts,
                "windowDraftIds": [],
                "threadMessagesJson": "[7]",
                "sendRecordsJson": "[]",
                "currentMessage": 7.0
            })
            .to_string(),
        ));
        assert_eq!(plan["action"], "window");
        let plan = parse_value(&show_plan(
            &json!({
                "state": {"draftId":"d3","kind":"reply","message":7,"account":4},
                "accountsJson": accounts,
                "windowDraftIds": [],
                "sheetVisible": false,
                "inSheet": false,
                "threadMessagesJson": "[7]",
                "sendRecordsJson": "[]",
                "currentMessage": 7.0
            })
            .to_string(),
        ));
        assert_eq!(plan["action"], "reply");
        let plan = parse_value(&show_plan(
            &json!({
                "state": {"draftId":"d4","kind":"new","message":-1,"account":4},
                "accountsJson": accounts,
                "windowDraftIds": [],
                "sheetVisible": true,
                "inSheet": false,
                "threadMessagesJson": "[7]",
                "sendRecordsJson": "[]",
                "currentMessage": 7.0,
                "sheetState": {"draftId":"s1"},
                "sheetEmpty": false
            })
            .to_string(),
        ));
        assert_eq!(plan["action"], "sheet");
        assert_eq!(plan["popOutSheet"], true);
        let saved = parse_value(&open_saved_plan(
            &json!({"draftId":"d1","kind":"reply","message":-6,"thread":3}).to_string(),
            false,
            r#"[{"outbox":5,"copyId":11}]"#,
            7.0,
        ));
        assert_eq!(saved["action"], "thread");
        assert_eq!(saved["state"]["message"], 11);
        let beside = parse_value(&open_saved_plan(
            r#"{"kind":"new","message":-1}"#,
            true,
            "[]",
            -1.0,
        ));
        assert_eq!(beside["state"]["inWindow"], true);
        assert_eq!(open_reply_check("new", 7.0, r#"{"message":7}"#, true, false), "none");
        assert_eq!(open_reply_check("reply", 7.0, r#"{"message":7}"#, true, true), "ignore");
        assert_eq!(open_reply_check("reply", 7.0, r#"{"message":7}"#, true, false), "same");
        assert_eq!(open_reply_check("reply", 7.0, r#"{"message":6}"#, true, false), "commit");
    }

    #[test]
    fn open_plan_moves_clears_shows_and_resumes() {
        let base = json!({
            "kind": "reply",
            "message": 8,
            "address": "",
            "link": null,
            "selection": "",
            "currentMessage": 8.0,
            "threadMessages": "[7,8]",
            "sendRecords": "[]",
            "versionsJson": "{}",
            "writes": [],
            "drafts": [],
            "windowDraftIds": [],
            "closedReply": null
        });
        let mut context = base.clone();
        context["reply"] = json!({
            "message": 7,
            "fields": {"kind":"reply","message":7,"text":"hi","recipients":[],"replies":{}}
        });
        let plan = parse_value(&open_plan(&context.to_string()));
        assert_eq!(plan["action"], "move");
        assert_eq!(plan["startKind"], "reply");
        assert_eq!(plan["awaiting"]["moveFrom"]["text"], "hi");
        let mut context = base.clone();
        context["reply"] = json!({
            "message": 7,
            "fields": {"kind":"reply","message":7,"text":"","recipients":[],"replies":{},"revision":1}
        });
        let plan = parse_value(&open_plan(&context.to_string()));
        assert_eq!(plan["action"], "start");
        assert_eq!(plan["clearReply"], true);
        assert_eq!(plan["submitRemove"], true);
        let mut context = base.clone();
        context["closedReply"] =
            json!({"message":8,"kind":"reply","replies":{},"recipients":[],"text":"x"});
        let plan = parse_value(&open_plan(&context.to_string()));
        assert_eq!(plan["action"], "showClosed");
        assert_eq!(plan["state"]["kind"], "reply");
        let mut context = base.clone();
        context["writes"] = json!([{
            "remove": false,
            "state": {"kind":"reply","message":8,"replies":{},"recipients":[],"text":"w"}
        }]);
        let plan = parse_value(&open_plan(&context.to_string()));
        assert_eq!(plan["action"], "showWriting");
        let mut context = base.clone();
        context["drafts"] = json!([{"id":"d1","kind":"reply","message":8}]);
        context["windowDraftIds"] = json!(["d1"]);
        let plan = parse_value(&open_plan(&context.to_string()));
        assert_eq!(plan["action"], "raise");
        assert_eq!(plan["windowIndex"], 0);
        context["windowDraftIds"] = json!([]);
        let plan = parse_value(&open_plan(&context.to_string()));
        assert_eq!(plan["action"], "resume");
        assert_eq!(plan["awaiting"], json!({"draftId":"d1","kind":"reply"}));
        let plan = parse_value(&open_plan(&base.to_string()));
        assert_eq!(plan["action"], "start");
        assert_eq!(plan["awaiting"]["kind"], "reply");
    }

    #[test]
    fn open_beside_plan_follows_hosts_writing_saved_and_start() {
        let base = json!({
            "kind": "reply",
            "message": 8,
            "address": "",
            "link": null,
            "selection": "",
            "origin": null,
            "hosts": [],
            "closedReply": null,
            "writes": [],
            "drafts": []
        });
        let mut context = base.clone();
        context["hosts"] =
            json!([{"state":{"kind":"reply","message":8,"key":2},"isWindow":true,"submitting":false}]);
        let plan = parse_value(&open_beside_plan(&context.to_string()));
        assert_eq!(plan["action"], "raise");
        assert_eq!(plan["hostIndex"], 0);
        context["hosts"][0]["submitting"] = json!(true);
        assert_eq!(parse_value(&open_beside_plan(&context.to_string()))["action"], "ignore");
        context["hosts"][0]["submitting"] = json!(false);
        context["hosts"][0]["isWindow"] = json!(false);
        assert_eq!(
            parse_value(&open_beside_plan(&context.to_string()))["action"],
            "switchPopOut"
        );
        let mut context = base.clone();
        context["closedReply"] =
            json!({"message":8,"kind":"reply","replies":{},"recipients":[],"text":"x"});
        let plan = parse_value(&open_beside_plan(&context.to_string()));
        assert_eq!(plan["action"], "openWindow");
        assert_eq!(plan["clearClosed"], true);
        assert_eq!(plan["state"]["kind"], "reply");
        let mut context = base.clone();
        context["writes"] = json!([{
            "remove": false,
            "state": {"kind":"reply","message":8,"replies":{},"recipients":[],"text":"w"}
        }]);
        let plan = parse_value(&open_beside_plan(&context.to_string()));
        assert_eq!(plan["action"], "openWindow");
        assert_eq!(plan["clearClosed"], false);
        let mut context = base.clone();
        context["drafts"] = json!([{"id":"d1","kind":"reply","message":8}]);
        let plan = parse_value(&open_beside_plan(&context.to_string()));
        assert_eq!(plan["action"], "resume");
        assert_eq!(plan["awaiting"], json!({"draftId":"d1","kind":"reply","inWindow":true}));
        let plan = parse_value(&open_beside_plan(&base.to_string()));
        assert_eq!(plan["action"], "start");
        assert_eq!(plan["awaiting"]["origin"], Value::Null);
    }

    #[test]
    fn reply_kinds_and_mode_quote_plan() {
        assert_eq!(reply_key_kind(-1.0, false, false, true), "");
        assert_eq!(reply_key_kind(7.0, true, false, true), "replyAll");
        assert_eq!(reply_key_kind(7.0, false, false, true), "reply");
        assert_eq!(reply_key_kind(7.0, true, true, true), "reply");
        assert_eq!(reply_key_kind(7.0, true, false, false), "reply");
        assert_eq!(reply_list_kind(7.0, true), "replyList");
        assert_eq!(reply_list_kind(-1.0, true), "");
        let next = json!({
            "kind":"forward","message":7,"draftId":"d1","quoteInText":true,
            "quotePlaced":{"kind":"reply","text":"Quoted\nline"},"selectionQuote":null
        });
        let replace = parse_value(&mode_quote_plan(&next.to_string(), "Quoted\nline"));
        assert_eq!(replace["action"], "replace");
        assert_eq!(replace["removeLength"].as_f64(), Some(11.0));
        let cleared = parse_value(&mode_quote_plan(&next.to_string(), "other"));
        assert_eq!(cleared["action"], "clearPlaced");
        assert_eq!(cleared["state"]["quotePlaced"], Value::Null);
        let mut same = next.clone();
        same["kind"] = json!("reply");
        same["quotePlaced"]["kind"] = json!("reply");
        assert_eq!(
            parse_value(&mode_quote_plan(&same.to_string(), "anything"))["action"],
            "keep"
        );
        let mut selection = next.clone();
        selection["kind"] = json!("reply");
        selection["quotePlaced"]["kind"] = json!("forward");
        selection["selectionQuote"] = json!({"html":"<p>s</p>","text":"s"});
        let plan = parse_value(&mode_quote_plan(&selection.to_string(), "Quoted\nline"));
        assert_eq!(plan["action"], "replace");
        assert_eq!(plan["useSelectionQuote"], true);
    }

    #[test]
    fn plain_text_attachments_progress_merge_and_close_reply() {
        let old = json!({
            "attachments": [{"name": "old", "fileId": "stored:1"}],
            "nextFilePos": 2,
            "inlineFiles": [
                {"contentId":"c1","name":"cat.png","mimeType":"image/png","size":5,"original":false},
                {"contentId":"c2","name":"skip.png","original":false},
                {"contentId":"o1","name":"orig.png","original":true}
            ]
        });
        let next = json!({"attachments":[{"name":"old","fileId":"stored:1"}],"inlineFiles":[]});
        let plan = parse_value(&plain_text_plan(
            &old.to_string(),
            &next.to_string(),
            r#"["c1","c2","o1"]"#,
            r#"{"c2":{"sourceUrl":"file:///pasted2"}}"#,
        ));
        assert_eq!(plan["changed"], true);
        assert_eq!(plan["attachments"].as_array().unwrap().len(), 2);
        assert_eq!(plan["attachments"][1]["fileId"], "stored:3");
        assert_eq!(plan["attachments"][1]["sourceUrl"], "file:///pasted2");
        assert_eq!(plan["nextFilePos"], 4);
        let none = parse_value(&plain_text_plan(
            &json!({"inlineFiles":[]}).to_string(),
            &next.to_string(),
            "[]",
            "{}",
        ));
        assert_eq!(none["changed"], false);
        let progress_state =
            json!({"attachments":[{"fileId":"stored:1","name":"a.zip","state":"adding"}]});
        let progress = parse_value(&draft_file_progress(
            &progress_state.to_string(),
            "stored:1",
            "b.zip",
            0.5,
        ));
        assert_eq!(progress["changed"], true);
        assert_eq!(progress["state"]["attachments"][0]["name"], "b.zip");
        assert_eq!(progress["state"]["attachments"][0]["zipping"], true);
        assert_eq!(
            parse_value(&draft_file_progress(
                &progress_state.to_string(),
                "missing",
                "b.zip",
                0.5
            ))["changed"],
            false
        );
        let merged = parse_value(&merge_saved_files(
            r#"{"draftId":"d1","attachments":[],"inlineFiles":[],"text":"x"}"#,
            r#"{"attachments":[{"name":"a"}],"inlineFiles":[{"contentId":"c"}]}"#,
        ));
        assert_eq!(merged["attachments"][0]["name"], "a");
        assert_eq!(merged["inlineFiles"][0]["contentId"], "c");
        assert_eq!(merged["text"], "x");
        assert!(reply_not_submitting(true, false));
        assert!(!reply_not_submitting(true, true));
        assert!(!reply_not_submitting(false, false));
        let closed = parse_value(&close_reply_state(
            &json!({"kind":"reply","message":7,"text":"hi"}).to_string(),
            2.0,
        ));
        assert_eq!(closed["closedReply"]["cursor"], 2);
        assert_eq!(closed["message"], 7);
        let empty_closed = parse_value(&close_reply_state(
            &json!({"kind":"new","message":-1,"recipients":[],"subject":"","text":""}).to_string(),
            0.0,
        ));
        assert_eq!(empty_closed["closedReply"], Value::Null);
        assert_eq!(focus_reply_target(false, "null", 0.0), "none");
        assert_eq!(
            focus_reply_target(true, r#"{"kind":"forward","recipients":[]}"#, 0.0),
            "to"
        );
        assert_eq!(
            focus_reply_target(
                true,
                r#"{"kind":"forward","recipients":[{"email":"a"}]}"#,
                0.0
            ),
            "body"
        );
        assert_eq!(discard_draft_target("d1", "d1", ""), "reply");
        assert_eq!(discard_draft_target("d2", "d1", "d2"), "closed");
        assert_eq!(discard_draft_target("d3", "d1", "d2"), "saved");
    }

    #[test]
    fn thread_discard_opening_and_failure_queue_plans() {
        let plan = parse_value(&thread_change_plan(
            r#"{"message":7}"#,
            r#"{"message":8}"#,
            "[7]",
            "[]",
            7.0,
        ));
        assert_eq!(plan["closeReply"], false);
        assert_eq!(plan["clearClosed"], true);
        assert!(opening_reply_ready(r#"{"thread":3}"#, 3.0, 5.0));
        assert!(!opening_reply_ready(r#"{"thread":3}"#, 3.0, -1.0));
        assert!(!opening_reply_ready("null", 3.0, 5.0));
        let outbox = json!([
            {"id":1,"state":"failed","subject":"A"},
            {"id":2,"state":"failed","subject":"B"},
            {"id":3,"state":"queued"}
        ])
        .to_string();
        let queued = parse_value(&failure_hand(&outbox, 2.0, "[]"));
        assert_eq!(queued["pending"].as_array().unwrap().len(), 1);
        assert_eq!(
            parse_value(&failure_hand(&outbox, 2.0, &queued["pending"].to_string()))["queued"],
            false
        );
        let opened = parse_value(&failure_open(
            &outbox,
            1.0,
            "[{\"id\":1},{\"id\":2}]",
            true,
            9.0,
        ));
        assert_eq!(opened["show"], false);
        assert_eq!(opened["closeToast"], true);
        assert_eq!(opened["pending"][0]["id"], 1);
        let opened = parse_value(&failure_open(
            &outbox,
            1.0,
            "[{\"id\":1},{\"id\":2}]",
            true,
            1.0,
        ));
        assert_eq!(opened["show"], true);
        assert_eq!(opened["pending"].as_array().unwrap().len(), 1);
        assert_eq!(
            parse_value(&failure_open(&outbox, 42.0, "[]", true, 9.0))["found"],
            false
        );
        let reopened = parse_value(&failure_reopen(&outbox, 1.0));
        assert_eq!(reopened["pending"].as_array().unwrap().len(), 1);
        assert_eq!(reopened["pending"][0]["id"], 2);
        let next = parse_value(&failure_next(true, "[{\"id\":1},{\"id\":2}]", false));
        assert_eq!(next["show"], true);
        assert_eq!(next["item"]["id"], 1);
        assert_eq!(next["pending"].as_array().unwrap().len(), 1);
        assert_eq!(parse_value(&failure_next(false, "[{\"id\":1}]", false))["show"], false);
        let refresh = parse_value(&failure_refresh_plan(
            &outbox, "[]", "[]", "[]", true, true, 1.0,
        ));
        assert_eq!(refresh["stopQuit"], true);
        assert_eq!(refresh["closeToast"], false);
        let refresh = parse_value(&failure_refresh_plan(
            &outbox, "[1,2]", "[]", "[]", false, true, 3.0,
        ));
        assert_eq!(refresh["stopQuit"], false);
        assert_eq!(refresh["closeToast"], true);
    }

    #[test]
    fn sent_undo_restore_resume_and_send_plans() {
        let record = json!({
            "key":3,"mode":"now","undoMs":0,"options":{"archive":true},
            "thread":9,"undoing":""
        });
        let plan = parse_value(&sent_plan(&record.to_string(), false));
        assert_eq!(plan["leave"], true);
        assert_eq!(plan["archive"], true);
        assert_eq!(plan["showToast"], "sending");
        assert_eq!(plan["mark"], "sending");
        let record_later = json!({"key":3,"mode":"later","undoMs":0,"options":{}});
        assert_eq!(
            parse_value(&sent_plan(&record_later.to_string(), true))["showToast"],
            "later"
        );
        let record_pill = json!({"key":3,"mode":"now","undoMs":5000,"options":{}});
        assert_eq!(
            parse_value(&sent_plan(&record_pill.to_string(), false))["showToast"],
            "pill"
        );
        assert_eq!(
            parse_value(&sent_plan(&record_pill.to_string(), true))["action"],
            "wait"
        );
        assert_eq!(
            parse_value(&sent_plan(r#"{"undoing":"toast","mode":"now"}"#, false))["action"],
            "wait"
        );
        assert_eq!(parse_value(&sent_plan("null", false))["action"], "ignore");
        assert_eq!(send_blocked("", false, true, false), false);
        assert_eq!(send_blocked("too large", false, true, false), true);
        assert_eq!(send_undo_plan(true, 5.0, "reply", 1.0), "null");
        assert_eq!(send_undo_plan(false, 5.0, "reply", 1.0), "5940");
        let restored = parse_value(&restore_send_plan(
            r#"{"archived":true,"state":{"kind":"reply","text":"x"}}"#,
        ));
        assert_eq!(restored["action"], "waitReply");
        let restored = parse_value(&restore_send_plan(
            r#"{"archived":false,"state":{"kind":"new","text":"x"}}"#,
        ));
        assert_eq!(restored["action"], "restore");
        assert_eq!(resume_send_plan(3.0, 2.0, 7.0, "[7]", "[]", 7.0), "none");
        assert_eq!(resume_send_plan(3.0, 3.0, 7.0, "[7]", "[]", 7.0), "focus");
        assert_eq!(resume_send_plan(3.0, 3.0, 8.0, "[7]", "[]", 7.0), "close");
        let draft = json!({"draftId":"d1","text":"made","account":2,"subject":"S"}).to_string();
        let plan = parse_value(&undo_plan(
            r#"{"key":2,"state":{"key":2,"kind":"new","text":"Hi"},"archived":true,"thread":9,"detached":true}"#,
            &draft,
            "delete",
            5,
            true,
        ));
        assert_eq!(plan["action"], "discard");
        assert_eq!(plan["release"], true);
        assert_eq!(plan["archiveUndone"], true);
        assert_eq!(plan["stopQuit"], false);
        let plan = parse_value(&undo_plan(
            r#"{"key":2,"state":{"key":2,"kind":"new","text":"Hi"},"detached":false}"#,
            &draft,
            "toast",
            5,
            true,
        ));
        assert_eq!(plan["action"], "resume");
        let plan = parse_value(&undo_plan(
            r#"{"key":2,"mode":"now","origin":"sheet","state":{"key":2,"kind":"new","text":"Hi"},"detached":true}"#,
            "null",
            "toast",
            5,
            true,
        ));
        assert_eq!(plan["action"], "waitUnfold");
        assert_eq!(plan["release"], false);
        assert_eq!(plan["closeToasts"], false);
        assert_eq!(plan["stopQuit"], true);
        let plan = parse_value(&undo_plan(
            r#"{"key":2,"archived":true,"state":{"key":2,"kind":"reply","text":"Hi"},"detached":true}"#,
            "null",
            "toast",
            5,
            false,
        ));
        assert_eq!(plan["action"], "waitThread");
        assert_eq!(plan["release"], true);
        let plan = parse_value(&undo_plan(
            "null",
            r#"{"account":2,"recipients":[],"subject":"S","text":"Body\n"}"#,
            "toast",
            4,
            false,
        ));
        assert_eq!(plan["action"], "restore");
        assert_eq!(plan["nextKeyIncrement"], true);
        assert_eq!(plan["state"]["text"], "Body");
    }

    #[test]
    fn account_recipient_suggest_answer_subject_plans() {
        let accounts = json!([account(4, "me@example.com")]).to_string();
        assert_eq!(state_account_missing(r#"{"account":9}"#, &accounts), true);
        assert_eq!(state_account_missing(r#"{"account":4}"#, &accounts), false);
        assert_eq!(state_account_missing("null", &accounts), false);
        assert_eq!(
            complete_recipients_should_commit(r#"[{"email":"a","invalid":false}]"#),
            true
        );
        assert_eq!(
            complete_recipients_should_commit(r#"[{"email":"a","invalid":true}]"#),
            false
        );
        assert_eq!(complete_recipients_should_commit("[]"), false);
        let plan = parse_value(&suggest_input(
            r#"{"recipients":[{"email":"a@example.com"},{"email":"b@example.com"}]}"#,
            "li",
        ));
        assert_eq!(plan["ok"], true);
        assert_eq!(plan["emails"], json!(["a@example.com", "b@example.com"]));
        assert_eq!(parse_value(&suggest_input("null", "li"))["ok"], false);
        assert_eq!(
            parse_value(&suggest_input(r#"{"recipients":[]}"#, "  "))["ok"],
            false
        );
        assert_eq!(answer_needs_selection(false, r#"{"message":7}"#, 7.0), false);
        assert_eq!(answer_needs_selection(true, r#"{"message":7}"#, 7.0), false);
        assert_eq!(answer_needs_selection(true, r#"{"message":6}"#, 7.0), true);
        assert_eq!(answer_needs_selection(true, "null", 7.0), true);
        assert_eq!(subject_of(r#"{"subject":"  Plan  "}"#), "Plan");
        assert_eq!(subject_of("null"), "");
        let dialog = parse_value(&quit_dialog_state(2.0, 1.0, false));
        assert_eq!(dialog["messages"], 3);
        assert_eq!(dialog["canSendNow"], true);
        assert_eq!(parse_value(&quit_dialog_state(0.0, 0.0, true))["canSendNow"], false);
        let send_now = parse_value(&quit_send_now_plan(false, "[]"));
        assert_eq!(send_now["action"], "quit");
        let send_now = parse_value(&quit_send_now_plan(
            true,
            r#"[{"id":1,"state":"failed"},{"id":2,"state":"queued"}]"#,
        ));
        assert_eq!(send_now["action"], "send");
        assert_eq!(send_now["failures"], json!([1]));
        assert!(refused_reject_dialog(true, false, 0.0, 0.0));
        assert!(!refused_reject_dialog(true, true, 0.0, 0.0));
        assert_eq!(undo_failed_window("[4,5]", 5.0), 1);
        assert_eq!(undo_failed_window("[4,5]", 6.0), -1);
        assert_eq!(
            parse_value(&attached_awaiting(
                r#"{"attachedMessage":4,"inWindow":true}"#,
                4.0
            )),
            json!({"match": true, "inWindow": true})
        );
        assert_eq!(
            parse_value(&attached_awaiting(r#"{"attachedMessage":4}"#, 5.0))["match"],
            false
        );
        assert!(toast_wait_decision(true, false, true, "info"));
        assert!(!toast_wait_decision(true, false, true, "error"));
        assert!(pill_accept(true, "pending"));
        assert!(!pill_accept(true, "gone"));
        assert!(pill_counts(5000.0, "pending"));
        assert!(!pill_counts(0.0, "pending"));
    }
}
