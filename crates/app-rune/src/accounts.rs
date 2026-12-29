//! Accounts, onboarding, AI backends and agent access for the Phase 5 Rune app.
//!
//! One self-contained screen module: account list and detail, add-account wizard (first-run
//! welcome, provider chooser, email, lookup, sign-in, IMAP/SMTP, import from other mail apps,
//! success and failure), removal confirmation, AI backend status and the agent access table.
//! Rules come from `mailbox_app_core::agent_access`, `add_account` and `settings_misc` where
//! the input is plain text or core types. No Qt, no network and no profile store writes.
//!
//! # Integration steps
//!
//! 1. Add `mod accounts;` to `crates/app-rune/src/main.rs`.
//! 2. Add `pub accounts: accounts::AccountsState` to the shell `State` and start it with
//!    `accounts::AccountsState::demo()` in demo mode, or `AccountsState::new()` with an empty
//!    list when real accounts load from the store.
//! 3. Implement [`AccountsHost`] for `State`: return the field from `accounts` and
//!    `accounts_mut`. The default hook ignores outcomes.
//! 4. Add `Screen::Accounts` (or route from Settings) and render with
//!    `accounts::view(state, AccountsContext::new(state.palette(), state.text_scale))`.
//!    The module draws its own account/agent tabs, account list, detail pane and modals.
//! 5. Wire async work in the shell: call `wizard_advance_looking()` after provider lookup,
//!    `wizard_connection_failed(message)` on a failed check, and read `wizard().added_id`
//!    / `wizard().import_queue` to know what the user confirmed. AI lookups fill
//!    `state.ai.backends` and `state.ai.looked`. Removal calls `confirm_remove()` and then
//!    the shell removes the account from its store.
//! 6. Keyboard: the view sets focusable rows, dialogs and fields. Route Escape to
//!    `wizard_back()` or `cancel_remove()` in the shell key handler if wanted.

pub mod service;
pub(crate) mod import;
mod state;
mod view;
#[cfg(test)]
mod tests;

pub use state::*;
pub use view::view;
