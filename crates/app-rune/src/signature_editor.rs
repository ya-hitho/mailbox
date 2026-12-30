//! Designed signature editor for the Rune app (docs/adr/0025).
//!
//! One address's signature in a shared window: the fields, the design and accent choices, the
//! logo, the live preview built by `mailbox_app_core::signature`, the AI suggestion and change
//! runs, and Save/Cancel. All editing rules come from `mailbox_app_core::signature::edit` and the
//! preview from `mailbox_app_core::signature::preview`; no QML or Qt code is involved.
//!
//! # Integration steps
//!
//! 1. Add `mod signature_editor;` in `crates/app-rune/src/main.rs`.
//! 2. Add `pub signature_editor: signature_editor::SignatureEditorState` to `State` and
//!    implement [`SignatureEditorHost`] for `State`.
//! 3. Open the shared window with `handle.open_shared_window` in `State`, using
//!    `shell::signature_window_view` and `state::signature_window_on_key`.
//! 4. Call `signature_editor.poll_async()` from the shell poll and route save notices to the
//!    real service or the demo account settings.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use mailbox_app_core::compose::sender;
use mailbox_app_core::signature::{edit, logo, preview};
use mailbox_signature::ai::{
    ANSWER_STEPS, Facts, change_task, current_html, images, read_answer_with, suggest_task,
    with_tools,
};
use mailbox_signature::{
    Accent, Design, Link, LinkKind, LinkStyle, Logo, LogoSize, Preset, Signature, StoredError,
    kind_of,
};
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{Palette, a11y, icons, lists, metrics, typography};
use rune::{Color, El, TextEdit, col, el, row, spacer, text};
use serde_json::Value;

use edit::Edits;

/// How many sent messages the finder reads.
const SENT_MESSAGES: usize = 30;
/// The longest AI stream kept, as in the main app's AI runner.
const STREAM_LIMIT: usize = 32 << 10;

/// Render context shared by the signature editor view.
#[derive(Clone, Copy)]
pub struct SignatureEditorContext<'a> {
    pub palette: &'a Palette,
    pub text_scale: f32,
}

impl<'a> SignatureEditorContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale: if text_scale.is_finite() && text_scale > 0.0 {
                text_scale
            } else {
                1.0
            },
        }
    }
}

/// The AI settings the editor uses (the profile's AI backend, model and command overrides).
#[derive(Clone, Debug, Default)]
pub struct SignatureAiConfig {
    pub enabled: bool,
    pub backend: String,
    pub model: String,
    /// The commands object (`{ "<backend id>": "<command>" }`) as JSON text.
    pub commands: String,
    /// Test-only search path, as in the main app's AI runner.
    pub search_path: String,
}

/// A save request the editor gives the host.
#[derive(Clone, Debug)]
pub struct SignatureSaveRequest {
    pub generation: u64,
    pub account_id: u64,
    pub address: String,
    pub stored: Value,
    pub pngs: Vec<Vec<u8>>,
    pub logo_bytes: Option<Vec<u8>>,
    pub made: Vec<Vec<u8>>,
    pub remove: bool,
    pub text: String,
}

/// A successful save the host applies to its account settings.
#[derive(Clone, Debug)]
pub struct SignatureSaveNotice {
    pub account_id: u64,
    pub address: String,
    pub remove: bool,
    pub text: String,
    pub for_replies: bool,
    pub above_quote: bool,
}

/// What `prepare_save` or `prepare_remove` decided.
#[derive(Clone, Debug)]
pub enum SaveOutcome {
    Busy,
    Nothing,
    Saved(SignatureSaveRequest),
    Error(String),
}

/// A unit of work for the AI runner.
pub struct SignatureAiRequest {
    pub generation: u64,
    pub backend: mailbox_ai::AiBackend,
    pub env: mailbox_ai::Env,
    pub task: mailbox_ai::Task,
    pub base: Signature,
    pub suggesting: bool,
    pub tools: bool,
    /// The images the person's own HTML loads from elsewhere: the ones an AI answer keeps go to
    /// the image host too.
    pub remote: Vec<String>,
}

struct ImagesDone {
    generation: u64,
    images: Vec<(String, String)>,
}

struct SignatureAiResult {
    generation: u64,
    suggesting: bool,
    result: Result<Signature, String>,
    made: Vec<images::Made>,
}

#[derive(Default)]
pub(crate) struct AiSlot {
    pub(crate) step: String,
    pub(crate) log: String,
    pub(crate) stream: String,
    done: Option<SignatureAiResult>,
}

#[derive(Clone)]
struct SaveDone {
    generation: u64,
    result: Result<(), String>,
}

#[derive(Clone)]
struct SentDone {
    generation: u64,
    found: Option<mailbox_signature::sent::Found>,
    count: usize,
}

#[derive(Clone)]
struct PickedLogo {
    bytes: Vec<u8>,
    url: String,
}

/// The state of one signature window.
pub struct SignatureEditorState {
    pub open: bool,
    pub account_id: u64,
    pub address: String,
    pub name: String,
    pub edits: Option<Edits>,
    pub is_new: bool,
    pub dirty: bool,
    pub can_undo: bool,

    pub name_edit: TextEdit,
    pub title_edit: TextEdit,
    pub company_edit: TextEdit,
    pub phone_edit: TextEdit,
    pub website_edit: TextEdit,
    pub link_urls: Vec<TextEdit>,
    pub link_words: Vec<TextEdit>,
    pub custom_color: TextEdit,
    pub color_error: String,
    pub ai_prompt: TextEdit,
    pub html_edit: TextEdit,

    pub logo_name: String,
    pub logo_meta: String,
    pub logo_image: String,
    pub logo_error: String,
    pub logo_state: String,
    picked_logo: Option<PickedLogo>,
    known_images: HashMap<String, String>,
    /// The images asked for since the window opened: an edit of the HTML asks once for each.
    requested_images: HashSet<String>,
    made_images: HashMap<String, Vec<u8>>,

    pub preview_light: String,
    pub preview_dark: String,
    pub preview_source: String,
    pub dark_paper: bool,
    pub show_html: bool,
    pub show_log: bool,

    pub ai_phase: String,
    pub ai_label: String,
    pub ai_asked: String,
    pub ai_error: String,
    pub ai_step: String,
    pub ai_log: String,
    pub ai_stream: String,
    pub writing_first: bool,
    pub backend_name: String,
    pub looking: bool,
    pub start_note: String,
    pub found_count: i32,
    found_block: Option<String>,

    pub saving: bool,
    pub notice: Option<String>,

    ai_slot: Arc<Mutex<AiSlot>>,
    ai_stop: Arc<Mutex<Option<mailbox_ai::StopHandle>>>,
    save_slot: Arc<Mutex<Option<SaveDone>>>,
    sent_slot: Arc<Mutex<Option<SentDone>>>,
    images_slot: Arc<Mutex<Option<ImagesDone>>>,
    save_generation: u64,
    open_generation: u64,
    ai_generation: u64,
    active_save: Option<SignatureSaveRequest>,
    save_notice: Option<SignatureSaveNotice>,
}

impl Default for SignatureEditorState {
    fn default() -> Self {
        Self {
            open: false,
            account_id: 0,
            address: String::new(),
            name: String::new(),
            edits: None,
            is_new: false,
            dirty: false,
            can_undo: false,
            name_edit: TextEdit::new(""),
            title_edit: TextEdit::new(""),
            company_edit: TextEdit::new(""),
            phone_edit: TextEdit::new(""),
            website_edit: TextEdit::new(""),
            link_urls: Vec::new(),
            link_words: Vec::new(),
            custom_color: TextEdit::new(""),
            color_error: String::new(),
            ai_prompt: TextEdit::new(""),
            html_edit: TextEdit::new(""),
            logo_name: String::new(),
            logo_meta: String::new(),
            logo_image: String::new(),
            logo_error: String::new(),
            logo_state: String::new(),
            picked_logo: None,
            known_images: HashMap::new(),
            requested_images: HashSet::new(),
            made_images: HashMap::new(),
            preview_light: String::new(),
            preview_dark: String::new(),
            preview_source: String::new(),
            dark_paper: false,
            show_html: false,
            show_log: false,
            ai_phase: "idle".into(),
            ai_label: String::new(),
            ai_asked: String::new(),
            ai_error: String::new(),
            ai_step: String::new(),
            ai_log: String::new(),
            ai_stream: String::new(),
            writing_first: false,
            backend_name: mailbox_ai::AiBackend::ClaudeCode.name().into(),
            looking: false,
            start_note: String::new(),
            found_count: 0,
            found_block: None,
            saving: false,
            notice: None,
            ai_slot: Arc::new(Mutex::new(AiSlot::default())),
            ai_stop: Arc::new(Mutex::new(None)),
            save_slot: Arc::new(Mutex::new(None)),
            sent_slot: Arc::new(Mutex::new(None)),
            images_slot: Arc::new(Mutex::new(None)),
            save_generation: 0,
            open_generation: 0,
            ai_generation: 0,
            active_save: None,
            save_notice: None,
        }
    }
}

impl SignatureEditorState {
    /// Opens the signature of `address`: the saved one, or a new one from `name`.
    pub fn open(&mut self, account_id: u64, address: &str, name: &str, stored: Option<Value>) {
        let saved = stored
            .as_ref()
            .and_then(|value| match Signature::from_stored(value) {
                Ok(sig) => Some(sig),
                Err(StoredError::Newer) => {
                    log::warn!("signature: a newer Mailbox saved this signature");
                    None
                }
                Err(StoredError::Invalid) => None,
            });
        let is_new = saved.is_none();
        let sig = saved.clone().unwrap_or_else(|| edit::start(name, address));
        self.open = true;
        self.open_generation += 1;
        self.account_id = account_id;
        self.address = address.to_owned();
        self.name = name.to_owned();
        self.is_new = is_new;
        self.edits = Some(Edits::new(sig.clone(), saved));
        self.dirty = self.edits.as_ref().is_some_and(Edits::dirty);
        self.can_undo = false;
        self.saving = false;
        self.notice = None;
        self.save_notice = None;
        self.active_save = None;
        self.reset_ai();
        self.ai_label.clear();
        self.ai_asked.clear();
        self.ai_error.clear();
        self.ai_step.clear();
        self.ai_log.clear();
        self.ai_stream.clear();
        self.ai_phase = "idle".into();
        self.writing_first = false;
        self.looking = false;
        self.start_note.clear();
        self.found_count = 0;
        self.found_block = None;
        self.logo_state.clear();
        self.logo_error.clear();
        self.logo_name.clear();
        self.logo_meta.clear();
        self.logo_image.clear();
        self.picked_logo = None;
        self.known_images.clear();
        self.requested_images.clear();
        self.made_images.clear();
        if let Ok(mut slot) = self.images_slot.lock() {
            *slot = None;
        }
        self.ai_prompt = TextEdit::new("");
        self.color_error.clear();
        self.custom_color = TextEdit::new("");
        if let Some(logo) = sig.fields.logo.as_ref() {
            self.logo_name = "Logo".into();
            self.logo_meta = format!("{} × {}", logo.width, logo.height);
        }
        self.rebuild_preview();
        self.sync_inputs();
        self.request_images();
        if let Ok(mut slot) = self.ai_slot.lock() {
            *slot = AiSlot::default();
        }
        if let Ok(mut slot) = self.save_slot.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.sent_slot.lock() {
            *slot = None;
        }
    }

    /// Closes the editor and drops any work in flight.
    pub fn close(&mut self) {
        self.open_generation += 1;
        self.open = false;
        self.edits = None;
        self.dirty = false;
        self.can_undo = false;
        self.saving = false;
        self.notice = None;
        self.save_notice = None;
        self.active_save = None;
        self.reset_ai();
        self.ai_phase = "idle".into();
        self.looking = false;
        self.writing_first = false;
        self.name_edit = TextEdit::new("");
        self.title_edit = TextEdit::new("");
        self.company_edit = TextEdit::new("");
        self.phone_edit = TextEdit::new("");
        self.website_edit = TextEdit::new("");
        self.link_urls.clear();
        self.link_words.clear();
        self.custom_color = TextEdit::new("");
        self.ai_prompt = TextEdit::new("");
        self.html_edit = TextEdit::new("");
        self.requested_images.clear();
        self.preview_light.clear();
        self.preview_dark.clear();
        self.preview_source.clear();
    }

    fn reset_ai(&mut self) {
        self.ai_generation += 1;
        if let Ok(mut stop) = self.ai_stop.lock()
            && let Some(handle) = stop.take()
        {
            handle.stop();
        }
        if let Ok(mut slot) = self.ai_slot.lock() {
            *slot = AiSlot::default();
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn can_undo(&self) -> bool {
        self.can_undo
    }

    pub fn is_ai_busy(&self) -> bool {
        matches!(self.ai_phase.as_str(), "suggesting" | "changing")
    }

    pub fn is_busy(&self) -> bool {
        self.saving || self.is_ai_busy()
    }

    pub fn sig(&self) -> Option<&Signature> {
        self.edits.as_ref().map(|e| &e.sig)
    }

    pub fn logo_preview_bytes(&self) -> Option<&[u8]> {
        self.picked_logo.as_ref().map(|p| p.bytes.as_slice())
    }

    /// Rebuilds the preview HTML from the current signature and local images.
    pub fn rebuild_preview(&mut self) {
        let Some(sig) = self.edits.as_ref().map(|e| e.sig.clone()) else {
            self.preview_light.clear();
            self.preview_dark.clear();
            self.preview_source.clear();
            return;
        };
        let local: Vec<preview::LocalLogo> = image_urls(&sig)
            .into_iter()
            .filter_map(|url| {
                self.known_images.get(&url).map(|data| preview::LocalLogo {
                    url,
                    data: data.clone(),
                })
            })
            .collect();
        let mut cache = preview::IconCache::default();
        let rendered = crate::signature_images::render_all(&sig, &mut cache, &local);
        self.preview_light = rendered.light;
        self.preview_dark = rendered.dark;
        self.preview_source = rendered.source;
    }

    fn sync_inputs(&mut self) {
        let Some(sig) = self.edits.as_ref().map(|e| e.sig.clone()) else {
            return;
        };
        self.name_edit = TextEdit::new(sig.fields.name.clone());
        self.title_edit = TextEdit::new(sig.fields.title.clone());
        self.company_edit = TextEdit::new(sig.fields.company.clone());
        self.phone_edit = TextEdit::new(sig.fields.phone.clone());
        self.website_edit = TextEdit::new(website_url(&sig));
        self.link_urls = sig
            .fields
            .links
            .iter()
            .map(|link| TextEdit::new(link.url.clone()))
            .collect();
        self.link_words = sig
            .fields
            .links
            .iter()
            .map(|link| TextEdit::new(link.label.clone().unwrap_or_default()))
            .collect();
        self.custom_color = TextEdit::new(match sig.accent {
            Accent::Custom(rgb) => rgb.hex(),
            _ => String::new(),
        });
        self.html_edit = TextEdit::new(if sig.design == Design::Custom {
            sig.html.clone()
        } else {
            self.preview_source.clone()
        });
    }

    fn sync_link_inputs(&mut self) {
        let Some(sig) = self.edits.as_ref().map(|e| e.sig.clone()) else {
            return;
        };
        self.link_urls = sig
            .fields
            .links
            .iter()
            .map(|link| TextEdit::new(link.url.clone()))
            .collect();
        self.link_words = sig
            .fields
            .links
            .iter()
            .map(|link| TextEdit::new(link.label.clone().unwrap_or_default()))
            .collect();
        self.website_edit = TextEdit::new(website_url(&sig));
    }

    fn sync_website_input(&mut self) {
        let Some(sig) = self.edits.as_ref().map(|e| e.sig.clone()) else {
            return;
        };
        self.website_edit = TextEdit::new(website_url(&sig));
    }

    fn apply_edit(
        &mut self,
        change: impl FnOnce(&mut Signature),
        typing: Option<&str>,
        sync_inputs: bool,
    ) -> bool {
        if self.saving || self.is_ai_busy() {
            return false;
        }
        let changed = {
            let Some(edits) = self.edits.as_mut() else {
                return false;
            };
            let next = edits.with(change);
            edits.set(next, typing)
        };
        if !changed {
            return false;
        }
        self.ai_label.clear();
        self.start_note.clear();
        self.dirty = self.edits.as_ref().is_some_and(Edits::dirty);
        self.can_undo = self.edits.as_ref().is_some_and(Edits::can_undo);
        self.rebuild_preview();
        if sync_inputs {
            self.sync_inputs();
        }
        true
    }

    // ---- Fields ----

    pub fn commit_field(&mut self, key: &str) -> bool {
        let value = match key {
            "name" => self.name_edit.text.clone(),
            "title" => self.title_edit.text.clone(),
            "company" => self.company_edit.text.clone(),
            "phone" => self.phone_edit.text.clone(),
            _ => return false,
        };
        self.apply_edit(|sig| edit::set_field(sig, key, &value), Some(key), false)
    }

    pub fn set_field(&mut self, key: &str, value: &str) -> bool {
        match key {
            "name" => self.name_edit.text = value.to_owned(),
            "title" => self.title_edit.text = value.to_owned(),
            "company" => self.company_edit.text = value.to_owned(),
            "phone" => self.phone_edit.text = value.to_owned(),
            _ => return false,
        }
        self.commit_field(key)
    }

    pub fn commit_website(&mut self) -> bool {
        let url = self.website_edit.text.trim().to_owned();
        let existing = self.edits.as_ref().and_then(|e| {
            e.sig
                .fields
                .links
                .iter()
                .position(|link| kind_of(&link.url) == LinkKind::Website)
        });
        let changed = match (url.is_empty(), existing) {
            (true, Some(index)) => {
                let changed = self.apply_edit(
                    |sig| {
                        if index < sig.fields.links.len() {
                            sig.fields.links.remove(index);
                        }
                    },
                    None,
                    false,
                );
                if changed {
                    self.sync_link_inputs();
                }
                changed
            }
            (true, None) => false,
            (false, Some(index)) => {
                let changed = self.apply_edit(
                    |sig| {
                        if let Some(link) = sig.fields.links.get_mut(index) {
                            link.url = url.clone();
                        }
                    },
                    Some("website"),
                    false,
                );
                if changed && let Some(edit) = self.link_urls.get_mut(index) {
                    edit.text = url.clone();
                }
                changed
            }
            (false, None) => {
                let changed = self.apply_edit(
                    |sig| {
                        sig.fields.links.push(Link {
                            url: url.clone(),
                            label: None,
                        })
                    },
                    Some("website"),
                    false,
                );
                if changed {
                    self.sync_link_inputs();
                }
                changed
            }
        };
        changed
    }

    // ---- Links ----

    pub fn add_link(&mut self) -> bool {
        let changed = self.apply_edit(edit::add_link, None, false);
        if changed {
            self.sync_link_inputs();
        }
        changed
    }

    pub fn remove_link(&mut self, index: usize) -> bool {
        let changed = self.apply_edit(
            |sig| {
                if index < sig.fields.links.len() {
                    sig.fields.links.remove(index);
                }
            },
            None,
            false,
        );
        if changed {
            self.sync_link_inputs();
        }
        changed
    }

    pub fn commit_link_url(&mut self, index: usize) -> bool {
        let Some(url) = self.link_urls.get(index).map(|edit| edit.text.clone()) else {
            return false;
        };
        let typing = format!("link{index}");
        let changed = self.apply_edit(
            |sig| {
                if let Some(link) = sig.fields.links.get_mut(index) {
                    link.url = url.clone();
                }
            },
            Some(&typing),
            false,
        );
        if changed {
            self.sync_website_input();
        }
        changed
    }

    pub fn commit_link_words(&mut self, index: usize) -> bool {
        let Some(words) = self.link_words.get(index).map(|edit| edit.text.clone()) else {
            return false;
        };
        let typing = format!("words{index}");
        self.apply_edit(
            |sig| {
                if let Some(link) = sig.fields.links.get_mut(index) {
                    link.label = Some(words).filter(|w| !w.trim().is_empty());
                }
            },
            Some(&typing),
            false,
        )
    }

    pub fn set_link(&mut self, index: usize, url: &str) -> bool {
        let Some(edit) = self.link_urls.get_mut(index) else {
            return false;
        };
        edit.text = url.to_owned();
        self.commit_link_url(index)
    }

    pub fn set_link_words(&mut self, index: usize, words: &str) -> bool {
        let Some(edit) = self.link_words.get_mut(index) else {
            return false;
        };
        edit.text = words.to_owned();
        self.commit_link_words(index)
    }

    pub fn set_link_style(&mut self, style: &str) -> bool {
        let Some(style) = edit::parse_style(style) else {
            return false;
        };
        self.apply_edit(|sig| sig.link_style = style, None, false)
    }

    // ---- Design and colour ----

    pub fn set_design(&mut self, id: &str) -> bool {
        let Some(next) = self.edits.as_ref().and_then(|e| e.design(id)) else {
            return false;
        };
        self.apply_edit(|sig| *sig = next, None, true)
    }

    pub fn set_accent(&mut self, accent: &str) -> bool {
        let Some(accent) = Accent::parse(accent) else {
            return false;
        };
        let changed = self.apply_edit(|sig| sig.accent = accent, Some("accent"), false);
        if changed {
            self.color_error.clear();
            if matches!(accent, Accent::Preset(_)) {
                self.custom_color = TextEdit::new("");
            } else {
                self.custom_color = TextEdit::new(String::from(accent));
            }
        }
        changed
    }

    pub fn commit_custom_color(&mut self) -> bool {
        let text = self.custom_color.text.trim().to_owned();
        if text.is_empty() {
            self.color_error.clear();
            return false;
        }
        match mailbox_signature::color::parse(&text) {
            Some(color) if color.alpha >= 1.0 => {
                self.color_error.clear();
                let rgb = color.rgb;
                self.apply_edit(
                    |sig| sig.accent = Accent::Custom(rgb),
                    Some("accent"),
                    false,
                )
            }
            _ => {
                self.color_error = "Enter a hex or oklch() colour.".into();
                false
            }
        }
    }

    pub fn set_logo_size(&mut self, size: &str) -> bool {
        let Some(size) = edit::parse_size(size) else {
            return false;
        };
        self.apply_edit(
            |sig| {
                if let Some(logo) = sig.fields.logo.as_mut() {
                    logo.size = size;
                }
            },
            None,
            false,
        )
    }

    // ---- Logo ----

    pub fn set_logo_path(&mut self, path: &Path) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.logo_name = name;
        let result = std::fs::read(path)
            .map_err(|_| "Mailbox could not read this file.".to_owned())
            .and_then(|bytes| self.apply_logo_bytes(bytes).map_err(str::to_owned));
        if let Err(message) = result {
            self.logo_state = "failed".into();
            self.logo_error = message;
        }
    }

    pub fn apply_logo_bytes(&mut self, bytes: Vec<u8>) -> Result<(), &'static str> {
        let picked = logo::read(bytes)?;
        let url = preview::hosted_url(&picked.bytes, picked.ext);
        let data = preview::data_url(&picked.bytes, picked.mime);
        let meta = format!(
            "{} × {} · {}",
            picked.width,
            picked.height,
            logo::size_text(picked.bytes.len())
        );
        self.logo_meta = meta.clone();
        self.logo_image = data.clone();
        self.logo_error.clear();
        self.logo_state.clear();
        self.known_images.insert(url.clone(), data);
        let width = picked.width;
        let height = picked.height;
        self.picked_logo = Some(PickedLogo {
            bytes: picked.bytes,
            url: url.clone(),
        });
        let changed = self.apply_edit(
            |sig| {
                let size = sig.fields.logo.as_ref().map_or(LogoSize::M, |l| l.size);
                sig.fields.logo = Some(Logo {
                    url,
                    width,
                    height,
                    size,
                });
            },
            None,
            false,
        );
        if !changed {
            self.rebuild_preview();
        }
        Ok(())
    }

    pub fn remove_logo(&mut self) -> bool {
        let changed = self.apply_edit(|sig| sig.fields.logo = None, None, false);
        if changed {
            self.picked_logo = None;
            self.logo_state.clear();
            self.logo_error.clear();
            self.logo_name.clear();
            self.logo_meta.clear();
            self.logo_image.clear();
        }
        changed
    }

    // ---- HTML mode ----

    pub fn commit_html(&mut self) -> bool {
        let html = self.html_edit.text.clone();
        let changed = self.apply_edit(
            |sig| {
                sig.design = Design::Custom;
                sig.html = html;
            },
            Some("html"),
            false,
        );
        if changed {
            self.request_images();
        }
        changed
    }

    pub fn set_custom_html(&mut self, html: &str) -> bool {
        self.html_edit = TextEdit::new(html.to_owned());
        self.commit_html()
    }

    /// Loads the images in the signature's HTML that are not known yet (the profile cache first,
    /// then their server), through the mail runtime.
    fn request_images(&mut self) {
        let Some(sig) = self.edits.as_ref().map(|e| &e.sig) else {
            return;
        };
        let mut urls = Vec::new();
        for url in image_urls(sig) {
            if self.known_images.contains_key(&url) {
                continue;
            }
            if self.requested_images.contains(&url) {
                continue;
            }
            urls.push(url);
        }
        if urls.is_empty() {
            return;
        }
        for url in &urls {
            self.requested_images.insert(url.clone());
        }
        let Some(service) = mailbox_app_core::service::started() else {
            return;
        };
        let generation = self.open_generation;
        let slot = self.images_slot.clone();
        service.spawn(async move {
            let mut images = Vec::new();
            for url in urls {
                if let Some(bytes) = crate::signature_images::load(&url).await {
                    images.push((url, crate::signature_images::image_data_url(&bytes)));
                }
            }
            if images.is_empty() {
                return;
            }
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(ImagesDone { generation, images });
            }
        });
    }

    pub fn use_design_again(&mut self) -> bool {
        let Some(next) = self.edits.as_ref().map(Edits::design_again) else {
            return false;
        };
        self.apply_edit(|sig| *sig = next, None, true)
    }

    pub fn undo(&mut self) -> bool {
        if self.saving || self.is_ai_busy() {
            return false;
        }
        let undone = self.edits.as_mut().and_then(Edits::undo).is_some();
        if !undone {
            return false;
        }
        self.dirty = self.edits.as_ref().is_some_and(Edits::dirty);
        self.can_undo = self.edits.as_ref().is_some_and(Edits::can_undo);
        self.ai_label.clear();
        self.ai_phase = "idle".into();
        self.rebuild_preview();
        self.sync_inputs();
        true
    }

    // ---- AI ----

    /// Starts an AI suggestion (`words` none) or change. Returns the request to run, or none
    /// when AI is off or the editor is busy.
    pub fn begin_ai(
        &mut self,
        words: Option<String>,
        config: &SignatureAiConfig,
    ) -> Option<SignatureAiRequest> {
        if !self.open || self.is_busy() {
            return None;
        }
        if !config.enabled {
            self.ai_phase = "error".into();
            self.ai_error = "Turn on AI in Settings, then try again.".into();
            return None;
        }
        let current = self.edits.as_ref()?.sig.clone();
        let words = words
            .map(|words| words.trim().to_owned())
            .filter(|words| !words.is_empty());
        let suggesting = words.is_none();
        let mut task = match &words {
            Some(words) => change_task(&current, words),
            None => {
                let fields = &current.fields;
                suggest_task(&Facts {
                    name: fields.name.clone(),
                    domain: mailbox_signature::site::company_domain(&self.address),
                    company: fields.company.clone(),
                    logo: fields.logo.clone(),
                    links: fields.links.clone(),
                    found: self.found_block.clone(),
                    previous: (current.design == Design::Ai).then(|| current.html.clone()),
                    title: fields.title.clone(),
                    phone: fields.phone.clone(),
                    current: Some(current_html(&current)),
                })
            }
        };
        let env = ai_env(config);
        let backend = pick_backend(&config.backend, &env);
        if !config.model.trim().is_empty() {
            task.model = Some(config.model.trim().to_owned());
        }
        self.ai_generation += 1;
        if let Ok(mut slot) = self.ai_slot.lock() {
            *slot = AiSlot::default();
        }
        if let Ok(mut stop) = self.ai_stop.lock() {
            if let Some(handle) = stop.take() {
                handle.stop();
            }
        }
        let generation = self.ai_generation;
        self.ai_phase = if suggesting {
            "suggesting".into()
        } else {
            "changing".into()
        };
        self.ai_error.clear();
        self.ai_step.clear();
        self.ai_log.clear();
        self.ai_stream.clear();
        self.ai_label.clear();
        self.ai_asked = words.clone().unwrap_or_default();
        self.writing_first = false;
        self.backend_name = backend.name().into();
        // An AI design has its images on the image host: the ones the person's own HTML loads from
        // elsewhere go there with it.
        let remote = match current.design {
            Design::Custom => mailbox_signature::remote_images(&current.html),
            Design::Builtin(_) | Design::Ai => Vec::new(),
        };
        Some(SignatureAiRequest {
            generation,
            backend,
            env,
            task,
            base: current,
            suggesting,
            tools: true,
            remote,
        })
    }

    /// Runs an AI request on the mail runtime (or reports an error when it is not open).
    pub fn spawn_ai(&mut self, request: SignatureAiRequest) {
        let generation = request.generation;
        let suggesting = request.suggesting;
        let Some(service) = mailbox_app_core::service::started() else {
            self.apply_ai_result(SignatureAiResult {
                generation,
                suggesting,
                result: Err("Mailbox is not ready to run AI yet. Try again in a moment.".into()),
                made: Vec::new(),
            });
            return;
        };
        let slot = self.ai_slot.clone();
        let stop = self.ai_stop.clone();
        service.spawn(async move {
            run_ai_request(request, slot, stop).await;
        });
    }

    /// Stops the AI run on show; its answer is dropped.
    pub fn stop_ai(&mut self) {
        self.ai_generation += 1;
        if let Ok(mut stop) = self.ai_stop.lock()
            && let Some(handle) = stop.take()
        {
            handle.stop();
        }
        if let Ok(mut slot) = self.ai_slot.lock() {
            slot.done = None;
        }
        self.ai_phase = "idle".into();
        self.writing_first = false;
    }

    fn apply_ai_result(&mut self, done: SignatureAiResult) {
        if done.generation != self.ai_generation {
            return;
        }
        self.writing_first = false;
        match done.result {
            Ok(next) => {
                for image in &done.made {
                    let data = preview::data_url(&image.bytes, image.mime);
                    self.known_images.insert(image.url.clone(), data);
                    self.made_images
                        .insert(image.url.clone(), image.bytes.clone());
                    if let Some(service) = mailbox_app_core::service::started() {
                        let url = image.url.clone();
                        let bytes = image.bytes.clone();
                        service.spawn(async move {
                            crate::signature_images::keep(&url, bytes).await;
                        });
                    }
                }
                {
                    let Some(edits) = self.edits.as_mut() else {
                        return;
                    };
                    edits.set(next, None);
                }
                self.dirty = self.edits.as_ref().is_some_and(Edits::dirty);
                self.can_undo = self.edits.as_ref().is_some_and(Edits::can_undo);
                self.ai_phase = "idle".into();
                self.ai_label = if done.suggesting {
                    "suggested".into()
                } else {
                    "changed".into()
                };
                self.start_note.clear();
                self.ai_step.clear();
                self.rebuild_preview();
                self.sync_inputs();
            }
            Err(message) => {
                self.ai_phase = "error".into();
                self.ai_error = message;
                self.ai_step.clear();
            }
        }
    }

    // ---- Sent mail finder ----

    pub fn lookup_sent(&mut self) {
        if !self.open {
            return;
        }
        let Some(service) = mailbox_app_core::service::started() else {
            return;
        };
        self.looking = true;
        let generation = self.open_generation;
        let slot = self.sent_slot.clone();
        let account_id = self.account_id;
        let address = self.address.clone();
        service.spawn(async move {
            let bodies = service
                .sent_bodies(
                    mailbox_core::contract::model::AccountId(account_id as i64),
                    &address,
                    SENT_MESSAGES,
                )
                .await
                .unwrap_or_else(|error| {
                    log::warn!("signature: the sent mail was not read: {error}");
                    Vec::new()
                });
            let refs: Vec<&str> = bodies.iter().map(String::as_str).collect();
            let found = mailbox_signature::sent::find(&refs);
            let count = found.as_ref().map_or(0, |found| {
                let lines: Vec<&str> = found.block.lines().map(str::trim).collect();
                refs.iter()
                    .filter(|body| lines.iter().all(|line| body.contains(line)))
                    .count()
            });
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(SentDone {
                    generation,
                    found,
                    count,
                });
            }
        });
    }

    fn apply_sent_result(&mut self, found: Option<mailbox_signature::sent::Found>, count: usize) {
        self.looking = false;
        let untouched = self.edits.as_ref().is_some_and(|e| !e.can_undo());
        if untouched {
            let Some(current) = self.edits.as_ref().map(|e| e.sig.clone()) else {
                return;
            };
            let next = match &found {
                Some(found) => edit::with_found(&current, &found.fields),
                None => current,
            };
            let changed = self
                .edits
                .as_mut()
                .is_some_and(|edits| edits.set(next, None));
            if changed {
                self.dirty = self.edits.as_ref().is_some_and(Edits::dirty);
                self.can_undo = self.edits.as_ref().is_some_and(Edits::can_undo);
                self.rebuild_preview();
                self.sync_inputs();
            }
        }
        match found {
            Some(found) => {
                self.found_block = Some(found.block);
                self.found_count = count as i32;
                self.start_note = "found".into();
            }
            None => self.start_note = "none".into(),
        }
    }

    // ---- Save and remove ----

    pub fn prepare_save(&mut self, without_logo: bool) -> SaveOutcome {
        if self.is_busy() {
            return SaveOutcome::Busy;
        }
        if self.edits.is_none() {
            return SaveOutcome::Nothing;
        }
        if without_logo
            && self
                .edits
                .as_ref()
                .is_some_and(|e| e.sig.fields.logo.is_some())
        {
            self.remove_logo();
        }
        let dirty = self.edits.as_ref().is_some_and(Edits::dirty);
        if !dirty && !without_logo {
            return SaveOutcome::Nothing;
        }
        let Some(sig) = self.edits.as_ref().map(|e| e.sig.clone()) else {
            return SaveOutcome::Nothing;
        };
        if is_empty_signature(&sig) {
            return self.make_save_request(Value::Null, Vec::new(), String::new(), true, &sig);
        }
        let (stored, pngs) = match stored_with_mail(&sig) {
            Ok(result) => result,
            Err(message) => return SaveOutcome::Error(message),
        };
        let mail = stored
            .get(sender::MAIL_HTML)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        self.make_save_request(stored, pngs, mail, false, &sig)
    }

    pub fn prepare_remove(&mut self) -> SaveOutcome {
        if self.is_busy() {
            return SaveOutcome::Busy;
        }
        let Some(sig) = self.edits.as_ref().map(|e| e.sig.clone()) else {
            return SaveOutcome::Nothing;
        };
        self.make_save_request(Value::Null, Vec::new(), String::new(), true, &sig)
    }

    fn make_save_request(
        &mut self,
        stored: Value,
        pngs: Vec<Vec<u8>>,
        mail: String,
        remove: bool,
        sig: &Signature,
    ) -> SaveOutcome {
        self.save_generation += 1;
        let generation = self.save_generation;
        let logo_bytes = self.picked_logo.as_ref().and_then(|picked| {
            sig.fields
                .logo
                .as_ref()
                .filter(|logo| logo.url == picked.url)
                .map(|_| picked.bytes.clone())
        });
        let made: Vec<Vec<u8>> = self
            .made_images
            .iter()
            .filter(|(url, _)| mail.contains(url.as_str()))
            .map(|(_, bytes)| bytes.clone())
            .collect();
        let text = if remove {
            String::new()
        } else {
            mailbox_signature::text_part(sig)
        };
        let request = SignatureSaveRequest {
            generation,
            account_id: self.account_id,
            address: self.address.clone(),
            stored,
            pngs,
            logo_bytes,
            made,
            remove,
            text,
        };
        self.active_save = Some(request.clone());
        self.saving = true;
        self.notice = None;
        SaveOutcome::Saved(request)
    }

    /// Runs a real save on the mail runtime; the result comes back through `poll_async`.
    pub fn spawn_save(&mut self, request: SignatureSaveRequest) {
        let generation = request.generation;
        let Some(service) = mailbox_app_core::service::started() else {
            let _ = self.finish_save(
                generation,
                Err("Mailbox is not ready to save the signature yet.".into()),
            );
            return;
        };
        let slot = self.save_slot.clone();
        service.spawn(async move {
            let result = save_with_service(service, &request).await;
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(SaveDone { generation, result });
            }
        });
    }

    /// Applies a save result. True when it belongs to the current save.
    pub fn finish_save(&mut self, generation: u64, result: Result<(), String>) -> bool {
        if generation != self.save_generation {
            return false;
        }
        self.saving = false;
        match result {
            Ok(()) => {
                let request = self.active_save.take();
                if let Some(edits) = self.edits.as_mut() {
                    if request.as_ref().is_some_and(|r| !r.remove) {
                        edits.saved = Some(edits.sig.clone());
                    } else {
                        edits.saved = None;
                    }
                }
                self.dirty = self.edits.as_ref().is_some_and(Edits::dirty);
                self.can_undo = self.edits.as_ref().is_some_and(Edits::can_undo);
                if let Some(request) = request {
                    self.is_new = request.remove;
                    let sig = self.edits.as_ref().map(|e| &e.sig);
                    let for_replies = sig.map_or(true, |s| s.for_replies);
                    let above_quote = sig.map_or(true, |s| s.above_quote);
                    self.save_notice = Some(SignatureSaveNotice {
                        account_id: request.account_id,
                        address: request.address,
                        remove: request.remove,
                        text: request.text,
                        for_replies,
                        above_quote,
                    });
                }
                true
            }
            Err(message) => {
                self.active_save = None;
                self.notice = Some(message);
                true
            }
        }
    }

    pub fn take_save_notice(&mut self) -> Option<SignatureSaveNotice> {
        self.save_notice.take()
    }

    pub fn set_notice(&mut self, message: String) {
        self.notice = Some(message);
    }

    /// Drains AI progress, save results and sent-mail search results. True when anything changed.
    pub fn poll_async(&mut self) -> bool {
        let mut changed = false;
        let (step, log, stream, ai_done) = match self.ai_slot.lock() {
            Ok(mut slot) => (
                std::mem::take(&mut slot.step),
                std::mem::take(&mut slot.log),
                std::mem::take(&mut slot.stream),
                slot.done.take(),
            ),
            Err(_) => (String::new(), String::new(), String::new(), None),
        };
        if step != self.ai_step {
            self.ai_step = step;
            changed = true;
        }
        if log != self.ai_log {
            self.ai_log = log;
            changed = true;
        }
        if stream != self.ai_stream {
            self.ai_stream = stream;
            changed = true;
        }
        if let Some(done) = ai_done {
            if done.generation == self.ai_generation {
                self.apply_ai_result(done);
                changed = true;
            }
        }
        let save_done = self.save_slot.lock().ok().and_then(|mut slot| slot.take());
        if let Some(done) = save_done {
            if done.generation == self.save_generation {
                let _ = self.finish_save(done.generation, done.result);
                changed = true;
            }
        }
        let sent_done = self.sent_slot.lock().ok().and_then(|mut slot| slot.take());
        if let Some(done) = sent_done {
            if done.generation == self.open_generation {
                self.apply_sent_result(done.found, done.count);
                changed = true;
            }
        }
        let images_done = self.images_slot.lock().ok().and_then(|mut slot| slot.take());
        if let Some(done) = images_done {
            if done.generation == self.open_generation {
                for (url, data) in done.images {
                    self.known_images.insert(url, data);
                }
                self.rebuild_preview();
                changed = true;
            }
        }
        changed
    }
}

/// Host state that embeds [`SignatureEditorState`].
pub trait SignatureEditorHost: 'static {
    fn signature_editor(&self) -> &SignatureEditorState;
    fn signature_editor_mut(&mut self) -> &mut SignatureEditorState;

    fn signature_account_tone(&self) -> usize {
        1
    }

    fn signature_ai_config(&self) -> SignatureAiConfig {
        SignatureAiConfig::default()
    }

    fn signature_ai_enabled(&self) -> bool {
        self.signature_ai_config().enabled
    }

    /// Closes the signature window. A host with a shared window closes it here.
    fn signature_close(&mut self) {
        self.signature_editor_mut().close();
    }

    fn signature_ai_start(&mut self, words: Option<String>) {
        let config = self.signature_ai_config();
        let request = self.signature_editor_mut().begin_ai(words, &config);
        if let Some(request) = request {
            self.signature_editor_mut().spawn_ai(request);
        }
    }

    fn signature_enable_ai(&mut self) {}

    fn signature_save_request(&mut self, without_logo: bool) {
        match self.signature_editor_mut().prepare_save(without_logo) {
            SaveOutcome::Saved(request) => {
                let generation = request.generation;
                let _ = self.signature_editor_mut().finish_save(generation, Ok(()));
            }
            SaveOutcome::Error(message) => self.signature_editor_mut().set_notice(message),
            SaveOutcome::Busy | SaveOutcome::Nothing => {}
        }
    }

    fn signature_remove_request(&mut self) {
        match self.signature_editor_mut().prepare_remove() {
            SaveOutcome::Saved(request) => {
                let generation = request.generation;
                let _ = self.signature_editor_mut().finish_save(generation, Ok(()));
            }
            SaveOutcome::Error(message) => self.signature_editor_mut().set_notice(message),
            SaveOutcome::Busy | SaveOutcome::Nothing => {}
        }
    }
}

/// The stored form of `sig` with its mail HTML (`mail`), and the link icon PNGs to upload.
pub fn stored_with_mail(sig: &Signature) -> Result<(Value, Vec<Vec<u8>>), String> {
    let mut cache = preview::IconCache::default();
    let set = preview::icons(sig, &mut cache);
    let mail = crate::signature_images::mail_html(sig, &set)
        .ok_or_else(|| "The signature is too large. Mailbox takes at most 64 KB.".to_owned())?;
    let mut stored = sig.to_stored();
    if let Some(object) = stored.as_object_mut() {
        object.insert(sender::MAIL_HTML.into(), Value::String(mail));
    }
    Ok((stored, set.pngs))
}

fn website_url(sig: &Signature) -> String {
    sig.fields
        .links
        .iter()
        .find(|link| kind_of(&link.url) == LinkKind::Website)
        .map(|link| link.url.clone())
        .unwrap_or_default()
}

fn is_empty_signature(sig: &Signature) -> bool {
    sig.design != Design::Custom
        && sig.fields.name.trim().is_empty()
        && sig.fields.title.trim().is_empty()
        && sig.fields.company.trim().is_empty()
        && sig.fields.phone.trim().is_empty()
        && sig.fields.links.is_empty()
        && sig.fields.logo.is_none()
        && sig.html.trim().is_empty()
}

/// The images in a signature's HTML: the person's own HTML can show any `https:` image.
fn signature_html_images(sig: &Signature) -> Vec<String> {
    match sig.design {
        Design::Custom => mailbox_signature::remote_images(&sig.html),
        Design::Builtin(_) | Design::Ai => html_images(&sig.html),
    }
}

/// Every image the signature shows: the logo and the ones in its HTML.
fn image_urls(sig: &Signature) -> Vec<String> {
    let mut urls: Vec<String> = sig.fields.logo.iter().map(|l| l.url.clone()).collect();
    for url in signature_html_images(sig) {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

fn html_images(html: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(mailbox_signature::IMAGE_HOST) {
        let tail = &rest[at..];
        let end = tail.find(['"', '\'', ' ', '>']).unwrap_or(tail.len());
        let url = &tail[..end];
        if mailbox_signature::is_hosted_image(url) && !urls.iter().any(|u| u == url) {
            urls.push(url.to_owned());
        }
        rest = &tail[end..];
    }
    urls
}

fn ai_env(config: &SignatureAiConfig) -> mailbox_ai::Env {
    let work_root = mailbox_core::profile::home().join("ai");
    let env = if config.search_path.is_empty() {
        mailbox_ai::Env::new(work_root)
    } else {
        mailbox_ai::Env::with_search_path(
            work_root,
            std::env::split_paths(&config.search_path).collect(),
        )
    };
    let commands: HashMap<String, String> =
        serde_json::from_str(&config.commands).unwrap_or_default();
    commands
        .into_iter()
        .filter_map(|(id, command)| Some((mailbox_ai::AiBackend::from_id(&id)?, command)))
        .fold(env, |env, (backend, command)| {
            env.with_command(backend, &command)
        })
}

fn pick_backend(id: &str, env: &mailbox_ai::Env) -> mailbox_ai::AiBackend {
    mailbox_ai::AiBackend::from_id(id)
        .or_else(|| {
            mailbox_ai::AiBackend::ALL
                .into_iter()
                .find(|backend| env.program(*backend).is_ok())
        })
        .unwrap_or(mailbox_ai::AiBackend::ClaudeCode)
}

fn ai_error_text(
    backend: mailbox_ai::AiBackend,
    error: &mailbox_ai::AiError,
    thing: &str,
) -> String {
    use mailbox_ai::{AiError, FailKind};
    let name = backend.name();
    match error {
        AiError::NotInstalled => {
            format!(
                "Mailbox cannot start {name}. Install it, or correct its command in Settings › AI."
            )
        }
        AiError::NotSignedIn => {
            format!("{name} is not signed in. Sign in to it in a terminal, then try again.")
        }
        AiError::RateLimited { .. } => {
            format!("{name} reached its usage limit. Try again later.")
        }
        AiError::Overloaded { .. } => "The AI service is busy. Try again in a minute.".into(),
        AiError::Timeout { .. } => format!("{name} took too long to answer. Try again."),
        AiError::Failed(FailKind::Outdated) => {
            format!("{name} is too old for Mailbox. Update it, then try again.")
        }
        AiError::Failed(FailKind::PluginsEnabled) => match backend {
            mailbox_ai::AiBackend::Antigravity => format!(
                "{name} has hooks or plugins turned on. Mailbox does not run them. Disable plugins with `agy plugin disable` and remove hooks from `hooks.json`, then try again."
            ),
            _ => format!(
                "{name} has hooks or plugins turned on. Mailbox does not run them. Turn them off, then try again."
            ),
        },
        AiError::NoAnswer | AiError::InvalidAnswer(_) | AiError::Failed(FailKind::BadOutput) => {
            format!("{name} gave no {thing} Mailbox can use. Try again.")
        }
        _ => format!("{name} stopped with an error. Try again."),
    }
}

fn add_log(log: &str, line: &str) -> String {
    let mut log = log.to_owned();
    if log.len() > 64 << 10 {
        let cut = log.len() - (48 << 10);
        let cut = (cut..log.len())
            .find(|index| log.is_char_boundary(*index))
            .unwrap_or(log.len());
        log.drain(..cut);
    }
    if !log.is_empty() {
        log.push('\n');
    }
    log.push_str(line);
    log
}

fn make_run_folder(generation: u64) -> Option<std::path::PathBuf> {
    let root = mailbox_core::profile::home().join("ai").join("runs");
    std::fs::create_dir_all(&root).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let path = root.join(format!(
        "signature-{}-{}-{}",
        std::process::id(),
        generation,
        stamp
    ));
    std::fs::create_dir_all(&path).ok()?;
    Some(path)
}

async fn run_ai_request(
    request: SignatureAiRequest,
    slot: Arc<Mutex<AiSlot>>,
    stop_slot: Arc<Mutex<Option<mailbox_ai::StopHandle>>>,
) {
    let folder = if request.tools {
        make_run_folder(request.generation)
    } else {
        None
    };
    let mut task = request.task.clone();
    if let Some(folder) = folder.as_ref() {
        task = with_tools(task, folder.clone());
    }
    let driver = mailbox_ai::driver(request.backend, request.env.clone());
    let mut run = driver.run(task);
    if let Ok(mut stop) = stop_slot.lock() {
        *stop = Some(run.stop_handle());
    }
    let mut steps = mailbox_ai::steps::Steps::new(ANSWER_STEPS);
    let mut stream = String::new();
    let mut log = String::new();
    let mut finished = Err(mailbox_ai::AiError::Failed(mailbox_ai::FailKind::ToolError));
    while let Some(event) = run.next().await {
        if let Some(step) = steps.on(&event)
            && let Ok(mut slot) = slot.lock()
        {
            slot.step = step.to_owned();
        }
        match event {
            mailbox_ai::Event::Started => {
                log = add_log(&log, &format!("{} started.", request.backend.name()));
                if let Ok(mut slot) = slot.lock() {
                    slot.log = log.clone();
                }
            }
            mailbox_ai::Event::Tool { name, detail } => {
                log = add_log(&log, &format!("→ {name}  {detail}"));
                if let Ok(mut slot) = slot.lock() {
                    slot.log = log.clone();
                }
            }
            mailbox_ai::Event::ToolDone { ok, output } => {
                let output: String = output.chars().take(240).collect();
                log = add_log(&log, &format!("  {} {output}", if ok { "✓" } else { "✗" }));
                if let Ok(mut slot) = slot.lock() {
                    slot.log = log.clone();
                }
            }
            mailbox_ai::Event::Retrying { attempt, .. } => {
                log = add_log(
                    &log,
                    &format!(
                        "The provider is busy; {} tries again (try {attempt}).",
                        request.backend.name()
                    ),
                );
                if let Ok(mut slot) = slot.lock() {
                    slot.log = log.clone();
                }
            }
            mailbox_ai::Event::Delta(piece) => {
                stream.push_str(&piece);
                if stream.len() > STREAM_LIMIT + (8 << 10) {
                    let cut = stream.len() - STREAM_LIMIT;
                    let cut = (cut..stream.len())
                        .find(|index| stream.is_char_boundary(*index))
                        .unwrap_or(stream.len());
                    stream.drain(..cut);
                }
                if let Ok(mut slot) = slot.lock() {
                    slot.stream = stream.clone();
                }
            }
            mailbox_ai::Event::Activity => {}
            mailbox_ai::Event::Finished(result) => {
                finished = result;
                break;
            }
        }
    }
    if let Ok(mut stop) = stop_slot.lock() {
        *stop = None;
    }
    let (result, made) = match finished {
        Ok(mut answer) => {
            let report =
                images::resolve(&mut answer.value, folder.as_deref(), &request.remote).await;
            for note in &report.notes {
                log = add_log(&log, note);
            }
            log = add_log(&log, &format!("{} answered.", request.backend.name()));
            let result = read_answer_with(&answer.value, &request.base, &report.made)
                .map_err(|error| ai_error_text(request.backend, &error, "signature"));
            (result, report.made)
        }
        Err(error) => (
            Err(ai_error_text(request.backend, &error, "signature")),
            Vec::new(),
        ),
    };
    if let Ok(mut slot) = slot.lock() {
        slot.log = log;
        slot.stream = stream;
        slot.done = Some(SignatureAiResult {
            generation: request.generation,
            suggesting: request.suggesting,
            result,
            made,
        });
    }
    if let Some(folder) = folder {
        let _ = std::fs::remove_dir_all(folder);
    }
}

async fn save_with_service(
    service: &'static mailbox_app_core::service::Service,
    request: &SignatureSaveRequest,
) -> Result<(), String> {
    let account = mailbox_core::contract::model::AccountId(request.account_id as i64);
    if request.remove {
        return service
            .remove_signature(account, &request.address)
            .await
            .map_err(|error| error.to_string());
    }
    if request.logo_bytes.is_some() || !request.pngs.is_empty() || !request.made.is_empty() {
        if let Ok(key) = service.image_host_key().await {
            if let Ok(host) = mailbox_signature::HttpImageHost::new(&key) {
                use mailbox_signature::ImageHost;
                if let Some(bytes) = &request.logo_bytes {
                    let _ = host.upload(bytes.clone()).await;
                }
                for png in &request.pngs {
                    if host.upload(png.clone()).await.is_err() {
                        break;
                    }
                }
                for bytes in &request.made {
                    let _ = host.upload(bytes.clone()).await;
                }
            }
        }
    }
    service
        .save_designed_signature(account, &request.address, request.stored.clone())
        .await
        .map_err(|error| error.to_string())
}

// ---------------------------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------------------------

/// Renders the signature editor window content.
pub fn view<S: SignatureEditorHost + 'static>(s: &S, ctx: SignatureEditorContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let state = s.signature_editor();
    if !state.open || state.edits.is_none() {
        return col()
            .key("signature-editor-empty")
            .w_full()
            .h_full()
            .fill(p.canvas())
            .center()
            .child(
                text("No signature is open.")
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted()),
            );
    }
    let ai_on = s.signature_ai_enabled();
    let busy = state.is_busy();
    let editing = !state.saving;
    let mut root = col()
        .key("signature-editor")
        .w_full()
        .h_full()
        .fill(p.canvas());
    root = root.child(signature_header::<S>(s, p, scale));
    if let Some(notice) = &state.notice {
        root = root.child(
            row()
                .w_full()
                .px(metrics::space::S4)
                .py(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .fill(p.danger_soft())
                .child(icons::icon("alert", 14.0, p.danger()))
                .child(
                    text(notice.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.danger())
                        .wrap(),
                ),
        );
    }
    let mut body = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(canvas_pane::<S>(s, p, scale, ai_on, busy, editing));
    body = body.child(
        col()
            .key("signature-inspector")
            .w(300.0)
            .h_full()
            .fill(p.surface())
            .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
            .child(inspector::<S>(s, p, scale, busy, editing)),
    );
    root = root.child(body);
    root
}

fn signature_header<S: SignatureEditorHost + 'static>(s: &S, p: &Palette, scale: f32) -> El {
    let state = s.signature_editor();
    let title = if state.is_new {
        "New signature"
    } else {
        "Signature"
    };
    let busy = state.is_busy();
    let can_save = state.is_dirty() && !busy;
    let tone = s.signature_account_tone();
    let mut header = row()
        .w_full()
        .h(52.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line())
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title)
                        .font(typography::style("text-heading", scale))
                        .color(p.fg())
                        .truncate(),
                )
                .child(
                    row()
                        .gap(metrics::space::S1)
                        .center_y()
                        .child(primitives::account_dot(p, tone, 8.0))
                        .child(
                            text(state.address.clone())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_muted())
                                .truncate(),
                        ),
                ),
        )
        .child(
            primitives::button_with_icon(
                p,
                "undo",
                "Undo",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| {
                    state.signature_editor_mut().undo();
                },
            )
            .key("signature-undo")
            .disabled(!state.can_undo() || busy)
            .opacity(if !state.can_undo() || busy { 0.55 } else { 1.0 }),
        )
        .child(primitives::vertical_separator(p))
        .child(
            primitives::button(
                p,
                "Cancel",
                ButtonVariant::Ghost,
                ButtonSize::Md,
                |state: &mut S| state.signature_close(),
            )
            .key("signature-cancel"),
        )
        .child(
            primitives::button(
                p,
                if state.saving { "Saving…" } else { "Save" },
                ButtonVariant::Primary,
                ButtonSize::Md,
                |state: &mut S| state.signature_save_request(false),
            )
            .key("signature-save")
            .disabled(!can_save)
            .opacity(if can_save { 1.0 } else { 0.55 }),
        );
    if state.saving {
        header = header.child(
            text("Saving…")
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted()),
        );
    }
    header
}

fn canvas_pane<S: SignatureEditorHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    ai_on: bool,
    busy: bool,
    editing: bool,
) -> El {
    let state = s.signature_editor();
    let is_dark = state.dark_paper;
    let html_on = state.show_html;
    let mut pane = col()
        .key("signature-canvas")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(metrics::space::S2)
        .px(metrics::space::S4)
        .py(metrics::space::S3);
    let mut toolbar = row()
        .w_full()
        .gap(metrics::space::S1)
        .center_y()
        .child(seg_button::<S>(
            p,
            scale,
            "signature-paper-light",
            "Light",
            !is_dark,
            |state: &mut S| state.signature_editor_mut().dark_paper = false,
        ))
        .child(seg_button::<S>(
            p,
            scale,
            "signature-paper-dark",
            "Dark",
            is_dark,
            |state: &mut S| state.signature_editor_mut().dark_paper = true,
        ))
        .child(spacer())
        .child(seg_button::<S>(
            p,
            scale,
            "signature-html-toggle",
            "HTML",
            html_on,
            |state: &mut S| {
                let next = !state.signature_editor().show_html;
                state.signature_editor_mut().show_html = next;
            },
        ));
    if ai_on {
        toolbar = toolbar.child(seg_button::<S>(
            p,
            scale,
            "signature-log-toggle",
            "Log",
            state.show_log,
            |state: &mut S| {
                let next = !state.signature_editor().show_log;
                state.signature_editor_mut().show_log = next;
            },
        ));
    }
    pane = pane.child(toolbar);
    if html_on {
        pane = pane.child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(metrics::space::S3)
                .child(html_pane::<S>(s, p, scale, busy, editing))
                .child(preview_pane::<S>(s, p, scale, true).grow(1.0).min_h(0.0)),
        );
    } else {
        pane = pane.child(ai_row::<S>(s, p, scale, ai_on, busy));
        pane = pane.child(preview_pane::<S>(s, p, scale, false));
        if state.show_log {
            pane = pane.child(log_pane(p, scale, &state.ai_log, &state.ai_stream));
        }
        pane = pane.child(ai_bar::<S>(s, p, scale, ai_on, busy));
    }
    pane
}

fn seg_button<S: SignatureEditorHost + 'static>(
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &str,
    selected: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    primitives::button(
        p,
        label,
        if selected {
            ButtonVariant::Secondary
        } else {
            ButtonVariant::Ghost
        },
        ButtonSize::Sm,
        on_press,
    )
    .key(key)
    .checked(selected)
}

fn preview_pane<S: SignatureEditorHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    side: bool,
) -> El {
    let state = s.signature_editor();
    let preview_p = Palette::load(if state.dark_paper { "dark" } else { "light" });
    let html = if state.dark_paper {
        &state.preview_dark
    } else {
        &state.preview_light
    };
    let mut card = col()
        .key("signature-preview-card")
        .w_full()
        .max_w(if side { 600.0 } else { 600.0 })
        .min_h(0.0)
        .gap(metrics::space::S3);
    if html.trim().is_empty() {
        card = card.child(
            text("Start typing to see the preview.")
                .font(typography::style("text-body", scale))
                .color(preview_p.fg_muted()),
        );
    } else {
        card = card.child(crate::mail::html::render_html(
            &preview_p,
            "signature-preview",
            html,
            scale,
            true,
            0,
        ));
    }
    let mut stage = col()
        .key("signature-preview-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row().w_full().justify_center().child(
                col()
                    .key("signature-paper")
                    .w_full()
                    .max_w(560.0)
                    .padding(metrics::space::S6)
                    .gap(metrics::space::S3)
                    .radius(metrics::radius::LG)
                    .fill(preview_p.surface())
                    .border(1.0, preview_p.line())
                    .child(
                        text("Hi Sam,")
                            .font(typography::style("text-body", scale))
                            .color(preview_p.fg_muted()),
                    )
                    .child(
                        text("Thanks for the notes. I will send the new draft on Friday.")
                            .font(typography::style("text-body", scale))
                            .color(preview_p.fg_muted())
                            .wrap(),
                    )
                    .child(
                        text("Best,")
                            .font(typography::style("text-body", scale))
                            .color(preview_p.fg_muted()),
                    )
                    .child(card),
            ),
        );
    if !state.logo_error.is_empty() || state.logo_state == "failed" {
        stage = stage.child(
            row()
                .w_full()
                .gap(metrics::space::S1)
                .center_y()
                .child(icons::icon("alert", 13.0, p.danger()))
                .child(
                    text(format!("The logo did not load. {}", state.logo_error))
                        .font(typography::style("text-caption", scale))
                        .color(p.danger())
                        .wrap(),
                ),
        );
    }
    lists::vertical_scroll()
        .key("signature-preview-scroll")
        .child(col().w_full().padding(metrics::space::S3).child(stage))
}

fn html_pane<S: SignatureEditorHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    busy: bool,
    editing: bool,
) -> El {
    let state = s.signature_editor();
    let custom = state
        .edits
        .as_ref()
        .is_some_and(|e| e.sig.design == Design::Custom);
    let input = rune::text_input(&state.html_edit, typography::style("mono-query", scale))
        .key("signature-code")
        .label("Signature HTML")
        .role(a11y::TEXTBOX)
        .grow(1.0)
        .min_h(160.0)
        .color(p.fg())
        .return_inserts_newline(true)
        .read_only(!editing)
        .on_edit(|state: &mut S| &mut state.signature_editor_mut().html_edit)
        .on_input_change(|state: &mut S, _| {
            state.signature_editor_mut().commit_html();
        });
    let mut pane = col()
        .key("signature-html-pane")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(metrics::space::S2)
        .padding(metrics::space::S3)
        .radius(metrics::radius::LG)
        .fill(p.surface())
        .border(1.0, p.line());
    if !custom {
        pane = pane.child(
            row()
                .w_full()
                .gap(metrics::space::S1)
                .child(icons::icon("info", 13.0, p.fg_muted()))
                .child(
                    text("Mailbox edits the marked parts (data-hb). If you change the HTML, it becomes your own.")
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .wrap(),
                ),
        );
    }
    pane = pane.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(160.0)
            .padding(metrics::space::S2)
            .radius(metrics::radius::MD)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(input),
    );
    if custom {
        pane = pane.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .child(
                    text("The signature is your own HTML now.")
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .grow(1.0),
                )
                .child(
                    primitives::button(
                        p,
                        "Use a design again",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        |state: &mut S| {
                            state.signature_editor_mut().use_design_again();
                        },
                    )
                    .disabled(busy),
                ),
        );
    }
    pane
}

fn inspector<S: SignatureEditorHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    busy: bool,
    editing: bool,
) -> El {
    let state = s.signature_editor();
    let mut content = col()
        .key("signature-inspector-content")
        .w_full()
        .gap(metrics::space::S3)
        .px(metrics::space::S3)
        .py(metrics::space::S3);
    content = content.child(
        text("Design")
            .font(typography::style("text-label-sm", scale))
            .color(p.fg_muted()),
    );
    let mut designs = row().w_full().gap(metrics::space::S1);
    let design = state
        .edits
        .as_ref()
        .map(|e| edit::design_id(e.sig.design))
        .unwrap_or_default();
    let mut options: Vec<(&'static str, &'static str)> = Vec::new();
    if state.edits.as_ref().is_some_and(|e| e.ai_html.is_some()) {
        options.push(("ai", "Made by AI"));
    }
    options.extend([
        ("plain", "Text only"),
        ("side", "Logo beside"),
        ("top", "Logo above"),
    ]);
    for (id, label) in options {
        let selected = design == id;
        let id = id.to_string();
        let mut button = primitives::button(
            p,
            label,
            if selected {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            },
            ButtonSize::Sm,
            move |state: &mut S| {
                state.signature_editor_mut().set_design(&id);
            },
        );
        if selected {
            button = button.border(1.0, p.fg());
        }
        designs = designs.child(button.disabled(busy && !selected));
    }
    content = content.child(designs);
    content = content.child(primitives::separator(p));
    content = content.child(
        text("Colour")
            .font(typography::style("text-label-sm", scale))
            .color(p.fg_muted()),
    );
    let accent = state
        .edits
        .as_ref()
        .map(|e| edit::accent_id(e.sig.accent))
        .unwrap_or_default();
    let mut swatches = row().w_full().gap(metrics::space::S1).center_y();
    for preset in Preset::ALL {
        let id = preset.id();
        let selected = accent == id;
        let rgb = preset.color();
        let fill = Color::srgb_u8(rgb.r, rgb.g, rgb.b);
        let label = match id {
            "indigo" => "Indigo",
            "ink" => "Ink",
            "teal" => "Teal",
            "coral" => "Coral",
            "plum" => "Plum",
            "sky" => "Sky",
            _ => id,
        };
        let id_owned = id.to_string();
        let mut swatch = el()
            .key(format!("signature-accent-{id}"))
            .size(28.0, 28.0)
            .radius(14.0)
            .role("radio")
            .label(label)
            .checked(selected)
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .hover_fill(p.surface_hover())
            .on_press(move |state: &mut S| {
                state.signature_editor_mut().set_accent(&id_owned);
            })
            .child(el().size(20.0, 20.0).radius(10.0).fill(fill).border(
                if selected { 2.0 } else { 1.0 },
                if selected { p.fg() } else { p.line() },
            ));
        if busy {
            swatch = swatch.disabled(true).opacity(0.55);
        }
        swatches = swatches.child(swatch);
    }
    content = content.child(swatches);
    let color_input = rune::text_input(&state.custom_color, typography::style("mono-query", scale))
        .key("signature-custom-color")
        .label("Custom colour")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("#4f46e5 or oklch()", p.fg_subtle())
        .read_only(!editing)
        .on_edit(|state: &mut S| &mut state.signature_editor_mut().custom_color)
        .on_input_change(|state: &mut S, _| {
            state.signature_editor_mut().commit_custom_color();
        });
    content = content.child(
        col()
            .w_full()
            .gap(metrics::space::S1)
            .child(primitives::field_shell(
                p,
                color_input,
                !state.color_error.is_empty(),
            ))
            .child(
                text(if state.color_error.is_empty() {
                    "Custom colour: hex or oklch()."
                } else {
                    &state.color_error
                })
                .font(typography::style("text-caption", scale))
                .color(if state.color_error.is_empty() {
                    p.fg_subtle()
                } else {
                    p.danger()
                })
                .wrap(),
            ),
    );
    content = content.child(primitives::separator(p));
    content = content.child(
        text("Content")
            .font(typography::style("text-label-sm", scale))
            .color(p.fg_muted()),
    );
    content = content.child(side_input::<S>(
        s,
        p,
        scale,
        "signature-field-name",
        "Name",
        "Add a name",
        &state.name_edit,
        |state: &mut S| &mut state.signature_editor_mut().name_edit,
        |state: &mut S| {
            state.signature_editor_mut().commit_field("name");
        },
        !editing,
    ));
    content = content.child(side_input::<S>(
        s,
        p,
        scale,
        "signature-field-title",
        "Title",
        "Add a title",
        &state.title_edit,
        |state: &mut S| &mut state.signature_editor_mut().title_edit,
        |state: &mut S| {
            state.signature_editor_mut().commit_field("title");
        },
        !editing,
    ));
    content = content.child(side_input::<S>(
        s,
        p,
        scale,
        "signature-field-company",
        "Company",
        "Add a company",
        &state.company_edit,
        |state: &mut S| &mut state.signature_editor_mut().company_edit,
        |state: &mut S| {
            state.signature_editor_mut().commit_field("company");
        },
        !editing,
    ));
    content = content.child(
        col()
            .w_full()
            .gap(metrics::space::S1)
            .child(
                text("Email")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            )
            .child(
                text(state.address.clone())
                    .font(typography::style("text-control", scale))
                    .color(p.fg()),
            ),
    );
    content = content.child(side_input::<S>(
        s,
        p,
        scale,
        "signature-field-phone",
        "Phone",
        "Add a phone number",
        &state.phone_edit,
        |state: &mut S| &mut state.signature_editor_mut().phone_edit,
        |state: &mut S| {
            state.signature_editor_mut().commit_field("phone");
        },
        !editing,
    ));
    content = content.child(side_input::<S>(
        s,
        p,
        scale,
        "signature-field-website",
        "Website",
        "acme.example.com",
        &state.website_edit,
        |state: &mut S| &mut state.signature_editor_mut().website_edit,
        |state: &mut S| {
            state.signature_editor_mut().commit_website();
        },
        !editing,
    ));
    content = content.child(
        text("Links")
            .font(typography::style("text-label", scale))
            .color(p.fg()),
    );
    let link_style = state
        .edits
        .as_ref()
        .map(|e| match e.sig.link_style {
            LinkStyle::Icons => "icons",
            LinkStyle::Words => "words",
            LinkStyle::Both => "both",
        })
        .unwrap_or("icons");
    let mut style_row = row().w_full().gap(metrics::space::S1).center_y();
    for (id, label) in [("icons", "Icons"), ("words", "Words"), ("both", "Both")] {
        let id_owned = id.to_string();
        style_row = style_row.child(seg_button::<S>(
            p,
            scale,
            match id {
                "icons" => "signature-link-style-icons",
                "words" => "signature-link-style-words",
                _ => "signature-link-style-both",
            },
            label,
            link_style == id,
            move |state: &mut S| {
                state.signature_editor_mut().set_link_style(&id_owned);
            },
        ));
    }
    content = content.child(style_row);
    for index in 0..state.link_urls.len() {
        let url_edit = state.link_urls[index].clone();
        let type_label = state
            .edits
            .as_ref()
            .and_then(|e| e.sig.fields.links.get(index))
            .map(|link| edit::link_type(&link.url))
            .unwrap_or("Link");
        let mut link_row = col()
            .key(format!("signature-link-{index}"))
            .w_full()
            .gap(metrics::space::S1)
            .padding(metrics::space::S2)
            .radius(metrics::radius::MD)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(metrics::space::S1)
                    .child(
                        text(type_label.to_string())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted())
                            .grow(1.0),
                    )
                    .child(primitives::icon_button(
                        p,
                        "x",
                        format!("Remove {type_label}"),
                        false,
                        ButtonSize::Sm,
                        move |state: &mut S| {
                            state.signature_editor_mut().remove_link(index);
                        },
                    )),
            )
            .child(primitives::field_shell(
                p,
                rune::text_input(&url_edit, typography::style("text-control", scale))
                    .key(format!("signature-link-url-{index}"))
                    .label(format!("{type_label} address"))
                    .role(a11y::TEXTBOX)
                    .single_line()
                    .grow(1.0)
                    .color(p.fg())
                    .placeholder("Paste a link", p.fg_subtle())
                    .read_only(!editing)
                    .on_edit(move |state: &mut S| {
                        &mut state.signature_editor_mut().link_urls[index]
                    })
                    .on_input_change(move |state: &mut S, _| {
                        state.signature_editor_mut().commit_link_url(index);
                    }),
                false,
            ));
        if link_style != "icons" {
            let words_edit = state
                .link_words
                .get(index)
                .cloned()
                .unwrap_or_else(|| TextEdit::new(""));
            link_row = link_row.child(primitives::field_shell(
                p,
                rune::text_input(&words_edit, typography::style("text-control", scale))
                    .key(format!("signature-link-words-{index}"))
                    .label(format!("{type_label} words"))
                    .role(a11y::TEXTBOX)
                    .single_line()
                    .grow(1.0)
                    .color(p.fg())
                    .placeholder("Words", p.fg_subtle())
                    .read_only(!editing)
                    .on_edit(move |state: &mut S| {
                        &mut state.signature_editor_mut().link_words[index]
                    })
                    .on_input_change(move |state: &mut S, _| {
                        state.signature_editor_mut().commit_link_words(index);
                    }),
                false,
            ));
        }
        content = content.child(link_row);
    }
    content = content.child(
        primitives::button_with_icon(
            p,
            "plus",
            "Add a link",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |state: &mut S| {
                state.signature_editor_mut().add_link();
            },
        )
        .disabled(!editing),
    );
    content = content.child(primitives::separator(p));
    content = content.child(
        text("Logo")
            .font(typography::style("text-label-sm", scale))
            .color(p.fg_muted()),
    );
    let has_logo = state
        .edits
        .as_ref()
        .is_some_and(|e| e.sig.fields.logo.is_some());
    let mut logo_block = col().w_full().gap(metrics::space::S2);
    let mut logo_row = row().w_full().gap(metrics::space::S3).center_y();
    if has_logo {
        if let Some(bytes) = state.logo_preview_bytes() {
            if let Some(thumb) = logo_thumbnail(bytes) {
                logo_row = logo_row.child(thumb);
            }
        } else {
            logo_row = logo_row.child(
                el().size(48.0, 48.0)
                    .radius(metrics::radius::MD)
                    .center()
                    .fill(p.surface_hover())
                    .child(icons::icon("image", 18.0, p.fg_muted())),
            );
        }
        logo_row = logo_row.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(if state.logo_name.is_empty() {
                        "Logo".to_string()
                    } else {
                        state.logo_name.clone()
                    })
                    .font(typography::style("text-label", scale))
                    .color(p.fg())
                    .truncate(),
                )
                .child(
                    text(if state.logo_meta.is_empty() {
                        "PNG, JPEG or GIF, at most 1 MB".to_string()
                    } else {
                        state.logo_meta.clone()
                    })
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted())
                    .wrap(),
                ),
        );
    } else {
        logo_row = logo_row.child(
            el().size(48.0, 48.0)
                .radius(metrics::radius::MD)
                .center()
                .fill(p.surface_hover())
                .border(1.0, p.line())
                .child(icons::icon("image", 18.0, p.fg_muted())),
        );
        logo_row = logo_row.child(
            text("No logo")
                .font(typography::style("text-label", scale))
                .color(p.fg())
                .grow(1.0),
        );
    }
    logo_block = logo_block.child(logo_row);
    if !state.logo_error.is_empty() {
        logo_block = logo_block.child(
            row()
                .w_full()
                .gap(metrics::space::S1)
                .child(icons::icon("alert", 13.0, p.danger()))
                .child(
                    text(state.logo_error.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.danger())
                        .wrap(),
                ),
        );
    }
    let mut logo_buttons = row().w_full().gap(metrics::space::S1);
    logo_buttons = logo_buttons.child(tx_button::<S>(
        p,
        scale,
        "signature-logo-choose",
        if has_logo { "Replace" } else { "Upload a logo" },
        "image",
        ButtonVariant::Secondary,
        editing,
        |_state, tx| open_logo_dialog::<S>(tx),
    ));
    if has_logo {
        logo_buttons = logo_buttons.child(
            primitives::button(
                p,
                "Remove",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| {
                    state.signature_editor_mut().remove_logo();
                },
            )
            .disabled(!editing),
        );
    }
    logo_block = logo_block.child(logo_buttons);
    if has_logo {
        let size = state
            .edits
            .as_ref()
            .and_then(|e| e.sig.fields.logo.as_ref())
            .map(|l| match l.size {
                LogoSize::S => "s",
                LogoSize::M => "m",
                LogoSize::L => "l",
            })
            .unwrap_or("m");
        let mut size_row = row().w_full().gap(metrics::space::S1).center_y().child(
            text("Size")
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .grow(1.0),
        );
        for (id, label) in [("s", "S"), ("m", "M"), ("l", "L")] {
            let id_owned = id.to_string();
            size_row = size_row.child(seg_button::<S>(
                p,
                scale,
                match id {
                    "s" => "signature-logo-size-s",
                    "m" => "signature-logo-size-m",
                    _ => "signature-logo-size-l",
                },
                label,
                size == id,
                move |state: &mut S| {
                    state.signature_editor_mut().set_logo_size(&id_owned);
                },
            ));
        }
        logo_block = logo_block.child(size_row);
    }
    content = content.child(logo_block);
    if !state.is_new {
        content = content.child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .child(spacer())
                .child(
                    primitives::button_with_icon(
                        p,
                        "trash",
                        "Remove signature",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        |state: &mut S| state.signature_remove_request(),
                    )
                    .disabled(busy),
                ),
        );
    }
    lists::vertical_scroll()
        .key("signature-inspector-scroll")
        .child(content)
}

#[allow(clippy::too_many_arguments)]
fn side_input<S: SignatureEditorHost + 'static>(
    _s: &S,
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &str,
    placeholder: &str,
    edit: &TextEdit,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    on_change: impl Fn(&mut S) + 'static,
    read_only: bool,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_owned())
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder.to_owned(), p.fg_subtle())
        .read_only(read_only)
        .on_edit(access)
        .on_input_change(move |state: &mut S, _| on_change(state));
    col()
        .w_full()
        .gap(metrics::space::S1)
        .child(
            text(label.to_owned())
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted()),
        )
        .child(primitives::field_shell(p, input, false))
}

fn ai_row<S: SignatureEditorHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    ai_on: bool,
    busy: bool,
) -> El {
    let state = s.signature_editor();
    let mut row_el = row()
        .key("signature-ai-row")
        .w_full()
        .min_h(28.0)
        .gap(metrics::space::S1)
        .center_y();
    if state.is_ai_busy() {
        row_el = row_el
            .child(icons::icon("sparkle", 13.0, p.accent()))
            .child(
                text(if state.ai_phase == "changing" {
                    format!(
                        "Changing: “{}”{}",
                        state.ai_asked,
                        if state.ai_step.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", state.ai_step)
                        }
                    )
                } else {
                    let step = if state.ai_step.is_empty() {
                        format!("{} is writing a signature…", state.backend_name)
                    } else {
                        state.ai_step.clone()
                    };
                    step
                })
                .font(typography::style("text-label-sm", scale))
                .color(p.fg())
                .wrap(),
            );
    } else if state.ai_phase == "error" {
        row_el = row_el.child(icons::icon("alert", 13.0, p.danger())).child(
            text(state.ai_error.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg())
                .wrap(),
        );
    } else if !state.ai_label.is_empty() {
        row_el = row_el
            .child(icons::icon("sparkle", 13.0, p.accent()))
            .child(
                text(if state.ai_label == "changed" {
                    format!("Changed by AI · “{}”", state.ai_asked)
                } else {
                    "Suggested by AI".to_string()
                })
                .font(typography::style("text-label-sm", scale))
                .color(p.fg())
                .wrap(),
            )
            .child(spacer())
            .child(
                primitives::button(
                    p,
                    if state.ai_label == "suggested" {
                        "Try another"
                    } else {
                        "Undo"
                    },
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let label = state.signature_editor().ai_label.clone();
                        if label == "suggested" {
                            state.signature_ai_start(None);
                        } else {
                            state.signature_editor_mut().undo();
                        }
                    },
                )
                .disabled(busy),
            );
    } else if state.looking {
        row_el = row_el.child(
            text("Looking for your signature in your sent mail…")
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted()),
        );
    } else if !state.start_note.is_empty() {
        let note = match state.start_note.as_str() {
            "found" => format!(
                "Mailbox started from the signature in {} of your sent messages.",
                state.found_count
            ),
            _ => "Mailbox found no signature in your sent mail. It started from your name and company.".into(),
        };
        row_el = row_el.child(icons::icon("info", 13.0, p.fg_muted())).child(
            text(note)
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    } else if ai_on {
        row_el = row_el.child(
            text("Suggest with AI")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    row_el
}

fn ai_bar<S: SignatureEditorHost + 'static>(
    s: &S,
    p: &Palette,
    scale: f32,
    ai_on: bool,
    busy: bool,
) -> El {
    let state = s.signature_editor();
    if !ai_on {
        return row()
            .key("signature-ai-tip")
            .w_full()
            .min_h(44.0)
            .px(metrics::space::S3)
            .py(metrics::space::S2)
            .gap(metrics::space::S2)
            .center_y()
            .radius(metrics::radius::LG)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(icons::icon("sparkle", 14.0, p.accent()))
            .child(
                text("AI can suggest a signature and change it from a few words. AI is off.")
                    .font(typography::style("text-row", scale))
                    .color(p.fg_muted())
                    .wrap()
                    .grow(1.0),
            )
            .child(
                primitives::button(
                    p,
                    "Turn on AI",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut S| state.signature_enable_ai(),
                )
                .key("signature-turn-on-ai"),
            );
    }
    if state.is_ai_busy() {
        return row()
            .key("signature-ai-bar")
            .w_full()
            .min_h(44.0)
            .px(metrics::space::S3)
            .gap(metrics::space::S2)
            .center_y()
            .radius(metrics::radius::LG)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(
                text(if state.ai_phase == "changing" {
                    format!("Changing: “{}”", state.ai_asked)
                } else {
                    format!("{} is writing a signature…", state.backend_name)
                })
                .font(typography::style("text-control", scale))
                .color(p.fg_muted())
                .wrap()
                .grow(1.0),
            )
            .child(
                primitives::button(
                    p,
                    "Stop",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |state: &mut S| state.signature_editor_mut().stop_ai(),
                )
                .key("signature-ai-stop"),
            );
    }
    if state.ai_phase == "error" {
        return row()
            .key("signature-ai-bar")
            .w_full()
            .min_h(44.0)
            .px(metrics::space::S3)
            .gap(metrics::space::S2)
            .center_y()
            .radius(metrics::radius::LG)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(icons::icon("alert", 15.0, p.danger()))
            .child(
                text(state.ai_error.clone())
                    .font(typography::style("text-control", scale))
                    .color(p.fg())
                    .wrap()
                    .grow(1.0),
            )
            .child(
                primitives::button(
                    p,
                    "Try again",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let asked = state.signature_editor().ai_asked.clone();
                        if asked.trim().is_empty() {
                            state.signature_ai_start(None);
                        } else {
                            state.signature_ai_start(Some(asked));
                        }
                    },
                )
                .key("signature-ai-retry"),
            );
    }
    let prompt_empty = state.ai_prompt.text.trim().is_empty();
    let input = rune::text_input(&state.ai_prompt, typography::style("text-control", scale))
        .key("signature-ai-input")
        .label("Describe a change")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder("Describe a change", p.fg_subtle())
        .on_edit(|state: &mut S| &mut state.signature_editor_mut().ai_prompt)
        .on_submit(|state: &mut S, _| {
            let words = state.signature_editor().ai_prompt.text.trim().to_owned();
            if !words.is_empty() {
                state.signature_ai_start(Some(words));
            }
        });
    let mut bar = row()
        .key("signature-ai-bar")
        .w_full()
        .min_h(44.0)
        .px(metrics::space::S3)
        .gap(metrics::space::S2)
        .center_y()
        .radius(metrics::radius::LG)
        .fill(p.surface_raised())
        .border(1.0, p.line())
        .child(icons::icon("sparkle", 15.0, p.accent()))
        .child(input)
        .child(
            primitives::button_with_icon(
                p,
                "sparkle",
                "Suggest",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| state.signature_ai_start(None),
            )
            .key("signature-ai-suggest")
            .disabled(busy),
        )
        .child(
            primitives::button(
                p,
                "Change",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                |state: &mut S| {
                    let words = state.signature_editor().ai_prompt.text.trim().to_owned();
                    if !words.is_empty() {
                        state.signature_ai_start(Some(words));
                    }
                },
            )
            .key("signature-ai-change")
            .disabled(prompt_empty || busy)
            .opacity(if prompt_empty || busy { 0.55 } else { 1.0 }),
        );
    if state.ai_prompt.text.trim().is_empty() {
        bar = bar.child(
            text(state.backend_name.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    bar
}

fn log_pane(p: &Palette, scale: f32, log: &str, stream: &str) -> El {
    let mut col_el = col()
        .key("signature-ai-log")
        .w_full()
        .max_h(160.0)
        .min_h(0.0)
        .gap(metrics::space::S1)
        .padding(metrics::space::S3)
        .radius(metrics::radius::MD)
        .fill(p.surface())
        .border(1.0, p.line())
        .scroll(rune::ScrollSpec::default());
    if !log.trim().is_empty() {
        col_el = col_el.child(
            text(log.to_owned())
                .font(typography::style("mono-key", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    }
    if !stream.trim().is_empty() {
        col_el = col_el.child(
            text(stream.to_owned())
                .font(typography::style("mono-key", scale))
                .color(p.fg())
                .wrap(),
        );
    }
    col_el
}

#[allow(clippy::too_many_arguments)]
fn tx_button<S: SignatureEditorHost + 'static>(
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &str,
    icon_name: &str,
    variant: ButtonVariant,
    enabled: bool,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let fg = if !enabled {
        p.fg_disabled()
    } else {
        match variant {
            ButtonVariant::Primary => p.fg_on_primary(),
            ButtonVariant::Danger => p.danger(),
            _ => p.fg(),
        }
    };
    let fill = if !enabled {
        p.control_locked_fill()
    } else if variant == ButtonVariant::Primary {
        p.primary()
    } else {
        Color::TRANSPARENT
    };
    let border = if !enabled {
        p.control_locked()
    } else if variant == ButtonVariant::Danger {
        p.danger()
    } else {
        p.line_strong()
    };
    let mut button = row()
        .key(key)
        .h(metrics::size::CONTROL_SM)
        .px(metrics::space::S2)
        .gap(metrics::space::S1)
        .radius(metrics::radius::SM)
        .center_y()
        .role(a11y::BUTTON)
        .label(label.to_owned())
        .fill(fill)
        .border(1.0, border)
        .disabled(!enabled);
    if enabled {
        button = button
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .hover_fill(p.surface_hover())
            .press_fill(p.surface_pressed())
            .on_press(move |state: &mut S, tx: &mut rune::Tx| on_press(state, tx));
    }
    button.child(icons::icon(icon_name, 14.0, fg)).child(
        text(label.to_owned())
            .font(typography::style("text-label", scale))
            .color(fg),
    )
}

fn open_logo_dialog<S: SignatureEditorHost + 'static>(tx: &mut rune::Tx) {
    let options = rune::FileDialogOptions {
        title: "Choose a logo".into(),
        ..Default::default()
    }
    .filter("Images", &["png", "jpg", "jpeg", "gif"]);
    tx.open_file(options, |state: &mut S, result, _tx| match result {
        Ok(Some(path)) => state.signature_editor_mut().set_logo_path(&path),
        Ok(None) => {}
        Err(error) => {
            let message = format!("Mailbox could not open the file dialog: {error}");
            let editor = state.signature_editor_mut();
            editor.logo_state = "failed".into();
            editor.logo_error = message;
        }
    });
}

fn logo_thumbnail(bytes: &[u8]) -> Option<El> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<rune::ImageCache> = OnceLock::new();
    let _marker = rune::Pixels::new();
    let cache = CACHE.get_or_init(|| rune::ImageCache::new(std::sync::Arc::new(|| {})));
    let image = cache.load(bytes);
    let _ = image.wait();
    if !image.is_ready() {
        return None;
    }
    let pixels = image.pixels();
    Some(
        el().key("signature-logo-thumb")
            .size(48.0, 48.0)
            .radius(metrics::radius::MD)
            .clip_rounded(metrics::radius::MD)
            .pixels(pixels),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_signature::{Builtin, Fields, Signature};
    use serde_json::json;

    fn generated() -> Signature {
        let mut sig = Signature::builtin(
            Builtin::Plain,
            Fields {
                name: "Lina Haddad".into(),
                ..Fields::default()
            },
        );
        sig.design = Design::Ai;
        sig.html = "<div data-hb=\"name\">Lina Haddad</div>".into();
        sig.fields.title = "Designer".into();
        sig
    }

    #[test]
    fn open_edit_save_and_cancel() {
        let mut state = SignatureEditorState::default();
        state.open(7, "lina@acme.example.com", "Lina Haddad", None);
        assert!(state.open && state.is_new);
        assert!(state.set_field("title", "Head of Design"));
        assert!(state.set_field("company", "Acme Studio"));
        assert!(state.dirty);
        let sig = state.sig().unwrap();
        assert_eq!(sig.fields.name, "Lina Haddad");
        assert_eq!(sig.fields.title, "Head of Design");
        assert_eq!(sig.fields.company, "Acme Studio");

        let SaveOutcome::Saved(request) = state.prepare_save(false) else {
            panic!("no save request");
        };
        assert!(!request.remove);
        assert_eq!(request.stored["v"], 2);
        assert!(
            request.stored[sender::MAIL_HTML]
                .as_str()
                .unwrap()
                .contains("Lina Haddad")
        );
        assert!(state.saving);
        assert!(state.finish_save(request.generation, Ok(())));
        let notice = state.take_save_notice().expect("save notice");
        assert_eq!(notice.account_id, 7);
        assert!(notice.text.starts_with("Lina Haddad"));
        assert!(notice.text.contains("Head of Design"));
        assert!(!state.dirty);

        state.close();
        assert!(!state.open);
        assert!(state.edits.is_none());
    }

    #[test]
    fn loads_a_saved_signature_and_removes_it() {
        let saved = Signature::builtin(
            Builtin::Side,
            Fields {
                name: "Lina Haddad".into(),
                phone: "+1 555 0142".into(),
                ..Fields::default()
            },
        );
        let mut state = SignatureEditorState::default();
        state.open(7, "lina@acme.example.com", "", Some(saved.to_stored()));
        assert!(!state.is_new);
        assert_eq!(state.sig().unwrap().fields.phone, "+1 555 0142");
        assert_eq!(state.phone_edit.text, "+1 555 0142");

        let SaveOutcome::Saved(request) = state.prepare_remove() else {
            panic!("no remove request");
        };
        assert!(request.remove);
        assert!(state.finish_save(request.generation, Ok(())));
        let notice = state.take_save_notice().expect("remove notice");
        assert!(notice.remove);
        assert!(notice.text.is_empty());
    }

    #[test]
    fn links_and_design_choices_update_the_signature() {
        let mut state = SignatureEditorState::default();
        state.open(1, "sam@example.com", "Sam Rivera", None);
        assert!(state.add_link());
        assert_eq!(state.link_urls.len(), 1);
        assert!(state.set_link(0, "linkedin.com/in/sam"));
        assert_eq!(
            state.sig().unwrap().fields.links[0].url,
            "linkedin.com/in/sam"
        );
        assert_eq!(
            state.edits.as_ref().unwrap().sig.fields.links[0].url,
            "linkedin.com/in/sam"
        );
        assert!(state.set_link_style("both"));
        assert!(state.set_link_words(0, "Sam on LinkedIn"));
        assert_eq!(
            state.sig().unwrap().fields.links[0].label.as_deref(),
            Some("Sam on LinkedIn")
        );
        assert!(state.set_design("top"));
        assert_eq!(state.sig().unwrap().design, Design::Builtin(Builtin::Top));
        assert!(state.set_accent("teal"));
        assert_eq!(state.sig().unwrap().accent, Accent::Preset(Preset::Teal));
        assert!(
            state.commit_custom_color() == false,
            "empty text does nothing"
        );
        state.custom_color = TextEdit::new("#2f8f5b");
        assert!(state.commit_custom_color());
        assert_eq!(
            state.sig().unwrap().accent,
            Accent::Custom(mailbox_signature::Rgb::new(0x2f, 0x8f, 0x5b))
        );
        assert!(state.remove_link(0));
        assert!(state.sig().unwrap().fields.links.is_empty());
        state.website_edit = TextEdit::new("acme.example.com");
        assert!(state.commit_website());
        assert_eq!(state.sig().unwrap().fields.links[0].url, "acme.example.com");
    }

    #[test]
    fn preview_is_built_for_light_and_dark_paper() {
        let mut state = SignatureEditorState::default();
        state.open(1, "lina@acme.example.com", "Lina Haddad", None);
        assert!(state.set_field("title", "Head of Design"));
        assert!(state.set_design("side"));
        assert!(state.preview_light.contains("Lina Haddad"));
        assert!(state.preview_dark.contains("Lina Haddad"));
        assert!(state.preview_light.contains("data-hb=\"name\""));
        assert!(!state.preview_source.is_empty());
        assert!(state.preview_light.contains("Head of Design"));
    }

    #[test]
    fn logo_reads_and_replaces_the_logo() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(64u32.to_be_bytes());
        png.extend(32u32.to_be_bytes());
        png.extend([8, 6, 0, 0, 0]);
        let mut state = SignatureEditorState::default();
        state.open(1, "lina@acme.example.com", "Lina Haddad", None);
        assert!(state.apply_logo_bytes(png).is_ok());
        assert!(state.set_design("side"));
        let logo = state.sig().unwrap().fields.logo.clone().expect("logo");
        assert_eq!((logo.width, logo.height), (64, 32));
        assert!(state.logo_meta.contains("64 × 32"));
        assert!(state.preview_light.contains("data:image/png;base64,"));
        assert!(state.remove_logo());
        assert!(state.sig().unwrap().fields.logo.is_none());
    }

    #[test]
    fn ai_state_applies_a_generated_signature() {
        let mut state = SignatureEditorState::default();
        state.open(1, "lina@acme.example.com", "Lina Haddad", None);
        let off = SignatureAiConfig::default();
        assert!(state.begin_ai(None, &off).is_none());
        assert_eq!(state.ai_phase, "error");

        let config = SignatureAiConfig {
            enabled: true,
            backend: "claude".into(),
            ..Default::default()
        };
        let request = state.begin_ai(None, &config).expect("request");
        assert!(request.suggesting);
        assert_eq!(state.ai_phase, "suggesting");
        assert_eq!(state.backend_name, "Claude Code");

        let next = generated();
        if let Ok(mut slot) = state.ai_slot.lock() {
            slot.done = Some(SignatureAiResult {
                generation: request.generation,
                suggesting: true,
                result: Ok(next),
                made: Vec::new(),
            });
        }
        assert!(state.poll_async());
        assert_eq!(state.ai_phase, "idle");
        assert_eq!(state.ai_label, "suggested");
        assert_eq!(state.sig().unwrap().design, Design::Ai);
        assert_eq!(state.title_edit.text, "Designer");
        assert!(state.preview_light.contains("Lina Haddad"));

        let change = state
            .begin_ai(Some("make it blue".into()), &config)
            .expect("change");
        assert!(!change.suggesting);
        assert_eq!(state.ai_phase, "changing");
        state.stop_ai();
        assert_eq!(state.ai_phase, "idle");
        assert!(!state.poll_async());
        assert!(state.ai_error.is_empty());
    }

    #[test]
    fn sent_mail_fills_an_untouched_signature() {
        let mut state = SignatureEditorState::default();
        state.open(1, "lina@acme.example.com", "Lina Haddad", None);
        let found = mailbox_signature::sent::Found {
            block: "Lina Haddad\nHead of Design\nAcme".into(),
            fields: Fields {
                name: "Lina Haddad".into(),
                title: "Head of Design".into(),
                company: "Acme".into(),
                ..Fields::default()
            },
        };
        state.apply_sent_result(Some(found), 3);
        assert_eq!(state.start_note, "found");
        assert_eq!(state.found_count, 3);
        assert_eq!(state.sig().unwrap().fields.title, "Head of Design");
        assert_eq!(state.title_edit.text, "Head of Design");
    }

    #[test]
    fn custom_html_round_trips() {
        let mut state = SignatureEditorState::default();
        state.open(1, "lina@acme.example.com", "Lina Haddad", None);
        state.html_edit = TextEdit::new("<p>Lina</p>");
        assert!(state.commit_html());
        assert_eq!(state.sig().unwrap().design, Design::Custom);
        assert_eq!(state.sig().unwrap().html, "<p>Lina</p>");
        assert!(state.use_design_again());
        assert_ne!(state.sig().unwrap().design, Design::Custom);

        let stored = json!({
            "html": "<p>Old style</p>",
            "forNew": true,
            "forReplies": true,
            "aboveQuote": true
        });
        state.open(1, "lina@acme.example.com", "Lina Haddad", Some(stored));
        assert_eq!(state.sig().unwrap().design, Design::Custom);
        assert!(state.sig().unwrap().html.contains("Old style"));
    }
}
