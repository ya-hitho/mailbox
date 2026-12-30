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
    layout_mail_html, MailBorderSide, MailBox, MailFold, MailImage, MailLayout, MailLayoutInput, MailLayoutTheme,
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
    if let Ok(mut cache) = layout_cache().lock() {
        cache.map.clear();
        cache.order.clear();
    }
    if let Ok(mut failures) = remote_failures().lock() {
        failures.clear();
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

/// Identifies one logical repaint waiter. Production reader view rebuilds use `App` so repeated
/// frames with fresh closures count as one waiter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RepaintId {
    App,
    #[cfg(test)]
    Custom(usize),
}

/// Asks the UI loop to rebuild and redraw the reader after background work changes what it draws.
#[derive(Clone)]
struct Repaint {
    id: RepaintId,
    call: std::sync::Arc<dyn Fn() + Send + Sync>,
}

impl Repaint {
    fn app(call: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            id: RepaintId::App,
            call,
        }
    }

    #[cfg(test)]
    fn custom(call: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        let id = std::sync::Arc::as_ptr(&call) as *const () as usize;
        Self {
            id: RepaintId::Custom(id),
            call,
        }
    }

    fn call(&self) {
        (self.call)();
    }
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

#[cfg(test)]
static LAYOUT_BUILDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
fn layout_build_count() -> usize {
    LAYOUT_BUILDS.load(std::sync::atomic::Ordering::SeqCst)
}

/// Callbacks waiting for one in-flight remote image fetch.
struct PendingFetch {
    callbacks: Vec<Repaint>,
}

/// URLs a fetch is already running for, with every reader waiting to repaint.
fn pending_remote() -> &'static Mutex<HashMap<String, PendingFetch>> {
    static PENDING: OnceLock<Mutex<HashMap<String, PendingFetch>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

const REMOTE_MAX_ATTEMPTS: u8 = 3;

/// Failed attempts per URL, bounded so a dead host does not retry forever.
fn remote_failures() -> &'static Mutex<HashMap<String, u8>> {
    static FAILURES: OnceLock<Mutex<HashMap<String, u8>>> = OnceLock::new();
    FAILURES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remote_failure_count(url: &str) -> u8 {
    remote_failures()
        .lock()
        .ok()
        .and_then(|failures| failures.get(url).copied())
        .unwrap_or(0)
}

fn note_remote_failure(url: &str) -> u8 {
    let Ok(mut failures) = remote_failures().lock() else {
        return REMOTE_MAX_ATTEMPTS;
    };
    let attempts = failures.entry(url.to_owned()).or_insert(0);
    *attempts = attempts.saturating_add(1);
    *attempts
}

fn clear_remote_failure(url: &str) {
    if let Ok(mut failures) = remote_failures().lock() {
        failures.remove(url);
    }
}

#[cfg(test)]
static TEST_HOLD_PENDING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
fn hold_pending_for_test(hold: bool) {
    TEST_HOLD_PENDING.store(hold, std::sync::atomic::Ordering::SeqCst);
}

fn image_cache() -> &'static ImageCache {
    static CACHE: OnceLock<ImageCache> = OnceLock::new();
    CACHE.get_or_init(|| ImageCache::new(std::sync::Arc::new(|| {})))
}

/// Saved remote bytes change the layout of every message whose layout reported that URL missing.
static REMOTE_GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

fn remote_generation() -> u64 {
    REMOTE_GENERATION.load(std::sync::atomic::Ordering::SeqCst)
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ThemeKey {
    surface: [u64; 4],
    fg: [u64; 4],
    link: [u64; 4],
    quote: [u64; 4],
    hover: [u64; 4],
    pressed: [u64; 4],
    dark: bool,
    body_font_size: u32,
    body_line_height: u32,
}

fn oklch_key(color: mailbox_tokens::color::Oklch) -> [u64; 4] {
    [
        color.l.to_bits(),
        color.c.to_bits(),
        color.h.to_bits(),
        color.alpha.to_bits(),
    ]
}

fn theme_key(theme: &MailLayoutTheme) -> ThemeKey {
    ThemeKey {
        surface: oklch_key(theme.surface),
        fg: oklch_key(theme.fg),
        link: oklch_key(theme.link),
        quote: oklch_key(theme.quote),
        hover: oklch_key(theme.hover),
        pressed: oklch_key(theme.pressed),
        dark: theme.dark,
        body_font_size: theme.body_font_size.to_bits(),
        body_line_height: theme.body_line_height.to_bits(),
    }
}

const HASH_SEED: u64 = 0xcbf2_9ce4_8422_2325;

fn hash_add(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn cid_hash(cid: &HashMap<String, Vec<u8>>) -> u64 {
    let mut entries: Vec<_> = cid.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let mut hash = HASH_SEED;
    hash = hash_add(hash, &(entries.len() as u64).to_le_bytes());
    for (key, bytes) in entries {
        hash = hash_add(hash, &(key.len() as u64).to_le_bytes());
        hash = hash_add(hash, key.as_bytes());
        hash = hash_add(hash, &(bytes.len() as u64).to_le_bytes());
        hash = hash_add(hash, bytes);
    }
    hash
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    message_id: String,
    html_hash: u64,
    html_len: usize,
    width_bits: u32,
    scale_bits: u32,
    theme: ThemeKey,
    images_allowed: bool,
    folds: Vec<String>,
    cid_hash: u64,
}

const LAYOUT_KEEP: usize = 64;

struct LayoutCache {
    map: HashMap<LayoutKey, MailLayout>,
    order: VecDeque<LayoutKey>,
}

impl LayoutCache {
    fn get(&self, key: &LayoutKey) -> Option<MailLayout> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: LayoutKey, layout: MailLayout) {
        if !self.map.contains_key(&key) {
            self.order.push_back(key.clone());
            while self.order.len() > LAYOUT_KEEP {
                if let Some(old) = self.order.pop_front() {
                    self.map.remove(&old);
                }
            }
        }
        self.map.insert(key, layout);
    }

    fn remove(&mut self, key: &LayoutKey) {
        if self.map.remove(key).is_some() {
            self.order.retain(|known| known != key);
        }
    }
}

fn layout_cache() -> &'static Mutex<LayoutCache> {
    static CACHE: OnceLock<Mutex<LayoutCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(LayoutCache {
            map: HashMap::new(),
            order: VecDeque::new(),
        })
    })
}

fn invalidate_layouts_for_url(url: &str) {
    let Ok(mut cache) = layout_cache().lock() else {
        return;
    };
    let stale: Vec<LayoutKey> = cache
        .map
        .iter()
        .filter(|(_, layout)| {
            layout
                .missing_remote_images
                .iter()
                .any(|missing| missing == url)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in stale {
        cache.remove(&key);
    }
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
    let repaint = s.handle.as_ref().map(|handle| {
        let handle = handle.clone();
        Repaint::app(std::sync::Arc::new(move || {
            handle.update_if(|_state, _tx| true);
        }))
    });
    let result = render_html_at_width_with_repaint(
        p,
        &message.id,
        &html,
        s.text_scale,
        images_allowed,
        index,
        reader_width,
        repaint.as_ref(),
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
    render_html_at_width_with_repaint(
        p,
        message_id,
        html,
        scale,
        images_allowed,
        index,
        layout_width,
        None,
    )
}

fn render_html_at_width_with_repaint(
    p: &Palette,
    message_id: &str,
    html: &str,
    scale: f32,
    images_allowed: bool,
    index: usize,
    layout_width: f32,
    repaint: Option<&Repaint>,
) -> El {
    let width = layout_width.max(1.0);
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let theme = theme_for(p);
    let cid = cid_images(message_id);
    let folds = expanded_folds_for(message_id);
    let mut fold_keys: Vec<String> = folds.iter().cloned().collect();
    fold_keys.sort();
    let key = LayoutKey {
        message_id: message_id.to_owned(),
        html_hash: hash_add(HASH_SEED, html.as_bytes()),
        html_len: html.len(),
        width_bits: width.to_bits(),
        scale_bits: scale.to_bits(),
        theme: theme_key(&theme),
        images_allowed,
        folds: fold_keys,
        cid_hash: cid_hash(&cid),
    };
    if let Some(layout) = layout_cache().lock().ok().and_then(|cache| cache.get(&key)) {
        if images_allowed {
            for url in &layout.missing_remote_images {
                queue_remote_fetch(url, repaint);
            }
        }
        return convert_layout(&layout, p, scale, html, index, message_id);
    }
    let mut layout = MailLayout::default();
    for attempt in 0..3 {
        let generation = remote_generation();
        let remote_images = remote_snapshot();
        let input = MailLayoutInput {
            html: html.to_owned(),
            viewport_width: width,
            text_scale: scale,
            theme: theme.clone(),
            images_allowed,
            cid_images: cid.clone(),
            remote_images,
            open_folds: folds.clone(),
        };
        #[cfg(test)]
        LAYOUT_BUILDS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        layout = layout_mail_html(input);
        if let Ok(mut cache) = layout_cache().lock() {
            cache.insert(key.clone(), layout.clone());
        }
        if remote_generation() == generation {
            for url in &layout.missing_remote_images {
                queue_remote_fetch(url, repaint);
            }
            break;
        }
        // New bytes arrived while this layout was running: drop the stale entry and redo.
        if let Ok(mut cache) = layout_cache().lock() {
            cache.remove(&key);
        }
        if attempt == 2 {
            break;
        }
    }
    convert_layout(&layout, p, scale, html, index, message_id)
}

#[cfg(test)]
static FETCH_REQUESTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn add_repaint(callbacks: &mut Vec<Repaint>, repaint: Option<&Repaint>) {
    let Some(repaint) = repaint else {
        return;
    };
    if !callbacks.iter().any(|known| known.id == repaint.id) {
        callbacks.push(repaint.clone());
    }
}

fn queue_remote_fetch(url: &str, repaint: Option<&Repaint>) {
    let service = mailbox_app_core::service::started();
    // Tests own network state: another module may have started the shared demo service, which
    // would otherwise spawn a real fetch and race the pending-fetch assertions.
    #[cfg(test)]
    let service = service.filter(|_| false);
    let start = {
        let Ok(mut pending) = pending_remote().lock() else {
            return;
        };
        if let Some(entry) = pending.get_mut(url) {
            add_repaint(&mut entry.callbacks, repaint);
            false
        } else if remote_failure_count(url) >= REMOTE_MAX_ATTEMPTS {
            false
        } else {
            let mut callbacks = Vec::new();
            add_repaint(&mut callbacks, repaint);
            pending.insert(url.to_owned(), PendingFetch { callbacks });
            true
        }
    };
    if !start {
        return;
    }
    #[cfg(test)]
    FETCH_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Some(service) = service {
        let fetch_url = url.to_owned();
        service.spawn(async move {
            let bytes = mailbox_app_core::public_host::fetch_image(&fetch_url).await;
            finish_remote_fetch(&fetch_url, bytes);
        });
    } else {
        #[cfg(test)]
        let hold = TEST_HOLD_PENDING.load(std::sync::atomic::Ordering::SeqCst);
        #[cfg(not(test))]
        let hold = false;
        if !hold {
            if let Ok(mut pending) = pending_remote().lock() {
                pending.remove(url);
            }
        }
    }
}

fn finish_remote_fetch(url: &str, bytes: Option<Vec<u8>>) {
    let callbacks = pending_remote()
        .lock()
        .ok()
        .and_then(|mut pending| pending.remove(url))
        .map(|entry| entry.callbacks)
        .unwrap_or_default();
    let stored = bytes.is_some_and(|bytes| store_remote_bytes(url, bytes));
    if stored {
        clear_remote_failure(url);
        REMOTE_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        invalidate_layouts_for_url(url);
        for repaint in callbacks {
            repaint.call();
        }
    } else {
        let _ = note_remote_failure(url);
    }
}

fn color_close(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() <= 0.01
        && (a.g - b.g).abs() <= 0.01
        && (a.b - b.b).abs() <= 0.01
        && (a.a - b.a).abs() <= 0.01
}

fn is_page_surface_box(mail_box: &MailBox, layout: &MailLayout, surface: Color) -> bool {
    let rect = mail_box.rect;
    let Some(background) = mail_box.background else {
        return false;
    };
    color_close(oklch_color(background), surface)
        && rect.x <= 0.5
        && rect.y <= 0.5
        && rect.width >= layout.width - 1.0
        && rect.height >= layout.height - 1.0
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
        .radius(metrics::radius::LG)
        .continuous_corners()
        .clip_rounded(metrics::radius::LG)
        .role("group")
        .selection_group(true);

    if layout.boxes.is_empty() && layout.texts.is_empty() && layout.images.is_empty() {
        let plain = mailbox_store::html_to_plain(html);
        if !plain.trim().is_empty() {
            return root.child(
                text(plain.trim().to_string())
                    .key(format!("mail-fallback-{index}"))
                    .w_full()
                    .font(typography::style("text-body", scale))
                    .color(p.fg())
                    .selectable(true)
                    .wrap(),
            );
        }
    }

    let card_surface = oklch_color(theme_for(p).surface);
    for (box_index, mail_box) in layout.boxes.iter().enumerate() {
        let rect = mail_box.rect;
        if rect.is_empty() {
            continue;
        }
        if let Some(background) = mail_box.background {
            if is_page_surface_box(mail_box, layout, card_surface) {
                // Let the message card's rounded background and hover fill show through.
            } else {
                let element = el()
                    .key(format!("mail-box-{index}-{box_index}"))
                    .absolute(rect.x, rect.y)
                    .w(rect.width)
                    .h(rect.height)
                    .fill(oklch_color(background));
                root = root.child(element);
            }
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
    if !run.family.trim().is_empty() {
        style = style.family(rune::Family::intern(&run.family));
    }
    if run.tracking.is_finite() && run.tracking.abs() > 0.0001 {
        style = style.tracking(run.tracking);
    }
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

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner())
    }
    use super::*;

    #[test]
    fn page_surface_background_yields_to_rounded_card_surface() {
        let base = mailbox_tokens::color::Oklch::new(0.8, 0.02, 250.0);
        let surface = oklch_color(base);
        let layout = MailLayout {
            width: 700.0,
            height: 200.0,
            ..MailLayout::default()
        };
        let full = MailBox {
            rect: MailRect {
                x: 0.0,
                y: 0.0,
                width: 700.0,
                height: 200.0,
            },
            background: Some(base),
            borders: Default::default(),
        };
        assert!(is_page_surface_box(&full, &layout, surface));
        let inner = MailBox {
            rect: MailRect {
                x: 40.0,
                y: 20.0,
                width: 300.0,
                height: 100.0,
            },
            ..full.clone()
        };
        assert!(!is_page_surface_box(&inner, &layout, surface));
    }

    #[test]
    fn store_remembers_and_evicts() {
        let _guard = test_lock();
        clear();
        remember("a", "<p>one</p>");
        assert_eq!(html_for("a").as_deref(), Some("<p>one</p>"));
        clear();
        assert!(html_for("a").is_none());
    }

    #[test]
    fn inline_image_render_does_not_wait_for_decode() {
        let _guard = test_lock();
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
        let _guard = test_lock();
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
        let _ = render_html_at_width(
            &p,
            "shared-cache",
            "<p>Unrelated body</p>",
            1.0,
            true,
            0,
            600.0,
        );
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

    const TEST_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR4nGP4z8DwH4QZYAwAR8oH+WdZbrcAAAAASUVORK5CYII=";

    fn test_png() -> Vec<u8> {
        crate::mail::blitz_layout::decode_base64(TEST_PNG_B64).expect("test png")
    }

    fn remove_remote(url: &str) {
        if let Ok(mut cache) = remote_bytes().lock() {
            Arc::make_mut(&mut *cache).remove(url);
        }
        if let Ok(mut pending) = pending_remote().lock() {
            pending.remove(url);
        }
        clear_remote_failure(url);
    }

    fn count_image_keys(element: &El) -> usize {
        let own = usize::from(
            element
                .key_ref()
                .is_some_and(|key| key.starts_with("mail-image-")),
        );
        own + element.children.iter().map(count_image_keys).sum::<usize>()
    }

    #[test]
    fn policy_change_produces_image_bearing_layout() {
        let _guard = test_lock();
        clear();
        let p = Palette::load("light");
        let url = "https://example.test/policy-change.png";
        remove_remote(url);
        if let Ok(mut cache) = remote_bytes().lock() {
            Arc::make_mut(&mut *cache).insert(url.to_string(), Arc::from(test_png()));
        }
        let html = format!(
            r#"<p>Hello reader</p><img src="{url}" alt="Remote badge" width="20" height="20">"#
        );
        let blocked = render_html_at_width(&p, "policy-msg", &html, 1.0, false, 0, 600.0);
        assert_eq!(count_image_keys(&blocked), 0);
        assert!(text_of_element(&blocked).contains("Remote badge"));
        let allowed = render_html_at_width(&p, "policy-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(count_image_keys(&allowed), 1);
        remove_remote(url);
        clear();
    }

    #[test]
    fn blocked_remote_image_has_no_image_resource_or_fetch() {
        let _guard = test_lock();
        clear();
        let p = Palette::load("light");
        let url = "https://example.test/blocked-resource.png";
        remove_remote(url);
        if let Ok(mut cache) = remote_bytes().lock() {
            Arc::make_mut(&mut *cache).insert(url.to_string(), Arc::from(test_png()));
        }
        FETCH_REQUESTS.store(0, std::sync::atomic::Ordering::Relaxed);
        let html = format!(r#"<img src="{url}" alt="Blocked badge" width="20" height="20">"#);
        let blocked = render_html_at_width(&p, "blocked-msg", &html, 1.0, false, 0, 600.0);
        assert_eq!(count_image_keys(&blocked), 0);
        assert!(text_of_element(&blocked).contains("Blocked badge"));
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            0,
            "blocked policy must not request remote bytes"
        );
        remove_remote(url);
        clear();
    }

    #[test]
    fn layout_cache_reuses_redraws_and_keys_policy_dimensions() {
        let _guard = test_lock();
        clear();
        let light = Palette::load("light");
        let dark = Palette::load("dark");
        let html = "<p>Cache body text</p>";
        let before = layout_build_count();
        let _ = render_html_at_width(&light, "cache-msg", html, 1.0, false, 0, 600.0);
        let first = layout_build_count();
        assert_eq!(first - before, 1);
        let _ = render_html_at_width(&light, "cache-msg", html, 1.0, false, 0, 600.0);
        assert_eq!(
            layout_build_count(),
            first,
            "redraw with the same key must reuse the cached layout"
        );
        let _ = render_html_at_width(&light, "cache-msg", html, 1.0, false, 0, 500.0);
        assert_eq!(layout_build_count(), first + 1, "width is part of the key");
        let _ = render_html_at_width(&light, "cache-msg", html, 1.5, false, 0, 600.0);
        assert_eq!(layout_build_count(), first + 2, "text scale is part of the key");
        let _ = render_html_at_width(&dark, "cache-msg", html, 1.0, false, 0, 600.0);
        assert_eq!(layout_build_count(), first + 3, "theme is part of the key");
        let _ = render_html_at_width(&light, "cache-msg", html, 1.0, true, 0, 600.0);
        assert_eq!(layout_build_count(), first + 4, "image policy is part of the key");
        clear();
    }

    #[test]
    fn pending_fetch_keeps_repaint_from_later_reader_render() {
        let _guard = test_lock();
        clear();
        hold_pending_for_test(true);
        let p = Palette::load("light");
        let url = "https://example.test/pending-callback.png";
        remove_remote(url);
        FETCH_REQUESTS.store(0, std::sync::atomic::Ordering::Relaxed);
        let html = format!(r#"<img src="{url}" alt="Remote badge" width="20" height="20">"#);
        let _ = render_html_at_width(&p, "signature-preview", &html, 1.0, true, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "first caller starts one fetch"
        );
        let woke = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let flag = woke.clone();
        let repaint = Repaint::custom(std::sync::Arc::new(move || {
            flag.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let _ = render_html_at_width_with_repaint(
            &p,
            "reader-message",
            &html,
            1.0,
            true,
            0,
            600.0,
            Some(&repaint),
        );
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "a later caller shares the pending fetch"
        );
        finish_remote_fetch(url, Some(test_png()));
        assert_eq!(
            woke.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "completion wakes the later reader caller"
        );
        hold_pending_for_test(false);
        remove_remote(url);
        clear();
    }

    #[test]
    fn pending_fetch_keeps_repaint_across_cache_hit() {
        let _guard = test_lock();
        clear();
        hold_pending_for_test(true);
        let p = Palette::load("light");
        let url = "https://example.test/cache-hit-callback.png";
        remove_remote(url);
        FETCH_REQUESTS.store(0, std::sync::atomic::Ordering::Relaxed);
        let html = format!(r#"<img src="{url}" alt="Cache badge" width="20" height="20">"#);
        let _ = render_html_at_width(&p, "same-callback", &html, 1.0, true, 0, 600.0);
        let woke = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let flag = woke.clone();
        let repaint = Repaint::custom(std::sync::Arc::new(move || {
            flag.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let _ = render_html_at_width_with_repaint(
            &p,
            "same-callback",
            &html,
            1.0,
            true,
            0,
            600.0,
            Some(&repaint),
        );
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "cache hit must not start another fetch"
        );
        finish_remote_fetch(url, Some(test_png()));
        assert_eq!(
            woke.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "cache hit registers reader interest in the pending fetch"
        );
        hold_pending_for_test(false);
        remove_remote(url);
        clear();
    }

    #[test]
    fn failed_remote_fetch_retries_bounded_on_redraw() {
        let _guard = test_lock();
        clear();
        hold_pending_for_test(true);
        let p = Palette::load("light");
        let url = "https://example.test/retry.png";
        remove_remote(url);
        FETCH_REQUESTS.store(0, std::sync::atomic::Ordering::Relaxed);
        let html = format!(r#"<img src="{url}" alt="Retry badge" width="20" height="20">"#);
        let _ = render_html_at_width(&p, "retry-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed), 1);
        finish_remote_fetch(url, None);
        let placeholder = render_html_at_width(&p, "retry-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(count_image_keys(&placeholder), 0);
        assert!(text_of_element(&placeholder).contains("Retry badge"));
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            2,
            "a redraw retries a failed fetch"
        );
        finish_remote_fetch(url, None);
        let _ = render_html_at_width(&p, "retry-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            3,
            "retry is bounded to three attempts"
        );
        finish_remote_fetch(url, None);
        let _ = render_html_at_width(&p, "retry-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            3,
            "no retry after the attempt limit"
        );
        hold_pending_for_test(false);
        remove_remote(url);
        clear();
    }

    #[test]
    fn arriving_remote_bytes_invalidate_affected_layout_and_repaint() {
        let _guard = test_lock();
        clear();
        let p = Palette::load("light");
        let url_a = "https://example.test/arrive-a.png";
        let url_b = "https://example.test/arrive-b.png";
        remove_remote(url_a);
        remove_remote(url_b);
        let html_a = format!(r#"<img src="{url_a}" alt="A badge" width="20" height="20">"#);
        let html_b = format!(r#"<img src="{url_b}" alt="B badge" width="20" height="20">"#);
        hold_pending_for_test(true);
        let woke = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let flag = woke.clone();
        let repaint = Repaint::custom(std::sync::Arc::new(move || {
            flag.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let _ = render_html_at_width_with_repaint(
            &p, "arrive-a", &html_a, 1.0, true, 0, 600.0, Some(&repaint),
        );
        let _ = render_html_at_width_with_repaint(
            &p, "arrive-b", &html_b, 1.0, true, 0, 600.0, Some(&repaint),
        );
        let builds = layout_build_count();
        let _ = render_html_at_width(&p, "arrive-a", &html_a, 1.0, true, 0, 600.0);
        let _ = render_html_at_width(&p, "arrive-b", &html_b, 1.0, true, 0, 600.0);
        assert_eq!(layout_build_count(), builds, "pre-arrival redraws are cached");
        finish_remote_fetch(url_a, Some(test_png()));
        assert_eq!(
            woke.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "arriving bytes must wake the reader"
        );
        let a = render_html_at_width(&p, "arrive-a", &html_a, 1.0, true, 0, 600.0);
        assert_eq!(
            layout_build_count(),
            builds + 1,
            "only the affected layout is invalidated"
        );
        assert_eq!(count_image_keys(&a), 1);
        let _ = render_html_at_width(&p, "arrive-a", &html_a, 1.0, true, 0, 600.0);
        assert_eq!(layout_build_count(), builds + 1, "new bytes layout stays cached");
        let b = render_html_at_width(&p, "arrive-b", &html_b, 1.0, true, 0, 600.0);
        assert_eq!(layout_build_count(), builds + 1, "unaffected layout stays cached");
        assert_eq!(count_image_keys(&b), 0);
        finish_remote_fetch(url_b, None);
        let failed = render_html_at_width(&p, "arrive-b", &html_b, 1.0, true, 0, 600.0);
        assert_eq!(count_image_keys(&failed), 0);
        assert!(text_of_element(&failed).contains("B badge"));
        assert_eq!(
            woke.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "a failed fetch leaves the placeholder without a redraw"
        );
        hold_pending_for_test(false);
        remove_remote(url_a);
        remove_remote(url_b);
        clear();
    }

    #[test]
    fn service_unavailable_does_not_consume_fetch_attempts() {
        let _guard = test_lock();
        clear();
        hold_pending_for_test(false);
        let p = Palette::load("light");
        let url = "https://example.test/service-recovers.png";
        remove_remote(url);
        FETCH_REQUESTS.store(0, std::sync::atomic::Ordering::Relaxed);
        let html = format!(r#"<img src="{url}" alt="Recover badge" width="20" height="20">"#);
        for _ in 0..4 {
            let _ = render_html_at_width(&p, "recover-msg", &html, 1.0, true, 0, 600.0);
        }
        assert_eq!(
            remote_failure_count(url),
            0,
            "service unavailable is not a completed fetch attempt"
        );
        let attempts = FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed);
        hold_pending_for_test(true);
        let _ = render_html_at_width(&p, "recover-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(
            FETCH_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
            attempts + 1,
            "available service starts a request after unavailable redraws"
        );
        finish_remote_fetch(url, Some(test_png()));
        let recovered = render_html_at_width(&p, "recover-msg", &html, 1.0, true, 0, 600.0);
        assert_eq!(count_image_keys(&recovered), 1, "bytes draw after service recovers");
        hold_pending_for_test(false);
        remove_remote(url);
        clear();
    }

    #[test]
    fn repeated_redraws_keep_one_logical_reader_waiter() {
        let _guard = test_lock();
        clear();
        hold_pending_for_test(true);
        let p = Palette::load("light");
        let url = "https://example.test/single-waiter.png";
        remove_remote(url);
        let html = format!(r#"<img src="{url}" alt="Waiter badge" width="20" height="20">"#);
        let first_woke = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let first_flag = first_woke.clone();
        let first_repaint = Repaint::app(std::sync::Arc::new(move || {
            first_flag.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let _ = render_html_at_width_with_repaint(
            &p,
            "waiter-msg",
            &html,
            1.0,
            true,
            0,
            600.0,
            Some(&first_repaint),
        );
        let later_woke = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        for _ in 0..5 {
            let later_flag = later_woke.clone();
            let repaint = Repaint::app(std::sync::Arc::new(move || {
                later_flag.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }));
            let _ = render_html_at_width_with_repaint(
                &p,
                "waiter-msg",
                &html,
                1.0,
                true,
                0,
                600.0,
                Some(&repaint),
            );
        }
        finish_remote_fetch(url, Some(test_png()));
        assert_eq!(
            first_woke.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "the first reader waiter repaints once"
        );
        assert_eq!(
            later_woke.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "repeated redraws must not add extra reader waiters"
        );
        hold_pending_for_test(false);
        remove_remote(url);
        clear();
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
        let _guard = test_lock();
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
        let _guard = test_lock();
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
        let _guard = test_lock();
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
        let _guard = test_lock();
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
