//! Toolkit-free state and rules for the reader's secondary windows and cards:
//! `ReaderWindow.qml`, `DraftAttachmentPreview.qml`, `OriginalFrame.qml`, `OriginalParts.qml`,
//! `SourceView.qml` and `OutgoingCard.qml`.
//!
//! QML keeps the item tree, dialogs, menus, animations, focus, timers, localized text,
//! formatting, clipboard/file/portal calls and imperative Qt object mutations. Functions here
//! take primitive values or JSON text and return decisions, values or JSON plans. Existing
//! attachment, stack, source and link rules are reused rather than duplicated.

use mailbox_sync::safe_name;
use serde_json::{Map, Value, json};

use crate::{attachment_rules, message_attachments, message_stack};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

fn field_str<'a>(value: &'a Value, key: &str) -> &'a str {
    field(value, key).and_then(Value::as_str).unwrap_or("")
}

fn value_f64(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|number| number as f64))
        .or_else(|| value.as_u64().map(|number| number as f64))
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    field(value, key).and_then(value_f64).unwrap_or(default)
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

fn field_bool(value: &Value, key: &str) -> bool {
    js_truthy(field(value, key))
}

fn js_number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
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

fn parse_array(text: &str) -> Vec<Value> {
    match parse(text) {
        Value::Array(items) => items,
        _ => Vec::new(),
    }
}

fn array_index(index: f64, length: usize) -> Option<usize> {
    if index.is_finite()
        && index >= 0.0
        && index.fract() == 0.0
        && index < length as f64
    {
        Some(index as usize)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// ReaderWindow
// ---------------------------------------------------------------------------------------------

/// Whether the window's own close runs now: during quit, or before its content loaded.
pub fn closing_allowed(quitting: bool, loaded: bool) -> bool {
    quitting || !loaded
}

/// The toast fields of a `showToast` call. The callback itself stays in QML.
pub fn show_toast_plan(options_json: &str, has_action: bool) -> String {
    let options = parse(options_json);
    to_json(json!({
        "message": field_str(&options, "message"),
        "tone": field_str(&options, "tone"),
        "action": field_str(&options, "action"),
        "perform": has_action,
    }))
}

/// The toast fields of `notify(text)`: one short error sentence.
pub fn notify_plan(text: &str) -> String {
    to_json(json!({
        "message": text,
        "tone": "error",
        "action": "",
        "perform": false,
    }))
}

/// How a reader window answers a reply command: ignore, refuse a blocked forward, open a compose
/// window, or quote the selected text.
pub fn answer_plan(kind: &str, message: f64, blocked: &str) -> String {
    if message < 0.0 {
        return to_json(json!({"kind": "ignore"}));
    }
    if kind == "forward" {
        if !blocked.is_empty() {
            return to_json(json!({"kind": "notify", "message": blocked}));
        }
        return to_json(json!({
            "kind": "forward",
            "compose": kind,
            "message": json_number(message),
        }));
    }
    to_json(json!({
        "kind": "selection",
        "compose": kind,
        "message": json_number(message),
    }))
}

/// The selected text a reply quotes: only non-blank selections, as they are.
pub fn reply_selection(text: &str) -> String {
    if text.trim().is_empty() {
        String::new()
    } else {
        text.to_owned()
    }
}

/// Reply all only where the message allows it and the command asks for all.
pub fn reply_kind(all: bool, can_reply_all: bool) -> &'static str {
    if all && can_reply_all {
        "replyAll"
    } else {
        "reply"
    }
}

/// Whether the reply key (R or Shift R) asks for Reply all, given Settings' default.
pub fn reply_by_key_all(other: bool, default_reply_all: bool) -> bool {
    default_reply_all != other
}

/// The short name the reply bar shows: the sender's first word, or the recipient's when the
/// newest message is your own.
pub fn reply_bar_name(from: &str, to_json: &str) -> String {
    let to = parse_array(to_json);
    let who = if from != "You" {
        from.to_owned()
    } else {
        let first = to.first().cloned().unwrap_or(Value::Object(Map::new()));
        let name = field_str(&first, "name");
        if !name.is_empty() {
            name.to_owned()
        } else {
            let email = field_str(&first, "email");
            email.split('@').next().unwrap_or("").to_owned()
        }
    };
    who.split(' ').next().unwrap_or("").to_owned()
}

/// The reply bar shows when there is someone to answer, no draft, and no reply bar held.
pub fn reply_bar_visible(has_answered: bool, has_draft: bool, holds_reply_bar: bool) -> bool {
    has_answered && !has_draft && !holds_reply_bar
}

/// Forward is off while a reply has not settled and forwarding is blocked.
pub fn reply_bar_forward_offline(has_answered: bool, blocked: bool) -> bool {
    has_answered && blocked
}

/// The reader keys work while the thread is loaded and no menu is open.
pub fn reader_keys_enabled(has_thread: bool, menus_open: bool) -> bool {
    has_thread && !menus_open
}

/// A quick send is on its way when its card is added at the end of the page.
pub fn outgoing_card_follow(shown: &str, at_y_end: bool) -> bool {
    at_y_end && matches!(shown, "submitting" | "pending" | "sending")
}

/// The thread row came back null after this window asked to read it: the thread is gone.
pub fn thread_gone(window_thread: f64, event_id: f64, asked: bool, json: &str) -> bool {
    window_thread == event_id
        && asked
        && matches!(serde_json::from_str::<Value>(json), Ok(Value::Null))
}

/// Whether a change to the images allow list is a real difference to copy (the list only grows).
pub fn images_from_sync(current_len: f64, incoming_len: f64) -> bool {
    current_len != incoming_len
}

/// Whether a move took this window's thread away.
pub fn moved_includes(ids_json: &str, thread: f64) -> bool {
    parse_array(ids_json)
        .iter()
        .any(|id| value_f64(id).is_some_and(|id| id == thread))
}

// ---------------------------------------------------------------------------------------------
// DraftAttachmentPreview
// ---------------------------------------------------------------------------------------------

fn draft_key_value(file: &Value) -> String {
    let draft = field(file, "draftId").cloned().unwrap_or(Value::Null);
    let file_id = field(file, "fileId").cloned().unwrap_or(Value::Null);
    to_json(Value::Array(vec![draft, file_id]))
}

/// The key of a draft attachment: `JSON.stringify([draftId, fileId])`.
pub fn draft_key(file_json: &str) -> String {
    draft_key_value(&parse(file_json))
}

/// Whether the attachment has both IDs a private draft copy needs.
fn draft_file_ready_value(file: &Value) -> bool {
    file.is_object() && field_bool(file, "draftId") && field_bool(file, "fileId")
}

pub fn draft_file_ready(file_json: &str) -> bool {
    draft_file_ready_value(&parse(file_json))
}

/// What `localFile` does after it checks the IDs: use the cached copy, wait for a pending
/// preparation, or ask the composer for one. `downloaded` is the original's copy to fall back to
/// before the first draft save.
pub fn draft_local_plan(file_json: &str, has_cache: bool, has_pending: bool) -> String {
    let file = parse(file_json);
    if !draft_file_ready_value(&file) {
        return to_json(json!({"kind": "reject", "downloaded": ""}));
    }
    if has_cache {
        return to_json(json!({"kind": "cache", "downloaded": ""}));
    }
    if has_pending {
        return to_json(json!({"kind": "pending", "downloaded": ""}));
    }
    let forwarded = field_bool(&file, "forwarded");
    let source = field_str(&file, "sourceUrl");
    let downloaded = if forwarded && source.starts_with("file://") {
        source
    } else {
        ""
    };
    to_json(json!({"kind": "prepare", "downloaded": downloaded}))
}

/// How a composer's draft-file answer settles the waiting calls.
pub fn prepared_plan(copy: &str, error: &str, path: &str, calls: f64) -> String {
    if calls <= 0.0 {
        return to_json(json!({"kind": "ignore"}));
    }
    let mut error_text = error.to_owned();
    let mut path_text = path.to_owned();
    let mut use_copy = false;
    if !error_text.is_empty() && !copy.is_empty() {
        error_text.clear();
        path_text.clear();
        use_copy = true;
    }
    if error_text.is_empty() && (use_copy || !path_text.is_empty()) {
        return to_json(json!({
            "kind": "store",
            "useCopy": use_copy,
            "copy": if use_copy { copy } else { "" },
            "path": if use_copy { "" } else { path_text.as_str() },
        }));
    }
    to_json(json!({"kind": "fail", "error": error_text}))
}

fn attachment_mime_value(file: &Value) -> String {
    let mime = match field(file, "mime_type") {
        Some(value) if !value.is_null() => Some(value),
        _ => field(file, "mimeType"),
    };
    match mime {
        Some(value) if !value.is_null() => value
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| value.to_string()),
        _ => String::new(),
    }
}

/// `f.mime_type ?? f.mimeType ?? ""`.
pub fn attachment_mime(file_json: &str) -> String {
    attachment_mime_value(&parse(file_json))
}

/// The previewer phase of a local inspection (`attachment_ui.md` S1–S12).
pub fn local_phase(info_json: &str) -> String {
    let info = parse(info_json);
    if !info.is_object() {
        return "loading".into();
    }
    message_attachments::local_preview_phase(&info).to_owned()
}

/// The file's shown kind: its inspected kind, else the kind its name and MIME type declare.
pub fn draft_kind(current_json: &str, inspection_json: &str) -> String {
    let inspection = parse(inspection_json);
    if let Some(kind) = field(&inspection, "kind").and_then(Value::as_str) {
        return kind.to_owned();
    }
    let current = parse(current_json);
    if !current.is_object() {
        return "other".into();
    }
    let mime = attachment_mime_value(&current);
    message_attachments::declared_kind(field_str(&current, "name"), &mime).to_owned()
}

/// The format: the inspection's format, else the name's extension in upper case.
pub fn draft_format(current_json: &str, inspection_json: &str) -> String {
    let inspection = parse(inspection_json);
    if let Some(format) = field(&inspection, "format").and_then(Value::as_str) {
        return format.to_owned();
    }
    let current = parse(current_json);
    let name = field_str(&current, "name");
    name.rsplit('.').next().unwrap_or("").to_uppercase()
}

pub fn draft_animated(format: &str) -> bool {
    format == "GIF" || format == "WebP"
}

pub fn draft_runs_code(current_json: &str) -> bool {
    let current = parse(current_json);
    if !current.is_object() {
        return false;
    }
    attachment_rules::runs_code(field_str(&current, "name"))
}

pub fn draft_saved(current_json: &str, saved_files_json: &str) -> bool {
    let current = parse(current_json);
    if !current.is_object() {
        return false;
    }
    let saved = parse(saved_files_json);
    js_truthy(field(&saved, &draft_key_value(&current)))
}

/// What `showFiles` does: ignore a missing item, otherwise show it.
pub fn draft_show_allowed(attachments_json: &str, at: f64) -> bool {
    let items = parse_array(attachments_json);
    array_index(at, items.len()).is_some_and(|index| js_truthy(items.get(index)))
}

/// Whether `openFile` may hand the file to the desktop (never a program).
pub fn draft_open_plan(file_json: &str, ask: bool) -> String {
    let file = parse(file_json);
    if !file.is_object() || attachment_rules::runs_code(field_str(&file, "name")) {
        return to_json(json!({"kind": "ignore"}));
    }
    to_json(json!({"kind": "launch", "ask": ask}))
}

/// Whether `copyFile` copies the file as an image (it puts its pixels on the clipboard).
pub fn draft_copy_image(file_json: &str) -> bool {
    let file = parse(file_json);
    if !file.is_object() {
        return false;
    }
    let mime = attachment_mime_value(&file);
    message_attachments::declared_kind(field_str(&file, "name"), &mime) == "image"
}

/// The save dialog's fields for a local copy. The suggested name is made safe and URI-encoded.
pub fn save_dialog_plan(source: &str, name: &str, file_key: &str, folder: &str) -> String {
    let selected = format!(
        "{folder}/{}",
        message_attachments::encode_uri_component(&safe_name(name))
    );
    to_json(json!({
        "source": source,
        "name": name,
        "fileKey": file_key,
        "selectedFile": selected,
    }))
}

/// Links the previewer opens outside Mailbox: http, https and mailto only.
pub fn external_link_allowed(url: &str) -> bool {
    !message_stack::link_route(url).is_empty()
}

// ---------------------------------------------------------------------------------------------
// OriginalFrame
// ---------------------------------------------------------------------------------------------

/// Find starts only when the source is ready.
pub fn find_plan(ready: bool, narrow: bool) -> String {
    if !ready {
        return to_json(json!({"kind": "ignore"}));
    }
    to_json(json!({"kind": "find", "tab": "source", "finding": narrow}))
}

pub fn step_plan(ready: bool, query_empty: bool, narrow: bool, by: f64) -> String {
    if !ready {
        return to_json(json!({"kind": "ignore"}));
    }
    if query_empty {
        return to_json(json!({"kind": "find", "tab": "source", "finding": narrow}));
    }
    to_json(json!({"kind": "step", "tab": "source", "by": json_number(by)}))
}

pub fn close_find_plan() -> String {
    to_json(json!({"query": "", "finding": false}))
}

/// The find field's key handling: Escape closes an empty find, Return and Enter step.
pub fn find_key_plan(key: &str, shift: bool, has_query: bool) -> String {
    match key {
        "escape" if !has_query => to_json(json!({"kind": "close"})),
        "enter" => to_json(json!({"kind": "step", "by": if shift { -1 } else { 1 }})),
        _ => to_json(json!({"kind": "none"})),
    }
}

pub fn show_in_source_plan(at: f64) -> String {
    to_json(json!({"kind": "source", "tab": "source", "at": json_number(at)}))
}

/// The byte offset the header button jumps to on the Authentication or Delivery path tab.
pub fn header_source_at(tab: &str, info_json: &str) -> f64 {
    let info = parse(info_json);
    let offset = if tab == "checks" {
        field(&info, "checks").and_then(|checks| field(checks, "at"))
    } else {
        field(&info, "path").and_then(|path| field(path, "at"))
    };
    offset.and_then(value_f64).unwrap_or(0.0)
}

fn default_part_name_value(part: &Value) -> String {
    let mime = field_str(part, "mime");
    match mime {
        "text/plain" => "message.txt".into(),
        "text/html" => "message.html".into(),
        "text/calendar" => "event.ics".into(),
        "message/rfc822" => "message.eml".into(),
        _ => {
            let tail = mime.rsplit('/').next().unwrap_or("");
            let clean: String = tail
                .chars()
                .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                .collect();
            format!("part.{clean}")
        }
    }
}

/// The file name of a part that has none, from its MIME type.
pub fn default_part_name(part_json: &str) -> String {
    default_part_name_value(&parse(part_json))
}

/// The save dialog's fields for the whole message or one part.
pub fn save_plan(
    ready: bool,
    part: f64,
    head_json: &str,
    info_json: &str,
    folder: &str,
) -> String {
    if !ready {
        return to_json(json!({"open": false}));
    }
    let head = parse(head_json);
    let info = parse(info_json);
    let name = if part < 0.0 {
        field_str(&head, "file").to_owned()
    } else {
        let parts = field(&info, "parts").and_then(Value::as_array);
        let Some(part_value) = parts
            .and_then(|parts| array_index(part, parts.len()).and_then(|at| parts.get(at)))
        else {
            return to_json(json!({"open": false}));
        };
        let raw = if field_bool(part_value, "name") {
            field_str(part_value, "name").to_owned()
        } else {
            default_part_name_value(part_value)
        };
        safe_name(&raw)
    };
    let selected = format!(
        "{folder}/{}",
        message_attachments::encode_uri_component(&name)
    );
    to_json(json!({
        "open": true,
        "part": json_number(if part < 0.0 { -1.0 } else { part }),
        "name": name,
        "selectedFile": selected,
    }))
}

pub fn copy_source_allowed(ready: bool) -> bool {
    ready
}

/// What the previewer shows for one part: nothing, a missing-file notice, or the item and key.
pub fn preview_part_plan(info_json: &str, part: f64, file: &str) -> String {
    let info = parse(info_json);
    let parts = field(&info, "parts").and_then(Value::as_array);
    let Some(part_value) = parts
        .and_then(|parts| array_index(part, parts.len()).and_then(|at| parts.get(at)))
    else {
        return to_json(json!({"kind": "ignore"}));
    };
    if file.is_empty() {
        return to_json(json!({"kind": "missingFile"}));
    }
    let name = if field_bool(part_value, "name") {
        field_str(part_value, "name").to_owned()
    } else {
        default_part_name_value(part_value)
    };
    let item = json!({
        "draftId": "original",
        "fileId": js_number_text(part),
        "name": name,
        "mimeType": field_str(part_value, "mime"),
        "size": field(part_value, "size").cloned().unwrap_or(Value::Null),
    });
    let key = draft_key_value(&item);
    to_json(json!({"kind": "show", "item": item, "key": key}))
}

// ---------------------------------------------------------------------------------------------
// OriginalParts
// ---------------------------------------------------------------------------------------------

/// The rows that show: parts under a closed multipart row are hidden.
pub fn visible_rows(parts_json: &str, closed_json: &str) -> String {
    let parts = parse_array(parts_json);
    let closed = parse(closed_json);
    let mut rows = Vec::new();
    let mut hidden = 0.0_f64;
    let mut has_hidden = false;
    for (index, part) in parts.iter().enumerate() {
        let depth = field_f64(part, "depth", 0.0);
        if has_hidden && depth > hidden {
            continue;
        }
        if js_truthy(field(&closed, &index.to_string())) {
            hidden = depth;
            has_hidden = true;
        } else {
            has_hidden = false;
        }
        rows.push(json!({"part": part, "at": index}));
    }
    to_json(Value::Array(rows))
}

/// The part's shown name: multipart MIME, the file name, or a localized label key.
pub fn part_name_plan(part_json: &str) -> String {
    let part = parse(part_json);
    let mime = field_str(&part, "mime");
    if field_bool(&part, "multipart") {
        return to_json(json!({"kind": "mime", "value": mime}));
    }
    let name = field_str(&part, "name");
    if !name.is_empty() {
        return to_json(json!({"kind": "fileName", "value": name}));
    }
    let kind = mime.split('/').next().unwrap_or("");
    let label = match mime {
        "text/plain" => "plainText",
        "text/html" => "html",
        "text/calendar" => "calendar",
        "message/rfc822" => "attachedMessage",
        _ if kind == "image" => "image",
        _ => "",
    };
    to_json(json!({"kind": "label", "labelKey": label, "fallback": mime}))
}

pub fn part_icon(part_json: &str) -> String {
    let part = parse(part_json);
    let mime = field_str(&part, "mime");
    let kind = mime.split('/').next().unwrap_or("");
    let icon = if mime == "text/html" {
        "code"
    } else if mime == "message/rfc822" {
        "mail"
    } else if kind == "image" {
        "image"
    } else if kind == "text" && !field_bool(&part, "name") {
        "file"
    } else {
        "paperclip"
    };
    icon.to_owned()
}

/// The encoding shown for a part: plain encodings are empty.
pub fn part_encoding(part_json: &str) -> String {
    let part = parse(part_json);
    let encoding = field_str(&part, "encoding");
    if matches!(encoding, "" | "7bit" | "8bit" | "binary") {
        String::new()
    } else {
        encoding.to_owned()
    }
}

/// Clicking a part: a multipart row closes or opens, a leaf becomes current and is inspected once.
pub fn choose_plan(parts_json: &str, closed_json: &str, found_json: &str, at: f64) -> String {
    let parts = parse_array(parts_json);
    let Some(index) = array_index(at, parts.len()) else {
        return to_json(json!({"kind": "ignore"}));
    };
    let part = &parts[index];
    if field_bool(part, "multipart") {
        let closed = parse(closed_json);
        let is_closed = js_truthy(field(&closed, &index.to_string()));
        return to_json(json!({
            "kind": "toggle",
            "at": index,
            "closed": !is_closed,
        }));
    }
    let found = parse(found_json);
    let seen = js_truthy(field(&found, &index.to_string()));
    to_json(json!({
        "kind": "select",
        "current": index,
        "decoded": true,
        "inspect": !seen,
    }))
}

/// The first part to choose when the Parts tab opens: the reader's shown part, else the first
/// leaf; a narrow window starts with the tree alone.
pub fn initial_part(parts_json: &str, narrow: bool) -> f64 {
    if narrow {
        return -1.0;
    }
    let parts = parse_array(parts_json);
    let shown = parts.iter().position(|part| field_bool(part, "shown"));
    let leaf = parts.iter().position(|part| !field_bool(part, "multipart"));
    shown.or(leaf).map_or(-1.0, |index| index as f64)
}

/// The inspection answer for a part: remember it under the part's index.
pub fn inspected_plan(found_json: &str, part: f64, info_json: &str) -> String {
    let _ = found_json;
    if info_json.is_empty() {
        return to_json(json!({"changed": false}));
    }
    let info = parse(info_json);
    to_json(json!({
        "changed": true,
        "part": json_number(part),
        "info": info,
    }))
}

/// The source text reloads when the chosen part has text, decoded or as sent.
pub fn reload_plan(parts_json: &str, current: f64, key: f64, decoded: bool) -> String {
    let parts = parse_array(parts_json);
    let has_text = array_index(current, parts.len())
        .and_then(|index| parts.get(index))
        .is_some_and(|part| field_bool(part, "text"));
    if !has_text {
        return to_json(json!({"show": false}));
    }
    to_json(json!({
        "show": true,
        "key": json_number(key),
        "part": json_number(current),
        "decoded": decoded,
    }))
}

// ---------------------------------------------------------------------------------------------
// SourceView
// ---------------------------------------------------------------------------------------------

fn point_valid(value: &Value) -> bool {
    value.is_object()
}

/// The normalized selection range: `null` when there is none, else `{ a, b }` in reading order.
pub fn selection_range(from_json: &str, to_text: &str) -> String {
    let from = parse(from_json);
    let to = parse(to_text);
    if !point_valid(&from) || !point_valid(&to) {
        return "null".into();
    }
    let from_row = field_f64(&from, "row", 0.0);
    let from_place = field_f64(&from, "place", 0.0);
    let to_row = field_f64(&to, "row", 0.0);
    let to_place = field_f64(&to, "place", 0.0);
    if from_row == to_row && from_place == to_place {
        return "null".into();
    }
    let ahead = from_row < to_row || (from_row == to_row && from_place < to_place);
    let (a, b) = if ahead { (from, to) } else { (to, from) };
    to_json(json!({"a": a, "b": b}))
}

/// Select all from the first row to the end of the last row.
pub fn select_all_range(count: f64) -> String {
    to_json(json!({
        "from": {"row": 0, "place": 0},
        "to": {"row": json_number(count - 1.0), "place": 1000000},
    }))
}

/// A press that starts or extends the selection.
pub fn press_selection(at_json: &str, shift: bool, has_from: bool) -> String {
    let at = parse(at_json);
    if !at.is_object() {
        return to_json(json!({"kind": "none"}));
    }
    if shift && has_from {
        return to_json(json!({"kind": "extend", "to": at}));
    }
    let from = at.clone();
    to_json(json!({"kind": "set", "from": from, "to": at}))
}

/// A double-click's third press takes the whole row.
pub fn whole_row_range(at_json: &str) -> String {
    let at = parse(at_json);
    let row = field_f64(&at, "row", 0.0);
    to_json(json!({
        "from": {"row": json_number(row), "place": 0},
        "to": {"row": json_number(row), "place": 1000000},
    }))
}

fn is_word_unit(unit: u16) -> bool {
    if matches!(
        unit,
        0x3c | 0x3e | 0x22 | 0x27 | 0x3d | 0x3b | 0x3a | 0x2c | 0x28 | 0x29 | 0x5b | 0x5d
    ) {
        return false;
    }
    match char::from_u32(u32::from(unit)) {
        Some(c) => !c.is_whitespace(),
        None => true,
    }
}

/// The word around a place for a double-click, in UTF-16 places as QML counts them.
pub fn word_range(text: &str, place: f64) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = units.len();
    let start = if place.is_finite() && place >= 0.0 {
        place.min(usize::MAX as f64) as usize
    } else {
        0
    };
    let mut from = start;
    while from > 0 && from <= length && is_word_unit(units[from - 1]) {
        from -= 1;
    }
    let mut to = start;
    while to < length && is_word_unit(units[to]) {
        to += 1;
    }
    to_json(json!({
        "from": json_number(from as f64),
        "to": json_number(to as f64),
    }))
}

/// The place of a row that the selection shows, or that it clears.
pub fn mark_plan(range_json: &str, index: f64, fold_lines: f64, length: f64) -> String {
    let range = parse(range_json);
    let a = field(&range, "a");
    let b = field(&range, "b");
    let (Some(a), Some(b)) = (a, b) else {
        return to_json(json!({"selected": false}));
    };
    let a_row = field_f64(a, "row", 0.0);
    let b_row = field_f64(b, "row", 0.0);
    if index < a_row || index > b_row || fold_lines > 0.0 {
        return to_json(json!({"selected": false}));
    }
    let from = if index == a_row {
        field_f64(a, "place", 0.0).min(length)
    } else {
        0.0
    };
    let to = if index == b_row {
        field_f64(b, "place", 0.0).min(length)
    } else {
        length
    };
    to_json(json!({
        "selected": true,
        "from": json_number(from),
        "to": json_number(to),
    }))
}

/// The arguments of `SourceLines.copy` for the current selection.
pub fn copy_plan(range_json: &str) -> String {
    let range = parse(range_json);
    let a = field(&range, "a");
    let b = field(&range, "b");
    let (Some(a), Some(b)) = (a, b) else {
        return to_json(json!({"kind": "ignore"}));
    };
    to_json(json!({
        "kind": "copy",
        "row": json_number(field_f64(a, "row", 0.0)),
        "place": json_number(field_f64(a, "place", 0.0)),
        "toRow": json_number(field_f64(b, "row", 0.0)),
        "toPlace": json_number(field_f64(b, "place", 0.0)),
    }))
}

// ---------------------------------------------------------------------------------------------
// OutgoingCard
// ---------------------------------------------------------------------------------------------

/// The card's own details toggle: it opens and closes its details panel.
pub fn toggle_details_plan(collapsed: bool, details_shown: bool) -> String {
    let _ = collapsed;
    to_json(json!({
        "collapsed": false,
        "detailsShown": !details_shown,
    }))
}

fn copied_attachment(tiles_json: &str, copy_json: &str, index: f64) -> Option<Value> {
    let tiles = parse_array(tiles_json);
    if let Some(at) = array_index(index, tiles.len()) {
        if field(&tiles[at], "inert").and_then(Value::as_bool) == Some(true) {
            return None;
        }
    }
    let copy = parse(copy_json);
    let attachments = field(&copy, "attachments").and_then(Value::as_array)?;
    let at = array_index(index, attachments.len())?;
    let file = attachments.get(at)?;
    if file.is_null() {
        None
    } else {
        Some(file.clone())
    }
}

/// Whether the copy has this file (a tile that stands only for the preview is inert).
pub fn copied_file_available(tiles_json: &str, copy_json: &str, index: f64) -> bool {
    copied_attachment(tiles_json, copy_json, index).is_some()
}

/// Whether an attachment action acts on the copy's file or shows the notice.
pub fn attachment_action_plan(tiles_json: &str, copy_json: &str, index: f64) -> String {
    let available = copied_attachment(tiles_json, copy_json, index)
        .is_some_and(|file| js_truthy(Some(&file)));
    to_json(json!({"kind": if available { "copy" } else { "notice" }}))
}

/// Whether Save all acts on the copy: every tile has its copied file.
pub fn all_copied(tiles_json: &str, copy_json: &str) -> bool {
    let tiles = parse_array(tiles_json);
    for index in 0..tiles.len() {
        if copied_attachment(tiles_json, copy_json, index as f64).is_none() {
            return false;
        }
    }
    true
}

/// The next step when the banner of a card changes.
pub fn banner_change_plan(
    banner_json: &str,
    shown_json: &str,
    made: bool,
    fading_out: bool,
    has_note_item: bool,
) -> String {
    if !made {
        return to_json(json!({"kind": "none"}));
    }
    let banner = parse(banner_json);
    if js_truthy(Some(&banner)) {
        return to_json(json!({
            "kind": "setBanner",
            "shownBanner": banner,
            "fadeIn": fading_out,
        }));
    }
    let shown = parse(shown_json);
    if js_truthy(Some(&shown)) {
        if has_note_item {
            return to_json(json!({"kind": "fadeOut"}));
        }
        return to_json(json!({"kind": "clear"}));
    }
    to_json(json!({"kind": "none"}))
}

/// The note's fade-out clears the shown banner when no new banner came.
pub fn fade_finished_plan(to: f64, has_banner: bool) -> bool {
    to == 0.0 && !has_banner
}

/// Which localized note sentence a failed send shows, and its arguments.
pub fn banner_text_plan(banner_json: &str, provider: &str, account_name: &str) -> String {
    let banner = parse(banner_json);
    let provider = provider.to_owned();
    let account = account_name.to_owned();
    if !js_truthy(Some(&banner)) {
        return to_json(json!({
            "key": "none",
            "provider": "",
            "address": "",
            "account": "",
        }));
    }
    let kind = field_str(&banner, "kind");
    let (key, provider, address, account) = match kind {
        "auth" => ("auth", provider, String::new(), String::new()),
        "blocked" => match field_str(&banner, "reason") {
            "adminConsent" => ("blockedAdmin", String::new(), String::new(), account),
            "trustChanged" => ("blockedTrust", String::new(), String::new(), account),
            _ => ("blocked", provider, String::new(), String::new()),
        },
        "recipient" => {
            if field_bool(&banner, "address") {
                (
                    "recipientAddress",
                    provider,
                    field_str(&banner, "address").to_owned(),
                    String::new(),
                )
            } else {
                ("recipient", provider, String::new(), String::new())
            }
        }
        "rejected" => ("rejected", provider, String::new(), String::new()),
        "tooLarge" => ("tooLarge", provider, String::new(), String::new()),
        _ => ("failed", provider, String::new(), String::new()),
    };
    to_json(json!({
        "key": key,
        "provider": provider,
        "address": address,
        "account": account,
    }))
}

/// The fix of a failed send: the account page, an edit, or Try again.
pub fn fix_plan(banner_json: &str) -> String {
    let banner = parse(banner_json);
    if !js_truthy(Some(&banner)) {
        return to_json(json!({"fix": "", "action": "retry", "account": Value::Null}));
    }
    let kind = field_str(&banner, "kind");
    let account = field(&banner, "account")
        .and_then(value_f64)
        .map(json_number)
        .unwrap_or(Value::Null);
    let (fix, action) = if kind == "auth" || (kind == "blocked" && field_bool(&banner, "waits")) {
        ("account", "account")
    } else if kind == "tooLarge" {
        ("edit", "edit")
    } else {
        ("retry", "retry")
    };
    to_json(json!({"fix": fix, "action": action, "account": account}))
}

/// The card's own menu while it has no copy, else the message's menu.
pub fn menu_target(has_copy: bool) -> String {
    if has_copy {
        to_json(json!({"kind": "message"}))
    } else {
        to_json(json!({"kind": "own"}))
    }
}

/// The page's part of the card's own menu: Copy, Copy link address and Select all.
pub fn menu_page_plan(page_json: &str) -> String {
    let page = parse(page_json);
    let has_page = !page.is_null();
    let copy = js_truthy(field(&page, "text"));
    let copy_link = js_truthy(field(&page, "link"));
    to_json(json!({
        "hasPage": has_page,
        "copy": copy,
        "copyLink": copy_link,
    }))
}

/// The people row of the details panel (`message_stack::people_row`).
pub fn people_row(addresses_json: &str, expanded: bool) -> String {
    let addresses = parse_array(addresses_json);
    to_json(message_stack::people_row(&addresses, expanded))
}

/// The account line of the details panel (`message_stack::account_line`).
pub fn account_line(account_name: &str, folders_json: &str) -> String {
    let folders = parse_array(folders_json);
    message_stack::account_line(account_name, &folders)
}

/// Whether remote images load (`message_stack::images_allowed`).
pub fn images_allowed(
    block_remote: bool,
    load_once: bool,
    images_from: &str,
    allowed_json: &str,
) -> bool {
    let allowed = message_stack::parse_text_array(allowed_json);
    message_stack::images_allowed(block_remote, load_once, images_from, &allowed)
}

/// Whether the blocked-images banner shows (`message_stack::images_blocked`).
pub fn images_blocked(has_message: bool, html: bool, remote_content: bool, images: bool) -> bool {
    message_stack::images_blocked(has_message, html, remote_content, images)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn reader_window_closes_only_when_quit_or_unloaded() {
        assert!(closing_allowed(true, true));
        assert!(closing_allowed(false, false));
        assert!(!closing_allowed(false, true));
    }

    #[test]
    fn reader_window_toast_and_reply_plans_route_commands() {
        let toast = value(&show_toast_plan(r#"{"message":"Saved","tone":"error"}"#, true));
        assert_eq!(toast["message"], "Saved");
        assert_eq!(toast["tone"], "error");
        assert_eq!(toast["perform"], true);
        let notice = value(&notify_plan("No"));
        assert_eq!(notice["tone"], "error");
        assert_eq!(notice["message"], "No");

        assert_eq!(value(&answer_plan("reply", -1.0, "")), json!({"kind": "ignore"}));
        assert_eq!(
            value(&answer_plan("forward", 7.0, "Offline")),
            json!({"kind": "notify", "message": "Offline"})
        );
        assert_eq!(
            value(&answer_plan("forward", 7.0, ""))["kind"],
            "forward"
        );
        let selection = value(&answer_plan("replyAll", 7.0, ""));
        assert_eq!(selection["kind"], "selection");
        assert_eq!(selection["compose"], "replyAll");
        assert_eq!(selection["message"], 7);

        assert_eq!(reply_selection("  Hi \n"), "  Hi \n");
        assert_eq!(reply_selection(" \n\t"), "");
        assert_eq!(reply_kind(true, true), "replyAll");
        assert_eq!(reply_kind(true, false), "reply");
        assert!(reply_by_key_all(false, true));
        assert!(!reply_by_key_all(true, true));
        assert!(!reply_by_key_all(false, false));
    }

    #[test]
    fn reader_window_reply_bar_name_uses_sender_or_recipient() {
        assert_eq!(reply_bar_name("Lina Park", "[]"), "Lina");
        assert_eq!(
            reply_bar_name("You", r#"[{"name":"","email":"ada@example.com"}]"#),
            "ada"
        );
        assert_eq!(
            reply_bar_name("You", r#"[{"name":"Ada Lovelace","email":"ada@example.com"}]"#),
            "Ada"
        );
        assert_eq!(reply_bar_name("You", "[]"), "");
        assert!(reply_bar_visible(true, false, false));
        assert!(!reply_bar_visible(true, true, false));
        assert!(!reply_bar_visible(false, false, false));
        assert!(reply_bar_forward_offline(true, true));
        assert!(!reply_bar_forward_offline(false, true));
    }

    #[test]
    fn reader_window_watchers_route_changes() {
        assert!(reader_keys_enabled(true, false));
        assert!(!reader_keys_enabled(true, true));
        assert!(outgoing_card_follow("pending", true));
        assert!(!outgoing_card_follow("delivered", true));
        assert!(!outgoing_card_follow("sending", false));
        assert!(thread_gone(4.0, 4.0, true, "null"));
        assert!(!thread_gone(4.0, 5.0, true, "null"));
        assert!(!thread_gone(4.0, 4.0, false, "null"));
        assert!(!thread_gone(4.0, 4.0, true, "{}"));
        assert!(!thread_gone(4.0, 4.0, true, "not json"));
        assert!(images_from_sync(0.0, 1.0));
        assert!(!images_from_sync(1.0, 1.0));
        assert!(moved_includes("[2,4]", 4.0));
        assert!(!moved_includes("[2,4]", 3.0));
    }

    #[test]
    fn draft_preview_keys_mime_kind_and_phase() {
        let key = draft_key(r#"{"draftId":"d1","fileId":"stored:2"}"#);
        assert_eq!(key, r#"["d1","stored:2"]"#);
        assert_eq!(draft_key(r#"{"draftId":"d1"}"#), r#"["d1",null]"#);
        assert_eq!(attachment_mime(r#"{"mime_type":null,"mimeType":"text/plain"}"#), "text/plain");
        assert_eq!(attachment_mime(r#"{"mime_type":"","mimeType":"text/plain"}"#), "");
        assert_eq!(
            local_phase(r#"{"damaged":true,"kind":"image"}"#),
            "cannotRead"
        );
        assert_eq!(
            local_phase(r#"{"kind":"image","width":10,"height":10}"#),
            "ready"
        );
        assert_eq!(
            local_phase(r#"{"kind":"image","width":20000,"height":20000}"#),
            "imageTooLarge"
        );
        assert_eq!(local_phase("null"), "loading");
        assert_eq!(
            draft_kind(r#"{"name":"a.png","mimeType":"image/png"}"#, "null"),
            "image"
        );
        assert_eq!(
            draft_kind(r#"{"name":"a.png"}"#, r#"{"kind":"pdf"}"#),
            "pdf"
        );
        assert_eq!(
            draft_format(r#"{"name":"notes.tar.gz"}"#, "null"),
            "GZ"
        );
        assert_eq!(
            draft_format(r#"{"name":"notes.tar.gz"}"#, r#"{"format":"PDF"}"#),
            "PDF"
        );
        assert!(draft_animated("GIF"));
        assert!(draft_animated("WebP"));
        assert!(!draft_animated("PNG"));
        assert!(draft_runs_code(r#"{"name":"setup.EXE"}"#));
        assert!(!draft_runs_code(r#"{"name":"a.pdf"}"#));
        assert!(draft_saved(
            r#"{"draftId":"d1","fileId":"f1"}"#,
            r#"{"[\"d1\",\"f1\"]":"file:///tmp/a"}"#
        ));
        assert!(!draft_saved(r#"{"draftId":"d1","fileId":"f1"}"#, "{}"));
    }

    #[test]
    fn draft_preview_local_plan_and_prepared_answer() {
        let file = r#"{"draftId":"d","fileId":"f","forwarded":true,"sourceUrl":"file:///a.eml"}"#;
        assert!(draft_file_ready(file));
        assert!(!draft_file_ready(r#"{"draftId":"d"}"#));
        assert_eq!(value(&draft_local_plan(file, true, false))["kind"], "cache");
        assert_eq!(value(&draft_local_plan(file, false, true))["kind"], "pending");
        let prepare = value(&draft_local_plan(file, false, false));
        assert_eq!(prepare["kind"], "prepare");
        assert_eq!(prepare["downloaded"], "file:///a.eml");
        let not_forwarded = value(&draft_local_plan(
            r#"{"draftId":"d","fileId":"f","forwarded":false,"sourceUrl":"file:///a.eml"}"#,
            false,
            false,
        ));
        assert_eq!(not_forwarded["downloaded"], "");
        assert_eq!(
            value(&draft_local_plan(r#"{"draftId":"d"}"#, false, false))["kind"],
            "reject"
        );

        assert_eq!(
            value(&prepared_plan("", "", "", 0.0))["kind"],
            "ignore"
        );
        let stored = value(&prepared_plan("", "", "/tmp/a.txt", 2.0));
        assert_eq!(stored["kind"], "store");
        assert_eq!(stored["useCopy"], false);
        assert_eq!(stored["path"], "/tmp/a.txt");
        let fallback = value(&prepared_plan("file:///orig.eml", "not found", "", 1.0));
        assert_eq!(fallback["kind"], "store");
        assert_eq!(fallback["useCopy"], true);
        assert_eq!(fallback["copy"], "file:///orig.eml");
        let failed = value(&prepared_plan("", "bad file", "", 1.0));
        assert_eq!(failed["kind"], "fail");
        assert_eq!(failed["error"], "bad file");
        let empty = value(&prepared_plan("", "", "", 1.0));
        assert_eq!(empty["kind"], "fail");
        assert_eq!(empty["error"], "");
    }

    #[test]
    fn draft_preview_show_open_copy_save_and_link() {
        let items = r#"[{"name":"a.txt"},null]"#;
        assert!(draft_show_allowed(items, 0.0));
        assert!(!draft_show_allowed(items, 1.0));
        assert!(!draft_show_allowed(items, 5.0));
        assert_eq!(
            value(&draft_open_plan(r#"{"name":"run.sh"}"#, false))["kind"],
            "ignore"
        );
        assert_eq!(
            value(&draft_open_plan(r#"{"name":"a.pdf"}"#, true)),
            json!({"kind": "launch", "ask": true})
        );
        assert_eq!(value(&draft_open_plan("null", false))["kind"], "ignore");
        assert!(draft_copy_image(r#"{"name":"a.png","mimeType":"image/png"}"#));
        assert!(!draft_copy_image(r#"{"name":"a.txt","mimeType":"text/plain"}"#));
        let dialog = value(&save_dialog_plan(
            "file:///tmp/a%20b.txt",
            "a b.txt",
            r#"["d","f"]"#,
            "/home/u/Downloads",
        ));
        assert_eq!(dialog["name"], "a b.txt");
        assert_eq!(dialog["fileKey"], r#"["d","f"]"#);
        assert_eq!(dialog["selectedFile"], "/home/u/Downloads/a%20b.txt");
        assert!(external_link_allowed("https://example.com"));
        assert!(external_link_allowed("MAILTO:a@example.com"));
        assert!(!external_link_allowed("file:///etc/passwd"));
    }

    #[test]
    fn original_frame_find_and_save_plans() {
        assert_eq!(value(&find_plan(false, true))["kind"], "ignore");
        let find = value(&find_plan(true, true));
        assert_eq!(find["kind"], "find");
        assert_eq!(find["tab"], "source");
        assert_eq!(find["finding"], true);
        let step = value(&step_plan(true, false, false, -1.0));
        assert_eq!(step["kind"], "step");
        assert_eq!(step["by"], -1);
        assert_eq!(value(&step_plan(true, true, true, 1.0))["kind"], "find");
        assert_eq!(
            value(&find_key_plan("escape", false, false))["kind"],
            "close"
        );
        assert_eq!(value(&find_key_plan("escape", false, true))["kind"], "none");
        assert_eq!(value(&find_key_plan("enter", true, true))["by"], -1);
        assert_eq!(value(&find_key_plan("return", false, true))["kind"], "none");

        let info = r#"{"parts":[{"name":"","mime":"text/plain","size":12},{"name":"a.pdf","mime":"application/pdf","size":3}],"checks":{"at":4},"path":{"at":9}}"#;
        assert_eq!(header_source_at("checks", info), 4.0);
        assert_eq!(header_source_at("path", info), 9.0);
        assert_eq!(header_source_at("checks", "null"), 0.0);
        assert_eq!(
            default_part_name(r#"{"mime":"text/calendar"}"#),
            "event.ics"
        );
        assert_eq!(
            default_part_name(r#"{"mime":"application/PDF+x"}"#),
            "part.x"
        );
        let head = r#"{"file":"mailbox.eml"}"#;
        let whole = value(&save_plan(true, -1.0, head, info, "/tmp"));
        assert_eq!(whole["open"], true);
        assert_eq!(whole["part"], -1);
        assert_eq!(whole["selectedFile"], "/tmp/mailbox.eml");
        let part = value(&save_plan(true, 0.0, head, info, "/tmp"));
        assert_eq!(part["name"], "message.txt");
        let named = value(&save_plan(true, 1.0, head, info, "/tmp"));
        assert_eq!(named["selectedFile"], "/tmp/a.pdf");
        assert_eq!(value(&save_plan(false, 0.0, head, info, "/tmp"))["open"], false);
        assert_eq!(value(&save_plan(true, 9.0, head, info, "/tmp"))["open"], false);
        assert!(copy_source_allowed(true));
        assert_eq!(
            value(&show_in_source_plan(12.0)),
            json!({"kind": "source", "tab": "source", "at": 12})
        );
    }

    #[test]
    fn original_frame_preview_part_plan() {
        let info = r#"{"parts":[{"name":"","mime":"text/html","size":20},{"name":"a.pdf","mime":"application/pdf","size":3}]}"#;
        assert_eq!(value(&preview_part_plan(info, 0.0, ""))["kind"], "missingFile");
        assert_eq!(value(&preview_part_plan(info, 9.0, "file:///a"))["kind"], "ignore");
        let show = value(&preview_part_plan(info, 0.0, "file:///a"));
        assert_eq!(show["kind"], "show");
        assert_eq!(show["item"]["draftId"], "original");
        assert_eq!(show["item"]["fileId"], "0");
        assert_eq!(show["item"]["name"], "message.html");
        assert_eq!(show["item"]["mimeType"], "text/html");
        assert_eq!(show["key"], r#"["original","0"]"#);
        let pdf = value(&preview_part_plan(info, 1.0, "file:///b"));
        assert_eq!(pdf["item"]["name"], "a.pdf");
        assert_eq!(pdf["key"], r#"["original","1"]"#);
    }

    #[test]
    fn original_parts_rows_names_icons_and_choices() {
        let parts = r#"[
            {"depth":0,"multipart":true,"mime":"multipart/mixed","shown":false},
            {"depth":1,"multipart":false,"mime":"text/plain","shown":true,"encoding":"7bit","name":"","text":true},
            {"depth":1,"multipart":false,"mime":"image/png","shown":false,"encoding":"base64","name":"p.png"}
        ]"#;
        let rows = value(&visible_rows(parts, "{}"));
        assert_eq!(rows.as_array().unwrap().len(), 3);
        let closed = value(&visible_rows(parts, r#"{"0":true}"#));
        assert_eq!(closed.as_array().unwrap().len(), 1);
        let toggle = value(&choose_plan(parts, "{}", "{}", 0.0));
        assert_eq!(toggle["kind"], "toggle");
        assert_eq!(toggle["closed"], true);
        assert_eq!(value(&choose_plan(parts, r#"{"0":true}"#, "{}", 0.0))["closed"], false);
        let select = value(&choose_plan(parts, "{}", "{}", 1.0));
        assert_eq!(select["kind"], "select");
        assert_eq!(select["current"], 1);
        assert_eq!(select["decoded"], true);
        assert_eq!(select["inspect"], true);
        let seen = value(&choose_plan(parts, "{}", r#"{"1":{"sha256":"x"}}"#, 1.0));
        assert_eq!(seen["inspect"], false);
        assert_eq!(choose_plan(parts, "{}", "{}", 9.0), r#"{"kind":"ignore"}"#);
        assert_eq!(initial_part(parts, false), 1.0);
        assert_eq!(initial_part(parts, true), -1.0);
        assert_eq!(initial_part(r#"[{"multipart":true},{"multipart":false}]"#, false), 1.0);

        let label = value(&part_name_plan(r#"{"mime":"text/plain","name":""}"#));
        assert_eq!(label["kind"], "label");
        assert_eq!(label["labelKey"], "plainText");
        let image = value(&part_name_plan(r#"{"mime":"image/png","name":""}"#));
        assert_eq!(image["labelKey"], "image");
        assert_eq!(value(&part_name_plan(r#"{"mime":"application/pdf","name":""}"#))["fallback"], "application/pdf");
        assert_eq!(value(&part_name_plan(r#"{"mime":"text/html","name":"a.html"}"#))["kind"], "fileName");
        assert_eq!(value(&part_name_plan(r#"{"mime":"multipart/mixed","multipart":true}"#))["kind"], "mime");

        assert_eq!(part_icon(r#"{"mime":"text/html"}"#), "code");
        assert_eq!(part_icon(r#"{"mime":"message/rfc822"}"#), "mail");
        assert_eq!(part_icon(r#"{"mime":"image/png"}"#), "image");
        assert_eq!(part_icon(r#"{"mime":"text/plain"}"#), "file");
        assert_eq!(part_icon(r#"{"mime":"text/plain","name":"a.txt"}"#), "paperclip");
        assert_eq!(part_encoding(r#"{"encoding":"8bit"}"#), "");
        assert_eq!(part_encoding(r#"{"encoding":"base64"}"#), "base64");

        let inspected = value(&inspected_plan("{}", 2.0, r#"{"sha256":"abc"}"#));
        assert_eq!(inspected["changed"], true);
        assert_eq!(inspected["part"], 2);
        assert_eq!(inspected["info"]["sha256"], "abc");
        assert_eq!(value(&inspected_plan("{}", 2.0, ""))["changed"], false);
        let reload = value(&reload_plan(parts, 1.0, 5.0, false));
        assert_eq!(reload["show"], true);
        assert_eq!(reload["key"], 5);
        assert_eq!(reload["part"], 1);
        assert_eq!(reload["decoded"], false);
        assert_eq!(value(&reload_plan(parts, 2.0, 5.0, true))["show"], false);
    }

    #[test]
    fn source_view_selection_ranges_and_rows() {
        let from = r#"{"row":3,"place":2}"#;
        let to = r#"{"row":1,"place":4}"#;
        let range = value(&selection_range(from, to));
        assert_eq!(range["a"], json!({"row": 1, "place": 4}));
        assert_eq!(range["b"], json!({"row": 3, "place": 2}));
        assert_eq!(selection_range(r#"{"row":1,"place":1}"#, r#"{"row":1,"place":1}"#), "null");
        assert_eq!(selection_range("null", from), "null");
        let same = value(&selection_range(r#"{"row":1,"place":1}"#, r#"{"row":1,"place":3}"#));
        assert_eq!(same["a"]["place"], 1);
        assert_eq!(same["b"]["place"], 3);

        let all = value(&select_all_range(4.0));
        assert_eq!(all["from"], json!({"row": 0, "place": 0}));
        assert_eq!(all["to"], json!({"row": 3, "place": 1000000}));

        let press = value(&press_selection(r#"{"row":2,"place":5}"#, false, true));
        assert_eq!(press["kind"], "set");
        assert_eq!(press["from"], press["to"]);
        let extend = value(&press_selection(r#"{"row":2,"place":5}"#, true, true));
        assert_eq!(extend["kind"], "extend");
        assert_eq!(extend["to"], json!({"row": 2, "place": 5}));
        assert_eq!(value(&press_selection(r#"{"row":2,"place":5}"#, true, false))["kind"], "set");
        let whole = value(&whole_row_range(r#"{"row":2,"place":5}"#));
        assert_eq!(whole["from"]["place"], 0);
        assert_eq!(whole["to"]["place"], 1000000);

        let word = value(&word_range("foo bar-baz", 5.0));
        assert_eq!(word["from"], 4);
        assert_eq!(word["to"], 11);
        let empty = value(&word_range("  ", 1.0));
        assert_eq!(empty["from"], 1);
        assert_eq!(empty["to"], 1);
        let unicode = value(&word_range("a🙂b c", 3.0));
        assert_eq!(unicode["from"], 0);
        assert_eq!(unicode["to"], 4);

        let mark = value(&mark_plan(
            &selection_range(r#"{"row":1,"place":2}"#, r#"{"row":3,"place":4}"#),
            2.0,
            0.0,
            10.0,
        ));
        assert_eq!(mark["selected"], true);
        assert_eq!(mark["from"], 0);
        assert_eq!(mark["to"], 10);
        let first = value(&mark_plan(
            &selection_range(r#"{"row":1,"place":2}"#, r#"{"row":3,"place":4}"#),
            1.0,
            0.0,
            10.0,
        ));
        assert_eq!(first["from"], 2);
        assert_eq!(first["to"], 10);
        let last = value(&mark_plan(
            &selection_range(r#"{"row":1,"place":2}"#, r#"{"row":3,"place":4}"#),
            3.0,
            0.0,
            10.0,
        ));
        assert_eq!(last["from"], 0);
        assert_eq!(last["to"], 4);
        assert_eq!(
            value(&mark_plan(
                &selection_range(r#"{"row":1,"place":2}"#, r#"{"row":3,"place":4}"#),
                2.0,
                1.0,
                10.0
            ))["selected"],
            false
        );
        assert_eq!(value(&mark_plan("null", 0.0, 0.0, 10.0))["selected"], false);
        let copy = value(&copy_plan(&selection_range(from, to)));
        assert_eq!(copy["kind"], "copy");
        assert_eq!(copy["row"], 1);
        assert_eq!(copy["place"], 4);
        assert_eq!(copy["toRow"], 3);
        assert_eq!(copy["toPlace"], 2);
        assert_eq!(value(&copy_plan("null"))["kind"], "ignore");
    }

    #[test]
    fn outgoing_card_details_files_and_people() {
        assert_eq!(
            value(&toggle_details_plan(true, false)),
            json!({"collapsed": false, "detailsShown": true})
        );
        assert_eq!(
            value(&toggle_details_plan(false, true))["detailsShown"],
            false
        );
        let tiles = r#"[{"inert":true},{"inert":false},{"inert":false}]"#;
        let copy = r#"{"attachments":[{"name":"a"},{"name":"b"}]}"#;
        assert!(!copied_file_available(tiles, copy, 0.0));
        assert!(copied_file_available(tiles, copy, 1.0));
        assert!(!copied_file_available(tiles, copy, 2.0));
        assert_eq!(
            value(&attachment_action_plan(tiles, copy, 0.0))["kind"],
            "notice"
        );
        assert_eq!(
            value(&attachment_action_plan(tiles, copy, 1.0))["kind"],
            "copy"
        );
        assert!(!all_copied(tiles, copy));
        assert!(all_copied(r#"[{"inert":false}]"#, copy));
        assert!(all_copied("[]", copy));

        let people = value(&people_row(
            r#"[{"email":"a@example.com"},{"email":"b@example.com"},{"email":"c@example.com"},{"email":"d@example.com"}]"#,
            false,
        ));
        assert_eq!(people["shown"], 3);
        assert_eq!(people["more"], 1);
        assert_eq!(people["copy"], true);
        assert_eq!(people["full"], "a@example.com, b@example.com, c@example.com, d@example.com");
        let all_people = value(&people_row(
            r#"[{"email":"a@example.com"},{"email":"b@example.com"},{"email":"c@example.com"},{"email":"d@example.com"}]"#,
            true,
        ));
        assert_eq!(all_people["shown"], 4);
        assert_eq!(all_people["more"], 0);
        assert_eq!(account_line("Work", r#"["Inbox","Sent"]"#), "Work · Inbox, Sent");
        assert_eq!(account_line("Work", "[]"), "Work");
        assert_eq!(account_line("", r#"["Inbox"]"#), "Inbox");
    }

    #[test]
    fn outgoing_card_banner_states_and_fix() {
        let banner = r#"{"kind":"auth","account":4}"#;
        let plan = value(&banner_change_plan(banner, "null", true, false, false));
        assert_eq!(plan["kind"], "setBanner");
        assert_eq!(plan["shownBanner"]["kind"], "auth");
        assert_eq!(plan["fadeIn"], false);
        let reverse = value(&banner_change_plan(banner, banner, true, true, true));
        assert_eq!(reverse["fadeIn"], true);
        assert_eq!(
            value(&banner_change_plan("null", banner, true, false, true))["kind"],
            "fadeOut"
        );
        assert_eq!(
            value(&banner_change_plan("null", banner, true, false, false))["kind"],
            "clear"
        );
        assert_eq!(
            value(&banner_change_plan("null", banner, false, false, true))["kind"],
            "none"
        );
        assert!(fade_finished_plan(0.0, false));
        assert!(!fade_finished_plan(0.0, true));
        assert!(!fade_finished_plan(1.0, false));

        let auth = value(&banner_text_plan(banner, "Gmail", "Lina"));
        assert_eq!(auth["key"], "auth");
        assert_eq!(auth["provider"], "Gmail");
        let admin = value(&banner_text_plan(
            r#"{"kind":"blocked","reason":"adminConsent"}"#,
            "Gmail",
            "Work",
        ));
        assert_eq!(admin["key"], "blockedAdmin");
        assert_eq!(admin["account"], "Work");
        let trust = value(&banner_text_plan(
            r#"{"kind":"blocked","reason":"trustChanged"}"#,
            "Gmail",
            "Work",
        ));
        assert_eq!(trust["key"], "blockedTrust");
        let blocked = value(&banner_text_plan(
            r#"{"kind":"blocked","reason":"other"}"#,
            "Gmail",
            "Work",
        ));
        assert_eq!(blocked["key"], "blocked");
        assert_eq!(blocked["provider"], "Gmail");
        let address = value(&banner_text_plan(
            r#"{"kind":"recipient","address":"x@example.com"}"#,
            "Gmail",
            "",
        ));
        assert_eq!(address["key"], "recipientAddress");
        assert_eq!(address["address"], "x@example.com");
        let recipient = value(&banner_text_plan(r#"{"kind":"recipient"}"#, "Gmail", ""));
        assert_eq!(recipient["key"], "recipient");
        let rejected = value(&banner_text_plan(r#"{"kind":"rejected"}"#, "Gmail", ""));
        assert_eq!(rejected["key"], "rejected");
        let large = value(&banner_text_plan(r#"{"kind":"tooLarge"}"#, "Gmail", ""));
        assert_eq!(large["key"], "tooLarge");
        let failed = value(&banner_text_plan(r#"{"kind":"what"}"#, "Gmail", ""));
        assert_eq!(failed["key"], "failed");
        assert_eq!(value(&banner_text_plan("null", "Gmail", ""))["key"], "none");

        assert_eq!(
            value(&fix_plan(banner)),
            json!({"fix": "account", "action": "account", "account": 4})
        );
        assert_eq!(
            value(&fix_plan(r#"{"kind":"blocked","waits":true,"account":7}"#)),
            json!({"fix": "account", "action": "account", "account": 7})
        );
        assert_eq!(
            value(&fix_plan(r#"{"kind":"blocked","account":7}"#))["fix"],
            "retry"
        );
        assert_eq!(
            value(&fix_plan(r#"{"kind":"tooLarge"}"#)),
            json!({"fix": "edit", "action": "edit", "account": null})
        );
        assert_eq!(
            value(&fix_plan(r#"{"kind":"rejected"}"#))["fix"],
            "retry"
        );
        assert_eq!(
            value(&fix_plan("null")),
            json!({"fix": "", "action": "retry", "account": null})
        );
    }

    #[test]
    fn outgoing_card_menu_images_and_links() {
        assert_eq!(value(&menu_target(true))["kind"], "message");
        assert_eq!(value(&menu_target(false))["kind"], "own");
        let page = value(&menu_page_plan(r#"{"text":"Hi","link":"https://a"}"#));
        assert_eq!(page["hasPage"], true);
        assert_eq!(page["copy"], true);
        assert_eq!(page["copyLink"], true);
        let empty = value(&menu_page_plan("null"));
        assert_eq!(empty["hasPage"], false);
        assert_eq!(empty["copy"], false);
        assert_eq!(empty["copyLink"], false);
        let no_text = value(&menu_page_plan(r#"{"text":"","link":""}"#));
        assert_eq!(no_text["hasPage"], true);
        assert_eq!(no_text["copy"], false);

        assert!(images_allowed(true, false, "news@example.com", r#"["news@example.com"]"#));
        assert!(images_allowed(true, true, "news@example.com", "[]"));
        assert!(images_allowed(false, false, "", "[]"));
        assert!(!images_allowed(true, false, "news@example.com", "[]"));
        assert!(images_blocked(true, true, true, false));
        assert!(!images_blocked(true, true, true, true));
        assert!(!images_blocked(false, true, true, false));
    }
}
