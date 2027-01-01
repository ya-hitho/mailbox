use std::time::{SystemTime, UNIX_EPOCH};

use mailbox_app_core::booking_ui;
use mailbox_app_core::calendar_month::{self, civil_date, day_number, DayNumber, MonthEvent};
use mailbox_app_core::calendar_week_page::step_date;
use rune::{Key, KeyEvent, TextEdit};
use super::types::*;
use super::util::*;

fn demo_event(
    id: &str,
    title: &str,
    location: &str,
    calendar: &str,
    color_tone: usize,
    day: DayNumber,
    start_minute: i32,
    end_minute: i32,
    all_day: bool,
    span: i32,
) -> Event {
    Event {
        id: id.into(),
        title: title.into(),
        location: location.into(),
        notes: String::new(),
        guests: Vec::new(),
        repeat: RepeatChoice::None,
        repeats: false,
        editable: true,
        meeting_url: String::new(),
        calendar: calendar.into(),
        account_name: String::new(),
        calendar_key: String::new(),
        source_id: 0,
        color_tone,
        day,
        start_minute,
        end_minute,
        all_day,
        span,
    }
}

fn demo_booking(
    id: &str,
    name: &str,
    event_type: &str,
    start_day: DayNumber,
    start_minute: i32,
    end_minute: i32,
    status: BookingStatus,
    location: &str,
    note: &str,
    canceled_by_host: bool,
    tone: usize,
) -> Booking {
    let email = format!(
        "{}@example.com",
        name.split_whitespace()
            .next()
            .unwrap_or("guest")
            .to_lowercase()
    );
    Booking {
        id: id.into(),
        name: name.into(),
        email,
        event_type: event_type.into(),
        start_day,
        start_minute,
        end_minute,
        status,
        location: location.into(),
        guests: vec!["you@example.com".into()],
        note: note.into(),
        canceled_by_host,
        tone,
        their_time: String::new(),
        question: String::new(),
        answer: String::new(),
        booked_label: String::new(),
    }
}

fn demo_week_event(
    week_start: DayNumber,
    id: &str,
    title: &str,
    location: &str,
    calendar: &str,
    color_tone: usize,
    day_offset: i32,
    start_minute: i32,
    end_minute: i32,
    all_day: bool,
    span: i32,
) -> Event {
    demo_event(
        id,
        title,
        location,
        calendar,
        color_tone,
        week_start + day_offset,
        start_minute,
        end_minute,
        all_day,
        span,
    )
}

/// Today's local civil date from the system clock.
pub fn local_today() -> DayNumber {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    let time = rune::LocalTime::at(millis);
    day_number(time.year, time.month as i32, time.day as i32)
}

impl CalendarState {
    pub fn demo() -> Self {
        Self::demo_at(local_today())
    }

    /// Demo data for the week around `today`.
    pub fn demo_at(today: DayNumber) -> Self {
        let week_start = today - 3;
        let mut events = vec![
            demo_week_event(week_start, "on-call", "On call", "", "On call", 3, 0, 0, 1440, true, 2),
            demo_week_event(week_start, "ferrous-days", "Ferrous Days", "", "Projects", 8, 2, 0, 1440, true, 3),
            demo_week_event(week_start, "weekly-planning", "Weekly planning", "", "Team", 9, 0, 570, 600, false, 1),
            demo_week_event(week_start, "design-review", "Design review: calendar", "Room 4", "Projects", 8, 0, 660, 720, false, 1),
            demo_week_event(week_start, "lunch-lina", "Lunch with Lina", "Kazoku", "Personal", 1, 0, 780, 840, false, 1),
            demo_week_event(week_start, "gym-legs", "Gym: legs", "", "Personal", 1, 0, 1110, 1170, false, 1),
            demo_week_event(week_start, "standup-tue", "Standup", "", "Team", 9, 1, 570, 585, false, 1),
            demo_week_event(week_start, "focus-sync", "Focus: sync engine", "", "Projects", 8, 1, 600, 690, false, 1),
            demo_week_event(week_start, "interview-rust", "Interview: Rust engineer", "Room 2", "Interviews", 5, 1, 840, 900, false, 1),
            demo_week_event(week_start, "dinner-nour", "Dinner at Nour’s", "Zamalek", "Family", 6, 1, 1140, 1260, false, 1),
            demo_week_event(week_start, "standup-wed", "Standup", "", "Team", 9, 2, 570, 585, false, 1),
            demo_week_event(week_start, "one-on-one-omar", "1:1 with Omar", "", "Team", 9, 2, 660, 705, false, 1),
            demo_week_event(week_start, "dentist", "Dentist", "Dr. Aziz clinic", "Personal", 1, 2, 750, 810, false, 1),
            demo_week_event(week_start, "release-09", "Release 0.9 go/no-go", "", "Projects", 8, 2, 960, 1020, false, 1),
            demo_week_event(week_start, "standup-thu", "Standup", "", "Team", 9, 3, 570, 585, false, 1),
            demo_week_event(week_start, "q4-offsite", "Q4 offsite planning", "Garden room", "Team", 9, 3, 600, 660, false, 1),
            demo_week_event(week_start, "omar-ali", "Omar Ali · 30 min meeting", "Google Meet", "Personal", 1, 3, 690, 720, false, 1),
            demo_week_event(week_start, "product-sync", "Product sync", "Garden room", "Team", 9, 3, 810, 870, false, 1),
            demo_week_event(week_start, "call-landlord", "Call with the landlord", "", "Personal", 1, 3, 900, 960, false, 1),
            demo_week_event(week_start, "deploy-window", "Deploy window", "", "On call", 3, 3, 1050, 1110, false, 1),
            demo_week_event(week_start, "standup-fri", "Standup", "", "Team", 9, 4, 570, 585, false, 1),
            demo_week_event(week_start, "offsite-visit", "Offsite venue visit", "The print works", "Team", 9, 4, 600, 720, false, 1),
            demo_week_event(week_start, "interview-debrief", "Interview debrief", "", "Interviews", 5, 4, 840, 870, false, 1),
            demo_week_event(week_start, "lena-fischer", "Lena Fischer · Intro call", "Google Meet", "Personal", 1, 4, 900, 920, false, 1),
            demo_week_event(week_start, "cinema-dalia", "Cinema with Dalia", "", "Personal", 1, 4, 1200, 1320, false, 1),
            demo_week_event(week_start, "brunch-family", "Brunch with the family", "Maison Thomas", "Family", 6, 5, 660, 780, false, 1),
            demo_week_event(week_start, "balcony-door", "Fix the balcony door", "", "Family", 6, 5, 960, 1020, false, 1),
            demo_week_event(week_start, "long-run", "Long run", "Corniche", "Personal", 1, 6, 600, 690, false, 1),
            demo_week_event(week_start, "call-mum", "Call Mum", "", "Family", 6, 6, 1080, 1140, false, 1),
        ];
        if let Some(event) = events.iter_mut().find(|event| event.id == "design-review") {
            event.notes = "Bring the calendar review notes and open questions.".into();
            event.guests = vec!["lina@example.com".into(), "omar@example.com".into()];
        }
        if let Some(event) = events.iter_mut().find(|event| event.id == "weekly-planning") {
            event.repeat = RepeatChoice::Weekly;
            event.repeats = true;
        }
        if let Some(event) = events.iter_mut().find(|event| event.id == "omar-ali") {
            event.meeting_url = "https://meet.example/omar-ali".into();
        }
        if let Some(event) = events.iter_mut().find(|event| event.id == "lena-fischer") {
            event.meeting_url = "https://meet.example/lena-fischer".into();
        }
        let next_event_id = events.len();
        let mut bookings = vec![
            demo_booking("b1", "Lena Fischer", "Intro call", today + 1, 900, 920, BookingStatus::Confirmed, "Google Meet", "", false, 2),
            demo_booking("b2", "Daniel Weber", "30 min meeting", today + 4, 600, 630, BookingStatus::Confirmed, "Google Meet", "", false, 1),
            demo_booking("b3", "Priya Nair", "Review", today - 2, 660, 690, BookingStatus::Confirmed, "Room 2", "Went through the open questions.", false, 1),
            demo_booking("b4", "Mira Solberg", "Intro call", today - 4, 540, 570, BookingStatus::Canceled, "Meet", "", true, 4),
            demo_booking("b5", "Karim Mansour", "Consulting session", today + 5, 840, 900, BookingStatus::Pending, "Example Street 1, Berlin", "", false, 3),
            demo_booking("b6", "Aiko Tanaka", "Review", today - 1, 720, 750, BookingStatus::Declined, "Call", "", false, 1),
        ];
        if let Some(lena) = bookings.iter_mut().find(|booking| booking.id == "b1") {
            lena.email = "lena@example.com".into();
            lena.their_time = "2:00 PM in London".into();
            lena.question = "What would you like to talk about?".into();
            lena.answer = "A new website for our studio, and how long it would take.".into();
            lena.booked_label = "Booked on Wed, Nov 11 at 9:14 AM".into();
        }
        if let Some(daniel) = bookings.iter_mut().find(|booking| booking.id == "b2") {
            daniel.email = "daniel@example.net".into();
            daniel.guests = vec!["mia@example.net".into()];
            daniel.question = "What would you like to talk about?".into();
            daniel.answer = "Your rates for a two-week project.".into();
            daniel.booked_label = "Booked on Thu, Nov 12 at 8:02 AM".into();
        }
        if let Some(karim) = bookings.iter_mut().find(|booking| booking.id == "b5") {
            karim.email = "karim@example.com".into();
            karim.their_time = "3:00 PM in Cairo".into();
            karim.question = "What would you like to talk about?".into();
            karim.answer = "Review of the contract terms in section 4.".into();
            karim.booked_label = "Asked on Thu, Nov 12 at 1:40 PM".into();
        }
        if let Some(priya) = bookings.iter_mut().find(|booking| booking.id == "b3") {
            priya.email = "priya@example.com".into();
            priya.booked_label = "Booked on Mon, Nov 9 at 10:05 AM".into();
        }
        if let Some(mira) = bookings.iter_mut().find(|booking| booking.id == "b4") {
            mira.email = "mira@example.com".into();
            mira.booked_label = "Booked on Wed, Nov 4 at 4:20 PM".into();
        }
        if let Some(aiko) = bookings.iter_mut().find(|booking| booking.id == "b6") {
            aiko.email = "aiko@example.com".into();
            aiko.booked_label = "Booked on Mon, Nov 9 at 2:12 PM".into();
        }
        Self {
            mode: CalendarMode::Week,
            view_day: today,
            selected_day: today,
            sidebar_month_day: today,
            today,
            first_day: FIRST_DAY,
            events,
            selected_event: None,
            overflow_day: None,
            now_minute_override: None,
            scroll_to_now: false,
            scroll_viewport_height: 0.0,
            meeting_link_copied: false,
            draft: None,
            draft_error: None,
            draft_anchor: None,
            calendar_body_rect: [0.0; 4],
            overlay_height: 0.0,
            drag: None,
            bookings,
            selected_booking: Some("b1".into()),
            booking_view: BookingView::Upcoming,
            booking_query: TextEdit::new(""),
            search_query: TextEdit::new(""),
            hidden_calendars: Vec::new(),
            booking_link: demo_booking_link(),
            booking_link_copied: false,
            status: DataStatus::Ready,
            real: false,
            calendars: Vec::new(),
            accounts: Vec::new(),
            next_event_id,
            service: None,
            loaded_epoch: 0,
            loaded_range: (0, 0),
            refresh: std::sync::Arc::new(std::sync::Mutex::new(RefreshState::default())),
            last_error: None,
            last_bookings: String::new(),
        }
    }

    /// Updates the real local date when the day rolls over while the app stays open. A view
    /// that was on the old today follows the new day; a custom date the person picked stays.
    pub fn sync_today(&mut self, today: DayNumber) -> bool {
        if today == self.today {
            return false;
        }
        let old = self.today;
        let followed = self.view_day == old;
        let selected = self.selected_day == old;
        let sidebar = self.sidebar_month_day == old;
        self.today = today;
        if followed {
            self.view_day = today;
        }
        if selected {
            self.selected_day = today;
        }
        if sidebar {
            self.sidebar_month_day = today;
        }
        true
    }

    /// Sets today. In demo data it moves the fixture by the same number of days so tests can
    /// pin the whole calendar to a deterministic date with one call.
    pub fn set_today(&mut self, year: i32, month: i32, day: i32) {
        let target = day_number(year, month, day);
        let delta = target - self.today;
        self.today = target;
        if delta != 0 && !self.real {
            self.view_day += delta;
            self.selected_day += delta;
            self.sidebar_month_day += delta;
            for event in &mut self.events {
                event.day += delta;
            }
            for booking in &mut self.bookings {
                booking.start_day += delta;
            }
        }
    }

    pub fn month_start_for(&self, day: DayNumber) -> DayNumber {
        let date = civil_date(day);
        calendar_month::start_of_week(date.year, date.month, 1, self.first_day)
    }

    pub fn month_start(&self) -> DayNumber {
        self.month_start_for(self.view_day)
    }

    pub fn sidebar_month_start(&self) -> DayNumber {
        self.month_start_for(self.sidebar_month_day)
    }

    pub fn sidebar_month_days(&self) -> [DayNumber; 42] {
        let start = self.sidebar_month_start();
        std::array::from_fn(|i| start + i as i32)
    }

    pub fn week_start(&self) -> DayNumber {
        calendar_month::start_of_week_day(self.view_day, self.first_day)
    }

    pub fn month_days(&self) -> [DayNumber; 42] {
        let start = self.month_start();
        std::array::from_fn(|i| start + i as i32)
    }

    pub fn week_days(&self) -> [DayNumber; 7] {
        let start = self.week_start();
        std::array::from_fn(|i| start + i as i32)
    }

    pub fn header_title(&self) -> String {
        match self.mode {
            CalendarMode::Month | CalendarMode::Week => {
                let date = civil_date(self.view_day);
                format!("{} {}", month_name(date.month), date.year)
            }
            CalendarMode::Day => {
                let date = civil_date(self.view_day);
                format!("{} {}, {}", month_name(date.month), date.day, date.year)
            }
            CalendarMode::Bookings => "Bookings".to_string(),
        }
    }

    pub fn week_label(&self) -> String {
        format!("Week {}", week_number(self.selected_day))
    }

    pub fn matches_search(&self, event: &Event) -> bool {
        let needle = self.search_query.text.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        event.title.to_lowercase().contains(&needle)
            || event.location.to_lowercase().contains(&needle)
            || event.calendar.to_lowercase().contains(&needle)
    }

    pub fn calendar_name_for_tone(tone: usize) -> &'static str {
        match tone {
            1 | 4 | 7 => "Gmail",
            2 | 5 | 8 => "Fastmail",
            _ => "Work",
        }
    }

    pub fn is_calendar_hidden(&self, name: &str) -> bool {
        self.hidden_calendars.iter().any(|hidden| hidden == name)
    }

    pub fn toggle_calendar(&mut self, name: &str) {
        if let Some(pos) = self.hidden_calendars.iter().position(|hidden| hidden == name) {
            self.hidden_calendars.remove(pos);
        } else {
            self.hidden_calendars.push(name.to_string());
        }
    }

    pub fn matches_visible(&self, event: &Event) -> bool {
        !self.event_calendar_hidden(event) && self.matches_search(event)
    }

    pub(crate) fn event_calendar_hidden(&self, event: &Event) -> bool {
        if !event.calendar_key.is_empty() {
            self.is_calendar_hidden(&event.calendar_key)
        } else {
            self.is_calendar_hidden(Self::calendar_name_for_tone(event.color_tone))
        }
    }

    pub fn copy_booking_link(&mut self) {
        if self.real {
            self.real_refresh_booking_link();
            self.booking_link_copied = !self.booking_link.is_empty();
        } else {
            self.booking_link_copied = true;
        }
    }

    pub fn step_month(&mut self, direction: i32) {
        let date = civil_date(self.view_day);
        let next = step_date("month", date.year, date.month, date.day, direction);
        if let Some(day) = parse_iso(&next) {
            self.view_day = day;
            self.selected_day = day;
            self.sidebar_month_day = day;
            self.overflow_day = None;
            self.scroll_to_now = false;
        }
    }

    pub fn step_sidebar_month(&mut self, direction: i32) {
        let date = civil_date(self.sidebar_month_day);
        let next = step_date("month", date.year, date.month, date.day, direction);
        if let Some(day) = parse_iso(&next) {
            self.sidebar_month_day = day;
        }
    }

    pub fn set_now_minute(&mut self, minute: i32) {
        self.now_minute_override = Some(minute.clamp(0, 23 * 60 + 59));
    }

    pub fn clear_now_minute(&mut self) {
        self.now_minute_override = None;
    }

    pub fn now_minute(&self) -> i32 {
        if let Some(minute) = self.now_minute_override {
            return minute.clamp(0, 23 * 60 + 59);
        }
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        let time = rune::LocalTime::at(millis);
        time.hour as i32 * 60 + time.minute as i32
    }

    pub fn set_mode(&mut self, mode: CalendarMode) {
        self.mode = mode;
        self.overflow_day = None;
        self.scroll_to_now = false;
        if mode == CalendarMode::Bookings {
            self.ensure_booking_selection();
        }
    }

    pub fn step(&mut self, direction: i32) {
        let mode = match self.mode {
            CalendarMode::Month => "month",
            CalendarMode::Week => "week",
            CalendarMode::Day => "day",
            CalendarMode::Bookings => return,
        };
        let date = civil_date(self.view_day);
        let next = step_date(mode, date.year, date.month, date.day, direction);
        if let Some(day) = parse_iso(&next) {
            self.view_day = day;
            self.selected_day = day;
            self.sidebar_month_day = day;
            self.overflow_day = None;
            self.scroll_to_now = false;
        }
    }

    pub fn go_today(&mut self) {
        self.view_day = self.today;
        self.selected_day = self.today;
        self.sidebar_month_day = self.today;
        self.overflow_day = None;
        self.scroll_to_now = matches!(self.mode, CalendarMode::Week | CalendarMode::Day);
    }

    /// The week/day scroll viewport reports its laid-out height for viewport-relative scrolling.
    pub fn set_scroll_viewport_height(&mut self, height: f32) {
        if height.is_finite() {
            self.scroll_viewport_height = height.max(0.0);
        }
    }

    /// Consumes a pending Today scroll for the week or day view: the now line key and the
    /// distance from the viewport's top (a third of the grid height, as in CalendarWeekPage.qml).
    pub fn take_scroll_to_now(&mut self) -> Option<(&'static str, f32)> {
        if !self.scroll_to_now {
            return None;
        }
        self.scroll_to_now = false;
        let at = now_line_scroll_top(self.scroll_viewport_height);
        match self.mode {
            CalendarMode::Week => Some(("week-now-line", at)),
            CalendarMode::Day => Some(("day-now-line", at)),
            _ => None,
        }
    }

    pub fn select_day(&mut self, day: DayNumber) {
        self.selected_day = day;
        self.view_day = day;
        self.sidebar_month_day = day;
        self.overflow_day = None;
        self.scroll_to_now = false;
    }

    /// Event lanes for a week starting at `week_start`: all-day first, then start minute, then
    /// title, per day. Uses `mailbox_app_core::calendar_month::days_of`.
    pub fn week_lanes(&self, week_start: DayNumber) -> [Vec<usize>; 7] {
        let rows: Vec<MonthEvent> = self
            .events
            .iter()
            .enumerate()
            .map(|(index, event)| MonthEvent {
                index,
                day: event.day - week_start,
                span: if event.all_day { event.span.max(1) } else { 1 },
                all_day: event.all_day,
                start_minute: event.start_minute as f64,
                title: event.title.clone(),
            })
            .collect();
        calendar_month::days_of(&rows, 0)
    }

    pub fn day_lanes(&self, day: DayNumber) -> Vec<usize> {
        let mut list: Vec<usize> = self
            .events
            .iter()
            .enumerate()
            .filter(|(_, event)| {
                if event.all_day {
                    day >= event.day && day < event.day + event.span.max(1)
                } else {
                    event.day == day
                }
            })
            .map(|(index, _)| index)
            .collect();
        list.sort_by(|&a, &b| {
            let left = &self.events[a];
            let right = &self.events[b];
            (!left.all_day)
                .cmp(&(!right.all_day))
                .then_with(|| left.start_minute.cmp(&right.start_minute))
                .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
                .then_with(|| left.id.cmp(&right.id))
        });
        list
    }

    pub fn events_for_day(&self, day: DayNumber) -> Vec<&Event> {
        let mut list: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| {
                if event.all_day {
                    day >= event.day && day < event.day + event.span.max(1)
                } else {
                    event.day == day
                }
            })
            .collect();
        list.sort_by(|a, b| {
            (!a.all_day)
                .cmp(&(!b.all_day))
                .then_with(|| a.start_minute.cmp(&b.start_minute))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        list
    }

    pub fn select_event(&mut self, id: &str) -> bool {
        let Some(event) = self.events.iter().find(|event| event.id == id) else {
            return false;
        };
        self.selected_event = Some(id.to_string());
        self.overflow_day = None;
        self.meeting_link_copied = false;
        self.selected_day = event.day;
        self.view_day = event.day;
        self.sidebar_month_day = event.day;
        true
    }

    pub fn open_overflow(&mut self, day: DayNumber) {
        self.overflow_day = Some(day);
    }

    pub fn close_overflow(&mut self) {
        self.overflow_day = None;
    }

    pub fn select_overflow_event(&mut self, id: &str) -> bool {
        self.overflow_day = None;
        self.select_event(id)
    }

    pub fn clear_selection(&mut self) {
        self.selected_event = None;
        self.overflow_day = None;
        self.meeting_link_copied = false;
        self.draft = None;
        self.draft_error = None;
        self.draft_anchor = None;
        self.overlay_height = 0.0;
    }

    pub fn draft_mut(&mut self) -> &mut EventDraft {
        if self.draft.is_none() {
            self.draft = Some(EventDraft::quick(self.selected_day));
        }
        self.draft.as_mut().expect("draft exists")
    }

    pub fn open_quick_create(&mut self, day: DayNumber) {
        self.draft = Some(EventDraft::quick(day));
        self.draft_error = None;
        self.draft_anchor = None;
        self.overlay_height = 0.0;
        self.selected_event = None;
        self.overflow_day = None;
        self.meeting_link_copied = false;
        self.selected_day = day;
        self.view_day = day;
        self.sidebar_month_day = day;
    }

    pub fn open_quick_create_with_anchor(&mut self, day: DayNumber, anchor: Option<(f32, f32)>) {
        self.open_quick_create(day);
        self.draft_anchor = anchor;
    }

    pub fn open_quick_create_at(&mut self, day: DayNumber, start_minute: i32) {
        self.open_quick_create(day);
        if let Some(draft) = self.draft.as_mut() {
            let start = start_minute.clamp(0, 23 * 60);
            draft.all_day = false;
            draft.start_minute = start;
            draft.end_minute = (start + 60).min(24 * 60);
        }
    }

    pub fn open_quick_create_at_with_anchor(
        &mut self,
        day: DayNumber,
        start_minute: i32,
        anchor: Option<(f32, f32)>,
    ) {
        self.open_quick_create_at(day, start_minute);
        self.draft_anchor = anchor;
    }

    /// Records the laid-out main calendar body, in window points.
    pub fn set_calendar_body_rect(&mut self, rect: [f32; 4]) {
        if rect.iter().all(|v| v.is_finite())
            && self
                .calendar_body_rect
                .iter()
                .zip(rect)
                .any(|(old, new)| (old - new).abs() > 0.01)
        {
            self.calendar_body_rect = rect;
        }
    }

    /// Records the floating card height so placement can keep it inside the body.
    pub fn set_overlay_height(&mut self, height: f32) {
        if height.is_finite() && height > 0.0 && (self.overlay_height - height).abs() > 0.5 {
            self.overlay_height = height;
        }
    }

    /// The card's pin offset inside the calendar body. `None` keeps the fallback bottom-right
    /// placement for non-pointer opens and event details.
    pub fn draft_overlay_pin(&self) -> Option<(f32, f32)> {
        let anchor = self.draft_anchor?;
        let [x, y, w, h] = self.calendar_body_rect;
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        let inset = 8.0;
        let gap = 12.0;
        let width = crate::calendar::types::DETAIL_WIDTH.min((w - inset * 2.0).max(120.0));
        let height = if self.overlay_height > 0.0 {
            self.overlay_height
        } else {
            420.0
        };
        let anchor_x = anchor.0 - x;
        let anchor_y = anchor.1 - y;
        let max_x = (w - width - inset).max(inset);
        let max_y = (h - height - inset).max(inset);
        let right = anchor_x + gap;
        let left = anchor_x - width - gap;
        let left_of_anchor = right > max_x && (left >= inset || anchor_x > w / 2.0);
        let card_x = if left_of_anchor { left } else { right }.clamp(inset, max_x);
        let card_y = anchor_y.clamp(inset, max_y);
        Some((card_x, card_y))
    }

    pub fn open_editor(&mut self, id: &str) -> bool {
        let Some(event) = self.events.iter().find(|event| event.id == id).cloned() else {
            return false;
        };
        self.draft = Some(EventDraft::from_event(&event));
        self.draft_error = None;
        self.draft_anchor = None;
        self.overlay_height = 0.0;
        self.selected_event = Some(id.to_string());
        self.overflow_day = None;
        self.meeting_link_copied = false;
        self.selected_day = event.day;
        self.view_day = event.day;
        self.sidebar_month_day = event.day;
        true
    }

    pub fn cancel_draft(&mut self) {
        self.draft = None;
        self.draft_error = None;
        self.draft_anchor = None;
        self.overlay_height = 0.0;
    }

    pub fn toggle_draft_all_day(&mut self) {
        if let Some(draft) = self.draft.as_mut() {
            draft.all_day = !draft.all_day;
            if draft.all_day {
                draft.start_minute = 0;
                draft.end_minute = 1440;
            } else if draft.end_minute - draft.start_minute > 600 {
                draft.start_minute = 600;
                draft.end_minute = 660;
            }
        }
    }

    pub fn set_draft_repeat(&mut self, repeat: RepeatChoice) {
        if let Some(draft) = self.draft.as_mut() {
            draft.repeat = repeat;
        }
    }

    pub fn adjust_draft_time(&mut self, start: bool, delta: i32) {
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        if start {
            draft.start_minute = (draft.start_minute + delta).clamp(0, 1425);
            if draft.end_minute <= draft.start_minute {
                draft.end_minute = (draft.start_minute + 15).min(1440);
            }
        } else {
            draft.end_minute = (draft.end_minute + delta).clamp(15, 1440);
            if draft.end_minute <= draft.start_minute {
                draft.start_minute = (draft.end_minute - 15).max(0);
            }
        }
    }

    pub fn save_draft(&mut self) -> bool {
        let Some(draft) = self.draft.clone() else {
            return false;
        };
        if let Err(message) = validate_draft(&draft) {
            self.draft_error = Some(message.to_string());
            return false;
        }
        if self.real {
            return self.save_draft_real(&draft);
        }
        let title = draft.title.text.trim().to_string();
        let location = draft.location.text.trim().to_string();
        let notes = draft.notes.text.trim().to_string();
        let guests = parse_guests(&draft.guests.text).unwrap_or_default();
        let (start, end) = if draft.all_day {
            (0, 1440)
        } else {
            (draft.start_minute, draft.end_minute)
        };
        let id = if let Some(editing) = draft.editing.clone() {
            let Some(event) = self.events.iter_mut().find(|event| event.id == editing) else {
                self.draft_error = Some("The event is no longer in this calendar.".into());
                return false;
            };
            event.title = title;
            event.location = location;
            event.notes = notes;
            event.guests = guests;
            event.repeat = draft.repeat;
            event.repeats = draft.repeat != RepeatChoice::None;
            event.day = draft.day;
            event.start_minute = start;
            event.end_minute = end;
            event.all_day = draft.all_day;
            event.span = if draft.all_day { event.span.max(1) } else { 1 };
            editing
        } else {
            let id = format!("evt-{}", self.next_event_id);
            self.next_event_id += 1;
            self.events.push(Event {
                id: id.clone(),
                title,
                location,
                notes,
                guests,
                repeat: draft.repeat,
                repeats: draft.repeat != RepeatChoice::None,
                editable: true,
                meeting_url: String::new(),
                calendar: "Work".into(),
                account_name: String::new(),
                calendar_key: String::new(),
                source_id: 0,
                color_tone: 1,
                day: draft.day,
                start_minute: start,
                end_minute: end,
                all_day: draft.all_day,
                span: 1,
            });
            id
        };
        self.selected_event = Some(id);
        self.meeting_link_copied = false;
        self.selected_day = draft.day;
        self.view_day = draft.day;
        self.sidebar_month_day = draft.day;
        self.draft = None;
        self.draft_error = None;
        true
    }

    pub fn begin_event_drag(
        &mut self,
        event_id: &str,
        mode: DragMode,
        column: usize,
        days: &[DayNumber],
        day_width: f32,
    ) -> bool {
        let Some(event) = self.events.iter().find(|event| event.id == event_id) else {
            return false;
        };
        if event.all_day || days.is_empty() || !event_can_move(event) {
            return false;
        }
        let column = column.min(days.len() - 1);
        self.drag = Some(EventDrag {
            event_id: event_id.to_string(),
            mode,
            origin_day: event.day,
            origin_start: event.start_minute,
            origin_end: event.end_minute,
            day: event.day,
            start_minute: event.start_minute,
            end_minute: event.end_minute,
            origin_column: column,
            days: days.to_vec(),
            day_width: if day_width.is_finite() && day_width > 0.0 {
                day_width
            } else {
                1.0
            },
        });
        true
    }

    pub fn update_event_drag(&mut self, dx: f32, dy: f32) -> bool {
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        let (day, start, end) = drag_preview(
            drag.origin_day,
            drag.origin_start,
            drag.origin_end,
            drag.mode,
            dx,
            dy,
            drag.origin_column,
            &drag.days,
            drag.day_width,
        );
        let changed = day != drag.day || start != drag.start_minute || end != drag.end_minute;
        drag.day = day;
        drag.start_minute = start;
        drag.end_minute = end;
        changed
    }

    pub fn cancel_event_drag(&mut self) {
        self.drag = None;
    }

    /// Commits the live drag preview on release. A drag that did not move is ignored.
    pub fn finish_event_drag(&mut self) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        if !drag.changed() {
            return false;
        }
        if self.real {
            return self.apply_event_drag_real(&drag);
        }
        let Some(event) = self.events.iter_mut().find(|event| event.id == drag.event_id) else {
            return false;
        };
        event.day = drag.day;
        event.start_minute = drag.start_minute;
        event.end_minute = drag.end_minute;
        event.span = 1;
        true
    }

    pub fn delete_event(&mut self, id: &str) -> bool {
        if self.real {
            return self.delete_event_real(id);
        }
        let before = self.events.len();
        self.events.retain(|event| event.id != id);
        if self.events.len() == before {
            return false;
        }
        if self.selected_event.as_deref() == Some(id) {
            self.selected_event = None;
            self.meeting_link_copied = false;
        }
        if self.draft.as_ref().and_then(|d| d.editing.as_deref()) == Some(id) {
            self.cancel_draft();
        }
        true
    }

    pub fn create_meeting_link(&mut self, id: &str) -> bool {
        if self.real {
            if !self.create_meeting_link_real(id) {
                return false;
            }
            return self
                .events
                .iter()
                .find(|event| event.id == id)
                .is_some_and(|event| !event.meeting_url.is_empty());
        }
        let Some(event) = self.events.iter_mut().find(|event| event.id == id) else {
            return false;
        };
        if !event.meeting_url.is_empty() {
            return false;
        }
        event.meeting_url = format!("https://meet.example/{id}");
        self.meeting_link_copied = false;
        true
    }

    pub fn copy_meeting_link(&mut self, id: &str) -> bool {
        let Some(event) = self.events.iter().find(|event| event.id == id) else {
            return false;
        };
        if event.meeting_url.is_empty() {
            return false;
        }
        self.meeting_link_copied = true;
        true
    }

    pub fn set_status(&mut self, status: DataStatus) {
        self.status = status;
        if self.real && status == DataStatus::Ready {
            self.retry();
        }
    }

    pub fn retry(&mut self) {
        self.status = DataStatus::Ready;
        if self.real {
            self.retry_real();
        }
    }

    pub fn visible_bookings(&self) -> Vec<&Booking> {
        let needle = self.booking_query.text.trim().to_lowercase();
        let mut list: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|booking| booking_visible(booking, self.booking_view, self.today))
            .filter(|booking| {
                needle.is_empty()
                    || format!(
                        "{} {} {} {}",
                        booking.name, booking.email, booking.event_type, booking.location
                    )
                    .to_lowercase()
                    .contains(&needle)
            })
            .collect();
        list.sort_by(|a, b| {
            (a.start_day, a.start_minute, &a.name).cmp(&(b.start_day, b.start_minute, &b.name))
        });
        list
    }

    pub fn group_bookings(&self) -> Vec<BookingGroup> {
        let today_iso = iso_date(self.today);
        let mut groups: Vec<BookingGroup> = Vec::new();
        let mut last_day: Option<DayNumber> = None;
        for booking in self.visible_bookings() {
            if last_day != Some(booking.start_day) {
                let title = day_group_title(booking.start_day, &today_iso);
                groups.push(BookingGroup {
                    title,
                    ids: Vec::new(),
                });
                last_day = Some(booking.start_day);
            }
            if let Some(group) = groups.last_mut() {
                group.ids.push(booking.id.clone());
            }
        }
        groups
    }

    pub fn selected_booking(&self) -> Option<&Booking> {
        let id = self.selected_booking.as_deref()?;
        self.bookings.iter().find(|booking| booking.id == id)
    }

    pub fn set_booking_view(&mut self, view: BookingView) {
        self.booking_view = view;
        self.ensure_booking_selection();
    }

    pub fn set_booking_query(&mut self, query: &str) {
        self.booking_query = TextEdit::new(query);
        self.ensure_booking_selection();
    }

    pub fn select_booking(&mut self, id: &str) {
        if self.bookings.iter().any(|booking| booking.id == id) {
            self.selected_booking = Some(id.to_string());
        }
    }

    pub fn ensure_booking_selection(&mut self) {
        let ids: Vec<String> = self
            .visible_bookings()
            .into_iter()
            .map(|booking| booking.id.clone())
            .collect();
        if self
            .selected_booking
            .as_ref()
            .is_some_and(|selected| ids.iter().any(|id| id == selected))
        {
            return;
        }
        self.selected_booking = ids.first().cloned();
    }

    pub fn move_booking_selection(&mut self, delta: i32) {
        let ids: Vec<String> = self
            .visible_bookings()
            .into_iter()
            .map(|booking| booking.id.clone())
            .collect();
        if ids.is_empty() {
            self.selected_booking = None;
            return;
        }
        let current = self
            .selected_booking
            .as_ref()
            .and_then(|selected| ids.iter().position(|id| id == selected))
            .map(|index| index as i32)
            .unwrap_or(0);
        let next = (current + delta).clamp(0, ids.len() as i32 - 1) as usize;
        self.selected_booking = Some(ids[next].clone());
    }

    pub fn cycle_booking_view(&mut self, direction: i32) {
        let current = BookingView::ALL
            .iter()
            .position(|view| *view == self.booking_view)
            .unwrap_or(0) as i32;
        let next = (current + direction).rem_euclid(BookingView::ALL.len() as i32) as usize;
        self.set_booking_view(BookingView::ALL[next]);
    }

    pub fn booking_action(&mut self, action: BookingAction) -> bool {
        let Some(id) = self.selected_booking.clone() else {
            return false;
        };
        if self.real {
            return self.booking_action_real(&id, action);
        }
        let changed = match action {
            BookingAction::Accept => self
                .bookings
                .iter_mut()
                .find(|booking| booking.id == id)
                .is_some_and(|booking| {
                    if booking.status == BookingStatus::Pending {
                        booking.status = BookingStatus::Confirmed;
                        true
                    } else {
                        false
                    }
                }),
            BookingAction::Decline => self
                .bookings
                .iter_mut()
                .find(|booking| booking.id == id)
                .is_some_and(|booking| {
                    if booking.status == BookingStatus::Pending {
                        booking.status = BookingStatus::Declined;
                        true
                    } else {
                        false
                    }
                }),
            BookingAction::Cancel => {
                let plan = booking_ui::dispatch(
                    "action.confirmPlan",
                    &format!(
                        r#"{{"mode":"cancel","bookingId":"{id}","picked":"","message":"","busy":false}}"#
                    ),
                );
                if !plan.contains(r#""run":true"#) {
                    return false;
                }
                self.bookings
                    .iter_mut()
                    .find(|booking| booking.id == id)
                    .is_some_and(|booking| {
                        if matches!(booking.status, BookingStatus::Pending | BookingStatus::Confirmed) {
                            booking.status = BookingStatus::Canceled;
                            booking.canceled_by_host = true;
                            true
                        } else {
                            false
                        }
                    })
            }
        };
        if changed {
            self.ensure_booking_selection();
        }
        changed
    }

    /// Keyboard navigation for the root screen. Returns true when the key is consumed.
    pub fn handle_key(&mut self, event: &KeyEvent) -> bool {
        if event.mods.cmd || event.mods.ctrl || event.mods.alt {
            return false;
        }
        if self.draft.is_some() {
            if event.key == Key::Escape {
                self.cancel_draft();
                return true;
            }
            return false;
        }
        if self.overflow_day.is_some() && event.key == Key::Escape {
            self.close_overflow();
            return true;
        }
        let bookings = self.mode == CalendarMode::Bookings;
        match &event.key {
            Key::Left if bookings => {
                self.cycle_booking_view(-1);
                true
            }
            Key::Left => {
                self.select_day(self.selected_day - 1);
                true
            }
            Key::Right if bookings => {
                self.cycle_booking_view(1);
                true
            }
            Key::Right => {
                self.select_day(self.selected_day + 1);
                true
            }
            Key::Up if bookings => {
                self.move_booking_selection(-1);
                true
            }
            Key::Up => {
                self.select_day(self.selected_day - 7);
                true
            }
            Key::Down if bookings => {
                self.move_booking_selection(1);
                true
            }
            Key::Down => {
                self.select_day(self.selected_day + 7);
                true
            }
            Key::Home => {
                if bookings {
                    return false;
                }
                let start = calendar_month::start_of_week_day(self.selected_day, self.first_day);
                self.select_day(start);
                true
            }
            Key::End => {
                if bookings {
                    return false;
                }
                let start = calendar_month::start_of_week_day(self.selected_day, self.first_day);
                self.select_day(start + 6);
                true
            }
            Key::PageUp => {
                if bookings {
                    return false;
                }
                self.step(-1);
                true
            }
            Key::PageDown => {
                if bookings {
                    return false;
                }
                self.step(1);
                true
            }
            Key::Enter if !bookings => {
                if let Some(id) = self.selected_event.clone() {
                    self.open_editor(&id)
                } else {
                    self.open_quick_create(self.selected_day);
                    true
                }
            }
            Key::Escape => {
                if self.selected_event.is_some() {
                    self.selected_event = None;
                    self.meeting_link_copied = false;
                    true
                } else {
                    false
                }
            }
            Key::Delete if !bookings => {
                if let Some(id) = self.selected_event.clone() {
                    self.delete_event(&id)
                } else {
                    false
                }
            }
            Key::Text(key) => match key.as_str() {
                "1" | "m" => {
                    self.set_mode(CalendarMode::Month);
                    true
                }
                "2" | "w" => {
                    self.set_mode(CalendarMode::Week);
                    true
                }
                "3" | "b" => {
                    self.set_mode(CalendarMode::Bookings);
                    true
                }
                "4" | "d" => {
                    self.set_mode(CalendarMode::Day);
                    true
                }
                "t" => {
                    self.go_today();
                    true
                }
                "n" if !bookings => {
                    self.open_quick_create(self.selected_day);
                    true
                }
                "e" if !bookings => {
                    if let Some(id) = self.selected_event.clone() {
                        self.open_editor(&id)
                    } else {
                        false
                    }
                }
                "[" if !bookings => {
                    self.step(-1);
                    true
                }
                "]" if !bookings => {
                    self.step(1);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}
