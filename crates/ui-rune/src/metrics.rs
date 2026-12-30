//! Spacing, radius and size constants.
//!
//! Values mirror `crates/tokens/data/tokens.json` (`spacing`, `radius`, `size`). Until the
//! generator emits Rust constants, keep this the one module that names them. A test in
//! `mailbox-tokens` remains the source of truth for the token values.

pub mod space {
    pub const S1: f32 = 4.0;
    pub const S2: f32 = 8.0;
    pub const S3: f32 = 12.0;
    pub const S4: f32 = 16.0;
    pub const S6: f32 = 24.0;
    pub const S8: f32 = 32.0;
    pub const S12: f32 = 48.0;
}

pub mod radius {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 8.0;
    pub const LG: f32 = 12.0;
    pub const XL: f32 = 16.0;
    pub const FULL: f32 = 9999.0;
}

pub mod size {
    pub const CONTROL_SM: f32 = 26.0;
    pub const CONTROL_MD: f32 = 32.0;
    pub const ROW_COMPACT: f32 = 34.0;
    pub const ROW_COMFORTABLE: f32 = 56.0;
    pub const RAIL_WIDTH: f32 = 76.0;
    pub const SIDEBAR_WIDTH: f32 = 240.0;
    pub const SIDEBAR_MIN: f32 = 208.0;
    pub const SIDEBAR_MAX: f32 = 400.0;
    pub const LIST_WIDTH: f32 = 420.0;
    pub const LIST_MIN: f32 = 372.0;
    pub const LIST_MAX: f32 = 600.0;
    pub const READER_MIN: f32 = 600.0;
    pub const READER_COLUMN_MAX: f32 = 820.0;
    pub const WIDTH_COMPACT: f32 = 360.0;
    pub const WIDTH_MEDIUM: f32 = 916.0;
    pub const LIST_WIDTH_TIGHT: f32 = 320.0;
    pub const READER_WIDTH_TIGHT: f32 = 520.0;
    pub const WIDTH_EXPANDED: f32 = 1212.0;
    pub const TOUCH_TARGET: f32 = 44.0;
    pub const BOTTOM_BAR: f32 = 56.0;
    pub const PUSH_OFFSET: f32 = 24.0;
    pub const ROW_ACTION_WIDTH: f32 = 72.0;
}

/// Component-only value (ADR 0003): the shell's titlebar band height in points.
pub const TITLEBAR_HEIGHT: f32 = 36.0;

/// The room the frameless window's window buttons occupy at a page's top-right corner: a
/// scrollbar thumb there starts below them so a press does not close or maximize the window.
pub const SCROLLBAR_BUTTONS_ROOM: f32 = 48.0;

/// Component-only value: reader pane horizontal padding on a wide window (`--reader-pad`).
pub const READER_PAD: f32 = 40.0;

/// Component-only value: reader pane horizontal padding on a narrow window.
pub const READER_PAD_NARROW: f32 = 24.0;
