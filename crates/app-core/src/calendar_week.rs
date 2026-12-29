//! Pure calendar week logic: colors, demo fixture, conflicts, invitations and range layout.
//! The QML bridge of the same name lives in `mailbox`.

pub mod colors;
pub mod conflict;
pub mod demo;
pub mod invitation;
pub mod range;

#[cfg(test)]
pub(crate) use range::read as read_week;

use mailbox_core::contract::Error;

/// Text for people: the message alone, never the contract's prefix ("refused by the server:")
/// and never SQLite's own words.
pub fn user_text(error: &Error) -> String {
    match error {
        Error::Auth(m)
        | Error::Offline(m)
        | Error::Rejected(m)
        | Error::NotFound(m)
        | Error::Invalid(m)
        | Error::Server { message: m, .. } => m.clone(),
        Error::Storage(_) | Error::Parse(_) => {
            "Mailbox could not read or save its calendar data. Try again.".into()
        }
        Error::CursorExpired(_) => "Google Calendar must refresh this week again.".into(),
        Error::SendUnconfirmed | Error::Blocked { .. } => error.to_string(),
    }
}
