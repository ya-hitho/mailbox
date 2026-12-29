//! Startup settings migrations moved from QML. Every step is idempotent and runs in one batch.

use serde_json::{Map, Value as JsonValue};

use super::schema::*;
use super::{Batch, ChangeOrigin, Lookup, SettingValue, SettingsError, SettingsStore};

/// Run all four migrations as one migration-origin batch. A second run emits no changes.
pub fn run_all(store: &SettingsStore) -> Result<(), SettingsError> {
    store.batch(ChangeOrigin::Migration, migrate_batch)
}

fn migrate_batch(batch: &mut Batch<'_>) -> Result<(), SettingsError> {
    migrate_ai_tool(batch)?;
    migrate_sender_faces(batch)?;
    migrate_notifications(batch)?;
    migrate_legacy_theme(batch)?;
    Ok(())
}

/// `ai`: if `backend` is empty and legacy `tool` is nonempty, copy `tool` to `backend`.
fn migrate_ai_tool(batch: &mut Batch<'_>) -> Result<(), SettingsError> {
    let backend = batch.get(AI_BACKEND);
    if !backend.is_empty() {
        return Ok(());
    }
    let tool = match batch.lookup("ai", "tool") {
        Lookup::Value(SettingValue::Text(text)) => text,
        _ => String::new(),
    };
    if tool.is_empty() {
        return Ok(());
    }
    batch.set(AI_BACKEND, tool)?;
    Ok(())
}

/// `privacy/senderFaces`: Missing or `@Invalid()` takes the old Gravatar default; Null stays.
fn migrate_sender_faces(batch: &mut Batch<'_>) -> Result<(), SettingsError> {
    let lookup = batch.lookup("privacy", "senderFaces");
    if !matches!(lookup, Lookup::Missing | Lookup::Invalid) {
        return Ok(());
    }
    let kept = if batch.get(PRIVACY_GRAVATAR) {
        "notionists-neutral"
    } else {
        "initials"
    };
    batch.set(PRIVACY_SENDER_FACES, kept.to_owned())?;
    Ok(())
}

/// `notifications`: version 0/1/2 migrations and the legacy `muted` and `people` settings.
fn migrate_notifications(batch: &mut Batch<'_>) -> Result<(), SettingsError> {
    let version = batch.get(NOTIFICATIONS_VERSION);
    if version < 1 {
        let muted: Vec<String> = match batch.lookup("notifications", "muted") {
            Lookup::Value(SettingValue::Text(text)) if !text.is_empty() => vec![text],
            Lookup::Value(SettingValue::List(items)) => items,
            _ => Vec::new(),
        };
        let mut scopes = match batch.get(NOTIFICATIONS_ACCOUNT_SCOPES) {
            JsonValue::Object(map) => map,
            _ => Map::new(),
        };
        for key in muted {
            if key.is_empty() {
                continue;
            }
            scopes.insert(key, JsonValue::String("nothing".to_owned()));
        }
        batch.set(NOTIFICATIONS_ACCOUNT_SCOPES, JsonValue::Object(scopes))?;
        let scope = if batch.get(NOTIFICATIONS_PEOPLE) {
            "people"
        } else {
            "nothing"
        };
        batch.set(NOTIFICATIONS_SCOPE, scope.to_owned())?;
        batch.set_invalid("notifications", "muted")?;
    }
    if version == 0 {
        batch.set(NOTIFICATIONS_LOGIN, true)?;
    }
    if version < 3 {
        batch.set(NOTIFICATIONS_VERSION, 3)?;
    }
    Ok(())
}

/// `appearance/theme`: releases before the theme engine stored system | dark | light.
fn migrate_legacy_theme(batch: &mut Batch<'_>) -> Result<(), SettingsError> {
    let old = batch.get(APPEARANCE_THEME);
    match old.as_str() {
        "system" => {
            batch.set(APPEARANCE_MODE, "system".to_owned())?;
            batch.set(APPEARANCE_THEME, "desktop".to_owned())?;
        }
        "dark" | "light" => {
            batch.set(APPEARANCE_MODE, old)?;
            batch.set(APPEARANCE_THEME, "mailbox".to_owned())?;
        }
        _ => {}
    }
    Ok(())
}
