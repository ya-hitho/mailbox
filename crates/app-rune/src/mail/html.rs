//! HTML mail for the Rune reader, laid out by the pure Rust Blitz seam.
//!
//! The store remembers message HTML parts by message id. This module prepares local image bytes
//! under the reader policy, runs the headless Blitz layout and converts its boxes, text runs,
//! images and links into native Rune elements. It never interprets scripts or forms and opens
//! links only through `mail::links`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};

use rune::{el, text, Color, El, ImageCache, Link, Span, TextStyle};
use mailbox_ui_rune::{metrics, typography, Palette};

use crate::adapter::Message;
use crate::state::State;

use super::blitz_layout::{
    layout_mail_html, MailBorderSide, MailImage, MailLayout, MailLayoutInput, MailLayoutTheme,
    MailRect, MailTextRun,
};

/// Remembered message HTML, keyed by the adapter's message id.
struct HtmlStore {
    map: HashMap<String, String>,
    order: VecDeque<String>,
}

fn html_store() -> &'static Mutex<HtmlStore> {
    static STORE: OnceLock<Mutex<HtmlStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(HtmlStore {
            map: HashMap::new(),
            order: VecDeque::new(),
        })
    })
}

const HTML_KEEP: usize = 64;

/// Remember the HTML part of `message_id` for the reader.
pub fn remember(message_id: &str, html: &str) {
    if html.trim().is_empty() {
        return;
    }
    let Ok(mut store) = html_store().lock() else { return };
    if !store.map.contains_key(message_id) {
        store.order.push_back(message_id.to_owned());
        while store.order.len() > HTML_KEEP {
            if let Some(old) = store.order.pop_front() {
                store.map.remove(&old);
            }
        }
    }
    store.map.insert(message_id.to_owned(), html.to_owned());
}

/// The HTML part remembered for `message_id`.
pub fn html_for(message_id: &str) -> Option<String> {
    html_store().lock().ok()?.map.get(message_id).cloned()
}

/// Forget every remembered body (tests and demo scenes).
pub fn clear() {
    if let Ok(mut store) = html_store().lock() {
        store.map.clear();
        store.order.clear();
    }
}

/// Fetched remote image bytes, by URL.
fn remote_bytes() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// URLs a fetch is already running for.
fn pending_remote() -> &'static Mutex<HashSet<String>> {
    static PENDING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(HashSet::new()))
}

fn image_cache() -> &'static ImageCache {
    static CACHE: OnceLock<ImageCache> = OnceLock::new();
    CACHE.get_or_init(|| ImageCache::new(std::sync::Arc::new(|| {})))
}

/// Rune's linear Color from an sRGB fraction.
fn color_from_srgb(rgb: [f64; 3], alpha: f64) -> Color {
    fn linear(v: f64) -> f32 {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.04045 {
            (v / 12.92) as f32
        } else {
            ((v + 0.055) / 1.055).powf(2.4) as f32
        }
    }
    Color {
        r: linear(rgb[0]),
        g: linear(rgb[1]),
        b: linear(rgb[2]),
        a: alpha.clamp(0.0, 1.0) as f32,
    }
}

fn oklch_of(color: Color) -> mailbox_tokens::color::Oklch {
    fn srgb(v: f32) -> f64 {
        let v = v.clamp(0.0, 1.0) as f64;
        if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    }
    mailbox_tokens::color::Oklch::from_srgb([srgb(color.r), srgb(color.g), srgb(color.b)])
        .with_alpha(color.a as f64)
}

fn theme_for(p: &Palette) -> MailLayoutTheme {
    let body = typography::style("text-body", 1.0);
    let line_height = if body.line_height > 0.0 {
        body.line_height
    } else {
        body.size * 1.25
    };
    MailLayoutTheme {
        surface: oklch_of(p.surface_card()),
        fg: oklch_of(p.fg()),
        link: oklch_of(p.accent_solid()),
        quote: oklch_of(p.line_strong()),
        hover: oklch_of(p.surface_card_hover()),
        pressed: oklch_of(p.surface_card_pressed()),
        dark: p.dark(),
        body_font_size: body.size,
        body_line_height: line_height,
    }
}

fn oklch_color(color: mailbox_tokens::color::Oklch) -> Color {
    let [r, g, b] = color.srgb();
    color_from_srgb([r, g, b], color.alpha)
}

thread_local! {
    static CID_FALLBACK: std::cell::RefCell<Option<(String, Vec<(String, Vec<u8>)>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Set the current message's inline attachment byte candidates for the render pass.
pub fn set_cid_candidates(message_id: &str, pairs: Vec<(String, Vec<u8>)>) {
    CID_FALLBACK.with(|cell| {
        *cell.borrow_mut() = Some((message_id.to_owned(), pairs));
    });
}

/// Clear the per-render cid candidates.
pub fn clear_cid_candidates() {
    CID_FALLBACK.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

fn cid_images(message_id: &str) -> HashMap<String, Vec<u8>> {
    CID_FALLBACK.with(|cell| {
        let borrow = cell.borrow();
        let Some((id, pairs)) = borrow.as_ref() else {
            return HashMap::new();
        };
        if id != message_id {
            return HashMap::new();
        }
        pairs
            .iter()
            .map(|(key, bytes)| (key.clone(), bytes.clone()))
            .collect()
    })
}

/// Render a message body: its remembered HTML, else its plain text as Geary HTML
/// (`plain::html`). `images_allowed` is the reader's remote-image decision for this message.
pub fn render_message(
    s: &State,
    p: &Palette,
    message: &Message,
    index: usize,
    images_allowed: bool,
) -> El {
    let html = message
        .html
        .clone()
        .filter(|html| !html.trim().is_empty())
        .or_else(|| html_for(&message.id))
        .unwrap_or_else(|| mailbox_app_core::plain::html(&message.body));
    let mut pairs = Vec::new();
    for attachment in &message.attachments {
        if let Some(bytes) = s.adapter.attachment_bytes(&message.id, &attachment.part) {
            pairs.push((attachment.part.clone(), bytes));
        }
    }
    set_cid_candidates(&message.id, pairs);
    let result = render_html(p, &message.id, &html, s.text_scale, images_allowed, index);
    clear_cid_candidates();
    result
}

/// Render an HTML fragment as a Rune block column.
pub fn render_html(
    p: &Palette,
    message_id: &str,
    html: &str,
    scale: f32,
    images_allowed: bool,
    index: usize,
) -> El {
    let remote_images = collect_remote_images(html, images_allowed);
    let input = MailLayoutInput {
        html: html.to_owned(),
        viewport_width: metrics::size::READER_COLUMN_MAX,
        text_scale: scale,
        theme: theme_for(p),
        images_allowed,
        cid_images: cid_images(message_id),
        remote_images,
    };
    let layout = layout_mail_html(input);
    convert_layout(&layout, p, scale, html, index)
}

fn collect_remote_images(html: &str, images_allowed: bool) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    if !images_allowed {
        return out;
    }
    for url in remote_image_urls(html) {
        let hit = remote_bytes().lock().ok().and_then(|cache| cache.get(&url).cloned());
        if let Some(bytes) = hit {
            out.insert(url, bytes);
        } else if let Ok(mut pending) = pending_remote().lock() {
            if pending.insert(url.clone()) {
                if let Some(service) = mailbox_app_core::service::started() {
                    let fetch_url = url.clone();
                    service.spawn(async move {
                        let bytes = mailbox_app_core::public_host::fetch_image(&fetch_url).await;
                        if let Ok(mut cache) = remote_bytes().lock() {
                            if let Some(bytes) = bytes {
                                if cache.len() < 128 {
                                    cache.insert(fetch_url.clone(), bytes);
                                }
                            }
                        }
                        if let Ok(mut pending) = pending_remote().lock() {
                            pending.remove(&fetch_url);
                        }
                    });
                } else if let Ok(mut pending) = pending_remote().lock() {
                    pending.remove(&url);
                }
            }
        }
    }
    out
}

fn remote_image_urls(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut urls = Vec::new();
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find("<img") {
        let start = pos + rel;
        let after = start + 4;
        if after < bytes.len() {
            let next = bytes[after];
            if !(next.is_ascii_whitespace() || next == b'>' || next == b'/') {
                pos = after;
                continue;
            }
        }
        let Some(end) = find_tag_end(html, start) else {
            break;
        };
        let tag = &html[start..end];
        if let Some(src) = attribute_value(tag, "src") {
            if let Some(url) = remote_url(&src) {
                urls.push(url);
            }
        }
        pos = end.saturating_add(1);
    }
    urls
}

fn find_tag_end(input: &str, start: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (offset, ch) in input[start..].char_indices() {
        match (quote, ch) {
            (None, '"') | (None, '\'') => quote = Some(ch),
            (Some(open), c) if open == c => quote = None,
            (None, '>') => return Some(start + offset),
            _ => {}
        }
    }
    None
}

fn attribute_value(tag: &str, wanted: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        while pos < bytes.len() && !bytes[pos].is_ascii_alphabetic() {
            pos += 1;
        }
        let name_start = pos;
        while pos < bytes.len()
            && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'-' || bytes[pos] == b':')
        {
            pos += 1;
        }
        if name_start == pos {
            break;
        }
        let name = &tag[name_start..pos];
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let mut value = String::new();
        if pos < bytes.len() && bytes[pos] == b'=' {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < bytes.len() && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
                let quote = bytes[pos];
                pos += 1;
                let value_start = pos;
                while pos < bytes.len() && bytes[pos] != quote {
                    pos += 1;
                }
                value = tag[value_start..pos].to_owned();
                pos += usize::from(pos < bytes.len());
            } else {
                let value_start = pos;
                while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'>' {
                    pos += 1;
                }
                value = tag[value_start..pos].to_owned();
            }
        }
        if name.eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
    }
    None
}

fn remote_url(src: &str) -> Option<String> {
    let value = src.trim();
    let lower = value.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(value.to_owned())
    } else if lower.starts_with("//") {
        Some(format!("https:{value}"))
    } else {
        None
    }
}

fn convert_layout(
    layout: &MailLayout,
    p: &Palette,
    scale: f32,
    html: &str,
    index: usize,
) -> El {
    let mut root = el()
        .key(format!("mail-html-{index}"))
        .w_full()
        .h(layout.height.max(1.0))
        .role("group");

    if layout.boxes.is_empty() && layout.texts.is_empty() && layout.images.is_empty() {
        let plain = mailbox_store::html_to_plain(html);
        if !plain.trim().is_empty() {
            return root.child(
                text(plain.trim().to_string())
                    .key(format!("mail-fallback-{index}"))
                    .w_full()
                    .font(typography::style("text-body", scale))
                    .color(p.fg())
                    .wrap(),
            );
        }
    }

    for (box_index, mail_box) in layout.boxes.iter().enumerate() {
        let rect = mail_box.rect;
        if rect.is_empty() {
            continue;
        }
        if let Some(background) = mail_box.background {
            let mut element = el()
                .key(format!("mail-box-{index}-{box_index}"))
                .absolute(rect.x, rect.y)
                .w(rect.width)
                .h(rect.height)
                .fill(oklch_color(background));
            if mail_box.radius > 0.0 {
                element = element
                    .radius(mail_box.radius)
                    .clip_rounded(mail_box.radius);
            }
            root = root.child(element);
        }
        let borders = mail_box.borders;
        if let Some(side) = borders.top {
            root = root.child(border_strip(
                format!("mail-border-{index}-{box_index}-t"),
                MailRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: side.width,
                },
                side,
            ));
        }
        if let Some(side) = borders.bottom {
            root = root.child(border_strip(
                format!("mail-border-{index}-{box_index}-b"),
                MailRect {
                    x: rect.x,
                    y: rect.bottom() - side.width,
                    width: rect.width,
                    height: side.width,
                },
                side,
            ));
        }
        if let Some(side) = borders.left {
            root = root.child(border_strip(
                format!("mail-border-{index}-{box_index}-l"),
                MailRect {
                    x: rect.x,
                    y: rect.y,
                    width: side.width,
                    height: rect.height,
                },
                side,
            ));
        }
        if let Some(side) = borders.right {
            root = root.child(border_strip(
                format!("mail-border-{index}-{box_index}-r"),
                MailRect {
                    x: rect.right() - side.width,
                    y: rect.y,
                    width: side.width,
                    height: rect.height,
                },
                side,
            ));
        }
    }

    for (text_index, run) in layout.texts.iter().enumerate() {
        if let Some(element) = text_run(run, p, index, text_index) {
            root = root.child(element);
        }
    }

    for (image_index, image) in layout.images.iter().enumerate() {
        if let Some(element) = image_element(image, index, image_index) {
            root = root.child(element);
        }
    }

    for (link_index, link) in layout.links.iter().enumerate() {
        if link.rect.is_empty() {
            continue;
        }
        let covered_by_text = layout.texts.iter().any(|run| {
            run.link.as_deref() == Some(link.url.as_str()) && rects_overlap(run.rect, link.rect)
        });
        if covered_by_text {
            continue;
        }
        let url = link.url.clone();
        root = root.child(
            el()
                .key(format!("mail-link-{index}-{link_index}"))
                .absolute(link.rect.x, link.rect.y)
                .w(link.rect.width)
                .h(link.rect.height)
                .role("link")
                .label(url.clone())
                .focusable(true)
                .on_press(move |state: &mut State| {
                    crate::mail::links::activate_link(state, &url);
                }),
        );
    }

    root
}

fn border_strip(key: String, rect: MailRect, side: MailBorderSide) -> El {
    el()
        .key(key)
        .absolute(rect.x, rect.y)
        .w(rect.width.max(0.0))
        .h(rect.height.max(0.0))
        .fill(oklch_color(side.color))
}

fn rects_overlap(a: MailRect, b: MailRect) -> bool {
    let left = a.x.max(b.x);
    let right = a.right().min(b.right());
    let top = a.y.max(b.y);
    let bottom = a.bottom().min(b.bottom());
    right > left && bottom > top
}

fn text_run(run: &MailTextRun, p: &Palette, index: usize, text_index: usize) -> Option<El> {
    let rect = run.rect;
    if rect.is_empty() || run.text.trim().is_empty() {
        return None;
    }
    let len = run.text.len();
    let mut style = TextStyle::new(run.font_size.max(1.0), run.weight).lh(run.line_height.max(1.0));
    if run.italic {
        style = style.italic();
    }
    if run.mono {
        style = style.mono();
    }
    let color = oklch_color(run.color);
    let mut element = text(run.text.clone())
        .key(format!("mail-text-{index}-{text_index}"))
        .absolute(rect.x, rect.y)
        .w(rect.width.max(1.0) + 2.0)
        .font(style)
        .color(color)
        .selectable(true);
    if run.underline {
        let underline_color = if run.link.is_some() {
            p.accent_solid()
        } else {
            color
        };
        element = element.spans(vec![Span::new(0, len).underline(underline_color)]);
    }
    if run.strike {
        element = element.strike(0, len, Some(color));
    }
    if let Some(url) = &run.link {
        element = element
            .link(Link::new(0..len, url.clone()).href(url.clone()))
            .on_link(|state: &mut State, url: &str, _tx: &mut rune::Tx| {
                crate::mail::links::activate_link(state, url);
            });
    }
    Some(element)
}

fn image_element(image: &MailImage, index: usize, image_index: usize) -> Option<El> {
    let rect = image.rect;
    if rect.is_empty() || image.bytes.is_empty() {
        return None;
    }
    let cache = image_cache();
    let loaded = cache.load(image.bytes.as_slice());
    if rune::is_headless() {
        let _ = loaded.wait();
    }
    if !loaded.is_ready() {
        return None;
    }
    let label = if image.alt.trim().is_empty() {
        "Image".to_string()
    } else {
        image.alt.clone()
    };
    Some(
        el()
            .key(format!("mail-image-{index}-{image_index}"))
            .absolute(rect.x, rect.y)
            .w(rect.width)
            .h(rect.height)
            .radius(metrics::radius::SM)
            .clip_rounded(metrics::radius::SM)
            .role("img")
            .label(label)
            .pixels(loaded.pixels()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_remembers_and_evicts() {
        clear();
        remember("a", "<p>one</p>");
        assert_eq!(html_for("a").as_deref(), Some("<p>one</p>"));
        clear();
        assert!(html_for("a").is_none());
    }

    #[test]
    fn remote_image_scan_reads_img_tags_only() {
        let html = r#"<a href="https://example.com/a">link</a>
            <img alt="x" src="https://example.com/pic.png">
            <script src="https://example.com/bad.js"></script>
            <img src="//example.org/other.png" width="3">"#;
        let urls = remote_image_urls(html);
        assert_eq!(
            urls,
            vec![
                "https://example.com/pic.png".to_string(),
                "https://example.org/other.png".to_string()
            ]
        );
    }

    #[test]
    fn render_html_handles_the_uber_pattern_without_panicking() {
        let p = Palette::load("light");
        let html = "<!doctype html><html><head><style>.x{color:red}</style></head><body>\
            <table width=\"100%\" cellpadding=\"0\" style=\"background-color:#d6d6d5\">\
            <tr><td style=\"background-color:#000000; padding: 32px 14px;\">\
            <h1 style=\"font-size:34px; line-height:40px; color:#77d5e3;\">Yasril A., take 40% off your next 2 rides</h1>\
            <p style=\"color:#ffffff\">Roboto &amp; friends</p>\
            </td></tr></table><span style=\"display:none\">preheader &shy;</span>\
            <a href=\"https://example.com\" style=\"color:#000000\">Request a ride</a></body></html>";
        let root = render_html(&p, "m", html, 1.0, false, 0);
        fn inspect(el: &El, opaque: &mut usize, dark: &mut usize, texts: &mut usize) {
            if el.vis.fill.a > 0.01 {
                *opaque += 1;
                if el.vis.fill.r + el.vis.fill.g + el.vis.fill.b < 0.5 {
                    *dark += 1;
                }
            }
            if el.text.is_some() {
                *texts += 1;
            }
            for child in &el.children {
                inspect(child, opaque, dark, texts);
            }
        }
        let (mut opaque, mut dark, mut texts) = (0, 0, 0);
        inspect(&root, &mut opaque, &mut dark, &mut texts);
        assert!(opaque > 0, "table cells keep their painted grounds");
        assert!(dark > 0, "the black hero section stays dark");
        assert!(texts >= 2, "block text stays in separate text elements");
    }
}
