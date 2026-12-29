use mailbox_app_core::calendar_month::DayNumber;
use mailbox_ui_rune::primitives::BadgeTone;
use mailbox_ui_rune::Palette;
use rune::TextEdit;

pub(crate) const MONTH_ROWS: usize = 6;
pub(crate) const FIRST_DAY: i32 = 1;
pub(crate) const SIDE_WIDTH: f32 = 240.0;
pub(crate) const DETAIL_WIDTH: f32 = 340.0;
pub(crate) const BOOKING_LIST_WIDTH: f32 = 340.0;
pub(crate) const WEEK_START_HOUR: i32 = 8;
pub(crate) const WEEK_END_HOUR: i32 = 24;
pub(crate) const WEEK_HOUR_HEIGHT: f32 = 50.0;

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

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub meeting_url: String,
    pub calendar: String,
    pub color_tone: usize,
    pub day: DayNumber,
    pub start_minute: i32,
    pub end_minute: i32,
    pub all_day: bool,
    pub span: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventDraft {
    pub editing: Option<String>,
    pub title: TextEdit,
    pub location: TextEdit,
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
            day: event.day,
            start_minute: if event.all_day { 0 } else { event.start_minute },
            end_minute: if event.all_day { 1440 } else { event.end_minute },
            all_day: event.all_day,
        }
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
    pub meeting_link_copied: bool,
    pub draft: Option<EventDraft>,
    pub draft_error: Option<String>,
    pub bookings: Vec<Booking>,
    pub selected_booking: Option<String>,
    pub booking_view: BookingView,
    pub booking_query: TextEdit,
    pub search_query: TextEdit,
    pub hidden_calendars: Vec<String>,
    pub booking_link: String,
    pub booking_link_copied: bool,
    pub status: DataStatus,
    pub(crate) next_event_id: usize,
}
