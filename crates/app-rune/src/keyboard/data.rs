//! Deterministic Mailbox action, preset, scope and reserved-key data.

/// The preset a person who chose none uses.
pub const DEFAULT_PRESET: &str = "mailbox";

/// Where an action works. Mirrors `mailbox_keymap::Scope`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    App,
    Mail,
    Calendar,
    Compose,
    Signature,
    Original,
    Booking,
    Editor,
    Attachment,
    Preview,
    Dialog,
}

impl Scope {
    pub const fn level(self) -> u8 {
        match self {
            Self::App => 0,
            Self::Mail
            | Self::Calendar
            | Self::Compose
            | Self::Signature
            | Self::Original
            | Self::Booking => 1,
            Self::Editor | Self::Attachment | Self::Preview | Self::Dialog => 2,
        }
    }

    pub const fn types_text(self) -> bool {
        matches!(
            self,
            Self::Compose | Self::Signature | Self::Original | Self::Booking | Self::Editor
        )
    }

    pub const fn takes_steps(self) -> bool {
        !matches!(
            self,
            Self::Compose
                | Self::Editor
                | Self::Attachment
                | Self::Preview
                | Self::Dialog
        )
    }

    pub const fn claims_keys(self) -> bool {
        matches!(
            self,
            Self::Editor | Self::Attachment | Self::Preview | Self::Dialog
        )
    }

    pub fn overlaps(self, other: Self) -> bool {
        use Scope::*;
        if self == other || matches!(self, App) || matches!(other, App) {
            return true;
        }
        let pair = |a: Scope, b: Scope| (self == a && other == b) || (self == b && other == a);
        pair(Editor, Compose)
            || pair(Editor, Signature)
            || pair(Editor, Booking)
            || pair(Attachment, Mail)
            || pair(Attachment, Compose)
            || pair(Preview, Mail)
            || pair(Preview, Compose)
            || pair(Preview, Original)
            || pair(Booking, Calendar)
    }
}

/// The groups of the keyboard editor, in page order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardSection {
    Navigate,
    Act,
    Write,
    Format,
    Layout,
}

impl KeyboardSection {
    pub const ALL: [Self; 5] = [
        Self::Navigate,
        Self::Act,
        Self::Write,
        Self::Format,
        Self::Layout,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Navigate => "Navigate",
            Self::Act => "Act",
            Self::Write => "Write",
            Self::Format => "Format",
            Self::Layout => "Layout",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Navigate => "navigate",
            Self::Act => "act",
            Self::Write => "write",
            Self::Format => "format",
            Self::Layout => "layout",
        }
    }
}

/// One action in the keyboard editor, matching `crates/keymap/src/actions.rs`.
#[derive(Clone, Copy, Debug)]
pub struct ActionDef {
    pub id: &'static str,
    pub label: &'static str,
    pub section: KeyboardSection,
    pub scopes: &'static [Scope],
    pub keys: &'static [&'static str],
}

const APP: &[Scope] = &[Scope::App];
const MAIL: &[Scope] = &[Scope::Mail];
const WORK: &[Scope] = &[Scope::Mail, Scope::Calendar];
const COMPOSE: &[Scope] = &[Scope::Compose];
const EDITOR: &[Scope] = &[Scope::Editor];
const UNDO: &[Scope] = &[Scope::Mail, Scope::Calendar, Scope::Compose];
const CALENDAR: &[Scope] = &[Scope::Calendar];
const ZOOM: &[Scope] = &[Scope::Mail, Scope::Calendar, Scope::Preview];
const ZOOM_RESET: &[Scope] = &[Scope::Mail, Scope::Preview];
const ATTACHMENT: &[Scope] = &[Scope::Attachment, Scope::Preview];
const PREVIEW: &[Scope] = &[Scope::Preview];
const SIGNATURE: &[Scope] = &[Scope::Signature];
const ORIGINAL: &[Scope] = &[Scope::Original];
const DIALOG: &[Scope] = &[Scope::Dialog];
const BOOKING: &[Scope] = &[Scope::Booking];

const fn action(
    id: &'static str,
    label: &'static str,
    section: KeyboardSection,
    scopes: &'static [Scope],
    keys: &'static [&'static str],
) -> ActionDef {
    ActionDef {
        id,
        label,
        section,
        scopes,
        keys,
    }
}

use KeyboardSection::{Act, Format, Layout, Navigate, Write};

/// Every action the editor lists, grouped by section. Covers all 96 actions of the keymap.
pub const ACTIONS: &[ActionDef] = &[
    action("app.commandPalette", "Command palette", Navigate, APP, &["Ctrl+K"]),
    action("app.goMail", "Go to mail", Navigate, APP, &["G,M"]),
    action("app.goCalendar", "Go to calendar", Navigate, APP, &["G,C"]),
    action("app.back", "Back", Navigate, APP, &["Alt+Left"]),
    action("app.forward", "Forward", Navigate, APP, &["Alt+Right"]),
    action("workspace.next", "Next", Navigate, WORK, &["J"]),
    action("workspace.previous", "Previous", Navigate, WORK, &["K"]),
    action("workspace.search", "Search", Navigate, WORK, &["/"]),
    action("workspace.account1", "Go to account 1", Navigate, WORK, &["G,1"]),
    action("workspace.account2", "Go to account 2", Navigate, WORK, &["G,2"]),
    action("workspace.account3", "Go to account 3", Navigate, WORK, &["G,3"]),
    action("workspace.account4", "Go to account 4", Navigate, WORK, &["G,4"]),
    action("workspace.account5", "Go to account 5", Navigate, WORK, &["G,5"]),
    action("workspace.account6", "Go to account 6", Navigate, WORK, &["G,6"]),
    action("workspace.account7", "Go to account 7", Navigate, WORK, &["G,7"]),
    action("workspace.account8", "Go to account 8", Navigate, WORK, &["G,8"]),
    action("workspace.account9", "Go to account 9", Navigate, WORK, &["G,9"]),
    action("mail.open", "Open", Navigate, MAIL, &["Enter"]),
    action("mail.goInbox", "Go to Unified Inbox", Navigate, MAIL, &["G,I"]),
    action("mail.goStarred", "Go to Starred", Navigate, MAIL, &["G,S"]),
    action("mail.goSent", "Go to Sent", Navigate, MAIL, &["G,T"]),
    action("mail.goDrafts", "Go to Drafts", Navigate, MAIL, &["G,D"]),
    action("mail.goArchive", "Go to Archive", Navigate, MAIL, &["G,A"]),
    action("calendar.today", "Today", Navigate, CALENDAR, &["T"]),
    action("calendar.dayView", "Day", Navigate, CALENDAR, &["D"]),
    action("calendar.weekView", "Week", Navigate, CALENDAR, &["W"]),
    action("calendar.monthView", "Month", Navigate, CALENDAR, &["M"]),
    action("app.undo", "Undo", Act, UNDO, &["Z"]),
    action("mail.archive", "Archive", Act, MAIL, &["E"]),
    action("mail.delete", "Delete", Act, MAIL, &["#", "Delete"]),
    action("mail.star", "Star", Act, MAIL, &["S"]),
    action("mail.toggleRead", "Mark as read or unread", Act, MAIL, &["U"]),
    action("mail.move", "Move to folder", Act, MAIL, &["V"]),
    action("mail.select", "Select", Act, MAIL, &["X"]),
    action("mail.selectDown", "Select the next", Act, MAIL, &["Shift+J"]),
    action("mail.selectUp", "Select the previous", Act, MAIL, &["Shift+K"]),
    action("mail.selectAll", "Select all", Act, MAIL, &["Ctrl+A"]),
    action("mail.details", "Message details", Act, MAIL, &["I"]),
    action("mail.viewOriginal", "View original", Act, MAIL, &["Ctrl+U"]),
    action("mail.viewOptions", "View options", Act, MAIL, &["Shift+V"]),
    action("mail.togglePane", "Open or close the pane", Act, MAIL, &["F8"]),
    action("calendar.newEvent", "New event", Act, CALENDAR, &["N", "Ctrl+N"]),
    action("calendar.editEvent", "Edit event", Act, CALENDAR, &["E"]),
    action("attachment.save", "Save", Act, ATTACHMENT, &["Ctrl+S"]),
    action("attachment.copy", "Copy", Act, ATTACHMENT, &["Ctrl+C"]),
    action("attachment.openInApp", "Open in another app", Act, ATTACHMENT, &["Ctrl+O"]),
    action("preview.actualSize", "Actual size", Act, PREVIEW, &["Ctrl+1"]),
    action("preview.playPause", "Play or pause", Act, PREVIEW, &["K"]),
    action("preview.fullScreen", "Full screen", Act, PREVIEW, &["F"]),
    action("preview.saveAll", "Save all", Act, PREVIEW, &["Ctrl+Shift+S"]),
    action("signature.save", "Save", Act, SIGNATURE, &["Ctrl+Enter"]),
    action("signature.askAi", "Ask AI", Act, SIGNATURE, &["Ctrl+J"]),
    action("signature.toggleHtml", "HTML view", Act, SIGNATURE, &["Ctrl+Shift+H"]),
    action("original.find", "Find in source", Act, ORIGINAL, &["Ctrl+F"]),
    action("original.findNext", "Next match", Act, ORIGINAL, &["F3", "Ctrl+G"]),
    action(
        "original.findPrevious",
        "Previous match",
        Act,
        ORIGINAL,
        &["Shift+F3", "Ctrl+Shift+G"],
    ),
    action("original.save", "Save as .eml", Act, ORIGINAL, &["Ctrl+S"]),
    action("original.copySource", "Copy source", Act, ORIGINAL, &["Ctrl+Shift+C"]),
    action("dialog.confirm", "Confirm a dialog", Act, DIALOG, &["Ctrl+Enter"]),
    action("booking.save", "Save booking settings", Act, BOOKING, &["Ctrl+S"]),
    action("booking.confirm", "Confirm a booking", Act, BOOKING, &["Ctrl+Enter"]),
    action("workspace.toggleSidebar", "Show or hide the sidebar", Act, WORK, &["L"]),
    action("workspace.shortcuts", "Keyboard shortcuts", Act, WORK, &["?"]),
    action("mail.compose", "New message", Write, MAIL, &["C"]),
    action("mail.reply", "Reply", Write, MAIL, &["R"]),
    action("mail.replyAll", "Reply all", Write, MAIL, &["Shift+R"]),
    action("mail.replyList", "Reply to list", Write, MAIL, &["Ctrl+Shift+L"]),
    action("mail.forward", "Forward", Write, MAIL, &["F"]),
    action("compose.send", "Send", Write, COMPOSE, &["Ctrl+Enter"]),
    action("compose.sendAndArchive", "Send and archive", Write, COMPOSE, &["Ctrl+Alt+Enter"]),
    action("compose.sendLater", "Send later", Write, COMPOSE, &["Ctrl+Shift+L"]),
    action("compose.popOut", "Pop out", Write, COMPOSE, &["Ctrl+Shift+Enter"]),
    action("compose.attach", "Attach files", Write, COMPOSE, &["Ctrl+Shift+A"]),
    action("compose.externalEditor", "Write in your text editor", Write, COMPOSE, &["Ctrl+Shift+E"]),
    action("editor.bold", "Bold", Format, EDITOR, &["Ctrl+B"]),
    action("editor.italic", "Italic", Format, EDITOR, &["Ctrl+I"]),
    action("editor.underline", "Underline", Format, EDITOR, &["Ctrl+U"]),
    action("editor.strikethrough", "Strikethrough", Format, EDITOR, &["Ctrl+Shift+X"]),
    action("editor.code", "Code", Format, EDITOR, &["Ctrl+E"]),
    action("editor.link", "Link", Format, EDITOR, &["Ctrl+K"]),
    action("editor.numberedList", "Numbered list", Format, EDITOR, &["Ctrl+Shift+7"]),
    action("editor.bulletedList", "Bulleted list", Format, EDITOR, &["Ctrl+Shift+8"]),
    action("editor.quote", "Quote", Format, EDITOR, &["Ctrl+Shift+9"]),
    action("editor.indent", "Increase indent", Format, EDITOR, &["Ctrl+]"]),
    action("editor.outdent", "Decrease indent", Format, EDITOR, &["Ctrl+["]),
    action("editor.clearFormatting", "Remove formatting", Format, EDITOR, &["Ctrl+\\"]),
    action("editor.pasteAsText", "Paste as text", Format, EDITOR, &["Ctrl+Shift+V"]),
    action("editor.snippets", "Snippets", Format, EDITOR, &["Ctrl+;"]),
    action("app.settings", "Settings", Layout, APP, &["Ctrl+,"]),
    action("app.quit", "Quit", Layout, APP, &["Ctrl+Q"]),
    action("app.focusNext", "Move the focus to the next pane", Layout, APP, &["F6"]),
    action("app.focusPrevious", "Move the focus to the previous pane", Layout, APP, &["Shift+F6"]),
    action("mail.toggleFullView", "Full view", Layout, MAIL, &["Shift+F8"]),
    action("view.zoomIn", "Zoom in", Layout, ZOOM, &["Ctrl++", "Ctrl+="]),
    action("view.zoomOut", "Zoom out", Layout, ZOOM, &["Ctrl+-"]),
    action("view.zoomReset", "Reset zoom", Layout, ZOOM_RESET, &["Ctrl+0"]),
];

/// Public lookup by action id.
pub fn find_action(id: &str) -> Option<&'static ActionDef> {
    ACTIONS.iter().find(|def| def.id == id)
}

pub fn action_label(id: &str) -> &'static str {
    find_action(id).map_or("Unknown action", |def| def.label)
}

/// Keys the app's controls keep for themselves (`crates/keymap/src/actions.rs`).
pub const RESERVED: &[&str] = &[
    "Esc", "Tab", "Shift+Tab", "Enter", "Shift+Enter", "Space", "Shift+Space",
    "Backspace", "Delete", "Left", "Right", "Up", "Down", "Shift+Left", "Shift+Right",
    "Shift+Up", "Shift+Down", "Home", "End", "PgUp", "PgDown", "Alt+Up", "Alt+Down",
    "Menu", "Shift+F10", "Ctrl+A", "Ctrl+C", "Ctrl+X", "Ctrl+V", "Ctrl+Z", "Ctrl+Shift+Z",
    "Ctrl+Y",
];

/// Keys the desktop takes before the app (`crates/keymap/src/system.rs`).
pub const SYSTEM: &[&str] = &[
    "Alt+Tab", "Alt+Shift+Tab", "Alt+F4", "Alt+Space", "Ctrl+Alt+Delete",
    "Ctrl+Alt+Backspace", "Ctrl+Alt+F1", "Ctrl+Alt+F2", "Ctrl+Alt+F3", "Ctrl+Alt+F4",
    "Ctrl+Alt+F5", "Ctrl+Alt+F6", "Ctrl+Alt+F7", "Ctrl+Alt+F8", "Ctrl+Alt+F9",
    "Ctrl+Alt+F10", "Ctrl+Alt+F11", "Ctrl+Alt+F12",
];

/// One preset of built-in keys, matching `crates/keymap/src/presets.rs`.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    overrides: &'static [(&'static str, &'static [&'static str])],
}

impl Preset {
    /// The built-in keys of `def` in this preset.
    pub fn keys_of(&self, def: &ActionDef) -> &'static [&'static str] {
        self.overrides
            .iter()
            .find(|(id, _)| *id == def.id)
            .map_or(def.keys, |(_, keys)| keys)
    }
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "mailbox", name: "Mailbox", overrides: &[] },
    Preset {
        id: "superhuman",
        name: "Superhuman",
        overrides: &[
            ("mail.selectAll", &["Ctrl+Shift+A"]),
            ("mail.goArchive", &["G,E", "G,A"]),
            ("calendar.newEvent", &["B", "Ctrl+N"]),
            ("compose.sendAndArchive", &["Ctrl+Shift+Enter"]),
            ("compose.popOut", &["Ctrl+Shift+P"]),
        ],
    },
    Preset {
        id: "gmail",
        name: "Gmail",
        overrides: &[
            ("mail.open", &["Enter", "O"]),
            ("mail.toggleRead", &["Shift+U", "Shift+I"]),
            ("mail.selectAll", &["*,A", "Ctrl+A"]),
            ("mail.replyAll", &["A"]),
        ],
    },
    Preset {
        id: "thunderbird",
        name: "Thunderbird",
        overrides: &[
            ("mail.open", &["Enter", "Ctrl+O"]),
            ("mail.toggleRead", &["M"]),
            ("mail.archive", &["A"]),
            ("mail.compose", &["Ctrl+N"]),
            ("mail.reply", &["Ctrl+R"]),
            ("mail.replyAll", &["Ctrl+Shift+R"]),
            ("mail.forward", &["Ctrl+L"]),
            ("workspace.next", &["F"]),
            ("workspace.previous", &["B"]),
            ("workspace.search", &["Ctrl+Shift+K"]),
            ("calendar.newEvent", &["Ctrl+I"]),
            ("calendar.today", &["Alt+End"]),
            ("compose.sendLater", &["Ctrl+Shift+Enter"]),
            ("compose.popOut", &["Ctrl+Shift+P"]),
        ],
    },
];

pub fn preset_by_id(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}
