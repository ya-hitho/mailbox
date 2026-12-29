//! Draft attachment preview model for compose files with local copy phases.

use mailbox_app_core::attachment_kind;
use mailbox_app_core::attachment_rules::runs_code;

use super::*;

/// Warning shown for a draft file that could run a program.
pub const CODE_RUNNING_WARNING: &str =
    "Mailbox does not open files that can run programs. You can save it.";

/// Phase of the private local copy a draft action needs first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftCopyPhase {
    None,
    Preparing,
    Ready,
    Failed,
}

impl DraftCopyPhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Preparing => "preparing",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "No local copy",
            Self::Preparing => "Preparing local copy…",
            Self::Ready => "Local copy ready",
            Self::Failed => "Could not prepare local copy",
        }
    }
}

/// One file attached to a draft. Bytes stay in the model; the host writes a private copy.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftAttachment {
    pub draft_id: String,
    pub file_id: String,
    pub name: String,
    pub mime: String,
    pub size_bytes: u64,
    pub kind: AttachmentKind,
    pub format: String,
    pub pages: usize,
    pub info: Option<FileInfo>,
    pub bytes: Option<Vec<u8>>,
    pub local_path: Option<String>,
    pub local_url: Option<String>,
    pub copy_phase: DraftCopyPhase,
    pub error: Option<String>,
    pub saved_path: Option<String>,
}

impl DraftAttachment {
    pub fn new(
        draft_id: impl Into<String>,
        file_id: impl Into<String>,
        name: impl Into<String>,
        mime: impl Into<String>,
        size_bytes: u64,
    ) -> Self {
        let name = name.into();
        let mime = mime.into();
        let base = Attachment::new(&name, &mime, size_bytes);
        Self {
            draft_id: draft_id.into(),
            file_id: file_id.into(),
            name: base.name,
            mime,
            size_bytes,
            kind: base.kind,
            format: base.format,
            pages: base.pages,
            info: base.info,
            bytes: None,
            local_path: None,
            local_url: None,
            copy_phase: DraftCopyPhase::None,
            error: None,
            saved_path: None,
        }
    }

    pub fn from_bytes(
        draft_id: impl Into<String>,
        file_id: impl Into<String>,
        name: impl Into<String>,
        mime: impl Into<String>,
        bytes: &[u8],
    ) -> Self {
        let name = name.into();
        let mime = mime.into();
        let base = Attachment::from_bytes(&name, &mime, bytes);
        Self {
            draft_id: draft_id.into(),
            file_id: file_id.into(),
            name: base.name,
            mime,
            size_bytes: base.size_bytes,
            kind: base.kind,
            format: base.format,
            pages: base.pages,
            info: base.info,
            bytes: Some(bytes.to_vec()),
            local_path: None,
            local_url: None,
            copy_phase: DraftCopyPhase::None,
            error: None,
            saved_path: None,
        }
    }

    pub fn from_attachment(
        attachment: &Attachment,
        draft_id: impl Into<String>,
        file_id: impl Into<String>,
    ) -> Self {
        let mut item = Self {
            draft_id: draft_id.into(),
            file_id: file_id.into(),
            name: attachment.name.clone(),
            mime: attachment.mime.clone(),
            size_bytes: attachment.size_bytes,
            kind: attachment.kind,
            format: attachment.format.clone(),
            pages: attachment.pages,
            info: attachment.info.clone(),
            bytes: attachment.bytes.clone(),
            local_path: attachment.local_path.clone(),
            local_url: None,
            copy_phase: DraftCopyPhase::None,
            error: None,
            saved_path: None,
        };
        if item.local_path.is_some() {
            item.copy_phase = DraftCopyPhase::Ready;
        }
        item
    }

    pub fn with_local_copy(
        mut self,
        path: impl Into<String>,
        url: impl Into<String>,
    ) -> Self {
        let path = path.into();
        self.local_url = Some(url.into());
        self.local_path = Some(path);
        self.copy_phase = DraftCopyPhase::Ready;
        self.error = None;
        self
    }

    pub fn with_copy_phase(mut self, phase: DraftCopyPhase) -> Self {
        self.copy_phase = phase;
        self
    }

    pub fn runs_code(&self) -> bool {
        runs_code(&self.name)
    }

    /// The honest warning for a file that can run programs.
    pub fn warning(&self) -> Option<String> {
        self.runs_code()
            .then(|| CODE_RUNNING_WARNING.to_string())
    }

    pub fn has_local_copy(&self) -> bool {
        self.copy_phase == DraftCopyPhase::Ready && self.local_path.is_some()
    }

    pub fn size_text(&self) -> String {
        format_size(self.size_bytes)
    }

    pub fn copy_label(&self) -> &'static str {
        self.copy_phase.label()
    }

    pub fn facts(&self) -> String {
        let mut parts = Vec::new();
        let format = self
            .info
            .as_ref()
            .map(|info| info.format.clone())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| self.format.clone());
        if !format.is_empty() {
            parts.push(format);
        }
        if self.kind == AttachmentKind::Image {
            if let Some(info) = &self.info {
                if info.width > 0 && info.height > 0 {
                    parts.push(format!("{} × {}", info.width, info.height));
                }
            }
        }
        if self.kind == AttachmentKind::Pdf && self.pages > 0 {
            parts.push(if self.pages == 1 {
                "1 page".to_string()
            } else {
                format!("{} pages", self.pages)
            });
        }
        parts.push(self.size_text());
        parts.join(" · ")
    }
}

/// A planned side effect for a draft attachment action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftIntent {
    None,
    PrepareLocalCopy {
        draft_id: String,
        file_id: String,
        name: String,
    },
    Save {
        draft_id: String,
        file_id: String,
        name: String,
        target: String,
        local_path: Option<String>,
    },
    SaveAll {
        items: Vec<DraftSaveItem>,
    },
    Open {
        draft_id: String,
        file_id: String,
        name: String,
        local_path: Option<String>,
        ask: bool,
    },
    Copy {
        draft_id: String,
        file_id: String,
        name: String,
        image: bool,
    },
    ShowInFolder {
        name: String,
        path: Option<String>,
    },
    Remove {
        index: usize,
        name: String,
    },
}

/// One item of a Save all request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftSaveItem {
    pub draft_id: String,
    pub file_id: String,
    pub name: String,
    pub target: String,
    pub local_path: Option<String>,
}

/// Preview state for the draft attachments of the compose window.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftAttachmentPreviewState {
    pub open: bool,
    pub draft_id: String,
    pub attachments: Vec<DraftAttachment>,
    pub selected: usize,
    pub zoom: f32,
    pub page: usize,
    pub pages: usize,
    pub rotation: i32,
    pub wrap_text: bool,
    pub shortcuts_open: bool,
    pub text: String,
    pub text_cut: bool,
    pub last_intent: DraftIntent,
    pub toast: Option<String>,
}

impl Default for DraftAttachmentPreviewState {
    fn default() -> Self {
        Self::new()
    }
}

impl DraftAttachmentPreviewState {
    pub fn new() -> Self {
        Self {
            open: false,
            draft_id: String::new(),
            attachments: Vec::new(),
            selected: 0,
            zoom: 1.0,
            page: 0,
            pages: 0,
            rotation: 0,
            wrap_text: true,
            shortcuts_open: false,
            text: String::new(),
            text_cut: false,
            last_intent: DraftIntent::None,
            toast: None,
        }
    }

    /// Demo draft files, including one program to show the warning.
    pub fn demo() -> Self {
        let items = vec![
            DraftAttachment::from_bytes(
                "draft-1",
                "file-1",
                "report.pdf",
                "application/pdf",
                DEMO_PDF,
            ),
            DraftAttachment::from_bytes(
                "draft-1",
                "file-2",
                "install.sh",
                "application/x-sh",
                b"#!/bin/sh\necho hello\n",
            ),
            DraftAttachment::from_bytes(
                "draft-1",
                "file-3",
                "notes.txt",
                "text/plain",
                DEMO_TEXT.as_bytes(),
            ),
        ];
        let mut state = Self::new();
        state.open_with("draft-1", items, 0);
        state
    }

    pub fn open_with(
        &mut self,
        draft_id: &str,
        attachments: Vec<DraftAttachment>,
        index: usize,
    ) -> bool {
        if attachments.is_empty() {
            self.attachments.clear();
            self.open = false;
            self.selected = 0;
            self.clear_content();
            return false;
        }
        self.draft_id = draft_id.to_string();
        self.attachments = attachments;
        self.selected = index.min(self.attachments.len() - 1);
        self.open = true;
        self.zoom = 1.0;
        self.rotation = 0;
        self.wrap_text = true;
        self.shortcuts_open = false;
        self.toast = None;
        self.last_intent = DraftIntent::None;
        self.load_content();
        true
    }

    pub fn close(&mut self) {
        self.open = false;
        self.shortcuts_open = false;
        self.toast = None;
        self.last_intent = DraftIntent::None;
    }

    pub fn selected_index(&self) -> Option<usize> {
        (self.selected < self.attachments.len()).then_some(self.selected)
    }

    pub fn current(&self) -> Option<&DraftAttachment> {
        self.attachments.get(self.selected)
    }

    pub fn selected_attachment(&self) -> Option<&DraftAttachment> {
        self.current()
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.attachments.len() {
            return false;
        }
        if self.selected != index {
            self.selected = index;
            self.zoom = 1.0;
            self.toast = None;
            self.load_content();
        }
        true
    }

    pub fn next(&mut self) -> bool {
        let len = self.attachments.len();
        if len < 2 {
            return false;
        }
        self.select((self.selected + 1) % len)
    }

    pub fn previous(&mut self) -> bool {
        let len = self.attachments.len();
        if len < 2 {
            return false;
        }
        self.select(if self.selected == 0 {
            len - 1
        } else {
            self.selected - 1
        })
    }

    pub fn mode(&self) -> PreviewMode {
        self.current()
            .map(|item| PreviewMode::of(item.kind))
            .unwrap_or(PreviewMode::Unsupported)
    }

    pub fn warning(&self) -> Option<String> {
        self.current().and_then(DraftAttachment::warning)
    }

    pub fn copy_phase(&self) -> DraftCopyPhase {
        self.current()
            .map(|item| item.copy_phase)
            .unwrap_or(DraftCopyPhase::None)
    }

    pub fn copy_label(&self) -> &'static str {
        self.copy_phase().label()
    }

    pub fn phase_label(&self) -> String {
        match self.current() {
            Some(item) => item.copy_label().to_string(),
            None => "No attachment".to_string(),
        }
    }

    pub fn set_copy_phase(&mut self, index: usize, phase: DraftCopyPhase) -> bool {
        let Some(item) = self.attachments.get_mut(index) else {
            return false;
        };
        item.copy_phase = phase;
        if phase == DraftCopyPhase::Ready && item.local_path.is_none() {
            item.local_path = Some(format!("/tmp/mailbox-draft/{}", item.name));
        }
        if phase != DraftCopyPhase::Failed {
            item.error = None;
        }
        true
    }

    pub fn mark_copy_ready(
        &mut self,
        index: usize,
        path: impl Into<String>,
        url: impl Into<String>,
    ) -> bool {
        let Some(item) = self.attachments.get_mut(index) else {
            return false;
        };
        item.local_path = Some(path.into());
        item.local_url = Some(url.into());
        item.copy_phase = DraftCopyPhase::Ready;
        item.error = None;
        true
    }

    pub fn mark_copy_failed(&mut self, index: usize, error: impl Into<String>) -> bool {
        let Some(item) = self.attachments.get_mut(index) else {
            return false;
        };
        item.copy_phase = DraftCopyPhase::Failed;
        item.error = Some(error.into());
        true
    }

    pub fn request_prepare_copy(&mut self, index: usize) -> DraftIntent {
        let Some(item) = self.attachments.get_mut(index) else {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        };
        if item.copy_phase == DraftCopyPhase::Ready || item.copy_phase == DraftCopyPhase::Preparing
        {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        }
        item.copy_phase = DraftCopyPhase::Preparing;
        item.error = None;
        let intent = DraftIntent::PrepareLocalCopy {
            draft_id: item.draft_id.clone(),
            file_id: item.file_id.clone(),
            name: item.name.clone(),
        };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    fn ensure_local(&mut self, index: usize) -> Result<(), DraftIntent> {
        let Some(item) = self.attachments.get(index) else {
            return Err(DraftIntent::None);
        };
        if item.copy_phase == DraftCopyPhase::Ready && item.local_path.is_some() {
            return Ok(());
        }
        if item.has_local_copy() {
            return Ok(());
        }
        let intent = self.request_prepare_copy(index);
        if intent == DraftIntent::None {
            let item = &self.attachments[index];
            return Ok(());
        }
        Err(intent)
    }

    pub fn request_save(&mut self, index: usize) -> DraftIntent {
        if index >= self.attachments.len() {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        }
        if let Err(intent) = self.ensure_local(index) {
            self.last_intent = intent.clone();
            return intent;
        }
        let item = &self.attachments[index];
        let target = default_save_target(&item.name);
        let intent = DraftIntent::Save {
            draft_id: item.draft_id.clone(),
            file_id: item.file_id.clone(),
            name: item.name.clone(),
            target,
            local_path: item.local_path.clone(),
        };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    pub fn request_save_all(&mut self) -> DraftIntent {
        if self.attachments.is_empty() {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        }
        for item in &mut self.attachments {
            if item.copy_phase == DraftCopyPhase::None
                || item.copy_phase == DraftCopyPhase::Failed
            {
                item.copy_phase = DraftCopyPhase::Preparing;
                item.error = None;
            }
        }
        let items = self
            .attachments
            .iter()
            .map(|item| DraftSaveItem {
                draft_id: item.draft_id.clone(),
                file_id: item.file_id.clone(),
                name: item.name.clone(),
                target: default_save_target(&item.name),
                local_path: item.local_path.clone(),
            })
            .collect();
        let intent = DraftIntent::SaveAll { items };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    pub fn request_open(&mut self, index: usize, ask: bool) -> DraftIntent {
        if index >= self.attachments.len() {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        }
        if self.attachments[index].runs_code() {
            self.last_intent = DraftIntent::None;
            self.toast = Some(CODE_RUNNING_WARNING.to_string());
            return DraftIntent::None;
        }
        if let Err(intent) = self.ensure_local(index) {
            self.last_intent = intent.clone();
            return intent;
        }
        let item = &self.attachments[index];
        let intent = DraftIntent::Open {
            draft_id: item.draft_id.clone(),
            file_id: item.file_id.clone(),
            name: item.name.clone(),
            local_path: item.local_path.clone(),
            ask,
        };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    pub fn request_open_with(&mut self, index: usize) -> DraftIntent {
        self.request_open(index, true)
    }

    pub fn request_copy(&mut self, index: usize) -> DraftIntent {
        if index >= self.attachments.len() {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        }
        if let Err(intent) = self.ensure_local(index) {
            self.last_intent = intent.clone();
            return intent;
        }
        let item = &self.attachments[index];
        let intent = DraftIntent::Copy {
            draft_id: item.draft_id.clone(),
            file_id: item.file_id.clone(),
            name: item.name.clone(),
            image: item.kind == AttachmentKind::Image,
        };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    pub fn request_show_in_folder(&mut self, index: usize) -> DraftIntent {
        let Some(item) = self.attachments.get(index) else {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        };
        if item.local_path.is_none() {
            self.last_intent = DraftIntent::None;
            self.toast = Some("Save this file first.".to_string());
            return DraftIntent::None;
        }
        let intent = DraftIntent::ShowInFolder {
            name: item.name.clone(),
            path: item.local_path.clone(),
        };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    pub fn request_remove(&mut self, index: usize) -> DraftIntent {
        if index >= self.attachments.len() {
            self.last_intent = DraftIntent::None;
            return DraftIntent::None;
        }
        let name = self.attachments[index].name.clone();
        self.attachments.remove(index);
        if self.attachments.is_empty() {
            self.open = false;
            self.selected = 0;
            self.clear_content();
        } else if self.selected >= self.attachments.len() {
            self.selected = self.attachments.len() - 1;
            self.load_content();
        } else if index < self.selected {
            self.selected -= 1;
        }
        let intent = DraftIntent::Remove { index, name };
        self.last_intent = intent.clone();
        self.toast = Some("Attachment removed.".to_string());
        intent
    }

    pub fn zoom_in(&mut self) -> bool {
        let next = (self.zoom * ZOOM_STEP).min(ZOOM_MAX);
        if (next - self.zoom).abs() < 0.0001 {
            return false;
        }
        self.zoom = next;
        true
    }

    pub fn zoom_out(&mut self) -> bool {
        let next = (self.zoom / ZOOM_STEP).max(ZOOM_MIN);
        if (next - self.zoom).abs() < 0.0001 {
            return false;
        }
        self.zoom = next;
        true
    }

    pub fn set_zoom(&mut self, zoom: f32) -> bool {
        if !zoom.is_finite() {
            return false;
        }
        let next = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (next - self.zoom).abs() < 0.0001 {
            return false;
        }
        self.zoom = next;
        true
    }

    pub fn zoom_reset(&mut self) -> bool {
        if (self.zoom - 1.0).abs() < 0.0001 {
            return false;
        }
        self.zoom = 1.0;
        true
    }

    pub fn is_fit(&self) -> bool {
        (self.zoom - 1.0).abs() < 0.0001
    }

    pub fn zoom_label(&self) -> String {
        format!("{}%", (self.zoom * 100.0).round() as u32)
    }

    pub fn rotate_cw(&mut self) -> bool {
        if self.mode() != PreviewMode::Image {
            return false;
        }
        self.rotation = (self.rotation + 90).rem_euclid(360);
        true
    }

    pub fn toggle_wrap(&mut self) -> bool {
        if !self.mode().is_text() {
            return false;
        }
        self.wrap_text = !self.wrap_text;
        true
    }

    pub fn toggle_shortcuts(&mut self) -> bool {
        self.shortcuts_open = !self.shortcuts_open;
        true
    }

    pub fn shortcut_rows(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("Esc", "Close preview"),
            ("Left / Right", "Previous or next file"),
            ("+ / -", "Zoom in or out"),
            ("0", "Fit to window"),
            ("R", "Rotate image"),
            ("W", "Wrap lines"),
            ("?", "Show or hide shortcuts"),
            ("Delete", "Remove attachment"),
        ]
    }

    pub fn handle_key(&mut self, event: &rune::KeyEvent) -> bool {
        if !self.open {
            return false;
        }
        match &event.key {
            rune::Key::Escape => {
                if self.shortcuts_open {
                    self.shortcuts_open = false;
                } else {
                    self.close();
                }
                true
            }
            rune::Key::Left => self.previous() || self.selected_index().is_some(),
            rune::Key::Right => self.next() || self.selected_index().is_some(),
            rune::Key::Delete | rune::Key::Backspace => {
                self.request_remove(self.selected) != DraftIntent::None
            }
            rune::Key::Text(text) => {
                if text.as_str() == "?" {
                    return self.toggle_shortcuts();
                }
                if event.mods.is_empty() {
                    match text.to_ascii_lowercase().as_str() {
                        "+" | "=" => self.zoom_in(),
                        "-" => self.zoom_out(),
                        "0" => self.zoom_reset(),
                        "r" => self.rotate_cw(),
                        "w" => self.toggle_wrap(),
                        _ => false,
                    }
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn clear_content(&mut self) {
        self.text.clear();
        self.text_cut = false;
        self.page = 0;
        self.pages = 0;
        self.rotation = 0;
    }

    fn load_content(&mut self) {
        self.clear_content();
        let Some(item) = self.current().cloned() else {
            return;
        };
        match PreviewMode::of(item.kind) {
            PreviewMode::Text => {
                let (text, cut) =
                    attachment_kind::text(item.bytes.as_deref().unwrap_or(&[]));
                self.text = text;
                self.text_cut = cut;
            }
            PreviewMode::Pdf => {
                self.pages = item.pages.max(1);
                self.page = 0;
            }
            _ => {}
        }
    }
}
