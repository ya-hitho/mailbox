//! Token-driven Rune view for the Keyboard editor.

use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, states, typography, Palette};
use rune::{col, row, spacer, text, Color, El, KeyEvent, Tx};

use crate::keyboard::{
    action_label, display_key, preset_by_id, KeyboardContext, KeyboardError, KeyboardHost,
    KeyboardProblem, KeyboardState, ProblemKind, ProblemReason, ResetEntryKind, SaveStatus, Scope,
    PRESETS,
};

/// Persist every accepted keyboard change through the host hook.
fn persist<S: KeyboardHost + 'static>(st: &mut S) -> bool {
    if !st.keyboard_mut().dirty {
        return false;
    }
    let save = st.keyboard_mut().save();
    st.keyboard_saved(save);
    true
}

/// Render the Keyboard editor for the host state.
pub fn view<S: KeyboardHost + 'static>(s: &S, ctx: KeyboardContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let state = s.keyboard();

    let mut root = col()
        .key("keyboard-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground())
        .focusable(true)
        .on_key(|st: &mut S, event: &KeyEvent, _tx: &mut Tx| {
            let handled = st.keyboard_mut().handle_key(event);
            if handled {
                persist(st);
            }
            handled
        });

    if ctx.loading {
        return root.child(states::loading_state(p, "Loading keyboard shortcuts", scale));
    }
    if let Some(error) = state.load_error.clone() {
        let retry = primitives::button::<S>(
            p,
            "Try again",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |st: &mut S| st.keyboard_mut().clear_load_error(),
        )
        .key("keyboard-retry");
        return root.child(states::error_state(
            p,
            "Mailbox could not load the keyboard shortcuts",
            &error,
            retry,
            scale,
        ));
    }

    root = root.child(page::<S>(s, p, scale));
    if matches!(state.status, SaveStatus::Error(_)) {
        root = root.child(status_bar(p, &state.status, scale));
    }
    root
}

const PAGE_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "App",
        "In every page, unless a row says where.",
        &[
            "app.quit", "app.settings", "app.commandPalette", "app.goMail", "app.goCalendar",
            "app.back", "app.forward", "app.focusNext", "app.focusPrevious", "app.undo",
        ],
    ),
    (
        "Mail and calendar",
        "In both the mail and the calendar page.",
        &[
            "workspace.next", "workspace.previous", "workspace.search", "workspace.toggleSidebar",
            "workspace.shortcuts", "view.zoomIn", "view.zoomOut", "view.zoomReset",
            "workspace.account1", "workspace.account2", "workspace.account3", "workspace.account4",
            "workspace.account5", "workspace.account6", "workspace.account7", "workspace.account8",
            "workspace.account9",
        ],
    ),
    (
        "Mail",
        "In the mail list and the reader.",
        &[
            "mail.open", "mail.archive", "mail.delete", "mail.star", "mail.toggleRead", "mail.move",
            "mail.select", "mail.selectDown", "mail.selectUp", "mail.selectAll", "mail.details",
            "mail.viewOriginal", "mail.viewOptions", "mail.togglePane", "mail.toggleFullView",
            "mail.goInbox", "mail.goStarred", "mail.goSent", "mail.goDrafts", "mail.goArchive",
            "mail.compose", "mail.reply", "mail.replyAll", "mail.replyList", "mail.forward",
        ],
    ),
    (
        "Calendar",
        "In the calendar page. Mail and calendar never take keys at the same time.",
        &[
            "calendar.newEvent", "calendar.today", "calendar.dayView", "calendar.weekView",
            "calendar.monthView", "calendar.editEvent",
        ],
    ),
    (
        "Composer",
        "While you write a message. One press only. A key that types text needs Ctrl or Alt.",
        &[
            "compose.send", "compose.sendAndArchive", "compose.sendLater", "compose.popOut",
            "compose.attach", "compose.externalEditor",
        ],
    ),
    (
        "Text editor",
        "Formats in a message you write. One press only. A key that types text needs Ctrl or Alt.",
        &[
            "editor.bold", "editor.italic", "editor.underline", "editor.strikethrough", "editor.code",
            "editor.link", "editor.numberedList", "editor.bulletedList", "editor.quote", "editor.indent",
            "editor.outdent", "editor.clearFormatting", "editor.pasteAsText", "editor.snippets",
        ],
    ),
    (
        "Attachments and the previewer",
        "On a focused attachment, and in the previewer. One press only.",
        &[
            "attachment.save", "attachment.copy", "attachment.openInApp", "preview.actualSize",
            "preview.playPause", "preview.fullScreen", "preview.saveAll",
        ],
    ),
    (
        "Signature editor",
        "A key that types text needs Ctrl or Alt.",
        &["signature.save", "signature.askAi", "signature.toggleHtml"],
    ),
    (
        "Original message",
        "In the window of View original. A key that types text needs Ctrl or Alt.",
        &[
            "original.find", "original.findNext", "original.findPrevious", "original.save",
            "original.copySource",
        ],
    ),
    (
        "Dialogs and booking",
        "In a dialog, one press only. In a booking form, a key that types text needs Ctrl or Alt.",
        &["dialog.confirm", "booking.save", "booking.confirm"],
    ),
];

fn page<S: KeyboardHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.keyboard();
    let mut inner = col()
        .key("keyboard-page")
        .w_full()
        .max_w(720.0)
        .self_center()
        .pt(metrics::space::S6)
        .px(metrics::space::S6)
        .pb(metrics::space::S12)
        .gap(metrics::space::S4);

    let header = row()
        .key("keyboard-page-header")
        .w_full()
        .gap(metrics::space::S3)
        .center_y()
        .child(
            text("Keyboard".to_string())
                .font(typography::style("text-title", scale))
                .color(p.fg())
                .role(a11y::HEADING)
                .grow(1.0),
        )
        .child(
            primitives::button_with_icon::<S>(
                p,
                "undo",
                "Reset all",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |st: &mut S| {
                    st.keyboard_mut().request_reset();
                },
            )
            .key("keyboard-reset")
            .disabled(!state.has_customizations())
            .opacity(if state.has_customizations() { 1.0 } else { 0.55 }),
        );
    inner = inner
        .child(header)
        .child(
            text("These keys run the actions in Mailbox. Built-in keys always stay. To add a key of your own, select an action and press Enter, or point to its row and select +.".to_string())
                .font(typography::style("text-body", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    inner = inner.child(preset_selector::<S>(p, state, scale));
    if let Some(prompt) = preset_prompt_card::<S>(p, state, scale) {
        inner = inner.child(prompt);
    }
    if !state.keyboard_problems().is_empty() {
        inner = inner.child(problems_card::<S>(p, state, scale));
    }
    if let Some(dialog) = reset_prompt_card::<S>(p, state, scale) {
        inner = inner.child(dialog);
    }

    // Search field with the key-search toggle at its end, like the keyboard icon in the search field.
    let input = rune::text_input(&state.query, typography::style("text-control", scale))
        .key("keyboard-search")
        .label("Search actions and keys")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("Search actions and keys", p.fg_subtle())
        .on_edit(|st: &mut S| &mut st.keyboard_mut().query)
        .on_input_change(|st: &mut S, _tx: &mut Tx| st.keyboard_mut().apply_filter());
    let key_search_on = state.key_search;
    let search = row()
        .key("keyboard-search-field")
        .w_full()
        .h(metrics::size::CONTROL_MD)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .radius(metrics::radius::MD)
        .center_y()
        .fill(p.surface_raised())
        .border(1.0, p.line())
        .child(icons::icon("search", 15.0, p.fg_subtle()))
        .child(input)
        .child(
            primitives::icon_button::<S>(
                p,
                "keyboard",
                if key_search_on { "Stop key search" } else { "Search by keys" },
                key_search_on,
                ButtonSize::Sm,
                move |st: &mut S| {
                    st.keyboard_mut().set_key_search(!key_search_on);
                },
            )
            .key("keyboard-key-search"),
        );
    inner = inner.child(search);
    if key_search_on && !state.key_search_presses.is_empty() {
        inner = inner.child(
            text(format!("Keys: {}", display_key(&state.key_search_query())))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted()),
        );
    }
    if let Some(waiting) = &state.waiting_key {
        inner = inner.child(
            row()
                .key("keyboard-waiting")
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(format!("Waiting key: {}", display_key(&waiting.join(","))))
                        .font(typography::style("text-caption", scale))
                        .color(p.warning())
                        .grow(1.0),
                )
                .child(
                    primitives::button::<S>(
                        p,
                        "Clear key",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        |st: &mut S| {
                            st.keyboard_mut().clear_waiting();
                        },
                    )
                    .key("keyboard-clear-waiting"),
                ),
        );
    }

    let visible: Vec<&'static crate::keyboard::ActionDef> = crate::keyboard::ACTIONS
        .iter()
        .filter(|def| state.matches(def))
        .collect();
    if visible.is_empty() {
        let message = if state.key_search {
            format!(
                "No action uses {}. Clear the search to keep the key for the next recorder.",
                display_key(&state.key_search_query())
            )
        } else {
            let query = state.query.text.trim().to_owned();
            format!("No action matches \"{query}\". Clear the search or try a key.")
        };
        let clear = primitives::button::<S>(
            p,
            "Clear search",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |st: &mut S| {
                st.keyboard_mut().clear_search();
            },
        )
        .key("keyboard-clear-search");
        return lists::page_scroll()
            .child(inner.child(
                states::empty_state(p, "search", "No actions match", &message, Some(clear), scale)
                    .min_h(200.0),
            ));
    }

    let mut actions_col = col()
        .key("keyboard-actions")
        .w_full()
        .gap(metrics::space::S4)
        .role(a11y::LIST)
        .label("Keyboard actions");
    let mut placed: Vec<&str> = Vec::new();
    for (title, subtitle, ids) in PAGE_GROUPS {
        let group_actions: Vec<&'static crate::keyboard::ActionDef> = ids
            .iter()
            .filter_map(|id| {
                visible
                    .iter()
                    .copied()
                    .find(|def| def.id == *id)
            })
            .collect();
        if group_actions.is_empty() {
            continue;
        }
        for def in &group_actions {
            placed.push(def.id);
        }
        let mut card = col()
            .key(format!("keyboard-section-{}", title.to_lowercase().replace(' ', "-")))
            .w_full()
            .gap(0.0)
            .fill(p.surface_card())
            .radius(metrics::radius::LG)
            .border(1.0, p.line())
            .clip_rounded(metrics::radius::LG)
            .role(a11y::GROUP)
            .label(*title);
        for (index, def) in group_actions.iter().enumerate() {
            if index > 0 {
                card = card.child(primitives::separator(p));
            }
            card = card.child(action_row::<S>(p, state, def, scale));
        }
        actions_col = actions_col.child(
            col()
                .w_full()
                .gap(metrics::space::S2)
                .child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .child(
                            text((*title).to_string())
                                .font(typography::style("text-label", scale))
                                .color(p.fg())
                                .role(a11y::HEADING),
                        )
                        .child(
                            text((*subtitle).to_string())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle())
                                .wrap(),
                        ),
                )
                .child(card),
        );
    }
    // Any action not listed in PAGE_GROUPS still appears under Other.
    let leftover: Vec<&'static crate::keyboard::ActionDef> = visible
        .iter()
        .copied()
        .filter(|def| !placed.contains(&def.id))
        .collect();
    if !leftover.is_empty() {
        let mut card = col()
            .key("keyboard-section-other")
            .w_full()
            .gap(0.0)
            .fill(p.surface_card())
            .radius(metrics::radius::LG)
            .border(1.0, p.line())
            .clip_rounded(metrics::radius::LG);
        for (index, def) in leftover.iter().enumerate() {
            if index > 0 {
                card = card.child(primitives::separator(p));
            }
            card = card.child(action_row::<S>(p, state, def, scale));
        }
        actions_col = actions_col.child(card);
    }
    inner = inner.child(actions_col);
    lists::page_scroll().key("keyboard-scroll").child(inner)
}

fn preset_selector<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    scale: f32,
) -> El {
    let mut card = col()
        .key("keyboard-preset-card")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .fill(p.surface_card())
        .radius(metrics::radius::LG)
        .border(1.0, p.line());
    card = card.child(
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
                        text("Preset".to_string())
                            .font(typography::style("text-label", scale))
                            .color(p.fg()),
                    )
                    .child(
                        text("The set of built-in keys. Your own keys stay saved when you switch.".to_string())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .wrap(),
                    ),
            )
            .child(
                row()
                    .key("keyboard-preset-button")
                    .h(30.0)
                    .px(metrics::space::S3)
                    .gap(metrics::space::S3)
                    .center_y()
                    .radius(metrics::radius::MD)
                    .fill(p.surface_raised())
                    .border(1.0, p.line())
                    .role(a11y::BUTTON)
                    .label(format!("Preset, {}", state.active_preset_name()))
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .hover_fill(p.surface_hover())
                    .on_press(|st: &mut S| st.keyboard_mut().toggle_preset_menu())
                    .child(
                        text(state.active_preset_name().to_string())
                            .font(typography::style("text-control", scale))
                            .color(p.fg()),
                    )
                    .child(icons::icon("chevron-down", 14.0, p.fg_subtle())),
            ),
    );
    if state.preset_menu_open {
        let mut menu = col()
            .key("keyboard-preset-menu")
            .w_full()
            .gap(2.0)
            .pt(metrics::space::S1);
        for preset in PRESETS {
            let id = preset.id;
            let active = state.active_preset == id;
            menu = menu.child(
                row()
                    .key(format!("keyboard-preset-{id}"))
                    .w_full()
                    .h(30.0)
                    .px(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .center_y()
                    .radius(metrics::radius::MD)
                    .fill(if active { p.nav_selected() } else { Color::TRANSPARENT })
                    .hover_fill(p.nav_hover())
                    .role(a11y::BUTTON)
                    .label(format!("Use the {} preset", preset.name))
                    .checked(active)
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.accent_solid())
                    .on_press(move |st: &mut S| {
                        let _ = st.keyboard_mut().choose_preset(id);
                        st.keyboard_mut().close_preset_menu();
                    })
                    .child(
                        text(preset.name.to_string())
                            .font(typography::style("text-control", scale))
                            .color(p.fg())
                            .grow(1.0),
                    ),
            );
        }
        card = card.child(menu);
    }
    card
}

fn action_row<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    def: &'static crate::keyboard::ActionDef,
    scale: f32,
) -> El {
    let selected = state.selected_action == Some(def.id);
    let chips = state.keys_for(def.id);
    let keys_text = chips
        .iter()
        .map(|chip| display_key(&chip.keys))
        .collect::<Vec<_>>()
        .join(", ");
    let accessible = if keys_text.is_empty() {
        def.label.to_owned()
    } else {
        format!("{}, {}", def.label, keys_text)
    };
    let recording_here = state
        .recording
        .as_ref()
        .is_some_and(|recording| recording.action == def.id);
    let show_detail = recording_here
        || (state.pending_conflict.is_some() && selected)
        || (state.refusal.is_some() && selected);
    let mut line = row()
        .key(format!("keyboard-action-{}", def.id))
        .w_full()
        .min_h(38.0)
        .px(metrics::space::S3)
        .py(metrics::space::S1)
        .gap(metrics::space::S2)
        .center_y()
        .role(a11y::OPTION)
        .label(accessible)
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .fill(if selected { p.surface_selected() } else { Color::TRANSPARENT })
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(move |st: &mut S| {
            st.keyboard_mut().select_action(def.id);
        })
        .child(
            text(def.label)
                .font(typography::style("text-control", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        );
    for chip in &chips {
        let display = display_key(&chip.keys);
        line = line.child(primitives::kbd(p, display.clone(), scale));
        let label = if chip.built_in { "Built-in" } else { "Yours" };
        line = line.child(
            text(label.to_string())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
        if !chip.built_in {
            let keys = chip.keys.clone();
            line = line.child(
                primitives::icon_button::<S>(
                    p,
                    "x",
                    format!("Remove {display}"),
                    false,
                    ButtonSize::Sm,
                    move |st: &mut S| {
                        if st.keyboard_mut().remove_user_binding(def.id, &keys) {
                            persist(st);
                        }
                    },
                )
                .key(format!("keyboard-remove-{}", chip.keys)),
            );
        }
    }
    if selected && !recording_here {
        let action = def.id;
        line = line.child(
            primitives::icon_button::<S>(
                p,
                "plus",
                format!("Add a key to {}", def.label),
                false,
                ButtonSize::Sm,
                move |st: &mut S| {
                    st.keyboard_mut().select_action(action);
                    st.keyboard_mut().start_recording();
                },
            )
            .key(format!("keyboard-add-{}", def.id)),
        );
    }
    if !show_detail {
        return line;
    }
    let mut block = col().w_full().gap(0.0).child(line);
    if let Some(detail) = Some(detail_card::<S>(p, state, def, scale)) {
        block = block.child(
            col()
                .w_full()
                .px(metrics::space::S2)
                .pb(metrics::space::S2)
                .child(detail),
        );
    }
    block
}

fn detail_card<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    def: &'static crate::keyboard::ActionDef,
    scale: f32,
) -> El {
    let mut body = col()
        .key(format!("keyboard-detail-{}", def.id))
        .w_full()
        .gap(metrics::space::S3)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(def.label)
                        .font(typography::style("text-subtitle", scale))
                        .color(p.fg())
                        .grow(1.0),
                )
                .child(primitives::badge(
                    p,
                    def.section.title(),
                    BadgeTone::Outline,
                    scale,
                )),
        )
        .child(
            text(scope_sentence(def))
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    let mut keys = row()
        .key("keyboard-action-keys")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .role(a11y::GROUP)
        .label("Current keys");
    for chip in state.keys_for(def.id) {
        let display = display_key(&chip.keys);
        let label = if chip.built_in { "Built-in" } else { "Your key" };
        let tone = if chip.built_in {
            BadgeTone::Outline
        } else {
            BadgeTone::Accent
        };
        let mut entry = row()
            .gap(metrics::space::S1)
            .center_y()
            .child(primitives::kbd(p, display.clone(), scale))
            .child(primitives::badge(p, label, tone, scale));
        if !chip.built_in {
            let keys = chip.keys.clone();
            entry = entry.child(
                primitives::icon_button::<S>(
                    p,
                    "x",
                    format!("Remove {display}"),
                    false,
                    ButtonSize::Sm,
                    move |st: &mut S| {
                        if st.keyboard_mut().remove_user_binding(def.id, &keys) {
                            persist(st);
                        }
                    },
                )
                .key(format!("keyboard-remove-{}", chip.keys)),
            );
        }
        keys = keys.child(entry);
    }
    body = body.child(keys);

    if let Some(recording) = &state.recording {
        if recording.action == def.id {
            let mut box_col = col()
                .key("keyboard-recorder")
                .w_full()
                .padding(metrics::space::S3)
                .gap(metrics::space::S2)
                .radius(metrics::radius::MD)
                .fill(p.accent_soft())
                .role(a11y::GROUP)
                .label(format!("Record a key for {}", def.label))
                .child(
                    text(state.recording_prompt().unwrap_or_default())
                        .font(typography::style("text-control", scale))
                        .color(p.accent_on_soft())
                        .wrap(),
                );
            let mut presses = row()
                .key("keyboard-recorded-presses")
                .gap(metrics::space::S1)
                .center_y();
            if recording.presses.is_empty() {
                presses = presses.child(
                    text("No key yet")
                        .font(typography::style("text-caption", scale))
                        .color(p.accent_on_soft()),
                );
            } else {
                presses = presses.child(
                    text(recording.presses.join(" then "))
                        .font(typography::style("text-label", scale))
                        .color(p.accent_on_soft()),
                );
                for press in &recording.presses {
                    presses = presses.child(primitives::kbd(p, press.clone(), scale));
                }
            }
            box_col = box_col.child(presses);
            if let Some(error) = &state.record_error {
                box_col = box_col.child(
                    text(error.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.danger())
                        .wrap(),
                );
            }
            let pending = state.pending_conflict.as_ref();
            if let Some(conflict) = pending {
                let offer = conflict.offer;
                let actions = row()
                    .key("keyboard-conflict-actions")
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        primitives::button::<S>(
                            p,
                            offer.label(),
                            ButtonVariant::Primary,
                            ButtonSize::Sm,
                            move |st: &mut S| {
                                if st.keyboard_mut().resolve_conflict(offer).is_ok() {
                                    persist(st);
                                }
                            },
                        )
                        .key("keyboard-conflict-accept"),
                    )
                    .child(
                        primitives::button::<S>(
                            p,
                            "Cancel",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |st: &mut S| {
                                st.keyboard_mut().cancel_conflict();
                            },
                        )
                        .key("keyboard-conflict-cancel"),
                    );
                box_col = box_col.child(actions);
            } else {
                let keep_enabled = !recording.presses.is_empty();
                let actions = row()
                    .key("keyboard-recorder-actions")
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        primitives::button::<S>(
                            p,
                            "Keep key",
                            ButtonVariant::Primary,
                            ButtonSize::Sm,
                            |st: &mut S| {
                                if st.keyboard_mut().commit_recording().is_ok() {
                                    persist(st);
                                }
                            },
                        )
                        .key("keyboard-keep")
                        .disabled(!keep_enabled)
                        .opacity(if keep_enabled { 1.0 } else { 0.55 }),
                    )
                    .child(
                        primitives::button::<S>(
                            p,
                            "Cancel",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |st: &mut S| {
                                st.keyboard_mut().cancel_recording();
                            },
                        )
                        .key("keyboard-cancel-recording"),
                    );
                box_col = box_col.child(actions);
            }
            body = body.child(box_col);
        }
    } else {
        body = body.child(
            primitives::button::<S>(
                p,
                "Record key",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |st: &mut S| {
                    st.keyboard_mut().start_recording();
                },
            )
            .key("keyboard-record")
            .description(format!("Record a key for {}", def.label)),
        );
    }

    if let Some(error) = &state.refusal {
        body = body.child(refusal_block(p, error, scale));
    } else if let Some(error) = &state.record_error {
        body = body.child(error_banner(p, scale, error));
    }
    primitives::card(p)
        .key("keyboard-detail-card")
        .w_full()
        .padding(metrics::space::S3)
        .child(body)
}

fn refusal_block(p: &Palette, error: &KeyboardError, scale: f32) -> El {
    let mut block = col()
        .key("keyboard-refusal")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S1)
        .radius(metrics::radius::MD)
        .fill(p.danger_soft())
        .role(a11y::STATUS)
        .label(error.message())
        .child(
            text(error.message())
                .font(typography::style("text-caption", scale))
                .color(p.danger_on_soft())
                .wrap(),
        );
    if let KeyboardError::Clashes { clashes, .. } = error {
        for clash in clashes.iter().filter(|clash| clash.blocks()) {
            block = block.child(
                row()
                    .key(format!("keyboard-clash-{}", clash.action))
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(primitives::kbd(p, display_key(&clash.keys), scale))
                    .child(
                        text(format!(
                            "Already used by {} ({}).",
                            action_label(clash.action),
                            if clash.built_in { "built-in" } else { "your key" }
                        ))
                        .font(typography::style("text-caption", scale))
                        .color(p.danger_on_soft())
                        .wrap(),
                    ),
            );
        }
    }
    block
}

fn error_banner(p: &Palette, scale: f32, message: &str) -> El {
    row()
        .key("keyboard-error")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .radius(metrics::radius::MD)
        .fill(p.danger_soft())
        .role(a11y::STATUS)
        .label(message.to_owned())
        .child(icons::icon("alert", 16.0, p.danger()))
        .child(
            text(message.to_owned())
                .font(typography::style("text-caption", scale))
                .color(p.danger_on_soft())
                .wrap()
                .grow(1.0),
        )
}

fn problem_detail_text(problem: &KeyboardProblem) -> String {
    match problem.reason {
        ProblemReason::Unreadable => "Mailbox cannot read this saved key.".into(),
        ProblemReason::UnknownAction => {
            "An action this version of Mailbox does not have.".into()
        }
        ProblemReason::DidNotLoad => format!(
            "{}: this key did not load in this version.",
            action_label(&problem.action)
        ),
        ProblemReason::Aside => format!(
            "{} clashes with {} {}.",
            action_label(&problem.action),
            problem
                .blocked_by
                .as_deref()
                .map_or("another action", action_label),
            display_key(&problem.blocked_keys)
        ),
    }
}

fn problems_card<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    scale: f32,
) -> El {
    let problems = state.keyboard_problems();
    let whole = state.whole_problem();
    let kind = state.problem_kind();
    let count = problems.len();
    let title = if whole {
        "Mailbox could not read your saved keys".to_owned()
    } else {
        match kind {
            ProblemKind::Mixed => format!("{count} of your keys do not work"),
            ProblemKind::Aside => {
                if count == 1 {
                    "1 of your keys is set aside".to_owned()
                } else {
                    format!("{count} of your keys are set aside")
                }
            }
            ProblemKind::Load => {
                if count == 1 {
                    "1 of your keys did not load in this version".to_owned()
                } else {
                    format!("{count} of your keys did not load in this version")
                }
            }
        }
    };
    let body = if whole {
        "Your saved keys are not in a form this version reads. Mailbox keeps them until you select Reset all. Built-in keys work, and you can add keys of your own."
    } else {
        "Mailbox keeps them until you remove them."
    };
    let head_label = if whole {
        "Reset all".to_owned()
    } else {
        format!("Remove {count}")
    };
    let head = if whole {
        primitives::button::<S>(
            p,
            head_label.clone(),
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |st: &mut S| {
                st.keyboard_mut().request_reset();
            },
        )
        .key("keyboard-problems-reset")
    } else {
        primitives::button::<S>(
            p,
            head_label.clone(),
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |st: &mut S| {
                if st.keyboard_mut().clear_problems() {
                    persist(st);
                }
            },
        )
        .key("keyboard-problems-clear")
    };
    let mut block = col()
        .key("keyboard-problems")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::LG)
        .fill(p.surface_card())
        .border(1.0, p.warning())
        .role(a11y::GROUP)
        .label(title.clone())
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(icons::icon("alert", 16.0, p.warning()))
                .child(
                    text(title)
                        .font(typography::style("text-label", scale))
                        .color(p.warning())
                        .grow(1.0),
                )
                .child(head),
        )
        .child(
            text(body)
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    for (index, problem) in problems.iter().enumerate() {
        let key_label = if problem.keys.is_empty() {
            "Unreadable".to_owned()
        } else {
            display_key(&problem.keys)
        };
        let detail = problem_detail_text(problem);
        block = block.child(
            row()
                .key(format!("keyboard-problem-{index}"))
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::kbd(p, key_label, scale))
                .child(
                    text(detail)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .wrap()
                        .grow(1.0),
                )
                .child(
                    primitives::icon_button::<S>(
                        p,
                        "x",
                        format!("Remove problem {}", index + 1),
                        false,
                        ButtonSize::Sm,
                        move |st: &mut S| {
                            if st.keyboard_mut().remove_problem_at(index) {
                                persist(st);
                            }
                        },
                    )
                    .key(format!("keyboard-problem-remove-{index}")),
                ),
        );
    }
    block
}

fn preset_prompt_card<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    scale: f32,
) -> Option<El> {
    let prompt = state.pending_preset.as_ref()?;
    let preset = preset_by_id(prompt.preset)?;
    let count = prompt.clashes.len();
    let body = if count == 1 {
        "1 key of your own clashes with them. Mailbox sets it aside and keeps it saved. It works again when you switch back.".to_owned()
    } else {
        format!(
            "{count} keys of your own clash with them. Mailbox sets them aside and keeps them saved. They work again when you switch back."
        )
    };
    let mut block = primitives::card(p)
        .key("keyboard-preset-dialog")
        .w_full()
        .padding(metrics::space::S3)
        .child(
            col()
                .w_full()
                .gap(metrics::space::S2)
                .role(a11y::GROUP)
                .label(format!("Switch to the {} keys?", preset.name))
                .child(
                    text(format!("Switch to the {} keys?", preset.name))
                        .font(typography::style("text-subtitle", scale))
                        .color(p.fg()),
                )
                .child(
                    text(body)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                ),
        );
    for (index, clash) in prompt.clashes.iter().enumerate() {
        block = block.child(
            row()
                .key(format!("keyboard-preset-clash-{index}"))
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::kbd(p, display_key(&clash.keys), scale))
                .child(
                    text(format!(
                        "{} clashes with {} {}.",
                        action_label(clash.action),
                        action_label(clash.blocked_by),
                        display_key(&clash.blocked_keys)
                    ))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .wrap()
                    .grow(1.0),
                ),
        );
    }
    let actions = row()
        .key("keyboard-preset-dialog-actions")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(
            primitives::button::<S>(
                p,
                "Cancel",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |st: &mut S| {
                    st.keyboard_mut().cancel_preset();
                },
            )
            .key("keyboard-preset-cancel"),
        )
        .child(
            primitives::button::<S>(
                p,
                "Switch",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                |st: &mut S| {
                    if st.keyboard_mut().confirm_preset() {
                        persist(st);
                    }
                },
            )
            .key("keyboard-preset-confirm"),
        );
    Some(block.child(actions))
}

fn reset_prompt_card<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    scale: f32,
) -> Option<El> {
    let prompt = state.pending_reset.as_ref()?;
    let count = prompt.entries.len();
    let title = if prompt.unreadable {
        "Remove your saved keys?".to_owned()
    } else if count == 1 {
        "Remove your key?".to_owned()
    } else {
        format!("Remove your {count} keys?")
    };
    let body = if prompt.unreadable {
        "Mailbox cannot read them, so it cannot list them. Every action keeps its built-in keys."
    } else {
        "Every action keeps its built-in keys."
    };
    let confirm_label = if prompt.unreadable {
        "Remove saved keys".to_owned()
    } else if count == 1 {
        "Remove 1 key".to_owned()
    } else {
        format!("Remove {count} keys")
    };
    let mut block = col()
        .key("keyboard-reset-dialog")
        .w_full()
        .padding(metrics::space::S3)
        .gap(metrics::space::S2)
        .radius(metrics::radius::LG)
        .fill(p.surface_card())
        .border(1.0, p.danger())
        .role(a11y::GROUP)
        .label(title.clone())
        .child(
            text(title)
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(
            text(body)
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    if !prompt.unreadable {
        for (index, entry) in prompt.entries.iter().enumerate() {
            let key_label = if entry.keys.is_empty() {
                "Unreadable".to_owned()
            } else {
                display_key(&entry.keys)
            };
            let label = match entry.kind {
                ResetEntryKind::Own => action_label(&entry.action).to_owned(),
                ResetEntryKind::Aside => {
                    format!("{} (set aside)", action_label(&entry.action))
                }
                ResetEntryKind::Load => {
                    format!("{} (did not load)", action_label(&entry.action))
                }
                ResetEntryKind::UnknownAction => {
                    "An action this version of Mailbox does not have (did not load)".into()
                }
            };
            block = block.child(
                row()
                    .key(format!("keyboard-reset-entry-{index}"))
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(primitives::kbd(p, key_label, scale))
                    .child(
                        text(label)
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted())
                            .wrap()
                            .grow(1.0),
                    ),
            );
        }
    }
    let actions = row()
        .key("keyboard-reset-dialog-actions")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(
            primitives::button::<S>(
                p,
                "Cancel",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |st: &mut S| {
                    st.keyboard_mut().cancel_reset();
                },
            )
            .key("keyboard-reset-cancel"),
        )
        .child(
            primitives::button::<S>(
                p,
                confirm_label.clone(),
                ButtonVariant::Primary,
                ButtonSize::Sm,
                |st: &mut S| {
                    if st.keyboard_mut().confirm_reset() {
                        persist(st);
                    }
                },
            )
            .key("keyboard-reset-confirm"),
        );
    Some(block.child(actions))
}

fn footer_actions<S: KeyboardHost + 'static>(
    p: &Palette,
    state: &KeyboardState,
    scale: f32,
) -> El {
    let can_undo = state.can_undo();
    let can_redo = state.can_redo();
    let can_reset = state.has_customizations();
    row()
        .key("keyboard-footer-actions")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(
            primitives::button::<S>(
                p,
                "Undo",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |st: &mut S| {
                    if st.keyboard_mut().undo() {
                        persist(st);
                    }
                },
            )
            .key("keyboard-undo")
            .disabled(!can_undo)
            .opacity(if can_undo { 1.0 } else { 0.55 }),
        )
        .child(
            primitives::button::<S>(
                p,
                "Redo",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |st: &mut S| {
                    if st.keyboard_mut().redo() {
                        persist(st);
                    }
                },
            )
            .key("keyboard-redo")
            .disabled(!can_redo)
            .opacity(if can_redo { 1.0 } else { 0.55 }),
        )
        .child(
            primitives::button_with_icon::<S>(
                p,
                "refresh",
                "Reset to default",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |st: &mut S| {
                    st.keyboard_mut().request_reset();
                },
            )
            .key("keyboard-reset")
            .disabled(!can_reset)
            .opacity(if can_reset { 1.0 } else { 0.55 }),
        )
}

fn status_bar(p: &Palette, status: &SaveStatus, scale: f32) -> El {
    let (fill, fg, icon_name) = match status {
        SaveStatus::Error(_) => (p.danger_soft(), p.danger_on_soft(), "alert"),
        SaveStatus::Saved(_) => (p.surface(), p.fg(), "check"),
        SaveStatus::Saving => (p.surface(), p.fg_muted(), "clock"),
        SaveStatus::Dirty => (p.accent_soft(), p.accent_on_soft(), "keyboard"),
        SaveStatus::Idle => (p.surface(), p.fg_muted(), "info"),
    };
    let message = status.message();
    row()
        .key("keyboard-status")
        .w_full()
        .min_h(40.0)
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .fill(fill)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .role(a11y::STATUS)
        .label(message.clone())
        .child(icons::icon(icon_name, 16.0, fg))
        .child(
            text(message)
                .font(typography::style("text-caption", scale))
                .color(fg)
                .wrap()
                .grow(1.0),
        )
}

fn scope_sentence(def: &crate::keyboard::ActionDef) -> String {
    let one_press = !def.scopes.iter().all(|scope| scope.takes_steps());
    if def.scopes.iter().any(|scope| matches!(*scope, Scope::App)) {
        "Works on every page.".to_owned()
    } else if def.scopes.contains(&Scope::Mail) && def.scopes.contains(&Scope::Calendar) {
        "Works in mail and the calendar.".to_owned()
    } else if def.scopes.contains(&Scope::Mail) {
        if one_press {
            "Works in mail. One press only.".to_owned()
        } else {
            "Works in mail.".to_owned()
        }
    } else if def.scopes.contains(&Scope::Compose) {
        "Works while you write. One press only.".to_owned()
    } else if def.scopes.contains(&Scope::Editor) {
        "Works in the text editor. One press only.".to_owned()
    } else {
        "Works in the app.".to_owned()
    }
}
