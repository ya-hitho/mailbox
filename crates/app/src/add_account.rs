//! `AddAccountCore`: the QML adapter for `mailbox_app_core::add_account`.
//!
//! The onboarding and import rules and state transitions live in `app-core`. This bridge only
//! converts strings and numbers. `AddAccount.qml` keeps the item tree, animations, timers,
//! focus calls, dialogs, `qsTr` text, bridge calls (`AccountSetup`, `MailService`, `Migrate`)
//! and the QML property mutations the plans ask for.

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
        type AddAccountCore = super::AddAccountCoreRust;

        #[qinvokable]
        fn derive(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "deriveWithShown"]
        fn derive_with_shown(&self, state_json: &QString, shown_view: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "securityName"]
        fn security_name(&self, security: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "canImport"]
        fn can_import(&self, account_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "sameAddress"]
        fn same_address(&self, a: &QString, b: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "importRows"]
        fn import_rows(&self, mail_apps_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "chooseImports"]
        fn choose_imports(&self, mail_apps_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "toggleImport"]
        fn toggle_import(
            &self,
            mail_apps_json: &QString,
            checked_json: &QString,
            key: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "startImport"]
        fn start_import(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importKeepRequest"]
        fn import_keep_request(&self, state_json: &QString, result_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importNext"]
        fn import_next(
            &self,
            state_json: &QString,
            result_json: &QString,
            kept_name: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "skipImport"]
        fn skip_import(&self, state_json: &QString, reason: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "endImport"]
        fn end_import(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openInbox"]
        fn open_inbox(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "helpPage"]
        fn help_page(&self, found_json: &QString, name: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "portForSecurity"]
        fn port_for_security(&self, kind: &QString, security: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "fillFields"]
        fn fill_fields(&self, answer_json: &QString) -> QString;
        #[qinvokable]
        fn settings(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "checkRequest"]
        fn check_request(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "saveRequest"]
        fn save_request(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sentPassword"]
        fn sent_password(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn pick(&self, state_json: &QString, key: &QString) -> QString;
        #[qinvokable]
        fn back(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn primary(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn find(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "applyFound"]
        fn apply_found(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        fn connect(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn save(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "afterCheck"]
        fn after_check(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "findCalendar"]
        fn find_calendar(
            &self,
            state_json: &QString,
            url_json: &QString,
            own: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "skipCalendar"]
        fn skip_calendar(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn edit(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setUpBridge"]
        fn set_up_bridge(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "findBridge"]
        fn find_bridge(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "startBrowser"]
        fn start_browser(&self, state_json: &QString, issuer: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "useAnotherAccount"]
        fn use_another_account(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openGmail"]
        fn open_gmail(&self, state_json: &QString, from: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "leaveForPath"]
        fn leave_for_path(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "useAppPassword"]
        fn use_app_password(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "useOwnApp"]
        fn use_own_app(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "backFromPath"]
        fn back_from_path(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "connectAppPassword"]
        fn connect_app_password(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "finishGmail"]
        fn finish_gmail(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "addCalendar"]
        fn add_calendar(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "readClientFile"]
        fn read_client_file(&self, state_json: &QString, url: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "useClientFile"]
        fn use_client_file(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "signInAgain"]
        fn sign_in_again(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountIn"]
        fn account_in(
            &self,
            state_json: &QString,
            name: &QString,
            calendars_json: &QString,
            address: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "handOff"]
        fn hand_off(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "holdFirstSync"]
        fn hold_first_sync(&self, state_json: &QString, name: &QString, address: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "toInbox"]
        fn to_inbox(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "settleSync"]
        fn settle_sync(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "foundArrival"]
        fn found_arrival(&self, state_json: &QString, now_ms: f64, min_spinner_ms: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "googleAnswered"]
        fn google_answered(
            &self,
            state_json: &QString,
            state: &QString,
            text: &QString,
            details: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "microsoftSignIn"]
        fn microsoft_sign_in(
            &self,
            state_json: &QString,
            account: i32,
            state: &QString,
            json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "keyringChecked"]
        fn keyring_checked(&self, state_json: &QString, ready: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "bridgeFound"]
        fn bridge_found(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        fn checked(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "calendarFound"]
        fn calendar_found(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        fn saved(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "googleClientRead"]
        fn google_client_read(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "googleClientSaved"]
        fn google_client_saved(&self, state_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "calendarSignIn"]
        fn calendar_sign_in(
            &self,
            state_json: &QString,
            state: &QString,
            text: &QString,
            url: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "windowActive"]
        fn window_active(&self, state_json: &QString, now_ms: f64) -> QString;
        #[qinvokable]
        fn enter(&self, step: &QString, own_enter: bool) -> QString;
        #[qinvokable]
        fn forget(&self) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::add_account as rules;
use serde_json::Value;

#[derive(Default)]
pub struct AddAccountCoreRust;

fn text(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

fn state_value(state_json: &QString) -> Value {
    serde_json::from_str(&state_json.to_string()).unwrap_or(Value::Null)
}

impl qobject::AddAccountCore {
    fn derive(&self, state_json: &QString) -> QString {
        text(rules::decide_json(&state_json.to_string()))
    }

    fn derive_with_shown(&self, state_json: &QString, shown_view: &QString) -> QString {
        text(rules::decide_with_shown_json(
            &state_json.to_string(),
            &shown_view.to_string(),
        ))
    }

    fn security_name(&self, security: &QString) -> QString {
        text(rules::security_name(&security.to_string()))
    }

    fn can_import(&self, account_json: &QString) -> bool {
        let account: Value = serde_json::from_str(&account_json.to_string()).unwrap_or(Value::Null);
        rules::can_import(&account)
    }

    fn same_address(&self, a: &QString, b: &QString) -> bool {
        rules::same_address(&a.to_string(), &b.to_string())
    }

    fn import_rows(&self, mail_apps_json: &QString) -> QString {
        text(rules::import_rows_json(&mail_apps_json.to_string()))
    }

    fn choose_imports(&self, mail_apps_json: &QString) -> QString {
        text(rules::choose_imports_plan_json(&mail_apps_json.to_string()))
    }

    fn toggle_import(
        &self,
        mail_apps_json: &QString,
        checked_json: &QString,
        key: &QString,
    ) -> QString {
        text(rules::toggle_import_json(
            &mail_apps_json.to_string(),
            &checked_json.to_string(),
            &key.to_string(),
        ))
    }

    fn start_import(&self, state_json: &QString) -> QString {
        text(rules::start_import_plan_json(&state_json.to_string()))
    }

    fn import_keep_request(&self, state_json: &QString, result_json: &QString) -> QString {
        text(rules::import_keep_request_json(
            &state_json.to_string(),
            &result_json.to_string(),
        ))
    }

    fn import_next(
        &self,
        state_json: &QString,
        result_json: &QString,
        kept_name: &QString,
    ) -> QString {
        text(rules::import_next_plan_json(
            &state_json.to_string(),
            &result_json.to_string(),
            &kept_name.to_string(),
        ))
    }

    fn skip_import(&self, state_json: &QString, reason: &QString) -> QString {
        text(rules::skip_import_plan_json(
            &state_json.to_string(),
            &reason.to_string(),
        ))
    }

    fn end_import(&self, state_json: &QString) -> QString {
        text(rules::end_import_plan_json(&state_json.to_string()))
    }

    fn open_inbox(&self, state_json: &QString) -> QString {
        text(rules::open_inbox_plan_json(&state_json.to_string()))
    }

    fn help_page(&self, found_json: &QString, name: &QString) -> QString {
        text(rules::help_page(&found_json.to_string(), &name.to_string()))
    }

    fn port_for_security(&self, kind: &QString, security: &QString) -> i32 {
        rules::port_for_security(&kind.to_string(), &security.to_string())
    }

    fn fill_fields(&self, answer_json: &QString) -> QString {
        text(rules::fill_fields_json(&answer_json.to_string()))
    }

    fn settings(&self, state_json: &QString) -> QString {
        text(rules::settings_json(&state_value(state_json)))
    }

    fn check_request(&self, state_json: &QString) -> QString {
        text(rules::check_request_json(&state_value(state_json)))
    }

    fn save_request(&self, state_json: &QString) -> QString {
        text(rules::save_request_json(&state_value(state_json)))
    }

    fn sent_password(&self, state_json: &QString) -> QString {
        text(rules::sent_password(&state_value(state_json)))
    }

    fn pick(&self, state_json: &QString, key: &QString) -> QString {
        text(rules::pick_plan(&state_value(state_json), &key.to_string()))
    }

    fn back(&self, state_json: &QString) -> QString {
        text(rules::back_plan_json(&state_json.to_string()))
    }

    fn primary(&self, state_json: &QString) -> QString {
        text(rules::primary_plan_json(&state_json.to_string()))
    }

    fn find(&self, state_json: &QString) -> QString {
        text(rules::find_plan_json(&state_json.to_string()))
    }

    fn apply_found(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::apply_found_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn connect(&self, state_json: &QString) -> QString {
        text(rules::connect_plan_json(&state_json.to_string()))
    }

    fn save(&self, state_json: &QString) -> QString {
        text(rules::save_plan_json(&state_json.to_string()))
    }

    fn after_check(&self, state_json: &QString) -> QString {
        text(rules::after_check_plan_json(&state_json.to_string()))
    }

    fn find_calendar(&self, state_json: &QString, url_json: &QString, own: bool) -> QString {
        text(rules::find_calendar_plan_json(
            &state_json.to_string(),
            &url_json.to_string(),
            own,
        ))
    }

    fn skip_calendar(&self, state_json: &QString) -> QString {
        text(rules::skip_calendar_plan_json(&state_json.to_string()))
    }

    fn edit(&self, state_json: &QString) -> QString {
        text(rules::edit_plan_json(&state_json.to_string()))
    }

    fn set_up_bridge(&self, state_json: &QString) -> QString {
        text(rules::set_up_bridge_plan_json(&state_json.to_string()))
    }

    fn find_bridge(&self, state_json: &QString) -> QString {
        text(rules::find_bridge_plan_json(&state_json.to_string()))
    }

    fn start_browser(&self, state_json: &QString, issuer: &QString) -> QString {
        text(rules::start_browser_plan_json(
            &state_json.to_string(),
            &issuer.to_string(),
        ))
    }

    fn use_another_account(&self, state_json: &QString) -> QString {
        text(rules::use_another_account_plan_json(&state_json.to_string()))
    }

    fn open_gmail(&self, state_json: &QString, from: &QString) -> QString {
        text(rules::open_gmail_plan_json(
            &state_json.to_string(),
            &from.to_string(),
        ))
    }

    fn leave_for_path(&self, state_json: &QString) -> QString {
        text(rules::leave_for_path_plan(&state_value(state_json)))
    }

    fn use_app_password(&self, state_json: &QString) -> QString {
        text(rules::use_app_password_plan_json(&state_json.to_string()))
    }

    fn use_own_app(&self, state_json: &QString) -> QString {
        text(rules::use_own_app_plan_json(&state_json.to_string()))
    }

    fn back_from_path(&self, state_json: &QString) -> QString {
        text(rules::back_from_path_plan_json(&state_json.to_string()))
    }

    fn connect_app_password(&self, state_json: &QString) -> QString {
        text(rules::connect_app_password_plan_json(&state_json.to_string()))
    }

    fn finish_gmail(&self, state_json: &QString) -> QString {
        text(rules::finish_gmail_plan_json(&state_json.to_string()))
    }

    fn add_calendar(&self, state_json: &QString) -> QString {
        text(rules::add_calendar_plan_json(&state_json.to_string()))
    }

    fn read_client_file(&self, state_json: &QString, url: &QString) -> QString {
        text(rules::read_client_file_plan_json(
            &state_json.to_string(),
            &url.to_string(),
        ))
    }

    fn use_client_file(&self, state_json: &QString) -> QString {
        text(rules::use_client_file_plan_json(&state_json.to_string()))
    }

    fn sign_in_again(&self, state_json: &QString) -> QString {
        text(rules::sign_in_again_plan_json(&state_json.to_string()))
    }

    fn account_in(
        &self,
        state_json: &QString,
        name: &QString,
        calendars_json: &QString,
        address: &QString,
    ) -> QString {
        text(rules::account_in_plan_json(
            &state_json.to_string(),
            &name.to_string(),
            &calendars_json.to_string(),
            &address.to_string(),
        ))
    }

    fn hand_off(&self, state_json: &QString) -> QString {
        text(rules::hand_off_plan_json(&state_json.to_string()))
    }

    fn hold_first_sync(&self, state_json: &QString, name: &QString, address: &QString) -> QString {
        text(rules::hold_first_sync_plan_json(
            &state_json.to_string(),
            &name.to_string(),
            &address.to_string(),
        ))
    }

    fn to_inbox(&self, state_json: &QString) -> QString {
        text(rules::to_inbox_plan_json(&state_json.to_string()))
    }

    fn settle_sync(&self, state_json: &QString) -> QString {
        text(rules::settle_sync_plan_json(&state_json.to_string()))
    }

    fn found_arrival(&self, state_json: &QString, now_ms: f64, min_spinner_ms: f64) -> QString {
        text(rules::found_arrival_plan_json(
            &state_json.to_string(),
            now_ms,
            min_spinner_ms,
        ))
    }

    fn google_answered(
        &self,
        state_json: &QString,
        state: &QString,
        text_value: &QString,
        details: &QString,
    ) -> QString {
        text(rules::google_answered_plan_json(
            &state_json.to_string(),
            &state.to_string(),
            &text_value.to_string(),
            &details.to_string(),
        ))
    }

    fn microsoft_sign_in(
        &self,
        state_json: &QString,
        account: i32,
        state: &QString,
        json: &QString,
    ) -> QString {
        text(rules::microsoft_sign_in_plan_json(
            &state_json.to_string(),
            i64::from(account),
            &state.to_string(),
            &json.to_string(),
        ))
    }

    fn keyring_checked(&self, state_json: &QString, ready: bool) -> QString {
        text(rules::keyring_checked_plan_json(
            &state_json.to_string(),
            ready,
        ))
    }

    fn bridge_found(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::bridge_found_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn checked(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::checked_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn calendar_found(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::calendar_found_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn saved(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::saved_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn google_client_read(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::google_client_read_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn google_client_saved(&self, state_json: &QString, answer_json: &QString) -> QString {
        text(rules::google_client_saved_plan_json(
            &state_json.to_string(),
            &answer_json.to_string(),
        ))
    }

    fn calendar_sign_in(
        &self,
        state_json: &QString,
        state: &QString,
        text_value: &QString,
        url: &QString,
    ) -> QString {
        text(rules::calendar_sign_in_plan_json(
            &state_json.to_string(),
            &state.to_string(),
            &text_value.to_string(),
            &url.to_string(),
        ))
    }

    fn window_active(&self, state_json: &QString, now_ms: f64) -> QString {
        text(rules::window_active_plan_json(
            &state_json.to_string(),
            now_ms,
        ))
    }

    fn enter(&self, step: &QString, own_enter: bool) -> QString {
        text(rules::enter_plan(&step.to_string(), own_enter))
    }

    fn forget(&self) -> QString {
        text(rules::forget_plan())
    }
}
