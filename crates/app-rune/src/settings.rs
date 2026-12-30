//! Settings screen for the Phase 5 Rune app.
//!
//! The module owns the settings screen state, the decision rules for each change, and a
//! token-driven Rune view. It reads and writes the existing profile store through
//! `mailbox_app_core::settings` (`SettingsStore`, `AppearanceSettings` and the typed schema
//! keys). A demo or no-profile run keeps the same controls in memory and reports session-only
//! writes. No Qt or QML code is involved.
//!
//! # Integration steps
//!
//! 1. Add `mod settings;` to `crates/app-rune/src/main.rs`.
//! 2. Add `pub settings: settings::SettingsState` to the shell `State`. Build it with
//!    `SettingsState::from_optional_store(store, demo)` when the profile store is available,
//!    or `SettingsState::demo()` / `SettingsState::in_memory()` when it is not.
//! 3. Implement [`SettingsHost`] for `State`: return the embedded state from `settings` and
//!    `settings_mut`, and in `settings_applied` forward `SettingsChange::Mode`, `Layout`,
//!    `Density` and `TextSize` to `State::set_dark`, `State::set_layout`,
//!    `State.density` and `State.text_scale`.
//! 4. Render the screen with `settings::view(state, SettingsContext::new(state.palette(),
//!    state.text_scale))`. Pass `with_loading(true)` while a slow load is in flight and
//!    `with_accounts(&accounts)` to fill the Accounts section.
//! 5. Keep the screen behind a route flag or overlay in `shell.rs`; the view fills its host.
//!
//! Under `--demo` there is no profile lock or store, so every control changes only the
//! in-memory [`SettingsState`] and every write reports "Saved for this session".

pub mod strings;
mod controls;
mod section;
mod view;

pub use section::Section;
pub use view::{frame_with_body, view};

use std::collections::BTreeMap;

use rune::Color;

use mailbox_app_core::settings::{
    ADVANCED_EDITOR_COMMAND, ADVANCED_EDITOR_EVERY_MESSAGE, ADVANCED_PREPARED_PAGES,
    ADVANCED_SEARCH_ON_SERVER, ADVANCED_TEXT_EDITOR, AI_BACKEND, AI_ENABLED,
    APPEARANCE_ACCOUNT_STYLE, APPEARANCE_DENSITY, APPEARANCE_DIM_READ_THREADS, APPEARANCE_FONT,
    APPEARANCE_HIDE_TITLE_BAR, APPEARANCE_LAYOUT, APPEARANCE_MATCH_HTML_MAIL, APPEARANCE_MODE,
    APPEARANCE_MOTION, APPEARANCE_READING_PANE, APPEARANCE_RELATIVE_TIMESTAMPS,
    APPEARANCE_SIDEBAR_COUNTS, APPEARANCE_SMOOTH_SCROLLING, APPEARANCE_TEXT_SIZE,
    AccountNotifyScope, AppearanceSettings, BOOKING_NOTIFY, COMPOSE_DEFAULT_REPLY,
    COMPOSE_INTERNAL_DOMAINS, COMPOSE_MARK_EXTERNAL, COMPOSE_PLAIN_TEXT, COMPOSE_SNIPPETS,
    COMPOSE_UNDO_SEND, Lookup, NOTIFICATIONS_ACCOUNT_SCOPES, NOTIFICATIONS_CLOSE_ACTION,
    NOTIFICATIONS_LOGIN, NOTIFICATIONS_PEOPLE, NOTIFICATIONS_SCOPE, NotifyScope,
    PRIVACY_BLOCK_REMOTE_IMAGES, PRIVACY_COMPANY_LOGOS, PRIVACY_GRAVATAR, PRIVACY_SENDER_FACES,
    SettingValue, SettingsError, SettingsStore, ThemeMode,
};
use mailbox_ui_rune::{Layout, Palette};
use rune::TextEdit;
use serde_json::{json, Value as JsonValue};

/// Thread-list density as stored in `appearance/density`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    Compact,
    Comfortable,
}

impl Density {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Comfortable => "comfortable",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact => strings::COMPACT,
            Self::Comfortable => strings::COMFORTABLE,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "compact" => Some(Self::Compact),
            "comfortable" => Some(Self::Comfortable),
            _ => None,
        }
    }
}

/// Interface text size as stored in `appearance/textSize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSize {
    Smaller,
    Default,
    Larger,
}

impl TextSize {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Smaller => "smaller",
            Self::Default => "default",
            Self::Larger => "larger",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Smaller => strings::SMALLER,
            Self::Default => strings::DEFAULT,
            Self::Larger => strings::LARGER,
        }
    }

    pub const fn scale(self) -> f32 {
        match self {
            Self::Smaller => 0.92,
            Self::Default => 1.0,
            Self::Larger => 1.125,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "smaller" => Some(Self::Smaller),
            "default" => Some(Self::Default),
            "larger" => Some(Self::Larger),
            _ => None,
        }
    }
}

/// Where the thread pane sits in the mail window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingPane {
    Right,
    Bottom,
}

impl ReadingPane {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Bottom => "bottom",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Right => strings::READING_PANE_RIGHT,
            Self::Bottom => strings::READING_PANE_BOTTOM,
        }
    }

    pub const fn detail(self) -> &'static str {
        match self {
            Self::Right => strings::READING_PANE_RIGHT_DETAIL,
            Self::Bottom => strings::READING_PANE_BOTTOM_DETAIL,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "right" => Some(Self::Right),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }
}

/// How the sidebar counts mail per folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarCounts {
    New,
    Unread,
}

impl SidebarCounts {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Unread => "unread",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::New => strings::SIDEBAR_COUNTS_NEW,
            Self::Unread => strings::SIDEBAR_COUNTS_UNREAD,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::New => strings::SIDEBAR_COUNTS_NEW_DESC,
            Self::Unread => strings::SIDEBAR_COUNTS_UNREAD_DESC,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::New => Self::Unread,
            Self::Unread => Self::New,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "new" => Some(Self::New),
            "unread" => Some(Self::Unread),
            _ => None,
        }
    }
}

/// How much motion Mailbox uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionPreference {
    System,
    Full,
    Reduced,
}

impl MotionPreference {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Full => "full",
            Self::Reduced => "reduced",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => strings::MOTION_SYSTEM,
            Self::Full => strings::MOTION_FULL,
            Self::Reduced => strings::MOTION_REDUCED,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "full" => Some(Self::Full),
            "reduced" => Some(Self::Reduced),
            _ => None,
        }
    }
}

/// What Mailbox does when the main window closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    Background,
    Quit,
}

impl CloseAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Quit => "quit",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Background => strings::CLOSE_ACTION_BACKGROUND,
            Self::Quit => strings::CLOSE_ACTION_QUIT,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Background => strings::CLOSE_ACTION_BACKGROUND_DESC,
            Self::Quit => strings::CLOSE_ACTION_QUIT_DESC,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Background => Self::Quit,
            Self::Quit => Self::Background,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "background" => Some(Self::Background),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }
}

/// How lists with more than one account mark each thread's account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountStyle {
    Bar,
    Dot,
    Icon,
    Avatar,
}

impl AccountStyle {
    pub const ALL: [AccountStyle; 4] = [
        AccountStyle::Bar,
        AccountStyle::Dot,
        AccountStyle::Icon,
        AccountStyle::Avatar,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Dot => "dot",
            Self::Icon => "icon",
            Self::Avatar => "avatar",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Bar => strings::ACCOUNT_STYLE_BAR,
            Self::Dot => strings::ACCOUNT_STYLE_DOT,
            Self::Icon => strings::ACCOUNT_STYLE_ICON,
            Self::Avatar => strings::ACCOUNT_STYLE_AVATAR,
        }
    }

    pub const fn detail(self) -> &'static str {
        match self {
            Self::Bar => strings::ACCOUNT_STYLE_BAR_DETAIL,
            Self::Dot => strings::ACCOUNT_STYLE_DOT_DETAIL,
            Self::Icon => strings::ACCOUNT_STYLE_ICON_DETAIL,
            Self::Avatar => strings::ACCOUNT_STYLE_AVATAR_DETAIL,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Bar => Self::Dot,
            Self::Dot => Self::Icon,
            Self::Icon => Self::Avatar,
            Self::Avatar => Self::Bar,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "bar" => Some(Self::Bar),
            "dot" => Some(Self::Dot),
            "icon" => Some(Self::Icon),
            "avatar" => Some(Self::Avatar),
            _ => None,
        }
    }
}

/// The picture drawn for a sender with no photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarStyle {
    Initials,
    Notionists,
    Lorelei,
    OpenPeeps,
    Adventurer,
    Micah,
    Thumbs,
    BigSmile,
}

impl AvatarStyle {
    pub const ALL: [AvatarStyle; 8] = [
        AvatarStyle::Initials,
        AvatarStyle::Notionists,
        AvatarStyle::Lorelei,
        AvatarStyle::OpenPeeps,
        AvatarStyle::Adventurer,
        AvatarStyle::Micah,
        AvatarStyle::Thumbs,
        AvatarStyle::BigSmile,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Initials => "initials",
            Self::Notionists => "notionists",
            Self::Lorelei => "lorelei",
            Self::OpenPeeps => "open-peeps",
            Self::Adventurer => "adventurer",
            Self::Micah => "micah",
            Self::Thumbs => "thumbs",
            Self::BigSmile => "big-smile",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Initials => strings::AVATAR_INITIALS,
            Self::Notionists => strings::AVATAR_NOTIONISTS,
            Self::Lorelei => strings::AVATAR_LORELEI,
            Self::OpenPeeps => strings::AVATAR_OPEN_PEEPS,
            Self::Adventurer => strings::AVATAR_ADVENTURER,
            Self::Micah => strings::AVATAR_MICAH,
            Self::Thumbs => strings::AVATAR_THUMBS,
            Self::BigSmile => strings::AVATAR_BIG_SMILE,
        }
    }

    pub const fn is_initials(self) -> bool {
        matches!(self, Self::Initials)
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "initials" => Some(Self::Initials),
            // The old QML face picker used DiceBear's -neutral suffix.
            "notionists" | "notionists-neutral" => Some(Self::Notionists),
            "lorelei" | "lorelei-neutral" => Some(Self::Lorelei),
            "open-peeps" | "openpeeps" => Some(Self::OpenPeeps),
            "adventurer" => Some(Self::Adventurer),
            "micah" => Some(Self::Micah),
            "thumbs" => Some(Self::Thumbs),
            "big-smile" | "bigsmile" => Some(Self::BigSmile),
            _ => None,
        }
    }
}

/// How long sent mail waits before it leaves, so the person can take it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoSend {
    Off,
    Seconds5,
    Seconds10,
    Seconds20,
    Seconds30,
}

impl UndoSend {
    pub const ALL: [UndoSend; 5] = [
        UndoSend::Off,
        UndoSend::Seconds5,
        UndoSend::Seconds10,
        UndoSend::Seconds20,
        UndoSend::Seconds30,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "0",
            Self::Seconds5 => "5",
            Self::Seconds10 => "10",
            Self::Seconds20 => "20",
            Self::Seconds30 => "30",
        }
    }

    pub const fn seconds(self) -> i64 {
        match self {
            Self::Off => 0,
            Self::Seconds5 => 5,
            Self::Seconds10 => 10,
            Self::Seconds20 => 20,
            Self::Seconds30 => 30,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => strings::UNDO_SEND_OFF,
            Self::Seconds5 => strings::UNDO_SEND_5,
            Self::Seconds10 => strings::UNDO_SEND_10,
            Self::Seconds20 => strings::UNDO_SEND_20,
            Self::Seconds30 => strings::UNDO_SEND_30,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Seconds5,
            Self::Seconds5 => Self::Seconds10,
            Self::Seconds10 => Self::Seconds20,
            Self::Seconds20 => Self::Seconds30,
            Self::Seconds30 => Self::Off,
        }
    }

    pub fn from_seconds(seconds: i64) -> Option<Self> {
        match seconds {
            0 => Some(Self::Off),
            5 => Some(Self::Seconds5),
            10 => Some(Self::Seconds10),
            20 => Some(Self::Seconds20),
            30 => Some(Self::Seconds30),
            _ => None,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        value.trim().parse::<i64>().ok().and_then(Self::from_seconds)
    }
}

/// What the reply key and reply button do by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyDefault {
    Reply,
    ReplyAll,
}

impl ReplyDefault {
    pub const ALL: [ReplyDefault; 2] = [ReplyDefault::Reply, ReplyDefault::ReplyAll];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reply => "reply",
            Self::ReplyAll => "replyAll",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Reply => strings::REPLY_DEFAULT_REPLY,
            Self::ReplyAll => strings::REPLY_DEFAULT_REPLY_ALL,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Reply => Self::ReplyAll,
            Self::ReplyAll => Self::Reply,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "reply" => Some(Self::Reply),
            "replyAll" | "reply-all" => Some(Self::ReplyAll),
            _ => None,
        }
    }
}

/// One text snippet stored at `compose/snippets`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub name: String,
    pub subject: String,
    pub body: String,
}

impl Snippet {
    pub fn new(name: impl Into<String>, subject: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            subject: subject.into(),
            body: body.into(),
        }
    }

    /// The line shown under the snippet name in the list.
    pub fn summary(&self) -> String {
        let subject = self.subject.trim();
        if !subject.is_empty() {
            return subject.to_owned();
        }
        let body = self.body.trim();
        if let Some(line) = body.lines().map(str::trim).find(|line| !line.is_empty()) {
            return line.to_owned();
        }
        strings::SNIPPET_NO_TEXT.to_owned()
    }
}

/// Parse `compose/snippets`: a JSON array of `{ name, subject, body | text | html }`.
pub fn parse_snippets(value: &JsonValue) -> Vec<Snippet> {
    let items = match value {
        JsonValue::Array(items) => items,
        JsonValue::String(text) => {
            let Ok(parsed) = serde_json::from_str::<JsonValue>(text) else {
                return Vec::new();
            };
            return parse_snippets(&parsed);
        }
        _ => return Vec::new(),
    };
    items
        .iter()
        .filter_map(|item| {
            let object = item.as_object()?;
            let name = object
                .get("name")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                return None;
            }
            let subject = object
                .get("subject")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .trim();
            let body = object
                .get("body")
                .and_then(JsonValue::as_str)
                .or_else(|| object.get("text").and_then(JsonValue::as_str))
                .or_else(|| object.get("html").and_then(JsonValue::as_str))
                .unwrap_or("");
            Some(Snippet::new(name, subject, body))
        })
        .collect()
}

/// The JSON value written at `compose/snippets`.
pub fn snippets_json_value(snippets: &[Snippet]) -> JsonValue {
    JsonValue::Array(
        snippets
            .iter()
            .map(|snippet| {
                json!({
                    "name": snippet.name,
                    "subject": snippet.subject,
                    "body": snippet.body,
                    "text": snippet.body,
                })
            })
            .collect(),
    )
}

pub fn snippets_json(snippets: &[Snippet]) -> String {
    snippets_json_value(snippets).to_string()
}

fn parse_account_scope_text(text: &str) -> Option<AccountNotifyScope> {
    match text.trim() {
        "all" => Some(AccountNotifyScope::All),
        "people" => Some(AccountNotifyScope::People),
        "nothing" => Some(AccountNotifyScope::Nothing),
        _ => None,
    }
}

fn account_address_from_key(key: &str) -> Option<String> {
    if let Ok(JsonValue::Array(items)) = serde_json::from_str::<JsonValue>(key) {
        if let Some(address) = items.get(1).and_then(JsonValue::as_str) {
            return Some(address.to_owned());
        }
        if let Some(address) = items.first().and_then(JsonValue::as_str) {
            return Some(address.to_owned());
        }
    }
    None
}

/// Parse `notifications/accountScopes`. Keys may be addresses or the old `[id, address]` JSON.
pub fn parse_account_scopes(value: &JsonValue) -> BTreeMap<String, AccountNotifyScope> {
    let map = match value {
        JsonValue::Object(map) => map,
        JsonValue::String(text) => {
            let Ok(parsed) = serde_json::from_str::<JsonValue>(text) else {
                return BTreeMap::new();
            };
            return parse_account_scopes(&parsed);
        }
        _ => return BTreeMap::new(),
    };
    let mut scopes = BTreeMap::new();
    for (key, value) in map {
        let Some(text) = value.as_str() else {
            continue;
        };
        let Some(scope) = parse_account_scope_text(text) else {
            continue;
        };
        let address = account_address_from_key(key).unwrap_or_else(|| key.trim().to_owned());
        if !address.is_empty() {
            scopes.insert(address, scope);
        }
    }
    scopes
}

/// The JSON text written at `notifications/accountScopes`.
pub fn account_scopes_json(scopes: &BTreeMap<String, AccountNotifyScope>) -> String {
    let mut map = serde_json::Map::new();
    for (address, scope) in scopes {
        if let Some(value) = scope.as_str() {
            map.insert(address.clone(), JsonValue::String(value.to_owned()));
        }
    }
    JsonValue::Object(map).to_string()
}

pub const fn next_account_scope(scope: AccountNotifyScope) -> AccountNotifyScope {
    match scope {
        AccountNotifyScope::Same => AccountNotifyScope::All,
        AccountNotifyScope::All => AccountNotifyScope::People,
        AccountNotifyScope::People => AccountNotifyScope::Nothing,
        AccountNotifyScope::Nothing => AccountNotifyScope::Same,
    }
}

/// Font choices shown by the font picker.
pub const FONT_CHOICES: [&str; 5] = [
    "System",
    "Geist",
    "Geist Mono",
    "Noto Sans",
    "JetBrains Mono",
];

/// Normalize a font choice from the UI or the store. Empty and "system" mean System.
pub fn normalize_font(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("system") {
        return Some("System".to_owned());
    }
    Some(trimmed.to_owned())
}

pub fn font_display_label(stored: &str) -> String {
    match normalize_font(stored) {
        Some(value) => value,
        None => "System".to_owned(),
    }
}

pub fn font_store_value(font: &str) -> String {
    if font == "System" {
        "system".to_owned()
    } else {
        font.to_owned()
    }
}

/// Environment placeholder shown when `advanced/editorCommand` is empty.
pub const EDITOR_ENV_PLACEHOLDER: &str = "$VISUAL, then $EDITOR";

/// Result of the local check of `advanced/editorCommand`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorCommandStatus {
    Environment,
    Valid { program: String },
    Invalid { message: String },
}

impl EditorCommandStatus {
    pub fn is_invalid(&self) -> bool {
        matches!(self, Self::Invalid { .. })
    }

    pub fn is_ready(&self) -> bool {
        !self.is_invalid()
    }

    pub fn message(&self) -> String {
        match self {
            Self::Environment => format!("Empty: Mailbox uses {EDITOR_ENV_PLACEHOLDER}."),
            Self::Valid { program } => format!("Mailbox runs {program}."),
            Self::Invalid { message } => message.clone(),
        }
    }
}

/// Check the editor command syntax locally. An empty command uses the environment.
pub fn validate_editor_command(command: &str) -> EditorCommandStatus {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return EditorCommandStatus::Environment;
    }
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in trimmed.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote == Some('"') {
            escaped = true;
            continue;
        }
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            } else {
                current.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if escaped {
        current.push('\\');
    }
    if quote.is_some() {
        return EditorCommandStatus::Invalid {
            message: strings::EDITOR_COMMAND_QUOTES.to_owned(),
        };
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    match tokens.into_iter().next() {
        Some(program) => EditorCommandStatus::Valid { program },
        None => EditorCommandStatus::Invalid {
            message: strings::EDITOR_COMMAND_EMPTY.to_owned(),
        },
    }
}

fn read_bool(store: &SettingsStore, category: &str, name: &str, default: bool) -> bool {
    match store.lookup(category, name) {
        Lookup::Value(SettingValue::Text(text)) => match text.as_str() {
            "true" => true,
            "false" => false,
            _ => default,
        },
        _ => default,
    }
}

fn read_string(store: &SettingsStore, category: &str, name: &str) -> Option<String> {
    match store.lookup(category, name) {
        Lookup::Value(SettingValue::Text(text)) => Some(text),
        _ => None,
    }
}

fn bool_text(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

/// How far back each account syncs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncWindow {
    Days14,
    Days30,
    Days90,
    Year,
    All,
}

impl SyncWindow {
    pub const ALL: [SyncWindow; 5] = [
        SyncWindow::Days14,
        SyncWindow::Days30,
        SyncWindow::Days90,
        SyncWindow::Year,
        SyncWindow::All,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Days14 => "14",
            Self::Days30 => "30",
            Self::Days90 => "90",
            Self::Year => "365",
            Self::All => "all",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Days14 => strings::SYNC_WINDOW_14,
            Self::Days30 => strings::SYNC_WINDOW_30,
            Self::Days90 => strings::SYNC_WINDOW_90,
            Self::Year => strings::SYNC_WINDOW_YEAR,
            Self::All => strings::SYNC_WINDOW_ALL,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Days14 => Self::Days30,
            Self::Days30 => Self::Days90,
            Self::Days90 => Self::Year,
            Self::Year => Self::All,
            Self::All => Self::Days14,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "14" => Some(Self::Days14),
            "30" => Some(Self::Days30),
            "90" => Some(Self::Days90),
            "365" => Some(Self::Year),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

/// How much access a connected agent has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentAccess {
    Off,
    ReadOnly,
    ReadWrite,
}

impl AgentAccess {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::ReadOnly => "read-only",
            Self::ReadWrite => "read-write",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => strings::AGENT_OFF,
            Self::ReadOnly => strings::AGENT_READ_ONLY,
            Self::ReadWrite => strings::AGENT_READ_WRITE,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Off => strings::AGENT_OFF_DESC,
            Self::ReadOnly => strings::AGENT_READ_ONLY_DESC,
            Self::ReadWrite => strings::AGENT_READ_WRITE_DESC,
        }
    }

    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Where the settings screen keeps its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageKind {
    Profile,
    Demo,
    NoProfile,
}

impl StorageKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Profile => strings::STORAGE_PROFILE,
            Self::Demo => strings::STORAGE_DEMO,
            Self::NoProfile => strings::STORAGE_IN_MEMORY,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Profile => strings::STORAGE_PROFILE_DESC,
            Self::Demo | Self::NoProfile => strings::STORAGE_SESSION_DESC,
        }
    }
}

/// Whether profile backup actions can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportExportReadiness {
    Ready,
    Demo,
    NoProfile,
}

impl ImportExportReadiness {
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }

    pub const fn label(self) -> &'static str {
        if self.is_ready() {
            strings::READY
        } else {
            strings::UNAVAILABLE
        }
    }

    pub const fn message(self) -> &'static str {
        if self.is_ready() {
            strings::IMPORT_EXPORT_READY
        } else {
            strings::IMPORT_EXPORT_UNAVAILABLE
        }
    }
}

/// One row in the Accounts section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSummary {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub tone: usize,
    pub icon: String,
}

impl AccountSummary {
    pub fn new(name: impl Into<String>, address: impl Into<String>, tone: usize) -> Self {
        Self {
            id: 0,
            name: name.into(),
            address: address.into(),
            tone,
            icon: String::new(),
        }
    }

    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    pub fn with_id(mut self, id: i64) -> Self {
        self.id = id;
        self
    }
}

/// Identity and license rows for the About section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutInfo {
    pub version: String,
    pub app_id: String,
    pub profile: String,
    pub license: String,
}

impl AboutInfo {
    pub fn new(
        version: impl Into<String>,
        app_id: impl Into<String>,
        profile: impl Into<String>,
    ) -> Self {
        Self {
            version: version.into(),
            app_id: app_id.into(),
            profile: profile.into(),
            license: strings::LICENSE_TEXT.to_owned(),
        }
    }

    pub fn mailbox() -> Self {
        let version = option_env!("MAILBOX_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        let profile = mailbox_core::profile::home().display().to_string();
        Self::new(version, mailbox_core::profile::APP_ID, profile)
    }
}

impl Default for AboutInfo {
    fn default() -> Self {
        Self::mailbox()
    }
}

/// Visual tone of the write status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Idle,
    Saving,
    Saved,
    Info,
    Error,
}

/// The write status or toast shown below the Settings content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteStatus {
    pub kind: StatusKind,
    pub message: String,
}

impl WriteStatus {
    pub fn idle() -> Self {
        Self {
            kind: StatusKind::Idle,
            message: String::new(),
        }
    }

    pub fn saving() -> Self {
        Self {
            kind: StatusKind::Saving,
            message: strings::STATUS_SAVING.to_owned(),
        }
    }

    pub fn saved(message: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Saved,
            message: message.into(),
        }
    }

    pub fn info(message: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Info,
            message: message.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Error,
            message: message.into(),
        }
    }
}

/// Every action the Settings screen can dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsAction {
    SelectSection(Section),
    NextSection,
    PreviousSection,
    SetMode(ThemeMode),
    SetLayout(Layout),
    SetDensity(Density),
    SetTextSize(TextSize),
    SetReadingPane(ReadingPane),
    SetSidebarCounts(SidebarCounts),
    SetMotion(MotionPreference),
    SetSmoothScrolling(bool),
    SetHideTitleBar(bool),
    SetFont(String),
    SetFontQuery(String),
    SetAccountStyle(AccountStyle),
    SetRelativeTimestamps(bool),
    SetDimReadThreads(bool),
    SetMatchHtmlMail(bool),
    SetKeyboardHints(bool),
    SetKeyboardQuery(String),
    ResetKeyboard,
    SetCloseAction(CloseAction),
    SetGravatar(bool),
    SetCompanyLogos(bool),
    SetAvatarStyle(AvatarStyle),
    SetSyncWindow(SyncWindow),
    SetRemoteImages(bool),
    SetPlainText(bool),
    SetUndoSend(UndoSend),
    SetReplyDefault(ReplyDefault),
    SetMarkExternal(bool),
    SetInternalDomains(String),
    SetDomainsInput(String),
    SubmitInternalDomains,
    SetSnippetName(String),
    SetSnippetSubject(String),
    SetSnippetBody(String),
    AddSnippet,
    RemoveSnippet(usize),
    SetBookingNotifyEmail(bool),
    SetOwnEditor(bool),
    SetEditorCommand(String),
    SetEditorCommandInput(String),
    SubmitEditorCommand,
    SetEditorEveryMessage(bool),
    RequestDefaultMail,
    SetNotifyScope(NotifyScope),
    SetNotifyPeople(bool),
    SetNotifyLogin(bool),
    CycleAccountNotify(String),
    SetAccountNotifyScope {
        address: String,
        scope: AccountNotifyScope,
    },
    SetBookingNotify(bool),
    SetAgentAccess(AgentAccess),
    SetPreparedPages(i64),
    SetSearchOnServer(bool),
    RequestExport,
    RequestImport,
    DismissStatus,
    OpenAccounts,
    OpenAccount(i64),
    AddAccount,
    OpenThemes,
    OpenKeyboard,
    OpenAiAgents,
}

/// A value change that the shell can forward to its own state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsChange {
    Mode(ThemeMode),
    Layout(Layout),
    Density(Density),
    TextSize(TextSize),
    ReadingPane(ReadingPane),
    SidebarCounts(SidebarCounts),
    Motion(MotionPreference),
    SmoothScrolling(bool),
    HideTitleBar(bool),
    Font(String),
    AccountStyle(AccountStyle),
    RelativeTimestamps(bool),
    DimReadThreads(bool),
    MatchHtmlMail(bool),
    KeyboardHints(bool),
    CloseAction(CloseAction),
    Gravatar(bool),
    CompanyLogos(bool),
    AvatarStyle(AvatarStyle),
    SyncWindow(SyncWindow),
    RemoteImages(bool),
    PlainText(bool),
    UndoSend(UndoSend),
    ReplyDefault(ReplyDefault),
    MarkExternal(bool),
    InternalDomains(String),
    Snippets(Vec<Snippet>),
    BookingNotifyEmail(bool),
    OwnEditor(bool),
    EditorCommand(String),
    EditorEveryMessage(bool),
    NotifyScope(NotifyScope),
    NotifyPeople(bool),
    NotifyLogin(bool),
    AccountScopes(BTreeMap<String, AccountNotifyScope>),
    BookingNotify(bool),
    AgentAccess(AgentAccess),
    PreparedPages(i64),
    SearchOnServer(bool),
    OpenAccounts,
    OpenAccount(i64),
    AddAccount,
    OpenThemes,
    OpenKeyboard,
    OpenAiAgents,
    ExportRequested,
    ImportRequested,
    DefaultMailRequested,
    ResetKeyboard,
}

/// One typed write to the profile settings store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreWrite {
    Mode(ThemeMode),
    Layout(Layout),
    Density(Density),
    TextSize(TextSize),
    ReadingPane(ReadingPane),
    SidebarCounts(SidebarCounts),
    Motion(MotionPreference),
    SmoothScrolling(bool),
    HideTitleBar(bool),
    Font(String),
    AccountStyle(AccountStyle),
    RelativeTimestamps(bool),
    DimReadThreads(bool),
    MatchHtmlMail(bool),
    KeyboardHints(bool),
    CloseAction(CloseAction),
    Gravatar(bool),
    CompanyLogos(bool),
    BlockRemoteImages(bool),
    AvatarStyle(AvatarStyle),
    PlainText(bool),
    UndoSend(UndoSend),
    ReplyDefault(ReplyDefault),
    MarkExternal(bool),
    InternalDomains(String),
    Snippets(Vec<Snippet>),
    BookingNotifyEmail(bool),
    NotifyScope(NotifyScope),
    NotifyPeople(bool),
    NotifyLogin(bool),
    AccountScopes(BTreeMap<String, AccountNotifyScope>),
    BookingNotify(bool),
    OwnEditor(bool),
    EditorCommand(String),
    EditorEveryMessage(bool),
    AgentEnabled(bool),
    PreparedPages(i64),
    SearchOnServer(bool),
}

impl StoreWrite {
    /// The schema path written by this value.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Mode(_) => "appearance/mode",
            Self::Layout(_) => "appearance/layout",
            Self::Density(_) => "appearance/density",
            Self::TextSize(_) => "appearance/textSize",
            Self::ReadingPane(_) => "appearance/readingPane",
            Self::SidebarCounts(_) => "appearance/sidebarCounts",
            Self::Motion(_) => "appearance/motion",
            Self::SmoothScrolling(_) => "appearance/smoothScrolling",
            Self::HideTitleBar(_) => "appearance/hideTitleBar",
            Self::Font(_) => "appearance/font",
            Self::AccountStyle(_) => "appearance/accountStyle",
            Self::RelativeTimestamps(_) => "appearance/relativeTimestamps",
            Self::DimReadThreads(_) => "appearance/dimReadThreads",
            Self::MatchHtmlMail(_) => "appearance/matchHtmlMail",
            Self::KeyboardHints(_) => "appearance/keyboardHints",
            Self::CloseAction(_) => "notifications/closeAction",
            Self::Gravatar(_) => "privacy/gravatar",
            Self::CompanyLogos(_) => "privacy/companyLogos",
            Self::BlockRemoteImages(_) => "privacy/blockRemoteImages",
            Self::AvatarStyle(_) => "appearance/senderFace",
            Self::PlainText(_) => "compose/plainText",
            Self::UndoSend(_) => "compose/undoSend",
            Self::ReplyDefault(_) => "compose/replyDefault",
            Self::MarkExternal(_) => "compose/markExternal",
            Self::InternalDomains(_) => "compose/internalDomains",
            Self::Snippets(_) => "compose/snippets",
            Self::BookingNotifyEmail(_) => "booking/notifyEmail",
            Self::NotifyScope(_) => "notifications/scope",
            Self::NotifyPeople(_) => "notifications/people",
            Self::NotifyLogin(_) => "notifications/login",
            Self::AccountScopes(_) => "notifications/accountScopes",
            Self::BookingNotify(_) => "booking/notify",
            Self::OwnEditor(_) => "advanced/textEditor",
            Self::EditorCommand(_) => "advanced/editorCommand",
            Self::EditorEveryMessage(_) => "advanced/editorEveryMessage",
            Self::AgentEnabled(_) => "ai/enabled",
            Self::PreparedPages(_) => "advanced/preparedPages",
            Self::SearchOnServer(_) => "advanced/searchOnServer",
        }
    }
}

/// A valid change and the store writes that persist it. An empty write list means that the
/// value is session-only (the sync window is saved by the mail service).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingPlan {
    pub change: SettingsChange,
    pub writes: Vec<StoreWrite>,
}

/// Result of planning a setting action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanResult {
    Unchanged,
    Change(SettingPlan),
}

/// A rejected action with a sentence that is safe to show to the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reject {
    pub message: String,
}

impl Reject {
    fn new(message: &'static str) -> Self {
        Self {
            message: message.to_owned(),
        }
    }
}

/// What [`SettingsState::apply`] did, for the view and for the shell hook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyOutcome {
    Section(Section),
    Unchanged,
    Applied {
        change: SettingsChange,
        persisted: bool,
    },
    Info(String),
    Error(String),
    Dismissed,
}

/// Host state that embeds [`SettingsState`] and receives applied changes.
///
/// The default hook ignores changes. The shell overrides it to mirror theme, layout, density
/// and text scale into its own state.
/// One theme row shown in the Appearance theme picker.
#[derive(Clone)]
pub struct ThemeCard {
    pub id: String,
    pub name: String,
    pub origin: String,
    pub active: bool,
    pub dot: Color,
    pub warns: bool,
}

pub trait SettingsHost {
    fn settings(&self) -> &SettingsState;
    fn settings_mut(&mut self) -> &mut SettingsState;
    fn settings_applied(&mut self, _outcome: ApplyOutcome) {}
    fn settings_back(&mut self) {}
    fn theme_cards(&self) -> Vec<ThemeCard> {
        Vec::new()
    }
    fn active_light_theme(&self) -> String {
        String::new()
    }
    fn activate_theme(&mut self, _id: &str) {}
    fn set_light_theme(&mut self, _id: &str) {}
    fn open_theme_editor_for(&mut self, _id: Option<&str>) {}
    /// The live AI backend summary for Settings › AI, when the shell has one.
    fn ai_backend_summary(&self) -> Option<(String, String, bool)> {
        None
    }
}

impl SettingsHost for SettingsState {
    fn settings(&self) -> &SettingsState {
        self
    }

    fn settings_mut(&mut self) -> &mut SettingsState {
        self
    }
}

/// Render context that is not part of the saved settings.
#[derive(Clone, Copy)]
pub struct SettingsContext<'a> {
    pub palette: &'a Palette,
    pub text_scale: f32,
    pub loading: bool,
    pub accounts: &'a [AccountSummary],
}

impl<'a> SettingsContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale,
            loading: false,
            accounts: &[],
        }
    }

    pub fn with_loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn with_accounts(mut self, accounts: &'a [AccountSummary]) -> Self {
        self.accounts = accounts;
        self
    }
}

/// All state held by the Settings screen.
pub struct SettingsState {
    store: Option<SettingsStore>,
    pub profile_ready: bool,
    pub demo: bool,
    pub section: Section,
    pub mode: ThemeMode,
    pub layout: Layout,
    pub density: Density,
    pub text_size: TextSize,
    pub reading_pane: ReadingPane,
    pub sidebar_counts: SidebarCounts,
    pub motion: MotionPreference,
    pub smooth_scrolling: bool,
    pub hide_title_bar: bool,
    pub font: String,
    pub font_query: TextEdit,
    pub font_picker_open: bool,
    pub account_style: AccountStyle,
    pub relative_timestamps: bool,
    pub dim_read_threads: bool,
    pub match_html_mail: bool,
    pub keyboard_hints: bool,
    pub keyboard_query: TextEdit,
    pub close_action: CloseAction,
    pub gravatar: bool,
    pub company_logos: bool,
    pub avatar_style: AvatarStyle,
    pub notify_scope: NotifyScope,
    pub notify_people: bool,
    pub notify_login: bool,
    pub account_scopes: BTreeMap<String, AccountNotifyScope>,
    pub booking_notify: bool,
    pub booking_notify_email: bool,
    pub remote_images: bool,
    pub compose_plain_text: bool,
    pub undo_send: UndoSend,
    pub reply_default: ReplyDefault,
    pub mark_external: bool,
    pub internal_domains: String,
    pub domains_input: TextEdit,
    pub snippets: Vec<Snippet>,
    pub snippet_name: TextEdit,
    pub snippet_subject: TextEdit,
    pub snippet_body: TextEdit,
    pub agent_access: AgentAccess,
    pub agent_backend: String,
    pub prepared_pages: i64,
    pub search_on_server: bool,
    pub own_editor: bool,
    pub editor_command: String,
    pub editor_command_input: TextEdit,
    pub editor_every_message: bool,
    pub sync_window: SyncWindow,
    pub about: AboutInfo,
    pub status: WriteStatus,
}

fn default_state() -> SettingsState {
    SettingsState {
        store: None,
        profile_ready: false,
        demo: false,
        section: Section::General,
        mode: ThemeMode::System,
        layout: Layout::Classic,
        density: Density::Compact,
        text_size: TextSize::Default,
        reading_pane: ReadingPane::Right,
        sidebar_counts: SidebarCounts::New,
        motion: MotionPreference::System,
        smooth_scrolling: true,
        hide_title_bar: true,
        font: "System".to_owned(),
        font_query: TextEdit::new(""),
        font_picker_open: false,
        account_style: AccountStyle::Bar,
        relative_timestamps: true,
        dim_read_threads: true,
        match_html_mail: true,
        keyboard_hints: true,
        keyboard_query: TextEdit::new(""),
        close_action: CloseAction::Background,
        gravatar: false,
        company_logos: false,
        avatar_style: AvatarStyle::Initials,
        notify_scope: NotifyScope::People,
        notify_people: true,
        notify_login: false,
        account_scopes: BTreeMap::new(),
        booking_notify: true,
        booking_notify_email: true,
        remote_images: false,
        compose_plain_text: false,
        undo_send: UndoSend::Seconds5,
        reply_default: ReplyDefault::Reply,
        mark_external: false,
        internal_domains: String::new(),
        domains_input: TextEdit::new(""),
        snippets: Vec::new(),
        snippet_name: TextEdit::new(""),
        snippet_subject: TextEdit::new(""),
        snippet_body: TextEdit::new(""),
        agent_access: AgentAccess::Off,
        agent_backend: String::new(),
        prepared_pages: 2,
        search_on_server: true,
        own_editor: false,
        editor_command: String::new(),
        editor_command_input: TextEdit::new(""),
        editor_every_message: false,
        sync_window: SyncWindow::Days14,
        about: AboutInfo::default(),
        status: WriteStatus::idle(),
    }
}

impl SettingsState {
    /// In-memory state for a run without an open profile.
    pub fn in_memory() -> Self {
        default_state()
    }

    /// In-memory state for a `--demo` run.
    pub fn demo() -> Self {
        Self {
            demo: true,
            notify_login: true,
            ..default_state()
        }
    }

    /// Load values from an open profile store. The caller holds the profile lock.
    pub fn from_store(store: SettingsStore) -> Self {
        crate::diagnostics::startup_trace("settings.from_store.start");
        let appearance = AppearanceSettings::new(store.clone());
        let enabled = store.get(AI_ENABLED);
        let font = font_display_label(&store.get(APPEARANCE_FONT));
        let avatar_style = read_string(&store, "appearance", "senderFace")
            .as_deref()
            .and_then(AvatarStyle::parse)
            .or_else(|| AvatarStyle::parse(&store.get(PRIVACY_SENDER_FACES)))
            .unwrap_or(AvatarStyle::Initials);
        let keyboard_hints = read_bool(&store, "appearance", "keyboardHints", true);
        let undo_send = UndoSend::from_seconds(store.get(COMPOSE_UNDO_SEND))
            .unwrap_or(UndoSend::Seconds5);
        let reply_default = read_string(&store, "compose", "replyDefault")
            .as_deref()
            .and_then(ReplyDefault::parse)
            .or_else(|| ReplyDefault::parse(&store.get(COMPOSE_DEFAULT_REPLY)))
            .unwrap_or(ReplyDefault::Reply);
        let internal_domains = store.get(COMPOSE_INTERNAL_DOMAINS);
        let domains_input = TextEdit::new(internal_domains.clone());
        let snippets = parse_snippets(&store.get(COMPOSE_SNIPPETS));
        let account_scopes = parse_account_scopes(&store.get(NOTIFICATIONS_ACCOUNT_SCOPES));
        let booking_notify_email = read_bool(&store, "booking", "notifyEmail", true);
        let editor_command = store.get(ADVANCED_EDITOR_COMMAND);
        let editor_command_input = TextEdit::new(editor_command.clone());
        let state = Self {
            store: Some(store.clone()),
            profile_ready: true,
            demo: false,
            section: Section::General,
            mode: appearance.mode(),
            layout: Layout::parse(&appearance.layout()),
            density: Density::parse(&appearance.density()).unwrap_or(Density::Compact),
            text_size: TextSize::parse(&appearance.text_size()).unwrap_or(TextSize::Default),
            reading_pane: ReadingPane::parse(&appearance.reading_pane())
                .unwrap_or(ReadingPane::Right),
            sidebar_counts: SidebarCounts::parse(&appearance.sidebar_counts())
                .unwrap_or(SidebarCounts::New),
            motion: MotionPreference::parse(&appearance.motion())
                .unwrap_or(MotionPreference::System),
            smooth_scrolling: appearance.smooth_scrolling(),
            hide_title_bar: appearance.hide_title_bar(),
            font,
            font_query: TextEdit::new(""),
        font_picker_open: false,
            account_style: AccountStyle::parse(&store.get(APPEARANCE_ACCOUNT_STYLE))
                .unwrap_or(AccountStyle::Bar),
            relative_timestamps: appearance.relative_timestamps(),
            dim_read_threads: appearance.dim_read_threads(),
            match_html_mail: appearance.match_html_mail(),
            keyboard_hints,
            keyboard_query: TextEdit::new(""),
            close_action: CloseAction::parse(&store.get(NOTIFICATIONS_CLOSE_ACTION))
                .unwrap_or(CloseAction::Background),
            gravatar: store.get(PRIVACY_GRAVATAR),
            company_logos: store.get(PRIVACY_COMPANY_LOGOS),
            avatar_style,
            notify_scope: NotifyScope::parse(&store.get(NOTIFICATIONS_SCOPE))
                .unwrap_or(NotifyScope::People),
            notify_people: store.get(NOTIFICATIONS_PEOPLE),
            notify_login: store.get(NOTIFICATIONS_LOGIN),
            account_scopes,
            booking_notify: store.get(BOOKING_NOTIFY),
            booking_notify_email,
            remote_images: !store.get(PRIVACY_BLOCK_REMOTE_IMAGES),
            compose_plain_text: store.get(COMPOSE_PLAIN_TEXT),
            undo_send,
            reply_default,
            mark_external: store.get(COMPOSE_MARK_EXTERNAL),
            internal_domains,
            domains_input,
            snippets,
            snippet_name: TextEdit::new(""),
            snippet_subject: TextEdit::new(""),
            snippet_body: TextEdit::new(""),
            agent_access: if enabled {
                AgentAccess::ReadOnly
            } else {
                AgentAccess::Off
            },
            agent_backend: store.get(AI_BACKEND),
            prepared_pages: normalize_prepared_pages(store.get(ADVANCED_PREPARED_PAGES)),
            search_on_server: store.get(ADVANCED_SEARCH_ON_SERVER),
            own_editor: store.get(ADVANCED_TEXT_EDITOR),
            editor_command,
            editor_command_input,
            editor_every_message: store.get(ADVANCED_EDITOR_EVERY_MESSAGE),
            sync_window: SyncWindow::Days14,
            about: AboutInfo::default(),
            status: WriteStatus::idle(),
        };
        crate::diagnostics::startup_trace("settings.from_store.done");
        state
    }

    /// Use the store when one is open, otherwise make session-only state.
    pub fn from_optional_store(store: Option<SettingsStore>, demo: bool) -> Self {
        match store {
            Some(store) => Self::from_store(store),
            None if demo => Self::demo(),
            None => Self::in_memory(),
        }
    }

    pub fn with_about(mut self, about: AboutInfo) -> Self {
        self.about = about;
        self
    }

    pub fn store(&self) -> Option<&SettingsStore> {
        self.store.as_ref()
    }

    pub fn storage_kind(&self) -> StorageKind {
        if self.store.is_some() && self.profile_ready {
            StorageKind::Profile
        } else if self.demo {
            StorageKind::Demo
        } else {
            StorageKind::NoProfile
        }
    }

    pub fn readiness(&self) -> ImportExportReadiness {
        match self.storage_kind() {
            StorageKind::Profile => ImportExportReadiness::Ready,
            StorageKind::Demo => ImportExportReadiness::Demo,
            StorageKind::NoProfile => ImportExportReadiness::NoProfile,
        }
    }

    /// Font choices matching the optional search text.
    pub fn filtered_font_choices(&self) -> Vec<&'static str> {
        let query = self.font_query.text.trim().to_lowercase();
        FONT_CHOICES
            .iter()
            .copied()
            .filter(|choice| query.is_empty() || choice.to_lowercase().contains(query.as_str()))
            .collect()
    }

    /// The per-account notification choice for one address; missing means Same as all.
    pub fn account_scope(&self, address: &str) -> AccountNotifyScope {
        self.account_scopes
            .get(address.trim())
            .copied()
            .unwrap_or(AccountNotifyScope::Same)
    }

    /// The local validation state of the saved editor command.
    pub fn editor_command_status(&self) -> EditorCommandStatus {
        validate_editor_command(&self.editor_command)
    }

    /// Show a loading bar while the shell prepares the real screen.
    pub fn begin_save(&mut self) {
        self.status = WriteStatus::saving();
    }

    /// Apply one action. Invalid values and store failures leave the value unchanged and set
    /// an error status. In-memory runs keep the new value and report a session-only save.
    pub fn apply(&mut self, action: SettingsAction) -> ApplyOutcome {
        match action {
            SettingsAction::SelectSection(section) => {
                if self.section == section {
                    ApplyOutcome::Unchanged
                } else {
                    self.section = section;
                    ApplyOutcome::Section(section)
                }
            }
            SettingsAction::NextSection => {
                let next = self.section.next();
                self.section = next;
                ApplyOutcome::Section(next)
            }
            SettingsAction::PreviousSection => {
                let previous = self.section.previous();
                self.section = previous;
                ApplyOutcome::Section(previous)
            }
            SettingsAction::DismissStatus => {
                self.status = WriteStatus::idle();
                ApplyOutcome::Dismissed
            }
            SettingsAction::RequestExport => {
                if self.profile_ready && self.store.is_some() {
                    ApplyOutcome::Applied {
                        change: SettingsChange::ExportRequested,
                        persisted: false,
                    }
                } else {
                    self.request_backup(true)
                }
            }
            SettingsAction::RequestImport => {
                if self.profile_ready && self.store.is_some() {
                    ApplyOutcome::Applied {
                        change: SettingsChange::ImportRequested,
                        persisted: false,
                    }
                } else {
                    self.request_backup(false)
                }
            }
            SettingsAction::RequestDefaultMail => {
                if self.profile_ready && self.store.is_some() {
                    ApplyOutcome::Applied {
                        change: SettingsChange::DefaultMailRequested,
                        persisted: false,
                    }
                } else {
                    self.status = WriteStatus::info(strings::DEFAULT_MAIL_INFO);
                    ApplyOutcome::Info(strings::DEFAULT_MAIL_INFO.to_owned())
                }
            }
            SettingsAction::SetKeyboardQuery(query) => {
                self.keyboard_query.text = query;
                ApplyOutcome::Unchanged
            }
            SettingsAction::SetFontQuery(query) => {
                self.font_query.text = query;
                ApplyOutcome::Unchanged
            }
            SettingsAction::SetDomainsInput(text) => {
                self.domains_input.text = text;
                ApplyOutcome::Unchanged
            }
            SettingsAction::SetSnippetName(name) => {
                self.snippet_name.text = name;
                ApplyOutcome::Unchanged
            }
            SettingsAction::SetSnippetSubject(subject) => {
                self.snippet_subject.text = subject;
                ApplyOutcome::Unchanged
            }
            SettingsAction::SetSnippetBody(body) => {
                self.snippet_body.text = body;
                ApplyOutcome::Unchanged
            }
            SettingsAction::SetEditorCommandInput(text) => {
                self.editor_command_input.text = text;
                ApplyOutcome::Unchanged
            }
            SettingsAction::ResetKeyboard => {
                if self.profile_ready && self.store.is_some() {
                    ApplyOutcome::Applied {
                        change: SettingsChange::ResetKeyboard,
                        persisted: false,
                    }
                } else {
                    self.status = WriteStatus::info(strings::RESET_KEYS_INFO);
                    ApplyOutcome::Info(strings::RESET_KEYS_INFO.to_owned())
                }
            }
            SettingsAction::OpenAccounts => ApplyOutcome::Applied {
                change: SettingsChange::OpenAccounts,
                persisted: false,
            },
            SettingsAction::OpenAccount(id) => ApplyOutcome::Applied {
                change: SettingsChange::OpenAccount(id),
                persisted: false,
            },
            SettingsAction::AddAccount => ApplyOutcome::Applied {
                change: SettingsChange::AddAccount,
                persisted: false,
            },
            SettingsAction::OpenThemes => ApplyOutcome::Applied {
                change: SettingsChange::OpenThemes,
                persisted: false,
            },
            SettingsAction::OpenKeyboard => ApplyOutcome::Applied {
                change: SettingsChange::OpenKeyboard,
                persisted: false,
            },
            SettingsAction::OpenAiAgents => ApplyOutcome::Applied {
                change: SettingsChange::OpenAiAgents,
                persisted: false,
            },
            setting => self.apply_setting(setting),
        }
    }

    fn request_backup(&mut self, export: bool) -> ApplyOutcome {
        if self.readiness().is_ready() {
            let message = if export {
                strings::EXPORT_INFO
            } else {
                strings::IMPORT_INFO
            };
            self.status = WriteStatus::info(message);
            ApplyOutcome::Info(message.to_owned())
        } else {
            let message = if export {
                strings::EXPORT_UNAVAILABLE
            } else {
                strings::IMPORT_UNAVAILABLE
            };
            self.status = WriteStatus::error(message);
            ApplyOutcome::Error(message.to_owned())
        }
    }

    fn apply_setting(&mut self, action: SettingsAction) -> ApplyOutcome {
        match plan_setting(self, &action) {
            Err(reject) => {
                self.status = WriteStatus::error(reject.message.clone());
                ApplyOutcome::Error(reject.message)
            }
            Ok(PlanResult::Unchanged) => ApplyOutcome::Unchanged,
            Ok(PlanResult::Change(plan)) => {
                let write_result = match &self.store {
                    Some(_) if !self.profile_ready => Err(()),
                    Some(store) if !plan.writes.is_empty() => write_store(store, &plan.writes)
                        .map(|_| true)
                        .map_err(|_| ()),
                    Some(_) | None => Ok(false),
                };
                self.finish_plan(plan, write_result)
            }
        }
    }

    fn finish_plan(&mut self, plan: SettingPlan, write_result: Result<bool, ()>) -> ApplyOutcome {
        match write_result {
            Ok(persisted) => {
                commit_change(self, plan.change.clone());
                let message = if persisted {
                    strings::STATUS_SAVED
                } else {
                    strings::STATUS_SESSION
                };
                self.status = WriteStatus::saved(message);
                ApplyOutcome::Applied {
                    change: plan.change,
                    persisted,
                }
            }
            Err(()) => {
                let message = strings::STATUS_SAVE_ERROR;
                self.status = WriteStatus::error(message);
                ApplyOutcome::Error(message.to_owned())
            }
        }
    }
}

/// Validate a setting action and turn it into a change plus store writes.
///
/// Navigation, backup requests and status dismissal are not setting actions and return
/// [`Reject`] with `REJECT_UNSUPPORTED`.
pub fn plan_setting(state: &SettingsState, action: &SettingsAction) -> Result<PlanResult, Reject> {
    match action {
        SettingsAction::SetMode(next) => Ok(plan_value(
            state.mode,
            *next,
            SettingsChange::Mode(*next),
            vec![StoreWrite::Mode(*next)],
        )),
        SettingsAction::SetLayout(next) => Ok(plan_value(
            state.layout,
            *next,
            SettingsChange::Layout(*next),
            vec![StoreWrite::Layout(*next)],
        )),
        SettingsAction::SetDensity(next) => Ok(plan_value(
            state.density,
            *next,
            SettingsChange::Density(*next),
            vec![StoreWrite::Density(*next)],
        )),
        SettingsAction::SetTextSize(next) => Ok(plan_value(
            state.text_size,
            *next,
            SettingsChange::TextSize(*next),
            vec![StoreWrite::TextSize(*next)],
        )),
        SettingsAction::SetReadingPane(next) => Ok(plan_value(
            state.reading_pane,
            *next,
            SettingsChange::ReadingPane(*next),
            vec![StoreWrite::ReadingPane(*next)],
        )),
        SettingsAction::SetSidebarCounts(next) => Ok(plan_value(
            state.sidebar_counts,
            *next,
            SettingsChange::SidebarCounts(*next),
            vec![StoreWrite::SidebarCounts(*next)],
        )),
        SettingsAction::SetMotion(next) => Ok(plan_value(
            state.motion,
            *next,
            SettingsChange::Motion(*next),
            vec![StoreWrite::Motion(*next)],
        )),
        SettingsAction::SetSmoothScrolling(on) => Ok(plan_value(
            state.smooth_scrolling,
            *on,
            SettingsChange::SmoothScrolling(*on),
            vec![StoreWrite::SmoothScrolling(*on)],
        )),
        SettingsAction::SetHideTitleBar(on) => Ok(plan_value(
            state.hide_title_bar,
            *on,
            SettingsChange::HideTitleBar(*on),
            vec![StoreWrite::HideTitleBar(*on)],
        )),
        SettingsAction::SetFont(next) => {
            let Some(font) = normalize_font(next) else {
                return Err(Reject::new(strings::REJECT_FONT));
            };
            Ok(plan_value(
                state.font.clone(),
                font.clone(),
                SettingsChange::Font(font.clone()),
                vec![StoreWrite::Font(font)],
            ))
        }
        SettingsAction::SetAccountStyle(next) => Ok(plan_value(
            state.account_style,
            *next,
            SettingsChange::AccountStyle(*next),
            vec![StoreWrite::AccountStyle(*next)],
        )),
        SettingsAction::SetRelativeTimestamps(on) => Ok(plan_value(
            state.relative_timestamps,
            *on,
            SettingsChange::RelativeTimestamps(*on),
            vec![StoreWrite::RelativeTimestamps(*on)],
        )),
        SettingsAction::SetDimReadThreads(on) => Ok(plan_value(
            state.dim_read_threads,
            *on,
            SettingsChange::DimReadThreads(*on),
            vec![StoreWrite::DimReadThreads(*on)],
        )),
        SettingsAction::SetMatchHtmlMail(on) => Ok(plan_value(
            state.match_html_mail,
            *on,
            SettingsChange::MatchHtmlMail(*on),
            vec![StoreWrite::MatchHtmlMail(*on)],
        )),
        SettingsAction::SetKeyboardHints(on) => Ok(plan_value(
            state.keyboard_hints,
            *on,
            SettingsChange::KeyboardHints(*on),
            vec![StoreWrite::KeyboardHints(*on)],
        )),
        SettingsAction::SetCloseAction(next) => Ok(plan_value(
            state.close_action,
            *next,
            SettingsChange::CloseAction(*next),
            vec![StoreWrite::CloseAction(*next)],
        )),
        SettingsAction::SetGravatar(on) => Ok(plan_value(
            state.gravatar,
            *on,
            SettingsChange::Gravatar(*on),
            vec![StoreWrite::Gravatar(*on)],
        )),
        SettingsAction::SetCompanyLogos(on) => Ok(plan_value(
            state.company_logos,
            *on,
            SettingsChange::CompanyLogos(*on),
            vec![StoreWrite::CompanyLogos(*on)],
        )),
        SettingsAction::SetAvatarStyle(next) => Ok(plan_value(
            state.avatar_style,
            *next,
            SettingsChange::AvatarStyle(*next),
            vec![StoreWrite::AvatarStyle(*next)],
        )),
        SettingsAction::SetSyncWindow(next) => Ok(plan_value(
            state.sync_window,
            *next,
            SettingsChange::SyncWindow(*next),
            Vec::new(),
        )),
        SettingsAction::SetRemoteImages(on) => Ok(plan_value(
            state.remote_images,
            *on,
            SettingsChange::RemoteImages(*on),
            vec![StoreWrite::BlockRemoteImages(!*on)],
        )),
        SettingsAction::SetPlainText(on) => Ok(plan_value(
            state.compose_plain_text,
            *on,
            SettingsChange::PlainText(*on),
            vec![StoreWrite::PlainText(*on)],
        )),
        SettingsAction::SetUndoSend(next) => Ok(plan_value(
            state.undo_send,
            *next,
            SettingsChange::UndoSend(*next),
            vec![StoreWrite::UndoSend(*next)],
        )),
        SettingsAction::SetReplyDefault(next) => Ok(plan_value(
            state.reply_default,
            *next,
            SettingsChange::ReplyDefault(*next),
            vec![StoreWrite::ReplyDefault(*next)],
        )),
        SettingsAction::SetMarkExternal(on) => Ok(plan_value(
            state.mark_external,
            *on,
            SettingsChange::MarkExternal(*on),
            vec![StoreWrite::MarkExternal(*on)],
        )),
        SettingsAction::SetInternalDomains(next) => {
            let value = next.trim().to_owned();
            if state.internal_domains == value {
                Ok(PlanResult::Unchanged)
            } else {
                Ok(PlanResult::Change(SettingPlan {
                    change: SettingsChange::InternalDomains(value.clone()),
                    writes: vec![StoreWrite::InternalDomains(value)],
                }))
            }
        }
        SettingsAction::SubmitInternalDomains => {
            let value = state.domains_input.text.trim().to_owned();
            if state.internal_domains == value {
                Ok(PlanResult::Unchanged)
            } else {
                Ok(PlanResult::Change(SettingPlan {
                    change: SettingsChange::InternalDomains(value.clone()),
                    writes: vec![StoreWrite::InternalDomains(value)],
                }))
            }
        }
        SettingsAction::AddSnippet => {
            let name = state.snippet_name.text.trim();
            if name.is_empty() {
                return Err(Reject::new(strings::REJECT_SNIPPET_NAME));
            }
            let mut snippets = state.snippets.clone();
            snippets.push(Snippet::new(
                name,
                state.snippet_subject.text.trim(),
                state.snippet_body.text.trim(),
            ));
            Ok(PlanResult::Change(SettingPlan {
                change: SettingsChange::Snippets(snippets.clone()),
                writes: vec![StoreWrite::Snippets(snippets)],
            }))
        }
        SettingsAction::RemoveSnippet(index) => {
            if *index >= state.snippets.len() {
                return Err(Reject::new(strings::REJECT_SNIPPET_MISSING));
            }
            let mut snippets = state.snippets.clone();
            snippets.remove(*index);
            Ok(PlanResult::Change(SettingPlan {
                change: SettingsChange::Snippets(snippets.clone()),
                writes: vec![StoreWrite::Snippets(snippets)],
            }))
        }
        SettingsAction::SetBookingNotifyEmail(on) => Ok(plan_value(
            state.booking_notify_email,
            *on,
            SettingsChange::BookingNotifyEmail(*on),
            vec![StoreWrite::BookingNotifyEmail(*on)],
        )),
        SettingsAction::SetOwnEditor(on) => Ok(plan_value(
            state.own_editor,
            *on,
            SettingsChange::OwnEditor(*on),
            vec![StoreWrite::OwnEditor(*on)],
        )),
        SettingsAction::SetEditorCommand(next) => {
            let value = next.trim().to_owned();
            if state.editor_command == value {
                Ok(PlanResult::Unchanged)
            } else {
                Ok(PlanResult::Change(SettingPlan {
                    change: SettingsChange::EditorCommand(value.clone()),
                    writes: vec![StoreWrite::EditorCommand(value)],
                }))
            }
        }
        SettingsAction::SubmitEditorCommand => {
            let value = state.editor_command_input.text.trim().to_owned();
            if state.editor_command == value {
                Ok(PlanResult::Unchanged)
            } else {
                Ok(PlanResult::Change(SettingPlan {
                    change: SettingsChange::EditorCommand(value.clone()),
                    writes: vec![StoreWrite::EditorCommand(value)],
                }))
            }
        }
        SettingsAction::SetEditorEveryMessage(on) => Ok(plan_value(
            state.editor_every_message,
            *on,
            SettingsChange::EditorEveryMessage(*on),
            vec![StoreWrite::EditorEveryMessage(*on)],
        )),
        SettingsAction::SetNotifyScope(next) => Ok(plan_value(
            state.notify_scope,
            *next,
            SettingsChange::NotifyScope(*next),
            vec![StoreWrite::NotifyScope(*next)],
        )),
        SettingsAction::SetNotifyPeople(on) => Ok(plan_value(
            state.notify_people,
            *on,
            SettingsChange::NotifyPeople(*on),
            vec![StoreWrite::NotifyPeople(*on)],
        )),
        SettingsAction::SetNotifyLogin(on) => Ok(plan_value(
            state.notify_login,
            *on,
            SettingsChange::NotifyLogin(*on),
            vec![StoreWrite::NotifyLogin(*on)],
        )),
        SettingsAction::CycleAccountNotify(address) => {
            let address = address.trim();
            if address.is_empty() {
                return Err(Reject::new(strings::REJECT_ACCOUNT_SCOPE));
            }
            let next = next_account_scope(state.account_scope(address));
            let mut scopes = state.account_scopes.clone();
            if next == AccountNotifyScope::Same {
                scopes.remove(address);
            } else {
                scopes.insert(address.to_owned(), next);
            }
            Ok(PlanResult::Change(SettingPlan {
                change: SettingsChange::AccountScopes(scopes.clone()),
                writes: vec![StoreWrite::AccountScopes(scopes)],
            }))
        }
        SettingsAction::SetAccountNotifyScope { address, scope } => {
            let address = address.trim();
            if address.is_empty() {
                return Err(Reject::new(strings::REJECT_ACCOUNT_SCOPE));
            }
            let mut scopes = state.account_scopes.clone();
            if *scope == AccountNotifyScope::Same {
                scopes.remove(address);
            } else {
                scopes.insert(address.to_owned(), *scope);
            }
            if scopes == state.account_scopes {
                Ok(PlanResult::Unchanged)
            } else {
                Ok(PlanResult::Change(SettingPlan {
                    change: SettingsChange::AccountScopes(scopes.clone()),
                    writes: vec![StoreWrite::AccountScopes(scopes)],
                }))
            }
        }
        SettingsAction::SetBookingNotify(on) => Ok(plan_value(
            state.booking_notify,
            *on,
            SettingsChange::BookingNotify(*on),
            vec![StoreWrite::BookingNotify(*on)],
        )),
        SettingsAction::SetAgentAccess(next) => Ok(plan_value(
            state.agent_access,
            *next,
            SettingsChange::AgentAccess(*next),
            vec![StoreWrite::AgentEnabled(next.is_enabled())],
        )),
        SettingsAction::SetPreparedPages(pages) => {
            if !matches!(pages, 0 | 2 | 4) {
                return Err(Reject::new(strings::REJECT_PREPARED));
            }
            Ok(plan_value(
                state.prepared_pages,
                *pages,
                SettingsChange::PreparedPages(*pages),
                vec![StoreWrite::PreparedPages(*pages)],
            ))
        }
        SettingsAction::SetSearchOnServer(on) => Ok(plan_value(
            state.search_on_server,
            *on,
            SettingsChange::SearchOnServer(*on),
            vec![StoreWrite::SearchOnServer(*on)],
        )),
        SettingsAction::SelectSection(_)
        | SettingsAction::NextSection
        | SettingsAction::PreviousSection
        | SettingsAction::RequestExport
        | SettingsAction::RequestImport
        | SettingsAction::RequestDefaultMail
        | SettingsAction::SetKeyboardQuery(_)
        | SettingsAction::SetFontQuery(_)
        | SettingsAction::SetDomainsInput(_)
        | SettingsAction::SetSnippetName(_)
        | SettingsAction::SetSnippetSubject(_)
        | SettingsAction::SetSnippetBody(_)
        | SettingsAction::SetEditorCommandInput(_)
        | SettingsAction::ResetKeyboard
        | SettingsAction::DismissStatus
        | SettingsAction::OpenAccounts
        | SettingsAction::OpenAccount(_)
        | SettingsAction::AddAccount
        | SettingsAction::OpenThemes
        | SettingsAction::OpenKeyboard
        | SettingsAction::OpenAiAgents => Err(Reject::new(strings::REJECT_UNSUPPORTED)),
    }
}

fn plan_value<T: PartialEq>(
    current: T,
    next: T,
    change: SettingsChange,
    writes: Vec<StoreWrite>,
) -> PlanResult {
    if current == next {
        PlanResult::Unchanged
    } else {
        PlanResult::Change(SettingPlan { change, writes })
    }
}

fn commit_change(state: &mut SettingsState, change: SettingsChange) {
    match change {
        SettingsChange::Mode(value) => state.mode = value,
        SettingsChange::Layout(value) => state.layout = value,
        SettingsChange::Density(value) => state.density = value,
        SettingsChange::TextSize(value) => state.text_size = value,
        SettingsChange::ReadingPane(value) => state.reading_pane = value,
        SettingsChange::SidebarCounts(value) => state.sidebar_counts = value,
        SettingsChange::Motion(value) => state.motion = value,
        SettingsChange::SmoothScrolling(value) => state.smooth_scrolling = value,
        SettingsChange::HideTitleBar(value) => state.hide_title_bar = value,
        SettingsChange::Font(value) => state.font = value,
        SettingsChange::AccountStyle(value) => state.account_style = value,
        SettingsChange::RelativeTimestamps(value) => state.relative_timestamps = value,
        SettingsChange::DimReadThreads(value) => state.dim_read_threads = value,
        SettingsChange::MatchHtmlMail(value) => state.match_html_mail = value,
        SettingsChange::KeyboardHints(value) => state.keyboard_hints = value,
        SettingsChange::CloseAction(value) => state.close_action = value,
        SettingsChange::Gravatar(value) => state.gravatar = value,
        SettingsChange::CompanyLogos(value) => state.company_logos = value,
        SettingsChange::AvatarStyle(value) => state.avatar_style = value,
        SettingsChange::SyncWindow(value) => state.sync_window = value,
        SettingsChange::RemoteImages(value) => state.remote_images = value,
        SettingsChange::PlainText(value) => state.compose_plain_text = value,
        SettingsChange::UndoSend(value) => state.undo_send = value,
        SettingsChange::ReplyDefault(value) => state.reply_default = value,
        SettingsChange::MarkExternal(value) => state.mark_external = value,
        SettingsChange::InternalDomains(value) => {
            state.internal_domains = value.clone();
            state.domains_input.text = value;
        }
        SettingsChange::Snippets(value) => {
            let added = value.len() > state.snippets.len();
            state.snippets = value;
            if added {
                state.snippet_name = TextEdit::new("");
                state.snippet_subject = TextEdit::new("");
                state.snippet_body = TextEdit::new("");
            }
        }
        SettingsChange::BookingNotifyEmail(value) => state.booking_notify_email = value,
        SettingsChange::OwnEditor(value) => state.own_editor = value,
        SettingsChange::EditorCommand(value) => state.editor_command = value,
        SettingsChange::EditorEveryMessage(value) => state.editor_every_message = value,
        SettingsChange::NotifyScope(value) => state.notify_scope = value,
        SettingsChange::NotifyPeople(value) => state.notify_people = value,
        SettingsChange::NotifyLogin(value) => state.notify_login = value,
        SettingsChange::AccountScopes(value) => state.account_scopes = value,
        SettingsChange::BookingNotify(value) => state.booking_notify = value,
        SettingsChange::AgentAccess(value) => state.agent_access = value,
        SettingsChange::PreparedPages(value) => state.prepared_pages = value,
        SettingsChange::SearchOnServer(value) => state.search_on_server = value,
        SettingsChange::OpenAccounts
        | SettingsChange::OpenAccount(_)
        | SettingsChange::AddAccount
        | SettingsChange::OpenThemes
        | SettingsChange::OpenKeyboard
        | SettingsChange::OpenAiAgents
        | SettingsChange::ExportRequested
        | SettingsChange::ImportRequested
        | SettingsChange::DefaultMailRequested
        | SettingsChange::ResetKeyboard => {}
    }
}

fn write_store(store: &SettingsStore, writes: &[StoreWrite]) -> Result<bool, SettingsError> {
    let mut changed = false;
    for write in writes {
        let did_change = match write {
            StoreWrite::Mode(value) => store.set(APPEARANCE_MODE, value.as_str().to_owned())?,
            StoreWrite::Layout(value) => {
                store.set(APPEARANCE_LAYOUT, value.as_str().to_owned())?
            }
            StoreWrite::Density(value) => {
                store.set(APPEARANCE_DENSITY, value.as_str().to_owned())?
            }
            StoreWrite::TextSize(value) => {
                store.set(APPEARANCE_TEXT_SIZE, value.as_str().to_owned())?
            }
            StoreWrite::ReadingPane(value) => {
                store.set(APPEARANCE_READING_PANE, value.as_str().to_owned())?
            }
            StoreWrite::SidebarCounts(value) => {
                store.set(APPEARANCE_SIDEBAR_COUNTS, value.as_str().to_owned())?
            }
            StoreWrite::Motion(value) => {
                store.set(APPEARANCE_MOTION, value.as_str().to_owned())?
            }
            StoreWrite::SmoothScrolling(value) => {
                store.set(APPEARANCE_SMOOTH_SCROLLING, *value)?
            }
            StoreWrite::HideTitleBar(value) => store.set(APPEARANCE_HIDE_TITLE_BAR, *value)?,
            StoreWrite::Font(value) => {
                store.set(APPEARANCE_FONT, font_store_value(value))?
            }
            StoreWrite::AccountStyle(value) => {
                store.set(APPEARANCE_ACCOUNT_STYLE, value.as_str().to_owned())?
            }
            StoreWrite::RelativeTimestamps(value) => {
                store.set(APPEARANCE_RELATIVE_TIMESTAMPS, *value)?
            }
            StoreWrite::DimReadThreads(value) => {
                store.set(APPEARANCE_DIM_READ_THREADS, *value)?
            }
            StoreWrite::MatchHtmlMail(value) => store.set(APPEARANCE_MATCH_HTML_MAIL, *value)?,
            StoreWrite::KeyboardHints(value) => {
                store.set_raw_text("appearance", "keyboardHints", bool_text(*value))?
            }
            StoreWrite::CloseAction(value) => {
                store.set(NOTIFICATIONS_CLOSE_ACTION, value.as_str().to_owned())?
            }
            StoreWrite::Gravatar(value) => store.set(PRIVACY_GRAVATAR, *value)?,
            StoreWrite::CompanyLogos(value) => store.set(PRIVACY_COMPANY_LOGOS, *value)?,
            StoreWrite::BlockRemoteImages(value) => {
                store.set(PRIVACY_BLOCK_REMOTE_IMAGES, *value)?
            }
            StoreWrite::AvatarStyle(value) => {
                store.set_raw_text("appearance", "senderFace", value.as_str())?
            }
            StoreWrite::PlainText(value) => store.set(COMPOSE_PLAIN_TEXT, *value)?,
            StoreWrite::UndoSend(value) => store.set(COMPOSE_UNDO_SEND, value.seconds())?,
            StoreWrite::ReplyDefault(value) => {
                store.set_raw_text("compose", "replyDefault", value.as_str())?
            }
            StoreWrite::MarkExternal(value) => store.set(COMPOSE_MARK_EXTERNAL, *value)?,
            StoreWrite::InternalDomains(value) => {
                store.set(COMPOSE_INTERNAL_DOMAINS, value.clone())?
            }
            StoreWrite::Snippets(value) => {
                store.set(COMPOSE_SNIPPETS, snippets_json_value(value))?
            }
            StoreWrite::BookingNotifyEmail(value) => {
                store.set_raw_text("booking", "notifyEmail", bool_text(*value))?
            }
            StoreWrite::NotifyScope(value) => {
                store.set(NOTIFICATIONS_SCOPE, value.as_str().to_owned())?
            }
            StoreWrite::NotifyPeople(value) => store.set(NOTIFICATIONS_PEOPLE, *value)?,
            StoreWrite::NotifyLogin(value) => store.set(NOTIFICATIONS_LOGIN, *value)?,
            StoreWrite::AccountScopes(value) => {
                let text = account_scopes_json(value);
                store.set_raw_text("notifications", "accountScopes", &text)?
            }
            StoreWrite::BookingNotify(value) => store.set(BOOKING_NOTIFY, *value)?,
            StoreWrite::OwnEditor(value) => store.set(ADVANCED_TEXT_EDITOR, *value)?,
            StoreWrite::EditorCommand(value) => {
                store.set(ADVANCED_EDITOR_COMMAND, value.clone())?
            }
            StoreWrite::EditorEveryMessage(value) => {
                store.set(ADVANCED_EDITOR_EVERY_MESSAGE, *value)?
            }
            StoreWrite::AgentEnabled(value) => store.set(AI_ENABLED, *value)?,
            StoreWrite::PreparedPages(value) => store.set(ADVANCED_PREPARED_PAGES, *value)?,
            StoreWrite::SearchOnServer(value) => store.set(ADVANCED_SEARCH_ON_SERVER, *value)?,
        };
        changed |= did_change;
    }
    Ok(changed)
}

/// The store keeps only 0, 2 or 4 prepared pages; older or hand-edited values snap down.
pub const fn normalize_prepared_pages(value: i64) -> i64 {
    if value >= 4 {
        4
    } else if value >= 2 {
        2
    } else {
        0
    }
}

/// Resolve a theme mode to a concrete dark or light choice.
pub const fn theme_is_dark(mode: ThemeMode, system_dark: bool) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_dark,
    }
}

/// Resolve the text scale used to draw the Settings screen itself.
pub fn effective_text_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests;
