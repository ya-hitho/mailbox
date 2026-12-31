use std::sync::{Arc, Mutex};

use mailbox_app_core::calendar_month::DayNumber;
use mailbox_app_core::service::Service;
use mailbox_ui_rune::primitives::BadgeTone;
use mailbox_ui_rune::Palette;
use rune::TextEdit;

pub(crate) const MONTH_ROWS: usize = 6;
pub(crate) const FIRST_DAY: i32 = 1;
pub(crate) const SIDE_WIDTH: f32 = 240.0;
pub(crate) const DETAIL_WIDTH: f32 = 340.0;
pub(crate) const BOOKING_LIST_WIDTH: f32 = 340.0;
/// CalendarMonth.qml grid metrics: 30 pt weekday header, 1 pt grid lines, 3 pt cell inset,
/// 20 pt event chips with 1 pt gap, and cell slots of 21 pt below a 30 pt day header.
pub const MONTH_HEADER_HEIGHT: f32 = 30.0;
pub const MONTH_LINE_WIDTH: f32 = 1.0;
pub const MONTH_CELL_PADDING: f32 = 3.0;
/// Minimum usable month row height. Rows grow above this to fill the month viewport.
pub const MONTH_ROW_HEIGHT: f32 = 112.0;
/// Minimum height of the six-row month grid: six rows plus the five line gaps and top line.
pub const MONTH_MIN_GRID_HEIGHT: f32 =
    MONTH_ROWS as f32 * (MONTH_ROW_HEIGHT + MONTH_LINE_WIDTH);
pub const MONTH_CHIP_HEIGHT: f32 = 20.0;
pub const MONTH_CHIP_GAP: f32 = 1.0;
pub const MONTH_CELL_HEADER_HEIGHT: f32 = 30.0;
pub const MONTH_CHIP_STRIDE: f32 = 21.0;
/// CalendarRangeView.qml: 40 pt day header, 52 pt hours, and all 24 hours.
pub const WEEK_HEADER_HEIGHT: f32 = 40.0;
pub const WEEK_START_HOUR: i32 = 0;
pub const WEEK_END_HOUR: i32 = 24;
pub const WEEK_HOUR_HEIGHT: f32 = 52.0;
/// Today puts the now line a third from the top of the week/day grid viewport.
pub fn now_line_scroll_top(viewport_height: f32) -> f32 {
    if viewport_height.is_finite() {
        (viewport_height / 3.0).max(0.0)
    } else {
        0.0
    }
}

/// Event slots in one month cell, matching `Math.floor((height - 30) / 21)` in
/// CalendarMonth.qml.
pub fn month_chip_slots(cell_height: f32) -> usize {
    if !cell_height.is_finite() {
        return 0;
    }
    ((cell_height - MONTH_CELL_HEADER_HEIGHT) / MONTH_CHIP_STRIDE)
        .floor()
        .max(0.0) as usize
}

/// The palette and text scale the calendar screen renders with.
#[derive(Clone)]
pub struct CalendarContext {
    pub palette: Palette,
    pub text_scale: f32,
}

impl CalendarContext {
    pub fn new(palette: Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale: if text_scale.is_finite() && text_scale > 0.0 {
                text_scale
            } else {
                1.0
            },
        }
    }
}

/// Contract between the calendar view and the app state that owns a [`CalendarState`].
pub trait CalendarHost {
    fn calendar(&self) -> &CalendarState;
    fn calendar_mut(&mut self) -> &mut CalendarState;
    fn open_booking_flow(&mut self) {}
}

impl CalendarHost for CalendarState {
    fn calendar(&self) -> &CalendarState {
        self
    }

    fn calendar_mut(&mut self) -> &mut CalendarState {
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarMode {
    Month,
    Week,
    Day,
    Bookings,
}

impl CalendarMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Month => "Month",
            Self::Week => "Week",
            Self::Day => "Day",
            Self::Bookings => "Booking",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataStatus {
    Ready,
    Loading,
    Empty,
    Error,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingStatus {
    Pending,
    Confirmed,
    Declined,
    Canceled,
}

impl BookingStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Needs your OK",
            Self::Confirmed => "Confirmed",
            Self::Declined => "Declined",
            Self::Canceled => "Canceled",
        }
    }

    pub const fn tone(self) -> BadgeTone {
        match self {
            Self::Pending => BadgeTone::Accent,
            Self::Confirmed => BadgeTone::Success,
            Self::Declined => BadgeTone::Danger,
            Self::Canceled => BadgeTone::Neutral,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingAction {
    Accept,
    Decline,
    Cancel,
}

/// The repeat choices of the event editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatChoice {
    #[default]
    None,
    Daily,
    Weekly,
    Monthly,
    Weekdays,
    Yearly,
}

impl RepeatChoice {
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Daily,
        Self::Weekly,
        Self::Monthly,
        Self::Weekdays,
        Self::Yearly,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
            Self::Weekdays => "Weekdays",
            Self::Yearly => "Yearly",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub guests: Vec<String>,
    pub repeat: RepeatChoice,
    pub repeats: bool,
    pub editable: bool,
    pub meeting_url: String,
    pub calendar: String,
    pub account_name: String,
    pub calendar_key: String,
    pub source_id: i64,
    pub color_tone: usize,
    pub day: DayNumber,
    pub start_minute: i32,
    pub end_minute: i32,
    pub all_day: bool,
    pub span: i32,
}

/// One calendar of the real profile, with its account and color.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarRow {
    pub id: i64,
    pub account: i64,
    pub account_name: String,
    pub name: String,
    pub key: String,
    pub tone: usize,
    pub shade: u8,
    pub writable: bool,
    pub primary: bool,
}

/// An account's calendar authorization state, as the store and service know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarAccount {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub tone: usize,
    pub connected: bool,
    pub google: bool,
    pub caldav: bool,
    pub calendarless: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RefreshState {
    pub pending: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventDraft {
    pub editing: Option<String>,
    pub title: TextEdit,
    pub location: TextEdit,
    pub notes: TextEdit,
    pub guests: TextEdit,
    pub repeat: RepeatChoice,
    pub day: DayNumber,
    pub start_minute: i32,
    pub end_minute: i32,
    pub all_day: bool,
}

impl EventDraft {
    pub fn quick(day: DayNumber) -> Self {
        Self {
            editing: None,
            title: TextEdit::new(""),
            location: TextEdit::new(""),
            notes: TextEdit::new(""),
            guests: TextEdit::new(""),
            repeat: RepeatChoice::None,
            day,
            start_minute: 600,
            end_minute: 660,
            all_day: false,
        }
    }

    pub fn from_event(event: &Event) -> Self {
        Self {
            editing: Some(event.id.clone()),
            title: TextEdit::new(event.title.clone()),
            location: TextEdit::new(event.location.clone()),
            notes: TextEdit::new(event.notes.clone()),
            guests: TextEdit::new(event.guests.join(", ")),
            repeat: event.repeat,
            day: event.day,
            start_minute: if event.all_day { 0 } else { event.start_minute },
            end_minute: if event.all_day { 1440 } else { event.end_minute },
            all_day: event.all_day,
        }
    }
}

/// What a pointer drag on a calendar event changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    Move,
    ResizeEnd,
}

/// The live preview of an event drag in the week and day views.
#[derive(Clone, Debug, PartialEq)]
pub struct EventDrag {
    pub event_id: String,
    pub mode: DragMode,
    pub origin_day: DayNumber,
    pub origin_start: i32,
    pub origin_end: i32,
    pub day: DayNumber,
    pub start_minute: i32,
    pub end_minute: i32,
    pub origin_column: usize,
    pub days: Vec<DayNumber>,
    pub day_width: f32,
}

impl EventDrag {
    pub fn changed(&self) -> bool {
        self.day != self.origin_day
            || self.start_minute != self.origin_start
            || self.end_minute != self.origin_end
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Booking {
    pub id: String,
    pub name: String,
    pub email: String,
    pub event_type: String,
    pub start_day: DayNumber,
    pub start_minute: i32,
    pub end_minute: i32,
    pub status: BookingStatus,
    pub location: String,
    pub guests: Vec<String>,
    pub note: String,
    pub canceled_by_host: bool,
    pub tone: usize,
    pub their_time: String,
    pub question: String,
    pub answer: String,
    pub booked_label: String,
}

impl Booking {
    pub fn duration_minutes(&self) -> i32 {
        self.end_minute - self.start_minute
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingGroup {
    pub title: String,
    pub ids: Vec<String>,
}

pub struct CalendarState {
    pub mode: CalendarMode,
    pub view_day: DayNumber,
    pub selected_day: DayNumber,
    pub sidebar_month_day: DayNumber,
    pub today: DayNumber,
    pub first_day: i32,
    pub events: Vec<Event>,
    pub selected_event: Option<String>,
    pub overflow_day: Option<DayNumber>,
    pub now_minute_override: Option<i32>,
    /// Set by Today; the view consumes it and scrolls the week/day grid to the now line.
    pub scroll_to_now: bool,
    /// Laid-out height of the week/day scroll viewport, updated by its layout handler.
    pub scroll_viewport_height: f32,
    pub meeting_link_copied: bool,
    pub draft: Option<EventDraft>,
    pub draft_error: Option<String>,
    /// Window point where the pointer opened the draft, in Rune window points.
    pub draft_anchor: Option<(f32, f32)>,
    /// Laid-out rect of the calendar main body, `[x, y, w, h]` in window points.
    pub calendar_body_rect: [f32; 4],
    /// Laid-out height of the floating detail or draft card, for clamping near the bottom edge.
    pub overlay_height: f32,
    pub drag: Option<EventDrag>,
    pub bookings: Vec<Booking>,
    pub selected_booking: Option<String>,
    pub booking_view: BookingView,
    pub booking_query: TextEdit,
    pub search_query: TextEdit,
    pub hidden_calendars: Vec<String>,
    pub booking_link: String,
    pub booking_link_copied: bool,
    pub status: DataStatus,
    pub real: bool,
    pub calendars: Vec<CalendarRow>,
    pub accounts: Vec<CalendarAccount>,
    pub(crate) next_event_id: usize,
    pub(crate) service: Option<&'static Service>,
    pub(crate) loaded_epoch: u64,
    pub(crate) loaded_range: (DayNumber, usize),
    pub(crate) refresh: Arc<Mutex<RefreshState>>,
    pub(crate) last_error: Option<String>,
    pub(crate) last_bookings: String,
}
