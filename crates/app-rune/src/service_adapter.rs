//! Real mail adapter over `mailbox-app-core`'s toolkit-free service and store.

use std::collections::HashMap;
use std::sync::Mutex;

use mailbox_app_core::commands::{self, Undo};
use mailbox_app_core::composer::original::{self, Named, Taken};
use mailbox_app_core::compose::{outgoing, sender, Field, Kind, Recipient, Request, SignatureUse};
use mailbox_app_core::service::{self, Service};
use mailbox_core::contract::model::{
    AccountId, Address, AttachmentInfo, Draft, DraftAttachment, FolderRole, MessageBody, MessageMeta,
    ThreadId, ThreadRow,
};
use mailbox_core::contract::query::{Clause, FolderRef, Query, Term};
use mailbox_core::contract::store::Page;
use mailbox_store::html_to_plain;
use serde_json::json;
use crate::adapter::{
    AccountSummary, DraftInput, FolderItem, MailAdapter, Message, MessageAttachment, SendRequest,
    ThreadDetail, ThreadSummary,
};
use crate::mail::{invitation, list, outbox};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const PAGE_LIMIT: u32 = 400;

pub struct ServiceAdapter {
    service: &'static Service,
    /// Undo history: one stack entry per action, newest last, bounded to 20.
    undo: Mutex<Vec<(Vec<Undo>, String)>>,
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
            dirty,
        }
    }

    fn remember(&self, steps: Vec<Undo>, label: &str) {
        if steps.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.undo.lock() {
            guard.push((steps, label.to_string()));
            if guard.len() > 20 {
                guard.remove(0);
            }
        }
    }

    fn account_map(&self) -> HashMap<AccountId, AccountSummary> {
        self.service
            .accounts()
            .into_iter()
            .map(|account| (account.id, account_summary(&account)))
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
        self.count_unread_query(Self::query_for(folder))
    }

    fn query_for_account(folder: &str, account: i64) -> Query {
        let mut query = Self::query_for(folder);
        if !query
            .clauses
            .iter()
            .any(|clause| matches!(clause.term, Term::Account(_)))
        {
            query.clauses.push(Clause {
                negated: false,
                term: Term::Account(AccountId(account)),
            });
        }
        query
    }

    fn count_unread_query(&self, mut query: Query) -> Option<usize> {
        query.clauses.push(Clause {
            negated: false,
            term: Term::Is(mailbox_core::contract::query::State::Unread),
        });
        self.service
            .block_on(self.service.list_read(move |store| store.count(&query)))
            .ok()
            .map(|count| count.threads as usize)
    }

    fn count_new_query(&self, mut query: Query) -> Option<usize> {
        query.clauses.push(Clause {
            negated: false,
            term: Term::Is(mailbox_core::contract::query::State::Unread),
        });
        query.clauses.push(Clause {
            negated: true,
            term: Term::Is(mailbox_core::contract::query::State::Automated),
        });
        self.service
            .block_on(self.service.list_read(move |store| store.count(&query)))
            .ok()
            .map(|count| count.threads as usize)
    }

    fn count_new_for(&self, folder: &str) -> Option<usize> {
        self.count_new_query(Self::query_for(folder))
    }

    fn summary(&self, row: &ThreadRow, accounts: &HashMap<AccountId, AccountSummary>) -> ThreadSummary {
        let own = accounts.get(&row.account).map(|account| account.address.as_str());
        let sender = shown_sender(&row.senders, own, "Unknown sender");
        let tone = accounts.get(&row.account).map_or(1, |a| a.tone);
        ThreadSummary {
            id: row.id.0.to_string(),
            sender,
            subject: row.subject.clone(),
            snippet: row.snippet.clone(),
            time: format_list_time(row.date),
            account_id: row.account.0,
            account_tone: tone,
            unread: row.unread,
            starred: row.starred,
            attachment: row.has_attachments,
            message_count: row.count as usize,
            automated: row.automated,
        }
    }
}

impl ServiceAdapter {
    /// The real per-account folder tree, with roles, unread counts and total counts when the
    /// store can answer them.
    pub fn folder_tree(&self) -> list::FolderTree {
        folder_tree_for(self.service)
    }

    /// One page of the real folder list, with the store's cursor semantics.
    pub fn threads_page(&self, folder: &str, cursor: &list::PageCursor) -> Vec<ThreadSummary> {
        if folder == "drafts" {
            return self.draft_rows();
        }
        threads_page_for(self.service, folder, cursor)
    }

    /// The full stored raw message source, wrapped as `original_message::info::source_view`.
    pub fn raw_source_json(&self, message_id: &str) -> Option<serde_json::Value> {
        let id = message_id.parse::<i64>().ok()?;
        let message = mailbox_core::contract::model::MessageId(id);
        let meta = self.service.block_on(async {
            let meta = self
                .service
                .list_read(move |store| store.message(message).map(|(_, meta, _)| meta))
                .await?;
            let raw = self
                .service
                .engine
                .raw_message(meta.account, &meta.remote_id)
                .await?;
            Ok::<_, mailbox_core::contract::Error>((meta, raw))
        }).ok()?;
        Some(mailbox_app_core::original_message::info::source_view(
            meta.1,
            None,
            meta.0.date,
        ))
    }

    /// Undo history depth: one entry per remembered action.
    pub fn undo_depth(&self) -> usize {
        self.undo.lock().map(|stack| stack.len()).unwrap_or(0)
    }
}

fn display_sender(address: &Address) -> String {
    address
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| address.email.clone())
}

/// The newest sender whose display name is not blank; a blank sender never hides the others.
fn shown_sender(senders: &[Address], own: Option<&str>, fallback: &str) -> String {
    let mut shown: Vec<&Address> = senders
        .iter()
        .filter(|address| !display_sender(address).trim().is_empty())
        .collect();
    if shown.is_empty() {
        shown = senders.iter().collect();
    }
    shown
        .iter()
        .find(|address| own.is_none_or(|own| !address.email.eq_ignore_ascii_case(own)))
        .or_else(|| shown.first())
        .map(|address| display_sender(address))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn account_summary(account: &mailbox_core::contract::model::Account) -> AccountSummary {
    AccountSummary {
        id: account.id.0,
        name: account.name.clone(),
        address: account.address.clone(),
        tone: account.tone.max(1),
        icon: mailbox_app_core::account_icons::mark(account).0,
    }
}

fn summary_from_row(row: &ThreadRow, accounts: &HashMap<AccountId, AccountSummary>) -> ThreadSummary {
    let own = accounts.get(&row.account).map(|account| account.address.as_str());
    let sender = shown_sender(&row.senders, own, "Unknown sender");
    let tone = accounts.get(&row.account).map_or(1, |a| a.tone);
    ThreadSummary {
        id: row.id.0.to_string(),
        sender,
        subject: row.subject.clone(),
        snippet: row.snippet.clone(),
        time: format_list_time(row.date),
        account_id: row.account.0,
        account_tone: tone,
        unread: row.unread,
        starred: row.starred,
        attachment: row.has_attachments,
        message_count: row.count as usize,
        automated: row.automated,
    }
}

fn folder_tree_for(service: &'static Service) -> list::FolderTree {
    let accounts: HashMap<AccountId, AccountSummary> = service
        .accounts()
        .into_iter()
        .map(|account| {
            (
                account.id,
                account_summary(&account),
            )
        })
        .collect();
    let mut records = Vec::new();
    for account in accounts.values() {
        let folders = service
            .block_on(service.list_read({
                let account = mailbox_core::contract::model::AccountId(account.id);
                move |store| store.folders(account)
            }))
            .unwrap_or_default();
        let account_id = account.id;
        for folder in folders {
            let (unread, total) = match folder.role {
                Some(FolderRole::Inbox) => {
                    let query = Query {
                        clauses: vec![
                            Clause {
                                negated: false,
                                term: Term::Account(mailbox_core::contract::model::AccountId(account_id)),
                            },
                            Clause {
                                negated: false,
                                term: Term::In(FolderRef::Role(FolderRole::Inbox)),
                            },
                        ],
                    };
                    let count = service
                        .block_on(service.list_read(move |store| store.count(&query)))
                        .ok();
                    count.map_or((None, None), |c| (Some(c.unread as usize), Some(c.threads as usize)))
                }
                _ => (None, None),
            };
            records.push(list::FolderRecord {
                account_id,
                account_name: account.name.clone(),
                account_address: account.address.clone(),
                account_tone: account.tone,
                folder_id: folder.id.0,
                path: folder.name.clone(),
                role: folder.role.map(role_name).map(str::to_owned),
                unread,
                total,
            });
        }
    }
    list::build_tree(&records)
}

/// The real per-account folder tree without an adapter reference.
pub fn folder_tree() -> list::FolderTree {
    service::started().map(folder_tree_for).unwrap_or_default()
}

/// One page of a real folder list without an adapter reference.
pub fn threads_page(folder: &str, cursor: &list::PageCursor) -> Vec<ThreadSummary> {
    let Some(service) = service::started() else {
        return Vec::new();
    };
    threads_page_for(service, folder, cursor)
}

fn threads_page_for(
    service: &'static Service,
    folder: &str,
    cursor: &list::PageCursor,
) -> Vec<ThreadSummary> {
    let query = if let Some(rest) = folder.strip_prefix("folder:") {
        let mut parts = rest.splitn(2, ':');
        let account = parts.next().and_then(|id| id.parse::<i64>().ok());
        let name = parts.next().unwrap_or("");
        match account {
            Some(account) => Query {
                clauses: vec![
                    Clause {
                        negated: false,
                        term: Term::Account(mailbox_core::contract::model::AccountId(account)),
                    },
                    Clause {
                        negated: false,
                        term: Term::In(FolderRef::Name(name.to_string())),
                    },
                ],
            },
            None => Query::default(),
        }
    } else {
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
            clauses: vec![Clause {
                negated: false,
                term,
            }],
        }
    };
    let page = Page {
        before: cursor
            .before
            .clone()
            .map(|(time, id)| (time as i64, ThreadId(id.parse::<i64>().unwrap_or(0)))),
        limit: cursor.limit.max(1),
    };
    service
        .block_on(service.list_read(move |store| store.threads(&query, page)))
        .map(|rows| {
            let accounts: HashMap<AccountId, AccountSummary> = service
                .accounts()
                .into_iter()
                .map(|account| {
                    (
                        account.id,
                        account_summary(&account),
                    )
                })
                .collect();
            rows.iter().map(|row| summary_from_row(row, &accounts)).collect()
        })
        .unwrap_or_default()
}

fn format_address(address: &Address) -> String {
    match address.name.as_deref().filter(|name| !name.trim().is_empty()) {
        Some(name) => format!("{name} <{}>", address.email),
        None => address.email.clone(),
    }
}

fn role_name(role: FolderRole) -> &'static str {
    match role {
        FolderRole::Inbox => "inbox",
        FolderRole::Sent => "sent",
        FolderRole::Drafts => "drafts",
        FolderRole::Archive => "archive",
        FolderRole::Spam => "spam",
        FolderRole::Trash => "trash",
        FolderRole::Starred => "starred",
        FolderRole::All => "all",
        FolderRole::Important => "important",
        _ => "other",
    }
}

/// Find a destination Folder by its built-in role, or by `folder:<account>:<id|name>`.
fn folder_lookup(
    folders: &[mailbox_core::contract::model::Folder],
    role: Option<FolderRole>,
    key: &str,
) -> Option<mailbox_core::contract::model::FolderId> {
    if let Some(role) = role {
        return folders.iter().find(|f| f.role == Some(role)).map(|f| f.id);
    }
    let rest = key.strip_prefix("folder:")?;
    let (_, target) = rest.split_once(':')?;
    if let Ok(id) = target.parse::<i64>() {
        if let Some(found) = folders.iter().find(|f| f.id.0 == id) {
            return Some(found.id);
        }
    }
    folders.iter().find(|f| f.name == target).map(|f| f.id)
}

/// The stored raw source of one message as `original_message::info::source_view`, for the shell
/// and `mail.rs` without an adapter reference. `None` in the demo or without a real store.
pub fn raw_source_json(message_id: &str) -> Option<serde_json::Value> {
    let service = service::started()?;
    let id = message_id.parse::<i64>().ok()?;
    let message = mailbox_core::contract::model::MessageId(id);
    let (meta, raw) = service.block_on(async {
        let meta = service
            .list_read(move |store| store.message(message).map(|(_, meta, _)| meta))
            .await?;
        let raw = service
            .engine
            .raw_message(meta.account, &meta.remote_id)
            .await?;
        Ok::<_, mailbox_core::contract::Error>((meta, raw))
    }).ok()?;
    Some(mailbox_app_core::original_message::info::source_view(raw, None, meta.date))
}

/// Requests an asynchronous server search and returns a ticket. Poll with
/// [`poll_server_search`] on the UI thread.
pub fn request_server_search(query: &str, account: Option<i64>) -> u64 {
    server_search::request(query, account)
}

/// The result of a finished server search without a waiter, or `None` while it runs.
pub fn poll_server_search() -> Option<ServerSearchResult> {
    server_search::poll()
}

#[derive(Clone, Debug)]
pub struct ServerSearchResult {
    pub query: String,
    pub account: Option<i64>,
    pub threads: Vec<ThreadSummary>,
    pub failed: bool,
    pub more: bool,
}

mod server_search {
    use super::*;
    use std::sync::OnceLock;

    struct State {
        generation: u64,
        result: Option<ServerSearchResult>,
    }

    fn state() -> &'static Mutex<State> {
        static STATE: OnceLock<Mutex<State>> = OnceLock::new();
        STATE.get_or_init(|| {
            Mutex::new(State {
                generation: 0,
                result: None,
            })
        })
    }

    pub fn request(query: &str, account: Option<i64>) -> u64 {
        let query = query.trim().to_string();
        let generation = match state().lock() {
            Ok(mut guard) => {
                guard.generation += 1;
                guard.result = None;
                guard.generation
            }
            Err(_) => return 0,
        };
        if query.is_empty() {
            if let Ok(mut guard) = state().lock() {
                guard.result = Some(ServerSearchResult {
                    query,
                    account,
                    threads: Vec::new(),
                    failed: false,
                    more: false,
                });
            }
            return generation;
        }
        let Some(service) = service::started() else {
            if let Ok(mut guard) = state().lock() {
                if guard.generation == generation {
                    guard.result = Some(ServerSearchResult {
                        query,
                        account,
                        threads: Vec::new(),
                        failed: true,
                        more: false,
                    });
                }
            }
            return generation;
        };
        service.spawn(async move {
            let parsed = mailbox_core::contract::query::parse(&query);
            let mut found: Vec<ThreadRow> = Vec::new();
            let mut more = false;
            let mut failed = parsed.is_err();
            if let Ok(base) = parsed {
                let accounts: Vec<_> = service
                    .accounts()
                    .into_iter()
                    .map(|a| a.id)
                    .filter(|id| account.is_none_or(|selected| selected == id.0))
                    .collect();
                for account in accounts {
                    let mut clauses = base.clauses.clone();
                    clauses.push(Clause {
                        negated: false,
                        term: Term::Account(account),
                    });
                    let query_for_server = Query { clauses };
                    match service.engine.search_remote(account, &query_for_server, 100).await {
                        Ok((ids, has_more)) => {
                            more |= has_more;
                            if let Ok(rows) = service
                                .list_read(move |store| store.thread_rows(&ids))
                                .await
                            {
                                for row in rows {
                                    if !found.iter().any(|existing| existing.id == row.id) {
                                        found.push(row);
                                    }
                                }
                            }
                        }
                        Err(_) => failed = true,
                    }
                }
            }
            let accounts: HashMap<AccountId, AccountSummary> = service
                .accounts()
                .into_iter()
                .map(|account| {
                    (
                        account.id,
                        account_summary(&account),
                    )
                })
                .collect();
            let mut summaries: Vec<ThreadSummary> = found
                .iter()
                .map(|row| summary_from_row(row, &accounts))
                .collect();
            summaries.sort_by(|a, b| b.time.cmp(&a.time));
            if let Ok(mut guard) = state().lock() {
                if guard.generation == generation {
                    guard.result = Some(ServerSearchResult {
                        query,
                        account,
                        threads: summaries,
                        failed,
                        more,
                    });
                }
            }
        });
        generation
    }

    pub fn poll() -> Option<ServerSearchResult> {
        let mut guard = state().lock().ok()?;
        guard.result.take()
    }
}

impl ServiceAdapter {
    fn draft_rows_scoped(&self, account_filter: Option<i64>) -> Vec<ThreadSummary> {
        let rows = self
            .service
            .block_on(async { self.service.engine.editor_summaries().await })
            .unwrap_or_default();
        let accounts = self.account_map();
        rows.into_iter()
            .filter_map(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .filter_map(|value| {
                let account = value["account"].as_i64().unwrap_or(0);
                if account_filter.is_some_and(|id| id != account) {
                    return None;
                }
                let id = value["id"].as_str().unwrap_or("").to_string();
                let tone = accounts.get(&AccountId(account)).map_or(1, |a| a.tone);
                let subject = value["subject"].as_str().unwrap_or("(No subject)").to_string();
                let snippet = value["snippet"].as_str().unwrap_or("").to_string();
                let updated = value["updated"].as_i64().unwrap_or(0);
                let attachment = value["attachments"].as_u64().unwrap_or(0) > 0;
                let recipient = value["to"]
                    .as_array()
                    .and_then(|list| list.first())
                    .and_then(|name| name.as_str())
                    .filter(|name| !name.trim().is_empty());
                let sender = match recipient {
                    Some(name) => format!("To {name}"),
                    None => "Draft".to_string(),
                };
                Some(ThreadSummary {
                    id: format!("draft:{id}"),
                    sender,
                    subject,
                    snippet,
                    time: format_list_time(updated),
                    account_id: account,
                    account_tone: tone,
                    unread: false,
                    starred: false,
                    attachment,
                    message_count: 1,
                    automated: false,
                })
            })
            .collect()
    }

    fn outbox_rows_scoped(&self, account_filter: Option<i64>, scheduled: bool) -> Vec<ThreadSummary> {
        let accounts = self.account_map();
        let items = self
            .service
            .block_on(async { self.service.engine.outbox().await })
            .unwrap_or_default();
        items
            .into_iter()
            .filter(|item| account_filter.is_none_or(|id| item.account.0 == id))
            .filter(|item| item.scheduled == scheduled)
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
                    account_id: item.account.0,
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
        let mut folders: Vec<FolderItem> = rows
            .into_iter()
            .map(|(id, name, icon)| FolderItem {
                id: id.to_string(),
                name: name.to_string(),
                icon: icon.to_string(),
                count: self.count_for(id),
                new: self.count_new_for(id),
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
                    icon: "clock".into(),
                    count: Some(outbox_count),
                    new: None,
                },
            );
        }
        if scheduled_count > 0 {
            folders.insert(
                5,
                FolderItem {
                    id: "scheduled".into(),
                    name: "Scheduled".into(),
                    icon: "calendar".into(),
                    count: Some(scheduled_count),
                    new: None,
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
                    new: self.count_new_for(&id),
                    id,
                    name,
                    icon: "file".to_string(),
                });
            }
        }
        folders
    }

    fn folders_for(&self, account: Option<i64>) -> Vec<FolderItem> {
        let Some(account_id) = account else {
            return self.folders();
        };
        let rows = [
            ("inbox", "Inbox", "inbox"),
            ("starred", "Starred", "star"),
            ("sent", "Sent", "send"),
            ("drafts", "Drafts", "file"),
            ("archive", "Archive", "archive"),
            ("spam", "Spam", "spam"),
            ("trash", "Trash", "trash"),
        ];
        let mut folders: Vec<FolderItem> = rows
            .into_iter()
            .map(|(id, name, icon)| FolderItem {
                id: id.to_string(),
                name: name.to_string(),
                icon: icon.to_string(),
                count: self.count_unread_query(Self::query_for_account(id, account_id)),
                new: self.count_new_query(Self::query_for_account(id, account_id)),
            })
            .collect();
        let outbox_count = self.outbox_rows_for(Some(account_id), false).len();
        if outbox_count > 0 {
            folders.push(FolderItem {
                id: "outbox".into(),
                name: "Outbox".into(),
                icon: "clock".into(),
                count: Some(outbox_count),
                new: None,
            });
        }
        let scheduled_count = self.outbox_rows_for(Some(account_id), true).len();
        if scheduled_count > 0 {
            folders.push(FolderItem {
                id: "scheduled".into(),
                name: "Scheduled".into(),
                icon: "calendar".into(),
                count: Some(scheduled_count),
                new: None,
            });
        }
        let custom: Vec<String> = self.service.block_on(async {
            self.service
                .list_read(move |store| {
                    let mut found = Vec::new();
                    for folder in store.folders(AccountId(account_id))? {
                        if folder.role.is_none() {
                            found.push(folder.name);
                        }
                    }
                    Ok(found)
                })
                .await
                .unwrap_or_default()
        });
        for name in custom {
            let id = format!("folder:{account_id}:{name}");
            let count = self.count_for(&id);
            let new = self.count_new_for(&id);
            folders.push(FolderItem {
                id,
                name,
                icon: "file".to_string(),
                count,
                new,
            });
        }
        folders
    }

    fn threads_for(&self, account: Option<i64>, folder: &str) -> Vec<ThreadSummary> {
        let Some(account_id) = account else {
            return self.threads(folder);
        };
        if folder == "drafts" {
            return self.draft_rows_scoped(Some(account_id));
        }
        let query = Self::query_for_account(folder, account_id);
        let accounts = self.account_map();
        let page = Page {
            before: None,
            limit: PAGE_LIMIT,
        };
        self.service
            .block_on(self.service.list_read(move |store| store.threads(&query, page)))
            .map(|rows| rows.iter().map(|row| self.summary(row, &accounts)).collect())
            .unwrap_or_default()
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
        let own = account.map(|a| a.address.as_str()).unwrap_or("");
        for (meta, _) in &messages {
            invitation::load_for_message(self.service, meta.id, meta.account, own);
        }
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
            "spam" => {
                // Moving to Spam needs a folder lookup like any named destination.
            }
            _ => {}
        }
        let Ok(numeric) = thread.parse::<i64>() else { return false };
        let thread_id = ThreadId(numeric);
        let dest_role = role_for(destination);
        let src_role = role_for(source);
        let destination = destination.to_owned();
        let source = source.to_owned();
        let lookup = self.service.block_on(self.service.list_read(move |store| {
            let messages = store.thread(thread_id)?;
            let Some((first, _)) = messages.first() else { return Ok(None) };
            let folders = store.folders(first.account)?;
            let dest = folder_lookup(&folders, dest_role, &destination);
            let src = folder_lookup(&folders, src_role, &source);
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
            self.remember(steps, &format!("Bulk {action}"));
        }
        done
    }

    fn undo_latest(&self) -> bool {
        let entry = match self.undo.lock() {
            Ok(mut guard) => guard.pop(),
            Err(_) => return false,
        };
        let Some((steps, _label)) = entry else {
            return false;
        };
        self.service.block_on(async {
            mailbox_app_core::commands::undo(&self.service.engine, steps)
                .await
                .is_ok()
        })
    }

    fn outbox_rows(&self, scheduled: bool) -> Vec<ThreadSummary> {
        self.outbox_rows_scoped(None, scheduled)
    }

    fn outbox_rows_for(&self, account: Option<i64>, scheduled: bool) -> Vec<ThreadSummary> {
        self.outbox_rows_scoped(account, scheduled)
    }

    fn outbox_detail(&self, id: &str) -> Option<ThreadDetail> {
        let raw = id.strip_prefix("outbox-")?.parse::<i64>().ok()?;
        let outbox = mailbox_sync::OutboxId(raw);
        let items = self.service.block_on(async { self.service.engine.outbox().await }).ok()?;
        let item = items.into_iter().find(|item| item.id == outbox)?;
        let accounts = self.account_map();
        let account = accounts.get(&item.account);
        let preview = self
            .service
            .block_on(async { self.service.engine.outbox_preview(outbox).await.ok() });
        let to = item
            .to
            .iter()
            .map(format_address)
            .collect::<Vec<_>>();
        let cc: Vec<String> = preview
            .as_ref()
            .map(|p| p.meta.cc.iter().map(format_address).collect())
            .unwrap_or_default();
        let bcc: Vec<String> = preview
            .as_ref()
            .map(|p| p.meta.bcc.iter().map(format_address).collect())
            .unwrap_or_default();
        let body_text = preview
            .as_ref()
            .map(|p| p.body.text.clone().unwrap_or_default())
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| {
                preview
                    .as_ref()
                    .and_then(|p| p.body.html.as_deref())
                    .map(html_to_plain)
                    .unwrap_or_default()
            });
        let body_html = preview
            .as_ref()
            .and_then(|p| p.body.html.clone())
            .filter(|html| !html.trim().is_empty());
        let attachments: Vec<outbox::OutboxAttachment> = preview
            .as_ref()
            .map(|p| {
                p.meta
                    .attachments
                    .iter()
                    .filter(|a| !a.inline)
                    .map(|a| outbox::OutboxAttachment {
                        name: a.name.clone(),
                        size: a.size,
                        mime_type: a.mime_type.clone(),
                        kind: kind_label(&a.mime_type, &a.name),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (state, reason, failure_kind) = match &item.state {
            mailbox_sync::OutboxState::Sending => ("sending".to_string(), String::new(), String::new()),
            mailbox_sync::OutboxState::Failed(reason) => {
                ("failed".to_string(), reason.clone(), String::new())
            }
            mailbox_sync::OutboxState::Sent => ("sent".to_string(), String::new(), String::new()),
            mailbox_sync::OutboxState::Undone => ("undone".to_string(), String::new(), String::new()),
            mailbox_sync::OutboxState::Queued => ("queued".to_string(), String::new(), String::new()),
        };
        let from = preview
            .as_ref()
            .and_then(|p| p.meta.from.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| account.map(|a| a.address.clone()).unwrap_or_default());
        outbox::remember(outbox::OutboxDetail {
            id: raw,
            thread_id: id.to_string(),
            account_id: item.account.0,
            account_name: account.map(|a| a.name.clone()).unwrap_or_else(|| "Account".into()),
            account_address: account.map(|a| a.address.clone()).unwrap_or_default(),
            account_tone: account.map_or(1, |a| a.tone),
            message_id: item.message_id.clone(),
            from,
            to: to.clone(),
            cc,
            bcc,
            subject: item.subject.clone(),
            send_at: item.send_at,
            send_at_ms: item.send_at_ms,
            state,
            reason: reason.clone(),
            failure_kind,
            scheduled: item.scheduled,
            cancel_on_reply: item.cancel_on_reply,
            undo_window: item.undo_window,
            held_ms: item.held_ms,
            body_text,
            body_html,
            attachments,
        });
        let status = match &item.state {
            mailbox_sync::OutboxState::Failed(reason) => format!("Failed: {reason}"),
            mailbox_sync::OutboxState::Sending => "Sending now".to_string(),
            _ if item.scheduled => "Scheduled".to_string(),
            _ => "Waiting to send".to_string(),
        };
        let body = format!("To: {}\n{status}", to.join(", "));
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
                html: None,
                account: item.account.0,
                to: item.to.clone(),
                cc: Vec::new(),
                bcc: Vec::new(),
                reply_to: Vec::new(),
                message_id: None,
                in_reply_to: None,
                references: Vec::new(),
                list_post: None,
                date: item.send_at,
            }],
        })
    }

    fn save_draft(&self, input: &DraftInput) -> Option<String> {
        let account_id = AccountId(input.account);
        let account = self.service.account(account_id)?;
        let key = input.key.clone().unwrap_or_else(new_draft_key);
        let mut request = request_from_draft(input);
        apply_auto_signature(&mut request, &account, input.signature_auto);
        let mut files = input.attachments.clone();
        let (old_text, existing_files, orig) = self.service.block_on(async {
            let text = self
                .service
                .engine
                .editor(key.clone(), None)
                .await
                .ok()
                .flatten();
            let metadata = self
                .service
                .engine
                .editor_file_metadata(key.clone())
                .await
                .unwrap_or_default();
            let orig = original::for_send(
                &self.service.engine,
                request.kind,
                Named::of(request.message as f64),
                None,
            )
            .await
            .ok()
            .flatten();
            hydrate_original_files(&self.service.engine, &mut files, orig.as_ref()).await;
            (text, metadata, orig)
        });
        let old_revision = old_text
            .as_deref()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
            .and_then(|value| value["revision"].as_i64())
            .unwrap_or(0);
        let revision = input.revision.max(old_revision + 1).max(1);
        let now = jiff::Timestamp::now().as_second();
        let mut positions: Vec<i64> = Vec::with_capacity(files.len());
        let mut next_pos = existing_files
            .iter()
            .map(|(pos, ..)| *pos)
            .max()
            .map_or(0, |max| max + 1);
        for (index, file) in files.iter().enumerate() {
            let preferred = input
                .attachment_positions
                .get(index)
                .copied()
                .filter(|pos| *pos >= 0);
            let mut pos = match preferred {
                Some(pos) => pos,
                None => existing_files
                    .iter()
                    .find(|(pos, name, mime, _)| {
                        !positions.contains(pos)
                            && name == &file.name
                            && mime == &file.mime_type
                    })
                    .map_or_else(
                        || {
                            let pos = next_pos;
                            next_pos += 1;
                            pos
                        },
                        |(pos, ..)| *pos,
                    ),
            };
            if positions.contains(&pos) {
                pos = next_pos;
                next_pos += 1;
            }
            positions.push(pos);
        }
        let attachments_json: Vec<serde_json::Value> = files
            .iter()
            .zip(&positions)
            .map(|(file, pos)| {
                let mut value = json!({
                    "fileId": format!("stored:{pos}"),
                    "name": file.name,
                    "mimeType": file.mime_type,
                    "size": file.data.len(),
                    "state": "ready",
                });
                if let Some(cid) = &file.content_id {
                    value["contentId"] = json!(cid);
                }
                value
            })
            .collect();
        let inline_json: Vec<serde_json::Value> = request
            .inline_files
            .iter()
            .map(|file| json!({"contentId": file.content_id}))
            .collect();
        let kind = kind_name(request.kind);
        let editor = json!({
            "revision": revision,
            "updated": now,
            "kind": kind,
            "account": input.account,
            "recipients": request.recipients.iter().map(|r| json!({
                "name": r.name, "email": r.email, "field": r.field, "invalid": r.invalid
            })).collect::<Vec<_>>(),
            "subject": request.subject,
            "text": request.text,
            "html": request.html,
            "plain": request.plain,
            "message": request.message,
            "at": request.at,
            "from": request.from,
            "signature": request.signature.as_ref().map(signature_value),
            "signatureAuto": input.signature_auto,
            "quoteInText": request.quote_in_text,
            "inlineFiles": inline_json,
            "attachments": attachments_json,
            "thread": input.thread_id.unwrap_or(-1),
        });
        let snippet: String = request
            .text
            .chars()
            .take(160)
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .collect();
        let names: Vec<String> = request
            .recipients
            .iter()
            .filter(|r| r.field == Field::To)
            .map(|r| r.name.clone())
            .collect();
        let summary = json!({
            "id": key,
            "account": input.account,
            "revision": revision,
            "updated": now,
            "subject": request.subject,
            "kind": kind,
            "message": request.message,
            "thread": input.thread_id.unwrap_or(-1),
            "snippet": snippet,
            "to": names,
            "attachments": files.len(),
        });
        let saved = self.service.block_on(async {
            let offset = orig
                .as_ref()
                .map_or(0, |o| outgoing::local_offset(o.meta.date));
            let body = request.body(orig.as_ref().map(|o| (&o.meta, &o.body)), offset);
            let list = |field: Field| -> Vec<Address> {
                request
                    .recipients
                    .iter()
                    .filter(|r| r.field == field && !r.invalid)
                    .map(Recipient::address)
                    .collect()
            };
            let (in_reply_to, references) = match (request.kind, orig.as_ref()) {
                (kind, Some(o)) if kind.is_reply() => (
                    o.meta
                        .message_id
                        .clone()
                        .filter(|id| mailbox_app_core::compose::usable_id(id)),
                    mailbox_app_core::compose::references(&o.meta),
                ),
                _ => (None, Vec::new()),
            };
            let content = Draft {
                from: Some(sender::from(&account, request.from.as_deref())),
                to: list(Field::To),
                cc: list(Field::Cc),
                bcc: list(Field::Bcc),
                subject: request.subject.trim().to_string(),
                text: body.text,
                html: body.html,
                in_reply_to,
                references,
                ..Draft::default()
            };
            let draft = mailbox_sync::EditorDraft {
                key: key.clone(),
                account: account_id,
                revision,
                updated: now,
                editor: editor.to_string(),
                summary: summary.to_string(),
                content,
            };
            let selected = positions.clone();
            let additions: Vec<(i64, DraftAttachment)> =
                positions.iter().copied().zip(files.iter().cloned()).collect();
            self.service
                .engine
                .save_editor_files(draft, None, selected, additions)
                .await
        });
        saved.ok().map(|_| key)
    }

    fn draft_rows(&self) -> Vec<ThreadSummary> {
        self.draft_rows_scoped(None)
    }

    fn load_draft(&self, id: &str) -> Option<DraftInput> {
        let key = id.strip_prefix("draft:")?.to_string();
        let loaded = self.service.block_on(async {
            let text = self
                .service
                .engine
                .editor(key.clone(), None)
                .await
                .ok()
                .flatten()?;
            let metadata = self
                .service
                .engine
                .editor_file_metadata(key.clone())
                .await
                .unwrap_or_default();
            let mut files = Vec::with_capacity(metadata.len());
            let mut positions = Vec::with_capacity(metadata.len());
            for (pos, name, mime, _size) in metadata {
                let file = self
                    .service
                    .engine
                    .editor_file(key.clone(), pos)
                    .await
                    .unwrap_or(DraftAttachment {
                        name,
                        mime_type: mime,
                        data: Vec::new(),
                        content_id: None,
                    });
                files.push(file);
                positions.push(pos);
            }
            Some((text, files, positions))
        });
        let (text, attachments, attachment_positions) = loaded?;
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
        let inline_files: Vec<mailbox_app_core::compose::InlineFile> = value["inlineFiles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                item.get("contentId")
                    .or(Some(item))
                    .and_then(|v| v.as_str())
                    .filter(|id| !id.is_empty())
                    .map(|content_id| mailbox_app_core::compose::InlineFile {
                        content_id: content_id.to_string(),
                    })
            })
            .collect();
        let inline_files = if inline_files.is_empty() {
            attachments
                .iter()
                .filter_map(|file| {
                    file.content_id
                        .as_ref()
                        .map(|id| mailbox_app_core::compose::InlineFile {
                            content_id: id.clone(),
                        })
                })
                .collect()
        } else {
            inline_files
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
            html: value["html"]
                .as_str()
                .filter(|html| !html.is_empty())
                .map(str::to_owned),
            from: value["from"]
                .as_str()
                .filter(|from| !from.is_empty())
                .map(str::to_owned),
            signature: parse_signature(&value["signature"]),
            signature_auto: value["signatureAuto"].as_bool().unwrap_or(false),
            quote_in_text: value["quoteInText"].as_bool().unwrap_or(false),
            inline_files,
            attachments,
            attachment_positions,
            at: value["at"].as_i64(),
            revision: value["revision"].as_i64().unwrap_or(1),
            updated: value["updated"].as_i64().unwrap_or(0),
            thread_id: value["thread"].as_i64().filter(|id| *id >= 0),
        })
    }

    fn delete_draft(&self, key: &str) -> bool {
        let key = key.strip_prefix("draft:").unwrap_or(key).to_string();
        if key.is_empty() {
            return false;
        }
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
        self.search_for(None, input)
    }

    fn search_for(&self, account: Option<i64>, input: &str) -> Vec<ThreadSummary> {
        let mut query = match mailbox_core::contract::query::parse(input) {
            Ok(query) => query,
            Err(_) => return Vec::new(),
        };
        if let Some(account) = account {
            query.clauses.push(Clause {
                negated: false,
                term: Term::Account(AccountId(account)),
            });
        }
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
        let account_id = AccountId(request.account);
        let Some(account) = self.service.account(account_id) else {
            return Err("Choose an account before sending.".into());
        };
        if !self.service.is_demo() && !self.service.has_account(account_id) {
            return Err("Choose an account before sending.".into());
        }
        let mut compose_request = request_from_send(request);
        apply_auto_signature(&mut compose_request, &account, request.signature_auto);
        if let Some(key) = &request.draft_key {
            let input = DraftInput {
                key: Some(key.clone()),
                account: request.account,
                to: request.to.clone(),
                cc: request.cc.clone(),
                bcc: request.bcc.clone(),
                subject: request.subject.clone(),
                body: request.body.clone(),
                plain: request.plain,
                kind: kind_name(request.kind).to_string(),
                original: request.reply.unwrap_or(-1),
                html: request.html.clone(),
                from: request.from.clone(),
                signature: compose_request.signature.clone(),
                signature_auto: false,
                quote_in_text: request.quote_in_text,
                inline_files: request.inline_files.clone(),
                attachments: request.attachments.clone(),
                attachment_positions: request.attachment_positions.clone(),
                at: request.at,
                revision: 0,
                updated: 0,
                thread_id: request.thread_id,
            };
            if self.save_draft(&input).is_none() {
                return Err("Mailbox could not save the draft. Try sending again.".into());
            }
        }
        let mut files = request.attachments.clone();
        let result = self.service.block_on(async {
            let orig = original::to_send(
                &self.service.engine,
                Taken {
                    kind: compose_request.kind,
                    files_added: true,
                    quote_in_text: compose_request.quote_in_text,
                },
                Named::of(compose_request.message as f64),
                None,
            )
            .await?;
            hydrate_original_files(&self.service.engine, &mut files, orig.as_ref()).await;
            let offset = orig
                .as_ref()
                .map_or(0, |o| outgoing::local_offset(o.meta.date));
            let mut draft = compose_request
                .draft(orig.as_ref().map(|o| (&o.meta, &o.body)), offset)
                .map_err(mailbox_core::contract::Error::Invalid)?;
            draft.from = Some(sender::from(&account, compose_request.from.as_deref()));
            draft.attachments = files;
            let reply = orig
                .filter(|o| compose_request.kind.is_reply() && o.meta.account == account_id)
                .and_then(|o| o.answers);
            let watch = mailbox_sync::Watch::default();
            let undo = if compose_request.at.is_some() {
                None
            } else {
                Some(std::time::Duration::from_secs(request.undo_seconds))
            };
            let id = if let Some(key) = &request.draft_key {
                self.service
                    .engine
                    .send_editor(
                        key.clone(),
                        account_id,
                        draft,
                        reply,
                        compose_request.at,
                        watch,
                        undo,
                    )
                    .await?
            } else {
                self.service
                    .engine
                    .send_watched(
                        account_id,
                        draft,
                        reply,
                        compose_request.at,
                        watch,
                        undo,
                    )
                    .await?
            };
            let steps = if request.send_and_archive {
                if let Some(thread) = request
                    .archive_thread
                    .or(request.thread_id)
                    .filter(|id| *id > 0)
                {
                    commands::archive(&self.service.engine, ThreadId(thread))
                        .await
                        .unwrap_or_default()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            Ok::<_, mailbox_core::contract::Error>((id, steps))
        });
        match result {
            Ok((_, steps)) => {
                if !steps.is_empty() {
                    self.remember(steps, "Archived");
                }
                Ok(())
            }
            Err(error) => Err(match error {
                mailbox_core::contract::Error::Offline(_) => {
                    "Mailbox is offline. The message stays in the Outbox.".into()
                }
                mailbox_core::contract::Error::Invalid(message) => message,
                _ => "Mailbox could not queue this message.".into(),
            }),
        }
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

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::New => "new",
        Kind::Reply => "reply",
        Kind::ReplyAll => "replyAll",
        Kind::ReplyList => "replyList",
        Kind::Forward => "forward",
    }
}

fn kind_from_text(text: &str) -> Kind {
    Kind::parse(text).unwrap_or(Kind::New)
}

fn parse_signature(value: &serde_json::Value) -> Option<SignatureUse> {
    if !value.is_object() {
        return None;
    }
    let stored = value
        .get("stored")
        .filter(|stored| !stored.is_null())
        .cloned();
    let html = value
        .get("html")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if stored.is_none() && html.trim().is_empty() {
        return None;
    }
    Some(SignatureUse {
        html,
        below: value
            .get("below")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        stored,
    })
}

fn signature_value(signature: &SignatureUse) -> serde_json::Value {
    json!({
        "html": signature.html,
        "below": signature.below,
        "stored": signature.stored,
    })
}

fn recipients_from_text(to: &str, cc: &str, bcc: &str) -> Vec<Recipient> {
    let mut out = Recipient::typed_list(to);
    for recipient in &mut out {
        recipient.field = Field::To;
    }
    for (text, field) in [(cc, Field::Cc), (bcc, Field::Bcc)] {
        for mut recipient in Recipient::typed_list(text) {
            recipient.field = field;
            out.push(recipient);
        }
    }
    out
}

fn request_from_send(request: &SendRequest) -> Request {
    let recipients = if request.recipients.is_empty() {
        recipients_from_text(&request.to, &request.cc, &request.bcc)
    } else {
        request.recipients.clone()
    };
    Request {
        kind: request.kind,
        account: request.account,
        recipients,
        subject: request.subject.clone(),
        text: request.body.clone(),
        html: request.html.clone(),
        plain: request.plain,
        message: request.reply.unwrap_or(-1),
        at: request.at,
        from: request.from.clone(),
        signature: request.signature.clone(),
        quote_in_text: request.quote_in_text,
        inline_files: request.inline_files.clone(),
    }
}

fn request_from_draft(input: &DraftInput) -> Request {
    let recipients = recipients_from_text(&input.to, &input.cc, &input.bcc);
    Request {
        kind: kind_from_text(&input.kind),
        account: input.account,
        recipients,
        subject: input.subject.clone(),
        text: input.body.clone(),
        html: input.html.clone(),
        plain: input.plain,
        message: input.original,
        at: input.at,
        from: input.from.clone(),
        signature: input.signature.clone(),
        quote_in_text: input.quote_in_text,
        inline_files: input.inline_files.clone(),
    }
}

fn apply_auto_signature(
    request: &mut Request,
    account: &mailbox_core::contract::model::Account,
    auto: bool,
) {
    if request.signature.is_none() && auto {
        let from = sender::from(account, request.from.as_deref());
        request.signature = outgoing::signature_use(account, &from.email, request.kind);
    }
}

async fn hydrate_original_files(
    engine: &mailbox_sync::Engine,
    files: &mut [DraftAttachment],
    original: Option<&original::Original>,
) {
    let Some(original) = original else { return };
    for file in files.iter_mut() {
        if !file.data.is_empty() || file.content_id.is_some() {
            continue;
        }
        let Some(info) = original
            .meta
            .attachments
            .iter()
            .find(|a| !a.inline && a.name == file.name)
        else {
            continue;
        };
        if file.mime_type.is_empty() {
            file.mime_type = info.mime_type.clone();
        }
        if let Ok(bytes) = engine.attachment(original.meta.id, &info.part).await {
            file.data = bytes;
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
        .is_some_and(mailbox_app_core::html::has_remote_content);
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
        html: body.html.clone(),
        account: meta.account.0,
        to: meta.to.clone(),
        cc: meta.cc.clone(),
        bcc: meta.bcc.clone(),
        reply_to: meta.reply_to.clone(),
        message_id: meta.message_id.clone(),
        in_reply_to: meta.in_reply_to.clone(),
        references: meta.references.clone(),
        list_post: meta.list_post.clone(),
        date: meta.date,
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

    fn draft_input(account: i64, subject: &str) -> crate::adapter::DraftInput {
        crate::adapter::DraftInput {
            key: None,
            account,
            to: "dest@example.com".into(),
            cc: String::new(),
            bcc: String::new(),
            subject: subject.into(),
            body: "Draft body".into(),
            plain: true,
            kind: "new".into(),
            original: -1,
            html: None,
            from: None,
            signature: None,
            signature_auto: false,
            quote_in_text: false,
            inline_files: Vec::new(),
            attachments: Vec::new(),
            attachment_positions: Vec::new(),
            at: None,
            revision: 0,
            updated: 0,
            thread_id: None,
        }
    }

    fn send_request(
        account: i64,
        subject: &str,
        at: Option<i64>,
        undo_seconds: u64,
    ) -> crate::adapter::SendRequest {
        crate::adapter::SendRequest {
            account,
            to: "dest@example.com".into(),
            cc: String::new(),
            bcc: String::new(),
            subject: subject.into(),
            body: "Body".into(),
            draft_key: None,
            reply: None,
            at,
            from: None,
            undo_seconds,
            kind: Kind::New,
            html: None,
            plain: true,
            recipients: Vec::new(),
            signature: None,
            signature_auto: false,
            quote_in_text: false,
            inline_files: Vec::new(),
            attachments: Vec::new(),
            attachment_positions: Vec::new(),
            send_and_archive: false,
            archive_thread: None,
            thread_id: None,
        }
    }

    #[test]
    fn service_adapter_scopes_drafts_search_outbox_scheduled_and_counts() {
        use crate::adapter::MailAdapter;
        use mailbox_core::contract::model::{
            Account, Address, Flags, MessageBody, MessageId, MessageMeta,
        };
        use mailbox_core::contract::source::RemoteFolder;
        use mailbox_core::contract::store::Store;

        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let db = data.join("mail.sqlite");
        {
            std::fs::create_dir_all(&data).unwrap();
            let mut store = mailbox_store::SqliteStore::open(&db).unwrap();
            let base = mailbox_app_core::service::test_support::imap_account();
            let account_a = Account {
                name: "One".into(),
                address: "one@example.com".into(),
                tone: 1,
                ..base.clone()
            };
            let account_b = Account {
                name: "Two".into(),
                address: "two@example.com".into(),
                tone: 1,
                ..base
            };
            let id_a = store.add_account(&account_a).unwrap();
            let id_b = store.add_account(&account_b).unwrap();
            let inbox = RemoteFolder {
                remote_id: "INBOX".into(),
                name: "Inbox".into(),
                role: Some(mailbox_core::contract::model::FolderRole::Inbox),
            };
            let folder_a = store.set_folders(id_a, std::slice::from_ref(&inbox)).unwrap()[0].id;
            let folder_b = store.set_folders(id_b, std::slice::from_ref(&inbox)).unwrap()[0].id;
            for (id, folder, remote, subject, date, seen, automated) in [
                (id_a, folder_a, "a-1", "Alpha inbox", 1_794_304_800, false, false),
                (id_a, folder_a, "a-2", "Alpha read", 1_794_304_801, true, false),
                (id_a, folder_a, "a-3", "Alpha machine", 1_794_304_802, false, true),
                (id_b, folder_b, "b-1", "Beta inbox", 1_794_304_803, false, false),
            ] {
                let meta = MessageMeta {
                    id: MessageId(0),
                    account: id,
                    remote_id: remote.into(),
                    message_id: Some(format!("{remote}@example.com")),
                    in_reply_to: None,
                    references: Vec::new(),
                    provider_thread: Some(format!("{remote}-thread")),
                    subject: subject.into(),
                    from: Address {
                        name: Some("Sender".into()),
                        email: "sender@example.com".into(),
                    },
                    reply_to: Vec::new(),
                    to: Vec::new(),
                    cc: Vec::new(),
                    bcc: Vec::new(),
                    date,
                    snippet: subject.into(),
                    flags: Flags {
                        seen,
                        ..Flags::default()
                    },
                    folders: vec![folder],
                    attachments: Vec::new(),
                    automated,
                    list_post: None,
                    size: 10,
                };
                let mut body = MessageBody::default();
                body.text = Some(subject.into());
                store.upsert_message(&meta, &body).unwrap();
            }
        }
        let service: &'static mailbox_app_core::service::Service = Box::leak(Box::new(
            mailbox_app_core::service::test_support::real_service(
                &data,
                std::sync::Arc::new(mailbox_app_core::keyring::Keyring::default()),
            ),
        ));
        let adapter = ServiceAdapter {
            service,
            undo: Mutex::new(Vec::new()),
            dirty: Arc::new(AtomicBool::new(false)),
        };
        let accounts = adapter.accounts();
        assert_eq!(accounts.len(), 2, "seeded accounts load");
        let a = accounts
            .iter()
            .find(|account| account.address == "one@example.com")
            .unwrap()
            .clone();
        let b = accounts
            .iter()
            .find(|account| account.address == "two@example.com")
            .unwrap()
            .clone();
        assert_eq!(a.tone, b.tone, "the two accounts share one tone");

        let all_inbox = adapter.threads_for(None, "inbox");
        let inbox_a = adapter.threads_for(Some(a.id), "inbox");
        let inbox_b = adapter.threads_for(Some(b.id), "inbox");
        assert!(!all_inbox.is_empty());
        assert_eq!(inbox_a.len(), 3);
        assert_eq!(inbox_b.len(), 1);
        assert_eq!(inbox_a.iter().filter(|thread| thread.unread).count(), 2);
        assert!(inbox_a.iter().all(|thread| thread.account_id == a.id));
        assert!(inbox_b.iter().all(|thread| thread.account_id == b.id));
        assert!(inbox_a.iter().all(|thread| thread.subject.starts_with("Alpha")));
        assert!(inbox_b.iter().all(|thread| thread.subject.starts_with("Beta")));

        let folders_a = adapter.folders_for(Some(a.id));
        let inbox_folder = folders_a.iter().find(|folder| folder.id == "inbox").unwrap();
        assert_eq!(
            inbox_folder.count,
            Some(2),
            "inbox count is unread threads (two of three inbox threads)"
        );
        assert_eq!(
            inbox_folder.new,
            Some(1),
            "new count excludes automated mail"
        );
        let folders_b_early = adapter.folders_for(Some(b.id));
        let inbox_b_folder = folders_b_early.iter().find(|folder| folder.id == "inbox").unwrap();
        assert_eq!(inbox_b_folder.count, Some(1));
        assert_eq!(inbox_b_folder.new, Some(1));
        let prefix = format!("folder:{}:", a.id);
        for folder in folders_a.iter().filter(|folder| folder.id.starts_with("folder:")) {
            assert!(folder.id.starts_with(&prefix), "foreign folder {}", folder.id);
        }

        let key_a = adapter.save_draft(&draft_input(a.id, "A draft")).expect("draft a");
        let key_b = adapter.save_draft(&draft_input(b.id, "B draft")).expect("draft b");
        let drafts_a = adapter.threads_for(Some(a.id), "drafts");
        assert!(drafts_a.iter().any(|thread| thread.id == format!("draft:{key_a}")));
        assert!(!drafts_a.iter().any(|thread| thread.id == format!("draft:{key_b}")));
        assert!(drafts_a.iter().all(|thread| thread.account_id == a.id));
        let drafts_b = adapter.threads_for(Some(b.id), "drafts");
        assert!(drafts_b.iter().any(|thread| thread.id == format!("draft:{key_b}")));
        assert!(!drafts_b.iter().any(|thread| thread.id == format!("draft:{key_a}")));
        assert!(drafts_b.iter().all(|thread| thread.account_id == b.id));
        let all_drafts = adapter.threads_for(None, "drafts");
        assert!(all_drafts.iter().any(|thread| thread.id == format!("draft:{key_a}")));
        assert!(all_drafts.iter().any(|thread| thread.id == format!("draft:{key_b}")));

        let search_a = adapter.search_for(Some(a.id), "in:inbox");
        let search_b = adapter.search_for(Some(b.id), "in:inbox");
        assert_eq!(search_a.len(), 3);
        assert_eq!(search_b.len(), 1);
        assert!(search_a.iter().all(|thread| thread.account_id == a.id));
        assert!(search_b.iter().all(|thread| thread.account_id == b.id));
        assert!(search_a.iter().all(|thread| thread.subject.starts_with("Alpha")));
        assert!(search_b.iter().all(|thread| thread.subject.starts_with("Beta")));
        let search_all = adapter.search_for(None, "in:inbox");
        assert!(search_all.iter().any(|thread| thread.account_id == a.id));
        assert!(search_all.iter().any(|thread| thread.account_id == b.id));

        let scheduled_at = jiff::Timestamp::now().as_second() + 3600;
        adapter
            .send_message(&send_request(a.id, "A outbox", None, 3600))
            .expect("queue A outbox");
        adapter
            .send_message(&send_request(b.id, "B outbox", None, 3600))
            .expect("queue B outbox");
        adapter
            .send_message(&send_request(a.id, "A scheduled", Some(scheduled_at), 0))
            .expect("queue A scheduled");
        adapter
            .send_message(&send_request(b.id, "B scheduled", Some(scheduled_at), 0))
            .expect("queue B scheduled");

        let outbox_a = adapter.outbox_rows_for(Some(a.id), false);
        let outbox_b = adapter.outbox_rows_for(Some(b.id), false);
        assert!(outbox_a.iter().any(|thread| thread.subject == "A outbox"));
        assert!(outbox_a.iter().all(|thread| thread.account_id == a.id));
        assert!(!outbox_a.iter().any(|thread| thread.subject == "B outbox"));
        assert!(outbox_b.iter().any(|thread| thread.subject == "B outbox"));
        assert!(!outbox_b.iter().any(|thread| thread.subject == "A outbox"));
        let scheduled_a = adapter.outbox_rows_for(Some(a.id), true);
        let scheduled_b = adapter.outbox_rows_for(Some(b.id), true);
        assert!(scheduled_a.iter().any(|thread| thread.subject == "A scheduled"));
        assert!(!scheduled_a.iter().any(|thread| thread.subject == "B scheduled"));
        assert!(scheduled_b.iter().any(|thread| thread.subject == "B scheduled"));
        assert!(!scheduled_b.iter().any(|thread| thread.subject == "A scheduled"));
        let all_outbox = adapter.outbox_rows_for(None, false);
        assert!(all_outbox.iter().any(|thread| thread.subject == "A outbox"));
        assert!(all_outbox.iter().any(|thread| thread.subject == "B outbox"));
        let all_scheduled = adapter.outbox_rows_for(None, true);
        assert!(all_scheduled.iter().any(|thread| thread.subject == "A scheduled"));
        assert!(all_scheduled.iter().any(|thread| thread.subject == "B scheduled"));

        let folders_a = adapter.folders_for(Some(a.id));
        let folders_b = adapter.folders_for(Some(b.id));
        assert!(
            folders_a.iter().any(|folder| folder.id == "outbox" && folder.count == Some(1)),
            "folders_a {folders_a:?}"
        );
        assert!(
            folders_a.iter().any(|folder| folder.id == "scheduled" && folder.count == Some(1)),
            "folders_a {folders_a:?}"
        );
        assert!(
            folders_b.iter().any(|folder| folder.id == "outbox" && folder.count == Some(1)),
            "folders_b {folders_b:?}"
        );
        assert!(
            folders_b.iter().any(|folder| folder.id == "scheduled" && folder.count == Some(1)),
            "folders_b {folders_b:?}"
        );

        let _ = request_server_search("", Some(a.id));
        let result = poll_server_search().expect("empty server search finishes at once");
        assert_eq!(result.account, Some(a.id));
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
