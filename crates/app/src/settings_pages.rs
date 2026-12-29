//! `SettingsPagesCore`: the QML adapter for `mailbox_app_core::settings_pages`.
//!
//! The navigation stack plans, derivations, AI/sign-in transitions, event decisions and value
//! parsing live in `app-core`. QML keeps the item tree, layouts, animations, loaders, dialogs,
//! timers, focus calls, localized sentences, bridge calls and imperative property mutations.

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
        type SettingsPagesCore = super::SettingsPagesCoreRust;

        #[qinvokable]
        #[cxx_name = "followLoginItem"]
        fn follow_login_item(
            &self,
            live_profile: bool,
            background_ready: bool,
            notification_login: bool,
            system_login_item: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "loginSwitchEnabled"]
        fn login_switch_enabled(&self, live_profile: bool, background_ready: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "loginSwitchChecked"]
        fn login_switch_checked(
            &self,
            enabled: bool,
            notification_login: bool,
            requested: bool,
        ) -> bool;
        #[qinvokable]
        fn agents(&self, agents_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aiColumns"]
        fn ai_columns(&self, columns_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        fn agent(&self, agents_json: &QString, agent_id: f64) -> QString;
        #[qinvokable]
        fn account(&self, accounts_json: &QString, account_id: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "accountState"]
        fn account_state(&self, states_json: &QString, account_id: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "syncWindow"]
        fn sync_window(&self, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountSigningIn"]
        fn account_signing_in(&self, signing_in: f64, account_id: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "accountImporting"]
        fn account_importing(&self, importing_for: f64, account_id: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "accountSignInExpired"]
        fn account_sign_in_expired(&self, states_json: &QString, account_id: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "syncStack"]
        fn sync_stack(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "swipedBack"]
        fn swiped_back(
            &self,
            ai_view: &QString,
            contains_agent: bool,
            contains_connect: bool,
            contains_command: bool,
            account_id: f64,
            contains_account: bool,
            narrow: bool,
            current_is_list: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openSection"]
        fn open_section(&self, section_index: i32, importing: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "openAgent"]
        fn open_agent(&self, agent_id: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "connectAgent"]
        fn connect_agent(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "closeAi"]
        fn close_ai(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "showList"]
        fn show_list(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "openAccount"]
        fn open_account(
            &self,
            current_account_id: f64,
            account_id: f64,
            states_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "requestArchive"]
        fn request_archive(&self, fresh: bool, account_id: f64, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "requestBridge"]
        fn request_bridge(&self, states_json: &QString, account_id: f64) -> QString;
        #[qinvokable]
        fn reconnect(&self, accounts_json: &QString, account_id: f64, signing_in: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "signInStep"]
        fn sign_in_step(
            &self,
            signing_in: f64,
            account: f64,
            state: &QString,
            text: &QString,
            url: &QString,
            fix: &QString,
            page_visible: bool,
            sign_in_button_visible: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "microsoftSignInStep"]
        fn microsoft_sign_in_step(
            &self,
            signing_in: f64,
            account: f64,
            state: &QString,
            json_text: &QString,
            fix: &QString,
            page_visible: bool,
            sign_in_button_visible: bool,
        ) -> QString;
        #[qinvokable]
        fn health(&self, states_json: &QString, id: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "accountAction"]
        fn account_action(&self, fix: &QString, state: &QString, sign_in: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "toastStyle"]
        fn toast_style(&self, error: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "unsentCounted"]
        fn unsent_counted(
            &self,
            removing_json: &QString,
            account: f64,
            outbox: i32,
            drafts: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "accountRemoved"]
        fn account_removed(
            &self,
            removing_json: &QString,
            account: f64,
            error: &QString,
            account_id: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "archiveFolders"]
        fn archive_folders(&self, account: f64, account_id: f64, json_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountUpdated"]
        fn account_updated(
            &self,
            account: f64,
            error: &QString,
            account_id: f64,
            importing_for: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "errorToast"]
        fn error_toast(&self, error: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fixFinished"]
        fn fix_finished(
            &self,
            account: f64,
            state: &QString,
            account_id: f64,
            fixing: &QString,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "bridgeCertificates"]
        fn bridge_certificates(
            &self,
            account: f64,
            account_id: f64,
            json_text: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "servicesReady"]
        fn services_ready(&self, account: f64, account_id: f64, json_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountAvatarResult"]
        fn account_avatar_result(
            &self,
            account: f64,
            account_id: f64,
            ok: bool,
            message: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "parsePlainText"]
        fn parse_plain_text(&self, raw_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "parseUndoSend"]
        fn parse_undo_send(&self, raw_json: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "parseBookingNotify"]
        fn parse_booking_notify(&self, raw_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "undoSendValues"]
        fn undo_send_values(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "domainsPlaceholder"]
        fn domains_placeholder(&self, domains_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "systemNotifications"]
        fn system_notifications(&self, state: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sidebarCountsValue"]
        fn sidebar_counts_value(&self, value: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "matchHtmlMail"]
        fn match_html_mail(&self, raw: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "syncWindowChanged"]
        fn sync_window_changed(&self, current: &QString, value: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "removeDetails"]
        fn remove_details(&self, unsent: i32, local_drafts: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "accountNotify"]
        fn account_notify(
            &self,
            account_json: &QString,
            scope: &QString,
            default_scope: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "accountDragShown"]
        fn account_drag_shown(
            &self,
            visible: bool,
            is_accounts: bool,
            account_id: f64,
            adding: bool,
            narrow: bool,
            list_open: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "commandPage"]
        fn command_page(
            &self,
            agent_command_json: &QString,
            agents_json: &QString,
            executable: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "keyMade"]
        fn key_made(
            &self,
            pending_json: &QString,
            agent: f64,
            key: &QString,
            agents_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "activityReady"]
        fn activity_ready(&self, agent: f64, agent_id: f64, json_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "agentFailed"]
        fn agent_failed(&self, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "agentsJsonChanged"]
        fn agents_json_changed(&self, ai_view: &QString, agent_id: f64, all_activity: bool)
            -> QString;
        #[qinvokable]
        #[cxx_name = "agentRemoved"]
        fn agent_removed(&self, agent_json: &QString, agent_id: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "agentOpenTarget"]
        fn agent_open_target(&self, target: &QString) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::settings_pages as rules;

#[derive(Default)]
pub struct SettingsPagesCoreRust;

fn qtext(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

impl qobject::SettingsPagesCore {
    fn follow_login_item(
        &self,
        live_profile: bool,
        background_ready: bool,
        notification_login: bool,
        system_login_item: bool,
    ) -> bool {
        rules::follow_login_item(
            live_profile,
            background_ready,
            notification_login,
            system_login_item,
        )
    }

    fn login_switch_enabled(&self, live_profile: bool, background_ready: bool) -> bool {
        rules::login_switch_enabled(live_profile, background_ready)
    }

    fn login_switch_checked(
        &self,
        enabled: bool,
        notification_login: bool,
        requested: bool,
    ) -> bool {
        rules::login_switch_checked(enabled, notification_login, requested)
    }

    fn agents(&self, agents_json: &QString) -> QString {
        qtext(rules::agents_json(&agents_json.to_string()))
    }

    fn ai_columns(&self, columns_json: &QString, accounts_json: &QString) -> QString {
        qtext(rules::ai_columns_json(
            &columns_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn agent(&self, agents_json: &QString, agent_id: f64) -> QString {
        qtext(rules::agent_json(&agents_json.to_string(), agent_id))
    }

    fn account(&self, accounts_json: &QString, account_id: f64) -> QString {
        qtext(rules::account_json(
            &accounts_json.to_string(),
            account_id,
        ))
    }

    fn account_state(&self, states_json: &QString, account_id: f64) -> QString {
        qtext(rules::account_state_json(
            &states_json.to_string(),
            account_id,
        ))
    }

    fn sync_window(&self, accounts_json: &QString) -> QString {
        qtext(rules::sync_window(&accounts_json.to_string()))
    }

    fn account_signing_in(&self, signing_in: f64, account_id: f64) -> bool {
        rules::account_signing_in(signing_in, account_id)
    }

    fn account_importing(&self, importing_for: f64, account_id: f64) -> bool {
        rules::account_importing(importing_for, account_id)
    }

    fn account_sign_in_expired(&self, states_json: &QString, account_id: f64) -> bool {
        rules::account_sign_in_expired(&states_json.to_string(), account_id)
    }

    fn sync_stack(&self, state_json: &QString) -> QString {
        qtext(rules::sync_stack_plan(&state_json.to_string()))
    }

    fn swiped_back(
        &self,
        ai_view: &QString,
        contains_agent: bool,
        contains_connect: bool,
        contains_command: bool,
        account_id: f64,
        contains_account: bool,
        narrow: bool,
        current_is_list: bool,
    ) -> QString {
        qtext(rules::swiped_back_plan(
            &ai_view.to_string(),
            contains_agent,
            contains_connect,
            contains_command,
            account_id,
            contains_account,
            narrow,
            current_is_list,
        ))
    }

    fn open_section(&self, section_index: i32, importing: bool) -> QString {
        qtext(rules::open_section_plan(i64::from(section_index), importing))
    }

    fn open_agent(&self, agent_id: f64) -> QString {
        qtext(rules::open_agent_plan(agent_id))
    }

    fn connect_agent(&self) -> QString {
        qtext(rules::connect_agent_plan())
    }

    fn close_ai(&self) -> QString {
        qtext(rules::close_ai_plan())
    }

    fn show_list(&self) -> QString {
        qtext(rules::show_list_plan())
    }

    fn open_account(
        &self,
        current_account_id: f64,
        account_id: f64,
        states_json: &QString,
    ) -> QString {
        qtext(rules::open_account_plan(
            current_account_id,
            account_id,
            &states_json.to_string(),
        ))
    }

    fn request_archive(&self, fresh: bool, account_id: f64, accounts_json: &QString) -> QString {
        qtext(rules::request_archive_plan(
            fresh,
            account_id,
            &accounts_json.to_string(),
        ))
    }

    fn request_bridge(&self, states_json: &QString, account_id: f64) -> QString {
        qtext(rules::request_bridge_plan(
            &states_json.to_string(),
            account_id,
        ))
    }

    fn reconnect(&self, accounts_json: &QString, account_id: f64, signing_in: f64) -> QString {
        qtext(rules::reconnect_plan(
            &accounts_json.to_string(),
            account_id,
            signing_in,
        ))
    }

    fn sign_in_step(
        &self,
        signing_in: f64,
        account: f64,
        state: &QString,
        text: &QString,
        url: &QString,
        fix: &QString,
        page_visible: bool,
        sign_in_button_visible: bool,
    ) -> QString {
        qtext(rules::sign_in_step_plan(
            signing_in,
            account,
            &state.to_string(),
            &text.to_string(),
            &url.to_string(),
            &fix.to_string(),
            page_visible,
            sign_in_button_visible,
        ))
    }

    fn microsoft_sign_in_step(
        &self,
        signing_in: f64,
        account: f64,
        state: &QString,
        json_text: &QString,
        fix: &QString,
        page_visible: bool,
        sign_in_button_visible: bool,
    ) -> QString {
        qtext(rules::microsoft_sign_in_step_plan(
            signing_in,
            account,
            &state.to_string(),
            &json_text.to_string(),
            &fix.to_string(),
            page_visible,
            sign_in_button_visible,
        ))
    }

    fn health(&self, states_json: &QString, id: f64) -> QString {
        qtext(rules::health_json(&states_json.to_string(), id))
    }

    fn account_action(&self, fix: &QString, state: &QString, sign_in: &QString) -> QString {
        qtext(rules::account_action(
            &fix.to_string(),
            &state.to_string(),
            &sign_in.to_string(),
        ))
    }

    fn toast_style(&self, error: bool) -> QString {
        qtext(rules::toast_style(error))
    }

    fn unsent_counted(
        &self,
        removing_json: &QString,
        account: f64,
        outbox: i32,
        drafts: i32,
    ) -> QString {
        qtext(rules::unsent_counted_plan(
            &removing_json.to_string(),
            account,
            i64::from(outbox),
            i64::from(drafts),
        ))
    }

    fn account_removed(
        &self,
        removing_json: &QString,
        account: f64,
        error: &QString,
        account_id: f64,
    ) -> QString {
        qtext(rules::account_removed_plan(
            &removing_json.to_string(),
            account,
            &error.to_string(),
            account_id,
        ))
    }

    fn archive_folders(&self, account: f64, account_id: f64, json_text: &QString) -> QString {
        qtext(rules::archive_folders_plan(
            account,
            account_id,
            &json_text.to_string(),
        ))
    }

    fn account_updated(
        &self,
        account: f64,
        error: &QString,
        account_id: f64,
        importing_for: f64,
    ) -> QString {
        qtext(rules::account_updated_plan(
            account,
            &error.to_string(),
            account_id,
            importing_for,
        ))
    }

    fn error_toast(&self, error: &QString) -> QString {
        qtext(rules::error_toast_plan(&error.to_string()))
    }

    fn fix_finished(
        &self,
        account: f64,
        state: &QString,
        account_id: f64,
        fixing: &QString,
        accounts_json: &QString,
    ) -> QString {
        qtext(rules::fix_finished_plan(
            account,
            &state.to_string(),
            account_id,
            &fixing.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn bridge_certificates(&self, account: f64, account_id: f64, json_text: &QString) -> QString {
        qtext(rules::bridge_certificates_plan(
            account,
            account_id,
            &json_text.to_string(),
        ))
    }

    fn services_ready(&self, account: f64, account_id: f64, json_text: &QString) -> QString {
        qtext(rules::services_ready_plan(
            account,
            account_id,
            &json_text.to_string(),
        ))
    }

    fn account_avatar_result(
        &self,
        account: f64,
        account_id: f64,
        ok: bool,
        message: &QString,
    ) -> QString {
        qtext(rules::account_avatar_result_plan(
            account,
            account_id,
            ok,
            &message.to_string(),
        ))
    }

    fn parse_plain_text(&self, raw_json: &QString) -> bool {
        rules::parse_plain_text(&raw_json.to_string())
    }

    fn parse_undo_send(&self, raw_json: &QString) -> i32 {
        rules::parse_undo_send(&raw_json.to_string()) as i32
    }

    fn parse_booking_notify(&self, raw_json: &QString) -> bool {
        rules::parse_booking_notify(&raw_json.to_string())
    }

    fn undo_send_values(&self) -> QString {
        qtext(rules::undo_send_values())
    }

    fn domains_placeholder(&self, domains_json: &QString) -> QString {
        qtext(rules::domains_placeholder(&domains_json.to_string()))
    }

    fn system_notifications(&self, state: &QString) -> QString {
        qtext(rules::system_notifications(&state.to_string()))
    }

    fn sidebar_counts_value(&self, value: &QString) -> QString {
        qtext(rules::sidebar_counts_value(&value.to_string()))
    }

    fn match_html_mail(&self, raw: &QString) -> bool {
        rules::match_html_mail_checked(&raw.to_string())
    }

    fn sync_window_changed(&self, current: &QString, value: &QString) -> bool {
        rules::sync_window_changed(&current.to_string(), &value.to_string())
    }

    fn remove_details(&self, unsent: i32, local_drafts: i32) -> QString {
        qtext(rules::remove_details(
            i64::from(unsent),
            i64::from(local_drafts),
        ))
    }

    fn account_notify(
        &self,
        account_json: &QString,
        scope: &QString,
        default_scope: &QString,
    ) -> QString {
        qtext(rules::account_notify_plan(
            &account_json.to_string(),
            &scope.to_string(),
            &default_scope.to_string(),
        ))
    }

    fn account_drag_shown(
        &self,
        visible: bool,
        is_accounts: bool,
        account_id: f64,
        adding: bool,
        narrow: bool,
        list_open: bool,
    ) -> bool {
        rules::account_drag_shown(
            visible, is_accounts, account_id, adding, narrow, list_open,
        )
    }

    fn command_page(
        &self,
        agent_command_json: &QString,
        agents_json: &QString,
        executable: &QString,
    ) -> QString {
        qtext(rules::command_page_plan(
            &agent_command_json.to_string(),
            &agents_json.to_string(),
            &executable.to_string(),
        ))
    }

    fn key_made(
        &self,
        pending_json: &QString,
        agent: f64,
        key: &QString,
        agents_json: &QString,
    ) -> QString {
        qtext(rules::key_made_plan(
            &pending_json.to_string(),
            agent,
            &key.to_string(),
            &agents_json.to_string(),
        ))
    }

    fn activity_ready(&self, agent: f64, agent_id: f64, json_text: &QString) -> QString {
        qtext(rules::activity_ready_plan(
            agent,
            agent_id,
            &json_text.to_string(),
        ))
    }

    fn agent_failed(&self, text: &QString) -> QString {
        qtext(rules::agent_failed_plan(&text.to_string()))
    }

    fn agents_json_changed(&self, ai_view: &QString, agent_id: f64, all_activity: bool) -> QString {
        qtext(rules::agents_json_changed_plan(
            &ai_view.to_string(),
            agent_id,
            all_activity,
        ))
    }

    fn agent_removed(&self, agent_json: &QString, agent_id: f64) -> QString {
        qtext(rules::agent_removed_plan(
            &agent_json.to_string(),
            agent_id,
        ))
    }

    fn agent_open_target(&self, target: &QString) -> QString {
        qtext(rules::agent_open_target_plan(&target.to_string()))
    }
}
