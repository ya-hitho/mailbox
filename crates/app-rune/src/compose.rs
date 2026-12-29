//! Compose sheet for the Rune app (Phase 4 slice).
//!
//! Self-contained state and view over `rune::TextEdit`. The integrator wires this module:
//! 1. Add `mod compose;` in `crates/app-rune/src/main.rs`.
//! 2. Add `pub compose: compose::ComposeState` to `State` in `state.rs` and initialise with
//!    `compose::ComposeState::new()`.
//! 3. Implement `compose::ComposeHost for State` returning `&self.compose` and `&mut self.compose`.
//! 4. In `shell.rs`'s compose overlay branch, call `compose::view(state, ctx)` with
//!    `ComposeContext::new(&state.palette, state.text_scale, name, address, tone)`.
//! 5. Add a key action (for example `compose.new`) that calls `state.compose_mut().start_new()`
//!    and opens `DialogKind::Compose`.
//!
//! The module reuses `mailbox_app_core::compose` recipient, subject and send-check rules. It holds
//! no network or file code; attachments and drafts are deterministic local placeholders.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use mailbox_app_core::compose::checks::{self, Check};
use mailbox_app_core::compose::contacts::{Contacts, Person};
use mailbox_app_core::compose::outgoing;
use mailbox_app_core::compose::rich::Rich;
use mailbox_app_core::compose::sender as compose_sender;
use mailbox_app_core::compose::snippets as snippet_rules;
use mailbox_app_core::compose::{
    self as app_compose, forward_subject, list_address, reply_recipients, reply_subject, Field,
    InlineFile, Kind, Recipient, Request, SignatureUse,
};
use mailbox_core::contract::model::{
    AccountId, Address, AttachmentInfo, DraftAttachment, Flags, MessageBody, MessageId, MessageMeta,
};
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, typography, Palette};
use rune::edit::{Block, HtmlImage, HtmlPill, Mark};
use rune::{col, el, row, spacer, text, Color, El, Key, KeyEvent, TextEdit, Tx};

use crate::adapter::{DraftInput, Message, SendRequest};

mod attachments;
pub use attachments::{Attachment, AttachmentState, InlineImage, MAX_ATTACHMENTS};

/// How long the send stays undoable before the sending state starts.
pub const UNDO_WINDOW_MS: u64 = 5_000;
/// Legacy signature placeholder kept for old drafts and callers.
pub const SIGNATURE_PLACEHOLDER: &str = "-- \nSignature";

/// One sender an account can send from: its address and its aliases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeSender {
    pub account: i64,
    pub name: String,
    pub address: String,
    pub tone: usize,
}

/// A preset for Send later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendLaterPreset {
    InOneHour,
    ThisEvening,
    TomorrowMorning,
}

impl SendLaterPreset {
    pub const ALL: [Self; 3] = [Self::InOneHour, Self::ThisEvening, Self::TomorrowMorning];

    pub fn label(self) -> &'static str {
        match self {
            Self::InOneHour => "In 1 hour",
            Self::ThisEvening => "This evening",
            Self::TomorrowMorning => "Tomorrow 8:00",
        }
    }

    /// The scheduled Unix time for this preset, relative to `now` in Unix seconds.
    pub fn at(self, now: i64) -> i64 {
        const DAY: i64 = 86_400;
        match self {
            Self::InOneHour => now + 3_600,
            Self::ThisEvening => {
                let day = now.div_euclid(DAY);
                let six = day * DAY + 18 * 3_600;
                if six > now { six } else { six + DAY }
            }
            Self::TomorrowMorning => (now.div_euclid(DAY) + 1) * DAY + 8 * 3_600,
        }
    }
}

/// The small prompt overlays a composer can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposePrompt {
    Link,
    Snippets,
}

/// A snippet the picker offers. Its text keeps `{name}` placeholders for the send checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetChoice {
    pub id: String,
    pub label: String,
    pub subject: String,
    pub text: String,
}

/// The built-in snippets shown when Settings has none loaded.
pub fn builtin_snippets() -> Vec<SnippetChoice> {
    vec![
        SnippetChoice {
            id: "follow_up".into(),
            label: "Follow up".into(),
            subject: String::new(),
            text: "Hi {first_name},\n\n".into(),
        },
        SnippetChoice {
            id: "meeting".into(),
            label: "Meeting time".into(),
            subject: String::new(),
            text: "Hi {first_name},\n\nWhen can we meet?".into(),
        },
        SnippetChoice {
            id: "sign_off".into(),
            label: "Sign off".into(),
            subject: String::new(),
            text: "\n\nThanks,\n{my_name}".into(),
        },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { New, Reply, ReplyAll, ReplyList, Forward }
impl Mode {
    pub fn kind(self) -> Kind {
        match self {
            Self::New => Kind::New,
            Self::Reply => Kind::Reply,
            Self::ReplyAll => Kind::ReplyAll,
            Self::ReplyList => Kind::ReplyList,
            Self::Forward => Kind::Forward,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Reply => "reply",
            Self::ReplyAll => "replyAll",
            Self::ReplyList => "replyList",
            Self::Forward => "forward",
        }
    }
    pub fn from_name(name: &str) -> Self {
        match name {
            "reply" => Self::Reply,
            "replyAll" => Self::ReplyAll,
            "replyList" => Self::ReplyList,
            "forward" => Self::Forward,
            _ => Self::New,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::New => "New message",
            Self::Reply => "Reply",
            Self::ReplyAll => "Reply all",
            Self::ReplyList => "Reply to list",
            Self::Forward => "Forward",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::New => "pencil",
            Self::Reply | Self::ReplyAll | Self::ReplyList => "reply",
            Self::Forward => "forward",
        }
    }
}

/// The original message a reply or forward answers, with its headers and body.
#[derive(Clone, Debug)]
pub struct ComposeOriginal {
    pub account: i64,
    pub thread_id: Option<i64>,
    pub meta: MessageMeta,
    pub body: MessageBody,
}

impl ComposeOriginal {
    /// Builds the original from a thread message. `account` is the Account id the message
    /// belongs to; `subject` is the thread's subject.
    pub fn from_message(
        account: i64,
        thread_id: Option<i64>,
        subject: &str,
        message: &Message,
    ) -> Self {
        let id = message.id.parse::<i64>().unwrap_or(-1);
        let from_name = (message.from.trim() != message.email.trim()
            && !message.from.trim().is_empty())
        .then(|| message.from.clone());
        let attachments = message
            .attachments
            .iter()
            .map(|file| AttachmentInfo {
                name: file.name.clone(),
                mime_type: file.mime.clone(),
                size: file.size_bytes,
                part: file.part.clone(),
                inline: false,
            })
            .collect();
        let meta = MessageMeta {
            id: MessageId(id),
            account: AccountId(account),
            remote_id: message.id.clone(),
            message_id: message.message_id.clone(),
            in_reply_to: message.in_reply_to.clone(),
            references: message.references.clone(),
            provider_thread: None,
            subject: subject.to_string(),
            from: Address {
                name: from_name,
                email: message.email.clone(),
            },
            reply_to: message.reply_to.clone(),
            to: message.to.clone(),
            cc: message.cc.clone(),
            bcc: message.bcc.clone(),
            date: message.date,
            snippet: String::new(),
            flags: Flags::default(),
            folders: Vec::new(),
            attachments,
            automated: false,
            list_post: message.list_post.clone(),
            size: 0,
        };
        let body = MessageBody {
            text: Some(message.body.clone()),
            html: message.html.clone(),
            missing: false,
        };
        Self {
            account,
            thread_id,
            meta,
            body,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DraftSnapshot {
    pub to: String, pub cc: String, pub bcc: String,
    pub subject: String, pub body: String, pub attachments: Vec<Attachment>,
    pub html: Option<String>,
    pub plain_text: bool,
    pub from_address: Option<String>,
    pub signature_visible: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendPhase { Editing, Checking, Undoable, Sending, Sent, Failed(String) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendAction { Rejected, NeedsConfirmation, UndoStarted, Ignored }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftStatus { None, Saving, Saved, Error }

pub struct ComposeState {
    pub open: bool, pub mode: Mode, pub account: i64,
    pub to: TextEdit, pub cc: TextEdit, pub bcc: TextEdit,
    pub subject: TextEdit, pub body: TextEdit, pub plain_text: bool,
    /// Native spell check on the message body.
    pub spellcheck: bool,
    pub show_cc: bool, pub show_bcc: bool,
    pub attachments: Vec<Attachment>, pub original_message: i64, pub in_bcc: bool,
    pub internal_domains: Vec<String>, pub phase: SendPhase, pub undo_left_ms: u64,
    pub pending_checks: Vec<String>, pub error: Option<String>, pub notice: Option<String>,
    pub draft_id: Option<String>, pub draft_status: DraftStatus,
    pub sent_snapshot: Option<DraftSnapshot>,
    pub send_later_at: Option<i64>,
    pub send_and_archive: bool,
    pub send_menu_open: bool,
    pub send_later_open: bool,
    pub prompt: Option<ComposePrompt>,
    pub link_input: TextEdit,
    pub signature_visible: bool,
    pub sender_index: usize,
    pub from_address: Option<String>,
    /// The display name of the chosen sender, for snippet variables.
    pub sender_name: String,
    /// The resolved signature the composer shows and sends.
    pub signature: Option<SignatureUse>,
    /// Plain text preview of the resolved signature.
    pub signature_text: String,
    /// Resolve the account's signature at save/send when none is set here.
    pub signature_auto: bool,
    pub original: Option<ComposeOriginal>,
    pub quote_in_text: bool,
    pub inline_images: Vec<InlineImage>,
    pub own_addresses: Vec<String>,
    pub send_limit_bytes: u64,
    pub gmail_account: bool,
    pub thread_id: Option<i64>,
    pub undo_window_ms: u64,
    pub draft_revision: i64,
    pub draft_updated: i64,
    pub snippets: Vec<SnippetChoice>,
}
impl Default for ComposeState { fn default() -> Self { Self::new() } }
impl ComposeState {
    pub fn new() -> Self {
        Self {
            open: false, mode: Mode::New, account: 1,
            to: TextEdit::new(""), cc: TextEdit::new(""), bcc: TextEdit::new(""),
            subject: TextEdit::new(""), body: TextEdit::new("").rich(),
            plain_text: false, spellcheck: true, show_cc: false, show_bcc: false,
            attachments: Vec::new(), original_message: -1, in_bcc: false,
            internal_domains: Vec::new(), phase: SendPhase::Editing, undo_left_ms: 0,
            pending_checks: Vec::new(), error: None, notice: None, draft_id: None,
            draft_status: DraftStatus::None, sent_snapshot: None,
            send_later_at: None, send_and_archive: false, send_menu_open: false,
            send_later_open: false, prompt: None, link_input: TextEdit::new(""),
            signature_visible: true, sender_index: 0, from_address: None,
            sender_name: String::new(),
            signature: None, signature_text: String::new(), signature_auto: true,
            original: None, quote_in_text: false, inline_images: Vec::new(),
            own_addresses: Vec::new(),
            send_limit_bytes: u64::from(outgoing::DEFAULT_SEND_LIMIT_MB) * 1_000_000,
            gmail_account: false, thread_id: None, undo_window_ms: UNDO_WINDOW_MS,
            draft_revision: 0, draft_updated: 0, snippets: builtin_snippets(),
        }
    }
    pub fn start_new(&mut self) { self.reset(); self.open = true; self.mode = Mode::New; }

    /// Opens a reply, reply-all or forward with recipients and body from the original.
    pub fn begin(&mut self, mode: Mode, original_subject: &str, recipients: &[Recipient], body: &str) {
        self.reset();
        self.open = true;
        self.mode = mode;
        let subject = match mode {
            Mode::New => String::new(),
            Mode::Forward => forward_subject(original_subject),
            Mode::Reply | Mode::ReplyAll | Mode::ReplyList => reply_subject(original_subject),
        };
        self.subject.replace_text(subject);
        let (mut to, mut cc, mut bcc) = (String::new(), String::new(), String::new());
        for recipient in recipients {
            match recipient.field {
                Field::To => push_recipient(&mut to, recipient),
                Field::Cc => push_recipient(&mut cc, recipient),
                Field::Bcc => push_recipient(&mut bcc, recipient),
            }
        }
        self.to.replace_text(to);
        self.cc.replace_text(cc);
        self.bcc.replace_text(bcc);
        self.body.replace_text(body);
    }

    /// Opens a reply from the full original message, with app-core reply recipients, quote and
    /// threading references.
    pub fn open_reply(&mut self, original: ComposeOriginal, own: &[String]) -> bool {
        self.open_with_mode(Mode::Reply, original, own)
    }

    pub fn open_reply_all(&mut self, original: ComposeOriginal, own: &[String]) -> bool {
        self.open_with_mode(Mode::ReplyAll, original, own)
    }

    pub fn open_reply_list(&mut self, original: ComposeOriginal, own: &[String]) -> bool {
        self.open_with_mode(Mode::ReplyList, original, own)
    }

    pub fn open_forward(&mut self, original: ComposeOriginal, own: &[String]) -> bool {
        self.open_with_mode(Mode::Forward, original, own)
    }

    pub fn open_with_mode(
        &mut self,
        mode: Mode,
        original: ComposeOriginal,
        own: &[String],
    ) -> bool {
        self.reset();
        let mut own_all = self.own_addresses.clone();
        for address in own {
            let trimmed = address.trim();
            if !trimmed.is_empty()
                && !own_all.iter().any(|a| a.eq_ignore_ascii_case(trimmed))
            {
                own_all.push(trimmed.to_string());
            }
        }
        let own_refs: Vec<&str> = own_all.iter().map(String::as_str).collect();
        self.open = true;
        self.mode = mode;
        if original.account > 0 {
            self.account = original.account;
        }
        self.original_message = if original.meta.id.0 >= 0 {
            original.meta.id.0
        } else {
            -1
        };
        self.thread_id = original.thread_id;
        let subject = match mode {
            Mode::New => String::new(),
            Mode::Reply | Mode::ReplyAll | Mode::ReplyList => {
                reply_subject(&original.meta.subject)
            }
            Mode::Forward => forward_subject(&original.meta.subject),
        };
        self.subject.replace_text(subject);
        let (to, cc) = match mode {
            Mode::New => (Vec::new(), Vec::new()),
            Mode::Forward => (Vec::new(), Vec::new()),
            Mode::Reply => reply_recipients(&original.meta, &own_refs, false),
            Mode::ReplyAll => reply_recipients(&original.meta, &own_refs, true),
            Mode::ReplyList => (
                list_address(&original.meta, &own_refs)
                    .into_iter()
                    .collect(),
                Vec::new(),
            ),
        };
        let mut to_text = String::new();
        let mut cc_text = String::new();
        let mut bcc_text = String::new();
        for address in &to {
            push_recipient(&mut to_text, &Recipient::new(address, Field::To));
        }
        for address in &cc {
            push_recipient(&mut cc_text, &Recipient::new(address, Field::Cc));
        }
        self.to.replace_text(to_text);
        self.cc.replace_text(cc_text);
        self.bcc.replace_text(bcc_text);
        self.show_cc = !cc.is_empty();
        self.in_bcc = match mode {
            Mode::ReplyAll => app_compose::in_bcc(&original.meta, &own_refs),
            _ => false,
        };
        self.from_address = preferred_from(&original.meta, &own_all);
        if mode == Mode::Forward {
            for info in original
                .meta
                .attachments
                .iter()
                .filter(|info| !info.inline)
                .take(MAX_ATTACHMENTS)
            {
                self.attachments.push(Attachment::original(
                    &info.name,
                    &info.mime_type,
                    info.size,
                ));
            }
        }
        self.original = Some(original);
        self.signature_auto = true;
        true
    }

    /// The rich quote of the original, when there is one.
    pub fn quote_rich(&self) -> Option<Rich> {
        let original = self.original.as_ref()?;
        if self.mode == Mode::New {
            return None;
        }
        let offset = outgoing::local_offset(original.meta.date);
        app_compose::quote(self.mode.kind(), &original.meta, &original.body, offset)
    }

    /// Puts the quote at the end of the body as the person's text (an unfolded quote).
    pub fn open_quote_in_editor(&mut self) -> bool {
        if self.is_locked() {
            return false;
        }
        let Some(rich) = self.quote_rich() else {
            return false;
        };
        if self.plain_text {
            let quote = rich.text();
            let prefix = if self.body.text.is_empty() || self.body.text.ends_with("\n\n") {
                ""
            } else if self.body.text.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            self.body.insert(&format!("{prefix}{quote}"));
        } else {
            let html = rich.editor_html();
            let combined = if self.body.text.trim().is_empty() {
                html
            } else {
                format!("{}<p><br></p>{}", self.body.to_html(), html)
            };
            self.body = TextEdit::from_html(&combined);
        }
        self.quote_in_text = true;
        self.edited();
        self.notice = Some("Quote added".into());
        true
    }

    pub fn close(&mut self) { self.open = false; }

    /// Clears the draft and transient state; leaves `open` unchanged.
    pub fn reset(&mut self) {
        for edit in [&mut self.to, &mut self.cc, &mut self.bcc, &mut self.subject, &mut self.body] {
            edit.replace_text("");
        }
        self.mode = Mode::New;
        self.plain_text = false;
        self.show_cc = false;
        self.show_bcc = false;
        self.attachments.clear();
        self.original_message = -1;
        self.in_bcc = false;
        self.phase = SendPhase::Editing;
        self.undo_left_ms = 0;
        self.pending_checks.clear();
        self.error = None;
        self.notice = None;
        self.draft_id = None;
        self.draft_status = DraftStatus::None;
        self.sent_snapshot = None;
        self.send_later_at = None;
        self.send_and_archive = false;
        self.send_menu_open = false;
        self.send_later_open = false;
        self.prompt = None;
        self.link_input.replace_text("");
        self.signature_visible = true;
        self.sender_index = 0;
        self.from_address = None;
        self.sender_name.clear();
        self.signature = None;
        self.signature_text.clear();
        self.signature_auto = true;
        self.original = None;
        self.quote_in_text = false;
        self.inline_images.clear();
        self.thread_id = None;
        self.draft_revision = 0;
        self.draft_updated = 0;
    }

    /// Called when the person edits a field: clears stale checks, errors and draft status.
    pub fn edited(&mut self) {
        if self.is_locked() { return; }
        self.error = None;
        self.notice = None;
        self.pending_checks.clear();
        if matches!(self.phase, SendPhase::Checking | SendPhase::Failed(_)) {
            self.phase = SendPhase::Editing;
        }
        self.draft_status = DraftStatus::None;
    }
    pub fn is_locked(&self) -> bool {
        matches!(self.phase, SendPhase::Undoable | SendPhase::Sending | SendPhase::Sent)
    }
    pub fn recipients(&self) -> Vec<Recipient> {
        let mut out = parse_field(&self.to.text, Field::To);
        out.extend(parse_field(&self.cc.text, Field::Cc));
        out.extend(parse_field(&self.bcc.text, Field::Bcc));
        out
    }
    pub fn has_invalid_recipient(&self) -> bool { self.recipients().iter().any(|r| r.invalid) }
    pub fn validate(&self) -> Result<(), String> {
        let recipients = self.recipients();
        if recipients.is_empty() { return Err("Add a recipient to send.".into()); }
        if let Some(bad) = recipients.iter().find(|recipient| recipient.invalid) {
            return Err(format!("“{}” is not a valid address.", bad.name));
        }
        if let Some(error) = self.attachment_error() {
            return Err(error);
        }
        Ok(())
    }

    pub fn request(&self) -> Request {
        let html = if self.plain_text {
            None
        } else {
            let html = self.body.to_html_with_images(|id, label| {
                let content_id = id.strip_prefix("cid:").unwrap_or(id);
                self.inline_images
                    .iter()
                    .find(|image| image.content_id == content_id)
                    .map(|image| {
                        HtmlImage::new(format!("cid:{}", image.content_id)).pill_alt(label)
                    })
            });
            (!html.trim().is_empty()
                && (!self.body.text.trim().is_empty()
                    || !self.inline_images.is_empty()
                    || self.has_formatting()))
            .then_some(html)
        };
        Request {
            kind: self.mode.kind(),
            account: self.account,
            recipients: self.recipients(),
            subject: self.subject.text.clone(),
            text: self.body.text.clone(),
            html,
            plain: self.plain_text,
            message: if self.mode == Mode::New { -1 } else { self.original_message },
            at: self.send_later_at,
            from: self.from_address.clone(),
            signature: self.signature_use(),
            quote_in_text: self.quote_in_text,
            inline_files: self.inline_file_list(),
        }
    }

    /// The sender signature for this message, when shown and resolved.
    pub fn signature_use(&self) -> Option<SignatureUse> {
        self.signature_visible.then(|| self.signature.clone()).flatten()
    }

    /// Whether the account signature should be resolved at save or send time.
    pub fn signature_auto_enabled(&self) -> bool {
        self.signature_visible && self.signature.is_none() && self.signature_auto
    }

    /// Sets the sender's display name and address from an Account record.
    pub fn set_account_sender(
        &mut self,
        account: &mailbox_core::contract::model::Account,
        chosen: Option<&str>,
    ) {
        let address = compose_sender::from(account, chosen);
        self.sender_name = address.name.clone().unwrap_or_default();
        self.from_address = Some(address.email);
    }

    /// Resolves the account's signature for this composition's mode and sender.
    pub fn apply_account_signature(&mut self, account: &mailbox_core::contract::model::Account) -> bool {
        let from = self
            .from_address
            .clone()
            .unwrap_or_else(|| account.address.clone());
        let email = compose_sender::from(account, Some(&from)).email;
        let stored = compose_sender::stored_signature(account, &email).cloned();
        self.set_signature_stored(stored)
    }

    /// Applies the account's send limit, Gmail rule, sender identity and signature.
    pub fn configure_account(&mut self, account: &mailbox_core::contract::model::Account) {
        self.set_account_send_limit(outgoing::send_limit_mb(account), outgoing::is_gmail(account));
        let chosen = self.from_address.clone();
        self.set_account_sender(account, chosen.as_deref());
        self.apply_account_signature(account);
    }

    /// Sets every account address and alias as the person's own (for reply-all and from).
    pub fn configure_own_addresses(&mut self, accounts: &[mailbox_core::contract::model::Account]) {
        self.set_own_addresses(compose_sender::own_addresses(accounts));
    }

    /// Resolves the signature block from a stored signature value (either form).
    pub fn set_signature_stored(&mut self, stored: Option<serde_json::Value>) -> bool {
        self.signature = None;
        self.signature_text.clear();
        let Some(stored) = stored else {
            self.signature_auto = false;
            return false;
        };
        self.signature = outgoing::signature_use_from_stored(&stored, self.mode.kind());
        self.signature_text = if self.signature.is_some() {
            outgoing::signature_text(&stored).unwrap_or_default()
        } else {
            String::new()
        };
        self.signature_auto = false;
        self.signature.is_some()
    }

    /// The inline files the HTML shows by `cid:`.
    pub fn inline_file_list(&self) -> Vec<InlineFile> {
        self.inline_images
            .iter()
            .map(|image| InlineFile {
                content_id: image.content_id.clone(),
            })
            .collect()
    }

    /// All file parts the composition sends: regular attachments, then inline images.
    pub fn outgoing_attachments(&self) -> Vec<DraftAttachment> {
        self.attachments
            .iter()
            .filter(|attachment| attachment.state == AttachmentState::Ready)
            .map(|attachment| DraftAttachment {
                name: attachment.name.clone(),
                mime_type: attachment.mime_type.clone(),
                data: attachment.bytes.clone(),
                content_id: attachment.content_id.clone(),
            })
            .chain(self.inline_images.iter().map(|image| DraftAttachment {
                name: image.name.clone(),
                mime_type: image.mime_type.clone(),
                data: image.bytes.clone(),
                content_id: Some(image.content_id.clone()),
            }))
            .collect()
    }

    fn outgoing_positions(&self) -> Vec<i64> {
        self.attachments
            .iter()
            .filter(|attachment| attachment.state == AttachmentState::Ready)
            .map(|attachment| attachment.draft_pos)
            .chain(self.inline_images.iter().map(|image| image.draft_pos))
            .collect()
    }

    /// The pending switch: asks the account for a signature at send time.
    pub fn set_signature_auto(&mut self, on: bool) {
        self.signature_auto = on;
    }

    pub fn set_own_addresses(&mut self, addresses: Vec<String>) {
        let mut out: Vec<String> = Vec::new();
        for address in addresses {
            let trimmed = address.trim();
            if !trimmed.is_empty() && !out.iter().any(|a| a.eq_ignore_ascii_case(trimmed)) {
                out.push(trimmed.to_string());
            }
        }
        self.own_addresses = out;
    }

    pub fn set_account_send_limit(&mut self, limit_mb: u32, gmail: bool) {
        self.send_limit_bytes = u64::from(limit_mb) * 1_000_000;
        self.gmail_account = gmail;
    }

    pub fn set_send_limit_bytes(&mut self, limit: u64) {
        self.send_limit_bytes = limit;
    }

    pub fn set_gmail_account(&mut self, gmail: bool) {
        self.gmail_account = gmail;
    }

    pub fn set_undo_window_ms(&mut self, ms: u64) {
        self.undo_window_ms = ms;
    }

    pub fn set_undo_window_seconds(&mut self, seconds: u64) {
        self.undo_window_ms = seconds.saturating_mul(1_000);
    }

    /// Loads snippets from Settings. An empty list keeps the picker empty.
    pub fn set_snippets(&mut self, snippets: &[crate::settings::Snippet]) {
        self.snippets = snippets
            .iter()
            .filter(|snippet| !snippet.name.trim().is_empty())
            .map(|snippet| SnippetChoice {
                id: snippet.name.trim().to_string(),
                label: snippet.name.trim().to_string(),
                subject: snippet.subject.trim().to_string(),
                text: snippet.body.clone(),
            })
            .collect();
    }

    pub fn set_snippet_choices(&mut self, snippets: Vec<SnippetChoice>) {
        self.snippets = snippets;
    }

    /// The values a snippet's `{placeholders}` take from the recipients and sender.
    pub fn snippet_values(&self) -> HashMap<String, String> {
        let recipients = self.recipients();
        let to = recipients
            .iter()
            .find(|recipient| recipient.field == Field::To && !recipient.invalid);
        let (name, email) = to
            .map(|recipient| {
                let name = if recipient.name.contains('@') {
                    String::new()
                } else {
                    recipient.name.trim().to_string()
                };
                (name, recipient.email.clone())
            })
            .unwrap_or((String::new(), String::new()));
        let first_name = name.split_whitespace().next().unwrap_or("").to_string();
        let my_name = if self.sender_name.trim().is_empty() {
            self.from_address.clone().unwrap_or_default()
        } else {
            self.sender_name.clone()
        };
        let today = jiff::Zoned::now()
            .strftime("%-d %B %Y")
            .to_string();
        [
            ("first_name".to_string(), first_name),
            ("name".to_string(), name),
            ("email".to_string(), email),
            ("my_name".to_string(), my_name),
            ("date".to_string(), today),
        ]
        .into_iter()
        .collect()
    }

    /// Puts a chosen person into the recipient field as a valid address.
    pub fn accept_suggestion(&mut self, field: Field, person: &Person) {
        if self.is_locked() {
            return;
        }
        let edit = match field {
            Field::To => &mut self.to,
            Field::Cc => &mut self.cc,
            Field::Bcc => &mut self.bcc,
        };
        let text = edit.text.trim_end();
        let prefix = match text.rfind(',') {
            Some(index) => format!("{}, ", text[..index].trim_end_matches(',').trim_end()),
            None => String::new(),
        };
        let formatted = if person.name.trim().is_empty()
            || person.name.trim().eq_ignore_ascii_case(person.email.trim())
        {
            person.email.trim().to_string()
        } else {
            format!("{} <{}>", person.name.trim(), person.email.trim())
        };
        set_edit(edit, &format!("{prefix}{formatted}, "));
        self.edited();
    }

    pub fn recipient_suggestions(
        &self,
        contacts: &Contacts,
        field: Field,
        query: &str,
        limit: usize,
    ) -> Vec<Person> {
        let exclude: Vec<String> = self
            .recipients()
            .into_iter()
            .map(|recipient| recipient.email)
            .collect();
        let _ = field;
        contacts
            .suggest(query, &exclude, limit)
            .into_iter()
            .cloned()
            .collect()
    }

    /// Whether the body currently carries rich marks or non-paragraph blocks.
    pub fn has_formatting(&self) -> bool {
        !self.body.marks().is_empty()
            || self.body.blocks().iter().any(|block| *block != Block::Paragraph)
    }

    /// Sets the domains that count as inside the organisation. Empty turns marking off.
    pub fn set_internal_domains(&mut self, domains: Vec<String>) {
        let mut out = Vec::new();
        for domain in domains {
            let normalized = domain
                .trim()
                .trim_start_matches('@')
                .to_ascii_lowercase();
            if !normalized.is_empty() && !out.contains(&normalized) {
                out.push(normalized);
            }
        }
        self.internal_domains = out;
    }

    /// Valid recipients outside the configured internal domains.
    pub fn external_recipients(&self) -> Vec<Recipient> {
        if self.internal_domains.is_empty() {
            return Vec::new();
        }
        self.recipients()
            .into_iter()
            .filter(|recipient| {
                !recipient.invalid
                    && checks::is_external(&recipient.email, &self.internal_domains)
            })
            .collect()
    }

    /// Removes one parsed recipient from `field` and rewrites that field's text.
    pub fn remove_recipient(&mut self, field: Field, index: usize) -> bool {
        if self.is_locked() {
            return false;
        }
        let edit = match field {
            Field::To => &mut self.to,
            Field::Cc => &mut self.cc,
            Field::Bcc => &mut self.bcc,
        };
        let mut list = Recipient::typed_list(&edit.text);
        if index >= list.len() {
            return false;
        }
        list.remove(index);
        let joined = list
            .iter()
            .map(recipient_text)
            .collect::<Vec<_>>()
            .join(", ");
        edit.replace_text(joined);
        self.edited();
        true
    }

    /// Switches to the next available sender or alias.
    pub fn cycle_sender(&mut self, senders: &[ComposeSender]) -> bool {
        if self.is_locked() || senders.is_empty() {
            return false;
        }
        self.sender_index = (self.sender_index + 1) % senders.len();
        let sender = &senders[self.sender_index];
        self.account = sender.account;
        self.from_address = Some(sender.address.clone());
        self.sender_name = sender.name.clone();
        self.edited();
        true
    }

    /// Sets the chosen sender's display name and address (for snippet variables and From).
    pub fn set_sender_identity(&mut self, name: &str, address: Option<&str>) {
        self.sender_name = name.trim().to_string();
        if let Some(address) = address.map(str::trim).filter(|address| !address.is_empty()) {
            self.from_address = Some(address.to_string());
        }
    }

    pub fn send_and_archive(&self) -> bool {
        self.send_and_archive
    }

    pub fn send_later_at(&self) -> Option<i64> {
        self.send_later_at
    }

    pub fn open_send_menu(&mut self) -> bool {
        if self.is_locked() {
            return false;
        }
        self.close_overlays();
        self.send_menu_open = true;
        true
    }

    pub fn close_send_menu(&mut self) {
        self.send_menu_open = false;
    }

    pub fn close_send_later_picker(&mut self) {
        self.send_later_open = false;
    }

    pub fn toggle_send_and_archive(&mut self) -> bool {
        if self.is_locked() {
            return self.send_and_archive;
        }
        self.send_and_archive = !self.send_and_archive;
        self.close_send_menu();
        self.edited();
        self.send_and_archive
    }

    pub fn open_send_later_picker(&mut self) -> bool {
        if self.is_locked() {
            return false;
        }
        self.close_overlays();
        self.send_later_open = true;
        true
    }

    /// Picks a Send later preset relative to `now` (Unix seconds).
    pub fn pick_send_later(&mut self, preset: SendLaterPreset, now: i64) -> bool {
        if self.is_locked() {
            return false;
        }
        let at = preset.at(now);
        self.send_later_at = Some(at);
        self.close_send_later_picker();
        self.close_send_menu();
        self.edited();
        self.notice = Some(format!("Scheduled: {}", preset.label()));
        true
    }

    pub fn clear_send_later(&mut self) -> bool {
        if self.is_locked() || self.send_later_at.is_none() {
            return false;
        }
        self.send_later_at = None;
        self.edited();
        true
    }

    pub fn close_overlays(&mut self) {
        self.prompt = None;
        self.close_send_menu();
        self.close_send_later_picker();
    }

    pub fn close_prompt(&mut self) {
        self.prompt = None;
    }

    pub fn open_link_prompt(&mut self) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        self.close_overlays();
        self.link_input.replace_text("");
        self.prompt = Some(ComposePrompt::Link);
        true
    }

    pub fn open_snippet_picker(&mut self) -> bool {
        if self.is_locked() {
            return false;
        }
        self.close_overlays();
        self.prompt = Some(ComposePrompt::Snippets);
        true
    }

    pub fn submit_link_prompt(&mut self) -> bool {
        let url = self.link_input.text.trim().to_string();
        self.prompt = None;
        self.apply_link(&url)
    }

    pub fn apply_link(&mut self, url: &str) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        let trimmed = url.trim();
        if trimmed.is_empty() {
            self.body.set_link(None);
        } else {
            self.body.set_link(Some(trimmed));
        }
        self.edited();
        true
    }

    pub fn insert_snippet_placeholder(&mut self, snippet: &str) -> bool {
        if self.is_locked() || snippet.is_empty() {
            return false;
        }
        self.body.insert(snippet);
        self.edited();
        true
    }

    pub fn insert_snippet(&mut self, index: usize) -> bool {
        let Some(choice) = self.snippets.get(index).cloned() else {
            return false;
        };
        let values = self.snippet_values();
        let text = snippet_rules::fill(&choice.text, &values, false);
        if !self.insert_snippet_placeholder(&text) {
            return false;
        }
        if self.subject.text.trim().is_empty() && !choice.subject.is_empty() {
            let subject = snippet_rules::fill(&choice.subject, &values, false);
            self.subject.replace_text(subject.trim());
        }
        self.edited();
        self.prompt = None;
        self.notice = Some(format!("Inserted snippet: {}", choice.label));
        true
    }

    /// Toggles a rich inline mark on the current selection, or arms typing at the caret.
    pub fn toggle_format_mark(&mut self, mark: Mark) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        self.body.toggle_mark(mark);
        self.edited();
        true
    }

    pub fn format_bold(&mut self) -> bool {
        self.toggle_format_mark(Mark::Bold)
    }

    pub fn format_italic(&mut self) -> bool {
        self.toggle_format_mark(Mark::Italic)
    }

    pub fn format_underline(&mut self) -> bool {
        self.toggle_format_mark(Mark::Underline)
    }

    pub fn format_strikethrough(&mut self) -> bool {
        self.toggle_format_mark(Mark::Strike)
    }

    pub fn format_code(&mut self) -> bool {
        self.toggle_format_mark(Mark::Code)
    }

    pub fn toggle_bulleted_list(&mut self) -> bool {
        self.toggle_block_format(Block::Bullet(0))
    }

    pub fn toggle_numbered_list(&mut self) -> bool {
        self.toggle_block_format(Block::Numbered(0))
    }

    pub fn toggle_quote(&mut self) -> bool {
        self.toggle_block_format(Block::Quote)
    }

    fn toggle_block_format(&mut self, block: Block) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        self.body.toggle_block(block);
        self.edited();
        true
    }

    pub fn indent_format(&mut self) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        let changed = self.body.indent_list();
        if changed {
            self.edited();
        }
        changed
    }

    pub fn outdent_format(&mut self) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        let changed = self.body.outdent_list();
        if changed {
            self.edited();
        }
        changed
    }

    pub fn clear_formatting(&mut self) -> bool {
        if self.is_locked() || self.plain_text {
            return false;
        }
        self.clear_body_formatting();
        self.edited();
        true
    }

    fn clear_body_formatting(&mut self) {
        self.body.set_marks(Vec::new());
        let lines = self.body.text.split('\n').count().max(1);
        self.body.set_blocks(vec![Block::Paragraph; lines]);
        self.body.clear_typing_style();
    }

    pub fn has_active_mark(&self, mark: &Mark) -> bool {
        self.body.has_mark(mark)
    }

    pub fn active_block(&self) -> Block {
        self.body.active_block()
    }

    pub fn toggle_signature(&mut self) -> bool {
        if self.is_locked() {
            return false;
        }
        if self.signature_visible {
            self.signature_visible = false;
            self.edited();
            self.notice = Some("Signature removed".into());
        } else {
            self.signature_visible = true;
            if self.signature.is_none() {
                self.signature_auto = true;
            }
            self.edited();
            self.notice = Some("Signature added".into());
        }
        true
    }

    /// Whether the composer shows a signature block (resolved or awaiting the account's).
    pub fn signature_placeholder_present(&self) -> bool {
        self.signature_visible && (self.signature.is_some() || self.body.text.contains(SIGNATURE_PLACEHOLDER))
    }

    /// Why a file stops the send, as a sentence for people.
    pub fn attachment_error(&self) -> Option<String> {
        if let Some(failed) = self
            .attachments
            .iter()
            .find(|attachment| attachment.state == AttachmentState::Failed)
        {
            return Some(
                failed
                    .error
                    .clone()
                    .unwrap_or_else(|| format!("Remove {} to send.", failed.name)),
            );
        }
        let files: Vec<(String, u64)> = self
            .attachments
            .iter()
            .filter(|attachment| attachment.state == AttachmentState::Ready)
            .map(|attachment| (attachment.name.clone(), attachment.size_bytes))
            .chain(
                self.inline_images
                    .iter()
                    .map(|image| (image.name.clone(), image.size_bytes)),
            )
            .collect();
        outgoing::attachment_problem(&files, self.send_limit_bytes, self.gmail_account)
    }

    /// Shared pre-send checks from `mailbox_app_core::compose::checks`.
    pub fn problems(&self) -> Vec<String> {
        let mut out = checks::problems(&Check {
            request: self.request(),
            files: self.attachments.len() + self.inline_images.len(),
            in_bcc: self.in_bcc && self.mode == Mode::ReplyAll,
            internal: self.internal_domains.clone(),
        });
        if let Some(problem) = self.attachment_error() {
            if !out.contains(&problem) {
                out.push(problem);
            }
        }
        out
    }
    pub fn send(&mut self) -> SendAction {
        if !matches!(self.phase, SendPhase::Editing | SendPhase::Failed(_)) {
            return SendAction::Ignored;
        }
        if let Err(message) = self.validate() {
            self.phase = SendPhase::Editing;
            self.error = Some(message);
            self.pending_checks.clear();
            return SendAction::Rejected;
        }
        let problems = self.problems();
        if !problems.is_empty() {
            self.phase = SendPhase::Checking;
            self.pending_checks = problems;
            self.error = None;
            return SendAction::NeedsConfirmation;
        }
        self.begin_undo_window();
        SendAction::UndoStarted
    }
    pub fn confirm_send_anyway(&mut self) -> bool {
        if self.phase != SendPhase::Checking { return false; }
        self.pending_checks.clear();
        self.begin_undo_window();
        true
    }
    pub fn dismiss_checks(&mut self) {
        if self.phase == SendPhase::Checking { self.phase = SendPhase::Editing; self.pending_checks.clear(); }
    }
    fn begin_undo_window(&mut self) {
        self.sent_snapshot = Some(self.draft_snapshot());
        self.phase = SendPhase::Undoable;
        self.undo_left_ms = self.undo_window_ms;
        self.pending_checks.clear();
        self.error = None;
        self.notice = None;
        self.draft_status = DraftStatus::None;
    }
    pub fn undo_send(&mut self) -> bool {
        if self.phase != SendPhase::Undoable { return false; }
        let Some(snapshot) = self.sent_snapshot.take() else { return false; };
        self.restore_snapshot(&snapshot);
        self.phase = SendPhase::Editing;
        self.undo_left_ms = 0;
        self.notice = Some("Send undone".into());
        true
    }
    pub fn undo_seconds(&self) -> u64 { self.undo_left_ms.div_ceil(1_000) }
    pub fn tick(&mut self, elapsed_ms: u64) {
        if self.phase != SendPhase::Undoable { return; }
        self.undo_left_ms = self.undo_left_ms.saturating_sub(elapsed_ms);
        if self.undo_left_ms == 0 { self.phase = SendPhase::Sending; }
    }
    pub fn finish_send(&mut self, result: Result<(), String>) -> bool {
        if self.phase != SendPhase::Sending { return false; }
        match result {
            Ok(()) => {
                self.phase = SendPhase::Sent;
                self.notice = Some("Message sent".into());
                self.sent_snapshot = None;
                self.error = None;
            }
            Err(message) => {
                self.phase = SendPhase::Failed(message.clone());
                self.error = Some(message);
            }
        }
        true
    }
    pub fn retry(&mut self) -> SendAction {
        if !matches!(self.phase, SendPhase::Failed(_)) { return SendAction::Ignored; }
        self.phase = SendPhase::Editing;
        self.error = None;
        self.send()
    }
    pub fn done(&mut self) { self.reset(); self.open = false; }
    /// Discards the draft. Returns the stored draft id that the caller must delete, if any.
    pub fn discard(&mut self) -> Option<String> {
        let key = self.draft_id.take();
        self.reset();
        self.open = false;
        key
    }
    pub fn take_draft_id(&mut self) -> Option<String> {
        self.draft_id.take()
    }
    pub fn reveal_cc(&mut self) {
        self.show_cc = true;
    }
    pub fn reveal_bcc(&mut self) {
        self.show_bcc = true;
    }
    pub fn set_plain_text(&mut self, plain: bool) {
        if self.plain_text == plain || self.is_locked() {
            return;
        }
        if plain {
            let stripped = strip_markdown_markers(&self.body.text);
            let had_formatting = self.has_formatting() || stripped != self.body.text;
            if stripped != self.body.text {
                self.body.replace_text(stripped);
            }
            self.clear_body_formatting();
            self.plain_text = true;
            self.edited();
            if had_formatting {
                self.notice = Some("Formatting removed for plain text".into());
            }
        } else {
            self.plain_text = false;
            self.edited();
        }
    }
    pub fn add_attachment_placeholder(&mut self, name: &str) -> bool {
        let name = name.trim();
        if self.is_locked() || name.is_empty() || self.attachments.len() >= MAX_ATTACHMENTS
            || self.has_attachment(name)
        {
            return false;
        }
        self.attachments.push(Attachment::placeholder(name));
        self.edited();
        true
    }
    pub fn add_next_placeholder(&mut self) -> bool {
        for number in 1..=MAX_ATTACHMENTS {
            let name = if number == 1 { "Attachment.pdf".to_string() }
                else { format!("Attachment {number}.pdf") };
            if !self.has_attachment(&name) { return self.add_attachment_placeholder(&name); }
        }
        false
    }

    /// Reads files from disk and attaches them. Returns one message for each file that was not
    /// attached.
    pub fn attach_paths(&mut self, paths: Vec<PathBuf>) -> Vec<String> {
        let mut errors = Vec::new();
        if self.is_locked() {
            return vec!["The message is already sending.".into()];
        }
        for path in paths {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "attachment".into());
            if self.attachments.len() >= MAX_ATTACHMENTS {
                errors.push("Remove a file before adding another.".into());
                continue;
            }
            if self.has_attachment(&name) {
                errors.push(format!("{name} is already attached."));
                continue;
            }
            if !path.is_file() {
                errors.push(format!("{name} is not a file."));
                continue;
            }
            match std::fs::read(&path) {
                Ok(bytes) => {
                    if !self.attach_bytes(&name, None, bytes) {
                        errors.push(format!("Mailbox could not attach {name}."));
                    }
                }
                Err(_) => {
                    errors.push(format!("Mailbox could not read {name}."));
                    self.attachments.push(Attachment::failed(
                        &name,
                        "Mailbox could not read this file.".into(),
                    ));
                    self.edited();
                }
            }
        }
        errors
    }

    /// Attaches bytes already in hand (a paste, a drop, or generated content).
    pub fn attach_bytes(&mut self, name: &str, mime: Option<&str>, bytes: Vec<u8>) -> bool {
        let name = name.trim();
        if self.is_locked() || name.is_empty() || self.attachments.len() >= MAX_ATTACHMENTS
            || self.has_attachment(name)
        {
            return false;
        }
        let attachment = Attachment::file(
            name,
            mime,
            bytes,
            None,
            attachments::alloc_position(),
        );
        self.attachments.push(attachment);
        self.edited();
        true
    }

    /// Adds an inline image the HTML shows by `cid:` and inserts its image at the caret.
    pub fn attach_inline_image(
        &mut self,
        name: &str,
        mime: Option<&str>,
        bytes: Vec<u8>,
        content_id: Option<String>,
    ) -> Option<String> {
        let name = name.trim();
        if self.is_locked() || name.is_empty() {
            return None;
        }
        let pos = attachments::alloc_position();
        let content_id = content_id
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| format!("image-{pos}@mailbox.local"));
        let image = InlineImage::new(name, mime, bytes, content_id.clone());
        self.inline_images.push(image);
        if !self.plain_text {
            self.body
                .insert_pill(format!("cid:{content_id}"), &mailbox_sync::safe_name(name));
        }
        self.edited();
        Some(content_id)
    }

    pub fn remove_inline_image(&mut self, index: usize) -> bool {
        if self.is_locked() || index >= self.inline_images.len() {
            return false;
        }
        let image = self.inline_images.remove(index);
        if let Some(range) = self.body.marks().iter().find_map(|mark| match &mark.mark {
            Mark::Pill(id) if id == &format!("cid:{}", image.content_id) => {
                Some((mark.start, mark.end))
            }
            _ => None,
        }) {
            self.body.set_selection(range.0, range.1);
            self.body.insert("");
        }
        self.body.set_caret(self.body.text.len());
        self.edited();
        true
    }

    /// The bytes of an attachment, for save, copy or open.
    pub fn attachment_data(&self, index: usize) -> Option<(&str, &[u8])> {
        self.attachments
            .get(index)
            .map(|attachment| (attachment.name.as_str(), attachment.bytes.as_slice()))
    }

    /// Writes an attachment to `path` (the state layer opens the save dialog).
    pub fn save_attachment_to(&self, index: usize, path: &std::path::Path) -> std::io::Result<()> {
        let Some((_, bytes)) = self.attachment_data(index) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no such attachment",
            ));
        };
        std::fs::write(path, bytes)
    }

    pub fn set_attachment_state(&mut self, name: &str, state: AttachmentState) -> bool {
        match self.attachments.iter_mut().find(|a| a.name.eq_ignore_ascii_case(name)) {
            Some(attachment) => {
                attachment.state = state;
                if state == AttachmentState::Ready {
                    attachment.error = None;
                    attachment.progress = 100;
                }
                true
            }
            None => false,
        }
    }
    pub fn remove_attachment(&mut self, index: usize) -> bool {
        if self.is_locked() || index >= self.attachments.len() { return false; }
        self.attachments.remove(index);
        self.edited();
        true
    }
    fn has_attachment(&self, name: &str) -> bool {
        self.attachments.iter().any(|a| a.name.eq_ignore_ascii_case(name))
            || self.inline_images.iter().any(|i| i.name.eq_ignore_ascii_case(name))
    }
    pub fn draft_snapshot(&self) -> DraftSnapshot {
        DraftSnapshot {
            to: self.to.text.clone(), cc: self.cc.text.clone(), bcc: self.bcc.text.clone(),
            subject: self.subject.text.clone(), body: self.body.text.clone(),
            attachments: self.attachments.clone(),
            html: if self.plain_text { None } else { Some(self.body.to_html()) },
            plain_text: self.plain_text,
            from_address: self.from_address.clone(),
            signature_visible: self.signature_visible,
        }
    }
    pub fn restore_snapshot(&mut self, snapshot: &DraftSnapshot) {
        set_edit(&mut self.to, &snapshot.to);
        set_edit(&mut self.cc, &snapshot.cc);
        set_edit(&mut self.bcc, &snapshot.bcc);
        set_edit(&mut self.subject, &snapshot.subject);
        if let Some(html) = snapshot.html.as_deref().filter(|html| !html.trim().is_empty()) {
            self.body = TextEdit::from_html(html);
        } else {
            set_edit(&mut self.body, &snapshot.body);
        }
        self.attachments = snapshot.attachments.clone();
        self.plain_text = snapshot.plain_text;
        self.from_address = snapshot.from_address.clone();
        self.signature_visible = snapshot.signature_visible;
    }

    /// Merges a stored draft into the composer without overwriting what the person typed.
    pub fn merge_draft(&mut self, draft: &DraftSnapshot) -> bool {
        if self.is_locked() { return false; }
        let mut changed = false;
        changed |= merge_recipients(&mut self.to, &draft.to);
        changed |= merge_recipients(&mut self.cc, &draft.cc);
        changed |= merge_recipients(&mut self.bcc, &draft.bcc);
        if self.subject.text.trim().is_empty() && !draft.subject.trim().is_empty() {
            self.subject.replace_text(draft.subject.trim());
            changed = true;
        }
        if self.body.text.trim().is_empty() && !draft.body.trim().is_empty() {
            if let Some(html) = draft.html.as_deref().filter(|html| !html.trim().is_empty()) {
                self.body = TextEdit::from_html(html);
            } else {
                self.body.replace_text(draft.body.clone());
            }
            changed = true;
        }
        for attachment in &draft.attachments {
            if !self.has_attachment(&attachment.name) && self.attachments.len() < MAX_ATTACHMENTS {
                self.attachments.push(attachment.clone());
                changed = true;
            }
        }
        if changed { self.edited(); }
        changed
    }

    /// The send request the state passes to the adapter, with rich HTML, signature, inline
    /// files and attachments.
    pub fn to_send_request(&self, draft_key: Option<String>, undo_seconds: u64) -> SendRequest {
        let request = self.request();
        let text = |field: Field| {
            request
                .recipients
                .iter()
                .filter(|recipient| recipient.field == field)
                .map(recipient_text)
                .collect::<Vec<_>>()
                .join(", ")
        };
        SendRequest {
            account: request.account,
            to: text(Field::To),
            cc: text(Field::Cc),
            bcc: text(Field::Bcc),
            subject: request.subject.clone(),
            body: request.text.clone(),
            draft_key,
            reply: (request.message >= 0).then_some(request.message),
            at: request.at,
            from: request.from.clone(),
            undo_seconds,
            kind: request.kind,
            html: request.html.clone(),
            plain: request.plain,
            recipients: request.recipients.clone(),
            signature: request.signature.clone(),
            signature_auto: self.signature_auto_enabled(),
            quote_in_text: request.quote_in_text,
            inline_files: request.inline_files.clone(),
            attachments: self.outgoing_attachments(),
            attachment_positions: self.outgoing_positions(),
            send_and_archive: self.send_and_archive,
            archive_thread: if self.send_and_archive { self.thread_id } else { None },
            thread_id: self.thread_id,
        }
    }

    /// The draft the state saves to the adapter, with rich HTML, signature, inline images and
    /// stable attachment positions.
    pub fn to_draft_input(&self) -> DraftInput {
        let request = self.request();
        DraftInput {
            key: self.draft_id.clone(),
            account: request.account,
            to: self.to.text.clone(),
            cc: self.cc.text.clone(),
            bcc: self.bcc.text.clone(),
            subject: request.subject.clone(),
            body: request.text.clone(),
            plain: request.plain,
            kind: self.mode.name().to_string(),
            original: self.original_message,
            html: request.html.clone(),
            from: request.from.clone(),
            signature: request.signature.clone(),
            signature_auto: self.signature_auto_enabled(),
            quote_in_text: request.quote_in_text,
            inline_files: request.inline_files.clone(),
            attachments: self.outgoing_attachments(),
            attachment_positions: self.outgoing_positions(),
            at: self.send_later_at,
            revision: self.draft_revision,
            updated: self.draft_updated,
            thread_id: self.thread_id,
        }
    }

    /// Loads a stored draft into the composer.
    pub fn restore_draft(&mut self, input: &DraftInput) -> bool {
        self.reset();
        self.open = true;
        self.mode = Mode::from_name(&input.kind);
        self.account = input.account;
        self.to.replace_text(&input.to);
        self.cc.replace_text(&input.cc);
        self.bcc.replace_text(&input.bcc);
        self.show_cc = !input.cc.trim().is_empty();
        self.show_bcc = !input.bcc.trim().is_empty() || self.show_cc;
        self.subject.replace_text(&input.subject);
        if let Some(html) = input
            .html
            .as_deref()
            .filter(|html| !html.trim().is_empty())
        {
            let inline_ids: Vec<&str> = input
                .inline_files
                .iter()
                .map(|file| file.content_id.as_str())
                .collect();
            self.body = TextEdit::from_html_with_images(html, |src, alt| {
                let cid = src.strip_prefix("cid:").unwrap_or(src);
                inline_ids
                    .contains(&cid)
                    .then(|| HtmlPill::from_alt(format!("cid:{cid}"), alt))
            });
        } else {
            self.body.replace_text(&input.body);
        }
        self.plain_text = input.plain;
        self.original_message = input.original;
        self.from_address = input.from.clone();
        self.quote_in_text = input.quote_in_text;
        self.send_later_at = input.at;
        self.thread_id = input.thread_id;
        self.draft_id = input.key.clone();
        self.draft_revision = input.revision;
        self.draft_updated = input.updated;
        self.draft_status = if input.key.is_some() {
            DraftStatus::Saved
        } else {
            DraftStatus::None
        };
        self.signature = input.signature.clone();
        self.signature_text = match input.signature.as_ref() {
            Some(signature) => signature
                .stored
                .as_ref()
                .and_then(outgoing::signature_text)
                .or_else(|| {
                    (!signature.html.trim().is_empty())
                        .then(|| Rich::parse(&signature.html).text().trim().to_string())
                })
                .unwrap_or_default(),
            None => String::new(),
        };
        self.signature_auto = input.signature_auto;
        self.signature_visible = input.signature.is_some() || input.signature_auto;
        let positions = &input.attachment_positions;
        for (index, file) in input.attachments.iter().enumerate() {
            let pos = positions
                .get(index)
                .copied()
                .filter(|pos| *pos >= 0)
                .unwrap_or_else(attachments::alloc_position);
            let inline = file.content_id.as_ref().is_some_and(|cid| {
                input
                    .inline_files
                    .iter()
                    .any(|f| f.content_id.as_str() == cid.as_str())
            });
            if inline {
                let content_id = file.content_id.clone().unwrap_or_default();
                let mut image = InlineImage::new(
                    &file.name,
                    Some(&file.mime_type),
                    file.data.clone(),
                    content_id,
                );
                image.draft_pos = pos;
                self.inline_images.push(image);
            } else {
                self.attachments.push(Attachment::file(
                    &file.name,
                    Some(&file.mime_type),
                    file.data.clone(),
                    file.content_id.clone(),
                    pos,
                ));
            }
        }
        true
    }

    pub fn start_draft_save(&mut self) { if !self.is_locked() { self.draft_status = DraftStatus::Saving; } }
    pub fn finish_draft_save(&mut self, ok: bool) {
        self.draft_status = if ok {
            if self.draft_id.is_none() { self.draft_id = Some("local-draft".into()); }
            DraftStatus::Saved
        } else {
            DraftStatus::Error
        };
    }
    pub fn save_draft_placeholder(&mut self) {
        if !self.is_locked() { self.start_draft_save(); self.finish_draft_save(true); }
    }
    pub fn draft_status_label(&self) -> Option<&'static str> {
        match self.draft_status {
            DraftStatus::None => None, DraftStatus::Saving => Some("Saving draft"),
            DraftStatus::Saved => Some("Draft saved"), DraftStatus::Error => Some("Draft not saved"),
        }
    }
}
fn recipient_text(recipient: &Recipient) -> String {
    if recipient.name.is_empty() || recipient.name == recipient.email {
        recipient.email.clone()
    } else {
        format!("{} <{}>", recipient.name, recipient.email)
    }
}
fn push_recipient(target: &mut String, recipient: &Recipient) {
    if !target.trim().is_empty() { target.push_str(", "); }
    target.push_str(&recipient_text(recipient));
}
fn parse_field(text: &str, field: Field) -> Vec<Recipient> {
    Recipient::typed_list(text)
        .into_iter()
        .map(|mut recipient| { recipient.field = field; recipient })
        .collect()
}
fn has_invalid_in(text: &str) -> bool {
    Recipient::typed_list(text).iter().any(|recipient| recipient.invalid)
}
fn merge_recipients(edit: &mut TextEdit, incoming: &str) -> bool {
    if incoming.trim().is_empty() { return false; }
    if edit.text.trim().is_empty() {
        edit.replace_text(incoming.trim());
        return true;
    }
    let mut seen: HashSet<String> = Recipient::typed_list(&edit.text)
        .into_iter()
        .map(|recipient| recipient.email.to_ascii_lowercase())
        .collect();
    let mut merged = edit.text.clone();
    let mut changed = false;
    for recipient in Recipient::typed_list(incoming) {
        let key = recipient.email.to_ascii_lowercase();
        if key.is_empty() || !seen.insert(key) { continue; }
        if !merged.trim().is_empty() { merged.push_str(", "); }
        merged.push_str(&recipient_text(&recipient));
        changed = true;
    }
    if changed { edit.replace_text(merged); }
    changed
}
fn set_edit(edit: &mut TextEdit, value: &str) {
    if edit.text != value { edit.replace_text(value); }
}
fn preferred_from(meta: &MessageMeta, own: &[String]) -> Option<String> {
    let is_own = |address: &Address| {
        own.iter()
            .any(|own| own.eq_ignore_ascii_case(address.email.trim()))
    };
    if is_own(&meta.from) {
        return Some(meta.from.email.clone());
    }
    meta.to
        .iter()
        .chain(&meta.cc)
        .chain(&meta.bcc)
        .find(|address| is_own(address))
        .map(|address| address.email.clone())
}

/// Removes common Markdown markers when the composer switches to plain text.
pub fn strip_markdown_markers(text: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let mut content = line.to_string();
            loop {
                let trimmed = content.trim_start();
                if let Some(rest) = trimmed.strip_prefix("> ") {
                    content = rest.to_string();
                } else {
                    break;
                }
            }
            let trimmed = content.trim_start();
            let indent_len = content.len() - trimmed.len();
            let indent = &content[..indent_len];
            let without_list = if let Some(rest) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                format!("{indent}{rest}")
            } else if let Some(rest) = strip_numbered_marker(trimmed) {
                format!("{indent}{rest}")
            } else {
                content.clone()
            };
            strip_inline_markers(&without_list)
        })
        .collect();
    lines.join("\n")
}
fn strip_numbered_marker(line: &str) -> Option<&str> {
    let digits = line
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digits > 0 && line[digits..].starts_with(". ") {
        Some(&line[digits + 2..])
    } else {
        None
    }
}
fn strip_inline_markers(text: &str) -> String {
    let mut out = text.to_string();
    loop {
        let Some(start) = out.find('[') else {
            break;
        };
        let rest = &out[start + 1..];
        let Some(mid) = rest.find("](") else {
            break;
        };
        let after = &rest[mid + 2..];
        let Some(end) = after.find(')') else {
            break;
        };
        let label = &rest[..mid];
        let mut next = String::with_capacity(out.len());
        next.push_str(&out[..start]);
        next.push_str(label);
        next.push_str(&after[end + 1..]);
        out = next;
    }
    for marker in ["**", "__", "~~", "`"] {
        out = remove_paired_marker(&out, marker);
    }
    out = remove_paired_marker(&out, "*");
    remove_paired_marker(&out, "_")
}
fn remove_paired_marker(text: &str, marker: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(marker) {
        let after = &rest[start + marker.len()..];
        if let Some(end) = after.find(marker) {
            if end > 0 {
                out.push_str(&rest[..start]);
                out.push_str(&after[..end]);
                rest = &after[end + marker.len()..];
                continue;
            }
        }
        out.push_str(&rest[..start + marker.len()]);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The host state that owns a [`ComposeState`]. The integrator implements this for `State`.
pub trait ComposeHost: 'static {
    fn compose(&self) -> &ComposeState;
    fn compose_mut(&mut self) -> &mut ComposeState;
    fn close_compose_dialog(&mut self) { self.compose_mut().close(); }
    fn done_compose_dialog(&mut self) { self.compose_mut().done(); }
    /// Moves the composition to its own window. Default: keep it in the sheet.
    fn compose_pop_out(&mut self) {}
    /// Opens the state's attachment picker and passes the chosen files to `attach_paths`.
    /// Default: a placeholder, so tests and demo shells still work.
    fn pick_attachments(&mut self) {
        self.compose_mut().add_next_placeholder();
    }
    /// People from the store ranked for the partial recipient text, empty when none are known.
    fn compose_suggestions(&self, _field: Field, _query: &str) -> Vec<Person> { Vec::new() }
    /// Takes one suggestion for the given recipient field.
    fn accept_compose_suggestion(&mut self, field: Field, person: Person) {
        self.compose_mut().accept_suggestion(field, &person);
    }
    /// Called when the field menu turns native spell check on or off.
    fn set_compose_spellcheck(&mut self, on: bool) {
        self.compose_mut().spellcheck = on;
    }
    fn set_compose_plain_text(&mut self, on: bool) {
        self.compose_mut().plain_text = on;
    }
    /// Discards the current draft, without saving it. The state deletes its stored copy first.
    fn discard_compose_draft(&mut self) {
        let _ = self.compose_mut().discard();
        self.compose_mut().close();
    }
}

/// Values the compose view reads from the shell.
#[derive(Clone, Copy)]
pub struct ComposeContext<'a> {
    pub palette: &'a Palette, pub text_scale: f32, pub account_name: &'a str,
    pub account_address: &'a str, pub account_tone: usize,
    /// Available senders and aliases; empty falls back to the current account.
    pub senders: &'a [ComposeSender],
}

impl<'a> ComposeContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32, account_name: &'a str,
        account_address: &'a str, account_tone: usize) -> Self {
        Self {
            palette, text_scale, account_name, account_address, account_tone,
            senders: &[],
        }
        .with_senders(&[])
    }
    pub fn with_senders(mut self, senders: &'a [ComposeSender]) -> Self {
        self.senders = senders;
        self
    }
}

fn available_senders(ctx: ComposeContext<'_>, account: i64) -> Vec<ComposeSender> {
    if ctx.senders.is_empty() {
        vec![ComposeSender {
            account,
            name: ctx.account_name.to_string(),
            address: ctx.account_address.to_string(),
            tone: ctx.account_tone,
        }]
    } else {
        ctx.senders.to_vec()
    }
}

fn current_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
}

/// Builds the modal compose sheet as a scrimmed overlay.
pub fn view<S: ComposeHost>(host: &S, ctx: ComposeContext<'_>) -> El {
    let s = host.compose();
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let locked = s.is_locked();
    let senders = available_senders(ctx, s.account);
    let sender_index = if senders.is_empty() { 0 } else { s.sender_index % senders.len() };
    let sender = senders.get(sender_index).cloned().unwrap_or(ComposeSender {
        account: s.account,
        name: ctx.account_name.to_string(),
        address: ctx.account_address.to_string(),
        tone: ctx.account_tone,
    });

    let header = row()
        .key("compose-header").w_full().h(52.0).px(metrics::space::S6)
        .gap(metrics::space::S2).center_y()
        .child(text(s.mode.title().to_string()).font(typography::style("text-heading", scale)).color(p.fg()))
        .child(spacer())
        .child(
            primitives::icon_button(
                p, "maximize", "Pop out compose", false, ButtonSize::Sm,
                move |state: &mut S| state.compose_pop_out(),
            )
            .key("compose-pop-out"),
        )
        .child(
            primitives::icon_button(
                p, "x", "Close compose", false, ButtonSize::Sm,
                move |state: &mut S| state.close_compose_dialog(),
            )
            .key("compose-close"),
        );
    let senders_for_click = senders.clone();
    let from_control = row()
        .key("compose-from-control").h(32.0).px(metrics::space::S2)
        .gap(metrics::space::S2).radius(metrics::radius::SM).center_y()
        .grow(1.0).min_w(0.0)
        .role(a11y::BUTTON)
        .label(format!("Change sender: {} <{}>", sender.name, sender.address))
        .focus_ring(2.0, 2.0, p.focus_color()).focusable(true)
        .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
        .on_press(move |state: &mut S| { state.compose_mut().cycle_sender(&senders_for_click); })
        .child(primitives::account_dot(p, sender.tone, 8.0))
        .child(text(sender.address.clone())
            .font(typography::style("text-control", scale)).color(p.fg()).truncate())
        .child(icons::icon("chevron-down", 14.0, p.fg_subtle()));
    let sender_row = row()
        .key("compose-sender")
        .w_full().h(44.0).px(metrics::space::S6)
        .gap(metrics::space::S2).center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(text("From".to_string()).font(typography::style("text-caption", scale)).color(p.fg_muted()).w(64.0))
        .child(from_control);

    let mut form = col()
        .key("compose-form").w_full().gap(0.0).padding(0.0);
    let to_recipients = parse_field(&s.to.text, Field::To);
    let mut to_row = recipient_row::<S>(
        ctx, "To", "compose-to-row", field_key(Field::To), &s.to, &to_recipients,
        has_invalid_in(&s.to.text), &s.internal_domains, locked,
        move |state: &mut S| &mut state.compose_mut().to,
    );
    to_row = to_row
        .child(
            primitives::button(p, "Cc", ButtonVariant::Ghost, ButtonSize::Sm,
                move |state: &mut S| state.compose_mut().reveal_cc())
            .key("compose-reveal-cc"),
        )
        .child(
            primitives::button(p, "Bcc", ButtonVariant::Ghost, ButtonSize::Sm,
                move |state: &mut S| state.compose_mut().reveal_bcc())
            .key("compose-reveal-bcc"),
        );
    form = form.child(to_row);
    if !locked {
        let query = active_query(&s.to.text);
        if !query.is_empty() {
            let people = host.compose_suggestions(Field::To, query);
            if !people.is_empty() {
                form = form.child(suggestion_strip::<S>(ctx, Field::To, &people));
            }
        }
    }
    if s.show_cc || !s.cc.text.is_empty() {
        let cc_recipients = parse_field(&s.cc.text, Field::Cc);
        form = form.child(recipient_row::<S>(
            ctx, "Cc", "compose-cc-row", field_key(Field::Cc), &s.cc, &cc_recipients,
            has_invalid_in(&s.cc.text), &s.internal_domains, locked,
            move |state: &mut S| &mut state.compose_mut().cc,
        ));
        if !locked {
            let query = active_query(&s.cc.text);
            if !query.is_empty() {
                let people = host.compose_suggestions(Field::Cc, query);
                if !people.is_empty() {
                    form = form.child(suggestion_strip::<S>(ctx, Field::Cc, &people));
                }
            }
        }
    }
    if s.show_bcc || !s.bcc.text.is_empty() {
        let bcc_recipients = parse_field(&s.bcc.text, Field::Bcc);
        form = form.child(recipient_row::<S>(
            ctx, "Bcc", "compose-bcc-row", field_key(Field::Bcc), &s.bcc, &bcc_recipients,
            has_invalid_in(&s.bcc.text), &s.internal_domains, locked,
            move |state: &mut S| &mut state.compose_mut().bcc,
        ));
        if !locked {
            let query = active_query(&s.bcc.text);
            if !query.is_empty() {
                let people = host.compose_suggestions(Field::Bcc, query);
                if !people.is_empty() {
                    form = form.child(suggestion_strip::<S>(ctx, Field::Bcc, &people));
                }
            }
        }
    }
    form = form
        .child(labeled_field::<S>(ctx, "Subject", "compose-subject", "", &s.subject, false, locked,
            move |state: &mut S| &mut state.compose_mut().subject))
        .child(body_field::<S>(ctx, &s.body, locked, s.spellcheck));
    if s.signature_visible {
        form = form.child(signature_block(ctx, &s.signature_text));
    }
    let external = s.external_recipients();
    if !external.is_empty() {
        form = form.child(external_warning(ctx, &external, &s.internal_domains));
    }
    if !s.attachments.is_empty() {
        form = form.child(attachments_section::<S>(ctx, &s.attachments, locked));
    }
    if !s.pending_checks.is_empty() {
        form = form.child(checks_panel::<S>(ctx, &s.pending_checks));
    }

    let mut panel = col()
        .key("compose-panel").w(640.0).max_w(640.0).min_w(420.0)
        .h(624.0).max_h(624.0).min_h(0.0)
        .fill(p.surface_raised()).radius(metrics::radius::XL)
        .clip_rounded(metrics::radius::XL).border(1.0, p.line())
        .role(a11y::DIALOG).label(format!("Compose: {}", s.mode.title()))
        .on_key_preview(|state: &mut S, ev: &KeyEvent, _: &mut Tx| {
            if matches!(ev.key, Key::Escape) && state.compose().prompt.is_none()
                && !state.compose().send_menu_open && !state.compose().send_later_open
                && !state.compose().is_locked()
            {
                state.close_compose_dialog();
                true
            } else {
                false
            }
        })
        .modal(true, move |state: &mut S| state.close_compose_dialog())
        .child(header).child(primitives::separator(p)).child(sender_row)
        .child(lists::vertical_scroll().key("compose-scroll").child(form));
    if let Some(strip) = status_strip::<S>(ctx, s) { panel = panel.child(strip); }
    panel = panel.child(format_bar::<S>(ctx, s));
    panel = panel.child(footer::<S>(ctx, s));
    let base = overlay::scrim(p, primitives::apply_shadow(panel, p.shadow_popover()));
    let overlay_panel = if let Some(prompt) = s.prompt {
        Some(prompt_panel::<S>(ctx, prompt, &s.link_input, &s.snippets))
    } else if s.send_later_open {
        Some(send_later_panel::<S>(ctx, s))
    } else if s.send_menu_open {
        Some(send_menu_panel::<S>(ctx, s))
    } else {
        None
    };
    match overlay_panel {
        Some(prompt) => el()
            .key("compose-overlay-root")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .on_key_preview(move |state: &mut S, ev: &KeyEvent, _: &mut Tx| {
                if matches!(ev.key, Key::Escape) {
                    state.compose_mut().close_overlays();
                    true
                } else {
                    false
                }
            })
            .child(base)
            .child(
                el()
                    .key("compose-prompt-scrim")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(p.scrim()).center()
                    .child(primitives::apply_shadow(prompt, p.shadow_popover())),
            ),
        None => base,
    }
}

fn field_key(field: Field) -> &'static str {
    match field {
        Field::To => "compose-to",
        Field::Cc => "compose-cc",
        Field::Bcc => "compose-bcc",
    }
}

fn signature_block(ctx: ComposeContext<'_>, signature_text: &str) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let preview = if signature_text.trim().is_empty() {
        "Signature".to_string()
    } else {
        signature_text.trim().replace('\n', " · ")
    };
    col()
        .key("compose-signature-block")
        .w_full().px(metrics::space::S6).pb(metrics::space::S3).gap(metrics::space::S1)
        .child(
            row().gap(metrics::space::S2).center_y()
                .child(icons::icon("pencil", 14.0, p.fg_subtle()))
                .child(text("Signature".to_string())
                    .font(typography::style("text-caption", scale)).color(p.fg_subtle())),
        )
        .child(
            text(preview)
                .font(typography::style("text-control", scale)).color(p.fg_muted()),
        )
}

fn external_warning(ctx: ComposeContext<'_>, recipients: &[Recipient], domains: &[String]) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let names = recipients
        .iter()
        .map(|recipient| format!("{} <{}>", recipient.name, recipient.email))
        .collect::<Vec<_>>()
        .join(", ");
    row()
        .key("compose-external-warning")
        .w_full().px(metrics::space::S6).py(metrics::space::S2)
        .gap(metrics::space::S2).center_y()
        .fill(p.surface_card())
        .border_sides([1.0, 0.0, 1.0, 0.0], p.warning())
        .role(a11y::STATUS)
        .label(format!("Outside {}: {names}", domains.join(", ")))
        .child(icons::icon("alert", 15.0, p.warning()))
        .child(
            text(format!("Outside {}: {names}", domains.join(", ")))
                .font(typography::style("text-caption", scale)).color(p.fg()).grow(1.0).wrap(),
        )
}

fn prompt_panel<S: ComposeHost>(
    ctx: ComposeContext<'_>,
    prompt: ComposePrompt,
    link_input: &TextEdit,
    snippets: &[SnippetChoice],
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    match prompt {
        ComposePrompt::Link => {
            let input = rune::text_input(link_input, typography::style("text-control", scale))
                .key("compose-link-input").label("Link address").role(a11y::TEXTBOX)
                .single_line().w_full().color(p.fg())
                .placeholder("https://example.com", p.fg_subtle())
                .on_edit(move |state: &mut S| &mut state.compose_mut().link_input)
                .on_submit(move |state: &mut S, _| { state.compose_mut().submit_link_prompt(); });
            col()
                .key("compose-link-prompt").w(380.0).padding(metrics::space::S6)
                .gap(metrics::space::S3)
                .fill(p.surface_raised()).radius(metrics::radius::XL)
                .border(1.0, p.line())
                .role(a11y::DIALOG).label("Insert link")
                .child(text("Insert link".to_string())
                    .font(typography::style("text-subtitle", scale)).color(p.fg()))
                .child(input)
                .child(
                    row().w_full().gap(metrics::space::S2)
                        .child(spacer())
                        .child(primitives::button(p, "Remove link", ButtonVariant::Secondary, ButtonSize::Sm,
                            move |state: &mut S| { state.compose_mut().apply_link(""); state.compose_mut().close_prompt(); }))
                        .child(primitives::button(p, "Cancel", ButtonVariant::Ghost, ButtonSize::Sm,
                            move |state: &mut S| state.compose_mut().close_prompt()))
                        .child(primitives::button(p, "Apply link", ButtonVariant::Primary, ButtonSize::Sm,
                            move |state: &mut S| { state.compose_mut().submit_link_prompt(); })),
                )
        }
        ComposePrompt::Snippets => {
            let mut list = col().key("compose-snippet-picker").w(340.0)
                .padding(metrics::space::S6).gap(metrics::space::S2);
            for (index, choice) in snippets.iter().enumerate() {
                let label = choice.label.clone();
                list = list.child(
                    row()
                        .key(format!("compose-snippet-{}", choice.id))
                        .w_full().h(36.0).px(metrics::space::S3).gap(metrics::space::S2)
                        .radius(metrics::radius::SM).center_y()
                        .role(a11y::BUTTON).label(label.clone())
                        .focusable(true).focus_ring(2.0, 2.0, p.focus_color())
                        .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
                        .on_press(move |state: &mut S| { state.compose_mut().insert_snippet(index); })
                        .child(text(label)
                            .font(typography::style("text-control", scale)).color(p.fg())),
                );
            }
            list.child(
                row().w_full().gap(metrics::space::S2).child(spacer())
                    .child(primitives::button(p, "Cancel", ButtonVariant::Secondary, ButtonSize::Sm,
                        move |state: &mut S| state.compose_mut().close_prompt())),
            )
        }
    }
}

fn send_menu_panel<S: ComposeHost>(ctx: ComposeContext<'_>, s: &ComposeState) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let menu_item = |key: &'static str, label: &str, icon: &str, active: bool| {
        let key = key.to_owned();
        let label = label.to_owned();
        let icon = icon.to_owned();
        row()
            .key(key)
            .w_full().h(34.0).px(metrics::space::S2).gap(metrics::space::S2)
            .radius(metrics::radius::SM).center_y()
            .role(a11y::BUTTON).label(label.clone())
            .focusable(true).focus_ring(2.0, 2.0, p.focus_color())
            .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
            .child(icons::icon(&icon, 15.0, if active { p.accent_solid() } else { p.fg_muted() }))
            .child(text(label).font(typography::style("text-control", scale)).color(p.fg()).grow(1.0))
    };
    col()
        .key("compose-send-menu").w(240.0).padding(metrics::space::S2).gap(2.0)
        .fill(p.surface_raised()).radius(metrics::radius::XL).border(1.0, p.line())
        .role(a11y::DIALOG).label("Send options")
        .child(menu_item("compose-menu-send-later", "Send later", "clock", s.send_later_at.is_some())
            .on_press(move |state: &mut S| { state.compose_mut().open_send_later_picker(); }))
        .child(menu_item("compose-menu-send-archive", "Send and archive", "archive", s.send_and_archive)
            .on_press(move |state: &mut S| { state.compose_mut().toggle_send_and_archive(); }))
        .child(menu_item("compose-menu-cancel", "Cancel", "x", false)
            .on_press(move |state: &mut S| state.compose_mut().close_overlays()))
}

fn send_later_panel<S: ComposeHost>(ctx: ComposeContext<'_>, s: &ComposeState) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let now = current_unix_seconds();
    let mut panel = col()
        .key("compose-send-later").w(300.0).padding(metrics::space::S6).gap(metrics::space::S2)
        .fill(p.surface_raised()).radius(metrics::radius::XL).border(1.0, p.line())
        .role(a11y::DIALOG).label("Send later")
        .child(text("Send later".to_string())
            .font(typography::style("text-subtitle", scale)).color(p.fg()));
    for preset in SendLaterPreset::ALL {
        panel = panel.child(
            row()
                .key(format!("compose-send-later-{}", preset.label()))
                .w_full().h(36.0).px(metrics::space::S3).gap(metrics::space::S2)
                .radius(metrics::radius::SM).center_y()
                .role(a11y::BUTTON).label(preset.label())
                .focusable(true).focus_ring(2.0, 2.0, p.focus_color())
                .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
                .on_press(move |state: &mut S| {
                    state.compose_mut().pick_send_later(preset, now);
                })
                .child(icons::icon("clock", 15.0, p.fg_muted()))
                .child(text(preset.label().to_string())
                    .font(typography::style("text-control", scale)).color(p.fg())),
        );
    }
    if s.send_later_at.is_some() {
        panel = panel.child(
            row()
                .key("compose-send-later-clear")
                .w_full().h(36.0).px(metrics::space::S3).gap(metrics::space::S2)
                .radius(metrics::radius::SM).center_y()
                .role(a11y::BUTTON).label("Clear scheduled send")
                .focusable(true).focus_ring(2.0, 2.0, p.focus_color())
                .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
                .on_press(move |state: &mut S| {
                    state.compose_mut().clear_send_later();
                    state.compose_mut().close_send_later_picker();
                })
                .child(icons::icon("x", 15.0, p.fg_muted()))
                .child(text("Clear scheduled send".to_string())
                    .font(typography::style("text-control", scale)).color(p.fg())),
        );
    }
    panel.child(
        row().w_full().gap(metrics::space::S2).child(spacer())
            .child(primitives::button(p, "Cancel", ButtonVariant::Secondary, ButtonSize::Sm,
                move |state: &mut S| state.compose_mut().close_send_later_picker())),
    )
}
fn labeled_field<S: ComposeHost>(ctx: ComposeContext<'_>, label: &str, key: &'static str,
    placeholder: &str, edit: &TextEdit, invalid: bool, locked: bool,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key).label(label).role(a11y::TEXTBOX).single_line().grow(1.0)
        .color(p.fg()).placeholder(placeholder, p.fg_subtle()).read_only(locked)
        .on_edit(access)
        .on_input_change(move |state: &mut S, _| state.compose_mut().edited());
    row().w_full().h(46.0).px(metrics::space::S6).gap(metrics::space::S2).center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], if invalid { p.danger() } else { p.line() })
        .child(text(label.to_string()).font(typography::style("text-caption", scale)).color(if invalid { p.danger() } else { p.fg_muted() }).w(64.0))
        .child(input.grow(1.0).min_w(0.0))
}
fn body_field<S: ComposeHost>(ctx: ComposeContext<'_>, edit: &TextEdit, locked: bool, spellcheck: bool) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let input = rune::text_input(edit, typography::style("text-body", scale))
        .key("compose-body").label("Message body").role(a11y::TEXTBOX)
        .grow(1.0).min_h(150.0).color(p.fg())
        .placeholder("Write your message", p.fg_subtle()).read_only(locked)
        .return_inserts_newline(true)
        .spellcheck(spellcheck && !locked)
        .on_spellcheck(spellcheck, move |state: &mut S, on, _| state.set_compose_spellcheck(on))
        .on_edit(move |state: &mut S| &mut state.compose_mut().body)
        .on_input_change(move |state: &mut S, _| state.compose_mut().edited())
        .on_submit(move |state: &mut S, _| { let _ = state.compose_mut().send(); });
    col().key("compose-body-wrap").w_full().min_h(190.0).px(metrics::space::S6)
        .py(metrics::space::S4).gap(metrics::space::S1)
        .on_spellcheck(spellcheck, move |state: &mut S, on, _| state.set_compose_spellcheck(on))
        .child(input)
}
fn active_query(text: &str) -> &str {
    let last = text.rsplit(',').next().unwrap_or("").trim();
    if last.len() < 2 || last.contains('>') {
        ""
    } else {
        last
    }
}

fn suggestion_strip<S: ComposeHost>(
    ctx: ComposeContext<'_>,
    field: Field,
    people: &[Person],
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mut strip = row()
        .key(format!("compose-suggestions-{}", field_key(field)))
        .w_full()
        .px(metrics::space::S6)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .items_center();
    for (index, person) in people.iter().enumerate() {
        let person = person.clone();
        let full = if person.name.trim().is_empty()
            || person.name.trim().eq_ignore_ascii_case(person.email.trim())
        {
            person.email.clone()
        } else {
            format!("{} <{}>", person.name.trim(), person.email.trim())
        };
        let label = if full.chars().count() > 38 {
            format!("{}...", full.chars().take(35).collect::<String>())
        } else {
            full.clone()
        };
        strip = strip.child(
            row()
                .key(format!("compose-suggestion-{}-{}", field_key(field), index))
                .h(28.0)
                .max_w(260.0)
                .px(metrics::space::S3)
                .gap(metrics::space::S1)
                .center_y()
                .radius(metrics::radius::SM)
                .fill(p.surface())
                .border(1.0, p.line())
                .role(a11y::BUTTON)
                .label(format!("Use {full}"))
                .focus_ring(2.0, 2.0, p.focus_color())
                .focusable(true)
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .on_press(move |state: &mut S| {
                    state.accept_compose_suggestion(field, person.clone());
                })
                .child(
                    text(label)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg())
                        .truncate(),
                ),
        );
    }
    strip
}

#[allow(clippy::too_many_arguments)]
fn recipient_row<S: ComposeHost>(
    ctx: ComposeContext<'_>,
    label: &str,
    row_key: &'static str,
    key: &'static str,
    edit: &TextEdit,
    recipients: &[Recipient],
    invalid: bool,
    internal_domains: &[String],
    locked: bool,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key).label(label).role(a11y::TEXTBOX).single_line().grow(1.0)
        .color(p.fg()).placeholder("", p.fg_subtle()).read_only(locked)
        .on_edit(access)
        .on_input_change(move |state: &mut S, _| state.compose_mut().edited());
    let mut row_el = row()
        .key(row_key)
        .w_full().min_h(46.0).px(metrics::space::S6)
        .gap(metrics::space::S2).center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], if invalid { p.danger() } else { p.line() })
        .child(
            text(label.to_string())
                .font(typography::style("text-caption", scale))
                .color(if invalid { p.danger() } else { p.fg_muted() })
                .w(64.0),
        );
    if !recipients.is_empty() {
        row_el = row_el.child(recipient_chips::<S>(
            ctx, key, recipients, internal_domains, locked,
        ));
    }
    row_el.child(input.grow(1.0).min_w(0.0))
}

fn recipient_chips<S: ComposeHost>(
    ctx: ComposeContext<'_>,
    field_key: &'static str,
    recipients: &[Recipient],
    internal_domains: &[String],
    locked: bool,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mut strip = row()
        .key(format!("compose-recipient-chips-{field_key}"))
        .gap(metrics::space::S1).items_center();
    for (index, recipient) in recipients.iter().enumerate() {
        let field = recipient.field;
        let external = !recipient.invalid
            && checks::is_external(&recipient.email, internal_domains);
        let label = if recipient.name.is_empty() || recipient.name == recipient.email {
            recipient.email.clone()
        } else {
            recipient.name.clone()
        };
        let border = if recipient.invalid {
            p.danger()
        } else if external {
            p.warning()
        } else {
            p.line_strong()
        };
        let mut chip = row()
            .key(format!("compose-chip-{field_key}-{index}"))
            .h(28.0).px(metrics::space::S2).gap(metrics::space::S1).center_y()
            .radius(metrics::radius::SM).fill(p.surface())
            .border(1.0, border)
            .role(a11y::LIST_ITEM)
            .label(format!("{}: {}", field_key, recipient.email))
            .child(text(label)
                .font(typography::style("text-caption", scale)).color(p.fg()).truncate());
        if recipient.invalid {
            chip = chip.child(primitives::badge(p, "Invalid", primitives::BadgeTone::Danger, scale));
        } else if external {
            chip = chip.child(primitives::badge(p, "External", primitives::BadgeTone::Warning, scale));
        }
        if !locked {
            let email = recipient.email.clone();
            chip = chip.child(
                primitives::icon_button(
                    p, "x", format!("Remove {email}"), false, ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().remove_recipient(field, index); },
                ),
            );
        }
        strip = strip.child(chip);
    }
    strip
}
fn attachments_section<S: ComposeHost>(ctx: ComposeContext<'_>, attachments: &[Attachment], locked: bool) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mut header = row().w_full().gap(metrics::space::S2).center_y()
        .child(text("Attachments".to_string()).font(typography::style("text-label-sm", scale)).color(p.fg_subtle()))
        .child(spacer());
    if !locked {
        header = header.child(
            primitives::button_with_icon(
                p, "paperclip", "Attach file", ButtonVariant::Ghost, ButtonSize::Sm,
                move |state: &mut S| state.pick_attachments(),
            )
            .key("compose-attach-section"),
        );
    }
    let mut section = col().key("compose-attachments").w_full().gap(metrics::space::S1).child(header);
    if attachments.is_empty() {
        return section.child(text("No attachments".to_string())
            .font(typography::style("text-caption", scale)).color(p.fg_subtle()));
    }
    let mut strip = row().gap(metrics::space::S2).items_center();
    for (index, attachment) in attachments.iter().enumerate() {
        strip = strip.child(attachment_chip::<S>(ctx, index, attachment, locked));
    }
    section.child(lists::horizontal_scroll().child(strip))
}
fn attachment_chip<S: ComposeHost>(ctx: ComposeContext<'_>, index: usize, attachment: &Attachment, locked: bool) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let status = attachment.error.clone().unwrap_or_else(|| attachment.state_label().to_string());
    let status_color = match attachment.state {
        AttachmentState::Ready => p.fg_muted(), AttachmentState::Placeholder => p.warning(),
        AttachmentState::Failed => p.danger(),
    };
    let detail = if attachment.state == AttachmentState::Ready && attachment.size_bytes > 0 {
        format!("{} · {} · {status}", attachment.kind, attachment.size_label())
    } else if attachment.state == AttachmentState::Placeholder && attachment.progress > 0 {
        format!("{status} {}%", attachment.progress)
    } else if attachment.state == AttachmentState::Ready && !attachment.kind.is_empty() {
        format!("{} · {status}", attachment.kind)
    } else {
        status.clone()
    };
    let mut chip = row()
        .key(format!("compose-attachment-{index}")).h(28.0).px(metrics::space::S2)
        .gap(metrics::space::S1).radius(metrics::radius::SM).center_y()
        .fill(p.surface())
        .border(1.0, if attachment.state == AttachmentState::Failed { p.danger() } else { p.line_strong() })
        .role(a11y::LIST_ITEM).label(format!("{}. {detail}", attachment.name))
        .child(icons::icon("paperclip", 14.0, p.fg_muted()))
        .child(text(attachment.name.clone()).font(typography::style("text-caption", scale)).color(p.fg()).truncate())
        .child(text(detail).font(typography::style("text-caption", scale)).color(status_color));
    if !locked {
        let name = attachment.name.clone();
        chip = chip.child(primitives::icon_button(
            p, "x", format!("Remove {name}"), false, ButtonSize::Sm,
            move |state: &mut S| { state.compose_mut().remove_attachment(index); },
        ));
    }
    chip
}
fn checks_panel<S: ComposeHost>(ctx: ComposeContext<'_>, problems: &[String]) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mut panel = col()
        .key("compose-checks").w_full().gap(metrics::space::S1).padding(metrics::space::S3)
        .radius(metrics::radius::MD).fill(p.surface_card()).border(1.0, p.warning())
        .role(a11y::STATUS).label(format!("Check before sending. {}", problems.join(" ")))
        .child(row().gap(metrics::space::S2).center_y()
            .child(icons::icon("alert", 16.0, p.warning()))
            .child(text("Check before sending".to_string())
                .font(typography::style("text-label", scale)).color(p.fg())));
    for problem in problems {
        panel = panel.child(text(problem.clone())
            .font(typography::style("text-body", scale)).color(p.fg_muted()).wrap());
    }
    panel.child(row().w_full().gap(metrics::space::S2).padding(metrics::space::S1)
        .child(spacer())
        .child(
            primitives::button(p, "Go back", ButtonVariant::Secondary, ButtonSize::Sm,
                move |state: &mut S| state.compose_mut().dismiss_checks(),
            )
            .key("compose-go-back"),
        )
        .child(
            primitives::button(p, "Send anyway", ButtonVariant::Primary, ButtonSize::Sm,
                move |state: &mut S| { state.compose_mut().confirm_send_anyway(); },
            )
            .key("compose-send-anyway"),
        ))
}
fn status_strip<S: ComposeHost>(ctx: ComposeContext<'_>, s: &ComposeState) -> Option<El> {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let caption = |value: String, color: Color| text(value).font(typography::style("text-caption", scale)).color(color);
    let failed = match &s.phase {
        SendPhase::Failed(message) => Some(message.clone()),
        _ => None,
    };
    if let Some(error) = s.error.clone().or_else(|| failed.clone()) {
        let mut strip = row().key("compose-error").w_full()
            .px(metrics::space::S4).py(metrics::space::S2).gap(metrics::space::S2).center_y()
            .fill(p.danger_soft()).role(a11y::STATUS).label(format!("Message not sent. {error}"))
            .child(icons::icon("alert", 16.0, p.danger()))
            .child(caption(error, p.danger_on_soft()).grow(1.0).wrap());
        if failed.is_some() {
            strip = strip.child(
                primitives::button(p, "Retry", ButtonVariant::Secondary, ButtonSize::Sm,
                    move |state: &mut S| { let _ = state.compose_mut().retry(); },
                )
                .key("compose-retry"),
            );
        }
        return Some(strip);
    }
    match &s.phase {
        SendPhase::Undoable => Some(row().key("compose-undo-toast").w_full()
            .px(metrics::space::S4).py(metrics::space::S2).gap(metrics::space::S2).center_y()
            .fill(p.accent_soft()).role(a11y::STATUS)
            .label(format!("Sending in {} seconds. Undo available.", s.undo_seconds()))
            .child(icons::icon("clock", 16.0, p.accent_on_soft()))
            .child(caption(format!("Sending in {}s", s.undo_seconds()), p.accent_on_soft()).grow(1.0))
            .child(
                primitives::button(p, "Undo", ButtonVariant::Secondary, ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().undo_send(); },
                )
                .key("compose-undo"),
            )),
        SendPhase::Sending => Some(row().key("compose-sending").w_full()
            .px(metrics::space::S4).py(metrics::space::S2).gap(metrics::space::S2).center_y()
            .role(a11y::STATUS).label("Sending message")
            .child(icons::icon("clock", 16.0, p.fg_muted()))
            .child(caption("Sending".to_string(), p.fg_muted()))),
        SendPhase::Sent => Some(row().key("compose-sent").w_full()
            .px(metrics::space::S4).py(metrics::space::S2).gap(metrics::space::S2).center_y()
            .fill(p.surface_card()).role(a11y::STATUS).label("Message sent")
            .child(icons::icon("check", 16.0, p.success()))
            .child(caption("Message sent".to_string(), p.success()))),
        _ => s.notice.as_ref().map(|notice| row().key("compose-notice").w_full()
            .px(metrics::space::S4).py(metrics::space::S2).gap(metrics::space::S2).center_y()
            .role(a11y::STATUS).label(notice.clone())
            .child(icons::icon("undo", 14.0, p.fg_subtle()))
            .child(caption(notice.clone(), p.fg_subtle()))),
    }
}
fn format_button<S: ComposeHost>(
    p: &Palette,
    icon_name: &str,
    label: &str,
    active: bool,
    disabled: bool,
    key: &'static str,
    press: impl Fn(&mut S) + 'static,
) -> El {
    let mut button = primitives::icon_button(p, icon_name, label, active, ButtonSize::Sm, press)
        .key(key);
    if disabled {
        button = button.disabled(true).opacity(0.55);
    }
    button
}

fn format_bar<S: ComposeHost>(ctx: ComposeContext<'_>, s: &ComposeState) -> El {
    let p = ctx.palette;
    let disabled = s.is_locked() || s.plain_text;
    let block = s.active_block();
    let bullet_active = matches!(block, Block::Bullet(_));
    let numbered_active = matches!(block, Block::Numbered(_));
    let quote_active = block == Block::Quote;
    let link_active = s.has_active_mark(&Mark::Link(String::new()));
    row()
        .key("compose-format-bar")
        .w_full().h(42.0).px(metrics::space::S6).gap(metrics::space::S2).center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .child(format_button(p, "bold", "Bold", s.has_active_mark(&Mark::Bold), disabled,
            "compose-format-bold", |state: &mut S| { state.compose_mut().format_bold(); }))
        .child(format_button(p, "italic", "Italic", s.has_active_mark(&Mark::Italic), disabled,
            "compose-format-italic", |state: &mut S| { state.compose_mut().format_italic(); }))
        .child(format_button(p, "underline", "Underline", s.has_active_mark(&Mark::Underline), disabled,
            "compose-format-underline", |state: &mut S| { state.compose_mut().format_underline(); }))
        .child(format_button(p, "strike", "Strikethrough", s.has_active_mark(&Mark::Strike), disabled,
            "compose-format-strike", |state: &mut S| { state.compose_mut().format_strikethrough(); }))
        .child(format_button(p, "list", "Bulleted list", bullet_active, disabled,
            "compose-format-bullet", |state: &mut S| { state.compose_mut().toggle_bulleted_list(); }))
        .child(format_button(p, "list-ordered", "Numbered list", numbered_active, disabled,
            "compose-format-number", |state: &mut S| { state.compose_mut().toggle_numbered_list(); }))
        .child(format_button(p, "outdent", "Decrease indent", false, disabled,
            "compose-format-outdent", |state: &mut S| { state.compose_mut().outdent_format(); }))
        .child(format_button(p, "indent", "Increase indent", false, disabled,
            "compose-format-indent", |state: &mut S| { state.compose_mut().indent_format(); }))
        .child(format_button(p, "quote", "Quote", quote_active, disabled,
            "compose-format-quote", |state: &mut S| { state.compose_mut().toggle_quote(); }))
        .child(format_button(p, "code", "Code", s.has_active_mark(&Mark::Code), disabled,
            "compose-format-code", |state: &mut S| { state.compose_mut().format_code(); }))
        .child(format_button(p, "link", if link_active { "Edit link" } else { "Link" }, link_active, disabled,
            "compose-format-link", |state: &mut S| { state.compose_mut().open_link_prompt(); }))
        .child(format_button(p, "clear-format", "Remove formatting", false, disabled,
            "compose-format-clear", |state: &mut S| { state.compose_mut().clear_formatting(); }))
}

fn footer<S: ComposeHost>(ctx: ComposeContext<'_>, s: &ComposeState) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let locked = s.is_locked();
    let mut bar = row()
        .key("compose-footer").w_full().h(48.0)
        .px(metrics::space::S6).gap(metrics::space::S2).center_y().fill(p.surface_raised())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line());
    let config = s.send_later_at().is_some() || s.send_and_archive();
    if !locked {
        bar = bar
            .child(
                primitives::icon_button(
                    p, "paperclip", "Attach file", false, ButtonSize::Sm,
                    move |state: &mut S| state.pick_attachments(),
                )
                .key("compose-attach"),
            )
            .child(plain_toggle::<S>(ctx, s.plain_text, locked))
            .child(
                primitives::icon_button(
                    p, "pencil", "Signature", s.signature_visible, ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().toggle_signature(); },
                )
                .key("compose-signature-toggle"),
            )
            .child(
                primitives::icon_button(
                    p, "clock", "Send later", s.send_later_at().is_some(), ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().open_send_later_picker(); },
                )
                .key("compose-send-later"),
            )
            .child(
                primitives::icon_button(
                    p, "list", "Insert snippet", false, ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().open_snippet_picker(); },
                )
                .key("compose-snippets"),
            )
            .child(
                primitives::icon_button(
                    p, "trash", "Discard draft", false, ButtonSize::Sm,
                    move |state: &mut S| state.discard_compose_draft(),
                )
                .key("compose-discard"),
            )
            .child(
                primitives::icon_button(
                    p, "more", "More compose options", config, ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().open_send_menu(); },
                )
                .key("compose-more"),
            );
    }
    if let Some(label) = s.draft_status_label() {
        let color = match s.draft_status {
            DraftStatus::Error => p.danger(),
            DraftStatus::Saved => p.success(),
            DraftStatus::Saving => p.fg_muted(),
            DraftStatus::None => p.fg_subtle(),
        };
        let icon_name = match s.draft_status {
            DraftStatus::Error => "alert",
            DraftStatus::Saved => "check",
            _ => "clock",
        };
        bar = bar.child(
            row().key("compose-draft-status").gap(metrics::space::S1).center_y()
                .role(a11y::STATUS).label(label)
                .child(icons::icon(icon_name, 14.0, color))
                .child(text(label.to_string())
                    .font(typography::style("text-caption", scale)).color(color)),
        );
    }
    bar = bar.child(spacer());
    if s.phase == SendPhase::Sent {
        return bar.child(
            primitives::button(p, "Done", ButtonVariant::Primary, ButtonSize::Md,
                move |state: &mut S| state.done_compose_dialog(),
            )
            .key("compose-done"),
        );
    }
    let disabled = locked || s.phase == SendPhase::Checking;
    let send = primitives::button_with_icon(p, "send", "Send", ButtonVariant::Primary, ButtonSize::Md,
        move |state: &mut S| { let _ = state.compose_mut().send(); })
        .disabled(disabled).opacity(if disabled { 0.55 } else { 1.0 })
        .key("compose-send");
    bar.child(
        row()
            .gap(1.0)
            .child(send)
            .child(
                primitives::icon_button(
                    p, "chevron-down", "Send options", config, ButtonSize::Sm,
                    move |state: &mut S| { state.compose_mut().open_send_menu(); },
                )
                .key("compose-send-more"),
            ),
    )
}
fn plain_toggle<S: ComposeHost>(ctx: ComposeContext<'_>, on: bool, locked: bool) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mut toggle = row()
        .key("compose-plain-toggle").h(metrics::size::CONTROL_SM).px(metrics::space::S2)
        .gap(metrics::space::S1).radius(metrics::radius::SM).center_y()
        .role("switch").label("Plain text message").checked(on)
        .fill(if on { p.accent_soft() } else { Color::TRANSPARENT })
        .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
        .focus_ring(2.0, 2.0, p.focus_color())
        .child(el().size(8.0, 8.0).radius(4.0).fill(if on { p.accent_solid() } else { p.fg_subtle() }))
        .child(text("Plain text".to_string()).font(typography::style("text-caption", scale))
            .color(if on { p.accent_on_soft() } else { p.fg_muted() }));
    if locked {
        toggle = toggle.disabled(true).opacity(0.55);
    } else {
        toggle = toggle.focusable(true).on_press(move |state: &mut S| {
            let next = !state.compose().plain_text;
            state.compose_mut().set_plain_text(next);
        });
    }
    toggle
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::MessageAttachment;
    fn draft_state(to: &str, subject: &str, body: &str) -> ComposeState {
        let mut s = ComposeState::new(); s.start_new();
        s.to.replace_text(to); s.subject.replace_text(subject); s.body.replace_text(body); s
    }
    #[test]
    fn new_composer_is_closed_until_started() {
        let mut s = ComposeState::new();
        assert!(!s.open);
        assert_eq!((s.mode, s.phase.clone()), (Mode::New, SendPhase::Editing));
        assert!(s.recipients().is_empty());
        s.start_new();
        assert!(s.open && s.to.text.is_empty() && s.subject.text.is_empty() && s.body.text.is_empty());
        assert_eq!(s.draft_status_label(), None);
    }
    #[test]
    fn recipients_parse_typed_lists_with_fields_and_validation() {
        let mut s = ComposeState::new();
        s.to.replace_text("Lina Haddad <lina@example.com>, bad");
        s.cc.replace_text("Omar Farouk <omar@example.org>");
        s.bcc.replace_text("secret@example.net");
        let list = s.recipients();
        assert_eq!(list.len(), 4);
        assert_eq!((list[0].name.as_str(), list[0].email.as_str(), list[0].field, list[0].invalid),
            ("Lina Haddad", "lina@example.com", Field::To, false));
        assert_eq!((list[1].email.as_str(), list[1].invalid, list[1].field), ("bad", true, Field::To));
        assert_eq!((list[2].field, list[3].field), (Field::Cc, Field::Bcc));
        assert!(s.has_invalid_recipient());
        assert_eq!(s.validate(), Err("“bad” is not a valid address.".to_string()));
    }
    #[test]
    fn reply_and_forward_modes_use_app_core_subject_prefixes() {
        let mut s = ComposeState::new();
        let reply = vec![Recipient::typed("Lina Haddad <lina@example.com>")];
        s.begin(Mode::Reply, "Flight change", &reply, "");
        assert!(s.open);
        assert_eq!((s.mode, s.subject.text.as_str()), (Mode::Reply, "Re: Flight change"));
        assert_eq!(s.to.text, "Lina Haddad <lina@example.com>");
        s.begin(Mode::ReplyAll, "Re: Flight change", &reply, "");
        assert_eq!(s.subject.text, "Re: Flight change");
        s.begin(Mode::Forward, "Flight change", &[], "");
        assert!(s.to.text.is_empty());
        assert_eq!(s.subject.text, "Fwd: Flight change");
    }
    #[test]
    fn send_without_recipients_reports_the_app_core_error() {
        let mut s = draft_state("", "Hi", "Hello");
        assert_eq!(s.send(), SendAction::Rejected);
        assert_eq!(s.error.as_deref(), Some("Add a recipient to send."));
        assert_eq!(s.phase, SendPhase::Editing);
        assert!(s.pending_checks.is_empty());
    }
    #[test]
    fn invalid_recipient_blocks_send_before_checks() {
        let mut s = draft_state("bad", "Hi", "Hello");
        assert_eq!(s.send(), SendAction::Rejected);
        assert_eq!(s.error.as_deref(), Some("“bad” is not a valid address."));
        assert_eq!(s.phase, SendPhase::Editing);
        assert!(s.pending_checks.is_empty());
    }
    #[test]
    fn send_checks_use_shared_rules_for_subject_and_attachment_mention() {
        let mut s = draft_state("lina@example.com", "", "See attached.");
        assert_eq!(s.send(), SendAction::NeedsConfirmation);
        assert_eq!(s.phase, SendPhase::Checking);
        assert_eq!(s.pending_checks, vec![
            "Your text mentions a file, but nothing is attached.".to_string(),
            "This message has no subject.".to_string(),
        ]);
        assert!(s.add_attachment_placeholder("report.pdf"));
        s.subject.replace_text("Report");
        s.edited();
        assert_eq!(s.phase, SendPhase::Editing);
        assert!(s.pending_checks.is_empty());
        assert_eq!(s.send(), SendAction::UndoStarted);
        assert_eq!(s.phase, SendPhase::Undoable);
    }
    #[test]
    fn confirm_send_anyway_starts_undo_window_after_checks() {
        let mut s = draft_state("lina@example.com", "", "Hello");
        assert_eq!(s.send(), SendAction::NeedsConfirmation);
        assert!(s.confirm_send_anyway());
        assert_eq!((s.phase.clone(), s.undo_left_ms), (SendPhase::Undoable, UNDO_WINDOW_MS));
        assert!(s.pending_checks.is_empty() && s.sent_snapshot.is_some());
        assert!(!s.confirm_send_anyway());
    }
    #[test]
    fn undo_restores_the_draft_and_returns_to_editing() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello Lina");
        assert!(s.add_attachment_placeholder("plan.pdf"));
        assert_eq!(s.send(), SendAction::UndoStarted);
        assert!(s.is_locked());
        assert!(s.undo_send());
        assert_eq!((s.phase.clone(), s.is_locked()), (SendPhase::Editing, false));
        assert_eq!((s.to.text.as_str(), s.subject.text.as_str(), s.body.text.as_str()),
            ("lina@example.com", "Plan", "Hello Lina"));
        assert_eq!((s.attachments.len(), s.notice.as_deref()), (1, Some("Send undone")));
        assert!(s.sent_snapshot.is_none());
        assert!(!s.undo_send());
    }
    #[test]
    fn undo_window_ticks_into_sending_and_finishes() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        assert_eq!(s.send(), SendAction::UndoStarted);
        assert_eq!(s.undo_seconds(), 5);
        s.tick(1_200);
        assert_eq!((s.phase.clone(), s.undo_left_ms, s.undo_seconds()), (SendPhase::Undoable, 3_800, 4));
        s.tick(3_800);
        assert_eq!((s.phase.clone(), s.undo_left_ms), (SendPhase::Sending, 0));
        assert!(!s.undo_send());
        assert!(s.finish_send(Ok(())));
        assert_eq!((s.phase.clone(), s.notice.as_deref()), (SendPhase::Sent, Some("Message sent")));
        s.done();
        assert!(!s.open && s.to.text.is_empty() && s.subject.text.is_empty());
        assert_eq!(s.phase, SendPhase::Editing);
    }
    #[test]
    fn failed_send_reports_error_and_retry_reenters_undo() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        assert_eq!(s.send(), SendAction::UndoStarted);
        s.tick(UNDO_WINDOW_MS);
        assert_eq!(s.phase, SendPhase::Sending);
        assert!(s.finish_send(Err("Mailbox could not send the message.".into())));
        assert_eq!((s.phase.clone(), s.error.as_deref()),
            (SendPhase::Failed("Mailbox could not send the message.".into()),
             Some("Mailbox could not send the message.")));
        assert_eq!(s.retry(), SendAction::UndoStarted);
        assert_eq!((s.phase.clone(), s.error.is_none()), (SendPhase::Undoable, true));
    }
    #[test]
    fn draft_merge_keeps_typed_fields_and_dedupes_recipients() {
        let mut s = draft_state("lina@example.com", "My subject", "");
        let draft = DraftSnapshot {
            to: "Lina Haddad <lina@example.com>, omar@example.org".into(),
            cc: "cc@example.net".into(), bcc: String::new(),
            subject: "Saved subject".into(), body: "Saved body".into(),
            attachments: vec![Attachment::placeholder("plan.pdf"), Attachment::placeholder("notes.txt")],
            ..DraftSnapshot::default()
        };
        assert!(s.merge_draft(&draft));
        assert_eq!((s.to.text.as_str(), s.cc.text.as_str()), ("lina@example.com, omar@example.org", "cc@example.net"));
        assert_eq!((s.subject.text.as_str(), s.body.text.as_str()), ("My subject", "Saved body"));
        assert_eq!((s.attachments.len(), s.attachments[0].state), (2, AttachmentState::Placeholder));
        assert!(!s.merge_draft(&draft));
        let second = DraftSnapshot {
            subject: "Other".into(), body: "Other body".into(),
            attachments: vec![Attachment::placeholder("PLAN.PDF")],
            ..DraftSnapshot::default()
        };
        assert!(!s.merge_draft(&second));
        assert_eq!((s.subject.text.as_str(), s.body.text.as_str()), ("My subject", "Saved body"));
        assert_eq!(s.attachments.len(), 2);
    }
    #[test]
    fn attachment_placeholders_are_deduped_and_removable() {
        let mut s = ComposeState::new();
        s.start_new();
        assert!(s.add_attachment_placeholder("report.pdf"));
        assert!(!s.add_attachment_placeholder("REPORT.pdf"));
        assert!(!s.add_attachment_placeholder("   "));
        assert_eq!((s.attachments.len(), s.attachments[0].state), (1, AttachmentState::Placeholder));
        assert_eq!(s.attachments[0].state_label(), "Downloading");
        assert!(s.set_attachment_state("report.pdf", AttachmentState::Ready));
        assert_eq!(s.attachments[0].state_label(), "Ready");
        assert!(s.remove_attachment(0));
        assert!(!s.remove_attachment(0));
        assert!(s.attachments.is_empty());
    }
    #[test]
    fn plain_text_mode_and_draft_status_flow_into_state() {
        let mut s = draft_state("lina@example.com", "Plan", "Plain body");
        s.set_plain_text(true);
        let request = s.request();
        assert!(request.plain);
        assert_eq!((request.text.as_str(), request.kind, request.message, request.recipients.len()),
            ("Plain body", Kind::New, -1, 1));
        assert_eq!(s.draft_status_label(), None);
        s.start_draft_save();
        assert_eq!(s.draft_status_label(), Some("Saving draft"));
        s.finish_draft_save(false);
        assert_eq!(s.draft_status_label(), Some("Draft not saved"));
        s.save_draft_placeholder();
        assert_eq!(s.draft_status_label(), Some("Draft saved"));
        assert!(s.draft_id.is_some());
        s.edited();
        assert_eq!(s.draft_status_label(), None);
    }

    #[test]
    fn format_marks_and_blocks_apply_and_remove_on_selection() {
        use rune::edit::{Block, Mark};
        let mut s = draft_state("lina@example.com", "Plan", "Hello world");
        s.body.set_selection(0, 5);
        assert!(s.format_bold());
        assert!(s.has_active_mark(&Mark::Bold));
        assert_eq!(s.body.text, "Hello world");
        assert!(s.format_bold());
        assert!(!s.has_active_mark(&Mark::Bold));
        s.body.set_selection(6, 11);
        assert!(s.format_italic());
        assert!(s.has_active_mark(&Mark::Italic));
        assert!(s.format_underline());
        assert!(s.has_active_mark(&Mark::Underline));
        assert!(s.format_strikethrough());
        assert!(s.has_active_mark(&Mark::Strike));
        assert!(s.format_code());
        assert!(s.has_active_mark(&Mark::Code));
        assert!(s.clear_formatting());
        assert!(!s.has_active_mark(&Mark::Italic));
        assert!(!s.has_formatting());
        s.body.set_caret(0);
        assert!(s.toggle_bulleted_list());
        assert_eq!(s.active_block(), Block::Bullet(0));
        assert!(s.toggle_bulleted_list());
        assert_eq!(s.active_block(), Block::Paragraph);
        assert!(s.toggle_numbered_list());
        assert_eq!(s.active_block(), Block::Numbered(0));
        assert!(s.toggle_quote());
        assert_eq!(s.active_block(), Block::Quote);
        s.body.replace_text("plain");
        assert_eq!(s.active_block(), Block::Paragraph);
        assert!(s.toggle_quote());
        assert_eq!(s.active_block(), Block::Quote);
        assert!(s.toggle_quote());
        assert_eq!(s.active_block(), Block::Paragraph);
    }

    #[test]
    fn link_prompt_and_snippet_picker_modify_body_state() {
        let mut s = draft_state("lina@example.com", "Plan", "Visit site");
        s.body.set_selection(6, 10);
        assert!(s.open_link_prompt());
        assert_eq!(s.prompt, Some(crate::compose::ComposePrompt::Link));
        s.link_input.replace_text("https://example.com");
        assert!(s.submit_link_prompt());
        assert!(s.has_active_mark(&rune::edit::Mark::Link(String::new())));
        assert_eq!(s.prompt, None);
        assert!(s.apply_link(""));
        assert!(!s.has_active_mark(&rune::edit::Mark::Link(String::new())));
        assert!(s.open_snippet_picker());
        assert!(s.insert_snippet(0));
        assert!(s.body.text.contains("{first_name}"));
        assert_eq!(s.prompt, None);
    }

    #[test]
    fn plain_switch_strips_markdown_and_rich_marks_with_notice() {
        let mut s = draft_state(
            "lina@example.com",
            "Plan",
            "This is **bold** and *italic* and `code`\n> quote\n- item\n[link](https://example.com)",
        );
        s.body.set_selection(0, 4);
        assert!(s.format_bold());
        assert!(s.has_formatting());
        assert_eq!(
            crate::compose::strip_markdown_markers(
                "This is **bold** and *italic* and `code`\n> quote\n- item\n1. one\n[link](https://example.com)"
            ),
            "This is bold and italic and code\nquote\nitem\none\nlink"
        );
        s.set_plain_text(true);
        assert!(s.plain_text);
        assert!(!s.has_formatting());
        assert!(!s.body.text.contains("**"));
        assert!(s.body.text.contains("link"));
        assert_eq!(s.notice.as_deref(), Some("Formatting removed for plain text"));
        assert!(s.request().html.is_none());
        s.set_plain_text(false);
        assert!(!s.plain_text);
    }

    #[test]
    fn recipient_removal_rewrites_the_right_field() {
        let mut s = draft_state(
            "Lina Haddad <lina@example.com>, omar@example.org",
            "Plan",
            "Hello",
        );
        s.cc.replace_text("cc@example.net");
        assert!(s.remove_recipient(Field::To, 0));
        assert_eq!(s.to.text, "omar@example.org");
        assert_eq!(s.recipients().len(), 2);
        assert!(!s.remove_recipient(Field::To, 4));
        assert!(s.remove_recipient(Field::Cc, 0));
        assert!(s.cc.text.is_empty());
        assert_eq!(s.recipients().len(), 1);
    }

    #[test]
    fn send_later_and_archive_reach_request_and_state() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        let now = 1_000_000;
        assert_eq!(crate::compose::SendLaterPreset::InOneHour.at(now), now + 3_600);
        assert_eq!(crate::compose::SendLaterPreset::ThisEvening.at(0), 18 * 3_600);
        assert_eq!(
            crate::compose::SendLaterPreset::TomorrowMorning.at(0),
            86_400 + 8 * 3_600
        );
        assert!(s.open_send_later_picker());
        assert!(s.send_later_open);
        assert!(s.pick_send_later(crate::compose::SendLaterPreset::InOneHour, now));
        assert_eq!(s.send_later_at, Some(now + 3_600));
        assert_eq!(s.request().at, Some(now + 3_600));
        assert!(!s.send_later_open);
        assert!(s.open_send_menu());
        assert!(s.send_menu_open);
        assert!(s.toggle_send_and_archive());
        assert!(s.send_and_archive());
        assert!(!s.send_menu_open);
        assert!(s.clear_send_later());
        assert_eq!(s.request().at, None);
        assert!(!s.clear_send_later());
    }

    #[test]
    fn internal_domains_control_external_recipient_warnings() {
        let mut s = draft_state(
            "lina@example.com, omar@partner.org",
            "Plan",
            "Hello",
        );
        assert!(s.external_recipients().is_empty());
        s.set_internal_domains(vec![
            "@Example.COM".into(),
            "example.org".into(),
            "EXAMPLE.COM".into(),
        ]);
        assert_eq!(
            s.internal_domains,
            vec!["example.com".to_string(), "example.org".to_string()]
        );
        let external = s.external_recipients();
        assert_eq!(external.len(), 1);
        assert_eq!(external[0].email, "omar@partner.org");
    }

    #[test]
    fn cycling_senders_updates_account_and_request_from() {
        let senders = vec![
            crate::compose::ComposeSender {
                account: 7,
                name: "Work".into(),
                address: "me@example.com".into(),
                tone: 1,
            },
            crate::compose::ComposeSender {
                account: 7,
                name: "Work alias".into(),
                address: "alias@example.com".into(),
                tone: 1,
            },
        ];
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        s.account = 7;
        assert!(s.cycle_sender(&senders));
        assert_eq!(s.sender_index, 1);
        assert_eq!(s.from_address.as_deref(), Some("alias@example.com"));
        assert_eq!(s.request().from.as_deref(), Some("alias@example.com"));
        assert!(s.cycle_sender(&senders));
        assert_eq!(s.sender_index, 0);
        assert_eq!(s.request().from.as_deref(), Some("me@example.com"));
        assert!(!s.cycle_sender(&[]));
    }

    #[test]
    fn signature_toggle_retry_and_host_callbacks_change_state() {
        struct TestHost {
            state: ComposeState,
            popped: bool,
            closed: bool,
            finished: bool,
        }
        impl crate::compose::ComposeHost for TestHost {
            fn compose(&self) -> &ComposeState {
                &self.state
            }
            fn compose_mut(&mut self) -> &mut ComposeState {
                &mut self.state
            }
            fn close_compose_dialog(&mut self) {
                self.closed = true;
                self.state.close();
            }
            fn done_compose_dialog(&mut self) {
                self.finished = true;
                self.state.done();
            }
            fn compose_pop_out(&mut self) {
                self.popped = true;
            }
        }
        let mut host = TestHost {
            state: draft_state("lina@example.com", "Plan", "Hello"),
            popped: false,
            closed: false,
            finished: false,
        };
        host.compose_pop_out();
        assert!(host.popped);
        assert!(host.state.signature_visible);
        assert!(!host.state.signature_placeholder_present());
        assert!(host.state.toggle_signature());
        assert!(!host.state.signature_visible);
        assert!(!host.state.signature_placeholder_present());
        assert!(host.state.set_signature_stored(Some(serde_json::json!({
            "html": "<p>Sam</p>", "forNew": true, "forReplies": true, "aboveQuote": true
        }))));
        assert!(host.state.toggle_signature());
        assert!(host.state.signature_visible);
        assert!(host.state.signature_placeholder_present());
        assert!(host.state.request().signature.is_some());
        assert!(host.state.toggle_signature());
        assert!(!host.state.signature_placeholder_present());
        assert_eq!(host.state.send(), SendAction::UndoStarted);
        host.state.tick(UNDO_WINDOW_MS);
        assert!(host.state.finish_send(Err("Mailbox could not send.".into())));
        assert_eq!(host.state.retry(), SendAction::UndoStarted);
        assert_eq!(host.state.phase, SendPhase::Undoable);
        host.close_compose_dialog();
        assert!(host.closed && !host.state.open);
        host.done_compose_dialog();
        assert!(host.finished);
        assert_eq!(host.state.phase, SendPhase::Editing);
    }

    fn original_message() -> Message {
        Message {
            id: "7".into(),
            from: "Lina Haddad".into(),
            email: "lina@example.com".into(),
            time: String::new(),
            body: "Can you come?".into(),
            attachments: vec![MessageAttachment {
                name: "plan.pdf".into(),
                size: "17 B".into(),
                kind: "PDF".into(),
                mime: "application/pdf".into(),
                size_bytes: 17,
                part: "2".into(),
            }],
            html_available: false,
            remote_images: false,
            html: None,
            account: 1,
            to: vec![
                Address { name: None, email: "me@example.com".into() },
                Address { name: Some("Omar Farouk".into()), email: "omar@example.org".into() },
            ],
            cc: vec![Address { name: Some("Sara Nabil".into()), email: "sara@example.net".into() }],
            bcc: vec![],
            reply_to: vec![],
            message_id: Some("m2@example.com".into()),
            in_reply_to: Some("m1@example.com".into()),
            references: vec!["m1@example.com".into()],
            list_post: Some("team@lists.example.org".into()),
            date: 1_794_303_660,
        }
    }

    #[test]
    fn reply_modes_use_app_core_recipients_and_quote() {
        let original = ComposeOriginal::from_message(1, Some(9), "Flight change", &original_message());
        let own = vec!["me@example.com".to_string()];
        let mut reply = ComposeState::new();
        assert!(reply.open_reply(original.clone(), &own));
        assert_eq!(reply.mode, Mode::Reply);
        assert_eq!(reply.subject.text, "Re: Flight change");
        assert_eq!(reply.to.text, "Lina Haddad <lina@example.com>");
        assert!(reply.cc.text.is_empty());
        assert_eq!(reply.original_message, 7);
        assert_eq!(reply.thread_id, Some(9));
        let request = reply.request();
        let original_ref = reply.original.as_ref().unwrap();
        let body = request.body(Some((&original_ref.meta, &original_ref.body)), 0);
        assert!(body.text.contains("On Tue, 10 Nov 2026 at 09:41, Lina Haddad <lina@example.com> wrote:"));
        assert!(body.text.contains("> Can you come?"));
        assert!(body.html.unwrap().contains("<blockquote"));
        let draft = request
            .draft(Some((&original_ref.meta, &original_ref.body)), 0)
            .unwrap();
        assert_eq!(draft.in_reply_to.as_deref(), Some("m2@example.com"));
        assert_eq!(
            draft.references,
            vec!["m1@example.com".to_string(), "m2@example.com".to_string()]
        );

        let mut all = ComposeState::new();
        assert!(all.open_reply_all(original.clone(), &own));
        assert_eq!(all.mode, Mode::ReplyAll);
        assert!(all.to.text.contains("Lina Haddad <lina@example.com>"));
        assert!(all.to.text.contains("team@lists.example.org"));
        assert!(all.cc.text.contains("Omar Farouk"));
        assert!(all.cc.text.contains("Sara Nabil"));
        assert!(!all.recipients().iter().any(|recipient| recipient.email == "me@example.com"));

        let mut list = ComposeState::new();
        assert!(list.open_reply_list(original.clone(), &own));
        assert_eq!(list.to.text, "team@lists.example.org");
        assert!(list.cc.text.is_empty());

        let mut forward = ComposeState::new();
        assert!(forward.open_forward(original, &own));
        assert_eq!(forward.mode, Mode::Forward);
        assert_eq!(forward.subject.text, "Fwd: Flight change");
        assert!(forward.to.text.is_empty());
        assert_eq!(forward.attachments.len(), 1);
        assert_eq!(forward.attachments[0].name, "plan.pdf");
        let forward_request = forward.request();
        let forward_original = forward.original.as_ref().unwrap();
        let body = forward_request.body(Some((&forward_original.meta, &forward_original.body)), 0);
        assert!(body.text.contains("---------- Forwarded message ----------"));
        assert!(body.text.contains("From: Lina Haddad <lina@example.com>"));
        assert!(body.text.contains("Can you come?"));
    }

    #[test]
    fn rich_marks_and_blocks_become_real_html_and_text() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello world");
        s.body.set_selection(0, 5);
        assert!(s.format_bold());
        s.body.set_caret(0);
        assert!(s.toggle_quote());
        let request = s.request();
        assert!(!request.plain);
        let html = request.html.clone().expect("rich html");
        assert!(html.contains("Hello") && html.contains("blockquote"));
        let draft = request.draft(None, 0).unwrap();
        let html = draft.html.expect("mail html");
        assert!(html.contains("<b>Hello</b>"), "{html}");
        assert!(html.contains("<blockquote"), "{html}");
        assert_eq!(draft.text, "> Hello world\n");
    }

    #[test]
    fn snippets_fill_variables_from_recipient_and_sender() {
        let mut s = draft_state("Lina Haddad <lina@example.com>", "", "");
        s.set_sender_identity("Sam Carter", Some("sam@example.com"));
        s.set_snippets(&[crate::settings::Snippet::new(
            "Greeting",
            "Re: {first_name}",
            "Hi {first_name} from {my_name} on {date}",
        )]);
        assert!(s.insert_snippet(0));
        assert!(s.body.text.starts_with("Hi Lina from Sam Carter on "), "{}", s.body.text);
        assert_eq!(s.subject.text, "Re: Lina");
        assert!(s.snippets.len() == 1 && s.snippets[0].label == "Greeting");
    }

    #[test]
    fn attachments_validate_size_and_gmail_extensions() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        assert!(s.attach_bytes("report.pdf", None, b"%PDF-1.4".to_vec()));
        let attachment = &s.attachments[0];
        assert_eq!((attachment.kind.as_str(), attachment.state), ("PDF", AttachmentState::Ready));
        assert_eq!(attachment.mime_type, "application/pdf");
        assert!(attachment.size_label().ends_with(" B"));
        assert!(!s.attach_bytes("REPORT.pdf", None, b"x".to_vec()));
        assert!(s.attachment_error().is_none());
        s.set_send_limit_bytes(4);
        assert!(s.validate().unwrap_err().contains("too large"));
        s.set_send_limit_bytes(25_000_000);
        s.set_gmail_account(true);
        assert!(s.attach_bytes("setup.exe", None, b"MZ".to_vec()));
        assert!(s.validate().unwrap_err().contains("Gmail blocks"));
        assert!(s.remove_attachment(1));
        assert!(s.save_attachment_to(0, &std::env::temp_dir().join("mailbox-compose-test.pdf")).is_ok());
        let _ = std::fs::remove_file(std::env::temp_dir().join("mailbox-compose-test.pdf"));
    }

    #[test]
    fn draft_round_trips_html_signature_and_attachments() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello world");
        s.body.set_selection(0, 5);
        assert!(s.format_bold());
        s.from_address = Some("alias@example.com".into());
        s.set_signature_stored(Some(serde_json::json!({
            "html": "<p><b>Sam</b></p><p>Mailbox</p>",
            "forNew": true, "forReplies": true, "aboveQuote": true
        })));
        assert!(s.attach_bytes("report.pdf", Some("application/pdf"), b"%PDF-1.4".to_vec()));
        s.body.set_caret(s.body.text.len());
        assert!(s.attach_inline_image("logo.png", None, vec![0x89, b'P', b'N', b'G'], Some("logo@test".into())).is_some());
        s.draft_revision = 4;
        s.draft_updated = 1234;
        s.thread_id = Some(9);
        s.send_later_at = Some(5_000);
        let input = s.to_draft_input();
        assert_eq!(input.kind, "new");
        assert!(input.html.as_deref().unwrap().contains("Hello"));
        assert!(input.signature.is_some());
        assert_eq!(input.attachments.len(), 2);
        assert_eq!(input.inline_files.len(), 1);
        assert_eq!((input.revision, input.updated, input.thread_id), (4, 1234, Some(9)));

        let mut restored = ComposeState::new();
        assert!(restored.restore_draft(&input));
        assert_eq!(restored.to.text, "lina@example.com");
        assert!(restored.body.text.starts_with("Hello world"), "{}", restored.body.text);
        assert!(restored.body.to_html().contains("Hello"));
        assert!(restored.has_formatting());
        assert_eq!(restored.from_address.as_deref(), Some("alias@example.com"));
        assert_eq!(restored.signature_text, "Sam\nMailbox");
        assert!(restored.signature_visible);
        assert_eq!(restored.draft_revision, 4);
        assert_eq!(restored.draft_updated, 1234);
        assert_eq!(restored.thread_id, Some(9));
        assert_eq!(restored.send_later_at, Some(5_000));
        assert_eq!(restored.attachments.len(), 1);
        assert_eq!(restored.attachments[0].bytes, b"%PDF-1.4");
        assert_eq!(restored.inline_images.len(), 1);
        assert_eq!(restored.inline_images[0].content_id, "logo@test");
        assert_eq!(restored.request().inline_files.len(), 1);
    }

    #[test]
    fn undo_window_uses_the_settings_value() {
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        s.set_undo_window_seconds(8);
        assert_eq!(s.send(), SendAction::UndoStarted);
        assert_eq!(s.undo_left_ms, 8_000);
        assert_eq!(s.undo_seconds(), 8);
        s.tick(1_000);
        assert_eq!(s.undo_left_ms, 7_000);
    }

    #[test]
    fn accepting_a_contact_suggestion_completes_the_recipient() {
        let contacts = Contacts::new(
            &[mailbox_store::Correspondent {
                email: "alice@example.com".into(),
                name: "Alice Ng".into(),
                sent: 2,
                last_sent: 10,
                sent_weight: 2.0,
                received: 1,
                last_received: 5,
                received_weight: 1.0,
            }],
            &[],
            &[],
        );
        let person = contacts.suggest("ali", &[], 1)[0].clone();
        let mut s = ComposeState::new();
        s.accept_suggestion(Field::To, &person);
        assert_eq!(s.to.text, "Alice Ng <alice@example.com>, ");
        assert_eq!(s.recipients().len(), 1);
        assert_eq!(s.recipients()[0].email, "alice@example.com");
        assert_eq!(active_query(&s.to.text), "");
    }

    #[test]
    fn signature_position_follows_mode_and_stored_switches() {
        let stored = serde_json::json!({
            "html": "<p><b>Sam</b></p>",
            "forNew": true, "forReplies": true, "aboveQuote": false
        });
        let mut s = draft_state("lina@example.com", "Plan", "Hello");
        s.mode = Mode::Reply;
        assert!(s.set_signature_stored(Some(stored)));
        let signature = s.request().signature.unwrap();
        assert!(signature.below);
        assert!(signature.stored.is_some());
        assert_eq!(s.signature_text, "Sam");
        assert!(s.toggle_signature());
        assert!(s.request().signature.is_none());
        assert!(s.toggle_signature());
        assert!(s.request().signature.is_some());
    }
}
