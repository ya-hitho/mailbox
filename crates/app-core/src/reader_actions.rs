//! Toolkit-free rules and decisions for `ReaderActions.qml`: thread and message action menus,
//! reply/reply-all/forward choices, action target resolution, pending thread-menu requests,
//! source-folder and move plans, picker groups and PDF request decisions.
//!
//! QML keeps the menu/popup item identity, geometry, focus, localized strings, key hints and the
//! imperative calls to `MailService` and the shell. Structured entries carry label, keyboard and
//! reason keys; QML maps them with `qsTr` and `Keymap.hint`.

use serde_json::{Map, Value, json};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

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

fn field_bool(value: &Value, key: &str) -> bool {
    js_truthy(field(value, key))
}

fn field_str<'a>(value: &'a Value, key: &str) -> &'a str {
    field(value, key).and_then(Value::as_str).unwrap_or("")
}

fn value_f64(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    value_f64(field(value, key)).unwrap_or(default)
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

fn js_number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

fn strict_eq(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Number(a)), Some(Value::Number(b))) => a.as_f64() == b.as_f64(),
        (Some(Value::String(a)), Some(Value::String(b))) => a == b,
        (Some(Value::Bool(a)), Some(Value::Bool(b))) => a == b,
        _ => false,
    }
}

fn numbers(value: Option<&Value>) -> Vec<f64> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(|item| value_f64(Some(item))).collect())
        .unwrap_or_default()
}

fn parse_rows(text: &str) -> Vec<Value> {
    match parse(text) {
        Value::Array(items) => items,
        _ => Vec::new(),
    }
}

fn parse_numbers(text: &str) -> Vec<f64> {
    numbers(Some(&parse(text)))
}

fn action(id: &str, label_key: &str, icon: &str) -> Map<String, Value> {
    let mut entry = Map::new();
    entry.insert("kind".into(), Value::String("action".into()));
    entry.insert("id".into(), Value::String(id.into()));
    entry.insert("labelKey".into(), Value::String(label_key.into()));
    entry.insert("labelArg".into(), Value::String(String::new()));
    entry.insert("icon".into(), Value::String(icon.into()));
    entry.insert("kbdKey".into(), Value::String(String::new()));
    entry.insert("kbd".into(), Value::String(String::new()));
    entry.insert("reasonKey".into(), Value::String(String::new()));
    entry.insert("reason".into(), Value::String(String::new()));
    entry.insert("danger".into(), Value::Bool(false));
    entry
}

fn with_kbd(mut entry: Map<String, Value>, key: &str) -> Map<String, Value> {
    entry.insert("kbdKey".into(), Value::String(key.into()));
    entry
}

fn with_kbd_literal(mut entry: Map<String, Value>, key: &str) -> Map<String, Value> {
    entry.insert("kbd".into(), Value::String(key.into()));
    entry
}

fn with_reason(mut entry: Map<String, Value>, key: &str) -> Map<String, Value> {
    entry.insert("reasonKey".into(), Value::String(key.into()));
    entry
}

fn with_danger(mut entry: Map<String, Value>) -> Map<String, Value> {
    entry.insert("danger".into(), Value::Bool(true));
    entry
}

fn separator() -> Value {
    json!({"kind": "separator"})
}

fn heading(count: usize) -> Value {
    json!({"kind": "heading", "titleKey": "selectedCount", "count": count})
}

fn open_window_value() -> Value {
    Value::Object(action("openWindow", "openWindow", "external"))
}

fn from_sender_value(name: &str, address: &str) -> Value {
    let first = name.split(' ').next().unwrap_or("");
    let arg = if first.is_empty() { address } else { first };
    let mut entry = action("fromSender", "fromSender", "search");
    entry.insert("labelArg".into(), Value::String(arg.into()));
    Value::Object(entry)
}

fn reply_entries(
    all: bool,
    forward_reason_key: &str,
    forward_reason_text: &str,
    list: bool,
    default_reply_all: bool,
    offline: bool,
) -> Vec<Value> {
    let all_first = all && default_reply_all;
    let mut entries = Vec::new();
    let reply = with_kbd(
        action("reply", "reply", "reply"),
        if all_first {
            "mail.replyAll"
        } else {
            "mail.reply"
        },
    );
    entries.push(Value::Object(reply));
    if all {
        let reply_all = with_kbd(
            action("replyAll", "replyAll", "reply-all"),
            if all_first {
                "mail.reply"
            } else {
                "mail.replyAll"
            },
        );
        entries.push(Value::Object(reply_all));
    }
    if list {
        entries.push(Value::Object(with_kbd(
            action("replyList", "replyList", "people"),
            "mail.replyList",
        )));
    }
    let mut forward = action("forward", "forward", "forward");
    forward.insert("kbdKey".into(), Value::String("mail.forward".into()));
    if !forward_reason_key.is_empty() {
        forward.insert(
            "reasonKey".into(),
            Value::String(forward_reason_key.into()),
        );
    }
    if !forward_reason_text.is_empty() {
        forward.insert("reason".into(), Value::String(forward_reason_text.into()));
    }
    entries.push(Value::Object(forward));
    let mut attached = action("forwardAttached", "forwardAttached", "paperclip");
    if offline {
        attached.insert(
            "reasonKey".into(),
            Value::String("forwardAttachedOffline".into()),
        );
    }
    entries.push(Value::Object(attached));
    entries
}

/// The Reply, Reply all, Reply to list, Forward and Forward as attachment entries.
pub fn replies(
    all: bool,
    forward_reason: &str,
    list: bool,
    default_reply_all: bool,
    offline: bool,
) -> String {
    to_json(Value::Array(reply_entries(
        all,
        "",
        forward_reason,
        list,
        default_reply_all,
        offline,
    )))
}

/// "All mail from <first name>" or the address when the name has no first word.
pub fn from_sender(name: &str, address: &str) -> String {
    to_json(from_sender_value(name, address))
}

/// Open in new window.
pub fn open_window() -> String {
    to_json(open_window_value())
}

fn archive_reason_key(rows: &[Value]) -> &'static str {
    if rows
        .iter()
        .any(|row| !field_bool(row, "canArchive") && field_bool(row, "archiveGone"))
    {
        "archiveGone"
    } else if rows.iter().any(|row| !field_bool(row, "canArchive")) {
        "noArchive"
    } else {
        ""
    }
}

/// Why Archive is off: an empty key when it works.
pub fn archive_reason(rows_json: &str) -> String {
    archive_reason_key(&parse_rows(rows_json)).to_owned()
}

fn any_negative(rows: &[Value], key: &str) -> bool {
    rows.iter()
        .any(|row| value_f64(field(row, key)).is_some_and(|n| n < 0.0))
}

fn selected_contains(selected: &[f64], id: Option<f64>) -> bool {
    id.is_some_and(|id| selected.iter().any(|value| *value == id))
}

fn thread_entries(
    rows: &[Value],
    alone: bool,
    selected: &[f64],
    windowed: bool,
    in_drafts: bool,
    can_select_unread: bool,
    has_draft: bool,
    default_reply_all: bool,
    offline: bool,
) -> Vec<Value> {
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let first_id = value_f64(field(first, "id"));
    let bulk = !alone && (rows.len() > 1 || selected_contains(selected, first_id));
    let mut entries = Vec::new();
    if bulk {
        entries.push(heading(rows.len()));
    } else {
        entries.extend(reply_entries(
            field_bool(first, "canReplyAll"),
            "",
            "",
            field_bool(first, "canReplyList"),
            default_reply_all,
            offline,
        ));
        entries.push(separator());
    }
    let archive = rows.iter().all(|row| field_bool(row, "inInbox"));
    if archive {
        entries.push(Value::Object(with_reason(
            with_kbd(action("archive", "archive", "archive"), "mail.archive"),
            archive_reason_key(rows),
        )));
    } else {
        let mut entry = with_kbd(action("inbox", "inbox", "inbox"), "mail.archive");
        if any_negative(rows, "inboxId") {
            entry.insert("reasonKey".into(), Value::String("noInbox".into()));
        }
        entries.push(Value::Object(entry));
    }
    let move_cross = rows
        .iter()
        .any(|row| !strict_eq(field(row, "accountId"), field(first, "accountId")));
    let mut move_entry = with_kbd(action("move", "move", "move"), "mail.move");
    if move_cross {
        move_entry.insert(
            "reasonKey".into(),
            Value::String("moveCrossAccount".into()),
        );
    }
    entries.push(Value::Object(move_entry));
    let starred = if rows.iter().all(|row| field_bool(row, "starred")) {
        action("unstar", "unstar", "star-fill")
    } else {
        action("star", "star", "star")
    };
    entries.push(Value::Object(with_kbd(starred, "mail.star")));
    let read = if rows.iter().any(|row| field_bool(row, "unread")) {
        action("read", "read", "mark-read")
    } else {
        action("unread", "unread", "mark-unread")
    };
    entries.push(Value::Object(with_kbd(read, "mail.toggleRead")));
    if bulk {
        if rows.len() == 1 {
            entries.push(open_window_value());
        }
        if can_select_unread {
            entries.push(Value::Object(action("selectUnread", "selectUnread", "check-square")));
        }
        entries.push(Value::Object(with_kbd_literal(
            action("clear", "clear", "x"),
            "Esc",
        )));
        if rows.iter().all(|row| field_bool(row, "canDelete")) {
            entries.push(separator());
            entries.push(Value::Object(with_danger(with_kbd(
                action("delete", "delete", "trash"),
                "mail.delete",
            ))));
        }
        return entries;
    }
    entries.push(separator());
    if !windowed {
        entries.push(open_window_value());
    }
    if js_truthy(field(first, "fromAddress")) {
        entries.push(from_sender_value(
            field_str(first, "fromName"),
            field_str(first, "fromAddress"),
        ));
    }
    entries.push(Value::Object(action("savePdf", "savePdf", "download")));
    if !windowed {
        entries.push(Value::Object(with_kbd(
            action("select", "select", "check-square"),
            "mail.select",
        )));
    }
    entries.push(separator());
    if rows.iter().all(|row| field_bool(row, "inSpam")) {
        let mut entry = action("notSpam", "notSpam", "inbox");
        if any_negative(rows, "inboxId") {
            entry.insert("reasonKey".into(), Value::String("noInbox".into()));
        }
        entries.push(Value::Object(entry));
    } else {
        let mut entry = action("spam", "spam", "spam");
        if any_negative(rows, "spamId") {
            entry.insert("reasonKey".into(), Value::String("noSpam".into()));
        }
        entries.push(Value::Object(entry));
    }
    if in_drafts {
        if has_draft {
            entries.push(Value::Object(with_danger(with_kbd(
                action("discardDraft", "discardDraft", "trash"),
                "mail.delete",
            ))));
        }
        return entries;
    }
    if rows.iter().all(|row| field_bool(row, "canDelete")) {
        entries.push(Value::Object(with_danger(with_kbd(
            action("delete", "delete", "trash"),
            "mail.delete",
        ))));
    }
    entries
}

/// The thread context menu (or its palette command list) for the loaded rows.
#[allow(clippy::too_many_arguments)]
pub fn thread_items(
    rows_json: &str,
    alone: bool,
    selected_json: &str,
    windowed: bool,
    in_drafts: bool,
    can_select_unread: bool,
    has_draft: bool,
    default_reply_all: bool,
    offline: bool,
) -> String {
    let rows = parse_rows(rows_json);
    let selected = parse_numbers(selected_json);
    to_json(Value::Array(thread_entries(
        &rows,
        alone,
        &selected,
        windowed,
        in_drafts,
        can_select_unread,
        has_draft,
        default_reply_all,
        offline,
    )))
}

/// Copy, Copy link address and Select all for a right-click in a mail page.
pub fn page_items(has_page: bool, has_text: bool, has_link: bool) -> String {
    if !has_page {
        return "[]".into();
    }
    let mut entries = Vec::new();
    if has_text {
        entries.push(Value::Object(with_kbd_literal(
            action("copy", "copy", "copy"),
            "Ctrl C",
        )));
    }
    if has_link {
        entries.push(Value::Object(action("copyLink", "copyLink", "link")));
    }
    entries.push(Value::Object(with_kbd_literal(
        action("selectAll", "selectAll", ""),
        "Ctrl A",
    )));
    entries.push(separator());
    to_json(Value::Array(entries))
}

/// The actions of one message (a card's or a collapsed message's menu).
#[allow(clippy::too_many_arguments)]
pub fn message_items(
    message_json: &str,
    forward_blocked: bool,
    default_reply_all: bool,
    offline: bool,
    details_visible: bool,
    has_design: bool,
    themed: bool,
) -> String {
    let message = parse(message_json);
    if !message.is_object() {
        return "[]".into();
    }
    let mut entries = reply_entries(
        field_bool(&message, "can_reply_all"),
        if forward_blocked {
            "forwardBlocked"
        } else {
            ""
        },
        "",
        field_bool(&message, "can_reply_list"),
        default_reply_all,
        offline,
    );
    entries.push(separator());
    entries.push(Value::Object(action(
        "unreadFrom",
        "unreadFrom",
        "mark-unread",
    )));
    let sender = field(&message, "sender");
    let sender_name = sender.map(|value| field_str(value, "name")).unwrap_or("");
    let sender_email = sender.and_then(|value| field(value, "email"));
    if js_truthy(sender_email) {
        entries.push(from_sender_value(
            sender_name,
            sender_email.and_then(Value::as_str).unwrap_or(""),
        ));
    }
    entries.push(separator());
    entries.push(Value::Object(with_kbd(
        action(
            "details",
            if details_visible {
                "detailsHide"
            } else {
                "detailsShow"
            },
            "info",
        ),
        "mail.details",
    )));
    if field_bool(&message, "html") && !field_bool(&message, "plain") && has_design {
        let key = if themed {
            "mailColorsShowAsSent"
        } else {
            "mailColorsMatchTheme"
        };
        entries.push(Value::Object(action("mailColors", key, "image")));
    }
    entries.push(Value::Object(action("savePdf", "savePdf", "download")));
    if field_f64(&message, "id", 0.0) > 0.0 {
        entries.push(Value::Object(with_kbd(
            action("viewOriginal", "viewOriginal", "code"),
            "mail.viewOriginal",
        )));
    }
    if js_truthy(field(&message, "message_id")) {
        entries.push(Value::Object(action("copyId", "copyId", "copy")));
    }
    to_json(Value::Array(entries))
}

/// The Save as PDF request descriptor, or "" when there is no thread or reader.
#[allow(clippy::too_many_arguments)]
pub fn pdf_request(
    thread: f64,
    message: f64,
    has_reader: bool,
    look: &str,
    font: &str,
    size: f64,
    block_remote: bool,
    allowed_json: &str,
    load_once_json: &str,
) -> String {
    if thread < 0.0 || !has_reader {
        return String::new();
    }
    let allowed = match parse(allowed_json) {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    let mut once: Vec<f64> = Vec::new();
    if let Value::Object(map) = parse(load_once_json) {
        for (key, value) in map {
            if !js_truthy(Some(&value)) {
                continue;
            }
            if let Ok(number) = key.parse::<f64>() {
                if number.is_finite() {
                    once.push(number);
                }
            }
        }
    }
    once.sort_by(|a, b| a.total_cmp(b));
    let mut request = Map::new();
    request.insert("thread".into(), json_number(thread));
    request.insert("message".into(), json_number(message));
    request.insert("look".into(), Value::String(look.into()));
    request.insert("font".into(), Value::String(font.into()));
    request.insert("size".into(), json_number(size));
    request.insert("blockRemote".into(), Value::Bool(block_remote));
    request.insert("allowed".into(), Value::Array(allowed));
    request.insert(
        "once".into(),
        Value::Array(once.into_iter().map(json_number).collect()),
    );
    to_json(Value::Object(request))
}

/// What a finished PDF save shows: the saved toast, the missing-parts message or the error.
pub fn pdf_saved_kind(ok: bool, detail: &str) -> &'static str {
    if ok {
        "saved"
    } else if detail == "notDownloaded" {
        "notDownloaded"
    } else {
        "error"
    }
}

/// Whether a request discards a draft at once, is ignored, or asks for the thread metadata.
pub fn request_plan(
    id: f64,
    bulk: bool,
    alone: bool,
    in_drafts: bool,
    command: &str,
    selected_json: &str,
) -> String {
    if command == "delete" && in_drafts {
        return to_json(json!({"kind": "discardDraft"}));
    }
    if id < 0.0 {
        return to_json(json!({"kind": "ignore"}));
    }
    let selected = parse_numbers(selected_json);
    let ids = if !alone && (bulk || selected.iter().any(|value| *value == id)) {
        selected
    } else {
        vec![id]
    };
    to_json(json!({
        "kind": "request",
        "ids": ids.into_iter().map(json_number).collect::<Vec<_>>(),
    }))
}

/// Whether the cached current thread row stays, and whether the shell should request it again.
pub fn refresh_current_plan(current_json: &str, current_thread: f64) -> String {
    let current = parse(current_json);
    let keep = current.as_object().is_some_and(|object| {
        object
            .get("id")
            .and_then(|value| value_f64(Some(value)))
            .is_some_and(|id| id == current_thread)
    });
    to_json(json!({
        "keep": keep,
        "request": current_thread >= 0.0,
        "thread": json_number(current_thread),
    }))
}

fn either_of(command: &str) -> &'static [&'static str] {
    const ARCHIVE: &[&str] = &["archive", "inbox"];
    const STAR: &[&str] = &["star", "unstar"];
    const READ: &[&str] = &["read", "unread"];
    match command {
        "archiveKey" => ARCHIVE,
        "starKey" => STAR,
        "readKey" => READ,
        _ => &[],
    }
}

/// The state transition for one `MailService.threadMenuReady` signal: the cached current row,
/// pending request accumulation, palette items, menu items or the matched command.
#[allow(clippy::too_many_arguments)]
pub fn thread_menu_ready_plan(
    pending_json: &str,
    id: f64,
    json: &str,
    current_thread: f64,
    selected_json: &str,
    windowed: bool,
    in_drafts: bool,
    can_select_unread: bool,
    has_draft: bool,
    default_reply_all: bool,
    offline: bool,
) -> String {
    let pending = parse(pending_json);
    let parsed = parse(json);
    let row = match &parsed {
        Value::Object(map) => {
            let mut value = map.clone();
            value.insert("id".into(), json_number(id));
            Some(Value::Object(value))
        }
        _ => None,
    };
    let selected = parse_numbers(selected_json);
    let mut plan = Map::new();
    plan.insert("currentUpdate".into(), Value::Bool(false));
    plan.insert("current".into(), Value::Null);
    plan.insert("pendingAction".into(), Value::String("keep".into()));
    plan.insert("pendingData".into(), Value::Null);
    plan.insert("requestKind".into(), Value::String("none".into()));
    plan.insert("paletteItems".into(), Value::Array(Vec::new()));
    plan.insert("rows".into(), Value::Array(Vec::new()));
    plan.insert("alone".into(), Value::Bool(false));
    plan.insert("items".into(), Value::Array(Vec::new()));
    plan.insert("match".into(), Value::Null);
    plan.insert("refuse".into(), Value::Bool(false));
    if id == current_thread {
        plan.insert("currentUpdate".into(), Value::Bool(true));
        plan.insert("current".into(), row.clone().unwrap_or(Value::Null));
    }
    let Some(request) = pending.as_object() else {
        return to_json(Value::Object(plan));
    };
    let ids = numbers(request.get("ids"));
    if !ids.iter().any(|key| *key == id) {
        return to_json(Value::Object(plan));
    }
    let Some(row) = row else {
        plan.insert("pendingAction".into(), Value::String("clear".into()));
        return to_json(Value::Object(plan));
    };
    let mut data = match request.get("data") {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    data.insert(js_number(id), row);
    let complete = ids.iter().all(|key| data.contains_key(&js_number(*key)));
    if !complete {
        plan.insert("pendingAction".into(), Value::String("update".into()));
        plan.insert("pendingData".into(), Value::Object(data));
        return to_json(Value::Object(plan));
    }
    plan.insert("pendingAction".into(), Value::String("clear".into()));
    let rows: Vec<Value> = ids
        .iter()
        .map(|key| {
            data.get(&js_number(*key))
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect();
    let alone = request.get("alone").is_some_and(|value| js_truthy(Some(value)));
    let entries = thread_entries(
        &rows,
        alone,
        &selected,
        windowed,
        in_drafts,
        can_select_unread,
        has_draft,
        default_reply_all,
        offline,
    );
    plan.insert("alone".into(), Value::Bool(alone));
    plan.insert("rows".into(), Value::Array(rows));
    let kind = request.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind == "palette" {
        let palette: Vec<Value> = entries
            .into_iter()
            .filter(|entry| {
                let Some(object) = entry.as_object() else {
                    return false;
                };
                let id = object.get("id").and_then(Value::as_str).unwrap_or("");
                let reason_key = object
                    .get("reasonKey")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let reason = object.get("reason").and_then(Value::as_str).unwrap_or("");
                !id.is_empty()
                    && id != "openWindow"
                    && reason_key.is_empty()
                    && reason.is_empty()
            })
            .collect();
        plan.insert("requestKind".into(), Value::String("palette".into()));
        plan.insert("paletteItems".into(), Value::Array(palette));
        return to_json(Value::Object(plan));
    }
    if kind == "menu" {
        plan.insert("requestKind".into(), Value::String("menu".into()));
        plan.insert("items".into(), Value::Array(entries));
        return to_json(Value::Object(plan));
    }
    let command = request
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or("");
    let candidates = either_of(command);
    let found = entries.into_iter().find(|entry| {
        let Some(object) = entry.as_object() else {
            return false;
        };
        if object.get("kind").and_then(Value::as_str) != Some("action") {
            return false;
        }
        let Some(id) = object.get("id").and_then(Value::as_str) else {
            return false;
        };
        id == command || candidates.contains(&id)
    });
    plan.insert("requestKind".into(), Value::String("command".into()));
    if let Some(found) = found {
        let refuse = found.as_object().is_some_and(|object| {
            let reason_key = object
                .get("reasonKey")
                .and_then(Value::as_str)
                .unwrap_or("");
            let reason = object.get("reason").and_then(Value::as_str).unwrap_or("");
            !reason_key.is_empty() || !reason.is_empty()
        });
        plan.insert("match".into(), found);
        plan.insert("refuse".into(), Value::Bool(refuse));
    }
    to_json(Value::Object(plan))
}

fn source_folder_value(row: &Value, searching: bool, folder: &str, mailbox: &str) -> f64 {
    if !searching {
        let folders = field(row, "folders")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !folder.is_empty() {
            return folders
                .iter()
                .find(|entry| field(entry, "name").and_then(Value::as_str) == Some(folder))
                .map(|entry| field_f64(entry, "id", -1.0))
                .unwrap_or(-1.0);
        }
        if let Some(active) = folders.iter().find(|entry| {
            field(entry, "role").and_then(Value::as_str) == Some(mailbox)
                && field_bool(entry, "current")
        }) {
            return field_f64(active, "id", -1.0);
        }
    }
    if field_bool(row, "inInbox") {
        field_f64(row, "inboxId", -1.0)
    } else {
        -1.0
    }
}

/// The folder a move takes the thread from.
pub fn source_folder(row_json: &str, searching: bool, folder: &str, mailbox: &str) -> f64 {
    source_folder_value(&parse(row_json), searching, folder, mailbox)
}

/// The `MailService.moveThread` calls for each row, with its source folder.
pub fn move_plan(
    rows_json: &str,
    destination: f64,
    searching: bool,
    folder: &str,
    mailbox: &str,
) -> String {
    let rows = parse_rows(rows_json);
    let moves: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "thread": json_number(field_f64(row, "id", -1.0)),
                "destination": json_number(destination),
                "source": json_number(source_folder_value(row, searching, folder, mailbox)),
            })
        })
        .collect();
    to_json(Value::Array(moves))
}

/// Whether all rows belong to the current selection (and the action is not alone).
pub fn on_checked(rows_json: &str, selected_json: &str, alone: bool) -> bool {
    let rows = parse_rows(rows_json);
    let selected = parse_numbers(selected_json);
    if alone || selected.is_empty() {
        return false;
    }
    rows.iter().all(|row| {
        value_f64(field(row, "id"))
            .is_some_and(|id| selected.iter().any(|value| *value == id))
    })
}

/// Whether the keys and the palette act on the selection instead of the open thread.
pub fn on_selection(selected_json: &str, reader_paged: bool) -> bool {
    !parse_numbers(selected_json).is_empty() && !reader_paged
}

/// The thread an action without a target acts on.
pub fn target(selected_json: &str, reader_paged: bool, current_thread: f64) -> f64 {
    let selected = parse_numbers(selected_json);
    if !selected.is_empty() && !reader_paged {
        selected[selected.len() - 1]
    } else {
        current_thread
    }
}

fn on_checked_value(rows: &[Value], selected: &[f64], alone: bool) -> bool {
    if alone || selected.is_empty() {
        return false;
    }
    rows.iter().all(|row| {
        value_f64(field(row, "id"))
            .is_some_and(|id| selected.iter().any(|value| *value == id))
    })
}

/// The plan for `ReaderActions.run`: whether to ignore a stale message menu, whether the action
/// counts as using the reader, and the effect to run.
pub fn run_plan(input_json: &str) -> String {
    let input = parse(input_json);
    let action = field_str(&input, "action");
    let via = field_str(&input, "via");
    let current_thread = field_f64(&input, "currentThread", -1.0);
    let message_thread = field_f64(&input, "messageThread", -1.0);
    let message_target = field(&input, "messageTarget").filter(|value| !value.is_null());
    let message_id = message_target.and_then(|target| value_f64(field(target, "id")));
    let message_email = message_target
        .map(|target| field_str(target, "senderEmail"))
        .unwrap_or("");
    let rows = field(&input, "targets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let selected = numbers(field(&input, "selected"));
    let alone = field_bool(&input, "alone");
    let thread_subject = field_str(&input, "threadSubject");
    let searching = field_bool(&input, "searching");
    let folder = field_str(&input, "folder");
    let mailbox = field_str(&input, "mailbox");
    if message_target.is_some() && message_thread != current_thread {
        return to_json(json!({
            "ignore": true,
            "readerUsed": false,
            "effect": {"kind": "none"},
        }));
    }
    let reader_used = message_target.is_some()
        || rows
            .iter()
            .any(|row| value_f64(field(row, "id")) == Some(current_thread));
    let first = rows.first();
    let first_id = first.and_then(|row| value_f64(field(row, "id"))).unwrap_or(-1.0);
    let first_newest = first
        .and_then(|row| value_f64(field(row, "newest")))
        .unwrap_or(-1.0);
    let first_subject = first
        .map(|row| field_str(row, "subject").to_owned())
        .unwrap_or_default();
    let first_from_address = first
        .map(|row| field_str(row, "fromAddress").to_owned())
        .unwrap_or_default();
    let message_message = if message_target.is_some() {
        message_id.unwrap_or(-1.0)
    } else {
        first_newest
    };
    let effect = match action {
        "reply" | "replyAll" | "replyList" | "forward" => json!({
            "kind": "compose",
            "action": action,
            "message": json_number(message_message),
        }),
        "forwardAttached" => json!({
            "kind": "forwardAttached",
            "message": json_number(message_message),
        }),
        "mailColors" => json!({
            "kind": "mailColors",
            "message": json_number(message_id.unwrap_or(-1.0)),
        }),
        "details" => json!({
            "kind": "details",
            "message": json_number(message_id.unwrap_or(-1.0)),
        }),
        "savePdf" => {
            let thread = if message_target.is_some() {
                message_thread
            } else {
                first_id
            };
            let message = if message_target.is_some() {
                message_id.unwrap_or(-1.0)
            } else {
                -1.0
            };
            let subject = if message_target.is_some() {
                thread_subject.to_owned()
            } else {
                first_subject
            };
            json!({
                "kind": "savePdf",
                "thread": json_number(thread),
                "message": json_number(message),
                "subject": subject,
            })
        }
        "viewOriginal" => json!({
            "kind": "viewOriginal",
            "message": json_number(message_id.unwrap_or(-1.0)),
        }),
        "copyId" => json!({
            "kind": "copyId",
            "message": json_number(message_id.unwrap_or(-1.0)),
        }),
        "copy" | "copyLink" => json!({
            "kind": "copyText",
            "source": if action == "copyLink" { "link" } else { "text" },
        }),
        "selectAll" => json!({"kind": "selectAll"}),
        "unreadFrom" => json!({
            "kind": "unreadFrom",
            "thread": json_number(message_thread),
            "message": json_number(message_id.unwrap_or(-1.0)),
        }),
        "fromSender" => {
            let address = if message_target.is_some() {
                message_email.to_owned()
            } else {
                first_from_address
            };
            json!({"kind": "searchSender", "address": address})
        }
        "move" => json!({
            "kind": "movePicker",
            "bulk": on_checked_value(&rows, &selected, alone),
        }),
        "openWindow" => json!({
            "kind": "openWindow",
            "thread": json_number(first_id),
        }),
        "select" => json!({
            "kind": "select",
            "thread": json_number(first_id),
        }),
        "selectUnread" => json!({"kind": "selectUnread"}),
        "clear" => json!({"kind": "clearSelection"}),
        "discardDraft" => json!({"kind": "discardDraft", "via": via}),
        _ if on_checked_value(&rows, &selected, alone)
            && matches!(action, "archive" | "delete" | "inbox") =>
        {
            json!({"kind": "removeTogether", "action": action})
        }
        _ => {
            let mut steps = Vec::new();
            for row in &rows {
                let thread = field_f64(row, "id", -1.0);
                match action {
                    "archive" => steps.push(json!({
                        "kind": "archive",
                        "thread": json_number(thread),
                    })),
                    "delete" => steps.push(json!({
                        "kind": "trash",
                        "thread": json_number(thread),
                    })),
                    "spam" | "notSpam" | "inbox" => {
                        let (destination, source) = if action == "spam" {
                            (
                                field_f64(row, "spamId", -1.0),
                                source_folder_value(row, searching, folder, mailbox),
                            )
                        } else {
                            let source = if field_bool(row, "inSpam") {
                                field_f64(row, "spamId", -1.0)
                            } else if field_bool(row, "inTrash") {
                                field_f64(row, "trashId", -1.0)
                            } else {
                                source_folder_value(row, searching, folder, mailbox)
                            };
                            (field_f64(row, "inboxId", -1.0), source)
                        };
                        steps.push(json!({
                            "kind": "move",
                            "thread": json_number(thread),
                            "destination": json_number(destination),
                            "source": json_number(source),
                        }));
                    }
                    "star" | "unstar" => steps.push(json!({
                        "kind": "star",
                        "thread": json_number(thread),
                        "starred": action == "star",
                    })),
                    "read" | "unread" => steps.push(json!({
                        "kind": "read",
                        "thread": json_number(thread),
                        "unread": action == "unread",
                    })),
                    _ => {}
                }
            }
            let ids: Vec<Value> = rows
                .iter()
                .map(|row| json_number(field_f64(row, "id", -1.0)))
                .collect();
            let undo = match action {
                "archive" => "unarchive",
                "delete" => "undoTrash",
                _ => "",
            };
            let moved = matches!(action, "archive" | "delete" | "spam" | "notSpam" | "inbox");
            json!({
                "kind": "batch",
                "steps": steps,
                "ids": ids,
                "undo": undo,
                "moved": moved,
            })
        }
    };
    to_json(json!({
        "ignore": false,
        "readerUsed": reader_used,
        "effect": effect,
    }))
}

/// The Move picker's groups for the query: this account's folders sorted by name, then Spam and
/// Trash; groups with no match are left out.
pub fn picker_groups(rows_json: &str, query: &str) -> String {
    let rows = parse_rows(rows_json);
    let Some(first) = rows.first() else {
        return "[]".into();
    };
    let needle = query.trim().to_lowercase();
    let folders = field(first, "folders")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut ordinary = Vec::new();
    let mut special = Vec::new();
    for folder in folders {
        if !field_str(&folder, "name")
            .to_lowercase()
            .contains(&needle)
        {
            continue;
        }
        let role = field(&folder, "role").and_then(Value::as_str);
        if role == Some("spam") || role == Some("trash") {
            special.push(folder);
        } else {
            ordinary.push(folder);
        }
    }
    ordinary.sort_by(|a, b| {
        field_str(a, "name")
            .to_lowercase()
            .cmp(&field_str(b, "name").to_lowercase())
    });
    let entry = |folder: &Value| -> Value {
        let role = field(folder, "role").and_then(Value::as_str).unwrap_or("");
        let icon = if role == "trash" || role == "spam" {
            role
        } else {
            "folder"
        };
        let folder_id = field(folder, "id");
        let current = rows.iter().all(|row| {
            field(row, "folders")
                .and_then(Value::as_array)
                .is_some_and(|folders| {
                    folders.iter().any(|own| {
                        strict_eq(field(own, "id"), folder_id) && field_bool(own, "current")
                    })
                })
        });
        json!({
            "label": field_str(folder, "name"),
            "icon": icon,
            "folderId": folder_id.cloned().unwrap_or(Value::Null),
            "current": current,
        })
    };
    let ordinary_items: Vec<Value> = ordinary.iter().map(&entry).collect();
    let special_items: Vec<Value> = special.iter().map(&entry).collect();
    let mut groups = Vec::new();
    if !ordinary_items.is_empty() {
        groups.push(json!({
            "titleKind": "account",
            "title": field_str(first, "accountName"),
            "items": ordinary_items,
        }));
    }
    if !special_items.is_empty() {
        groups.push(json!({
            "titleKind": "spamTrash",
            "title": "",
            "items": special_items,
        }));
    }
    to_json(Value::Array(groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    fn ids(entries: &Value) -> Vec<String> {
        entries
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| entry.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect()
    }

    fn entry<'a>(entries: &'a Value, id: &str) -> &'a Value {
        entries
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry.get("id").and_then(Value::as_str) == Some(id))
            .unwrap_or_else(|| panic!("missing entry {id}"))
    }

    fn row(id: i64, fields: Value) -> Value {
        let mut object = fields.as_object().cloned().unwrap_or_default();
        object.insert("id".into(), json!(id));
        Value::Object(object)
    }

    #[test]
    fn replies_order_hints_and_offline_rules() {
        let normal = parse(&replies(false, "", false, false, false));
        assert_eq!(ids(&normal), vec!["reply", "forward", "forwardAttached"]);
        assert_eq!(entry(&normal, "reply")["kbdKey"], "mail.reply");
        assert_eq!(entry(&normal, "forward")["kbdKey"], "mail.forward");

        let all = parse(&replies(true, "", true, false, false));
        assert_eq!(
            ids(&all),
            vec!["reply", "replyAll", "replyList", "forward", "forwardAttached"]
        );
        assert_eq!(entry(&all, "replyAll")["kbdKey"], "mail.replyAll");
        assert_eq!(entry(&all, "replyList")["kbdKey"], "mail.replyList");

        let all_first = parse(&replies(true, "", false, true, false));
        assert_eq!(entry(&all_first, "reply")["kbdKey"], "mail.replyAll");
        assert_eq!(entry(&all_first, "replyAll")["kbdKey"], "mail.reply");

        let single_default = parse(&replies(false, "", false, true, false));
        assert_eq!(entry(&single_default, "reply")["kbdKey"], "mail.reply");

        let blocked = parse(&replies(false, "offline", false, false, true));
        assert_eq!(entry(&blocked, "forward")["reason"], "offline");
        assert_eq!(
            entry(&blocked, "forwardAttached")["reasonKey"],
            "forwardAttachedOffline"
        );
    }

    #[test]
    fn from_sender_uses_first_name_then_address() {
        let named = parse(&from_sender("Lina Haddad", "lina@example.com"));
        assert_eq!(named["labelKey"], "fromSender");
        assert_eq!(named["labelArg"], "Lina");
        assert_eq!(named["icon"], "search");

        let empty = parse(&from_sender("", "lina@example.com"));
        assert_eq!(empty["labelArg"], "lina@example.com");
        let spaces = parse(&from_sender("  Lina", "lina@example.com"));
        assert_eq!(spaces["labelArg"], "lina@example.com");
    }

    #[test]
    fn archive_reason_prefers_the_gone_folder() {
        let ok = row(1, json!({"canArchive": true, "archiveGone": false}));
        let missing = row(2, json!({"canArchive": false, "archiveGone": false}));
        let gone = row(3, json!({"canArchive": false, "archiveGone": true}));
        assert_eq!(archive_reason(&json!([ok]).to_string()), "");
        assert_eq!(archive_reason(&json!([missing]).to_string()), "noArchive");
        assert_eq!(
            archive_reason(&json!([missing, gone]).to_string()),
            "archiveGone"
        );
    }

    #[test]
    fn thread_items_single_thread() {
        let rows = json!([row(
            7,
            json!({
                "canReplyAll": true, "canReplyList": true, "inInbox": true, "inSpam": false,
                "accountId": 2, "starred": false, "unread": true, "fromName": "Lina Haddad",
                "fromAddress": "lina@example.com", "canDelete": true, "inboxId": 1, "spamId": 2,
                "subject": "Flight"
            })
        )]);
        let items = parse(&thread_items(
            &rows.to_string(),
            false,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(
            ids(&items),
            vec![
                "reply",
                "replyAll",
                "replyList",
                "forward",
                "forwardAttached",
                "archive",
                "move",
                "star",
                "read",
                "openWindow",
                "fromSender",
                "savePdf",
                "select",
                "spam",
                "delete"
            ]
        );
        assert_eq!(entry(&items, "archive")["icon"], "archive");
        assert_eq!(entry(&items, "star")["icon"], "star");
        assert_eq!(entry(&items, "read")["icon"], "mark-read");
        assert_eq!(entry(&items, "delete")["danger"], true);
        assert_eq!(entry(&items, "select")["kbdKey"], "mail.select");
        assert_eq!(entry(&items, "fromSender")["labelArg"], "Lina");
    }

    #[test]
    fn thread_items_bulk_selection_and_reasons() {
        let rows = json!([
            row(
                1,
                json!({
                    "canReplyAll": true, "canReplyList": false, "inInbox": false, "inSpam": false,
                    "accountId": 2, "starred": true, "unread": false, "canArchive": false,
                    "archiveGone": true, "canDelete": true, "inboxId": -1, "spamId": 2,
                    "fromName": "A", "fromAddress": "a@example.com"
                })
            ),
            row(
                2,
                json!({
                    "canReplyAll": true, "canReplyList": false, "inInbox": false, "inSpam": false,
                    "accountId": 3, "starred": true, "unread": false, "canArchive": true,
                    "archiveGone": false, "canDelete": true, "inboxId": 1, "spamId": -1,
                    "fromName": "B", "fromAddress": "b@example.com"
                })
            )
        ]);
        let items = parse(&thread_items(
            &rows.to_string(),
            false,
            "[1,2]",
            false,
            false,
            true,
            false,
            false,
            false,
        ));
        let first = &items.as_array().unwrap()[0];
        assert_eq!(first["kind"], "heading");
        assert_eq!(first["titleKey"], "selectedCount");
        assert_eq!(first["count"], 2);
        assert_eq!(
            ids(&items),
            vec![
                "inbox",
                "move",
                "unstar",
                "unread",
                "selectUnread",
                "clear",
                "delete"
            ]
        );
        assert_eq!(entry(&items, "inbox")["reasonKey"], "noInbox");
        assert_eq!(entry(&items, "move")["reasonKey"], "moveCrossAccount");
        assert_eq!(entry(&items, "clear")["kbd"], "Esc");
        assert_eq!(entry(&items, "unstar")["icon"], "star-fill");
    }

    #[test]
    fn thread_items_spam_reasons() {
        let inbox_missing = json!([row(
            1,
            json!({
                "inInbox": true, "inSpam": true, "accountId": 1, "starred": false,
                "unread": false, "canDelete": true, "inboxId": -1, "spamId": 2,
                "fromAddress": ""
            })
        )]);
        let not_spam = parse(&thread_items(
            &inbox_missing.to_string(),
            true,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(entry(&not_spam, "notSpam")["reasonKey"], "noInbox");

        let spam_missing = json!([row(
            1,
            json!({
                "inInbox": true, "inSpam": false, "accountId": 1, "starred": false,
                "unread": false, "canDelete": true, "inboxId": 1, "spamId": -1,
                "fromAddress": ""
            })
        )]);
        let spam = parse(&thread_items(
            &spam_missing.to_string(),
            true,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(entry(&spam, "spam")["reasonKey"], "noSpam");
    }

    #[test]
    fn thread_items_windowed_drafts_and_missing_delete() {
        let rows = json!([row(
            1,
            json!({
                "canReplyAll": false, "canReplyList": false, "inInbox": true, "inSpam": false,
                "accountId": 2, "starred": false, "unread": false, "fromAddress": "",
                "canDelete": true, "inboxId": 1, "spamId": 2
            })
        )]);
        let windowed = parse(&thread_items(
            &rows.to_string(),
            true,
            "[]",
            true,
            false,
            false,
            false,
            false,
            false,
        ));
        assert!(!ids(&windowed).contains(&"openWindow".to_string()));
        assert!(!ids(&windowed).contains(&"select".to_string()));
        assert!(!ids(&windowed).contains(&"fromSender".to_string()));

        let drafts = parse(&thread_items(
            &rows.to_string(),
            true,
            "[]",
            false,
            true,
            false,
            false,
            false,
            false,
        ));
        assert!(ids(&drafts).contains(&"spam".to_string()));
        assert!(!ids(&drafts).contains(&"delete".to_string()));
        assert!(!ids(&drafts).contains(&"discardDraft".to_string()));

        let with_draft = parse(&thread_items(
            &rows.to_string(),
            true,
            "[]",
            false,
            true,
            false,
            true,
            false,
            false,
        ));
        assert!(ids(&with_draft).contains(&"discardDraft".to_string()));
        assert_eq!(entry(&with_draft, "discardDraft")["danger"], true);
    }

    #[test]
    fn page_items_follow_the_selection_and_link() {
        assert_eq!(parse(&page_items(false, true, true)), json!([]));
        let all = parse(&page_items(true, true, true));
        assert_eq!(ids(&all), vec!["copy", "copyLink", "selectAll"]);
        assert_eq!(entry(&all, "copy")["kbd"], "Ctrl C");
        assert_eq!(entry(&all, "selectAll")["kbd"], "Ctrl A");
        assert_eq!(all.as_array().unwrap().last().unwrap()["kind"], "separator");
        let link_only = parse(&page_items(true, false, true));
        assert_eq!(ids(&link_only), vec!["copyLink", "selectAll"]);
    }

    #[test]
    fn message_items_reflect_state_and_colors() {
        let message = json!({
            "id": 12, "can_reply_all": true, "can_reply_list": true,
            "sender": {"name": "Omar Farouk", "email": "omar@example.com"},
            "html": true, "plain": false, "message_id": "demo-12@example.com"
        });
        let items = parse(&message_items(
            &message.to_string(),
            true,
            false,
            true,
            false,
            true,
            true,
        ));
        assert_eq!(
            ids(&items),
            vec![
                "reply",
                "replyAll",
                "replyList",
                "forward",
                "forwardAttached",
                "unreadFrom",
                "fromSender",
                "details",
                "mailColors",
                "savePdf",
                "viewOriginal",
                "copyId"
            ]
        );
        assert_eq!(entry(&items, "forward")["reasonKey"], "forwardBlocked");
        assert_eq!(entry(&items, "details")["labelKey"], "detailsShow");
        assert_eq!(entry(&items, "mailColors")["labelKey"], "mailColorsShowAsSent");
        assert_eq!(entry(&items, "fromSender")["labelArg"], "Omar");

        let plain = json!({
            "id": 0, "can_reply_all": false, "can_reply_list": false,
            "sender": {"name": "You", "email": ""},
            "html": true, "plain": true, "message_id": ""
        });
        let items = parse(&message_items(
            &plain.to_string(),
            false,
            false,
            false,
            true,
            true,
            false,
        ));
        assert!(!ids(&items).contains(&"mailColors".to_string()));
        assert!(!ids(&items).contains(&"viewOriginal".to_string()));
        assert!(!ids(&items).contains(&"copyId".to_string()));
        assert!(!ids(&items).contains(&"fromSender".to_string()));
        assert_eq!(entry(&items, "details")["labelKey"], "detailsHide");
    }

    #[test]
    fn pdf_request_guard_and_once_filter() {
        assert_eq!(pdf_request(-1.0, -1.0, true, "", "", 13.0, false, "[]", "{}"), "");
        assert_eq!(
            pdf_request(4.0, 5.0, false, "", "", 13.0, false, "[]", "{}"),
            ""
        );
        let request = parse(&pdf_request(
            4.0,
            5.0,
            true,
            "themed",
            "Geist",
            13.0,
            true,
            r#"["a@example.com"]"#,
            r#"{"10":true,"2":true,"3":false}"#,
        ));
        assert_eq!(request["thread"], 4);
        assert_eq!(request["message"], 5);
        assert_eq!(request["look"], "themed");
        assert_eq!(request["font"], "Geist");
        assert_eq!(request["size"], 13);
        assert_eq!(request["blockRemote"], true);
        assert_eq!(request["allowed"], json!(["a@example.com"]));
        assert_eq!(request["once"], json!([2, 10]));
        assert_eq!(pdf_saved_kind(true, "file:///x.pdf"), "saved");
        assert_eq!(pdf_saved_kind(false, "notDownloaded"), "notDownloaded");
        assert_eq!(pdf_saved_kind(false, "other"), "error");
    }

    #[test]
    fn request_plan_selects_recipients_and_draft_delete() {
        let draft = parse(&request_plan(4.0, false, true, true, "delete", "[1,4]"));
        assert_eq!(draft["kind"], "discardDraft");
        let ignored = parse(&request_plan(-1.0, false, false, false, "", "[4]"));
        assert_eq!(ignored["kind"], "ignore");
        let bulk = parse(&request_plan(4.0, true, false, false, "", "[4,9]"));
        assert_eq!(bulk["kind"], "request");
        assert_eq!(bulk["ids"], json!([4, 9]));
        let selected = parse(&request_plan(4.0, false, false, false, "move", "[4,9]"));
        assert_eq!(selected["ids"], json!([4, 9]));
        let alone = parse(&request_plan(4.0, true, true, false, "", "[4,9]"));
        assert_eq!(alone["ids"], json!([4]));
        let single = parse(&request_plan(4.0, false, false, false, "", "[9]"));
        assert_eq!(single["ids"], json!([4]));
    }

    #[test]
    fn refresh_current_keeps_matching_row() {
        let keep = parse(&refresh_current_plan(r#"{"id":4,"inInbox":true}"#, 4.0));
        assert_eq!(keep["keep"], true);
        assert_eq!(keep["request"], true);
        assert_eq!(keep["thread"], 4);
        let clear = parse(&refresh_current_plan(r#"{"id":3}"#, 4.0));
        assert_eq!(clear["keep"], false);
        let none = parse(&refresh_current_plan("null", -1.0));
        assert_eq!(none["keep"], false);
        assert_eq!(none["request"], false);
    }

    fn thread_row(id: i64, inbox: bool, spam: bool) -> Value {
        row(
            id,
            json!({
                "canReplyAll": true, "canReplyList": false, "inInbox": inbox, "inSpam": spam,
                "accountId": 1, "starred": false, "unread": false, "fromName": "Lina Haddad",
                "fromAddress": "lina@example.com", "canDelete": true, "canArchive": true,
                "archiveGone": false, "inboxId": 10, "spamId": 20, "trashId": 30,
                "newest": 100 + id, "subject": "Subject", "folders": [
                    {"id": 10, "name": "Inbox", "role": "inbox", "current": inbox},
                    {"id": 40, "name": "Travel", "role": "", "current": false}
                ], "accountName": "Personal"
            }),
        )
    }

    #[test]
    fn thread_menu_ready_tracks_current_and_pending() {
        let row = json!({"canReplyAll": false, "canReplyList": false, "inInbox": true, "inSpam": false,
            "accountId": 1, "starred": false, "unread": false, "fromAddress": "",
            "canDelete": true, "inboxId": 1, "spamId": 2});
        let current = parse(&thread_menu_ready_plan(
            "null",
            4.0,
            &row.to_string(),
            4.0,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(current["currentUpdate"], true);
        assert_eq!(current["current"]["id"], 4);
        assert_eq!(current["pendingAction"], "keep");
        assert_eq!(current["requestKind"], "none");

        let pending = json!({
            "id": 4, "ids": [4, 5], "kind": "menu", "command": "", "above": false,
            "via": "context_menu", "alone": false, "data": {}
        });
        let first = parse(&thread_menu_ready_plan(
            &pending.to_string(),
            4.0,
            &row.to_string(),
            4.0,
            "[4,5]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(first["pendingAction"], "update");
        assert_eq!(first["pendingData"]["4"]["id"], 4);
        assert_eq!(first["requestKind"], "none");

        let pending_with_data = json!({
            "id": 4, "ids": [4, 5], "kind": "menu", "command": "", "above": false,
            "via": "context_menu", "alone": false,
            "data": first["pendingData"].clone()
        });
        let second = parse(&thread_menu_ready_plan(
            &pending_with_data.to_string(),
            5.0,
            &row.to_string(),
            4.0,
            "[4,5]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(second["pendingAction"], "clear");
        assert_eq!(second["requestKind"], "menu");
        assert_eq!(second["rows"].as_array().unwrap().len(), 2);
        assert_eq!(second["alone"], false);
        assert_eq!(second["rows"][0]["id"], 4);
        assert_eq!(second["rows"][1]["id"], 5);
    }

    #[test]
    fn thread_menu_ready_clears_on_null_and_builds_palette_and_commands() {
        let row = json!({"canReplyAll": true, "canReplyList": false, "inInbox": true, "inSpam": false,
            "accountId": 1, "starred": false, "unread": false, "fromAddress": "a@example.com",
            "fromName": "A", "canArchive": true, "archiveGone": false,
            "canDelete": true, "inboxId": 10, "spamId": 20, "folders": []});
        let pending = json!({
            "id": 4, "ids": [4], "kind": "palette", "command": "", "above": false,
            "via": "palette", "alone": true, "data": {}
        });
        let palette = parse(&thread_menu_ready_plan(
            &pending.to_string(),
            4.0,
            &row.to_string(),
            4.0,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(palette["requestKind"], "palette");
        assert_eq!(palette["pendingAction"], "clear");
        let listed = ids(&palette["paletteItems"]);
        assert!(listed.contains(&"reply".to_string()));
        assert!(listed.contains(&"archive".to_string()));
        assert!(!listed.contains(&"openWindow".to_string()));

        let command_pending = json!({
            "id": 4, "ids": [4], "kind": "action", "command": "archiveKey", "above": false,
            "via": "shortcut", "alone": true, "data": {}
        });
        let command = parse(&thread_menu_ready_plan(
            &command_pending.to_string(),
            4.0,
            &row.to_string(),
            4.0,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(command["requestKind"], "command");
        assert_eq!(command["match"]["id"], "archive");
        assert_eq!(command["refuse"], false);

        let no_nulls = parse(&thread_menu_ready_plan(
            &command_pending.to_string(),
            4.0,
            "null",
            4.0,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(no_nulls["pendingAction"], "clear");
        assert_eq!(no_nulls["requestKind"], "none");

        let non_member = parse(&thread_menu_ready_plan(
            &command_pending.to_string(),
            9.0,
            &row.to_string(),
            4.0,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(non_member["pendingAction"], "keep");
        assert_eq!(non_member["requestKind"], "none");
    }

    #[test]
    fn thread_menu_ready_refuses_a_disabled_command() {
        let row = json!({"canReplyAll": false, "canReplyList": false, "inInbox": false, "inSpam": false,
            "accountId": 1, "starred": false, "unread": false, "canDelete": true,
            "inboxId": -1, "spamId": 20, "folders": []});
        let pending = json!({
            "id": 4, "ids": [4], "kind": "action", "command": "archiveKey", "above": false,
            "via": "shortcut", "alone": true, "data": {}
        });
        let plan = parse(&thread_menu_ready_plan(
            &pending.to_string(),
            4.0,
            &row.to_string(),
            4.0,
            "[]",
            false,
            false,
            false,
            false,
            false,
            false,
        ));
        assert_eq!(plan["match"]["id"], "inbox");
        assert_eq!(plan["refuse"], true);
        assert_eq!(plan["match"]["reasonKey"], "noInbox");
    }

    #[test]
    fn source_folder_and_move_plan() {
        let row = thread_row(3, true, false);
        let row_text = row.to_string();
        assert_eq!(source_folder(&row_text, false, "Travel", "inbox"), 40.0);
        assert_eq!(source_folder(&row_text, false, "Missing", "inbox"), -1.0);
        assert_eq!(source_folder(&row_text, false, "", "inbox"), 10.0);
        assert_eq!(source_folder(&row_text, true, "Travel", "inbox"), 10.0);
        let archived = json!({"inInbox": false, "inboxId": 10, "folders": []}).to_string();
        assert_eq!(source_folder(&archived, false, "", "inbox"), -1.0);

        let moves = parse(&move_plan(&json!([row]).to_string(), 50.0, false, "", "inbox"));
        assert_eq!(
            moves,
            json!([{"thread": 3, "destination": 50, "source": 10}])
        );
    }

    #[test]
    fn checked_selection_and_target_rules() {
        let rows = json!([{"id": 4}, {"id": 9}]);
        assert!(on_checked(&rows.to_string(), "[4,9]", false));
        assert!(!on_checked(&rows.to_string(), "[4]", false));
        assert!(!on_checked(&rows.to_string(), "[4,9]", true));
        assert!(!on_checked(&rows.to_string(), "[]", false));
        assert!(on_checked("[]", "[4]", false));

        assert!(on_selection("[4]", false));
        assert!(!on_selection("[4]", true));
        assert!(!on_selection("[]", false));
        assert_eq!(target("[4,9]", false, 3.0), 9.0);
        assert_eq!(target("[4,9]", true, 3.0), 3.0);
        assert_eq!(target("[]", false, 3.0), 3.0);
    }

    fn run_input(action: &str, message: Option<Value>, targets: Value, selected: Value) -> Value {
        json!({
            "action": action,
            "via": "shortcut",
            "currentThread": 4,
            "messageThread": 4,
            "messageTarget": message,
            "targets": targets,
            "selected": selected,
            "alone": false,
            "inDrafts": false,
            "threadSubject": "Thread subject",
            "searching": false,
            "folder": "",
            "mailbox": "inbox"
        })
    }

    #[test]
    fn run_plan_message_and_thread_effects() {
        let rows = json!([thread_row(4, true, false)]);
        let message = json!({"id": 12, "senderEmail": "omar@example.com"});

        let stale = parse(&run_plan(&{
            let mut input = run_input("reply", Some(message.clone()), json!([]), json!([]));
            input["messageThread"] = json!(3);
            input.to_string()
        }));
        assert_eq!(stale["ignore"], true);
        assert_eq!(stale["readerUsed"], false);
        assert_eq!(stale["effect"]["kind"], "none");

        let reply = parse(&run_plan(
            &run_input("reply", Some(message.clone()), json!([]), json!([])).to_string(),
        ));
        assert_eq!(reply["ignore"], false);
        assert_eq!(reply["readerUsed"], true);
        assert_eq!(reply["effect"]["kind"], "compose");
        assert_eq!(reply["effect"]["action"], "reply");
        assert_eq!(reply["effect"]["message"], 12);

        let thread_reply = parse(&run_plan(
            &run_input("replyAll", None, rows.clone(), json!([])).to_string(),
        ));
        assert_eq!(thread_reply["readerUsed"], true);
        assert_eq!(thread_reply["effect"]["message"], 104);

        let other = json!([thread_row(9, true, false)]);
        let untouched = parse(&run_plan(
            &run_input("replyAll", None, other, json!([])).to_string(),
        ));
        assert_eq!(untouched["readerUsed"], false);

        let pdf = parse(&run_plan(
            &run_input("savePdf", Some(message.clone()), json!([]), json!([])).to_string(),
        ));
        assert_eq!(pdf["effect"]["kind"], "savePdf");
        assert_eq!(pdf["effect"]["thread"], 4);
        assert_eq!(pdf["effect"]["message"], 12);
        assert_eq!(pdf["effect"]["subject"], "Thread subject");

        let pdf_thread = parse(&run_plan(
            &run_input("savePdf", None, rows.clone(), json!([])).to_string(),
        ));
        assert_eq!(pdf_thread["effect"]["thread"], 4);
        assert_eq!(pdf_thread["effect"]["message"], -1);
        assert_eq!(pdf_thread["effect"]["subject"], "Subject");

        let sender = parse(&run_plan(
            &run_input("fromSender", Some(message), json!([]), json!([])).to_string(),
        ));
        assert_eq!(sender["effect"]["kind"], "searchSender");
        assert_eq!(sender["effect"]["address"], "omar@example.com");

        let copy = parse(&run_plan(
            &run_input("copyLink", None, json!([]), json!([])).to_string(),
        ));
        assert_eq!(copy["effect"]["kind"], "copyText");
        assert_eq!(copy["effect"]["source"], "link");

        let unread = parse(&run_plan(
            &run_input(
                "unreadFrom",
                Some(json!({"id": 12, "senderEmail": "omar@example.com"})),
                json!([]),
                json!([]),
            )
            .to_string(),
        ));
        assert_eq!(unread["effect"]["kind"], "unreadFrom");
        assert_eq!(unread["effect"]["thread"], 4);
        assert_eq!(unread["effect"]["message"], 12);

        let select = parse(&run_plan(
            &run_input("select", None, rows.clone(), json!([])).to_string(),
        ));
        assert_eq!(select["effect"]["kind"], "select");
        assert_eq!(select["effect"]["thread"], 4);

        let window = parse(&run_plan(
            &run_input("openWindow", None, rows.clone(), json!([])).to_string(),
        ));
        assert_eq!(window["effect"]["kind"], "openWindow");
        assert_eq!(window["effect"]["thread"], 4);
    }

    #[test]
    fn run_plan_move_picker_removal_and_batch_steps() {
        let inbox = json!([thread_row(4, true, false)]);
        let picker = parse(&run_plan(
            &run_input("move", None, inbox.clone(), json!([4])).to_string(),
        ));
        assert_eq!(picker["effect"]["kind"], "movePicker");
        assert_eq!(picker["effect"]["bulk"], true);

        let single_picker = parse(&run_plan(
            &run_input("move", None, inbox.clone(), json!([])).to_string(),
        ));
        assert_eq!(single_picker["effect"]["bulk"], false);

        let together = parse(&run_plan(
            &run_input("archive", None, inbox.clone(), json!([4])).to_string(),
        ));
        assert_eq!(together["effect"]["kind"], "removeTogether");
        assert_eq!(together["effect"]["action"], "archive");

        let archive = parse(&run_plan(
            &run_input("archive", None, inbox.clone(), json!([])).to_string(),
        ));
        assert_eq!(archive["effect"]["kind"], "batch");
        assert_eq!(archive["effect"]["steps"][0]["kind"], "archive");
        assert_eq!(archive["effect"]["steps"][0]["thread"], 4);
        assert_eq!(archive["effect"]["undo"], "unarchive");
        assert_eq!(archive["effect"]["moved"], true);
        assert_eq!(archive["effect"]["ids"], json!([4]));

        let delete = parse(&run_plan(
            &run_input("delete", None, inbox.clone(), json!([])).to_string(),
        ));
        assert_eq!(delete["effect"]["steps"][0]["kind"], "trash");
        assert_eq!(delete["effect"]["undo"], "undoTrash");

        let spam = parse(&run_plan(
            &run_input("spam", None, inbox.clone(), json!([])).to_string(),
        ));
        assert_eq!(
            spam["effect"]["steps"][0],
            json!({"kind": "move", "thread": 4, "destination": 20, "source": 10})
        );
        assert_eq!(spam["effect"]["moved"], true);

        let not_spam_row = json!([thread_row(4, true, true)]);
        let not_spam = parse(&run_plan(
            &run_input("notSpam", None, not_spam_row, json!([])).to_string(),
        ));
        assert_eq!(
            not_spam["effect"]["steps"][0],
            json!({"kind": "move", "thread": 4, "destination": 10, "source": 20})
        );

        let star = parse(&run_plan(
            &run_input("unstar", None, inbox.clone(), json!([])).to_string(),
        ));
        assert_eq!(
            star["effect"]["steps"][0],
            json!({"kind": "star", "thread": 4, "starred": false})
        );
        assert_eq!(star["effect"]["undo"], "");
        assert_eq!(star["effect"]["moved"], false);

        let read = parse(&run_plan(
            &run_input("unread", None, inbox.clone(), json!([])).to_string(),
        ));
        assert_eq!(
            read["effect"]["steps"][0],
            json!({"kind": "read", "thread": 4, "unread": true})
        );
    }

    #[test]
    fn picker_groups_filters_sorts_and_marks_current() {
        let rows = json!([row(
            4,
            json!({
                "accountName": "Personal",
                "folders": [
                    {"id": 1, "name": "Sent", "role": "sent", "current": false},
                    {"id": 2, "name": "Legal", "role": "", "current": true},
                    {"id": 3, "name": "Archive", "role": "", "current": false},
                    {"id": 4, "name": "Spam", "role": "spam", "current": false},
                    {"id": 5, "name": "Trash", "role": "trash", "current": false},
                    {"id": 6, "name": "Inbox", "role": "inbox", "current": true}
                ]
            })
        )]);
        let all = parse(&picker_groups(&rows.to_string(), ""));
        assert_eq!(all[0]["titleKind"], "account");
        assert_eq!(all[0]["title"], "Personal");
        let labels: Vec<&str> = all[0]["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels, vec!["Archive", "Inbox", "Legal", "Sent"]);
        assert_eq!(all[0]["items"][1]["current"], true);
        assert_eq!(all[0]["items"][1]["icon"], "folder");
        assert_eq!(all[1]["titleKind"], "spamTrash");
        assert_eq!(all[1]["items"][0]["label"], "Spam");
        assert_eq!(all[1]["items"][0]["icon"], "spam");
        assert_eq!(all[1]["items"][1]["label"], "Trash");

        let filtered = parse(&picker_groups(&rows.to_string(), " LE "));
        assert_eq!(filtered.as_array().unwrap().len(), 1);
        assert_eq!(filtered[0]["items"][0]["label"], "Legal");
        assert_eq!(parse(&picker_groups("[]", "")), json!([]));
        assert_eq!(parse(&picker_groups(&rows.to_string(), "none")), json!([]));
    }
}
