//! The agent and import/export facades over the single settings store.
//!
//! `AgentSettings` keeps the old QML `AgentSettings.read`/`write` contract: missing, `@Invalid()`
//! and null values read as null; null writes are skipped; results report the values before the
//! write. `ImportExportSettings` exposes the 41-key file whitelist as one JSON object.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value as JsonValue, json};

use super::file_keys;
use super::schema::{Default, SettingKey, SettingKind, SettingType};
use super::variant::{RectF, Variant};
use super::{AI_BACKEND, AI_COMMANDS, AI_ENABLED, AI_MODEL, AI_TOOL, Batch, ChangeOrigin, Lookup, SettingValue, SettingsError, SettingsStore};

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



/// One known AI backend: its stable id, display name and the pages/commands of its tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiBackendInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub install: &'static str,
    pub sign_in: &'static str,
}

/// The AI tools Mailbox knows, in the order the settings page shows them.
pub const AI_BACKENDS: [AiBackendInfo; 4] = [
    AiBackendInfo {
        id: "claude",
        name: "Claude Code",
        install: "https://code.claude.com/docs/en/setup",
        sign_in: "claude auth login",
    },
    AiBackendInfo {
        id: "codex",
        name: "Codex",
        install: "https://developers.openai.com/codex/cli",
        sign_in: "codex login",
    },
    AiBackendInfo {
        id: "opencode",
        name: "OpenCode",
        install: "https://opencode.ai/docs",
        sign_in: "opencode auth login",
    },
    AiBackendInfo {
        id: "agy",
        name: "Antigravity",
        install: "https://antigravity.google/docs/cli",
        sign_in: "agy",
    },
];

/// The `ai` settings category: whether AI is on, the chosen backend and model, and each
/// backend's command, all in the one profile settings store.
#[derive(Clone)]
pub struct AiSettings {
    store: SettingsStore,
}

impl AiSettings {
    pub fn new(store: SettingsStore) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    pub fn enabled(&self) -> bool {
        self.store.get(AI_ENABLED)
    }

    pub fn set_enabled(&self, on: bool) -> Result<bool, SettingsError> {
        self.store.set(AI_ENABLED, on)
    }

    pub fn backend(&self) -> String {
        let chosen = self.store.get(AI_BACKEND);
        if !chosen.is_empty() {
            return chosen;
        }
        // Older profiles kept the choice in `tool`.
        self.store.get(AI_TOOL)
    }

    pub fn set_backend(&self, id: &str) -> Result<bool, SettingsError> {
        self.store.set(AI_BACKEND, id.to_owned())
    }

    pub fn model(&self) -> String {
        self.store.get(AI_MODEL)
    }

    pub fn set_model(&self, id: &str) -> Result<bool, SettingsError> {
        self.store.set(AI_MODEL, id.to_owned())
    }

    /// Each backend's own command, as the JSON object the settings page keeps.
    pub fn commands(&self) -> BTreeMap<String, String> {
        let mut commands = BTreeMap::new();
        match self.store.lookup("ai", "commands") {
            Lookup::Value(SettingValue::Text(text)) => {
                if let Ok(map) =
                    serde_json::from_str::<BTreeMap<String, String>>(text.trim())
                {
                    commands.extend(map);
                }
            }
            Lookup::Value(SettingValue::VariantMap(map)) => {
                for (key, value) in map {
                    if let Variant::String(text) = value {
                        commands.insert(key, text);
                    }
                }
            }
            _ => {}
        }
        commands
    }

    /// The command of one backend, or empty when it uses the default search.
    pub fn command(&self, backend: &str) -> String {
        self.commands().remove(backend).unwrap_or_default()
    }

    /// Saves (or clears, for an empty command) one backend's command. Keeps the same JSON
    /// text shape the settings page writes.
    pub fn set_command(&self, backend: &str, command: Option<&str>) -> Result<bool, SettingsError> {
        let mut commands = self.commands();
        let text = command.map(str::trim).unwrap_or("");
        if text.is_empty() {
            if commands.remove(backend).is_none() {
                return Ok(false);
            }
        } else {
            if commands.get(backend).map(String::as_str) == Some(text) {
                return Ok(false);
            }
            commands.insert(backend.to_owned(), text.to_owned());
        }
        if commands.is_empty() {
            return self.store.set_raw_text("ai", "commands", "");
        }
        let json = serde_json::to_string(&commands)
            .map_err(|err| SettingsError::Encode(format!("commands: {err}")))?;
        self.store.set_raw_text("ai", "commands", &json)
    }
}

// ---- Agent store (agents.sqlite, shared with the MCP server) ----

pub const AGENT_KEY_PREFIX: &str = "hbk_";
const AGENT_KEY_LENGTH: usize = 24;
const AGENT_KEY_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
/// The kinds of agent a person can connect.
pub const AGENT_KINDS: &[&str] = &["claude", "codex", "opencode", "agy", "other"];

/// One stored agent. `used` is the last call time in Unix milliseconds, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAgent {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub key_made: i64,
    pub made: i64,
    pub used: Option<i64>,
    pub access: crate::agent_access::Access,
}

/// One line of an agent's recent activity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredActivity {
    pub id: i64,
    pub agent: i64,
    pub at: i64,
    pub icon: String,
    pub text: String,
    pub accounts: String,
    pub undoable: bool,
    pub undone: bool,
    pub open: Option<String>,
}

/// A new agent key: `hbk_` and 24 characters of the agent alphabet (~143 bits).
pub fn new_agent_key() -> std::io::Result<String> {
    let mut key = String::from(AGENT_KEY_PREFIX);
    while key.len() < AGENT_KEY_PREFIX.len() + AGENT_KEY_LENGTH {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
        key.extend(
            bytes
                .iter()
                .filter(|&&b| b < 248)
                .map(|&b| AGENT_KEY_ALPHABET[usize::from(b % 62)] as char)
                .take(AGENT_KEY_PREFIX.len() + AGENT_KEY_LENGTH - key.len()),
        );
    }
    Ok(key)
}

/// A key's stored hash: lowercase SHA-256 hex.
pub fn hash_agent_key(key: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(key.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn well_formed_agent_key(key: &str) -> bool {
    key.len() <= 64
        && key
            .strip_prefix(AGENT_KEY_PREFIX)
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| AGENT_KEY_ALPHABET.contains(&b)))
}

const AGENT_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS agents (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    key_hash TEXT NOT NULL UNIQUE,
    key_made INTEGER NOT NULL,
    made INTEGER NOT NULL,
    used INTEGER,
    access TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS activity (
    id INTEGER PRIMARY KEY,
    agent INTEGER NOT NULL,
    at INTEGER NOT NULL,
    icon TEXT NOT NULL,
    text TEXT NOT NULL,
    accounts TEXT NOT NULL,
    undo TEXT,
    undone INTEGER NOT NULL DEFAULT 0,
    open TEXT,
    reads INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS activity_agent ON activity(agent, at);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

pub fn now_agent_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn agent_error(e: impl std::fmt::Display) -> String {
    format!("agents: {e}")
}

/// Where the agent file lives for the current mail service: beside the mail store, or its demo
/// copy. Matches the Qt app's path.
pub fn agent_store_path(service: &crate::service::Service) -> PathBuf {
    if service.is_demo() {
        return mailbox_core::profile::home().join("agents-demo.sqlite");
    }
    crate::service::Mode::chosen_data()
        .unwrap_or_else(mailbox_core::profile::home)
        .join("agents.sqlite")
}

/// The agent store in `agents.sqlite`: name, key hash, access, allowed switch and activity.
#[derive(Debug, Clone)]
pub struct AgentStore {
    path: PathBuf,
}

impl AgentStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(agent_error)?;
        }
        let store = Self {
            path: path.to_path_buf(),
        };
        store.conn()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn conn(&self) -> Result<Connection, String> {
        let conn = Connection::open(&self.path).map_err(agent_error)?;
        conn.execute_batch(AGENT_SCHEMA).map_err(agent_error)?;
        Ok(conn)
    }

    pub fn allowed(&self) -> bool {
        self.conn()
            .ok()
            .and_then(|conn| {
                conn.query_row(
                    "SELECT value FROM settings WHERE key='allow'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .ok()
                .flatten()
            })
            .is_some_and(|value| value == "1")
    }

    pub fn set_allowed(&self, allowed: bool) -> Result<(), String> {
        self.conn()?
            .execute(
                "INSERT INTO settings(key,value) VALUES('allow',?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [if allowed { "1" } else { "0" }],
            )
            .map_err(agent_error)?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<StoredAgent>, String> {
        let conn = self.conn()?;
        let mut query = conn
            .prepare(
                "SELECT id,name,kind,key_made,made,used,access FROM agents ORDER BY made, id",
            )
            .map_err(agent_error)?;
        let rows = query
            .query_map([], read_agent)
            .map_err(agent_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(agent_error)?;
        Ok(rows)
    }

    pub fn agent(&self, id: i64) -> Result<Option<StoredAgent>, String> {
        self.conn()?
            .query_row(
                "SELECT id,name,kind,key_made,made,used,access FROM agents WHERE id=?",
                [id],
                read_agent,
            )
            .optional()
            .map_err(agent_error)
    }

    /// Makes an agent and its key; the key exists outside the store only in this answer.
    pub fn add(
        &self,
        name: &str,
        kind: &str,
        access: &crate::agent_access::Access,
    ) -> Result<(StoredAgent, String), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err("Enter a name of at most 60 characters.".into());
        }
        if !AGENT_KINDS.contains(&kind) {
            return Err("Choose a known agent kind.".into());
        }
        let key = new_agent_key().map_err(agent_error)?;
        let now = now_agent_ms();
        let access_json = serde_json::to_string(access).map_err(agent_error)?;
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO agents(name,kind,key_hash,key_made,made,access) VALUES (?,?,?,?,?,?)",
            params![name, kind, hash_agent_key(&key), now, now, access_json],
        )
        .map_err(agent_error)?;
        let id = conn.last_insert_rowid();
        drop(conn);
        let agent = self
            .agent(id)?
            .ok_or_else(|| "agents: the new agent did not save.".to_string())?;
        Ok((agent, key))
    }

    pub fn new_key(&self, id: i64) -> Result<String, String> {
        let key = new_agent_key().map_err(agent_error)?;
        let changed = self
            .conn()?
            .execute(
                "UPDATE agents SET key_hash=?, key_made=? WHERE id=?",
                params![hash_agent_key(&key), now_agent_ms(), id],
            )
            .map_err(agent_error)?;
        if changed == 0 {
            return Err("This agent is removed.".into());
        }
        Ok(key)
    }

    pub fn remove(&self, id: i64) -> Result<(), String> {
        self.conn()?
            .execute("DELETE FROM agents WHERE id=?", [id])
            .map_err(agent_error)?;
        Ok(())
    }

    pub fn set_access(
        &self,
        id: i64,
        access: &crate::agent_access::Access,
    ) -> Result<(), String> {
        let access_json = serde_json::to_string(access).map_err(agent_error)?;
        let changed = self
            .conn()?
            .execute(
                "UPDATE agents SET access=? WHERE id=?",
                params![access_json, id],
            )
            .map_err(agent_error)?;
        if changed == 0 {
            return Err("This agent is removed.".into());
        }
        Ok(())
    }

    /// The agent's activity, newest first, within the last 30 days.
    pub fn activity(&self, agent: i64, limit: u32) -> Result<Vec<StoredActivity>, String> {
        const DAY_MS: i64 = 86_400_000;
        let conn = self.conn()?;
        let mut query = conn
            .prepare(
                "SELECT id,agent,at,icon,text,accounts,undo IS NOT NULL,undone,open FROM activity
                 WHERE agent=? AND at>=? ORDER BY at DESC, id DESC LIMIT ?",
            )
            .map_err(agent_error)?;
        let rows = query
            .query_map(
                params![agent, now_agent_ms() - 30 * DAY_MS, limit],
                |r| {
                    let undone: bool = r.get(7)?;
                    Ok(StoredActivity {
                        id: r.get(0)?,
                        agent: r.get(1)?,
                        at: r.get(2)?,
                        icon: r.get(3)?,
                        text: r.get(4)?,
                        accounts: r.get(5)?,
                        undoable: r.get::<_, bool>(6)? && !undone,
                        undone,
                        open: r.get(8)?,
                    })
                },
            )
            .map_err(agent_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(agent_error)?;
        Ok(rows)
    }
}

fn read_agent(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredAgent> {
    let access: String = row.get(6)?;
    let access = serde_json::from_str::<crate::agent_access::Access>(&access).unwrap_or_default();
    Ok(StoredAgent {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        key_made: row.get(3)?,
        made: row.get(4)?,
        used: row.get(5)?,
        access,
    })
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


#[cfg(test)]
mod ai_and_agent_tests {
    use super::*;
    use crate::profile::ProfileLock;
    use crate::agent_access::Access;

    fn temp_store() -> (tempfile::TempDir, ProfileLock, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let lock = ProfileLock::acquire(dir.path()).unwrap();
        let store = SettingsStore::open(&dir.path().join("settings.conf"), &lock).unwrap();
        (dir, lock, store)
    }

    #[test]
    fn ai_settings_round_trip_and_commands_map() {
        let (_dir, _lock, store) = temp_store();
        let ai = AiSettings::new(store.clone());
        assert!(!ai.enabled());
        assert_eq!(ai.backend(), "");
        assert_eq!(ai.model(), "");
        assert!(ai.set_enabled(true).unwrap());
        assert!(ai.set_backend("codex").unwrap());
        assert!(ai.set_model("default").unwrap());
        assert_eq!(ai.command("codex"), "");
        assert!(ai.set_command("codex", Some("/opt/codex")).unwrap());
        assert_eq!(ai.command("codex"), "/opt/codex");
        assert_eq!(ai.command("claude"), "");
        assert!(!ai.set_command("codex", Some("/opt/codex")).unwrap());
        assert!(ai.set_command("codex", None).unwrap());
        assert_eq!(ai.command("codex"), "");
        assert_eq!(ai.commands().len(), 0);
        let reopened = AiSettings::new(store.clone());
        assert!(reopened.enabled());
        assert_eq!(reopened.backend(), "codex");
        assert_eq!(reopened.model(), "default");
    }

    #[test]
    fn agent_keys_follow_the_mcp_rules_and_store_round_trips_in_temp() {
        let key = new_agent_key().unwrap();
        assert!(key.starts_with("hbk_"));
        assert_eq!(key.len(), AGENT_KEY_PREFIX.len() + AGENT_KEY_LENGTH);
        assert!(well_formed_agent_key(&key));
        assert!(!well_formed_agent_key("hbk_"));
        assert!(!well_formed_agent_key("sk-abc"));
        assert_eq!(hash_agent_key(&key).len(), 64);
        assert_ne!(hash_agent_key(&key), hash_agent_key(&new_agent_key().unwrap()));

        let dir = tempfile::tempdir().unwrap();
        let store = AgentStore::open(&dir.path().join("agents.sqlite")).unwrap();
        assert!(!store.allowed());
        store.set_allowed(true).unwrap();
        assert!(store.allowed());
        let mut access = Access::default();
        access.accounts.insert("1".into(), vec!["read".into(), "see".into()]);
        let (agent, secret) = store.add("Claude Code", "claude", &access).unwrap();
        assert_eq!(agent.name, "Claude Code");
        assert_eq!(agent.kind, "claude");
        assert_eq!(agent.access, access);
        assert!(!secret.is_empty());
        let fresh = store.new_key(agent.id).unwrap();
        assert_ne!(fresh, secret);
        let changed = Access::default();
        store.set_access(agent.id, &changed).unwrap();
        assert_eq!(store.agent(agent.id).unwrap().unwrap().access, changed);
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert!(store.add("", "claude", &access).is_err());
        assert!(store.add("X", "unknown", &access).is_err());
        store.remove(agent.id).unwrap();
        assert!(store.list().unwrap().is_empty());
    }
}
