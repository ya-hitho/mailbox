//! Faithful detail of one Outbox message in the reader.
//!
//! `ServiceAdapter::outbox_detail` reads `Engine::outbox` / `Engine::outbox_preview` and stores a
//! plain [`OutboxDetail`] here. The reader uses it instead of the generic `Message` card so
//! recipients, schedule, failure reason, attachments and the message body are all real.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use rune::{col, el, row, text, El};
use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, metrics, typography, Palette};

use crate::state::State;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutboxDetail {
    pub id: i64,
    pub thread_id: String,
    pub account_id: i64,
    pub account_name: String,
    pub account_address: String,
    pub account_tone: u8,
    pub message_id: String,
    pub from: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub send_at: i64,
    pub send_at_ms: i64,
    pub state: String,
    pub reason: String,
    pub failure_kind: String,
    pub scheduled: bool,
    pub cancel_on_reply: bool,
    pub undo_window: bool,
    pub held_ms: Option<i64>,
    pub body_text: String,
    pub body_html: Option<String>,
    pub attachments: Vec<OutboxAttachment>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutboxAttachment {
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    pub kind: String,
}

impl OutboxDetail {
    pub fn status_label(&self) -> &'static str {
        match self.state.as_str() {
            "sending" => "Sending",
            "failed" => "Not sent",
            _ if self.scheduled => "Scheduled",
            _ => "Queued",
        }
    }

    pub fn status_tone(&self) -> BadgeTone {
        match self.state.as_str() {
            "failed" => BadgeTone::Danger,
            "sending" => BadgeTone::Accent,
            _ if self.scheduled => BadgeTone::Warning,
            _ => BadgeTone::Outline,
        }
    }

    pub fn failure_message(&self) -> String {
        if self.state != "failed" {
            return String::new();
        }
        let reason = self.reason.trim().trim_end_matches('.');
        if reason.is_empty() {
            "Mailbox could not send this message. Edit the draft or try again.".to_string()
        } else {
            format!("Could not send: {reason}. Edit the draft or try again.")
        }
    }

    pub fn sent_time_text(&self) -> String {
        let ms = if self.send_at_ms > 0 {
            self.send_at_ms
        } else {
            self.send_at * 1000
        };
        crate::mail::invitation::date_time_text(ms)
    }

    pub fn recipients_line(&self) -> String {
        if self.to.is_empty() {
            "(no recipients)".to_string()
        } else {
            self.to.join(", ")
        }
    }
}

fn store() -> &'static Mutex<HashMap<String, OutboxDetail>> {
    static MAP: OnceLock<Mutex<HashMap<String, OutboxDetail>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn remember(detail: OutboxDetail) {
    if let Ok(mut map) = store().lock() {
        if map.len() > 128 {
            map.clear();
        }
        map.insert(detail.thread_id.clone(), detail);
    }
}

pub fn detail(thread_id: &str) -> Option<OutboxDetail> {
    store().lock().ok()?.get(thread_id).cloned()
}

pub fn clear() {
    if let Ok(mut map) = store().lock() {
        map.clear();
    }
}

/// The reader page for an Outbox row, or `None` when no detail was loaded.
pub fn reader_page(s: &State, p: &Palette, thread_id: &str) -> Option<El> {
    let detail = detail(thread_id)?;
    let scale = s.text_scale;
    let mut page = col()
        .key("outbox-reader")
        .w_full()
        .max_w(metrics::size::READER_COLUMN_MAX)
        .self_center()
        .px(metrics::space::S8)
        .py(metrics::space::S4)
        .gap(metrics::space::S3);
    let meta = row()
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(primitives::account_dot(
            p,
            detail.account_tone as usize,
            8.0,
        ))
        .child(
            text(detail.account_name.clone())
                .font(typography::style("text-label-sm", scale))
                .color(p.fg()),
        )
        .child(
            text(detail.account_address.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        )
        .child(rune::spacer())
        .child(primitives::badge(
            p,
            detail.status_label(),
            detail.status_tone(),
            scale,
        ));
    page = page
        .child(
            text(if detail.subject.trim().is_empty() {
                "(No subject)".to_string()
            } else {
                detail.subject.clone()
            })
            .font(typography::style("text-title", scale))
            .color(p.fg())
            .wrap(),
        )
        .child(meta);

    if detail.scheduled {
        let mut message = format!(
            "Mailbox sends this message {} when it is open. If Mailbox is closed then, it sends the message the next time it opens.",
            detail.sent_time_text()
        );
        if detail.cancel_on_reply {
            message.push_str("\nMailbox cancels it if someone replies first.");
        }
        page = page.child(banner(p, scale, "clock", p.warning(), &message));
    }
    if detail.state == "failed" {
        page = page.child(banner(
            p,
            scale,
            "alert",
            p.danger(),
            &detail.failure_message(),
        ));
    }
    if let Some(held) = detail.held_ms.filter(|_| detail.undo_window) {
        let secs = (held / 1000).max(0);
        page = page.child(banner(
            p,
            scale,
            "clock",
            p.fg_muted(),
            &format!("Mailbox sends this message in {secs} seconds. Press Undo to keep it a draft."),
        ));
    }

    let mut fields = col()
        .key("outbox-fields")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S1)
        .radius(metrics::radius::MD)
        .fill(p.surface())
        .border(1.0, p.line());
    for (label, value) in [
        ("From", detail.from.clone()),
        ("To", detail.recipients_line()),
        ("Cc", detail.cc.join(", ")),
        ("Bcc", detail.bcc.join(", ")),
        ("Send at", detail.sent_time_text()),
    ] {
        if value.trim().is_empty() {
            continue;
        }
        fields = fields.child(
            row()
                .w_full()
                .gap(metrics::space::S3)
                .items_start()
                .child(
                    text(label.to_string())
                        .w(64.0)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                )
                .child(
                    text(value)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg())
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    page = page.child(fields);

    let body_id = format!("outbox-body-{}", detail.id);
    let body_el = if let Some(html) = detail.body_html.as_deref().filter(|h| !h.trim().is_empty()) {
        crate::mail::html::render_html(p, &body_id, html, scale, false, 0)
    } else if detail.body_text.trim().is_empty() {
        text("(No text in this message.)".to_string())
            .font(typography::style("text-body", scale))
            .color(p.fg_subtle())
    } else {
        crate::mail::html::render_html(
            p,
            &body_id,
            &mailbox_app_core::plain::html(&detail.body_text),
            scale,
            false,
            0,
        )
    };
    page = page.child(
        primitives::card(p)
            .key("outbox-message")
            .w_full()
            .padding(metrics::space::S4)
            .gap(metrics::space::S2)
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        text(if detail.from.trim().is_empty() {
                            "You".to_string()
                        } else {
                            detail.from.clone()
                        })
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                    )
                    .child(
                        text(format!("to {}", detail.recipients_line()))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(detail.sent_time_text())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            )
            .child(body_el),
    );

    if !detail.attachments.is_empty() {
        let mut attachments = col()
            .key("outbox-attachments")
            .w_full()
            .gap(metrics::space::S2)
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(icons::icon("paperclip", 14.0, p.fg_muted()))
                    .child(
                        text(format!("{} attachments", detail.attachments.len()))
                            .font(typography::style("text-label", scale))
                            .color(p.fg_muted()),
                    ),
            );
        for (index, file) in detail.attachments.iter().enumerate() {
            attachments = attachments.child(
                row()
                    .key(format!("outbox-attachment-{index}"))
                    .w_full()
                    .h(32.0)
                    .px(metrics::space::S3)
                    .gap(metrics::space::S2)
                    .center_y()
                    .radius(metrics::radius::MD)
                    .fill(p.surface_card())
                    .border(1.0, p.line())
                    .child(icons::icon("file", 14.0, p.fg_muted()))
                    .child(
                        text(file.name.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg())
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{} · {} bytes", file.kind, file.size))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            );
        }
        page = page.child(attachments);
    }

    let mut actions = row()
        .key("outbox-actions")
        .w_full()
        .gap(metrics::space::S2)
        .center_y();
    if detail.state != "sending" {
        actions = actions
            .child(primitives::button(
                p,
                "Send now",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |state: &mut State| state.outbox_current("send-now"),
            ))
            .child(primitives::button(
                p,
                "Remove from Outbox",
                ButtonVariant::Danger,
                ButtonSize::Sm,
                |state: &mut State| state.outbox_current("delete"),
            ));
    }
    if detail.state == "failed" {
        let mut with_retry = row()
            .key("outbox-retry")
            .gap(metrics::space::S2)
            .child(primitives::button_with_icon(
                p,
                "refresh",
                "Try again",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                |state: &mut State| state.outbox_current("retry"),
            ));
        actions = with_retry.child(actions);
    }
    page = page.child(actions);
    Some(page)
}

fn banner(p: &Palette, scale: f32, icon: &str, color: rune::Color, message: &str) -> El {
    row()
        .w_full()
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .items_start()
        .radius(metrics::radius::MD)
        .fill(p.surface_raised())
        .border(1.0, p.line())
        .child(icons::icon(icon, 15.0, color))
        .child(
            text(message.to_string())
                .font(typography::style("text-caption", scale))
                .color(p.fg())
                .wrap()
                .grow(1.0),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_and_failure_copy() {
        let mut d = OutboxDetail {
            state: "failed".into(),
            reason: "The recipient was refused.".into(),
            to: vec!["a@example.com".into()],
            ..Default::default()
        };
        assert_eq!(d.status_label(), "Not sent");
        assert!(d.failure_message().contains("recipient was refused"));
        assert_eq!(d.recipients_line(), "a@example.com");
        d.state = "queued".into();
        d.scheduled = true;
        assert_eq!(d.status_label(), "Scheduled");
        assert!(d.failure_message().is_empty());
    }

    #[test]
    fn store_round_trips() {
        clear();
        remember(OutboxDetail {
            id: 1,
            thread_id: "outbox-1".into(),
            ..Default::default()
        });
        assert_eq!(detail("outbox-1").map(|d| d.id), Some(1));
        assert!(detail("outbox-2").is_none());
        clear();
    }
}
