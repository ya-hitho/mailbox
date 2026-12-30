//! Scroll viewport helpers for long mail lists and reader pages.

use rune::{col, El, ScrollSpec};

/// A vertical scroll viewport that fills its parent's remaining height.
///
/// Callers add `.child(...)` with the content. Intermediate flex columns need `.min_h(0.0)`;
/// this viewport already sets it, as Rune's layout rules require.
pub fn vertical_scroll() -> El {
    col()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
}

/// A vertical scroll viewport for a page whose content is a single grown column.
pub fn page_scroll() -> El {
    vertical_scroll()
}

/// A horizontal scroll viewport (toolbar strip, attachment row).
pub fn horizontal_scroll() -> El {
    rune::row().w_full().min_w(0.0).scroll_x()
}
