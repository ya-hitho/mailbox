//! Compose rules shared by the Rune app: outgoing sizes, provider limits, attachment kinds,
//! sender signatures and time-zone offsets. Toolkit-free.

use mailbox_core::contract::model::{Account, ProfileId, SubmitBackend, Timestamp};

use crate::attachment_kind::{self, Kind as FileKind};
use crate::compose::sender;
use crate::compose::{Kind, SignatureUse};

/// The message size that most providers take, in MB.
pub const DEFAULT_SEND_LIMIT_MB: u32 = mailbox_providers::DEFAULT_SEND_LIMIT_MB;

/// The largest message, in MB, that `account` can send.
pub fn send_limit_mb(account: &Account) -> u32 {
    let host = match &account.submit.backend {
        SubmitBackend::Smtp(smtp) => Some(smtp.endpoint.host.as_str()),
        _ => None,
    };
    mailbox_providers::send_limit_mb(account.profile, host)
}

pub fn send_limit_bytes(account: &Account) -> u64 {
    u64::from(send_limit_mb(account)) * 1_000_000
}

/// Whether the account sends through Gmail, which blocks executable attachments.
pub fn is_gmail(account: &Account) -> bool {
    account.profile == ProfileId::Google
        || matches!(&account.submit.backend, SubmitBackend::GmailRest)
        || matches!(
            &account.submit.backend,
            SubmitBackend::Smtp(smtp) if smtp.endpoint.host.to_ascii_lowercase().contains("smtp.gmail.com")
        )
}

/// File extensions Gmail rejects, lowercase including the dot.
const BLOCKED_EXTENSIONS: &[&str] = &[
    ".ade", ".adp", ".apk", ".appx", ".appxbundle", ".bat", ".cab", ".chm", ".cmd", ".com",
    ".cpl", ".diagcab", ".diagcfg", ".diagpkg", ".dll", ".dmg", ".ex", ".ex_", ".exe", ".hta",
    ".img", ".ins", ".iso", ".isp", ".jar", ".jnlp", ".js", ".jse", ".lib", ".lnk", ".mde",
    ".mjs", ".msc", ".msi", ".msix", ".msixbundle", ".msp", ".mst", ".nsh", ".pif", ".ps1",
    ".scr", ".sct", ".shb", ".sys", ".vb", ".vbe", ".vbs", ".vhd", ".vxd", ".wsc", ".wsf",
    ".wsh", ".xll",
];

pub fn blocked_extension(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    BLOCKED_EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// The size of `bytes` in the built MIME message: base64 adds a third plus padding.
pub fn encoded_size(bytes: u64) -> u64 {
    bytes.div_ceil(3) * 4
}

/// Why the files cannot be sent with the account, as a sentence for people. `None` when they fit.
pub fn attachment_problem(
    files: &[(String, u64)],
    limit_bytes: u64,
    gmail: bool,
) -> Option<String> {
    let total: u64 = files
        .iter()
        .map(|(_, bytes)| encoded_size(*bytes))
        .sum();
    if total > limit_bytes {
        return Some("This message is too large to send. Remove a file or use a link.".into());
    }
    if gmail && files.iter().any(|(name, _)| blocked_extension(name)) {
        return Some("Gmail blocks this file type. Remove it to send.".into());
    }
    None
}

/// The label the UI shows for an attachment kind.
pub fn kind_label(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Image => "Image",
        FileKind::Pdf => "PDF",
        FileKind::Text => "Text",
        FileKind::Code => "Code",
        FileKind::Audio => "Audio",
        FileKind::Video => "Video",
        FileKind::Mail => "Mail",
        FileKind::Program => "Program",
        FileKind::Other => "File",
    }
}

/// A likely MIME type from the file name's extension.
pub fn guess_mime(name: &str) -> &'static str {
    let lower = name.trim().to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, ext)| ext);
    match ext {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        "txt" | "text" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "html" | "htm" | "xhtml" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "ics" => "text/calendar",
        "vcf" => "text/vcard",
        "json" => "application/json",
        "xml" => "application/xml",
        "yaml" | "yml" => "application/yaml",
        "zip" => "application/zip",
        "gz" | "gzip" => "application/gzip",
        "tar" => "application/x-tar",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "avi" => "video/x-msvideo",
        "eml" => "message/rfc822",
        "rs" => "text/x-rust",
        "py" => "text/x-python",
        "js" | "mjs" => "text/javascript",
        "ts" => "text/typescript",
        "sh" => "text/x-shellscript",
        "toml" => "application/toml",
        "ini" | "conf" | "cfg" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The attachment's label kind from its name and MIME type.
pub fn declared_kind(name: &str, mime: &str) -> &'static str {
    kind_label(attachment_kind::declared(name, mime))
}

/// The local time zone's offset from UTC in seconds at `secs`.
pub fn local_offset(secs: Timestamp) -> i32 {
    let Ok(ts) = jiff::Timestamp::from_second(secs) else {
        return 0;
    };
    ts.to_zoned(jiff::tz::TimeZone::system()).offset().seconds()
}

/// The signature the composer sends for `email` in `kind`, with the account's switches. `None`
/// when the address has no signature, it is empty, or its switch for `kind` is off.
pub fn signature_use(account: &Account, email: &str, kind: Kind) -> Option<SignatureUse> {
    let addr = sender::from(account, Some(email));
    let stored = sender::stored_signature(account, &addr.email)?;
    signature_use_from_stored(stored, kind)
}

/// As [`signature_use`], from a stored signature value already in hand.
pub fn signature_use_from_stored(
    stored: &serde_json::Value,
    kind: Kind,
) -> Option<SignatureUse> {
    let _ = sender::sending(stored)?;
    let flag = |key: &str| {
        stored
            .get(key)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    };
    let enabled = if kind == Kind::New {
        flag("forNew")
    } else {
        flag("forReplies")
    };
    enabled.then(|| SignatureUse {
        html: String::new(),
        below: kind != Kind::New && !flag("aboveQuote"),
        stored: Some(stored.clone()),
    })
}

/// The plain text preview of a stored signature.
pub fn signature_text(stored: &serde_json::Value) -> Option<String> {
    sender::sending(stored).map(|sends| sends.text)
}
