//! Outgoing attachments for the Rune composer: real files read from disk, metadata for
//! forwarding, inline images with Content-IDs, and the per-draft stored positions.

use std::sync::atomic::{AtomicI64, Ordering};

use mailbox_app_core::compose::outgoing;

/// Maximum number of attachment chips in one composition.
pub const MAX_ATTACHMENTS: usize = 8;

/// Positions below this belong to drafts loaded from the store; new files get unique values
/// above it, so saving again never overwrites a stored file at the same index.
static NEXT_POSITION: AtomicI64 = AtomicI64::new(1_000_000);

pub(crate) fn alloc_position() -> i64 {
    NEXT_POSITION.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentState {
    Ready,
    Placeholder,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub state: AttachmentState,
    pub mime_type: String,
    pub kind: String,
    pub size_bytes: u64,
    pub bytes: Vec<u8>,
    pub content_id: Option<String>,
    pub draft_pos: i64,
    pub progress: u8,
    pub error: Option<String>,
}

impl Attachment {
    pub fn placeholder(name: &str) -> Self {
        Self {
            name: name.to_string(),
            state: AttachmentState::Placeholder,
            mime_type: String::new(),
            kind: String::new(),
            size_bytes: 0,
            bytes: Vec::new(),
            content_id: None,
            draft_pos: alloc_position(),
            progress: 0,
            error: None,
        }
    }

    /// A real file read into memory. `draft_pos` is an existing stored position or a fresh one.
    pub fn file(
        name: &str,
        mime_type: Option<&str>,
        bytes: Vec<u8>,
        content_id: Option<String>,
        draft_pos: i64,
    ) -> Self {
        let name = mailbox_sync::safe_name(name);
        let mime_type = match mime_type.map(str::trim).filter(|mime| !mime.is_empty()) {
            Some(mime) => mime.to_string(),
            None => outgoing::guess_mime(&name).to_string(),
        };
        let kind = outgoing::declared_kind(&name, &mime_type).to_string();
        let size_bytes = bytes.len() as u64;
        Self {
            name,
            state: AttachmentState::Ready,
            mime_type,
            kind,
            size_bytes,
            bytes,
            content_id,
            draft_pos,
            progress: 100,
            error: None,
        }
    }

    /// A file of the original message that a forward carries. Its bytes are read from the
    /// original when the draft is saved or sent.
    pub fn original(name: &str, mime_type: &str, size_bytes: u64) -> Self {
        let name = mailbox_sync::safe_name(name);
        let mime_type = if mime_type.trim().is_empty() {
            outgoing::guess_mime(&name).to_string()
        } else {
            mime_type.to_string()
        };
        let kind = outgoing::declared_kind(&name, &mime_type).to_string();
        Self {
            name,
            state: AttachmentState::Ready,
            mime_type,
            kind,
            size_bytes,
            bytes: Vec::new(),
            content_id: None,
            draft_pos: alloc_position(),
            progress: 0,
            error: None,
        }
    }

    pub fn failed(name: &str, error: String) -> Self {
        let mut attachment = Self::placeholder(name);
        attachment.state = AttachmentState::Failed;
        attachment.error = Some(error);
        attachment.progress = 0;
        attachment
    }

    pub fn state_label(&self) -> &'static str {
        match self.state {
            AttachmentState::Ready => "Ready",
            AttachmentState::Placeholder => "Downloading",
            AttachmentState::Failed => "Unavailable",
        }
    }

    pub fn size_label(&self) -> String {
        human_size(self.size_bytes)
    }

    pub fn is_file(&self) -> bool {
        self.state != AttachmentState::Placeholder
    }
}

/// An image a composition sends as a related part and its HTML shows by `cid:`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineImage {
    pub name: String,
    pub mime_type: String,
    pub kind: String,
    pub size_bytes: u64,
    pub bytes: Vec<u8>,
    pub content_id: String,
    pub draft_pos: i64,
}

impl InlineImage {
    pub fn new(name: &str, mime_type: Option<&str>, bytes: Vec<u8>, content_id: String) -> Self {
        let name = mailbox_sync::safe_name(name);
        let mime_type = match mime_type.map(str::trim).filter(|mime| !mime.is_empty()) {
            Some(mime) => mime.to_string(),
            None => outgoing::guess_mime(&name).to_string(),
        };
        let kind = outgoing::declared_kind(&name, &mime_type).to_string();
        Self {
            name,
            mime_type,
            kind,
            size_bytes: bytes.len() as u64,
            bytes,
            content_id,
            draft_pos: alloc_position(),
        }
    }

    pub fn size_label(&self) -> String {
        human_size(self.size_bytes)
    }
}

pub fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{bytes} B")
    }
}
