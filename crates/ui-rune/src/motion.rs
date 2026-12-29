//! Motion tokens from `tokens.json` (`duration`, `easing`, `spring`, `timing`, `gesture`).
//!
//! Durations are milliseconds before motion-scale. `scaled` multiplies by motion-scale;
//! `fade` keeps the exit cap when motion-scale is zero (ADR 0033).

use rune::Spring;

pub const DURATION_INSTANT_MS: f32 = 0.0;
pub const DURATION_FAST_MS: f32 = 90.0;
pub const DURATION_BASE_MS: f32 = 140.0;
pub const DURATION_SLOW_MS: f32 = 200.0;
pub const DURATION_TOAST_MS: f32 = 160.0;
pub const DURATION_EXIT_MS: f32 = 100.0;
pub const DURATION_SPIN_MS: f32 = 800.0;
pub const DURATION_PULSE_MS: f32 = 1200.0;
pub const DELAY_CARD_BODY_MS: f32 = 60.0;
pub const DURATION_PUSH_MS: f32 = 200.0;
pub const DURATION_POP_MS: f32 = 160.0;
pub const DURATION_SETTLE_MS: f32 = 320.0;
pub const STAGGER_ENTER_MS: f32 = 30.0;

pub const DELAY_TOOLTIP_MS: f32 = 500.0;
pub const DELAY_SPRING_MS: f32 = 500.0;
pub const DELAY_SKELETON_MS: f32 = 300.0;
pub const STAGGER_SKELETON_MS: f32 = 80.0;
pub const DELAY_SPINNER_MS: f32 = 400.0;
pub const DELAY_SLOW_STATUS_MS: f32 = 3000.0;
pub const MIN_SPINNER_MS: f32 = 600.0;
pub const DURATION_TOAST_LIFE_MS: f32 = 6000.0;
pub const DURATION_TOAST_ERROR_LIFE_MS: f32 = 10000.0;
pub const DURATION_UNDO_SEND_MS: f32 = 5000.0;
pub const DURATION_COPIED_MS: f32 = 1500.0;

pub const SPRING_SMOOTH: Spring = Spring::from_response(0.217, 1.0);
pub const SPRING_SNAPPY: Spring = Spring::from_response(0.143, 0.86);
pub const SPRING_BOUNCY: Spring = Spring::from_response(0.122, 0.62);
pub const SPRING_QUICK: Spring = Spring::from_response(0.094, 1.0);
pub const SPRING_SHELL: Spring = Spring::from_response(0.239, 0.9);

/// Applies the desktop motion scale (0 removes movement).
pub fn scaled(ms: f32, motion_scale: f32) -> f32 {
    if motion_scale <= 0.0 {
        0.0
    } else {
        ms * motion_scale
    }
}

/// Fades keep the exit duration when reduced motion is on, as the tokens require.
pub fn fade(ms: f32, motion_scale: f32) -> f32 {
    if motion_scale <= 0.0 {
        DURATION_EXIT_MS
    } else {
        ms * motion_scale
    }
}
