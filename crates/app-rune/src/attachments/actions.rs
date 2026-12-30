//! Executes [`Intent`] values from the message attachment previewer: save, save all, copy,
//! open, show in folder, download, retry and cancel.
//!
//! The state and the host trait own no filesystem or GUI code; this module resolves bytes from
//! the attachment or the host's fetch hook, writes local files off the view, and calls
//! [`AttachmentHost`]'s clipboard and desktop hooks. The defaults in `tray.rs` queue clipboard
//! and dialog requests on [`AttachmentState`] for `state.rs` to drain, and open files through
//! `mailbox_desktop` on the service runtime.

use std::path::{Path, PathBuf};

use mailbox_app_core::attachment_kind;

use crate::attachments::model::{Attachment, AttachmentKind, AttachmentStatus, Intent, SaveRequest};
use crate::attachments::tray::AttachmentHost;

/// A side effect the shell or `state.rs` must finish: a clipboard write, a native save dialog,
/// or a fetch when bytes are not local yet.
#[derive(Clone, Debug, PartialEq)]
pub enum AttachmentRequest {
    ClipboardText(String),
    ClipboardFile { path: String, image: bool },
    ClipboardImage { width: u32, height: u32, rgba: Vec<u8> },
    SaveDialog {
        index: usize,
        name: String,
        suggested: String,
    },
    Download {
        index: usize,
        part: String,
        name: String,
    },
    Toast {
        message: String,
    },
}

#[derive(Clone, Debug)]
enum Payload {
    Path(String),
    Bytes(Vec<u8>),
}

fn attachment_at<S: AttachmentHost + ?Sized>(host: &S, index: usize) -> Option<Attachment> {
    host.attachment_state().preview.attachments.get(index).cloned()
}

fn find_index<S: AttachmentHost + ?Sized>(host: &S, intent_name: &str) -> Option<usize> {
    let preview = &host.attachment_state().preview;
    preview
        .attachments
        .iter()
        .position(|a| a.name == intent_name)
        .or_else(|| preview.selected_index().filter(|&i| preview.attachments.get(i).is_some_and(|a| a.name == intent_name)))
}

fn update_attachment<S: AttachmentHost + ?Sized>(host: &mut S, index: usize, update: impl FnOnce(&mut Attachment)) {
    if let Some(attachment) = host.attachment_state_mut().preview.attachments.get_mut(index) {
        update(attachment);
    }
}

fn set_bytes<S: AttachmentHost + ?Sized>(host: &mut S, index: usize, bytes: Vec<u8>) {
    let updated = attachment_at(host, index).map(|mut a| a.with_bytes(&bytes));
    if let Some(updated) = updated {
        update_attachment(host, index, |slot| *slot = updated);
        host.attachment_state_mut().preview.refresh_content();
    }
}

/// Bytes of the attachment: cached bytes, a local copy, or the host's fetch hook. Updates the
/// model when fetched.
fn ensure_bytes<S: AttachmentHost + ?Sized>(host: &mut S, index: usize) -> Option<Vec<u8>> {
    let attachment = attachment_at(host, index)?;
    if let Some(bytes) = attachment.bytes {
        return Some(bytes);
    }
    if let Some(path) = attachment.local_path.as_deref() {
        if let Ok(bytes) = std::fs::read(path) {
            set_bytes(host, index, bytes.clone());
            return Some(bytes);
        }
    }
    let fetched = host.attachment_fetch_bytes(&attachment.part, &attachment.name);
    if let Some(bytes) = fetched {
        set_bytes(host, index, bytes.clone());
        return Some(bytes);
    }
    None
}

/// A local path for the attachment: its cached path, else a private copy written from bytes.
fn ensure_path<S: AttachmentHost + ?Sized>(host: &mut S, index: usize) -> Option<String> {
    let attachment = attachment_at(host, index)?;
    if let Some(path) = attachment.local_path.as_deref() {
        if Path::new(path).is_file() {
            return Some(path.to_owned());
        }
    }
    let bytes = ensure_bytes(host, index)?;
    let path = private_path(&attachment);
    if std::fs::write(&path, bytes).is_err() {
        return None;
    }
    let path_text = path.to_string_lossy().into_owned();
    update_attachment(host, index, |slot| {
        slot.local_path = Some(path_text.clone());
    });
    Some(path_text)
}

/// A private working copy under the user's cache or temp folder, one folder for this helper.
pub fn private_path(attachment: &Attachment) -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("mailbox-rune")
        .join("attachments");
    let _ = std::fs::create_dir_all(&base);
    let name = mailbox_sync::safe_name(&attachment.name);
    let stem = format!(
        "{}-{}-{}",
        attachment.part.replace(['/', '\\', ':'], "_"),
        attachment.size_bytes,
        name
    );
    base.join(stem)
}

fn resolve_target<S: AttachmentHost + ?Sized>(host: &S, name: &str, target: &str) -> String {
    let target = target.trim();
    if target.is_empty() || target.starts_with("Downloads/") {
        return host.attachment_save_target(name);
    }
    let path = mailbox_app_core::file_url::local_path(target);
    path.to_string_lossy().into_owned()
}

fn save_one<S: AttachmentHost + ?Sized>(host: &mut S, index: usize, target: &str) -> Result<String, String> {
    let attachment = attachment_at(host, index).ok_or_else(|| "The file is gone.".to_string())?;
    let target = resolve_target(host, &attachment.name, target);
    let path = PathBuf::from(&target);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let source_path = attachment.local_path.clone().filter(|p| Path::new(p).is_file());
    let bytes = ensure_bytes(host, index);
    let result = if let Some(source) = source_path {
        if source == target {
            Ok(())
        } else {
            std::fs::copy(&source, &path).map(|_| ()).map_err(|e| e.to_string())
        }
    } else if let Some(bytes) = bytes {
        std::fs::write(&path, bytes).map_err(|e| e.to_string())
    } else {
        Err("fetch".to_string())
    };
    match result {
        Ok(()) => {
            update_attachment(host, index, |slot| {
                slot.saved = true;
                slot.status = AttachmentStatus::Saved;
                slot.local_path = Some(target.clone());
                slot.save_pending = false;
                slot.error = None;
            });
            Ok(target)
        }
        Err(reason) if reason == "fetch" => {
            host.attachment_state_mut()
                .requests
                .push(AttachmentRequest::Download {
                    index,
                    part: attachment.part.clone(),
                    name: attachment.name.clone(),
                });
            update_attachment(host, index, |slot| {
                slot.status = AttachmentStatus::Waiting;
                slot.progress = Some(0.0);
                slot.save_pending = true;
            });
            Err("download".to_string())
        }
        Err(reason) => {
            update_attachment(host, index, |slot| {
                slot.status = AttachmentStatus::Failed;
                slot.error = Some(reason.clone());
                slot.save_pending = false;
            });
            host.attachment_notify(&format!("Mailbox could not save {}.", attachment.name));
            Err(reason)
        }
    }
}

fn save_all<S: AttachmentHost + ?Sized>(host: &mut S, requests: &[SaveRequest]) {
    let names: Vec<String> = requests.iter().map(|r| r.name.clone()).collect();
    let indices: Vec<Option<usize>> = names
        .iter()
        .map(|name| find_index(host, name))
        .collect();
    let mut saved = 0usize;
    let mut missing = 0usize;
    for (name, index) in names.iter().zip(indices) {
        let Some(index) = index else {
            missing += 1;
            continue;
        };
        let target = host.attachment_save_target(name);
        match save_one(host, index, &target) {
            Ok(_) => saved += 1,
            Err(reason) if reason == "download" => missing += 1,
            Err(_) => missing += 1,
        }
    }
    if missing == 0 {
        host.attachment_notify(&format!(
            "Saved {} file{}.",
            saved,
            if saved == 1 { "" } else { "s" }
        ));
    } else if saved > 0 {
        host.attachment_notify(&format!(
            "Saved {saved} of {} files. The rest need a connection.",
            saved + missing
        ));
    } else {
        host.attachment_notify("Mailbox could not save these files yet.");
    }
}

fn open_index<S: AttachmentHost + ?Sized>(host: &mut S, index: usize, ask: bool) {
    let Some(attachment) = attachment_at(host, index) else {
        return;
    };
    if attachment.runs_code() {
        host.attachment_notify("Mailbox does not open files that can run programs.");
        return;
    }
    let Some(path) = ensure_path(host, index) else {
        if let Some(attachment) = attachment_at(host, index) {
            host.attachment_state_mut()
                .requests
                .push(AttachmentRequest::Download {
                    index,
                    part: attachment.part.clone(),
                    name: attachment.name.clone(),
                });
            update_attachment(host, index, |slot| {
                slot.status = AttachmentStatus::Waiting;
                slot.progress = Some(0.0);
                slot.retry_kind = crate::attachments::model::RetryKind::Open;
            });
        }
        return;
    };
    if mailbox_app_core::attachment_rules::runs_code(&path) {
        host.attachment_notify("Mailbox does not open files that can run programs.");
        return;
    }
    update_attachment(host, index, |slot| {
        slot.cached = true;
        slot.error = None;
        if slot.status != AttachmentStatus::Saved {
            slot.status = AttachmentStatus::Idle;
        }
    });
    host.attachment_open_path(path, ask);
}

fn copy_index<S: AttachmentHost + ?Sized>(host: &mut S, index: usize) {
    let Some(attachment) = attachment_at(host, index) else {
        return;
    };
    if let Some(decoded) = attachment.decoded_image.clone().filter(|d| d.is_valid()) {
        host.attachment_copy_image(decoded.width, decoded.height, decoded.rgba);
        return;
    }
    let Some(bytes) = ensure_bytes(host, index) else {
        let attachment = attachment_at(host, index).expect("checked");
        host.attachment_state_mut()
            .requests
            .push(AttachmentRequest::Download {
                index,
                part: attachment.part.clone(),
                name: attachment.name.clone(),
            });
        update_attachment(host, index, |slot| {
            slot.status = AttachmentStatus::Waiting;
            slot.progress = Some(0.0);
            slot.retry_kind = crate::attachments::model::RetryKind::Fetch;
        });
        return;
    };
    match attachment.kind {
        AttachmentKind::Text | AttachmentKind::Code => {
            let (text, _) = attachment_kind::text(&bytes);
            host.attachment_copy_text(text);
        }
        _ => {
            if let Some(path) = ensure_path(host, index) {
                let image = attachment.kind == AttachmentKind::Image;
                host.attachment_copy_file(path, image);
            }
        }
    }
}

fn show_in_folder<S: AttachmentHost + ?Sized>(host: &mut S, index: usize) {
    let Some(path) = ensure_path(host, index) else {
        return;
    };
    host.attachment_show_in_folder(path);
}

/// Execute one preview intent. The preview state is updated before this is called.
pub fn execute<S: AttachmentHost + ?Sized>(host: &mut S, intent: Intent) {
    match intent {
        Intent::None => {}
        Intent::Download { .. } => {
            let Some(index) = host.attachment_state().preview.selected_index() else {
                return;
            };
            if let Some(bytes) = ensure_bytes(host, index) {
                update_attachment(host, index, |slot| {
                    slot.cached = true;
                    slot.status = AttachmentStatus::Idle;
                    slot.progress = None;
                    slot.error = None;
                });
                host.attachment_state_mut().preview.clear_busy();
                let _ = bytes;
            } else if let Some(attachment) = attachment_at(host, index) {
                host.attachment_state_mut()
                    .requests
                    .push(AttachmentRequest::Download {
                        index,
                        part: attachment.part.clone(),
                        name: attachment.name.clone(),
                    });
            }
        }
        Intent::Open { name, ask } => {
            if let Some(index) = find_index(host, &name) {
                open_index(host, index, ask);
            }
        }
        Intent::Save { name, target } => {
            if let Some(index) = find_index(host, &name) {
                match save_one(host, index, &target) {
                    Ok(path) => host.attachment_notify(&format!("Saved {name} to {path}")),
                    Err(reason) if reason == "download" => {}
                    Err(_) => {}
                }
            }
        }
        Intent::SaveAll { requests } => save_all(host, &requests),
        Intent::Copy { name, image } => {
            if let Some(index) = find_index(host, &name) {
                if image {
                    copy_index(host, index);
                } else {
                    copy_index(host, index);
                }
            }
        }
        Intent::ShowInFolder { name, .. } => {
            if let Some(index) = find_index(host, &name) {
                show_in_folder(host, index);
            }
        }
        Intent::Cancel { .. } => {
            let Some(index) = host.attachment_state().preview.selected_index() else {
                return;
            };
            update_attachment(host, index, |slot| {
                slot.status = AttachmentStatus::Cancelled;
                slot.progress = None;
                slot.save_pending = false;
            });
        }
        Intent::Retry { name, kind, target } => {
            if let Some(index) = find_index(host, &name) {
                match kind {
                    crate::attachments::model::RetryKind::Save => {
                        let target = target.unwrap_or_default();
                        let _ = save_one(host, index, &target);
                    }
                    crate::attachments::model::RetryKind::Open => open_index(host, index, false),
                    crate::attachments::model::RetryKind::Fetch => {
                        if let Some(attachment) = attachment_at(host, index) {
                            host.attachment_state_mut()
                                .requests
                                .push(AttachmentRequest::Download {
                                    index,
                                    part: attachment.part.clone(),
                                    name: attachment.name.clone(),
                                });
                        }
                    }
                }
            }
        }
    }
}

/// Feed fetched bytes into the preview attachment with this part or name. Returns true when an
/// attachment matched.
pub fn feed_fetched<S: AttachmentHost + ?Sized>(host: &mut S, part_or_name: &str, bytes: Vec<u8>) -> bool {
    let index = {
        let preview = &host.attachment_state().preview;
        preview.attachments.iter().position(|a| {
            (!a.part.is_empty() && a.part == part_or_name) || a.name == part_or_name
        })
    };
    let Some(index) = index else {
        return false;
    };
    set_bytes(host, index, bytes);
    update_attachment(host, index, |slot| {
        slot.cached = true;
        slot.status = AttachmentStatus::Idle;
        slot.progress = None;
        slot.error = None;
        slot.save_pending = false;
    });
    host.attachment_state_mut().preview.clear_busy();
    true
}


/// Drain queued attachment requests into `State`: clipboard text, toasts, and downloads through
/// the adapter. Call from `State::poll` or the tick handler each frame.
pub fn drain_state_requests(state: &mut crate::state::State, tx: &mut rune::Tx) {
    let requests = state.attachments.take_requests();
    for request in requests {
        match request {
            AttachmentRequest::ClipboardText(text) => {
                state.pending_clipboard = Some(text);
            }
            AttachmentRequest::ClipboardFile { path, .. } => {
                // State forwards text to the Rune clipboard; the path is the portable fallback.
                state.pending_clipboard = Some(path);
            }
            AttachmentRequest::ClipboardImage { .. } => {
                state.toast = Some(crate::state::Toast {
                    text: "Mailbox copied the image data internally but this build has no image clipboard bridge yet."
                        .to_string(),
                    undo: false,
                    seconds_left: 4.0,
                });
            }
            AttachmentRequest::Toast { message } => {
                state.toast = Some(crate::state::Toast {
                    text: message,
                    undo: false,
                    seconds_left: 4.0,
                });
            }
            AttachmentRequest::Download { part, .. } => {
                let Some(message_id) = state.attachments.preview.message_id.clone() else {
                    let _ = state.attachments.apply_fetch(
                        &part,
                        Err("Mailbox does not know which message this file belongs to.".to_string()),
                    );
                    continue;
                };
                let result = match state.adapter.attachment_bytes(&message_id, &part) {
                    Some(bytes) => Ok(bytes),
                    None => Err("Mailbox could not load this file.".to_string()),
                };
                state.attachments.apply_fetch(&part, result);
            }
            AttachmentRequest::SaveDialog { index, name, suggested } => {
                let _ = index;
                let options = rune::FileDialogOptions {
                    title: "Save attachment".into(),
                    file_name: Some(suggested),
                    ..Default::default()
                };
                tx.save_file(options, move |state: &mut crate::state::State, result, _| {
                    match result {
                        Ok(Some(path)) => {
                            let target = path.to_string_lossy().into_owned();
                            execute(state, Intent::Save { name, target });
                        }
                        Ok(None) => {}
                        Err(error) => state.show_toast(
                            format!("Mailbox could not open the save dialog: {error}"),
                            false,
                        ),
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attachments::model::{Attachment, Intent, RetryKind};
    use crate::attachments::tray::AttachmentState;
    use crate::attachments::tray::AttachmentHost;

    struct TestHost {
        state: AttachmentState,
        copied_text: Vec<String>,
        copied_files: Vec<String>,
        opened: Vec<String>,
        shown: Vec<String>,
        fetched: Option<Vec<u8>>,
    }

    impl TestHost {
        fn new(attachment: Attachment) -> Self {
            let mut state = AttachmentState::new();
            state.preview.open_with(vec![attachment], 0);
            Self {
                state,
                copied_text: Vec::new(),
                copied_files: Vec::new(),
                opened: Vec::new(),
                shown: Vec::new(),
                fetched: None,
            }
        }
    }

    impl AttachmentHost for TestHost {
        fn attachment_state(&self) -> &AttachmentState {
            &self.state
        }
        fn attachment_state_mut(&mut self) -> &mut AttachmentState {
            &mut self.state
        }
        fn attachment_copy_text(&mut self, text: String) {
            self.copied_text.push(text);
        }
        fn attachment_copy_file(&mut self, path: String, _image: bool) {
            self.copied_files.push(path);
        }
        fn attachment_open_path(&mut self, path: String, _ask: bool) {
            self.opened.push(path);
        }
        fn attachment_show_in_folder(&mut self, path: String) {
            self.shown.push(path);
        }
        fn attachment_fetch_bytes(&mut self, _part: &str, _name: &str) -> Option<Vec<u8>> {
            self.fetched.clone()
        }
        fn attachment_save_target(&self, name: &str) -> String {
            std::env::temp_dir()
                .join("mailbox-rune-tests")
                .join(name)
                .to_string_lossy()
                .into_owned()
        }
    }

    #[test]
    fn copy_text_uses_inspected_bytes() {
        let mut host = TestHost::new(Attachment::from_bytes(
            "notes.txt",
            "text/plain",
            b"hello world",
        ));
        let intent = host.attachment_state_mut().preview.request_copy();
        super::execute(&mut host, intent);
        assert_eq!(host.copied_text, vec!["hello world".to_string()]);
    }

    #[test]
    fn copy_image_prefers_decoded_pixels() {
        let mut host = TestHost::new(
            Attachment::from_bytes("photo.png", "image/png", b"not a real png")
                .with_decoded_image(1, 1, vec![255, 0, 0, 255]),
        );
        let intent = host.attachment_state_mut().preview.request_copy_image();
        super::execute(&mut host, intent);
        assert!(host.state.requests.iter().any(|r| matches!(
            r,
            crate::attachments::actions::AttachmentRequest::ClipboardImage { width: 1, .. }
        )));
    }

    #[test]
    fn save_writes_bytes_to_target() {
        let dir = std::env::temp_dir().join(format!("mailbox-rune-save-{}", std::process::id()));
        let target = dir.join("note.txt");
        let mut host = TestHost::new(Attachment::from_bytes(
            "note.txt",
            "text/plain",
            b"saved bytes",
        ));
        super::execute(
            &mut host,
            Intent::Save {
                name: "note.txt".into(),
                target: target.to_string_lossy().into_owned(),
            },
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"saved bytes");
        assert!(host.state.preview.attachments[0].saved);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn show_in_folder_writes_private_copy_from_bytes() {
        let mut host = TestHost::new(Attachment::from_bytes(
            "note.txt",
            "text/plain",
            b"shown bytes",
        ));
        super::execute(
            &mut host,
            Intent::ShowInFolder {
                name: "note.txt".into(),
                path: None,
            },
        );
        assert_eq!(host.shown.len(), 1);
        assert!(std::path::Path::new(&host.shown[0]).is_file());
    }

    #[test]
    fn missing_bytes_queue_download_and_fetch_fills_preview() {
        let mut host = TestHost::new(
            Attachment::from_message_attachments("a.pdf", 100u64, "application/pdf", "p1"),
        );
        host.fetched = Some(b"%PDF-1.4\n1 0 obj\n<< /Type /Page >>\nendobj\n2 0 obj\n<< /Type /Page >>\nendobj\n%%EOF".to_vec());
        super::execute(
            &mut host,
            Intent::Retry {
                name: "a.pdf".into(),
                kind: RetryKind::Fetch,
                target: None,
            },
        );
        let part = host.state.requests.iter().find_map(|r| match r {
            crate::attachments::actions::AttachmentRequest::Download { part, .. } => Some(part.clone()),
            _ => None,
        });
        assert_eq!(part.as_deref(), Some("p1"));
        let fetched_bytes = host.fetched.clone().unwrap();
        assert!(feed_fetched(&mut host, "p1", fetched_bytes));
        assert_eq!(host.state.preview.attachments[0].bytes.as_ref().map(|b| b.len()), Some(80));
        assert_eq!(host.state.preview.pages, 2);
    }
}
