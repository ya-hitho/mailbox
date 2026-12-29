//! Previewer state, selection, zoom, pages, media, rotation, wrap and transfer intents.

use mailbox_app_core::attachment_kind;
use mailbox_app_core::message_attachments;

use super::*;

/// Playback state for audio and video previews.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaState {
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub muted: bool,
}

impl Default for MediaState {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaState {
    pub fn new() -> Self {
        Self {
            playing: false,
            position_ms: 0,
            duration_ms: 0,
            muted: false,
        }
    }

    pub fn toggle_play(&mut self) -> bool {
        if self.duration_ms > 0 && self.position_ms >= self.duration_ms && !self.playing {
            self.position_ms = 0;
        }
        self.playing = !self.playing;
        true
    }

    pub fn play(&mut self) -> bool {
        if self.playing {
            return false;
        }
        self.playing = true;
        true
    }

    pub fn pause(&mut self) -> bool {
        if !self.playing {
            return false;
        }
        self.playing = false;
        true
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        true
    }

    pub fn set_duration(&mut self, duration_ms: u64) -> bool {
        let duration = duration_ms;
        let changed = self.duration_ms != duration;
        self.duration_ms = duration;
        if self.duration_ms > 0 && self.position_ms > self.duration_ms {
            self.position_ms = self.duration_ms;
        }
        changed
    }

    pub fn seek(&mut self, position_ms: u64) -> bool {
        let next = if self.duration_ms > 0 {
            position_ms.min(self.duration_ms)
        } else {
            position_ms
        };
        if next == self.position_ms {
            return false;
        }
        self.position_ms = next;
        true
    }

    pub fn seek_relative(&mut self, delta_ms: i64) -> bool {
        let next = if delta_ms >= 0 {
            self.position_ms.saturating_add(delta_ms as u64)
        } else {
            self.position_ms.saturating_sub(delta_ms.unsigned_abs())
        };
        self.seek(next)
    }

    pub fn advance(&mut self, elapsed_ms: u64) -> bool {
        if !self.playing || elapsed_ms == 0 {
            return false;
        }
        let next = self.position_ms.saturating_add(elapsed_ms);
        if self.duration_ms > 0 && next >= self.duration_ms {
            self.position_ms = self.duration_ms;
            self.playing = false;
        } else {
            self.position_ms = next;
        }
        true
    }

    pub fn position_share(&self) -> f32 {
        if self.duration_ms == 0 {
            0.0
        } else {
            (self.position_ms as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
        }
    }

    pub fn position_label(&self) -> String {
        clock_text(self.position_ms)
    }

    pub fn duration_label(&self) -> String {
        clock_text(self.duration_ms)
    }

    pub fn time_label(&self) -> String {
        format!("{} / {}", self.position_label(), self.duration_label())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewState {
    pub open: bool,
    pub attachments: Vec<Attachment>,
    pub selected: usize,
    pub offline: bool,
    pub busy: bool,
    pub retry_at: String,
    pub zoom: f32,
    pub page: usize,
    pub pages: usize,
    pub text: String,
    pub text_cut: bool,
    pub mail: Option<MailPreview>,
    pub last_intent: Intent,
    pub toast: Option<String>,
    pub rotation: i32,
    pub wrap_text: bool,
    pub media: MediaState,
    pub shortcuts_open: bool,
    pub last_save_all: Vec<SaveRequest>,
    /// The message the previewed attachments came from, for fetching missing parts.
    pub message_id: Option<String>,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewState {
    pub fn new() -> Self {
        Self {
            open: false,
            attachments: Vec::new(),
            selected: 0,
            offline: false,
            busy: false,
            retry_at: String::new(),
            zoom: 1.0,
            page: 0,
            pages: 0,
            text: String::new(),
            text_cut: false,
            mail: None,
            last_intent: Intent::None,
            toast: None,
            rotation: 0,
            wrap_text: true,
            media: MediaState::new(),
            shortcuts_open: false,
            last_save_all: Vec::new(),
            message_id: None,
        }
    }

    /// Re-read the selected attachment's bytes into the preview content (text, mail, PDF pages).
    pub fn refresh_content(&mut self) {
        self.load_content();
    }

    /// Opens the previewer with the demo attachments, on the first file.
    pub fn demo() -> Self {
        let mut state = Self::new();
        state.open_with(demo_attachments(), 0);
        state
    }

    pub fn open_with(&mut self, attachments: Vec<Attachment>, index: usize) {
        if attachments.is_empty() {
            self.attachments.clear();
            self.open = false;
            self.selected = 0;
            self.clear_content();
            return;
        }
        let len = attachments.len();
        self.attachments = attachments;
        self.selected = index.min(len - 1);
        self.open = true;
        self.busy = false;
        self.retry_at.clear();
        self.zoom = 1.0;
        self.toast = None;
        self.last_intent = Intent::None;
        self.shortcuts_open = false;
        self.last_save_all.clear();
        self.rotation = 0;
        self.media = MediaState::new();
        self.load_content();
    }

    /// Opens the previewer for a message's attachments at the clicked index.
    pub fn open_for_message(&mut self, attachments: Vec<Attachment>, index: usize) -> bool {
        if attachments.is_empty() {
            self.open_with(attachments, 0);
            return false;
        }
        self.open_with(attachments, index);
        true
    }

    /// Closes the previewer and stops transfers the preview started.
    pub fn close(&mut self) {
        self.cancel_preview_downloads();
        self.open = false;
        self.busy = false;
        self.retry_at.clear();
        self.toast = None;
        self.last_intent = Intent::None;
        self.shortcuts_open = false;
    }

    fn cancel_preview_downloads(&mut self) {
        for attachment in &mut self.attachments {
            if !attachment.cached
                && matches!(
                    attachment.status,
                    AttachmentStatus::Pending | AttachmentStatus::Waiting | AttachmentStatus::Downloading
                )
            {
                attachment.status = AttachmentStatus::Idle;
                attachment.progress = None;
                attachment.save_pending = false;
            }
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        (self.selected < self.attachments.len()).then_some(self.selected)
    }

    pub fn selected_attachment(&self) -> Option<&Attachment> {
        self.attachments.get(self.selected)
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
        let index = (self.selected + 1) % len;
        self.select(index)
    }

    pub fn previous(&mut self) -> bool {
        let len = self.attachments.len();
        if len < 2 {
            return false;
        }
        let index = if self.selected == 0 {
            len - 1
        } else {
            self.selected - 1
        };
        self.select(index)
    }

    pub fn mode(&self) -> PreviewMode {
        self.selected_attachment()
            .map(|attachment| PreviewMode::of(attachment.kind))
            .unwrap_or(PreviewMode::Unsupported)
    }

    /// The previewer phase for the selected file, computed with app-core rules.
    pub fn phase(&self) -> PreviewPhase {
        match self.selected_attachment() {
            Some(attachment) => self.phase_of(attachment),
            None => PreviewPhase::Gone,
        }
    }

    pub fn phase_of(&self, attachment: &Attachment) -> PreviewPhase {
        if attachment.status == AttachmentStatus::Gone {
            return PreviewPhase::Gone;
        }
        if attachment.status == AttachmentStatus::Offline {
            return PreviewPhase::Offline;
        }
        if attachment.status == AttachmentStatus::Failed {
            return PreviewPhase::Failed;
        }
        if self.busy {
            return PreviewPhase::Busy;
        }
        if attachment.cached {
            if let Some(info) = &attachment.info {
                let local = local_phase_for(attachment, info);
                if local != PreviewPhase::Ready {
                    return local;
                }
            }
            if attachment.kind == AttachmentKind::Program {
                return PreviewPhase::Blocked;
            }
            if attachment.kind == AttachmentKind::Other {
                return PreviewPhase::Unsupported;
            }
            return PreviewPhase::Ready;
        }
        if self.offline {
            return PreviewPhase::Offline;
        }
        if attachment.size_bytes as f64 > PREVIEW_LIMIT
            && !matches!(
                attachment.status,
                AttachmentStatus::Pending | AttachmentStatus::Waiting | AttachmentStatus::Downloading
            )
        {
            return PreviewPhase::TooLarge;
        }
        if attachment.kind == AttachmentKind::Program {
            return PreviewPhase::Blocked;
        }
        if attachment.kind == AttachmentKind::Other {
            return PreviewPhase::Unsupported;
        }
        PreviewPhase::Loading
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

    /// Fit-to-window alias used by the preview controls.
    pub fn fit(&mut self) -> bool {
        self.zoom_reset()
    }

    /// Sets the scale to 100%.
    pub fn actual_size(&mut self) -> bool {
        self.set_zoom(1.0)
    }

    pub fn is_fit(&self) -> bool {
        (self.zoom - 1.0).abs() < 0.0001
    }

    pub fn zoom_percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    pub fn zoom_label(&self) -> String {
        format!("{}%", self.zoom_percent())
    }

    /// Rotates the selected image clockwise by 90 degrees.
    pub fn rotate_cw(&mut self) -> bool {
        if self.mode() != PreviewMode::Image || self.phase() != PreviewPhase::Ready {
            return false;
        }
        self.rotation = (self.rotation + 90).rem_euclid(360);
        true
    }

    /// Rotates the selected image counter-clockwise by 90 degrees.
    pub fn rotate_ccw(&mut self) -> bool {
        if self.mode() != PreviewMode::Image || self.phase() != PreviewPhase::Ready {
            return false;
        }
        self.rotation = (self.rotation + 270).rem_euclid(360);
        true
    }

    pub fn rotate_reset(&mut self) -> bool {
        if self.rotation == 0 {
            return false;
        }
        self.rotation = 0;
        true
    }

    pub fn rotation_degrees(&self) -> i32 {
        self.rotation
    }

    pub fn rotation_label(&self) -> String {
        format!("{}°", self.rotation)
    }

    pub fn toggle_wrap(&mut self) -> bool {
        if !matches!(self.mode(), PreviewMode::Text) {
            return false;
        }
        self.wrap_text = !self.wrap_text;
        true
    }

    pub fn set_wrap(&mut self, wrap: bool) -> bool {
        if self.wrap_text == wrap {
            return false;
        }
        self.wrap_text = wrap;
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
            ("PageUp / PageDown", "Previous or next page"),
            ("Home / End", "First or last page"),
            ("+ / -", "Zoom in or out"),
            ("0", "Fit to window"),
            ("1", "Actual size"),
            ("R", "Rotate image"),
            ("W", "Wrap lines"),
            ("Space", "Play or pause media"),
            ("[ / ]", "Seek media back or forward 5 seconds"),
            ("?", "Show or hide shortcuts"),
        ]
    }

    pub fn toggle_play(&mut self) -> bool {
        if !self.mode().is_media() {
            return false;
        }
        self.media.toggle_play()
    }

    pub fn set_media_duration(&mut self, duration_ms: u64) -> bool {
        self.media.set_duration(duration_ms)
    }

    pub fn seek_media(&mut self, position_ms: u64) -> bool {
        self.media.seek(position_ms)
    }

    pub fn seek_media_relative(&mut self, delta_ms: i64) -> bool {
        self.media.seek_relative(delta_ms)
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.media.toggle_mute()
    }

    pub fn media_position_share(&self) -> f32 {
        self.media.position_share()
    }

    pub fn media_time_label(&self) -> String {
        self.media.time_label()
    }

    pub fn media_play_label(&self) -> &'static str {
        if self.media.playing {
            "Pause"
        } else {
            "Play"
        }
    }

    pub fn page_count(&self) -> usize {
        self.pages.max(1)
    }

    pub fn page_label(&self) -> String {
        format!("Page {} of {}", self.page + 1, self.page_count())
    }

    pub fn go_to_page(&mut self, page: usize) -> bool {
        if self.mode() != PreviewMode::Pdf {
            return false;
        }
        let next = page.min(self.page_count() - 1);
        if next == self.page {
            return false;
        }
        self.page = next;
        true
    }

    pub fn next_page(&mut self) -> bool {
        let next = self.page + 1;
        self.go_to_page(next)
    }

    pub fn previous_page(&mut self) -> bool {
        if self.page == 0 {
            return false;
        }
        self.go_to_page(self.page - 1)
    }

    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
        if offline {
            if let Some(attachment) = self.attachments.get_mut(self.selected) {
                if !attachment.cached
                    && matches!(
                        attachment.status,
                        AttachmentStatus::Pending | AttachmentStatus::Waiting | AttachmentStatus::Downloading
                    )
                {
                    attachment.status = AttachmentStatus::Offline;
                    attachment.progress = None;
                    attachment.save_pending = false;
                }
            }
        } else if let Some(attachment) = self.attachments.get_mut(self.selected) {
            if attachment.status == AttachmentStatus::Offline && !attachment.cached {
                attachment.status = AttachmentStatus::Idle;
                attachment.error = None;
            }
        }
    }

    pub fn set_busy(&mut self, retry_at: &str) {
        self.busy = true;
        self.retry_at = retry_at.to_string();
    }

    pub fn clear_busy(&mut self) {
        self.busy = false;
        self.retry_at.clear();
    }

    /// Starts a preview download for the selected file when it is not here yet.
    pub fn request_download(&mut self) -> Intent {
        self.request_download_at(self.selected)
    }

    pub fn request_download_at(&mut self, index: usize) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if self.attachments[index].cached {
            self.last_intent = Intent::None;
            self.toast = None;
            return Intent::None;
        }
        if self.offline || self.attachments[index].status == AttachmentStatus::Offline {
            self.attachments[index].status = AttachmentStatus::Offline;
            self.attachments[index].progress = None;
            self.last_intent = Intent::None;
            self.toast = Some("Connect to the internet to download this file.".to_string());
            return Intent::None;
        }
        let name = {
            let attachment = &mut self.attachments[index];
            attachment.status = AttachmentStatus::Waiting;
            attachment.progress = Some(0.0);
            attachment.error = None;
            attachment.retry_kind = RetryKind::Fetch;
            attachment.retry_target = None;
            attachment.name.clone()
        };
        let intent = Intent::Download { name };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    /// Plans opening the selected file in the desktop, refusing programs and offline files.
    pub fn request_open(&mut self, ask: bool) -> Intent {
        self.request_open_at(self.selected, ask)
    }

    pub fn request_open_at(&mut self, index: usize, ask: bool) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if self.attachments[index].runs_code() {
            self.last_intent = Intent::None;
            self.toast = Some("Mailbox does not open files that can run programs.".to_string());
            return Intent::None;
        }
        if self.offline && !self.attachments[index].cached {
            self.last_intent = Intent::None;
            self.toast = Some("Connect to the internet to download this file.".to_string());
            return Intent::None;
        }
        let name = {
            let attachment = &mut self.attachments[index];
            attachment.retry_kind = RetryKind::Open;
            attachment.retry_target = None;
            if !attachment.cached {
                attachment.status = AttachmentStatus::Waiting;
                attachment.progress = Some(0.0);
                attachment.error = None;
            }
            attachment.name.clone()
        };
        let intent = Intent::Open { name, ask };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    /// Plans opening with the desktop chooser place holder.
    pub fn request_open_with(&mut self) -> Intent {
        self.request_open_with_at(self.selected)
    }

    pub fn request_open_with_at(&mut self, index: usize) -> Intent {
        self.request_open_at(index, true)
    }

    /// Plans saving the selected file, or downloading it first when needed.
    pub fn request_save(&mut self, target: &str) -> Intent {
        self.request_save_at(self.selected, target)
    }

    pub fn request_save_at(&mut self, index: usize, target: &str) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        let name = self.attachments[index].name.clone();
        let target = if target.trim().is_empty() {
            default_save_target(&name)
        } else {
            target.trim().to_string()
        };
        if self.offline && !self.attachments[index].cached {
            self.last_intent = Intent::None;
            self.toast = Some("Connect to the internet to download this file.".to_string());
            return Intent::None;
        }
        {
            let attachment = &mut self.attachments[index];
            attachment.retry_kind = RetryKind::Save;
            attachment.retry_target = Some(target.clone());
            attachment.save_pending = true;
            if !attachment.cached {
                attachment.status = AttachmentStatus::Waiting;
                attachment.progress = Some(0.0);
                attachment.error = None;
            }
        }
        let intent = Intent::Save { name, target };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    /// Plans saving every attachment in the message.
    pub fn request_save_all(&mut self) -> Intent {
        if self.attachments.is_empty() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if self.offline
            && self
                .attachments
                .iter()
                .any(|attachment| !attachment.cached)
        {
            self.last_intent = Intent::None;
            self.toast = Some("Connect to the internet to download this file.".to_string());
            return Intent::None;
        }
        let mut requests = Vec::new();
        for attachment in &mut self.attachments {
            let target = default_save_target(&attachment.name);
            attachment.retry_kind = RetryKind::Save;
            attachment.retry_target = Some(target.clone());
            attachment.save_pending = true;
            if !attachment.cached {
                attachment.status = AttachmentStatus::Waiting;
                attachment.progress = Some(0.0);
                attachment.error = None;
            }
            requests.push(SaveRequest {
                name: attachment.name.clone(),
                target,
            });
        }
        self.last_save_all = requests.clone();
        let intent = Intent::SaveAll { requests };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    pub fn save_all_requests(&self) -> &[SaveRequest] {
        &self.last_save_all
    }

    /// Copies a cached file, or plans the fetch it needs first.
    pub fn request_copy(&mut self) -> Intent {
        self.request_copy_at(self.selected)
    }

    pub fn request_copy_at(&mut self, index: usize) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if self.attachments[index].cached {
            let attachment = &self.attachments[index];
            let intent = Intent::Copy {
                name: attachment.name.clone(),
                image: attachment.kind == AttachmentKind::Image,
            };
            self.last_intent = intent.clone();
            self.toast = None;
            return intent;
        }
        if self.offline {
            self.last_intent = Intent::None;
            self.toast = Some("Connect to the internet to download this file.".to_string());
            return Intent::None;
        }
        let name = {
            let attachment = &mut self.attachments[index];
            attachment.status = AttachmentStatus::Waiting;
            attachment.progress = Some(0.0);
            attachment.error = None;
            attachment.retry_kind = RetryKind::Fetch;
            attachment.retry_target = None;
            attachment.name.clone()
        };
        let intent = Intent::Download { name };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    /// Copies an image file, or plans its fetch first.
    pub fn request_copy_image(&mut self) -> Intent {
        self.request_copy_image_at(self.selected)
    }

    pub fn request_copy_image_at(&mut self, index: usize) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if self.attachments[index].kind != AttachmentKind::Image {
            self.last_intent = Intent::None;
            self.toast = Some("This file is not an image.".to_string());
            return Intent::None;
        }
        self.request_copy_at(index)
    }

    /// Plans showing a saved file in its folder.
    pub fn request_show_in_folder(&mut self) -> Intent {
        self.request_show_in_folder_at(self.selected)
    }

    pub fn request_show_in_folder_at(&mut self, index: usize) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        let attachment = &self.attachments[index];
        if attachment.local_path.is_none() && !attachment.saved
            && attachment.status != AttachmentStatus::Saved
        {
            self.last_intent = Intent::None;
            self.toast = Some("Save this file first.".to_string());
            return Intent::None;
        }
        let intent = Intent::ShowInFolder {
            name: attachment.name.clone(),
            path: attachment.local_path.clone(),
        };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    /// Retries the failed operation for the selected file.
    pub fn request_retry(&mut self) -> Intent {
        self.request_retry_at(self.selected)
    }

    pub fn request_retry_at(&mut self, index: usize) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if !matches!(
            self.attachments[index].status,
            AttachmentStatus::Failed | AttachmentStatus::Offline
        ) {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        if self.offline && self.attachments[index].status == AttachmentStatus::Offline {
            self.last_intent = Intent::None;
            self.toast = Some("Connect to the internet to download this file.".to_string());
            return Intent::None;
        }
        let (name, kind, target) = {
            let attachment = &mut self.attachments[index];
            attachment.status = AttachmentStatus::Waiting;
            attachment.progress = Some(0.0);
            attachment.error = None;
            (
                attachment.name.clone(),
                attachment.retry_kind,
                attachment.retry_target.clone(),
            )
        };
        let intent = Intent::Retry { name, kind, target };
        self.last_intent = intent.clone();
        self.toast = None;
        intent
    }

    /// Cancels an active download or pending save for one attachment.
    pub fn request_cancel_at(&mut self, index: usize) -> Intent {
        if index >= self.attachments.len() {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        let active = {
            let attachment = &self.attachments[index];
            matches!(
                attachment.status,
                AttachmentStatus::Pending | AttachmentStatus::Waiting | AttachmentStatus::Downloading
            ) || attachment.save_pending
        };
        if !active {
            self.last_intent = Intent::None;
            return Intent::None;
        }
        let name = {
            let attachment = &mut self.attachments[index];
            attachment.status = AttachmentStatus::Cancelled;
            attachment.progress = None;
            attachment.error = None;
            attachment.save_pending = false;
            attachment.retry_target = None;
            attachment.name.clone()
        };
        let intent = Intent::Cancel { name };
        self.last_intent = intent.clone();
        self.toast = Some("Transfer cancelled.".to_string());
        intent
    }

    pub fn request_cancel(&mut self) -> Intent {
        self.request_cancel_at(self.selected)
    }

    /// Availability of each action for one attachment.
    pub fn actions_for(&self, index: usize) -> AttachmentActions {
        let Some(attachment) = self.attachments.get(index) else {
            return AttachmentActions::default();
        };
        let phase = self.phase_of(attachment);
        let unavailable = matches!(phase, PreviewPhase::Offline | PreviewPhase::Gone)
            || (self.offline && !attachment.cached);
        let open_blocked_phase = matches!(
            phase,
            PreviewPhase::Offline
                | PreviewPhase::Gone
                | PreviewPhase::Blocked
                | PreviewPhase::Failed
                | PreviewPhase::Loading
                | PreviewPhase::Busy
        );
        let save = if attachment.save_pending {
            ActionState::Pending
        } else if unavailable {
            ActionState::Disabled
        } else {
            ActionState::Available
        };
        let save_all = if self.attachments.len() < 2 {
            ActionState::Hidden
        } else if self
            .attachments
            .iter()
            .any(|item| item.save_pending)
        {
            ActionState::Pending
        } else if self.offline && self.attachments.iter().any(|item| !item.cached) {
            ActionState::Disabled
        } else {
            ActionState::Available
        };
        let copy = if unavailable
            || matches!(phase, PreviewPhase::TooLarge | PreviewPhase::ImageTooLarge)
        {
            ActionState::Disabled
        } else {
            ActionState::Available
        };
        let copy_image = if attachment.kind != AttachmentKind::Image {
            ActionState::Hidden
        } else {
            copy
        };
        let open = if attachment.runs_code() || phase == PreviewPhase::Blocked {
            ActionState::Hidden
        } else if open_blocked_phase {
            ActionState::Disabled
        } else {
            ActionState::Available
        };
        let open_with = if attachment.runs_code() || phase == PreviewPhase::Blocked {
            ActionState::Hidden
        } else if open_blocked_phase {
            ActionState::Disabled
        } else {
            ActionState::Available
        };
        let show_in_folder = if attachment.local_path.is_some()
            || attachment.saved
            || attachment.status == AttachmentStatus::Saved
        {
            ActionState::Available
        } else {
            ActionState::Hidden
        };
        let retry = if matches!(
            attachment.status,
            AttachmentStatus::Failed | AttachmentStatus::Offline
        ) || matches!(phase, PreviewPhase::Failed | PreviewPhase::Offline)
        {
            if self.offline && attachment.status == AttachmentStatus::Offline {
                ActionState::Disabled
            } else {
                ActionState::Available
            }
        } else {
            ActionState::Hidden
        };
        let cancel = if matches!(
            attachment.status,
            AttachmentStatus::Pending | AttachmentStatus::Waiting | AttachmentStatus::Downloading
        ) || attachment.save_pending
        {
            ActionState::Available
        } else {
            ActionState::Hidden
        };
        AttachmentActions {
            save,
            save_all,
            copy,
            copy_image,
            open,
            open_with,
            show_in_folder,
            retry,
            cancel,
        }
    }

    pub fn actions(&self) -> AttachmentActions {
        self.actions_for(self.selected)
    }

    /// Updates download progress for the selected transfer.
    pub fn advance_progress(&mut self, share: f32) -> i32 {
        let Some(index) = self.selected_index() else {
            return -1;
        };
        let share = if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let attachment = &mut self.attachments[index];
        if matches!(
            attachment.status,
            AttachmentStatus::Pending | AttachmentStatus::Waiting | AttachmentStatus::Downloading
        ) {
            attachment.status = AttachmentStatus::Downloading;
            attachment.progress = Some(share);
            return (share * 100.0).round() as i32;
        }
        attachment.progress_percent()
    }

    /// Marks the selected download complete and loads its preview content.
    pub fn complete_download(&mut self) {
        let Some(index) = self.selected_index() else {
            return;
        };
        {
            let attachment = &mut self.attachments[index];
            let was_save = attachment.save_pending;
            attachment.cached = true;
            attachment.status = if was_save {
                attachment.saved = true;
                AttachmentStatus::Saved
            } else {
                AttachmentStatus::Idle
            };
            attachment.progress = None;
            attachment.error = None;
            attachment.save_pending = false;
        }
        self.load_content();
    }

    /// Marks the selected transfer failed, or offline when the reason is offline.
    pub fn fail_download(&mut self, reason: &str) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let offline = self.offline || reason == "offline";
        {
            let attachment = &mut self.attachments[index];
            attachment.progress = None;
            attachment.error = Some(reason.to_string());
            attachment.save_pending = false;
            attachment.status = if offline {
                AttachmentStatus::Offline
            } else {
                AttachmentStatus::Failed
            };
        }
        self.toast = Some(if offline {
            "Connect to the internet to download this file.".to_string()
        } else {
            "This file did not download.".to_string()
        });
    }

    /// Advances waiting transfers after the delay timer and reports whether anything changed.
    pub fn tick(&mut self, elapsed_ms: u64) -> bool {
        if elapsed_ms == 0 {
            return false;
        }
        let mut changed = false;
        for attachment in &mut self.attachments {
            if matches!(attachment.status, AttachmentStatus::Pending | AttachmentStatus::Waiting) {
                attachment.status = AttachmentStatus::Downloading;
                changed = true;
            }
        }
        if self.media.advance(elapsed_ms) {
            changed = true;
        }
        changed
    }

    /// Keyboard handling for the open previewer: Escape, arrows, Home/End, PageUp/PageDown,
    /// zoom, rotate, wrap, media, shortcuts panel.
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
            rune::Key::Home => self.go_to_page(0),
            rune::Key::End => self.go_to_page(self.page_count().saturating_sub(1)),
            rune::Key::PageUp => self.previous_page(),
            rune::Key::PageDown => self.next_page(),
            rune::Key::Text(text) => {
                if text.as_str() == "?" {
                    return self.toggle_shortcuts();
                }
                if text.as_str() == " " {
                    if self.mode().is_media() {
                        return self.toggle_play();
                    }
                    return false;
                }
                if text.as_str() == "[" {
                    return self.seek_media_relative(-5_000);
                }
                if text.as_str() == "]" {
                    return self.seek_media_relative(5_000);
                }
                if event.mods.is_empty() {
                    match text.to_ascii_lowercase().as_str() {
                        "+" | "=" => self.zoom_in(),
                        "-" => self.zoom_out(),
                        "0" => self.zoom_reset(),
                        "1" => self.actual_size(),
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
        self.mail = None;
        self.page = 0;
        self.pages = 0;
        self.rotation = 0;
        self.media = MediaState::new();
    }

    fn load_content(&mut self) {
        self.clear_content();
        let Some(attachment) = self.selected_attachment().cloned() else {
            return;
        };
        match PreviewMode::of(attachment.kind) {
            PreviewMode::Text => {
                let (text, cut) = attachment_kind::text(attachment.bytes.as_deref().unwrap_or(&[]));
                self.text = text;
                self.text_cut = cut;
            }
            PreviewMode::Mail => {
                let (text, _) = attachment_kind::text(attachment.bytes.as_deref().unwrap_or(&[]));
                self.mail = parse_mail(&text);
                self.text = text;
            }
            PreviewMode::Pdf => {
                self.pages = attachment.pages.max(1);
                self.page = 0;
            }
            PreviewMode::Audio | PreviewMode::Video => {
                self.media.duration_ms = attachment.duration_ms;
            }
            _ => {}
        }
    }
}

fn local_phase_for(attachment: &Attachment, info: &FileInfo) -> PreviewPhase {
    let json = format!(
        "{{\"kind\":\"{}\",\"damaged\":{},\"width\":{},\"height\":{}}}",
        attachment.kind.as_str(),
        if info.damaged { "true" } else { "false" },
        info.width,
        info.height
    );
    let value = message_attachments::parse_json_value(&json);
    PreviewPhase::from_app(message_attachments::local_preview_phase(&value))
}
