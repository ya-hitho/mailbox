//! Compose attachment tray, combined state, host trait and render context.

use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttachmentTray {
    pub items: Vec<Attachment>,
}

impl AttachmentTray {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Demo tray with three ready files.
    pub fn demo() -> Self {
        Self {
            items: vec![
                demo_ready("itinerary.pdf", "application/pdf", 84 * 1024, 3),
                demo_ready("photo.png", "image/png", 1820 * 1024, 0),
                demo_ready("notes.txt", "text/plain", DEMO_TEXT.len() as u64, 0),
            ],
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn contains(&self, name: &str) -> bool {
        let needle = name.trim();
        self.items
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(needle))
    }

    pub fn find(&self, name: &str) -> Option<&Attachment> {
        let needle = name.trim();
        self.items
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(needle))
    }

    /// Adds an attachment; rejects empty names, duplicates and a full tray.
    pub fn add(&mut self, attachment: Attachment) -> bool {
        let name = attachment.name.trim().to_string();
        if name.is_empty() || self.items.len() >= MAX_TRAY || self.contains(&name) {
            return false;
        }
        let mut attachment = attachment;
        attachment.name = name;
        self.items.push(attachment);
        true
    }

    pub fn add_named(&mut self, name: &str, mime: &str, size_bytes: u64) -> bool {
        self.add(Attachment::new(name, mime, size_bytes))
    }

    /// Adds a placeholder waiting for its upload or local copy.
    pub fn add_placeholder(&mut self, name: &str) -> bool {
        let mut attachment = Attachment::new(name, "", 0);
        attachment.status = AttachmentStatus::Waiting;
        attachment.progress = Some(0.0);
        self.add(attachment)
    }

    /// Adds the next unused "Attachment N.pdf" placeholder up to the limit.
    pub fn add_next_placeholder(&mut self) -> bool {
        for number in 1..=MAX_TRAY {
            let name = if number == 1 {
                "Attachment.pdf".to_string()
            } else {
                format!("Attachment {number}.pdf")
            };
            if !self.contains(&name) {
                return self.add_placeholder(&name);
            }
        }
        false
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.items.remove(index);
        true
    }

    pub fn remove_by_name(&mut self, name: &str) -> bool {
        let needle = name.trim();
        if let Some(index) = self
            .items
            .iter()
            .position(|item| item.name.eq_ignore_ascii_case(needle))
        {
            self.items.remove(index);
            true
        } else {
            false
        }
    }

    pub fn set_status(&mut self, name: &str, status: AttachmentStatus) -> bool {
        let needle = name.trim();
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|item| item.name.eq_ignore_ascii_case(needle))
        {
            item.status = status;
            if !matches!(status, AttachmentStatus::Waiting | AttachmentStatus::Downloading) {
                item.progress = None;
            }
            true
        } else {
            false
        }
    }

    pub fn set_progress(&mut self, name: &str, share: f32) -> bool {
        let needle = name.trim();
        let share = if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|item| item.name.eq_ignore_ascii_case(needle))
        {
            item.status = AttachmentStatus::Downloading;
            item.progress = Some(share);
            true
        } else {
            false
        }
    }
}

/// Combined state owned by the shell: the previewer, compose tray and draft preview.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentState {
    pub preview: PreviewState,
    pub tray: AttachmentTray,
    pub draft_preview: DraftAttachmentPreviewState,
}

impl Default for AttachmentState {
    fn default() -> Self {
        Self::new()
    }
}

impl AttachmentState {
    pub fn new() -> Self {
        Self {
            preview: PreviewState::new(),
            tray: AttachmentTray::new(),
            draft_preview: DraftAttachmentPreviewState::new(),
        }
    }

    /// Demo state with seeded attachments in both the previewer and the tray.
    pub fn demo() -> Self {
        Self {
            preview: PreviewState::demo(),
            tray: AttachmentTray::demo(),
            draft_preview: DraftAttachmentPreviewState::new(),
        }
    }

    /// Builds a state for one message attachment, opened at the clicked file.
    pub fn from_message_attachments(
        name: impl Into<String>,
        size: impl IntoAttachmentSize,
        mime: impl Into<String>,
        part: impl IntoAttachmentPart,
    ) -> Self {
        let mut state = Self::new();
        let attachment = Attachment::from_message_attachments(name, size, mime, part);
        state.preview.open_for_message(vec![attachment], 0);
        state
    }

    /// Opens the message's attachments at the clicked index instead of the demo list.
    pub fn open_for_message(&mut self, attachments: Vec<Attachment>, index: usize) -> bool {
        self.preview.open_for_message(attachments, index)
    }

    /// Opens the draft preview for the compose attachments at the clicked index.
    pub fn open_draft_preview(
        &mut self,
        draft_id: &str,
        attachments: Vec<DraftAttachment>,
        index: usize,
    ) -> bool {
        self.draft_preview
            .open_with(draft_id, attachments, index)
    }
}

/// Host state that embeds [`AttachmentState`]. The shell implements this for `State`.
///
/// Every default callback updates the attachment model and returns the planned intent. A
/// controller can override any callback to run real file system or dialog work.
pub trait AttachmentHost: 'static {
    fn attachment_state(&self) -> &AttachmentState;
    fn attachment_state_mut(&mut self) -> &mut AttachmentState;

    fn save_attachment(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_save_at(index, "")
    }

    fn save_all_attachments(&mut self) -> Intent {
        self.attachment_state_mut().preview.request_save_all()
    }

    fn copy_image(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_copy_image_at(index)
    }

    fn open_with(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_open_with_at(index)
    }

    fn show_in_folder(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_show_in_folder_at(index)
    }

    fn retry_attachment(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_retry_at(index)
    }

    fn cancel_attachment(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_cancel_at(index)
    }

    fn download_attachment(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_download_at(index)
    }

    fn open_attachment(&mut self, index: usize, ask: bool) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_open_at(index, ask)
    }

    fn copy_attachment(&mut self, index: usize) -> Intent {
        self.attachment_state_mut()
            .preview
            .request_copy_at(index)
    }

    fn close_attachment_preview(&mut self) {
        self.attachment_state_mut().preview.close();
    }

    fn select_attachment(&mut self, index: usize) -> bool {
        self.attachment_state_mut().preview.select(index)
    }

    fn next_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.next()
    }

    fn previous_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.previous()
    }

    fn next_page_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.next_page()
    }

    fn previous_page_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.previous_page()
    }

    fn zoom_in_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.zoom_in()
    }

    fn zoom_out_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.zoom_out()
    }

    fn fit_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.fit()
    }

    fn actual_size_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.actual_size()
    }

    fn rotate_image_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.rotate_cw()
    }

    fn toggle_wrap_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.toggle_wrap()
    }

    fn toggle_shortcuts_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.toggle_shortcuts()
    }

    fn toggle_media_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.toggle_play()
    }

    fn seek_media_attachment(&mut self, delta_ms: i64) -> bool {
        self.attachment_state_mut()
            .preview
            .seek_media_relative(delta_ms)
    }

    fn toggle_mute_attachment(&mut self) -> bool {
        self.attachment_state_mut().preview.toggle_mute()
    }

    fn add_tray_attachment(&mut self) -> bool {
        self.attachment_state_mut().tray.add_next_placeholder()
    }

    fn remove_tray_attachment(&mut self, index: usize) -> bool {
        self.attachment_state_mut().tray.remove(index)
    }

    fn open_tray_attachment(&mut self, index: usize) -> bool {
        let state = self.attachment_state_mut();
        let items = state.tray.items.clone();
        state.preview.open_for_message(items, index)
    }

    fn draft_prepare_copy(&mut self, index: usize) -> DraftIntent {
        self.attachment_state_mut()
            .draft_preview
            .request_prepare_copy(index)
    }

    fn draft_save(&mut self, index: usize) -> DraftIntent {
        self.attachment_state_mut().draft_preview.request_save(index)
    }

    fn draft_save_all(&mut self) -> DraftIntent {
        self.attachment_state_mut().draft_preview.request_save_all()
    }

    fn draft_open(&mut self, index: usize, ask: bool) -> DraftIntent {
        self.attachment_state_mut()
            .draft_preview
            .request_open(index, ask)
    }

    fn draft_open_with(&mut self, index: usize) -> DraftIntent {
        self.attachment_state_mut()
            .draft_preview
            .request_open_with(index)
    }

    fn draft_copy(&mut self, index: usize) -> DraftIntent {
        self.attachment_state_mut().draft_preview.request_copy(index)
    }

    fn draft_show_in_folder(&mut self, index: usize) -> DraftIntent {
        self.attachment_state_mut()
            .draft_preview
            .request_show_in_folder(index)
    }

    fn draft_remove(&mut self, index: usize) -> DraftIntent {
        self.attachment_state_mut()
            .draft_preview
            .request_remove(index)
    }

    fn draft_zoom_in(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.zoom_in()
    }

    fn draft_zoom_out(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.zoom_out()
    }

    fn draft_fit(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.zoom_reset()
    }

    fn draft_rotate(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.rotate_cw()
    }

    fn draft_toggle_wrap(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.toggle_wrap()
    }

    fn draft_toggle_shortcuts(&mut self) -> bool {
        self.attachment_state_mut()
            .draft_preview
            .toggle_shortcuts()
    }

    fn draft_select(&mut self, index: usize) -> bool {
        self.attachment_state_mut().draft_preview.select(index)
    }

    fn draft_next(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.next()
    }

    fn draft_previous(&mut self) -> bool {
        self.attachment_state_mut().draft_preview.previous()
    }

    fn open_draft_attachment(&mut self, index: usize) -> bool {
        let state = self.attachment_state_mut();
        if index >= state.draft_preview.attachments.len() {
            return false;
        }
        state.draft_preview.open = true;
        state.draft_preview.select(index)
    }

    fn close_draft_preview(&mut self) {
        self.attachment_state_mut().draft_preview.close();
    }
}

impl AttachmentHost for AttachmentState {
    fn attachment_state(&self) -> &AttachmentState {
        self
    }

    fn attachment_state_mut(&mut self) -> &mut AttachmentState {
        self
    }
}

/// Values the attachment views read from the shell.
#[derive(Clone, Copy)]
pub struct AttachmentContext<'a> {
    pub palette: &'a mailbox_ui_rune::Palette,
    pub text_scale: f32,
}

impl<'a> AttachmentContext<'a> {
    pub fn new(palette: &'a mailbox_ui_rune::Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale,
        }
    }
}

/// Alias for hosts that want to build a single message attachment.
pub fn message_attachment(
    name: impl Into<String>,
    size: impl IntoAttachmentSize,
    mime: impl Into<String>,
    part: impl IntoAttachmentPart,
) -> Attachment {
    Attachment::from_message_attachments(name, size, mime, part)
}
