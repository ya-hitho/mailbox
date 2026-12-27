//! What the Linux desktop allows Mailbox, for Settings › General and › Notifications: the
//! default email app, the login item and notifications. A check the desktop cannot answer is
//! `None`, which Settings does not show; it can also open its notification settings page.
//!
//! Every function blocks (D-Bus, processes, the notification center): call it off the GUI
//! thread. No Qt.

use crate::system_impl as imp;

/// What the system allows, one read. A field is `None` where this system has no such check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// The app that opens `mailto:` links.
    pub mail: Option<MailHandler>,
    /// Start at login.
    pub login: Option<Login>,
    /// Banners for new mail.
    pub notifications: Option<Notifications>,
}

/// The app that opens `mailto:` links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailHandler {
    Mailbox,
    /// Another app, by its name; empty when the system names no app.
    Other(String),
}

/// The login item (the autostart entry the Background portal writes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Login {
    Off,
    On,
}

/// The notification permission as the person sees it in the system's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notifications {
    /// The desktop did not answer.
    Unknown,
    /// A notification service runs or can start.
    On,
    /// No notification service runs.
    Off,
}

/// A page of the system's settings that Mailbox opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Notifications for Mailbox.
    Notifications,
}

/// Reads every check.
pub fn read() -> State {
    imp::read()
}

/// Makes Mailbox open `mailto:` links; the system may ask the person first.
pub fn make_mail_handler() -> Result<(), String> {
    imp::make_mail_handler()
}

/// Whether this system has a settings page for `page` that Mailbox can open; Settings shows
/// the button only then.
pub fn has_settings_page(page: Page) -> bool {
    imp::has_settings_page(page)
}

/// Opens `page` in the system's settings, where this system has one for it.
pub fn open_settings(page: Page) {
    imp::open_settings(page)
}
