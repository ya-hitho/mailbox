//! The agent and import/export facades over the single settings store.
//!
//! `AgentSettings` keeps the old QML `AgentSettings.read`/`write` contract: missing, `@Invalid()`
//! and null values read as null; null writes are skipped; results report the values before the
//! write. `ImportExportSettings` exposes the 41-key file whitelist as one JSON object.

use std::collections::BTreeMap;

use serde_json::{Map, Value as JsonValue, json};

use super::file_keys;
use super::schema::{Default, SettingKey, SettingKind, SettingType};
use super::variant::{RectF, Variant};
use super::{Batch, ChangeOrigin, Lookup, SettingValue, SettingsError, SettingsStore};

pub const AGENT_CATEGORIES: &[&str] = &[
    "appearance",
    "compose",
    "privacy",
    "notifications",
    "booking",
];

pub const MOVED_CATEGORIES: &[&str] = &[
    "appearance",
    "compose",
    "privacy",
    "notifications",
    "booking",
    "advanced",
    "keyboard",
    "viewOptions",
];

#[derive(Clone)]
pub struct AgentSettings {
    store: SettingsStore,
    categories: &'static [&'static str],
}

impl AgentSettings {
    pub fn new(store: SettingsStore) -> Self {
        Self {
            store,
            categories: AGENT_CATEGORIES,
        }
    }

    pub fn moved(store: SettingsStore) -> Self {
        Self {
            store,
            categories: MOVED_CATEGORIES,
        }
    }

    pub fn with_categories(store: SettingsStore, categories: &'static [&'static str]) -> Self {
        Self { store, categories }
    }

    fn check_category(&self, category: &str) -> Result<(), SettingsError> {
        if self.categories.contains(&category) {
            Ok(())
        } else {
            Err(SettingsError::UnknownCategory(category.to_owned()))
        }
    }

    /// Read a setting as JSON. Missing, `@Invalid()` and null become JSON null.
    pub fn read(&self, category: &str, name: &str) -> Result<JsonValue, SettingsError> {
        self.check_category(category)?;
        let lookup = self.store.lookup(category, name);
        Ok(lookup_to_json(category, name, &lookup))
    }

    /// Write values in one batch, skipping JSON null values, and return each value before.
    pub fn write(
        &self,
        values: &[(String, String, JsonValue)],
    ) -> Result<Vec<JsonValue>, SettingsError> {
        self.write_origin(values, ChangeOrigin::Agent)
    }

    pub(crate) fn write_origin(
        &self,
        values: &[(String, String, JsonValue)],
        origin: ChangeOrigin,
    ) -> Result<Vec<JsonValue>, SettingsError> {
        let mut before = Vec::with_capacity(values.len());
        for (category, name, _) in values {
            self.check_category(category)?;
            before.push(self.read(category, name)?);
        }
        self.store.batch(origin, |batch| {
            for (category, name, value) in values {
                if value.is_null() {
                    continue;
                }
                write_one(batch, category, name, value)?;
            }
            Ok(())
        })?;
        Ok(before)
    }

    /// Existing raw value token for a key.
    pub fn raw_text(&self, category: &str, name: &str) -> Result<Option<String>, SettingsError> {
        self.check_category(category)?;
        Ok(self.store.get_raw_text(category, name))
    }
}

fn lookup_to_json(category: &str, name: &str, lookup: &Lookup) -> JsonValue {
    match lookup {
        Lookup::Missing | Lookup::Invalid | Lookup::Null => JsonValue::Null,
        Lookup::Value(value) => {
            let meta = super::schema::key_meta(category, name);
            match meta {
                Some(meta) => match meta.kind {
                    SettingKind::Bool => {
                        let v = bool::decode(lookup, meta.default);
                        json!(v)
                    }
                    SettingKind::I64 => {
                        let v = i64::decode(lookup, meta.default);
                        json!(v)
                    }
                    SettingKind::F64 => {
                        let v = f64::decode(lookup, meta.default);
                        serde_json::Number::from_f64(v)
                            .map(JsonValue::Number)
                            .unwrap_or(JsonValue::Null)
                    }
                    SettingKind::String | SettingKind::Json | SettingKind::Raw => match value {
                        SettingValue::Text(text) => json!(text),
                        SettingValue::Opaque(token) => json!(token),
                        _ => json!(String::decode(lookup, meta.default)),
                    },
                    SettingKind::StringList => match value {
                        SettingValue::Text(text) => json!(text),
                        SettingValue::List(items) => json!(items),
                        _ => json!(Vec::<String>::decode(lookup, meta.default)),
                    },
                    SettingKind::VariantMap => match value {
                        SettingValue::VariantMap(map) => variant_map_to_json(map),
                        SettingValue::Opaque(token) => json!(token),
                        _ => JsonValue::Object(Map::new()),
                    },
                    SettingKind::RectF => match value {
                        SettingValue::RectF(rect) => rect_to_json(rect),
                        SettingValue::Opaque(token) => json!(token),
                        _ => rect_to_json(&RectF::decode(lookup, meta.default)),
                    },
                },
                None => value_to_json(value),
            }
        }
    }
}

fn value_to_json(value: &SettingValue) -> JsonValue {
    match value {
        SettingValue::Text(text) => json!(text),
        SettingValue::List(items) => json!(items),
        SettingValue::VariantMap(map) => variant_map_to_json(map),
        SettingValue::VariantList(items) => {
            JsonValue::Array(items.iter().map(variant_to_json).collect())
        }
        SettingValue::RectF(rect) => rect_to_json(rect),
        SettingValue::Opaque(token) => json!(token),
    }
}

fn rect_to_json(rect: &RectF) -> JsonValue {
    json!({
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
    })
}

fn variant_map_to_json(map: &BTreeMap<String, Variant>) -> JsonValue {
    let mut object = Map::new();
    for (key, value) in map {
        object.insert(key.clone(), variant_to_json(value));
    }
    JsonValue::Object(object)
}

fn variant_to_json(value: &Variant) -> JsonValue {
    match value {
        Variant::Bool(b) => json!(b),
        Variant::Int(n) => json!(n),
        Variant::Double(d) => serde_json::Number::from_f64(*d)
            .map(JsonValue::Number)
            .unwrap_or(JsonValue::Null),
        Variant::String(s) => json!(s),
        Variant::StringList(items) => json!(items),
        Variant::Map(map) => variant_map_to_json(map),
        Variant::List(items) => JsonValue::Array(items.iter().map(variant_to_json).collect()),
        Variant::RectF(rect) => rect_to_json(rect),
        Variant::Null | Variant::Invalid => JsonValue::Null,
    }
}

fn json_to_variant(value: &JsonValue) -> Variant {
    match value {
        JsonValue::Null => Variant::Null,
        JsonValue::Bool(b) => Variant::Bool(*b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                Variant::Int(i)
            } else {
                Variant::Double(n.as_f64().unwrap_or(0.0))
            }
        }
        JsonValue::String(s) => Variant::String(s.clone()),
        JsonValue::Array(items) => {
            if items.iter().all(JsonValue::is_string) {
                Variant::StringList(
                    items
                        .iter()
                        .filter_map(JsonValue::as_str)
                        .map(str::to_owned)
                        .collect(),
                )
            } else {
                Variant::List(items.iter().map(json_to_variant).collect())
            }
        }
        JsonValue::Object(map) => Variant::Map(
            map.iter()
                .map(|(k, v)| (k.clone(), json_to_variant(v)))
                .collect(),
        ),
    }
}

fn default_json_text(default: Default) -> String {
    match default {
        Default::Json(text) => text.to_owned(),
        Default::Text(text) => text.to_owned(),
        _ => String::new(),
    }
}

fn write_one(
    batch: &mut Batch<'_>,
    category: &str,
    name: &str,
    value: &JsonValue,
) -> Result<(), SettingsError> {
    let Some(meta) = super::schema::key_meta(category, name) else {
        let lookup = json_to_lookup(value)?;
        batch.set_lookup(category, name, lookup)?;
        return Ok(());
    };

    if meta.kind == SettingKind::Json
        && let Some(text) = value.as_str()
    {
        let current = batch.lookup(category, name);
        if let Lookup::Value(SettingValue::Text(existing)) = &current {
            if existing == text {
                return Ok(());
            }
        } else if matches!(current, Lookup::Missing | Lookup::Invalid | Lookup::Null)
            && *text == default_json_text(meta.default)
        {
            return Ok(());
        }
        batch.set_lookup(
            category,
            name,
            Lookup::Value(SettingValue::Text(text.to_owned())),
        )?;
        return Ok(());
    }

    match meta.kind {
        SettingKind::Bool => {
            let v =
                coerce_bool(value).ok_or_else(|| invalid_value(category, name, "true or false"))?;
            let key: SettingKey<bool> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, v)?;
        }
        SettingKind::I64 => {
            let v = coerce_i64(value).ok_or_else(|| invalid_value(category, name, "an integer"))?;
            let key: SettingKey<i64> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, v)?;
        }
        SettingKind::F64 => {
            let v =
                coerce_f64(value).ok_or_else(|| invalid_value(category, name, "a real number"))?;
            let key: SettingKey<f64> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, v)?;
        }
        SettingKind::String | SettingKind::Raw => {
            let text = value
                .as_str()
                .ok_or_else(|| invalid_value(category, name, "text"))?;
            let key: SettingKey<String> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, text.to_owned())?;
        }
        SettingKind::Json => {
            let json_value: JsonValue = value.clone();
            let key: SettingKey<JsonValue> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, json_value)?;
        }
        SettingKind::StringList => {
            let items = coerce_string_list(value)
                .ok_or_else(|| invalid_value(category, name, "a list of text"))?;
            let key: SettingKey<Vec<String>> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, items)?;
        }
        SettingKind::VariantMap => {
            let map = value
                .as_object()
                .ok_or_else(|| invalid_value(category, name, "an object"))?;
            let converted: BTreeMap<String, Variant> = map
                .iter()
                .map(|(k, v)| (k.clone(), json_to_variant(v)))
                .collect();
            let key: SettingKey<BTreeMap<String, Variant>> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, converted)?;
        }
        SettingKind::RectF => {
            let rect = coerce_rect(value)
                .ok_or_else(|| invalid_value(category, name, "a rectangle {x,y,width,height}"))?;
            let key: SettingKey<RectF> =
                SettingKey::new(meta.category, meta.name, meta.kind, meta.default);
            batch.set(key, rect)?;
        }
    }
    Ok(())
}

fn json_to_lookup(value: &JsonValue) -> Result<Lookup, SettingsError> {
    match value {
        JsonValue::Null => Ok(Lookup::Null),
        JsonValue::Bool(b) => Ok(Lookup::Value(SettingValue::Text(
            if *b { "true" } else { "false" }.to_owned(),
        ))),
        JsonValue::Number(n) => Ok(Lookup::Value(SettingValue::Text(
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                super::schema::format_real(n.as_f64().unwrap_or(0.0))
            },
        ))),
        JsonValue::String(s) => Ok(Lookup::Value(SettingValue::Text(s.clone()))),
        JsonValue::Array(items) => {
            if items.iter().all(JsonValue::is_string) {
                let list: Vec<String> = items
                    .iter()
                    .filter_map(JsonValue::as_str)
                    .map(str::to_owned)
                    .collect();
                if list.is_empty() {
                    Ok(Lookup::Invalid)
                } else if list.len() == 1 {
                    Ok(Lookup::Value(SettingValue::Text(list[0].clone())))
                } else {
                    Ok(Lookup::Value(SettingValue::List(list)))
                }
            } else {
                Ok(Lookup::Value(SettingValue::VariantList(
                    items.iter().map(json_to_variant).collect(),
                )))
            }
        }
        JsonValue::Object(map) => Ok(Lookup::Value(SettingValue::VariantMap(
            map.iter()
                .map(|(k, v)| (k.clone(), json_to_variant(v)))
                .collect(),
        ))),
    }
}

fn coerce_bool(value: &JsonValue) -> Option<bool> {
    match value {
        JsonValue::Bool(b) => Some(*b),
        JsonValue::String(s) if s == "true" => Some(true),
        JsonValue::String(s) if s == "false" => Some(false),
        _ => None,
    }
}

fn coerce_i64(value: &JsonValue) -> Option<i64> {
    match value {
        JsonValue::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        JsonValue::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn coerce_f64(value: &JsonValue) -> Option<f64> {
    match value {
        JsonValue::Number(n) => n.as_f64(),
        JsonValue::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn coerce_string_list(value: &JsonValue) -> Option<Vec<String>> {
    match value {
        JsonValue::String(s) => Some(vec![s.clone()]),
        JsonValue::Array(items) => items
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => None,
    }
}

fn coerce_rect(value: &JsonValue) -> Option<RectF> {
    match value {
        JsonValue::String(text) => {
            let body = text.strip_prefix("@Rect(")?.strip_suffix(')')?;
            let parts: Vec<&str> = body.split_whitespace().collect();
            if parts.len() != 4 {
                return None;
            }
            Some(RectF::new(
                parts[0].parse().ok()?,
                parts[1].parse().ok()?,
                parts[2].parse().ok()?,
                parts[3].parse().ok()?,
            ))
        }
        JsonValue::Object(map) => Some(RectF::new(
            map.get("x")?.as_f64()?,
            map.get("y")?.as_f64()?,
            map.get("width")?.as_f64()?,
            map.get("height")?.as_f64()?,
        )),
        _ => None,
    }
}

fn invalid_value(category: &str, name: &str, what: &str) -> SettingsError {
    SettingsError::InvalidValue {
        category: category.to_owned(),
        name: name.to_owned(),
        message: format!("value must be {what}"),
    }
}

/// The `MovedSettings` facade: all 41 exportable keys and validated imports.
#[derive(Clone)]
pub struct ImportExportSettings {
    store: SettingsStore,
}

impl ImportExportSettings {
    pub fn new(store: SettingsStore) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    /// `MovedSettings.all()`: every known moved key as JSON, or null when unset.
    pub fn all(&self) -> Result<JsonValue, SettingsError> {
        let agent = AgentSettings::moved(self.store.clone());
        let mut object = Map::new();
        for key in file_keys::key_names() {
            let Some((category, name)) = key.split_once('/') else {
                continue;
            };
            let value = agent.read(category, name)?;
            object.insert(key.to_owned(), value);
        }
        Ok(JsonValue::Object(object))
    }

    /// `MovedSettings.bring(values)`: write only whitelisted, validated, non-null values with
    /// origin Import. Unknown keys are ignored.
    pub fn bring(&self, values: &Map<String, JsonValue>) -> Result<Vec<JsonValue>, SettingsError> {
        let agent = AgentSettings::moved(self.store.clone());
        let mut writes: Vec<(String, String, JsonValue)> = Vec::new();
        for (key, value) in values {
            if value.is_null() {
                continue;
            }
            if !file_keys::contains(key) {
                continue;
            }
            let Some(valid) = file_keys::validate_value(key, value) else {
                continue;
            };
            let Some((category, name)) = key.split_once('/') else {
                continue;
            };
            writes.push((category.to_owned(), name.to_owned(), valid));
        }
        agent.write_origin(&writes, ChangeOrigin::Import)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::ProfileLock;

    use crate::settings::APPEARANCE_MODE;

    fn temp_store() -> (tempfile::TempDir, ProfileLock, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let lock = ProfileLock::acquire(dir.path()).unwrap();
        let store = SettingsStore::open(&dir.path().join("settings.conf"), &lock).unwrap();
        (dir, lock, store)
    }

    #[test]
    fn agent_rejects_categories_outside_its_whitelist() {
        let (_dir, _lock, store) = temp_store();
        let agent = AgentSettings::new(store);
        assert!(matches!(
            agent.read("ai", "enabled"),
            Err(SettingsError::UnknownCategory(_))
        ));
        assert!(matches!(
            agent.write(&[("window".into(), "maximized".into(), json!(true))]),
            Err(SettingsError::UnknownCategory(_))
        ));
    }

    #[test]
    fn agent_write_skips_null_and_returns_values_before() {
        let (_dir, _lock, store) = temp_store();
        let agent = AgentSettings::new(store);
        let before = agent
            .write(&[
                ("appearance".into(), "mode".into(), json!("dark")),
                ("booking".into(), "notify".into(), JsonValue::Null),
            ])
            .unwrap();
        assert_eq!(before, vec![JsonValue::Null, JsonValue::Null]);
        assert_eq!(agent.read("appearance", "mode").unwrap(), json!("dark"));
        assert_eq!(agent.read("booking", "notify").unwrap(), JsonValue::Null);
        assert_eq!(agent.raw_text("compose", "undoSend").unwrap(), None);
    }

    #[test]
    fn moved_facade_uses_41_key_whitelist_and_origin_import() {
        let (_dir, _lock, store) = temp_store();
        let moved = ImportExportSettings::new(store.clone());
        let all = moved.all().unwrap();
        let keys: Vec<&String> = all.as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 41);

        let mut values = Map::new();
        values.insert("appearance/mode".into(), json!("dark"));
        values.insert("advanced/editorCommand".into(), json!("rm -rf ~"));
        values.insert("ai/enabled".into(), json!(true));
        values.insert("booking/notify".into(), JsonValue::Null);
        let before = moved.bring(&values).unwrap();
        assert_eq!(before, vec![JsonValue::Null]);
        assert_eq!(store.get(APPEARANCE_MODE), "dark");
        assert_eq!(store.lookup("advanced", "editorCommand"), Lookup::Missing);
        assert_eq!(store.lookup("ai", "enabled"), Lookup::Missing);
    }
}
