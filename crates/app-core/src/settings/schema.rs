//! The settings schema: 15 categories, 71 keys, their types and defaults.
//!
//! One table is the source for typed access, migrations, agent defaults and import/export
//! validation. Raw access in `SettingsStore` still reaches every key, including unknown ones.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde_json::Value as JsonValue;

use super::variant::{RectF, Variant};
use super::{Lookup, SettingValue, SettingsError, SettingsStore};

/// The stored representation of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    String,
    Bool,
    I64,
    F64,
    Json,
    StringList,
    VariantMap,
    RectF,
    Raw,
}

/// The typed default of one key. Stored-form defaults for JSON are their JSON text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Default {
    Text(&'static str),
    Bool(bool),
    Int(i64),
    Real(f64),
    Json(&'static str),
    List(&'static [&'static str]),
    Map,
    Rect(f64, f64, f64, f64),
}

/// A typed settings key descriptor.
pub struct SettingKey<T> {
    pub category: &'static str,
    pub name: &'static str,
    pub kind: SettingKind,
    pub default: Default,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Clone for SettingKey<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SettingKey<T> {}
impl<T> fmt::Debug for SettingKey<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingKey")
            .field("category", &self.category)
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("default", &self.default)
            .finish()
    }
}

impl<T> SettingKey<T> {
    pub const fn new(
        category: &'static str,
        name: &'static str,
        kind: SettingKind,
        default: Default,
    ) -> Self {
        Self {
            category,
            name,
            kind,
            default,
            _marker: PhantomData,
        }
    }
}

/// Erased metadata of a key, for lookups by category and name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyMeta {
    pub category: &'static str,
    pub name: &'static str,
    pub kind: SettingKind,
    pub default: Default,
}

impl KeyMeta {
    pub fn key(&self) -> String {
        format!("{}/{}", self.category, self.name)
    }
}

macro_rules! schema_keys {
    ($( $konst:ident => $ty:ty, $cat:literal, $name:literal, $kind:ident, $default:expr; )*) => {
        $(
            pub const $konst: SettingKey<$ty> =
                SettingKey::new($cat, $name, SettingKind::$kind, $default);
        )*
        /// All known keys in table order.
        pub const ALL: &[KeyMeta] = &[
            $(
                KeyMeta {
                    category: $cat,
                    name: $name,
                    kind: SettingKind::$kind,
                    default: $default,
                },
            )*
        ];
    };
}

schema_keys! {
    // appearance (17)
    APPEARANCE_MODE => String, "appearance", "mode", String, Default::Text("system");
    APPEARANCE_THEME => String, "appearance", "theme", String, Default::Text("desktop");
    APPEARANCE_THEME_LIGHT => String, "appearance", "themeLight", String, Default::Text("");
    APPEARANCE_LAYOUT => String, "appearance", "layout", String, Default::Text("classic");
    APPEARANCE_READING_PANE => String, "appearance", "readingPane", String, Default::Text("right");
    APPEARANCE_DENSITY => String, "appearance", "density", String, Default::Text("compact");
    APPEARANCE_ACCOUNT_STYLE => String, "appearance", "accountStyle", String, Default::Text("bar");
    APPEARANCE_PREVIEWS => bool, "appearance", "previews", Bool, Default::Bool(true);
    APPEARANCE_DIM_READ_THREADS => bool, "appearance", "dimReadThreads", Bool, Default::Bool(true);
    APPEARANCE_SIDEBAR_COUNTS => String, "appearance", "sidebarCounts", String, Default::Text("new");
    APPEARANCE_RELATIVE_TIMESTAMPS => bool, "appearance", "relativeTimestamps", Bool, Default::Bool(true);
    APPEARANCE_MATCH_HTML_MAIL => bool, "appearance", "matchHtmlMail", Bool, Default::Bool(true);
    APPEARANCE_MOTION => String, "appearance", "motion", String, Default::Text("system");
    APPEARANCE_HIDE_TITLE_BAR => bool, "appearance", "hideTitleBar", Bool, Default::Bool(true);
    APPEARANCE_SMOOTH_SCROLLING => bool, "appearance", "smoothScrolling", Bool, Default::Bool(true);
    APPEARANCE_FONT => String, "appearance", "font", String, Default::Text("");
    APPEARANCE_TEXT_SIZE => String, "appearance", "textSize", String, Default::Text("default");

    // lastShownTheme (2)
    LAST_SHOWN_THEME_DARK => bool, "lastShownTheme", "dark", Bool, Default::Bool(true);
    LAST_SHOWN_THEME_PALETTES => JsonValue, "lastShownTheme", "palettes", Json, Default::Json("{}");

    // advanced (5)
    ADVANCED_PREPARED_PAGES => i64, "advanced", "preparedPages", I64, Default::Int(2);
    ADVANCED_SEARCH_ON_SERVER => bool, "advanced", "searchOnServer", Bool, Default::Bool(true);
    ADVANCED_TEXT_EDITOR => bool, "advanced", "textEditor", Bool, Default::Bool(false);
    ADVANCED_EDITOR_COMMAND => String, "advanced", "editorCommand", String, Default::Text("");
    ADVANCED_EDITOR_EVERY_MESSAGE => bool, "advanced", "editorEveryMessage", Bool, Default::Bool(false);

    // compose (10)
    COMPOSE_DEFAULT_REPLY => String, "compose", "defaultReply", String, Default::Text("reply");
    COMPOSE_MARK_EXTERNAL => bool, "compose", "markExternal", Bool, Default::Bool(false);
    COMPOSE_INTERNAL_DOMAINS => String, "compose", "internalDomains", String, Default::Text("");
    COMPOSE_LAST_FROM => String, "compose", "lastFrom", String, Default::Text("");
    COMPOSE_SHEET_FORMAT_BAR => bool, "compose", "sheetFormatBar", Bool, Default::Bool(true);
    COMPOSE_REPLY_FORMAT_BAR => bool, "compose", "replyFormatBar", Bool, Default::Bool(false);
    COMPOSE_SPELLING => String, "compose", "spelling", String, Default::Text("");
    COMPOSE_PLAIN_TEXT => bool, "compose", "plainText", Bool, Default::Bool(false);
    COMPOSE_UNDO_SEND => i64, "compose", "undoSend", I64, Default::Int(5);
    COMPOSE_SNIPPETS => JsonValue, "compose", "snippets", Json, Default::Json("[]");

    // keyboard (2)
    KEYBOARD_PRESET => String, "keyboard", "preset", String, Default::Text("");
    KEYBOARD_KEYMAP => JsonValue, "keyboard", "keymap", Json, Default::Json("");

    // ai (5)
    AI_ENABLED => bool, "ai", "enabled", Bool, Default::Bool(false);
    AI_BACKEND => String, "ai", "backend", String, Default::Text("");
    AI_MODEL => String, "ai", "model", String, Default::Text("");
    AI_COMMANDS => JsonValue, "ai", "commands", Json, Default::Json("");
    AI_TOOL => String, "ai", "tool", String, Default::Text("");

    // privacy (5)
    PRIVACY_BLOCK_REMOTE_IMAGES => bool, "privacy", "blockRemoteImages", Bool, Default::Bool(true);
    PRIVACY_GRAVATAR => bool, "privacy", "gravatar", Bool, Default::Bool(false);
    PRIVACY_COMPANY_LOGOS => bool, "privacy", "companyLogos", Bool, Default::Bool(false);
    PRIVACY_SENDER_FACES => String, "privacy", "senderFaces", String, Default::Text("initials");
    PRIVACY_IMAGES_FROM => Vec<String>, "privacy", "imagesFrom", StringList, Default::List(&[]);

    // notifications (9)
    NOTIFICATIONS_SCOPE => String, "notifications", "scope", String, Default::Text("people");
    NOTIFICATIONS_ACCOUNT_SCOPES => JsonValue, "notifications", "accountScopes", Json, Default::Json("{}");
    NOTIFICATIONS_LOGIN => bool, "notifications", "login", Bool, Default::Bool(false);
    NOTIFICATIONS_CLOSE_ACTION => String, "notifications", "closeAction", String, Default::Text("background");
    NOTIFICATIONS_EXPLAINED_BACKGROUND => bool, "notifications", "explainedBackground", Bool, Default::Bool(false);
    NOTIFICATIONS_EXPLAINED_DENIAL => bool, "notifications", "explainedDenial", Bool, Default::Bool(false);
    NOTIFICATIONS_VERSION => i64, "notifications", "version", I64, Default::Int(0);
    NOTIFICATIONS_PEOPLE => bool, "notifications", "people", Bool, Default::Bool(true);
    NOTIFICATIONS_MUTED => Vec<String>, "notifications", "muted", StringList, Default::List(&[]);

    // booking (1)
    BOOKING_NOTIFY => bool, "booking", "notify", Bool, Default::Bool(true);

    // viewOptions (1)
    VIEW_OPTIONS_VIEWS => JsonValue, "viewOptions", "views", Json, Default::Json("{}");

    // window (10)
    WINDOW_LAST_MAILBOX => BTreeMap<String, Variant>, "window", "lastMailbox", VariantMap, Default::Map;
    WINDOW_SIDEBAR_EXPANDED => bool, "window", "sidebarExpanded", Bool, Default::Bool(true);
    WINDOW_SIDEBAR_WIDTH => f64, "window", "sidebarWidth", F64, Default::Real(240.0);
    WINDOW_PANE_OPEN => bool, "window", "paneOpen", Bool, Default::Bool(true);
    WINDOW_FULL_VIEW => bool, "window", "fullView", Bool, Default::Bool(false);
    WINDOW_OPEN_ACCOUNTS => JsonValue, "window", "openAccounts", Json, Default::Json("{}");
    WINDOW_LIST_WIDTH => f64, "window", "listWidth", F64, Default::Real(420.0);
    WINDOW_LIST_HEIGHT => f64, "window", "listHeight", F64, Default::Real(330.0);
    WINDOW_NORMAL_BOUNDS => RectF, "window", "normalBounds", RectF, Default::Rect(0.0, 0.0, 0.0, 0.0);
    WINDOW_MAXIMIZED => bool, "window", "maximized", Bool, Default::Bool(false);

    // calendar (1)
    CALENDAR_OPEN_GROUPS => JsonValue, "calendar", "openGroups", Json, Default::Json("[]");

    // search (1)
    SEARCH_RECENT => JsonValue, "search", "recent", Json, Default::Json("[]");

    // signature (1)
    SIGNATURE_AI_TIP_HIDDEN => bool, "signature", "aiTipHidden", Bool, Default::Bool(false);

    // counts (1)
    COUNTS_MARKS => BTreeMap<String, Variant>, "counts", "marks", VariantMap, Default::Map;
}

/// Find the metadata of a known key.
pub fn key_meta(category: &str, name: &str) -> Option<&'static KeyMeta> {
    ALL.iter()
        .find(|k| k.category == category && k.name == name)
}

/// All categories present in the schema.
pub fn categories() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for k in ALL {
        if !out.contains(&k.category) {
            out.push(k.category);
        }
    }
    out
}

/// Qt's shortest decimal formatting for the values QML `property real` stores.
pub fn format_real(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "inf"
        } else {
            "-inf"
        }
        .to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let abs = value.abs();
    if abs < 1e-4 || abs >= 1e16 {
        let sci = format!("{value:e}");
        let (mantissa, exponent) = sci.split_once('e').unwrap_or((&sci, "0"));
        let exp: i32 = exponent.parse().unwrap_or(0);
        return format!(
            "{mantissa}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.unsigned_abs()
        );
    }
    let text = value.to_string();
    if let Some((mantissa, exponent)) = text.split_once('e') {
        let exp: i32 = exponent.parse().unwrap_or(0);
        format!(
            "{mantissa}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.unsigned_abs()
        )
    } else {
        text
    }
}

fn default_json(text: &str) -> JsonValue {
    if text.is_empty() {
        JsonValue::String(String::new())
    } else {
        serde_json::from_str(text).unwrap_or(JsonValue::Null)
    }
}

fn default_list(values: &'static [&'static str]) -> Vec<String> {
    values.iter().map(|s| (*s).to_owned()).collect()
}

/// Typed conversion between a key's value and the store's lookup values.
pub trait SettingType: Clone + PartialEq + Sized {
    fn from_default(default: Default) -> Self;
    fn decode(lookup: &Lookup, default: Default) -> Self;
    fn encode(&self, kind: SettingKind) -> Result<Lookup, SettingsError>;
}

impl SettingType for String {
    fn from_default(default: Default) -> Self {
        match default {
            Default::Text(s) => s.to_owned(),
            _ => String::new(),
        }
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::Text(s)) => s.clone(),
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        Ok(Lookup::Value(SettingValue::Text(self.clone())))
    }
}

impl SettingType for bool {
    fn from_default(default: Default) -> Self {
        matches!(default, Default::Bool(true))
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::Text(s)) if s == "true" => true,
            Lookup::Value(SettingValue::Text(s)) if s == "false" => false,
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        Ok(Lookup::Value(SettingValue::Text(
            if *self { "true" } else { "false" }.to_owned(),
        )))
    }
}

impl SettingType for i64 {
    fn from_default(default: Default) -> Self {
        match default {
            Default::Int(n) => n,
            _ => 0,
        }
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::Text(s)) => s
                .trim()
                .parse()
                .unwrap_or_else(|_| Self::from_default(default)),
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        Ok(Lookup::Value(SettingValue::Text(self.to_string())))
    }
}

impl SettingType for f64 {
    fn from_default(default: Default) -> Self {
        match default {
            Default::Real(n) => n,
            _ => 0.0,
        }
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::Text(s)) => s
                .trim()
                .parse()
                .unwrap_or_else(|_| Self::from_default(default)),
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        Ok(Lookup::Value(SettingValue::Text(format_real(*self))))
    }
}

impl SettingType for JsonValue {
    fn from_default(default: Default) -> Self {
        match default {
            Default::Json(text) => default_json(text),
            Default::Text(text) => default_json(text),
            _ => JsonValue::Null,
        }
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::Text(text)) => {
                if text.trim().is_empty() {
                    return Self::from_default(default);
                }
                match serde_json::from_str(text) {
                    Ok(value) => value,
                    Err(err) => {
                        log::warn!("settings: malformed JSON value: {err}");
                        Self::from_default(default)
                    }
                }
            }
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        let text = serde_json::to_string(self)
            .map_err(|err| SettingsError::Encode(format!("JSON value: {err}")))?;
        Ok(Lookup::Value(SettingValue::Text(text)))
    }
}

impl SettingType for Vec<String> {
    fn from_default(default: Default) -> Self {
        match default {
            Default::List(values) => default_list(values),
            _ => Vec::new(),
        }
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::Text(text)) => vec![text.clone()],
            Lookup::Value(SettingValue::List(items)) => items.clone(),
            Lookup::Invalid | Lookup::Missing | Lookup::Null => Self::from_default(default),
            Lookup::Value(SettingValue::Opaque(_))
            | Lookup::Value(SettingValue::VariantMap(_))
            | Lookup::Value(SettingValue::VariantList(_))
            | Lookup::Value(SettingValue::RectF(_)) => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        if self.is_empty() {
            Ok(Lookup::Invalid)
        } else if self.len() == 1 {
            Ok(Lookup::Value(SettingValue::Text(self[0].clone())))
        } else {
            Ok(Lookup::Value(SettingValue::List(self.clone())))
        }
    }
}

impl SettingType for BTreeMap<String, Variant> {
    fn from_default(_default: Default) -> Self {
        BTreeMap::new()
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::VariantMap(map)) => map.clone(),
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        Ok(Lookup::Value(SettingValue::VariantMap(self.clone())))
    }
}

impl SettingType for RectF {
    fn from_default(default: Default) -> Self {
        match default {
            Default::Rect(x, y, width, height) => RectF::new(x, y, width, height),
            _ => RectF::ZERO,
        }
    }

    fn decode(lookup: &Lookup, default: Default) -> Self {
        match lookup {
            Lookup::Value(SettingValue::RectF(rect)) => *rect,
            _ => Self::from_default(default),
        }
    }

    fn encode(&self, _kind: SettingKind) -> Result<Lookup, SettingsError> {
        Ok(Lookup::Value(SettingValue::RectF(*self)))
    }
}

// ---------------------------------------------------------------------------------------------
// Typed facades for the categories that have helpers in the design. Every other key is reached
// through its SettingKey descriptor above.

/// `appearance.mode` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

impl From<ThemeMode> for String {
    fn from(value: ThemeMode) -> Self {
        value.as_str().to_owned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyScope {
    All,
    People,
    Nothing,
}

impl NotifyScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::People => "people",
            Self::Nothing => "nothing",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "all" => Some(Self::All),
            "people" => Some(Self::People),
            "nothing" => Some(Self::Nothing),
            _ => None,
        }
    }
}

impl From<NotifyScope> for String {
    fn from(value: NotifyScope) -> Self {
        value.as_str().to_owned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountNotifyScope {
    Same,
    All,
    People,
    Nothing,
}

impl AccountNotifyScope {
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Same => None,
            Self::All => Some("all"),
            Self::People => Some("people"),
            Self::Nothing => Some("nothing"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Background,
    Quit,
}

impl CloseAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Quit => "quit",
        }
    }
}

#[derive(Clone)]
pub struct AppearanceSettings {
    store: SettingsStore,
}

impl AppearanceSettings {
    pub fn new(store: SettingsStore) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    pub fn mode(&self) -> ThemeMode {
        ThemeMode::parse(&self.store.get(APPEARANCE_MODE)).unwrap_or(ThemeMode::System)
    }

    pub fn set_mode(&self, value: ThemeMode) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_MODE, value.as_str().to_owned())
    }

    pub fn theme(&self) -> String {
        self.store.get(APPEARANCE_THEME)
    }

    pub fn set_theme(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_THEME, value.to_owned())
    }

    pub fn theme_light(&self) -> String {
        self.store.get(APPEARANCE_THEME_LIGHT)
    }

    pub fn set_theme_light(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_THEME_LIGHT, value.to_owned())
    }

    pub fn layout(&self) -> String {
        self.store.get(APPEARANCE_LAYOUT)
    }

    pub fn set_layout(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_LAYOUT, value.to_owned())
    }

    pub fn reading_pane(&self) -> String {
        self.store.get(APPEARANCE_READING_PANE)
    }

    pub fn set_reading_pane(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_READING_PANE, value.to_owned())
    }

    pub fn density(&self) -> String {
        self.store.get(APPEARANCE_DENSITY)
    }

    pub fn set_density(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_DENSITY, value.to_owned())
    }

    pub fn account_style(&self) -> String {
        self.store.get(APPEARANCE_ACCOUNT_STYLE)
    }

    pub fn set_account_style(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_ACCOUNT_STYLE, value.to_owned())
    }

    pub fn previews(&self) -> bool {
        self.store.get(APPEARANCE_PREVIEWS)
    }

    pub fn set_previews(&self, value: bool) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_PREVIEWS, value)
    }

    pub fn dim_read_threads(&self) -> bool {
        self.store.get(APPEARANCE_DIM_READ_THREADS)
    }

    pub fn set_dim_read_threads(&self, value: bool) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_DIM_READ_THREADS, value)
    }

    pub fn sidebar_counts(&self) -> String {
        self.store.get(APPEARANCE_SIDEBAR_COUNTS)
    }

    pub fn set_sidebar_counts(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_SIDEBAR_COUNTS, value.to_owned())
    }

    pub fn relative_timestamps(&self) -> bool {
        self.store.get(APPEARANCE_RELATIVE_TIMESTAMPS)
    }

    pub fn set_relative_timestamps(&self, value: bool) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_RELATIVE_TIMESTAMPS, value)
    }

    pub fn match_html_mail(&self) -> bool {
        self.store.get(APPEARANCE_MATCH_HTML_MAIL)
    }

    pub fn set_match_html_mail(&self, value: bool) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_MATCH_HTML_MAIL, value)
    }

    pub fn motion(&self) -> String {
        self.store.get(APPEARANCE_MOTION)
    }

    pub fn set_motion(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_MOTION, value.to_owned())
    }

    pub fn hide_title_bar(&self) -> bool {
        self.store.get(APPEARANCE_HIDE_TITLE_BAR)
    }

    pub fn set_hide_title_bar(&self, value: bool) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_HIDE_TITLE_BAR, value)
    }

    pub fn smooth_scrolling(&self) -> bool {
        self.store.get(APPEARANCE_SMOOTH_SCROLLING)
    }

    pub fn set_smooth_scrolling(&self, value: bool) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_SMOOTH_SCROLLING, value)
    }

    pub fn font(&self) -> String {
        self.store.get(APPEARANCE_FONT)
    }

    pub fn set_font(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_FONT, value.to_owned())
    }

    pub fn text_size(&self) -> String {
        self.store.get(APPEARANCE_TEXT_SIZE)
    }

    pub fn set_text_size(&self, value: &str) -> Result<bool, SettingsError> {
        self.store.set(APPEARANCE_TEXT_SIZE, value.to_owned())
    }
}

/// The JSON key `accountScopes` uses for one account: `JSON.stringify([id, address])`.
pub fn account_key(id: i64, address: &str) -> String {
    serde_json::json!([id, address]).to_string()
}

#[derive(Clone)]
pub struct NotificationSettings {
    store: SettingsStore,
}

impl NotificationSettings {
    pub fn new(store: SettingsStore) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    pub fn scope(&self) -> NotifyScope {
        NotifyScope::parse(&self.store.get(NOTIFICATIONS_SCOPE)).unwrap_or(NotifyScope::People)
    }

    pub fn set_scope(&self, value: NotifyScope) -> Result<bool, SettingsError> {
        self.store
            .set(NOTIFICATIONS_SCOPE, value.as_str().to_owned())
    }

    pub fn account_scope(&self, id: i64, address: &str) -> AccountNotifyScope {
        let scopes = self.store.get(NOTIFICATIONS_ACCOUNT_SCOPES);
        let key = account_key(id, address);
        match scopes
            .as_object()
            .and_then(|map| map.get(&key))
            .and_then(|value| value.as_str())
        {
            Some("all") => AccountNotifyScope::All,
            Some("people") => AccountNotifyScope::People,
            Some("nothing") => AccountNotifyScope::Nothing,
            _ => AccountNotifyScope::Same,
        }
    }

    pub fn set_account_scope(
        &self,
        id: i64,
        address: &str,
        value: AccountNotifyScope,
    ) -> Result<bool, SettingsError> {
        let current = self.store.get(NOTIFICATIONS_ACCOUNT_SCOPES);
        let mut map = current.as_object().cloned().unwrap_or_default();
        let key = account_key(id, address);
        match value.as_str() {
            Some(choice) => {
                map.insert(key, JsonValue::String(choice.to_owned()));
            }
            None => {
                map.remove(&key);
            }
        }
        self.store
            .set(NOTIFICATIONS_ACCOUNT_SCOPES, JsonValue::Object(map))
    }

    pub fn login(&self) -> bool {
        self.store.get(NOTIFICATIONS_LOGIN)
    }

    pub fn set_login(&self, on: bool) -> Result<bool, SettingsError> {
        self.store.set(NOTIFICATIONS_LOGIN, on)
    }

    pub fn close_action(&self) -> CloseAction {
        match self.store.get(NOTIFICATIONS_CLOSE_ACTION).as_str() {
            "quit" => CloseAction::Quit,
            _ => CloseAction::Background,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_has_fifteen_categories_and_seventy_one_unique_keys() {
        assert_eq!(ALL.len(), 71);
        let cats = categories();
        assert_eq!(cats.len(), 15);
        let mut keys: Vec<String> = ALL.iter().map(|k| k.key()).collect();
        keys.sort();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }

    #[test]
    fn real_formatting_matches_qt_values() {
        assert_eq!(format_real(248.0), "248");
        assert_eq!(format_real(248.5), "248.5");
        assert_eq!(format_real(260.5), "260.5");
        assert_eq!(format_real(360.5), "360.5");
        assert_eq!(format_real(0.00001), "1e-05");
        assert_eq!(format_real(2.0), "2");
        assert_eq!(format_real(1.5), "1.5");
        assert_eq!(format_real(0.1), "0.1");
        assert_eq!(format_real(0.0), "0");
    }
}
