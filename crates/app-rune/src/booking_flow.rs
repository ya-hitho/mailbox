//! Booking flow screen for the Rune app: setup wizard, event-type editor, weekly hours and
//! share times.
//!
//! This module is self-contained and side-effect free: it owns demo state, the decision calls
//! to `mailbox_app_core::booking_ui::dispatch`, keyboard handling, and the token-driven Rune
//! views. No Qt, no network, no store, no timers.
//!
//! # Integration steps
//!
//! 1. Add `mod booking_flow;` to `crates/app-rune/src/main.rs`.
//! 2. Add `pub booking_flow: booking_flow::BookingFlowState` to the shell `State` in
//!    `state.rs`, initialized with `BookingFlowState::demo()` (or `BookingFlowState::demo()`
//!    under `--demo`).
//! 3. Implement [`BookingFlowHost`] for `State`: return that field from `booking_flow` and
//!    `booking_flow_mut`.
//! 4. From a screen route or overlay call
//!    `booking_flow::view(s, BookingFlowContext::new(s.palette(), s.text_scale))`. The view
//!    reads the palette from the context, so dark, light, islands and inverted layouts all
//!    work through the existing [`mailbox_ui_rune::Palette`]. The editor dialog is built by
//!    the same call when `booking_flow.editor` is open; [`editor_modal`] is also public for
//!    hosts that draw it as a separate overlay.
//! 5. Keyboard: the root element owns Enter (Continue/Turn on) and Escape (Back, or close the
//!    editor when it has no unsaved changes). Text fields consume their own keys first.
//! 6. Wire real async work to the state methods instead of the demo helpers:
//!    - slug check: `resolve_slug_check(free, &suggestions)` or `slug_check_failed(field, text)`
//!    - share times: `set_share_answer(&json)` and `share_error(text)`
//!    - turn on: `fail_turn_on(step, text)` and `finish_turn_on()` when the service replies
//!    - save: `editor_save()` returns true when a save plan exists, then the host persists the
//!      event type and can call `editor_refused(target, field, text)` when the service refuses.
//! 7. Tests live in `booking_flow/tests.rs`: run `cargo test -p mailbox-rune booking_flow`.

mod json;
mod service;
mod state;
mod view;
#[cfg(test)]
mod tests;

pub use state::*;
pub use view::{editor_modal, view, BookingFlowContext, BookingFlowHost};
