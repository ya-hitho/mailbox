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

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use mailbox_app_core::compose::checks::{self, Check};
use mailbox_app_core::compose::{forward_subject, reply_subject, Field, Kind, Recipient, Request};
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, typography, Palette};
use rune::edit::{Block, Mark};
use rune::{col, el, row, spacer, text, Color, El, Key, KeyEvent, TextEdit, Tx};

/// How long the send stays undoable before the sending state starts.
pub const UNDO_WINDOW_MS: u64 = 5_000;
/// Maximum number of placeholder attachment chips.
pub const MAX_ATTACHMENTS: usize = 8;
/// Placeholder the signature toggle puts at the end of the body.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnippetChoice {
    pub id: &'static str,
    pub label: &'static str,
    pub text: &'static str,
}

pub const SNIPPET_CHOICES: &[SnippetChoice] = &[
    SnippetChoice {
        id: "follow_up",
        label: "Follow up",
        text: "Hi {first_name},\n\n",
    },
    SnippetChoice {
        id: "meeting",
        label: "Meeting time",
        text: "Hi {first_name},\n\nWhen can we meet?",
    },
    SnippetChoice {
        id: "sign_off",
        label: "Sign off",
        text: "\n\nThanks,\n{my_name}",
    },
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { New, Reply, ReplyAll, Forward }
impl Mode {
    pub fn kind(self) -> Kind {
        match self {
            Self::New => Kind::New, Self::Reply => Kind::Reply,
            Self::ReplyAll => Kind::ReplyAll, Self::Forward => Kind::Forward,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::New => "New message", Self::Reply => "Reply",
            Self::ReplyAll => "Reply all", Self::Forward => "Forward",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::New => "pencil", Self::Reply | Self::ReplyAll => "reply",
            Self::Forward => "forward",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentState { Ready, Placeholder, Failed }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub state: AttachmentState,
}
impl Attachment {
    pub fn placeholder(name: &str) -> Self {
        Self { name: name.to_string(), state: AttachmentState::Placeholder }
    }
    pub fn state_label(&self) -> &'static str {
        match self.state {
            AttachmentState::Ready => "Ready", AttachmentState::Placeholder => "Downloading",
            AttachmentState::Failed => "Unavailable",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DraftSnapshot {
    pub to: String, pub cc: String, pub bcc: String,
    pub subject: String, pub body: String, pub attachments: Vec<Attachment>,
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
}
impl Default for ComposeState { fn default() -> Self { Self::new() } }
impl ComposeState {
    pub fn new() -> Self {
        Self {
            open: false, mode: Mode::New, account: 1,
            to: TextEdit::new(""), cc: TextEdit::new(""), bcc: TextEdit::new(""),
            subject: TextEdit::new(""), body: TextEdit::new("").rich(),
            plain_text: false, show_cc: false, show_bcc: false,
            attachments: Vec::new(), original_message: -1, in_bcc: false,
            internal_domains: Vec::new(), phase: SendPhase::Editing, undo_left_ms: 0,
            pending_checks: Vec::new(), error: None, notice: None, draft_id: None,
            draft_status: DraftStatus::None, sent_snapshot: None,
            send_later_at: None, send_and_archive: false, send_menu_open: false,
            send_later_open: false, prompt: None, link_input: TextEdit::new(""),
            signature_visible: true, sender_index: 0, from_address: None,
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
            Mode::Reply | Mode::ReplyAll => reply_subject(original_subject),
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
        Ok(())
    }
    pub fn request(&self) -> Request {
        let html = if self.plain_text || !self.has_formatting() {
            None
        } else {
            let html = self.body.to_html();
            (!html.trim().is_empty()).then_some(html)
        };
        Request {
            kind: self.mode.kind(), account: self.account, recipients: self.recipients(),
            subject: self.subject.text.clone(), text: self.body.text.clone(),
            html, plain: self.plain_text,
            message: if self.mode == Mode::New { -1 } else { self.original_message },
            at: self.send_later_at, from: self.from_address.clone(),
            signature: None, quote_in_text: false, inline_files: Vec::new(),
        }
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
        self.edited();
        true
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
        let Some(choice) = SNIPPET_CHOICES.get(index) else {
            return false;
        };
        if !self.insert_snippet_placeholder(choice.text) {
            return false;
        }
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
            remove_signature_placeholder(&mut self.body);
            self.edited();
            self.notice = Some("Signature removed".into());
        } else {
            self.signature_visible = true;
            insert_signature_placeholder(&mut self.body);
            self.edited();
            self.notice = Some("Signature added".into());
        }
        true
    }

    pub fn signature_placeholder_present(&self) -> bool {
        self.body.text.contains(SIGNATURE_PLACEHOLDER)
    }

    /// Shared pre-send checks from `mailbox_app_core::compose::checks`.
    pub fn problems(&self) -> Vec<String> {
        checks::problems(&Check {
            request: self.request(), files: self.attachments.len(),
            in_bcc: self.in_bcc && self.mode == Mode::ReplyAll,
            internal: self.internal_domains.clone(),
        })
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
        self.undo_left_ms = UNDO_WINDOW_MS;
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
    pub fn set_attachment_state(&mut self, name: &str, state: AttachmentState) -> bool {
        match self.attachments.iter_mut().find(|a| a.name.eq_ignore_ascii_case(name)) {
            Some(attachment) => { attachment.state = state; true }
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
    }
    pub fn draft_snapshot(&self) -> DraftSnapshot {
        DraftSnapshot {
            to: self.to.text.clone(), cc: self.cc.text.clone(), bcc: self.bcc.text.clone(),
            subject: self.subject.text.clone(), body: self.body.text.clone(),
            attachments: self.attachments.clone(),
        }
    }
    pub fn restore_snapshot(&mut self, snapshot: &DraftSnapshot) {
        set_edit(&mut self.to, &snapshot.to);
        set_edit(&mut self.cc, &snapshot.cc);
        set_edit(&mut self.bcc, &snapshot.bcc);
        set_edit(&mut self.subject, &snapshot.subject);
        set_edit(&mut self.body, &snapshot.body);
        self.attachments = snapshot.attachments.clone();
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
            self.body.replace_text(draft.body.clone());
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
fn insert_signature_placeholder(edit: &mut TextEdit) {
    if edit.text.contains(SIGNATURE_PLACEHOLDER) {
        return;
    }
    let len = edit.text.len();
    let prefix = if edit.text.is_empty() || edit.text.ends_with("\n\n") {
        ""
    } else if edit.text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    edit.set_caret(len);
    edit.insert(&format!("{prefix}{SIGNATURE_PLACEHOLDER}"));
}
fn remove_signature_placeholder(edit: &mut TextEdit) {
    let Some(pos) = edit.text.find(SIGNATURE_PLACEHOLDER) else {
        return;
    };
    let mut start = pos;
    if edit.text[..pos].ends_with("\n\n") {
        start -= 2;
    } else if edit.text[..pos].ends_with('\n') {
        start -= 1;
    }
    let end = pos + SIGNATURE_PLACEHOLDER.len();
    edit.set_selection(start, end);
    edit.insert("");
    edit.set_caret(start.min(edit.text.len()));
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
    if s.show_cc || !s.cc.text.is_empty() {
        let cc_recipients = parse_field(&s.cc.text, Field::Cc);
        form = form.child(recipient_row::<S>(
            ctx, "Cc", "compose-cc-row", field_key(Field::Cc), &s.cc, &cc_recipients,
            has_invalid_in(&s.cc.text), &s.internal_domains, locked,
            move |state: &mut S| &mut state.compose_mut().cc,
        ));
    }
    if s.show_bcc || !s.bcc.text.is_empty() {
        let bcc_recipients = parse_field(&s.bcc.text, Field::Bcc);
        form = form.child(recipient_row::<S>(
            ctx, "Bcc", "compose-bcc-row", field_key(Field::Bcc), &s.bcc, &bcc_recipients,
            has_invalid_in(&s.bcc.text), &s.internal_domains, locked,
            move |state: &mut S| &mut state.compose_mut().bcc,
        ));
    }
    form = form
        .child(labeled_field::<S>(ctx, "Subject", "compose-subject", "", &s.subject, false, locked,
            move |state: &mut S| &mut state.compose_mut().subject))
        .child(body_field::<S>(ctx, &s.body, locked));
    if s.signature_visible {
        form = form.child(signature_block(ctx, s.signature_placeholder_present()));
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
        Some(prompt_panel::<S>(ctx, prompt, &s.link_input))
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

fn signature_block(ctx: ComposeContext<'_>, inserted: bool) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let label = if inserted {
        "Signature placeholder in body"
    } else {
        "Signature"
    };
    col()
        .key("compose-signature-block")
        .w_full().px(metrics::space::S6).pb(metrics::space::S3).gap(metrics::space::S1)
        .child(
            row().gap(metrics::space::S2).center_y()
                .child(icons::icon("pencil", 14.0, p.fg_subtle()))
                .child(text(label.to_string())
                    .font(typography::style("text-caption", scale)).color(p.fg_subtle())),
        )
        .child(
            text(SIGNATURE_PLACEHOLDER.replace('\n', " · "))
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
            for (index, choice) in SNIPPET_CHOICES.iter().enumerate() {
                list = list.child(
                    row()
                        .key(format!("compose-snippet-{}", choice.id))
                        .w_full().h(36.0).px(metrics::space::S3).gap(metrics::space::S2)
                        .radius(metrics::radius::SM).center_y()
                        .role(a11y::BUTTON).label(choice.label)
                        .focusable(true).focus_ring(2.0, 2.0, p.focus_color())
                        .hover_fill(p.surface_hover()).press_fill(p.surface_pressed())
                        .on_press(move |state: &mut S| { state.compose_mut().insert_snippet(index); })
                        .child(text(choice.label.to_string())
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
fn body_field<S: ComposeHost>(ctx: ComposeContext<'_>, edit: &TextEdit, locked: bool) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let input = rune::text_input(edit, typography::style("text-body", scale))
        .key("compose-body").label("Message body").role(a11y::TEXTBOX)
        .grow(1.0).min_h(150.0).color(p.fg())
        .placeholder("Write your message", p.fg_subtle()).read_only(locked)
        .return_inserts_newline(true)
        .on_edit(move |state: &mut S| &mut state.compose_mut().body)
        .on_input_change(move |state: &mut S, _| state.compose_mut().edited())
        .on_submit(move |state: &mut S, _| { let _ = state.compose_mut().send(); });
    col().key("compose-body-wrap").w_full().min_h(190.0).px(metrics::space::S6)
        .py(metrics::space::S4).gap(metrics::space::S1).child(input)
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
                move |state: &mut S| { state.compose_mut().add_next_placeholder(); },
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
    let status = attachment.state_label();
    let status_color = match attachment.state {
        AttachmentState::Ready => p.fg_muted(), AttachmentState::Placeholder => p.warning(),
        AttachmentState::Failed => p.danger(),
    };
    let mut chip = row()
        .key(format!("compose-attachment-{index}")).h(28.0).px(metrics::space::S2)
        .gap(metrics::space::S1).radius(metrics::radius::SM).center_y()
        .fill(p.surface())
        .border(1.0, if attachment.state == AttachmentState::Failed { p.danger() } else { p.line_strong() })
        .role(a11y::LIST_ITEM).label(format!("{}. {status}", attachment.name))
        .child(icons::icon("paperclip", 14.0, p.fg_muted()))
        .child(text(attachment.name.clone()).font(typography::style("text-caption", scale)).color(p.fg()).truncate())
        .child(text(status.to_string()).font(typography::style("text-caption", scale)).color(status_color));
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
                    move |state: &mut S| { state.compose_mut().add_next_placeholder(); },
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
                    move |state: &mut S| state.done_compose_dialog(),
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
        assert!(host.state.toggle_signature());
        assert!(host.state.signature_visible);
        assert!(host.state.signature_placeholder_present());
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
}
