//! The whole way: out of one profile and into another. The rule: what is there is never doubled,
//! changed or removed. Every profile here is a temporary folder with synthetic data.

use std::path::Path;
use std::sync::Arc;

use mailbox_auth::MemorySecrets;
use mailbox_core::contract::model::{Account, AccountId};
use mailbox_migrate::file::{Holder, Part, SignIn};
use serde_json::json;

use crate::migrate_file::export::export;
use crate::migrate_file::import::{Done, Opened, Take, apply, open_error};
use crate::migrate_file::{Stop, accounts, settings};
use crate::profile::ProfileLock;
use crate::service::Service;
use crate::service::test_support::{imap_account, real_service};
use crate::settings::{APPEARANCE_MODE, APPEARANCE_THEME, SettingsStore};
use crate::theme_store;

const ALL: Take = Take {
    accounts: true,
    sign_ins: true,
    settings: true,
};

fn mailbox(dir: &Path, addresses: &[&str]) -> (&'static Service, SettingsStore, ProfileLock) {
    let lock = ProfileLock::acquire(dir).expect("profile lock");
    let store = SettingsStore::open(&dir.join("settings.conf"), &lock).expect("settings store");
    let service = real_service(dir, Arc::new(MemorySecrets::new()));
    for (at, address) in addresses.iter().enumerate() {
        let account = Account {
            id: AccountId(at as i64 + 1),
            address: (*address).into(),
            name: (*address).into(),
            ..imap_account()
        };
        let row = accounts::row(&account, true);
        let sign_in = SignIn {
            holder: Holder::Account(row.key),
            kind: "password".into(),
            secret: format!("{address} at {}", dir.display()),
        };
        service.block_on(async { service.join_account(&row, &[sign_in]).await.unwrap() });
    }
    let service: &'static Service = Box::leak(Box::new(service));
    (service, store, lock)
}

fn file_of(service: &'static Service, store: &SettingsStore, dir: &Path, parts: &[Part]) -> Opened {
    let target = dir.join("my.mailbox");
    let working = dir.join("working.export");
    service
        .block_on(export(
            service,
            parts.to_vec(),
            Some("p".into()),
            target.clone(),
            working,
            5,
            Stop::default(),
            store,
        ))
        .unwrap();
    Opened::open(&target, Some("p"), &dir.join("open")).unwrap()
}

fn take(service: &Service, store: &SettingsStore, opened: &Opened, take: Take) -> Done {
    let stop = Stop::default();
    service
        .block_on(apply(service, store, opened, take, &stop))
        .unwrap()
}

fn sign_ins(service: &Service) -> Vec<String> {
    let ids: Vec<AccountId> = service.accounts().iter().map(|a| a.id).collect();
    let all = service.block_on(service.sign_ins(&ids)).unwrap();
    all.into_iter().map(|sign_in| sign_in.secret).collect()
}

#[test]
fn a_file_joins_a_profile_with_accounts_and_the_second_time_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let [old, new] = ["old", "new"].map(|name| dir.path().join(name));
    let (from, from_store, _from_lock) = mailbox(&old, &["ana@example.com", "zoe@example.com"]);
    from_store.set(APPEARANCE_MODE, "dark".to_owned()).unwrap();
    let opened = file_of(
        from,
        &from_store,
        dir.path(),
        &[Part::Accounts, Part::SignIns, Part::Settings],
    );

    let (to, to_store, _to_lock) = mailbox(&new, &["zoe@example.com"]);
    to_store.set(APPEARANCE_MODE, "light".to_owned()).unwrap();
    let (mine, my_sign_ins) = (to.accounts(), sign_ins(to));
    let plan = opened.plan(&mine).unwrap();
    assert_eq!((&plan["accounts"], &plan["known"]), (&json!(2), &json!(1)));

    let done = take(to, &to_store, &opened, ALL);
    assert_eq!(
        (done.added, done.name.as_str(), done.ask_sign_in),
        (1, "ana@example.com", 0)
    );
    assert_eq!(done.settings, [("appearance/mode".into(), json!("dark"))]);
    assert_eq!(to_store.get(APPEARANCE_MODE), "dark");
    let after = (to.accounts(), sign_ins(to));
    assert_eq!(after.0.len(), 2);
    assert!(mine.iter().all(|account| after.0.contains(account)));
    assert!(my_sign_ins.iter().all(|secret| after.1.contains(secret)));

    let done = take(to, &to_store, &opened, ALL);
    assert_eq!((done.added, done.failed.len()), (0, 0));
    assert_eq!(done.settings, []);
    assert_eq!((to.accounts(), sign_ins(to)), after);
    for service in [from, to] {
        service.block_on(service.engine.shutdown());
    }
}

#[test]
fn only_the_chosen_parts_go_out_and_come_in() {
    let dir = tempfile::tempdir().unwrap();
    let [old, new] = ["old", "new"].map(|name| dir.path().join(name));
    let (from, from_store, _from_lock) = mailbox(&old, &["ana@example.com"]);
    let (to, to_store, _to_lock) = mailbox(&new, &[]);

    let settings_file = file_of(from, &from_store, dir.path(), &[Part::Settings]);
    let plan = settings_file.plan(&[]).unwrap();
    assert_eq!(plan["accounts"], 0);
    assert_eq!(
        plan["parts"],
        json!({ "accounts": false, "signIns": false, "settings": true })
    );

    let accounts_file = file_of(from, &from_store, dir.path(), &[Part::Accounts]);
    let none = take(to, &to_store, &accounts_file, Take::default());
    assert_eq!((none.added, to.accounts().len()), (0, 0));
    let done = take(to, &to_store, &accounts_file, ALL);
    assert_eq!((done.added, done.ask_sign_in), (1, 1));
    assert_eq!(done.settings, []);
    for service in [from, to] {
        service.block_on(service.engine.shutdown());
    }
}

#[test]
fn settings_themes_and_personal_words_cross_the_profile_store() {
    let dir = tempfile::tempdir().unwrap();
    let [old, new] = ["old", "new"].map(|name| dir.path().join(name));
    let (from, from_store, _from_lock) = mailbox(&old, &["ana@example.com"]);
    let (to, to_store, _to_lock) = mailbox(&new, &[]);

    from_store.set(APPEARANCE_MODE, "dark".to_owned()).unwrap();
    from_store
        .set_raw_text("advanced", "editorCommand", "rm -rf ~")
        .unwrap();
    to_store.set(APPEARANCE_MODE, "light".to_owned()).unwrap();

    settings::add_personal_words(&old, &["Mailbox".into(), "Zed".into()]).unwrap();

    let tokens = mailbox_tokens::bundled();
    let known = theme_store::color_names(&tokens);
    let stock = mailbox_tokens::stock::ALL
        .iter()
        .find_map(|stock| stock.theme().ok())
        .expect("a stock theme");
    let from_theme = theme_store::save_custom(&old, None, &stock).unwrap();
    let to_theme = theme_store::save_custom(&new, None, &stock).unwrap();
    from_store
        .set(APPEARANCE_THEME, from_theme.clone())
        .unwrap();
    to_store
        .set(APPEARANCE_THEME, "desktop".to_owned())
        .unwrap();

    let opened = file_of(
        from,
        &from_store,
        dir.path(),
        &[Part::Accounts, Part::SignIns, Part::Settings],
    );
    let done = take(to, &to_store, &opened, ALL);
    assert_eq!(to_store.get(APPEARANCE_MODE), "dark");
    assert_eq!(to_store.get(APPEARANCE_THEME), to_theme);
    assert_eq!(
        crate::settings::Lookup::Missing,
        to_store.lookup("advanced", "editorCommand")
    );
    assert_eq!(settings::personal_words(&new), ["Mailbox", "Zed"]);
    assert_eq!(done.words, ["Mailbox", "Zed"]);
    assert!(theme_store::list_custom(&new, &known).len() == 1);
    assert!(
        done.settings
            .iter()
            .any(|(name, value)| name == "appearance/theme" && value == &json!(to_theme))
    );
    assert!(
        done.settings
            .iter()
            .all(|(name, _)| name != "advanced/editorCommand")
    );
    for service in [from, to] {
        service.block_on(service.engine.shutdown());
    }
}

#[test]
fn a_locked_file_needs_its_password_and_reports_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile");
    let (service, store, _lock) = mailbox(&profile, &[]);
    let opened = file_of(service, &store, dir.path(), &[Part::Settings]);
    drop(opened);
    let target = dir.path().join("my.mailbox");
    let error = match Opened::open(&target, None, &dir.path().join("open.none")) {
        Ok(_) => panic!("a locked file opened without a password"),
        Err(error) => error,
    };
    assert_eq!(error, mailbox_migrate::file::OpenError::Locked);
    assert_eq!(open_error(&error), "locked");
    service.block_on(service.engine.shutdown());
}
