//! Toolkit-free state and rules for `MessageAttachments.qml`: attachment file state, fetch,
//! preview, open, save and copy decisions, lookup planning, file tiles and previewer phases.
//!
//! QML keeps the item tree, dialogs, file menu identity, timers, focus calls, localized text,
//! `AttachmentFiles` invocations and QML object mutations. Per-file state and the decisions that
//! change it live here; JSON descriptors cross the bridge.

use serde_json::{Map, Value, json};

use crate::attachment_kind::{self, Kind};
use crate::attachment_rules::runs_code;
use mailbox_sync::safe_name;

/// Over 25 MB, a preview asks first (S7, C11).
pub const PREVIEW_LIMIT: f64 = 25.0 * 1024.0 * 1024.0;
/// A preview image larger than 100 megapixels shows the honest card instead.
const PREVIEW_IMAGE_PIXELS: f64 = 100_000_000.0;

// ---------------------------------------------------------------------------------------------
// JSON helpers preserving the JavaScript behavior the QML had.
// ---------------------------------------------------------------------------------------------

pub fn parse_json_value(json: &str) -> Value {
    serde_json::from_str(json).unwrap_or(Value::Null)
}

pub fn parse_json_array(json: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

fn field_str<'a>(value: &'a Value, key: &str) -> &'a str {
    field(value, key).and_then(Value::as_str).unwrap_or("")
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    number_value(field(value, key)).unwrap_or(default)
}

fn strict_bool(value: &Value, key: &str) -> Option<bool> {
    field(value, key).and_then(Value::as_bool)
}

fn js_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

fn number_value(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::Null => Some(0.0),
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        Value::Array(_) | Value::Object(_) => None,
    }
}

fn js_number_text(number: f64) -> String {
    if number.is_finite()
        && number.fract() == 0.0
        && number.abs() < 9_007_199_254_740_992.0
    {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => js_number_text(number.as_f64().unwrap_or(f64::NAN)),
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

fn string_of_nullish(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(value) => js_string(value),
    }
}

fn field_string(value: &Value, key: &str) -> String {
    string_of_nullish(field(value, key))
}

fn file_name(file: &Value) -> String {
    field_string(file, "name")
}

fn file_mime(file: &Value) -> String {
    field_string(file, "mime_type")
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Image => "image",
        Kind::Pdf => "pdf",
        Kind::Text => "text",
        Kind::Code => "code",
        Kind::Audio => "audio",
        Kind::Video => "video",
        Kind::Mail => "mail",
        Kind::Program => "program",
        Kind::Other => "other",
    }
}

fn info_object(state: &Value) -> Option<&Map<String, Value>> {
    field(state, "info").and_then(Value::as_object)
}

fn info_damaged(state: &Value) -> bool {
    info_object(state)
        .and_then(|info| info.get("damaged"))
        .is_some_and(|value| js_truthy(Some(value)))
}

fn state_source(state: &Value) -> String {
    string_of_nullish(field(state, "source"))
}

fn state_kind(state: &Value, file: &Value) -> String {
    if let Some(info) = info_object(state) {
        if let Some(kind) = info.get("kind") {
            if !kind.is_null() {
                return js_string(kind);
            }
        }
    }
    declared_kind(&file_name(file), &file_mime(file)).to_owned()
}

// ---------------------------------------------------------------------------------------------
// Per-file state
// ---------------------------------------------------------------------------------------------

/// The key of a file: "<message>/<part>".
pub fn file_key(message: f64, part: &str) -> String {
    format!("{}/{}", js_number_text(message), part)
}

/// The state of one file, or an empty object.
pub fn file_state(files: &Value, message: f64, part: &str) -> Value {
    let key = file_key(message, part);
    match field(files, &key) {
        Some(value) if value.is_object() => value.clone(),
        _ => Value::Object(Map::new()),
    }
}

/// Merge `change` into the state of one file, as `patchFile` did.
pub fn patch_file(files: &Value, message: f64, part: &str, change: &Value) -> Value {
    let key = file_key(message, part);
    let mut map = files.as_object().cloned().unwrap_or_default();
    let mut state = map
        .get(&key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(change) = change.as_object() {
        for (name, value) in change {
            state.insert(name.clone(), value.clone());
        }
    }
    map.insert(key, Value::Object(state));
    Value::Object(map)
}

/// Whether a transfer waits or downloads.
pub fn in_flight(state: &Value) -> bool {
    matches!(field_str(state, "phase"), "waiting" | "downloading")
}

/// The declared kind of a file name and MIME type, camelCase as QML names it.
pub fn declared_kind(name: &str, mime_type: &str) -> &'static str {
    kind_name(attachment_kind::declared(name, mime_type))
}

/// The kind of an attachment object from its name and MIME type.
pub fn kind_of(file: &Value) -> &'static str {
    declared_kind(&file_name(file), &file_mime(file))
}

/// The download progress as a share 0 … 1, or -1 while the size is unknown.
pub fn progress_of(state: &Value) -> f64 {
    let total = field_f64(state, "total", 0.0);
    if total > 0.0 {
        let received = field_f64(state, "received", 0.0);
        (received / total).min(1.0)
    } else {
        -1.0
    }
}

/// Whether the waiting/saved timer has any file to advance.
pub fn has_pending(files: &Value) -> bool {
    files
        .as_object()
        .map(|map| {
            map.values().any(|state| {
                matches!(field_str(state, "phase"), "waiting" | "saved")
            })
        })
        .unwrap_or(false)
}

/// Advance waiting transfers to downloading and saved badges back to rest.
pub fn tick_files(
    files: &Value,
    now_ms: f64,
    delay_ms: f64,
    toast_life_ms: f64,
) -> Value {
    let mut map = files.as_object().cloned().unwrap_or_default();
    let keys: Vec<String> = map.keys().cloned().collect();
    for key in keys {
        let Some(Value::Object(state)) = map.get_mut(&key) else {
            continue;
        };
        let phase = state
            .get("phase")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let since = number_value(state.get("since"));
        let advance = match phase.as_str() {
            "waiting" => since.is_some_and(|since| since <= now_ms - delay_ms),
            "saved" => since.is_some_and(|since| since <= now_ms - toast_life_ms),
            _ => false,
        };
        if advance {
            let next = if phase == "waiting" {
                "downloading"
            } else {
                "rest"
            };
            state.insert("phase".into(), Value::String(next.into()));
        }
    }
    Value::Object(map)
}

// ---------------------------------------------------------------------------------------------
// Lookup plans
// ---------------------------------------------------------------------------------------------

/// The files lookup calls for messages shown, once per message that has files.
pub fn lookup_plan(messages: &[Value], looked: &Value) -> Value {
    let mut looked_map = looked.as_object().cloned().unwrap_or_default();
    let mut calls = Vec::new();
    for message in messages {
        let Some(id) = number_value(field(message, "id")) else {
            continue;
        };
        if id < 0.0 {
            continue;
        }
        let Some(attachments) = field(message, "attachments").and_then(Value::as_array) else {
            continue;
        };
        if attachments.is_empty() {
            continue;
        }
        let key = js_number_text(id);
        if js_truthy(looked_map.get(&key)) {
            continue;
        }
        looked_map.insert(key, Value::Bool(true));
        let files: Vec<Value> = attachments
            .iter()
            .map(|attachment| {
                json!({
                    "part": field_string(attachment, "part"),
                    "name": field_string(attachment, "name"),
                    "mime_type": field_string(attachment, "mime_type"),
                })
            })
            .collect();
        let message_id = field(message, "id")
            .cloned()
            .unwrap_or_else(|| Value::from(id));
        calls.push(json!({
            "message": message_id,
            "files": files,
        }));
    }
    json!({
        "looked": Value::Object(looked_map),
        "calls": calls,
    })
}

// ---------------------------------------------------------------------------------------------
// Fetch, open, save, copy, retry plans
// ---------------------------------------------------------------------------------------------

fn change_plan(files: Value, call: bool, changed: bool) -> Value {
    json!({
        "call": call,
        "changed": changed,
        "files": files,
    })
}

/// `fetchFile`: start the private copy when it is not here or in flight and the network works.
pub fn fetch_plan(
    files: &Value,
    message: f64,
    file: &Value,
    op: &str,
    offline: bool,
    now_ms: f64,
) -> Value {
    if message < 0.0 {
        return change_plan(files.clone(), false, false);
    }
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    let here = state_source(&state);
    if (!here.is_empty() && js_truthy(field(&state, "info"))) || in_flight(&state) || offline {
        return change_plan(files.clone(), false, false);
    }
    let change = json!({
        "phase": "waiting",
        "op": op,
        "since": now_ms,
        "reason": "",
        "received": 0,
        "total": 0,
    });
    change_plan(patch_file(files, message, part, &change), true, true)
}

/// `openFile`: hand the file to the desktop unless it runs code or another operation is in flight.
pub fn open_plan(
    files: &Value,
    message: f64,
    file: &Value,
    ask: bool,
    now_ms: f64,
) -> Value {
    if message < 0.0 || runs_code(&file_name(file)) {
        return change_plan(files.clone(), false, false);
    }
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    if in_flight(&state) && field_str(&state, "op") != "fetch" {
        return change_plan(files.clone(), false, false);
    }
    let change = json!({
        "phase": "waiting",
        "op": "open",
        "ask": ask,
        "since": now_ms,
        "reason": "",
    });
    change_plan(patch_file(files, message, part, &change), true, true)
}

/// `save`: save the private copy, or download it first.
pub fn save_plan(
    files: &Value,
    message: f64,
    part: &str,
    target: &str,
    now_ms: f64,
) -> Value {
    if message < 0.0 {
        return change_plan(files.clone(), false, false);
    }
    let state = file_state(files, message, part);
    let here = !state_source(&state).is_empty();
    let change = if here {
        json!({"saving": true, "target": target})
    } else {
        json!({
            "phase": "waiting",
            "op": "save",
            "since": now_ms,
            "reason": "",
            "saving": true,
            "target": target,
        })
    };
    change_plan(patch_file(files, message, part, &change), true, true)
}

/// The save dialog values for a message file.
pub fn save_dialog_plan(message: f64, file: &Value, current_folder: &str) -> Value {
    let name = file_name(file);
    let selected = format!(
        "{current_folder}/{}",
        encode_uri_component(&safe_name(&name))
    );
    json!({
        "localSource": "",
        "message": message,
        "part": field_str(file, "part"),
        "name": name,
        "selectedFile": selected,
    })
}

/// The save dialog values for a file of an attached message already on disk.
pub fn nested_save_dialog_plan(source: &str, name: &str, current_folder: &str) -> Value {
    let selected = format!(
        "{current_folder}/{}",
        encode_uri_component(&safe_name(name))
    );
    json!({
        "localSource": source,
        "name": name,
        "selectedFile": selected,
    })
}

/// `copyFile`: copy a file that is here, or fetch it first (an image is copied as an image).
pub fn copy_plan(
    files: &Value,
    message: f64,
    file: &Value,
    offline: bool,
    now_ms: f64,
) -> Value {
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    let source = state_source(&state);
    if !source.is_empty() {
        let image = state_kind(&state, file) == "image";
        return json!({
            "action": "copy",
            "source": source,
            "image": image,
            "changed": false,
            "files": files.clone(),
        });
    }
    if !offline {
        let change = json!({
            "phase": "waiting",
            "op": "copy",
            "since": now_ms,
            "reason": "",
        });
        let next = patch_file(files, message, part, &change);
        return json!({
            "action": "fetch",
            "source": "",
            "image": false,
            "changed": true,
            "files": next,
        });
    }
    json!({
        "action": "none",
        "source": "",
        "image": false,
        "changed": false,
        "files": files.clone(),
    })
}

/// The payload of `saveAll`: each file's part and name.
pub fn save_all_list(attachments: &[Value]) -> Value {
    Value::Array(
        attachments
            .iter()
            .map(|file| {
                json!({
                    "part": field(file, "part").cloned().unwrap_or(Value::Null),
                    "name": field(file, "name").cloned().unwrap_or(Value::Null),
                })
            })
            .collect(),
    )
}

/// Which operation `retry` repeats from the failed state.
pub fn retry_plan(files: &Value, message: f64, file: &Value) -> Value {
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    let op = field_str(&state, "op");
    if op == "save" && js_truthy(field(&state, "target")) {
        json!({
            "kind": "save",
            "target": field_string(&state, "target"),
        })
    } else if op == "open" {
        json!({"kind": "open", "target": ""})
    } else {
        json!({"kind": "fetch", "target": ""})
    }
}

/// The folder of a file URL, for "Show in folder".
pub fn folder_of(file: &str) -> String {
    match file.rfind('/') {
        Some(at) => file[..at].to_owned(),
        None => file.to_owned(),
    }
}

/// The saved file of a message's attachment, or empty.
pub fn saved_file(files: &Value, message: f64, part: &str) -> String {
    let state = file_state(files, message, part);
    match field(&state, "savedFile") {
        Some(value) if js_truthy(Some(value)) => js_string(value),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// Tiles and file menu
// ---------------------------------------------------------------------------------------------

fn js_round(value: f64) -> f64 {
    if value.is_finite() {
        (value + 0.5).floor()
    } else {
        value
    }
}

fn tile_plan(files: &Value, message: f64, file: &Value, offline: bool, menu_open: bool) -> Value {
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    let here = !state_source(&state).is_empty();
    let kind = state_kind(&state, file);
    let phase = field_str(&state, "phase");
    let reason = field_str(&state, "reason");
    let failed = phase == "failed" && reason != "offline";
    let share = progress_of(&state);
    let damaged = info_damaged(&state);
    let source = if here && !damaged {
        state_source(&state)
    } else {
        String::new()
    };
    let thumbnail = if damaged {
        String::new()
    } else {
        match field(&state, "thumbnail") {
            None | Some(Value::Null) => String::new(),
            Some(value) => js_string(value),
        }
    };
    let progress = if share >= 0.0 {
        js_round(share * 100.0) as i64
    } else {
        -1
    };
    let tile_phase = if reason == "gone" {
        "gone"
    } else if failed {
        "failed"
    } else if phase == "downloading" && !here {
        "downloading"
    } else if phase == "saved" {
        "saved"
    } else {
        "rest"
    };
    json!({
        "kind": kind,
        "source": source,
        "thumbnail": thumbnail,
        "progress": progress,
        "phase": tile_phase,
        "offline": offline && !here,
        "runsCode": runs_code(&file_name(file)),
        "menuOpen": menu_open,
    })
}

/// What a tile shows for one file (`tileOf`), without its display name and size text.
pub fn tile_of(
    files: &Value,
    message: f64,
    file: &Value,
    offline: bool,
    menu_visible: bool,
    menu_message: f64,
    menu_part: &str,
) -> Value {
    let menu_open = menu_visible
        && menu_message == message
        && field_str(file, "part") == menu_part;
    tile_plan(files, message, file, offline, menu_open)
}

/// The state of the file menu for one attachment.
pub fn file_menu_plan(
    files: &Value,
    message: f64,
    part: &str,
    attachments: &[Value],
    offline: bool,
    visible: bool,
) -> Value {
    let mut index = -1i64;
    let mut file: Option<&Value> = None;
    for (position, attachment) in attachments.iter().enumerate() {
        if field_str(attachment, "part") == part {
            index = position as i64;
            file = Some(attachment);
            break;
        }
    }
    let state = file_state(files, message, part);
    let tile = match file {
        Some(file) => tile_plan(files, message, file, offline, visible),
        None => json!({}),
    };
    let kind = field_str(&tile, "kind");
    let text_file = kind == "text" || kind == "code";
    let runs = field(&tile, "runsCode")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let unavailable_kind = if field(&tile, "offline")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        "offline"
    } else if field_str(&tile, "phase") == "gone" {
        "gone"
    } else {
        ""
    };
    json!({
        "file": file.cloned().unwrap_or(Value::Null),
        "index": index,
        "tile": tile,
        "unavailableKind": unavailable_kind,
        "textFile": text_file,
        "previewVisible": !runs || text_file,
        "openVisible": !runs,
        "saveAllVisible": attachments.len() > 1,
        "showInFolder": js_truthy(field(&state, "savedFile")),
    })
}

/// The part of the attachment at `index`, or empty when there is no such attachment.
pub fn attachment_part_at(attachments: &[Value], index: i32) -> String {
    if index < 0 {
        return String::new();
    }
    attachments
        .get(index as usize)
        .map(|attachment| field_str(attachment, "part").to_owned())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Previewer
// ---------------------------------------------------------------------------------------------

/// The previewer phase of the file shown (attachments.md S1–S12).
pub fn local_preview_phase(info: &Value) -> &'static str {
    if field(info, "damaged").is_some_and(|value| js_truthy(Some(value))) {
        return "cannotRead";
    }
    let kind = field_str(info, "kind");
    if kind == "program" {
        return "blocked";
    }
    if kind == "image"
        && field_f64(info, "width", 0.0) * field_f64(info, "height", 0.0)
            > PREVIEW_IMAGE_PIXELS
    {
        return "imageTooLarge";
    }
    if kind == "other" {
        return "unsupported";
    }
    "ready"
}

/// `previewPhase`: local inspection, errors, offline, too large, else loading.
pub fn preview_phase(
    file: &Value,
    state: &Value,
    offline: bool,
    preview_limit: f64,
) -> &'static str {
    let here = !state_source(state).is_empty();
    let info = field(state, "info");
    if here && js_truthy(info) {
        return local_preview_phase(info.unwrap());
    }
    let reason = field_str(state, "reason");
    if reason == "gone" {
        return "gone";
    }
    if reason == "busy" {
        return "busy";
    }
    if field_str(state, "phase") == "failed" && reason != "offline" {
        return "failed";
    }
    if offline || reason == "offline" {
        return "offline";
    }
    if field_f64(file, "size", 0.0) > preview_limit && !in_flight(state) {
        return "tooLarge";
    }
    "loading"
}

/// `showPreviewFile`: start a download for a previewable file, marked as started by the previewer.
pub fn show_preview_plan(
    files: &Value,
    message: f64,
    file: &Value,
    offline: bool,
    now_ms: f64,
) -> Value {
    if !file.is_object() || field_f64(file, "size", 0.0) > PREVIEW_LIMIT {
        return change_plan(files.clone(), false, false);
    }
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    let before = in_flight(&state);
    let fetched = fetch_plan(files, message, file, "fetch", offline, now_ms);
    let call = fetched["call"].as_bool().unwrap_or(false);
    let mut next = fetched["files"].clone();
    let mut changed = fetched["changed"].as_bool().unwrap_or(false);
    if call && !before {
        let after = file_state(&next, message, part);
        if in_flight(&after) {
            next = patch_file(&next, message, part, &json!({"byPreview": true}));
            changed = true;
        }
    }
    change_plan(next, call, changed)
}

/// Closing the previewer cancels the downloads it started and nothing else.
pub fn cancel_preview_plan(files: &Value, attachments: &[Value], message: f64) -> Value {
    let mut next = files.clone();
    let mut calls: Vec<Value> = Vec::new();
    for attachment in attachments {
        let part = field_str(attachment, "part");
        let state = file_state(&next, message, part);
        let by_preview = js_truthy(field(&state, "byPreview"));
        let saving = js_truthy(field(&state, "saving"));
        if by_preview
            && in_flight(&state)
            && field_str(&state, "op") == "fetch"
            && !saving
        {
            calls.push(Value::String(part.to_owned()));
            let change = json!({
                "phase": "rest",
                "byPreview": false,
                "received": 0,
                "total": 0,
            });
            next = patch_file(&next, message, part, &change);
        }
    }
    json!({
        "calls": calls,
        "changed": !calls.is_empty(),
        "files": next,
    })
}

/// The previewer fields derived from the file's state.
pub fn preview_fields(
    files: &Value,
    message: f64,
    file: &Value,
    offline: bool,
    preview_limit: f64,
) -> Value {
    let has_file = file.is_object();
    let state = if has_file {
        file_state(files, message, field_str(file, "part"))
    } else {
        Value::Object(Map::new())
    };
    let kind = state_kind(&state, file);
    let phase = if has_file {
        preview_phase(file, &state, offline, preview_limit)
    } else {
        "loading"
    };
    let source = if !state_source(&state).is_empty() && js_truthy(field(&state, "info")) {
        state_source(&state)
    } else {
        String::new()
    };
    let share = progress_of(&state);
    let progress = if share.is_nan() { 0.0 } else { share.max(0.0) };
    let format = if let Some(info) = info_object(&state) {
        match info.get("format") {
            Some(value) if !value.is_null() => js_string(value),
            _ => preview_format(file, has_file),
        }
    } else {
        preview_format(file, has_file)
    };
    let animated = format == "GIF" || format == "WebP";
    let runs = has_file && runs_code(&file_name(file));
    let save_pending = strict_bool(&state, "saving") == Some(true) && in_flight(&state);
    let saved = js_truthy(field(&state, "savedFile"));
    let retry_at = field(&state, "retryAt").cloned().unwrap_or(Value::Null);
    json!({
        "kind": kind,
        "phase": phase,
        "source": source,
        "progress": progress,
        "format": format,
        "animated": animated,
        "runsCode": runs,
        "savePending": save_pending,
        "saved": saved,
        "retryAt": retry_at,
    })
}

fn preview_format(file: &Value, has_file: bool) -> String {
    if !has_file {
        return String::new();
    }
    let name = file_name(file);
    if name.contains('.') {
        name.rsplit_once('.')
            .map(|(_, extension)| extension.to_uppercase())
            .unwrap_or_default()
    } else {
        String::new()
    }
}

/// `onOfflineChanged`: reconnect resumes the previewer's download.
pub fn offline_resume_plan(
    files: &Value,
    message: f64,
    file: &Value,
    offline: bool,
    visible: bool,
    now_ms: f64,
    preview_limit: f64,
) -> Value {
    if offline || !visible || !file.is_object() {
        return change_plan(files.clone(), false, false);
    }
    let part = field_str(file, "part");
    let state = file_state(files, message, part);
    let mut next = files.clone();
    let mut changed = false;
    if field_str(&state, "reason") == "offline" {
        next = patch_file(&next, message, part, &json!({"phase": "rest", "reason": ""}));
        changed = true;
    }
    let mut call = false;
    if field_f64(file, "size", 0.0) <= preview_limit {
        let fetched = fetch_plan(&next, message, file, "fetch", false, now_ms);
        call = fetched["call"].as_bool().unwrap_or(false);
        next = fetched["files"].clone();
        changed = changed || fetched["changed"].as_bool().unwrap_or(false);
    }
    change_plan(next, call, changed)
}

/// `busyWait`: whether the busy retry timer runs and its next interval.
pub fn busy_wait_plan(
    files: &Value,
    message: f64,
    part: &str,
    visible: bool,
    now_ms: f64,
) -> Value {
    let state = file_state(files, message, part);
    let retry_at = number_value(field(&state, "retryAt")).unwrap_or(0.0);
    let running = visible && field_str(&state, "reason") == "busy" && retry_at > 0.0;
    let interval = (retry_at * 1000.0 - now_ms).max(1000.0);
    json!({
        "running": running,
        "interval": interval,
    })
}

/// `busyRetry`: the server's wait ended; try the file again now.
pub fn busy_retry_plan(
    files: &Value,
    message: f64,
    file: &Value,
    offline: bool,
    now_ms: f64,
) -> Value {
    if !file.is_object() {
        return change_plan(files.clone(), false, false);
    }
    let part = field_str(file, "part");
    let next = patch_file(
        files,
        message,
        part,
        &json!({"phase": "rest", "reason": ""}),
    );
    let fetched = fetch_plan(&next, message, file, "fetch", offline, now_ms);
    change_plan(
        fetched["files"].clone(),
        fetched["call"].as_bool().unwrap_or(false),
        true,
    )
}

/// `onDownloadRequested`: reset the file and download it now.
pub fn download_request_plan(
    files: &Value,
    message: f64,
    file: &Value,
    now_ms: f64,
) -> Value {
    let part = field_str(file, "part");
    let change = json!({
        "phase": "waiting",
        "op": "fetch",
        "since": now_ms,
        "reason": "",
    });
    json!({
        "changed": true,
        "files": patch_file(files, message, part, &change),
    })
}

// ---------------------------------------------------------------------------------------------
// AttachmentFiles signal plans
// ---------------------------------------------------------------------------------------------

/// `onProgress`: store progress only for a transfer in flight.
pub fn progress_plan(
    files: &Value,
    message: f64,
    part: &str,
    received: f64,
    total: f64,
) -> Value {
    let state = file_state(files, message, part);
    if in_flight(&state) {
        let next = patch_file(
            files,
            message,
            part,
            &json!({"received": received, "total": total}),
        );
        json!({"apply": true, "files": next})
    } else {
        json!({"apply": false, "files": files.clone()})
    }
}

fn find_attachment<'a>(attachments: &'a [Value], part: &str) -> Option<&'a Value> {
    attachments
        .iter()
        .find(|attachment| field_str(attachment, "part") == part)
}

/// `onFetched`: the file arrived; a waiting copy goes on to the clipboard.
pub fn fetched_plan(
    files: &Value,
    message: f64,
    part: &str,
    file: &str,
    info_json: &str,
    attachments: &[Value],
) -> Value {
    let state = file_state(files, message, part);
    let op = field_str(&state, "op");
    let copy = op == "copy" && in_flight(&state);
    let rest = (op == "fetch" || copy) && in_flight(&state);
    let mut change = Map::new();
    change.insert("source".into(), Value::String(file.to_owned()));
    change.insert("info".into(), parse_json_value(info_json));
    if rest {
        change.insert("phase".into(), Value::String("rest".into()));
    } else if let Some(phase) = field(&state, "phase") {
        change.insert("phase".into(), phase.clone());
    }
    if copy {
        change.insert("op".into(), Value::String("fetch".into()));
    } else if let Some(op) = field(&state, "op") {
        change.insert("op".into(), op.clone());
    }
    let next = patch_file(files, message, part, &Value::Object(change));
    let copy_file = if copy {
        find_attachment(attachments, part)
            .cloned()
            .unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    json!({
        "changed": true,
        "files": next,
        "copyFile": copy_file,
    })
}

/// `onOpened`: the desktop received the file; start the inspection fetch for its tile.
pub fn opened_plan(
    files: &Value,
    message: f64,
    part: &str,
    file: &str,
    attachments: &[Value],
) -> Value {
    let state = file_state(files, message, part);
    let ask = strict_bool(&state, "ask") == Some(true);
    let next = patch_file(
        files,
        message,
        part,
        &json!({"phase": "rest", "source": file}),
    );
    let found = find_attachment(attachments, part);
    let (fetch, name, mime) = match found {
        Some(attachment) => (true, file_name(attachment), file_mime(attachment)),
        None => (false, String::new(), String::new()),
    };
    json!({
        "changed": true,
        "files": next,
        "ask": ask,
        "fetch": fetch,
        "name": name,
        "mime": mime,
    })
}

/// `onSaved`: show the saved badge and toast, fetching the inspection copy when needed.
pub fn saved_plan(
    files: &Value,
    message: f64,
    part: &str,
    file: &str,
    now_ms: f64,
    attachments: &[Value],
) -> Value {
    if message < 0.0 {
        return json!({
            "kind": "local",
            "changed": false,
            "files": files.clone(),
        });
    }
    let change = json!({
        "phase": "saved",
        "since": now_ms,
        "savedFile": file,
        "saving": false,
    });
    let next = patch_file(files, message, part, &change);
    let Some(attachment) = find_attachment(attachments, part) else {
        return json!({
            "kind": "missing",
            "changed": true,
            "files": next,
        });
    };
    let state = file_state(&next, message, part);
    let fetch = state_source(&state).is_empty();
    json!({
        "kind": "saved",
        "changed": true,
        "files": next,
        "name": file_name(attachment),
        "mime": file_mime(attachment),
        "fetch": fetch,
    })
}

/// `onSavedAll`: whether some files were not on this computer yet.
pub fn saved_all_kind(missing: i32) -> &'static str {
    if missing > 0 { "partial" } else { "all" }
}

/// `onFailed`: a failed save returns to rest with a toast; a failed fetch marks the tile.
pub fn failed_plan(
    files: &Value,
    message: f64,
    part: &str,
    reason: &str,
    retry_at: f64,
) -> Value {
    if message < 0.0 {
        return json!({
            "kind": "local",
            "changed": false,
            "files": files.clone(),
        });
    }
    if reason == "write" {
        let next = patch_file(
            files,
            message,
            part,
            &json!({"phase": "rest", "saving": false}),
        );
        return json!({
            "kind": "write",
            "changed": true,
            "files": next,
        });
    }
    let next = patch_file(
        files,
        message,
        part,
        &json!({
            "phase": "failed",
            "reason": reason,
            "retryAt": retry_at,
            "saving": false,
        }),
    );
    json!({
        "kind": "failed",
        "changed": true,
        "files": next,
    })
}

/// A toast in the previewer when it is open, else over the reader.
pub fn file_toast_target(previewer_visible: bool) -> &'static str {
    if previewer_visible {
        "previewer"
    } else {
        "stack"
    }
}

/// Which save action the save dialog's Accept runs.
pub fn save_dialog_accept(local_source: &str) -> &'static str {
    if local_source.is_empty() {
        "message"
    } else {
        "local"
    }
}

/// `encodeURIComponent(part)` without throwing.
pub fn encode_uri_component(input: &str) -> String {
    fn unreserved(byte: u8) -> bool {
        byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            )
    }
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if unreserved(*byte) {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(part: &str, name: &str, mime: &str) -> Value {
        json!({"part": part, "name": name, "mime_type": mime, "size": 2048})
    }

    #[test]
    fn file_keys_state_patch_and_progress() {
        assert_eq!(file_key(23.0, "2"), "23/2");
        assert_eq!(file_key(-3.0, "x"), "-3/x");
        let files = json!({});
        let state = file_state(&files, 23.0, "2");
        assert_eq!(state, json!({}));
        let files = patch_file(&files, 23.0, "2", &json!({"phase": "waiting"}));
        assert_eq!(file_state(&files, 23.0, "2")["phase"], "waiting");
        assert!(in_flight(&file_state(&files, 23.0, "2")));
        let files = patch_file(&files, 23.0, "2", &json!({"received": 50, "total": 200}));
        assert_eq!(progress_of(&file_state(&files, 23.0, "2")), 0.25);
        assert_eq!(progress_of(&json!({})), -1.0);
        let files = patch_file(&files, 23.0, "2", &json!({"received": 500}));
        assert_eq!(progress_of(&file_state(&files, 23.0, "2")), 1.0);
        assert_eq!(declared_kind("a.pdf", ""), "pdf");
        assert_eq!(declared_kind("photo.jpg", ""), "image");
        assert_eq!(declared_kind("setup.exe", ""), "program");
    }

    #[test]
    fn pending_timer_advances_waiting_and_saved() {
        let files = json!({
            "1/a": {"phase": "waiting", "since": 100},
            "1/b": {"phase": "saved", "since": 100},
            "1/c": {"phase": "downloading", "since": 1},
        });
        assert!(has_pending(&files));
        let next = tick_files(&files, 1000.0, 500.0, 1000.0);
        assert_eq!(next["1/a"]["phase"], "downloading");
        assert_eq!(next["1/b"]["phase"], "saved");
        let later = tick_files(&next, 1100.0, 500.0, 1000.0);
        assert_eq!(later["1/b"]["phase"], "rest");
        assert!(!has_pending(&json!({"1/a": {"phase": "rest"}})));
        assert!(!has_pending(&json!({})));
    }

    #[test]
    fn lookup_plan_calls_once_per_message_with_files() {
        let messages = vec![
            json!({"id": 5, "attachments": [{"part": "1", "name": "a.pdf"}]}),
            json!({"id": -2, "attachments": [{"part": "1", "name": "x"}]}),
            json!({"id": 6, "attachments": []}),
            json!({"id": 7, "attachments": [{"part": "2", "name": "b.txt", "mime_type": "text/plain"}]}),
        ];
        let plan = lookup_plan(&messages, &json!({}));
        assert_eq!(plan["looked"], json!({"5": true, "7": true}));
        let calls = plan["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["message"], 5);
        assert_eq!(calls[0]["files"][0]["mime_type"], "");
        assert_eq!(calls[1]["files"][0]["mime_type"], "text/plain");
        let again = lookup_plan(&messages, &plan["looked"]);
        assert_eq!(again["calls"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn fetch_open_save_copy_decisions() {
        let file = file("1", "a.pdf", "application/pdf");
        let files = json!({});
        let plan = fetch_plan(&files, 5.0, &file, "fetch", false, 100.0);
        assert_eq!(plan["call"], true);
        let files = plan["files"].clone();
        assert_eq!(files["5/1"]["phase"], "waiting");
        assert_eq!(files["5/1"]["op"], "fetch");
        assert_eq!(fetch_plan(&files, 5.0, &file, "fetch", false, 200.0)["call"], false);
        assert_eq!(fetch_plan(&json!({}), -1.0, &file, "fetch", false, 100.0)["call"], false);
        assert_eq!(fetch_plan(&json!({}), 5.0, &file, "fetch", true, 100.0)["call"], false);

        // A file with its info does not fetch again.
        let here = json!({"5/1": {"source": "file:///a", "info": {"kind": "pdf"}}});
        assert_eq!(fetch_plan(&here, 5.0, &file, "fetch", false, 100.0)["call"], false);

        // Open: code is refused, another operation in flight is refused.
        let script = json!({"part": "1", "name": "run.sh", "mime_type": ""});
        assert_eq!(open_plan(&json!({}), 5.0, &script, false, 100.0)["call"], false);
        let open = open_plan(&json!({}), 5.0, &file, true, 100.0);
        assert_eq!(open["call"], true);
        assert_eq!(open["files"]["5/1"]["op"], "open");
        assert_eq!(open["files"]["5/1"]["ask"], true);
        assert_eq!(open_plan(&open["files"], 5.0, &file, false, 200.0)["call"], false);
        let fetching = json!({"5/1": {"phase": "downloading", "op": "fetch"}});
        assert_eq!(open_plan(&fetching, 5.0, &file, false, 200.0)["call"], true);
        assert_eq!(open_plan(&json!({}), -1.0, &file, false, 100.0)["call"], false);

        // Save: a file here only marks saving; a missing one starts a download save.
        let saved = save_plan(&here, 5.0, "1", "file:///tmp/a.pdf", 100.0);
        assert_eq!(saved["call"], true);
        assert_eq!(saved["files"]["5/1"]["saving"], true);
        assert_eq!(saved["files"]["5/1"]["phase"], Value::Null);
        let waiting = save_plan(&files, 5.0, "1", "file:///tmp/a.pdf", 100.0);
        assert_eq!(waiting["files"]["5/1"]["phase"], "waiting");
        assert_eq!(waiting["files"]["5/1"]["op"], "save");
        assert_eq!(save_plan(&files, -1.0, "1", "file:///tmp/a.pdf", 100.0)["call"], false);

        // Copy: a file here copies; a missing file fetches unless offline.
        let copy = copy_plan(&here, 5.0, &file, false, 100.0);
        assert_eq!(copy["action"], "copy");
        assert_eq!(copy["source"], "file:///a");
        assert_eq!(copy["image"], false);
        let image = copy_plan(
            &json!({"5/1": {"source": "file:///a", "info": {"kind": "image"}}}),
            5.0,
            &file,
            false,
            100.0,
        );
        assert_eq!(image["image"], true);
        let fetch = copy_plan(&json!({}), 5.0, &file, false, 100.0);
        assert_eq!(fetch["action"], "fetch");
        assert_eq!(fetch["files"]["5/1"]["op"], "copy");
        assert_eq!(copy_plan(&json!({}), 5.0, &file, true, 100.0)["action"], "none");
    }

    #[test]
    fn retry_folder_and_dialog_decisions() {
        let file = file("1", "a b.pdf", "");
        let files = json!({"5/1": {"op": "save", "target": "file:///tmp/x.pdf"}});
        assert_eq!(retry_plan(&files, 5.0, &file)["kind"], "save");
        assert_eq!(retry_plan(&files, 5.0, &file)["target"], "file:///tmp/x.pdf");
        assert_eq!(
            retry_plan(&json!({"5/1": {"op": "open"}}), 5.0, &file)["kind"],
            "open"
        );
        assert_eq!(retry_plan(&json!({}), 5.0, &file)["kind"], "fetch");
        assert_eq!(folder_of("file:///tmp/a b.pdf"), "file:///tmp");
        assert_eq!(folder_of("file:///tmp/"), "file:///tmp");
        assert_eq!(folder_of("abc"), "abc");
        assert_eq!(
            saved_file(&json!({"5/1": {"savedFile": "file:///tmp/a"}}), 5.0, "1"),
            "file:///tmp/a"
        );
        assert_eq!(saved_file(&json!({}), 5.0, "1"), "");

        let plan = save_dialog_plan(5.0, &file, "file:///tmp");
        assert_eq!(plan["message"], 5.0);
        assert_eq!(plan["part"], "1");
        assert_eq!(plan["name"], "a b.pdf");
        assert_eq!(plan["selectedFile"], "file:///tmp/a%20b.pdf");
        assert_eq!(plan["localSource"], "");
        let nested = nested_save_dialog_plan("file:///tmp/a.eml", "x y.txt", "file:///tmp");
        assert_eq!(nested["localSource"], "file:///tmp/a.eml");
        assert_eq!(nested["selectedFile"], "file:///tmp/x%20y.txt");
        assert_eq!(encode_uri_component("a/b?c=d"), "a%2Fb%3Fc%3Dd");
    }

    #[test]
    fn tiles_map_state_to_display_fields() {
        let file = file("1", "a.jpg", "image/jpeg");
        let files = json!({
            "5/1": {"source": "file:///tmp/a.jpg", "info": {"kind": "image", "damaged": false},
                    "received": 50, "total": 200, "phase": "downloading"}
        });
        let tile = tile_of(&files, 5.0, &file, false, false, -1.0, "");
        assert_eq!(tile["kind"], "image");
        assert_eq!(tile["source"], "file:///tmp/a.jpg");
        assert_eq!(tile["phase"], "rest");
        assert_eq!(tile["progress"], 25);
        assert_eq!(tile["offline"], false);
        assert_eq!(tile["runsCode"], false);
        let mine = tile_of(&files, 5.0, &file, true, true, 5.0, "1");
        assert_eq!(mine["menuOpen"], true);
        assert_eq!(mine["offline"], false);

        let downloading = json!({"5/1": {"phase": "downloading", "received": 1, "total": 3}});
        let tile = tile_of(&downloading, 5.0, &file, true, false, -1.0, "");
        assert_eq!(tile["phase"], "downloading");
        assert_eq!(tile["progress"], 33);
        assert_eq!(tile["offline"], true);
        assert_eq!(tile["source"], "");

        let damaged = json!({"5/1": {"source": "file:///tmp/a.jpg", "thumbnail": "file:///t.png",
            "info": {"kind": "image", "damaged": true}, "phase": "failed", "reason": "gone"}});
        let tile = tile_of(&damaged, 5.0, &file, false, false, -1.0, "");
        assert_eq!(tile["phase"], "gone");
        assert_eq!(tile["source"], "");
        assert_eq!(tile["thumbnail"], "");

        let failed = json!({"5/1": {"phase": "failed", "reason": "failed"}});
        let tile = tile_of(&failed, 5.0, &file, false, false, -1.0, "");
        assert_eq!(tile["phase"], "failed");
        let offline_failed = json!({"5/1": {"phase": "failed", "reason": "offline"}});
        assert_eq!(
            tile_of(&offline_failed, 5.0, &file, false, false, -1.0, "")["phase"],
            "rest"
        );
        let saved = json!({"5/1": {"phase": "saved"}});
        assert_eq!(
            tile_of(&saved, 5.0, &file, false, false, -1.0, "")["phase"],
            "saved"
        );
    }

    #[test]
    fn preview_phases_follow_local_errors_and_limits() {
        let file = json!({"part": "1", "name": "big.pdf", "mime_type": "", "size": 30 * 1024 * 1024});
        assert_eq!(local_preview_phase(&json!({"damaged": true})), "cannotRead");
        assert_eq!(local_preview_phase(&json!({"kind": "program"})), "blocked");
        assert_eq!(local_preview_phase(&json!({"kind": "other"})), "unsupported");
        assert_eq!(
            local_preview_phase(&json!({"kind": "image", "width": 20000, "height": 20000})),
            "imageTooLarge"
        );
        assert_eq!(
            local_preview_phase(&json!({"kind": "image", "width": 100, "height": 100})),
            "ready"
        );
        let here = json!({"source": "file:///a", "info": {"kind": "pdf"}});
        assert_eq!(preview_phase(&file, &here, false, PREVIEW_LIMIT), "ready");
        assert_eq!(preview_phase(&file, &json!({"reason": "gone"}), false, PREVIEW_LIMIT), "gone");
        assert_eq!(preview_phase(&file, &json!({"reason": "busy"}), false, PREVIEW_LIMIT), "busy");
        assert_eq!(
            preview_phase(&file, &json!({"phase": "failed", "reason": "auth"}), false, PREVIEW_LIMIT),
            "failed"
        );
        assert_eq!(preview_phase(&file, &json!({}), true, PREVIEW_LIMIT), "offline");
        assert_eq!(preview_phase(&file, &json!({}), false, PREVIEW_LIMIT), "tooLarge");
        assert_eq!(
            preview_phase(&file, &json!({"phase": "waiting"}), false, PREVIEW_LIMIT),
            "loading"
        );
    }

    #[test]
    fn preview_plan_marks_preview_download_and_cancel_clears_it() {
        let file = file("1", "a.pdf", "application/pdf");
        let files = json!({});
        let plan = show_preview_plan(&files, 5.0, &file, false, 100.0);
        assert_eq!(plan["call"], true);
        let files = plan["files"].clone();
        assert_eq!(files["5/1"]["byPreview"], true);
        assert_eq!(files["5/1"]["op"], "fetch");
        assert_eq!(cancel_preview_plan(&files, &[file.clone()], 5.0)["calls"], json!(["1"]));
        let cancelled = cancel_preview_plan(&files, &[file.clone()], 5.0);
        assert_eq!(cancelled["files"]["5/1"]["phase"], "rest");
        assert_eq!(cancelled["files"]["5/1"]["byPreview"], false);

        let saved = json!({"5/1": {"phase": "waiting", "op": "fetch", "byPreview": true, "saving": true}});
        assert_eq!(cancel_preview_plan(&saved, &[file.clone()], 5.0)["calls"], json!([]));
        let too_big = json!({"part": "1", "name": "big.pdf", "size": 30 * 1024 * 1024});
        assert_eq!(show_preview_plan(&files, 5.0, &too_big, false, 100.0)["call"], false);
        let none = cancel_preview_plan(&json!({}), &[], 5.0);
        assert_eq!(none["calls"], json!([]));
        assert_eq!(none["changed"], false);
    }

    #[test]
    fn preview_fields_map_state_and_file() {
        let file = file("1", "clip.webp", "");
        let files = json!({
            "5/1": {"source": "file:///clip.webp", "info": {"kind": "image", "format": "WebP"},
                    "saving": true, "received": 2, "total": 4, "retryAt": 90, "savedFile": "file:///s"}
        });
        let fields = preview_fields(&files, 5.0, &file, false, PREVIEW_LIMIT);
        assert_eq!(fields["kind"], "image");
        assert_eq!(fields["phase"], "ready");
        assert_eq!(fields["source"], "file:///clip.webp");
        assert_eq!(fields["progress"], 0.5);
        assert_eq!(fields["format"], "WebP");
        assert_eq!(fields["animated"], true);
        assert_eq!(fields["savePending"], false);
        assert_eq!(fields["saved"], true);
        assert_eq!(fields["retryAt"], 90);
        let raw = preview_fields(&json!({}), 5.0, &file, false, PREVIEW_LIMIT);
        assert_eq!(raw["kind"], "image");
        assert_eq!(raw["format"], "WEBP");
        assert_eq!(raw["animated"], false);
        assert_eq!(raw["phase"], "loading");
        assert_eq!(raw["progress"], 0.0);
    }

    #[test]
    fn signal_plans_update_state_and_actions() {
        let file = file("1", "a.pdf", "application/pdf");
        let attachments = vec![file.clone()];
        let files = json!({"5/1": {"phase": "waiting", "op": "fetch", "received": 1, "total": 2}});
        let progress = progress_plan(&files, 5.0, "1", 10.0, 20.0);
        assert_eq!(progress["apply"], true);
        assert_eq!(progress["files"]["5/1"]["received"], 10.0);
        assert_eq!(progress_plan(&json!({"5/1": {"phase": "rest"}}), 5.0, "1", 1.0, 2.0)["apply"], false);

        let fetched = fetched_plan(
            &files,
            5.0,
            "1",
            "file:///a.pdf",
            r#"{"kind":"pdf","damaged":false}"#,
            &attachments,
        );
        assert_eq!(fetched["files"]["5/1"]["phase"], "rest");
        assert_eq!(fetched["files"]["5/1"]["info"]["kind"], "pdf");
        assert_eq!(fetched["copyFile"], Value::Null);

        let copy_wait = json!({"5/1": {"phase": "waiting", "op": "copy"}});
        let fetched_copy = fetched_plan(&copy_wait, 5.0, "1", "file:///a.pdf", "{}", &attachments);
        assert_eq!(fetched_copy["files"]["5/1"]["op"], "fetch");
        assert_eq!(fetched_copy["files"]["5/1"]["phase"], "rest");
        assert_eq!(fetched_copy["copyFile"]["name"], "a.pdf");

        let opened = opened_plan(
            &json!({"5/1": {"phase": "waiting", "op": "open", "ask": true}}),
            5.0,
            "1",
            "file:///a.pdf",
            &attachments,
        );
        assert_eq!(opened["ask"], true);
        assert_eq!(opened["fetch"], true);
        assert_eq!(opened["name"], "a.pdf");
        assert_eq!(opened["files"]["5/1"]["phase"], "rest");
        assert_eq!(opened["files"]["5/1"]["source"], "file:///a.pdf");

        let saved = saved_plan(&json!({}), 5.0, "1", "file:///tmp/a.pdf", 100.0, &attachments);
        assert_eq!(saved["kind"], "saved");
        assert_eq!(saved["name"], "a.pdf");
        assert_eq!(saved["fetch"], true);
        assert_eq!(saved["files"]["5/1"]["phase"], "saved");
        let saved_here = saved_plan(
            &json!({"5/1": {"source": "file:///a.pdf"}}),
            5.0,
            "1",
            "file:///tmp/a.pdf",
            100.0,
            &attachments,
        );
        assert_eq!(saved_here["fetch"], false);
        assert_eq!(saved_plan(&json!({}), -1.0, "a.pdf", "file:///tmp/a", 100.0, &[] )["kind"], "local");
        assert_eq!(saved_plan(&json!({}), 5.0, "9", "file:///tmp/a", 100.0, &attachments)["kind"], "missing");
        assert_eq!(saved_all_kind(1), "partial");
        assert_eq!(saved_all_kind(0), "all");

        let write = failed_plan(
            &json!({"5/1": {"phase": "waiting", "op": "save", "saving": true}}),
            5.0,
            "1",
            "write",
            0.0,
        );
        assert_eq!(write["kind"], "write");
        assert_eq!(write["files"]["5/1"]["phase"], "rest");
        assert_eq!(write["files"]["5/1"]["saving"], false);
        let failed = failed_plan(&json!({}), 5.0, "1", "busy", 123.0);
        assert_eq!(failed["kind"], "failed");
        assert_eq!(failed["files"]["5/1"]["phase"], "failed");
        assert_eq!(failed["files"]["5/1"]["retryAt"], 123.0);
        assert_eq!(failed_plan(&json!({}), -1.0, "1", "write", 0.0)["kind"], "local");
    }

    #[test]
    fn file_menu_marks_items_and_unavailable_reason() {
        let files_list = vec![file("1", "a.pdf", ""), file("2", "run.sh", "")];
        let files = json!({});
        let menu = file_menu_plan(&files, 5.0, "1", &files_list, true, true);
        assert_eq!(menu["index"], 0);
        assert_eq!(menu["file"]["part"], "1");
        assert_eq!(menu["unavailableKind"], "offline");
        assert_eq!(menu["textFile"], false);
        assert_eq!(menu["previewVisible"], true);
        assert_eq!(menu["openVisible"], true);
        assert_eq!(menu["saveAllVisible"], true);
        assert_eq!(menu["showInFolder"], false);
        assert_eq!(menu["tile"]["menuOpen"], true);

        let script = file_menu_plan(&files, 5.0, "2", &files_list, false, true);
        assert_eq!(script["index"], 1);
        assert_eq!(script["textFile"], true); // .sh is code
        assert_eq!(script["openVisible"], false);
        assert_eq!(script["previewVisible"], true);
        let missing = file_menu_plan(&files, 5.0, "9", &files_list, false, false);
        assert_eq!(missing["index"], -1);
        assert_eq!(missing["file"], Value::Null);
        assert_eq!(attachment_part_at(&files_list, 1), "2");
        assert_eq!(attachment_part_at(&files_list, 9), "");
        let saved = file_menu_plan(
            &json!({"5/1": {"savedFile": "file:///tmp/a"}}),
            5.0,
            "1",
            &files_list,
            false,
            false,
        );
        assert_eq!(saved["showInFolder"], true);
    }

    #[test]
    fn offline_busy_download_and_toast_plans() {
        let pdf = file("1", "a.pdf", "");
        let files = json!({"5/1": {"phase": "failed", "reason": "offline"}});
        let resume = offline_resume_plan(&files, 5.0, &pdf, false, true, 100.0, PREVIEW_LIMIT);
        assert_eq!(resume["call"], true);
        assert_eq!(resume["files"]["5/1"]["phase"], "waiting");
        assert_eq!(resume["files"]["5/1"]["reason"], "");
        assert_eq!(offline_resume_plan(&files, 5.0, &pdf, true, true, 100.0, PREVIEW_LIMIT)["call"], false);
        assert_eq!(offline_resume_plan(&files, 5.0, &pdf, false, false, 100.0, PREVIEW_LIMIT)["call"], false);

        let busy_files = json!({"5/1": {"reason": "busy", "retryAt": 10}});
        let wait = busy_wait_plan(&busy_files, 5.0, "1", true, 5000.0);
        assert_eq!(wait["running"], true);
        assert_eq!(wait["interval"], 5000.0);
        assert_eq!(busy_wait_plan(&busy_files, 5.0, "1", false, 5000.0)["running"], false);
        assert_eq!(busy_wait_plan(&json!({}), 5.0, "1", true, 5000.0)["interval"], 1000.0);
        let retry = busy_retry_plan(&busy_files, 5.0, &pdf, false, 12000.0);
        assert_eq!(retry["call"], true);
        assert_eq!(retry["files"]["5/1"]["phase"], "waiting");
        assert_eq!(retry["files"]["5/1"]["reason"], "");

        let download = download_request_plan(&json!({"5/1": {"received": 4}}), 5.0, &pdf, 100.0);
        assert_eq!(download["files"]["5/1"]["phase"], "waiting");
        assert_eq!(download["files"]["5/1"]["op"], "fetch");
        assert_eq!(download["files"]["5/1"]["received"], 4);
        assert_eq!(file_toast_target(true), "previewer");
        assert_eq!(file_toast_target(false), "stack");
        assert_eq!(save_dialog_accept(""), "message");
        assert_eq!(save_dialog_accept("file:///a"), "local");

        let list = save_all_list(&[pdf.clone(), file("2", "b", "")]);
        assert_eq!(list[0]["part"], "1");
        assert_eq!(list[1]["name"], "b");
    }
}
