//! Real mail adapter over `mailbox-app-core`'s toolkit-free service and store.

use std::collections::HashMap;
use std::sync::Mutex;

use mailbox_app_core::commands::Undo;
use mailbox_app_core::service::{self, Service};
use mailbox_core::contract::model::{
    AccountId, AttachmentInfo, FolderRole, MessageBody, MessageMeta, ThreadId, ThreadRow,
};
use mailbox_core::contract::query::{Clause, FolderRef, Query, Term};
use mailbox_core::contract::store::Page;
use mailbox_store::html_to_plain;

use mailbox_core::contract::model::{Address, Draft};
use crate::adapter::{
    AccountSummary, DraftInput, FolderItem, MailAdapter, Message, MessageAttachment, SendRequest,
    ThreadDetail, ThreadSummary,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const PAGE_LIMIT: u32 = 400;

pub struct ServiceAdapter {
    service: &'static Service,
    undo: Mutex<Vec<Undo>>,
    undo_label: Mutex<String>,
    dirty: Arc<AtomicBool>,
}

impl ServiceAdapter {
    pub fn new() -> Self {
        let service = service::service();
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&dirty);
        let mut events = service.engine.events();
        service.spawn(async move {
            loop {
                match events.recv().await {
                    Ok(_) => {
                        flag.store(true, Ordering::Relaxed);
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        flag.store(true, Ordering::Relaxed);
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        Self {
            service,
            undo: Mutex::new(Vec::new()),
            undo_label: Mutex::new(String::new()),
            dirty,
        }
    }

    fn remember(&self, steps: Vec<Undo>, label: &str) {
        if steps.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.undo.lock() {
            *guard = steps;
        }
        if let Ok(mut guard) = self.undo_label.lock() {
            *guard = label.to_string();
        }
    }

    fn clear_undo(&self) {
        if let Ok(mut guard) = self.undo.lock() {
            guard.clear();
        }
        if let Ok(mut guard) = self.undo_label.lock() {
            guard.clear();
        }
    }

    fn account_map(&self) -> HashMap<AccountId, AccountSummary> {
        self.service
            .accounts()
            .into_iter()
            .map(|account| {
                (
                    account.id,
                    AccountSummary {
                        id: account.id.0,
                        name: account.name,
                        address: account.address,
                        tone: account.tone.max(1),
                    },
                )
            })
            .collect()
    }

    fn query_for(folder: &str) -> Query {
        if let Some(rest) = folder.strip_prefix("folder:") {
            let mut parts = rest.splitn(2, ':');
            let account = parts.next().and_then(|id| id.parse::<i64>().ok());
            let name = parts.next().unwrap_or("");
            if let Some(account) = account {
                return Query {
                    clauses: vec![
                        Clause { negated: false, term: Term::Account(AccountId(account)) },
                        Clause { negated: false, term: Term::In(FolderRef::Name(name.to_string())) },
                    ],
                };
            }
        }
        let term = match folder {
            "starred" => Term::Is(mailbox_core::contract::query::State::Starred),
            "sent" => Term::In(FolderRef::Role(FolderRole::Sent)),
            "drafts" => Term::In(FolderRef::Role(FolderRole::Drafts)),
            "archive" => Term::In(FolderRef::Role(FolderRole::Archive)),
            "spam" => Term::In(FolderRef::Role(FolderRole::Spam)),
            "trash" => Term::In(FolderRef::Role(FolderRole::Trash)),
            _ => Term::In(FolderRef::Role(FolderRole::Inbox)),
        };
        Query {
            clauses: vec![Clause { negated: false, term }],
        }
    }

    fn count_for(&self, folder: &str) -> Option<usize> {
        let query = Self::query_for(folder);
        self.service
            .block_on(self.service.list_read(move |store| store.count(&query)))
            .ok()
            .map(|count| count.threads as usize)
    }

    fn summary(&self, row: &ThreadRow, accounts: &HashMap<AccountId, AccountSummary>) -> ThreadSummary {
        let sender = row
            .senders
            .first()
            .map(|address| {
                address
                    .name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| address.email.clone())
            })
            .unwrap_or_else(|| "Unknown sender".to_string());
        let tone = accounts.get(&row.account).map_or(1, |a| a.tone);
        ThreadSummary {
            id: row.id.0.to_string(),
            sender,
            subject: row.subject.clone(),
            snippet: row.snippet.clone(),
            time: format_list_time(row.date),
            account_tone: tone,
            unread: row.unread,
            starred: row.starred,
            attachment: row.has_attachments,
            message_count: row.count as usize,
            automated: row.automated,
        }
    }
}

impl MailAdapter for ServiceAdapter {
    fn accounts(&self) -> Vec<AccountSummary> {
        let mut list: Vec<_> = self.account_map().into_values().collect();
        list.sort_by_key(|a| a.tone);
        list
    }

    fn folders(&self) -> Vec<FolderItem> {
        let rows = [
            ("inbox", "Unified Inbox", "inbox"),
            ("starred", "Starred", "star"),
            ("sent", "Sent", "send"),
            ("drafts", "Drafts", "file"),
            ("archive", "Archive", "archive"),
            ("spam", "Spam", "spam"),
            ("trash", "Trash", "trash"),
        ];
        let drafts_count = self.draft_rows().len();
        let mut folders: Vec<FolderItem> = rows
            .into_iter()
            .map(|(id, name, icon)| FolderItem {
                id: id.to_string(),
                name: name.to_string(),
                icon: icon.to_string(),
                count: if id == "drafts" {
                    Some(drafts_count)
                } else {
                    self.count_for(id)
                },
            })
            .collect();
        let outbox_count = self.outbox_rows(false).len();
        let scheduled_count = self.outbox_rows(true).len();
        if outbox_count > 0 {
            folders.insert(
                4,
                FolderItem {
                    id: "outbox".into(),
                    name: "Outbox".into(),
                    icon: "send".into(),
                    count: Some(outbox_count),
                },
            );
        }
        if scheduled_count > 0 {
            folders.insert(
                5,
                FolderItem {
                    id: "scheduled".into(),
                    name: "Scheduled".into(),
                    icon: "clock".into(),
                    count: Some(scheduled_count),
                },
            );
        }
        let service = self.service;
        let custom: Vec<(i64, String)> = service.block_on(async {
            service
                .list_read(move |store| {
                    let mut found = Vec::new();
                    for account in service.accounts() {
                        for folder in store.folders(account.id)? {
                            if folder.role.is_none() {
                                found.push((account.id.0, folder.name));
                            }
                        }
                    }
                    Ok(found)
                })
                .await
                .unwrap_or_default()
        });
        let mut seen = std::collections::HashSet::new();
        for (account, name) in custom {
            let id = format!("folder:{account}:{name}");
            if seen.insert(id.clone()) {
                folders.push(FolderItem {
                    count: self.count_for(&id),
                    id,
                    name,
                    icon: "file".to_string(),
                });
            }
        }
        folders
    }

    fn threads(&self, folder: &str) -> Vec<ThreadSummary> {
        if folder == "drafts" {
            return self.draft_rows();
        }
        let query = Self::query_for(folder);
        let accounts = self.account_map();
        let page = Page { before: None, limit: PAGE_LIMIT };
        self.service
            .block_on(self.service.list_read(move |store| store.threads(&query, page)))
            .map(|rows| rows.iter().map(|row| self.summary(row, &accounts)).collect())
            .unwrap_or_default()
    }

    fn thread(&self, id: &str) -> Option<ThreadDetail> {
        if id.starts_with("draft:") {
            return None;
        }
        let numeric = id.parse::<i64>().ok()?;
        let thread = ThreadId(numeric);
        let accounts = self.account_map();
        let (row, messages) = self
            .service
            .block_on(self.service.list_read(move |store| {
                let row = store.thread_rows(&[thread])?.into_iter().next();
                let messages = if row.is_some() { store.thread(thread)? } else { Vec::new() };
                Ok((row, messages))
            }))
            .ok()?;
        let row = row?;
        let summary = self.summary(&row, &accounts);
        let account = accounts.get(&row.account);
        Some(ThreadDetail {
            id: id.to_string(),
            subject: summary.subject,
            account_name: account.map(|a| a.name.clone()).unwrap_or_else(|| "Account".into()),
            account_address: account.map(|a| a.address.clone()).unwrap_or_default(),
            account_tone: summary.account_tone,
            starred: summary.starred,
            messages: messages.iter().map(|(meta, body)| message_of(meta, body)).collect(),
        })
    }

    fn is_real(&self) -> bool {
        true
    }

    fn set_starred(&self, thread: &str, starred: bool) -> bool {
        let Ok(id) = thread.parse::<i64>() else { return false };
        let result = self.service.block_on(async {
            mailbox_app_core::commands::set_starred(&self.service.engine, ThreadId(id), starred)
                .await
        });
        match result {
            Ok(steps) => {
                self.remember(steps, if starred { "Starred" } else { "Unstarred" });
                true
            }
            Err(_) => false,
        }
    }

    fn set_unread(&self, thread: &str, unread: bool) -> bool {
        let Ok(id) = thread.parse::<i64>() else { return false };
        let result = self.service.block_on(async {
            mailbox_app_core::commands::set_unread(&self.service.engine, ThreadId(id), unread)
                .await
        });
        match result {
            Ok(steps) => {
                self.remember(steps, if unread { "Marked unread" } else { "Marked read" });
                true
            }
            Err(_) => false,
        }
    }

    fn mark_read(&self, thread: &str) -> bool {
        let Ok(id) = thread.parse::<i64>() else { return false };
        self.service.block_on(async {
            mailbox_app_core::commands::set_unread(&self.service.engine, ThreadId(id), false)
                .await
                .is_ok()
        })
    }

    fn archive(&self, thread: &str) -> bool {
        let Ok(id) = thread.parse::<i64>() else { return false };
        let result = self.service.block_on(async {
            mailbox_app_core::commands::archive(&self.service.engine, ThreadId(id)).await
        });
        match result {
            Ok(steps) => {
                self.remember(steps, "Archived");
                true
            }
            Err(_) => false,
        }
    }

    fn trash(&self, thread: &str) -> bool {
        let Ok(id) = thread.parse::<i64>() else { return false };
        let result = self.service.block_on(async {
            mailbox_app_core::commands::trash(&self.service.engine, ThreadId(id)).await
        });
        match result {
            Ok(steps) => {
                self.remember(steps, "Moved to Trash");
                true
            }
            Err(_) => false,
        }
    }

    fn move_to(&self, thread: &str, destination: &str, source: &str) -> bool {
        match destination {
            "archive" => return self.archive(thread),
            "trash" => return self.trash(thread),
            _ => {}
        }
        let Ok(numeric) = thread.parse::<i64>() else { return false };
        let thread_id = ThreadId(numeric);
        let dest_role = role_for(destination);
        let src_role = role_for(source);
        let (Some(dest_role), Some(src_role)) = (dest_role, src_role) else {
            return false;
        };
        let lookup = self.service.block_on(self.service.list_read(move |store| {
            let messages = store.thread(thread_id)?;
            let Some((first, _)) = messages.first() else { return Ok(None) };
            let folders = store.folders(first.account)?;
            let dest = folders.iter().find(|f| f.role == Some(dest_role)).map(|f| f.id);
            let src = folders.iter().find(|f| f.role == Some(src_role)).map(|f| f.id);
            Ok(dest.map(|dest| (dest, src)))
        }));
        let Ok(Some((dest, src))) = lookup else { return false };
        let result = self.service.block_on(async {
            mailbox_app_core::commands::move_to(
                &self.service.engine,
                thread_id,
                vec![dest],
                src.into_iter().collect(),
            )
            .await
        });
        match result {
            Ok(steps) => {
                self.remember(steps, "Moved");
                true
            }
            Err(_) => false,
        }
    }

    fn bulk(&self, ids: &[String], action: &str) -> usize {
        let mut steps = Vec::new();
        let mut done = 0usize;
        for id in ids {
            let Ok(numeric) = id.parse::<i64>() else { continue };
            let thread = ThreadId(numeric);
            let result = self.service.block_on(async {
                match action {
                    "archive" => mailbox_app_core::commands::archive(&self.service.engine, thread).await,
                    "trash" => mailbox_app_core::commands::trash(&self.service.engine, thread).await,
                    "read" => mailbox_app_core::commands::set_unread(&self.service.engine, thread, false).await,
                    "unread" => mailbox_app_core::commands::set_unread(&self.service.engine, thread, true).await,
                    "star" => mailbox_app_core::commands::set_starred(&self.service.engine, thread, true).await,
                    "unstar" => mailbox_app_core::commands::set_starred(&self.service.engine, thread, false).await,
                    _ => return Err(mailbox_core::contract::Error::Invalid("Unsupported bulk action.".into())),
                }
            });
            if let Ok(mut part) = result {
                steps.append(&mut part);
                done += 1;
            }
        }
        if !steps.is_empty() {
            if let Ok(mut guard) = self.undo.lock() {
                *guard = steps;
            }
        }
        done
    }

    fn undo_latest(&self) -> bool {
        let steps = match self.undo.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => return false,
        };
        if steps.is_empty() {
            return false;
        }
        let ok = self.service.block_on(async {
            mailbox_app_core::commands::undo(&self.service.engine, steps)
                .await
                .is_ok()
        });
        if ok {
            self.clear_undo();
        }
        ok
    }

    fn outbox_rows(&self, scheduled: bool) -> Vec<ThreadSummary> {
        let accounts = self.account_map();
        let items = self
            .service
            .block_on(async { self.service.engine.outbox().await })
            .unwrap_or_default();
        items
            .into_iter()
            .filter(|item| !scheduled || item.scheduled)
            .map(|item| {
                let sender = match item.to.first() {
                    Some(address) => format!(
                        "To {}",
                        address
                            .name
                            .clone()
                            .filter(|name| !name.trim().is_empty())
                            .unwrap_or_else(|| address.email.clone())
                    ),
                    None => "No recipients".to_string(),
                };
                let snippet = match &item.state {
                    mailbox_sync::OutboxState::Failed(reason) => format!("Failed: {reason}"),
                    mailbox_sync::OutboxState::Sending => "Sending".to_string(),
                    _ if item.scheduled => format!("Scheduled for {}", format_list_time(item.send_at)),
                    _ => "Waiting to send".to_string(),
                };
                let tone = accounts.get(&item.account).map_or(1, |account| account.tone);
                ThreadSummary {
                    id: format!("outbox-{}", item.id.0),
                    sender,
                    subject: item.subject.clone(),
                    snippet,
                    time: format_list_time(item.send_at),
                    account_tone: tone,
                    unread: false,
                    starred: false,
                    attachment: false,
                    message_count: 1,
                    automated: false,
                }
            })
            .collect()
    }

    fn outbox_detail(&self, id: &str) -> Option<ThreadDetail> {
        let raw = id.strip_prefix("outbox-")?.parse::<i64>().ok()?;
        let outbox = mailbox_sync::OutboxId(raw);
        let items = self.service.block_on(async { self.service.engine.outbox().await }).ok()?;
        let item = items.into_iter().find(|item| item.id == outbox)?;
        let accounts = self.account_map();
        let account = accounts.get(&item.account);
        let to = item
            .to
            .iter()
            .map(|address| address.email.clone())
            .collect::<Vec<_>>()
            .join(", ");
        let status = match &item.state {
            mailbox_sync::OutboxState::Failed(reason) => format!("Failed: {reason}"),
            mailbox_sync::OutboxState::Sending => "Sending now".to_string(),
            _ if item.scheduled => "Scheduled".to_string(),
            _ => "Waiting to send".to_string(),
        };
        let body = format!("To: {to}\n{status}");
        Some(ThreadDetail {
            id: id.to_string(),
            subject: item.subject.clone(),
            account_name: account.map(|a| a.name.clone()).unwrap_or_else(|| "Account".into()),
            account_address: account.map(|a| a.address.clone()).unwrap_or_default(),
            account_tone: account.map_or(1, |a| a.tone),
            starred: false,
            messages: vec![Message {
                id: id.to_string(),
                from: "Outbox".to_string(),
                email: account.map(|a| a.address.clone()).unwrap_or_default(),
                time: format_list_time(item.send_at),
                body,
                attachments: Vec::new(),
                html_available: false,
                remote_images: false,
            }],
        })
    }

    fn save_draft(&self, input: &DraftInput) -> Option<String> {
        use mailbox_app_core::compose::{Field, Recipient};
        use mailbox_core::contract::model::Address;
        let account = AccountId(input.account);
        if !self.service.has_account(account) {
            return None;
        }
        let key = input.key.clone().unwrap_or_else(new_draft_key);
        let recipients: Vec<Recipient> = Recipient::typed_list(&input.to)
            .into_iter()
            .chain(Recipient::typed_list(&input.cc).into_iter().map(|mut r| {
                r.field = Field::Cc;
                r
            }))
            .chain(Recipient::typed_list(&input.bcc).into_iter().map(|mut r| {
                r.field = Field::Bcc;
                r
            }))
            .filter(|r| !r.invalid)
            .collect();
        let addresses = |field: Field| -> Vec<Address> {
            recipients
                .iter()
                .filter(|r| r.field == field)
                .map(Recipient::address)
                .collect()
        };
        let now = jiff::Timestamp::now().as_second();
        let snippet: String = input.body.chars().take(160).map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
        let kind = match input.kind.as_str() {
            "reply" => "reply",
            "replyAll" => "replyAll",
            "forward" => "forward",
            _ => "new",
        };
        let editor = serde_json::json!({
            "kind": kind,
            "account": input.account,
            "recipients": recipients.iter().map(|r| serde_json::json!({
                "name": r.name, "email": r.email, "field": r.field, "invalid": r.invalid
            })).collect::<Vec<_>>(),
            "subject": input.subject,
            "text": input.body,
            "html": null,
            "plain": input.plain,
            "message": input.original,
            "at": null,
            "from": null,
            "signature": null,
            "quoteInText": false,
            "inlineFiles": [],
        });
        let names: Vec<String> = recipients
            .iter()
            .filter(|r| r.field == Field::To)
            .map(|r| r.name.clone())
            .collect();
        let summary = serde_json::json!({
            "id": key,
            "account": input.account,
            "revision": 1,
            "updated": now,
            "subject": input.subject,
            "kind": kind,
            "message": input.original,
            "thread": -1,
            "snippet": snippet,
            "to": names,
        });
        let content = Draft {
            to: addresses(Field::To),
            cc: addresses(Field::Cc),
            bcc: addresses(Field::Bcc),
            subject: input.subject.trim().to_string(),
            text: input.body.clone(),
            ..Draft::default()
        };
        let draft = mailbox_sync::EditorDraft {
            key: key.clone(),
            account,
            revision: 1,
            updated: now,
            editor: editor.to_string(),
            summary: summary.to_string(),
            content,
        };
        let saved = self.service.block_on(async {
            self.service.engine.save_editor(draft, None).await
        });
        saved.ok().map(|_| key)
    }

    fn draft_rows(&self) -> Vec<ThreadSummary> {
        let rows = self
            .service
            .block_on(async { self.service.engine.editor_summaries().await })
            .unwrap_or_default();
        let accounts = self.account_map();
        rows.into_iter()
            .filter_map(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .map(|value| {
                let id = value["id"].as_str().unwrap_or("").to_string();
                let account = value["account"].as_i64().unwrap_or(0);
                let tone = accounts.get(&AccountId(account)).map_or(1, |a| a.tone);
                let subject = value["subject"].as_str().unwrap_or("(No subject)").to_string();
                let snippet = value["snippet"].as_str().unwrap_or("").to_string();
                let updated = value["updated"].as_i64().unwrap_or(0);
                ThreadSummary {
                    id: format!("draft:{id}"),
                    sender: "Draft".to_string(),
                    subject,
                    snippet,
                    time: format_list_time(updated),
                    account_tone: tone,
                    unread: false,
                    starred: false,
                    attachment: false,
                    message_count: 1,
                    automated: false,
                }
            })
            .collect()
    }

    fn load_draft(&self, id: &str) -> Option<DraftInput> {
        let key = id.strip_prefix("draft:")?.to_string();
        let text = self
            .service
            .block_on(async { self.service.engine.editor(key.clone(), None).await })
            .ok()??;
        let value: serde_json::Value = serde_json::from_str(&text).ok()?;
        let join = |field: &str| -> String {
            value["recipients"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["field"].as_str() == Some(field))
                .filter_map(|r| {
                    let name = r["name"].as_str().unwrap_or("");
                    let email = r["email"].as_str().unwrap_or("");
                    if email.is_empty() {
                        None
                    } else if name.is_empty() || name == email {
                        Some(email.to_string())
                    } else {
                        Some(format!("{name} <{email}>"))
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        Some(DraftInput {
            key: Some(key),
            account: value["account"].as_i64().unwrap_or(1),
            to: join("to"),
            cc: join("cc"),
            bcc: join("bcc"),
            subject: value["subject"].as_str().unwrap_or("").to_string(),
            body: value["text"].as_str().unwrap_or("").to_string(),
            plain: value["plain"].as_bool().unwrap_or(false),
            kind: value["kind"].as_str().unwrap_or("new").to_string(),
            original: value["message"].as_i64().unwrap_or(-1),
        })
    }

    fn delete_draft(&self, key: &str) -> bool {
        let key = key.strip_prefix("draft:").unwrap_or(key).to_string();
        self.service
            .block_on(async {
                self.service
                    .engine
                    .discard_editor(key, i64::MAX)
                    .await
            })
            .is_ok()
    }

    fn search(&self, input: &str) -> Vec<ThreadSummary> {
        let query = match mailbox_core::contract::query::parse(input) {
            Ok(query) => query,
            Err(_) => return Vec::new(),
        };
        let accounts = self.account_map();
        let page = Page { before: None, limit: PAGE_LIMIT };
        self.service
            .block_on(self.service.list_read(move |store| store.threads(&query, page)))
            .map(|rows| rows.iter().map(|row| self.summary(row, &accounts)).collect())
            .unwrap_or_default()
    }

    fn outbox_act(&self, id: &str, action: &str) -> bool {
        let Some(raw) = id.strip_prefix("outbox-").and_then(|raw| raw.parse::<i64>().ok()) else {
            return false;
        };
        let outbox = mailbox_sync::OutboxId(raw);
        let service = self.service;
        let ok = service.block_on(async {
            match action {
                "send-now" | "retry" => service.engine.send_now(outbox).await.is_ok(),
                "delete" | "undo" => service.engine.undo(outbox).await.is_ok(),
                _ => false,
            }
        });
        ok
    }

    fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    fn update_account(&self, id: i64, name: &str, tone: u8) -> bool {
        let account = AccountId(id);
        self.service
            .block_on(async { self.service.update_account(account, name, tone).await })
            .is_ok()
    }

    fn set_account_icon(&self, id: i64, icon: &str) -> bool {
        let account = AccountId(id);
        self.service
            .block_on(async { self.service.set_account_icon(account, icon).await })
            .is_ok()
    }

    fn set_account_unified(&self, id: i64, on: bool) -> bool {
        let account = AccountId(id);
        self.service
            .block_on(async { self.service.set_account_unified(account, on).await })
            .is_ok()
    }

    fn set_archive_folder(&self, id: i64, folder: Option<String>) -> bool {
        let account = AccountId(id);
        self.service
            .block_on(async { self.service.set_archive_folder(account, folder).await })
            .is_ok()
    }

    fn attachment_bytes(&self, message_id: &str, part: &str) -> Option<Vec<u8>> {
        let id = message_id.parse::<i64>().ok()?;
        let message = mailbox_core::contract::model::MessageId(id);
        let part = part.to_string();
        self.service
            .block_on(async { self.service.engine.attachment(message, &part).await })
            .ok()
    }

    fn retry(&self) {
        for account in self.service.accounts() {
            self.service.engine.wake(account.id);
        }
    }

    fn send_message(&self, request: &SendRequest) -> Result<(), String> {
        use mailbox_app_core::compose::{Field, Recipient};
        let account = AccountId(request.account);
        if !self.service.has_account(account) {
            return Err("Choose an account before sending.".into());
        }
        if !self.service.is_demo() && !self.service.accounts().iter().any(|a| a.id == account) {
            return Err("Choose an account before sending.".into());
        }
        let addresses = |text: &str, field: Field| -> Vec<Address> {
            Recipient::typed_list(text)
                .into_iter()
                .filter(|recipient| recipient.field == field && !recipient.invalid)
                .map(|recipient| Address {
                    name: if recipient.name != recipient.email { Some(recipient.name) } else { None },
                    email: recipient.email,
                })
                .collect()
        };
        let from = request.from.as_deref().and_then(|text| {
            Recipient::typed_list(text)
                .into_iter()
                .next()
                .filter(|recipient| !recipient.invalid)
                .map(|recipient| Address {
                    name: if recipient.name != recipient.email {
                        Some(recipient.name)
                    } else {
                        None
                    },
                    email: recipient.email,
                })
        });
        let draft = Draft {
            from,
            to: addresses(&request.to, Field::To),
            cc: addresses(&request.cc, Field::Cc),
            bcc: addresses(&request.bcc, Field::Bcc),
            subject: request.subject.trim().to_string(),
            text: request.body.clone(),
            ..Draft::default()
        };
        let reply = request.reply.filter(|id| *id >= 0).map(mailbox_core::contract::model::MessageId);
        let result = self.service.block_on(async {
            if let Some(key) = &request.draft_key {
                self.service
                    .engine
                    .send_editor(
                        key.clone(),
                        account,
                        draft,
                        reply,
                        request.at,
                        mailbox_sync::Watch::default(),
                        if request.at.is_some() {
                            None
                        } else {
                            Some(std::time::Duration::from_secs(request.undo_seconds))
                        },
                    )
                    .await
            } else {
                self.service
                    .engine
                    .send_watched(
                        account,
                        draft,
                        reply,
                        request.at,
                        mailbox_sync::Watch::default(),
                        if request.at.is_some() {
                            None
                        } else {
                            Some(std::time::Duration::from_secs(request.undo_seconds))
                        },
                    )
                    .await
            }
        });
        result.map(|_| ()).map_err(|error| match error {
            mailbox_core::contract::Error::Offline(_) => "Mailbox is offline. The message stays in the Outbox.".into(),
            mailbox_core::contract::Error::Invalid(message) => message,
            _ => "Mailbox could not queue this message.".into(),
        })
    }

    fn status(&self) -> String {
        let states = self.service.engine.states();
        if states.is_empty() {
            return "Synced just now".to_string();
        }
        let mut statuses: Vec<_> = states.values().collect();
        if statuses.iter().any(|state| matches!(state, mailbox_sync::AccountState::Syncing)) {
            "Syncing…".to_string()
        } else if statuses.iter().any(|state| matches!(state, mailbox_sync::AccountState::SignInNeeded)) {
            "Sign-in needed".to_string()
        } else if statuses.iter().any(|state| matches!(state, mailbox_sync::AccountState::Offline(_))) {
            "Offline".to_string()
        } else if statuses.iter().any(|state| matches!(state, mailbox_sync::AccountState::Failed(_))) {
            "Sync failed".to_string()
        } else {
            "Synced just now".to_string()
        }
    }
}

fn role_for(folder: &str) -> Option<FolderRole> {
    match folder {
        "inbox" => Some(FolderRole::Inbox),
        "sent" => Some(FolderRole::Sent),
        "drafts" => Some(FolderRole::Drafts),
        "archive" => Some(FolderRole::Archive),
        "trash" => Some(FolderRole::Trash),
        "spam" => Some(FolderRole::Spam),
        "starred" => Some(FolderRole::Starred),
        "all" => Some(FolderRole::All),
        "important" => Some(FolderRole::Important),
        _ => None,
    }
}

fn message_of(meta: &MessageMeta, body: &MessageBody) -> Message {
    let from = meta
        .from
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| meta.from.email.clone());
    let remote_images = body
        .html
        .as_deref()
        .is_some_and(|html| html.contains("<img") || html.contains("background-image"));
    let text = body
        .text
        .clone()
        .filter(|text| !text.trim().is_empty())
        .or_else(|| body.html.as_deref().map(html_to_plain).filter(|text| !text.trim().is_empty()))
        .unwrap_or_else(|| {
            if body.missing {
                "The message body is not downloaded yet.".to_string()
            } else {
                "(No text in this message.)".to_string()
            }
        });
    let attachments = meta
        .attachments
        .iter()
        .map(attachment_of)
        .collect();
    Message {
        id: meta.id.0.to_string(),
        from,
        email: meta.from.email.clone(),
        time: format_time(meta.date),
        body: text,
        attachments,
        html_available: body.html.is_some(),
        remote_images,
    }
}

fn attachment_of(info: &AttachmentInfo) -> MessageAttachment {
    MessageAttachment {
        name: info.name.clone(),
        size: size_label(info.size),
        kind: kind_label(&info.mime_type, &info.name),
        mime: info.mime_type.clone(),
        size_bytes: info.size,
        part: info.part.clone(),
    }
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{} KB", (bytes + 1023) / 1024)
    } else {
        format!("{bytes} B")
    }
}

fn kind_label(mime: &str, name: &str) -> String {
    let lower = format!("{} {}", mime.to_lowercase(), name.to_lowercase());
    if lower.contains("pdf") {
        "PDF".into()
    } else if lower.contains("image") {
        "Image".into()
    } else if lower.contains("audio") {
        "Audio".into()
    } else if lower.contains("video") {
        "Video".into()
    } else if lower.contains("zip") || lower.contains("compressed") {
        "Archive".into()
    } else if lower.contains("calendar") || lower.contains("ics") {
        "Calendar".into()
    } else if lower.contains("text") || lower.contains("html") {
        "Text".into()
    } else {
        "File".into()
    }
}

/// Formats a Unix timestamp as a local short time label for a message card.
pub fn format_time(timestamp: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    let Ok(ts) = jiff::Timestamp::from_second(timestamp) else {
        return String::new();
    };
    ts.to_zoned(jiff::tz::TimeZone::system()).strftime("%H:%M").to_string()
}

/// A list row's date as people read it: relative for recent mail, else the weekday or date.
pub fn format_list_time(timestamp: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    let Ok(ts) = jiff::Timestamp::from_second(timestamp) else {
        return String::new();
    };
    let zone = jiff::tz::TimeZone::system();
    let now = jiff::Zoned::now().with_time_zone(zone.clone());
    let zoned = ts.to_zoned(zone);
    let elapsed = now.timestamp().as_second() - timestamp;
    if elapsed >= 0 && elapsed < 60 {
        "now".into()
    } else if elapsed >= 0 && elapsed < 3600 {
        format!("{} min ago", elapsed / 60)
    } else if elapsed >= 0 && elapsed < 86_400 && now.date() == zoned.date() {
        format!("{} hr ago", elapsed / 3600)
    } else {
        let days = now.date().until(zoned.date()).map(|span| span.get_days()).unwrap_or(9999);
        if days == 1 {
            "Yesterday".into()
        } else if days > 1 && days < 7 {
            zoned.strftime("%a").to_string()
        } else if now.year() == zoned.year() {
            zoned.strftime("%b %-d").to_string()
        } else {
            zoned.strftime("%b %-d, %Y").to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_core::contract::model::{Address, MessageId};

    fn meta() -> MessageMeta {
        MessageMeta {
            id: MessageId(7),
            account: AccountId(1),
            remote_id: "r".into(),
            message_id: None,
            in_reply_to: None,
            references: Vec::new(),
            provider_thread: None,
            subject: "Hello".into(),
            from: Address { name: Some("Lina".into()), email: "lina@example.com".into() },
            reply_to: Vec::new(),
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            date: 3_600,
            snippet: "body".into(),
            flags: Default::default(),
            folders: Vec::new(),
            attachments: Vec::new(),
            automated: false,
            list_post: None,
            size: 10,
        }
    }

    #[test]
    fn message_maps_text_html_and_attachments() {
        let mut body = MessageBody::default();
        body.text = Some("Plain text".into());
        let message = message_of(&meta(), &body);
        assert_eq!(message.from, "Lina");
        assert!(!message.time.is_empty());
        assert_eq!(message.body, "Plain text");

        let mut body = MessageBody::default();
        body.html = Some("<p>Hello <b>HTML</b></p>".into());
        let message = message_of(&meta(), &body);
        assert!(message.body.contains("Hello"));
        assert!(message.body.contains("HTML"));

        let mut with_file = meta();
        with_file.attachments.push(AttachmentInfo {
            name: "invoice.pdf".into(),
            mime_type: "application/pdf".into(),
            size: 38 * 1024,
            part: "1".into(),
            inline: false,
        });
        let message = message_of(&with_file, &MessageBody::default());
        assert_eq!(message.attachments.len(), 1);
        assert_eq!(message.attachments[0].kind, "PDF");
        assert_eq!(message.attachments[0].size, "38 KB");
    }

    #[test]
    fn format_time_is_local_short() {
        assert_eq!(format_time(0), "");
        assert_eq!(format_time(-5), "");
        assert_eq!(format_list_time(0), "");
        assert_eq!(format_time(86_460).len(), 5);
    }
}

static DRAFT_COUNTER: AtomicU64 = AtomicU64::new(1);

fn new_draft_key() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let counter = DRAFT_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (nanos >> 32) as u32,
        (nanos >> 16) as u16,
        (nanos as u16) & 0x0fff,
        (counter as u16) & 0x0fff,
        (nanos ^ (counter << 20)) & 0xffff_ffff_ffff
    )
}
