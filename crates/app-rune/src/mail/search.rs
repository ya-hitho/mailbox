//! Search assistant, operator chips, highlighting and the server-search hook.
//!
//! `Assistant` from `mailbox_app_core::search_assistant` owns the grammar, operator options,
//! completions, recent searches and completion keys. Rune keeps a [`SearchState`] beside its
//! query field and calls [`SearchState::sync_query`] on every edit. The thread list renders
//! [`chips_row`] under the search field and highlights [`match_spans`] in its rows. Server
//! search uses `ServiceAdapter`'s async request/poll pair; local FTS stays the fallback.

use rune::{row, text, El, Span};
use mailbox_ui_rune::{icons, metrics, typography, Palette};
use mailbox_app_core::search_assistant::{Action, Assistant, Key, Labels};

const OPERATORS: [&str; 12] = [
    "from", "to", "subject", "in", "is", "has", "after", "before", "label", "folder",
    "larger", "smaller",
];

/// The clause chips and free words of a query string.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryParts {
    pub chips: Vec<String>,
    pub text: String,
    /// The free words as a list, for highlighting and local filtering.
    pub words: Vec<String>,
}

/// Split a query into operator chips and free text. Handles quoted values after `key:` and
/// balanced double quotes; never panics on an unterminated quote.
pub fn split_query(query: &str) -> QueryParts {
    let mut chips = Vec::new();
    let mut free = Vec::new();
    let mut current = String::new();
    let mut quote = false;
    let mut tokens: Vec<String> = Vec::new();
    for ch in query.chars() {
        if ch == '"' {
            quote = !quote;
            current.push(ch);
        } else if ch.is_whitespace() && !quote {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    for token in tokens {
        let lower = token.to_ascii_lowercase();
        let is_clause = lower
            .split_once(':')
            .is_some_and(|(key, value)| !value.is_empty() && OPERATORS.contains(&key.trim()));
        if is_clause {
            chips.push(token);
        } else {
            free.push(token);
        }
    }
    let text = free.join(" ");
    let words = text
        .split(|c: char| c.is_whitespace() || c == '"')
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    QueryParts { chips, text, words }
}

/// Rune-side state beside the search text field.
#[derive(Clone, Debug)]
pub struct SearchState {
    assistant: Assistant,
    pub text: String,
    pub chips: Vec<String>,
    pub recent: Vec<String>,
    pub query_error: String,
    pub searching: bool,
}

impl Default for SearchState {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchState {
    pub fn new() -> Self {
        let mut assistant = Assistant::new();
        assistant.set_labels_json(&serde_json::to_string(&Labels::default()).unwrap_or_default());
        let mut state = Self {
            assistant,
            text: String::new(),
            chips: Vec::new(),
            recent: Vec::new(),
            query_error: String::new(),
            searching: false,
        };
        state.refresh();
        state
    }

    /// Feed the current query text. Returns true when the assistant state changed.
    pub fn sync_query(&mut self, query: &str) -> bool {
        let parts = split_query(query);
        let changed_text = self.assistant.set_text(&parts.text);
        let chips_json = serde_json::to_string(&parts.chips).unwrap_or_else(|_| "[]".into());
        let changed_chips = self.assistant.set_chips_json(&chips_json);
        self.text = parts.text;
        self.chips = parts.chips;
        self.query_error = self
            .state_value()
            .get("queryError")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        changed_text || changed_chips
    }

    /// Configure the folders shown for `in:`.
    pub fn set_folders(&mut self, folders: Vec<String>) {
        let rows: Vec<serde_json::Value> = folders
            .into_iter()
            .map(|folder| {
                serde_json::json!({
                    "folder": folder,
                    "label": folder.rsplit('/').next().unwrap_or(&folder),
                })
            })
            .collect();
        let json = serde_json::to_string(&serde_json::json!([{ "tone": 0, "rows": rows }]))
            .unwrap_or_else(|_| "[]".into());
        self.assistant.set_accounts_json(&json);
    }

    /// Configure the people shown for `from:` and `to:` (`(name, email)` pairs).
    pub fn set_people(&mut self, people: &[(String, String)]) {
        let items: Vec<serde_json::Value> = people
            .iter()
            .map(|(name, email)| {
                serde_json::json!({
                    "label": if name.is_empty() { email } else { name },
                    "name": name,
                    "email": email,
                    "hint": email,
                })
            })
            .collect();
        let json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
        self.assistant.set_people_value_json(&json);
    }

    pub fn set_focused(&mut self, focused: bool) -> bool {
        self.assistant.set_focused(focused)
    }

    pub fn set_searching(&mut self, searching: bool) -> bool {
        self.searching = searching;
        self.assistant.set_searching(searching)
    }

    pub fn refresh(&mut self) {
        let _ = self.assistant.set_searching(self.searching);
        self.query_error = self
            .state_value()
            .get("queryError")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
    }

    pub fn state_json(&self) -> &str {
        self.assistant.state_json()
    }

    pub fn state_value(&self) -> serde_json::Value {
        serde_json::from_str(self.assistant.state_json()).unwrap_or(serde_json::Value::Null)
    }

    pub fn mode(&self) -> &str {
        self.assistant.mode()
    }

    pub fn word(&self) -> &str {
        self.assistant.word()
    }

    pub fn current_options(&self) -> Vec<serde_json::Value> {
        self.state_value()
            .get("currentOptions")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
    }

    pub fn current_option(&self) -> Option<serde_json::Value> {
        let value = self.state_value();
        let current = value.get("current").and_then(|v| v.as_i64()).unwrap_or(-1);
        if current < 0 {
            return None;
        }
        value
            .get("currentOptions")
            .and_then(|v| v.as_array())
            .and_then(|options| options.get(current as usize))
            .cloned()
    }

    /// The active completion or teaching line, when one is shown.
    pub fn teach(&self) -> (String, String) {
        let value = self.state_value();
        let key = self.assistant.pending_key();
        let _ = key;
        let mode = self.assistant.mode();
        if let Some(completion) = value.get("completion").filter(|v| !v.is_null()) {
            let rest = completion
                .get("rest")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let hint = completion
                .get("hint")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !rest.is_empty() || !hint.is_empty() {
                return (hint.to_string(), rest.to_string());
            }
        }
        let teach = self.assistant.teach_json();
        let parts: Vec<String> = serde_json::from_str(&teach).unwrap_or_default();
        let lead = parts.first().cloned().unwrap_or_default();
        let rest = parts.get(1).cloned().unwrap_or_default();
        if mode == "filters" && !self.assistant.teach_json().is_empty() {
            (lead, rest)
        } else {
            (String::new(), String::new())
        }
    }

    pub fn handle_key(&mut self, key: Key, no_modifier: bool) -> Action {
        let outcome = self.assistant.handle_key(key, no_modifier);
        if let Some(Action::Field {
            text: Some(next), ..
        }) = &outcome.action
        {
            self.sync_query(next);
        }
        outcome.action.unwrap_or(Action::None)
    }

    /// The query with the chosen option committed.
    pub fn commit_option(&mut self, option_json: &str) -> String {
        let action = self.assistant.pick_option(option_json);
        if let Action::Field {
            text: Some(next), ..
        } = action
        {
            self.sync_query(&next);
            next
        } else {
            String::new()
        }
    }

    /// Pick one of the filter chips (`unread`, `starred`, ...) from the assistant's filter row.
    pub fn pick_filter(&mut self, name: &str) -> String {
        let value = self.state_value();
        let filters = value
            .get("filterList")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if let Some(filter) = filters
            .iter()
            .find(|f| f.get("name").and_then(|v| v.as_str()) == Some(name))
        {
            let clause = filter
                .get("clause")
                .or_else(|| filter.get("syntax"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !clause.is_empty() {
                if clause.ends_with(':') || clause.ends_with(":word") || clause.ends_with(":name") {
                    return format!("{}:", clause.split(':').next().unwrap_or(clause));
                }
                self.chips.push(clause.to_string());
                return clause.to_string();
            }
        }
        String::new()
    }

    pub fn save_recent(&mut self) {
        let _ = self.assistant.save();
    }

    pub fn recent_json(&self) -> &str {
        self.assistant.recent_json()
    }
}

fn quote_if_spaces(value: &str) -> String {
    if value.contains(char::is_whitespace) {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_owned()
    }
}

/// Spans that highlight every case-insensitive occurrence of `needle` in `text`.
pub fn match_spans(text: &str, needle: &str, color: rune::Color) -> Vec<Span> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    let hay: Vec<char> = lower.chars().collect();
    let needle_chars: Vec<char> = needle.chars().collect();
    if needle_chars.len() > hay.len() {
        return Vec::new();
    }
    // Map char boundaries in lower back to byte offsets in the original. For the common case
    // (no case-changing length differences) this is exact; otherwise fall back to one span over
    // the whole line.
    if lower.len() != text.len() {
        return vec![Span::new(0, text.len()).bg(color, 2.0)];
    }
    let mut spans = Vec::new();
    let mut i = 0;
    while i + needle_chars.len() <= hay.len() {
        if hay[i..i + needle_chars.len()] == needle_chars[..] {
            let start: usize = hay[..i].iter().map(|c| c.len_utf8()).sum();
            let end = start + text[start..].chars().take(needle_chars.len()).map(char::len_utf8).sum::<usize>();
            if end <= text.len() {
                spans.push(Span::new(start, end).bg(color, 2.0));
            }
            i += needle_chars.len();
        } else {
            i += 1;
        }
    }
    spans
}

/// Highlight all free words of a query in one line of mail text.
pub fn highlight_words(text: &str, query: &str, color: rune::Color) -> Vec<Span> {
    let parts = split_query(query);
    let mut spans: Vec<Span> = Vec::new();
    for word in &parts.words {
        let mut found = match_spans(text, word, color);
        spans.append(&mut found);
    }
    spans.sort_by_key(|s| (s.start, s.end));
    spans.dedup_by_key(|s| (s.start, s.end));
    spans
}

/// The chips row under the list search field. Empty when the query has no operator clauses.
pub fn chips_row(p: &Palette, query: &str, scale: f32) -> Option<El> {
    let parts = split_query(query);
    if parts.chips.is_empty() {
        return None;
    }
    let mut row_el = row()
        .key("search-chips")
        .w_full()
        .gap(metrics::space::S1);
    for chip in parts.chips {
        let is_error = chip
            .split_once(':')
            .is_some_and(|(key, value)| value.trim().is_empty() || !OPERATORS.contains(&key.to_ascii_lowercase().as_str()));
        row_el = row_el.child(
            row()
                .key(format!("search-chip-{chip}"))
                .h(22.0)
                .px(metrics::space::S2)
                .gap(2.0)
                .center_y()
                .radius(metrics::radius::FULL)
                .fill(if is_error {
                    p.surface_raised()
                } else {
                    p.accent_soft()
                })
                .border(1.0, if is_error { p.line_strong() } else { p.line() })
                .child(
                    text(chip)
                        .font(typography::style("text-label-sm", scale))
                        .color(if is_error {
                            p.fg_muted()
                        } else {
                            p.accent_on_soft()
                        }),
                ),
        );
    }
    Some(row_el)
}

/// The assistant line below the search field, when the assistant has a completion or hint.
pub fn suggestion_line(p: &Palette, state: &SearchState, scale: f32) -> Option<El> {
    let (lead, completion) = state.teach();
    if lead.is_empty() && completion.is_empty() {
        return None;
    }
    let mut row_el = row()
        .key("search-assistant")
        .w_full()
        .px(metrics::space::S2)
        .py(metrics::space::S1)
        .gap(metrics::space::S2)
        .center_y()
        .radius(metrics::radius::MD)
        .fill(p.surface_raised())
        .border(1.0, p.line())
        .child(icons::icon("sparkle", 13.0, p.fg_subtle()));
    if !lead.is_empty() {
        row_el = row_el.child(
            text(lead)
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    if !completion.is_empty() {
        row_el = row_el.child(
            text(completion)
                .font(typography::style("text-caption", scale))
                .color(p.accent_solid()),
        );
    }
    Some(row_el)
}

/// Build the assistant line for a query without keeping a persistent `SearchState`.
pub fn suggestion_line_for(p: &Palette, query: &str, scale: f32) -> Option<El> {
    if query.trim().is_empty() {
        return None;
    }
    let mut state = SearchState::new();
    state.set_focused(true);
    state.sync_query(query);
    suggestion_line(p, &state, scale)
}

/// A compact descriptor of a pending server search for the UI footer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerSearchStatus {
    pub query: String,
    pub running: bool,
    pub failed: bool,
    pub result_count: usize,
    pub more: bool,
    /// Accounts still waiting for a server answer.
    pub pending_accounts: usize,
}

impl ServerSearchStatus {
    pub fn label(&self) -> String {
        if self.query.trim().is_empty() {
            return String::new();
        }
        if self.running {
            return format!("Searching the server for {}", self.query.trim());
        }
        if self.failed && self.result_count == 0 {
            return "Mailbox searched this computer only.".to_string();
        }
        if self.result_count > 0 {
            return format!(
                "{} on the server{}",
                self.result_count,
                if self.more { ", more ready" } else { "" }
            );
        }
        String::new()
    }
}

/// Search terms after stripping operator clauses; used by the local fallback.
pub fn free_words(query: &str) -> Vec<String> {
    split_query(query).words
}

/// Whether a thread row matches all free words of `query`.
pub fn matches_query(haystack: &str, query: &str) -> bool {
    let haystack = haystack.to_lowercase();
    split_query(query)
        .words
        .iter()
        .all(|word| haystack.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_query_separates_known_operators_and_keeps_quotes() {
        let parts = split_query("from:alice@example.com \"in:Work Q4\" budget report");
        assert_eq!(parts.chips, vec!["from:alice@example.com"]);
        assert_eq!(parts.text, "\"in:Work Q4\" budget report");
        assert_eq!(parts.words, vec!["in:work", "q4", "budget", "report"]);
        let quoted = split_query("subject:\"quarterly review\" has:attachment");
        assert_eq!(quoted.chips, vec!["subject:\"quarterly review\"", "has:attachment"]);
        assert!(quoted.text.is_empty());
    }

    #[test]
    fn unknown_prefix_is_free_text() {
        let parts = split_query("http://example.com from:me");
        assert_eq!(parts.chips, vec!["from:me"]);
        assert_eq!(parts.text, "http://example.com");
    }

    #[test]
    fn highlighting_finds_all_words_case_insensitively() {
        let spans = highlight_words("Budget report for Budget", "budget", rune::Color::WHITE);
        assert_eq!(spans.len(), 2);
        assert_eq!((spans[0].start, spans[0].end), (0, 6));
        assert_eq!((spans[1].start, spans[1].end), (18, 24));
    }

    #[test]
    fn assistant_sync_exposes_filters_and_completion() {
        let mut state = SearchState::new();
        state.set_focused(true);
        state.sync_query("unr");
        let value = state.state_value();
        assert!(value.get("filterList").and_then(|v| v.as_array()).is_some());
        assert_eq!(state.mode(), "filters");
        state.sync_query("from:ali");
        assert!(!state.mode().is_empty());
    }

    #[test]
    fn free_word_match_requires_all_words() {
        assert!(matches_query("Quarterly Budget Report", "budget report"));
        assert!(!matches_query("Quarterly Budget Report", "budget invoice"));
    }
}
