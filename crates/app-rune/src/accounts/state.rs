//! Pure state and decision rules for the Accounts, onboarding and AI/Agents screens.

use std::collections::BTreeMap;

use mailbox_app_core::add_account::{self, same_address};
use mailbox_app_core::agent_access::{self, Access, Column, Note, State as CellState};
use mailbox_app_core::service::Service;
use mailbox_app_core::settings::SettingsStore;
use mailbox_app_core::settings_misc;
use rune::TextEdit;

use super::import::{ImportScan, ImportTarget};
use super::service;

use mailbox_ui_rune::Palette;

/// Render context shared by every accounts view.
#[derive(Clone, Copy)]
pub struct AccountsContext<'a> {
    pub palette: &'a Palette,
    pub text_scale: f32,
}

impl<'a> AccountsContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale: if text_scale.is_finite() && text_scale > 0.0 {
                text_scale
            } else {
                1.0
            },
        }
    }
}

/// Host state that embeds [`AccountsState`].
///
/// Every side effect has a default implementation. The defaults record the action on
/// [`AccountsState`], so existing hosts compile and tests can observe the outcome. A host can
/// override any method to wire a real backend later.
pub trait AccountsHost {
    fn accounts(&self) -> &AccountsState;
    fn accounts_mut(&mut self) -> &mut AccountsState;

    /// Unsent messages in the account's Outbox, for the remove confirmation.
    fn outbox_unsent(&self, _account_id: u64) -> usize {
        0
    }

    /// Drafts that exist only on this computer, for the remove confirmation.
    fn local_drafts(&self, _account_id: u64) -> usize {
        0
    }

    /// Scanned accounts in other mail apps on this computer.
    fn scanner_rows(&self) -> Vec<ScannerRow> {
        self.accounts().scanner_rows.clone()
    }

    fn open_url(&mut self, url: String) {
        let state = self.accounts_mut();
        state.last_opened_url = Some(url);
    }

    fn copy_text(&mut self, text: String) {
        let state = self.accounts_mut();
        state.copied_text = Some(text);
        state.copy_count += 1;
    }

    fn open_outbox(&mut self) {
        self.accounts_mut().outbox_opened = true;
    }

    fn open_notifications(&mut self, account_id: u64) {
        self.accounts_mut().notifications_account = Some(account_id);
    }

    fn open_signature_window(&mut self, account_id: u64, address: String, name: String) {
        self.accounts_mut().signature_request = Some(SignatureRequest {
            account_id,
            address,
            name,
        });
    }

    fn open_bridge(&mut self) {
        self.accounts_mut().bridge_opened = true;
    }
}

impl AccountsHost for AccountsState {
    fn accounts(&self) -> &AccountsState {
        self
    }

    fn accounts_mut(&mut self) -> &mut AccountsState {
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Google,
    Microsoft,
    ICloud,
    Yahoo,
    Fastmail,
    Proton,
    Other,
}

impl Provider {
    pub const ALL: [Provider; 7] = [
        Provider::Google,
        Provider::Microsoft,
        Provider::ICloud,
        Provider::Yahoo,
        Provider::Fastmail,
        Provider::Proton,
        Provider::Other,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Microsoft => "microsoft",
            Self::ICloud => "icloud",
            Self::Yahoo => "yahoo",
            Self::Fastmail => "fastmail",
            Self::Proton => "proton",
            Self::Other => "imap",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Microsoft => "Microsoft",
            Self::ICloud => "iCloud",
            Self::Yahoo => "Yahoo",
            Self::Fastmail => "Fastmail",
            Self::Proton => "Proton",
            Self::Other => "Other provider",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Microsoft => "microsoft",
            Self::ICloud => "mail",
            Self::Yahoo => "mail",
            Self::Fastmail => "send",
            Self::Proton => "shield",
            Self::Other => "globe",
        }
    }

    pub const fn browser_sign_in(self) -> bool {
        matches!(self, Self::Google | Self::Microsoft)
    }

    pub const fn imap_host(self) -> &'static str {
        match self {
            Self::Google => "imap.gmail.com",
            Self::Microsoft => "outlook.office365.com",
            Self::ICloud => "imap.mail.me.com",
            Self::Yahoo => "imap.mail.yahoo.com",
            Self::Fastmail => "imap.fastmail.com",
            Self::Proton => "127.0.0.1",
            Self::Other => "",
        }
    }

    pub const fn smtp_host(self) -> &'static str {
        match self {
            Self::Google => "smtp.gmail.com",
            Self::Microsoft => "smtp.office365.com",
            Self::ICloud => "smtp.mail.me.com",
            Self::Yahoo => "smtp.mail.yahoo.com",
            Self::Fastmail => "smtp.fastmail.com",
            Self::Proton => "127.0.0.1",
            Self::Other => "",
        }
    }

    pub fn from_address(address: &str) -> Self {
        let domain = address
            .trim()
            .rsplit_once('@')
            .map(|(_, domain)| domain.to_lowercase())
            .unwrap_or_default();
        for &(known_domain, provider) in PROVIDER_DOMAINS {
            if domain.as_str() == known_domain {
                return provider;
            }
        }
        Self::Other
    }

    /// The lookup table: hosts and defaults for the named providers.
    pub fn lookup(self) -> ProviderSettings {
        match self {
            Self::Google => ProviderSettings {
                provider: Self::Google,
                imap_host: "imap.gmail.com",
                imap_port: 993,
                imap_security: Security::Tls,
                smtp_host: "smtp.gmail.com",
                smtp_port: 465,
                smtp_security: Security::Tls,
                sent_folder: "[Gmail]/Sent Mail",
                calendar: CalendarKind::Gmail,
            },
            Self::Microsoft => ProviderSettings {
                provider: Self::Microsoft,
                imap_host: "outlook.office365.com",
                imap_port: 993,
                imap_security: Security::Tls,
                smtp_host: "smtp.office365.com",
                smtp_port: 587,
                smtp_security: Security::StartTls,
                sent_folder: "Sent Items",
                calendar: CalendarKind::Gmail,
            },
            Self::ICloud => ProviderSettings {
                provider: Self::ICloud,
                imap_host: "imap.mail.me.com",
                imap_port: 993,
                imap_security: Security::Tls,
                smtp_host: "smtp.mail.me.com",
                smtp_port: 587,
                smtp_security: Security::StartTls,
                sent_folder: "Sent Messages",
                calendar: CalendarKind::CalDav,
            },
            Self::Yahoo => ProviderSettings {
                provider: Self::Yahoo,
                imap_host: "imap.mail.yahoo.com",
                imap_port: 993,
                imap_security: Security::Tls,
                smtp_host: "smtp.mail.yahoo.com",
                smtp_port: 465,
                smtp_security: Security::Tls,
                sent_folder: "Sent",
                calendar: CalendarKind::CalDav,
            },
            Self::Fastmail => ProviderSettings {
                provider: Self::Fastmail,
                imap_host: "imap.fastmail.com",
                imap_port: 993,
                imap_security: Security::Tls,
                smtp_host: "smtp.fastmail.com",
                smtp_port: 465,
                smtp_security: Security::Tls,
                sent_folder: "Sent",
                calendar: CalendarKind::CalDav,
            },
            Self::Proton => ProviderSettings {
                provider: Self::Proton,
                imap_host: "127.0.0.1",
                imap_port: 1143,
                imap_security: Security::Tls,
                smtp_host: "127.0.0.1",
                smtp_port: 1025,
                smtp_security: Security::Tls,
                sent_folder: "Sent",
                calendar: CalendarKind::PasswordOnly,
            },
            Self::Other => ProviderSettings {
                provider: Self::Other,
                imap_host: "",
                imap_port: 993,
                imap_security: Security::Tls,
                smtp_host: "",
                smtp_port: 465,
                smtp_security: Security::Tls,
                sent_folder: "Sent",
                calendar: CalendarKind::OtherHost,
            },
        }
    }

    pub fn lookup_address(address: &str) -> ProviderSettings {
        Self::from_address(address).lookup()
    }
}

pub struct ProviderSettings {
    pub provider: Provider,
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub imap_security: Security,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
    pub smtp_security: Security,
    pub sent_folder: &'static str,
    pub calendar: CalendarKind,
}

/// The provider lookup table used by [`Provider::from_address`].
pub const PROVIDER_DOMAINS: &[(&str, Provider)] = &[
    ("gmail.com", Provider::Google),
    ("googlemail.com", Provider::Google),
    ("outlook.com", Provider::Microsoft),
    ("hotmail.com", Provider::Microsoft),
    ("live.com", Provider::Microsoft),
    ("msn.com", Provider::Microsoft),
    ("office365.com", Provider::Microsoft),
    ("icloud.com", Provider::ICloud),
    ("me.com", Provider::ICloud),
    ("mac.com", Provider::ICloud),
    ("yahoo.com", Provider::Yahoo),
    ("yahoo.co.uk", Provider::Yahoo),
    ("fastmail.com", Provider::Fastmail),
    ("fastmail.fm", Provider::Fastmail),
    ("proton.me", Provider::Proton),
    ("protonmail.com", Provider::Proton),
    ("pm.me", Provider::Proton),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarKind {
    Gmail,
    CalDav,
    OtherHost,
    Connect,
    PasswordOnly,
}

impl CalendarKind {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Gmail => "gmail",
            Self::CalDav => "caldav",
            Self::OtherHost => "other_host",
            Self::Connect => "connect",
            Self::PasswordOnly => "password",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Gmail => "Gmail calendar",
            Self::CalDav => "CalDAV calendar",
            Self::OtherHost => "Calendar on another host",
            Self::Connect => "Connect calendar",
            Self::PasswordOnly => "Calendar password only",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    Tls,
    StartTls,
}

impl Security {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Tls => "tls",
            Self::StartTls => "starttls",
        }
    }

    pub fn label(self) -> &'static str {
        add_account::security_name(self.key())
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Tls => Self::StartTls,
            Self::StartTls => Self::Tls,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Ok,
    Syncing,
    FixNeeded,
    Error,
}

impl Health {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ok => "Connected",
            Self::Syncing => "Syncing",
            Self::FixNeeded => "Sign in again",
            Self::Error => "Sync stopped",
        }
    }

    pub const fn needs_fix(self) -> bool {
        matches!(self, Self::FixNeeded | Self::Error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStatus {
    Ready,
    Loading,
    Empty,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountsScreen {
    Accounts,
    Agents,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: u64,
    pub name: String,
    pub address: String,
    pub provider: Provider,
    pub tone: usize,
    pub health: Health,
    pub note: String,
}

impl Account {
    pub fn mark(&self) -> String {
        self.name
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().collect())
            .unwrap_or_else(|| "?".to_string())
    }
}

/// One sending address of an account, other than its own address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias {
    pub address: String,
    pub name: String,
}

/// The account's signature for its own address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub text: String,
    pub for_replies: bool,
    pub above_quote: bool,
}

impl Signature {
    pub fn preview(&self) -> String {
        self.text.trim().replace('\n', " · ")
    }
}

/// Where Archive moves mail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveChoice {
    Automatic,
    Folder(String),
}

impl ArchiveChoice {
    pub fn label(&self) -> String {
        match self {
            Self::Automatic => "Automatic".to_string(),
            Self::Folder(name) => name.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceKind {
    Mail,
    Sending,
    Calendar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceState {
    On,
    Syncing,
    Paused,
}

impl ServiceState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::Syncing => "Syncing",
            Self::Paused => "Paused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRow {
    pub kind: ServiceKind,
    pub name: &'static str,
    pub detail: String,
    pub state: ServiceState,
}

/// Editable settings of one account shown on the account page.
#[derive(Clone, Debug)]
pub struct AccountSettings {
    pub icon: String,
    pub avatar: Option<String>,
    pub sender_name: String,
    pub aliases: Vec<Alias>,
    pub signature: Option<Signature>,
    pub signature_draft: String,
    pub unified_inbox: bool,
    pub archive: ArchiveChoice,
    pub archive_folders: Vec<String>,
    pub archive_folder_ids: BTreeMap<String, String>,
    pub notifications: String,
    pub calendar_count: usize,
    pub name_edit: TextEdit,
    pub sender_name_edit: TextEdit,
    pub signature_edit: TextEdit,
    pub alias_address_edit: TextEdit,
    pub alias_name_edit: TextEdit,
    pub archive_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureRequest {
    pub account_id: u64,
    pub address: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountChange {
    Renamed(String),
    ToneChosen(usize),
    IconChosen(String),
    AvatarChosen(Option<String>),
    SenderNameSaved(String),
    AliasAdded(String),
    AliasRemoved(String),
    SignatureChanged,
    UnifiedToggled(bool),
    ArchiveChosen(String),
    SyncWindowChanged(String),
    Reordered(Vec<u64>),
}

/// A side effect for the host shell to run after an Accounts action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountEffect {
    OpenUrl(String),
    RefreshMail,
    Toast { message: String, error: bool },
    CloseWizard,
    CalendarsChanged,
    ReloadAccounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentsView {
    Overview,
    Agent,
    Connect,
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelOption {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandStatus {
    Empty,
    Typing,
    Valid,
    Invalid(String),
}

impl CommandStatus {
    pub fn label(&self, backend_name: &str) -> String {
        match self {
            Self::Empty => format!(
                "Mailbox finds {backend_name} on its own. Leave the command empty."
            ),
            Self::Typing => "Mailbox checks this command when you save it.".into(),
            Self::Valid => format!("{backend_name} works with this command."),
            Self::Invalid(message) => message.clone(),
        }
    }

    pub const fn tone_key(&self) -> &'static str {
        match self {
            Self::Empty | Self::Typing => "",
            Self::Valid => "ok",
            Self::Invalid(_) => "danger",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentActivity {
    pub id: u64,
    pub text: String,
    pub account: String,
    pub at: String,
    pub icon: String,
    pub undoable: bool,
    pub undone: bool,
    pub open: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentDetail {
    pub key_made: String,
    pub new_key: Option<String>,
    pub activity: Vec<AgentActivity>,
    pub all_activity: bool,
    pub remove_confirm: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCommandInfo {
    pub agent_id: u64,
    pub name: String,
    pub kind: String,
    pub key: String,
    pub one_command: bool,
}

impl AgentCommandInfo {
    pub fn command(&self) -> String {
        match self.kind.as_str() {
            "claude" => format!("claude mcp add mailbox -- mailbox mcp --key {}", self.key),
            "codex" => format!("codex mcp add mailbox -- mailbox mcp --key {}", self.key),
            _ => format!("mailbox mcp --key {}", self.key),
        }
    }

    pub fn plain(&self) -> String {
        format!("mailbox mcp --key {}", self.key)
    }

    pub fn json(&self) -> String {
        format!(
            "{{\"mcpServers\":{{\"mailbox\":{{\"command\":\"mailbox\",\"args\":[\"mcp\",\"--key\",\"{}\"]}}}}}}",
            self.key
        )
    }

    pub fn display_text(&self) -> String {
        if self.kind == "other" && !self.one_command {
            self.json()
        } else if self.kind == "other" {
            self.plain().to_string()
        } else {
            self.command()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentChange {
    NewKey(u64),
    AccessEdited(u64),
    Undone(u64),
    Opened(String),
    Removed(u64),
    Connected(u64),
    Created(u64),
}

pub const AGENT_KINDS: &[(&str, &str)] = &[
    ("claude", "Claude Code"),
    ("codex", "Codex"),
    ("opencode", "OpenCode"),
    ("agy", "Antigravity"),
    ("other", "Other"),
];

pub const ACCOUNT_ICONS: &[&str] = &["", "mail", "briefcase", "person", "globe", "shield", "send"];

/// Type alias that keeps secret text fields editable and easy to mask in the view.
pub type FieldEdit = TextEdit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    Welcome,
    ChooseProvider,
    Address,
    Looking,
    SignIn,
    ImapSmtp,
    ImportChoose,
    ImportSignIn,
    Calendar,
    Success,
    Failed,
}

impl WizardStep {
    pub const fn number(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::ChooseProvider => 1,
            Self::Address => 2,
            Self::Looking => 3,
            Self::SignIn | Self::ImapSmtp | Self::Calendar => 4,
            Self::ImportChoose | Self::ImportSignIn => 2,
            Self::Success => 5,
            Self::Failed => 3,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome to Mailbox",
            Self::ChooseProvider => "Add an account",
            Self::Address => "Your email address",
            Self::Looking => "Looking for your provider",
            Self::SignIn => "Sign in",
            Self::ImapSmtp => "Server settings",
            Self::ImportChoose => "Add your accounts",
            Self::ImportSignIn => "Sign in to the account",
            Self::Calendar => "Connect your calendar",
            Self::Success => "Your account is ready",
            Self::Failed => "Mailbox could not connect",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserSignIn {
    Idle,
    Waiting,
    Cancelled,
    Denied,
    Refused,
    RefusedAdmin,
    Partial,
    WrongAccount,
    Duplicate,
    TimedOut,
    Offline,
    Failed,
}

impl BrowserSignIn {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Waiting => "waiting",
            Self::Cancelled => "cancelled",
            Self::Denied => "denied",
            Self::Refused => "refused",
            Self::RefusedAdmin => "refusedAdmin",
            Self::Partial => "partial",
            Self::WrongAccount => "wrongAccount",
            Self::Duplicate => "duplicate",
            Self::TimedOut => "timedOut",
            Self::Offline => "offline",
            Self::Failed => "failed",
        }
    }

    pub const fn headline(self) -> &'static str {
        match self {
            Self::Idle => "Sign in in your browser",
            Self::Waiting => "Waiting for your browser",
            Self::Cancelled => "Sign-in cancelled",
            Self::Denied => "Access denied",
            Self::Refused => "Mailbox is not approved yet",
            Self::RefusedAdmin => "Your admin must approve Mailbox",
            Self::Partial => "Some permissions are missing",
            Self::WrongAccount => "Wrong account",
            Self::Duplicate => "Account already in Mailbox",
            Self::TimedOut => "Sign-in timed out",
            Self::Offline => "This computer is offline",
            Self::Failed => "Mailbox could not finish the sign-in",
        }
    }

    pub const fn can_retry(self) -> bool {
        !matches!(self, Self::Idle | Self::Waiting)
    }

    pub const fn is_error(self) -> bool {
        matches!(
            self,
            Self::Denied
                | Self::Refused
                | Self::RefusedAdmin
                | Self::Partial
                | Self::WrongAccount
                | Self::Duplicate
                | Self::TimedOut
                | Self::Offline
                | Self::Failed
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeCertificate {
    pub host: String,
    pub fingerprint: String,
    pub valid_from: String,
    pub valid_to: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScannerStatus {
    Found,
    Empty,
    Unsupported,
    Offline,
    Error,
    Scanning,
    NotFound,
}

impl ScannerStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Found => "Found",
            Self::Empty => "No accounts",
            Self::Unsupported => "Not supported",
            Self::Offline => "Offline",
            Self::Error => "Scan failed",
            Self::Scanning => "Scanning",
            Self::NotFound => "Not found",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScannerRow {
    pub key: String,
    pub app: String,
    pub profile_count: usize,
    pub status: ScannerStatus,
    pub imports: Vec<ImportRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    pub key: String,
    pub app: String,
    pub address: String,
    pub kind: Provider,
    pub addable: bool,
    pub checked: bool,
}

#[derive(Clone, Debug)]
pub struct WizardState {
    pub first_run: bool,
    pub step: WizardStep,
    pub provider: Provider,
    pub address: TextEdit,
    pub sign_in_text: TextEdit,
    pub imap_host: TextEdit,
    pub imap_port: TextEdit,
    pub smtp_host: TextEdit,
    pub smtp_port: TextEdit,
    pub security: Security,
    pub username: TextEdit,
    pub manual_password: FieldEdit,
    pub imap_security: Security,
    pub smtp_security: Security,
    pub sent_folder: TextEdit,
    pub browser: BrowserSignIn,
    pub browser_url: String,
    pub browser_issuer: Provider,
    pub bridge_certificate: Option<BridgeCertificate>,
    pub bridge_trusted: bool,
    pub bridge_declined: bool,
    pub bridge_opened: bool,
    pub calendar_kind: CalendarKind,
    pub calendar_host: TextEdit,
    pub calendar_url: TextEdit,
    pub calendar_password: FieldEdit,
    pub calendar_connected: bool,
    pub calendar_skipped: bool,
    pub calendar_error: Option<String>,
    pub calendar_waiting: bool,
    pub error: Option<String>,
    pub history: Vec<WizardStep>,
    pub imports: Vec<ImportRow>,
    pub import_queue: Vec<usize>,
    pub import_pos: usize,
    pub added_id: Option<u64>,
}

/// The demo scan result used when no host supplies a scanner.
pub fn default_scanner_rows() -> Vec<ScannerRow> {
    let mut thunderbird = vec![
        ImportRow {
            key: "thunderbird/0".into(),
            app: "Thunderbird".into(),
            address: "alex@example.com".into(),
            kind: Provider::Other,
            addable: true,
            checked: false,
        },
        ImportRow {
            key: "thunderbird/1".into(),
            app: "Thunderbird".into(),
            address: "old@example.com".into(),
            kind: Provider::Other,
            addable: false,
            checked: false,
        },
    ];
    let mut geary = vec![ImportRow {
        key: "geary/0".into(),
        app: "Geary".into(),
        address: "ALEX@example.com".into(),
        kind: Provider::Other,
        addable: true,
        checked: false,
    }];
    reset_import_checks(&mut thunderbird);
    reset_import_checks(&mut geary);
    vec![
        ScannerRow {
            key: "thunderbird".into(),
            app: "Thunderbird".into(),
            profile_count: 2,
            status: ScannerStatus::Found,
            imports: thunderbird,
        },
        ScannerRow {
            key: "geary".into(),
            app: "Geary".into(),
            profile_count: 1,
            status: ScannerStatus::Found,
            imports: geary,
        },
    ]
}

/// All import rows of a scan, in app order.
pub fn flatten_scanner_rows(rows: &[ScannerRow]) -> Vec<ImportRow> {
    let mut imports: Vec<ImportRow> = rows
        .iter()
        .flat_map(|row| row.imports.iter().cloned())
        .collect();
    reset_import_checks(&mut imports);
    imports
}

fn demo_imports() -> Vec<ImportRow> {
    flatten_scanner_rows(&default_scanner_rows())
}

fn reset_import_checks(rows: &mut [ImportRow]) {
    let mut seen: Vec<String> = Vec::new();
    for row in rows.iter_mut() {
        row.checked = false;
        if !row.addable {
            continue;
        }
        let address = row.address.trim().to_lowercase();
        if seen.iter().any(|other| same_address(other, &address)) {
            continue;
        }
        seen.push(address);
        row.checked = true;
    }
}

impl WizardState {
    pub fn new_real(first_run: bool) -> Self {
        let mut state = Self::new(first_run);
        state.imports = Vec::new();
        state
    }

    pub fn new(first_run: bool) -> Self {
        Self {
            first_run,
            step: if first_run {
                WizardStep::Welcome
            } else {
                WizardStep::ChooseProvider
            },
            provider: Provider::Other,
            address: TextEdit::new(""),
            sign_in_text: TextEdit::new(""),
            imap_host: TextEdit::new(""),
            imap_port: TextEdit::new(""),
            smtp_host: TextEdit::new(""),
            smtp_port: TextEdit::new(""),
            security: Security::Tls,
            username: TextEdit::new(""),
            manual_password: TextEdit::new(""),
            imap_security: Security::Tls,
            smtp_security: Security::Tls,
            sent_folder: TextEdit::new("Sent"),
            browser: BrowserSignIn::Idle,
            browser_url: String::new(),
            browser_issuer: Provider::Other,
            bridge_certificate: None,
            bridge_trusted: false,
            bridge_declined: false,
            bridge_opened: false,
            calendar_kind: CalendarKind::Gmail,
            calendar_host: TextEdit::new(""),
            calendar_url: TextEdit::new(""),
            calendar_password: TextEdit::new(""),
            calendar_connected: false,
            calendar_skipped: false,
            calendar_error: None,
            calendar_waiting: false,
            error: None,
            history: Vec::new(),
            imports: demo_imports(),
            import_queue: Vec::new(),
            import_pos: 0,
            added_id: None,
        }
    }

    pub fn go(&mut self, step: WizardStep) {
        if self.step != step {
            self.history.push(self.step);
            self.step = step;
        }
        self.error = None;
    }

    pub fn fail(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
        if self.step != WizardStep::Failed {
            self.history.push(self.step);
            self.step = WizardStep::Failed;
        }
    }

    pub fn fill_manual_defaults(&mut self) {
        let lookup = self.provider.lookup();
        let imap_port = add_account::port_for_security("imap", lookup.imap_security.key()).to_string();
        let smtp_port = add_account::port_for_security("smtp", lookup.smtp_security.key()).to_string();
        self.security = lookup.imap_security;
        self.imap_security = lookup.imap_security;
        self.smtp_security = lookup.smtp_security;
        self.imap_host = TextEdit::new(lookup.imap_host);
        self.smtp_host = TextEdit::new(lookup.smtp_host);
        self.imap_port = TextEdit::new(imap_port);
        self.smtp_port = TextEdit::new(smtp_port);
        self.username = TextEdit::new(self.address.text.trim());
        self.manual_password = TextEdit::new("");
        self.sent_folder = TextEdit::new(lookup.sent_folder);
        self.sign_in_text = TextEdit::new("");
    }

    pub fn current_import(&self) -> Option<&ImportRow> {
        self.import_queue
            .get(self.import_pos)
            .and_then(|index| self.imports.get(*index))
    }

    pub fn import_checked_count(&self) -> usize {
        self.imports
            .iter()
            .filter(|row| row.addable && row.checked)
            .count()
    }

    pub fn sign_in_needs_password(&self) -> bool {
        !self.provider.browser_sign_in()
    }

    pub fn browser_headline(&self) -> &'static str {
        self.browser.headline()
    }

    pub fn browser_message(&self) -> String {
        let provider = self.provider.name();
        let address = self.address.text.trim();
        match self.browser {
            BrowserSignIn::Idle => {
                "One sign-in in your browser gives mail and calendar. Mailbox never sees your password."
                    .into()
            }
            BrowserSignIn::Waiting => format!(
                "Finish the sign-in for {address} in your browser, then come back here."
            ),
            BrowserSignIn::Cancelled => "Mailbox cancelled the sign-in. Open the browser again to continue.".into(),
            BrowserSignIn::Denied => "You did not allow Mailbox to read your mail. Mailbox needs mail and calendar access to connect this account.".into(),
            BrowserSignIn::Refused => format!("{provider} has not approved Mailbox for this account yet. Use an app password or try another sign-in method."),
            BrowserSignIn::RefusedAdmin => "Your organization needs an administrator to approve Mailbox before this account can connect.".into(),
            BrowserSignIn::Partial => "Mailbox connected but did not get all the permissions it needs. Try again and allow all of them.".into(),
            BrowserSignIn::WrongAccount => format!("The account you signed in to is not {address}. Sign in with the account you are adding."),
            BrowserSignIn::Duplicate => "The account you signed in to is already in Mailbox.".into(),
            BrowserSignIn::TimedOut => "The sign-in timed out. Open the browser again to continue.".into(),
            BrowserSignIn::Offline => format!("Mailbox could not reach {provider} because this computer is offline. Check your connection, then try again."),
            BrowserSignIn::Failed => format!("Mailbox could not finish the sign-in with {provider}. Try again."),
        }
    }

    pub fn authorize_url(&self) -> String {
        if !self.browser_url.is_empty() {
            return self.browser_url.clone();
        }
        let address = self.address.text.trim();
        match self.provider {
            Provider::Google => format!(
                "https://accounts.google.com/o/oauth2/v2/auth?login_hint={address}"
            ),
            Provider::Microsoft => format!(
                "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?login_hint={address}"
            ),
            _ => String::new(),
        }
    }

    pub fn calendar_copy(&self) -> (String, String) {
        let host = self.calendar_host.text.trim().to_string();
        let address = self.address.text.trim();
        match self.calendar_kind {
            CalendarKind::Gmail => (
                "Use your Gmail calendar".into(),
                format!("Mailbox connects the Google calendar for {address} with the same sign-in."),
            ),
            CalendarKind::CalDav => (
                "Connect your CalDAV calendar".into(),
                if host.is_empty() {
                    "Mailbox uses the calendar server of your provider.".into()
                } else {
                    format!("Mailbox connects to the CalDAV calendar at {host}.")
                },
            ),
            CalendarKind::OtherHost => (
                "Calendar on another server".into(),
                "Enter the address of your calendar server. Mailbox uses it for this account only."
                    .into(),
            ),
            CalendarKind::Connect => (
                "Connect your calendar".into(),
                "Enter your calendar user name and password. Mailbox uses them for the calendar only."
                    .into(),
            ),
            CalendarKind::PasswordOnly => (
                "Calendar password".into(),
                "Your provider uses a separate password for the calendar. Enter it here.".into(),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendState {
    Ready,
    SignedOut,
    Missing,
    Unknown,
    Unavailable,
}

impl BackendState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "Signed in",
            Self::SignedOut => "Not signed in",
            Self::Missing => "Not found",
            Self::Unknown => "Unknown",
            Self::Unavailable => "Unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backend {
    pub id: String,
    pub name: String,
    pub state: BackendState,
    pub version: String,
    pub sign_in: String,
    pub install: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentConnection {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub connected: bool,
    pub used: u64,
}

#[derive(Clone, Debug)]
pub struct AiState {
    pub enabled: bool,
    pub agents_allowed: bool,
    pub selected_backend: String,
    pub model: String,
    pub looked: bool,
    pub looking: bool,
    pub models_loading: bool,
    pub models: Vec<ModelOption>,
    pub command: TextEdit,
    pub command_status: CommandStatus,
    pub backends: Vec<Backend>,
    pub agents: Vec<AgentConnection>,
    pub access: Access,
    pub agent_access: BTreeMap<u64, Access>,
    pub commands: BTreeMap<String, String>,
    pub note: Option<String>,
}

fn demo_access() -> Access {
    let mut accounts = BTreeMap::new();
    accounts.insert(
        "1".to_string(),
        vec!["read".into(), "flags".into(), "see".into()],
    );
    accounts.insert("2".to_string(), vec!["read".into(), "see".into()]);
    Access {
        accounts,
        later: vec!["read".into(), "see".into()],
        mailbox: vec!["appearance".into(), "compose".into()],
    }
}

impl AiState {
    pub fn demo() -> Self {
        Self {
            enabled: true,
            agents_allowed: true,
            selected_backend: String::new(),
            model: String::new(),
            looked: true,
            looking: false,
            models_loading: false,
            models: vec![
                ModelOption {
                    id: "default".into(),
                    name: "Default".into(),
                },
            ],
            command: TextEdit::new(""),
            command_status: CommandStatus::Empty,
            backends: vec![
                Backend {
                    id: "codex".into(),
                    name: "Codex".into(),
                    state: BackendState::Ready,
                    version: "0.42.0".into(),
                    sign_in: "codex login".into(),
                    install: "https://example.com/codex".into(),
                },
                Backend {
                    id: "claude".into(),
                    name: "Claude Code".into(),
                    state: BackendState::SignedOut,
                    version: "1.2.0".into(),
                    sign_in: "claude".into(),
                    install: "https://example.com/claude".into(),
                },
                Backend {
                    id: "opencode".into(),
                    name: "OpenCode".into(),
                    state: BackendState::Missing,
                    version: String::new(),
                    sign_in: "opencode auth login".into(),
                    install: "https://example.com/opencode".into(),
                },
            ],
            agents: vec![
                AgentConnection {
                    id: 1,
                    name: "Claude Code".into(),
                    kind: "claude".into(),
                    connected: true,
                    used: 4,
                },
                AgentConnection {
                    id: 2,
                    name: "Codex".into(),
                    kind: "codex".into(),
                    connected: false,
                    used: 0,
                },
            ],
            access: demo_access(),
            commands: BTreeMap::new(),
            agent_access: BTreeMap::from([
                (1, demo_access()),
                (2, {
                    let mut read_only = Access::default();
                    read_only.accounts.insert("1".into(), vec!["read".into(), "see".into()]);
                    read_only.accounts.insert("2".into(), vec!["read".into(), "see".into()]);
                    read_only
                }),
            ]),
            note: None,
        }
    }

    pub fn effective_backend(&self) -> Option<&Backend> {
        let chosen = self.selected_backend.as_str();
        self.backends
            .iter()
            .find(|backend| backend.id == chosen)
            .or_else(|| {
                self.backends
                    .iter()
                    .find(|backend| backend.state == BackendState::Ready)
            })
            .or_else(|| {
                self.backends.iter().find(|backend| {
                    matches!(
                        backend.state,
                        BackendState::SignedOut | BackendState::Unknown
                    )
                })
            })
            .or_else(|| self.backends.first())
    }

    pub fn no_backend(&self) -> bool {
        self.looked
            && !self.backends.is_empty()
            && self
                .backends
                .iter()
                .all(|backend| backend.state == BackendState::Missing)
    }

    pub fn agent_status_label(&self, agent: &AgentConnection) -> &'static str {
        match settings_misc::ai_agent_status_kind(
            self.enabled && self.agents_allowed,
            agent.connected,
            agent.used as f64,
        )
        .as_str()
        {
            "paused" => "Paused",
            "connected" => "Connected",
            "notConnected" => "Not connected",
            _ => "Waiting to connect",
        }
    }
}

fn default_account_settings(account: &Account) -> AccountSettings {
    let calendar_count = match account.provider {
        Provider::Google | Provider::Microsoft | Provider::ICloud | Provider::Yahoo | Provider::Fastmail => 1,
        Provider::Proton | Provider::Other => 0,
    };
    AccountSettings {
        icon: String::new(),
        avatar: None,
        sender_name: account.name.clone(),
        aliases: Vec::new(),
        signature: None,
        signature_draft: String::new(),
        unified_inbox: true,
        archive: ArchiveChoice::Automatic,
        archive_folders: vec!["Archive".into(), "Sent".into(), "All Mail".into()],
        archive_folder_ids: BTreeMap::new(),
        notifications: "All mail".into(),
        calendar_count,
        name_edit: TextEdit::new(account.name.clone()),
        sender_name_edit: TextEdit::new(account.name.clone()),
        signature_edit: TextEdit::new(""),
        alias_address_edit: TextEdit::new(""),
        alias_name_edit: TextEdit::new(""),
        archive_index: 0,
    }
}

fn demo_activity(agent_id: u64, accounts: &[Account]) -> Vec<AgentActivity> {
    let first = accounts
        .first()
        .map(|account| account.name.clone())
        .unwrap_or_else(|| "Work".into());
    if agent_id == 1 {
        vec![
            AgentActivity {
                id: 11,
                text: "Moved a message to Archive".into(),
                account: first.clone(),
                at: "2 minutes ago".into(),
                icon: "mail".into(),
                undoable: true,
                undone: false,
                open: None,
            },
            AgentActivity {
                id: 12,
                text: "Marked a thread as read".into(),
                account: first.clone(),
                at: "12 minutes ago".into(),
                icon: "check".into(),
                undoable: true,
                undone: false,
                open: None,
            },
            AgentActivity {
                id: 13,
                text: "Wrote a draft reply".into(),
                account: first.clone(),
                at: "1 hour ago".into(),
                icon: "pencil".into(),
                undoable: false,
                undone: false,
                open: Some("drf_101".into()),
            },
            AgentActivity {
                id: 14,
                text: "Searched mail for invoices".into(),
                account: first.clone(),
                at: "2 hours ago".into(),
                icon: "search".into(),
                undoable: false,
                undone: false,
                open: None,
            },
            AgentActivity {
                id: 15,
                text: "Accepted an invitation".into(),
                account: first.clone(),
                at: "Yesterday".into(),
                icon: "calendar".into(),
                undoable: true,
                undone: false,
                open: Some("evt_205".into()),
            },
            AgentActivity {
                id: 16,
                text: "Read a thread".into(),
                account: first,
                at: "2 days ago".into(),
                icon: "eye".into(),
                undoable: false,
                undone: false,
                open: None,
            },
        ]
    } else {
        vec![AgentActivity {
            id: agent_id * 10,
            text: "Read a thread".into(),
            account: first,
            at: "3 days ago".into(),
            icon: "eye".into(),
            undoable: false,
            undone: false,
            open: None,
        }]
    }
}

fn demo_agent_details(accounts: &[Account], agents: &[AgentConnection]) -> BTreeMap<u64, AgentDetail> {
    let mut details = BTreeMap::new();
    for (index, agent) in agents.iter().enumerate() {
        details.insert(
            agent.id,
            AgentDetail {
                key_made: if index == 0 { "today".into() } else { "yesterday".into() },
                new_key: None,
                activity: demo_activity(agent.id, accounts),
                all_activity: false,
                remove_confirm: false,
            },
        );
    }
    details
}

fn read_only_access(columns: &[Column]) -> Access {
    let mut access = Access::default();
    for column in columns {
        access
            .accounts
            .insert(column.id.clone(), vec!["read".into(), "see".into()]);
    }
    access
}

pub struct AccountsState {
    pub accounts: Vec<Account>,
    pub selected: Option<u64>,
    pub status: ListStatus,
    pub wizard: Option<WizardState>,
    pub remove_confirm: Option<u64>,
    pub remove_outbox: usize,
    pub remove_drafts: usize,
    pub remove_busy: bool,
    pub screen: AccountsScreen,
    pub ai: AiState,
    pub message: Option<String>,
    pub account_settings: BTreeMap<u64, AccountSettings>,
    pub detail_open: bool,
    pub scanner_rows: Vec<ScannerRow>,
    pub last_opened_url: Option<String>,
    pub copied_text: Option<String>,
    pub copy_count: usize,
    pub outbox_opened: bool,
    pub notifications_account: Option<u64>,
    pub signature_request: Option<SignatureRequest>,
    pub bridge_opened: bool,
    pub last_account_change: Option<(u64, AccountChange)>,
    pub agents_view: AgentsView,
    pub selected_agent: Option<u64>,
    pub agent_details: BTreeMap<u64, AgentDetail>,
    pub agent_remove_confirm: Option<u64>,
    pub pending_command: Option<AgentCommandInfo>,
    pub agent_connect_kind: String,
    pub agent_connect_name: TextEdit,
    pub agent_connect_access: Access,
    pub agent_connect_making: bool,
    pub last_agent_change: Option<(u64, AgentChange)>,
    pub last_activity_opened: Option<String>,
    pub pending_effects: Vec<AccountEffect>,
    pub pending_changes: Vec<(u64, AccountChange)>,
    pub(crate) import_targets: BTreeMap<String, ImportTarget>,
    pub sync_window: String,
    pub icon_picker_open: bool,
    pub icon_query: TextEdit,
    pub archive_menu_open: bool,
    pub sync_menu_open: bool,
    pub explicit_order: Vec<u64>,
    pub(crate) service: Option<&'static Service>,
    pub(crate) settings: Option<SettingsStore>,
    pub(crate) runtime: service::Runtime,
    pub(crate) real: bool,
    next_id: u64,
    next_agent_id: u64,
    next_key_serial: u64,
}

impl AccountsState {
    pub fn new(accounts: Vec<Account>) -> Self {
        let next_id = accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        let selected = accounts.first().map(|a| a.id);
        let ai = AiState::demo();
        let agent_details = demo_agent_details(&accounts, &ai.agents);
        let next_agent_id = ai.agents.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        let account_settings = accounts
            .iter()
            .map(|account| (account.id, default_account_settings(account)))
            .collect();
        Self {
            status: if accounts.is_empty() {
                ListStatus::Empty
            } else {
                ListStatus::Ready
            },
            accounts,
            selected,
            wizard: None,
            remove_confirm: None,
            remove_outbox: 0,
            remove_drafts: 0,
            remove_busy: false,
            screen: AccountsScreen::Accounts,
            ai,
            message: None,
            account_settings,
            detail_open: false,
            scanner_rows: default_scanner_rows(),
            last_opened_url: None,
            copied_text: None,
            copy_count: 0,
            outbox_opened: false,
            notifications_account: None,
            signature_request: None,
            bridge_opened: false,
            last_account_change: None,
            agents_view: AgentsView::Overview,
            selected_agent: Some(1),
            agent_details,
            agent_remove_confirm: None,
            pending_command: None,
            agent_connect_kind: "claude".into(),
            agent_connect_name: TextEdit::new(""),
            agent_connect_access: Access::default(),
            agent_connect_making: false,
            last_agent_change: None,
            last_activity_opened: None,
            pending_effects: Vec::new(),
            pending_changes: Vec::new(),
            import_targets: BTreeMap::new(),
            sync_window: "14".into(),
            icon_picker_open: false,
            icon_query: TextEdit::new(""),
            archive_menu_open: false,
            sync_menu_open: false,
            explicit_order: Vec::new(),
            service: None,
            settings: None,
            runtime: service::Runtime::default(),
            real: false,
            next_id,
            next_agent_id,
            next_key_serial: 1,
        }
    }

    pub fn demo() -> Self {
        let accounts = vec![
            Account {
                id: 1,
                name: "Work".into(),
                address: "you@example.com".into(),
                provider: Provider::Google,
                tone: 1,
                health: Health::Ok,
                note: "Synced 2 minutes ago.".into(),
            },
            Account {
                id: 2,
                name: "Personal".into(),
                address: "me@example.com".into(),
                provider: Provider::Fastmail,
                tone: 2,
                health: Health::FixNeeded,
                note: "Mailbox needs you to sign in again.".into(),
            },
        ];
        Self::new(accounts)
    }

    pub fn set_status(&mut self, status: ListStatus) {
        self.status = status;
    }

    pub fn set_screen(&mut self, screen: AccountsScreen) {
        self.screen = screen;
    }

    pub fn select_account(&mut self, id: u64) {
        if self.accounts.iter().any(|a| a.id == id) {
            self.selected = Some(id);
        }
    }

    /// Indices in display order: the saved order when present, else the app-core rule `(tone, id)`.
    pub fn display_order(&self) -> Vec<usize> {
        if !self.explicit_order.is_empty() && self.explicit_order.len() == self.accounts.len() {
            let mut order = Vec::with_capacity(self.accounts.len());
            let mut seen = std::collections::BTreeSet::new();
            for id in &self.explicit_order {
                if let Some(index) = self.accounts.iter().position(|account| account.id == *id) {
                    if seen.insert(*id) {
                        order.push(index);
                    }
                }
            }
            if order.len() == self.accounts.len() {
                return order;
            }
        }
        let mut order: Vec<usize> = (0..self.accounts.len()).collect();
        order.sort_by_key(|&index| (self.accounts[index].tone, self.accounts[index].id));
        order
    }

    pub fn is_real(&self) -> bool {
        self.real
    }

    /// Load the real profile accounts, their settings, AI settings and agents.
    pub fn load_real(&mut self, service_ref: &'static Service, store: Option<SettingsStore>) {
        service::load_real(self, service_ref, store);
    }

    /// Reload accounts and agents from the attached Service without resetting the wizard.
    pub fn refresh_real(&mut self) {
        if self.service.is_none() {
            return;
        }
        service::sync_from_service(self);
        service::reload_agents(self);
    }

    /// Advance background Service work and apply queued account changes.
    pub fn poll_service(&mut self) {
        service::poll_service(self);
    }

    /// Poll with the service reference, for a host that does not keep it in the state.
    pub fn poll(&mut self, service_ref: &'static Service) {
        if self.service.is_none() {
            self.service = Some(service_ref);
            self.real = true;
        }
        service::poll_service(self);
    }

    pub fn take_effects(&mut self) -> Vec<AccountEffect> {
        std::mem::take(&mut self.pending_effects)
    }

    pub fn pending_effects(&self) -> &[AccountEffect] {
        &self.pending_effects
    }

    pub fn open_account(&mut self, id: u64) {
        self.select_account(id);
        self.detail_open = true;
        self.screen = AccountsScreen::Accounts;
        self.close_account_menus();
    }

    pub fn back_to_account_list(&mut self) {
        self.detail_open = false;
        self.close_account_menus();
    }

    pub fn close_account_menus(&mut self) {
        self.icon_picker_open = false;
        self.icon_query = TextEdit::new("");
        self.archive_menu_open = false;
        self.sync_menu_open = false;
    }

    pub fn toggle_icon_picker(&mut self) {
        self.icon_picker_open = !self.icon_picker_open;
        self.icon_query = TextEdit::new("");
        if self.icon_picker_open {
            self.archive_menu_open = false;
        }
    }

    pub fn toggle_archive_menu(&mut self) {
        self.archive_menu_open = !self.archive_menu_open;
        if self.archive_menu_open {
            self.icon_picker_open = false;
        }
    }

    pub fn toggle_sync_menu(&mut self) {
        self.sync_menu_open = !self.sync_menu_open;
    }

    pub fn selected_account(&self) -> Option<&Account> {
        self.selected
            .and_then(|id| self.accounts.iter().find(|a| a.id == id))
    }

    pub fn settings(&self, id: u64) -> Option<&AccountSettings> {
        self.account_settings.get(&id)
    }

    pub fn settings_mut(&mut self, id: u64) -> Option<&mut AccountSettings> {
        self.account_settings.get_mut(&id)
    }

    fn record_account_change(&mut self, id: u64, change: AccountChange) {
        self.pending_changes.push((id, change.clone()));
        self.last_account_change = Some((id, change));
    }

    pub fn open_url(&mut self, url: String) {
        self.last_opened_url = Some(url);
    }

    pub fn copy_text(&mut self, text: String) {
        self.copied_text = Some(text);
        self.copy_count += 1;
    }

    pub fn open_outbox(&mut self) {
        self.outbox_opened = true;
    }

    pub fn open_notifications(&mut self, account_id: u64) {
        self.notifications_account = Some(account_id);
    }

    pub fn open_signature_window(&mut self, account_id: u64, address: String, name: String) {
        self.signature_request = Some(SignatureRequest {
            account_id,
            address,
            name,
        });
    }

    pub fn open_bridge(&mut self) {
        self.bridge_opened = true;
    }

    pub fn outbox_unsent(&self, _account_id: u64) -> usize {
        0
    }

    pub fn local_drafts(&self, _account_id: u64) -> usize {
        0
    }

    pub fn set_account_name(&mut self, id: u64, name: &str) -> bool {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            self.message = Some("Enter a name.".into());
            return false;
        }
        let old = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.name.clone());
        let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) else {
            return false;
        };
        account.name = trimmed.clone();
        if let Some(settings) = self.account_settings.get_mut(&id) {
            settings.name_edit = TextEdit::new(trimmed.clone());
            if settings.sender_name.is_empty() || old.as_deref() == Some(settings.sender_name.as_str()) {
                settings.sender_name = trimmed.clone();
                settings.sender_name_edit = TextEdit::new(trimmed.clone());
            }
        }
        self.message = None;
        self.record_account_change(id, AccountChange::Renamed(trimmed));
        true
    }

    pub fn apply_account_name_edit(&mut self, id: u64) -> bool {
        let name = self
            .account_settings
            .get(&id)
            .map(|settings| settings.name_edit.text.clone())
            .unwrap_or_default();
        self.set_account_name(id, &name)
    }

    pub fn set_account_tone(&mut self, id: u64, tone: usize) -> bool {
        let tone = tone.clamp(1, 12);
        let Some(index) = self.accounts.iter().position(|account| account.id == id) else {
            return false;
        };
        let old_tone = self.accounts[index].tone;
        if old_tone == tone {
            return false;
        }
        let swapped = self
            .accounts
            .iter()
            .find(|account| account.id != id && account.tone == tone)
            .map(|account| account.id);
        if let Some(other_id) = swapped {
            if let Some(other) = self.accounts.iter_mut().find(|account| account.id == other_id) {
                other.tone = old_tone;
            }
            self.pending_changes
                .push((other_id, AccountChange::ToneChosen(old_tone)));
        }
        self.accounts[index].tone = tone;
        self.record_account_change(id, AccountChange::ToneChosen(tone));
        true
    }

    pub fn cycle_account_tone(&mut self, id: u64) -> Option<usize> {
        let current = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.tone)?;
        let next = if current >= 12 { 1 } else { current + 1 };
        self.set_account_tone(id, next);
        Some(next)
    }

    pub fn set_account_icon(&mut self, id: u64, icon: &str) -> bool {
        let icon = icon.trim();
        if !icon.is_empty() && mailbox_app_core::account_icons::path(icon).is_none() {
            return false;
        }
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        let icon = icon.to_string();
        if settings.icon == icon {
            return false;
        }
        settings.icon = icon.clone();
        if !icon.is_empty() {
            settings.avatar = None;
        }
        self.record_account_change(id, AccountChange::IconChosen(icon));
        true
    }

    pub fn cycle_account_icon(&mut self, id: u64) -> Option<String> {
        let current = self
            .account_settings
            .get(&id)
            .map(|settings| settings.icon.clone())?;
        let index = ACCOUNT_ICONS
            .iter()
            .position(|icon| *icon == current)
            .unwrap_or(0);
        let next = ACCOUNT_ICONS[(index + 1) % ACCOUNT_ICONS.len()].to_string();
        self.set_account_icon(id, &next);
        Some(next)
    }

    pub fn set_account_avatar(&mut self, id: u64, avatar: Option<String>) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.avatar = avatar.clone();
        if avatar.is_some() {
            settings.icon.clear();
        }
        self.record_account_change(id, AccountChange::AvatarChosen(avatar));
        true
    }

    pub fn cycle_account_avatar(&mut self, id: u64) -> Option<Option<String>> {
        let current = self
            .account_settings
            .get(&id)
            .and_then(|settings| settings.avatar.clone());
        let next = if self.real {
            match current.as_deref() {
                None => Some("gravatar".to_string()),
                _ => None,
            }
        } else {
            match current.as_deref() {
                None => Some("gravatar".to_string()),
                Some("gravatar") => Some("file".to_string()),
                _ => None,
            }
        };
        self.set_account_avatar(id, next.clone());
        Some(next)
    }

    pub fn clear_account_avatar(&mut self, id: u64) -> bool {
        self.set_account_avatar(id, None)
    }

    pub fn account_avatar_label(&self, id: u64) -> String {
        match self
            .account_settings
            .get(&id)
            .and_then(|settings| settings.avatar.as_deref())
        {
            Some("gravatar") => "Gravatar photo".into(),
            Some("file") => "Photo file".into(),
            Some(other) => other.to_string(),
            None => "Letter".into(),
        }
    }

    pub fn set_sender_name(&mut self, id: u64, name: &str) -> bool {
        let trimmed = name.trim().to_string();
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.sender_name = trimmed.clone();
        settings.sender_name_edit = TextEdit::new(trimmed.clone());
        self.record_account_change(id, AccountChange::SenderNameSaved(trimmed));
        true
    }

    pub fn apply_sender_name_edit(&mut self, id: u64) -> bool {
        let name = self
            .account_settings
            .get(&id)
            .map(|settings| settings.sender_name_edit.text.clone())
            .unwrap_or_default();
        self.set_sender_name(id, &name)
    }

    pub fn aliases(&self, id: u64) -> &[Alias] {
        self.account_settings
            .get(&id)
            .map(|settings| settings.aliases.as_slice())
            .unwrap_or(&[])
    }

    pub fn add_alias(&mut self, id: u64, address: &str, name: &str) -> bool {
        let address = address.trim().to_string();
        if !valid_address(&address) {
            self.message = Some("Enter a valid email address.".into());
            return false;
        }
        let Some(account_address) = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.address.clone())
        else {
            return false;
        };
        if same_address(&account_address, &address)
            || self
                .aliases(id)
                .iter()
                .any(|alias| same_address(&alias.address, &address))
        {
            self.message = Some("That address is already in the list.".into());
            return false;
        }
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.aliases.push(Alias {
            address: address.clone(),
            name: name.trim().to_string(),
        });
        settings.alias_address_edit = TextEdit::new("");
        settings.alias_name_edit = TextEdit::new("");
        self.message = None;
        self.record_account_change(id, AccountChange::AliasAdded(address));
        true
    }

    pub fn add_alias_from_edits(&mut self, id: u64) -> bool {
        let (address, name) = self
            .account_settings
            .get(&id)
            .map(|settings| {
                (
                    settings.alias_address_edit.text.clone(),
                    settings.alias_name_edit.text.clone(),
                )
            })
            .unwrap_or_default();
        self.add_alias(id, &address, &name)
    }

    pub fn remove_alias(&mut self, id: u64, address: &str) -> bool {
        let target = address.trim().to_lowercase();
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        let before = settings.aliases.len();
        settings
            .aliases
            .retain(|alias| alias.address.trim().to_lowercase() != target);
        if settings.aliases.len() == before {
            return false;
        }
        self.record_account_change(id, AccountChange::AliasRemoved(target));
        true
    }

    pub fn signature(&self, id: u64) -> Option<&Signature> {
        self.account_settings
            .get(&id)
            .and_then(|settings| settings.signature.as_ref())
    }

    pub fn set_signature_text(&mut self, id: u64, text: &str) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.signature_draft = text.to_string();
        settings.signature_edit = TextEdit::new(text.to_string());
        let had_signature = if let Some(signature) = settings.signature.as_mut() {
            signature.text = text.to_string();
            true
        } else {
            false
        };
        if !had_signature && !text.trim().is_empty() {
            settings.signature = Some(Signature {
                text: text.to_string(),
                for_replies: true,
                above_quote: true,
            });
        }
        self.record_account_change(id, AccountChange::SignatureChanged);
        true
    }

    pub fn apply_signature_edit(&mut self, id: u64) -> bool {
        let text = self
            .account_settings
            .get(&id)
            .map(|settings| settings.signature_edit.text.clone())
            .unwrap_or_default();
        self.set_signature_text(id, &text)
    }

    pub fn set_signature_enabled(&mut self, id: u64, on: bool) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        if on {
            if settings.signature.is_none() {
                let text = if settings.signature_draft.trim().is_empty() {
                    settings.sender_name.clone()
                } else {
                    settings.signature_draft.clone()
                };
                settings.signature_edit = TextEdit::new(text.clone());
                settings.signature = Some(Signature {
                    text,
                    for_replies: true,
                    above_quote: true,
                });
            }
        } else if let Some(signature) = settings.signature.take() {
            settings.signature_draft = signature.text;
        }
        self.record_account_change(id, AccountChange::SignatureChanged);
        true
    }

    pub fn toggle_signature(&mut self, id: u64) -> bool {
        let on = !self.signature(id).is_some();
        self.set_signature_enabled(id, on)
    }

    pub fn set_signature_switches(
        &mut self,
        id: u64,
        for_replies: bool,
        above_quote: bool,
    ) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        let Some(signature) = settings.signature.as_mut() else {
            return false;
        };
        signature.for_replies = for_replies;
        signature.above_quote = above_quote;
        self.record_account_change(id, AccountChange::SignatureChanged);
        true
    }

    pub fn remove_signature(&mut self, id: u64) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        let had = settings.signature.take().is_some();
        settings.signature_draft.clear();
        settings.signature_edit = TextEdit::new("");
        if had {
            self.record_account_change(id, AccountChange::SignatureChanged);
        }
        had
    }

    pub fn set_unified_inbox(&mut self, id: u64, on: bool) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.unified_inbox = on;
        self.record_account_change(id, AccountChange::UnifiedToggled(on));
        true
    }

    pub fn toggle_unified_inbox(&mut self, id: u64) -> bool {
        let on = self
            .account_settings
            .get(&id)
            .map(|settings| settings.unified_inbox)
            .unwrap_or(true);
        self.set_unified_inbox(id, !on)
    }

    pub fn archive_choice(&self, id: u64) -> Option<&ArchiveChoice> {
        self.account_settings
            .get(&id)
            .map(|settings| &settings.archive)
    }

    pub fn archive_folders(&self, id: u64) -> &[String] {
        self.account_settings
            .get(&id)
            .map(|settings| settings.archive_folders.as_slice())
            .unwrap_or(&[])
    }

    pub fn set_archive_folder(&mut self, id: u64, folder: Option<&str>) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        let cleaned = folder.map(str::trim).filter(|value| !value.is_empty());
        let archive = match cleaned {
            Some(folder) => ArchiveChoice::Folder(folder.to_string()),
            None => ArchiveChoice::Automatic,
        };
        let index = match &archive {
            ArchiveChoice::Automatic => 0,
            ArchiveChoice::Folder(folder) => settings
                .archive_folders
                .iter()
                .position(|known| known == folder)
                .map(|index| index + 1)
                .unwrap_or(settings.archive_folders.len() + 1),
        };
        let label = archive.label();
        settings.archive = archive;
        settings.archive_index = index;
        self.record_account_change(id, AccountChange::ArchiveChosen(label));
        true
    }

    pub fn cycle_archive_folder(&mut self, id: u64) -> Option<String> {
        let settings = self.account_settings.get(&id)?;
        let total = settings.archive_folders.len() + 1;
        let next = (settings.archive_index + 1) % total;
        let chosen = if next == 0 {
            None
        } else {
            Some(settings.archive_folders[next - 1].clone())
        };
        let label = chosen
            .clone()
            .unwrap_or_else(|| "Automatic".into());
        self.set_archive_folder(id, chosen.as_deref());
        Some(label)
    }

    pub fn set_archive_folders(&mut self, id: u64, folders: Vec<String>) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.archive_folders = folders;
        true
    }

    pub fn notification_summary(&self, id: u64) -> String {
        let Some(settings) = self.account_settings.get(&id) else {
            return String::new();
        };
        if !settings.unified_inbox {
            "Off · the account is not in Unified Inbox".into()
        } else {
            format!("{} · set in Notifications", settings.notifications)
        }
    }

    pub fn set_notifications_label(&mut self, id: u64, label: &str) -> bool {
        let Some(settings) = self.account_settings.get_mut(&id) else {
            return false;
        };
        settings.notifications = label.trim().to_string();
        true
    }

    pub fn service_rows(&self, id: u64) -> Vec<ServiceRow> {
        let Some(account) = self.accounts.iter().find(|account| account.id == id) else {
            return Vec::new();
        };
        let settings = self.account_settings.get(&id);
        let paused = account.health.needs_fix();
        let mail_state = if paused {
            ServiceState::Paused
        } else if account.health == Health::Syncing {
            ServiceState::Syncing
        } else {
            ServiceState::On
        };
        let mail_detail = match account.provider {
            Provider::Google => "Gmail over IMAP".to_string(),
            Provider::Microsoft => "Outlook over IMAP".to_string(),
            Provider::Proton => "Proton Mail Bridge".to_string(),
            Provider::Other => "IMAP server".to_string(),
            other => format!("{} over IMAP", other.name()),
        };
        let sending_detail = if paused {
            "paused until you sign in".to_string()
        } else {
            match account.provider {
                Provider::Google => "Through Gmail".to_string(),
                Provider::Microsoft => "Through Microsoft".to_string(),
                Provider::Proton => "Through Proton Mail Bridge".to_string(),
                Provider::Other => "SMTP server".to_string(),
                other => format!("Through {}", other.name()),
            }
        };
        let (calendar_state, calendar_detail) = if account.provider == Provider::Proton {
            (
                ServiceState::Paused,
                "Proton does not share its calendar with mail apps".to_string(),
            )
        } else {
            let count = settings.map(|settings| settings.calendar_count).unwrap_or(0);
            if count == 0 {
                (ServiceState::Paused, "No calendar connected".to_string())
            } else {
                (
                    ServiceState::On,
                    if count == 1 {
                        "1 calendar".to_string()
                    } else {
                        format!("{count} calendars")
                    },
                )
            }
        };
        vec![
            ServiceRow {
                kind: ServiceKind::Mail,
                name: "Mail",
                detail: if paused { "paused until you sign in".into() } else { mail_detail },
                state: mail_state,
            },
            ServiceRow {
                kind: ServiceKind::Sending,
                name: "Sending",
                detail: sending_detail,
                state: mail_state,
            },
            ServiceRow {
                kind: ServiceKind::Calendar,
                name: "Calendar",
                detail: calendar_detail,
                state: calendar_state,
            },
        ]
    }

    pub fn set_calendar_count(&mut self, id: u64, count: usize) {
        if let Some(settings) = self.account_settings.get_mut(&id) {
            settings.calendar_count = count;
        }
    }

    fn next_tone(&self) -> usize {
        (1..=8)
            .find(|tone| self.accounts.iter().all(|a| a.tone != *tone))
            .unwrap_or(1)
    }

    fn push_account(&mut self, name: String, address: String, provider: Provider) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let tone = self.next_tone();
        let account = Account {
            id,
            name,
            address,
            provider,
            tone,
            health: Health::Ok,
            note: "Synced just now.".into(),
        };
        let settings = default_account_settings(&account);
        self.accounts.push(account);
        self.account_settings.insert(id, settings);
        if self.status == ListStatus::Empty {
            self.status = ListStatus::Ready;
        }
        self.selected = Some(id);
        id
    }

    pub fn open_add_account(&mut self, first_run: bool) {
        if self.real {
            service::start_scanner(self);
        }
        self.wizard = Some(if self.real {
            WizardState::new_real(first_run)
        } else {
            WizardState::new(first_run)
        });
        self.message = None;
    }

    pub fn set_scanner_rows(&mut self, rows: Vec<ScannerRow>) {
        self.scanner_rows = rows;
    }

    /// Scan the computer again for accounts of other mail apps.
    pub fn scan_other_apps(&mut self) {
        if self.real {
            service::restart_scanner(self);
        }
    }

    /// True while the background scan of other mail apps runs.
    pub fn is_scanning(&self) -> bool {
        self.runtime.scan_running
    }

    pub(crate) fn install_scan(&mut self, scan: ImportScan) {
        self.scanner_rows = scan.rows;
        self.import_targets = scan.targets;
        let at_import_choose = self
            .wizard
            .as_ref()
            .is_some_and(|wizard| wizard.step == WizardStep::ImportChoose);
        if at_import_choose {
            let fresh = flatten_scanner_rows(&self.scanner_rows);
            if let Some(wizard) = self.wizard.as_mut() {
                wizard.imports = fresh;
                if !wizard.imports.is_empty() {
                    wizard.error = None;
                }
            }
        }
    }

    pub fn wizard_refresh_imports(&mut self) {
        let rows = flatten_scanner_rows(&self.scanner_rows);
        if let Some(wizard) = self.wizard.as_mut() {
            wizard.imports = rows;
        }
    }

    pub fn close_wizard(&mut self) {
        if self.real {
            service::cancel_wizard_tasks(self);
        }
        self.wizard = None;
    }

    pub fn cancel_wizard(&mut self) {
        if self.real {
            service::cancel_wizard_tasks(self);
        }
        let first_run = self
            .wizard
            .as_ref()
            .is_some_and(|w| w.first_run && w.step != WizardStep::Success);
        if !first_run {
            self.wizard = None;
        }
    }

    pub fn wizard(&self) -> Option<&WizardState> {
        self.wizard.as_ref()
    }

    pub fn wizard_mut(&mut self) -> &mut WizardState {
        self.wizard.as_mut().expect("wizard is open")
    }

    pub fn wizard_start(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            if w.step == WizardStep::Welcome {
                w.go(WizardStep::ChooseProvider);
            }
        }
    }

    pub fn wizard_choose_provider(&mut self, provider: Provider) {
        if let Some(w) = self.wizard.as_mut() {
            if w.step == WizardStep::ChooseProvider {
                w.provider = provider;
                w.go(WizardStep::Address);
            }
        }
    }

    pub fn wizard_open_import(&mut self) {
        if self.real {
            service::start_scanner(self);
        }
        let fresh = flatten_scanner_rows(&self.scanner_rows);
        if let Some(w) = self.wizard.as_mut() {
            if w.step == WizardStep::ChooseProvider {
                if !fresh.is_empty() {
                    w.imports = fresh;
                }
                reset_import_checks(&mut w.imports);
                w.go(WizardStep::ImportChoose);
            }
        }
    }

    pub fn wizard_import_scanner_app(&mut self, index: usize) -> bool {
        let Some(scanner) = self.scanner_rows.get(index).cloned() else {
            return false;
        };
        if scanner.imports.is_empty() || scanner.status != ScannerStatus::Found {
            if let Some(w) = self.wizard.as_mut() {
                w.error = Some(match scanner.status {
                    ScannerStatus::Offline => {
                        format!("Mailbox could not read {} because this computer is offline.", scanner.app)
                    }
                    ScannerStatus::Error => {
                        format!("Mailbox could not read the accounts in {}.", scanner.app)
                    }
                    _ => format!("No accounts found in {}.", scanner.app),
                });
            }
            return false;
        }
        let Some(w) = self.wizard.as_mut() else {
            return false;
        };
        if w.step != WizardStep::ImportChoose {
            return false;
        }
        let keys: Vec<String> = scanner
            .imports
            .iter()
            .filter(|row| row.addable)
            .map(|row| row.key.clone())
            .collect();
        if keys.is_empty() {
            w.error = Some(format!("No accounts found in {}.", scanner.app));
            return false;
        }
        let mut selected_addresses: Vec<String> = Vec::new();
        for row in w.imports.iter_mut() {
            row.checked = false;
            if keys.contains(&row.key) && row.addable {
                let address = row.address.trim().to_lowercase();
                if selected_addresses
                    .iter()
                    .any(|other| same_address(other, &address))
                {
                    continue;
                }
                selected_addresses.push(address);
                row.checked = true;
            }
        }
        self.wizard_submit_import();
        self.wizard().is_some_and(|w| w.step == WizardStep::ImportSignIn)
    }

    pub fn wizard_submit_address(&mut self) {
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::Address {
            return;
        }
        let address = w.address.text.trim().to_string();
        if !valid_address(&address) {
            w.error = Some("Enter a valid email address.".into());
            return;
        }
        w.address = TextEdit::new(address.clone());
        if w.provider == Provider::Other {
            w.provider = Provider::from_address(&address);
        }
        w.go(WizardStep::Looking);
    }

    pub fn wizard_advance_looking(&mut self) {
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::Looking {
            return;
        }
        match w.provider {
            Provider::Google | Provider::Microsoft | Provider::Proton => w.go(WizardStep::SignIn),
            _ => {
                w.fill_manual_defaults();
                w.go(WizardStep::ImapSmtp);
            }
        }
        if self.real
            && self
                .wizard
                .as_ref()
                .is_some_and(|w| w.step == WizardStep::SignIn && w.provider == Provider::Proton)
        {
            service::probe_bridge(self);
        }
    }

    pub fn wizard_submit_sign_in(&mut self) {
        if self.real {
            service::wizard_submit_sign_in(self);
            return;
        }
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::SignIn {
            return;
        }
        if w.provider.browser_sign_in() {
            if w.browser.is_error() {
                let message = w.browser_message();
                w.error = Some(message);
                return;
            }
        } else {
            if w.provider == Provider::Proton && w.bridge_certificate.is_some() {
                if w.bridge_declined {
                    w.error = Some(
                        "You did not trust the new Bridge certificate. Mailbox stays paused."
                            .into(),
                    );
                    return;
                }
                if !w.bridge_trusted {
                    let host = w
                        .bridge_certificate
                        .as_ref()
                        .map(|certificate| certificate.host.clone())
                        .unwrap_or_default();
                    w.error = Some(format!(
                        "Trust the new Proton Mail Bridge certificate for {host} before you sign in."
                    ));
                    return;
                }
            }
            if w.sign_in_text.text.trim().is_empty() {
                w.error = Some("Enter your password.".into());
                return;
            }
        }
        let (name, address, provider) = (
            account_name(w.provider, &w.address.text),
            w.address.text.trim().to_string(),
            w.provider,
        );
        let id = self.push_account(name, address, provider);
        if let Some(w) = self.wizard.as_mut() {
            w.added_id = Some(id);
            w.go(WizardStep::Success);
        }
    }

    pub fn wizard_toggle_security(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            let security = w.security.toggled();
            let imap = add_account::port_for_security("imap", security.key()).to_string();
            let smtp = add_account::port_for_security("smtp", security.key()).to_string();
            w.security = security;
            w.imap_security = security;
            w.smtp_security = security;
            w.imap_port = TextEdit::new(imap);
            w.smtp_port = TextEdit::new(smtp);
        }
    }

    pub fn wizard_toggle_imap_security(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            let security = w.imap_security.toggled();
            let port = add_account::port_for_security("imap", security.key()).to_string();
            w.imap_security = security;
            w.imap_port = TextEdit::new(port);
        }
    }

    pub fn wizard_toggle_smtp_security(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            let security = w.smtp_security.toggled();
            let port = add_account::port_for_security("smtp", security.key()).to_string();
            w.smtp_security = security;
            w.smtp_port = TextEdit::new(port);
        }
    }

    pub fn wizard_set_imap_security(&mut self, security: Security) {
        if let Some(w) = self.wizard.as_mut() {
            let port = add_account::port_for_security("imap", security.key()).to_string();
            w.imap_security = security;
            w.security = security;
            w.imap_port = TextEdit::new(port);
        }
    }

    pub fn wizard_set_smtp_security(&mut self, security: Security) {
        if let Some(w) = self.wizard.as_mut() {
            let port = add_account::port_for_security("smtp", security.key()).to_string();
            w.smtp_security = security;
            w.smtp_port = TextEdit::new(port);
        }
    }

    pub fn wizard_submit_manual(&mut self) {
        if self.real {
            service::wizard_submit_manual(self);
            return;
        }
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::ImapSmtp {
            return;
        }
        if w.imap_host.text.trim().is_empty() || w.smtp_host.text.trim().is_empty() {
            w.error = Some("Enter the IMAP and SMTP server names.".into());
            return;
        }
        if parse_port(&w.imap_port.text).is_none() || parse_port(&w.smtp_port.text).is_none() {
            w.error = Some("Enter a valid port number.".into());
            return;
        }
        if w.username.text.trim().is_empty() {
            w.error = Some("Enter the user name.".into());
            return;
        }
        if w.sent_folder.text.trim().is_empty() {
            w.error = Some("Enter the sent-copy folder.".into());
            return;
        }
        let (name, address, provider) = (
            account_name(w.provider, &w.address.text),
            w.address.text.trim().to_string(),
            w.provider,
        );
        let id = self.push_account(name, address, provider);
        if let Some(w) = self.wizard.as_mut() {
            w.added_id = Some(id);
            w.go(WizardStep::Success);
        }
    }

    pub fn wizard_browser_open(&mut self, url: impl Into<String>) {
        if self.real {
            if let Some(w) = self.wizard.as_mut() {
                w.browser = BrowserSignIn::Waiting;
                w.browser_issuer = w.provider;
                w.error = None;
            }
            service::wizard_open_browser(self);
            return;
        }
        if let Some(w) = self.wizard.as_mut() {
            w.browser = BrowserSignIn::Waiting;
            let url = url.into();
            if !url.is_empty() {
                w.browser_url = url;
            } else {
                w.browser_url = w.authorize_url();
            }
            w.browser_issuer = w.provider;
            w.error = None;
        }
    }

    pub fn wizard_browser_set_state(&mut self, state: BrowserSignIn) {
        if let Some(w) = self.wizard.as_mut() {
            w.browser = state;
            if state == BrowserSignIn::Waiting && w.browser_url.is_empty() {
                w.browser_url = w.authorize_url();
                w.browser_issuer = w.provider;
            }
            if state.is_error() || state == BrowserSignIn::Cancelled {
                let message = w.browser_message();
                w.error = Some(message);
            } else {
                w.error = None;
            }
        }
    }

    pub fn wizard_browser_cancel(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::Cancelled);
        if self.real {
            service::cancel_wizard_tasks(self);
        }
    }

    pub fn wizard_browser_retry(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            w.browser = BrowserSignIn::Idle;
            w.error = None;
            w.browser_url.clear();
        }
    }

    pub fn wizard_browser_denied(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::Denied);
    }

    pub fn wizard_browser_refused_admin(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::RefusedAdmin);
    }

    pub fn wizard_browser_partial(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::Partial);
    }

    pub fn wizard_browser_wrong_account(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::WrongAccount);
    }

    pub fn wizard_browser_duplicate(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::Duplicate);
    }

    pub fn wizard_browser_timed_out(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::TimedOut);
    }

    pub fn wizard_browser_offline(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::Offline);
    }

    pub fn wizard_browser_failed(&mut self) {
        self.wizard_browser_set_state(BrowserSignIn::Failed);
    }

    pub fn wizard_browser_complete(&mut self) -> bool {
        if self.real {
            let can_complete = self.wizard.as_ref().is_some_and(|w| {
                w.step == WizardStep::SignIn
                    && !w.browser.is_error()
                    && w.browser != BrowserSignIn::Cancelled
            });
            if !can_complete {
                return false;
            }
            if self.wizard.as_ref().is_some_and(|w| w.browser == BrowserSignIn::Waiting) {
                return true;
            }
            service::wizard_submit_sign_in(self);
            return self
                .wizard
                .as_ref()
                .is_some_and(|w| w.step == WizardStep::Success);
        }
        let can_complete = self.wizard.as_ref().is_some_and(|w| {
            w.step == WizardStep::SignIn
                && !w.browser.is_error()
                && w.browser != BrowserSignIn::Cancelled
        });
        if !can_complete {
            return false;
        }
        self.wizard_submit_sign_in();
        self.wizard().is_some_and(|w| w.step == WizardStep::Success)
    }

    pub fn wizard_set_bridge_certificate(
        &mut self,
        host: impl Into<String>,
        fingerprint: impl Into<String>,
        valid_from: impl Into<String>,
        valid_to: impl Into<String>,
    ) {
        if let Some(w) = self.wizard.as_mut() {
            w.bridge_certificate = Some(BridgeCertificate {
                host: host.into(),
                fingerprint: fingerprint.into(),
                valid_from: valid_from.into(),
                valid_to: valid_to.into(),
            });
            w.bridge_trusted = false;
            w.bridge_declined = false;
            w.error = None;
        }
    }

    pub fn wizard_trust_bridge(&mut self) -> bool {
        let Some(w) = self.wizard.as_mut() else {
            return false;
        };
        let Some(_) = w.bridge_certificate.as_ref() else {
            return false;
        };
        w.bridge_trusted = true;
        w.bridge_declined = false;
        w.error = None;
        true
    }

    pub fn wizard_decline_bridge(&mut self) -> bool {
        let Some(w) = self.wizard.as_mut() else {
            return false;
        };
        if w.bridge_certificate.is_none() {
            return false;
        }
        w.bridge_trusted = false;
        w.bridge_declined = true;
        w.error = Some(
            "You did not trust the new Bridge certificate. Mailbox stays paused until you trust it."
                .into(),
        );
        true
    }

    pub fn wizard_open_bridge(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            w.bridge_opened = true;
        }
    }

    pub fn wizard_open_calendar(&mut self) {
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if !matches!(
            w.step,
            WizardStep::SignIn | WizardStep::ImapSmtp | WizardStep::Success
        ) {
            return;
        }
        let lookup = w.provider.lookup();
        w.calendar_kind = lookup.calendar;
        w.calendar_host = TextEdit::new(match w.provider {
            Provider::Fastmail => "caldav.fastmail.com",
            Provider::ICloud => "caldav.icloud.com",
            Provider::Yahoo => "caldav.calendar.yahoo.com",
            Provider::Proton => "127.0.0.1",
            Provider::Other => "",
            _ => "",
        });
        w.calendar_url = TextEdit::new("");
        w.calendar_password = TextEdit::new("");
        w.calendar_connected = false;
        w.calendar_skipped = false;
        w.calendar_error = None;
        w.go(WizardStep::Calendar);
    }

    pub fn wizard_calendar_set_kind(&mut self, kind: CalendarKind) {
        if let Some(w) = self.wizard.as_mut() {
            w.calendar_kind = kind;
            w.calendar_error = None;
            w.error = None;
        }
    }

    pub fn wizard_calendar_submit(&mut self) -> bool {
        if self.real {
            return service::wizard_calendar_submit(self);
        }
        let mut account_id: Option<u64> = None;
        let mut connected = false;
        if let Some(w) = self.wizard.as_mut() {
            if w.step != WizardStep::Calendar {
                return false;
            }
            w.calendar_error = None;
            match w.calendar_kind {
                CalendarKind::Gmail => {
                    connected = true;
                }
                CalendarKind::CalDav => {
                    let host = w.calendar_host.text.trim().to_string();
                    if host.is_empty() {
                        w.calendar_error = Some("Enter the calendar server name.".into());
                    } else if host.chars().any(char::is_whitespace) || !host.contains('.') {
                        w.calendar_error = Some("Enter a valid calendar server name.".into());
                    } else {
                        w.calendar_host = TextEdit::new(host);
                        connected = true;
                    }
                }
                CalendarKind::OtherHost => {
                    let url = w.calendar_url.text.trim().to_string();
                    if url.is_empty() {
                        w.calendar_error = Some("Enter the calendar address.".into());
                    } else if !valid_calendar_url(&url) {
                        w.calendar_error = Some("Enter a valid calendar address.".into());
                    } else {
                        w.calendar_url = TextEdit::new(url);
                        connected = true;
                    }
                }
                CalendarKind::Connect => {
                    let url = w.calendar_url.text.trim().to_string();
                    if url.is_empty() || !valid_calendar_url(&url) {
                        w.calendar_error = Some("Enter a valid calendar address.".into());
                    } else if w.calendar_password.text.is_empty() {
                        w.calendar_error = Some("Enter the calendar password.".into());
                    } else {
                        connected = true;
                    }
                }
                CalendarKind::PasswordOnly => {
                    if w.calendar_password.text.is_empty() {
                        w.calendar_error = Some("Enter the calendar password.".into());
                    } else {
                        connected = true;
                    }
                }
            }
            if connected {
                w.calendar_connected = true;
                w.calendar_skipped = false;
                account_id = w.added_id;
                w.go(WizardStep::Success);
            } else if let Some(error) = w.calendar_error.clone() {
                w.error = Some(error);
            }
        }
        if connected {
            if let Some(id) = account_id {
                self.set_calendar_count(id, 1);
            }
        }
        connected
    }

    pub fn wizard_calendar_skip(&mut self) {
        if self.real {
            service::cancel_wizard_tasks(self);
        }
        if let Some(w) = self.wizard.as_mut() {
            if w.step != WizardStep::Calendar {
                return;
            }
            w.calendar_skipped = true;
            w.calendar_connected = false;
            w.calendar_error = None;
            w.go(WizardStep::Success);
        }
    }

    pub fn wizard_toggle_import(&mut self, index: usize) {
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::ImportChoose {
            return;
        }
        let Some(row) = w.imports.get(index) else {
            return;
        };
        if !row.addable {
            return;
        }
        let turning_on = !row.checked;
        let address = row.address.clone();
        if turning_on {
            for other in w.imports.iter_mut() {
                if same_address(&other.address, &address) {
                    other.checked = false;
                }
            }
        }
        if let Some(row) = w.imports.get_mut(index) {
            row.checked = turning_on;
        }
        w.error = None;
    }

    pub fn wizard_submit_import(&mut self) {
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::ImportChoose {
            return;
        }
        let queue: Vec<usize> = w
            .imports
            .iter()
            .enumerate()
            .filter(|(_, row)| row.addable && row.checked)
            .map(|(index, _)| index)
            .collect();
        if queue.is_empty() {
            w.error = Some("Choose at least one account to add.".into());
            return;
        }
        w.import_queue = queue;
        w.import_pos = 0;
        w.sign_in_text = TextEdit::new("");
        w.go(WizardStep::ImportSignIn);
    }

    pub fn wizard_submit_import_sign_in(&mut self) {
        if self.real {
            service::wizard_submit_import_sign_in(self);
            return;
        }
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::ImportSignIn {
            return;
        }
        let Some(row) = w.current_import() else {
            return;
        };
        if !row.kind.browser_sign_in() && w.sign_in_text.text.trim().is_empty() {
            let address = row.address.clone();
            w.error = Some(format!("Enter the password for {address}."));
            return;
        }
        let (name, address, provider) = (
            account_name(row.kind, &row.address),
            row.address.trim().to_string(),
            row.kind,
        );
        let id = self.push_account(name, address, provider);
        if let Some(w) = self.wizard.as_mut() {
            w.added_id = Some(id);
            w.import_pos += 1;
            w.sign_in_text = TextEdit::new("");
            w.error = None;
            if w.import_pos >= w.import_queue.len() {
                w.go(WizardStep::Success);
            }
        }
    }

    pub fn wizard_skip_import(&mut self) {
        if self.real {
            service::cancel_import(self);
        }
        let Some(w) = self.wizard.as_mut() else {
            return;
        };
        if w.step != WizardStep::ImportSignIn {
            return;
        }
        w.import_pos += 1;
        w.sign_in_text = TextEdit::new("");
        w.error = None;
        if w.import_pos >= w.import_queue.len() {
            w.go(WizardStep::Success);
        }
    }

    pub fn wizard_connection_failed(&mut self, message: impl Into<String>) {
        if let Some(w) = self.wizard.as_mut() {
            w.fail(message);
        }
    }

    pub fn wizard_back(&mut self) {
        if self.real {
            service::cancel_wizard_tasks(self);
        }
        let mut close = false;
        if let Some(w) = self.wizard.as_mut() {
            if let Some(previous) = w.history.pop() {
                w.step = previous;
                w.error = None;
            } else if !w.first_run {
                close = true;
            }
        }
        if close {
            self.close_wizard();
        }
    }

    pub fn wizard_done(&mut self) {
        let done = self
            .wizard
            .as_ref()
            .is_some_and(|w| w.step == WizardStep::Success);
        if !done {
            return;
        }
        if let Some(id) = self.wizard.as_ref().and_then(|w| w.added_id) {
            self.select_account(id);
        }
        self.wizard = None;
    }

    pub fn set_sync_window(&mut self, window: &str) -> bool {
        let Some(window) = mailbox_app_core::service::SyncWindow::parse(window.trim()) else {
            return false;
        };
        self.sync_window = window.text();
        self.record_account_change(0, AccountChange::SyncWindowChanged(window.text()));
        true
    }

    pub fn reorder_accounts(&mut self, ids: &[u64]) -> bool {
        if ids.len() != self.accounts.len() {
            return false;
        }
        let mut seen = std::collections::BTreeSet::new();
        for id in ids {
            if !self.accounts.iter().any(|account| account.id == *id) || !seen.insert(*id) {
                return false;
            }
        }
        self.explicit_order = ids.to_vec();
        self.pending_changes.push((0, AccountChange::Reordered(ids.to_vec())));
        self.last_account_change = Some((0, AccountChange::Reordered(ids.to_vec())));
        true
    }

    pub fn move_account(&mut self, id: u64, offset: isize) -> bool {
        let order = self.display_order();
        let ids: Vec<u64> = order.iter().map(|index| self.accounts[*index].id).collect();
        let Some(position) = ids.iter().position(|known| *known == id) else {
            return false;
        };
        let target = (position as isize + offset).clamp(0, ids.len().saturating_sub(1) as isize) as usize;
        if target == position {
            return false;
        }
        let mut next = ids;
        let moved = next.remove(position);
        next.insert(target, moved);
        self.reorder_accounts(&next)
    }

    pub fn set_account_avatar_file_from_path(&mut self, id: u64, path: &str) -> bool {
        if !self.real {
            return self.set_account_avatar(id, Some("file".into()));
        }
        let Some(svc) = self.service else {
            return false;
        };
        match svc.block_on(svc.set_account_avatar_file(
            mailbox_core::contract::model::AccountId(id as i64),
            std::path::Path::new(path),
        )) {
            Ok(()) => {
                service::sync_from_service(self);
                if let Some(settings) = self.account_settings.get_mut(&id) {
                    settings.avatar = Some("file".into());
                    settings.icon.clear();
                }
                true
            }
            Err(err) => {
                service::toast_error(self, err.to_string());
                false
            }
        }
    }

    pub fn change_account_password(&mut self, id: u64, password: &str) -> bool {
        if self.real {
            service::change_account_password(self, id, password)
        } else {
            false
        }
    }

    pub fn trust_bridge_certificate(&mut self, id: u64, fingerprint: &str) -> bool {
        if self.real {
            service::trust_bridge_certificate(self, id, fingerprint)
        } else {
            false
        }
    }

    pub fn decline_bridge_certificate(&mut self, id: u64) {
        if self.real {
            service::decline_bridge_certificate(self, id);
        }
    }

    pub fn fix_account(&mut self, id: u64) -> bool {
        if self.real {
            return service::fix_account(self, id);
        }
        let Some(account) = self.accounts.iter_mut().find(|a| a.id == id) else {
            return false;
        };
        account.health = Health::Ok;
        account.note = "Mailbox reconnected this account.".into();
        true
    }

    pub fn request_remove(&mut self, id: u64) -> bool {
        self.request_remove_with_counts(id, 0, 0)
    }

    pub fn request_remove_with_counts(
        &mut self,
        id: u64,
        outbox: usize,
        local_drafts: usize,
    ) -> bool {
        if self.accounts.iter().any(|a| a.id == id) {
            let (outbox, local_drafts) = if self.real {
                if let Some(svc) = self.service {
                    service::removal_counts(svc, id)
                } else {
                    (outbox, local_drafts)
                }
            } else {
                (outbox, local_drafts)
            };
            self.remove_confirm = Some(id);
            self.remove_outbox = outbox;
            self.remove_drafts = local_drafts;
            self.remove_busy = false;
            true
        } else {
            false
        }
    }

    pub fn set_remove_counts(&mut self, id: u64, outbox: usize, local_drafts: usize) {
        if self.remove_confirm == Some(id) {
            self.remove_outbox = outbox;
            self.remove_drafts = local_drafts;
        }
    }

    pub fn remove_details(&self) -> Vec<String> {
        let mut details = Vec::new();
        if self.remove_outbox == 1 {
            details.push("1 unsent message in the Outbox will be deleted.".into());
        } else if self.remove_outbox > 1 {
            details.push(format!(
                "{} unsent messages in the Outbox will be deleted.",
                self.remove_outbox
            ));
        }
        if self.remove_drafts == 1 {
            details.push("One draft that is only on this computer will be deleted.".into());
        } else if self.remove_drafts > 1 {
            details.push(format!(
                "{} drafts that are only on this computer will be deleted.",
                self.remove_drafts
            ));
        }
        details
    }

    pub fn begin_remove(&mut self) -> bool {
        if self.remove_confirm.is_some() {
            self.remove_busy = true;
            true
        } else {
            false
        }
    }

    pub fn busy_removing(&self) -> bool {
        self.remove_busy
    }

    pub fn cancel_remove(&mut self) {
        if self.real && self.remove_busy {
            return;
        }
        self.remove_confirm = None;
        self.remove_outbox = 0;
        self.remove_drafts = 0;
        self.remove_busy = false;
    }

    pub fn confirm_remove(&mut self) -> bool {
        if self.real {
            return service::start_remove(self);
        }
        let Some(id) = self.remove_confirm.take() else {
            return false;
        };
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        if self.accounts.len() == before {
            self.remove_busy = false;
            return false;
        }
        self.account_settings.remove(&id);
        self.ai.access.accounts.remove(&id.to_string());
        for access in self.ai.agent_access.values_mut() {
            access.accounts.remove(&id.to_string());
        }
        self.remove_outbox = 0;
        self.remove_drafts = 0;
        self.remove_busy = false;
        if self.selected == Some(id) {
            self.selected = self.accounts.first().map(|a| a.id);
        }
        if self.accounts.is_empty() {
            self.status = ListStatus::Empty;
        }
        self.message = Some("Mailbox removed the account from this computer.".into());
        true
    }

    // ---- AI backends and agent access ----

    pub fn set_ai_enabled(&mut self, on: bool) {
        self.ai.enabled = on;
        if self.real {
            service::persist_ai_enabled(self, on);
            if on
                && (self.ai.backends.is_empty()
                    || self
                        .ai
                        .backends
                        .iter()
                        .all(|backend| backend.state == BackendState::Unavailable))
            {
                service::start_ai_lookup(self);
            }
        }
    }

    pub fn set_agents_allowed(&mut self, on: bool) {
        self.ai.agents_allowed = on;
        if self.real {
            service::persist_agents_allowed(self, on);
        }
    }

    pub fn toggle_agents_allowed(&mut self) -> bool {
        let on = !self.ai.agents_allowed;
        self.set_agents_allowed(on);
        on
    }

    pub fn begin_ai_lookup(&mut self) {
        self.ai.looking = true;
        self.ai.looked = false;
    }

    pub fn finish_ai_lookup(&mut self, backends: Vec<Backend>) {
        self.ai.backends = backends;
        self.ai.looking = false;
        self.ai.looked = true;
        if !self
            .ai
            .backends
            .iter()
            .any(|backend| backend.id == self.ai.selected_backend)
        {
            self.ai.selected_backend.clear();
        }
        self.validate_ai_command();
    }

    pub fn begin_models_loading(&mut self) {
        self.ai.models_loading = true;
    }

    pub fn finish_models_loading(&mut self, models: Vec<ModelOption>) {
        self.ai.models = models;
        self.ai.models_loading = false;
        if self
            .ai
            .models
            .iter()
            .all(|model| model.id != self.ai.model)
        {
            self.ai.model.clear();
        }
    }

    pub fn select_backend(&mut self, id: &str) {
        if self.ai.backends.iter().any(|b| b.id == id) && self.ai.selected_backend != id {
            self.ai.selected_backend = id.to_string();
            self.ai.model.clear();
            self.ai.models.clear();
            self.ai.models_loading = false;
            if self.real {
                let command = self.ai.commands.get(id).cloned().unwrap_or_default();
                self.ai.command = TextEdit::new(command);
                service::persist_ai_backend(self, id);
                service::persist_ai_model(self, "");
            }
            self.validate_ai_command();
        }
    }

    pub fn select_model(&mut self, id: &str) {
        if self.ai.models.iter().any(|model| model.id == id) {
            self.ai.model = id.to_string();
            if self.real {
                service::persist_ai_model(self, id);
            }
        }
    }

    pub fn selected_model(&self) -> Option<&ModelOption> {
        self.ai
            .models
            .iter()
            .find(|model| model.id == self.ai.model)
    }

    pub fn set_ai_command(&mut self, text: &str) {
        self.ai.command = TextEdit::new(text.to_string());
        self.ai.command_status = CommandStatus::Typing;
    }

    pub fn validate_ai_command(&mut self) -> CommandStatus {
        let text = self.ai.command.text.trim().to_string();
        let backend_name = self
            .ai
            .effective_backend()
            .map(|backend| backend.name.clone())
            .unwrap_or_else(|| "AI tool".into());
        let status = validate_command_text(&text, &backend_name);
        self.ai.command_status = status.clone();
        if self.real {
            if matches!(&status, CommandStatus::Valid | CommandStatus::Empty) {
                let backend = self
                    .ai
                    .effective_backend()
                    .map(|backend| backend.id.clone())
                    .unwrap_or_default();
                service::persist_ai_command(self, &backend, &text);
            }
        }
        status
    }

    pub fn open_backend_install(&mut self, id: &str) -> Option<String> {
        let backend = self.ai.backends.iter().find(|b| b.id == id)?.clone();
        if backend.install.is_empty() {
            return None;
        }
        self.last_opened_url = Some(backend.install.clone());
        Some(backend.install)
    }

    pub fn agent_columns(&self) -> Vec<Column> {
        if self.real {
            return service::agent_columns(self);
        }
        self.accounts
            .iter()
            .map(|account| Column {
                id: account.id.to_string(),
                name: account.name.clone(),
                tone: None,
                calendar: Some(true),
            })
            .collect()
    }

    pub fn agent_preset(&self) -> &'static str {
        agent_access::preset_of(&self.ai.access, &self.agent_columns())
    }

    pub fn agent_cell(&self, row_key: &str, col_key: &str) -> CellState {
        let columns = self.agent_columns();
        agent_access::state(&self.ai.access, row_key, col_key, &columns)
    }

    fn save_active_agent_access(&mut self) {
        if let Some(agent_id) = self.selected_agent {
            let access = self.ai.access.clone();
            self.ai.agent_access.insert(agent_id, access);
        }
    }

    fn persist_agent_access(&mut self, agent_id: u64, access: &Access) {
        if !self.real {
            return;
        }
        if let Err(message) = service::agent_set_access(self, agent_id, access) {
            service::toast_error(self, message);
        }
    }

    pub fn toggle_agent(&mut self, row_key: &str, col_key: &str) {
        let columns = self.agent_columns();
        if let Some(plan) = agent_access::activate(&self.ai.access, &columns, row_key, col_key) {
            self.ai.access = plan.access;
            self.ai.note = note_text(&plan.note);
            if let Some(agent_id) = self.selected_agent {
                let access = self.ai.access.clone();
                self.ai.agent_access.insert(agent_id, access.clone());
                self.last_agent_change = Some((agent_id, AgentChange::AccessEdited(agent_id)));
                self.persist_agent_access(agent_id, &access);
            }
        }
    }

    pub fn choose_agent_preset(&mut self, value: &str) {
        let columns = self.agent_columns();
        if let Some(plan) = agent_access::choose_preset(&self.ai.access, &columns, value) {
            self.ai.access = plan.access;
            self.ai.note = note_text(&plan.note);
            if let Some(agent_id) = self.selected_agent {
                let access = self.ai.access.clone();
                self.ai.agent_access.insert(agent_id, access.clone());
                self.last_agent_change = Some((agent_id, AgentChange::AccessEdited(agent_id)));
                self.persist_agent_access(agent_id, &access);
            }
        }
    }

    pub fn agent_access_for(&self, agent_id: u64) -> Access {
        self.ai
            .agent_access
            .get(&agent_id)
            .cloned()
            .unwrap_or_else(|| self.ai.access.clone())
    }

    pub fn agent_cell_for(&self, agent_id: u64, row_key: &str, col_key: &str) -> CellState {
        let columns = self.agent_columns();
        let access = self.agent_access_for(agent_id);
        agent_access::state(&access, row_key, col_key, &columns)
    }

    pub fn set_agent_access(&mut self, agent_id: u64, access: Access) {
        if self.ai.agents.iter().any(|agent| agent.id == agent_id) {
            self.ai.agent_access.insert(agent_id, access.clone());
            if self.selected_agent == Some(agent_id) {
                self.ai.access = access.clone();
            }
            self.last_agent_change = Some((agent_id, AgentChange::AccessEdited(agent_id)));
            self.persist_agent_access(agent_id, &access);
        }
    }

    pub fn toggle_agent_cell(&mut self, agent_id: u64, row_key: &str, col_key: &str) {
        if self.selected_agent != Some(agent_id) {
            if !self.open_agent(agent_id) {
                return;
            }
        }
        self.toggle_agent(row_key, col_key);
    }

    pub fn open_agent(&mut self, id: u64) -> bool {
        if !self.ai.agents.iter().any(|agent| agent.id == id) {
            return false;
        }
        self.save_active_agent_access();
        self.selected_agent = Some(id);
        let loaded = self.ai.agent_access.get(&id).cloned();
        let access = loaded.unwrap_or_else(|| read_only_access(&self.agent_columns()));
        self.ai.access = access;
        self.agents_view = AgentsView::Agent;
        self.agent_remove_confirm = None;
        self.ai.note = None;
        true
    }

    pub fn close_agent(&mut self) {
        self.save_active_agent_access();
        self.agents_view = AgentsView::Overview;
        self.agent_remove_confirm = None;
    }

    pub fn open_agent_connect(&mut self) {
        self.save_active_agent_access();
        self.agent_connect_kind = "claude".into();
        self.agent_connect_name = TextEdit::new("");
        self.agent_connect_access = read_only_access(&self.agent_columns());
        self.agent_connect_making = false;
        self.agents_view = AgentsView::Connect;
    }

    pub fn close_agent_connect(&mut self) {
        self.agent_connect_making = false;
        self.agents_view = AgentsView::Overview;
    }

    pub fn set_agent_connect_kind(&mut self, kind: &str) -> bool {
        if AGENT_KINDS.iter().any(|(value, _)| *value == kind) {
            self.agent_connect_kind = kind.to_string();
            true
        } else {
            false
        }
    }

    pub fn agent_connect_display_name(&self) -> String {
        if self.agent_connect_kind == "other" {
            return self.agent_connect_name.text.trim().to_string();
        }
        AGENT_KINDS
            .iter()
            .find(|(value, _)| *value == self.agent_connect_kind)
            .map(|(_, label)| (*label).to_string())
            .unwrap_or_default()
    }

    pub fn agent_connect_cell(&self, row_key: &str, col_key: &str) -> CellState {
        let columns = self.agent_columns();
        agent_access::state(&self.agent_connect_access, row_key, col_key, &columns)
    }

    pub fn toggle_agent_connect_cell(&mut self, row_key: &str, col_key: &str) {
        let columns = self.agent_columns();
        if let Some(plan) =
            agent_access::activate(&self.agent_connect_access, &columns, row_key, col_key)
        {
            self.agent_connect_access = plan.access;
        }
    }

    pub fn choose_agent_connect_preset(&mut self, value: &str) {
        let columns = self.agent_columns();
        if let Some(plan) =
            agent_access::choose_preset(&self.agent_connect_access, &columns, value)
        {
            self.agent_connect_access = plan.access;
        }
    }

    fn next_agent_key(&mut self, agent_id: u64) -> String {
        let serial = self.next_key_serial;
        self.next_key_serial += 1;
        format!("mbx_{agent_id}_{serial}")
    }

    pub fn submit_agent_connect(&mut self) -> Option<u64> {
        let name = self.agent_connect_display_name();
        if name.trim().is_empty() {
            return None;
        }
        let kind = self.agent_connect_kind.clone();
        let access = self.agent_connect_access.clone();
        if self.real {
            let (id, key) = match service::agent_add(self, &name, &kind, &access) {
                Ok(added) => added,
                Err(message) => {
                    service::toast_error(self, message);
                    return None;
                }
            };
            self.ai.agents.push(AgentConnection {
                id,
                name: name.clone(),
                kind: kind.clone(),
                connected: false,
                used: 0,
            });
            self.ai.agent_access.insert(id, access);
            self.agent_details.insert(
                id,
                AgentDetail {
                    key_made: "just now".into(),
                    new_key: Some(key.clone()),
                    activity: Vec::new(),
                    all_activity: false,
                    remove_confirm: false,
                },
            );
            self.pending_command = Some(AgentCommandInfo {
                agent_id: id,
                name,
                kind,
                key,
                one_command: false,
            });
            self.selected_agent = Some(id);
            self.agents_view = AgentsView::Command;
            self.agent_connect_making = false;
            self.last_agent_change = Some((id, AgentChange::Created(id)));
            return Some(id);
        }
        let id = self.next_agent_id;
        self.next_agent_id += 1;
        let key = self.next_agent_key(id);
        self.ai.agents.push(AgentConnection {
            id,
            name: name.clone(),
            kind: kind.clone(),
            connected: false,
            used: 0,
        });
        self.ai.agent_access.insert(id, access);
        self.agent_details.insert(
            id,
            AgentDetail {
                key_made: "today".into(),
                new_key: Some(key.clone()),
                activity: Vec::new(),
                all_activity: false,
                remove_confirm: false,
            },
        );
        self.pending_command = Some(AgentCommandInfo {
            agent_id: id,
            name,
            kind,
            key,
            one_command: false,
        });
        self.selected_agent = Some(id);
        self.agents_view = AgentsView::Command;
        self.agent_connect_making = false;
        self.last_agent_change = Some((id, AgentChange::Created(id)));
        Some(id)
    }

    pub fn generate_agent_key(&mut self, id: u64) -> Option<String> {
        let agent = self.ai.agents.iter().find(|agent| agent.id == id)?.clone();
        let key = if self.real {
            match service::agent_new_key(self, id) {
                Ok(key) => key,
                Err(message) => {
                    service::toast_error(self, message);
                    return None;
                }
            }
        } else {
            self.next_agent_key(id)
        };
        let detail = self.agent_details.entry(id).or_insert_with(|| AgentDetail {
            key_made: "today".into(),
            new_key: None,
            activity: Vec::new(),
            all_activity: false,
            remove_confirm: false,
        });
        detail.new_key = Some(key.clone());
        detail.key_made = "today".into();
        let kind = if self.real && !agent.kind.is_empty() {
            agent.kind.clone()
        } else {
            agent_kind_for_name(&agent.name)
        };
        self.pending_command = Some(AgentCommandInfo {
            agent_id: id,
            name: agent.name,
            kind,
            key: key.clone(),
            one_command: false,
        });
        self.selected_agent = Some(id);
        self.agents_view = AgentsView::Command;
        self.last_agent_change = Some((id, AgentChange::NewKey(id)));
        Some(key)
    }

    pub fn agent_command(&self) -> Option<&AgentCommandInfo> {
        self.pending_command.as_ref()
    }

    pub fn toggle_agent_command_one(&mut self) -> bool {
        let Some(command) = self.pending_command.as_mut() else {
            return false;
        };
        command.one_command = !command.one_command;
        command.one_command
    }

    pub fn close_agent_command(&mut self) {
        self.pending_command = None;
        self.agents_view = AgentsView::Overview;
        self.selected_agent = None;
    }

    pub fn agent_is_connected(&self, id: u64) -> bool {
        self.ai
            .agents
            .iter()
            .find(|agent| agent.id == id)
            .is_some_and(|agent| agent.connected)
    }

    pub fn mark_agent_connected(&mut self, id: u64, connected: bool) -> bool {
        let Some(agent) = self.ai.agents.iter_mut().find(|agent| agent.id == id) else {
            return false;
        };
        agent.connected = connected;
        if connected {
            agent.used = agent.used.max(1);
        }
        self.last_agent_change = Some((id, AgentChange::Connected(id)));
        true
    }

    pub fn agent_command_waiting(&self) -> bool {
        let Some(command) = &self.pending_command else {
            return false;
        };
        !self.agent_is_connected(command.agent_id)
    }

    pub fn agent_activity(&self, id: u64) -> &[AgentActivity] {
        self.agent_details
            .get(&id)
            .map(|detail| detail.activity.as_slice())
            .unwrap_or(&[])
    }

    pub fn show_all_agent_activity(&mut self, id: u64) -> bool {
        let Some(detail) = self.agent_details.get_mut(&id) else {
            return false;
        };
        detail.all_activity = true;
        true
    }

    pub fn undo_agent_activity(&mut self, agent_id: u64, activity_id: u64) -> bool {
        if self.real {
            self.message = Some("Undo for agent actions is not available in this build yet.".into());
            return false;
        }
        let undone = {
            let Some(detail) = self.agent_details.get_mut(&agent_id) else {
                return false;
            };
            let Some(activity) = detail.activity.iter_mut().find(|row| row.id == activity_id)
            else {
                return false;
            };
            if !activity.undoable || activity.undone {
                return false;
            }
            activity.undone = true;
            true
        };
        if undone {
            self.last_agent_change = Some((agent_id, AgentChange::Undone(activity_id)));
            self.message = Some("Mailbox undid the agent action.".into());
        }
        undone
    }

    pub fn open_agent_activity(&mut self, agent_id: u64, activity_id: u64) -> Option<String> {
        let detail = self.agent_details.get(&agent_id)?;
        let activity = detail.activity.iter().find(|row| row.id == activity_id)?;
        let target = activity.open.clone()?;
        self.last_activity_opened = Some(target.clone());
        self.last_agent_change = Some((agent_id, AgentChange::Opened(target.clone())));
        Some(target)
    }

    pub fn open_activity_target(&mut self, target: &str) {
        self.last_activity_opened = Some(target.to_string());
    }

    pub fn request_remove_agent(&mut self, id: u64) -> bool {
        if !self.ai.agents.iter().any(|agent| agent.id == id) {
            return false;
        }
        self.agent_remove_confirm = Some(id);
        if let Some(detail) = self.agent_details.get_mut(&id) {
            detail.remove_confirm = true;
        }
        true
    }

    pub fn cancel_remove_agent(&mut self) {
        if let Some(id) = self.agent_remove_confirm.take() {
            if let Some(detail) = self.agent_details.get_mut(&id) {
                detail.remove_confirm = false;
            }
        }
    }

    pub fn confirm_remove_agent(&mut self) -> bool {
        let Some(id) = self.agent_remove_confirm.take() else {
            return false;
        };
        if self.real {
            if let Err(message) = service::agent_remove(self, id) {
                service::toast_error(self, message);
                return false;
            }
        }
        let Some(index) = self.ai.agents.iter().position(|agent| agent.id == id) else {
            return false;
        };
        let agent = self.ai.agents.remove(index);
        self.agent_details.remove(&id);
        self.ai.agent_access.remove(&id);
        if self
            .pending_command
            .as_ref()
            .is_some_and(|command| command.agent_id == id)
        {
            self.pending_command = None;
        }
        if self.selected_agent == Some(id) {
            self.selected_agent = None;
        }
        self.agents_view = AgentsView::Overview;
        self.last_agent_change = Some((id, AgentChange::Removed(id)));
        self.message = Some(format!("Mailbox removed {}.", agent.name));
        true
    }
}

fn valid_calendar_url(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = without_scheme
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or("");
    host.contains('.') && !host.starts_with('.') && !host.ends_with('.')
}

pub fn validate_command_text(text: &str, backend_name: &str) -> CommandStatus {
    if text.is_empty() {
        return CommandStatus::Empty;
    }
    let double_quotes = text.chars().filter(|ch| *ch == '"').count();
    let single_quotes = text.chars().filter(|ch| *ch == '\'').count();
    if double_quotes % 2 != 0 || single_quotes % 2 != 0 {
        return CommandStatus::Invalid(
            "Mailbox could not read this command. Check its quotes.".into(),
        );
    }
    let program = text
        .split_whitespace()
        .find(|token| !token.contains('='))
        .unwrap_or("");
    if program.is_empty() {
        return CommandStatus::Invalid("There is no program in this command.".into());
    }
    let known = ["claude", "codex", "opencode", "agy", "antigravity", "mailbox", "npx", "node", "python3"];
    let is_path = program.contains('/') || program.starts_with('~');
    if is_path || known.contains(&program) {
        CommandStatus::Valid
    } else {
        CommandStatus::Invalid(format!(
            "This command does not answer as {backend_name}. Correct it, or clear the field."
        ))
    }
}

fn agent_kind_for_name(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.contains("claude") {
        "claude".into()
    } else if lower.contains("codex") {
        "codex".into()
    } else if lower.contains("opencode") {
        "opencode".into()
    } else if lower.contains("antigravity") || lower.contains("agy") {
        "agy".into()
    } else {
        "other".into()
    }
}

pub fn valid_address(value: &str) -> bool {
    let value = value.trim();
    if value.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

fn parse_port(value: &str) -> Option<u16> {
    value.trim().parse::<u16>().ok().filter(|port| *port > 0)
}

pub fn account_name(provider: Provider, address: &str) -> String {
    if provider != Provider::Other {
        return provider.name().to_string();
    }
    let local = address.split('@').next().unwrap_or("Account");
    let words: Vec<String> = local
        .split(['.', '_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        "Account".into()
    } else {
        words.join(" ")
    }
}

pub fn row_label(key: &str) -> &'static str {
    match key {
        "mail" => "Mail",
        "cal" => "Calendar",
        "app" => "Mailbox",
        "read" => "Search and read",
        "flags" => "Mark read and star",
        "move" => "Archive and move",
        "trash" => "Delete",
        "draft" => "Write drafts",
        "signatures" => "Change signatures",
        "send" => "Send",
        "see" => "See events and free times",
        "add" => "Add events",
        "change" => "Change events",
        "delete" => "Delete events",
        "answer" => "Answer invitations",
        "invite" => "Invite people",
        "appearance" => "Appearance and themes",
        "compose" => "Compose, mail list and snippets",
        "privacy" => "Privacy and notifications",
        _ => "Action",
    }
}

pub fn preset_label(value: &str) -> &'static str {
    match value {
        "read" => "Read only",
        "organize" => "Read and organize",
        "all" => "Everything",
        _ => "Custom",
    }
}

fn note_text(note: &Note) -> Option<String> {
    let text = match note {
        Note::None => return None,
        Note::ActionsForRow { on, count, row } => format!(
            "{count} actions are now {} for {}.",
            if *on { "on" } else { "off" },
            row_label(row)
        ),
        Note::ActionsForColumn { on, count, column } => format!(
            "{count} actions are now {} for {column}.",
            if *on { "on" } else { "off" }
        ),
        Note::ActionForMoreAccounts { on, count, row } => format!(
            "{} is now {} for {count} more accounts.",
            row_label(row),
            if *on { "on" } else { "off" }
        ),
        Note::RowForEveryAccount { on, row } => format!(
            "{} is now {} for every account.",
            row_label(row),
            if *on { "on" } else { "off" }
        ),
        Note::ActionsOffForColumn { count, column } => {
            format!("{count} actions are now off for {column}.")
        }
        Note::PresetSet { preset, count } => {
            format!("{} is set for {count} accounts.", preset_label(preset))
        }
    };
    Some(text)
}
