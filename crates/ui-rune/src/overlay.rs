//! Dialog, scrim and popover helpers.

use std::rc::Rc;

use rune::{col, el, row, spacer, text, El};

use crate::{a11y, metrics, primitives, typography, Palette};

/// A full-window scrim that centers `child`, used behind dialogs and palettes.
pub fn scrim(p: &Palette, child: El) -> El {
    el()
        .key("overlay-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(p.scrim())
        .center()
        .child(child)
}

/// A full-window scrim that centers `child` horizontally with `top` px above the window top.
pub fn top_scrim(p: &Palette, child: El, top: f32) -> El {
    col()
        .key("overlay-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(p.scrim())
        .items_center()
        .pt(top)
        .child(child)
}

/// A modal dialog surface with role, label, dismiss handler and token shadows.
pub fn dialog<S: 'static>(
    p: &Palette,
    key: &'static str,
    title: &str,
    body: El,
    actions: El,
    dismiss: impl Fn(&mut S) + 'static,
) -> El {
    primitives::apply_shadow(
        col()
            .key(key)
            .role(a11y::DIALOG)
            .label(title.to_string())
            .modal(true, dismiss)
            .w(380.0)
            .padding(metrics::space::S6)
            .gap(metrics::space::S3)
            .fill(p.surface_raised())
            .radius(metrics::radius::XL)
            .child(
                text(title.to_string())
                    .font(typography::style("text-subtitle", 1.0))
                    .color(p.fg()),
            )
            .child(body)
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .child(spacer())
                    .child(actions),
            ),
        p.shadow_popover(),
    )
}

/// A raised popover panel (menus, command palette, tooltips).
pub fn popover_panel(p: &Palette, child: El) -> El {
    primitives::apply_shadow(
        el()
            .fill(p.surface_raised())
            .radius(metrics::radius::XL)
            .padding(metrics::space::S2)
            .child(child),
        p.shadow_popover(),
    )
}

/// Small confirmation dialog helper with one primary action.
pub fn notice_dialog<S: 'static>(
    p: &Palette,
    key: &'static str,
    title: &str,
    message: &str,
    close_label: &str,
    close: impl Fn(&mut S) + 'static,
) -> El {
    let close = Rc::new(close);
    let body = text(message.to_string())
        .font(typography::style("text-body", 1.0))
        .color(p.fg_muted())
        .wrap();
    let for_button = close.clone();
    let actions = row().gap(metrics::space::S2).child(primitives::button(
        p,
        close_label,
        primitives::ButtonVariant::Secondary,
        primitives::ButtonSize::Md,
        move |s: &mut S| {
            let call = &*for_button;
            call(s)
        },
    ));
    let for_dismiss = close;
    dialog(p, key, title, body, actions, move |s: &mut S| {
        let call = &*for_dismiss;
        call(s)
    })
}

/// A 1 px outline around a floating layer over arbitrary content, as tokens name.
pub fn outline(p: &Palette, element: El) -> El {
    element.border(1.0, p.line())
}
