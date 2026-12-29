//! `SettingsMiscCore`: the QML adapter for `mailbox_app_core::settings_misc`.
//!
//! The Mailbox-file page, import/export choices, AI page decisions, agent settings request plans,
//! agent connect defaults, text editor checks/outcomes and account sending state decisions live
//! in `app-core`. QML keeps the item tree, layouts, localized sentences, formatting, dialogs,
//! timers, focus calls, bridge calls and imperative property mutations.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type SettingsMiscCore = super::SettingsMiscCoreRust;

        #[qinvokable]
        #[cxx_name = "fileImportView"]
        fn file_import_view(&self, answered: &QString, plan_present: bool, unlocking: bool)
        -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportSettle"]
        fn file_import_settle(&self, answer_json: &QString, first_run: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportOpen"]
        fn file_import_open(&self, url: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportUnlock"]
        fn file_import_unlock(&self, field_text: &QString, answered: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportAgain"]
        fn file_import_again(&self, path: &QString, password: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportClose"]
        fn file_import_close(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportBack"]
        fn file_import_back(&self, view: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportDone"]
        fn file_import_done(&self, answer_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportStart"]
        fn file_import_start(&self, take_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportToggle"]
        fn file_import_toggle(
            &self,
            take_json: &QString,
            plan_json: &QString,
            part: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportPrimary"]
        fn file_import_primary(&self, view: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportTransition"]
        fn file_import_transition(&self, view: &QString, shown_view: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportRows"]
        fn file_import_rows(
            &self,
            plan_json: &QString,
            take_json: &QString,
            first_run: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fileImportSteps"]
        fn file_import_steps(
            &self,
            answer_json: &QString,
            take_json: &QString,
            shown_view: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "importExportState"]
        fn import_export_state(&self, export_json: &QString, import_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportReady"]
        fn import_export_ready(
            &self,
            state_json: &QString,
            password: &QString,
            repeat: &QString,
            repeat_focused: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportToggle"]
        fn import_export_toggle(&self, part: &QString, state_json: &QString, on: bool)
        -> QString;
        #[qinvokable]
        #[cxx_name = "importExportChoose"]
        fn import_export_choose(&self, working: bool, exported: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportPayload"]
        fn import_export_payload(
            &self,
            state_json: &QString,
            locked: bool,
            password: &QString,
            url: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportExported"]
        fn import_export_exported(&self, exported: &QString, exporting_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportTargetName"]
        fn import_export_target_name(&self, date_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportStatus"]
        fn import_export_status(&self, exported: &QString, anything: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "importExportApps"]
        fn import_export_apps(&self, mail_apps_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "aiCommandsOf"]
        fn ai_commands_of(&self, json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aiCommand"]
        fn ai_command(&self, commands_json: &QString, backend_id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aiCommandTyped"]
        fn ai_command_typed(&self, draft: &QString, command: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "aiSaveCommand"]
        fn ai_save_command(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aiBackend"]
        fn ai_backend(&self, backends_json: &QString, chosen: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aiNoBackend"]
        fn ai_no_backend(&self, looked: bool, backends_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "aiCommandChecked"]
        fn ai_command_checked(&self, looked: bool, backend_json: &QString, command: &QString)
        -> bool;
        #[qinvokable]
        #[cxx_name = "aiCommandFails"]
        fn ai_command_fails(
            &self,
            command_checked: bool,
            command: &QString,
            backend_json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "aiNeedsCommand"]
        fn ai_needs_command(
            &self,
            command_fails: bool,
            command_checked: bool,
            selected_backend: &QString,
            backend_id: &QString,
            backend_json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "aiCommandStatus"]
        fn ai_command_status(
            &self,
            command_typed: bool,
            command_checked: bool,
            command: &QString,
            backend_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "aiRequestModels"]
        fn ai_request_models(
            &self,
            visible: bool,
            enabled: bool,
            looked: bool,
            backend_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "aiBackendHintKind"]
        fn ai_backend_hint_kind(&self, state: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aiBackendWordsKind"]
        fn ai_backend_words_kind(
            &self,
            no_backend: bool,
            command_fails: bool,
            backend_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "aiAgentStatusKind"]
        fn ai_agent_status_kind(&self, allowed: bool, connected: bool, used: f64) -> QString;

        #[qinvokable]
        #[cxx_name = "agentStoreError"]
        fn agent_store_error(&self, category: &QString, keys_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "agentReadPlan"]
        fn agent_read_plan(
            &self,
            category: &QString,
            name: &QString,
            has_property: bool,
            keys_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "agentWritePlan"]
        fn agent_write_plan(&self, values_json: &QString, keys_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "agentRunPlan"]
        fn agent_run_plan(&self, op: &QString, args_json: &QString, keys_json: &QString)
        -> QString;

        #[qinvokable]
        #[cxx_name = "agentConnectReadOnly"]
        fn agent_connect_read_only(&self, columns_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "agentConnectReset"]
        fn agent_connect_reset(&self, columns_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "textEditorRefresh"]
        fn text_editor_refresh(&self, enabled: bool, field_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "textEditorWhere"]
        fn text_editor_where(&self, c_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "textEditorProblemKind"]
        fn text_editor_problem_kind(&self, c_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "textEditorStatus"]
        fn text_editor_status(&self, check_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "textEditorTestHandedOff"]
        fn text_editor_test_handed_off(&self, draft: &QString, test_draft: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "textEditorTestEnded"]
        fn text_editor_test_ended(
            &self,
            draft: &QString,
            test_draft: &QString,
            outcome: &QString,
            detail: &QString,
            check_json: &QString,
            name: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "accountSendingState"]
        fn account_sending_state(&self, account_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingCurrent"]
        fn account_sending_current(
            &self,
            addresses_json: &QString,
            own_json: &QString,
            chosen: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingStartName"]
        fn account_sending_start_name(
            &self,
            current_json: &QString,
            own_json: &QString,
            account_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingSearchKey"]
        fn account_sending_search_key(
            &self,
            has_signature: bool,
            account_json: &QString,
            current_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingCommitName"]
        fn account_sending_commit_name(&self, field_text: &QString, own_name: &QString)
        -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingRestoreName"]
        fn account_sending_restore_name(&self, own_name: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingAsk"]
        fn account_sending_ask(&self, address: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingEdit"]
        fn account_sending_edit(&self, alias_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSendingEditAccept"]
        fn account_sending_edit_accept(
            &self,
            editing_json: &QString,
            address_field: &QString,
            name_field: &QString,
        ) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::settings_misc as rules;

#[derive(Default)]
pub struct SettingsMiscCoreRust;

fn qtext(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

impl qobject::SettingsMiscCore {
    fn file_import_view(
        &self,
        answered: &QString,
        plan_present: bool,
        unlocking: bool,
    ) -> QString {
        qtext(rules::file_import_view(
            &answered.to_string(),
            plan_present,
            unlocking,
        ))
    }

    fn file_import_settle(&self, answer_json: &QString, first_run: bool) -> QString {
        qtext(rules::file_import_settle(
            &answer_json.to_string(),
            first_run,
        ))
    }

    fn file_import_open(&self, url: &QString) -> QString {
        qtext(rules::file_import_open(&url.to_string()))
    }

    fn file_import_unlock(&self, field_text: &QString, answered: &QString) -> QString {
        qtext(rules::file_import_unlock(
            &field_text.to_string(),
            &answered.to_string(),
        ))
    }

    fn file_import_again(&self, path: &QString, password: &QString) -> QString {
        qtext(rules::file_import_again(
            &path.to_string(),
            &password.to_string(),
        ))
    }

    fn file_import_close(&self) -> QString {
        qtext(rules::file_import_close())
    }

    fn file_import_back(&self, view: &QString) -> QString {
        qtext(rules::file_import_back(&view.to_string()))
    }

    fn file_import_done(&self, answer_json: &QString) -> QString {
        qtext(rules::file_import_done(&answer_json.to_string()))
    }

    fn file_import_start(&self, take_json: &QString) -> QString {
        qtext(rules::file_import_start(&take_json.to_string()))
    }

    fn file_import_toggle(
        &self,
        take_json: &QString,
        plan_json: &QString,
        part: &QString,
    ) -> QString {
        qtext(rules::file_import_toggle(
            &take_json.to_string(),
            &plan_json.to_string(),
            &part.to_string(),
        ))
    }

    fn file_import_primary(&self, view: &QString) -> QString {
        qtext(rules::file_import_primary(&view.to_string()))
    }

    fn file_import_transition(&self, view: &QString, shown_view: &QString) -> QString {
        qtext(rules::file_import_transition(
            &view.to_string(),
            &shown_view.to_string(),
        ))
    }

    fn file_import_rows(
        &self,
        plan_json: &QString,
        take_json: &QString,
        first_run: bool,
    ) -> QString {
        qtext(rules::file_import_rows(
            &plan_json.to_string(),
            &take_json.to_string(),
            first_run,
        ))
    }

    fn file_import_steps(
        &self,
        answer_json: &QString,
        take_json: &QString,
        shown_view: &QString,
    ) -> QString {
        qtext(rules::file_import_steps(
            &answer_json.to_string(),
            &take_json.to_string(),
            &shown_view.to_string(),
        ))
    }

    fn import_export_state(&self, export_json: &QString, import_json: &QString) -> QString {
        qtext(rules::import_export_state(
            &export_json.to_string(),
            &import_json.to_string(),
        ))
    }

    fn import_export_ready(
        &self,
        state_json: &QString,
        password: &QString,
        repeat: &QString,
        repeat_focused: bool,
    ) -> QString {
        qtext(rules::import_export_ready(
            &state_json.to_string(),
            &password.to_string(),
            &repeat.to_string(),
            repeat_focused,
        ))
    }

    fn import_export_toggle(&self, part: &QString, state_json: &QString, on: bool) -> QString {
        qtext(rules::import_export_toggle(
            &part.to_string(),
            &state_json.to_string(),
            on,
        ))
    }

    fn import_export_choose(&self, working: bool, exported: &QString) -> QString {
        qtext(rules::import_export_choose(working, &exported.to_string()))
    }

    fn import_export_payload(
        &self,
        state_json: &QString,
        locked: bool,
        password: &QString,
        url: &QString,
    ) -> QString {
        qtext(rules::import_export_payload(
            &state_json.to_string(),
            locked,
            &password.to_string(),
            &url.to_string(),
        ))
    }

    fn import_export_exported(&self, exported: &QString, exporting_json: &QString) -> QString {
        qtext(rules::import_export_exported(
            &exported.to_string(),
            &exporting_json.to_string(),
        ))
    }

    fn import_export_target_name(&self, date_text: &QString) -> QString {
        qtext(rules::import_export_target_name(&date_text.to_string()))
    }

    fn import_export_status(&self, exported: &QString, anything: bool) -> QString {
        qtext(rules::import_export_status(
            &exported.to_string(),
            anything,
        ))
    }

    fn import_export_apps(&self, mail_apps_json: &QString) -> QString {
        qtext(rules::import_export_apps(&mail_apps_json.to_string()))
    }

    fn ai_commands_of(&self, json: &QString) -> QString {
        qtext(rules::ai_commands_of(&json.to_string()))
    }

    fn ai_command(&self, commands_json: &QString, backend_id: &QString) -> QString {
        qtext(rules::ai_command(
            &commands_json.to_string(),
            &backend_id.to_string(),
        ))
    }

    fn ai_command_typed(&self, draft: &QString, command: &QString) -> bool {
        rules::ai_command_typed(&draft.to_string(), &command.to_string())
    }

    fn ai_save_command(&self, state_json: &QString) -> QString {
        qtext(rules::ai_save_command(&state_json.to_string()))
    }

    fn ai_backend(&self, backends_json: &QString, chosen: &QString) -> QString {
        qtext(rules::ai_backend(
            &backends_json.to_string(),
            &chosen.to_string(),
        ))
    }

    fn ai_no_backend(&self, looked: bool, backends_json: &QString) -> bool {
        rules::ai_no_backend(looked, &backends_json.to_string())
    }

    fn ai_command_checked(&self, looked: bool, backend_json: &QString, command: &QString) -> bool {
        rules::ai_command_checked(looked, &backend_json.to_string(), &command.to_string())
    }

    fn ai_command_fails(
        &self,
        command_checked: bool,
        command: &QString,
        backend_json: &QString,
    ) -> bool {
        rules::ai_command_fails(
            command_checked,
            &command.to_string(),
            &backend_json.to_string(),
        )
    }

    fn ai_needs_command(
        &self,
        command_fails: bool,
        command_checked: bool,
        selected_backend: &QString,
        backend_id: &QString,
        backend_json: &QString,
    ) -> bool {
        rules::ai_needs_command(
            command_fails,
            command_checked,
            &selected_backend.to_string(),
            &backend_id.to_string(),
            &backend_json.to_string(),
        )
    }

    fn ai_command_status(
        &self,
        command_typed: bool,
        command_checked: bool,
        command: &QString,
        backend_json: &QString,
    ) -> QString {
        qtext(rules::ai_command_status(
            command_typed,
            command_checked,
            &command.to_string(),
            &backend_json.to_string(),
        ))
    }

    fn ai_request_models(
        &self,
        visible: bool,
        enabled: bool,
        looked: bool,
        backend_json: &QString,
    ) -> QString {
        qtext(rules::ai_request_models(
            visible,
            enabled,
            looked,
            &backend_json.to_string(),
        ))
    }

    fn ai_backend_hint_kind(&self, state: &QString) -> QString {
        qtext(rules::ai_backend_hint_kind(&state.to_string()))
    }

    fn ai_backend_words_kind(
        &self,
        no_backend: bool,
        command_fails: bool,
        backend_json: &QString,
    ) -> QString {
        qtext(rules::ai_backend_words_kind(
            no_backend,
            command_fails,
            &backend_json.to_string(),
        ))
    }

    fn ai_agent_status_kind(&self, allowed: bool, connected: bool, used: f64) -> QString {
        qtext(rules::ai_agent_status_kind(allowed, connected, used))
    }

    fn agent_store_error(&self, category: &QString, keys_json: &QString) -> QString {
        qtext(rules::agent_store_error(
            &category.to_string(),
            &keys_json.to_string(),
        ))
    }

    fn agent_read_plan(
        &self,
        category: &QString,
        name: &QString,
        has_property: bool,
        keys_json: &QString,
    ) -> QString {
        qtext(rules::agent_read_plan(
            &category.to_string(),
            &name.to_string(),
            has_property,
            &keys_json.to_string(),
        ))
    }

    fn agent_write_plan(&self, values_json: &QString, keys_json: &QString) -> QString {
        qtext(rules::agent_write_plan(
            &values_json.to_string(),
            &keys_json.to_string(),
        ))
    }

    fn agent_run_plan(&self, op: &QString, args_json: &QString, keys_json: &QString) -> QString {
        qtext(rules::agent_run_plan(
            &op.to_string(),
            &args_json.to_string(),
            &keys_json.to_string(),
        ))
    }

    fn agent_connect_read_only(&self, columns_json: &QString) -> QString {
        qtext(rules::agent_connect_read_only(&columns_json.to_string()))
    }

    fn agent_connect_reset(&self, columns_json: &QString) -> QString {
        qtext(rules::agent_connect_reset(&columns_json.to_string()))
    }

    fn text_editor_refresh(&self, enabled: bool, field_text: &QString) -> QString {
        qtext(rules::text_editor_refresh(
            enabled,
            &field_text.to_string(),
        ))
    }

    fn text_editor_where(&self, c_json: &QString) -> QString {
        qtext(rules::text_editor_where(&c_json.to_string()))
    }

    fn text_editor_problem_kind(&self, c_json: &QString) -> QString {
        qtext(rules::text_editor_problem_kind(&c_json.to_string()))
    }

    fn text_editor_status(&self, check_json: &QString) -> QString {
        qtext(rules::text_editor_status(&check_json.to_string()))
    }

    fn text_editor_test_handed_off(&self, draft: &QString, test_draft: &QString) -> bool {
        rules::text_editor_test_handed_off(&draft.to_string(), &test_draft.to_string())
    }

    fn text_editor_test_ended(
        &self,
        draft: &QString,
        test_draft: &QString,
        outcome: &QString,
        detail: &QString,
        check_json: &QString,
        name: &QString,
    ) -> QString {
        qtext(rules::text_editor_test_ended(
            &draft.to_string(),
            &test_draft.to_string(),
            &outcome.to_string(),
            &detail.to_string(),
            &check_json.to_string(),
            &name.to_string(),
        ))
    }

    fn account_sending_state(&self, account_json: &QString) -> QString {
        qtext(rules::account_sending_state(&account_json.to_string()))
    }

    fn account_sending_current(
        &self,
        addresses_json: &QString,
        own_json: &QString,
        chosen: &QString,
    ) -> QString {
        qtext(rules::account_sending_current(
            &addresses_json.to_string(),
            &own_json.to_string(),
            &chosen.to_string(),
        ))
    }

    fn account_sending_start_name(
        &self,
        current_json: &QString,
        own_json: &QString,
        account_json: &QString,
    ) -> QString {
        qtext(rules::account_sending_start_name(
            &current_json.to_string(),
            &own_json.to_string(),
            &account_json.to_string(),
        ))
    }

    fn account_sending_search_key(
        &self,
        has_signature: bool,
        account_json: &QString,
        current_json: &QString,
    ) -> QString {
        qtext(rules::account_sending_search_key(
            has_signature,
            &account_json.to_string(),
            &current_json.to_string(),
        ))
    }

    fn account_sending_commit_name(&self, field_text: &QString, own_name: &QString) -> QString {
        qtext(rules::account_sending_commit_name(
            &field_text.to_string(),
            &own_name.to_string(),
        ))
    }

    fn account_sending_restore_name(&self, own_name: &QString) -> QString {
        qtext(rules::account_sending_restore_name(&own_name.to_string()))
    }

    fn account_sending_ask(&self, address: &QString) -> QString {
        qtext(rules::account_sending_ask(&address.to_string()))
    }

    fn account_sending_edit(&self, alias_json: &QString) -> QString {
        qtext(rules::account_sending_edit(&alias_json.to_string()))
    }

    fn account_sending_edit_accept(
        &self,
        editing_json: &QString,
        address_field: &QString,
        name_field: &QString,
    ) -> QString {
        qtext(rules::account_sending_edit_accept(
            &editing_json.to_string(),
            &address_field.to_string(),
            &name_field.to_string(),
        ))
    }
}
