//! The images of the person's signatures, kept in the profile as the sender photos are
//! (`mailbox_avatars::Cache`), so a signature opens with its images in the page: no request, no
//! gap, also offline (docs/adr/0025). An image on Mailbox's image host never changes (its address
//! is its hash). One from elsewhere shows from here and is asked for again after a day, for the
//! next time. Also renders the signature preview and mail HTML with the right image policy.

use std::path::Path;
use std::sync::OnceLock;

use mailbox_avatars::{Cache, now};
use mailbox_signature::{
    Design, IMAGE_HOST, Paper, Policy, RemoteImages, Signature, escape_html, is_hosted_image,
    render, sanitize,
};
use sha2::{Digest, Sha256};

use mailbox_app_core::signature::preview::{self, IconCache, IconSet, LocalLogo, Rendered};

const DAY: i64 = 24 * 60 * 60;

/// The open profile's images; none in the demo.
fn cache() -> Option<&'static Cache> {
    static CACHE: OnceLock<Option<Cache>> = OnceLock::new();
    let (data, _) = mailbox_app_core::service::started()?.avatar_profile()?;
    CACHE
        .get_or_init(|| open(&data.join("cache/signature-images/images.sqlite3")))
        .as_ref()
}

fn open(file: &Path) -> Option<Cache> {
    Cache::open(file)
        .inspect_err(|e| log::warn!("signature: the images on disk did not open: {e}"))
        .ok()
}

fn key(url: &str) -> [u8; 32] {
    Sha256::digest(url).into()
}

/// A server can answer 200 with an error page: that must not hide the image for a day.
fn is_image(bytes: &[u8]) -> bool {
    const STARTS: &[&[u8]] = &[
        b"\x89PNG\r\n\x1a\n",
        b"GIF8",
        b"\xff\xd8\xff",
        b"RIFF",
        b"BM",
        b"<svg",
        b"<?xml",
    ];
    STARTS.iter().any(|s| bytes.starts_with(s)) || bytes.get(4..8) == Some(b"ftyp")
}

async fn keep_in(cache: &Cache, url: &str, bytes: Vec<u8>) {
    if !is_image(&bytes) {
        return;
    }
    let ttl = if is_hosted_image(url) {
        3650 * DAY
    } else {
        DAY
    };
    if let Err(e) = cache.put(key(url), Some(bytes), ttl).await {
        log::info!("signature: an image was not kept: {e}");
    }
}

/// The image of `url` and whether it is time to ask for it again.
async fn read(cache: &Cache, url: &str) -> Option<(Vec<u8>, bool)> {
    let entry = cache.get(key(url)).await.ok()??;
    Some((entry.image?, entry.expires <= now()))
}

/// Keeps the image that `url` shows.
pub async fn keep(url: &str, bytes: Vec<u8>) {
    if let Some(cache) = cache() {
        keep_in(cache, url, bytes).await;
    }
}

async fn fetch(url: &str) -> Option<Vec<u8>> {
    let bytes = mailbox_app_core::public_host::fetch_image(url).await?;
    keep(url, bytes.clone()).await;
    Some(bytes)
}

/// The image at `url`: the kept one, else from its server.
pub async fn load(url: &str) -> Option<Vec<u8>> {
    if let Some(cache) = cache()
        && let Some((bytes, _)) = read(cache, url).await
    {
        return Some(bytes);
    }
    fetch(url).await
}

/// The person's own HTML keeps the images of any `https:` address; a design made by Mailbox or
/// AI has its images on the image host.
pub fn policy(design: Design) -> Policy {
    Policy {
        remote_images: match design {
            Design::Custom => RemoteImages::Https,
            Design::Builtin(_) | Design::Ai => RemoteImages::Drop,
        },
        ..Policy::default()
    }
}

/// The mail HTML, with the images at their addresses, through the sanitizer.
pub fn mail_html(sig: &Signature, set: &IconSet) -> Option<String> {
    let html = render(sig, &set.hosted, Paper::Light);
    sanitize(&html, &policy(sig.design)).ok().map(|c| c.html)
}

/// The preview HTML for the light and dark paper, with the local images swapped in.
pub fn render_all(sig: &Signature, cache: &mut IconCache, images: &[LocalLogo]) -> Rendered {
    let set = preview::icons(sig, cache);
    let mut shown = sig.clone();
    if shown.design == Design::Custom
        && let Ok(clean) = sanitize(&shown.html, &policy(shown.design))
    {
        shown.html = clean.html;
    }
    if let Some(own) = shown.fields.logo.as_mut()
        && let Some(local) = images.iter().find(|i| i.url == own.url)
    {
        own.url = local.data.clone();
    }
    let swap = |html: String| {
        let mut html = html;
        for (kind, hosted) in &set.hosted {
            if let Some(data) = set.data.get(kind) {
                html = html.replace(hosted.as_str(), data);
            }
        }
        for image in images {
            html = html.replace(
                &format!("src=\"{}\"", escape_html(&image.url)),
                &format!("src=\"{}\"", image.data),
            );
        }
        html
    };
    let light = swap(render(&shown, &set.data, Paper::Light));
    let dark = swap(render(&shown, &set.data, Paper::Dark));
    let source = if sig.design == Design::Custom {
        sig.html.clone()
    } else {
        preview::pretty(&render(sig, &set.hosted, Paper::Light))
    };
    Rendered {
        light: format!("<html><body style=\"margin:0\">{light}</body></html>"),
        dark: format!("<html><body style=\"margin:0\">{dark}</body></html>"),
        source,
    }
}

/// Bytes as a data URL with a generic image type; the page finds the format from the bytes.
pub fn image_data_url(bytes: &[u8]) -> String {
    preview::data_url(bytes, "image/*")
}

/// The hosted address of these bytes.
pub fn hosted_url(bytes: &[u8], ext: &str) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{IMAGE_HOST}{hex}.{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nlogo";

    #[tokio::test]
    async fn an_image_stays_after_a_restart_and_only_one_from_elsewhere_expires() {
        let dir = tempfile::tempdir().unwrap();
        let hosted = hosted_url(PNG, "png");
        let other = "https://example.com/logo?w=44&h=44";
        let cache = open(&dir.path().join("images.sqlite3")).unwrap();
        for url in [&hosted, other] {
            assert!(read(&cache, url).await.is_none());
            keep_in(&cache, url, PNG.to_vec()).await;
        }
        drop(cache);
        let cache = open(&dir.path().join("images.sqlite3")).unwrap();
        for url in [&hosted, other] {
            assert_eq!(read(&cache, url).await, Some((PNG.to_vec(), false)));
        }
        let expires = async |url: &str| cache.get(key(url)).await.unwrap().unwrap().expires;
        assert!(expires(other).await <= now() + DAY);
        assert!(expires(&hosted).await > now() + 1000 * DAY);
        // An expired image still shows.
        cache.put(key(other), Some(PNG.to_vec()), -1).await.unwrap();
        assert_eq!(read(&cache, other).await, Some((PNG.to_vec(), true)));
    }

    #[tokio::test]
    async fn an_error_page_does_not_replace_the_image() {
        let dir = tempfile::tempdir().unwrap();
        let cache = open(&dir.path().join("images.sqlite3")).unwrap();
        let url = "https://example.com/logo.png";
        keep_in(&cache, url, PNG.to_vec()).await;
        for bad in [&b"<!doctype html><p>Busy"[..], b"", b"{}"] {
            keep_in(&cache, url, bad.to_vec()).await;
            assert_eq!(read(&cache, url).await, Some((PNG.to_vec(), false)));
        }
    }

    fn custom_sig() -> Signature {
        let mut s = Signature::builtin(
            mailbox_signature::Builtin::Side,
            mailbox_signature::Fields::default(),
        );
        s.design = Design::Custom;
        s.html =
            "<img src=\"https://example.com/logo?w=44&amp;h=44\" alt=\"Acme\"><div>Lina</div>".into();
        s
    }

    #[test]
    fn custom_html_keeps_https_images_in_preview_and_mail() {
        let written = "https://example.com/logo?w=44&amp;h=44";
        let s = custom_sig();
        let mut cache = IconCache::default();
        let r = render_all(&s, &mut cache, &[]);
        for html in [&r.light, &r.dark] {
            assert!(html.contains(&format!("src=\"{written}\"")), "{html}");
        }
        let local = LocalLogo {
            url: "https://example.com/logo?w=44&h=44".to_owned(),
            data: image_data_url(PNG),
        };
        let r_loaded = render_all(&s, &mut cache, &[local]);
        for html in [&r_loaded.light, &r_loaded.dark] {
            assert!(html.contains("<img src=\"data:image/*;base64,"), "{html}");
            assert!(!html.contains(&format!("src=\"{written}\"")), "{html}");
        }
        let set = preview::icons(&s, &mut cache);
        let mail = mail_html(&s, &set).unwrap();
        assert!(mail.contains(&format!("src=\"{written}\"")), "{mail}");
        let mut ai = s.clone();
        ai.design = Design::Ai;
        let set = preview::icons(&ai, &mut cache);
        let mail = mail_html(&ai, &set).unwrap();
        assert!(!mail.contains("<img"), "an AI design: {mail}");
    }
}
