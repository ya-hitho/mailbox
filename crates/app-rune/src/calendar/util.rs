use mailbox_app_core::booking_ui;
use mailbox_app_core::calendar_month::{self, civil_date, day_number, weekday, DayNumber};
use super::types::*;

pub(crate) fn validate_draft(draft: &EventDraft) -> Result<(), &'static str> {
    if draft.title.text.trim().is_empty() {
        return Err("Add a title for the event.");
    }
    if !draft.all_day {
        if draft.start_minute < 0 || draft.end_minute > 1440 {
            return Err("Pick a time inside the day.");
        }
        if draft.end_minute <= draft.start_minute {
            return Err("The end time must be after the start time.");
        }
    }
    Ok(())
}

pub(crate) fn booking_visible(booking: &Booking, view: BookingView, today: DayNumber) -> bool {
    match view {
        BookingView::Upcoming => {
            booking.start_day >= today
                && matches!(booking.status, BookingStatus::Pending | BookingStatus::Confirmed)
        }
        BookingView::Pending => booking.status == BookingStatus::Pending,
        BookingView::Past => booking.start_day < today && booking.status == BookingStatus::Confirmed,
        BookingView::Canceled => {
            matches!(booking.status, BookingStatus::Canceled | BookingStatus::Declined)
        }
    }
}

pub(crate) fn booking_day_kind(date_iso: &str, today_iso: &str) -> &'static str {
    let answer = booking_ui::dispatch(
        "list.dayKind",
        &format!(r#"{{"date":"{date_iso}","today":"{today_iso}"}}"#),
    );
    match answer.as_str() {
        "\"today\"" => "today",
        "\"tomorrow\"" => "tomorrow",
        _ => "other",
    }
}

pub(crate) fn day_group_title(day: DayNumber, today_iso: &str) -> String {
    let kind = booking_day_kind(&iso_date(day), today_iso);
    match kind {
        "today" => format!("Today · {}", long_day_date(day)),
        "tomorrow" => format!("Tomorrow · {}", long_day_date(day)),
        _ => long_day_date(day),
    }
}

pub(crate) fn demo_booking_link() -> String {
    let quoted = booking_ui::dispatch("slug.clean", r#"{"text":"Studio calls"}"#);
    let slug = quoted
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or("studio-calls");
    format!("https://mailbox.example/book/{slug}")
}

pub(crate) fn parse_iso(text: &str) -> Option<DayNumber> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<i32>().ok()?;
    let day = parts.next()?.parse::<i32>().ok()?;
    parts.next().is_none().then(|| day_number(year, month, day))
}

const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August",
    "September", "October", "November", "December",
];
pub(crate) const WEEKDAY_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub(crate) const WEEKDAY_MIN: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
pub(crate) const WEEKDAY_LONG: [&str; 7] = [
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
];

/// Week number relative to January 1 of the day's year (Jan 1 starts week 1).
pub(crate) fn week_number(day: DayNumber) -> i32 {
    let date = civil_date(day);
    let jan_first = day_number(date.year, 1, 1);
    (day - jan_first).div_euclid(7) + 1
}

pub(crate) fn hour_label(hour: i32) -> String {
    let hour = ((hour % 24) + 24) % 24;
    let (display, suffix) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{display} {suffix}")
}

pub(crate) fn clock_short(minute: i32) -> String {
    let minute = minute.clamp(0, 1440);
    let hour = (minute / 60) % 24;
    let minute_part = minute % 60;
    let (display, suffix) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    if minute_part == 0 {
        format!("{display} {suffix}")
    } else {
        format!("{display}:{minute_part:02} {suffix}")
    }
}

pub(crate) fn compact_time_range_minutes(start: i32, end: i32) -> String {
    let start_label = clock_short(start);
    let end_label = clock_short(end);
    let (start_time, start_suffix) = start_label
        .rsplit_once(' ')
        .unwrap_or((start_label.as_str(), ""));
    let (end_time, end_suffix) = end_label
        .rsplit_once(' ')
        .unwrap_or((end_label.as_str(), ""));
    if start_suffix == end_suffix {
        format!("{start_time} – {end_time} {end_suffix}")
    } else {
        format!("{start_label} – {end_label}")
    }
}

pub(crate) fn compact_time_range(event: &Event) -> String {
    if event.all_day {
        "All day".to_string()
    } else {
        compact_time_range_minutes(event.start_minute, event.end_minute)
    }
}

pub(crate) fn month_name(month: i32) -> &'static str {
    MONTH_NAMES[(month - 1).clamp(0, 11) as usize]
}

pub(crate) fn iso_date(day: DayNumber) -> String {
    let date = civil_date(day);
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

pub(crate) fn short_date(day: DayNumber) -> String {
    let date = civil_date(day);
    format!("{} {}", &month_name(date.month)[..3], date.day)
}

pub(crate) fn medium_date(day: DayNumber) -> String {
    let date = civil_date(day);
    format!("{} {}, {}", &month_name(date.month)[..3], date.day, date.year)
}

pub(crate) fn long_day_date(day: DayNumber) -> String {
    let date = civil_date(day);
    format!(
        "{}, {} {}",
        WEEKDAY_LONG[weekday(day) as usize],
        month_name(date.month),
        date.day
    )
}

pub(crate) fn format_minute(minute: i32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub(crate) fn time_range(event: &Event) -> String {
    if event.all_day {
        "All day".to_string()
    } else {
        format!(
            "{} to {}",
            format_minute(event.start_minute),
            format_minute(event.end_minute)
        )
    }
}

pub(crate) fn event_when_label(event: &Event) -> String {
    format!("{}, {}", long_day_date(event.day), time_range(event))
}

pub(crate) fn event_date_label(event: &Event) -> String {
    let span = event.span.max(1);
    if event.all_day && span > 1 {
        format!(
            "{} to {}",
            long_day_date(event.day),
            long_day_date(event.day + span - 1)
        )
    } else {
        long_day_date(event.day)
    }
}

/// Places timed events in side-by-side columns. Each cluster of overlapping events gets as many
/// columns as its busiest moment needs; non-overlapping events stay full width. The result has
/// one `(column, columns)` pair for each input interval, in the input order.
pub(crate) fn pack_timed_columns(intervals: &[(i32, i32)]) -> Vec<(usize, usize)> {
    let count = intervals.len();
    if count == 0 {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&index| {
        let (start, end) = intervals[index];
        (start, std::cmp::Reverse(end))
    });
    let mut placed = vec![(0usize, 1usize); count];
    let mut cluster_start = 0;
    while cluster_start < count {
        let mut cluster_end = cluster_start + 1;
        let mut until = intervals[order[cluster_start]].1;
        while cluster_end < count && intervals[order[cluster_end]].0 < until {
            until = until.max(intervals[order[cluster_end]].1);
            cluster_end += 1;
        }
        let mut lane_ends: Vec<i32> = Vec::new();
        let mut lanes = Vec::with_capacity(cluster_end - cluster_start);
        for &index in &order[cluster_start..cluster_end] {
            let (start, end) = intervals[index];
            let lane = lane_ends
                .iter()
                .position(|&lane_end| lane_end <= start)
                .unwrap_or(lane_ends.len());
            if lane == lane_ends.len() {
                lane_ends.push(end);
            } else {
                lane_ends[lane] = end;
            }
            lanes.push(lane);
        }
        let columns = lane_ends.len().max(1);
        for (offset, &index) in order[cluster_start..cluster_end].iter().enumerate() {
            placed[index] = (lanes[offset], columns);
        }
        cluster_start = cluster_end;
    }
    placed
}

pub(crate) fn first_name(name: &str) -> String {
    name.split_whitespace().next().unwrap_or(name).to_string()
}
