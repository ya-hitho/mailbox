//! Pure decision tests for the booking flow, with literal expected values.

use super::*;
use mailbox_ui_rune::Palette;
use super::json::Json;

fn share_start(state: &BookingFlowState, day: usize, slot: usize) -> String {
    state.share.days[day].slots[slot].start.clone()
}

#[test]
fn setup_walks_every_step_and_finish_later() {
    let labels: Vec<&str> = SetupStep::ALL.iter().map(|step| step.label()).collect();
    assert_eq!(
        labels,
        vec!["Your link", "Calendars", "Hours", "Event types", "Share times"]
    );
    let mut state = BookingFlowState::demo();
    assert_eq!(state.step, SetupStep::Link);
    assert!(state.next_enabled());
    assert!(state.go_next());
    assert_eq!(state.step, SetupStep::Calendars);
    assert!(state.go_next());
    assert_eq!(state.step, SetupStep::Hours);
    assert!(state.go_next());
    assert_eq!(state.step, SetupStep::EventTypes);
    assert!(state.go_next());
    assert_eq!(state.step, SetupStep::Share);
    assert!(state.go_next());
    assert!(state.turned_on);
    assert_eq!(state.step, SetupStep::Share);
    assert_eq!(
        state.notice,
        "Booking is on. Share your link to take bookings."
    );

    assert!(state.go_back());
    assert_eq!(state.step, SetupStep::EventTypes);
    assert!(state.go_back());
    assert_eq!(state.step, SetupStep::Hours);
    assert!(state.go_back());
    assert_eq!(state.step, SetupStep::Calendars);
    assert!(state.go_back());
    assert_eq!(state.step, SetupStep::Link);
    assert!(state.go_back());
    assert!(state.finished_later);
    assert_eq!(state.step, SetupStep::Link);
    assert_eq!(state.notice, "Saved on this computer as you go.");
}

#[test]
fn slug_is_cleaned_and_checked_through_dispatch() {
    let mut state = BookingFlowState::demo();
    state.set_slug("Meet  Me!!");
    assert_eq!(state.slug, "meet-me");
    assert_eq!(state.slug_input.text, "meet-me");
    assert_eq!(state.slug_state, SlugState::Pending);

    state.resolve_slug_check(false, &["meet-me-2".into(), "meet-me-call".into()]);
    assert_eq!(state.slug_state, SlugState::Taken);
    assert_eq!(state.slug_suggestions, vec!["meet-me-2", "meet-me-call"]);
    assert_eq!(
        state.slug_hint(),
        "Someone else has https://mailbox.example/book/meet-me"
    );
    assert_eq!(state.link_url(), "https://mailbox.example/book/meet-me");

    state.use_slug_suggestion("meet-me-2");
    assert_eq!(state.slug, "meet-me-2");
    assert_eq!(state.slug_state, SlugState::Free);
    assert!(state.slug_suggestions.is_empty());

    state.set_slug("ab");
    assert_eq!(state.slug_state, SlugState::Short);
    assert_eq!(
        state.slug_hint(),
        "Use at least 3 letters or numbers."
    );

    state.slug_check_failed("slug", "That link is reserved.");
    assert_eq!(state.slug_state, SlugState::Invalid);
    assert_eq!(state.slug_error, "That link is reserved.");
    assert_eq!(state.slug_hint(), "That link is reserved.");

    state.set_offline(true);
    assert_eq!(state.slug_state, SlugState::Offline);
    assert!(state.slug_hint().starts_with("You are offline."));
    state.set_offline(false);
    assert_eq!(state.slug_state, SlugState::Short);
}

#[test]
fn taken_slug_blocks_continue_with_reason() {
    let mut state = BookingFlowState::demo();
    state.set_slug("sam-rivera");
    state.resolve_slug_check(false, &["sam-rivera-2".into()]);
    assert_eq!(state.slug_state, SlugState::Taken);
    let (enabled, reason) = state.next_plan_state();
    assert!(!enabled);
    assert_eq!(reason, "slug");
    assert!(!state.go_next());
    assert_eq!(state.step, SetupStep::Link);
    assert_eq!(state.error.as_deref(), Some("Pick a free link first"));
    assert_eq!(
        BookingFlowState::next_reason_message("slug"),
        "Pick a free link first"
    );

    state.use_slug_suggestion("sam-rivera-2");
    assert!(state.next_enabled());
    assert!(state.go_next());
    assert_eq!(state.step, SetupStep::Calendars);
    assert!(state.error.is_none());
}

#[test]
fn offline_and_calendar_gates_use_core_plan() {
    let mut state = BookingFlowState::demo();
    state.set_offline(true);
    state.select_step(SetupStep::Hours);
    let (enabled, reason) = state.next_plan_state();
    assert!(!enabled);
    assert_eq!(reason, "offline");
    assert!(!state.go_next());
    assert_eq!(state.step, SetupStep::Hours);
    assert_eq!(
        state.error.as_deref(),
        Some("Connect to the internet to turn on booking")
    );
    assert_eq!(
        state.footer_note(),
        "You are offline. You can turn on booking when you are back online."
    );

    let mut state = BookingFlowState::demo();
    assert_eq!(state.target_key(), Some("work/work".to_string()));
    state.set_calendar_target("none/none");
    assert_eq!(state.target_key(), None);
    state.select_step(SetupStep::Calendars);
    let (enabled, reason) = state.next_plan_state();
    assert!(!enabled);
    assert_eq!(reason, "calendar");
    assert_eq!(
        state.target_hint(),
        "New bookings wait until you choose a calendar for them."
    );
    state.set_calendar_target("home/personal");
    assert_eq!(state.target_key(), Some("home/personal".to_string()));
    let (enabled, reason) = state.next_plan_state();
    assert!(enabled);
    assert_eq!(reason, "");
    assert_eq!(state.target_hint(), "Home sends the invitation.");
}

#[test]
fn event_type_editor_edits_and_saves_new_type() {
    let mut state = BookingFlowState::demo();
    assert_eq!(state.event_type_count(), 2);
    state.open_new_event_type();
    assert_eq!(state.editor_row().unwrap().id, "et3");
    assert!(!state.editor_dirty());

    state.editor_title_changed("Quick chat");
    assert_eq!(state.editor_row().unwrap().slug, "quick-chat");
    assert!(state.editor_dirty());
    state.editor_toggle_duration(60);
    let row = state.editor_row().unwrap();
    assert_eq!(row.durations, vec![30, 60]);
    assert_eq!(row.duration, 30);

    state.editor_add_location("zoom");
    assert_eq!(state.editor_row().unwrap().locations.len(), 2);
    state.editor_remove_location(1);
    assert_eq!(state.editor_row().unwrap().locations.len(), 1);

    state.editor_add_reminder(30);
    assert_eq!(state.editor_row().unwrap().reminders.len(), 3);
    state.editor_remove_reminder(60);
    let reminders: Vec<i64> = state
        .editor_row()
        .unwrap()
        .reminders
        .iter()
        .map(|r| r.before)
        .collect();
    assert_eq!(reminders, vec![1440, 30]);
    assert_eq!(state.editor_before_label(1440), "24 hours before");
    assert_eq!(state.editor_before_label(30), "30 min before");
    assert_eq!(state.editor_before_label(120), "2 hours before");

    state
        .editor
        .as_mut()
        .unwrap()
        .question_input
        .replace_text("Topic");
    assert!(state.editor_add_question());
    let questions = state.editor_row().unwrap().questions;
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].label, "Topic");
    assert_eq!(questions[0].kind, "line");
    assert_eq!(questions[0].id, "q1");

    assert!(state.editor_save());
    assert_eq!(state.event_type_count(), 3);
    let saved = state.event_type_row("et3").unwrap();
    assert_eq!(saved.title, "Quick chat");
    assert_eq!(saved.slug, "quick-chat");
    assert_eq!(saved.durations, vec![30, 60]);
    assert_eq!(saved.questions.len(), 1);
    assert!(!state.editor_dirty());
    assert_eq!(
        state.editor_notice(),
        Some("Saved. Your page shows the change now.".to_string())
    );
}

#[test]
fn event_type_editor_discard_clash_and_refused() {
    let mut state = BookingFlowState::demo();
    assert!(state.open_editor("et1"));
    assert_eq!(state.editor_row().unwrap().title, "Intro call");
    state.editor_title_changed("Intro call v2");
    assert!(state.editor_dirty());
    state.editor_discard();
    assert_eq!(state.editor_row().unwrap().title, "Intro call");
    assert_eq!(state.editor.as_ref().unwrap().title_input.text, "Intro call");
    assert!(!state.editor_dirty());

    state.editor_slug_changed("review");
    assert_eq!(state.editor_row().unwrap().slug, "review");
    assert!(!state.editor_save());
    assert_eq!(
        state.editor.as_ref().unwrap().status,
        EditorStatus::Error
    );
    assert_eq!(
        state.editor.as_ref().unwrap().slug_error,
        "Your Review uses this link."
    );
    assert_eq!(
        state.editor_status_label(),
        "Not saved. Check the marked field, then save."
    );
    assert!(!state.editor.as_ref().unwrap().suggestions.is_empty());

    assert!(state.editor_refused("et1", "slug", "The service refused this link."));
    let editor = state.editor.as_ref().unwrap();
    assert_eq!(editor.status, EditorStatus::Refused);
    assert_eq!(editor.slug_error, "The service refused this link.");
    assert_eq!(editor.tab, EditorTab::Basics);
    assert!(editor.message.is_none());
    assert_eq!(
        state.editor_status_label(),
        "Not saved. Change the link, then save."
    );
    assert!(!state.editor_refused("et2", "slug", "Other draft"));
    assert_eq!(
        state.editor_notice(),
        Some("The service refused this link.".to_string())
    );

    state.editor_discard();
    assert_eq!(state.editor_row().unwrap().slug, "intro-call");
    assert_eq!(state.editor.as_ref().unwrap().status, EditorStatus::Idle);
    assert_eq!(state.editor_notice(), None);
}

#[test]
fn hours_edit_intervals_and_format_zone() {
    let mut state = BookingFlowState::demo();
    assert!(state.schedule.weekly[0].is_empty());
    assert_eq!(state.schedule.weekly[1], vec![(540, 1020)]);

    state.hours_add_range(1);
    assert_eq!(
        state.schedule.weekly[1],
        vec![(540, 1020), (1080, 1200)]
    );
    state.hours_remove_range(1, 0);
    assert_eq!(state.schedule.weekly[1], vec![(1080, 1200)]);
    state.hours_set_time(1, 0, "end", 1140);
    assert_eq!(state.schedule.weekly[1], vec![(1080, 1140)]);
    state.hours_set_time(1, 0, "start", 1110);
    assert_eq!(state.schedule.weekly[1], vec![(1110, 1140)]);
    state.hours_step_time(1, 0, "end", 30);
    assert_eq!(state.schedule.weekly[1], vec![(1110, 1170)]);
    state.hours_add_day(6);
    assert_eq!(state.schedule.weekly[6], vec![(540, 1020)]);
    assert_eq!(state.week_times().len(), 12);
    assert_eq!(format_clock(540), "09:00");
    assert_eq!(format_clock(1020), "17:00");

    assert_eq!(state.timezone_label(), "Berlin, UTC+1");
    assert!(state.zone_is_computer());
    state.set_timezone("America/New_York");
    assert_eq!(state.timezone_label(), "New York");
    assert_eq!(state.schedule.timezone, "America/New_York");
    assert!(!state.zone_is_computer());
    state.cycle_timezone();
    assert_eq!(state.schedule.timezone, "Europe/Berlin");
    assert_eq!(state.timezone_label(), "Berlin, UTC+1");
}

#[test]
fn calendar_selection_checks_busy_and_target() {
    let mut state = BookingFlowState::demo();
    assert_eq!(state.calendars.len(), 5);
    assert_eq!(state.visible_choices("work").len(), 3);
    assert_eq!(state.writable_choices().len(), 3);
    assert_eq!(state.calendar_meta("work", "holidays"), "Read-only");
    assert_eq!(state.calendar_meta("work", "work"), "Main calendar");
    assert_eq!(state.calendar_meta("home", "personal"), "Main calendar");

    let family = state
        .calendars
        .iter()
        .find(|c| c.connection_id == "work" && c.remote_id == "family")
        .unwrap()
        .clone();
    assert!(family.check_busy);
    state.toggle_calendar("work", "family");
    assert!(!state
        .calendars
        .iter()
        .find(|c| c.connection_id == "work" && c.remote_id == "family")
        .unwrap()
        .check_busy);
    state.toggle_calendar("work", "family");
    assert!(state
        .calendars
        .iter()
        .find(|c| c.connection_id == "work" && c.remote_id == "family")
        .unwrap()
        .check_busy);

    assert_eq!(
        state.target_hint(),
        "Work adds a Meet link and sends the invitation."
    );
    state.set_calendar_target("home/personal");
    assert_eq!(state.target_key(), Some("home/personal".to_string()));
    let target = state.calendars.iter().filter(|c| c.target).count();
    assert_eq!(target, 1);
    assert_eq!(state.target_hint(), "Home sends the invitation.");
}

#[test]
fn share_rows_copy_remove_and_shift() {
    let mut state = BookingFlowState::demo();
    state.open_share();
    assert_eq!(state.share.status, FlowStatus::Ready);
    assert_eq!(state.share.days.len(), 5);
    assert_eq!(state.share.days[0].date, "2026-12-29");
    assert_eq!(state.share.days[0].slots.len(), 3);
    assert_eq!(state.share.event_type_id, "et1");
    assert!(state.share_zone_name() == "Berlin");

    let first = share_start(&state, 0, 0);
    let second = share_start(&state, 0, 1);
    assert_eq!(first, "2026-12-29T09:00:00+01:00");
    assert!(state.share_toggle(&first));
    assert_eq!(state.share_slot_state(&first), (true, false));
    assert_eq!(state.share_slot_state(&second), (false, false));
    assert!(state.share_toggle(&second));

    let rows = state.share_picked_rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].label, "2026-12-29 · 09:00 to 09:30");
    assert_eq!(
        rows[0].link,
        "https://mailbox.example/book/intro-call?start=2026-12-29T09%3A00%3A00%2B01%3A00"
    );
    assert!(state.share_copy());
    assert!(state.share.copied);
    let expected = concat!(
        "\n- 2026-12-29 · 09:00 to 09:30: https://mailbox.example/book/intro-call?start=2026-12-29T09%3A00%3A00%2B01%3A00",
        "\n- 2026-12-29 · 10:00 to 10:30: https://mailbox.example/book/intro-call?start=2026-12-29T10%3A00%3A00%2B01%3A00",
        "\nTimes are Berlin time. None of these work? Pick another time: https://mailbox.example/book/intro-call\n"
    );
    assert_eq!(state.share_preview_text(), expected);
    assert!(state.share_insert());
    assert!(state.share.inserted);

    assert!(state.share_remove(&first));
    assert_eq!(state.share.picked, vec![second.clone()]);
    assert!(!state.share_remove(&first));

    state.share_select_event_type("et2");
    assert_eq!(state.share_duration(), 60);
    assert!(state.share.picked.is_empty());
    state.share_toggle(&second);
    assert_eq!(
        state.share_picked_rows()[0].label,
        "2026-12-29 · 10:00 to 11:00"
    );
    assert!(state
        .share_picked_rows()[0]
        .link
        .starts_with("https://mailbox.example/book/review?start="));

    let mut all: Vec<String> = Vec::new();
    for day in &state.share.days {
        for slot in &day.slots {
            all.push(slot.start.clone());
        }
    }
    state.share_select_event_type("et2");
    assert!(state.share.picked.is_empty());
    for start in all.iter().take(6) {
        assert!(state.share_toggle(start));
    }
    assert_eq!(state.share.picked.len(), 6);
    let extra = all[6].clone();
    assert_eq!(state.share_slot_state(&extra), (false, true));
    assert!(!state.share_toggle(&extra));
    assert_eq!(state.share.picked.len(), 6);

    state.share_shift(1);
    assert_eq!(state.share.first_day, "2027-01-05");
    assert!(state.share.picked.is_empty());
    assert_eq!(state.share.status, FlowStatus::Ready);
}

#[test]
fn share_empty_error_loading_and_range_end() {
    let mut state = BookingFlowState::demo();
    state.reset_share();
    assert_eq!(state.share.status, FlowStatus::Loading);
    assert_eq!(state.share.days.len(), 0);
    assert_eq!(state.share.first_day, "2026-12-29");

    let empty = Json::object([("days", Json::array(Vec::new()))]);
    state.set_share_answer(&empty);
    assert_eq!(state.share.status, FlowStatus::Empty);
    assert!(state.share.days.is_empty());

    state.share_error("The service did not answer.");
    assert_eq!(state.share.status, FlowStatus::Error);
    assert_eq!(state.share.error, "The service did not answer.");
    assert_eq!(state.share_end_ms("1970-01-01T00:00:00Z", 30), 1_800_000);
}

#[test]
fn turn_on_reports_running_stopped_and_done() {
    let mut state = BookingFlowState::demo();
    state.demo = false;
    state.select_step(SetupStep::Share);
    assert!(state.go_next());
    assert!(state.turning);
    assert!(!state.turned_on);
    assert_eq!(state.turn_step_state(1), "run");
    assert_eq!(state.turn_step_state(2), "wait");
    assert_eq!(state.footer_note(), "");

    state.fail_turn_on(2, "The service stopped.");
    assert!(!state.turning);
    assert!(state.stopped);
    assert_eq!(state.turn_step, 2);
    assert_eq!(state.turn_error, "The service stopped.");
    assert_eq!(state.turn_step_state(1), "done");
    assert_eq!(state.turn_step_state(2), "warn");
    assert_eq!(state.turn_step_state(3), "wait");
    assert_eq!(
        state.footer_note(),
        "Not on yet. Your choices are saved on this computer."
    );

    assert!(state.go_next());
    assert!(state.turning);
    assert!(!state.stopped);
    assert_eq!(state.turn_step, 1);
    state.finish_turn_on();
    assert!(state.turned_on);
    assert!(!state.turning);
    assert_eq!(state.turn_step_state(1), "done");
    assert_eq!(state.turn_step_state(2), "done");
    assert_eq!(
        state.notice,
        "Booking is on. Share your link to take bookings."
    );
}

#[test]
fn views_render_every_step_and_editor_in_both_themes() {
    for theme in ["dark", "light"] {
        let palette = Palette::load(theme);
        let mut state = BookingFlowState::demo();
        let ctx = BookingFlowContext::new(&palette, 1.0);
        for step in SetupStep::ALL {
            state.select_step(step);
            let _ = view(&state, ctx);
        }
        state.select_step(SetupStep::EventTypes);
        assert!(state.open_editor("et1"));
        assert_eq!(state.editor_row().unwrap().title, "Intro call");
        for tab in EditorTab::ALL {
            state.editor_select_tab(tab);
            let _ = view(&state, ctx);
            let _ = editor_modal(&state, ctx);
        }
    }
}

#[test]
fn editor_new_tabs_edit_when_limits_and_advanced() {
    assert_eq!(
        EditorTab::ALL.iter().map(|tab| tab.label()).collect::<Vec<_>>(),
        vec!["Basics", "When", "Limits", "Questions", "Notifications", "Advanced"]
    );
    let mut state = BookingFlowState::demo();
    assert!(state.open_editor("et1"));
    state.editor_select_tab(EditorTab::Limits);
    assert_eq!(state.editor.as_ref().unwrap().tab, EditorTab::Limits);
    state.editor_set_buffer_before(10);
    state.editor_set_buffer_after(15);
    state.editor_set_max_per_day(Some(3));
    state.editor_set_max_per_week(Some(5));
    let row = state.editor_row().unwrap();
    assert_eq!(row.buffer_before, 10);
    assert_eq!(row.buffer_after, 15);
    assert_eq!(row.max_per_day, Some(3));
    assert_eq!(row.max_per_week, Some(5));

    state.editor_select_tab(EditorTab::When);
    assert!(state.editor_set_schedule("s2"));
    assert_eq!(state.editor_schedule_id(), "s2");
    assert_eq!(state.editor_schedule_options().len(), 2);
    assert!(state.editor_set_increment(60));
    assert!(state.editor_set_horizon_days(90));
    assert!(state.editor_set_min_notice(1440));
    let row = state.editor_row().unwrap();
    assert_eq!(row.schedule_id, "s2");
    assert_eq!(row.increment, 60);
    assert_eq!(row.horizon_days, Some(90));
    assert_eq!(row.min_notice, 1440);
    assert!(!state.editor_set_increment(12));
    assert!(!state.editor_set_horizon_days(7));
    assert!(!state.editor_set_min_notice(5));
    assert!(!state.editor_set_schedule("missing"));
    assert!(state.editor_set_horizon_days(0));
    assert_eq!(state.editor_row().unwrap().horizon_days, None);

    state.editor_select_tab(EditorTab::Advanced);
    state.editor_set_secret(true);
    state.editor_set_requires_approval(true);
    state.editor_set_allow_invitee_change(false);
    state.editor_set_redirect_url(Some("https://example.com/thanks"));
    state.editor_set_confirmation_note("Bring an agenda.");
    let row = state.editor_row().unwrap();
    assert!(row.secret);
    assert!(row.requires_approval);
    assert!(!row.allow_invitee_cancel);
    assert!(!row.allow_invitee_reschedule);
    assert_eq!(row.change_notice, 0);
    assert_eq!(row.redirect_url.as_deref(), Some("https://example.com/thanks"));
    assert_eq!(row.confirmation_note, "Bring an agenda.");
    assert!(state.editor_dirty());
    assert!(state.editor_save());
    let saved = state.event_type_row("et1").unwrap();
    assert_eq!(saved.buffer_before, 10);
    assert_eq!(saved.max_per_week, Some(5));
    assert_eq!(saved.increment, 60);
    assert_eq!(saved.min_notice, 1440);
    assert!(saved.secret);
    assert_eq!(saved.confirmation_note, "Bring an agenda.");
}

#[test]
fn editor_edits_questions_and_guests() {
    let mut state = BookingFlowState::demo();
    assert!(state.open_editor("et1"));
    state.editor_set_allow_guests(false);
    assert!(!state.editor_row().unwrap().allow_guests);
    state.editor_set_allow_guests(true);
    state.editor_set_max_guests(5);
    assert_eq!(state.editor_row().unwrap().max_guests, 5);
    state.editor_set_max_guests(0);
    assert_eq!(state.editor_row().unwrap().max_guests, 1);

    state
        .editor
        .as_mut()
        .unwrap()
        .question_input
        .replace_text("Topic");
    assert!(state.editor_add_question());
    assert!(state.editor_edit_question(0));
    let editor = state.editor.as_ref().unwrap();
    assert_eq!(editor.question_edit_index, Some(0));
    assert_eq!(editor.question_input.text, "Topic");
    state
        .editor
        .as_mut()
        .unwrap()
        .question_input
        .replace_text("Your topic");
    state.editor_set_question_kind("text");
    state.editor_toggle_question_required();
    assert!(state.editor_update_question());
    let questions = state.editor_row().unwrap().questions;
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].id, "q1");
    assert_eq!(questions[0].label, "Your topic");
    assert_eq!(questions[0].kind, "text");
    assert!(questions[0].required);
    assert!(!state.editor_update_question());

    state
        .editor
        .as_mut()
        .unwrap()
        .question_input
        .replace_text("Company");
    assert!(state.editor_add_question());
    let questions = state.editor_row().unwrap().questions;
    assert_eq!(questions.len(), 2);
    assert_eq!(questions[1].id, "q2");
    assert_eq!(questions[1].label, "Company");
    state.editor_remove_question(0);
    let questions = state.editor_row().unwrap().questions;
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].label, "Company");
}

#[test]
fn editor_reminder_options_host_switch_and_email_texts() {
    let mut state = BookingFlowState::demo();
    assert!(state.open_editor("et1"));
    assert_eq!(state.editor_reminder_options(), vec![10, 30, 120, 2880]);
    state.editor_add_reminder(2880);
    let reminders = state.editor_row().unwrap().reminders;
    assert!(reminders.iter().any(|reminder| reminder.before == 2880));
    state.editor_toggle_host_reminders(true);
    let reminders = state.editor_row().unwrap().reminders;
    assert!(reminders.iter().any(|reminder| reminder.to == "host"));
    assert_eq!(
        reminders.iter().filter(|reminder| reminder.to == "host").count(),
        reminders.iter().filter(|reminder| reminder.to == "invitee").count()
    );
    state.editor_set_notify_host(false);
    assert!(!state.editor_row().unwrap().notify_host);

    state
        .editor
        .as_mut()
        .unwrap()
        .confirmation_email_input
        .replace_text("See you soon");
    state.apply_editor_email_input("confirmation");
    state
        .editor
        .as_mut()
        .unwrap()
        .reminder_email_input
        .replace_text("Reminder text");
    state.apply_editor_email_input("reminder");
    state
        .editor
        .as_mut()
        .unwrap()
        .cancel_email_input
        .replace_text("Canceled");
    state.apply_editor_email_input("cancel");
    assert_eq!(state.editor_email_text("confirmation"), "See you soon");
    assert!(state.editor_save());
    let saved = state.event_type_row("et1").unwrap();
    assert!(!saved.notify_host);
    let draft = Json::parse(&state.editor.as_ref().unwrap().draft_json);
    assert_eq!(draft.get("config").get("emails").get("confirmation").as_str(), Some("See you soon"));
    assert_eq!(draft.get("config").get("emails").get("reminder").as_str(), Some("Reminder text"));
    assert_eq!(draft.get("config").get("emails").get("cancel").as_str(), Some("Canceled"));
}

#[test]
fn bookings_filter_detail_actions_and_export() {
    let mut state = BookingFlowState::demo();
    state.open_bookings();
    assert_eq!(state.page, FlowPage::Bookings);
    assert_eq!(state.booking_list.selected_id, "b1");
    let upcoming = state.booking_list_rows();
    assert_eq!(
        upcoming.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        vec!["b1", "b2"]
    );
    assert_eq!(state.booking_type_filter_options().len(), 3);
    state.booking_cycle_event_type_filter();
    assert_eq!(state.booking_list.event_type_filter, "et1");
    let filtered = state.booking_list_rows();
    assert!(filtered.iter().all(|row| row.event_type_id == "et1"));
    assert_eq!(filtered.len(), 1);
    state.booking_cycle_event_type_filter();
    assert_eq!(state.booking_list.event_type_filter, "et2");
    assert_eq!(state.booking_list.selected_id, "b2");
    state.booking_cycle_event_type_filter();
    assert_eq!(state.booking_list.event_type_filter, "");
    state.set_booking_search("marco");
    assert_eq!(state.booking_list_rows().len(), 1);
    assert_eq!(state.booking_list_rows()[0].id, "b2");
    state.set_booking_search("");

    state.booking_set_view(BookingView::Canceled);
    assert_eq!(state.booking_list_rows()[0].id, "b3");
    state.booking_set_view(BookingView::Past);
    assert_eq!(state.booking_list_rows()[0].id, "b4");
    assert!(state.booking_selected().unwrap().no_show);
    assert!(state.booking_toggle_no_show());
    assert!(!state.booking_selected().unwrap().no_show);
    state.booking_set_view(BookingView::Pending);
    assert_eq!(state.booking_list_rows()[0].id, "b2");
    state.booking_set_view(BookingView::Upcoming);

    assert!(state.booking_select("b1"));
    let selected = state.booking_selected().unwrap();
    assert_eq!(selected.guests.len(), 2);
    assert_eq!(selected.answers.len(), 3);
    state
        .booking_detail
        .host_note_input
        .replace_text("Call first");
    state.apply_booking_host_note_input();
    assert_eq!(
        state.booking_selected().unwrap().host_note,
        "Call first"
    );

    state.booking_detail.confirmation = None;
    assert!(state.booking_start_action(BookingActionMode::Cancel));
    state
        .booking_detail
        .message_input
        .replace_text("Bad weather");
    assert!(state.booking_confirm_action());
    assert!(!state.booking_detail.busy);
    assert_eq!(state.booking_detail.mode, BookingActionMode::View);
    assert!(state
        .booking_detail
        .confirmation
        .as_deref()
        .unwrap_or("")
        .contains("Booking canceled"));
    let canceled = state.booking_selected().unwrap();
    assert_eq!(canceled.status, "canceled");
    assert_eq!(canceled.cancel_reason, "Bad weather");

    let mut move_state = BookingFlowState::demo();
    assert!(move_state.booking_select("b2"));
    assert!(move_state.booking_start_action(BookingActionMode::Reschedule));
    let days = move_state.booking_move_days();
    assert!(!days.is_empty());
    let picked = days[0].slots[0].clone();
    move_state.booking_pick_slot(&picked);
    assert!(move_state.booking_action_ready());
    assert!(move_state.booking_confirm_action());
    assert_eq!(move_state.booking_selected().unwrap().start, picked);
    assert!(move_state
        .booking_detail
        .confirmation
        .as_deref()
        .unwrap_or("")
        .contains("Booking moved"));

    assert!(move_state.booking_start_action(BookingActionMode::Ask));
    assert!(move_state.booking_confirm_action());
    assert!(move_state
        .booking_detail
        .confirmation
        .as_deref()
        .unwrap_or("")
        .contains("Request sent"));

    let mut busy_state = BookingFlowState::demo();
    busy_state.demo = false;
    assert!(busy_state.booking_select("b1"));
    assert!(busy_state.booking_start_action(BookingActionMode::Cancel));
    assert!(busy_state.booking_confirm_action());
    assert!(busy_state.booking_detail.busy);
    assert!(busy_state.booking_detail.confirmation.is_none());
    busy_state.fail_booking_action("The service did not answer.");
    assert!(!busy_state.booking_detail.busy);
    assert_eq!(
        busy_state.booking_detail.error.as_deref(),
        Some("The service did not answer.")
    );
    assert!(busy_state.booking_confirm_action());
    assert!(busy_state.finish_booking_action());
    assert!(!busy_state.booking_detail.busy);
    assert!(busy_state.booking_detail.error.is_none());
    assert!(busy_state.booking_detail.confirmation.is_some());

    let mut export_state = BookingFlowState::demo();
    let csv = export_state.booking_export_csv();
    assert!(csv.starts_with("name,email,event type,start,end,status"));
    assert!(csv.contains("Lena Fischer"));
    assert!(csv.contains("Marco Silva"));
    assert!(!csv.contains("Priya Nair"));
    assert!(export_state.booking_list.export_status.contains("2 bookings"));
    assert_eq!(export_state.booking_list.export_preview, csv);
    export_state.booking_set_event_type_filter("et2");
    let filtered_csv = export_state.booking_export_csv();
    assert!(filtered_csv.contains("Marco Silva"));
    assert!(!filtered_csv.contains("Lena Fischer"));
}

#[test]
fn setup_flow_transitions_to_done_hub_and_bookings() {
    let mut state = BookingFlowState::demo();
    assert_eq!(state.page, FlowPage::Setup);
    state.finish_turn_on();
    assert_eq!(state.page, FlowPage::Done);
    assert!(state.turned_on);
    state.open_hub();
    assert_eq!(state.page, FlowPage::Hub);
    state.open_hub_event_types();
    assert_eq!(state.page, FlowPage::Setup);
    assert_eq!(state.step, SetupStep::EventTypes);
    state.select_step(SetupStep::Hours);
    assert_eq!(state.page, FlowPage::Setup);
    state.open_hub_share();
    assert_eq!(state.step, SetupStep::Share);
    state.open_bookings();
    assert_eq!(state.page, FlowPage::Bookings);
    state.back_to_hub();
    assert_eq!(state.page, FlowPage::Hub);
    state.open_setup();
    assert_eq!(state.page, FlowPage::Setup);
    state.copy_link();
    assert!(state.link_copied);
    state.turn_off_booking();
    assert!(!state.turned_on);
    assert_eq!(state.step, SetupStep::Link);
}

#[test]
fn hours_picker_overrides_and_free_preview() {
    let mut state = BookingFlowState::demo();
    assert_eq!(state.schedule.weekly[1], vec![(540, 1020)]);
    state.hours_toggle_picker(1, 0, "start");
    assert!(state.hours_picker.is_some());
    let options = state.hours_time_options(1, 0, "start");
    assert!(options.iter().any(|(minutes, _)| *minutes == 540));
    assert!(state.hours_pick_time(570));
    assert_eq!(state.schedule.weekly[1], vec![(570, 1020)]);
    assert!(state.hours_picker.is_none());
    state.hours_toggle_picker(1, 0, "start");
    assert!(state.hours_picker.is_some());
    assert!(!state.hours_pick_time(1020));
    assert!(state.hours_picker.is_some());
    state.hours_close_picker();
    assert!(state.hours_picker.is_none());

    assert!(state.hours_add_override("2026-12-25"));
    let overrides = state.hours_overrides();
    assert_eq!(overrides.len(), 1);
    assert_eq!(overrides[0].0, "2026-12-25");
    assert!(overrides[0].1.is_empty());
    state.hours_remove_override("2026-12-25");
    assert!(state.hours_overrides().is_empty());
    assert!(!state.hours_add_override("   "));

    let preview = state.free_preview();
    assert_eq!(preview.day, "2026-12-29");
    assert!(!preview.pieces.is_empty());
    assert!(preview.free_minutes <= preview.hour_minutes);
    let free_before = preview.free_minutes;
    state.toggle_calendar("work", "family");
    let preview_off = state.free_preview();
    assert!(preview_off.free_minutes > free_before);
}

#[test]
fn views_render_done_hub_and_booking_pages() {
    for theme in ["dark", "light"] {
        let palette = Palette::load(theme);
        let mut state = BookingFlowState::demo();
        let ctx = BookingFlowContext::new(&palette, 1.0);
        state.finish_turn_on();
        let _ = view(&state, ctx);
        state.open_hub();
        let _ = view(&state, ctx);
        state.open_bookings();
        let _ = view(&state, ctx);
        assert!(state.booking_select("b1"));
        assert!(state.booking_start_action(BookingActionMode::Cancel));
        let _ = view(&state, ctx);
        assert!(state.booking_select("b2"));
        assert!(state.booking_start_action(BookingActionMode::Reschedule));
        let _ = view(&state, ctx);
        assert!(state.booking_start_action(BookingActionMode::Ask));
        let _ = view(&state, ctx);
        let _ = state.booking_export_csv();
        let _ = view(&state, ctx);
    }
}
