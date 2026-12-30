//! Real service and settings wiring for the Accounts, onboarding and AI/Agents screens.
//!
//! `AccountsState` keeps its state-only behaviour for the demo. When `load_real` is called with
//! the profile's `Service`, this module maps the real Accounts, their settings, AI settings and
//! the agent store into the screen state, and sends each user action to the real service APIs.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use mailbox_app_core::add_account::{self as core_add, BridgeCertificateInfo};
use mailbox_app_core::agent_access::{Access, Column};
use mailbox_app_core::compose::rich::Rich;
use mailbox_app_core::compose::sender;
use mailbox_app_core::service::{Service, SignInError, SyncWindow};
use mailbox_app_core::migrate_accounts::{SCAN_TIMEOUT, ScanOutcome, scan_other_apps};
use mailbox_app_core::settings::agent::{
    AI_BACKENDS, AgentStore, AiSettings, StoredActivity, agent_store_path, now_agent_ms,
};
use mailbox_app_core::settings::{NotificationSettings, SettingsStore};
use mailbox_core::contract::model::{
    Account as CoreAccount, AccountId, CredentialRef, Issuer, ProfileId,
};
use mailbox_core::contract::Blocked;
use mailbox_migrate::AccountKind;
use mailbox_sync::AccountState;
use rune::TextEdit;
use tokio::sync::oneshot;

use super::state::*;
use super::import::{self, ImportTarget};

/// A background task that the poll must pick up.
#[derive(Default)]
pub struct Runtime {
    signin_running: bool,
    signin_generation: u64,
    signin_result: Arc<Mutex<Option<(u64, WizardSignInResult)>>>,
    signin_browser_url: Arc<Mutex<Option<(u64, String)>>>,

    probe_running: bool,
    probe_generation: u64,
    probe_result: Arc<Mutex<Option<(u64, Result<BridgeCertificateInfo, String>)>>>,

    ai_running: bool,
    ai_result: Arc<Mutex<Option<Vec<Backend>>>>,
    calendar_running: bool,
    calendar_generation: u64,
    calendar_result: Arc<Mutex<Option<(u64, Result<bool, String>)>>>,
    calendar_browser_url: Arc<Mutex<Option<(u64, String)>>>,
    calendar_cancel: Option<oneshot::Sender<()>>,

    remove_id: Option<u64>,
    remove_result: Arc<Mutex<Option<(u64, Result<(), String>)>>>,

    fix_running: bool,
    fix_generation: u64,
    fix_target: Option<u64>,
    fix_result: Arc<Mutex<Option<(u64, Result<(u64, String), String>)>>>,
    fix_browser_url: Arc<Mutex<Option<(u64, String)>>>,

    scan_started: bool,
    pub(crate) scan_running: bool,
    scan_generation: u64,
    scan_result: Arc<Mutex<Option<(u64, ScanOutcome)>>>,

    import_running: bool,
    import_generation: u64,
    import_result: Arc<Mutex<Option<(u64, ImportSignInResult)>>>,
    import_browser_url: Arc<Mutex<Option<(u64, String)>>>,
}

enum WizardSignInResult {
    Added { id: u64, name: String },
    BrowserError { state: BrowserSignIn, message: String },
    Error(String),
}

enum ImportSignInResult {
    Added { id: u64, name: String, key: String },
    BrowserError { state: BrowserSignIn, message: String },
    Error(String),
}

fn provider_of(account: &CoreAccount) -> Provider {
    match account.profile {
        ProfileId::Google => Provider::Google,
        ProfileId::Microsoft => Provider::Microsoft,
        ProfileId::Icloud => Provider::ICloud,
        ProfileId::Yahoo => Provider::Yahoo,
        ProfileId::Fastmail => Provider::Fastmail,
        ProfileId::Proton => Provider::Proton,
        ProfileId::Generic => match Provider::from_address(&account.address) {
            Provider::Other => Provider::Other,
            known => known,
        },
    }
}

fn profile_of(provider: Provider) -> ProfileId {
    match provider {
        Provider::Google => ProfileId::Google,
        Provider::Microsoft => ProfileId::Microsoft,
        Provider::ICloud => ProfileId::Icloud,
        Provider::Yahoo => ProfileId::Yahoo,
        Provider::Fastmail => ProfileId::Fastmail,
        Provider::Proton => ProfileId::Proton,
        Provider::Other => ProfileId::Generic,
    }
}

/// The account health shown for an engine state and blocked services.
pub fn health_for(state: Option<&AccountState>, blocked: &[Blocked]) -> (Health, String) {
    if blocked.contains(&Blocked::TrustChanged) {
        return (
            Health::FixNeeded,
            "Mailbox needs you to trust the new Bridge certificate.".into(),
        );
    }
    if blocked.contains(&Blocked::AdminConsent) {
        return (
            Health::FixNeeded,
            "Mailbox needs your approval to sync this account.".into(),
        );
    }
    match state {
        None | Some(AccountState::Syncing) => (Health::Syncing, "Syncing".into()),
        Some(AccountState::Idle) => (Health::Ok, "Synced just now.".into()),
        Some(AccountState::Offline(_)) => (
            Health::Syncing,
            "Offline. Changes sync when you reconnect.".into(),
        ),
        Some(AccountState::SignInNeeded) => (
            Health::FixNeeded,
            "Mailbox needs you to sign in again.".into(),
        ),
        Some(AccountState::Failed(_)) => (Health::Error, "Sync stopped.".into()),
        Some(AccountState::Blocked { reason, .. }) => {
            let note = match reason {
                Blocked::AdminConsent => {
                    "Mailbox needs your approval to sync this account.".into()
                }
                Blocked::SmtpAuthOff => "Mailbox paused sending for this account.".into(),
                Blocked::TrustChanged => {
                    "Mailbox needs you to trust the new Bridge certificate.".into()
                }
            };
            (Health::FixNeeded, note)
        }
    }
}

fn notification_label(store: Option<&SettingsStore>, account: &CoreAccount) -> String {
    let Some(store) = store else {
        return "All mail".into();
    };
    let settings = NotificationSettings::new(store.clone());
    let scope = settings.account_scope(account.id.0, &account.address);
    match scope {
        mailbox_app_core::settings::AccountNotifyScope::Same => {
            let default = settings.scope();
            let label = match default {
                mailbox_app_core::settings::NotifyScope::All => "All mail",
                mailbox_app_core::settings::NotifyScope::People => "People",
                mailbox_app_core::settings::NotifyScope::Nothing => "Off",
            };
            format!("Default · {label}")
        }
        mailbox_app_core::settings::AccountNotifyScope::All => "All mail".into(),
        mailbox_app_core::settings::AccountNotifyScope::People => "People".into(),
        mailbox_app_core::settings::AccountNotifyScope::Nothing => "Off".into(),
    }
}

fn account_settings_from_core(
    service: &'static Service,
    account: &CoreAccount,
    store: Option<&SettingsStore>,
    avatar_dir: &Path,
) -> AccountSettings {
    let icon = mailbox_app_core::account_icons::mark(account).0;
    let (active_avatar, _saved_avatar) =
        mailbox_app_core::account_avatar::urls(account, Some(avatar_dir));
    let avatar = (!active_avatar.is_empty()).then(|| "file".to_string());
    let stored_sender_name = sender::sender_name(account);
    let sender_name = stored_sender_name
        .clone()
        .unwrap_or_else(|| account.name.clone());
    let aliases: Vec<Alias> = account
        .identities
        .iter()
        .map(|identity| Alias {
            address: identity.address.email.clone(),
            name: identity.address.name.clone().unwrap_or_default(),
        })
        .collect();

    let stored = sender::stored_signature(account, &account.address);
    let signature = stored.map(|stored| {
        let text = sender::sending(stored)
            .map(|sending| sending.text)
            .unwrap_or_default();
        let for_replies = stored
            .get("forReplies")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let above_quote = stored
            .get("aboveQuote")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        Signature {
            text: text.clone(),
            for_replies,
            above_quote,
        }
    });
    let signature_draft = signature
        .as_ref()
        .map(|signature| signature.text.clone())
        .unwrap_or_default();

    let mut archive_choice = ArchiveChoice::Automatic;
    let mut archive_folders = Vec::new();
    let mut archive_folder_ids = BTreeMap::new();
    if let Ok(facts) = service.block_on(service.archive_folders(account.id)) {
        if let Some(folders) = facts["folders"].as_array() {
            for folder in folders {
                let (Some(id), Some(name)) = (folder["id"].as_str(), folder["name"].as_str())
                else {
                    continue;
                };
                archive_folders.push(name.to_string());
                archive_folder_ids.insert(name.to_string(), id.to_string());
            }
        }
        if let Some(name) = facts["chosen"]["name"].as_str() {
            archive_choice = ArchiveChoice::Folder(name.to_string());
        }
    }
    let archive_index = match &archive_choice {
        ArchiveChoice::Automatic => 0,
        ArchiveChoice::Folder(name) => archive_folders
            .iter()
            .position(|known| known == name)
            .map(|index| index + 1)
            .unwrap_or(0),
    };

    let notifications = notification_label(store, account);
    let calendar_count = usize::from(account.calendar.is_some());

    AccountSettings {
        icon,
        avatar,
        signature_draft: signature_draft.clone(),
        sender_name: sender_name.clone(),
        aliases,
        signature,
        unified_inbox: mailbox_app_core::mailbox::in_unified(account),
        archive: archive_choice,
        archive_folders,
        archive_folder_ids,
        notifications,
        calendar_count,
        name_edit: TextEdit::new(account.name.clone()),
        sender_name_edit: TextEdit::new(sender_name),
        signature_edit: TextEdit::new(signature_draft),
        alias_address_edit: TextEdit::new(""),
        alias_name_edit: TextEdit::new(""),
        archive_index,
    }
}

fn merge_edits(settings: &mut AccountSettings, old: &AccountSettings) {
    settings.name_edit = old.name_edit.clone();
    settings.sender_name_edit = old.sender_name_edit.clone();
    settings.signature_edit = old.signature_edit.clone();
    settings.signature_draft = old.signature_draft.clone();
    settings.alias_address_edit = old.alias_address_edit.clone();
    settings.alias_name_edit = old.alias_name_edit.clone();
}

/// Replace the accounts and their settings with the Service's current accounts.
pub fn sync_from_service(state: &mut AccountsState) {
    let Some(service) = state.service else {
        return;
    };
    let core_accounts = service.accounts();
    let states = service.engine.states();
    let avatar_dir = service.avatar_dir();
    let mut accounts = Vec::with_capacity(core_accounts.len());
    let mut settings_map = BTreeMap::new();
    for core in &core_accounts {
        let id = core.id.0 as u64;
        let blocked = service.engine.blocked(core.id);
        let reasons: Vec<Blocked> = blocked.values().map(|(reason, _)| *reason).collect();
        let (health, note) = health_for(states.get(&core.id), &reasons);
        accounts.push(Account {
            id,
            name: core.name.clone(),
            address: core.address.clone(),
            provider: provider_of(core),
            tone: core.tone as usize,
            health,
            note,
        });
        let mut settings =
            account_settings_from_core(service, core, state.settings.as_ref(), &avatar_dir);
        if let Some(old) = state.account_settings.get(&id) {
            merge_edits(&mut settings, old);
        }
        settings_map.insert(id, settings);
    }
    state.explicit_order = core_accounts.iter().map(|a| a.id.0 as u64).collect();
    state.sync_window = core_accounts
        .first()
        .map(|account| SyncWindow::of(account).text())
        .unwrap_or_else(|| "14".to_string());
    state.accounts = accounts;
    state.account_settings = settings_map;
    state.status = if state.accounts.is_empty() {
        ListStatus::Empty
    } else {
        ListStatus::Ready
    };
    let ids: Vec<u64> = state.accounts.iter().map(|a| a.id).collect();
    if let Some(selected) = state.selected {
        if !ids.contains(&selected) {
            state.selected = state.accounts.first().map(|a| a.id);
        }
    } else {
        state.selected = state.accounts.first().map(|a| a.id);
    }
    if let Some(id) = state.remove_confirm {
        if !ids.contains(&id) {
            state.remove_confirm = None;
            state.remove_busy = false;
            state.remove_outbox = 0;
            state.remove_drafts = 0;
        }
    }
}

fn browser_state_from_sign_in(state: &str) -> BrowserSignIn {
    match state {
        "cancelled" | "replaced" => BrowserSignIn::Cancelled,
        "denied" => BrowserSignIn::Denied,
        "refusedAdmin" => BrowserSignIn::RefusedAdmin,
        "partial" => BrowserSignIn::Partial,
        "wrongAccount" => BrowserSignIn::WrongAccount,
        "duplicate" => BrowserSignIn::Duplicate,
        "timedOut" => BrowserSignIn::TimedOut,
        "offline" => BrowserSignIn::Offline,
        _ => BrowserSignIn::Failed,
    }
}

fn sign_in_error_text(err: &SignInError, issuer: Issuer) -> String {
    err.text_for(issuer)
}

/// Starts the scan of other mail apps once for this loaded state.
pub(crate) fn start_scanner(state: &mut AccountsState) {
    if state.runtime.scan_started {
        return;
    }
    restart_scanner(state);
}

/// Starts a new scan of other mail apps on a thread, replacing any running result.
pub(crate) fn restart_scanner(state: &mut AccountsState) {
    let Some(service) = state.service else {
        return;
    };
    if service.is_demo() {
        return;
    }
    let generation = state.runtime.scan_generation + 1;
    state.runtime.scan_generation = generation;
    state.runtime.scan_started = true;
    state.runtime.scan_running = true;
    if let Ok(mut slot) = state.runtime.scan_result.lock() {
        *slot = None;
    }
    let slot = Arc::clone(&state.runtime.scan_result);
    std::thread::spawn(move || {
        let outcome = scan_other_apps(SCAN_TIMEOUT);
        if let Ok(mut guard) = slot.lock() {
            *guard = Some((generation, outcome));
        }
    });
}

fn poll_scanner(state: &mut AccountsState) {
    let taken = state
        .runtime
        .scan_result
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
    let Some((generation, outcome)) = taken else {
        return;
    };
    if generation != state.runtime.scan_generation {
        return;
    }
    state.runtime.scan_running = false;
    if outcome.timed_out {
        log::warn!("the scan for other mail apps took longer than {SCAN_TIMEOUT:?}");
        return;
    }
    let existing = state
        .service
        .map(|service| import::existing_addresses(&service.accounts()))
        .unwrap_or_default();
    let scan = import::map_scan(&outcome.apps, &existing);
    state.install_scan(scan);
}

/// Load the AI settings, backend catalogue and agents for the open profile.
fn load_ai_real(state: &mut AccountsState) {
    let store = state.settings.clone();
    let enabled = store
        .as_ref()
        .map(|store| AiSettings::new(store.clone()).enabled())
        .unwrap_or(false);
    let (selected_backend, model, commands) = match store.as_ref() {
        Some(store) => {
            let ai = AiSettings::new(store.clone());
            (ai.backend(), ai.model(), ai.commands())
        }
        None => (String::new(), String::new(), BTreeMap::new()),
    };
    let backends: Vec<Backend> = AI_BACKENDS
        .iter()
        .map(|backend| Backend {
            id: backend.id.to_string(),
            name: backend.name.to_string(),
            state: BackendState::Unavailable,
            version: String::new(),
            sign_in: backend.sign_in.to_string(),
            install: backend.install.to_string(),
        })
        .collect();
    let effective_id = if backends.iter().any(|b| b.id == selected_backend) {
        selected_backend.clone()
    } else {
        backends.first().map(|b| b.id.clone()).unwrap_or_default()
    };
    let backend_name = backends
        .iter()
        .find(|b| b.id == effective_id)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "AI tool".to_string());
    let command_text = commands.get(&effective_id).cloned().unwrap_or_default();
    let command_status = validate_command_text(&command_text, &backend_name);
    let models = if model.is_empty() {
        Vec::new()
    } else {
        vec![ModelOption {
            id: model.clone(),
            name: model.clone(),
        }]
    };
    state.ai = AiState {
        enabled,
        agents_allowed: false,
        selected_backend,
        model,
        looked: !enabled,
        looking: enabled,
        models_loading: false,
        models,
        command: TextEdit::new(command_text),
        command_status,
        backends,
        agents: Vec::new(),
        access: Access::default(),
        agent_access: BTreeMap::new(),
        commands,
        note: None,
    };
    reload_agents(state);
    if enabled {
        start_ai_lookup(state);
    }
}

/// Starts the background check for the installed AI backends. The result arrives in poll_service.
pub(crate) fn start_ai_lookup(state: &mut AccountsState) {
    let Some(service) = state.service else {
        state.ai.looking = false;
        state.ai.looked = true;
        return;
    };
    if state.runtime.ai_running {
        return;
    }
    state.runtime.ai_running = true;
    state.ai.looking = true;
    state.ai.looked = false;
    let slot = Arc::clone(&state.runtime.ai_result);
    let commands = state.ai.commands.clone();
    let root = mailbox_core::profile::home().join("ai");
    let mut env = mailbox_ai::Env::new(root);
    for (id, command) in commands {
        if let Some(backend) = mailbox_ai::AiBackend::from_id(&id) {
            env = env.with_command(backend, &command);
        }
    }
    service.spawn(async move {
        let checks: Vec<_> = mailbox_ai::AiBackend::ALL
            .into_iter()
            .map(|backend| {
                let driver = mailbox_ai::driver(backend, env.clone());
                tokio::spawn(async move { driver.status().await })
            })
            .collect();
        let mut statuses = Vec::new();
        for check in checks {
            if let Ok(status) = check.await {
                statuses.push(status);
            }
        }
        let backends: Vec<Backend> = AI_BACKENDS
            .iter()
            .map(|row| {
                let status = statuses
                    .iter()
                    .find(|status| status.backend.id() == row.id);
                let state = match status {
                    Some(status) if status.install.is_none() => BackendState::Missing,
                    Some(status) => match status.signed_in {
                        mailbox_ai::SignIn::Yes => BackendState::Ready,
                        mailbox_ai::SignIn::No => BackendState::SignedOut,
                        mailbox_ai::SignIn::Unknown => BackendState::Unknown,
                    },
                    None => BackendState::Unavailable,
                };
                let version = status
                    .and_then(|status| status.install.as_ref())
                    .and_then(|install| install.version.clone())
                    .unwrap_or_default();
                Backend {
                    id: row.id.to_string(),
                    name: row.name.to_string(),
                    state,
                    version,
                    sign_in: row.sign_in.to_string(),
                    install: row.install.to_string(),
                }
            })
            .collect();
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(backends);
        }
    });
}

fn poll_ai(state: &mut AccountsState) {
    let result = state
        .runtime
        .ai_result
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
    if let Some(backends) = result {
        state.runtime.ai_running = false;
        state.finish_ai_lookup(backends);
    }
}

fn default_access(state: &AccountsState) -> Access {
    let mut access = Access::default();
    for account in &state.accounts {
        let calendar = state
            .account_settings
            .get(&account.id)
            .map(|settings| settings.calendar_count > 0)
            .unwrap_or(true);
        let actions: Vec<String> = if calendar {
            vec!["read".into(), "see".into()]
        } else {
            vec!["read".into()]
        };
        access.accounts.insert(account.id.to_string(), actions);
    }
    access
}

/// Reload the agents and their access from the profile's agent store.
pub fn reload_agents(state: &mut AccountsState) {
    let mut allowed = false;
    let mut agents = Vec::new();
    let mut agent_access = BTreeMap::new();
    let mut agent_details = BTreeMap::new();
    if let Some(service) = state.service {
        let path = agent_store_path(service);
        match AgentStore::open(&path) {
            Ok(store) => {
                allowed = store.allowed();
                match store.list() {
                    Ok(list) => {
                        let now = now_agent_ms();
                        for agent in list {
                            let id = agent.id as u64;
                            let used = if agent.used.is_some() { 1 } else { 0 };
                            agents.push(AgentConnection {
                                id,
                                name: agent.name.clone(),
                                connected: false,
                                used,
                                kind: agent.kind.clone(),
                            });
                            agent_access.insert(id, agent.access.clone());
                            let activity = store
                                .activity(agent.id, 30)
                                .unwrap_or_default()
                                .into_iter()
                                .map(|row| activity_from_store(now, row))
                                .collect();
                            agent_details.insert(
                                id,
                                AgentDetail {
                                    key_made: relative_time(now, agent.key_made),
                                    new_key: None,
                                    activity,
                                    all_activity: false,
                                    remove_confirm: false,
                                },
                            );
                        }
                    }
                    Err(err) => state.message = Some(err),
                }
            }
            Err(err) => state.message = Some(err),
        }
    }
    state.ai.agents_allowed = allowed;
    state.ai.agents = agents;
    state.ai.agent_access = agent_access;
    state.agent_details = agent_details;
    if let Some(selected) = state.selected_agent {
        if !state.ai.agents.iter().any(|agent| agent.id == selected) {
            state.selected_agent = None;
        }
    }
    if state.selected_agent.is_none() {
        state.selected_agent = state.ai.agents.first().map(|agent| agent.id);
    }
    if state
        .agent_remove_confirm
        .is_some_and(|id| !state.ai.agents.iter().any(|agent| agent.id == id))
    {
        state.agent_remove_confirm = None;
    }
    let access = if let Some(id) = state.selected_agent {
        match state.ai.agent_access.get(&id).cloned() {
            Some(access) => access,
            None => default_access(state),
        }
    } else {
        default_access(state)
    };
    state.ai.access = access;
}

fn activity_from_store(now: i64, row: StoredActivity) -> AgentActivity {
    AgentActivity {
        id: row.id as u64,
        text: row.text,
        account: row.accounts,
        at: relative_time(now, row.at),
        icon: row.icon,
        undoable: row.undoable && !row.undone,
        undone: row.undone,
        open: row.open,
    }
}

/// A short relative time for activity and key creation.
pub fn relative_time(now_ms: i64, at_ms: i64) -> String {
    if at_ms <= 0 {
        return String::new();
    }
    let diff = now_ms.saturating_sub(at_ms).max(0);
    let minutes = diff / 60_000;
    if minutes < 1 {
        "just now".into()
    } else if minutes < 60 {
        format!("{minutes} minute{} ago", if minutes == 1 { "" } else { "s" })
    } else {
        let hours = minutes / 60;
        if hours < 24 {
            format!("{hours} hour{} ago", if hours == 1 { "" } else { "s" })
        } else {
            let days = hours / 24;
            format!("{days} day{} ago", if days == 1 { "" } else { "s" })
        }
    }
}

/// Load the real accounts, AI settings and agents into `state`. Under `--demo` this is never
/// called and the state's demo data stays untouched.
pub fn load_real(
    state: &mut AccountsState,
    service: &'static Service,
    store: Option<SettingsStore>,
) {
    state.service = Some(service);
    state.settings = store;
    state.real = true;
    state.runtime = Runtime::default();
    state.pending_changes.clear();
    state.pending_effects.clear();
    state.last_account_change = None;
    state.scanner_rows = Vec::new();
    state.import_targets.clear();
    state.wizard = None;
    state.remove_confirm = None;
    state.remove_busy = false;
    state.selected = None;
    state.account_settings.clear();
    state.accounts.clear();
    sync_from_service(state);
    load_ai_real(state);
    start_scanner(state);
}

/// Poll background tasks, flush queued account changes and pick up new service results.
pub fn poll_service(state: &mut AccountsState) {
    let Some(service) = state.service else {
        state.pending_changes.clear();
        return;
    };
    poll_ai(state);
    poll_sign_in(state);
    poll_probe(state);
    poll_calendar(state);
    poll_remove(state);
    poll_fix(state);
    poll_scanner(state);
    poll_import(state);
    flush_pending_changes(state, service);
}

fn flush_pending_changes(state: &mut AccountsState, service: &'static Service) {
    let changes = std::mem::take(&mut state.pending_changes);
    if changes.is_empty() {
        return;
    }
    let mut any = false;
    for (id, change) in changes {
        match apply_change(state, service, id, &change) {
            Ok(()) => any = true,
            Err(message) => {
                state.message = Some(message.clone());
                state
                    .pending_effects
                    .push(AccountEffect::Toast { message, error: true });
                break;
            }
        }
    }
    if any {
        sync_from_service(state);
        reload_agents(state);
        state
            .pending_effects
            .push(AccountEffect::CalendarsChanged);
    }
}

fn icon_for_service(icon: &str) -> &str {
    match icon {
        "person" => "user",
        other => other,
    }
}

fn apply_change(
    state: &AccountsState,
    service: &'static Service,
    id: u64,
    change: &AccountChange,
) -> Result<(), String> {
    let account_id = AccountId(id as i64);
    let account = state.accounts.iter().find(|a| a.id == id);
    let settings = state.account_settings.get(&id);
    match change {
        AccountChange::Renamed(name) => {
            let tone = account.map(|a| a.tone as u8).unwrap_or(1);
            service
                .block_on(service.update_account(account_id, name, tone))
                .map_err(|err| err.to_string())
        }
        AccountChange::ToneChosen(tone) => {
            let name = account.map(|a| a.name.clone()).unwrap_or_default();
            service
                .block_on(service.update_account(account_id, &name, *tone as u8))
                .map_err(|err| err.to_string())
        }
        AccountChange::IconChosen(icon) => service
            .block_on(service.set_account_icon(account_id, icon_for_service(icon)))
            .map_err(|err| err.to_string()),
        AccountChange::AvatarChosen(avatar) => match avatar.as_deref() {
            None => service
                .block_on(service.clear_account_avatar(account_id))
                .map_err(|err| err.to_string()),
            Some("gravatar") => {
                let fetched = service
                    .block_on(service.fetch_account_avatar(account_id, true))
                    .map_err(|err| err.to_string())?;
                if !fetched {
                    return Err("Gravatar has no photo for this account.".into());
                }
                Ok(())
            }
            Some("file") => Err(
                "Choosing a photo file is not available here yet. Clear the avatar or use Gravatar."
                    .into(),
            ),
            Some(_) => Err("This avatar choice is not available.".into()),
        },
        AccountChange::SenderNameSaved(name) => service
            .block_on(service.set_sender_name(account_id, name))
            .map_err(|err| err.to_string()),
        AccountChange::AliasAdded(address) => {
            let name = settings
                .and_then(|settings| {
                    settings
                        .aliases
                        .iter()
                        .find(|alias| alias.address.eq_ignore_ascii_case(address))
                })
                .map(|alias| alias.name.clone())
                .unwrap_or_default();
            service
                .block_on(service.save_identity(account_id, address, &name))
                .map_err(|err| err.to_string())
        }
        AccountChange::AliasRemoved(address) => service
            .block_on(service.remove_identity(account_id, address))
            .map_err(|err| err.to_string()),
        AccountChange::SignatureChanged => {
            let signature = settings.and_then(|settings| settings.signature.as_ref());
            let address = account.map(|a| a.address.clone()).unwrap_or_default();
            let Some(signature) = signature else {
                return service
                    .block_on(service.remove_signature(account_id, &address))
                    .map_err(|err| err.to_string());
            };
            let stored = service
                .account(account_id)
                .and_then(|core| sender::stored_signature(&core, &address).cloned());
            if let Some(existing) = stored {
                let existing_text = sender::sending(&existing)
                    .map(|sending| sending.text)
                    .unwrap_or_default();
                if existing_text.trim() == signature.text.trim() {
                    return service
                        .block_on(service.set_signature_switches(
                            account_id,
                            &address,
                            signature.for_replies,
                            signature.above_quote,
                        ))
                        .map_err(|err| err.to_string());
                }
            }
            let html = Rich::from_text(&signature.text).editor_html();
            let value = serde_json::json!({
                "html": html,
                "forNew": true,
                "forReplies": signature.for_replies,
                "aboveQuote": signature.above_quote,
            });
            service
                .block_on(service.save_stored_signature(account_id, &address, value))
                .map_err(|err| err.to_string())
        }
        AccountChange::UnifiedToggled(on) => service
            .block_on(service.set_account_unified(account_id, *on))
            .map_err(|err| err.to_string()),
        AccountChange::ArchiveChosen(label) => {
            let remote = if label.is_empty() || label == "Automatic" {
                None
            } else {
                let remote = settings
                    .and_then(|settings| settings.archive_folder_ids.get(label))
                    .cloned();
                Some(
                    remote
                        .ok_or_else(|| "This folder is not on the server any more.".to_string())?,
                )
            };
            service
                .block_on(service.set_archive_folder(account_id, remote))
                .map_err(|err| err.to_string())
        }
        AccountChange::SyncWindowChanged(window) => {
            let window = SyncWindow::parse(window)
                .ok_or_else(|| "Choose a valid sync window.".to_string())?;
            service
                .block_on(service.set_sync_window(window))
                .map_err(|err| err.to_string())
        }
        AccountChange::Reordered(ids) => {
            let order: Vec<AccountId> = ids.iter().map(|id| AccountId(*id as i64)).collect();
            service
                .block_on(service.reorder_accounts(&order))
                .map_err(|err| err.to_string())
        }
    }
}

/// Outbox messages and local-only drafts of one Account, for the removal confirmation.
pub fn removal_counts(service: &'static Service, id: u64) -> (usize, usize) {
    let account = AccountId(id as i64);
    let outbox = service
        .block_on(async { service.engine.outbox().await })
        .map(|items| {
            items
                .iter()
                .filter(|item| item.account == account)
                .count()
        })
        .unwrap_or(0);
    let drafts = service
        .block_on(async { service.engine.local_only_drafts(account).await })
        .map(|count| count as usize)
        .unwrap_or(0);
    (outbox, drafts)
}

// ---- Removal ----

/// Start the real removal in the background. The poll finishes it when the service answers.
pub fn start_remove(state: &mut AccountsState) -> bool {
    let (Some(service), Some(id)) = (state.service, state.remove_confirm) else {
        return false;
    };
    if state.runtime.remove_id == Some(id) {
        return true;
    }
    state.remove_busy = true;
    state.remove_confirm = Some(id);
    state.runtime.remove_id = Some(id);
    let slot = Arc::clone(&state.runtime.remove_result);
    service.spawn(async move {
        let result = service
            .remove_account(AccountId(id as i64))
            .await
            .map_err(|err| err.to_string());
        if let Ok(mut guard) = slot.lock() {
            *guard = Some((id, result));
        }
    });
    true
}

fn poll_remove(state: &mut AccountsState) {
    let taken = state
        .runtime
        .remove_result
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some((id, result)) = taken else {
        return;
    };
    if state.runtime.remove_id != Some(id) {
        return;
    }
    state.runtime.remove_id = None;
    match result {
        Ok(()) => {
            finalize_remove(state, id);
            sync_from_service(state);
            reload_agents(state);
            state
                .pending_effects
                .push(AccountEffect::CalendarsChanged);
            state.pending_effects.push(AccountEffect::RefreshMail);
        }
        Err(message) => {
            state.remove_busy = false;
            state.message = Some(message.clone());
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
    }
}

fn finalize_remove(state: &mut AccountsState, id: u64) {
    state.remove_confirm = None;
    state.remove_outbox = 0;
    state.remove_drafts = 0;
    state.remove_busy = false;
    state.accounts.retain(|account| account.id != id);
    state.account_settings.remove(&id);
    state.explicit_order.retain(|known| *known != id);
    state.ai.access.accounts.remove(&id.to_string());
    for access in state.ai.agent_access.values_mut() {
        access.accounts.remove(&id.to_string());
    }
    if state.selected == Some(id) {
        state.selected = state.accounts.first().map(|account| account.id);
    }
    if state.accounts.is_empty() {
        state.status = ListStatus::Empty;
    }
    state.message = Some("Mailbox removed the account from this computer.".into());
}

// ---- Wizard sign-in and manual account ----

fn provider_settings_for_wizard(provider: Provider) -> ProviderSettings {
    provider.lookup()
}

fn proton_bridge_trusted(wizard: &WizardState) -> Result<Option<mailbox_app_core::service::bridge::Trusted>, String> {
    let Some(certificate) = wizard.bridge_certificate.as_ref() else {
        return Ok(None);
    };
    if wizard.bridge_declined {
        return Err("You did not trust the new Bridge certificate. Mailbox stays paused.".into());
    }
    if !wizard.bridge_trusted {
        return Err(format!(
            "Trust the new Proton Mail Bridge certificate for {} before you sign in.",
            certificate.host
        ));
    }
    let valid_from =
        (!certificate.valid_from.trim().is_empty()).then(|| certificate.valid_from.clone());
    core_add::trusted_bridge(&certificate.fingerprint, valid_from).map(Some)
}

fn start_wizard_signal(state: &mut AccountsState, provider: Provider) -> bool {
    let Some(service) = state.service else {
        return false;
    };
    let Some(wizard) = state.wizard.as_ref() else {
        return false;
    };
    if wizard.step != WizardStep::SignIn {
        return false;
    }
    let address = wizard.address.text.trim().to_string();
    let generation = state.runtime.signin_generation + 1;
    state.runtime.signin_generation = generation;
    state.runtime.signin_running = true;
    if let Ok(mut slot) = state.runtime.signin_result.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.runtime.signin_browser_url.lock() {
        *slot = None;
    }
    let result_slot = Arc::clone(&state.runtime.signin_result);
    let url_slot = Arc::clone(&state.runtime.signin_browser_url);
    let hint = (!address.is_empty()).then_some(address.clone());
    let browser = move |url: &str| {
        if let Ok(mut slot) = url_slot.lock() {
            *slot = Some((generation, url.to_string()));
        }
    };
    match provider {
        Provider::Google => {
            service.spawn(async move {
                let result = service.add_gmail_account(hint, browser).await;
                let outcome = match result {
                    Ok(account) => WizardSignInResult::Added {
                        id: account.id.0 as u64,
                        name: account.name,
                    },
                    Err(err) => WizardSignInResult::BrowserError {
                        state: browser_state_from_sign_in(err.state()),
                        message: sign_in_error_text(&err, Issuer::Google),
                    },
                };
                if let Ok(mut slot) = result_slot.lock() {
                    *slot = Some((generation, outcome));
                }
            });
        }
        Provider::Microsoft => {
            service.spawn(async move {
                let outcome = match service.sign_in_with_microsoft(hint, browser).await {
                    Ok(_summary) => match service.add_microsoft_account().await {
                        Ok(account) => WizardSignInResult::Added {
                            id: account.id.0 as u64,
                            name: account.name,
                        },
                        Err(err) => WizardSignInResult::BrowserError {
                            state: browser_state_from_sign_in(err.state()),
                            message: sign_in_error_text(&err, Issuer::Microsoft),
                        },
                    },
                    Err(err) => WizardSignInResult::BrowserError {
                        state: browser_state_from_sign_in(err.state()),
                        message: sign_in_error_text(&err, Issuer::Microsoft),
                    },
                };
                if let Ok(mut slot) = result_slot.lock() {
                    *slot = Some((generation, outcome));
                }
            });
        }
        _ => return false,
    }
    if let Some(wizard) = state.wizard.as_mut() {
        wizard.browser = BrowserSignIn::Waiting;
        wizard.browser_url.clear();
        wizard.error = None;
    }
    true
}

/// Start the real browser sign-in for the wizard when the person opens the browser.
pub fn wizard_open_browser(state: &mut AccountsState) {
    if !state.real || state.runtime.signin_running {
        return;
    }
    let provider = match state.wizard.as_ref() {
        Some(wizard) if wizard.step == WizardStep::SignIn => wizard.provider,
        _ => return,
    };
    if !provider.browser_sign_in() {
        return;
    }
    start_wizard_signal(state, provider);
}

pub fn wizard_submit_sign_in(state: &mut AccountsState) {
    let Some(service) = state.service else {
        return;
    };
    let provider = match state.wizard.as_ref() {
        Some(wizard) if wizard.step == WizardStep::SignIn => wizard.provider,
        _ => return,
    };
    if provider.browser_sign_in() {
        let browser_error = state
            .wizard
            .as_ref()
            .filter(|wizard| wizard.browser.is_error())
            .map(WizardState::browser_message);
        if let Some(message) = browser_error {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.error = Some(message);
            }
            return;
        }
        if state.runtime.signin_running {
            return;
        }
        start_wizard_signal(state, provider);
        return;
    }

    let checked = {
        let Some(wizard) = state.wizard.as_ref() else {
            return;
        };
        let address = wizard.address.text.trim().to_string();
        let password = wizard.sign_in_text.text.clone();
        if provider == Provider::Proton {
            if let Some(certificate) = &wizard.bridge_certificate {
                if wizard.bridge_declined {
                    Err("You did not trust the new Bridge certificate. Mailbox stays paused.".to_string())
                } else if !wizard.bridge_trusted {
                    Err(format!(
                        "Trust the new Proton Mail Bridge certificate for {} before you sign in.",
                        certificate.host
                    ))
                } else {
                    Ok(())
                }
            } else {
                Ok(())
            }
        } else {
            Ok(())
        }
        .and_then(|()| {
            if password.trim().is_empty() {
                Err("Enter your password.".to_string())
            } else {
                Ok(())
            }
        })
        .and_then(|()| proton_bridge_trusted(wizard))
        .map(|trusted| (address, password, trusted))
    };
    let (address, password, trusted) = match checked {
        Ok(values) => values,
        Err(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.error = Some(message);
            }
            return;
        }
    };
    let lookup = provider_settings_for_wizard(provider);
    let settings = match core_add::manual_imap_settings(
        lookup.imap_host,
        &lookup.imap_port.to_string(),
        lookup.imap_security.key(),
        lookup.smtp_host,
        &lookup.smtp_port.to_string(),
        lookup.smtp_security.key(),
        &address,
        true,
    ) {
        Ok(settings) => settings,
        Err(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.error = Some(message);
            }
            return;
        }
    };
    start_password_account(
        state,
        service,
        provider,
        address,
        password,
        settings,
        trusted,
    );
}

fn start_password_account(
    state: &mut AccountsState,
    service: &'static Service,
    provider: Provider,
    address: String,
    password: String,
    settings: mailbox_app_core::add_account::ImapSettings,
    trusted: Option<mailbox_app_core::service::bridge::Trusted>,
) {
    let generation = state.runtime.signin_generation + 1;
    state.runtime.signin_generation = generation;
    state.runtime.signin_running = true;
    if let Ok(mut slot) = state.runtime.signin_result.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.runtime.signin_browser_url.lock() {
        *slot = None;
    }
    let result_slot = Arc::clone(&state.runtime.signin_result);
    let name = account_name(provider, &address);
    let profile = profile_of(provider);
    if let Some(wizard) = state.wizard.as_mut() {
        wizard.error = None;
    }
    service.spawn(async move {
        let result = service
            .add_imap_account(&address, &name, profile, settings, password, None, trusted)
            .await;
        let outcome = match result {
            Ok(account) => WizardSignInResult::Added {
                id: account.id.0 as u64,
                name: account.name,
            },
            Err(err) => WizardSignInResult::Error(err.to_string()),
        };
        if let Ok(mut slot) = result_slot.lock() {
            *slot = Some((generation, outcome));
        }
    });
}

pub fn wizard_submit_manual(state: &mut AccountsState) {
    let Some(service) = state.service else {
        return;
    };
    let checked = {
        let Some(wizard) = state.wizard.as_ref() else {
            return;
        };
        if wizard.step != WizardStep::ImapSmtp {
            return;
        }
        let provider = wizard.provider;
        let address = wizard.address.text.trim().to_string();
        if wizard.sent_folder.text.trim().is_empty() {
            Err("Enter the sent-copy folder.".to_string())
        } else {
            core_add::manual_imap_settings(
                &wizard.imap_host.text,
                &wizard.imap_port.text,
                wizard.imap_security.key(),
                &wizard.smtp_host.text,
                &wizard.smtp_port.text,
                wizard.smtp_security.key(),
                &wizard.username.text,
                true,
            )
            .map(|settings| {
                (
                    provider,
                    address,
                    wizard.manual_password.text.clone(),
                    settings,
                )
            })
        }
    };
    let (provider, address, password, settings) = match checked {
        Ok(values) => values,
        Err(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.error = Some(message);
            }
            return;
        }
    };
    start_password_account(state, service, provider, address, password, settings, None);
}

fn poll_sign_in(state: &mut AccountsState) {
    if state.service.is_none() {
        return;
    }
    let generation = state.runtime.signin_generation;
    let url = state
        .runtime
        .signin_browser_url
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some((seen_generation, url)) = url {
        if seen_generation == generation {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.browser = BrowserSignIn::Waiting;
                wizard.browser_url = url.clone();
                wizard.browser_issuer = wizard.provider;
                wizard.error = None;
            }
            state.pending_effects.push(AccountEffect::OpenUrl(url));
        }
    }
    let taken = state
        .runtime
        .signin_result
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some((seen_generation, outcome)) = taken else {
        return;
    };
    if seen_generation != generation {
        return;
    }
    state.runtime.signin_running = false;
    match outcome {
        WizardSignInResult::Added { id, name } => {
            sync_from_service(state);
            reload_agents(state);
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.added_id = Some(id);
                wizard.go(WizardStep::Success);
            }
            state.message = Some(format!("{name} added."));
            state.pending_effects.push(AccountEffect::Toast {
                message: format!("{name} added"),
                error: false,
            });
            state.pending_effects.push(AccountEffect::RefreshMail);
            state
                .pending_effects
                .push(AccountEffect::CalendarsChanged);
        }
        WizardSignInResult::BrowserError {
            state: browser,
            message,
        } => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.browser = browser;
                wizard.error = Some(message.clone());
            }
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
        WizardSignInResult::Error(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.error = Some(message.clone());
            }
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
    }
}

/// Cancel the sign-in, probe and calendar task that wait for the wizard.
pub fn cancel_wizard_tasks(state: &mut AccountsState) {
    cancel_import(state);
    if let Some(service) = state.service {
        if state.runtime.signin_running {
            state.runtime.signin_generation += 1;
            state.runtime.signin_running = false;
            service.cancel_sign_in();
            service.discard_microsoft_sign_in();
            if let Ok(mut slot) = state.runtime.signin_browser_url.lock() {
                *slot = None;
            }
        }
        if state.runtime.probe_running {
            state.runtime.probe_generation += 1;
            state.runtime.probe_running = false;
        }
        if state.runtime.calendar_running {
            state.runtime.calendar_generation += 1;
            state.runtime.calendar_running = false;
            if let Some(cancel) = state.runtime.calendar_cancel.take() {
                let _ = cancel.send(());
            }
            if let Ok(mut slot) = state.runtime.calendar_browser_url.lock() {
                *slot = None;
            }
        }
    }
    if let Some(wizard) = state.wizard.as_mut() {
        wizard.calendar_waiting = false;
    }
}

/// Probe the local Bridge certificate when the Proton sign-in opens.
pub fn probe_bridge(state: &mut AccountsState) {
    let Some(service) = state.service else {
        return;
    };
    let Some(wizard) = state.wizard.as_ref() else {
        return;
    };
    if wizard.provider != Provider::Proton || wizard.step != WizardStep::SignIn {
        return;
    }
    if state.runtime.probe_running || wizard.bridge_certificate.is_some() {
        return;
    }
    let lookup = provider_settings_for_wizard(Provider::Proton);
    let host = lookup.imap_host.to_string();
    let port = lookup.imap_port;
    let security = lookup.imap_security.key().to_string();
    let generation = state.runtime.probe_generation + 1;
    state.runtime.probe_generation = generation;
    state.runtime.probe_running = true;
    if let Ok(mut slot) = state.runtime.probe_result.lock() {
        *slot = None;
    }
    let result_slot = Arc::clone(&state.runtime.probe_result);
    service.spawn(async move {
        let result = core_add::probe_bridge_certificate(&host, port, &security).await;
        if let Ok(mut slot) = result_slot.lock() {
            *slot = Some((generation, result));
        }
    });
}

fn poll_probe(state: &mut AccountsState) {
    let taken = state
        .runtime
        .probe_result
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some((seen_generation, result)) = taken else {
        return;
    };
    if seen_generation != state.runtime.probe_generation {
        return;
    }
    state.runtime.probe_running = false;
    match result {
        Ok(certificate) => {
            if let Some(wizard) = state.wizard.as_mut() {
                if wizard.provider == Provider::Proton && wizard.bridge_certificate.is_none() {
                    let host = provider_settings_for_wizard(Provider::Proton)
                        .imap_host
                        .to_string();
                    wizard.bridge_certificate = Some(BridgeCertificate {
                        host,
                        fingerprint: certificate.fingerprint,
                        valid_from: certificate.valid_from.unwrap_or_default(),
                        valid_to: String::new(),
                    });
                    wizard.bridge_trusted = false;
                    wizard.bridge_declined = false;
                    wizard.error = None;
                }
            }
        }
        Err(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                if wizard.provider == Provider::Proton && wizard.bridge_certificate.is_none() {
                    wizard.error = Some(message);
                }
            }
        }
    }
}

// ---- Import from another mail app ----

/// Starts the real sign-in and account creation for the current imported account.
pub fn wizard_submit_import_sign_in(state: &mut AccountsState) {
    let Some(service) = state.service else {
        return;
    };
    start_import_sign_in(state, service);
}

fn start_import_sign_in(state: &mut AccountsState, service: &'static Service) -> bool {
    let Some(wizard) = state.wizard.as_ref() else {
        return false;
    };
    if wizard.step != WizardStep::ImportSignIn || state.runtime.import_running {
        return false;
    }
    let Some(row) = wizard.current_import() else {
        return false;
    };
    let key = row.key.clone();
    let address = row.address.trim().to_string();
    let provider = row.kind;
    let is_browser = provider.browser_sign_in();
    let password = wizard.sign_in_text.text.clone();
    if !is_browser && password.trim().is_empty() {
        if let Some(wizard) = state.wizard.as_mut() {
            wizard.error = Some(format!("Enter the password for {address}."));
        }
        return false;
    }
    let Some(target) = state.import_targets.get(&key).cloned() else {
        if let Some(wizard) = state.wizard.as_mut() {
            wizard.error =
                Some("Mailbox could not read the settings for this account. Scan again.".into());
        }
        return false;
    };
    let imap_settings = if is_browser {
        None
    } else {
        match import::imap_settings(&target.found) {
            Ok(settings) => Some(settings),
            Err(message) => {
                if let Some(wizard) = state.wizard.as_mut() {
                    wizard.error = Some(message);
                }
                return false;
            }
        }
    };
    let generation = state.runtime.import_generation + 1;
    state.runtime.import_generation = generation;
    state.runtime.import_running = true;
    if let Ok(mut slot) = state.runtime.import_result.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.runtime.import_browser_url.lock() {
        *slot = None;
    }
    if let Some(wizard) = state.wizard.as_mut() {
        wizard.error = None;
        wizard.browser = BrowserSignIn::Idle;
        wizard.browser_url.clear();
    }
    let result_slot = Arc::clone(&state.runtime.import_result);
    let url_slot = Arc::clone(&state.runtime.import_browser_url);
    let browser = move |url: &str| {
        if let Ok(mut slot) = url_slot.lock() {
            *slot = Some((generation, url.to_string()));
        }
    };
    let name = import::import_account_name(&target.found);
    let profile = profile_of(provider);
    let kind = target.found.kind.clone();
    service.spawn(async move {
        let outcome = match kind {
            AccountKind::Google => match service.add_gmail_account(Some(address.clone()), browser).await {
                Ok(account) => {
                    let account = finish_imported_account(service, account, &target).await;
                    ImportSignInResult::Added {
                        id: account.id.0 as u64,
                        name: account.name,
                        key,
                    }
                }
                Err(err) => ImportSignInResult::BrowserError {
                    state: browser_state_from_sign_in(err.state()),
                    message: sign_in_error_text(&err, Issuer::Google),
                },
            },
            AccountKind::Microsoft => {
                match service
                    .sign_in_with_microsoft(Some(address.clone()), browser)
                    .await
                {
                    Ok(_) => match service.add_microsoft_account().await {
                        Ok(account) => {
                            let account = finish_imported_account(service, account, &target).await;
                            ImportSignInResult::Added {
                                id: account.id.0 as u64,
                                name: account.name,
                                key,
                            }
                        }
                        Err(err) => ImportSignInResult::BrowserError {
                            state: browser_state_from_sign_in(err.state()),
                            message: sign_in_error_text(&err, Issuer::Microsoft),
                        },
                    },
                    Err(err) => ImportSignInResult::BrowserError {
                        state: browser_state_from_sign_in(err.state()),
                        message: sign_in_error_text(&err, Issuer::Microsoft),
                    },
                }
            }
            AccountKind::Imap { .. } => {
                let Some(settings) = imap_settings else {
                    if let Ok(mut slot) = result_slot.lock() {
                        *slot = Some((
                            generation,
                            ImportSignInResult::Error(
                                "The other app has no usable IMAP server settings.".into(),
                            ),
                        ));
                    }
                    return;
                };
                match service
                    .add_imap_account(&address, &name, profile, settings, password, None, None)
                    .await
                {
                    Ok(account) => {
                        let account = finish_imported_account(service, account, &target).await;
                        ImportSignInResult::Added {
                            id: account.id.0 as u64,
                            name: account.name,
                            key,
                        }
                    }
                    Err(err) => ImportSignInResult::Error(err.to_string()),
                }
            }
            AccountKind::Pop => {
                ImportSignInResult::Error("Mailbox does not read POP accounts.".into())
            }
        };
        if let Ok(mut slot) = result_slot.lock() {
            *slot = Some((generation, outcome));
        }
    });
    true
}

async fn finish_imported_account(
    service: &'static Service,
    mut account: CoreAccount,
    target: &ImportTarget,
) -> CoreAccount {
    if let Some(sender_name) = import::import_sender_name(&target.found)
        && sender::sender_name(&account).is_none()
        && let Err(err) = service.set_sender_name(account.id, &sender_name).await
    {
        log::warn!("the sender name from the other app was not saved: {err}");
    }
    let taken: Vec<String> = service
        .accounts()
        .into_iter()
        .filter(|other| other.id != account.id)
        .map(|other| other.name)
        .collect();
    if let Some(name) = import::unique_import_name(&target.found, &taken)
        && name != account.name
    {
        match service.update_account(account.id, &name, account.tone).await {
            Ok(()) => account.name = name,
            Err(err) => log::warn!("the account name from the other app was not saved: {err}"),
        }
    }
    account
}

/// Cancels the running import sign-in, if one runs.
pub fn cancel_import(state: &mut AccountsState) {
    if !state.runtime.import_running {
        return;
    }
    state.runtime.import_generation += 1;
    state.runtime.import_running = false;
    if let Some(service) = state.service {
        service.cancel_sign_in();
        service.discard_microsoft_sign_in();
    }
    if let Ok(mut slot) = state.runtime.import_result.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.runtime.import_browser_url.lock() {
        *slot = None;
    }
    if let Some(wizard) = state.wizard.as_mut() {
        wizard.browser = BrowserSignIn::Idle;
        wizard.browser_url.clear();
    }
}

fn poll_import(state: &mut AccountsState) {
    if state.service.is_none() {
        return;
    }
    let generation = state.runtime.import_generation;
    let url = state
        .runtime
        .import_browser_url
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some((seen_generation, url)) = url
        && seen_generation == generation
    {
        if let Some(wizard) = state.wizard.as_mut()
            && wizard.step == WizardStep::ImportSignIn
        {
            wizard.browser = BrowserSignIn::Waiting;
            wizard.browser_url = url.clone();
            wizard.error = None;
        }
        state.pending_effects.push(AccountEffect::OpenUrl(url));
    }
    let taken = state
        .runtime
        .import_result
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some((seen_generation, outcome)) = taken else {
        return;
    };
    if seen_generation != generation {
        return;
    }
    state.runtime.import_running = false;
    match outcome {
        ImportSignInResult::Added { id, name, key } => {
            sync_from_service(state);
            reload_agents(state);
            import::mark_import_added(&mut state.scanner_rows, &key);
            if let Some(wizard) = state.wizard.as_mut() {
                if let Some(row) = wizard.imports.iter_mut().find(|row| row.key == key) {
                    row.addable = false;
                    row.checked = false;
                }
                wizard.added_id = Some(id);
                wizard.import_pos += 1;
                wizard.sign_in_text = TextEdit::new("");
                wizard.error = None;
                wizard.browser = BrowserSignIn::Idle;
                wizard.browser_url.clear();
                if wizard.import_pos >= wizard.import_queue.len() {
                    wizard.go(WizardStep::Success);
                }
            }
            state.message = Some(format!("{name} added."));
            state.pending_effects.push(AccountEffect::Toast {
                message: format!("{name} added"),
                error: false,
            });
            state.pending_effects.push(AccountEffect::RefreshMail);
            state.pending_effects.push(AccountEffect::CalendarsChanged);
        }
        ImportSignInResult::BrowserError {
            state: browser,
            message,
        } => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.browser = browser;
                wizard.error = Some(message.clone());
            }
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
        ImportSignInResult::Error(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.error = Some(message.clone());
            }
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
    }
}

// ---- Calendar ----

fn valid_calendar_url_public(value: &str) -> bool {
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

pub fn wizard_calendar_submit(state: &mut AccountsState) -> bool {
    let Some(service) = state.service else {
        return false;
    };
    let Some(wizard) = state.wizard.as_ref() else {
        return false;
    };
    if wizard.step != WizardStep::Calendar {
        return false;
    }
    let kind = wizard.calendar_kind;
    let id_option = wizard.added_id.or(state.selected);
    let Some(id) = id_option else {
        if let Some(wizard) = state.wizard.as_mut() {
            wizard.calendar_error = Some("Add the account before connecting its calendar.".into());
        }
        return false;
    };
    match kind {
        CalendarKind::Gmail => {
            let generation = state.runtime.calendar_generation + 1;
            state.runtime.calendar_generation = generation;
            state.runtime.calendar_running = true;
            if let Ok(mut slot) = state.runtime.calendar_result.lock() {
                *slot = None;
            }
            if let Ok(mut slot) = state.runtime.calendar_browser_url.lock() {
                *slot = None;
            }
            let (cancel, cancelled) = oneshot::channel();
            state.runtime.calendar_cancel = Some(cancel);
            let result_slot = Arc::clone(&state.runtime.calendar_result);
            let url_slot = Arc::clone(&state.runtime.calendar_browser_url);
            let browser = move |url: &str| {
                if let Ok(mut slot) = url_slot.lock() {
                    *slot = Some((generation, url.to_string()));
                }
            };
            service.spawn(async move {
                let result = service
                    .authorize_calendar(AccountId(id as i64), browser, cancelled)
                    .await;
                let mapped = match result {
                    Ok(connected) => Ok(connected),
                    Err(err) => Err(err.text()),
                };
                if let Ok(mut slot) = result_slot.lock() {
                    *slot = Some((generation, mapped));
                }
            });
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.calendar_error = None;
                wizard.error = None;
                wizard.calendar_waiting = true;
            }
            true
        }
        CalendarKind::CalDav
        | CalendarKind::PasswordOnly
        | CalendarKind::OtherHost
        | CalendarKind::Connect => {
            let (host, url, password) = {
                let Some(wizard) = state.wizard.as_ref() else {
                    return false;
                };
                (
                    wizard.calendar_host.text.trim().to_string(),
                    wizard.calendar_url.text.trim().to_string(),
                    wizard.calendar_password.text.clone(),
                )
            };
            let validation_error = match kind {
                CalendarKind::CalDav => {
                    if host.is_empty() {
                        Some("Enter the calendar server name.")
                    } else if host.chars().any(char::is_whitespace) || !host.contains('.') {
                        Some("Enter a valid calendar server name.")
                    } else {
                        None
                    }
                }
                CalendarKind::OtherHost => {
                    if url.is_empty() {
                        Some("Enter the calendar address.")
                    } else if !valid_calendar_url_public(&url) {
                        Some("Enter a valid calendar address.")
                    } else {
                        None
                    }
                }
                CalendarKind::Connect => {
                    if url.is_empty() || !valid_calendar_url_public(&url) {
                        Some("Enter a valid calendar address.")
                    } else if password.is_empty() {
                        Some("Enter the calendar password.")
                    } else {
                        None
                    }
                }
                CalendarKind::PasswordOnly => {
                    if password.is_empty() {
                        Some("Enter the calendar password.")
                    } else {
                        None
                    }
                }
                CalendarKind::Gmail => None,
            };
            if let Some(message) = validation_error {
                if let Some(wizard) = state.wizard.as_mut() {
                    wizard.calendar_error = Some(message.to_string());
                    wizard.error = Some(message.to_string());
                }
                return false;
            }
            if matches!(kind, CalendarKind::OtherHost | CalendarKind::Connect) {
                let message =
                    "Connecting a calendar on another server is not available in this build yet.";
                if let Some(wizard) = state.wizard.as_mut() {
                    wizard.calendar_error = Some(message.into());
                    wizard.error = Some(message.into());
                }
                return false;
            }
            let own_password = (!password.is_empty()).then_some(password);
            let generation = state.runtime.calendar_generation + 1;
            state.runtime.calendar_generation = generation;
            state.runtime.calendar_running = true;
            if let Ok(mut slot) = state.runtime.calendar_result.lock() {
                *slot = None;
            }
            let result_slot = Arc::clone(&state.runtime.calendar_result);
            service.spawn(async move {
                let result = service
                    .connect_caldav_calendar(AccountId(id as i64), own_password)
                    .await;
                let mapped = match result {
                    Ok(()) => Ok(true),
                    Err(err) => Err(err.to_string()),
                };
                if let Ok(mut slot) = result_slot.lock() {
                    *slot = Some((generation, mapped));
                }
            });
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.calendar_error = None;
                wizard.error = None;
                wizard.calendar_waiting = true;
            }
            true
        }
    }
}

fn poll_calendar(state: &mut AccountsState) {
    let generation = state.runtime.calendar_generation;
    let url = state
        .runtime
        .calendar_browser_url
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some((seen_generation, url)) = url {
        if seen_generation == generation {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.calendar_waiting = true;
            }
            state.pending_effects.push(AccountEffect::OpenUrl(url));
        }
    }
    let taken = state
        .runtime
        .calendar_result
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some((seen_generation, result)) = taken else {
        return;
    };
    if seen_generation != generation {
        return;
    }
    state.runtime.calendar_running = false;
    state.runtime.calendar_cancel = None;
    match result {
        Ok(true) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.calendar_waiting = false;
                wizard.calendar_connected = true;
                wizard.calendar_skipped = false;
                wizard.calendar_error = None;
                wizard.go(WizardStep::Success);
            }
            if let Some(id) = state.wizard.as_ref().and_then(|w| w.added_id) {
                state.set_calendar_count(id, 1);
            }
            state
                .pending_effects
                .push(AccountEffect::CalendarsChanged);
        }
        Ok(false) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.calendar_waiting = false;
                wizard.calendar_error =
                    Some("You did not allow Mailbox to use the calendar.".into());
                wizard.error = wizard.calendar_error.clone();
            }
        }
        Err(message) => {
            if let Some(wizard) = state.wizard.as_mut() {
                wizard.calendar_waiting = false;
                wizard.calendar_error = Some(message.clone());
                wizard.error = Some(message.clone());
            }
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
    }
}

// ---- Fix / reconnect ----

pub fn fix_account(state: &mut AccountsState, id: u64) -> bool {
    let Some(service) = state.service else {
        return false;
    };
    let Some(core) = service.account(AccountId(id as i64)) else {
        return false;
    };
    let browser_issuer = match (&core.mail.credential, core.profile) {
        (CredentialRef::OAuth { .. }, ProfileId::Google) => Some(Issuer::Google),
        (CredentialRef::OAuth { .. }, ProfileId::Microsoft) => Some(Issuer::Microsoft),
        _ => None,
    };
    let Some(issuer) = browser_issuer else {
        let message = "Mailbox needs the password for this account. Enter it in Settings or add the account again.".to_string();
        if let Some(account) = state.accounts.iter_mut().find(|account| account.id == id) {
            account.health = Health::FixNeeded;
            account.note = message.clone();
        }
        state.message = Some(message.clone());
        state
            .pending_effects
            .push(AccountEffect::Toast { message, error: true });
        return false;
    };
    if state.runtime.fix_running && state.runtime.fix_target == Some(id) {
        return true;
    }
    let generation = state.runtime.fix_generation + 1;
    state.runtime.fix_generation = generation;
    state.runtime.fix_running = true;
    state.runtime.fix_target = Some(id);
    if let Ok(mut slot) = state.runtime.fix_result.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.runtime.fix_browser_url.lock() {
        *slot = None;
    }
    if let Some(account) = state.accounts.iter_mut().find(|account| account.id == id) {
        account.health = Health::Syncing;
        account.note = "Waiting for your browser sign-in.".into();
    }
    let result_slot = Arc::clone(&state.runtime.fix_result);
    let url_slot = Arc::clone(&state.runtime.fix_browser_url);
    let browser = move |url: &str| {
        if let Ok(mut slot) = url_slot.lock() {
            *slot = Some((generation, url.to_string()));
        }
    };
    service.spawn(async move {
        let result = service.reconnect(AccountId(id as i64), browser).await;
        let mapped = match result {
            Ok(account) => Ok((account.id.0 as u64, account.name)),
            Err(err) => Err(sign_in_error_text(&err, issuer)),
        };
        if let Ok(mut slot) = result_slot.lock() {
            *slot = Some((generation, mapped));
        }
    });
    true
}

fn poll_fix(state: &mut AccountsState) {
    let generation = state.runtime.fix_generation;
    let url = state
        .runtime
        .fix_browser_url
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some((seen_generation, url)) = url {
        if seen_generation == generation {
            state.pending_effects.push(AccountEffect::OpenUrl(url));
        }
    }
    let taken = state
        .runtime
        .fix_result
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    let Some((seen_generation, result)) = taken else {
        return;
    };
    if seen_generation != generation {
        return;
    }
    state.runtime.fix_running = false;
    let target = state.runtime.fix_target.take();
    match result {
        Ok((id, name)) => {
            sync_from_service(state);
            if target == Some(id) {
                if let Some(account) = state.accounts.iter_mut().find(|account| account.id == id) {
                    account.health = Health::Ok;
                    account.note = "Mailbox reconnected this account.".into();
                }
            }
            state.message = Some(format!("{name} is signed in again."));
            state.pending_effects.push(AccountEffect::Toast {
                message: format!("{name} is signed in again"),
                error: false,
            });
            state
                .pending_effects
                .push(AccountEffect::CalendarsChanged);
        }
        Err(message) => {
            if let Some(id) = target {
                if let Some(account) = state.accounts.iter_mut().find(|account| account.id == id) {
                    account.health = Health::FixNeeded;
                    account.note = message.clone();
                }
            }
            state.message = Some(message.clone());
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
        }
    }
}

/// Save a new password for a password account that asked to sign in again.
pub fn change_account_password(state: &mut AccountsState, id: u64, password: &str) -> bool {
    let Some(service) = state.service else {
        return false;
    };
    match service.block_on(service.change_password(AccountId(id as i64), password)) {
        Ok(()) => {
            sync_from_service(state);
            state.message =
                Some("Mailbox saved the password and will try to sign in again.".into());
            true
        }
        Err(err) => {
            let message = err.to_string();
            state.message = Some(message.clone());
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
            false
        }
    }
}

/// Trust the new certificate of a Proton Bridge account.
pub fn trust_bridge_certificate(state: &mut AccountsState, id: u64, fingerprint: &str) -> bool {
    let Some(service) = state.service else {
        return false;
    };
    let Some(fingerprint) = mailbox_app_core::add_account::Fingerprint::parse(fingerprint.trim())
    else {
        state.message = Some("The Bridge certificate fingerprint is not valid.".into());
        return false;
    };
    match service.block_on(service.trust_new_certificate(AccountId(id as i64), fingerprint)) {
        Ok(()) => {
            sync_from_service(state);
            state.message = Some("Mailbox trusted the new Bridge certificate.".into());
            state
                .pending_effects
                .push(AccountEffect::CalendarsChanged);
            true
        }
        Err(err) => {
            let message = err.to_string();
            state.message = Some(message.clone());
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
            false
        }
    }
}

/// Decline the new certificate of a Proton Bridge account for this run.
pub fn decline_bridge_certificate(state: &mut AccountsState, id: u64) {
    let Some(service) = state.service else {
        return;
    };
    service.decline_new_certificate(AccountId(id as i64));
    sync_from_service(state);
}

// ---- AI settings and agents ----

fn settings_error(
    state: &mut AccountsState,
    result: Result<bool, impl std::fmt::Display>,
) -> bool {
    match result {
        Ok(_) => true,
        Err(err) => {
            let message = err.to_string();
            state.message = Some(message.clone());
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
            false
        }
    }
}

pub fn persist_ai_enabled(state: &mut AccountsState, on: bool) -> bool {
    let Some(store) = state.settings.clone() else {
        return false;
    };
    settings_error(state, AiSettings::new(store).set_enabled(on))
}

pub fn persist_ai_backend(state: &mut AccountsState, id: &str) -> bool {
    let Some(store) = state.settings.clone() else {
        return false;
    };
    settings_error(state, AiSettings::new(store).set_backend(id))
}

pub fn persist_ai_model(state: &mut AccountsState, id: &str) -> bool {
    let Some(store) = state.settings.clone() else {
        return false;
    };
    settings_error(state, AiSettings::new(store).set_model(id))
}

pub fn persist_ai_command(state: &mut AccountsState, backend_id: &str, command: &str) -> bool {
    let Some(store) = state.settings.clone() else {
        return false;
    };
    let command = (!command.trim().is_empty()).then_some(command.trim());
    let result = AiSettings::new(store).set_command(backend_id, command);
    settings_error(state, result)
}

fn agent_store_for(state: &AccountsState) -> Result<AgentStore, String> {
    let Some(service) = state.service else {
        return Err("The profile is not open yet.".into());
    };
    let path = agent_store_path(service);
    AgentStore::open(&path)
}

pub fn persist_agents_allowed(state: &mut AccountsState, on: bool) -> bool {
    match agent_store_for(state).and_then(|store| store.set_allowed(on)) {
        Ok(()) => true,
        Err(message) => {
            state.message = Some(message.clone());
            state
                .pending_effects
                .push(AccountEffect::Toast { message, error: true });
            false
        }
    }
}

pub fn agent_add(
    state: &mut AccountsState,
    name: &str,
    kind: &str,
    access: &Access,
) -> Result<(u64, String), String> {
    let store = agent_store_for(state)?;
    let (agent, key) = store.add(name, kind, access)?;
    Ok((agent.id as u64, key))
}

pub fn agent_new_key(state: &mut AccountsState, id: u64) -> Result<String, String> {
    agent_store_for(state)?.new_key(id as i64)
}

pub fn agent_set_access(
    state: &mut AccountsState,
    id: u64,
    access: &Access,
) -> Result<(), String> {
    agent_store_for(state)?.set_access(id as i64, access)
}

pub fn agent_remove(state: &mut AccountsState, id: u64) -> Result<(), String> {
    agent_store_for(state)?.remove(id as i64)
}

pub fn toast_error(state: &mut AccountsState, message: String) {
    state.message = Some(message.clone());
    state
        .pending_effects
        .push(AccountEffect::Toast { message, error: true });
}

pub fn toast_info(state: &mut AccountsState, message: String) {
    state.message = Some(message.clone());
    state.pending_effects.push(AccountEffect::Toast {
        message,
        error: false,
    });
}

pub fn column_calendar(state: &AccountsState, id: u64) -> bool {
    state
        .account_settings
        .get(&id)
        .map(|settings| settings.calendar_count > 0)
        .unwrap_or(true)
}

pub fn agent_columns(state: &AccountsState) -> Vec<Column> {
    state
        .accounts
        .iter()
        .map(|account| Column {
            id: account.id.to_string(),
            name: account.name.clone(),
            tone: None,
            calendar: Some(column_calendar(state, account.id)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_formats_minutes_hours_and_days() {
        let now = 10 * 86_400_000i64;
        assert_eq!(relative_time(now, now - 10_000), "just now");
        assert_eq!(relative_time(now, now - 60_000), "1 minute ago");
        assert_eq!(relative_time(now, now - 120_000), "2 minutes ago");
        assert_eq!(relative_time(now, now - 3_600_000), "1 hour ago");
        assert_eq!(relative_time(now, now - 2 * 86_400_000), "2 days ago");
        assert_eq!(relative_time(now, 0), "");
    }

    #[test]
    fn health_maps_engine_states_and_blocked_reasons() {
        assert_eq!(health_for(None, &[]).0, Health::Syncing);
        assert_eq!(health_for(Some(&AccountState::Idle), &[]).0, Health::Ok);
        assert_eq!(
            health_for(Some(&AccountState::Syncing), &[]).0,
            Health::Syncing
        );
        assert_eq!(
            health_for(Some(&AccountState::SignInNeeded), &[]).0,
            Health::FixNeeded
        );
        assert_eq!(
            health_for(
                Some(&AccountState::Failed(
                    mailbox_core::contract::Error::Storage("x".into())
                )),
                &[]
            )
            .0,
            Health::Error
        );
        assert_eq!(
            health_for(Some(&AccountState::Idle), &[Blocked::TrustChanged]).0,
            Health::FixNeeded
        );
        assert_eq!(
            health_for(Some(&AccountState::Idle), &[Blocked::AdminConsent]).0,
            Health::FixNeeded
        );
        assert_eq!(
            health_for(
                Some(&AccountState::Offline(
                    mailbox_core::contract::Error::Offline("x".into())
                )),
                &[]
            )
            .0,
            Health::Syncing
        );
    }

    #[test]
    fn wizard_profiles_follow_providers() {
        assert_eq!(profile_of(Provider::Google), ProfileId::Google);
        assert_eq!(profile_of(Provider::Microsoft), ProfileId::Microsoft);
        assert_eq!(profile_of(Provider::ICloud), ProfileId::Icloud);
        assert_eq!(profile_of(Provider::Yahoo), ProfileId::Yahoo);
        assert_eq!(profile_of(Provider::Fastmail), ProfileId::Fastmail);
        assert_eq!(profile_of(Provider::Proton), ProfileId::Proton);
        assert_eq!(profile_of(Provider::Other), ProfileId::Generic);
    }
}
