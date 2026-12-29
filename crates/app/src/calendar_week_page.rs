//! `CalendarWeekPageCore`: the QML adapter for `mailbox_app_core::calendar_week_page`.
//!
//! The page's business rules live in `app-core`. This bridge only converts strings and numbers;
//! `CalendarWeekPage.qml` keeps the item tree, focus, timers, dialogs, animations and view
//! geometry.

// QML passes the page state as separate arguments to the bridge.
#![allow(clippy::too_many_arguments)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type CalendarWeekPageCore = super::CalendarWeekPageCoreRust;

        #[qinvokable]
        #[cxx_name = "focusNavigationToggle"]
        fn focus_navigation_toggle(&self, compact: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "focusDestination"]
        fn focus_destination(
            &self,
            compact: bool,
            navigation_open: bool,
            docked: bool,
            sidebar_expanded: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "toggleNavigationPlan"]
        fn toggle_navigation_plan(
            &self,
            active_page: bool,
            embedded: bool,
            docked: bool,
            navigation_open: bool,
            sidebar_expanded: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "closeNavigationPlan"]
        fn close_navigation_plan(
            &self,
            navigation_open: bool,
            active_page: bool,
            return_usable: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceFocusPlan"]
        fn workspace_focus_plan(
            &self,
            active_page: bool,
            workspace_usable: bool,
            compact: bool,
            navigation_open: bool,
            docked: bool,
            sidebar_expanded: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "restoreAfterSettingsReopen"]
        fn restore_after_settings_reopen(
            &self,
            settings_from_navigation: bool,
            docked: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "afterSettingsPlan"]
        fn after_settings_plan(
            &self,
            active_page: bool,
            settings_footer_opener: bool,
            has_app_rail: bool,
            workspace_usable: bool,
            compact: bool,
            navigation_open: bool,
            docked: bool,
            sidebar_expanded: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "leavePreparePlan"]
        fn leave_prepare_plan(
            &self,
            leave_approved: bool,
            destination: &QString,
            navigation_open: bool,
            focus_object_name: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "changeViewPlan"]
        fn change_view_plan(
            &self,
            current_mode: &QString,
            requested_mode: &QString,
            immediate: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "dataStart"]
        fn data_start(
            &self,
            view_mode: &QString,
            year: i32,
            month: i32,
            day: i32,
            first_day: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "stepDate"]
        fn step_date(
            &self,
            view_mode: &QString,
            year: i32,
            month: i32,
            day: i32,
            step: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "goTodayScrollToNow"]
        fn go_today_scroll_to_now(&self, view_mode: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "goTodayScrollNow"]
        fn go_today_scroll_now(
            &self,
            scroll_to_now: bool,
            view_mode: &QString,
            today: &QString,
            frame_mode: &QString,
            frame_start: &QString,
            first_day: i32,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "commitScrolls"]
        fn commit_scrolls(
            &self,
            scroll_to_now: bool,
            next_mode: &QString,
            view_mode: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "shiftDaysPlan"]
        fn shift_days_plan(
            &self,
            shown_mode: &QString,
            frame_start: &QString,
            frame_first: i32,
            view_date: &QString,
            days: i32,
            settled: bool,
            first_day: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "shiftWeeksPlan"]
        fn shift_weeks_plan(
            &self,
            shown_mode: &QString,
            frame_start: &QString,
            requested_start: &QString,
            view_date: &QString,
            weeks: i32,
            kind: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "dayColumn"]
        fn day_column(&self, date: &QString, range_start: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "weeksToSync"]
        fn weeks_to_sync(&self, start: &QString, view_mode: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openDayAction"]
        fn open_day_action(&self, view_mode: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "scopedAccounts"]
        fn scoped_accounts(&self, accounts_json: &QString, scope: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "syncAccounts"]
        fn sync_accounts(&self, accounts_json: &QString, scope: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "connectAccounts"]
        fn connect_accounts(&self, accounts_json: &QString, scope: &QString) -> QString;
        #[qinvokable]
        fn calendarless(&self, accounts_json: &QString, scope: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "calendarlessScope"]
        fn calendarless_scope(&self, accounts_json: &QString, scope: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "offAccounts"]
        fn off_accounts(&self, accounts_json: &QString, connecting_key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "calendarAccounts"]
        fn calendar_accounts(
            &self,
            accounts_json: &QString,
            connecting_key: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarAccounts"]
        fn sidebar_accounts(&self, accounts_json: &QString, connecting_key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "calendarsAvailable"]
        fn calendars_available(&self, accounts_json: &QString, scope: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "writableCalendars"]
        fn writable_calendars(&self, accounts_json: &QString, scope: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "defaultCalendarIndex"]
        fn default_calendar_index(&self, choices_json: &QString, scope: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "scopeName"]
        fn scope_name(&self, accounts_json: &QString, scope: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountOf"]
        fn account_of(&self, accounts_json: &QString, key: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "chooseScopePlan"]
        fn choose_scope_plan(
            &self,
            accounts_json: &QString,
            key: &QString,
            current_scope: &QString,
            open_groups_json: &QString,
            account_scope: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "accountScopePlan"]
        fn account_scope_plan(
            &self,
            accounts_json: &QString,
            scope: &QString,
            account_scope: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "showOnly"]
        fn show_only(&self, accounts_json: &QString, hidden_json: &QString, key: &QString)
        -> QString;
        #[qinvokable]
        #[cxx_name = "toggleCalendar"]
        fn toggle_calendar(&self, hidden_json: &QString, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "scopeMissing"]
        fn scope_missing(
            &self,
            accounts_json: &QString,
            scope: &QString,
            week_start_date: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "busyDays"]
        fn busy_days(&self, events_json: &QString, length: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "reconnectedAccounts"]
        fn reconnected_accounts(
            &self,
            accounts_json: &QString,
            scope: &QString,
            states_json: &QString,
            previous_offline_json: &QString,
            offline_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "searchText"]
        fn search_text(&self, text: &QString) -> QString;
        #[qinvokable]
        fn matches(
            &self,
            search: &QString,
            title: &QString,
            location: &QString,
            calendar: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "draftCreate"]
        fn draft_create(
            &self,
            calendar: &QString,
            year: i32,
            month: i32,
            day: i32,
            first: i32,
            last: i32,
            fields_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "draftEdit"]
        fn draft_edit(&self, calendar: &QString, fields_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "createOnDatePlan"]
        fn create_on_date_plan(
            &self,
            active_page: bool,
            has_default_calendar: bool,
            creating: bool,
            editing: bool,
            draft_available: bool,
            has_retained: bool,
            date: &QString,
            range_start: &QString,
            minute: f64,
            anchor_present: bool,
            shown_mode: &QString,
            first_visible_day: i32,
            day_count: i32,
            has_front: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openQuickCreateAction"]
        fn open_quick_create_action(
            &self,
            draft_available: bool,
            has_default_calendar: bool,
            has_retained: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "resumeDraftPlan"]
        fn resume_draft_plan(
            &self,
            draft_json: &QString,
            active_page: bool,
            suspending: bool,
            draft_available: bool,
            scope: &QString,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "canShowDetails"]
        fn can_show_details(
            &self,
            event_present: bool,
            editing: bool,
            creating: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "canShowMenu"]
        fn can_show_menu(
            &self,
            creating: bool,
            editing: bool,
            action_panel_visible: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "eventActions"]
        fn event_actions(&self, occurrence_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "canMove"]
        fn can_move(&self, editable: bool, cancelled: bool, guests_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "invokeActionPlan"]
        fn invoke_action_plan(
            &self,
            occurrence_json: &QString,
            action: &QString,
            creating: bool,
            editing: bool,
            action_panel_visible: bool,
            draft_available: bool,
            has_retained: bool,
            details_visible: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "conflictChoiceRecord"]
        fn conflict_choice_record(&self, event_json: &QString, keep: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "undoConflictRecord"]
        fn undo_conflict_record(&self, choice_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "conflictChoicePlan"]
        fn conflict_choice_plan(
            &self,
            choice_json: &QString,
            state: &QString,
            shown: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "announceConflictsPlan"]
        fn announce_conflicts_plan(&self, found_json: &QString, events_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "moveEventPayload"]
        fn move_event_payload(&self, event_json: &QString, start_ms: f64, end_ms: f64)
        -> QString;
        #[qinvokable]
        #[cxx_name = "eventCreatedPlan"]
        fn event_created_plan(
            &self,
            stored_kind: &QString,
            panel_matches: bool,
            panel_deleting: bool,
            panel_removing: bool,
            error: &QString,
            has_settle_key: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "writeKindOrRefresh"]
        fn write_kind_or_refresh(&self, kind: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openBookingPlan"]
        fn open_booking_plan(
            &self,
            view: &QString,
            active_page: bool,
            embedded: bool,
            details_visible: bool,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "zoomLimits"]
        fn zoom_limits(&self, view_mode: &QString, hour_zoom: f64, max_hour_zoom: i32)
        -> QString;
        #[qinvokable]
        #[cxx_name = "zoomApplyPlan"]
        fn zoom_apply_plan(
            &self,
            view_mode: &QString,
            hour_zoom: f64,
            max_hour_zoom: i32,
            steps: f64,
            has_date: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "zoomReleaseSteps"]
        fn zoom_release_steps(&self, steps: f64, commit: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "isRepeated"]
        fn is_repeated(
            &self,
            last_name: &QString,
            last_at: f64,
            now: f64,
            rate: f64,
            name: &QString,
        ) -> bool;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::calendar_week_page as rules;

#[derive(Default)]
pub struct CalendarWeekPageCoreRust;

fn text(value: &str) -> QString {
    QString::from(value)
}

impl qobject::CalendarWeekPageCore {
    fn focus_navigation_toggle(&self, compact: bool) -> QString {
        text(rules::focus_navigation_toggle(compact))
    }

    fn focus_destination(
        &self,
        compact: bool,
        navigation_open: bool,
        docked: bool,
        sidebar_expanded: bool,
    ) -> QString {
        text(rules::focus_destination(
            compact,
            navigation_open,
            docked,
            sidebar_expanded,
        ))
    }

    fn toggle_navigation_plan(
        &self,
        active_page: bool,
        embedded: bool,
        docked: bool,
        navigation_open: bool,
        sidebar_expanded: bool,
    ) -> QString {
        QString::from(
            rules::toggle_navigation_plan(
                active_page,
                embedded,
                docked,
                navigation_open,
                sidebar_expanded,
            )
            .as_str(),
        )
    }

    fn close_navigation_plan(
        &self,
        navigation_open: bool,
        active_page: bool,
        return_usable: bool,
    ) -> QString {
        QString::from(
            rules::close_navigation_plan(navigation_open, active_page, return_usable).as_str(),
        )
    }

    fn workspace_focus_plan(
        &self,
        active_page: bool,
        workspace_usable: bool,
        compact: bool,
        navigation_open: bool,
        docked: bool,
        sidebar_expanded: bool,
    ) -> QString {
        QString::from(
            rules::workspace_focus_plan(
                active_page,
                workspace_usable,
                compact,
                navigation_open,
                docked,
                sidebar_expanded,
            )
            .as_str(),
        )
    }

    fn restore_after_settings_reopen(
        &self,
        settings_from_navigation: bool,
        docked: bool,
    ) -> bool {
        rules::restore_after_settings_reopen(settings_from_navigation, docked)
    }

    fn after_settings_plan(
        &self,
        active_page: bool,
        settings_footer_opener: bool,
        has_app_rail: bool,
        workspace_usable: bool,
        compact: bool,
        navigation_open: bool,
        docked: bool,
        sidebar_expanded: bool,
    ) -> QString {
        QString::from(
            rules::after_settings_plan(
                active_page,
                settings_footer_opener,
                has_app_rail,
                workspace_usable,
                compact,
                navigation_open,
                docked,
                sidebar_expanded,
            )
            .as_str(),
        )
    }

    fn leave_prepare_plan(
        &self,
        leave_approved: bool,
        destination: &QString,
        navigation_open: bool,
        focus_object_name: &QString,
    ) -> QString {
        QString::from(
            rules::leave_prepare_plan(
                leave_approved,
                &destination.to_string(),
                navigation_open,
                &focus_object_name.to_string(),
            )
            .as_str(),
        )
    }

    fn change_view_plan(
        &self,
        current_mode: &QString,
        requested_mode: &QString,
        immediate: bool,
    ) -> QString {
        QString::from(
            rules::change_view_plan(
                &current_mode.to_string(),
                &requested_mode.to_string(),
                immediate,
            )
            .as_str(),
        )
    }

    fn data_start(
        &self,
        view_mode: &QString,
        year: i32,
        month: i32,
        day: i32,
        first_day: i32,
    ) -> QString {
        text(&rules::data_start(
            &view_mode.to_string(),
            year,
            month,
            day,
            first_day,
        ))
    }

    fn step_date(
        &self,
        view_mode: &QString,
        year: i32,
        month: i32,
        day: i32,
        step: i32,
    ) -> QString {
        text(&rules::step_date(
            &view_mode.to_string(),
            year,
            month,
            day,
            step,
        ))
    }

    fn go_today_scroll_to_now(&self, view_mode: &QString) -> bool {
        rules::go_today_scroll_to_now(&view_mode.to_string())
    }

    fn go_today_scroll_now(
        &self,
        scroll_to_now: bool,
        view_mode: &QString,
        today: &QString,
        frame_mode: &QString,
        frame_start: &QString,
        first_day: i32,
    ) -> bool {
        rules::go_today_scroll_now(
            scroll_to_now,
            &view_mode.to_string(),
            &today.to_string(),
            &frame_mode.to_string(),
            &frame_start.to_string(),
            first_day,
        )
    }

    fn commit_scrolls(
        &self,
        scroll_to_now: bool,
        next_mode: &QString,
        view_mode: &QString,
    ) -> bool {
        rules::commit_scrolls(
            scroll_to_now,
            &next_mode.to_string(),
            &view_mode.to_string(),
        )
    }

    fn shift_days_plan(
        &self,
        shown_mode: &QString,
        frame_start: &QString,
        frame_first: i32,
        view_date: &QString,
        days: i32,
        settled: bool,
        first_day: i32,
    ) -> QString {
        QString::from(
            rules::shift_days_plan(
                &shown_mode.to_string(),
                &frame_start.to_string(),
                frame_first,
                &view_date.to_string(),
                days,
                settled,
                first_day,
            )
            .as_str(),
        )
    }

    fn shift_weeks_plan(
        &self,
        shown_mode: &QString,
        frame_start: &QString,
        requested_start: &QString,
        view_date: &QString,
        weeks: i32,
        kind: &QString,
    ) -> QString {
        QString::from(
            rules::shift_weeks_plan(
                &shown_mode.to_string(),
                &frame_start.to_string(),
                &requested_start.to_string(),
                &view_date.to_string(),
                weeks,
                &kind.to_string(),
            )
            .as_str(),
        )
    }

    fn day_column(&self, date: &QString, range_start: &QString) -> i32 {
        rules::day_column(&date.to_string(), &range_start.to_string())
    }

    fn weeks_to_sync(&self, start: &QString, view_mode: &QString) -> QString {
        QString::from(rules::weeks_to_sync(&start.to_string(), &view_mode.to_string()).as_str())
    }

    fn open_day_action(&self, view_mode: &QString) -> QString {
        text(rules::open_day_action(&view_mode.to_string()))
    }

    fn scoped_accounts(&self, accounts_json: &QString, scope: &QString) -> QString {
        QString::from(
            rules::scoped_accounts(&accounts_json.to_string(), &scope.to_string()).as_str(),
        )
    }

    fn sync_accounts(&self, accounts_json: &QString, scope: &QString) -> QString {
        QString::from(
            rules::sync_accounts(&accounts_json.to_string(), &scope.to_string()).as_str(),
        )
    }

    fn connect_accounts(&self, accounts_json: &QString, scope: &QString) -> QString {
        QString::from(
            rules::connect_accounts(&accounts_json.to_string(), &scope.to_string()).as_str(),
        )
    }

    fn calendarless(&self, accounts_json: &QString, scope: &QString) -> QString {
        QString::from(rules::calendarless(&accounts_json.to_string(), &scope.to_string()).as_str())
    }

    fn calendarless_scope(&self, accounts_json: &QString, scope: &QString) -> i32 {
        rules::calendarless_scope(&accounts_json.to_string(), &scope.to_string())
    }

    fn off_accounts(&self, accounts_json: &QString, connecting_key: &QString) -> QString {
        QString::from(
            rules::off_accounts(&accounts_json.to_string(), &connecting_key.to_string()).as_str(),
        )
    }

    fn calendar_accounts(&self, accounts_json: &QString, connecting_key: &QString) -> QString {
        QString::from(
            rules::calendar_accounts(&accounts_json.to_string(), &connecting_key.to_string())
                .as_str(),
        )
    }

    fn sidebar_accounts(&self, accounts_json: &QString, connecting_key: &QString) -> QString {
        QString::from(
            rules::sidebar_accounts(&accounts_json.to_string(), &connecting_key.to_string())
                .as_str(),
        )
    }

    fn calendars_available(&self, accounts_json: &QString, scope: &QString) -> bool {
        rules::calendars_available(&accounts_json.to_string(), &scope.to_string())
    }

    fn writable_calendars(&self, accounts_json: &QString, scope: &QString) -> QString {
        QString::from(
            rules::writable_calendars(&accounts_json.to_string(), &scope.to_string()).as_str(),
        )
    }

    fn default_calendar_index(&self, choices_json: &QString, scope: &QString) -> i32 {
        rules::default_calendar_index(&choices_json.to_string(), &scope.to_string())
    }

    fn scope_name(&self, accounts_json: &QString, scope: &QString) -> QString {
        QString::from(rules::scope_name(&accounts_json.to_string(), &scope.to_string()).as_str())
    }

    fn account_of(&self, accounts_json: &QString, key: &QString) -> i32 {
        rules::account_of(&accounts_json.to_string(), &key.to_string())
    }

    fn choose_scope_plan(
        &self,
        accounts_json: &QString,
        key: &QString,
        current_scope: &QString,
        open_groups_json: &QString,
        account_scope: f64,
    ) -> QString {
        QString::from(
            rules::choose_scope_plan(
                &accounts_json.to_string(),
                &key.to_string(),
                &current_scope.to_string(),
                &open_groups_json.to_string(),
                account_scope,
            )
            .as_str(),
        )
    }

    fn account_scope_plan(
        &self,
        accounts_json: &QString,
        scope: &QString,
        account_scope: f64,
    ) -> QString {
        QString::from(
            rules::account_scope_plan(
                &accounts_json.to_string(),
                &scope.to_string(),
                account_scope,
            )
            .as_str(),
        )
    }

    fn show_only(&self, accounts_json: &QString, hidden_json: &QString, key: &QString) -> QString {
        QString::from(
            rules::show_only(
                &accounts_json.to_string(),
                &hidden_json.to_string(),
                &key.to_string(),
            )
            .as_str(),
        )
    }

    fn toggle_calendar(&self, hidden_json: &QString, key: &QString) -> QString {
        QString::from(rules::toggle_calendar(&hidden_json.to_string(), &key.to_string()).as_str())
    }

    fn scope_missing(
        &self,
        accounts_json: &QString,
        scope: &QString,
        week_start_date: &QString,
    ) -> bool {
        rules::scope_missing(
            &accounts_json.to_string(),
            &scope.to_string(),
            &week_start_date.to_string(),
        )
    }

    fn busy_days(&self, events_json: &QString, length: i32) -> QString {
        QString::from(
            rules::busy_days(&events_json.to_string(), length.max(0) as usize).as_str(),
        )
    }

    fn reconnected_accounts(
        &self,
        accounts_json: &QString,
        scope: &QString,
        states_json: &QString,
        previous_offline_json: &QString,
        offline_json: &QString,
    ) -> QString {
        QString::from(
            rules::reconnected_accounts(
                &accounts_json.to_string(),
                &scope.to_string(),
                &states_json.to_string(),
                &previous_offline_json.to_string(),
                &offline_json.to_string(),
            )
            .as_str(),
        )
    }

    fn search_text(&self, text: &QString) -> QString {
        QString::from(rules::search_text(&text.to_string()).as_str())
    }

    fn matches(
        &self,
        search: &QString,
        title: &QString,
        location: &QString,
        calendar: &QString,
    ) -> bool {
        rules::matches(
            &search.to_string(),
            &title.to_string(),
            &location.to_string(),
            &calendar.to_string(),
        )
    }

    fn draft_create(
        &self,
        calendar: &QString,
        year: i32,
        month: i32,
        day: i32,
        first: i32,
        last: i32,
        fields_json: &QString,
    ) -> QString {
        QString::from(
            rules::draft_create(
                &calendar.to_string(),
                year,
                month,
                day,
                i64::from(first),
                i64::from(last),
                &fields_json.to_string(),
            )
            .as_str(),
        )
    }

    fn draft_edit(&self, calendar: &QString, fields_json: &QString) -> QString {
        QString::from(
            rules::draft_edit(&calendar.to_string(), &fields_json.to_string()).as_str(),
        )
    }

    fn create_on_date_plan(
        &self,
        active_page: bool,
        has_default_calendar: bool,
        creating: bool,
        editing: bool,
        draft_available: bool,
        has_retained: bool,
        date: &QString,
        range_start: &QString,
        minute: f64,
        anchor_present: bool,
        shown_mode: &QString,
        first_visible_day: i32,
        day_count: i32,
        has_front: bool,
    ) -> QString {
        QString::from(
            rules::create_on_date_plan(
                active_page,
                has_default_calendar,
                creating,
                editing,
                draft_available,
                has_retained,
                &date.to_string(),
                &range_start.to_string(),
                minute,
                anchor_present,
                &shown_mode.to_string(),
                first_visible_day,
                day_count,
                has_front,
            )
            .as_str(),
        )
    }

    fn open_quick_create_action(
        &self,
        draft_available: bool,
        has_default_calendar: bool,
        has_retained: bool,
    ) -> QString {
        text(rules::open_quick_create_action(
            draft_available,
            has_default_calendar,
            has_retained,
        ))
    }

    fn resume_draft_plan(
        &self,
        draft_json: &QString,
        active_page: bool,
        suspending: bool,
        draft_available: bool,
        scope: &QString,
        accounts_json: &QString,
    ) -> QString {
        QString::from(
            rules::resume_draft_plan(
                &draft_json.to_string(),
                active_page,
                suspending,
                draft_available,
                &scope.to_string(),
                &accounts_json.to_string(),
            )
            .as_str(),
        )
    }

    fn can_show_details(&self, event_present: bool, editing: bool, creating: bool) -> bool {
        rules::can_show_details(event_present, editing, creating)
    }

    fn can_show_menu(&self, creating: bool, editing: bool, action_panel_visible: bool) -> bool {
        rules::can_show_menu(creating, editing, action_panel_visible)
    }

    fn event_actions(&self, occurrence_json: &QString) -> QString {
        QString::from(rules::event_actions(&occurrence_json.to_string()).as_str())
    }

    fn can_move(&self, editable: bool, cancelled: bool, guests_json: &QString) -> bool {
        rules::can_move(editable, cancelled, &guests_json.to_string())
    }

    fn invoke_action_plan(
        &self,
        occurrence_json: &QString,
        action: &QString,
        creating: bool,
        editing: bool,
        action_panel_visible: bool,
        draft_available: bool,
        has_retained: bool,
        details_visible: bool,
    ) -> QString {
        QString::from(
            rules::invoke_action_plan(
                &occurrence_json.to_string(),
                &action.to_string(),
                creating,
                editing,
                action_panel_visible,
                draft_available,
                has_retained,
                details_visible,
            )
            .as_str(),
        )
    }

    fn conflict_choice_record(&self, event_json: &QString, keep: bool) -> QString {
        QString::from(rules::conflict_choice_record(&event_json.to_string(), keep).as_str())
    }

    fn undo_conflict_record(&self, choice_json: &QString) -> QString {
        QString::from(rules::undo_conflict_record(&choice_json.to_string()).as_str())
    }

    fn conflict_choice_plan(&self, choice_json: &QString, state: &QString, shown: bool) -> QString {
        QString::from(
            rules::conflict_choice_plan(&choice_json.to_string(), &state.to_string(), shown)
                .as_str(),
        )
    }

    fn announce_conflicts_plan(&self, found_json: &QString, events_json: &QString) -> QString {
        QString::from(
            rules::announce_conflicts_plan(&found_json.to_string(), &events_json.to_string())
                .as_str(),
        )
    }

    fn move_event_payload(&self, event_json: &QString, start_ms: f64, end_ms: f64) -> QString {
        QString::from(
            rules::move_event_payload(&event_json.to_string(), start_ms, end_ms).as_str(),
        )
    }

    fn event_created_plan(
        &self,
        stored_kind: &QString,
        panel_matches: bool,
        panel_deleting: bool,
        panel_removing: bool,
        error: &QString,
        has_settle_key: bool,
    ) -> QString {
        QString::from(
            rules::event_created_plan(
                &stored_kind.to_string(),
                panel_matches,
                panel_deleting,
                panel_removing,
                &error.to_string(),
                has_settle_key,
            )
            .as_str(),
        )
    }

    fn write_kind_or_refresh(&self, kind: &QString) -> QString {
        QString::from(rules::write_kind_or_refresh(&kind.to_string()).as_str())
    }

    fn open_booking_plan(
        &self,
        view: &QString,
        active_page: bool,
        embedded: bool,
        details_visible: bool,
    ) -> QString {
        QString::from(
            rules::open_booking_plan(
                &view.to_string(),
                active_page,
                embedded,
                details_visible,
            )
            .as_str(),
        )
    }

    fn zoom_limits(&self, view_mode: &QString, hour_zoom: f64, max_hour_zoom: i32) -> QString {
        QString::from(
            rules::zoom_limits(&view_mode.to_string(), hour_zoom, max_hour_zoom).as_str(),
        )
    }

    fn zoom_apply_plan(
        &self,
        view_mode: &QString,
        hour_zoom: f64,
        max_hour_zoom: i32,
        steps: f64,
        has_date: bool,
    ) -> QString {
        QString::from(
            rules::zoom_apply_plan(
                &view_mode.to_string(),
                hour_zoom,
                max_hour_zoom,
                steps,
                has_date,
            )
            .as_str(),
        )
    }

    fn zoom_release_steps(&self, steps: f64, commit: f64) -> f64 {
        rules::zoom_release_steps(steps, commit)
    }

    fn is_repeated(
        &self,
        last_name: &QString,
        last_at: f64,
        now: f64,
        rate: f64,
        name: &QString,
    ) -> bool {
        rules::is_repeated(
            &last_name.to_string(),
            last_at,
            now,
            rate,
            &name.to_string(),
        )
    }
}
