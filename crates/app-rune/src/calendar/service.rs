//! Real profile wiring for the Rune calendar: calendars and events come from the profile
//! store through the app service, and drafts, deletes and booking actions go back through it.

use std::sync::atomic::{AtomicU64, Ordering};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use mailbox_app_core::calendar_month::{civil_date, day_number, CivilDate, DayNumber};
use mailbox_app_core::service::booking::bookings;
use mailbox_app_core::service::calendar::{calendarless, connected, supports_google};
use mailbox_app_core::service::caldav;
use mailbox_app_core::service::Service;
use mailbox_core::contract::calendar::{Occurrence, RepeatRule, Role, When};
use mailbox_core::contract::model::Account;
use mailbox_store::calendar::{Calendar, CalendarEvent};
use serde_json::Value;

use super::types::*;
use super::util::{iso_date, parse_guests, parse_iso, repeat_rule_json};

static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

fn request_id(prefix: &str) -> String {
    format!("{prefix}-{}", REQUEST_ID.fetch_add(1, Ordering::Relaxed))
}

fn format_date(date: CivilDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

fn date_of(day: DayNumber) -> Date {
    let date = civil_date(day);
    format_date(date)
        .parse()
        .expect("a calendar day is a valid civil date")
}

fn local_midnight_ms(day: DayNumber, tz: &TimeZone) -> Option<i64> {
    tz.to_timestamp(date_of(day).at(0, 0, 0, 0))
        .ok()
        .map(|ts| ts.as_millisecond())
}

fn local_day(day: DayNumber) -> i64 {
    day as i64
}

fn timestamp_day(ms: i64, tz: &TimeZone) -> Option<DayNumber> {
    let dt = tz.to_datetime(Timestamp::from_millisecond(ms).ok()?);
    let date = dt.date();
    Some(day_number(
        date.year() as i32,
        date.month() as i32,
        date.day() as i32,
    ))
}

fn minute_and_round(ms: i64, tz: &TimeZone, round_up: bool) -> i32 {
    let Ok(timestamp) = Timestamp::from_millisecond(ms) else {
        return 0;
    };
    let dt = tz.to_datetime(timestamp);
    let mut minute = dt.hour() as i32 * 60 + dt.minute() as i32;
    if round_up && (dt.second() != 0 || dt.subsec_nanosecond() != 0) {
        minute += 1;
    }
    minute.clamp(0, 1440)
}

fn local_minute_ms(day: DayNumber, minute: i32, tz: &TimeZone) -> Result<i64, String> {
    let day_offset = minute.div_euclid(1440);
    let minute_of_day = minute.rem_euclid(1440);
    let date = date_of(day + day_offset as i32);
    let hour = (minute_of_day / 60) as i8;
    let min = (minute_of_day % 60) as i8;
    tz.to_timestamp(date.at(hour, min, 0, 0))
        .map(|ts| ts.as_millisecond())
        .map_err(|_| "Pick a time inside the day.".to_string())
}

pub(crate) fn timed_when(
    day: DayNumber,
    start_minute: i32,
    end_minute: i32,
    tz: &TimeZone,
) -> Result<When, String> {
    let start = local_minute_ms(day, start_minute, tz)?;
    let end = local_minute_ms(day, end_minute, tz)?;
    if start >= end {
        return Err("The end time must be after the start time.".to_string());
    }
    Ok(When::Timed {
        start,
        end,
        timezone: tz.iana_name().unwrap_or("UTC").to_string(),
    })
}

pub(crate) fn draft_when(draft: &EventDraft, tz: &TimeZone) -> Result<When, String> {
    if draft.all_day {
        Ok(When::AllDay {
            start: iso_date(draft.day),
            end: iso_date(draft.day + 1),
        })
    } else {
        timed_when(draft.day, draft.start_minute, draft.end_minute, tz)
    }
}

pub(crate) fn map_calendar_row(cal: &Calendar, accounts: &[CalendarAccount]) -> CalendarRow {
    let account = accounts.iter().find(|a| a.id == cal.account.0);
    CalendarRow {
        id: cal.id,
        account: cal.account.0,
        account_name: account.map(|a| a.name.clone()).unwrap_or_default(),
        name: cal.name.clone(),
        key: format!("c:{}", cal.id),
        tone: account.map(|a| a.tone).unwrap_or(cal.shade as usize),
        shade: cal.shade,
        writable: cal.writable,
        primary: cal.primary,
    }
}

pub(crate) fn map_account(account: &Account) -> CalendarAccount {
    CalendarAccount {
        id: account.id.0,
        name: account.name.clone(),
        address: account.address.clone(),
        tone: account.tone as usize,
        connected: connected(account),
        google: supports_google(account),
        caldav: account.calendar.is_none() && caldav::can_connect(account),
        calendarless: calendarless(account),
    }
}

fn event_calendar(
    cal_id: i64,
    calendars: &[CalendarRow],
    accounts: &[CalendarAccount],
) -> (String, String, String, usize, bool) {
    let Some(cal) = calendars.iter().find(|c| c.id == cal_id) else {
        return (
            String::new(),
            format!("c:{cal_id}"),
            String::new(),
            1,
            false,
        );
    };
    let account = accounts.iter().find(|a| a.id == cal.account);
    let tone = map_tone(cal, account);
    (
        cal.name.clone(),
        cal.key.clone(),
        account.map(|a| a.name.clone()).unwrap_or_default(),
        tone,
        cal.writable,
    )
}

fn map_tone(cal: &CalendarRow, account: Option<&CalendarAccount>) -> usize {
    account.map(|a| a.tone).unwrap_or(cal.tone.max(cal.shade as usize))
}

/// One stored event row becomes one event card for each day it overlaps.
pub(crate) fn map_stored_event(
    local_id: i64,
    event: &CalendarEvent,
    calendars: &[CalendarRow],
    accounts: &[CalendarAccount],
    tz: &TimeZone,
) -> Vec<Event> {
    if event.details.cancelled {
        return Vec::new();
    }
    let (calendar, calendar_key, account_name, tone, writable) =
        event_calendar(event.calendar, calendars, accounts);
    let notes = event.details.notes.clone();
    let location = event.details.location.clone();
    let guests: Vec<String> = event
        .details
        .guests
        .iter()
        .map(|guest| guest.email.trim().to_string())
        .filter(|email| !email.is_empty())
        .collect();
    let repeats = !event.details.series_id.is_empty()
        || event.details.occurrence == Occurrence::Instance;
    let editable = writable && event.details.role == Role::Organizer;
    let meeting_url = event
        .details
        .conference
        .as_ref()
        .and_then(|c| c.url())
        .unwrap_or("")
        .to_string();
    match &event.when {
        When::AllDay { start, end } => {
            let (Some(first), Some(last)) = (parse_iso(start), parse_iso(end)) else {
                return Vec::new();
            };
            let span = (last - first).max(1);
            vec![Event {
                id: format!("e:{local_id}"),
                title: event.title.clone(),
                location,
                notes,
                guests,
                repeat: RepeatChoice::None,
                repeats,
                editable,
                meeting_url,
                calendar,
                account_name,
                calendar_key,
                source_id: local_id,
                color_tone: tone,
                day: first,
                start_minute: 0,
                end_minute: 1440,
                all_day: true,
                span,
            }]
        }
        When::Timed { start, end, .. } => {
            let end = (*end).max(*start + 1);
            let Some(start_day) = timestamp_day(*start, tz) else {
                return Vec::new();
            };
            let Some(end_day) = timestamp_day(end - 1, tz) else {
                return Vec::new();
            };
            let mut cards = Vec::new();
            for day in start_day..=end_day {
                let Some(day_start) = local_midnight_ms(day, tz) else {
                    continue;
                };
                let Some(day_end) = local_midnight_ms(day + 1, tz) else {
                    continue;
                };
                let seg_start = (*start).max(day_start);
                let seg_end = end.min(day_end);
                if seg_end <= seg_start {
                    continue;
                }
                let start_minute = if seg_start <= day_start {
                    0
                } else {
                    minute_and_round(seg_start, tz, false)
                };
                let end_minute = if seg_end >= day_end {
                    1440
                } else {
                    minute_and_round(seg_end, tz, true)
                };
                if end_minute <= start_minute {
                    continue;
                }
                let id = if day == start_day {
                    format!("e:{local_id}")
                } else {
                    format!("e:{local_id}:{}", local_day(day))
                };
                cards.push(Event {
                    id,
                    title: event.title.clone(),
                    location: location.clone(),
                    notes: notes.clone(),
                    guests: guests.clone(),
                    repeat: RepeatChoice::None,
                    repeats,
                    editable,
                    meeting_url: meeting_url.clone(),
                    calendar: calendar.clone(),
                    account_name: account_name.clone(),
                    calendar_key: calendar_key.clone(),
                    source_id: local_id,
                    color_tone: tone,
                    day,
                    start_minute,
                    end_minute,
                    all_day: false,
                    span: 1,
                });
            }
            cards
        }
    }
}

fn json_text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn booking_status(text: &str) -> BookingStatus {
    match text {
        "pending" => BookingStatus::Pending,
        "canceled" => BookingStatus::Canceled,
        "declined" => BookingStatus::Declined,
        _ => BookingStatus::Confirmed,
    }
}

fn event_type_color(event_types: &Value, event_type_id: &str) -> usize {
    event_types
        .as_array()
        .and_then(|list| {
            list.iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(event_type_id))
        })
        .and_then(|item| item.get("config"))
        .and_then(|config| config.get("color"))
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 12) as usize
}

fn question_label(event_types: &Value, event_type_id: &str, question_id: &str) -> String {
    event_types
        .as_array()
        .and_then(|list| {
            list.iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(event_type_id))
        })
        .and_then(|item| item.get("config"))
        .and_then(|config| config.get("questions"))
        .and_then(Value::as_array)
        .and_then(|list| {
            list.iter()
                .find(|q| q.get("id").and_then(Value::as_str) == Some(question_id))
        })
        .and_then(|q| q.get("label"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| question_id.to_string())
}

pub(crate) fn map_booking(
    value: &Value,
    event_types: &Value,
    tz: &TimeZone,
) -> Option<Booking> {
    let id = json_text(value, "id");
    if id.is_empty() {
        return None;
    }
    let start_text = json_text(value, "start");
    let end_text = json_text(value, "end");
    let start = start_text.parse::<Timestamp>().ok()?;
    let end = end_text.parse::<Timestamp>().ok()?;
    let start_local = tz.to_datetime(start);
    let end_local = tz.to_datetime(end);
    let start_day = day_number(
        start_local.date().year() as i32,
        start_local.date().month() as i32,
        start_local.date().day() as i32,
    );
    let end_day = day_number(
        end_local.date().year() as i32,
        end_local.date().month() as i32,
        end_local.date().day() as i32,
    );
    let start_minute = start_local.hour() as i32 * 60 + start_local.minute() as i32;
    let mut end_minute = end_local.hour() as i32 * 60 + end_local.minute() as i32;
    if end_day > start_day {
        end_minute = 1440;
    }
    if end_minute <= start_minute {
        end_minute = (start_minute + 1).min(1440);
    }
    let event_type_id = json_text(value, "eventTypeId");
    let event_type_title = value
        .get("eventType")
        .and_then(|et| et.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let location = {
        let place = json_text(value, "place");
        if !place.is_empty() {
            place
        } else {
            value
                .get("location")
                .and_then(|loc| loc.get("label"))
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
    let mut question_labels = Vec::new();
    let mut answer_texts = Vec::new();
    if let Some(answers) = value.get("answers").and_then(Value::as_object) {
        for (question_id, answer) in answers {
            question_labels.push(question_label(event_types, &event_type_id, question_id));
            let text = match answer {
                Value::String(text) => text.clone(),
                Value::Array(items) => items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => String::new(),
            };
            if !text.is_empty() {
                answer_texts.push(text);
            }
        }
    }
    let created_at = json_text(value, "createdAt");
    let booked_label = if created_at.is_empty() {
        String::new()
    } else {
        format!("Booked on {created_at}")
    };
    let status = booking_status(&json_text(value, "status"));
    Some(Booking {
        id,
        name: json_text(value, "name"),
        email: json_text(value, "email"),
        event_type: event_type_title,
        start_day,
        start_minute,
        end_minute,
        status,
        location,
        guests,
        note: json_text(value, "hostNote"),
        canceled_by_host: json_text(value, "canceledBy") == "host",
        tone: event_type_color(event_types, &event_type_id),
        their_time: json_text(value, "timezone"),
        question: question_labels.join("; "),
        answer: answer_texts.join("; "),
        booked_label,
    })
}

pub(crate) fn booking_link_from_snapshot(snapshot: &Value) -> String {
    let host_url = snapshot
        .get("host")
        .and_then(|host| host.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !host_url.trim().is_empty() {
        return host_url.trim().to_string();
    }
    let slug = snapshot
        .get("host")
        .and_then(|host| host.get("slug"))
        .and_then(Value::as_str)
        .filter(|slug| !slug.is_empty())
        .or_else(|| {
            snapshot
                .get("setup")
                .and_then(|setup| setup.get("slug"))
                .and_then(Value::as_str)
        })
        .unwrap_or("");
    let base = mailbox_app_core::service::booking::link_base();
    let base = if base.trim().is_empty() {
        "mailbox.example/book".to_string()
    } else {
        base
    };
    format!("https://{base}/{slug}")
}

fn map_snapshot_bookings(
    snapshot: &Value,
) -> (Vec<Booking>, String) {
    let event_types = snapshot
        .get("eventTypes")
        .cloned()
        .unwrap_or(Value::Null);
    let tz = TimeZone::system();
    let mut list = Vec::new();
    if let Some(map) = snapshot.get("bookings").and_then(Value::as_object) {
        for rows in map.values() {
            if let Some(rows) = rows.as_array() {
                for row in rows {
                    if let Some(booking) = map_booking(row, &event_types, &tz) {
                        list.push(booking);
                    }
                }
            }
        }
    }
    let link = booking_link_from_snapshot(snapshot);
    (list, link)
}

impl CalendarState {
    /// Runs the service's current booking snapshot into the calendar bookings tab.
    pub(crate) fn load_real_bookings(&mut self, service: &'static Service) -> bool {
        let snapshot = service.block_on(bookings().rune_snapshot());
        if snapshot.is_null() {
            return false;
        }
        let text = snapshot.to_string();
        if text == self.last_bookings {
            return false;
        }
        let (list, link) = map_snapshot_bookings(&snapshot);
        self.bookings = list;
        if !link.is_empty() {
            self.booking_link = link;
        }
        self.last_bookings = text;
        if self
            .selected_booking
            .as_ref()
            .is_none_or(|id| !self.bookings.iter().any(|b| &b.id == id))
        {
            self.selected_booking = self.bookings.first().map(|b| b.id.clone());
        }
        true
    }

    pub(crate) fn real_refresh_booking_link(&mut self) {
        let Some(service) = self.service else {
            return;
        };
        let snapshot = service.block_on(bookings().rune_snapshot());
        if snapshot.is_null() {
            return;
        }
        let link = booking_link_from_snapshot(&snapshot);
        if !link.is_empty() && !link.ends_with('/') {
            self.booking_link = link;
        } else if !link.is_empty() {
            self.booking_link = link.trim_end_matches('/').to_string();
        }
    }

    fn visible_range(&self) -> (DayNumber, usize) {
        match self.mode {
            CalendarMode::Week => (self.week_start(), 7),
            CalendarMode::Month => (self.month_start(), 42),
            CalendarMode::Day => (self.view_day, 1),
            CalendarMode::Bookings => (self.week_start(), 7),
        }
    }

    pub fn enable_real(&mut self, service: &'static Service) {
        if service.is_demo() {
            return;
        }
        self.real = true;
        self.service = Some(service);
        self.loaded_epoch = 0;
        self.loaded_range = (0, 0);
        self.status = DataStatus::Loading;
    }

    pub fn error_text(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    fn load_range(
        &mut self,
        service: &'static Service,
        _force: bool,
    ) -> Result<bool, String> {
        let (start, days) = self.visible_range();
        let end = start + days as i32;
        let tz = TimeZone::system();
        let start_ms = local_midnight_ms(start, &tz)
            .ok_or_else(|| "This range is outside the supported calendar dates.".to_string())?;
        let end_ms = local_midnight_ms(end, &tz)
            .ok_or_else(|| "This range is outside the supported calendar dates.".to_string())?;
        let start_date = iso_date(start);
        let end_date = iso_date(end);
        let result = service.block_on(service.calendar_read(move |store| {
            let calendars = store.calendars()?;
            let events = store.calendar_events(start_ms, end_ms, &start_date, &end_date)?;
            Ok((calendars, events))
        }));
        let (calendars, raw_events) = result.map_err(|error| {
            mailbox_app_core::calendar_week::user_text(&error)
        })?;
        let accounts: Vec<CalendarAccount> = service
            .accounts()
            .iter()
            .map(map_account)
            .collect();
        let calendar_rows: Vec<CalendarRow> = calendars
            .iter()
            .map(|cal| map_calendar_row(cal, &accounts))
            .collect();
        let mut events = Vec::new();
        for (local_id, event) in &raw_events {
            events.extend(map_stored_event(
                *local_id,
                event,
                &calendar_rows,
                &accounts,
                &tz,
            ));
        }
        self.accounts = accounts;
        self.calendars = calendar_rows;
        self.events = events;
        self.loaded_epoch = service.calendar_epoch();
        self.loaded_range = (start, days);
        self.last_error = None;
        self.status = if self.events.is_empty() {
            DataStatus::Empty
        } else {
            DataStatus::Ready
        };
        if self
            .selected_event
            .as_ref()
            .is_none_or(|id| !self.events.iter().any(|event| &event.id == id))
        {
            self.selected_event = None;
        }
        Ok(true)
    }

    /// Loads the real profile's calendars and visible events. Returns false when the service is
    /// the demo or the store cannot be read.
    pub fn load_real(&mut self, service: &'static Service) -> bool {
        if service.is_demo() {
            return false;
        }
        self.enable_real(service);
        if let Err(error) = self.load_range(service, true) {
            self.last_error = Some(error);
            self.status = DataStatus::Error;
            return false;
        }
        let _ = self.load_real_bookings(service);
        self.request_refresh(service);
        true
    }

    pub fn apply_service_refresh(&mut self, service: &'static Service) -> bool {
        if !self.real {
            return false;
        }
        if self.service.is_none() {
            self.service = Some(service);
        }
        let mut changed = false;
        let (pending, error) = {
            let mut state = self
                .refresh
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            (state.pending, state.error.take())
        };
        if pending == 0 && error.is_some() {
            self.last_error = error;
            changed = true;
        }
        let (start, days) = self.visible_range();
        let epoch = service.calendar_epoch();
        if epoch != self.loaded_epoch || self.loaded_range != (start, days) {
            match self.load_range(service, false) {
                Ok(loaded) => changed |= loaded,
                Err(error) => {
                    self.last_error = Some(error);
                    self.status = DataStatus::Error;
                    changed = true;
                }
            }
        }
        if pending == 0 && !self.events.is_empty() && self.status != DataStatus::Ready {
            self.status = DataStatus::Ready;
            changed = true;
        } else if pending == 0 && self.events.is_empty() && self.status != DataStatus::Empty {
            self.status = if self.last_error.is_some() {
                DataStatus::Error
            } else {
                DataStatus::Empty
            };
            changed = true;
        }
        if self.load_real_bookings(service) {
            changed = true;
        }
        changed
    }

    fn request_refresh(&mut self, service: &'static Service) {
        if !service.desktop_enabled() {
            return;
        }
        let accounts: Vec<_> = service
            .accounts()
            .into_iter()
            .filter(connected)
            .collect();
        if accounts.is_empty() {
            return;
        }
        let start = iso_date(self.week_start());
        let refresh = std::sync::Arc::clone(&self.refresh);
        {
            let mut state = refresh
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            state.pending = state.pending.saturating_add(accounts.len());
            state.error = None;
        }
        for account in accounts {
            let refresh = std::sync::Arc::clone(&refresh);
            let start = start.clone();
            let account_id = account.id;
            service.spawn(async move {
                let result = service.refresh_calendar(account_id, &start).await;
                let mut state = refresh
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                state.pending = state.pending.saturating_sub(1);
                if let Err(error) = result {
                    state.error = Some(mailbox_app_core::calendar_week::user_text(&error));
                }
            });
        }
    }

    pub(crate) fn retry_real(&mut self) {
        let Some(service) = self.service else {
            return;
        };
        let loaded = self.load_range(service, true);
        if loaded.is_ok() {
            let _ = self.load_real_bookings(service);
        }
        self.request_refresh(service);
        match loaded {
            Ok(_) => {}
            Err(error) => {
                self.last_error = Some(error);
                self.status = DataStatus::Error;
            }
        }
    }

    pub(crate) fn save_draft_real(&mut self, draft: &EventDraft) -> bool {
        let Some(service) = self.service else {
            self.draft_error = Some("The calendar service is not available.".into());
            return false;
        };
        let tz = TimeZone::system();
        let when = match draft_when(draft, &tz) {
            Ok(when) => when,
            Err(message) => {
                self.draft_error = Some(message);
                return false;
            }
        };
        let title = draft.title.text.trim().to_string();
        let location = draft.location.text.trim().to_string();
        let notes = draft.notes.text.trim().to_string();
        let guests = match parse_guests(&draft.guests.text) {
            Ok(guests) => guests,
            Err(message) => {
                self.draft_error = Some(message.to_string());
                return false;
            }
        };
        let repeat = match repeat_rule_json(draft.repeat, draft.day) {
            Ok(Some(rule)) => Some(RepeatRule {
                draft: rule,
                timezone: tz.iana_name().unwrap_or("UTC").to_string(),
            }),
            Ok(None) => None,
            Err(message) => {
                self.draft_error = Some(message.to_string());
                return false;
            }
        };
        let request = request_id("rune-event");
        if let Some(editing) = &draft.editing {
            let Some(event) = self.events.iter().find(|event| &event.id == editing) else {
                self.draft_error = Some("The event is no longer in this calendar.".into());
                return false;
            };
            let source_id = event.source_id;
            if source_id == 0 {
                self.draft_error = Some("This event cannot be edited.".into());
                return false;
            }
            let update = mailbox_app_core::service::calendar::CalendarEventUpdate {
                id: source_id,
                request,
                title,
                location,
                notes,
                guests,
                when: Some(when),
                add_meet: false,
            };
            if let Err(error) = service.block_on(service.update_calendar_event(update)) {
                self.draft_error =
                    Some(mailbox_app_core::calendar_week::user_text(&error));
                return false;
            }
            let _ = self.load_range(service, true);
            let edited = self
                .events
                .iter()
                .find(|event| event.source_id == source_id)
                .map(|event| event.id.clone());
            if let Some(event) = self
                .events
                .iter_mut()
                .find(|event| Some(&event.id) == edited.as_ref())
            {
                event.repeat = draft.repeat;
                event.repeats = draft.repeat != RepeatChoice::None || event.repeats;
            }
            self.selected_event = edited;
            self.meeting_link_copied = false;
        } else {
            let Some(calendar) = self
                .calendars
                .iter()
                .find(|calendar| calendar.writable)
                .map(|calendar| calendar.id)
            else {
                self.draft_error = Some("Choose a calendar that you can edit.".into());
                return false;
            };
            let input = mailbox_app_core::service::calendar::CalendarEventInput {
                calendar,
                request,
                title,
                location,
                notes,
                guests,
                when,
                repeat,
                add_meet: false,
            };
            let local_id = match service.block_on(service.create_calendar_event(input)) {
                Ok(id) => id,
                Err(error) => {
                    self.draft_error =
                        Some(mailbox_app_core::calendar_week::user_text(&error));
                    return false;
                }
            };
            let _ = self.load_range(service, true);
            let created = self
                .events
                .iter()
                .find(|event| event.source_id == local_id)
                .map(|event| event.id.clone());
            if let Some(event) = self
                .events
                .iter_mut()
                .find(|event| Some(&event.id) == created.as_ref())
            {
                event.repeat = draft.repeat;
                event.repeats = draft.repeat != RepeatChoice::None;
            }
            self.selected_event = created;
            self.meeting_link_copied = false;
        }
        self.selected_day = draft.day;
        self.view_day = draft.day;
        self.sidebar_month_day = draft.day;
        self.draft = None;
        self.draft_error = None;
        true
    }

    pub(crate) fn delete_event_real(&mut self, id: &str) -> bool {
        let Some(service) = self.service else {
            return false;
        };
        let Some(source_id) = self
            .events
            .iter()
            .find(|event| event.id == id)
            .map(|event| event.source_id)
        else {
            return false;
        };
        if source_id == 0 {
            return false;
        }
        let request = request_id("rune-delete");
        if let Err(error) = service.block_on(service.delete_calendar_event(source_id, &request)) {
            self.last_error = Some(mailbox_app_core::calendar_week::user_text(&error));
            self.status = DataStatus::Error;
            return false;
        }
        let _ = self.load_range(service, true);
        if self.selected_event.as_deref() == Some(id) {
            self.selected_event = None;
            self.meeting_link_copied = false;
        }
        if self.draft.as_ref().and_then(|d| d.editing.as_deref()) == Some(id) {
            self.cancel_draft();
        }
        true
    }

    pub(crate) fn apply_event_drag_real(&mut self, drag: &EventDrag) -> bool {
        let Some(service) = self.service else {
            self.last_error = Some("The calendar service is not available.".into());
            return false;
        };
        let Some(event) = self
            .events
            .iter()
            .find(|event| event.id == drag.event_id)
            .cloned()
        else {
            return false;
        };
        if event.source_id == 0 || !event.editable {
            self.last_error = Some("This event cannot be moved.".into());
            return false;
        }
        let tz = TimeZone::system();
        let when = match timed_when(drag.day, drag.start_minute, drag.end_minute, &tz) {
            Ok(when) => when,
            Err(message) => {
                self.last_error = Some(message);
                return false;
            }
        };
        let update = mailbox_app_core::service::calendar::CalendarEventUpdate {
            id: event.source_id,
            request: request_id("rune-event-move"),
            title: event.title.clone(),
            location: event.location.clone(),
            notes: event.notes.clone(),
            guests: event.guests.clone(),
            when: Some(when),
            add_meet: false,
        };
        if let Err(error) = service.block_on(service.update_calendar_event(update)) {
            self.last_error = Some(mailbox_app_core::calendar_week::user_text(&error));
            self.status = DataStatus::Error;
            return false;
        }
        let _ = self.load_range(service, true);
        let source_id = event.source_id;
        self.selected_event = self
            .events
            .iter()
            .find(|candidate| candidate.source_id == source_id)
            .map(|candidate| candidate.id.clone());
        self.meeting_link_copied = false;
        true
    }

    pub(crate) fn create_meeting_link_real(&mut self, id: &str) -> bool {
        let Some(service) = self.service else {
            return false;
        };
        let Some(event) = self.events.iter().find(|event| event.id == id).cloned() else {
            return false;
        };
        if event.source_id == 0 || !event.meeting_url.is_empty() {
            return false;
        }
        let update = mailbox_app_core::service::calendar::CalendarEventUpdate {
            id: event.source_id,
            request: request_id("rune-meet"),
            title: event.title.clone(),
            location: event.location.clone(),
            notes: event.notes.clone(),
            guests: event.guests.clone(),
            when: None,
            add_meet: true,
        };
        if let Err(error) = service.block_on(service.update_calendar_event(update)) {
            self.last_error = Some(mailbox_app_core::calendar_week::user_text(&error));
            self.status = DataStatus::Error;
            return false;
        }
        let _ = self.load_range(service, true);
        self.meeting_link_copied = false;
        true
    }

    pub(crate) fn booking_action_real(&mut self, id: &str, action: BookingAction) -> bool {
        let Some(service) = self.service else {
            return false;
        };
        let (action, value) = match action {
            BookingAction::Accept => ("approve", ""),
            BookingAction::Decline => ("decline", ""),
            BookingAction::Cancel => ("cancel", ""),
        };
        let result = service.block_on(bookings().rune_act(id, action, value));
        match result {
            Ok(_) => {
                let _ = self.load_real_bookings(service);
                let _ = self.load_range(service, true);
                true
            }
            Err(refusal) => {
                self.last_error = Some(refusal.text);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_app_core::calendar_month::day_number;
    use mailbox_core::contract::calendar::{Details, Occurrence};
    use serde_json::json;

    #[test]
    fn a_timed_event_maps_to_local_day_and_minutes() {
        let tz = TimeZone::UTC;
        let event = CalendarEvent {
            calendar: 4,
            uid: "meeting".into(),
            title: "Design review".into(),
            when: When::Timed {
                start: "2026-11-12T10:15:00Z".parse::<Timestamp>().unwrap().as_millisecond(),
                end: "2026-11-12T11:45:00Z".parse::<Timestamp>().unwrap().as_millisecond(),
                timezone: "UTC".into(),
            },
            details: Details {
                occurrence: Occurrence::Single,
                notes: "Bring notes".into(),
                location: "Room 4".into(),
                ..Default::default()
            },
        };
        let calendars = vec![CalendarRow {
            id: 4,
            account: 1,
            account_name: "Work".into(),
            name: "Team".into(),
            key: "c:4".into(),
            tone: 7,
            shade: 1,
            writable: true,
            primary: true,
        }];
        let accounts = vec![CalendarAccount {
            id: 1,
            name: "Work".into(),
            address: "work@example.com".into(),
            tone: 7,
            connected: true,
            google: true,
            caldav: false,
            calendarless: false,
        }];
        let cards = map_stored_event(9, &event, &calendars, &accounts, &tz);
        assert_eq!(cards.len(), 1);
        let card = &cards[0];
        assert_eq!(card.id, "e:9");
        assert_eq!(card.source_id, 9);
        assert_eq!(card.day, day_number(2026, 11, 12));
        assert_eq!(card.start_minute, 615);
        assert_eq!(card.end_minute, 705);
        assert_eq!(card.calendar, "Team");
        assert_eq!(card.account_name, "Work");
        assert_eq!(card.calendar_key, "c:4");
        assert_eq!(card.color_tone, 7);
        assert_eq!(card.notes, "Bring notes");
        assert_eq!(card.location, "Room 4");
        assert!(!card.all_day);
    }

    #[test]
    fn an_all_day_event_keeps_its_span_and_calendar_key() {
        let tz = TimeZone::UTC;
        let event = CalendarEvent {
            calendar: 2,
            uid: "trip".into(),
            title: "Trip".into(),
            when: When::AllDay {
                start: "2026-12-10".into(),
                end: "2026-12-13".into(),
            },
            details: Details::default(),
        };
        let calendars = vec![CalendarRow {
            id: 2,
            account: 1,
            account_name: "Home".into(),
            name: "Family".into(),
            key: "c:2".into(),
            tone: 2,
            shade: 1,
            writable: true,
            primary: false,
        }];
        let cards = map_stored_event(3, &event, &calendars, &[], &tz);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].day, day_number(2026, 12, 10));
        assert_eq!(cards[0].span, 3);
        assert!(cards[0].all_day);
        assert_eq!(cards[0].calendar_key, "c:2");
    }

    #[test]
    fn a_booking_maps_status_answers_and_event_type_color() {
        let tz = TimeZone::UTC;
        let event_types = json!([{
            "id": "et1",
            "config": {
                "color": 3,
                "questions": [{ "id": "q1", "label": "Topic" }]
            }
        }]);
        let value = json!({
            "id": "b1",
            "name": "Lena Fischer",
            "email": "lena@example.com",
            "eventTypeId": "et1",
            "eventType": { "title": "Intro call" },
            "start": "2026-12-29T14:00:00Z",
            "end": "2026-12-29T14:30:00Z",
            "status": "pending",
            "place": "Google Meet",
            "guests": ["mia@example.com"],
            "answers": { "q1": "Launch plan" },
            "timezone": "UTC",
            "createdAt": "2026-12-28T09:00:00Z",
            "hostNote": "Call early",
            "noShow": false
        });
        let booking = map_booking(&value, &event_types, &tz).unwrap();
        assert_eq!(booking.id, "b1");
        assert_eq!(booking.name, "Lena Fischer");
        assert_eq!(booking.event_type, "Intro call");
        assert_eq!(booking.status, BookingStatus::Pending);
        assert_eq!(booking.start_day, day_number(2026, 12, 29));
        assert_eq!(booking.start_minute, 14 * 60);
        assert_eq!(booking.end_minute, 14 * 60 + 30);
        assert_eq!(booking.location, "Google Meet");
        assert_eq!(booking.guests, vec!["mia@example.com".to_string()]);
        assert_eq!(booking.question, "Topic");
        assert_eq!(booking.answer, "Launch plan");
        assert_eq!(booking.note, "Call early");
        assert_eq!(booking.tone, 3);
        assert_eq!(booking.status.label(), "Needs your OK");
    }

    #[test]
    fn draft_times_become_utc_instants_and_all_day_dates() {
        let tz = TimeZone::UTC;
        let day = day_number(2026, 11, 12);
        let mut draft = EventDraft::quick(day);
        draft.start_minute = 600;
        draft.end_minute = 660;
        match draft_when(&draft, &tz).unwrap() {
            When::Timed { start, end, .. } => {
                assert_eq!(start, "2026-11-12T10:00:00Z".parse::<Timestamp>().unwrap().as_millisecond());
                assert_eq!(end, "2026-11-12T11:00:00Z".parse::<Timestamp>().unwrap().as_millisecond());
            }
            other => panic!("unexpected when: {other:?}"),
        }
        draft.all_day = true;
        match draft_when(&draft, &tz).unwrap() {
            When::AllDay { start, end } => {
                assert_eq!(start, "2026-11-12");
                assert_eq!(end, "2026-11-13");
            }
            other => panic!("unexpected when: {other:?}"),
        }
    }

    #[test]
    fn a_booking_link_prefers_the_host_url_and_falls_back_to_the_setup_slug() {
        let snapshot = json!({ "host": { "url": "https://book.example.com/sam" } });
        assert_eq!(
            booking_link_from_snapshot(&snapshot),
            "https://book.example.com/sam"
        );
        let snapshot = json!({ "host": null, "setup": { "slug": "sam-rivera" } });
        let link = booking_link_from_snapshot(&snapshot);
        assert!(link.ends_with("/sam-rivera"));
    }
}
