//! `TextEditorFlowCore`: the QML adapter for `mailbox_app_core::text_editor_flow`.
//!
//! The session state and decisions live in `app-core`. This bridge only converts JSON and
//! strings; `TextEditorFlow.qml` keeps the editor fields, popups, focus, signals and the
//! localized words.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type TextEditorFlowCore = super::TextEditorFlowCoreRust;

        #[qinvokable]
        #[cxx_name = "sessionOf"]
        fn session_of(&self, sessions_json: &QString, draft_id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setSession"]
        fn set_session(
            &self,
            sessions_json: &QString,
            draft_id: &QString,
            session_json: &QString,
        ) -> QString;
        #[qinvokable]
        fn locked(&self, sessions_json: &QString, state_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "sendReason"]
        fn send_reason(&self, sessions_json: &QString, state_json: &QString) -> QString;
        #[qinvokable]
        fn notice(&self, sessions_json: &QString, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "noticeTone"]
        fn notice_tone(&self, sessions_json: &QString, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "noticeIcon"]
        fn notice_icon(&self, sessions_json: &QString, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "noticeAction"]
        fn notice_action(&self, sessions_json: &QString, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "actPlan"]
        fn act_plan(&self, sessions_json: &QString, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "requestPlan"]
        fn request_plan(
            &self,
            sessions_json: &QString,
            state_json: &QString,
            on: bool,
            check_json: &QString,
            name: &QString,
            subject: &QString,
            plain_text: bool,
            editor_html: &QString,
            shown_ids_json: &QString,
            problem: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "answerProceed"]
        fn answer_proceed(&self, proceed: bool, has_ask: bool, has_state: bool) -> bool;
        #[qinvokable]
        fn loss(
            &self,
            html: &QString,
            shown_ids_json: &QString,
            state_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "startPlan"]
        fn start_plan(
            &self,
            sessions_json: &QString,
            state_json: &QString,
            text: &QString,
            name: &QString,
            subject: &QString,
        ) -> QString;
        #[qinvokable]
        fn problem(&self, session_json: &QString, detail_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sweepPlan"]
        fn sweep_plan(&self, sessions_json: &QString, live_draft_ids_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "savedLoad"]
        fn saved_load(
            &self,
            sessions_json: &QString,
            draft_id: &QString,
            current_text: &QString,
            text: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "handedOff"]
        fn handed_off(&self, sessions_json: &QString, draft_id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "endedPlan"]
        fn ended_plan(
            &self,
            sessions_json: &QString,
            draft_id: &QString,
            outcome: &QString,
            host_present: bool,
            problem: &QString,
        ) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::text_editor_flow as rules;

#[derive(Default)]
pub struct TextEditorFlowCoreRust;

fn qstring(value: String) -> QString {
    QString::from(value.as_str())
}

impl qobject::TextEditorFlowCore {
    fn session_of(&self, sessions_json: &QString, draft_id: &QString) -> QString {
        qstring(rules::session_of(
            &sessions_json.to_string(),
            &draft_id.to_string(),
        ))
    }

    fn set_session(
        &self,
        sessions_json: &QString,
        draft_id: &QString,
        session_json: &QString,
    ) -> QString {
        qstring(rules::set_session(
            &sessions_json.to_string(),
            &draft_id.to_string(),
            &session_json.to_string(),
        ))
    }

    fn locked(&self, sessions_json: &QString, state_json: &QString) -> bool {
        rules::locked(&sessions_json.to_string(), &state_json.to_string())
    }

    fn send_reason(&self, sessions_json: &QString, state_json: &QString) -> QString {
        qstring(rules::send_reason(
            &sessions_json.to_string(),
            &state_json.to_string(),
        ))
    }

    fn notice(&self, sessions_json: &QString, state_json: &QString) -> QString {
        qstring(rules::notice(
            &sessions_json.to_string(),
            &state_json.to_string(),
        ))
    }

    fn notice_tone(&self, sessions_json: &QString, state_json: &QString) -> QString {
        qstring(
            rules::notice_tone(&sessions_json.to_string(), &state_json.to_string()).to_owned(),
        )
    }

    fn notice_icon(&self, sessions_json: &QString, state_json: &QString) -> QString {
        qstring(
            rules::notice_icon(&sessions_json.to_string(), &state_json.to_string()).to_owned(),
        )
    }

    fn notice_action(&self, sessions_json: &QString, state_json: &QString) -> QString {
        qstring(
            rules::notice_action(&sessions_json.to_string(), &state_json.to_string()).to_owned(),
        )
    }

    fn act_plan(&self, sessions_json: &QString, state_json: &QString) -> QString {
        qstring(rules::act_plan(
            &sessions_json.to_string(),
            &state_json.to_string(),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn request_plan(
        &self,
        sessions_json: &QString,
        state_json: &QString,
        on: bool,
        check_json: &QString,
        name: &QString,
        subject: &QString,
        plain_text: bool,
        editor_html: &QString,
        shown_ids_json: &QString,
        problem: &QString,
    ) -> QString {
        qstring(rules::request_plan(
            &sessions_json.to_string(),
            &state_json.to_string(),
            on,
            &check_json.to_string(),
            &name.to_string(),
            &subject.to_string(),
            plain_text,
            &editor_html.to_string(),
            &shown_ids_json.to_string(),
            &problem.to_string(),
        ))
    }

    fn answer_proceed(&self, proceed: bool, has_ask: bool, has_state: bool) -> bool {
        rules::answer_proceed(proceed, has_ask, has_state)
    }

    fn loss(&self, html: &QString, shown_ids_json: &QString, state_json: &QString) -> QString {
        qstring(rules::loss_info(
            &html.to_string(),
            &shown_ids_json.to_string(),
            &state_json.to_string(),
        ))
    }

    fn start_plan(
        &self,
        sessions_json: &QString,
        state_json: &QString,
        text: &QString,
        name: &QString,
        subject: &QString,
    ) -> QString {
        qstring(rules::start_plan(
            &sessions_json.to_string(),
            &state_json.to_string(),
            &text.to_string(),
            &name.to_string(),
            &subject.to_string(),
        ))
    }

    fn problem(&self, session_json: &QString, detail_json: &QString) -> QString {
        qstring(rules::problem_detail(
            &session_json.to_string(),
            &detail_json.to_string(),
        ))
    }

    fn sweep_plan(&self, sessions_json: &QString, live_draft_ids_json: &QString) -> QString {
        qstring(rules::sweep_plan(
            &sessions_json.to_string(),
            &live_draft_ids_json.to_string(),
        ))
    }

    fn saved_load(
        &self,
        sessions_json: &QString,
        draft_id: &QString,
        current_text: &QString,
        text: &QString,
    ) -> bool {
        rules::saved_load(
            &sessions_json.to_string(),
            &draft_id.to_string(),
            &current_text.to_string(),
            &text.to_string(),
        )
    }

    fn handed_off(&self, sessions_json: &QString, draft_id: &QString) -> QString {
        qstring(rules::handed_off_plan(
            &sessions_json.to_string(),
            &draft_id.to_string(),
        ))
    }

    fn ended_plan(
        &self,
        sessions_json: &QString,
        draft_id: &QString,
        outcome: &QString,
        host_present: bool,
        problem: &QString,
    ) -> QString {
        qstring(rules::ended_plan(
            &sessions_json.to_string(),
            &draft_id.to_string(),
            &outcome.to_string(),
            host_present,
            &problem.to_string(),
        ))
    }
}
