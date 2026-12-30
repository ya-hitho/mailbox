//! Makes a Mailbox file from what is in the profile.

use std::path::{Path, PathBuf};

use mailbox_core::contract::model::{AccountId, Timestamp};
use mailbox_migrate::file::{self, About, Part, Writer};
use serde_json::json;

use crate::migrate_file::{Failed, Stop, accounts, blocking, settings};
use crate::service::Service;
use crate::settings::SettingsStore;
use crate::theme_store;

/// Writes the file that `parts` names, and gives its size. The settings come from `store` and
/// the theme files from the folder next to its file. `now` is the export time.
pub async fn export(
    service: &'static Service,
    parts: Vec<Part>,
    password: Option<String>,
    target: PathBuf,
    working: PathBuf,
    now: Timestamp,
    stop: Stop,
    store: &SettingsStore,
) -> Result<u64, Failed> {
    let has = |part| parts.contains(&part);
    let (with_accounts, with_settings) = (has(Part::Accounts), has(Part::Settings));
    let with_sign_ins = has(Part::SignIns);
    let values = if with_settings {
        settings::export_values(store).map_err(|error| Failed::Error(error.to_string()))?
    } else {
        Vec::new()
    };
    let home = settings::profile_home(store);
    let all = if with_accounts {
        service.accounts()
    } else {
        Vec::new()
    };
    let ids: Vec<AccountId> = all.iter().map(|account| account.id).collect();
    let sign_ins = if with_sign_ins {
        service.sign_ins(&ids).await?
    } else {
        Vec::new()
    };
    blocking(move || {
        let about = About {
            exported_at: now,
            app_version: mailbox_core::version().to_owned(),
            parts,
        };
        let writer = Writer::create(&working, &about, password.as_deref())?;
        if with_settings {
            write_settings(&writer, &values, &home)?;
        }
        for account in &all {
            writer.account(&accounts::row(account, with_sign_ins))?;
        }
        if with_sign_ins {
            writer.sign_ins(&sign_ins)?;
        }
        writer.finish(&target, &|| !stop.is_stopped())
    })
    .await
}

fn write_settings(
    writer: &Writer,
    values: &[(String, serde_json::Value)],
    home: &Path,
) -> file::Result<()> {
    for (name, value) in settings::taken(values.iter().map(|(name, value)| (name.as_str(), value)))
    {
        writer.setting(&name, &value)?;
    }
    let words = settings::personal_words(home);
    if !words.is_empty() {
        writer.setting(settings::WORDS, &json!(words))?;
    }
    let known = theme_store::color_names(&mailbox_tokens::bundled());
    for custom in theme_store::list_custom(home, &known) {
        if let Ok(text) = theme_store::theme_text(home, &custom.id) {
            writer.theme(&custom.id, &text)?;
        }
    }
    Ok(())
}
