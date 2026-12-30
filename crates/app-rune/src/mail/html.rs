//! HTML mail for the Rune reader, laid out by the pure Rust Blitz seam.
//!
//! The store remembers message HTML parts by message id. This module prepares local image bytes
//! under the reader policy, runs the headless Blitz layout and converts its boxes, text runs,
//! images and links into native Rune elements. It never interprets scripts or forms and opens
//! links only through `mail::links`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use rune::{el, text, Color, El, ImageCache, Link, Span, TextStyle};
use mailbox_ui_rune::{metrics, typography, Palette};

use crate::adapter::Message;
use crate::state::State;

use super::blitz_layout::{
    layout_mail_html, MailBorderSide, MailFold, MailImage, MailLayout, MailLayoutInput, MailLayoutTheme,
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
    if let Ok(mut folds) = expanded_folds().lock() {
        folds.clear();
    }
}

/// Quote folds expanded natively in the reader, by message id.
fn expanded_folds() -> &'static Mutex<HashMap<String, HashSet<String>>> {
    static FOLDS: OnceLock<Mutex<HashMap<String, HashSet<String>>>> = OnceLock::new();
    FOLDS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn expanded_folds_for(message_id: &str) -> HashSet<String> {
    expanded_folds()
        .lock()
        .ok()
        .and_then(|folds| folds.get(message_id).cloned())
        .unwrap_or_default()
}

fn toggle_quote_fold(message_id: &str, fold_id: &str) {
    if let Ok(mut folds) = expanded_folds().lock() {
        if folds.len() >= 128 {
            folds.clear();
        }
        folds
            .entry(message_id.to_owned())
            .or_default()
            .insert(fold_id.to_owned());
    }
}

/// Inner content width for the reader column in the shell.
pub const READER_PAGE_PAD: f32 = metrics::space::S8;

pub fn reader_content_width(
    window_width: f32,
    islands: bool,
    sidebar_open: bool,
    sidebar_width: f32,
    list_width: f32,
    reader_full: bool,
) -> f32 {
    let gap = if islands { 6.0 } else { 0.0 };
    let mut avail = window_width - 2.0 * gap - metrics::size::RAIL_WIDTH;
    let mut children = 2usize;
    if !reader_full && sidebar_open {
        avail -= sidebar_width + 6.0;
        children += 2;
    }
    if !reader_full {
        avail -= list_width + 6.0;
        children += 2;
    }
    avail -= gap * (children.saturating_sub(1) as f32);
    let page = avail.clamp(0.0, metrics::size::READER_COLUMN_MAX);
    (page - 2.0 * READER_PAGE_PAD).max(160.0)
}

pub fn reader_window_content_width(window_width: f32) -> f32 {
    (window_width.clamp(0.0, metrics::size::READER_COLUMN_MAX) - 2.0 * READER_PAGE_PAD).max(160.0)
}

/// Fetched remote image bytes by URL, shared rather than copied between renders.
type RemoteImageMap = HashMap<String, Arc<[u8]>>;

fn remote_bytes() -> &'static Mutex<Arc<RemoteImageMap>> {
    static CACHE: OnceLock<Mutex<Arc<RemoteImageMap>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Arc::new(RemoteImageMap::new())))
}

fn remote_snapshot() -> Arc<RemoteImageMap> {
    remote_bytes()
        .lock()
        .map(|cache| Arc::clone(&cache))
        .unwrap_or_default()
}

const REMOTE_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

fn store_remote_bytes(url: &str, bytes: Vec<u8>) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let Ok(mut cache) = remote_bytes().lock() else {
        return false;
    };
    let map = Arc::make_mut(&mut *cache);
    if !map.contains_key(url) {
        if map.len() >= 128 {
            return false;
        }
        let used: usize = map.values().map(|buffer| buffer.len()).sum();
        if used.saturating_add(bytes.len()) > REMOTE_CACHE_MAX_BYTES {
            return false;
        }
    }
    map.insert(url.to_owned(), Arc::from(bytes.into_boxed_slice()));
    true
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
    reader_width: f32,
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
            if !attachment.name.trim().is_empty()
                && !attachment.name.eq_ignore_ascii_case(&attachment.part)
            {
                pairs.push((attachment.name.clone(), bytes.clone()));
            }
            pairs.push((attachment.part.clone(), bytes));
        }
    }
    set_cid_candidates(&message.id, pairs);
    let result = render_html_at_width(
        p,
        &message.id,
        &html,
        s.text_scale,
        images_allowed,
        index,
        reader_width,
    );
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
    render_html_at_width(
        p,
        message_id,
        html,
        scale,
        images_allowed,
        index,
        reader_window_content_width(metrics::size::READER_COLUMN_MAX),
    )
}

/// Render an HTML fragment at the actual available reader content width.
pub fn render_html_at_width(
    p: &Palette,
    message_id: &str,
    html: &str,
    scale: f32,
    images_allowed: bool,
    index: usize,
    layout_width: f32,
) -> El {
    let remote_images = remote_snapshot();
    let input = MailLayoutInput {
        html: html.to_owned(),
        viewport_width: layout_width.max(1.0),
        text_scale: scale,
        theme: theme_for(p),
        images_allowed,
        cid_images: cid_images(message_id),
        remote_images,
        open_folds: expanded_folds_for(message_id),
    };
    let layout = layout_mail_html(input);
    for url in &layout.missing_remote_images {
        queue_remote_fetch(url);
    }
    convert_layout(&layout, p, scale, html, index, message_id)
}

#[cfg(test)]
static FETCH_REQUESTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn queue_remote_fetch(url: &str) {
    let Ok(mut pending) = pending_remote().lock() else {
        return;
    };
    if !pending.insert(url.to_owned()) {
        return;
    }
    #[cfg(test)]
    FETCH_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let service = mailbox_app_core::service::started();
    drop(pending);
    if let Some(service) = service {
        let fetch_url = url.to_owned();
        service.spawn(async move {
            let bytes = mailbox_app_core::public_host::fetch_image(&fetch_url).await;
            if let Some(bytes) = bytes {
                store_remote_bytes(&fetch_url, bytes);
            }
            if let Ok(mut pending) = pending_remote().lock() {
                pending.remove(&fetch_url);
            }
        });
    } else if let Ok(mut pending) = pending_remote().lock() {
        pending.remove(url);
    }
}

fn convert_layout(
    layout: &MailLayout,
    p: &Palette,
    scale: f32,
    html: &str,
    index: usize,
    message_id: &str,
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
            let element = el()
                .key(format!("mail-box-{index}-{box_index}"))
                .absolute(rect.x, rect.y)
                .w(rect.width)
                .h(rect.height)
                .fill(oklch_color(background));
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

    for (fold_index, fold) in layout.folds.iter().enumerate() {
        if let Some(element) = fold_control(fold, p, message_id, index, fold_index) {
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

fn fold_control(
    fold: &MailFold,
    p: &Palette,
    message_id: &str,
    index: usize,
    fold_index: usize,
) -> Option<El> {
    if fold.rect.is_empty() {
        return None;
    }
    let message_id = message_id.to_owned();
    let fold_id = fold.id.clone();
    Some(
        el()
            .key(format!("mail-fold-{index}-{fold_index}"))
            .absolute(fold.rect.x, fold.rect.y)
            .w(fold.rect.width)
            .h(fold.rect.height)
            .role("button")
            .label(fold.summary.clone())
            .focusable(true)
            .focus_ring(2.0, 2.0, p.accent_solid())
            .on_press(move |_state: &mut State| {
                toggle_quote_fold(&message_id, &fold_id);
            }),
    )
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
    // Pending images paint nothing until decode finishes. Keeping the element and its
    // Pixels retains the shared image state, and its live source wakes the window on
    // completion, so painting never waits for decoding.
    let loaded = image_cache().load(Arc::clone(&image.bytes));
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

    fn find_key<'a>(element: &'a El, key: &str) -> Option<&'a El> {
        if element.key_ref() == Some(key) {
            return Some(element);
        }
        element
            .children
            .iter()
            .find_map(|child| find_key(child, key))
    }

    fn collect_text(element: &El, out: &mut String) {
        if let Some(spec) = &element.text {
            out.push_str(spec.content.as_str());
            out.push(' ');
        }
        for child in &element.children {
            collect_text(child, out);
        }
    }

    fn text_of_element(element: &El) -> String {
        let mut out = String::new();
        collect_text(element, &mut out);
        out
    }

    fn count_text(element: &El) -> usize {
        usize::from(element.text.is_some())
            + element.children.iter().map(count_text).sum::<usize>()
    }

    #[test]
    fn closed_quote_fold_opens_natively() {
        clear();
        let p = Palette::load("light");
        let quoted = "Quoted body text ".repeat(40);
        let html = format!("<blockquote>{quoted}</blockquote><p>Visible reply</p>");
        let closed = render_html_at_width(&p, "fold-msg", &html, 1.0, false, 0, 600.0);
        assert!(find_key(&closed, "mail-fold-0-0").is_some());
        let closed_text = text_of_element(&closed);
        assert!(closed_text.contains("Show quoted text"), "{closed_text}");
        assert!(!closed_text.contains("Quoted body text"), "{closed_text}");

        toggle_quote_fold("fold-msg", "hb-quote-0");
        let open = render_html_at_width(&p, "fold-msg", &html, 1.0, false, 0, 600.0);
        assert!(find_key(&open, "mail-fold-0-0").is_none());
        let open_text = text_of_element(&open);
        assert!(open_text.contains("Quoted body text"), "{open_text}");
        assert!(open_text.contains("Visible reply"), "{open_text}");
        assert!(!open_text.contains("Show quoted text"), "{open_text}");
        clear();
    }

    #[test]
    fn narrow_reader_width_reflows() {
        let p = Palette::load("light");
        let narrow = reader_content_width(920.0, false, false, 240.0, 420.0, false);
        let wide = reader_content_width(1600.0, false, false, 240.0, 420.0, false);
        assert!(narrow < wide, "narrow={narrow} wide={wide}");
        assert!(narrow >= 160.0);
        assert!(wide <= metrics::size::READER_COLUMN_MAX);
        let html = "<p>one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty</p>";
        let wide_el = render_html_at_width(&p, "width-wide", html, 1.0, false, 0, wide);
        let narrow_el = render_html_at_width(&p, "width-narrow", html, 1.0, false, 0, narrow);
        assert!(count_text(&narrow_el) > count_text(&wide_el));
    }

    #[test]
    fn remote_fetch_candidates_follow_sanitized_dom() {
        clear();
        FETCH_REQUESTS.store(0, std::sync::atomic::Ordering::Relaxed);
        let p = Palette::load("light");
        let hidden = r#"<!-- <img src="https://example.com/hidden-comment.png"> -->
            <script>var img = '<img src="https://example.com/hidden-script.png">';</script>
            <template><img src="https://example.com/hidden-template.png"></template>
            <noscript><img src="https://example.com/hidden-noscript.png"></noscript>
            <p>Visible text</p>"#;
        let _ = render_html_at_width(&p, "candidate-hidden", hidden, 1.0, true, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            0
        );
        let visible = r#"<p><img src="https://example.com/candidate-visible.png" alt="Visible"></p>"#;
        let _ = render_html_at_width(&p, "candidate-visible", visible, 1.0, true, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            1
        );
        let _ = render_html_at_width(&p, "candidate-blocked", visible, 1.0, false, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            1
        );
        clear();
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

    #[test]
    fn inline_image_render_does_not_wait_for_decode() {
        clear();
        let image = MailImage {
            rect: MailRect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 75.0,
            },
            bytes: Arc::from(include_bytes!("../../../demo/files/balcony.jpg").to_vec()),
            alt: "Balcony".to_string(),
        };
        let mut element = image_element(&image, 0, 0).expect("pending image element");
        assert_eq!(element.key_ref(), Some("mail-image-0-0"));
        let pixels = element
            .vis
            .cold_mut()
            .pixels
            .clone()
            .expect("image element carries pixels");
        assert!(
            pixels.to_rgba().is_none(),
            "render must return before background decode completes"
        );
        let start = std::time::Instant::now();
        while pixels.to_rgba().is_none() && start.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            pixels.to_rgba().is_some(),
            "retained pending image must finish decoding asynchronously"
        );
    }

    #[test]
    fn remote_cache_buffers_are_shared_across_renders() {
        clear();
        let p = Palette::load("light");
        let url = "https://example.test/shared-cache.png";
        if let Ok(mut cache) = remote_bytes().lock() {
            Arc::make_mut(&mut *cache).remove(url);
        }
        let buffer: Arc<[u8]> = Arc::from(vec![9u8; 1024 * 1024]);
        if let Ok(mut cache) = remote_bytes().lock() {
            Arc::make_mut(&mut *cache).insert(url.to_string(), buffer.clone());
        }
        let snapshot = remote_snapshot();
        assert!(
            Arc::ptr_eq(snapshot.get(url).expect("cached buffer"), &buffer),
            "snapshot must share the cached buffer"
        );
        let before = Arc::strong_count(&buffer);
        let _ = render_html_at_width(&p, "shared-cache", "<p>Unrelated body</p>", 1.0, true, 0, 600.0);
        assert_eq!(
            Arc::strong_count(&buffer),
            before,
            "render must not clone cached remote bytes"
        );
        if let Ok(mut cache) = remote_bytes().lock() {
            Arc::make_mut(&mut *cache).remove(url);
        }
        clear();
    }
}
