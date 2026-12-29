//! Mailbox UI kit foundation on Rune.
//!
//! Tokens come from `crates/tokens/data/tokens.json` and `icons.js` via `mailbox-tokens`.
//! Views never carry raw colors, radii, spacing, type sizes or motion values: they call these
//! helpers with a [`palette::Palette`]. This is the Phase 3 foundation; it is intentionally
//! small and grows only as screens need it (ADR 0033).

pub mod a11y;
pub mod icons;
pub mod lists;
pub mod metrics;
pub mod motion;
pub mod overlay;
pub mod palette;
pub mod primitives;
pub mod states;
pub mod typography;

pub use palette::{Layout, Palette};
