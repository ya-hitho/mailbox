//! Toolkit-free calendar editor rules: event editor, quick create, recurrence, workspace drafts,
//! guest entry, event actions, invitation cards and the week sidebar.
//!
//! The QML files keep item identity, popups, focus, timers, locale formatting and localized
//! `qsTr` text. Every decision returns a JSON plan with semantic kinds and data.

use serde_json::{json, Map, Value};

use crate::calendar_month::{civil_date, day_number, weekday};

fn str_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn opt_num(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

fn num_of(value: &Value, key: &str) -> f64 {
    opt_num(value, key).unwrap_or(0.0)
}

fn arr_of<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(_) => true,
    }
}

fn bool_of(value: &Value, key: &str) -> bool {
    value.get(key).is_some_and(js_truthy)
}

fn number_json(number: f64) -> Value {
    if !number.is_finite() {
        Value::Null
    } else if number.fract() == 0.0 && number.abs() < 9.0e15 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

fn parse_date(text: &str) -> Option<(i32, i32, i32)> {
    let mut parts = text.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: i32 = parts.next()?.parse().ok()?;
    let day: i32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

fn iso_parts(year: i32, month: i32, day: i32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// A civil date moved by `offset` days, keeping local date parts.
fn add_days_parts(year: i32, month: i32, day: i32, offset: i32) -> (i32, i32, i32) {
    let civil = civil_date(day_number(year, month, day) + offset);
    (civil.year, civil.month, civil.day)
}

fn parts_json(parts: (i32, i32, i32)) -> Value {
    json!({"year": parts.0, "month": parts.1, "day": parts.2})
}

fn parse_parts(value: &Value) -> (i32, i32, i32) {
    (
        value.get("year").and_then(Value::as_i64).unwrap_or(1970) as i32,
        value.get("month").and_then(Value::as_i64).unwrap_or(1) as i32,
        value.get("day").and_then(Value::as_i64).unwrap_or(1) as i32,
    )
}

/// JavaScript `new Date(year, month, day)` normalization (month is 1-based here).
fn js_date_parts(year: i32, month: i32, day: i32) -> (i32, i32, i32) {
    let total = i64::from(year) * 12 + i64::from(month - 1);
    let normalized_year = total.div_euclid(12) as i32;
    let normalized_month = total.rem_euclid(12) as i32 + 1;
    let civil = civil_date(day_number(normalized_year, normalized_month, 1) + (day - 1));
    (civil.year, civil.month, civil.day)
}

fn add_months_first(year: i32, month: i32, step: i32) -> (i32, i32, i32) {
    let total = i64::from(year) * 12 + i64::from(month - 1) + i64::from(step);
    (
        total.div_euclid(12) as i32,
        (total.rem_euclid(12) as i32) + 1,
        1,
    )
}

// ---------------------------------------------------------------------------
// Event editor
// ---------------------------------------------------------------------------

/// Move a YYYY-MM-DD date by `offset` days.
pub fn shift_day(date: &str, offset: i32) -> String {
    match parse_date(date) {
        Some((year, month, day)) => {
            let (year, month, day) = add_days_parts(year, month, day, offset);
            iso_parts(year, month, day)
        }
        None => String::new(),
    }
}

pub fn editor_begin(event: &Value) -> Value {
    let all_day = bool_of(event, "allDay");
    let start_date = str_of(event, "startDate");
    let end_date = str_of(event, "endDate");
    let end_day = if all_day {
        shift_day(&end_date, -1)
    } else {
        String::new()
    };
    let guests: Vec<Value> = arr_of(event, "guests")
        .iter()
        .map(|guest| {
            let raw_email = guest.get("email").and_then(Value::as_str).unwrap_or("");
            let name = guest.get("name").and_then(Value::as_str).unwrap_or("");
            let email = if !raw_email.is_empty() {
                raw_email.to_string()
            } else if name.contains('@') {
                name.to_string()
            } else {
                String::new()
            };
            json!({
                "email": email,
                "name": name,
                "organizer": guest.get("status").and_then(Value::as_str) == Some("organizer"),
            })
        })
        .collect();
    json!({
        "title": str_of(event, "title"),
        "allDay": all_day,
        "allDayStart": start_date,
        "allDayEnd": end_day,
        "startMs": event.get("startMs").cloned().unwrap_or(Value::Null),
        "endMs": event.get("endMs").cloned().unwrap_or(Value::Null),
        "guests": guests,
        "addMeet": false,
        "failure": "",
        "saving": false,
        "waiting": false,
        "uncertain": false,
    })
}

pub fn editor_draft_fields(state: &Value) -> Value {
    let mut fields = Map::new();
    fields.insert(
        "occurrence".into(),
        state.get("occurrence").cloned().unwrap_or(Value::Null),
    );
    fields.insert("requestId".into(), Value::String(str_of(state, "requestId")));
    fields.insert("title".into(), Value::String(str_of(state, "title")));
    fields.insert(
        "startMs".into(),
        state.get("startMs").cloned().unwrap_or(Value::Null),
    );
    fields.insert(
        "endMs".into(),
        state.get("endMs").cloned().unwrap_or(Value::Null),
    );
    fields.insert(
        "guests".into(),
        state.get("guests").cloned().unwrap_or_else(|| json!([])),
    );
    fields.insert("address".into(), Value::String(str_of(state, "address")));
    fields.insert("addMeet".into(), Value::Bool(bool_of(state, "addMeet")));
    fields.insert(
        "uncertain".into(),
        Value::Bool(bool_of(state, "uncertain") || bool_of(state, "saving")),
    );
    fields.insert("failure".into(), Value::String(str_of(state, "failure")));
    Value::Object(fields)
}

pub fn editor_restore_fields(fields: &Value) -> Value {
    let address = str_of(fields, "address");
    let mut out = Map::new();
    out.insert(
        "occurrence".into(),
        fields.get("occurrence").cloned().unwrap_or(Value::Null),
    );
    out.insert("requestId".into(), Value::String(str_of(fields, "requestId")));
    out.insert("title".into(), Value::String(str_of(fields, "title")));
    out.insert(
        "startMs".into(),
        fields.get("startMs").cloned().unwrap_or(Value::Null),
    );
    out.insert(
        "endMs".into(),
        fields.get("endMs").cloned().unwrap_or(Value::Null),
    );
    out.insert(
        "guests".into(),
        fields.get("guests").cloned().unwrap_or_else(|| json!([])),
    );
    out.insert("address".into(), Value::String(address.clone()));
    out.insert("adding".into(), Value::Bool(!address.is_empty()));
    out.insert("addMeet".into(), Value::Bool(bool_of(fields, "addMeet")));
    out.insert("uncertain".into(), Value::Bool(bool_of(fields, "uncertain")));
    out.insert("failure".into(), Value::String(str_of(fields, "failure")));
    Value::Object(out)
}

pub fn editor_submit_plan(state: &Value) -> Value {
    if bool_of(state, "saving") || str_of(state, "title").trim().is_empty() {
        return json!({"action": "ignore"});
    }
    let occurrence = state.get("occurrence").cloned().unwrap_or(Value::Null);
    let all_day = bool_of(&occurrence, "allDay");
    let start_ms = opt_num(state, "startMs");
    let end_ms = opt_num(state, "endMs");
    let invalid = match (start_ms, end_ms) {
        (Some(start), Some(end)) => {
            if all_day {
                end < start
            } else {
                end <= start
            }
        }
        _ => true,
    };
    if invalid {
        return json!({"action": "fail", "failureKind": "endAfterStart"});
    }
    let title = str_of(state, "title").trim().to_string();
    let guests: Vec<Value> = arr_of(state, "guests")
        .iter()
        .filter_map(Value::as_str)
        .map(|email| Value::String(email.to_string()))
        .collect();
    let retained: Vec<String> = guests
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_lowercase)
        .collect();
    let removed: Vec<Value> = arr_of(&occurrence, "guests")
        .iter()
        .filter_map(|guest| {
            if guest.get("status").and_then(Value::as_str) == Some("organizer") {
                return None;
            }
            let email = guest.get("email").and_then(Value::as_str)?;
            if email.is_empty() || retained.iter().any(|kept| kept == &email.to_lowercase()) {
                None
            } else {
                Some(Value::String(email.to_string()))
            }
        })
        .collect();
    let mut data = Map::new();
    data.insert(
        "key".into(),
        Value::String(str_of(&occurrence, "key")),
    );
    data.insert(
        "etag".into(),
        Value::String(str_of(&occurrence, "etag")),
    );
    data.insert("title".into(), Value::String(title));
    data.insert("addMeet".into(), Value::Bool(bool_of(state, "addMeet")));
    data.insert("guests".into(), Value::Array(guests));
    data.insert("removedGuests".into(), Value::Array(removed));
    if all_day {
        let from = str_of(state, "startDay");
        let until = shift_day(&str_of(state, "endDay"), 1);
        if from != str_of(&occurrence, "startDate") || until != str_of(&occurrence, "endDate") {
            data.insert("startDate".into(), Value::String(from));
            data.insert("endDate".into(), Value::String(until));
        }
    } else {
        let start_changed = occurrence
            .get("startMs")
            .and_then(Value::as_f64)
            .is_none_or(|value| value != start_ms.unwrap_or(0.0));
        let end_changed = occurrence
            .get("endMs")
            .and_then(Value::as_f64)
            .is_none_or(|value| value != end_ms.unwrap_or(0.0));
        if start_changed || end_changed {
            data.insert("startMs".into(), number_json(start_ms.unwrap_or(0.0)));
            data.insert("endMs".into(), number_json(end_ms.unwrap_or(0.0)));
        }
    }
    json!({
        "action": "submit",
        "saving": true,
        "failure": "",
        "payload": Value::Object(data),
    })
}

pub fn editor_kept_length(
    all_day: bool,
    start_ms: f64,
    end_ms: f64,
    occurrence: &Value,
) -> f64 {
    let shown = end_ms - start_ms;
    if shown > 0.0 || (all_day && shown == 0.0) {
        return shown;
    }
    if all_day {
        let start = parse_date(&str_of(occurrence, "startDate"));
        let end = parse_date(&str_of(occurrence, "endDate"));
        if let (Some((sy, sm, sd)), Some((ey, em, ed))) = (start, end) {
            let days = day_number(ey, em, ed) - day_number(sy, sm, sd);
            return f64::from(days - 1) * 86_400_000.0;
        }
        return 0.0;
    }
    num_of(occurrence, "endMs") - num_of(occurrence, "startMs")
}

pub fn editor_move_start(
    occurrence: &Value,
    start_ms: f64,
    end_ms: f64,
    new_start_ms: f64,
) -> Value {
    let length = editor_kept_length(bool_of(occurrence, "allDay"), start_ms, end_ms, occurrence);
    json!({
        "startMs": number_json(new_start_ms),
        "endMs": number_json(new_start_ms + length),
    })
}

/// Pick the event's own instant when the wheel lands on its minute, else the new instant.
pub fn editor_start_instant(
    own_ms: Option<f64>,
    own_day: &str,
    own_minute: i32,
    value_ms: f64,
    value_day: &str,
    _value_minute: i32,
    minute: i32,
) -> f64 {
    match own_ms {
        Some(own)
            if !own_day.is_empty() && own_day == value_day && own_minute == minute =>
        {
            own
        }
        _ => value_ms,
    }
}

pub fn editor_boundary_mode(all_day: bool) -> &'static str {
    if all_day {
        "date"
    } else {
        "dateTime"
    }
}

pub fn editor_event_created_plan(
    id: &str,
    request_id: &str,
    error: &str,
    uncertain: bool,
) -> Value {
    if id != request_id {
        return json!({"matches": false});
    }
    json!({
        "matches": true,
        "waiting": false,
        "saving": false,
        "failure": error,
        "uncertain": uncertain,
        "close": error.is_empty(),
    })
}

// ---------------------------------------------------------------------------
// Quick create
// ---------------------------------------------------------------------------

pub fn quick_create_day_after(year: i32, month: i32, day: i32, count: i32) -> Value {
    parts_json(add_days_parts(year, month, day, count))
}

pub fn quick_create_days_to(
    base_year: i32,
    base_month: i32,
    base_day: i32,
    value_year: i32,
    value_month: i32,
    value_day: i32,
) -> i32 {
    day_number(value_year, value_month, value_day)
        - day_number(base_year, base_month, base_day)
}

pub fn quick_create_draft_fields(state: &Value) -> Value {
    let repeat = state.get("repeat").cloned().unwrap_or_else(|| json!({}));
    let mut repeat_out = Map::new();
    for key in [
        "preset",
        "frequency",
        "weekdays",
        "autoDay",
        "ending",
        "monthly",
        "until",
        "untilPicked",
        "interval",
        "count",
    ] {
        if let Some(value) = repeat.get(key) {
            repeat_out.insert(key.to_string(), value.clone());
        }
    }
    json!({
        "title": str_of(state, "title"),
        "calendarKey": str_of(state, "calendarKey"),
        "requestId": str_of(state, "requestId"),
        "guestText": str_of(state, "guestText"),
        "guestList": state.get("guestList").cloned().unwrap_or_else(|| json!([])),
        "addMeet": bool_of(state, "addMeet"),
        "allDay": bool_of(state, "allDay"),
        "extraDays": opt_num(state, "extraDays").unwrap_or(0.0) as i64,
        "uncertain": bool_of(state, "uncertain") || bool_of(state, "saving"),
        "errorText": str_of(state, "errorText"),
        "repeat": Value::Object(repeat_out),
    })
}

pub fn quick_create_restore_fields(fields: &Value, first_minute: i32, last_minute: i32) -> Value {
    let guest_text = str_of(fields, "guestText");
    let adding = !guest_text.is_empty();
    let repeat = fields.get("repeat").cloned().unwrap_or_else(|| json!({}));
    let repeat_out = json!({
        "preset": str_of(&repeat, "preset"),
        "frequency": str_of(&repeat, "frequency"),
        "weekdays": repeat.get("weekdays").cloned().unwrap_or_else(|| json!([])),
        "autoDay": opt_num(&repeat, "autoDay").unwrap_or(0.0) as i64,
        "ending": str_of(&repeat, "ending"),
        "monthly": str_of(&repeat, "monthly"),
        "intervalText": str_of(&repeat, "interval"),
        "countText": str_of(&repeat, "count"),
        "until": str_of(&repeat, "until"),
        "untilPicked": bool_of(&repeat, "untilPicked"),
    });
    json!({
        "title": str_of(fields, "title"),
        "calendarKey": str_of(fields, "calendarKey"),
        "requestId": str_of(fields, "requestId"),
        "startMinute": first_minute,
        "endMinute": last_minute,
        "guestList": fields.get("guestList").cloned().unwrap_or_else(|| json!([])),
        "guestText": guest_text,
        "adding": adding,
        "addMeet": bool_of(fields, "addMeet"),
        "allDay": bool_of(fields, "allDay"),
        "extraDays": opt_num(fields, "extraDays").unwrap_or(0.0) as i64,
        "uncertain": bool_of(fields, "uncertain"),
        "errorText": str_of(fields, "errorText"),
        "repeat": repeat_out,
    })
}

pub fn quick_create_begin(key: &str, id: &str, first_minute: i32, last_minute: i32) -> Value {
    json!({
        "calendarKey": key,
        "requestId": id,
        "title": "",
        "guests": [],
        "addMeet": false,
        "allDay": false,
        "extraDays": 0,
        "uncertain": false,
        "waitingForGoogle": false,
        "startMinute": first_minute,
        "endMinute": last_minute,
        "errorText": "",
        "saving": false,
    })
}

pub fn quick_create_derived(state: &Value) -> Value {
    let all_day = bool_of(state, "allDay");
    let extra_days = opt_num(state, "extraDays").unwrap_or(0.0) as i64;
    let start_minute = opt_num(state, "startMinute").unwrap_or(0.0) as i64;
    let end_minute = opt_num(state, "endMinute").unwrap_or(0.0) as i64;
    let clock_start_ok = bool_of(state, "clockStartOk");
    let clock_end_ok = bool_of(state, "clockEndOk");
    let start_before_end = bool_of(state, "startBeforeEnd");
    let valid_range = if all_day {
        extra_days >= 0
    } else {
        start_minute >= 0
            && end_minute > start_minute
            && start_before_end
            && clock_start_ok
            && (end_minute == 1440 || clock_end_ok)
    };
    let repeat_error = bool_of(state, "repeatError");
    let calendar_known = bool_of(state, "calendarKnown");
    let saving = bool_of(state, "saving");
    let title = str_of(state, "title");
    let can_save = !saving
        && !title.trim().is_empty()
        && valid_range
        && !repeat_error
        && calendar_known;
    let duration = if valid_range {
        let start_ms = opt_num(state, "startMs").unwrap_or(0.0);
        let end_ms = opt_num(state, "endMs").unwrap_or(0.0);
        ((end_ms - start_ms) / 60_000.0).round() as i64
    } else {
        0
    };
    let error_kind = if valid_range {
        ""
    } else if all_day {
        "endDate"
    } else {
        "endTime"
    };
    json!({
        "validRange": valid_range,
        "canSave": can_save,
        "durationMinutes": duration,
        "rangeErrorKind": error_kind,
    })
}

pub fn quick_create_submit_plan(state: &Value) -> Value {
    if !bool_of(state, "canSave") {
        return json!({"action": "none"});
    }
    let calendar = str_of(state, "calendarKey");
    let title = str_of(state, "title").trim().to_string();
    let request_id = str_of(state, "requestId");
    let guests: Vec<Value> = arr_of(state, "guests")
        .iter()
        .filter_map(Value::as_str)
        .map(|email| Value::String(email.to_string()))
        .collect();
    let guests_json = serde_json::to_string(&Value::Array(guests)).unwrap_or_else(|_| "[]".into());
    let rule_json = match state.get("rule") {
        Some(Value::Null) | None => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(value) => serde_json::to_string(value).unwrap_or_default(),
    };
    let add_meet = bool_of(state, "addMeet");
    let all_day = bool_of(state, "allDay");
    let extra_days = opt_num(state, "extraDays").unwrap_or(0.0) as i32;
    if all_day {
        let day = parse_parts(state.get("day").unwrap_or(&Value::Null));
        let start = add_days_parts(day.0, day.1, day.2, 0);
        let end = add_days_parts(day.0, day.1, day.2, extra_days + 1);
        return json!({
            "action": "allDay",
            "saving": true,
            "errorText": "",
            "calendar": calendar,
            "title": title,
            "startDate": iso_parts(start.0, start.1, start.2),
            "endDate": iso_parts(end.0, end.1, end.2),
            "requestId": request_id,
            "guestsJson": guests_json,
            "addMeet": add_meet,
            "recurrenceJson": rule_json,
        });
    }
    json!({
        "action": "timed",
        "saving": true,
        "errorText": "",
        "calendar": calendar,
        "title": title,
        "startMs": state.get("startMs").cloned().unwrap_or(Value::Null),
        "endMs": state.get("endMs").cloned().unwrap_or(Value::Null),
        "requestId": request_id,
        "guestsJson": guests_json,
        "addMeet": add_meet,
        "recurrenceJson": rule_json,
    })
}

pub fn quick_create_finish_plan(
    request_id: &str,
    id: &str,
    error: &str,
    uncertain: bool,
) -> Value {
    if id != request_id {
        return json!({"matches": false});
    }
    json!({
        "matches": true,
        "saving": false,
        "waitingForGoogle": false,
        "uncertain": uncertain,
        "errorText": error,
        "close": error.is_empty(),
    })
}

pub fn quick_create_turn_start(start_minute: i32, end_minute: i32, minute: i32) -> Value {
    json!({
        "startMinute": minute,
        "endMinute": (minute + end_minute - start_minute).min(1440),
    })
}

pub fn quick_create_turn_end(start_minute: i32, minute: i32) -> Value {
    json!({
        "startMinute": start_minute,
        "endMinute": minute,
    })
}

// ---------------------------------------------------------------------------
// Recurrence
// ---------------------------------------------------------------------------

fn start_day_of(year: i32, month: i32, day: i32) -> i32 {
    let wd = weekday(day_number(year, month, day));
    if wd == 0 { 7 } else { i32::from(wd) }
}

fn js_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

fn recurrence_gap_days(rule: &Value) -> Option<f64> {
    if rule.is_null() {
        return Some(f64::INFINITY);
    }
    let every = num_of(rule, "interval");
    if !every.is_finite() {
        return None;
    }
    let frequency = str_of(rule, "frequency");
    if frequency == "MONTHLY" {
        return Some(28.0 * every);
    }
    if frequency == "YEARLY" {
        return Some(365.0 * every);
    }
    if frequency != "WEEKLY" {
        return Some(every);
    }
    let mut days: Vec<f64> = arr_of(rule, "weekdays")
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    days.sort_by(|a, b| a.total_cmp(b));
    if days.is_empty() {
        return None;
    }
    let mut gap = 7.0 * every - (days[days.len() - 1] - days[0]);
    for index in 1..days.len() {
        gap = gap.min(days[index] - days[index - 1]);
    }
    Some(gap)
}

pub fn recurrence_state(input: &Value) -> Value {
    let year = opt_num(input, "year").unwrap_or(1970.0) as i32;
    let month = opt_num(input, "month").unwrap_or(1.0) as i32;
    let day = opt_num(input, "day").unwrap_or(1.0) as i32;
    let start_day = start_day_of(year, month, day);
    let week_of_month = 1 + (day - 1) / 7;
    let (_, next_month, _) = add_days_parts(year, month, day, 7);
    let is_last_weekday = next_month != month;
    let preset = str_of(input, "preset");
    let frequency = str_of(input, "frequency");
    let ending = str_of(input, "ending");
    let monthly = str_of(input, "monthly");
    let custom = preset == "custom";
    let until = str_of(input, "until");
    let day_iso = iso_parts(year, month, day);
    let interval_acceptable = bool_of(input, "intervalAcceptable");
    let count_acceptable = bool_of(input, "countAcceptable");
    let rule = if preset == "none" {
        Value::Null
    } else {
        let f = if custom {
            frequency.clone()
        } else if preset == "workdays" {
            "WEEKLY".to_string()
        } else {
            preset.clone()
        };
        let mut rule = Map::new();
        rule.insert("frequency".into(), Value::String(f.clone()));
        let interval = if custom {
            js_number(&str_of(input, "intervalText"))
        } else {
            1.0
        };
        rule.insert("interval".into(), number_json(interval));
        if f == "WEEKLY" {
            let weekdays: Vec<Value> = if preset == "workdays" {
                [1, 2, 3, 4, 5].into_iter().map(|d| json!(d)).collect()
            } else if custom {
                arr_of(input, "weekdays").to_vec()
            } else {
                vec![json!(start_day)]
            };
            rule.insert("weekdays".into(), Value::Array(weekdays));
        }
        if custom && f == "MONTHLY" && monthly != "date" {
            let ordinal = if monthly == "last" {
                -1
            } else {
                week_of_month
            };
            rule.insert("ordinal".into(), json!(ordinal));
        }
        if custom && ending == "count" {
            rule.insert(
                "count".into(),
                number_json(js_number(&str_of(input, "countText"))),
            );
        }
        if custom && ending == "until" {
            rule.insert("until".into(), Value::String(until.clone()));
        }
        Value::Object(rule)
    };
    let error_kind = if preset == "workdays" && start_day > 5 {
        "weekday"
    } else if !custom {
        ""
    } else if !interval_acceptable {
        "interval"
    } else if ending == "count" && !count_acceptable {
        "count"
    } else if ending == "until" && until.as_str() < day_iso.as_str() {
        "until"
    } else {
        ""
    };
    let gap = recurrence_gap_days(&rule);
    let event_days = opt_num(input, "eventDays").unwrap_or(1.0);
    let overlaps = error_kind.is_empty()
        && gap.is_some_and(|value| value.is_finite() && event_days > value);
    let gap_json = match gap {
        Some(value) if value.is_finite() => number_json(value),
        _ => Value::Null,
    };
    json!({
        "startDay": start_day,
        "weekOfMonth": week_of_month,
        "isLastWeekday": is_last_weekday,
        "rule": rule,
        "errorKind": error_kind,
        "overlaps": overlaps,
        "gapDays": gap_json,
    })
}

pub fn recurrence_reset(year: i32, month: i32, day: i32) -> Value {
    let start_day = start_day_of(year, month, day);
    let until = js_date_parts(year, month + 1, day);
    json!({
        "preset": "none",
        "frequency": "WEEKLY",
        "weekdays": [start_day],
        "autoDay": start_day,
        "monthly": "date",
        "ending": "never",
        "intervalText": "1",
        "countText": "10",
        "untilPicked": false,
        "until": iso_parts(until.0, until.1, until.2),
    })
}

pub fn recurrence_default_until(year: i32, month: i32, day: i32) -> String {
    let until = js_date_parts(year, month + 1, day);
    iso_parts(until.0, until.1, until.2)
}

pub fn recurrence_follow_start(weekdays: &[i32], auto_day: i32, start_day: i32) -> Value {
    if weekdays.is_empty() {
        return json!({"weekdays": weekdays, "autoDay": auto_day});
    }
    let kept: Vec<i32> = weekdays
        .iter()
        .copied()
        .filter(|day| *day != auto_day)
        .collect();
    if kept.contains(&start_day) {
        json!({"weekdays": kept, "autoDay": 0})
    } else {
        let mut next = kept;
        next.push(start_day);
        json!({"weekdays": next, "autoDay": start_day})
    }
}

// ---------------------------------------------------------------------------
// Workspace draft
// ---------------------------------------------------------------------------

fn acks(state: &Value) -> Vec<Value> {
    arr_of(state, "acknowledgements").to_vec()
}

fn push_ack(state: &Value, command: Value) -> (Vec<Value>, String, String) {
    let mut next = acks(state);
    let key = str_of(&command, "key");
    let body = str_of(&command, "json");
    next.push(command);
    (next, key, body)
}

fn clear_plan_from(
    has_save: bool,
    saved_key: &str,
    acknowledgements: Vec<Value>,
) -> (Value, Vec<Value>) {
    if saved_key.is_empty() || !has_save {
        return (Value::Null, acknowledgements);
    }
    let mut next = acknowledgements;
    next.push(json!({"purpose": "clear", "key": saved_key, "json": ""}));
    (json!({"key": saved_key, "json": ""}), next)
}

pub fn workspace_read(state: &Value) -> Value {
    let reading = bool_of(state, "reading");
    let persistent = bool_of(state, "persistent");
    let has_read = bool_of(state, "hasRead");
    if !reading && persistent && has_read {
        json!({"action": "read", "reading": true})
    } else {
        json!({"action": "none"})
    }
}

pub fn workspace_enqueue(state: &Value, command: &Value) -> Value {
    let (next, key, body) = push_ack(state, command.clone());
    json!({
        "acknowledgements": next,
        "key": key,
        "json": body,
    })
}

pub fn workspace_retry(state: &Value) -> Value {
    if let Some(command) = state.get("failedWrite") {
        if client_truthy(command) {
            let (next, key, body) = push_ack(state, command.clone());
            return json!({
                "action": "enqueue",
                "failedWrite": null,
                "acknowledgements": next,
                "key": key,
                "json": body,
            });
        }
    }
    let read = workspace_read(state);
    if read.get("action").and_then(Value::as_str) == Some("read") {
        json!({"action": "read", "reading": true})
    } else {
        json!({"action": "none"})
    }
}

fn client_truthy(value: &Value) -> bool {
    js_truthy(value)
}

pub fn workspace_suspend(snapshot_json: &str) -> Value {
    if snapshot_json.is_empty() {
        return json!({"action": "none"});
    }
    let Ok(snapshot) = serde_json::from_str::<Value>(snapshot_json) else {
        return json!({"action": "none"});
    };
    if !client_truthy(&snapshot) {
        return json!({"action": "none"});
    }
    let kind = str_of(&snapshot, "kind");
    json!({
        "action": "suspend",
        "retained": snapshot,
        "suspending": true,
        "kind": kind,
    })
}

pub fn workspace_cancel(warning_visible: bool) -> Value {
    json!({
        "destination": "",
        "leaveApproved": false,
        "closeWarning": warning_visible,
    })
}

pub fn workspace_prepare(state: &Value, target: &str, snapshot_json: &str) -> Value {
    if bool_of(state, "leaveApproved") {
        return json!({
            "action": "allow",
            "leaveApproved": false,
            "returnValue": true,
        });
    }
    if snapshot_json.is_empty() {
        return json!({"action": "allow", "returnValue": true});
    }
    let snapshot: Value = serde_json::from_str(snapshot_json).unwrap_or(Value::Null);
    if !client_truthy(&snapshot) {
        return json!({"action": "allow", "returnValue": true});
    }
    let persistent = bool_of(state, "persistent");
    let has_save = bool_of(state, "hasSave");
    if !persistent || !has_save {
        return json!({
            "action": "allow",
            "returnValue": true,
            "suspend": {
                "retained": snapshot,
                "suspending": true,
                "kind": str_of(&snapshot, "kind"),
            },
        });
    }
    let writing = bool_of(state, "writing");
    if writing {
        return json!({
            "action": "wait",
            "returnValue": false,
            "destination": target,
        });
    }
    let key = str_of(&snapshot, "calendarKey");
    let command = json!({"purpose": "leave", "key": key, "json": snapshot_json});
    let (next, key, body) = push_ack(state, command);
    json!({
        "action": "wait",
        "returnValue": false,
        "destination": target,
        "writing": true,
        "writingKey": key,
        "writingJson": snapshot_json,
        "acknowledgements": next,
        "command": {"key": key, "json": body},
    })
}

pub fn workspace_clear(state: &Value) -> Value {
    let saved_key = str_of(state, "savedKey");
    if saved_key.is_empty() || !bool_of(state, "hasSave") {
        return json!({"action": "none"});
    }
    let mut next = acks(state);
    next.push(json!({"purpose": "clear", "key": saved_key, "json": ""}));
    json!({
        "action": "enqueue",
        "savedKey": "",
        "acknowledgements": next,
        "command": {"key": saved_key, "json": ""},
    })
}

pub fn workspace_form_closed(state: &Value) -> Value {
    if bool_of(state, "suspending") {
        return json!({"action": "none", "suspending": false});
    }
    let has_save = bool_of(state, "hasSave");
    let saved_key = str_of(state, "savedKey");
    if saved_key.is_empty() || !has_save {
        return json!({
            "action": "none",
            "suspending": false,
            "destination": "",
        });
    }
    let mut next = acks(state);
    next.push(json!({"purpose": "clear", "key": saved_key, "json": ""}));
    json!({
        "action": "clear",
        "suspending": false,
        "destination": "",
        "savedKey": "",
        "acknowledgements": next,
        "command": {"key": saved_key, "json": ""},
    })
}

pub fn workspace_read_result(state: &Value, json_text: &str, ok: bool) -> Value {
    let read_failed = !ok;
    let retained_truthy = state.get("retained").is_some_and(client_truthy);
    let snapshot_truthy = state.get("snapshot").is_some_and(client_truthy);
    if read_failed || json_text.is_empty() || retained_truthy || snapshot_truthy {
        return json!({"reading": false, "readFailed": read_failed});
    }
    let Ok(draft) = serde_json::from_str::<Value>(json_text) else {
        return json!({"reading": false, "readFailed": true});
    };
    let valid_kind = matches!(
        draft.get("kind").and_then(Value::as_str),
        Some("create") | Some("edit")
    );
    let request_id_truthy = draft
        .get("fields")
        .and_then(|fields| fields.get("requestId"))
        .is_some_and(client_truthy);
    let calendar_key_truthy = draft
        .get("calendarKey")
        .is_some_and(client_truthy);
    let version_ok = draft.get("version").and_then(Value::as_f64) == Some(1.0);
    if !version_ok || !valid_kind || !request_id_truthy || !calendar_key_truthy {
        return json!({"reading": false, "readFailed": true});
    }
    json!({
        "reading": false,
        "readFailed": false,
        "hasSavedKey": true,
        "savedKey": str_of(&draft, "calendarKey"),
        "hasRetained": true,
        "retained": draft,
    })
}

pub fn workspace_write_finished(
    state: &Value,
    snapshot_json: &str,
    ok: bool,
    clearing: bool,
) -> Value {
    let acks_now = acks(state);
    let Some(command) = acks_now.first().cloned() else {
        return json!({"action": "none"});
    };
    let new_acks = acks_now[1..].to_vec();
    let has_save = bool_of(state, "hasSave");
    if str_of(&command, "purpose") != "leave" {
        if !ok {
            return json!({
                "action": "done",
                "acknowledgements": new_acks,
                "fields": {"failedWrite": command},
            });
        }
        return json!({
            "action": "done",
            "acknowledgements": new_acks,
            "fields": {},
        });
    }
    if clearing || !bool_of(state, "writing") {
        return json!({
            "action": "done",
            "acknowledgements": new_acks,
            "fields": {},
        });
    }
    let mut fields = Map::new();
    fields.insert("writing".into(), Value::Bool(false));
    let mut saved_key = str_of(state, "savedKey");
    if ok {
        saved_key = str_of(state, "writingKey");
        fields.insert("savedKey".into(), Value::String(saved_key.clone()));
        fields.insert("failedWrite".into(), Value::Null);
    }
    let destination = str_of(state, "destination");
    let snapshot: Value = if snapshot_json.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(snapshot_json).unwrap_or(Value::Null)
    };
    let snapshot_truthy = client_truthy(&snapshot);
    let retained_truthy = state.get("retained").is_some_and(client_truthy);
    if destination.is_empty() {
        if !snapshot_truthy && !retained_truthy {
            let (command_plan, next_acks) =
                clear_plan_from(has_save, &saved_key, new_acks);
            let mut out = json!({
                "action": "done",
                "acknowledgements": next_acks,
                "fields": Value::Object(fields.clone()),
            });
            if !command_plan.is_null() {
                fields.insert("savedKey".into(), Value::String(String::new()));
                out.as_object_mut()
                    .expect("object")
                    .insert("fields".into(), Value::Object(fields));
                out.as_object_mut()
                    .expect("object")
                    .insert("command".into(), command_plan);
            }
            return out;
        }
        return json!({
            "action": "done",
            "acknowledgements": new_acks,
            "fields": Value::Object(fields),
        });
    }
    if !ok {
        return json!({
            "action": "warning",
            "acknowledgements": new_acks,
            "fields": Value::Object(fields),
            "openWarning": true,
        });
    }
    let writing_json = str_of(state, "writingJson");
    if snapshot_truthy && snapshot_json != writing_json {
        let key = str_of(&snapshot, "calendarKey");
        let leave = json!({"purpose": "leave", "key": key.clone(), "json": snapshot_json});
        let mut next = new_acks;
        next.push(leave);
        fields.insert("destination".into(), Value::String(destination));
        fields.insert("writing".into(), Value::Bool(true));
        fields.insert("writingKey".into(), Value::String(key.clone()));
        fields.insert("writingJson".into(), Value::String(snapshot_json.to_string()));
        return json!({
            "action": "wait",
            "acknowledgements": next,
            "fields": Value::Object(fields),
            "command": {"key": key, "json": snapshot_json},
        });
    }
    let suspend = if snapshot_truthy {
        Some(json!({
            "retained": snapshot,
            "suspending": true,
            "kind": str_of(&snapshot, "kind"),
        }))
    } else {
        None
    };
    let mut plan = Map::new();
    plan.insert("action".into(), Value::String("leave".into()));
    plan.insert("acknowledgements".into(), Value::Array(new_acks));
    plan.insert("fields".into(), Value::Object(fields));
    plan.insert("leaveReady".into(), Value::String(destination));
    if let Some(suspend) = suspend {
        plan.insert("suspend".into(), suspend);
    }
    Value::Object(plan)
}

pub fn workspace_event_finished(
    state: &Value,
    request_id: &str,
    error: &str,
    uncertain: bool,
) -> Value {
    let Some(retained) = state.get("retained") else {
        return json!({"action": "none"});
    };
    let Some(fields) = retained.get("fields") else {
        return json!({"action": "none"});
    };
    let retained_id = fields
        .get("requestId")
        .and_then(Value::as_str)
        .unwrap_or("");
    if retained_id != request_id {
        return json!({"action": "none"});
    }
    let has_save = bool_of(state, "hasSave");
    let persistent = bool_of(state, "persistent");
    if !error.is_empty() {
        let kind = str_of(retained, "kind");
        let mut updated = retained.clone();
        if let Some(obj) = updated.as_object_mut() {
            if let Some(Value::Object(field_map)) = obj.get_mut("fields") {
                field_map.insert("uncertain".into(), Value::Bool(uncertain));
                if kind == "create" {
                    field_map.insert("errorText".into(), Value::String(error.to_string()));
                } else {
                    field_map.insert("failure".into(), Value::String(error.to_string()));
                }
            }
        }
        let mut out = Map::new();
        out.insert("action".into(), Value::String("update".into()));
        out.insert("hasRetained".into(), Value::Bool(true));
        out.insert("retained".into(), updated.clone());
        if persistent && has_save {
            let command = json!({
                "purpose": "update",
                "key": str_of(&updated, "calendarKey"),
                "json": serde_json::to_string(&updated).unwrap_or_default(),
            });
            let (next, key, body) = push_ack(state, command);
            out.insert("acknowledgements".into(), Value::Array(next));
            out.insert("command".into(), json!({"key": key, "json": body}));
        }
        return Value::Object(out);
    }
    let saved_key = str_of(state, "savedKey");
    let mut next = acks(state);
    let mut out = Map::new();
    out.insert("action".into(), Value::String("cleared".into()));
    out.insert("hasRetained".into(), Value::Bool(true));
    out.insert("retained".into(), Value::Null);
    if !saved_key.is_empty() && has_save {
        next.push(json!({"purpose": "clear", "key": saved_key, "json": ""}));
        out.insert("savedKey".into(), Value::String(String::new()));
        out.insert("acknowledgements".into(), Value::Array(next));
        out.insert("command".into(), json!({"key": saved_key, "json": ""}));
    }
    Value::Object(out)
}

// ---------------------------------------------------------------------------
// Guest input
// ---------------------------------------------------------------------------

pub fn guest_removable(guest_json: &str) -> bool {
    let Ok(guest) = serde_json::from_str::<Value>(guest_json) else {
        return false;
    };
    let email = guest.get("email");
    let has_email = email.is_some_and(client_truthy);
    let organizer = guest.get("organizer").is_some_and(client_truthy);
    has_email && !organizer
}

pub fn guest_quoted(name: &str) -> String {
    if name.chars().any(|c| matches!(c, ',' | ';' | '<' | '>' | '"')) {
        format!("\"{}\"", name.replace('"', ""))
    } else {
        name.to_string()
    }
}

pub fn guest_inside_address(text: &str) -> bool {
    let quotes = text.matches('"').count();
    if quotes % 2 == 1 {
        return true;
    }
    let open = text.rfind('<').map(|i| i as i64).unwrap_or(-1);
    let close = text.rfind('>').map(|i| i as i64).unwrap_or(-1);
    open > close
}

pub fn guest_commit_plan(input: &Value) -> Value {
    let typed = str_of(input, "text").trim().to_string();
    if typed.is_empty() {
        return json!({"action": "empty"});
    }
    let guests = arr_of(input, "guests").to_vec();
    let organizers: Vec<String> = arr_of(input, "organizers")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let recipients: Vec<Value> = input
        .get("recipients")
        .and_then(Value::as_str)
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    let mut next = guests.clone();
    let mut invalid: Vec<String> = Vec::new();
    let mut notes: Vec<Value> = Vec::new();
    let mut note_keys: Vec<String> = Vec::new();
    for person in recipients {
        let email = str_of(&person, "email");
        let key = email.to_lowercase();
        let same_index = next.iter().position(|guest| {
            str_of(guest, "email").to_lowercase() == key
        });
        if bool_of(&person, "invalid") {
            let same_name = person.get("name") == person.get("email");
            if same_name {
                invalid.push(email);
            } else {
                let name = str_of(&person, "name");
                invalid.push(format!("{} <{}>", guest_quoted(&name), email));
            }
            continue;
        }
        if note_keys.iter().any(|existing| existing == &key) {
            continue;
        }
        let same_organizer = same_index
            .and_then(|index| next.get(index))
            .is_some_and(|guest| bool_of(guest, "organizer"));
        let own_address = organizers
            .iter()
            .any(|organizer| organizer.to_lowercase() == key);
        if same_organizer || own_address {
            note_keys.push(key);
            notes.push(json!({"kind": "organizer", "email": email}));
        } else if let Some(index) = same_index {
            let existing_email = str_of(&next[index], "email");
            note_keys.push(key);
            notes.push(json!({"kind": "duplicate", "email": existing_email}));
        } else {
            let mut guest = Map::new();
            guest.insert("email".into(), Value::String(email));
            if let Some(name) = person.get("name") {
                guest.insert("name".into(), name.clone());
            }
            guest.insert("organizer".into(), Value::Bool(false));
            next.push(Value::Object(guest));
        }
    }
    let changed = next.len() != guests.len();
    let text = invalid.join(", ");
    let error_kind = if invalid.is_empty() {
        ""
    } else if invalid.len() == 1 {
        "single"
    } else {
        "multiple"
    };
    json!({
        "action": "commit",
        "guests": next,
        "guestsChanged": changed,
        "invalid": invalid,
        "text": text,
        "notes": notes,
        "accept": invalid.is_empty(),
        "errorKind": error_kind,
    })
}

// ---------------------------------------------------------------------------
// Event action
// ---------------------------------------------------------------------------

pub fn event_action_begin(event: &Value, verb: &str, request_id: &str) -> Value {
    let deleting = verb == "delete";
    let removing = verb == "remove";
    let recurring_instance = event.get("recurringInstance");
    let recurring = recurring_instance.is_some_and(|value| *value == Value::Bool(true));
    let auto_submit = !deleting
        && !removing
        && recurring_instance.is_some_and(|value| *value == Value::Bool(false));
    let response_kind = if verb == "accepted" {
        "yes"
    } else if verb == "tentative" {
        "maybe"
    } else {
        "no"
    };
    json!({
        "action": verb,
        "scope": "this",
        "requestId": request_id,
        "deleting": deleting,
        "removing": removing,
        "recurring": recurring,
        "responseKind": response_kind,
        "autoSubmit": auto_submit,
    })
}

pub fn event_action_submit(state: &Value) -> Value {
    if bool_of(state, "saving") {
        return json!({"proceed": false});
    }
    let occurrence = state.get("occurrence").cloned().unwrap_or(Value::Null);
    json!({
        "proceed": true,
        "saving": true,
        "failure": "",
        "key": str_of(&occurrence, "key"),
        "etag": str_of(&occurrence, "etag"),
        "action": str_of(state, "action"),
        "scope": str_of(state, "scope"),
        "requestId": str_of(state, "requestId"),
    })
}

pub fn event_action_consent(visible: bool, request_id: &str, id: &str, waiting: bool) -> Value {
    json!({
        "matches": visible && id == request_id,
        "waiting": waiting,
    })
}

pub fn event_action_created(
    state: &Value,
    id: &str,
    error: &str,
    ambiguous: bool,
) -> Value {
    let visible = bool_of(state, "visible");
    let request_id = str_of(state, "requestId");
    if !visible || id != request_id {
        return json!({"matches": false});
    }
    let removing = bool_of(state, "removing");
    let deleting = bool_of(state, "deleting");
    let completed_kind = if removing {
        "removed"
    } else if deleting {
        "deleted"
    } else {
        "responded"
    };
    json!({
        "matches": true,
        "saving": false,
        "waiting": false,
        "failure": error,
        "uncertain": ambiguous,
        "close": error.is_empty(),
        "completedKind": completed_kind,
    })
}

// ---------------------------------------------------------------------------
// Invitation
// ---------------------------------------------------------------------------

fn person_name(person: &Value) -> String {
    let name = str_of(person, "name");
    if !name.is_empty() {
        name
    } else {
        str_of(person, "email")
    }
}

fn has_byday_comma(rrule: &str) -> bool {
    let mut rest = rrule;
    while let Some(index) = rest.find("BYDAY=") {
        let after = &rest[index + 6..];
        let end = after
            .find(|c| c == ';' || c == ',')
            .unwrap_or(after.len());
        if end < after.len() && after.as_bytes()[end] == b',' {
            return true;
        }
        rest = &after[end..];
    }
    false
}

pub fn invitation_weekly_rrule(rrule: &[String]) -> bool {
    if rrule.len() != 1 {
        return false;
    }
    let rule = &rrule[0];
    rule.contains("FREQ=WEEKLY") && !has_byday_comma(rule)
}

pub fn invitation_weekly(c: &Value) -> bool {
    let rrule: Vec<String> = arr_of(c, "rrule")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    invitation_weekly_rrule(&rrule)
}

pub fn invitation_answer_plan(action: &str, value: &str, retry: bool) -> Value {
    match action {
        "inviteChanged" => json!({"asked": ""}),
        "reload" => json!({"refusal": "", "refused": false}),
        "answerFailed" => json!({
            "refusal": value,
            "refused": !retry,
            "asked": "",
        }),
        "answered" => json!({"refusal": "", "asked": value}),
        _ => json!({}),
    }
}

pub fn invitation_early_kind(c: &Value) -> &'static str {
    match c.get("kind").and_then(Value::as_str) {
        Some("notVouched") => "notVouched",
        Some("notInvited") => "notInvited",
        Some("unusable") => "unusable",
        _ => "",
    }
}

pub fn invitation_notice(c: &Value) -> Value {
    let organizer = c.get("organizer").cloned().unwrap_or(Value::Null);
    let method = str_of(c, "method");
    if method == "cancel" {
        return json!({"kind": "cancel", "organizer": organizer});
    }
    if method == "reply" {
        let Some(answer) = arr_of(c, "answers").first() else {
            return Value::Null;
        };
        let value = str_of(answer, "answer");
        if !matches!(value.as_str(), "yes" | "maybe" | "no") {
            return Value::Null;
        }
        return json!({
            "kind": "reply",
            "answer": value,
            "person": answer.clone(),
        });
    }
    if str_of(c, "outcome") == "older" {
        return json!({"kind": "older"});
    }
    if bool_of(c, "organizerChanged") {
        return json!({"kind": "organizerChanged", "organizer": organizer});
    }
    if bool_of(c, "updated") {
        return json!({
            "kind": "updated",
            "answer": str_of(c, "answer"),
            "organizer": organizer,
        });
    }
    Value::Null
}

pub fn invitation_when(c: &Value) -> Value {
    let kind = if bool_of(c, "allDay") {
        "allDay"
    } else if invitation_weekly(c) {
        "weekly"
    } else {
        "dated"
    };
    json!({"kind": kind})
}

pub fn invitation_repeat(c: &Value) -> Value {
    let kind = if arr_of(c, "rrule").is_empty() {
        "none"
    } else if invitation_weekly(c) {
        "weekly"
    } else {
        "regular"
    };
    json!({"kind": kind})
}

pub fn invitation_status(input: &Value) -> Value {
    let c = input.get("c").cloned().unwrap_or(Value::Null);
    let refusal = str_of(input, "refusal");
    if !refusal.is_empty() {
        return json!({"kind": "refusal", "refusal": refusal});
    }
    if bool_of(input, "ended") {
        return json!({"kind": "ended"});
    }
    let offline = bool_of(input, "offline");
    match str_of(&c, "delivery").as_str() {
        "queued" => {
            if offline {
                return json!({"kind": "queuedOffline"});
            }
            return json!({"kind": "sending"});
        }
        "sending" => return json!({"kind": "sending"}),
        "failed" => {
            return json!({"kind": "failed", "reason": str_of(&c, "reason")});
        }
        "sent" => {
            if invitation_weekly(&c) {
                return json!({
                    "kind": "sentWeekly",
                    "startMs": c.get("startMs").cloned().unwrap_or(Value::Null),
                });
            }
            return json!({
                "kind": "sent",
                "organizer": c.get("organizer").cloned().unwrap_or(Value::Null),
            });
        }
        _ => {}
    }
    let answered = !matches!(c.get("answer"), Some(Value::String(answer)) if answer.is_empty());
    if answered {
        return json!({"kind": "answered"});
    }
    Value::Null
}

pub fn invitation_agenda(input: &Value) -> Value {
    let c = input.get("c").cloned().unwrap_or(Value::Null);
    if bool_of(&c, "allDay") || !c.get("startMs").is_some_and(client_truthy) {
        return Value::Null;
    }
    let start_hours = opt_num(input, "startHours").unwrap_or(0.0);
    let end_hours = opt_num(input, "endHours").unwrap_or(start_hours);
    let mine_start = start_hours;
    let mine_end = (start_hours + 0.25).max(end_hours);
    let from = (mine_start.floor() - 1.0).max(0.0);
    let to = (mine_end.ceil() + 1.0).max(from + 4.0).min(24.0);
    let cancel = str_of(&c, "method") == "cancel";
    let answer = str_of(input, "answer");
    let pending = bool_of(input, "pending");
    let title = str_of(&c, "title");
    let c_start = opt_num(&c, "startMs");
    let mut others: Vec<Map<String, Value>> = Vec::new();
    let mut clash_index: Option<usize> = None;
    for event in arr_of(input, "events") {
        if bool_of(event, "allDay")
            || !event.get("startMs").is_some_and(client_truthy)
            || !event.get("endMs").is_some_and(client_truthy)
        {
            continue;
        }
        let same_event = str_of(event, "title") == title
            && opt_num(event, "startMs") == c_start;
        if same_event {
            continue;
        }
        let start = num_of(event, "startMinute") / 60.0;
        let end = num_of(event, "endMinute") / 60.0;
        if !(end > from && start < to) {
            continue;
        }
        let index = others.len();
        if !cancel && clash_index.is_none() && start < mine_end && end > mine_start {
            clash_index = Some(index);
        }
        let mut item = Map::new();
        item.insert("start".into(), number_json(start));
        item.insert("end".into(), number_json(end));
        item.insert("event".into(), event.clone());
        others.push(item);
    }
    let mine_cols = clash_index.is_some();
    let px = if mine_cols { 44 } else { 36 };
    let mut others_out = Vec::new();
    for (index, mut item) in others.into_iter().enumerate() {
        if Some(index) == clash_index {
            item.insert("cols".into(), json!(2));
            item.insert("col".into(), json!(1));
        }
        others_out.push(Value::Object(item));
    }
    let mut mine = Map::new();
    mine.insert("start".into(), number_json(mine_start));
    mine.insert("end".into(), number_json(mine_end));
    mine.insert(
        "response".into(),
        Value::String(if cancel {
            String::new()
        } else if !answer.is_empty() {
            answer
        } else {
            "none".into()
        }),
    );
    if mine_cols {
        mine.insert("cols".into(), json!(2));
        mine.insert("col".into(), json!(0));
    }
    let _ = pending;
    json!({
        "exists": true,
        "from": from as i64,
        "to": to as i64,
        "px": px,
        "cancel": cancel,
        "clash": clash_index.is_some(),
        "clashIndex": clash_index.map(|i| i as i64),
        "mine": Value::Object(mine),
        "others": others_out,
    })
}

pub fn invitation_state(input: &Value) -> Value {
    let c = input.get("c").cloned().unwrap_or(Value::Null);
    let now = opt_num(input, "now").unwrap_or(f64::NAN);
    let end_ms = opt_num(input, "endMs");
    let ended = end_ms.is_some_and(|end| end <= now);
    let cancelled = str_of(&c, "method") == "cancel";
    let reply = str_of(&c, "method") == "reply";
    let delivery = str_of(&c, "delivery");
    let pending = delivery == "queued" || delivery == "sending";
    let asked = str_of(input, "asked");
    let answer = if !asked.is_empty() {
        asked
    } else {
        c.get("answer").and_then(Value::as_str).unwrap_or("").to_string()
    };
    let refused = bool_of(input, "refused");
    let negative_id = c.get("id").and_then(Value::as_f64).is_some_and(|id| id < 0.0);
    let disabled = ended || refused || negative_id;
    let open_cal = reply || delivery == "failed";
    let tally = c.get("tally").cloned().unwrap_or_else(|| json!({}));
    let tally_keys: Vec<&str> = ["yes", "maybe", "no", "none"]
        .into_iter()
        .filter(|key| {
            tally
                .get(*key)
                .and_then(Value::as_f64)
                .is_some_and(|count| count > 0.0)
        })
        .collect();
    json!({
        "ended": ended,
        "cancelled": cancelled,
        "reply": reply,
        "pending": pending,
        "answer": answer,
        "disabled": disabled,
        "bar": !cancelled,
        "openCal": open_cal,
        "tallyKeys": tally_keys,
    })
}

// ---------------------------------------------------------------------------
// Week sidebar
// ---------------------------------------------------------------------------

pub fn sidebar_select(shared: bool, year: i32, month: i32, day: i32) -> Value {
    json!({
        "setMonthShown": !shared,
        "value": parts_json((year, month, day)),
    })
}

pub fn sidebar_expand(shared: bool, key: &str) -> Value {
    json!({
        "setOpenAccount": !shared,
        "key": key,
    })
}

pub fn sidebar_follow(shared: bool, year: i32, month: i32, day: i32) -> Value {
    json!({
        "setMonthShown": !shared,
        "month": parts_json((year, month, 1)),
        "keyboard": parts_json((year, month, day)),
    })
}

pub fn sidebar_focus_day(
    shared: bool,
    year: i32,
    month: i32,
    day: i32,
    shown_year: i32,
    shown_month: i32,
) -> Value {
    let change = year != shown_year || month != shown_month;
    json!({
        "setMonthShown": !shared && change,
        "keyboard": parts_json((year, month, day)),
        "changeMonth": change,
        "month": parts_json((year, month, 1)),
    })
}

pub fn sidebar_move_month(shared: bool, year: i32, month: i32, step: i32) -> Value {
    let target = add_months_first(year, month, step);
    json!({
        "setMonthShown": !shared,
        "month": parts_json(target),
    })
}

pub fn sidebar_open_menu(calendar_json: &str, calendar_key: &str, keyboard: bool) -> Value {
    let Ok(calendar) = serde_json::from_str::<Value>(calendar_json) else {
        return json!({"open": false});
    };
    if !client_truthy(&calendar) {
        return json!({"open": false});
    }
    json!({
        "open": true,
        "refocusKey": "",
        "calendarKey": calendar_key,
        "keyboard": keyboard,
    })
}

pub fn sidebar_color_menu(menu_calendar_json: &str) -> Value {
    let Ok(calendar) = serde_json::from_str::<Value>(menu_calendar_json) else {
        return json!({"open": false});
    };
    json!({"open": client_truthy(&calendar)})
}

pub fn sidebar_set_groups(shared: bool, keys: &[String]) -> Value {
    json!({
        "setOpenGroups": !shared,
        "openGroups": keys,
    })
}

pub fn sidebar_toggle_groups(input: &Value, account_key: &str, open: bool, all: bool) -> Value {
    let shared = bool_of(input, "sharedSelection");
    let open_groups: Vec<String> = arr_of(input, "openGroups")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let keys: Vec<String> = if all {
        arr_of(input, "accounts")
            .iter()
            .map(|account| str_of(account, "key"))
            .collect()
    } else {
        vec![account_key.to_string()]
    };
    let result = if open {
        let mut result = open_groups.clone();
        for key in keys {
            if !result.contains(&key) {
                result.push(key);
            }
        }
        result
    } else {
        open_groups
            .into_iter()
            .filter(|key| !keys.contains(key))
            .collect()
    };
    json!({
        "setOpenGroups": !shared,
        "openGroups": result,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_day_crosses_months_and_years() {
        assert_eq!(shift_day("2026-11-16", 7), "2026-11-23");
        assert_eq!(shift_day("2026-12-31", 1), "2027-01-01");
        assert_eq!(shift_day("2027-03-01", -1), "2027-02-28");
        assert_eq!(shift_day("bad", 1), "");
    }

    #[test]
    fn editor_begin_maps_guests_and_all_day_bounds() {
        let event = json!({
            "title": "Review",
            "allDay": true,
            "startDate": "2024-03-08",
            "endDate": "2024-03-12",
            "guests": [
                {"email": "host@example.com", "name": "Host", "status": "organizer"},
                {"name": "Only Name", "status": "unanswered"},
                {"name": "name@example.com", "status": "accepted"}
            ]
        });
        let plan = editor_begin(&event);
        assert_eq!(plan["allDayEnd"], "2024-03-11");
        assert_eq!(plan["guests"][0]["email"], "host@example.com");
        assert_eq!(plan["guests"][0]["organizer"], true);
        assert_eq!(plan["guests"][1]["email"], "");
        assert_eq!(plan["guests"][2]["email"], "name@example.com");
    }

    #[test]
    fn editor_submit_plan_tracks_removed_guests_and_dates() {
        let occurrence = json!({
            "key": "e:1", "etag": "v1", "allDay": false,
            "startMs": 1000, "endMs": 2000,
            "guests": [
                {"email": "host@example.com", "status": "organizer"},
                {"email": "old@example.com", "status": "accepted"},
                {"email": "keep@example.com", "status": "accepted"}
            ]
        });
        let state = json!({
            "saving": false, "title": "  New title  ",
            "startMs": 1000, "endMs": 3000, "startDay": "2026-11-12", "endDay": "2026-11-12",
            "occurrence": occurrence, "guests": ["KEEP@example.com", "new@example.com"],
            "addMeet": true
        });
        let plan = editor_submit_plan(&state);
        assert_eq!(plan["action"], "submit");
        assert_eq!(plan["payload"]["title"], "New title");
        assert_eq!(plan["payload"]["startMs"], 1000);
        assert_eq!(plan["payload"]["endMs"], 3000);
        assert_eq!(plan["payload"]["guests"], json!(["KEEP@example.com", "new@example.com"]));
        assert_eq!(plan["payload"]["removedGuests"], json!(["old@example.com"]));

        let mut invalid = state.clone();
        invalid["endMs"] = json!(900);
        assert_eq!(editor_submit_plan(&invalid)["failureKind"], "endAfterStart");

        let all_day = json!({
            "saving": false, "title": "Trip", "allDay": true,
            "startMs": 100, "endMs": 100, "startDay": "2024-03-10", "endDay": "2024-03-10",
            "occurrence": {"key": "e:2", "allDay": true, "startDate": "2024-03-08", "endDate": "2024-03-11", "guests": []},
            "guests": [], "addMeet": false
        });
        let plan = editor_submit_plan(&all_day);
        assert_eq!(plan["action"], "submit");
        assert_eq!(plan["payload"]["startDate"], "2024-03-10");
        assert_eq!(plan["payload"]["endDate"], "2024-03-11");
    }

    #[test]
    fn editor_kept_length_and_move_start() {
        let occurrence = json!({"allDay": false, "startMs": 1000, "endMs": 2000});
        assert_eq!(editor_kept_length(false, 3000.0, 4000.0, &occurrence), 1000.0);
        assert_eq!(editor_kept_length(false, 3000.0, 2000.0, &occurrence), 1000.0);
        let moved = editor_move_start(&occurrence, 3000.0, 4000.0, 5000.0);
        assert_eq!(moved["startMs"], 5000);
        assert_eq!(moved["endMs"], 6000);
        let all_day = json!({"allDay": true, "startDate": "2024-03-08", "endDate": "2024-03-11"});
        assert_eq!(editor_kept_length(true, 0.0, 0.0, &all_day), 0.0);
        assert_eq!(editor_kept_length(true, 0.0, -86_400_000.0, &all_day), 2.0 * 86_400_000.0);
    }

    #[test]
    fn editor_start_instant_prefers_own_when_minute_matches() {
        assert_eq!(
            editor_start_instant(Some(111.0), "2026-11-12", 600, 222.0, "2026-11-12", 600, 600),
            111.0
        );
        assert_eq!(
            editor_start_instant(Some(111.0), "2026-11-12", 600, 222.0, "2026-11-12", 601, 601),
            222.0
        );
        assert_eq!(
            editor_start_instant(None, "", -1, 222.0, "2026-11-12", 600, 600),
            222.0
        );
    }

    #[test]
    fn quick_create_day_math_and_derive() {
        assert_eq!(quick_create_day_after(2026, 12, 31, 1)["year"], 2027);
        assert_eq!(quick_create_day_after(2026, 12, 31, 1)["month"], 1);
        assert_eq!(quick_create_day_after(2026, 12, 31, 1)["day"], 1);
        assert_eq!(quick_create_days_to(2026, 11, 12, 2026, 11, 14), 2);
        let derived = quick_create_derived(&json!({
            "allDay": false, "startMinute": 600, "endMinute": 660,
            "clockStartOk": true, "clockEndOk": true, "startBeforeEnd": true,
            "title": "Plan", "saving": false, "repeatError": false, "calendarKnown": true,
            "startMs": 1_000_000.0, "endMs": 4_600_000.0
        }));
        assert_eq!(derived["validRange"], true);
        assert_eq!(derived["canSave"], true);
        assert_eq!(derived["durationMinutes"], 60);
        let invalid = quick_create_derived(&json!({
            "allDay": true, "extraDays": -1, "title": "Plan", "calendarKnown": true
        }));
        assert_eq!(invalid["validRange"], false);
        assert_eq!(invalid["rangeErrorKind"], "endDate");
    }

    #[test]
    fn quick_create_submit_and_restore() {
        let plan = quick_create_submit_plan(&json!({
            "canSave": true, "calendarKey": "c:1", "title": " Trip ", "requestId": "r1",
            "guests": ["a@example.com"], "addMeet": true, "allDay": true, "extraDays": 1,
            "day": {"year": 2026, "month": 12, "day": 31}, "rule": ""
        }));
        assert_eq!(plan["action"], "allDay");
        assert_eq!(plan["startDate"], "2026-12-31");
        assert_eq!(plan["endDate"], "2027-01-02");
        assert_eq!(plan["guestsJson"], "[\"a@example.com\"]");
        assert_eq!(plan["title"], "Trip");
        assert_eq!(plan["recurrenceJson"], "");

        let fields = json!({
            "title": "Draft", "calendarKey": "c:1", "requestId": "r1",
            "guestText": "pending@", "guestList": [], "addMeet": true, "allDay": true,
            "extraDays": 2, "uncertain": true, "errorText": "err",
            "repeat": {"preset": "custom", "frequency": "WEEKLY", "weekdays": [1],
                "autoDay": 1, "ending": "count", "monthly": "date",
                "until": "2026-12-12", "untilPicked": true, "interval": "3", "count": "5"}
        });
        let restored = quick_create_restore_fields(&fields, 540, 600);
        assert_eq!(restored["startMinute"], 540);
        assert_eq!(restored["endMinute"], 600);
        assert_eq!(restored["adding"], true);
        assert_eq!(restored["repeat"]["intervalText"], "3");
        assert_eq!(restored["repeat"]["untilPicked"], true);
    }

    #[test]
    fn quick_create_turn_and_finish() {
        let turned = quick_create_turn_start(600, 660, 630);
        assert_eq!(turned["startMinute"], 630);
        assert_eq!(turned["endMinute"], 690);
        let clamped = quick_create_turn_start(1380, 1440, 1410);
        assert_eq!(clamped["endMinute"], 1440);
        let finished = quick_create_finish_plan("r1", "r1", "", false);
        assert_eq!(finished["matches"], true);
        assert_eq!(finished["close"], true);
        assert_eq!(quick_create_finish_plan("r1", "r2", "bad", true)["matches"], false);
    }

    #[test]
    fn recurrence_rule_error_and_overlap() {
        let base = json!({
            "year": 2027, "month": 1, "day": 13,
            "preset": "workdays", "frequency": "WEEKLY", "weekdays": [1, 2],
            "ending": "never", "monthly": "date", "until": "2027-02-13",
            "untilPicked": false, "intervalText": "1", "countText": "10",
            "intervalAcceptable": true, "countAcceptable": true, "eventDays": 1
        });
        let state = recurrence_state(&base);
        assert_eq!(state["startDay"], 3);
        assert_eq!(state["weekOfMonth"], 2);
        assert_eq!(state["errorKind"], "");
        assert_eq!(state["rule"]["weekdays"], json!([1, 2, 3, 4, 5]));
        assert_eq!(state["overlaps"], false);

        let mut saturday = base.clone();
        saturday["day"] = json!(16);
        saturday["preset"] = json!("workdays");
        assert_eq!(recurrence_state(&saturday)["errorKind"], "weekday");

        let mut custom = base.clone();
        custom["preset"] = json!("custom");
        custom["frequency"] = json!("DAILY");
        custom["intervalText"] = json!("1");
        custom["intervalAcceptable"] = json!(true);
        custom["eventDays"] = json!(2);
        assert_eq!(recurrence_state(&custom)["overlaps"], true);

        let mut count = custom.clone();
        count["ending"] = json!("count");
        count["countText"] = json!("731");
        count["countAcceptable"] = json!(false);
        assert_eq!(recurrence_state(&count)["errorKind"], "count");

        let reset = recurrence_reset(2027, 1, 13);
        assert_eq!(reset["weekdays"], json!([3]));
        assert_eq!(reset["autoDay"], 3);
        assert_eq!(reset["until"], "2027-02-13");
        assert_eq!(recurrence_default_until(2027, 1, 31), "2027-03-03");
    }

    #[test]
    fn recurrence_follow_start_keeps_chosen_days() {
        let next = recurrence_follow_start(&[6, 1], 6, 2);
        assert_eq!(next["weekdays"], json!([1, 2]));
        assert_eq!(next["autoDay"], 2);
        let kept = recurrence_follow_start(&[1, 2], 2, 4);
        assert_eq!(kept["weekdays"], json!([1, 4]));
        assert_eq!(kept["autoDay"], 4);
        assert_eq!(recurrence_follow_start(&[], 0, 3)["weekdays"], json!([]));
    }

    #[test]
    fn guest_rules() {
        assert_eq!(guest_quoted("Haddad, Lina"), "\"Haddad, Lina\"");
        assert_eq!(guest_quoted("Lina \"L\""), "\"Lina L\"");
        assert_eq!(guest_quoted("Lina"), "Lina");
        assert!(!guest_inside_address("\"Haddad, Lina\" <lina@example.com>"));
        assert!(!guest_inside_address("\"Haddad, Lina\" <lina@example.com>, "));
        assert!(guest_inside_address("<lina@example.com"));
        assert!(!guest_inside_address("lina@example.com"));
        assert!(guest_removable(r#"{"email":"a@example.com","organizer":false}"#));
        assert!(!guest_removable(r#"{"email":"a@example.com","organizer":true}"#));
        assert!(!guest_removable(r#"{"name":"Room 4","organizer":false}"#));
    }

    #[test]
    fn guest_commit_plan_notes_and_invalid() {
        let recipients = r#"[
            {"email":"A@EXAMPLE.COM","name":"A","invalid":false},
            {"email":"New@Example.com","name":"New","invalid":false},
            {"email":"Me@Example.com","name":"Me","invalid":false},
            {"email":"bad@","name":"bad@","invalid":true},
            {"email":"lina@example.com","name":"Haddad, Lina","invalid":false}
        ]"#;
        let plan = guest_commit_plan(&json!({
            "text": "ignored",
            "guests": [
                {"email": "a@example.com", "name": "A", "organizer": false},
                {"email": "host@example.com", "name": "Host", "organizer": true}
            ],
            "organizers": ["me@example.com"],
            "recipients": recipients
        }));
        assert_eq!(plan["accept"], false);
        assert_eq!(plan["errorKind"], "single");
        assert_eq!(plan["text"], "bad@");
        assert_eq!(plan["guestsChanged"], true);
        assert_eq!(plan["guests"].as_array().unwrap().len(), 4);
        assert_eq!(plan["notes"][0], json!({"email": "a@example.com", "kind": "duplicate"}));
        assert_eq!(plan["notes"][1], json!({"email": "Me@Example.com", "kind": "organizer"}));
        assert_eq!(plan["guests"][3]["name"], "Haddad, Lina");

        let empty = guest_commit_plan(&json!({"text": "   ", "guests": [], "organizers": []}));
        assert_eq!(empty["action"], "empty");
    }

    #[test]
    fn workspace_read_and_validation() {
        let state = json!({"reading": false, "persistent": true, "hasRead": true});
        assert_eq!(workspace_read(&state)["action"], "read");
        let no_model = json!({"reading": false, "persistent": true, "hasRead": false});
        assert_eq!(workspace_read(&no_model)["action"], "none");

        let draft = json!({
            "version": 1, "kind": "create", "calendarKey": "c:1",
            "fields": {"requestId": "r1"}
        });
        let result = workspace_read_result(
            &json!({"retained": null, "snapshot": null}),
            &draft.to_string(),
            true,
        );
        assert_eq!(result["readFailed"], false);
        assert_eq!(result["savedKey"], "c:1");
        assert_eq!(result["retained"]["kind"], "create");

        let bad = workspace_read_result(
            &json!({"retained": null, "snapshot": null}),
            &json!({"version": 2, "kind": "create", "calendarKey": "c:1"}).to_string(),
            true,
        );
        assert_eq!(bad["readFailed"], true);
        let failed = workspace_read_result(&json!({}), "", false);
        assert_eq!(failed["readFailed"], true);

        let skipped = workspace_read_result(
            &json!({"retained": null, "snapshot": {"kind": "create"}}),
            &draft.to_string(),
            true,
        );
        assert_eq!(skipped["readFailed"], false);
        assert!(skipped.get("retained").is_none());
    }

    #[test]
    fn workspace_prepare_and_leave_cycle() {
        let base = json!({
            "persistent": true, "hasSave": true, "leaveApproved": false, "writing": false,
            "acknowledgements": [], "savedKey": "", "destination": "", "writingKey": "", "writingJson": "",
            "retained": null, "suspending": false, "failedWrite": null
        });
        let snapshot = json!({"version": 1, "kind": "create", "calendarKey": "c:1", "fields": {"requestId": "r1"}});
        let snapshot_json = snapshot.to_string();
        let wait = workspace_prepare(&base, "mail", &snapshot_json);
        assert_eq!(wait["action"], "wait");
        assert_eq!(wait["returnValue"], false);
        assert_eq!(wait["destination"], "mail");
        assert_eq!(wait["writing"], true);
        assert_eq!(wait["acknowledgements"].as_array().unwrap().len(), 1);

        let mut writing = base.clone();
        writing["writing"] = json!(true);
        writing["destination"] = json!("mail");
        writing["writingKey"] = json!("c:1");
        writing["writingJson"] = json!(snapshot_json);
        writing["acknowledgements"] = wait["acknowledgements"].clone();
        let finished = workspace_write_finished(&writing, &snapshot_json, true, false);
        assert_eq!(finished["action"], "leave");
        assert_eq!(finished["fields"]["writing"], false);
        assert_eq!(finished["fields"]["savedKey"], "c:1");
        assert_eq!(finished["leaveReady"], "mail");
        assert_eq!(finished["suspend"]["retained"]["calendarKey"], "c:1");

        let failed = workspace_write_finished(&writing, &snapshot_json, false, false);
        assert_eq!(failed["openWarning"], true);
        assert_eq!(failed["fields"]["writing"], false);
        assert!(failed.get("leaveReady").is_none());

        let changed_json = json!({"version": 1, "kind": "create", "calendarKey": "c:1", "fields": {"requestId": "r1", "title": "New"}}).to_string();
        let changed = workspace_write_finished(&writing, &changed_json, true, false);
        assert_eq!(changed["action"], "wait");
        assert_eq!(changed["fields"]["writing"], true);
        assert_eq!(changed["command"]["json"], changed_json);

        let approved = json!({"leaveApproved": true});
        let skipped = workspace_prepare(&approved, "mail", &snapshot_json);
        assert_eq!(skipped["returnValue"], true);
        assert_eq!(skipped["leaveApproved"], false);

        let non_persistent = json!({"persistent": false, "hasSave": true, "leaveApproved": false});
        let allow = workspace_prepare(&non_persistent, "mail", &snapshot_json);
        assert_eq!(allow["returnValue"], true);
        assert_eq!(allow["suspend"]["retained"]["calendarKey"], "c:1");
    }

    #[test]
    fn workspace_clear_form_closed_and_events() {
        let state = json!({
            "hasSave": true, "savedKey": "c:1", "suspending": false,
            "acknowledgements": [], "destination": "mail"
        });
        let clear = workspace_clear(&state);
        assert_eq!(clear["action"], "enqueue");
        assert_eq!(clear["savedKey"], "");
        assert_eq!(clear["command"]["key"], "c:1");
        let closed = workspace_form_closed(&state);
        assert_eq!(closed["action"], "clear");
        assert_eq!(closed["destination"], "");
        let suspending = json!({"suspending": true, "savedKey": "c:1", "hasSave": true});
        assert_eq!(workspace_form_closed(&suspending)["suspending"], false);
        assert_eq!(workspace_form_closed(&suspending)["action"], "none");

        let draft = json!({
            "version": 1, "kind": "create", "calendarKey": "c:1",
            "fields": {"requestId": "r1", "title": "Keep"}
        });
        let event_state = json!({
            "retained": draft, "persistent": true, "hasSave": true,
            "savedKey": "c:1", "acknowledgements": [], "snapshot": null
        });
        let update = workspace_event_finished(&event_state, "r1", "Server unavailable", true);
        assert_eq!(update["action"], "update");
        assert_eq!(update["retained"]["fields"]["uncertain"], true);
        assert_eq!(update["retained"]["fields"]["errorText"], "Server unavailable");
        assert_eq!(update["acknowledgements"].as_array().unwrap().len(), 1);
        assert_eq!(update["command"]["key"], "c:1");

        let done = workspace_event_finished(&event_state, "r1", "", false);
        assert_eq!(done["action"], "cleared");
        assert_eq!(done["retained"], Value::Null);
        assert_eq!(done["savedKey"], "");
        assert_eq!(done["command"]["key"], "c:1");
        let mismatch = workspace_event_finished(&event_state, "other", "", false);
        assert_eq!(mismatch["action"], "none");
    }

    #[test]
    fn workspace_retry_and_suspend_cancel() {
        let command = json!({"purpose": "leave", "key": "c:1", "json": "{}"});
        let failed = json!({"failedWrite": command, "acknowledgements": []});
        let retry = workspace_retry(&failed);
        assert_eq!(retry["action"], "enqueue");
        assert_eq!(retry["failedWrite"], Value::Null);
        assert_eq!(retry["acknowledgements"].as_array().unwrap().len(), 1);
        let retry_read = workspace_retry(&json!({
            "failedWrite": null, "reading": false, "persistent": true, "hasRead": true
        }));
        assert_eq!(retry_read["action"], "read");

        let snapshot = json!({"version": 1, "kind": "edit", "calendarKey": "c:1"});
        let suspended = workspace_suspend(&snapshot.to_string());
        assert_eq!(suspended["action"], "suspend");
        assert_eq!(suspended["kind"], "edit");
        assert_eq!(workspace_suspend("")["action"], "none");
        let cancelled = workspace_cancel(true);
        assert_eq!(cancelled["destination"], "");
        assert_eq!(cancelled["closeWarning"], true);
    }

    #[test]
    fn event_action_plans() {
        let deletion = event_action_begin(&json!({"key": "e:1", "recurringInstance": true}), "delete", "r1");
        assert_eq!(deletion["deleting"], true);
        assert_eq!(deletion["recurring"], true);
        assert_eq!(deletion["autoSubmit"], false);
        let response = event_action_begin(&json!({"key": "e:1", "recurringInstance": false}), "accepted", "r2");
        assert_eq!(response["autoSubmit"], true);
        assert_eq!(response["responseKind"], "yes");
        assert_eq!(response["scope"], "this");

        let submit = event_action_submit(&json!({
            "saving": false, "occurrence": {"key": "e:1", "etag": "v1"},
            "action": "delete", "scope": "this", "requestId": "r1"
        }));
        assert_eq!(submit["proceed"], true);
        assert_eq!(submit["key"], "e:1");
        assert_eq!(submit["etag"], "v1");
        assert_eq!(event_action_submit(&json!({"saving": true}))["proceed"], false);

        assert_eq!(event_action_consent(true, "r1", "r1", true)["matches"], true);
        assert_eq!(event_action_consent(true, "r1", "r2", true)["matches"], false);

        let created = event_action_created(
            &json!({"visible": true, "requestId": "r1", "removing": true, "deleting": false}),
            "r1", "", false,
        );
        assert_eq!(created["matches"], true);
        assert_eq!(created["completedKind"], "removed");
        assert_eq!(created["close"], true);
        let ambiguous = event_action_created(
            &json!({"visible": true, "requestId": "r1", "removing": false, "deleting": true}),
            "r1", "Try again", true,
        );
        assert_eq!(ambiguous["uncertain"], true);
        assert_eq!(ambiguous["close"], false);
    }

    #[test]
    fn invitation_decisions() {
        let weekly = json!({"rrule": ["RRULE:FREQ=WEEKLY;COUNT=3"]});
        assert!(invitation_weekly(&weekly));
        let multi = json!({"rrule": ["RRULE:FREQ=WEEKLY;BYDAY=MO,WE"]});
        assert!(!invitation_weekly(&multi));
        let other = json!({"rrule": ["RRULE:FREQ=MONTHLY"]});
        assert!(!invitation_weekly(&other));
        assert_eq!(invitation_when(&json!({"allDay": true}))["kind"], "allDay");
        assert_eq!(invitation_when(&weekly)["kind"], "weekly");
        assert_eq!(invitation_repeat(&json!({"rrule": []}))["kind"], "none");

        assert_eq!(
            invitation_answer_plan("inviteChanged", "", true)["asked"],
            ""
        );
        let answered = invitation_answer_plan("answered", "maybe", true);
        assert_eq!(answered["refusal"], "");
        assert_eq!(answered["asked"], "maybe");
        let failed = invitation_answer_plan("answerFailed", "Could not send", false);
        assert_eq!(failed["refusal"], "Could not send");
        assert_eq!(failed["refused"], true);
        assert_eq!(failed["asked"], "");
        let reload = invitation_answer_plan("reload", "", true);
        assert_eq!(reload["refusal"], "");
        assert_eq!(reload["refused"], false);
        assert_eq!(editor_boundary_mode(true), "date");
        assert_eq!(editor_boundary_mode(false), "dateTime");

        let organizer = json!({"name": "Lina Haddad", "email": "lina@example.com"});
        let base = json!({
            "id": 7, "kind": "event", "method": "request", "answer": "", "delivery": "",
            "title": "Review", "startMs": 1000.0, "endMs": 2000.0,
            "organizer": organizer, "rrule": [], "answers": [],
            "tally": {"yes": 2, "maybe": 0, "no": 0, "none": 1}
        });
        assert_eq!(invitation_early_kind(&base), "");
        assert_eq!(invitation_early_kind(&json!({"kind": "notVouched"})), "notVouched");

        let state = invitation_state(&json!({
            "c": base, "now": 2500.0, "asked": "maybe", "refused": false, "endMs": 2000.0
        }));
        assert_eq!(state["ended"], true);
        assert_eq!(state["answer"], "maybe");
        assert_eq!(state["disabled"], true);
        assert_eq!(state["tallyKeys"], json!(["yes", "none"]));
        assert_eq!(state["bar"], true);

        let status = invitation_status(&json!({"c": base, "refusal": "", "offline": false, "ended": false}));
        assert_eq!(status, Value::Null);
        let answered_status = invitation_status(&json!({
            "c": {"delivery": "", "answer": "yes"},
            "refusal": "", "offline": false, "ended": false
        }));
        assert_eq!(answered_status["kind"], "answered");
        let failed = invitation_status(&json!({
            "c": {"delivery": "failed", "reason": "No net"},
            "refusal": "", "offline": false, "ended": false
        }));
        assert_eq!(failed["kind"], "failed");
        assert_eq!(failed["reason"], "No net");

        let notice = invitation_notice(&json!({
            "method": "reply", "answers": [{"name": "Omar", "email": "o@example.com", "answer": "yes"}]
        }));
        assert_eq!(notice["kind"], "reply");
        assert_eq!(notice["answer"], "yes");
        assert_eq!(notice["person"]["name"], "Omar");
        assert_eq!(invitation_notice(&json!({"method": "cancel"}))["kind"], "cancel");
        assert_eq!(invitation_notice(&json!({"outcome": "older"}))["kind"], "older");
    }

    #[test]
    fn invitation_agenda_marks_clash_and_window() {
        let c = json!({
            "title": "Review", "startMs": 1000.0, "method": "request"
        });
        let day = json!({
            "events": [
                {"title": "Lunch", "startMs": 500.0, "endMs": 750.0, "startMinute": 780, "endMinute": 825, "tone": 1},
                {"title": "Busy", "startMs": 1200.0, "endMs": 1500.0, "startMinute": 870, "endMinute": 900, "tone": 2},
                {"title": "Review", "startMs": 1000.0, "endMs": 2000.0, "startMinute": 840, "endMinute": 900, "tone": 2}
            ]
        });
        let plan = invitation_agenda(&json!({
            "c": c, "events": day["events"].clone(), "startHours": 14.0, "endHours": 15.0,
            "answer": "", "pending": false
        }));
        assert_eq!(plan["exists"], true);
        assert_eq!(plan["from"], 13);
        assert_eq!(plan["to"], 17);
        assert_eq!(plan["clash"], true);
        assert_eq!(plan["px"], 44);
        assert_eq!(plan["mine"]["cols"], 2);
        assert_eq!(plan["others"][1]["cols"], 2);
        assert_eq!(plan["others"][1]["col"], 1);
        assert_eq!(plan["others"].as_array().unwrap().len(), 2);
        assert_eq!(plan["mine"]["response"], "none");
        let all_day = invitation_agenda(&json!({"c": {"allDay": true, "startMs": 1000.0}, "events": []}));
        assert_eq!(all_day, Value::Null);
    }

    #[test]
    fn sidebar_state_plans() {
        assert_eq!(sidebar_select(true, 2026, 11, 12)["setMonthShown"], false);
        assert_eq!(sidebar_select(false, 2026, 11, 12)["setMonthShown"], true);
        assert_eq!(sidebar_expand(false, "a:1")["setOpenAccount"], true);
        assert_eq!(sidebar_move_month(false, 2026, 12, 1)["month"], json!({"year": 2027, "month": 1, "day": 1}));
        assert_eq!(sidebar_move_month(false, 2026, 1, -1)["month"], json!({"year": 2025, "month": 12, "day": 1}));
        let focus = sidebar_focus_day(false, 2026, 11, 12, 2026, 10);
        assert_eq!(focus["changeMonth"], true);
        assert_eq!(focus["month"], json!({"year": 2026, "month": 11, "day": 1}));
        assert_eq!(sidebar_follow(true, 2026, 11, 12)["month"]["day"], 1);
        assert_eq!(sidebar_follow(true, 2026, 11, 12)["setMonthShown"], false);
        assert_eq!(sidebar_open_menu(r#"{"key":"c:1"}"#, "c:1", true)["open"], true);
        assert_eq!(sidebar_open_menu("null", "", false)["open"], false);
        assert_eq!(sidebar_color_menu(r#"{"key":"c:1"}"#)["open"], true);
        assert_eq!(sidebar_color_menu("null")["open"], false);
        assert_eq!(sidebar_set_groups(true, &["a".into()])["setOpenGroups"], false);

        let toggle = sidebar_toggle_groups(
            &json!({"sharedSelection": false, "openGroups": ["a"], "accounts": [{"key": "a"}, {"key": "b"}]}),
            "b", true, true,
        );
        assert_eq!(toggle["openGroups"], json!(["a", "b"]));
        let close = sidebar_toggle_groups(
            &json!({"sharedSelection": false, "openGroups": ["a", "b"], "accounts": [{"key": "a"}, {"key": "b"}]}),
            "a", false, true,
        );
        assert_eq!(close["openGroups"], json!([]));
    }
}
