//! Pure Rust HTML mail layout on headless Blitz.
//!
//! The seam takes resolved Mailbox theme colors and local image bytes. It never performs network
//! requests: remote images are served only from the provided resource map when the reader policy
//! allows them. Rune converts the returned `MailLayout` into native elements.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use blitz_dom::node::{NodeData, TextLayout};
use blitz_dom::{
    BaseDocument, CopyStyleGetters, DocumentConfig, DocumentMutator, NodeId, QualName, local_name,
    ns,
};
use blitz_html::HtmlDocument;
use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};
use blitz_traits::shell::{ColorScheme, Viewport};
use mailbox_tokens::color::Oklch;
use parley::PositionedLayoutItem;
use style::color::AbsoluteColor;
use style::properties::ComputedValues;
use style::properties::generated::longhands::visibility::computed_value::T as StyloVisibility;
use style::values::computed::TextDecorationLine;

/// Resolved colors and typography for one layout pass.
#[derive(Clone, Debug)]
pub struct MailLayoutTheme {
    pub surface: Oklch,
    pub fg: Oklch,
    pub link: Oklch,
    pub quote: Oklch,
    pub hover: Oklch,
    pub pressed: Oklch,
    pub dark: bool,
    /// Unscaled body font size in CSS pixels.
    pub body_font_size: f32,
    /// Unscaled body line height in CSS pixels.
    pub body_line_height: f32,
}

/// Everything the headless layout needs for one message body.
#[derive(Clone, Debug)]
pub struct MailLayoutInput {
    pub html: String,
    pub viewport_width: f32,
    pub text_scale: f32,
    pub theme: MailLayoutTheme,
    /// The reader's remote-image decision. When false, remote images never load.
    pub images_allowed: bool,
    /// Inline bytes keyed by content id (`logo@example.com`).
    pub cid_images: HashMap<String, Vec<u8>>,
    /// Already fetched remote bytes keyed by absolute `http`/`https` URL.
    pub remote_images: HashMap<String, Vec<u8>>,
}

/// A rectangle in CSS pixels relative to the message block's top-left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MailRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl MailRect {
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn contains_rect(self, inner: MailRect) -> bool {
        inner.x >= self.x
            && inner.y >= self.y
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }
}

/// One painted box edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MailBorderSide {
    pub width: f32,
    pub color: Oklch,
}

/// The four border edges of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MailBorders {
    pub top: Option<MailBorderSide>,
    pub right: Option<MailBorderSide>,
    pub bottom: Option<MailBorderSide>,
    pub left: Option<MailBorderSide>,
}

impl MailBorders {
    pub fn is_empty(self) -> bool {
        self.top.is_none() && self.right.is_none() && self.bottom.is_none() && self.left.is_none()
    }
}

/// A positioned background and border box.
#[derive(Clone, Debug)]
pub struct MailBox {
    pub rect: MailRect,
    pub background: Option<Oklch>,
    pub borders: MailBorders,
    pub radius: f32,
}

/// A positioned line of text, ready for a native Rune text label.
#[derive(Clone, Debug)]
pub struct MailTextRun {
    pub rect: MailRect,
    pub text: String,
    pub color: Oklch,
    pub font_size: f32,
    pub line_height: f32,
    pub weight: f32,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub mono: bool,
    /// Normalized `http`/`https`/`mailto` URL when this run is inside a link.
    pub link: Option<String>,
}

/// A positioned inline image.
#[derive(Clone, Debug)]
pub struct MailImage {
    pub rect: MailRect,
    pub bytes: Vec<u8>,
    pub alt: String,
}

/// A clickable link overlay rectangle.
#[derive(Clone, Debug)]
pub struct MailLink {
    pub rect: MailRect,
    pub url: String,
}

/// The laid-out HTML mail, in document order and CSS pixels.
#[derive(Clone, Debug, Default)]
pub struct MailLayout {
    pub width: f32,
    pub height: f32,
    pub boxes: Vec<MailBox>,
    pub texts: Vec<MailTextRun>,
    pub images: Vec<MailImage>,
    pub links: Vec<MailLink>,
}

struct LocalResources {
    resources: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl NetProvider for LocalResources {
    fn fetch(&self, _doc_id: usize, request: Request, handler: Box<dyn NetHandler>) {
        let key = request.url.as_str().to_owned();
        let bytes = self
            .resources
            .lock()
            .ok()
            .and_then(|map| map.get(&key).cloned());
        match bytes {
            Some(bytes) => handler.bytes(key, Bytes::from(bytes)),
            None => handler.error(key, "blocked".to_string()),
        }
    }
}

struct Sanitized {
    images: HashMap<NodeId, Vec<u8>>,
    links: HashMap<NodeId, String>,
}

struct Prepare<'a> {
    cid: &'a HashMap<String, Vec<u8>>,
    remote: &'a HashMap<String, Vec<u8>>,
    images_allowed: bool,
    images: &'a mut HashMap<NodeId, Vec<u8>>,
    links: &'a mut HashMap<NodeId, String>,
    resources: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    counter: usize,
}

/// Lay out HTML mail with headless Blitz. Performs no network requests.
pub fn layout_mail_html(input: MailLayoutInput) -> MailLayout {
    let scale = if input.text_scale.is_finite() && input.text_scale > 0.0 {
        input.text_scale
    } else {
        1.0
    };
    let look = format!(
        "--hb-scheme:{};--hb-surface:{};--hb-fg:{};--hb-link:{};--hb-quote:{};--hb-hover:{};--hb-pressed:{};--hb-font:Geist, sans-serif;--hb-size:{}px;--hb-line:{}px;--hb-bleed:0px;--hb-show:Show quoted text",
        if input.theme.dark { "dark" } else { "light" },
        mailbox_app_core::mail_theme::legacy_css(input.theme.surface),
        mailbox_app_core::mail_theme::legacy_css(input.theme.fg),
        mailbox_app_core::mail_theme::legacy_css(input.theme.link),
        mailbox_app_core::mail_theme::legacy_css(input.theme.quote),
        mailbox_app_core::mail_theme::legacy_css(input.theme.hover),
        mailbox_app_core::mail_theme::legacy_css(input.theme.pressed),
        (input.theme.body_font_size * scale).max(1.0),
        (input.theme.body_line_height * scale).max(1.0),
    );
    let document = mailbox_app_core::html::document(&input.html, input.images_allowed, &look, true);

    let resources = Arc::new(Mutex::new(HashMap::new()));
    let provider = Arc::new(LocalResources {
        resources: resources.clone(),
    });
    let width = input.viewport_width.max(1.0);
    let viewport = Viewport::new(
        width.ceil() as u32,
        2000,
        1.0,
        if input.theme.dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        },
    );
    let config = DocumentConfig {
        viewport: Some(viewport),
        base_url: Some("https://mailbox.invalid/".to_string()),
        net_provider: Some(provider),
        incremental: Some(false),
        ..DocumentConfig::default()
    };

    let mut doc = HtmlDocument::from_html(&document, config);
    let mut image_map = HashMap::new();
    let mut link_map = HashMap::new();
    {
        let mut mutr = doc.mutate();
        let mut prep = Prepare {
            cid: &input.cid_images,
            remote: &input.remote_images,
            images_allowed: input.images_allowed,
            images: &mut image_map,
            links: &mut link_map,
            resources: resources.clone(),
            counter: 0,
        };
        let root = mutr.doc.root_node().id;
        prepare_node(&mut mutr, root, &mut prep);
        drop(mutr);
    }
    let sanitized = Sanitized {
        images: image_map,
        links: link_map,
    };

    doc.resolve_at_time_origin();
    for _ in 0..3 {
        doc.handle_messages();
        doc.resolve_at_frame_time();
    }
    doc.handle_messages();

    let mut layout = MailLayout {
        width,
        height: 1.0,
        ..MailLayout::default()
    };
    let root_id = doc.root_element().id;
    walk_children(&doc, root_id, None, &sanitized, &mut layout);

    let mut max_right = width;
    let mut max_bottom = 1.0f32;
    for mail_box in &layout.boxes {
        if mail_box.rect.x >= 0.0 && mail_box.rect.y >= 0.0 {
            max_right = max_right.max(mail_box.rect.right());
            max_bottom = max_bottom.max(mail_box.rect.bottom());
        }
    }
    for text in &layout.texts {
        max_right = max_right.max(text.rect.right());
        max_bottom = max_bottom.max(text.rect.bottom());
    }
    for image in &layout.images {
        max_right = max_right.max(image.rect.right());
        max_bottom = max_bottom.max(image.rect.bottom());
    }
    layout.width = max_right;
    layout.height = max_bottom.max(1.0);
    layout
}

fn prepare_node(mutr: &mut DocumentMutator<'_>, id: NodeId, prep: &mut Prepare<'_>) {
    let Some(node) = mutr.doc.get_node(id) else {
        return;
    };
    let Some(element) = node.element_data() else {
        let children = node.children.clone();
        for child in children {
            prepare_node(mutr, child, prep);
        }
        return;
    };
    let tag = element.name.local.to_string();
    let children = node.children.clone();
    let href = element.attr(local_name!("href")).map(str::to_owned);
    let src = element.attr(local_name!("src")).map(str::to_owned);
    let alt = element
        .attr(local_name!("alt"))
        .unwrap_or_default()
        .to_string();

    match tag.as_str() {
        "script" | "noscript" | "template" | "meta" | "link" | "base" | "iframe" | "object"
        | "embed" | "input" | "button" | "select" | "textarea" | "option" | "applet"
        | "frame" | "frameset" => {
            mutr.remove_node(id);
            return;
        }
        "form" => {
            if children.is_empty() {
                mutr.remove_node(id);
            } else {
                mutr.replace_node_with(id, &children);
                for child in children {
                    prepare_node(mutr, child, prep);
                }
            }
            return;
        }
        "a" => {
            let normalized = href.as_deref().and_then(normalize_link);
            if let Some(url) = normalized {
                prep.links.insert(id, url.clone());
                mutr.set_attribute(id, attr_name("href"), &url);
            } else {
                mutr.clear_attribute(id, attr_name("href"));
            }
        }
        "img" => {
            let bytes = src
                .as_deref()
                .map(str::trim)
                .and_then(|src| local_image_bytes(src, prep));
            match bytes {
                Some(bytes) => {
                    let key = format!("mailbox-img://local/{}", prep.counter);
                    prep.counter += 1;
                    if let Ok(mut map) = prep.resources.lock() {
                        map.insert(key.clone(), bytes.clone());
                    }
                    prep.images.insert(id, bytes);
                    mutr.set_attribute(id, attr_name("src"), &key);
                    mutr.clear_attribute(id, attr_name("srcset"));
                }
                None => {
                    if alt.trim().is_empty() {
                        mutr.remove_node(id);
                    } else {
                        let text = mutr.create_text_node(&alt);
                        mutr.replace_node_with(id, &[text]);
                    }
                }
            }
            return;
        }
        _ => {}
    }

    for child in children {
        prepare_node(mutr, child, prep);
    }
}

fn local_image_bytes(src: &str, prep: &Prepare<'_>) -> Option<Vec<u8>> {
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("data:") {
        return decode_data_url(src).filter(|bytes| !bytes.is_empty());
    }
    if lower.starts_with("cid:") {
        let id = percent_decode_str(src["cid:".len()..].trim());
        return lookup_cid(prep.cid, &id);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("//") {
        if !prep.images_allowed {
            return None;
        }
        let url = if lower.starts_with("//") {
            format!("https:{src}")
        } else {
            src.to_string()
        };
        return lookup_remote(prep.remote, &url);
    }
    None
}

fn lookup_cid(map: &HashMap<String, Vec<u8>>, id: &str) -> Option<Vec<u8>> {
    map.iter()
        .find(|(key, _)| {
            key.eq_ignore_ascii_case(id)
                || key.split('@').next() == Some(id)
                || id.split('@').next() == Some(key.as_str())
        })
        .map(|(_, bytes)| bytes.clone())
}

fn lookup_remote(map: &HashMap<String, Vec<u8>>, url: &str) -> Option<Vec<u8>> {
    if let Some(bytes) = map.get(url) {
        return Some(bytes.clone());
    }
    map.iter()
        .find(|(key, _)| {
            let key = key.trim();
            let normalized = if key.starts_with("//") {
                format!("https:{key}")
            } else {
                key.to_string()
            };
            normalized == url
        })
        .map(|(_, bytes)| bytes.clone())
}

fn attr_name(name: &'static str) -> QualName {
    let local = match name {
        "href" => local_name!("href"),
        "src" => local_name!("src"),
        "srcset" => local_name!("srcset"),
        _ => local_name!("src"),
    };
    QualName::new(None, ns!(), local)
}

/// Normalize an anchor href to `http`, `https` or `mailto`.
pub(crate) fn normalize_link(raw: &str) -> Option<String> {
    let url = raw.trim();
    if url.is_empty() || url.starts_with('#') {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    let candidate = if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
    {
        url.to_owned()
    } else if lower.starts_with("//") {
        format!("https:{url}")
    } else if let Some(rest) = lower.strip_prefix("www.") {
        format!("https://www.{rest}")
    } else {
        return None;
    };
    if mailbox_app_core::reader_windows::external_link_allowed(&candidate) {
        Some(candidate)
    } else {
        None
    }
}

fn decode_data_url(src: &str) -> Option<Vec<u8>> {
    let rest = src.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if meta.to_ascii_lowercase().contains(";base64") {
        decode_base64(data)
    } else {
        Some(percent_decode_bytes(data))
    }
}

pub(crate) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for ch in input.bytes() {
        let value = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn percent_decode_bytes(input: &str) -> Vec<u8> {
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
    out
}

fn percent_decode_str(input: &str) -> String {
    String::from_utf8_lossy(&percent_decode_bytes(input)).into_owned()
}

fn oklch(color: AbsoluteColor) -> Oklch {
    let srgb = color.to_color_space(style::color::ColorSpace::Srgb);
    let [r, g, b, a] = *srgb.raw_components();
    let channel = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0) as f64
        } else {
            0.0
        }
    };
    Oklch::from_srgb([channel(r), channel(g), channel(b)]).with_alpha(channel(a))
}

fn style_color(styles: &ComputedValues, color: &style::values::computed::Color) -> Oklch {
    oklch(styles.resolve_color(color))
}

fn node_rect(node: &blitz_dom::Node) -> MailRect {
    let abs = node.absolute_position(0.0, 0.0);
    let size = node.final_layout().size;
    MailRect {
        x: abs.x,
        y: abs.y,
        width: size.width,
        height: size.height,
    }
}

fn content_rect(node: &blitz_dom::Node) -> MailRect {
    let abs = node.absolute_position(0.0, 0.0);
    let layout = node.final_layout();
    MailRect {
        x: abs.x + layout.border.left + layout.padding.left,
        y: abs.y + layout.border.top + layout.padding.top,
        width: layout.content_box_width(),
        height: layout.content_box_height(),
    }
}

fn box_from_node(node: &blitz_dom::Node, styles: &ComputedValues) -> Option<MailBox> {
    let rect = node_rect(node);
    if rect.is_empty() {
        return None;
    }
    let background = style_color(styles, &styles.get_background().background_color);
    let background = (background.alpha > 0.001).then_some(background);
    let border = styles.get_border();
    let sides = [
        (
            border.border_top_style,
            &border.border_top_color,
            &border.border_top_width,
        ),
        (
            border.border_right_style,
            &border.border_right_color,
            &border.border_right_width,
        ),
        (
            border.border_bottom_style,
            &border.border_bottom_color,
            &border.border_bottom_width,
        ),
        (
            border.border_left_style,
            &border.border_left_color,
            &border.border_left_width,
        ),
    ];
    let mut parsed = [None; 4];
    for (index, (style, color, width)) in sides.into_iter().enumerate() {
        if style.none_or_hidden() {
            continue;
        }
        let width = width.0.to_f32_px();
        if width <= 0.01 {
            continue;
        }
        let color = style_color(styles, color);
        if color.alpha <= 0.001 {
            continue;
        }
        parsed[index] = Some(MailBorderSide { width, color });
    }
    let borders = MailBorders {
        top: parsed[0],
        right: parsed[1],
        bottom: parsed[2],
        left: parsed[3],
    };
    if background.is_none() && borders.is_empty() {
        return None;
    }
    Some(MailBox {
        rect,
        background,
        borders,
        radius: 0.0,
    })
}

fn layout_children(node: &blitz_dom::Node) -> Vec<NodeId> {
    if let Some(children) = &*node.layout_children.borrow() {
        return children.iter().copied().collect();
    }
    node.children.to_vec()
}

fn walk_children(
    doc: &BaseDocument,
    node_id: NodeId,
    current_link: Option<&str>,
    sanitized: &Sanitized,
    layout: &mut MailLayout,
) {
    let Some(node) = doc.get_node(node_id) else {
        return;
    };
    walk_node(doc, node, current_link, sanitized, layout);
}

fn walk_node(
    doc: &BaseDocument,
    node: &blitz_dom::Node,
    current_link: Option<&str>,
    sanitized: &Sanitized,
    layout: &mut MailLayout,
) {
    let node_id = node.id;
    match &node.data {
        NodeData::Document(_) => {
            for child in layout_children(node) {
                walk_children(doc, child, current_link, sanitized, layout);
            }
        }
        NodeData::AnonymousBlock(element) => {
            if let Some(inline) = element.inline_layout_data.as_deref() {
                if let Some(styles) = node.primary_styles() {
                    if styles.get_inherited_box().visibility == StyloVisibility::Visible {
                        extract_inline_text(doc, node, inline, &styles, sanitized, layout);
                    }
                }
            }
            for child in layout_children(node) {
                walk_children(doc, child, current_link, sanitized, layout);
            }
        }
        NodeData::Text(_) | NodeData::Comment { .. } => {}
        NodeData::Element(element) => {
            let Some(styles) = node.primary_styles() else {
                return;
            };
            let display = styles.clone_display();
            if display.is_none() || styles.get_inherited_box().visibility != StyloVisibility::Visible {
                return;
            }
            if styles.clone_opacity() == 0.0 {
                return;
            }
            if display.is_contents() && !node.flags.is_inline_root() {
                for child in layout_children(node) {
                    walk_children(doc, child, current_link, sanitized, layout);
                }
                return;
            }
            let tag = element.name.local.to_string();
            let next_link = sanitized
                .links
                .get(&node_id)
                .map(String::as_str)
                .or(current_link);

            let inline_layout = element.inline_layout_data.as_deref();
            if !display.is_contents() {
                if let Some(mail_box) = box_from_node(node, &styles) {
                    layout.boxes.push(mail_box);
                }
            }

            if tag == "img" {
                if let Some(bytes) = sanitized.images.get(&node_id) {
                    let rect = content_rect(node);
                    if !rect.is_empty() {
                        let alt = element
                            .attr(local_name!("alt"))
                            .unwrap_or_default()
                            .to_string();
                        layout.images.push(MailImage {
                            rect,
                            bytes: bytes.clone(),
                            alt,
                        });
                        if let Some(url) = next_link {
                            layout.links.push(MailLink {
                                rect,
                                url: url.to_string(),
                            });
                        }
                    }
                }
                return;
            }

            if let Some(inline) = inline_layout {
                extract_inline_text(doc, node, inline, &styles, sanitized, layout);
            }

            for child in layout_children(node) {
                walk_children(doc, child, next_link, sanitized, layout);
            }

            if let Some(url) = sanitized.links.get(&node_id) {
                let rect = node_rect(node);
                if !rect.is_empty()
                    && inline_layout.is_none()
                    && tag != "img"
                    && !layout
                        .links
                        .iter()
                        .any(|link| rect.contains_rect(link.rect) && link.url == *url)
                {
                    layout.links.push(MailLink {
                        rect,
                        url: url.clone(),
                    });
                }
            }
        }
    }
}

fn extract_inline_text(
    doc: &BaseDocument,
    root_node: &blitz_dom::Node,
    inline: &TextLayout,
    root_styles: &ComputedValues,
    sanitized: &Sanitized,
    layout: &mut MailLayout,
) {
    let layout_scale = inline.layout.scale().max(0.0001);
    let abs = root_node.absolute_position(0.0, 0.0);
    let root_layout = root_node.final_layout();
    let content_x = abs.x
        + root_layout.border.left
        + root_layout.padding.left
        + inline.content_box_subpixel_offset.x;
    let content_y = abs.y
        + root_layout.border.top
        + root_layout.padding.top
        + inline.content_box_subpixel_offset.y
        + inline.block_offset;

    for line in inline.layout.lines() {
        let metrics = line.metrics();
        let line_top = content_y + metrics.block_min_coord / layout_scale;
        let line_height = ((metrics.block_max_coord - metrics.block_min_coord) / layout_scale)
            .max(metrics.line_height / layout_scale)
            .max(1.0);
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                continue;
            };
            let run = glyph_run.run();
            let raw = inline.text.get(run.text_range()).unwrap_or_default();
            let text: String = raw.chars().filter(|ch| *ch != '\u{FFFC}').collect();
            if text.trim().is_empty() {
                continue;
            }
            let span_id = glyph_run.style().brush.id;
            let span_node = doc.get_node(span_id).unwrap_or(root_node);
            let span_styles = span_node.primary_styles();
            let styles: &ComputedValues = span_styles
                .as_deref()
                .map(|styles| &**styles)
                .unwrap_or(root_styles);
            let color = oklch(styles.get_inherited_text().color);
            if color.alpha <= 0.001 {
                continue;
            }
            let font = styles.get_font();
            let font_size = (run.font_size() / layout_scale).max(1.0);
            let weight = font.font_weight.value();
            let italic = font.font_style != style::values::computed::FontStyle::normal();
            let mono = is_mono_span(doc, span_id);
            let (underline, strike) = decorations(doc, span_id);
            let link = link_for_node(doc, span_id, &sanitized.links);
            let underline = underline || link.is_some();
            let x = content_x + glyph_run.offset() / layout_scale;
            let width = (glyph_run.advance() / layout_scale).max(0.0);
            let rect = MailRect {
                x,
                y: line_top,
                width,
                height: line_height,
            };
            if rect.is_empty() {
                continue;
            }
            if span_id != root_node.id {
                let bg = style_color(styles, &styles.get_background().background_color);
                if bg.alpha > 0.001 {
                    layout.boxes.push(MailBox {
                        rect,
                        background: Some(bg),
                        borders: MailBorders::default(),
                        radius: 0.0,
                    });
                }
            }
            if let Some(url) = &link {
                layout.links.push(MailLink {
                    rect,
                    url: url.clone(),
                });
            }
            layout.texts.push(MailTextRun {
                rect,
                text,
                color,
                font_size,
                line_height,
                weight,
                italic,
                underline,
                strike,
                mono,
                link,
            });
        }
    }
}

fn is_mono_span(doc: &BaseDocument, node_id: NodeId) -> bool {
    let mut current = Some(node_id);
    while let Some(id) = current {
        let Some(node) = doc.get_node(id) else {
            break;
        };
        if let Some(element) = node.element_data() {
            let local = element.name.local.as_ref();
            if matches!(local, "code" | "kbd" | "samp" | "tt" | "pre") {
                return true;
            }
        }
        current = node.parent;
    }
    false
}

fn decorations(doc: &BaseDocument, node_id: NodeId) -> (bool, bool) {
    let mut underline = false;
    let mut strike = false;
    let mut current = Some(node_id);
    while let Some(id) = current {
        let Some(node) = doc.get_node(id) else {
            break;
        };
        if let Some(styles) = node.primary_styles() {
            let line = styles.get_text().text_decoration_line;
            underline |= line.contains(TextDecorationLine::UNDERLINE);
            strike |= line.contains(TextDecorationLine::LINE_THROUGH);
        }
        current = node.parent;
    }
    (underline, strike)
}

fn link_for_node(
    doc: &BaseDocument,
    node_id: NodeId,
    links: &HashMap<NodeId, String>,
) -> Option<String> {
    let mut current = Some(node_id);
    while let Some(id) = current {
        if let Some(url) = links.get(&id) {
            return Some(url.clone());
        }
        let Some(node) = doc.get_node(id) else {
            break;
        };
        current = node.parent;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use mailbox_tokens::color::{Oklch, contrast};

    const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR4nGP4z8DwH4QZYAwAR8oH+WdZbrcAAAAASUVORK5CYII=";

    fn png() -> Vec<u8> {
        decode_base64(PNG_B64).expect("test png")
    }

    fn decode_base64(input: &str) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut buf = 0u32;
        let mut bits = 0u32;
        for ch in input.bytes() {
            let value = match ch {
                b'A'..=b'Z' => ch - b'A',
                b'a'..=b'z' => ch - b'a' + 26,
                b'0'..=b'9' => ch - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' => break,
                b' ' | b'\n' | b'\r' | b'\t' => continue,
                _ => return None,
            };
            buf = (buf << 6) | u32::from(value);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buf >> bits) as u8);
            }
        }
        Some(out)
    }

    fn theme(light: bool) -> MailLayoutTheme {
        if light {
            MailLayoutTheme {
                surface: Oklch::parse("oklch(0.985 0 0)").unwrap(),
                fg: Oklch::parse("oklch(0.22 0.01 270)").unwrap(),
                link: Oklch::parse("oklch(0.50 0.19 270)").unwrap(),
                quote: Oklch::parse("oklch(0.86 0.01 270)").unwrap(),
                hover: Oklch::parse("oklch(0.95 0.005 270)").unwrap(),
                pressed: Oklch::parse("oklch(0.92 0.008 270)").unwrap(),
                dark: false,
                body_font_size: 14.0,
                body_line_height: 22.0,
            }
        } else {
            MailLayoutTheme {
                surface: Oklch::parse("oklch(0.20 0.008 270)").unwrap(),
                fg: Oklch::parse("oklch(0.95 0.005 270)").unwrap(),
                link: Oklch::parse("oklch(0.78 0.13 270)").unwrap(),
                quote: Oklch::parse("oklch(0.38 0.01 270)").unwrap(),
                hover: Oklch::parse("oklch(0.25 0.01 270)").unwrap(),
                pressed: Oklch::parse("oklch(0.29 0.01 270)").unwrap(),
                dark: true,
                body_font_size: 14.0,
                body_line_height: 22.0,
            }
        }
    }

    fn input(html: &str, theme: MailLayoutTheme) -> MailLayoutInput {
        MailLayoutInput {
            html: html.to_string(),
            viewport_width: 600.0,
            text_scale: 1.0,
            theme,
            images_allowed: false,
            cid_images: HashMap::new(),
            remote_images: HashMap::new(),
        }
    }

    fn text_of(layout: &MailLayout) -> String {
        layout
            .texts
            .iter()
            .map(|run| run.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn containing_background(layout: &MailLayout, rect: MailRect) -> Option<Oklch> {
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        layout
            .boxes
            .iter()
            .filter(|box_| {
                let r = box_.rect;
                box_.background.is_some()
                    && cx >= r.x
                    && cx <= r.right()
                    && cy >= r.y
                    && cy <= r.bottom()
            })
            .last()
            .and_then(|box_| box_.background)
    }

    #[test]
    fn nested_tables_keep_their_cell_backgrounds() {
        let html = r#"<table width="600" cellpadding="8" style="background-color:#e0e0e0">
            <tr><td style="background-color:#d00000">
              <table width="300" style="background-color:#1030c0">
                <tr><td style="background-color:#10a020;padding:12px">Nested cell</td></tr>
              </table>
            </td></tr>
        </table>"#;
        for dark in [false, true] {
            let layout = layout_mail_html(input(html, theme(!dark)));
            let colored: Vec<&MailBox> = layout
                .boxes
                .iter()
                .filter(|b| b.background.is_some() && !b.rect.is_empty())
                .collect();
            assert!(colored.len() >= 3, "dark={dark}: boxes={:?}", layout.boxes);
            let largest = colored
                .iter()
                .max_by(|a, b| {
                    (a.rect.width * a.rect.height)
                        .total_cmp(&(b.rect.width * b.rect.height))
                })
                .unwrap();
            let smallest = colored
                .iter()
                .min_by(|a, b| {
                    (a.rect.width * a.rect.height)
                        .total_cmp(&(b.rect.width * b.rect.height))
                })
                .unwrap();
            assert!(largest.rect.contains_rect(smallest.rect));
            let mut colors: Vec<String> = colored
                .iter()
                .filter_map(|b| b.background.map(|c| format!("{c:?}")))
                .collect();
            colors.sort();
            colors.dedup();
            assert!(colors.len() >= 2, "dark={dark}: {colors:?}");
            assert!(text_of(&layout).contains("Nested cell"));
        }
    }

    #[test]
    fn dark_groups_with_white_text_stay_readable() {
        let html = r#"<div style="background-color:#000000;padding:20px">
            <p style="color:#ffffff">White on black</p>
        </div>"#;
        for light in [true, false] {
            let layout = layout_mail_html(input(html, theme(light)));
            let run = layout
                .texts
                .iter()
                .find(|run| run.text.contains("White on black"))
                .unwrap_or_else(|| panic!("light={light}: {:?}", layout.texts));
            let background = containing_background(&layout, run.rect)
                .expect("the dark group paints a background");
            let ratio = contrast(run.color.srgb(), background.srgb());
            assert!(
                ratio >= 7.0,
                "light={light}: {run:?} on {background:?} has contrast {ratio}"
            );
        }
    }

    #[test]
    fn inline_cid_and_data_images_load_from_provided_bytes() {
        let png = png();
        let data_uri = format!("data:image/png;base64,{PNG_B64}");
        let html = format!(
            r#"<p>Inline <img src="cid:logo@example.com" alt="Logo" width="20" height="20">
            and <img src="{data_uri}" alt="Data" width="16" height="16"></p>"#
        );
        let mut cid_images = HashMap::new();
        cid_images.insert("logo@example.com".to_string(), png.clone());
        let mut request = input(&html, theme(true));
        request.cid_images = cid_images;
        let layout = layout_mail_html(request);
        assert_eq!(layout.images.len(), 2, "{:?}", layout.images);
        for image in &layout.images {
            assert!(!image.rect.is_empty(), "{image:?}");
            assert_eq!(image.bytes, png, "{image:?}");
        }
        assert!(text_of(&layout).contains("Inline"));
    }

    #[test]
    fn blocked_remote_image_never_loads_and_keeps_alt_text() {
        let html = r#"<p>Before <img src="https://example.com/tracker.png"
            width="20" height="20" alt="Tracker"> after</p>"#;
        let mut remote_images = HashMap::new();
        remote_images.insert("https://example.com/tracker.png".to_string(), png());

        let mut blocked = input(html, theme(true));
        blocked.remote_images = remote_images.clone();
        blocked.images_allowed = false;
        let layout = layout_mail_html(blocked);
        assert!(layout.images.is_empty(), "{:?}", layout.images);
        let text = text_of(&layout);
        assert!(
            text.contains("Before") && text.contains("Tracker") && text.contains("after"),
            "{text}"
        );

        let mut allowed = input(html, theme(true));
        allowed.remote_images = remote_images;
        allowed.images_allowed = true;
        let layout = layout_mail_html(allowed);
        assert_eq!(layout.images.len(), 1, "{:?}", layout.images);
        assert_eq!(layout.images[0].bytes, png());
    }

    #[test]
    fn malformed_html_does_not_panic() {
        let samples = [
            "",
            "<",
            "<<<",
            "<div><p>unclosed <table><tr><td>cell",
            "<script>alert(1)</script><meta http-equiv=refresh content=0;url=https://example.com>\
             <form action=https://example.com><input value=x></form><p>Visible</p>",
            "<img src=\"cid:missing\" alt=\"Missing\">",
            "<img src=\"data:image/png;base64,%%%\" alt=\"Bad\">",
            "<table><tr><td><table><tr><td>\u{1F600}</td></table></table>",
            "<p style=\"font-size:999999px;color:blue\" title=\"unterminated>text",
            "\0\0<table	style=background:red><tr><td>x",
        ];
        for sample in samples {
            let layout = layout_mail_html(input(sample, theme(true)));
            assert!(layout.width.is_finite() && layout.height.is_finite());
            assert!(layout.width > 0.0);
            for text in &layout.texts {
                assert!(text.rect.x.is_finite() && text.rect.y.is_finite());
            }
        }
        let safe = layout_mail_html(input(
            "<script>alert(1)</script><meta http-equiv=refresh content=0;url=https://example.com>\
             <form action=/send><input value=secret></form><p>Visible</p>",
            theme(true),
        ));
        let text = text_of(&safe);
        assert!(text.contains("Visible"), "{text}");
        assert!(!text.contains("alert") && !text.contains("secret"), "{text}");
    }

    #[test]
    fn safe_links_become_clickable_boxes() {
        let html = r##"<p><a href="https://example.com/path">Web</a>
            <a href="mailto:a@example.com">Mail</a>
            <a href="javascript:alert(1)">Bad</a>
            <a href="file:///etc/passwd">File</a>
            <a href="//example.org/x">Proto</a>
            <a href="#top">Local</a></p>"##;
        let layout = layout_mail_html(input(html, theme(true)));
        let urls: Vec<&str> = layout.links.iter().map(|l| l.url.as_str()).collect();
        assert!(urls.contains(&"https://example.com/path"), "{urls:?}");
        assert!(urls.contains(&"mailto:a@example.com"), "{urls:?}");
        assert!(urls.contains(&"https://example.org/x"), "{urls:?}");
        assert!(
            !urls
                .iter()
                .any(|u| u.contains("javascript") || u.starts_with("file:") || u.starts_with('#')),
            "{urls:?}"
        );
        for link in &layout.links {
            assert!(!link.rect.is_empty(), "{link:?}");
        }
        let linked: Vec<&str> = layout
            .texts
            .iter()
            .filter_map(|run| run.link.as_deref())
            .collect();
        assert!(linked.contains(&"https://example.com/path"), "{linked:?}");
    }

    #[test]
    fn uber_style_table_and_footer_renders_non_zero_and_readable() {
        let html = r#"<!doctype html><html><head><style>.x{color:red}</style></head><body>
            <table width="100%" cellpadding="0" style="background-color:#d6d6d5">
            <tr><td style="background-color:#000000; padding: 32px 14px;">
            <h1 style="font-size:34px; line-height:40px; color:#77d5e3;">Yasril A., take 40% off your next 2 rides</h1>
            <p style="color:#ffffff">Roboto &amp; friends</p>
            <a href="https://example.com/ride" style="color:#ffffff">Request a ride</a>
            </td></tr>
            <tr><td style="background-color:#d6d6d5; padding: 18px 14px;">
            <table width="100%"><tr><td style="color:#333333">Footer links and address</td></tr></table>
            </td></tr></table><span style="display:none">preheader &shy;</span></body></html>"#;
        for light in [true, false] {
            let layout = layout_mail_html(input(html, theme(light)));
            assert!(layout.height > 100.0, "light={light}: height {}", layout.height);
            assert!(!layout.boxes.is_empty());
            assert!(layout.boxes.iter().any(|b| !b.rect.is_empty()));
            let text = text_of(&layout);
            assert!(text.contains("Yasril A."), "light={light}: {text}");
            assert!(text.contains("Request a ride"), "light={light}: {text}");
            assert!(text.contains("Footer links"), "light={light}: {text}");
            assert!(!text.contains("preheader"), "light={light}: {text}");
            assert!(
                layout
                    .links
                    .iter()
                    .any(|l| l.url == "https://example.com/ride" && !l.rect.is_empty()),
                "light={light}: {:?}",
                layout.links
            );
            for run in &layout.texts {
                assert!(!run.rect.is_empty(), "light={light}: {run:?}");
                let background = containing_background(&layout, run.rect)
                    .unwrap_or(if light { theme(true).surface } else { theme(false).surface });
                let ratio = contrast(run.color.srgb(), background.srgb());
                assert!(
                    ratio >= 7.0,
                    "light={light}: {:?} on {background:?} has contrast {ratio}",
                    run
                );
            }
        }
    }
}
