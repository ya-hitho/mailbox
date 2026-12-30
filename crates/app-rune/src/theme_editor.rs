//! Theme editor screen for the Phase 5 Rune app.
//!
//! The module owns a deterministic theme list (Mailbox, Desktop, personal demo themes and
//! stock themes), the editable draft, import and export decisions, delete/undo state and a
//! token-driven Rune view with a live sample-mail preview. Palette generation and audits use
//! `mailbox_tokens::theme` and `mailbox_tokens::audit`; the UI uses `mailbox_ui_rune`. No Qt or
//! QML code is involved.
//!
//! # Integration steps
//!
//! 1. Add `mod theme_editor;` to `crates/app-rune/src/main.rs`.
//! 2. Add `pub theme_editor: theme_editor::ThemeEditorState` to the shell `State` and
//!    initialise it with `theme_editor::ThemeEditorState::demo()`.
//! 3. Implement [`ThemeEditorHost`] for `State`: return that field from `theme_editor` and
//!    `theme_editor_mut`, and in `theme_editor_applied` apply a saved active theme id through
//!    the shell palette path when `outcome` is `Saved { used: true, .. }` or
//!    `Imported { used: true, .. }`.
//! 4. Render with `theme_editor::view(state, ThemeEditorContext::new(state.palette(),
//!    state.text_scale).with_system_dark(state.palette().dark()))` and `.with_loading(true)`
//!    while a slow theme list loads.
//! 5. To pass a chosen theme file, call
//!    `state.theme_editor_mut().apply(ThemeEditorAction::ImportSetFile { name, text })`.
//!    The module never reads the filesystem itself.
//!
//! Sample mail and all demo themes use example addresses. The state is deterministic; every
//! decision is covered by the pure tests in `theme_editor/tests.rs`.

mod view;
#[cfg(test)]
mod tests;

pub use view::{panel_view, view};

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mailbox_tokens::audit::{self, AAA, GROUNDS};
use mailbox_tokens::color::{contrast, Oklch};
use mailbox_tokens::stock;
use mailbox_tokens::system::Scheme;
use mailbox_tokens::theme::{self, Seed, Theme};
use mailbox_tokens::Tokens;
use mailbox_app_core::theme_store;
use mailbox_ui_rune::{Layout, Palette};
use rune::{Color, TextEdit};

/// The theme id of the built-in Mailbox palette.
pub const THEME_ID_MAILBOX: &str = "mailbox";
/// The theme id of the desktop-derived palette.
pub const THEME_ID_DESKTOP: &str = "desktop";
/// The time a deleted theme stays available for Undo.
pub const UNDO_WINDOW_MS: u64 = 8_000;
/// Every source format the import parser reads.
pub const IMPORT_SOURCES: [&str; 8] = [
    "Mailbox", "KDE", "qt6ct", "base16", "base24", "pywal", "matugen", "GTK 4",
];
/// The supported import sources as one sentence fragment.
pub const IMPORT_SOURCES_TEXT: &str =
    "Mailbox, KDE, qt6ct, base16, base24, pywal, matugen and GTK 4";
/// Single-color groups in display order after the failing rows.
pub const TOKEN_GROUPS: [(&str, &str); 3] =
    [("text", "Text"), ("accent", "Accent"), ("surfaces", "Surfaces")];

const DEFAULT_ACCENT: (f64, f64, f64) = (0.6653, 0.1809, 280.0);

/// Tokens listed in the single-color editor, with their readable names.
pub const LISTED_TOKENS: [(&str, &str); 9] = [
    ("fg", "Text"),
    ("fg-muted", "Secondary text"),
    ("fg-subtle", "Subtle text"),
    ("fg-disabled", "Disabled text"),
    ("accent", "Accent text"),
    ("accent-solid", "Accent fill"),
    ("highlight", "Search highlight"),
    ("canvas", "Window background"),
    ("surface", "Panel background"),
];

/// The quick accent hues in the same order as the QML editor.
pub const QUICK_HUES: [f32; 8] = [280.0, 245.0, 195.0, 152.0, 95.0, 55.0, 25.0, 350.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeVersion {
    Dark,
    Light,
}

impl ThemeVersion {
    pub const ALL: [ThemeVersion; 2] = [Self::Dark, Self::Light];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub const fn scheme(self) -> Scheme {
        match self {
            Self::Dark => Scheme::Dark,
            Self::Light => Scheme::Light,
        }
    }
}

/// Which palette the live preview shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewMode {
    Dark,
    Light,
    System,
}

impl PreviewMode {
    pub const ALL: [PreviewMode; 3] = [Self::Dark, Self::Light, Self::System];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::System => "system",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        }
    }

    pub const fn resolve(self, system_dark: bool) -> ThemeVersion {
        match self {
            Self::Dark => ThemeVersion::Dark,
            Self::Light => ThemeVersion::Light,
            Self::System => {
                if system_dark {
                    ThemeVersion::Dark
                } else {
                    ThemeVersion::Light
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Builtin,
    Stock,
    Custom,
}

impl ThemeKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Builtin => "Built-in",
            Self::Stock => "Stock",
            Self::Custom => "Personal",
        }
    }

    pub const fn editable(self) -> bool {
        matches!(self, Self::Custom)
    }

    pub const fn deletable(self) -> bool {
        matches!(self, Self::Custom)
    }

    pub const fn exportable(self) -> bool {
        !matches!(self, Self::Builtin)
    }
}

/// The editable parts of one version's seed.
#[derive(Clone, Debug, PartialEq)]
pub struct SeedState {
    pub accent_l: f32,
    pub accent_c: f32,
    pub accent_h: f32,
    pub neutral_ground: Option<f32>,
    pub tint: f32,
    pub tint_hue: f32,
    pub same_hue: bool,
    pub tokens: BTreeMap<String, String>,
}

impl SeedState {
    pub fn from_seed(seed: &Seed) -> Self {
        let (l, c, h) = seed
            .accent
            .map(|accent| (accent.l, accent.c, accent.h))
            .unwrap_or(DEFAULT_ACCENT);
        let neutral = seed.neutral;
        Self {
            accent_l: l as f32,
            accent_c: c as f32,
            accent_h: h as f32,
            neutral_ground: neutral.map(|n| n.l as f32),
            tint: neutral.map(|n| n.c as f32).unwrap_or(0.0),
            tint_hue: neutral.map(|n| n.h as f32).unwrap_or(h as f32),
            same_hue: neutral.is_none_or(|n| {
                n.c <= 0.003 || ((n.h - h + 540.0) % 360.0 - 180.0).abs() < 1.0
            }),
            tokens: seed.tokens.clone(),
        }
    }

    pub fn to_seed(&self) -> Seed {
        let accent = Oklch::new(
            self.accent_l as f64,
            self.accent_c as f64,
            self.accent_h as f64,
        );
        let neutral = if self.tint > 0.0 || self.neutral_ground.is_some() {
            let hue = if self.same_hue {
                self.accent_h
            } else {
                self.tint_hue
            };
            Some(Oklch::new(
                self.neutral_ground.unwrap_or(0.5) as f64,
                self.tint as f64,
                hue as f64,
            ))
        } else {
            None
        };
        Seed {
            accent: Some(accent),
            neutral,
            code: None,
            tokens: self.tokens.clone(),
        }
    }

    pub fn for_version(version: ThemeVersion) -> Self {
        let (accent_l, accent_c) = match version {
            ThemeVersion::Dark => (0.78, 0.12),
            ThemeVersion::Light => (0.46, 0.13),
        };
        Self {
            accent_l,
            accent_c,
            accent_h: 280.0,
            neutral_ground: None,
            tint: 0.0,
            tint_hue: 280.0,
            same_hue: true,
            tokens: BTreeMap::new(),
        }
    }
}

/// The draft colors and audit result of one version after the engine made it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemeEvaluation {
    pub colors: BTreeMap<String, String>,
    pub fails: Vec<String>,
}

impl ThemeEvaluation {
    pub fn passes_aaa(&self) -> bool {
        self.fails.is_empty()
    }

    pub fn color(&self, token: &str) -> Option<&str> {
        self.colors.get(token).map(String::as_str)
    }
}

/// One theme card in the picker.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    pub origin: String,
    pub dark_seed: SeedState,
    pub light_seed: SeedState,
    pub dark_eval: ThemeEvaluation,
    pub light_eval: ThemeEvaluation,
}

impl ThemeEntry {
    pub fn seed(&self, version: ThemeVersion) -> &SeedState {
        match version {
            ThemeVersion::Dark => &self.dark_seed,
            ThemeVersion::Light => &self.light_seed,
        }
    }

    pub fn eval(&self, version: ThemeVersion) -> &ThemeEvaluation {
        match version {
            ThemeVersion::Dark => &self.dark_eval,
            ThemeVersion::Light => &self.light_eval,
        }
    }

    pub fn failing_versions(&self) -> Vec<ThemeVersion> {
        failing_versions(&self.dark_eval, &self.light_eval)
    }

    pub fn passes_aaa(&self) -> bool {
        self.dark_eval.passes_aaa() && self.light_eval.passes_aaa()
    }
}

/// The whole editable draft of the selected theme.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDraft {
    pub name: String,
    pub dark: SeedState,
    pub light: SeedState,
}

impl ThemeDraft {
    pub fn from_entry(entry: &ThemeEntry) -> Self {
        Self {
            name: entry.name.clone(),
            dark: entry.dark_seed.clone(),
            light: entry.light_seed.clone(),
        }
    }

    pub fn blank() -> Self {
        Self {
            name: "Untitled theme".to_owned(),
            dark: SeedState::for_version(ThemeVersion::Dark),
            light: SeedState::for_version(ThemeVersion::Light),
        }
    }

    pub fn seed(&self, version: ThemeVersion) -> &SeedState {
        match version {
            ThemeVersion::Dark => &self.dark,
            ThemeVersion::Light => &self.light,
        }
    }

    pub fn seed_mut(&mut self, version: ThemeVersion) -> &mut SeedState {
        match version {
            ThemeVersion::Dark => &mut self.dark,
            ThemeVersion::Light => &mut self.light,
        }
    }

    pub fn matches_entry(&self, entry: &ThemeEntry) -> bool {
        self.name == entry.name
            && self.dark == entry.dark_seed
            && self.light == entry.light_seed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportSource {
    Text,
    File,
}

impl ImportSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Text => "Pasted text",
            Self::File => "Theme file",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportPreview {
    pub name: String,
    pub kind: String,
    pub source_colors: Vec<String>,
    pub dark_only: bool,
    pub light_only: bool,
    pub dark_seed: SeedState,
    pub light_seed: SeedState,
    pub dark_eval: ThemeEvaluation,
    pub light_eval: ThemeEvaluation,
}

impl ImportPreview {
    pub fn fails(&self) -> Vec<ThemeVersion> {
        failing_versions(&self.dark_eval, &self.light_eval)
    }

    pub fn below(&self) -> bool {
        !self.fails().is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportState {
    pub source: ImportSource,
    pub file_name: String,
    pub ready: bool,
    pub preview: Option<ImportPreview>,
    pub error: Option<String>,
    pub name: String,
    pub existing_id: Option<String>,
    pub existing_name: Option<String>,
}

impl Default for ImportState {
    fn default() -> Self {
        Self {
            source: ImportSource::Text,
            file_name: String::new(),
            ready: false,
            preview: None,
            error: None,
            name: String::new(),
            existing_id: None,
            existing_name: None,
        }
    }
}

/// Labels and target values for the import confirmation buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportDecision {
    pub below: bool,
    pub existing_id: Option<String>,
    pub primary_label: String,
    pub primary_replace: bool,
    pub primary_use: bool,
    pub secondary_label: Option<String>,
    pub secondary_replace: bool,
    pub secondary_use: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeletedTheme {
    pub entry: ThemeEntry,
    pub index: usize,
    pub was_active: bool,
    pub was_active_light: bool,
    pub remaining_ms: u64,
}

impl DeletedTheme {
    pub fn expired(&self) -> bool {
        self.remaining_ms == 0
    }

    pub fn remaining_seconds(&self) -> u64 {
        self.remaining_ms.div_ceil(1000)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeStatusKind {
    Idle,
    Saving,
    Saved,
    Info,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeStatus {
    pub kind: ThemeStatusKind,
    pub message: String,
}

impl ThemeStatus {
    pub fn idle() -> Self {
        Self {
            kind: ThemeStatusKind::Idle,
            message: String::new(),
        }
    }

    pub fn saving() -> Self {
        Self {
            kind: ThemeStatusKind::Saving,
            message: "Saving theme".to_owned(),
        }
    }

    pub fn saved(message: impl Into<String>) -> Self {
        Self {
            kind: ThemeStatusKind::Saved,
            message: message.into(),
        }
    }

    pub fn info(message: impl Into<String>) -> Self {
        Self {
            kind: ThemeStatusKind::Info,
            message: message.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            kind: ThemeStatusKind::Error,
            message: message.into(),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.kind != ThemeStatusKind::Idle
    }
}

/// Every action the Theme Editor screen can dispatch.
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeEditorAction {
    SelectTheme(String),
    SetPreviewMode(PreviewMode),
    SetVersion(ThemeVersion),
    NewTheme,
    DuplicateSelected,
    ApplyName,
    SetName(String),
    ApplyAccent,
    SetAccentInput(String),
    SetQuickHue(f32),
    StepAccentHue(f32),
    StepAccentChroma(f32),
    StepAccentLightness(f32),
    ToggleSameHue,
    StepTint(f32),
    SetTintHue(f32),
    StepTintHue(f32),
    StepTokenLightness { token: String, delta: f32 },
    SetTokenColor { token: String, value: String },
    ResetToken(String),
    FixColors,
    Save { use_theme: bool },
    CancelEdit,
    ActivateTheme(String),
    SetLightTheme(String),
    OpenThemeMenu(String),
    CloseThemeMenu,
    CopyAsText(String),
    ExportTheme(String),
    DeleteTheme(String),
    DeleteSelected,
    UndoDelete,
    TickUndo(u64),
    ExportSelected,
    InspectImport,
    ImportSetFile { name: String, text: String },
    ConfirmImport { replace: bool, use_theme: bool },
    DismissStatus,
}

/// What [`ThemeEditorState::apply`] did, for the view and the host hook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeEditorOutcome {
    Unchanged,
    Selected(String),
    Created(String),
    Edited,
    Fixed,
    Saved { id: String, used: bool },
    Reverted,
    Activated(String),
    LightThemeSet(String),
    MenuOpened(String),
    Closed,
    Copied(String),
    Deleted { id: String, was_active: bool },
    Undone(String),
    Imported { id: String, used: bool, replaced: bool },
    Exported(String),
    Dismissed,
    Info(String),
    Error(String),
}

/// Host state that embeds [`ThemeEditorState`] and receives applied outcomes.
pub trait ThemeEditorHost {
    fn theme_editor(&self) -> &ThemeEditorState;
    fn theme_editor_mut(&mut self) -> &mut ThemeEditorState;
    fn theme_editor_applied(&mut self, _outcome: ThemeEditorOutcome) {}
}

impl ThemeEditorHost for ThemeEditorState {
    fn theme_editor(&self) -> &ThemeEditorState {
        self
    }

    fn theme_editor_mut(&mut self) -> &mut ThemeEditorState {
        self
    }
}

/// Render context for the Theme Editor screen.
#[derive(Clone, Copy)]
pub struct ThemeEditorContext<'a> {
    pub palette: &'a Palette,
    pub text_scale: f32,
    pub layout: Layout,
    pub system_dark: bool,
    pub loading: bool,
}

impl<'a> ThemeEditorContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale: effective_text_scale(text_scale),
            layout: palette.layout(),
            system_dark: true,
            loading: false,
        }
    }

    pub fn with_system_dark(mut self, system_dark: bool) -> Self {
        self.system_dark = system_dark;
        self
    }

    pub fn with_loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
}

pub fn effective_text_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// All state held by the Theme Editor screen.
pub struct ThemeEditorState {
    tokens: &'static Tokens,
    pub entries: ThemeEntries,
    pub selected_id: String,
    pub active_id: String,
    /// An optional other theme for light mode; empty means the active theme serves both.
    pub active_id_light: String,
    pub desktop_found: bool,
    /// The profile home in a real run; `None` in demo and tests (no theme files).
    pub home: Option<PathBuf>,
    pub menu_for: Option<String>,
    pub copied_text: Option<String>,
    pub preview_mode: PreviewMode,
    pub version: ThemeVersion,
    pub draft: ThemeDraft,
    pub draft_dark: ThemeEvaluation,
    pub draft_light: ThemeEvaluation,
    pub dirty: bool,
    pub validation_error: Option<String>,
    pub import: ImportState,
    pub deleted: Option<DeletedTheme>,
    pub status: ThemeStatus,
    pub fixed_note: bool,
    pub single_colors_open: bool,
    pub export_text: Option<String>,
    name_input: TextEdit,
    accent_input: TextEdit,
    import_input: TextEdit,
    next_custom: u32,
}

/// One theme entry before its palettes and contrast audit are built.
#[derive(Clone, Debug)]
pub(crate) struct ThemeEntrySpec {
    id: String,
    name: String,
    kind: ThemeKind,
    origin: String,
    dark_seed: SeedState,
    light_seed: SeedState,
    builtin: bool,
}

impl ThemeEntrySpec {
    fn new(
        id: &str,
        name: &str,
        kind: ThemeKind,
        origin: &str,
        dark_seed: SeedState,
        light_seed: SeedState,
    ) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            kind,
            origin: origin.to_owned(),
            dark_seed,
            light_seed,
            builtin: false,
        }
    }

    fn builtin(id: &str, name: &str, origin: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: ThemeKind::Builtin,
            origin: origin.to_owned(),
            dark_seed: SeedState::for_version(ThemeVersion::Dark),
            light_seed: SeedState::for_version(ThemeVersion::Light),
            builtin: true,
        }
    }

    fn eval_scheme(&self, tokens: &Tokens, scheme: Scheme) -> ThemeEvaluation {
        if self.builtin {
            let theme = match scheme {
                Scheme::Dark => "dark",
                Scheme::Light => "light",
            };
            ThemeEvaluation {
                colors: tokens.colors(theme).unwrap_or_default(),
                fails: Vec::new(),
            }
        } else {
            let seed = match scheme {
                Scheme::Dark => &self.dark_seed,
                Scheme::Light => &self.light_seed,
            };
            evaluate(tokens, scheme, seed)
        }
    }

    fn evaluate(&self, tokens: &Tokens) -> ThemeEntry {
        let dark_eval = self.eval_scheme(tokens, Scheme::Dark);
        let light_eval = self.eval_scheme(tokens, Scheme::Light);
        ThemeEntry {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            origin: self.origin.clone(),
            dark_seed: self.dark_seed.clone(),
            light_seed: self.light_seed.clone(),
            dark_eval,
            light_eval,
        }
    }
}

/// The theme list: loaded seeds stay cheap until the theme screen or an active palette needs
/// the evaluated colors and contrast audit.
pub struct ThemeEntries {
    tokens: &'static Tokens,
    specs: Vec<ThemeEntrySpec>,
    evaluated: OnceLock<Vec<ThemeEntry>>,
}

impl ThemeEntries {
    fn new(tokens: &'static Tokens, specs: Vec<ThemeEntrySpec>) -> Self {
        Self {
            tokens,
            specs,
            evaluated: OnceLock::new(),
        }
    }

    fn spec(&self, id: &str) -> Option<&ThemeEntrySpec> {
        self.specs.iter().find(|spec| spec.id == id)
    }

    #[cfg(test)]
    fn is_materialized(&self) -> bool {
        self.evaluated.get().is_some()
    }

    fn evaluation(&self, id: &str, scheme: Scheme) -> Option<ThemeEvaluation> {
        if let Some(entries) = self.evaluated.get() {
            let entry = entries.iter().find(|entry| entry.id == id)?;
            let version = match scheme {
                Scheme::Dark => ThemeVersion::Dark,
                Scheme::Light => ThemeVersion::Light,
            };
            return Some(entry.eval(version).clone());
        }
        self.spec(id)
            .map(|spec| spec.eval_scheme(self.tokens, scheme))
    }

    fn materialize(&self) -> &Vec<ThemeEntry> {
        self.evaluated.get_or_init(|| {
            self.specs
                .iter()
                .map(|spec| spec.evaluate(self.tokens))
                .collect()
        })
    }

    fn materialize_mut(&mut self) -> &mut Vec<ThemeEntry> {
        if self.evaluated.get().is_none() {
            let entries = self
                .specs
                .iter()
                .map(|spec| spec.evaluate(self.tokens))
                .collect();
            let _ = self.evaluated.set(entries);
        }
        self.evaluated.get_mut().expect("theme entries initialized")
    }

    pub fn is_empty(&self) -> bool {
        match self.evaluated.get() {
            Some(entries) => entries.is_empty(),
            None => self.specs.is_empty(),
        }
    }

    pub fn len(&self) -> usize {
        match self.evaluated.get() {
            Some(entries) => entries.len(),
            None => self.specs.len(),
        }
    }
}

impl Deref for ThemeEntries {
    type Target = Vec<ThemeEntry>;

    fn deref(&self) -> &Self::Target {
        self.materialize()
    }
}

impl DerefMut for ThemeEntries {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.materialize_mut()
    }
}

/// The seeds evaluated on the background thread once the first frame is on its way.
pub(crate) struct ThemePreload {
    tokens: &'static Tokens,
    specs: Vec<ThemeEntrySpec>,
}

impl ThemePreload {
    pub(crate) fn evaluate(self) -> Vec<ThemeEntry> {
        self.specs
            .iter()
            .map(|spec| spec.evaluate(self.tokens))
            .collect()
    }
}

impl ThemeEntries {
    /// Work for the background preload, or `None` when the entries are already evaluated.
    pub(crate) fn take_preload(&self) -> Option<ThemePreload> {
        if self.evaluated.get().is_some() || self.specs.is_empty() {
            return None;
        }
        Some(ThemePreload {
            tokens: self.tokens,
            specs: self.specs.clone(),
        })
    }

    /// Installs background-evaluated entries unless the UI already materialized them.
    pub(crate) fn install_preloaded(&mut self, entries: Vec<ThemeEntry>) {
        if self.evaluated.get().is_none() {
            let _ = self.evaluated.set(entries);
        }
    }
}

fn bundled_tokens() -> &'static Tokens {
    static TOKENS: OnceLock<Tokens> = OnceLock::new();
    TOKENS.get_or_init(mailbox_tokens::bundled)
}

/// Version of the disk cache of evaluated active palettes. Bump it when the theme engine or
/// the bundled tokens change what one seed produces.
const THEME_PALETTE_CACHE_VERSION: u64 = 1;

fn palette_cache_path(home: &Path) -> PathBuf {
    home.join("cache").join("theme-palette.json")
}

fn palette_cache_key(spec: &ThemeEntrySpec, scheme: Scheme) -> String {
    let (version, state) = match scheme {
        Scheme::Dark => ("dark", &spec.dark_seed),
        Scheme::Light => ("light", &spec.light_seed),
    };
    let neutral = state
        .neutral_ground
        .map_or_else(|| "none".to_owned(), |l| format!("{l:.7}"));
    let mut key = format!(
        "v{}|{}|{}|{:.7}|{:.7}|{:.7}|{}|{:.7}|{:.7}|{}|",
        THEME_PALETTE_CACHE_VERSION,
        spec.id,
        version,
        state.accent_l,
        state.accent_c,
        state.accent_h,
        neutral,
        state.tint,
        state.tint_hue,
        state.same_hue,
    );
    for (name, value) in &state.tokens {
        key.push_str(name);
        key.push('=');
        key.push_str(value);
        key.push(';');
    }
    key
}

fn read_palette_cache(home: &Path, key: &str) -> Option<ThemeEvaluation> {
    let text = std::fs::read_to_string(palette_cache_path(home)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if value.get("version").and_then(serde_json::Value::as_u64)
        != Some(THEME_PALETTE_CACHE_VERSION)
    {
        return None;
    }
    let entry = value.get("entries")?.get(key)?;
    let mut colors = BTreeMap::new();
    for (name, color) in entry.get("colors")?.as_object()? {
        colors.insert(name.clone(), color.as_str()?.to_owned());
    }
    let fails = entry
        .get("fails")?
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect();
    Some(ThemeEvaluation { colors, fails })
}

fn write_palette_cache(home: &Path, key: &str, eval: &ThemeEvaluation) {
    let path = palette_cache_path(home);
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let mut entries = serde_json::Map::new();
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        && value.get("version").and_then(serde_json::Value::as_u64)
            == Some(THEME_PALETTE_CACHE_VERSION)
        && let Some(existing) = value.get("entries").and_then(serde_json::Value::as_object)
    {
        entries = existing.clone();
    }
    if entries.len() >= 8 {
        entries.clear();
    }
    let colors: serde_json::Map<String, serde_json::Value> = eval
        .colors
        .iter()
        .map(|(name, value)| {
            (
                name.clone(),
                serde_json::Value::String(value.clone()),
            )
        })
        .collect();
    let fails: Vec<serde_json::Value> = eval
        .fails
        .iter()
        .map(|line| serde_json::Value::String(line.clone()))
        .collect();
    entries.insert(
        key.to_owned(),
        serde_json::json!({
            "colors": serde_json::Value::Object(colors),
            "fails": serde_json::Value::Array(fails),
        }),
    );
    let out = serde_json::json!({
        "version": THEME_PALETTE_CACHE_VERSION,
        "entries": serde_json::Value::Object(entries),
    });
    let tmp = dir.join(format!("theme-palette.json.tmp-{}", std::process::id()));
    if std::fs::write(&tmp, out.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn evaluate(tokens: &Tokens, scheme: Scheme, seed: &SeedState) -> ThemeEvaluation {
    match theme::make(tokens, scheme, &seed.to_seed()) {
        Ok(made) => ThemeEvaluation {
            colors: made.colors,
            fails: made.fails,
        },
        Err(_) => ThemeEvaluation {
            colors: BTreeMap::new(),
            fails: vec!["Mailbox could not build this theme.".to_owned()],
        },
    }
}

fn failing_versions(dark: &ThemeEvaluation, light: &ThemeEvaluation) -> Vec<ThemeVersion> {
    let mut out = Vec::new();
    if !dark.passes_aaa() {
        out.push(ThemeVersion::Dark);
    }
    if !light.passes_aaa() {
        out.push(ThemeVersion::Light);
    }
    out
}

fn builtin_entry(tokens: &Tokens, id: &str, name: &str, origin: &str) -> ThemeEntry {
    ThemeEntry {
        id: id.to_owned(),
        name: name.to_owned(),
        kind: ThemeKind::Builtin,
        origin: origin.to_owned(),
        dark_seed: SeedState::for_version(ThemeVersion::Dark),
        light_seed: SeedState::for_version(ThemeVersion::Light),
        dark_eval: ThemeEvaluation {
            colors: tokens.colors("dark").unwrap_or_default(),
            fails: Vec::new(),
        },
        light_eval: ThemeEvaluation {
            colors: tokens.colors("light").unwrap_or_default(),
            fails: Vec::new(),
        },
    }
}

fn stock_name(id: &str) -> String {
    id.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    first.to_ascii_uppercase().to_string() + chars.as_str()
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_accent(seed: &SeedState) -> String {
    format!(
        "oklch({:.4} {:.4} {:.1})",
        seed.accent_l, seed.accent_c, seed.accent_h
    )
}

/// Converts a token color string to a Rune color.
fn srgb_to_linear(channel: f64) -> f32 {
    let c = channel.clamp(0.0, 1.0);
    if c <= 0.04045 {
        (c / 12.92) as f32
    } else {
        ((c + 0.055) / 1.055).powf(2.4) as f32
    }
}

pub fn token_color(value: &str) -> Option<Color> {
    mailbox_tokens::color::parse(value).ok().map(|rgba| Color {
        r: srgb_to_linear(rgba.r),
        g: srgb_to_linear(rgba.g),
        b: srgb_to_linear(rgba.b),
        a: rgba.a as f32,
    })
}

/// Builds a Rune color from OKLCH values.
pub fn oklch_color(l: f32, c: f32, h: f32) -> Color {
    let rgba = Oklch::new(l as f64, c as f64, h as f64).to_rgba();
    Color {
        r: srgb_to_linear(rgba.r),
        g: srgb_to_linear(rgba.g),
        b: srgb_to_linear(rgba.b),
        a: rgba.a as f32,
    }
}

fn rune_palette_colors(colors: &BTreeMap<String, String>) -> BTreeMap<String, Color> {
    let mut out = BTreeMap::new();
    for (name, value) in colors {
        if let Some(color) = token_color(value) {
            out.insert(name.clone(), color);
        }
    }
    out
}

/// The ratio threshold for one listed token.
pub fn token_need(token: &str) -> f64 {
    match token {
        "fg-muted" => 8.5,
        "accent-solid" => 3.0,
        "fg-disabled" => 0.0,
        _ => AAA,
    }
}

/// Lowest contrast ratio of a listed token against its required grounds.
pub fn token_ratio(eval: &ThemeEvaluation, token: &str) -> Option<f64> {
    if eval.colors.is_empty() {
        return None;
    }
    let palette = audit::Palette(&eval.colors);
    match token {
        "fg-disabled" => None,
        "accent-solid" => palette.worst(token, &["canvas"]).ok(),
        "highlight" => palette
            .worst_on(&["fg"], "highlight", &["surface"])
            .ok(),
        "canvas" | "surface" => palette.worst("fg", &[token]).ok(),
        _ => palette.worst(token, &GROUNDS).ok(),
    }
}

pub fn token_below(eval: &ThemeEvaluation, token: &str) -> bool {
    let need = token_need(token);
    token_ratio(eval, token).is_some_and(|ratio| ratio < need)
}

/// The single-color group of a listed token.
pub fn token_group(token: &str) -> &'static str {
    match token {
        "fg" | "fg-muted" | "fg-subtle" | "fg-disabled" => "text",
        "accent" | "accent-solid" | "highlight" => "accent",
        "canvas" | "surface" => "surfaces",
        _ => "surfaces",
    }
}

/// The display title of a single-color group.
pub fn token_group_label(group: &str) -> &'static str {
    match group {
        "below" => "Below AAA",
        "text" => "Text",
        "accent" => "Accent",
        "surfaces" => "Surfaces",
        _ => "Colors",
    }
}

/// The ground on which a listed token has its lowest contrast ratio.
pub fn token_ground(eval: &ThemeEvaluation, token: &str) -> Option<&'static str> {
    if eval.colors.is_empty() || token == "fg-disabled" {
        return None;
    }
    let palette = audit::Palette(&eval.colors);
    match token {
        "accent-solid" => Some("canvas"),
        "highlight" => Some("surface"),
        "canvas" => Some("canvas"),
        "surface" => Some("surface"),
        _ => {
            let mut best: Option<(&'static str, f64)> = None;
            for &ground in &GROUNDS {
                let Ok(text) = palette.rgb(token) else {
                    return None;
                };
                let Ok(back) = palette.rgb(ground) else {
                    continue;
                };
                let ratio = contrast(text, back);
                if best.is_none_or(|(_, lowest)| ratio < lowest) {
                    best = Some((ground, ratio));
                }
            }
            best.map(|(ground, _)| ground)
        }
    }
}

/// A readable description of a ground token, as the editor shows it.
pub fn ground_label(ground: &str) -> &str {
    match ground {
        "canvas" => "window background",
        "surface" => "panel background",
        "surface-card" => "message card",
        "surface-card-hover" => "hovered card",
        "surface-card-pressed" => "pressed card",
        "surface-raised" => "menu",
        "surface-hover" => "hovered row",
        "surface-selected" => "selected row",
        "surface-pressed" => "pressed row",
        "surface-raised-hover" => "hovered menu item",
        "surface-raised-selected" => "selected menu item",
        "control-thumb" => "selected segment in Settings",
        other => other,
    }
}

/// The explanation line for a token's lowest ratio and its ground.
pub fn token_explanation(eval: &ThemeEvaluation, token: &str) -> Option<String> {
    let ratio = token_ratio(eval, token)?;
    let ground = token_ground(eval, token)?;
    Some(format!(
        "The lowest ratio is {}, on the {}.",
        ratio_text(Some(ratio)),
        ground_label(ground)
    ))
}

/// Listed tokens grouped as Below AAA first, then Text, Accent and Surfaces.
pub fn token_groups(eval: &ThemeEvaluation) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    let mut below = Vec::new();
    let mut text = Vec::new();
    let mut accent = Vec::new();
    let mut surfaces = Vec::new();
    for (token, name) in LISTED_TOKENS {
        if token_below(eval, token) {
            below.push((token, name));
        } else {
            match token_group(token) {
                "text" => text.push((token, name)),
                "accent" => accent.push((token, name)),
                _ => surfaces.push((token, name)),
            }
        }
    }
    let mut out = Vec::new();
    if !below.is_empty() {
        out.push(("below", below));
    }
    if !text.is_empty() {
        out.push(("text", text));
    }
    if !accent.is_empty() {
        out.push(("accent", accent));
    }
    if !surfaces.is_empty() {
        out.push(("surfaces", surfaces));
    }
    out
}

pub fn ratio_text(ratio: Option<f64>) -> String {
    match ratio {
        Some(value) if value.is_finite() => {
            let tenths = (value * 10.0).round() as i64;
            format!("{}.{}:1", tenths / 10, (tenths % 10).abs())
        }
        _ => "Not checked".to_owned(),
    }
}

/// The error text for an unreadable import, naming every supported source.
pub fn import_error_message(error: &str) -> String {
    format!(
        "Mailbox could not read this theme. {error} Mailbox can import {IMPORT_SOURCES_TEXT} colors."
    )
}

/// The file name without folder or extension, for an import fallback name.
pub fn import_fallback_name(file_name: &str) -> String {
    let base = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let stem = base.rsplit_once('.').map_or(base, |(stem, _)| stem).trim();
    if stem.is_empty() {
        "Imported theme".to_owned()
    } else {
        theme::clean_name(stem)
    }
}

/// A safe export file name for a theme.
pub fn export_file_name(name: &str) -> String {
    let mut stem = String::new();
    let mut in_run = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
            stem.push(ch);
            in_run = false;
        } else if !in_run {
            stem.push('-');
            in_run = true;
        }
    }
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() { "theme" } else { stem };
    format!("{stem}.mailbox-theme")
}

fn free_custom_name(entries: &[ThemeEntry], base: &str) -> String {
    let taken = |candidate: &str| {
        entries
            .iter()
            .any(|entry| entry.kind == ThemeKind::Custom && entry.name == candidate)
    };
    if !taken(base) {
        return base.to_owned();
    }
    for number in 2u32.. {
        let candidate = format!("{base} {number}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!("a finite theme list always has a free name")
}

impl ThemeEditorState {
    /// Deterministic demo state with built-in, personal and stock themes.
    pub fn demo() -> Self {
        crate::diagnostics::startup_trace("theme_editor.demo.start");
        let tokens = bundled_tokens();
        let mut specs = Vec::new();
        specs.push(ThemeEntrySpec::builtin(
            THEME_ID_MAILBOX,
            "Mailbox",
            "Built-in",
        ));
        specs.push(ThemeEntrySpec::builtin(
            THEME_ID_DESKTOP,
            "Desktop",
            "Desktop theme",
        ));
        specs.push(ThemeEntrySpec::new(
            "custom-moss",
            "Moss",
            ThemeKind::Custom,
            "Personal",
            SeedState {
                accent_l: 0.72,
                accent_c: 0.13,
                accent_h: 152.0,
                neutral_ground: Some(0.22),
                tint: 0.016,
                tint_hue: 152.0,
                same_hue: true,
                tokens: BTreeMap::new(),
            },
            SeedState {
                accent_l: 0.46,
                accent_c: 0.14,
                accent_h: 152.0,
                neutral_ground: Some(0.96),
                tint: 0.010,
                tint_hue: 152.0,
                same_hue: true,
                tokens: BTreeMap::new(),
            },
        ));
        specs.push(ThemeEntrySpec::new(
            "custom-paper",
            "Paper",
            ThemeKind::Custom,
            "Personal",
            SeedState {
                accent_l: 0.78,
                accent_c: 0.11,
                accent_h: 78.0,
                neutral_ground: Some(0.24),
                tint: 0.014,
                tint_hue: 78.0,
                same_hue: true,
                tokens: BTreeMap::new(),
            },
            SeedState {
                accent_l: 0.50,
                accent_c: 0.12,
                accent_h: 78.0,
                neutral_ground: Some(0.96),
                tint: 0.010,
                tint_hue: 78.0,
                same_hue: true,
                tokens: BTreeMap::new(),
            },
        ));
        crate::diagnostics::startup_trace("theme_editor.demo.builtins");
        for stock_theme in stock::ALL.iter() {
            if let Ok(parsed) = stock_theme.theme() {
                let dark = SeedState::from_seed(&parsed.seed(Scheme::Dark));
                let light = SeedState::from_seed(&parsed.seed(Scheme::Light));
                let id = format!("stock:{}", stock_theme.id);
                let name = parsed.name.clone();
                let origin = format!("Stock theme, {}", stock_theme.flavors);
                specs.push(ThemeEntrySpec::new(
                    &id,
                    &name,
                    ThemeKind::Stock,
                    &origin,
                    dark,
                    light,
                ));
            }
        }
        crate::diagnostics::startup_trace("theme_editor.demo.stock_done");

        let base = builtin_entry(tokens, THEME_ID_MAILBOX, "Mailbox", "Built-in");
        let draft = ThemeDraft::from_entry(&base);
        let draft_dark = base.dark_eval.clone();
        let draft_light = base.light_eval.clone();
        let name_input = TextEdit::new(draft.name.clone());
        let accent_input = TextEdit::new(format_accent(draft.seed(ThemeVersion::Dark)));
        Self {
            tokens,
            entries: ThemeEntries::new(tokens, specs),
            selected_id: THEME_ID_MAILBOX.to_owned(),
            active_id: THEME_ID_MAILBOX.to_owned(),
            active_id_light: String::new(),
            desktop_found: true,
            home: None,
            menu_for: None,
            copied_text: None,
            preview_mode: PreviewMode::System,
            version: ThemeVersion::Dark,
            draft,
            draft_dark,
            draft_light,
            dirty: false,
            validation_error: None,
            import: ImportState::default(),
            deleted: None,
            status: ThemeStatus::idle(),
            fixed_note: false,
            single_colors_open: false,
            export_text: None,
            name_input,
            accent_input,
            import_input: TextEdit::new(""),
            next_custom: 1,
        }
    }

    /// The deterministic demo state with the desktop theme read as unavailable.
    pub fn demo_without_desktop() -> Self {
        let mut state = Self::demo();
        state.set_desktop_found(false);
        state
    }

    /// Builds the theme list from the profile: built-in, stock, then the person's theme files.
    pub fn load_real(
        home: &Path,
        active_id: &str,
        active_light: &str,
        desktop_seed: Option<&Seed>,
    ) -> Self {
        crate::diagnostics::startup_trace("theme_editor.load_real.start");
        let tokens = bundled_tokens();
        let desktop_found = desktop_seed.is_some();
        let mut specs = Vec::new();
        specs.push(ThemeEntrySpec::builtin(
            THEME_ID_MAILBOX,
            "Mailbox",
            "Built-in",
        ));
        match desktop_seed {
            Some(seed) => {
                let dark = SeedState::from_seed(seed);
                let light = SeedState::from_seed(seed);
                specs.push(ThemeEntrySpec::new(
                    THEME_ID_DESKTOP,
                    "Desktop",
                    ThemeKind::Builtin,
                    "Desktop theme",
                    dark,
                    light,
                ));
            }
            None => specs.push(ThemeEntrySpec::builtin(
                THEME_ID_DESKTOP,
                "Desktop",
                "Desktop theme",
            )),
        }
        crate::diagnostics::startup_trace("theme_editor.load_real.builtins");
        for stock_theme in stock::ALL.iter() {
            if let Ok(parsed) = stock_theme.theme() {
                let dark = SeedState::from_seed(&parsed.seed(Scheme::Dark));
                let light = SeedState::from_seed(&parsed.seed(Scheme::Light));
                let id = format!("stock:{}", stock_theme.id);
                let name = parsed.name.clone();
                let origin = format!("Stock theme, {}", stock_theme.flavors);
                specs.push(ThemeEntrySpec::new(
                    &id,
                    &name,
                    ThemeKind::Stock,
                    &origin,
                    dark,
                    light,
                ));
            }
        }
        crate::diagnostics::startup_trace("theme_editor.load_real.stock_done");
        let names = theme_store::color_names(tokens);
        for custom in theme_store::list_custom(home, &names) {
            let dark = SeedState::from_seed(&custom.theme.seed(Scheme::Dark));
            let light = SeedState::from_seed(&custom.theme.seed(Scheme::Light));
            specs.push(ThemeEntrySpec::new(
                &custom.id,
                &custom.name,
                ThemeKind::Custom,
                &custom.origin,
                dark,
                light,
            ));
        }
        crate::diagnostics::startup_trace("theme_editor.load_real.custom_done");
        let wanted = if active_id.is_empty() { THEME_ID_MAILBOX } else { active_id };
        let active = if wanted == THEME_ID_DESKTOP && !desktop_found {
            THEME_ID_MAILBOX.to_owned()
        } else if specs.iter().any(|entry| entry.id == wanted) {
            wanted.to_owned()
        } else {
            specs[0].id.clone()
        };
        let active_light = if active_light.is_empty()
            || active_light == active
            || !specs.iter().any(|entry| entry.id == active_light)
        {
            String::new()
        } else {
            active_light.to_owned()
        };
        let selected = THEME_ID_MAILBOX.to_owned();
        let base = builtin_entry(tokens, THEME_ID_MAILBOX, "Mailbox", "Built-in");
        let draft = ThemeDraft::from_entry(&base);
        let draft_dark = base.dark_eval.clone();
        let draft_light = base.light_eval.clone();
        let name_input = TextEdit::new(draft.name.clone());
        let accent_input = TextEdit::new(format_accent(draft.seed(ThemeVersion::Dark)));
        crate::diagnostics::startup_trace("theme_editor.load_real.done");
        Self {
            tokens,
            entries: ThemeEntries::new(tokens, specs),
            selected_id: selected,
            active_id: active,
            active_id_light: active_light,
            desktop_found,
            home: Some(home.to_path_buf()),
            menu_for: None,
            copied_text: None,
            preview_mode: PreviewMode::System,
            version: ThemeVersion::Dark,
            draft,
            draft_dark,
            draft_light,
            dirty: false,
            validation_error: None,
            import: ImportState::default(),
            deleted: None,
            status: ThemeStatus::idle(),
            fixed_note: false,
            single_colors_open: false,
            export_text: None,
            name_input,
            accent_input,
            import_input: TextEdit::new(""),
            next_custom: 1,
        }
    }

    fn entry_theme(entry: &ThemeEntry) -> Theme {
        Theme {
            name: entry.name.clone(),
            author: None,
            dark: Some(entry.dark_seed.to_seed()),
            light: Some(entry.light_seed.to_seed()),
        }
    }

    fn save_entry_file(&mut self, entry: &ThemeEntry) -> Result<String, String> {
        let Some(home) = self.home.as_deref() else {
            return Ok(entry.id.clone());
        };
        theme_store::save_custom(home, Some(&entry.id), &Self::entry_theme(entry))
            .map_err(|error| format!("Mailbox could not save the theme file: {error}"))
    }

    /// Empty state for the empty-screen path.
    pub fn empty() -> Self {
        let tokens = bundled_tokens();
        let draft = ThemeDraft::blank();
        let name_input = TextEdit::new(draft.name.clone());
        let accent_input = TextEdit::new(format_accent(draft.seed(ThemeVersion::Dark)));
        Self {
            tokens,
            entries: ThemeEntries::new(tokens, Vec::new()),
            selected_id: String::new(),
            active_id: String::new(),
            active_id_light: String::new(),
            desktop_found: true,
            home: None,
            menu_for: None,
            copied_text: None,
            preview_mode: PreviewMode::System,
            version: ThemeVersion::Dark,
            draft,
            draft_dark: ThemeEvaluation::default(),
            draft_light: ThemeEvaluation::default(),
            dirty: false,
            validation_error: None,
            import: ImportState::default(),
            deleted: None,
            status: ThemeStatus::idle(),
            fixed_note: false,
            single_colors_open: false,
            export_text: None,
            name_input,
            accent_input,
            import_input: TextEdit::new(""),
            next_custom: 1,
        }
    }

    pub fn begin_save(&mut self) {
        self.status = ThemeStatus::saving();
    }

    pub fn entry(&self, id: &str) -> Option<&ThemeEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn selected(&self) -> Option<&ThemeEntry> {
        self.entry(&self.selected_id)
    }

    pub fn entry_name(&self, id: &str) -> &str {
        self.entry(id).map_or("None", |entry| entry.name.as_str())
    }

    pub fn selected_name(&self) -> &str {
        self.entry_name(&self.selected_id)
    }

    pub fn active_name(&self) -> &str {
        self.entry_name(&self.active_id)
    }

    /// The theme id that serves light mode: the separate choice, or the active theme.
    pub fn active_light_id(&self) -> &str {
        if self.active_id_light.is_empty() {
            &self.active_id
        } else {
            &self.active_id_light
        }
    }

    pub fn active_light_name(&self) -> &str {
        self.entry_name(self.active_light_id())
    }

    pub fn has_light_override(&self) -> bool {
        !self.active_id_light.is_empty()
    }

    /// The desktop card stays unavailable until the desktop read found colors.
    pub fn entry_unavailable(&self, entry: &ThemeEntry) -> bool {
        entry.id == THEME_ID_DESKTOP && !self.desktop_found
    }

    pub fn desktop_unavailable(&self) -> bool {
        !self.desktop_found
    }

    pub fn set_desktop_found(&mut self, found: bool) {
        self.desktop_found = found;
        if !found {
            if self.active_id == THEME_ID_DESKTOP {
                self.active_id = THEME_ID_MAILBOX.to_owned();
            }
            if self.active_id_light == THEME_ID_DESKTOP {
                self.active_id_light.clear();
            }
            if self.selected_id == THEME_ID_DESKTOP {
                self.selected_id = if self.active_id.is_empty() {
                    self.entries
                        .first()
                        .map_or(String::new(), |entry| entry.id.clone())
                } else {
                    self.active_id.clone()
                };
                self.reset_draft_from_selected();
            }
        }
    }

    /// Advances the Undo window. Returns true when a deleted theme expired.
    pub fn tick(&mut self, elapsed_ms: u64) -> bool {
        let expired = self
            .deleted
            .as_ref()
            .is_some_and(|deleted| elapsed_ms >= deleted.remaining_ms);
        if expired {
            self.deleted = None;
            return true;
        }
        if self.deleted.is_none() {
            return false;
        }
        if let Some(deleted) = self.deleted.as_mut() {
            deleted.remaining_ms -= elapsed_ms;
        }
        false
    }

    pub fn undo_remaining_ms(&self) -> Option<u64> {
        self.deleted
            .as_ref()
            .filter(|deleted| !deleted.expired())
            .map(|deleted| deleted.remaining_ms)
    }

    pub fn undo_remaining_seconds(&self) -> Option<u64> {
        self.undo_remaining_ms()
            .map(|remaining| remaining.div_ceil(1000))
    }

    pub fn editable(&self) -> bool {
        self.selected().is_some_and(|entry| entry.kind.editable())
    }

    pub fn preview_version(&self, system_dark: bool) -> ThemeVersion {
        self.preview_mode.resolve(system_dark)
    }

    pub fn preview_eval(&self, system_dark: bool) -> &ThemeEvaluation {
        match self.preview_version(system_dark) {
            ThemeVersion::Dark => &self.draft_dark,
            ThemeVersion::Light => &self.draft_light,
        }
    }

    pub fn current_seed(&self) -> &SeedState {
        self.draft.seed(self.version)
    }

    pub fn current_eval(&self) -> &ThemeEvaluation {
        match self.version {
            ThemeVersion::Dark => &self.draft_dark,
            ThemeVersion::Light => &self.draft_light,
        }
    }

    pub fn draft_failing_versions(&self) -> Vec<ThemeVersion> {
        failing_versions(&self.draft_dark, &self.draft_light)
    }

    pub fn draft_has_fails(&self) -> bool {
        !self.draft_dark.passes_aaa() || !self.draft_light.passes_aaa()
    }

    /// The footer sentence for the draft's AAA result.
    pub fn draft_result_text(&self) -> String {
        let failing = self.draft_failing_versions();
        if failing.is_empty() {
            if self.fixed_note {
                "Mailbox fixed the colors".to_owned()
            } else {
                "Every text color meets AAA (7:1)".to_owned()
            }
        } else {
            let labels: Vec<&str> = failing.iter().map(|version| version.label()).collect();
            format!("Below AAA in {}", labels.join(" and "))
        }
    }

    fn active_evaluation(&self, id: &str, scheme: Scheme) -> Option<ThemeEvaluation> {
        if self.entries.evaluated.get().is_none()
            && let Some(spec) = self.entries.spec(id)
            && !spec.builtin
            && let Some(home) = self.home.as_deref().filter(|home| home.is_dir())
        {
            let key = palette_cache_key(spec, scheme);
            if let Some(eval) = read_palette_cache(home, &key) {
                return Some(eval);
            }
            let eval = spec.eval_scheme(self.tokens, scheme);
            write_palette_cache(home, &key, &eval);
            return Some(eval);
        }
        self.entries.evaluation(id, scheme)
    }

    /// Palette made from the current draft for the preview surface.
    /// Palette of the active dark or light theme, for the live application window.
    pub fn active_palette(&self, layout: Layout, dark: bool) -> Palette {
        let id = if dark {
            self.active_id.as_str()
        } else {
            self.active_light_id()
        };
        let fallback = if dark { "dark" } else { "light" };
        let Some(eval) = self.active_evaluation(
            id,
            if dark { Scheme::Dark } else { Scheme::Light },
        ) else {
            return Palette::from_tokens(self.tokens, fallback, layout);
        };
        let colors = rune_palette_colors(&eval.colors);
        let base = Palette::from_tokens(self.tokens, fallback, layout);
        Palette::from_colors(
            id.to_owned(),
            dark,
            layout,
            colors,
            base.shadow_card().to_vec(),
            base.shadow_popover().to_vec(),
            base.shadow_focus().to_vec(),
        )
    }

    pub fn preview_palette(&self, layout: Layout, system_dark: bool) -> Palette {
        let version = self.preview_version(system_dark);
        let dark = version == ThemeVersion::Dark;
        let eval = match version {
            ThemeVersion::Dark => &self.draft_dark,
            ThemeVersion::Light => &self.draft_light,
        };
        let colors = rune_palette_colors(&eval.colors);
        let base = Palette::from_tokens(self.tokens, if dark { "dark" } else { "light" }, layout);
        Palette::from_colors(
            "theme-preview",
            dark,
            layout,
            colors,
            base.shadow_card().to_vec(),
            base.shadow_popover().to_vec(),
            base.shadow_focus().to_vec(),
        )
    }

    pub fn name_field(&self) -> &TextEdit {
        &self.name_input
    }

    pub fn name_field_mut(&mut self) -> &mut TextEdit {
        &mut self.name_input
    }

    pub fn accent_field(&self) -> &TextEdit {
        &self.accent_input
    }

    pub fn accent_field_mut(&mut self) -> &mut TextEdit {
        &mut self.accent_input
    }

    pub fn import_field(&self) -> &TextEdit {
        &self.import_input
    }

    pub fn import_field_mut(&mut self) -> &mut TextEdit {
        &mut self.import_input
    }

    pub fn set_accent_text(&mut self, text: &str) {
        self.accent_input = TextEdit::new(text);
    }

    pub fn set_import_text(&mut self, text: &str) {
        self.import_input = TextEdit::new(text);
        self.import.source = ImportSource::Text;
        self.import.file_name.clear();
        self.import.ready = !text.trim().is_empty();
    }

    /// The current import confirmation buttons, or `None` before a readable preview.
    pub fn import_decision(&self) -> Option<ImportDecision> {
        let preview = self.import.preview.as_ref()?;
        let below = preview.below();
        if let Some(existing_id) = &self.import.existing_id {
            let existing_name = self.import.existing_name.as_deref().unwrap_or("theme");
            Some(ImportDecision {
                below,
                existing_id: Some(existing_id.clone()),
                primary_label: if below {
                    format!("Replace {existing_name} and edit")
                } else {
                    format!("Replace {existing_name}")
                },
                primary_replace: true,
                primary_use: !below,
                secondary_label: Some("Import as copy".to_owned()),
                secondary_replace: false,
                secondary_use: false,
            })
        } else {
            Some(ImportDecision {
                below,
                existing_id: None,
                primary_label: if below {
                    "Import and edit".to_owned()
                } else {
                    "Import and use".to_owned()
                },
                primary_replace: false,
                primary_use: !below,
                secondary_label: Some("Only import".to_owned()),
                secondary_replace: false,
                secondary_use: false,
            })
        }
    }

    fn error(&mut self, message: impl Into<String>) -> ThemeEditorOutcome {
        let message: String = message.into();
        self.status = ThemeStatus::error(message.clone());
        ThemeEditorOutcome::Error(message)
    }

    fn reject_not_editable(&mut self) -> ThemeEditorOutcome {
        let message = "This theme cannot be edited. Duplicate it first.";
        self.validation_error = Some(message.to_owned());
        self.error(message)
    }

    fn recompute_draft(&mut self) {
        let dark = evaluate(&self.tokens, Scheme::Dark, &self.draft.dark);
        let light = evaluate(&self.tokens, Scheme::Light, &self.draft.light);
        self.draft_dark = dark;
        self.draft_light = light;
        self.dirty = self
            .selected()
            .is_some_and(|entry| !self.draft.matches_entry(entry));
        self.status = ThemeStatus::idle();
    }

    fn sync_inputs_from_draft(&mut self) {
        self.name_input = TextEdit::new(self.draft.name.clone());
        self.accent_input = TextEdit::new(format_accent(self.draft.seed(self.version)));
    }

    fn reset_draft_from_selected(&mut self) {
        let Some(entry) = self.selected().cloned() else {
            let draft = ThemeDraft::blank();
            self.draft = draft.clone();
            self.draft_dark = ThemeEvaluation::default();
            self.draft_light = ThemeEvaluation::default();
            self.dirty = false;
            self.validation_error = None;
            self.fixed_note = false;
            self.sync_inputs_from_draft();
            return;
        };
        self.draft = ThemeDraft::from_entry(&entry);
        self.draft_dark = entry.dark_eval.clone();
        self.draft_light = entry.light_eval.clone();
        self.dirty = false;
        self.validation_error = None;
        self.fixed_note = false;
        self.sync_inputs_from_draft();
    }

    fn insert_custom(&mut self, entry: ThemeEntry) {
        let position = self
            .entries
            .iter()
            .position(|item| item.kind == ThemeKind::Stock)
            .unwrap_or(self.entries.len());
        self.entries.insert(position, entry);
    }

    fn next_custom_id(&mut self, prefix: &str) -> String {
        loop {
            let id = format!("{prefix}-{}", self.next_custom);
            self.next_custom += 1;
            if self.entry(&id).is_none() {
                return id;
            }
        }
    }

    fn set_name_inner(&mut self, name: &str) -> ThemeEditorOutcome {
        if !self.editable() {
            return self.reject_not_editable();
        }
        self.draft.name = theme::clean_name(name);
        self.name_input = TextEdit::new(self.draft.name.clone());
        self.validation_error = None;
        self.recompute_draft();
        ThemeEditorOutcome::Edited
    }

    fn apply_accent_inner(&mut self) -> ThemeEditorOutcome {
        if !self.editable() {
            return self.reject_not_editable();
        }
        let text = self.accent_input.text.clone();
        let Some(color) = theme::parse_color(&text) else {
            let message = "Enter a hex or oklch() color.";
            self.validation_error = Some(message.to_owned());
            return self.error(message);
        };
        let version = self.version;
        let seed = self.draft.seed_mut(version);
        seed.accent_l = color.l as f32;
        seed.accent_c = color.c as f32;
        seed.accent_h = color.h as f32;
        self.validation_error = None;
        self.recompute_draft();
        ThemeEditorOutcome::Edited
    }

    fn delete_theme(&mut self, id: &str) -> ThemeEditorOutcome {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return self.error("Mailbox could not find that theme.");
        };
        if !self.entries[index].kind.deletable() {
            let message = "Built-in and stock themes cannot be deleted.";
            return self.error(message);
        }
        if self.entries[index].kind == ThemeKind::Custom
            && let Some(home) = self.home.clone()
            && let Err(_) = theme_store::remove_custom(&home, &self.entries[index].id)
        {
            return self.error("Mailbox could not delete the theme file.");
        }
        let entry = self.entries.remove(index);
        let was_active = self.active_id == entry.id;
        let was_active_light = self.active_id_light == entry.id;
        if was_active {
            self.active_id = THEME_ID_MAILBOX.to_owned();
        }
        if was_active_light {
            self.active_id_light.clear();
        }
        self.menu_for = None;
        self.deleted = Some(DeletedTheme {
            entry: entry.clone(),
            index,
            was_active,
            was_active_light,
            remaining_ms: UNDO_WINDOW_MS,
        });
        if self.selected_id == entry.id {
            self.selected_id = if self.entry(&self.active_id).is_some() {
                self.active_id.clone()
            } else {
                self.entries.first().map_or(String::new(), |item| item.id.clone())
            };
            self.reset_draft_from_selected();
        }
        self.status = ThemeStatus::info(format!("Deleted {}", entry.name));
        ThemeEditorOutcome::Deleted {
            id: entry.id,
            was_active,
        }
    }

    fn inspect_import(&mut self) -> ThemeEditorOutcome {
        let source = self.import.source;
        let raw = self.import_input.text.clone();
        let has_text = !raw.trim().is_empty();
        self.import.ready = has_text;
        if !has_text {
            let message = if source == ImportSource::File {
                "Choose a theme file, or paste theme text."
            } else {
                "Paste a theme, or choose a theme file."
            };
            self.import.preview = None;
            self.import.error = Some(message.to_owned());
            return self.error(message);
        }
        let known: Vec<String> = self
            .tokens
            .colors("dark")
            .map(|colors| colors.keys().cloned().collect())
            .unwrap_or_default();
        let known_refs: Vec<&str> = known.iter().map(String::as_str).collect();
        let fallback = if source == ImportSource::File && !self.import.file_name.is_empty() {
            import_fallback_name(&self.import.file_name)
        } else {
            "Imported theme".to_owned()
        };
        let imported = match mailbox_tokens::import::import(&raw, &fallback, &known_refs) {
            Ok(imported) => imported,
            Err(error) => {
                let message = import_error_message(&error.to_string());
                self.import.preview = None;
                self.import.error = Some(message.clone());
                return self.error(message);
            }
        };
        let source_colors = imported.source_colors;
        let kind = imported.kind.label().to_owned();
        let file_theme = imported.theme;
        let dark_only = file_theme.dark.is_some() && file_theme.light.is_none();
        let light_only = file_theme.light.is_some() && file_theme.dark.is_none();
        let file_name = if file_theme.name.trim().is_empty() {
            fallback
        } else {
            file_theme.name.clone()
        };
        let dark_seed = SeedState::from_seed(&file_theme.seed(Scheme::Dark));
        let light_seed = SeedState::from_seed(&file_theme.seed(Scheme::Light));
        let dark_eval = evaluate(&self.tokens, Scheme::Dark, &dark_seed);
        let light_eval = evaluate(&self.tokens, Scheme::Light, &light_seed);
        let existing = self
            .entries
            .iter()
            .find(|entry| entry.kind == ThemeKind::Custom && entry.name == file_name)
            .cloned();
        let (name, existing_id, existing_name) = match existing {
            Some(entry) => (
                free_custom_name(&self.entries, &file_name),
                Some(entry.id),
                Some(entry.name),
            ),
            None => (file_name.clone(), None, None),
        };
        self.import.preview = Some(ImportPreview {
            name: name.clone(),
            kind,
            source_colors,
            dark_only,
            light_only,
            dark_seed,
            light_seed,
            dark_eval,
            light_eval,
        });
        self.import.name = name;
        self.import.existing_id = existing_id;
        self.import.existing_name = existing_name;
        self.import.error = None;
        let message = "Theme ready to import";
        self.status = ThemeStatus::info(message);
        ThemeEditorOutcome::Info(message.to_owned())
    }

    fn theme_file(entry: &ThemeEntry) -> Theme {
        Theme {
            name: entry.name.clone(),
            author: None,
            dark: Some(entry.dark_seed.to_seed()),
            light: Some(entry.light_seed.to_seed()),
        }
    }

    fn export_entry(&mut self, entry: &ThemeEntry) -> ThemeEditorOutcome {
        if !entry.kind.exportable() {
            return self.error("Built-in themes cannot be exported.");
        }
        let theme = Self::theme_file(entry);
        let file = export_file_name(&entry.name);
        self.export_text = Some(theme.to_json());
        self.menu_for = None;
        self.status = ThemeStatus::info(format!("Exported {file}"));
        ThemeEditorOutcome::Exported(file)
    }

    /// Apply one action and return its outcome for the host hook.
    pub fn apply(&mut self, action: ThemeEditorAction) -> ThemeEditorOutcome {
        match action {
            ThemeEditorAction::SelectTheme(id) => {
                if self.selected_id == id {
                    return ThemeEditorOutcome::Unchanged;
                }
                let Some(entry) = self.entry(&id).cloned() else {
                    return self.error("Mailbox could not find that theme.");
                };
                if self.entry_unavailable(&entry) {
                    return self.error(
                        "The desktop theme is not available. Apply a desktop color scheme, then try again.",
                    );
                }
                self.selected_id = id.clone();
                self.menu_for = None;
                self.reset_draft_from_selected();
                self.status = ThemeStatus::idle();
                ThemeEditorOutcome::Selected(id)
            }
            ThemeEditorAction::ActivateTheme(id) => {
                let Some(entry) = self.entry(&id).cloned() else {
                    return self.error("Mailbox could not find that theme.");
                };
                if self.entry_unavailable(&entry) {
                    return self.error(
                        "The desktop theme is not available. Apply a desktop color scheme, then try again.",
                    );
                }
                if self.selected_id != id {
                    self.selected_id = id.clone();
                    self.reset_draft_from_selected();
                }
                self.active_id = id.clone();
                self.menu_for = None;
                self.status = ThemeStatus::info(format!("Active theme: {}", entry.name));
                ThemeEditorOutcome::Activated(id)
            }
            ThemeEditorAction::SetLightTheme(id) => {
                if id.is_empty() {
                    self.active_id_light.clear();
                    self.menu_for = None;
                    self.status =
                        ThemeStatus::info("Light mode uses the active theme");
                    return ThemeEditorOutcome::LightThemeSet(String::new());
                }
                let Some(entry) = self.entry(&id).cloned() else {
                    return self.error("Mailbox could not find that theme.");
                };
                if self.entry_unavailable(&entry) {
                    return self.error(
                        "The desktop theme is not available. Apply a desktop color scheme, then try again.",
                    );
                }
                self.active_id_light = id.clone();
                self.menu_for = None;
                self.status = ThemeStatus::info(format!("Light mode uses {}", entry.name));
                ThemeEditorOutcome::LightThemeSet(id)
            }
            ThemeEditorAction::OpenThemeMenu(id) => {
                if self.entry(&id).is_none() {
                    return self.error("Mailbox could not find that theme.");
                }
                self.menu_for = Some(id.clone());
                ThemeEditorOutcome::MenuOpened(id)
            }
            ThemeEditorAction::CloseThemeMenu => {
                self.menu_for = None;
                ThemeEditorOutcome::Closed
            }
            ThemeEditorAction::CopyAsText(id) => {
                let Some(entry) = self.entry(&id).cloned() else {
                    return self.error("Mailbox could not find that theme.");
                };
                if !entry.kind.exportable() {
                    return self.error("Built-in themes cannot be copied as text.");
                }
                let text = Self::theme_file(&entry).to_json();
                self.copied_text = Some(text);
                self.menu_for = None;
                self.status = ThemeStatus::info(format!("Copied {} as text", entry.name));
                ThemeEditorOutcome::Copied(id)
            }
            ThemeEditorAction::ExportTheme(id) => {
                let Some(entry) = self.entry(&id).cloned() else {
                    return self.error("Mailbox could not find that theme.");
                };
                self.export_entry(&entry)
            }
            ThemeEditorAction::DeleteTheme(id) => self.delete_theme(&id),
            ThemeEditorAction::SetPreviewMode(mode) => {
                self.preview_mode = mode;
                ThemeEditorOutcome::Unchanged
            }
            ThemeEditorAction::SetVersion(version) => {
                self.version = version;
                let accent = format_accent(self.draft.seed(version));
                self.accent_input = TextEdit::new(accent);
                ThemeEditorOutcome::Unchanged
            }
            ThemeEditorAction::NewTheme => {
                let base = "Untitled theme";
                let name = free_custom_name(&self.entries, base);
                let id = self.next_custom_id("custom");
                let dark_seed = SeedState::for_version(ThemeVersion::Dark);
                let light_seed = SeedState::for_version(ThemeVersion::Light);
                let dark_eval = evaluate(&self.tokens, Scheme::Dark, &dark_seed);
                let light_eval = evaluate(&self.tokens, Scheme::Light, &light_seed);
                let entry = ThemeEntry {
                    id: id.clone(),
                    name,
                    kind: ThemeKind::Custom,
                    origin: "Personal".to_owned(),
                    dark_seed,
                    light_seed,
                    dark_eval,
                    light_eval,
                };
                self.insert_custom(entry);
                self.selected_id = id.clone();
                self.reset_draft_from_selected();
                self.status = ThemeStatus::info("New theme ready to edit");
                ThemeEditorOutcome::Created(id)
            }
            ThemeEditorAction::DuplicateSelected => {
                let Some(source) = self.selected().cloned() else {
                    return self.error("Select a theme to duplicate first.");
                };
                let base = format!("{} copy", source.name);
                let name = free_custom_name(&self.entries, &base);
                let id = self.next_custom_id("custom");
                let entry = ThemeEntry {
                    id: id.clone(),
                    name,
                    kind: ThemeKind::Custom,
                    origin: "Personal".to_owned(),
                    dark_seed: source.dark_seed.clone(),
                    light_seed: source.light_seed.clone(),
                    dark_eval: source.dark_eval.clone(),
                    light_eval: source.light_eval.clone(),
                };
                self.insert_custom(entry);
                self.selected_id = id.clone();
                self.reset_draft_from_selected();
                self.status = ThemeStatus::info(format!("New theme made from {}", source.name));
                ThemeEditorOutcome::Created(id)
            }
            ThemeEditorAction::ApplyName => {
                let text = self.name_input.text.clone();
                self.set_name_inner(&text)
            }
            ThemeEditorAction::SetName(name) => self.set_name_inner(&name),
            ThemeEditorAction::ApplyAccent => self.apply_accent_inner(),
            ThemeEditorAction::SetAccentInput(text) => {
                self.accent_input = TextEdit::new(text);
                ThemeEditorOutcome::Unchanged
            }
            ThemeEditorAction::SetQuickHue(hue) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                if !hue.is_finite() {
                    return self.error("Enter a valid hue.");
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.accent_h = hue.rem_euclid(360.0);
                seed.accent_c = seed.accent_c.max(0.08);
                let accent = format_accent(self.draft.seed(version));
                self.accent_input = TextEdit::new(accent);
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::StepAccentHue(delta) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.accent_h = (seed.accent_h + delta).rem_euclid(360.0);
                let accent = format_accent(self.draft.seed(version));
                self.accent_input = TextEdit::new(accent);
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::StepAccentChroma(delta) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.accent_c = (seed.accent_c + delta).clamp(0.0, 0.2);
                let accent = format_accent(self.draft.seed(version));
                self.accent_input = TextEdit::new(accent);
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::StepAccentLightness(delta) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.accent_l = (seed.accent_l + delta).clamp(0.15, 0.98);
                let accent = format_accent(self.draft.seed(version));
                self.accent_input = TextEdit::new(accent);
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::ToggleSameHue => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.same_hue = !seed.same_hue;
                if !seed.same_hue {
                    seed.tint_hue = seed.accent_h;
                }
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::StepTint(delta) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.tint = (seed.tint + delta).clamp(0.0, 0.04);
                if seed.tint > 0.0 && seed.neutral_ground.is_none() {
                    seed.neutral_ground = Some(match version {
                        ThemeVersion::Dark => 0.22,
                        ThemeVersion::Light => 0.96,
                    });
                }
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::SetTintHue(hue) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                if !hue.is_finite() {
                    return self.error("Enter a valid tint hue.");
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.tint_hue = hue.rem_euclid(360.0);
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::StepTintHue(delta) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                if !delta.is_finite() {
                    return self.error("Enter a valid tint hue.");
                }
                let version = self.version;
                let seed = self.draft.seed_mut(version);
                seed.tint_hue = (seed.tint_hue + delta).rem_euclid(360.0);
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::StepTokenLightness { token, delta } => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let current = self.current_eval().color(&token).map(str::to_owned);
                let Some(current) = current else {
                    return self.error(format!("Mailbox has no color named {token}."));
                };
                let Ok(color) = Oklch::parse(&current) else {
                    return self.error(format!("Mailbox could not read the color for {token}."));
                };
                let next = Oklch {
                    l: (color.l + delta as f64).clamp(0.0, 1.0),
                    ..color
                };
                let version = self.version;
                self.draft
                    .seed_mut(version)
                    .tokens
                    .insert(token, next.to_string());
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::SetTokenColor { token, value } => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let Some(color) = theme::parse_color(&value) else {
                    self.validation_error =
                        Some(format!("Enter a valid color for {token}."));
                    return self.error(format!("Enter a valid color for {token}."));
                };
                let version = self.version;
                self.draft
                    .seed_mut(version)
                    .tokens
                    .insert(token, color.to_string());
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::ResetToken(token) => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                let version = self.version;
                let removed = self
                    .draft
                    .seed_mut(version)
                    .tokens
                    .remove(&token)
                    .is_some();
                if !removed {
                    return ThemeEditorOutcome::Unchanged;
                }
                self.validation_error = None;
                self.recompute_draft();
                ThemeEditorOutcome::Edited
            }
            ThemeEditorAction::FixColors => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                if !self.draft_has_fails() {
                    let message = "Every text color meets AAA (7:1)";
                    self.status = ThemeStatus::info(message);
                    return ThemeEditorOutcome::Info(message.to_owned());
                }
                let dark_seed = self.draft.dark.to_seed();
                let light_seed = self.draft.light.to_seed();
                let fixed_dark = theme::fix(&self.tokens, Scheme::Dark, &dark_seed);
                let fixed_light = theme::fix(&self.tokens, Scheme::Light, &light_seed);
                match (fixed_dark, fixed_light) {
                    (Ok(dark), Ok(light)) => {
                        self.draft.dark.tokens = dark.tokens;
                        self.draft.light.tokens = light.tokens;
                        self.fixed_note = true;
                        self.validation_error = None;
                        self.recompute_draft();
                        let message = "Mailbox fixed the colors";
                        self.status = ThemeStatus::saved(message);
                        ThemeEditorOutcome::Fixed
                    }
                    _ => self.error("Mailbox could not fix this theme. Try again."),
                }
            }
            ThemeEditorAction::Save { use_theme } => {
                if !self.editable() {
                    return self.reject_not_editable();
                }
                if let Some(message) = self.validation_error.clone() {
                    return self.error(message);
                }
                let selected_id = self.selected_id.clone();
                let draft = self.draft.clone();
                let dark_eval = evaluate(&self.tokens, Scheme::Dark, &draft.dark);
                let light_eval = evaluate(&self.tokens, Scheme::Light, &draft.light);
                {
                    let Some(entry) = self
                        .entries
                        .iter_mut()
                        .find(|entry| entry.id == selected_id)
                    else {
                        return self.error("Mailbox could not find the selected theme.");
                    };
                    entry.name = draft.name.clone();
                    entry.dark_seed = draft.dark.clone();
                    entry.light_seed = draft.light.clone();
                    entry.dark_eval = dark_eval.clone();
                    entry.light_eval = light_eval.clone();
                }
                let saved_entry = self
                    .entries
                    .iter()
                    .find(|entry| entry.id == selected_id)
                    .cloned();
                let saved_id = selected_id.clone();
                if let Some(entry) = saved_entry
                    && entry.kind == ThemeKind::Custom
                {
                    let mut file_id = selected_id.clone();
                    if let Some(home) = self.home.clone() {
                        let theme = Self::entry_theme(&entry);
                        match theme_store::save_custom(&home, Some(&entry.id), &theme) {
                            Ok(id) => file_id = id,
                            Err(_) => {
                                return self.error("Mailbox could not save the theme file.");
                            }
                        }
                    }
                    if file_id != selected_id {
                        if let Some(item) = self.entries.iter_mut().find(|item| item.id == selected_id) {
                            item.id = file_id.clone();
                        }
                        if self.selected_id == selected_id {
                            self.selected_id = file_id.clone();
                        }
                        if self.active_id == selected_id {
                            self.active_id = file_id.clone();
                        }
                        if self.active_id_light == selected_id {
                            self.active_id_light = file_id.clone();
                        }
                    }
                    self.draft_dark = dark_eval;
                    self.draft_light = light_eval;
                    self.dirty = false;
                    self.fixed_note = false;
                    self.validation_error = None;
                    if use_theme {
                        self.active_id = file_id.clone();
                    }
                    let message = if use_theme {
                        "Theme saved and in use"
                    } else {
                        "Theme saved"
                    };
                    self.status = ThemeStatus::saved(message);
                    return ThemeEditorOutcome::Saved {
                        id: file_id,
                        used: use_theme,
                    };
                }
                self.draft_dark = dark_eval;
                self.draft_light = light_eval;
                self.dirty = false;
                self.fixed_note = false;
                self.validation_error = None;
                if use_theme {
                    self.active_id = saved_id.clone();
                }
                let message = if use_theme {
                    "Theme saved and in use"
                } else {
                    "Theme saved"
                };
                self.status = ThemeStatus::saved(message);
                ThemeEditorOutcome::Saved {
                    id: saved_id,
                    used: use_theme,
                }
            }
            ThemeEditorAction::CancelEdit => {
                let was_dirty = self.dirty;
                self.reset_draft_from_selected();
                if was_dirty {
                    self.status = ThemeStatus::info("Changes discarded");
                } else {
                    self.status = ThemeStatus::idle();
                }
                ThemeEditorOutcome::Reverted
            }
            ThemeEditorAction::DeleteSelected => {
                let id = self.selected_id.clone();
                self.delete_theme(&id)
            }
            ThemeEditorAction::UndoDelete => {
                let Some(deleted) = self.deleted.take() else {
                    let message = "Nothing to undo.";
                    self.status = ThemeStatus::info(message);
                    return ThemeEditorOutcome::Info(message.to_owned());
                };
                if deleted.expired() {
                    let message = "Nothing to undo.";
                    self.status = ThemeStatus::info(message);
                    return ThemeEditorOutcome::Info(message.to_owned());
                }
                let index = deleted.index.min(self.entries.len());
                let entry = deleted.entry;
                let id = entry.id.clone();
                if self.entry(&id).is_none() {
                    if entry.kind == ThemeKind::Custom
                        && let Some(home) = self.home.clone()
                        && theme_store::save_custom(home.as_path(), Some(&id), &Self::entry_theme(&entry)).is_err()
                    {
                        return self.error("Mailbox could not restore the theme file.");
                    }
                    self.entries.insert(index, entry.clone());
                }
                if deleted.was_active {
                    self.active_id = id.clone();
                }
                if deleted.was_active_light {
                    self.active_id_light = id.clone();
                }
                self.selected_id = id.clone();
                self.reset_draft_from_selected();
                self.status = ThemeStatus::saved(format!("Restored {}", entry.name));
                ThemeEditorOutcome::Undone(id)
            }
            ThemeEditorAction::TickUndo(elapsed_ms) => {
                self.tick(elapsed_ms);
                ThemeEditorOutcome::Unchanged
            }
            ThemeEditorAction::ExportSelected => {
                let Some(entry) = self.selected().cloned() else {
                    return self.error("Select a theme to export first.");
                };
                self.export_entry(&entry)
            }
            ThemeEditorAction::InspectImport => self.inspect_import(),
            ThemeEditorAction::ImportSetFile { name, text } => {
                self.import.source = ImportSource::File;
                self.import.file_name = name;
                self.import_input = TextEdit::new(text);
                self.import.ready = !self.import_input.text.trim().is_empty();
                self.inspect_import()
            }
            ThemeEditorAction::ConfirmImport {
                replace,
                use_theme,
            } => {
                let Some(preview) = self.import.preview.clone() else {
                    return self.error("There is no theme to import. Read a theme first.");
                };
                if preview.below() && use_theme {
                    return self.error(
                        "Some text colors are below AAA. Import without using it, then fix the colors.",
                    );
                }
                if replace {
                    let Some(existing_id) = self.import.existing_id.clone() else {
                        return self.error("No theme has this name yet.");
                    };
                    let Some(entry) = self
                        .entries
                        .iter_mut()
                        .find(|entry| entry.id == existing_id)
                    else {
                        return self.error("Mailbox could not find the theme to replace.");
                    };
                    entry.dark_seed = preview.dark_seed.clone();
                    entry.light_seed = preview.light_seed.clone();
                    entry.dark_eval = preview.dark_eval.clone();
                    entry.light_eval = preview.light_eval.clone();
                    if let Some(home) = self.home.as_deref() {
                        let theme = Theme {
                            name: entry.name.clone(),
                            author: None,
                            dark: Some(preview.dark_seed.to_seed()),
                            light: Some(preview.light_seed.to_seed()),
                        };
                        if theme_store::save_custom(home, Some(&existing_id), &theme).is_err() {
                            return self.error("Mailbox could not save the imported theme.");
                        }
                    }
                    if use_theme {
                        self.active_id = existing_id.clone();
                    }
                    self.selected_id = existing_id.clone();
                    self.reset_draft_from_selected();
                    self.import = ImportState::default();
                    self.import_input = TextEdit::new("");
                    self.status = ThemeStatus::saved("Theme replaced");
                    ThemeEditorOutcome::Imported {
                        id: existing_id,
                        used: use_theme,
                        replaced: true,
                    }
                } else {
                    let name = if self.import.name.trim().is_empty() {
                        preview.name.clone()
                    } else {
                        self.import.name.trim().to_owned()
                    };
                    let (id, origin) = if let Some(home) = self.home.as_deref() {
                        let theme = Theme {
                            name: name.clone(),
                            author: None,
                            dark: Some(preview.dark_seed.to_seed()),
                            light: Some(preview.light_seed.to_seed()),
                        };
                        match theme_store::save_custom(home, None, &theme) {
                            Ok(id) => (id, "Imported".to_owned()),
                            Err(_) => return self.error("Mailbox could not save the imported theme."),
                        }
                    } else {
                        (self.next_custom_id("custom-import"), "Imported".to_owned())
                    };
                    let entry = ThemeEntry {
                        id: id.clone(),
                        name,
                        kind: ThemeKind::Custom,
                        origin,
                        dark_seed: preview.dark_seed.clone(),
                        light_seed: preview.light_seed.clone(),
                        dark_eval: preview.dark_eval.clone(),
                        light_eval: preview.light_eval.clone(),
                    };
                    self.insert_custom(entry);
                    self.selected_id = id.clone();
                    if use_theme {
                        self.active_id = id.clone();
                    }
                    self.reset_draft_from_selected();
                    self.import = ImportState::default();
                    self.import_input = TextEdit::new("");
                    self.status = ThemeStatus::saved("Theme imported");
                    ThemeEditorOutcome::Imported {
                        id,
                        used: use_theme,
                        replaced: false,
                    }
                }
            }
            ThemeEditorAction::DismissStatus => {
                self.status = ThemeStatus::idle();
                ThemeEditorOutcome::Dismissed
            }
        }
    }
}

#[cfg(test)]
mod startup_evaluation_tests {
    use super::*;

    #[test]
    fn demo_theme_entries_stay_lazy_and_active_builtin_palette_does_not_evaluate_them() {
        let state = ThemeEditorState::demo();
        assert!(!state.entries.is_materialized());
        assert_eq!(state.entries.len(), 2 + 2 + stock::ALL.len());
        assert!(!state.entries.is_materialized());

        let palette = state.active_palette(Layout::Classic, true);
        assert_eq!(palette.theme_id(), THEME_ID_MAILBOX);
        assert!(!state.entries.is_materialized());
    }

    #[test]
    fn theme_list_materializes_on_first_entry_read() {
        let state = ThemeEditorState::demo();
        assert!(!state.entries.is_materialized());
        let first = state.entries[0].id.clone();
        assert_eq!(first, THEME_ID_MAILBOX);
        assert!(state.entries.is_materialized());
        assert!(state.entries.iter().all(|entry| !entry.dark_eval.colors.is_empty()));
        assert!(state.entries.iter().all(|entry| !entry.light_eval.colors.is_empty()));
    }

    #[test]
    fn active_desktop_palette_evaluates_only_the_requested_scheme() {
        let state = ThemeEditorState::load_real(
            Path::new("/tmp/opencode/mailbox-no-profile"),
            THEME_ID_DESKTOP,
            "",
            Some(&Seed::default()),
        );
        assert!(!state.entries.is_materialized());
        let palette = state.active_palette(Layout::Classic, true);
        assert_eq!(palette.theme_id(), THEME_ID_DESKTOP);
        assert!(!state.entries.is_materialized());
    }

    #[test]
    fn background_preload_is_offered_only_until_entries_are_evaluated() {
        let state = ThemeEditorState::demo();
        assert!(state.entries.take_preload().is_some());
        let _ = state.entries[0].id.clone();
        assert!(state.entries.take_preload().is_none());
    }

    #[test]
    fn palette_cache_round_trips_and_separates_seeds() {
        let home = tempfile::tempdir().unwrap();
        let eval = ThemeEvaluation {
            colors: BTreeMap::from([(
                "accent".to_owned(),
                "oklch(0.6653 0.1809 280.0)".to_owned(),
            )]),
            fails: vec![],
        };
        let spec = ThemeEntrySpec::new(
            "stock:test",
            "Test",
            ThemeKind::Stock,
            "Stock theme",
            SeedState::for_version(ThemeVersion::Dark),
            SeedState::for_version(ThemeVersion::Light),
        );
        let key = palette_cache_key(&spec, Scheme::Dark);
        assert!(read_palette_cache(home.path(), &key).is_none());
        write_palette_cache(home.path(), &key, &eval);
        assert_eq!(read_palette_cache(home.path(), &key), Some(eval));

        let mut changed = spec.clone();
        changed.dark_seed.accent_l += 0.01;
        assert_ne!(key, palette_cache_key(&changed, Scheme::Dark));
        assert_ne!(key, palette_cache_key(&spec, Scheme::Light));
    }
}
