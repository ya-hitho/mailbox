//! Brings a Mailbox file in: what the page shows of it before the person chooses, and the
//! import into the profile.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use mailbox_core::contract::model::Account;
use mailbox_migrate::file::{AccountRow, Archive, OpenError, Part, SignIn};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::migrate_file::{Failed, Remap, Stop, accounts, blocking, settings};
use crate::service::{Joined, Service};
use crate::settings::SettingsStore;
use crate::theme_store;

/// An open file.
#[derive(Clone)]
pub struct Opened {
    archive: Arc<Mutex<Archive>>,
    rows: Arc<Vec<AccountRow>>,
    sign_ins: Arc<Vec<SignIn>>,
}

/// What the person takes from the file.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Take {
    pub accounts: bool,
    pub sign_ins: bool,
    pub settings: bool,
}

/// What came in.
#[derive(Debug, Default)]
pub struct Done {
    pub added: usize,
    /// The name of the first new account here.
    pub name: String,
    /// New accounts that ask for a sign-in.
    pub ask_sign_in: usize,
    /// The addresses of accounts that did not come in, with the reason.
    pub failed: Vec<(String, String)>,
    /// The settings that changed: "category/key" and the value. The import already wrote them to
    /// the settings store.
    pub settings: Vec<(String, Value)>,
    /// Words for the spell checker. The import already added them to the profile's word list.
    pub words: Vec<String>,
    /// The booking key that came in: the booking page starts with it.
    pub booking: Option<String>,
}

impl Done {
    pub fn json(&self) -> Value {
        let settings: Map<String, Value> = self.settings.iter().cloned().collect();
        json!({
            "added": self.added,
            "name": self.name,
            "askSignIn": self.ask_sign_in,
            "failed": self.failed.iter().map(|(address, _)| address).collect::<Vec<_>>(),
            "why": self.failed.first().map_or("", |(_, why)| why),
            "settings": settings,
            "words": self.words,
        })
    }
}

/// The page for an error of [`Opened::open`].
pub fn open_error(error: &OpenError) -> &'static str {
    match error {
        OpenError::Locked => "locked",
        OpenError::WrongPassword => "wrong",
        OpenError::Newer => "newer",
        OpenError::NoRoom => "full",
        OpenError::Damaged => "damaged",
        OpenError::Io(_) => "unreadable",
    }
}

impl Opened {
    /// Opens and checks the whole file. Blocks.
    pub fn open(
        path: &Path,
        password: Option<&str>,
        working: &Path,
    ) -> std::result::Result<Self, OpenError> {
        let archive = Archive::open(path, password, working)?;
        let rows = archive.accounts()?;
        let sign_ins = archive.sign_ins()?;
        Ok(Self {
            archive: Arc::new(Mutex::new(archive)),
            rows: Arc::new(rows),
            sign_ins: Arc::new(sign_ins),
        })
    }

    /// What is in the file, next to the accounts `here`.
    pub fn plan(&self, here: &[Account]) -> mailbox_migrate::file::Result<Value> {
        let archive = self.archive.lock().unwrap();
        let has = |part| archive.about().parts.contains(&part);
        let usable = || self.rows.iter().filter(|row| accounts::usable(row));
        let known = usable()
            .filter(|row| accounts::here(row, here).is_some())
            .count();
        Ok(json!({
            "exportedAt": archive.about().exported_at,
            "parts": {
                "accounts": has(Part::Accounts) && usable().next().is_some(),
                "signIns": !self.sign_ins.is_empty(),
                "settings": has(Part::Settings),
            },
            "accounts": usable().count(),
            "known": known,
        }))
    }
}

/// Takes `take` from the file. The accounts here are matched, never doubled or changed. The
/// settings and the themes join the profile's store and theme folder, and personal words are
/// added to the profile's word list.
pub async fn apply(
    service: &Service,
    store: &SettingsStore,
    opened: &Opened,
    take: Take,
    stop: &Stop,
) -> Result<Done, Failed> {
    let mut done = Done::default();
    let none = Vec::new();
    let sign_ins = if take.sign_ins {
        &*opened.sign_ins
    } else {
        &none
    };
    let mut remap = Remap::new();
    for row in opened.rows.iter() {
        if stop.is_stopped() {
            return Err(Failed::Stopped);
        }
        if !take.accounts {
            if let Some(account) = accounts::here(row, &service.accounts()) {
                remap.insert(row.key, account.id);
            }
            continue;
        }
        match service.join_account(row, sign_ins).await {
            Ok(joined) => {
                remap.insert(row.key, joined.id());
                if let Joined::Added(id) = joined {
                    if done.added == 0 {
                        done.name = service.account(id).map_or_else(String::new, |a| a.name);
                    }
                    done.added += 1;
                    let signed_in = sign_ins.iter().any(|sign_in| {
                        sign_in.holder == mailbox_migrate::file::Holder::Account(row.key)
                    });
                    done.ask_sign_in += usize::from(!signed_in);
                }
            }
            Err(error) => {
                log::warn!("an account of the file did not come in: {error}");
                done.failed.push((row.address.clone(), error.to_string()));
            }
        }
    }
    if take.sign_ins {
        match service.join_booking(sign_ins).await {
            Ok(came) => done.booking = came,
            Err(error) => log::warn!("the booking key of the file did not come in: {error}"),
        }
    }
    if stop.is_stopped() {
        return Err(Failed::Stopped);
    }
    if take.settings {
        let (archive, map, all) = (opened.archive.clone(), remap, service.accounts());
        let (store, home) = (store.clone(), settings::profile_home(store));
        (done.settings, done.words) = blocking(move || {
            let archive = archive.lock().unwrap();
            let file = archive.settings()?;
            let themes = join_themes(&archive.themes()?, &home);
            let words = file
                .iter()
                .find(|(name, _)| name == settings::WORDS)
                .map(|(_, value)| settings::words(value))
                .unwrap_or_default();
            let here =
                settings::snapshot(&store).map_err(|error| Failed::Error(error.to_string()))?;
            let writes = settings::merged(&file, &here, &map, &all, &themes);
            settings::write(&store, &writes).map_err(|error| Failed::Error(error.to_string()))?;
            if !words.is_empty() {
                if let Err(error) = settings::add_personal_words(&home, &words) {
                    log::warn!("the personal words of the file were not saved: {error}");
                }
            }
            Ok::<_, Failed>((writes, words))
        })
        .await?;
    }
    Ok(done)
}

/// Saves the themes that are not here, and gives each theme of the file its id here. A theme
/// here is never written over: another one with its id gets a new id.
fn join_themes(list: &[(String, String)], home: &Path) -> HashMap<String, String> {
    let known = theme_store::color_names(&mailbox_tokens::bundled());
    let mine: Vec<(String, String)> = theme_store::list_custom(home, &known)
        .into_iter()
        .filter_map(|theme| {
            let text = theme_store::theme_text(home, &theme.id).ok()?;
            Some((theme.id, plain(&text, &known)?))
        })
        .collect();
    let mut ids = HashMap::new();
    for (id, text) in list {
        let Ok(theme) = theme_store::read_text(text, &known) else {
            continue;
        };
        let same = Some(theme.to_json());
        let known_here = mine
            .iter()
            .find(|(_, stored)| Some(stored) == same.as_ref());
        let here = match known_here {
            Some((here, _)) => Ok(here.clone()),
            None => theme_store::save_custom(home, None, &theme),
        };
        match here {
            Ok(here) => {
                ids.insert(id.clone(), here);
            }
            Err(_) => log::warn!("a theme of the file was not saved"),
        }
    }
    ids
}

/// A theme file in one form, so that two files with one theme are equal.
fn plain(text: &str, known: &[String]) -> Option<String> {
    theme_store::read_text(text, known)
        .ok()
        .map(|theme| theme.to_json())
}
