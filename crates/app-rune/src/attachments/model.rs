//! Attachment metadata, kind, phase and fixture rules shared by the previewer and tray.

use mailbox_app_core::attachment_kind::{self, Kind};
use mailbox_app_core::attachment_rules::runs_code;
use mailbox_app_core::message_attachments;

use super::{DEMO_MAIL, DEMO_PDF, DEMO_PNG, DEMO_TEXT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentKind {
    Image,
    Pdf,
    Text,
    Code,
    Audio,
    Video,
    Mail,
    Program,
    Other,
}

impl AttachmentKind {
    pub fn from_app(kind: Kind) -> Self {
        match kind {
            Kind::Image => Self::Image,
            Kind::Pdf => Self::Pdf,
            Kind::Text => Self::Text,
            Kind::Code => Self::Code,
            Kind::Audio => Self::Audio,
            Kind::Video => Self::Video,
            Kind::Mail => Self::Mail,
            Kind::Program => Self::Program,
            Kind::Other => Self::Other,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Pdf => "pdf",
            Self::Text => "text",
            Self::Code => "code",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Mail => "mail",
            Self::Program => "program",
            Self::Other => "other",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Pdf => "PDF",
            Self::Text => "Text",
            Self::Code => "Code",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Mail => "Attached message",
            Self::Program => "Program",
            Self::Other => "File",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Pdf | Self::Text => "file",
            Self::Code => "code",
            Self::Audio => "volume",
            Self::Video => "play",
            Self::Mail => "mail",
            Self::Program => "shield",
            Self::Other => "file",
        }
    }
}

/// The declared kind of a file from its name and MIME type, via app-core.
pub fn kind_of(name: &str, mime: &str) -> AttachmentKind {
    AttachmentKind::from_app(attachment_kind::declared(name, mime))
}

/// Format a byte count for labels, matching the Mailbox compact style.
pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        return if kb >= 10.0 {
            format!("{kb:.0} KB")
        } else {
            format!("{kb:.1} KB")
        };
    }
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb < 1024.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{:.1} GB", mb / 1024.0)
    }
}

/// A part reference passed as text or as a message part number.
pub trait IntoAttachmentPart {
    fn into_part(self) -> String;
}

impl IntoAttachmentPart for String {
    fn into_part(self) -> String {
        self
    }
}

impl IntoAttachmentPart for &str {
    fn into_part(self) -> String {
        self.to_string()
    }
}

impl IntoAttachmentPart for u64 {
    fn into_part(self) -> String {
        self.to_string()
    }
}

impl IntoAttachmentPart for u32 {
    fn into_part(self) -> String {
        self.to_string()
    }
}

impl IntoAttachmentPart for usize {
    fn into_part(self) -> String {
        self.to_string()
    }
}

impl IntoAttachmentPart for i64 {
    fn into_part(self) -> String {
        self.to_string()
    }
}

impl IntoAttachmentPart for i32 {
    fn into_part(self) -> String {
        self.to_string()
    }
}

/// A size passed as bytes or as a human label such as "38 KB".
pub trait IntoAttachmentSize {
    fn into_size_bytes(self) -> u64;
}

impl IntoAttachmentSize for u64 {
    fn into_size_bytes(self) -> u64 {
        self
    }
}

impl IntoAttachmentSize for usize {
    fn into_size_bytes(self) -> u64 {
        self as u64
    }
}

impl IntoAttachmentSize for u32 {
    fn into_size_bytes(self) -> u64 {
        self as u64
    }
}

impl IntoAttachmentSize for i64 {
    fn into_size_bytes(self) -> u64 {
        self.max(0) as u64
    }
}

impl IntoAttachmentSize for i32 {
    fn into_size_bytes(self) -> u64 {
        self.max(0) as u64
    }
}

impl IntoAttachmentSize for &str {
    fn into_size_bytes(self) -> u64 {
        parse_size_label(self)
    }
}

impl IntoAttachmentSize for String {
    fn into_size_bytes(self) -> u64 {
        parse_size_label(&self)
    }
}

fn parse_size_label(text: &str) -> u64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let split = trimmed
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(trimmed.len());
    let (number, unit) = trimmed.split_at(split);
    let Ok(value) = number.trim().parse::<f64>() else {
        return number.trim().parse::<u64>().unwrap_or(0);
    };
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let multiplier = match unit.trim().to_ascii_lowercase().as_str() {
        "gb" | "gib" | "g" => 1024.0 * 1024.0 * 1024.0,
        "mb" | "mib" | "m" => 1024.0 * 1024.0,
        "kb" | "kib" | "k" => 1024.0,
        _ => 1.0,
    };
    (value * multiplier).round() as u64
}

/// The default save target for a file name, URL-encoded with app-core's helper.
pub fn default_save_target(name: &str) -> String {
    format!(
        "Downloads/{}",
        message_attachments::encode_uri_component(name.trim())
    )
}

/// Fixture bytes for a demo attachment name.
pub fn demo_bytes(name: &str) -> Vec<u8> {
    let ext = extension(name);
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => DEMO_PNG.to_vec(),
        "pdf" => DEMO_PDF.to_vec(),
        "eml" => DEMO_MAIL.as_bytes().to_vec(),
        "mp3" | "ogg" | "wav" => b"ID3\x04\x00\x00\x00\x00\x00\x00".to_vec(),
        "mp4" | "webm" | "mov" => b"\x00\x00\x00\x18ftypmp42".to_vec(),
        _ => DEMO_TEXT.as_bytes().to_vec(),
    }
}

fn extension(name: &str) -> String {
    let trimmed = name.trim().trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    trimmed
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Header inspection summary, filled from `attachment_kind::inspect`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileInfo {
    pub damaged: bool,
    pub format: String,
    pub width: u32,
    pub height: u32,
}

impl FileInfo {
    pub(crate) fn from_app(info: attachment_kind::Info) -> Self {
        Self {
            damaged: info.damaged,
            format: info.format,
            width: info.width,
            height: info.height,
        }
    }
}

/// Transfer and cache state of one attachment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentStatus {
    Idle,
    Pending,
    Waiting,
    Downloading,
    Ready,
    Saved,
    Failed,
    Offline,
    TooLarge,
    Unsupported,
    Cancelled,
    Gone,
}

/// The user-facing transfer state, aligned with the previewer cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferState {
    Pending,
    Downloading,
    Ready,
    Failed,
    Offline,
    TooLarge,
    Unsupported,
    Gone,
}

impl TransferState {
    pub const ALL: [Self; 8] = [
        Self::Pending,
        Self::Downloading,
        Self::Ready,
        Self::Failed,
        Self::Offline,
        Self::TooLarge,
        Self::Unsupported,
        Self::Gone,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Downloading => "downloading",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Offline => "offline",
            Self::TooLarge => "tooLarge",
            Self::Unsupported => "unsupported",
            Self::Gone => "gone",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Downloading => "Downloading",
            Self::Ready => "Ready",
            Self::Failed => "Download failed",
            Self::Offline => "Offline",
            Self::TooLarge => "Too large to preview",
            Self::Unsupported => "Cannot preview",
            Self::Gone => "Not on the server",
        }
    }

    pub const fn is_busy(self) -> bool {
        matches!(self, Self::Pending | Self::Downloading)
    }
}

/// Whether an action is shown and usable for one attachment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionState {
    Hidden,
    Disabled,
    Available,
    Pending,
    Done,
}

impl ActionState {
    pub const fn is_visible(self) -> bool {
        !matches!(self, Self::Hidden)
    }

    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Available)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Disabled => "disabled",
            Self::Available => "available",
            Self::Pending => "pending",
            Self::Done => "done",
        }
    }
}

/// Actions shared by the previewer bar, menus and cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentAction {
    Save,
    SaveAll,
    Copy,
    CopyImage,
    Open,
    OpenWith,
    ShowInFolder,
    Retry,
    Cancel,
}

impl AttachmentAction {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Save => "Save",
            Self::SaveAll => "Save all",
            Self::Copy => "Copy",
            Self::CopyImage => "Copy image",
            Self::Open => "Open in app",
            Self::OpenWith => "Open with…",
            Self::ShowInFolder => "Show in folder",
            Self::Retry => "Try again",
            Self::Cancel => "Cancel",
        }
    }
}

/// Availability of every attachment action for the selected file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachmentActions {
    pub save: ActionState,
    pub save_all: ActionState,
    pub copy: ActionState,
    pub copy_image: ActionState,
    pub open: ActionState,
    pub open_with: ActionState,
    pub show_in_folder: ActionState,
    pub retry: ActionState,
    pub cancel: ActionState,
}

impl Default for AttachmentActions {
    fn default() -> Self {
        Self {
            save: ActionState::Hidden,
            save_all: ActionState::Hidden,
            copy: ActionState::Hidden,
            copy_image: ActionState::Hidden,
            open: ActionState::Hidden,
            open_with: ActionState::Hidden,
            show_in_folder: ActionState::Hidden,
            retry: ActionState::Hidden,
            cancel: ActionState::Hidden,
        }
    }
}

impl AttachmentActions {
    pub fn state(&self, action: AttachmentAction) -> ActionState {
        match action {
            AttachmentAction::Save => self.save,
            AttachmentAction::SaveAll => self.save_all,
            AttachmentAction::Copy => self.copy,
            AttachmentAction::CopyImage => self.copy_image,
            AttachmentAction::Open => self.open,
            AttachmentAction::OpenWith => self.open_with,
            AttachmentAction::ShowInFolder => self.show_in_folder,
            AttachmentAction::Retry => self.retry,
            AttachmentAction::Cancel => self.cancel,
        }
    }
}

/// Which operation a failed attachment retries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryKind {
    Fetch,
    Open,
    Save,
}

/// One file in a Save all request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveRequest {
    pub name: String,
    pub target: String,
}

/// A planned side effect for the host adapter to execute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    None,
    Download { name: String },
    Open { name: String, ask: bool },
    Save { name: String, target: String },
    SaveAll { requests: Vec<SaveRequest> },
    Copy { name: String, image: bool },
    ShowInFolder { name: String, path: Option<String> },
    Cancel { name: String },
    Retry { name: String, kind: RetryKind, target: Option<String> },
}

/// Count PDF page objects without a PDF renderer. Most PDFs keep page dictionaries as plain
/// objects (`<< /Type /Page ... >>`), while compressed page trees may hide them; `None` then.
pub fn pdf_page_count(bytes: &[u8]) -> Option<usize> {
    if !bytes.starts_with(b"%PDF-") {
        return None;
    }
    let mut count = 0usize;
    let mut at = 0usize;
    let needle = b"/Type";
    while at + needle.len() <= bytes.len() {
        let Some(pos) = find_bytes(&bytes[at..], needle) else {
            break;
        };
        let mut i = at + pos + needle.len();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if bytes.get(i) == Some(&b'/') && bytes[i + 1..].starts_with(b"Page") {
            let after = bytes.get(i + 5).copied();
            if !after.is_some_and(|c| c.is_ascii_alphanumeric()) {
                count += 1;
            }
        }
        at += pos + needle.len();
    }
    (count > 0).then_some(count)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Decode an image's bytes to straight RGBA with Rune's image cache. Bounded to 16 MB so a
/// huge attachment never blocks the preview thread for long.
pub fn decode_image_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    use std::sync::{Arc, OnceLock};
    static CACHE: OnceLock<rune::ImageCache> = OnceLock::new();
    // A Pixels handle marks the image subsystem used so readback is available in this binary.
    let _marker = rune::Pixels::new();
    let cache = CACHE.get_or_init(|| rune::ImageCache::new(Arc::new(|| {})));
    let image = cache.load(bytes);
    let _ = image.wait();
    image.to_rgba()
}

/// Raw RGBA pixels supplied by the host or a test for the image view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl DecodedImage {
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.rgba.len() == self.width as usize * self.height as usize * 4
    }
}

/// Metadata and transfer state for one attachment.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub mime: String,
    pub size_bytes: u64,
    pub kind: AttachmentKind,
    pub status: AttachmentStatus,
    pub progress: Option<f32>,
    pub cached: bool,
    pub saved: bool,
    pub error: Option<String>,
    pub info: Option<FileInfo>,
    pub format: String,
    pub pages: usize,
    pub retry_kind: RetryKind,
    pub retry_target: Option<String>,
    pub part: String,
    pub local_path: Option<String>,
    pub bytes: Option<Vec<u8>>,
    pub decoded_image: Option<DecodedImage>,
    pub save_pending: bool,
    pub duration_ms: u64,
}

impl Attachment {
    pub fn new(name: &str, mime: &str, size_bytes: u64) -> Self {
        let kind = kind_of(name, mime);
        let format = extension(name).to_ascii_uppercase();
        Self {
            name: name.trim().to_string(),
            mime: mime.to_string(),
            size_bytes,
            kind,
            status: AttachmentStatus::Idle,
            progress: None,
            cached: false,
            saved: false,
            error: None,
            info: None,
            format,
            pages: if kind == AttachmentKind::Pdf { 1 } else { 0 },
            retry_kind: RetryKind::Fetch,
            retry_target: None,
            part: String::new(),
            local_path: None,
            bytes: None,
            decoded_image: None,
            save_pending: false,
            duration_ms: 0,
        }
    }

    /// Builds an attachment from a message attachment record: name, size, MIME type and part id.
    pub fn from_message_attachments(
        name: impl Into<String>,
        size: impl IntoAttachmentSize,
        mime: impl Into<String>,
        part: impl IntoAttachmentPart,
    ) -> Self {
        let name = name.into();
        let mime = mime.into();
        let mut attachment = Self::new(&name, &mime, size.into_size_bytes());
        attachment.part = part.into_part();
        attachment
    }

    /// Builds an attachment and inspects the bytes with app-core's header rules.
    pub fn from_bytes(name: &str, mime: &str, bytes: &[u8]) -> Self {
        let mut attachment = Self::new(name, mime, bytes.len() as u64);
        attachment.store_inspected_bytes(bytes);
        attachment.cached = true;
        attachment.status = AttachmentStatus::Idle;
        attachment
    }

    fn store_inspected_bytes(&mut self, bytes: &[u8]) {
        let info = attachment_kind::inspect(&self.name, &self.mime, bytes);
        self.kind = AttachmentKind::from_app(info.kind);
        self.format = info.format.clone();
        self.pages = if self.kind == AttachmentKind::Pdf {
            pdf_page_count(bytes).unwrap_or(1)
        } else {
            0
        };
        self.info = Some(FileInfo::from_app(info));
        if self.kind == AttachmentKind::Image {
            if let Some((width, height, rgba)) = decode_image_rgba(bytes) {
                self.decoded_image = Some(DecodedImage {
                    width,
                    height,
                    rgba,
                });
            }
        }
        self.bytes = Some(bytes.to_vec());
    }

    pub fn with_part(mut self, part: impl Into<String>) -> Self {
        self.part = part.into();
        self
    }

    pub fn with_local_path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        self.local_path = (!path.trim().is_empty()).then_some(path);
        if self.local_path.is_some() {
            self.cached = true;
            self.status = AttachmentStatus::Idle;
            self.progress = None;
            self.error = None;
        }
        self
    }

    pub fn with_bytes(mut self, bytes: &[u8]) -> Self {
        if self.size_bytes == 0 {
            self.size_bytes = bytes.len() as u64;
        }
        self.store_inspected_bytes(bytes);
        self.cached = true;
        self.status = AttachmentStatus::Idle;
        self.progress = None;
        self.error = None;
        self
    }

    pub fn with_decoded_image(mut self, width: u32, height: u32, rgba: Vec<u8>) -> Self {
        self.decoded_image = Some(DecodedImage {
            width,
            height,
            rgba,
        });
        self
    }

    pub fn with_status(mut self, status: AttachmentStatus) -> Self {
        self.status = status;
        self
    }

    pub fn with_kind(mut self, kind: AttachmentKind) -> Self {
        self.kind = kind;
        self.pages = if kind == AttachmentKind::Pdf { self.pages.max(1) } else { 0 };
        self
    }

    /// Marks the attachment as cached on this computer.
    pub fn ready(mut self) -> Self {
        self.cached = true;
        self.status = AttachmentStatus::Idle;
        self.progress = None;
        self.error = None;
        self.save_pending = false;
        self
    }

    pub fn is_failed(&self) -> bool {
        self.status == AttachmentStatus::Failed
    }

    pub fn is_offline(&self) -> bool {
        self.status == AttachmentStatus::Offline
    }

    pub fn has_bytes(&self) -> bool {
        self.bytes.is_some()
    }

    pub fn has_local_copy(&self) -> bool {
        self.cached || self.local_path.is_some() || self.bytes.is_some()
    }

    pub fn source_bytes(&self) -> Option<&[u8]> {
        self.bytes.as_deref()
    }

    pub fn source_path(&self) -> Option<&str> {
        self.local_path.as_deref()
    }

    /// Whether the desktop would run this file as a program.
    pub fn runs_code(&self) -> bool {
        runs_code(&self.name)
    }

    pub fn size_text(&self) -> String {
        format_size(self.size_bytes)
    }

    pub fn progress_percent(&self) -> i32 {
        match self.progress {
            Some(share) if share.is_finite() => (share.clamp(0.0, 1.0) * 100.0).round() as i32,
            _ => -1,
        }
    }

    /// Sets the transfer state as the matching status.
    pub fn with_transfer_state(mut self, state: TransferState) -> Self {
        self.status = match state {
            TransferState::Pending => AttachmentStatus::Pending,
            TransferState::Downloading => AttachmentStatus::Downloading,
            TransferState::Ready => AttachmentStatus::Ready,
            TransferState::Failed => AttachmentStatus::Failed,
            TransferState::Offline => AttachmentStatus::Offline,
            TransferState::TooLarge => AttachmentStatus::TooLarge,
            TransferState::Unsupported => AttachmentStatus::Unsupported,
            TransferState::Gone => AttachmentStatus::Gone,
        };
        if state == TransferState::Ready {
            self.cached = true;
        }
        self
    }

    /// The transfer state shown by status labels and hosts.
    pub fn transfer_state(&self) -> TransferState {
        match self.status {
            AttachmentStatus::Failed => return TransferState::Failed,
            AttachmentStatus::Offline => return TransferState::Offline,
            AttachmentStatus::Pending | AttachmentStatus::Waiting => {
                return TransferState::Pending;
            }
            AttachmentStatus::Downloading => return TransferState::Downloading,
            AttachmentStatus::Ready => return TransferState::Ready,
            AttachmentStatus::TooLarge => return TransferState::TooLarge,
            AttachmentStatus::Unsupported => return TransferState::Unsupported,
            AttachmentStatus::Gone => return TransferState::Gone,
            AttachmentStatus::Idle
            | AttachmentStatus::Saved
            | AttachmentStatus::Cancelled => {}
        }
        if self.kind == AttachmentKind::Program || self.kind == AttachmentKind::Other {
            if matches!(
                self.info.as_ref().map(|info| info.damaged),
                Some(true)
            ) {
                return TransferState::Failed;
            }
            return TransferState::Unsupported;
        }
        if self.size_bytes as f64 > message_attachments::PREVIEW_LIMIT {
            return TransferState::TooLarge;
        }
        if self.has_local_copy() {
            if self.info.as_ref().is_some_and(|info| info.damaged) {
                return TransferState::Failed;
            }
            TransferState::Ready
        } else {
            TransferState::Pending
        }
    }

    /// Chip text: progress while downloading, the size otherwise.
    pub fn status_label(&self) -> String {
        match self.status {
            AttachmentStatus::Idle | AttachmentStatus::Ready => self.size_text(),
            AttachmentStatus::Pending | AttachmentStatus::Waiting => "Waiting".to_string(),
            AttachmentStatus::Downloading => {
                let percent = self.progress_percent();
                if percent >= 0 {
                    format!("Downloading… {percent}%")
                } else {
                    "Downloading…".to_string()
                }
            }
            AttachmentStatus::Saved => "Saved".to_string(),
            AttachmentStatus::Failed => "Download failed".to_string(),
            AttachmentStatus::Offline => "Offline".to_string(),
            AttachmentStatus::TooLarge => "Too large".to_string(),
            AttachmentStatus::Unsupported => "Cannot preview".to_string(),
            AttachmentStatus::Cancelled => "Cancelled".to_string(),
            AttachmentStatus::Gone => "Not on the server".to_string(),
        }
    }

    /// Preview meta line: "PNG · 800 × 600 · 1.8 MB".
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
        if self.duration_ms > 0
            && matches!(self.kind, AttachmentKind::Audio | AttachmentKind::Video)
        {
            parts.push(clock_text(self.duration_ms));
        }
        parts.push(self.size_text());
        parts.join(" · ")
    }
}

/// Formats milliseconds as m:ss or h:mm:ss.
pub fn clock_text(ms: u64) -> String {
    let total = ms / 1000;
    let seconds = total % 60;
    let minutes = (total / 60) % 60;
    let hours = total / 3600;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// How the ready previewer renders the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewMode {
    Image,
    Text,
    Pdf,
    Audio,
    Video,
    Mail,
    Unsupported,
}

impl PreviewMode {
    pub fn of(kind: AttachmentKind) -> Self {
        match kind {
            AttachmentKind::Image => Self::Image,
            AttachmentKind::Pdf => Self::Pdf,
            AttachmentKind::Text | AttachmentKind::Code => Self::Text,
            AttachmentKind::Audio => Self::Audio,
            AttachmentKind::Video => Self::Video,
            AttachmentKind::Mail => Self::Mail,
            AttachmentKind::Program | AttachmentKind::Other => Self::Unsupported,
        }
    }

    pub const fn is_zoomable(self) -> bool {
        matches!(self, Self::Image | Self::Pdf)
    }

    pub const fn is_media(self) -> bool {
        matches!(self, Self::Audio | Self::Video)
    }

    pub const fn is_text(self) -> bool {
        matches!(self, Self::Text)
    }
}

/// Previewer phase (attachments.md S1–S12), mapped from app-core's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewPhase {
    Loading,
    Ready,
    Offline,
    Failed,
    Busy,
    Gone,
    TooLarge,
    ImageTooLarge,
    Password,
    CannotRead,
    NoPlayer,
    Blocked,
    Unsupported,
}

impl PreviewPhase {
    pub fn from_app(name: &str) -> Self {
        match name {
            "ready" => Self::Ready,
            "offline" => Self::Offline,
            "failed" => Self::Failed,
            "busy" => Self::Busy,
            "gone" => Self::Gone,
            "tooLarge" => Self::TooLarge,
            "imageTooLarge" => Self::ImageTooLarge,
            "password" => Self::Password,
            "cannotRead" => Self::CannotRead,
            "noPlayer" => Self::NoPlayer,
            "blocked" => Self::Blocked,
            "unsupported" => Self::Unsupported,
            _ => Self::Loading,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Ready => "ready",
            Self::Offline => "offline",
            Self::Failed => "failed",
            Self::Busy => "busy",
            Self::Gone => "gone",
            Self::TooLarge => "tooLarge",
            Self::ImageTooLarge => "imageTooLarge",
            Self::Password => "password",
            Self::CannotRead => "cannotRead",
            Self::NoPlayer => "noPlayer",
            Self::Blocked => "blocked",
            Self::Unsupported => "unsupported",
        }
    }

    pub fn icon(self, kind: AttachmentKind) -> &'static str {
        match self {
            Self::Offline => "globe",
            Self::Failed | Self::CannotRead => "alert",
            Self::Busy => "clock",
            Self::Gone => "trash",
            Self::Password => "lock",
            Self::Blocked => "shield",
            Self::ImageTooLarge => "image",
            Self::NoPlayer | Self::TooLarge | Self::Unsupported => kind.icon(),
            Self::Loading | Self::Ready => kind.icon(),
        }
    }

    /// The honest sentence shown in a phase card.
    pub fn sentence(self, size: &str, retry_at: &str) -> String {
        match self {
            Self::Offline => {
                "This file is not on this computer yet. Connect to the internet to preview it."
                    .to_string()
            }
            Self::Failed => "This file did not download.".to_string(),
            Self::Busy => {
                if retry_at.trim().is_empty() {
                    "Mailbox is waiting for the server to allow this file again.".to_string()
                } else {
                    format!("Mailbox asked the server to wait. The file downloads at {retry_at}.")
                }
            }
            Self::Gone => "This file is no longer on the server.".to_string(),
            Self::TooLarge => format!("This file is {size}. Download it to preview it."),
            Self::ImageTooLarge => {
                "This image is too large to preview. Open it in an app.".to_string()
            }
            Self::Password => "This PDF is protected with a password.".to_string(),
            Self::CannotRead => {
                "Mailbox cannot read this file. It may be damaged.".to_string()
            }
            Self::NoPlayer => "Mailbox cannot play this file on this computer.".to_string(),
            Self::Blocked => {
                "Mailbox does not open files that can run programs. You can save it.".to_string()
            }
            Self::Unsupported => "Mailbox cannot preview this kind of file.".to_string(),
            Self::Loading | Self::Ready => String::new(),
        }
    }
}

/// One header line of an attached message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailHeader {
    pub name: String,
    pub value: String,
}

/// Parsed header and body of an attached message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailPreview {
    pub from: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub date: String,
    pub body: String,
    pub headers: Vec<MailHeader>,
}

impl MailPreview {
    pub fn header_lines(&self) -> Vec<MailHeader> {
        if !self.headers.is_empty() {
            return self.headers.clone();
        }
        let mut lines = vec![
            MailHeader {
                name: "From".to_string(),
                value: self.from.clone(),
            },
            MailHeader {
                name: "Subject".to_string(),
                value: self.subject.clone(),
            },
        ];
        if !self.to.is_empty() {
            lines.push(MailHeader {
                name: "To".to_string(),
                value: self.to.clone(),
            });
        }
        if !self.cc.is_empty() {
            lines.push(MailHeader {
                name: "Cc".to_string(),
                value: self.cc.clone(),
            });
        }
        if !self.date.is_empty() {
            lines.push(MailHeader {
                name: "Date".to_string(),
                value: self.date.clone(),
            });
        }
        lines
    }
}

pub(crate) fn parse_mail(text: &str) -> Option<MailPreview> {
    let (head, body) = text.split_once("\n\n")?;
    let mut from = String::new();
    let mut to = String::new();
    let mut cc = String::new();
    let mut subject = String::new();
    let mut date = String::new();
    let mut headers = Vec::new();
    for line in head.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let name = key.trim().to_string();
        let value = value.trim().to_string();
        match name.to_ascii_lowercase().as_str() {
            "from" => from = value.clone(),
            "to" => to = value.clone(),
            "cc" => cc = value.clone(),
            "subject" => subject = value.clone(),
            "date" => date = value.clone(),
            _ => {}
        }
        if !name.is_empty() && !value.is_empty() {
            headers.push(MailHeader { name, value });
        }
    }
    Some(MailPreview {
        from,
        to,
        cc,
        subject,
        date,
        body: body.trim().to_string(),
        headers,
    })
}

pub fn demo_ready(name: &str, mime: &str, size: u64, pages: usize) -> Attachment {
    let mut attachment = Attachment::from_bytes(name, mime, &demo_bytes(name));
    attachment.size_bytes = size;
    if pages > 0 {
        attachment.pages = pages;
    }
    attachment.ready()
}

/// Attachments used by the demo scenes.
pub fn demo_attachments() -> Vec<Attachment> {
    vec![
        demo_ready("itinerary.pdf", "application/pdf", 84 * 1024, 3),
        demo_ready("photo.png", "image/png", 1820 * 1024, 0),
        demo_ready("notes.txt", "text/plain", DEMO_TEXT.len() as u64, 0),
        demo_ready("fwd.eml", "message/rfc822", DEMO_MAIL.len() as u64, 0),
        demo_ready("contract.docx", "application/octet-stream", 46 * 1024, 0),
        demo_ready("song.mp3", "audio/mpeg", 3_400 * 1024, 0),
    ]
}
