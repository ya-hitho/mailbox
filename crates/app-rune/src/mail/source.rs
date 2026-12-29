//! Original source view for a message: the raw message, its parts, find and copy/save.
//!
//! The bridge owns only presentation state; raw bytes and the parsed `original_message::info`
//! document arrive from `ServiceAdapter::raw_source`. `SourceHost` is the small surface the
//! shell and `state.rs` implement once the overlay is wired into the shell.

use rune::{col, el, row, text, El, Span};
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, typography, Palette};

/// One decoded source snapshot for a message.
#[derive(Clone, Debug, Default)]
pub struct SourceDocument {
    pub message_id: String,
    pub head_json: serde_json::Value,
    pub info_json: serde_json::Value,
    pub source: String,
    pub lines: Vec<String>,
    pub parts: Vec<SourcePart>,
}

#[derive(Clone, Debug, Default)]
pub struct SourcePart {
    pub index: usize,
    pub depth: usize,
    pub mime: String,
    pub encoding: String,
    pub disposition: String,
    pub name: String,
    pub size: i64,
    pub text: String,
    pub at: i64,
}

impl SourceDocument {
    /// Parse the JSON returned by `original_message::info::source_view`.
    pub fn from_info(message_id: &str, info: serde_json::Value) -> Self {
        let source = info
            .get("source")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let lines = info
            .get("lineTexts")
            .and_then(|v| v.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_else(|| lines_of(&source));
        let parts = info
            .get("parts")
            .and_then(|v| v.as_array())
            .map(|rows| {
                rows.iter()
                    .enumerate()
                    .map(|(index, part)| SourcePart {
                        index,
                        depth: part.get("depth").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                        mime: part
                            .get("mime")
                            .or_else(|| part.get("contentType"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        encoding: part
                            .get("encoding")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        disposition: part
                            .get("disposition")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        name: part
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        size: part.get("size").and_then(|v| v.as_i64()).unwrap_or(0),
                        text: part
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        at: part.get("at").and_then(|v| v.as_i64()).unwrap_or(0),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            message_id: message_id.to_owned(),
            head_json: serde_json::Value::Null,
            info_json: info,
            source,
            lines,
            parts,
        }
    }

    /// The text shown for the chosen part: the whole source for `None`, a decoded part otherwise.
    pub fn part_text(&self, part: Option<usize>) -> Option<&str> {
        match part {
            None => Some(self.source.as_str()),
            Some(index) => self.parts.get(index).map(|p| p.text.as_str()),
        }
    }

    /// Parties shown in the list: named parts, depth ordered.
    pub fn part_label(part: &SourcePart) -> String {
        let mut label = if part.name.is_empty() {
            part.mime.clone()
        } else {
            format!("{} ({})", part.name, part.mime)
        };
        if part.encoding.is_empty() {
            label.push_str(&format!(" · {} B", part.size));
        } else {
            label.push_str(&format!(" · {} · {} B", part.encoding, part.size));
        }
        label
    }
}

fn lines_of(source: &str) -> Vec<String> {
    source.lines().map(str::to_owned).collect()
}

/// Find the zero-based line indexes that contain `needle`, case-insensitively.
pub fn find_lines(lines: &[String], needle: &str) -> Vec<usize> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.to_lowercase().contains(&needle))
        .map(|(index, _)| index)
        .collect()
}

/// The plain source for copying: LF line endings, no hidden control characters.
pub fn copy_text(document: &SourceDocument, part: Option<usize>) -> String {
    document
        .part_text(part)
        .unwrap_or("")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// State for one open source panel.
#[derive(Clone, Debug, Default)]
pub struct SourceState {
    pub open: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub message_id: Option<String>,
    pub document: Option<SourceDocument>,
    pub query: String,
    pub matches: Vec<usize>,
    pub current_match: usize,
    pub selected_part: Option<usize>,
    pub copied: bool,
    pub saved: Option<String>,
}

impl SourceState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_for(&mut self, message_id: &str) {
        self.open = true;
        self.loading = true;
        self.error = None;
        self.message_id = Some(message_id.to_owned());
        self.document = None;
        self.query.clear();
        self.matches.clear();
        self.current_match = 0;
        self.selected_part = None;
        self.copied = false;
        self.saved = None;
    }

    pub fn set_document(&mut self, document: SourceDocument) {
        self.loading = false;
        self.error = None;
        self.document = Some(document);
        self.refresh_matches();
    }

    pub fn fail(&mut self, reason: &str) {
        self.loading = false;
        self.error = Some(reason.to_owned());
    }

    pub fn close(&mut self) {
        self.open = false;
        self.loading = false;
        self.error = None;
        self.document = None;
        self.query.clear();
        self.matches.clear();
        self.selected_part = None;
    }

    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
        self.refresh_matches();
    }

    pub fn refresh_matches(&mut self) {
        self.matches = match &self.document {
            Some(document) => {
                let lines = document
                    .part_text(self.selected_part)
                    .map(|text| lines_of(text))
                    .unwrap_or_default();
                find_lines(&lines, &self.query)
            }
            None => Vec::new(),
        };
        self.current_match = 0;
    }

    pub fn select_part(&mut self, part: Option<usize>) {
        self.selected_part = part;
        self.refresh_matches();
    }

    pub fn next_match(&mut self, forward: bool) {
        if self.matches.is_empty() {
            return;
        }
        let len = self.matches.len() as isize;
        let next = self.current_match as isize + if forward { 1 } else { -1 };
        self.current_match = next.rem_euclid(len) as usize;
    }

    pub fn current_line(&self) -> Option<usize> {
        self.matches.get(self.current_match).copied()
    }

    pub fn visible_source(&self) -> (Vec<String>, Vec<usize>) {
        let Some(document) = &self.document else {
            return (Vec::new(), Vec::new());
        };
        let lines = document
            .part_text(self.selected_part)
            .map(|text| lines_of(text))
            .unwrap_or_default();
        (lines, self.matches.clone())
    }
}

/// Implemented by `State` when the source overlay is wired.
pub trait SourceHost: 'static {
    fn source_state(&self) -> &SourceState;
    fn source_state_mut(&mut self) -> &mut SourceState;
    fn source_palette(&self) -> &Palette;
    fn source_text_scale(&self) -> f32;
    fn copy_source_text(&mut self, _text: String) {}
    fn save_source_text(&mut self, _suggested_name: &str, _text: String) {}
}

/// Modal source overlay, or `None` when closed.
pub fn overlay<S: SourceHost + 'static>(s: &S) -> Option<El> {
    let state = s.source_state();
    if !state.open {
        return None;
    }
    let p = s.source_palette();
    let scale = s.source_text_scale();
    let document = state.document.as_ref();
    let mut panel = primitives::card(p)
        .key("source-view")
        .w(960.0)
        .max_w(960.0)
        .h(680.0)
        .padding(0.0)
        .radius(metrics::radius::XL)
        .role(a11y::DIALOG)
        .label("Message source");
    let title = if state.loading {
        "Loading source…".to_string()
    } else if let Some(document) = document {
        let subject = document
            .head_json
            .get("subject")
            .and_then(|v| v.as_str())
            .unwrap_or("Message source");
        format!("Source · {subject}")
    } else {
        "Message source".to_string()
    };
    let mut header = row()
        .key("source-header")
        .w_full()
        .h(48.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(icons::icon("code", 16.0, p.fg_muted()))
        .child(
            text(title)
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
        .child(primitives::icon_button(
            p,
            "x",
            "Close source",
            false,
            ButtonSize::Sm,
            |state: &mut S| {
                state.source_state_mut().close();
            },
        ));
    header = header.key("source-header");
    panel = panel.child(header);

    if let Some(error) = &state.error {
        panel = panel.child(
            col()
                .key("source-error")
                .w_full()
                .grow(1.0)
                .center()
                .gap(metrics::space::S2)
                .child(icons::icon("alert", 32.0, p.fg_subtle()))
                .child(
                    text(format!("Mailbox could not load this source. {error}"))
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted())
                        .wrap(),
                ),
        );
        return Some(overlay::scrim(p, panel));
    }
    if state.loading || document.is_none() {
        panel = panel.child(
            col()
                .key("source-loading")
                .w_full()
                .grow(1.0)
                .center()
                .child(
                    text("Loading source…".to_string())
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted()),
                ),
        );
        return Some(overlay::scrim(p, panel));
    }
    let document = document.expect("checked above");
    let (lines, _matches) = state.visible_source();
    let current_line = state.current_line();
    let body = source_lines(p, scale, &lines, &state.matches, current_line, state.selected_part);
    panel = panel.child(body);

    let mut footer = row()
        .key("source-footer")
        .w_full()
        .h(44.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .child(
            text(format!(
                "{} lines · {} bytes{}",
                lines.len(),
                document.source.len(),
                match state.matches.len() {
                    0 => String::new(),
                    count if state.query.trim().is_empty() => String::new(),
                    count => format!(" · {}/{} matches", state.current_match.saturating_add(1).min(count), count),
                }
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle()),
        )
        .child(rune::spacer());
    if !document.parts.is_empty() {
        footer = footer.child(
            primitives::badge(
                p,
                format!("{} parts", document.parts.len()),
                primitives::BadgeTone::Outline,
                scale,
            ),
        );
    }
    if let Some(part) = state.selected_part {
        footer = footer.child(
            text(format!("Part {}", part + 1))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted()),
        );
    }
    let copy_doc = document.clone();
    let copy_part = state.selected_part;
    let save_doc = document.clone();
    let save_subject = document
        .head_json
        .get("subject")
        .and_then(|v| v.as_str())
        .unwrap_or("message")
        .to_owned();
    let save_part = state.selected_part;
    footer = footer
        .child(primitives::button_with_icon(
            p,
            "copy",
            if state.copied { "Copied" } else { "Copy source" },
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut S| {
                let text = copy_text(&copy_doc, copy_part);
                state.copy_source_text(text);
                state.source_state_mut().copied = true;
            },
        ))
        .child(primitives::button_with_icon(
            p,
            "download",
            "Save source",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut S| {
                let text = copy_text(&save_doc, save_part);
                let name = if save_part.is_some() {
                    format!("{save_subject}.part")
                } else {
                    format!("{save_subject}.eml")
                };
                state.save_source_text(&name, text);
            },
        ));
    panel = panel.child(footer);
    Some(overlay::scrim(p, panel))
}

fn source_lines(
    p: &Palette,
    scale: f32,
    lines: &[String],
    matches: &[usize],
    current: Option<usize>,
    _part: Option<usize>,
) -> El {
    const SHOWN: usize = 4000;
    let count = lines.len();
    let mut body = col()
        .key("source-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(metrics::space::S3)
        .gap(0.0);
    for (index, line) in lines.iter().take(SHOWN).enumerate() {
        let is_match = matches.iter().any(|m| *m == index);
        let is_current = current == Some(index);
        let number = format!("{:>4}", index + 1);
        let mut line_text = text(line.clone())
            .font(typography::style("mono-key", scale))
            .color(p.fg())
            .nowrap();
        if is_match {
            let color = if is_current { p.highlight() } else { p.accent_soft() };
            line_text = line_text.spans(vec![Span::new(0, line.len()).bg(color, 2.0)]);
        }
        body = body.child(
            row()
                .key(format!("source-line-{index}"))
                .w_full()
                .gap(metrics::space::S3)
                .items_start()
                .fill(if is_current {
                    p.surface_selected()
                } else {
                    rune::Color::TRANSPARENT
                })
                .child(
                    text(number)
                        .w(44.0)
                        .font(typography::style("mono-key", scale))
                        .color(p.fg_subtle())
                        .nowrap(),
                )
                .child(line_text.grow(1.0).min_w(0.0)),
        );
    }
    if count > SHOWN {
        body = body.child(
            text(format!("Showing the first {SHOWN} of {count} lines. Copy or save the source for all lines."))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    }
    lists::vertical_scroll().key("source-scroll").child(body)
}


// ---------------------------------------------------------------------------------------------
// Global panel (used by the reader without a shell-level dialog)
// ---------------------------------------------------------------------------------------------

fn global_cell() -> &'static std::sync::Mutex<SourceState> {
    static CELL: std::sync::OnceLock<std::sync::Mutex<SourceState>> = std::sync::OnceLock::new();
    CELL.get_or_init(|| std::sync::Mutex::new(SourceState::new()))
}

fn query_edit() -> &'static mut rune::TextEdit {
    static EDIT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let ptr = *EDIT.get_or_init(|| {
        Box::into_raw(Box::new(rune::TextEdit::new(""))) as usize
    }) as *mut rune::TextEdit;
    // SAFETY: the pointer comes from one leaked Box and is only touched on the UI thread.
    unsafe { &mut *ptr }
}

/// Open the source panel for `message_id` with the parsed `original_message::info` document, or
/// an error message when the source is not available.
pub fn global_open(message_id: &str, info: Option<serde_json::Value>) {
    let mut state = global_cell().lock().expect("source state");
    state.open_for(message_id);
    match info {
        Some(info) => {
            let mut document = SourceDocument::from_info(message_id, info);
            let subject = document
                .head_json
                .get("subject")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_owned();
            let _ = subject;
            document.head_json = serde_json::Value::Null;
            state.set_document(document);
        }
        None => state.fail("Mailbox does not have the raw source of this message."),
    }
    query_edit().text = String::new();
}

/// Close the global source panel.
pub fn global_close() {
    if let Ok(mut state) = global_cell().lock() {
        state.close();
    }
    query_edit().text = String::new();
}

/// Whether the global source panel is open.
pub fn global_is_open() -> bool {
    global_cell().lock().map(|state| state.open).unwrap_or(false)
}

fn global_next(forward: bool) {
    if let Ok(mut state) = global_cell().lock() {
        state.next_match(forward);
    }
}

fn global_set_query(query: &str) {
    if let Ok(mut state) = global_cell().lock() {
        state.set_query(query);
    }
}

/// The source overlay for the global panel, shown above the shell when open.
pub fn overlay_global(p: &Palette, scale: f32) -> Option<El> {
    let state = global_cell().lock().ok()?.clone();
    if !state.open {
        return None;
    }
    let mut panel = primitives::card(p)
        .key("source-view")
        .w(960.0)
        .max_w(960.0)
        .h(680.0)
        .padding(0.0)
        .radius(metrics::radius::XL)
        .role(a11y::DIALOG)
        .label("Message source");
    let title = if state.loading {
        "Loading source…".to_string()
    } else if let Some(document) = &state.document {
        format!("Source · {}", document.message_id)
    } else {
        "Message source".to_string()
    };
    let header = row()
        .key("source-header")
        .w_full()
        .h(48.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(icons::icon("code", 16.0, p.fg_muted()))
        .child(
            text(title)
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
        .child(primitives::icon_button(
            p,
            "x",
            "Close source",
            false,
            ButtonSize::Sm,
            |state: &mut crate::state::State| {
                let _ = state;
                global_close();
            },
        ));
    panel = panel.child(header);
    if let Some(error) = &state.error {
        let message = format!("Mailbox could not load this source. {error}");
        panel = panel.child(
            col()
                .key("source-error")
                .w_full()
                .grow(1.0)
                .center()
                .gap(metrics::space::S2)
                .child(icons::icon("alert", 32.0, p.fg_subtle()))
                .child(
                    text(message)
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted())
                        .wrap(),
                ),
        );
        return Some(overlay::scrim(p, panel));
    }
    let Some(document) = state.document.clone() else {
        panel = panel.child(
            col()
                .key("source-loading")
                .w_full()
                .grow(1.0)
                .center()
                .child(
                    text("Loading source…".to_string())
                        .font(typography::style("text-body", scale))
                        .color(p.fg_muted()),
                ),
        );
        return Some(overlay::scrim(p, panel));
    };
    let edit: &rune::TextEdit = query_edit();
    let search_row = row()
        .key("source-search")
        .w_full()
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .child(
            primitives::field_shell(
                p,
                rune::text_input(edit, typography::style("text-control", scale))
                    .key("source-find-input")
                    .label("Find in source")
                    .single_line()
                    .grow(1.0)
                    .color(p.fg())
                    .placeholder("Find in source", p.fg_subtle())
                    .on_edit(|_state: &mut crate::state::State| query_edit())
                    .on_input_change(|_state: &mut crate::state::State, _| {
                        let text = query_edit().text.clone();
                        global_set_query(&text);
                    }),
                false,
            )
            .grow(1.0)
            .min_w(0.0),
        )
        .child(primitives::button(
            p,
            "Previous",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |_state: &mut crate::state::State| global_next(false),
        ))
        .child(primitives::button(
            p,
            "Next",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |_state: &mut crate::state::State| global_next(true),
        ));
    panel = panel.child(search_row);
    if !document.parts.is_empty() {
        let mut parts_row = row()
            .key("source-parts")
            .w_full()
            .px(metrics::space::S4)
            .pb(metrics::space::S1)
            .gap(metrics::space::S1)
            .center_y()
            .child(primitives::button(
                p,
                "Whole message",
                if state.selected_part.is_none() {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                },
                ButtonSize::Sm,
                |_state: &mut crate::state::State| {
                    if let Ok(mut state) = global_cell().lock() {
                        state.select_part(None);
                    }
                },
            ));
        for (index, part) in document.parts.iter().enumerate() {
            let label = SourceDocument::part_label(part);
            let active = state.selected_part == Some(index);
            parts_row = parts_row.child(primitives::button(
                p,
                label,
                if active {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                },
                ButtonSize::Sm,
                move |_state: &mut crate::state::State| {
                    if let Ok(mut state) = global_cell().lock() {
                        state.select_part(Some(index));
                    }
                },
            ));
        }
        panel = panel.child(parts_row);
    }
    let (lines, matches) = state.visible_source();
    let current_line = state.current_line();
    panel = panel.child(source_lines(
        p,
        scale,
        &lines,
        &matches,
        current_line,
        state.selected_part,
    ));
    let copy_value = copy_text(&document, state.selected_part);
    let save_value = copy_value.clone();
    let filename = format!("{}.eml", document.message_id);
    let footer_text = format!(
        "{} lines · {} bytes{}",
        lines.len(),
        document.source.len(),
        if state.query.trim().is_empty() || state.matches.is_empty() {
            String::new()
        } else {
            format!(
                " · {}/{} matches",
                state.current_match.saturating_add(1).min(state.matches.len()),
                state.matches.len()
            )
        }
    );
    let copied = state.copied;
    let saved = state.saved.clone();
    let footer = row()
        .key("source-footer")
        .w_full()
        .h(44.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .child(
            text(footer_text)
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .truncate()
                .grow(1.0),
        )
        .child(if let Some(saved) = saved {
            text(format!("Saved {saved}"))
                .font(typography::style("text-caption", scale))
                .color(p.success())
        } else {
            text(String::new())
        })
        .child(primitives::button_with_icon(
            p,
            "copy",
            if copied { "Copied" } else { "Copy source" },
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut crate::state::State| {
                state.pending_clipboard = Some(copy_value.clone());
                if let Ok(mut source) = global_cell().lock() {
                    source.copied = true;
                }
            },
        ))
        .child(primitives::button_with_icon(
            p,
            "download",
            "Save source",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            move |state: &mut crate::state::State| {
                let dir = std::env::var_os("XDG_DOWNLOAD_DIR")
                    .map(std::path::PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME")
                            .map(|home| std::path::PathBuf::from(home).join("Downloads"))
                    })
                    .unwrap_or_else(std::env::temp_dir);
                let path = dir.join(mailbox_sync::safe_name(&filename));
                let written = std::fs::write(&path, save_value.as_bytes()).is_ok();
                if written {
                    if let Ok(mut source) = global_cell().lock() {
                        source.saved = Some(path.to_string_lossy().into_owned());
                    }
                    state.pending_clipboard = None;
                }
            },
        ));
    panel = panel.child(footer);
    Some(overlay::scrim(p, panel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_marks_and_navigation() {
        let info = serde_json::json!({
            "source": "From: a@example.com\nSubject: hi\n\nFrom here\n",
            "lineTexts": ["From: a@example.com", "Subject: hi", "", "From here"],
            "parts": [{"depth": 0, "mime": "text/plain", "encoding": "7bit", "name": "", "size": 4, "text": "From"}]
        });
        let doc = SourceDocument::from_info("m1", info);
        assert_eq!(doc.lines.len(), 4);
        assert_eq!(doc.parts[0].mime, "text/plain");
        assert_eq!(doc.part_text(Some(0)), Some("From"));
        assert_eq!(doc.part_text(None).unwrap().lines().count(), 4);
        let mut state = SourceState::new();
        state.open_for("m1");
        state.set_document(doc);
        state.set_query("from");
        assert_eq!(state.matches, vec![0, 3]);
        state.next_match(true);
        assert_eq!(state.current_match, 1);
        state.next_match(true);
        assert_eq!(state.current_match, 0);
        state.next_match(false);
        assert_eq!(state.current_match, 1);
    }

    #[test]
    fn find_is_case_insensitive_and_ignores_blank_needle() {
        let lines = vec!["Alpha".to_string(), "beta".to_string(), "ALPHA".to_string()];
        assert_eq!(find_lines(&lines, "alpha"), vec![0, 2]);
        assert!(find_lines(&lines, "  ").is_empty());
    }

    #[test]
    fn copy_normalizes_line_endings() {
        let doc = SourceDocument {
            source: "a\r\nb\rc".into(),
            ..Default::default()
        };
        assert_eq!(copy_text(&doc, None), "a\nb\nc");
    }
}
