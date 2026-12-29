//! Toolkit-free signature editing, logo limits and preview HTML helpers (ADR 0025 subset).

pub mod edit;
pub mod logo;
pub mod preview;

use mailbox_signature::Signature;
use preview::IconCache;

/// The mail HTML of `sig` with its link icons on the image host, through the sanitizer (none:
/// over 64 KB). The icons' addresses are the SHA-256 of their PNG, so they need no upload first.
pub fn mail_html(sig: &Signature) -> Option<String> {
    let mut cache = IconCache::default();
    preview::mail_html(sig, &preview::icons(sig, &mut cache))
}
