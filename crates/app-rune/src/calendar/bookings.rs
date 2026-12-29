use mailbox_app_core::booking_ui;
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, states, typography, Palette};
use rune::{col, el, row, spacer, text, Color, El, Tx};
use super::types::*;
use super::util::*;

pub(crate) fn bookings_screen<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let selected = cal.selected_booking();
    let header = bookings_header::<S>(s, p, scale);
    let groups = cal.group_bookings();
    let body: El = if groups.is_empty() {
        let (title, description) = booking_empty_copy(cal);
        col()
            .key("bookings-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(metrics::space::S4)
            .child(
                primitives::card(p)
                    .key("bookings-empty")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .child(states::empty_state(
                        p,
                        "calendar",
                        &title,
                        &description,
                        None,
                        scale,
                    )),
            )
    } else {
        let mut scroll_body = col()
            .w_full()
            .px(metrics::space::S2)
            .pt(metrics::space::S1)
            .pb(metrics::space::S6)
            .gap(0.0);
        for group in &groups {
            scroll_body = scroll_body.child(
                row()
                    .w_full()
                    .px(metrics::space::S2)
                    .pt(metrics::space::S4)
                    .pb(6.0)
                    .child(
                        text(group.title.clone())
                            .font(typography::style("text-label-sm", scale))
                            .color(p.fg_subtle()),
                    ),
            );
            for id in &group.ids {
                if let Some(booking) = cal.bookings.iter().find(|booking| &booking.id == id) {
                    scroll_body = scroll_body.child(booking_row::<S>(
                        booking,
                        cal.selected_booking.as_deref() == Some(booking.id.as_str()),
                        p,
                        scale,
                    ));
                }
            }
        }
        let list_pane = col()
            .key("booking-list")
            .w(BOOKING_LIST_WIDTH)
            .min_w(BOOKING_LIST_WIDTH)
            .h_full()
            .min_h(0.0)
            .border_sides([0.0, 1.0, 0.0, 0.0], p.line())
            .child(
                lists::vertical_scroll()
                    .key("booking-scroll")
                    .child(scroll_body),
            );
        let detail_pane = col()
            .key("booking-detail")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .child(
                lists::vertical_scroll().child(
                    col().w_full().px(40.0).pt(28.0).pb(56.0).child(
                        col().w_full().max_w(600.0).child(booking_detail::<S>(
                            s,
                            selected,
                            &cal.booking_link,
                            p,
                            scale,
                        )),
                    ),
                ),
            );
        row()
            .key("bookings-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(list_pane)
            .child(detail_pane)
    };
    col()
        .key("bookings-screen")
        .w_full()
        .h_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.page_ground())
        .child(header)
        .child(primitives::separator(p))
        .child(body)
}

fn bookings_header<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let mut segmented = row()
        .key("booking-views")
        .h(32.0)
        .padding(2.0)
        .gap(0.0)
        .radius(metrics::radius::MD)
        .fill(p.surface_selected())
        .role(a11y::GROUP)
        .label("Show")
        .center_y();
    for view in BookingView::ALL {
        let active = cal.booking_view == view;
        let mut option = row()
            .key(format!("booking-view-{:?}", view).to_lowercase())
            .h(28.0)
            .px(metrics::space::S3)
            .justify_center()
            .center_y()
            .radius(metrics::radius::SM)
            .fill(if active {
                p.control_thumb()
            } else {
                Color::TRANSPARENT
            })
            .role(a11y::BUTTON)
            .label(view.label())
            .checked(active)
            .focusable(true)
            .focus_ring(2.0, 2.0, p.focus_color())
            .on_press(move |s: &mut S| s.calendar_mut().set_booking_view(view))
            .child(
                text(view.label())
                    .font(typography::style("text-label", scale))
                    .color(if active { p.fg() } else { p.fg_muted() }),
            );
        if active {
            option = option.border(1.0, p.control_off());
        } else {
            option = option
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed());
        }
        segmented = segmented.child(option);
    }
    let search = rune::text_input(&cal.booking_query, typography::style("text-control", scale))
        .key("booking-search")
        .label("Search bookings")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("Search name or email", p.fg_subtle())
        .on_edit(|s: &mut S| &mut s.calendar_mut().booking_query)
        .on_input_change(|s: &mut S, _tx: &mut Tx| {
            s.calendar_mut().ensure_booking_selection();
        });
    let search_field = row()
        .w(200.0)
        .min_w(120.0)
        .child(primitives::field_shell(p, search, false).grow(1.0).min_w(0.0));
    let type_filter = row()
        .key("booking-type-filter")
        .h(32.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S1)
        .center_y()
        .radius(metrics::radius::MD)
        .role(a11y::BUTTON)
        .label("All event types")
        .description("Filter by event type")
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(|_s: &mut S| {})
        .child(
            text("All event types")
                .font(typography::style("text-label", scale))
                .color(p.fg()),
        )
        .child(icons::icon("chevron-down", 14.0, p.fg_muted()));
    let export = primitives::icon_button(
        p,
        "download",
        "Export as CSV",
        false,
        ButtonSize::Sm,
        |_s: &mut S| {},
    )
    .key("booking-export");
    row()
        .key("booking-header")
        .w_full()
        .h(56.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.page_ground())
        .role(a11y::TOOLBAR)
        .label("Bookings")
        .child(
            primitives::icon_button(
                p,
                "chevron-left",
                "Back to the week",
                false,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().set_mode(CalendarMode::Week),
            )
            .key("booking-list-back"),
        )
        .child(
            text("Bookings")
                .font(typography::style("text-title", scale))
                .color(p.fg())
                .role(a11y::HEADING),
        )
        .child(segmented)
        .child(spacer())
        .child(search_field)
        .child(type_filter)
        .child(export)
}

fn booking_empty_copy(cal: &CalendarState) -> (String, String) {
    let query = cal.booking_query.text.trim();
    if !query.is_empty() {
        return (
            "No matching booking".to_string(),
            format!("Nothing matches \"{query}\". Try a shorter search."),
        );
    }
    let title = match cal.booking_view {
        BookingView::Upcoming => "No upcoming bookings",
        BookingView::Pending => "Nothing waits for your OK",
        BookingView::Past => "No past bookings",
        BookingView::Canceled => "No canceled bookings",
    };
    (
        title.to_string(),
        "Share your link, and new bookings show here.".to_string(),
    )
}

fn booking_row<S: CalendarHost + 'static>(
    booking: &Booking,
    selected: bool,
    p: &Palette,
    scale: f32,
) -> El {
    let id = booking.id.clone();
    let tone = p.account(booking.tone);
    let meta = if booking.location.is_empty() {
        booking.event_type.clone()
    } else {
        format!("{} · {}", booking.event_type, booking.location)
    };
    let mut item = row()
        .key(format!("booking-row-{}", booking.id))
        .w_full()
        .h(56.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S3)
        .center_y()
        .radius(metrics::radius::MD)
        .fill(if selected {
            p.surface_selected()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .role(a11y::LIST_ITEM)
        .label(format!(
            "{}, {}, {}",
            booking.name,
            booking.event_type,
            booking.status.label()
        ))
        .description(format!(
            "{}, {}",
            long_day_date(booking.start_day),
            format_minute(booking.start_minute)
        ))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .on_press(move |s: &mut S| s.calendar_mut().select_booking(&id));
    item = item.child(
        row()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                col()
                    .w(58.0)
                    .gap(0.0)
                    .child(
                        text(clock_short(booking.start_minute))
                            .font(typography::style_weight("text-label", 500.0, scale))
                            .color(p.fg()),
                    )
                    .child(
                        text(format!("{} min", booking.duration_minutes()))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            )
            .child(el().w(3.0).h(36.0).radius(1.5).fill(tone)),
    );
    item = item.child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(1.0)
            .child(
                text(booking.name.clone())
                    .font(typography::style_weight("text-label", 500.0, scale))
                    .color(p.fg())
                    .truncate(),
            )
            .child(
                text(meta)
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .truncate(),
            ),
    );
    if booking.status == BookingStatus::Pending {
        item = item.child(primitives::badge(
            p,
            booking.status.label(),
            booking.status.tone(),
            scale,
        ));
    }
    item
}

fn booking_detail<S: CalendarHost + 'static>(
    s: &S,
    booking: Option<&Booking>,
    link: &str,
    p: &Palette,
    scale: f32,
) -> El {
    let cal = s.calendar();
    let Some(booking) = booking else {
        return col().w_full().child(
            text("Select a booking to see the details.")
                .font(typography::style("text-body", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    };
    let mut header = row()
        .w_full()
        .gap(14.0)
        .center_y()
        .child(booking_avatar(p, &booking.name, 44.0, scale))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(booking.name.clone())
                        .font(typography::style("text-title", scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    text(booking.email.clone())
                        .font(typography::style("text-row", scale))
                        .color(p.fg_muted())
                        .truncate(),
                ),
        );
    if booking.status != BookingStatus::Confirmed {
        header = header.child(primitives::badge(
            p,
            booking.status.label(),
            booking.status.tone(),
            scale,
        ));
    }
    let mut panel = col()
        .key(format!("booking-detail-{}", booking.id))
        .w_full()
        .gap(0.0)
        .child(header);
    if booking.status == BookingStatus::Pending {
        panel = panel.child(
            col().w_full().pt(12.0).child(
                text(format!(
                    "{} asks for your OK before a booking is final. {} gets an email when you accept or decline.",
                    booking.event_type,
                    first_name(&booking.name)
                ))
                .font(typography::style("text-row", scale))
                .color(p.fg_muted())
                .wrap(),
            ),
        );
    }
    let when_value = format!(
        "{} · {}",
        long_day_date(booking.start_day),
        compact_time_range_minutes(booking.start_minute, booking.end_minute)
    );
    let mut facts = col()
        .w_full()
        .pt(24.0)
        .gap(10.0)
        .child(detail_fact(p, scale, "When", when_value));
    if !booking.their_time.is_empty() {
        facts = facts.child(detail_fact(
            p,
            scale,
            "Their time",
            booking.their_time.clone(),
        ));
    }
    facts = facts.child(detail_fact(
        p,
        scale,
        "Event type",
        format!("{} · {} min", booking.event_type, booking.duration_minutes()),
    ));
    if !booking.location.is_empty() {
        facts = facts.child(detail_fact(
            p,
            scale,
            "Place",
            booking.location.clone(),
        ));
    }
    panel = panel.child(facts);
    if !booking.question.is_empty() || !booking.answer.is_empty() {
        let mut answers = col()
            .w_full()
            .pt(28.0)
            .gap(6.0)
            .child(
                text("Answers")
                    .font(typography::style("text-label-sm", scale))
                    .color(p.fg_subtle()),
            );
        if !booking.question.is_empty() {
            answers = answers.child(
                text(booking.question.clone())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .wrap(),
            );
        }
        if !booking.answer.is_empty() {
            answers = answers.child(
                text(booking.answer.clone())
                    .font(typography::style("text-row", scale))
                    .color(p.fg())
                    .wrap(),
            );
        }
        panel = panel.child(answers);
    }
    let ahead = !matches!(
        booking.status,
        BookingStatus::Canceled | BookingStatus::Declined
    ) && (booking.start_day > cal.today
        || (booking.start_day == cal.today && booking.end_minute > cal.now_minute()));
    if ahead {
        let mut actions = row()
            .w_full()
            .pt(24.0)
            .gap(metrics::space::S2)
            .center_y();
        match booking.status {
            BookingStatus::Pending => {
                actions = actions
                    .child(
                        primitives::button(
                            p,
                            "Accept",
                            ButtonVariant::Primary,
                            ButtonSize::Sm,
                            |s: &mut S| {
                                s.calendar_mut().booking_action(BookingAction::Accept);
                            },
                        )
                        .key("booking-accept"),
                    )
                    .child(
                        primitives::button(
                            p,
                            "Decline",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |s: &mut S| {
                                s.calendar_mut().booking_action(BookingAction::Decline);
                            },
                        )
                        .key("booking-decline"),
                    );
            }
            BookingStatus::Confirmed => {
                actions = actions
                    .child(
                        primitives::button(
                            p,
                            "Reschedule",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |_s: &mut S| {},
                        )
                        .key("booking-reschedule"),
                    )
                    .child(
                        primitives::button(
                            p,
                            "Ask to reschedule",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |_s: &mut S| {},
                        )
                        .key("booking-ask-reschedule"),
                    )
                    .child(
                        primitives::button(
                            p,
                            "Cancel booking",
                            ButtonVariant::Danger,
                            ButtonSize::Sm,
                            |s: &mut S| {
                                s.calendar_mut().booking_action(BookingAction::Cancel);
                            },
                        )
                        .key("booking-cancel"),
                    );
            }
            BookingStatus::Declined | BookingStatus::Canceled => {}
        }
        panel = panel.child(actions);
    } else if matches!(
        booking.status,
        BookingStatus::Declined | BookingStatus::Canceled
    ) {
        let message = if booking.status == BookingStatus::Declined {
            "Declined.".to_string()
        } else if booking.canceled_by_host {
            "Canceled by you.".to_string()
        } else {
            format!("Canceled by {}.", first_name(&booking.name))
        };
        panel = panel.child(
            col().w_full().pt(24.0).child(
                text(message)
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            ),
        );
    }
    let note_empty = booking.note.is_empty();
    let note_box = row()
        .w_full()
        .h(52.0)
        .px(metrics::space::S3)
        .pt(metrics::space::S2)
        .radius(metrics::radius::MD)
        .border(1.0, p.line())
        .child(
            text(if note_empty {
                "Only you see it."
            } else {
                booking.note.as_str()
            })
            .font(typography::style("text-control", scale))
            .color(if note_empty { p.fg_muted() } else { p.fg() })
            .truncate(),
        );
    panel = panel.child(
        col()
            .w_full()
            .pt(28.0)
            .gap(6.0)
            .child(
                text("Your note")
                    .font(typography::style("text-label-sm", scale))
                    .color(p.fg_subtle()),
            )
            .child(note_box),
    );
    let booked = if booking.booked_label.is_empty() {
        format!("Booked on {}", medium_date(booking.start_day))
    } else {
        booking.booked_label.clone()
    };
    panel = panel.child(
        col()
            .w_full()
            .pt(28.0)
            .gap(8.0)
            .child(
                text("History")
                    .font(typography::style("text-label-sm", scale))
                    .color(p.fg_subtle()),
            )
            .child(
                text(booked)
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            ),
    );
    let _ = link;
    panel
}

fn detail_fact(p: &Palette, scale: f32, name: &str, value: String) -> El {
    row()
        .w_full()
        .items_start()
        .gap(16.0)
        .child(
            el().w(120.0).shrink().child(
                text(name.to_string())
                    .font(typography::style("text-row", scale))
                    .color(p.fg_muted()),
            ),
        )
        .child(
            text(value)
                .font(typography::style("text-row", scale))
                .color(p.fg())
                .wrap()
                .grow(1.0),
        )
}

fn booking_avatar(p: &Palette, name: &str, size: f32, scale: f32) -> El {
    el()
        .size(size, size)
        .radius(size * 0.5)
        .center()
        .fill(p.surface_hover())
        .child(
            text(booking_ui::initials(name))
                .font(typography::style_weight("text-label", 600.0, scale))
                .color(p.fg()),
        )
}
