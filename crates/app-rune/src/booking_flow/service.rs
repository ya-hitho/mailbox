//! Real profile wiring for the Rune booking flow. The service speaks JSON for Rune so this
//! crate does not depend on the booking wire crate; every call goes through the same
//! `Bookings` state as the Qt screens.

use std::collections::BTreeMap;

use mailbox_app_core::booking_ui;
use mailbox_app_core::service::booking::{bookings, link_base, Consent, Refusal};
use mailbox_app_core::service::Service;
use serde_json::{Value, json};

use super::json::Json;
use super::state::{
    schedule_from_json, BookingAnswer, BookingFlowState, BookingRow, CalendarChoice, FlowPage,
    Schedule, SetupStep, SlugState,
};
use super::state::{BookingAccount, BookingCalendar};

struct BrowserConsent;

impl Consent for BrowserConsent {
    fn browser(&self, _account: mailbox_core::contract::model::AccountId, url: &str) {
        let _ = std::process::Command::new("xdg-open")
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn number(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn service_base_url() -> String {
    let base = link_base();
    let base = base.trim();
    if base.is_empty() {
        "https://mailbox.example/book".to_string()
    } else if base.starts_with("http://") || base.starts_with("https://") {
        base.trim_end_matches('/').to_string()
    } else {
        format!("https://{}", base.trim_end_matches('/'))
    }
}

pub(crate) fn map_accounts_value(value: &Value) -> Vec<BookingAccount> {
    let Some(list) = value.as_array() else {
        return Vec::new();
    };
    list.iter()
        .map(|account| {
            let tone = number(account, "tone").max(1) as usize;
            let calendars = account
                .get("calendars")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .map(|cal| {
                            let cal_tone = number(cal, "shade");
                            BookingCalendar {
                                remote_id: text(cal, "remoteId"),
                                name: text(cal, "name"),
                                writable: cal
                                    .get("writable")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                                primary: cal
                                    .get("primary")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                                tone: if cal_tone > 0 {
                                    cal_tone as usize
                                } else {
                                    tone
                                },
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            BookingAccount {
                id: account.get("id").and_then(Value::as_i64).map(|id| id.to_string()).unwrap_or_default(),
                name: text(account, "name"),
                kind: text(account, "kind"),
                tone,
                address: text(account, "address"),
                calendars,
            }
        })
        .collect()
}

pub(crate) fn map_schedule_value(value: &Value) -> Option<Schedule> {
    if !value.is_object() {
        return None;
    }
    Some(schedule_from_json(&Json::parse(&value.to_string())))
}

pub(crate) fn map_choice_value(value: &Value) -> CalendarChoice {
    CalendarChoice {
        connection_id: text(value, "connectionId"),
        remote_id: text(value, "remoteId"),
        name: text(value, "name"),
        check_busy: value.get("checkBusy").and_then(Value::as_bool).unwrap_or(false),
        target: value.get("target").and_then(Value::as_bool).unwrap_or(false),
    }
}

pub(crate) fn map_booking_row(
    value: &Value,
    event_types: &[Value],
) -> Option<BookingRow> {
    let id = text(value, "id");
    if id.is_empty() {
        return None;
    }
    let event_type_id = text(value, "eventTypeId");
    let event_type_title = value
        .get("eventType")
        .and_then(|event_type| event_type.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let event_type = event_types
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(event_type_id.as_str()));
    let color = event_type
        .and_then(|item| item.get("config"))
        .and_then(|config| config.get("color"))
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 12) as usize;
    let questions: BTreeMap<String, String> = event_type
        .and_then(|item| item.get("config"))
        .and_then(|config| config.get("questions"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|question| {
                    let id = question.get("id")?.as_str()?.to_string();
                    let label = question.get("label")?.as_str()?.to_string();
                    Some((id, label))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut answers = Vec::new();
    if let Some(map) = value.get("answers").and_then(Value::as_object) {
        for (question_id, answer) in map {
            let value_text = match answer {
                Value::String(text) => text.clone(),
                Value::Array(items) => items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => String::new(),
            };
            if value_text.is_empty() {
                continue;
            }
            answers.push(BookingAnswer {
                label: questions
                    .get(question_id)
                    .cloned()
                    .unwrap_or_else(|| question_id.clone()),
                value: value_text,
            });
        }
    }
    let location = {
        let place = text(value, "place");
        if !place.is_empty() {
            place
        } else {
            value
                .get("location")
                .and_then(|location| location.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        }
    };
    let guests = value
        .get("guests")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let canceled_by = value
        .get("canceledBy")
        .and_then(Value::as_str)
        .map(str::to_string);
    Some(BookingRow {
        id,
        name: text(value, "name"),
        email: text(value, "email"),
        event_type_id,
        event_type_title,
        start: text(value, "start"),
        end: text(value, "end"),
        status: text(value, "status"),
        location,
        guests,
        answers,
        host_note: text(value, "hostNote"),
        no_show: value.get("noShow").and_then(Value::as_bool).unwrap_or(false),
        timezone: text(value, "timezone"),
        created_at: text(value, "createdAt"),
        canceled_by,
        cancel_reason: text(value, "cancelReason"),
        rescheduled_from: value
            .get("rescheduledFrom")
            .and_then(Value::as_str)
            .map(str::to_string),
        color,
    })
}

pub(crate) fn map_booking_rows(snapshot: &Value) -> Vec<BookingRow> {
    let event_types: Vec<Value> = snapshot
        .get("eventTypes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut rows = Vec::new();
    if let Some(map) = snapshot.get("bookings").and_then(Value::as_object) {
        for list in map.values() {
            if let Some(list) = list.as_array() {
                for booking in list {
                    if let Some(row) = map_booking_row(booking, &event_types) {
                        rows.push(row);
                    }
                }
            }
        }
    }
    rows
}

fn weekly_payload(weekly: &[Vec<(i64, i64)>]) -> Value {
    let mut days = Vec::new();
    for day in weekly {
        days.push(Value::Array(
            day.iter()
                .map(|(start, end)| json!([start, end]))
                .collect(),
        ));
    }
    Value::Array(days)
}

pub(crate) fn schedule_payload(schedule: &Schedule) -> Value {
    let mut overrides = serde_json::Map::new();
    for (date, ranges) in &schedule.overrides {
        overrides.insert(
            date.clone(),
            Value::Array(ranges.iter().map(|(start, end)| json!([start, end])).collect()),
        );
    }
    json!({
        "id": schedule.id.clone(),
        "name": schedule.name.clone(),
        "timezone": schedule.timezone.clone(),
        "weekly": weekly_payload(&schedule.weekly),
        "overrides": Value::Object(overrides),
    })
}

pub(crate) fn choice_payload(choice: &CalendarChoice) -> Value {
    json!({
        "connectionId": choice.connection_id.clone(),
        "remoteId": choice.remote_id.clone(),
        "name": choice.name.clone(),
        "checkBusy": choice.check_busy,
        "target": choice.target,
    })
}

pub(crate) fn setup_payload(state: &BookingFlowState) -> Value {
    let step = match state.step {
        SetupStep::Link => 1,
        SetupStep::Calendars => 2,
        SetupStep::Hours | SetupStep::Share => 3,
        SetupStep::EventTypes => 3,
    };
    json!({
        "step": step,
        "name": state.name.clone(),
        "slug": state.slug.clone(),
        "email": state.setup_email.clone(),
        "calendars": state.calendars.iter().map(choice_payload).collect::<Vec<_>>(),
        "schedule": schedule_payload(&state.schedule),
    })
}

fn add_days(date: &str, days: i32) -> String {
    booking_ui::date_add(date, days)
}

impl BookingFlowState {
    pub fn enable_real(&mut self, service: &'static Service) {
        if service.is_demo() {
            return;
        }
        self.demo = false;
        self.service = Some(service);
        self.base_url = service_base_url();
    }

    pub fn is_real(&self) -> bool {
        !self.demo && self.service.is_some()
    }

    /// Loads the booking account, setup, event types, hours and bookings from the real
    /// profile. Returns false in the demo service.
    pub fn load_real(&mut self, service: &'static Service) -> bool {
        if service.is_demo() {
            return false;
        }
        self.enable_real(service);
        self.computer_zone = mailbox_app_core::service::booking::system_zone();
        self.zone_minutes = jiff::tz::TimeZone::system()
            .to_offset(jiff::Timestamp::now())
            .seconds()
            / 60;
        self.refusals = Some(bookings().refusals());
        let accounts = service.block_on(service.booking_accounts(""));
        self.accounts = map_accounts_value(&accounts);
        let mut snapshot = service.block_on(bookings().rune_snapshot());
        if snapshot.get("on").and_then(Value::as_bool) != Some(true)
            && snapshot
                .get("setup")
                .is_none_or(|setup| setup.is_null())
        {
            match service.block_on(bookings().rune_setup()) {
                Ok(_) => {
                    snapshot = service.block_on(bookings().rune_snapshot());
                }
                Err(refusal) => {
                    self.error = Some(refusal.text);
                }
            }
        }
        self.apply_snapshot(&snapshot, true);
        let slug = self.slug.clone();
        self.check_slug(&slug);
        service.spawn(async {
            bookings().rune_reload().await;
        });
        true
    }

    pub fn apply_service_refresh(&mut self, service: &'static Service) -> bool {
        if self.demo || self.service.is_none() {
            return false;
        }
        let now = std::time::Instant::now();
        if self
            .last_poll
            .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_millis(500))
        {
            return false;
        }
        self.last_poll = Some(now);
        let mut changed = false;
        let mut refusals = Vec::new();
        if let Some(receiver) = self.refusals.as_mut() {
            loop {
                match receiver.try_recv() {
                    Ok(item) => refusals.push(item),
                    Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
        }
        for (target, refusal) in refusals {
            if !self.editor_refused(&target, &refusal.field, &refusal.text) {
                self.error = Some(refusal.text);
            }
            changed = true;
        }
        let snapshot = service.block_on(bookings().rune_snapshot());
        let text = snapshot.to_string();
        if text == self.last_snapshot && !changed {
            return changed;
        }
        self.apply_snapshot(&snapshot, false);
        true
    }

    fn apply_snapshot(&mut self, snapshot: &Value, initial: bool) {
        self.last_snapshot = snapshot.to_string();
        let on = snapshot.get("on").and_then(Value::as_bool).unwrap_or(false);
        let reach = snapshot.get("reach").and_then(Value::as_str).unwrap_or("ok");
        let offline = snapshot.get("offline").and_then(Value::as_bool).unwrap_or(false);
        self.offline = offline || reach == "unreachable";
        let base = service_base_url();
        if !base.is_empty() {
            self.base_url = base;
        }
        if initial {
            self.name.clear();
            self.name_input.replace_text("");
            self.slug.clear();
            self.slug_input.replace_text("");
            self.setup_email.clear();
            self.schedules.clear();
            self.calendars.clear();
            self.bookings.clear();
            self.turning = false;
            self.stopped = false;
            self.turn_error.clear();
            self.turn_step = 1;
        }
        if let Some(host) = snapshot.get("host").filter(|host| host.is_object()) {
            let name = text(host, "name");
            if !name.is_empty() && self.name != name && initial {
                self.set_name(&name);
                self.name_input.replace_text(name);
            }
            let slug = text(host, "slug");
            if !slug.is_empty() && initial {
                self.slug = slug.clone();
                self.slug_input.replace_text(slug);
            }
            let email = text(host, "email");
            if !email.is_empty() {
                self.setup_email = email;
            }
        }
        let setup = snapshot.get("setup").filter(|setup| setup.is_object());
        if let Some(setup) = setup {
            let name = text(setup, "name");
            if !name.is_empty() && (initial || self.name.is_empty()) {
                self.set_name(&name);
                self.name_input.replace_text(name);
            }
            let slug = text(setup, "slug");
            if !slug.is_empty() && (initial || self.slug.is_empty()) {
                self.slug = slug.clone();
                self.slug_input.replace_text(slug);
            }
            let email = text(setup, "email");
            if !email.is_empty() {
                self.setup_email = email;
            }
            if let Some(calendars) = setup.get("calendars").and_then(Value::as_array) {
                self.calendars = calendars.iter().map(map_choice_value).collect();
            }
            if initial && !on {
                self.step = match number(setup, "step") {
                    1 => SetupStep::Link,
                    2 => SetupStep::Calendars,
                    _ => SetupStep::Hours,
                };
            }
        }
        let mut mapped = snapshot
            .get("schedules")
            .and_then(Value::as_array)
            .map(|schedules| {
                schedules
                    .iter()
                    .filter_map(map_schedule_value)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if let Some(schedule) = setup
            .and_then(|setup| setup.get("schedule"))
            .and_then(map_schedule_value)
        {
            self.schedule = schedule.clone();
            if !mapped.iter().any(|item| item.id == schedule.id) {
                mapped.push(schedule);
            }
        }
        if !mapped.is_empty() {
            if let Some(current) = mapped.iter().find(|item| item.id == self.schedule.id) {
                self.schedule = current.clone();
            } else if let Some(first) = mapped.first() {
                self.schedule = first.clone();
            }
            self.schedules = mapped;
        } else if initial {
            self.schedules.clear();
        }
        if on {
            if let Some(calendars) = snapshot.get("calendars").and_then(Value::as_array) {
                self.calendars = calendars.iter().map(map_choice_value).collect();
            }
        }
        if let Some(event_types) = snapshot.get("eventTypes") {
            self.event_types_json = event_types.to_string();
        }
        let rows = map_booking_rows(snapshot);
        let selected = self.booking_list.selected_id.clone();
        self.bookings = rows;
        self.sync_booking_selection();
        if self.booking_list.selected_id != selected {
            self.load_booking_detail();
        }
        self.turned_on = on;
        if initial {
            self.page = if on { FlowPage::Hub } else { FlowPage::Setup };
        } else if on && self.page == FlowPage::Setup {
            self.page = FlowPage::Hub;
        }
        if !self.slug.is_empty() {
            if self.slug_state == SlugState::Free || initial {
                self.slug_state = SlugState::Pending;
            }
        }
    }

    pub(crate) fn persist_setup_if_real(&mut self) {
        if !self.demo && self.service.is_some() && !self.turned_on {
            self.persist_setup();
        }
    }

    pub(crate) fn persist_setup(&mut self) {
        let Some(service) = self.service else {
            return;
        };
        let payload = setup_payload(self);
        if let Err(refusal) = service.block_on(bookings().rune_save_setup(&payload)) {
            self.error = Some(refusal.text);
        }
    }

    pub(crate) fn real_slug_check(&mut self) {
        let Some(service) = self.service else {
            return;
        };
        let slug = self.slug.clone();
        let name = self.name.clone();
        match service.block_on(bookings().rune_slug_check(&slug, &name)) {
            Ok(value) => {
                let free = value.get("free").and_then(Value::as_bool).unwrap_or(false);
                let suggestions = value
                    .get("suggestions")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                self.resolve_slug_check(free, &suggestions);
            }
            Err(refusal) => {
                self.slug_check_failed(&refusal.field, &refusal.text);
            }
        }
    }

    pub(crate) fn real_turn_on(&mut self) -> Result<(), (i64, String)> {
        let Some(service) = self.service else {
            return Err((1, "The booking service is not available.".into()));
        };
        let payload = setup_payload(self);
        if let Err(refusal) = service.block_on(bookings().rune_save_setup(&payload)) {
            return Err((1, refusal.text));
        }
        match service.block_on(bookings().rune_turn_on(&BrowserConsent)) {
            Ok(_) => {
                let snapshot = service.block_on(bookings().rune_snapshot());
                self.apply_snapshot(&snapshot, false);
                Ok(())
            }
            Err(refusal) => {
                let snapshot = service.block_on(bookings().rune_snapshot());
                let step = snapshot
                    .get("turning")
                    .and_then(|turning| turning.get("step"))
                    .and_then(Value::as_u64)
                    .unwrap_or(1)
                    .clamp(1, 3) as i64;
                self.apply_snapshot(&snapshot, false);
                Err((step, refusal.text))
            }
        }
    }

    pub(crate) fn real_turn_off(&mut self) -> Result<(), String> {
        let Some(service) = self.service else {
            return Err("The booking service is not available.".into());
        };
        match service.block_on(bookings().rune_turn_off()) {
            Ok(()) => {
                let snapshot = service.block_on(bookings().rune_snapshot());
                self.apply_snapshot(&snapshot, false);
                Ok(())
            }
            Err(refusal) => Err(refusal.text),
        }
    }

    pub(crate) fn real_save_event_type(
        &mut self,
        saved: &Json,
    ) -> Result<(), (String, String, String)> {
        let Some(service) = self.service else {
            return Ok(());
        };
        let target = saved.get("id").as_str().unwrap_or("").to_string();
        let value: Value = match serde_json::from_str(&saved.dump()) {
            Ok(value) => value,
            Err(_) => {
                return Err((
                    target,
                    String::new(),
                    "Mailbox could not read this event type.".into(),
                ));
            }
        };
        let edit = json!({ "op": "putEventType", "eventType": value });
        match service.block_on(bookings().rune_edit(&edit)) {
            Ok(()) => Ok(()),
            Err(refusal) => Err((target, refusal.field, refusal.text)),
        }
    }

    pub(crate) fn real_delete_event_type(&mut self, id: &str) -> Result<(), String> {
        let Some(service) = self.service else {
            return Ok(());
        };
        let edit = json!({ "op": "deleteEventType", "id": id });
        match service.block_on(bookings().rune_edit(&edit)) {
            Ok(()) => Ok(()),
            Err(refusal) => Err(refusal.text),
        }
    }

    fn refresh_after_act(&mut self, service: &'static Service, result: Result<Value, Refusal>) -> Result<(), String> {
        match result {
            Ok(_) => {
                let snapshot = service.block_on(bookings().rune_snapshot());
                self.apply_snapshot(&snapshot, false);
                Ok(())
            }
            Err(refusal) => Err(refusal.text),
        }
    }

    pub(crate) fn real_booking_act(
        &mut self,
        id: &str,
        action: &str,
        value: &str,
    ) -> Result<(), String> {
        let Some(service) = self.service else {
            return Ok(());
        };
        let result = service.block_on(bookings().rune_act(id, action, value));
        self.refresh_after_act(service, result)
    }

    pub(crate) fn real_host_note(&mut self, id: &str, text: &str) -> Result<(), String> {
        let Some(service) = self.service else {
            return Ok(());
        };
        let result = service.block_on(bookings().rune_act(id, "note", text));
        self.refresh_after_act(service, result)
    }

    pub(crate) fn real_no_show(&mut self, id: &str, next: bool) -> Result<(), String> {
        let Some(service) = self.service else {
            return Ok(());
        };
        let value = if next { "true" } else { "false" };
        let result = service.block_on(bookings().rune_act(id, "noShow", value));
        self.refresh_after_act(service, result)
    }

    pub(crate) fn real_load_share_days(&mut self) {
        let Some(service) = self.service else {
            return;
        };
        if self.share.event_type_id.is_empty() {
            self.share.event_type_id = self.default_share_event_type();
        }
        if self.share.first_day.is_empty() {
            self.share.first_day = self.share_first_day();
        }
        let from = self.share.first_day.clone();
        let to = add_days(&from, 14);
        let timezone = self.computer_zone.clone();
        let duration = self.share_duration();
        let event_type = self.share.event_type_id.clone();
        match service.block_on(bookings().rune_slots(
            &event_type,
            &from,
            &to,
            &timezone,
            Some(duration),
        )) {
            Ok(value) => {
                let answer = Json::parse(&value.to_string());
                self.set_share_answer(&answer);
            }
            Err(refusal) => {
                self.share_error(&refusal.text);
            }
        }
    }

    pub(crate) fn real_export_csv(&mut self) -> Option<String> {
        let service = self.service?;
        let view = self.booking_list.view.as_core();
        match service.block_on(bookings().rune_bookings_csv(view)) {
            Ok(csv) => Some(csv),
            Err(refusal) => {
                self.booking_list.export_status = refusal.text;
                None
            }
        }
    }

    pub(crate) fn real_move_days_answer(&self, booking: &BookingRow) -> Option<Json> {
        let service = self.service?;
        let base = booking
            .start
            .split('T')
            .next()
            .unwrap_or("")
            .to_string();
        if base.is_empty() {
            return None;
        }
        let to = add_days(&base, 3);
        let timezone = if booking.timezone.is_empty() {
            self.computer_zone.clone()
        } else {
            booking.timezone.clone()
        };
        let duration = mailbox_app_core::booking_ui::action_length(&booking.start, &booking.end);
        let event_type = booking.event_type_id.clone();
        let value = service
            .block_on(bookings().rune_slots(
                &event_type,
                &base,
                &to,
                &timezone,
                Some(duration),
            ))
            .ok()?;
        Some(Json::parse(&value.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_account_list_maps_ids_tones_and_calendars() {
        let value = json!([{
            "id": 7,
            "name": "Work",
            "address": "work@example.com",
            "tone": 3,
            "kind": "google",
            "calendars": [
                { "remoteId": "main", "name": "Main", "primary": true, "writable": true, "shade": 1 },
                { "remoteId": "holidays", "name": "Holidays", "primary": false, "writable": false, "shade": 2 }
            ]
        }]);
        let accounts = map_accounts_value(&value);
        assert_eq!(accounts.len(), 1);
        let account = &accounts[0];
        assert_eq!(account.id, "7");
        assert_eq!(account.kind, "google");
        assert_eq!(account.tone, 3);
        assert_eq!(account.calendars.len(), 2);
        assert_eq!(account.calendars[0].remote_id, "main");
        assert!(account.calendars[0].primary);
        assert!(account.calendars[0].writable);
        assert_eq!(account.calendars[0].tone, 1);
        assert!(!account.calendars[1].writable);
        assert_eq!(account.calendars[1].name, "Holidays");
    }

    #[test]
    fn a_booking_row_maps_status_answers_guests_and_event_color() {
        let event_types = vec![json!({
            "id": "et1",
            "config": {
                "color": 4,
                "questions": [{ "id": "q1", "label": "Topic" }]
            }
        })];
        let value = json!({
            "id": "b1",
            "name": "Lena Fischer",
            "email": "lena@example.com",
            "eventTypeId": "et1",
            "eventType": { "title": "Intro call" },
            "start": "2026-12-29T14:00:00+01:00",
            "end": "2026-12-29T14:30:00+01:00",
            "status": "pending",
            "place": "Google Meet",
            "guests": ["mia@example.net"],
            "answers": { "q1": "Launch plan" },
            "hostNote": "Call early",
            "noShow": true,
            "timezone": "Europe/Berlin",
            "createdAt": "2026-12-28T09:00:00+01:00",
            "canceledBy": null
        });
        let row = map_booking_row(&value, &event_types).unwrap();
        assert_eq!(row.id, "b1");
        assert_eq!(row.event_type_title, "Intro call");
        assert_eq!(row.status, "pending");
        assert_eq!(row.location, "Google Meet");
        assert_eq!(row.guests, vec!["mia@example.net".to_string()]);
        assert_eq!(row.answers.len(), 1);
        assert_eq!(row.answers[0].label, "Topic");
        assert_eq!(row.answers[0].value, "Launch plan");
        assert_eq!(row.host_note, "Call early");
        assert!(row.no_show);
        assert_eq!(row.color, 4);
    }

    #[test]
    fn setup_payload_keeps_choices_schedule_and_step() {
        let mut state = BookingFlowState::demo();
        state.step = SetupStep::Hours;
        state.name = "Sam Rivera".into();
        state.slug = "sam-rivera".into();
        state.setup_email = "sam@example.com".into();
        state.calendars = vec![CalendarChoice {
            connection_id: "7".into(),
            remote_id: "main".into(),
            name: "Main".into(),
            check_busy: true,
            target: true,
        }];
        let payload = setup_payload(&state);
        assert_eq!(payload["step"], 3);
        assert_eq!(payload["name"], "Sam Rivera");
        assert_eq!(payload["slug"], "sam-rivera");
        assert_eq!(payload["email"], "sam@example.com");
        assert_eq!(payload["calendars"][0]["connectionId"].as_str(), Some("7"));
        assert_eq!(payload["calendars"][0]["checkBusy"].as_bool(), Some(true));
        assert_eq!(
            payload["schedule"]["timezone"].as_str(),
            Some(state.schedule.timezone.as_str())
        );
        assert_eq!(payload["schedule"]["weekly"].as_array().unwrap().len(), 7);
    }

    #[test]
    fn schedule_and_choice_payloads_round_trip_through_dispatch_json() {
        let schedule = Schedule::demo("Europe/Berlin");
        let value = schedule_payload(&schedule);
        let parsed = map_schedule_value(&value).unwrap();
        assert_eq!(parsed.id, schedule.id);
        assert_eq!(parsed.name, schedule.name);
        assert_eq!(parsed.timezone, schedule.timezone);
        assert_eq!(parsed.weekly, schedule.weekly);
        let payload = choice_payload(&CalendarChoice {
            connection_id: "home".into(),
            remote_id: "personal".into(),
            name: "Personal".into(),
            check_busy: false,
            target: false,
        });
        let choice = map_choice_value(&payload);
        assert_eq!(choice.connection_id, "home");
        assert_eq!(choice.remote_id, "personal");
        assert!(!choice.check_busy);
        assert!(!choice.target);
    }
}
