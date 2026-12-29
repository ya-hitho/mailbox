//! Invitation cards in the reader.
//!
//! `ServiceAdapter` asks the engine for each message's invitation once when it builds a thread
//! and stores a plain [`InvitationCard`] here. The reader renders the card above the message
//! body. Answering sends the RSVP through `Engine::answer_invitation` with a unique request id.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{col, el, row, text, El};
use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, metrics, typography, Palette};

use mailbox_app_core::calendar_week::invitation as meeting_rules;
use mailbox_core::contract::calendar::{Rsvp, When};
use mailbox_core::contract::model::{AccountId, MessageId};
use mailbox_sync::{Invitation, InvitationOutcome, OutboxItem, OutboxState};

use crate::state::State;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvitationCard {
    pub message_id: String,
    pub account_id: i64,
    /// The calendar copy the answer changes; -1 when there is none.
    pub copy_id: i64,
    /// `event`, `notVouched`, `notInvited` or `unusable`.
    pub kind: String,
    /// `request`, `cancel` or `reply`.
    pub method: String,
    /// `taken`, `cancelled`, `older` or `answer`.
    pub outcome: String,
    pub verified: bool,
    pub title: String,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    pub all_day: bool,
    pub start_date: String,
    pub end_date: String,
    pub location: String,
    pub join_url: String,
    pub join_name: String,
    pub rrule: Vec<String>,
    pub organizer_name: String,
    pub organizer_email: String,
    pub others: usize,
    pub sent_by: String,
    pub organizer_changed: bool,
    pub updated: bool,
    /// The account's answer on its copy: `yes`, `maybe`, `no` or empty.
    pub answer: String,
    /// `queued`, `sending`, `sent`, `failed` or empty.
    pub delivery: String,
    pub reason: String,
    pub answers: Vec<InvitationAnswer>,
    pub tally_yes: usize,
    pub tally_maybe: usize,
    pub tally_no: usize,
    pub tally_none: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvitationAnswer {
    pub name: String,
    pub email: String,
    pub answer: String,
}

impl InvitationCard {
    pub fn is_event(&self) -> bool {
        self.kind == "event"
    }

    pub fn can_answer(&self) -> bool {
        self.is_event() && self.copy_id >= 0 && self.method != "cancel" && self.outcome != "cancelled"
    }

    pub fn status_text(&self) -> String {
        if !self.is_event() {
            return match self.kind.as_str() {
                "notVouched" => "Mailbox could not verify this invitation's sender.".to_string(),
                "notInvited" => "This invitation is not addressed to you.".to_string(),
                "unusable" => "Mailbox cannot read this invitation.".to_string(),
                _ => String::new(),
            };
        }
        if self.method == "cancel" || self.outcome == "cancelled" {
            return "This event was cancelled.".to_string();
        }
        if self.outcome == "older" {
            return "Mailbox already has a newer invitation for this event.".to_string();
        }
        match self.delivery.as_str() {
            "failed" if !self.reason.trim().is_empty() => {
                format!("Mailbox could not send your answer. {}", self.reason.trim())
            }
            "failed" => "Mailbox could not send your answer.".to_string(),
            "queued" | "sending" => "Mailbox is sending your answer.".to_string(),
            "sent" => "Your answer was sent.".to_string(),
            _ if !self.answer.is_empty() => "Your answer is saved on your calendar.".to_string(),
            _ => String::new(),
        }
    }

    pub fn answer_label(&self) -> &'static str {
        match self.answer.as_str() {
            "yes" => "Yes",
            "maybe" => "Maybe",
            "no" => "No",
            _ => "",
        }
    }

    pub fn when_text(&self) -> String {
        if self.all_day {
            if self.start_date.is_empty() {
                return "All day".to_string();
            }
            if self.end_date.is_empty() || self.end_date == self.start_date {
                return format!("{} · All day", self.start_date);
            }
            return format!("{} to {} · All day", self.start_date, self.end_date);
        }
        match (self.start_ms, self.end_ms) {
            (Some(start), Some(end)) => {
                if same_day(start, end) {
                    format!("{}, {} to {}", date_text(start), time_text(start), time_text(end))
                } else {
                    format!(
                        "{} to {}",
                        date_time_text(start),
                        date_time_text(end)
                    )
                }
            }
            (Some(start), None) => date_time_text(start),
            _ => String::new(),
        }
    }

    pub fn join_text(&self) -> String {
        if self.join_name.is_empty() {
            String::new()
        } else {
            format!("Join {}", self.join_name)
        }
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn parts(ms: i64) -> (i64, i64, u32, u32) {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (y, rem / 3600, m, d)
}

pub fn date_text(ms: i64) -> String {
    let (y, _, m, d) = parts(ms);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn time_text(ms: i64) -> String {
    let (_, h, _, _) = parts(ms);
    let m = (ms.div_euclid(1000).rem_euclid(3600)) / 60;
    format!("{h:02}:{m:02}")
}

pub fn date_time_text(ms: i64) -> String {
    format!("{} {}", date_text(ms), time_text(ms))
}

fn same_day(a: i64, b: i64) -> bool {
    a.div_euclid(86_400_000) == b.div_euclid(86_400_000)
}

fn partstat(status: &str) -> &'static str {
    let lower = status.to_ascii_lowercase();
    if lower.contains("accepted") {
        "yes"
    } else if lower.contains("tentative") {
        "maybe"
    } else if lower.contains("declined") {
        "no"
    } else {
        ""
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Build a card from the engine's invitation for one message.
pub fn card_from_invitation(
    message_id: MessageId,
    account: AccountId,
    own: &str,
    invitation: &Invitation,
    outbox: &[OutboxItem],
) -> InvitationCard {
    let outcome = format!("{:?}", invitation.outcome);
    let kind = match invitation.outcome {
        InvitationOutcome::NotVouched => "notVouched",
        InvitationOutcome::NotInvited => "notInvited",
        InvitationOutcome::Unusable => "unusable",
        _ if invitation.event.is_none() => "unusable",
        _ => "event",
    };
    let event = invitation.event.as_ref().and_then(|object| {
        object
            .master
            .as_ref()
            .or_else(|| object.overrides.first())
    });
    let mut card = InvitationCard {
        message_id: message_id.0.to_string(),
        account_id: account.0,
        copy_id: invitation.id.unwrap_or(-1),
        kind: kind.to_string(),
        method: format!("{:?}", invitation.method).to_ascii_lowercase(),
        outcome: match outcome.as_str() {
            "Cancelled" => "cancelled",
            "Older" => "older",
            "Answer" => "answer",
            _ => "taken",
        }
        .to_string(),
        verified: invitation.verified,
        sent_by: invitation.sent_by.clone().unwrap_or_default(),
        organizer_changed: invitation.organizer_changed,
        ..Default::default()
    };
    let organizer_email = event
        .and_then(|e| e.organizer.as_ref())
        .map(|p| p.email.trim().to_ascii_lowercase());
    if let Some(organizer) = event.and_then(|e| e.organizer.as_ref()) {
        card.organizer_name = organizer.name.trim().to_owned();
        card.organizer_email = organizer.email.trim().to_owned();
    }
    if let Some(event) = event {
        card.title = event.title.trim().to_owned();
        card.location = event.location.trim().to_owned();
        card.updated = event.sequence > 0;
        match &event.when {
            When::Timed { start, end, .. } => {
                card.start_ms = Some(*start);
                card.end_ms = Some(*end);
            }
            When::AllDay { start, end } => {
                card.all_day = true;
                card.start_date = start.clone();
                card.end_date = end.clone();
            }
        }
        if let Some(rec) = event.recurrence.as_ref() {
            card.rrule = rec.rrule.clone();
        }
        if let Some((url, name)) = meeting_rules::meeting(&event.url, &event.location, &event.notes) {
            card.join_url = url;
            card.join_name = name.to_string();
        }
        let organizer = organizer_email.as_deref().unwrap_or("");
        for attendee in &event.attendees {
            let email = attendee.person.email.trim().to_lowercase();
            if same(&email, own) || same(&email, organizer) {
                continue;
            }
            card.others += 1;
            match partstat(&format!("{:?}", attendee.status)) {
                "yes" => card.tally_yes += 1,
                "maybe" => card.tally_maybe += 1,
                "no" => card.tally_no += 1,
                _ => card.tally_none += 1,
            }
        }
        let own_copy_event = invitation
            .copy
            .as_ref()
            .and_then(|object| object.master.as_ref().or_else(|| object.overrides.first()));
        if let Some(own_event) = own_copy_event {
            if let Some(me) = own_event
                .attendees
                .iter()
                .find(|a| same(&a.person.email, own))
            {
                card.answer = partstat(&format!("{:?}", me.status)).to_string();
            }
        }
    }
    let (delivery, reason) = match &invitation.replies {
        None => (String::new(), String::new()),
        Some(ids) => {
            let mine: Vec<&OutboxItem> = outbox.iter().filter(|item| ids.contains(&item.id)).collect();
            match mine.iter().find_map(|item| match &item.state {
                OutboxState::Failed(reason) => Some(reason.clone()),
                _ => None,
            }) {
                Some(reason) => ("failed".to_string(), reason),
                None if mine.iter().any(|item| item.state == OutboxState::Sending) => {
                    ("sending".to_string(), String::new())
                }
                None if !mine.is_empty() => ("queued".to_string(), String::new()),
                None => ("sent".to_string(), String::new()),
            }
        }
    };
    card.delivery = delivery;
    card.reason = reason;
    card.answers = invitation
        .answers
        .iter()
        .map(|(email, stat)| InvitationAnswer {
            name: event
                .and_then(|e| {
                    e.attendees
                        .iter()
                        .find(|a| same(&a.person.email, email))
                        .map(|a| a.person.name.trim().to_owned())
                })
                .unwrap_or_default(),
            email: email.clone(),
            answer: partstat(&format!("{:?}", stat)).to_string(),
        })
        .collect();
    card
}

// ---------------------------------------------------------------------------------------------
// Store and answer action
// ---------------------------------------------------------------------------------------------

fn cards() -> &'static Mutex<HashMap<String, InvitationCard>> {
    static CARDS: OnceLock<Mutex<HashMap<String, InvitationCard>>> = OnceLock::new();
    CARDS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn remember(card: InvitationCard) {
    if let Ok(mut map) = cards().lock() {
        if map.len() > 256 {
            map.clear();
        }
        map.insert(card.message_id.clone(), card);
    }
}

pub fn card_for(message_id: &str) -> Option<InvitationCard> {
    cards().lock().ok()?.get(message_id).cloned()
}

pub fn clear() {
    if let Ok(mut map) = cards().lock() {
        map.clear();
    }
}

/// Load the invitation for one message through the running service, if any.
pub fn load_for_message(
    service: &'static mailbox_app_core::service::Service,
    message: MessageId,
    account: AccountId,
    own: &str,
) {
    let result = service.block_on(async move {
        let invitation = service.engine.invitation(message).await?;
        let Some(invitation) = invitation else {
            return Ok(None);
        };
        let outbox = match invitation.replies {
            Some(_) => service.engine.outbox().await?,
            None => Vec::new(),
        };
        Ok::<_, mailbox_core::contract::Error>(Some(card_from_invitation(
            message, account, own, &invitation, &outbox,
        )))
    });
    if let Ok(Some(card)) = result {
        remember(card);
    }
}

fn request_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("rune:{nanos}")
}

/// Answer an invitation card: `yes`, `maybe` or `no`. Updates the stored card and sends the
/// answer through the engine when the service is running.
pub fn respond(state: &mut State, message_id: &str, value: &str) {
    let rsvp = match value {
        "yes" => Rsvp::Yes,
        "maybe" => Rsvp::Maybe,
        "no" => Rsvp::No,
        _ => return,
    };
    let Some(card) = card_for(message_id) else {
        return;
    };
    if !card.can_answer() || card.copy_id < 0 {
        return;
    }
    if let Ok(mut map) = cards().lock() {
        if let Some(entry) = map.get_mut(message_id) {
            entry.answer = value.to_string();
            entry.delivery = "queued".to_string();
            entry.reason.clear();
        }
    }
    if let Some(service) = mailbox_app_core::service::started() {
        let account = AccountId(card.account_id);
        let id = card.copy_id;
        let request = request_id();
        let message_key = message_id.to_owned();
        service.spawn(async move {
            let result = service
                .engine
                .answer_invitation(account, id, rsvp, request)
                .await;
            if let Ok(mut map) = cards().lock() {
                if let Some(entry) = map.get_mut(&message_key) {
                    match result {
                        Ok(()) => {
                            entry.delivery = "sent".to_string();
                            entry.reason.clear();
                        }
                        Err(e) => {
                            entry.delivery = "failed".to_string();
                            entry.reason = mailbox_app_core::calendar_week::user_text(&e);
                        }
                    }
                }
            }
        });
    } else {
        // Demo mode: keep the answer locally.
        if let Ok(mut map) = cards().lock() {
            if let Some(entry) = map.get_mut(message_id) {
                entry.delivery = "sent".to_string();
            }
        }
        state.pending_clipboard = None;
    }
}

/// Render the invitation card for a message, when it has one.
pub fn render(s: &State, p: &Palette, message_id: &str) -> Option<El> {
    let card = card_for(message_id)?;
    if !card.is_event() && card.kind.is_empty() {
        return None;
    }
    let scale = s.text_scale;
    let mut body = col()
        .key(format!("invitation-{message_id}"))
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S2)
        .role(a11y::GROUP)
        .label(format!("Invitation: {}", card.title));
    let status = card.status_text();
    if !status.is_empty() {
        body = body.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(icons::icon(
                    if card.delivery == "failed" || card.kind != "event" {
                        "alert"
                    } else if card.kind == "event" {
                        "calendar"
                    } else {
                        "info"
                    },
                    16.0,
                    if card.delivery == "failed" || card.kind != "event" {
                        p.warning()
                    } else {
                        p.fg_muted()
                    },
                ))
                .child(
                    text(status)
                        .font(typography::style("text-caption", scale))
                        .color(if card.delivery == "failed" {
                            p.danger()
                        } else {
                            p.fg_muted()
                        })
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    if card.is_event() {
        let mut head = row()
            .w_full()
            .gap(metrics::space::S3)
            .items_start();
        if let Some(start) = card.start_ms {
            let (year, hour, month, day) = parts(start);
            let _ = year;
            let _ = hour;
            head = head.child(
                col()
                    .w(44.0)
                    .padding(metrics::space::S2)
                    .radius(metrics::radius::MD)
                    .fill(p.surface_raised())
                    .border(1.0, p.line())
                    .items_center()
                    .child(
                        text(format!("{month:02}"))
                            .font(typography::style("text-micro", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(
                        text(format!("{day:02}"))
                            .font(typography::style("text-heading", scale))
                            .color(p.fg()),
                    ),
            );
        }
        let mut titles = col().grow(1.0).min_w(0.0).gap(2.0).child(
            text(if card.title.is_empty() {
                "Invitation".to_string()
            } else {
                card.title.clone()
            })
            .font(typography::style_weight("text-subtitle", 600.0, scale))
            .color(p.fg())
            .wrap(),
        );
        let when = card.when_text();
        if !when.is_empty() {
            titles = titles.child(
                text(when)
                    .font(typography::style("text-row", scale))
                    .color(p.fg_muted())
                    .wrap(),
            );
        }
        let mut facts = col().gap(metrics::space::S1);
        if !card.location.is_empty() {
            facts = facts.child(
                row()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(icons::icon("map-pin", 14.0, p.fg_subtle()))
                    .child(
                        text(card.location.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted())
                            .wrap()
                            .grow(1.0),
                    ),
            );
        }
        if !card.join_url.is_empty() {
            let url = card.join_url.clone();
            facts = facts.child(
                row()
                    .key(format!("invitation-join-{message_id}"))
                    .gap(metrics::space::S2)
                    .center_y()
                    .role(a11y::BUTTON)
                    .label(format!("Join {}", card.join_name))
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.surface_hover())
                    .on_press(move |state: &mut State| {
                        crate::mail::links::activate_link(state, &url);
                    })
                    .child(icons::icon("video", 14.0, p.accent_solid()))
                    .child(
                        text(card.join_text())
                            .font(typography::style("text-label", scale))
                            .color(p.accent_solid()),
                    ),
            );
        }
        let mut who = String::new();
        if !card.organizer_name.is_empty() {
            who = card.organizer_name.clone();
        } else if !card.organizer_email.is_empty() {
            who = card.organizer_email.clone();
        }
        if card.others > 0 {
            who.push_str(&format!(" · {} guests", card.others + 1));
        }
        if !who.is_empty() {
            facts = facts.child(
                row()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(icons::icon("people", 14.0, p.fg_subtle()))
                    .child(
                        text(who)
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted()),
                    ),
            );
        }
        if !card.sent_by.is_empty() {
            facts = facts.child(
                text(format!("Sent by {} for the organizer", card.sent_by))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        }
        if card.tally_yes + card.tally_maybe + card.tally_no + card.tally_none > 0 {
            facts = facts.child(
                text(format!(
                    "{} yes · {} maybe · {} no",
                    card.tally_yes, card.tally_maybe, card.tally_no
                ))
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
            );
        }
        if !card.updated {
            // Keep the facts column stable; the updated marker only shows when relevant below.
        } else {
            facts = facts.child(
                text("The organizer updated this event.".to_string())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            );
        }
        if !card.answers.is_empty() {
            for answer in &card.answers {
                let name = if answer.name.is_empty() {
                    answer.email.clone()
                } else {
                    format!("{} ({})", answer.name, answer.email)
                };
                facts = facts.child(
                    text(format!("{}: {}", name, if answer.answer.is_empty() { "no answer" } else { answer.answer.as_str() }))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                );
            }
        }
        titles = titles.child(facts);
        head = head.child(titles);
        body = body.child(head);
        if card.can_answer() {
            let mut buttons = row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text("Going?".to_string())
                        .font(typography::style("text-label", scale))
                        .color(p.fg_muted()),
                )
                .child(rune::spacer());
            for (id, label) in [("yes", "Yes"), ("maybe", "Maybe"), ("no", "No")] {
                let active = card.answer == id;
                let msg = message_id.to_owned();
                let action = id;
                buttons = buttons.child(
                    primitives::button(
                        p,
                        label,
                        if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        ButtonSize::Sm,
                        move |state: &mut State| respond(state, &msg, action),
                    )
                    .key(format!("invitation-answer-{id}-{message_id}")),
                );
            }
            body = body.child(primitives::separator(p)).child(buttons);
        }
        if !card.answer_label().is_empty() && !card.can_answer() {
            body = body.child(
                text(format!("Your answer: {}", card.answer_label()))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            );
        }
    } else {
        body = body.child(
            text(
                if card.title.is_empty() {
                    "Calendar invitation".to_string()
                } else {
                    card.title.clone()
                },
            )
            .font(typography::style("text-label", scale))
            .color(p.fg())
            .wrap(),
        );
    }
    body = body.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .child(primitives::badge(
                p,
                if card.verified { "Verified organizer" } else { "Unverified sender" },
                if card.verified {
                    BadgeTone::Success
                } else {
                    BadgeTone::Warning
                },
                scale,
            )),
    );
    Some(primitives::card(p).w_full().padding(0.0).child(body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_sync::InvitationOutcome;

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        let ms = 1_700_000_000_000;
        let (y, _, m, d) = parts(ms);
        assert_eq!((y, m, d), (2023, 11, 14));
        assert_eq!(date_text(ms), "2023-11-14");
    }

    #[test]
    fn card_status_and_availability() {
        let card = InvitationCard {
            kind: "event".into(),
            method: "request".into(),
            copy_id: 5,
            delivery: "failed".into(),
            reason: "The server refused it.".into(),
            ..Default::default()
        };
        assert!(card.can_answer());
        assert!(card.status_text().contains("could not send"));
        let cancelled = InvitationCard {
            method: "cancel".into(),
            outcome: "cancelled".into(),
            ..card.clone()
        };
        assert!(!cancelled.can_answer());
        assert!(cancelled.status_text().contains("cancelled"));
        let unverified = InvitationCard {
            kind: "notVouched".into(),
            ..Default::default()
        };
        assert!(!unverified.can_answer());
        assert!(unverified.status_text().contains("verify"));
    }

    #[test]
    fn all_day_and_timed_when_text() {
        let all_day = InvitationCard {
            all_day: true,
            start_date: "2026-12-30".into(),
            end_date: "2026-12-31".into(),
            ..Default::default()
        };
        assert_eq!(all_day.when_text(), "2026-12-30 to 2026-12-31 · All day");
        let timed = InvitationCard {
            start_ms: Some(1_700_000_000_000),
            end_ms: Some(1_700_003_600_000),
            ..Default::default()
        };
        assert!(timed.when_text().contains("2023-11-14"));
    }

    #[test]
    fn outcome_strings_are_mapped_stably() {
        assert_eq!(format!("{:?}", InvitationOutcome::NotVouched), "NotVouched");
    }
}
