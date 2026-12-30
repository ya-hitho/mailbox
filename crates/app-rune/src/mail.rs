//! Mail list and reader panes for the Phase 3 alpha.

use rune::{col, el, row, spacer, text, Color, El};

use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, states, typography, Palette};

use crate::adapter::{Message, ThreadSummary};
use crate::attachments;
use crate::state::{Density, DialogKind, GroupBy, ListStatus, ShowOnly, State};

pub mod blitz_layout;
pub mod html;
pub mod invitation;
pub mod links;
pub mod list;
pub mod outbox;
pub mod pdf;
pub mod search;
pub mod source;

/// The original-source modal overlay for the shell to add above the reader. `shell.rs` calls
/// this after the command overlay when `mail(source)::source::global_is_open()`.
pub fn source_overlay(s: &State, p: &Palette) -> Option<El> {
    let _ = s;
    source::overlay_global(p, s.text_scale)
}

pub fn list_pane(s: &State, p: &Palette) -> El {
    list_pane_with_width(s, p, metrics::size::LIST_WIDTH, metrics::size::LIST_WIDTH_TIGHT)
}

pub fn list_pane_with_width(s: &State, p: &Palette, width: f32, min_width: f32) -> El {
    list_pane_impl(s, p, Some(width), min_width)
}

pub fn list_pane_flex(s: &State, p: &Palette, min_width: f32) -> El {
    list_pane_impl(s, p, None, min_width)
}

fn list_pane_impl(s: &State, p: &Palette, width: Option<f32>, min_width: f32) -> El {
    let mut pane = col()
        .key("list-pane")
        .h_full()
        .fill(if p.is_islands() { p.island() } else { p.surface() });
    pane = if let Some(width) = width {
        pane.w(width).min_w(min_width)
    } else {
        pane.grow(1.0).min_w(min_width)
    };
    if p.is_islands() {
        pane = pane.radius(metrics::radius::LG).clip_rounded(metrics::radius::LG);
    } else {
        pane = pane.border_sides([0.0, 1.0, 0.0, 0.0], p.line());
    }

    let unread = s.visible.iter().filter(|&&index| s.threads[index].unread).count();
    let header = row()
        .key("list-header")
        .w_full()
        .h(44.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            text(s.folder_title())
                .font(typography::style("text-label", s.text_scale))
                .color(p.fg())
                .truncate(),
        )
        .child(
            text(format!("{unread} unread"))
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        )
        .child(spacer())
        .child(
            primitives::icon_button(
                p,
                "refresh",
                "Refresh",
                false,
                ButtonSize::Sm,
                |state: &mut State| state.refresh_mail(),
            )
            .key("list-refresh"),
        )
        .child(
            primitives::icon_button(
                p,
                "sliders",
                "View options",
                s.show_only != ShowOnly::All || s.group_by != GroupBy::None || !s.show_previews,
                ButtonSize::Sm,
                |state: &mut State| state.open_dialog(DialogKind::ViewOptions),
            )
            .key("list-filter"),
        );
    if s.selection_count() > 0 {
        pane = pane.child(selection_bar(s, p));
    } else {
        pane = pane.child(header);
    }

    let search = rune::text_input(
        &s.query,
        typography::style("text-control", s.text_scale),
    )
    .key("search-input")
    .label("Search mail")
    .single_line()
    .grow(1.0)
    .color(p.fg())
    .placeholder("Search mail", p.fg_subtle())
    .on_edit(|state: &mut State| &mut state.query)
    .on_input_change(|state: &mut State, _| state.filter_changed());
    let search_row = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(metrics::space::S2)
        .center_y()
        .child(icons::icon("search", 15.0, p.fg_subtle()))
        .child(search);
    pane = pane.child(
        col()
            .key("list-search")
            .w_full()
            .px(metrics::space::S3)
            .pb(metrics::space::S2)
            .gap(metrics::space::S1)
            .child(primitives::field_shell(p, search_row, false).grow(1.0).min_w(0.0)),
    );
    if let Some(chips) = search::chips_row(p, &s.query.text, s.text_scale) {
        pane = pane.child(
            row()
                .key("list-search-chips")
                .w_full()
                .px(metrics::space::S3)
                .pb(metrics::space::S1)
                .child(chips),
        );
    }
    if let Some(suggestion) = search::suggestion_line_for(p, &s.query.text, s.text_scale) {
        pane = pane.child(
            row()
                .key("list-search-assistant")
                .w_full()
                .px(metrics::space::S3)
                .pb(metrics::space::S1)
                .child(suggestion),
        );
    }

    let body = match s.list_status {
        ListStatus::Loading => states::loading_state(p, "Loading mail", s.text_scale),
        ListStatus::Empty => states::empty_state(
            p,
            "inbox",
            "No threads here",
            "This folder is empty.",
            None,
            s.text_scale,
        ),
        ListStatus::Error => {
            let retry = primitives::button(
                p,
                "Try again",
                ButtonVariant::Secondary,
                ButtonSize::Md,
                |state: &mut State| state.set_list_status(ListStatus::Ready),
            );
            states::error_state(
                p,
                "Mailbox could not load this folder",
                "Check the connection, then try again.",
                retry,
                s.text_scale,
            )
        }
        ListStatus::Ready => {
            if s.visible.is_empty() {
                states::empty_state(
                    p,
                    "search",
                    "No matching threads",
                    "Try a shorter search, or clear the search field.",
                    None,
                    s.text_scale,
                )
            } else {
                let row_height = match s.density {
                    Density::Comfortable => metrics::size::ROW_COMFORTABLE,
                    Density::Compact => metrics::size::ROW_COMPACT,
                };
                let list = if s.group_by == GroupBy::None {
                    col()
                        .key("thread-rows")
                        .w_full()
                        .gap(0.0)
                        .px(metrics::space::S1)
                        .py(metrics::space::S1)
                        .virtual_rows(
                            s.visible.len(),
                            row_height,
                            |state: &State, index: usize| {
                                state
                                    .visible
                                    .get(index)
                                    .and_then(|&thread_index| state.threads.get(thread_index))
                                    .map(|thread| thread.id.as_str())
                                    .unwrap_or("")
                                    .into()
                            },
                            |state: &State, index: usize| thread_row(state, state.palette(), index),
                        )
                } else {
                    grouped_thread_rows(s, p)
                };
                let mut scroll_content = col().w_full().child(list);
                if s.visible.len() <= 12 {
                    scroll_content = scroll_content.child(
                        row()
                            .w_full()
                            .h(78.0)
                            .justify_center()
                            .center_y()
                            .child(
                                text("No older mail.".to_string())
                                    .font(typography::style("text-caption", s.text_scale))
                                    .color(p.fg_subtle()),
                            ),
                    );
                }
                lists::scroll_page(p, "thread-scroll", 4.0, scroll_content)
            }
        }
    };
    let footer = row()
        .key("list-footer")
        .w_full()
        .h(32.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .child(
            text(s.adapter.status())
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_muted()),
        )
        .child(spacer())
        .child(
            text(format!("{} threads", s.visible.len()))
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        );
    pane.child(body).child(footer)
}

fn row_time_account_mark(
    p: &Palette,
    style: crate::settings::AccountStyle,
    one_account: bool,
    tone: usize,
    icon: &str,
    letter: &str,
) -> Option<El> {
    if one_account {
        return None;
    }
    let mark = match style {
        crate::settings::AccountStyle::Bar => return None,
        crate::settings::AccountStyle::Dot => el()
            .key("row-account-dot")
            .size(6.0, 6.0)
            .radius(3.0)
            .fill(p.account(tone)),
        crate::settings::AccountStyle::Icon => {
            crate::account_mark::mark(p, tone, icon, letter, 14.0).key("row-account-icon")
        }
        crate::settings::AccountStyle::Avatar => {
            crate::account_mark::mark(p, tone, icon, letter, 16.0).key("row-account-avatar")
        }
    };
    Some(mark.a11y_hidden())
}

/// Who a list row's avatar stands for: "To Lina Haddad" shows Lina's letters, not T; a draft
/// without a recipient shows nothing useful.
fn avatar_source(sender: &str) -> &str {
    let trimmed = sender.trim();
    if let Some(recipient) = trimmed.strip_prefix("To ") {
        recipient.split(',').next().unwrap_or(recipient).trim()
    } else if trimmed == "Draft" || trimmed == "No recipients" {
        ""
    } else {
        trimmed
    }
}

fn initials(name: &str, single: bool) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().unwrap_or("?");
    let last = if single { first } else { words.next_back().unwrap_or("") };
    let mut out = String::new();
    if let Some(ch) = first.chars().next() {
        out.extend(ch.to_uppercase());
    }
    if !single {
        if let Some(ch) = last.chars().next() {
            out.extend(ch.to_uppercase());
        }
    }
    if out.is_empty() { "?".to_string() } else { out }
}

fn grouped_thread_rows(s: &State, p: &Palette) -> El {
    let accounts = s.adapter.accounts();
    let mut list = col()
        .key("thread-rows-grouped")
        .w_full()
        .gap(0.0)
        .px(metrics::space::S1)
        .py(metrics::space::S1);
    let mut last_group = String::new();
    for &index in &s.visible {
        let Some(thread) = s.threads.get(index) else { continue };
        let group = match s.group_by {
            GroupBy::None => String::new(),
            GroupBy::Date => {
                let time = thread.time.as_str();
                if time.contains("ago") || time.contains("hr") || time.contains(':') {
                    "Today".to_string()
                } else if time == "Yesterday" {
                    "Yesterday".to_string()
                } else if time.len() == 3 {
                    "This week".to_string()
                } else {
                    "Earlier".to_string()
                }
            }
            GroupBy::Sender => thread
                .sender
                .chars()
                .next()
                .map(|ch| ch.to_uppercase().to_string())
                .unwrap_or_else(|| "#".to_string()),
            GroupBy::Account => accounts
                .iter()
                .find(|account| account.tone == thread.account_tone)
                .map(|account| account.name.clone())
                .unwrap_or_else(|| "Account".to_string()),
        };
        if group != last_group {
            list = list.child(
                row()
                    .key(format!("thread-group-{group}"))
                    .w_full()
                    .h(28.0)
                    .px(metrics::space::S3)
                    .center_y()
                    .child(
                        text(group.clone())
                            .font(typography::style_weight("text-caption", 600.0, s.text_scale))
                            .color(p.fg_subtle()),
                    ),
            );
            last_group = group;
        }
        list = list.child(render_thread_row(s, p, thread));
    }
    list
}

fn selection_bar(s: &State, p: &Palette) -> El {
    let count = s.selection_count();
    let mut bar = row()
        .key("selection-bar")
        .w_full()
        .h(40.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.accent_soft())
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(
            text(format!("{count} selected"))
                .font(typography::style_weight("text-label", 600.0, s.text_scale))
                .color(p.fg()),
        )
        .child(spacer());
    for (label, icon, action) in [
        ("Archive", "archive", "archive"),
        ("Trash", "trash", "trash"),
        ("Mark read", "mail", "read"),
        ("Star", "star", "star"),
    ] {
        bar = bar.child(
            primitives::button_with_icon(
                p,
                icon,
                label,
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                move |state: &mut State| state.bulk_action(action),
            )
            .key(format!("selection-{action}")),
        );
    }
    bar.child(
        primitives::icon_button(
            p,
            "x",
            "Clear selection",
            false,
            ButtonSize::Sm,
            |state: &mut State| state.clear_selection(),
        )
        .key("selection-clear"),
    )
}

fn thread_row(s: &State, p: &Palette, index: usize) -> El {
    let Some(&thread_index) = s.visible.get(index) else {
        return el().size(1.0, 1.0);
    };
    let Some(thread) = s.threads.get(thread_index) else {
        return el().size(1.0, 1.0);
    };
    render_thread_row(s, p, thread)
}

fn render_thread_row(s: &State, p: &Palette, thread: &ThreadSummary) -> El {
    let opened = s.selected_thread.as_deref() == Some(thread.id.as_str());
    let checked = s.is_thread_selected(&thread.id);
    let selected = opened || checked;
    let id = thread.id.clone();
    let check_id = thread.id.clone();
    let comfortable = s.density == Density::Comfortable;
    let row_height = if comfortable {
        metrics::size::ROW_COMFORTABLE
    } else {
        metrics::size::ROW_COMPACT
    };
    let avatar_size = if comfortable { 32.0 } else { 20.0 };
    let sender_style = if thread.unread {
        typography::style_weight("text-row", 600.0, s.text_scale)
    } else {
        typography::style("text-row", s.text_scale)
    };
    let subject_style = if thread.unread {
        typography::style_weight("text-row", 600.0, s.text_scale)
    } else {
        typography::style("text-row", s.text_scale)
    };
    let sender_color = if thread.automated {
        p.fg_subtle()
    } else if thread.unread {
        p.fg()
    } else {
        p.fg_muted()
    };
    let subject_color = if thread.automated {
        p.fg_subtle()
    } else if thread.unread {
        p.fg()
    } else {
        p.fg_muted()
    };
    let subject_spans = search::highlight_words(&thread.subject, &s.query.text, p.highlight());
    let snippet_spans = search::highlight_words(&thread.snippet, &s.query.text, p.highlight());

    let mut row_el = row()
        .h(row_height)
        .w_full()
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::LIST_ITEM)
        .label(format!(
            "{}{}, {}",
            if thread.unread { "Unread. " } else { "" },
            thread.sender,
            thread.subject
        ))
        .description(format!("{}. {}", thread.snippet, thread.time))
        .fill(if selected {
            p.surface_selected()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(move |state: &mut State| state.select_thread(&id));
    if selected {
        row_el = row_el
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid());
    }

    let avatar_size = if comfortable { 28.0 } else { 22.0 };
    let accounts = s.adapter.accounts();
    let one_account = accounts.len() <= 1;
    let account = accounts
        .iter()
        .find(|account| account.id == thread.account_id);
    let account_tone = account
        .map(|account| account.tone as usize)
        .unwrap_or(thread.account_tone as usize);
    let account_icon = account.map(|account| account.icon.as_str()).unwrap_or("");
    let account_letter = account
        .map(|account| crate::account_mark::letter_for(&account.name, &account.address))
        .unwrap_or_else(|| crate::account_mark::letter_for(&thread.sender, ""));
    let show_bar = !one_account && s.account_style == crate::settings::AccountStyle::Bar;
    let time_mark = |p: &Palette| {
        row_time_account_mark(
            p,
            s.account_style,
            one_account,
            account_tone,
            account_icon,
            &account_letter,
        )
    };
    let multiselect = s.selection_allowed() && !s.selected_threads.is_empty();
    let mut lead = el()
        .w(18.0)
        .h(18.0)
        .center();
    if s.selection_allowed() && (multiselect || checked) {
        let mut check = el()
            .key(format!("thread-check-{}", thread.id))
            .size(14.0, 14.0)
            .radius(metrics::radius::XS)
            .center()
            .role("checkbox")
            .label(format!("Select {}", thread.subject))
            .checked(checked)
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .on_press(move |state: &mut State| state.toggle_thread_selected(&check_id));
        check = if checked {
            check
                .fill(p.accent_solid())
                .border(1.0, p.accent_solid())
                .child(icons::icon("check", 11.0, p.fg_on_primary()))
        } else {
            check
                .fill(Color::TRANSPARENT)
                .border(1.0, p.line_strong())
                .hover_fill(p.surface_hover())
        };
        lead = lead.child(check);
    } else if thread.unread {
        lead = lead.child(primitives::unread_dot(p, thread.unread));
    }
    let mut bar_slot = el().w(3.0).h(row_height).center();
    if show_bar {
        bar_slot = bar_slot.child(
            el()
                .key("row-account-bar")
                .w(3.0)
                .h((row_height - 14.0).max(8.0))
                .radius(1.5)
                .fill(p.account(account_tone))
                .a11y_hidden(),
        );
    }
    row_el = row_el.child(bar_slot).child(lead).child(
        el()
            .key("row-sender-avatar")
            .size(avatar_size, avatar_size)
            .radius(avatar_size * 0.5)
            .center()
            .fill(p.surface_pressed())
            .border(1.0, p.line())
            .child(
                text(initials(avatar_source(&thread.sender), avatar_size <= 24.0))
                    .font(typography::style(
                        if avatar_size <= 24.0 { "text-micro" } else { "text-initials" },
                        s.text_scale,
                    ))
                    .color(p.fg_muted()),
            ),
    );

    if comfortable {
        row_el = row_el.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child({
                    let mut sender_row = row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(
                            text(thread.sender.clone())
                                .font(sender_style)
                                .color(sender_color)
                                .truncate()
                                .grow(1.0),
                        );
                    if let Some(mark) = time_mark(p) {
                        sender_row = sender_row.child(mark);
                    }
                    sender_row.child(
                        text(thread.time.clone())
                            .font(typography::style("text-caption", s.text_scale))
                            .color(p.fg_subtle()),
                    )
                })
                .child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(
                            text(thread.subject.clone())
                                .font(subject_style)
                                .color(subject_color)
                                .spans(subject_spans.clone())
                                .truncate()
                                .grow(1.0),
                        )
                        .child(
                            text(if s.show_previews {
                                thread.snippet.clone()
                            } else {
                                String::new()
                            })
                            .font(typography::style("text-caption", s.text_scale))
                            .color(p.fg_subtle())
                            .spans(snippet_spans.clone())
                            .truncate()
                            .grow(1.0),
                        ),
                ),
        );
    } else {
        row_el = row_el
            .child(
                el().w(112.0).shrink().child(
                    text(thread.sender.clone())
                        .font(sender_style)
                        .color(sender_color)
                        .truncate(),
                ),
            )
            .child(
                text(thread.subject.clone())
                    .font(subject_style)
                    .color(subject_color)
                    .spans(subject_spans)
                    .truncate()
                    .grow(1.0),
            );
    }

    if thread.message_count > 1 {
        row_el = row_el.child(
            text(thread.message_count.to_string())
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        );
    }
    if thread.attachment {
        row_el = row_el.child(icons::icon("paperclip", 14.0, p.fg_subtle()));
    }
    if thread.starred {
        row_el = row_el.child(icons::icon("star-fill", 14.0, p.star()));
    }
    if !comfortable {
        if let Some(mark) = time_mark(p) {
            row_el = row_el.child(mark);
        }
        row_el = row_el.child(
            text(thread.time.clone())
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        );
    }
    row_el
}

pub fn reader_pane(s: &State, p: &Palette, reader_width: f32) -> El {
    let mut pane = col()
        .key("reader-pane")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(p.page_ground());
    if p.is_islands() {
        pane = pane.radius(metrics::radius::LG).clip_rounded(metrics::radius::LG);
    }

    let Some(thread) = &s.current else {
        return pane.child(states::empty_state(
            p,
            "mail",
            "Select a thread",
            "Pick a thread from the list to read it here.",
            None,
            s.text_scale,
        ));
    };

    let star_label = if thread.starred {
        "Unstar thread"
    } else {
        "Star thread"
    };
    let toolbar = row()
        .key("reader-toolbar")
        .w_full()
        .h(48.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S1)
        .center_y()
        .child(
            primitives::button_with_icon(
                p,
                "archive",
                "Archive",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut State| state.archive_current(),
            )
            .key("reader-archive"),
        )
        .child(
            primitives::button_with_icon(
                p,
                "folder",
                "Move",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut State| state.move_menu_open = true,
            )
            .key("reader-move"),
        )
        .child(
            primitives::icon_button(
                p,
                if thread.starred { "star-fill" } else { "star" },
                star_label,
                thread.starred,
                ButtonSize::Md,
                |state: &mut State| state.toggle_star(),
            )
            .key("reader-star"),
        )
        .child(
            primitives::icon_button(
                p,
                "trash",
                "Delete",
                false,
                ButtonSize::Md,
                |state: &mut State| state.delete_current(),
            )
            .key("reader-delete"),
        )
        .child(spacer())
        .child(
            primitives::icon_button(
                p,
                "code",
                "View original",
                false,
                ButtonSize::Md,
                {
                    let message_id = thread
                        .messages
                        .last()
                        .map(|message| message.id.clone())
                        .unwrap_or_else(|| thread.id.clone());
                    let fallback = source_fallback(thread, &message_id);
                    move |_state: &mut State| {
                        let info = crate::service_adapter::raw_source_json(&message_id)
                            .or_else(|| fallback.clone());
                        source::global_open(&message_id, info);
                    }
                },
            )
            .key("reader-source"),
        )
        .child(
            primitives::icon_button(
                p,
                "download",
                "Save as PDF",
                false,
                ButtonSize::Md,
                {
                    let subject = thread.subject.clone();
                    move |state: &mut State| {
                        let dir = std::env::var_os("XDG_DOWNLOAD_DIR")
                            .map(std::path::PathBuf::from)
                            .or_else(|| {
                                std::env::var_os("HOME")
                                    .map(|home| std::path::PathBuf::from(home).join("Downloads"))
                            })
                            .unwrap_or_else(std::env::temp_dir);
                        let target = dir.join(pdf::suggested_name(&subject));
                        let path = target.to_string_lossy().into_owned();
                        match pdf::save_thread(state, &path, None) {
                            Ok(saved) => {
                                state.toast = Some(crate::state::Toast {
                                    text: format!("Saved PDF to {saved}"),
                                    undo: false,
                                    seconds_left: 4.0,
                                });
                            }
                            Err(failure) => {
                                state.toast = Some(crate::state::Toast {
                                    text: match failure {
                                        mailbox_app_core::pdf_export::Failure::NotDownloaded => {
                                            "Download the message before saving it as PDF."
                                                .to_string()
                                        }
                                        mailbox_app_core::pdf_export::Failure::Failed => {
                                            "Mailbox could not save this PDF.".to_string()
                                        }
                                    },
                                    undo: false,
                                    seconds_left: 4.0,
                                });
                            }
                        }
                    }
                },
            )
            .key("reader-save-pdf"),
        )
        .child(
            primitives::icon_button(
                p,
                "more",
                "More actions",
                s.reader_menu_open,
                ButtonSize::Md,
                |state: &mut State| state.reader_menu_open = !state.reader_menu_open,
            )
            .key("reader-more"),
        )
        .child(
            primitives::icon_button(
                p,
                "maximize",
                if s.reader_full { "Exit full view" } else { "Expand reader" },
                s.reader_full,
                ButtonSize::Md,
                |state: &mut State| state.toggle_reader_full(),
            )
            .key("reader-expand"),
        )
        .child(
            primitives::icon_button(
                p,
                "x",
                "Close reader",
                false,
                ButtonSize::Md,
                |state: &mut State| state.close_reader(),
            )
            .key("reader-close"),
        );
    pane = pane
        .child(toolbar)
        .child(primitives::separator(p));

    if outbox::detail(&thread.id).is_some() {
        if let Some(reader) = outbox::reader_page(s, p, &thread.id) {
            return pane.child(lists::scroll_page(p, "reader-scroll", 4.0, reader));
        }
    }

    let mut page = col()
        .key("reader-page")
        .w_full()
        .max_w(metrics::size::READER_COLUMN_MAX)
        .self_center()
        .px(metrics::space::S8)
        .py(metrics::space::S4)
        .gap(metrics::space::S2);

    let meta = row()
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(primitives::account_dot(
            p,
            thread.account_tone as usize,
            8.0,
        ))
        .child(
            text(thread.account_name.clone())
                .font(typography::style("text-label-sm", s.text_scale))
                .color(p.fg()),
        )
        .child(
            text(thread.account_address.clone())
                .font(typography::style("text-caption", s.text_scale))
                .color(p.fg_subtle()),
        )
        .child(spacer())
        .child(primitives::badge(
            p,
            if s.folder == "inbox" { "Inbox".to_string() } else { s.folder_title() },
            primitives::BadgeTone::Outline,
            s.text_scale,
        ));
    page = page
        .child(
            text(thread.subject.clone())
                .font(typography::style("text-title", s.text_scale))
                .color(p.fg())
                .wrap(),
        )
        .child(meta);

    for (index, message) in thread.messages.iter().enumerate() {
        let open = s.expanded.get(index).copied().unwrap_or(false);
        page = page.child(message_card(s, p, index, message, open, reader_width));
    }

    let sender = thread
        .messages
        .iter()
        .find(|message| message.from != "You")
        .or_else(|| thread.messages.first())
        .map(|message| {
            message
                .from
                .split_whitespace()
                .next()
                .unwrap_or(&message.from)
                .to_string()
        })
        .unwrap_or_else(|| thread.account_name.clone());
    page = page.child(
        primitives::card(p)
            .key("reader-reply-bar")
            .w_full()
            .padding(metrics::space::S3)
            .role(a11y::BUTTON)
            .label(format!("Reply to {sender}"))
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .on_press(|state: &mut State| state.open_reply_to_current())
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S3)
                    .center_y()
                    .child(
                        text(format!("Reply to {sender}"))
                            .font(typography::style("text-control", s.text_scale))
                            .color(p.fg_subtle())
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        primitives::button_with_icon(
                            p,
                            "forward",
                            "Forward",
                            ButtonVariant::Ghost,
                            ButtonSize::Sm,
                            |state: &mut State| state.open_forward_from_current(),
                        )
                        .key("reader-forward"),
                    ),
            ),
    );

    pane.child(lists::scroll_page(p, "reader-scroll", 4.0, page))
}

/// A synthetic source view when the raw MIME bytes are not available (demo or missing source):
/// the stored body and its headers, clearly the parsed text.
fn source_fallback(thread: &crate::adapter::ThreadDetail, message_id: &str) -> Option<serde_json::Value> {
    let message = thread
        .messages
        .iter()
        .find(|message| message.id == message_id)
        .or_else(|| thread.messages.last())?;
    let body = message
        .html
        .clone()
        .filter(|html| !html.trim().is_empty())
        .unwrap_or_else(|| message.body.clone());
    let source = format!(
        "Subject: {}\nFrom: {} <{}>\nTo: {}\n\n{}",
        thread.subject,
        message.from,
        message.email,
        message
            .to
            .iter()
            .map(|address| address.email.clone())
            .collect::<Vec<_>>()
            .join(", "),
        body
    );
    Some(serde_json::json!({
        "subject": thread.subject,
        "source": source,
        "lineTexts": source.lines().map(str::to_owned).collect::<Vec<_>>(),
        "parts": [],
    }))
}

/// Whether the reader may load remote content for `message` under the image policy.
fn images_allowed_for(
    shown_images: &[String],
    allowed_image_senders: &[String],
    message: &Message,
) -> bool {
    if !message.remote_images {
        return true;
    }
    if shown_images.iter().any(|id| id == &message.id) {
        return true;
    }
    let who = mailbox_app_core::html::images_from(&message.email);
    !who.is_empty()
        && allowed_image_senders
            .iter()
            .any(|known| known == &who || known == &message.email)
}

fn show_images_once(shown_images: &mut Vec<String>, message_id: &str) {
    if !shown_images.iter().any(|id| id == message_id) {
        shown_images.push(message_id.to_owned());
    }
}

fn always_show_sender(allowed_image_senders: &mut Vec<String>, email: &str) {
    let who = mailbox_app_core::html::images_from(email);
    if let Some(next) =
        mailbox_app_core::message_stack::allow_images_from(allowed_image_senders, &who)
    {
        *allowed_image_senders = next;
    }
}

/// Width available to HTML inside the message card, after its horizontal padding.
fn html_content_width(reader_width: f32) -> f32 {
    (reader_width - 2.0 * metrics::space::S4).max(120.0)
}

fn message_card(
    s: &State,
    p: &Palette,
    index: usize,
    message: &Message,
    open: bool,
    reader_width: f32,
) -> El {
    let body_preview = message
        .body
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    let mut body = col()
        .key(format!("message-body-{index}"))
        .w_full()
        .gap(metrics::space::S2)
        .selection_group(true)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    el()
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .fill(p.surface_selected())
                        .child(
                            text(initials(&message.from, false))
                                .font(typography::style("text-initials", s.text_scale))
                                .color(p.fg_muted()),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(message.from.clone())
                                .font(typography::style("text-label", s.text_scale))
                                .color(p.fg())
                                .truncate(),
                        )
                        .child(
                            text("to you".to_string())
                                .font(typography::style("text-caption", s.text_scale))
                                .color(p.fg_subtle())
                                .truncate(),
                        ),
                )
                .child(primitives::icon_button(
                    p, "reply", "Reply", false, ButtonSize::Sm,
                    |state: &mut State| state.open_reply_to_current(),
                ))
                .child(primitives::icon_button(
                    p, "more", "More message actions", false, ButtonSize::Sm,
                    |state: &mut State| state.reader_menu_open = true,
                ))
                .child(
                    text(message.time.clone())
                        .font(typography::style("text-caption", s.text_scale))
                        .color(p.fg_subtle()),
                )
                .child(icons::icon(
                    if open { "chevron-down" } else { "chevron-right" },
                    16.0,
                    p.fg_subtle(),
                )),
        );
    if open {
        if let Some(card) = invitation::render(s, p, &message.id) {
            body = body.child(card);
        }
        let images_allowed = images_allowed_for(
            &s.shown_images,
            &s.allowed_image_senders,
            message,
        ) || s.message_images_allowed(message);
        if message.remote_images && !images_allowed {
            let message_id_once = message.id.clone();
            let email_always = message.email.clone();
            body = body.child(
                row()
                    .key(format!("remote-images-{index}"))
                    .w_full()
                    .px(metrics::space::S3)
                    .py(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .center_y()
                    .radius(metrics::radius::MD)
                    .fill(p.surface_raised())
                    .border(1.0, p.line())
                    .child(
                        text("Remote images are blocked.".to_string())
                            .font(typography::style("text-caption", s.text_scale))
                            .color(p.fg_muted())
                            .grow(1.0),
                    )
                    .child(primitives::button(
                        p,
                        "Show images",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        move |state: &mut State| {
                            show_images_once(&mut state.shown_images, &message_id_once);
                        },
                    ))
                    .child(primitives::button(
                        p,
                        "Always show",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        move |state: &mut State| {
                            always_show_sender(
                                &mut state.allowed_image_senders,
                                &email_always,
                            );
                        },
                    )),
            );
        }
        body = body.child(html::render_message(
                s,
                p,
                message,
                index,
                images_allowed,
                html_content_width(reader_width),
            ));
    } else {
        body = body.child(
            text(body_preview.to_string())
                .font(typography::style("text-body", s.text_scale))
                .color(p.fg_subtle())
                .truncate(),
        );
    }
    if open {
        for (attachment_index, attachment) in message.attachments.iter().enumerate() {
            let name = attachment.name.clone();
            let attachment_items = message.attachments.clone();
            let message_id = message.id.clone();
            body = body.child(
                el()
                    .key(format!("message-attachment-{index}"))
                    .w(236.0)
                    .h(112.0)
                    .radius(metrics::radius::MD)
                    .clip_rounded(metrics::radius::MD)
                    .fill(p.surface_raised())
                    .role(a11y::BUTTON)
                    .label(format!("{}, {}, {}", name, attachment.kind, attachment.size))
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.surface_raised_hover())
                    .on_press(move |state: &mut State| {
                        state.open_message_attachment(
                            &message_id,
                            &attachment_items,
                            attachment_index,
                        );
                        state.attachments.set_message_context(&message_id);
                    })
                    .child(
                        col()
                            .w_full()
                            .h_full()
                            .child(
                                col()
                                    .grow(1.0)
                                    .w_full()
                                    .center()
                                    .gap(metrics::space::S1)
                                    .child(icons::icon("file", 24.0, p.fg_muted()))
                                    .child(
                                        text(attachment.kind.clone())
                                            .font(typography::style("text-caption", s.text_scale))
                                            .color(p.fg_muted()),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .h(32.0)
                                    .px(metrics::space::S2)
                                    .gap(metrics::space::S2)
                                    .center_y()
                                    .fill(p.surface())
                                    .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
                                    .child(
                                        text(name)
                                            .font(typography::style("text-caption", s.text_scale))
                                            .color(p.fg())
                                            .truncate()
                                            .grow(1.0),
                                    )
                                    .child(
                                        text(attachment.size.clone())
                                            .font(typography::style("text-caption", s.text_scale))
                                            .color(p.fg_subtle()),
                                    ),
                            ),
                    ),
            );
        }
    }

    primitives::card(p)
        .key(format!("message-card-{index}"))
        .w_full()
        .continuous_corners()
        .padding(metrics::space::S4)
        .role(a11y::BUTTON)
        .label(format!(
            "{}, {}. {}",
            message.from,
            message.time,
            if open { "Collapse message" } else { "Open message" }
        ))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_card_hover())
        .on_press(move |state: &mut State| state.toggle_message(index))
        .child(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: &str, email: &str, remote_images: bool) -> Message {
        Message {
            id: id.to_string(),
            from: "Example Sender".to_string(),
            email: email.to_string(),
            time: "now".to_string(),
            body: "Body".to_string(),
            attachments: Vec::new(),
            html_available: true,
            remote_images,
            html: Some("<p>Body</p>".to_string()),
            account: 1,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: Vec::new(),
            message_id: None,
            in_reply_to: None,
            references: Vec::new(),
            list_post: None,
            date: 0,
        }
    }

    #[test]
    fn html_width_leaves_room_for_message_card_padding() {
        assert_eq!(html_content_width(756.0), 724.0);
        assert_eq!(html_content_width(600.0), 568.0);
    }

    #[test]
    fn show_images_applies_to_one_message_only() {
        let first = message("msg-one", "alice@example.org", true);
        let second = message("msg-two", "bob@example.net", true);
        let mut shown = Vec::new();
        let allowed = Vec::new();
        assert!(!images_allowed_for(&shown, &allowed, &first));
        assert!(!images_allowed_for(&shown, &allowed, &second));
        show_images_once(&mut shown, &first.id);
        assert!(images_allowed_for(&shown, &allowed, &first));
        assert!(
            !images_allowed_for(&shown, &allowed, &second),
            "one message's Show images must not enable another message"
        );
        show_images_once(&mut shown, &first.id);
        assert_eq!(shown, vec!["msg-one".to_string()]);
    }

    #[test]
    fn always_show_uses_sender_policy_and_normalized_images_from() {
        let mut allowed = Vec::new();
        let alice = message("alice-one", "Alice@Example.org", true);
        let bob = message("bob-one", "bob@other.example", true);
        always_show_sender(&mut allowed, &alice.email);
        assert_eq!(allowed, vec!["example.org".to_string()]);
        assert!(images_allowed_for(&[], &allowed, &alice));
        let alice_second = message("alice-two", "alice@example.org", true);
        assert!(images_allowed_for(&[], &allowed, &alice_second));
        assert!(!images_allowed_for(&[], &allowed, &bob));
        always_show_sender(&mut allowed, &bob.email);
        assert_eq!(
            allowed,
            vec!["example.org".to_string(), "other.example".to_string()]
        );
        assert!(images_allowed_for(&[], &allowed, &bob));
        let public_first = message("gmail-one", "alice@gmail.com", true);
        always_show_sender(&mut allowed, &public_first.email);
        assert!(allowed.iter().any(|entry| entry == "alice@gmail.com"));
        let public_other = message("gmail-two", "bob@gmail.com", true);
        assert!(!images_allowed_for(&[], &allowed, &public_other));
        let plain = message("plain-one", "carol@example.com", false);
        assert!(images_allowed_for(&[], &[], &plain));
    }

    fn collect_keys(element: &El, out: &mut Vec<String>) {
        if let Some(key) = element.key_ref() {
            out.push(key.to_owned());
        }
        for child in &element.children {
            collect_keys(child, out);
        }
    }

    fn row_test_thread() -> ThreadSummary {
        ThreadSummary {
            id: "thread-1".to_string(),
            sender: "Lina Haddad".to_string(),
            subject: "Subject".to_string(),
            snippet: "Snippet".to_string(),
            time: "09:41".to_string(),
            account_id: 2,
            account_tone: 2,
            unread: true,
            starred: false,
            attachment: false,
            message_count: 1,
            automated: false,
        }
    }

    const ACCOUNT_MARK_KEYS: [&str; 4] = [
        "row-account-bar",
        "row-account-dot",
        "row-account-icon",
        "row-account-avatar",
    ];

    #[test]
    fn thread_row_account_style_controls_the_visible_mark() {
        let cases = [
            (crate::settings::AccountStyle::Bar, "row-account-bar"),
            (crate::settings::AccountStyle::Dot, "row-account-dot"),
            (crate::settings::AccountStyle::Icon, "row-account-icon"),
            (crate::settings::AccountStyle::Avatar, "row-account-avatar"),
        ];
        for (style, expected) in cases {
            let mut state = State::test_demo();
            state.account_style = style;
            let thread = row_test_thread();
            let row_el = render_thread_row(&state, state.palette(), &thread);
            let mut keys = Vec::new();
            collect_keys(&row_el, &mut keys);
            for key in ACCOUNT_MARK_KEYS {
                assert_eq!(
                    keys.iter().any(|found| found == key),
                    key == expected,
                    "{style:?}: {key} should only show for its own style"
                );
            }
            assert!(
                keys.iter().any(|found| found == "row-sender-avatar"),
                "the sender avatar stays at the left"
            );
        }
    }

    #[test]
    fn thread_row_hides_account_marks_when_only_one_account_exists() {
        for style in crate::settings::AccountStyle::ALL {
            let mut state = State::test_demo();
            state.adapter = Box::new(crate::adapter::EmptyAdapter);
            state.account_style = style;
            let thread = row_test_thread();
            let row_el = render_thread_row(&state, state.palette(), &thread);
            let mut keys = Vec::new();
            collect_keys(&row_el, &mut keys);
            for key in ACCOUNT_MARK_KEYS {
                assert!(
                    !keys.iter().any(|found| found == key),
                    "{style:?}: {key} must hide when one account exists"
                );
            }
            assert!(
                keys.iter().any(|found| found == "row-sender-avatar"),
                "the sender avatar stays at the left"
            );
        }
    }

    #[test]
    fn thread_row_account_mark_falls_back_to_thread_tone_and_sender_letter() {
        let mut state = State::test_demo();
        state.account_style = crate::settings::AccountStyle::Icon;
        let mut thread = row_test_thread();
        thread.account_id = 999;
        let row_el = render_thread_row(&state, state.palette(), &thread);
        let mut keys = Vec::new();
        collect_keys(&row_el, &mut keys);
        assert!(keys.iter().any(|found| found == "row-account-icon"));
    }

    #[test]
    fn account_style_setting_updates_shell_state() {
        use crate::settings::{
            AccountStyle, ApplyOutcome, SettingsAction, SettingsChange, SettingsHost,
        };
        let mut state = State::test_demo();
        let outcome = state
            .settings_mut()
            .apply(SettingsAction::SetAccountStyle(AccountStyle::Icon));
        assert_eq!(
            outcome,
            ApplyOutcome::Applied {
                change: SettingsChange::AccountStyle(AccountStyle::Icon),
                persisted: false,
            }
        );
        state.settings_applied(outcome);
        assert_eq!(state.account_style, AccountStyle::Icon);
    }
}
