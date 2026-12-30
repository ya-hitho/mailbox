//! Token-driven Rune views for the Accounts, onboarding and AI/Agents screens.

use mailbox_app_core::agent_access::{self, State as CellState};
use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, states, typography, Palette};
use rune::{col, el, row, spacer, text, Color, El, TextEdit};

use crate::accounts::state::*;

/// Render the Accounts / AI and Agents screen for the host state.
pub fn view<S: AccountsHost + 'static>(s: &S, ctx: AccountsContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let state = s.accounts();
    let body = match state.screen {
        AccountsScreen::Accounts => accounts_page::<S>(s, p, scale),
        AccountsScreen::Agents => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(header::<S>(p, state, scale))
            .child(primitives::separator(p))
            .child(agents_body::<S>(s, p, scale)),
    };
    let mut root = col()
        .key("accounts-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground())
        .child(body);
    if state.wizard.is_some() {
        root = root.child(wizard_overlay::<S>(s, p, scale));
    }
    if state.remove_confirm.is_some() {
        root = root.child(remove_overlay::<S>(s, p, scale));
    }
    if state.agent_remove_confirm.is_some() {
        root = root.child(agent_remove_overlay::<S>(s, p, scale));
    }
    root
}

fn accounts_page<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    if state.status == ListStatus::Loading
        || state.status == ListStatus::Error
        || state.status == ListStatus::Empty
        || state.accounts.is_empty()
    {
        return accounts_body::<S>(s, p, scale);
    }
    if state.detail_open && state.selected_account().is_some() {
        return accounts_detail_page::<S>(s, p, scale);
    }
    let mut page = col()
        .w_full()
        .max_w(720.0)
        .self_center()
        .px(metrics::space::S6)
        .gap(metrics::space::S4)
        .pb(32.0);
    let title_row = row()
        .w_full()
        .gap(metrics::space::S3)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text("Accounts".to_string())
                        .font(typography::style("text-heading", scale))
                        .color(p.fg()),
                )
                .child(
                    text("Your mail stays on this computer, and passwords stay in the system __REDACTED_CREDENTIAL_STORE_614853__.".to_string())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .wrap(),
                ),
        )
        .child(
            primitives::button(
                p,
                "AI and Agents",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| state.accounts_mut().set_screen(AccountsScreen::Agents),
            )
            .key("accounts-tab-agents"),
        );
    page = page
        .child(title_row)
        .child(section_label("Your accounts", None, p, scale));
    let mut card = primitives::apply_shadow(
        col()
            .key("accounts-list")
            .w_full()
            .padding(0.0)
            .gap(0.0)
            .fill(p.surface_card())
            .radius(metrics::radius::LG)
            .role(a11y::LIST)
            .label("Accounts"),
        p.shadow_card(),
    );
    for (position, index) in state.display_order().into_iter().enumerate() {
        let account = &state.accounts[index];
        if position > 0 {
            card = card.child(primitives::separator(p));
        }
        let icon = state
            .settings(account.id)
            .map(|settings| settings.icon.clone())
            .unwrap_or_default();
        card = card.child(account_list_row::<S>(p, account, &icon, scale));
    }
    card = card
        .child(primitives::separator(p))
        .child(
            row()
                .key("accounts-add")
                .w_full()
                .h(44.0)
                .px(metrics::space::S3)
                .gap(metrics::space::S2)
                .center_y()
                .role(a11y::BUTTON)
                .label("Add account")
                .focusable(true)
                .focus_ring(2.0, 2.0, p.accent_solid())
                .hover_fill(p.nav_hover())
                .press_fill(p.nav_pressed())
                .on_press(|state: &mut S| state.accounts_mut().open_add_account(false))
                .child(icons::icon("plus", 15.0, p.fg_muted()))
                .child(
                    text("Add account".to_string())
                        .font(typography::style("text-control", scale))
                        .color(p.fg_muted()),
                ),
        );
    page = page.child(card);
    page = page
        .child(section_label(
            "Sync",
            Some("Older mail loads when you scroll to the end of a list."),
            p,
            scale,
        ))
        .child(sync_window_card::<S>(s, p, scale));
    page = page.pt(metrics::space::S6);
    lists::scroll_page(p, "accounts-page-scroll", metrics::SCROLLBAR_BUTTONS_ROOM, page)
}

fn sync_window_card<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let current = crate::settings::SyncWindow::parse(&state.sync_window)
        .unwrap_or(crate::settings::SyncWindow::Days14);
    let trigger = row()
        .key("accounts-sync-window-trigger")
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .radius(metrics::radius::MD)
        .role(a11y::COMBOBOX)
        .label("Sync window")
        .description(current.label().to_string())
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(p.surface_raised())
        .border(1.0, if state.sync_menu_open { p.accent_solid() } else { p.line() })
        .hover_border(p.control_hover())
        .hover_fill(p.surface_raised_hover())
        .press_fill(p.surface_pressed())
        .on_press(|state: &mut S| state.accounts_mut().toggle_sync_menu())
        .child(
            text(current.label().to_string())
                .font(typography::style("text-control", scale))
                .color(p.fg()),
        )
        .child(icons::icon("chevron-down", 14.0, p.fg_subtle()));
    let mut card_body = col()
        .w_full()
        .gap(metrics::space::S2)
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
                            text("Sync window".to_string())
                                .font(typography::style("text-control", scale))
                                .color(p.fg()),
                        )
                        .child(
                            text("Applies to all accounts.".to_string())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle()),
                        ),
                )
                .child(trigger),
        );
    if state.sync_menu_open {
        let mut menu = col()
            .key("accounts-sync-window-menu")
            .w(220.0)
            .self_end()
            .padding(metrics::space::S1)
            .gap(2.0)
            .radius(metrics::radius::MD)
            .fill(p.surface_raised())
            .border(1.0, p.line());
        for window in crate::settings::SyncWindow::ALL {
            let active = window == current;
            menu = menu.child(menu_option::<S>(
                p,
                format!("sync-window-option-{}", window.as_str()),
                window.label(),
                active,
                move |state: &mut S| {
                    state.accounts_mut().set_sync_window(window.as_str());
                    state.accounts_mut().sync_menu_open = false;
                },
                scale,
            ));
        }
        card_body = card_body.child(menu);
    }
    primitives::apply_shadow(
        col()
            .w_full()
            .padding(metrics::space::S3)
            .fill(p.surface_card())
            .radius(metrics::radius::LG)
            .child(card_body),
        p.shadow_card(),
    )
}

fn section_label(
    title: &'static str,
    detail: Option<&'static str>,
    p: &Palette,
    scale: f32,
) -> El {
    let mut col_el = col()
        .w_full()
        .gap(2.0)
        .child(
            text(title.to_string())
                .font(typography::style("text-label", scale))
                .color(p.fg()),
        );
    if let Some(detail) = detail {
        col_el = col_el.child(
            text(detail.to_string())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    col_el.pt(metrics::space::S2)
}

fn account_list_row<S: AccountsHost + 'static>(
    p: &Palette,
    account: &Account,
    icon: &str,
    scale: f32,
) -> El {
    let id = account.id;
    let synced = match account.health {
        Health::Ok => "Synced just now",
        Health::Syncing => "Syncing",
        Health::FixNeeded => "Sign in again",
        Health::Error => "Sync stopped",
    };
    row()
        .key(format!("account-row-{id}"))
        .w_full()
        .h(48.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S3)
        .center_y()
        .role(a11y::LIST_ITEM)
        .label(format!(
            "{}, {}, {}",
            account.name,
            account.address,
            account.health.label()
        ))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(move |state: &mut S| state.accounts_mut().open_account(id))
        .child(crate::account_mark::mark(
            p,
            account.tone,
            icon,
            &account.mark(),
            22.0,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(account.name.clone())
                        .font(typography::style("text-control", scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    text(account.address.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .truncate(),
                ),
        )
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(icons::icon("check", 14.0, p.fg_subtle()))
                .child(
                    text(synced.to_string())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                ),
        )
        .child(icons::icon("chevron-right", 14.0, p.fg_subtle()))
}

fn accounts_detail_page<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let mut page = col()
        .w_full()
        .max_w(720.0)
        .self_center()
        .px(metrics::space::S6)
        .gap(metrics::space::S3)
        .pb(32.0);
    page = page.child(
        row()
            .w_full()
            .h(32.0)
            .gap(metrics::space::S2)
            .center_y()
            .role(a11y::BUTTON)
            .label("Back to Accounts")
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .on_press(|state: &mut S| state.accounts_mut().back_to_account_list())
            .child(icons::icon("chevron-left", 15.0, p.fg_muted()))
            .child(
                text("All accounts".to_string())
                    .font(typography::style("text-control", scale))
                    .color(p.fg_muted()),
            ),
    );
    page = page.child(account_detail::<S>(s, p, scale));
    page = page.pt(metrics::space::S4);
    lists::scroll_page(p, "account-detail-scroll", metrics::SCROLLBAR_BUTTONS_ROOM, page)
}

fn header<S: AccountsHost + 'static>(p: &Palette, state: &AccountsState, scale: f32) -> El {
    let title = match state.screen {
        AccountsScreen::Accounts => "Accounts",
        AccountsScreen::Agents => "AI and Agents",
    };
    let mut bar = row()
        .key("accounts-header")
        .w_full()
        .h(56.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.nav_ground())
        .role(a11y::TOOLBAR)
        .label(title)
        .child(
            text(title)
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .role(a11y::HEADING),
        )
        .child(spacer());
    for (screen, label) in [
        (AccountsScreen::Accounts, "Accounts"),
        (AccountsScreen::Agents, "AI and Agents"),
    ] {
        let active = state.screen == screen;
        bar = bar.child(
            primitives::button(
                p,
                label,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
                ButtonSize::Sm,
                move |state: &mut S| state.accounts_mut().set_screen(screen),
            )
            .checked(active)
            .key(format!("accounts-tab-{}", if screen == AccountsScreen::Accounts { "accounts" } else { "agents" })),
        );
    }
    if state.screen == AccountsScreen::Accounts {
        bar = bar.child(
            primitives::button_with_icon(
                p,
                "plus",
                "Add account",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                |state: &mut S| state.accounts_mut().open_add_account(false),
            )
            .key("accounts-add"),
        );
    }
    bar
}

fn accounts_body<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    match state.status {
        ListStatus::Loading => {
            return primitives::card(p)
                .key("accounts-loading")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(states::loading_state(p, "Loading accounts", scale));
        }
        ListStatus::Error => {
            return primitives::card(p)
                .key("accounts-error")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(states::error_state(
                    p,
                    "Mailbox could not load the accounts",
                    "Check the profile, then try again.",
                    primitives::button(
                        p,
                        "Try again",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        |state: &mut S| state.accounts_mut().set_status(ListStatus::Ready),
                    ),
                    scale,
                ));
        }
        ListStatus::Empty => return accounts_empty::<S>(p, scale),
        ListStatus::Ready => {}
    }
    if state.accounts.is_empty() {
        return accounts_empty::<S>(p, scale);
    }
    row()
        .key("accounts-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(metrics::space::S3)
        .padding(metrics::space::S3)
        .child(account_list::<S>(p, state, scale))
        .child(account_detail::<S>(s, p, scale))
}

fn accounts_empty<S: AccountsHost + 'static>(p: &Palette, scale: f32) -> El {
    primitives::card(p)
        .key("accounts-empty")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(states::empty_state(
            p,
            "people",
            "No accounts yet",
            "Add an account to read Gmail, Outlook, iCloud and other mail in Mailbox.",
            Some(primitives::button_with_icon(
                p,
                "plus",
                "Add your first account",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().open_add_account(true),
            )),
            scale,
        ))
}

fn all_health_tone(health: Health) -> BadgeTone {
    match health {
        Health::Ok => BadgeTone::Success,
        Health::Syncing => BadgeTone::Accent,
        Health::FixNeeded => BadgeTone::Warning,
        Health::Error => BadgeTone::Danger,
    }
}

fn health_badge(p: &Palette, health: Health, scale: f32) -> El {
    primitives::badge(p, health.label(), all_health_tone(health), scale)
}

fn account_list<S: AccountsHost + 'static>(p: &Palette, state: &AccountsState, scale: f32) -> El {
    let mut list = col()
        .key("accounts-list")
        .w(320.0)
        .h_full()
        .min_h(0.0)
        .padding(metrics::space::S1)
        .gap(metrics::space::S1)
        .fill(p.surface_card())
        .radius(metrics::radius::LG)
        .role(a11y::LIST)
        .label("Accounts");
    for index in state.display_order() {
        let account = &state.accounts[index];
        list = list.child(account_row::<S>(p, account, state.selected == Some(account.id), scale));
    }
    list
}

fn account_row<S: AccountsHost + 'static>(
    p: &Palette,
    account: &Account,
    selected: bool,
    scale: f32,
) -> El {
    let id = account.id;
    row()
        .key(format!("account-row-{id}"))
        .w_full()
        .h(56.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S3)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::LIST_ITEM)
        .label(format!(
            "{}, {}, {}",
            account.name,
            account.address,
            account.health.label()
        ))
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
        .on_press(move |state: &mut S| state.accounts_mut().select_account(id))
        .child(primitives::account_dot(p, account.tone, 10.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(account.name.clone())
                        .font(typography::style("text-label", scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    text(account.address.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .truncate(),
                ),
        )
        .child(health_badge(p, account.health, scale))
}

fn account_detail<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let panel = primitives::card(p)
        .key("account-detail")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .padding(metrics::space::S6);
    let Some(account) = state.selected_account() else {
        return panel.child(states::empty_state(
            p,
            "people",
            "Choose an account",
            "Select an account on the left to see its status.",
            None,
            scale,
        ));
    };
    let account = account.clone();
    let id = account.id;
    let settings = state.settings(id).cloned();
    let mut facts = col().w_full().gap(metrics::space::S2);
    let title_icon = settings
        .as_ref()
        .map(|settings| settings.icon.as_str())
        .unwrap_or("");
    let title_row = row()
        .w_full()
        .gap(metrics::space::S4)
        .center_y()
        .child(crate::account_mark::mark(
            p,
            account.tone,
            title_icon,
            &account.mark(),
            44.0,
        ));
    facts = facts
        .child(
            title_row
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(account.name.clone())
                                .font(typography::style("text-title", scale))
                                .color(p.fg()),
                        )
                        .child(
                            text(account.address.clone())
                                .font(typography::style("text-body", scale))
                                .color(p.fg_subtle()),
                        ),
                )
                .child(health_badge(p, account.health, scale)),
        )
        .child(primitives::separator(p))
        .child(fact_row(p, "Provider", account.provider.name(), scale))
        .child(fact_row(p, "Status", account.health.label(), scale))
        .child(
            text(account.note.clone())
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    if let Some(message) = &state.message {
        facts = facts.child(
            text(message.clone())
                .font(typography::style("text-caption", scale))
                .color(p.accent_on_soft())
                .wrap(),
        );
    }

    let mut editor = col()
        .w_full()
        .min_w(0.0)
        .gap(metrics::space::S3)
        .child(
            text("Account")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        );
    let name_edit = settings
        .as_ref()
        .map(|settings| settings.name_edit.clone())
        .unwrap_or_else(|| TextEdit::new(account.name.clone()));
    let name_input = rune::text_input(&name_edit, typography::style("text-control", scale))
        .key("account-name-edit")
        .label("Account name")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("Account name", p.fg_subtle())
        .on_edit(move |state: &mut S| {
            &mut state
                .accounts_mut()
                .settings_mut(id)
                .expect("account settings exist")
                .name_edit
        });
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(primitives::field_shell(p, name_input, false).grow(1.0).min_w(0.0))
            .child(primitives::button(
                p,
                "Save name",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    state.accounts_mut().apply_account_name_edit(id);
                },
            )),
    );
    editor = editor.child(color_row::<S>(s, p, id, scale));
    editor = editor.child(icon_row::<S>(s, p, id, scale));
    let avatar_label = state.account_avatar_label(id);
    let has_avatar = settings
        .as_ref()
        .is_some_and(|settings| settings.avatar.is_some());
    let mut avatar_row = row()
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(
            text(format!("Avatar: {avatar_label}"))
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .grow(1.0),
        )
        .child(primitives::button(
            p,
            "Change avatar",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            move |state: &mut S| {
                state.accounts_mut().cycle_account_avatar(id);
            },
        ));
    if has_avatar {
        avatar_row = avatar_row.child(primitives::button(
            p,
            "Clear avatar",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut S| {
                state.accounts_mut().clear_account_avatar(id);
            },
        ));
    }
    editor = editor.child(avatar_row);

    let unified = settings
        .as_ref()
        .map(|settings| settings.unified_inbox)
        .unwrap_or(true);
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text(format!(
                    "Show in Unified Inbox: {}",
                    if unified { "On" } else { "Off" }
                ))
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .grow(1.0),
            )
            .child(primitives::button(
                p,
                if unified { "Turn off" } else { "Turn on" },
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    state.accounts_mut().toggle_unified_inbox(id);
                },
            )),
    );

    editor = editor.child(archive_row::<S>(s, p, id, scale));


    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text(state.notification_summary(id))
                    .font(typography::style("text-control", scale))
                    .color(p.fg_muted())
                    .grow(1.0),
            )
            .child(primitives::button_with_icon(
                p,
                "external",
                "Notifications",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    S::open_notifications(state, id);
                },
            )),
    );

    // Sending: sender name, aliases.
    editor = editor.child(primitives::separator(p)).child(
        text("Sending")
            .font(typography::style("text-subtitle", scale))
            .color(p.fg()),
    ).child(
        text(format!(
            "Other addresses work only when {} lets this account send from them.",
            account.provider.name()
        ))
        .font(typography::style("text-caption", scale))
        .color(p.fg_subtle())
        .wrap(),
    );
    let sender_edit = settings
        .as_ref()
        .map(|settings| settings.sender_name_edit.clone())
        .unwrap_or_else(|| TextEdit::new(""));
    let sender_input = rune::text_input(&sender_edit, typography::style("text-control", scale))
        .key("account-sender-name")
        .label("Your name")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("Shown to the people you write to", p.fg_subtle())
        .on_edit(move |state: &mut S| {
            &mut state
                .accounts_mut()
                .settings_mut(id)
                .expect("account settings exist")
                .sender_name_edit
        });
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(metrics::space::S1)
                    .child(
                        text("Your name".to_string())
                            .font(typography::style("text-label-sm", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(primitives::field_shell(p, sender_input, false).w_full())
                    .child(
                        text("Shown to the people you write to.".to_string())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            )
            .child(
                primitives::button(
                    p,
                    "Save sender name",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().apply_sender_name_edit(id);
                    },
                )
                .key("account-save-sender"),
            ),
    );
    for alias in state.aliases(id).to_vec() {
        let address = alias.address.clone();
        editor = editor.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(alias.address.clone())
                        .font(typography::style("text-control", scale))
                        .color(p.fg()),
                )
                .child(
                    text(if alias.name.is_empty() {
                        "No name".to_string()
                    } else {
                        alias.name.clone()
                    })
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .grow(1.0),
                )
                .child(primitives::button_with_icon(
                    p,
                    "trash",
                    "Remove address",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().remove_alias(id, &address);
                    },
                )),
        );
    }
    let alias_address = settings
        .as_ref()
        .map(|settings| settings.alias_address_edit.clone())
        .unwrap_or_else(|| TextEdit::new(""));
    let alias_name = settings
        .as_ref()
        .map(|settings| settings.alias_name_edit.clone())
        .unwrap_or_else(|| TextEdit::new(""));
    let alias_address_input =
        rune::text_input(&alias_address, typography::style("text-control", scale))
            .key("account-alias-address")
            .label("Alias address")
            .role(a11y::TEXTBOX)
            .single_line()
            .grow(1.0)
            .color(p.fg())
            .placeholder("name@example.com", p.fg_subtle())
            .on_edit(move |state: &mut S| {
                &mut state
                    .accounts_mut()
                    .settings_mut(id)
                    .expect("account settings exist")
                    .alias_address_edit
            });
    let alias_name_input = rune::text_input(&alias_name, typography::style("text-control", scale))
        .key("account-alias-name")
        .label("Alias name")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("Name", p.fg_subtle())
        .on_edit(move |state: &mut S| {
            &mut state
                .accounts_mut()
                .settings_mut(id)
                .expect("account settings exist")
                .alias_name_edit
        });
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(metrics::space::S1)
                    .child(
                        text("Address".to_string())
                            .font(typography::style("text-label-sm", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(primitives::field_shell(p, alias_address_input, false).w_full()),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(metrics::space::S1)
                    .child(
                        text("Name".to_string())
                            .font(typography::style("text-label-sm", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(primitives::field_shell(p, alias_name_input, false).w_full()),
            )
            .child(
                primitives::button(
                    p,
                    "Add address",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().add_alias_from_edits(id);
                    },
                )
                .key("account-add-alias"),
            ),
    );

    // Signature.
    editor = editor.child(primitives::separator(p)).child(
        text("Signature")
            .font(typography::style("text-subtitle", scale))
            .color(p.fg()),
    ).child(
        text("Mailbox adds it to new mail, replies and forwards from this address.".to_string())
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle())
            .wrap(),
    );
    let signature = state.signature(id).cloned();
    let has_signature = signature.is_some();
    let signature_name = settings
        .as_ref()
        .map(|settings| settings.sender_name_edit.text.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| account.name.clone());
    let signature_address = account.address.clone();
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text("Designed signature")
                    .font(typography::style("text-control", scale))
                    .color(p.fg())
                    .grow(1.0),
            )
            .child(primitives::button(
                p,
                "Edit design",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    S::open_signature_window(
                        state,
                        id,
                        signature_address.clone(),
                        signature_name.clone(),
                    );
                },
            )),
    );
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text(if has_signature {
                    "Signature is on"
                } else {
                    "No signature"
                })
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .grow(1.0),
            )
            .child(primitives::button(
                p,
                if has_signature {
                    "Turn off signature"
                } else {
                    "Turn on signature"
                },
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    state.accounts_mut().toggle_signature(id);
                },
            )),
    );
    let signature_edit = settings
        .as_ref()
        .map(|settings| settings.signature_edit.clone())
        .unwrap_or_else(|| TextEdit::new(""));
    let signature_input =
        rune::text_input(&signature_edit, typography::style("text-control", scale))
            .key("account-signature-text")
            .label("Signature text")
            .role(a11y::TEXTBOX)
            .single_line()
            .grow(1.0)
            .color(p.fg())
            .placeholder("Signature text", p.fg_subtle())
            .on_edit(move |state: &mut S| {
                &mut state
                    .accounts_mut()
                    .settings_mut(id)
                    .expect("account settings exist")
                    .signature_edit
            });
    editor = editor.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(metrics::space::S1)
                    .child(
                        text("Signature text".to_string())
                            .font(typography::style("text-label-sm", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(primitives::field_shell(p, signature_input, false).w_full()),
            )
            .child(
                primitives::button(
                    p,
                    "Save signature",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().apply_signature_edit(id);
                    },
                )
                .key("account-save-signature"),
            ),
    );
    if let Some(signature) = &signature {
        if !signature.text.trim().is_empty() {
            editor = editor.child(
                text(signature.preview())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            );
        }
        let replies = signature.for_replies;
        let above = signature.above_quote;
        editor = editor.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(format!(
                        "Replies and forwards: {}",
                        if replies { "On" } else { "Off" }
                    ))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg())
                    .grow(1.0),
                )
                .child(primitives::button(
                    p,
                    "Toggle replies",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let above = state
                            .accounts()
                            .signature(id)
                            .map(|signature| signature.above_quote)
                            .unwrap_or(true);
                        state
                            .accounts_mut()
                            .set_signature_switches(id, !replies, above);
                    },
                )),
        );
        editor = editor.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(format!(
                        "Above the quoted mail: {}",
                        if above { "On" } else { "Off" }
                    ))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg())
                    .grow(1.0),
                )
                .child(primitives::button(
                    p,
                    "Toggle above quoted",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let replies = state
                            .accounts()
                            .signature(id)
                            .map(|signature| signature.for_replies)
                            .unwrap_or(true);
                        state
                            .accounts_mut()
                            .set_signature_switches(id, replies, !above);
                    },
                )),
        );
        editor = editor.child(primitives::button_with_icon(
            p,
            "trash",
            "Remove signature",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut S| {
                state.accounts_mut().remove_signature(id);
            },
        ));
    }

    // Services rows.
    editor = editor.child(primitives::separator(p)).child(
        text("Services")
            .font(typography::style("text-subtitle", scale))
            .color(p.fg()),
    );
    for service in state.service_rows(id) {
        let tone = match service.state {
            ServiceState::On => BadgeTone::Success,
            ServiceState::Syncing => BadgeTone::Accent,
            ServiceState::Paused => BadgeTone::Warning,
        };
        editor = editor.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(service.name.to_string())
                        .font(typography::style("text-control", scale))
                        .color(p.fg()),
                )
                .child(
                    text(service.detail)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .grow(1.0),
                )
                .child(primitives::badge(p, service.state.label(), tone, scale)),
        );
    }

    let mut actions = row().w_full().gap(metrics::space::S2);
    if account.health.needs_fix() {
        let fix_id = id;
        actions = actions.child(primitives::button_with_icon(
            p,
            "refresh",
            "Fix connection",
            ButtonVariant::Primary,
            ButtonSize::Sm,
            move |state: &mut S| {
                state.accounts_mut().fix_account(fix_id);
            },
        ));
    }
    actions = actions.child(spacer()).child(primitives::button_with_icon(
        p,
        "trash",
        "Remove account",
        ButtonVariant::Danger,
        ButtonSize::Sm,
        move |state: &mut S| {
            let outbox = S::outbox_unsent(state, id);
            let drafts = S::local_drafts(state, id);
            state
                .accounts_mut()
                .request_remove_with_counts(id, outbox, drafts);
        },
    ));
    panel.child(
        col()
            .w_full()
            .min_w(0.0)
            .gap(metrics::space::S4)
            .child(facts)
            .child(editor)
            .child(actions),
    )
}

const ACCOUNT_COLOR_ORDER: [usize; 12] = [5, 2, 6, 3, 7, 8, 1, 9, 4, 10, 11, 12];
const ACCOUNT_COLOR_NAMES: [&str; 12] = [
    "Blue", "Orange", "Yellow", "Magenta", "Red", "Amber", "Green", "Teal", "Violet",
    "Pink", "Brown", "Graphite",
];

fn color_row<S: AccountsHost + 'static>(s: &S, p: &Palette, id: u64, scale: f32) -> El {
    let state = s.accounts();
    let current = state
        .accounts
        .iter()
        .find(|account| account.id == id)
        .map(|account| account.tone)
        .unwrap_or(1);
    let mut swatches = row().w_full().gap(metrics::space::S1).items_center();
    for tone in ACCOUNT_COLOR_ORDER {
        let name = ACCOUNT_COLOR_NAMES[tone - 1];
        let used = state
            .accounts
            .iter()
            .find(|account| account.id != id && account.tone == tone);
        let label = match used {
            Some(other) => format!("{name}, used by {}", other.name),
            None => name.to_string(),
        };
        let dot = match used {
            Some(other) => {
                let icon = state
                    .settings(other.id)
                    .map(|settings| settings.icon.clone())
                    .unwrap_or_default();
                crate::account_mark::mark(p, tone, &icon, &other.mark(), 16.0)
            }
            None => el().size(16.0, 16.0).radius(8.0).fill(p.account(tone)),
        };
        let selected = tone == current;
        let tone_value = tone;
        let mut cell = el()
            .key(format!("account-color-{tone}"))
            .size(32.0, 32.0)
            .radius(metrics::radius::MD)
            .center()
            .role(a11y::RADIO)
            .label(label)
            .checked(selected)
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed())
            .on_press(move |state: &mut S| {
                state.accounts_mut().set_account_tone(id, tone_value);
            })
            .child(dot);
        if selected {
            cell = cell.border(1.5, p.fg()).fill(p.surface_pressed());
        }
        swatches = swatches.child(cell);
    }
    col()
        .w_full()
        .gap(metrics::space::S2)
        .child(
            text("Color")
                .font(typography::style("text-label", scale))
                .color(p.fg()),
        )
        .child(swatches)
}

fn icon_row<S: AccountsHost + 'static>(s: &S, p: &Palette, id: u64, scale: f32) -> El {
    let state = s.accounts();
    let account = state.accounts.iter().find(|account| account.id == id);
    let tone = account.map(|account| account.tone).unwrap_or(1);
    let letter = account.map(|account| account.mark()).unwrap_or_else(|| "?".into());
    let current = state
        .settings(id)
        .map(|settings| settings.icon.clone())
        .unwrap_or_default();
    let label = if current.is_empty() {
        "First letter".to_string()
    } else {
        mailbox_app_core::account_icons::label(&current)
    };
    let trigger = row()
        .key("account-icon-trigger")
        .w(300.0)
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::COMBOBOX)
        .label("Icon")
        .description(label.clone())
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(p.surface_raised())
        .border(1.0, if state.icon_picker_open { p.accent_solid() } else { p.line() })
        .hover_border(p.control_hover())
        .hover_fill(p.surface_raised_hover())
        .press_fill(p.surface_pressed())
        .on_press(|state: &mut S| state.accounts_mut().toggle_icon_picker())
        .child(crate::account_mark::mark(p, tone, &current, &letter, 18.0))
        .child(
            text(label)
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .grow(1.0)
                .truncate(),
        )
        .child(icons::icon("chevron-down", 14.0, p.fg_subtle()));
    let mut body = col()
        .w_full()
        .gap(metrics::space::S2)
        .child(
            text("Icon")
                .font(typography::style("text-label", scale))
                .color(p.fg()),
        )
        .child(trigger);
    if state.icon_picker_open {
        let query = state.icon_query.clone();
        let query_text = query.text.trim().to_string();
        let input = rune::text_input(&query, typography::style("text-control", scale))
            .key("account-icon-search")
            .label("Search icons")
            .role(a11y::TEXTBOX)
            .single_line()
            .grow(1.0)
            .color(p.fg())
            .placeholder("Search icons", p.fg_subtle())
            .on_edit(|state: &mut S| &mut state.accounts_mut().icon_query);
        let search_shell = row()
            .grow(1.0)
            .gap(metrics::space::S2)
            .center_y()
            .child(icons::icon("search", 14.0, p.fg_subtle()))
            .child(input);
        let mut items: Vec<(String, String, String)> = Vec::new();
        if query_text.is_empty() {
            items.push((
                String::new(),
                format!("First letter ({letter})"),
                String::new(),
            ));
        }
        let results = mailbox_app_core::account_icons::search(&query_text);
        if let Some(rows) = results.as_array() {
            for item in rows {
                let name = item["name"].as_str().unwrap_or("").to_string();
                let label = item["label"].as_str().unwrap_or("").to_string();
                let path = item["path"].as_str().unwrap_or("").to_string();
                if !name.is_empty() {
                    items.push((name, label, path));
                }
            }
        }
        let caption = if query_text.is_empty() {
            "Suggested".to_string()
        } else {
            format!("{} icon(s)", items.len())
        };
        let mut picker = col()
            .key("account-icon-picker")
            .w_full()
            .max_w(396.0)
            .gap(metrics::space::S2)
            .padding(metrics::space::S3)
            .radius(metrics::radius::LG)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(primitives::field_shell(p, search_shell, false))
            .child(
                text(caption)
                    .font(typography::style("text-label-sm", scale))
                    .color(p.fg_subtle()),
            );
        if items.is_empty() {
            picker = picker.child(
                text(format!(
                    "No icon matches “{query_text}”. Try a word such as home or work."
                ))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
            );
        } else {
            for chunk in items.chunks(8) {
                let mut grid_row = row().w_full().gap(metrics::space::S1);
                for (name, label, path) in chunk {
                    let chosen = *name == current;
                    let picked = name.clone();
                    let mut cell = el()
                        .key(format!(
                            "account-icon-{}",
                            if name.is_empty() { "letter" } else { name.as_str() }
                        ))
                        .size(36.0, 36.0)
                        .radius(metrics::radius::MD)
                        .center()
                        .role(a11y::RADIO)
                        .label(label.clone())
                        .checked(chosen)
                        .focusable(true)
                        .focus_ring(2.0, 2.0, p.accent_solid())
                        .hover_fill(p.surface_hover())
                        .press_fill(p.surface_pressed())
                        .on_press(move |state: &mut S| {
                            state.accounts_mut().set_account_icon(id, &picked);
                            state.accounts_mut().icon_picker_open = false;
                            state.accounts_mut().icon_query = TextEdit::new("");
                        });
                    let glyph = if name.is_empty() {
                        crate::account_mark::mark(p, tone, "", &letter, 24.0)
                    } else {
                        icons::lucide_path(
                            name,
                            path,
                            16.0,
                            if chosen { p.account(tone) } else { p.fg_muted() },
                        )
                    };
                    if chosen {
                        cell = cell.border(1.5, p.fg()).fill(p.surface_pressed());
                    }
                    grid_row = grid_row.child(cell.child(glyph));
                }
                picker = picker.child(grid_row);
            }
        }
        if query_text.is_empty() {
            picker = picker.child(
                text("Type to search more than 1,500 icons.")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        }
        body = body.child(picker);
    }
    body
}

fn archive_row<S: AccountsHost + 'static>(s: &S, p: &Palette, id: u64, scale: f32) -> El {
    let state = s.accounts();
    let current_label = state
        .archive_choice(id)
        .map(|choice| choice.label())
        .unwrap_or_else(|| "Automatic".into());
    let trigger = row()
        .key("archive-folder-trigger")
        .w(300.0)
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::COMBOBOX)
        .label("Archive folder")
        .description(current_label.clone())
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(p.surface_raised())
        .border(1.0, if state.archive_menu_open { p.accent_solid() } else { p.line() })
        .hover_border(p.control_hover())
        .hover_fill(p.surface_raised_hover())
        .press_fill(p.surface_pressed())
        .on_press(|state: &mut S| state.accounts_mut().toggle_archive_menu())
        .child(
            text(current_label)
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .grow(1.0)
                .truncate(),
        )
        .child(icons::icon("chevron-down", 14.0, p.fg_subtle()));
    let mut body = col()
        .w_full()
        .gap(metrics::space::S2)
        .child(
            col()
                .gap(2.0)
                .child(
                    text("Archive folder")
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(
                    text("Archive moves mail to this folder. Automatic uses the archive folder that Mailbox finds on the server.")
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                ),
        )
        .child(trigger);
    if state.archive_menu_open {
        let automatic = matches!(state.archive_choice(id), Some(ArchiveChoice::Automatic));
        let current_folder = match state.archive_choice(id) {
            Some(ArchiveChoice::Folder(folder)) => Some(folder.clone()),
            _ => None,
        };
        let mut menu = col()
            .key("archive-folder-menu")
            .w(300.0)
            .padding(metrics::space::S1)
            .gap(2.0)
            .radius(metrics::radius::MD)
            .fill(p.surface_raised())
            .border(1.0, p.line());
        menu = menu.child(menu_option::<S>(
            p,
            format!("archive-option-automatic"),
            "Automatic",
            automatic,
            move |state: &mut S| {
                state.accounts_mut().set_archive_folder(id, None);
                state.accounts_mut().archive_menu_open = false;
            },
            scale,
        ));
        for folder in state.archive_folders(id).to_vec() {
            let active = current_folder.as_deref() == Some(folder.as_str());
            let chosen = folder.clone();
            menu = menu.child(menu_option::<S>(
                p,
                format!("archive-option-{folder}"),
                &folder,
                active,
                move |state: &mut S| {
                    state
                        .accounts_mut()
                        .set_archive_folder(id, Some(chosen.as_str()));
                    state.accounts_mut().archive_menu_open = false;
                },
                scale,
            ));
        }
        body = body.child(menu);
    }
    body
}

fn menu_option<S: AccountsHost + 'static>(
    p: &Palette,
    key: String,
    label: &str,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
    scale: f32,
) -> El {
    row()
        .key(key)
        .w_full()
        .h(30.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::SM)
        .center_y()
        .role(a11y::BUTTON)
        .label(label.to_string())
        .checked(active)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(if active { p.nav_selected() } else { Color::TRANSPARENT })
        .hover_fill(p.nav_hover())
        .press_fill(p.nav_pressed())
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(typography::style("text-control", scale))
                .color(if active { p.fg() } else { p.fg_muted() })
                .grow(1.0)
                .truncate(),
        )
        .child(if active {
            icons::icon("check", 14.0, p.fg())
        } else {
            el().size(14.0, 14.0)
        })
}

fn fact_row(p: &Palette, label: &str, value: &str, scale: f32) -> El {
    row()
        .w_full()
        .h(32.0)
        .gap(metrics::space::S4)
        .center_y()
        .child(
            text(label.to_string())
                .font(typography::style("text-label", scale))
                .color(p.fg_muted())
                .w(120.0),
        )
        .child(
            text(value.to_string())
                .font(typography::style("text-control", scale))
                .color(p.fg()),
        )
}

// ---- AI and Agents ----

fn agents_body<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    match state.agents_view {
        AgentsView::Overview => agents_overview::<S>(s, p, scale),
        AgentsView::Agent => agent_detail_view::<S>(s, p, scale),
        AgentsView::Connect => agent_connect_view::<S>(s, p, scale),
        AgentsView::Command => agent_command_view::<S>(s, p, scale),
    }
}

fn agents_overview<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let mut inner = col()
        .key("agents-page")
        .w_full()
        .max_w(metrics::size::READER_COLUMN_MAX)
        .self_center()
        .px(metrics::space::S8)
        .py(metrics::space::S6)
        .gap(metrics::space::S6)
        .child(ai_card::<S>(s, p, scale))
        .child(agent_allow_card::<S>(p, state, scale))
        .child(agents_card::<S>(p, state, scale));
    if !state.accounts.is_empty() {
        inner = inner.child(agent_table::<S>(p, state, scale));
    }
    col()
        .key("agents-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(lists::page_scroll().key("agents-scroll").child(inner))
}

fn agent_allow_card<S: AccountsHost + 'static>(
    p: &Palette,
    state: &AccountsState,
    scale: f32,
) -> El {
    let allowed = state.ai.agents_allowed;
    primitives::card(p)
        .key("agent-allow-card")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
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
                            text("Allow agents to connect")
                                .font(typography::style("text-subtitle", scale))
                                .color(p.fg()),
                        )
                        .child(
                            text(if allowed {
                                "Agents use Mailbox through MCP while Mailbox runs, also in the background."
                            } else {
                                "No agent can use Mailbox. Agents use it through MCP."
                            })
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .wrap(),
                        ),
                )
                .child(primitives::button(
                    p,
                    if allowed { "Allowed" } else { "Off" },
                    if allowed {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let on = !state.accounts().ai.agents_allowed;
                        state.accounts_mut().set_agents_allowed(on);
                    },
                )
                .checked(allowed)),
        )
}

fn ai_card<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let ai = &state.ai;
    let enabled = ai.enabled;
    let mut body = col().w_full().gap(metrics::space::S2);
    body = body.child(
        row()
            .key("ai-enabled-toggle")
            .w_full()
            .min_h(56.0)
            .px(metrics::space::S3)
            .py(metrics::space::S2)
            .gap(metrics::space::S4)
            .radius(metrics::radius::MD)
            .center_y()
            .role("switch")
            .label("Use AI in Mailbox")
            .description("Mailbox asks an AI tool on this computer when you ask for it.")
            .checked(enabled)
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed())
            .on_press(|state: &mut S| {
                let on = !state.accounts().ai.enabled;
                state.accounts_mut().set_ai_enabled(on);
            })
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text("Use AI in Mailbox")
                            .font(typography::style("text-label", scale))
                            .color(p.fg()),
                    )
                    .child(
                        text(if enabled {
                            "Mailbox asks an AI tool on this computer when you ask for it."
                        } else {
                            "Off. Mailbox sends nothing to an AI tool."
                        })
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                    )
                    .a11y_hidden(),
            )
            .child(switch_visual(p, enabled).a11y_hidden()),
    );
    if enabled {
        if !ai.looked {
            body = body.child(
                text("Looking for AI tools...")
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted()),
            );
        } else if ai.no_backend() {
            let install = ai
                .effective_backend()
                .map(|backend| backend.install.clone())
                .unwrap_or_default();
            let mut missing = row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(icons::icon("alert", 16.0, p.warning()))
                .child(
                    text("No AI tool on this computer. Install Claude Code, Codex, OpenCode or Antigravity and sign in to it.")
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted())
                        .wrap()
                        .grow(1.0),
                );
            if !install.is_empty() {
                missing = missing.child(primitives::button_with_icon(
                    p,
                    "external",
                    "How to install",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        S::open_url(state, install.clone());
                    },
                ));
            }
            body = body.child(missing);
        } else {
            if let Some(backend) = ai.effective_backend() {
                let hint = match backend.state {
                    BackendState::SignedOut => {
                        format!("Sign in to it in a terminal: {}", backend.sign_in)
                    }
                    BackendState::Missing => {
                        format!("Install it, or set its command: {}", backend.install)
                    }
                    _ => String::new(),
                };
                if !hint.is_empty() {
                    body = body.child(
                        text(hint)
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted())
                            .wrap(),
                    );
                }
                let install = backend.install.clone();
                let mut tool_row = row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        text(format!("Tool: {}", backend.name))
                            .font(typography::style("text-control", scale))
                            .color(p.fg()),
                    )
                    .child(backend_badge(p, backend.state, scale))
                    .child(spacer())
                    .child(
                        text(if backend.version.is_empty() {
                            "It uses your own sign-in.".to_string()
                        } else {
                            format!("Version {}", backend.version)
                        })
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                    );
                if !install.is_empty() {
                    tool_row = tool_row.child(primitives::button_with_icon(
                        p,
                        "external",
                        "Install page",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        move |state: &mut S| {
                            S::open_url(state, install.clone());
                        },
                    ));
                }
                body = body.child(tool_row);
            }
            let mut tools = row().w_full().gap(metrics::space::S2);
            for backend in &ai.backends {
                let id = backend.id.clone();
                let active = ai.effective_backend().is_some_and(|b| b.id == backend.id);
                tools = tools.child(
                    primitives::button(
                        p,
                        format!("{} ({})", backend.name, backend.state.label()),
                        if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        ButtonSize::Sm,
                        move |state: &mut S| state.accounts_mut().select_backend(&id),
                    )
                    .checked(active),
                );
            }
            body = body.child(lists::horizontal_scroll().child(tools));

            // Model select: loading state, then choices.
            let backend_missing = ai
                .effective_backend()
                .is_some_and(|backend| backend.state == BackendState::Missing);
            if !backend_missing {
                let mut model_row = row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        text(if ai.models_loading {
                            "Loading models…"
                        } else {
                            "Model"
                        })
                        .font(typography::style("text-label", scale))
                        .color(p.fg_muted()),
                    )
                    .child(spacer());
                if !ai.models.is_empty() {
                    for model in &ai.models {
                        let id = model.id.clone();
                        let active = ai.model == model.id;
                        model_row = model_row.child(
                            primitives::button(
                                p,
                                model.name.clone(),
                                if active {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                },
                                ButtonSize::Sm,
                                move |state: &mut S| state.accounts_mut().select_model(&id),
                            )
                            .checked(active),
                        );
                    }
                } else if !ai.models_loading {
                    model_row = model_row.child(
                        text("Default model")
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    );
                }
                body = body.child(lists::horizontal_scroll().child(model_row));
            }

            // Command validation and status.
            let backend_name = ai
                .effective_backend()
                .map(|backend| backend.name.clone())
                .unwrap_or_else(|| "AI tool".into());
            let command_status = ai.command_status.clone();
            let command_edit = ai.command.clone();
            let command_input =
                rune::text_input(&command_edit, typography::style("text-control", scale))
                    .key("ai-command-field")
                    .label("Command")
                    .role(a11y::TEXTBOX)
                    .single_line()
                    .grow(1.0)
                    .color(p.fg())
                    .placeholder("Leave empty to find the program", p.fg_subtle())
                    .on_edit(|state: &mut S| &mut state.accounts_mut().ai.command);
            body = body.child(
                col()
                    .w_full()
                    .gap(metrics::space::S1)
                    .child(
                        text("Command")
                            .font(typography::style("text-label", scale))
                            .color(p.fg_muted()),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(metrics::space::S2)
                            .center_y()
                            .child(primitives::field_shell(
                                p,
                                command_input,
                                command_status.tone_key() == "danger",
                            ))
                            .child(primitives::button(
                                p,
                                "Check command",
                                ButtonVariant::Secondary,
                                ButtonSize::Sm,
                                |state: &mut S| {
                                    state.accounts_mut().validate_ai_command();
                                },
                            )),
                    )
                    .child(
                        text(command_status.label(&backend_name))
                            .font(typography::style("text-caption", scale))
                            .color(match command_status.tone_key() {
                                "ok" => p.success(),
                                "danger" => p.danger(),
                                _ => p.fg_subtle(),
                            })
                            .wrap(),
                    ),
            );
        }
    }
    primitives::card(p)
        .key("ai-card")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            text("AI in Mailbox")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(body)
}

fn backend_badge(p: &Palette, state: BackendState, scale: f32) -> El {
    let tone = match state {
        BackendState::Ready => BadgeTone::Success,
        BackendState::SignedOut => BadgeTone::Warning,
        BackendState::Missing => BadgeTone::Danger,
        BackendState::Unknown | BackendState::Unavailable => BadgeTone::Outline,
    };
    primitives::badge(p, state.label(), tone, scale)
}

fn agents_card<S: AccountsHost + 'static>(p: &Palette, state: &AccountsState, scale: f32) -> El {
    let mut card = primitives::card(p)
        .key("agents-list-card")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text("Agents")
                        .font(typography::style("text-subtitle", scale))
                        .color(p.fg())
                        .grow(1.0),
                )
                .child(primitives::button_with_icon(
                    p,
                    "plus",
                    "Connect an agent",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().open_agent_connect(),
                )),
        );
    if state.ai.agents.is_empty() {
        card = card.child(
            text("No agents yet. Connect an agent to let it use your mail and calendar.")
                .font(typography::style("text-body", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
        return card;
    }
    for agent in &state.ai.agents {
        let status = state.ai.agent_status_label(agent);
        let tone = if !state.ai.enabled {
            BadgeTone::Neutral
        } else if agent.connected {
            BadgeTone::Success
        } else {
            BadgeTone::Outline
        };
        let mut line = row()
            .key(format!("agent-row-{}", agent.id))
            .w_full()
            .h(40.0)
            .gap(metrics::space::S2)
            .center_y()
            .child(icons::icon("bot", 16.0, p.fg_muted()))
            .child(
                text(agent.name.clone())
                    .font(typography::style("text-control", scale))
                    .color(p.fg())
                    .grow(1.0),
            );
        let id = agent.id;
        if agent.used > 0 {
            line = line.child(
                text(format!("Used {} times", agent.used))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        }
        card = card.child(
            line.child(primitives::badge(p, status, tone, scale))
                .child(primitives::button(
                    p,
                    "Open",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().open_agent(id);
                    },
                )),
        );
    }
    card.child(
        text("Agents never add or remove accounts, read credentials or change Settings > AI.")
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle())
            .wrap(),
    )
}

fn agent_table<S: AccountsHost + 'static>(p: &Palette, state: &AccountsState, scale: f32) -> El {
    let columns = state.agent_columns();
    let cols = agent_access::cols(&columns, "All", "Later");
    let current = state.agent_preset();
    let mut card = primitives::card(p)
        .key("agent-access-card")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            text("Agent access")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(
            text("One box for each action and account. Later is what a new agent gets.")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    let mut presets = row().w_full().gap(metrics::space::S2).center_y();
    for preset in ["read", "organize", "all"] {
        let active = current == preset;
        presets = presets.child(
            primitives::button(
                p,
                preset_label(preset),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
                ButtonSize::Sm,
                move |state: &mut S| state.accounts_mut().choose_agent_preset(preset),
            )
            .checked(active),
        );
    }
    presets = presets.child(primitives::badge(
        p,
        format!("Preset: {}", preset_label(current)),
        BadgeTone::Outline,
        scale,
    ));
    card = card.child(presets);
    let table_rows = agent_access::rows();
    for table_row in &table_rows {
        let mut line = row()
            .key(format!("agent-access-row-{}", table_row.key))
            .w_full()
            .min_h(28.0)
            .gap(metrics::space::S1)
            .center_y()
            .child(
                text(row_label(table_row.key))
                    .font(if table_row.action {
                        typography::style("text-control", scale)
                    } else {
                        typography::style("text-label", scale)
                    })
                    .color(if table_row.action {
                        p.fg()
                    } else {
                        p.fg_muted()
                    })
                    .grow(1.0)
                    .truncate(),
            );
        for column in &cols {
            let cell_state = state.agent_cell(table_row.key, &column.key);
            line = line.child(access_box::<S>(
                p,
                table_row.key,
                &column.key,
                &column.name,
                cell_state,
                scale,
            ));
        }
        card = card.child(line);
    }
    if let Some(note) = &state.ai.note {
        card = card.child(
            text(note.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    }
    card
}

fn access_box<S: AccountsHost + 'static>(
    p: &Palette,
    row_key: &'static str,
    col_key: &str,
    col_name: &str,
    cell_state: CellState,
    scale: f32,
) -> El {
    let clickable = !matches!(cell_state, CellState::Na | CellState::Locked);
    let active = cell_state == CellState::On;
    let fill = match cell_state {
        CellState::On | CellState::Mixed => p.accent_soft(),
        CellState::Off => p.surface(),
        CellState::Locked => p.surface_hover(),
        CellState::Na => Color::TRANSPARENT,
    };
    let symbol = match cell_state {
        CellState::On => "on",
        CellState::Off => "off",
        CellState::Locked => "locked",
        CellState::Mixed => "mixed",
        CellState::Na => "-",
    };
    let mut boxed = row()
        .key(format!("agent-cell-{row_key}-{col_key}"))
        .w(72.0)
        .h(24.0)
        .radius(metrics::radius::SM)
        .center()
        .role("checkbox")
        .label(format!("{} for {}", row_label(row_key), col_name))
        .description(symbol.to_string())
        .checked(active)
        .fill(fill);
    if cell_state != CellState::Na {
        boxed = boxed.border(1.0, if active { p.accent_solid() } else { p.line_strong() });
    }
    if clickable {
        let column = col_key.to_string();
        boxed = boxed
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed())
            .on_press(move |state: &mut S| {
                state.accounts_mut().toggle_agent(row_key, &column);
            });
    }
    let fg = match cell_state {
        CellState::On | CellState::Mixed => p.accent_on_soft(),
        CellState::Locked | CellState::Na => p.fg_subtle(),
        CellState::Off => p.fg_muted(),
    };
    boxed.child(
        text(symbol.to_string())
            .font(typography::style("text-caption", scale))
            .color(fg),
    )
}

// ---- Agent detail, connect and command pages ----

fn agent_detail_view<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let Some(id) = state.selected_agent else {
        return col().key("agent-detail-missing").padding(metrics::space::S6);
    };
    let Some(agent) = state.ai.agents.iter().find(|agent| agent.id == id).cloned() else {
        return col().key("agent-detail-missing").padding(metrics::space::S6);
    };
    let detail = state.agent_details.get(&id).cloned();
    let allowed = state.ai.enabled && state.ai.agents_allowed;
    let status = state.ai.agent_status_label(&agent);

    let mut inner = col()
        .w_full()
        .max_w(metrics::size::READER_COLUMN_MAX)
        .self_center()
        .px(metrics::space::S8)
        .py(metrics::space::S6)
        .gap(metrics::space::S4)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::button(
                    p,
                    "‹ AI",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().close_agent(),
                ))
                .child(icons::icon("bot", 18.0, p.fg_muted()))
                .child(
                    text(agent.name.clone())
                        .font(typography::style("text-heading", scale))
                        .color(p.fg())
                        .grow(1.0),
                )
                .child(
                    primitives::badge(
                        p,
                        status,
                        if !allowed {
                            BadgeTone::Neutral
                        } else if agent.connected {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Outline
                        },
                        scale,
                    ),
                ),
        );
    if !allowed {
        inner = inner.child(
            primitives::card(p)
                .key("agent-access-paused")
                .w_full()
                .padding(metrics::space::S3)
                .gap(metrics::space::S2)
                .child(
                    text("Agent access is off")
                        .font(typography::style("text-label", scale))
                        .color(p.warning()),
                )
                .child(
                    text(format!(
                        "{} cannot connect while agent access is off. This setting is for all agents.",
                        agent.name
                    ))
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted())
                    .wrap(),
                )
                .child(primitives::button(
                    p,
                    "Turn on agent access",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().set_agents_allowed(true),
                )),
        );
    }
    inner = inner.child(agent_table::<S>(p, state, scale));

    // Recent activity with Undo and Open.
    let activity = state.agent_activity(id).to_vec();
    if !activity.is_empty() {
        let all = detail
            .as_ref()
            .is_some_and(|detail| detail.all_activity);
        let shown = if all {
            activity.clone()
        } else {
            activity.iter().take(4).cloned().collect::<Vec<_>>()
        };
        let mut card = primitives::card(p)
            .key("agent-activity-card")
            .w_full()
            .padding(metrics::space::S3)
            .gap(metrics::space::S2)
            .child(
                text("Recent activity")
                    .font(typography::style("text-subtitle", scale))
                    .color(p.fg()),
            )
            .child(
                text("Mailbox keeps 30 days of what each agent did.")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            );
        for row in shown {
            let activity_id = row.id;
            let mut line = row_el::<S>(p, row.clone(), id, scale);
            if row.undoable && !row.undone {
                line = line.child(primitives::button(
                    p,
                    "Undo",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().undo_agent_activity(id, activity_id);
                    },
                ));
            }
            if !row.undoable && row.open.is_some() && !row.undone {
                let target_id = activity_id;
                line = line.child(primitives::button(
                    p,
                    "Open",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        state.accounts_mut().open_agent_activity(id, target_id);
                    },
                ));
            }
            card = card.child(line);
        }
        if !all && activity.len() > 4 {
            card = card.child(primitives::button(
                p,
                "Show all activity",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                move |state: &mut S| {
                    state.accounts_mut().show_all_agent_activity(id);
                },
            ));
        }
        if let Some(target) = &state.last_activity_opened {
            card = card.child(
                text(format!("Opened {target}"))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        }
        inner = inner.child(card);
    }

    // Connection: a new key, remove.
    let key_made = detail
        .map(|detail| detail.key_made)
        .unwrap_or_else(|| "today".into());
    inner = inner.child(
        primitives::card(p)
            .key("agent-connection-card")
            .w_full()
            .padding(metrics::space::S3)
            .gap(metrics::space::S2)
            .child(
                text("Connection")
                    .font(typography::style("text-subtitle", scale))
                    .color(p.fg()),
            )
            .child(
                text(format!(
                    "Key made on {key_made}. A new key stops the old command."
                ))
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
            )
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(primitives::button(
                        p,
                        "Make a new key",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        move |state: &mut S| {
                            state.accounts_mut().generate_agent_key(id);
                        },
                    ))
                    .child(spacer())
                    .child(primitives::button_with_icon(
                        p,
                        "trash",
                        "Remove agent",
                        ButtonVariant::Danger,
                        ButtonSize::Sm,
                        move |state: &mut S| {
                            state.accounts_mut().request_remove_agent(id);
                        },
                    )),
            ),
    );

    col()
        .key("agent-detail-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(lists::page_scroll().child(inner))
}

fn row_el<S: AccountsHost + 'static>(
    p: &Palette,
    activity: AgentActivity,
    _agent_id: u64,
    scale: f32,
) -> El {
    row()
        .w_full()
        .min_h(32.0)
        .gap(metrics::space::S2)
        .center_y()
        .child(icons::icon("clock", 14.0, p.fg_muted()))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(activity.text.clone())
                        .font(typography::style("text-control", scale))
                        .color(if activity.undone {
                            p.fg_subtle()
                        } else {
                            p.fg()
                        })
                        .truncate(),
                )
                .child(
                    text(format!("{} · {}", activity.account, activity.at))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                ),
        )
}

fn connect_access_box<S: AccountsHost + 'static>(
    p: &Palette,
    row_key: &'static str,
    col_key: &str,
    col_name: &str,
    cell_state: CellState,
    scale: f32,
) -> El {
    let clickable = !matches!(cell_state, CellState::Na | CellState::Locked);
    let active = cell_state == CellState::On;
    let fill = match cell_state {
        CellState::On | CellState::Mixed => p.accent_soft(),
        CellState::Off => p.surface(),
        CellState::Locked => p.surface_hover(),
        CellState::Na => Color::TRANSPARENT,
    };
    let symbol = match cell_state {
        CellState::On => "on",
        CellState::Off => "off",
        CellState::Locked => "locked",
        CellState::Mixed => "mixed",
        CellState::Na => "-",
    };
    let fg = match cell_state {
        CellState::On | CellState::Mixed => p.accent_on_soft(),
        CellState::Locked | CellState::Na => p.fg_subtle(),
        CellState::Off => p.fg_muted(),
    };
    let mut boxed = row()
        .key(format!("connect-cell-{row_key}-{col_key}"))
        .w(72.0)
        .h(24.0)
        .radius(metrics::radius::SM)
        .center()
        .role("checkbox")
        .label(format!("{} for {}", row_label(row_key), col_name))
        .description(symbol.to_string())
        .checked(active)
        .fill(fill)
        .child(
            text(symbol.to_string())
                .font(typography::style("text-caption", scale))
                .color(fg),
        );
    if clickable {
        let column = col_key.to_string();
        boxed = boxed
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .on_press(move |state: &mut S| {
                state
                    .accounts_mut()
                    .toggle_agent_connect_cell(row_key, &column);
            });
    }
    boxed
}

fn agent_connect_view<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let kind = state.agent_connect_kind.clone();
    let name = state.agent_connect_display_name();
    let columns = state.agent_columns();
    let cols = agent_access::cols(&columns, "All", "Later");
    let table_rows = agent_access::rows();
    let create_ready = !name.trim().is_empty();

    let mut kind_row = row().w_full().gap(metrics::space::S2).center_y();
    for (value, label) in AGENT_KINDS {
        let active = kind.as_str() == *value;
        let chosen = (*value).to_string();
        kind_row = kind_row.child(
            primitives::button(
                p,
                *label,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                ButtonSize::Sm,
                move |state: &mut S| {
                    state.accounts_mut().set_agent_connect_kind(&chosen);
                },
            )
            .checked(active),
        );
    }
    let name_edit = state.agent_connect_name.clone();
    let name_input = rune::text_input(&name_edit, typography::style("text-control", scale))
        .key("agent-connect-name")
        .label("Agent name")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("Agent name", p.fg_subtle())
        .on_edit(|state: &mut S| &mut state.accounts_mut().agent_connect_name);

    let mut inner = col()
        .w_full()
        .max_w(metrics::size::READER_COLUMN_MAX)
        .self_center()
        .px(metrics::space::S8)
        .py(metrics::space::S6)
        .gap(metrics::space::S4)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::button(
                    p,
                    "‹ AI",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().close_agent_connect(),
                ))
                .child(
                    text("Connect an agent")
                        .font(typography::style("text-heading", scale))
                        .color(p.fg())
                        .grow(1.0),
                ),
        )
        .child(
            text("Choose the agent and what it can use.")
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        )
        .child(
            primitives::card(p)
                .key("agent-connect-card")
                .w_full()
                .padding(metrics::space::S3)
                .gap(metrics::space::S2)
                .child(
                    text("Agent")
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(lists::horizontal_scroll().child(kind_row)),
        );
    if kind.as_str() == "other" {
        inner = inner.child(
            primitives::card(p)
                .key("agent-connect-name-card")
                .w_full()
                .padding(metrics::space::S3)
                .gap(metrics::space::S2)
                .child(
                    text("Name")
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(primitives::field_shell(p, name_input, false)),
        );
    }

    let mut access_card = primitives::card(p)
        .key("agent-connect-access-card")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            text("Access")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(
            text("Start with Read only. The agent’s AI provider sees what it reads.")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    let mut presets = row().w_full().gap(metrics::space::S2).center_y();
    for (value, label) in [
        ("read", "Read only"),
        ("organize", "Read and organize"),
        ("all", "Everything"),
    ] {
        presets = presets.child(primitives::button(
            p,
            label,
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut S| {
                state.accounts_mut().choose_agent_connect_preset(value);
            },
        ));
    }
    access_card = access_card.child(presets);
    for table_row in &table_rows {
        let mut line = row()
            .key(format!("connect-access-row-{}", table_row.key))
            .w_full()
            .min_h(28.0)
            .gap(metrics::space::S1)
            .center_y()
            .child(
                text(row_label(table_row.key))
                    .font(if table_row.action {
                        typography::style("text-control", scale)
                    } else {
                        typography::style("text-label", scale)
                    })
                    .color(if table_row.action {
                        p.fg()
                    } else {
                        p.fg_muted()
                    })
                    .grow(1.0)
                    .truncate(),
            );
        for column in &cols {
            let cell_state = state.agent_connect_cell(table_row.key, &column.key);
            line = line.child(connect_access_box::<S>(
                p,
                table_row.key,
                &column.key,
                &column.name,
                cell_state,
                scale,
            ));
        }
        access_card = access_card.child(line);
    }
    inner = inner.child(access_card);
    inner = inner.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(spacer())
            .child(primitives::button(
                p,
                "Cancel",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| state.accounts_mut().close_agent_connect(),
            ))
            .child(primitives::button(
                p,
                "Make command",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    state.accounts_mut().submit_agent_connect();
                },
            )),
    );
    if !create_ready {
        inner = inner.child(
            text("Enter a name for the agent.")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    col()
        .key("agent-connect-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(lists::page_scroll().child(inner))
}

fn agent_command_view<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let Some(info) = state.pending_command.clone() else {
        return col().key("agent-command-empty").padding(metrics::space::S6);
    };
    let connected = state.agent_is_connected(info.agent_id);
    let copied = state.copied_text.as_deref() == Some(info.display_text().as_str());
    let is_other = info.kind.as_str() == "other";
    let text_value = info.display_text();
    let inner = col()
        .w_full()
        .max_w(metrics::size::READER_COLUMN_MAX)
        .self_center()
        .px(metrics::space::S8)
        .py(metrics::space::S6)
        .gap(metrics::space::S4)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::button(
                    p,
                    "‹ AI",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().close_agent_command(),
                ))
                .child(
                    text(format!("Connect {}", info.name))
                        .font(typography::style("text-heading", scale))
                        .color(p.fg())
                        .grow(1.0),
                ),
        )
        .child(
            text(format!(
                "Mailbox made a key for {} with the access you chose.",
                info.name
            ))
            .font(typography::style("text-body", scale))
            .color(p.fg_muted())
            .wrap(),
        )
        .child(
            primitives::card(p)
                .key("agent-command-card")
                .w_full()
                .padding(metrics::space::S3)
                .gap(metrics::space::S2)
                .child(
                    text(if is_other && !info.one_command {
                        "Add this to your agent’s MCP settings"
                    } else {
                        "Run this command once in a terminal"
                    })
                    .font(typography::style("text-label", scale))
                    .color(p.fg()),
                )
                .child(
                    text(if is_other && !info.one_command {
                        "Paste it in the MCP settings of the agent (in most agents, a file named mcp.json). The key is for this agent only, and Mailbox shows it only now."
                    } else {
                        "The key is for this agent only. Mailbox shows the key only now."
                    })
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(
                            text(text_value.clone())
                                .font(typography::style("text-control", scale))
                                .color(p.fg())
                                .grow(1.0)
                                .wrap(),
                        )
                        .child(primitives::button_with_icon(
                            p,
                            "copy",
                            if copied { "Copied" } else { "Copy" },
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            move |state: &mut S| {
                                S::copy_text(state, text_value.clone());
                            },
                        )),
                ),
        );
    let toggle = if is_other {
        primitives::button(
            p,
            if info.one_command {
                "Show as MCP settings"
            } else {
                "Show as one command"
            },
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |state: &mut S| {
                state.accounts_mut().toggle_agent_command_one();
            },
        )
    } else {
        row()
    };
    let status_card = primitives::card(p)
        .key("agent-command-status")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(icons::icon(
                    if connected { "check" } else { "clock" },
                    16.0,
                    if connected { p.success() } else { p.fg_muted() },
                ))
                .child(
                    text(if connected {
                        format!("{} is connected", info.name)
                    } else {
                        format!("Waiting for {}", info.name)
                    })
                    .font(typography::style("text-label", scale))
                    .color(p.fg())
                    .grow(1.0),
                )
                .child(
                    primitives::badge(
                        p,
                        if connected { "Connected" } else { "Waiting" },
                        if connected {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Outline
                        },
                        scale,
                    ),
                ),
        )
        .child(
            text(if connected {
                "It can use Mailbox now, with the access you chose."
            } else {
                "You can close this page. The agent shows in the list when it connects."
            })
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle())
            .wrap(),
        );
    let footer = row()
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(toggle)
        .child(spacer())
        .child(primitives::button(
            p,
            if connected { "Done" } else { "Close" },
            if connected {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Md,
            |state: &mut S| state.accounts_mut().close_agent_command(),
        ));
    col()
        .key("agent-command-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            lists::page_scroll().child(
                inner
                    .child(status_card)
                    .child(footer),
            ),
        )
}

// ---- Onboarding wizard and remove confirmation ----

fn wizard_overlay<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let Some(w) = s.accounts().wizard() else {
        return col();
    };
    let step = w.step;
    let title = step.title();
    let mut panel = col()
        .key("accounts-wizard")
        .w_frac(0.5)
        .min_w(420.0)
        .max_w(560.0)
        .h_frac(0.86)
        .min_h(0.0)
        .fill(p.surface_raised())
        .radius(metrics::radius::XL)
        .clip_rounded(metrics::radius::XL)
        .border(1.0, p.line())
        .role(a11y::DIALOG)
        .label(title.to_string())
        .modal(true, |state: &mut S| state.accounts_mut().cancel_wizard())
        .child(
            row()
                .key("wizard-header")
                .w_full()
                .h(48.0)
                .px(metrics::space::S4)
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(title.to_string())
                        .font(typography::style("text-heading", scale))
                        .color(p.fg()),
                )
                .child(spacer())
                .child(primitives::icon_button(
                    p,
                    "x",
                    "Close",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().cancel_wizard(),
                )),
        )
        .child(primitives::separator(p))
        .child(
            lists::vertical_scroll()
                .key("wizard-scroll")
                .child(wizard_body::<S>(s, p, scale)),
        )
        .child(primitives::separator(p))
        .child(wizard_footer::<S>(p, step, w, scale));
    if step == WizardStep::Failed {
        panel = panel.border(1.0, p.danger());
    }
    overlay::scrim(p, primitives::apply_shadow(panel, p.shadow_popover()))
}

fn wizard_body<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let Some(w) = s.accounts().wizard() else {
        return col();
    };
    let scanner_rows = s.accounts().scanner_rows.clone();
    let scanning = s.accounts().is_scanning();
    let address_invalid = w.error.is_some() && w.step == WizardStep::Address;
    let body = match w.step {
        WizardStep::Welcome => col()
            .w_full()
            .gap(metrics::space::S2)
            .child(
                text("Add your first account")
                    .font(typography::style("text-subtitle", scale))
                    .color(p.fg()),
            )
            .child(
                text("Read Gmail, Outlook, iCloud and all your other mail in one fast inbox. Mailbox keeps your mail on this computer.")
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted())
                    .wrap(),
            ),
        WizardStep::ChooseProvider => {
            let mut list = col().w_full().gap(metrics::space::S2);
            for provider in Provider::ALL {
                list = list.child(
                    primitives::button_with_icon(
                        p,
                        provider.icon(),
                        provider.name(),
                        ButtonVariant::Secondary,
                        ButtonSize::Md,
                        move |state: &mut S| state.accounts_mut().wizard_choose_provider(provider),
                    )
                    .key(format!("provider-{}", provider.key()))
                    .w_full(),
                );
            }
            list.child(
                text("Mailbox finds the server settings from your address.")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            )
        }
        WizardStep::Address => col()
            .w_full()
            .gap(metrics::space::S3)
            .child(
                text("Mailbox finds the settings of your provider.")
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted())
                    .wrap(),
            )
            .child(wizard_field::<S>(
                p,
                "Email address",
                "wizard-email",
                "name@example.com",
                &w.address,
                address_invalid,
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().address,
            )),
        WizardStep::Looking => col()
            .w_full()
            .gap(metrics::space::S2)
            .child(
                text("Looking for your provider")
                    .font(typography::style("text-subtitle", scale))
                    .color(p.fg()),
            )
            .child(
                text(format!(
                    "Mailbox is checking the mail settings for {}.",
                    w.address.text.trim()
                ))
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
            ),
        WizardStep::SignIn => {
            let mut section = col().w_full().gap(metrics::space::S3);
            if w.provider.browser_sign_in() {
                let url = w.authorize_url();
                let browser = w.browser;
                section = section
                    .child(
                        text(format!("Sign in with {}", w.provider.name()))
                            .font(typography::style("text-control", scale))
                            .color(p.fg()),
                    )
                    .child(
                        text(w.browser_message())
                            .font(typography::style("text-body", scale))
                            .color(if browser.is_error() || browser == BrowserSignIn::Cancelled {
                                p.danger()
                            } else {
                                p.fg_muted()
                            })
                            .wrap(),
                    )
                    .child(
                        text(format!("Browser sign-in: {}", browser.headline()))
                            .font(typography::style("text-label", scale))
                            .color(p.fg()),
                    );
                if !url.is_empty() {
                    section = section.child(
                        text(url.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .wrap(),
                    );
                }
                let open_url = url.clone();
                section = section.child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(primitives::button(
                            p,
                            "Open browser",
                            ButtonVariant::Primary,
                            ButtonSize::Sm,
                            move |state: &mut S| {
                                let real = state.accounts().is_real();
                                let target = if real {
                                    String::new()
                                } else if open_url.is_empty() {
                                    state
                                        .accounts_mut()
                                        .wizard_mut()
                                        .authorize_url()
                                } else {
                                    open_url.clone()
                                };
                                state.accounts_mut().wizard_browser_open(target.clone());
                                if !real {
                                    S::open_url(state, target);
                                }
                            },
                        ))
                        .child(primitives::button(
                            p,
                            "Cancel sign-in",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |state: &mut S| state.accounts_mut().wizard_browser_cancel(),
                        )),
                );
                if browser.is_error() || browser == BrowserSignIn::Cancelled {
                    section = section.child(primitives::button(
                        p,
                        "Try another sign-in",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        |state: &mut S| state.accounts_mut().wizard_browser_retry(),
                    ));
                }
                if browser == BrowserSignIn::Waiting {
                    section = section.child(
                        text(format!("Waiting for {}…", w.provider.name()))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    );
                }
            } else {
                let note = if w.provider == Provider::Proton {
                    "Proton Mail works through Proton Mail Bridge on this computer. Enter the Bridge password."
                } else {
                    "Enter the app password for this account."
                };
                if w.provider == Provider::Proton {
                    if let Some(cert) = &w.bridge_certificate {
                        let trusted = w.bridge_trusted;
                        let declined = w.bridge_declined;
                        let fingerprint = cert.fingerprint.clone();
                        let host = cert.host.clone();
                        let valid_from = cert.valid_from.clone();
                        let valid_to = cert.valid_to.clone();
                        section = section
                            .child(
                                text("Bridge certificate".to_string())
                                    .font(typography::style("text-control", scale))
                                    .color(p.fg()),
                            )
                            .child(
                                text(format!("Host: {host}"))
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_muted()),
                            )
                            .child(
                                text(format!("Fingerprint: {fingerprint}"))
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_muted())
                                    .wrap(),
                            )
                            .child(
                                text(format!("Valid from {valid_from} to {valid_to}"))
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_muted())
                                    .wrap(),
                            )
                            .child(
                                text(if declined {
                                    "You did not trust this certificate. Mailbox stays paused."
                                } else if trusted {
                                    "You trusted this certificate."
                                } else {
                                    "Trust it only when you know Bridge made it."
                                })
                                .font(typography::style("text-caption", scale))
                                .color(if declined { p.danger() } else { p.fg_muted() })
                                .wrap(),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .gap(metrics::space::S2)
                                    .center_y()
                                    .child(primitives::button(
                                        p,
                                        "Trust the new certificate",
                                        if trusted { ButtonVariant::Ghost } else { ButtonVariant::Primary },
                                        ButtonSize::Sm,
                                        |state: &mut S| {
                                            state.accounts_mut().wizard_trust_bridge();
                                        },
                                    ).checked(trusted))
                                    .child(primitives::button(
                                        p,
                                        "Do not trust",
                                        ButtonVariant::Danger,
                                        ButtonSize::Sm,
                                        |state: &mut S| {
                                            state.accounts_mut().wizard_decline_bridge();
                                        },
                                    ).checked(declined))
                                    .child(primitives::button(p, "Open Bridge", ButtonVariant::Secondary, ButtonSize::Sm, |state: &mut S| {
                                        state.accounts_mut().wizard_open_bridge();
                                        S::open_bridge(state);
                                    })),
                            );
                    } else {
                        section = section.child(primitives::button(
                            p,
                            "Open Bridge",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |state: &mut S| {
                                state.accounts_mut().wizard_open_bridge();
                                S::open_bridge(state);
                            },
                        ));
                    }
                }
                section = section
                    .child(
                        text(format!("Sign in to {}", w.provider.name()))
                            .font(typography::style("text-control", scale))
                            .color(p.fg()),
                    )
                    .child(
                        text(note)
                            .font(typography::style("text-body", scale))
                            .color(p.fg_muted())
                            .wrap(),
                    )
                    .child(wizard_secret_field::<S>(
                        p,
                        "Password",
                        "wizard-sign-in-text",
                        "App password",
                        &w.sign_in_text,
                        w.error.is_some(),
                        scale,
                        |state: &mut S| &mut state.accounts_mut().wizard_mut().sign_in_text,
                    ));
            }
            section
        }
        WizardStep::ImapSmtp => col()
            .w_full()
            .gap(metrics::space::S3)
            .child(
                text(format!("Server settings for {}", w.provider.name()))
                    .font(typography::style("text-control", scale))
                    .color(p.fg()),
            )
            .child(
                text("Your provider's help pages list the IMAP and SMTP server names and ports.")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            )
            .child(wizard_field::<S>(
                p,
                "User name",
                "wizard-username",
                "name@example.com",
                &w.username,
                w.error.is_some(),
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().username,
            ))
            .child(wizard_secret_field::<S>(
                p,
                "Password",
                "wizard-password",
                "App password",
                &w.manual_password,
                w.error.is_some(),
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().manual_password,
            ))
            .child(wizard_field::<S>(
                p,
                "IMAP server",
                "wizard-imap-host",
                "imap.example.com",
                &w.imap_host,
                w.error.is_some(),
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().imap_host,
            ))
            .child(wizard_field::<S>(
                p,
                "IMAP port",
                "wizard-imap-port",
                "993",
                &w.imap_port,
                false,
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().imap_port,
            ))
            .child(wizard_field::<S>(
                p,
                "SMTP server",
                "wizard-smtp-host",
                "smtp.example.com",
                &w.smtp_host,
                w.error.is_some(),
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().smtp_host,
            ))
            .child(wizard_field::<S>(
                p,
                "SMTP port",
                "wizard-smtp-port",
                "465",
                &w.smtp_port,
                false,
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().smtp_port,
            ))
            .child(wizard_field::<S>(
                p,
                "Sent folder",
                "wizard-sent-folder",
                "Sent",
                &w.sent_folder,
                false,
                scale,
                |state: &mut S| &mut state.accounts_mut().wizard_mut().sent_folder,
            ))
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(primitives::button(
                        p,
                        format!("IMAP security: {}", w.imap_security.label()),
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        |state: &mut S| state.accounts_mut().wizard_toggle_imap_security(),
                    ))
                    .child(primitives::button(
                        p,
                        format!("SMTP security: {}", w.smtp_security.label()),
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        |state: &mut S| state.accounts_mut().wizard_toggle_smtp_security(),
                    )),
            ),
        WizardStep::ImportChoose => {
            let mut list = col()
                .w_full()
                .gap(metrics::space::S2)
                .child(
                    text(if scanning && scanner_rows.is_empty() {
                        "Mailbox is looking for accounts in other mail apps on this computer."
                    } else {
                        "Mailbox found accounts in other mail apps on this computer."
                    })
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted())
                        .wrap(),
                );
            for (index, scanner) in scanner_rows.iter().enumerate() {
                let addable = scanner
                    .imports
                    .iter()
                    .filter(|row| row.addable)
                    .count();
                let status = scanner.status.label();
                let app = scanner.app.clone();
                let profiles = scanner.profile_count;
                list = list.child(
                    row()
                        .key(format!("scanner-row-{}", scanner.key))
                        .w_full()
                        .min_h(40.0)
                        .px(metrics::space::S3)
                        .gap(metrics::space::S2)
                        .radius(metrics::radius::MD)
                        .center_y()
                        .fill(p.surface())
                        .border(1.0, p.line())
                        .child(icons::icon("download", 14.0, p.fg_muted()))
                        .child(
                            text(format!("{app}"))
                                .font(typography::style("text-label", scale))
                                .color(p.fg()),
                        )
                        .child(
                            text(format!(
                                "{} {}, {status}, {addable} addable",
                                profiles,
                                if profiles == 1 { "profile" } else { "profiles" }
                            ))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .grow(1.0),
                        )
                        .child(primitives::button(
                            p,
                            "Import",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            move |state: &mut S| {
                                state.accounts_mut().wizard_import_scanner_app(index);
                            },
                        )),
                );
            }
            for (index, import) in w.imports.iter().enumerate() {
                let checked = import.addable && import.checked;
                let addable = import.addable;
                let label = if addable {
                    format!("{}, {}", import.app, import.address)
                } else {
                    format!("{}, {} (not available)", import.app, import.address)
                };
                list = list.child(
                    row()
                        .key(format!("import-row-{}", import.key))
                        .w_full()
                        .min_h(40.0)
                        .px(metrics::space::S3)
                        .gap(metrics::space::S2)
                        .radius(metrics::radius::MD)
                        .center_y()
                        .role("checkbox")
                        .label(label)
                        .checked(checked)
                        .fill(if checked {
                            p.accent_soft()
                        } else {
                            p.surface()
                        })
                        .border(1.0, if checked { p.accent_solid() } else { p.line() })
                        .focusable(addable)
                        .focus_ring(2.0, 2.0, p.accent_solid())
                        .on_press(move |state: &mut S| {
                            state.accounts_mut().wizard_toggle_import(index);
                        })
                        .child(icons::icon(
                            if checked { "check" } else { "mail" },
                            14.0,
                            if checked { p.accent_on_soft() } else { p.fg_subtle() },
                        ))
                        .child(
                            text(import.app.clone())
                                .font(typography::style("text-label", scale))
                                .color(p.fg()),
                        )
                        .child(
                            text(import.address.clone())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle())
                                .truncate()
                                .grow(1.0),
                        ),
                );
            }
            list.child(
                text("You sign in to each account here. Mailbox reads only the servers from the other app.")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
            )
        }
        WizardStep::ImportSignIn => {
            let mut section = col().w_full().gap(metrics::space::S3);
            if let Some(row) = w.current_import() {
                section = section
                    .child(
                        text(format!("Sign in to {}", row.address))
                            .font(typography::style("text-control", scale))
                            .color(p.fg()),
                    )
                    .child(
                        text(format!("Found in {}. Mailbox uses its servers.", row.app))
                            .font(typography::style("text-body", scale))
                            .color(p.fg_muted())
                            .wrap(),
                    );
                if !row.kind.browser_sign_in() {
                    section = section.child(wizard_field::<S>(
                        p,
                        "Password",
                        "wizard-import-text",
                        "Password for this account",
                        &w.sign_in_text,
                        w.error.is_some(),
                        scale,
                        |state: &mut S| &mut state.accounts_mut().wizard_mut().sign_in_text,
                    ));
                }
            }
            section
        }
        WizardStep::Calendar => {
            let (title, description) = w.calendar_copy();
            let mut section = col()
                .w_full()
                .gap(metrics::space::S3)
                .child(
                    text(title)
                        .font(typography::style("text-control", scale))
                        .color(p.fg()),
                )
                .child(
                    text(description)
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted())
                        .wrap(),
                )
                .child(
                    text(format!("Calendar type: {}", w.calendar_kind.label()))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                );
            match w.calendar_kind {
                CalendarKind::Gmail => {
                    section = section.child(
                        text("Mailbox uses the Google calendar connected to this account.")
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .wrap(),
                    );
                }
                CalendarKind::CalDav => {
                    section = section.child(wizard_field::<S>(
                        p,
                        "Calendar server",
                        "wizard-calendar-host",
                        "caldav.example.com",
                        &w.calendar_host,
                        w.calendar_error.is_some(),
                        scale,
                        |state: &mut S| &mut state.accounts_mut().wizard_mut().calendar_host,
                    ));
                }
                CalendarKind::OtherHost => {
                    section = section.child(wizard_field::<S>(
                        p,
                        "Calendar address",
                        "wizard-calendar-url",
                        "https://calendar.example.com",
                        &w.calendar_url,
                        w.calendar_error.is_some(),
                        scale,
                        |state: &mut S| &mut state.accounts_mut().wizard_mut().calendar_url,
                    ));
                }
                CalendarKind::Connect => {
                    section = section
                        .child(wizard_field::<S>(
                            p,
                            "Calendar address",
                            "wizard-calendar-url",
                            "https://calendar.example.com",
                            &w.calendar_url,
                            w.calendar_error.is_some(),
                            scale,
                            |state: &mut S| &mut state.accounts_mut().wizard_mut().calendar_url,
                        ))
                        .child(wizard_secret_field::<S>(
                            p,
                            "Calendar password",
                            "wizard-calendar-password",
                            "Calendar password",
                            &w.calendar_password,
                            w.calendar_error.is_some(),
                            scale,
                            |state: &mut S| &mut state.accounts_mut().wizard_mut().calendar_password,
                        ));
                }
                CalendarKind::PasswordOnly => {
                    section = section.child(wizard_secret_field::<S>(
                        p,
                        "Calendar password",
                        "wizard-calendar-password",
                        "Calendar password",
                        &w.calendar_password,
                        w.calendar_error.is_some(),
                        scale,
                        |state: &mut S| &mut state.accounts_mut().wizard_mut().calendar_password,
                    ));
                }
            }
            if let Some(error) = &w.calendar_error {
                section = section.child(
                    text(error.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.danger())
                        .wrap(),
                );
            }
            section.child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(primitives::button(
                        p,
                        "Skip the calendar",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        |state: &mut S| state.accounts_mut().wizard_calendar_skip(),
                    ))
                    .child(primitives::button(
                        p,
                        "Connect calendar",
                        ButtonVariant::Primary,
                        ButtonSize::Sm,
                        |state: &mut S| {
                            state.accounts_mut().wizard_calendar_submit();
                        },
                    )),
            )
        }
        WizardStep::Success => {
            let has_id = w.added_id.is_some();
            let mut section = col()
                .w_full()
                .gap(metrics::space::S2)
                .child(icons::icon("check", 28.0, p.success()))
                .child(
                    text("Your account is ready")
                        .font(typography::style("text-subtitle", scale))
                        .color(p.fg()),
                )
                .child(
                    text("Mailbox starts syncing your mail now. You can change the name, color and order later in Settings.")
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted())
                        .wrap(),
                );
            if has_id && !w.calendar_connected && !w.calendar_skipped {
                section = section.child(primitives::button_with_icon(
                    p,
                    "calendar",
                    "Set up calendar",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |state: &mut S| state.accounts_mut().wizard_open_calendar(),
                ));
            }
            section
        }
        WizardStep::Failed => col()
            .w_full()
            .gap(metrics::space::S2)
            .child(icons::icon("alert", 28.0, p.danger()))
            .child(
                text("Mailbox could not connect")
                    .font(typography::style("text-subtitle", scale))
                    .color(p.fg()),
            )
            .child(
                text(w.error.clone().unwrap_or_else(|| "Check the settings, then try again.".into()))
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted())
                    .wrap(),
            ),
    };
    let mut section = col()
        .key("wizard-body")
        .w_full()
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .child(
            text(format!("Step {}", w.step.number()))
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
        .child(body);
    if let Some(error) = &w.error {
        if w.step != WizardStep::Failed {
            section = section.child(
                text(error.clone())
                    .key("wizard-error")
                    .font(typography::style("text-caption", scale))
                    .color(p.danger())
                    .wrap(),
            );
        }
    }
    section
}

fn wizard_field<S: AccountsHost + 'static>(
    p: &Palette,
    label: &str,
    key: &'static str,
    placeholder: &str,
    edit: &TextEdit,
    invalid: bool,
    scale: f32,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_string())
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder.to_string(), p.fg_subtle())
        .on_edit(access);
    col()
        .w_full()
        .gap(metrics::space::S1)
        .child(
            text(label.to_string())
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
        .child(primitives::field_shell(p, input, invalid))
}

fn wizard_secret_field<S: AccountsHost + 'static>(
    p: &Palette,
    label: &str,
    key: &'static str,
    placeholder: &str,
    edit: &TextEdit,
    invalid: bool,
    scale: f32,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_string())
        .role(a11y::TEXTBOX)
        .single_line()
        .secure()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder.to_string(), p.fg_subtle())
        .on_edit(access);
    col()
        .w_full()
        .gap(metrics::space::S1)
        .child(
            text(label.to_string())
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
        .child(primitives::field_shell(p, input, invalid))
}

fn wizard_footer<S: AccountsHost + 'static>(
    p: &Palette,
    step: WizardStep,
    w: &WizardState,
    scale: f32,
) -> El {
    let mut actions = row()
        .key("wizard-footer")
        .w_full()
        .min_h(56.0)
        .padding(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y();
    let back = matches!(
        step,
        WizardStep::ChooseProvider
            | WizardStep::Address
            | WizardStep::Looking
            | WizardStep::SignIn
            | WizardStep::ImapSmtp
            | WizardStep::ImportChoose
            | WizardStep::ImportSignIn
            | WizardStep::Calendar
            | WizardStep::Failed
    );
    if back {
        actions = actions.child(primitives::button(
            p,
            "Back",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |state: &mut S| state.accounts_mut().wizard_back(),
        ));
    }
    if step == WizardStep::ChooseProvider {
        actions = actions.child(primitives::button_with_icon(
            p,
            "download",
            "Import from another app",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |state: &mut S| {
                let rows = S::scanner_rows(state);
                if !rows.is_empty() {
                    state.accounts_mut().set_scanner_rows(rows);
                }
                state.accounts_mut().wizard_open_import();
            },
        ));
    }
    actions = actions.child(spacer());
    match step {
        WizardStep::Welcome => {
            actions = actions.child(primitives::button(
                p,
                "Get started",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_start(),
            ));
        }
        WizardStep::ChooseProvider => {
            actions = actions.child(
                text("Choose a provider to continue.")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        }
        WizardStep::Address => {
            actions = actions.child(primitives::button(
                p,
                "Continue",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_submit_address(),
            ));
        }
        WizardStep::Looking => {
            actions = actions.child(primitives::button(
                p,
                "Continue",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_advance_looking(),
            ));
        }
        WizardStep::SignIn => {
            let browser_waiting = w.provider.browser_sign_in()
                && w.browser == BrowserSignIn::Waiting;
            actions = actions.child(primitives::button(
                p,
                if browser_waiting {
                    "I signed in"
                } else if w.provider.browser_sign_in() {
                    "Continue"
                } else {
                    "Sign in"
                },
                ButtonVariant::Primary,
                ButtonSize::Md,
                move |state: &mut S| {
                    if browser_waiting {
                        if !state.accounts_mut().wizard_browser_complete() {
                            state.accounts_mut().wizard_submit_sign_in();
                        }
                    } else {
                        state.accounts_mut().wizard_submit_sign_in();
                    }
                },
            ));
        }
        WizardStep::ImapSmtp => {
            actions = actions.child(primitives::button(
                p,
                "Connect",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_submit_manual(),
            ));
        }
        WizardStep::ImportChoose => {
            let count = w.import_checked_count();
            actions = actions.child(primitives::button(
                p,
                format!("Add selected ({count})"),
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_submit_import(),
            ));
        }
        WizardStep::ImportSignIn => {
            actions = actions.child(primitives::button(
                p,
                "Skip",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| state.accounts_mut().wizard_skip_import(),
            ));
            actions = actions.child(primitives::button(
                p,
                "Sign in",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_submit_import_sign_in(),
            ));
        }
        WizardStep::Calendar => {
            actions = actions.child(primitives::button(
                p,
                "Skip",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| state.accounts_mut().wizard_calendar_skip(),
            ));
            actions = actions.child(primitives::button(
                p,
                "Connect calendar",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| {
                    state.accounts_mut().wizard_calendar_submit();
                },
            ));
        }
        WizardStep::Success => {
            actions = actions.child(primitives::button(
                p,
                "Done",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_done(),
            ));
        }
        WizardStep::Failed => {
            actions = actions.child(primitives::button(
                p,
                "Back",
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.accounts_mut().wizard_back(),
            ));
        }
    }
    actions
}

fn remove_overlay<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let Some(id) = state.remove_confirm else {
        return col();
    };
    let Some(account) = state.accounts.iter().find(|account| account.id == id) else {
        return col();
    };
    let title = format!("Remove {}?", account.name);
    let message = format!(
        "Mailbox deletes {}’s mail from this computer and its sign-in details from the system keyring. Mail on the server stays.",
        account.name
    );
    let details = state.remove_details();
    let outbox = state.remove_outbox;
    let busy = state.remove_busy;
    let mut body = col()
        .w_full()
        .gap(metrics::space::S2)
        .child(
            text(message)
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    for detail in details {
        body = body.child(
            text(detail)
                .font(typography::style("text-caption", scale))
                .color(p.danger())
                .wrap(),
        );
    }
    let mut actions = row().gap(metrics::space::S2);
    if outbox > 0 {
        actions = actions.child(primitives::button(
            p,
            "Open Outbox",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |state: &mut S| {
                state.accounts_mut().cancel_remove();
                S::open_outbox(state);
            },
        ));
    }
    actions = actions
        .child(spacer())
        .child(primitives::button(
            p,
            "Cancel",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |state: &mut S| state.accounts_mut().cancel_remove(),
        ))
        .child(primitives::button(
            p,
            if busy { "Removing…" } else { "Remove account" },
            ButtonVariant::Danger,
            ButtonSize::Sm,
            |state: &mut S| {
                if state.accounts_mut().begin_remove() {
                    state.accounts_mut().confirm_remove();
                }
            },
        ));
    overlay::scrim(
        p,
        overlay::dialog::<S>(
            p,
            "remove-account-dialog",
            &title,
            body,
            actions,
            |state: &mut S| state.accounts_mut().cancel_remove(),
        ),
    )
}

fn agent_remove_overlay<S: AccountsHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.accounts();
    let Some(id) = state.agent_remove_confirm else {
        return col();
    };
    let Some(agent) = state.ai.agents.iter().find(|agent| agent.id == id) else {
        return col();
    };
    let title = format!("Remove {}?", agent.name);
    let message = format!(
        "{} loses access to your mail and calendar at once. Mailbox keeps its activity for 30 days. To use it again, connect it with a new command.",
        agent.name
    );
    let body = text(message)
        .font(typography::style("text-body", scale))
        .color(p.fg_muted())
        .wrap();
    let actions = row()
        .gap(metrics::space::S2)
        .child(primitives::button(
            p,
            "Cancel",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |state: &mut S| state.accounts_mut().cancel_remove_agent(),
        ))
        .child(primitives::button(
            p,
            "Remove agent",
            ButtonVariant::Danger,
            ButtonSize::Sm,
            |state: &mut S| {
                state.accounts_mut().confirm_remove_agent();
            },
        ));
    overlay::scrim(
        p,
        overlay::dialog::<S>(
            p,
            "remove-agent-dialog",
            &title,
            body,
            actions,
            |state: &mut S| state.accounts_mut().cancel_remove_agent(),
        ),
    )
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
