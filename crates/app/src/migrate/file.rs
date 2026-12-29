//! The Mailbox file in the app (docs/adr/0030): what an export puts in it, and what an import
//! takes from it. The format is `mailbox_migrate::file`.
//!
//! ```text
//! export:  settings, accounts, sign-ins ──▶ the person's file
//! import:  the file ──▶ accounts and sign-ins that are missing here, settings
//! ```
//!
//! No server is asked for anything. An import adds what is missing: it never removes or changes
//! an account that is here.

pub mod export;
pub mod import;
pub mod settings;
#[cfg(test)]
mod tests;

pub use mailbox_app_core::migrate_file::{Failed, Remap, Stop, Working, accounts, blocking};
