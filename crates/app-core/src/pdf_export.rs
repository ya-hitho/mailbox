//! Save as PDF: a thread, or one message, as the reader shows it, on white. Each message is its
//! reader page (`html::message_document`, long quotes open) under a header, its images fetched
//! under the reader's rules, and the file written through `mailbox_render::write_pdf`.
//!
//! This is the toolkit-free half of the Qt `pdf_export` bridge: the Rune state calls
//! [`save`] (via `Service::block_on` or `Service::spawn`) with the same request shape.

use std::path::{Path, PathBuf};

use mailbox_core::contract::model::{MessageBody, MessageMeta, ThreadId};
use mailbox_render::Keep;
use serde::Deserialize;

const FILENAME_FALLBACK: &str = "message";
const FILENAME_MAX_LEN: usize = 80;
const MAX_IMAGES: usize = 64;
const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

/// The reader's look with the colors of a white page (`html::head` reads them).
const PRINT_COLORS: &str = "--hb-surface:#fff;--hb-fg:#18181b;--hb-muted:#52525b;\
    --hb-subtle:#71717a;--hb-link:#4338ca;--hb-quote:#d4d4d8;--hb-hover:#f4f4f5;\
    --hb-pressed:#e4e4e7;--hb-scheme:light";

/// What Save as PDF asks for (JSON on the QML side, a Rust struct from Rune).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub thread: i64,
    /// One message of the thread; below 0: the whole thread.
    pub message: i64,
    /// A local path or a `file:` URL.
    pub file: String,
    /// The reader's look and its body font.
    #[serde(default)]
    pub look: String,
    #[serde(default = "default_font")]
    pub font: String,
    #[serde(default = "default_size")]
    pub size: i32,
    #[serde(default)]
    pub block_remote: bool,
    #[serde(default)]
    pub allowed: Vec<String>,
    #[serde(default)]
    pub once: Vec<i64>,
}

fn default_font() -> String {
    "Geist".to_string()
}

fn default_size() -> i32 {
    14
}

impl Request {
    pub fn remote_images(&self, meta: &MessageMeta) -> bool {
        !self.block_remote
            || self.once.contains(&meta.id.0)
            || self
                .allowed
                .contains(&crate::html::images_from(&meta.from.email))
    }

    fn wants(&self, meta: &MessageMeta) -> bool {
        self.message < 0 || meta.id.0 == self.message
    }
}

/// Why a PDF was not saved.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    NotDownloaded,
    Failed,
}

impl Failure {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NotDownloaded => "notDownloaded",
            Self::Failed => "failed",
        }
    }
}

struct Page {
    html: String,
    remote: bool,
    images: Vec<(String, Vec<u8>)>,
    keep: Keep,
}

/// Saves the PDF the request asks for and returns the file's URL.
pub async fn save(
    service: &'static crate::service::Service,
    request: Request,
) -> Result<String, Failure> {
    let thread = ThreadId(request.thread);
    let messages = service
        .read(move |store| store.thread(thread))
        .await
        .map_err(|_| Failure::Failed)?;
    let chosen: Vec<_> = messages
        .into_iter()
        .filter(|(meta, _)| request.wants(meta))
        .collect();
    if chosen.is_empty() {
        return Err(Failure::Failed);
    }
    if chosen.iter().any(|(_, body)| body.missing) {
        return Err(Failure::NotDownloaded);
    }
    let look = format!("{};{PRINT_COLORS}", request.look);
    let mut pages = Vec::with_capacity(chosen.len() * 2);
    let mut budget = MAX_FILE_BYTES;
    for (index, (meta, body)) in chosen.iter().enumerate() {
        pages.push(Page {
            html: crate::html::document(&header(meta, index == 0), false, &look, true),
            remote: false,
            images: Vec::new(),
            keep: Keep::WithNext,
        });
        let remote = request.remote_images(meta);
        let html = open_quotes(&crate::html::message_document(body, remote, &look, false));
        let images = page_images(service, meta, body, &html, remote, &mut budget).await;
        pages.push(Page {
            html,
            remote,
            images,
            keep: Keep::Alone,
        });
    }
    let path = local_path(&request.file);
    let (font, size) = (request.font, request.size);
    let written = path.clone();
    tokio::task::spawn_blocking(move || write(&pages, &font, size, &written))
        .await
        .map_err(|_| Failure::Failed)??;
    Ok(url::Url::from_file_path(&path).map_or(request.file, |url| url.to_string()))
}

/// Writes pages given directly, useful for a preview or a test. Returns the path written.
pub fn write_pages(
    pages: &[(String, bool, Vec<(String, Vec<u8>)>, Keep)],
    font: &str,
    size: i32,
    path: &Path,
) -> Result<(), Failure> {
    let pages: Vec<Page> = pages
        .iter()
        .map(|(html, remote, images, keep)| Page {
            html: html.clone(),
            remote: *remote,
            images: images.clone(),
            keep: *keep,
        })
        .collect();
    write(&pages, font, size, path)
}

fn local_path(file: &str) -> PathBuf {
    let file = file.trim();
    if let Some(rest) = file.strip_prefix("file://") {
        return PathBuf::from(crate::file_url::local_path(&format!("file://{rest}")));
    }
    PathBuf::from(file)
}

async fn page_images(
    service: &'static crate::service::Service,
    meta: &MessageMeta,
    _body: &MessageBody,
    html: &str,
    remote: bool,
    budget: &mut usize,
) -> Vec<(String, Vec<u8>)> {
    let page = html.to_owned();
    let keys = tokio::task::spawn_blocking(move || mailbox_render::pdf_images(&page, remote))
        .await
        .unwrap_or_default();
    let cid_needed = keys.iter().any(|key| key.starts_with("cid:"));
    let parts = if cid_needed {
        let account = meta.account;
        let remote_id = meta.remote_id.clone();
        service
            .engine
            .raw_message(account, &remote_id)
            .await
            .ok()
            .and_then(|raw| {
                std::panic::catch_unwind(|| mailbox_mime::content_parts(&raw)).ok()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut out = Vec::new();
    let mut fetched = 0usize;
    for key in keys {
        if fetched >= MAX_IMAGES || *budget == 0 {
            out.push((key, Vec::new()));
            continue;
        }
        let lower = key.to_ascii_lowercase();
        let bytes = if lower.starts_with("cid:") {
            fetched += 1;
            let id = decode_percent(&key[4..]);
            parts
                .iter()
                .find(|part| {
                    part.id
                        .as_deref()
                        .is_some_and(|own| own.eq_ignore_ascii_case(&id))
                })
                .or_else(|| {
                    let name = id.split('@').next().unwrap_or(&id);
                    let mut named = parts.iter().filter(|p| {
                        p.name
                            .as_deref()
                            .is_some_and(|n| n.eq_ignore_ascii_case(name))
                    });
                    let first = named.next()?;
                    named.next().is_none().then_some(first)
                })
                .map(|part| part.data.clone())
        } else if remote && (lower.starts_with("http:") || lower.starts_with("https:")) {
            fetched += 1;
            crate::public_host::fetch_image(&key).await
        } else {
            None
        };
        let bytes = bytes.unwrap_or_default();
        if bytes.len() <= *budget {
            *budget -= bytes.len();
            out.push((key, bytes));
        } else {
            out.push((key, Vec::new()));
        }
    }
    out
}

fn write(pages: &[Page], font: &str, size: i32, path: &Path) -> Result<(), Failure> {
    let parts: Vec<_> = pages
        .iter()
        .map(|page| mailbox_render::PdfPart {
            html: &page.html,
            remote: page.remote,
            images: &page.images,
            keep: page.keep,
        })
        .collect();
    let partial = partial_path(path).ok_or(Failure::Failed)?;
    let written = mailbox_render::write_pdf(&parts, font, size, &partial)
        .map_err(|e| log::warn!("the PDF was not written: {e:?}"))
        .and_then(|()| {
            std::fs::rename(&partial, path)
                .map_err(|e| log::warn!("the PDF was not moved in place: {}", e.kind()))
        })
        .map_err(|()| Failure::Failed);
    if written.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    written
}

fn partial_path(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy();
    Some(path.with_file_name(format!(".{name}.{}.part", std::process::id())))
}

fn open_quotes(page: &str) -> String {
    page.replace(
        "<details class=\"hb-quote\" id=",
        "<details class=\"hb-quote\" open id=",
    )
}

fn header(meta: &MessageMeta, first: bool) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let from = meta
        .from
        .name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .map_or_else(|| meta.from.email.clone(), |name| format!("{name} <{}>", meta.from.email));
    let to: Vec<String> = meta
        .to
        .iter()
        .chain(&meta.cc)
        .map(|a| {
            a.name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .map_or_else(|| a.email.clone(), |name| format!("{name} <{}>", a.email))
        })
        .collect();
    let subject = if meta.subject.trim().is_empty() {
        "(No subject)"
    } else {
        meta.subject.as_str()
    };
    let border = if first { "" } else { ";border-top:1px solid #d4d4d8;margin-top:24px;padding-top:18px" };
    format!(
        "<div style=\"font:14px/1.45 Geist,sans-serif;color:#18181b;padding:0 0 14px{margin}\">\
         <div style=\"font-size:18px;font-weight:600;margin-bottom:6px\">{subject}</div>\
         <div><b>From:</b> {from}</div>\
         <div><b>To:</b> {to}</div>\
         <div style=\"color:#52525b;margin-top:4px\">{date}</div></div>",
        margin = border,
        subject = escape(subject),
        from = escape(&from),
        to = escape(&to.join(", ")),
        date = meta.date
    )
}

fn decode_percent(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(byte) = hex {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Turns a message subject into a safe `.pdf` filename.
pub fn pdf_filename(subject: &str) -> String {
    let mut cleaned: String = subject
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r' | '\t' => '-',
            _ => c,
        })
        .collect();
    cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        cleaned = FILENAME_FALLBACK.to_string();
    }
    if cleaned.chars().count() > FILENAME_MAX_LEN {
        cleaned = cleaned
            .chars()
            .take(FILENAME_MAX_LEN)
            .collect::<String>()
            .trim()
            .to_string();
        if cleaned.is_empty() {
            cleaned = FILENAME_FALLBACK.to_string();
        }
    }
    format!("{cleaned}.pdf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames_are_safe_pdf_names() {
        assert_eq!(pdf_filename("Hi: there?"), "Hi- there-.pdf");
        assert_eq!(pdf_filename("   "), "message.pdf");
    }

    #[test]
    fn remote_rule_matches_allowed_always_and_once() {
        use mailbox_core::contract::model::{AccountId, Address, MessageId};
        let meta = MessageMeta {
            id: MessageId(7),
            account: AccountId(1),
            remote_id: "r".into(),
            message_id: None,
            in_reply_to: None,
            references: Vec::new(),
            provider_thread: None,
            subject: "s".into(),
            from: Address {
                name: None,
                email: "news@example.org".into(),
            },
            to: vec![],
            cc: vec![],
            bcc: vec![],
            reply_to: vec![],
            date: 0,
            size: 0,
            snippet: "".into(),
            folders: vec![],
            attachments: vec![],
            automated: false,
            list_post: None,
            flags: Default::default(),
        };
        let mut request = Request {
            thread: 1,
            message: -1,
            file: "/tmp/a.pdf".into(),
            look: String::new(),
            font: default_font(),
            size: default_size(),
            block_remote: true,
            allowed: vec![],
            once: vec![],
        };
        assert!(!request.remote_images(&meta));
        request.allowed = vec!["example.org".into()];
        assert!(request.remote_images(&meta));
        request.allowed.clear();
        request.once = vec![7];
        assert!(request.remote_images(&meta));
    }
}
