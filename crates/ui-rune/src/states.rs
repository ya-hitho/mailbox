//! Empty, loading, error and skeleton states shared by panes.

use rune::{col, el, row, spacer, text, El};

use crate::{icons, metrics, primitives, typography, Palette};

/// Skeleton row used while mail or a thread loads.
pub fn skeleton_row(p: &Palette, width_frac: f32) -> El {
    el()
        .w_frac(width_frac)
        .h(12.0)
        .radius(metrics::radius::SM)
        .fill(p.surface_hover())
        .opacity(0.55)
}

/// List/loading state with quiet skeleton lines and a caption.
pub fn loading_state(p: &Palette, message: &str, text_scale: f32) -> El {
    let mut body = col()
        .grow(1.0)
        .min_h(0.0)
        .padding(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(primitives::caption(p, message, text_scale));
    for (i, frac) in [0.92_f32, 0.78, 0.86, 0.64, 0.8, 0.72].into_iter().enumerate() {
        body = body.child(
            row()
                .key(format!("skeleton-{i}"))
                .gap(metrics::space::S2)
                .center_y()
                .child(el().size(20.0, 20.0).radius(10.0).fill(p.surface_hover()).opacity(0.55))
                .child(skeleton_row(p, frac)),
        );
    }
    body
}

pub fn empty_state(
    p: &Palette,
    icon_name: &str,
    title: &str,
    description: &str,
    action: Option<El>,
    text_scale: f32,
) -> El {
    let mut content = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(metrics::space::S8)
        .gap(metrics::space::S2)
        .role(crate::a11y::STATUS)
        .label(format!("{title}. {description}"))
        .child(icons::icon(icon_name, 28.0, p.fg_subtle()))
        .child(
            text(title)
                .font(typography::style("text-subtitle", text_scale))
                .color(p.fg()),
        )
        .child(
            text(description)
                .font(typography::style("text-body", text_scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    if let Some(element) = action {
        content = content.child(spacer().h(metrics::space::S2)).child(element);
    }
    content
}

pub fn error_state(
    p: &Palette,
    title: &str,
    description: &str,
    retry: El,
    text_scale: f32,
) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(metrics::space::S8)
        .gap(metrics::space::S2)
        .role(crate::a11y::STATUS)
        .label(format!("{title}. {description}"))
        .child(icons::icon("alert", 28.0, p.danger()))
        .child(
            text(title)
                .font(typography::style("text-subtitle", text_scale))
                .color(p.fg()),
        )
        .child(
            text(description)
                .font(typography::style("text-body", text_scale))
                .color(p.fg_subtle())
                .wrap(),
        )
        .child(spacer().h(metrics::space::S2))
        .child(retry)
}
