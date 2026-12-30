//! Toolkit-free state and rules for the mail search assistant (`SearchAssistant.qml`).
//!
//! The assistant explains the query language under the search field: it reads the word under the
//! caret, shows the filters and values a key takes, finishes plain words, teaches clauses, keeps
//! the recent searches and turns clicks and keys into query changes. QML keeps the layout, the
//! field and the callbacks to `Composer.searchPeople` and `ThreadListModel.queryProblem`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Localized labels from QML (`qsTr`). The English defaults serve tests and a missing map.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Labels {
    #[serde(rename = "from")]
    pub from_label: String,
    #[serde(rename = "to")]
    pub to_label: String,
    #[serde(rename = "subject")]
    pub subject_label: String,
    #[serde(rename = "in")]
    pub in_label: String,
    #[serde(rename = "unread")]
    pub unread_label: String,
    #[serde(rename = "starred")]
    pub starred_label: String,
    #[serde(rename = "attachment")]
    pub attachment_label: String,
    #[serde(rename = "after")]
    pub after_label: String,
    #[serde(rename = "automated")]
    pub automated_label: String,
    #[serde(rename = "hintFilter")]
    pub hint_filter: String,
    #[serde(rename = "hintFrom")]
    pub hint_from: String,
    #[serde(rename = "hintFolder")]
    pub hint_folder: String,
    #[serde(rename = "teachSameAs")]
    pub teach_same_as: String,
    #[serde(rename = "teachTypeIt")]
    pub teach_type_it: String,
    #[serde(rename = "teachBecomes")]
    pub teach_becomes: String,
    #[serde(rename = "roleInbox")]
    pub role_inbox: String,
    #[serde(rename = "roleSent")]
    pub role_sent: String,
    #[serde(rename = "roleDrafts")]
    pub role_drafts: String,
    #[serde(rename = "roleArchive")]
    pub role_archive: String,
    #[serde(rename = "roleStarred")]
    pub role_starred: String,
    #[serde(rename = "roleSpam")]
    pub role_spam: String,
    #[serde(rename = "roleTrash")]
    pub role_trash: String,
    #[serde(rename = "isUnread")]
    pub is_unread: String,
    #[serde(rename = "isStarred")]
    pub is_starred: String,
    #[serde(rename = "isAutomated")]
    pub is_automated: String,
    #[serde(rename = "hasAttachment")]
    pub has_attachment: String,
    #[serde(rename = "pickDate")]
    pub pick_date: String,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            from_label: "From".into(),
            to_label: "To".into(),
            subject_label: "Subject".into(),
            in_label: "Folder".into(),
            unread_label: "Unread".into(),
            starred_label: "Starred".into(),
            attachment_label: "Attachment".into(),
            after_label: "Date".into(),
            automated_label: "Automated".into(),
            hint_filter: "Filter".into(),
            hint_from: "From".into(),
            hint_folder: "Folder".into(),
            teach_same_as: "Same as".into(),
            teach_type_it: "Type it:".into(),
            teach_becomes: "Becomes".into(),
            role_inbox: "Inbox".into(),
            role_sent: "Sent".into(),
            role_drafts: "Drafts".into(),
            role_archive: "Archive".into(),
            role_starred: "Starred".into(),
            role_spam: "Spam".into(),
            role_trash: "Trash".into(),
            is_unread: "Unread".into(),
            is_starred: "Starred".into(),
            is_automated: "Automated".into(),
            has_attachment: "Attachment".into(),
            pick_date: "Pick a date…".into(),
        }
    }
}

/// One filter of the filter row: a clause adds a chip; a syntax waits for a value.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Filter {
    pub name: String,
    pub label: String,
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub syntax: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clause: Option<String>,
}

/// A localized date row built by QML (`new Date()` and `toLocaleDateString`).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct DateRow {
    pub label: String,
    pub hint: String,
    pub iso: String,
}

/// The date rows QML builds for `after:` and `before:`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct DateContext {
    pub after: Vec<DateRow>,
    pub before: Vec<DateRow>,
}

/// A recent search kept in `search/recent`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentEntry {
    #[serde(default)]
    pub chips: Vec<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// A key event the field lets the assistant handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Down,
    Up,
    Left,
    Right,
    Tab,
}

/// The change a pick or commit asks QML to make.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Action {
    /// Nothing changed.
    None,
    /// Change the search field.
    Field {
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cursor: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        chips: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        names: Option<BTreeMap<String, String>>,
    },
    /// Open the date picker for `key` over the range.
    Date {
        key: String,
        start: i32,
        end: i32,
    },
}

/// When a key session needs `ThreadListModel.queryProblem` before a typed value commits.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TypedNeed {
    pub enter: bool,
    pub tab: bool,
}

/// What a key did, or what QML must still check.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyOutcome {
    pub handled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub need_typed: Option<TypedNeed>,
}

impl KeyOutcome {
    fn handled() -> Self {
        Self {
            handled: true,
            action: None,
            need_typed: None,
        }
    }

    fn ignored() -> Self {
        Self {
            handled: false,
            action: None,
            need_typed: None,
        }
    }

    fn action(action: Action) -> Self {
        Self {
            handled: true,
            action: Some(action),
            need_typed: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct TypedKey {
    key: String,
    value: String,
}

#[derive(Debug, Clone)]
struct Derived {
    filter_list: Vec<Filter>,
    shown_filters: Vec<Filter>,
    word: String,
    word_start: i32,
    word_end: i32,
    typed_key: Option<TypedKey>,
    value_key: String,
    value_text: String,
    value_options: Vec<Value>,
    query_error: String,
    problem_token: String,
    problem_start: i32,
    problem_end: i32,
    problem_key: String,
    problem_shown: bool,
    problem_options: Vec<Value>,
    mode: String,
    current_options: Vec<Value>,
    query_empty: bool,
    recent_searches: Vec<RecentEntry>,
    recent_shown_rows: Vec<Value>,
    folders: Vec<Value>,
    completion: Value,
    current: i32,
    teach: [String; 2],
}

impl Default for Derived {
    fn default() -> Self {
        Self {
            filter_list: Vec::new(),
            shown_filters: Vec::new(),
            word: String::new(),
            word_start: 0,
            word_end: 0,
            typed_key: None,
            value_key: String::new(),
            value_text: String::new(),
            value_options: Vec::new(),
            query_error: String::new(),
            problem_token: String::new(),
            problem_start: -1,
            problem_end: -1,
            problem_key: String::new(),
            problem_shown: false,
            problem_options: Vec::new(),
            mode: String::new(),
            current_options: Vec::new(),
            query_empty: true,
            recent_searches: Vec::new(),
            recent_shown_rows: Vec::new(),
            folders: Vec::new(),
            completion: Value::Null,
            current: -1,
            teach: [String::new(), String::new()],
        }
    }
}

/// The search assistant state and rules.
#[derive(Debug, Clone)]
pub struct Assistant {
    text: String,
    caret: i32,
    chips: Vec<String>,
    names: BTreeMap<String, String>,
    focused: bool,
    searching: bool,
    thread_query_error: String,
    date_open: bool,
    pending_key: String,
    pending_start: i32,
    dismissed: bool,
    committed: bool,
    kb: i32,
    teach_index: i32,
    recent_json: String,
    accounts_json: String,
    people_value_json: String,
    people_word_json: String,
    people_problem_json: String,
    date_context_json: String,
    labels: Labels,
    derived: Derived,
    state_json: String,
}

impl Default for Assistant {
    fn default() -> Self {
        Self::new()
    }
}

impl Assistant {
    pub fn new() -> Self {
        let mut assistant = Self {
            text: String::new(),
            caret: 0,
            chips: Vec::new(),
            names: BTreeMap::new(),
            focused: false,
            searching: false,
            thread_query_error: String::new(),
            date_open: false,
            pending_key: String::new(),
            pending_start: 0,
            dismissed: false,
            committed: false,
            kb: -1,
            teach_index: -1,
            recent_json: "[]".into(),
            accounts_json: "[]".into(),
            people_value_json: "[]".into(),
            people_word_json: "[]".into(),
            people_problem_json: "[]".into(),
            date_context_json: String::new(),
            labels: Labels::default(),
            derived: Derived::default(),
            state_json: String::new(),
        };
        assistant.refresh(false);
        assistant
    }

    pub fn state_json(&self) -> &str {
        &self.state_json
    }

    pub fn recent_json(&self) -> &str {
        &self.recent_json
    }

    pub fn mode(&self) -> &str {
        &self.derived.mode
    }

    pub fn word(&self) -> &str {
        &self.derived.word
    }

    pub fn value_key(&self) -> &str {
        &self.derived.value_key
    }

    pub fn value_text(&self) -> &str {
        &self.derived.value_text
    }

    pub fn current(&self) -> i32 {
        self.derived.current
    }

    pub fn problem_key(&self) -> &str {
        &self.derived.problem_key
    }

    pub fn teach_json(&self) -> String {
        serde_json::to_string(&self.derived.teach).unwrap_or_else(|_| "[\"\",\"\"]".into())
    }

    pub fn kb(&self) -> i32 {
        self.kb
    }

    pub fn pending_key(&self) -> &str {
        &self.pending_key
    }

    pub fn pending_start(&self) -> i32 {
        self.pending_start
    }

    pub fn dismissed(&self) -> bool {
        self.dismissed
    }

    pub fn committed(&self) -> bool {
        self.committed
    }

    // Inputs from QML.

    pub fn set_text(&mut self, text: &str) -> bool {
        if self.text == text {
            return false;
        }
        self.set_field_text(text.to_owned());
        self.refresh(true);
        true
    }

    pub fn set_caret(&mut self, caret: i32) {
        let max = utf16_len(&self.text) as i32;
        let caret = caret.clamp(0, max);
        if self.caret == caret {
            return;
        }
        self.caret = caret;
        self.refresh(true);
    }

    pub fn set_chips_json(&mut self, json: &str) -> bool {
        let Ok(chips) = serde_json::from_str::<Vec<String>>(json) else {
            return false;
        };
        if self.chips == chips {
            return false;
        }
        self.chips = chips;
        self.dismissed = false;
        self.refresh(true);
        true
    }

    pub fn set_names_json(&mut self, json: &str) -> bool {
        let Ok(names) = serde_json::from_str::<BTreeMap<String, String>>(json) else {
            return false;
        };
        if self.names == names {
            return false;
        }
        self.names = names;
        self.refresh(true);
        true
    }

    pub fn set_focused(&mut self, focused: bool) -> bool {
        if self.focused == focused {
            return false;
        }
        self.focused = focused;
        if focused {
            self.dismissed = false;
            if !self.derived.query_error.is_empty() {
                self.committed = true;
            }
        } else if !self.date_open {
            self.save_internal();
            self.pending_key.clear();
        }
        self.refresh(true);
        true
    }

    pub fn set_searching(&mut self, searching: bool) -> bool {
        if self.searching == searching {
            return false;
        }
        self.searching = searching;
        self.refresh(true);
        true
    }

    pub fn set_thread_query_error(&mut self, error: &str) -> bool {
        if self.thread_query_error == error {
            return false;
        }
        self.thread_query_error = error.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_date_open(&mut self, open: bool) -> bool {
        if self.date_open == open {
            return false;
        }
        self.date_open = open;
        self.refresh(true);
        true
    }

    pub fn set_pending_key(&mut self, key: &str) -> bool {
        if self.pending_key == key {
            return false;
        }
        self.pending_key = key.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_pending_start(&mut self, start: i32) -> bool {
        if self.pending_start == start {
            return false;
        }
        self.pending_start = start;
        self.refresh(true);
        true
    }

    pub fn set_dismissed(&mut self, dismissed: bool) -> bool {
        if self.dismissed == dismissed {
            return false;
        }
        self.dismissed = dismissed;
        self.refresh(true);
        true
    }

    pub fn set_committed(&mut self, committed: bool) -> bool {
        if self.committed == committed {
            return false;
        }
        self.committed = committed;
        self.refresh(true);
        true
    }

    pub fn set_kb(&mut self, kb: i32) -> bool {
        if self.kb == kb {
            return false;
        }
        self.kb = kb;
        self.refresh(true);
        true
    }

    pub fn set_teach_index(&mut self, index: i32) -> bool {
        if self.teach_index == index {
            return false;
        }
        self.teach_index = index;
        self.refresh(true);
        true
    }

    pub fn set_recent_json(&mut self, json: &str) -> bool {
        if self.recent_json == json {
            return false;
        }
        self.recent_json = json.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_accounts_json(&mut self, json: &str) -> bool {
        if self.accounts_json == json {
            return false;
        }
        self.accounts_json = json.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_people_value_json(&mut self, json: &str) -> bool {
        if self.people_value_json == json {
            return false;
        }
        self.people_value_json = json.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_people_word_json(&mut self, json: &str) -> bool {
        if self.people_word_json == json {
            return false;
        }
        self.people_word_json = json.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_people_problem_json(&mut self, json: &str) -> bool {
        if self.people_problem_json == json {
            return false;
        }
        self.people_problem_json = json.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_date_context_json(&mut self, json: &str) -> bool {
        if self.date_context_json == json {
            return false;
        }
        self.date_context_json = json.to_owned();
        self.refresh(true);
        true
    }

    pub fn set_labels_json(&mut self, json: &str) -> bool {
        let labels = serde_json::from_str::<Labels>(json).unwrap_or_default();
        if self.labels == labels {
            return false;
        }
        self.labels = labels;
        self.refresh(true);
        true
    }

    // Pure helpers exposed to QML.

    /// Quotes a search value that has whitespace or a quote.
    pub fn quoted(value: &str) -> String {
        if value.chars().any(|c| c.is_whitespace() || c == '"') {
            format!("\"{}\"", value.replace('"', ""))
        } else {
            value.to_owned()
        }
    }

    /// A label matches when it is empty or a word of it starts with `value`, without case.
    pub fn matches(label: &str, value: &str) -> bool {
        let lower = value.to_lowercase();
        if lower.is_empty() {
            return true;
        }
        let label = label.to_lowercase();
        label.starts_with(&lower) || label.split_whitespace().any(|word| word.starts_with(&lower))
    }

    /// `YYYY-MM-DD` with 2-digit month and day (month is 1-12).
    pub fn iso(year: i32, month: i32, day: i32) -> String {
        format!("{year:04}-{month:02}-{day:02}")
    }

    /// The values a key takes, as a JSON array; QML passes the people for this value and the
    /// localized date rows.
    pub fn options_for_json(
        &self,
        key: &str,
        value: &str,
        people_json: &str,
        date_context_json: &str,
    ) -> String {
        let folders = folders_from_accounts(&self.accounts_json);
        let options = self.options_for_with(key, value, people_json, date_context_json, &folders);
        serde_json::to_string(&options).unwrap_or_else(|_| "[]".into())
    }

    /// A committed clause in a chip or a pending filter's current value, whichever is open.
    pub fn typed_clause(&self) -> String {
        format!(
            "{}:{}",
            self.derived.value_key,
            Self::quoted(self.derived.value_text.trim())
        )
    }

    /// Merges names from the recent searches under `current_names_json` (current names win).
    pub fn initial_names_json(&self, current_names_json: &str) -> String {
        let mut names = BTreeMap::new();
        for r in recent_searches_from(&self.recent_json) {
            for (key, value) in r.names {
                names.insert(key, value);
            }
        }
        if let Ok(current) = serde_json::from_str::<BTreeMap<String, String>>(current_names_json) {
            for (key, value) in current {
                names.insert(key, value);
            }
        }
        serde_json::to_string(&names).unwrap_or_else(|_| "{}".into())
    }

    // Actions from QML.

    /// Puts `clause` in a chip and removes the range from the field.
    pub fn commit(
        &mut self,
        clause: &str,
        start: i32,
        end: i32,
        person_json: Option<&str>,
    ) -> Action {
        let name_update = person_json
            .and_then(parse_person_name)
            .map(|(name, email)| {
                let mut names = self.names.clone();
                names.insert(email.to_lowercase(), name);
                self.names = names.clone();
                names
            });
        let rest = collapse_whitespace(&format!(
            "{}{}",
            slice_units_to(&self.text, start),
            slice_units_from(&self.text, end)
        ));
        self.pending_key.clear();
        let new_text = if rest.is_empty() {
            String::new()
        } else {
            format!("{rest} ")
        };
        self.set_field_text(new_text);
        self.chips.push(clause.to_owned());
        self.dismissed = false;
        self.caret = utf16_len(&self.text) as i32;
        self.refresh(true);
        Action::Field {
            text: Some(self.text.clone()),
            cursor: Some(self.caret),
            chips: Some(self.chips.clone()),
            names: name_update,
        }
    }

    /// Picks a filter: clauses add a chip; a key without a clause waits for its value.
    pub fn pick_filter(&mut self, filter_json: &str, start: i32, end: i32) -> Action {
        let Ok(filter) = serde_json::from_str::<Value>(filter_json) else {
            return Action::None;
        };
        let clause = filter
            .get("clause")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !clause.is_empty() {
            return self.commit(clause, start, end, None);
        }
        let name = filter
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let rest = collapse_whitespace(&format!(
            "{}{}",
            slice_units_to(&self.text, start),
            slice_units_from(&self.text, end)
        ));
        let new_text = if rest.is_empty() {
            String::new()
        } else {
            format!("{rest} ")
        };
        self.set_field_text(new_text);
        self.pending_start = utf16_len(&self.text) as i32;
        self.pending_key = name;
        self.caret = utf16_len(&self.text) as i32;
        self.refresh(true);
        Action::Field {
            text: Some(self.text.clone()),
            cursor: Some(self.caret),
            chips: None,
            names: None,
        }
    }

    /// Picks an option: a date opens the picker; the rest commit their clause.
    pub fn pick_option(&mut self, option_json: &str) -> Action {
        let Ok(option) = serde_json::from_str::<Value>(option_json) else {
            return Action::None;
        };
        let mode = self.derived.mode.clone();
        let (start, end) = if mode == "problem" {
            (self.derived.problem_start, self.derived.problem_end)
        } else if !self.pending_key.is_empty() {
            (self.pending_start, utf16_len(&self.text) as i32)
        } else {
            (self.derived.word_start, self.derived.word_end)
        };
        if let Some(key) = option.get("pickDate").and_then(Value::as_str)
            && !key.is_empty()
        {
            return Action::Date {
                key: key.to_owned(),
                start,
                end,
            };
        }
        let clause = option
            .get("clause")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let person_json = if option
            .get("person")
            .is_some_and(|value| value.as_bool().unwrap_or(!value.is_null()))
        {
            Some(option_json)
        } else {
            None
        };
        self.commit(&clause, start, end, person_json)
    }

    /// Commits the typed value of the open key (QML checked it with `queryProblem`).
    pub fn commit_typed(&mut self) -> Action {
        let clause = self.typed_clause();
        if !self.pending_key.is_empty() {
            self.commit(
                &clause,
                self.pending_start,
                utf16_len(&self.text) as i32,
                None,
            )
        } else {
            let start = self.derived.word_start;
            let end = self.derived.word_end;
            self.commit(&clause, start, end, None)
        }
    }

    /// Uses a recent search as the whole query and moves it to the top.
    pub fn pick_recent(&mut self, index: i32) -> Action {
        if index < 0 {
            return Action::None;
        }
        let Some(entry) = self
            .derived
            .recent_searches
            .get(index as usize)
            .cloned()
        else {
            return Action::None;
        };
        let mut names = self.names.clone();
        for (key, value) in entry.names {
            names.insert(key, value);
        }
        self.names = names.clone();
        let old_chips = self.chips.clone();
        self.chips = entry.chips;
        if self.chips != old_chips {
            self.dismissed = false;
        }
        self.set_field_text(entry.text);
        self.caret = utf16_len(&self.text) as i32;
        self.save_internal();
        self.refresh(true);
        Action::Field {
            text: Some(self.text.clone()),
            cursor: Some(self.caret),
            chips: Some(self.chips.clone()),
            names: Some(names),
        }
    }

    /// Takes the current completion: a filter opens or commits; a person or folder commits.
    pub fn accept_completion(&mut self) -> Action {
        let completion = self.derived.completion.clone();
        if completion.is_null() {
            return Action::None;
        }
        let start = self.derived.word_start;
        let end = self.derived.word_end;
        if let Some(filter) = completion.get("filter").filter(|f| !f.is_null()) {
            let json = serde_json::to_string(filter).unwrap_or_default();
            return self.pick_filter(&json, start, end);
        }
        let Some(clause) = completion.get("clause").and_then(Value::as_str) else {
            return Action::None;
        };
        let clause = clause.to_owned();
        let person = completion
            .get("person")
            .filter(|p| !p.is_null())
            .map(|p| p.to_string());
        self.commit(&clause, start, end, person.as_deref())
    }

    /// Records the current query on top of the recent searches (up to 3).
    pub fn save(&mut self) -> bool {
        if self.save_internal() {
            self.refresh(true);
            true
        } else {
            false
        }
    }

    /// Handles a key the field does not use; returns whether it was consumed.
    pub fn handle_key(&mut self, key: Key, no_modifier: bool) -> KeyOutcome {
        let mode = self.derived.mode.clone();
        let enter = key == Key::Enter;
        if key == Key::Escape {
            if !mode.is_empty() {
                self.dismissed = true;
                self.refresh(true);
                return KeyOutcome::handled();
            }
            if !self.pending_key.is_empty() {
                self.pending_key.clear();
                self.refresh(true);
                return KeyOutcome::handled();
            }
            return KeyOutcome::ignored();
        }
        if mode == "options" || mode == "problem" {
            let count = self.derived.current_options.len() as i32;
            if key == Key::Down || key == Key::Up {
                if count > 0 {
                    let current = self.derived.current;
                    let delta = if key == Key::Down { 1 } else { count - 1 };
                    self.kb = (current + delta).rem_euclid(count);
                    self.refresh(true);
                }
                return KeyOutcome::handled();
            }
            if enter || (key == Key::Tab && no_modifier) {
                if count > 0 {
                    let index = self.derived.current;
                    if index >= 0 && (index as usize) < self.derived.current_options.len() {
                        let option = self.derived.current_options[index as usize]
                            .to_string();
                        let action = self.pick_option(&option);
                        return KeyOutcome::action(action);
                    }
                }
                if mode == "options" && !self.derived.value_text.trim().is_empty() {
                    return KeyOutcome {
                        handled: false,
                        action: None,
                        need_typed: Some(TypedNeed {
                            enter,
                            tab: key == Key::Tab,
                        }),
                    };
                }
                if enter {
                    self.committed = true;
                    self.refresh(true);
                }
                return KeyOutcome {
                    handled: key == Key::Tab,
                    action: None,
                    need_typed: None,
                };
            }
            return KeyOutcome::ignored();
        }
        if mode == "filters" {
            let filters = self.derived.shown_filters.len() as i32;
            let recent = self.derived.recent_shown_rows.len() as i32;
            if key == Key::Down {
                if self.kb < 0 {
                    self.kb = 0;
                } else if self.kb < filters && recent > 0 {
                    self.kb = filters;
                } else if self.kb >= filters && self.kb < filters + recent - 1 {
                    self.kb += 1;
                }
                self.refresh(true);
                return KeyOutcome::handled();
            }
            if key == Key::Up && self.kb >= 0 {
                self.kb = if self.kb > filters {
                    self.kb - 1
                } else if self.kb == filters {
                    0
                } else {
                    -1
                };
                self.refresh(true);
                return KeyOutcome::handled();
            }
            if self.kb >= 0
                && self.kb < filters
                && (key == Key::Left || key == Key::Right)
            {
                let delta = if key == Key::Right { 1 } else { -1 };
                self.kb = (self.kb + delta).clamp(0, filters - 1);
                self.refresh(true);
                return KeyOutcome::handled();
            }
            if enter && self.kb >= 0 {
                if self.kb < filters {
                    let filter = self.derived.shown_filters[self.kb as usize].clone();
                    let json = serde_json::to_string(&filter).unwrap_or_default();
                    let action = self.pick_filter(&json, self.derived.word_start, self.derived.word_end);
                    return KeyOutcome::action(action);
                }
                let action = self.pick_recent(self.kb - filters);
                return KeyOutcome::action(action);
            }
        }
        if enter {
            self.committed = true;
            self.refresh(true);
        }
        KeyOutcome::ignored()
    }

    fn set_field_text(&mut self, new_text: String) {
        if self.text == new_text {
            return;
        }
        self.text = new_text;
        self.dismissed = false;
        self.committed = false;
    }

    fn save_internal(&mut self) -> bool {
        let chips = self.chips.clone();
        let typed = self.text.trim().to_owned();
        if chips.is_empty() && typed.is_empty() {
            return false;
        }
        let mut names = BTreeMap::new();
        for chip in &chips {
            if let Some(email) = person_chip_value(chip)
                && let Some(name) = self.names.get(&email.to_lowercase())
            {
                names.insert(email.to_lowercase(), name.clone());
            }
        }
        let entry = RecentEntry {
            chips: chips.clone(),
            text: typed.clone(),
            names,
        };
        let mut list = vec![entry];
        for old in recent_searches_from(&self.recent_json) {
            if !(old.chips == chips && old.text == typed) {
                list.push(old);
            }
        }
        list.truncate(3);
        let Ok(json) = serde_json::to_string(&list) else {
            return false;
        };
        if self.recent_json == json {
            return false;
        }
        self.recent_json = json;
        true
    }

    fn refresh(&mut self, transitions: bool) {
        let prev_mode = self.derived.mode.clone();
        let prev_value_text = self.derived.value_text.clone();

        let filter_list = filter_list(&self.labels);
        let shown_filters: Vec<Filter> = filter_list
            .iter()
            .filter(|filter| {
                !self.chips.iter().any(|chip| match &filter.clause {
                    Some(clause) => chip == clause,
                    None => chip.starts_with(&format!("{}:", filter.name)),
                })
            })
            .cloned()
            .collect();

        let word = word_before(&slice_units_to(&self.text, self.caret));
        let word_len = utf16_len(&word) as i32;
        let word_start = self.caret - word_len;
        let tail = slice_units_from(&self.text, self.caret);
        let word_end = self.caret
            + utf16_len(tail.chars().take_while(|c| !c.is_whitespace()).collect::<String>().as_str())
                as i32;
        let typed_key = parse_typed_key(&word);

        let value_key = if !self.pending_key.is_empty() {
            self.pending_key.clone()
        } else {
            typed_key
                .as_ref()
                .map(|typed| typed.key.clone())
                .unwrap_or_default()
        };
        let value_text = if !self.pending_key.is_empty() {
            slice_units_from(&self.text, self.pending_start)
                .trim()
                .to_owned()
        } else {
            typed_key
                .as_ref()
                .map(|typed| typed.value.clone())
                .unwrap_or_default()
        };
        let folders = folders_from_accounts(&self.accounts_json);
        let value_options = if value_key.is_empty() {
            Vec::new()
        } else {
            self.options_for_with(
                &value_key,
                &value_text,
                &self.people_value_json,
                &self.date_context_json,
                &folders,
            )
        };

        let query_error = if self.searching {
            self.thread_query_error.clone()
        } else {
            String::new()
        };
        let problem_token = problem_token(&query_error);
        let problem_start = if problem_token.is_empty() {
            -1
        } else if let Some(byte) = self.text.find(&problem_token) {
            utf16_len(&self.text[..byte]) as i32
        } else {
            -1
        };
        let problem_end = if problem_start >= 0 {
            problem_start + utf16_len(&problem_token) as i32
        } else {
            -1
        };
        let problem_key = problem_key(&problem_token);
        let problem_shown = !query_error.is_empty()
            && (self.committed
                || self
                    .text
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace));
        let problem_options = if problem_key.is_empty() {
            Vec::new()
        } else {
            self.options_for_with(
                &problem_key,
                "",
                &self.people_problem_json,
                &self.date_context_json,
                &folders,
            )
        };

        let mode = if !self.focused || self.dismissed || self.date_open {
            ""
        } else if problem_shown
            && (word.is_empty() || (self.caret >= problem_start && self.caret <= problem_end))
        {
            "problem"
        } else if !value_key.is_empty() {
            "options"
        } else if word.is_empty() {
            "filters"
        } else {
            ""
        }
        .to_owned();
        let current_options = if mode == "problem" {
            problem_options.clone()
        } else {
            value_options.clone()
        };

        let query_empty = self.text.trim().is_empty() && self.chips.is_empty();
        let recent_searches = recent_searches_from(&self.recent_json);
        let recent_shown_rows: Vec<Value> = if mode == "filters" && query_empty {
            recent_searches
                .iter()
                .map(|entry| json!({ "chips": entry.chips, "text": entry.text }))
                .collect()
        } else {
            Vec::new()
        };

        let completion = if self.focused
            && mode.is_empty()
            && self.pending_key.is_empty()
            && utf16_len(&word) >= 2
            && !word.contains(':')
            && self.caret == utf16_len(&self.text) as i32
        {
            completion(
                &word,
                &filter_list,
                &folders,
                &self.people_word_json,
                &self.labels,
            )
        } else {
            Value::Null
        };

        let mut next = Derived {
            filter_list,
            shown_filters,
            word,
            word_start,
            word_end,
            typed_key,
            value_key,
            value_text,
            value_options,
            query_error,
            problem_token,
            problem_start,
            problem_end,
            problem_key,
            problem_shown,
            problem_options,
            mode,
            current_options,
            query_empty,
            recent_searches,
            recent_shown_rows,
            folders,
            completion,
            current: -1,
            teach: [String::new(), String::new()],
        };

        if transitions {
            if next.mode != prev_mode {
                self.kb = if next.mode == "filters" { -1 } else { 0 };
            }
            if next.value_text != prev_value_text && next.mode == "options" {
                self.kb = 0;
            }
        }
        next.current = if next.mode == "filters" {
            self.kb
        } else {
            self.kb.min(next.current_options.len() as i32 - 1)
        };
        next.teach = teach(&next, self.teach_index, &self.labels);

        self.derived = next;
        self.state_json = self.derived_json();
    }

    fn options_for_with(
        &self,
        key: &str,
        value: &str,
        people_json: &str,
        date_context_json: &str,
        folders: &[Value],
    ) -> Vec<Value> {
        if key == "from" || key == "to" {
            let people = serde_json::from_str::<Vec<Value>>(people_json).unwrap_or_default();
            return people
                .iter()
                .map(|p| {
                    let email = person_str(p, "email");
                    json!({
                        "label": person_str(p, "label"),
                        "hint": person_str(p, "hint"),
                        "person": true,
                        "clause": format!("{key}:{email}"),
                        "name": person_str(p, "name"),
                        "email": email,
                    })
                })
                .collect();
        }
        if key == "in" {
            let roles = [
                ("inbox", &self.labels.role_inbox, "inbox"),
                ("sent", &self.labels.role_sent, "send"),
                ("drafts", &self.labels.role_drafts, "file"),
                ("archive", &self.labels.role_archive, "archive"),
                ("starred", &self.labels.role_starred, "star"),
                ("spam", &self.labels.role_spam, "spam"),
                ("trash", &self.labels.role_trash, "trash"),
            ];
            let mut out: Vec<Value> = roles
                .iter()
                .map(|(name, label, icon)| {
                    json!({ "label": label, "icon": icon, "clause": format!("in:{name}") })
                })
                .collect();
            out.extend(folders.iter().cloned());
            return out
                .into_iter()
                .filter(|option| {
                    Self::matches(option.get("label").and_then(Value::as_str).unwrap_or(""), value)
                })
                .take(5)
                .collect();
        }
        if key == "after" || key == "before" {
            let context =
                serde_json::from_str::<DateContext>(date_context_json).unwrap_or_default();
            let rows = if key == "after" {
                &context.after
            } else {
                &context.before
            };
            let mut out: Vec<Value> = rows
                .iter()
                .map(|row| {
                    json!({
                        "label": row.label,
                        "hint": row.hint,
                        "icon": "clock",
                        "clause": format!("{key}:{}", row.iso),
                    })
                })
                .filter(|option| {
                    Self::matches(option.get("label").and_then(Value::as_str).unwrap_or(""), value)
                })
                .collect();
            if value.is_empty() {
                out.push(json!({
                    "label": self.labels.pick_date,
                    "icon": "calendar",
                    "pickDate": key,
                }));
            }
            return out;
        }
        if key == "is" {
            let rows = [
                ("unread", &self.labels.is_unread, "mail"),
                ("starred", &self.labels.is_starred, "star"),
                ("automated", &self.labels.is_automated, "sparkle"),
            ];
            return rows
                .iter()
                .map(|(name, label, icon)| {
                    json!({
                        "label": label,
                        "icon": icon,
                        "clause": format!("is:{name}"),
                    })
                })
                .filter(|option| {
                    let label = option.get("label").and_then(Value::as_str).unwrap_or("");
                    let clause = option.get("clause").and_then(Value::as_str).unwrap_or("");
                    Self::matches(label, value)
                        || clause.starts_with(&format!("is:{value}"))
                })
                .collect();
        }
        if key == "has" {
            return vec![json!({
                "label": self.labels.has_attachment,
                "icon": "paperclip",
                "clause": "has:attachment",
            })];
        }
        Vec::new()
    }

    fn derived_json(&self) -> String {
        let derived = &self.derived;
        let typed_key = match &derived.typed_key {
            Some(typed) => json!([derived.word, typed.key, typed.value]),
            None => Value::Null,
        };
        let value = json!({
            "filterList": derived.filter_list,
            "shownFilters": derived.shown_filters,
            "word": derived.word,
            "wordStart": derived.word_start,
            "wordEnd": derived.word_end,
            "typedKey": typed_key,
            "valueKey": derived.value_key,
            "valueText": derived.value_text,
            "valueOptions": derived.value_options,
            "queryError": derived.query_error,
            "problemToken": derived.problem_token,
            "problemStart": derived.problem_start,
            "problemEnd": derived.problem_end,
            "problemKey": derived.problem_key,
            "problemShown": derived.problem_shown,
            "problemOptions": derived.problem_options,
            "mode": derived.mode,
            "currentOptions": derived.current_options,
            "current": derived.current,
            "queryEmpty": derived.query_empty,
            "recentSearches": derived.recent_searches,
            "recentShownRows": derived.recent_shown_rows,
            "folders": derived.folders,
            "completion": derived.completion,
        });
        serde_json::to_string(&value).unwrap_or_else(|_| "{}".into())
    }
}

fn filter_list(labels: &Labels) -> Vec<Filter> {
    let entry = |name: &str, label: &str, icon: &str, syntax: Option<&str>, clause: Option<&str>| {
        Filter {
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            syntax: syntax.map(str::to_owned),
            clause: clause.map(str::to_owned),
        }
    };
    vec![
        entry("from", &labels.from_label, "people", Some("from:name"), None),
        entry("to", &labels.to_label, "send", Some("to:name"), None),
        entry(
            "subject",
            &labels.subject_label,
            "type",
            Some("subject:word"),
            None,
        ),
        entry("in", &labels.in_label, "folder", Some("in:inbox"), None),
        entry("unread", &labels.unread_label, "mail", None, Some("is:unread")),
        entry(
            "starred",
            &labels.starred_label,
            "star",
            None,
            Some("is:starred"),
        ),
        entry(
            "attachment",
            &labels.attachment_label,
            "paperclip",
            None,
            Some("has:attachment"),
        ),
        entry(
            "after",
            &labels.after_label,
            "calendar",
            Some("after:2026-01-31"),
            None,
        ),
        entry(
            "automated",
            &labels.automated_label,
            "sparkle",
            None,
            Some("is:automated"),
        ),
    ]
}

fn completion(
    word: &str,
    filters: &[Filter],
    folders: &[Value],
    people_json: &str,
    labels: &Labels,
) -> Value {
    let word_len = utf16_len(word);
    let lower = word.to_lowercase();
    if let Some(filter) = filters.iter().find(|filter| {
        let label = filter.label.to_lowercase();
        label.starts_with(&lower) && utf16_len(&filter.label) > word_len
    }) {
        return json!({
            "rest": slice_units_from(&filter.label, word_len as i32),
            "hint": labels.hint_filter,
            "filter": filter,
        });
    }
    let people = serde_json::from_str::<Vec<Value>>(people_json).unwrap_or_default();
    if let Some(person) = people.iter().find(|person| {
        let name = person_str(person, "name").to_lowercase();
        let email = person_str(person, "email").to_lowercase();
        name.starts_with(&lower) || email.starts_with(&lower)
    }) {
        let name = person_str(person, "name");
        let email = person_str(person, "email");
        let shown = if name.to_lowercase().starts_with(&lower) {
            name
        } else {
            email
        };
        return json!({
            "rest": slice_units_from(shown, word_len as i32),
            "hint": labels.hint_from,
            "clause": format!("from:{email}"),
            "person": person,
        });
    }
    if let Some(folder) = folders.iter().find(|folder| {
        person_str(folder, "label")
            .to_lowercase()
            .starts_with(&lower)
    }) {
        return json!({
            "rest": slice_units_from(person_str(folder, "label"), word_len as i32),
            "hint": labels.hint_folder,
            "clause": person_str(folder, "clause"),
        });
    }
    Value::Null
}

fn teach(derived: &Derived, teach_index: i32, labels: &Labels) -> [String; 2] {
    if derived.mode == "filters" {
        let at = teach_index;
        let filters = derived.shown_filters.len() as i32;
        if at >= filters && at - filters < derived.recent_searches.len() as i32 {
            let entry = &derived.recent_searches[(at - filters) as usize];
            let mut words = entry.chips.clone();
            if !entry.text.is_empty() {
                words.push(entry.text.clone());
            }
            return [labels.teach_same_as.clone(), words.join(" ")];
        }
        return match derived.shown_filters.get(at.max(0) as usize) {
            Some(filter) => [
                labels.teach_type_it.clone(),
                filter
                    .clause
                    .clone()
                    .or_else(|| filter.syntax.clone())
                    .unwrap_or_default(),
            ],
            None => [String::new(), String::new()],
        };
    }
    let option = if derived.current >= 0 {
        derived.current_options.get(derived.current as usize)
    } else {
        None
    };
    if let Some(clause) = option.and_then(|option| option.get("clause")).and_then(Value::as_str) {
        let lead = if derived.mode == "problem" {
            &labels.teach_becomes
        } else {
            &labels.teach_same_as
        };
        return [lead.clone(), clause.to_owned()];
    }
    if derived.mode == "options" {
        if !derived.value_text.is_empty() && option.is_none() {
            return [
                labels.teach_becomes.clone(),
                format!(
                    "{}:{}",
                    derived.value_key,
                    Assistant::quoted(&derived.value_text)
                ),
            ];
        }
        return [
            labels.teach_type_it.clone(),
            match derived
                .filter_list
                .iter()
                .find(|filter| filter.name == derived.value_key)
            {
                Some(filter) => filter
                    .clause
                    .clone()
                    .or_else(|| filter.syntax.clone())
                    .unwrap_or_default(),
                None => format!(
                    "{}:{}",
                    derived.value_key,
                    if derived.value_key == "before" {
                        "2026-01-31"
                    } else {
                        ""
                    }
                ),
            },
        ];
    }
    [String::new(), String::new()]
}

fn parse_person_name(json: &str) -> Option<(String, String)> {
    let value: Value = serde_json::from_str(json).ok()?;
    let name = value.get("name")?.as_str()?;
    if name.is_empty() {
        return None;
    }
    let email = value.get("email")?.as_str()?;
    Some((name.to_owned(), email.to_owned()))
}

fn person_str<'a>(person: &'a Value, key: &str) -> &'a str {
    person.get(key).and_then(Value::as_str).unwrap_or("")
}

fn folders_from_accounts(accounts_json: &str) -> Vec<Value> {
    let Ok(Value::Array(accounts)) = serde_json::from_str::<Value>(accounts_json) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for account in accounts {
        let tone = account.get("tone").cloned().unwrap_or_else(|| json!(0));
        let Some(rows) = account.get("rows").and_then(Value::as_array) else {
            continue;
        };
        for row in rows {
            let Some(folder) = row.get("folder").and_then(Value::as_str) else {
                continue;
            };
            if folder.is_empty() || !seen.insert(folder.to_owned()) {
                continue;
            }
            let label = row.get("label").and_then(Value::as_str).unwrap_or(folder);
            let hint = if folder != label { folder } else { "" };
            out.push(json!({
                "label": label,
                "hint": hint,
                "icon": "folder",
                "account": tone,
                "clause": format!("in:\"{}\"", folder.replace('"', "")),
            }));
        }
    }
    out
}

fn recent_searches_from(json: &str) -> Vec<RecentEntry> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    items
        .iter()
        .take(3)
        .filter_map(|item| {
            let object = item.as_object()?;
            let chips = object
                .get("chips")
                .and_then(Value::as_array)
                .map(|chips| {
                    chips
                        .iter()
                        .filter_map(|chip| chip.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let text = object
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let names = object
                .get("names")
                .and_then(Value::as_object)
                .map(|names| {
                    names
                        .iter()
                        .filter_map(|(key, value)| {
                            value.as_str().map(|value| (key.clone(), value.to_owned()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(RecentEntry { chips, text, names })
        })
        .collect()
}

fn person_chip_value(chip: &str) -> Option<String> {
    let rest = chip.strip_prefix('-').unwrap_or(chip);
    let rest = rest
        .strip_prefix("from:")
        .or_else(|| rest.strip_prefix("to:"))?;
    let value = rest.strip_prefix('"').unwrap_or(rest);
    let value = if let Some(stripped) = value.strip_suffix('"') {
        if stripped.contains('"') {
            return None;
        }
        stripped
    } else {
        if value.contains('"') {
            return None;
        }
        value
    };
    Some(value.to_owned())
}

fn parse_typed_key(word: &str) -> Option<TypedKey> {
    let rest = word.strip_prefix('-').unwrap_or(word);
    let (key, value_part) = rest.split_once(':')?;
    if !matches!(
        key,
        "from" | "to" | "subject" | "in" | "after" | "before" | "is" | "has"
    ) {
        return None;
    }
    let value_part = value_part.strip_prefix('"').unwrap_or(value_part);
    let value = if let Some(stripped) = value_part.strip_suffix('"') {
        if stripped.contains('"') {
            return None;
        }
        stripped
    } else {
        if value_part.contains('"') {
            return None;
        }
        value_part
    };
    Some(TypedKey {
        key: key.to_owned(),
        value: value.to_owned(),
    })
}

fn word_before(prefix: &str) -> String {
    let chars: Vec<char> = prefix.chars().collect();
    for start in 0..=chars.len() {
        let candidate: String = chars[start..].iter().collect();
        if is_key_word(&candidate) || is_plain_word(&candidate) {
            return candidate;
        }
    }
    String::new()
}

fn is_key_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    let mut idx = 0;
    if bytes.first() == Some(&b'-') {
        idx = 1;
    }
    let key_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_lowercase() {
        idx += 1;
    }
    if idx == key_start || bytes.get(idx) != Some(&b':') {
        return false;
    }
    idx += 1;
    let rest = &word[idx..];
    if let Some(after_quote) = rest.strip_prefix('"') {
        match after_quote.find('"') {
            Some(pos) => pos + 1 == after_quote.len(),
            None => true,
        }
    } else {
        !rest.chars().any(char::is_whitespace)
    }
}

fn is_plain_word(word: &str) -> bool {
    !word
        .chars()
        .any(|c| c.is_whitespace() || c == '"')
}

fn problem_token(query_error: &str) -> String {
    let quotes: Vec<usize> = query_error.match_indices('"').map(|(idx, _)| idx).collect();
    for pair in quotes.windows(2) {
        if pair[1] > pair[0] + 1 {
            return query_error[pair[0] + 1..pair[1]].to_owned();
        }
    }
    String::new()
}

fn problem_key(token: &str) -> String {
    let rest = token.strip_prefix('-').unwrap_or(token);
    let bytes = rest.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_lowercase() {
        idx += 1;
    }
    if idx > 0 && bytes.get(idx) == Some(&b':') {
        rest[..idx].to_owned()
    } else {
        String::new()
    }
}

fn collapse_whitespace(text: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte_at_utf16(text: &str, units: usize) -> usize {
    let mut count = 0;
    for (idx, ch) in text.char_indices() {
        if count >= units {
            return idx;
        }
        count += ch.len_utf16();
    }
    text.len()
}

fn normalize_slice(index: i32, len: usize) -> usize {
    if index < 0 {
        (len as i32 + index).max(0) as usize
    } else {
        (index as usize).min(len)
    }
}

fn slice_units_to(text: &str, end: i32) -> String {
    let len = utf16_len(text);
    let end = normalize_slice(end, len);
    text[..byte_at_utf16(text, end)].to_owned()
}

fn slice_units_from(text: &str, start: i32) -> String {
    let len = utf16_len(text);
    let start = normalize_slice(start, len);
    text[byte_at_utf16(text, start)..].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state(assistant: &Assistant) -> Value {
        serde_json::from_str(assistant.state_json()).expect("state JSON")
    }

    fn teach_value(assistant: &Assistant) -> Value {
        serde_json::from_str(&assistant.teach_json()).expect("teach JSON")
    }

    fn focused_assistant(text: &str, caret: i32) -> Assistant {
        let mut assistant = Assistant::new();
        assistant.set_focused(true);
        assistant.set_text(text);
        assistant.set_caret(caret);
        assistant
    }

    #[test]
    fn filter_metadata_and_shown_filters() {
        let mut assistant = Assistant::new();
        let value = state(&assistant);
        assert_eq!(value["filterList"].as_array().unwrap().len(), 9);
        assert_eq!(value["filterList"][0]["name"], "from");
        assert_eq!(value["filterList"][0]["label"], "From");
        assert_eq!(value["filterList"][0]["syntax"], "from:name");
        assert_eq!(value["filterList"][4]["clause"], "is:unread");

        assistant.set_chips_json(r#"["is:unread","from:lina@example.com","-is:starred","in:\"Travel\""]"#);
        let value = state(&assistant);
        let shown = value["shownFilters"].as_array().unwrap();
        let names: Vec<&str> = shown
            .iter()
            .map(|filter| filter["name"].as_str().unwrap())
            .collect();
        assert!(!names.contains(&"unread"));
        assert!(!names.contains(&"from"));
        assert!(!names.contains(&"in"));
        assert!(names.contains(&"starred"));
        assert!(names.contains(&"automated"));
    }

    #[test]
    fn word_caret_and_typed_key_parsing() {
        let mut assistant = Assistant::new();
        assistant.set_text("from:\"Lina Haddad\" is:unread");
        assistant.set_caret(18);
        let value = state(&assistant);
        assert_eq!(value["word"], "from:\"Lina Haddad\"");
        assert_eq!(value["wordStart"], 0);
        assert_eq!(value["wordEnd"], 18);
        assert_eq!(value["typedKey"][1], "from");
        assert_eq!(value["typedKey"][2], "Lina Haddad");

        assistant.set_text("hi lin there");
        assistant.set_caret(6);
        let value = state(&assistant);
        assert_eq!(value["word"], "lin");
        assert_eq!(value["wordStart"], 3);
        assert_eq!(value["wordEnd"], 6);

        assistant.set_text("after:soon");
        assistant.set_caret(10);
        let value = state(&assistant);
        assert_eq!(value["typedKey"][1], "after");
        assert_eq!(value["typedKey"][2], "soon");

        assistant.set_text("-in:\"Tra");
        assistant.set_caret(9);
        let value = state(&assistant);
        assert_eq!(value["word"], "-in:\"Tra");
        assert_eq!(value["typedKey"][1], "in");
        assert_eq!(value["typedKey"][2], "Tra");

        assistant.set_text("foo\"bar");
        assistant.set_caret(7);
        assert_eq!(state(&assistant)["word"], "bar");
    }

    #[test]
    fn pending_and_value_options() {
        let mut assistant = focused_assistant("from:li", 7);
        let value = state(&assistant);
        assert_eq!(value["valueKey"], "from");
        assert_eq!(value["valueText"], "li");
        assert_eq!(value["mode"], "options");
        assert_eq!(value["valueOptions"], json!([]));

        let people = r#"[{"label":"Lina Haddad","hint":"lina@example.com","name":"Lina Haddad","email":"lina@example.com"}]"#;
        assistant.set_people_value_json(people);
        let value = state(&assistant);
        assert_eq!(value["valueOptions"][0]["label"], "Lina Haddad");
        assert_eq!(value["valueOptions"][0]["person"], true);
        assert_eq!(value["valueOptions"][0]["clause"], "from:lina@example.com");

        assistant.set_text("sub ");
        assistant.set_caret(4);
        assistant.set_pending_start(4);
        assistant.set_pending_key("subject");
        let value = state(&assistant);
        assert_eq!(value["mode"], "options");
        assert_eq!(value["valueKey"], "subject");
        assert_eq!(value["valueText"], "");
    }

    #[test]
    fn query_error_problem_token_range_and_mode() {
        let mut assistant = focused_assistant("after:soon ", 11);
        assistant.set_date_context_json(r#"{"after":[{"label":"Today","hint":"Dec 28","iso":"2026-12-28"},{"label":"Last 7 days","hint":"since Dec 21","iso":"2026-12-21"}],"before":[]}"#);
        assistant.set_searching(true);
        assistant.set_thread_query_error(
            "\"after:soon\" is not a date. Use a date like after:2026-01-31.",
        );
        let value = state(&assistant);
        assert_eq!(value["queryError"], "\"after:soon\" is not a date. Use a date like after:2026-01-31.");
        assert_eq!(value["problemToken"], "after:soon");
        assert_eq!(value["problemStart"], 0);
        assert_eq!(value["problemEnd"], 10);
        assert_eq!(value["problemKey"], "after");
        assert_eq!(value["problemShown"], true);
        assert_eq!(value["mode"], "problem");
        assert!(value["problemOptions"].as_array().unwrap().len() >= 2);

        assistant.set_text("after:soon");
        assistant.set_caret(10);
        assert_eq!(state(&assistant)["problemShown"], false);
        assert_eq!(state(&assistant)["mode"], "options");

        assistant.set_committed(true);
        assert_eq!(state(&assistant)["problemShown"], true);
        assert_eq!(state(&assistant)["mode"], "problem");

        assistant.set_searching(false);
        let value = state(&assistant);
        assert_eq!(value["queryError"], "");
        assert_eq!(value["problemShown"], false);
        assert_eq!(value["mode"], "options");
    }

    #[test]
    fn mode_kb_flow_and_current() {
        let mut assistant = Assistant::new();
        assistant.set_focused(true);
        let value = state(&assistant);
        assert_eq!(value["mode"], "filters");
        assert_eq!(assistant.kb(), -1);
        assert_eq!(value["current"], -1);

        let out = assistant.handle_key(Key::Down, true);
        assert!(out.handled);
        assert_eq!(assistant.kb(), 0);
        assert_eq!(state(&assistant)["current"], 0);

        let out = assistant.handle_key(Key::Right, true);
        assert!(out.handled);
        assert_eq!(assistant.kb(), 1);
        assert_eq!(state(&assistant)["current"], 1);

        let out = assistant.handle_key(Key::Escape, true);
        assert!(out.handled);
        let value = state(&assistant);
        assert_eq!(value["mode"], "");
        assert_eq!(assistant.kb(), 0);

        assistant.set_dismissed(false);
        assert_eq!(state(&assistant)["mode"], "filters");
        assert_eq!(assistant.kb(), -1);

        assistant.set_text("li");
        assistant.set_caret(2);
        assistant.set_people_word_json(
            r#"[{"label":"Lina Haddad","hint":"lina@example.com","name":"Lina Haddad","email":"lina@example.com"}]"#,
        );
        let value = state(&assistant);
        assert_eq!(value["mode"], "");
        assert_eq!(value["completion"]["rest"], "na Haddad");
        assert_eq!(value["completion"]["hint"], "From");
        assert_eq!(value["completion"]["clause"], "from:lina@example.com");

        let action = assistant.accept_completion();
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["kind"], "field");
        assert_eq!(json["chips"], json!(["from:lina@example.com"]));
        assert_eq!(json["text"], "");
        assert_eq!(json["names"]["lina@example.com"], "Lina Haddad");
    }

    #[test]
    fn recent_parse_save_dedupe_limit_and_pick() {
        let mut assistant = focused_assistant("hello", 5);
        assert_eq!(assistant.save(), true);
        let recent: Value = serde_json::from_str(assistant.recent_json()).unwrap();
        assert_eq!(recent.as_array().unwrap().len(), 1);
        assert_eq!(recent[0]["chips"], json!([]));
        assert_eq!(recent[0]["text"], "hello");
        assert_eq!(recent[0]["names"], json!({}));

        let value = state(&assistant);
        assert_eq!(value["recentSearches"][0]["text"], "hello");
        assert_eq!(value["recentShownRows"], json!([]));

        assistant.set_chips_json(r#"["from:lina@example.com"]"#);
        assistant.set_names_json(r#"{"lina@example.com":"Lina Haddad"}"#);
        assistant.set_text("x");
        assert!(assistant.save());
        let recent: Value = serde_json::from_str(assistant.recent_json()).unwrap();
        assert_eq!(recent.as_array().unwrap().len(), 2);
        assert_eq!(recent[0]["text"], "x");
        assert_eq!(recent[0]["names"]["lina@example.com"], "Lina Haddad");
        assert_eq!(recent[1]["text"], "hello");

        assistant.set_chips_json("[]");
        assistant.set_text("hello");
        assert!(assistant.save());
        let recent: Value = serde_json::from_str(assistant.recent_json()).unwrap();
        assert_eq!(recent.as_array().unwrap().len(), 2);
        assert_eq!(recent[0]["text"], "hello");
        assert_eq!(recent[1]["text"], "x");

        let merged: Value = serde_json::from_str(
            &assistant.initial_names_json(r#"{"lina@example.com":"Current"}"#),
        )
        .unwrap();
        assert_eq!(merged["lina@example.com"], "Current");
        let merged: Value =
            serde_json::from_str(&assistant.initial_names_json("{}")).unwrap();
        assert_eq!(merged["lina@example.com"], "Lina Haddad");

        for text in ["one", "two", "three"] {
            assistant.set_text(text);
            assert!(assistant.save());
        }
        let recent: Value = serde_json::from_str(assistant.recent_json()).unwrap();
        let texts: Vec<&str> = recent
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["text"].as_str().unwrap())
            .collect();
        assert_eq!(texts, ["three", "two", "one"]);

        let action = assistant.pick_recent(2);
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["text"], "one");
        assert_eq!(state(&assistant)["recentSearches"][0]["text"], "one");

        assistant.set_recent_json("not json");
        assert_eq!(state(&assistant)["recentSearches"], json!([]));
        assistant.set_recent_json(r#"[{"chips":[],"text":"a"},{"chips":[],"text":"b"},{"chips":[],"text":"c"},{"chips":[],"text":"d"}]"#);
        assert_eq!(state(&assistant)["recentSearches"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn folders_and_options_for_each_key() {
        let mut assistant = Assistant::new();
        assistant.set_accounts_json(
            r#"[{"tone":2,"rows":[{"folder":"INBOX","label":"Inbox"},{"folder":"Travel","label":"Travel Plans"},{"folder":"Travel","label":"Other"},{"folder":"Quote\"Room","label":"Quote\"Room"}]},{"tone":1,"rows":[{"folder":"INBOX","label":"Inbox"},{"folder":"Star","label":"Star"}]}]"#,
        );
        let value = state(&assistant);
        let folders = value["folders"].as_array().unwrap();
        assert_eq!(folders.len(), 4);
        assert_eq!(folders[0]["label"], "Inbox");
        assert_eq!(folders[0]["hint"], "INBOX");
        assert_eq!(folders[0]["account"], 2);
        assert_eq!(folders[1]["hint"], "Travel");
        assert_eq!(folders[1]["clause"], "in:\"Travel\"");
        assert_eq!(folders[2]["clause"], "in:\"QuoteRoom\"");

        let date_context = r#"{
            "after":[
                {"label":"Today","hint":"Dec 28","iso":"2026-12-28"},
                {"label":"Last 7 days","hint":"since Dec 21","iso":"2026-12-21"}
            ],
            "before":[
                {"label":"Today","hint":"before Dec 28","iso":"2026-12-28"}
            ]
        }"#;
        let people = r#"[{"label":"Lina Haddad","hint":"lina@example.com","name":"Lina Haddad","email":"lina@example.com"}]"#;

        let options: Value =
            serde_json::from_str(&assistant.options_for_json("from", "li", people, date_context)).unwrap();
        assert_eq!(options[0]["clause"], "from:lina@example.com");

        let options: Value = serde_json::from_str(
            &assistant.options_for_json("in", "tr", "", date_context),
        )
        .unwrap();
        assert_eq!(options.as_array().unwrap().len(), 2);
        assert_eq!(options[0]["clause"], "in:trash");
        assert_eq!(options[1]["clause"], "in:\"Travel\"");

        let options: Value = serde_json::from_str(
            &assistant.options_for_json("in", "", "", date_context),
        )
        .unwrap();
        assert_eq!(options.as_array().unwrap().len(), 5);
        assert_eq!(options[0]["label"], "Inbox");
        assert_eq!(options[4]["label"], "Starred");
        assert_eq!(options[4]["clause"], "in:starred");

        let options: Value = serde_json::from_str(
            &assistant.options_for_json("after", "", "", date_context),
        )
        .unwrap();
        assert_eq!(options.as_array().unwrap().len(), 3);
        assert_eq!(options[0]["clause"], "after:2026-12-28");
        assert_eq!(options[2]["pickDate"], "after");
        assert_eq!(options[2]["label"], "Pick a date…");

        let options: Value = serde_json::from_str(
            &assistant.options_for_json("before", "today", "", date_context),
        )
        .unwrap();
        assert_eq!(options.as_array().unwrap().len(), 1);
        assert_eq!(options[0]["hint"], "before Dec 28");

        let options: Value = serde_json::from_str(
            &assistant.options_for_json("is", "st", "", date_context),
        )
        .unwrap();
        assert_eq!(options.as_array().unwrap().len(), 1);
        assert_eq!(options[0]["clause"], "is:starred");

        let options: Value = serde_json::from_str(
            &assistant.options_for_json("has", "zz", "", date_context),
        )
        .unwrap();
        assert_eq!(options[0]["clause"], "has:attachment");
        assert_eq!(options[0]["label"], "Attachment");
    }

    #[test]
    fn commit_pick_filter_pick_option_and_typed() {
        let mut assistant = focused_assistant("hello world", 5);
        let action = assistant.commit("from:lina@example.com", 0, 5, Some(r#"{"name":"Lina Haddad","email":"Lina@example.com"}"#));
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["text"], "world ");
        assert_eq!(json["cursor"], 6);
        assert_eq!(json["chips"], json!(["from:lina@example.com"]));
        assert_eq!(json["names"]["lina@example.com"], "Lina Haddad");
        assert_eq!(state(&assistant)["word"], "");

        assistant.set_text("xx keep");
        assistant.set_caret(2);
        let action = assistant.pick_filter(r#"{"name":"to","label":"To"}"#, 0, 2);
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["text"], "keep ");
        assert_eq!(json["cursor"], 5);
        assert_eq!(assistant.value_key(), "to");
        assert_eq!(state(&assistant)["mode"], "options");

        assistant.set_people_value_json(r#"[{"label":"Sam Lee","hint":"sam@example.com","name":"Sam Lee","email":"sam@example.com"}]"#);
        let option = state(&assistant)["valueOptions"][0].to_string();
        let action = assistant.pick_option(&option);
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["chips"].as_array().unwrap().len(), 2);
        assert_eq!(json["text"], "keep ");
        assert_eq!(json["names"]["sam@example.com"], "Sam Lee");

        let mut assistant = focused_assistant("after:soon", 10);
        assistant.set_date_context_json(r#"{"after":[{"label":"Today","hint":"Dec 28","iso":"2026-12-28"}],"before":[]}"#);
        assistant.set_searching(true);
        assistant.set_thread_query_error("\"after:soon\" is not a date. Use a date like after:2026-01-31.");
        assistant.set_committed(true);
        assistant.set_people_problem_json("[]");
        let option = state(&assistant)["problemOptions"][0].to_string();
        let action = assistant.pick_option(&option);
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["chips"], json!(["after:2026-12-28"]));
        assert_eq!(json["text"], "");

        let mut assistant = focused_assistant("subj hello", 10);
        assistant.set_pending_start(5);
        assistant.set_pending_key("subject");
        assert_eq!(assistant.typed_clause(), "subject:hello");
        assistant.set_text("subj hello world ");
        assert_eq!(assistant.typed_clause(), "subject:\"hello world\"");
        let action = assistant.pick_option(r#"{"pickDate":"after"}"#);
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["kind"], "date");
        assert_eq!(json["key"], "after");
    }

    #[test]
    fn pick_recent_restores_names_and_commits_typed_range() {
        let mut assistant = Assistant::new();
        assistant.set_recent_json(
            r#"[{"chips":["from:lina@example.com"],"text":"","names":{"lina@example.com":"Lina Haddad"}}]"#,
        );
        assistant.set_names_json(r#"{"other@example.com":"Other"}"#);
        let action = assistant.pick_recent(0);
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["chips"], json!(["from:lina@example.com"]));
        assert_eq!(json["text"], "");
        assert_eq!(json["names"]["other@example.com"], "Other");
        assert_eq!(json["names"]["lina@example.com"], "Lina Haddad");

        let mut assistant = focused_assistant("from:li", 7);
        assert_eq!(assistant.typed_clause(), "from:li");
        let action = assistant.commit_typed();
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["chips"], json!(["from:li"]));
        assert_eq!(json["text"], "");
    }

    #[test]
    fn teach_line_for_filters_recent_options_and_problem() {
        let mut assistant = Assistant::new();
        assistant.set_focused(true);
        assistant.set_teach_index(0);
        assert_eq!(teach_value(&assistant), json!(["Type it:", "from:name"]));

        assistant.set_recent_json(r#"[{"chips":["is:unread"],"text":"gate","names":{}}]"#);
        assistant.set_teach_index(9);
        assert_eq!(teach_value(&assistant), json!(["Same as", "is:unread gate"]));

        assistant.set_text("from:li");
        assistant.set_caret(7);
        assistant.set_people_value_json(r#"[{"label":"Lina Haddad","hint":"","name":"Lina Haddad","email":"lina@example.com"}]"#);
        assistant.set_teach_index(0);
        assert_eq!(teach_value(&assistant), json!(["Same as", "from:lina@example.com"]));

        let mut assistant = focused_assistant("after:soon", 10);
        assistant.set_searching(true);
        assistant.set_thread_query_error("\"after:soon\" is not a date. Use a date like after:2026-01-31.");
        assistant.set_committed(true);
        assistant.set_teach_index(-1);
        assistant.set_date_context_json(r#"{"after":[{"label":"Today","hint":"Dec 28","iso":"2026-12-28"}],"before":[]}"#);
        // The first option is current as soon as the problem picker opens.
        assert_eq!(teach_value(&assistant), json!(["Becomes", "after:2026-12-28"]));
    }

    #[test]
    fn keys_handle_options_problem_and_typed_need() {
        let mut assistant = focused_assistant("is:", 3);
        assistant.set_people_value_json("[]");
        let value = state(&assistant);
        assert_eq!(value["mode"], "options");
        assert_eq!(value["current"], 0);
        let out = assistant.handle_key(Key::Down, true);
        assert!(out.handled);
        assert_eq!(state(&assistant)["current"], 1);
        let out = assistant.handle_key(Key::Up, true);
        assert!(out.handled);
        assert_eq!(state(&assistant)["current"], 0);

        let mut assistant = focused_assistant("from:li", 7);
        let out = assistant.handle_key(Key::Enter, true);
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(json["handled"], false);
        assert_eq!(json["needTyped"]["enter"], true);
        assert_eq!(json["needTyped"]["tab"], false);

        let out = assistant.handle_key(Key::Tab, true);
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(json["handled"], false);
        assert_eq!(json["needTyped"]["enter"], false);
        assert_eq!(json["needTyped"]["tab"], true);

        let mut assistant = focused_assistant("hello", 5);
        assistant.set_committed(false);
        let out = assistant.handle_key(Key::Enter, true);
        assert!(!out.handled);
        // Enter outside a keys-handled mode does not commit; the field accepts it later.
        assert_eq!(state(&assistant)["mode"], "");
    }

    #[test]
    fn helpers_quoted_iso_matches() {
        assert_eq!(Assistant::quoted("plain"), "plain");
        assert_eq!(Assistant::quoted("two words"), "\"two words\"");
        assert_eq!(Assistant::quoted("a\"b"), "\"ab\"");
        assert_eq!(Assistant::iso(2026, 1, 31), "2026-01-31");
        assert_eq!(Assistant::iso(2026, 12, 5), "2026-12-05");
        assert!(Assistant::matches("Inbox", ""));
        assert!(Assistant::matches("Travel Plans", "pl"));
        assert!(Assistant::matches("Inbox", "IN"));
        assert!(!Assistant::matches("Inbox", "box"));
    }

    #[test]
    fn labels_json_and_date_options() {
        let mut assistant = Assistant::new();
        assistant.set_labels_json(r#"{"from":"De","roleInbox":"Posteingang","pickDate":"Datum wählen…"}"#);
        let value = state(&assistant);
        assert_eq!(value["filterList"][0]["label"], "De");
        assistant.set_date_context_json(r#"{"after":[{"label":"Heute","hint":"28. Dez.","iso":"2026-12-28"}],"before":[]}"#);
        let options: Value = serde_json::from_str(&assistant.options_for_json("after", "", "", &assistant.date_context_json)).unwrap();
        // options_for_json reads its own state labels; date context is the argument.
        assert_eq!(options[0]["label"], "Heute");
        let options: Value = serde_json::from_str(&assistant.options_for_json("in", "", "", "{}")).unwrap();
        assert_eq!(options[0]["label"], "Posteingang");
        let options: Value = serde_json::from_str(&assistant.options_for_json("after", "", "", "{}")).unwrap();
        assert_eq!(options[0]["label"], "Datum wählen…");
    }
}
