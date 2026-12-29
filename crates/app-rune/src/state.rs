//! Shell state for the Phase 3 mail-reading alpha.

use rune::TextEdit;

use mailbox_ui_rune::{Layout, Palette};

use std::sync::{Arc, Mutex};

use mailbox_app_core::service::OpenFailure;

use crate::adapter::{AccountSummary, DemoAdapter, EmptyAdapter, MailAdapter, ThreadDetail, ThreadSummary};
use crate::service_adapter::ServiceAdapter;
use crate::appearance::{self, ProfileSession};
use crate::commands::CommandHost;
use crate::{accounts, attachments, booking_flow, calendar, commands, compose, keyboard, settings, theme_editor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    Compact,
    Comfortable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowOnly {
    All,
    Unread,
    Starred,
    Files,
    People,
}

impl ShowOnly {
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All mail",
            Self::Unread => "Unread",
            Self::Starred => "Starred",
            Self::Files => "Files",
            Self::People => "People",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Unread,
            Self::Unread => Self::Starred,
            Self::Starred => Self::Files,
            Self::Files => Self::People,
            Self::People => Self::All,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupBy {
    None,
    Date,
    Sender,
    Account,
}

impl GroupBy {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Date => "Date",
            Self::Sender => "Sender",
            Self::Account => "Account",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::None => Self::Date,
            Self::Date => Self::Sender,
            Self::Sender => Self::Account,
            Self::Account => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStatus {
    Ready,
    Loading,
    Empty,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    pub undo: bool,
    pub seconds_left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    About,
    Compose,
    ViewOptions,
}

#[derive(Clone, Debug)]
pub enum StartupStatus {
    Opening,
    Ready,
    Failed(OpenFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Mail,
    Settings,
    Calendar,
    Accounts,
    Themes,
    BookingFlow,
    Keyboard,
}

pub struct State {
    pub adapter: Box<dyn MailAdapter>,
    pub startup: StartupStatus,
    startup_slot: Arc<Mutex<Option<Result<(), OpenFailure>>>>,
    pub sync_notice: Option<String>,
    pub toast: Option<Toast>,
    pub profile: Option<ProfileSession>,
    pub dark: bool,
    pub layout: Layout,
    pub palette: Palette,
    pub density: Density,
    pub text_scale: f32,
    pub folder: String,
    pub threads: Vec<ThreadSummary>,
    pub visible: Vec<usize>,
    pub query: TextEdit,
    pub selected_thread: Option<String>,
    pub selected_threads: Vec<String>,
    pub current: Option<ThreadDetail>,
    pub expanded: Vec<bool>,
    pub sidebar_open: bool,
    pub account_filter: Option<u8>,
    pub unread_only: bool,
    pub show_only: ShowOnly,
    pub group_by: GroupBy,
    pub show_previews: bool,
    pub allowed_image_senders: Vec<String>,
    pub shown_images: Vec<String>,
    pub relative_timestamps: bool,
    pub dim_read_threads: bool,
    pub internal_domains: Vec<String>,
    pub undo_seconds: u64,
    pub reply_all_default: bool,
    pub server_query: bool,
    pub move_menu_open: bool,
    pub reader_menu_open: bool,
    pub reader_full: bool,
    pub list_status: ListStatus,
    pub dialog: Option<DialogKind>,
    pub motion_scale: f32,
    pub screen: Screen,
    pub commands: commands::CommandsState,
    pub compose: compose::ComposeState,
    pub settings: settings::SettingsState,
    pub calendar: calendar::CalendarState,
    pub accounts: accounts::AccountsState,
    pub theme_editor: theme_editor::ThemeEditorState,
    pub attachments: attachments::AttachmentState,
    pub booking_flow: booking_flow::BookingFlowState,
    pub keyboard: keyboard::KeyboardState,
    pub quit_requested: bool,
    pub last_poll: f64,
    pub last_draft_save: f64,
    pub pending_clipboard: Option<String>,
    pub pending_open_urls: Vec<String>,
}

impl State {
    pub fn init() -> Self {
        let demo = std::env::args().any(|arg| arg == "--demo") || rune::is_headless();
        let startup = appearance::load(demo);
        let theme_id = if startup.dark { "dark" } else { "light" };
        let palette = Palette::load_for(theme_id, startup.layout);
        let store = startup.profile.as_ref().map(ProfileSession::store);
        let settings = settings::SettingsState::from_optional_store(store, demo);
        let adapter: Box<dyn MailAdapter> = if demo {
            Box::new(DemoAdapter::new())
        } else {
            Box::new(EmptyAdapter)
        };
        let startup_status = if demo { StartupStatus::Ready } else { StartupStatus::Opening };
        let mut state = Self {
            adapter,
            startup: startup_status,
            startup_slot: Arc::new(Mutex::new(None)),
            sync_notice: None,
            toast: None,
            profile: startup.profile,
            dark: startup.dark,
            layout: startup.layout,
            palette,
            density: startup.density,
            text_scale: startup.text_scale,
            folder: "inbox".to_string(),
            threads: Vec::new(),
            visible: Vec::new(),
            query: TextEdit::new(""),
            selected_thread: None,
            selected_threads: Vec::new(),
            current: None,
            expanded: Vec::new(),
            sidebar_open: true,
            account_filter: None,
            unread_only: false,
            show_only: ShowOnly::All,
            group_by: GroupBy::None,
            show_previews: true,
            allowed_image_senders: Vec::new(),
            shown_images: Vec::new(),
            relative_timestamps: true,
            dim_read_threads: true,
            internal_domains: Vec::new(),
            undo_seconds: 5,
            reply_all_default: false,
            server_query: false,
            move_menu_open: false,
            reader_menu_open: false,
            reader_full: false,
            list_status: ListStatus::Ready,
            dialog: None,
            motion_scale: startup.motion_scale,
            screen: Screen::Mail,
            commands: commands::CommandsState::new(),
            compose: compose::ComposeState::new(),
            settings,
            calendar: calendar::CalendarState::demo(),
            accounts: accounts::AccountsState::demo(),
            theme_editor: theme_editor::ThemeEditorState::demo(),
            attachments: attachments::AttachmentState::new(),
            booking_flow: booking_flow::BookingFlowState::demo(),
            keyboard: keyboard::KeyboardState::demo(),
            quit_requested: false,
            last_poll: 0.0,
            last_draft_save: 0.0,
            pending_clipboard: None,
            pending_open_urls: Vec::new(),
        };
        if !demo {
            state.begin_start();
        } else {
            state.refresh_threads();
            state.sync_accounts_from_adapter();
        }
        state.apply_settings_snapshot();
        state.sync_keymap();
        state.sync_folder_commands();
        state
    }

    fn sync_accounts_from_adapter(&mut self) {
        if !self.adapter.is_real() {
            return;
        }
        let accounts: Vec<accounts::Account> = self
            .adapter
            .accounts()
            .into_iter()
            .map(|entry| accounts::Account {
                id: entry.id as u64,
                name: entry.name,
                address: entry.address.clone(),
                provider: accounts::Provider::from_address(&entry.address),
                tone: entry.tone as usize,
                health: accounts::Health::Ok,
                note: "Connected".to_string(),
            })
            .collect();
        self.accounts = accounts::AccountsState::new(accounts);
    }

    fn drain_account_changes(&mut self) {
        let Some((id, change)) = self.accounts.last_account_change.take() else {
            return;
        };
        let Some(account) = self.accounts.accounts.iter().find(|a| a.id == id) else {
            return;
        };
        let account_id = id as i64;
        let name = account.name.clone();
        let tone = account.tone as u8;
        let result = match change {
            accounts::AccountChange::Renamed(new_name) => {
                self.adapter.update_account(account_id, &new_name, tone)
            }
            accounts::AccountChange::ToneChosen(new_tone) => {
                self.adapter.update_account(account_id, &name, new_tone as u8)
            }
            accounts::AccountChange::IconChosen(icon) => {
                self.adapter.set_account_icon(account_id, &icon)
            }
            accounts::AccountChange::UnifiedToggled(on) => {
                self.adapter.set_account_unified(account_id, on)
            }
            accounts::AccountChange::ArchiveChosen(folder) => {
                let value = (!folder.is_empty() && folder != "none").then_some(folder);
                self.adapter.set_archive_folder(account_id, value)
            }
            _ => true,
        };
        if !result && self.adapter.is_real() {
            self.show_toast("Mailbox could not save this account change.", false);
        }
    }

    fn apply_settings_snapshot(&mut self) {
        let s = &self.settings;
        self.relative_timestamps = s.relative_timestamps;
        self.dim_read_threads = s.dim_read_threads;
        self.undo_seconds = s.undo_send.seconds().max(0) as u64;
        self.reply_all_default = matches!(s.reply_default, settings::ReplyDefault::ReplyAll);
        self.internal_domains = s
            .internal_domains
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .map(|d| d.trim().trim_start_matches('@').to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();
        self.density = match s.density {
            settings::Density::Compact => Density::Compact,
            settings::Density::Comfortable => Density::Comfortable,
        };
        self.text_scale = s.text_size.scale();
    }

    pub fn begin_start(&mut self) {
        if let Ok(mut slot) = self.startup_slot.lock() {
            *slot = None;
        }
        self.startup = StartupStatus::Opening;
        let slot = Arc::clone(&self.startup_slot);
        mailbox_app_core::service::start_in_background(move |result| {
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(result);
            }
        });
    }

    pub fn retry_startup(&mut self) {
        if matches!(self.startup, StartupStatus::Failed(_)) {
            self.begin_start();
        }
    }

    fn poll_startup(&mut self) -> bool {
        if !matches!(self.startup, StartupStatus::Opening) {
            return false;
        }
        let result = self
            .startup_slot
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        let Some(result) = result else {
            return false;
        };
        match result {
            Ok(()) => {
                self.adapter = Box::new(ServiceAdapter::new());
                self.startup = StartupStatus::Ready;
                self.sync_notice = None;
                self.refresh_threads();
                self.sync_accounts_from_adapter();
                self.sync_keymap();
                self.sync_folder_commands();
            }
            Err(failure) => {
                log_failure(&failure);
                self.startup = StartupStatus::Failed(failure);
            }
        }
        true
    }

    pub fn sync_keymap(&mut self) {
        let (preset, saved) = match self.settings.store() {
            Some(store) => (
                store.get(mailbox_app_core::settings::KEYBOARD_PRESET),
                store
                    .get(mailbox_app_core::settings::KEYBOARD_KEYMAP)
                    .to_string(),
            ),
            None => (String::new(), String::new()),
        };
        let mut session = mailbox_app_core::keymap::KeymapSession::new();
        if !preset.is_empty() || saved != "null" && !saved.is_empty() {
            session.load(&preset, &saved);
        }
        let state = session.state();
        let problems = serde_json::from_str::<serde_json::Value>(&state.table)
            .ok()
            .and_then(|value| value.get("problems").map(|problems| problems.to_string()))
            .unwrap_or_else(|| "[]".to_string());
        self.commands.set_keymap(&state.table, &problems);
    }

    pub fn sync_folder_commands(&mut self) {
        let folders = self
            .adapter
            .folders()
            .into_iter()
            .map(|folder| commands::Command {
                id: format!("folder-{}", folder.id),
                title: folder.name,
                section: "Folders".to_string(),
                shortcut: String::new(),
                hint: String::new(),
                icon: folder.icon,
                action: commands::CommandAction::OpenFolder(folder.id),
                enabled: true,
            })
            .collect();
        self.commands.set_folder_commands(folders);
    }

    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    fn rebuild_palette(&mut self) {
        if self.theme_editor.entries.is_empty() {
            let theme_id = if self.dark { "dark" } else { "light" };
            self.palette = Palette::load_for(theme_id, self.layout);
        } else {
            self.palette = self.theme_editor.active_palette(self.layout, self.dark);
        }
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
        self.rebuild_palette();
    }

    pub fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        self.rebuild_palette();
        if let Some(session) = &self.profile {
            session.set_dark(self.dark);
        }
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.rebuild_palette();
    }

    pub fn cycle_layout(&mut self) {
        self.layout = self.layout.next();
        self.rebuild_palette();
        if let Some(session) = &self.profile {
            session.set_layout(self.layout);
        }
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_open = !self.sidebar_open;
    }

    pub fn folder_title(&self) -> String {
        match self.folder.as_str() {
            "inbox" if self.account_filter.is_some() => "Inbox".to_string(),
            "inbox" => "Unified Inbox".to_string(),
            "starred" => "Starred".to_string(),
            "sent" => "Sent".to_string(),
            "drafts" => "Drafts".to_string(),
            "archive" => "Archive".to_string(),
            "spam" => "Spam".to_string(),
            "trash" => "Trash".to_string(),
            "outbox" => "Outbox".to_string(),
            "scheduled" => "Scheduled".to_string(),
            other => other
                .strip_prefix("folder:")
                .and_then(|rest| rest.split_once(':').map(|(_, name)| name.to_string()))
                .unwrap_or_else(|| other.to_string()),
        }
    }

    pub fn account_name(tone: u8) -> &'static str {
        match tone {
            1 => "Gmail",
            2 => "Fastmail",
            _ => "Work",
        }
    }

    pub fn account_address(tone: u8) -> &'static str {
        match tone {
            1 => "sam@example.com",
            2 => "sam@example.net",
            _ => "sam@example.org",
        }
    }

    pub fn select_account(&mut self, tone: u8) {
        self.screen = Screen::Mail;
        self.account_filter = Some(tone);
        self.folder = "inbox".to_string();
        self.selected_thread = None;
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
    }

    pub fn show_all_accounts(&mut self) {
        self.screen = Screen::Mail;
        self.account_filter = None;
        self.folder = "inbox".to_string();
        self.selected_thread = None;
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
    }

    pub fn open_folder(&mut self, id: &str) {
        self.folder = id.to_string();
        self.server_query = false;
        self.selected_thread = None;
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
    }

    fn show_toast(&mut self, text: impl Into<String>, undo: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            undo,
            seconds_left: if undo { 8.0 } else { 4.0 },
        });
    }

    pub fn is_thread_selected(&self, id: &str) -> bool {
        self.selected_threads.iter().any(|selected| selected == id)
    }

    pub fn toggle_thread_selected(&mut self, id: &str) {
        if let Some(index) = self.selected_threads.iter().position(|selected| selected == id) {
            self.selected_threads.remove(index);
        } else {
            self.selected_threads.push(id.to_string());
        }
    }

    pub fn move_mail_selection(&mut self, delta: isize) {
        if self.visible.is_empty() {
            return;
        }
        let current = self.selected_thread.as_deref().and_then(|selected| {
            self.visible.iter().position(|&index| {
                self.threads.get(index).is_some_and(|thread| thread.id == selected)
            })
        });
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, self.visible.len() as isize - 1) as usize,
            None => 0,
        };
        if let Some(id) = self
            .visible
            .get(next)
            .and_then(|&index| self.threads.get(index))
            .map(|thread| thread.id.clone())
        {
            self.select_thread(&id);
        }
    }

    pub fn toggle_current_unread(&mut self) {
        let Some(id) = self.selected_thread.clone() else { return };
        let unread = self
            .threads
            .iter()
            .find(|thread| thread.id == id)
            .is_some_and(|thread| thread.unread);
        if unread {
            if self.adapter.is_real() && !self.adapter.set_unread(&id, false) {
                self.show_toast("Mailbox could not mark this thread read.", false);
                return;
            }
            for thread in &mut self.threads {
                if thread.id == id {
                    thread.unread = false;
                }
            }
            self.show_toast("Marked read", self.adapter.is_real());
        } else {
            self.mark_current_unread();
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_threads.clear();
    }

    pub fn select_all_visible(&mut self) {
        self.selected_threads = self
            .visible
            .iter()
            .filter_map(|&index| self.threads.get(index).map(|thread| thread.id.clone()))
            .collect();
    }

    pub fn selection_count(&self) -> usize {
        self.selected_threads.len()
    }

    pub fn bulk_action(&mut self, action: &str) {
        let ids = self.selected_threads.clone();
        if ids.is_empty() {
            return;
        }
        let done = if self.adapter.is_real() {
            self.adapter.bulk(&ids, action)
        } else {
            match action {
                "archive" | "trash" | "spam" => {
                    self.threads.retain(|thread| !ids.iter().any(|id| id == &thread.id));
                    ids.len()
                }
                "read" => {
                    for thread in &mut self.threads {
                        if ids.iter().any(|id| id == &thread.id) {
                            thread.unread = false;
                        }
                    }
                    ids.len()
                }
                "unread" => {
                    for thread in &mut self.threads {
                        if ids.iter().any(|id| id == &thread.id) {
                            thread.unread = true;
                        }
                    }
                    ids.len()
                }
                "star" => {
                    for thread in &mut self.threads {
                        if ids.iter().any(|id| id == &thread.id) {
                            thread.starred = true;
                        }
                    }
                    ids.len()
                }
                "unstar" => {
                    for thread in &mut self.threads {
                        if ids.iter().any(|id| id == &thread.id) {
                            thread.starred = false;
                        }
                    }
                    ids.len()
                }
                _ => 0,
            }
        };
        if done == 0 {
            self.show_toast("Mailbox could not change the selected threads.", false);
            return;
        }
        self.selected_threads.clear();
        if self.adapter.is_real() {
            if matches!(action, "archive" | "trash" | "spam") {
                self.selected_thread = None;
                self.current = None;
            }
            self.refresh_threads();
        } else {
            self.apply_filter();
        }
        let label = match action {
            "archive" => "Archived",
            "trash" => "Moved to Trash",
            "spam" => "Moved to Spam",
            "read" => "Marked read",
            "unread" => "Marked unread",
            "star" => "Starred",
            "unstar" => "Unstarred",
            _ => "Updated",
        };
        self.show_toast(format!("{label} {done} threads"), true);
    }

    pub fn open_message_attachment(
        &mut self,
        message_id: &str,
        items: &[crate::adapter::MessageAttachment],
        index: usize,
    ) {
        let mut list = Vec::with_capacity(items.len());
        for item in items {
            let mut attachment = attachments::Attachment::from_message_attachments(
                item.name.clone(),
                item.size_bytes,
                item.mime.clone(),
                item.part.clone(),
            );
            match self.adapter.attachment_bytes(message_id, &item.part) {
                Some(bytes) => {
                    attachment = attachment.with_bytes(&bytes);
                }
                None => {
                    attachment.status = attachments::AttachmentStatus::Failed;
                    attachment.error = Some("Mailbox could not load this file.".to_string());
                }
            }
            list.push(attachment);
        }
        self.attachments.open_for_message(list, index);
    }

    pub fn show_message_images(&mut self, email: &str, once: bool) {
        if once {
            if let Some(id) = self.current.as_ref().and_then(|thread| thread.messages.first()) {
                if !self.shown_images.contains(&id.id) {
                    self.shown_images.push(id.id.clone());
                }
            }
        } else if !self.allowed_image_senders.iter().any(|known| known == email) {
            self.allowed_image_senders.push(email.to_string());
        }
    }

    pub fn message_images_allowed(&self, message: &crate::adapter::Message) -> bool {
        self.allowed_image_senders.iter().any(|email| email == &message.email)
            || self.shown_images.iter().any(|id| id == &message.id)
    }

    pub fn dismiss_toast(&mut self) {
        self.toast = None;
    }

    pub fn undo_last_action(&mut self) {
        if self.adapter.undo_latest() {
            self.toast = Some(Toast {
                text: "Undone".into(),
                undo: false,
                seconds_left: 2.5,
            });
            let selected = self.selected_thread.clone();
            self.refresh_threads();
            if let Some(id) = selected {
                if self.threads.iter().any(|thread| thread.id == id) {
                    self.select_thread(&id);
                }
            }
        } else {
            self.show_toast("Mailbox could not undo this action.", false);
        }
    }

    pub fn refresh_mail(&mut self) {
        self.adapter.retry();
        self.selected_thread = None;
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
    }

    pub fn refresh_threads(&mut self) {
        if self.list_status == ListStatus::Ready {
            self.threads = if self.folder == "outbox" || self.folder == "scheduled" {
                self.adapter.outbox_rows(self.folder == "scheduled")
            } else {
                self.adapter.threads(&self.folder)
            };
        } else {
            self.threads.clear();
        }
        self.apply_filter();
        let keep = self.selected_thread.clone().filter(|id| {
            self.visible
                .iter()
                .any(|&index| self.threads.get(index).is_some_and(|t| t.id == *id))
        });
        if let Some(id) = keep {
            self.select_thread(&id);
        } else if let Some(id) = self
            .visible
            .first()
            .and_then(|&index| self.threads.get(index))
            .map(|thread| thread.id.clone())
        {
            self.select_thread(&id);
        } else {
            self.selected_thread = None;
            self.current = None;
            self.expanded.clear();
        }
    }

    pub fn apply_filter(&mut self) {
        let needle = self.query.text.trim().to_lowercase();
        let account = self.account_filter;
        let unread_only = self.unread_only;
        let show_only = self.show_only;
        let server = self.server_query;
        self.visible = self
            .threads
            .iter()
            .enumerate()
            .filter(|(_, thread)| {
                account.is_none_or(|tone| thread.account_tone == tone)
                    && (!unread_only || thread.unread)
                    && match show_only {
                        ShowOnly::All => true,
                        ShowOnly::Unread => thread.unread,
                        ShowOnly::Starred => thread.starred,
                        ShowOnly::Files => thread.attachment,
                        ShowOnly::People => !thread.automated,
                    }
                    && (server
                        || needle.is_empty()
                        || thread.sender.to_lowercase().contains(&needle)
                        || thread.subject.to_lowercase().contains(&needle)
                        || thread.snippet.to_lowercase().contains(&needle))
            })
            .map(|(index, _)| index)
            .collect();
    }

    pub fn filter_changed(&mut self) {
        let needle = self.query.text.trim().to_string();
        if self.adapter.is_real() && self.folder != "outbox" && self.folder != "scheduled" {
            if needle.is_empty() {
                if self.server_query {
                    self.server_query = false;
                    self.refresh_threads();
                    return;
                }
            } else {
                self.threads = self.adapter.search(&needle);
                self.server_query = true;
            }
        }
        self.apply_filter();
        let keep = self.selected_thread.clone().filter(|id| {
            self.visible
                .iter()
                .any(|&index| self.threads.get(index).is_some_and(|t| t.id == *id))
        });
        if keep.is_none() {
            if let Some(id) = self
                .visible
                .first()
                .and_then(|&index| self.threads.get(index))
                .map(|thread| thread.id.clone())
            {
                self.select_thread(&id);
            } else {
                self.selected_thread = None;
                self.current = None;
                self.expanded.clear();
            }
        }
    }

    pub fn toggle_unread_filter(&mut self) {
        self.unread_only = !self.unread_only;
        self.show_only = if self.unread_only {
            ShowOnly::Unread
        } else {
            ShowOnly::All
        };
        self.filter_changed();
    }

    pub fn set_show_only(&mut self, show_only: ShowOnly) {
        self.show_only = show_only;
        self.unread_only = show_only == ShowOnly::Unread;
        self.filter_changed();
    }

    pub fn reset_view_options(&mut self) {
        self.show_only = ShowOnly::All;
        self.unread_only = false;
        self.group_by = GroupBy::None;
        self.show_previews = true;
        self.filter_changed();
    }

    fn remove_current_from_list(&mut self) {
        let Some(id) = self.selected_thread.clone() else {
            return;
        };
        self.threads.retain(|thread| thread.id != id);
        self.selected_thread = None;
        self.current = None;
        self.expanded.clear();
        self.move_menu_open = false;
        self.reader_menu_open = false;
        self.apply_filter();
        if let Some(next) = self
            .visible
            .first()
            .and_then(|&index| self.threads.get(index))
            .map(|thread| thread.id.clone())
        {
            self.select_thread(&next);
        }
    }

    pub fn outbox_current(&mut self, action: &str) {
        let Some(id) = self.selected_thread.clone() else { return };
        if !id.starts_with("outbox-") {
            return;
        }
        if self.adapter.outbox_act(&id, action) {
            self.selected_thread = None;
            self.current = None;
            self.refresh_threads();
            let label = match action {
                "send-now" | "retry" => "Sending now",
                _ => "Removed from Outbox",
            };
            self.show_toast(label, false);
        } else {
            self.show_toast("Mailbox could not change this message.", false);
        }
    }

    pub fn archive_current(&mut self) {
        if let Some(id) = self.selected_thread.clone() {
            if id.starts_with("outbox-") {
                self.outbox_current("delete");
                return;
            }
            if self.adapter.archive(&id) {
                self.move_menu_open = false;
                self.sync_notice = None;
                self.selected_thread = None;
                self.current = None;
                self.refresh_threads();
                self.show_toast("Archived", true);
                return;
            }
            if self.adapter.is_real() {
                self.sync_notice = Some("Mailbox could not archive this thread.".into());
                self.show_toast("Mailbox could not archive this thread.", false);
                self.move_menu_open = false;
                return;
            }
        }
        self.remove_current_from_list();
        self.show_toast("Archived", false);
    }

    pub fn delete_current(&mut self) {
        if let Some(id) = self.selected_thread.clone() {
            if id.starts_with("outbox-") {
                self.outbox_current("delete");
                return;
            }
            if self.adapter.trash(&id) {
                self.move_menu_open = false;
                self.sync_notice = None;
                self.selected_thread = None;
                self.current = None;
                self.refresh_threads();
                self.show_toast("Moved to Trash", true);
                return;
            }
            if self.adapter.is_real() {
                self.sync_notice = Some("Mailbox could not move this thread to the trash.".into());
                self.show_toast("Mailbox could not move this thread to the trash.", false);
                self.move_menu_open = false;
                return;
            }
        }
        self.remove_current_from_list();
        self.show_toast("Moved to Trash", false);
    }

    pub fn move_current_to(&mut self, folder: &str) {
        if folder == "archive" || folder == "spam" || folder == "trash" {
            if let Some(id) = self.selected_thread.clone() {
                if self.adapter.move_to(&id, folder, &self.folder) {
                    self.move_menu_open = false;
                    self.sync_notice = None;
                    self.selected_thread = None;
                    self.current = None;
                    self.refresh_threads();
                    let text = match folder {
                        "archive" => "Archived",
                        "spam" => "Moved to Spam",
                        _ => "Moved to Trash",
                    };
                    self.show_toast(text, true);
                    return;
                }
                if self.adapter.is_real() {
                    self.sync_notice = Some("Mailbox could not move this thread.".into());
                    self.show_toast("Mailbox could not move this thread.", false);
                    self.move_menu_open = false;
                    return;
                }
            }
            self.remove_current_from_list();
        } else {
            self.move_menu_open = false;
        }
    }

    pub fn mark_current_unread(&mut self) {
        if let Some(id) = self.selected_thread.clone() {
            if self.adapter.is_real() {
                if self.adapter.set_unread(&id, true) {
                    self.show_toast("Marked unread", true);
                } else {
                    self.sync_notice = Some("Mailbox could not mark this thread unread.".into());
                    self.show_toast("Mailbox could not mark this thread unread.", false);
                }
            }
            for summary in &mut self.threads {
                if summary.id == id {
                    summary.unread = true;
                }
            }
        }
        self.reader_menu_open = false;
    }

    pub fn close_reader(&mut self) {
        self.selected_thread = None;
        self.current = None;
        self.expanded.clear();
    }

    pub fn toggle_reader_full(&mut self) {
        self.reader_full = !self.reader_full;
    }

    pub fn open_reply_to_current(&mut self) {
        let mode = if self.reply_all_default {
            crate::compose::Mode::ReplyAll
        } else {
            crate::compose::Mode::Reply
        };
        self.open_compose_for_mode(mode);
    }

    pub fn open_reply_all_to_current(&mut self) {
        self.open_compose_for_mode(crate::compose::Mode::ReplyAll);
    }

    pub fn open_forward_from_current(&mut self) {
        self.open_compose_for_mode(crate::compose::Mode::Forward);
    }

    pub fn save_compose_draft(&mut self) -> bool {
        if !self.compose.open || !self.adapter.is_real() || self.compose.is_locked() {
            return false;
        }
        let has_content = !self.compose.to.text.trim().is_empty()
            || !self.compose.subject.text.trim().is_empty()
            || !self.compose.body.text.trim().is_empty()
            || !self.compose.cc.text.trim().is_empty()
            || !self.compose.bcc.text.trim().is_empty();
        if !has_content {
            return false;
        }
        let kind = match self.compose.mode {
            crate::compose::Mode::New => "new",
            crate::compose::Mode::Reply => "reply",
            crate::compose::Mode::ReplyAll => "replyAll",
            crate::compose::Mode::Forward => "forward",
        };
        let input = crate::adapter::DraftInput {
            key: self.compose.draft_id.clone(),
            account: self.compose.account,
            to: self.compose.to.text.clone(),
            cc: self.compose.cc.text.clone(),
            bcc: self.compose.bcc.text.clone(),
            subject: self.compose.subject.text.clone(),
            body: self.compose.body.text.clone(),
            plain: self.compose.plain_text,
            kind: kind.to_string(),
            original: self.compose.original_message,
        };
        match self.adapter.save_draft(&input) {
            Some(key) => {
                self.compose.draft_id = Some(key);
                self.compose.draft_status = crate::compose::DraftStatus::Saved;
                true
            }
            None => {
                self.compose.draft_status = crate::compose::DraftStatus::Error;
                false
            }
        }
    }

    fn close_compose(&mut self) {
        if self.compose.open && self.adapter.is_real() && !self.compose.is_locked() {
            self.save_compose_draft();
        }
        self.compose.close();
        self.close_dialog();
        if self.folder == "drafts" || self.folder == "outbox" || self.folder == "scheduled" {
            self.refresh_threads();
        }
    }

    fn open_loaded_draft(&mut self, input: crate::adapter::DraftInput) {
        let mut compose = crate::compose::ComposeState::new();
        compose.open = true;
        compose.account = input.account;
        compose.mode = match input.kind.as_str() {
            "reply" => crate::compose::Mode::Reply,
            "replyAll" => crate::compose::Mode::ReplyAll,
            "forward" => crate::compose::Mode::Forward,
            _ => crate::compose::Mode::New,
        };
        compose.to.replace_text(&input.to);
        compose.cc.replace_text(&input.cc);
        compose.bcc.replace_text(&input.bcc);
        if !input.cc.trim().is_empty() {
            compose.show_cc = true;
        }
        if !input.bcc.trim().is_empty() {
            compose.show_bcc = true;
            compose.show_cc = true;
        }
        compose.subject.replace_text(&input.subject);
        compose.body.replace_text(&input.body);
        compose.plain_text = input.plain;
        compose.original_message = input.original;
        compose.draft_id = input.key;
        compose.draft_status = crate::compose::DraftStatus::Saved;
        self.compose = compose;
        self.dialog = Some(DialogKind::Compose);
        self.last_draft_save = self.last_poll;
    }

    fn open_compose_for_mode(&mut self, mode: crate::compose::Mode) {
        let Some(thread) = self.current.clone() else {
            self.open_dialog(DialogKind::Compose);
            return;
        };
        let Some(message) = thread.messages.first() else {
            self.open_dialog(DialogKind::Compose);
            return;
        };
        let recipient = mailbox_app_core::compose::Recipient::typed(&format!(
            "{} <{}>",
            message.from, message.email
        ));
        let recipients: Vec<_> = if mode == crate::compose::Mode::Forward {
            Vec::new()
        } else if mode == crate::compose::Mode::ReplyAll {
            vec![recipient]
        } else {
            vec![recipient]
        };
        let body = if mode == crate::compose::Mode::Forward {
            format!(
                "\n\n---------- Forwarded message ----------\nFrom: {} <{}>\nSubject: {}\n\n{}",
                message.from, message.email, thread.subject, message.body
            )
        } else {
            String::new()
        };
        let account = self
            .adapter
            .accounts()
            .into_iter()
            .find(|entry| entry.tone == thread.account_tone)
            .map(|entry| entry.id)
            .unwrap_or_else(|| self.default_account_id());
        let mut compose = crate::compose::ComposeState::new();
        compose.begin(mode, &thread.subject, &recipients, &body);
        compose.account = account;
        compose.set_internal_domains(self.internal_domains.clone());
        self.compose = compose;
        self.compose.open = true;
        self.dialog = Some(DialogKind::Compose);
    }

    pub fn select_thread(&mut self, id: &str) {
        if id.starts_with("draft:") {
            if let Some(input) = self.adapter.load_draft(id) {
                self.open_loaded_draft(input);
            }
            return;
        }
        let was_unread = self
            .threads
            .iter()
            .find(|thread| thread.id == id)
            .is_some_and(|thread| thread.unread);
        self.selected_thread = Some(id.to_string());
        self.current = if id.starts_with("outbox-") {
            self.adapter.outbox_detail(id)
        } else {
            self.adapter.thread(id)
        };
        if was_unread && self.adapter.is_real() && !id.starts_with("outbox-") {
            let _ = self.adapter.mark_read(id);
            for summary in &mut self.threads {
                if summary.id == id {
                    summary.unread = false;
                }
            }
        }
        self.expanded = vec![
            true;
            self.current
                .as_ref()
                .map_or(0, |thread| thread.messages.len())
        ];
    }

    pub fn toggle_message(&mut self, index: usize) {
        if let Some(open) = self.expanded.get_mut(index) {
            *open = !*open;
        }
    }

    pub fn toggle_star(&mut self) {
        let Some(id) = self.selected_thread.clone() else {
            return;
        };
        let Some(thread) = self.current.as_mut() else {
            return;
        };
        let starred = !thread.starred;
        if self.adapter.is_real() {
            if self.adapter.set_starred(&id, starred) {
                self.show_toast(if starred { "Starred" } else { "Unstarred" }, true);
            } else {
                self.sync_notice = Some("Mailbox could not change the star.".into());
                self.show_toast("Mailbox could not change the star.", false);
            }
        }
        if let Some(thread) = self.current.as_mut() {
            thread.starred = starred;
        }
        for summary in &mut self.threads {
            if summary.id == id {
                summary.starred = starred;
            }
        }
    }

    pub fn set_list_status(&mut self, status: ListStatus) {
        self.list_status = status;
        if status == ListStatus::Ready {
            self.refresh_threads();
        } else {
            self.threads.clear();
            self.visible.clear();
            self.selected_thread = None;
            self.current = None;
            self.expanded.clear();
        }
    }

    pub fn compose_account(&self) -> AccountSummary {
        let accounts = self.adapter.accounts();
        accounts
            .iter()
            .find(|account| account.id == self.compose.account)
            .or_else(|| {
                self.account_filter
                    .and_then(|tone| accounts.iter().find(|account| account.tone == tone))
            })
            .or_else(|| accounts.first())
            .cloned()
            .unwrap_or(AccountSummary {
                id: 1,
                name: "Gmail".into(),
                address: "sam@example.com".into(),
                tone: 1,
            })
    }

    fn default_account_id(&self) -> i64 {
        let accounts = self.adapter.accounts();
        self.account_filter
            .and_then(|tone| accounts.iter().find(|account| account.tone == tone))
            .or_else(|| accounts.first())
            .map(|account| account.id)
            .unwrap_or(1)
    }

    pub fn open_dialog(&mut self, dialog: DialogKind) {
        if dialog == DialogKind::Compose && !self.compose.open {
            let account = self.default_account_id();
            self.compose.start_new();
            self.compose.account = account;
            self.compose.set_internal_domains(self.internal_domains.clone());
            self.compose.plain_text = self.settings.compose_plain_text;
            self.last_draft_save = self.last_poll;
        }
        self.dialog = Some(dialog);
    }

    pub fn close_dialog(&mut self) {
        self.dialog = None;
    }
}

impl compose::ComposeHost for State {
    fn compose(&self) -> &compose::ComposeState {
        &self.compose
    }

    fn compose_mut(&mut self) -> &mut compose::ComposeState {
        &mut self.compose
    }

    fn close_compose_dialog(&mut self) {
        self.close_compose();
    }

    fn done_compose_dialog(&mut self) {
        self.compose.done();
        self.close_dialog();
    }
}

impl settings::SettingsHost for State {
    fn settings(&self) -> &settings::SettingsState {
        &self.settings
    }

    fn settings_mut(&mut self) -> &mut settings::SettingsState {
        &mut self.settings
    }

    fn settings_back(&mut self) {
        self.screen = Screen::Mail;
    }

    fn theme_cards(&self) -> Vec<settings::ThemeCard> {
        self.theme_editor
            .entries
            .iter()
            .map(|entry| {
                let dot = entry
                    .dark_eval
                    .color("accent")
                    .and_then(theme_editor::token_color)
                    .unwrap_or_else(|| self.palette().accent_solid());
                settings::ThemeCard {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    origin: entry.origin.clone(),
                    active: entry.id == self.theme_editor.active_id,
                    dot,
                    warns: !entry.dark_eval.passes_aaa(),
                }
            })
            .collect()
    }

    fn active_light_theme(&self) -> String {
        self.theme_editor.active_id_light.clone()
    }

    fn activate_theme(&mut self, id: &str) {
        let outcome = self
            .theme_editor
            .apply(theme_editor::ThemeEditorAction::ActivateTheme(id.to_string()));
        <Self as theme_editor::ThemeEditorHost>::theme_editor_applied(self, outcome);
    }

    fn set_light_theme(&mut self, id: &str) {
        let outcome = self
            .theme_editor
            .apply(theme_editor::ThemeEditorAction::SetLightTheme(id.to_string()));
        <Self as theme_editor::ThemeEditorHost>::theme_editor_applied(self, outcome);
    }

    fn open_theme_editor_for(&mut self, id: Option<&str>) {
        let action = match id {
            Some(id) => theme_editor::ThemeEditorAction::SelectTheme(id.to_string()),
            None => theme_editor::ThemeEditorAction::NewTheme,
        };
        let outcome = self.theme_editor.apply(action);
        <Self as theme_editor::ThemeEditorHost>::theme_editor_applied(self, outcome);
        self.screen = Screen::Themes;
    }

    fn settings_applied(&mut self, outcome: settings::ApplyOutcome) {
        if let settings::ApplyOutcome::Section(section) = outcome {
            match section {
                settings::Section::Accounts => self.screen = Screen::Accounts,
                settings::Section::Keyboard => self.screen = Screen::Keyboard,
                _ => self.screen = Screen::Settings,
            }
            return;
        }
        if let settings::ApplyOutcome::Applied { change, .. } = outcome {
            match change {
                settings::SettingsChange::Mode(mode) => {
                    let dark = match mode {
                        mailbox_app_core::settings::ThemeMode::System => appearance::system_dark(),
                        other => settings::theme_is_dark(other, self.dark),
                    };
                    self.set_dark(dark);
                }
                settings::SettingsChange::Layout(layout) => self.set_layout(layout),
                settings::SettingsChange::Density(density) => {
                    self.density = match density {
                        settings::Density::Compact => Density::Compact,
                        settings::Density::Comfortable => Density::Comfortable,
                    };
                }
                settings::SettingsChange::TextSize(size) => {
                    self.text_scale = size.scale();
                }
                settings::SettingsChange::RelativeTimestamps(on) => {
                    self.relative_timestamps = on;
                }
                settings::SettingsChange::DimReadThreads(on) => {
                    self.dim_read_threads = on;
                }
                settings::SettingsChange::UndoSend(undo) => {
                    self.undo_seconds = undo.seconds().max(0) as u64;
                }
                settings::SettingsChange::ReplyDefault(reply) => {
                    self.reply_all_default = matches!(reply, settings::ReplyDefault::ReplyAll);
                }
                settings::SettingsChange::InternalDomains(_) => {
                    self.apply_settings_snapshot();
                    if self.compose.open {
                        self.compose.set_internal_domains(self.internal_domains.clone());
                    }
                }
                settings::SettingsChange::PlainText(on) => {
                    if self.compose.open {
                        self.compose.plain_text = on;
                    }
                }
                settings::SettingsChange::MarkExternal(_) => {}
                settings::SettingsChange::Motion(pref) => {
                    self.motion_scale = match pref {
                        settings::MotionPreference::Reduced => 0.0,
                        settings::MotionPreference::Full => 1.0,
                        settings::MotionPreference::System => 1.0,
                    };
                }
                settings::SettingsChange::OpenAccounts => {
                    self.screen = Screen::Accounts;
                    self.settings.section = settings::Section::Accounts;
                }
                settings::SettingsChange::AddAccount => {
                    self.screen = Screen::Accounts;
                    self.settings.section = settings::Section::Accounts;
                    self.accounts.open_add_account(false);
                }
                settings::SettingsChange::OpenThemes => {
                    self.screen = Screen::Themes;
                }
                settings::SettingsChange::OpenKeyboard => {
                    self.screen = Screen::Keyboard;
                    self.settings.section = settings::Section::Keyboard;
                }
                _ => {}
            }
        }
    }
}

impl calendar::CalendarHost for State {
    fn calendar(&self) -> &calendar::CalendarState {
        &self.calendar
    }

    fn calendar_mut(&mut self) -> &mut calendar::CalendarState {
        &mut self.calendar
    }

    fn open_booking_flow(&mut self) {
        self.screen = Screen::BookingFlow;
    }
}

impl accounts::AccountsHost for State {
    fn accounts(&self) -> &accounts::AccountsState {
        &self.accounts
    }

    fn accounts_mut(&mut self) -> &mut accounts::AccountsState {
        &mut self.accounts
    }

    fn outbox_unsent(&self, _account_id: u64) -> usize {
        self.adapter.outbox_rows(false).len()
    }

    fn local_drafts(&self, _account_id: u64) -> usize {
        self.adapter.draft_rows().len()
    }

    fn scanner_rows(&self) -> Vec<accounts::ScannerRow> {
        Vec::new()
    }

    fn open_url(&mut self, url: String) {
        self.pending_open_urls.push(url);
    }

    fn copy_text(&mut self, text: String) {
        self.pending_clipboard = Some(text);
    }

    fn open_outbox(&mut self) {
        self.screen = Screen::Mail;
        self.open_folder("outbox");
    }

    fn open_notifications(&mut self, account_id: u64) {
        self.accounts.select_account(account_id);
        self.screen = Screen::Settings;
        self.settings.section = settings::Section::Notifications;
    }

    fn open_signature_window(&mut self, account_id: u64, _address: String, _name: String) {
        self.accounts.select_account(account_id);
        self.screen = Screen::Accounts;
    }

    fn open_bridge(&mut self) {
        self.screen = Screen::Accounts;
        self.show_toast("Install and start Proton Bridge, then connect again.", false);
    }
}

impl theme_editor::ThemeEditorHost for State {
    fn theme_editor(&self) -> &theme_editor::ThemeEditorState {
        &self.theme_editor
    }

    fn theme_editor_mut(&mut self) -> &mut theme_editor::ThemeEditorState {
        &mut self.theme_editor
    }

    fn theme_editor_applied(&mut self, outcome: theme_editor::ThemeEditorOutcome) {
        use theme_editor::ThemeEditorOutcome;
        match outcome {
            ThemeEditorOutcome::Saved { used: true, .. }
            | ThemeEditorOutcome::Imported { used: true, .. } => {
                let id = self.theme_editor.active_id.clone();
                if id == "dark" || id == "light" || id == "dark-stock" || id == "light-stock" {
                    self.dark = id.contains("dark");
                }
                self.rebuild_palette();
            }
            ThemeEditorOutcome::Activated(id) => {
                if id == "dark" || id == "light" || id == "dark-stock" || id == "light-stock" {
                    self.dark = id.contains("dark");
                }
                self.rebuild_palette();
            }
            ThemeEditorOutcome::LightThemeSet(id) => {
                if !id.is_empty() {
                    self.theme_editor.active_id_light = id;
                }
                self.rebuild_palette();
            }
            ThemeEditorOutcome::Saved { .. }
            | ThemeEditorOutcome::Imported { .. }
            | ThemeEditorOutcome::Reverted => {
                if self.screen == Screen::Themes {
                    self.screen = Screen::Mail;
                }
            }
            _ => {}
        }
    }
}

impl attachments::AttachmentHost for State {
    fn attachment_state(&self) -> &attachments::AttachmentState {
        &self.attachments
    }

    fn attachment_state_mut(&mut self) -> &mut attachments::AttachmentState {
        &mut self.attachments
    }
}

impl booking_flow::BookingFlowHost for State {
    fn booking_flow(&self) -> &booking_flow::BookingFlowState {
        &self.booking_flow
    }

    fn booking_flow_mut(&mut self) -> &mut booking_flow::BookingFlowState {
        &mut self.booking_flow
    }
}

impl keyboard::KeyboardHost for State {
    fn keyboard(&self) -> &keyboard::KeyboardState {
        &self.keyboard
    }

    fn keyboard_mut(&mut self) -> &mut keyboard::KeyboardState {
        &mut self.keyboard
    }

    fn keyboard_saved(&mut self, save: keyboard::KeyboardSave) {
        if let Some(store) = self.settings.store().cloned() {
            let _ = store.set(
                mailbox_app_core::settings::KEYBOARD_PRESET,
                save.preset,
            );
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&save.saved) {
                let _ = store.set(mailbox_app_core::settings::KEYBOARD_KEYMAP, value);
            }
        }
        self.sync_keymap();
    }
}

impl commands::CommandHost for State {
    fn commands(&self) -> &commands::CommandsState {
        &self.commands
    }

    fn commands_mut(&mut self) -> &mut commands::CommandsState {
        &mut self.commands
    }

    fn ui_palette(&self) -> &Palette {
        self.palette()
    }

    fn ui_text_scale(&self) -> f32 {
        self.text_scale
    }

    fn apply_command(&mut self, action: commands::CommandAction) {
        match action {
            commands::CommandAction::OpenFolder(folder) => {
                self.screen = Screen::Mail;
                self.open_folder(&folder);
            }
            commands::CommandAction::Compose => self.open_dialog(DialogKind::Compose),
            commands::CommandAction::Settings => self.screen = Screen::Settings,
            commands::CommandAction::CycleTheme => self.toggle_theme(),
            commands::CommandAction::CycleLayout => self.cycle_layout(),
            commands::CommandAction::ToggleSidebar => self.toggle_sidebar(),
            commands::CommandAction::ToggleStar => self.toggle_star(),
            commands::CommandAction::FocusSearch => self.query.focused = true,
            commands::CommandAction::KeyboardShortcuts => self.commands.open_shortcuts(),
            commands::CommandAction::Quit => self.quit_requested = true,
            commands::CommandAction::Reply => self.open_reply_to_current(),
            commands::CommandAction::ReplyAll => self.open_reply_all_to_current(),
            commands::CommandAction::Forward => self.open_forward_from_current(),
            commands::CommandAction::ForwardAttachment => self.open_forward_from_current(),
            commands::CommandAction::Archive => self.archive_current(),
            commands::CommandAction::Move => self.move_menu_open = true,
            commands::CommandAction::MarkUnread => self.mark_current_unread(),
            commands::CommandAction::AllMailFromSender => {
                if let Some(email) = self
                    .current
                    .as_ref()
                    .and_then(|thread| thread.messages.first())
                    .map(|message| message.email.clone())
                {
                    self.query.replace_text(&format!("from:{email}"));
                    self.screen = Screen::Mail;
                    self.filter_changed();
                }
            }
            commands::CommandAction::SaveAsPdf => {
                self.show_toast("Save as PDF is not available in this build yet.", false);
            }
            commands::CommandAction::Select => {
                if let Some(id) = self.selected_thread.clone() {
                    self.toggle_thread_selected(&id);
                }
            }
            commands::CommandAction::SelectUnread => {
                self.selected_threads = self
                    .visible
                    .iter()
                    .filter_map(|&index| self.threads.get(index))
                    .filter(|thread| thread.unread)
                    .map(|thread| thread.id.clone())
                    .collect();
            }
            commands::CommandAction::SelectAll => self.select_all_visible(),
            commands::CommandAction::Noop => {}
        }
    }
}

/// Global unhandled-key shortcuts. Focused text fields consume typed text first.
pub fn on_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    use rune::Key;

    if s.attachments.preview.open {
        return s.attachments.preview.handle_key(ev);
    }
    if s.commands.palette_open {
        match ev.key {
            Key::Escape => {
                s.commands.close_palette();
                return true;
            }
            Key::Down => {
                s.commands.move_selection(1);
                return true;
            }
            Key::Up => {
                s.commands.move_selection(-1);
                return true;
            }
            Key::Enter => {
                if let Some(action) = s.commands.activate_selected() {
                    s.apply_command(action);
                }
                return true;
            }
            _ => {}
        }
    }
    if s.commands.sheet_open && matches!(ev.key, Key::Escape) {
        s.commands.close_shortcuts();
        return true;
    }
    if s.dialog == Some(DialogKind::Compose) && s.compose.open {
        if matches!(ev.key, Key::Escape) && !s.compose.is_locked() {
            s.close_compose();
            return true;
        }
        return false;
    }
    if ev.is_command('k') {
        s.commands.open_palette();
        return true;
    }
    if ev.is_command(',') {
        s.screen = Screen::Settings;
        return true;
    }
    if ev.is_command('q') {
        tx.quit();
        return true;
    }
    if s.screen == Screen::Mail && s.selection_count() > 0 {
        if matches!(ev.key, Key::Escape) {
            s.clear_selection();
            return true;
        }
        if ev.is_command('a') {
            s.select_all_visible();
            return true;
        }
        if matches!(&ev.key, Key::Text(text) if text == "x") {
            if let Some(id) = s.selected_thread.clone() {
                s.toggle_thread_selected(&id);
            }
            return true;
        }
        if matches!(&ev.key, Key::Text(text) if text == "e") {
            s.bulk_action("archive");
            return true;
        }
        if matches!(ev.key, Key::Delete | Key::Backspace) {
            s.bulk_action("trash");
            return true;
        }
    }
    if s.screen == Screen::Mail && s.dialog.is_none() && !s.commands.palette_open {
        if matches!(&ev.key, Key::Text(text) if text == "x") {
            if let Some(id) = s.selected_thread.clone() {
                s.toggle_thread_selected(&id);
                return true;
            }
        }
    }
    if s.screen == Screen::Settings && matches!(ev.key, Key::Escape) {
        s.screen = Screen::Mail;
        return true;
    }
    if s.screen == Screen::Mail && s.dialog.is_some() && matches!(ev.key, Key::Escape) {
        s.close_dialog();
        return true;
    }
    if s.screen == Screen::Calendar {
        return false;
    }
    if s.screen != Screen::Mail {
        return false;
    }
    if ev.mods.is_empty() && s.dialog.is_none() {
        match ev.key {
            Key::Down => {
                s.move_mail_selection(1);
                return true;
            }
            Key::Up => {
                s.move_mail_selection(-1);
                return true;
            }
            Key::Delete => {
                s.delete_current();
                return true;
            }
            _ => {}
        }
    }
    if let Key::Text(text) = &ev.key {
        if ev.mods.is_empty() {
            let key = text.to_ascii_lowercase();
            match key.as_str() {
                "?" => {
                    s.commands.open_shortcuts();
                    return true;
                }
                "c" => {
                    s.open_dialog(DialogKind::Compose);
                    return true;
                }
                "/" => {
                    s.query.focused = true;
                    return true;
                }
                "l" => {
                    s.toggle_sidebar();
                    return true;
                }
                "s" => {
                    s.toggle_star();
                    return true;
                }
                "j" => {
                    s.move_mail_selection(1);
                    return true;
                }
                "k" => {
                    s.move_mail_selection(-1);
                    return true;
                }
                "e" => {
                    s.archive_current();
                    return true;
                }
                "u" => {
                    s.toggle_current_unread();
                    return true;
                }
                "r" => {
                    s.open_reply_to_current();
                    return true;
                }
                _ => {}
            }
        }
    }
    false
}

/// Per-frame poll: closes the window on a requested quit and advances compose timers.
pub fn poll(s: &mut State, now: f64, tx: &mut rune::Tx) -> bool {
    let dt = if now >= s.last_poll { now - s.last_poll } else { 0.0 };
    s.last_poll = now;
    if s.quit_requested {
        tx.quit();
    }
    let mut expired = false;
    if let Some(toast) = s.toast.as_mut() {
        toast.seconds_left -= dt.max(0.0) as f32;
        if toast.seconds_left <= 0.0 {
            expired = true;
        }
    }
    if expired {
        s.toast = None;
    }
    if s.poll_startup() {
        return true;
    }
    let mut changed = expired;
    s.drain_account_changes();
    if let Some(text) = s.pending_clipboard.take() {
        tx.copy(text);
    }
    for url in std::mem::take(&mut s.pending_open_urls) {
        let _ = tx.open_url(&url);
    }
    if s.adapter.take_dirty()
        && matches!(s.startup, StartupStatus::Ready)
        && s.screen == Screen::Mail
        && !s.compose.open
    {
        s.refresh_threads();
        changed = true;
    }
    if s.attachments.preview.open {
        let elapsed = (dt.max(0.0) * 1000.0).round() as u64;
        if s.attachments.preview.tick(elapsed) {
            changed = true;
        }
    }
    if s.screen == Screen::Themes {
        let elapsed = (dt.max(0.0) * 1000.0).round() as u64;
        if s.theme_editor.tick(elapsed) {
            changed = true;
        }
    }
    if s.compose.open {
        let before = s.compose.phase.clone();
        if s.adapter.is_real() && now - s.last_draft_save >= 3.0 && !s.compose.is_locked() {
            s.last_draft_save = now;
            if s.save_compose_draft() {
                changed = true;
            }
        }
        s.compose.tick((dt.max(0.0) * 1000.0).round() as u64);
        if matches!(s.compose.phase, compose::SendPhase::Sending) {
            let result = if s.adapter.is_real() {
                let request = s.compose.request();
                let text = |field: mailbox_app_core::compose::Field| {
                    let mut lines = Vec::new();
                    for recipient in &request.recipients {
                        if recipient.field == field {
                            if recipient.name != recipient.email {
                                lines.push(format!("{} <{}>", recipient.name, recipient.email));
                            } else {
                                lines.push(recipient.email.clone());
                            }
                        }
                    }
                    lines.join(", ")
                };
                s.adapter.send_message(&crate::adapter::SendRequest {
                    account: request.account,
                    to: text(mailbox_app_core::compose::Field::To),
                    cc: text(mailbox_app_core::compose::Field::Cc),
                    bcc: text(mailbox_app_core::compose::Field::Bcc),
                    subject: request.subject,
                    body: request.text,
                    draft_key: s.compose.draft_id.clone(),
                    reply: if request.message >= 0 {
                        Some(request.message)
                    } else {
                        None
                    },
                    at: request.at,
                    from: request.from.clone(),
                    undo_seconds: s.undo_seconds,
                })
            } else {
                Ok(())
            };
            if result.is_ok() && s.adapter.is_real() {
                s.compose.draft_id = None;
                s.compose.draft_status = crate::compose::DraftStatus::None;
                s.show_toast("Message sent", false);
            } else if let Err(message) = &result {
                s.show_toast(message.clone(), false);
            }
            s.compose.finish_send(result);
        }
        if s.compose.phase != before {
            changed = true;
        }
    }
    changed
}

fn scene_settings(state: &mut State) {
    state.screen = Screen::Settings;
}

fn scene_calendar(state: &mut State) {
    state.screen = Screen::Calendar;
    state.calendar.set_mode(calendar::CalendarMode::Week);
}

fn scene_bookings(state: &mut State) {
    state.screen = Screen::Calendar;
    state.calendar.set_mode(calendar::CalendarMode::Bookings);
}

fn scene_compose(state: &mut State) {
    state.open_dialog(DialogKind::Compose);
}

fn scene_palette(state: &mut State) {
    state.commands.open_palette();
}

fn scene_shortcuts(state: &mut State) {
    state.commands.open_shortcuts();
}

fn scene_accounts(state: &mut State) {
    state.screen = Screen::Accounts;
    state.settings.section = settings::Section::Accounts;
}

fn scene_add_account(state: &mut State) {
    state.screen = Screen::Accounts;
    state.accounts.open_add_account(false);
}

fn scene_themes(state: &mut State) {
    let _ = state
        .theme_editor
        .apply(theme_editor::ThemeEditorAction::SelectTheme("custom-moss".into()));
    state.screen = Screen::Themes;
}

fn scene_attachment(state: &mut State) {
    state.attachments = attachments::AttachmentState::demo();
}

fn scene_booking_flow(state: &mut State) {
    state.screen = Screen::BookingFlow;
}

fn scene_keyboard(state: &mut State) {
    state.screen = Screen::Keyboard;
    state.settings.section = settings::Section::Keyboard;
}

fn scene_dark(state: &mut State) {
    state.set_dark(true);
}

fn scene_light(state: &mut State) {
    state.set_dark(false);
}

fn scene_islands(state: &mut State) {
    state.set_layout(Layout::Islands);
}

fn scene_inverted(state: &mut State) {
    state.set_layout(Layout::Inverted);
}

fn scene_classic(state: &mut State) {
    state.set_layout(Layout::Classic);
}

fn scene_loading(state: &mut State) {
    state.set_list_status(ListStatus::Loading);
}

fn scene_empty(state: &mut State) {
    state.set_list_status(ListStatus::Empty);
}

fn scene_error(state: &mut State) {
    state.set_list_status(ListStatus::Error);
}

pub static SCENES: &'static [(&'static str, fn(&mut State))] = &[
    ("dark", scene_dark),
    ("light", scene_light),
    ("classic", scene_classic),
    ("islands", scene_islands),
    ("inverted", scene_inverted),
    ("loading", scene_loading),
    ("empty", scene_empty),
    ("error", scene_error),
    ("settings", scene_settings),
    ("calendar", scene_calendar),
    ("bookings", scene_bookings),
    ("compose", scene_compose),
    ("palette", scene_palette),
    ("shortcuts", scene_shortcuts),
    ("accounts", scene_accounts),
    ("add-account", scene_add_account),
    ("themes", scene_themes),
    ("attachment", scene_attachment),
    ("booking-flow", scene_booking_flow),
    ("keyboard", scene_keyboard),
];

fn log_failure(failure: &OpenFailure) {
    let _ = (failure.problem.key(), failure.folder.as_os_str());
}
