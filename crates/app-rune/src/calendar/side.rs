use mailbox_app_core::calendar_month::civil_date;
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, metrics, typography, Palette};
use rune::{col, el, row, spacer, text, Color, El};
use super::types::*;
use super::util::*;

pub(crate) fn calendar_sidebar<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let mut side = col()
        .key("calendar-sidebar")
        .w(SIDE_WIDTH)
        .min_w(SIDE_WIDTH)
        .h_full()
        .min_h(0.0)
        .fill(p.nav_ground())
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line())
        .role(a11y::NAVIGATION)
        .label("Calendar");
    side = side
        .child(
            col()
                .w_full()
                .px(metrics::space::S4)
                .pt(metrics::space::S4)
                .gap(2.0)
                .child(
                    text("All accounts")
                        .font(typography::style_weight("text-subtitle", 600.0, scale))
                        .color(p.fg()),
                )
                .child(
                    text(if s.calendar().calendars.is_empty() {
                        "8 calendars".to_string()
                    } else {
                        format!(
                            "{} calendar{}",
                            s.calendar().calendars.len(),
                            if s.calendar().calendars.len() == 1 { "" } else { "s" }
                        )
                    })
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                ),
        )
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .pt(10.0)
                .child(new_event_button::<S>(p, scale)),
        );
    side = side
        .child(mini_month::<S>(s, p, scale))
        .child(calendars_list::<S>(s, p, scale))
        .child(spacer())
        .child(booking_footer::<S>(s, p, scale));
    side
}

fn new_event_button<S: CalendarHost + 'static>(p: &Palette, scale: f32) -> El {
    row()
        .key("calendar-new-event")
        .grow(1.0)
        .h(32.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .radius(metrics::radius::MD)
        .fill(p.primary())
        .hover_fill(p.primary_hover())
        .press_fill(p.primary_active())
        .role(a11y::BUTTON)
        .label("New event")
        .description("Create a new event")
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .on_press(|s: &mut S| {
            let day = s.calendar().selected_day;
            s.calendar_mut().open_quick_create(day);
        })
        .child(icons::icon("plus", 14.0, p.fg_on_primary()))
        .child(
            text("New event")
                .font(typography::style("text-label", scale))
                .color(p.fg_on_primary()),
        )
}

fn mini_month<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let view = civil_date(cal.sidebar_month_day);
    let days = cal.sidebar_month_days();
    let prev = primitives::icon_button(
        p,
        "chevron-left",
        "Previous month",
        false,
        ButtonSize::Sm,
        |s: &mut S| s.calendar_mut().step_sidebar_month(-1),
    )
    .key("calendar-sidebar-prev-month");
    let next = primitives::icon_button(
        p,
        "chevron-right",
        "Next month",
        false,
        ButtonSize::Sm,
        |s: &mut S| s.calendar_mut().step_sidebar_month(1),
    )
    .key("calendar-sidebar-next-month");
    let mut block = col()
        .key("calendar-mini-month")
        .w_full()
        .px(metrics::space::S2)
        .pt(metrics::space::S3)
        .gap(0.0)
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(metrics::space::S2)
                .gap(0.0)
                .center_y()
                .child(
                    text(format!("{} {}", month_name(view.month), view.year))
                        .font(typography::style_weight("text-label", 600.0, scale))
                        .color(p.fg()),
                )
                .child(spacer())
                .child(prev)
                .child(next),
        );
    let mut headings = row().w_full().gap(0.0).items_center();
    for offset in 0..7 {
        let index = ((cal.first_day + offset as i32).rem_euclid(7)) as usize;
        headings = headings.child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(20.0)
                .justify_center()
                .child(
                    text(WEEKDAY_MIN[index])
                        .font(typography::style("text-micro", scale))
                        .color(p.fg_subtle()),
                ),
        );
    }
    block = block.child(headings);
    for row_index in 0..MONTH_ROWS {
        let mut week = row().w_full().gap(0.0);
        for column in 0..7 {
            let day = days[row_index * 7 + column];
            let date = civil_date(day);
            let in_month = date.year == view.year && date.month == view.month;
            let selected = cal.selected_day == day;
            let today = cal.today == day;
            let number_color = if selected {
                p.fg_on_primary()
            } else if today {
                p.accent_solid()
            } else if in_month {
                p.fg()
            } else {
                p.fg_subtle()
            };
            let circle_fill = if selected {
                p.accent_solid()
            } else if today {
                p.accent_soft()
            } else {
                Color::TRANSPARENT
            };
            week = week.child(
                row()
                    .key(format!("calendar-mini-day-{day}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(26.0)
                    .justify_center()
                    .center_y()
                    .radius(metrics::radius::MD)
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .role(a11y::BUTTON)
                    .label(long_day_date(day))
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.focus_color())
                    .on_press(move |s: &mut S| {
                        s.calendar_mut().select_day(day);
                        if s.calendar().mode == CalendarMode::Bookings {
                            s.calendar_mut().set_mode(CalendarMode::Week);
                        }
                    })
                    .child(
                        el()
                            .size(22.0, 22.0)
                            .radius(11.0)
                            .center()
                            .fill(circle_fill)
                            .child(
                                text(date.day.to_string())
                                    .font(typography::style_weight(
                                        "text-caption",
                                        if selected || today { 600.0 } else { 400.0 },
                                        scale,
                                    ))
                                    .color(number_color),
                            ),
                    ),
            );
        }
        block = block.child(week);
    }
    block
}

fn calendars_list<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let mut list = col()
        .w_full()
        .px(metrics::space::S2)
        .pt(metrics::space::S3)
        .gap(1.0)
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .pb(metrics::space::S1)
                .child(
                    text("Calendars")
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle()),
                ),
        );
    if !cal.calendars.is_empty() {
        for row_data in cal.calendars.clone() {
            let key = row_data.key.clone();
            let name = if row_data.account_name.is_empty() {
                row_data.name.clone()
            } else {
                format!("{} · {}", row_data.account_name, row_data.name)
            };
            let hidden = cal.is_calendar_hidden(&key);
            let tone = row_data.tone;
            list = list.child(
                row()
                    .key(format!("calendar-row-{}", row_data.id))
                    .w_full()
                    .h(30.0)
                    .px(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .center_y()
                    .radius(metrics::radius::MD)
                    .opacity(if hidden { 0.45 } else { 1.0 })
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.focus_color())
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .role(a11y::LIST_ITEM)
                    .label(name.clone())
                    .checked(!hidden)
                    .on_press(move |s: &mut S| s.calendar_mut().toggle_calendar(&key))
                    .child(primitives::account_dot(p, tone, 8.0))
                    .child(
                        text(name)
                            .font(typography::style("text-label", scale))
                            .color(if hidden { p.fg_subtle() } else { p.fg() })
                            .grow(1.0),
                    ),
            );
        }
        return list;
    }
    for (name, tone) in [("Gmail", 1usize), ("Fastmail", 2), ("Work", 3)] {
        let mut swatches = row().gap(2.0).items_center();
        for offset in [0usize, 3, 6] {
            swatches = swatches.child(
                el()
                    .size(8.0, 8.0)
                    .radius(2.0)
                    .fill(p.account(tone + offset)),
            );
        }
        let hidden = cal.is_calendar_hidden(name);
        list = list.child(
            row()
                .key(format!("calendar-account-{}", name.to_lowercase()))
                .w_full()
                .h(30.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .opacity(if hidden { 0.45 } else { 1.0 })
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .role(a11y::LIST_ITEM)
                .label(name)
                .checked(!hidden)
                .on_press(move |s: &mut S| s.calendar_mut().toggle_calendar(name))
                .child(primitives::account_dot(p, tone, 8.0))
                .child(
                    text(name)
                        .font(typography::style("text-label", scale))
                        .color(if hidden { p.fg_subtle() } else { p.fg() })
                        .grow(1.0),
                )
                .child(swatches),
        );
    }
    list
}

fn booking_footer<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let upcoming = cal
        .bookings
        .iter()
        .filter(|booking| booking_visible(booking, BookingView::Upcoming, cal.today))
        .count();
    let active = cal.mode == CalendarMode::Bookings;
    col()
        .key("calendar-booking-footer")
        .w_full()
        .px(metrics::space::S2)
        .pb(metrics::space::S2)
        .gap(1.0)
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .pt(metrics::space::S2)
                .pb(metrics::space::S1)
                .child(
                    text("Booking")
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle()),
                ),
        )
        .child(
            row()
                .key("calendar-copy-booking-link")
                .w_full()
                .h(30.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .hover_fill(p.surface_hover())
                .role(a11y::BUTTON)
                .label("Copy booking link")
                .description("Copy your booking link")
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .on_press(|s: &mut S| s.calendar_mut().copy_booking_link())
                .child(icons::icon(
                    if cal.booking_link_copied { "check" } else { "link" },
                    14.0,
                    p.fg_muted(),
                ))
                .child(
                    text(if cal.booking_link_copied { "Link copied" } else { "Copy booking link" }
                        .to_string())
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                ),
        )
        .child(
            row()
                .key("calendar-mode-booking")
                .w_full()
                .h(30.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .fill(if active {
                    p.surface_selected()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .role(a11y::BUTTON)
                .label("Bookings")
                .description(format!("Open bookings, {upcoming} upcoming"))
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .on_press(|s: &mut S| s.calendar_mut().set_mode(CalendarMode::Bookings))
                .child(icons::icon(
                    "users",
                    14.0,
                    if active { p.fg() } else { p.fg_muted() },
                ))
                .child(
                    text("Bookings")
                        .font(typography::style("text-label", scale))
                        .color(if active { p.fg() } else { p.fg_muted() })
                        .grow(1.0),
                )
                .child(
                    row()
                        .min_w(18.0)
                        .h(18.0)
                        .px(5.0)
                        .radius(metrics::radius::SM)
                        .center()
                        .fill(p.surface_hover())
                        .child(
                            text(upcoming.to_string())
                                .font(typography::style("text-micro", scale))
                                .color(p.fg_muted()),
                        ),
                ),
        )
}

/// Event detail or draft editor, shown as a panel over the main calendar area.
pub(crate) fn detail_overlay<S: CalendarHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
) -> Option<El> {
    let cal = s.calendar();
    let inner = if cal.draft.is_some() {
        draft_panel::<S>(s, p, scale)
    } else if let Some(event) = cal
        .selected_event
        .as_deref()
        .and_then(|id| cal.events.iter().find(|event| event.id == id))
    {
        event_detail::<S>(s, event, p, scale)
    } else {
        return None;
    };
    let mut card = primitives::card(p)
        .key("calendar-side")
        .w(DETAIL_WIDTH)
        .padding(metrics::space::S4)
        .on_layout(|s: &mut S, rect: [f32; 4]| s.calendar_mut().set_overlay_height(rect[3]))
        .child(inner);
    card = if cal.draft.is_some() {
        if let Some((x, y)) = cal.draft_overlay_pin() {
            card.pin(Some(x), Some(y), None, None)
        } else {
            card.pin(None, None, Some(16.0), Some(16.0))
        }
    } else {
        card.pin(None, None, Some(16.0), Some(16.0))
    };
    Some(primitives::apply_shadow(card, p.shadow_popover()))
}

fn event_detail<S: CalendarHost + 'static>(
    s: &S,
    event: &Event,
    p: &Palette,
    scale: f32,
) -> El {
    let edit_id = event.id.clone();
    let delete_id = event.id.clone();
    let create_id = event.id.clone();
    let copy_id = event.id.clone();
    let copied = s.calendar().meeting_link_copied;
    let tone = p.account(event.color_tone);
    let account = if event.account_name.is_empty() {
        CalendarState::calendar_name_for_tone(event.color_tone).to_string()
    } else {
        event.account_name.clone()
    };
    let calendar_label = if event.calendar.is_empty() {
        account
    } else {
        format!("{account} · {}", event.calendar)
    };
    let location = if event.location.is_empty() {
        row()
    } else {
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(icons::icon("map-pin", 14.0, p.fg_subtle()))
            .child(
                text(event.location.clone())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .wrap(),
            )
    };
    let actions = row()
        .w_full()
        .gap(metrics::space::S2)
        .child(primitives::button_with_icon(
            p,
            "pencil",
            "Edit",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            move |s: &mut S| {
                s.calendar_mut().open_editor(&edit_id);
            },
        ))
        .child(primitives::button_with_icon(
            p,
            "trash",
            "Delete",
            ButtonVariant::Danger,
            ButtonSize::Sm,
            move |s: &mut S| {
                s.calendar_mut().delete_event(&delete_id);
            },
        ));
    let mut details = col()
        .key("event-detail")
        .w_full()
        .gap(metrics::space::S3)
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(
                    text(event.calendar.clone())
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle()),
                )
                .child(spacer())
                .child(primitives::icon_button(
                    p,
                    "x",
                    "Close event",
                    false,
                    ButtonSize::Sm,
                    |s: &mut S| s.calendar_mut().clear_selection(),
                )),
        )
        .child(
            text(event.title.clone())
                .font(typography::style("text-subtitle", scale))
                .color(p.fg())
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(el().w(3.0).h(28.0).radius(1.5).fill(tone))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(event_date_label(event))
                                .font(typography::style("text-label", scale))
                                .color(p.fg())
                                .wrap(),
                        )
                        .child(
                            text(compact_time_range(event))
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .truncate(),
                        ),
                ),
        )
        .child(location)
        .child(
            row()
                .w_full()
                .items_start()
                .gap(metrics::space::S2)
                .child(icons::icon("calendar", 14.0, p.fg_subtle()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text("Calendar")
                                .font(typography::style("text-label-sm", scale))
                                .color(p.fg_subtle()),
                        )
                        .child(
                            text(calendar_label)
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .wrap(),
                        ),
                ),
        );
    if !event.notes.is_empty() {
        details = details.child(
            row()
                .w_full()
                .items_start()
                .gap(metrics::space::S2)
                .child(icons::icon("notebook", 14.0, p.fg_subtle()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text("Notes")
                                .font(typography::style("text-label-sm", scale))
                                .color(p.fg_subtle()),
                        )
                        .child(
                            text(event.notes.clone())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .wrap(),
                        ),
                ),
        );
    }
    if !event.guests.is_empty() {
        details = details.child(
            row()
                .w_full()
                .items_start()
                .gap(metrics::space::S2)
                .child(icons::icon("users", 14.0, p.fg_subtle()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text("Guests")
                                .font(typography::style("text-label-sm", scale))
                                .color(p.fg_subtle()),
                        )
                        .child(
                            text(event.guests.join(", "))
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .wrap(),
                        ),
                ),
        );
    }
    if event.repeat != RepeatChoice::None || event.repeats {
        let repeat_label = if event.repeat != RepeatChoice::None {
            event.repeat.label()
        } else {
            "Repeats"
        };
        details = details.child(
            row()
                .w_full()
                .items_start()
                .gap(metrics::space::S2)
                .child(icons::icon("refresh", 14.0, p.fg_subtle()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text("Repeat")
                                .font(typography::style("text-label-sm", scale))
                                .color(p.fg_subtle()),
                        )
                        .child(
                            text(repeat_label)
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .wrap(),
                        ),
                ),
        );
    }
    if event.meeting_url.is_empty() {
        details = details.child(
            col()
                .w_full()
                .gap(metrics::space::S1)
                .child(
                    text("Meeting link")
                        .font(typography::style("text-label-sm", scale))
                        .color(p.fg_subtle()),
                )
                .child(
                    primitives::button(
                        p,
                        "Create meeting link",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        move |s: &mut S| {
                            s.calendar_mut().create_meeting_link(&create_id);
                        },
                    )
                    .key("event-create-meeting"),
                ),
        );
    } else {
        details = details.child(
            col()
                .w_full()
                .gap(metrics::space::S1)
                .child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(icons::icon("video", 14.0, p.fg_subtle()))
                        .child(
                            text("Join meeting")
                                .font(typography::style("text-label-sm", scale))
                                .color(p.fg_subtle()),
                        ),
                )
                .child(
                    text(event.meeting_url.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .wrap(),
                )
                .child(
                    primitives::button(
                        p,
                        if copied { "Link copied" } else { "Copy link" },
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        move |s: &mut S| {
                            s.calendar_mut().copy_meeting_link(&copy_id);
                        },
                    )
                    .key("event-copy-meeting"),
                ),
        );
    }
    details.child(actions)
}

fn draft_panel<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let Some(draft) = cal.draft.as_ref() else {
        return col();
    };
    let title_error = cal
        .draft_error
        .as_deref()
        .is_some_and(|message| message.contains("title"));
    let guests_error = cal
        .draft_error
        .as_deref()
        .is_some_and(|message| message.to_lowercase().contains("guest"));
    let title_input = rune::text_input(&draft.title, typography::style("text-control", scale))
        .key("draft-title")
        .label("Event title")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("Event title", p.fg_subtle())
        .autofocus()
        .on_edit(|s: &mut S| &mut s.calendar_mut().draft_mut().title);
    let location_input =
        rune::text_input(&draft.location, typography::style("text-control", scale))
            .key("draft-location")
            .label("Location")
            .role(a11y::TEXTBOX)
            .single_line()
            .grow(1.0)
            .color(p.fg())
            .placeholder("Location", p.fg_subtle())
            .on_edit(|s: &mut S| &mut s.calendar_mut().draft_mut().location);
    let notes_input = rune::text_input(&draft.notes, typography::style("text-control", scale))
        .key("draft-notes")
        .label("Notes")
        .role(a11y::TEXTBOX)
        .grow(1.0)
        .min_w(0.0)
        .min_h(52.0)
        .color(p.fg())
        .placeholder("Notes", p.fg_subtle())
        .return_inserts_newline(true)
        .on_edit(|s: &mut S| &mut s.calendar_mut().draft_mut().notes);
    let guests_input = rune::text_input(&draft.guests, typography::style("text-control", scale))
        .key("draft-guests")
        .label("Guests")
        .role(a11y::TEXTBOX)
        .grow(1.0)
        .min_w(0.0)
        .min_h(34.0)
        .color(p.fg())
        .placeholder("Guests, commas or new lines", p.fg_subtle())
        .return_inserts_newline(true)
        .on_edit(|s: &mut S| &mut s.calendar_mut().draft_mut().guests);
    let mut panel = col()
        .key("draft-panel")
        .w_full()
        .gap(metrics::space::S3)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(if draft.editing.is_some() {
                        "Edit event"
                    } else {
                        "New event"
                    })
                    .font(typography::style("text-heading", scale))
                    .color(p.fg()),
                )
                .child(spacer())
                .child(primitives::icon_button(
                    p,
                    "x",
                    "Close editor",
                    false,
                    ButtonSize::Sm,
                    |s: &mut S| s.calendar_mut().cancel_draft(),
                )),
        )
        .child(primitives::field_shell(p, title_input, title_error))
        .child(primitives::field_shell(p, location_input, false))
        .child(multiline_field(p, scale, "Notes", notes_input, false))
        .child(multiline_field(
            p,
            scale,
            "Guests",
            guests_input,
            guests_error,
        ))
        .child(repeat_picker::<S>(p, scale, draft.repeat))
        .child(
            text(format!(
                "{} · {}",
                long_day_date(draft.day),
                if draft.all_day {
                    "All day".to_string()
                } else {
                    format!(
                        "{} to {}",
                        format_minute(draft.start_minute),
                        format_minute(draft.end_minute)
                    )
                }
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_muted())
            .wrap(),
        );
    if !draft.all_day {
        panel = panel
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .child(stepper::<S>(p, scale, "Start", draft.start_minute, true))
                    .child(stepper::<S>(p, scale, "End", draft.end_minute, false)),
            );
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .child(
                primitives::button(
                    p,
                    if draft.all_day {
                        "All day: on"
                    } else {
                        "All day: off"
                    },
                    if draft.all_day {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ButtonSize::Sm,
                    |s: &mut S| s.calendar_mut().toggle_draft_all_day(),
                )
                .checked(draft.all_day),
            ),
    );
    if let Some(error) = cal.draft_error.as_deref() {
        panel = panel.child(
            text(error.to_string())
                .font(typography::style("text-caption", scale))
                .color(p.danger())
                .wrap()
                .role(a11y::STATUS),
        );
    }
    panel.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .child(spacer())
            .child(primitives::button(
                p,
                "Cancel",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().cancel_draft(),
            ))
            .child(primitives::button(
                p,
                "Save",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                |s: &mut S| {
                    s.calendar_mut().save_draft();
                },
            )),
    )
}

fn multiline_field(
    p: &Palette,
    scale: f32,
    label: &'static str,
    input: El,
    invalid: bool,
) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(
            text(label)
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
        .child(
            row()
                .w_full()
                .px(metrics::space::S2)
                .py(metrics::space::S2)
                .radius(metrics::radius::MD)
                .fill(p.surface_raised())
                .border(1.0, if invalid { p.danger() } else { p.line() })
                .hover_border(if invalid {
                    p.danger()
                } else {
                    p.control_hover()
                })
                .focus_within_ring(
                    1.0,
                    1.0,
                    if invalid {
                        p.danger()
                    } else {
                        p.accent_solid()
                    },
                )
                .items_start()
                .child(input),
        )
}

fn repeat_picker<S: CalendarHost + 'static>(
    p: &Palette,
    scale: f32,
    current: RepeatChoice,
) -> El {
    let mut picker = col()
        .w_full()
        .gap(metrics::space::S1)
        .child(
            text("Repeat")
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        );
    for choices in RepeatChoice::ALL.as_slice().chunks(3) {
        let mut line = row().w_full().gap(metrics::space::S1);
        for &choice in choices {
            let active = current == choice;
            line = line.child(
                primitives::button(
                    p,
                    choice.label(),
                    if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ButtonSize::Sm,
                    move |s: &mut S| s.calendar_mut().set_draft_repeat(choice),
                )
                .key(format!(
                    "draft-repeat-{}",
                    choice.label().to_lowercase().replace(' ', "-")
                ))
                .checked(active)
                .grow(1.0),
            );
        }
        picker = picker.child(line);
    }
    picker
}

fn stepper<S: CalendarHost + 'static>(
    p: &Palette,
    scale: f32,
    label: &'static str,
    minute: i32,
    start: bool,
) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(label)
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S1)
                .center_y()
                .child(
                    primitives::button(
                        p,
                        "-15",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        move |s: &mut S| s.calendar_mut().adjust_draft_time(start, -15),
                    )
                    .description(format!("{label} earlier")),
                )
                .child(
                    row().grow(1.0).justify_center().child(
                        text(format_minute(minute))
                            .font(typography::style("text-label", scale))
                            .color(p.fg())
                            .role(a11y::STATUS),
                    ),
                )
                .child(
                    primitives::button(
                        p,
                        "+15",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        move |s: &mut S| s.calendar_mut().adjust_draft_time(start, 15),
                    )
                    .description(format!("{label} later")),
                ),
        )
}
