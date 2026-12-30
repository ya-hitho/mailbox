//! Scroll viewport helpers for long mail lists and reader pages.

use rune::{col, el, El, Live, ScrollPos, ScrollSpec};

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

/// A vertical scroll viewport with the kit's shared scrollbar: a thin thumb on the right edge
/// that follows the scroll offset live. `top_inset` keeps the thumb clear of window buttons that
/// the frameless window draws over the top-right corner (`metrics::SCROLLBAR_BUTTONS_ROOM`).
pub fn scroll_page(p: &crate::Palette, key: &str, top_inset: f32, content: El) -> El {
    let thumb = Live::new([0.0f32; 4]);
    let fill = Live::new(p.fg_subtle().alpha(0.55));
    let paint = thumb.clone();
    let viewport = col()
        .key(key.to_string())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .on_scroll_offset(move |at: ScrollPos| {
            let width = at.viewport[0].max(1.0);
            let height = at.viewport[1].max(1.0);
            let track_top = top_inset + 2.0;
            let track_height = (height - track_top - 4.0).max(1.0);
            let max = at.max[1].max(0.0);
            if max <= 0.0 || width <= 0.0 {
                paint.set([0.0, 0.0, 0.0, 0.0]);
                return;
            }
            let content_height = height + max;
            let thumb_height = (track_height * height / content_height.max(1.0))
                .clamp(24.0_f32.min(track_height), track_height);
            let travel = (track_height - thumb_height).max(0.0);
            let y = track_top + travel * (at.offset[1] / max).clamp(0.0, 1.0);
            paint.set([width - 8.0, y, 6.0, thumb_height]);
        })
        .child(content);
    col()
        .key(format!("{key}-area"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(viewport)
        .child(
            el()
                .key(format!("{key}-thumb"))
                .absolute(0.0, 0.0)
                .live_rect(&thumb)
                .radius(3.0)
                .live_fill(&fill)
                .a11y_hidden(),
        )
}

/// A horizontal scroll viewport (toolbar strip, attachment row).
pub fn horizontal_scroll() -> El {
    rune::row().w_full().min_w(0.0).scroll_x()
}
