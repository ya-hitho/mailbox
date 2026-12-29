//! `KeyboardSettingsCore`: the QML adapter for `mailbox_app_core::keyboard_settings`.
//!
//! The state and rules live in `app-core`; this bridge forwards inputs and invokables and keeps
//! the derived properties in step. QML keeps the widgets, focus, layout and `qsTr` wording.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(
            QString,
            table_json,
            READ,
            WRITE = set_table_json,
            NOTIFY,
            cxx_name = "tableJson"
        )]
        #[qproperty(
            QString,
            saved_json,
            READ,
            WRITE = set_saved_json,
            NOTIFY,
            cxx_name = "savedJson"
        )]
        #[qproperty(
            QString,
            words_json,
            READ,
            WRITE = set_words_json,
            NOTIFY,
            cxx_name = "wordsJson"
        )]
        #[qproperty(
            QString,
            search_text,
            READ,
            WRITE = set_search_text,
            NOTIFY,
            cxx_name = "searchText"
        )]
        #[qproperty(
            QString,
            recorder_keys_text,
            READ,
            WRITE = set_recorder_keys_text,
            NOTIFY,
            cxx_name = "recorderKeysText"
        )]
        #[qproperty(QString, own_keys_json, READ, NOTIFY, cxx_name = "ownKeysJson")]
        #[qproperty(i32, own_count, READ, NOTIFY, cxx_name = "ownCount")]
        #[qproperty(bool, whole_problem, READ, NOTIFY, cxx_name = "wholeProblem")]
        #[qproperty(QString, query, READ, NOTIFY)]
        #[qproperty(QString, key_query, READ, NOTIFY, cxx_name = "keyQuery")]
        #[qproperty(i32, first_group, READ, NOTIFY, cxx_name = "firstGroup")]
        #[qproperty(i32, shown_count, READ, NOTIFY, cxx_name = "shownCount")]
        #[qproperty(i32, revision, READ, NOTIFY)]
        #[qproperty(QString, reset_list_json, READ, NOTIFY, cxx_name = "resetListJson")]
        #[qproperty(QString, reset_state_json, READ, NOTIFY, cxx_name = "resetStateJson")]
        #[qproperty(
            QString,
            recording_action,
            READ,
            NOTIFY,
            cxx_name = "recordingAction"
        )]
        #[qproperty(QString, waiting_json, READ, NOTIFY, cxx_name = "waitingJson")]
        #[qproperty(bool, key_search, READ, NOTIFY, cxx_name = "keySearch")]
        #[qproperty(bool, wants_esc, READ, NOTIFY, cxx_name = "wantsEsc")]
        #[qproperty(QString, undo_focus_json, READ, NOTIFY, cxx_name = "undoFocusJson")]
        type KeyboardSettingsCore = super::KeyboardSettingsCoreRust;

        fn set_table_json(self: Pin<&mut KeyboardSettingsCore>, table_json: QString);
        fn set_saved_json(self: Pin<&mut KeyboardSettingsCore>, saved_json: QString);
        fn set_words_json(self: Pin<&mut KeyboardSettingsCore>, words_json: QString);
        fn set_search_text(self: Pin<&mut KeyboardSettingsCore>, search_text: QString);
        fn set_recorder_keys_text(
            self: Pin<&mut KeyboardSettingsCore>,
            recorder_keys_text: QString,
        );

        #[qinvokable]
        fn matches(self: &KeyboardSettingsCore, action: &QString) -> bool;
        #[qinvokable]
        fn record(self: Pin<&mut KeyboardSettingsCore>, action: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "cancelRecording"]
        fn cancel_recording(self: Pin<&mut KeyboardSettingsCore>) -> QString;
        #[qinvokable]
        #[cxx_name = "keepAccepted"]
        fn keep_accepted(self: Pin<&mut KeyboardSettingsCore>, ok: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "replaceOutcome"]
        fn replace_outcome(
            self: Pin<&mut KeyboardSettingsCore>,
            action: &QString,
            keys: &QString,
            offer: &QString,
            answer_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "removeKey"]
        fn remove_key(
            self: Pin<&mut KeyboardSettingsCore>,
            action: &QString,
            keys: &QString,
            answer_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "removeProblem"]
        fn remove_problem(
            self: Pin<&mut KeyboardSettingsCore>,
            position: i32,
            problem_json: &QString,
            changed: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "clearProblemsResult"]
        fn clear_problems_result(self: Pin<&mut KeyboardSettingsCore>) -> QString;
        #[qinvokable]
        #[cxx_name = "preparePreset"]
        fn prepare_preset(
            self: Pin<&mut KeyboardSettingsCore>,
            id: &QString,
            clashes_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "switchPreset"]
        fn switch_preset(
            self: Pin<&mut KeyboardSettingsCore>,
            aside: i32,
            changed: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "prepareResetAll"]
        fn prepare_reset_all(self: Pin<&mut KeyboardSettingsCore>) -> QString;
        #[qinvokable]
        #[cxx_name = "setKeySearch"]
        fn set_key_search(self: Pin<&mut KeyboardSettingsCore>, on: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "clearSearch"]
        fn clear_search(self: Pin<&mut KeyboardSettingsCore>, presses_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "clearWaiting"]
        fn clear_waiting(self: Pin<&mut KeyboardSettingsCore>) -> bool;
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::keyboard_settings::KeyboardSettings;
use serde::Serialize;

pub struct KeyboardSettingsCoreRust {
    core: KeyboardSettings,
    table_json: QString,
    saved_json: QString,
    words_json: QString,
    search_text: QString,
    recorder_keys_text: QString,
    own_keys_json: QString,
    own_count: i32,
    whole_problem: bool,
    query: QString,
    key_query: QString,
    first_group: i32,
    shown_count: i32,
    revision: i32,
    reset_list_json: QString,
    reset_state_json: QString,
    recording_action: QString,
    waiting_json: QString,
    key_search: bool,
    wants_esc: bool,
    undo_focus_json: QString,
}

impl Default for KeyboardSettingsCoreRust {
    fn default() -> Self {
        let core = KeyboardSettings::default();
        let own_keys_json = core.own_keys_json();
        let reset_list_json = core.reset_list_json();
        let reset_state_json = core.reset_state_json();
        let waiting_json = core.waiting_json();
        let undo_focus_json = core.undo_focus_json();
        let first_group = core.first_group();
        let query = core.query();
        let key_query = core.key_query();
        let revision = core.revision();
        Self {
            core,
            table_json: QString::default(),
            saved_json: QString::default(),
            words_json: QString::default(),
            search_text: QString::default(),
            recorder_keys_text: QString::default(),
            own_keys_json: QString::from(own_keys_json.as_str()),
            own_count: 0,
            whole_problem: false,
            query: QString::from(query.as_str()),
            key_query: QString::from(key_query.as_str()),
            first_group,
            shown_count: 0,
            revision,
            reset_list_json: QString::from(reset_list_json.as_str()),
            reset_state_json: QString::from(reset_state_json.as_str()),
            recording_action: QString::default(),
            waiting_json: QString::from(waiting_json.as_str()),
            key_search: false,
            wants_esc: false,
            undo_focus_json: QString::from(undo_focus_json.as_str()),
        }
    }
}

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn json_of<T: Serialize>(value: &T) -> QString {
    let json = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
    QString::from(json.as_str())
}

impl qobject::KeyboardSettingsCore {
    /// Copies every derived output back to its QML property, only when it changed. A QML signal
    /// handler can call back into the core, so the loop re-reads the state after each signal.
    fn sync_core(mut self: Pin<&mut Self>) {
        loop {
            let (
                own_keys_json,
                own_count,
                whole_problem,
                query,
                key_query,
                first_group,
                shown_count,
                revision,
                reset_list_json,
                reset_state_json,
                recording_action,
                waiting_json,
                key_search,
                wants_esc,
                undo_focus_json,
            ) = {
                let core = &self.rust().core;
                (
                    core.own_keys_json(),
                    i32::try_from(core.own_count()).unwrap_or(i32::MAX),
                    core.whole_problem(),
                    core.query(),
                    core.key_query(),
                    core.first_group(),
                    i32::try_from(core.shown_count()).unwrap_or(i32::MAX),
                    core.revision(),
                    core.reset_list_json(),
                    core.reset_state_json(),
                    core.recording_action().to_owned(),
                    core.waiting_json(),
                    core.key_search(),
                    core.wants_esc(),
                    core.undo_focus_json(),
                )
            };
            if self.own_keys_json.to_string() != own_keys_json {
                self.as_mut().rust_mut().own_keys_json = text(own_keys_json);
                self.as_mut().own_keys_json_changed();
            } else if self.own_count != own_count {
                self.as_mut().rust_mut().own_count = own_count;
                self.as_mut().own_count_changed();
            } else if self.whole_problem != whole_problem {
                self.as_mut().rust_mut().whole_problem = whole_problem;
                self.as_mut().whole_problem_changed();
            } else if self.query.to_string() != query {
                self.as_mut().rust_mut().query = text(query);
                self.as_mut().query_changed();
            } else if self.key_query.to_string() != key_query {
                self.as_mut().rust_mut().key_query = text(key_query);
                self.as_mut().key_query_changed();
            } else if self.first_group != first_group {
                self.as_mut().rust_mut().first_group = first_group;
                self.as_mut().first_group_changed();
            } else if self.shown_count != shown_count {
                self.as_mut().rust_mut().shown_count = shown_count;
                self.as_mut().shown_count_changed();
            } else if self.revision != revision {
                self.as_mut().rust_mut().revision = revision;
                self.as_mut().revision_changed();
            } else if self.reset_list_json.to_string() != reset_list_json {
                self.as_mut().rust_mut().reset_list_json = text(reset_list_json);
                self.as_mut().reset_list_json_changed();
            } else if self.reset_state_json.to_string() != reset_state_json {
                self.as_mut().rust_mut().reset_state_json = text(reset_state_json);
                self.as_mut().reset_state_json_changed();
            } else if self.recording_action.to_string() != recording_action {
                self.as_mut().rust_mut().recording_action = text(recording_action);
                self.as_mut().recording_action_changed();
            } else if self.waiting_json.to_string() != waiting_json {
                self.as_mut().rust_mut().waiting_json = text(waiting_json);
                self.as_mut().waiting_json_changed();
            } else if self.key_search != key_search {
                self.as_mut().rust_mut().key_search = key_search;
                self.as_mut().key_search_changed();
            } else if self.wants_esc != wants_esc {
                self.as_mut().rust_mut().wants_esc = wants_esc;
                self.as_mut().wants_esc_changed();
            } else if self.undo_focus_json.to_string() != undo_focus_json {
                self.as_mut().rust_mut().undo_focus_json = text(undo_focus_json);
                self.as_mut().undo_focus_json_changed();
            } else {
                break;
            }
        }
    }

    fn set_table_json(mut self: Pin<&mut Self>, table_json: QString) {
        if self.table_json == table_json {
            return;
        }
        let value = table_json.to_string();
        self.as_mut().rust_mut().table_json = table_json;
        self.as_mut().rust_mut().core.set_table_json(&value);
        self.as_mut().table_json_changed();
        self.sync_core();
    }

    fn set_saved_json(mut self: Pin<&mut Self>, saved_json: QString) {
        if self.saved_json == saved_json {
            return;
        }
        let value = saved_json.to_string();
        self.as_mut().rust_mut().saved_json = saved_json;
        self.as_mut().rust_mut().core.set_saved_json(&value);
        self.as_mut().saved_json_changed();
        self.sync_core();
    }

    fn set_words_json(mut self: Pin<&mut Self>, words_json: QString) {
        if self.words_json == words_json {
            return;
        }
        let value = words_json.to_string();
        self.as_mut().rust_mut().words_json = words_json;
        self.as_mut().rust_mut().core.set_words_json(&value);
        self.as_mut().words_json_changed();
        self.sync_core();
    }

    fn set_search_text(mut self: Pin<&mut Self>, search_text: QString) {
        if self.search_text == search_text {
            return;
        }
        let value = search_text.to_string();
        self.as_mut().rust_mut().search_text = search_text;
        self.as_mut().rust_mut().core.set_search_text(&value);
        self.as_mut().search_text_changed();
        self.sync_core();
    }

    fn set_recorder_keys_text(mut self: Pin<&mut Self>, recorder_keys_text: QString) {
        if self.recorder_keys_text == recorder_keys_text {
            return;
        }
        let value = recorder_keys_text.to_string();
        self.as_mut().rust_mut().recorder_keys_text = recorder_keys_text;
        self.as_mut()
            .rust_mut()
            .core
            .set_recorder_keys_text(&value);
        self.as_mut().recorder_keys_text_changed();
        self.sync_core();
    }

    fn matches(&self, action: &QString) -> bool {
        self.rust().core.matches(&action.to_string())
    }

    fn record(mut self: Pin<&mut Self>, action: &QString) -> QString {
        let action = action.to_string();
        let outcome = self.as_mut().rust_mut().core.record(&action);
        self.sync_core();
        json_of(&outcome)
    }

    fn cancel_recording(mut self: Pin<&mut Self>) -> QString {
        let previous = self.as_mut().rust_mut().core.cancel_recording();
        self.sync_core();
        match previous {
            Some(action) => text(action),
            None => QString::default(),
        }
    }

    fn keep_accepted(mut self: Pin<&mut Self>, ok: bool) -> bool {
        let accepted = self.as_mut().rust_mut().core.keep_accepted(ok);
        self.sync_core();
        accepted
    }

    fn replace_outcome(
        mut self: Pin<&mut Self>,
        action: &QString,
        keys: &QString,
        offer: &QString,
        answer_json: &QString,
    ) -> QString {
        let action = action.to_string();
        let keys = keys.to_string();
        let offer = offer.to_string();
        let answer_json = answer_json.to_string();
        let outcome = self.as_mut().rust_mut().core.replace_outcome(
            &action,
            &keys,
            &offer,
            &answer_json,
        );
        self.sync_core();
        json_of(&outcome)
    }

    fn remove_key(
        mut self: Pin<&mut Self>,
        action: &QString,
        keys: &QString,
        answer_json: &QString,
    ) -> QString {
        let action = action.to_string();
        let keys = keys.to_string();
        let answer_json = answer_json.to_string();
        let outcome = self
            .as_mut()
            .rust_mut()
            .core
            .remove_key(&action, &keys, &answer_json);
        self.sync_core();
        json_of(&outcome)
    }

    fn remove_problem(
        mut self: Pin<&mut Self>,
        position: i32,
        problem_json: &QString,
        changed: bool,
    ) -> QString {
        let problem_json = problem_json.to_string();
        let outcome =
            self.as_mut()
                .rust_mut()
                .core
                .remove_problem(position, &problem_json, changed);
        self.sync_core();
        json_of(&outcome)
    }

    fn clear_problems_result(mut self: Pin<&mut Self>) -> QString {
        let outcome = self.as_mut().rust_mut().core.clear_problems();
        self.sync_core();
        json_of(&outcome)
    }

    fn prepare_preset(
        mut self: Pin<&mut Self>,
        id: &QString,
        clashes_json: &QString,
    ) -> QString {
        let id = id.to_string();
        let clashes_json = clashes_json.to_string();
        let outcome = self
            .as_mut()
            .rust_mut()
            .core
            .prepare_preset(&id, &clashes_json);
        self.sync_core();
        json_of(&outcome)
    }

    fn switch_preset(mut self: Pin<&mut Self>, aside: i32, changed: bool) -> QString {
        let outcome = self.as_mut().rust_mut().core.switch_preset(aside, changed);
        self.sync_core();
        json_of(&outcome)
    }

    fn prepare_reset_all(mut self: Pin<&mut Self>) -> QString {
        let outcome = self.as_mut().rust_mut().core.prepare_reset_all();
        self.sync_core();
        json_of(&outcome)
    }

    fn set_key_search(mut self: Pin<&mut Self>, on: bool) -> bool {
        let changed = self.as_mut().rust_mut().core.set_key_search(on);
        self.sync_core();
        changed
    }

    fn clear_search(mut self: Pin<&mut Self>, presses_json: &QString) -> bool {
        let presses_json = presses_json.to_string();
        let changed = self
            .as_mut()
            .rust_mut()
            .core
            .clear_search(&presses_json);
        self.sync_core();
        changed
    }

    fn clear_waiting(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().core.clear_waiting();
        self.sync_core();
        changed
    }
}
