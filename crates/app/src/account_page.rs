//! `AccountPageCore`: the QML adapter for `mailbox_app_core::account_page`.
//!
//! The account page's derived state, fix/bridge state transitions, action rules, service status
//! kinds, archive choices and name-edit validation live in `app-core`. QML keeps the item tree,
//! layouts, animations, loaders, dialogs, timers, focus calls, localized text, QML object
//! identity and imperative UI actions.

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
        type AccountPageCore = super::AccountPageCoreRust;

        #[qinvokable]
        #[cxx_name = "accountKind"]
        fn account_kind(&self, account_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountMark"]
        fn account_mark(&self, account_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "usedMarks"]
        fn used_marks(&self, accounts_json: &QString, account_id: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "iconLabel"]
        fn icon_label(&self, name: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "commitName"]
        fn commit_name(&self, text: &QString, saved_name: &QString, enter: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "restoreName"]
        fn restore_name(&self, saved_name: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "nameErrorClears"]
        fn name_error_clears(&self, text: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "nameEscapeAccepts"]
        fn name_escape_accepts(&self, text: &QString, saved_name: &QString, error: &QString)
            -> bool;
        #[qinvokable]
        #[cxx_name = "avatarReset"]
        fn avatar_reset(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "syncFacts"]
        fn sync_facts(&self, sync_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "bridgeFailed"]
        fn bridge_failed(&self, fix: &QString, fix_step: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "fixAfterLive"]
        fn fix_after_live(&self, live_fix: &QString, checking: bool, signing_in: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "fixAfterSigning"]
        fn fix_after_signing(
            &self,
            signing_in: bool,
            checking: bool,
            live_fix: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fixClearsStep"]
        fn fix_clears_step(&self, fix: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "fixAnswered"]
        fn fix_answered(&self, state: &QString, live_fix: &QString, fix: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openPassword"]
        fn open_password(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "canSubmitPassword"]
        fn can_submit_password(&self, text: &QString, checking: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "closePassword"]
        fn close_password(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "passwordEditResetsStep"]
        fn password_edit_resets_step(&self, fix: &QString, fix_step: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "passwordErrorKind"]
        fn password_error_kind(&self, fix_step: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "focusFix"]
        fn focus_fix(&self, fix: &QString, bridge_facts_null: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "focusFixResume"]
        fn focus_fix_resume(&self, focus_waits: bool, bridge_facts_null: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "cardKind"]
        fn card_kind(&self, fix: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "signInButtonTarget"]
        fn sign_in_button_target(&self, fix: &QString, microsoft: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "archiveOptions"]
        fn archive_options(&self, facts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "archiveRow"]
        fn archive_row(&self, facts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "archiveChoiceChanged"]
        fn archive_choice_changed(&self, facts_json: &QString, value: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "certificateWhenKind"]
        fn certificate_when_kind(&self, valid_from: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "signInView"]
        fn sign_in_view(
            &self,
            account_json: &QString,
            sync_json: &QString,
            fix: &QString,
            sign_in_expired: bool,
            sign_in_waiting: bool,
            bridge_failed: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fixStepsKind"]
        fn fix_steps_kind(&self, fix: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fixCardInfo"]
        fn fix_card_info(
            &self,
            account_json: &QString,
            fix: &QString,
            fix_step: &QString,
            sign_in_waiting: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fixActions"]
        fn fix_actions(&self, fix: &QString, waiting: bool, password_open: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "fixBusyAction"]
        fn fix_busy_action(
            &self,
            fix: &QString,
            checking: bool,
            signing_in: bool,
            waiting: bool,
        ) -> i32;
        #[qinvokable]
        #[cxx_name = "fixAction"]
        fn fix_action(
            &self,
            index: i32,
            fix: &QString,
            fix_step: &QString,
            sign_in_waiting: bool,
            checking: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "bridgeCardInfo"]
        fn bridge_card_info(&self, bridge_failed: bool, declined: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "bridgeActions"]
        fn bridge_actions(
            &self,
            bridge_failed: bool,
            declined: bool,
            launcher: bool,
            now_null: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "bridgeAction"]
        fn bridge_action(
            &self,
            index: i32,
            bridge_failed: bool,
            declined: bool,
            checking: bool,
            launcher: bool,
            now_null: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "servicesView"]
        fn services_view(
            &self,
            account_json: &QString,
            sync_json: &QString,
            fix: &QString,
            bridge_failed: bool,
            calendars: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "approvalLink"]
        fn approval_link(&self, blocked_json: &QString) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::account_page as rules;

#[derive(Default)]
pub struct AccountPageCoreRust;

fn qtext(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

impl qobject::AccountPageCore {
    fn account_kind(&self, account_json: &QString) -> QString {
        qtext(rules::account_kind(&account_json.to_string()))
    }

    fn account_mark(&self, account_json: &QString) -> QString {
        qtext(rules::account_mark(&account_json.to_string()))
    }

    fn used_marks(&self, accounts_json: &QString, account_id: f64) -> QString {
        qtext(rules::used_marks(&accounts_json.to_string(), account_id))
    }

    fn icon_label(&self, name: &QString) -> QString {
        qtext(rules::icon_label(&name.to_string()))
    }

    fn commit_name(&self, text: &QString, saved_name: &QString, enter: bool) -> QString {
        qtext(rules::commit_name(
            &text.to_string(),
            &saved_name.to_string(),
            enter,
        ))
    }

    fn restore_name(&self, saved_name: &QString) -> QString {
        qtext(rules::restore_name(&saved_name.to_string()))
    }

    fn name_error_clears(&self, text: &QString) -> bool {
        rules::name_error_clears(&text.to_string())
    }

    fn name_escape_accepts(&self, text: &QString, saved_name: &QString, error: &QString) -> bool {
        rules::name_escape_accepts(
            &text.to_string(),
            &saved_name.to_string(),
            &error.to_string(),
        )
    }

    fn avatar_reset(&self) -> QString {
        qtext(rules::avatar_reset())
    }

    fn sync_facts(&self, sync_json: &QString) -> QString {
        qtext(rules::sync_facts(&sync_json.to_string()))
    }

    fn bridge_failed(&self, fix: &QString, fix_step: &QString) -> bool {
        rules::bridge_failed(&fix.to_string(), &fix_step.to_string())
    }

    fn fix_after_live(&self, live_fix: &QString, checking: bool, signing_in: bool) -> QString {
        qtext(rules::fix_after_live(
            &live_fix.to_string(),
            checking,
            signing_in,
        ))
    }

    fn fix_after_signing(
        &self,
        signing_in: bool,
        checking: bool,
        live_fix: &QString,
    ) -> QString {
        qtext(rules::fix_after_signing(
            signing_in,
            checking,
            &live_fix.to_string(),
        ))
    }

    fn fix_clears_step(&self, fix: &QString) -> bool {
        rules::fix_clears_step(&fix.to_string())
    }

    fn fix_answered(&self, state: &QString, live_fix: &QString, fix: &QString) -> QString {
        qtext(rules::fix_answered(
            &state.to_string(),
            &live_fix.to_string(),
            &fix.to_string(),
        ))
    }

    fn open_password(&self) -> QString {
        qtext(rules::open_password())
    }

    fn can_submit_password(&self, text: &QString, checking: bool) -> bool {
        rules::can_submit_password(&text.to_string(), checking)
    }

    fn close_password(&self) -> QString {
        qtext(rules::close_password())
    }

    fn password_edit_resets_step(&self, fix: &QString, fix_step: &QString) -> bool {
        rules::password_edit_resets_step(&fix.to_string(), &fix_step.to_string())
    }

    fn password_error_kind(&self, fix_step: &QString) -> QString {
        qtext(rules::password_error_kind(&fix_step.to_string()))
    }

    fn focus_fix(&self, fix: &QString, bridge_facts_null: bool) -> QString {
        qtext(rules::focus_fix(&fix.to_string(), bridge_facts_null))
    }

    fn focus_fix_resume(&self, focus_waits: bool, bridge_facts_null: bool) -> bool {
        rules::focus_fix_resume(focus_waits, bridge_facts_null)
    }

    fn card_kind(&self, fix: &QString) -> QString {
        qtext(rules::card_kind(&fix.to_string()))
    }

    fn sign_in_button_target(&self, fix: &QString, microsoft: bool) -> QString {
        qtext(rules::sign_in_button_target(
            &fix.to_string(),
            microsoft,
        ))
    }

    fn archive_options(&self, facts_json: &QString) -> QString {
        qtext(rules::archive_options(&facts_json.to_string()))
    }

    fn archive_row(&self, facts_json: &QString) -> QString {
        qtext(rules::archive_row(&facts_json.to_string()))
    }

    fn archive_choice_changed(&self, facts_json: &QString, value: &QString) -> bool {
        rules::archive_choice_changed(&facts_json.to_string(), &value.to_string())
    }

    fn certificate_when_kind(&self, valid_from: &QString) -> QString {
        qtext(rules::certificate_when_kind(&valid_from.to_string()))
    }

    fn sign_in_view(
        &self,
        account_json: &QString,
        sync_json: &QString,
        fix: &QString,
        sign_in_expired: bool,
        sign_in_waiting: bool,
        bridge_failed: bool,
    ) -> QString {
        qtext(rules::sign_in_view(
            &account_json.to_string(),
            &sync_json.to_string(),
            &fix.to_string(),
            sign_in_expired,
            sign_in_waiting,
            bridge_failed,
        ))
    }

    fn fix_steps_kind(&self, fix: &QString) -> QString {
        qtext(rules::fix_steps_kind(&fix.to_string()))
    }

    fn fix_card_info(
        &self,
        account_json: &QString,
        fix: &QString,
        fix_step: &QString,
        sign_in_waiting: bool,
    ) -> QString {
        qtext(rules::fix_card_info(
            &account_json.to_string(),
            &fix.to_string(),
            &fix_step.to_string(),
            sign_in_waiting,
        ))
    }

    fn fix_actions(&self, fix: &QString, waiting: bool, password_open: bool) -> QString {
        qtext(rules::fix_actions(
            &fix.to_string(),
            waiting,
            password_open,
        ))
    }

    fn fix_busy_action(
        &self,
        fix: &QString,
        checking: bool,
        signing_in: bool,
        waiting: bool,
    ) -> i32 {
        rules::fix_busy_action(&fix.to_string(), checking, signing_in, waiting)
    }

    fn fix_action(
        &self,
        index: i32,
        fix: &QString,
        fix_step: &QString,
        sign_in_waiting: bool,
        checking: bool,
    ) -> QString {
        qtext(rules::fix_action_plan(
            index,
            &fix.to_string(),
            &fix_step.to_string(),
            sign_in_waiting,
            checking,
        ))
    }

    fn bridge_card_info(&self, bridge_failed: bool, declined: bool) -> QString {
        qtext(rules::bridge_card_info(bridge_failed, declined))
    }

    fn bridge_actions(
        &self,
        bridge_failed: bool,
        declined: bool,
        launcher: bool,
        now_null: bool,
    ) -> QString {
        qtext(rules::bridge_actions(
            bridge_failed,
            declined,
            launcher,
            now_null,
        ))
    }

    fn bridge_action(
        &self,
        index: i32,
        bridge_failed: bool,
        declined: bool,
        checking: bool,
        launcher: bool,
        now_null: bool,
    ) -> QString {
        qtext(rules::bridge_action_plan(
            index,
            bridge_failed,
            declined,
            checking,
            launcher,
            now_null,
        ))
    }

    fn services_view(
        &self,
        account_json: &QString,
        sync_json: &QString,
        fix: &QString,
        bridge_failed: bool,
        calendars: i32,
    ) -> QString {
        qtext(rules::services_view(
            &account_json.to_string(),
            &sync_json.to_string(),
            &fix.to_string(),
            bridge_failed,
            calendars,
        ))
    }

    fn approval_link(&self, blocked_json: &QString) -> QString {
        qtext(rules::approval_link(&blocked_json.to_string()))
    }
}
