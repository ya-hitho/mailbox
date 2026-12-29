//! Attachment previewer and attachment tray for the Rune app (Phase 4 slice).
//!
//! Self-contained state, pure decisions and token-driven Rune views for message attachments
//! and the compose tray. It reuses app-core rules: `attachment_kind::{declared, inspect, text}`,
//! `attachment_rules::runs_code`, and `message_attachments` limits and local preview phases.
//!
//! # Integration steps
//!
//! 1. Add `mod attachments;` to `crates/app-rune/src/main.rs`.
//! 2. Add `pub attachments: attachments::AttachmentState` to `State` in `state.rs` and
//!    initialise it with `AttachmentState::new()` (or `AttachmentState::demo()` for demo scenes).
//! 3. Implement [`AttachmentHost`] for `State` returning `&self.attachments` and
//!    `&mut self.attachments`.
//! 4. In `shell.rs`, render the preview overlay when `state.attachments.preview.open` with
//!    `attachments::view(state, AttachmentContext::new(state.palette(), state.text_scale))`.
//! 5. Render the compose tray inside the composer with
//!    `attachments::tray_view(state, AttachmentContext::new(state.palette(), state.text_scale))`.
//!    Render draft rows and the draft preview with `draft_tray_view` and `draft_view`.
//! 6. On the shell poll, call `state.attachments.preview.tick(elapsed_ms)` or drive
//!    `advance_progress`, `complete_download` and `fail_download` from the file adapter.
//! 7. Implement the `AttachmentHost` callbacks for file system and dialog work. The defaults
//!    update state and return an `Intent` for the controller.
//! 8. Add keymap actions for preview close, navigation, zoom and page moves; the view's own
//!    `handle_key` handles Escape, Left/Right, Home/End, PageUp/PageDown, +, -, 0, 1, R, W,
//!    Space, [, ] and ?.
//!
//! No file, network or GUI threading code lives here. The model accepts real local paths and
//! byte sources; demo fixtures fill their bytes for the demo scenes.

mod actions;
mod draft;
mod draft_view;
mod model;
mod preview;
mod tray;
mod tray_view;
mod view;

pub use actions::*;
pub use draft::*;
pub use draft_view::{draft_tray_view, draft_view};
pub use model::*;
pub use preview::*;
pub use tray::*;
pub use tray_view::tray_view;
pub use view::view;

use mailbox_app_core::message_attachments;

/// Maximum number of chips in the compose attachment tray.
pub const MAX_TRAY: usize = 8;
/// Preview size limit in bytes, from app-core (25 MB).
pub const PREVIEW_LIMIT: f64 = message_attachments::PREVIEW_LIMIT;
/// Minimum preview zoom.
pub const ZOOM_MIN: f32 = 0.25;
/// Maximum preview zoom.
pub const ZOOM_MAX: f32 = 4.0;
/// Zoom step multiplier.
pub const ZOOM_STEP: f32 = 1.25;

/// Demo prose fixture used for text and code previews.
pub const DEMO_TEXT: &str =
    "Quarterly plan\n\nShip the attachment previewer.\nReview the draft before Friday.\n";
/// Demo attached-message fixture.
pub const DEMO_MAIL: &str = "From: Lina Haddad <lina@example.com>\nTo: you@example.com\nSubject: Flight change\nDate: Mon, 28 Dec 2026 09:40:00 +0100\n\nThe flight now leaves at 18:25 from gate B12.\n";

/// Header-only PNG fixture: 800 x 600 pixels, enough for `attachment_kind::inspect`.
pub const DEMO_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 3,
    0x20, 0, 0, 2, 0x58, 8, 6, 0, 0, 0,
];
/// Small PDF fixture with a valid signature.
pub const DEMO_PDF: &[u8] = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n%%EOF\n";

#[cfg(test)]
mod tests;
