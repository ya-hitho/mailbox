//! Shell state for the Phase 3 mail-reading alpha.

use rune::TextEdit;

use mailbox_ui_rune::{Layout, Palette};

use std::sync::{Arc, Mutex};

use mailbox_app_core::service::OpenFailure;

use crate::adapter::{AccountSummary, DemoAdapter, EmptyAdapter, MailAdapter, ThreadDetail, ThreadSummary};
use crate::service_adapter::ServiceAdapter;
use crate::appearance::{self, ProfileSession};
use crate::commands::CommandHost;
use crate::{
    accounts, attachments, booking_flow, calendar, commands, compose, keyboard, keys, settings,
    signature_editor, theme_editor,
};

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
    ExportOptions,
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
    pub sidebar_width: f32,
    pub list_width: f32,
    pub signature_editor: signature_editor::SignatureEditorState,
    pub signature_window: Option<rune::WindowHandle>,
    pub account_filter: Option<i64>,
    pub open_account_groups: std::collections::BTreeSet<i64>,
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
    pub reading_pane: settings::ReadingPane,
    pub sidebar_counts: settings::SidebarCounts,
    pub account_style: settings::AccountStyle,
    pub match_html_mail: bool,
    pub keyboard_hints: bool,
    pub close_action: settings::CloseAction,
    pub gravatar: bool,
    pub company_logos: bool,
    pub avatar_style: settings::AvatarStyle,
    pub smooth_scrolling: bool,
    pub hide_title_bar: bool,
    pub font_family: String,
    pub block_remote_images: bool,
    pub mark_external: bool,
    pub snippets: Vec<settings::Snippet>,
    pub booking_notify: bool,
    pub booking_notify_email: bool,
    pub own_editor: bool,
    pub editor_command: String,
    pub editor_every_message: bool,
    pub notify_scope: mailbox_app_core::settings::NotifyScope,
    pub notify_people: bool,
    pub notify_login: bool,
    pub account_notify_scopes: std::collections::BTreeMap<String, mailbox_app_core::settings::AccountNotifyScope>,
    pub sync_window: settings::SyncWindow,
    pub agent_access: settings::AgentAccess,
    pub search_on_server: bool,
    pub prepared_pages: i64,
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
    pub keymap: keys::Dispatcher,
    pub quit_requested: bool,
    pub last_poll: f64,
    pub last_draft_save: f64,
    pub pending_clipboard: Option<String>,
    pub pending_open_urls: Vec<String>,
    pub handle: Option<rune::AppHandle<State>>,
    pub incoming: Option<std::sync::mpsc::Receiver<crate::launch::Incoming>>,
    pub start_hidden: bool,
    pending_launch: Option<(mailbox_desktop::launch::Launch, String)>,
    test_notification: bool,
    notifier: Option<crate::platform::Notifier>,
    tray: Option<crate::platform::TrayControl>,
    tray_actions: Option<std::sync::mpsc::Receiver<mailbox_desktop::linux::tray::TrayAction>>,
    tray_icon: Option<(bool, bool)>,
    calendar_loaded: bool,
    pending_pick_attachments: bool,
    pub link_confirm: crate::mail::links::LinkConfirmation,
    pub pending_server_search: Option<String>,
    pub window_shown: bool,
    hide_frames: u8,
    spelling_choice: String,
    pub compose_window: Option<rune::WindowHandle>,
    pub reader_window: Option<rune::WindowHandle>,
    pending_backup: Option<PendingBackup>,
    backup_result: Arc<Mutex<Option<BackupNotice>>>,
    pub(crate) backup_locked_path: Option<std::path::PathBuf>,
    pub backup_password: rune::TextEdit,
    pub(crate) backup_password_error: Option<String>,
    pub(crate) backup_export_accounts: bool,
    pub(crate) backup_export_settings: bool,
    pub(crate) backup_export_sign_ins: bool,
    pub backup_export_password: rune::TextEdit,
    pub(crate) backup_export_error: Option<String>,
    contacts: Arc<Mutex<mailbox_app_core::compose::contacts::Contacts>>,
}

/// Process-level hooks the launcher gives the state.
#[derive(Default)]
pub struct RuntimeOptions {
    pub handle: Option<rune::AppHandle<State>>,
    pub incoming: Option<std::sync::mpsc::Receiver<crate::launch::Incoming>>,
    pub start_hidden: bool,
    pub initial: Option<crate::launch::Incoming>,
    pub test_notification: bool,
    pub tray: Option<crate::platform::TrayControl>,
    pub tray_actions: Option<std::sync::mpsc::Receiver<mailbox_desktop::linux::tray::TrayAction>>,
    pub profile_lock: Option<mailbox_app_core::profile::ProfileLock>,
}

struct BackupResult {
    message: String,
    error: bool,
    reload: bool,
}

enum BackupNotice {
    Done(BackupResult),
    Password { path: std::path::PathBuf, wrong: bool },
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BackupExportOptions {
    accounts: bool,
    settings: bool,
    sign_ins: bool,
}

impl BackupExportOptions {
    fn is_empty(&self) -> bool {
        !self.accounts && !self.settings && !self.sign_ins
    }

    fn parts(&self) -> Vec<mailbox_migrate::file::Part> {
        use mailbox_migrate::file::Part;
        let mut parts = Vec::new();
        if self.accounts {
            parts.push(Part::Accounts);
        }
        if self.settings {
            parts.push(Part::Settings);
        }
        if self.sign_ins {
            parts.push(Part::SignIns);
        }
        parts
    }
}

#[derive(Clone, Debug)]
struct BackupExportRequest {
    options: BackupExportOptions,
    password: Option<String>,
}

enum PendingBackup {
    Export(BackupExportRequest),
    Import,
}

fn backup_export_password(text: &str) -> Option<String> {
    if text.is_empty() {
        None
    } else {
        Some(text.to_owned())
    }
}

impl State {
    pub fn init() -> Self {
        Self::init_with(RuntimeOptions::default())
    }

    pub fn init_with(options: RuntimeOptions) -> Self {
        Self::init_with_mode(options, false)
    }

    #[cfg(test)]
    pub(crate) fn test_demo() -> Self {
        Self::init_with_mode(RuntimeOptions::default(), true)
    }

    fn init_with_mode(mut options: RuntimeOptions, force_demo: bool) -> Self {
        let demo = force_demo || std::env::args().any(|arg| arg == "--demo") || rune::is_headless();
        let startup = appearance::load_with(demo, options.profile_lock.take());
        let theme_id = if startup.dark { "dark" } else { "light" };
        let palette = Palette::load_for(theme_id, startup.layout);
        let store = startup.profile.as_ref().map(ProfileSession::store);
        let keyboard_store = store.clone();
        let spelling_choice = store
            .as_ref()
            .map(|store| store.get(mailbox_app_core::settings::COMPOSE_SPELLING))
            .unwrap_or_default();
        let settings = settings::SettingsState::from_optional_store(store, demo);
        let adapter: Box<dyn MailAdapter> = if demo {
            Box::new(DemoAdapter::new())
        } else {
            Box::new(EmptyAdapter)
        };
        let startup_status = if demo { StartupStatus::Ready } else { StartupStatus::Opening };
        let desktop = mailbox_desktop::read();
        let desktop_seed = Some(desktop.seed());
        let theme_editor = if demo {
            theme_editor::ThemeEditorState::demo()
        } else {
            let home = mailbox_core::profile::home();
            let session = startup.profile.as_ref();
            let active = session.map(ProfileSession::theme).unwrap_or_else(|| "desktop".into());
            let light = session.map(ProfileSession::theme_light).unwrap_or_default();
            theme_editor::ThemeEditorState::load_real(&home, &active, &light, desktop_seed.as_ref())
        };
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
            sidebar_width: mailbox_ui_rune::metrics::size::SIDEBAR_WIDTH,
            list_width: mailbox_ui_rune::metrics::size::LIST_WIDTH,
            signature_editor: signature_editor::SignatureEditorState::default(),
            signature_window: None,
            account_filter: None,
            open_account_groups: std::collections::BTreeSet::new(),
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
            reading_pane: settings::ReadingPane::Right,
            sidebar_counts: settings::SidebarCounts::New,
            account_style: settings::AccountStyle::Bar,
            match_html_mail: true,
            keyboard_hints: true,
            close_action: settings::CloseAction::Background,
            gravatar: false,
            company_logos: false,
            avatar_style: settings::AvatarStyle::Initials,
            smooth_scrolling: true,
            hide_title_bar: true,
            font_family: "System".into(),
            block_remote_images: true,
            mark_external: false,
            snippets: Vec::new(),
            booking_notify: true,
            booking_notify_email: true,
            own_editor: false,
            editor_command: String::new(),
            editor_every_message: false,
            notify_scope: mailbox_app_core::settings::NotifyScope::People,
            notify_people: true,
            notify_login: false,
            account_notify_scopes: std::collections::BTreeMap::new(),
            sync_window: settings::SyncWindow::Days14,
            agent_access: settings::AgentAccess::Off,
            search_on_server: true,
            prepared_pages: 2,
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
            accounts: if demo {
                accounts::AccountsState::demo()
            } else {
                accounts::AccountsState::new(Vec::new())
            },
            theme_editor,
            attachments: attachments::AttachmentState::new(),
            booking_flow: booking_flow::BookingFlowState::demo(),
            keyboard: if demo { keyboard::KeyboardState::demo() } else { keyboard::KeyboardState::new() },
            keymap: keys::Dispatcher::new(),
            quit_requested: false,
            last_poll: 0.0,
            last_draft_save: 0.0,
            pending_clipboard: None,
            pending_open_urls: Vec::new(),
            handle: options.handle,
            incoming: options.incoming,
            start_hidden: options.start_hidden,
            pending_launch: options.initial.map(|incoming| (incoming.launch, incoming.token)),
            test_notification: options.test_notification,
            notifier: None,
            tray: options.tray,
            tray_actions: options.tray_actions,
            tray_icon: None,
            calendar_loaded: false,
            pending_pick_attachments: false,
            link_confirm: crate::mail::links::LinkConfirmation::new(),
            pending_server_search: None,
            window_shown: !(options.start_hidden && !demo),
            hide_frames: if options.start_hidden && !demo { 2 } else { 0 },
            spelling_choice,
            compose_window: None,
            reader_window: None,
            pending_backup: None,
            backup_result: Arc::new(Mutex::new(None)),
            backup_locked_path: None,
            backup_password: rune::TextEdit::new("").secure(),
            backup_password_error: None,
            backup_export_accounts: true,
            backup_export_settings: true,
            backup_export_sign_ins: true,
            backup_export_password: rune::TextEdit::new("").secure(),
            backup_export_error: None,
            contacts: Arc::new(Mutex::new(mailbox_app_core::compose::contacts::Contacts::default())),
        };
        if !demo {
            if let Some(store) = keyboard_store {
                let preset = store.get(mailbox_app_core::settings::KEYBOARD_PRESET);
                let saved = store
                    .get(mailbox_app_core::settings::KEYBOARD_KEYMAP)
                    .to_string();
                let saved = if saved == "null" { String::new() } else { saved };
                state.keyboard.load_saved(&preset, &saved);
            }
            state.begin_start();
        } else {
            state.refresh_threads();
            state.sync_accounts_from_adapter();
        }
        state.apply_settings_snapshot();
        if let Some(store) = state.settings.store() {
            state.sidebar_width = (store.get(
                mailbox_app_core::settings::WINDOW_SIDEBAR_WIDTH,
            ) as f32)
                .clamp(208.0, 400.0);
            state.list_width =
                (store.get(mailbox_app_core::settings::WINDOW_LIST_WIDTH) as f32)
                    .clamp(372.0, 600.0);
            state.sidebar_open = store.get(mailbox_app_core::settings::WINDOW_SIDEBAR_EXPANDED);
        }
        state.rebuild_palette();
        state.sync_keymap();
        state.sync_folder_commands();
        state.start_hidden = options.start_hidden && !demo;
        if !demo && state.settings.notify_login && !state.start_hidden {
            let _ = state.start_hidden;
        }
        state
    }

    /// Shows and activates the main window, with the compositor activation token if present.
    pub fn show_main_window(&mut self, token: &str) {
        self.window_shown = true;
        if let Some(handle) = &self.handle {
            handle.open();
            if !token.is_empty() {
                handle.activate(token.to_owned());
            } else {
                handle.focus();
            }
        }
    }

    /// Handles one launch or activation request on the UI thread.
    pub fn handle_launch(&mut self, launch: mailbox_desktop::launch::Launch, token: &str) {
        use mailbox_desktop::launch::Launch;
        match launch {
            Launch::Open => self.show_main_window(token),
            Launch::Compose => {
                self.show_main_window(token);
                self.compose.start_new();
                self.compose.account = self.default_account_id();
                self.configure_open_compose();
                self.dialog = Some(DialogKind::Compose);
            }
            Launch::Mailto(fields) => {
                self.show_main_window(token);
                self.compose.start_new();
                if !fields.to.is_empty() {
                    self.compose.to.replace_text(fields.to);
                }
                if !fields.cc.is_empty() {
                    self.compose.cc.replace_text(fields.cc);
                    self.compose.show_cc = true;
                }
                if !fields.bcc.is_empty() {
                    self.compose.bcc.replace_text(fields.bcc);
                    self.compose.show_bcc = true;
                }
                if !fields.subject.is_empty() {
                    self.compose.subject.replace_text(fields.subject);
                }
                if !fields.body.is_empty() {
                    self.compose.body.replace_text(fields.body);
                }
                self.compose.account = self.default_account_id();
                self.configure_open_compose();
                self.dialog = Some(DialogKind::Compose);
            }
            Launch::Toggle => {
                if self.window_shown {
                    if let Some(handle) = &self.handle {
                        handle.hide();
                    }
                    self.window_shown = false;
                } else {
                    self.show_main_window(token);
                }
            }
        }
    }

    /// Close request from the compositor: hide to the background or allow a full quit.
    pub fn close_request(&mut self) -> rune::CloseResponse {
        match self.close_action {
            settings::CloseAction::Background => {
                if let Some(handle) = &self.handle {
                    handle.hide();
                }
                self.window_shown = false;
                rune::CloseResponse::Defer
            }
            settings::CloseAction::Quit => rune::CloseResponse::Close,
        }
    }

    /// Quit cleanup: flush settings and give pending service work a bounded wait.
    pub fn on_quit(&mut self) {
        if let Some(store) = self.settings.store().cloned() {
            let _ = store.flush();
        }
        if let Some(service) = mailbox_app_core::service::started() {
            service.block_on(async {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_millis(500),
                    service.engine.shutdown(),
                )
                .await;
            });
        }
        if let Some(notifier) = self.notifier.take() {
            crate::platform::close_notifications(notifier);
        }
    }

    fn drain_launches(&mut self) -> bool {
        let mut handled = false;
        let requests: Vec<crate::launch::Incoming> = self
            .incoming
            .as_ref()
            .map(|incoming| incoming.try_iter().collect())
            .unwrap_or_default();
        for incoming in requests {
            self.handle_launch(incoming.launch, &incoming.token);
            handled = true;
        }
        if let Some((launch, token)) = self.pending_launch.take() {
            self.handle_launch(launch, &token);
            handled = true;
        }
        let tray_actions: Vec<mailbox_desktop::linux::tray::TrayAction> = self
            .tray_actions
            .as_ref()
            .map(|actions| actions.try_iter().collect())
            .unwrap_or_default();
        for action in tray_actions {
            use mailbox_desktop::linux::tray::TrayAction;
            match action {
                TrayAction::Toggle => self.handle_launch(mailbox_desktop::launch::Launch::Toggle, ""),
                TrayAction::Open => self.show_main_window(""),
                TrayAction::Compose => {
                    self.handle_launch(mailbox_desktop::launch::Launch::Compose, "");
                }
                TrayAction::Quit => self.quit_requested = true,
            }
            handled = true;
        }
        if let Some(tray) = &self.tray {
            let waits = self.threads.iter().any(|thread| thread.unread);
            let dark = self.palette.dark();
            if self.tray_icon != Some((waits, dark)) {
                self.tray_icon = Some((waits, dark));
                tray.set_icon(waits, dark);
            }
        }
        handled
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
        if let accounts::AccountChange::SyncWindowChanged(window) = &change {
            if let Some(window) = settings::SyncWindow::parse(window) {
                let _ = self.settings.apply(settings::SettingsAction::SetSyncWindow(window));
            }
            return;
        }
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

    fn drain_account_effects(&mut self) -> bool {
        let effects = self.accounts.take_effects();
        if effects.is_empty() {
            return false;
        }
        for effect in effects {
            match effect {
                accounts::AccountEffect::OpenUrl(url) => self.pending_open_urls.push(url),
                accounts::AccountEffect::RefreshMail => {
                    self.refresh_mail();
                }
                accounts::AccountEffect::Toast { message, error } => {
                    self.show_toast(message, error);
                }
                accounts::AccountEffect::CloseWizard => self.accounts.close_wizard(),
                accounts::AccountEffect::CalendarsChanged => {
                    self.calendar_loaded = false;
                }
                accounts::AccountEffect::ReloadAccounts => {
                    self.accounts.refresh_real();
                }
            }
        }
        true
    }

    fn apply_settings_snapshot(&mut self) {
        let s = &self.settings;
        self.relative_timestamps = s.relative_timestamps;
        self.dim_read_threads = s.dim_read_threads;
        self.undo_seconds = s.undo_send.seconds().max(0) as u64;
        self.reply_all_default = matches!(s.reply_default, settings::ReplyDefault::ReplyAll);
        self.reading_pane = s.reading_pane;
        self.sidebar_counts = s.sidebar_counts;
        self.account_style = s.account_style;
        self.match_html_mail = s.match_html_mail;
        self.keyboard_hints = s.keyboard_hints;
        self.close_action = s.close_action;
        self.gravatar = s.gravatar;
        self.company_logos = s.company_logos;
        self.avatar_style = s.avatar_style;
        self.smooth_scrolling = s.smooth_scrolling;
        self.hide_title_bar = s.hide_title_bar;
        self.font_family = s.font.clone();
        self.block_remote_images = !s.remote_images;
        self.mark_external = s.mark_external;
        self.snippets = s.snippets.clone();
        self.booking_notify = s.booking_notify;
        self.booking_notify_email = s.booking_notify_email;
        self.own_editor = s.own_editor;
        self.editor_command = s.editor_command.clone();
        self.editor_every_message = s.editor_every_message;
        self.notify_scope = s.notify_scope;
        self.notify_people = s.notify_people;
        self.notify_login = s.notify_login;
        self.account_notify_scopes = s.account_scopes.clone();
        self.sync_window = s.sync_window;
        self.agent_access = s.agent_access;
        self.search_on_server = s.search_on_server;
        self.prepared_pages = s.prepared_pages;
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
                if let Some(service) = mailbox_app_core::service::started() {
                    self.accounts.load_real(service, self.settings.store().cloned());
                    if service.needs_setup() && self.accounts.accounts.is_empty() {
                        self.accounts.open_add_account(true);
                    }
                    if !self.calendar.real {
                        self.calendar.load_real(service);
                    }
                    if !self.booking_flow.is_real() {
                        self.booking_flow.load_real(service);
                    }
                } else {
                    self.sync_accounts_from_adapter();
                }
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
        let saved = if saved == "null" { String::new() } else { saved };
        self.keymap = keys::Dispatcher::load(&preset, &saved);
        let map = self.keymap.map();
        let table = mailbox_keymap::table_json(map);
        let problems = mailbox_keymap::problems_json(map.problems());
        self.commands.set_keymap(&table, &problems);
    }

    pub fn folder_list(&self) -> Vec<crate::adapter::FolderItem> {
        self.adapter.folders_for(self.account_filter)
    }

    pub fn sync_folder_commands(&mut self) {
        let folders = self
            .folder_list()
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

    fn request_backup(&mut self, export: bool) {
        if !self.adapter.is_real() || self.settings.store().is_none() {
            self.show_toast(
                if export {
                    "Mailbox cannot export settings without a writable profile."
                } else {
                    "Mailbox cannot import settings without a writable profile."
                },
                true,
            );
            return;
        }
        if export {
            self.open_backup_export_dialog();
        } else {
            self.pending_backup = Some(PendingBackup::Import);
        }
    }

    fn open_backup_export_dialog(&mut self) {
        self.backup_export_accounts = true;
        self.backup_export_settings = true;
        self.backup_export_sign_ins = true;
        self.backup_export_password = TextEdit::new("").secure();
        self.backup_export_error = None;
        self.dialog = Some(DialogKind::ExportOptions);
    }

    fn backup_export_options(&self) -> BackupExportOptions {
        BackupExportOptions {
            accounts: self.backup_export_accounts,
            settings: self.backup_export_settings,
            sign_ins: self.backup_export_sign_ins,
        }
    }

    pub fn backup_export_has_selection(&self) -> bool {
        !self.backup_export_options().is_empty()
    }

    pub fn confirm_backup_export(&mut self) {
        let options = self.backup_export_options();
        if options.is_empty() {
            self.backup_export_error = Some("Select at least one item to export.".into());
            return;
        }
        let password = backup_export_password(&self.backup_export_password.text);
        self.pending_backup = Some(PendingBackup::Export(BackupExportRequest { options, password }));
        self.dialog = None;
        self.backup_export_password = TextEdit::new("").secure();
        self.backup_export_error = None;
    }

    pub fn cancel_backup_export(&mut self) {
        if self.dialog == Some(DialogKind::ExportOptions) {
            self.dialog = None;
        }
        self.backup_export_password = TextEdit::new("").secure();
        self.backup_export_error = None;
    }

    fn start_backup_export(&mut self, target: std::path::PathBuf, request: BackupExportRequest) {
        let Some(service) = mailbox_app_core::service::started() else {
            self.show_toast("Mailbox could not start the export.", true);
            return;
        };
        let Some(store) = self.settings.store().cloned() else {
            self.show_toast("Mailbox cannot export settings without a writable profile.", true);
            return;
        };
        let slot = Arc::clone(&self.backup_result);
        mailbox_app_core::migrate_file::Working::clean();
        let working = mailbox_app_core::migrate_file::Working::export();
        let parts = request.options.parts();
        let password = request.password;
        self.show_toast("Exporting Mailbox data...", false);
        service.spawn(async move {
            let now = jiff::Timestamp::now().as_second();
            let outcome = mailbox_app_core::migrate_file::export::export(
                service,
                parts,
                password,
                target.clone(),
                working,
                now,
                mailbox_app_core::migrate_file::Stop::default(),
                &store,
            )
            .await;
            let result = match outcome {
                Ok(size) => BackupResult {
                    message: format!(
                        "Exported Mailbox data to {} ({} bytes)",
                        target.display(),
                        size
                    ),
                    error: false,
                    reload: false,
                },
                Err(error) => BackupResult {
                    message: format!("Mailbox could not export the file: {error:?}"),
                    error: true,
                    reload: false,
                },
            };
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(BackupNotice::Done(result));
            }
        });
    }

    fn start_backup_import(&mut self, source: std::path::PathBuf) {
        self.start_backup_import_with(source, None);
    }

    fn start_backup_import_with(&mut self, source: std::path::PathBuf, password: Option<String>) {
        let Some(service) = mailbox_app_core::service::started() else {
            self.show_toast("Mailbox could not start the import.", true);
            return;
        };
        let Some(store) = self.settings.store().cloned() else {
            self.show_toast("Mailbox cannot import settings without a writable profile.", true);
            return;
        };
        let slot = Arc::clone(&self.backup_result);
        mailbox_app_core::migrate_file::Working::clean();
        let run = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let working = mailbox_app_core::migrate_file::Working::import(run);
        self.show_toast("Importing Mailbox data...", false);
        service.spawn(async move {
            use mailbox_app_core::migrate_file::import::{Opened, Take, apply, open_error};
            use mailbox_app_core::migrate_file::{Failed, blocking};
            enum Open {
                Opened(Opened),
                Locked,
                WrongPassword,
            }
            let source_for_open = source.clone();
            let opened = blocking(move || {
                match Opened::open(
                    &source_for_open,
                    password.as_deref(),
                    &working,
                ) {
                    Ok(opened) => Ok(Open::Opened(opened)),
                    Err(mailbox_migrate::file::OpenError::Locked) => Ok(Open::Locked),
                    Err(mailbox_migrate::file::OpenError::WrongPassword) => {
                        Ok(Open::WrongPassword)
                    }
                    Err(error) => Err(Failed::Error(open_error(&error).to_string())),
                }
            })
            .await;
            let notice = match opened {
                Ok(Open::Locked) => BackupNotice::Password {
                    path: source,
                    wrong: false,
                },
                Ok(Open::WrongPassword) => BackupNotice::Password {
                    path: source,
                    wrong: true,
                },
                Ok(Open::Opened(opened)) => {
                    let take = Take {
                        accounts: true,
                        sign_ins: true,
                        settings: true,
                    };
                    match apply(
                        service,
                        &store,
                        &opened,
                        take,
                        &mailbox_app_core::migrate_file::Stop::default(),
                    )
                    .await
                    {
                        Ok(done) => BackupNotice::Done(BackupResult {
                            message: format!(
                                "Imported {} account(s), {} setting(s), {} word(s)",
                                done.added,
                                done.settings.len(),
                                done.words.len()
                            ),
                            error: false,
                            reload: true,
                        }),
                        Err(Failed::NoRoom) => BackupNotice::Failed(
                            "Mailbox could not import the file: the disk is full.".into(),
                        ),
                        Err(Failed::Stopped) => {
                            BackupNotice::Failed("Mailbox stopped the import.".into())
                        }
                        Err(Failed::Error(text)) => {
                            BackupNotice::Failed(format!("Mailbox could not import the file: {text}"))
                        }
                    }
                }
                Err(Failed::NoRoom) => BackupNotice::Failed(
                    "Mailbox could not open the file: the disk is full.".into(),
                ),
                Err(Failed::Stopped) => {
                    BackupNotice::Failed("Mailbox stopped opening the file.".into())
                }
                Err(Failed::Error(text)) => {
                    if text == "locked" || text == "wrong" {
                        BackupNotice::Password {
                            path: source,
                            wrong: text == "wrong",
                        }
                    } else {
                        BackupNotice::Failed(format!("Mailbox could not open the file: {text}"))
                    }
                }
            };
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(notice);
            }
        });
    }

    pub fn confirm_backup_password(&mut self) {
        let Some(path) = self.backup_locked_path.take() else {
            return;
        };
        let password = self.backup_password.text.clone();
        self.backup_password = rune::TextEdit::new("").secure();
        self.backup_password_error = None;
        if password.is_empty() {
            self.backup_locked_path = Some(path);
            self.backup_password_error = Some("Enter the file password.".into());
            return;
        }
        self.start_backup_import_with(path, Some(password));
    }

    pub fn cancel_backup_password(&mut self) {
        self.backup_locked_path = None;
        self.backup_password = rune::TextEdit::new("").secure();
        self.backup_password_error = None;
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
        self.settings.layout = layout;
        self.rebuild_palette();
    }

    pub fn cycle_layout(&mut self) {
        let next = self.layout.next();
        self.set_layout(next);
        if let Some(session) = &self.profile {
            session.set_layout(next);
        }
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_open = !self.sidebar_open;
        if let Some(store) = self.settings.store() {
            let _ = store.set(
                mailbox_app_core::settings::WINDOW_SIDEBAR_EXPANDED,
                self.sidebar_open,
            );
        }
    }

    /// Save the chosen sidebar and list widths in the profile settings (`window` category).
    pub fn persist_window_layout(&self) {
        if let Some(store) = self.settings.store() {
            let _ = store.set(
                mailbox_app_core::settings::WINDOW_SIDEBAR_WIDTH,
                self.sidebar_width as f64,
            );
            let _ = store.set(
                mailbox_app_core::settings::WINDOW_LIST_WIDTH,
                self.list_width as f64,
            );
        }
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

    pub fn select_account(&mut self, account: i64) {
        self.screen = Screen::Mail;
        self.account_filter = Some(account);
        self.pending_server_search = None;
        self.folder = "inbox".to_string();
        self.selected_thread = None;
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
        self.sync_folder_commands();
    }

    pub fn show_all_accounts(&mut self) {
        self.screen = Screen::Mail;
        self.account_filter = None;
        self.pending_server_search = None;
        self.folder = "inbox".to_string();
        self.selected_thread = None;
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
        self.sync_folder_commands();
    }

    pub fn toggle_account_group(&mut self, account: i64) {
        if !self.open_account_groups.remove(&account) {
            self.open_account_groups.insert(account);
        }
    }

    pub fn account_group_open(&self, account: i64) -> bool {
        self.open_account_groups.contains(&account)
    }

    pub fn open_folder(&mut self, id: &str) {
        self.folder = id.to_string();
        self.server_query = false;
        self.selected_thread = None;
        self.selected_threads.clear();
        self.list_status = ListStatus::Ready;
        self.refresh_threads();
    }

    pub(crate) fn show_toast(&mut self, text: impl Into<String>, undo: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            undo,
            seconds_left: if undo { 8.0 } else { 4.0 },
        });
    }

    /// Multi-select is not offered in folders whose rows are drafts, outbox or scheduled
    /// messages: bulk actions do not apply there.
    pub fn selection_allowed(&self) -> bool {
        !matches!(self.folder.as_str(), "drafts" | "outbox" | "scheduled")
    }

    pub fn is_thread_selected(&self, id: &str) -> bool {
        self.selected_threads.iter().any(|selected| selected == id)
    }

    pub fn toggle_thread_selected(&mut self, id: &str) {
        if !self.selection_allowed() {
            return;
        }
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
        if !self.selection_allowed() {
            self.selected_threads.clear();
            return;
        }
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
        if ids.is_empty() || !self.selection_allowed() {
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
                self.adapter
                    .outbox_rows_for(self.account_filter, self.folder == "scheduled")
            } else {
                self.adapter.threads_for(self.account_filter, &self.folder)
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
                account.is_none_or(|id| thread.account_id == id)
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
                self.pending_server_search = None;
                if self.server_query {
                    self.server_query = false;
                    self.refresh_threads();
                    return;
                }
            } else {
                self.threads = self.adapter.search_for(self.account_filter, &needle);
                self.server_query = true;
                if self.search_on_server {
                    crate::service_adapter::request_server_search(&needle, self.account_filter);
                    self.pending_server_search = Some(needle);
                } else {
                    self.pending_server_search = None;
                }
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
        if let Some(window) = self.reader_window.take() {
            window.close();
        }
    }

    pub fn open_reader_window(&mut self) {
        self.reader_menu_open = false;
        if self.reader_window.is_some() || self.current.is_none() {
            return;
        }
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let spec = rune::SharedWindowSpec::new(
            "reader",
            "Mailbox",
            (760.0, 820.0),
            crate::shell::reader_window_view,
        )
        .on_key(on_key)
        .on_close(|state, _| {
            state.reader_window = None;
        });
        let window = handle.open_shared_window(spec);
        self.reader_window = Some(window);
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

    fn load_contacts(&self) {
        if !self.adapter.is_real() {
            return;
        }
        let Some(service) = mailbox_app_core::service::started() else {
            return;
        };
        let own: Vec<String> = service
            .accounts()
            .into_iter()
            .flat_map(|account| {
                std::iter::once(account.address).chain(
                    account
                        .identities
                        .into_iter()
                        .map(|identity| identity.address.email),
                )
            })
            .collect();
        let now = jiff::Timestamp::now().as_second();
        let slot = Arc::clone(&self.contacts);
        service.spawn(async move {
            let own_read = own.clone();
            let read = service
                .store_read(move |store| store.correspondents(&own_read, now))
                .await;
            if let Some(Ok(mail)) = read
                && let Ok(mut guard) = slot.lock()
            {
                *guard = mailbox_app_core::compose::contacts::Contacts::new(&mail, &[], &own);
            }
        });
    }

    fn configure_open_compose(&mut self) {
        self.load_contacts();
        self.compose.set_internal_domains(self.internal_domains.clone());
        self.compose.set_snippets(&self.snippets);
        self.compose.set_undo_window_seconds(self.undo_seconds);
        self.compose.spellcheck = self.spelling_choice.trim() != "off";
        if self.adapter.is_real()
            && let Some(service) = mailbox_app_core::service::started()
        {
            let accounts = service.accounts();
            self.compose.configure_own_addresses(&accounts);
            let id = mailbox_core::contract::model::AccountId(self.compose.account);
            if let Some(account) = accounts
                .iter()
                .find(|account| account.id == id)
                .cloned()
                .or_else(|| service.account(id))
            {
                self.compose.configure_account(&account);
            }
        }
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
        let input = self.compose.to_draft_input();
        match self.adapter.save_draft(&input) {
            Some(key) => {
                self.compose.draft_id = Some(key);
                self.compose.draft_revision = self.compose.draft_revision.max(input.revision) + 1;
                self.compose.draft_updated = jiff::Timestamp::now().as_second();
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
        if let Some(window) = self.compose_window.take() {
            window.close();
        }
        if self.folder == "drafts" || self.folder == "outbox" || self.folder == "scheduled" {
            self.refresh_threads();
        }
    }

    fn open_loaded_draft(&mut self, input: crate::adapter::DraftInput) {
        let mut compose = crate::compose::ComposeState::new();
        compose.restore_draft(&input);
        self.compose = compose;
        self.configure_open_compose();
        self.dialog = Some(DialogKind::Compose);
        self.last_draft_save = self.last_poll;
    }

    pub fn open_reply_list_to_current(&mut self) {
        self.open_compose_for_mode(crate::compose::Mode::ReplyList);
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
        let account = self
            .adapter
            .accounts()
            .into_iter()
            .find(|entry| entry.tone == thread.account_tone)
            .map(|entry| entry.id)
            .unwrap_or_else(|| self.default_account_id());
        let thread_id = thread.id.parse::<i64>().ok().filter(|id| *id > 0);
        let original = crate::compose::ComposeOriginal::from_message(
            account,
            thread_id,
            &thread.subject,
            message,
        );
        let own: Vec<String> = if self.adapter.is_real()
            && let Some(service) = mailbox_app_core::service::started()
        {
            service
                .accounts()
                .into_iter()
                .map(|account| account.address)
                .collect()
        } else {
            self.adapter
                .accounts()
                .into_iter()
                .map(|account| account.address)
                .collect()
        };
        let mut compose = crate::compose::ComposeState::new();
        let ok = match mode {
            crate::compose::Mode::New => {
                compose.start_new();
                true
            }
            crate::compose::Mode::Reply => compose.open_reply(original, &own),
            crate::compose::Mode::ReplyAll => compose.open_reply_all(original, &own),
            crate::compose::Mode::ReplyList => compose.open_reply_list(original, &own),
            crate::compose::Mode::Forward => compose.open_forward(original, &own),
        };
        if !ok {
            self.open_dialog(DialogKind::Compose);
            return;
        }
        if compose.account <= 0 {
            compose.account = account;
        }
        self.compose = compose;
        self.configure_open_compose();
        self.compose.open = true;
        self.dialog = Some(DialogKind::Compose);
        self.last_draft_save = self.last_poll;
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
                    .and_then(|id| accounts.iter().find(|account| account.id == id))
            })
            .or_else(|| accounts.first())
            .cloned()
            .unwrap_or(AccountSummary {
                id: 1,
                name: "Gmail".into(),
                address: "sam@example.com".into(),
                tone: 1,
                icon: String::new(),
            })
    }

    fn default_account_id(&self) -> i64 {
        let accounts = self.adapter.accounts();
        self.account_filter
            .and_then(|id| accounts.iter().find(|account| account.id == id))
            .or_else(|| accounts.first())
            .map(|account| account.id)
            .unwrap_or(1)
    }

    /// Opens the signature editor window for an address of an account.
    pub fn open_signature_editor(&mut self, account_id: u64, address: &str, name: &str) {
        let stored = if self.accounts.is_real() {
            mailbox_app_core::service::started().and_then(|service| {
                let id = mailbox_core::contract::model::AccountId(account_id as i64);
                service.account(id).and_then(|account| {
                    mailbox_app_core::compose::sender::stored_signature(&account, address).cloned()
                })
            })
        } else {
            None
        };
        self.accounts.signature_request = Some(accounts::SignatureRequest {
            account_id,
            address: address.to_owned(),
            name: name.to_owned(),
        });
        self.signature_editor
            .open(account_id, address, name, stored);
        if self.signature_editor.is_new {
            self.signature_editor.lookup_sent();
        }
        if let Some(window) = &self.signature_window {
            window.focus();
            return;
        }
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let spec = rune::SharedWindowSpec::new(
            "signature",
            "Signature",
            (1040.0, 760.0),
            crate::shell::signature_window_view,
        )
        .min_size((640.0, 480.0))
        .on_key(signature_window_on_key)
        .poll(signature_window_poll)
        .on_close(|state: &mut State, _| {
            state.signature_window = None;
            state.accounts.signature_request = None;
            state.signature_editor.close();
        });
        let window = handle.open_shared_window(spec);
        self.signature_window = Some(window);
    }

    /// Closes the signature editor window and drops its request.
    pub fn close_signature_editor(&mut self) {
        self.accounts.signature_request = None;
        self.signature_editor.close();
        if let Some(window) = self.signature_window.take() {
            window.close();
        }
    }

    /// Saves the signature: real accounts through the service, demo accounts in memory.
    pub fn save_signature_editor(&mut self, without_logo: bool) {
        match self.signature_editor.prepare_save(without_logo) {
            signature_editor::SaveOutcome::Saved(request) => {
                if self.accounts.is_real() {
                    if mailbox_app_core::service::started().is_some() {
                        self.signature_editor.spawn_save(request);
                    } else {
                        let generation = request.generation;
                        let _ = self.signature_editor.finish_save(
                            generation,
                            Err("Mailbox is not ready to save the signature yet.".into()),
                        );
                    }
                } else {
                    let generation = request.generation;
                    let _ = self.signature_editor.finish_save(generation, Ok(()));
                    self.poll_signature_editor();
                }
            }
            signature_editor::SaveOutcome::Error(message) => {
                self.signature_editor.set_notice(message);
            }
            signature_editor::SaveOutcome::Busy | signature_editor::SaveOutcome::Nothing => {}
        }
    }

    /// Removes the signature of the open address.
    pub fn remove_signature_editor(&mut self) {
        match self.signature_editor.prepare_remove() {
            signature_editor::SaveOutcome::Saved(request) => {
                if self.accounts.is_real() {
                    if mailbox_app_core::service::started().is_some() {
                        self.signature_editor.spawn_save(request);
                    } else {
                        let generation = request.generation;
                        let _ = self.signature_editor.finish_save(
                            generation,
                            Err("Mailbox is not ready to save the signature yet.".into()),
                        );
                    }
                } else {
                    let generation = request.generation;
                    let _ = self.signature_editor.finish_save(generation, Ok(()));
                    self.poll_signature_editor();
                }
            }
            signature_editor::SaveOutcome::Error(message) => {
                self.signature_editor.set_notice(message);
            }
            signature_editor::SaveOutcome::Busy | signature_editor::SaveOutcome::Nothing => {}
        }
    }

    /// Drains signature editor background work and closes the window after a successful save.
    pub fn poll_signature_editor(&mut self) -> bool {
        let mut changed = self.signature_editor.poll_async();
        if let Some(notice) = self.signature_editor.take_save_notice() {
            self.apply_signature_save_notice(notice);
            self.close_signature_editor();
            changed = true;
        }
        changed
    }

    fn apply_signature_save_notice(&mut self, notice: signature_editor::SignatureSaveNotice) {
        let Some(settings) = self.accounts.settings_mut(notice.account_id) else {
            return;
        };
        if notice.remove {
            settings.signature = None;
            settings.signature_draft.clear();
            settings.signature_edit = rune::TextEdit::new("");
        } else {
            settings.signature_draft = notice.text.clone();
            settings.signature_edit = rune::TextEdit::new(notice.text.clone());
            if let Some(signature) = settings.signature.as_mut() {
                signature.text = notice.text;
                signature.for_replies = notice.for_replies;
                signature.above_quote = notice.above_quote;
            } else {
                settings.signature = Some(accounts::Signature {
                    text: notice.text,
                    for_replies: notice.for_replies,
                    above_quote: notice.above_quote,
                });
            }
        }
    }

    pub fn open_dialog(&mut self, dialog: DialogKind) {
        if dialog == DialogKind::Compose && !self.compose.open {
            let account = self.default_account_id();
            self.compose.start_new();
            self.compose.account = account;
            self.configure_open_compose();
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
        if let Some(window) = self.compose_window.take() {
            window.close();
        }
    }

    fn compose_pop_out(&mut self) {
        if !self.compose.open || self.compose_window.is_some() {
            return;
        }
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let spec = rune::SharedWindowSpec::new(
            "compose",
            "New message",
            (680.0, 640.0),
            crate::shell::compose_window_view,
        )
        .on_key(on_key)
        .on_close(|state, _| {
            state.compose_window = None;
            if state.compose.open {
                state.close_compose();
            }
        });
        let window = handle.open_shared_window(spec);
        self.compose_window = Some(window);
        self.close_dialog();
    }

    fn pick_attachments(&mut self) {
        self.pending_pick_attachments = true;
    }

    fn compose_suggestions(
        &self,
        field: mailbox_app_core::compose::Field,
        query: &str,
    ) -> Vec<mailbox_app_core::compose::contacts::Person> {
        let Ok(contacts) = self.contacts.lock() else {
            return Vec::new();
        };
        self.compose.recipient_suggestions(&contacts, field, query, 5)
    }

    fn set_compose_spellcheck(&mut self, on: bool) {
        self.compose.spellcheck = on;
        let choice = if on { "" } else { "off" };
        if self.spelling_choice.as_str() != choice {
            self.spelling_choice = choice.to_string();
            if let Some(store) = self.settings.store().cloned() {
                let _ = store.set(
                    mailbox_app_core::settings::COMPOSE_SPELLING,
                    choice.to_string(),
                );
            }
        }
    }

    fn set_compose_plain_text(&mut self, on: bool) {
        self.compose.plain_text = on;
        let _ = self.settings.apply(settings::SettingsAction::SetPlainText(on));
    }

    fn discard_compose_draft(&mut self) {
        if let Some(key) = self.compose.discard() {
            self.adapter.delete_draft(&key);
        }
        self.compose.close();
        self.close_dialog();
        if self.folder == "drafts" {
            self.refresh_threads();
        }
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

    fn ai_backend_summary(&self) -> Option<(String, String, bool)> {
        let ai = &self.accounts.ai;
        if !ai.looked {
            return None;
        }
        if !ai.enabled {
            return Some(("AI is off".to_string(), "Off".to_string(), false));
        }
        if let Some(backend) = ai.effective_backend() {
            return Some(match backend.state {
                accounts::BackendState::Ready => {
                    (backend.name.clone(), "Connected".to_string(), true)
                }
                accounts::BackendState::SignedOut => {
                    (format!("{} is not signed in", backend.name), "Not connected".to_string(), false)
                }
                accounts::BackendState::Missing => {
                    ("No AI backend connected".to_string(), "Not connected".to_string(), false)
                }
                accounts::BackendState::Unknown | accounts::BackendState::Unavailable => {
                    (format!("{} needs a check", backend.name), "Not checked".to_string(), false)
                }
            });
        }
        Some(("No AI backend connected".to_string(), "Not connected".to_string(), false))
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
                settings::SettingsChange::OpenAccount(id) => {
                    self.screen = Screen::Accounts;
                    self.settings.section = settings::Section::Accounts;
                    if id > 0 {
                        self.accounts.open_account(id as u64);
                    }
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
                settings::SettingsChange::OpenAiAgents => {
                    self.screen = Screen::Accounts;
                    self.settings.section = settings::Section::AiAgents;
                    self.accounts.set_screen(accounts::AccountsScreen::Agents);
                    self.accounts.agents_view = accounts::AgentsView::Overview;
                }
                settings::SettingsChange::ReadingPane(pane) => self.reading_pane = pane,
                settings::SettingsChange::SidebarCounts(counts) => {
                    self.sidebar_counts = counts;
                    self.refresh_threads();
                }
                settings::SettingsChange::SmoothScrolling(on) => self.smooth_scrolling = on,
                settings::SettingsChange::HideTitleBar(on) => self.hide_title_bar = on,
                settings::SettingsChange::Font(font) => self.font_family = font,
                settings::SettingsChange::AccountStyle(style) => self.account_style = style,
                settings::SettingsChange::MatchHtmlMail(on) => self.match_html_mail = on,
                settings::SettingsChange::KeyboardHints(on) => self.keyboard_hints = on,
                settings::SettingsChange::CloseAction(action) => self.close_action = action,
                settings::SettingsChange::Gravatar(on) => self.gravatar = on,
                settings::SettingsChange::CompanyLogos(on) => self.company_logos = on,
                settings::SettingsChange::AvatarStyle(style) => self.avatar_style = style,
                settings::SettingsChange::SyncWindow(window) => {
                    self.sync_window = window;
                    if let Some(service) = mailbox_app_core::service::started()
                        && let Some(window) = mailbox_app_core::service::SyncWindow::parse(window.as_str())
                    {
                        let _ = service.block_on(service.set_sync_window(window));
                    }
                }
                settings::SettingsChange::RemoteImages(on) => {
                    self.block_remote_images = !on;
                }
                settings::SettingsChange::MarkExternal(on) => self.mark_external = on,
                settings::SettingsChange::Snippets(snippets) => {
                    self.compose.set_snippets(&snippets);
                    self.snippets = snippets;
                }
                settings::SettingsChange::BookingNotifyEmail(on) => self.booking_notify_email = on,
                settings::SettingsChange::BookingNotify(on) => self.booking_notify = on,
                settings::SettingsChange::OwnEditor(on) => self.own_editor = on,
                settings::SettingsChange::EditorCommand(command) => self.editor_command = command,
                settings::SettingsChange::EditorEveryMessage(on) => self.editor_every_message = on,
                settings::SettingsChange::NotifyScope(scope) => self.notify_scope = scope,
                settings::SettingsChange::NotifyPeople(on) => self.notify_people = on,
                settings::SettingsChange::NotifyLogin(on) => self.notify_login = on,
                settings::SettingsChange::AccountScopes(scopes) => {
                    self.account_notify_scopes = scopes;
                }
                settings::SettingsChange::AgentAccess(access) => self.agent_access = access,
                settings::SettingsChange::PreparedPages(pages) => self.prepared_pages = pages,
                settings::SettingsChange::SearchOnServer(on) => {
                    self.search_on_server = on;
                    if self.screen == Screen::Mail {
                        self.filter_changed();
                    }
                }
                settings::SettingsChange::ResetKeyboard => {
                    self.keyboard.reset_to_default();
                    let save = self.keyboard.save_payload();
                    if let Some(store) = self.settings.store().cloned() {
                        let _ = store.set(mailbox_app_core::settings::KEYBOARD_PRESET, save.preset);
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&save.saved) {
                            let _ = store.set(mailbox_app_core::settings::KEYBOARD_KEYMAP, value);
                        }
                    }
                    self.sync_keymap();
                    self.show_toast("Keyboard shortcuts reset", false);
                }
                settings::SettingsChange::DefaultMailRequested => {
                    match mailbox_desktop::system::make_mail_handler() {
                        Ok(()) => self.show_toast("Mailbox is the default mail app", false),
                        Err(error) => self.show_toast(format!("Mailbox could not become the default mail app: {error}"), true),
                    }
                }
                settings::SettingsChange::ExportRequested => {
                    self.request_backup(true);
                }
                settings::SettingsChange::ImportRequested => {
                    self.request_backup(false);
                }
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
        self.accounts.scanner_rows.clone()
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

    fn open_signature_window(&mut self, account_id: u64, address: String, name: String) {
        self.accounts.select_account(account_id);
        self.open_signature_editor(account_id, &address, &name);
    }

    fn open_bridge(&mut self) {
        self.screen = Screen::Accounts;
        self.show_toast("Install and start Proton Bridge, then connect again.", false);
    }
}

impl signature_editor::SignatureEditorHost for State {
    fn signature_editor(&self) -> &signature_editor::SignatureEditorState {
        &self.signature_editor
    }

    fn signature_editor_mut(&mut self) -> &mut signature_editor::SignatureEditorState {
        &mut self.signature_editor
    }

    fn signature_account_tone(&self) -> usize {
        self.accounts
            .accounts
            .iter()
            .find(|account| account.id == self.signature_editor.account_id)
            .map(|account| account.tone)
            .unwrap_or(1)
    }

    fn signature_ai_config(&self) -> signature_editor::SignatureAiConfig {
        let ai = &self.accounts.ai;
        let backend = if ai.selected_backend.is_empty() {
            self.settings.agent_backend.clone()
        } else {
            ai.selected_backend.clone()
        };
        signature_editor::SignatureAiConfig {
            enabled: ai.enabled,
            backend,
            model: ai.model.clone(),
            commands: serde_json::to_string(&ai.commands).unwrap_or_default(),
            search_path: String::new(),
        }
    }

    fn signature_ai_enabled(&self) -> bool {
        self.accounts.ai.enabled
    }

    fn signature_close(&mut self) {
        self.close_signature_editor();
    }

    fn signature_ai_start(&mut self, words: Option<String>) {
        let config = self.signature_ai_config();
        let request = self.signature_editor.begin_ai(words, &config);
        if let Some(request) = request {
            self.signature_editor.spawn_ai(request);
        }
    }

    fn signature_enable_ai(&mut self) {
        self.accounts.set_ai_enabled(true);
    }

    fn signature_save_request(&mut self, without_logo: bool) {
        self.save_signature_editor(without_logo);
    }

    fn signature_remove_request(&mut self) {
        self.remove_signature_editor();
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
            ThemeEditorOutcome::Saved { .. }
            | ThemeEditorOutcome::Imported { .. }
            | ThemeEditorOutcome::Activated(_)
            | ThemeEditorOutcome::LightThemeSet(_)
            | ThemeEditorOutcome::Deleted { .. }
            | ThemeEditorOutcome::Undone(_) => {
                if let Some(session) = &self.profile {
                    session.set_theme(&self.theme_editor.active_id);
                    session.set_theme_light(&self.theme_editor.active_id_light);
                }
                self.rebuild_palette();
            }
            _ => {}
        }
        let closes = match &outcome {
            ThemeEditorOutcome::Saved { used, .. } | ThemeEditorOutcome::Imported { used, .. } => !used,
            ThemeEditorOutcome::Reverted => true,
            _ => false,
        };
        if closes && self.screen == Screen::Themes {
            self.screen = Screen::Mail;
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
                let subject = self
                    .current
                    .as_ref()
                    .map(|thread| thread.subject.as_str())
                    .unwrap_or("Mailbox");
                let dir = std::env::var_os("XDG_DOWNLOAD_DIR")
                    .map(std::path::PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME").map(|home| {
                            std::path::PathBuf::from(home).join("Downloads")
                        })
                    });
                let Some(path) = dir.map(|dir| dir.join(crate::mail::pdf::suggested_name(subject))) else {
                    self.show_toast("Mailbox could not find a folder for the PDF.", false);
                    return;
                };
                let Some(path) = path.to_str().map(str::to_owned) else {
                    self.show_toast("Mailbox could not find a folder for the PDF.", false);
                    return;
                };
                if let Some(service) = mailbox_app_core::service::started()
                    && let Some(request) = crate::mail::pdf::thread_request(self, &path, None)
                {
                    service.spawn(async move {
                        let _ = mailbox_app_core::pdf_export::save(service, request).await;
                    });
                    self.show_toast(format!("Saved {path}"), false);
                } else {
                    self.show_toast("Mailbox could not save this thread as a PDF.", false);
                }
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

fn signature_window_poll(s: &mut State, _now: f64, _tx: &mut rune::Tx) -> bool {
    s.poll_signature_editor()
}

/// Keys for the signature editor window: Esc steps back, then cancel; the keymap runs
/// signature actions.
pub fn signature_window_on_key(
    s: &mut State,
    ev: &rune::KeyEvent,
    tx: &mut rune::Tx,
) -> bool {
    use rune::Key;
    if !s.signature_editor.open {
        return false;
    }
    if matches!(ev.key, Key::Escape) {
        if s.signature_editor.is_ai_busy() {
            s.signature_editor.stop_ai();
        } else if s.signature_editor.show_html {
            s.signature_editor.show_html = false;
        } else {
            s.close_signature_editor();
        }
        return true;
    }
    if let Some(handled) = s.dispatch_keymap(
        ev,
        &[
            mailbox_keymap::Scope::App,
            mailbox_keymap::Scope::Signature,
        ],
        tx,
    ) {
        return handled;
    }
    false
}

/// Global unhandled-key shortcuts, dispatched through the saved keymap.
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
        return false;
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
        if let Some(handled) = s.dispatch_keymap(ev, &[mailbox_keymap::Scope::App, mailbox_keymap::Scope::Compose], tx) {
            return handled;
        }
        return false;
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
        s.keymap.clear_steps();
        if let Some(handled) = s.dispatch_keymap(ev, &[mailbox_keymap::Scope::App, mailbox_keymap::Scope::Calendar], tx) {
            return handled;
        }
        return false;
    }
    if s.screen != Screen::Mail {
        s.keymap.clear_steps();
        if let Some(handled) = s.dispatch_keymap(ev, &[mailbox_keymap::Scope::App], tx) {
            return handled;
        }
        return false;
    }
    if s.dialog.is_some() {
        s.keymap.clear_steps();
        if let Some(handled) = s.dispatch_keymap(ev, &[mailbox_keymap::Scope::App], tx) {
            return handled;
        }
        return false;
    }
    if matches!(ev.key, Key::Escape) && s.selection_count() > 0 {
        s.clear_selection();
        return true;
    }
    if let Some(handled) = s.dispatch_keymap(ev, &[mailbox_keymap::Scope::App, mailbox_keymap::Scope::Mail], tx) {
        return handled;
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
            _ => {}
        }
    }
    false
}

impl State {
    fn dispatch_keymap(
        &mut self,
        ev: &rune::KeyEvent,
        scopes: &[mailbox_keymap::Scope],
        tx: &mut rune::Tx,
    ) -> Option<bool> {
        let chord = crate::keys::chord_from_event(ev)?;
        match self.keymap.press(chord, scopes) {
            crate::keys::Dispatch::Action(action) => {
                self.run_key_action_with_tx(&action, Some(tx));
                Some(true)
            }
            crate::keys::Dispatch::Pending => Some(true),
            crate::keys::Dispatch::None => None,
        }
    }

    pub fn run_key_action(&mut self, action: &str) -> bool {
        self.run_key_action_with_tx(action, None)
    }

    fn run_key_action_with_tx(&mut self, action: &str, tx: Option<&mut rune::Tx>) -> bool {
        match action {
            "app.quit" => self.quit_requested = true,
            "app.settings" => {
                self.dialog = None;
                self.screen = Screen::Settings;
            }
            "app.commandPalette" => self.commands.open_palette(),
            "app.goMail" => {
                self.dialog = None;
                self.screen = Screen::Mail;
            }
            "app.goCalendar" => {
                self.dialog = None;
                self.screen = Screen::Calendar;
            }
            "app.back" | "app.forward" | "app.focusNext" | "app.focusPrevious" => {}
            "app.undo" => self.undo_last_action(),
            "workspace.next" => {
                if self.screen == Screen::Calendar {
                    let day = self.calendar.selected_day + 1;
                    self.calendar.select_day(day);
                } else {
                    self.move_mail_selection(1);
                }
            }
            "workspace.previous" => {
                if self.screen == Screen::Calendar {
                    let day = self.calendar.selected_day - 1;
                    self.calendar.select_day(day);
                } else {
                    self.move_mail_selection(-1);
                }
            }
            "workspace.search" => {
                if self.screen == Screen::Mail {
                    self.query.focused = true;
                }
            }
            "workspace.toggleSidebar" => self.toggle_sidebar(),
            "workspace.shortcuts" => self.commands.open_shortcuts(),
            "workspace.account1"
            | "workspace.account2"
            | "workspace.account3"
            | "workspace.account4"
            | "workspace.account5"
            | "workspace.account6"
            | "workspace.account7"
            | "workspace.account8"
            | "workspace.account9" => {
                let index = action
                    .rsplit_once("account")
                    .and_then(|(_, number)| number.parse::<usize>().ok())
                    .unwrap_or(0);
                if let Some(account) = self.adapter.accounts().get(index.saturating_sub(1)).cloned() {
                    self.select_account(account.id);
                }
            }
            "view.zoomIn" | "view.zoomOut" | "view.zoomReset" => {}
            "mail.open" => {
                if let Some(id) = self.selected_thread.clone() {
                    self.select_thread(&id);
                }
            }
            "mail.archive" => self.archive_current(),
            "mail.delete" => self.delete_current(),
            "mail.star" => self.toggle_star(),
            "mail.toggleRead" => self.toggle_current_unread(),
            "mail.move" => self.move_menu_open = true,
            "mail.select" => {
                if let Some(id) = self.selected_thread.clone() {
                    self.toggle_thread_selected(&id);
                }
            }
            "mail.selectDown" => self.select_with_delta(1),
            "mail.selectUp" => self.select_with_delta(-1),
            "mail.selectAll" => self.select_all_visible(),
            "mail.details" => self.reader_menu_open = !self.reader_menu_open,
            "mail.viewOriginal" => {}
            "mail.viewOptions" => self.open_dialog(DialogKind::ViewOptions),
            "mail.togglePane" => self.toggle_sidebar(),
            "mail.toggleFullView" => self.reader_full = !self.reader_full,
            "mail.goInbox" => self.open_folder("inbox"),
            "mail.goStarred" => self.open_folder("starred"),
            "mail.goSent" => self.open_folder("sent"),
            "mail.goDrafts" => self.open_folder("drafts"),
            "mail.goArchive" => self.open_folder("archive"),
            "mail.compose" => self.open_dialog(DialogKind::Compose),
            "mail.reply" => self.open_reply_to_current(),
            "mail.replyAll" => self.open_reply_all_to_current(),
            "mail.replyList" => self.open_reply_list_to_current(),
            "mail.forward" => self.open_forward_from_current(),
            "calendar.newEvent"
            | "calendar.today"
            | "calendar.dayView"
            | "calendar.weekView"
            | "calendar.monthView"
            | "calendar.editEvent" => {
                calendar::apply_action(&mut self.calendar, action, tx);
            }
            "compose.send" => {
                let _ = self.compose.send();
            }
            "compose.sendLater" => {
                let _ = self.compose.open_send_later_picker();
            }
            "compose.attach" => {
                self.pending_pick_attachments = true;
            }
            "signature.save" => {
                if self.signature_editor.is_open()
                    && self.signature_editor.is_dirty()
                    && !self.signature_editor.is_busy()
                {
                    self.save_signature_editor(false);
                }
            }
            "signature.toggleHtml" => {
                if self.signature_editor.is_open() {
                    self.signature_editor.show_html = !self.signature_editor.show_html;
                }
            }
            "signature.askAi" => {}
            _ => {}
        }
        true
    }

    fn select_with_delta(&mut self, delta: isize) {
        let Some(id) = self.selected_thread.clone() else { return };
        self.move_mail_selection(delta);
        if let Some(next) = self.selected_thread.clone()
            && next != id
            && !self.is_thread_selected(&next)
        {
            self.toggle_thread_selected(&next);
        }
    }
}

/// Per-frame poll: closes the window on a requested quit and advances compose timers.
pub fn poll(s: &mut State, now: f64, tx: &mut rune::Tx) -> bool {
    let dt = if now >= s.last_poll { now - s.last_poll } else { 0.0 };
    s.last_poll = now;
    if s.hide_frames > 0 {
        s.hide_frames -= 1;
        if s.hide_frames == 0 {
            if let Some(handle) = &s.handle {
                handle.hide();
            }
            s.window_shown = false;
        }
    }
    let launched = s.drain_launches();
    if s.test_notification {
        s.test_notification = false;
        match crate::platform::send_test_notification() {
            Ok(()) => s.show_toast("Test notification sent", false),
            Err(message) => s.show_toast(message, true),
        }
    }
    if s.quit_requested {
        s.quit_requested = false;
        tx.quit();
        return true;
    }
    if launched {
        return true;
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
    if s.adapter.is_real()
        && let Some(service) = mailbox_app_core::service::started()
    {
        if s.calendar.sync_today(calendar::local_today()) {
            changed = true;
        }
        s.accounts.poll(service);
        if s.drain_account_effects() {
            changed = true;
        }
        if matches!(s.screen, Screen::Calendar | Screen::BookingFlow) {
            if s.calendar.apply_service_refresh(service) {
                changed = true;
            }
            if s.booking_flow.apply_service_refresh(service) {
                changed = true;
            }
        }
    }
    if s.pending_pick_attachments {
        s.pending_pick_attachments = false;
        tx.open_files(
            rune::FileDialogOptions {
                title: "Attach files".into(),
                ..Default::default()
            },
            |state: &mut State, result, _| match result {
                Ok(Some(paths)) => {
                    if let Some(error) = state.compose.attach_paths(paths.into_iter().collect()).into_iter().next() {
                        state.show_toast(error, true);
                    }
                }
                Ok(None) => {}
                Err(error) => state.show_toast(
                    format!("Mailbox could not open the file dialog: {error}"),
                    true,
                ),
            },
        );
    }
    if let Some(pending) = s.pending_backup.take() {
        match pending {
            PendingBackup::Export(request) => {
                tx.save_file(
                    rune::FileDialogOptions {
                        title: "Export Mailbox data".into(),
                        file_name: Some(format!("Mailbox.{}", mailbox_migrate::file::EXTENSION)),
                        ..Default::default()
                    },
                    move |state: &mut State, result, _| match result {
                        Ok(Some(path)) => state.start_backup_export(path, request),
                        Ok(None) => {}
                        Err(error) => state.show_toast(
                            format!("Mailbox could not open the save dialog: {error}"),
                            true,
                        ),
                    },
                );
            }
            PendingBackup::Import => {
                tx.open_file(
                    rune::FileDialogOptions {
                        title: "Import Mailbox data".into(),
                        ..Default::default()
                    },
                    |state: &mut State, result, _| match result {
                        Ok(Some(path)) => state.start_backup_import(path),
                        Ok(None) => {}
                        Err(error) => state.show_toast(
                            format!("Mailbox could not open the file: {error}"),
                            true,
                        ),
                    },
                );
            }
        }
    }
    let backup_done = s.backup_result.lock().ok().and_then(|mut slot| slot.take());
    if let Some(notice) = backup_done {
        match notice {
            BackupNotice::Done(result) => {
                s.show_toast(result.message, result.error);
                if result.reload {
                    if let Some(store) = s.settings.store().cloned() {
                        let section = s.settings.section;
                        s.settings = settings::SettingsState::from_store(store);
                        s.settings.section = section;
                        s.apply_settings_snapshot();
                        s.rebuild_palette();
                    }
                    if let Some(service) = mailbox_app_core::service::started() {
                        s.accounts.load_real(service, s.settings.store().cloned());
                        s.accounts.refresh_real();
                    }
                    s.calendar_loaded = false;
                    s.sync_keymap();
                    s.refresh_threads();
                }
            }
            BackupNotice::Password { path, wrong } => {
                s.backup_locked_path = Some(path);
                s.backup_password_error = wrong.then(|| "That password did not open the file.".to_string());
                s.backup_password = rune::TextEdit::new("").secure();
            }
            BackupNotice::Failed(message) => s.show_toast(message, true),
        }
        changed = true;
    }
    attachments::drain_state_requests(s, tx);
    if s.pending_server_search.is_some()
        && let Some(result) = crate::service_adapter::poll_server_search()
        && s.pending_server_search.as_deref() == Some(result.query.as_str())
        && result.account == s.account_filter
    {
        s.pending_server_search = None;
        if result.failed {
            s.show_toast("Mailbox could not search the server. Showing local results.", false);
        } else {
            s.threads = result.threads;
            s.server_query = true;
            s.apply_filter();
            if s.selected_thread.as_ref().is_none_or(|id| {
                !s.threads.iter().any(|thread| thread.id == *id)
            }) {
                if let Some(id) = s
                    .visible
                    .first()
                    .and_then(|&index| s.threads.get(index))
                    .map(|thread| thread.id.clone())
                {
                    s.select_thread(&id);
                } else {
                    s.selected_thread = None;
                    s.current = None;
                    s.expanded.clear();
                }
            }
            changed = true;
        }
    }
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
                let request = s
                    .compose
                    .to_send_request(s.compose.draft_id.clone(), s.undo_seconds);
                s.adapter.send_message(&request)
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
    if s.signature_editor.open && s.poll_signature_editor() {
        changed = true;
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

#[cfg(test)]
mod tests {
    use crate::accounts::{AccountsState, Alias};
    use crate::adapter::{
        AccountSummary, FolderItem, MailAdapter, ThreadDetail, ThreadSummary,
    };
    use rune::{Key, KeyEvent, Mods, TextEdit};
    use super::*;
    use mailbox_migrate::file::Part;

    #[test]
    fn export_options_require_at_least_one_part() {
        let none = BackupExportOptions {
            accounts: false,
            settings: false,
            sign_ins: false,
        };
        assert!(none.is_empty());

        let one = BackupExportOptions {
            accounts: true,
            settings: false,
            sign_ins: false,
        };
        assert!(!one.is_empty());
    }

    #[test]
    fn export_options_map_to_parts() {
        let all = BackupExportOptions {
            accounts: true,
            settings: true,
            sign_ins: true,
        };
        assert_eq!(
            all.parts(),
            vec![Part::Accounts, Part::Settings, Part::SignIns]
        );

        let settings = BackupExportOptions {
            accounts: false,
            settings: true,
            sign_ins: false,
        };
        assert_eq!(settings.parts(), vec![Part::Settings]);
    }

    #[test]
    fn export_password_is_optional() {
        assert_eq!(backup_export_password(""), None);
        assert_eq!(
            backup_export_password("example-pass"),
            Some("example-pass".to_string())
        );
        assert_eq!(
            backup_export_password(" example pass "),
            Some(" example pass ".to_string())
        );
    }

    struct TwoAccountAdapter;

    fn thread(id: &str, tone: u8) -> ThreadSummary {
        let account_id = if id.starts_with('a') {
            1
        } else if id.starts_with('b') {
            2
        } else {
            1
        };
        ThreadSummary {
            id: id.to_string(),
            sender: "Sender".to_string(),
            subject: "Subject".to_string(),
            snippet: "Snippet".to_string(),
            time: "Now".to_string(),
            account_id,
            account_tone: tone,
            unread: true,
            starred: false,
            attachment: false,
            message_count: 1,
            automated: false,
        }
    }

    fn folder(id: &str, name: &str, count: Option<usize>, new: Option<usize>) -> FolderItem {
        FolderItem {
            id: id.to_string(),
            name: name.to_string(),
            icon: "inbox".to_string(),
            count,
            new,
        }
    }

    impl MailAdapter for TwoAccountAdapter {
        fn accounts(&self) -> Vec<AccountSummary> {
            vec![
                AccountSummary {
                    id: 1,
                    name: "Gmail".into(),
                    address: "one@example.com".into(),
                    tone: 1,
                    icon: String::new(),
                },
                AccountSummary {
                    id: 2,
                    name: "Work".into(),
                    address: "two@example.com".into(),
                    tone: 1,
                    icon: String::new(),
                },
            ]
        }

        fn folders(&self) -> Vec<FolderItem> {
            vec![
                folder("inbox", "Unified Inbox", Some(2), Some(1)),
                folder("starred", "Starred", None, None),
            ]
        }

        fn folders_for(&self, account: Option<i64>) -> Vec<FolderItem> {
            match account {
                None => self.folders(),
                Some(1) => vec![
                    folder("inbox", "Inbox", Some(2), Some(1)),
                    folder("folder:1:Alpha", "Alpha", Some(1), Some(1)),
                    folder("folder:1:Alpha/Child", "Alpha/Child", None, None),
                ],
                Some(2) => vec![
                    folder("inbox", "Inbox", Some(1), Some(1)),
                    folder("folder:2:Beta", "Beta", None, None),
                ],
                Some(_) => Vec::new(),
            }
        }

        fn threads(&self, _folder: &str) -> Vec<ThreadSummary> {
            vec![thread("a", 1), thread("b", 1)]
        }

        fn threads_for(&self, account: Option<i64>, folder: &str) -> Vec<ThreadSummary> {
            match (account, folder) {
                (None, "drafts") => vec![thread("a-draft", 1), thread("b-draft", 1)],
                (None, _) => self.threads("inbox"),
                (Some(1), "drafts") => vec![thread("a-draft", 1)],
                (Some(2), "drafts") => vec![thread("b-draft", 1)],
                (Some(1), _) => vec![thread("a", 1)],
                (Some(2), _) => vec![thread("b", 1)],
                (Some(_), _) => Vec::new(),
            }
        }

        fn search_for(&self, account: Option<i64>, _query: &str) -> Vec<ThreadSummary> {
            match account {
                None => vec![thread("a-search", 1), thread("b-search", 1)],
                Some(1) => vec![thread("a-search", 1)],
                Some(2) => vec![thread("b-search", 1)],
                Some(_) => Vec::new(),
            }
        }

        fn outbox_rows_for(&self, account: Option<i64>, scheduled: bool) -> Vec<ThreadSummary> {
            match (account, scheduled) {
                (None, false) => vec![thread("a-outbox", 1), thread("b-outbox", 1)],
                (None, true) => vec![thread("a-sched", 1), thread("b-sched", 1)],
                (Some(1), false) => vec![thread("a-outbox", 1)],
                (Some(2), false) => vec![thread("b-outbox", 1)],
                (Some(1), true) => vec![thread("a-sched", 1)],
                (Some(2), true) => vec![thread("b-sched", 1)],
                _ => Vec::new(),
            }
        }

        fn is_real(&self) -> bool {
            true
        }

        fn thread(&self, _id: &str) -> Option<ThreadDetail> {
            None
        }
    }

    fn test_state(adapter: Box<dyn MailAdapter>) -> State {
        let mut state = State::test_demo();
        state.adapter = adapter;
        state.show_all_accounts();
        state
    }

    #[test]
    fn selecting_accounts_uses_unique_ids_for_folders_and_threads() {
        let mut state = test_state(Box::new(TwoAccountAdapter));
        assert_eq!(state.folder_list()[0].name, "Unified Inbox");
        assert_eq!(state.threads.len(), 2);

        state.select_account(1);
        assert_eq!(state.account_filter, Some(1));
        assert_eq!(
            state.folder_list().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["inbox", "folder:1:Alpha", "folder:1:Alpha/Child"]
        );
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(state.visible.len(), 1);

        state.select_account(2);
        assert_eq!(state.account_filter, Some(2));
        assert_eq!(
            state.folder_list().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["inbox", "folder:2:Beta"]
        );
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
        assert_eq!(state.visible.len(), 1);

        state.show_all_accounts();
        assert_eq!(state.account_filter, None);
        assert_eq!(state.folder_list()[0].name, "Unified Inbox");
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(state.folder_title(), "Unified Inbox");
    }

    fn runtime(state: State) -> rune::Runtime<State> {
        let mut rt = rune::Runtime::new(
            state,
            crate::shell::view,
            (1440.0, 2200.0),
            rune::Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    fn element(rt: &rune::Runtime<State>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| !element.exiting && element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
    }

    #[test]
    fn shell_rail_selects_by_id_and_restores_unified_folders() {
        let mut state = State::test_demo();
        state.adapter = Box::new(TwoAccountAdapter);
        state.show_all_accounts();
        state.sync_keymap();
        let mut rt = runtime(state);

        let _ = element(&rt, "rail-account-1");
        let _ = element(&rt, "rail-account-2");
        let scroll = element(&rt, "sidebar-scroll");
        assert!(scroll.rect[3] > 100.0, "sidebar scroll must keep its height");

        rt.click("rail-account-2");
        assert_eq!(rt.state.account_filter, Some(2));
        rt.frame(0.0);
        assert_eq!(
            rt.state.folder_list().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["inbox", "folder:2:Beta"]
        );
        let folders: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|el| el.key.as_deref().is_some_and(|key| key.starts_with("folder-")))
            .collect();
        assert!(folders.iter().any(|el| el.label.as_deref().is_some_and(|l| l.contains("Beta"))));
        assert!(!folders.iter().any(|el| el.label.as_deref().is_some_and(|l| l.contains("Alpha"))));

        rt.click("rail-all-accounts");
        assert_eq!(rt.state.account_filter, None);
        rt.frame(0.0);
        let unified = element(&rt, "folder-inbox");
        assert!(unified.label.as_deref().is_some_and(|l| l.starts_with("Unified Inbox")));
        assert!(
            unified.label.as_deref().is_some_and(|l| l.contains("1 new") && !l.contains("unread")),
            "default New mode unified inbox announces new: {:?}",
            unified.label
        );

        let group = element(&rt, "sidebar-account-1");
        assert_eq!(group.role, "button");
        assert!(!rt.state.account_group_open(1));
        rt.click("sidebar-account-1");
        rt.frame(0.0);
        assert!(rt.state.account_group_open(1));
        let parent = element(&rt, "folder-label-folder:1:Alpha");
        let child = element(&rt, "folder-label-folder:1:Alpha/Child");
        assert!(
            child.rect[0] >= parent.rect[0] + 20.0,
            "grouped child folder must indent: parent {} child {}",
            parent.rect[0],
            child.rect[0]
        );
        assert!(element(&rt, "folder-folder:1:Alpha/Child").label.as_deref().is_some_and(|l| l.starts_with("Child")));
        rt.click("sidebar-account-1");
        rt.frame(0.0);
        assert!(!rt.state.account_group_open(1));
        assert!(!rt.elements().iter().any(|el| {
            !el.exiting && el.key.as_deref() == Some("folder-folder:1:Alpha")
        }));

        rt.click("rail-account-1");
        rt.frame(0.0);
        let parent = element(&rt, "folder-label-folder:1:Alpha");
        let child = element(&rt, "folder-label-folder:1:Alpha/Child");
        assert!(
            child.rect[0] >= parent.rect[0] + 16.0,
            "selected account child folder must indent"
        );
        let inbox = element(&rt, "folder-inbox");
        assert!(
            inbox.label.as_deref().is_some_and(|l| l.contains("1 new") && !l.contains("unread")),
            "default New mode inbox announces new: {:?}",
            inbox.label
        );
        let alpha = element(&rt, "folder-folder:1:Alpha");
        assert_eq!(
            alpha.label.as_deref(),
            Some("Alpha"),
            "New mode hides custom folder counts"
        );
        rt.update(|state, _tx| {
            state.sidebar_counts = crate::settings::SidebarCounts::Unread;
        });
        rt.frame(0.0);
        let inbox = element(&rt, "folder-inbox");
        assert!(
            inbox.label.as_deref().is_some_and(|l| l.contains("2 unread") && !l.contains("new")),
            "Unread mode inbox announces unread: {:?}",
            inbox.label
        );
        let alpha = element(&rt, "folder-folder:1:Alpha");
        assert!(
            alpha.label.as_deref().is_some_and(|l| l.contains("1 unread")),
            "custom folder count must announce unread: {:?}",
            alpha.label
        );
        rt.click("rail-all-accounts");
        rt.frame(0.0);
        let unified = element(&rt, "folder-inbox");
        assert!(
            unified.label.as_deref().is_some_and(|l| l.contains("2 unread")),
            "Unread mode unified inbox announces unread: {:?}",
            unified.label
        );
    }

    #[test]
    fn selected_account_scopes_drafts_search_outbox_and_scheduled() {
        let mut state = test_state(Box::new(TwoAccountAdapter));
        state.search_on_server = false;

        state.select_account(1);
        state.open_folder("drafts");
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a-draft"]);

        state.query = TextEdit::new("needle");
        state.filter_changed();
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a-search"]);
        assert_eq!(state.visible.len(), 1);

        state.query = TextEdit::new("");
        state.open_folder("outbox");
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a-outbox"]);
        state.open_folder("scheduled");
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a-sched"]);

        state.select_account(1);
        state.threads = vec![thread("a", 1), thread("b", 1)];
        state.apply_filter();
        assert_eq!(state.visible.len(), 1, "foreign account thread must be filtered");
        assert_eq!(state.threads[state.visible[0]].id, "a");

        state.select_account(2);
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
        assert_eq!(state.visible.len(), 1);
        state.open_folder("drafts");
        assert_eq!(state.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["b-draft"]);
    }

    #[test]
    fn account_fields_accept_typed_text_and_save_controls_apply() {
        let mut state = State::test_demo();
        state.screen = Screen::Accounts;
        state.accounts.open_account(1);
        let mut rt = runtime(state);
        let type_key = |rt: &mut rune::Runtime<State>, key: rune::Key| {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(0.0);
        };

        rt.click("account-sender-name");
        rt.frame(0.0);
        type_key(&mut rt, Key::End);
        type_key(&mut rt, Key::Text(" Jr".into()));
        let edited_sender = rt
            .state
            .accounts
            .settings(1)
            .unwrap()
            .sender_name_edit
            .text
            .clone();
        assert!(edited_sender.ends_with(" Jr"), "typed sender name: {edited_sender:?}");
        rt.click("account-save-sender");
        rt.frame(0.0);
        assert_eq!(
            rt.state.accounts.settings(1).unwrap().sender_name,
            edited_sender.trim()
        );

        rt.click("account-alias-address");
        rt.frame(0.0);
        type_key(&mut rt, Key::Text("alias@example.com".into()));
        rt.click("account-alias-name");
        rt.frame(0.0);
        type_key(&mut rt, Key::Text("Alias".into()));
        rt.click("account-add-alias");
        rt.frame(0.0);
        assert!(rt.state.accounts.aliases(1).iter().any(|alias| {
            alias.address == "alias@example.com" && alias.name == "Alias"
        }));

        rt.click("account-signature-text");
        rt.frame(0.0);
        type_key(&mut rt, Key::Text("Thanks".into()));
        rt.click("account-save-signature");
        rt.frame(0.0);
        assert_eq!(rt.state.accounts.signature(1).unwrap().text, "Thanks");
    }

    #[test]
    fn account_sending_and_signature_fields_have_usable_width() {
        let mut state = State::test_demo();
        state.screen = Screen::Accounts;
        state.accounts.open_account(1);
        let rt = runtime(state);
        for key in [
            "account-sender-name",
            "account-alias-address",
            "account-alias-name",
            "account-signature-text",
        ] {
            let el = element(&rt, key);
            assert!(
                el.rect[2] >= 120.0,
                "{key} is too narrow: {}",
                el.rect[2]
            );
            assert!(el.focusable, "{key} must be focusable");
            assert_eq!(el.role, "textbox");
        }
    }

    #[test]
    fn sender_alias_and_signature_edits_apply_from_field_state() {
        let mut state = AccountsState::demo();
        state.settings_mut(1).unwrap().sender_name_edit = TextEdit::new("Alex Rivera");
        assert!(state.apply_sender_name_edit(1));
        assert_eq!(state.settings(1).unwrap().sender_name, "Alex Rivera");

        state.settings_mut(1).unwrap().alias_address_edit = TextEdit::new("alex@example.com");
        state.settings_mut(1).unwrap().alias_name_edit = TextEdit::new("Alex");
        assert!(state.add_alias_from_edits(1));
        assert_eq!(
            state.aliases(1).last(),
            Some(&Alias {
                address: "alex@example.com".into(),
                name: "Alex".into(),
            })
        );

        state.settings_mut(1).unwrap().signature_edit = TextEdit::new("Alex\nMailbox");
        assert!(state.apply_signature_edit(1));
        assert_eq!(state.signature(1).unwrap().text, "Alex\nMailbox");
    }

    #[test]
    fn settings_layout_action_updates_state_palette_layout() {
        use crate::settings::{ApplyOutcome, SettingsAction, SettingsHost, SettingsChange};
        use mailbox_ui_rune::Layout;

        let mut state = State::test_demo();
        assert!(!state.theme_editor.entries.is_empty());
        assert_eq!(state.palette.layout(), Layout::Classic);

        let outcome = state.settings.apply(SettingsAction::SetLayout(Layout::Islands));
        assert_eq!(
            outcome,
            ApplyOutcome::Applied {
                change: SettingsChange::Layout(Layout::Islands),
                persisted: false,
            }
        );
        SettingsHost::settings_applied(&mut state, outcome);
        assert_eq!(state.layout, Layout::Islands);
        assert_eq!(state.palette.layout(), Layout::Islands);
        assert!(state.palette.is_islands());
        assert!(!state.palette.is_inverted());

        let outcome = state.settings.apply(SettingsAction::SetLayout(Layout::Inverted));
        assert_eq!(
            outcome,
            ApplyOutcome::Applied {
                change: SettingsChange::Layout(Layout::Inverted),
                persisted: false,
            }
        );
        SettingsHost::settings_applied(&mut state, outcome);
        assert_eq!(state.layout, Layout::Inverted);
        assert_eq!(state.palette.layout(), Layout::Inverted);
        assert!(state.palette.is_islands());
        assert!(state.palette.is_inverted());
        assert_eq!(state.palette.chrome(), state.palette.raw("inverted-chrome"));
        assert_eq!(state.palette.island(), state.palette.raw("inverted-island"));
    }

    #[test]
    fn style_choice_click_updates_state_palette_and_shell() {
        let mut state = State::test_demo();
        state.screen = Screen::Settings;
        state.settings.section = crate::settings::Section::Appearance;
        state.sync_keymap();
        let mut rt = runtime(state);
        rt.click("settings-choice-style-islands");
        rt.frame(0.0);
        assert_eq!(rt.state.layout, Layout::Islands);
        assert_eq!(rt.state.palette.layout(), Layout::Islands);
        assert_eq!(rt.state.settings.layout, Layout::Islands);

        rt.click("settings-choice-style-inverted");
        rt.frame(0.0);
        assert_eq!(rt.state.layout, Layout::Inverted);
        assert_eq!(rt.state.palette.layout(), Layout::Inverted);
        assert!(rt.state.palette.is_inverted());
    }

    #[test]
    fn cycle_layout_keeps_settings_choice_in_sync() {
        use crate::settings::{Section, SettingsAction, SettingsHost};
        use mailbox_ui_rune::Layout;

        let mut state = State::test_demo();
        state.settings.section = Section::Appearance;
        state.cycle_layout();
        assert_eq!(state.layout, Layout::Islands);
        assert_eq!(state.palette.layout(), Layout::Islands);
        assert_eq!(state.settings.layout, Layout::Islands);

        let outcome = state.settings.apply(SettingsAction::SetLayout(Layout::Classic));
        SettingsHost::settings_applied(&mut state, outcome);
        assert_eq!(state.layout, Layout::Classic);
        assert_eq!(state.palette.layout(), Layout::Classic);
    }
}
