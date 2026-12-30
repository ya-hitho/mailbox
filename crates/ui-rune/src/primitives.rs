//! Reusable token-driven controls and text helpers for Rune views.

use rune::{col, el, row, spacer, text, Color, El, Shadow, TextEdit};

use crate::{a11y, icons, metrics, typography};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Outline,
    Danger,
    Warning,
    Success,
}

/// Applies every layer of a shadow token (ring, inset highlight, blur) in token order.
pub fn apply_shadow(mut element: El, layers: &[Shadow]) -> El {
    for layer in layers {
        element = element.box_shadow(*layer);
    }
    element
}

pub fn card(p: &crate::Palette) -> El {
    apply_shadow(
        col()
            .fill(p.surface_card())
            .radius(metrics::radius::LG),
        p.shadow_card(),
    )
}

pub fn popover(p: &crate::Palette) -> El {
    apply_shadow(
        col()
            .fill(p.surface_raised())
            .radius(metrics::radius::XL),
        p.shadow_popover(),
    )
}

pub fn separator(p: &crate::Palette) -> El {
    el().w_full().h(1.0).fill(p.line())
}

pub fn vertical_separator(p: &crate::Palette) -> El {
    el().w(1.0).h_full().fill(p.line())
}

/// Focus ring from the focus tokens: 2 px accent ring with a 2 px gap.
pub fn focus_ring(element: El, p: &crate::Palette) -> El {
    element.focus_ring(2.0, 2.0, p.focus_color())
}

pub fn text_styled(
    value: impl Into<String>,
    style: &str,
    color: Color,
    text_scale: f32,
) -> El {
    let value: String = value.into();
    text(value)
        .font(typography::style(style, text_scale))
        .color(color)
}

pub fn title(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-title", p.fg(), scale)
}

pub fn subtitle(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-subtitle", p.fg(), scale)
}

pub fn heading(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-heading", p.fg(), scale)
}

pub fn body(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-body", p.fg(), scale)
}

pub fn row_text(p: &crate::Palette, value: impl Into<String>, unread: bool, scale: f32) -> El {
    let value: String = value.into();
    let style = if unread {
        typography::style_weight("text-row", 600.0, scale)
    } else {
        typography::style("text-row", scale)
    };
    text(value).font(style).color(p.fg())
}

pub fn caption(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-caption", p.fg_subtle(), scale)
}

pub fn label(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-label", p.fg(), scale)
}

pub fn control_text(p: &crate::Palette, value: impl Into<String>, scale: f32) -> El {
    text_styled(value, "text-control", p.fg(), scale)
}

fn button_size(size: ButtonSize) -> (f32, f32, f32) {
    match size {
        ButtonSize::Sm => (
            metrics::size::CONTROL_SM,
            metrics::space::S2,
            metrics::radius::SM,
        ),
        ButtonSize::Md => (
            metrics::size::CONTROL_MD,
            metrics::space::S3,
            metrics::radius::MD,
        ),
    }
}

fn button_base<S: 'static>(
    p: &crate::Palette,
    label_text: String,
    variant: ButtonVariant,
    size: ButtonSize,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let (height, pad_x, radius) = button_size(size);
    let fg = match variant {
        ButtonVariant::Primary => p.fg_on_primary(),
        ButtonVariant::Danger => p.danger(),
        _ => p.fg(),
    };
    let fill = match variant {
        ButtonVariant::Primary => p.primary(),
        _ => Color::TRANSPARENT,
    };
    let mut element = row()
        .h(height)
        .px(pad_x)
        .gap(metrics::space::S1)
        .radius(radius)
        .center_y()
        .fill(fill)
        .role(a11y::BUTTON)
        .label(label_text)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .on_press(move |s: &mut S| on_press(s));
    element = match variant {
        ButtonVariant::Primary => element
            .hover_fill(p.primary_hover())
            .press_fill(p.primary_active()),
        ButtonVariant::Secondary => element
            .border(1.0, p.line_strong())
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed()),
        ButtonVariant::Ghost => element
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed()),
        ButtonVariant::Danger => element
            .border(1.0, p.danger())
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed()),
    };
    element
}

fn button_foreground(p: &crate::Palette, variant: ButtonVariant) -> Color {
    match variant {
        ButtonVariant::Primary => p.fg_on_primary(),
        ButtonVariant::Danger => p.danger(),
        _ => p.fg(),
    }
}

pub fn button<S: 'static>(
    p: &crate::Palette,
    label_text: impl Into<String>,
    variant: ButtonVariant,
    size: ButtonSize,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label_text: String = label_text.into();
    let fg = button_foreground(p, variant);
    let font = typography::style("text-label", 1.0);
    button_base(p, label_text.clone(), variant, size, on_press)
        .child(text(label_text).font(font).color(fg))
}

pub fn button_with_icon<S: 'static>(
    p: &crate::Palette,
    icon_name: &str,
    label_text: impl Into<String>,
    variant: ButtonVariant,
    size: ButtonSize,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label_text: String = label_text.into();
    let fg = button_foreground(p, variant);
    let icon_size = match size {
        ButtonSize::Sm => 14.0,
        ButtonSize::Md => 16.0,
    };
    let font = typography::style("text-label", 1.0);
    button_base(p, label_text.clone(), variant, size, on_press)
        .child(icons::icon(icon_name, icon_size, fg).key("icon"))
        .child(text(label_text).font(font).color(fg).key("label"))
}

pub fn icon_button<S: 'static>(
    p: &crate::Palette,
    icon_name: &str,
    label_text: impl Into<String>,
    active: bool,
    size: ButtonSize,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label_text: String = label_text.into();
    let (side, _pad_x, radius) = button_size(size);
    let icon_size = match size {
        ButtonSize::Sm => 14.0,
        ButtonSize::Md => 16.0,
    };
    let fill = if active { p.nav_selected() } else { Color::TRANSPARENT };
    let fg = if active { p.fg() } else { p.fg_muted() };
    el()
        .size(side, side)
        .radius(radius)
        .center()
        .fill(fill)
        .role(a11y::BUTTON)
        .label(label_text.clone())
        .description(label_text)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(move |s: &mut S| on_press(s))
        .child(icons::icon(icon_name, icon_size, fg))
}

/// A 40 px rail button: no persistent fill, fg when current or hovered, fg-subtle otherwise.
pub fn rail_button<S: 'static>(
    p: &crate::Palette,
    icon_name: &str,
    label_text: impl Into<String>,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label_text: String = label_text.into();
    el()
        .size(40.0, 40.0)
        .radius(metrics::radius::MD)
        .center()
        .fill(Color::TRANSPARENT)
        .role(a11y::BUTTON)
        .label(label_text.clone())
        .description(label_text)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(move |s: &mut S| on_press(s))
        .child(icons::icon(icon_name, 20.0, if active { p.fg() } else { p.fg_subtle() }))
}

pub fn badge(
    p: &crate::Palette,
    value: impl Into<String>,
    tone: BadgeTone,
    scale: f32,
) -> El {
    let value: String = value.into();
    let (fill, fg, border) = match tone {
        BadgeTone::Neutral => (p.surface_hover(), p.fg_muted(), None),
        BadgeTone::Accent => (p.accent_soft(), p.accent_on_soft(), None),
        BadgeTone::Outline => (Color::TRANSPARENT, p.fg_muted(), Some(p.line_strong())),
        BadgeTone::Danger => (p.danger_soft(), p.danger_on_soft(), None),
        BadgeTone::Warning => (Color::TRANSPARENT, p.warning(), Some(p.warning())),
        BadgeTone::Success => (Color::TRANSPARENT, p.success(), Some(p.success())),
    };
    let mut element = row()
        .h(20.0)
        .px(metrics::space::S2)
        .radius(metrics::radius::SM)
        .center_y()
        .fill(fill)
        .child(
            text(value)
                .font(typography::style("text-label-sm", scale))
                .color(fg),
        );
    if let Some(color) = border {
        element = element.border(1.0, color);
    }
    element
}

pub fn kbd(p: &crate::Palette, keys: impl Into<String>, scale: f32) -> El {
    let keys: String = keys.into();
    let mut parts: Vec<&str> = Vec::new();
    for token in keys
        .split(|c: char| c == '+' || c.is_whitespace())
        .filter(|token| !token.is_empty())
    {
        if token.contains(',') && token.len() > 1 {
            parts.extend(token.split(',').filter(|part| !part.is_empty()));
        } else {
            parts.push(token);
        }
    }
    let mut caps = row().items_center().gap(3.0);
    for part in parts {
        caps = caps.child(
            el()
                .h(18.0)
                .min_w(18.0)
                .px(5.0)
                .radius(metrics::radius::XS)
                .center()
                .fill(p.surface())
                .border(1.0, p.line_strong())
                .child(
                    text(part.to_string())
                        .font(typography::style("mono-key", scale))
                        .color(p.fg_muted()),
                ),
        );
    }
    caps
}

pub fn unread_dot(p: &crate::Palette, visible: bool) -> El {
    let dot = el()
        .size(6.0, 6.0)
        .radius(3.0)
        .fill(p.accent_solid());
    if visible {
        dot
    } else {
        el().size(6.0, 6.0)
    }
}

pub fn account_dot(p: &crate::Palette, tone: usize, size: f32) -> El {
    el()
        .size(size, size)
        .radius(size * 0.5)
        .fill(p.account(tone))
}

pub fn avatar(
    p: &crate::Palette,
    initials: impl Into<String>,
    tone: usize,
    size: f32,
    scale: f32,
) -> El {
    let initials: String = initials.into();
    let color = p.account(tone);
    let style = if size <= 24.0 {
        "text-micro"
    } else {
        "text-initials"
    };
    el()
        .size(size, size)
        .radius(size * 0.5)
        .center()
        .fill(color.alpha(0.22))
        .child(
            text(initials)
                .font(typography::style(style, scale))
                .color(color),
        )
}

pub fn field_shell(p: &crate::Palette, child: El, invalid: bool) -> El {
    row()
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .fill(p.surface_raised())
        .border(
            1.0,
            if invalid {
                p.danger()
            } else {
                p.line()
            },
        )
        .hover_border(if invalid {
            p.danger()
        } else {
            p.control_hover()
        })
        .focus_within_ring(1.0, 1.0, if invalid { p.danger() } else { p.accent_solid() })
        .child(child)
}

/// A single-line search/input field tied to a `TextEdit` on state `S`.
pub fn text_field<S: 'static>(
    p: &crate::Palette,
    edit: &TextEdit,
    key: &'static str,
    label_text: &str,
    placeholder: &str,
    scale: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label_text)
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder, p.fg_subtle())
        .on_edit(on_edit);
    field_shell(p, input, false)
}

/// A section header row with a title and optional trailing action element.
pub fn pane_header(
    p: &crate::Palette,
    value: impl Into<String>,
    scale: f32,
    trailing: Option<El>,
) -> El {
    let value: String = value.into();
    let mut header = row()
        .w_full()
        .h(48.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            text(value)
                .font(typography::style("text-heading", scale))
                .color(p.fg()),
        )
        .child(spacer());
    if let Some(element) = trailing {
        header = header.child(element);
    }
    header
}

/// Simple centered row of a leading icon and label, used for account/folder headers.
pub fn icon_label(
    p: &crate::Palette,
    icon_name: &str,
    value: impl Into<String>,
    color: Color,
    scale: f32,
) -> El {
    let value: String = value.into();
    row()
        .gap(metrics::space::S2)
        .center_y()
        .child(icons::icon(icon_name, 16.0, color))
        .child(
            text(value)
                .font(typography::style("text-control", scale))
                .color(color),
        )
}

/// Vertical stack used as a fallback when a view has no children.
pub fn empty_box() -> El {
    col().w_full().h_full()
}
