//! Token-driven Rune view for the Theme Editor screen.

use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, states, typography, Palette};
use rune::{col, el, row, spacer, text, Color, El, TextEdit, Tx};

use crate::theme_editor::{
    effective_text_scale, export_file_name, oklch_color, ratio_text, token_below, token_color,
    token_explanation, token_groups, token_ratio, ImportDecision, ImportSource, PreviewMode,
    ThemeEditorAction, ThemeEditorContext, ThemeEditorHost, ThemeEditorOutcome,
    ThemeEditorState, ThemeStatus, ThemeStatusKind, ThemeVersion, QUICK_HUES,
};

pub fn view<S: ThemeEditorHost + 'static>(host: &S, ctx: ThemeEditorContext<'_>) -> El {
    let p = ctx.palette;
    let scale = effective_text_scale(ctx.text_scale);
    let state = host.theme_editor();
    let mut root = col()
        .key("theme-editor-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground())
        .role(a11y::GROUP)
        .label("Theme editor")
        .child(header(p, state, scale))
        .child(primitives::separator(p));

    if ctx.loading {
        root = root.child(
            primitives::card(p)
                .key("theme-editor-loading")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(states::loading_state(p, "Loading themes", scale)),
        );
        return root;
    }

    if state.entries.is_empty() {
        let action = primitives::button(
            p,
            "New theme",
            ButtonVariant::Primary,
            ButtonSize::Sm,
            dispatch::<S>(ThemeEditorAction::NewTheme),
        );
        root = root.child(
            primitives::card(p)
                .key("theme-editor-empty")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(states::empty_state(
                    p,
                    "droplet",
                    "No themes yet",
                    "Add a theme or import one to start.",
                    Some(action),
                    scale,
                )),
        );
        if state.status.is_visible() {
            root = root.child(status_bar::<S>(p, &state.status, scale));
        }
        return root;
    }

    root = root.child(
        row()
            .key("theme-editor-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(left_pane::<S>(state, &ctx, scale))
            .child(preview_pane::<S>(p, state, &ctx, scale)),
    );
    if state.status.is_visible() {
        root = root.child(status_bar::<S>(p, &state.status, scale));
    }
    if let Some(menu) = context_menu::<S>(p, state, scale) {
        root = root.child(menu);
    }
    root
}

/// Render the right-docked guided theme editor panel that matches the QML panel.
pub fn panel_view<S: ThemeEditorHost + 'static>(
    host: &S,
    ctx: ThemeEditorContext<'_>,
) -> El {
    let p = ctx.palette;
    let scale = effective_text_scale(ctx.text_scale);
    let state = host.theme_editor();
    let mut root = col()
        .key("theme-editor-screen")
        .w(360.0)
        .min_w(360.0)
        .max_w(360.0)
        .h_full()
        .min_h(0.0)
        .fill(p.surface())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .role(a11y::GROUP)
        .label("Theme editor");
    if ctx.loading {
        return root.child(states::loading_state(p, "Loading themes", scale));
    }
    let Some(entry) = state.selected() else {
        return root.child(
            primitives::card(p)
                .w_full()
                .padding(metrics::space::S3)
                .child(
                    text("Select a theme to edit.".to_string())
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted()),
                ),
        );
    };
    let editable = entry.kind.editable() && !state.entry_unavailable(entry);
    let title = if state.single_colors_open {
        "Single colors".to_string()
    } else if entry.kind.editable() {
        format!("Edit {}", entry.name)
    } else {
        entry.name.clone()
    };
    let header = row()
        .key("theme-editor-panel-header")
        .w_full()
        .h(48.0)
        .pl(18.0)
        .pr(10.0)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            text(title)
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
        .child(
            primitives::icon_button::<S>(
                p,
                "x",
                "Close",
                false,
                ButtonSize::Sm,
                dispatch::<S>(ThemeEditorAction::CancelEdit),
            )
            .key("theme-panel-close"),
        );
    root = root.child(header);
    if !editable {
        let mut read_only = col()
            .key("theme-editor-panel")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(18.0)
            .pt(8.0)
            .gap(metrics::space::S3)
            .child(
                text("Built-in and stock themes are read-only. Duplicate this theme to change its colors.".to_string())
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted())
                    .wrap(),
            )
            .child(action_button::<S>(
                p,
                "theme-duplicate",
                "Duplicate",
                "copy",
                ButtonVariant::Secondary,
                true,
                ThemeEditorAction::DuplicateSelected,
                scale,
            ));
        if state.entry_unavailable(entry) {
            read_only = read_only.child(
                text("The desktop theme is not available. Apply a desktop color scheme, then try again.".to_string())
                    .font(typography::style("text-body", scale))
                    .color(p.warning())
                    .wrap(),
            );
        }
        root = root.child(read_only);
        if state.status.is_visible() {
            root = root.child(status_bar::<S>(p, &state.status, scale));
        }
        return root;
    }

    let version = state.version;
    let seed = state.current_seed();
    let current_eval = state.current_eval();
    let mut body = col()
        .key("theme-editor-panel")
        .w_full()
        .px(18.0)
        .pt(4.0)
        .pb(16.0)
        .gap(metrics::space::S4);
    if state.single_colors_open {
        let back = row()
            .key("theme-single-colors-back")
            .h(28.0)
            .gap(metrics::space::S1)
            .center_y()
            .role(a11y::BUTTON)
            .label("Back")
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .on_press(|host: &mut S| host.theme_editor_mut().single_colors_open = false)
            .child(icons::icon("chevron-left", 14.0, p.fg_muted()))
            .child(
                text("Back".to_string())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            );
        body = body.child(back);
        let mut tokens = col().key("theme-token-list").w_full().gap(metrics::space::S1);
        for (group, rows) in token_groups(current_eval) {
            let title = if group == "below" {
                format!("Below AAA ({}) · {}", rows.len(), version.label())
            } else {
                crate::theme_editor::token_group_label(group).to_owned()
            };
            tokens = tokens.child(
                text(title)
                    .font(typography::style("text-label-sm", scale))
                    .color(if group == "below" { p.warning() } else { p.fg_subtle() }),
            );
            for (token, name) in rows {
                tokens = tokens.child(token_row::<S>(
                    p,
                    token,
                    name,
                    current_eval,
                    seed.tokens.contains_key(token),
                    scale,
                ));
            }
        }
        body = body.child(tokens);
    } else {
        // Name
        body = body.child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("Name".to_string())
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(input_field::<S>(
                    p,
                    state.name_field(),
                    "theme-name-input",
                    "Name",
                    "Untitled theme",
                    scale,
                    false,
                    |host: &mut S| host.theme_editor_mut().name_field_mut(),
                )),
        );
        // Version
        body = body.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    text("Version".to_string())
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(segmented::<S>(
                    p,
                    "version",
                    "Version",
                    &[
                        (
                            "dark",
                            "Dark",
                            version == ThemeVersion::Dark,
                            ThemeEditorAction::SetVersion(ThemeVersion::Dark),
                        ),
                        (
                            "light",
                            "Light",
                            version == ThemeVersion::Light,
                            ThemeEditorAction::SetVersion(ThemeVersion::Light),
                        ),
                    ],
                    scale,
                )),
        );
        // Accent
        body = body
            .child(
                row()
                    .key("theme-accent-heading")
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Accent".to_string())
                                    .font(typography::style("text-label", scale))
                                    .color(p.fg()),
                            )
                            .child(
                                text("Unread marks, focus, links and today in the calendar.".to_string())
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_muted())
                                    .min_w(0.0)
                                    .wrap(),
                            ),
                    )
                    .child(
                        text(format!("{:.0}°", seed.accent_h))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg()),
                    ),
            )
            .child(
                row()
                    .key("theme-quick-hues")
                    .w_full()
                    .gap(4.0)
                    .child(quick_hues::<S>(p, seed.accent_h, version)),
            )
            .child(panel_track::<S>(
                p,
                "hue",
                "Hue",
                format!("{:.0}°", seed.accent_h),
                (seed.accent_h / 360.0).clamp(0.0, 1.0),
                ThemeEditorAction::StepAccentHue(15.0),
                scale,
            ))
            .child(panel_track::<S>(
                p,
                "strength",
                "Strength",
                format!("{:.0}%", seed.accent_c / 0.2 * 100.0),
                (seed.accent_c / 0.2).clamp(0.0, 1.0),
                ThemeEditorAction::StepAccentChroma(0.01),
                scale,
            ))
            .child(input_field::<S>(
                p,
                state.accent_field(),
                "theme-accent-input",
                "Accent color",
                "Hex or oklch()",
                scale,
                state.validation_error.is_some(),
                |host: &mut S| host.theme_editor_mut().accent_field_mut(),
            ));
        if let Some(error) = &state.validation_error {
            body = body.child(
                text(error.clone())
                    .font(typography::style("text-caption", scale))
                    .color(p.danger())
                    .wrap(),
            );
        }
        let accent_hex = current_eval
            .color("accent")
            .unwrap_or("")
            .to_string();
        body = body
            .child(
                row()
                    .key("theme-accent-in-use")
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        el()
                            .size(8.0, 8.0)
                            .radius(2.0)
                            .fill(p.accent_solid()),
                    )
                    .child(
                        text(if version == ThemeVersion::Light {
                            "In use in Light".to_string()
                        } else {
                            "In use in Dark".to_string()
                        })
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                    )
                    .child(
                        text(accent_hex)
                            .font(typography::style("mono-key", scale))
                            .color(p.fg())
                            .truncate()
                            .grow(1.0),
                    ),
            )
            .child(
                row()
                    .key("theme-accent-samples")
                    .w_full()
                    .gap(metrics::space::S3)
                    .center_y()
                    .child(
                        text("Link".to_string())
                            .font(typography::style("text-caption", scale))
                            .color(p.accent()),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .child(
                                el()
                                    .size(6.0, 6.0)
                                    .radius(3.0)
                                    .fill(p.accent_solid()),
                            )
                            .child(
                                text("3 unread".to_string())
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_muted()),
                            ),
                    )
                    .child(
                        row()
                            .h(24.0)
                            .px(8.0)
                            .radius(metrics::radius::SM)
                            .center()
                            .border(1.5, p.accent_solid())
                            .child(
                                text("Focus".to_string())
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg()),
                            ),
                    ),
            );
        // Surfaces
        body = body
            .child(
                row()
                    .key("theme-surfaces")
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Surfaces".to_string())
                                    .font(typography::style("text-label", scale))
                                    .color(p.fg()),
                            )
                            .child(
                                text("The tint of backgrounds, lines and text.".to_string())
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_muted())
                                    .min_w(0.0)
                                    .wrap(),
                            ),
                    )
                    .child(
                        text("Same hue".to_string())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted()),
                    )
                    .child(
                        el()
                            .key("theme-same-hue")
                            .role("switch")
                            .label("Same hue as the accent")
                            .checked(seed.same_hue)
                            .focusable(true)
                            .focus_ring(2.0, 2.0, p.accent_solid())
                            .on_press(dispatch::<S>(ThemeEditorAction::ToggleSameHue))
                            .child(switch_visual(p, seed.same_hue)),
                    ),
            )
            .child(panel_track::<S>(
                p,
                "tint",
                "Tint",
                format!("{:.0}%", seed.tint / 0.04 * 100.0),
                (seed.tint / 0.04).clamp(0.0, 1.0),
                ThemeEditorAction::StepTint(0.002),
                scale,
            ));
        if !seed.same_hue {
            body = body.child(panel_track::<S>(
                p,
                "tint-hue",
                "Tint hue",
                format!("{:.0}°", seed.tint_hue),
                (seed.tint_hue / 360.0).clamp(0.0, 1.0),
                ThemeEditorAction::StepTintHue(15.0),
                scale,
            ));
        }
        // Single colors row
        let custom_count = seed.tokens.len();
        body = body.child(
            row()
                .key("theme-single-colors")
                .w_full()
                .h(36.0)
                .px(metrics::space::S1)
                .gap(metrics::space::S2)
                .radius(metrics::radius::MD)
                .center_y()
                .role(a11y::BUTTON)
                .label("Single colors")
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .hover_fill(p.surface_hover())
                .on_press(|host: &mut S| host.theme_editor_mut().single_colors_open = true)
                .child(icons::icon("sliders", 14.0, p.fg_muted()))
                .child(
                    text("Single colors".to_string())
                        .font(typography::style("text-control", scale))
                        .color(p.fg())
                        .truncate()
                        .min_w(0.0)
                        .grow(1.0),
                )
                .child(
                    text(if custom_count == 0 {
                        "No changes".to_string()
                    } else if custom_count == 1 {
                        "1 changed".to_string()
                    } else {
                        format!("{custom_count} changed")
                    })
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .truncate(),
                )
                .child(icons::icon("chevron-right", 14.0, p.fg_subtle())),
        );
    }
    root = root.child(lists::scroll_page(p, "theme-panel-scroll", 4.0, body));
    // Footer with contrast result and actions.
    let failing = state.draft_failing_versions();
    let result_text = state.draft_result_text();
    let mut footer = col()
        .key("theme-editor-footer")
        .w_full()
        .px(18.0)
        .py(metrics::space::S3)
        .gap(metrics::space::S2)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line());
    if state.single_colors_open {
        footer = footer.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    icons::icon(
                        if failing.is_empty() { "check" } else { "alert" },
                        15.0,
                        if failing.is_empty() { p.success() } else { p.warning() },
                    ),
                )
                .child(
                    text(result_text.clone())
                        .font(typography::style("text-caption", scale))
                        .color(if failing.is_empty() { p.fg_muted() } else { p.fg() })
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    footer = footer.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        row()
                            .gap(metrics::space::S2)
                            .center_y()
                            .child(icons::icon(
                                if failing.is_empty() { "check" } else { "alert" },
                                14.0,
                                if failing.is_empty() { p.success() } else { p.warning() },
                            ))
                            .child(
                                text(if failing.is_empty() {
                                    "Meets AAA".to_string()
                                } else {
                                    result_text.clone()
                                })
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .truncate(),
                            ),
                    ),
            )
            .child(
                primitives::button::<S>(
                    p,
                    "Cancel",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    dispatch::<S>(ThemeEditorAction::CancelEdit),
                )
                .key("theme-cancel"),
            )
            .child(
                primitives::button::<S>(
                    p,
                    "Save",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    dispatch::<S>(ThemeEditorAction::Save { use_theme: false }),
                )
                .key("theme-save"),
            ),
    );
    root = root.child(footer);
    if state.status.is_visible() {
        root = root.child(status_bar::<S>(p, &state.status, scale));
    }
    root
}

fn panel_track<S: ThemeEditorHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    value_text: String,
    fraction: f32,
    step: ThemeEditorAction,
    scale: f32,
) -> El {
    const TRACK: f32 = 324.0;
    let usable = TRACK - 12.0;
    let fraction = fraction.clamp(0.0, 1.0);
    let filled = (usable * fraction - 6.0).max(0.0);
    let rest = (usable * (1.0 - fraction) - 6.0).max(0.0);
    col()
        .key(format!("theme-step-{key}"))
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(label.to_owned())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .grow(1.0),
                )
                .child(
                    text(value_text.clone())
                        .font(typography::style("mono-key", scale))
                        .color(p.fg()),
                ),
        )
        .child(
            row()
                .w_full()
                .h(22.0)
                .gap(0.0)
                .center_y()
                .role("slider")
                .label(label.to_owned())
                .description(value_text)
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .on_press(dispatch::<S>(step))
                .child(
                    el()
                        .w(filled)
                        .h(4.0)
                        .radius(2.0)
                        .fill(p.accent_solid()),
                )
                .child(
                    el()
                        .size(12.0, 12.0)
                        .radius(6.0)
                        .fill(p.accent_solid())
                        .border(2.0, p.surface()),
                )
                .child(
                    el()
                        .w(rest)
                        .h(4.0)
                        .radius(2.0)
                        .fill(p.surface_pressed()),
                ),
        )
}

fn header(p: &Palette, state: &ThemeEditorState, scale: f32) -> El {
    row()
        .key("theme-editor-header")
        .w_full()
        .h(56.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S3)
        .center_y()
        .fill(p.nav_ground())
        .child(
            text("Theme editor")
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .role(a11y::HEADING),
        )
        .child(spacer())
        .child(primitives::badge(
            p,
            format!("Active: {}", state.active_name()),
            BadgeTone::Outline,
            scale,
        ))
        .child(primitives::badge(
            p,
            if state.has_light_override() {
                format!("Light: {}", state.active_light_name())
            } else {
                "Light: same".to_owned()
            },
            BadgeTone::Neutral,
            scale,
        ))
        .child(primitives::badge(
            p,
            if state.dirty { "Unsaved draft" } else { "Saved" },
            if state.dirty {
                BadgeTone::Warning
            } else {
                BadgeTone::Neutral
            },
            scale,
        ))
}

fn dispatch<S: ThemeEditorHost + 'static>(action: ThemeEditorAction) -> impl Fn(&mut S) + 'static {
    move |host: &mut S| {
        let outcome = host.theme_editor_mut().apply(action.clone());
        host.theme_editor_applied(outcome);
    }
}

fn dispatch_tx<S: ThemeEditorHost + 'static>(
    action: ThemeEditorAction,
) -> impl Fn(&mut S, &mut Tx) + 'static {
    move |host: &mut S, tx: &mut Tx| {
        let outcome = host.theme_editor_mut().apply(action.clone());
        if matches!(&outcome, ThemeEditorOutcome::Copied(_))
            && let Some(text) = host.theme_editor().copied_text.clone()
        {
            tx.copy(text);
        }
        host.theme_editor_applied(outcome);
    }
}

#[allow(clippy::too_many_arguments)]
fn action_button<S: ThemeEditorHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    icon_name: &str,
    variant: ButtonVariant,
    enabled: bool,
    action: ThemeEditorAction,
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
    } else if variant == ButtonVariant::Primary {
        p.primary()
    } else {
        p.line_strong()
    };
    let mut button = row()
        .key(key.to_owned())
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
        button = button.on_press(dispatch::<S>(action));
    }
    button
        .child(icons::icon(icon_name, 16.0, fg))
        .child(
            text(label.to_owned())
                .font(typography::style("text-label", scale))
                .color(fg),
        )
}

fn status_bar<S: ThemeEditorHost + 'static>(
    p: &Palette,
    status: &ThemeStatus,
    scale: f32,
) -> El {
    let (fill, fg, icon_name, line) = match status.kind {
        ThemeStatusKind::Saved => (p.surface(), p.fg(), "check", p.line()),
        ThemeStatusKind::Error => (p.danger_soft(), p.danger_on_soft(), "alert", p.danger()),
        ThemeStatusKind::Saving => (p.surface(), p.fg_muted(), "clock", p.line()),
        ThemeStatusKind::Info | ThemeStatusKind::Idle => {
            (p.surface(), p.fg_muted(), "info", p.line())
        }
    };
    let mut bar = row()
        .key("theme-editor-status")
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
    if !matches!(status.kind, ThemeStatusKind::Saving | ThemeStatusKind::Idle) {
        bar = bar.child(primitives::icon_button::<S>(
            p,
            "x",
            "Dismiss status",
            false,
            ButtonSize::Sm,
            dispatch::<S>(ThemeEditorAction::DismissStatus),
        ));
    }
    bar
}

fn left_pane<S: ThemeEditorHost + 'static>(
    state: &ThemeEditorState,
    ctx: &ThemeEditorContext<'_>,
    scale: f32,
) -> El {
    let p = ctx.palette;
    let mut content = col()
        .key("theme-editor-left-content")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S4)
        .child(cards_section::<S>(p, state, ctx.system_dark, scale))
        .child(editor_section::<S>(p, state, scale))
        .child(import_section::<S>(p, state, scale));
    if let Some(undo) = undo_section::<S>(p, state, scale) {
        content = content.child(undo);
    }
    let scroll = lists::scroll_page(p, "theme-editor-left-scroll", 4.0, content);
    let mut pane = col()
        .key("theme-editor-left")
        .w(metrics::size::LIST_WIDTH)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(if p.is_islands() {
            p.island()
        } else {
            p.page_ground()
        });
    if p.is_islands() {
        pane = pane.radius(metrics::radius::LG).clip_rounded(metrics::radius::LG);
    }
    pane.child(scroll)
}

fn cards_section<S: ThemeEditorHost + 'static>(
    p: &Palette,
    state: &ThemeEditorState,
    system_dark: bool,
    scale: f32,
) -> El {
    let version = state.preview_version(system_dark);
    let mut section = col()
        .key("theme-editor-cards")
        .w_full()
        .gap(metrics::space::S2)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(metrics::space::S2)
                .child(
                    text("Themes")
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle()),
                )
                .child(spacer())
                .child(primitives::button(
                    p,
                    "New theme",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    dispatch::<S>(ThemeEditorAction::NewTheme),
                ))
                .child(primitives::badge(
                    p,
                    format!("{} themes", state.entries.len()),
                    BadgeTone::Neutral,
                    scale,
                )),
        );
    let mut grid = col().w_full().gap(metrics::space::S2);
    for chunk in state.entries.chunks(2) {
        let mut grid_row = row().w_full().gap(metrics::space::S2);
        for entry in chunk {
            grid_row = grid_row.child(theme_card::<S>(p, state, entry, version, scale));
        }
        if chunk.len() < 2 {
            grid_row = grid_row.child(spacer());
        }
        grid = grid.child(grid_row);
    }
    section = section.child(grid);
    section = section.child(
        row()
            .key("theme-light-mode")
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text("Theme for light mode")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .grow(1.0),
            )
            .child(primitives::badge(
                p,
                state.active_light_name(),
                if state.has_light_override() {
                    BadgeTone::Accent
                } else {
                    BadgeTone::Neutral
                },
                scale,
            ))
            .child(if state.has_light_override() {
                action_button::<S>(
                    p,
                    "theme-light-clear",
                    "Use active",
                    "check",
                    ButtonVariant::Ghost,
                    true,
                    ThemeEditorAction::SetLightTheme(String::new()),
                    scale,
                )
            } else {
                row()
            }),
    );
    if state.desktop_unavailable() {
        section = section.child(
            text("The desktop theme is not available. Mailbox could not read the desktop color scheme.")
                .font(typography::style("text-caption", scale))
                .color(p.warning())
                .wrap(),
        );
    }
    section
}

fn theme_card<S: ThemeEditorHost + 'static>(
    p: &Palette,
    state: &ThemeEditorState,
    entry: &crate::theme_editor::ThemeEntry,
    version: ThemeVersion,
    scale: f32,
) -> El {
    let selected = state.selected_id == entry.id;
    let active = state.active_id == entry.id;
    let active_light = state.active_id_light == entry.id;
    let unavailable = state.entry_unavailable(entry);
    let eval = entry.eval(version);
    let mut swatches = row().gap(metrics::space::S1);
    for token in ["canvas", "surface", "fg", "accent", "accent-solid"] {
        let color = eval_color(eval, token, p.fg_subtle());
        swatches = swatches.child(
            el().size(12.0, 12.0)
                .radius(metrics::radius::XS)
                .fill(color)
                .border(1.0, p.line()),
        );
    }
    let mut top = row().w_full().gap(metrics::space::S1).center_y().child(swatches);
    if !unavailable {
        top = top.child(spacer()).child(primitives::icon_button::<S>(
            p,
            "more",
            format!("Actions for {}", entry.name),
            state.menu_for.as_deref() == Some(entry.id.as_str()),
            ButtonSize::Sm,
            dispatch::<S>(ThemeEditorAction::OpenThemeMenu(entry.id.clone())),
        ));
    }
    let mut card = col()
        .key(format!("theme-card-{}", entry.id))
        .grow(1.0)
        .min_w(0.0)
        .min_h(96.0)
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .fill(if selected {
            p.surface_selected()
        } else {
            p.surface()
        })
        .border(
            1.0,
            if selected {
                p.accent_solid()
            } else if active || active_light {
                p.line_strong()
            } else {
                p.line()
            },
        )
        .role(a11y::BUTTON)
        .label(format!("{}, {}", entry.name, entry.kind.label()))
        .description(if unavailable {
            "Desktop theme is not available.".to_owned()
        } else {
            let suffix = if active { ", in use" } else { ", select to use" };
            format!("{}{}", entry.origin, suffix)
        })
        .checked(selected)
        .focusable(!unavailable)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .disabled(unavailable)
        .opacity(if unavailable { 0.55 } else { 1.0 })
        .child(top)
        .child(
            text(entry.name.clone())
                .font(typography::style("text-label", scale))
                .color(p.fg())
                .truncate(),
        )
        .child(
            text(if unavailable {
                "Desktop theme is not available.".to_owned()
            } else {
                entry.origin.clone()
            })
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle())
            .truncate(),
        );
    if !unavailable {
        card = card
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed())
            .on_press(dispatch::<S>(ThemeEditorAction::ActivateTheme(entry.id.clone())));
    }
    let mut badges = row().w_full().gap(metrics::space::S1).center_y();
    let mut has_badges = false;
    if active {
        badges = badges.child(primitives::badge(
            p,
            "In use",
            BadgeTone::Accent,
            scale,
        ));
        has_badges = true;
    }
    if active_light {
        badges = badges.child(primitives::badge(
            p,
            "Light mode",
            BadgeTone::Accent,
            scale,
        ));
        has_badges = true;
    }
    if unavailable {
        badges = badges.child(primitives::badge(
            p,
            "Unavailable",
            BadgeTone::Warning,
            scale,
        ));
        has_badges = true;
    }
    if !entry.passes_aaa() {
        badges = badges.child(primitives::badge(
            p,
            "Below AAA",
            BadgeTone::Warning,
            scale,
        ));
        has_badges = true;
    }
    if has_badges {
        card = card.child(badges);
    }
    card
}

fn eval_color(
    eval: &crate::theme_editor::ThemeEvaluation,
    token: &str,
    fallback: Color,
) -> Color {
    eval.color(token)
        .and_then(token_color)
        .unwrap_or(fallback)
}

fn editor_section<S: ThemeEditorHost + 'static>(
    p: &Palette,
    state: &ThemeEditorState,
    scale: f32,
) -> El {
    let Some(entry) = state.selected() else {
        return primitives::card(p)
            .key("theme-editor-none")
            .w_full()
            .padding(metrics::space::S3)
            .child(
                text("Select a theme to preview its colors.")
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted()),
            );
    };
    let editable = entry.kind.editable() && !state.entry_unavailable(entry);
    let unavailable = state.entry_unavailable(entry);
    let is_active = state.active_id == entry.id;
    let is_light = state.active_id_light == entry.id;
    let version = state.version;
    let current_seed = state.current_seed();
    let current_eval = state.current_eval();
    let mut body = col()
        .key("theme-editor-editor")
        .w_full()
        .gap(metrics::space::S3)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(metrics::space::S2)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(format!("Edit {}", entry.name))
                                .font(typography::style("text-heading", scale))
                                .color(p.fg())
                                .truncate(),
                        )
                        .child(
                            text(entry.kind.label())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle()),
                        ),
                )
                .child(if unavailable {
                    primitives::badge(p, "Unavailable", BadgeTone::Warning, scale)
                } else if !editable {
                    primitives::badge(p, "Read only", BadgeTone::Outline, scale)
                } else if state.dirty {
                    primitives::badge(p, "Unsaved", BadgeTone::Warning, scale)
                } else {
                    primitives::badge(p, "Saved", BadgeTone::Success, scale)
                }),
        )
        .child(segmented::<S>(
            p,
            "version",
            "Editing version",
            &[
                (
                    "dark",
                    "Dark",
                    version == ThemeVersion::Dark,
                    ThemeEditorAction::SetVersion(ThemeVersion::Dark),
                ),
                (
                    "light",
                    "Light",
                    version == ThemeVersion::Light,
                    ThemeEditorAction::SetVersion(ThemeVersion::Light),
                ),
            ],
            scale,
        ))
        .child(segmented::<S>(
            p,
            "preview-mode",
            "Preview mode",
            &[
                (
                    "system",
                    "System",
                    state.preview_mode == PreviewMode::System,
                    ThemeEditorAction::SetPreviewMode(PreviewMode::System),
                ),
                (
                    "dark",
                    "Dark",
                    state.preview_mode == PreviewMode::Dark,
                    ThemeEditorAction::SetPreviewMode(PreviewMode::Dark),
                ),
                (
                    "light",
                    "Light",
                    state.preview_mode == PreviewMode::Light,
                    ThemeEditorAction::SetPreviewMode(PreviewMode::Light),
                ),
            ],
            scale,
        ))
        .child(
            row()
                .key("theme-activation")
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(action_button::<S>(
                    p,
                    "theme-activate",
                    if is_active { "In use" } else { "Use theme" },
                    "check",
                    if is_active {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Primary
                    },
                    !is_active && !unavailable,
                    ThemeEditorAction::ActivateTheme(entry.id.clone()),
                    scale,
                ))
                .child(action_button::<S>(
                    p,
                    "theme-light",
                    if is_light {
                        "Stop light theme"
                    } else {
                        "Use for light mode"
                    },
                    "star",
                    ButtonVariant::Secondary,
                    !unavailable,
                    ThemeEditorAction::SetLightTheme(if is_light {
                        String::new()
                    } else {
                        entry.id.clone()
                    }),
                    scale,
                )),
        );
    if unavailable {
        body = body.child(
            text("The desktop theme is not available. Apply a desktop color scheme, then try again.")
                .font(typography::style("text-body", scale))
                .color(p.warning())
                .wrap(),
        );
    }

    if editable {
        body = body
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(input_field::<S>(
                        p,
                        state.name_field(),
                        "theme-name-input",
                        "Theme name",
                        "Untitled theme",
                        scale,
                        false,
                        |host: &mut S| host.theme_editor_mut().name_field_mut(),
                    ))
                    .child(action_button::<S>(
                        p,
                        "theme-apply-name",
                        "Apply name",
                        "check",
                        ButtonVariant::Secondary,
                        true,
                        ThemeEditorAction::ApplyName,
                        scale,
                    )),
            )
            .child(
                text("Accent")
                    .font(typography::style("text-label", scale))
                    .color(p.fg()),
            )
            .child(
                row()
                    .key("theme-quick-hues")
                    .w_full()
                    .gap(metrics::space::S1)
                    .child(quick_hues::<S>(p, current_seed.accent_h, version)),
            )
            .child(step_row::<S>(
                p,
                "hue",
                "Hue",
                format!("{:.0} degrees", current_seed.accent_h),
                ThemeEditorAction::StepAccentHue(-15.0),
                ThemeEditorAction::StepAccentHue(15.0),
                scale,
            ))
            .child(step_row::<S>(
                p,
                "strength",
                "Strength",
                format!("{:.0}%", current_seed.accent_c / 0.2 * 100.0),
                ThemeEditorAction::StepAccentChroma(-0.01),
                ThemeEditorAction::StepAccentChroma(0.01),
                scale,
            ))
            .child(step_row::<S>(
                p,
                "lightness",
                "Lightness",
                format!("{:.2}", current_seed.accent_l),
                ThemeEditorAction::StepAccentLightness(-0.02),
                ThemeEditorAction::StepAccentLightness(0.02),
                scale,
            ))
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(input_field::<S>(
                        p,
                        state.accent_field(),
                        "theme-accent-input",
                        "Accent color",
                        "Hex or oklch()",
                        scale,
                        state.validation_error.is_some(),
                        |host: &mut S| host.theme_editor_mut().accent_field_mut(),
                    ))
                    .child(action_button::<S>(
                        p,
                        "theme-apply-accent",
                        "Apply color",
                        "check",
                        ButtonVariant::Secondary,
                        true,
                        ThemeEditorAction::ApplyAccent,
                        scale,
                    )),
            );
        if let Some(error) = &state.validation_error {
            body = body.child(
                text(error.clone())
                    .font(typography::style("text-caption", scale))
                    .color(p.danger())
                    .wrap()
                    .role(a11y::STATUS)
                    .label(error.clone()),
            );
        }
        body = body
            .child(
                row()
                    .key("theme-same-hue")
                    .w_full()
                    .min_h(34.0)
                    .px(metrics::space::S1)
                    .gap(metrics::space::S2)
                    .radius(metrics::radius::MD)
                    .center_y()
                    .role("switch")
                    .label("Same hue as the accent")
                    .description("Tint the surfaces with the accent hue")
                    .checked(current_seed.same_hue)
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .on_press(dispatch::<S>(ThemeEditorAction::ToggleSameHue))
                    .child(
                        text("Same hue as the accent")
                            .font(typography::style("text-label", scale))
                            .color(p.fg())
                            .grow(1.0)
                            .a11y_hidden(),
                    )
                    .child(switch_visual(p, current_seed.same_hue).a11y_hidden()),
            )
            .child(step_row::<S>(
                p,
                "tint",
                "Surface tint",
                format!("{:.0}%", current_seed.tint / 0.04 * 100.0),
                ThemeEditorAction::StepTint(-0.002),
                ThemeEditorAction::StepTint(0.002),
                scale,
            ));
        if !current_seed.same_hue {
            body = body.child(step_row::<S>(
                p,
                "tint-hue",
                "Tint hue",
                format!("{:.0} degrees", current_seed.tint_hue),
                ThemeEditorAction::StepTintHue(-15.0),
                ThemeEditorAction::StepTintHue(15.0),
                scale,
            ));
        }
        body = body
            .child(
                text("Single colors")
                    .font(typography::style("text-label", scale))
                    .color(p.fg()),
            );
        let mut tokens = col().key("theme-token-list").w_full().gap(metrics::space::S1);
        for (group, rows) in token_groups(current_eval) {
            let title = if group == "below" {
                format!("Below AAA ({}) · {}", rows.len(), version.label())
            } else {
                crate::theme_editor::token_group_label(group).to_owned()
            };
            tokens = tokens.child(
                text(title)
                    .key(format!("theme-token-group-{group}"))
                    .font(typography::style("text-label-sm", scale))
                    .color(if group == "below" {
                        p.warning()
                    } else {
                        p.fg_subtle()
                    }),
            );
            for (token, name) in rows {
                tokens = tokens.child(token_row::<S>(
                    p,
                    token,
                    name,
                    current_eval,
                    current_seed.tokens.contains_key(token),
                    scale,
                ));
            }
        }
        body = body.child(tokens);
        let failing = state.draft_failing_versions();
        let failing_tone = if failing.is_empty() {
            p.success()
        } else {
            p.warning()
        };
        let failing_icon = if failing.is_empty() { "check" } else { "alert" };
        body = body
            .child(primitives::separator(p))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(metrics::space::S2)
                    .child(icons::icon(failing_icon, 16.0, failing_tone))
                    .child(
                        text(state.draft_result_text())
                            .font(typography::style("text-caption", scale))
                            .color(if failing.is_empty() {
                                p.fg_muted()
                            } else {
                                p.fg()
                            })
                            .wrap()
                            .grow(1.0),
                    )
                    .child(action_button::<S>(
                        p,
                        "theme-fix",
                        "Fix colors",
                        "refresh",
                        ButtonVariant::Secondary,
                        !failing.is_empty(),
                        ThemeEditorAction::FixColors,
                        scale,
                    )),
            )
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(spacer())
                    .child(action_button::<S>(
                        p,
                        "theme-cancel",
                        "Cancel",
                        "undo",
                        ButtonVariant::Ghost,
                        state.dirty,
                        ThemeEditorAction::CancelEdit,
                        scale,
                    ))
                    .child(action_button::<S>(
                        p,
                        "theme-save",
                        "Save",
                        "check",
                        ButtonVariant::Secondary,
                        true,
                        ThemeEditorAction::Save { use_theme: false },
                        scale,
                    ))
                    .child(action_button::<S>(
                        p,
                        "theme-save-use",
                        "Save and use",
                        "check",
                        ButtonVariant::Primary,
                        true,
                        ThemeEditorAction::Save { use_theme: true },
                        scale,
                    )),
            );
    } else if !unavailable {
        body = body.child(
            text("Duplicate this theme to change its colors.")
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    }

    body = body
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(action_button::<S>(
                    p,
                    "theme-duplicate",
                    "Duplicate",
                    "copy",
                    ButtonVariant::Secondary,
                    !unavailable,
                    ThemeEditorAction::DuplicateSelected,
                    scale,
                ))
                .child(action_button::<S>(
                    p,
                    "theme-export",
                    "Export",
                    "download",
                    ButtonVariant::Secondary,
                    entry.kind.exportable() && !unavailable,
                    ThemeEditorAction::ExportSelected,
                    scale,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(action_button::<S>(
                    p,
                    "theme-more-actions",
                    "Actions",
                    "more",
                    ButtonVariant::Secondary,
                    true,
                    ThemeEditorAction::OpenThemeMenu(entry.id.clone()),
                    scale,
                ))
                .child(action_button::<S>(
                    p,
                    "theme-delete",
                    "Delete",
                    "trash",
                    ButtonVariant::Danger,
                    entry.kind.deletable(),
                    ThemeEditorAction::DeleteSelected,
                    scale,
                )),
        );

    primitives::card(p)
        .key("theme-editor-section")
        .w_full()
        .padding(metrics::space::S3)
        .child(body)
}

fn segmented<S: ThemeEditorHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    options: &[(&str, &str, bool, ThemeEditorAction)],
    scale: f32,
) -> El {
    let mut control = row()
        .key(format!("theme-segment-{key}"))
        .role("radiogroup")
        .label(label.to_owned())
        .w_full()
        .gap(metrics::space::S1)
        .padding(metrics::space::S1)
        .radius(metrics::radius::MD)
        .fill(p.surface())
        .border(1.0, p.line());
    for (id, option_label, selected, action) in options {
        let selected = *selected;
        control = control.child(
            el()
                .key(format!("theme-segment-{key}-{id}"))
                .role("radio")
                .label((*option_label).to_owned())
                .checked(selected)
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .h(28.0)
                .px(metrics::space::S3)
                .radius(metrics::radius::SM)
                .center()
                .fill(if selected {
                    p.accent_soft()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if selected {
                    p.accent_soft()
                } else {
                    p.surface_hover()
                })
                .press_fill(p.surface_pressed())
                .on_press(dispatch::<S>((*action).clone()))
                .child(
                    text((*option_label).to_owned())
                        .font(typography::style("text-label", scale))
                        .color(if selected {
                            p.accent_on_soft()
                        } else {
                            p.fg_muted()
                        }),
                ),
        );
    }
    control
}

fn quick_hues<S: ThemeEditorHost + 'static>(
    p: &Palette,
    selected_hue: f32,
    version: ThemeVersion,
) -> El {
    let (l, c) = match version {
        ThemeVersion::Dark => (0.78, 0.12),
        ThemeVersion::Light => (0.46, 0.13),
    };
    let mut row_el = row().gap(metrics::space::S1);
    for hue in QUICK_HUES {
        let checked = (selected_hue - hue).abs() < 0.5;
        let fill = oklch_color(l, c, hue);
        row_el = row_el.child(
            el()
                .key(format!("theme-hue-{}", hue as i32))
                .size(32.0, 32.0)
                .radius(metrics::radius::MD)
                .center()
                .role("radio")
                .label(format!("Hue {hue:.0} degrees"))
                .checked(checked)
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .on_press(dispatch::<S>(ThemeEditorAction::SetQuickHue(hue)))
                .child(
                    el().size(18.0, 18.0)
                        .radius(9.0)
                        .fill(fill)
                        .border(
                            if checked { 2.0 } else { 1.0 },
                            if checked { p.fg() } else { p.line() },
                        ),
                ),
        );
    }
    row_el
}

fn step_row<S: ThemeEditorHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    value_text: String,
    dec: ThemeEditorAction,
    inc: ThemeEditorAction,
    scale: f32,
) -> El {
    row()
        .key(format!("theme-step-{key}"))
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(
            text(label.to_owned())
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .grow(1.0),
        )
        .child(
            text(value_text)
                .font(typography::style("mono-key", scale))
                .color(p.fg()),
        )
        .child(primitives::icon_button::<S>(
            p,
            "chevron-left",
            format!("Decrease {label}"),
            false,
            ButtonSize::Sm,
            dispatch::<S>(dec),
        ))
        .child(primitives::icon_button::<S>(
            p,
            "chevron-right",
            format!("Increase {label}"),
            false,
            ButtonSize::Sm,
            dispatch::<S>(inc),
        ))
}

fn switch_visual(p: &Palette, on: bool) -> El {
    let mut track = row()
        .size(38.0, 22.0)
        .padding(2.0)
        .radius(11.0)
        .fill(if on { p.accent_solid() } else { p.control_off() });
    if on {
        track = track.justify_end();
    }
    track.child(
        el().size(18.0, 18.0)
            .radius(9.0)
            .fill(p.control_thumb()),
    )
}

fn token_row<S: ThemeEditorHost + 'static>(
    p: &Palette,
    token: &str,
    name: &str,
    eval: &crate::theme_editor::ThemeEvaluation,
    changed: bool,
    scale: f32,
) -> El {
    let ratio = token_ratio(eval, token);
    let below = token_below(eval, token);
    let swatch = eval_color(eval, token, p.fg_subtle());
    let mut line = row()
        .key(format!("theme-token-{token}"))
        .w_full()
        .min_h(32.0)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            el().size(16.0, 16.0)
                .radius(metrics::radius::XS)
                .fill(swatch)
                .border(1.0, p.line()),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(name.to_owned())
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    text(format!("{token} · {}", ratio_text(ratio)))
                        .font(typography::style("mono-key", scale))
                        .color(if below { p.warning() } else { p.fg_subtle() })
                        .truncate(),
                ),
        );
    if changed {
        line = line.child(primitives::icon_button::<S>(
            p,
            "undo",
            format!("Reset {name}"),
            false,
            ButtonSize::Sm,
            dispatch::<S>(ThemeEditorAction::ResetToken(token.to_owned())),
        ));
    }
    line = line
        .child(primitives::icon_button::<S>(
            p,
            "chevron-left",
            format!("Darken {name}"),
            false,
            ButtonSize::Sm,
            dispatch::<S>(ThemeEditorAction::StepTokenLightness {
                token: token.to_owned(),
                delta: -0.03,
            }),
        ))
        .child(primitives::icon_button::<S>(
            p,
            "chevron-right",
            format!("Lighten {name}"),
            false,
            ButtonSize::Sm,
            dispatch::<S>(ThemeEditorAction::StepTokenLightness {
                token: token.to_owned(),
                delta: 0.03,
            }),
        ));
    let mut out = col().w_full().gap(2.0).child(line);
    if let Some(explanation) = token_explanation(eval, token) {
        out = out.child(
            text(explanation)
                .font(typography::style("text-caption", scale))
                .color(if below { p.warning() } else { p.fg_subtle() })
                .wrap(),
        );
    }
    out
}

fn input_field<S: ThemeEditorHost + 'static>(
    p: &Palette,
    edit: &TextEdit,
    key: &'static str,
    label: &str,
    placeholder: &str,
    scale: f32,
    invalid: bool,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_owned())
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder.to_owned(), p.fg_subtle())
        .on_edit(on_edit);
    primitives::field_shell(p, input, invalid).grow(1.0)
}

fn import_section<S: ThemeEditorHost + 'static>(
    p: &Palette,
    state: &ThemeEditorState,
    scale: f32,
) -> El {
    let import = &state.import;
    let mut body = col()
        .key("theme-editor-import")
        .w_full()
        .gap(metrics::space::S2)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(metrics::space::S2)
                .child(
                    text("Import and export")
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle())
                        .truncate()
                        .grow(1.0),
                )
                .child(spacer())
                .child(primitives::badge(
                    p,
                    if import.ready {
                        "Input ready"
                    } else {
                        "No input"
                    },
                    if import.ready {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                    scale,
                )),
        );
    body = body.child(
        row()
            .key("theme-import-source")
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text("Source")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .truncate(),
            )
            .child(primitives::badge(
                p,
                import.source.label(),
                BadgeTone::Outline,
                scale,
            )),
    );
    if import.source == ImportSource::File && !import.file_name.is_empty() {
        body = body.child(
            text(format!("Theme file: {}", import.file_name))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .truncate(),
        );
    }
    body = body.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(input_field::<S>(
                p,
                state.import_field(),
                "theme-import-text",
                "Theme text",
                "Paste a Mailbox theme or another supported color file",
                scale,
                import.error.is_some(),
                |host: &mut S| host.theme_editor_mut().import_field_mut(),
            ))
            .child(action_button::<S>(
                p,
                "theme-inspect-import",
                "Inspect",
                "eye",
                ButtonVariant::Secondary,
                true,
                ThemeEditorAction::InspectImport,
                scale,
            )),
    );
    if let Some(error) = &import.error {
        body = body.child(
            text(error.clone())
                .font(typography::style("text-caption", scale))
                .color(p.danger())
                .wrap()
                .role(a11y::STATUS)
                .label(error.clone()),
        );
    }
    if let Some(preview) = &import.preview {
        let below = preview.below();
        body = body.child(
            row()
                .w_full()
                .center_y()
                .gap(metrics::space::S2)
                .child(
                    text(format!("Import: {}", import.name))
                        .font(typography::style("text-label", scale))
                        .color(p.fg())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(primitives::badge(
                    p,
                    if below { "Below AAA" } else { "AAA" },
                    if below {
                        BadgeTone::Warning
                    } else {
                        BadgeTone::Success
                    },
                    scale,
                )),
        );
        body = body.child(
            text(format!("Source: {}", preview.kind))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
        );
        let version_note = if preview.dark_only {
            "Dark colors only. Mailbox makes the light version and keeps text at AAA."
        } else if preview.light_only {
            "Light colors only. Mailbox makes the dark version and keeps text at AAA."
        } else {
            "Mailbox takes the colors and keeps text at AAA."
        };
        body = body.child(
            text(version_note.to_owned())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
        body = body.child(
            row()
                .w_full()
                .gap(metrics::space::S3)
                .child(mini_swatches(p, &preview.dark_eval, "Dark", scale))
                .child(mini_swatches(p, &preview.light_eval, "Light", scale)),
        );
        if !preview.source_colors.is_empty() {
            body = body.child(
                col()
                    .key("theme-import-source-colors")
                    .w_full()
                    .gap(metrics::space::S1)
                    .child(
                        text("Colors in the file")
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted()),
                    )
                    .child(source_swatches(p, &preview.source_colors)),
            );
        }
        if let Some(existing_name) = &import.existing_name {
            body = body.child(
                text(format!(
                    "A theme named {existing_name} already exists. Mailbox adds this one as {}. Use Replace to keep the existing name.",
                    import.name
                ))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
            );
        }
        if below {
            body = body.child(
                text("Some colors are below AAA (7:1). Import and edit to fix them, or only import without using it.")
                    .font(typography::style("text-caption", scale))
                    .color(p.warning())
                    .wrap(),
            );
        }
        if let Some(decision) = state.import_decision() {
            body = body.child(import_buttons::<S>(p, &decision, scale));
        }
    }
    body = body
        .child(primitives::separator(p))
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text("Export selected theme")
                                .font(typography::style("text-label", scale))
                                .color(p.fg())
                                .truncate(),
                        )
                        .child(
                            text(if state.export_text.is_some() {
                                format!(
                                    "Ready: {}",
                                    export_file_name(state.selected_name())
                                )
                            } else {
                                "Save a .mailbox-theme file or copy it as text.".to_owned()
                            })
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .wrap(),
                        ),
                )
                .child(action_button::<S>(
                    p,
                    "theme-import-copy",
                    "Copy as text",
                    "copy",
                    ButtonVariant::Secondary,
                    state.selected().is_some_and(|entry| entry.kind.exportable()),
                    ThemeEditorAction::CopyAsText(state.selected_id.clone()),
                    scale,
                ))
                .child(action_button::<S>(
                    p,
                    "theme-import-export",
                    "Export",
                    "download",
                    ButtonVariant::Secondary,
                    state.selected().is_some_and(|entry| entry.kind.exportable()),
                    ThemeEditorAction::ExportSelected,
                    scale,
                )),
        );
    if state.export_text.is_some() {
        body = body.child(
            text(format!(
                "Export text is ready for {}.",
                export_file_name(state.selected_name())
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle())
            .wrap(),
        );
    }
    primitives::card(p)
        .key("theme-editor-import-card")
        .w_full()
        .padding(metrics::space::S3)
        .child(body)
}

fn mini_swatches(
    p: &Palette,
    eval: &crate::theme_editor::ThemeEvaluation,
    label: &str,
    scale: f32,
) -> El {
    let mut swatches = row().gap(metrics::space::S1);
    for token in ["canvas", "surface", "fg", "accent"] {
        swatches = swatches.child(
            el().size(14.0, 14.0)
                .radius(metrics::radius::XS)
                .fill(eval_color(eval, token, p.fg_subtle()))
                .border(1.0, p.line()),
        );
    }
    col()
        .gap(2.0)
        .child(swatches)
        .child(
            text(label.to_owned())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        )
}

fn source_swatches(p: &Palette, colors: &[String]) -> El {
    let mut swatches = row().gap(metrics::space::S1);
    for value in colors.iter().take(24) {
        swatches = swatches.child(
            el().size(16.0, 12.0)
                .radius(metrics::radius::XS)
                .fill(token_color(value).unwrap_or(p.fg_subtle()))
                .border(1.0, p.line()),
        );
    }
    swatches
}

fn import_buttons<S: ThemeEditorHost + 'static>(
    p: &Palette,
    decision: &ImportDecision,
    scale: f32,
) -> El {
    let mut row_el = row()
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(action_button::<S>(
            p,
            "theme-import-primary",
            &decision.primary_label,
            "download",
            ButtonVariant::Primary,
            true,
            ThemeEditorAction::ConfirmImport {
                replace: decision.primary_replace,
                use_theme: decision.primary_use,
            },
            scale,
        ));
    if let Some(label) = &decision.secondary_label {
        row_el = row_el.child(action_button::<S>(
            p,
            "theme-import-secondary",
            label,
            "file",
            ButtonVariant::Secondary,
            true,
            ThemeEditorAction::ConfirmImport {
                replace: decision.secondary_replace,
                use_theme: decision.secondary_use,
            },
            scale,
        ));
    }
    row_el
}

fn undo_section<S: ThemeEditorHost + 'static>(
    p: &Palette,
    state: &ThemeEditorState,
    scale: f32,
) -> Option<El> {
    let deleted = state.deleted.as_ref()?;
    if deleted.expired() {
        return None;
    }
    let seconds = deleted.remaining_seconds();
    Some(
        row()
            .key("theme-editor-undo")
            .w_full()
            .min_h(40.0)
            .px(metrics::space::S3)
            .py(metrics::space::S2)
            .gap(metrics::space::S2)
            .radius(metrics::radius::MD)
            .center_y()
            .fill(p.surface())
            .border(1.0, p.line())
            .role(a11y::STATUS)
            .label(format!(
                "Deleted {}. Undo is available for {} seconds.",
                deleted.entry.name, seconds
            ))
            .child(icons::icon("undo", 16.0, p.fg_muted()))
            .child(
                text(format!(
                    "Deleted {} · Undo in {}s",
                    deleted.entry.name, seconds
                ))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .grow(1.0)
                .truncate(),
            )
            .child(action_button::<S>(
                p,
                "theme-undo-delete",
                "Undo",
                "undo",
                ButtonVariant::Secondary,
                true,
                ThemeEditorAction::UndoDelete,
                scale,
            )),
    )
}

#[allow(clippy::too_many_arguments)]
fn menu_item<S: ThemeEditorHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    icon_name: &str,
    danger: bool,
    action: ThemeEditorAction,
    copy: bool,
    scale: f32,
) -> El {
    let fg = if danger { p.danger() } else { p.fg() };
    let icon_fg = if danger { p.danger() } else { p.fg_muted() };
    let mut item = row()
        .key(key.to_owned())
        .w_full()
        .h(32.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::SM)
        .center_y()
        .role(a11y::BUTTON)
        .label(label.to_owned())
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .child(icons::icon(icon_name, 15.0, icon_fg))
        .child(
            text(label.to_owned())
                .font(typography::style("text-control", scale))
                .color(fg)
                .grow(1.0),
        );
    item = if copy {
        item.on_press(dispatch_tx::<S>(action))
    } else {
        item.on_press(dispatch::<S>(action))
    };
    item
}

fn context_menu<S: ThemeEditorHost + 'static>(
    p: &Palette,
    state: &ThemeEditorState,
    scale: f32,
) -> Option<El> {
    let id = state.menu_for.as_deref()?;
    let entry = state.entry(id)?.clone();
    let unavailable = state.entry_unavailable(&entry);
    let active = state.active_id == entry.id;
    let active_light = state.active_id_light == entry.id;
    let exportable = entry.kind.exportable() && !unavailable;
    let deletable = entry.kind.deletable() && !unavailable;
    let mut menu = col()
        .key("theme-context-menu")
        .w(248.0)
        .padding(metrics::space::S2)
        .gap(metrics::space::S1)
        .fill(p.surface_raised())
        .radius(metrics::radius::LG)
        .role(a11y::DIALOG)
        .label(format!("Actions for {}", entry.name))
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .h(28.0)
                .center_y()
                .child(
                    text(entry.name.clone())
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle())
                        .truncate(),
                ),
        );
    if unavailable {
        menu = menu.child(
            text("The desktop theme is not available.")
                .font(typography::style("text-caption", scale))
                .color(p.warning())
                .wrap(),
        );
    } else {
        if !active {
            menu = menu.child(menu_item::<S>(
                p,
                "theme-menu-use",
                "Use theme",
                "check",
                false,
                ThemeEditorAction::ActivateTheme(entry.id.clone()),
                false,
                scale,
            ));
        }
        menu = menu.child(menu_item::<S>(
            p,
            "theme-menu-light",
            if active_light {
                "Stop using for light mode"
            } else {
                "Use for light mode"
            },
            "star",
            false,
            ThemeEditorAction::SetLightTheme(if active_light {
                String::new()
            } else {
                entry.id.clone()
            }),
            false,
            scale,
        ));
    }
    if exportable {
        menu = menu
            .child(primitives::separator(p))
            .child(menu_item::<S>(
                p,
                "theme-menu-copy",
                "Copy as text",
                "copy",
                false,
                ThemeEditorAction::CopyAsText(entry.id.clone()),
                true,
                scale,
            ))
            .child(menu_item::<S>(
                p,
                "theme-menu-export",
                "Export",
                "download",
                false,
                ThemeEditorAction::ExportTheme(entry.id.clone()),
                false,
                scale,
            ));
    }
    if deletable {
        menu = menu
            .child(primitives::separator(p))
            .child(menu_item::<S>(
                p,
                "theme-menu-delete",
                "Delete",
                "trash",
                true,
                ThemeEditorAction::DeleteTheme(entry.id.clone()),
                false,
                scale,
            ));
    }
    menu = menu.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(spacer())
            .child(action_button::<S>(
                p,
                "theme-menu-close",
                "Close",
                "x",
                ButtonVariant::Ghost,
                true,
                ThemeEditorAction::CloseThemeMenu,
                scale,
            )),
    );
    let menu = primitives::apply_shadow(menu, p.shadow_popover());
    Some(
        overlay::scrim(p, menu)
            .key("theme-context-menu-scrim")
            .modal(true, dispatch::<S>(ThemeEditorAction::CloseThemeMenu)),
    )
}

fn preview_pane<S: ThemeEditorHost + 'static>(
    p_outer: &Palette,
    state: &ThemeEditorState,
    ctx: &ThemeEditorContext<'_>,
    scale: f32,
) -> El {
    let pp = state.preview_palette(ctx.layout, ctx.system_dark);
    let version = state.preview_version(ctx.system_dark);
    let mut pane = col()
        .key("theme-editor-preview-pane")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(if p_outer.is_islands() {
            p_outer.island()
        } else {
            p_outer.page_ground()
        })
        .px(metrics::space::S4)
        .py(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(metrics::space::S2)
                .child(
                    text("Live preview")
                        .font(typography::style("text-heading", scale))
                        .color(p_outer.fg()),
                )
                .child(spacer())
                .child(primitives::badge(
                    p_outer,
                    format!("{} preview", version.label()),
                    BadgeTone::Outline,
                    scale,
                ))
                .child(primitives::badge(
                    p_outer,
                    format!("{} mode", state.preview_mode.label()),
                    BadgeTone::Neutral,
                    scale,
                ))
                .child(if state.draft_has_fails() {
                    primitives::badge(
                        p_outer,
                        "Below AAA",
                        BadgeTone::Warning,
                        scale,
                    )
                } else {
                    primitives::badge(
                        p_outer,
                        "AAA",
                        BadgeTone::Success,
                        scale,
                    )
                }),
        );
    pane = pane.child(segmented::<S>(
        p_outer,
        "preview-pane",
        "Preview appearance",
        &[
            (
                "system",
                "System",
                state.preview_mode == PreviewMode::System,
                ThemeEditorAction::SetPreviewMode(PreviewMode::System),
            ),
            (
                "dark",
                "Dark",
                state.preview_mode == PreviewMode::Dark,
                ThemeEditorAction::SetPreviewMode(PreviewMode::Dark),
            ),
            (
                "light",
                "Light",
                state.preview_mode == PreviewMode::Light,
                ThemeEditorAction::SetPreviewMode(PreviewMode::Light),
            ),
        ],
        scale,
    ));
    let mut frame = el()
        .key("theme-preview-frame")
        .w_full()
        .grow(1.0)
        .min_h(300.0)
        .radius(metrics::radius::LG)
        .clip_rounded(metrics::radius::LG)
        .fill(pp.canvas())
        .role(a11y::GROUP)
        .label("Live preview of the selected theme with sample mail and sidebar")
        .child(preview_mock(&pp, state, scale));
    frame = overlay::outline(&pp, frame);
    frame = primitives::apply_shadow(frame, p_outer.shadow_card());
    pane = pane.child(frame);
    pane = pane.child(
        row()
            .w_full()
            .gap(metrics::space::S3)
            .child(swatch_chip(p_outer, "Canvas", pp.canvas(), scale))
            .child(swatch_chip(p_outer, "Surface", pp.surface(), scale))
            .child(swatch_chip(p_outer, "Text", pp.fg(), scale))
            .child(swatch_chip(p_outer, "Muted", pp.fg_muted(), scale))
            .child(swatch_chip(p_outer, "Accent", pp.accent_solid(), scale))
            .child(swatch_chip(p_outer, "Danger", pp.danger(), scale)),
    );
    pane = pane.child(
        text(format!(
            "{} · {}",
            state.selected_name(),
            state.draft_result_text()
        ))
        .font(typography::style("text-caption", scale))
        .color(p_outer.fg_subtle())
        .wrap(),
    );
    pane
}

fn swatch_chip(p: &Palette, label: &str, color: Color, scale: f32) -> El {
    col()
        .gap(metrics::space::S1)
        .child(
            el().size(72.0, 18.0)
                .radius(metrics::radius::XS)
                .fill(color)
                .border(1.0, p.line()),
        )
        .child(
            text(label.to_owned())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        )
}

fn preview_mock(pp: &Palette, state: &ThemeEditorState, scale: f32) -> El {
    let folders = [
        ("inbox", "Inbox", true),
        ("star", "Starred", false),
        ("send", "Sent", false),
        ("file", "Drafts", false),
    ];
    let mut sidebar = col()
        .key("theme-preview-sidebar")
        .w(168.0)
        .h_full()
        .py(metrics::space::S3)
        .px(metrics::space::S2)
        .gap(metrics::space::S1)
        .fill(pp.nav_ground())
        .border_sides([0.0, 1.0, 0.0, 0.0], pp.line())
        .child(
            row()
                .h(32.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text("Mailbox")
                        .font(typography::style("text-label", scale))
                        .color(pp.fg()),
                )
                .child(spacer())
                .child(el().size(12.0, 12.0).radius(6.0).fill(pp.account(1))),
        );
    for (icon_name, label, selected) in folders {
        let fg = if selected { pp.fg() } else { pp.fg_muted() };
        sidebar = sidebar.child(
            row()
                .w_full()
                .h(28.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .radius(metrics::radius::MD)
                .center_y()
                .fill(if selected {
                    pp.nav_selected()
                } else {
                    Color::TRANSPARENT
                })
                .child(icons::icon(icon_name, 14.0, fg))
                .child(
                    text(label)
                        .font(typography::style("text-control", scale))
                        .color(fg)
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    sidebar = sidebar
        .child(spacer())
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .radius(metrics::radius::MD)
                .center_y()
                .fill(pp.primary())
                .child(
                    text("Compose")
                        .font(typography::style("text-label", scale))
                        .color(pp.fg_on_primary()),
                ),
        );

    let threads = [
        (
            "Mira Chen",
            "Design review notes",
            "The new theme preview shows unread marks and focus rings.",
            "09:42",
            true,
            true,
        ),
        (
            "Jonas Weber",
            "Invoice for December",
            "Attached is the copy for the invoice.",
            "08:15",
            false,
            false,
        ),
        (
            "Calendar",
            "Tomorrow: 10:00 standup",
            "Agenda and notes for the next meeting.",
            "Yesterday",
            false,
            false,
        ),
    ];
    let mut list = col()
        .key("theme-preview-list")
        .w(224.0)
        .h_full()
        .fill(pp.canvas())
        .border_sides([0.0, 1.0, 0.0, 0.0], pp.line())
        .child(
            row()
                .w_full()
                .h(40.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .fill(pp.surface())
                .child(icons::icon("search", 14.0, pp.fg_subtle()))
                .child(
                    text("Search mail")
                        .font(typography::style("text-caption", scale))
                        .color(pp.fg_subtle()),
                ),
        );
    for (sender, subject, snippet, time, read, selected) in threads {
        let mut item = col()
            .w_full()
            .py(metrics::space::S2)
            .px(metrics::space::S2)
            .gap(2.0)
            .fill(if selected {
                pp.surface_selected()
            } else {
                Color::TRANSPARENT
            })
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S1)
                    .center_y()
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(if read {
                                Color::TRANSPARENT
                            } else {
                                pp.accent_solid()
                            }),
                    )
                    .child(
                        text(sender)
                            .font(typography::style_weight("text-control", 600.0, scale))
                            .color(pp.fg())
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(time)
                            .font(typography::style("text-caption", scale))
                            .color(pp.fg_subtle()),
                    ),
            )
            .child(
                text(subject)
                    .font(typography::style("text-label", scale))
                    .color(pp.fg())
                    .truncate(),
            )
            .child(
                text(snippet)
                    .font(typography::style("text-caption", scale))
                    .color(pp.fg_muted())
                    .truncate(),
            );
        if selected {
            item = item.border_sides([0.0, 0.0, 0.0, 2.0], pp.accent_solid());
        }
        list = list.child(item);
    }

    let mut reader = col()
        .key("theme-preview-reader")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .py(metrics::space::S3)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .fill(pp.canvas())
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::avatar(pp, "MC", 1, 28.0, scale))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text("Mira Chen")
                                .font(typography::style("text-label", scale))
                                .color(pp.fg())
                                .truncate(),
                        )
                        .child(
                            text("to you@example.com")
                                .font(typography::style("text-caption", scale))
                                .color(pp.fg_subtle())
                                .truncate(),
                        ),
                )
                .child(icons::icon("star", 16.0, pp.star())),
        )
        .child(
            text("Design review notes")
                .font(typography::style("text-subtitle", scale))
                .color(pp.fg())
                .wrap(),
        )
        .child(
            text("The new theme preview shows unread marks and focus rings.")
                .font(typography::style("text-body", scale))
                .color(pp.fg_muted())
                .wrap(),
        )
        .child(
            row()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    row()
                        .h(28.0)
                        .px(metrics::space::S3)
                        .radius(metrics::radius::MD)
                        .center_y()
                        .fill(pp.primary())
                        .child(
                            text("Reply")
                                .font(typography::style("text-label", scale))
                                .color(pp.fg_on_primary()),
                        ),
                )
                .child(
                    row()
                        .h(28.0)
                        .px(metrics::space::S3)
                        .radius(metrics::radius::MD)
                        .center_y()
                        .border(1.0, pp.line_strong())
                        .child(
                            text("Forward")
                                .font(typography::style("text-label", scale))
                                .color(pp.fg()),
                        ),
                ),
        )
        .child(
            text(format!(
                "{} · {}",
                state.selected_name(),
                if state.draft_has_fails() {
                    "Below AAA in the preview"
                } else {
                    "Every text color meets AAA (7:1)"
                }
            ))
            .font(typography::style("text-caption", scale))
            .color(pp.fg_subtle())
            .wrap(),
        );

    row()
        .key("theme-preview-mock")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(sidebar)
        .child(list)
        .child(reader)
}
