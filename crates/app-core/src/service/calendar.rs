//! Google Calendar is opened on demand, independent of each account's mail transport. The
//! engine syncs each account's calendar window and sends its queued changes through the source
//! that `mailbox-backends` makes (contract v12b); the sign-in and the week refresh here share its
//! sessions. A week outside the engine's window reads through the same `Backends::calendar`
//! for every provider (Google, CalDAV, Graph).
use super::{SIGN_IN_TIMEOUT, Service};
use mailbox_auth::{
    Endpoints, GoogleClient, GoogleOAuth, GoogleTokens, Grant, SecretKind, SignInFailure, grants,
};
use mailbox_core::contract::calendar::{
    CalendarCursor, CalendarInfo, CalendarRange, CalendarSource, CalendarUpdate, Change,
    ConferenceKind, ConferenceState, Details, EventAction, EventEdit, Guest, GuestStatus,
    LocalChange, NewEvent, Occurrence, RepeatRule, Role, RoomState, Scope, When,
};
use mailbox_core::contract::{
    Error, Result,
    model::{Account, AccountId, ProfileId, ServiceConfig},
};
use mailbox_gmail::calendar::BASE_URL;
use mailbox_store::calendar::{CalendarEvent, FailedCalendar};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use std::collections::HashSet;
use std::fmt;
use tokio::sync::oneshot;

/// How a refresh ended when it did not fail as a whole.
#[derive(Debug, PartialEq, Eq)]
pub enum Refresh {
    /// The week is saved. `failed` names the calendars that could not be read this time (they
    /// keep their saved events).
    Synced { failed: Vec<String> },
    /// A newer refresh or a local save finished first. Nothing changed; nothing to report.
    Superseded,
}

/// Why a Google calendar consent did not connect the calendar.
#[derive(Debug)]
pub enum ConsentError {
    /// The person chose `got` on Google's page; the account is `expected`. Only a new consent
    /// with the other account fixes it: nothing tries again on its own (the contract's `Auth`).
    WrongAccount {
        expected: String,
        got: String,
    },
    Failed(Error),
}

impl From<Error> for ConsentError {
    fn from(e: Error) -> Self {
        ConsentError::Failed(e)
    }
}

impl ConsentError {
    /// What happened and the next step, for the person.
    pub fn text(&self) -> String {
        match self {
            ConsentError::WrongAccount { expected, got } => {
                format!("You chose {got}. On the Google page, choose {expected}.")
            }
            ConsentError::Failed(e) => e.to_string(),
        }
    }
}

/// For logs: no address.
impl fmt::Display for ConsentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConsentError::WrongAccount { .. } => f.write_str("Google gave a different account"),
            ConsentError::Failed(e) => e.fmt(f),
        }
    }
}

/// Errors that hold for every calendar of the account: stop the whole refresh.
fn account_wide(error: &Error) -> bool {
    matches!(
        error,
        Error::Auth(_)
            | Error::Offline(_)
            | Error::Server {
                retry_after: Some(_),
                ..
            }
    )
}

/// A Google account can connect its Google calendar: with a Google sign-in, or with an app
/// password on Gmail.
pub fn supports_google(account: &Account) -> bool {
    account.profile == ProfileId::Google
}

pub fn connected(account: &Account) -> bool {
    account.calendar.is_some()
}

/// The Account cannot have a calendar in Mailbox: its provider does not share one with mail
/// apps (Proton). A Microsoft Account is never one: the Microsoft sign-in brings its calendar
/// (Graph), and one from before that has no calendar that a step here could turn on.
pub fn calendarless(account: &Account) -> bool {
    !connected(account)
        && !supports_google(account)
        && !super::caldav::can_connect(account)
        && mailbox_providers::of_account(account).calendar.is_none()
}

pub fn valid_guests(guests: &[String]) -> Result<()> {
    if guests
        .iter()
        .all(|email| crate::compose::valid_address(email.trim()))
    {
        return Ok(());
    }
    Err(Error::Invalid(
        "Enter a valid email address for each guest.".into(),
    ))
}

/// Trims the guest addresses, drops blanks and checks each address.
pub fn normalize_guests(guests: &[String]) -> Result<Vec<String>> {
    let cleaned: Vec<String> = guests
        .iter()
        .map(|email| email.trim().to_string())
        .filter(|email| !email.is_empty())
        .collect();
    valid_guests(&cleaned)?;
    Ok(cleaned)
}

fn guest_entries(guests: &[String]) -> Vec<Guest> {
    guests
        .iter()
        .map(|email| Guest {
            email: email.clone(),
            name: email.clone(),
            status: GuestStatus::Unanswered,
            is_self: false,
        })
        .collect()
}

/// Checks the shape of a repeat rule before it is queued for the provider.
pub fn validate_repeat_rule(repeat: &RepeatRule) -> Result<()> {
    if repeat.timezone.trim().is_empty() {
        return Err(Error::Invalid("Choose a time zone for the repeat.".into()));
    }
    let value: serde_json::Value = serde_json::from_str(&repeat.draft)
        .map_err(|_| Error::Invalid("Choose a valid repeat schedule.".into()))?;
    let frequency = value
        .get("frequency")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| Error::Invalid("Choose a valid repeat schedule.".into()))?;
    if !matches!(frequency, "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY") {
        return Err(Error::Invalid("Choose a valid repeat schedule.".into()));
    }
    let interval = value
        .get("interval")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(1);
    if !(1..=999).contains(&interval) {
        return Err(Error::Invalid(
            "Choose a positive repeat interval.".into(),
        ));
    }
    if let Some(weekdays) = value.get("weekdays").and_then(serde_json::Value::as_array)
        && (!weekdays.is_empty()
            && (frequency != "WEEKLY"
                || weekdays
                    .iter()
                    .any(|day| !day.as_i64().is_some_and(|day| (1..=7).contains(&day)))))
    {
        return Err(Error::Invalid(
            "Choose a valid weekday for the repeat.".into(),
        ));
    }
    let count = value.get("count").and_then(serde_json::Value::as_i64);
    let until = value.get("until").and_then(serde_json::Value::as_str);
    if count == Some(0) || (count.is_some() && until.is_some()) {
        return Err(Error::Invalid(
            "Choose a positive repeat count and one ending.".into(),
        ));
    }
    if let Some(until) = until {
        until
            .parse::<jiff::civil::Date>()
            .map_err(|_| Error::Invalid("Choose a valid series end date.".into()))?;
    }
    Ok(())
}

pub(super) fn oauth() -> Result<GoogleOAuth> {
    GoogleOAuth::new(GoogleClient::from_config()?, Endpoints::google())
}

fn week(start: &str) -> Result<CalendarRange> {
    let invalid = |_| Error::Invalid("This week is outside the supported date range.".into());
    let first: Date = start.parse().map_err(invalid)?;
    let end = first.checked_add(7.days()).map_err(invalid)?;
    let zone = TimeZone::system();
    let midnight = |day: Date| {
        zone.to_timestamp(day.at(0, 0, 0, 0))
            .map(|ts| ts.as_millisecond())
            .map_err(invalid)
    };
    Ok(CalendarRange {
        start_ms: midnight(first)?,
        end_ms: midnight(end)?,
        start_date: start.into(),
        end_date: end.to_string(),
    })
}

impl Service {
    pub async fn authorize_calendar(
        &self,
        id: AccountId,
        browser: impl FnOnce(&str),
        cancelled: oneshot::Receiver<()>,
    ) -> std::result::Result<bool, ConsentError> {
        if !self.desktop_enabled() {
            return Err(Error::Offline(
                "Calendar connections are unavailable in this mode.".into(),
            )
            .into());
        }
        self.authorize_calendar_with(id, browser, cancelled, oauth()?, BASE_URL)
            .await
    }

    async fn authorize_calendar_with(
        &self,
        id: AccountId,
        browser: impl FnOnce(&str),
        mut cancelled: oneshot::Receiver<()>,
        oauth: GoogleOAuth,
        base_url: &str,
    ) -> std::result::Result<bool, ConsentError> {
        let account = self.account(id).filter(supports_google).ok_or_else(|| {
            Error::Invalid("Select a Google account to connect its calendar.".into())
        })?;
        let secrets = self
            .secrets
            .as_ref()
            .ok_or_else(|| Error::Invalid("Calendar connection unavailable.".into()))?
            .clone();
        let Some(grant) = self
            .calendar_consent(&oauth, &account.address, false, browser, &mut cancelled)
            .await?
        else {
            return Ok(false);
        };
        let _change = tokio::select! {
            biased;
            _ = &mut cancelled => return Ok(false),
            lock = self.account_changes.lock() => lock,
        };
        let mut account = self
            .account(id)
            .ok_or_else(|| Error::NotFound("This account was removed.".into()))?;
        let mut readers = self.backends.calendars().lock_readers().await;
        if !matches!(
            cancelled.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ) {
            return Ok(false);
        }
        readers.retire(id).await;
        grants::keep(
            secrets.as_ref(),
            id,
            SecretKind::CalendarRefreshToken,
            grant.refresh_token(),
            oauth.client_id(),
        )
        .await?;
        let tokens = GoogleTokens::from_grant(oauth, grant).saving_calendar_to(secrets, id);
        let session = readers.open(id, tokens, base_url, &account.address)?;
        account.calendar = Some(ServiceConfig::google_calendar());
        let source = self.backends.calendar(&account);
        self.save_accounts(vec![account]).await?;
        readers.insert(id, session);
        drop(readers);
        // The account's calendar loop starts (or starts again) with this grant.
        if let Err(e) = self.engine.set_calendar_source(id, source) {
            log::warn!("the calendar does not sync until the next start: {e}");
        }
        Ok(true)
    }

    async fn calendar_consent(
        &self,
        oauth: &GoogleOAuth,
        address: &str,
        write: bool,
        browser: impl FnOnce(&str),
        cancelled: &mut oneshot::Receiver<()>,
    ) -> std::result::Result<Option<Grant>, ConsentError> {
        let authorize = async {
            self.keyring_ready().await?;
            let sign_in = if write {
                oauth.sign_in_for_calendar_events(address).await?
            } else {
                oauth.sign_in_for_calendar(address).await?
            };
            browser(sign_in.url());
            sign_in.finish().await.map_err(|e| match e {
                SignInFailure::Refused(reason) if reason.contains("access_denied") => {
                    Error::Auth("Calendar access was declined.".into()).into()
                }
                SignInFailure::WrongAccount { expected, got } => {
                    ConsentError::WrongAccount { expected, got }
                }
                other => Error::from(other).into(),
            })
        };
        tokio::select! {
            biased;
            _ = cancelled => Ok(None),
            result = tokio::time::timeout(SIGN_IN_TIMEOUT, authorize) => result
                .map_err(|_| Error::Invalid("Google sign-in timed out. Try connecting again.".into()))?.map(Some),
        }
    }

    /// Asks Google for the event write permission (the browser opens) and keeps the grant.
    /// `Ok(false)` when the person cancelled.
    pub async fn authorize_calendar_writes(
        &self,
        id: AccountId,
        browser: impl FnOnce(&str),
        cancelled: oneshot::Receiver<()>,
    ) -> std::result::Result<bool, ConsentError> {
        if !self.desktop_enabled() {
            return Err(Error::Offline(
                "Calendar connections are unavailable in this mode.".into(),
            )
            .into());
        }
        self.authorize_calendar_writes_with(id, browser, cancelled, oauth()?, BASE_URL)
            .await
    }

    async fn authorize_calendar_writes_with(
        &self,
        id: AccountId,
        browser: impl FnOnce(&str),
        mut cancelled: oneshot::Receiver<()>,
        oauth: GoogleOAuth,
        base: &str,
    ) -> std::result::Result<bool, ConsentError> {
        let account = self.account(id).filter(connected).ok_or_else(|| {
            Error::Invalid("Connect Google Calendar before saving events.".into())
        })?;
        let secrets = self
            .secrets
            .as_ref()
            .ok_or_else(|| Error::Invalid("Calendar connection unavailable.".into()))?
            .clone();
        let Some(grant) = self
            .calendar_consent(&oauth, &account.address, true, browser, &mut cancelled)
            .await?
        else {
            return Ok(false);
        };
        let _change = self.account_changes.lock().await;
        if !self.account(id).is_some_and(|account| connected(&account)) {
            return Err(Error::NotFound("This account was removed.".into()).into());
        }
        let mut writers = self.backends.calendars().lock_writers().await;
        if cancelled.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
            return Ok(false);
        }
        writers.retire(id).await;
        grants::keep(
            secrets.as_ref(),
            id,
            SecretKind::CalendarWriteRefreshToken,
            grant.refresh_token(),
            oauth.client_id(),
        )
        .await?;
        let tokens = GoogleTokens::from_grant(oauth, grant).saving_calendar_writes_to(secrets, id);
        writers.open(id, tokens, base)?;
        drop(writers);
        // The account's queued changes wait for this sign-in.
        self.engine.sync_calendar(id);
        Ok(true)
    }

    pub async fn refresh_calendar(&self, id: AccountId, start: &str) -> Result<Refresh> {
        if !self.desktop_enabled() {
            return Err(Error::Offline("Calendar sync is offline.".into()));
        }
        self.refresh_week(id, start).await
    }

    /// The week through the account's calendar provider (docs/adr/0016 D5). A Graph or CalDAV
    /// read gets a source of its own, so it never changes what the engine's source remembers of
    /// series; Google's shared read session keeps only the calendar list.
    async fn refresh_week(&self, id: AccountId, start: &str) -> Result<Refresh> {
        let source = self
            .account(id)
            .filter(connected)
            .and_then(|account| self.backends.calendar(&account))
            .ok_or_else(|| Error::Invalid("Connect this calendar first.".into()))?;
        self.refresh_calendar_with(id, start, source.as_ref()).await
    }

    /// Reads a week outside the engine's window (contract v15): a snapshot of the week for each
    /// calendar, which keeps the window's cursors. One calendar that cannot be read does not
    /// stop the others: it keeps its saved events and is named in the result. Only errors that
    /// hold for the whole account stop the refresh, and so does a refresh in which every
    /// calendar failed.
    async fn refresh_calendar_with(
        &self,
        id: AccountId,
        start: &str,
        source: &dyn CalendarSource,
    ) -> Result<Refresh> {
        let range = week(start)?;
        let sync = self
            .calendar_write(move |store| store.begin_calendar_sync(id, range))
            .await?;
        let calendars = source.calendars().await?;
        let mut snapshots = Vec::with_capacity(calendars.len());
        let mut failed = Vec::new();
        let mut first_error = None;
        for (i, remote) in calendars.into_iter().enumerate() {
            let shade = if remote.primary { 1 } else { 2 + (i % 2) as u8 };
            let update = CalendarUpdate::new(remote, shade);
            match read_week(source, update, sync.range()).await {
                Ok(update) => snapshots.push(update),
                Err((error, _)) if account_wide(&error) => return Err(error),
                Err((error, remote)) => {
                    log::warn!("a calendar was not refreshed: {error}");
                    first_error.get_or_insert(error);
                    failed.push((
                        remote.name,
                        FailedCalendar {
                            remote_id: remote.remote_id,
                            cursor_expired: false,
                        },
                    ));
                }
            }
        }
        // A calendar's name can be an address: the line has the count only.
        let skipped: Vec<usize> = snapshots
            .iter()
            .map(|u| u.skipped)
            .filter(|&n| n > 0)
            .collect();
        let all_failed = snapshots.is_empty() && !failed.is_empty();
        let (names, failed): (Vec<_>, Vec<_>) = failed.into_iter().unzip();
        let applied = self
            .calendar_write(move |store| store.apply_calendar_refresh(&sync, &snapshots, &failed))
            .await?;
        if !applied {
            return Ok(Refresh::Superseded);
        }
        for count in skipped {
            log::warn!("skipped {count} unreadable events in a calendar");
        }
        match first_error {
            Some(error) if all_failed => Err(error),
            _ => Ok(Refresh::Synced { failed: names }),
        }
    }
}

/// Every page of a snapshot of `week` for one calendar. The pages carry no cursor to keep:
/// the stored cursor belongs to the engine's window. On a failure, the calendar's listing.
async fn read_week(
    source: &dyn CalendarSource,
    mut update: CalendarUpdate,
    week: &CalendarRange,
) -> std::result::Result<CalendarUpdate, (Error, Box<CalendarInfo>)> {
    let mut cursor: Option<CalendarCursor> = None;
    let mut seen = HashSet::new();
    loop {
        let page = match source
            .changes(&update.info.remote_id, week, cursor.as_ref())
            .await
        {
            Ok(page) if page.more && !seen.insert(page.cursor.clone()) => {
                return Err((
                    Error::Rejected("Repeated calendar page".into()),
                    Box::new(update.info),
                ));
            }
            Ok(page) => page,
            Err(error) => return Err((error, Box::new(update.info))),
        };
        let next = page.more.then(|| page.cursor.clone());
        update.add(page);
        match next {
            Some(next) => cursor = Some(next),
            None => {
                update.cursor = None;
                return Ok(update);
            }
        }
    }
}

/// A new event from the Rune calendar draft, queued for its provider.
#[derive(Clone, Debug)]
pub struct CalendarEventInput {
    pub calendar: i64,
    pub request: String,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub guests: Vec<String>,
    pub when: When,
    pub repeat: Option<RepeatRule>,
    pub add_meet: bool,
}

/// An edit of an event the person organizes.
#[derive(Clone, Debug)]
pub struct CalendarEventUpdate {
    pub id: i64,
    pub request: String,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub guests: Vec<String>,
    pub when: Option<When>,
    pub add_meet: bool,
}

/// The title and time of an event, checked before it is queued.
pub fn validate_event_fields(title: &str, when: Option<&When>) -> Result<()> {
    if title.trim().is_empty() {
        return Err(Error::Invalid("Enter a title for the event.".into()));
    }
    match when {
        Some(When::Timed { start, end, .. }) if start >= end => {
            Err(Error::Invalid("Choose an end after the start.".into()))
        }
        Some(When::AllDay { start, end }) => {
            let first: jiff::civil::Date = start
                .parse()
                .map_err(|_| Error::Invalid("Choose a valid date for the event.".into()))?;
            let last: jiff::civil::Date = end
                .parse()
                .map_err(|_| Error::Invalid("Choose a valid date for the event.".into()))?;
            if first >= last {
                Err(Error::Invalid("Choose an end after the start.".into()))
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

impl Service {
    /// Queues a new event in a writable calendar and returns its local row id. The provider
    /// gets a Google Meet room when `add_meet` is set.
    pub async fn create_calendar_event(&self, input: CalendarEventInput) -> Result<i64> {
        validate_event_fields(&input.title, Some(&input.when))?;
        let guests = normalize_guests(&input.guests)?;
        if let Some(repeat) = &input.repeat {
            validate_repeat_rule(repeat)?;
        }
        let title = input.title.trim().to_owned();
        let calendar = self
            .calendar_read(move |store| {
                store
                    .calendars()?
                    .into_iter()
                    .find(|c| c.id == input.calendar && c.writable)
                    .ok_or_else(|| Error::Invalid("Choose a calendar that you can edit.".into()))
            })
            .await?;
        let calendar_id = calendar.id;
        let account = calendar.account;
        let uid = input.request.replace('-', "");
        if uid.is_empty() {
            return Err(Error::Invalid("This event has no request id.".into()));
        }
        let event = CalendarEvent {
            calendar: calendar.id,
            uid: uid.clone(),
            title: title.clone(),
            when: input.when.clone(),
            details: Details {
                occurrence: Occurrence::Single,
                role: Role::Organizer,
                location: input.location.trim().to_owned(),
                notes: input.notes,
                guests: guest_entries(&guests),
                conference: input.add_meet.then(|| ConferenceState {
                    kind: ConferenceKind::Meet,
                    state: RoomState::Pending,
                }),
                ..Default::default()
            },
        };
        let action = EventAction {
            request: input.request,
            calendar: calendar.remote_id.clone(),
            uid: uid.clone(),
            etag: String::new(),
            series: None,
            scope: Scope::This,
            change: Change::Create(NewEvent {
                id: uid.clone(),
                title,
                when: input.when.clone(),
                guests,
                add_meet: input.add_meet,
                repeat: input.repeat,
            }),
        };
        let (start_ms, end_ms, start_date, end_date) = match &input.when {
            When::Timed { start, end, .. } => {
                (start.saturating_sub(1), end.saturating_add(1), String::new(), String::new())
            }
            When::AllDay { start, end } => (0, 0, start.clone(), end.clone()),
        };
        let local_id = self
            .calendar_write(move |store| {
                store.queue_calendar_action(calendar_id, &action, LocalChange::Save(&[event]))?;
                store
                    .calendar_events(start_ms, end_ms, &start_date, &end_date)?
                    .into_iter()
                    .find(|(_, row)| row.calendar == calendar_id && row.uid == uid)
                    .map(|(id, _)| id)
                    .ok_or_else(|| Error::Storage("The new event was not saved.".into()))
            })
            .await?;
        self.engine.send_calendar_actions(account);
        Ok(local_id)
    }

    /// Queues an edit of an event the person organizes. The provider gets the changes the
    /// person can make in the Rune editor: title, time, place and a Meet room.
    pub async fn update_calendar_event(&self, update: CalendarEventUpdate) -> Result<()> {
        validate_event_fields(&update.title, update.when.as_ref())?;
        let id = update.id;
        let (mut event, calendar) = self
            .calendar_read(move |store| {
                let event = store.calendar_event(id)?;
                let calendar = store
                    .calendars()?
                    .into_iter()
                    .find(|c| c.id == event.calendar && c.writable)
                    .ok_or_else(|| Error::Invalid("Choose a calendar that you can edit.".into()))?;
                Ok((event, calendar))
            })
            .await?;
        if event.details.role != Role::Organizer || event.details.cancelled {
            return Err(Error::Invalid(
                "This event can no longer be edited.".into(),
            ));
        }
        let title = update.title.trim().to_owned();
        self.queue_calendar_edit(event, calendar, update, title)
            .await
    }

    async fn queue_calendar_edit(
        &self,
        mut event: CalendarEvent,
        calendar: mailbox_store::calendar::Calendar,
        update: CalendarEventUpdate,
        title: String,
    ) -> Result<()> {
        let guests = normalize_guests(&update.guests)?;
        let old_guests: Vec<String> = event
            .details
            .guests
            .iter()
            .filter(|g| !g.email.is_empty())
            .map(|g| g.email.clone())
            .collect();
        let removed_guests: Vec<String> = old_guests
            .into_iter()
            .filter(|old| !guests.iter().any(|new| new.eq_ignore_ascii_case(old)))
            .collect();
        let changed_title = (title != event.title.trim()).then(|| title.clone());
        if let Some(title) = &changed_title {
            event.title.clone_from(title);
        }
        if let Some(when) = &update.when {
            event.when = when.clone();
        }
        event.details.location = update.location.trim().to_owned();
        event.details.notes = update.notes;
        event.details.guests = guest_entries(&guests);
        if update.add_meet && event.details.conference.is_none() {
            event.details.conference = Some(ConferenceState {
                kind: ConferenceKind::Meet,
                state: RoomState::Pending,
            });
        }
        let edit = EventEdit {
            title: changed_title,
            when: update.when,
            guests,
            removed_guests,
            add_meet: update.add_meet,
        };
        let calendar_id = calendar.id;
        let account = calendar.account;
        let action = EventAction {
            request: update.request,
            calendar: calendar.remote_id,
            uid: event.uid.clone(),
            etag: event.details.etag.clone(),
            series: None,
            scope: Scope::This,
            change: Change::Edit(edit),
        };
        self.calendar_write(move |store| {
            store.queue_calendar_action(calendar_id, &action, LocalChange::Save(&[event]))
        })
        .await?;
        self.engine.send_calendar_actions(account);
        Ok(())
    }

    /// Queues the delete (organizer) or removal (guest copy) of an event.
    pub async fn delete_calendar_event(&self, id: i64, request: &str) -> Result<()> {
        if request.trim().is_empty() {
            return Err(Error::Invalid("This event has no request id.".into()));
        }
        let request = request.to_owned();
        let (event, calendar) = self
            .calendar_read(move |store| {
                let event = store.calendar_event(id)?;
                let calendar = store
                    .calendars()?
                    .into_iter()
                    .find(|c| c.id == event.calendar && c.writable)
                    .ok_or_else(|| Error::Invalid("Choose a calendar that you can edit.".into()))?;
                Ok((event, calendar))
            })
            .await?;
        let change = match event.details.role {
            Role::Organizer => Change::Delete,
            Role::Guest if event.details.own_guest_copy => Change::Remove,
            _ => {
                return Err(Error::Invalid(
                    "This event cannot be removed.".into(),
                ));
            }
        };
        let series = (!event.details.series_id.is_empty()).then(|| event.details.series_id.clone());
        let uid = event.uid.clone();
        let calendar_id = calendar.id;
        let account = calendar.account;
        let action = EventAction {
            request,
            calendar: calendar.remote_id,
            uid: uid.clone(),
            etag: event.details.etag.clone(),
            series,
            scope: Scope::This,
            change,
        };
        self.calendar_write(move |store| {
            store.queue_calendar_action(
                calendar_id,
                &action,
                LocalChange::Series {
                    uid: &uid,
                    series: None,
                    following: None,
                    answer: None,
                },
            )
        })
        .await?;
        self.engine.send_calendar_actions(account);
        Ok(())
    }
}

#[cfg(test)]
#[path = "calendar_rune_tests.rs"]
mod rune_tests;

#[cfg(test)]
mod tests;
