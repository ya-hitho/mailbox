//! Settings sidebar sections and their order.

use crate::settings::strings;

/// One section in the Settings sidebar, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Appearance,
    Compose,
    Keyboard,
    Accounts,
    ImportExport,
    Notifications,
    Privacy,
    Booking,
    AiAgents,
    Advanced,
    About,
}

impl Section {
    pub const ALL: [Section; 12] = [
        Section::General,
        Section::Appearance,
        Section::Compose,
        Section::Keyboard,
        Section::Accounts,
        Section::ImportExport,
        Section::Notifications,
        Section::Privacy,
        Section::Booking,
        Section::AiAgents,
        Section::Advanced,
        Section::About,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::General => 0,
            Self::Appearance => 1,
            Self::Compose => 2,
            Self::Keyboard => 3,
            Self::Accounts => 4,
            Self::ImportExport => 5,
            Self::Notifications => 6,
            Self::Privacy => 7,
            Self::Booking => 8,
            Self::AiAgents => 9,
            Self::Advanced => 10,
            Self::About => 11,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Compose => "compose",
            Self::Keyboard => "keyboard",
            Self::Accounts => "accounts",
            Self::ImportExport => "import-export",
            Self::Notifications => "notifications",
            Self::Privacy => "privacy",
            Self::Booking => "booking",
            Self::AiAgents => "ai-agents",
            Self::Advanced => "advanced",
            Self::About => "about",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::General => strings::SECTION_GENERAL,
            Self::Appearance => strings::SECTION_APPEARANCE,
            Self::Compose => strings::SECTION_COMPOSE,
            Self::Keyboard => strings::SECTION_KEYBOARD,
            Self::Accounts => strings::SECTION_ACCOUNTS,
            Self::ImportExport => strings::SECTION_IMPORT_EXPORT,
            Self::Notifications => strings::SECTION_NOTIFICATIONS,
            Self::Privacy => strings::SECTION_PRIVACY,
            Self::Booking => strings::SECTION_BOOKING,
            Self::AiAgents => strings::SECTION_AI,
            Self::Advanced => strings::SECTION_ADVANCED,
            Self::About => strings::SECTION_ABOUT,
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::General => strings::SUMMARY_GENERAL,
            Self::Appearance => strings::SUMMARY_APPEARANCE,
            Self::Compose => strings::SUMMARY_COMPOSE,
            Self::Keyboard => strings::SUMMARY_KEYBOARD,
            Self::Accounts => strings::SUMMARY_ACCOUNTS,
            Self::ImportExport => strings::SUMMARY_IMPORT_EXPORT,
            Self::Notifications => strings::SUMMARY_NOTIFICATIONS,
            Self::Privacy => strings::SUMMARY_PRIVACY,
            Self::Booking => strings::SUMMARY_BOOKING,
            Self::AiAgents => strings::SUMMARY_AI,
            Self::Advanced => strings::SUMMARY_ADVANCED,
            Self::About => strings::SUMMARY_ABOUT,
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::General => "sliders",
            Self::Appearance => "droplet",
            Self::Compose => "pencil",
            Self::Keyboard => "keyboard",
            Self::Accounts => "people",
            Self::ImportExport => "download",
            Self::Notifications => "bell",
            Self::Privacy => "shield",
            Self::Booking => "link",
            Self::AiAgents => "bot",
            Self::Advanced => "settings",
            Self::About => "info",
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub const fn previous(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}
