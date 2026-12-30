//! Phase 3 mail-reading shell: titlebar band, app rail, sidebar, list and reader.

use rune::{col, el, row, spacer, text, Color, ChromeInsets, Cursor, Cx, Drag, El, Phase};

use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, metrics, overlay, typography, Palette};

use crate::adapter::{AccountSummary, FolderItem};
use crate::account_mark;
use crate::mail;
use crate::state::{DialogKind, Screen, StartupStatus, State};
use crate::{accounts, attachments, booking_flow, calendar, commands, compose, keyboard, settings, signature_editor, theme_editor};

/// The content of the signature editor window.
pub fn signature_window_view(s: &State, _cx: &mut Cx<State>) -> El {
    let p = s.palette();
    signature_editor::view(
        s,
        signature_editor::SignatureEditorContext::new(p, s.text_scale),
    )
}

/// The content of a detached reader window.
pub fn reader_window_view(s: &State, cx: &mut Cx<State>) -> El {
    let p = s.palette();
    let width = mail::html::reader_window_content_width(cx.window_size().0);
    mail::reader_pane(s, p, width)
}

/// The content of a popped-out compose window.
pub fn compose_window_view(s: &State, _cx: &mut Cx<State>) -> El {
    let p = s.palette();
    let account = s.compose_account();
    let tone = account.tone as usize;
    let senders: Vec<compose::ComposeSender> = s
        .adapter
        .accounts()
        .into_iter()
        .map(|entry| compose::ComposeSender {
            account: entry.id,
            name: entry.name,
            address: entry.address,
            tone: entry.tone as usize,
        })
        .collect();
    compose::view(
        s,
        compose::ComposeContext::new(
            p,
            s.text_scale,
            &account.name,
            &account.address,
            tone,
        )
        .with_senders(&senders),
    )
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let p = s.palette();
    if !matches!(s.startup, StartupStatus::Ready) {
        return startup_screen(s, p);
    }
    let islands = p.is_islands();
    let frame_gap = if islands { 6.0 } else { 0.0 };
    let frame_pad = if islands { 6.0 } else { 0.0 };
    let insets = cx.chrome_insets();

    let _ = insets;
    let (window_width, _) = cx.window_size();
    let reader_width = mail::html::reader_content_width(
        window_width,
        islands,
        s.sidebar_open,
        s.sidebar_width,
        s.list_width,
        s.reader_full,
    );
    let mut root = col()
        .key("mailbox-root")
        .w_full()
        .h_full()
        .fill(if islands { p.chrome() } else { p.canvas() });

    let mut content = row()
        .key("shell-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(frame_gap)
        .px(frame_pad)
        .pb(frame_pad)
        .child(rail(s, p));
    match s.screen {
        Screen::Mail => {
            if s.reader_full {
                content = content.child(mail::reader_pane(s, p, reader_width));
            } else {
                if s.sidebar_open {
                    content = content
                        .child(sidebar(s, p, s.sidebar_width))
                        .child(resize_handle(
                            "sidebar-resizer",
                            "Resize sidebar",
                            p,
                            frame_gap,
                            |state| state.sidebar_width,
                            |state, width| state.sidebar_width = width,
                            208.0,
                            400.0,
                        ));
                }
                content = content
                    .child(mail::list_pane_with_width(
                        s,
                        p,
                        s.list_width,
                        320.0,
                    ))
                    .child(resize_handle(
                        "list-resizer",
                        "Resize message list",
                        p,
                        frame_gap,
                        |state| state.list_width,
                        |state, width| state.list_width = width,
                        372.0,
                        600.0,
                    ))
                    .child(mail::reader_pane(s, p, reader_width));
            }
        }
        Screen::Settings => {
            let settings_accounts: Vec<settings::AccountSummary> = s
                .adapter
                .accounts()
                .into_iter()
                .map(|account| {
                    settings::AccountSummary::new(
                        account.name,
                        account.address,
                        account.tone as usize,
                    )
                    .with_icon(account.icon)
                    .with_id(account.id)
                })
                .collect();
            content = content.child(
                settings::view(
                    s,
                    settings::SettingsContext::new(p, s.text_scale)
                        .with_loading(matches!(s.startup, StartupStatus::Opening))
                        .with_accounts(&settings_accounts),
                )
                .grow(1.0),
            );
        }
        Screen::Calendar => {
            content = content.child(
                calendar::view(
                    s,
                    calendar::CalendarContext::new(p.clone(), s.text_scale),
                )
                .grow(1.0),
            );
        }
        Screen::Accounts => {
            let ctx = settings::SettingsContext::new(p, s.text_scale);
            let body = accounts::view(s, accounts::AccountsContext::new(p, s.text_scale));
            content = content.child(settings::frame_with_body(
                s,
                ctx,
                settings::Section::Accounts,
                body,
            ));
        }
        Screen::Themes => {
            if s.reader_full {
                content = content.child(mail::reader_pane(s, p, reader_width));
            } else {
                if s.sidebar_open {
                    content = content.child(sidebar(s, p, s.sidebar_width));
                }
                content = content.child(mail::list_pane_flex(s, p, 280.0));
            }
            content = content.child(theme_editor::panel_view(
                s,
                theme_editor::ThemeEditorContext::new(p, s.text_scale),
            ));
        }
        Screen::BookingFlow => {
            content = content.child(
                booking_flow::view(
                    s,
                    booking_flow::BookingFlowContext::new(p, s.text_scale),
                )
                .grow(1.0),
            );
        }
        Screen::Keyboard => {
            let ctx = settings::SettingsContext::new(p, s.text_scale);
            let body = keyboard::view(s, keyboard::KeyboardContext::new(p, s.text_scale));
            content = content.child(settings::frame_with_body(
                s,
                ctx,
                settings::Section::Keyboard,
                body,
            ));
        }
    }
    root = root.child(content);

    if let Some(toast) = &s.toast {
        let mut row_el = row()
            .key("toast")
            .px(metrics::space::S4)
            .h(40.0)
            .gap(metrics::space::S3)
            .center_y()
            .radius(metrics::radius::LG)
            .fill(p.surface_raised())
            .border(1.0, p.line_strong())
            .role(a11y::STATUS)
            .label(toast.text.clone())
            .child(
                text(toast.text.clone())
                    .font(typography::style("text-control", s.text_scale))
                    .color(p.fg()),
            )
            .child(
                primitives::icon_button(
                    p,
                    "x",
                    "Dismiss",
                    false,
                    ButtonSize::Sm,
                    |state: &mut State| state.dismiss_toast(),
                )
                .key("toast-close"),
            );
        if toast.undo {
            row_el = row_el.child(
                primitives::button(
                    p,
                    "Undo",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |state: &mut State| state.undo_last_action(),
                )
                .key("toast-undo"),
            );
        }
        root = root.child(
            col()
                .key("toast-layer")
                .pin(Some(0.0), None, Some(0.0), Some(24.0))
                .items_center()
                .child(row_el),
        );
    }

    if let Some(dialog) = overlay_for(s, p) {
        root = root.child(dialog);
    }
    if let Some(confirm) = mail::links::confirmation_overlay(
        p,
        s.text_scale,
        &s.link_confirm,
        |state: &mut State| {
            if let Some(url) = state.link_confirm.confirm() {
                state.pending_open_urls.push(url);
            }
        },
        |state: &mut State| state.link_confirm.cancel(),
    ) {
        root = root.child(confirm);
    }
    if let Some(source) = mail::source_overlay(s, p) {
        root = root.child(source);
    }
    if let Some(menu) = action_overlay(s, p) {
        root = root.child(menu);
    }
    if s.attachments.preview.open {
        root = root.child(attachments::view(
            s,
            attachments::AttachmentContext::new(p, s.text_scale),
        ));
    }
    if let Some(overlay) = commands::overlays(s) {
        root = root.child(overlay);
    }
    root
}

fn startup_screen(s: &State, p: &Palette) -> El {
    let (title, body, detail) = match &s.startup {
        StartupStatus::Opening => (
            "Opening your mail".to_string(),
            "Mailbox is opening the local mail store.".to_string(),
            String::new(),
        ),
        StartupStatus::Failed(failure) => (
            "Mailbox could not open your mail".to_string(),
            match failure.problem {
                mailbox_app_core::service::Problem::Corrupt => {
                    "The mail store is damaged. Keep the files and restore a backup.".to_string()
                }
                mailbox_app_core::service::Problem::TooNew => {
                    "A newer Mailbox wrote this profile. Update Mailbox to open it.".to_string()
                }
                mailbox_app_core::service::Problem::MigrationFailed => {
                    "The mail store update did not finish. Your files are unchanged.".to_string()
                }
                mailbox_app_core::service::Problem::Locked => {
                    "Another Mailbox is using this profile. Close it and try again.".to_string()
                }
                mailbox_app_core::service::Problem::Other => {
                    "Mailbox could not read the profile folder. Check the folder and try again."
                        .to_string()
                }
            },
            format!(
                "{}: {}",
                failure.file.display(),
                failure.detail
            ),
        ),
        StartupStatus::Ready => (String::new(), String::new(), String::new()),
    };
    let mut card = col()
        .key("startup-problem")
        .w(560.0)
        .max_w(560.0)
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .child(
            text(title)
                .font(typography::style("text-title", s.text_scale))
                .color(p.fg()),
        )
        .child(
            text(body)
                .font(typography::style("text-body", s.text_scale))
                .color(p.fg_muted())
                .wrap(),
        );
    if !detail.is_empty() {
        card = card.child(
            text(detail)
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    }
    if matches!(s.startup, StartupStatus::Opening) {
        card = card.child(
            text("This takes a moment.".to_string())
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        );
    } else {
        card = card.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .justify_end()
                .child(primitives::button(
                    p,
                    "Try again",
                    ButtonVariant::Primary,
                    ButtonSize::Md,
                    |state: &mut State| state.retry_startup(),
                )),
        );
    }
    col()
        .key("mailbox-root")
        .w_full()
        .h_full()
        .center()
        .fill(p.canvas())
        .child(primitives::card(p).padding(0.0).child(card))
}

fn titlebar(s: &State, p: &Palette, insets: ChromeInsets) -> El {
    let leading = insets.leading.max(metrics::space::S3);
    let trailing = insets.trailing.max(metrics::space::S3);
    let mut titlebar = row()
        .key("titlebar")
        .w_full()
        .h(metrics::TITLEBAR_HEIGHT)
        .pl(leading)
        .pr(trailing)
        .gap(metrics::space::S2)
        .center_y()
        .fill(if p.is_islands() {
            p.chrome()
        } else {
            p.nav_ground()
        })
        .window_drag()
        .child(
            text("Mailbox")
                .key("titlebar-title")
                .font(typography::style("text-heading", s.text_scale))
                .color(p.fg()),
        )
        .child(spacer());
    if s.screen != Screen::Mail {
        titlebar = titlebar.child(
            primitives::button_with_icon(
                p,
                "chevron-left",
                "Back to Mail".to_string(),
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut State| state.screen = Screen::Mail,
            )
            .description("Return to the mail reading screen")
            .key("titlebar-back"),
        );
    }
    titlebar
        .child(
            primitives::button_with_icon(
                p,
                "sliders",
                format!("Layout: {}", s.layout.as_str()),
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut State| state.cycle_layout(),
            )
            .description("Cycle layout: classic, islands, inverted")
            .key("titlebar-layout"),
        )
        .child(
            primitives::button_with_icon(
                p,
                "eye",
                format!("Theme: {}", if s.dark { "Dark" } else { "Light" }),
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut State| state.toggle_theme(),
            )
            .description("Switch between Dark and Light")
            .key("titlebar-theme"),
        )
}

fn account_disc(p: &Palette, letter: &str, tone: usize) -> El {
    el()
        .size(28.0, 28.0)
        .radius(14.0)
        .center()
        .fill(p.account(tone))
        .child(
            text(letter.to_string())
                .font(typography::style("text-label-sm", 1.0))
                .color(Color::WHITE),
        )
}

fn rail_all_accounts_button(p: &Palette, active: bool) -> El {
    let mut button = el()
        .key("rail-all-accounts")
        .size(40.0, 40.0)
        .radius(metrics::radius::MD)
        .center()
        .role(a11y::BUTTON)
        .label("All accounts")
        .description("Show every account in one inbox")
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(|state: &mut State| state.show_all_accounts())
        .child(
            el()
                .size(28.0, 28.0)
                .radius(14.0)
                .center()
                .fill(p.nav_selected())
                .border(1.0, p.line_strong())
                .child(icons::icon("layers", 15.0, p.fg())),
        );
    if active {
        button = button.border(2.0, p.fg_subtle());
    }
    button
}

fn rail_account_button(p: &Palette, account: &AccountSummary, active: bool) -> El {
    let id = account.id;
    let mut button = el()
        .key(format!("rail-account-{id}"))
        .size(40.0, 40.0)
        .radius(20.0)
        .center()
        .role(a11y::BUTTON)
        .label(if active {
            format!("{}, current", account.name)
        } else {
            format!("{} account", account.name)
        })
        .description(account.address.clone())
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(move |state: &mut State| state.select_account(id))
        .child(account_mark::for_summary(p, account, 28.0));
    if active {
        button = button.border(2.0, p.fg());
    }
    button
}

fn rail(s: &State, p: &Palette) -> El {
    let mut rail = col()
        .key("rail")
        .w(metrics::size::RAIL_WIDTH)
        .h_full()
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .items_center()
        .fill(p.nav_ground())
        .role(a11y::TOOLBAR)
        .label("Apps and accounts");
    if !p.is_islands() {
        rail = rail.border_sides([0.0, 1.0, 0.0, 0.0], p.line());
    }

    rail = rail
        .child(
            primitives::rail_button(
                p,
                "mail",
                "Mail",
                s.screen == Screen::Mail,
                |state: &mut State| state.show_all_accounts(),
            ),
        )
        .child(
            primitives::rail_button(
                p,
                "calendar",
                "Calendar",
                s.screen == Screen::Calendar,
                |state: &mut State| state.screen = Screen::Calendar,
            ),
        );
    let accounts = s.adapter.accounts();
    if !accounts.is_empty() {
        rail = rail.child(
            el()
                .w(24.0)
                .h(1.0)
                .pt(2.0)
                .pb(2.0)
                .fill(if p.is_islands() { p.nav_selected() } else { p.line() }),
        );
    }
    rail = rail.child(rail_all_accounts_button(
        p,
        s.account_filter.is_none() && s.screen == Screen::Mail,
    ));
    for account in accounts {
        rail = rail.child(rail_account_button(
            p,
            &account,
            s.account_filter == Some(account.id) && s.screen == Screen::Mail,
        ));
    }
    rail = rail
        .child(spacer())
        .child(
            primitives::rail_button(
                p,
                "more",
                "More",
                false,
                |state: &mut State| state.open_dialog(DialogKind::About),
            ),
        )
        .child(
            primitives::rail_button(
                p,
                "settings",
                "Settings",
                s.screen == Screen::Settings,
                |state: &mut State| state.screen = Screen::Settings,
            ),
        )
        .child(
            primitives::rail_button(
                p,
                "sidebar",
                "Toggle sidebar",
                s.sidebar_open && s.screen == Screen::Mail,
                |state: &mut State| state.toggle_sidebar(),
            ),
        );
    rail
}

fn resize_handle(
    key: &'static str,
    label: &'static str,
    p: &Palette,
    gap: f32,
    get: fn(&State) -> f32,
    set: fn(&mut State, f32),
    min: f32,
    max: f32,
) -> El {
    let mut handle = el()
        .key(key)
        .w(6.0)
        .h_full();
    if gap > 0.0 {
        handle = handle.ml(-gap).mr(-gap);
    }
    handle
        .hit()
        .cursor(Cursor::ResizeColumn)
        .role(a11y::SEPARATOR)
        .label(label)
        .hover_fill(p.line_strong())
        .press_fill(p.accent_solid())
        .on_drag(move |state: &mut State, d: &mut Drag, _tx| match d.phase {
            Phase::Down => {
                d.data = get(state);
            }
            Phase::Move => {
                let width = (d.data + d.dx).clamp(min, max);
                set(state, width);
            }
            Phase::Up => {
                let width = if d.cancelled() {
                    d.data
                } else {
                    (d.data + d.dx).clamp(min, max)
                };
                set(state, width);
                state.persist_window_layout();
            }
        })
}

fn sidebar(s: &State, p: &Palette, width: f32) -> El {
    let mut bar = col()
        .key("sidebar")
        .w(width.clamp(208.0, 400.0))
        .h_full()
        .py(metrics::space::S3)
        .px(metrics::space::S2)
        .gap(metrics::space::S1)
        .fill(p.nav_ground())
        .role(a11y::NAVIGATION)
        .label("Mailboxes");
    if !p.is_islands() {
        bar = bar.border_sides([0.0, 1.0, 0.0, 0.0], p.line());
    }

    let accounts = s.adapter.accounts();
    let selected_account = s
        .account_filter
        .and_then(|id| accounts.iter().find(|account| account.id == id));
    let header_title = match selected_account {
        Some(account) => account.name.clone(),
        None => "All accounts".to_string(),
    };
    let header_detail = match selected_account {
        Some(account) => account.address.clone(),
        None => accounts
            .iter()
            .map(|account| account.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    };
    let header_text = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(header_title)
                .font(typography::style("text-subtitle", s.text_scale))
                .color(p.fg())
                .truncate(),
        )
        .child(
            text(header_detail)
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle())
                .truncate(),
        );
    let mut header = row()
        .w_full()
        .px(metrics::space::S2)
        .pb(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y();
    if let Some(account) = selected_account {
        header = header.child(account_mark::for_summary(p, account, 20.0).key("sidebar-header-mark"));
    }
    header = header
        .child(header_text.key("sidebar-header-text"))
        .child(
            primitives::icon_button(
                p,
                "sidebar",
                "Collapse sidebar",
                false,
                ButtonSize::Sm,
                |state: &mut State| state.toggle_sidebar(),
            ),
        );
    bar = bar.child(header);
    bar = bar.child(
        primitives::button_with_icon(
            p,
            "pencil",
            "Compose",
            ButtonVariant::Primary,
            ButtonSize::Md,
            |state: &mut State| state.open_dialog(DialogKind::Compose),
        )
        .key("compose-button")
        .w_full()
        .h(32.0),
    );

    let mut body = col().w_full().gap(1.0).py(metrics::space::S1);
    if let Some(_selected) = selected_account {
        let folders = s.folder_list();
        for item in folders.iter().filter(|item| !is_custom_folder(item)) {
            body = body.child(folder_row(s, p, item, 10.0));
        }
        let custom: Vec<&FolderItem> = folders.iter().filter(|item| is_custom_folder(item)).collect();
        if !custom.is_empty() {
            body = body.child(folder_section_label(p, s.text_scale));
            for item in custom {
                let depth = folder_depth(item).min(2);
                let padding = [10.0, 30.0, 50.0][depth];
                body = body.child(folder_row(s, p, item, padding));
            }
        }
    } else {
        let folders = s.folder_list();
        for item in folders.iter().filter(|item| {
            matches!(
                item.id.as_str(),
                "inbox" | "starred" | "sent" | "drafts" | "outbox" | "scheduled"
            )
        }) {
            body = body.child(folder_row(s, p, item, 10.0));
        }

        let mut groups: Vec<(AccountSummary, Vec<FolderItem>)> = Vec::new();
        for account in &accounts {
            let custom: Vec<FolderItem> = s
                .adapter
                .folders_for(Some(account.id))
                .into_iter()
                .filter(is_custom_folder)
                .collect();
            if !custom.is_empty() {
                groups.push((account.clone(), custom));
            }
        }
        if !groups.is_empty() {
            body = body.child(folder_section_label(p, s.text_scale));
            for (account, custom) in groups {
                let id = account.id;
                let open = s.account_group_open(id);
                let count: usize = custom.iter().filter_map(|item| item.count).sum();
                let label = if !open && count > 0 {
                    format!("{}, {count} unread", account.name)
                } else {
                    account.name.clone()
                };
                let mut head = row()
                    .key(format!("sidebar-account-{id}"))
                    .w_full()
                    .h(28.0)
                    .pl(10.0)
                    .pr(10.0)
                    .gap(10.0)
                    .radius(metrics::radius::MD)
                    .center_y()
                    .role(a11y::BUTTON)
                    .label(label)
                    .checked(open)
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.nav_hover())
                    .press_fill(p.nav_pressed())
                    .on_press(move |state: &mut State| state.toggle_account_group(id))
                    .child(account_mark::for_summary(p, &account, 15.0))
                    .child(
                        text(account.name.clone())
                            .font(typography::style("text-label", s.text_scale))
                            .color(p.fg_muted())
                            .truncate()
                            .grow(1.0),
                    )
                    .child(icons::icon(
                        if open { "chevron-down" } else { "chevron-right" },
                        12.0,
                        p.fg_subtle(),
                    ));
                if !open && count > 0 {
                    head = head.child(
                        text(count.to_string())
                            .font(typography::style("text-caption", s.text_scale))
                            .color(p.fg_subtle()),
                    );
                }
                body = body.child(head);
                if open {
                    for item in &custom {
                        let depth = folder_depth(item).min(2);
                        let padding = 22.0 + 24.0 * depth as f32;
                        body = body.child(folder_row(s, p, item, padding));
                    }
                }
            }
        }
    }
    bar = bar.child(
        mailbox_ui_rune::lists::vertical_scroll()
            .key("sidebar-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(body),
    );
    bar
}

fn is_custom_folder(item: &FolderItem) -> bool {
    item.id.starts_with("folder:")
}

fn folder_depth(item: &FolderItem) -> usize {
    if is_custom_folder(item) {
        item.name.matches('/').count()
    } else {
        0
    }
}

fn folder_section_label(p: &Palette, scale: f32) -> El {
    row()
        .key("sidebar-folders-label")
        .w_full()
        .px(10.0)
        .pt(14.0)
        .pb(4.0)
        .child(
            text("Folders".to_string())
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
}

fn folder_display_name(s: &State, item: &FolderItem) -> String {
    if item.id == "inbox" && s.account_filter.is_some() {
        "Inbox".to_string()
    } else if is_custom_folder(item) {
        item.name
            .rsplit('/')
            .next()
            .unwrap_or(item.name.as_str())
            .to_string()
    } else {
        item.name.clone()
    }
}

fn folder_display_count(s: &State, item: &FolderItem) -> Option<usize> {
    let count = match item.id.as_str() {
        "outbox" | "scheduled" => item.count,
        "inbox" => match s.sidebar_counts {
            settings::SidebarCounts::New => item.new,
            settings::SidebarCounts::Unread => item.count,
        },
        id if is_custom_folder(item) && s.sidebar_counts == settings::SidebarCounts::Unread => {
            let _ = id;
            item.count
        }
        _ => None,
    };
    count.filter(|count| *count > 0)
}

fn folder_count_phrase(s: &State, item: &FolderItem, count: usize) -> String {
    match item.id.as_str() {
        "outbox" => format!("{count} waiting"),
        "scheduled" => format!("{count} scheduled"),
        _ => match s.sidebar_counts {
            settings::SidebarCounts::New => format!("{count} new"),
            settings::SidebarCounts::Unread => format!("{count} unread"),
        },
    }
}

fn folder_row(s: &State, p: &Palette, item: &FolderItem, padding: f32) -> El {
    let active = s.folder == item.id;
    let fg = if active { p.fg() } else { p.fg_muted() };
    let display_name = folder_display_name(s, item);
    let id = item.id.clone();
    let count = folder_display_count(s, item);
    let label = format!(
        "{}{}{}",
        display_name,
        match count {
            Some(count) => format!(", {}", folder_count_phrase(s, item, count)),
            None => String::new(),
        },
        if active { ", current" } else { "" }
    );
    let mut row_el = row()
        .key(format!("folder-{}", item.id))
        .w_full()
        .h(30.0)
        .pl(padding)
        .pr(10.0)
        .gap(10.0)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::BUTTON)
        .label(label)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(if active {
            p.nav_selected()
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(move |state: &mut State| state.open_folder(&id))
        .child(icons::icon(&item.icon, 15.0, fg))
        .child(
            text(display_name.to_string())
                .key(format!("folder-label-{}", item.id))
                .font(typography::style("text-control", s.text_scale))
                .color(fg)
                .truncate()
                .grow(1.0),
        );
    if let Some(count) = count {
        row_el = row_el.child(
            text(count.to_string())
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        );
    }
    row_el
}

fn overlay_for(s: &State, p: &Palette) -> Option<El> {
    match s.dialog {
        Some(DialogKind::About) => {
            let message = format!(
                "Mailbox Rune alpha, Phase 3 mail-reading shell.\nApp ID: {}\nProfile folder: {}",
                mailbox_core::profile::APP_ID,
                mailbox_core::profile::home().display()
            );
            Some(overlay::scrim(
                p,
                overlay::notice_dialog(
                    p,
                    "about-dialog",
                    "About Mailbox",
                    &message,
                    "Close",
                    |state: &mut State| state.close_dialog(),
                ),
            ))
        }
        Some(DialogKind::ExportOptions) => Some(
            overlay::scrim(p, backup_export_dialog(s, p)).key("backup-export-scrim"),
        ),
        Some(DialogKind::ViewOptions) => Some(overlay::scrim(
            p,
            view_options_dialog(s, p),
        )),
        Some(DialogKind::Compose) => {
            let account = s.compose_account();
            let tone = account.tone as usize;
            let senders: Vec<compose::ComposeSender> = s
                .adapter
                .accounts()
                .into_iter()
                .map(|entry| compose::ComposeSender {
                    account: entry.id,
                    name: entry.name,
                    address: entry.address,
                    tone: entry.tone as usize,
                })
                .collect();
            Some(compose::view(
                s,
                compose::ComposeContext::new(
                    p,
                    s.text_scale,
                    &account.name,
                    &account.address,
                    tone,
                )
                .with_senders(&senders),
            ))
        }
        _ if s.backup_locked_path.is_some() => Some(backup_password_overlay(s, p)),
        None => None,
    }
}

fn backup_password_overlay(s: &State, p: &Palette) -> El {
    let scale = s.text_scale;
    let mut content = col()
        .w_full()
        .gap(metrics::space::S4)
        .child(
            text("Open the Mailbox file".to_string())
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(
            text("This file is locked. Enter its password.".to_string())
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    if let Some(error) = &s.backup_password_error {
        content = content.child(
            text(error.clone())
                .font(typography::style("text-caption", scale))
                .color(p.danger()),
        );
    }
    let input = rune::text_input(&s.backup_password, typography::style("text-control", scale))
        .key("backup-password-input")
        .label("File password")
        .role(a11y::TEXTBOX)
        .single_line()
        .w_full()
        .color(p.fg())
        .placeholder("Password", p.fg_subtle())
        .on_edit(|state: &mut State| &mut state.backup_password)
        .on_submit(|state: &mut State, _| state.confirm_backup_password());
    content = content.child(input).child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .justify_end()
            .child(
                primitives::button(
                    p,
                    "Cancel",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut State| state.cancel_backup_password(),
                )
                .key("backup-password-cancel"),
            )
            .child(
                primitives::button(
                    p,
                    "Open file",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |state: &mut State| state.confirm_backup_password(),
                )
                .key("backup-password-open"),
            ),
    );
    overlay::scrim(
        p,
        primitives::card(p)
            .key("backup-password")
            .w(420.0)
            .padding(metrics::space::S6)
            .role(a11y::DIALOG)
            .label("File password")
            .child(content),
    )
    .key("backup-password-scrim")
}

fn backup_export_dialog(s: &State, p: &Palette) -> El {
    let scale = s.text_scale;
    let has_selection = s.backup_export_has_selection();
    let mut content = col()
        .w_full()
        .gap(metrics::space::S4)
        .child(
            text("Export Mailbox data".to_string())
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(
            text("Choose what to include in the Mailbox file.".to_string())
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        )
        .child(backup_export_option(
            p,
            scale,
            "backup-export-accounts",
            "Accounts",
            "Account setup and folders.",
            s.backup_export_accounts,
            |state: &mut State| {
                state.backup_export_accounts = !state.backup_export_accounts;
                state.backup_export_error = None;
            },
        ))
        .child(backup_export_option(
            p,
            scale,
            "backup-export-settings",
            "Settings",
            "Preferences, snippets and themes.",
            s.backup_export_settings,
            |state: &mut State| {
                state.backup_export_settings = !state.backup_export_settings;
                state.backup_export_error = None;
            },
        ))
        .child(backup_export_option(
            p,
            scale,
            "backup-export-signins",
            "Sign-ins",
            "Saved account sign-in details.",
            s.backup_export_sign_ins,
            |state: &mut State| {
                state.backup_export_sign_ins = !state.backup_export_sign_ins;
                state.backup_export_error = None;
            },
        ));
    let password = rune::text_input(
        &s.backup_export_password,
        typography::style("text-control", scale),
    )
    .key("backup-export-password")
    .label("File password")
    .role(a11y::TEXTBOX)
    .single_line()
    .w_full()
    .color(p.fg())
    .placeholder("Optional password", p.fg_subtle())
    .on_edit(|state: &mut State| &mut state.backup_export_password)
    .on_submit(|state: &mut State, _| state.confirm_backup_export());
    content = content.child(
        col()
            .w_full()
            .gap(metrics::space::S2)
            .child(
                text("File password".to_string())
                    .font(typography::style("text-label", scale))
                    .color(p.fg()),
            )
            .child(
                text("Leave this empty to export the file without encryption.".to_string())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            )
            .child(password),
    );
    if !has_selection {
        content = content.child(
            text("Select at least one item to export.".to_string())
                .font(typography::style("text-caption", scale))
                .color(p.danger()),
        );
    } else if let Some(error) = &s.backup_export_error {
        content = content.child(
            text(error.clone())
                .font(typography::style("text-caption", scale))
                .color(p.danger()),
        );
    }
    let mut run = primitives::button(
        p,
        "Export",
        ButtonVariant::Primary,
        ButtonSize::Sm,
        |state: &mut State| state.confirm_backup_export(),
    )
    .key("backup-export-run");
    if !has_selection {
        run = run.disabled(true).opacity(0.55);
    }
    content = content.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .justify_end()
            .child(
                primitives::button(
                    p,
                    "Cancel",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut State| state.cancel_backup_export(),
                )
                .key("backup-export-cancel"),
            )
            .child(run),
    );
    primitives::card(p)
        .key("backup-export-dialog")
        .w(440.0)
        .padding(metrics::space::S6)
        .role(a11y::DIALOG)
        .label("Export Mailbox data")
        .modal(true, |state: &mut State| state.cancel_backup_export())
        .child(content)
}

fn backup_export_option(
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &'static str,
    description: &'static str,
    checked: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .w_full()
        .min_h(52.0)
        .px(metrics::space::S3)
        .py(metrics::space::S2)
        .gap(metrics::space::S3)
        .radius(metrics::radius::MD)
        .center_y()
        .role("checkbox")
        .label(label)
        .description(description)
        .checked(checked)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(move |state: &mut State| on_press(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(label.to_string())
                        .font(typography::style("text-control", scale))
                        .color(p.fg()),
                )
                .child(
                    text(description.to_string())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                )
                .a11y_hidden(),
        )
        .child(backup_export_check(p, checked).a11y_hidden())
}

fn backup_export_check(p: &Palette, checked: bool) -> El {
    let mut mark = el()
        .size(16.0, 16.0)
        .radius(metrics::radius::XS)
        .center()
        .fill(if checked {
            p.accent_solid()
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if checked {
                p.accent_solid()
            } else {
                p.line_strong()
            },
        );
    if checked {
        mark = mark.child(icons::icon("check", 11.0, p.fg_on_primary()));
    }
    mark
}

fn view_options_dialog(s: &State, p: &Palette) -> El {
    let mut card = primitives::card(p)
        .key("view-options")
        .w(420.0)
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .role(a11y::DIALOG)
        .label("View options");
    card = card.child(
        text("View options".to_string())
            .font(typography::style("text-subtitle", s.text_scale))
            .color(p.fg()),
    );
    let density_value = match s.density {
        crate::state::Density::Compact => "Compact",
        crate::state::Density::Comfortable => "Comfortable",
    };
    let density = view_option::<State>(
        p,
        s,
        "view-density",
        "Density",
        density_value.to_string(),
        |state: &mut State| {
            state.density = match state.density {
                crate::state::Density::Compact => crate::state::Density::Comfortable,
                crate::state::Density::Comfortable => crate::state::Density::Compact,
            };
        },
    );
    let previews = view_option::<State>(
        p,
        s,
        "view-previews",
        "Show previews",
        if s.show_previews { "On".into() } else { "Off".into() },
        |state: &mut State| state.show_previews = !state.show_previews,
    );
    let group = view_option::<State>(
        p,
        s,
        "view-group",
        "Group by",
        s.group_by.label().to_string(),
        |state: &mut State| {
            state.group_by = state.group_by.next();
            state.filter_changed();
        },
    );
    let only = view_option::<State>(
        p,
        s,
        "view-show-only",
        "Show only",
        s.show_only.label().to_string(),
        |state: &mut State| {
            let next = state.show_only.next();
            state.set_show_only(next);
        },
    );
    card = card
        .child(density)
        .child(previews)
        .child(group)
        .child(only)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .justify_end()
                .child(primitives::button(
                    p,
                    "Reset",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut State| state.reset_view_options(),
                ))
                .child(primitives::button(
                    p,
                    "Done",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |state: &mut State| state.close_dialog(),
                )),
        );
    card
}

fn view_option<S: 'static>(
    p: &Palette,
    s: &State,
    key: &'static str,
    label: &'static str,
    value: String,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .key(key)
        .w_full()
        .min_h(40.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S3)
        .center_y()
        .radius(metrics::radius::MD)
        .role(a11y::BUTTON)
        .label(format!("{label}, {value}"))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(typography::style("text-control", s.text_scale))
                .color(p.fg())
                .grow(1.0),
        )
        .child(
            text(value)
                .font(typography::style("text-control", s.text_scale))
                .color(p.fg_muted()),
        )
}

fn action_overlay(s: &State, p: &Palette) -> Option<El> {
    if s.move_menu_open {
        let card = primitives::card(p)
            .key("move-menu")
            .w(260.0)
            .padding(metrics::space::S2)
            .role(a11y::DIALOG)
            .label("Move to folder")
            .child(
                row()
                    .w_full()
                    .px(metrics::space::S2)
                    .h(28.0)
                    .center_y()
                    .child(
                        text("Move to folder".to_string())
                            .font(typography::style("text-label-sm", s.text_scale))
                            .color(p.fg_subtle()),
                    ),
            );
        let mut card = card;
        for (id, label, icon) in [
            ("archive", "Archive", "archive"),
            ("spam", "Spam", "spam"),
            ("trash", "Trash", "trash"),
        ] {
            card = card.child(
                row()
                    .key(format!("move-to-{id}"))
                    .w_full()
                    .h(32.0)
                    .px(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .radius(metrics::radius::SM)
                    .center_y()
                    .role(a11y::BUTTON)
                    .label(label.to_string())
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .on_press(move |state: &mut State| state.move_current_to(id))
                    .child(icons::icon(icon, 15.0, p.fg_muted()))
                    .child(
                        text(label.to_string())
                            .font(typography::style("text-control", s.text_scale))
                            .color(p.fg()),
                    ),
            );
        }
        return Some(overlay::scrim(p, card).key("move-menu-scrim").modal(true, |state: &mut State| {
            state.move_menu_open = false;
        }));
    }
    if s.reader_menu_open {
        let mut card = primitives::card(p)
            .key("reader-menu")
            .w(220.0)
            .padding(metrics::space::S2)
            .role(a11y::DIALOG)
            .label("Message actions");
        let outbox = s
            .selected_thread
            .as_deref()
            .is_some_and(|id| id.starts_with("outbox-"));
        let items: Vec<(&str, &str, &str)> = if outbox {
            vec![
                ("send-now", "Send now", "send"),
                ("delete", "Remove from Outbox", "trash"),
            ]
        } else {
            vec![
                ("open-window", "Open in new window", "maximize"),
                ("reply-all", "Reply all", "reply-all"),
                ("forward", "Forward", "forward"),
                ("mark-unread", "Mark unread", "mail"),
                ("archive", "Archive", "archive"),
                ("delete", "Delete", "trash"),
            ]
        };
        for (id, label, icon) in items {
            let action_id = id;
            card = card.child(
                row()
                    .key(format!("reader-action-{id}"))
                    .w_full()
                    .h(32.0)
                    .px(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .radius(metrics::radius::SM)
                    .center_y()
                    .role(a11y::BUTTON)
                    .label(label.to_string())
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .on_press(move |state: &mut State| {
                        state.reader_menu_open = false;
                        match action_id {
                            "send-now" => state.outbox_current("send-now"),
                            "open-window" => state.open_reader_window(),
                            "reply-all" => state.open_reply_all_to_current(),
                            "forward" => state.open_forward_from_current(),
                            "mark-unread" => state.mark_current_unread(),
                            "archive" => state.archive_current(),
                            _ => state.delete_current(),
                        }
                    })
                    .child(icons::icon(icon, 15.0, p.fg_muted()))
                    .child(
                        text(label.to_string())
                            .font(typography::style("text-control", s.text_scale))
                            .color(p.fg()),
                    ),
            );
        }
        return Some(overlay::scrim(p, card).key("reader-menu-scrim").modal(true, |state: &mut State| {
            state.reader_menu_open = false;
        }));
    }
    None
}
