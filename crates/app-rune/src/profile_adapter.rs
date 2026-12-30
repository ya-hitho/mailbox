//! Read-only profile mail adapter for the Rune alpha.
//!
//! Opens the existing `mail.sqlite` store with the same schema as the Qt app and maps its
//! threads and messages to the shell's simple `MailAdapter` shapes. It never sends, changes
//! flags, marks read or touches the network. `--demo` and headless runs never open this path.

use std::collections::HashMap;
use std::path::Path;

use mailbox_core::contract::model::{AccountId, FolderRole, MessageMeta, ThreadId, ThreadRow};
use mailbox_core::contract::query::{Clause, FolderRef, Query, Term};
use mailbox_core::contract::store::{Page, Store};
use mailbox_store::{html_to_plain, SqliteStore};

use crate::adapter::{
    FolderItem, MailAdapter, Message, ThreadDetail, ThreadSummary,
};

const PAGE_LIMIT: u32 = 200;

pub struct ProfileAdapter {
    store: SqliteStore,
    accounts: HashMap<AccountId, AccountInfo>,
}

#[derive(Clone)]
struct AccountInfo {
    name: String,
    address: String,
    tone: u8,
}

impl ProfileAdapter {
    /// Opens `data/mail.sqlite`. Returns an error text without any address or token.
    pub fn open(data: &Path) -> Result<Self, &'static str> {
        let path = data.join("mail.sqlite");
        if !path.is_file() {
            return Err("the profile has no mail store yet");
        }
        let store = SqliteStore::open_with_cache(&path, 4096).map_err(|_| "the mail store did not open")?;
        let accounts = store
            .accounts()
            .map_err(|_| "the mail store accounts did not load")?
            .into_iter()
            .map(|account| {
                (
                    account.id,
                    AccountInfo {
                        name: account.name,
                        address: account.address,
                        tone: account.tone,
                    },
                )
            })
            .collect();
        Ok(Self { store, accounts })
    }

    fn account(&self, id: AccountId) -> Option<&AccountInfo> {
        self.accounts.get(&id)
    }

    fn query_for(folder: &str) -> Query {
        let term = match folder {
            "starred" => Term::Is(mailbox_core::contract::query::State::Starred),
            "sent" => Term::In(FolderRef::Role(FolderRole::Sent)),
            "drafts" => Term::In(FolderRef::Role(FolderRole::Drafts)),
            "archive" => Term::In(FolderRef::Role(FolderRole::Archive)),
            _ => Term::In(FolderRef::Role(FolderRole::Inbox)),
        };
        Query {
            clauses: vec![Clause {
                negated: false,
                term,
            }],
        }
    }

    fn count_for(&self, folder: &str) -> Option<usize> {
        self.store
            .count(&Self::query_for(folder))
            .ok()
            .map(|count| count.threads as usize)
    }

    fn new_count_for(&self, folder: &str) -> Option<usize> {
        let mut query = Self::query_for(folder);
        query.clauses.push(Clause {
            negated: false,
            term: Term::Is(mailbox_core::contract::query::State::Unread),
        });
        query.clauses.push(Clause {
            negated: true,
            term: Term::Is(mailbox_core::contract::query::State::Automated),
        });
        self.store
            .count(&query)
            .ok()
            .map(|count| count.threads as usize)
    }

    fn summary(&self, row: &ThreadRow) -> ThreadSummary {
        let own = self.account(row.account).map(|account| account.address);
        let display = |address: &Address| {
            address
                .name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| address.email.clone())
        };
        let mut shown: Vec<&Address> = row
            .senders
            .iter()
            .filter(|address| !display(address).trim().is_empty())
            .collect();
        if shown.is_empty() {
            shown = row.senders.iter().collect();
        }
        let sender = shown
            .iter()
            .find(|address| own.as_deref().is_none_or(|own| !address.email.eq_ignore_ascii_case(own)))
            .or_else(|| shown.first())
            .map(|address| display(address))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Unknown sender".to_string());
        let account = self.account(row.account);
        ThreadSummary {
            id: row.id.0.to_string(),
            sender,
            subject: row.subject.clone(),
            snippet: row.snippet.clone(),
            time: format_time(row.date),
            account_id: row.account.0,
            account_tone: account.map_or(1, |a| a.tone.max(1)),
            unread: row.unread,
            starred: row.starred,
            attachment: row.has_attachments,
            message_count: row.count as usize,
        }
    }
}

impl MailAdapter for ProfileAdapter {
    fn folders(&self) -> Vec<FolderItem> {
        vec![
            FolderItem {
                id: "inbox",
                name: "Unified Inbox",
                icon: "inbox",
                count: self.count_for("inbox"),
                new: self.new_count_for("inbox"),
            },
            FolderItem {
                id: "starred",
                name: "Starred",
                icon: "star",
                count: self.count_for("starred"),
                new: self.new_count_for("starred"),
            },
            FolderItem {
                id: "sent",
                name: "Sent",
                icon: "send",
                count: self.count_for("sent"),
                new: self.new_count_for("sent"),
            },
            FolderItem {
                id: "drafts",
                name: "Drafts",
                icon: "file",
                count: self.count_for("drafts"),
                new: self.new_count_for("drafts"),
            },
            FolderItem {
                id: "archive",
                name: "Archive",
                icon: "archive",
                count: self.count_for("archive"),
                new: self.new_count_for("archive"),
            },
        ]
    }

    fn threads(&self, folder: &str) -> Vec<ThreadSummary> {
        let query = Self::query_for(folder);
        let page = Page {
            before: None,
            limit: PAGE_LIMIT,
        };
        self.store
            .threads(&query, page)
            .map(|rows| rows.iter().map(|row| self.summary(row)).collect())
            .unwrap_or_default()
    }

    fn thread(&self, id: &str) -> Option<ThreadDetail> {
        let numeric = id.parse::<i64>().ok()?;
        let row = self
            .store
            .thread_rows(&[ThreadId(numeric)])
            .ok()?
            .into_iter()
            .next()?;
        let messages = self.store.thread(ThreadId(numeric)).ok()?;
        let summary = self.summary(&row);
        let account = self.account(row.account);
        let mapped = messages
            .iter()
            .map(|(meta, body)| message_of(meta, body))
            .collect();
        Some(ThreadDetail {
            id: id.to_string(),
            subject: summary.subject,
            account_name: account
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Account".to_string()),
            account_address: account
                .map(|a| a.address.clone())
                .unwrap_or_default(),
            account_tone: summary.account_tone,
            starred: summary.starred,
            messages: mapped,
        })
    }
}

fn message_of(
    meta: &MessageMeta,
    body: &mailbox_core::contract::model::MessageBody,
) -> Message {
    let from = meta
        .from
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| meta.from.email.clone());
    let text = body
        .text
        .clone()
        .filter(|text| !text.trim().is_empty())
        .or_else(|| {
            body.html
                .as_deref()
                .map(html_to_plain)
                .filter(|text| !text.trim().is_empty())
        })
        .unwrap_or_else(|| {
            if body.missing {
                "The message body is not downloaded yet.".to_string()
            } else {
                "(No text in this message.)".to_string()
            }
        });
    Message {
        id: meta.id.0.to_string(),
        from,
        email: meta.from.email.clone(),
        time: format_time(meta.date),
        body: text,
        attachments: Vec::new(),
    }
}

/// Formats a Unix timestamp as a short UTC time label without locale or timezone data.
pub fn format_time(timestamp: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    let seconds = timestamp % 86_400;
    format!("{:02}:{:02}", seconds / 3_600, (seconds % 3_600) / 60)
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
            from: Address {
                name: Some("Lina".into()),
                email: "lina@example.com".into(),
            },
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
    fn message_maps_text_and_html_fallbacks() {
        let mut body = mailbox_core::contract::model::MessageBody::default();
        body.text = Some("Plain text".into());
        let message = message_of(&meta(), &body);
        assert_eq!(message.from, "Lina");
        assert_eq!(message.email, "lina@example.com");
        assert_eq!(message.time, "01:00");
        assert_eq!(message.body, "Plain text");

        let mut body = mailbox_core::contract::model::MessageBody::default();
        body.html = Some("<p>Hello <b>HTML</b></p>".into());
        let message = message_of(&meta(), &body);
        assert!(message.body.contains("Hello"));
        assert!(message.body.contains("HTML"));

        let body = mailbox_core::contract::model::MessageBody {
            missing: true,
            ..Default::default()
        };
        let message = message_of(&meta(), &body);
        assert!(message.body.contains("not downloaded"));
    }

    #[test]
    fn format_time_is_short_utc() {
        assert_eq!(format_time(0), "");
        assert_eq!(format_time(60), "00:01");
        assert_eq!(format_time(86_460), "00:01");
        assert_eq!(format_time(-5), "");
    }
}
