//! Toolkit-free Mailbox settings store.
//!
//! Reads and writes the old app's Qt 6.12 `QSettings` INI format, keeps unknown keys and raw
//! `@Variant` values intact, and writes atomically from one background writer thread. Every
//! store open requires the profile writer lock token.

pub mod agent;
pub mod file_keys;
pub mod ini;
pub mod migrations;
pub mod schema;
pub mod variant;

pub use agent::{AGENT_CATEGORIES, AgentSettings, ImportExportSettings, MOVED_CATEGORIES};
pub use schema::*;
pub use variant::{RectF, Variant};

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value as JsonValue;

use super::profile::ProfileLock;

/// One stored value decoded into a typed shape.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Text(String),
    List(Vec<String>),
    VariantMap(BTreeMap<String, Variant>),
    VariantList(Vec<Variant>),
    RectF(RectF),
    /// An unknown special value (`@Variant` type or malformed token) kept verbatim.
    Opaque(String),
}

/// What the file has for one key. The distinctions matter to migrations.
#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    Missing,
    Invalid,
    Null,
    Value(SettingValue),
}

/// Who changed a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOrigin {
    User,
    Agent,
    Import,
    Migration,
    System,
}

/// One changed key in a settings event.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingChange {
    pub category: String,
    pub key: String,
    pub old: Lookup,
    pub new: Lookup,
    pub origin: ChangeOrigin,
}

/// A coherent commit of one or more settings changes.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsEvent {
    pub revision: u64,
    pub changes: Vec<SettingChange>,
}

/// A settings error with a short message safe for logs.
#[derive(Debug)]
pub enum SettingsError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    Encode(String),
    InvalidValue {
        category: String,
        name: String,
        message: String,
    },
    OpaqueValue {
        category: String,
        name: String,
    },
    UnknownCategory(String),
    Writer(String),
    LockPoisoned,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "settings file {}: {source}", path.display()),
            Self::Encode(message) => write!(f, "settings encode: {message}"),
            Self::InvalidValue {
                category,
                name,
                message,
            } => write!(f, "setting {category}/{name}: {message}"),
            Self::OpaqueValue { category, name } => write!(
                f,
                "setting {category}/{name} holds an unknown variant and cannot be changed by type"
            ),
            Self::UnknownCategory(category) => {
                write!(f, "Mailbox has no settings named {category}.")
            }
            Self::Writer(message) => write!(f, "settings writer: {message}"),
            Self::LockPoisoned => write!(f, "settings state lock was poisoned"),
        }
    }
}

impl std::error::Error for SettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

pub(crate) type PathKey = Vec<String>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub lookup: Lookup,
    pub token: String,
}

pub(crate) fn split_path(category: &str, name: &str) -> PathKey {
    let mut path = Vec::new();
    if !category.is_empty() {
        for segment in category.split('/') {
            if !segment.is_empty() {
                path.push(segment.to_owned());
            }
        }
    }
    if !name.is_empty() {
        for segment in name.split('/') {
            if !segment.is_empty() {
                path.push(segment.to_owned());
            }
        }
    }
    path
}

fn path_category_key(path: &PathKey) -> (String, String) {
    if path.len() <= 1 {
        (String::new(), path.first().cloned().unwrap_or_default())
    } else {
        (path[0].clone(), path[1..].join("/"))
    }
}

fn path_display(path: &PathKey) -> String {
    path.join("/")
}

fn invalid_key(category: &str, name: &str) -> SettingsError {
    SettingsError::InvalidValue {
        category: category.to_owned(),
        name: name.to_owned(),
        message: "key name is empty".to_owned(),
    }
}

struct State {
    entries: BTreeMap<PathKey, Entry>,
    revision: u64,
}

struct SubQueue {
    events: VecDeque<SettingsEvent>,
    lagged: bool,
    closed: bool,
}

struct Subscriber {
    queue: Mutex<SubQueue>,
    cv: Condvar,
}

const MAX_SUBSCRIBER_EVENTS: usize = 256;

impl Subscriber {
    fn new() -> Self {
        Self {
            queue: Mutex::new(SubQueue {
                events: VecDeque::new(),
                lagged: false,
                closed: false,
            }),
            cv: Condvar::new(),
        }
    }

    fn push(&self, event: SettingsEvent) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.closed || queue.lagged {
            return;
        }
        if queue.events.len() >= MAX_SUBSCRIBER_EVENTS {
            queue.events.clear();
            queue.lagged = true;
            self.cv.notify_all();
            return;
        }
        queue.events.push_back(event);
        self.cv.notify_all();
    }

    fn close(&self) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.closed = true;
        self.cv.notify_all();
    }
}

/// Why a subscription did not give an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvError {
    /// Events were dropped; read `SettingsStore::snapshot()` then call `resync()`.
    Lagged,
    /// The store was shut down.
    Disconnected,
    Timeout,
}

/// A subscription to settings changes.
pub struct SettingsSubscription {
    subscriber: Arc<Subscriber>,
    store: Weak<Inner>,
}

impl SettingsSubscription {
    /// Take one event if one is ready. `Err(Lagged)` means the caller must re-read a snapshot.
    pub fn try_recv(&self) -> Result<Option<SettingsEvent>, RecvError> {
        let mut queue = self
            .subscriber
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if queue.lagged {
            return Err(RecvError::Lagged);
        }
        if let Some(event) = queue.events.pop_front() {
            return Ok(Some(event));
        }
        if queue.closed || self.store.strong_count() == 0 {
            return Err(RecvError::Disconnected);
        }
        Ok(None)
    }

    /// Block for the next event.
    pub fn recv(&self) -> Result<SettingsEvent, RecvError> {
        if let Some(event) = self.try_recv()? {
            return Ok(event);
        }
        let mut queue = self
            .subscriber
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        loop {
            if queue.lagged {
                return Err(RecvError::Lagged);
            }
            if let Some(event) = queue.events.pop_front() {
                return Ok(event);
            }
            if queue.closed || self.store.strong_count() == 0 {
                return Err(RecvError::Disconnected);
            }
            queue = self
                .subscriber
                .cv
                .wait(queue)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Block up to `timeout` for the next event.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<SettingsEvent, RecvError> {
        let deadline = std::time::Instant::now() + timeout;
        if let Some(event) = self.try_recv()? {
            return Ok(event);
        }
        let mut queue = self
            .subscriber
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        loop {
            if queue.lagged {
                return Err(RecvError::Lagged);
            }
            if let Some(event) = queue.events.pop_front() {
                return Ok(event);
            }
            if queue.closed || self.store.strong_count() == 0 {
                return Err(RecvError::Disconnected);
            }
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err(RecvError::Timeout);
            }
            let (guard, wait) = self
                .subscriber
                .cv
                .wait_timeout(queue, remaining)
                .unwrap_or_else(|e| e.into_inner());
            queue = guard;
            if wait.timed_out() && queue.events.is_empty() && !queue.lagged {
                return Err(RecvError::Timeout);
            }
        }
    }

    /// True when events were dropped and the caller should re-read a snapshot.
    pub fn is_lagged(&self) -> bool {
        self.subscriber
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .lagged
    }

    /// Clear the lagged state after re-reading a snapshot.
    pub fn resync(&self) {
        let mut queue = self
            .subscriber
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        queue.events.clear();
        queue.lagged = false;
    }
}

#[derive(Default)]
struct WriterSignal {
    latest_revision: u64,
    durable_revision: u64,
    attempted_revision: u64,
    shutdown: bool,
    error: Option<(u64, String)>,
}

struct WriterShared {
    signal: Mutex<WriterSignal>,
    cv: Condvar,
}

struct Inner {
    path: PathBuf,
    state: Mutex<State>,
    subscribers: Mutex<Vec<Weak<Subscriber>>>,
    warnings: Vec<String>,
    writer: Arc<WriterShared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Inner {
    fn lock_state(&self) -> Result<std::sync::MutexGuard<'_, State>, SettingsError> {
        self.state.lock().map_err(|_| SettingsError::LockPoisoned)
    }

    fn writer_notify(&self, revision: u64) {
        let mut signal = self.writer.signal.lock().unwrap_or_else(|e| e.into_inner());
        if revision > signal.latest_revision {
            signal.latest_revision = revision;
        }
        self.writer.cv.notify_all();
    }

    fn publish(&self, event: SettingsEvent) {
        let mut subscribers = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        subscribers.retain(|weak| match weak.upgrade() {
            Some(subscriber) => {
                subscriber.push(event.clone());
                true
            }
            None => false,
        });
    }

    fn close_subscribers(&self) {
        let mut subscribers = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        for weak in subscribers.drain(..) {
            if let Some(subscriber) = weak.upgrade() {
                subscriber.close();
            }
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Ok(mut signal) = self.writer.signal.lock() {
            signal.shutdown = true;
            self.writer.cv.notify_all();
        }
        let handle = self.thread.lock().ok().and_then(|mut guard| guard.take());
        if let Some(handle) = handle {
            let _ = handle.join();
        }
        self.close_subscribers();
    }
}

/// Cloneable handle to the single settings store for a profile.
#[derive(Clone)]
pub struct SettingsStore {
    inner: Arc<Inner>,
}

impl SettingsStore {
    /// Open a settings file. Missing files are an empty store. Requires the profile lock token.
    pub fn open(path: &Path, _lock: &ProfileLock) -> Result<SettingsStore, SettingsError> {
        let mut warnings = Vec::new();
        let entries = match fs::read(path) {
            Ok(bytes) => ini::parse_bytes(&bytes, &mut warnings),
            Err(err) if err.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(source) => {
                return Err(SettingsError::Io {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        let inner = Arc::new(Inner {
            path: path.to_path_buf(),
            state: Mutex::new(State {
                entries,
                revision: 0,
            }),
            subscribers: Mutex::new(Vec::new()),
            warnings,
            writer: Arc::new(WriterShared {
                signal: Mutex::new(WriterSignal::default()),
                cv: Condvar::new(),
            }),
            thread: Mutex::new(None),
        });
        let writer = Arc::clone(&inner.writer);
        let weak = Arc::downgrade(&inner);
        let handle = thread::Builder::new()
            .name("mailbox-settings-writer".to_owned())
            .spawn(move || writer_loop(weak, writer))
            .map_err(|err| SettingsError::Writer(format!("start writer thread: {err}")))?;
        *inner
            .thread
            .lock()
            .map_err(|_| SettingsError::LockPoisoned)? = Some(handle);
        Ok(SettingsStore { inner })
    }

    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    /// Non-fatal parser warnings from the opened file.
    pub fn warnings(&self) -> Vec<String> {
        self.inner.warnings.clone()
    }

    pub fn revision(&self) -> u64 {
        self.inner
            .state
            .lock()
            .map(|state| state.revision)
            .unwrap_or(0)
    }

    /// Typed read; missing, invalid, null or malformed values yield the schema default.
    pub fn get<T: SettingType>(&self, key: SettingKey<T>) -> T {
        let lookup = self.lookup(key.category, key.name);
        T::decode(&lookup, key.default)
    }

    /// Typed write with origin `User`. Returns true when the stored value changed.
    pub fn set<T: SettingType>(&self, key: SettingKey<T>, value: T) -> Result<bool, SettingsError> {
        self.set_with_origin(key, value, ChangeOrigin::User)
    }

    pub(crate) fn set_with_origin<T: SettingType>(
        &self,
        key: SettingKey<T>,
        value: T,
        origin: ChangeOrigin,
    ) -> Result<bool, SettingsError> {
        let mut changed = false;
        self.apply_batch(origin, |batch| {
            changed = batch.set(key, value)?;
            Ok(())
        })?;
        Ok(changed)
    }

    /// Serialize `value` as compact JSON and store it in a JSON key.
    pub fn set_json<T: Serialize>(
        &self,
        key: SettingKey<JsonValue>,
        value: &T,
    ) -> Result<bool, SettingsError> {
        let json = serde_json::to_value(value)
            .map_err(|err| SettingsError::Encode(format!("JSON value: {err}")))?;
        self.set(key, json)
    }

    pub fn lookup(&self, category: &str, name: &str) -> Lookup {
        let path = split_path(category, name);
        if path.is_empty() {
            return Lookup::Missing;
        }
        match self.inner.state.lock() {
            Ok(state) => state
                .entries
                .get(&path)
                .map(|entry| entry.lookup.clone())
                .unwrap_or(Lookup::Missing),
            Err(_) => Lookup::Missing,
        }
    }

    /// Raw value token exactly as stored (canonical token for parsed values).
    pub fn get_raw_text(&self, category: &str, name: &str) -> Option<String> {
        let path = split_path(category, name);
        if path.is_empty() {
            return None;
        }
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|state| state.entries.get(&path).map(|entry| entry.token.clone()))
    }

    /// Store a decoded text value, encoded canonically as a scalar.
    pub fn set_raw_text(
        &self,
        category: &str,
        name: &str,
        value: &str,
    ) -> Result<bool, SettingsError> {
        self.set_raw_text_with_origin(category, name, value, ChangeOrigin::User)
    }

    pub(crate) fn set_raw_text_with_origin(
        &self,
        category: &str,
        name: &str,
        value: &str,
        origin: ChangeOrigin,
    ) -> Result<bool, SettingsError> {
        let mut changed = false;
        self.apply_batch(origin, |batch| {
            changed = batch.set_raw_text(category, name, value)?;
            Ok(())
        })?;
        Ok(changed)
    }

    /// Store the `@Invalid()` value (QML `undefined`), keeping the key in the file.
    pub fn set_invalid(&self, category: &str, name: &str) -> Result<bool, SettingsError> {
        let mut changed = false;
        self.apply_batch(ChangeOrigin::User, |batch| {
            changed = batch.set_invalid(category, name)?;
            Ok(())
        })?;
        Ok(changed)
    }

    /// Remove a key and its line. Removing an absent key changes nothing.
    pub fn remove(&self, category: &str, name: &str) -> Result<bool, SettingsError> {
        self.remove_with_origin(category, name, ChangeOrigin::User)
    }

    pub(crate) fn remove_with_origin(
        &self,
        category: &str,
        name: &str,
        origin: ChangeOrigin,
    ) -> Result<bool, SettingsError> {
        let mut existed = false;
        let changed = self.apply_batch(origin, |batch| {
            existed = batch.remove(category, name)?;
            Ok(())
        })?;
        let _ = existed;
        Ok(changed)
    }

    /// Run several changes atomically in memory and emit one event.
    pub fn batch<F>(&self, origin: ChangeOrigin, f: F) -> Result<(), SettingsError>
    where
        F: FnOnce(&mut Batch<'_>) -> Result<(), SettingsError>,
    {
        self.apply_batch(origin, f)?;
        Ok(())
    }

    fn apply_batch<F>(&self, origin: ChangeOrigin, f: F) -> Result<bool, SettingsError>
    where
        F: FnOnce(&mut Batch<'_>) -> Result<(), SettingsError>,
    {
        let mut state = self.inner.lock_state()?;
        let mut batch = Batch::with_working(state.entries.clone());
        f(&mut batch)?;

        let mut keys: Vec<PathKey> = state
            .entries
            .keys()
            .chain(batch.working.keys())
            .cloned()
            .collect();
        keys.sort();
        keys.dedup();

        let mut changes = Vec::new();
        for path in &keys {
            let old = state.entries.get(path);
            let new = batch.working.get(path);
            if old == new {
                continue;
            }
            let (category, key) = path_category_key(path);
            changes.push(SettingChange {
                category,
                key,
                old: old
                    .map(|entry| entry.lookup.clone())
                    .unwrap_or(Lookup::Missing),
                new: new
                    .map(|entry| entry.lookup.clone())
                    .unwrap_or(Lookup::Missing),
                origin,
            });
        }
        if changes.is_empty() {
            return Ok(false);
        }
        for path in keys {
            match batch.working.get(&path).cloned() {
                Some(entry) => {
                    state.entries.insert(path, entry);
                }
                None => {
                    state.entries.remove(&path);
                }
            }
        }
        state.revision = state.revision.saturating_add(1);
        let revision = state.revision;
        self.inner.writer_notify(revision);
        self.inner.publish(SettingsEvent { revision, changes });
        Ok(true)
    }

    /// A snapshot of every entry, keyed by full `category/key` path (or bare global key).
    pub fn snapshot(&self) -> BTreeMap<String, Lookup> {
        let Ok(state) = self.inner.state.lock() else {
            return BTreeMap::new();
        };
        state
            .entries
            .iter()
            .map(|(path, entry)| (path_display(path), entry.lookup.clone()))
            .collect()
    }

    pub fn subscribe(&self) -> SettingsSubscription {
        let subscriber = Arc::new(Subscriber::new());
        self.inner
            .subscribers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Arc::downgrade(&subscriber));
        SettingsSubscription {
            subscriber,
            store: Arc::downgrade(&self.inner),
        }
    }

    /// Wait until every change made before this call is durable on disk.
    pub fn flush(&self) -> Result<(), SettingsError> {
        let target = self.inner.lock_state()?.revision;
        if target == 0 {
            return Ok(());
        }
        let mut signal = self
            .inner
            .writer
            .signal
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if target > signal.latest_revision {
            signal.latest_revision = target;
            self.inner.writer.cv.notify_all();
        }
        loop {
            if signal.durable_revision >= target {
                return Ok(());
            }
            if let Some((revision, message)) = &signal.error
                && *revision >= target
            {
                return Err(SettingsError::Writer(message.clone()));
            }
            if signal.shutdown && signal.attempted_revision >= target {
                return Err(SettingsError::Writer(
                    "writer stopped before saving settings".to_owned(),
                ));
            }
            signal = self
                .inner
                .writer
                .cv
                .wait(signal)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Final flush and writer shutdown.
    pub fn shutdown(self) -> Result<(), SettingsError> {
        let result = self.flush();
        {
            let mut signal = self
                .inner
                .writer
                .signal
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            signal.shutdown = true;
            self.inner.writer.cv.notify_all();
        }
        let handle = self
            .inner
            .thread
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        if let Some(handle) = handle {
            let _ = handle.join();
        }
        self.inner.close_subscribers();
        result
    }
}

/// A pending in-memory transaction passed to `SettingsStore::batch`.
pub struct Batch<'a> {
    working: BTreeMap<PathKey, Entry>,
    _store: std::marker::PhantomData<&'a Inner>,
}

impl<'a> Batch<'a> {
    fn with_working(working: BTreeMap<PathKey, Entry>) -> Self {
        Self {
            working,
            _store: std::marker::PhantomData,
        }
    }

    pub fn lookup(&self, category: &str, name: &str) -> Lookup {
        let path = split_path(category, name);
        if path.is_empty() {
            return Lookup::Missing;
        }
        self.working
            .get(&path)
            .map(|entry| entry.lookup.clone())
            .unwrap_or(Lookup::Missing)
    }

    pub fn get<T: SettingType>(&self, key: SettingKey<T>) -> T {
        let lookup = self.lookup(key.category, key.name);
        T::decode(&lookup, key.default)
    }

    pub fn set<T: SettingType>(
        &mut self,
        key: SettingKey<T>,
        value: T,
    ) -> Result<bool, SettingsError> {
        let path = split_path(key.category, key.name);
        if path.is_empty() {
            return Err(invalid_key(key.category, key.name));
        }
        let current = self
            .working
            .get(&path)
            .map(|entry| entry.lookup.clone())
            .unwrap_or(Lookup::Missing);
        if matches!(current, Lookup::Value(SettingValue::Opaque(_))) {
            if value == T::from_default(key.default) {
                return Ok(false);
            }
            return Err(SettingsError::OpaqueValue {
                category: key.category.to_owned(),
                name: key.name.to_owned(),
            });
        }
        let effective = T::decode(&current, key.default);
        if effective == value {
            return Ok(false);
        }
        let lookup = value.encode(key.kind)?;
        let token = ini::canonical_token(&lookup)?;
        self.working.insert(path, Entry { lookup, token });
        Ok(true)
    }

    pub fn set_raw_text(
        &mut self,
        category: &str,
        name: &str,
        value: &str,
    ) -> Result<bool, SettingsError> {
        let path = split_path(category, name);
        if path.is_empty() {
            return Err(invalid_key(category, name));
        }
        let current = self
            .working
            .get(&path)
            .map(|entry| entry.lookup.clone())
            .unwrap_or(Lookup::Missing);
        if matches!(current, Lookup::Value(SettingValue::Opaque(_))) {
            return Err(SettingsError::OpaqueValue {
                category: category.to_owned(),
                name: name.to_owned(),
            });
        }
        let lookup = Lookup::Value(SettingValue::Text(value.to_owned()));
        if current == lookup {
            return Ok(false);
        }
        let token = ini::canonical_token(&lookup)?;
        self.working.insert(path, Entry { lookup, token });
        Ok(true)
    }

    /// Replace one entry with an already-decoded lookup. Used by agent and import helpers.
    pub(crate) fn set_lookup(
        &mut self,
        category: &str,
        name: &str,
        lookup: Lookup,
    ) -> Result<bool, SettingsError> {
        let path = split_path(category, name);
        if path.is_empty() {
            return Err(invalid_key(category, name));
        }
        let current = self
            .working
            .get(&path)
            .map(|entry| entry.lookup.clone())
            .unwrap_or(Lookup::Missing);
        if matches!(current, Lookup::Value(SettingValue::Opaque(_))) {
            return Err(SettingsError::OpaqueValue {
                category: category.to_owned(),
                name: name.to_owned(),
            });
        }
        if current == lookup {
            return Ok(false);
        }
        let token = ini::canonical_token(&lookup)?;
        self.working.insert(path, Entry { lookup, token });
        Ok(true)
    }

    pub(crate) fn set_invalid(
        &mut self,
        category: &str,
        name: &str,
    ) -> Result<bool, SettingsError> {
        let path = split_path(category, name);
        if path.is_empty() {
            return Err(invalid_key(category, name));
        }
        let current = self
            .working
            .get(&path)
            .map(|entry| entry.lookup.clone())
            .unwrap_or(Lookup::Missing);
        if current == Lookup::Invalid {
            return Ok(false);
        }
        let lookup = Lookup::Invalid;
        let token = ini::canonical_token(&lookup)?;
        self.working.insert(path, Entry { lookup, token });
        Ok(true)
    }

    pub fn remove(&mut self, category: &str, name: &str) -> Result<bool, SettingsError> {
        let path = split_path(category, name);
        if path.is_empty() {
            return Err(invalid_key(category, name));
        }
        Ok(self.working.remove(&path).is_some())
    }
}

fn writer_loop(weak: Weak<Inner>, shared: Arc<WriterShared>) {
    loop {
        let (target, _shutdown) = {
            let mut signal = shared.signal.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if signal.shutdown
                    && (signal.latest_revision <= signal.attempted_revision
                        || signal.latest_revision <= signal.durable_revision)
                {
                    return;
                }
                if signal.latest_revision > signal.attempted_revision {
                    let target = signal.latest_revision;
                    signal.attempted_revision = target;
                    break (target, signal.shutdown);
                }
                signal = shared.cv.wait(signal).unwrap_or_else(|e| e.into_inner());
            }
        };
        let Some(inner) = weak.upgrade() else {
            return;
        };
        let (entries, write_rev) = {
            match inner.state.lock() {
                Ok(state) => (state.entries.clone(), state.revision.max(target)),
                Err(_) => {
                    let mut signal = shared.signal.lock().unwrap_or_else(|e| e.into_inner());
                    signal.error = Some((target, "settings state lock was poisoned".to_owned()));
                    shared.cv.notify_all();
                    continue;
                }
            }
        };
        let result = match ini::serialize_entries(&entries) {
            Ok(bytes) => write_atomic(&inner.path, &bytes),
            Err(err) => Err(err),
        };
        drop(inner);
        let mut signal = shared.signal.lock().unwrap_or_else(|e| e.into_inner());
        match result {
            Ok(()) => {
                if write_rev > signal.durable_revision {
                    signal.durable_revision = write_rev;
                }
                if write_rev > signal.attempted_revision {
                    signal.attempted_revision = write_rev;
                }
                if signal
                    .error
                    .as_ref()
                    .is_some_and(|(revision, _)| *revision <= write_rev)
                {
                    signal.error = None;
                }
            }
            Err(err) => {
                signal.error = Some((write_rev, err.to_string()));
                if write_rev > signal.attempted_revision {
                    signal.attempted_revision = write_rev;
                }
            }
        }
        shared.cv.notify_all();
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("settings.conf");
    let pid = std::process::id();
    let mut attempt = 0u32;
    let (temp_path, mut file) = loop {
        let temp_path = parent.join(format!(".{file_name}.{pid}.{attempt}.tmp"));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&temp_path) {
            Ok(file) => break (temp_path, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                attempt = attempt.saturating_add(1);
                if attempt > 1000 {
                    return Err(SettingsError::Io {
                        path: temp_path,
                        source: err,
                    });
                }
            }
            Err(source) => {
                return Err(SettingsError::Io {
                    path: temp_path,
                    source,
                });
            }
        }
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(source) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
            drop(file);
            let _ = fs::remove_file(&temp_path);
            return Err(SettingsError::Io {
                path: temp_path,
                source,
            });
        }
    }
    let write_result = (|| -> Result<(), SettingsError> {
        file.write_all(bytes).map_err(|source| SettingsError::Io {
            path: temp_path.clone(),
            source,
        })?;
        file.sync_all().map_err(|source| SettingsError::Io {
            path: temp_path.clone(),
            source,
        })?;
        Ok(())
    })();
    if let Err(err) = write_result {
        drop(file);
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }
    drop(file);
    if let Err(source) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(SettingsError::Io {
            path: path.to_path_buf(),
            source,
        });
    }
    if let Ok(dir) = File::open(parent) {
        let _ = dir.sync_all();
    }
    Ok(())
}
