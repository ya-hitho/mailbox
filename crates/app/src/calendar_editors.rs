//! `CalendarEditorsCore`: the QML adapter for `mailbox_app_core::calendar_editors`.
//!
//! All decisions and plans live in `app-core`. This bridge converts arguments and JSON; the
//! QML files keep item identity, popups, focus, locale formatting and localized text.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type CalendarEditorsCore = super::CalendarEditorsCoreRust;

        #[qinvokable]
        #[cxx_name = "shiftDay"]
        fn shift_day(&self, date: &QString, offset: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "editorBegin"]
        fn editor_begin(&self, event_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "editorDraftFields"]
        fn editor_draft_fields(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "editorRestoreFields"]
        fn editor_restore_fields(&self, fields_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "editorSubmitPlan"]
        fn editor_submit_plan(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "editorMoveStart"]
        fn editor_move_start(
            &self,
            occurrence_json: &QString,
            start_ms: f64,
            end_ms: f64,
            new_start_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "editorKeptLength"]
        fn editor_kept_length(
            &self,
            all_day: bool,
            start_ms: f64,
            end_ms: f64,
            occurrence_json: &QString,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "editorStartInstant"]
        fn editor_start_instant(
            &self,
            own_valid: bool,
            own_ms: f64,
            own_day: &QString,
            own_minute: i32,
            value_ms: f64,
            value_day: &QString,
            value_minute: i32,
            minute: i32,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "editorBoundaryMode"]
        fn editor_boundary_mode(&self, all_day: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "editorEventCreatedPlan"]
        fn editor_event_created_plan(
            &self,
            id: &QString,
            request_id: &QString,
            error: &QString,
            uncertain: bool,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "quickCreateDayAfter"]
        fn quick_create_day_after(&self, year: i32, month: i32, day: i32, count: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateDaysTo"]
        fn quick_create_days_to(
            &self,
            base_year: i32,
            base_month: i32,
            base_day: i32,
            value_year: i32,
            value_month: i32,
            value_day: i32,
        ) -> i32;
        #[qinvokable]
        #[cxx_name = "quickCreateDraftFields"]
        fn quick_create_draft_fields(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateRestoreFields"]
        fn quick_create_restore_fields(
            &self,
            fields_json: &QString,
            first_minute: i32,
            last_minute: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateBegin"]
        fn quick_create_begin(
            &self,
            key: &QString,
            id: &QString,
            first_minute: i32,
            last_minute: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateDerived"]
        fn quick_create_derived(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateSubmitPlan"]
        fn quick_create_submit_plan(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateFinishPlan"]
        fn quick_create_finish_plan(
            &self,
            request_id: &QString,
            id: &QString,
            error: &QString,
            uncertain: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateTurnStart"]
        fn quick_create_turn_start(
            &self,
            start_minute: i32,
            end_minute: i32,
            minute: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "quickCreateTurnEnd"]
        fn quick_create_turn_end(&self, start_minute: i32, minute: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "recurrenceState"]
        fn recurrence_state(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "recurrenceReset"]
        fn recurrence_reset(&self, year: i32, month: i32, day: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "recurrenceDefaultUntil"]
        fn recurrence_default_until(&self, year: i32, month: i32, day: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "recurrenceFollowStart"]
        fn recurrence_follow_start(
            &self,
            weekdays_json: &QString,
            auto_day: i32,
            start_day: i32,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "workspaceRead"]
        fn workspace_read(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceEnqueue"]
        fn workspace_enqueue(&self, state_json: &QString, command_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceRetry"]
        fn workspace_retry(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceSuspend"]
        fn workspace_suspend(&self, snapshot_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceCancel"]
        fn workspace_cancel(&self, warning_visible: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "workspacePrepare"]
        fn workspace_prepare(
            &self,
            state_json: &QString,
            target: &QString,
            snapshot_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceClear"]
        fn workspace_clear(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceFormClosed"]
        fn workspace_form_closed(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceReadResult"]
        fn workspace_read_result(
            &self,
            state_json: &QString,
            json: &QString,
            ok: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceWriteFinished"]
        fn workspace_write_finished(
            &self,
            state_json: &QString,
            snapshot_json: &QString,
            ok: bool,
            clearing: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceEventFinished"]
        fn workspace_event_finished(
            &self,
            state_json: &QString,
            request_id: &QString,
            error: &QString,
            uncertain: bool,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "guestRemovable"]
        fn guest_removable(&self, guest_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "guestQuoted"]
        fn guest_quoted(&self, name: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "guestInsideAddress"]
        fn guest_inside_address(&self, text: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "guestCommitPlan"]
        fn guest_commit_plan(&self, input_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "eventActionBegin"]
        fn event_action_begin(
            &self,
            event_json: &QString,
            verb: &QString,
            request_id: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "eventActionSubmit"]
        fn event_action_submit(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "eventActionConsent"]
        fn event_action_consent(
            &self,
            visible: bool,
            request_id: &QString,
            id: &QString,
            waiting: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "eventActionCreated"]
        fn event_action_created(
            &self,
            state_json: &QString,
            id: &QString,
            error: &QString,
            ambiguous: bool,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "invitationWeekly"]
        fn invitation_weekly(&self, c_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "invitationAnswerPlan"]
        fn invitation_answer_plan(
            &self,
            action: &QString,
            value: &QString,
            retry: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationEarlyKind"]
        fn invitation_early_kind(&self, c_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationNotice"]
        fn invitation_notice(&self, c_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationWhen"]
        fn invitation_when(&self, c_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationRepeat"]
        fn invitation_repeat(&self, c_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationStatus"]
        fn invitation_status(&self, input_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationAgenda"]
        fn invitation_agenda(&self, input_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "invitationState"]
        fn invitation_state(&self, input_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "sidebarSelect"]
        fn sidebar_select(&self, shared: bool, year: i32, month: i32, day: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarExpand"]
        fn sidebar_expand(&self, shared: bool, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarFollow"]
        fn sidebar_follow(&self, shared: bool, year: i32, month: i32, day: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarFocusDay"]
        fn sidebar_focus_day(
            &self,
            shared: bool,
            year: i32,
            month: i32,
            day: i32,
            shown_year: i32,
            shown_month: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarMoveMonth"]
        fn sidebar_move_month(&self, shared: bool, year: i32, month: i32, step: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarOpenMenu"]
        fn sidebar_open_menu(
            &self,
            calendar_json: &QString,
            calendar_key: &QString,
            keyboard: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarColorMenu"]
        fn sidebar_color_menu(&self, menu_calendar_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarSetGroups"]
        fn sidebar_set_groups(&self, shared: bool, keys_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarToggleGroups"]
        fn sidebar_toggle_groups(
            &self,
            input_json: &QString,
            account_key: &QString,
            open: bool,
            all: bool,
        ) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::calendar_editors as rules;
use serde_json::Value;

#[derive(Default)]
pub struct CalendarEditorsCoreRust;

fn parse(text: &QString) -> Value {
    serde_json::from_str(&text.to_string()).unwrap_or(Value::Null)
}

fn text(value: Value) -> QString {
    let rendered = serde_json::to_string(&value).unwrap_or_else(|_| "null".into());
    QString::from(rendered.as_str())
}

fn list_i32(text: &QString) -> Vec<i32> {
    serde_json::from_str(&text.to_string()).unwrap_or_default()
}

fn list_string(text: &QString) -> Vec<String> {
    serde_json::from_str(&text.to_string()).unwrap_or_default()
}

impl qobject::CalendarEditorsCore {
    fn shift_day(&self, date: &QString, offset: i32) -> QString {
        QString::from(rules::shift_day(&date.to_string(), offset).as_str())
    }

    fn editor_begin(&self, event_json: &QString) -> QString {
        text(rules::editor_begin(&parse(event_json)))
    }

    fn editor_draft_fields(&self, state_json: &QString) -> QString {
        text(rules::editor_draft_fields(&parse(state_json)))
    }

    fn editor_restore_fields(&self, fields_json: &QString) -> QString {
        text(rules::editor_restore_fields(&parse(fields_json)))
    }

    fn editor_submit_plan(&self, state_json: &QString) -> QString {
        text(rules::editor_submit_plan(&parse(state_json)))
    }

    fn editor_move_start(
        &self,
        occurrence_json: &QString,
        start_ms: f64,
        end_ms: f64,
        new_start_ms: f64,
    ) -> QString {
        text(rules::editor_move_start(
            &parse(occurrence_json),
            start_ms,
            end_ms,
            new_start_ms,
        ))
    }

    fn editor_kept_length(
        &self,
        all_day: bool,
        start_ms: f64,
        end_ms: f64,
        occurrence_json: &QString,
    ) -> f64 {
        rules::editor_kept_length(all_day, start_ms, end_ms, &parse(occurrence_json))
    }

    #[allow(clippy::too_many_arguments)]
    fn editor_start_instant(
        &self,
        own_valid: bool,
        own_ms: f64,
        own_day: &QString,
        own_minute: i32,
        value_ms: f64,
        value_day: &QString,
        value_minute: i32,
        minute: i32,
    ) -> f64 {
        let own_ms = own_valid.then_some(own_ms);
        let own_day = own_day.to_string();
        let value_day = value_day.to_string();
        rules::editor_start_instant(
            own_ms,
            &own_day,
            own_minute,
            value_ms,
            &value_day,
            value_minute,
            minute,
        )
    }

    fn editor_boundary_mode(&self, all_day: bool) -> QString {
        QString::from(rules::editor_boundary_mode(all_day))
    }

    fn editor_event_created_plan(
        &self,
        id: &QString,
        request_id: &QString,
        error: &QString,
        uncertain: bool,
    ) -> QString {
        text(rules::editor_event_created_plan(
            &id.to_string(),
            &request_id.to_string(),
            &error.to_string(),
            uncertain,
        ))
    }

    fn quick_create_day_after(&self, year: i32, month: i32, day: i32, count: i32) -> QString {
        text(rules::quick_create_day_after(year, month, day, count))
    }

    fn quick_create_days_to(
        &self,
        base_year: i32,
        base_month: i32,
        base_day: i32,
        value_year: i32,
        value_month: i32,
        value_day: i32,
    ) -> i32 {
        rules::quick_create_days_to(
            base_year, base_month, base_day, value_year, value_month, value_day,
        )
    }

    fn quick_create_draft_fields(&self, state_json: &QString) -> QString {
        text(rules::quick_create_draft_fields(&parse(state_json)))
    }

    fn quick_create_restore_fields(
        &self,
        fields_json: &QString,
        first_minute: i32,
        last_minute: i32,
    ) -> QString {
        text(rules::quick_create_restore_fields(
            &parse(fields_json),
            first_minute,
            last_minute,
        ))
    }

    fn quick_create_begin(
        &self,
        key: &QString,
        id: &QString,
        first_minute: i32,
        last_minute: i32,
    ) -> QString {
        text(rules::quick_create_begin(
            &key.to_string(),
            &id.to_string(),
            first_minute,
            last_minute,
        ))
    }

    fn quick_create_derived(&self, state_json: &QString) -> QString {
        text(rules::quick_create_derived(&parse(state_json)))
    }

    fn quick_create_submit_plan(&self, state_json: &QString) -> QString {
        text(rules::quick_create_submit_plan(&parse(state_json)))
    }

    fn quick_create_finish_plan(
        &self,
        request_id: &QString,
        id: &QString,
        error: &QString,
        uncertain: bool,
    ) -> QString {
        text(rules::quick_create_finish_plan(
            &request_id.to_string(),
            &id.to_string(),
            &error.to_string(),
            uncertain,
        ))
    }

    fn quick_create_turn_start(
        &self,
        start_minute: i32,
        end_minute: i32,
        minute: i32,
    ) -> QString {
        text(rules::quick_create_turn_start(start_minute, end_minute, minute))
    }

    fn quick_create_turn_end(&self, start_minute: i32, minute: i32) -> QString {
        text(rules::quick_create_turn_end(start_minute, minute))
    }

    fn recurrence_state(&self, state_json: &QString) -> QString {
        text(rules::recurrence_state(&parse(state_json)))
    }

    fn recurrence_reset(&self, year: i32, month: i32, day: i32) -> QString {
        text(rules::recurrence_reset(year, month, day))
    }

    fn recurrence_default_until(&self, year: i32, month: i32, day: i32) -> QString {
        QString::from(rules::recurrence_default_until(year, month, day).as_str())
    }

    fn recurrence_follow_start(
        &self,
        weekdays_json: &QString,
        auto_day: i32,
        start_day: i32,
    ) -> QString {
        text(rules::recurrence_follow_start(
            &list_i32(weekdays_json),
            auto_day,
            start_day,
        ))
    }

    fn workspace_read(&self, state_json: &QString) -> QString {
        text(rules::workspace_read(&parse(state_json)))
    }

    fn workspace_enqueue(&self, state_json: &QString, command_json: &QString) -> QString {
        text(rules::workspace_enqueue(&parse(state_json), &parse(command_json)))
    }

    fn workspace_retry(&self, state_json: &QString) -> QString {
        text(rules::workspace_retry(&parse(state_json)))
    }

    fn workspace_suspend(&self, snapshot_json: &QString) -> QString {
        text(rules::workspace_suspend(&snapshot_json.to_string()))
    }

    fn workspace_cancel(&self, warning_visible: bool) -> QString {
        text(rules::workspace_cancel(warning_visible))
    }

    fn workspace_prepare(
        &self,
        state_json: &QString,
        target: &QString,
        snapshot_json: &QString,
    ) -> QString {
        text(rules::workspace_prepare(
            &parse(state_json),
            &target.to_string(),
            &snapshot_json.to_string(),
        ))
    }

    fn workspace_clear(&self, state_json: &QString) -> QString {
        text(rules::workspace_clear(&parse(state_json)))
    }

    fn workspace_form_closed(&self, state_json: &QString) -> QString {
        text(rules::workspace_form_closed(&parse(state_json)))
    }

    fn workspace_read_result(&self, state_json: &QString, json: &QString, ok: bool) -> QString {
        text(rules::workspace_read_result(
            &parse(state_json),
            &json.to_string(),
            ok,
        ))
    }

    fn workspace_write_finished(
        &self,
        state_json: &QString,
        snapshot_json: &QString,
        ok: bool,
        clearing: bool,
    ) -> QString {
        text(rules::workspace_write_finished(
            &parse(state_json),
            &snapshot_json.to_string(),
            ok,
            clearing,
        ))
    }

    fn workspace_event_finished(
        &self,
        state_json: &QString,
        request_id: &QString,
        error: &QString,
        uncertain: bool,
    ) -> QString {
        text(rules::workspace_event_finished(
            &parse(state_json),
            &request_id.to_string(),
            &error.to_string(),
            uncertain,
        ))
    }

    fn guest_removable(&self, guest_json: &QString) -> bool {
        rules::guest_removable(&guest_json.to_string())
    }

    fn guest_quoted(&self, name: &QString) -> QString {
        QString::from(rules::guest_quoted(&name.to_string()).as_str())
    }

    fn guest_inside_address(&self, text: &QString) -> bool {
        rules::guest_inside_address(&text.to_string())
    }

    fn guest_commit_plan(&self, input_json: &QString) -> QString {
        text(rules::guest_commit_plan(&parse(input_json)))
    }

    fn event_action_begin(
        &self,
        event_json: &QString,
        verb: &QString,
        request_id: &QString,
    ) -> QString {
        text(rules::event_action_begin(
            &parse(event_json),
            &verb.to_string(),
            &request_id.to_string(),
        ))
    }

    fn event_action_submit(&self, state_json: &QString) -> QString {
        text(rules::event_action_submit(&parse(state_json)))
    }

    fn event_action_consent(
        &self,
        visible: bool,
        request_id: &QString,
        id: &QString,
        waiting: bool,
    ) -> QString {
        text(rules::event_action_consent(
            visible,
            &request_id.to_string(),
            &id.to_string(),
            waiting,
        ))
    }

    fn event_action_created(
        &self,
        state_json: &QString,
        id: &QString,
        error: &QString,
        ambiguous: bool,
    ) -> QString {
        text(rules::event_action_created(
            &parse(state_json),
            &id.to_string(),
            &error.to_string(),
            ambiguous,
        ))
    }

    fn invitation_weekly(&self, c_json: &QString) -> bool {
        rules::invitation_weekly(&parse(c_json))
    }

    fn invitation_answer_plan(
        &self,
        action: &QString,
        value: &QString,
        retry: bool,
    ) -> QString {
        text(rules::invitation_answer_plan(
            &action.to_string(),
            &value.to_string(),
            retry,
        ))
    }

    fn invitation_early_kind(&self, c_json: &QString) -> QString {
        QString::from(rules::invitation_early_kind(&parse(c_json)))
    }

    fn invitation_notice(&self, c_json: &QString) -> QString {
        text(rules::invitation_notice(&parse(c_json)))
    }

    fn invitation_when(&self, c_json: &QString) -> QString {
        text(rules::invitation_when(&parse(c_json)))
    }

    fn invitation_repeat(&self, c_json: &QString) -> QString {
        text(rules::invitation_repeat(&parse(c_json)))
    }

    fn invitation_status(&self, input_json: &QString) -> QString {
        text(rules::invitation_status(&parse(input_json)))
    }

    fn invitation_agenda(&self, input_json: &QString) -> QString {
        text(rules::invitation_agenda(&parse(input_json)))
    }

    fn invitation_state(&self, input_json: &QString) -> QString {
        text(rules::invitation_state(&parse(input_json)))
    }

    fn sidebar_select(&self, shared: bool, year: i32, month: i32, day: i32) -> QString {
        text(rules::sidebar_select(shared, year, month, day))
    }

    fn sidebar_expand(&self, shared: bool, key: &QString) -> QString {
        text(rules::sidebar_expand(shared, &key.to_string()))
    }

    fn sidebar_follow(&self, shared: bool, year: i32, month: i32, day: i32) -> QString {
        text(rules::sidebar_follow(shared, year, month, day))
    }

    fn sidebar_focus_day(
        &self,
        shared: bool,
        year: i32,
        month: i32,
        day: i32,
        shown_year: i32,
        shown_month: i32,
    ) -> QString {
        text(rules::sidebar_focus_day(
            shared,
            year,
            month,
            day,
            shown_year,
            shown_month,
        ))
    }

    fn sidebar_move_month(&self, shared: bool, year: i32, month: i32, step: i32) -> QString {
        text(rules::sidebar_move_month(shared, year, month, step))
    }

    fn sidebar_open_menu(
        &self,
        calendar_json: &QString,
        calendar_key: &QString,
        keyboard: bool,
    ) -> QString {
        text(rules::sidebar_open_menu(
            &calendar_json.to_string(),
            &calendar_key.to_string(),
            keyboard,
        ))
    }

    fn sidebar_color_menu(&self, menu_calendar_json: &QString) -> QString {
        text(rules::sidebar_color_menu(&menu_calendar_json.to_string()))
    }

    fn sidebar_set_groups(&self, shared: bool, keys_json: &QString) -> QString {
        text(rules::sidebar_set_groups(shared, &list_string(keys_json)))
    }

    fn sidebar_toggle_groups(
        &self,
        input_json: &QString,
        account_key: &QString,
        open: bool,
        all: bool,
    ) -> QString {
        text(rules::sidebar_toggle_groups(
            &parse(input_json),
            &account_key.to_string(),
            open,
            all,
        ))
    }
}
