use mailbox_app_core::calendar_month::{day_number, start_of_week_day, weekday};
use mailbox_ui_rune::Palette;
use rune::{El, Key, KeyEvent, Mods, TextEdit};
use super::util::{
    drag_minute_delta, drag_preview, parse_guests, repeat_rule_json, validate_draft,
};
use super::{
    apply_action, local_today, month_chip_slots, now_line_scroll_top, view, BookingAction,
    BookingStatus, BookingView, CalendarContext, CalendarMode, CalendarState, DataStatus,
    DragMode, EventDraft, RepeatChoice, FIRST_DAY, MONTH_CELL_PADDING, MONTH_CHIP_GAP,
    MONTH_CHIP_HEIGHT, MONTH_HEADER_HEIGHT, MONTH_LINE_WIDTH, MONTH_MIN_GRID_HEIGHT, MONTH_ROWS,
    MONTH_ROW_HEIGHT, WEEK_END_HOUR, WEEK_HOUR_HEIGHT, WEEK_START_HOUR,
};

fn key(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods::NONE,
    }
}

fn test_ctx(dark: bool) -> CalendarContext {
    let theme = if dark { "dark" } else { "light" };
    CalendarContext::new(Palette::load(theme), 1.0)
}

/// Deterministic demo fixture: the shared demo starts on the real local date, then `set_today`
/// moves the fixture to 2026-11-12 so the existing date assertions stay stable.
fn demo() -> CalendarState {
    let mut state = CalendarState::demo();
    state.set_today(2026, 11, 12);
    state
}

fn collect_elements<'a>(element: &'a El, out: &mut Vec<&'a El>) {
    out.push(element);
    for child in &element.children {
        collect_elements(child, out);
    }
}

fn find_key<'a>(element: &'a El, key: &str) -> Option<&'a El> {
    if element.key_ref() == Some(key) {
        return Some(element);
    }
    element.children.iter().find_map(|child| find_key(child, key))
}

fn text_of(element: &El) -> String {
    element
        .text
        .as_ref()
        .map(|spec| spec.content.as_str().to_string())
        .unwrap_or_default()
}

#[test]
fn month_grid_starts_on_monday_and_has_42_days() {
    let state = demo();
    assert_eq!(state.mode, CalendarMode::Week);
    let month = state.month_days();
    assert_eq!(month[0], day_number(2026, 10, 26));
    assert_eq!(month[41], day_number(2026, 12, 6));
    assert_eq!(weekday(month[0]), 1);
    let week = state.week_days();
    assert_eq!(week[0], day_number(2026, 11, 9));
    assert_eq!(week[6], day_number(2026, 11, 15));
    assert_eq!(state.header_title(), "November 2026");
    assert_eq!(state.week_label(), "Week 46");
}

#[test]
fn navigation_steps_clamp_month_and_cross_year() {
    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    state.view_day = day_number(2026, 1, 31);
    state.selected_day = state.view_day;
    state.step(1);
    assert_eq!(state.view_day, day_number(2026, 2, 28));
    state.view_day = day_number(2026, 3, 31);
    state.step(-1);
    assert_eq!(state.view_day, day_number(2026, 2, 28));

    state.set_mode(CalendarMode::Week);
    state.view_day = day_number(2026, 12, 28);
    state.step(1);
    assert_eq!(state.view_day, day_number(2027, 1, 4));
    state.go_today();
    assert_eq!(state.view_day, day_number(2026, 11, 12));
    assert_eq!(state.selected_day, day_number(2026, 11, 12));
}

#[test]
fn keyboard_moves_selection_and_switches_modes() {
    let mut state = demo();
    assert!(state.handle_key(&key(Key::Right)));
    assert_eq!(state.selected_day, day_number(2026, 11, 13));
    assert!(state.handle_key(&key(Key::Left)));
    assert_eq!(state.selected_day, day_number(2026, 11, 12));
    assert!(state.handle_key(&key(Key::Down)));
    assert_eq!(state.selected_day, day_number(2026, 11, 19));
    assert!(state.handle_key(&key(Key::Up)));
    assert_eq!(state.selected_day, day_number(2026, 11, 12));

    let modded = KeyEvent {
        key: Key::Right,
        mods: Mods {
            ctrl: true,
            ..Mods::NONE
        },
    };
    assert!(!state.handle_key(&modded));
    assert_eq!(state.selected_day, day_number(2026, 11, 12));

    assert!(state.handle_key(&key(Key::Text("2".into()))));
    assert_eq!(state.mode, CalendarMode::Week);
    assert!(state.handle_key(&key(Key::Text("3".into()))));
    assert_eq!(state.mode, CalendarMode::Bookings);
    assert!(state.handle_key(&key(Key::Text("1".into()))));
    assert_eq!(state.mode, CalendarMode::Month);
    assert!(state.handle_key(&key(Key::Enter)));
    assert!(state.draft.is_some());
    assert!(state.handle_key(&key(Key::Escape)));
    assert!(state.draft.is_none());
}

#[test]
fn events_sort_and_spans_follow_calendar_month_rules() {
    let mut state = demo();
    let titles: Vec<String> = state
        .events_for_day(day_number(2026, 11, 12))
        .into_iter()
        .map(|event| event.title.clone())
        .collect();
    assert_eq!(
        titles,
        vec![
            "Ferrous Days",
            "Standup",
            "Q4 offsite planning",
            "Omar Ali · 30 min meeting",
            "Product sync",
            "Call with the landlord",
            "Deploy window",
        ]
    );

    let lanes = state.week_lanes(state.week_start());
    let day_titles = |column: usize| -> Vec<String> {
        lanes[column]
            .iter()
            .map(|&index| state.events[index].title.clone())
            .collect()
    };
    assert_eq!(
        day_titles(0),
        vec![
            "On call",
            "Weekly planning",
            "Design review: calendar",
            "Lunch with Lina",
            "Gym: legs",
        ]
    );
    assert!(day_titles(1).iter().any(|title| title == "On call"));
    assert_eq!(
        day_titles(2),
        vec![
            "Ferrous Days",
            "Standup",
            "1:1 with Omar",
            "Dentist",
            "Release 0.9 go/no-go",
        ]
    );
    assert_eq!(
        day_titles(5),
        vec!["Brunch with the family", "Fix the balcony door"]
    );
    assert!(!day_titles(5).iter().any(|title| title == "Ferrous Days"));
    let next_week = state.week_lanes(day_number(2026, 11, 16));
    assert!(next_week.iter().all(|column| column.is_empty()));

    let source = state.events.iter().find(|event| event.id == "design-review").unwrap().clone();
    assert!(state.select_event(&source.id));
    assert_eq!(state.selected_event.as_deref(), Some("design-review"));
    assert_eq!(state.selected_day, day_number(2026, 11, 9));
    assert!(!state.select_event("missing"));
    assert_eq!(state.selected_event.as_deref(), Some("design-review"));
}

#[test]
fn quick_create_and_editor_update_the_event() {
    let mut state = demo();
    let day = day_number(2026, 11, 12);
    state.open_quick_create(day);
    let draft = state.draft.as_ref().unwrap();
    assert_eq!(draft.start_minute, 600);
    assert_eq!(draft.end_minute, 660);
    assert_eq!(draft.title.text, "");
    assert!(!state.save_draft());
    assert_eq!(
        state.draft_error.as_deref(),
        Some("Add a title for the event.")
    );
    assert!(state.draft.is_some());

    state.draft_mut().title = TextEdit::new("Focus block");
    state.draft_mut().location = TextEdit::new("Room 3");
    state.adjust_draft_time(true, -15);
    assert_eq!(state.draft.as_ref().unwrap().start_minute, 585);
    assert!(state.save_draft());
    assert!(state.draft.is_none());
    let count = state.events.len();
    let saved_id = state.selected_event.clone().unwrap();
    let saved = state
        .events
        .iter()
        .find(|event| event.id == saved_id)
        .unwrap();
    assert_eq!(saved.title, "Focus block");
    assert_eq!(saved.start_minute, 585);
    assert_eq!(saved.day, day);

    assert!(state.open_editor(&saved_id));
    state.draft_mut().title = TextEdit::new("Focus block v2");
    assert!(state.save_draft());
    assert_eq!(state.events.len(), count);
    let updated = state
        .events
        .iter()
        .find(|event| event.id == saved_id)
        .unwrap();
    assert_eq!(updated.title, "Focus block v2");

    assert!(state.delete_event(&saved_id));
    assert_eq!(state.events.len(), count - 1);
    assert!(state.selected_event.is_none());
}

#[test]
fn bookings_group_filter_and_search() {
    let mut state = demo();
    let groups = state.group_bookings();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].title, "Tomorrow · Friday, November 13");
    assert_eq!(groups[0].ids, vec!["b1"]);
    assert_eq!(groups[1].title, "Monday, November 16");
    assert_eq!(groups[1].ids, vec!["b2"]);
    assert_eq!(groups[2].title, "Tuesday, November 17");
    assert_eq!(groups[2].ids, vec!["b5"]);

    state.set_booking_view(BookingView::Pending);
    let ids: Vec<&str> = state
        .visible_bookings()
        .into_iter()
        .map(|booking| booking.id.as_str())
        .collect();
    assert_eq!(ids, vec!["b5"]);
    state.set_booking_view(BookingView::Past);
    let ids: Vec<&str> = state
        .visible_bookings()
        .into_iter()
        .map(|booking| booking.id.as_str())
        .collect();
    assert_eq!(ids, vec!["b3"]);
    state.set_booking_view(BookingView::Canceled);
    let ids: Vec<&str> = state
        .visible_bookings()
        .into_iter()
        .map(|booking| booking.id.as_str())
        .collect();
    assert_eq!(ids, vec!["b4", "b6"]);

    state.set_booking_view(BookingView::Upcoming);
    state.set_booking_query("daniel");
    let ids: Vec<&str> = state
        .visible_bookings()
        .into_iter()
        .map(|booking| booking.id.as_str())
        .collect();
    assert_eq!(ids, vec!["b2"]);
    assert_eq!(state.selected_booking.as_deref(), Some("b2"));
    state.set_booking_query("zzz");
    assert!(state.visible_bookings().is_empty());
    assert!(state.selected_booking.is_none());
    assert_eq!(
        state.booking_link,
        "https://mailbox.example/book/studio-calls"
    );
}

#[test]
fn booking_decisions_update_status_and_selection() {
    let mut state = demo();
    state.set_mode(CalendarMode::Bookings);
    state.set_booking_view(BookingView::Pending);
    assert_eq!(state.selected_booking.as_deref(), Some("b5"));
    assert!(state.booking_action(BookingAction::Accept));
    let b5 = state
        .bookings
        .iter()
        .find(|booking| booking.id == "b5")
        .unwrap();
    assert_eq!(b5.status, BookingStatus::Confirmed);
    assert!(state.visible_bookings().is_empty());
    assert!(state.selected_booking.is_none());

    state.set_booking_view(BookingView::Upcoming);
    state.select_booking("b2");
    assert!(state.booking_action(BookingAction::Cancel));
    let b2 = state
        .bookings
        .iter()
        .find(|booking| booking.id == "b2")
        .unwrap();
    assert_eq!(b2.status, BookingStatus::Canceled);
    assert!(b2.canceled_by_host);
    assert_eq!(state.selected_booking.as_deref(), Some("b1"));

    state.set_booking_view(BookingView::Canceled);
    state.select_booking("b4");
    assert!(!state.booking_action(BookingAction::Cancel));

    state.set_booking_view(BookingView::Pending);
    state.handle_key(&key(Key::Down));
    assert_eq!(state.selected_booking, None);
    state.handle_key(&key(Key::Left));
    assert_eq!(state.booking_view, BookingView::Upcoming);
}

#[test]
fn status_states_and_view_build_in_both_themes() {
    let mut state = demo();
    for status in [DataStatus::Loading, DataStatus::Empty, DataStatus::Error] {
        state.set_status(status);
        let _ = view(&state, test_ctx(true));
    }
    state.set_status(DataStatus::Ready);
    let _ = view(&state, test_ctx(true));
    let _ = view(&state, test_ctx(false));
    state.set_mode(CalendarMode::Week);
    let _ = view(&state, test_ctx(true));
    state.set_mode(CalendarMode::Bookings);
    let _ = view(&state, test_ctx(false));
    state.set_mode(CalendarMode::Month);
    let _ = view(&state, test_ctx(false));
    state.set_mode(CalendarMode::Week);
    state.select_event("design-review");
    let _ = view(&state, test_ctx(true));
    state.open_quick_create(state.today);
    let _ = view(&state, test_ctx(true));
}


#[test]
fn toggling_a_calendar_hides_and_restores_its_events() {
    let mut state = demo();
    let gmail_event = state
        .events
        .iter()
        .find(|event| CalendarState::calendar_name_for_tone(event.color_tone) == "Gmail")
        .cloned()
        .expect("a Gmail-tone event in the demo");
    assert!(state.matches_visible(&gmail_event));
    state.toggle_calendar("Gmail");
    assert!(state.is_calendar_hidden("Gmail"));
    assert!(!state.matches_visible(&gmail_event));
    state.toggle_calendar("Gmail");
    assert!(!state.is_calendar_hidden("Gmail"));
    assert!(state.matches_visible(&gmail_event));
}

#[test]
fn quick_create_at_uses_the_clicked_hour_and_booking_link_reports_copied() {
    let mut state = demo();
    state.open_quick_create_at(state.today, 8 * 60);
    let draft = state.draft.as_ref().expect("draft opened");
    assert_eq!((draft.start_minute, draft.end_minute), (480, 540));
    assert_eq!(draft.day, state.today);
    assert!(!state.booking_link_copied);
    state.copy_booking_link();
    assert!(state.booking_link_copied);
}

#[test]
fn day_mode_shows_one_day_and_steps_by_day() {
    let mut state = demo();
    let start = state.view_day;
    assert!(state.handle_key(&key(Key::Text("d".into()))));
    assert_eq!(state.mode, CalendarMode::Day);
    assert_eq!(state.header_title(), "November 12, 2026");
    assert_eq!(state.view_day, start);

    assert!(state.handle_key(&key(Key::Right)));
    assert_eq!(state.view_day, start + 1);
    assert_eq!(state.selected_day, start + 1);
    assert!(state.handle_key(&key(Key::Left)));
    assert_eq!(state.view_day, start);

    state.step(1);
    assert_eq!(state.view_day, start + 1);
    state.step(-1);
    assert_eq!(state.view_day, start);

    let lanes = state.day_lanes(start);
    assert!(lanes.iter().any(|&index| state.events[index].id == "ferrous-days"));
    let _ = view(&state, test_ctx(true));
    let _ = view(&state, test_ctx(false));
}

#[test]
fn month_overflow_opens_selects_an_event_and_closes_on_escape() {
    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    let day = day_number(2026, 11, 12);
    state.open_overflow(day);
    assert_eq!(state.overflow_day, Some(day));
    let _ = view(&state, test_ctx(true));

    assert!(state.handle_key(&key(Key::Escape)));
    assert_eq!(state.overflow_day, None);

    state.open_overflow(day);
    assert!(state.select_overflow_event("standup-thu"));
    assert_eq!(state.overflow_day, None);
    assert_eq!(state.selected_event.as_deref(), Some("standup-thu"));
    assert_eq!(state.selected_day, day);
    let _ = view(&state, test_ctx(false));
}

#[test]
fn timed_layout_packs_overlapping_events_into_columns_and_uses_24_hours() {
    use super::types::{WEEK_END_HOUR, WEEK_START_HOUR};
    use super::util::pack_timed_columns;

    assert_eq!(WEEK_START_HOUR, 0);
    assert_eq!(WEEK_END_HOUR, 24);
    assert_eq!(WEEK_HOUR_HEIGHT, 52.0);
    assert_eq!(pack_timed_columns(&[]), Vec::new());
    assert_eq!(
        pack_timed_columns(&[(540, 600), (570, 660), (600, 660)]),
        vec![(0, 2), (1, 2), (0, 2)]
    );
    assert_eq!(
        pack_timed_columns(&[(540, 600), (600, 660), (660, 720)]),
        vec![(0, 1), (0, 1), (0, 1)]
    );
    assert_eq!(
        pack_timed_columns(&[(0, 1440), (60, 120)]),
        vec![(0, 2), (1, 2)]
    );
}

#[test]
fn sidebar_month_navigation_is_independent_from_the_view_day() {
    let mut state = demo();
    let today = state.today;
    assert_eq!(state.sidebar_month_day, today);
    let header = state.header_title();
    state.step_sidebar_month(1);
    assert_eq!(state.sidebar_month_day, day_number(2026, 12, 12));
    assert_eq!(state.view_day, today);
    assert_eq!(state.selected_day, today);
    assert_eq!(state.header_title(), header);
    let days = state.sidebar_month_days();
    assert!(days.contains(&day_number(2026, 12, 1)));
    assert!(!days.contains(&day_number(2026, 11, 12)));
    state.step_sidebar_month(-1);
    assert_eq!(state.sidebar_month_day, today);

    let other = day_number(2026, 12, 3);
    state.select_day(other);
    assert_eq!(state.sidebar_month_day, other);
    assert_eq!(state.view_day, other);
    let _ = view(&state, test_ctx(true));
}

#[test]
fn now_clock_override_can_be_set_and_cleared() {
    let mut state = demo();
    state.set_now_minute(9 * 60 + 15);
    assert_eq!(state.now_minute(), 555);
    state.set_now_minute(-5);
    assert_eq!(state.now_minute(), 0);
    state.set_now_minute(24 * 60 + 30);
    assert_eq!(state.now_minute(), 23 * 60 + 59);
    state.clear_now_minute();
    let minute = state.now_minute();
    assert!((0..1440).contains(&minute));
}

#[test]
fn event_details_expose_notes_calendar_and_meeting_link_actions() {
    let mut state = demo();
    let linked = state
        .events
        .iter()
        .find(|event| event.id == "omar-ali")
        .unwrap()
        .clone();
    assert_eq!(linked.meeting_url, "https://meet.example/omar-ali");
    assert_eq!(
        CalendarState::calendar_name_for_tone(linked.color_tone),
        "Gmail"
    );
    let with_notes = state
        .events
        .iter()
        .find(|event| event.id == "design-review")
        .unwrap()
        .clone();
    assert!(!with_notes.notes.is_empty());

    assert!(state.select_event("omar-ali"));
    let _ = view(&state, test_ctx(true));
    assert!(state.copy_meeting_link("omar-ali"));
    assert!(state.meeting_link_copied);
    let _ = view(&state, test_ctx(false));

    assert!(state.select_event("standup-thu"));
    assert!(!state.meeting_link_copied);
    assert!(state.create_meeting_link("standup-thu"));
    let created = state
        .events
        .iter()
        .find(|event| event.id == "standup-thu")
        .unwrap();
    assert_eq!(created.meeting_url, "https://meet.example/standup-thu");
    assert!(!state.create_meeting_link("standup-thu"));
}

#[test]
fn guest_list_parsing_trims_splits_and_validates_addresses() {
    let parsed = parse_guests(" lina@example.com, omar@example.com\nlena@example.com; , ").unwrap();
    assert_eq!(
        parsed,
        vec!["lina@example.com", "omar@example.com", "lena@example.com"]
    );
    assert_eq!(
        parse_guests("Lina@example.com, lina@example.com").unwrap(),
        vec!["Lina@example.com"]
    );
    assert!(parse_guests("").unwrap().is_empty());
    assert_eq!(
        parse_guests("lina@example.com, not-an-address"),
        Err("Enter a valid email address for each guest.")
    );
}

#[test]
fn repeat_choices_build_the_app_core_rule_drafts() {
    let thursday = day_number(2026, 11, 12);
    assert_eq!(RepeatChoice::None.label(), "None");
    assert_eq!(RepeatChoice::Weekdays.label(), "Weekdays");
    assert_eq!(RepeatChoice::Yearly.label(), "Yearly");
    assert_eq!(repeat_rule_json(RepeatChoice::None, thursday), Ok(None));

    let weekly: serde_json::Value =
        serde_json::from_str(&repeat_rule_json(RepeatChoice::Weekly, thursday).unwrap().unwrap())
            .unwrap();
    assert_eq!(weekly["frequency"], "WEEKLY");
    assert_eq!(weekly["interval"], 1);
    assert_eq!(weekly["weekdays"], serde_json::json!([4]));

    let weekdays: serde_json::Value = serde_json::from_str(
        &repeat_rule_json(RepeatChoice::Weekdays, thursday)
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(weekdays["frequency"], "WEEKLY");
    assert_eq!(weekdays["weekdays"], serde_json::json!([1, 2, 3, 4, 5]));

    for (choice, frequency) in [
        (RepeatChoice::Daily, "DAILY"),
        (RepeatChoice::Monthly, "MONTHLY"),
        (RepeatChoice::Yearly, "YEARLY"),
    ] {
        let value: serde_json::Value =
            serde_json::from_str(&repeat_rule_json(choice, thursday).unwrap().unwrap()).unwrap();
        assert_eq!(value["frequency"], frequency);
        assert_eq!(value["interval"], 1);
    }

    let saturday = day_number(2026, 11, 14);
    assert_eq!(
        repeat_rule_json(RepeatChoice::Weekdays, saturday),
        Err("Choose a Monday to Friday start for a weekday repeat.")
    );
}

#[test]
fn draft_validation_covers_title_time_guests_and_repeat() {
    let mut draft = EventDraft::quick(day_number(2026, 11, 12));
    assert_eq!(validate_draft(&draft), Err("Add a title for the event."));
    draft.title = TextEdit::new("Plan");
    draft.start_minute = 600;
    draft.end_minute = 600;
    assert_eq!(
        validate_draft(&draft),
        Err("The end time must be after the start time.")
    );
    draft.end_minute = 660;
    draft.guests = TextEdit::new("lina@example.com, omar@example.com");
    draft.repeat = RepeatChoice::Weekdays;
    assert_eq!(validate_draft(&draft), Ok(()));
    draft.guests = TextEdit::new("lina@example.com, bad-address");
    assert_eq!(
        validate_draft(&draft),
        Err("Enter a valid email address for each guest.")
    );
    draft.guests = TextEdit::new("");
    draft.day = day_number(2026, 11, 14);
    assert_eq!(
        validate_draft(&draft),
        Err("Choose a Monday to Friday start for a weekday repeat.")
    );
}

#[test]
fn saving_a_draft_persists_notes_guests_and_repeat() {
    let mut state = demo();
    let day = day_number(2026, 11, 12);
    state.open_quick_create(day);
    state.draft_mut().title = TextEdit::new("Sync with design");
    state.draft_mut().notes = TextEdit::new("Bring the review notes.");
    state.draft_mut().guests = TextEdit::new("lina@example.com\nomar@example.com");
    state.set_draft_repeat(RepeatChoice::Weekly);
    assert!(state.save_draft());
    let id = state.selected_event.clone().unwrap();
    let event = state.events.iter().find(|event| event.id == id).unwrap();
    assert_eq!(event.notes, "Bring the review notes.");
    assert_eq!(event.guests, vec!["lina@example.com", "omar@example.com"]);
    assert_eq!(event.repeat, RepeatChoice::Weekly);
    assert!(event.repeats);
    let _ = view(&state, test_ctx(true));

    assert!(state.open_editor(&id));
    let draft = state.draft.as_ref().unwrap();
    assert_eq!(draft.notes.text, "Bring the review notes.");
    assert_eq!(draft.guests.text, "lina@example.com, omar@example.com");
    assert_eq!(draft.repeat, RepeatChoice::Weekly);
    state.draft_mut().notes = TextEdit::new("Updated notes");
    state.set_draft_repeat(RepeatChoice::Monthly);
    assert!(state.save_draft());
    let updated = state.events.iter().find(|event| event.id == id).unwrap();
    assert_eq!(updated.notes, "Updated notes");
    assert_eq!(updated.repeat, RepeatChoice::Monthly);
    let _ = view(&state, test_ctx(false));
}

#[test]
fn drag_math_snaps_moves_across_days_and_clamps() {
    assert_eq!(drag_minute_delta(f32::NAN), 0);
    assert_eq!(drag_minute_delta(0.0), 0);
    assert_eq!(drag_minute_delta(12.5), 15);
    assert_eq!(drag_minute_delta(50.0), 60);
    assert_eq!(drag_minute_delta(-25.0), -30);

    let days: Vec<_> = (0..7)
        .map(|offset| day_number(2026, 11, 9) + offset)
        .collect();
    let (day, start, end) =
        drag_preview(days[0], 570, 600, DragMode::Move, 100.0, 25.0, 0, &days, 100.0);
    assert_eq!(day, days[1]);
    assert_eq!((start, end), (600, 630));

    let (_, start, end) =
        drag_preview(days[0], 60, 120, DragMode::Move, 0.0, -10000.0, 0, &days, 100.0);
    assert_eq!((start, end), (0, 60));
    let (_, start, end) =
        drag_preview(days[0], 1380, 1440, DragMode::Move, 0.0, 10000.0, 0, &days, 100.0);
    assert_eq!((start, end), (1380, 1440));

    let (day, start, end) =
        drag_preview(days[6], 570, 600, DragMode::Move, 1000.0, 0.0, 6, &days, 100.0);
    assert_eq!(day, days[6]);
    assert_eq!((start, end), (570, 600));
    let (day, _, _) = drag_preview(days[2], 570, 600, DragMode::Move, -1000.0, 0.0, 2, &days, 100.0);
    assert_eq!(day, days[0]);
    let (day, _, _) =
        drag_preview(days[0], 570, 600, DragMode::Move, 1000.0, 0.0, 0, &days[..1], 100.0);
    assert_eq!(day, days[0]);

    let (_, start, end) =
        drag_preview(days[0], 570, 600, DragMode::ResizeEnd, 0.0, 50.0, 0, &days, 100.0);
    assert_eq!((start, end), (570, 660));
    let (_, start, end) =
        drag_preview(days[0], 570, 600, DragMode::ResizeEnd, 0.0, -10000.0, 0, &days, 100.0);
    assert_eq!((start, end), (570, 585));
    let (_, start, end) =
        drag_preview(days[0], 570, 600, DragMode::ResizeEnd, 0.0, 10000.0, 0, &days, 100.0);
    assert_eq!((start, end), (570, 1440));
}

#[test]
fn dragging_moves_and_resizes_demo_events_but_ignores_click_and_guests() {
    let mut state = demo();
    let days = state.week_days();
    assert!(state.begin_event_drag("lunch-lina", DragMode::Move, 0, &days, 100.0));
    assert!(!state.update_event_drag(1.0, 1.0));
    assert!(!state.finish_event_drag());
    let original = state
        .events
        .iter()
        .find(|event| event.id == "lunch-lina")
        .unwrap();
    assert_eq!(original.day, days[0]);

    assert!(state.begin_event_drag("lunch-lina", DragMode::Move, 0, &days, 100.0));
    assert!(state.update_event_drag(100.0, 25.0));
    let drag = state.drag.as_ref().unwrap();
    assert_eq!((drag.day, drag.start_minute, drag.end_minute), (days[1], 810, 870));
    let moved_preview = state
        .events
        .iter()
        .find(|event| event.id == "lunch-lina")
        .unwrap();
    assert_eq!(moved_preview.day, days[0]);
    let _ = view(&state, test_ctx(true));
    let _ = view(&state, test_ctx(false));
    assert!(state.finish_event_drag());
    assert!(state.drag.is_none());
    let moved = state
        .events
        .iter()
        .find(|event| event.id == "lunch-lina")
        .unwrap();
    assert_eq!(moved.day, days[1]);
    assert_eq!((moved.start_minute, moved.end_minute), (810, 870));

    assert!(state.begin_event_drag("lunch-lina", DragMode::ResizeEnd, 1, &days, 100.0));
    assert!(state.update_event_drag(0.0, 50.0));
    assert!(state.finish_event_drag());
    let resized = state
        .events
        .iter()
        .find(|event| event.id == "lunch-lina")
        .unwrap();
    assert_eq!((resized.start_minute, resized.end_minute), (810, 930));

    assert!(!state.begin_event_drag("design-review", DragMode::Move, 0, &days, 100.0));
    assert!(!state.finish_event_drag());
}


#[test]
fn today_uses_the_real_local_date_and_set_today_moves_the_fixture() {
    let before = local_today();
    let state = CalendarState::demo();
    let after = local_today();
    assert!(
        state.today == before || state.today == after,
        "initial today {} should be the local date {}..={}",
        state.today,
        before,
        after
    );
    assert_eq!(state.view_day, state.today);
    assert_eq!(state.selected_day, state.today);
    let week_start = start_of_week_day(state.today, FIRST_DAY);
    assert!(
        state
            .events
            .iter()
            .any(|event| event.day >= week_start && event.day < week_start + 7),
        "demo events should sit around the current week"
    );

    let mut fixture = CalendarState::demo();
    fixture.set_today(2026, 11, 12);
    assert_eq!(fixture.today, day_number(2026, 11, 12));
    assert_eq!(fixture.view_day, day_number(2026, 11, 12));
    assert_eq!(fixture.selected_day, day_number(2026, 11, 12));
    assert_eq!(fixture.month_start(), day_number(2026, 10, 26));
    assert_eq!(fixture.week_days()[0], day_number(2026, 11, 9));
    assert_eq!(fixture.header_title(), "November 2026");
}

#[test]
fn month_cells_carry_umm_al_qura_hijri_days() {
    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    let element = view(&state, test_ctx(false));
    let cases = [
        (day_number(2026, 10, 26), "15", "26 Oct is 15 Jumada al-Awwal"),
        (day_number(2026, 11, 10), "30", "10 Nov is 30 Jumada al-Awwal"),
        (day_number(2026, 11, 11), "1", "11 Nov is 1 Jumada al-Thani"),
        (day_number(2026, 11, 12), "2", "12 Nov is 2 Jumada al-Thani"),
    ];
    for (day, expected, what) in cases {
        let key = format!("monthHijri_{day}");
        let node = find_key(&element, &key)
            .unwrap_or_else(|| panic!("missing {key} for {what}"));
        assert_eq!(text_of(node), expected, "{what}");
    }
}

#[test]
fn month_grid_uses_thin_qml_metrics_and_shows_overflow() {
    assert_eq!(MONTH_HEADER_HEIGHT, 30.0);
    assert_eq!(MONTH_LINE_WIDTH, 1.0);
    assert_eq!(MONTH_CELL_PADDING, 3.0);
    assert_eq!(MONTH_ROW_HEIGHT, 112.0);
    assert_eq!(MONTH_CHIP_HEIGHT, 20.0);
    assert_eq!(MONTH_CHIP_GAP, 1.0);
    assert_eq!(month_chip_slots(MONTH_ROW_HEIGHT), 3);
    assert_eq!(month_chip_slots(0.0), 0);

    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    let element = view(&state, test_ctx(true));
    let day = day_number(2026, 11, 12);
    let more = find_key(&element, &format!("monthMore_{day}")).expect("+N more control");
    let mut descendants = Vec::new();
    collect_elements(more, &mut descendants);
    let label: String = descendants.iter().map(|node| text_of(node)).collect();
    assert_eq!(label, "+5 more");
    assert!(find_key(&element, &format!("day-{day}")).is_some());
    assert!(find_key(&element, &format!("monthHijri_{day}")).is_some());
}

#[test]
fn month_week_and_day_views_have_vertical_scroll_containers() {
    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    let month = view(&state, test_ctx(false));
    let month_scroll = find_key(&month, "month-scroll").expect("month-scroll");
    assert!(month_scroll.cold.scroll.is_some(), "month-scroll is a scroll viewport");
    assert!(find_key(month_scroll, "month-grid").is_some(), "grid inside month scroll");

    for (mode, scroll_key, kind, columns) in [
        (CalendarMode::Week, "week-scroll", "week", 7),
        (CalendarMode::Day, "day-scroll", "day", 1),
    ] {
        let mut state = demo();
        state.set_mode(mode);
        state.set_now_minute(14 * 60 + 20);
        let element = view(&state, test_ctx(false));
        let scroll = find_key(&element, scroll_key)
            .unwrap_or_else(|| panic!("missing {scroll_key}"));
        assert!(scroll.cold.scroll.is_some(), "{scroll_key} is a scroll viewport");
        let mut all = Vec::new();
        collect_elements(&element, &mut all);
        let prefix = format!("{kind}-slot-");
        let slots = all
            .iter()
            .filter(|node| node.key_ref().is_some_and(|key| key.starts_with(&prefix)))
            .count();
        assert_eq!(slots, columns * 24, "{kind} builds all 24 hours");
        let labels = all
            .iter()
            .filter(|node| node.key_ref().is_some_and(|key| key.ends_with("-head") || key.ends_with(&format!("-head-{}", state.today))))
            .count();
        assert!(labels >= 1, "{kind} has a fixed day header");
        assert!(find_key(&element, &format!("{kind}-now-line")).is_some());
    }
}

#[test]
fn now_line_scroll_top_is_relative_to_the_grid_viewport() {
    assert_eq!(now_line_scroll_top(720.0), 240.0);
    assert_eq!(now_line_scroll_top(600.0), 200.0);
    assert_eq!(now_line_scroll_top(300.0), 100.0);
    assert_eq!(now_line_scroll_top(0.0), 0.0);
    assert_eq!(now_line_scroll_top(-30.0), 0.0);
    assert_eq!(now_line_scroll_top(f32::NAN), 0.0);
}

#[test]
fn dispatched_today_action_requests_viewport_relative_scroll_through_tx() {
    let mut dispatcher = crate::keys::Dispatcher::load("", "");
    let event = KeyEvent {
        key: Key::Text("t".into()),
        mods: Mods::NONE,
    };
    let chord = crate::keys::chord_from_event(&event).expect("T chord");
    let action = match dispatcher.press(
        chord,
        &[mailbox_keymap::Scope::App, mailbox_keymap::Scope::Calendar],
    ) {
        crate::keys::Dispatch::Action(action) => action,
        other => panic!("T should dispatch calendar.today, got {other:?}"),
    };
    assert_eq!(action, "calendar.today");

    let mut state = demo();
    state.set_mode(CalendarMode::Week);
    state.set_scroll_viewport_height(720.0);
    state.view_day = day_number(2026, 11, 1);
    let mut tx = rune::Tx::default();
    assert!(apply_action(&mut state, &action, Some(&mut tx)));
    assert_eq!(state.view_day, state.today);
    {
        let requests = tx.cold().map(|cold| &cold.scroll_offsets[..]).unwrap_or(&[]);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].key, "week-now-line");
        assert_eq!(requests[0].y, Some(240.0));
    }
    assert_eq!(state.take_scroll_to_now(), None);

    state.set_mode(CalendarMode::Day);
    state.set_scroll_viewport_height(600.0);
    state.view_day = day_number(2026, 11, 1);
    let mut tx = rune::Tx::default();
    assert!(apply_action(&mut state, "calendar.today", Some(&mut tx)));
    {
        let requests = tx.cold().map(|cold| &cold.scroll_offsets[..]).unwrap_or(&[]);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].key, "day-now-line");
        assert_eq!(requests[0].y, Some(200.0));
    }

    state.set_mode(CalendarMode::Month);
    state.go_today();
    assert_eq!(state.take_scroll_to_now(), None);
    let mut tx = rune::Tx::default();
    assert!(apply_action(&mut state, "calendar.today", Some(&mut tx)));
    assert!(tx.cold().map(|cold| cold.scroll_offsets.is_empty()).unwrap_or(true));
}

#[test]
fn month_keyboard_selection_has_a_subtle_token_outline() {
    let palette = Palette::load("dark");
    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    let first = view(&state, CalendarContext::new(palette.clone(), 1.0));
    let selected = find_key(&first, &format!("day-{}", state.selected_day)).expect("selected day");
    assert_eq!(selected.vis.border_width(), 1.0);
    assert_eq!(selected.vis.border(), palette.accent_solid());
    let other = find_key(&first, &format!("day-{}", state.selected_day + 1)).expect("next day");
    assert_eq!(other.vis.border_width(), 0.0);

    assert!(state.handle_key(&key(Key::Right)));
    let moved = state.selected_day;
    let light = Palette::load("light");
    let second = view(&state, CalendarContext::new(light.clone(), 1.0));
    let now_selected = find_key(&second, &format!("day-{moved}")).expect("moved day");
    assert_eq!(now_selected.vis.border_width(), 1.0);
    assert_eq!(now_selected.vis.border(), light.accent_solid());
    let previous = find_key(&second, &format!("day-{}", moved - 1)).expect("old day");
    assert_eq!(previous.vis.border_width(), 0.0);
}

fn calendar_view(s: &CalendarState, _cx: &mut rune::Cx<CalendarState>) -> El {
    view(s, CalendarContext::new(Palette::load("dark"), 1.0))
}

fn calendar_runtime(state: CalendarState, size: (f32, f32)) -> rune::Runtime<CalendarState> {
    let mut rt = rune::Runtime::new(state, calendar_view, size, rune::Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn element_rect(rt: &rune::Runtime<CalendarState>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|element| !element.exiting && element.key.as_deref() == Some(key))
        .map(|element| element.rect)
        .unwrap_or_else(|| panic!("missing element {key}"))
}

fn wheel_scroll(rt: &mut rune::Runtime<CalendarState>, key: &str, dy: f32) -> f64 {
    let rect = element_rect(rt, key);
    let x = rect[0] + rect[2] * 0.5;
    let y = rect[1] + rect[3] * 0.5;
    rt.core_mut().wheel_xy(x, y, 0.0, dy);
    for _ in 0..12 {
        rt.frame(1.0 / 60.0);
    }
    rt.scroll_offset_f64(key).expect("scroll offset").1
}

#[test]
fn month_grid_fills_the_viewport_and_scrolls_when_rows_cannot_fit() {
    let mut state = demo();
    state.set_mode(CalendarMode::Month);
    let rt = calendar_runtime(state, (1400.0, 900.0));
    let scroll = element_rect(&rt, "month-scroll");
    let grid = element_rect(&rt, "month-grid");
    assert!((grid[3] - scroll[3]).abs() < 0.5, "grid fills viewport: grid={grid:?} scroll={scroll:?}");
    assert!(
        (grid[1] + grid[3] - (scroll[1] + scroll[3])).abs() < 0.5,
        "grid ends at the viewport bottom: grid={grid:?} scroll={scroll:?}"
    );
    assert!(grid[3] > MONTH_MIN_GRID_HEIGHT);
    let first_week = element_rect(&rt, "month-week-0");
    let last_week = element_rect(&rt, &format!("month-week-{}", MONTH_ROWS - 1));
    assert!(first_week[3] > MONTH_ROW_HEIGHT, "rows grow beyond the minimum: {first_week:?}");
    assert!((first_week[3] - last_week[3]).abs() < 0.5, "rows share the viewport evenly");
    assert!(
        (last_week[1] + last_week[3] - (scroll[1] + scroll[3])).abs() < 0.5,
        "last week reaches the bottom edge"
    );
    assert_eq!(rt.scroll_max_f64("month-scroll").expect("scroll max").1, 0.0);

    let mut short = demo();
    short.set_mode(CalendarMode::Month);
    let mut rt = calendar_runtime(short, (1400.0, 520.0));
    let scroll = element_rect(&rt, "month-scroll");
    let grid = element_rect(&rt, "month-grid");
    assert!(scroll[3] < MONTH_MIN_GRID_HEIGHT);
    assert!(
        (grid[3] - MONTH_MIN_GRID_HEIGHT).abs() < 0.5,
        "short viewport keeps the minimum grid: grid={grid:?}"
    );
    let week = element_rect(&rt, "month-week-0");
    assert!((week[3] - MONTH_ROW_HEIGHT).abs() < 0.5, "minimum row height: {week:?}");
    let max = rt.scroll_max_f64("month-scroll").expect("scroll max").1;
    assert!(max > 0.0, "short month grid overflows and can scroll: {grid:?} {scroll:?}");
    let moved = wheel_scroll(&mut rt, "month-scroll", -160.0);
    assert!(moved > 0.0, "wheel scrolls the overflowing month grid, got {moved}");
}

#[test]
fn week_and_day_views_wheel_scroll_through_all_hours() {
    let total_height =
        (WEEK_END_HOUR - WEEK_START_HOUR) as f32 * WEEK_HOUR_HEIGHT;
    for (mode, screen_key, scroll_key, kind) in [
        (CalendarMode::Week, "week-screen", "week-scroll", "week"),
        (CalendarMode::Day, "day-screen", "day-scroll", "day"),
    ] {
        let mut state = demo();
        state.set_mode(mode);
        state.set_now_minute(14 * 60 + 20);
        let mut rt = calendar_runtime(state, (1400.0, 900.0));
        let screen = element_rect(&rt, screen_key);
        let scroll = element_rect(&rt, scroll_key);
        let hours = element_rect(&rt, &format!("{kind}-hours"));
        assert!(
            (scroll[1] + scroll[3] - (screen[1] + screen[3])).abs() < 0.5,
            "{kind} scroll fills the screen height: scroll={scroll:?} screen={screen:?}"
        );
        assert!((hours[3] - total_height).abs() < 0.5, "{kind} hours content is {total_height}");
        let max = rt.scroll_max_f64(scroll_key).expect("scroll max").1;
        assert!(max > 0.0, "{kind} scroll range {max}");
        let moved = wheel_scroll(&mut rt, scroll_key, -180.0);
        assert!(moved > 0.0, "{kind} wheel scroll moves the grid, got {moved}");
    }
}

#[test]
fn today_control_scrolls_the_week_view_to_the_now_line() {
    let mut state = demo();
    state.set_mode(CalendarMode::Week);
    state.set_now_minute(14 * 60 + 20);
    state.view_day = day_number(2026, 11, 1);
    state.selected_day = state.view_day;
    let mut rt = calendar_runtime(state, (1400.0, 900.0));
    assert_eq!(rt.scroll_offset_f64("week-scroll").expect("scroll offset").1, 0.0);
    rt.click("calendar-today");
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.view_day, rt.state.today);
    let offset = rt.scroll_offset_f64("week-scroll").expect("scroll offset").1;
    assert!(offset > 0.0, "Today scrolls the week viewport to the now line, got {offset}");
}

#[test]
fn quick_create_overlay_follows_the_pointer_and_clamps_inside_the_body() {
    let mut state = demo();
    state.set_calendar_body_rect([100.0, 56.0, 900.0, 700.0]);
    state.set_overlay_height(420.0);
    state.open_quick_create_with_anchor(state.today, Some((300.0, 300.0)));
    assert_eq!(state.draft_overlay_pin(), Some((212.0, 244.0)));

    state.open_quick_create_with_anchor(state.today, Some((750.0, 750.0)));
    assert_eq!(state.draft_overlay_pin(), Some((298.0, 272.0)));

    state.open_quick_create_with_anchor(state.today, Some((900.0, 120.0)));
    assert_eq!(state.draft_overlay_pin(), Some((448.0, 64.0)));

    state.open_quick_create(state.today);
    assert_eq!(state.draft_overlay_pin(), None);
}

#[test]
fn sync_today_updates_the_clock_and_keeps_a_custom_date() {
    let mut state = demo();
    state.set_today(2026, 11, 12);
    let next = day_number(2026, 11, 13);
    assert!(state.sync_today(next));
    assert_eq!(state.today, next);
    assert_eq!(state.view_day, next);
    assert_eq!(state.selected_day, next);
    assert_eq!(state.sidebar_month_day, next);
    assert!(!state.sync_today(next));

    let custom = day_number(2026, 11, 20);
    state.select_day(custom);
    assert!(state.sync_today(day_number(2026, 11, 14)));
    assert_eq!(state.today, day_number(2026, 11, 14));
    assert_eq!(state.view_day, custom);
    assert_eq!(state.selected_day, custom);
}
