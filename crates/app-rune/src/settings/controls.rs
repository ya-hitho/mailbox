//! Reusable token-driven control rows for the Settings view.

use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, metrics, typography, Palette};
use rune::{col, el, row, text, Color, El};

use crate::settings::strings;
use crate::settings::{SettingsAction, SettingsHost, StatusKind, WriteStatus};

pub fn group(
    p: &Palette,
    key: &str,
    title: &str,
    subtitle: Option<&str>,
    rows: Vec<El>,
    scale: f32,
) -> El {
    let mut head = col().w_full().gap(2.0);
    if !title.is_empty() {
        head = head.child(
            text(title.to_owned())
                .font(typography::style_weight("text-subtitle", 500.0, scale))
                .color(p.fg()),
        );
    }
    if let Some(subtitle) = subtitle {
        head = head.child(
            text(subtitle.to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    }
    let mut body = col().w_full().min_w(0.0).gap(0.0);
    for (index, row_el) in rows.into_iter().enumerate() {
        if index > 0 {
            body = body.child(separator_row(p));
        }
        body = body.child(row_el);
    }
    let card = primitives::card(p)
        .key(format!("settings-group-{key}"))
        .w_full()
        .padding(metrics::space::S1)
        .border(1.0, p.line_strong())
        .child(body);
    let mut wrapper = col().key(format!("settings-section-{key}")).w_full();
    if !title.is_empty() || subtitle.is_some() {
        wrapper = wrapper.gap(metrics::space::S3).child(head);
    }
    wrapper.child(card)
}

fn separator_row(p: &Palette) -> El {
    row()
        .w_full()
        .px(metrics::space::S3)
        .a11y_hidden()
        .child(el().grow(1.0).h(1.0).fill(p.line_strong()))
}

pub fn setting_row(
    p: &Palette,
    key: &str,
    title: &str,
    description: &str,
    control: El,
    scale: f32,
) -> El {
    row()
        .key(format!("settings-row-{key}"))
        .w_full()
        .min_h(64.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S4)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_owned())
                        .font(typography::style_weight("text-heading", 500.0, scale))
                        .color(p.fg()),
                )
                .child(
                    text(description.to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                ),
        )
        .child(control)
}

pub fn toggle_row<S: SettingsHost + 'static>(
    p: &Palette,
    key: &str,
    title: &str,
    description: &str,
    on: bool,
    action: SettingsAction,
    scale: f32,
) -> El {
    row()
        .key(format!("settings-toggle-{key}"))
        .w_full()
        .min_h(64.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S4)
        .radius(metrics::radius::MD)
        .center_y()
        .role("switch")
        .label(title.to_owned())
        .description(description.to_owned())
        .checked(on)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(handler::<S>(action))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_owned())
                        .font(typography::style_weight("text-heading", 500.0, scale))
                        .color(p.fg()),
                )
                .child(
                    text(description.to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                )
                .a11y_hidden(),
        )
        .child(switch_visual(p, on).a11y_hidden())
}

fn switch_visual(p: &Palette, on: bool) -> El {
    let mut track = row()
        .size(32.0, 18.0)
        .padding(2.0)
        .radius(9.0)
        .center_y()
        .fill(if on { p.primary() } else { p.control_off() });
    if on {
        track = track.justify_end();
    }
    track.child(
        el().size(14.0, 14.0)
            .radius(7.0)
            .fill(p.canvas()),
    )
}

pub fn select_button<S: SettingsHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    value: &str,
    width: f32,
    action: SettingsAction,
    scale: f32,
) -> El {
    row()
        .key(format!("settings-select-{key}"))
        .w(width)
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role("combobox")
        .label(label.to_owned())
        .description(value.to_owned())
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(p.surface_raised())
        .border(1.0, p.line())
        .hover_border(p.control_hover())
        .hover_fill(p.surface_raised_hover())
        .press_fill(p.surface_pressed())
        .on_press(handler::<S>(action))
        .child(
            text(value.to_owned())
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
        .child(icons::icon("chevron-down", 14.0, p.fg_muted()))
}

pub fn select_display(
    p: &Palette,
    key: &str,
    label: &str,
    value: &str,
    width: f32,
    scale: f32,
) -> El {
    row()
        .key(format!("settings-select-{key}"))
        .w(width)
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role("combobox")
        .label(label.to_owned())
        .description(value.to_owned())
        .fill(p.surface_raised())
        .border(1.0, p.line())
        .child(
            text(value.to_owned())
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
        .child(icons::icon("chevron-down", 14.0, p.fg_muted()))
}

pub fn segmented<S: SettingsHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    options: &[(&str, &str, bool, SettingsAction)],
    scale: f32,
) -> El {
    let mut control = row()
        .key(format!("settings-segment-{key}"))
        .role("radiogroup")
        .label(label.to_owned())
        .w(240.0)
        .gap(0.0)
        .padding(2.0)
        .radius(metrics::radius::MD)
        .fill(p.surface_selected());
    for (id, option_label, selected, action) in options {
        let selected = *selected;
        control = control.child(
            el()
                .key(format!("settings-segment-{key}-{id}"))
                .role("radio")
                .label(*option_label)
                .checked(selected)
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .h(28.0)
                .grow(1.0)
                .px(metrics::space::S2)
                .radius(6.0)
                .center()
                .fill(if selected {
                    p.control_thumb()
                } else {
                    Color::TRANSPARENT
                })
                .border(if selected { 1.0 } else { 0.0 }, p.control_off())
                .hover_fill(if selected {
                    p.control_thumb()
                } else {
                    p.surface_hover()
                })
                .press_fill(p.surface_pressed())
                .on_press(handler::<S>((*action).clone()))
                .child(
                    text((*option_label).to_owned())
                        .font(typography::style("text-label", scale))
                        .color(if selected {
                            p.fg()
                        } else {
                            p.fg_muted()
                        }),
                ),
        );
    }
    control
}

#[allow(clippy::too_many_arguments)]
pub fn action_button<S: SettingsHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    icon_name: &str,
    variant: ButtonVariant,
    enabled: bool,
    action: SettingsAction,
    scale: f32,
) -> El {
    let fg = if !enabled {
        p.fg_disabled()
    } else {
        match variant {
            ButtonVariant::Primary => p.fg_on_primary(),
            ButtonVariant::Danger => p.danger(),
            _ => p.fg(),
        }
    };
    let fill = if !enabled {
        p.control_locked_fill()
    } else if variant == ButtonVariant::Primary {
        p.primary()
    } else {
        Color::TRANSPARENT
    };
    let border = if !enabled {
        p.control_locked()
    } else if variant == ButtonVariant::Danger {
        p.danger()
    } else {
        p.line_strong()
    };
    let mut button = row()
        .key(key)
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::BUTTON)
        .label(label.to_owned())
        .description(label.to_owned())
        .fill(fill)
        .border(1.0, border)
        .disabled(!enabled);
    if enabled {
        button = button
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid());
        button = match variant {
            ButtonVariant::Primary => button
                .hover_fill(p.primary_hover())
                .press_fill(p.primary_active()),
            _ => button
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed()),
        };
        button = button.on_press(handler::<S>(action));
    }
    button
        .child(icons::icon(icon_name, 16.0, fg))
        .child(
            text(label.to_owned())
                .font(typography::style("text-label", scale))
                .color(fg),
        )
}

pub fn info_row(p: &Palette, key: &str, title: &str, value: &str, scale: f32) -> El {
    row()
        .key(format!("settings-info-{key}"))
        .w_full()
        .min_h(48.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S4)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_owned())
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(
                    text(value.to_owned())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                ),
        )
}

pub fn status_bar<S: SettingsHost + 'static>(
    p: &Palette,
    status: &WriteStatus,
    scale: f32,
) -> El {
    let (fill, fg, icon_name, line) = match status.kind {
        StatusKind::Saved => (p.surface(), p.fg(), "check", p.line()),
        StatusKind::Error => (p.danger_soft(), p.danger_on_soft(), "alert", p.danger()),
        StatusKind::Saving => (p.surface(), p.fg_muted(), "clock", p.line()),
        StatusKind::Info | StatusKind::Idle => (p.surface(), p.fg_muted(), "info", p.line()),
    };
    let mut bar = row()
        .key("settings-status")
        .w_full()
        .min_h(40.0)
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .fill(fill)
        .border_sides([1.0, 0.0, 0.0, 0.0], line)
        .role(a11y::STATUS)
        .label(status.message.clone())
        .child(icons::icon(icon_name, 16.0, fg))
        .child(
            text(status.message.clone())
                .font(typography::style("text-caption", scale))
                .color(fg)
                .wrap()
                .grow(1.0),
        );
    if !matches!(status.kind, StatusKind::Saving | StatusKind::Idle) {
        bar = bar.child(primitives::icon_button::<S>(
            p,
            "x",
            strings::DISMISS_STATUS,
            false,
            ButtonSize::Sm,
            handler::<S>(SettingsAction::DismissStatus),
        ));
    }
    bar
}

pub fn handler<S: SettingsHost + 'static>(
    action: SettingsAction,
) -> impl Fn(&mut S) + 'static {
    move |host: &mut S| {
        let outcome = host.settings_mut().apply(action.clone());
        host.settings_applied(outcome);
    }
}
