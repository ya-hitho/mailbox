//! Booking flow state and rules, driven by `mailbox_app_core::booking_ui::dispatch`.

use std::collections::BTreeMap;

use mailbox_app_core::service::Service;
use rune::{Key, KeyEvent, TextEdit};

use super::json::Json;

pub const BOOKING_BASE_URL: &str = "https://mailbox.example/book";
pub const SHARE_MAX_TIMES: i64 = 6;
pub const WEEKDAY_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub const WEEK_ORDER: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];
pub const ZONE_OPTIONS: [&str; 3] = ["Europe/Berlin", "UTC", "America/New_York"];

fn dispatch(op: &str, args: &Json) -> Json {
    Json::parse(&mailbox_app_core::booking_ui::dispatch(op, &args.dump()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupStep {
    Link,
    Calendars,
    Hours,
    EventTypes,
    Share,
}

impl SetupStep {
    pub const ALL: [SetupStep; 5] = [
        SetupStep::Link,
        SetupStep::Calendars,
        SetupStep::Hours,
        SetupStep::EventTypes,
        SetupStep::Share,
    ];

    pub const SETUP: [SetupStep; 3] = [
        SetupStep::Link,
        SetupStep::Calendars,
        SetupStep::Hours,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Link => 0,
            Self::Calendars => 1,
            Self::Hours => 2,
            Self::EventTypes => 3,
            Self::Share => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Link => "Your link",
            Self::Calendars => "Calendars",
            Self::Hours => "Hours",
            Self::EventTypes => "Event types",
            Self::Share => "Share times",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Link => "Choose your link",
            Self::Calendars => "Choose the calendars to check",
            Self::Hours => "Set your hours",
            Self::EventTypes => "Event types",
            Self::Share => "Share times",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::Link => "People open your link to book a time with you.",
            Self::Calendars => "Mailbox never offers a time when one of these calendars is busy.",
            Self::Hours => "When people can book you. Mailbox used weekdays, 9 AM to 5 PM.",
            Self::EventTypes => "Types of meeting people can book on your page.",
            Self::Share => "Offer a few times in a message. Each one books that time at once.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlugState {
    Free,
    Taken,
    Pending,
    Wait,
    Offline,
    Short,
    Invalid,
}

impl SlugState {
    pub fn from_core(value: &str) -> Self {
        match value {
            "free" => Self::Free,
            "taken" => Self::Taken,
            "pending" => Self::Pending,
            "wait" => Self::Wait,
            "offline" => Self::Offline,
            "short" => Self::Short,
            "invalid" => Self::Invalid,
            _ => Self::Pending,
        }
    }

    pub const fn as_core(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Taken => "taken",
            Self::Pending => "pending",
            Self::Wait => "wait",
            Self::Offline => "offline",
            Self::Short => "short",
            Self::Invalid => "invalid",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Taken => "Taken",
            Self::Pending | Self::Wait => "Checking",
            Self::Offline => "Not checked",
            Self::Short => "Too short",
            Self::Invalid => "Invalid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowStatus {
    Loading,
    Ready,
    Empty,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTab {
    Basics,
    When,
    Limits,
    Questions,
    Notify,
    Advanced,
}

impl EditorTab {
    pub const ALL: [EditorTab; 6] = [
        EditorTab::Basics,
        EditorTab::When,
        EditorTab::Limits,
        EditorTab::Questions,
        EditorTab::Notify,
        EditorTab::Advanced,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Basics => "Basics",
            Self::When => "When",
            Self::Limits => "Limits",
            Self::Questions => "Questions",
            Self::Notify => "Notifications",
            Self::Advanced => "Advanced",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowPage {
    Setup,
    Done,
    Hub,
    Bookings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingView {
    Upcoming,
    Pending,
    Past,
    Canceled,
}

impl BookingView {
    pub const ALL: [BookingView; 4] = [
        BookingView::Upcoming,
        BookingView::Pending,
        BookingView::Past,
        BookingView::Canceled,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Upcoming => "Upcoming",
            Self::Pending => "Needs your OK",
            Self::Past => "Past",
            Self::Canceled => "Canceled",
        }
    }

    pub const fn as_core(self) -> &'static str {
        match self {
            Self::Upcoming => "upcoming",
            Self::Pending => "pending",
            Self::Past => "past",
            Self::Canceled => "canceled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingActionMode {
    View,
    Reschedule,
    Ask,
    Cancel,
}

impl BookingActionMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::View => "",
            Self::Reschedule => "Move this booking",
            Self::Ask => "Ask to pick a new time",
            Self::Cancel => "Cancel this booking",
        }
    }

    pub const fn as_core(self) -> &'static str {
        match self {
            Self::View => "",
            Self::Reschedule => "move",
            Self::Ask => "ask",
            Self::Cancel => "cancel",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingAnswer {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingRow {
    pub id: String,
    pub name: String,
    pub email: String,
    pub event_type_id: String,
    pub event_type_title: String,
    pub start: String,
    pub end: String,
    pub status: String,
    pub location: String,
    pub guests: Vec<String>,
    pub answers: Vec<BookingAnswer>,
    pub host_note: String,
    pub no_show: bool,
    pub timezone: String,
    pub created_at: String,
    pub canceled_by: Option<String>,
    pub cancel_reason: String,
    pub rescheduled_from: Option<String>,
    pub color: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingMoveDay {
    pub date: String,
    pub slots: Vec<String>,
}

pub struct BookingListState {
    pub view: BookingView,
    pub event_type_filter: String,
    pub search: String,
    pub search_input: TextEdit,
    pub selected_id: String,
    pub export_status: String,
    pub export_preview: String,
}

impl BookingListState {
    fn new() -> Self {
        Self {
            view: BookingView::Upcoming,
            event_type_filter: String::new(),
            search: String::new(),
            search_input: TextEdit::new(""),
            selected_id: String::new(),
            export_status: String::new(),
            export_preview: String::new(),
        }
    }
}

pub struct BookingDetailState {
    pub mode: BookingActionMode,
    pub message_input: TextEdit,
    pub host_note_input: TextEdit,
    pub picked: String,
    pub busy: bool,
    pub confirmation: Option<String>,
    pub error: Option<String>,
    pub pending_action: String,
    pub pending_value: String,
    pub pending_id: String,
}

impl BookingDetailState {
    fn new() -> Self {
        Self {
            mode: BookingActionMode::View,
            message_input: TextEdit::new(""),
            host_note_input: TextEdit::new(""),
            picked: String::new(),
            busy: false,
            confirmation: None,
            error: None,
            pending_action: String::new(),
            pending_value: String::new(),
            pending_id: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreePreviewPiece {
    pub a: i64,
    pub b: i64,
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreePreview {
    pub day: String,
    pub from: i64,
    pub to: i64,
    pub hours_start: i64,
    pub hours_end: i64,
    pub free_minutes: i64,
    pub hour_minutes: i64,
    pub pieces: Vec<FreePreviewPiece>,
}

impl FreePreview {
    pub fn pct(&self, minute: i64) -> f32 {
        let span = (self.to - self.from).max(1) as f32;
        ((minute - self.from) as f32 / span).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoursPicker {
    pub day: usize,
    pub index: usize,
    pub edge: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorStatus {
    Idle,
    Dirty,
    Saved,
    Refused,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingCalendar {
    pub remote_id: String,
    pub name: String,
    pub writable: bool,
    pub primary: bool,
    pub tone: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingAccount {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub tone: usize,
    pub address: String,
    pub calendars: Vec<BookingCalendar>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarChoice {
    pub connection_id: String,
    pub remote_id: String,
    pub name: String,
    pub check_busy: bool,
    pub target: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub timezone: String,
    /// Seven days, index 0 is Sunday; each day has zero or more (start, end) minute ranges.
    pub weekly: Vec<Vec<(i64, i64)>>,
    /// Dates with other hours, keyed by YYYY-MM-DD. Empty ranges mean unavailable.
    pub overrides: BTreeMap<String, Vec<(i64, i64)>>,
}

impl Schedule {
    pub fn demo(timezone: &str) -> Self {
        let weekday = vec![(540, 1020)];
        Self {
            id: "s1".into(),
            name: "Work hours".into(),
            timezone: timezone.to_string(),
            weekly: vec![
                Vec::new(),
                weekday.clone(),
                weekday.clone(),
                weekday.clone(),
                weekday.clone(),
                weekday,
                Vec::new(),
            ],
            overrides: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionRow {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderRow {
    pub before: i64,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventTypeRow {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub active: bool,
    pub secret: bool,
    pub duration: i64,
    pub durations: Vec<i64>,
    pub locations: Vec<String>,
    pub questions: Vec<QuestionRow>,
    pub reminders: Vec<ReminderRow>,
    pub color: usize,
    pub schedule_id: String,
    pub increment: i64,
    pub horizon_days: Option<i64>,
    pub min_notice: i64,
    pub buffer_before: i64,
    pub buffer_after: i64,
    pub max_per_day: Option<i64>,
    pub max_per_week: Option<i64>,
    pub allow_guests: bool,
    pub max_guests: i64,
    pub requires_approval: bool,
    pub allow_invitee_cancel: bool,
    pub allow_invitee_reschedule: bool,
    pub change_notice: i64,
    pub redirect_url: Option<String>,
    pub confirmation_note: String,
    pub notify_host: bool,
}

pub struct EventTypeEditor {
    pub draft_json: String,
    pub original_json: String,
    pub saved: bool,
    pub title_input: TextEdit,
    pub slug_input: TextEdit,
    pub description_input: TextEdit,
    pub question_input: TextEdit,
    pub question_kind: String,
    pub question_required: bool,
    pub question_edit_index: Option<usize>,
    pub redirect_input: TextEdit,
    pub confirmation_note_input: TextEdit,
    pub confirmation_email_input: TextEdit,
    pub reminder_email_input: TextEdit,
    pub cancel_email_input: TextEdit,
    pub tab: EditorTab,
    pub slug_error: String,
    pub message: Option<String>,
    pub status: EditorStatus,
    pub suggestions: Vec<String>,
    pub next_question_id: usize,
}

impl EventTypeEditor {
    fn new(draft: &Json, original: &Json, saved: bool) -> Self {
        let title = draft.get("title").as_str().unwrap_or("").to_string();
        let slug = draft.get("slug").as_str().unwrap_or("").to_string();
        let description = draft.get("description").as_str().unwrap_or("").to_string();
        let config = draft.get("config");
        let emails = config.get("emails");
        let redirect = config.get("redirectUrl").as_str().unwrap_or("").to_string();
        let note = config
            .get("confirmationNote")
            .as_str()
            .unwrap_or("")
            .to_string();
        Self {
            draft_json: draft.dump(),
            original_json: original.dump(),
            saved,
            title_input: TextEdit::new(title),
            slug_input: TextEdit::new(slug),
            description_input: TextEdit::new(description),
            question_input: TextEdit::new(""),
            question_kind: "line".into(),
            question_required: false,
            question_edit_index: None,
            redirect_input: TextEdit::new(redirect),
            confirmation_note_input: TextEdit::new(note),
            confirmation_email_input: TextEdit::new(
                emails.get("confirmation").as_str().unwrap_or(""),
            ),
            reminder_email_input: TextEdit::new(emails.get("reminder").as_str().unwrap_or("")),
            cancel_email_input: TextEdit::new(emails.get("cancel").as_str().unwrap_or("")),
            tab: EditorTab::Basics,
            slug_error: String::new(),
            message: None,
            status: EditorStatus::Idle,
            suggestions: Vec::new(),
            next_question_id: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareSlot {
    pub start: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareDay {
    pub date: String,
    pub slots: Vec<ShareSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareRow {
    pub start: String,
    pub label: String,
    pub link: String,
}

pub struct ShareState {
    pub open: bool,
    pub event_type_id: String,
    pub first_day: String,
    pub days: Vec<ShareDay>,
    pub picked: Vec<String>,
    pub status: FlowStatus,
    pub error: String,
    pub copied: bool,
    pub inserted: bool,
    pub text: TextEdit,
    pub block_start: i64,
    pub block_length: i64,
}

impl ShareState {
    fn new() -> Self {
        Self {
            open: false,
            event_type_id: String::new(),
            first_day: String::new(),
            days: Vec::new(),
            picked: Vec::new(),
            status: FlowStatus::Loading,
            error: String::new(),
            copied: false,
            inserted: false,
            text: TextEdit::new(""),
            block_start: 0,
            block_length: 0,
        }
    }
}

pub struct BookingFlowState {
    pub demo: bool,
    pub page: FlowPage,
    pub step: SetupStep,
    pub name: String,
    pub name_input: TextEdit,
    pub slug: String,
    pub slug_input: TextEdit,
    pub slug_state: SlugState,
    pub slug_error: String,
    pub slug_suggestions: Vec<String>,
    pub offline: bool,
    pub turning: bool,
    pub turned_on: bool,
    pub stopped: bool,
    pub turn_step: i64,
    pub turn_error: String,
    pub finished_later: bool,
    pub notice: String,
    pub error: Option<String>,
    pub event_types_json: String,
    pub editor: Option<EventTypeEditor>,
    pub schedule: Schedule,
    pub schedules: Vec<Schedule>,
    pub hours_picker: Option<HoursPicker>,
    pub override_date_input: TextEdit,
    pub computer_zone: String,
    pub zone_minutes: i32,
    pub accounts: Vec<BookingAccount>,
    pub calendars: Vec<CalendarChoice>,
    pub share: ShareState,
    pub link_copied: bool,
    pub bookings: Vec<BookingRow>,
    pub booking_list: BookingListState,
    pub booking_detail: BookingDetailState,
    pub base_url: String,
    pub setup_email: String,
    pub(crate) service: Option<&'static Service>,
    pub(crate) refusals: Option<
        tokio::sync::broadcast::Receiver<(
            String,
            mailbox_app_core::service::booking::Refusal,
        )>,
    >,
    pub(crate) last_snapshot: String,
    pub(crate) last_poll: Option<std::time::Instant>,
}

impl BookingFlowState {
    pub fn demo() -> Self {
        let computer_zone = "Europe/Berlin".to_string();
        let accounts = demo_accounts();
        let calendars = demo_choices(&accounts);
        let schedule = Schedule::demo(&computer_zone);
        let mut focus = schedule.clone();
        focus.id = "s2".into();
        focus.name = "Focus hours".into();
        focus.weekly[1] = vec![(600, 900)];
        focus.weekly[3] = vec![(600, 900)];
        focus.weekly[5] = vec![(600, 900)];
        let schedules = vec![schedule.clone(), focus];
        let mut booking_list = BookingListState::new();
        let bookings = demo_bookings();
        if let Some(first) = bookings.first() {
            booking_list.selected_id = first.id.clone();
        }
        let mut booking_detail = BookingDetailState::new();
        if let Some(first) = bookings.first() {
            booking_detail.host_note_input = TextEdit::new(first.host_note.clone());
        }
        let mut state = Self {
            demo: true,
            page: FlowPage::Setup,
            step: SetupStep::Link,
            name: "Sam Rivera".into(),
            name_input: TextEdit::new("Sam Rivera"),
            slug: "sam-rivera".into(),
            slug_input: TextEdit::new("sam-rivera"),
            slug_state: SlugState::Free,
            slug_error: String::new(),
            slug_suggestions: Vec::new(),
            offline: false,
            turning: false,
            turned_on: false,
            stopped: false,
            turn_step: 1,
            turn_error: String::new(),
            finished_later: false,
            notice: String::new(),
            error: None,
            event_types_json: demo_event_types_json(),
            editor: None,
            schedule,
            schedules,
            hours_picker: None,
            override_date_input: TextEdit::new("2026-12-25"),
            computer_zone,
            zone_minutes: 60,
            accounts,
            calendars,
            share: ShareState::new(),
            link_copied: false,
            bookings,
            booking_list,
            booking_detail,
            base_url: BOOKING_BASE_URL.into(),
            setup_email: String::new(),
            service: None,
            refusals: None,
            last_snapshot: String::new(),
            last_poll: None,
        };
        let weekly = weekly_to_json(&state.schedule.weekly);
        let first = dispatch(
            "free.firstDay",
            &Json::object([
                ("today", Json::str("2026-12-29")),
                ("weekly", weekly),
            ]),
        );
        state.share.first_day = first.as_str().unwrap_or("2026-12-29").to_string();
        let default_type = state.default_share_event_type();
        state.share.event_type_id = default_type;
        state.load_demo_share_days();
        state
    }

    pub fn reset_share(&mut self) {
        self.share = ShareState::new();
        self.share.first_day = self.share_first_day();
    }

    // ---- Setup wizard ---------------------------------------------------------------

    pub fn select_step(&mut self, step: SetupStep) {
        if !self.turning {
            self.page = FlowPage::Setup;
            self.step = step;
            self.error = None;
        }
    }

    pub fn open_hub(&mut self) {
        self.page = FlowPage::Hub;
        self.error = None;
    }

    pub fn open_done(&mut self) {
        self.page = FlowPage::Done;
        self.error = None;
    }

    pub fn open_setup(&mut self) {
        self.page = FlowPage::Setup;
        self.error = None;
    }

    pub fn open_hub_event_types(&mut self) {
        self.page = FlowPage::Setup;
        self.step = SetupStep::EventTypes;
        self.error = None;
    }

    pub fn open_hub_share(&mut self) {
        self.page = FlowPage::Setup;
        self.step = SetupStep::Share;
        self.error = None;
    }

    pub fn back_to_hub(&mut self) {
        self.page = FlowPage::Hub;
        self.error = None;
    }

    pub fn turn_off_booking(&mut self) {
        if !self.demo && self.service.is_some() {
            if let Err(text) = self.real_turn_off() {
                self.error = Some(text);
                return;
            }
        }
        self.turned_on = false;
        self.stopped = false;
        self.page = FlowPage::Setup;
        self.step = SetupStep::Link;
        self.notice = "Booking is off.".into();
    }

    pub fn copy_link(&mut self) {
        self.link_copied = true;
    }

    pub fn next_plan_state(&self) -> (bool, String) {
        let core_step = match self.step {
            SetupStep::Link => 1,
            SetupStep::Calendars => 2,
            SetupStep::Hours | SetupStep::Share => 3,
            SetupStep::EventTypes => return (true, String::new()),
        };
        let chosen = choices_to_json(&self.calendars);
        let res = dispatch(
            "setup.nextEnabled",
            &Json::object([
                ("step", Json::num(core_step)),
                ("slugState", Json::str(self.slug_state.as_core())),
                ("chosen", chosen),
                ("offline", Json::Bool(self.offline)),
            ]),
        );
        let enabled = res.get("enabled").as_bool().unwrap_or(false);
        let reason = res.get("reason").as_str().unwrap_or("").to_string();
        (enabled, reason)
    }

    pub fn next_enabled(&self) -> bool {
        self.next_plan_state().0
    }

    pub fn next_reason(&self) -> String {
        self.next_plan_state().1
    }

    pub fn next_reason_message(reason: &str) -> &'static str {
        match reason {
            "slug" => "Pick a free link first",
            "offline" => "Connect to the internet to turn on booking",
            "calendar" => "Turn on at least one calendar",
            _ => "",
        }
    }

    pub fn go_next(&mut self) -> bool {
        if self.turning {
            return false;
        }
        self.page = FlowPage::Setup;
        let (enabled, reason) = self.next_plan_state();
        if !enabled {
            let message = Self::next_reason_message(&reason);
            if !message.is_empty() {
                self.error = Some(message.to_string());
            }
            return false;
        }
        self.error = None;
        match self.step {
            SetupStep::Link => {
                let plan = dispatch(
                    "setup.nextPlan",
                    &Json::object([
                        ("step", Json::num(1)),
                        ("enabled", Json::Bool(enabled)),
                        ("turning", Json::Bool(false)),
                    ]),
                );
                if plan.get("action").as_str() == Some("go") {
                    self.step = SetupStep::Calendars;
                    self.persist_setup_if_real();
                    return true;
                }
                false
            }
            SetupStep::Calendars => {
                let plan = dispatch(
                    "setup.nextPlan",
                    &Json::object([
                        ("step", Json::num(2)),
                        ("enabled", Json::Bool(enabled)),
                        ("turning", Json::Bool(false)),
                    ]),
                );
                if plan.get("action").as_str() == Some("go") {
                    self.step = SetupStep::Hours;
                    self.persist_setup_if_real();
                    return true;
                }
                false
            }
            SetupStep::Hours => {
                self.step = SetupStep::EventTypes;
                self.persist_setup_if_real();
                true
            }
            SetupStep::EventTypes => {
                self.step = SetupStep::Share;
                true
            }
            SetupStep::Share => {
                let plan = dispatch(
                    "setup.nextPlan",
                    &Json::object([
                        ("step", Json::num(3)),
                        ("enabled", Json::Bool(enabled)),
                        ("turning", Json::Bool(false)),
                    ]),
                );
                if plan.get("action").as_str() != Some("turnOn") {
                    return false;
                }
                self.turning = true;
                self.stopped = false;
                self.turn_error.clear();
                self.turn_step = 1;
                if self.demo {
                    self.finish_turn_on();
                } else if self.service.is_some() {
                    match self.real_turn_on() {
                        Ok(()) => self.finish_turn_on(),
                        Err((step, text)) => self.fail_turn_on(step, &text),
                    }
                }
                true
            }
        }
    }

    pub fn go_back(&mut self) -> bool {
        if self.turning {
            return false;
        }
        self.page = FlowPage::Setup;
        self.error = None;
        match self.step {
            SetupStep::Link => {
                let plan = dispatch(
                    "setup.backPlan",
                    &Json::object([
                        ("step", Json::num(1)),
                        ("turning", Json::Bool(false)),
                    ]),
                );
                if plan.get("action").as_str() == Some("finishLater") {
                    self.finished_later = true;
                    self.notice = "Saved on this computer as you go.".into();
                    self.persist_setup_if_real();
                    return true;
                }
                false
            }
            SetupStep::Calendars => {
                let plan = dispatch(
                    "setup.backPlan",
                    &Json::object([
                        ("step", Json::num(2)),
                        ("turning", Json::Bool(false)),
                    ]),
                );
                if plan.get("action").as_str() == Some("go") {
                    self.step = SetupStep::Link;
                    true
                } else {
                    false
                }
            }
            SetupStep::Hours => {
                let plan = dispatch(
                    "setup.backPlan",
                    &Json::object([
                        ("step", Json::num(3)),
                        ("turning", Json::Bool(false)),
                    ]),
                );
                if plan.get("action").as_str() == Some("go") {
                    self.step = SetupStep::Calendars;
                    true
                } else {
                    false
                }
            }
            SetupStep::EventTypes => {
                self.step = SetupStep::Hours;
                true
            }
            SetupStep::Share => {
                self.step = SetupStep::EventTypes;
                true
            }
        }
    }

    pub fn finish_turn_on(&mut self) {
        self.turning = false;
        self.stopped = false;
        self.turned_on = true;
        self.turn_step = 3;
        self.error = None;
        self.page = FlowPage::Done;
        self.link_copied = false;
        self.notice = "Booking is on. Share your link to take bookings.".into();
    }

    pub fn fail_turn_on(&mut self, step: i64, error: &str) {
        self.turning = false;
        self.stopped = true;
        self.turn_step = step.clamp(1, 3);
        self.turn_error = error.to_string();
        self.error = Some(error.to_string());
    }

    pub fn turn_step_state(&self, step: i64) -> String {
        let res = dispatch(
            "setup.turnStepState",
            &Json::object([
                ("n", Json::num(step)),
                ("at", Json::num(self.turn_step)),
                ("stopped", Json::Bool(self.stopped)),
            ]),
        );
        res.as_str().unwrap_or("wait").to_string()
    }

    pub fn footer_note(&self) -> String {
        if self.stopped {
            return "Not on yet. Your choices are saved on this computer.".into();
        }
        if self.turning {
            return String::new();
        }
        if self.offline {
            return "You are offline. You can turn on booking when you are back online.".into();
        }
        if self.step != SetupStep::Share {
            return "Saved on this computer as you go.".into();
        }
        let password: Vec<String> = self
            .accounts
            .iter()
            .filter(|account| account.kind == "caldav")
            .filter(|account| self.calendars.iter().any(|c| c.connection_id == account.id))
            .map(|account| account.name.clone())
            .collect();
        if password.is_empty() {
            "The booking service gets a copy of your calendar access.".into()
        } else {
            format!(
                "The booking service gets a copy of your calendar access. {} passwords are encrypted.",
                join_names(&password)
            )
        }
    }

    // ---- Link and slug --------------------------------------------------------------

    pub fn set_name(&mut self, text: &str) {
        self.name = text.to_string();
        if self.name_input.text != self.name {
            self.name_input.replace_text(self.name.clone());
        }
    }

    pub fn apply_name_input(&mut self) {
        let text = self.name_input.text.clone();
        self.name = text;
        self.persist_setup_if_real();
    }

    pub fn apply_slug_input(&mut self) {
        let raw = self.slug_input.text.clone();
        self.set_slug(&raw);
    }

    pub fn set_slug(&mut self, text: &str) {
        let res = dispatch("slug.clean", &Json::object([("text", Json::str(text))]));
        let cleaned = res.as_str().unwrap_or("").to_string();
        if self.slug_input.text != cleaned {
            self.slug_input.replace_text(cleaned.clone());
        }
        self.slug = cleaned.clone();
        self.check_slug(&cleaned);
        self.persist_setup_if_real();
    }

    pub fn check_slug(&mut self, slug: &str) {
        let res = dispatch(
            "setup.slugStart",
            &Json::object([
                ("slug", Json::str(slug)),
                ("offline", Json::Bool(self.offline)),
            ]),
        );
        self.slug_state = SlugState::from_core(res.get("state").as_str().unwrap_or("short"));
        if self.slug_state != SlugState::Taken {
            self.slug_suggestions.clear();
        }
        if self.slug_state != SlugState::Invalid {
            self.slug_error.clear();
        }
        self.notice.clear();
        if !self.demo
            && self.service.is_some()
            && self.slug_state == SlugState::Pending
        {
            self.real_slug_check();
        }
    }

    pub fn resolve_slug_check(&mut self, free: bool, suggestions: &[String]) {
        let answer = Json::object([
            ("free", Json::Bool(free)),
            (
                "suggestions",
                Json::array(suggestions.iter().map(|s| Json::str(s.clone())).collect()),
            ),
        ]);
        let res = dispatch("setup.slugAnswer", &Json::object([("answer", answer)]));
        self.slug_state = SlugState::from_core(res.get("state").as_str().unwrap_or("taken"));
        self.slug_suggestions = res.get("suggestions").str_array();
        self.slug_error.clear();
    }

    pub fn slug_check_failed(&mut self, field: &str, text: &str) {
        let res = dispatch(
            "setup.slugFailed",
            &Json::object([("field", Json::str(field))]),
        );
        self.slug_state = SlugState::from_core(res.get("state").as_str().unwrap_or("offline"));
        if self.slug_state == SlugState::Invalid {
            self.slug_error = text.to_string();
        }
    }

    pub fn use_slug_suggestion(&mut self, slug: &str) {
        self.slug = slug.to_string();
        self.slug_input.replace_text(slug);
        self.slug_state = SlugState::Free;
        self.slug_suggestions.clear();
        self.slug_error.clear();
    }

    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
        if self.step == SetupStep::Link {
            let slug = self.slug.clone();
            self.check_slug(&slug);
        }
    }

    pub fn slug_hint(&self) -> String {
        match self.slug_state {
            SlugState::Taken => format!("Someone else has {}/{}", self.base_url, self.slug),
            SlugState::Short => "Use at least 3 letters or numbers.".into(),
            SlugState::Offline => {
                "You are offline. Mailbox checks the link when you are back online, before booking turns on.".into()
            }
            SlugState::Invalid => {
                if self.slug_error.is_empty() {
                    "Enter a different link.".into()
                } else {
                    self.slug_error.clone()
                }
            }
            SlugState::Pending | SlugState::Wait => "Checking this link.".into(),
            SlugState::Free => "Letters, numbers and dashes. Spaces become dashes as you type.".into(),
        }
    }

    pub(crate) fn today_iso(&self) -> String {
        if self.demo {
            "2026-12-29".to_string()
        } else {
            jiff::Zoned::now().date().to_string()
        }
    }

    pub fn link_url(&self) -> String {
        format!("{}/{}", self.base_url, self.slug)
    }

    // ---- Calendars ------------------------------------------------------------------

    pub fn toggle_calendar(&mut self, connection_id: &str, remote_id: &str) {
        let Some(choice) = self
            .calendars
            .iter()
            .find(|c| c.connection_id == connection_id && c.remote_id == remote_id)
            .cloned()
        else {
            return;
        };
        let res = dispatch(
            "calendars.setChecked",
            &Json::object([
                ("choices", choices_to_json(&self.calendars)),
                ("connectionId", Json::str(connection_id)),
                ("remoteId", Json::str(remote_id)),
                ("on", Json::Bool(!choice.check_busy)),
            ]),
        );
        self.calendars = choices_from_json(&res);
        self.error = None;
        self.persist_setup_if_real();
    }

    pub fn set_calendar_target(&mut self, key: &str) {
        let res = dispatch(
            "calendars.setTarget",
            &Json::object([
                ("choices", choices_to_json(&self.calendars)),
                ("key", Json::str(key)),
            ]),
        );
        self.calendars = choices_from_json(&res);
        self.error = None;
        self.persist_setup_if_real();
    }

    pub fn target_key(&self) -> Option<String> {
        let res = dispatch(
            "calendars.target",
            &Json::object([("choices", choices_to_json(&self.calendars))]),
        );
        if res.is_object() {
            Some(format!(
                "{}/{}",
                res.get("connectionId").as_str().unwrap_or(""),
                res.get("remoteId").as_str().unwrap_or("")
            ))
        } else {
            None
        }
    }

    pub fn target_hint(&self) -> String {
        let res = dispatch(
            "calendars.targetHint",
            &Json::object([
                ("choices", choices_to_json(&self.calendars)),
                ("accounts", accounts_to_json(&self.accounts)),
            ]),
        );
        let kind = res.get("kind").as_str().unwrap_or("none");
        let name = res.get("name").as_str().unwrap_or("");
        match kind {
            "google" => format!("{name} adds a Meet link and sends the invitation."),
            "other" => format!("{name} sends the invitation."),
            _ => "New bookings wait until you choose a calendar for them.".into(),
        }
    }

    pub fn calendar_meta(&self, connection_id: &str, remote_id: &str) -> &'static str {
        let Some(choice) = self
            .calendars
            .iter()
            .find(|c| c.connection_id == connection_id && c.remote_id == remote_id)
        else {
            return "";
        };
        let res = dispatch(
            "calendars.meta",
            &Json::object([
                ("choice", choice_to_json(choice)),
                ("accounts", accounts_to_json(&self.accounts)),
            ]),
        );
        match res.as_str().unwrap_or("") {
            "readOnly" => "Read-only",
            "primary" => "Main calendar",
            _ => "",
        }
    }

    pub fn visible_choices(&self, connection_id: &str) -> Vec<CalendarChoice> {
        self.calendars
            .iter()
            .filter(|c| c.connection_id == connection_id)
            .cloned()
            .collect()
    }

    pub fn writable_choices(&self) -> Vec<CalendarChoice> {
        self.calendars
            .iter()
            .filter(|choice| {
                self.accounts.iter().any(|account| {
                    account.id == choice.connection_id
                        && account.calendars.iter().any(|cal| {
                            cal.remote_id == choice.remote_id && cal.writable
                        })
                })
            })
            .cloned()
            .collect()
    }

    pub fn has_calendars(&self) -> bool {
        !self.calendars.is_empty()
    }

    // ---- Weekly hours ---------------------------------------------------------------

    pub fn timezone_label(&self) -> String {
        let res = dispatch(
            "zone.label",
            &Json::object([
                ("zone", Json::str(self.schedule.timezone.clone())),
                ("computerZone", Json::str(self.computer_zone.clone())),
                ("minutes", Json::num(self.zone_minutes as i64)),
            ]),
        );
        res.as_str().unwrap_or("").to_string()
    }

    pub fn zone_is_computer(&self) -> bool {
        self.schedule.timezone == self.computer_zone
    }

    fn sync_schedule_list(&mut self) {
        if let Some(slot) = self
            .schedules
            .iter_mut()
            .find(|schedule| schedule.id.as_str() == self.schedule.id.as_str())
        {
            *slot = self.schedule.clone();
        } else {
            self.schedules.push(self.schedule.clone());
        }
    }

    pub fn set_timezone(&mut self, zone: &str) {
        let res = dispatch(
            "hours.setTimezone",
            &Json::object([
                ("schedule", schedule_to_json(&self.schedule)),
                ("timezone", Json::str(zone)),
            ]),
        );
        self.schedule = schedule_from_json(&res);
        self.sync_schedule_list();
        self.persist_setup_if_real();
    }

    pub fn cycle_timezone(&mut self) {
        let current = ZONE_OPTIONS
            .iter()
            .position(|z| *z == self.schedule.timezone)
            .unwrap_or(0);
        let next = ZONE_OPTIONS[(current + 1) % ZONE_OPTIONS.len()];
        self.set_timezone(next);
    }

    fn apply_weekly(&mut self, weekly: Json) {
        let res = dispatch(
            "hours.setWeekly",
            &Json::object([
                ("schedule", schedule_to_json(&self.schedule)),
                ("weekly", weekly),
            ]),
        );
        self.schedule = schedule_from_json(&res);
        self.sync_schedule_list();
        self.persist_setup_if_real();
    }

    pub fn hours_add_range(&mut self, day: usize) {
        let weekly = dispatch(
            "hours.weekAddRange",
            &Json::object([
                ("weekly", weekly_to_json(&self.schedule.weekly)),
                ("day", Json::num(day as i64)),
            ]),
        );
        self.apply_weekly(weekly);
    }

    pub fn hours_add_day(&mut self, day: usize) {
        let weekly = dispatch(
            "hours.weekAddDay",
            &Json::object([
                ("weekly", weekly_to_json(&self.schedule.weekly)),
                ("day", Json::num(day as i64)),
            ]),
        );
        self.apply_weekly(weekly);
    }

    pub fn hours_remove_range(&mut self, day: usize, index: usize) {
        let weekly = dispatch(
            "hours.weekRemoveRange",
            &Json::object([
                ("weekly", weekly_to_json(&self.schedule.weekly)),
                ("day", Json::num(day as i64)),
                ("index", Json::num(index as i64)),
            ]),
        );
        self.apply_weekly(weekly);
    }

    pub fn hours_set_time(&mut self, day: usize, index: usize, edge: &str, minutes: i64) {
        let weekly = dispatch(
            "hours.weekSetTime",
            &Json::object([
                ("weekly", weekly_to_json(&self.schedule.weekly)),
                ("day", Json::num(day as i64)),
                ("index", Json::num(index as i64)),
                ("edge", Json::str(edge)),
                ("minutes", Json::num(minutes)),
            ]),
        );
        self.apply_weekly(weekly);
    }

    pub fn hours_step_time(&mut self, day: usize, index: usize, edge: &str, delta: i64) {
        let current = self
            .schedule
            .weekly
            .get(day)
            .and_then(|ranges| ranges.get(index))
            .map(|(start, end)| if edge == "start" { *start } else { *end })
            .unwrap_or(540);
        let weekly = dispatch(
            "hours.weekSetRange",
            &Json::object([
                ("weekly", weekly_to_json(&self.schedule.weekly)),
                ("day", Json::num(day as i64)),
                ("index", Json::num(index as i64)),
                ("edge", Json::str(edge)),
                ("value", Json::Num((current + delta) as f64)),
            ]),
        );
        self.apply_weekly(weekly);
    }

    pub fn week_times(&self) -> Vec<i64> {
        let res = dispatch(
            "hours.weekTimes",
            &Json::object([("weekly", weekly_to_json(&self.schedule.weekly))]),
        );
        res.as_array().iter().filter_map(Json::as_i64).collect()
    }

    pub fn hours_toggle_picker(&mut self, day: usize, index: usize, edge: &str) {
        let same = self.hours_picker.as_ref().is_some_and(|picker| {
            picker.day == day && picker.index == index && picker.edge == edge
        });
        if same {
            self.hours_picker = None;
        } else {
            self.hours_picker = Some(HoursPicker {
                day,
                index,
                edge: edge.to_string(),
            });
        }
    }

    pub fn hours_close_picker(&mut self) {
        self.hours_picker = None;
    }

    pub fn hours_time_options(&self, day: usize, index: usize, edge: &str) -> Vec<(i64, bool)> {
        let other = self
            .schedule
            .weekly
            .get(day)
            .and_then(|ranges| ranges.get(index))
            .map(|(start, end)| if edge == "start" { *end } else { *start })
            .unwrap_or(1020);
        let res = dispatch(
            "hours.timeOptions",
            &Json::object([
                ("edge", Json::str(edge)),
                ("other", Json::num(other)),
            ]),
        );
        res.as_array()
            .iter()
            .filter_map(|item| {
                Some((
                    item.get("value").as_i64()?,
                    item.get("disabled").as_bool().unwrap_or(false),
                ))
            })
            .collect()
    }

    pub fn hours_pick_time(&mut self, minutes: i64) -> bool {
        let Some(picker) = self.hours_picker.clone() else {
            return false;
        };
        let disabled = self
            .hours_time_options(picker.day, picker.index, &picker.edge)
            .into_iter()
            .find(|(value, _)| *value == minutes)
            .map(|(_, disabled)| disabled)
            .unwrap_or(true);
        if disabled {
            return false;
        }
        self.hours_set_time(picker.day, picker.index, &picker.edge, minutes);
        self.hours_picker = None;
        true
    }

    pub fn hours_overrides(&self) -> Vec<(String, Vec<(i64, i64)>)> {
        self.schedule
            .overrides
            .iter()
            .map(|(date, ranges)| (date.clone(), ranges.clone()))
            .collect()
    }

    pub fn hours_add_override(&mut self, date: &str) -> bool {
        let date = date.trim();
        if date.is_empty() {
            return false;
        }
        let res = dispatch(
            "hours.overrideAdd",
            &Json::object([
                ("schedule", schedule_to_json(&self.schedule)),
                ("date", Json::str(date)),
            ]),
        );
        self.schedule = schedule_from_json(&res);
        self.sync_schedule_list();
        self.persist_setup_if_real();
        true
    }

    pub fn hours_add_override_input(&mut self) -> bool {
        let date = self.override_date_input.text.trim().to_string();
        self.hours_add_override(&date)
    }

    pub fn hours_remove_override(&mut self, date: &str) {
        let res = dispatch(
            "hours.overrideRemove",
            &Json::object([
                ("schedule", schedule_to_json(&self.schedule)),
                ("date", Json::str(date)),
            ]),
        );
        self.schedule = schedule_from_json(&res);
        self.sync_schedule_list();
        self.persist_setup_if_real();
    }

    pub fn free_preview(&self) -> FreePreview {
        let weekly = weekly_to_json(&self.schedule.weekly);
        let today = self.today_iso();
        let day = dispatch(
            "free.firstDay",
            &Json::object([
                ("today", Json::str(today.clone())),
                ("weekly", weekly.clone()),
            ]),
        )
        .as_str()
        .unwrap_or(&today)
        .to_string();
        let mut busy = Vec::new();
        for choice in &self.calendars {
            if !choice.check_busy {
                continue;
            }
            let (start, end) = match choice.remote_id.as_str() {
                "work" => (600, 630),
                "family" => (720, 780),
                "holidays" => (840, 900),
                "personal" => (900, 960),
                "shared" => (660, 690),
                _ => (780, 810),
            };
            busy.push(Json::object([
                ("account", Json::str(choice.connection_id.clone())),
                ("remoteId", Json::str(choice.remote_id.clone())),
                ("start", Json::num(start)),
                ("end", Json::num(end)),
            ]));
        }
        let plan = dispatch(
            "free.plan",
            &Json::object([
                ("day", Json::str(day.clone())),
                ("weekly", weekly),
                ("busy", Json::array(busy)),
                ("choices", choices_to_json(&self.calendars)),
            ]),
        );
        let pieces = plan
            .get("pieces")
            .as_array()
            .iter()
            .filter_map(|piece| {
                Some(FreePreviewPiece {
                    a: piece.get("a").as_i64()?,
                    b: piece.get("b").as_i64()?,
                    busy: piece.get("busy").as_bool().unwrap_or(true),
                })
            })
            .collect();
        FreePreview {
            day,
            from: plan.get("from").as_i64().unwrap_or(480),
            to: plan.get("to").as_i64().unwrap_or(1080),
            hours_start: plan.get("hoursStart").as_i64().unwrap_or(540),
            hours_end: plan.get("hoursEnd").as_i64().unwrap_or(1020),
            free_minutes: plan.get("freeMinutes").as_i64().unwrap_or(0),
            hour_minutes: plan.get("hourMinutes").as_i64().unwrap_or(0),
            pieces,
        }
    }

    // ---- Event type editor ----------------------------------------------------------

    pub fn event_type_rows(&self) -> Vec<EventTypeRow> {
        Json::parse(&self.event_types_json)
            .as_array()
            .iter()
            .map(event_row_from_json)
            .collect()
    }

    pub fn event_type_row(&self, id: &str) -> Option<EventTypeRow> {
        self.event_type_rows()
            .into_iter()
            .find(|row| row.id.as_str() == id)
    }

    pub fn event_type_count(&self) -> usize {
        Json::parse(&self.event_types_json).as_array().len()
    }

    pub fn open_new_event_type(&mut self) {
        let id = format!("et{}", self.event_type_count() + 1);
        let fresh = dispatch(
            "editor.fresh",
            &Json::object([
                ("id", Json::str(id)),
                ("typeCount", Json::num(self.event_type_count() as i64)),
                ("scheduleId", Json::str(self.schedule.id.clone())),
            ]),
        );
        let editor = EventTypeEditor::new(&fresh, &fresh, false);
        self.editor = Some(editor);
    }

    pub fn open_editor(&mut self, id: &str) -> bool {
        let list = Json::parse(&self.event_types_json);
        let Some(row) = list
            .as_array()
            .iter()
            .find(|item| item.get("id").as_str() == Some(id))
            .cloned()
        else {
            return false;
        };
        self.editor = Some(EventTypeEditor::new(&row, &row, true));
        true
    }

    pub fn close_editor(&mut self) {
        self.editor = None;
    }

    pub fn editor_row(&self) -> Option<EventTypeRow> {
        let editor = self.editor.as_ref()?;
        Some(event_row_from_json(&Json::parse(&editor.draft_json)))
    }

    pub fn editor_dirty(&self) -> bool {
        let Some(editor) = self.editor.as_ref() else {
            return false;
        };
        let res = dispatch(
            "editor.dirty",
            &Json::object([
                ("draft", Json::parse(&editor.draft_json)),
                ("original", Json::parse(&editor.original_json)),
            ]),
        );
        res.as_bool().unwrap_or(false)
    }

    pub fn editor_status_label(&self) -> &'static str {
        match self.editor.as_ref().map(|e| e.status) {
            Some(EditorStatus::Dirty) => "Unsaved changes",
            Some(EditorStatus::Saved) => "Saved. Your page shows the change now.",
            Some(EditorStatus::Refused) => "Not saved. Change the link, then save.",
            Some(EditorStatus::Error) => "Not saved. Check the marked field, then save.",
            Some(EditorStatus::Idle) => "",
            None => "",
        }
    }

    pub fn editor_notice(&self) -> Option<String> {
        let editor = self.editor.as_ref()?;
        if let Some(message) = &editor.message {
            return Some(message.clone());
        }
        if !editor.slug_error.is_empty() {
            return Some(editor.slug_error.clone());
        }
        None
    }

    fn editor_set_fields_internal(&mut self, fields: Json) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let draft = Json::parse(&editor.draft_json);
        let next = dispatch(
            "editor.set",
            &Json::object([("draft", draft), ("fields", fields)]),
        );
        if let Some(editor) = self.editor.as_mut() {
            editor.draft_json = next.dump();
            editor.slug_error.clear();
            editor.message = None;
            editor.status = EditorStatus::Dirty;
        }
    }

    fn editor_set_config_internal(&mut self, fields: Json) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let draft = Json::parse(&editor.draft_json);
        let next = dispatch(
            "editor.setConfig",
            &Json::object([("draft", draft), ("fields", fields)]),
        );
        if let Some(editor) = self.editor.as_mut() {
            editor.draft_json = next.dump();
            editor.status = EditorStatus::Dirty;
        }
    }

    pub fn editor_config(&self, key: &str) -> Json {
        let Some(editor) = self.editor.as_ref() else {
            return Json::Null;
        };
        Json::parse(&editor.draft_json).get("config").get(key).clone()
    }

    pub fn editor_config_bool(&self, key: &str, fallback: bool) -> bool {
        self.editor_config(key).as_bool().unwrap_or(fallback)
    }

    pub fn editor_config_int(&self, key: &str, fallback: i64) -> i64 {
        self.editor_config(key).as_i64().unwrap_or(fallback)
    }

    pub fn editor_config_string(&self, key: &str) -> String {
        self.editor_config(key).as_str().unwrap_or("").to_string()
    }

    fn editor_set_config_bool(&mut self, key: &'static str, on: bool) {
        self.editor_set_config_internal(Json::object([(key, Json::Bool(on))]));
    }

    fn editor_set_config_int(&mut self, key: &'static str, value: i64) {
        self.editor_set_config_internal(Json::object([(key, Json::num(value))]));
    }

    fn editor_set_config_optional_int(&mut self, key: &'static str, value: Option<i64>) {
        let value = value.map(|value| Json::num(value)).unwrap_or(Json::Null);
        self.editor_set_config_internal(Json::object([(key, value)]));
    }

    pub fn editor_set_schedule(&mut self, id: &str) -> bool {
        if !self
            .editor_schedule_options()
            .iter()
            .any(|(value, _)| value.as_str() == id)
        {
            return false;
        }
        self.editor_set_config_internal(Json::object([("scheduleId", Json::str(id))]));
        true
    }

    pub fn editor_schedule_id(&self) -> String {
        self.editor_config_string("scheduleId")
    }

    pub fn editor_schedule_options(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .schedules
            .iter()
            .map(|schedule| (schedule.id.clone(), schedule.name.clone()))
            .collect();
        let current = self.editor_schedule_id();
        if !current.is_empty() && !out.iter().any(|(id, _)| id.as_str() == current.as_str()) {
            out.push((current.clone(), current));
        }
        if out.is_empty() && !self.schedule.id.is_empty() {
            out.push((self.schedule.id.clone(), self.schedule.name.clone()));
        }
        out
    }

    pub fn editor_set_increment(&mut self, minutes: i64) -> bool {
        if ![15_i64, 30, 60].contains(&minutes) {
            return false;
        }
        self.editor_set_config_int("increment", minutes);
        true
    }

    pub fn editor_increment(&self) -> i64 {
        self.editor_config_int("increment", 30)
    }

    pub fn editor_set_horizon_days(&mut self, days: i64) -> bool {
        let horizon = if days <= 0 {
            Json::object([("kind", Json::str("none"))])
        } else if [30_i64, 60, 90].contains(&days) {
            Json::object([
                ("kind", Json::str("rolling")),
                ("days", Json::num(days)),
            ])
        } else {
            return false;
        };
        self.editor_set_config_internal(Json::object([("horizon", horizon)]));
        true
    }

    pub fn editor_horizon_days(&self) -> i64 {
        let horizon = self.editor_config("horizon");
        if horizon.get("kind").as_str() == Some("rolling") {
            horizon.get("days").as_i64().unwrap_or(60)
        } else {
            0
        }
    }

    pub fn editor_set_min_notice(&mut self, minutes: i64) -> bool {
        if ![60_i64, 240, 1440].contains(&minutes) {
            return false;
        }
        self.editor_set_config_int("minNotice", minutes);
        true
    }

    pub fn editor_min_notice(&self) -> i64 {
        self.editor_config_int("minNotice", 240)
    }

    pub fn editor_set_buffer_before(&mut self, minutes: i64) {
        self.editor_set_config_int("bufferBefore", minutes.max(0));
    }

    pub fn editor_set_buffer_after(&mut self, minutes: i64) {
        self.editor_set_config_int("bufferAfter", minutes.max(0));
    }

    pub fn editor_set_max_per_day(&mut self, value: Option<i64>) {
        self.editor_set_config_optional_int("maxPerDay", value.filter(|v| *v > 0));
    }

    pub fn editor_set_max_per_week(&mut self, value: Option<i64>) {
        self.editor_set_config_optional_int("maxPerWeek", value.filter(|v| *v > 0));
    }

    pub fn editor_set_secret(&mut self, secret: bool) {
        self.editor_set_fields_internal(Json::object([("secret", Json::Bool(secret))]));
    }

    pub fn editor_set_requires_approval(&mut self, on: bool) {
        self.editor_set_config_bool("requiresApproval", on);
    }

    pub fn editor_set_allow_invitee_change(&mut self, on: bool) {
        self.editor_set_config_internal(Json::object([
            ("allowInviteeCancel", Json::Bool(on)),
            ("allowInviteeReschedule", Json::Bool(on)),
            ("changeNotice", Json::num(if on { 1440 } else { 0 })),
        ]));
    }

    pub fn editor_redirect_url(&self) -> Option<String> {
        self.editor_config("redirectUrl")
            .as_str()
            .map(str::to_string)
    }

    pub fn editor_set_redirect_url(&mut self, url: Option<&str>) {
        let value = url.map(|url| Json::str(url)).unwrap_or(Json::Null);
        if let Some(editor) = self.editor.as_mut() {
            editor
                .redirect_input
                .replace_text(url.unwrap_or("").to_string());
        }
        self.editor_set_config_internal(Json::object([("redirectUrl", value)]));
    }

    pub fn apply_editor_redirect_input(&mut self) {
        let text = match self.editor.as_ref() {
            Some(editor) => editor.redirect_input.text.clone(),
            None => return,
        };
        if self.editor_redirect_url().is_none() && text.is_empty() {
            return;
        }
        self.editor_set_config_internal(Json::object([(
            "redirectUrl",
            Json::str(text),
        )]));
    }

    pub fn editor_confirmation_note(&self) -> String {
        self.editor_config_string("confirmationNote")
    }

    pub fn editor_set_confirmation_note(&mut self, text: &str) {
        self.editor_set_config_internal(Json::object([(
            "confirmationNote",
            Json::str(text),
        )]));
    }

    pub fn apply_editor_confirmation_note_input(&mut self) {
        let text = match self.editor.as_ref() {
            Some(editor) => editor.confirmation_note_input.text.clone(),
            None => return,
        };
        self.editor_set_confirmation_note(&text);
    }

    pub fn editor_set_notify_host(&mut self, on: bool) {
        self.editor_set_config_bool("notifyHost", on);
    }

    pub fn editor_set_email(&mut self, kind: &str, text: &str) {
        let emails = self.editor_config("emails");
        let mut fields: Vec<(String, Json)> = emails.as_object_fields().to_vec();
        let value = if text.is_empty() {
            Json::Null
        } else {
            Json::str(text)
        };
        if let Some(entry) = fields.iter_mut().find(|entry| entry.0.as_str() == kind) {
            entry.1 = value;
        } else {
            fields.push((kind.to_string(), value));
        }
        self.editor_set_config_internal(Json::object([(
            "emails",
            Json::object_strings(fields),
        )]));
    }

    pub fn apply_editor_email_input(&mut self, kind: &str) {
        let text = match (self.editor.as_ref(), kind) {
            (Some(editor), "confirmation") => editor.confirmation_email_input.text.clone(),
            (Some(editor), "reminder") => editor.reminder_email_input.text.clone(),
            (Some(editor), "cancel") => editor.cancel_email_input.text.clone(),
            _ => return,
        };
        self.editor_set_email(kind, &text);
    }

    pub fn editor_email_text(&self, kind: &str) -> String {
        self.editor_config("emails")
            .get(kind)
            .as_str()
            .unwrap_or("")
            .to_string()
    }

    pub fn editor_set_allow_guests(&mut self, on: bool) {
        self.editor_set_config_bool("allowGuests", on);
    }

    pub fn editor_set_max_guests(&mut self, max: i64) {
        self.editor_set_config_int("maxGuests", max.clamp(1, 50));
    }

    pub fn apply_editor_title_input(&mut self) {
        let text = match self.editor.as_ref() {
            Some(editor) => editor.title_input.text.clone(),
            None => return,
        };
        self.editor_title_changed(&text);
    }

    pub fn editor_title_changed(&mut self, text: &str) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let draft = Json::parse(&editor.draft_json);
        if draft.get("title").as_str().unwrap_or("") == text {
            return;
        }
        let saved = editor.saved;
        let change = dispatch(
            "editor.titleChange",
            &Json::object([
                ("draft", draft.clone()),
                ("saved", Json::Bool(saved)),
                ("text", Json::str(text)),
            ]),
        );
        let slug = change.get("slug").as_str().map(str::to_string);
        let next = dispatch(
            "editor.set",
            &Json::object([("draft", draft), ("fields", change)]),
        );
        if let Some(editor) = self.editor.as_mut() {
            editor.draft_json = next.dump();
            if let Some(slug) = slug {
                editor.slug_input.replace_text(slug);
            }
            editor.slug_error.clear();
            editor.message = None;
            editor.status = EditorStatus::Dirty;
        }
    }

    pub fn apply_editor_slug_input(&mut self) {
        let text = match self.editor.as_ref() {
            Some(editor) => editor.slug_input.text.clone(),
            None => return,
        };
        self.editor_slug_changed(&text);
    }

    pub fn editor_slug_changed(&mut self, text: &str) {
        let cleaned = dispatch("slug.clean", &Json::object([("text", Json::str(text))]))
            .as_str()
            .unwrap_or("")
            .to_string();
        let (input_differs, draft_json) = match self.editor.as_ref() {
            Some(editor) => (
                editor.slug_input.text != cleaned,
                editor.draft_json.clone(),
            ),
            None => return,
        };
        if input_differs {
            if let Some(editor) = self.editor.as_mut() {
                editor.slug_input.replace_text(cleaned.clone());
            }
        }
        let draft = Json::parse(&draft_json);
        if draft.get("slug").as_str().unwrap_or("") == cleaned {
            return;
        }
        self.editor_set_fields_internal(Json::object([("slug", Json::str(cleaned))]));
    }

    pub fn apply_editor_description_input(&mut self) {
        let text = match self.editor.as_ref() {
            Some(editor) => editor.description_input.text.clone(),
            None => return,
        };
        self.editor_description_changed(&text);
    }

    pub fn editor_description_changed(&mut self, text: &str) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let draft = Json::parse(&editor.draft_json);
        if draft.get("description").as_str().unwrap_or("") == text {
            return;
        }
        self.editor_set_fields_internal(Json::object([("description", Json::str(text))]));
    }

    pub fn editor_toggle_duration(&mut self, minutes: i64) {
        let config = self
            .editor
            .as_ref()
            .map(|editor| Json::parse(&editor.draft_json).get("config").clone())
            .unwrap_or(Json::Null);
        let plan = dispatch(
            "editor.toggleDuration",
            &Json::object([("config", config), ("minutes", Json::num(minutes))]),
        );
        if plan.is_object() {
            self.editor_set_config_internal(plan);
        }
    }

    pub fn editor_add_location(&mut self, kind: &str) {
        let locations = self.editor_config("locations");
        let next = dispatch(
            "editor.locationAdd",
            &Json::object([("locations", locations), ("kind", Json::str(kind))]),
        );
        self.editor_set_config_internal(Json::object([("locations", next)]));
    }

    pub fn editor_remove_location(&mut self, index: usize) {
        let locations = self.editor_config("locations");
        let next = dispatch(
            "editor.locationRemove",
            &Json::object([
                ("locations", locations),
                ("index", Json::num(index as i64)),
            ]),
        );
        self.editor_set_config_internal(Json::object([("locations", next)]));
    }

    pub fn editor_set_location(&mut self, index: usize, kind: &str) {
        let locations = self.editor_config("locations");
        let next = dispatch(
            "editor.locationSet",
            &Json::object([
                ("locations", locations),
                ("index", Json::num(index as i64)),
                ("kind", Json::str(kind)),
            ]),
        );
        self.editor_set_config_internal(Json::object([("locations", next)]));
    }

    pub fn editor_add_reminder(&mut self, minutes: i64) {
        let reminders = self.editor_config("reminders");
        let next = dispatch(
            "editor.addReminder",
            &Json::object([
                ("reminders", reminders),
                ("minutes", Json::num(minutes)),
            ]),
        );
        self.editor_set_config_internal(Json::object([("reminders", next)]));
    }

    pub fn editor_remove_reminder(&mut self, before: i64) {
        let reminders = self.editor_config("reminders");
        let next = dispatch(
            "editor.removeReminder",
            &Json::object([
                ("reminders", reminders),
                ("before", Json::num(before)),
            ]),
        );
        self.editor_set_config_internal(Json::object([("reminders", next)]));
    }

    pub fn editor_toggle_host_reminders(&mut self, on: bool) {
        let reminders = self.editor_config("reminders");
        let next = dispatch(
            "editor.toggleHostReminders",
            &Json::object([("reminders", reminders), ("on", Json::Bool(on))]),
        );
        self.editor_set_config_internal(Json::object([("reminders", next)]));
    }

    pub fn editor_reminder_options(&self) -> Vec<i64> {
        let reminders = self.editor_config("reminders");
        let res = dispatch(
            "editor.reminderOptions",
            &Json::object([("reminders", reminders)]),
        );
        res.as_array().iter().filter_map(Json::as_i64).collect()
    }

    pub fn editor_select_tab(&mut self, tab: EditorTab) {
        if let Some(editor) = self.editor.as_mut() {
            editor.tab = tab;
        }
    }

    pub fn editor_set_active(&mut self, active: bool) {
        self.editor_set_fields_internal(Json::object([("active", Json::Bool(active))]));
    }

    pub fn editor_set_question_kind(&mut self, kind: &str) {
        if let Some(editor) = self.editor.as_mut() {
            editor.question_kind = kind.to_string();
        }
    }

    pub fn editor_toggle_question_required(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.question_required = !editor.question_required;
        }
    }

    pub fn editor_before_label(&self, minutes: i64) -> String {
        let plan = dispatch(
            "editor.beforePlan",
            &Json::object([("minutes", Json::num(minutes))]),
        );
        let value = plan.get("value").as_i64().unwrap_or(minutes);
        if plan.get("unit").as_str() == Some("hours") {
            if value == 1 {
                "1 hour before".into()
            } else {
                format!("{value} hours before")
            }
        } else {
            format!("{value} min before")
        }
    }

    pub fn editor_edit_question(&mut self, index: usize) -> bool {
        let questions = self.editor_row().map(|row| row.questions).unwrap_or_default();
        let Some(question) = questions.get(index).cloned() else {
            return false;
        };
        if let Some(editor) = self.editor.as_mut() {
            editor.question_edit_index = Some(index);
            editor.question_input.replace_text(question.label);
            editor.question_kind = question.kind;
            editor.question_required = question.required;
            true
        } else {
            false
        }
    }

    pub fn editor_cancel_question_edit(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.question_edit_index = None;
            editor.question_input.replace_text("");
            editor.question_kind = "line".into();
            editor.question_required = false;
        }
    }

    pub fn editor_submit_question(&mut self) -> bool {
        let Some(editor) = self.editor.as_ref() else {
            return false;
        };
        let label = editor.question_input.text.trim().to_string();
        if label.is_empty() {
            return false;
        }
        let new_id = format!("q{}", editor.next_question_id);
        let kind = editor.question_kind.clone();
        let required = editor.question_required;
        let edit_index = editor.question_edit_index;
        let index = edit_index.map(|i| i as i64).unwrap_or(-1);
        let questions = self.editor_config("questions");
        let list = dispatch(
            "editor.questionSubmit",
            &Json::object([
                ("questions", questions),
                ("index", Json::num(index)),
                ("label", Json::str(label)),
                ("kind", Json::str(kind)),
                ("required", Json::Bool(required)),
                ("newId", Json::str(new_id)),
            ]),
        );
        if !list.as_array().is_empty() {
            self.editor_set_config_internal(Json::object([("questions", list)]));
            if let Some(editor) = self.editor.as_mut() {
                editor.question_input.replace_text("");
                editor.question_edit_index = None;
                if edit_index.is_none() {
                    editor.next_question_id += 1;
                }
            }
            return true;
        }
        false
    }

    pub fn editor_update_question(&mut self) -> bool {
        if self
            .editor
            .as_ref()
            .is_some_and(|editor| editor.question_edit_index.is_some())
        {
            self.editor_submit_question()
        } else {
            false
        }
    }

    pub fn editor_add_question(&mut self) -> bool {
        if let Some(editor) = self.editor.as_mut() {
            editor.question_edit_index = None;
        }
        self.editor_submit_question()
    }

    pub fn editor_remove_question(&mut self, index: usize) {
        let questions = self.editor_config("questions");
        let mut list: Vec<Json> = questions.as_array().to_vec();
        if index < list.len() {
            list.remove(index);
            self.editor_set_config_internal(Json::object([("questions", Json::array(list))]));
            if let Some(editor) = self.editor.as_mut() {
                match editor.question_edit_index {
                    Some(active) if active == index => {
                        editor.question_edit_index = None;
                        editor.question_input.replace_text("");
                        editor.question_kind = "line".into();
                        editor.question_required = false;
                    }
                    Some(active) if active > index => {
                        editor.question_edit_index = Some(active - 1);
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn editor_save(&mut self) -> bool {
        let (draft_json, original_json, has_slug_error) = match self.editor.as_ref() {
            Some(editor) => (
                editor.draft_json.clone(),
                editor.original_json.clone(),
                !editor.slug_error.is_empty(),
            ),
            None => return false,
        };
        let draft = Json::parse(&draft_json);
        let original = Json::parse(&original_json);
        let draft_title = draft.get("title").as_str().unwrap_or("").to_string();
        let dirty = dispatch(
            "editor.dirty",
            &Json::object([("draft", draft.clone()), ("original", original)]),
        )
        .as_bool()
        .unwrap_or(false);
        let clash = dispatch(
            "editor.clash",
            &Json::object([
                ("draft", draft.clone()),
                ("eventTypes", Json::parse(&self.event_types_json)),
            ]),
        );
        let plan = dispatch(
            "editor.savePlan",
            &Json::object([
                ("draft", draft),
                ("dirty", Json::Bool(dirty)),
                ("hasSlugError", Json::Bool(has_slug_error)),
                ("clash", clash),
            ]),
        );
        match plan.get("action").as_str().unwrap_or("noop") {
            "noop" => false,
            "error" => {
                let kind = plan.get("errorKind").as_str().unwrap_or("empty");
                let (message, suggestions) = if kind == "clash" {
                    let title = plan.get("clashTitle").as_str().unwrap_or("");
                    let sug = dispatch(
                        "editor.suggestions",
                        &Json::object([
                            ("title", Json::str(draft_title)),
                            ("eventTypes", Json::parse(&self.event_types_json)),
                        ]),
                    )
                    .str_array();
                    (format!("Your {title} uses this link."), sug)
                } else {
                    ("Enter a link name.".to_string(), Vec::new())
                };
                if let Some(editor) = self.editor.as_mut() {
                    editor.slug_error = message;
                    editor.tab = EditorTab::Basics;
                    editor.status = EditorStatus::Error;
                    editor.suggestions = suggestions;
                }
                false
            }
            "save" => {
                let mut saved = plan.get("eventType").clone();
                if plan.get("needTitle").as_bool() == Some(true) || saved.get("title").as_str() == Some("") {
                    saved = dispatch(
                        "editor.set",
                        &Json::object([
                            ("draft", saved),
                            ("fields", Json::object([("title", Json::str("Untitled"))])),
                        ]),
                    );
                }
                if !self.demo && self.service.is_some() {
                    if let Err((target, field, text)) = self.real_save_event_type(&saved) {
                        self.editor_refused(&target, &field, &text);
                        return false;
                    }
                }
                self.upsert_event_type(&saved);
                let title = saved.get("title").as_str().unwrap_or("").to_string();
                let slug = saved.get("slug").as_str().unwrap_or("").to_string();
                let text = saved.dump();
                if let Some(editor) = self.editor.as_mut() {
                    editor.draft_json = text.clone();
                    editor.original_json = text;
                    editor.saved = true;
                    editor.title_input.replace_text(title);
                    editor.slug_input.replace_text(slug);
                    editor.slug_error.clear();
                    editor.suggestions.clear();
                    editor.message = Some("Saved. Your page shows the change now.".into());
                    editor.status = EditorStatus::Saved;
                }
                true
            }
            _ => false,
        }
    }

    fn upsert_event_type(&mut self, saved: &Json) {
        let mut list: Vec<Json> = Json::parse(&self.event_types_json).as_array().to_vec();
        let id = saved.get("id").as_str().unwrap_or("");
        let found = list
            .iter_mut()
            .find(|item| item.get("id").as_str() == Some(id));
        if let Some(slot) = found {
            *slot = saved.clone();
        } else {
            list.push(saved.clone());
        }
        self.event_types_json = Json::array(list).dump();
    }

    pub fn editor_delete(&mut self) -> bool {
        let Some(editor) = self.editor.as_ref() else {
            return false;
        };
        let id = Json::parse(&editor.draft_json)
            .get("id")
            .as_str()
            .unwrap_or("")
            .to_string();
        if id.is_empty() {
            return false;
        }
        if !self.demo && self.service.is_some() {
            if let Err(text) = self.real_delete_event_type(&id) {
                if let Some(editor) = self.editor.as_mut() {
                    editor.message = Some(text);
                    editor.status = EditorStatus::Error;
                }
                return false;
            }
        }
        let mut list: Vec<Json> = Json::parse(&self.event_types_json).as_array().to_vec();
        let before = list.len();
        list.retain(|item| item.get("id").as_str() != Some(id.as_str()));
        if list.len() == before {
            return false;
        }
        self.event_types_json = Json::array(list).dump();
        self.editor = None;
        true
    }

    pub fn editor_discard(&mut self) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let res = dispatch(
            "editor.discard",
            &Json::object([("original", Json::parse(&editor.original_json))]),
        );
        let title = res.get("title").as_str().unwrap_or("").to_string();
        let slug = res.get("slug").as_str().unwrap_or("").to_string();
        let description = res.get("description").as_str().unwrap_or("").to_string();
        let config = res.get("config");
        let emails = config.get("emails");
        let redirect = config.get("redirectUrl").as_str().unwrap_or("").to_string();
        let note = config
            .get("confirmationNote")
            .as_str()
            .unwrap_or("")
            .to_string();
        let confirmation_email = emails.get("confirmation").as_str().unwrap_or("").to_string();
        let reminder_email = emails.get("reminder").as_str().unwrap_or("").to_string();
        let cancel_email = emails.get("cancel").as_str().unwrap_or("").to_string();
        if let Some(editor) = self.editor.as_mut() {
            editor.draft_json = res.dump();
            editor.title_input.replace_text(title);
            editor.slug_input.replace_text(slug);
            editor.description_input.replace_text(description);
            editor.redirect_input.replace_text(redirect);
            editor.confirmation_note_input.replace_text(note);
            editor.confirmation_email_input.replace_text(confirmation_email);
            editor.reminder_email_input.replace_text(reminder_email);
            editor.cancel_email_input.replace_text(cancel_email);
            editor.question_edit_index = None;
            editor.question_input.replace_text("");
            editor.question_kind = "line".into();
            editor.question_required = false;
            editor.slug_error.clear();
            editor.suggestions.clear();
            editor.message = None;
            editor.status = EditorStatus::Idle;
        }
    }

    pub fn editor_refused(&mut self, target: &str, field: &str, text: &str) -> bool {
        let Some(editor) = self.editor.as_ref() else {
            return false;
        };
        let draft_id = Json::parse(&editor.draft_json)
            .get("id")
            .as_str()
            .unwrap_or("")
            .to_string();
        let plan = dispatch(
            "editor.refused",
            &Json::object([
                ("draftId", Json::str(draft_id)),
                ("target", Json::str(target)),
                ("field", Json::str(field)),
                ("text", Json::str(text)),
            ]),
        );
        if plan.get("apply").as_bool() != Some(true) {
            return false;
        }
        let set_slug_error = plan.get("setSlugError").as_bool() == Some(true);
        let slug_error = plan.get("slugError").as_str().unwrap_or("").to_string();
        let tab = plan.get("tab").as_str().unwrap_or("").to_string();
        let has_message = plan.get("hasMessage").as_bool() == Some(true);
        let message = plan.get("message").as_str().unwrap_or("").to_string();
        if let Some(editor) = self.editor.as_mut() {
            if set_slug_error {
                editor.slug_error = slug_error;
            }
            if tab == "basics" {
                editor.tab = EditorTab::Basics;
            }
            if has_message {
                editor.message = Some(message);
            }
            editor.status = EditorStatus::Refused;
        }
        true
    }

    // ---- Share times ----------------------------------------------------------------

    pub(crate) fn share_first_day(&self) -> String {
        let today = self.today_iso();
        let res = dispatch(
            "free.firstDay",
            &Json::object([
                ("today", Json::str(today.clone())),
                ("weekly", weekly_to_json(&self.schedule.weekly)),
            ]),
        );
        res.as_str().unwrap_or(&today).to_string()
    }

    pub fn default_share_event_type(&self) -> String {
        let res = dispatch(
            "share.defaultEventType",
            &Json::object([("eventTypes", Json::parse(&self.event_types_json))]),
        );
        res.as_str().unwrap_or("").to_string()
    }

    pub fn share_active_types(&self) -> Vec<EventTypeRow> {
        let res = dispatch(
            "share.activeTypes",
            &Json::object([("eventTypes", Json::parse(&self.event_types_json))]),
        );
        res.as_array().iter().map(event_row_from_json).collect()
    }

    pub fn open_share(&mut self) {
        self.share.open = true;
        if !self.demo && self.service.is_some() {
            if self.share.event_type_id.is_empty() {
                self.share.event_type_id = self.default_share_event_type();
            }
            if self.share.first_day.is_empty() {
                self.share.first_day = self.share_first_day();
            }
            if self.share.days.is_empty() && self.share.status != FlowStatus::Error {
                self.load_demo_share_days();
            }
            return;
        }
        if self.share.event_type_id.is_empty() {
            self.share.event_type_id = self.default_share_event_type();
        }
        if self.share.first_day.is_empty() {
            self.share.first_day = self.share_first_day();
        }
        if self.share.days.is_empty() && self.share.status != FlowStatus::Error {
            self.load_demo_share_days();
        }
    }

    fn demo_share_answer(&self) -> Json {
        let mut days = Vec::new();
        let mut date = self.share.first_day.clone();
        if date.is_empty() {
            return Json::object([("days", Json::array(Vec::new()))]);
        }
        for _ in 0..14 {
            let weekday = dispatch(
                "date.weekday",
                &Json::object([("date", Json::str(date.clone()))]),
            )
            .as_i64()
            .unwrap_or(-1);
            if (1..=5).contains(&weekday) {
                let slots: Vec<Json> = ["09:00", "10:00", "11:00"]
                    .iter()
                    .map(|clock| {
                        Json::object([(
                            "start",
                            Json::str(format!("{date}T{clock}:00+01:00")),
                        )])
                    })
                    .collect();
                days.push(Json::object([
                    ("date", Json::str(date.clone())),
                    ("slots", Json::array(slots)),
                ]));
            }
            if days.len() >= 5 {
                break;
            }
            let next = dispatch(
                "date.addDays",
                &Json::object([
                    ("date", Json::str(date.clone())),
                    ("days", Json::num(1)),
                ]),
            );
            match next.as_str() {
                Some(text) => date = text.to_string(),
                None => break,
            }
        }
        Json::object([("days", Json::array(days))])
    }

    pub fn load_demo_share_days(&mut self) {
        if !self.demo && self.service.is_some() {
            self.real_load_share_days();
            return;
        }
        let answer = self.demo_share_answer();
        self.set_share_answer(&answer);
    }

    pub fn set_share_answer(&mut self, answer: &Json) {
        let res = dispatch(
            "share.days",
            &Json::object([("answer", answer.clone())]),
        );
        let mut days = Vec::new();
        for day in res.as_array() {
            let date = day.get("date").as_str().unwrap_or("").to_string();
            let slots = day
                .get("slots")
                .as_array()
                .iter()
                .filter_map(|slot| {
                    slot.get("start")
                        .as_str()
                        .map(|start| ShareSlot { start: start.to_string() })
                })
                .collect();
            days.push(ShareDay { date, slots });
        }
        self.share.days = days;
        self.share.status = if self.share.days.is_empty() {
            FlowStatus::Empty
        } else {
            FlowStatus::Ready
        };
        self.share.error.clear();
        self.share.picked.clear();
        self.refresh_share_text();
    }

    pub fn share_error(&mut self, text: &str) {
        self.share.status = FlowStatus::Error;
        self.share.error = text.to_string();
    }

    pub fn share_select_event_type(&mut self, id: &str) {
        if self
            .share_active_types()
            .iter()
            .any(|row| row.id.as_str() == id)
        {
            self.share.event_type_id = id.to_string();
            self.share.picked.clear();
            self.refresh_share_text();
        }
    }

    pub fn share_shift(&mut self, weeks: i64) {
        if self.share.first_day.is_empty() {
            return;
        }
        let next = dispatch(
            "date.addDays",
            &Json::object([
                ("date", Json::str(self.share.first_day.clone())),
                ("days", Json::num(weeks * 7)),
            ]),
        );
        if let Some(text) = next.as_str() {
            self.share.first_day = text.to_string();
            self.share.picked.clear();
            self.load_demo_share_days();
        }
    }

    pub fn share_toggle(&mut self, start: &str) -> bool {
        let picked = Json::array(self.share.picked.iter().map(|s| Json::str(s.clone())).collect());
        let res = dispatch(
            "share.toggle",
            &Json::object([
                ("picked", picked),
                ("start", Json::str(start)),
                ("most", Json::num(SHARE_MAX_TIMES)),
            ]),
        );
        let next = res.str_array();
        if next == self.share.picked {
            return false;
        }
        self.share.picked = next;
        self.share.copied = false;
        self.refresh_share_text();
        true
    }

    pub fn share_remove(&mut self, start: &str) -> bool {
        if !self.share.picked.iter().any(|s| s == start) {
            return false;
        }
        self.share_toggle(start)
    }

    pub fn share_slot_state(&self, start: &str) -> (bool, bool) {
        let picked = Json::array(self.share.picked.iter().map(|s| Json::str(s.clone())).collect());
        let res = dispatch(
            "share.slotState",
            &Json::object([
                ("picked", picked),
                ("start", Json::str(start)),
                ("most", Json::num(SHARE_MAX_TIMES)),
            ]),
        );
        (
            res.get("on").as_bool().unwrap_or(false),
            res.get("full").as_bool().unwrap_or(false),
        )
    }

    pub fn share_duration(&self) -> i64 {
        let id = self.share.event_type_id.clone();
        self.event_type_row(&id).map(|row| row.duration).unwrap_or(30)
    }

    pub fn share_event_slug(&self) -> String {
        let id = self.share.event_type_id.clone();
        self.event_type_row(&id)
            .map(|row| row.slug)
            .filter(|slug| !slug.is_empty())
            .unwrap_or_else(|| self.slug.clone())
    }

    pub fn share_zone_name(&self) -> String {
        let res = dispatch(
            "zone.name",
            &Json::object([("zone", Json::str(self.computer_zone.clone()))]),
        );
        res.as_str().unwrap_or("").to_string()
    }

    pub fn share_picked_rows(&self) -> Vec<ShareRow> {
        let duration = self.share_duration();
        let slug = self.share_event_slug();
        self.share
            .picked
            .iter()
            .map(|start| ShareRow {
                start: start.clone(),
                label: share_range_label(start, duration),
                link: format!("{}/{slug}?start={}", self.base_url, encode_component(start)),
            })
            .collect()
    }

    pub fn share_preview_text(&self) -> String {
        self.share.text.text.clone()
    }

    pub fn refresh_share_text(&mut self) {
        let rows = self.share_picked_rows();
        let text = if rows.is_empty() {
            String::new()
        } else {
            let mut out = String::from("\n");
            for row in &rows {
                out.push_str(&format!("- {}: {}\n", row.label, row.link));
            }
            let zone = self.share_zone_name();
            let url = format!("{}/{}", self.base_url, self.share_event_slug());
            out.push_str(&format!(
                "Times are {zone} time. None of these work? Pick another time: {url}\n"
            ));
            out
        };
        self.share.text.replace_text(text);
    }

    pub fn share_plan(&mut self) -> Json {
        let text = self.share.text.text.clone();
        let plan = dispatch(
            "share.replacePlan",
            &Json::object([
                ("blockStart", Json::num(self.share.block_start)),
                ("blockLength", Json::num(self.share.block_length)),
                ("text", Json::str(text)),
            ]),
        );
        if let Some(length) = plan.get("blockLength").as_i64() {
            self.share.block_length = length;
        }
        plan
    }

    pub fn share_copy(&mut self) -> bool {
        if self.share.picked.is_empty() {
            return false;
        }
        self.refresh_share_text();
        let plan = self.share_plan();
        if plan.get("write").as_bool() == Some(true) {
            self.share.copied = true;
            return true;
        }
        false
    }

    pub fn share_insert(&mut self) -> bool {
        if self.share.picked.is_empty() {
            return false;
        }
        self.refresh_share_text();
        let plan = self.share_plan();
        let write = plan.get("write").as_bool() == Some(true);
        if write {
            self.share.inserted = true;
        }
        write
    }

    pub fn share_end_ms(&self, start: &str, minutes: i64) -> i64 {
        let res = dispatch(
            "share.rangeEnd",
            &Json::object([
                ("start", Json::str(start)),
                ("minutes", Json::num(minutes)),
            ]),
        );
        res.as_i64().unwrap_or(0)
    }

    // ---- Bookings list and detail ----------------------------------------------------

    pub fn booking_type_filter_options(&self) -> Vec<(String, String)> {
        let mut out = vec![(String::new(), "All event types".to_string())];
        for row in self.event_type_rows() {
            out.push((row.id, row.title));
        }
        out
    }

    pub fn booking_type_filter_label(&self) -> String {
        let current = self.booking_list.event_type_filter.as_str();
        self.booking_type_filter_options()
            .into_iter()
            .find(|(id, _)| id.as_str() == current)
            .map(|(_, label)| label)
            .unwrap_or_else(|| "All event types".to_string())
    }

    pub fn booking_set_event_type_filter(&mut self, id: &str) {
        let valid = self
            .booking_type_filter_options()
            .iter()
            .any(|(value, _)| value.as_str() == id);
        if valid {
            self.booking_list.event_type_filter = id.to_string();
            self.sync_booking_selection();
        }
    }

    pub fn booking_cycle_event_type_filter(&mut self) {
        let options = self.booking_type_filter_options();
        let current_filter = self.booking_list.event_type_filter.as_str();
        let current = options
            .iter()
            .position(|(id, _)| id.as_str() == current_filter)
            .unwrap_or(0);
        let next = (current + 1) % options.len().max(1);
        if let Some((id, _)) = options.get(next) {
            self.booking_list.event_type_filter = id.clone();
            self.sync_booking_selection();
        }
    }

    pub fn booking_set_view(&mut self, view: BookingView) {
        self.booking_list.view = view;
        self.sync_booking_selection();
    }

    pub fn apply_booking_search_input(&mut self) {
        self.booking_list.search = self.booking_list.search_input.text.clone();
        self.sync_booking_selection();
    }

    pub fn set_booking_search(&mut self, text: &str) {
        self.booking_list.search = text.to_string();
        if self.booking_list.search_input.text != self.booking_list.search {
            self.booking_list
                .search_input
                .replace_text(self.booking_list.search.clone());
        }
        self.sync_booking_selection();
    }

    fn booking_view_matches(&self, row: &BookingRow, view: BookingView) -> bool {
        let today = self.today_iso();
        match view {
            BookingView::Upcoming => {
                row.status != "canceled"
                    && row.status != "declined"
                    && row.start.as_str() >= today.as_str()
            }
            BookingView::Pending => row.status == "pending",
            BookingView::Past => {
                row.status == "confirmed" && row.end.as_str() < today.as_str()
            }
            BookingView::Canceled => row.status == "canceled" || row.status == "declined",
        }
    }

    pub fn booking_filtered_rows(&self) -> Vec<BookingRow> {
        let search = self.booking_list.search.trim().to_lowercase();
        let filter = self.booking_list.event_type_filter.clone();
        let view = self.booking_list.view;
        let mut rows: Vec<BookingRow> = self
            .bookings
            .iter()
            .filter(|row| self.booking_view_matches(*row, view))
            .filter(|row| filter.is_empty() || row.event_type_id.as_str() == filter.as_str())
            .filter(|row| {
                search.is_empty()
                    || row.name.to_lowercase().contains(search.as_str())
                    || row.email.to_lowercase().contains(search.as_str())
                    || row.event_type_title
                        .to_lowercase()
                        .contains(search.as_str())
            })
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.start.cmp(&b.start));
        rows
    }

    pub fn booking_list_rows(&self) -> Vec<BookingRow> {
        self.booking_filtered_rows()
    }

    pub fn booking_selected(&self) -> Option<BookingRow> {
        self.bookings
            .iter()
            .find(|row| row.id.as_str() == self.booking_list.selected_id.as_str())
            .cloned()
            .or_else(|| self.booking_filtered_rows().into_iter().next())
    }

    pub(crate) fn load_booking_detail(&mut self) {
        let note = self
            .booking_selected()
            .map(|row| row.host_note)
            .unwrap_or_default();
        self.booking_detail.host_note_input.replace_text(note);
        self.booking_detail.message_input.replace_text("");
        self.booking_detail.mode = BookingActionMode::View;
        self.booking_detail.picked.clear();
        self.booking_detail.busy = false;
        self.booking_detail.confirmation = None;
        self.booking_detail.error = None;
        self.booking_detail.pending_action.clear();
        self.booking_detail.pending_value.clear();
        self.booking_detail.pending_id.clear();
    }

    pub(crate) fn sync_booking_selection(&mut self) {
        let rows = self.booking_filtered_rows();
        let still_visible = rows
            .iter()
            .any(|row| row.id.as_str() == self.booking_list.selected_id.as_str());
        if !still_visible {
            let next = rows.first().map(|row| row.id.clone()).unwrap_or_default();
            let changed = next != self.booking_list.selected_id;
            self.booking_list.selected_id = next;
            if changed {
                self.load_booking_detail();
            }
        }
    }

    pub fn open_bookings(&mut self) {
        self.page = FlowPage::Bookings;
        self.error = None;
        if self.booking_selected().is_none() {
            self.sync_booking_selection();
        } else if self.booking_list.selected_id.is_empty() {
            if let Some(row) = self.booking_selected() {
                self.booking_list.selected_id = row.id;
                self.load_booking_detail();
            }
        }
    }

    pub fn booking_select(&mut self, id: &str) -> bool {
        if !self.bookings.iter().any(|row| row.id.as_str() == id) {
            return false;
        }
        self.booking_list.selected_id = id.to_string();
        self.load_booking_detail();
        true
    }

    pub fn booking_start_action(&mut self, mode: BookingActionMode) -> bool {
        if mode == BookingActionMode::View {
            self.booking_cancel_action();
            return true;
        }
        if self.booking_detail.busy || self.booking_selected().is_none() {
            return false;
        }
        self.booking_detail.mode = mode;
        self.booking_detail.picked.clear();
        self.booking_detail.message_input.replace_text("");
        self.booking_detail.error = None;
        self.booking_detail.confirmation = None;
        self.booking_detail.pending_action.clear();
        self.booking_detail.pending_value.clear();
        self.booking_detail.pending_id.clear();
        true
    }

    pub fn booking_cancel_action(&mut self) {
        self.booking_detail.mode = BookingActionMode::View;
        self.booking_detail.picked.clear();
        self.booking_detail.message_input.replace_text("");
        self.booking_detail.error = None;
    }

    pub fn apply_booking_action_message_input(&mut self) {
        self.booking_detail.error = None;
    }

    pub fn booking_move_days(&self) -> Vec<BookingMoveDay> {
        let Some(booking) = self.booking_selected() else {
            return Vec::new();
        };
        let answer = if self.demo {
            let base = booking
                .start
                .split('T')
                .next()
                .unwrap_or("2026-12-29")
                .to_string();
            let mut days = Vec::new();
            for offset in 0..3_i64 {
                let date = dispatch(
                    "date.addDays",
                    &Json::object([
                        ("date", Json::str(base.clone())),
                        ("days", Json::num(offset)),
                    ]),
                )
                .as_str()
                .unwrap_or(&base)
                .to_string();
                let slots: Vec<Json> = ["09:00", "10:00", "11:00"]
                    .iter()
                    .map(|clock| {
                        Json::object([(
                            "start",
                            Json::str(format!("{date}T{clock}:00+01:00")),
                        )])
                    })
                    .collect();
                days.push(Json::object([
                    ("date", Json::str(date)),
                    ("slots", Json::array(slots)),
                ]));
            }
            Json::object([("days", Json::array(days))])
        } else {
            match self.real_move_days_answer(&booking) {
                Some(answer) => answer,
                None => return Vec::new(),
            }
        };
        let filtered = dispatch(
            "action.moveDays",
            &Json::object([
                ("answer", answer),
                ("bookingStart", Json::str(booking.start)),
            ]),
        );
        filtered
            .as_array()
            .iter()
            .filter_map(|day| {
                let date = day.get("date").as_str()?.to_string();
                let slots = day
                    .get("slots")
                    .as_array()
                    .iter()
                    .filter_map(|slot| slot.get("start").as_str().map(str::to_string))
                    .collect();
                Some(BookingMoveDay { date, slots })
            })
            .collect()
    }

    pub fn booking_pick_slot(&mut self, start: &str) {
        if self.booking_detail.picked == start {
            self.booking_detail.picked.clear();
        } else {
            self.booking_detail.picked = start.to_string();
        }
        self.booking_detail.error = None;
    }

    pub fn booking_action_ready(&self) -> bool {
        let Some(booking) = self.booking_selected() else {
            return false;
        };
        let plan = dispatch(
            "action.confirmPlan",
            &Json::object([
                ("mode", Json::str(self.booking_detail.mode.as_core())),
                ("id", Json::str(booking.id)),
                ("picked", Json::str(self.booking_detail.picked.clone())),
                ("message", Json::str(self.booking_detail.message_input.text.clone())),
                ("busy", Json::Bool(self.booking_detail.busy)),
            ]),
        );
        plan.get("run").as_bool() == Some(true)
    }

    pub fn booking_confirm_action(&mut self) -> bool {
        let Some(booking) = self.booking_selected() else {
            return false;
        };
        if self.booking_detail.mode == BookingActionMode::View {
            return false;
        }
        let plan = dispatch(
            "action.confirmPlan",
            &Json::object([
                ("mode", Json::str(self.booking_detail.mode.as_core())),
                ("id", Json::str(booking.id)),
                ("picked", Json::str(self.booking_detail.picked.clone())),
                ("message", Json::str(self.booking_detail.message_input.text.clone())),
                ("busy", Json::Bool(self.booking_detail.busy)),
            ]),
        );
        if plan.get("run").as_bool() != Some(true) {
            return false;
        }
        let args = plan.get("args");
        let action = args.get("action").as_str().unwrap_or("").to_string();
        let value = args.get("value").as_str().unwrap_or("").to_string();
        let id = args.get("id").as_str().unwrap_or("").to_string();
        self.booking_detail.pending_action = action.clone();
        self.booking_detail.pending_value = value.clone();
        self.booking_detail.pending_id = id.clone();
        self.booking_detail.busy = true;
        self.booking_detail.error = None;
        self.booking_detail.confirmation = None;
        if self.demo {
            return self.finish_booking_action();
        }
        if self.service.is_some() {
            match self.real_booking_act(&id, &action, &value) {
                Ok(()) => {
                    self.finish_booking_action();
                }
                Err(text) => {
                    self.fail_booking_action(&text);
                }
            }
            return true;
        }
        true
    }

    pub fn finish_booking_action(&mut self) -> bool {
        if self.booking_detail.pending_action.is_empty() {
            self.booking_detail.busy = false;
            return false;
        }
        let action = self.booking_detail.pending_action.clone();
        let value = self.booking_detail.pending_value.clone();
        let id = self.booking_detail.pending_id.clone();
        self.booking_detail.busy = false;
        self.booking_detail.error = None;
        self.booking_detail.pending_action.clear();
        self.booking_detail.pending_value.clear();
        self.booking_detail.pending_id.clear();
        let message = self.apply_booking_action_local(&action, &id, &value);
        self.booking_detail.mode = BookingActionMode::View;
        self.booking_detail.picked.clear();
        self.booking_detail.message_input.replace_text("");
        self.booking_detail.confirmation = Some(message);
        true
    }

    pub fn fail_booking_action(&mut self, text: &str) {
        self.booking_detail.busy = false;
        self.booking_detail.error = Some(text.to_string());
        self.booking_detail.confirmation = None;
        self.booking_detail.pending_action.clear();
        self.booking_detail.pending_value.clear();
        self.booking_detail.pending_id.clear();
    }

    fn apply_booking_action_local(&mut self, action: &str, id: &str, value: &str) -> String {
        let first = self
            .bookings
            .iter()
            .find(|row| row.id.as_str() == id)
            .map(|row| first_name(&row.name).to_string())
            .unwrap_or_default();
        if let Some(row) = self.bookings.iter_mut().find(|row| row.id.as_str() == id) {
            match action {
                "cancel" => {
                    row.status = "canceled".into();
                    row.canceled_by = Some("host".into());
                    row.cancel_reason = value.trim().to_string();
                }
                "reschedule" => {
                    row.rescheduled_from = Some(row.start.clone());
                    row.start = value.to_string();
                    row.status = "confirmed".into();
                }
                "approve" => {
                    row.status = "confirmed".into();
                }
                "decline" => {
                    row.status = "declined".into();
                }
                _ => {}
            }
        }
        match action {
            "cancel" => format!("Booking canceled. {first} gets an email."),
            "reschedule" => format!("Booking moved. {first} gets an email with the new time."),
            "ask" => format!(
                "Request sent. The booking stays until {first} picks a new time."
            ),
            "approve" => format!("Booking accepted. {first} gets an email."),
            "decline" => format!("Booking declined. {first} gets an email."),
            _ => String::new(),
        }
    }

    pub fn booking_decide(&mut self, approve: bool) -> bool {
        let Some(booking) = self.booking_selected() else {
            return false;
        };
        if booking.status != "pending" {
            return false;
        }
        let action = if approve { "approve" } else { "decline" };
        if !self.demo && self.service.is_some() {
            if let Err(text) = self.real_booking_act(&booking.id, action, "") {
                self.booking_detail.error = Some(text);
                return false;
            }
        }
        let message = self.apply_booking_action_local(action, &booking.id, "");
        self.sync_booking_selection();
        self.booking_detail.confirmation = Some(message);
        self.booking_detail.error = None;
        true
    }

    pub fn booking_set_host_note(&mut self, text: &str) {
        let Some(id) = self
            .booking_selected()
            .map(|row| row.id)
        else {
            return;
        };
        if !self.demo
            && self.service.is_some()
            && self
                .bookings
                .iter()
                .find(|row| row.id == id)
                .is_some_and(|row| row.host_note != text)
        {
            if let Err(error) = self.real_host_note(&id, text) {
                self.booking_detail.error = Some(error);
                return;
            }
        }
        if let Some(row) = self
            .bookings
            .iter_mut()
            .find(|row| row.id.as_str() == id.as_str())
        {
            row.host_note = text.to_string();
        }
        if self.booking_detail.host_note_input.text != text {
            self.booking_detail.host_note_input.replace_text(text.to_string());
        }
    }

    pub fn apply_booking_host_note_input(&mut self) {
        let text = self.booking_detail.host_note_input.text.clone();
        self.booking_set_host_note(&text);
    }

    pub fn booking_toggle_no_show(&mut self) -> bool {
        let Some(booking) = self.booking_selected() else {
            return false;
        };
        let next = !booking.no_show;
        if !self.demo && self.service.is_some() {
            if let Err(text) = self.real_no_show(&booking.id, next) {
                self.booking_detail.error = Some(text);
                return false;
            }
        }
        if let Some(row) = self
            .bookings
            .iter_mut()
            .find(|row| row.id.as_str() == booking.id.as_str())
        {
            row.no_show = next;
        }
        self.booking_detail.confirmation = Some(if next {
            "Marked as no-show.".into()
        } else {
            "Marked as joined.".into()
        });
        true
    }

    pub fn booking_export_csv(&mut self) -> String {
        if !self.demo && self.service.is_some() {
            if let Some(csv) = self.real_export_csv() {
                let rows = csv.lines().count().saturating_sub(1);
                self.booking_list.export_preview = csv.clone();
                self.booking_list.export_status = format!(
                    "CSV preview ready for {} booking{}",
                    rows,
                    if rows == 1 { "" } else { "s" }
                );
                return csv;
            }
        }
        let rows = self.booking_filtered_rows();
        let mut out = String::from(
            "name,email,event type,start,end,status,guests,location,note,no-show,answers\n",
        );
        for row in &rows {
            let guests = row.guests.join("; ");
            let answers = row
                .answers
                .iter()
                .map(|answer| format!("{}: {}", answer.label, answer.value))
                .collect::<Vec<_>>()
                .join("; ");
            let fields = [
                row.name.clone(),
                row.email.clone(),
                row.event_type_title.clone(),
                row.start.clone(),
                row.end.clone(),
                row.status.clone(),
                guests,
                row.location.clone(),
                row.host_note.clone(),
                row.no_show.to_string(),
                answers,
            ];
            let line = fields
                .iter()
                .map(|field| csv_escape(field))
                .collect::<Vec<_>>()
                .join(",");
            out.push_str(&line);
            out.push('\n');
        }
        self.booking_list.export_preview = out.clone();
        self.booking_list.export_status = format!(
            "CSV preview ready for {} booking{}",
            rows.len(),
            if rows.len() == 1 { "" } else { "s" }
        );
        out
    }

    // ---- Keyboard -------------------------------------------------------------------

    pub fn handle_key(&mut self, event: &KeyEvent) -> bool {
        if event.mods.cmd || event.mods.ctrl || event.mods.alt {
            return false;
        }
        if self.editor.is_some() {
            if matches!(&event.key, Key::Escape) && !self.editor_dirty() {
                self.close_editor();
                return true;
            }
            return false;
        }
        match self.page {
            FlowPage::Done => match &event.key {
                Key::Enter | Key::Escape => {
                    self.open_hub();
                    true
                }
                _ => false,
            },
            FlowPage::Hub => match &event.key {
                Key::Escape => {
                    self.open_setup();
                    true
                }
                _ => false,
            },
            FlowPage::Bookings => match &event.key {
                Key::Escape => {
                    if self.booking_detail.mode != BookingActionMode::View {
                        self.booking_cancel_action();
                    } else {
                        self.back_to_hub();
                    }
                    true
                }
                Key::Enter => {
                    if self.booking_detail.mode != BookingActionMode::View {
                        self.booking_confirm_action()
                    } else {
                        false
                    }
                }
                _ => false,
            },
            FlowPage::Setup => match &event.key {
                Key::Enter => self.go_next(),
                Key::Escape if self.step != SetupStep::Link => self.go_back(),
                _ => false,
            },
        }
    }
}

fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or("")
}

fn csv_escape(text: &str) -> String {
    if text.chars().any(|ch| matches!(ch, ',' | '"' | '\n' | '\r')) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

// ---- Shared helpers -----------------------------------------------------------------

pub fn format_clock(minutes: i64) -> String {
    let minutes = minutes.max(0);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn share_range_label(start: &str, minutes: i64) -> String {
    let (date, clock) = match start.split_once('T') {
        Some((date, rest)) => (date, rest.get(..5).unwrap_or(rest)),
        None => (start, "00:00"),
    };
    let mut parts = clock.split(':');
    let hours = parts.next().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let mins = parts.next().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let start_minutes = hours * 60 + mins;
    let end_minutes = (start_minutes + minutes) % 1440;
    format!(
        "{date} · {} to {}",
        format_clock(start_minutes),
        format_clock(end_minutes)
    )
}

pub fn encode_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        let ch = byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn join_names(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        _ => format!("{} and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    }
}

fn demo_accounts() -> Vec<BookingAccount> {
    vec![
        BookingAccount {
            id: "work".into(),
            name: "Work".into(),
            kind: "google".into(),
            tone: 1,
            address: "sam@example.com".into(),
            calendars: vec![
                BookingCalendar {
                    remote_id: "work".into(),
                    name: "Work".into(),
                    writable: true,
                    primary: true,
                    tone: 1,
                },
                BookingCalendar {
                    remote_id: "family".into(),
                    name: "Family".into(),
                    writable: true,
                    primary: false,
                    tone: 2,
                },
                BookingCalendar {
                    remote_id: "holidays".into(),
                    name: "Holidays".into(),
                    writable: false,
                    primary: false,
                    tone: 3,
                },
            ],
        },
        BookingAccount {
            id: "home".into(),
            name: "Home".into(),
            kind: "caldav".into(),
            tone: 2,
            address: "sam.home@example.com".into(),
            calendars: vec![
                BookingCalendar {
                    remote_id: "personal".into(),
                    name: "Personal".into(),
                    writable: true,
                    primary: true,
                    tone: 2,
                },
                BookingCalendar {
                    remote_id: "shared".into(),
                    name: "Shared".into(),
                    writable: false,
                    primary: false,
                    tone: 4,
                },
            ],
        },
    ]
}

fn demo_choices(accounts: &[BookingAccount]) -> Vec<CalendarChoice> {
    let mut choices = Vec::new();
    for account in accounts {
        for cal in &account.calendars {
            choices.push(CalendarChoice {
                connection_id: account.id.clone(),
                remote_id: cal.remote_id.clone(),
                name: cal.name.clone(),
                check_busy: cal.writable,
                target: account.id == "work" && cal.remote_id == "work",
            });
        }
    }
    choices
}

fn demo_event_types_json() -> String {
    let mut list = Vec::new();
    for (index, (id, title, slug, minutes, description)) in [
        ("et1", "Intro call", "intro-call", 30_i64, "A short hello and questions."),
        ("et2", "Review", "review", 60_i64, "Look through the work together."),
    ]
    .iter()
    .enumerate()
    {
        let fresh = dispatch(
            "editor.fresh",
            &Json::object([
                ("id", Json::str(*id)),
                ("typeCount", Json::num(index as i64)),
                ("scheduleId", Json::str("s1")),
            ]),
        );
        let set = dispatch(
            "editor.set",
            &Json::object([
                ("draft", fresh),
                (
                    "fields",
                    Json::object([
                        ("title", Json::str(*title)),
                        ("slug", Json::str(*slug)),
                        ("description", Json::str(*description)),
                    ]),
                ),
            ]),
        );
        let configured = dispatch(
            "editor.setConfig",
            &Json::object([
                ("draft", set),
                (
                    "fields",
                    Json::object([
                        ("defaultDuration", Json::num(*minutes)),
                        ("durations", Json::array(vec![Json::num(*minutes)])),
                    ]),
                ),
            ]),
        );
        list.push(configured);
    }
    Json::array(list).dump()
}

fn event_row_from_json(value: &Json) -> EventTypeRow {
    let config = value.get("config");
    let durations: Vec<i64> = config
        .get("durations")
        .as_array()
        .iter()
        .filter_map(Json::as_i64)
        .collect();
    let duration = config
        .get("defaultDuration")
        .as_i64()
        .or_else(|| durations.first().copied())
        .unwrap_or(30);
    let locations = config
        .get("locations")
        .as_array()
        .iter()
        .map(|item| item.get("kind").as_str().unwrap_or("").to_string())
        .collect();
    let questions = config
        .get("questions")
        .as_array()
        .iter()
        .map(|item| QuestionRow {
            id: item.get("id").as_str().unwrap_or("").to_string(),
            label: item.get("label").as_str().unwrap_or("").to_string(),
            kind: item.get("kind").as_str().unwrap_or("line").to_string(),
            required: item.get("required").as_bool().unwrap_or(false),
        })
        .collect();
    let reminders = config
        .get("reminders")
        .as_array()
        .iter()
        .map(|item| ReminderRow {
            before: item.get("before").as_i64().unwrap_or(0),
            to: item.get("to").as_str().unwrap_or("invitee").to_string(),
        })
        .collect();
    let horizon = config.get("horizon");
    let horizon_days = if horizon.get("kind").as_str() == Some("rolling") {
        Some(horizon.get("days").as_i64().unwrap_or(60))
    } else {
        None
    };
    EventTypeRow {
        id: value.get("id").as_str().unwrap_or("").to_string(),
        slug: value.get("slug").as_str().unwrap_or("").to_string(),
        title: value.get("title").as_str().unwrap_or("").to_string(),
        description: value.get("description").as_str().unwrap_or("").to_string(),
        active: value.get("active").as_bool().unwrap_or(true),
        secret: value.get("secret").as_bool().unwrap_or(false),
        duration,
        durations,
        locations,
        questions,
        reminders,
        color: config.get("color").as_i64().unwrap_or(1).max(1) as usize,
        schedule_id: config
            .get("scheduleId")
            .as_str()
            .unwrap_or("")
            .to_string(),
        increment: config.get("increment").as_i64().unwrap_or(30),
        horizon_days,
        min_notice: config.get("minNotice").as_i64().unwrap_or(240),
        buffer_before: config.get("bufferBefore").as_i64().unwrap_or(0),
        buffer_after: config.get("bufferAfter").as_i64().unwrap_or(0),
        max_per_day: config.get("maxPerDay").as_i64(),
        max_per_week: config.get("maxPerWeek").as_i64(),
        allow_guests: config.get("allowGuests").as_bool().unwrap_or(true),
        max_guests: config.get("maxGuests").as_i64().unwrap_or(10),
        requires_approval: config.get("requiresApproval").as_bool().unwrap_or(false),
        allow_invitee_cancel: config
            .get("allowInviteeCancel")
            .as_bool()
            .unwrap_or(true),
        allow_invitee_reschedule: config
            .get("allowInviteeReschedule")
            .as_bool()
            .unwrap_or(true),
        change_notice: config.get("changeNotice").as_i64().unwrap_or(1440),
        redirect_url: config
            .get("redirectUrl")
            .as_str()
            .map(str::to_string),
        confirmation_note: config
            .get("confirmationNote")
            .as_str()
            .unwrap_or("")
            .to_string(),
        notify_host: config.get("notifyHost").as_bool().unwrap_or(true),
    }
}

fn accounts_to_json(accounts: &[BookingAccount]) -> Json {
    Json::array(
        accounts
            .iter()
            .map(|account| {
                Json::object([
                    ("id", Json::str(account.id.clone())),
                    ("name", Json::str(account.name.clone())),
                    ("kind", Json::str(account.kind.clone())),
                    ("tone", Json::num(account.tone as i64)),
                    ("address", Json::str(account.address.clone())),
                    (
                        "calendars",
                        Json::array(
                            account
                                .calendars
                                .iter()
                                .map(|cal| {
                                    Json::object([
                                        ("remoteId", Json::str(cal.remote_id.clone())),
                                        ("name", Json::str(cal.name.clone())),
                                        ("writable", Json::Bool(cal.writable)),
                                        ("primary", Json::Bool(cal.primary)),
                                        ("tone", Json::num(cal.tone as i64)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    )
}

fn choice_to_json(choice: &CalendarChoice) -> Json {
    Json::object([
        ("connectionId", Json::str(choice.connection_id.clone())),
        ("remoteId", Json::str(choice.remote_id.clone())),
        ("name", Json::str(choice.name.clone())),
        ("checkBusy", Json::Bool(choice.check_busy)),
        ("target", Json::Bool(choice.target)),
    ])
}

fn choices_to_json(choices: &[CalendarChoice]) -> Json {
    Json::array(choices.iter().map(choice_to_json).collect())
}

fn choices_from_json(value: &Json) -> Vec<CalendarChoice> {
    value
        .as_array()
        .iter()
        .map(|item| CalendarChoice {
            connection_id: item.get("connectionId").as_str().unwrap_or("").to_string(),
            remote_id: item.get("remoteId").as_str().unwrap_or("").to_string(),
            name: item.get("name").as_str().unwrap_or("").to_string(),
            check_busy: item.get("checkBusy").as_bool().unwrap_or(false),
            target: item.get("target").as_bool().unwrap_or(false),
        })
        .collect()
}

fn weekly_to_json(weekly: &[Vec<(i64, i64)>]) -> Json {
    let days = weekly
        .iter()
        .map(|ranges| {
            Json::array(
                ranges
                    .iter()
                    .map(|(start, end)| {
                        Json::array(vec![Json::num(*start), Json::num(*end)])
                    })
                    .collect(),
            )
        })
        .collect();
    Json::array(days)
}

fn weekly_from_json(value: &Json) -> Vec<Vec<(i64, i64)>> {
    let mut out = Vec::new();
    for day in value.as_array() {
        let mut ranges = Vec::new();
        for range in day.as_array() {
            let edges = range.as_array();
            if edges.len() >= 2 {
                let start = edges[0].as_i64().unwrap_or(540);
                let end = edges[1].as_i64().unwrap_or(1020);
                ranges.push((start, end));
            }
        }
        out.push(ranges);
    }
    while out.len() < 7 {
        out.push(Vec::new());
    }
    out.truncate(7);
    out
}

fn schedule_to_json(schedule: &Schedule) -> Json {
    let overrides = schedule
        .overrides
        .iter()
        .map(|(date, ranges)| {
            let items = Json::array(
                ranges
                    .iter()
                    .map(|(start, end)| {
                        Json::array(vec![Json::num(*start), Json::num(*end)])
                    })
                    .collect(),
            );
            (date.clone(), items)
        })
        .collect::<Vec<_>>();
    Json::object([
        ("id", Json::str(schedule.id.clone())),
        ("name", Json::str(schedule.name.clone())),
        ("timezone", Json::str(schedule.timezone.clone())),
        ("weekly", weekly_to_json(&schedule.weekly)),
        ("overrides", Json::object_strings(overrides)),
    ])
}

pub(crate) fn schedule_from_json(value: &Json) -> Schedule {
    let timezone = value
        .get("timezone")
        .as_str()
        .filter(|text| !text.is_empty())
        .unwrap_or("UTC")
        .to_string();
    let mut overrides = BTreeMap::new();
    for (date, ranges) in value.get("overrides").as_object_fields() {
        let mut parsed = Vec::new();
        for range in ranges.as_array() {
            let edges = range.as_array();
            if edges.len() >= 2 {
                parsed.push((
                    edges[0].as_i64().unwrap_or(540),
                    edges[1].as_i64().unwrap_or(1020),
                ));
            }
        }
        overrides.insert(date.clone(), parsed);
    }
    Schedule {
        id: value.get("id").as_str().unwrap_or("s1").to_string(),
        name: value.get("name").as_str().unwrap_or("Work hours").to_string(),
        timezone,
        weekly: weekly_from_json(value.get("weekly")),
        overrides,
    }
}

fn demo_bookings() -> Vec<BookingRow> {
    vec![
        BookingRow {
            id: "b1".into(),
            name: "Lena Fischer".into(),
            email: "lena@example.com".into(),
            event_type_id: "et1".into(),
            event_type_title: "Intro call".into(),
            start: "2026-12-29T14:00:00+01:00".into(),
            end: "2026-12-29T14:30:00+01:00".into(),
            status: "confirmed".into(),
            location: "Google Meet".into(),
            guests: vec!["lena@example.com".into(), "sam@example.com".into()],
            answers: vec![
                BookingAnswer {
                    label: "Topic".into(),
                    value: "Launch plan".into(),
                },
                BookingAnswer {
                    label: "Notes".into(),
                    value: "Bring the draft".into(),
                },
                BookingAnswer {
                    label: "Phone".into(),
                    value: "+1 555 0100".into(),
                },
            ],
            host_note: String::new(),
            no_show: false,
            timezone: "Europe/Berlin".into(),
            created_at: "2026-12-28T09:00:00+01:00".into(),
            canceled_by: None,
            cancel_reason: String::new(),
            rescheduled_from: None,
            color: 1,
        },
        BookingRow {
            id: "b2".into(),
            name: "Marco Silva".into(),
            email: "marco@example.com".into(),
            event_type_id: "et2".into(),
            event_type_title: "Review".into(),
            start: "2027-01-05T10:00:00+01:00".into(),
            end: "2027-01-05T11:00:00+01:00".into(),
            status: "pending".into(),
            location: "Google Meet".into(),
            guests: Vec::new(),
            answers: vec![BookingAnswer {
                label: "Topic".into(),
                value: "Design review".into(),
            }],
            host_note: String::new(),
            no_show: false,
            timezone: "Europe/Lisbon".into(),
            created_at: "2026-12-29T08:00:00+01:00".into(),
            canceled_by: None,
            cancel_reason: String::new(),
            rescheduled_from: None,
            color: 2,
        },
        BookingRow {
            id: "b3".into(),
            name: "Priya Nair".into(),
            email: "priya@example.com".into(),
            event_type_id: "et1".into(),
            event_type_title: "Intro call".into(),
            start: "2026-12-20T09:00:00+01:00".into(),
            end: "2026-12-20T09:30:00+01:00".into(),
            status: "canceled".into(),
            location: "Phone call".into(),
            guests: Vec::new(),
            answers: Vec::new(),
            host_note: String::new(),
            no_show: false,
            timezone: "Europe/Berlin".into(),
            created_at: "2026-12-18T11:00:00+01:00".into(),
            canceled_by: Some("host".into()),
            cancel_reason: "Schedule change".into(),
            rescheduled_from: None,
            color: 1,
        },
        BookingRow {
            id: "b4".into(),
            name: "Alex Chen".into(),
            email: "alex@example.com".into(),
            event_type_id: "et2".into(),
            event_type_title: "Review".into(),
            start: "2026-12-18T16:00:00+01:00".into(),
            end: "2026-12-18T17:00:00+01:00".into(),
            status: "confirmed".into(),
            location: "Google Meet".into(),
            guests: vec!["alex@example.com".into()],
            answers: vec![BookingAnswer {
                label: "Topic".into(),
                value: "Roadmap".into(),
            }],
            host_note: "Follow up next week.".into(),
            no_show: true,
            timezone: "Europe/Berlin".into(),
            created_at: "2026-12-17T10:00:00+01:00".into(),
            canceled_by: None,
            cancel_reason: String::new(),
            rescheduled_from: None,
            color: 2,
        },
    ]
}
