//! Toolkit-free Month view rules: fixed-week day arithmetic, event source selection, day
//! splitting and sorting, and week-row recycling choices for `CalendarMonth.qml`.
//!
//! The QML view keeps item assignment, animation, focus and gesture geometry. This module uses
//! civil day numbers (days since 1970-01-01 in the proleptic Gregorian calendar), the same
//! numbers `Date.UTC(year, month, day) / 86400000` gives for local date parts.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// Days since 1970-01-01 (civil date, no time zone).
pub type DayNumber = i32;

/// A civil calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CivilDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let y = i64::from(year) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> CivilDate {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if month <= 2 { 1 } else { 0 };
    CivilDate {
        year: year as i32,
        month: month as i32,
        day: day as i32,
    }
}

/// The day number of a civil date (year, month 1–12, day 1–31).
pub fn day_number(year: i32, month: i32, day: i32) -> DayNumber {
    days_from_civil(year, month, day) as DayNumber
}

/// The civil date of a day number.
pub fn civil_date(day: DayNumber) -> CivilDate {
    civil_from_days(i64::from(day))
}

/// The weekday of a day number, 0 = Sunday through 6 = Saturday (JS `getDay()`).
pub fn weekday(day: DayNumber) -> u8 {
    (i64::from(day) + 4).rem_euclid(7) as u8
}

/// The start of the week holding `day`, with `first_day` 0 = Sunday.
pub fn start_of_week_day(day: DayNumber, first_day: i32) -> DayNumber {
    let shift = (i32::from(weekday(day)) - first_day).rem_euclid(7);
    day - shift
}

/// The start of the week holding a civil date.
pub fn start_of_week(year: i32, month: i32, day: i32, first_day: i32) -> DayNumber {
    start_of_week_day(day_number(year, month, day), first_day)
}

/// The fixed epoch: the week start before 2001-01-01.
pub fn epoch_day(first_day: i32) -> DayNumber {
    start_of_week_day(day_number(2001, 1, 1), first_day)
}

/// Weeks from the epoch, rounded as `Math.round((day - epoch) / 7)`.
pub fn week_of(day: DayNumber, epoch: DayNumber) -> i32 {
    let diff = i64::from(day) - i64::from(epoch);
    ((2 * diff + 7).div_euclid(14)) as i32
}

/// The day number of a week start.
pub fn week_date(epoch: DayNumber, week: i32) -> DayNumber {
    (i64::from(epoch) + i64::from(week) * 7) as DayNumber
}

fn leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        2 if leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The first day of a month (month 1–12).
pub fn month_first_day(year: i32, month: i32) -> DayNumber {
    day_number(year, month, 1)
}

/// The last day of a month (month 1–12).
pub fn month_last_day(year: i32, month: i32) -> DayNumber {
    day_number(year, month, days_in_month(year, month))
}

/// The first and last day numbers of the focus month.
pub fn focus_range(year: i32, month: i32) -> [DayNumber; 2] {
    [month_first_day(year, month), month_last_day(year, month)]
}

/// Today's day number from its local date parts.
pub fn today_number(year: i32, month: i32, day: i32) -> DayNumber {
    day_number(year, month, day)
}

/// A frame candidate for [`source_choice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCandidate {
    pub start: DayNumber,
    pub has_events: bool,
}

/// Where the events of a week come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SourceChoice {
    Prefer { offset: i32 },
    Frame { offset: i32 },
    Block { week: i32, offset: i32 },
}

/// The day offset into a frame covering 42 days, when `day` is in its middle week.
pub fn frame_offset(day: DayNumber, start: DayNumber) -> Option<i32> {
    let offset = day.checked_sub(start)?;
    (0..=35).contains(&offset).then_some(offset)
}

/// The six-week block week start and day offset for `day` on the fixed grid.
pub fn block_location(day: DayNumber, epoch: DayNumber) -> (i32, i32) {
    let week = week_of(day, epoch);
    let first = week.div_euclid(6) * 6;
    (first, (week - first) * 7)
}

/// Choose the events source: `prefer` when it holds the week, else the frame on the screen,
/// else the six-week block on the fixed grid.
pub fn source_choice(
    day: DayNumber,
    prefer: Option<FrameCandidate>,
    frame: Option<FrameCandidate>,
    epoch: DayNumber,
) -> SourceChoice {
    if let Some(candidate) = prefer {
        if candidate.has_events {
            if let Some(offset) = frame_offset(day, candidate.start) {
                return SourceChoice::Prefer { offset };
            }
        }
    }
    if let Some(candidate) = frame {
        if candidate.has_events {
            if let Some(offset) = frame_offset(day, candidate.start) {
                return SourceChoice::Frame { offset };
            }
        }
    }
    let (week, offset) = block_location(day, epoch);
    SourceChoice::Block { week, offset }
}

fn one() -> i32 {
    1
}

/// One event as QML passes it to [`days_of`]. `index` is the caller's event identity.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthEvent {
    #[serde(default)]
    pub index: usize,
    pub day: i32,
    #[serde(default = "one")]
    pub span: i32,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub start_minute: f64,
    #[serde(default)]
    pub title: String,
}

fn compare_titles(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

fn compare_events(a: &MonthEvent, b: &MonthEvent) -> Ordering {
    b.all_day
        .cmp(&a.all_day)
        .then_with(|| a.start_minute.total_cmp(&b.start_minute))
        .then_with(|| compare_titles(&a.title, &b.title))
}

/// Split filtered events across the seven days of a source, sorted all-day first, then by
/// start minute, then by title. The returned values are the events' `index` values.
pub fn days_of(events: &[MonthEvent], offset: i32) -> [Vec<usize>; 7] {
    days_of_matching(events, offset, |_| true)
}

/// [`days_of`] with a predicate for events that show.
pub fn days_of_matching<P: Fn(&MonthEvent) -> bool>(
    events: &[MonthEvent],
    offset: i32,
    matches: P,
) -> [Vec<usize>; 7] {
    let mut lanes: [Vec<usize>; 7] = std::array::from_fn(|_| Vec::new());
    for (position, event) in events.iter().enumerate() {
        if !matches(event) {
            continue;
        }
        let from = event.day.max(offset);
        let to = event
            .day
            .saturating_add(event.span)
            .min(offset.saturating_add(7));
        if from >= to {
            continue;
        }
        let start = usize::try_from(from - offset).unwrap_or(7).min(7);
        let end = usize::try_from(to - offset).unwrap_or(7).min(7);
        for lane in &mut lanes[start..end] {
            lane.push(position);
        }
    }
    for lane in &mut lanes {
        lane.sort_by(|&a, &b| compare_events(&events[a], &events[b]));
    }
    std::array::from_fn(|lane| {
        lanes[lane]
            .iter()
            .map(|&position| events[position].index)
            .collect()
    })
}

/// The recycling state of a week row, as QML passes it to the row helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowState {
    pub week: i32,
    pub stamp: i32,
    pub pending: bool,
    pub seen: i32,
}

/// Whether `row` shows `week` with current data.
pub fn row_current(row: &RowState, week: i32, revision: i32, data_epoch: i32) -> bool {
    row.week == week
        && row.stamp == revision
        && (!row.pending || row.seen == data_epoch)
}

/// The first row showing `week` with current data, or `None`.
pub fn row_for(rows: &[RowState], week: i32, revision: i32) -> Option<usize> {
    rows.iter()
        .position(|row| row.week == week && row.stamp == revision && !row.pending)
}

/// The row of `rows` to give `week`: a row already holding that week outside `keep`, else the
/// row outside `keep` farthest from `centre` (the earliest on a tie).
pub fn spare_row(rows: &[RowState], week: i32, keep: &[usize], centre: f64) -> Option<usize> {
    if let Some(index) = rows
        .iter()
        .enumerate()
        .find(|(index, row)| row.week == week && !keep.contains(index))
        .map(|(index, _)| index)
    {
        return Some(index);
    }
    let mut best: Option<(usize, f64)> = None;
    for (index, row) in rows.iter().enumerate() {
        if keep.contains(&index) {
            continue;
        }
        let distance = (f64::from(row.week) - centre).abs();
        if best.is_none_or(|(_, best_distance)| distance > best_distance) {
            best = Some((index, distance));
        }
    }
    best.map(|(index, _)| index)
}

/// Rows holding current data in `[lo, hi)`.
pub fn kept_rows(
    rows: &[RowState],
    lo: i32,
    hi: i32,
    revision: i32,
    data_epoch: i32,
) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            row.week >= lo && row.week < hi && row_current(row, row.week, revision, data_epoch)
        })
        .map(|(index, _)| index)
        .collect()
}

/// The weeks of `[lo, hi)` not held by `kept`, sorted by distance from `centre` (ascending on a
/// tie).
pub fn missing_weeks(
    rows: &[RowState],
    kept: &[usize],
    lo: i32,
    hi: i32,
    centre: f64,
) -> Vec<i32> {
    let mut missing: Vec<i32> = (lo..hi)
        .filter(|week| {
            !kept
                .iter()
                .any(|&index| rows.get(index).is_some_and(|row| row.week == *week))
        })
        .collect();
    missing.sort_by(|a, b| {
        (f64::from(*a) - centre)
            .abs()
            .total_cmp(&(f64::from(*b) - centre).abs())
    });
    missing
}

/// The row and week assignments for a six-week `fill`.
pub fn fill_plan(
    rows: &[RowState],
    top: i32,
    revision: i32,
    data_epoch: i32,
) -> Vec<(usize, i32)> {
    let mut keep = Vec::new();
    let mut kept_weeks = Vec::new();
    for week in top..top + 6 {
        if let Some(index) = rows
            .iter()
            .position(|row| row_current(row, week, revision, data_epoch))
        {
            keep.push(index);
            kept_weeks.push(week);
        }
    }
    let mut assignments = Vec::new();
    for week in top..top + 6 {
        if kept_weeks.contains(&week) {
            continue;
        }
        let Some(index) = spare_row(rows, week, &keep, f64::from(top) + 2.5) else {
            break;
        };
        assignments.push((index, week));
        keep.push(index);
        kept_weeks.push(week);
    }
    assignments
}

/// The next main-row assignment for `prepare`: the closest missing week and the row to give it.
pub fn row_need(
    rows: &[RowState],
    lo: i32,
    hi: i32,
    centre: f64,
    revision: i32,
    data_epoch: i32,
) -> Option<(usize, i32)> {
    let kept = kept_rows(rows, lo, hi, revision, data_epoch);
    let missing = missing_weeks(rows, &kept, lo, hi, centre);
    let week = *missing.first()?;
    spare_row(rows, week, &kept, centre).map(|index| (index, week))
}

/// The next side-group assignment for `prepare`: the first missing week in `[top, top+height)`
/// that has a spare row, or `None`.
pub fn group_need(
    rows: &[RowState],
    top: i32,
    height: i32,
    centre: f64,
    revision: i32,
    data_epoch: i32,
) -> Option<(usize, i32)> {
    let kept = kept_rows(rows, top, top + height, revision, data_epoch);
    for week in top..top + height {
        if kept
            .iter()
            .any(|&index| rows.get(index).is_some_and(|row| row.week == week))
        {
            continue;
        }
        let Some(index) = spare_row(rows, week, &kept, centre) else {
            break;
        };
        return Some((index, week));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_day_numbers_match_date_utc() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_number(1969, 12, 31), -1);
        assert_eq!(day_number(2000, 1, 1), 10957);
        assert_eq!(day_number(2001, 1, 1), 11323);
        assert_eq!(day_number(2024, 2, 29), 19782);
        assert_eq!(day_number(2026, 10, 26), 20752);
        assert_eq!(day_number(2026, 11, 12), 20769);
        assert_eq!(civil_date(0), CivilDate { year: 1970, month: 1, day: 1 });
        assert_eq!(civil_date(-1), CivilDate { year: 1969, month: 12, day: 31 });
        assert_eq!(
            civil_date(20769),
            CivilDate { year: 2026, month: 11, day: 12 }
        );
        for day in [-1000, -1, 0, 10957, 19782, 20769, 40000] {
            let date = civil_date(day);
            assert_eq!(day_number(date.year, date.month, date.day), day);
        }
    }

    #[test]
    fn weekday_matches_js_get_day() {
        assert_eq!(weekday(day_number(1970, 1, 1)), 4);
        assert_eq!(weekday(day_number(2000, 1, 1)), 6);
        assert_eq!(weekday(day_number(2001, 1, 1)), 1);
        assert_eq!(weekday(day_number(2026, 11, 12)), 4);
        assert_eq!(weekday(day_number(1969, 12, 31)), 3);
    }

    #[test]
    fn week_start_follows_first_day() {
        let thursday = day_number(2026, 11, 12);
        assert_eq!(start_of_week_day(thursday, 1), day_number(2026, 11, 9));
        assert_eq!(start_of_week_day(thursday, 0), day_number(2026, 11, 8));
        assert_eq!(start_of_week_day(thursday, 4), thursday);
        assert_eq!(start_of_week(2026, 11, 12, 1), day_number(2026, 11, 9));
        assert_eq!(start_of_week(2026, 11, 12, 6), day_number(2026, 11, 7));
    }

    #[test]
    fn fixed_epoch_and_week_numbers() {
        assert_eq!(epoch_day(1), 11323);
        assert_eq!(epoch_day(0), 11322);
        assert_eq!(epoch_day(4), 11319);
        let epoch = epoch_day(1);
        assert_eq!(week_of(day_number(2026, 10, 26), epoch), 1347);
        assert_eq!(week_date(epoch, 1347), day_number(2026, 10, 26));
        assert_eq!(week_of(day_number(2001, 1, 1), epoch), 0);
        assert_eq!(week_of(day_number(2000, 12, 25), epoch), -1);
        assert_eq!(week_of(day_number(2001, 1, 5), epoch), 1);
        // JS Math.round: +4 days rounds up, -3 days rounds down.
        let start = day_number(2026, 11, 9);
        assert_eq!(week_of(start + 3, epoch), week_of(start, epoch));
        assert_eq!(week_of(start + 4, epoch), week_of(start, epoch) + 1);
        assert_eq!(week_of(start - 3, epoch), week_of(start, epoch));
        assert_eq!(week_of(start - 4, epoch), week_of(start, epoch) - 1);
    }

    #[test]
    fn focus_range_is_first_and_last_of_month() {
        assert_eq!(
            focus_range(2026, 11),
            [day_number(2026, 11, 1), day_number(2026, 11, 30)]
        );
        assert_eq!(
            focus_range(2024, 2),
            [day_number(2024, 2, 1), day_number(2024, 2, 29)]
        );
        assert_eq!(
            focus_range(2026, 2),
            [day_number(2026, 2, 1), day_number(2026, 2, 28)]
        );
        assert_eq!(
            focus_range(2026, 12),
            [day_number(2026, 12, 1), day_number(2026, 12, 31)]
        );
        assert_eq!(today_number(2026, 11, 12), day_number(2026, 11, 12));
    }

    #[test]
    fn source_prefers_frame_then_screen_then_block() {
        let epoch = epoch_day(1);
        let start = day_number(2026, 10, 26);
        assert_eq!(frame_offset(start, start), Some(0));
        assert_eq!(frame_offset(start + 35, start), Some(35));
        assert_eq!(frame_offset(start - 1, start), None);
        assert_eq!(frame_offset(start + 36, start), None);

        let prefer = FrameCandidate {
            start,
            has_events: true,
        };
        let screen = FrameCandidate {
            start: start + 7,
            has_events: true,
        };
        assert_eq!(
            source_choice(start + 1, Some(prefer), Some(screen), epoch),
            SourceChoice::Prefer { offset: 1 }
        );
        // prefer holds no events: use the screen frame.
        let empty_prefer = FrameCandidate {
            start,
            has_events: false,
        };
        assert_eq!(
            source_choice(start + 8, Some(empty_prefer), Some(screen), epoch),
            SourceChoice::Frame { offset: 1 }
        );
        // Neither frame holds the week: use the fixed grid block.
        let old = FrameCandidate {
            start: start - 14,
            has_events: true,
        };
        assert_eq!(
            source_choice(start, Some(prefer), Some(old), epoch),
            SourceChoice::Prefer { offset: 0 }
        );
        let far = start + 36;
        assert_eq!(
            source_choice(far, Some(prefer), Some(old), epoch),
            SourceChoice::Block {
                week: 1350,
                offset: 14
            }
        );
        // Negative weeks use floor division into six-week blocks.
        let before = week_date(epoch, -7);
        assert_eq!(
            source_choice(before, None, None, epoch),
            SourceChoice::Block {
                week: -12,
                offset: 35
            }
        );
    }

    fn event(index: usize, day: i32, span: i32, all_day: bool, minute: f64, title: &str) -> MonthEvent {
        MonthEvent {
            index,
            day,
            span,
            all_day,
            start_minute: minute,
            title: title.into(),
        }
    }

    #[test]
    fn days_of_splits_spans_sorts_and_filters() {
        let events = vec![
            event(0, 0, 1, false, 600.0, "Beta"),
            event(1, 0, 1, false, 540.0, "Alpha"),
            event(2, 0, 3, true, 0.0, "Trip"),
            event(3, -1, 2, false, 60.0, "Before"),
            event(4, 6, 2, false, 30.0, "After"),
            event(5, 1, 1, false, 540.0, "Alpha"),
        ];
        let days = days_of(&events, 0);
        assert_eq!(days[0], vec![2, 3, 1, 0]);
        assert_eq!(days[1], vec![2, 5]);
        assert_eq!(days[2], vec![2]);
        assert!(days[3..6].iter().all(Vec::is_empty));
        assert_eq!(days[6], vec![4]);

        // Offset 1: day 0 events are before the source, day 1 and 2 stay, day 6 spans to day 7.
        let days = days_of(&events, 1);
        assert_eq!(days[0], vec![2, 5]);
        assert_eq!(days[1], vec![2]);
        assert!(days[2..5].iter().all(Vec::is_empty));
        assert_eq!(days[5], vec![4]);
        assert_eq!(days[6], vec![4]);

        // A predicate filters before splitting.
        let days = days_of_matching(&events, 0, |e| e.index != 2);
        assert_eq!(days[0], vec![3, 1, 0]);
        assert_eq!(days[1], vec![5]);
    }

    #[test]
    fn days_of_sort_order_is_all_day_minute_title() {
        let events = vec![
            event(0, 0, 1, false, 600.0, "Same"),
            event(1, 0, 1, false, 600.0, "Alpha"),
            event(2, 0, 1, true, 720.0, "Zebra"),
            event(3, 0, 1, false, 500.0, "Later"),
        ];
        let days = days_of(&events, 0);
        assert_eq!(days[0], vec![2, 3, 1, 0]);
    }

    #[test]
    fn row_current_and_row_for_check_stamp_and_pending() {
        let row = RowState {
            week: 10,
            stamp: 3,
            pending: true,
            seen: 2,
        };
        assert!(row_current(&row, 10, 3, 2));
        assert!(!row_current(&row, 10, 3, 1));
        assert!(!row_current(&row, 10, 4, 2));
        assert!(!row_current(&row, 11, 3, 2));
        let fresh = RowState {
            pending: false,
            seen: 0,
            ..row
        };
        assert!(row_current(&fresh, 10, 3, 99));
        assert_eq!(row_for(&[row, fresh], 10, 3), Some(1));
        assert_eq!(row_for(&[row, fresh], 10, 4), None);
        assert_eq!(row_for(&[row], 10, 3), None);
    }

    #[test]
    fn spare_prefers_week_then_farthest_with_keep() {
        let rows = vec![
            RowState { week: 0, stamp: 0, pending: true, seen: 0 },
            RowState { week: 5, stamp: 0, pending: true, seen: 0 },
            RowState { week: 3, stamp: 0, pending: true, seen: 0 },
        ];
        // Row 1 still holds the wanted week and is not kept: take it.
        assert_eq!(spare_row(&rows, 5, &[], 2.5), Some(1));
        // Wanted week is held only by a kept row: take the farthest from 2.5 (row 0, week 0).
        assert_eq!(spare_row(&rows, 5, &[1], 2.5), Some(0));
        // Tie: week 0 and week 5 are both 2.5 from centre 2.5; the earlier row wins.
        let tied = vec![
            RowState { week: 0, stamp: 0, pending: true, seen: 0 },
            RowState { week: 5, stamp: 0, pending: true, seen: 0 },
        ];
        assert_eq!(spare_row(&tied, 9, &[], 2.5), Some(0));
        assert_eq!(spare_row(&rows, 9, &[0, 1, 2], 2.5), None);
    }

    #[test]
    fn fill_plan_keeps_current_rows_and_assigns_missing() {
        let base = |week| RowState { week, stamp: 1, pending: false, seen: 0 };
        let rows = vec![base(10), base(12), base(20), base(21), base(22), base(23)];
        let plan = fill_plan(&rows, 10, 1, 0);
        // Weeks 10 and 12 are current; missing 11,13,14,15 take rows farthest from 12.5.
        assert_eq!(
            plan,
            vec![(5, 11), (4, 13), (3, 14), (2, 15)]
        );
        // Fewer rows than missing weeks: the plan stops when no row is free.
        let rows = vec![base(10), base(11)];
        let plan = fill_plan(&rows, 10, 1, 0);
        assert!(plan.is_empty());
    }

    #[test]
    fn row_need_chooses_closest_missing_week() {
        let row = |week| RowState { week, stamp: 1, pending: false, seen: 0 };
        // Range [-2, 4): kept -2,0,1,2,3; missing -1 takes the only free row.
        let rows = vec![row(-2), row(0), row(1), row(2), row(3), row(4)];
        assert_eq!(row_need(&rows, -2, 4, 1.5, 1, 0), Some((5, -1)));
        // Missing 4 and 5 in [0,6); centre 3 picks 4 (distance 1), spare row 5 is farthest.
        let rows = vec![row(0), row(1), row(2), row(3), row(8), row(9)];
        assert_eq!(row_need(&rows, 0, 6, 3.0, 1, 0), Some((5, 4)));
        // Missing week but every row is kept (duplicate week): no spare -> None.
        let rows = vec![row(0), row(0), row(1), row(2), row(3), row(4)];
        assert_eq!(row_need(&rows, 0, 6, 3.0, 1, 0), None);
    }

    #[test]
    fn group_need_takes_first_missing_week_with_a_spare() {
        let row = |week| RowState { week, stamp: 1, pending: false, seen: 0 };
        let rows = vec![row(10), row(12), row(13), row(14), row(15), row(16)];
        // 11 is missing, row 0 still holds 10 (kept) so take farthest from 12.5 excluding kept.
        let need = group_need(&rows, 10, 6, 12.5, 1, 0);
        assert!(need.is_some());
        let (index, week) = need.unwrap();
        assert_eq!(week, 11);
        assert!(![0].contains(&index));
        // Every week current: nothing to do.
        let rows = (10..16).map(row).collect::<Vec<_>>();
        assert_eq!(group_need(&rows, 10, 6, 12.5, 1, 0), None);
        // All rows kept and a missing week: spare is None, so the loop breaks.
        let rows = vec![row(10), row(11), row(12), row(13), row(14)];
        let need = group_need(&rows, 10, 6, 12.5, 1, 0);
        assert_eq!(need, None);
    }
}
