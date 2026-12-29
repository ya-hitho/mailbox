//! `CalendarMonthCore`: the QML adapter for `mailbox_app_core::calendar_month`.
//!
//! The date arithmetic, event splitting/sorting and week-row choices live in `app-core`. This
//! bridge only converts arguments and JSON; `CalendarMonth.qml` keeps row item assignment,
//! animations, focus and gesture orchestration.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type CalendarMonthCore = super::CalendarMonthCoreRust;

        #[qinvokable]
        #[cxx_name = "dayNumber"]
        fn day_number(&self, year: i32, month: i32, day: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "startOfWeek"]
        fn start_of_week(&self, year: i32, month: i32, day: i32, first_day: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "epochDay"]
        fn epoch_day(&self, first_day: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "weekOf"]
        fn week_of(&self, day: i32, epoch: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "weekDate"]
        fn week_date(&self, epoch: i32, week: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "monthFirst"]
        fn month_first(&self, year: i32, month: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "monthLast"]
        fn month_last(&self, year: i32, month: i32) -> i32;

        #[qinvokable]
        fn source(
            &self,
            day: i32,
            prefer_start: i32,
            prefer_has_events: bool,
            frame_start: i32,
            frame_has_events: bool,
            epoch: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "daysOf"]
        fn days_of(&self, events_json: &QString, offset: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "rowCurrent"]
        fn row_current(
            &self,
            week: i32,
            stamp: i32,
            pending: bool,
            seen: i32,
            target_week: i32,
            revision: i32,
            data_epoch: i32,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "rowFor"]
        fn row_for(&self, rows_json: &QString, week: i32, revision: i32) -> i32;
        #[qinvokable]
        fn spare(
            &self,
            rows_json: &QString,
            week: i32,
            keep_json: &QString,
            centre: f64,
        ) -> i32;
        #[qinvokable]
        #[cxx_name = "fillPlan"]
        fn fill_plan(
            &self,
            rows_json: &QString,
            top: i32,
            revision: i32,
            data_epoch: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "rowNeed"]
        fn row_need(
            &self,
            rows_json: &QString,
            lo: i32,
            hi: i32,
            centre: f64,
            revision: i32,
            data_epoch: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "groupNeed"]
        fn group_need(
            &self,
            rows_json: &QString,
            top: i32,
            height: i32,
            centre: f64,
            revision: i32,
            data_epoch: i32,
        ) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::calendar_month as rules;

#[derive(Default)]
pub struct CalendarMonthCoreRust;

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn rows(json: &QString) -> Vec<rules::RowState> {
    serde_json::from_str(&json.to_string()).unwrap_or_default()
}

fn pair(need: Option<(usize, i32)>) -> QString {
    match need {
        Some((row, week)) => text(
            serde_json::to_string(&(row, week))
                .unwrap_or_else(|_| format!("[{row},{week}]")),
        ),
        None => QString::default(),
    }
}

impl qobject::CalendarMonthCore {
    fn day_number(&self, year: i32, month: i32, day: i32) -> i32 {
        rules::day_number(year, month, day)
    }

    fn start_of_week(&self, year: i32, month: i32, day: i32, first_day: i32) -> i32 {
        rules::start_of_week(year, month, day, first_day)
    }

    fn epoch_day(&self, first_day: i32) -> i32 {
        rules::epoch_day(first_day)
    }

    fn week_of(&self, day: i32, epoch: i32) -> i32 {
        rules::week_of(day, epoch)
    }

    fn week_date(&self, epoch: i32, week: i32) -> i32 {
        rules::week_date(epoch, week)
    }

    fn month_first(&self, year: i32, month: i32) -> i32 {
        rules::month_first_day(year, month)
    }

    fn month_last(&self, year: i32, month: i32) -> i32 {
        rules::month_last_day(year, month)
    }

    fn source(
        &self,
        day: i32,
        prefer_start: i32,
        prefer_has_events: bool,
        frame_start: i32,
        frame_has_events: bool,
        epoch: i32,
    ) -> QString {
        let prefer = prefer_has_events.then_some(rules::FrameCandidate {
            start: prefer_start,
            has_events: true,
        });
        let frame = frame_has_events.then_some(rules::FrameCandidate {
            start: frame_start,
            has_events: true,
        });
        let choice = rules::source_choice(day, prefer, frame, epoch);
        text(serde_json::to_string(&choice).unwrap_or_default())
    }

    fn days_of(&self, events_json: &QString, offset: i32) -> QString {
        let events: Vec<rules::MonthEvent> =
            serde_json::from_str(&events_json.to_string()).unwrap_or_default();
        let days = rules::days_of(&events, offset);
        text(
            serde_json::to_string(&days)
                .unwrap_or_else(|_| "[[],[],[],[],[],[],[]]".to_string()),
        )
    }

    fn row_current(
        &self,
        week: i32,
        stamp: i32,
        pending: bool,
        seen: i32,
        target_week: i32,
        revision: i32,
        data_epoch: i32,
    ) -> bool {
        rules::row_current(
            &rules::RowState {
                week,
                stamp,
                pending,
                seen,
            },
            target_week,
            revision,
            data_epoch,
        )
    }

    fn row_for(&self, rows_json: &QString, week: i32, revision: i32) -> i32 {
        rules::row_for(&rows(rows_json), week, revision).map_or(-1, |index| index as i32)
    }

    fn spare(
        &self,
        rows_json: &QString,
        week: i32,
        keep_json: &QString,
        centre: f64,
    ) -> i32 {
        let keep: Vec<usize> = serde_json::from_str(&keep_json.to_string()).unwrap_or_default();
        rules::spare_row(&rows(rows_json), week, &keep, centre).map_or(-1, |index| index as i32)
    }

    fn fill_plan(
        &self,
        rows_json: &QString,
        top: i32,
        revision: i32,
        data_epoch: i32,
    ) -> QString {
        let plan = rules::fill_plan(&rows(rows_json), top, revision, data_epoch);
        text(serde_json::to_string(&plan).unwrap_or_else(|_| "[]".to_string()))
    }

    fn row_need(
        &self,
        rows_json: &QString,
        lo: i32,
        hi: i32,
        centre: f64,
        revision: i32,
        data_epoch: i32,
    ) -> QString {
        pair(rules::row_need(
            &rows(rows_json),
            lo,
            hi,
            centre,
            revision,
            data_epoch,
        ))
    }

    fn group_need(
        &self,
        rows_json: &QString,
        top: i32,
        height: i32,
        centre: f64,
        revision: i32,
        data_epoch: i32,
    ) -> QString {
        pair(rules::group_need(
            &rows(rows_json),
            top,
            height,
            centre,
            revision,
            data_epoch,
        ))
    }
}
