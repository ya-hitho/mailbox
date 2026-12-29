//! Deterministic tests for Accounts, onboarding, removal, AI backends and agent access.

use super::*;
use mailbox_app_core::agent_access::State as CellState;
use rune::TextEdit;

#[test]
fn demo_accounts_marks_order_and_selection() {
    let mut state = AccountsState::demo();
    assert_eq!(state.accounts.len(), 2);
    assert_eq!(state.selected, Some(1));
    assert_eq!(state.accounts[0].name, "Work");
    assert_eq!(state.accounts[0].address, "you@example.com");
    assert_eq!(state.accounts[0].mark(), "W");
    assert_eq!(state.accounts[1].mark(), "P");
    assert_eq!(state.accounts[0].tone, 1);
    assert_eq!(state.accounts[1].tone, 2);
    assert_eq!(state.display_order(), vec![0, 1]);
    assert_eq!(state.accounts[1].health, Health::FixNeeded);
    assert_eq!(state.accounts[1].health.label(), "Sign in again");
    state.select_account(999);
    assert_eq!(state.selected, Some(1));
    state.select_account(2);
    assert_eq!(state.selected, Some(2));
}

#[test]
fn first_run_welcome_and_google_address_validation() {
    let mut state = AccountsState::new(vec![]);
    assert_eq!(state.status, ListStatus::Empty);
    state.open_add_account(true);
    assert_eq!(state.wizard().unwrap().step, WizardStep::Welcome);
    state.wizard_start();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ChooseProvider);
    state.wizard_choose_provider(Provider::Google);
    assert_eq!(state.wizard().unwrap().step, WizardStep::Address);
    state.wizard_mut().address = TextEdit::new("not an address");
    state.wizard_submit_address();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Address);
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter a valid email address.")
    );
    state.wizard_mut().address = TextEdit::new("you@gmail.com");
    state.wizard_submit_address();
    assert_eq!(state.wizard().unwrap().provider, Provider::Google);
    assert_eq!(state.wizard().unwrap().step, WizardStep::Looking);
    state.wizard_advance_looking();
    assert_eq!(state.wizard().unwrap().step, WizardStep::SignIn);
    state.wizard_submit_sign_in();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    assert_eq!(state.accounts.len(), 1);
    assert_eq!(state.accounts[0].name, "Google");
    assert_eq!(state.accounts[0].address, "you@gmail.com");
    assert_eq!(state.accounts[0].tone, 1);
    assert_eq!(state.accounts[0].health, Health::Ok);
    state.wizard_done();
    assert!(state.wizard.is_none());
    assert_eq!(state.selected, Some(1));
    assert_eq!(state.status, ListStatus::Ready);
}

#[test]
fn unknown_provider_uses_manual_servers_and_core_ports() {
    let mut state = AccountsState::demo();
    state.open_add_account(false);
    state.wizard_choose_provider(Provider::Other);
    state.wizard_mut().address = TextEdit::new("case@example.org");
    state.wizard_submit_address();
    assert_eq!(state.wizard().unwrap().provider, Provider::Other);
    assert_eq!(state.wizard().unwrap().step, WizardStep::Looking);
    state.wizard_advance_looking();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImapSmtp);
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.imap_port.text, "993");
    assert_eq!(wizard.smtp_port.text, "465");
    assert_eq!(wizard.security, Security::Tls);
    state.wizard_toggle_security();
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.security, Security::StartTls);
    assert_eq!(wizard.security.label(), "STARTTLS");
    assert_eq!(wizard.imap_port.text, "143");
    assert_eq!(wizard.smtp_port.text, "587");
    state.wizard_submit_manual();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImapSmtp);
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter the IMAP and SMTP server names.")
    );
    state.wizard_mut().imap_host = TextEdit::new("imap.example.org");
    state.wizard_mut().smtp_host = TextEdit::new("smtp.example.org");
    state.wizard_mut().imap_port = TextEdit::new("bad");
    state.wizard_submit_manual();
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter a valid port number.")
    );
    state.wizard_mut().imap_port = TextEdit::new("143");
    state.wizard_mut().smtp_port = TextEdit::new("587");
    state.wizard_submit_manual();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    assert_eq!(state.accounts.len(), 3);
    assert_eq!(state.accounts[2].name, "Case");
    assert_eq!(state.accounts[2].address, "case@example.org");
    assert_eq!(state.accounts[2].tone, 3);
}

#[test]
fn proton_sign_in_requires_a_secret_and_adds_the_account() {
    let mut state = AccountsState::new(vec![]);
    state.open_add_account(false);
    state.wizard_choose_provider(Provider::Proton);
    state.wizard_mut().address = TextEdit::new("me@proton.me");
    state.wizard_submit_address();
    state.wizard_advance_looking();
    assert_eq!(state.wizard().unwrap().step, WizardStep::SignIn);
    assert!(state.wizard().unwrap().sign_in_needs_password());
    state.wizard_submit_sign_in();
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter your password.")
    );
    assert_eq!(state.accounts.len(), 0);
    state.wizard_mut().sign_in_text = TextEdit::new("bridge-pass");
    state.wizard_submit_sign_in();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    assert_eq!(state.accounts[0].provider, Provider::Proton);
    assert_eq!(state.accounts[0].name, "Proton");
    assert_eq!(state.accounts[0].address, "me@proton.me");
}

#[test]
fn import_choice_deduplicates_addresses_and_skips_non_addable_rows() {
    let mut state = AccountsState::demo();
    state.open_add_account(false);
    state.wizard_open_import();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImportChoose);
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.imports.len(), 3);
    assert!(wizard.imports[0].checked);
    assert!(!wizard.imports[1].checked);
    assert!(!wizard.imports[2].checked);
    assert_eq!(wizard.import_checked_count(), 1);
    state.wizard_toggle_import(1);
    assert!(!state.wizard().unwrap().imports[1].checked);
    state.wizard_toggle_import(2);
    let wizard = state.wizard().unwrap();
    assert!(!wizard.imports[0].checked);
    assert!(wizard.imports[2].checked);
    assert_eq!(wizard.import_checked_count(), 1);
    state.wizard_toggle_import(2);
    assert_eq!(state.wizard().unwrap().import_checked_count(), 0);
    state.wizard_submit_import();
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Choose at least one account to add.")
    );
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImportChoose);
    state.wizard_toggle_import(0);
    state.wizard_submit_import();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImportSignIn);
    assert_eq!(
        state.wizard().unwrap().current_import().unwrap().key,
        "thunderbird/0"
    );
    state.wizard_submit_import_sign_in();
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter the password for alex@example.com.")
    );
    state.wizard_mut().sign_in_text = TextEdit::new("app-password");
    state.wizard_submit_import_sign_in();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    assert_eq!(state.accounts.len(), 3);
    assert_eq!(state.accounts[2].name, "Alex");
    assert_eq!(state.accounts[2].address, "alex@example.com");
    assert_eq!(state.accounts[2].tone, 3);
}

#[test]
fn removal_requires_confirmation_and_keeps_selection_valid() {
    let mut state = AccountsState::demo();
    assert!(state.request_remove(1));
    assert_eq!(state.remove_confirm, Some(1));
    state.cancel_remove();
    assert_eq!(state.remove_confirm, None);
    assert_eq!(state.accounts.len(), 2);
    assert!(state.request_remove(2));
    assert!(state.confirm_remove());
    assert_eq!(state.accounts.len(), 1);
    assert_eq!(state.accounts[0].id, 1);
    assert_eq!(state.selected, Some(1));
    assert_eq!(
        state.message.as_deref(),
        Some("Mailbox removed the account from this computer.")
    );
    assert!(!state.confirm_remove());
    assert!(state.request_remove(1));
    assert!(state.confirm_remove());
    assert_eq!(state.accounts.len(), 0);
    assert_eq!(state.selected, None);
    assert_eq!(state.status, ListStatus::Empty);
    assert!(!state.request_remove(99));
}

#[test]
fn fix_connection_marks_the_account_ok() {
    let mut state = AccountsState::demo();
    assert!(state.fix_account(2));
    let account = state.accounts.iter().find(|a| a.id == 2).unwrap();
    assert_eq!(account.health, Health::Ok);
    assert_eq!(account.note, "Mailbox reconnected this account.");
    assert!(!state.fix_account(99));
}

#[test]
fn agent_access_uses_app_core_rules_and_presets() {
    let mut state = AccountsState::demo();
    assert_eq!(state.agent_columns().len(), 2);
    assert_eq!(state.agent_preset(), "custom");
    assert_eq!(state.agent_cell("read", "1"), CellState::On);
    assert_eq!(state.agent_cell("read", "later"), CellState::On);
    assert_eq!(state.agent_cell("flags", "2"), CellState::Off);
    assert_eq!(state.agent_cell("send", "1"), CellState::Off);
    state.toggle_agent("flags", "2");
    assert_eq!(state.agent_cell("flags", "2"), CellState::On);
    assert!(state.ai.note.is_none());
    state.toggle_agent("read", "1");
    assert_eq!(state.agent_cell("read", "1"), CellState::Off);
    assert_eq!(state.agent_cell("see", "1"), CellState::On);
    state.toggle_agent("see", "1");
    assert_eq!(state.agent_cell("answer", "1"), CellState::Locked);
    state.toggle_agent("see", "1");
    state.choose_agent_preset("read");
    assert_eq!(state.agent_preset(), "read");
    assert_eq!(state.agent_cell("flags", "1"), CellState::Off);
    assert_eq!(state.agent_cell("read", "1"), CellState::On);
    assert_eq!(state.agent_cell("read", "later"), CellState::On);
    assert_eq!(
        state.ai.note.as_deref(),
        Some("Read only is set for 2 accounts.")
    );
}

#[test]
fn ai_backend_choice_and_agent_status_follow_the_rules() {
    let mut state = AccountsState::demo();
    assert!(state.ai.enabled);
    assert_eq!(state.ai.effective_backend().unwrap().id, "codex");
    assert_eq!(state.ai.effective_backend().unwrap().state.label(), "Signed in");
    assert!(!state.ai.no_backend());
    assert_eq!(state.ai.agent_status_label(&state.ai.agents[0]), "Connected");
    assert_eq!(
        state.ai.agent_status_label(&state.ai.agents[1]),
        "Waiting to connect"
    );
    state.set_ai_enabled(false);
    assert_eq!(state.ai.agent_status_label(&state.ai.agents[0]), "Paused");
    state.set_ai_enabled(true);
    state.select_backend("claude");
    assert_eq!(state.ai.effective_backend().unwrap().id, "claude");
    state.select_backend("missing");
    assert_eq!(state.ai.effective_backend().unwrap().id, "claude");
    state.ai.backends = vec![Backend {
        id: "x".into(),
        name: "X".into(),
        state: BackendState::Missing,
        version: String::new(),
        sign_in: String::new(),
        install: String::new(),
    }];
    assert!(state.ai.no_backend());
}

#[test]
fn wizard_back_failure_and_cancel_paths() {
    let mut state = AccountsState::demo();
    state.open_add_account(true);
    state.wizard_start();
    state.wizard_choose_provider(Provider::ICloud);
    assert_eq!(state.wizard().unwrap().step, WizardStep::Address);
    state.wizard_connection_failed("Mailbox could not reach iCloud.");
    assert_eq!(state.wizard().unwrap().step, WizardStep::Failed);
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Mailbox could not reach iCloud.")
    );
    state.wizard_back();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Address);
    state.wizard_back();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ChooseProvider);
    state.wizard_back();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Welcome);
    state.cancel_wizard();
    assert!(state.wizard.is_some());
    state.wizard_start();
    state.wizard_start();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ChooseProvider);
    state.close_wizard();
    assert!(state.wizard.is_none());
    state.open_add_account(false);
    assert_eq!(state.wizard().unwrap().step, WizardStep::ChooseProvider);
    state.cancel_wizard();
    assert!(state.wizard.is_none());
}

#[test]
fn provider_inference_and_address_rules() {
    assert_eq!(Provider::from_address("a@GMAIL.COM"), Provider::Google);
    assert_eq!(Provider::from_address("b@outlook.com"), Provider::Microsoft);
    assert_eq!(Provider::from_address("c@icloud.com"), Provider::ICloud);
    assert_eq!(Provider::from_address("d@fastmail.com"), Provider::Fastmail);
    assert_eq!(Provider::from_address("e@proton.me"), Provider::Proton);
    assert_eq!(Provider::from_address("f@example.org"), Provider::Other);
    assert!(valid_address("a@b.co"));
    assert!(!valid_address("a@b"));
    assert!(!valid_address("a b@c.co"));
    assert!(!valid_address("a@@b.co"));
    assert_eq!(
        account_name(Provider::Other, "first.last@example.org"),
        "First Last"
    );
    assert_eq!(account_name(Provider::Google, "any@example.org"), "Google");
}

struct TestHost {
    state: AccountsState,
    outbox: usize,
    drafts: usize,
    scanner: Vec<ScannerRow>,
}

impl TestHost {
    fn new(state: AccountsState) -> Self {
        Self {
            state,
            outbox: 0,
            drafts: 0,
            scanner: default_scanner_rows(),
        }
    }
}

impl AccountsHost for TestHost {
    fn accounts(&self) -> &AccountsState {
        &self.state
    }

    fn accounts_mut(&mut self) -> &mut AccountsState {
        &mut self.state
    }

    fn outbox_unsent(&self, _account_id: u64) -> usize {
        self.outbox
    }

    fn local_drafts(&self, _account_id: u64) -> usize {
        self.drafts
    }

    fn scanner_rows(&self) -> Vec<ScannerRow> {
        self.scanner.clone()
    }
}

fn manual_state(provider: Provider, address: &str) -> AccountsState {
    let mut state = AccountsState::demo();
    state.open_add_account(false);
    state.wizard_choose_provider(provider);
    state.wizard_mut().address = TextEdit::new(address);
    state.wizard_submit_address();
    state.wizard_advance_looking();
    state
}

fn google_sign_in_state(address: &str) -> AccountsState {
    let mut state = AccountsState::demo();
    state.open_add_account(false);
    state.wizard_choose_provider(Provider::Google);
    state.wizard_mut().address = TextEdit::new(address);
    state.wizard_submit_address();
    state.wizard_advance_looking();
    state
}

#[test]
fn account_page_fields_controls_and_callbacks_update_state() {
    let mut state = AccountsState::demo();
    assert!(state.set_account_name(1, "Office"));
    assert_eq!(state.accounts[0].name, "Office");
    assert_eq!(state.settings(1).unwrap().sender_name, "Office");
    assert!(!state.set_account_name(1, "   "));
    assert_eq!(state.message.as_deref(), Some("Enter a name."));
    state.settings_mut(1).unwrap().name_edit = TextEdit::new("Studio");
    assert!(state.apply_account_name_edit(1));
    assert_eq!(state.accounts[0].name, "Studio");

    assert_eq!(state.cycle_account_tone(1), Some(2));
    assert_eq!(state.accounts[0].tone, 2);
    assert_eq!(state.accounts[1].tone, 1);
    assert!(state.set_account_tone(1, 5));
    assert_eq!(state.accounts[0].tone, 5);

    let icon = state.cycle_account_icon(1).unwrap();
    assert_eq!(icon, "mail");
    assert_eq!(state.settings(1).unwrap().icon, "mail");
    assert_eq!(
        state.cycle_account_avatar(1),
        Some(Some("gravatar".to_string()))
    );
    assert_eq!(state.account_avatar_label(1), "Gravatar photo");
    assert_eq!(state.cycle_account_avatar(1), Some(Some("file".to_string())));
    assert_eq!(state.cycle_account_avatar(1), Some(None));
    assert!(state.set_account_avatar(1, Some("gravatar".into())));
    assert_eq!(state.settings(1).unwrap().icon, "");
    assert!(state.clear_account_avatar(1));

    assert!(state.set_sender_name(1, "Alex"));
    assert_eq!(state.settings(1).unwrap().sender_name, "Alex");
    assert!(state.add_alias(1, "alias@example.com", "Alias"));
    assert_eq!(state.aliases(1).len(), 1);
    assert!(!state.add_alias(1, "ALIAS@example.com", "Again"));
    assert_eq!(state.message.as_deref(), Some("That address is already in the list."));
    assert!(!state.add_alias(1, "you@example.com", "Own"));
    assert!(!state.add_alias(1, "not-an-address", "Bad"));
    state.settings_mut(1).unwrap().alias_address_edit = TextEdit::new("second@example.com");
    state.settings_mut(1).unwrap().alias_name_edit = TextEdit::new("Second");
    assert!(state.add_alias_from_edits(1));
    assert_eq!(state.aliases(1).len(), 2);
    assert!(state.remove_alias(1, "second@example.com"));
    assert_eq!(state.aliases(1).len(), 1);
    assert!(!state.remove_alias(1, "missing@example.com"));

    assert!(state.toggle_signature(1));
    assert!(state.signature(1).is_some());
    assert!(state.set_signature_switches(1, false, false));
    let signature = state.signature(1).unwrap();
    assert!(!signature.for_replies);
    assert!(!signature.above_quote);
    state.settings_mut(1).unwrap().signature_edit = TextEdit::new("Alex · Mailbox");
    assert!(state.apply_signature_edit(1));
    assert_eq!(state.signature(1).unwrap().text, "Alex · Mailbox");
    assert!(state.remove_signature(1));
    assert!(state.signature(1).is_none());

    assert!(state.set_unified_inbox(1, false));
    assert!(state.notification_summary(1).starts_with("Off"));
    assert!(state.toggle_unified_inbox(1));
    assert_eq!(state.notification_summary(1), "All mail · set in Notifications");
    assert!(state.set_archive_folder(1, Some("Archive")));
    assert_eq!(
        state.archive_choice(1),
        Some(&ArchiveChoice::Folder("Archive".into()))
    );
    assert_eq!(
        state.cycle_archive_folder(1),
        Some("Sent".to_string())
    );
    assert!(state.set_archive_folder(1, None));
    assert_eq!(state.archive_choice(1), Some(&ArchiveChoice::Automatic));

    assert_eq!(state.service_rows(1).len(), 3);
    assert_eq!(state.service_rows(1)[0].name, "Mail");
    assert_eq!(state.service_rows(1)[1].name, "Sending");
    assert_eq!(state.service_rows(1)[2].name, "Calendar");
    assert_eq!(state.service_rows(2)[0].state, ServiceState::Paused);
    assert!(state.service_rows(2)[0].detail.contains("paused"));

    state.open_notifications(1);
    assert_eq!(state.notifications_account, Some(1));
    state.open_signature_window(1, "you@example.com".into(), "Alex".into());
    assert_eq!(
        state.signature_request,
        Some(SignatureRequest {
            account_id: 1,
            address: "you@example.com".into(),
            name: "Alex".into(),
        })
    );
    state.open_url("https://example.com".into());
    assert_eq!(state.last_opened_url.as_deref(), Some("https://example.com"));
    state.copy_text("copied".into());
    assert_eq!(state.copied_text.as_deref(), Some("copied"));
    assert_eq!(state.copy_count, 1);
    assert!(matches!(
        state.last_account_change.as_ref(),
        Some((1, AccountChange::ArchiveChosen(_)))
    ));
}

#[test]
fn removal_counts_busy_state_outbox_and_details_use_host_data() {
    let mut host = TestHost::new(AccountsState::demo());
    host.outbox = 2;
    host.drafts = 1;
    assert_eq!(host.outbox_unsent(1), 2);
    assert_eq!(host.local_drafts(1), 1);
    let outbox = host.outbox_unsent(1);
    let drafts = host.local_drafts(1);
    assert!(host
        .accounts_mut()
        .request_remove_with_counts(1, outbox, drafts));
    assert_eq!(
        host.accounts().remove_details(),
        vec![
            "2 unsent messages in the Outbox will be deleted.".to_string(),
            "One draft that is only on this computer will be deleted.".to_string(),
        ]
    );
    assert!(host.accounts_mut().begin_remove());
    assert!(host.accounts().busy_removing());
    host.open_outbox();
    assert!(host.accounts().outbox_opened);
    host.accounts_mut().cancel_remove();
    assert_eq!(host.accounts().remove_confirm, None);
    assert!(!host.accounts().remove_busy);
    assert_eq!(host.accounts().remove_outbox, 0);

    assert!(host.accounts_mut().request_remove_with_counts(1, 1, 0));
    assert_eq!(
        host.accounts().remove_details(),
        vec!["1 unsent message in the Outbox will be deleted.".to_string()]
    );
    assert!(host.accounts_mut().confirm_remove());
    assert_eq!(host.accounts().accounts.len(), 1);
    assert!(host.accounts().settings(1).is_none());
    assert!(!host.accounts_mut().confirm_remove());
}

#[test]
fn provider_lookup_table_has_hosts_defaults_and_calendars() {
    let google = Provider::lookup_address("a@gmail.com");
    assert_eq!(google.provider, Provider::Google);
    assert_eq!(google.imap_host, "imap.gmail.com");
    assert_eq!(google.smtp_host, "smtp.gmail.com");
    assert_eq!(google.imap_security, Security::Tls);
    assert_eq!(google.smtp_security, Security::Tls);
    assert_eq!(google.calendar, CalendarKind::Gmail);
    assert_eq!(Provider::from_address("x@yahoo.co.uk"), Provider::Yahoo);
    assert_eq!(Provider::from_address("x@live.com"), Provider::Microsoft);
    assert_eq!(Provider::lookup_address("x@proton.me").calendar, CalendarKind::PasswordOnly);
    assert_eq!(Provider::lookup_address("x@example.org").provider, Provider::Other);
    let icloud = Provider::lookup_address("x@icloud.com");
    assert_eq!(icloud.smtp_security, Security::StartTls);
    assert_eq!(icloud.smtp_port, 587);
    assert_eq!(icloud.calendar, CalendarKind::CalDav);
}

#[test]
fn manual_wizard_has_username_password_separate_security_and_sent_folder() {
    let mut state = manual_state(Provider::Fastmail, "me@fastmail.com");
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImapSmtp);
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.username.text, "me@fastmail.com");
    assert_eq!(wizard.manual_password.text, "");
    assert_eq!(wizard.sent_folder.text, "Sent");
    assert_eq!(wizard.imap_security, Security::Tls);
    assert_eq!(wizard.smtp_security, Security::Tls);
    assert_eq!(wizard.imap_port.text, "993");
    assert_eq!(wizard.smtp_port.text, "465");

    state.wizard_toggle_imap_security();
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.imap_security, Security::StartTls);
    assert_eq!(wizard.imap_port.text, "143");
    assert_eq!(wizard.smtp_security, Security::Tls);
    assert_eq!(wizard.smtp_port.text, "465");
    state.wizard_toggle_smtp_security();
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.smtp_security, Security::StartTls);
    assert_eq!(wizard.smtp_port.text, "587");
    assert_eq!(wizard.security, Security::Tls);

    state.wizard_set_imap_security(Security::Tls);
    state.wizard_set_smtp_security(Security::Tls);
    state.wizard_mut().sent_folder = TextEdit::new("");
    state.wizard_submit_manual();
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter the sent-copy folder.")
    );
    state.wizard_mut().sent_folder = TextEdit::new("Sent");
    state.wizard_mut().username = TextEdit::new("  ");
    state.wizard_submit_manual();
    assert_eq!(
        state.wizard().unwrap().error.as_deref(),
        Some("Enter the user name.")
    );
    state.wizard_mut().username = TextEdit::new("me@fastmail.com");
    state.wizard_mut().manual_password = TextEdit::new("app-password");
    state.wizard_submit_manual();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
}

#[test]
fn browser_sign_in_states_have_url_copy_and_block_or_complete() {
    let mut state = google_sign_in_state("you@gmail.com");
    assert_eq!(state.wizard().unwrap().step, WizardStep::SignIn);
    assert_eq!(state.wizard().unwrap().browser, BrowserSignIn::Idle);
    assert!(state.wizard().unwrap().authorize_url().contains("you@gmail.com"));
    state.wizard_browser_open("https://accounts.google.com/test");
    assert_eq!(state.wizard().unwrap().browser, BrowserSignIn::Waiting);
    assert_eq!(
        state.wizard().unwrap().browser_url,
        "https://accounts.google.com/test"
    );
    assert!(state.wizard().unwrap().browser_message().contains("Finish the sign-in"));
    state.wizard_browser_cancel();
    assert_eq!(state.wizard().unwrap().browser, BrowserSignIn::Cancelled);
    assert!(!state.wizard_browser_complete());

    type Setter = fn(&mut AccountsState);
    let setters: Vec<(Setter, BrowserSignIn, &str)> = vec![
        (AccountsState::wizard_browser_denied, BrowserSignIn::Denied, "did not allow"),
        (
            AccountsState::wizard_browser_refused_admin,
            BrowserSignIn::RefusedAdmin,
            "administrator",
        ),
        (AccountsState::wizard_browser_partial, BrowserSignIn::Partial, "permissions"),
        (
            AccountsState::wizard_browser_wrong_account,
            BrowserSignIn::WrongAccount,
            "not you@gmail.com",
        ),
        (AccountsState::wizard_browser_duplicate, BrowserSignIn::Duplicate, "already in Mailbox"),
        (AccountsState::wizard_browser_timed_out, BrowserSignIn::TimedOut, "timed out"),
        (AccountsState::wizard_browser_offline, BrowserSignIn::Offline, "offline"),
        (AccountsState::wizard_browser_failed, BrowserSignIn::Failed, "could not finish"),
    ];
    for (set, key, needle) in setters {
        set(&mut state);
        assert_eq!(state.wizard().unwrap().browser, key);
        assert!(key.is_error());
        let message = state.wizard().unwrap().browser_message();
        assert!(message.contains(needle), "{message}");
        assert_eq!(state.wizard().unwrap().error.as_deref(), Some(message.as_str()));
        state.wizard_submit_sign_in();
        assert_eq!(state.wizard().unwrap().step, WizardStep::SignIn);
    }
    state.wizard_browser_retry();
    assert_eq!(state.wizard().unwrap().browser, BrowserSignIn::Idle);
    assert!(state.wizard_browser_complete());
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
}

#[test]
fn proton_bridge_certificate_trust_decline_and_open_actions() {
    let mut state = manual_state(Provider::Proton, "me@proton.me");
    assert_eq!(state.wizard().unwrap().step, WizardStep::SignIn);
    assert!(!state.wizard_trust_bridge());
    assert!(!state.wizard_decline_bridge());
    state.wizard_set_bridge_certificate("127.0.0.1", "AA:BB:CC", "2026-01-01", "2027-01-01");
    state.wizard_mut().sign_in_text = TextEdit::new("bridge-pass");
    state.wizard_submit_sign_in();
    assert_eq!(state.wizard().unwrap().step, WizardStep::SignIn);
    assert!(
        state
            .wizard()
            .unwrap()
            .error
            .as_deref()
            .unwrap()
            .contains("Trust the new Proton Mail Bridge certificate")
    );
    assert!(state.wizard_trust_bridge());
    assert!(state.wizard().unwrap().bridge_trusted);
    assert!(state.wizard_decline_bridge());
    assert!(state.wizard().unwrap().bridge_declined);
    assert!(state.wizard_trust_bridge());
    state.wizard_open_bridge();
    assert!(state.wizard().unwrap().bridge_opened);
    state.open_bridge();
    assert!(state.bridge_opened);
    state.wizard_submit_sign_in();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    assert_eq!(state.accounts.last().unwrap().provider, Provider::Proton);
}

#[test]
fn calendar_discovery_steps_validate_and_connect_each_kind() {
    let mut state = google_sign_in_state("you@gmail.com");
    state.wizard_submit_sign_in();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    state.wizard_open_calendar();
    assert_eq!(state.wizard().unwrap().step, WizardStep::Calendar);
    assert_eq!(state.wizard().unwrap().calendar_kind, CalendarKind::Gmail);
    assert!(state.wizard().unwrap().calendar_copy().0.contains("Gmail"));
    assert!(state.wizard_calendar_submit());
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
    let added = state.wizard().unwrap().added_id.unwrap();
    assert_eq!(state.settings(added).unwrap().calendar_count, 1);

    // CalDAV, on another host, connect and password-only states.
    let mut state = manual_state(Provider::Fastmail, "me@fastmail.com");
    state.wizard_mut().manual_password = TextEdit::new("pass");
    state.wizard_submit_manual();
    state.wizard_open_calendar();
    assert_eq!(state.wizard().unwrap().calendar_kind, CalendarKind::CalDav);
    state.wizard_mut().calendar_host = TextEdit::new("");
    assert!(!state.wizard_calendar_submit());
    assert_eq!(
        state.wizard().unwrap().calendar_error.as_deref(),
        Some("Enter the calendar server name.")
    );
    state.wizard_mut().calendar_host = TextEdit::new("bad host");
    assert!(!state.wizard_calendar_submit());
    assert_eq!(
        state.wizard().unwrap().calendar_error.as_deref(),
        Some("Enter a valid calendar server name.")
    );
    state.wizard_mut().calendar_host = TextEdit::new("caldav.example.com");
    assert!(state.wizard_calendar_submit());
    assert!(state.wizard().unwrap().calendar_connected);

    state.wizard_open_calendar();
    state.wizard_calendar_set_kind(CalendarKind::OtherHost);
    state.wizard_mut().calendar_url = TextEdit::new("not a url");
    assert!(!state.wizard_calendar_submit());
    assert_eq!(
        state.wizard().unwrap().calendar_error.as_deref(),
        Some("Enter a valid calendar address.")
    );
    state.wizard_mut().calendar_url = TextEdit::new("https://calendar.example.com/dav");
    assert!(state.wizard_calendar_submit());

    state.wizard_open_calendar();
    state.wizard_calendar_set_kind(CalendarKind::Connect);
    state.wizard_mut().calendar_url = TextEdit::new("https://calendar.example.com/dav");
    assert!(!state.wizard_calendar_submit());
    assert_eq!(
        state.wizard().unwrap().calendar_error.as_deref(),
        Some("Enter the calendar password.")
    );
    state.wizard_mut().calendar_password = TextEdit::new("cal-pass");
    assert!(state.wizard_calendar_submit());

    state.wizard_open_calendar();
    state.wizard_calendar_set_kind(CalendarKind::PasswordOnly);
    assert!(!state.wizard_calendar_submit());
    state.wizard_mut().calendar_password = TextEdit::new("cal-pass");
    assert!(state.wizard_calendar_submit());

    state.wizard_open_calendar();
    state.wizard_calendar_skip();
    assert!(state.wizard().unwrap().calendar_skipped);
    assert_eq!(state.wizard().unwrap().step, WizardStep::Success);
}

#[test]
fn scanner_rows_are_host_backed_and_import_buttons_select_rows() {
    let mut host = TestHost::new(AccountsState::demo());
    assert_eq!(host.scanner_rows().len(), 2);
    assert_eq!(host.scanner_rows()[0].app, "Thunderbird");
    assert_eq!(host.scanner_rows()[0].profile_count, 2);
    assert_eq!(host.scanner_rows()[0].status, ScannerStatus::Found);
    assert_eq!(host.scanner_rows()[1].app, "Geary");
    assert_eq!(ScannerStatus::Offline.label(), "Offline");

    host.scanner = vec![
        ScannerRow {
            key: "mutt".into(),
            app: "Mutt".into(),
            profile_count: 1,
            status: ScannerStatus::Found,
            imports: vec![ImportRow {
                key: "mutt/0".into(),
                app: "Mutt".into(),
                address: "mutt@example.com".into(),
                kind: Provider::Other,
                addable: true,
                checked: false,
            }],
        },
        ScannerRow {
            key: "broken".into(),
            app: "Broken".into(),
            profile_count: 0,
            status: ScannerStatus::Offline,
            imports: vec![],
        },
    ];
    let rows = host.scanner_rows();
    host.accounts_mut().set_scanner_rows(rows);
    host.accounts_mut().open_add_account(false);
    host.accounts_mut().wizard_open_import();
    assert_eq!(host.accounts().wizard().unwrap().step, WizardStep::ImportChoose);
    let wizard = host.accounts().wizard().unwrap();
    assert_eq!(wizard.imports.len(), 1);
    assert_eq!(wizard.imports[0].key, "mutt/0");
    assert!(wizard.imports[0].checked);
    assert!(!host.accounts_mut().wizard_import_scanner_app(1));
    assert!(
        host.accounts()
            .wizard()
            .unwrap()
            .error
            .as_deref()
            .unwrap()
            .contains("offline")
    );
    assert!(host.accounts_mut().wizard_import_scanner_app(0));
    assert_eq!(
        host.accounts().wizard().unwrap().step,
        WizardStep::ImportSignIn
    );
    assert_eq!(
        host.accounts()
            .wizard()
            .unwrap()
            .current_import()
            .unwrap()
            .app,
        "Mutt"
    );
}

#[test]
fn agent_detail_access_activity_keys_connection_and_removal() {
    let mut state = AccountsState::demo();
    assert_eq!(state.agent_cell_for(2, "flags", "1"), CellState::Off);
    assert!(state.open_agent(2));
    assert_eq!(state.agents_view, AgentsView::Agent);
    assert_eq!(state.agent_cell("flags", "1"), CellState::Off);
    state.toggle_agent_cell(2, "flags", "1");
    assert_eq!(state.agent_cell_for(2, "flags", "1"), CellState::On);
    assert_eq!(state.agent_cell_for(1, "flags", "1"), CellState::On);
    assert!(state.open_agent(1));
    assert_eq!(state.agent_activity(1).len(), 6);
    assert!(state.agent_activity(1)[0].undoable);
    assert!(state.undo_agent_activity(1, 11));
    assert_eq!(state.agent_activity(1)[0].undone, true);
    assert!(!state.undo_agent_activity(1, 11));
    assert_eq!(
        state.open_agent_activity(1, 13).as_deref(),
        Some("drf_101")
    );
    assert_eq!(state.last_activity_opened.as_deref(), Some("drf_101"));
    assert!(state.show_all_agent_activity(1));
    assert!(state.agent_details.get(&1).unwrap().all_activity);

    let key = state.generate_agent_key(1).unwrap();
    assert!(key.starts_with("mbx_1_"));
    assert_eq!(state.agents_view, AgentsView::Command);
    let command = state.agent_command().unwrap();
    assert_eq!(command.kind, "claude");
    assert!(command.display_text().contains("--key"));
    state.close_agent_command();
    assert_eq!(state.agents_view, AgentsView::Overview);

    assert!(state.open_agent(2));
    let key = state.generate_agent_key(2).unwrap();
    assert!(key.starts_with("mbx_2_"));
    assert!(state.agent_command_waiting());
    assert!(state.mark_agent_connected(2, true));
    assert!(!state.agent_command_waiting());
    assert!(state.agent_command().unwrap().display_text().contains("codex"));
    state.close_agent_command();

    assert!(state.open_agent(2));
    assert!(state.request_remove_agent(2));
    assert_eq!(state.agent_remove_confirm, Some(2));
    state.cancel_remove_agent();
    assert_eq!(state.agent_remove_confirm, None);
    assert!(state.request_remove_agent(2));
    assert!(state.confirm_remove_agent());
    assert_eq!(state.ai.agents.len(), 1);
    assert_eq!(state.agents_view, AgentsView::Overview);
    assert!(!state.agent_details.contains_key(&2));
}

#[test]
fn agent_connect_flow_creates_key_command_and_mcp_json() {
    let mut state = AccountsState::demo();
    state.open_agent_connect();
    assert_eq!(state.agents_view, AgentsView::Connect);
    assert_eq!(state.agent_connect_kind, "claude");
    assert_eq!(state.agent_connect_display_name(), "Claude Code");
    assert_eq!(state.agent_connect_cell("read", "1"), CellState::On);
    assert_eq!(state.agent_connect_cell("flags", "1"), CellState::Off);
    state.toggle_agent_connect_cell("flags", "1");
    assert_eq!(state.agent_connect_cell("flags", "1"), CellState::On);
    state.choose_agent_connect_preset("read");
    assert_eq!(state.agent_connect_cell("flags", "1"), CellState::Off);

    assert!(state.set_agent_connect_kind("other"));
    state.agent_connect_name = TextEdit::new("My Agent");
    assert_eq!(state.agent_connect_display_name(), "My Agent");
    let before = state.ai.agents.len();
    let id = state.submit_agent_connect().unwrap();
    assert_eq!(state.ai.agents.len(), before + 1);
    assert_eq!(state.ai.agents.last().unwrap().name, "My Agent");
    assert!(!state.ai.agents.last().unwrap().connected);
    assert_eq!(state.agents_view, AgentsView::Command);
    let info = state.agent_command().unwrap().clone();
    assert_eq!(info.agent_id, id);
    assert_eq!(info.kind, "other");
    assert!(info.json().contains("\"mcpServers\""));
    assert!(info.display_text().starts_with('{'));
    assert!(state.toggle_agent_command_one());
    assert!(state.agent_command().unwrap().display_text().starts_with("mailbox mcp"));
    state.copy_text(info.display_text());
    assert_eq!(state.copied_text.as_deref(), Some(info.display_text().as_str()));

    state.open_agent_connect();
    assert!(state.set_agent_connect_kind("other"));
    state.agent_connect_name = TextEdit::new("");
    assert!(state.submit_agent_connect().is_none());
    state.close_agent_connect();
    assert_eq!(state.agents_view, AgentsView::Overview);
}

#[test]
fn ai_page_lookup_models_command_validation_and_agent_allow() {
    let mut state = AccountsState::demo();
    state.begin_ai_lookup();
    assert!(state.ai.looking);
    assert!(!state.ai.looked);
    state.finish_ai_lookup(vec![
        Backend {
            id: "codex".into(),
            name: "Codex".into(),
            state: BackendState::SignedOut,
            version: "0.42.0".into(),
            sign_in: "codex login".into(),
            install: "https://example.com/codex".into(),
        },
        Backend {
            id: "claude".into(),
            name: "Claude Code".into(),
            state: BackendState::Ready,
            version: "1.2.0".into(),
            sign_in: "claude".into(),
            install: "https://example.com/claude".into(),
        },
    ]);
    assert!(!state.ai.looking);
    assert!(state.ai.looked);
    assert_eq!(state.ai.effective_backend().unwrap().id, "claude");
    state.select_backend("codex");
    assert_eq!(state.ai.effective_backend().unwrap().id, "codex");
    state.begin_models_loading();
    assert!(state.ai.models_loading);
    state.finish_models_loading(vec![
        ModelOption {
            id: "gpt-5".into(),
            name: "GPT-5".into(),
        },
        ModelOption {
            id: "o4".into(),
            name: "o4".into(),
        },
    ]);
    assert!(!state.ai.models_loading);
    state.select_model("o4");
    assert_eq!(state.selected_model().unwrap().name, "o4");
    assert_eq!(state.ai.model, "o4");

    assert_eq!(state.validate_ai_command(), CommandStatus::Empty);
    state.set_ai_command("codex --model o4");
    assert_eq!(state.ai.command_status, CommandStatus::Typing);
    assert_eq!(state.validate_ai_command(), CommandStatus::Valid);
    assert_eq!(state.validate_ai_command().tone_key(), "ok");
    state.set_ai_command("codex \"unclosed");
    assert!(matches!(state.validate_ai_command(), CommandStatus::Invalid(message) if message.contains("quotes")));
    state.set_ai_command("unknown-program");
    assert!(matches!(state.validate_ai_command(), CommandStatus::Invalid(message) if message.contains("does not answer")));
    let url = state.open_backend_install("codex").unwrap();
    assert_eq!(url, "https://example.com/codex");
    assert_eq!(
        state.last_opened_url.as_deref(),
        Some("https://example.com/codex")
    );
    state.open_url("https://example.com/help".into());
    assert_eq!(
        state.last_opened_url.as_deref(),
        Some("https://example.com/help")
    );

    assert!(state.ai.enabled);
    assert!(state.ai.agents_allowed);
    assert_eq!(state.ai.agent_status_label(&state.ai.agents[0]), "Connected");
    state.set_agents_allowed(false);
    assert_eq!(state.ai.agent_status_label(&state.ai.agents[0]), "Paused");
    assert!(state.toggle_agents_allowed());
    assert_eq!(state.ai.agent_status_label(&state.ai.agents[0]), "Connected");
    state.toggle_agent_command_one();
    assert!(!state.toggle_agent_command_one());
    state.set_ai_command("");
    assert_eq!(state.validate_ai_command(), CommandStatus::Empty);
}

#[test]
fn agent_connect_kinds_and_command_defaults_are_complete() {
    assert_eq!(AGENT_KINDS.len(), 5);
    assert_eq!(ACCOUNT_ICONS.len(), 7);
    let info = AgentCommandInfo {
        agent_id: 9,
        name: "Other".into(),
        kind: "other".into(),
        key: "mbx_9_1".into(),
        one_command: false,
    };
    assert!(info.json().contains("mbx_9_1"));
    assert_eq!(info.plain(), "mailbox mcp --key mbx_9_1");
}

#[test]
fn installed_scan_rows_fill_the_import_flow_and_targets() {
    use mailbox_migrate::{AccountKind, App, FoundAccount, FoundApp, Install, Server, SignIn};

    let server = |host: &str, port: u16| Server {
        host: host.into(),
        port,
        security: Some(mailbox_core::contract::model::Security::Tls),
        user: "ana@example.com".into(),
    };
    let found = FoundAccount {
        address: "ana@example.com".into(),
        display_name: Some("Ana Lima".into()),
        label: "Work".into(),
        kind: AccountKind::Imap {
            imap: server("imap.example.com", 993),
            smtp: Some(server("smtp.example.com", 465)),
        },
        sign_in: SignIn::Password,
        other_addresses: Vec::new(),
    };
    let apps = vec![FoundApp {
        app: App {
            id: "claws",
            name: "Claws Mail",
        },
        install: Install::Native,
        profile: "/home/ana/.claws-mail".into(),
        profile_name: String::new(),
        accounts: vec![found],
        problems: Vec::new(),
    }];
    let scan = super::import::map_scan(&apps, &[]);

    let mut state = AccountsState::new(vec![]);
    state.real = true;
    state.scanner_rows.clear();
    state.open_add_account(false);
    state.wizard_open_import();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImportChoose);
    assert!(state.wizard().unwrap().imports.is_empty());

    state.install_scan(scan);
    let wizard = state.wizard().unwrap();
    assert_eq!(wizard.imports.len(), 1);
    assert_eq!(wizard.imports[0].key, "claws/0");
    assert!(wizard.imports[0].checked);
    assert_eq!(state.scanner_rows.len(), 1);
    assert_eq!(state.scanner_rows[0].app, "Claws Mail");
    assert!(state.import_targets.contains_key("claws/0"));

    state.wizard_submit_import();
    assert_eq!(state.wizard().unwrap().step, WizardStep::ImportSignIn);
    assert_eq!(
        state.wizard().unwrap().current_import().unwrap().address,
        "ana@example.com"
    );
}
