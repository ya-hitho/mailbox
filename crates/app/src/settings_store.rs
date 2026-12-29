//! Toolkit-neutral settings store wiring for the app and the QML `MailboxSettings` adapter.
//!
//! The desktop app holds the profile lock before QML starts and hands it here. Capture, bench and
//! demo runs acquire a lock for their scratch profile lazily. The C ABI is called only from
//! `mailbox_settings.cpp` on the GUI thread.

use std::collections::BTreeMap;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::OnceLock;

use mailbox_app_core::profile::{LockError, ProfileLock};
use mailbox_app_core::settings::{
    Lookup, RectF, SettingKey, SettingKind, SettingValue, SettingsError, SettingsStore, Variant,
    format_real, key_meta,
};
use serde_json::{Value as JsonValue, json};

static STORE: OnceLock<SettingsStore> = OnceLock::new();
static LAZY: OnceLock<Option<(Box<ProfileLock>, SettingsStore)>> = OnceLock::new();

/// Opens the profile settings store with the lock the app already holds.
pub fn init(lock: Option<&ProfileLock>) {
    let Some(lock) = lock else {
        return;
    };
    let path = mailbox_core::profile::settings_file();
    match SettingsStore::open(&path, lock) {
        Ok(store) => {
            let _ = STORE.set(store);
        }
        Err(error) => log::warn!("settings store did not open: {error}"),
    }
}

fn store() -> Option<&'static SettingsStore> {
    if let Some(store) = STORE.get() {
        return Some(store);
    }
    let entry = LAZY.get_or_init(|| {
        let home = mailbox_core::profile::home();
        let lock = match ProfileLock::acquire_with_legacy_dir(&home) {
            Ok(lock) => lock,
            Err(LockError::InUse { path }) => {
                log::warn!("settings profile is already in use: {}", path.display());
                return None;
            }
            Err(error) => {
                log::warn!("settings profile lock failed: {error}");
                return None;
            }
        };
        let path = mailbox_core::profile::settings_file();
        match SettingsStore::open(&path, &lock) {
            Ok(store) => Some((Box::new(lock), store)),
            Err(error) => {
                log::warn!("settings store did not open: {error}");
                None
            }
        }
    });
    entry.as_ref().map(|(_, store)| store)
}

/// Registers `MailboxSettings` in the `Mailbox` QML module (cpp/mailbox_settings.cpp).
pub fn register_qml_type() {
    unsafe extern "C" {
        fn mailbox_register_settings_type();
    }
    // SAFETY: the function registers one QML type and needs no arguments.
    unsafe { mailbox_register_settings_type() };
}

/// Writes pending settings before the process ends.
pub fn flush() {
    if let Some(store) = STORE.get() {
        if let Err(error) = store.flush() {
            log::warn!("settings flush failed: {error}");
        }
    } else if let Some(Some((_, store))) = LAZY.get() {
        if let Err(error) = store.flush() {
            log::warn!("settings flush failed: {error}");
        }
    }
}

fn variant_json(value: &Variant) -> JsonValue {
    match value {
        Variant::Bool(value) => json!(value),
        Variant::Int(value) => json!(value),
        Variant::Double(value) => json!(value),
        Variant::String(value) => json!(value),
        Variant::StringList(items) => json!(items),
        Variant::Map(map) => map_json(map),
        Variant::List(items) => JsonValue::Array(items.iter().map(variant_json).collect()),
        Variant::RectF(rect) => {
            json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height})
        }
        Variant::Null | Variant::Invalid => JsonValue::Null,
    }
}

fn map_json(map: &BTreeMap<String, Variant>) -> JsonValue {
    let mut object = serde_json::Map::new();
    for (key, value) in map {
        object.insert(key.clone(), variant_json(value));
    }
    JsonValue::Object(object)
}

fn lookup_json(lookup: &Lookup) -> JsonValue {
    match lookup {
        Lookup::Missing => json!({"k": "m"}),
        Lookup::Invalid => json!({"k": "i"}),
        Lookup::Null => json!({"k": "n"}),
        Lookup::Value(SettingValue::Text(text)) => json!({"k": "s", "v": text}),
        Lookup::Value(SettingValue::List(items)) => json!({"k": "l", "v": items}),
        Lookup::Value(SettingValue::VariantMap(map)) => json!({"k": "map", "v": map_json(map)}),
        Lookup::Value(SettingValue::VariantList(items)) => {
            json!({"k": "vl", "v": items.iter().map(variant_json).collect::<Vec<_>>()})
        }
        Lookup::Value(SettingValue::RectF(rect)) => {
            json!({"k": "r", "v": [rect.x, rect.y, rect.width, rect.height]})
        }
        Lookup::Value(SettingValue::Opaque(text)) => json!({"k": "o", "v": text}),
    }
}

fn json_variant(value: &JsonValue) -> Option<Variant> {
    match value {
        JsonValue::Null => Some(Variant::Null),
        JsonValue::Bool(value) => Some(Variant::Bool(*value)),
        JsonValue::Number(number) => {
            if let Some(int) = number.as_i64().filter(|n| i32::try_from(*n).is_ok()) {
                Some(Variant::Int(int))
            } else {
                number.as_f64().map(Variant::Double)
            }
        }
        JsonValue::String(text) => Some(Variant::String(text.clone())),
        JsonValue::Array(items) => {
            let strings: Option<Vec<String>> = items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect();
            if let Some(strings) = strings {
                Some(Variant::StringList(strings))
            } else {
                Some(Variant::List(
                    items.iter().filter_map(json_variant).collect(),
                ))
            }
        }
        JsonValue::Object(object) => {
            let mut map = BTreeMap::new();
            for (key, value) in object {
                if let Some(value) = json_variant(value) {
                    map.insert(key.clone(), value);
                }
            }
            Some(Variant::Map(map))
        }
    }
}

fn json_map(value: &JsonValue) -> Option<BTreeMap<String, Variant>> {
    let JsonValue::Object(object) = value else {
        return None;
    };
    let mut map = BTreeMap::new();
    for (key, value) in object {
        map.insert(key.clone(), json_variant(value)?);
    }
    Some(map)
}

fn json_rect(value: &JsonValue) -> Option<RectF> {
    match value {
        JsonValue::Array(items) if items.len() == 4 => Some(RectF::new(
            items[0].as_f64()?,
            items[1].as_f64()?,
            items[2].as_f64()?,
            items[3].as_f64()?,
        )),
        JsonValue::Object(object) => Some(RectF::new(
            object.get("x")?.as_f64()?,
            object.get("y")?.as_f64()?,
            object.get("width")?.as_f64()?,
            object.get("height")?.as_f64()?,
        )),
        _ => None,
    }
}

fn json_text(value: &JsonValue) -> String {
    match value {
        JsonValue::String(text) => text.clone(),
        JsonValue::Bool(value) => value.to_string(),
        JsonValue::Number(number) => number.to_string(),
        JsonValue::Null => String::new(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn set_json_value(store: &SettingsStore, category: &str, name: &str, value: &JsonValue) -> bool {
    let Some(meta) = key_meta(category, name) else {
        let text = json_text(value);
        return match store.set_raw_text(category, name, &text) {
            Ok(_) => true,
            Err(error) => {
                log::warn!("settings write {category}/{name}: {error}");
                false
            }
        };
    };
    let result: Result<bool, SettingsError> = match meta.kind {
        SettingKind::String | SettingKind::Raw => {
            store.set_raw_text(category, name, &json_text(value))
        }
        SettingKind::Bool => {
            let parsed = match value {
                JsonValue::Bool(value) => *value,
                JsonValue::String(text) => text == "true" || text == "1",
                JsonValue::Number(number) => number.as_i64().unwrap_or(0) != 0,
                _ => false,
            };
            store.set_raw_text(category, name, if parsed { "true" } else { "false" })
        }
        SettingKind::I64 => {
            let parsed = match value {
                JsonValue::Number(number) => number.as_i64().unwrap_or(0),
                JsonValue::Bool(value) => i64::from(*value),
                JsonValue::String(text) => text.trim().parse().unwrap_or(0),
                _ => 0,
            };
            store.set_raw_text(category, name, &parsed.to_string())
        }
        SettingKind::F64 => {
            let parsed = match value {
                JsonValue::Number(number) => number.as_f64().unwrap_or(0.0),
                JsonValue::String(text) => text.trim().parse().unwrap_or(0.0),
                _ => 0.0,
            };
            store.set_raw_text(category, name, &format_real(parsed))
        }
        SettingKind::Json => {
            let text = match value {
                JsonValue::String(text) => text.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            store.set_raw_text(category, name, &text)
        }
        SettingKind::StringList => {
            let list: Vec<String> = match value {
                JsonValue::Array(items) => items
                    .iter()
                    .map(|item| match item {
                        JsonValue::String(text) => text.clone(),
                        other => json_text(other),
                    })
                    .collect(),
                JsonValue::String(text) => vec![text.clone()],
                JsonValue::Null => Vec::new(),
                other => vec![json_text(other)],
            };
            let key =
                SettingKey::<Vec<String>>::new(meta.category, meta.name, meta.kind, meta.default);
            store.set(key, list)
        }
        SettingKind::VariantMap => match json_map(value) {
            Some(map) => {
                let key = SettingKey::<BTreeMap<String, Variant>>::new(
                    meta.category,
                    meta.name,
                    meta.kind,
                    meta.default,
                );
                store.set(key, map)
            }
            None => Err(SettingsError::InvalidValue {
                category: category.to_owned(),
                name: name.to_owned(),
                message: "expected a map".to_owned(),
            }),
        },
        SettingKind::RectF => match json_rect(value) {
            Some(rect) => {
                let key =
                    SettingKey::<RectF>::new(meta.category, meta.name, meta.kind, meta.default);
                store.set(key, rect)
            }
            None => Err(SettingsError::InvalidValue {
                category: category.to_owned(),
                name: name.to_owned(),
                message: "expected a rectangle".to_owned(),
            }),
        },
    };
    match result {
        Ok(_) => true,
        Err(error) => {
            log::warn!("settings write {category}/{name}: {error}");
            false
        }
    }
}

fn c_str(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: callers pass a NUL-terminated UTF-8 string owned for the duration of the call.
    let value = unsafe { CStr::from_ptr(ptr) };
    value.to_str().ok().map(str::to_owned)
}

fn into_c_string(text: String) -> *mut c_char {
    CString::new(text)
        .unwrap_or_else(|_| CString::new("{}").expect("no NUL in JSON"))
        .into_raw()
}

/// `MailboxSettings` C++ adapter: reads one key as tagged JSON. Caller frees with
/// `mailbox_settings_free`.
#[unsafe(no_mangle)]
pub extern "C" fn mailbox_settings_get(category: *const c_char, key: *const c_char) -> *mut c_char {
    let (Some(category), Some(key)) = (c_str(category), c_str(key)) else {
        return into_c_string(json!({"k": "m"}).to_string());
    };
    let Some(store) = store() else {
        return into_c_string(json!({"k": "m"}).to_string());
    };
    into_c_string(lookup_json(&store.lookup(&category, &key)).to_string())
}

/// `MailboxSettings` C++ adapter: writes one key from a JSON value.
#[unsafe(no_mangle)]
pub extern "C" fn mailbox_settings_set(
    category: *const c_char,
    key: *const c_char,
    value_json: *const c_char,
) -> i32 {
    let (Some(category), Some(key), Some(value_json)) =
        (c_str(category), c_str(key), c_str(value_json))
    else {
        return 0;
    };
    let Some(store) = store() else {
        return 0;
    };
    let Ok(value) = serde_json::from_str::<JsonValue>(&value_json) else {
        return 0;
    };
    i32::from(set_json_value(store, &category, &key, &value))
}

/// `MailboxSettings` C++ adapter: stores `@Invalid()` (QML undefined).
#[unsafe(no_mangle)]
pub extern "C" fn mailbox_settings_set_invalid(category: *const c_char, key: *const c_char) -> i32 {
    let (Some(category), Some(key)) = (c_str(category), c_str(key)) else {
        return 0;
    };
    let Some(store) = store() else {
        return 0;
    };
    match store.set_invalid(&category, &key) {
        Ok(_) => 1,
        Err(error) => {
            log::warn!("settings invalid write {category}/{key}: {error}");
            0
        }
    }
}

/// Writes pending changes now.
#[unsafe(no_mangle)]
pub extern "C" fn mailbox_settings_flush() {
    flush();
}

/// Frees a string from `mailbox_settings_get`.
#[unsafe(no_mangle)]
pub extern "C" fn mailbox_settings_free(pointer: *mut c_char) {
    if !pointer.is_null() {
        // SAFETY: pointer came from `CString::into_raw` in `into_c_string`.
        unsafe {
            drop(CString::from_raw(pointer));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_kinds_route_through_schema_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let lock = ProfileLock::acquire(dir.path()).unwrap();
        let store = SettingsStore::open(&dir.path().join("settings.conf"), &lock).unwrap();
        assert!(set_json_value(
            &store,
            "window",
            "sidebarWidth",
            &json!(260.0)
        ));
        assert_eq!(
            store.get_raw_text("window", "sidebarWidth").as_deref(),
            Some("260")
        );
        assert!(set_json_value(&store, "compose", "undoSend", &json!(10)));
        assert_eq!(
            store.get_raw_text("compose", "undoSend").as_deref(),
            Some("10")
        );
        assert!(set_json_value(
            &store,
            "compose",
            "snippets",
            &json!("[{\"name\":\"Hi\"}]")
        ));
        assert_eq!(
            store.lookup("compose", "snippets"),
            Lookup::Value(SettingValue::Text("[{\"name\":\"Hi\"}]".into()))
        );
        assert!(set_json_value(
            &store,
            "window",
            "normalBounds",
            &json!({"x": 1, "y": 2, "width": 300, "height": 400})
        ));
        assert!(matches!(
            store.lookup("window", "normalBounds"),
            Lookup::Value(SettingValue::RectF(RectF { width: 300.0, .. }))
        ));
        assert!(json_map(&json!({"account": 1, "key": "inbox"})).is_some());
    }
}
