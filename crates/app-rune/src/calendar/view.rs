use mailbox_app_core::calendar_hijri::hijri_day;
use mailbox_app_core::calendar_month::{civil_date, weekday, DayNumber};
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, states, typography, Palette};
use rune::{col, el, row, spacer, text, Color, Current, Drag, El, KeyEvent, Phase, Tx};
use super::bookings::bookings_screen;
use super::side::{calendar_sidebar, detail_overlay};
use super::types::*;
use super::util::*;

const WEEK_GUTTER: f32 = 64.0;

/// Renders the full Calendar + Booking screen.
pub fn view<S: CalendarHost + 'static>(s: &S, ctx: CalendarContext) -> El {
    let p = &ctx.palette;
    let scale = ctx.text_scale;
    let cal = s.calendar();
    let body = if cal.status != DataStatus::Ready {
        status_body::<S>(s, p, scale)
    } else {
        match cal.mode {
            CalendarMode::Month => month_screen::<S>(s, p, scale),
            CalendarMode::Week => week_screen::<S>(s, p, scale),
            CalendarMode::Day => day_screen::<S>(s, p, scale),
            CalendarMode::Bookings => bookings_screen::<S>(s, p, scale),
        }
    };
    let mut main_body = col()
        .key("calendar-main-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .on_layout(|s: &mut S, rect: [f32; 4]| s.calendar_mut().set_calendar_body_rect(rect))
        .child(body);
    if cal.status == DataStatus::Ready && cal.mode != CalendarMode::Bookings {
        if let Some(overlay) = detail_overlay::<S>(s, p, scale) {
            main_body = main_body.child(overlay);
        }
    }
    let mut main = col()
        .key("calendar-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground());
    if cal.mode != CalendarMode::Bookings {
        main = main
            .child(toolbar::<S>(s, p, scale))
            .child(primitives::separator(p));
    }
    let mut root = row()
        .key("calendar-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground())
        .focusable(true)
        .on_key(|s: &mut S, event: &KeyEvent, tx: &mut Tx| {
            let handled = s.calendar_mut().handle_key(event);
            if handled {
                request_pending_scroll(s, tx);
            }
            handled
        });
    root = root.child(calendar_sidebar::<S>(s, p, scale));
    root.child(main.child(main_body))
}

/// Consumes a Today scroll request and asks the week/day scroll viewport to put the now line a
/// third from the top.
fn request_pending_scroll<S: CalendarHost + 'static>(s: &mut S, tx: &mut Tx) {
    crate::calendar::apply_pending_scroll(s.calendar_mut(), tx);
}

fn toolbar<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let step_label = match cal.mode {
        CalendarMode::Month => "month",
        CalendarMode::Week => "week",
        CalendarMode::Day => "day",
        CalendarMode::Bookings => "week",
    };
    let mut bar = row()
        .key("calendar-toolbar")
        .w_full()
        .h(56.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.page_ground())
        .role(a11y::TOOLBAR)
        .label("Calendar");
    bar = bar
        .child(
            primitives::button(
                p,
                "Today",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().go_today(),
            )
            .key("calendar-today")
            .description("Go to today")
            .chain_on_press(|s: &mut S, tx: &mut Tx| request_pending_scroll(s, tx)),
        )
        .child(
            primitives::icon_button(
                p,
                "chevron-left",
                "Previous",
                false,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().step(-1),
            )
            .key("calendar-prev")
            .description(format!("Previous {step_label}")),
        )
        .child(
            primitives::icon_button(
                p,
                "chevron-right",
                "Next",
                false,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().step(1),
            )
            .key("calendar-next")
            .description(format!("Next {step_label}")),
        )
        .child(
            text(cal.header_title())
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .role(a11y::HEADING),
        );
    if cal.mode == CalendarMode::Week {
        bar = bar.child(
            text(cal.week_label())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    bar = bar.child(spacer());
    bar = bar.child(view_switch::<S>(p, scale, cal.mode));
    bar = bar.child(search_field::<S>(s, p, scale));
    bar
}

fn view_switch<S: CalendarHost + 'static>(p: &Palette, scale: f32, mode: CalendarMode) -> El {
    row()
        .key("calendar-view-switch")
        .h(32.0)
        .padding(2.0)
        .gap(0.0)
        .radius(metrics::radius::MD)
        .fill(p.surface_selected())
        .role(a11y::GROUP)
        .label("Calendar view")
        .child(segment_option::<S>(
            p,
            scale,
            "Day",
            "calendar-mode-day",
            mode == CalendarMode::Day,
            |s: &mut S| s.calendar_mut().set_mode(CalendarMode::Day),
        ))
        .child(segment_option::<S>(
            p,
            scale,
            "Week",
            "calendar-mode-week",
            mode == CalendarMode::Week,
            |s: &mut S| s.calendar_mut().set_mode(CalendarMode::Week),
        ))
        .child(segment_option::<S>(
            p,
            scale,
            "Month",
            "calendar-mode-month",
            mode == CalendarMode::Month,
            |s: &mut S| s.calendar_mut().set_mode(CalendarMode::Month),
        ))
}

fn segment_option<S: CalendarHost + 'static>(
    p: &Palette,
    scale: f32,
    label: &'static str,
    key: &'static str,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let mut option = row()
        .key(key)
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
        .label(label)
        .description(format!("Show the {label} view"))
        .checked(active)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .on_press(move |s: &mut S| on_press(s))
        .child(
            text(label)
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
    option
}

fn search_field<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let edit = if cal.mode == CalendarMode::Bookings {
        &cal.booking_query
    } else {
        &cal.search_query
    };
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key("calendar-search")
        .label("Search this view")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("Search this view", p.fg_subtle())
        .on_edit(|s: &mut S| {
            let cal = s.calendar_mut();
            if cal.mode == CalendarMode::Bookings {
                &mut cal.booking_query
            } else {
                &mut cal.search_query
            }
        })
        .on_input_change(|s: &mut S, _tx: &mut Tx| {
            if s.calendar().mode == CalendarMode::Bookings {
                s.calendar_mut().ensure_booking_selection();
            }
        });
    let inner = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(metrics::space::S2)
        .center_y()
        .child(icons::icon("search", 14.0, p.fg_subtle()))
        .child(input);
    row()
        .w(176.0)
        .child(primitives::field_shell(p, inner, false).grow(1.0).min_w(0.0))
}

fn status_body<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let card = primitives::card(p)
        .key("calendar-status")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(metrics::space::S3);
    match cal.status {
        DataStatus::Loading => card.child(states::loading_state(
            p,
            if cal.mode == CalendarMode::Bookings {
                "Loading bookings"
            } else {
                "Loading calendar"
            },
            scale,
        )),
        DataStatus::Empty => {
            let (title, description) = if cal.mode == CalendarMode::Bookings {
                ("No bookings yet", "Share your booking link to take your first booking.")
            } else {
                ("Nothing on the calendar", "New events show here after you create them.")
            };
            let action = if cal.mode == CalendarMode::Bookings {
                None
            } else {
                Some(primitives::button(
                    p,
                    "New event",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |s: &mut S| {
                        s.calendar_mut().set_status(DataStatus::Ready);
                        let day = s.calendar().selected_day;
                        s.calendar_mut().open_quick_create(day);
                    },
                ))
            };
            card.child(states::empty_state(
                p,
                "calendar",
                title,
                description,
                action,
                scale,
            ))
        }
        DataStatus::Error => {
            let retry = primitives::button(
                p,
                "Try again",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().retry(),
            );
            card.child(states::error_state(
                p,
                "Mailbox could not load the calendar",
                "Check the connection, then try again.",
                retry,
                scale,
            ))
        }
        DataStatus::Ready => card,
    }
}

fn month_screen<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let cal = s.calendar();
    let days = cal.month_days();
    let focus = civil_date(cal.view_day);
    let mut header = row()
        .key("month-header")
        .w_full()
        .h(MONTH_HEADER_HEIGHT)
        .items_center()
        .fill(p.page_ground());
    for offset in 0..7 {
        let index = ((cal.first_day + offset as i32).rem_euclid(7)) as usize;
        header = header.child(
            row()
                .key(format!("month-weekday-{index}"))
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .pl(8.0)
                .center_y()
                .child(
                    text(WEEKDAY_SHORT[index])
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                ),
        );
    }
    let mut grid = col()
        .key("month-grid")
        .role("grid")
        .label(format!("{}, month", cal.header_title()))
        .w_full()
        .grow(1.0)
        .min_h(MONTH_MIN_GRID_HEIGHT)
        .gap(MONTH_LINE_WIDTH)
        .pt(MONTH_LINE_WIDTH)
        .fill(p.line());
    for row_index in 0..MONTH_ROWS {
        let row_start = days[row_index * 7];
        let lanes = cal.week_lanes(row_start);
        let mut week = row()
            .key(format!("month-week-{row_index}"))
            .role("row")
            .w_full()
            .grow(1.0)
            .min_h(MONTH_ROW_HEIGHT)
            .gap(MONTH_LINE_WIDTH)
            .fill(p.line());
        for column in 0..7 {
            let day = days[row_index * 7 + column];
            let date = civil_date(day);
            let in_month = date.year == focus.year && date.month == focus.month;
            week = week.child(day_cell::<S>(cal, p, scale, day, in_month, &lanes[column]));
        }
        grid = grid.child(week);
    }
    let mut screen = col()
        .key("month-screen")
        .w_full()
        .h_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.page_ground())
        .child(header)
        .child(lists::vertical_scroll().key("month-scroll").child(grid));
    if let Some(day) = cal.overflow_day {
        screen = screen.child(month_overflow_overlay::<S>(s, p, scale, day));
    }
    screen
}

fn month_overflow_overlay<S: CalendarHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    day: DayNumber,
) -> El {
    let cal = s.calendar();
    let month = cal.month_days();
    let position = month.iter().position(|&value| value == day).unwrap_or(0);
    let column = position % 7;
    let row_index = position / 7;
    let left = (column as f32 / 7.0).min(0.70);
    let top = ((row_index as f32 + 0.20) / MONTH_ROWS as f32).min(0.68);
    let visible: Vec<&Event> = cal
        .events_for_day(day)
        .into_iter()
        .filter(|event| cal.matches_visible(*event))
        .collect();
    let row_count = visible.len();
    let mut rows = col().w_full().gap(metrics::space::S1);
    for event in visible {
        let id = event.id.clone();
        let selected = cal.selected_event.as_deref() == Some(event.id.as_str());
        rows = rows.child(
            row()
                .key(format!("month-overflow-event-{}", event.id))
                .w_full()
                .h(32.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::SM)
                .fill(if selected {
                    p.surface_selected()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .role(a11y::BUTTON)
                .label(format!("{}, {}", event.title, event_when_label(event)))
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .on_press(move |s: &mut S| {
                    s.calendar_mut().select_overflow_event(&id);
                })
                .child(primitives::account_dot(p, event.color_tone, 7.0))
                .child(
                    text(compact_time_range(event))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                )
                .child(
                    text(event.title.clone())
                        .font(typography::style("text-label", scale))
                        .color(p.fg())
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    let header = row()
        .w_full()
        .items_center()
        .gap(metrics::space::S2)
        .child(
            text(long_day_date(day))
                .font(typography::style("text-label", scale))
                .color(p.fg())
                .grow(1.0),
        )
        .child(
            primitives::icon_button(
                p,
                "x",
                "Close day events",
                false,
                ButtonSize::Sm,
                |s: &mut S| s.calendar_mut().close_overflow(),
            )
            .key("month-overflow-close"),
        );
    let popover = primitives::apply_shadow(
        col()
            .key("month-overflow-popover")
            .pin(None, None, None, None)
            .left_frac(left)
            .top_frac(top)
            .w(300.0)
            .h((72.0 + row_count as f32 * 36.0).min(360.0))
            .padding(metrics::space::S3)
            .gap(metrics::space::S2)
            .fill(p.surface_raised())
            .radius(metrics::radius::LG)
            .border(1.0, p.line())
            .role(a11y::DIALOG)
            .label(format!("Events on {}", long_day_date(day)))
            .modal(true, |s: &mut S| s.calendar_mut().close_overflow())
            .child(header)
            .child(
                lists::vertical_scroll()
                    .key("month-overflow-list")
                    .child(rows),
            ),
        p.shadow_popover(),
    );
    el()
        .key("month-overflow-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el()
                .key("month-overflow-backdrop")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(Color::TRANSPARENT)
                .on_press(|s: &mut S| s.calendar_mut().close_overflow()),
        )
        .child(popover)
}

fn day_cell<S: CalendarHost + 'static>(
    cal: &CalendarState,
    p: &Palette,
    scale: f32,
    day: DayNumber,
    in_month: bool,
    event_indices: &[usize],
) -> El {
    let selected = cal.selected_day == day;
    let today = cal.today == day;
    let visible: Vec<usize> = event_indices
        .iter()
        .copied()
        .filter(|&index| {
            cal.events
                .get(index)
                .is_some_and(|event| cal.matches_visible(event))
        })
        .collect();
    let count = visible.len();
    let day_copy = day;
    let date = civil_date(day);
    let mut cell = col()
        .key(format!("day-{day}"))
        .role("gridcell")
        .label(format!(
            "{}{}{}, {} {}",
            if today { "Today, " } else { "" },
            if selected { "Selected, " } else { "" },
            long_day_date(day),
            count,
            if count == 1 { "event" } else { "events" }
        ))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .px(MONTH_CELL_PADDING)
        .pt(MONTH_CELL_PADDING)
        .gap(MONTH_CHIP_GAP)
        .fill(if in_month {
            p.page_ground()
        } else {
            p.surface()
        })
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(move |s: &mut S, tx: &mut Tx| {
            let anchor = tx.press_point().map(|point| (point.window_x, point.window_y));
            s.calendar_mut().open_quick_create_with_anchor(day_copy, anchor);
        });
    if today {
        cell = cell.current(Current::Date);
    }
    if selected {
        cell = cell.border(1.0, p.accent_solid());
    }
    let number_color = if today {
        p.fg_on_primary()
    } else if in_month {
        p.fg()
    } else {
        p.fg_subtle()
    };
    let number_fill = if today {
        p.accent_solid()
    } else {
        Color::TRANSPARENT
    };
    let top = row()
        .w_full()
        .items_center()
        .gap(metrics::space::S1)
        .child(
            el()
                .size(22.0, 22.0)
                .radius(metrics::radius::SM)
                .center()
                .fill(number_fill)
                .child(
                    text(date.day.to_string())
                        .font(typography::style_weight(
                            "text-label-sm",
                            if today { 600.0 } else { 400.0 },
                            scale,
                        ))
                        .color(number_color),
                ),
        )
        .child(
            text(hijri_day(day).to_string())
                .key(format!("monthHijri_{day}"))
                .font(typography::style("text-micro", scale))
                .color(p.fg_muted()),
        );
    cell = cell.child(top);
    let slots = month_chip_slots(MONTH_ROW_HEIGHT);
    let shown = if count > slots {
        slots.saturating_sub(1)
    } else {
        count
    };
    let mut body = col().w_full().gap(MONTH_CHIP_GAP);
    for &index in visible.iter().take(shown) {
        if let Some(event) = cal.events.get(index) {
            body = body.child(event_chip::<S>(
                event,
                p,
                scale,
                cal.selected_event.as_deref() == Some(event.id.as_str()),
            ));
        }
    }
    cell = cell.child(body);
    if count > shown {
        let overflow_day = day;
        cell = cell.child(
            row()
                .key(format!("monthMore_{day}"))
                .h(18.0)
                .px(metrics::space::S1)
                .center_y()
                .radius(metrics::radius::XS)
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .role(a11y::BUTTON)
                .label(format!("Show all {count} events on {}", long_day_date(day)))
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .on_press(move |s: &mut S| s.calendar_mut().open_overflow(overflow_day))
                .child(
                    text(format!("+{} more", count - shown))
                        .font(typography::style("text-micro", scale))
                        .color(p.fg_subtle()),
                ),
        );
    }
    cell
}

fn event_chip<S: CalendarHost + 'static>(
    event: &Event,
    p: &Palette,
    scale: f32,
    selected: bool,
) -> El {
    let id = event.id.clone();
    let tone = p.account(event.color_tone);
    let label = if event.all_day {
        event.title.clone()
    } else {
        format!("{}  {}", format_minute(event.start_minute), event.title)
    };
    row()
        .key(format!("chip-{}", event.id))
        .w_full()
        .h(MONTH_CHIP_HEIGHT)
        .pl(5.0)
        .pr(3.0)
        .center_y()
        .radius(metrics::radius::XS)
        .fill(if selected {
            p.accent_soft()
        } else {
            tone.alpha(0.20)
        })
        .role(a11y::BUTTON)
        .label(format!("{}, {}", event.title, event_when_label(event)))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .on_press(move |s: &mut S| {
            s.calendar_mut().select_event(&id);
        })
        .child(
            text(label)
                .font(typography::style("text-micro", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
}

fn event_is_past(event: &Event, today: DayNumber, now_minute: i32) -> bool {
    !event.all_day
        && (event.day < today || (event.day == today && event.end_minute <= now_minute))
}

#[allow(clippy::too_many_arguments)]
fn event_block<S: CalendarHost + 'static>(
    event: &Event,
    p: &Palette,
    scale: f32,
    top: f32,
    height: f32,
    selected: bool,
    past: bool,
    column: usize,
    columns: usize,
    dragging: bool,
    day_column: usize,
    days: &[DayNumber],
    preview: bool,
) -> El {
    let tone = p.account(event.color_tone);
    let title_color = if past { p.fg_muted() } else { p.fg() };
    let mut content = col()
        .w_full()
        .min_h(0.0)
        .gap(1.0)
        .child(
            text(event.title.clone())
                .font(typography::style_weight("text-caption", 600.0, scale))
                .color(title_color)
                .truncate(),
        );
    if height >= 36.0 {
        content = content.child(
            text(compact_time_range(event))
                .font(typography::style("text-micro", scale))
                .color(p.fg_muted())
                .truncate(),
        );
    }
    if height >= 72.0 && !event.location.is_empty() {
        content = content.child(
            text(event.location.clone())
                .font(typography::style("text-micro", scale))
                .color(p.fg_muted())
                .truncate(),
        );
    }
    let key = if preview {
        format!("week-event-preview-{}", event.id)
    } else {
        format!("week-event-{}", event.id)
    };
    let mut block = col()
        .key(key)
        .pin(None, Some(top), None, None)
        .h(height)
        .padding(metrics::space::S1)
        .pl(6.0)
        .gap(0.0)
        .radius(metrics::radius::SM)
        .border_sides([0.0, 0.0, 0.0, 3.0], tone)
        .fill(if selected || preview {
            p.accent_soft()
        } else {
            tone.alpha(if past { 0.10 } else { 0.30 })
        })
        .opacity(if dragging { 0.35 } else { 1.0 })
        .role(if preview {
            a11y::GROUP
        } else {
            a11y::BUTTON
        })
        .label(format!("{}, {}", event.title, event_when_label(event)))
        .focusable(!preview)
        .focus_ring(2.0, 2.0, p.focus_color());
    if preview {
        block = block.border(1.5, p.accent_solid());
    } else {
        let click_id = event.id.clone();
        let drag_id = event.id.clone();
        let drag_days = days.to_vec();
        let drag_columns = columns;
        let drag_day_column = day_column;
        block = block
            .on_press(move |s: &mut S| {
                s.calendar_mut().select_event(&click_id);
            })
            .on_drag(move |s: &mut S, d: &mut Drag, _tx: &mut Tx| {
                let width = if drag_columns <= 1 {
                    d.w
                } else {
                    d.w * drag_columns as f32
                };
                let edge = (d.h * 0.3).clamp(4.0, 10.0);
                let mode = if d.start_y >= d.h - edge {
                    DragMode::ResizeEnd
                } else {
                    DragMode::Move
                };
                match d.phase {
                    Phase::Down => {
                        s.calendar_mut().begin_event_drag(
                            &drag_id,
                            mode,
                            drag_day_column,
                            &drag_days,
                            width,
                        );
                    }
                    Phase::Move => {
                        let cal = s.calendar_mut();
                        if cal.drag.is_none() {
                            cal.begin_event_drag(
                                &drag_id,
                                mode,
                                drag_day_column,
                                &drag_days,
                                width,
                            );
                        }
                        cal.update_event_drag(d.dx, d.dy);
                    }
                    Phase::Up => {
                        if d.cancelled() {
                            s.calendar_mut().cancel_event_drag();
                        } else {
                            s.calendar_mut().finish_event_drag();
                        }
                    }
                }
            });
    }
    if columns <= 1 {
        block = block.pin(Some(2.0), Some(top), Some(2.0), None);
    } else {
        let total = columns as f32;
        let lane = column.min(columns - 1) as f32;
        let inset = 0.002;
        let left = lane / total + inset;
        let right = (total - 1.0 - lane) / total + inset;
        block = block.left_frac(left).right_frac(right);
    }
    block.child(content)
}

fn day_screen<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let day = s.calendar().view_day;
    range_screen::<S>(s, p, scale, &[day], "day")
}

fn week_screen<S: CalendarHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let days = s.calendar().week_days();
    range_screen::<S>(s, p, scale, &days, "week")
}

fn range_screen<S: CalendarHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    days: &[DayNumber],
    kind: &'static str,
) -> El {
    let cal = s.calendar();
    let count = days.len().max(1);
    let range_start = days.first().copied().unwrap_or(cal.view_day);
    let lane_source: Vec<Vec<usize>> = if count == 1 {
        vec![cal.day_lanes(range_start)]
    } else {
        cal.week_lanes(cal.week_start()).into_iter().collect()
    };
    let visible_lanes: Vec<Vec<usize>> = (0..count)
        .map(|column| {
            lane_source
                .get(column)
                .map(|lanes| {
                    lanes
                        .iter()
                        .copied()
                        .filter(|&index| {
                            cal.events
                                .get(index)
                                .is_some_and(|event| cal.matches_visible(event))
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let mut header = row()
        .w_full()
        .h(WEEK_HEADER_HEIGHT)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(el().w(WEEK_GUTTER));
    for column in 0..count {
        let day = days[column];
        let selected = cal.selected_day == day;
        let today = cal.today == day;
        let date = civil_date(day);
        let weekday_index = weekday(day) as usize;
        let number_color = if selected {
            p.fg_on_primary()
        } else if today {
            p.accent_solid()
        } else {
            p.fg()
        };
        let circle_fill = if selected {
            p.accent_solid()
        } else if today {
            p.accent_soft()
        } else {
            Color::TRANSPARENT
        };
        let head_key = if kind == "week" {
            format!("week-day-head-{day}")
        } else {
            format!("day-head-{day}")
        };
        header = header.child(
            row()
                .key(head_key)
                .grow(1.0)
                .min_w(0.0)
                .h(WEEK_HEADER_HEIGHT - 2.0)
                .justify_center()
                .center_y()
                .gap(metrics::space::S1)
                .radius(metrics::radius::SM)
                .hover_fill(p.surface_hover())
                .role(a11y::BUTTON)
                .label(format!("{} {}", WEEKDAY_LONG[weekday_index], date.day))
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .on_press(move |s: &mut S| s.calendar_mut().select_day(day))
                .child(
                    text(WEEKDAY_SHORT[weekday_index])
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                )
                .child(
                    el()
                        .size(24.0, 24.0)
                        .radius(12.0)
                        .center()
                        .fill(circle_fill)
                        .child(
                            text(date.day.to_string())
                                .font(typography::style_weight(
                                    "text-label",
                                    if selected || today { 600.0 } else { 400.0 },
                                    scale,
                                ))
                                .color(number_color),
                        ),
                ),
        );
    }
    let mut all_day: Vec<(usize, i32, i32)> = Vec::new();
    for (index, event) in cal.events.iter().enumerate() {
        if !event.all_day || !cal.matches_visible(event) {
            continue;
        }
        let start = (event.day - range_start).max(0);
        let end = (event.day - range_start + event.span.max(1)).min(count as i32);
        if start < end && start < count as i32 {
            all_day.push((index, start, end));
        }
    }
    all_day.sort_by(|a, b| {
        a.1.cmp(&b.1)
            .then_with(|| (b.2 - b.1).cmp(&(a.2 - a.1)))
            .then_with(|| cal.events[a.0].title.cmp(&cal.events[b.0].title))
    });
    let mut lane_spans: Vec<Vec<(i32, i32)>> = Vec::new();
    let mut placed: Vec<(usize, i32, i32, usize)> = Vec::new();
    for (index, start, end) in all_day {
        let lane = lane_spans
            .iter()
            .position(|spans| {
                spans
                    .iter()
                    .all(|&(taken_start, taken_end)| end <= taken_start || start >= taken_end)
            })
            .unwrap_or_else(|| {
                lane_spans.push(Vec::new());
                lane_spans.len() - 1
            });
        lane_spans[lane].push((start, end));
        placed.push((index, start, end, lane));
    }
    let lane_count = lane_spans.len().max(1);
    let lane_height = (lane_count as f32) * 24.0 + 2.0;
    const ALL_DAY_INSET: f32 = 0.0025;
    let mut day_area = col()
        .grow(1.0)
        .min_w(0.0)
        .h(lane_height);
    let mut day_backgrounds = row().w_full().h(lane_height);
    for column in 0..count {
        day_backgrounds = day_backgrounds.child(
            el()
                .key(format!("all-day-{column}"))
                .grow(1.0)
                .min_w(0.0)
                .h(lane_height)
                .border_sides([0.0, 1.0, 0.0, 0.0], p.line()),
        );
    }
    day_area = day_area.child(day_backgrounds);
    for (index, start, end, lane) in placed {
        let Some(event) = cal.events.get(index) else {
            continue;
        };
        let id = event.id.clone();
        let tone = p.account(event.color_tone);
        let selected = cal.selected_event.as_deref() == Some(event.id.as_str());
        let left = start as f32 / count as f32 + ALL_DAY_INSET;
        let right = (count as i32 - end) as f32 / count as f32 + ALL_DAY_INSET;
        let top = 2.0 + lane as f32 * 24.0;
        day_area = day_area.child(
            row()
                .key(format!("allday-{}", event.id))
                .pin(None, Some(top), None, None)
                .left_frac(left)
                .right_frac(right)
                .h(22.0)
                .px(metrics::space::S2)
                .gap(metrics::space::S1)
                .center_y()
                .radius(metrics::radius::XS)
                .border_sides([0.0, 0.0, 0.0, 3.0], tone)
                .fill(if selected {
                    p.accent_soft()
                } else {
                    tone.alpha(0.30)
                })
                .role(a11y::BUTTON)
                .label(format!("All day, {}", event.title))
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .on_press(move |s: &mut S| {
                    s.calendar_mut().select_event(&id);
                })
                .child(
                    text(event.title.clone())
                        .font(typography::style_weight("text-caption", 500.0, scale))
                        .color(p.fg())
                        .truncate(),
                ),
        );
    }
    let strip = row()
        .w_full()
        .h(lane_height)
        .items_start()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(
            row()
                .w(WEEK_GUTTER)
                .h(lane_height)
                .justify_end()
                .pr(metrics::space::S2)
                .pt(4.0)
                .child(
                    text("All day")
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                ),
        )
        .child(day_area);
    let total_height = ((WEEK_END_HOUR - WEEK_START_HOUR) as f32) * WEEK_HOUR_HEIGHT;
    let mut hour_row = row().key(format!("{kind}-hours")).w_full().gap(0.0);
    let mut gutter = col()
        .w(WEEK_GUTTER)
        .h(total_height)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line());
    for hour in WEEK_START_HOUR..WEEK_END_HOUR {
        gutter = gutter.child(
            row()
                .w_full()
                .h(WEEK_HOUR_HEIGHT)
                .justify_end()
                .pr(metrics::space::S2)
                .pt(2.0)
                .child(
                    text(hour_label(hour))
                        .font(typography::style("text-micro", scale))
                        .color(p.fg_subtle()),
                ),
        );
    }
    hour_row = hour_row.child(gutter);
    for column in 0..count {
        let day = days[column];
        let selected = cal.selected_day == day;
        let today = cal.today == day;
        let mut column_el = col()
            .key(format!("{kind}-col-{day}"))
            .grow(1.0)
            .min_w(0.0)
            .h(total_height)
            .fill(if today {
                p.surface()
            } else if selected {
                p.surface().alpha(0.5)
            } else {
                Color::TRANSPARENT
            });
        for hour in WEEK_START_HOUR..WEEK_END_HOUR {
            column_el = column_el.child(
                el()
                    .key(format!("{kind}-slot-{day}-{hour}"))
                    .w_full()
                    .h(WEEK_HOUR_HEIGHT)
                    .border_sides([0.0, 1.0, 1.0, 0.0], p.line())
                    .hover_fill(p.surface_hover())
                    .role(a11y::BUTTON)
                    .label(format!(
                        "New event, {} at {}",
                        long_day_date(day),
                        hour_label(hour)
                    ))
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.focus_color())
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let anchor = tx.press_point().map(|point| (point.window_x, point.window_y));
                        s.calendar_mut()
                            .open_quick_create_at_with_anchor(day, hour * 60, anchor);
                    }),
            );
        }
        let mut timed: Vec<(usize, i32, i32)> = Vec::new();
        for &index in &visible_lanes[column] {
            let Some(event) = cal.events.get(index) else {
                continue;
            };
            if event.all_day || event.start_minute >= WEEK_END_HOUR * 60 {
                continue;
            }
            let start = event.start_minute.max(WEEK_START_HOUR * 60);
            let end = event
                .end_minute
                .min(WEEK_END_HOUR * 60)
                .max(start + 1)
                .min(WEEK_END_HOUR * 60);
            if end <= start {
                continue;
            }
            timed.push((index, start, end));
        }
        let intervals: Vec<(i32, i32)> = timed
            .iter()
            .map(|&(_, start, end)| (start, end))
            .collect();
        let placements = pack_timed_columns(&intervals);
        for ((index, start, end), (lane_column, lane_columns)) in
            timed.iter().copied().zip(placements)
        {
            let Some(event) = cal.events.get(index) else {
                continue;
            };
            let top = ((start - WEEK_START_HOUR * 60) as f32 / 60.0) * WEEK_HOUR_HEIGHT;
            let height = (((end - start) as f32 / 60.0) * WEEK_HOUR_HEIGHT).max(24.0);
            let past = event_is_past(event, cal.today, cal.now_minute());
            let dragging = cal
                .drag
                .as_ref()
                .is_some_and(|drag| drag.event_id == event.id && drag.changed());
            column_el = column_el.child(event_block::<S>(
                event,
                p,
                scale,
                top,
                height,
                cal.selected_event.as_deref() == Some(event.id.as_str()),
                past,
                lane_column,
                lane_columns,
                dragging,
                column,
                days,
                false,
            ));
        }
        if let Some(drag) = cal.drag.as_ref().filter(|drag| drag.changed() && drag.day == day) {
            if let Some(event) = cal.events.iter().find(|event| event.id == drag.event_id) {
                if !event.all_day && cal.matches_visible(event) {
                    let start = drag.start_minute.max(WEEK_START_HOUR * 60);
                    let end = drag
                        .end_minute
                        .min(WEEK_END_HOUR * 60)
                        .max(start + 1)
                        .min(WEEK_END_HOUR * 60);
                    if end > start {
                        let top = ((start - WEEK_START_HOUR * 60) as f32 / 60.0)
                            * WEEK_HOUR_HEIGHT;
                        let height =
                            (((end - start) as f32 / 60.0) * WEEK_HOUR_HEIGHT).max(24.0);
                        let mut preview_event = event.clone();
                        preview_event.day = drag.day;
                        preview_event.start_minute = drag.start_minute;
                        preview_event.end_minute = drag.end_minute;
                        column_el = column_el.child(event_block::<S>(
                            &preview_event,
                            p,
                            scale,
                            top,
                            height,
                            true,
                            false,
                            0,
                            1,
                            false,
                            column,
                            days,
                            true,
                        ));
                    }
                }
            }
        }
        if today {
            let now = cal.now_minute();
            if now >= WEEK_START_HOUR * 60 && now <= WEEK_END_HOUR * 60 {
                let top = ((now - WEEK_START_HOUR * 60) as f32 / 60.0) * WEEK_HOUR_HEIGHT;
                column_el = column_el
                    .child(
                        el()
                            .key(format!("{kind}-now-dot"))
                            .pin(Some(-4.0), Some(top - 4.0), None, None)
                            .size(8.0, 8.0)
                            .radius(4.0)
                            .fill(p.accent_solid()),
                    )
                    .child(
                        el()
                            .key(format!("{kind}-now-line"))
                            .pin(Some(0.0), Some(top - 1.0), Some(0.0), None)
                            .h(2.0)
                            .fill(p.accent_solid()),
                    );
            }
        }
        hour_row = hour_row.child(column_el);
    }
    let screen_key = if kind == "day" {
        "day-screen"
    } else {
        "week-screen"
    };
    let content = col()
        .key(format!("{kind}-content"))
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .child(header)
        .child(strip)
        .child(
            lists::vertical_scroll()
                .key(format!("{kind}-scroll"))
                .on_layout_tx(|s: &mut S, rect: [f32; 4], tx: &mut Tx| {
                    s.calendar_mut().set_scroll_viewport_height(rect[3]);
                    tx.live_only();
                })
                .child(hour_row),
        );
    col()
        .key(screen_key)
        .w_full()
        .h_full()
        .grow(1.0)
        .min_h(0.0)
        .child(content)
}
