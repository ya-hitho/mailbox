//! Command palette and shortcut sheet for the Phase 3 Rune app.
//!
//! The module owns presentation state and action intent only. The app maps each
//! [`CommandAction`] to its own `State` methods, so no mail or appearance logic lives here.
//!
//! Integration steps:
//! 1. Add `mod commands;` in `main.rs`.
//! 2. Add `pub commands: crate::commands::CommandsState` to `State`, initialized with
//!    `CommandsState::new()`. Call `set_commands` when folders change.
//! 3. Implement [`CommandHost`] for `State`: `commands`/`commands_mut` return the field,
//!    `ui_palette` returns `State::palette(self)`, `ui_text_scale` returns `self.text_scale`,
//!    and `apply_command` maps `OpenFolder(id)` to `open_folder`, `Compose` to
//!    `open_dialog(DialogKind::Compose)`, `Settings` to the settings or about dialog,
//!    `CycleTheme` to `toggle_theme`, `CycleLayout` to `cycle_layout`, `ToggleSidebar` to
//!    `toggle_sidebar`, `ToggleStar` to `toggle_star`, `FocusSearch` to the list search
//!    field, `KeyboardShortcuts` to `open_shortcuts`, and `Quit` to `tx.quit()`.
//! 4. In `shell::view`, after the dialog overlay, append `commands::overlays(s)` when
//!    it returns `Some`.
//! 5. Wire the existing keymap actions `app.commandPalette` (Ctrl K) and
//!    `workspace.shortcuts` (?) to `open_palette` and `open_shortcuts` while no dialog
//!    owns the keyboard. The palette input consumes Up, Down, Enter and Esc. The modal
//!    scrim consumes Esc when focus leaves a field.
//! 6. Call `set_keymap` with the live `mailbox_keymap::table_json` and
//!    `mailbox_keymap::problems_json` output when the keymap changes. The default
//!    sheet uses `mailbox_keymap::Keymap::new` until then.

use std::collections::{HashMap, HashSet};

use rune::{col, el, row, text, Color, El, Key, KeyEvent, TextEdit, Tx};
use mailbox_ui_rune::primitives::{self, ButtonSize};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, typography, Palette};

/// What the app does after the palette picks a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandAction {
    OpenFolder(String),
    Compose,
    Reply,
    ReplyAll,
    Forward,
    ForwardAttachment,
    Archive,
    Move,
    MarkUnread,
    AllMailFromSender,
    SaveAsPdf,
    Select,
    SelectUnread,
    SelectAll,
    Settings,
    CycleTheme,
    CycleLayout,
    ToggleSidebar,
    ToggleStar,
    FocusSearch,
    KeyboardShortcuts,
    Quit,
    /// Kept for callers of the old API. Built-in commands never use it.
    Noop,
}

/// One entry in the command palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    pub title: String,
    pub section: String,
    pub shortcut: String,
    pub hint: String,
    pub icon: String,
    pub action: CommandAction,
    pub enabled: bool,
}

/// One shortcut row in the shortcut sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutRow {
    pub action: String,
    pub label: String,
    pub keys: String,
}

/// A named group of shortcut rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutSection {
    pub title: String,
    pub rows: Vec<ShortcutRow>,
}

/// Key result for the palette search field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteKey {
    Ignored,
    Consumed,
    Activated(CommandAction),
}

/// App state owned by the palette and shortcut sheet.
#[derive(Clone, Debug)]
pub struct CommandsState {
    pub palette_open: bool,
    pub query: TextEdit,
    /// All commands, enabled or not. Disabled entries never enter `results`.
    pub commands: Vec<Command>,
    /// Indices into `commands`, in display and navigation order.
    pub results: Vec<usize>,
    /// Index into `results`, wrapped by navigation.
    pub selected: usize,
    pub sheet_open: bool,
    pub sheet_query: TextEdit,
    pub sheet_sections: Vec<ShortcutSection>,
}

impl Default for CommandsState {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandsState {
    pub fn new() -> Self {
        let mut state = Self {
            palette_open: false,
            query: TextEdit::new(""),
            commands: builtin_commands(),
            results: Vec::new(),
            selected: 0,
            sheet_open: false,
            sheet_query: TextEdit::new(""),
            sheet_sections: default_shortcut_sections(),
        };
        state.refresh_results();
        state
    }

    /// Replaces the command list, for example with folders from the adapter.
    pub fn set_commands(&mut self, commands: Vec<Command>) {
        self.commands = commands;
        self.refresh_results();
    }

    /// Replaces the folder commands and keeps the built-in and other dynamic commands.
    pub fn set_folder_commands(&mut self, folders: Vec<Command>) {
        let mut next = Vec::with_capacity(self.commands.len() + folders.len());
        let mut inserted = false;
        for command in self.commands.drain(..) {
            if is_folder_command(&command) {
                if !inserted {
                    next.extend(folders.iter().cloned());
                    inserted = true;
                }
            } else {
                next.push(command);
            }
        }
        if !inserted {
            let position = next
                .iter()
                .position(|command| command.section == "Appearance")
                .unwrap_or(next.len());
            next.splice(position..position, folders);
        }
        self.commands = next;
        self.refresh_results();
    }

    /// Adds commands, replacing an entry with the same id.
    pub fn add_commands(&mut self, commands: Vec<Command>) {
        for command in commands {
            if let Some(existing) = self
                .commands
                .iter_mut()
                .find(|existing| existing.id == command.id)
            {
                *existing = command;
            } else {
                self.commands.push(command);
            }
        }
        self.refresh_results();
    }

    /// Loads the shortcut sheet from `mailbox_keymap` table and problem JSON.
    pub fn set_keymap(&mut self, table_json: &str, problems_json: &str) {
        let Ok(table) = serde_json::from_str::<serde_json::Value>(table_json) else {
            return;
        };
        let Some(actions) = table.get("actions").and_then(|value| value.as_object()) else {
            return;
        };
        self.sheet_sections = build_sheet_sections(&table, actions, problems_json);
        let hints: HashMap<String, String> = actions
            .iter()
            .map(|(id, entry)| (id.clone(), action_entry_hints(entry)))
            .collect();
        self.sync_command_shortcuts(&hints);
    }

    fn sync_command_shortcuts(&mut self, hints: &HashMap<String, String>) {
        for command in &mut self.commands {
            let action = if hints.contains_key(&command.id) {
                Some(command.id.clone())
            } else {
                palette_keymap_action(&command.id).map(str::to_owned)
            };
            if let Some(action) = action
                && let Some(hint) = hints.get(&action)
            {
                command.shortcut = hint.clone();
            }
        }
        self.refresh_results();
    }

    pub fn open_palette(&mut self) {
        self.sheet_open = false;
        self.palette_open = true;
        self.query = TextEdit::new("");
        self.query.focused = true;
        self.refresh_results();
    }

    pub fn close_palette(&mut self) { self.palette_open = false; }

    pub fn open_shortcuts(&mut self) {
        self.palette_open = false;
        self.sheet_open = true;
        self.sheet_query = TextEdit::new("");
        self.sheet_query.focused = true;
    }

    pub fn close_shortcuts(&mut self) { self.sheet_open = false; }

    pub fn set_query(&mut self, query: &str) {
        self.query.text = query.to_string();
        self.refresh_results();
    }

    pub fn set_sheet_query(&mut self, query: &str) {
        self.sheet_query.text = query.to_string();
    }

    /// Rebuilds results from the query. Selection resets to the first result.
    pub fn refresh_results(&mut self) {
        let needle = normalize(&self.query.text);
        let mut scored: Vec<(u8, usize)> = self
            .commands
            .iter()
            .enumerate()
            .filter(|(_, command)| command.enabled && command.action != CommandAction::Noop)
            .filter_map(|(index, command)| score_command(command, &needle).map(|rank| (rank, index)))
            .collect();
        scored.sort_by_key(|(rank, index)| (*rank, *index));
        self.results = scored.into_iter().map(|(_, index)| index).collect();
        self.selected = 0;
    }

    pub fn visible_commands(&self) -> Vec<&Command> {
        self.results.iter().filter_map(|&index| self.commands.get(index)).collect()
    }

    /// Results grouped into contiguous section runs with each result's flat index.
    pub fn grouped_results(&self) -> Vec<(&str, Vec<(usize, &Command)>)> {
        let mut groups: Vec<(&str, Vec<(usize, &Command)>)> = Vec::new();
        for (result_index, &command_index) in self.results.iter().enumerate() {
            let Some(command) = self.commands.get(command_index) else {
                continue;
            };
            match groups.last_mut() {
                Some((title, items)) if *title == command.section.as_str() => {
                    items.push((result_index, command));
                }
                _ => groups.push((command.section.as_str(), vec![(result_index, command)])),
            }
        }
        groups
    }

    /// Moves selection by `delta`, wrapping at both ends. Empty results stay at 0.
    pub fn move_selection(&mut self, delta: isize) {
        let len = self.results.len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        let current = self.selected.min(len - 1) as isize;
        self.selected = (current + delta).rem_euclid(len as isize) as usize;
    }

    pub fn select_index(&mut self, index: usize) {
        self.selected = if self.results.is_empty() { 0 } else { index.min(self.results.len() - 1) };
    }

    pub fn activate_selected(&mut self) -> Option<CommandAction> {
        self.activate_index(self.selected)
    }

    /// Runs the result at `result_index`. A pick closes the palette.
    pub fn activate_index(&mut self, result_index: usize) -> Option<CommandAction> {
        if !self.palette_open {
            return None;
        }
        let command = self
            .results
            .get(result_index)
            .and_then(|&index| self.commands.get(index))?;
        if !command.enabled {
            return None;
        }
        let action = command.action.clone();
        if action == CommandAction::Noop {
            return None;
        }
        self.close_palette();
        Some(action)
    }

    /// Keyboard handling for the palette search field.
    pub fn on_palette_key(&mut self, key: &Key) -> PaletteKey {
        if !self.palette_open {
            return PaletteKey::Ignored;
        }
        match key {
            Key::Escape => {
                self.close_palette();
                PaletteKey::Consumed
            }
            Key::Up => {
                self.move_selection(-1);
                PaletteKey::Consumed
            }
            Key::Down => {
                self.move_selection(1);
                PaletteKey::Consumed
            }
            Key::Enter => match self.activate_selected() {
                Some(action) => PaletteKey::Activated(action),
                None => PaletteKey::Consumed,
            },
            _ => PaletteKey::Ignored,
        }
    }

    /// Keyboard handling for the shortcut sheet search field.
    pub fn on_sheet_key(&mut self, key: &Key) -> bool {
        if self.sheet_open && matches!(key, Key::Escape) {
            self.close_shortcuts();
            return true;
        }
        false
    }

    /// Sections whose rows match the sheet query. A matching section title keeps all rows.
    pub fn visible_section_rows(&self) -> Vec<(&ShortcutSection, Vec<&ShortcutRow>)> {
        let needle = normalize(&self.sheet_query.text);
        let mut out = Vec::new();
        for section in &self.sheet_sections {
            let section_matches = needle.is_empty() || normalize(&section.title).contains(&needle);
            let rows: Vec<&ShortcutRow> = section
                .rows
                .iter()
                .filter(|row| section_matches || shortcut_row_matches(row, &needle))
                .collect();
            if !rows.is_empty() {
                out.push((section, rows));
            }
        }
        out
    }
}

/// Accessors the views need from the app state.
pub trait CommandHost: 'static {
    fn commands(&self) -> &CommandsState;
    fn commands_mut(&mut self) -> &mut CommandsState;
    fn ui_palette(&self) -> &Palette;
    fn ui_text_scale(&self) -> f32;
    /// Maps a picked command to app behavior. The default ignores commands.
    fn apply_command(&mut self, _action: CommandAction) {}
}

/// Returns the active overlay: the shortcut sheet when open, else the palette.
pub fn overlays<S: CommandHost>(s: &S) -> Option<El> {
    if s.commands().sheet_open {
        return shortcuts_overlay(s);
    }
    palette_overlay(s)
}

/// Command palette overlay with scrim, search field, grouped results and footer.
pub fn palette_overlay<S: CommandHost>(s: &S) -> Option<El> {
    if !s.commands().palette_open {
        return None;
    }
    let p = s.ui_palette();
    let scale = s.ui_text_scale();
    let commands = s.commands();

    let input = rune::text_input(&commands.query, typography::style("text-control", scale))
        .key("command-palette-input")
        .label("Command palette")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("Type a command, folder, or person", p.fg_subtle())
        .autofocus()
        .on_edit(palette_query::<S>)
        .on_input_key(|st: &mut S, ev: &KeyEvent, _tx: &mut Tx| {
            let result = st.commands_mut().on_palette_key(&ev.key);
            match result {
                PaletteKey::Ignored => false,
                PaletteKey::Consumed => true,
                PaletteKey::Activated(action) => {
                    run_action(st, action);
                    true
                }
            }
        })
        .on_input_change(|st: &mut S, _tx: &mut Tx| {
            st.commands_mut().refresh_results();
        });

    let header = row()
        .key("command-palette-header").w_full().h(48.0).px(metrics::space::S3)
        .gap(metrics::space::S2).center_y()
        .child(icons::icon("search", 16.0, p.fg_subtle()))
        .child(input)
        .child(primitives::icon_button(p, "x", "Close", false, ButtonSize::Sm,
            |st: &mut S| st.commands_mut().close_palette()));

    let body: El = if commands.results.is_empty() {
        empty_block(
            p,
            scale,
            format!("No matches for “{}”", commands.query.text.trim()),
            "Try a sender, a folder name, or an action like “archive”.",
        )
    } else {
        let mut list = col()
            .key("command-palette-list")
            .w_full()
            .padding(6.0)
            .gap(0.0)
            .role(a11y::LIST)
            .label("Commands");
        for (group_index, (title, items)) in commands.grouped_results().into_iter().enumerate() {
            let mut group = col()
                .key(format!("palette-group-{group_index}"))
                .w_full()
                .gap(0.0)
                .role(a11y::GROUP)
                .label(title.to_string())
                .child(section_header(p, scale, title));
            for (result_index, command) in items {
                group = group.child(palette_row::<S>(
                    p, scale, result_index == commands.selected, result_index, command,
                ));
            }
            list = list.child(group);
        }
        lists::scroll_page(p, "command-palette-scroll", 4.0, list)
            .min_h(420.0)
            .max_h(420.0)
    };

    let footer = row()
        .key("command-palette-footer").w_full().h(34.0).px(metrics::space::S3)
        .gap(metrics::space::S1).center_y()
        .role(a11y::BUTTON).label("Keyboard shortcuts").focusable(true)
        .on_press(|st: &mut S| st.commands_mut().open_shortcuts())
        .child(primitives::caption(p, "Press", scale))
        .child(primitives::kbd(p, "?", scale))
        .child(primitives::caption(p, "for all shortcuts", scale));

    let panel = col()
        .key("command-palette").w(560.0).max_w(560.0)
        .role(a11y::DIALOG).label("Command palette")
        .fill(p.surface_raised()).radius(metrics::radius::XL)
        .clip_rounded(metrics::radius::XL).border(1.0, p.line())
        .child(header).child(primitives::separator(p)).child(body)
        .child(primitives::separator(p)).child(footer);
    let panel = primitives::apply_shadow(panel, p.shadow_popover());
    Some(
        overlay::top_scrim(p, panel, 96.0)
            .key("command-palette-scrim")
            .modal(true, |st: &mut S| st.commands_mut().close_palette()),
    )
}

/// Shortcut sheet overlay: four columns of grouped key rows.
pub fn shortcuts_overlay<S: CommandHost>(s: &S) -> Option<El> {
    if !s.commands().sheet_open {
        return None;
    }
    let p = s.ui_palette();
    let scale = s.ui_text_scale();
    let commands = s.commands();

    let input = rune::text_input(&commands.sheet_query, typography::style("text-control", scale))
        .key("shortcut-sheet-input")
        .label("Search shortcuts")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("Search shortcuts", p.fg_subtle())
        .autofocus()
        .on_edit(sheet_query::<S>)
        .on_input_key(|st: &mut S, ev: &KeyEvent, _tx: &mut Tx| {
            st.commands_mut().on_sheet_key(&ev.key)
        });
    let search = row()
        .key("shortcut-sheet-search-row")
        .w(220.0)
        .min_w(180.0)
        .h(28.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .radius(metrics::radius::MD)
        .fill(p.surface())
        .border(1.0, p.line())
        .child(icons::icon("search", 14.0, p.fg_subtle()))
        .child(input);
    let header = row()
        .key("shortcut-sheet-header")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(
            text("Keyboard shortcuts")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg())
                .grow(1.0),
        )
        .child(
            primitives::field_shell(p, search, false)
                .key("shortcut-sheet-search")
                .w(280.0)
                .min_w(160.0),
        )
        .child(primitives::icon_button(p, "x", "Close", false, ButtonSize::Sm,
            |st: &mut S| st.commands_mut().close_shortcuts()));

    let sections = commands.visible_section_rows();
    let body: El = if sections.is_empty() {
        empty_block(
            p,
            scale,
            format!("No shortcuts match “{}”", commands.sheet_query.text.trim()),
            "Try a shorter search, or clear the search field.",
        )
    } else {
        let mut columns = row()
            .key("shortcut-sheet-content")
            .w_full()
            .gap(14.0)
            .items_start()
            .role(a11y::LIST)
            .label("Keyboard shortcuts");
        let column_widths = [286.0_f32, 176.0, 232.0, 244.0, 240.0];
        for (section_index, (section, rows)) in sections.into_iter().enumerate() {
            let mut group = col()
                .key(format!("shortcut-sheet-section-{section_index}"))
                .w(column_widths.get(section_index).copied().unwrap_or(220.0))
                .min_w(0.0)
                .gap(0.0)
                .role(a11y::GROUP)
                .label(section.title.clone())
                .child(
                    row()
                        .w_full()
                        .h(24.0)
                        .center_y()
                        .child(
                            text(section.title.clone())
                                .font(typography::style("text-label", scale))
                                .color(p.fg()),
                        ),
                );
            for (row_index, row_data) in rows.into_iter().enumerate() {
                let keys = row_data.keys.clone();
                let accessible = if keys.is_empty() {
                    row_data.label.clone()
                } else {
                    let pressed = keys
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join("+");
                    format!("{}, {}", row_data.label, pressed)
                };
                let mut line = row()
                    .key(format!("shortcut-row-{section_index}-{row_index}-{}", row_data.action))
                    .w_full()
                    .h(23.0)
                    .gap(metrics::space::S2)
                    .center_y()
                    .role(a11y::LIST_ITEM)
                    .label(accessible)
                    .child(
                        text(row_data.label.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted())
                            .truncate()
                            .grow(1.0),
                    );
                if !keys.is_empty() {
                    line = line.child(primitives::kbd(p, keys, scale));
                }
                group = group.child(line);
            }
            columns = columns.child(group);
        }
        columns
    };

    let panel = col()
        .key("shortcut-sheet")
        .w(1024.0)
        .max_w(1024.0)
        .px(22.0)
        .pt(18.0)
        .pb(16.0)
        .gap(12.0)
        .role(a11y::DIALOG)
        .label("Keyboard shortcuts")
        .fill(p.surface_raised())
        .radius(metrics::radius::XL)
        .clip_rounded(metrics::radius::XL)
        .child(header)
        .child(body);
    let panel = primitives::apply_shadow(panel, p.shadow_popover());
    Some(
        overlay::top_scrim(p, panel, 120.0)
            .key("shortcut-sheet-scrim")
            .modal(true, |st: &mut S| st.commands_mut().close_shortcuts()),
    )
}

fn palette_query<S: CommandHost>(s: &mut S) -> &mut TextEdit {
    &mut s.commands_mut().query
}

fn sheet_query<S: CommandHost>(s: &mut S) -> &mut TextEdit {
    &mut s.commands_mut().sheet_query
}

fn run_action<S: CommandHost>(s: &mut S, action: CommandAction) {
    if action == CommandAction::KeyboardShortcuts {
        s.commands_mut().open_shortcuts();
    } else {
        s.apply_command(action);
    }
}

fn palette_row<S: CommandHost>(
    p: &Palette,
    scale: f32,
    selected: bool,
    result_index: usize,
    command: &Command,
) -> El {
    let fg = p.fg();
    let muted = p.fg_subtle();
    let mut line = row()
        .key(format!("palette-command-{}", command.id))
        .w_full()
        .h(34.0)
        .pl(12.0)
        .pr(8.0)
        .gap(10.0)
        .radius(metrics::radius::MD)
        .center_y()
        .role(a11y::OPTION)
        .label(format!("{}, {}", command.title, command.section))
        .checked(selected)
        .fill(if selected {
            p.surface_raised_selected()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.surface_raised_hover())
        .press_fill(p.surface_raised_selected())
        .on_press(move |st: &mut S| {
            if let Some(action) = st.commands_mut().activate_index(result_index) {
                run_action(st, action);
            }
        });
    line = line
        .child(
            el()
                .w(16.0)
                .h(18.0)
                .center()
                .child(icons::icon(&command.icon, 15.0, p.fg_muted())),
        )
        .child(
            text(command.title.clone())
                .font(typography::style("text-control", scale))
                .color(fg)
                .truncate()
                .min_w(96.0)
                .grow(1.0),
        );
    if !command.hint.is_empty() {
        line = line.child(
            text(command.hint.clone())
                .font(typography::style("text-caption", scale))
                .color(muted)
                .truncate()
                .min_w(0.0)
                .max_w(180.0)
                .shrink(),
        );
    }
    if !command.shortcut.is_empty() {
        line = line.child(primitives::kbd(p, command.shortcut.clone(), scale));
    }
    if selected {
        line = line.child(
            el()
                .w(2.0)
                .h(16.0)
                .radius(1.0)
                .fill(p.accent_solid())
                .pin(Some(0.0), Some(9.0), None, None),
        );
    }
    line
}

fn section_header(p: &Palette, scale: f32, title: &str) -> El {
    row()
        .w_full()
        .h(28.0)
        .pt(10.0)
        .pb(4.0)
        .px(12.0)
        .center_y()
        .role(a11y::HEADING)
        .label(title.to_string())
        .child(
            text(title.to_string())
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle())
                .truncate()
                .grow(1.0),
        )
}

fn empty_block(p: &Palette, scale: f32, title: String, description: &str) -> El {
    col()
        .key("overlay-empty")
        .w_full()
        .padding(metrics::space::S6)
        .gap(metrics::space::S2)
        .center()
        .role(a11y::STATUS)
        .label(format!("{title}. {description}"))
        .child(
            text(title)
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .wrap(),
        )
        .child(
            text(description.to_string())
                .font(typography::style("text-row", scale))
                .color(p.fg_muted())
                .wrap(),
        )
}

fn normalize(value: &str) -> String {
    value.trim().to_lowercase()
}

/// Ranks title prefix, title word boundary, title substring, then section/hint/key.
fn score_command(command: &Command, needle: &str) -> Option<u8> {
    if needle.is_empty() {
        return Some(0);
    }
    let title = normalize(&command.title);
    if title.starts_with(needle) {
        return Some(0);
    }
    if title.split_whitespace().any(|word| word.starts_with(needle)) {
        return Some(1);
    }
    if title.contains(needle) {
        return Some(2);
    }
    let section = normalize(&command.section);
    let hint = normalize(&command.hint);
    let shortcut = normalize(&command.shortcut);
    if section.contains(needle) || hint.contains(needle) || shortcut.contains(needle) {
        return Some(3);
    }
    let loose_needle = loose_key_text(needle);
    if !loose_needle.is_empty()
        && (loose_key_text(&hint).contains(&loose_needle)
            || loose_key_text(&shortcut).contains(&loose_needle))
    {
        return Some(3);
    }
    None
}

fn loose_key_text(value: &str) -> String {
    value.replace(['+', ' '], "")
}

fn shortcut_row_matches(row: &ShortcutRow, needle: &str) -> bool {
    let label = normalize(&row.label);
    let action = normalize(&row.action);
    let keys = normalize(&row.keys);
    if label.contains(needle) || action.contains(needle) || keys.contains(needle) {
        return true;
    }
    let loose_needle = loose_key_text(needle);
    !loose_needle.is_empty()
        && (loose_key_text(&keys).contains(&loose_needle)
            || loose_key_text(&label).contains(&loose_needle))
}

fn command(
    id: &str,
    title: &str,
    section: &str,
    shortcut: &str,
    hint: &str,
    icon: &str,
    action: CommandAction,
) -> Command {
    Command {
        id: id.to_string(),
        title: title.to_string(),
        section: section.to_string(),
        shortcut: shortcut.to_string(),
        hint: hint.to_string(),
        icon: icon.to_string(),
        action,
        enabled: true,
    }
}

fn first_key_hint<'a>(map: &'a mailbox_keymap::Keymap, action: &'a str) -> String {
    map.keys_of(action)
        .next()
        .map(|binding| binding.keys.hint())
        .unwrap_or_default()
}

fn builtin_commands() -> Vec<Command> {
    use CommandAction::*;
    let map = mailbox_keymap::Keymap::new();
    let key = |action: &'static str| first_key_hint(&map, action);
    vec![
        command("reply", "Reply", "Actions", &key("mail.reply"), "", "reply", Reply),
        command("reply-all", "Reply all", "Actions", &key("mail.replyAll"), "", "reply-all", ReplyAll),
        command("forward", "Forward", "Actions", &key("mail.forward"), "", "forward", Forward),
        command("forward-attachment", "Forward as attachment", "Actions", "", "", "paperclip", ForwardAttachment),
        command("archive", "Archive", "Actions", &key("mail.archive"), "", "archive", Archive),
        command("move", "Move to folder", "Actions", &key("mail.move"), "", "move", Move),
        command("mark-unread", "Mark as unread", "Actions", &key("mail.toggleRead"), "", "mark-unread", MarkUnread),
        command("star", "Star", "Actions", &key("mail.star"), "", "star", ToggleStar),
        command("all-from-sender", "All mail from sender", "Actions", "", "", "search", AllMailFromSender),
        command("save-pdf", "Save as PDF", "Actions", "", "", "download", SaveAsPdf),
        command("select", "Select", "Actions", &key("mail.select"), "", "check-square", Select),
        command("select-unread", "Select unread", "Actions", "", "", "check-square", SelectUnread),
        command("select-all", "Select all", "Actions", &key("mail.selectAll"), "", "check-square", SelectAll),
        command("compose", "Compose", "Workspace", &key("mail.compose"), "New message", "pencil", Compose),
        command("search", "Search mail", "Workspace", &key("workspace.search"), "Focus the search field", "search", FocusSearch),
        command("toggle-sidebar", "Toggle sidebar", "Workspace", &key("workspace.toggleSidebar"), "Show or hide folders", "sidebar", ToggleSidebar),
        command("cycle-layout", "Cycle layout", "Workspace", "", "Classic, Islands, Inverted", "sliders", CycleLayout),
        command("shortcuts", "Keyboard shortcuts", "Workspace", &key("workspace.shortcuts"), "Open the shortcut sheet", "keyboard", KeyboardShortcuts),
        command("app.settings", "Settings", "Workspace", &key("app.settings"), "Open settings", "settings", Settings),
        command("app.quit", "Quit Mailbox", "Workspace", &key("app.quit"), "Close the app", "x", Quit),
        command("folder:inbox", "Unified Inbox", "Folders", &key("mail.goInbox"), "Inbox", "inbox", OpenFolder("inbox".into())),
        command("folder:starred", "Starred", "Folders", &key("mail.goStarred"), "Starred mail", "star", OpenFolder("starred".into())),
        command("folder:sent", "Sent", "Folders", &key("mail.goSent"), "Sent mail", "send", OpenFolder("sent".into())),
        command("folder:drafts", "Drafts", "Folders", &key("mail.goDrafts"), "Draft messages", "file", OpenFolder("drafts".into())),
        command("folder:archive", "Archive", "Folders", &key("mail.goArchive"), "Archived mail", "archive", OpenFolder("archive".into())),
        command("toggle-theme", "Toggle theme", "Appearance", "", "Switch between Dark and Light", "eye", CycleTheme),
    ]
}

fn palette_keymap_action(id: &str) -> Option<&'static str> {
    match id {
        "reply" => Some("mail.reply"),
        "reply-all" => Some("mail.replyAll"),
        "forward" => Some("mail.forward"),
        "archive" => Some("mail.archive"),
        "move" => Some("mail.move"),
        "mark-unread" => Some("mail.toggleRead"),
        "star" => Some("mail.star"),
        "select" => Some("mail.select"),
        "select-all" => Some("mail.selectAll"),
        "compose" => Some("mail.compose"),
        "search" => Some("workspace.search"),
        "toggle-sidebar" => Some("workspace.toggleSidebar"),
        "shortcuts" => Some("workspace.shortcuts"),
        "app.settings" => Some("app.settings"),
        "app.quit" => Some("app.quit"),
        "folder:inbox" => Some("mail.goInbox"),
        "folder:starred" => Some("mail.goStarred"),
        "folder:sent" => Some("mail.goSent"),
        "folder:drafts" => Some("mail.goDrafts"),
        "folder:archive" => Some("mail.goArchive"),
        _ => None,
    }
}

fn is_folder_command(command: &Command) -> bool {
    command.section == "Folders" || command.id.starts_with("folder:")
}

fn default_shortcut_sections() -> Vec<ShortcutSection> {
    let map = mailbox_keymap::Keymap::new();
    let table = mailbox_keymap::table_json(&map);
    let problems = mailbox_keymap::problems_json(map.problems());
    match serde_json::from_str::<serde_json::Value>(&table) {
        Ok(value) => {
            let actions = value
                .get("actions")
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default();
            build_sheet_sections(&value, &actions, &problems)
        }
        Err(_) => Vec::new(),
    }
}

fn build_sheet_sections(
    table: &serde_json::Value,
    actions: &serde_json::Map<String, serde_json::Value>,
    problems_json: &str,
) -> Vec<ShortcutSection> {
    let hint = |id: &str| -> String {
        if let Some(entry) = actions.get(id) {
            let text = action_entry_hints(entry);
            if !text.is_empty() {
                return text;
            }
        }
        crate::keyboard::find_action(id)
            .map(|def| {
                def.keys
                    .iter()
                    .map(|key| key.replace(',', " ").replace('+', " "))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    };
    let single = |id: &str, label: &str| -> ShortcutRow {
        shortcut(id, label, &hint(id))
    };
    let pair = |first: &str, second: &str, label: &str| -> ShortcutRow {
        shortcut(
            first,
            label,
            &format!("{} {}", hint(first), hint(second)),
        )
    };
    let accounts = {
        let first = hint("workspace.account1");
        let ten = hint("workspace.account9");
        let stem = first.strip_suffix('1').unwrap_or(&first);
        let same_stem = (2..=9).all(|digit| {
            hint(&format!("workspace.account{digit}")) == format!("{stem}{digit}")
        });
        if same_stem && ten.ends_with('9') {
            format!("{stem}1-9")
        } else {
            first
        }
    };
    let navigate = ShortcutSection {
        title: "Navigate".to_string(),
        rows: vec![
            pair("workspace.next", "workspace.previous", "Next / previous"),
            shortcut(
                "mail.open",
                "Open / back",
                &format!("{} Esc", hint("mail.open")),
            ),
            single("workspace.search", "Search"),
            single("app.commandPalette", "Command palette"),
            single(
                "workspace.toggleSidebar",
                "Expand or collapse the sidebar",
            ),
            shortcut("workspace.account1", "Go to account 1-9", &accounts),
            single("mail.togglePane", "Open or close the pane"),
            single("mail.toggleFullView", "Full view"),
            single(
                "app.focusNext",
                "Move focus: sidebar, list, reader, toast",
            ),
            single("mail.goInbox", "Go to Unified Inbox"),
            single("mail.goStarred", "Go to Starred"),
            single("mail.goSent", "Go to Sent"),
            single("mail.goDrafts", "Go to Drafts"),
            single("mail.goArchive", "Go to Archive"),
        ],
    };
    let act = ShortcutSection {
        title: "Act".to_string(),
        rows: vec![
            single("mail.archive", "Archive"),
            single("mail.move", "Move to folder"),
            single("mail.star", "Star"),
            single("mail.toggleRead", "Mark as read or unread"),
            single("mail.delete", "Delete"),
            single("mail.select", "Select"),
            single("app.undo", "Undo"),
            single("mail.details", "Show message details"),
            single("mail.viewOriginal", "View original"),
            single("workspace.shortcuts", "Show all shortcuts"),
        ],
    };
    let write = ShortcutSection {
        title: "Write".to_string(),
        rows: vec![
            single("mail.compose", "Compose"),
            single("mail.reply", "Reply"),
            single("mail.replyAll", "Reply all"),
            single("mail.replyList", "Reply to list"),
            single("mail.forward", "Forward"),
            single("compose.send", "Send"),
            single("compose.sendAndArchive", "Send and archive"),
            single("compose.sendLater", "Send later"),
            single("compose.popOut", "Pop out"),
            single("compose.attach", "Attach files"),
            single("app.settings", "Settings"),
        ],
    };
    let format = ShortcutSection {
        title: "Format".to_string(),
        rows: vec![
            single("editor.bold", "Bold"),
            single("editor.italic", "Italic"),
            single("editor.underline", "Underline"),
            single("editor.strikethrough", "Strikethrough"),
            single("editor.code", "Code"),
            single("editor.link", "Link"),
            single("editor.numberedList", "Numbered list"),
            single("editor.bulletedList", "Bulleted list"),
            single("editor.quote", "Quote"),
            single("editor.indent", "Increase indent"),
            single("editor.outdent", "Decrease indent"),
            single("editor.clearFormatting", "Remove formatting"),
            single("editor.pasteAsText", "Paste as text"),
        ],
    };
    let mut sections = vec![navigate, act, write, format];
    for section in &mut sections {
        section.rows.retain(|row| actions.contains_key(&row.action));
    }
    sections.retain(|section| !section.rows.is_empty());
    let curated = [
        "workspace.next", "mail.open", "workspace.search", "app.commandPalette",
        "workspace.toggleSidebar", "workspace.account1", "mail.togglePane",
        "mail.toggleFullView", "app.focusNext", "mail.goInbox", "mail.goStarred",
        "mail.goSent", "mail.goDrafts", "mail.goArchive",
        "mail.archive", "mail.move", "mail.star", "mail.toggleRead", "mail.delete",
        "mail.select", "app.undo", "mail.details", "mail.viewOriginal", "workspace.shortcuts",
        "mail.compose", "mail.reply", "mail.replyAll", "mail.replyList", "mail.forward",
        "compose.send", "compose.sendAndArchive", "compose.sendLater", "compose.popOut",
        "compose.attach", "app.settings",
        "editor.bold", "editor.italic", "editor.underline", "editor.strikethrough",
        "editor.code", "editor.link", "editor.numberedList", "editor.bulletedList",
        "editor.quote", "editor.indent", "editor.outdent", "editor.clearFormatting",
        "editor.pasteAsText",
    ];
    let mut extra: Vec<(&String, &serde_json::Value)> = actions
        .iter()
        .filter(|(id, _)| {
            !curated.contains(&id.as_str())
                && !crate::keyboard::ACTIONS.iter().any(|def| def.id == id.as_str())
        })
        .collect();
    extra.sort_by(|left, right| left.0.cmp(right.0));
    if !extra.is_empty() {
        let rows = extra
            .into_iter()
            .map(|(id, entry)| shortcut(id, id, &action_entry_hints(entry)))
            .collect();
        sections.push(ShortcutSection {
            title: "Other".to_string(),
            rows,
        });
    }
    if let Some(section) = problem_section(table, problems_json) {
        sections.push(section);
    }
    sections
}

fn sheet_section(id: &str, default: &'static str) -> &'static str {
    match id {
        "workspace.toggleSidebar"
        | "mail.togglePane"
        | "app.focusNext"
        | "app.focusPrevious"
        | "mail.toggleFullView" => "Navigate",
        "app.settings" | "mail.compose" => "Write",
        "app.quit" | "view.zoomIn" | "view.zoomOut" | "view.zoomReset" => "Act",
        "Navigate" => "Navigate",
        "Act" => "Act",
        "Write" => "Write",
        "Format" => "Format",
        _ if default == "Navigate" => "Navigate",
        _ if default == "Act" => "Act",
        _ if default == "Write" => "Write",
        _ if default == "Format" => "Format",
        _ => "Other",
    }
}

fn sheet_label(id: &str, default: &'static str) -> &'static str {
    match id {
        "mail.compose" => "Compose",
        "workspace.toggleSidebar" => "Expand or collapse the sidebar",
        "app.focusNext" => "Move focus: sidebar, list, reader, toast",
        "mail.details" => "Show message details",
        "workspace.shortcuts" => "Show all shortcuts",
        _ => default,
    }
}

fn action_entry_hints(entry: &serde_json::Value) -> String {
    if let Some(hints) = entry.get("hints").and_then(serde_json::Value::as_array) {
        let joined = hints
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        if !joined.is_empty() {
            return joined;
        }
    }
    entry
        .get("keys")
        .and_then(serde_json::Value::as_array)
        .map(|keys| {
            keys.iter()
                .filter_map(|key| {
                    key.get("hint")
                        .and_then(serde_json::Value::as_str)
                        .or_else(|| key.get("keys").and_then(serde_json::Value::as_str))
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

fn problem_section(
    table: &serde_json::Value,
    problems_json: &str,
) -> Option<ShortcutSection> {
    let problems = if problems_json.trim().is_empty() {
        table
            .get("problems")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default()
    } else {
        match serde_json::from_str::<serde_json::Value>(problems_json) {
            Ok(serde_json::Value::Array(list)) => list,
            _ => table
                .get("problems")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default(),
        }
    };
    if problems.is_empty() {
        return None;
    }
    Some(ShortcutSection {
        title: "Problems".to_string(),
        rows: problems.iter().map(problem_row).collect(),
    })
}

fn problem_row(problem: &serde_json::Value) -> ShortcutRow {
    let action = problem
        .get("action")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let aside = problem
        .get("aside")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let mut label = problem_action_label(action);
    if aside {
        label = format!("Set aside: {label}");
    }
    let reason = problem
        .get("reason")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let detail = problem_reason_text(reason, problem);
    if !detail.is_empty() {
        label = format!("{label}: {detail}");
    }
    ShortcutRow {
        action: if action.is_empty() {
            "problem".to_string()
        } else {
            action.to_string()
        },
        label,
        keys: value_key_text(problem),
    }
}

fn problem_action_label(action: &str) -> String {
    if action.is_empty() {
        return "Saved key".to_string();
    }
    match crate::keyboard::find_action(action) {
        Some(def) => sheet_label(def.id, def.label).to_string(),
        None => action.to_string(),
    }
}

fn problem_reason_text(reason: &str, problem: &serde_json::Value) -> String {
    match reason {
        "clash" => match problem.get("clash").filter(|clash| !clash.is_null()) {
            Some(clash) => {
                let other = problem_action_label(
                    clash
                        .get("action")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(""),
                );
                let keys = value_key_text(clash);
                if keys.is_empty() {
                    format!("clashes with {other}")
                } else {
                    format!("clashes with {other} ({keys})")
                }
            }
            None => "clashes with another action".to_string(),
        },
        "reserved" => "uses a reserved key (reserved)".to_string(),
        "system" => "uses a key the desktop takes (system)".to_string(),
        "duplicate_built_in" => "already a built-in key (duplicate_built_in)".to_string(),
        "duplicate" => "already a key of this action (duplicate)".to_string(),
        "invalid" => "not a valid key (invalid)".to_string(),
        "empty" | "too_long" | "no_key" | "unknown_key" | "unknown_modifier" | "too_many_chords" => {
            format!("not a valid key, invalid ({reason})")
        }
        "one_step_only" => "needs one press where this action works (one_step_only)".to_string(),
        "types_text" => "types text where this action works (types_text)".to_string(),
        "too_many" => "too many keys (too_many)".to_string(),
        "unknown_action" => "the action is unknown (unknown_action)".to_string(),
        "not_found" => "the key was not found (not_found)".to_string(),
        "unreadable" => "could not read this saved entry (unreadable)".to_string(),
        "saved_unreadable" => "could not read the saved keys (saved_unreadable)".to_string(),
        "saved_too_long" => "the saved keys are too long (saved_too_long)".to_string(),
        "" => String::new(),
        other => other.to_string(),
    }
}

fn value_key_text(value: &serde_json::Value) -> String {
    if let Some(presses) = value.get("presses").and_then(serde_json::Value::as_array) {
        let joined = presses
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        if !joined.is_empty() {
            return joined;
        }
    }
    value
        .get("keys")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn shortcut(action: &str, label: &str, keys: &str) -> ShortcutRow {
    ShortcutRow {
        action: action.to_string(),
        label: label.to_string(),
        keys: keys.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(
        id: &str,
        title: &str,
        section: &str,
        shortcut: &str,
        hint: &str,
        action: CommandAction,
        enabled: bool,
    ) -> Command {
        Command {
            id: id.into(),
            title: title.into(),
            section: section.into(),
            shortcut: shortcut.into(),
            hint: hint.into(),
            icon: "command".into(),
            action,
            enabled,
        }
    }

    fn fixture(commands: Vec<Command>) -> CommandsState {
        let mut state = CommandsState::new();
        state.set_commands(commands);
        state
    }

    fn ids(state: &CommandsState) -> Vec<&str> {
        state
            .visible_commands()
            .into_iter()
            .map(|c| c.id.as_str())
            .collect()
    }

    fn sheet_row(state: &CommandsState, action: &str) -> Option<(String, String)> {
        state.visible_section_rows().into_iter().find_map(|(_, rows)| {
            rows.into_iter()
                .find(|row| row.action == action)
                .map(|row| (row.label.clone(), row.keys.clone()))
        })
    }

    fn section_titles(state: &CommandsState) -> Vec<String> {
        state
            .visible_section_rows()
            .into_iter()
            .map(|(section, _)| section.title.clone())
            .collect()
    }

    #[test]
    fn empty_query_lists_enabled_commands_in_order() {
        let state = CommandsState::new();
        let visible = state.visible_commands();
        assert_eq!(visible.first().map(|c| c.id.as_str()), Some("reply"));
        assert!(visible.iter().any(|c| c.id == "folder:inbox"));
        assert_eq!((state.selected, state.query.text.as_str()), (0, ""));
        let groups = state.grouped_results();
        assert_eq!(
            groups.iter().map(|(t, _)| *t).collect::<Vec<_>>(),
            vec!["Actions", "Workspace", "Folders", "Appearance"]
        );
        assert_eq!(groups[0].1[0].1.id, "reply");
        assert_eq!(groups[2].1.len(), 5);
    }

    #[test]
    fn builtin_palette_matches_qml_commands_without_noop() {
        let state = CommandsState::new();
        for required in [
            "compose",
            "reply",
            "reply-all",
            "forward",
            "forward-attachment",
            "archive",
            "move",
            "mark-unread",
            "star",
            "all-from-sender",
            "save-pdf",
            "select",
            "select-unread",
            "select-all",
            "toggle-sidebar",
            "shortcuts",
            "app.settings",
            "app.quit",
            "folder:inbox",
            "folder:archive",
        ] {
            let command = state
                .commands
                .iter()
                .find(|command| command.id == required)
                .unwrap_or_else(|| panic!("missing builtin {required}"));
            assert!(command.enabled, "{required} is disabled");
            assert_ne!(command.action, CommandAction::Noop, "{required} is a noop");
            assert!(!command.icon.is_empty(), "{required} has no icon");
        }
        let reply = state
            .commands
            .iter()
            .find(|command| command.id == "reply")
            .unwrap();
        assert_eq!(reply.shortcut, "R");
        let mut unique = HashSet::new();
        for command in &state.commands {
            assert!(unique.insert(command.id.clone()), "duplicate id {}", command.id);
        }
    }

    #[test]
    fn query_matches_case_insensitively_across_fields() {
        let mut state = fixture(vec![
            cmd(
                "a",
                "Archive",
                "Mail",
                "E",
                "Move to archive",
                CommandAction::Compose,
                true,
            ),
            cmd(
                "b",
                "Settings",
                "App",
                "Ctrl+,",
                "Open theme preferences",
                CommandAction::Settings,
                true,
            ),
            cmd(
                "c",
                "Search mail",
                "Mail",
                "/",
                "Find in folders",
                CommandAction::FocusSearch,
                true,
            ),
        ]);
        for (query, expected) in [
            ("ARCHIVE", "a"),
            ("THEME", "b"),
            ("app", "b"),
            ("ctrl+,", "b"),
            ("/", "c"),
        ] {
            state.set_query(query);
            assert_eq!(ids(&state), vec![expected], "query {query}");
        }
    }

    #[test]
    fn builtin_queries_accept_plus_or_space_in_key_hints() {
        let mut state = CommandsState::new();
        for query in ["ctrl+,", "Ctrl ,"] {
            state.set_query(query);
            assert!(
                ids(&state).iter().any(|id| *id == "app.settings"),
                "query {query} did not find Settings: {:?}",
                ids(&state)
            );
        }
        state.set_query("shift+r");
        assert_eq!(ids(&state).first().copied(), Some("reply-all"));
    }

    #[test]
    fn ranking_prefers_title_prefix_then_word_boundary_then_hint() {
        let mut state = fixture(vec![
            cmd(
                "open-settings",
                "Open Settings",
                "App",
                "",
                "Preferences",
                CommandAction::Settings,
                true,
            ),
            cmd(
                "settings",
                "Settings",
                "App",
                "",
                "Preferences",
                CommandAction::Settings,
                true,
            ),
            cmd(
                "reset-theme",
                "Reset theme",
                "Appearance",
                "",
                "Open settings",
                CommandAction::CycleTheme,
                true,
            ),
        ]);
        state.set_query("settings");
        assert_eq!(
            ids(&state),
            vec!["settings", "open-settings", "reset-theme"]
        );
    }

    #[test]
    fn ranking_orders_every_match_tier_and_keeps_original_order_on_ties() {
        let mut state = fixture(vec![
            cmd("prefix", "Set status", "Z", "", "", CommandAction::Compose, true),
            cmd("word", "Open settings", "Z", "", "", CommandAction::Compose, true),
            cmd("substring", "Reset theme", "Z", "", "", CommandAction::Compose, true),
            cmd("section", "Other", "Settings", "", "", CommandAction::Compose, true),
            cmd("hint", "Other", "Z", "", "Open settings", CommandAction::Compose, true),
            cmd("shortcut", "Other", "Z", "Set", "", CommandAction::Compose, true),
            cmd("tie-a", "Set alpha", "Z", "", "", CommandAction::Compose, true),
            cmd("tie-b", "Set beta", "Z", "", "", CommandAction::Compose, true),
        ]);
        state.set_query("set");
        assert_eq!(
            ids(&state),
            vec![
                "prefix",
                "tie-a",
                "tie-b",
                "word",
                "substring",
                "section",
                "hint",
                "shortcut",
            ]
        );
    }

    #[test]
    fn move_selection_wraps_and_select_index_clamps() {
        let mut state = fixture(vec![
            cmd("a", "A", "S", "", "", CommandAction::Compose, true),
            cmd("b", "B", "S", "", "", CommandAction::Compose, true),
            cmd("c", "C", "S", "", "", CommandAction::Compose, true),
        ]);
        assert_eq!(state.results.len(), 3);
        for (delta, selected) in [(-1, 2), (1, 0), (5, 2)] {
            state.move_selection(delta);
            assert_eq!(state.selected, selected);
        }
        state.select_index(99);
        assert_eq!(state.selected, 2);
        state.select_index(0);
        assert_eq!(state.selected, 0);
    }

    #[test]
    fn refresh_resets_selection_when_results_shrink_or_empty() {
        let mut state = fixture(vec![
            cmd("a", "Alpha", "S", "", "", CommandAction::Compose, true),
            cmd("b", "Beta", "S", "", "", CommandAction::Compose, true),
            cmd("c", "Gamma", "S", "", "", CommandAction::Compose, true),
        ]);
        state.select_index(2);
        state.set_query("beta");
        assert_eq!((state.results.len(), state.selected), (1, 0));
        state.set_query("nothing matches");
        assert!(state.results.is_empty());
        state.move_selection(1);
        assert_eq!(state.selected, 0);
    }

    #[test]
    fn open_close_and_escape_state() {
        let mut state = CommandsState::new();
        state.open_palette();
        assert!(state.palette_open);
        assert_eq!(state.query.text, "");
        assert!(state.query.focused);
        state.on_palette_key(&Key::Down);
        assert_eq!(state.selected, 1);
        assert_eq!(state.on_palette_key(&Key::Escape), PaletteKey::Consumed);
        assert!(!state.palette_open);
        assert_eq!(state.on_palette_key(&Key::Escape), PaletteKey::Ignored);
        state.open_palette();
        state.open_shortcuts();
        assert!(state.sheet_open && !state.palette_open);
        assert_eq!(state.sheet_query.text, "");
        assert!(state.sheet_query.focused);
        assert!(state.on_sheet_key(&Key::Escape));
        assert!(!state.sheet_open && !state.on_sheet_key(&Key::Escape));
    }

    #[test]
    fn activation_returns_action_and_closes_palette() {
        let mut state = fixture(vec![
            cmd(
                "archive",
                "Archive",
                "Folders",
                "G,A",
                "Archived mail",
                CommandAction::OpenFolder("archive".into()),
                true,
            ),
            cmd(
                "settings",
                "Settings",
                "App",
                "Ctrl+,",
                "Open settings",
                CommandAction::Settings,
                true,
            ),
            cmd(
                "disabled",
                "Disabled action",
                "App",
                "",
                "",
                CommandAction::Quit,
                false,
            ),
        ]);
        state.open_palette();
        state.set_query("archive");
        assert_eq!(
            state.activate_selected(),
            Some(CommandAction::OpenFolder("archive".into()))
        );
        assert!(!state.palette_open);
        assert_eq!(state.activate_selected(), None);
        state.open_palette();
        state.set_query("disabled");
        assert!(state.results.is_empty());
        assert_eq!(state.activate_selected(), None);
        state.open_palette();
        assert_eq!(state.results.len(), 2);
        state.move_selection(1);
        assert_eq!(
            state.on_palette_key(&Key::Enter),
            PaletteKey::Activated(CommandAction::Settings)
        );
        assert!(!state.palette_open);
    }

    #[test]
    fn noop_commands_are_never_listed_or_activated() {
        let mut state = fixture(vec![
            cmd("noop", "Placeholder", "App", "", "", CommandAction::Noop, true),
            cmd("real", "Real action", "App", "", "", CommandAction::Settings, true),
        ]);
        assert_eq!(ids(&state), vec!["real"]);
        state.open_palette();
        state.select_index(0);
        assert_eq!(state.activate_selected(), Some(CommandAction::Settings));
    }

    #[test]
    fn folder_commands_replace_only_folders_and_add_commands_upserts() {
        let mut state = CommandsState::new();
        let folder = |id: &str, title: &str, target: &str| {
            Command {
                id: id.into(),
                title: title.into(),
                section: "Folders".into(),
                shortcut: String::new(),
                hint: "Work".into(),
                icon: "folder".into(),
                action: CommandAction::OpenFolder(target.into()),
                enabled: true,
            }
        };
        state.set_folder_commands(vec![
            folder("folder:1:inbox:", "Inbox", "1:inbox:"),
            folder("folder:2:inbox:", "Inbox", "2:inbox:"),
        ]);
        assert!(state.commands.iter().any(|command| command.id == "compose"));
        assert!(!state.commands.iter().any(|command| command.id == "folder:inbox"));
        assert!(state.commands.iter().any(|command| command.id == "folder:1:inbox:"));
        assert!(state.commands.iter().any(|command| command.id == "folder:2:inbox:"));
        let groups = state.grouped_results();
        assert_eq!(
            groups.iter().map(|(title, _)| *title).collect::<Vec<_>>(),
            vec!["Actions", "Workspace", "Folders", "Appearance"]
        );

        state.add_commands(vec![
            folder("folder:3:archive:", "Archive", "3:archive:"),
            cmd(
                "compose",
                "Write a message",
                "Workspace",
                "",
                "",
                CommandAction::Compose,
                true,
            ),
        ]);
        let compose: Vec<_> = state
            .commands
            .iter()
            .filter(|command| command.id == "compose")
            .collect();
        assert_eq!(compose.len(), 1);
        assert_eq!(compose[0].title, "Write a message");
        assert!(state.commands.iter().any(|command| command.id == "folder:3:archive:"));
    }

    #[test]
    fn shortcut_sheet_uses_default_keymap_when_not_set() {
        let state = CommandsState::new();
        assert_eq!(
            section_titles(&state),
            vec!["Navigate", "Act", "Write", "Format"]
        );
        let expected: HashSet<&str> = [
            "workspace.next", "mail.open", "workspace.search", "app.commandPalette",
            "workspace.toggleSidebar", "workspace.account1", "mail.togglePane",
            "mail.toggleFullView", "app.focusNext", "mail.goInbox", "mail.goStarred",
            "mail.goSent", "mail.goDrafts", "mail.goArchive",
            "mail.archive", "mail.move", "mail.star", "mail.toggleRead", "mail.delete",
            "mail.select", "app.undo", "mail.details", "mail.viewOriginal", "workspace.shortcuts",
            "mail.compose", "mail.reply", "mail.replyAll", "mail.replyList", "mail.forward",
            "compose.send", "compose.sendAndArchive", "compose.sendLater", "compose.popOut",
            "compose.attach", "app.settings",
            "editor.bold", "editor.italic", "editor.underline", "editor.strikethrough",
            "editor.code", "editor.link", "editor.numberedList", "editor.bulletedList",
            "editor.quote", "editor.indent", "editor.outdent", "editor.clearFormatting",
            "editor.pasteAsText",
        ]
        .into_iter()
        .collect();
        let actual: HashSet<&str> = state
            .visible_section_rows()
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .map(|row| row.action.as_str())
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(
            sheet_row(&state, "editor.bold"),
            Some(("Bold".to_string(), "Ctrl B".to_string()))
        );
        assert_eq!(
            sheet_row(&state, "mail.delete"),
            Some(("Delete".to_string(), "# Delete".to_string()))
        );
        assert_eq!(
            sheet_row(&state, "mail.compose"),
            Some(("Compose".to_string(), "C".to_string()))
        );
        assert_eq!(
            sheet_row(&state, "workspace.account1"),
            Some(("Go to account 1-9".to_string(), "G 1-9".to_string()))
        );
        assert_eq!(
            sheet_row(&state, "workspace.shortcuts"),
            Some(("Show all shortcuts".to_string(), "?".to_string()))
        );
        let all_rows: Vec<_> = state
            .visible_section_rows()
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect();
        assert!(all_rows.iter().all(|row| !row.keys.is_empty()));
    }

    #[test]
    fn shortcut_sheet_shows_all_sections_and_filters_rows() {
        let mut state = CommandsState::new();
        assert_eq!(
            section_titles(&state),
            vec!["Navigate", "Act", "Write", "Format"]
        );
        state.set_sheet_query("bold");
        let filtered = state.visible_section_rows();
        assert_eq!(
            (
                filtered.len(),
                filtered[0].0.title.as_str(),
                filtered[0].1.len()
            ),
            (1, "Format", 1)
        );
        assert_eq!(
            (
                filtered[0].1[0].label.as_str(),
                filtered[0].1[0].keys.as_str()
            ),
            ("Bold", "Ctrl B")
        );
        state.set_sheet_query("ctrl+b");
        let alternate = state.visible_section_rows();
        assert_eq!(alternate.len(), 1);
        assert_eq!(alternate[0].1[0].action, "editor.bold");
        state.set_sheet_query("ctrl+shift+l");
        let shared = state.visible_section_rows();
        assert_eq!((shared.len(), shared[0].0.title.as_str()), (1, "Write"));
        let labels: Vec<&str> = shared[0].1.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, vec!["Reply to list", "Send later"]);
        state.set_sheet_query("mail.archive");
        let by_action = state.visible_section_rows();
        assert_eq!(
            (
                by_action[0].0.title.as_str(),
                by_action[0].1[0].label.as_str()
            ),
            ("Act", "Archive")
        );
        state.set_sheet_query("Format");
        let by_section = state.visible_section_rows();
        assert_eq!(
            (
                by_section.len(),
                by_section[0].0.title.as_str(),
                by_section[0].1.len()
            ),
            (1, "Format", 13)
        );
        state.set_sheet_query("zzzz");
        assert!(state.visible_section_rows().is_empty());
    }

    #[test]
    fn shortcut_sheet_follows_live_keymap_and_owns_keys() {
        let mut map = mailbox_keymap::Keymap::new();
        map.add("mail.archive", "Y", false).unwrap();
        let mut state = CommandsState::new();
        state.set_keymap(
            &mailbox_keymap::table_json(&map),
            &mailbox_keymap::problems_json(map.problems()),
        );
        assert_eq!(
            sheet_row(&state, "mail.archive"),
            Some(("Archive".to_string(), "E Y".to_string()))
        );
        assert_eq!(
            sheet_row(&state, "mail.delete"),
            Some(("Delete".to_string(), "# Delete".to_string()))
        );

        let superhuman = mailbox_keymap::Keymap::load("superhuman", "");
        state.set_keymap(
            &mailbox_keymap::table_json(&superhuman),
            &mailbox_keymap::problems_json(superhuman.problems()),
        );
        assert_eq!(
            sheet_row(&state, "compose.popOut"),
            Some(("Pop out".to_string(), "Ctrl Shift P".to_string()))
        );
    }

    #[test]
    fn shortcut_sheet_lists_problems_and_filters_them() {
        let map = mailbox_keymap::Keymap::load(
            "",
            r#"[{"action":"mail.star","keys":"G"},{"action":"mail.star","keys":"Ctrl+Nope"}]"#,
        );
        let mut state = CommandsState::new();
        state.set_keymap(
            &mailbox_keymap::table_json(&map),
            &mailbox_keymap::problems_json(map.problems()),
        );
        assert_eq!(
            section_titles(&state),
            vec!["Navigate", "Act", "Write", "Format", "Problems"]
        );
        let problems = state
            .visible_section_rows()
            .into_iter()
            .find(|(section, _)| section.title == "Problems")
            .map(|(_, rows)| rows)
            .unwrap();
        assert_eq!(problems.len(), 2);
        assert_eq!(problems[0].action, "mail.star");
        assert_eq!(problems[0].keys, "G");
        assert!(problems[0].label.contains("clashes"));
        assert!(problems[0].label.contains("Go to mail"));
        assert_eq!(problems[1].action, "mail.star");
        assert_eq!(problems[1].keys, "Ctrl+Nope");
        assert!(problems[1].label.contains("invalid"));

        state.set_sheet_query("clashes");
        let clash_rows = state.visible_section_rows();
        assert_eq!(clash_rows.len(), 1);
        assert_eq!(clash_rows[0].0.title, "Problems");
        assert_eq!(clash_rows[0].1.len(), 1);
        assert_eq!(clash_rows[0].1[0].keys, "G");

        state.set_sheet_query("invalid");
        let invalid_rows = state.visible_section_rows();
        assert_eq!(invalid_rows.len(), 1);
        assert_eq!(invalid_rows[0].1[0].keys, "Ctrl+Nope");

        state.set_sheet_query("Problems");
        let all_problems = state.visible_section_rows();
        assert_eq!(all_problems.len(), 1);
        assert_eq!(all_problems[0].1.len(), 2);
    }

    #[test]
    fn set_keymap_parses_table_shape_and_updates_palette_hints() {
        let mut state = CommandsState::new();
        let table = r#"{
            "actions": {
                "mail.archive": {
                    "hints": ["X"],
                    "keys": [{"keys": "X", "hint": "X", "sequences": ["X"], "presses": ["X"], "builtIn": false}],
                    "scopes": ["Mail"],
                    "steps": false
                },
                "future.action": {
                    "hints": ["Ctrl Shift F"],
                    "keys": [],
                    "scopes": ["App"],
                    "steps": false
                }
            },
            "problems": [],
            "preset": "mailbox",
            "presets": []
        }"#;
        state.set_keymap(table, "[]");
        assert_eq!(
            sheet_row(&state, "mail.archive"),
            Some(("Archive".to_string(), "X".to_string()))
        );
        assert_eq!(
            sheet_row(&state, "future.action"),
            Some(("future.action".to_string(), "Ctrl Shift F".to_string()))
        );
        assert_eq!(section_titles(&state), vec!["Act", "Other"]);
        let archive = state
            .commands
            .iter()
            .find(|command| command.id == "archive")
            .unwrap();
        assert_eq!(archive.shortcut, "X");
    }

    #[test]
    fn set_keymap_keeps_last_sheet_for_malformed_json() {
        let mut state = CommandsState::new();
        let before = state.sheet_sections.len();
        state.set_keymap("not json", "");
        state.set_keymap(r#"{"actions": 4}"#, "");
        assert_eq!(state.sheet_sections.len(), before);
        assert_eq!(
            sheet_row(&state, "editor.bold"),
            Some(("Bold".to_string(), "Ctrl B".to_string()))
        );
    }
}
