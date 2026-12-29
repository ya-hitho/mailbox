//! Toolkit-free state and rules for `MessageStack.qml`: stack order, outgoing cards, lookup and
//! reply/scroll decisions, body request and retry state, page pool planning, fold rules and
//! per-message display decisions.
//!
//! QML keeps the item tree, animations, timers, focus calls, geometry mapping, QML object
//! identity, localized strings and imperative QML object mutations. Inputs and results cross the
//! bridge as JSON descriptors; functions here never know about Qt types or items.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

/// A message card keeps its page after closing; only the last three keep it.
pub const KEPT_BODY_COUNT: usize = 3;
/// The stack's page shelf keeps this many pages of the thread left.
pub const KEPT_PAGES: usize = 1;
/// The pass of cards made in the first frame of a new thread.
pub const FIRST_FRAME_CARDS: usize = 12;
/// A prepared body is released after this long without a click (ms).
pub const PREPARED_LIFE_MS: i64 = 30_000;
/// A card keeps its page this long after it leaves the visible region (ms).
pub const FAR_LIFE_MS: i64 = 10_000;
/// The most message IDs one expanded-body request asks for.
pub const EXPANDED_REQUEST_LIMIT: usize = 4;
/// The reader zoom steps.
pub const ZOOM_STEPS: [f64; 7] = [0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
/// The reader fold step: `ThreadFold` shows ten at a time when the fold is partial.
pub const FOLD_STEP: usize = 10;
/// A thread of this many read messages or fewer shows one step (all of them).
pub const FOLD_ALL_LIMIT: usize = 12;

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

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

fn field_bool(value: &Value, key: &str) -> bool {
    js_truthy(field(value, key))
}

fn field_strict_bool(value: &Value, key: &str) -> Option<bool> {
    field(value, key).and_then(Value::as_bool)
}

fn field_str<'a>(value: &'a Value, key: &str) -> &'a str {
    field(value, key).and_then(Value::as_str).unwrap_or("")
}

fn value_to_i64(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    value.as_i64().or_else(|| {
        value
            .as_f64()
            .filter(|n| n.is_finite())
            .map(|n| n.trunc() as i64)
    })
}

fn field_i64(value: &Value, key: &str, default: i64) -> i64 {
    value_to_i64(field(value, key)).unwrap_or(default)
}

fn value_to_f64(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    value_to_f64(field(value, key)).unwrap_or(default)
}

fn num_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(number) = trimmed.parse::<i64>() {
        return Some(number.to_string());
    }
    let number = trimmed.parse::<f64>().ok()?;
    if !number.is_finite() {
        return None;
    }
    Some(js_number(number))
}

fn value_key(value: &Value) -> String {
    if let Some(number) = value_to_i64(Some(value)) {
        number.to_string()
    } else if let Some(number) = value_to_f64(Some(value)) {
        js_number(number)
    } else if let Some(text) = value.as_str() {
        num_text(text).unwrap_or_else(|| text.to_owned())
    } else {
        serde_json::to_string(value).unwrap_or_default()
    }
}

fn js_number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

fn parse_array(text: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}

fn parse_object(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn map_string(map: &Map<String, Value>) -> Value {
    Value::Object(map.clone())
}

fn array_of_i64(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(|item| value_to_i64(Some(item))).collect())
        .unwrap_or_default()
}

fn array_of_strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn dates_date(dates: &Value, id: i64) -> f64 {
    if let Some(items) = dates.as_array() {
        for item in items {
            if field_i64(item, "id", i64::MIN) == id {
                return field_f64(item, "date", 0.0);
            }
        }
        0.0
    } else {
        field_f64(dates, &id.to_string(), 0.0)
    }
}

// ---------------------------------------------------------------------------------------------
// Outgoing cards and stack order
// ---------------------------------------------------------------------------------------------

/// The index of the outgoing card for `outbox`, or -1.
pub fn outgoing_card_index(outboxes: &[Value], outbox: i64) -> i64 {
    outboxes
        .iter()
        .position(|value| value_to_i64(Some(value)) == Some(outbox))
        .map_or(-1, |index| index as i64)
}

/// The index of the outgoing card that stands for message `id` (pending or copy), or -1.
pub fn outgoing_of_index(cards: &[Value], id: i64) -> i64 {
    if id == -1 {
        return -1;
    }
    cards
        .iter()
        .position(|card| {
            field_i64(card, "messageId", i64::MIN) == id
                || field_i64(card, "target", i64::MIN) == id
        })
        .map_or(-1, |index| index as i64)
}

/// Which field of an outgoing card holds the message view for `id`.
pub fn outgoing_message_field(id: i64, card_message_id: i64, has_copy: bool) -> &'static str {
    if id == card_message_id {
        "view"
    } else if has_copy {
        "copy"
    } else {
        "view"
    }
}

/// Addresses whose messages carry more than one display name in the thread.
pub fn relays(messages: &[Value]) -> Vec<String> {
    let mut order: Vec<String> = Vec::new();
    let mut names: HashMap<String, HashSet<String>> = HashMap::new();
    for message in messages {
        let email = field(message, "email")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                field(message, "sender")
                    .and_then(|sender| field(sender, "email"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let from = field(message, "from").cloned().unwrap_or(Value::Null);
        let from_key = serde_json::to_string(&from).unwrap_or_else(|_| "null".into());
        if !names.contains_key(&email) {
            order.push(email.clone());
        }
        names.entry(email).or_default().insert(from_key);
    }
    order
        .into_iter()
        .filter(|email| !email.is_empty() && names.get(email).is_some_and(|set| set.len() > 1))
        .collect()
}

/// The sender photo email: blank for a shared/relayed address.
pub fn photo_email(email: &str, is_relay: bool) -> String {
    if is_relay {
        String::new()
    } else {
        email.to_owned()
    }
}

/// The stack with outgoing cards placed after the messages older than each send.
pub fn with_outgoing(stacked: &[Value], outgoing: &[Value], dates: &Value) -> Vec<Value> {
    let mut result = stacked.to_vec();
    let mut sorted = outgoing.to_vec();
    sorted.sort_by(|a, b| {
        let a_at = field_f64(a, "at", 0.0);
        let b_at = field_f64(b, "at", 0.0);
        a_at.partial_cmp(&b_at).unwrap_or(std::cmp::Ordering::Equal)
    });
    for item in &sorted {
        let at = field_f64(item, "at", 0.0);
        let mut position = result.len();
        while position > 0 {
            let previous = &result[position - 1];
            if field_str(previous, "kind") == "message" {
                let id = field_i64(previous, "messageId", i64::MIN);
                if dates_date(dates, id) * 1000.0 > at {
                    position -= 1;
                    continue;
                }
            }
            break;
        }
        let mut outgoing_item = Map::new();
        outgoing_item.insert("kind".into(), Value::String("outgoing".into()));
        outgoing_item.insert(
            "key".into(),
            field(item, "key").cloned().unwrap_or(Value::String(String::new())),
        );
        outgoing_item.insert(
            "messageId".into(),
            field(item, "messageId").cloned().unwrap_or(Value::Null),
        );
        outgoing_item.insert("foldIds".into(), Value::String(String::new()));
        result.insert(position, Value::Object(outgoing_item));
    }
    result
}

/// The stack items from messages, history plan and outgoing cards. `None` while the plan and
/// messages do not match yet.
pub fn stack_items(
    messages: &[Value],
    has_history: bool,
    plan_items: Option<&[Value]>,
    outgoing: &[Value],
    dates: &Value,
) -> Option<Vec<Value>> {
    if messages.is_empty() {
        return Some(Vec::new());
    }
    let message_item = |id: &Value| -> Value {
        json!({
            "kind": "message",
            "key": format!("m{}", value_key(id)),
            "messageId": id.clone(),
            "foldIds": "",
        })
    };
    if !has_history {
        let items: Vec<Value> = messages
            .iter()
            .map(|message| message_item(field(message, "id").unwrap_or(&Value::Null)))
            .collect();
        return Some(with_outgoing(&items, outgoing, dates));
    }
    let Some(plan_items) = plan_items else {
        return None;
    };
    let mut planned = HashSet::new();
    let mut items = Vec::new();
    for item in plan_items {
        if field_str(item, "kind") != "fold" {
            let id = field(item, "id").cloned().unwrap_or(Value::Null);
            planned.insert(value_key(&id));
            items.push(message_item(&id));
        } else {
            let ids = field(item, "ids")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for id in &ids {
                planned.insert(value_key(id));
            }
            let first = ids.first().map(value_key).unwrap_or_default();
            let last = ids.last().map(value_key).unwrap_or_default();
            let fold_ids = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into());
            items.push(json!({
                "kind": "fold",
                "key": format!("f{}-{}-{}", first, ids.len(), last),
                "messageId": -1,
                "foldIds": fold_ids,
            }));
        }
    }
    if planned.len() != messages.len()
        || messages
            .iter()
            .any(|message| !planned.contains(&value_key(field(message, "id").unwrap_or(&Value::Null))))
    {
        return None;
    }
    Some(with_outgoing(&items, outgoing, dates))
}

/// The card list operations for a rebuild, or the clear plan for a new thread.
pub fn rebuild_ops(card_keys: &[String], items: &[Value], first_frame_cards: usize) -> Value {
    let mut index: HashMap<String, usize> = HashMap::new();
    for (position, item) in items.iter().enumerate() {
        index.insert(field_str(item, "key").to_owned(), position);
    }
    if !card_keys.iter().any(|key| index.contains_key(key)) {
        let first_card = items.len().saturating_sub(first_frame_cards);
        let inserts: Vec<Value> = (first_card..items.len())
            .map(|item_index| json!({"at": item_index - first_card, "item": item_index}))
            .collect();
        return json!({
            "mode": "clear",
            "firstCard": first_card,
            "inserts": inserts,
        });
    }
    let mut remaining: Vec<String> = card_keys.to_vec();
    let mut removed = Vec::new();
    for position in (0..card_keys.len()).rev() {
        if !index.contains_key(&card_keys[position]) {
            removed.push(position);
            remaining.remove(position);
        }
    }
    let first_card = remaining
        .first()
        .and_then(|key| index.get(key).copied())
        .unwrap_or(0);
    let mut inserts: Vec<Value> = Vec::new();
    let mut current = remaining;
    for item_index in first_card..items.len() {
        let at = item_index - first_card;
        let key = field_str(&items[item_index], "key").to_owned();
        if at >= current.len() || current[at] != key {
            inserts.push(json!({"at": at, "item": item_index}));
            current.insert(at, key);
        }
    }
    json!({
        "mode": "update",
        "removed": removed,
        "firstCard": first_card,
        "inserts": inserts,
    })
}

/// The older cards a frame adds above the first card.
pub fn older_cards_plan(first_card: usize) -> Value {
    let from = first_card.saturating_sub(2);
    let indices: Vec<usize> = (from..first_card).rev().collect();
    json!({
        "from": from,
        "indices": indices,
        "running": from > 0,
    })
}

/// The newest item that is not an outgoing card, by index in the card list.
pub fn newest_message_index(kinds: &[&str]) -> i64 {
    for (index, kind) in kinds.iter().enumerate().rev() {
        if *kind != "outgoing" {
            return index as i64;
        }
    }
    -1
}

// ---------------------------------------------------------------------------------------------
// Focus, key targets, details
// ---------------------------------------------------------------------------------------------

/// The message ID of the focused card or outgoing card in `focus` (the active focus chain).
fn focus_match(focus: &[Value]) -> Option<i64> {
    for item in focus {
        if field_strict_bool(item, "messageStackCard") == Some(true) {
            return Some(field_i64(item, "messageId", -1));
        }
        if field_strict_bool(item, "outgoingCard") == Some(true) {
            return Some(field_i64(item, "target", -1));
        }
    }
    None
}

/// The message R, Shift R and F answer: focused card, else newest message/outgoing card.
pub fn key_target(
    focus: &[Value],
    last_message_id: i64,
    newest_item: Option<&Value>,
    cards: &[Value],
) -> i64 {
    if let Some(id) = focus_match(focus) {
        return id;
    }
    if let Some(newest) = newest_item {
        if field_str(newest, "kind") == "outgoing" {
            let message_id = field_i64(newest, "messageId", -1);
            if message_id != -1 {
                let index = outgoing_of_index(cards, message_id);
                if index >= 0 {
                    let card = &cards[index as usize];
                    if let Some(target) = value_to_i64(field(card, "target")) {
                        return target;
                    }
                }
            }
            return message_id;
        }
    }
    last_message_id
}

/// The focused message, else the newest open message in the thread, else -1.
pub fn context_id(focus: &[Value], message_ids: &[i64], open_messages: &Value) -> i64 {
    if let Some(id) = focus_match(focus) {
        return id;
    }
    for id in message_ids.iter().rev() {
        if js_truthy(field(open_messages, &id.to_string())) {
            return *id;
        }
    }
    -1
}

/// Whether message `id`'s details panel is shown.
pub fn details_visible(
    id: i64,
    expanded_details: &Value,
    has_by_id: bool,
    outgoing_shown: bool,
) -> bool {
    if field_strict_bool(expanded_details, &id.to_string()) == Some(true) {
        return true;
    }
    !has_by_id && outgoing_shown
}

/// The `toggleDetails` decision: an outgoing card toggles itself, a missing message does nothing,
/// otherwise the message opens if needed and its details flip.
pub fn toggle_details_plan(has_by_id: bool, has_outgoing: bool, open: bool, visible: bool) -> Value {
    if !has_by_id && has_outgoing {
        return json!({"kind": "outgoing"});
    }
    if !has_by_id {
        return json!({"kind": "none"});
    }
    json!({
        "kind": "toggle",
        "expand": !open,
        "value": !visible,
    })
}

// ---------------------------------------------------------------------------------------------
// Reply, caret and forwarding decisions
// ---------------------------------------------------------------------------------------------

/// Whether Forward is blocked offline while the body still loads.
pub fn forward_blocked(offline: bool, loading: bool) -> bool {
    offline && loading
}

/// The Flickable `contentY` after revealing the reply caret, or `None` when no move is needed.
#[allow(clippy::too_many_arguments)]
pub fn caret_scroll(
    active_focus: bool,
    reveal_running: bool,
    follow_running: bool,
    line_y: f64,
    line_height: f64,
    content_y: f64,
    viewport_height: f64,
    origin_y: f64,
    foot_height: f64,
) -> Option<f64> {
    if !active_focus || reveal_running || follow_running {
        return None;
    }
    let over = line_y - 12.0 - content_y;
    let under = line_y + line_height + 12.0 - (content_y + viewport_height - foot_height);
    if under > 0.0 {
        Some(content_y + under.min(over))
    } else if over < 0.0 {
        Some(origin_y.max(content_y + over))
    } else {
        None
    }
}

/// The contentY that shows the whole reply box (revealReply), or -1 when the box shows.
pub fn reply_reveal_target(input: &Value) -> f64 {
    if field_strict_bool(input, "hasCard") == Some(false) {
        return -1.0;
    }
    let top = field_f64(input, "top", f64::NAN);
    if !top.is_finite() {
        return -1.0;
    }
    let final_height = field_f64(input, "finalHeight", 0.0);
    let reply_target = field_f64(input, "replyTarget", 0.0);
    let view_top = field_f64(input, "viewTop", 0.0);
    let view_height = field_f64(input, "viewHeight", 0.0);
    let origin_y = field_f64(input, "originY", 0.0);
    let bottom = top + final_height;
    let box_top = bottom - reply_target;
    if box_top >= view_top && bottom <= view_top + view_height {
        return -1.0;
    }
    let mut target = origin_y.max((bottom - view_height).min(box_top - 64.0));
    if field_bool(input, "foldVisible") {
        let fold_bottom = field_f64(input, "foldBottom", 0.0);
        let covered = field_f64(input, "footHeight", 0.0);
        if fold_bottom + covered > target + view_height {
            target = (bottom - view_height).min(fold_bottom + covered - view_height);
        }
    }
    target
}

/// How `revealReply` moves the page: none, instant or animated.
pub fn reveal_mode(target: f64, instant_motion: bool, motion_scale: f64) -> &'static str {
    if target < 0.0 {
        "none"
    } else if instant_motion || motion_scale == 0.0 {
        "instant"
    } else {
        "animate"
    }
}

/// Reply on a collapsed message expands it first.
pub fn should_expand_reply(reply_message: i64, has_outgoing: bool, open: bool) -> bool {
    if reply_message < 0 || has_outgoing {
        return false;
    }
    !open
}

// ---------------------------------------------------------------------------------------------
// Display decisions
// ---------------------------------------------------------------------------------------------

/// A card's body state: downloading, offline, failed/busy/deleted kind, or empty.
pub fn body_state(loading: bool, offline: bool, failed_kind: &str) -> String {
    if !loading {
        return String::new();
    }
    if offline {
        return "offline".into();
    }
    if !failed_kind.is_empty() {
        return failed_kind.to_owned();
    }
    "downloading".into()
}

/// Whether remote content of a message may load.
pub fn images_allowed(
    block_remote: bool,
    load_once: bool,
    images_from_sender: &str,
    images_from: &[String],
) -> bool {
    !block_remote
        || load_once
        || images_from.iter().any(|allowed| allowed == images_from_sender)
}

/// Whether the blocked-images banner shows for a message.
pub fn images_blocked(has_message: bool, html: bool, remote_content: bool, images: bool) -> bool {
    has_message && html && remote_content && !images
}

/// The nearest zoom step to `zoom`, by ratio.
pub fn nearest_zoom(zoom: f64) -> f64 {
    let mut best = ZOOM_STEPS[0];
    for step in ZOOM_STEPS.iter().skip(1) {
        if (step / zoom).ln().abs() < (best / zoom).ln().abs() {
            best = *step;
        }
    }
    best
}

/// The zoom step `steps` away from the nearest current step, clamped to the list.
pub fn step_zoom(text_zoom: f64, steps: i32) -> f64 {
    let nearest = nearest_zoom(text_zoom);
    let at = ZOOM_STEPS
        .iter()
        .position(|step| *step == nearest)
        .map_or(0, |index| index as i32);
    let next = (at + steps).clamp(0, ZOOM_STEPS.len() as i32 - 1) as usize;
    ZOOM_STEPS[next]
}

/// Whether message `id` is themed as sent; an override wins over `match_html`.
pub fn themed_for(id: i64, overrides: &Value, match_html: bool) -> bool {
    match field(overrides, &id.to_string()) {
        None | Some(Value::Null) => match_html,
        Some(value) => value.as_bool().unwrap_or_else(|| js_truthy(Some(value))),
    }
}

/// The override map after toggling message `id`'s mail colors.
pub fn toggle_mail_colors(overrides: &Value, id: i64, match_html: bool) -> Value {
    let mut map = parse_object(overrides);
    let next = !themed_for(id, overrides, match_html);
    map.insert(id.to_string(), Value::Bool(next));
    map_string(&map)
}

/// The link route: `mailto`, `open` for http/https, or empty to ignore.
pub fn link_route(url: &str) -> &'static str {
    let scheme = url.split(':').next().unwrap_or("").to_lowercase();
    match scheme.as_str() {
        "mailto" => "mailto",
        "http" | "https" => "open",
        _ => "",
    }
}

/// The new images allow list after "Always from", or `None` when nothing changes.
pub fn allow_images_from(images_from: &[String], who: &str) -> Option<Vec<String>> {
    if who.is_empty() || images_from.iter().any(|entry| entry == who) {
        return None;
    }
    let mut next = images_from.to_vec();
    next.push(who.to_owned());
    Some(next)
}

/// The people row of details: how many addresses show, how many remain and the copy string.
pub fn people_row(addresses: &[Value], expanded: bool) -> Value {
    let shown = if expanded {
        addresses.len()
    } else {
        addresses.len().min(3)
    };
    let full = addresses
        .iter()
        .map(|address| field_str(address, "email"))
        .collect::<Vec<_>>()
        .join(", ");
    json!({
        "shown": shown,
        "more": addresses.len() - shown,
        "copy": true,
        "full": full,
    })
}

/// The account line of details: account name and folders joined with a middle dot.
pub fn account_line(account_name: &str, folders: &[Value]) -> String {
    let folder_list = folders
        .iter()
        .map(|folder| folder.as_str().unwrap_or("").to_owned())
        .collect::<Vec<_>>()
        .join(", ");
    let mut parts = Vec::new();
    if !account_name.is_empty() {
        parts.push(account_name.to_owned());
    }
    if !folder_list.is_empty() {
        parts.push(folder_list);
    }
    parts.join(" · ")
}

// ---------------------------------------------------------------------------------------------
// Kept and prepared bodies, preparation decisions
// ---------------------------------------------------------------------------------------------

/// `bodyClosed`: update kept bodies and drop a prepared body when its card opens.
pub fn kept_body_closed(
    kept: &[i64],
    id: i64,
    closed: bool,
    prepared: &[i64],
    kept_count: usize,
) -> (Vec<i64>, Vec<i64>) {
    let mut rest: Vec<i64> = kept.iter().copied().filter(|entry| *entry != id).collect();
    if closed {
        rest.push(id);
        if rest.len() > kept_count {
            rest = rest[rest.len() - kept_count..].to_vec();
        }
    }
    let prepared_next = if closed {
        prepared.to_vec()
    } else {
        prepared
            .iter()
            .copied()
            .filter(|entry| *entry != id)
            .collect()
    };
    (rest, prepared_next)
}

/// `onPreparedPagesChanged`: trim the prepared list to the enabled count.
pub fn trim_prepared(prepared: &[i64], prepared_pages: i64) -> Vec<i64> {
    if prepared_pages <= 0 {
        return Vec::new();
    }
    let count = prepared_pages as usize;
    if prepared.len() > count {
        prepared[prepared.len() - count..].to_vec()
    } else {
        prepared.to_vec()
    }
}

/// `prepareBody`: the new prepared list, or `None` when the card does not prepare now.
#[allow(clippy::too_many_arguments)]
pub fn prepare_body_plan(
    cards: &[Value],
    prepared: &[i64],
    id: i64,
    prepared_pages: i64,
    open: bool,
    kept_bodies: &[i64],
    moving: bool,
) -> Option<Vec<i64>> {
    if prepared_pages <= 0
        || open
        || kept_bodies.contains(&id)
        || moving
        || !cards.iter().any(|card| {
            field_i64(card, "id", i64::MIN) == id
                && field_bool(card, "kept")
                && !field_bool(card, "unfoldedRow")
        })
    {
        return None;
    }
    let mut next: Vec<i64> = prepared.iter().copied().filter(|entry| *entry != id).collect();
    next.push(id);
    let count = prepared_pages as usize;
    if next.len() > count {
        next = next[next.len() - count..].to_vec();
    }
    Some(next)
}

/// `prepareLikely`: newest unread message that is still collapsed, or -1.
pub fn prepare_likely_id(message_ids: &[i64], plan_unread: &[i64], open_messages: &Value) -> i64 {
    let unread: HashSet<i64> = plan_unread.iter().copied().collect();
    for id in message_ids.iter().rev() {
        if unread.contains(id) && field_strict_bool(open_messages, &id.to_string()) != Some(true) {
            return *id;
        }
    }
    -1
}

// ---------------------------------------------------------------------------------------------
// Page pool, preparation and pending pages
// ---------------------------------------------------------------------------------------------

/// `takePage`: where the page for `message` and `document` comes from.
pub fn take_page_plan(
    message: i64,
    document: &str,
    has_pending: bool,
    pending_html: &str,
    shelf: &[Value],
) -> Value {
    if message < -1 {
        if has_pending && pending_html == document {
            return json!({"source": "pending"});
        }
        return json!({"source": "none"});
    }
    for (index, entry) in shelf.iter().enumerate() {
        if field_i64(entry, "message", i64::MIN) == message
            && field_str(entry, "html") == document
            && !field_bool(entry, "failed")
        {
            return json!({"source": "shelf", "index": index});
        }
    }
    json!({"source": "none"})
}

/// `givePage`: remove existing pages for the message and quota removals; keep the new page?
pub fn give_page_plan(
    message: i64,
    failed: bool,
    prepared: bool,
    prepared_pages: i64,
    kept_pages: i64,
    pinned_message: i64,
    existing: &[Value],
) -> Value {
    if prepared_pages <= 0 || failed {
        return json!({"keepNew": false, "destroy": []});
    }
    let mut destroy: Vec<usize> = Vec::new();
    // (original index, message, prepared); the new page has None as its original index.
    let mut entries: Vec<(Option<usize>, i64, bool)> = Vec::new();
    for (index, entry) in existing.iter().enumerate() {
        let entry_message = field_i64(entry, "message", i64::MIN);
        let is_prepared = field_bool(entry, "prepared");
        if entry_message == message {
            destroy.push(index);
        } else {
            entries.push((Some(index), entry_message, is_prepared));
        }
    }
    entries.push((None, message, prepared));
    let mut keep_new = true;
    for (kind, most) in [(true, prepared_pages), (false, kept_pages)] {
        let positions: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, (_, entry_message, is_prepared))| {
                *is_prepared == kind && *entry_message != pinned_message
            })
            .map(|(position, _)| position)
            .collect();
        let extra_count = (positions.len() as i64 - most).max(0) as usize;
        let extra: HashSet<usize> = positions.into_iter().take(extra_count).collect();
        if extra.is_empty() {
            continue;
        }
        for position in &extra {
            match entries[*position].0 {
                Some(original) => destroy.push(original),
                None => keep_new = false,
            }
        }
        entries = entries
            .into_iter()
            .enumerate()
            .filter(|(position, _)| !extra.contains(position))
            .map(|(_, entry)| entry)
            .collect();
    }
    destroy.sort_unstable();
    destroy.dedup();
    json!({"keepNew": keep_new, "destroy": destroy})
}

/// `prepareThread`: the request for the newest page of a neighbor, or `None` to skip it.
#[allow(clippy::too_many_arguments)]
pub fn prepare_thread_plan(
    newest_json: &str,
    prepared_pages: i64,
    page_width: f64,
    inset: f64,
    block_remote: bool,
    look: &str,
    overrides: &Value,
    match_html: bool,
) -> Option<Value> {
    if prepared_pages <= 0 || page_width <= 0.0 || newest_json.is_empty() {
        return None;
    }
    let newest: Value = serde_json::from_str(newest_json).ok()?;
    if !newest.is_object() {
        return None;
    }
    let message = field_i64(&newest, "message", i64::MIN);
    if message == i64::MIN {
        return None;
    }
    let plain = field_bool(&newest, "plain");
    if plain && inset == 0.0 {
        return None;
    }
    let request_look = if plain {
        format!("{};--hb-bleed:{}px", look, js_number(inset))
    } else {
        look.to_owned()
    };
    Some(json!({
        "message": message,
        "plain": plain,
        "images": !block_remote,
        "look": request_look,
        "themed": themed_for(message, overrides, match_html),
    }))
}

/// `preparePending`: the request for the page of your own message on its way, or `None`.
#[allow(clippy::too_many_arguments)]
pub fn prepare_pending_plan(
    view: &Value,
    has_reader: bool,
    pending_ids: &[i64],
    block_remote: bool,
    images_from: &[String],
    inset: f64,
    look: &str,
    overrides: &Value,
    match_html: bool,
    page_width: f64,
    stack_width: f64,
) -> Option<Value> {
    let message = field_i64(view, "id", i64::MIN);
    if message == i64::MIN {
        return None;
    }
    let width = if page_width > 0.0 {
        page_width
    } else {
        stack_width - 2.0 * inset
    };
    if !has_reader || message > -2 || pending_ids.contains(&message) || inset == 0.0 || width <= 0.0 {
        return None;
    }
    let plain = field_bool(view, "plain");
    let sender = field_str(view, "images_from");
    let images = !block_remote || images_from.iter().any(|entry| entry == sender);
    let request_look = if plain {
        format!("{};--hb-bleed:{}px", look, js_number(inset))
    } else {
        look.to_owned()
    };
    Some(json!({
        "message": message,
        "images": images,
        "look": request_look,
        "themed": themed_for(message, overrides, match_html),
        "width": width + if plain { inset } else { 0.0 },
    }))
}

/// Whether an `htmlReady` answer matches a request and has a document.
pub fn request_matches(
    request: &Value,
    images: bool,
    look: &str,
    themed: bool,
    document: &str,
) -> bool {
    if document.is_empty() {
        return false;
    }
    field_strict_bool(request, "images") == Some(images)
        && field_str(request, "look") == look
        && field_strict_bool(request, "themed") == Some(themed)
}

/// `shelve`: width and page-height key for the shelf page, or `None` when blocked.
#[allow(clippy::too_many_arguments)]
pub fn shelve_plan(
    request: &Value,
    document: &str,
    page_width: f64,
    inset: f64,
    shelf: &[Value],
    live_ids: &[i64],
) -> Option<Value> {
    let message = field_i64(request, "message", i64::MIN);
    if message == i64::MIN {
        return None;
    }
    if shelf.iter().any(|entry| {
        field_i64(entry, "message", i64::MIN) == message && field_str(entry, "html") == document
    }) || live_ids.contains(&message)
    {
        return None;
    }
    let width = page_width + if field_bool(request, "plain") { inset } else { 0.0 };
    let height_key = format!(
        "{}/{}{}",
        message,
        js_number(page_width.round()),
        if field_bool(request, "images") {
            "/images"
        } else {
            ""
        }
    );
    Some(json!({
        "width": width,
        "heightKey": height_key,
    }))
}

/// Whether a pending page may wait on the shelf.
pub fn keep_pending_allowed(page_failed: bool, record_exists: bool) -> bool {
    !page_failed && record_exists
}

/// Whether an outbox preview request prepares a pending page.
pub fn preview_eligible(has_record: bool, mode: &str, is_reply: bool, answer_view: bool) -> bool {
    has_record && mode == "now" && is_reply && answer_view
}

/// The newest message in a `newestPage` JSON answer, or -1.
pub fn newest_page_message(json: &str) -> i64 {
    if json.is_empty() {
        return -1;
    }
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|value| value_to_i64(field(&value, "message")))
        .unwrap_or(-1)
}

// ---------------------------------------------------------------------------------------------
// Fold rules
// ---------------------------------------------------------------------------------------------

/// How many of the fold's newest IDs were unfolded on an earlier visit.
pub fn fold_shown_from_history(ids: &[Value], unfolded: &Value) -> usize {
    let mut count = 0usize;
    while count < ids.len() {
        let id = &ids[ids.len() - 1 - count];
        let key = value_key(id);
        if js_truthy(field(unfolded, &key)) {
            count += 1;
        } else {
            break;
        }
    }
    count
}

/// The fold's count and senders, or `None` when nothing is hidden.
pub fn fold_description(
    ids: &[i64],
    hidden: usize,
    meta: &[Value],
    relays: &[String],
) -> Option<Value> {
    if hidden == 0 {
        return None;
    }
    let mut senders: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for id in ids.iter().take(hidden.min(ids.len())) {
        let Some(message) = meta.iter().find(|entry| field_i64(entry, "id", i64::MIN) == *id) else {
            continue;
        };
        let from = field(message, "from").cloned().unwrap_or(Value::Null);
        let from_key = serde_json::to_string(&from).unwrap_or_else(|_| "null".into());
        if !seen.insert(from_key) {
            continue;
        }
        let email = field_str(message, "email");
        let email = photo_email(email, relays.iter().any(|relay| relay == email));
        senders.push(json!({"name": from, "email": email}));
    }
    Some(json!({
        "foldCount": hidden,
        "foldSenders": senders,
    }))
}

/// The next fold step: how many rows it shows, the first id index and whether it empties.
pub fn fold_unfold_plan(hidden: usize, all: bool) -> Option<Value> {
    if hidden == 0 {
        return None;
    }
    let partial = hidden > FOLD_ALL_LIMIT;
    let count = if all || !partial { hidden } else { FOLD_STEP };
    let first = hidden - count;
    Some(json!({
        "count": count,
        "first": first,
        "last": count == hidden,
    }))
}

/// The extra scroll a fold step needs when the fold sits in the bottom 64 px.
pub fn fold_scroll_by(
    top: f64,
    view_height: f64,
    fold_height: f64,
    last: bool,
    row_height: f64,
) -> f64 {
    if top > view_height - 64.0 {
        let base = if last { top } else { top + fold_height + 6.0 };
        (base + row_height - view_height).max(0.0)
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------------------------------
// Body request and retry state (MessageBodies)
// ---------------------------------------------------------------------------------------------

/// `requestExpandedBodies`: update warm state and decide the body request.
pub fn body_request_plan(input: &Value) -> Value {
    if !field_bool(input, "hasReader") {
        return json!({"call": false});
    }
    let priority = field_i64(input, "priorityMessage", -1);
    let mut warm_message = field_i64(input, "warmMessage", -1);
    let mut warm_tried = parse_object(field(input, "warmTried").unwrap_or(&Value::Null));
    let allow_warm = field_bool(input, "allowWarm");
    let dwell_running = field_bool(input, "dwellRunning");
    let moving = field_bool(input, "moving");
    let visible = field_bool(input, "visible");
    let offline = field_bool(input, "offline");

    let mut expanded: Vec<i64> = Vec::new();
    let mut collapsed: Vec<i64> = Vec::new();
    if visible && !offline {
        let mut cards: Vec<&Value> = input
            .get("cards")
            .and_then(Value::as_array)
            .map(|cards| cards.iter().collect())
            .unwrap_or_default();
        cards.retain(|card| field_bool(card, "inViewport"));
        cards.sort_by(|a, b| {
            field_f64(a, "viewportTop", 0.0)
                .partial_cmp(&field_f64(b, "viewportTop", 0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for card in cards {
            if !field_bool(card, "loading") || field_bool(card, "failed") {
                continue;
            }
            let id = field_i64(card, "id", i64::MIN);
            if field_bool(card, "open") {
                if id == priority {
                    expanded.insert(0, id);
                } else {
                    expanded.push(id);
                }
            } else if !field_bool(card, "unfoldedRow") {
                collapsed.push(id);
            }
        }
    }
    if moving || !expanded.is_empty() || !collapsed.contains(&warm_message) {
        warm_message = -1;
    }
    let mut start_dwell = false;
    if !moving && expanded.is_empty() && warm_message < 0 {
        let next = collapsed
            .iter()
            .copied()
            .find(|id| !js_truthy(warm_tried.get(&id.to_string())));
        if let Some(next) = next {
            if allow_warm {
                warm_tried.insert(next.to_string(), Value::Bool(true));
                warm_message = next;
            } else if !dwell_running {
                start_dwell = true;
            }
        }
    }
    let ids: Vec<i64> = expanded
        .iter()
        .copied()
        .take(EXPANDED_REQUEST_LIMIT)
        .collect();
    json!({
        "call": true,
        "ids": ids,
        "warmMessage": warm_message,
        "warmTried": Value::Object(warm_tried),
        "startDwell": start_dwell,
    })
}

/// `onByIdChanged`: keep failures only for messages still loading.
pub fn retain_failed_bodies(failed: &Value, loading_ids: &[i64]) -> (Value, bool) {
    let map = parse_object(failed);
    let loading: HashSet<i64> = loading_ids.iter().copied().collect();
    let mut next = Map::new();
    for (key, value) in &map {
        if num_text(key)
            .and_then(|text| text.parse::<i64>().ok())
            .is_some_and(|id| loading.contains(&id))
        {
            next.insert(key.clone(), value.clone());
        }
    }
    let changed = next.len() != map.len();
    if changed {
        (Value::Object(next), true)
    } else {
        (Value::Object(map), false)
    }
}

/// `retryBody`: remove a message's failure; sets priority to `id` in QML.
pub fn retry_body(failed: &Value, id: i64, has_reader: bool, loading: bool) -> Option<Value> {
    if !has_reader || !loading {
        return None;
    }
    let mut map = parse_object(failed);
    map.remove(&id.to_string());
    Some(Value::Object(map))
}

/// `bodiesUnavailable`: record failures and busy retry times for loading messages.
pub fn unavailable_update(
    failed: &Value,
    waits: &Value,
    ids: &[Value],
    loading_ids: &[i64],
    kind: &str,
    retry_at: f64,
) -> (Value, Value) {
    let mut failed_map = parse_object(failed);
    let mut waits_map = parse_object(waits);
    let loading: HashSet<i64> = loading_ids.iter().copied().collect();
    for id in ids {
        let Some(id) = value_to_i64(Some(id)) else {
            continue;
        };
        if !loading.contains(&id) {
            continue;
        }
        let key = id.to_string();
        failed_map.insert(key.clone(), Value::String(kind.to_owned()));
        if kind == "busy" {
            waits_map.insert(key, Value::from(retry_at));
        }
    }
    (Value::Object(failed_map), Value::Object(waits_map))
}

/// `retryWhere`: drop failures whose retry condition now holds (`offline` or `busy`).
pub fn retry_where(failed: &Value, waits: &Value, mode: &str, now_ms: f64) -> (Value, bool) {
    let map = parse_object(failed);
    let waits_map = parse_object(waits);
    let mut next = Map::new();
    let mut dropped = false;
    for (key, value) in &map {
        let kind = value.as_str().unwrap_or("");
        let remove = if mode == "offline" {
            kind == "offline"
        } else if mode == "busy" {
            kind == "busy" && value_to_f64(waits_map.get(key)).unwrap_or(0.0) <= now_ms + 50.0
        } else {
            false
        };
        if remove {
            dropped = true;
        } else {
            next.insert(key.clone(), value.clone());
        }
    }
    if dropped {
        (Value::Object(next), true)
    } else {
        (Value::Object(map), false)
    }
}

/// `busyWait`: the time of each busy failure and the next timer interval.
pub fn busy_wait_plan(failed: &Value, waits: &Value, now_ms: f64) -> Value {
    let failed_map = parse_object(failed);
    let waits_map = parse_object(waits);
    let mut times: Vec<f64> = Vec::new();
    for (key, value) in &failed_map {
        if value.as_str() == Some("busy") {
            times.push(value_to_f64(waits_map.get(key)).unwrap_or(0.0));
        }
    }
    let running = !times.is_empty();
    let interval = if running {
        let min = times.iter().copied().fold(f64::INFINITY, f64::min);
        (min - now_ms).max(0.0)
    } else {
        0.0
    };
    json!({
        "times": times,
        "running": running,
        "intervalMs": interval,
    })
}

/// Parse a JSON string array or empty.
pub fn parse_array_json(json: &str) -> Vec<Value> {
    parse_array(json)
}

/// Parse a JSON array of numbers or empty.
pub fn parse_number_array(json: &str) -> Vec<i64> {
    serde_json::from_str::<Value>(json)
        .ok()
        .map(|value| array_of_i64(&value))
        .unwrap_or_default()
}

/// Parse a JSON array of strings or empty.
pub fn parse_text_array(json: &str) -> Vec<String> {
    serde_json::from_str::<Value>(json)
        .ok()
        .map(|value| array_of_strings(&value))
        .unwrap_or_default()
}

/// Parse a JSON value for map operations.
pub fn parse_json_value(json: &str) -> Value {
    serde_json::from_str(json).unwrap_or(Value::Null)
}

/// Serialize a value as JSON.
pub fn to_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn outgoing_cards_place_by_time_and_after_older_messages() {
        let stacked = vec![
            json!({"kind": "message", "key": "m1", "messageId": 1}),
            json!({"kind": "message", "key": "m2", "messageId": 2}),
        ];
        let outgoing = vec![
            json!({"key": "o5", "messageId": -6, "at": 300000}),
            json!({"key": "o4", "messageId": -5, "at": 200000}),
        ];
        let dates = json!([
            {"id": 1, "date": 100},
            {"id": 2, "date": 400},
        ]);
        let items = with_outgoing(&stacked, &outgoing, &dates);
        let keys: Vec<&str> = items.iter().map(|item| field_str(item, "key")).collect();
        assert_eq!(keys, ["m1", "o4", "o5", "m2"]);
        assert_eq!(field_str(&items[1], "kind"), "outgoing");
        assert_eq!(field_str(&items[1], "foldIds"), "");
    }

    #[test]
    fn stack_items_build_fold_keys_and_validate_the_plan() {
        let messages = vec![
            json!({"id": 1, "date": 10}),
            json!({"id": 2, "date": 20}),
            json!({"id": 3, "date": 30}),
        ];
        let none = stack_items(&messages, false, None, &[], &json!([])).unwrap();
        assert_eq!(none[0]["key"], "m1");
        let plan = vec![
            json!({"kind": "message", "id": 1}),
            json!({"kind": "fold", "ids": [2, 3]}),
        ];
        let items = stack_items(&messages, true, Some(&plan), &[], &json!([])).unwrap();
        assert_eq!(items[1]["key"], "f2-2-3");
        assert_eq!(items[1]["foldIds"], "[2,3]");
        assert_eq!(items[1]["messageId"], -1);
        assert!(stack_items(&messages, true, None, &[], &json!([])).is_none());
        let short = vec![json!({"kind": "message", "id": 1})];
        assert!(stack_items(&messages, true, Some(&short), &[], &json!([])).is_none());
        assert_eq!(stack_items(&[], false, None, &[], &json!([])).unwrap().len(), 0);
    }

    #[test]
    fn outgoing_lookup_and_message_fields() {
        let cards = vec![
            json!({"messageId": -2, "target": -2, "outbox": 1}),
            json!({"messageId": -3, "target": 12, "outbox": 2}),
        ];
        assert_eq!(outgoing_of_index(&cards, -1), -1);
        assert_eq!(outgoing_of_index(&cards, -3), 1);
        assert_eq!(outgoing_of_index(&cards, 12), 1);
        assert_eq!(outgoing_of_index(&cards, -2), 0);
        assert_eq!(outgoing_card_index(&[json!(1), json!(2)], 2), 1);
        assert_eq!(outgoing_card_index(&[json!(1)], 9), -1);
        assert_eq!(outgoing_message_field(-2, -2, true), "view");
        assert_eq!(outgoing_message_field(12, -3, true), "copy");
        assert_eq!(outgoing_message_field(12, -3, false), "view");
    }

    #[test]
    fn relays_find_addresses_with_several_names() {
        let messages = vec![
            json!({"id": 1, "from": "Omar", "email": "notifications@example.com"}),
            json!({"id": 2, "from": "Sara", "email": "notifications@example.com"}),
            json!({"id": 3, "from": "Omar", "email": "omar@example.com"}),
            json!({"id": 4, "from": "Omar", "email": "omar@example.com"}),
            json!({"id": 5, "from": "No Mail", "email": ""}),
            json!({"id": 6, "from": "Other", "email": ""}),
        ];
        assert_eq!(relays(&messages), ["notifications@example.com"]);
        assert_eq!(photo_email("notifications@example.com", true), "");
        assert_eq!(photo_email("omar@example.com", false), "omar@example.com");
    }

    #[test]
    fn rebuild_clears_a_new_thread_and_updates_changed_cards() {
        let items = vec![
            json!({"key": "m1"}),
            json!({"key": "m2"}),
            json!({"key": "m3"}),
        ];
        let clear = rebuild_ops(&["x1".into(), "x2".into()], &items, 2);
        assert_eq!(clear["mode"], "clear");
        assert_eq!(clear["firstCard"], 1);
        assert_eq!(clear["inserts"], json!([{"at": 0, "item": 1}, {"at": 1, "item": 2}]));
        let update = rebuild_ops(&["m1".into(), "m9".into(), "m3".into()], &items, 12);
        assert_eq!(update["mode"], "update");
        assert_eq!(update["removed"], json!([1]));
        assert_eq!(update["firstCard"], 0);
        assert_eq!(update["inserts"], json!([{"at": 1, "item": 1}]));
        let older = older_cards_plan(5);
        assert_eq!(older["from"], 3);
        assert_eq!(older["indices"], json!([4, 3]));
        assert_eq!(older["running"], true);
        assert_eq!(older_cards_plan(1)["running"], false);
    }

    #[test]
    fn newest_message_skips_outgoing_cards() {
        assert_eq!(newest_message_index(&["message", "fold", "outgoing"]), 1);
        assert_eq!(newest_message_index(&["outgoing", "outgoing"]), -1);
    }

    #[test]
    fn focus_key_target_and_context_id() {
        let focus = vec![
            json!({"messageStackCard": false, "outgoingCard": true, "target": -4}),
            json!({"messageStackCard": true, "messageId": 9}),
        ];
        assert_eq!(
            key_target(&focus, 5, Some(&json!({"kind":"message","messageId":5})), &[]),
            -4
        );
        let empty_focus: Vec<Value> = Vec::new();
        let cards = vec![json!({"messageId": -4, "target": 12})];
        assert_eq!(
            key_target(
                &empty_focus,
                -1,
                Some(&json!({"kind":"outgoing","messageId":-4})),
                &cards
            ),
            12
        );
        assert_eq!(
            key_target(
                &empty_focus,
                -1,
                Some(&json!({"kind":"outgoing","messageId":-9})),
                &cards
            ),
            -9
        );
        assert_eq!(
            key_target(
                &empty_focus,
                77,
                Some(&json!({"kind":"message","messageId":5})),
                &[]
            ),
            77
        );
        assert_eq!(
            context_id(&empty_focus, &[1, 2, 3], &json!({"1": true, "2": true})),
            2
        );
        assert_eq!(context_id(&focus, &[1, 2, 3], &json!({"1": true})), -4);
        assert_eq!(context_id(&empty_focus, &[1, 2], &json!({})), -1);
    }

    #[test]
    fn details_visibility_and_toggle_plans() {
        assert!(details_visible(1, &json!({"1": true}), true, false));
        assert!(details_visible(1, &json!({}), false, true));
        assert!(!details_visible(1, &json!({}), true, true));
        assert_eq!(
            toggle_details_plan(false, true, false, false),
            json!({"kind":"outgoing"})
        );
        assert_eq!(
            toggle_details_plan(false, false, true, false),
            json!({"kind":"none"})
        );
        assert_eq!(
            toggle_details_plan(true, false, false, false),
            json!({"kind":"toggle","expand":true,"value":true})
        );
        assert_eq!(
            toggle_details_plan(true, false, true, true),
            json!({"kind":"toggle","expand":false,"value":false})
        );
    }

    #[test]
    fn reply_scroll_and_caret_decisions() {
        assert!(forward_blocked(true, true));
        assert!(!forward_blocked(false, true));
        let shown = json!({
            "top": 100.0, "finalHeight": 100.0, "replyTarget": 40.0,
            "viewTop": 0.0, "viewHeight": 800.0, "originY": 0.0,
            "foldVisible": false, "foldBottom": 0.0, "footHeight": 40.0,
        });
        assert_eq!(reply_reveal_target(&shown), -1.0);
        let below = json!({
            "top": 700.0, "finalHeight": 200.0, "replyTarget": 60.0,
            "viewTop": 0.0, "viewHeight": 600.0, "originY": 0.0,
            "foldVisible": false, "foldBottom": 0.0, "footHeight": 40.0,
        });
        assert_eq!(reply_reveal_target(&below), 300.0);
        let folded = json!({
            "top": 700.0, "finalHeight": 800.0, "replyTarget": 760.0,
            "viewTop": 0.0, "viewHeight": 600.0, "originY": 0.0,
            "foldVisible": true, "foldBottom": 1230.0, "footHeight": 50.0,
        });
        assert_eq!(reply_reveal_target(&folded), 680.0);
        assert_eq!(reveal_mode(-1.0, false, 1.0), "none");
        assert_eq!(reveal_mode(10.0, true, 1.0), "instant");
        assert_eq!(reveal_mode(10.0, false, 0.0), "instant");
        assert_eq!(reveal_mode(10.0, false, 1.0), "animate");
        assert!(should_expand_reply(5, false, false));
        assert!(!should_expand_reply(5, false, true));
        assert!(!should_expand_reply(5, true, false));
        assert!(!should_expand_reply(-1, false, false));
        assert_eq!(
            caret_scroll(true, false, false, 100.0, 20.0, 200.0, 600.0, 0.0, 40.0),
            Some(88.0)
        );
        assert_eq!(
            caret_scroll(true, false, false, 800.0, 20.0, 0.0, 600.0, 0.0, 40.0),
            Some(272.0)
        );
        assert_eq!(
            caret_scroll(true, false, false, 300.0, 20.0, 100.0, 600.0, 0.0, 40.0),
            None
        );
        assert_eq!(
            caret_scroll(false, false, false, 100.0, 20.0, 200.0, 600.0, 0.0, 40.0),
            None
        );
        assert_eq!(
            caret_scroll(true, true, false, 100.0, 20.0, 200.0, 600.0, 0.0, 40.0),
            None
        );
    }

    #[test]
    fn display_decisions_match_the_reader_states() {
        assert_eq!(body_state(true, false, ""), "downloading");
        assert_eq!(body_state(true, true, ""), "offline");
        assert_eq!(body_state(true, false, "failed"), "failed");
        assert_eq!(body_state(true, false, "busy"), "busy");
        assert_eq!(body_state(false, true, "failed"), "");
        let allowed = vec!["news@example.com".to_string()];
        assert!(images_allowed(false, false, "", &[]));
        assert!(images_allowed(true, true, "", &[]));
        assert!(images_allowed(true, false, "news@example.com", &allowed));
        assert!(!images_allowed(true, false, "other@example.com", &allowed));
        assert!(images_blocked(true, true, true, false));
        assert!(!images_blocked(false, true, true, false));
        assert!(!images_blocked(true, true, true, true));
        assert_eq!(nearest_zoom(1.12), 1.1);
        assert_eq!(nearest_zoom(1.3), 1.25);
        assert_eq!(step_zoom(1.0, 1), 1.1);
        assert_eq!(step_zoom(1.0, -1), 0.9);
        assert_eq!(step_zoom(2.0, 1), 2.0);
        assert_eq!(step_zoom(0.9, -1), 0.9);
    }

    #[test]
    fn theming_links_and_people_rows() {
        assert!(themed_for(1, &json!({}), true));
        assert!(!themed_for(1, &json!({"1": false}), true));
        let next = toggle_mail_colors(&json!({}), 1, true);
        assert_eq!(next, json!({"1": false}));
        let next = toggle_mail_colors(&next, 1, true);
        assert_eq!(next, json!({"1": true}));
        assert_eq!(link_route("https://example.com/x"), "open");
        assert_eq!(link_route("HTTP://example.com"), "open");
        assert_eq!(link_route("mailto:a@example.com"), "mailto");
        assert_eq!(link_route("file:///etc/passwd"), "");
        assert_eq!(link_route("javascript:alert(1)"), "");
        let list = vec!["a@example.com".to_string()];
        assert_eq!(allow_images_from(&list, ""), None);
        assert_eq!(allow_images_from(&list, "a@example.com"), None);
        assert_eq!(
            allow_images_from(&list, "b@example.com"),
            Some(vec!["a@example.com".into(), "b@example.com".into()])
        );
        let addresses = vec![
            json!({"name":"A","email":"a@example.com"}),
            json!({"name":"B","email":"b@example.com"}),
            json!({"name":"C","email":"c@example.com"}),
            json!({"name":"D","email":"d@example.com"}),
        ];
        let row = people_row(&addresses, false);
        assert_eq!(row["shown"], 3);
        assert_eq!(row["more"], 1);
        assert_eq!(
            row["full"],
            "a@example.com, b@example.com, c@example.com, d@example.com"
        );
        let row = people_row(&addresses, true);
        assert_eq!(row["shown"], 4);
        assert_eq!(row["more"], 0);
        assert_eq!(
            account_line("Personal", &[json!("Inbox"), json!("Travel")]),
            "Personal · Inbox, Travel"
        );
        assert_eq!(account_line("", &[json!("Inbox")]), "Inbox");
        assert_eq!(account_line("", &[]), "");
    }

    #[test]
    fn kept_and_prepared_bodies_follow_the_limits() {
        let (kept, prepared) = kept_body_closed(&[1, 2, 3], 4, true, &[5, 6], 3);
        assert_eq!(kept, [2, 3, 4]);
        assert_eq!(prepared, [5, 6]);
        let (kept, prepared) = kept_body_closed(&[1, 2, 4], 4, false, &[4, 5], 3);
        assert_eq!(kept, [1, 2]);
        assert_eq!(prepared, [5]);
        assert_eq!(trim_prepared(&[1, 2, 3], 2), [2, 3]);
        assert_eq!(trim_prepared(&[1, 2], 0), Vec::<i64>::new());
        let cards = vec![json!({"id": 1, "kept": true, "unfoldedRow": false})];
        assert_eq!(
            prepare_body_plan(&cards, &[2], 1, 2, false, &[], false),
            Some(vec![2, 1])
        );
        assert_eq!(
            prepare_body_plan(&cards, &[1, 2], 1, 2, false, &[], false),
            Some(vec![2, 1])
        );
        assert_eq!(
            prepare_body_plan(&cards, &[], 1, 2, true, &[], false),
            None
        );
        assert_eq!(
            prepare_body_plan(&cards, &[], 1, 2, false, &[1], false),
            None
        );
        assert_eq!(
            prepare_body_plan(&cards, &[], 1, 2, false, &[], true),
            None
        );
        assert_eq!(
            prepare_body_plan(&cards, &[], 1, 0, false, &[], false),
            None
        );
        let folded = vec![json!({"id": 1, "kept": true, "unfoldedRow": true})];
        assert_eq!(
            prepare_body_plan(&folded, &[], 1, 2, false, &[], false),
            None
        );
        assert_eq!(
            prepare_likely_id(&[1, 2, 3], &[1, 3], &json!({"3": true})),
            1
        );
        assert_eq!(prepare_likely_id(&[1, 2], &[], &json!({})), -1);
    }

    #[test]
    fn page_take_and_give_use_the_shelf_quotas() {
        let shelf = vec![
            json!({"message": 1, "html": "a", "failed": false}),
            json!({"message": 2, "html": "b", "failed": true}),
        ];
        assert_eq!(take_page_plan(1, "a", false, "", &shelf)["source"], "shelf");
        assert_eq!(take_page_plan(1, "a", false, "", &shelf)["index"], 0);
        assert_eq!(take_page_plan(2, "b", false, "", &shelf)["source"], "none");
        assert_eq!(
            take_page_plan(-2, "a", true, "a", &shelf)["source"],
            "pending"
        );
        assert_eq!(
            take_page_plan(-2, "a", false, "", &shelf)["source"],
            "none"
        );
        assert_eq!(
            take_page_plan(-2, "a", true, "b", &shelf)["source"],
            "none"
        );
        let existing = vec![
            json!({"message": 1, "prepared": true}),
            json!({"message": 2, "prepared": false}),
        ];
        let plan = give_page_plan(1, false, true, 2, 1, -1, &existing);
        assert_eq!(plan["keepNew"], true);
        assert_eq!(plan["destroy"], json!([0]));
        let existing = vec![
            json!({"message": 1, "prepared": true}),
            json!({"message": 2, "prepared": true}),
            json!({"message": 3, "prepared": false}),
        ];
        let plan = give_page_plan(4, false, true, 2, 1, -1, &existing);
        assert_eq!(plan["keepNew"], true);
        assert_eq!(plan["destroy"], json!([0]));
        let plan = give_page_plan(4, false, false, 2, 1, -1, &existing);
        assert_eq!(plan["destroy"], json!([2]));
        let pinned = give_page_plan(4, false, true, 1, 1, 2, &existing);
        assert_eq!(pinned["destroy"], json!([0]));
        assert_eq!(
            give_page_plan(4, true, true, 2, 1, -1, &existing)["keepNew"],
            false
        );
        assert_eq!(
            give_page_plan(4, false, true, 0, 1, -1, &existing)["keepNew"],
            false
        );
    }

    #[test]
    fn prepare_requests_handle_plain_bleed_images_and_theme() {
        let newest = r#"{"message":5,"plain":true}"#;
        let plan = prepare_thread_plan(
            newest,
            2,
            500.0,
            18.0,
            true,
            "look",
            &json!({"5": false}),
            true,
        )
        .unwrap();
        assert_eq!(plan["message"], 5);
        assert_eq!(plan["plain"], true);
        assert_eq!(plan["images"], false);
        assert_eq!(plan["look"], "look;--hb-bleed:18px");
        assert_eq!(plan["themed"], false);
        assert!(prepare_thread_plan(newest, 2, 500.0, 0.0, true, "look", &json!({}), true).is_none());
        assert!(prepare_thread_plan(newest, 0, 500.0, 18.0, true, "look", &json!({}), true).is_none());
        assert!(prepare_thread_plan("", 2, 500.0, 18.0, true, "look", &json!({}), true).is_none());

        let view = json!({"id": -2, "plain": false, "images_from": "news@example.com"});
        let pending = prepare_pending_plan(
            &view,
            true,
            &[],
            true,
            &["news@example.com".to_string()],
            18.0,
            "look",
            &json!({}),
            true,
            500.0,
            800.0,
        )
        .unwrap();
        assert_eq!(pending["images"], true);
        assert_eq!(pending["width"], 500.0);
        assert_eq!(pending["themed"], true);
        assert!(prepare_pending_plan(&view, true, &[-2], true, &[], 18.0, "look", &json!({}), true, 500.0, 800.0).is_none());
        assert!(prepare_pending_plan(&view, false, &[], true, &[], 18.0, "look", &json!({}), true, 500.0, 800.0).is_none());
        assert!(prepare_pending_plan(&view, true, &[], true, &[], 0.0, "look", &json!({}), true, 500.0, 800.0).is_none());
        let plain = json!({"id": -2, "plain": true, "images_from": ""});
        let pending = prepare_pending_plan(
            &plain,
            true,
            &[],
            false,
            &[],
            18.0,
            "look",
            &json!({}),
            true,
            0.0,
            500.0,
        )
        .unwrap();
        assert_eq!(pending["width"], 482.0);
        assert_eq!(pending["look"], "look;--hb-bleed:18px");
        assert!(request_matches(&pending, true, "look;--hb-bleed:18px", true, "doc"));
        assert!(!request_matches(&pending, true, "look;--hb-bleed:18px", true, ""));
        assert!(!request_matches(&pending, false, "look;--hb-bleed:18px", true, "doc"));
        assert!(!request_matches(&pending, true, "other", true, "doc"));
    }

    #[test]
    fn shelve_plan_blocks_duplicates_and_computes_width_and_height_key() {
        let request = json!({"message": 4, "plain": true, "images": true});
        let shelf = vec![json!({"message": 4, "html": "doc"})];
        assert!(shelve_plan(&request, "doc", 500.0, 18.0, &shelf, &[]).is_none());
        assert!(shelve_plan(&request, "doc2", 500.0, 18.0, &shelf, &[4]).is_none());
        let plan = shelve_plan(&request, "doc2", 500.0, 18.0, &shelf, &[5]).unwrap();
        assert_eq!(plan["width"], 518.0);
        assert_eq!(plan["heightKey"], "4/500/images");
        let html = json!({"message": 4, "plain": false, "images": false});
        let plan = shelve_plan(&html, "doc2", 500.0, 18.0, &[], &[]).unwrap();
        assert_eq!(plan["heightKey"], "4/500");
        assert_eq!(plan["width"], 500.0);
        assert!(keep_pending_allowed(false, true));
        assert!(!keep_pending_allowed(true, true));
        assert!(!keep_pending_allowed(false, false));
        assert!(preview_eligible(true, "now", true, true));
        assert!(!preview_eligible(true, "later", true, true));
        assert!(!preview_eligible(false, "now", true, true));
        assert_eq!(newest_page_message(r#"{"message":7,"plain":false}"#), 7);
        assert_eq!(newest_page_message(""), -1);
        assert_eq!(newest_page_message("{"), -1);
    }

    #[test]
    fn folds_describe_senders_and_step() {
        let ids = vec![1, 2, 3, 4];
        let meta = vec![
            json!({"id": 1, "from": "Lina", "email": "p0@example.com"}),
            json!({"id": 2, "from": "Lina", "email": "p0@example.com"}),
            json!({"id": 3, "from": "Omar", "email": "p1@example.com"}),
            json!({"id": 4, "from": "Sara", "email": "p2@example.com"}),
        ];
        let description = fold_description(&ids, 4, &meta, &[]).unwrap();
        assert_eq!(description["foldCount"], 4);
        assert_eq!(
            description["foldSenders"],
            json!([
                {"name": "Lina", "email": "p0@example.com"},
                {"name": "Omar", "email": "p1@example.com"},
                {"name": "Sara", "email": "p2@example.com"},
            ])
        );
        let relays_list = vec!["p1@example.com".to_string()];
        let shared = fold_description(&ids, 4, &meta, &relays_list).unwrap();
        assert_eq!(shared["foldSenders"][1]["email"], "");
        assert!(fold_description(&ids, 0, &meta, &[]).is_none());
        let fold_ids = vec![json!(1), json!(2), json!(3)];
        assert_eq!(
            fold_shown_from_history(&fold_ids, &json!({"2": true, "3": true})),
            2
        );
        assert_eq!(fold_shown_from_history(&fold_ids, &json!({"1": true})), 0);
        let plan = fold_unfold_plan(23, false).unwrap();
        assert_eq!(plan, json!({"count": 10, "first": 13, "last": false}));
        let plan = fold_unfold_plan(23, true).unwrap();
        assert_eq!(plan, json!({"count": 23, "first": 0, "last": true}));
        let plan = fold_unfold_plan(3, false).unwrap();
        assert_eq!(plan, json!({"count": 3, "first": 0, "last": true}));
        assert!(fold_unfold_plan(0, false).is_none());
        assert_eq!(fold_scroll_by(700.0, 800.0, 40.0, false, 60.0), 0.0);
        assert_eq!(fold_scroll_by(750.0, 800.0, 40.0, false, 60.0), 56.0);
        assert_eq!(fold_scroll_by(750.0, 800.0, 40.0, true, 60.0), 10.0);
        assert_eq!(fold_scroll_by(750.0, 800.0, 40.0, false, 10.0), 6.0);
    }

    fn request_input(cards: Value) -> Value {
        json!({
            "hasReader": true,
            "visible": true,
            "offline": false,
            "priorityMessage": -1,
            "warmMessage": -1,
            "warmTried": {},
            "moving": false,
            "allowWarm": false,
            "dwellRunning": false,
            "cards": cards,
        })
    }

    #[test]
    fn body_requests_order_expanded_priority_and_warm_dwell() {
        let cards = json!([
            {"id": 2, "loading": true, "failed": false, "open": false, "unfoldedRow": false, "inViewport": true, "viewportTop": 10.0},
            {"id": 1, "loading": true, "failed": false, "open": false, "unfoldedRow": false, "inViewport": true, "viewportTop": 0.0},
            {"id": 3, "loading": true, "failed": true, "open": true, "unfoldedRow": false, "inViewport": true, "viewportTop": 5.0},
            {"id": 4, "loading": true, "failed": false, "open": false, "unfoldedRow": true, "inViewport": true, "viewportTop": 4.0},
            {"id": 5, "loading": true, "failed": false, "open": true, "unfoldedRow": false, "inViewport": false, "viewportTop": 0.0},
        ]);
        let plan = body_request_plan(&request_input(cards.clone()));
        assert_eq!(plan["call"], true);
        assert_eq!(plan["ids"], json!([]));
        assert_eq!(plan["startDwell"], true);
        assert_eq!(plan["warmMessage"], -1);
        let mut run = request_input(cards.clone());
        run["allowWarm"] = json!(true);
        let plan = body_request_plan(&run);
        assert_eq!(plan["warmMessage"], 1);
        assert_eq!(plan["warmTried"], json!({"1": true}));
        assert_eq!(plan["startDwell"], false);
        let mut open = request_input(cards);
        open["priorityMessage"] = json!(2);
        open["warmMessage"] = json!(1);
        open["warmTried"] = json!({"1": true});
        for card in open["cards"].as_array_mut().unwrap() {
            if card["id"] == 2 || card["id"] == 1 {
                card["open"] = json!(true);
            }
        }
        open["cards"].as_array_mut().unwrap().push(json!({
            "id": 6, "loading": true, "failed": false, "open": true,
            "unfoldedRow": false, "inViewport": true, "viewportTop": 20.0
        }));
        let plan = body_request_plan(&open);
        assert_eq!(plan["ids"], json!([2, 1, 6]));
        assert_eq!(plan["warmMessage"], -1);
        let mut offline = request_input(json!([]));
        offline["offline"] = json!(true);
        offline["allowWarm"] = json!(true);
        let plan = body_request_plan(&offline);
        assert_eq!(plan["ids"], json!([]));
        assert_eq!(plan["warmMessage"], -1);
        assert_eq!(plan["startDwell"], false);
        assert_eq!(body_request_plan(&json!({"hasReader": false}))["call"], false);
    }

    #[test]
    fn retry_and_failure_state_transitions() {
        let failed = json!({"1": "failed", "2": "offline", "3": "busy"});
        let waits = json!({"3": 1100.0});
        let (kept, changed) = retain_failed_bodies(&failed, &[1, 3]);
        assert!(changed);
        assert_eq!(kept, json!({"1": "failed", "3": "busy"}));
        let (same, changed) = retain_failed_bodies(&kept, &[1, 3]);
        assert!(!changed);
        assert_eq!(same, kept);
        assert!(retry_body(&failed, 1, false, true).is_none());
        assert!(retry_body(&failed, 1, true, false).is_none());
        assert_eq!(
            retry_body(&failed, 1, true, true).unwrap(),
            json!({"2":"offline","3":"busy"})
        );
        let ids = vec![json!(1), json!(2), json!(9)];
        let (next_failed, next_waits) = unavailable_update(
            &json!({"1": "failed"}),
            &json!({}),
            &ids,
            &[1, 2],
            "busy",
            1500.0,
        );
        assert_eq!(next_failed, json!({"1":"busy","2":"busy"}));
        assert_eq!(next_waits, json!({"1":1500.0,"2":1500.0}));
        let (after_offline, changed) = retry_where(&failed, &waits, "offline", 1000.0);
        assert!(changed);
        assert_eq!(after_offline, json!({"1":"failed","3":"busy"}));
        let (after_busy, changed) = retry_where(&failed, &waits, "busy", 1060.0);
        assert!(changed);
        assert_eq!(after_busy, json!({"1":"failed","2":"offline"}));
        let (after_busy, changed) = retry_where(&failed, &waits, "busy", 1000.0);
        assert!(!changed);
        assert_eq!(after_busy, failed);
        let busy = busy_wait_plan(
            &json!({"1": "failed", "3": "busy", "4": "busy"}),
            &json!({"3": 1200.0}),
            1000.0,
        );
        assert_eq!(busy["running"], true);
        assert_eq!(busy["times"], json!([1200.0, 0.0]));
        assert_eq!(busy["intervalMs"], 0.0);
        let busy = busy_wait_plan(&json!({"3": "busy"}), &json!({"3": 1500.0}), 1000.0);
        assert_eq!(busy["intervalMs"], 500.0);
        let idle = busy_wait_plan(&json!({"1": "failed"}), &json!({}), 1000.0);
        assert_eq!(idle["running"], false);
        assert_eq!(idle["intervalMs"], 0.0);
    }

    #[test]
    fn bad_json_and_missing_fields_never_panic() {
        assert_eq!(outgoing_card_index(&[], 1), -1);
        assert_eq!(outgoing_of_index(&[], 1), -1);
        assert!(stack_items(&[json!({"id": -1})], true, Some(&[]), &[], &json!(null)).is_none());
        let _ = rebuild_ops(&[], &[], 12);
        let _ = reply_reveal_target(&json!({}));
        let _ = caret_scroll(false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let _ = take_page_plan(0, "", false, "", &[]);
        let _ = give_page_plan(0, false, false, 0, 0, -1, &[]);
        let _ = prepare_thread_plan("", 0, 0.0, 0.0, false, "", &json!(null), false);
        let _ = prepare_pending_plan(
            &json!({}),
            false,
            &[],
            false,
            &[],
            0.0,
            "",
            &json!(null),
            false,
            0.0,
            0.0,
        );
        let _ = request_matches(&json!({}), false, "", false, "");
        let _ = shelve_plan(&json!({}), "", 0.0, 0.0, &[], &[]);
        let _ = fold_description(&[], 0, &[], &[]);
        let _ = body_request_plan(&json!({}));
        let _ = retain_failed_bodies(&json!(null), &[]);
        let _ = retry_body(&json!(null), 1, false, false);
        let _ = unavailable_update(&json!(null), &json!(null), &[], &[], "", 0.0);
        let _ = retry_where(&json!(null), &json!(null), "busy", 0.0);
        let _ = busy_wait_plan(&json!(null), &json!(null), 0.0);
        assert!(parse_array_json("not json").is_empty());
        assert!(parse_number_array("{\"a\":1}").is_empty());
        assert!(parse_text_array("7").is_empty());
        assert_eq!(parse_json_value("{"), Value::Null);
        assert_eq!(to_json(&Value::Null), "null");
    }
}
