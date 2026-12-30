//! Keyboard editor screen for the Phase 5 Rune app.
//!
//! Owns the keyboard settings state, the action table and preset data matching
//! `crates/keymap` (`actions.rs`, `presets.rs`, `keymap.rs`), clash and refusal rules, recording,
//! undo/redo, save status and a token-driven Rune view. The saved payload is built through
//! `mailbox_app_core::keymap::KeymapSession` so the core owns the saved JSON form. No Qt, QML,
//! network or filesystem code is involved.
//!
//! # Integration steps
//!
//! 1. Add `mod keyboard;` to `crates/app-rune/src/main.rs`.
//! 2. Add `pub keyboard: keyboard::KeyboardState` to the shell `State` in `state.rs`, built with
//!    `KeyboardState::demo()` for `--demo` or `KeyboardState::new()` with saved keys when the
//!    profile store is open.
//! 3. Implement [`KeyboardHost`] for `State`: return the field from `keyboard` and `keyboard_mut`,
//!    and in `keyboard_saved(save)` persist `save.preset` and `save.saved` through the profile store.
//! 4. Add a screen route or dialog and render with
//!    `keyboard::view(s, KeyboardContext::new(s.palette(), s.text_scale))`, passing
//!    `.with_loading(true)` while a slow load runs.
//! 5. Route keys to `KeyboardState::handle_key` when recording is active: the view root already
//!    does this with `on_key`, and Enter keeps the recorded chord, Esc cancels, Backspace removes
//!    the last press.
//! 6. Tests live in `keyboard/tests.rs`: run `cargo test -p mailbox-rune keyboard`.

mod data;
mod rules;
mod state;
mod view;
#[cfg(test)]
mod tests;

pub use data::*;
pub use rules::*;
pub use state::*;
pub use view::view;
