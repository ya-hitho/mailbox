//! The settings that go in a Mailbox file, and how the ones in a file join the ones here.
//!
//! The key list, validation and merge rules live in [`crate::settings::file_keys`]. This module
//! adapts them to the toolkit-free [`SettingsStore`], the profile's theme files and the
//! personal word list.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use mailbox_core::contract::model::Account;
use serde_json::{Map, Value};

use crate::migrate_file::Remap;
use crate::settings::file_keys;
use crate::settings::{ImportExportSettings, SettingsError, SettingsStore};

pub use crate::settings::file_keys::{
    KEYS, Kind, WORDS, contains, domains, key_names, setting_keys_json, taken, validate_value,
    words,
};

/// The person's own dictionary words, in the profile folder.
const WORDS_FILE: &str = "spelling-words.txt";

/// The settings to write here so that the ones of a file join them: one value replaces the one
/// here, and a list gets what it does not have. `remap` gives a file account its account here,
/// and `themes` gives a file theme its id here.
pub fn merged(
    file: &[(String, Value)],
    here: &Map<String, Value>,
    remap: &Remap,
    accounts: &[Account],
    themes: &HashMap<String, String>,
) -> Vec<(String, Value)> {
    let remap: HashMap<i64, i64> = remap
        .iter()
        .map(|(key, account)| (*key, account.0))
        .collect();
    let accounts: Vec<(i64, String)> = accounts
        .iter()
        .map(|account| (account.id.0, account.address.clone()))
        .collect();
    file_keys::merged(file, here, &remap, &accounts, themes)
}

/// The folder that holds the settings store's file. The profile's settings file is
/// `<home>/settings.conf`, and the theme files and personal words sit next to it.
pub fn profile_home(store: &SettingsStore) -> PathBuf {
    store
        .path()
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Every moved setting now, by "category/key", including null for unset ones.
pub fn snapshot(store: &SettingsStore) -> Result<Map<String, Value>, SettingsError> {
    let all = ImportExportSettings::new(store.clone()).all()?;
    Ok(all.as_object().cloned().unwrap_or_default())
}

/// The valid, non-null moved settings of the store, ready for the export file.
pub fn export_values(store: &SettingsStore) -> Result<Vec<(String, Value)>, SettingsError> {
    let settings = snapshot(store)?;
    Ok(taken(
        settings.iter().map(|(name, value)| (name.as_str(), value)),
    ))
}

/// Writes the settings that an import merged into the store, with origin `Import`.
pub fn write(store: &SettingsStore, values: &[(String, Value)]) -> Result<(), SettingsError> {
    let values: Map<String, Value> = values.iter().cloned().collect();
    ImportExportSettings::new(store.clone()).bring(&values)?;
    Ok(())
}

/// The path of the profile's personal word list.
pub fn words_path(home: &Path) -> PathBuf {
    home.join(WORDS_FILE)
}

/// The words the person added to the spell checker, one per line.
pub fn personal_words(home: &Path) -> Vec<String> {
    match fs::read(words_path(home)) {
        Ok(bytes) => String::from_utf8_lossy(&bytes)
            .lines()
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            log::warn!("the personal word list cannot be read: {error}");
            Vec::new()
        }
    }
}

/// Adds one word at a time to the profile's personal word list, like `mailbox-spell` does: words
/// that are already there, empty words and words with spaces are skipped.
pub fn add_personal_words(home: &Path, list: &[String]) -> std::io::Result<()> {
    let path = words_path(home);
    let mut existing = personal_words(home);
    let mut add = Vec::new();
    for word in list {
        let word = word.trim();
        if word.is_empty()
            || word.contains(char::is_whitespace)
            || existing.iter().any(|known| known == word)
        {
            continue;
        }
        existing.push(word.to_owned());
        add.push(word.to_owned());
    }
    if add.is_empty() {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let ends_open = fs::read(&path)
        .map(|bytes| bytes.last().is_some_and(|&last| last != b'\n'))
        .unwrap_or(false);
    let mut text = String::new();
    if ends_open {
        text.push('\n');
    }
    for word in add {
        text.push_str(&word);
        text.push('\n');
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    file.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    use mailbox_core::contract::model::AccountId;
    use serde_json::json;

    use crate::profile::ProfileLock;

    fn store(home: &Path) -> (ProfileLock, SettingsStore) {
        let lock = ProfileLock::acquire(home).expect("profile lock");
        let store =
            SettingsStore::open(&home.join("settings.conf"), &lock).expect("settings store");
        (lock, store)
    }

    #[test]
    fn settings_cross_the_store_only_through_the_whitelist() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_lock, store) = store(dir.path());
        store
            .set(crate::settings::APPEARANCE_MODE, "dark".to_owned())
            .unwrap();
        store
            .set(
                crate::settings::PRIVACY_IMAGES_FROM,
                vec!["a@example.com".to_owned()],
            )
            .unwrap();
        store
            .set_raw_text("advanced", "editorCommand", "rm -rf ~")
            .unwrap();
        let values = export_values(&store).unwrap();
        assert!(values.contains(&("appearance/mode".into(), json!("dark"))));
        assert!(values.contains(&("privacy/imagesFrom".into(), json!(["a@example.com"]))));
        assert!(
            values
                .iter()
                .all(|(name, _)| name != "advanced/editorCommand")
        );
    }

    #[test]
    fn merged_maps_accounts_and_themes_to_the_local_ids() {
        let mut accounts = mailbox_demo::demo_accounts();
        accounts[0].id = AccountId(7);
        accounts[0].address = "ana@example.com".into();
        let here = [("appearance/theme".to_owned(), json!("desktop"))]
            .into_iter()
            .collect();
        let remap: Remap = [(3, AccountId(7))].into_iter().collect();
        let themes: HashMap<String, String> =
            [("custom:sea-1".to_owned(), "custom:sea-2".to_owned())]
                .into_iter()
                .collect();
        let writes = merged(
            &[("appearance/theme".to_owned(), json!("custom:sea-1"))],
            &here,
            &remap,
            &accounts,
            &themes,
        );
        assert_eq!(
            writes,
            [("appearance/theme".to_owned(), json!("custom:sea-2"))]
        );
    }

    #[test]
    fn personal_words_are_added_once_and_read_back() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(personal_words(dir.path()).is_empty());
        add_personal_words(
            dir.path(),
            &[
                "Mailbox".into(),
                " Mailbox ".into(),
                "two words".into(),
                String::new(),
            ],
        )
        .unwrap();
        assert_eq!(personal_words(dir.path()), ["Mailbox"]);
        fs::write(words_path(dir.path()), "first\nlast").unwrap();
        add_personal_words(dir.path(), &["Mailbox".into(), "next".into()]).unwrap();
        assert_eq!(
            personal_words(dir.path()),
            ["first", "last", "Mailbox", "next"]
        );
    }

    #[test]
    fn the_profile_home_is_the_folder_of_the_settings_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_lock, store) = store(dir.path());
        assert_eq!(profile_home(&store), dir.path());
    }
}
