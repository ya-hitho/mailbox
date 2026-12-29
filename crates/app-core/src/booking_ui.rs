//! Toolkit-free state and rules for the Booking QML screens (ADR 0032).
//!
//! The booking screens keep their QML item tree, layouts, animations, popups, timers, focus,
//! clipboard/portal calls and localized text. This module owns the pure business decisions:
//! link and booking matching, link cleaning and setup/save/discard/refused plans, schedule and
//! hours edits, calendar choices, share-times selection and draft replacement, free-times grid
//! geometry, list row merges, week range clamping, move-day filtering and compose-menu choices.
//! Functions take primitive values or JSON text and return JSON values. Localized text stays in
//! QML through returned kinds and structured plans.

use serde_json::{Map, Value, json};

use crate::calendar_month::{civil_date, day_number, weekday};

type Day = i32;

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn to_json_string(value: &str) -> String {
    to_json(Value::String(value.to_owned()))
}

fn array_of<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn array_value(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn bool_of(value: &Value, key: &str) -> bool {
    value
        .get(key)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n
            .as_f64()
            .or_else(|| n.as_i64().map(|v| v as f64))
            .or_else(|| n.as_u64().map(|v| v as f64)),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn int_of(value: &Value, key: &str, fallback: i64) -> i64 {
    value
        .get(key)
        .and_then(number)
        .map(|n| n.round() as i64)
        .unwrap_or(fallback)
}

fn js_string(value: Option<&Value>) -> String {
    match value {
        None => String::new(),
        Some(Value::Null) => String::new(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(n)) => n
            .as_i64()
            .map(|v| v.to_string())
            .or_else(|| n.as_u64().map(|v| v.to_string()))
            .or_else(|| n.as_f64().map(|v| {
                if v.fract() == 0.0 && v.abs() < 9_007_199_254_740_992.0 {
                    format!("{}", v as i64)
                } else {
                    format!("{v}")
                }
            }))
            .unwrap_or_else(|| n.to_string()),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                if item.is_null() {
                    String::new()
                } else {
                    js_string(Some(item))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

fn text_value(value: Option<&Value>) -> String {
    js_string(value)
}

fn clone_value(value: &Value) -> Value {
    value.clone()
}

fn merge_objects(base: &Value, fields: &Value) -> Value {
    let mut out = base.as_object().cloned().unwrap_or_default();
    if let Some(fields) = fields.as_object() {
        for (key, value) in fields {
            out.insert(key.clone(), value.clone());
        }
    }
    Value::Object(out)
}

fn parse_date(text: &str) -> Option<Day> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<i32>().ok()?;
    let day = parts.next()?.parse::<i32>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    let value = day_number(year, month, day);
    let civil = civil_date(value);
    (civil.year == year && civil.month == month && civil.day == day).then_some(value)
}

fn iso_date(day: Day) -> String {
    let civil = civil_date(day);
    format!("{:04}-{:02}-{:02}", civil.year, civil.month, civil.day)
}

fn add_days(date: &str, days: i32) -> String {
    let Some(day) = parse_date(date) else {
        return date.to_owned();
    };
    iso_date(day.saturating_add(days))
}

fn timestamp_ms(text: &str) -> Option<i64> {
    text.parse::<jiff::Timestamp>()
        .ok()
        .map(|at| at.as_millisecond())
}

/// The QML link cleaner: lowercase, whitespace to dashes, keep a-z, 0-9 and dashes, collapse
/// repeated dashes, at most 40 characters.
pub fn clean_slug(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut spaced = String::new();
    let mut in_space = false;
    for ch in lower.chars() {
        if ch.is_whitespace() {
            if !in_space {
                spaced.push('-');
                in_space = true;
            }
        } else {
            in_space = false;
            spaced.push(ch);
        }
    }
    let mut out = String::new();
    for ch in spaced.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' {
            if ch == '-' && out.ends_with('-') {
                continue;
            }
            out.push(ch);
        }
    }
    out.chars().take(40).collect()
}

pub fn zone_name(zone: &str) -> String {
    zone.rsplit('/')
        .next()
        .unwrap_or("")
        .replace('_', " ")
}

/// The UTC offset text for an east-positive offset in minutes: "UTC+1", "UTC−3:30".
pub fn zone_offset(zone: &str, computer_zone: &str, minutes: i32) -> String {
    if zone != computer_zone {
        return String::new();
    }
    let h = minutes.abs() / 60;
    let m = minutes.abs() % 60;
    let sign = if minutes < 0 { "−" } else { "+" };
    if m == 0 {
        format!("UTC{sign}{h}")
    } else {
        format!("UTC{sign}{h}:{m:02}")
    }
}

pub fn zone_label(zone: &str, computer_zone: &str, minutes: i32) -> String {
    let name = zone_name(zone);
    if zone != computer_zone {
        return name;
    }
    let offset = zone_offset(zone, computer_zone, minutes);
    format!("{name}, {offset}")
}

pub fn date_add(date: &str, days: i32) -> String {
    add_days(date, days)
}

pub fn date_weekday(date: &str) -> i32 {
    parse_date(date)
        .map(|day| i32::from(weekday(day)))
        .unwrap_or(-1)
}

pub fn short_url(url: &str) -> String {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
        .to_owned()
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().next() {
            out.extend(ch.to_uppercase());
        }
    }
    if out.is_empty() { "?".into() } else { out }
}

pub fn booking_match(event_json: &str, candidates_json: &str) -> String {
    let event = parse(event_json);
    if !event.is_object() || event.get("allDay").and_then(Value::as_bool) == Some(true) {
        return "null".into();
    }
    let emails: Vec<String> = array_of(&event, "guests")
        .iter()
        .map(|g| text_of(g, "email").to_lowercase())
        .collect();
    let candidates = parse(candidates_json);
    let found = array_value(&candidates)
        .iter()
        .find(|b| emails.contains(&text_of(b, "email").to_lowercase()));
    found.map(|b| to_json(b.clone())).unwrap_or_else(|| "null".into())
}

pub fn mail_offline(offline_json: &str, accounts_json: &str) -> bool {
    let off = parse(offline_json);
    let accounts = parse(accounts_json);
    let off_len = array_value(&off).len();
    let all_len = array_value(&accounts).len();
    all_len > 0 && off_len >= all_len
}

pub fn offline(snapshot_offline: bool, reach: &str, mail_offline: bool) -> bool {
    snapshot_offline || (reach == "unreachable" && mail_offline)
}

pub fn paused(turned_on: bool, calendars_json: &str, connections_json: &str) -> bool {
    if !turned_on {
        return false;
    }
    let calendars = parse(calendars_json);
    let connections = parse(connections_json);
    let any_target = array_value(&calendars).iter().any(|c| {
        truthy(c.get("target"))
            && array_value(&connections)
                .iter()
                .any(|x| x.get("id") == c.get("connectionId"))
    });
    !any_target
}

pub fn broken_connection(connections_json: &str) -> String {
    let connections = parse(connections_json);
    let found = array_value(&connections)
        .iter()
        .find(|c| text_of(c, "status") == "error");
    found.map(|c| to_json(c.clone())).unwrap_or_else(|| "null".into())
}

pub fn setup_plan(
    draft_json: &str,
    accounts_json: &str,
    offline: bool,
    turning_json: &str,
    busy: bool,
    slug_state: &str,
) -> String {
    let draft = parse(draft_json);
    let accounts = parse(accounts_json);
    let turning_obj = parse(turning_json);
    let step = int_of(&draft, "step", 1).clamp(1, 3);
    let has_turning = turning_obj.is_object();
    let turning_error = text_of(&turning_obj, "error");
    let turning = (has_turning && turning_error.is_empty()) || busy;
    let stopped = has_turning && !turning_error.is_empty() && !busy;
    let choices = array_of(&draft, "calendars");
    let chosen: Vec<Value> = choices
        .iter()
        .filter(|c| truthy(c.get("checkBusy")) || truthy(c.get("target")))
        .cloned()
        .collect();
    let chosen_accounts: Vec<Value> = array_value(&accounts)
        .iter()
        .filter(|a| {
            let id = js_string(a.get("id"));
            chosen.iter().any(|c| text_of(c, "connectionId") == id)
        })
        .cloned()
        .collect();
    let password_accounts: Vec<Value> = chosen_accounts
        .iter()
        .filter(|a| text_of(a, "kind") == "caldav")
        .map(|a| Value::String(text_of(a, "name").to_owned()))
        .collect();
    let has_target = chosen.iter().any(|c| truthy(c.get("target")));
    let checked_count = chosen
        .iter()
        .filter(|c| truthy(c.get("checkBusy")))
        .count();
    let next_enabled = match step {
        1 => slug_state == "free" || slug_state == "offline",
        2 => !chosen.is_empty() && has_target,
        _ => !offline,
    };
    let next_reason = if next_enabled {
        ""
    } else if step == 1 {
        "slug"
    } else if step == 3 {
        "offline"
    } else {
        "calendar"
    };
    to_json(json!({
        "step": step,
        "turning": turning,
        "stopped": stopped,
        "chosen": chosen,
        "chosenAccounts": chosen_accounts,
        "passwordAccounts": password_accounts,
        "checkedCount": checked_count,
        "hasTarget": has_target,
        "nextEnabled": next_enabled,
        "nextReason": next_reason
    }))
}

pub fn setup_next_enabled(step: i64, slug_state: &str, chosen_json: &str, offline: bool) -> String {
    let chosen = parse(chosen_json);
    let chosen = array_value(&chosen);
    let enabled = match step {
        1 => slug_state == "free" || slug_state == "offline",
        2 => !chosen.is_empty() && chosen.iter().any(|c| truthy(c.get("target"))),
        3 => !offline,
        _ => true,
    };
    let reason = if enabled {
        ""
    } else if step == 1 {
        "slug"
    } else if step == 3 {
        "offline"
    } else {
        "calendar"
    };
    to_json(json!({ "enabled": enabled, "reason": reason }))
}

pub fn setup_next_plan(step: i64, enabled: bool, turning: bool) -> String {
    if !enabled || turning {
        return to_json(json!({ "action": "none" }));
    }
    if step < 3 {
        to_json(json!({ "action": "go", "step": step + 1 }))
    } else {
        to_json(json!({ "action": "turnOn" }))
    }
}

pub fn setup_back_plan(step: i64, turning: bool) -> String {
    if turning {
        return to_json(json!({ "action": "none" }));
    }
    if step == 1 {
        to_json(json!({ "action": "finishLater" }))
    } else {
        to_json(json!({ "action": "go", "step": step - 1 }))
    }
}

pub fn setup_edit(draft_json: &str, fields_json: &str) -> String {
    to_json(merge_objects(&parse(draft_json), &parse(fields_json)))
}

pub fn setup_slug_start(slug: &str, offline: bool) -> String {
    let state = if offline {
        "offline"
    } else if slug.chars().count() < 3 {
        "short"
    } else {
        "pending"
    };
    to_json(json!({ "state": state }))
}

pub fn setup_slug_answer(answer_json: &str) -> String {
    let answer = parse(answer_json);
    let free = bool_of(&answer, "free");
    let suggestions = answer
        .get("suggestions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    to_json(json!({
        "state": if free { "free" } else { "taken" },
        "suggestions": suggestions
    }))
}

pub fn setup_slug_failed(field: &str) -> String {
    to_json(json!({
        "state": if field == "slug" { "invalid" } else { "offline" }
    }))
}

pub fn setup_turn_step_state(n: i64, at: i64, stopped: bool) -> String {
    let state = if n < at {
        "done"
    } else if n > at {
        "wait"
    } else if stopped {
        "warn"
    } else {
        "run"
    };
    to_json_string(state)
}

pub fn editor_fresh(id: &str, type_count: i64, schedule_id: &str) -> String {
    let position = type_count;
    let color = (type_count % 4 + 1).clamp(1, 4);
    to_json(json!({
        "id": id,
        "slug": "",
        "title": "",
        "description": "",
        "secret": false,
        "active": true,
        "kind": "standard",
        "position": position,
        "config": {
            "durations": [30],
            "defaultDuration": 30,
            "locations": [{ "kind": "meet" }],
            "scheduleId": schedule_id,
            "bufferBefore": 0,
            "bufferAfter": 0,
            "minNotice": 240,
            "horizon": { "kind": "rolling", "days": 60 },
            "maxPerDay": null,
            "maxPerWeek": null,
            "increment": 30,
            "questions": [],
            "allowGuests": true,
            "maxGuests": 10,
            "seats": 1,
            "showSeatsLeft": true,
            "requiresApproval": false,
            "changeNotice": 1440,
            "allowInviteeCancel": true,
            "allowInviteeReschedule": true,
            "redirectUrl": null,
            "passDetailsToRedirect": false,
            "confirmationNote": "",
            "reminders": [
                { "before": 1440, "to": "invitee" },
                { "before": 60, "to": "invitee" }
            ],
            "followup": null,
            "emails": {},
            "notifyHost": true,
            "color": color,
            "fixedSlots": null
        }
    }))
}

pub fn editor_dirty(draft_json: &str, original_json: &str) -> bool {
    parse(draft_json) != parse(original_json)
}

pub fn editor_clash(draft_json: &str, event_types_json: &str) -> String {
    let draft = parse(draft_json);
    let event_types = parse(event_types_json);
    let id = draft.get("id").cloned().unwrap_or(Value::Null);
    let slug = text_of(&draft, "slug");
    let found = array_value(&event_types)
        .iter()
        .find(|t| t.get("id").cloned().unwrap_or(Value::Null) != id && text_of(t, "slug") == slug);
    found.map(|t| to_json(t.clone())).unwrap_or_else(|| "null".into())
}

pub fn editor_set(draft_json: &str, fields_json: &str) -> String {
    to_json(merge_objects(&parse(draft_json), &parse(fields_json)))
}

pub fn editor_set_config(draft_json: &str, fields_json: &str) -> String {
    let draft = parse(draft_json);
    let config = draft
        .get("config")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let merged = merge_objects(&config, &parse(fields_json));
    to_json(merge_objects(&draft, &json!({ "config": merged })))
}

pub fn editor_before_plan(minutes: i64) -> String {
    if minutes % 60 == 0 {
        to_json(json!({ "unit": "hours", "value": minutes / 60 }))
    } else {
        to_json(json!({ "unit": "minutes", "value": minutes }))
    }
}

pub fn editor_title_change(draft_json: &str, saved: bool, text: &str) -> String {
    let draft = parse(draft_json);
    let follow = !saved && text_of(&draft, "slug") == clean_slug(text_of(&draft, "title"));
    let mut out = Map::new();
    out.insert("title".into(), Value::String(text.to_owned()));
    if follow {
        out.insert("slug".into(), Value::String(clean_slug(text)));
    }
    to_json(Value::Object(out))
}

pub fn editor_save_plan(
    draft_json: &str,
    dirty: bool,
    has_slug_error: bool,
    clash_json: &str,
) -> String {
    if !dirty && !has_slug_error {
        return to_json(json!({ "action": "noop" }));
    }
    let draft = parse(draft_json);
    let clash = parse(clash_json);
    let slug = text_of(&draft, "slug");
    if clash.is_object() || slug.is_empty() {
        let error_kind = if clash.is_object() { "clash" } else { "empty" };
        return to_json(json!({
            "action": "error",
            "errorKind": error_kind,
            "clashTitle": text_of(&clash, "title"),
            "tab": "basics"
        }));
    }
    let title = text_of(&draft, "title").trim().to_owned();
    let need_title = title.is_empty();
    let to_save = merge_objects(&draft, &json!({ "title": title }));
    to_json(json!({
        "action": "save",
        "eventType": to_save,
        "needTitle": need_title
    }))
}

pub fn editor_discard(original_json: &str) -> String {
    to_json(parse(original_json))
}

pub fn editor_refused(draft_id: &str, target: &str, field: &str, text: &str) -> String {
    if target != draft_id {
        return to_json(json!({ "apply": false }));
    }
    if field == "slug" {
        to_json(json!({
            "apply": true,
            "setSlugError": true,
            "slugError": text,
            "tab": "basics",
            "hasMessage": false,
            "message": ""
        }))
    } else {
        to_json(json!({
            "apply": true,
            "setSlugError": false,
            "slugError": "",
            "tab": "",
            "hasMessage": true,
            "message": text
        }))
    }
}

pub fn editor_active_toggle(
    original_json: &str,
    saved_json: &str,
    checked: bool,
) -> String {
    let original = merge_objects(&parse(original_json), &json!({ "active": checked }));
    let saved = parse(saved_json);
    let edit = if saved.is_object() {
        merge_objects(&saved, &json!({ "active": checked }))
    } else {
        Value::Null
    };
    to_json(json!({
        "original": original,
        "fields": { "active": checked },
        "edit": edit
    }))
}

pub fn editor_suggestions(title: &str, event_types_json: &str) -> String {
    let base = clean_slug(title);
    let base = if base.is_empty() { "meeting".into() } else { base };
    let words: Vec<&str> = base.split('-').collect();
    let first = words.iter().take(2).copied().collect::<Vec<_>>().join("-");
    let second = format!(
        "{}-{}",
        words.last().copied().unwrap_or(""),
        words.first().copied().unwrap_or("")
    );
    let tries = [first, second, format!("{base}-2"), format!("{base}-call")];
    let events = parse(event_types_json);
    let mut out: Vec<String> = Vec::new();
    for s in tries {
        if s.is_empty() || out.contains(&s) {
            continue;
        }
        let taken = array_value(&events)
            .iter()
            .any(|t| text_of(t, "slug") == s);
        if !taken {
            out.push(s);
        }
    }
    out.truncate(2);
    to_json(json!(out))
}

pub fn editor_question_submit(
    questions_json: &str,
    index: i64,
    label: &str,
    kind: &str,
    required: bool,
    new_id: &str,
) -> String {
    let label = label.trim();
    if label.is_empty() {
        return "null".into();
    }
    let questions = parse(questions_json);
    let mut list: Vec<Value> = array_value(&questions).to_vec();
    if index >= 0 && (index as usize) < list.len() {
        let existing = list[index as usize].clone();
        let id = existing
            .get("id")
            .cloned()
            .unwrap_or_else(|| Value::String(new_id.to_owned()));
        let fields = json!({ "id": id, "label": label, "kind": kind, "required": required });
        list[index as usize] = merge_objects(&existing, &fields);
    } else {
        list.push(json!({
            "id": new_id,
            "label": label,
            "kind": kind,
            "required": required
        }));
    }
    to_json(Value::Array(list))
}

pub fn editor_reminder_options(reminders_json: &str) -> String {
    let reminders = parse(reminders_json);
    let items = array_value(&reminders);
    let has = |minutes: i64| {
        items.iter().any(|r| {
            text_of(r, "to") == "invitee" && int_of(r, "before", -1) == minutes
        })
    };
    let out: Vec<Value> = [10_i64, 30, 60, 120, 1440, 2880]
        .into_iter()
        .filter(|m| !has(*m))
        .map(|m| json!(m))
        .collect();
    to_json(Value::Array(out))
}

pub fn editor_remove_reminder(reminders_json: &str, before: i64) -> String {
    let reminders = parse(reminders_json);
    let out: Vec<Value> = array_value(&reminders)
        .iter()
        .filter(|r| !(text_of(r, "to") == "invitee" && int_of(r, "before", -1) == before))
        .cloned()
        .collect();
    to_json(Value::Array(out))
}

pub fn editor_add_reminder(reminders_json: &str, minutes: i64) -> String {
    let reminders = parse(reminders_json);
    let mut list: Vec<Value> = array_value(&reminders).to_vec();
    list.push(json!({ "before": minutes, "to": "invitee" }));
    list.sort_by(|a, b| int_of(b, "before", 0).cmp(&int_of(a, "before", 0)));
    to_json(Value::Array(list))
}

pub fn editor_toggle_host_reminders(reminders_json: &str, on: bool) -> String {
    let reminders = parse(reminders_json);
    let invitee: Vec<Value> = array_value(&reminders)
        .iter()
        .filter(|r| text_of(r, "to") == "invitee")
        .cloned()
        .collect();
    let mut out = invitee.clone();
    if on {
        for r in &invitee {
            out.push(json!({ "before": r.get("before").cloned().unwrap_or(Value::Null), "to": "host" }));
        }
    }
    to_json(Value::Array(out))
}

pub fn editor_toggle_duration(config_json: &str, minutes: i64) -> String {
    let config = parse(config_json);
    let current = array_of(&config, "durations");
    let has = current
        .iter()
        .any(|d| number(d).is_some_and(|n| n.round() as i64 == minutes));
    let mut durations: Vec<i64> = current
        .iter()
        .filter_map(number)
        .map(|n| n.round() as i64)
        .collect();
    if has {
        durations.retain(|d| *d != minutes);
    } else {
        durations.push(minutes);
        durations.sort_unstable();
    }
    if durations.is_empty() {
        return "null".into();
    }
    let old_default = int_of(&config, "defaultDuration", durations[0]);
    let default = if durations.contains(&old_default) {
        old_default
    } else {
        durations[0]
    };
    to_json(json!({ "durations": durations, "defaultDuration": default }))
}

pub fn editor_location_set(locations_json: &str, index: i64, kind: &str) -> String {
    let locations = parse(locations_json);
    let mut list: Vec<Value> = array_value(&locations).to_vec();
    if index >= 0 && (index as usize) < list.len() {
        list[index as usize] = json!({ "kind": kind });
    }
    to_json(Value::Array(list))
}

pub fn editor_location_remove(locations_json: &str, index: i64) -> String {
    let locations = parse(locations_json);
    let mut list: Vec<Value> = array_value(&locations).to_vec();
    if index >= 0 && (index as usize) < list.len() {
        list.remove(index as usize);
    }
    to_json(Value::Array(list))
}

pub fn editor_location_add(locations_json: &str, kind: &str) -> String {
    let locations = parse(locations_json);
    let mut list: Vec<Value> = array_value(&locations).to_vec();
    list.push(json!({ "kind": kind }));
    to_json(Value::Array(list))
}

fn clone_weekly(weekly_json: &str) -> Vec<Vec<Value>> {
    let weekly = parse(weekly_json);
    let mut out: Vec<Vec<Value>> = Vec::new();
    for day in array_value(&weekly) {
        let ranges: Vec<Value> = array_value(day).iter().map(clone_value).collect();
        out.push(ranges);
    }
    out
}

fn weekly_to_json(week: Vec<Vec<Value>>) -> String {
    to_json(Value::Array(
        week.into_iter()
            .map(|ranges| Value::Array(ranges))
            .collect(),
    ))
}

pub fn hours_copy_week(weekly_json: &str) -> String {
    weekly_to_json(clone_weekly(weekly_json))
}

pub fn hours_week_times(weekly_json: &str) -> String {
    let weekly = parse(weekly_json);
    let mut out: Vec<i64> = Vec::new();
    for ranges in array_value(&weekly) {
        for range in array_value(ranges) {
            for edge in array_value(range).iter().take(2) {
                if let Some(n) = number(edge) {
                    out.push(n.round() as i64);
                }
            }
        }
    }
    to_json(json!(out))
}

pub fn hours_week_add_range(weekly_json: &str, day: i64) -> String {
    let mut week = clone_weekly(weekly_json);
    let idx = day.max(0) as usize;
    while week.len() <= idx {
        week.push(Vec::new());
    }
    let ranges = &mut week[idx];
    let next = if let Some(last) = ranges.last() {
        let last_end = last
            .as_array()
            .and_then(|r| r.get(1))
            .and_then(number)
            .map(|n| n.round() as i64)
            .unwrap_or(1020);
        vec![json!((last_end + 60).min(1230)), json!((last_end + 180).min(1320))]
    } else {
        vec![json!(540), json!(1020)]
    };
    ranges.push(Value::Array(next));
    weekly_to_json(week)
}

pub fn hours_week_remove_range(weekly_json: &str, day: i64, index: i64) -> String {
    let mut week = clone_weekly(weekly_json);
    if day >= 0 && (day as usize) < week.len() {
        let ranges = &mut week[day as usize];
        if index >= 0 && (index as usize) < ranges.len() {
            ranges.remove(index as usize);
        }
    }
    weekly_to_json(week)
}

pub fn hours_week_set_time(
    weekly_json: &str,
    day: i64,
    index: i64,
    edge: &str,
    minutes: i64,
) -> String {
    let mut week = clone_weekly(weekly_json);
    if day >= 0 && (day as usize) < week.len() {
        let ranges = &mut week[day as usize];
        if index >= 0 && (index as usize) < ranges.len() {
            if let Some(range) = ranges[index as usize].as_array_mut() {
                if range.len() < 2 {
                    while range.len() < 2 {
                        range.push(json!(0));
                    }
                }
                if edge == "start" {
                    range[0] = json!(minutes);
                } else {
                    range[1] = json!(minutes);
                }
            }
        }
    }
    weekly_to_json(week)
}

pub fn hours_week_set_range(
    weekly_json: &str,
    day: i64,
    index: i64,
    edge: &str,
    value: f64,
) -> String {
    let mut week = clone_weekly(weekly_json);
    if day < 0 || day as usize >= week.len() {
        return weekly_to_json(week);
    }
    let ranges = &mut week[day as usize];
    if index < 0 || index as usize >= ranges.len() {
        return weekly_to_json(week);
    }
    let Some(range) = ranges[index as usize].as_array_mut() else {
        return weekly_to_json(week);
    };
    if range.len() < 2 {
        return weekly_to_json(week);
    }
    let start = number(&range[0]).map(|n| n.round() as i64).unwrap_or(0);
    let end = number(&range[1]).map(|n| n.round() as i64).unwrap_or(0);
    let v = (value / 15.0).round() as i64 * 15;
    if edge == "start" {
        range[0] = json!(v.max(360).min(end - 30));
    } else {
        range[1] = json!(v.min(1320).max(start + 30));
    }
    weekly_to_json(week)
}

pub fn hours_week_add_day(weekly_json: &str, day: i64) -> String {
    let mut week = clone_weekly(weekly_json);
    let idx = day.max(0) as usize;
    while week.len() <= idx {
        week.push(Vec::new());
    }
    week[idx] = vec![json!([540, 1020])];
    weekly_to_json(week)
}

pub fn hours_week_key_delta(up: bool, shift: bool) -> i64 {
    let step = if shift { 60 } else { 15 };
    if up { -step } else { step }
}

pub fn hours_set_weekly(schedule_json: &str, weekly_json: &str) -> String {
    let schedule = parse(schedule_json);
    to_json(merge_objects(&schedule, &json!({ "weekly": parse(weekly_json) })))
}

pub fn hours_set_timezone(schedule_json: &str, timezone: &str) -> String {
    to_json(merge_objects(&parse(schedule_json), &json!({ "timezone": timezone })))
}

pub fn hours_override_add(schedule_json: &str, date: &str) -> String {
    let schedule = parse(schedule_json);
    let mut overrides = schedule
        .get("overrides")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    overrides.insert(date.to_owned(), json!([]));
    to_json(merge_objects(&schedule, &json!({ "overrides": overrides })))
}

pub fn hours_override_remove(schedule_json: &str, date: &str) -> String {
    let schedule = parse(schedule_json);
    let mut overrides = schedule
        .get("overrides")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    overrides.remove(date);
    to_json(merge_objects(&schedule, &json!({ "overrides": overrides })))
}

pub fn hours_time_options(edge: &str, other: i64) -> String {
    let mut out = Vec::new();
    let mut m = 360;
    while m <= 1320 {
        let disabled = if edge == "start" {
            m > other - 30
        } else {
            m < other + 30
        };
        out.push(json!({ "value": m, "disabled": disabled }));
        m += 15;
    }
    to_json(Value::Array(out))
}

fn sheet_choice_matches(choice: &Value, connection_id: &str, remote_id: &str) -> bool {
    text_of(choice, "connectionId") == connection_id && text_of(choice, "remoteId") == remote_id
}

pub fn calendars_accounts(accounts_json: &str, choices_json: &str) -> String {
    let accounts = parse(accounts_json);
    let choices = parse(choices_json);
    let choices = array_value(&choices);
    let out: Vec<Value> = array_value(&accounts)
        .iter()
        .filter(|a| {
            let id = js_string(a.get("id"));
            choices.iter().any(|c| text_of(c, "connectionId") == id)
        })
        .cloned()
        .collect();
    to_json(Value::Array(out))
}

pub fn calendars_target(choices_json: &str) -> String {
    let choices = parse(choices_json);
    let found = array_value(&choices).iter().find(|c| truthy(c.get("target")));
    found.map(|c| to_json(c.clone())).unwrap_or_else(|| "null".into())
}

pub fn calendars_set_checked(
    choices_json: &str,
    connection_id: &str,
    remote_id: &str,
    on: bool,
) -> String {
    let choices = parse(choices_json);
    let out: Vec<Value> = array_value(&choices)
        .iter()
        .map(|c| {
            if sheet_choice_matches(c, connection_id, remote_id) {
                let target = truthy(c.get("target"));
                merge_objects(c, &json!({ "checkBusy": on || target }))
            } else {
                clone_value(c)
            }
        })
        .collect();
    to_json(Value::Array(out))
}

pub fn calendars_set_target(choices_json: &str, key: &str) -> String {
    let choices = parse(choices_json);
    let out: Vec<Value> = array_value(&choices)
        .iter()
        .map(|c| {
            let target = format!(
                "{}/{}",
                text_of(c, "connectionId"),
                text_of(c, "remoteId")
            ) == key;
            let check_busy = truthy(c.get("checkBusy")) || target;
            merge_objects(c, &json!({ "target": target, "checkBusy": check_busy }))
        })
        .collect();
    to_json(Value::Array(out))
}

fn listed_calendar(choice: &Value, accounts: &Value) -> Option<Value> {
    let account_id = text_of(choice, "connectionId");
    let remote_id = text_of(choice, "remoteId");
    let account = array_value(accounts)
        .iter()
        .find(|a| js_string(a.get("id")) == account_id)?;
    let calendars = array_of(account, "calendars")
        .iter()
        .find(|c| text_of(c, "remoteId") == remote_id)?;
    Some(calendars.clone())
}

pub fn calendars_listed(choice_json: &str, accounts_json: &str) -> String {
    let choice = parse(choice_json);
    let accounts = parse(accounts_json);
    listed_calendar(&choice, &accounts)
        .map(to_json)
        .unwrap_or_else(|| "null".into())
}

pub fn calendars_meta(choice_json: &str, accounts_json: &str) -> String {
    let choice = parse(choice_json);
    let accounts = parse(accounts_json);
    let Some(calendar) = listed_calendar(&choice, &accounts) else {
        return to_json_string("");
    };
    let kind = if !truthy(calendar.get("writable")) {
        "readOnly"
    } else if truthy(calendar.get("primary")) {
        "primary"
    } else {
        ""
    };
    to_json_string(kind)
}

pub fn calendars_target_options(choices_json: &str, accounts_json: &str) -> String {
    let choices = parse(choices_json);
    let accounts = parse(accounts_json);
    let mut out = Vec::new();
    for choice in array_value(&choices) {
        let Some(calendar) = listed_calendar(choice, &accounts) else {
            continue;
        };
        if !truthy(calendar.get("writable")) {
            continue;
        }
        let connection_id = text_of(choice, "connectionId");
        let account = array_value(&accounts)
            .iter()
            .find(|a| js_string(a.get("id")) == connection_id);
        let tone = account.map(|a| int_of(a, "tone", 0)).unwrap_or(0);
        out.push(json!({
            "value": format!("{}/{}", connection_id, text_of(choice, "remoteId")),
            "label": text_of(choice, "name"),
            "hint": account.map(|a| text_of(a, "name")).unwrap_or(""),
            "account": tone
        }));
    }
    to_json(Value::Array(out))
}

pub fn calendars_target_hint(choices_json: &str, accounts_json: &str) -> String {
    let choices = parse(choices_json);
    let accounts = parse(accounts_json);
    let Some(target) = array_value(&choices).iter().find(|c| truthy(c.get("target"))) else {
        return to_json(json!({ "kind": "none", "name": "" }));
    };
    let connection_id = text_of(target, "connectionId");
    let account = array_value(&accounts)
        .iter()
        .find(|a| js_string(a.get("id")) == connection_id);
    match account {
        None => to_json(json!({ "kind": "none", "name": "" })),
        Some(a) => {
            let kind = if text_of(a, "kind") == "google" {
                "google"
            } else {
                "other"
            };
            to_json(json!({ "kind": kind, "name": text_of(a, "name") }))
        }
    }
}

fn active_event_types(event_types: &Value) -> Vec<Value> {
    array_value(event_types)
        .iter()
        .filter(|t| truthy(t.get("active")))
        .cloned()
        .collect()
}

pub fn share_active_types(event_types_json: &str) -> String {
    to_json(Value::Array(active_event_types(&parse(event_types_json))))
}

pub fn share_default_event_type(event_types_json: &str) -> String {
    let active = active_event_types(&parse(event_types_json));
    let id = active
        .first()
        .map(|t| text_of(t, "id"))
        .unwrap_or("");
    to_json_string(id)
}

pub fn share_days(answer_json: &str) -> String {
    let answer = parse(answer_json);
    let all = array_of(&answer, "days");
    let start = all
        .iter()
        .position(|d| !array_of(d, "slots").is_empty())
        .unwrap_or(0);
    let kept: Vec<&Value> = all[start..]
        .iter()
        .filter(|d| {
            !array_of(d, "slots").is_empty()
                || parse_date(text_of(d, "date"))
                    .map(|day| i32::from(weekday(day)) % 6 != 0)
                    .unwrap_or(true)
        })
        .take(5)
        .collect();
    let mut out = Vec::new();
    for day in kept {
        let mut spaced: Vec<Value> = Vec::new();
        let mut last_ms: Option<i64> = None;
        for slot in array_of(day, "slots") {
            let at = timestamp_ms(text_of(slot, "start"));
            let keep = match (spaced.is_empty(), at, last_ms) {
                (true, _, _) => true,
                (false, Some(at), Some(last)) => at - last >= 3_600_000,
                _ => false,
            };
            if keep {
                if let Some(at) = at {
                    last_ms = Some(at);
                }
                spaced.push(slot.clone());
            }
            if spaced.len() >= 5 {
                break;
            }
        }
        out.push(json!({ "date": day.get("date").cloned().unwrap_or(Value::Null), "slots": spaced }));
    }
    to_json(Value::Array(out))
}

fn picked_strings(picked: &Value) -> Vec<String> {
    array_value(picked)
        .iter()
        .map(|v| js_string(Some(v)))
        .collect()
}

pub fn share_toggle(picked_json: &str, start: &str, most: i64) -> String {
    let picked = parse(picked_json);
    let mut list = picked_strings(&picked);
    if list.iter().any(|s| s == start) {
        list.retain(|s| s != start);
    } else if (list.len() as i64) < most {
        list.push(start.to_owned());
        list.sort();
    }
    to_json(json!(list))
}

pub fn share_replace_plan(block_start: i64, block_length: i64, text: &str) -> String {
    let write = block_start >= 0;
    let length = text.encode_utf16().count() as i64;
    to_json(json!({
        "write": write,
        "start": block_start,
        "end": block_start + block_length,
        "blockLength": length
    }))
}

pub fn share_slot_state(picked_json: &str, start: &str, most: i64) -> String {
    let picked = parse(picked_json);
    let list = picked_strings(&picked);
    let on = list.iter().any(|s| s == start);
    let full = !on && (list.len() as i64) >= most;
    to_json(json!({ "on": on, "full": full }))
}

pub fn share_range_end(start: &str, length_minutes: i64) -> String {
    let end = timestamp_ms(start)
        .map(|ms| ms + length_minutes * 60_000)
        .unwrap_or_default();
    to_json(json!(end))
}

pub fn free_first_day(today: &str, weekly_json: &str) -> String {
    let weekly = parse(weekly_json);
    let Some(base) = parse_date(today) else {
        return today.to_owned();
    };
    for offset in 0..14 {
        let day = base + offset;
        let index = usize::from(weekday(day));
        let ranges = weekly.get(index).map(array_value).unwrap_or(&[]);
        if !ranges.is_empty() {
            return iso_date(day);
        }
    }
    today.to_owned()
}

pub fn free_shift_day(day: &str, weekly_json: &str, by: i32) -> String {
    let weekly = parse(weekly_json);
    let Some(base) = parse_date(day) else {
        return day.to_owned();
    };
    let mut current = base;
    for _ in 0..14 {
        current += by;
        let index = usize::from(weekday(current));
        let ranges = weekly.get(index).map(array_value).unwrap_or(&[]);
        if !ranges.is_empty() {
            break;
        }
    }
    iso_date(current)
}

fn free_choices_has(choices: &Value, busy: &Value, require_checked: bool) -> bool {
    let account = js_string(busy.get("account"));
    let remote = text_of(busy, "remoteId");
    array_value(choices).iter().any(|c| {
        text_of(c, "connectionId") == account
            && text_of(c, "remoteId") == remote
            && (!require_checked || truthy(c.get("checkBusy")))
    })
}

pub fn free_checked(busy_json: &str, choices_json: &str) -> bool {
    let busy = parse(busy_json);
    let choices = parse(choices_json);
    free_choices_has(&choices, &busy, true)
}

pub fn free_listed(busy_json: &str, choices_json: &str) -> bool {
    let busy = parse(busy_json);
    let choices = parse(choices_json);
    free_choices_has(&choices, &busy, false)
}

pub fn free_plan(
    day: &str,
    weekly_json: &str,
    busy_json: &str,
    choices_json: &str,
) -> String {
    let weekly = parse(weekly_json);
    let busy = parse(busy_json);
    let choices = parse(choices_json);
    let weekday_index = parse_date(day).map(|d| usize::from(weekday(d))).unwrap_or(0);
    let hours: Vec<Value> = weekly
        .get(weekday_index)
        .map(array_value)
        .unwrap_or(&[])
        .to_vec();
    let mut hours_start = 540_i64;
    let mut hours_end = 1020_i64;
    if !hours.is_empty() {
        let starts: Vec<i64> = hours
            .iter()
            .filter_map(|r| array_value(r).first().and_then(number))
            .map(|n| n.round() as i64)
            .collect();
        let ends: Vec<i64> = hours
            .iter()
            .filter_map(|r| array_value(r).get(1).and_then(number))
            .map(|n| n.round() as i64)
            .collect();
        if !starts.is_empty() {
            hours_start = *starts.iter().min().unwrap_or(&540);
        }
        if !ends.is_empty() {
            hours_end = *ends.iter().max().unwrap_or(&1020);
        }
    }
    let from = (hours_start - 60).max(0);
    let to = (hours_end + 60).min(1440);
    let mut edges: Vec<i64> = vec![hours_start, hours_end];
    let busy_items = array_value(&busy);
    for b in busy_items {
        for key in ["start", "end"] {
            if let Some(x) = b.get(key).and_then(number).map(|n| n.round() as i64) {
                if x > hours_start && x < hours_end && !edges.contains(&x) {
                    edges.push(x);
                }
            }
        }
    }
    edges.sort_unstable();
    let on: Vec<&Value> = busy_items
        .iter()
        .filter(|b| free_choices_has(&choices, b, true))
        .collect();
    let in_hours = |a: i64, b: i64| {
        hours.iter().any(|r| {
            let range = array_value(r);
            let rs = range.first().and_then(number).map(|n| n.round() as i64).unwrap_or(0);
            let re = range.get(1).and_then(number).map(|n| n.round() as i64).unwrap_or(0);
            a >= rs && b <= re
        })
    };
    let mut raw: Vec<(i64, i64, bool)> = Vec::new();
    for i in 0..edges.len().saturating_sub(1) {
        let a = edges[i];
        let b = edges[i + 1];
        let is_busy = !in_hours(a, b)
            || on.iter().any(|x| {
                let xs = x.get("start").and_then(number).unwrap_or(0.0);
                let xe = x.get("end").and_then(number).unwrap_or(0.0);
                xs < b as f64 && xe > a as f64
            });
        raw.push((a, b, is_busy));
    }
    let mut i = 0;
    while i < raw.len() {
        if raw[i].2 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < raw.len() && !raw[j + 1].2 {
            j += 1;
        }
        if raw[j].1 - raw[i].0 < 30 {
            for item in &mut raw[i..=j] {
                item.2 = true;
            }
        }
        i = j + 1;
    }
    let mut pieces = Vec::new();
    for idx in 0..raw.len() {
        let (a, b, is_busy) = raw[idx];
        let join_left = !is_busy && idx > 0 && !raw[idx - 1].2;
        let join_right = !is_busy && idx + 1 < raw.len() && !raw[idx + 1].2;
        pieces.push(json!({
            "a": a,
            "b": b,
            "busy": is_busy,
            "joinLeft": join_left,
            "joinRight": join_right
        }));
    }
    let mut stretches: Vec<Vec<i64>> = Vec::new();
    for (a, b, is_busy) in &raw {
        if *is_busy {
            continue;
        }
        if let Some(last) = stretches.last_mut() {
            if *last.last().unwrap_or(&0) == *a {
                last[1] = *b;
                continue;
            }
        }
        stretches.push(vec![*a, *b]);
    }
    let free_minutes: i64 = stretches.iter().map(|s| s[1] - s[0]).sum();
    let hour_minutes: i64 = hours
        .iter()
        .map(|r| {
            let range = array_value(r);
            let a = range.first().and_then(number).unwrap_or(0.0);
            let b = range.get(1).and_then(number).unwrap_or(0.0);
            (b - a).round() as i64
        })
        .sum();
    to_json(json!({
        "hours": hours,
        "hoursStart": hours_start,
        "hoursEnd": hours_end,
        "from": from,
        "to": to,
        "pieces": pieces,
        "stretches": stretches,
        "freeMinutes": free_minutes,
        "hourMinutes": hour_minutes
    }))
}

pub fn free_hours_text(minutes: i64) -> String {
    if minutes % 60 == 0 {
        return (minutes / 60).to_string();
    }
    let tenths = ((minutes as f64 / 60.0) * 10.0).round() as i64;
    format!("{}.{}", tenths / 10, tenths % 10)
}

pub fn free_blocks(busy_json: &str, account: &str, choices_json: &str) -> String {
    let busy = parse(busy_json);
    let choices = parse(choices_json);
    let out: Vec<Value> = array_value(&busy)
        .iter()
        .filter(|b| js_string(b.get("account")) == account && free_choices_has(&choices, b, false))
        .cloned()
        .collect();
    to_json(Value::Array(out))
}

pub fn list_merge_rows(
    view: &str,
    answer_json: &str,
    pending_json: &str,
    search: &str,
    event_type: &str,
) -> String {
    let answer = parse(answer_json);
    let bookings = array_of(&answer, "bookings");
    let rows: Vec<Value> = if view == "upcoming" && search.is_empty() && event_type.is_empty() {
        let pending = parse(pending_json);
        let mut merged: Vec<Value> = bookings.to_vec();
        merged.extend(array_value(&pending).iter().cloned());
        merged.sort_by(|a, b| text_of(a, "start").cmp(text_of(b, "start")));
        merged
    } else {
        bookings.to_vec()
    };
    to_json(Value::Array(rows))
}

pub fn list_insert_booking(rows_json: &str, booking_json: &str) -> String {
    let rows = parse(rows_json);
    let booking = parse(booking_json);
    let mut list: Vec<Value> = array_value(&rows).to_vec();
    let exists = list
        .iter()
        .any(|b| b.get("id") == booking.get("id"));
    if !exists {
        list.insert(0, booking);
    }
    to_json(Value::Array(list))
}

pub fn list_has_pending(pending_count: i64, view: &str) -> bool {
    pending_count > 0 || view == "pending"
}

pub fn list_day_kind(date: &str, today: &str) -> String {
    let (Some(date), Some(today)) = (parse_date(date), parse_date(today)) else {
        return to_json_string("other");
    };
    let days = date - today;
    let kind = if days == 0 {
        "today"
    } else if days == 1 {
        "tomorrow"
    } else {
        "other"
    };
    to_json_string(kind)
}

pub fn action_first(name: &str) -> String {
    to_json_string(name.split(' ').next().unwrap_or(""))
}

pub fn action_length(start: &str, end: &str) -> i64 {
    let start = timestamp_ms(start);
    let end = timestamp_ms(end);
    match (start, end) {
        (Some(a), Some(b)) => {
            let minutes = ((b - a) as f64 / 60_000.0).round() as i64;
            if minutes == 0 { 30 } else { minutes }
        }
        _ => 30,
    }
}

pub fn action_confirm_plan(
    mode: &str,
    booking_id: &str,
    picked: &str,
    message: &str,
    busy: bool,
) -> String {
    if busy {
        return to_json(json!({ "run": false }));
    }
    if mode == "move" {
        if picked.is_empty() {
            return to_json(json!({ "run": false }));
        }
        return to_json(json!({
            "run": true,
            "op": "act",
            "args": { "id": booking_id, "action": "reschedule", "value": picked }
        }));
    }
    let action = if mode == "ask" { "ask" } else { "cancel" };
    to_json(json!({
        "run": true,
        "op": "act",
        "args": { "id": booking_id, "action": action, "value": message.trim() }
    }))
}

pub fn action_move_days(answer_json: &str, booking_start: &str) -> String {
    let answer = parse(answer_json);
    let days = array_of(&answer, "days");
    let mut out = Vec::new();
    for day in days {
        let slots = array_of(day, "slots");
        if slots.is_empty() {
            continue;
        }
        let mut spaced: Vec<Value> = Vec::new();
        let mut last_ms: Option<i64> = None;
        for slot in slots {
            let start = text_of(slot, "start");
            if start == booking_start {
                continue;
            }
            let at = timestamp_ms(start);
            let keep = match (spaced.is_empty(), at, last_ms) {
                (true, _, _) => true,
                (false, Some(at), Some(last)) => at - last >= 3_600_000,
                _ => false,
            };
            if keep {
                if let Some(at) = at {
                    last_ms = Some(at);
                }
                spaced.push(slot.clone());
            }
            if spaced.len() >= 3 {
                break;
            }
        }
        out.push(json!({
            "date": day.get("date").cloned().unwrap_or(Value::Null),
            "slots": spaced
        }));
        if out.len() >= 3 {
            break;
        }
    }
    to_json(Value::Array(out))
}

pub fn compose_menu(turned_on: bool, event_types_json: &str) -> String {
    let active = active_event_types(&parse(event_types_json));
    let single = active
        .first()
        .map(|t| text_of(t, "id"))
        .unwrap_or("");
    to_json(json!({
        "kind": if turned_on { "on" } else { "off" },
        "linkEnabled": !active.is_empty(),
        "singleUseType": single,
        "activeTypes": active
    }))
}

fn arg(args: &Value, key: &str) -> Value {
    args.get(key).cloned().unwrap_or(Value::Null)
}

fn json_text(args: &Value, key: &str) -> String {
    to_json(arg(args, key))
}

fn text_arg(args: &Value, key: &str) -> String {
    text_value(args.get(key))
}

fn int_arg(args: &Value, key: &str) -> i64 {
    args.get(key)
        .and_then(number)
        .map(|n| n.round() as i64)
        .unwrap_or(0)
}

fn bool_arg(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The single JSON-in/JSON-out entry the cxx-qt bridge calls.
pub fn dispatch(op: &str, args_json: &str) -> String {
    let args = parse(args_json);
    match op {
        "kit.shortUrl" => to_json_string(&short_url(&text_arg(&args, "url"))),
        "kit.initials" => to_json_string(&initials(&text_arg(&args, "name"))),
        "kit.bookingMatch" => booking_match(
            &json_text(&args, "event"),
            &json_text(&args, "candidates"),
        ),
        "kit.mailOffline" => to_json(json!(mail_offline(
            &text_arg(&args, "offline"),
            &text_arg(&args, "accounts")
        ))),
        "kit.offline" => to_json(json!(offline(
            bool_arg(&args, "snapshotOffline"),
            &text_arg(&args, "reach"),
            bool_arg(&args, "mailOffline")
        ))),
        "kit.paused" => to_json(json!(paused(
            bool_arg(&args, "turnedOn"),
            &json_text(&args, "calendars"),
            &json_text(&args, "connections")
        ))),
        "kit.brokenConnection" => broken_connection(&json_text(&args, "connections")),
        "slug.clean" => to_json_string(&clean_slug(&text_arg(&args, "text"))),
        "zone.name" => to_json_string(&zone_name(&text_arg(&args, "zone"))),
        "zone.offset" => to_json_string(&zone_offset(
            &text_arg(&args, "zone"),
            &text_arg(&args, "computerZone"),
            int_arg(&args, "minutes") as i32,
        )),
        "zone.label" => to_json_string(&zone_label(
            &text_arg(&args, "zone"),
            &text_arg(&args, "computerZone"),
            int_arg(&args, "minutes") as i32,
        )),
        "date.addDays" => to_json_string(&date_add(
            &text_arg(&args, "date"),
            int_arg(&args, "days") as i32,
        )),
        "date.weekday" => to_json(json!(date_weekday(&text_arg(&args, "date")))),
        "setup.plan" => setup_plan(
            &json_text(&args, "draft"),
            &json_text(&args, "accounts"),
            bool_arg(&args, "offline"),
            &json_text(&args, "turning"),
            bool_arg(&args, "busy"),
            &text_arg(&args, "slugState"),
        ),
        "setup.nextEnabled" => setup_next_enabled(
            int_arg(&args, "step"),
            &text_arg(&args, "slugState"),
            &json_text(&args, "chosen"),
            bool_arg(&args, "offline"),
        ),
        "setup.nextPlan" => setup_next_plan(
            int_arg(&args, "step"),
            bool_arg(&args, "enabled"),
            bool_arg(&args, "turning"),
        ),
        "setup.backPlan" => setup_back_plan(int_arg(&args, "step"), bool_arg(&args, "turning")),
        "setup.edit" => setup_edit(&json_text(&args, "draft"), &json_text(&args, "fields")),
        "setup.slugStart" => setup_slug_start(&text_arg(&args, "slug"), bool_arg(&args, "offline")),
        "setup.slugAnswer" => setup_slug_answer(&json_text(&args, "answer")),
        "setup.slugFailed" => setup_slug_failed(&text_arg(&args, "field")),
        "setup.turnStepState" => setup_turn_step_state(
            int_arg(&args, "n"),
            int_arg(&args, "at"),
            bool_arg(&args, "stopped"),
        ),
        "editor.fresh" => editor_fresh(
            &text_arg(&args, "id"),
            int_arg(&args, "typeCount"),
            &text_arg(&args, "scheduleId"),
        ),
        "editor.dirty" => to_json(json!(editor_dirty(
            &json_text(&args, "draft"),
            &json_text(&args, "original")
        ))),
        "editor.clash" => editor_clash(
            &json_text(&args, "draft"),
            &json_text(&args, "eventTypes"),
        ),
        "editor.set" => editor_set(&json_text(&args, "draft"), &json_text(&args, "fields")),
        "editor.setConfig" => editor_set_config(
            &json_text(&args, "draft"),
            &json_text(&args, "fields"),
        ),
        "editor.beforePlan" => editor_before_plan(int_arg(&args, "minutes")),
        "editor.titleChange" => editor_title_change(
            &json_text(&args, "draft"),
            bool_arg(&args, "saved"),
            &text_arg(&args, "text"),
        ),
        "editor.savePlan" => editor_save_plan(
            &json_text(&args, "draft"),
            bool_arg(&args, "dirty"),
            bool_arg(&args, "hasSlugError"),
            &json_text(&args, "clash"),
        ),
        "editor.discard" => editor_discard(&json_text(&args, "original")),
        "editor.refused" => editor_refused(
            &text_arg(&args, "draftId"),
            &text_arg(&args, "target"),
            &text_arg(&args, "field"),
            &text_arg(&args, "text"),
        ),
        "editor.activeToggle" => editor_active_toggle(
            &json_text(&args, "original"),
            &json_text(&args, "saved"),
            bool_arg(&args, "checked"),
        ),
        "editor.suggestions" => editor_suggestions(
            &text_arg(&args, "title"),
            &json_text(&args, "eventTypes"),
        ),
        "editor.questionSubmit" => editor_question_submit(
            &json_text(&args, "questions"),
            int_arg(&args, "index"),
            &text_arg(&args, "label"),
            &text_arg(&args, "kind"),
            bool_arg(&args, "required"),
            &text_arg(&args, "newId"),
        ),
        "editor.reminderOptions" => editor_reminder_options(&json_text(&args, "reminders")),
        "editor.removeReminder" => {
            editor_remove_reminder(&json_text(&args, "reminders"), int_arg(&args, "before"))
        }
        "editor.addReminder" => {
            editor_add_reminder(&json_text(&args, "reminders"), int_arg(&args, "minutes"))
        }
        "editor.toggleHostReminders" => editor_toggle_host_reminders(
            &json_text(&args, "reminders"),
            bool_arg(&args, "on"),
        ),
        "editor.toggleDuration" => {
            editor_toggle_duration(&json_text(&args, "config"), int_arg(&args, "minutes"))
        }
        "editor.locationSet" => editor_location_set(
            &json_text(&args, "locations"),
            int_arg(&args, "index"),
            &text_arg(&args, "kind"),
        ),
        "editor.locationRemove" => {
            editor_location_remove(&json_text(&args, "locations"), int_arg(&args, "index"))
        }
        "editor.locationAdd" => {
            editor_location_add(&json_text(&args, "locations"), &text_arg(&args, "kind"))
        }
        "hours.copyWeek" => hours_copy_week(&json_text(&args, "weekly")),
        "hours.weekTimes" => hours_week_times(&json_text(&args, "weekly")),
        "hours.weekAddRange" => {
            hours_week_add_range(&json_text(&args, "weekly"), int_arg(&args, "day"))
        }
        "hours.weekRemoveRange" => hours_week_remove_range(
            &json_text(&args, "weekly"),
            int_arg(&args, "day"),
            int_arg(&args, "index"),
        ),
        "hours.weekSetTime" => hours_week_set_time(
            &json_text(&args, "weekly"),
            int_arg(&args, "day"),
            int_arg(&args, "index"),
            &text_arg(&args, "edge"),
            int_arg(&args, "minutes"),
        ),
        "hours.weekSetRange" => hours_week_set_range(
            &json_text(&args, "weekly"),
            int_arg(&args, "day"),
            int_arg(&args, "index"),
            &text_arg(&args, "edge"),
            args.get("value").and_then(number).unwrap_or(0.0),
        ),
        "hours.weekAddDay" => {
            hours_week_add_day(&json_text(&args, "weekly"), int_arg(&args, "day"))
        }
        "hours.weekKeyDelta" => to_json(json!(hours_week_key_delta(
            bool_arg(&args, "up"),
            bool_arg(&args, "shift")
        ))),
        "hours.setWeekly" => {
            hours_set_weekly(&json_text(&args, "schedule"), &json_text(&args, "weekly"))
        }
        "hours.setTimezone" => {
            hours_set_timezone(&json_text(&args, "schedule"), &text_arg(&args, "timezone"))
        }
        "hours.overrideAdd" => {
            hours_override_add(&json_text(&args, "schedule"), &text_arg(&args, "date"))
        }
        "hours.overrideRemove" => {
            hours_override_remove(&json_text(&args, "schedule"), &text_arg(&args, "date"))
        }
        "hours.timeOptions" => {
            hours_time_options(&text_arg(&args, "edge"), int_arg(&args, "other"))
        }
        "calendars.accounts" => {
            calendars_accounts(&json_text(&args, "accounts"), &json_text(&args, "choices"))
        }
        "calendars.target" => calendars_target(&json_text(&args, "choices")),
        "calendars.setChecked" => calendars_set_checked(
            &json_text(&args, "choices"),
            &text_arg(&args, "connectionId"),
            &text_arg(&args, "remoteId"),
            bool_arg(&args, "on"),
        ),
        "calendars.setTarget" => {
            calendars_set_target(&json_text(&args, "choices"), &text_arg(&args, "key"))
        }
        "calendars.listed" => calendars_listed(
            &json_text(&args, "choice"),
            &json_text(&args, "accounts"),
        ),
        "calendars.meta" => calendars_meta(
            &json_text(&args, "choice"),
            &json_text(&args, "accounts"),
        ),
        "calendars.targetOptions" => calendars_target_options(
            &json_text(&args, "choices"),
            &json_text(&args, "accounts"),
        ),
        "calendars.targetHint" => calendars_target_hint(
            &json_text(&args, "choices"),
            &json_text(&args, "accounts"),
        ),
        "share.activeTypes" => share_active_types(&json_text(&args, "eventTypes")),
        "share.defaultEventType" => share_default_event_type(&json_text(&args, "eventTypes")),
        "share.days" => share_days(&json_text(&args, "answer")),
        "share.toggle" => {
            share_toggle(&json_text(&args, "picked"), &text_arg(&args, "start"), int_arg(&args, "most"))
        }
        "share.replacePlan" => share_replace_plan(
            int_arg(&args, "blockStart"),
            int_arg(&args, "blockLength"),
            &text_arg(&args, "text"),
        ),
        "share.slotState" => share_slot_state(
            &json_text(&args, "picked"),
            &text_arg(&args, "start"),
            int_arg(&args, "most"),
        ),
        "share.rangeEnd" => {
            share_range_end(&text_arg(&args, "start"), int_arg(&args, "minutes"))
        }
        "free.firstDay" => {
            to_json_string(&free_first_day(&text_arg(&args, "today"), &json_text(&args, "weekly")))
        }
        "free.shiftDay" => to_json_string(&free_shift_day(
            &text_arg(&args, "day"),
            &json_text(&args, "weekly"),
            int_arg(&args, "by") as i32,
        )),
        "free.plan" => free_plan(
            &text_arg(&args, "day"),
            &json_text(&args, "weekly"),
            &json_text(&args, "busy"),
            &json_text(&args, "choices"),
        ),
        "free.checked" => to_json(json!(free_checked(
            &json_text(&args, "b"),
            &json_text(&args, "choices")
        ))),
        "free.listed" => to_json(json!(free_listed(
            &json_text(&args, "b"),
            &json_text(&args, "choices")
        ))),
        "free.accounts" => {
            calendars_accounts(&json_text(&args, "accounts"), &json_text(&args, "choices"))
        }
        "free.blocks" => free_blocks(
            &json_text(&args, "busy"),
            &text_arg(&args, "account"),
            &json_text(&args, "choices"),
        ),
        "free.hoursText" => to_json_string(&free_hours_text(int_arg(&args, "minutes"))),
        "list.mergeRows" => list_merge_rows(
            &text_arg(&args, "view"),
            &json_text(&args, "answer"),
            &json_text(&args, "pending"),
            &text_arg(&args, "search"),
            &text_arg(&args, "eventType"),
        ),
        "list.insertBooking" => list_insert_booking(
            &json_text(&args, "rows"),
            &json_text(&args, "booking"),
        ),
        "list.hasPending" => to_json(json!(list_has_pending(
            int_arg(&args, "pending"),
            &text_arg(&args, "view")
        ))),
        "list.dayKind" => list_day_kind(&text_arg(&args, "date"), &text_arg(&args, "today")),
        "action.first" => action_first(&text_arg(&args, "name")),
        "action.length" => to_json(json!(action_length(
            &text_arg(&args, "start"),
            &text_arg(&args, "end")
        ))),
        "action.confirmPlan" => action_confirm_plan(
            &text_arg(&args, "mode"),
            &text_arg(&args, "id"),
            &text_arg(&args, "picked"),
            &text_arg(&args, "message"),
            bool_arg(&args, "busy"),
        ),
        "action.moveDays" => action_move_days(
            &json_text(&args, "answer"),
            &text_arg(&args, "bookingStart"),
        ),
        "compose.menu" => compose_menu(
            bool_arg(&args, "turnedOn"),
            &json_text(&args, "eventTypes"),
        ),
        _ => "null".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_of(text: &str) -> Value {
        serde_json::from_str(text).unwrap_or(Value::Null)
    }

    #[test]
    fn booking_slug_clean_matches_qml_rules() {
        assert_eq!(clean_slug("  Meet Me  "), "-meet-me-");
        assert_eq!(clean_slug("Meet Me"), "meet-me");
        assert_eq!(clean_slug("Héllo!! World__2"), "hllo-world2");
        assert_eq!(clean_slug("a---b"), "a-b");
        assert_eq!(clean_slug(&"x".repeat(60)).len(), 40);
    }

    #[test]
    fn booking_zone_offsets_and_names() {
        assert_eq!(zone_name("Europe/Berlin"), "Berlin");
        assert_eq!(zone_name("America/New_York"), "New York");
        assert_eq!(zone_offset("Europe/Berlin", "Europe/Berlin", 60), "UTC+1");
        assert_eq!(zone_offset("Europe/Berlin", "Europe/Berlin", -210), "UTC−3:30");
        assert_eq!(zone_offset("Europe/Lisbon", "Europe/Berlin", 60), "");
        assert_eq!(
            zone_label("Europe/Berlin", "Europe/Berlin", 60),
            "Berlin, UTC+1"
        );
        assert_eq!(zone_label("Europe/Lisbon", "Europe/Berlin", 60), "Lisbon");
    }

    #[test]
    fn booking_match_uses_times_and_guest_email() {
        let candidates = r#"[{"id":"b1","email":"other@example.com"},{"id":"b2","email":"Sam@Example.com"}]"#;
        let event = r#"{"allDay":false,"guests":[{"email":"sam@example.com"}]}"#;
        let found = json_of(&booking_match(event, candidates));
        assert_eq!(found["id"], "b2");
        let all_day = r#"{"allDay":true,"guests":[{"email":"sam@example.com"}]}"#;
        assert_eq!(booking_match(all_day, candidates), "null");
    }

    #[test]
    fn booking_kit_offline_and_paused() {
        assert!(mail_offline(r#"[1,2]"#, r#"[1,2]"#));
        assert!(!mail_offline(r#"[1]"#, r#"[1,2]"#));
        assert!(!mail_offline("[]", "[]"));
        assert!(offline(false, "unreachable", true));
        assert!(!offline(false, "unreachable", false));
        let calendars = r#"[{"target":true,"connectionId":"a"}]"#;
        assert!(!paused(true, calendars, r#"[{"id":"a"}]"#));
        assert!(paused(true, calendars, r#"[{"id":"b"}]"#));
        assert!(!paused(false, calendars, r#"[{"id":"b"}]"#));
        let broken = json_of(&broken_connection(
            r#"[{"id":"a","status":"ok"},{"id":"b","status":"error"}]"#,
        ));
        assert_eq!(broken["id"], "b");
    }

    #[test]
    fn booking_setup_plan_and_navigation() {
        let draft = r#"{"step":9,"calendars":[{"connectionId":"7","checkBusy":true,"target":true},{"connectionId":"3"}]}"#;
        let accounts = r#"[{"id":7,"name":"Work","kind":"caldav"},{"id":3,"name":"Home","kind":"google"}]"#;
        let plan = json_of(&setup_plan(draft, accounts, false, "null", false, "free"));
        assert_eq!(plan["step"], 3);
        assert_eq!(plan["chosen"].as_array().unwrap().len(), 1);
        assert_eq!(plan["chosenAccounts"][0]["name"], "Work");
        assert_eq!(plan["passwordAccounts"][0], "Work");
        assert_eq!(plan["nextEnabled"], true);

        let wait = json_of(&setup_next_enabled(1, "taken", "[]", false));
        assert_eq!(wait["enabled"], false);
        assert_eq!(wait["reason"], "slug");
        let free = json_of(&setup_next_enabled(1, "free", "[]", false));
        assert_eq!(free["enabled"], true);
        let step2 = json_of(&setup_next_enabled(2, "free", r#"[{"checkBusy":true}]"#, false));
        assert_eq!(step2["enabled"], false);
        let offline_step = json_of(&setup_next_enabled(3, "free", "[]", true));
        assert_eq!(offline_step["reason"], "offline");

        assert_eq!(json_of(&setup_next_plan(2, true, false))["step"], 3);
        assert_eq!(json_of(&setup_next_plan(3, true, false))["action"], "turnOn");
        assert_eq!(json_of(&setup_next_plan(3, false, false))["action"], "none");
        assert_eq!(json_of(&setup_next_plan(2, true, true))["action"], "none");
        assert_eq!(json_of(&setup_back_plan(1, false))["action"], "finishLater");
        assert_eq!(json_of(&setup_back_plan(3, false))["step"], 2);
        assert_eq!(json_of(&setup_back_plan(2, true))["action"], "none");
    }

    #[test]
    fn booking_setup_slug_states_and_turn_steps() {
        assert_eq!(json_of(&setup_slug_start("ab", false))["state"], "short");
        assert_eq!(json_of(&setup_slug_start("abc", true))["state"], "offline");
        assert_eq!(json_of(&setup_slug_start("abc", false))["state"], "pending");
        let answer = json_of(&setup_slug_answer(r#"{"free":false,"suggestions":["sam-2"]}"#));
        assert_eq!(answer["state"], "taken");
        assert_eq!(answer["suggestions"][0], "sam-2");
        assert_eq!(json_of(&setup_slug_failed("slug"))["state"], "invalid");
        assert_eq!(json_of(&setup_slug_failed("other"))["state"], "offline");
        assert_eq!(setup_turn_step_state(1, 2, false), "\"done\"");
        assert_eq!(setup_turn_step_state(2, 2, true), "\"warn\"");
        assert_eq!(setup_turn_step_state(3, 2, false), "\"wait\"");
        assert_eq!(setup_turn_step_state(2, 2, false), "\"run\"");
    }

    #[test]
    fn booking_editor_fresh_and_edit_plans() {
        let fresh = json_of(&editor_fresh("et1", 2, "s1"));
        assert_eq!(fresh["id"], "et1");
        assert_eq!(fresh["position"], 2);
        assert_eq!(fresh["config"]["scheduleId"], "s1");
        assert_eq!(fresh["config"]["color"], 3);
        assert_eq!(fresh["config"]["reminders"].as_array().unwrap().len(), 2);

        let draft = r#"{"id":"et1","slug":"","title":""}"#;
        let change = json_of(&editor_title_change(draft, false, "Intro"));
        assert_eq!(change["title"], "Intro");
        assert_eq!(change["slug"], "intro");
        let changed_title = json_of(&editor_title_change(
            r#"{"id":"et1","slug":"meet-me","title":"Meet Me"}"#,
            false,
            "Meet Me 2",
        ));
        assert_eq!(changed_title["slug"], "meet-me-2");
        let edited = r#"{"id":"et1","slug":"intro","title":"Intro"}"#;
        let changed = json_of(&editor_title_change(edited, false, "Chat"));
        assert_eq!(changed["slug"], "chat");
        let saved = json_of(&editor_title_change(edited, true, "Chat"));
        assert!(saved.get("slug").is_none());

        let set = json_of(&editor_set(draft, r#"{"slug":"x"}"#));
        assert_eq!(set["slug"], "x");
        let config = json_of(&editor_set_config(
            r#"{"config":{"increment":30,"color":1}}"#,
            r#"{"increment":60}"#,
        ));
        assert_eq!(config["config"]["increment"], 60);
        assert_eq!(config["config"]["color"], 1);
    }

    #[test]
    fn booking_editor_save_discard_and_refused_plans() {
        let draft = r#"{"id":"et1","slug":"quick-chat","title":"  Quick chat  "}"#;
        let noop = json_of(&editor_save_plan(draft, false, false, "null"));
        assert_eq!(noop["action"], "noop");
        let saved = json_of(&editor_save_plan(draft, true, false, "null"));
        assert_eq!(saved["action"], "save");
        assert_eq!(saved["eventType"]["title"], "Quick chat");
        assert_eq!(saved["needTitle"], false);
        let untitled = json_of(&editor_save_plan(
            r#"{"id":"et1","slug":"x","title":"   "}"#,
            true,
            false,
            "null",
        ));
        assert_eq!(untitled["needTitle"], true);
        let clash = json_of(&editor_save_plan(
            draft,
            true,
            false,
            r#"{"id":"et2","title":"Intro call"}"#,
        ));
        assert_eq!(clash["action"], "error");
        assert_eq!(clash["errorKind"], "clash");
        assert_eq!(clash["clashTitle"], "Intro call");
        let empty = json_of(&editor_save_plan(
            r#"{"id":"et1","slug":"","title":"X"}"#,
            true,
            false,
            "null",
        ));
        assert_eq!(empty["errorKind"], "empty");
        assert_eq!(json_of(&editor_clash(draft, r#"[{"id":"et2","slug":"quick-chat"}]"#))["id"], "et2");
        assert_eq!(editor_clash(draft, r#"[{"id":"et1","slug":"quick-chat"}]"#), "null");
        assert_eq!(json_of(&editor_discard(draft))["id"], "et1");
        let refused = json_of(&editor_refused("et1", "et1", "slug", "Taken"));
        assert_eq!(refused["apply"], true);
        assert_eq!(refused["tab"], "basics");
        assert_eq!(refused["slugError"], "Taken");
        let other = json_of(&editor_refused("et1", "et2", "slug", "Taken"));
        assert_eq!(other["apply"], false);
        let message = json_of(&editor_refused("et1", "et1", "title", "Nope"));
        assert_eq!(message["hasMessage"], true);
        assert_eq!(json_of(&editor_before_plan(1440))["value"], 24);
        assert_eq!(json_of(&editor_before_plan(45))["unit"], "minutes");
    }

    #[test]
    fn booking_editor_helpers_and_suggestions() {
        let toggle = json_of(&editor_active_toggle(
            r#"{"active":true,"id":"et1"}"#,
            r#"{"active":true,"id":"et1"}"#,
            false,
        ));
        assert_eq!(toggle["original"]["active"], false);
        assert_eq!(toggle["edit"]["active"], false);
        let suggestions = json_of(&editor_suggestions(
            "Quarterly planning review",
            r#"[{"slug":"meeting"}]"#,
        ));
        assert_eq!(suggestions[0], "quarterly-planning");
        let questions = json_of(&editor_question_submit(
            r#"[]"#,
            -1,
            "  Company ",
            "line",
            true,
            "q1",
        ));
        assert_eq!(questions[0]["label"], "Company");
        assert_eq!(questions[0]["id"], "q1");
        assert_eq!(editor_question_submit("[]", -1, "  ", "line", false, "q1"), "null");
        let options = json_of(&editor_reminder_options(
            r#"[{"before":60,"to":"invitee"},{"before":10,"to":"host"}]"#,
        ));
        assert!(!options.as_array().unwrap().contains(&json!(60)));
        assert!(options.as_array().unwrap().contains(&json!(10)));
        let added = json_of(&editor_add_reminder(
            r#"[{"before":60,"to":"invitee"}]"#,
            1440,
        ));
        assert_eq!(added[0]["before"], 1440);
        let removed = json_of(&editor_remove_reminder(
            r#"[{"before":60,"to":"invitee"},{"before":10,"to":"host"}]"#,
            60,
        ));
        assert_eq!(removed.as_array().unwrap().len(), 1);
        let host = json_of(&editor_toggle_host_reminders(
            r#"[{"before":60,"to":"invitee"}]"#,
            true,
        ));
        assert_eq!(host.as_array().unwrap().len(), 2);
        let duration = json_of(&editor_toggle_duration(r#"{"durations":[30],"defaultDuration":30}"#, 60));
        assert_eq!(duration["durations"], json!([30, 60]));
        assert_eq!(duration["defaultDuration"], 30);
        assert_eq!(editor_toggle_duration(r#"{"durations":[30],"defaultDuration":30}"#, 30), "null");
    }

    #[test]
    fn booking_hours_edits_and_options() {
        let weekly = "[[],[[540,1020]],[],[],[],[],[]]";
        let added = json_of(&hours_week_add_range(weekly, 1));
        assert_eq!(added[1][1], json!([1080, 1200]));
        let empty_day = json_of(&hours_week_add_range(weekly, 2));
        assert_eq!(empty_day[2], json!([[540, 1020]]));
        let removed = json_of(&hours_week_remove_range(weekly, 1, 0));
        assert_eq!(removed[1].as_array().unwrap().len(), 0);
        let time = json_of(&hours_week_set_time(weekly, 1, 0, "end", 990));
        assert_eq!(time[1][0][1], 990);
        let range = json_of(&hours_week_set_range(weekly, 1, 0, "start", 601.0));
        assert_eq!(range[1][0][0], 600);
        let no_cross = json_of(&hours_week_set_range(weekly, 1, 0, "end", 500.0));
        assert_eq!(no_cross[1][0][1], 570);
        let day = json_of(&hours_week_add_day(weekly, 5));
        assert_eq!(day[5], json!([[540, 1020]]));
        assert_eq!(json_of(&hours_week_times(weekly)), json!([540, 1020]));
        assert_eq!(hours_week_key_delta(true, true), -60);
        assert_eq!(hours_week_key_delta(false, false), 15);
        let schedule = json_of(&hours_set_weekly(
            r#"{"id":"s","weekly":[],"overrides":{},"timezone":"UTC"}"#,
            weekly,
        ));
        assert_eq!(schedule["weekly"][1][0][1], 1020);
        let tz = json_of(&hours_set_timezone(r#"{"id":"s","timezone":"UTC"}"#, "Europe/Berlin"));
        assert_eq!(tz["timezone"], "Europe/Berlin");
        let added_override = json_of(&hours_override_add(
            r#"{"id":"s","overrides":{}}"#,
            "2026-11-12",
        ));
        assert_eq!(added_override["overrides"]["2026-11-12"], json!([]));
        let removed_override = json_of(&hours_override_remove(&to_json(added_override), "2026-11-12"));
        assert!(removed_override["overrides"].as_object().unwrap().is_empty());
        let options = json_of(&hours_time_options("start", 540));
        let edge_ok = options.as_array().unwrap().iter().find(|o| o["value"] == 510).unwrap();
        assert_eq!(edge_ok["disabled"], false);
        let disabled = options.as_array().unwrap().iter().find(|o| o["value"] == 540).unwrap();
        assert_eq!(disabled["disabled"], true);
    }

    #[test]
    fn booking_calendars_choices_and_metadata() {
        let accounts = r#"[{"id":7,"name":"Work","kind":"google","tone":2,"calendars":[{"remoteId":"main","name":"Work","primary":true,"writable":true},{"remoteId":"ro","name":"Holidays","primary":false,"writable":false}]}]"#;
        let choices = r#"[{"connectionId":"7","remoteId":"main","name":"Work","checkBusy":true,"target":true},{"connectionId":"7","remoteId":"ro","name":"Holidays","checkBusy":false,"target":false}]"#;
        let accounts_out = json_of(&calendars_accounts(accounts, choices));
        assert_eq!(accounts_out.as_array().unwrap().len(), 1);
        let target = json_of(&calendars_target(choices));
        assert_eq!(target["remoteId"], "main");
        let checked = json_of(&calendars_set_checked(choices, "7", "ro", true));
        assert_eq!(checked[1]["checkBusy"], true);
        let untarget = json_of(&calendars_set_target(choices, "7/ro"));
        assert_eq!(untarget[1]["target"], true);
        assert_eq!(untarget[1]["checkBusy"], true);
        assert_eq!(untarget[0]["target"], false);
        assert_eq!(json_of(&calendars_meta(&to_json(json_of(choices)[0].clone()), accounts)), "primary");
        assert_eq!(json_of(&calendars_meta(&to_json(json_of(choices)[1].clone()), accounts)), "readOnly");
        let options = json_of(&calendars_target_options(choices, accounts));
        assert_eq!(options.as_array().unwrap().len(), 1);
        assert_eq!(options[0]["value"], "7/main");
        let hint = json_of(&calendars_target_hint(choices, accounts));
        assert_eq!(hint["kind"], "google");
        assert_eq!(hint["name"], "Work");
        assert_eq!(json_of(&calendars_listed(&to_json(json_of(choices)[0].clone()), accounts))["remoteId"], "main");
    }

    #[test]
    fn booking_share_days_and_selection() {
        let answer = json!({
            "days": [
                { "date": "2026-11-13", "slots": [] },
                { "date": "2026-11-14", "slots": [] },
                { "date": "2026-11-15", "slots": [] },
                { "date": "2026-11-16", "slots": [
                    { "start": "2026-11-16T09:00:00Z" },
                    { "start": "2026-11-16T09:30:00Z" },
                    { "start": "2026-11-16T10:00:00Z" },
                    { "start": "2026-11-16T10:30:00Z" },
                    { "start": "2026-11-16T11:00:00Z" },
                    { "start": "2026-11-16T11:30:00Z" },
                    { "start": "2026-11-16T12:00:00Z" },
                    { "start": "2026-11-16T13:00:00Z" }
                ] }
            ]
        });
        let days = json_of(&share_days(&to_json(answer)));
        assert_eq!(days.as_array().unwrap().len(), 1);
        // Friday is kept as empty; Saturday/Sunday are dropped; Monday keeps five spaced slots.
        assert_eq!(days[0]["slots"].as_array().unwrap().len(), 5);
        let picked = json_of(&share_toggle("[]", "2026-11-16T09:00:00Z", 6));
        assert_eq!(picked.as_array().unwrap().len(), 1);
        let removed = json_of(&share_toggle(&to_json(picked), "2026-11-16T09:00:00Z", 6));
        assert_eq!(removed.as_array().unwrap().len(), 0);
        let state = json_of(&share_slot_state(r#"["a","b"]"#, "a", 2));
        assert_eq!(state["on"], true);
        let full = json_of(&share_slot_state(r#"["a","b"]"#, "c", 2));
        assert_eq!(full["full"], true);
        assert_eq!(json_of(&share_range_end("2026-11-16T09:00:00Z", 30)), 1_794_821_400_000_i64);
        let replace = json_of(&share_replace_plan(4, 2, "hello"));
        assert_eq!(replace["write"], true);
        assert_eq!(replace["end"], 6);
        assert_eq!(replace["blockLength"], 5);
        assert_eq!(json_of(&share_replace_plan(-1, 0, "x"))["write"], false);
        let active = json_of(&share_active_types(
            r#"[{"id":"a","active":false},{"id":"b","active":true}]"#,
        ));
        assert_eq!(active.as_array().unwrap().len(), 1);
        assert_eq!(json_of(&share_default_event_type(r#"[{"id":"a","active":false},{"id":"b","active":true}]"#)), "b");
        assert_eq!(date_add("2026-11-13", 7), "2026-11-20");
    }

    #[test]
    fn booking_free_times_plan() {
        let weekly = r#"[[],[[480,1080]],[[480,1080]],[[480,1080]],[[480,1080]],[[480,1080]],[[480,1080]]]"#;
        assert_eq!(free_first_day("2026-11-15", weekly), "2026-11-16");
        assert_eq!(free_shift_day("2026-11-16", weekly, 1), "2026-11-17");
        let busy = r#"[{"account":9,"remoteId":"a","start":600,"end":630},{"account":9,"remoteId":"a","start":660,"end":690},{"account":9,"remoteId":"a","start":900,"end":960}]"#;
        let choices = r#"[{"connectionId":"9","remoteId":"a","checkBusy":true}]"#;
        let plan = json_of(&free_plan("2026-11-16", weekly, busy, choices));
        assert_eq!(plan["hoursStart"], 480);
        assert_eq!(plan["hoursEnd"], 1080);
        assert_eq!(plan["from"], 420);
        assert_eq!(plan["to"], 1140);
        assert_eq!(plan["hourMinutes"], 600);
        // 480-600, 630-660 skipped (30 min kept), 690-900, 960-1080 => 120+30+210+120 = 480
        assert_eq!(plan["freeMinutes"], 480);
        assert_eq!(plan["stretches"].as_array().unwrap().len(), 4);
        assert_eq!(free_hours_text(15), "0.3");
        assert_eq!(free_hours_text(60), "1");
        assert!(free_checked(r#"{"account":9,"remoteId":"a"}"#, choices));
        assert!(free_listed(r#"{"account":9,"remoteId":"ro"}"#, choices) == false);
        let blocks = json_of(&free_blocks(busy, "9", choices));
        assert_eq!(blocks.as_array().unwrap().len(), 3);
        let other_choices = r#"[{"connectionId":"9","remoteId":"a","checkBusy":false}]"#;
        let hidden = json_of(&free_plan("2026-11-16", weekly, busy, other_choices));
        assert_eq!(hidden["freeMinutes"], 600);
    }

    #[test]
    fn booking_list_merge_and_day_kinds() {
        let answer = r#"{"bookings":[{"id":"b2","start":"2026-11-13T09:00:00Z"}]}"#;
        let pending = r#"[{"id":"p1","start":"2026-11-12T08:00:00Z"}]"#;
        let merged = json_of(&list_merge_rows("upcoming", answer, pending, "", ""));
        assert_eq!(merged.as_array().unwrap().len(), 2);
        assert_eq!(merged[0]["id"], "p1");
        let filtered = json_of(&list_merge_rows("upcoming", answer, pending, "sam", ""));
        assert_eq!(filtered.as_array().unwrap().len(), 1);
        let past = json_of(&list_merge_rows("past", answer, pending, "", ""));
        assert_eq!(past.as_array().unwrap().len(), 1);
        let inserted = json_of(&list_insert_booking(
            r#"[{"id":"b1"}]"#,
            r#"{"id":"b2"}"#,
        ));
        assert_eq!(inserted[0]["id"], "b2");
        let same = json_of(&list_insert_booking(
            r#"[{"id":"b1"}]"#,
            r#"{"id":"b1"}"#,
        ));
        assert_eq!(same.as_array().unwrap().len(), 1);
        assert!(list_has_pending(0, "pending"));
        assert!(!list_has_pending(0, "upcoming"));
        assert_eq!(json_of(&list_day_kind("2026-11-12", "2026-11-12")), "today");
        assert_eq!(json_of(&list_day_kind("2026-11-13", "2026-11-12")), "tomorrow");
        assert_eq!(json_of(&list_day_kind("2026-11-14", "2026-11-12")), "other");
    }

    #[test]
    fn booking_action_panel_plans() {
        assert_eq!(json_of(&action_first("Lena Fischer")), "Lena");
        assert_eq!(json_of(&action_first("")), "");
        assert_eq!(action_length("2026-11-12T14:00:00Z", "2026-11-12T14:20:00Z"), 20);
        assert_eq!(action_length("", ""), 30);
        let move_wait = json_of(&action_confirm_plan("move", "b1", "", "", false));
        assert_eq!(move_wait["run"], false);
        let moved = json_of(&action_confirm_plan(
            "move",
            "b1",
            "2026-11-13T09:00:00Z",
            "",
            false,
        ));
        assert_eq!(moved["run"], true);
        assert_eq!(moved["args"]["action"], "reschedule");
        assert_eq!(moved["args"]["value"], "2026-11-13T09:00:00Z");
        let asked = json_of(&action_confirm_plan("ask", "b1", "", "  hi  ", false));
        assert_eq!(asked["args"]["action"], "ask");
        assert_eq!(asked["args"]["value"], "hi");
        let canceled = json_of(&action_confirm_plan("cancel", "b1", "", "", true));
        assert_eq!(canceled["run"], false);
        let answer = json!({
            "days": [
                { "date": "2026-11-12", "slots": [] },
                { "date": "2026-11-13", "slots": [
                    { "start": "2026-11-13T09:00:00Z" },
                    { "start": "2026-11-13T09:30:00Z" },
                    { "start": "2026-11-13T10:00:00Z" },
                    { "start": "2026-11-13T10:30:00Z" }
                ] },
                { "date": "2026-11-14", "slots": [{ "start": "2026-11-14T09:00:00Z" }] }
            ]
        });
        let days = json_of(&action_move_days(&to_json(answer), "2026-11-13T09:30:00Z"));
        assert_eq!(days.as_array().unwrap().len(), 2);
        assert_eq!(days[0]["slots"].as_array().unwrap().len(), 2);
        assert_eq!(days[0]["slots"][1]["start"], "2026-11-13T10:00:00Z");
    }

    #[test]
    fn booking_compose_menu_and_dispatch() {
        let menu = json_of(&compose_menu(
            true,
            r#"[{"id":"et1","active":false},{"id":"et2","active":true}]"#,
        ));
        assert_eq!(menu["kind"], "on");
        assert_eq!(menu["linkEnabled"], true);
        assert_eq!(menu["singleUseType"], "et2");
        assert_eq!(menu["activeTypes"].as_array().unwrap().len(), 1);
        let off = json_of(&compose_menu(false, "[]"));
        assert_eq!(off["kind"], "off");
        assert_eq!(off["linkEnabled"], false);

        let dispatched = json_of(&dispatch(
            "slug.clean",
            r#"{"text":"Meet Me"}"#,
        ));
        assert_eq!(dispatched, "meet-me");
        assert_eq!(dispatch("unknown", "{}"), "null");
    }
}
