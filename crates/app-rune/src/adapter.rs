//! Toolkit-free mail data facade for the Phase 3 shell.
//!
//! The real adapter connects to `mailbox-app-core` + `mailbox-store` + the mail service
//! (view model snapshots and typed commands, ADR 0032 section "Application architecture").
//! This demo adapter gives the shell real shapes without touching a profile or network.

use mailbox_app_core::compose::{InlineFile, Kind, Recipient, SignatureUse};
use mailbox_core::contract::model::{Address, DraftAttachment};

#[derive(Clone, Debug)]
pub struct FolderItem {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub count: Option<usize>,
    pub new: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct AccountSummary {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub tone: u8,
    pub icon: String,
}

#[derive(Clone, Debug)]
pub struct ThreadSummary {
    pub id: String,
    pub sender: String,
    pub subject: String,
    pub snippet: String,
    pub time: String,
    pub account_id: i64,
    pub account_tone: u8,
    pub unread: bool,
    pub starred: bool,
    pub attachment: bool,
    pub message_count: usize,
    pub automated: bool,
}

#[derive(Clone, Debug)]
pub struct MessageAttachment {
    pub name: String,
    pub size: String,
    pub kind: String,
    pub mime: String,
    pub size_bytes: u64,
    pub part: String,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub from: String,
    pub email: String,
    pub time: String,
    pub body: String,
    pub attachments: Vec<MessageAttachment>,
    pub html_available: bool,
    pub remote_images: bool,
    /// The HTML part as sent, when the store has it.
    pub html: Option<String>,
    pub account: i64,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub list_post: Option<String>,
    pub date: i64,
}

#[derive(Clone, Debug)]
pub struct ThreadDetail {
    pub id: String,
    pub subject: String,
    pub account_name: String,
    pub account_address: String,
    pub account_tone: u8,
    pub starred: bool,
    pub messages: Vec<Message>,
}

pub trait MailAdapter {
    fn folders(&self) -> Vec<FolderItem>;
    fn threads(&self, folder: &str) -> Vec<ThreadSummary>;
    fn thread(&self, id: &str) -> Option<ThreadDetail>;
    /// Folders for one account, or the all-account list for `None`.
    fn folders_for(&self, account: Option<i64>) -> Vec<FolderItem> {
        let _ = account;
        self.folders()
    }
    /// Threads for one account and folder, or the all-account list for `None`.
    fn threads_for(&self, account: Option<i64>, folder: &str) -> Vec<ThreadSummary> {
        let _ = account;
        self.threads(folder)
    }
    /// Search threads for one account, or all accounts for `None`.
    fn search_for(&self, account: Option<i64>, query: &str) -> Vec<ThreadSummary> {
        let _ = account;
        self.search(query)
    }
    /// Outbox or Scheduled rows for one account, or all accounts for `None`.
    fn outbox_rows_for(&self, account: Option<i64>, scheduled: bool) -> Vec<ThreadSummary> {
        let _ = account;
        self.outbox_rows(scheduled)
    }
    fn accounts(&self) -> Vec<AccountSummary> {
        Vec::new()
    }
    fn is_real(&self) -> bool {
        false
    }
    fn set_starred(&self, _thread: &str, _starred: bool) -> bool {
        false
    }
    fn set_unread(&self, _thread: &str, _unread: bool) -> bool {
        false
    }
    fn mark_read(&self, _thread: &str) -> bool {
        false
    }
    fn archive(&self, _thread: &str) -> bool {
        false
    }
    fn trash(&self, _thread: &str) -> bool {
        false
    }
    fn move_to(&self, _thread: &str, _destination: &str, _source: &str) -> bool {
        false
    }
    fn retry(&self) {}
    fn status(&self) -> String {
        "Synced just now".to_string()
    }
    fn undo_latest(&self) -> bool {
        false
    }
    fn bulk(&self, _ids: &[String], _action: &str) -> usize {
        0
    }
    fn outbox_rows(&self, _scheduled: bool) -> Vec<ThreadSummary> {
        Vec::new()
    }
    fn outbox_detail(&self, _id: &str) -> Option<ThreadDetail> {
        None
    }
    fn outbox_act(&self, _id: &str, _action: &str) -> bool {
        false
    }
    fn search(&self, _query: &str) -> Vec<ThreadSummary> {
        Vec::new()
    }
    fn save_draft(&self, _input: &DraftInput) -> Option<String> {
        None
    }
    fn draft_rows(&self) -> Vec<ThreadSummary> {
        Vec::new()
    }
    fn load_draft(&self, _id: &str) -> Option<DraftInput> {
        None
    }
    fn delete_draft(&self, _key: &str) -> bool {
        false
    }
    fn take_dirty(&self) -> bool {
        false
    }
    fn attachment_bytes(&self, _message_id: &str, _part: &str) -> Option<Vec<u8>> {
        None
    }
    fn update_account(&self, _id: i64, _name: &str, _tone: u8) -> bool {
        false
    }
    fn set_account_icon(&self, _id: i64, _icon: &str) -> bool {
        false
    }
    fn set_account_unified(&self, _id: i64, _on: bool) -> bool {
        false
    }
    fn set_archive_folder(&self, _id: i64, _folder: Option<String>) -> bool {
        false
    }
    fn send_message(&self, _request: &SendRequest) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct SendRequest {
    pub account: i64,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub draft_key: Option<String>,
    pub reply: Option<i64>,
    pub at: Option<i64>,
    pub from: Option<String>,
    pub undo_seconds: u64,
    /// The composition kind: new, reply, reply all, reply list or forward.
    pub kind: Kind,
    /// The editor's rich HTML, None in plain text mode.
    pub html: Option<String>,
    /// Plain text mode: the text part only.
    pub plain: bool,
    /// Parsed recipients with their fields, when the caller has them.
    pub recipients: Vec<Recipient>,
    /// The signature the composer shows, when resolved.
    pub signature: Option<SignatureUse>,
    /// Resolve the account's signature at send when `signature` is None.
    pub signature_auto: bool,
    pub quote_in_text: bool,
    pub inline_files: Vec<InlineFile>,
    /// All attachment bytes (regular files and inline parts with Content-IDs).
    pub attachments: Vec<DraftAttachment>,
    pub attachment_positions: Vec<i64>,
    pub send_and_archive: bool,
    pub archive_thread: Option<i64>,
    pub thread_id: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct DraftInput {
    pub key: Option<String>,
    pub account: i64,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub plain: bool,
    pub kind: String,
    pub original: i64,
    pub html: Option<String>,
    pub from: Option<String>,
    pub signature: Option<SignatureUse>,
    pub signature_auto: bool,
    pub quote_in_text: bool,
    pub inline_files: Vec<InlineFile>,
    pub attachments: Vec<DraftAttachment>,
    pub attachment_positions: Vec<i64>,
    pub at: Option<i64>,
    pub revision: i64,
    pub updated: i64,
    pub thread_id: Option<i64>,
}

pub struct EmptyAdapter;

impl MailAdapter for EmptyAdapter {
    fn folders(&self) -> Vec<FolderItem> {
        Vec::new()
    }
    fn threads(&self, _folder: &str) -> Vec<ThreadSummary> {
        Vec::new()
    }
    fn thread(&self, _id: &str) -> Option<ThreadDetail> {
        None
    }
}

struct DemoThread {
    folder: &'static str,
    account_id: i64,
    summary: ThreadSummary,
}

pub struct DemoAdapter {
    threads: Vec<DemoThread>,
}

const SENDERS: [(&str, &str); 8] = [
    ("Lina Haddad", "lina.haddad@example.com"),
    ("Omar Farouk", "omar.farouk@example.com"),
    ("Priya Nair", "priya.nair@example.com"),
    ("Mira Solberg", "mira.solberg@example.com"),
    ("Tomas Keller", "tomas.keller@example.com"),
    ("Aiko Tanaka", "aiko.tanaka@example.com"),
    ("Noah Williams", "noah.williams@example.com"),
    ("Sara Mendes", "sara.mendes@example.com"),
];

const SUBJECTS: [&str; 12] = [
    "Flight change for Friday",
    "Re: March invoice",
    "Design review notes",
    "Welcome to the studio",
    "Contract renewal question",
    "Order #4812 has shipped",
    "Re: Next week's offsite",
    "Your monthly statement",
    "Notes from the sync",
    "Access request approved",
    "Re: Proposal for Q1",
    "Security alert review",
];

const SNIPPETS: [&str; 8] = [
    "The 6pm flight moved to 8:15pm. Still want the car at 10?",
    "I checked the totals against the ledger and they line up now.",
    "Here are the three open points from today's review before we decide.",
    "Thanks for the quick turnaround. The updated draft reads clearly.",
    "Could you confirm the delivery window before I send the final copy?",
    "The label is ready and the pickup is scheduled for tomorrow morning.",
    "I moved the meeting to Thursday at ten so everyone can attend.",
    "Everything is approved. No further changes are needed from our side.",
];

const BODY_PARAS: [&str; 4] = [
    "Thanks for the note. I went through the details this morning and everything matches what we agreed on last week.",
    "One small thing to confirm: the delivery window and the final amount. Once you reply, I can close the loop with the team.",
    "No rush on this. If anything changes, just send an update here and I will take a look.",
    "I have attached nothing yet for this run; the full thread and attachments arrive with the real store adapter.",
];

impl DemoAdapter {
    pub fn new() -> Self {
        let inbox: [(&str, &str, &str, &str, u8, bool, bool); 11] = [
            ("Omar Farouk", "Re: March invoice", "58 min ago", "Attached the corrected PDF, VAT line fixed", 2, true, false),
            ("Sara Nabil", "Dinner Thursday?", "1 hr ago", "Are you free around seven? I booked the corner table.", 1, false, false),
            ("Taskline", "Your weekly digest", "2 days ago", "You closed 12 tasks this week and 3 are waiting for review.", 3, false, false),
            ("Nour Saleh", "Lease renewal", "3 days ago", "The landlord sent the updated terms for the next twelve months.", 2, false, false),
            ("Mahmoud", "Archive export landed", "4 days ago", "The export finished and the download link is ready.", 1, false, false),
            ("Postmaster", "Your storage is 80% full", "4 days ago", "Consider clearing old attachments or increasing your quota.", 3, false, false),
            ("Dalia Aziz", "Photos from the week...", "5 days ago", "I put the best shots from the studio in the shared album.", 2, false, false),
            ("Planboard", "Changes in Q4 planning", "5 days ago", "Three milestones moved and the team notes were updated.", 1, false, false),
            ("Youssef Adel", "Re: Mailbox name", "6 days ago", "I like the shorter name; it reads better on the desktop.", 3, false, false),
            ("Rania Mostafa", "Brunch on Saturday?", "6 days ago", "We are thinking eleven at the usual place near the park.", 2, false, false),
            ("Sketchroom", "Lina commented on M...", "7 days ago", "Lina left two notes on the new onboarding screens.", 1, false, false),
        ];
        let mut threads = Vec::new();
        for (i, (sender, subject, time, snippet, tone, unread, starred)) in inbox.into_iter().enumerate() {
            threads.push(DemoThread {
                folder: "inbox",
                account_id: tone as i64,
                summary: ThreadSummary {
                    id: format!("inbox-{i}"),
                    sender: sender.to_string(),
                    subject: subject.to_string(),
                    snippet: snippet.to_string(),
                    time: time.to_string(),
                    account_id: tone as i64,
                    account_tone: tone,
                    unread,
                    starred,
                    attachment: i == 0,
                    message_count: if i == 0 { 2 } else { 1 },
                    automated: false,
                },
            });
        }
        for i in 0..2usize {
            let sender = SENDERS[(i + 2) % SENDERS.len()];
            threads.push(DemoThread {
                folder: "sent",
                account_id: 1,
                summary: ThreadSummary {
                    id: format!("sent-{i}"),
                    sender: format!("To {}", sender.0),
                    subject: SUBJECTS[(i + 5) % SUBJECTS.len()].to_string(),
                    snippet: SNIPPETS[(i + 3) % SNIPPETS.len()].to_string(),
                    time: if i == 0 { "09:20" } else { "Mon" }.to_string(),
                    account_id: 1,
                    account_tone: 1,
                    unread: false,
                    starred: i % 4 == 0,
                    attachment: i % 3 == 0,
                    message_count: 1,
                    automated: false,
                },
            });
        }
        for i in 0..1usize {
            threads.push(DemoThread {
                folder: "drafts",
                account_id: 1,
                summary: ThreadSummary {
                    id: format!("draft-{i}"),
                    sender: "Draft".to_string(),
                    subject: SUBJECTS[(i + 7) % SUBJECTS.len()].to_string(),
                    snippet: SNIPPETS[(i + 1) % SNIPPETS.len()].to_string(),
                    time: "Saved 09:04".to_string(),
                    account_id: 1,
                    account_tone: 1,
                    unread: false,
                    starred: false,
                    attachment: false,
                    message_count: 1,
                    automated: false,
                },
            });
        }
        Self { threads }
    }

    fn matches_any(&self, folder: &str, thread: &DemoThread) -> bool {
        match folder {
            "starred" => thread.summary.starred,
            "archive" => thread.folder == "archive",
            "inbox" => thread.folder == "inbox",
            other => thread.folder == other,
        }
    }
}

impl MailAdapter for DemoAdapter {
    fn accounts(&self) -> Vec<AccountSummary> {
        vec![
            AccountSummary { id: 1, name: "Gmail".into(), address: "sam@example.com".into(), tone: 1, icon: String::new() },
            AccountSummary { id: 2, name: "Fastmail".into(), address: "sam@example.net".into(), tone: 2, icon: String::new() },
            AccountSummary { id: 3, name: "Work".into(), address: "sam@example.org".into(), tone: 3, icon: String::new() },
        ]
    }

    fn folders(&self) -> Vec<FolderItem> {
        let unread = |folder: &str| {
            let count = self
                .threads
                .iter()
                .filter(|thread| self.matches_any(folder, thread) && thread.summary.unread)
                .count();
            (count > 0).then_some(count)
        };
        let new = |folder: &str| {
            let count = self
                .threads
                .iter()
                .filter(|thread| {
                    self.matches_any(folder, thread)
                        && thread.summary.unread
                        && !thread.summary.automated
                })
                .count();
            (count > 0).then_some(count)
        };
        vec![
            FolderItem { id: "inbox".into(), name: "Unified Inbox".into(), icon: "inbox".into(), count: unread("inbox"), new: new("inbox") },
            FolderItem { id: "starred".into(), name: "Starred".into(), icon: "star".into(), count: unread("starred"), new: new("starred") },
            FolderItem { id: "sent".into(), name: "Sent".into(), icon: "send".into(), count: unread("sent"), new: new("sent") },
            FolderItem { id: "drafts".into(), name: "Drafts".into(), icon: "file".into(), count: unread("drafts"), new: new("drafts") },
            FolderItem { id: "archive".into(), name: "Archive".into(), icon: "archive".into(), count: unread("archive"), new: new("archive") },
        ]
    }

    fn threads(&self, folder: &str) -> Vec<ThreadSummary> {
        self.threads
            .iter()
            .filter(|thread| self.matches_any(folder, thread))
            .map(|thread| thread.summary.clone())
            .collect()
    }

    fn folders_for(&self, account: Option<i64>) -> Vec<FolderItem> {
        let Some(account_id) = account else {
            return self.folders();
        };
        let count = |folder: &str| {
            self.threads
                .iter()
                .filter(|thread| {
                    thread.account_id == account_id
                        && self.matches_any(folder, thread)
                        && thread.summary.unread
                })
                .count()
        };
        let new = |folder: &str| {
            self.threads
                .iter()
                .filter(|thread| {
                    thread.account_id == account_id
                        && self.matches_any(folder, thread)
                        && thread.summary.unread
                        && !thread.summary.automated
                })
                .count()
        };
        let inbox = count("inbox");
        let new_inbox = new("inbox");
        let starred = count("starred");
        let sent = count("sent");
        let drafts = count("drafts");
        let mut folders = vec![
            FolderItem {
                id: "inbox".into(),
                name: "Inbox".into(),
                icon: "inbox".into(),
                count: (inbox > 0).then_some(inbox),
                new: (new_inbox > 0).then_some(new_inbox),
            },
            FolderItem {
                id: "starred".into(),
                name: "Starred".into(),
                icon: "star".into(),
                count: (starred > 0).then_some(starred),
                new: (new("starred") > 0).then_some(new("starred")),
            },
            FolderItem {
                id: "sent".into(),
                name: "Sent".into(),
                icon: "send".into(),
                count: (sent > 0).then_some(sent),
                new: (new("sent") > 0).then_some(new("sent")),
            },
            FolderItem {
                id: "drafts".into(),
                name: "Drafts".into(),
                icon: "file".into(),
                count: (drafts > 0).then_some(drafts),
                new: (new("drafts") > 0).then_some(new("drafts")),
            },
        ];
        let custom: &[&str] = match account_id {
            1 => &["Receipts", "Receipts/Tax"],
            2 => &["Travel"],
            3 => &["Projects"],
            _ => &[],
        };
        for name in custom {
            folders.push(FolderItem {
                id: format!("folder:{account_id}:{name}"),
                name: (*name).to_string(),
                icon: "folder".into(),
                count: None,
                new: None,
            });
        }
        folders
    }

    fn search_for(&self, account: Option<i64>, query: &str) -> Vec<ThreadSummary> {
        let needle = query.trim().to_lowercase();
        self.threads
            .iter()
            .filter(|thread| account.is_none_or(|id| thread.account_id == id))
            .filter(|thread| {
                needle.is_empty()
                    || thread.summary.sender.to_lowercase().contains(&needle)
                    || thread.summary.subject.to_lowercase().contains(&needle)
                    || thread.summary.snippet.to_lowercase().contains(&needle)
            })
            .map(|thread| thread.summary.clone())
            .collect()
    }

    fn threads_for(&self, account: Option<i64>, folder: &str) -> Vec<ThreadSummary> {
        let Some(account_id) = account else {
            return self.threads(folder);
        };
        if folder.starts_with("folder:") {
            let mut parts = folder.trim_start_matches("folder:").splitn(2, ':');
            let owner = parts.next().and_then(|id| id.parse::<i64>().ok());
            if owner != Some(account_id) {
                return Vec::new();
            }
        }
        self.threads
            .iter()
            .filter(|thread| thread.account_id == account_id && self.matches_any(folder, thread))
            .map(|thread| thread.summary.clone())
            .collect()
    }

    fn thread(&self, id: &str) -> Option<ThreadDetail> {
        let thread = self.threads.iter().find(|t| t.summary.id == id)?;
        let summary = &thread.summary;
        if id == "inbox-0" {
            let messages = vec![
                Message {
                    id: "inbox-0-m1".to_string(),
                    from: "Omar Farouk".to_string(),
                    email: "omar.farouk@fastmail.example".to_string(),
                    time: "58 min ago".to_string(),
                    body: "Attached the corrected PDF, VAT line fixed".to_string(),
                    attachments: vec![MessageAttachment {
                        name: "invoice-march-corrected.pdf".to_string(),
                        size: "38 KB".to_string(),
                        kind: "PDF".to_string(),
                        mime: "application/pdf".to_string(),
                        size_bytes: 38 * 1024,
                        part: "2".to_string(),
                    }],
                    html_available: false,
                    remote_images: false,
                    html: None,
                    account: 2,
                    to: vec![Address { name: None, email: "sam@example.net".into() }],
                    cc: vec![Address { name: Some("Dalia Aziz".into()), email: "dalia.aziz@example.com".into() }],
                    bcc: Vec::new(),
                    reply_to: Vec::new(),
                    message_id: Some("inbox-0-m1@example.test".into()),
                    in_reply_to: None,
                    references: Vec::new(),
                    list_post: None,
                    date: 0,
                },
                Message {
                    id: "inbox-0-m2".to_string(),
                    from: "You".to_string(),
                    email: "sam@example.net".to_string(),
                    time: "58 min ago".to_string(),
                    body: "No rush on this. If anything changes, just send an update here and I will take a look.\n\nThanks, noted. I will confirm the timing and send an update shortly.".to_string(),
                    attachments: Vec::new(),
                    html_available: false,
                    remote_images: false,
                    html: None,
                    account: 2,
                    to: vec![Address { name: Some("Omar Farouk".into()), email: "omar.farouk@fastmail.example".into() }],
                    cc: Vec::new(),
                    bcc: Vec::new(),
                    reply_to: Vec::new(),
                    message_id: Some("inbox-0-m2@example.test".into()),
                    in_reply_to: Some("inbox-0-m1@example.test".into()),
                    references: vec!["inbox-0-m1@example.test".into()],
                    list_post: None,
                    date: 0,
                },
            ];
            return Some(ThreadDetail {
                id: summary.id.clone(),
                subject: summary.subject.clone(),
                account_name: "Fastmail".to_string(),
                account_address: "sam@example.net".to_string(),
                account_tone: 2,
                starred: summary.starred,
                messages,
            });
        }
        let (name, address) = SENDERS
            .iter()
            .find(|(sender, _)| {
                summary.sender == *sender || summary.sender == format!("To {sender}")
            })
            .copied()
            .unwrap_or(("Lina Haddad", "lina.haddad@example.com"));
        let account_tone = summary.account_tone as usize;
        let account_name = match account_tone {
            1 => "Gmail",
            2 => "Fastmail",
            _ => "Work",
        };
        let message_account = match summary.account_tone {
            1 => 1,
            2 => 2,
            _ => 3,
        };
        let message_owner = format!("sam@example.{}", if message_account == 2 { "net" } else { "com" });
        let mut messages = vec![Message {
            id: format!("{}-m1", summary.id),
            from: title_case_sender(&summary.sender),
            email: address.to_string(),
            time: summary.time.clone(),
            body: summary.snippet.clone(),
            attachments: Vec::new(),
            html_available: false,
            remote_images: false,
            html: None,
            account: message_account,
            to: vec![Address { name: None, email: message_owner.clone() }],
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: Vec::new(),
            message_id: Some(format!("{}-m1@example.test", summary.id)),
            in_reply_to: None,
            references: Vec::new(),
            list_post: None,
            date: 0,
        }];
        if summary.message_count > 1 {
            messages.push(Message {
                id: format!("{}-m2", summary.id),
                from: "You".to_string(),
                email: message_owner.clone(),
                time: "Earlier".to_string(),
                body: "Thanks, noted. I will get back to you with the details.".to_string(),
                attachments: Vec::new(),
                html_available: false,
                remote_images: false,
                html: None,
                account: message_account,
                to: vec![Address { name: None, email: address.to_string() }],
                cc: Vec::new(),
                bcc: Vec::new(),
                reply_to: Vec::new(),
                message_id: Some(format!("{}-m2@example.test", summary.id)),
                in_reply_to: Some(format!("{}-m1@example.test", summary.id)),
                references: vec![format!("{}-m1@example.test", summary.id)],
                list_post: None,
                date: 0,
            });
        }
        Some(ThreadDetail {
            id: summary.id.clone(),
            subject: summary.subject.clone(),
            account_name: account_name.to_string(),
            account_address: format!("sam@example.{}", if account_tone == 2 { "net" } else { "com" }),
            account_tone: summary.account_tone,
            starred: summary.starred,
            messages,
        })
    }
}

fn title_case_sender(sender: &str) -> String {
    if let Some(rest) = sender.strip_prefix("To ") {
        return rest.to_string();
    }
    sender.to_string()
}

fn thread_index(id: &str) -> usize {
    id.rsplit('-')
        .next()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0)
}
