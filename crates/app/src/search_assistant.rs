//! `SearchAssistantCore`: the QML adapter for `mailbox_app_core::search_assistant`.
//!
//! The rules and state live in `app-core`. QML binds the field, the thread list and the people
//! and date inputs into this object, reads the derived state from `stateJson`, and applies the
//! field or date-picker actions the invokables return.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, state_json, READ, NOTIFY, cxx_name = "stateJson")]
        #[qproperty(QString, teach_json, READ, NOTIFY, cxx_name = "teachJson")]
        #[qproperty(QString, word, READ, NOTIFY)]
        #[qproperty(QString, value_key, READ, NOTIFY, cxx_name = "valueKey")]
        #[qproperty(QString, value_text, READ, NOTIFY, cxx_name = "valueText")]
        #[qproperty(QString, problem_key, READ, NOTIFY, cxx_name = "problemKey")]
        #[qproperty(i32, current, READ, NOTIFY)]
        #[qproperty(
            QString,
            recent_json,
            READ,
            WRITE = set_recent_json,
            NOTIFY,
            cxx_name = "recentJson"
        )]
        #[qproperty(QString, text, READ, WRITE = set_text, NOTIFY)]
        #[qproperty(i32, caret, READ, WRITE = set_caret, NOTIFY)]
        #[qproperty(QString, chips_json, READ, WRITE = set_chips_json, NOTIFY, cxx_name = "chipsJson")]
        #[qproperty(QString, names_json, READ, WRITE = set_names_json, NOTIFY, cxx_name = "namesJson")]
        #[qproperty(bool, focused, READ, WRITE = set_focused, NOTIFY)]
        #[qproperty(bool, searching, READ, WRITE = set_searching, NOTIFY)]
        #[qproperty(
            QString,
            thread_query_error,
            READ,
            WRITE = set_thread_query_error,
            NOTIFY,
            cxx_name = "threadQueryError"
        )]
        #[qproperty(bool, date_open, READ, WRITE = set_date_open, NOTIFY, cxx_name = "dateOpen")]
        #[qproperty(
            QString,
            accounts_json,
            READ,
            WRITE = set_accounts_json,
            NOTIFY,
            cxx_name = "accountsJson"
        )]
        #[qproperty(
            QString,
            people_value_json,
            READ,
            WRITE = set_people_value_json,
            NOTIFY,
            cxx_name = "peopleValueJson"
        )]
        #[qproperty(
            QString,
            people_word_json,
            READ,
            WRITE = set_people_word_json,
            NOTIFY,
            cxx_name = "peopleWordJson"
        )]
        #[qproperty(
            QString,
            people_problem_json,
            READ,
            WRITE = set_people_problem_json,
            NOTIFY,
            cxx_name = "peopleProblemJson"
        )]
        #[qproperty(
            QString,
            date_context_json,
            READ,
            WRITE = set_date_context_json,
            NOTIFY,
            cxx_name = "dateContextJson"
        )]
        #[qproperty(
            QString,
            labels_json,
            READ,
            WRITE = set_labels_json,
            NOTIFY,
            cxx_name = "labelsJson"
        )]
        #[qproperty(QString, pending_key, READ, WRITE = set_pending_key, NOTIFY, cxx_name = "pendingKey")]
        #[qproperty(i32, pending_start, READ, WRITE = set_pending_start, NOTIFY, cxx_name = "pendingStart")]
        #[qproperty(bool, dismissed, READ, WRITE = set_dismissed, NOTIFY)]
        #[qproperty(bool, committed, READ, WRITE = set_committed, NOTIFY)]
        #[qproperty(i32, kb, READ, WRITE = set_kb, NOTIFY)]
        #[qproperty(i32, teach_index, READ, WRITE = set_teach_index, NOTIFY, cxx_name = "teachIndex")]
        type SearchAssistantCore = super::SearchAssistantCoreRust;

        fn set_text(self: Pin<&mut SearchAssistantCore>, text: QString);
        fn set_caret(self: Pin<&mut SearchAssistantCore>, caret: i32);
        fn set_chips_json(self: Pin<&mut SearchAssistantCore>, chips_json: QString);
        fn set_names_json(self: Pin<&mut SearchAssistantCore>, names_json: QString);
        fn set_focused(self: Pin<&mut SearchAssistantCore>, focused: bool);
        fn set_searching(self: Pin<&mut SearchAssistantCore>, searching: bool);
        fn set_thread_query_error(self: Pin<&mut SearchAssistantCore>, thread_query_error: QString);
        fn set_date_open(self: Pin<&mut SearchAssistantCore>, date_open: bool);
        fn set_accounts_json(self: Pin<&mut SearchAssistantCore>, accounts_json: QString);
        fn set_people_value_json(self: Pin<&mut SearchAssistantCore>, people_value_json: QString);
        fn set_people_word_json(self: Pin<&mut SearchAssistantCore>, people_word_json: QString);
        fn set_people_problem_json(self: Pin<&mut SearchAssistantCore>, people_problem_json: QString);
        fn set_date_context_json(self: Pin<&mut SearchAssistantCore>, date_context_json: QString);
        fn set_labels_json(self: Pin<&mut SearchAssistantCore>, labels_json: QString);
        fn set_pending_key(self: Pin<&mut SearchAssistantCore>, pending_key: QString);
        fn set_pending_start(self: Pin<&mut SearchAssistantCore>, pending_start: i32);
        fn set_dismissed(self: Pin<&mut SearchAssistantCore>, dismissed: bool);
        fn set_committed(self: Pin<&mut SearchAssistantCore>, committed: bool);
        fn set_kb(self: Pin<&mut SearchAssistantCore>, kb: i32);
        fn set_teach_index(self: Pin<&mut SearchAssistantCore>, teach_index: i32);
        fn set_recent_json(self: Pin<&mut SearchAssistantCore>, recent_json: QString);

        #[qinvokable]
        #[cxx_name = "commit"]
        fn commit(
            self: Pin<&mut SearchAssistantCore>,
            clause: &QString,
            start: i32,
            end: i32,
            person_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "pickFilter"]
        fn pick_filter(
            self: Pin<&mut SearchAssistantCore>,
            filter_json: &QString,
            start: i32,
            end: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "pickOption"]
        fn pick_option(
            self: Pin<&mut SearchAssistantCore>,
            option_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "typedClause"]
        fn typed_clause(self: &SearchAssistantCore) -> QString;
        #[qinvokable]
        #[cxx_name = "commitTyped"]
        fn commit_typed(self: Pin<&mut SearchAssistantCore>) -> QString;
        #[qinvokable]
        #[cxx_name = "pickRecent"]
        fn pick_recent(self: Pin<&mut SearchAssistantCore>, index: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "acceptCompletion"]
        fn accept_completion(self: Pin<&mut SearchAssistantCore>) -> QString;
        #[qinvokable]
        #[cxx_name = "save"]
        fn save(self: Pin<&mut SearchAssistantCore>);
        #[qinvokable]
        #[cxx_name = "keys"]
        fn keys(
            self: Pin<&mut SearchAssistantCore>,
            key: &QString,
            no_modifier: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "optionsFor"]
        fn options_for(
            self: &SearchAssistantCore,
            key: &QString,
            value: &QString,
            people_json: &QString,
            date_context_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "matches"]
        fn matches(self: &SearchAssistantCore, label: &QString, value: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "quoted"]
        fn quoted(self: &SearchAssistantCore, value: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "isoDate"]
        fn iso_date(self: &SearchAssistantCore, year: i32, month: i32, day: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "initialNames"]
        fn initial_names(self: &SearchAssistantCore, current_names_json: &QString) -> QString;
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::search_assistant::{Action, Assistant, Key};

pub struct SearchAssistantCoreRust {
    assistant: Assistant,
    state_json: QString,
    teach_json: QString,
    word: QString,
    value_key: QString,
    value_text: QString,
    problem_key: QString,
    current: i32,
    recent_json: QString,
    text: QString,
    caret: i32,
    chips_json: QString,
    names_json: QString,
    focused: bool,
    searching: bool,
    thread_query_error: QString,
    date_open: bool,
    accounts_json: QString,
    people_value_json: QString,
    people_word_json: QString,
    people_problem_json: QString,
    date_context_json: QString,
    labels_json: QString,
    pending_key: QString,
    pending_start: i32,
    dismissed: bool,
    committed: bool,
    kb: i32,
    teach_index: i32,
}

impl Default for SearchAssistantCoreRust {
    fn default() -> Self {
        let assistant = Assistant::new();
        let state_json = QString::from(assistant.state_json());
        let teach_json = QString::from(assistant.teach_json().as_str());
        let word = QString::from(assistant.word());
        let value_key = QString::from(assistant.value_key());
        let value_text = QString::from(assistant.value_text());
        let problem_key = QString::from(assistant.problem_key());
        let current = assistant.current();
        let recent_json = QString::from(assistant.recent_json());
        Self {
            assistant,
            state_json,
            teach_json,
            word,
            value_key,
            value_text,
            problem_key,
            current,
            recent_json,
            text: QString::default(),
            caret: 0,
            chips_json: QString::from("[]"),
            names_json: QString::from("{}"),
            focused: false,
            searching: false,
            thread_query_error: QString::default(),
            date_open: false,
            accounts_json: QString::from("[]"),
            people_value_json: QString::from("[]"),
            people_word_json: QString::from("[]"),
            people_problem_json: QString::from("[]"),
            date_context_json: QString::default(),
            labels_json: QString::default(),
            pending_key: QString::default(),
            pending_start: 0,
            dismissed: false,
            committed: false,
            kb: -1,
            teach_index: -1,
        }
    }
}

fn action_json(action: Action) -> QString {
    let json = serde_json::to_string(&action)
        .unwrap_or_else(|_| "{\"kind\":\"none\"}".into());
    QString::from(json.as_str())
}

fn key_from_name(name: &str) -> Option<Key> {
    Some(match name {
        "escape" => Key::Escape,
        "enter" => Key::Enter,
        "down" => Key::Down,
        "up" => Key::Up,
        "left" => Key::Left,
        "right" => Key::Right,
        "tab" => Key::Tab,
        _ => return None,
    })
}

impl qobject::SearchAssistantCore {
    /// Copies state the core mutates (pending chip, popover flags, keyboard row, recent
    /// searches and the derived state) back to the QML properties.
    fn sync_assistant(mut self: Pin<&mut Self>) {
        // A QML signal handler may call back into the core (the people search and teach index
        // do). Re-read the state after every signal, so an outer call never writes stale values
        // back after a nested call already moved on.
        loop {
            let (
                pending_key,
                pending_start,
                dismissed,
                committed,
                kb,
                recent,
                state,
                teach,
                word,
                value_key,
                value_text,
                problem_key,
                current,
            ) = {
                let assistant = &self.rust().assistant;
                (
                    assistant.pending_key().to_owned(),
                    assistant.pending_start(),
                    assistant.dismissed(),
                    assistant.committed(),
                    assistant.kb(),
                    assistant.recent_json().to_owned(),
                    assistant.state_json().to_owned(),
                    assistant.teach_json(),
                    assistant.word().to_owned(),
                    assistant.value_key().to_owned(),
                    assistant.value_text().to_owned(),
                    assistant.problem_key().to_owned(),
                    assistant.current(),
                )
            };
            if self.pending_key.to_string() != pending_key {
                self.as_mut().rust_mut().pending_key = QString::from(pending_key.as_str());
                self.as_mut().pending_key_changed();
            } else if self.pending_start != pending_start {
                self.as_mut().rust_mut().pending_start = pending_start;
                self.as_mut().pending_start_changed();
            } else if self.dismissed != dismissed {
                self.as_mut().rust_mut().dismissed = dismissed;
                self.as_mut().dismissed_changed();
            } else if self.committed != committed {
                self.as_mut().rust_mut().committed = committed;
                self.as_mut().committed_changed();
            } else if self.kb != kb {
                self.as_mut().rust_mut().kb = kb;
                self.as_mut().kb_changed();
            } else if self.recent_json.to_string() != recent {
                self.as_mut().rust_mut().recent_json = QString::from(recent.as_str());
                self.as_mut().recent_json_changed();
            } else if self.state_json.to_string() != state {
                self.as_mut().rust_mut().state_json = QString::from(state.as_str());
                self.as_mut().state_json_changed();
            } else if self.teach_json.to_string() != teach {
                self.as_mut().rust_mut().teach_json = QString::from(teach.as_str());
                self.as_mut().teach_json_changed();
            } else if self.word.to_string() != word {
                self.as_mut().rust_mut().word = QString::from(word.as_str());
                self.as_mut().word_changed();
            } else if self.value_key.to_string() != value_key {
                self.as_mut().rust_mut().value_key = QString::from(value_key.as_str());
                self.as_mut().value_key_changed();
            } else if self.value_text.to_string() != value_text {
                self.as_mut().rust_mut().value_text = QString::from(value_text.as_str());
                self.as_mut().value_text_changed();
            } else if self.problem_key.to_string() != problem_key {
                self.as_mut().rust_mut().problem_key = QString::from(problem_key.as_str());
                self.as_mut().problem_key_changed();
            } else if self.current != current {
                self.as_mut().rust_mut().current = current;
                self.as_mut().current_changed();
            } else {
                break;
            }
        }
    }

    fn set_text(mut self: Pin<&mut Self>, text: QString) {
        if self.text == text {
            return;
        }
        let value = text.to_string();
        self.as_mut().rust_mut().text = text;
        self.as_mut().rust_mut().assistant.set_text(&value);
        self.as_mut().text_changed();
        self.sync_assistant();
    }

    fn set_caret(mut self: Pin<&mut Self>, caret: i32) {
        if self.caret == caret {
            return;
        }
        self.as_mut().rust_mut().caret = caret;
        self.as_mut().rust_mut().assistant.set_caret(caret);
        self.as_mut().caret_changed();
        self.sync_assistant();
    }

    fn set_chips_json(mut self: Pin<&mut Self>, chips_json: QString) {
        if self.chips_json == chips_json {
            return;
        }
        let value = chips_json.to_string();
        self.as_mut().rust_mut().chips_json = chips_json;
        self.as_mut().rust_mut().assistant.set_chips_json(&value);
        self.as_mut().chips_json_changed();
        self.sync_assistant();
    }

    fn set_names_json(mut self: Pin<&mut Self>, names_json: QString) {
        if self.names_json == names_json {
            return;
        }
        let value = names_json.to_string();
        self.as_mut().rust_mut().names_json = names_json;
        self.as_mut().rust_mut().assistant.set_names_json(&value);
        self.as_mut().names_json_changed();
        self.sync_assistant();
    }

    fn set_focused(mut self: Pin<&mut Self>, focused: bool) {
        if self.focused == focused {
            return;
        }
        self.as_mut().rust_mut().focused = focused;
        self.as_mut().rust_mut().assistant.set_focused(focused);
        self.as_mut().focused_changed();
        self.sync_assistant();
    }

    fn set_searching(mut self: Pin<&mut Self>, searching: bool) {
        if self.searching == searching {
            return;
        }
        self.as_mut().rust_mut().searching = searching;
        self.as_mut().rust_mut().assistant.set_searching(searching);
        self.as_mut().searching_changed();
        self.sync_assistant();
    }

    fn set_thread_query_error(mut self: Pin<&mut Self>, error: QString) {
        if self.thread_query_error == error {
            return;
        }
        let value = error.to_string();
        self.as_mut().rust_mut().thread_query_error = error;
        self.as_mut().rust_mut().assistant.set_thread_query_error(&value);
        self.as_mut().thread_query_error_changed();
        self.sync_assistant();
    }

    fn set_date_open(mut self: Pin<&mut Self>, open: bool) {
        if self.date_open == open {
            return;
        }
        self.as_mut().rust_mut().date_open = open;
        self.as_mut().rust_mut().assistant.set_date_open(open);
        self.as_mut().date_open_changed();
        self.sync_assistant();
    }

    fn set_accounts_json(mut self: Pin<&mut Self>, accounts_json: QString) {
        if self.accounts_json == accounts_json {
            return;
        }
        let value = accounts_json.to_string();
        self.as_mut().rust_mut().accounts_json = accounts_json;
        self.as_mut().rust_mut().assistant.set_accounts_json(&value);
        self.as_mut().accounts_json_changed();
        self.sync_assistant();
    }

    fn set_people_value_json(mut self: Pin<&mut Self>, people_json: QString) {
        if self.people_value_json == people_json {
            return;
        }
        let value = people_json.to_string();
        self.as_mut().rust_mut().people_value_json = people_json;
        self.as_mut().rust_mut().assistant.set_people_value_json(&value);
        self.as_mut().people_value_json_changed();
        self.sync_assistant();
    }

    fn set_people_word_json(mut self: Pin<&mut Self>, people_json: QString) {
        if self.people_word_json == people_json {
            return;
        }
        let value = people_json.to_string();
        self.as_mut().rust_mut().people_word_json = people_json;
        self.as_mut().rust_mut().assistant.set_people_word_json(&value);
        self.as_mut().people_word_json_changed();
        self.sync_assistant();
    }

    fn set_people_problem_json(mut self: Pin<&mut Self>, people_json: QString) {
        if self.people_problem_json == people_json {
            return;
        }
        let value = people_json.to_string();
        self.as_mut().rust_mut().people_problem_json = people_json;
        self.as_mut().rust_mut().assistant.set_people_problem_json(&value);
        self.as_mut().people_problem_json_changed();
        self.sync_assistant();
    }

    fn set_date_context_json(mut self: Pin<&mut Self>, date_context_json: QString) {
        if self.date_context_json == date_context_json {
            return;
        }
        let value = date_context_json.to_string();
        self.as_mut().rust_mut().date_context_json = date_context_json;
        self.as_mut().rust_mut().assistant.set_date_context_json(&value);
        self.as_mut().date_context_json_changed();
        self.sync_assistant();
    }

    fn set_labels_json(mut self: Pin<&mut Self>, labels_json: QString) {
        if self.labels_json == labels_json {
            return;
        }
        let value = labels_json.to_string();
        self.as_mut().rust_mut().labels_json = labels_json;
        self.as_mut().rust_mut().assistant.set_labels_json(&value);
        self.as_mut().labels_json_changed();
        self.sync_assistant();
    }

    fn set_pending_key(mut self: Pin<&mut Self>, pending_key: QString) {
        if self.pending_key == pending_key {
            return;
        }
        let value = pending_key.to_string();
        self.as_mut().rust_mut().pending_key = pending_key;
        self.as_mut().rust_mut().assistant.set_pending_key(&value);
        self.as_mut().pending_key_changed();
        self.sync_assistant();
    }

    fn set_pending_start(mut self: Pin<&mut Self>, pending_start: i32) {
        if self.pending_start == pending_start {
            return;
        }
        self.as_mut().rust_mut().pending_start = pending_start;
        self.as_mut().rust_mut().assistant.set_pending_start(pending_start);
        self.as_mut().pending_start_changed();
        self.sync_assistant();
    }

    fn set_dismissed(mut self: Pin<&mut Self>, dismissed: bool) {
        if self.dismissed == dismissed {
            return;
        }
        self.as_mut().rust_mut().dismissed = dismissed;
        self.as_mut().rust_mut().assistant.set_dismissed(dismissed);
        self.as_mut().dismissed_changed();
        self.sync_assistant();
    }

    fn set_committed(mut self: Pin<&mut Self>, committed: bool) {
        if self.committed == committed {
            return;
        }
        self.as_mut().rust_mut().committed = committed;
        self.as_mut().rust_mut().assistant.set_committed(committed);
        self.as_mut().committed_changed();
        self.sync_assistant();
    }

    fn set_kb(mut self: Pin<&mut Self>, kb: i32) {
        if self.kb == kb {
            return;
        }
        self.as_mut().rust_mut().kb = kb;
        self.as_mut().rust_mut().assistant.set_kb(kb);
        self.as_mut().kb_changed();
        self.sync_assistant();
    }

    fn set_teach_index(mut self: Pin<&mut Self>, teach_index: i32) {
        if self.teach_index == teach_index {
            return;
        }
        self.as_mut().rust_mut().teach_index = teach_index;
        self.as_mut().rust_mut().assistant.set_teach_index(teach_index);
        self.as_mut().teach_index_changed();
        self.sync_assistant();
    }

    fn set_recent_json(mut self: Pin<&mut Self>, recent_json: QString) {
        if self.recent_json == recent_json {
            return;
        }
        let value = recent_json.to_string();
        self.as_mut().rust_mut().recent_json = recent_json;
        self.as_mut().rust_mut().assistant.set_recent_json(&value);
        self.as_mut().recent_json_changed();
        self.sync_assistant();
    }

    fn commit(
        mut self: Pin<&mut Self>,
        clause: &QString,
        start: i32,
        end: i32,
        person_json: &QString,
    ) -> QString {
        let clause = clause.to_string();
        let person = person_json.to_string();
        let person = if person.is_empty() || person == "null" {
            None
        } else {
            Some(person)
        };
        let action = self
            .as_mut()
            .rust_mut()
            .assistant
            .commit(&clause, start, end, person.as_deref());
        self.sync_assistant();
        action_json(action)
    }

    fn pick_filter(
        mut self: Pin<&mut Self>,
        filter_json: &QString,
        start: i32,
        end: i32,
    ) -> QString {
        let filter_json = filter_json.to_string();
        let action = self
            .as_mut()
            .rust_mut()
            .assistant
            .pick_filter(&filter_json, start, end);
        self.sync_assistant();
        action_json(action)
    }

    fn pick_option(mut self: Pin<&mut Self>, option_json: &QString) -> QString {
        let option_json = option_json.to_string();
        let action = self
            .as_mut()
            .rust_mut()
            .assistant
            .pick_option(&option_json);
        self.sync_assistant();
        action_json(action)
    }

    fn typed_clause(&self) -> QString {
        QString::from(self.rust().assistant.typed_clause().as_str())
    }

    fn commit_typed(mut self: Pin<&mut Self>) -> QString {
        let action = self.as_mut().rust_mut().assistant.commit_typed();
        self.sync_assistant();
        action_json(action)
    }

    fn pick_recent(mut self: Pin<&mut Self>, index: i32) -> QString {
        let action = self
            .as_mut()
            .rust_mut()
            .assistant
            .pick_recent(index);
        self.sync_assistant();
        action_json(action)
    }

    fn accept_completion(mut self: Pin<&mut Self>) -> QString {
        let action = self.as_mut().rust_mut().assistant.accept_completion();
        self.sync_assistant();
        action_json(action)
    }

    fn save(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().assistant.save();
        self.sync_assistant();
    }

    fn keys(
        mut self: Pin<&mut Self>,
        key: &QString,
        no_modifier: bool,
    ) -> QString {
        let name = key.to_string();
        let Some(key) = key_from_name(&name) else {
            return QString::from("{\"handled\":false}");
        };
        let outcome = self
            .as_mut()
            .rust_mut()
            .assistant
            .handle_key(key, no_modifier);
        self.sync_assistant();
        let json = serde_json::to_string(&outcome)
            .unwrap_or_else(|_| "{\"handled\":false}".into());
        QString::from(json.as_str())
    }

    fn options_for(
        &self,
        key: &QString,
        value: &QString,
        people_json: &QString,
        date_context_json: &QString,
    ) -> QString {
        let json = self.rust().assistant.options_for_json(
            &key.to_string(),
            &value.to_string(),
            &people_json.to_string(),
            &date_context_json.to_string(),
        );
        QString::from(json.as_str())
    }

    fn matches(&self, label: &QString, value: &QString) -> bool {
        Assistant::matches(&label.to_string(), &value.to_string())
    }

    fn quoted(&self, value: &QString) -> QString {
        QString::from(Assistant::quoted(&value.to_string()).as_str())
    }

    fn iso_date(&self, year: i32, month: i32, day: i32) -> QString {
        QString::from(Assistant::iso(year, month, day).as_str())
    }

    fn initial_names(&self, current_names_json: &QString) -> QString {
        let json = self
            .rust()
            .assistant
            .initial_names_json(&current_names_json.to_string());
        QString::from(json.as_str())
    }
}
