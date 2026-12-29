//! JSON-shaped calls for the Rune booking screens, so they do not need the booking wire
//! crate. Every function calls the same [`Bookings`] state and service methods as the Qt
//! screens.

use std::path::PathBuf;

use mailbox_booking::Edit;
use mailbox_booking::local;
use mailbox_booking::model::{
    BookingQuery, CalendarChoice, SlotQuery, View,
};
use serde::Serialize;
use serde_json::{Value, json};

use super::{Answer, Bookings, Consent, Refusal, Snapshot};

fn to_value<T: Serialize>(value: T) -> Answer<Value> {
    serde_json::to_value(value).map_err(|_| Refusal::text("Mailbox could not read the answer."))
}

impl Bookings {
    /// The current local copy and connection state, as the Qt bridge's `snapshotJson`.
    pub async fn rune_snapshot(&self) -> Value {
        let state = self.state.lock().await;
        let data = &state.local.data;
        let demo = self.demo.lock().map(|d| d.is_some()).unwrap_or(false);
        let snapshot = Snapshot {
            loaded: state.loaded,
            on: state.local.is_on(),
            reach: state.reach,
            host: data.host.clone(),
            connections: data.connections.clone(),
            calendars: data.calendars.clone(),
            schedules: data.schedules.clone(),
            event_types: data.event_types.clone(),
            bookings: data.bookings.clone(),
            waiting: data.queue.iter().map(|e| e.target().to_owned()).collect(),
            synced_at: data.synced_at.clone(),
            setup: data.setup.clone(),
            turning: state.turning.clone(),
            kept: data.kept.len(),
            offline: state.offline,
            last_target: data.last_target.clone(),
            demo,
        };
        serde_json::to_value(snapshot).unwrap_or(Value::Null)
    }

    pub async fn rune_setup(&self) -> Answer<Value> {
        let setup = self.start_setup().await?;
        to_value(setup)
    }

    pub async fn rune_save_setup(&self, setup: &Value) -> Answer<()> {
        let setup: local::Setup = serde_json::from_value(setup.clone())
            .map_err(|_| Refusal::text("Mailbox could not read the setup."))?;
        self.save_setup(setup).await
    }

    pub async fn rune_slug_check(&self, slug: &str, name: &str) -> Answer<Value> {
        let check = self.slug_check(slug, name).await?;
        to_value(check)
    }

    pub async fn rune_edit(&self, edit: &Value) -> Answer<()> {
        let edit: Edit = serde_json::from_value(edit.clone())
            .map_err(|_| Refusal::text("Mailbox could not read this change."))?;
        self.edit(edit).await;
        Ok(())
    }

    pub async fn rune_turn_on(&self, consent: &dyn Consent) -> Answer<Value> {
        let host = self.turn_on(consent).await?;
        to_value(host)
    }

    pub async fn rune_turn_off(&self) -> Answer<()> {
        self.turn_off().await
    }

    pub async fn rune_set_calendars(
        &self,
        calendars: &Value,
        consent: &dyn Consent,
    ) -> Answer<()> {
        let calendars: Vec<CalendarChoice> = serde_json::from_value(calendars.clone())
            .map_err(|_| Refusal::text("Mailbox could not read the calendars."))?;
        self.set_calendars(calendars, consent).await
    }

    pub async fn rune_use_target(
        &self,
        account: i64,
        remote_id: &str,
        name: &str,
        consent: &dyn Consent,
    ) -> Answer<()> {
        self.use_target(
            mailbox_core::contract::model::AccountId(account),
            remote_id,
            name,
            consent,
        )
        .await
    }

    pub async fn rune_act(&self, id: &str, action: &str, value: &str) -> Answer<Value> {
        let booking = self.act(id, action, value).await?;
        to_value(booking)
    }

    pub async fn rune_slots(
        &self,
        event_type: &str,
        from: &str,
        to: &str,
        timezone: &str,
        duration: Option<i64>,
    ) -> Answer<Value> {
        let query = SlotQuery {
            from: from.to_owned(),
            to: to.to_owned(),
            timezone: timezone.to_owned(),
            duration: duration.map(|minutes| minutes.max(0) as u32),
        };
        let slots = self.slots(event_type, query).await?;
        to_value(slots)
    }

    pub async fn rune_bookings(
        &self,
        view: &str,
        q: &str,
        event_type: &str,
    ) -> Answer<Value> {
        let query = BookingQuery {
            view: View::parse(view).unwrap_or_default(),
            q: q.to_owned(),
            event_type: event_type.to_owned(),
            cursor: None,
        };
        let (page, offline) = self.bookings(query).await?;
        Ok(json!({
            "bookings": page.bookings,
            "cursor": page.cursor,
            "offline": offline,
        }))
    }

    pub async fn rune_export_csv(&self, view: &str, path: &str) -> Answer<Value> {
        let view = View::parse(view).unwrap_or_default();
        let saved = self.export_csv(view, PathBuf::from(path)).await?;
        Ok(json!({ "path": saved }))
    }

    /// The bookings of `view` as the CSV the service makes, for the Rune preview.
    pub async fn rune_bookings_csv(&self, view: &str) -> Answer<String> {
        let view = View::parse(view).unwrap_or_default();
        let bytes = self.client().await.bookings_csv(view).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub async fn rune_reload(&self) {
        self.reload().await;
    }
}
