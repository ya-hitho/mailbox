//! Profile ownership shared by the old Qt app and the Rune app.
//!
//! A profile has one writer. The lock file `profile.lock` keeps two new binaries apart, and
//! the legacy directory lock keeps an unmodified old binary away (ADR 0032).

mod lock;

pub use lock::{LockError, ProfileLock};
