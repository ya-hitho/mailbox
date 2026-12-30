//! Token-driven Rune view for the Settings screen.

use mailbox_app_core::settings::{AccountNotifyScope, NotifyScope, ThemeMode};
use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, states, typography, Layout, Palette};
use rune::{col, el, row, spacer, text, Color, El, TextEdit, Tx};

use crate::settings::controls::{
    action_button, group, handler, info_row, segmented, select_button, select_display, setting_row,
    status_bar, toggle_row,
};
use crate::settings::strings;
use crate::settings::{
    effective_text_scale, validate_editor_command, AccountStyle, AccountSummary, AgentAccess,
    AvatarStyle, Density, EditorCommandStatus, MotionPreference, ReadingPane, ReplyDefault,
    Section, SettingsAction, SettingsContext, SettingsHost, SettingsState, StatusKind, TextSize,
    ThemeCard, EDITOR_ENV_PLACEHOLDER,
};

/// Render the Settings screen into its host.
///
/// The host can be [`SettingsState`] itself or a larger shell state that implements
/// [`SettingsHost`]. All press handlers dispatch one [`SettingsAction`] and forward the
/// outcome to [`SettingsHost::settings_applied`].
pub fn view<S: SettingsHost + 'static>(host: &S, ctx: SettingsContext<'_>) -> El {
    let p = ctx.palette;
    let scale = effective_text_scale(ctx.text_scale);
    let state = host.settings();
    let selected = state.section;
    let status = &state.status;

    let mut root = col()
        .key("settings-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground())
        .child(
            row()
                .key("settings-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(0.0)
                .child(sidebar::<S>(p, selected, scale))
                .child(content::<S>(host, p, state, &ctx, scale)),
        );
    if status.kind != StatusKind::Idle {
        root = root.child(status_bar::<S>(p, status, scale));
    }
    root
}

/// Render another Settings-owned screen with the Settings sidebar beside `body`.
pub fn frame_with_body<S: SettingsHost + 'static>(
    host: &S,
    ctx: SettingsContext<'_>,
    active: Section,
    body: El,
) -> El {
    let p = ctx.palette;
    let scale = effective_text_scale(ctx.text_scale);
    let mut root = col()
        .key("settings-frame")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(p.page_ground())
        .child(
            row()
                .key("settings-frame-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(0.0)
                .child(sidebar::<S>(p, active, scale))
                .child(body.grow(1.0).min_w(0.0)),
        );
    let status = &host.settings().status;
    if status.kind != StatusKind::Idle {
        root = root.child(status_bar::<S>(p, status, scale));
    }
    root
}

fn sidebar<S: SettingsHost + 'static>(p: &Palette, selected: Section, scale: f32) -> El {
    let mut bar = col()
        .key("settings-sidebar")
        .w(metrics::size::SIDEBAR_WIDTH)
        .h_full()
        .min_h(0.0)
        .pt(0.0)
        .pb(20.0)
        .px(metrics::space::S2)
        .gap(0.0)
        .fill(p.nav_ground())
        .role(a11y::NAVIGATION)
        .label(strings::SECTIONS_NAV);
    if !p.is_islands() {
        bar = bar.border_sides([0.0, 1.0, 0.0, 0.0], p.line());
    }
    bar = bar
        .child(
            row()
                .key("settings-back")
                .w_full()
                .h(26.0)
                .mt(12.0)
                .px(metrics::space::S2)
                .gap(10.0)
                .radius(metrics::radius::MD)
                .center_y()
                .role(a11y::BUTTON)
                .label("Back to mail")
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .hover_fill(p.nav_hover())
                .press_fill(p.nav_pressed())
                .on_press(|state: &mut S| state.settings_back())
                .child(icons::icon("chevron-left", 14.0, p.fg_muted()))
                .child(
                    text("Back to mail".to_string())
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_muted()),
                ),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .pt(14.0)
                .pb(18.0)
                .child(
                    text(strings::SETTINGS.to_owned())
                        .font(typography::style("text-heading", scale))
                        .color(p.fg()),
                ),
        );
    let mut list = col().key("settings-nav-list").w_full().gap(2.0);
    for section in Section::ALL {
        list = list.child(section_row::<S>(p, section, section == selected, scale));
    }
    bar.child(list)
}

fn section_row<S: SettingsHost + 'static>(
    p: &Palette,
    section: Section,
    selected: bool,
    scale: f32,
) -> El {
    let fg = if selected { p.fg() } else { p.fg_muted() };
    let font = if selected {
        typography::style_weight("text-row", 600.0, scale)
    } else {
        typography::style("text-row", scale)
    };
    row()
        .key(format!("settings-nav-{}", section.key()))
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(10.0)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::BUTTON)
        .label(section.title())
        .description(section.summary())
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(if selected {
            p.nav_selected()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(handler::<S>(SettingsAction::SelectSection(section)))
        .child(icons::icon(section.icon(), 15.0, fg))
        .child(
            text(section.title())
                .font(font)
                .color(fg)
                .truncate()
                .grow(1.0),
        )
}

fn content<S: SettingsHost + 'static>(
    host: &S,
    p: &Palette,
    state: &SettingsState,
    ctx: &SettingsContext<'_>,
    scale: f32,
) -> El {
    let mut pane = col()
        .key("settings-content")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(if p.is_islands() {
            p.island()
        } else {
            p.page_ground()
        });
    if p.is_islands() {
        pane = pane
            .radius(metrics::radius::LG)
            .clip_rounded(metrics::radius::LG);
    }
    if ctx.loading {
        return pane.child(states::loading_state(p, strings::LOADING, scale));
    }

    let page_gap = if state.section == Section::Keyboard {
        metrics::space::S8
    } else {
        metrics::space::S12
    };
    let header = if state.section == Section::Keyboard {
        let title_block = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(metrics::space::S1)
            .child(
                text(state.section.title())
                    .role(a11y::HEADING)
                    .font(typography::style("text-title", scale))
                    .color(p.fg()),
            )
            .child(
                text(state.section.summary())
                    .font(typography::style("text-body", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            );
        row()
            .w_full()
            .gap(metrics::space::S4)
            .items_start()
            .child(title_block)
            .child(primitives::button_with_icon::<S>(
                p,
                "undo",
                strings::RESET_ALL,
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                handler::<S>(SettingsAction::ResetKeyboard),
            ))
    } else {
        col()
            .w_full()
            .gap(metrics::space::S1)
            .child(
                text(state.section.title())
                    .role(a11y::HEADING)
                    .font(typography::style("text-title", scale))
                    .color(p.fg()),
            )
            .child(
                text(state.section.summary())
                    .font(typography::style("text-body", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            )
    };
    let mut inner = col()
        .key("settings-page")
        .w_full()
        .max_w(720.0)
        .self_center()
        .px(0.0)
        .pt(40.0)
        .pb(metrics::space::S12)
        .gap(page_gap)
        .child(header);
    for element in section_elements::<S>(host, p, state, ctx, scale) {
        inner = inner.child(element);
    }
    pane.child(lists::scroll_page(
        p,
        "settings-scroll",
        metrics::SCROLLBAR_BUTTONS_ROOM,
        inner,
    ))
}

fn section_elements<S: SettingsHost + 'static>(
    host: &S,
    p: &Palette,
    state: &SettingsState,
    ctx: &SettingsContext<'_>,
    scale: f32,
) -> Vec<El> {
    match state.section {
        Section::General => general_section::<S>(p, state, scale),
        Section::Appearance => appearance_section::<S>(host, p, state, ctx.accounts, scale),
        Section::Compose => compose_section::<S>(p, state, scale),
        Section::Keyboard => keyboard_section::<S>(p, state, scale),
        Section::Accounts => accounts_section::<S>(p, state, ctx.accounts, scale),
        Section::ImportExport => import_export_section::<S>(p, state, scale),
        Section::Notifications => notifications_section::<S>(p, state, ctx.accounts, scale),
        Section::Privacy => privacy_section::<S>(p, state, scale),
        Section::Booking => booking_section::<S>(p, state, scale),
        Section::AiAgents => ai_section::<S>(p, state, host.ai_backend_summary(), scale),
        Section::Advanced => advanced_section::<S>(p, state, scale),
        Section::About => about_section(p, state, scale),
    }
}

fn general_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let use_mailbox = primitives::button::<S>(
        p,
        strings::USE_MAILBOX,
        ButtonVariant::Secondary,
        ButtonSize::Sm,
        handler::<S>(SettingsAction::RequestDefaultMail),
    );
    let close_action = select_button::<S>(
        p,
        "close-action",
        strings::CLOSE_ACTION,
        state.close_action.label(),
        280.0,
        SettingsAction::SetCloseAction(state.close_action.next()),
        scale,
    );
    vec![
        group(
            p,
            "email-links",
            strings::GROUP_EMAIL_LINKS,
            None,
            vec![setting_row(
                p,
                "default-mail",
                strings::DEFAULT_EMAIL_APP,
                strings::DEFAULT_EMAIL_APP_DESC,
                use_mailbox,
                scale,
            )],
            scale,
        ),
        group(
            p,
            "startup",
            strings::GROUP_STARTUP,
            None,
            vec![toggle_row::<S>(
                p,
                "start-login",
                strings::START_AT_LOGIN,
                strings::START_AT_LOGIN_DESC,
                state.notify_login,
                SettingsAction::SetNotifyLogin(!state.notify_login),
                scale,
            )],
            scale,
        ),
        group(
            p,
            "background",
            strings::GROUP_BACKGROUND,
            None,
            vec![setting_row(
                p,
                "close-action",
                strings::CLOSE_ACTION,
                state.close_action.description(),
                close_action,
                scale,
            )],
            scale,
        ),
        group(
            p,
            "sender-photos",
            strings::GROUP_SENDER_PHOTOS,
            None,
            vec![
                toggle_row::<S>(
                    p,
                    "gravatar",
                    strings::GRAVATAR_PHOTOS,
                    strings::GRAVATAR_PHOTOS_DESC,
                    state.gravatar,
                    SettingsAction::SetGravatar(!state.gravatar),
                    scale,
                ),
                toggle_row::<S>(
                    p,
                    "company-logos",
                    strings::COMPANY_LOGOS,
                    strings::COMPANY_LOGOS_DESC,
                    state.company_logos,
                    SettingsAction::SetCompanyLogos(!state.company_logos),
                    scale,
                ),
                sender_faces_block::<S>(p, state.avatar_style, scale),
            ],
            scale,
        ),
    ]
}

fn sender_faces_block<S: SettingsHost + 'static>(
    p: &Palette,
    selected: AvatarStyle,
    scale: f32,
) -> El {
    let description = if selected.is_initials() {
        strings::SENDER_NO_PHOTO_INITIALS_DESC
    } else {
        strings::SENDER_NO_PHOTO_DICEBEAR_DESC
    };
    let mut cards = col()
        .key("settings-avatar-style")
        .w_full()
        .gap(metrics::space::S2)
        .role("radiogroup")
        .label(strings::SENDER_NO_PHOTO);
    for chunk in AvatarStyle::ALL.chunks(4) {
        let mut line = row().w_full().gap(metrics::space::S2);
        for style in chunk {
            line = line.child(face_choice_card::<S>(
                p,
                *style,
                selected == *style,
                scale,
            ));
        }
        cards = cards.child(line);
    }
    col()
        .key("settings-row-sender-faces")
        .w_full()
        .px(metrics::space::S3)
        .py(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            text(strings::SENDER_NO_PHOTO.to_owned())
                .font(typography::style_weight("text-heading", 500.0, scale))
                .color(p.fg()),
        )
        .child(
            text(description.to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg_subtle())
                .wrap(),
        )
        .child(cards)
}

fn face_choice_card<S: SettingsHost + 'static>(
    p: &Palette,
    style: AvatarStyle,
    selected: bool,
    scale: f32,
) -> El {
    let mut preview = row()
        .w_full()
        .h(74.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S1)
        .center()
        .radius(metrics::radius::SM)
        .fill(p.surface_selected());
    for index in 0..3 {
        preview = preview.child(face_sample(p, style, index));
    }
    let mut card = col()
        .key(format!("settings-avatar-{}", style.as_str()))
        .grow(1.0)
        .min_w(0.0)
        .radius(metrics::radius::MD)
        .fill(if selected {
            p.surface_hover()
        } else {
            Color::TRANSPARENT
        })
        .border(
            if selected { 2.0 } else { 1.0 },
            if selected { p.fg() } else { p.line() },
        )
        .role("radio")
        .label(style.label())
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(handler::<S>(SettingsAction::SetAvatarStyle(style)))
        .child(
            row()
                .w_full()
                .px(8.0)
                .pt(8.0)
                .child(preview),
        );
    let mut foot = row()
        .w_full()
        .px(10.0)
        .pt(8.0)
        .pb(10.0)
        .gap(8.0)
        .center_y()
        .child(
            text(style.label().to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        );
    if selected {
        foot = foot.child(icons::icon("check", 14.0, p.fg()));
    }
    card = card.child(foot);
    card
}

fn face_sample(p: &Palette, style: AvatarStyle, index: usize) -> El {
    let size = 26.0;
    let tone = index + 1;
    match style {
        AvatarStyle::Initials => primitives::avatar(
            p,
            strings::AVATAR_INITIALS_SAMPLE[index],
            tone,
            size,
            1.0,
        ),
        AvatarStyle::Notionists => face_circle(
            size,
            p.account(tone).alpha(0.35),
            p.fg().alpha(0.78),
        ),
        AvatarStyle::Lorelei => face_circle(
            size,
            p.fg().alpha(0.14),
            p.fg().alpha(0.68),
        ),
        AvatarStyle::OpenPeeps => face_circle(
            size,
            p.account(tone + 3).alpha(0.55),
            p.fg().alpha(0.82),
        ),
        AvatarStyle::Adventurer => face_circle(
            size,
            p.account(tone + 1).alpha(0.50),
            p.fg().alpha(0.75),
        ),
        AvatarStyle::Micah => face_circle(
            size,
            p.fg().alpha(0.18),
            p.fg().alpha(0.85),
        ),
        AvatarStyle::Thumbs => face_circle(
            size,
            p.account(tone + 2).alpha(0.42),
            p.fg().alpha(0.80),
        ),
        AvatarStyle::BigSmile => face_circle(
            size,
            p.account(tone + 4).alpha(0.30),
            p.fg().alpha(0.88),
        ),
    }
}

fn face_circle(size: f32, fill: Color, eyes: Color) -> El {
    el()
        .size(size, size)
        .radius(size * 0.5)
        .center()
        .fill(fill)
        .child(
            row()
                .gap(3.0)
                .center_y()
                .child(el().size(3.0, 3.0).radius(1.5).fill(eyes))
                .child(el().size(3.0, 3.0).radius(1.5).fill(eyes)),
        )
}

fn bounded_field<S: SettingsHost + 'static>(
    p: &Palette,
    edit: &TextEdit,
    key: &'static str,
    label: &str,
    placeholder: &str,
    scale: f32,
    width: f32,
    invalid: bool,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    on_change: impl Fn(&mut S) + 'static,
    on_submit: impl Fn(&mut S) + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_owned())
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder(placeholder.to_owned(), p.fg_subtle())
        .invalid(invalid)
        .on_edit(access)
        .on_input_change(move |state: &mut S, _tx: &mut Tx| on_change(state))
        .on_submit(move |state: &mut S, _tx: &mut Tx| on_submit(state));
    primitives::field_shell(p, input, invalid).w(width)
}

fn appearance_section<S: SettingsHost + 'static>(
    host: &S,
    p: &Palette,
    state: &SettingsState,
    accounts: &[AccountSummary],
    scale: f32,
) -> Vec<El> {
    let mode = segmented::<S>(
        p,
        "mode",
        strings::MODE,
        &[
            (
                "system",
                strings::SYSTEM,
                state.mode == ThemeMode::System,
                SettingsAction::SetMode(ThemeMode::System),
            ),
            (
                "dark",
                strings::DARK,
                state.mode == ThemeMode::Dark,
                SettingsAction::SetMode(ThemeMode::Dark),
            ),
            (
                "light",
                strings::LIGHT,
                state.mode == ThemeMode::Light,
                SettingsAction::SetMode(ThemeMode::Light),
            ),
        ],
        scale,
    );
    let sidebar_counts = select_button::<S>(
        p,
        "sidebar-counts",
        strings::SIDEBAR_COUNTS,
        state.sidebar_counts.label(),
        240.0,
        SettingsAction::SetSidebarCounts(state.sidebar_counts.next()),
        scale,
    );
    let motion = segmented::<S>(
        p,
        "motion",
        strings::MOTION,
        &[
            (
                "system",
                strings::MOTION_SYSTEM,
                state.motion == MotionPreference::System,
                SettingsAction::SetMotion(MotionPreference::System),
            ),
            (
                "full",
                strings::MOTION_FULL,
                state.motion == MotionPreference::Full,
                SettingsAction::SetMotion(MotionPreference::Full),
            ),
            (
                "reduced",
                strings::MOTION_REDUCED,
                state.motion == MotionPreference::Reduced,
                SettingsAction::SetMotion(MotionPreference::Reduced),
            ),
        ],
        scale,
    );
    let text_size = segmented::<S>(
        p,
        "text-size",
        strings::TEXT_SIZE,
        &[
            (
                "smaller",
                strings::SMALLER,
                state.text_size == TextSize::Smaller,
                SettingsAction::SetTextSize(TextSize::Smaller),
            ),
            (
                "default",
                strings::DEFAULT,
                state.text_size == TextSize::Default,
                SettingsAction::SetTextSize(TextSize::Default),
            ),
            (
                "larger",
                strings::LARGER,
                state.text_size == TextSize::Larger,
                SettingsAction::SetTextSize(TextSize::Larger),
            ),
        ],
        scale,
    );
    let density = segmented::<S>(
        p,
        "density",
        strings::DENSITY,
        &[
            (
                "compact",
                strings::COMPACT,
                state.density == Density::Compact,
                SettingsAction::SetDensity(Density::Compact),
            ),
            (
                "comfortable",
                strings::COMFORTABLE,
                state.density == Density::Comfortable,
                SettingsAction::SetDensity(Density::Comfortable),
            ),
        ],
        scale,
    );
    vec![
        group(
            p,
            "interface",
            strings::GROUP_THEME,
            None,
            vec![
                setting_row(
                    p,
                    "mode",
                    strings::MODE,
                    strings::MODE_DESC,
                    mode,
                    scale,
                ),
                setting_row(
                    p,
                    "sidebar-counts",
                    strings::SIDEBAR_COUNTS,
                    state.sidebar_counts.description(),
                    sidebar_counts,
                    scale,
                ),
                toggle_row::<S>(
                    p,
                    "hide-title-bar",
                    strings::HIDE_TITLE_BAR,
                    strings::HIDE_TITLE_BAR_DESC,
                    state.hide_title_bar,
                    SettingsAction::SetHideTitleBar(!state.hide_title_bar),
                    scale,
                ),
                setting_row(
                    p,
                    "motion",
                    strings::MOTION,
                    strings::MOTION_DESC,
                    motion,
                    scale,
                ),
                toggle_row::<S>(
                    p,
                    "smooth-scrolling",
                    strings::SMOOTH_SCROLLING,
                    strings::SMOOTH_SCROLLING_DESC,
                    state.smooth_scrolling,
                    SettingsAction::SetSmoothScrolling(!state.smooth_scrolling),
                    scale,
                ),
            ],
            scale,
        ),
        group(
            p,
            "layout",
            strings::GROUP_LAYOUT,
            None,
            vec![layout_choice_cards::<S>(
                p,
                state.reading_pane,
                state.layout,
                scale,
            )],
            scale,
        ),
        group(
            p,
            "style",
            strings::GROUP_STYLE,
            None,
            vec![style_choice_cards::<S>(p, state.layout, scale)],
            scale,
        ),
        group(
            p,
            "text",
            strings::GROUP_TEXT,
            Some(strings::TEXT_GROUP_SUBTITLE),
            vec![
                setting_row(
                    p,
                    "font",
                    strings::FONT,
                    strings::FONT_DESC,
                    row()
                        .key("settings-select-font")
                        .w(240.0)
                        .h(metrics::size::CONTROL_MD)
                        .px(metrics::space::S3)
                        .gap(metrics::space::S2)
                        .radius(metrics::radius::MD)
                        .center_y()
                        .role("combobox")
                        .label(strings::FONT)
                        .description(state.font.clone())
                        .focusable(true)
                        .focus_ring(2.0, 2.0, p.accent_solid())
                        .fill(p.surface_raised())
                        .border(1.0, p.line())
                        .hover_border(p.control_hover())
                        .hover_fill(p.surface_raised_hover())
                        .press_fill(p.surface_pressed())
                        .on_press(|host: &mut S| {
                            host.settings_mut().font_picker_open =
                                !host.settings().font_picker_open;
                        })
                        .child(
                            text(state.font.clone())
                                .font(typography::style("text-control", scale))
                                .color(p.fg())
                                .grow(1.0),
                        )
                        .child(icons::icon("chevron-down", 14.0, p.fg_subtle())),
                    scale,
                ),
                setting_row(
                    p,
                    "text-size",
                    strings::TEXT_SIZE,
                    strings::TEXT_SIZE_DESC,
                    text_size,
                    scale,
                ),
                if state.font_picker_open {
                    font_picker_panel::<S>(p, state, scale)
                } else {
                    el().h(0.0)
                },
            ],
            scale,
        ),
        theme_picker_group::<S>(host, p, scale),
        group(
            p,
            "mail-list",
            strings::GROUP_MAIL_LIST,
            None,
            vec![
                setting_row(
                    p,
                    "density",
                    strings::DENSITY,
                    strings::DENSITY_DESC,
                    density,
                    scale,
                ),
                account_style_choice_cards::<S>(
                    p,
                    state.account_style,
                    accounts,
                    scale,
                ),
                toggle_row::<S>(
                    p,
                    "relative-timestamps",
                    strings::RELATIVE_TIMESTAMPS,
                    strings::RELATIVE_TIMESTAMPS_DESC,
                    state.relative_timestamps,
                    SettingsAction::SetRelativeTimestamps(!state.relative_timestamps),
                    scale,
                ),
                toggle_row::<S>(
                    p,
                    "dim-read-threads",
                    strings::DIM_READ_THREADS,
                    strings::DIM_READ_THREADS_DESC,
                    state.dim_read_threads,
                    SettingsAction::SetDimReadThreads(!state.dim_read_threads),
                    scale,
                ),
            ],
            scale,
        ),
        group(
            p,
            "messages",
            strings::GROUP_MESSAGES,
            None,
            vec![toggle_row::<S>(
                p,
                "match-html-mail",
                strings::MATCH_HTML_MAIL,
                strings::MATCH_HTML_MAIL_DESC,
                state.match_html_mail,
                SettingsAction::SetMatchHtmlMail(!state.match_html_mail),
                scale,
            )],
            scale,
        ),
    ]
}

fn theme_picker_group<S: SettingsHost + 'static>(
    host: &S,
    p: &Palette,
    scale: f32,
) -> El {
    let cards = host.theme_cards();
    let mut rows = col().w_full().gap(metrics::space::S2);
    if cards.is_empty() {
        rows = rows.child(
            text("Themes are available when the theme editor is ready.".to_string())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    } else {
        for chunk in cards.chunks(3) {
            let mut line = row().w_full().gap(metrics::space::S2).items_stretch();
            for card in chunk {
                line = line.child(theme_card_row::<S>(host, p, card, scale));
            }
            for _ in chunk.len()..3 {
                line = line.child(el().grow(1.0).min_w(0.0));
            }
            rows = rows.child(line);
        }
    }
    let add_theme = row()
        .key("settings-theme-add")
        .w_full()
        .h(38.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::BUTTON)
        .label("Add theme")
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(|host: &mut S| host.open_theme_editor_for(None))
        .child(icons::icon("plus", 14.0, p.fg_subtle()))
        .child(
            text("Add theme".to_string())
                .font(typography::style("text-control", scale))
                .color(p.fg_muted()),
        );
    rows = rows.child(add_theme);

    let active_light = host.active_light_theme();
    let light_label = cards
        .iter()
        .find(|card| card.id == active_light)
        .map(|card| card.name.clone())
        .unwrap_or_else(|| "Same theme".to_string());
    let mut ids: Vec<String> = vec![String::new()];
    ids.extend(cards.iter().map(|card| card.id.clone()));
    let current_index = ids
        .iter()
        .position(|id| *id == active_light)
        .unwrap_or(0);
    let next_id = ids[(current_index + 1) % ids.len()].clone();
    let light_card = primitives::card(p)
        .key("settings-theme-light")
        .w_full()
        .padding(metrics::space::S3)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S3)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text("For light mode".to_string())
                                .font(typography::style("text-control", scale))
                                .color(p.fg()),
                        )
                        .child(
                            text("Use another theme for the light version.".to_string())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle())
                                .wrap(),
                        ),
                )
                .child(
                    row()
                        .h(30.0)
                        .min_w(160.0)
                        .px(metrics::space::S3)
                        .gap(metrics::space::S2)
                        .center_y()
                        .radius(metrics::radius::MD)
                        .fill(p.surface())
                        .border(1.0, p.line())
                        .role(a11y::BUTTON)
                        .label(format!("For light mode, {light_label}"))
                        .focusable(true)
                        .focus_ring(2.0, 2.0, p.accent_solid())
                        .hover_fill(p.surface_hover())
                        .on_press(move |host: &mut S| host.set_light_theme(&next_id))
                        .child(
                            text(light_label.clone())
                                .font(typography::style("text-control", scale))
                                .color(p.fg())
                                .grow(1.0),
                        )
                        .child(icons::icon("chevron-down", 14.0, p.fg_subtle())),
                ),
        );
    rows = rows.child(light_card);
    group(
        p,
        "theme",
        "Theme",
        Some("Every theme has a dark and a light version. Mode picks which one shows."),
        vec![rows],
        scale,
    )
}

fn theme_card_row<S: SettingsHost + 'static>(
    _host: &S,
    p: &Palette,
    card: &ThemeCard,
    scale: f32,
) -> El {
    let id = card.id.clone();
    let mut line = row()
        .key(format!("settings-theme-card-{}", card.id))
        .grow(1.0)
        .min_w(0.0)
        .h(40.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::BUTTON)
        .label(card.name.clone())
        .checked(card.active)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(if card.active {
            p.surface_selected()
        } else {
            p.surface()
        })
        .border(
            if card.active { 1.5 } else { 1.0 },
            if card.active { p.accent_solid() } else { p.line() },
        )
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(move |host: &mut S| host.activate_theme(&id))
        .child(
            el()
                .size(16.0, 16.0)
                .radius(8.0)
                .center()
                .fill(card.dot)
                .border(1.0, p.line()),
        )
        .child(
            text(card.name.clone())
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        );
    if card.warns {
        line = line.child(icons::icon("alert", 14.0, p.warning()));
    } else if card.active {
        line = line.child(icons::icon("check", 14.0, p.accent_solid()));
    }
    line
}

fn font_picker_panel<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> El {
    let search = bounded_field::<S>(
        p,
        &state.font_query,
        "settings-font-search",
        strings::SEARCH_FONTS,
        strings::SEARCH_FONTS,
        scale,
        360.0,
        false,
        |st: &mut S| &mut st.settings_mut().font_query,
        |st: &mut S| {
            let query = st.settings().font_query.text.clone();
            let outcome = st.settings_mut().apply(SettingsAction::SetFontQuery(query));
            st.settings_applied(outcome);
        },
        |_| {},
    );
    let choices = state.filtered_font_choices();
    let mut list = col().w_full().gap(metrics::space::S1);
    if choices.is_empty() {
        list = list.child(
            text(strings::NO_FONT_MATCH.to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg_subtle()),
        );
    } else {
        for choice in choices {
            list = list.child(font_choice_row::<S>(
                p,
                choice,
                state.font == choice,
                scale,
            ));
        }
    }
    col()
        .key("settings-row-font")
        .w_full()
        .px(metrics::space::S3)
        .py(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            text(strings::FONT.to_owned())
                .font(typography::style_weight("text-heading", 500.0, scale))
                .color(p.fg()),
        )
        .child(
            text(strings::FONT_DESC.to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg_subtle())
                .wrap(),
        )
        .child(search)
        .child(list)
}

fn font_choice_row<S: SettingsHost + 'static>(
    p: &Palette,
    choice: &'static str,
    selected: bool,
    scale: f32,
) -> El {
    let slug = choice.to_lowercase().replace(' ', "-");
    let mut row_el = row()
        .key(format!("settings-font-choice-{slug}"))
        .w_full()
        .h(36.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role("radio")
        .label(choice.to_owned())
        .description(choice.to_owned())
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(if selected {
            p.surface_selected()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(handler::<S>(SettingsAction::SetFont(choice.to_owned())))
        .child(
            text(choice.to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg())
                .grow(1.0),
        );
    if selected {
        row_el = row_el.child(icons::icon("check", 14.0, p.fg()));
    }
    row_el
}

fn compose_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let undo_send = select_button::<S>(
        p,
        "undo-send",
        strings::UNDO_SEND,
        state.undo_send.label(),
        240.0,
        SettingsAction::SetUndoSend(state.undo_send.next()),
        scale,
    );
    let reply_default = segmented::<S>(
        p,
        "reply-default",
        strings::DEFAULT_REPLY,
        &[
            (
                "reply",
                strings::REPLY_DEFAULT_REPLY,
                state.reply_default == ReplyDefault::Reply,
                SettingsAction::SetReplyDefault(ReplyDefault::Reply),
            ),
            (
                "reply-all",
                strings::REPLY_DEFAULT_REPLY_ALL,
                state.reply_default == ReplyDefault::ReplyAll,
                SettingsAction::SetReplyDefault(ReplyDefault::ReplyAll),
            ),
        ],
        scale,
    );
    let domains_field = bounded_field::<S>(
        p,
        &state.domains_input,
        "settings-domains-input",
        strings::INTERNAL_DOMAINS,
        strings::DOMAINS_PLACEHOLDER,
        scale,
        260.0,
        false,
        |st: &mut S| &mut st.settings_mut().domains_input,
        |st: &mut S| {
            let text = st.settings().domains_input.text.clone();
            let outcome = st.settings_mut().apply(SettingsAction::SetDomainsInput(text));
            st.settings_applied(outcome);
        },
        |st: &mut S| {
            let value = st.settings().domains_input.text.trim().to_owned();
            let outcome = st
                .settings_mut()
                .apply(SettingsAction::SetInternalDomains(value));
            st.settings_applied(outcome);
        },
    );
    let domains_control = row()
        .gap(metrics::space::S2)
        .center_y()
        .child(domains_field)
        .child(action_button::<S>(
            p,
            "settings-save-domains",
            strings::SAVE_DOMAINS,
            "check",
            ButtonVariant::Secondary,
            true,
            SettingsAction::SubmitInternalDomains,
            scale,
        ));
    let snippet_rows: Vec<El> = if state.snippets.is_empty() {
        vec![states::empty_state(
            p,
            "type",
            strings::NO_SNIPPETS_TITLE,
            strings::NO_SNIPPETS_DESC,
            None,
            scale,
        )
        .min_h(180.0)]
    } else {
        state
            .snippets
            .iter()
            .enumerate()
            .map(|(index, snippet)| {
                setting_row(
                    p,
                    &format!("snippet-{index}"),
                    &snippet.name,
                    &snippet.summary(),
                    action_button::<S>(
                        p,
                        &format!("settings-remove-snippet-{index}"),
                        strings::DELETE_SNIPPET,
                        "trash",
                        ButtonVariant::Danger,
                        true,
                        SettingsAction::RemoveSnippet(index),
                        scale,
                    ),
                    scale,
                )
            })
            .collect()
    };
    let snippet_name = bounded_field::<S>(
        p,
        &state.snippet_name,
        "settings-snippet-name",
        strings::SNIPPET_NAME,
        strings::SNIPPET_NAME,
        scale,
        320.0,
        false,
        |st: &mut S| &mut st.settings_mut().snippet_name,
        |st: &mut S| {
            let value = st.settings().snippet_name.text.clone();
            let outcome = st.settings_mut().apply(SettingsAction::SetSnippetName(value));
            st.settings_applied(outcome);
        },
        |st: &mut S| {
            let outcome = st.settings_mut().apply(SettingsAction::AddSnippet);
            st.settings_applied(outcome);
        },
    );
    let snippet_subject = bounded_field::<S>(
        p,
        &state.snippet_subject,
        "settings-snippet-subject",
        strings::SNIPPET_SUBJECT,
        strings::SNIPPET_SUBJECT,
        scale,
        320.0,
        false,
        |st: &mut S| &mut st.settings_mut().snippet_subject,
        |st: &mut S| {
            let value = st.settings().snippet_subject.text.clone();
            let outcome = st
                .settings_mut()
                .apply(SettingsAction::SetSnippetSubject(value));
            st.settings_applied(outcome);
        },
        |st: &mut S| {
            let outcome = st.settings_mut().apply(SettingsAction::AddSnippet);
            st.settings_applied(outcome);
        },
    );
    let snippet_body = bounded_field::<S>(
        p,
        &state.snippet_body,
        "settings-snippet-body",
        strings::SNIPPET_BODY,
        "Hi {first_name},",
        scale,
        320.0,
        false,
        |st: &mut S| &mut st.settings_mut().snippet_body,
        |st: &mut S| {
            let value = st.settings().snippet_body.text.clone();
            let outcome = st.settings_mut().apply(SettingsAction::SetSnippetBody(value));
            st.settings_applied(outcome);
        },
        |st: &mut S| {
            let outcome = st.settings_mut().apply(SettingsAction::AddSnippet);
            st.settings_applied(outcome);
        },
    );
    let add_snippet = row()
        .w_full()
        .px(metrics::space::S3)
        .py(metrics::space::S3)
        .child(action_button::<S>(
            p,
            "settings-add-snippet",
            strings::ADD_SNIPPET,
            "plus",
            ButtonVariant::Primary,
            true,
            SettingsAction::AddSnippet,
            scale,
        ));
    vec![
        group(
            p,
            "compose",
            strings::GROUP_COMPOSE,
            None,
            vec![
                toggle_row::<S>(
                    p,
                    "compose-plain-text",
                    strings::COMPOSE_PLAIN_TEXT,
                    strings::COMPOSE_PLAIN_TEXT_DESC,
                    state.compose_plain_text,
                    SettingsAction::SetPlainText(!state.compose_plain_text),
                    scale,
                ),
                setting_row(
                    p,
                    "undo-send",
                    strings::UNDO_SEND,
                    strings::UNDO_SEND_DESC,
                    undo_send,
                    scale,
                ),
                setting_row(
                    p,
                    "reply-default",
                    strings::DEFAULT_REPLY,
                    strings::DEFAULT_REPLY_DESC,
                    reply_default,
                    scale,
                ),
                toggle_row::<S>(
                    p,
                    "mark-external",
                    strings::MARK_EXTERNAL,
                    strings::MARK_EXTERNAL_DESC,
                    state.mark_external,
                    SettingsAction::SetMarkExternal(!state.mark_external),
                    scale,
                ),
                setting_row(
                    p,
                    "internal-domains",
                    strings::INTERNAL_DOMAINS,
                    strings::INTERNAL_DOMAINS_DESC,
                    domains_control,
                    scale,
                ),
            ],
            scale,
        ),
        group(
            p,
            "snippets",
            strings::GROUP_SNIPPETS,
            Some(strings::SNIPPETS_SUBTITLE),
            snippet_rows,
            scale,
        ),
        group(
            p,
            "snippet-new",
            strings::ADD_SNIPPET,
            None,
            vec![
                setting_row(
                    p,
                    "snippet-name",
                    strings::SNIPPET_NAME,
                    strings::SNIPPET_NAME_DESC,
                    snippet_name,
                    scale,
                ),
                setting_row(
                    p,
                    "snippet-subject",
                    strings::SNIPPET_SUBJECT,
                    strings::SNIPPET_SUBJECT_DESC,
                    snippet_subject,
                    scale,
                ),
                setting_row(
                    p,
                    "snippet-body",
                    strings::SNIPPET_BODY,
                    strings::SNIPPET_BODY_DESC,
                    snippet_body,
                    scale,
                ),
                add_snippet,
            ],
            scale,
        ),
    ]
}

fn layout_choice_cards<S: SettingsHost + 'static>(
    p: &Palette,
    reading_pane: ReadingPane,
    style: Layout,
    scale: f32,
) -> El {
    let right_preview = wireframe_preview(p, style, ReadingPane::Right, false);
    let bottom_preview = wireframe_preview(p, style, ReadingPane::Bottom, false);
    row()
        .key("settings-choice-layout")
        .w_full()
        .padding(metrics::space::S2)
        .gap(metrics::space::S2)
        .role("radiogroup")
        .label(strings::GROUP_LAYOUT)
        .child(choice_card::<S>(
            p,
            "layout-right",
            strings::READING_PANE_RIGHT,
            strings::READING_PANE_RIGHT_DETAIL,
            reading_pane == ReadingPane::Right,
            SettingsAction::SetReadingPane(ReadingPane::Right),
            right_preview,
            scale,
        ))
        .child(choice_card::<S>(
            p,
            "layout-bottom",
            strings::READING_PANE_BOTTOM,
            strings::READING_PANE_BOTTOM_DETAIL,
            reading_pane == ReadingPane::Bottom,
            SettingsAction::SetReadingPane(ReadingPane::Bottom),
            bottom_preview,
            scale,
        ))
}

fn style_choice_cards<S: SettingsHost + 'static>(
    p: &Palette,
    layout: Layout,
    scale: f32,
) -> El {
    let classic_preview = wireframe_preview(p, Layout::Classic, ReadingPane::Right, true);
    let islands_preview = wireframe_preview(p, Layout::Islands, ReadingPane::Right, true);
    let inverted_preview = wireframe_preview(p, Layout::Inverted, ReadingPane::Right, true);
    row()
        .key("settings-choice-style")
        .w_full()
        .padding(metrics::space::S2)
        .gap(metrics::space::S2)
        .role("radiogroup")
        .label(strings::GROUP_STYLE)
        .child(choice_card::<S>(
            p,
            "style-classic",
            strings::CLASSIC,
            strings::STYLE_CLASSIC_DETAIL,
            layout == Layout::Classic,
            SettingsAction::SetLayout(Layout::Classic),
            classic_preview,
            scale,
        ))
        .child(choice_card::<S>(
            p,
            "style-islands",
            strings::ISLANDS,
            strings::STYLE_ISLANDS_DETAIL,
            layout == Layout::Islands,
            SettingsAction::SetLayout(Layout::Islands),
            islands_preview,
            scale,
        ))
        .child(choice_card::<S>(
            p,
            "style-inverted",
            strings::INVERTED,
            strings::STYLE_INVERTED_DETAIL,
            layout == Layout::Inverted,
            SettingsAction::SetLayout(Layout::Inverted),
            inverted_preview,
            scale,
        ))
}

fn account_style_choice_cards<S: SettingsHost + 'static>(
    p: &Palette,
    current: AccountStyle,
    accounts: &[AccountSummary],
    scale: f32,
) -> El {
    let samples = [
        AccountSummary::new("Work", "work@example.com", 1),
        AccountSummary::new("Personal", "personal@example.com", 2),
        AccountSummary::new("School", "school@example.com", 3),
    ];
    let preview_accounts: Vec<AccountSummary> = (0..3)
        .map(|index| {
            accounts
                .get(index)
                .cloned()
                .unwrap_or_else(|| samples[index].clone())
        })
        .collect();
    let mut grid = col()
        .key("settings-segment-account-style")
        .w_full()
        .gap(metrics::space::S2)
        .role("radiogroup")
        .label(strings::ACCOUNT_STYLE);
    for chunk in AccountStyle::ALL.chunks(2) {
        let mut line = row().w_full().gap(metrics::space::S2).items_stretch();
        for style in chunk {
            let preview = account_style_preview(p, *style, &preview_accounts);
            line = line.child(account_style_card::<S>(
                p,
                *style,
                current == *style,
                preview,
                scale,
            ));
        }
        grid = grid.child(line);
    }
    col()
        .key("settings-choice-account-style")
        .w_full()
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    text(strings::ACCOUNT_STYLE.to_owned())
                        .font(typography::style_weight("text-heading", 500.0, scale))
                        .color(p.fg()),
                )
                .child(
                    text(strings::ACCOUNT_STYLE_DESC.to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                ),
        )
        .child(grid)
}

fn account_style_preview(
    p: &Palette,
    style: AccountStyle,
    accounts: &[AccountSummary],
) -> El {
    let mut list = col().w_full().gap(2.0);
    for (index, account) in accounts.iter().enumerate() {
        list = list.child(account_style_preview_row(
            p,
            style,
            account,
            index == 0,
        ));
    }
    list
}

fn account_style_preview_row(
    p: &Palette,
    style: AccountStyle,
    account: &AccountSummary,
    selected: bool,
) -> El {
    let letter = crate::account_mark::letter_for(&account.name, &account.address);
    let tone = account.tone;
    let mut line = row()
        .w_full()
        .h(20.0)
        .px(5.0)
        .gap(4.0)
        .radius(3.0)
        .center_y()
        .fill(if selected {
            p.surface_selected()
        } else {
            Color::TRANSPARENT
        });
    if style == AccountStyle::Bar {
        line = line.child(
            el().w(3.0)
                .h(14.0)
                .radius(1.5)
                .fill(p.account(tone)),
        );
    }
    line = line
        .child(
            el().size(12.0, 12.0)
                .radius(6.0)
                .fill(p.surface_pressed())
                .border(1.0, p.line()),
        )
        .child(
            el().w_frac(0.42)
                .h(4.0)
                .radius(2.0)
                .fill(p.fg().alpha(if selected { 0.65 } else { 0.35 })),
        )
        .child(spacer());
    line = match style {
        AccountStyle::Bar => line,
        AccountStyle::Dot => line.child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(p.account(tone)),
        ),
        AccountStyle::Icon => {
            line.child(crate::account_mark::mark(p, tone, &account.icon, &letter, 12.0))
        }
        AccountStyle::Avatar => {
            line.child(crate::account_mark::mark(p, tone, &account.icon, &letter, 13.0))
        }
    };
    line.child(
        el().w(14.0)
            .h(4.0)
            .radius(2.0)
            .fill(p.fg().alpha(0.25)),
    )
}

fn account_style_card<S: SettingsHost + 'static>(
    p: &Palette,
    style: AccountStyle,
    selected: bool,
    preview: El,
    scale: f32,
) -> El {
    let mut card = col()
        .key(format!("settings-segment-account-style-{}", style.as_str()))
        .grow(1.0)
        .min_w(0.0)
        .radius(metrics::radius::MD)
        .fill(if selected {
            p.surface_card_hover()
        } else {
            Color::TRANSPARENT
        })
        .border(
            if selected { 2.0 } else { 1.0 },
            if selected { p.fg() } else { p.line() },
        )
        .role("radio")
        .label(style.label().to_owned())
        .description(style.detail().to_owned())
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_card_hover())
        .press_fill(p.surface_card_pressed())
        .on_press(handler::<S>(SettingsAction::SetAccountStyle(style)))
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .pt(metrics::space::S2)
                .child(preview),
        );
    let mut foot = row()
        .w_full()
        .px(metrics::space::S3)
        .pt(8.0)
        .pb(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(style.label().to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg()),
                )
                .child(
                    text(style.detail().to_owned())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .truncate(),
                ),
        );
    if selected {
        foot = foot.child(icons::icon("check", 14.0, p.fg()));
    }
    card = card.child(foot);
    card
}

#[allow(clippy::too_many_arguments)]
fn choice_card<S: SettingsHost + 'static>(
    p: &Palette,
    key: &str,
    label: &str,
    detail: &str,
    selected: bool,
    action: SettingsAction,
    preview: El,
    scale: f32,
) -> El {
    let mut card = col()
        .key(format!("settings-choice-{key}"))
        .grow(1.0)
        .min_w(0.0)
        .radius(metrics::radius::MD)
        .fill(if selected {
            p.surface_card_hover()
        } else {
            Color::TRANSPARENT
        })
        .border(
            if selected { 2.0 } else { 1.0 },
            if selected { p.fg() } else { p.line() },
        )
        .role("radio")
        .label(label.to_owned())
        .description(detail.to_owned())
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_card_hover())
        .press_fill(p.surface_card_pressed())
        .on_press(handler::<S>(action))
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .pt(metrics::space::S2)
                .child(preview),
        );
    let mut foot = row()
        .w_full()
        .px(metrics::space::S3)
        .pt(10.0)
        .pb(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(label.to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg()),
                )
                .child(
                    text(detail.to_owned())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .truncate(),
                ),
        );
    if selected {
        foot = foot.child(icons::icon("check", 14.0, p.fg()));
    }
    card = card.child(foot);
    card
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PreviewSpec {
    pub ground: Color,
    pub pane: Color,
    pub reader: Color,
    pub card: Color,
    pub selected: Color,
    pub radius: f32,
    pub gap: f32,
    pub rail_panel: bool,
    pub pane_border: bool,
}

pub(crate) fn preview_spec(p: &Palette, look: Layout) -> PreviewSpec {
    match look {
        Layout::Classic => PreviewSpec {
            ground: p.raw("surface"),
            pane: p.raw("surface"),
            reader: p.raw("canvas"),
            card: p.raw("surface-card"),
            selected: p.raw("surface-selected"),
            radius: 0.0,
            gap: 0.0,
            rail_panel: false,
            pane_border: false,
        },
        Layout::Islands => PreviewSpec {
            ground: p.raw("chrome"),
            pane: p.raw("island"),
            reader: p.raw("island"),
            card: p.raw("island-card"),
            selected: p.raw("island-selected"),
            radius: metrics::radius::SM,
            gap: metrics::space::S1,
            rail_panel: false,
            pane_border: false,
        },
        Layout::Inverted => PreviewSpec {
            ground: p.raw("inverted-chrome"),
            pane: p.raw("inverted-island"),
            reader: p.raw("inverted-island"),
            card: p.raw("inverted-island-card"),
            selected: p.raw("inverted-island-selected"),
            radius: metrics::radius::SM,
            gap: metrics::space::S1,
            rail_panel: true,
            pane_border: true,
        },
    }
}

fn wireframe_preview(
    p: &Palette,
    look: Layout,
    reading_pane: ReadingPane,
    small: bool,
) -> El {
    let colors = preview_spec(p, look);
    let gap = colors.gap;
    let radius = colors.radius;
    let height = if small { 128.0 } else { 164.0 };
    let mut frame = row()
        .w_full()
        .h(height)
        .padding(8.0)
        .gap(gap)
        .fill(colors.ground)
        .radius(metrics::radius::SM)
        .border(1.0, p.line())
        .a11y_hidden();
    frame = frame
        .child(preview_rail(p, &colors, small))
        .child(preview_sidebar(p, &colors, radius, small));
    if reading_pane == ReadingPane::Right {
        frame = frame
            .child(
                preview_list(p, &colors, radius, small)
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full(),
            )
            .child(
                preview_reader(p, &colors, radius, small)
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full(),
            );
    } else {
        let stack = col()
            .grow(1.6)
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .gap(gap)
            .child(
                preview_list(p, &colors, radius, small)
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0),
            )
            .child(
                preview_reader(p, &colors, radius, small)
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0),
            );
        frame = frame.child(stack);
    }
    frame
}

fn preview_rail(p: &Palette, colors: &PreviewSpec, small: bool) -> El {
    let dot = if small { 4.0 } else { 5.0 };
    let mut rail = col()
        .w(if small { 10.0 } else { 12.0 })
        .h_full()
        .gap(if small { 5.0 } else { 6.0 })
        .items_center()
        .pt(6.0);
    if colors.rail_panel {
        rail = rail
            .fill(p.raw("inverted-chrome-selected"))
            .radius(metrics::radius::XS)
            .clip_rounded(metrics::radius::XS);
    }
    for _ in 0..3 {
        rail = rail.child(
            el().size(dot, dot)
                .radius(dot * 0.5)
                .fill(p.fg().alpha(0.22)),
        );
    }
    rail
}

fn preview_sidebar(p: &Palette, colors: &PreviewSpec, radius: f32, small: bool) -> El {
    let mut pane = col()
        .w(if small { 36.0 } else { 54.0 })
        .h_full()
        .fill(colors.pane)
        .radius(radius)
        .clip_rounded(radius)
        .padding(if small { 3.0 } else { 4.0 })
        .gap(2.0);
    if colors.pane_border {
        pane = pane.border(1.0, p.raw("inverted-island-selected"));
    }
    pane = pane.child(
        el().w_frac(0.78)
            .h(if small { 6.0 } else { 8.0 })
            .radius(3.0)
            .fill(p.fg().alpha(0.70)),
    );
    for index in 0..4 {
        let mut folder = row()
            .w_full()
            .h(if small { 8.0 } else { 11.0 })
            .px(3.0)
            .radius(3.0)
            .gap(3.0)
            .center_y();
        if index == 0 {
            folder = folder.fill(colors.selected);
        }
        let strength = if index == 0 { 0.46 } else { 0.24 };
        folder = folder
            .child(
                el().size(3.0, 3.0)
                    .radius(1.5)
                    .fill(p.fg().alpha(strength)),
            )
            .child(
                el().grow(1.0)
                    .h(3.0)
                    .radius(1.5)
                    .fill(p.fg().alpha(strength)),
            );
        pane = pane.child(folder);
    }
    pane
}

fn preview_list(p: &Palette, colors: &PreviewSpec, radius: f32, small: bool) -> El {
    let dot = if small { 4.0 } else { 5.0 };
    let mut pane = col()
        .fill(colors.pane)
        .radius(radius)
        .clip_rounded(radius)
        .padding(if small { 4.0 } else { 6.0 })
        .gap(if small { 2.0 } else { 3.0 });
    if colors.pane_border {
        pane = pane.border(1.0, p.raw("inverted-island-selected"));
    }
    pane = pane.child(
        el().w_frac(0.34)
            .h(if small { 4.0 } else { 5.0 })
            .radius(2.5)
            .fill(p.fg().alpha(0.30)),
    );
    for index in 0..if small { 5 } else { 7 } {
        let mut item = row()
            .w_full()
            .h(if small { 10.0 } else { 14.0 })
            .px(if small { 3.0 } else { 4.0 })
            .radius(4.0)
            .gap(if small { 3.0 } else { 4.0 })
            .center_y();
        if index == 0 {
            item = item.fill(colors.selected);
        }
        item = item
            .child(
                el().size(dot, dot)
                    .radius(dot * 0.5)
                    .fill(p.fg().alpha(if index == 0 { 0.38 } else { 0.16 })),
            )
            .child(
                el().grow(1.0)
                    .h(3.0)
                    .radius(1.5)
                    .fill(p.fg().alpha(if index == 0 { 0.55 } else { 0.26 })),
            )
            .child(
                el().w(if small { 6.0 } else { 8.0 })
                    .h(3.0)
                    .radius(1.5)
                    .fill(p.fg().alpha(if index == 0 { 0.30 } else { 0.14 })),
            );
        pane = pane.child(item);
    }
    pane
}

fn preview_reader(
    p: &Palette,
    colors: &PreviewSpec,
    radius: f32,
    small: bool,
) -> El {
    let mut pane = col()
        .fill(colors.reader)
        .radius(radius)
        .clip_rounded(radius)
        .padding(if small { 6.0 } else { 8.0 })
        .gap(if small { 5.0 } else { 7.0 });
    if colors.pane_border {
        pane = pane.border(1.0, p.raw("inverted-island-selected"));
    }
    pane = pane.child(
        el().w_frac(0.55)
            .h(if small { 5.0 } else { 6.0 })
            .radius(3.0)
            .fill(p.fg().alpha(0.44)),
    );
    let mut card = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(colors.card)
        .radius(5.0)
        .border(1.0, p.line())
        .padding(if small { 4.0 } else { 6.0 })
        .gap(if small { 3.0 } else { 5.0 });
    let avatar = if small { 8.0 } else { 11.0 };
    card = card.child(
        row()
            .gap(4.0)
            .center_y()
            .child(
                el().size(avatar, avatar)
                    .radius(avatar * 0.5)
                    .fill(p.fg().alpha(0.20)),
            )
            .child(
                el().w(if small { 24.0 } else { 36.0 })
                    .h(3.0)
                    .radius(1.5)
                    .fill(p.fg().alpha(0.32)),
            ),
    );
    let lines: &[f32] = if small {
        &[1.0, 0.85, 0.6, 0.92, 0.7]
    } else {
        &[1.0, 0.9, 0.72, 0.96, 0.84, 0.66, 0.8, 0.45]
    };
    for fraction in lines {
        card = card.child(
            el().w_frac(*fraction)
                .h(if small { 3.0 } else { 4.0 })
                .radius(2.0)
                .fill(p.fg().alpha(0.22)),
        );
    }
    pane = pane.child(card);
    pane
}

struct KeyboardRowDef {
    label: &'static str,
    keys: &'static [&'static str],
    owned: &'static [&'static str],
    note: &'static str,
}

const KEYBOARD_APP_ROWS: &[KeyboardRowDef] = &[
    KeyboardRowDef {
        label: strings::KEY_QUIT,
        keys: &["Ctrl+Q"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::SETTINGS,
        keys: &["Ctrl+,"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_COMMAND_PALETTE,
        keys: &["Ctrl+.", "Ctrl+P"],
        owned: &["X"],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_GO_TO_MAIL,
        keys: &["G", "M"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_GO_TO_CALENDAR,
        keys: &["G", "C"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_BACK,
        keys: &["Alt+Left"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_FORWARD,
        keys: &["Alt+Right"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_FOCUS_NEXT,
        keys: &["F6"],
        owned: &[],
        note: strings::KEY_FOCUS_NEXT_NOTE,
    },
    KeyboardRowDef {
        label: strings::KEY_FOCUS_PREVIOUS,
        keys: &["Shift+F6"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_UNDO,
        keys: &["Z"],
        owned: &[],
        note: strings::KEY_UNDO_NOTE,
    },
];

const KEYBOARD_MAIL_ROWS: &[KeyboardRowDef] = &[
    KeyboardRowDef {
        label: strings::KEY_ARCHIVE,
        keys: &["E"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_DELETE,
        keys: &["#", "Delete"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_STAR,
        keys: &["S"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_MARK_READ,
        keys: &["U"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_REPLY,
        keys: &["R"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_REPLY_ALL,
        keys: &["Shift+R"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_FORWARD,
        keys: &["F"],
        owned: &[],
        note: "",
    },
    KeyboardRowDef {
        label: strings::KEY_COMPOSE,
        keys: &["C"],
        owned: &[],
        note: "",
    },
];

pub(super) fn keyboard_row_matches(
    label: &str,
    keys: &[&str],
    owned: &[&str],
    query: &str,
) -> bool {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    if label.to_lowercase().contains(needle.as_str()) {
        return true;
    }
    let compact = needle.replace(' ', "");
    keys.iter().chain(owned.iter()).any(|key| {
        let lower = key.to_lowercase();
        lower.contains(needle.as_str()) || lower.replace(' ', "").contains(compact.as_str())
    })
}

fn filtered_keyboard_rows(
    defs: &'static [KeyboardRowDef],
    query: &str,
) -> Vec<&'static KeyboardRowDef> {
    defs.iter()
        .filter(|row| keyboard_row_matches(row.label, row.keys, row.owned, query))
        .collect()
}

fn display_key(key: &str) -> String {
    key.replace('+', " + ")
}

fn keyboard_key_line(
    p: &Palette,
    keys: &[&str],
    origin: &str,
    owned: bool,
    scale: f32,
) -> El {
    let mut line = row().gap(metrics::space::S1).center_y();
    for key in keys {
        line = line.child(primitives::kbd(p, display_key(key), scale));
    }
    line = line.child(
        text(origin.to_owned())
            .font(typography::style("text-label-sm", scale))
            .color(p.fg_subtle()),
    );
    if owned {
        line = line.child(icons::icon("x", 12.0, p.fg_subtle()));
    }
    line
}

fn keyboard_action_row(p: &Palette, def: &KeyboardRowDef, scale: f32) -> El {
    let mut label_col = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(def.label.to_owned())
                .font(typography::style_weight("text-heading", 500.0, scale))
                .color(p.fg()),
        );
    if !def.note.is_empty() {
        label_col = label_col.child(
            text(def.note.to_owned())
                .font(typography::style("text-row", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    }
    let mut right = col()
        .gap(2.0)
        .items_end()
        .child(keyboard_key_line(
            p,
            def.keys,
            strings::KEY_BUILT_IN,
            false,
            scale,
        ));
    if !def.owned.is_empty() {
        right = right.child(keyboard_key_line(
            p,
            def.owned,
            strings::KEY_YOURS,
            true,
            scale,
        ));
    }
    let key = format!(
        "keyboard-row-{}",
        def.label.to_lowercase().replace(' ', "-")
    );
    row()
        .key(key)
        .w_full()
        .min_h(44.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S4)
        .center_y()
        .role(a11y::LIST_ITEM)
        .label(def.label.to_owned())
        .child(label_col)
        .child(right)
}

fn keyboard_search_row<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> El {
    let input = rune::text_input(&state.keyboard_query, typography::style("text-control", scale))
        .key("keyboard-search")
        .label(strings::SEARCH_ACTIONS_KEYS)
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder(strings::SEARCH_ACTIONS_KEYS, p.fg_subtle())
        .on_edit(|st: &mut S| &mut st.settings_mut().keyboard_query)
        .on_input_change(|st: &mut S, _tx: &mut Tx| {
            let query = st.settings().keyboard_query.text.clone();
            let outcome = st
                .settings_mut()
                .apply(SettingsAction::SetKeyboardQuery(query));
            st.settings_applied(outcome);
        });
    let content = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(metrics::space::S2)
        .center_y()
        .child(icons::icon("search", 15.0, p.fg_subtle()))
        .child(input);
    primitives::field_shell(p, content, false)
        .key("keyboard-search-field")
        .w_full()
}

fn keyboard_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let preset_box = select_display(
        p,
        "keyboard-preset",
        strings::PRESET,
        strings::PRESET_MAILBOX,
        160.0,
        scale,
    );
    let preset_card = group(
        p,
        "preset",
        "",
        None,
        vec![
            setting_row(
                p,
                "preset",
                strings::PRESET,
                strings::PRESET_DESC,
                preset_box,
                scale,
            ),
            toggle_row::<S>(
                p,
                "keyboard-hints",
                strings::KEYBOARD_HINTS,
                strings::KEYBOARD_HINTS_DESC,
                state.keyboard_hints,
                SettingsAction::SetKeyboardHints(!state.keyboard_hints),
                scale,
            ),
        ],
        scale,
    );
    let search = keyboard_search_row::<S>(p, state, scale).mt(28.0);
    let query = state.keyboard_query.text.trim().to_lowercase();
    let app_rows = filtered_keyboard_rows(KEYBOARD_APP_ROWS, &query);
    let mail_rows = filtered_keyboard_rows(KEYBOARD_MAIL_ROWS, &query);
    let mut body = col()
        .key("settings-keyboard-body")
        .w_full()
        .gap(0.0)
        .child(preset_card)
        .child(
            group(
                p,
                "shortcuts-editor",
                "",
                None,
                vec![setting_row(
                    p,
                    "shortcuts-editor",
                    "Edit shortcuts",
                    "Record keys, change presets and undo changes.",
                    primitives::button_with_icon::<S>(
                        p,
                        "keyboard",
                        "Open shortcut editor",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        handler::<S>(SettingsAction::OpenKeyboard),
                    ),
                    scale,
                )],
                scale,
            )
            .mt(32.0),
        )
        .child(search);
    let mut first = true;
    if !app_rows.is_empty() {
        let rows: Vec<El> = app_rows
            .iter()
            .map(|def| keyboard_action_row(p, def, scale))
            .collect();
        body = body.child(
            group(
                p,
                "keyboard-app",
                strings::GROUP_APP,
                Some(strings::APP_SUBTITLE),
                rows,
                scale,
            )
            .mt(if first { 32.0 } else { 48.0 }),
        );
        first = false;
    }
    if !mail_rows.is_empty() {
        let rows: Vec<El> = mail_rows
            .iter()
            .map(|def| keyboard_action_row(p, def, scale))
            .collect();
        body = body.child(
            group(
                p,
                "keyboard-mail",
                strings::GROUP_MAIL,
                None,
                rows,
                scale,
            )
            .mt(if first { 32.0 } else { 48.0 }),
        );
        first = false;
    }
    if first {
        let query_text = state.keyboard_query.text.trim().to_owned();
        let description = format!("{} \"{query_text}\"", strings::KEY_NO_MATCH_DESC);
        body = body.child(
            primitives::card(p)
                .key("keyboard-no-match")
                .w_full()
                .mt(32.0)
                .padding(metrics::space::S4)
                .child(
                    states::empty_state(
                        p,
                        "search",
                        strings::KEY_NO_MATCH_TITLE,
                        &description,
                        None,
                        scale,
                    )
                    .min_h(160.0),
                ),
        );
    }
    vec![body]
}

fn accounts_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    accounts: &[AccountSummary],
    scale: f32,
) -> Vec<El> {
    let demo;
    let accounts: &[AccountSummary] = if accounts.is_empty() && state.demo {
        demo = demo_accounts();
        demo.as_slice()
    } else {
        accounts
    };
    if accounts.is_empty() {
        return vec![group(
            p,
            "accounts",
            strings::GROUP_YOUR_ACCOUNTS,
            None,
            vec![
                states::empty_state(
                    p,
                    "people",
                    strings::NO_ACCOUNTS_TITLE,
                    strings::NO_ACCOUNTS_DESC,
                    None,
                    scale,
                )
                .min_h(240.0),
            ],
            scale,
        )];
    }
    let show_handle = accounts.len() > 1;
    let mut rows: Vec<El> = accounts
        .iter()
        .enumerate()
        .map(|(index, account)| account_row::<S>(p, index, account, show_handle, scale))
        .collect();
    rows.push(add_account_row::<S>(p, show_handle, scale));
    let sync_window = select_button::<S>(
        p,
        "sync-window",
        strings::SYNC_WINDOW,
        state.sync_window.label(),
        240.0,
        SettingsAction::SetSyncWindow(state.sync_window.next()),
        scale,
    );
    vec![
        group(
            p,
            "accounts",
            strings::GROUP_YOUR_ACCOUNTS,
            None,
            rows,
            scale,
        ),
        group(
            p,
            "sync",
            strings::GROUP_SYNC,
            Some(strings::SYNC_SUBTITLE),
            vec![setting_row(
                p,
                "sync-window",
                strings::SYNC_WINDOW,
                strings::SYNC_WINDOW_DESC,
                sync_window,
                scale,
            )],
            scale,
        ),
    ]
}

fn demo_accounts() -> Vec<AccountSummary> {
    vec![
        AccountSummary::new("Gmail", "sam@example.com", 1).with_id(1),
        AccountSummary::new("Fastmail", "sam@example.net", 2).with_id(2),
        AccountSummary::new("Work", "sam@example.org", 3).with_id(3),
    ]
}

fn account_row<S: SettingsHost + 'static>(
    p: &Palette,
    index: usize,
    account: &AccountSummary,
    show_handle: bool,
    scale: f32,
) -> El {
    let mut row_el = row()
        .key(format!("settings-account-{index}"))
        .w_full()
        .min_h(56.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S3)
        .center_y()
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .role("button")
        .label(format!("{} account", account.name))
        .on_press({
            let id = account.id;
            move |state: &mut S| {
                let action = if id > 0 {
                    SettingsAction::OpenAccount(id)
                } else {
                    SettingsAction::OpenAccounts
                };
                let outcome = state.settings_mut().apply(action);
                state.settings_applied(outcome);
            }
        });
    if show_handle {
        row_el = row_el.child(icons::icon("grip-vertical", 14.0, p.fg_subtle()));
    }
    row_el
        .child(crate::account_mark::mark(
            p,
            account.tone,
            &account.icon,
            &crate::account_mark::letter_for(&account.name, &account.address),
            32.0,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(account.name.clone())
                        .font(typography::style_weight("text-heading", 500.0, scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    text(account.address.clone())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle())
                        .truncate(),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(icons::icon("check", 14.0, p.fg_subtle()))
                .child(
                    text(strings::SYNCED_JUST_NOW.to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle()),
                ),
        )
        .child(icons::icon("chevron-right", 14.0, p.fg_subtle()))
}

fn add_account_row<S: SettingsHost + 'static>(p: &Palette, show_handle: bool, scale: f32) -> El {
    let left = if show_handle { 38.0 } else { 12.0 };
    row()
        .key("settings-add-account")
        .w_full()
        .min_h(44.0)
        .pl(left)
        .pr(metrics::space::S3)
        .gap(metrics::space::S3)
        .center_y()
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .role("button")
        .label(strings::ADD_ACCOUNT)
        .on_press(handler::<S>(SettingsAction::AddAccount))
        .child(
            el()
                .w(32.0)
                .center()
                .child(icons::icon("plus", 15.0, p.fg_subtle())),
        )
        .child(
            text(strings::ADD_ACCOUNT.to_owned())
                .font(typography::style("text-label", scale))
                .color(p.fg_muted()),
        )
}

fn privacy_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let description = if state.remote_images {
        strings::REMOTE_IMAGES_ON_DESC
    } else {
        strings::REMOTE_IMAGES_OFF_DESC
    };
    vec![group(
        p,
        "remote-content",
        strings::GROUP_REMOTE_CONTENT,
        None,
        vec![toggle_row::<S>(
            p,
            "remote-images",
            strings::REMOTE_IMAGES,
            description,
            state.remote_images,
            SettingsAction::SetRemoteImages(!state.remote_images),
            scale,
        )],
        scale,
    )]
}

fn import_export_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let readiness = state.readiness();
    let ready = readiness.is_ready();
    let tone = if ready {
        BadgeTone::Success
    } else {
        BadgeTone::Warning
    };
    vec![
        group(
            p,
            "backup",
            strings::GROUP_BACKUP,
            None,
            vec![setting_row(
                p,
                "readiness",
                strings::ROW_BACKUP,
                readiness.message(),
                primitives::badge(p, readiness.label(), tone, scale),
                scale,
            )],
            scale,
        ),
        group(
            p,
            "actions",
            strings::GROUP_ACTIONS,
            None,
            vec![row()
                .key("settings-backup-actions")
                .w_full()
                .min_h(56.0)
                .px(metrics::space::S3)
                .py(metrics::space::S2)
                .gap(metrics::space::S3)
                .center_y()
                .child(action_button::<S>(
                    p,
                    "settings-export",
                    strings::EXPORT,
                    "download",
                    ButtonVariant::Secondary,
                    ready,
                    SettingsAction::RequestExport,
                    scale,
                ))
                .child(action_button::<S>(
                    p,
                    "settings-import",
                    strings::IMPORT,
                    "file",
                    ButtonVariant::Secondary,
                    ready,
                    SettingsAction::RequestImport,
                    scale,
                ))
                .child(spacer())],
            scale,
        ),
    ]
}

fn notify_scope_label(scope: NotifyScope) -> &'static str {
    match scope {
        NotifyScope::All => strings::SCOPE_ALL,
        NotifyScope::People => strings::SCOPE_PEOPLE,
        NotifyScope::Nothing => strings::SCOPE_NOTHING,
    }
}

fn notify_scope_description(scope: NotifyScope) -> &'static str {
    match scope {
        NotifyScope::All => strings::SCOPE_DESC_ALL,
        NotifyScope::People => strings::SCOPE_DESC_PEOPLE,
        NotifyScope::Nothing => strings::SCOPE_DESC_NOTHING,
    }
}

fn next_notify_scope(scope: NotifyScope) -> NotifyScope {
    match scope {
        NotifyScope::All => NotifyScope::People,
        NotifyScope::People => NotifyScope::Nothing,
        NotifyScope::Nothing => NotifyScope::All,
    }
}

fn account_notify_label(scope: AccountNotifyScope, default_scope: NotifyScope) -> String {
    match scope {
        AccountNotifyScope::Same => {
            format!("{} · {}", strings::ACCOUNT_SCOPE_SAME, notify_scope_label(default_scope))
        }
        AccountNotifyScope::All => strings::SCOPE_ALL.to_owned(),
        AccountNotifyScope::People => strings::SCOPE_PEOPLE.to_owned(),
        AccountNotifyScope::Nothing => strings::SCOPE_NOTHING.to_owned(),
    }
}

fn notification_account_row<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    index: usize,
    account: &AccountSummary,
    scale: f32,
) -> El {
    let select_key = format!("notify-account-{index}");
    let select_label = format!("Notify about, {}", account.name);
    let value = account_notify_label(state.account_scope(&account.address), state.notify_scope);
    row()
        .key(format!("settings-notify-account-{index}"))
        .w_full()
        .min_h(64.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S3)
        .center_y()
        .child(primitives::avatar(
            p,
            initials(&account.name),
            account.tone,
            32.0,
            scale,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(account.name.clone())
                        .font(typography::style_weight("text-heading", 500.0, scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    text(account.address.clone())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle())
                        .truncate(),
                ),
        )
        .child(select_button::<S>(
            p,
            &select_key,
            &select_label,
            &value,
            240.0,
            SettingsAction::CycleAccountNotify(account.address.clone()),
            scale,
        ))
}

fn notifications_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    accounts: &[AccountSummary],
    scale: f32,
) -> Vec<El> {
    let demo;
    let accounts: &[AccountSummary] = if accounts.is_empty() && state.demo {
        demo = demo_accounts();
        demo.as_slice()
    } else {
        accounts
    };
    let system_row = row()
        .key("settings-row-system-notifications")
        .w_full()
        .min_h(64.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S3)
        .center_y()
        .child(icons::icon("alert", 15.0, p.warning()))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(strings::SYSTEM_NOTIFICATIONS.to_owned())
                        .font(typography::style_weight("text-heading", 500.0, scale))
                        .color(p.fg()),
                )
                .child(
                    text(strings::SYSTEM_NOTIFICATIONS_DESC.to_owned())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                ),
        );
    let scope_select = select_button::<S>(
        p,
        "notify-scope",
        strings::SCOPE,
        notify_scope_label(state.notify_scope),
        240.0,
        SettingsAction::SetNotifyScope(next_notify_scope(state.notify_scope)),
        scale,
    );
    let account_rows: Vec<El> = accounts
        .iter()
        .enumerate()
        .map(|(index, account)| {
            notification_account_row::<S>(p, state, index, account, scale)
        })
        .collect();
    let booking_email_desc = format!(
        "{} {}",
        strings::BOOKING_NOTIFY_EMAIL_DESC,
        strings::BOOKING_NOTIFY_EMAIL_NOTE
    );
    let mut sections = vec![
        group(
            p,
            "system",
            strings::GROUP_SYSTEM,
            None,
            vec![system_row],
            scale,
        ),
        group(
            p,
            "mail",
            strings::GROUP_MAIL,
            None,
            vec![setting_row(
                p,
                "notify-scope",
                strings::SCOPE,
                notify_scope_description(state.notify_scope),
                scope_select,
                scale,
            )],
            scale,
        ),
    ];
    if accounts.len() > 1 {
        sections.push(group(
            p,
            "by-account",
            strings::GROUP_BY_ACCOUNT,
            Some(strings::BY_ACCOUNT_SUBTITLE),
            account_rows,
            scale,
        ));
    }
    sections.push(group(
        p,
        "booking",
        strings::GROUP_BOOKING,
        None,
        vec![
            toggle_row::<S>(
                p,
                "booking-notify",
                strings::BOOKING_NOTIFY,
                strings::BOOKING_NOTIFY_DESC,
                state.booking_notify,
                SettingsAction::SetBookingNotify(!state.booking_notify),
                scale,
            ),
            toggle_row::<S>(
                p,
                "booking-notify-email",
                strings::BOOKING_NOTIFY_EMAIL,
                &booking_email_desc,
                state.booking_notify_email,
                SettingsAction::SetBookingNotifyEmail(!state.booking_notify_email),
                scale,
            ),
        ],
        scale,
    ));
    sections
}

fn booking_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let booking_email_desc = format!(
        "{} {}",
        strings::BOOKING_NOTIFY_EMAIL_DESC,
        strings::BOOKING_NOTIFY_EMAIL_NOTE
    );
    vec![group(
        p,
        "booking",
        strings::GROUP_BOOKING,
        None,
        vec![
            toggle_row::<S>(
                p,
                "booking-notify",
                strings::BOOKING_NOTIFY,
                strings::BOOKING_NOTIFY_DESC,
                state.booking_notify,
                SettingsAction::SetBookingNotify(!state.booking_notify),
                scale,
            ),
            toggle_row::<S>(
                p,
                "booking-notify-email",
                strings::BOOKING_NOTIFY_EMAIL,
                &booking_email_desc,
                state.booking_notify_email,
                SettingsAction::SetBookingNotifyEmail(!state.booking_notify_email),
                scale,
            ),
        ],
        scale,
    )]
}

fn ai_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    live: Option<(String, String, bool)>,
    scale: f32,
) -> Vec<El> {
    let access = segmented::<S>(
        p,
        "agent-access",
        strings::AGENT_ACCESS,
        &[
            (
                "off",
                strings::AGENT_OFF,
                state.agent_access == AgentAccess::Off,
                SettingsAction::SetAgentAccess(AgentAccess::Off),
            ),
            (
                "read-only",
                strings::AGENT_READ_ONLY,
                state.agent_access == AgentAccess::ReadOnly,
                SettingsAction::SetAgentAccess(AgentAccess::ReadOnly),
            ),
            (
                "read-write",
                strings::AGENT_READ_WRITE,
                state.agent_access == AgentAccess::ReadWrite,
                SettingsAction::SetAgentAccess(AgentAccess::ReadWrite),
            ),
        ],
        scale,
    );
    let (access_tone, access_label) = match state.agent_access {
        AgentAccess::Off => (BadgeTone::Neutral, strings::AGENT_OFF),
        AgentAccess::ReadOnly => (BadgeTone::Success, strings::AGENT_READ_ONLY),
        AgentAccess::ReadWrite => (BadgeTone::Warning, strings::AGENT_READ_WRITE),
    };
    let configured = state.agent_backend.trim();
    let (backend_tone, backend_label, backend_desc) = match live {
        Some((name, label, connected)) => (
            if connected { BadgeTone::Success } else { BadgeTone::Outline },
            label,
            name,
        ),
        None if configured.is_empty() => (
            BadgeTone::Outline,
            strings::AI_BACKEND_NOT_CONNECTED.to_owned(),
            strings::AI_BACKEND_NONE.to_owned(),
        ),
        None => (
            BadgeTone::Success,
            strings::AI_BACKEND_CONNECTED.to_owned(),
            configured.to_owned(),
        ),
    };
    let backend_control = row()
        .gap(metrics::space::S2)
        .center_y()
        .child(primitives::badge(p, backend_label, backend_tone, scale))
        .child(
            primitives::button_with_icon::<S>(
                p,
                "chevron-right",
                "Open AI and Agents",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                handler::<S>(SettingsAction::OpenAiAgents),
            )
            .key("settings-open-ai-agents"),
        );
    vec![
        group(
            p,
            "agent-access",
            strings::GROUP_AGENT_ACCESS,
            None,
            vec![
                setting_row(
                    p,
                    "agent-access",
                    strings::AGENT_ACCESS,
                    strings::AGENT_ACCESS_DESC,
                    access,
                    scale,
                ),
                setting_row(
                    p,
                    "agent-access-current",
                    strings::ROW_CURRENT_ACCESS,
                    state.agent_access.description(),
                    primitives::badge(p, access_label, access_tone, scale),
                    scale,
                ),
            ],
            scale,
        ),
        group(
            p,
            "backend",
            strings::GROUP_BACKEND,
            None,
            vec![setting_row(
                p,
                "agent-backend",
                strings::ROW_AI_BACKEND,
                &backend_desc,
                backend_control,
                scale,
            )],
            scale,
        ),
    ]
}

fn advanced_section<S: SettingsHost + 'static>(
    p: &Palette,
    state: &SettingsState,
    scale: f32,
) -> Vec<El> {
    let prepared = segmented::<S>(
        p,
        "prepared-pages",
        strings::PREPARED_PAGES,
        &[
            (
                "off",
                strings::PREPARED_OFF,
                state.prepared_pages == 0,
                SettingsAction::SetPreparedPages(0),
            ),
            (
                "two",
                strings::PREPARED_2,
                state.prepared_pages == 2,
                SettingsAction::SetPreparedPages(2),
            ),
            (
                "four",
                strings::PREPARED_4,
                state.prepared_pages == 4,
                SettingsAction::SetPreparedPages(4),
            ),
        ],
        scale,
    );
    let editor_status = validate_editor_command(&state.editor_command_input.text);
    let editor_status_message = editor_status.message();
    let editor_invalid = editor_status.is_invalid();
    let status_icon = match &editor_status {
        EditorCommandStatus::Invalid { .. } => "alert",
        EditorCommandStatus::Environment => "info",
        EditorCommandStatus::Valid { .. } => "check",
    };
    let status_color = if editor_invalid {
        p.danger()
    } else {
        p.fg_muted()
    };
    let editor_field = bounded_field::<S>(
        p,
        &state.editor_command_input,
        "settings-editor-command",
        strings::EDITOR_COMMAND,
        EDITOR_ENV_PLACEHOLDER,
        scale,
        300.0,
        editor_invalid,
        |st: &mut S| &mut st.settings_mut().editor_command_input,
        |st: &mut S| {
            let value = st.settings().editor_command_input.text.clone();
            let outcome = st.settings_mut().apply(SettingsAction::SetEditorCommand(value));
            st.settings_applied(outcome);
        },
        |st: &mut S| {
            let value = st.settings().editor_command_input.text.trim().to_owned();
            let outcome = st.settings_mut().apply(SettingsAction::SetEditorCommand(value));
            st.settings_applied(outcome);
        },
    );
    let editor_status_row = row()
        .key("editor-command-status")
        .w_full()
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .role(a11y::STATUS)
        .label(editor_status_message.clone())
        .child(icons::icon(status_icon, 14.0, status_color))
        .child(
            text(editor_status_message)
                .font(typography::style("text-caption", scale))
                .color(status_color)
                .wrap()
                .grow(1.0),
        );
    let mut editor_rows = vec![toggle_row::<S>(
        p,
        "own-editor",
        strings::OWN_EDITOR,
        strings::OWN_EDITOR_DESC,
        state.own_editor,
        SettingsAction::SetOwnEditor(!state.own_editor),
        scale,
    )];
    if state.own_editor {
        editor_rows.push(setting_row(
            p,
            "editor-command",
            strings::EDITOR_COMMAND,
            strings::EDITOR_COMMAND_DESC,
            editor_field,
            scale,
        ));
        editor_rows.push(editor_status_row);
        editor_rows.push(toggle_row::<S>(
            p,
            "editor-every-message",
            strings::EDITOR_EVERY_MESSAGE,
            strings::EDITOR_EVERY_MESSAGE_DESC,
            state.editor_every_message,
            SettingsAction::SetEditorEveryMessage(!state.editor_every_message),
            scale,
        ));
    }
    vec![
        group(
            p,
            "messages",
            strings::GROUP_MESSAGES,
            None,
            vec![setting_row(
                p,
                "prepared-pages",
                strings::PREPARED_PAGES,
                strings::PREPARED_PAGES_DESC,
                prepared,
                scale,
            )],
            scale,
        ),
        group(
            p,
            "search",
            strings::GROUP_SEARCH,
            None,
            vec![toggle_row::<S>(
                p,
                "search-server",
                strings::SEARCH_SERVER,
                strings::SEARCH_SERVER_DESC,
                state.search_on_server,
                SettingsAction::SetSearchOnServer(!state.search_on_server),
                scale,
            )],
            scale,
        ),
        group(
            p,
            "text-editor",
            strings::GROUP_TEXT_EDITOR,
            None,
            editor_rows,
            scale,
        ),
    ]
}

fn about_section(p: &Palette, state: &SettingsState, scale: f32) -> Vec<El> {
    vec![group(
        p,
        "version",
        strings::GROUP_VERSION,
        None,
        vec![
            info_row(p, "version", strings::ROW_VERSION, &state.about.version, scale),
            info_row(p, "app-id", strings::ROW_APP_ID, &state.about.app_id, scale),
            info_row(
                p,
                "profile",
                strings::ROW_PROFILE,
                &state.about.profile,
                scale,
            ),
            info_row(
                p,
                "license",
                strings::ROW_LICENSE,
                &state.about.license,
                scale,
            ),
        ],
        scale,
    )]
}

fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().unwrap_or("?");
    let last = words.next_back().unwrap_or("");
    let mut out = String::new();
    if let Some(ch) = first.chars().next() {
        out.extend(ch.to_uppercase());
    }
    if let Some(ch) = last.chars().next() {
        out.extend(ch.to_uppercase());
    }
    if out.is_empty() {
        "?".to_owned()
    } else {
        out
    }
}
