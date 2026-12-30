//! Pure Rust HTML mail layout on headless Blitz.
//!
//! The seam takes resolved Mailbox theme colors and local image bytes. It never performs network
//! requests: remote images are served only from the provided resource map when the reader policy
//! allows them. Rune converts the returned `MailLayout` into native elements.

use std::collections::{HashMap, HashSet};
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
use style::color::AbsoluteColor;
use style::properties::ComputedValues;
use style::properties::generated::longhands::visibility::computed_value::T as StyloVisibility;
use style::values::computed::Length;
use style::values::computed::TextDecorationLine;
use style::values::computed::font::{GenericFontFamily, SingleFontFamily};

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
    pub remote_images: Arc<HashMap<String, Arc<[u8]>>>,
    /// Quote folds the reader expanded; matching app-core `details` ids render open.
    pub open_folds: HashSet<String>,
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
    pub tracking: f32,
    pub family: String,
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
    pub bytes: Arc<[u8]>,
    pub alt: String,
}

/// A clickable link overlay rectangle.
#[derive(Clone, Debug)]
pub struct MailLink {
    pub rect: MailRect,
    pub url: String,
}

/// A closed quote fold row the Rune reader expands natively.
#[derive(Clone, Debug)]
pub struct MailFold {
    pub id: String,
    pub summary: String,
    pub rect: MailRect,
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
    pub folds: Vec<MailFold>,
    /// Sanitized allowed remote images missing from `remote_images`; Rune queues fetches.
    pub missing_remote_images: Vec<String>,
}

struct LocalResources {
    resources: Arc<Mutex<HashMap<String, Arc<[u8]>>>>,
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
            Some(bytes) => handler.bytes(key, Bytes::from_owner(bytes)),
            None => handler.error(key, "blocked".to_string()),
        }
    }
}

struct Sanitized {
    images: HashMap<NodeId, Arc<[u8]>>,
    links: HashMap<NodeId, String>,
    folds: HashMap<NodeId, (String, String)>,
}

struct Prepare<'a> {
    cid: &'a HashMap<String, Vec<u8>>,
    remote: &'a HashMap<String, Arc<[u8]>>,
    images_allowed: bool,
    open_folds: &'a HashSet<String>,
    images: &'a mut HashMap<NodeId, Arc<[u8]>>,
    links: &'a mut HashMap<NodeId, String>,
    folds: &'a mut HashMap<NodeId, (String, String)>,
    missing_remote: &'a mut Vec<String>,
    resources: Arc<Mutex<HashMap<String, Arc<[u8]>>>>,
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
    let cleaned = disable_narrow_media_queries(&strip_hidden_markup(&input.html));
    let document = mailbox_app_core::html::document(&cleaned, input.images_allowed, &look, true);
    let document = scale_text_css(&document, scale);
    let width = input.viewport_width.max(1.0);
    let document = normalize_table_widths(&document, width);
    let document = normalize_body_width(&document, width);
    let document = normalize_image_dimensions(&document);
    let table_fix = "<style>td,th{display:table-cell!important}tr{display:table-row!important}tbody{display:table-row-group!important}thead{display:table-header-group!important}tfoot{display:table-footer-group!important}td[style*=\"display:none\"],td[style*=\"display: none\"],th[style*=\"display:none\"],th[style*=\"display: none\"],tr[style*=\"display:none\"],tr[style*=\"display: none\"]{display:none!important}table,img{max-width:100%}</style>";
    let document = if let Some(at) = document.rfind("</head>") {
        format!("{}{}{}", &document[..at], table_fix, &document[at..])
    } else {
        format!("{table_fix}{document}")
    };

    let resources = Arc::new(Mutex::new(HashMap::new()));
    let provider = Arc::new(LocalResources {
        resources: resources.clone(),
    });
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
    let mut fold_map = HashMap::new();
    let mut missing_remote = Vec::new();
    {
        let mut mutr = doc.mutate();
        let mut prep = Prepare {
            cid: &input.cid_images,
            remote: input.remote_images.as_ref(),
            images_allowed: input.images_allowed,
            open_folds: &input.open_folds,
            images: &mut image_map,
            links: &mut link_map,
            folds: &mut fold_map,
            missing_remote: &mut missing_remote,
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
        folds: fold_map,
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
    layout.missing_remote_images = missing_remote;
    layout
}

fn image_dimension_attr(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    if let Some(number) = lower.strip_suffix('%') {
        let number = number.trim();
        if number.parse::<f32>().is_ok() {
            return Some(format!("{number}%"));
        }
        return None;
    }
    let number = lower.strip_suffix("px").unwrap_or(&lower).trim();
    if number.parse::<f32>().is_ok() {
        Some(format!("{number}px"))
    } else {
        None
    }
}

fn style_has_property(style: &str, property: &str) -> bool {
    style.split(';').any(|part| {
        part.split(':')
            .next()
            .is_some_and(|name| name.trim().eq_ignore_ascii_case(property))
    })
}

fn find_attr_value(tag: &str, target: &str) -> Option<(usize, usize)> {
    let bytes = tag.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            break;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
        {
            i += 1;
        }
        let name = &tag[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let (vstart, vend) = if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let end = i;
                if i < bytes.len() {
                    i += 1;
                }
                (start, end)
            } else {
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                (start, i)
            };
            if name.eq_ignore_ascii_case(target) {
                return Some((vstart, vend));
            }
        } else {
            i += 1;
        }
    }
    None
}

fn normalize_image_tag(tag: &str) -> String {
    let width = find_attr_value(tag, "width").map(|(s, e)| tag[s..e].to_string());
    let height = find_attr_value(tag, "height").map(|(s, e)| tag[s..e].to_string());
    let style_range = find_attr_value(tag, "style");
    let style = style_range.map(|(s, e)| tag[s..e].to_string()).unwrap_or_default();
    let mut additions = Vec::new();
    if !style_has_property(&style, "width") {
        if let Some(width) = width.as_deref().and_then(image_dimension_attr) {
            additions.push(format!("width:{width}"));
        }
    }
    if !style_has_property(&style, "height") {
        if let Some(height) = height.as_deref().and_then(image_dimension_attr) {
            additions.push(format!("height:{height}"));
        }
    }
    if additions.is_empty() {
        return tag.to_string();
    }
    let mut updated = style.trim().trim_end_matches(';').to_string();
    if !updated.is_empty() {
        updated.push(';');
    }
    updated.push_str(&additions.join(";"));
    if let Some((s, e)) = style_range {
        let mut out = String::with_capacity(tag.len() + 24);
        out.push_str(&tag[..s]);
        out.push_str(&updated);
        out.push_str(&tag[e..]);
        out
    } else if let Some(gt) = tag.rfind('>') {
        let insert = if gt > 0 && tag.as_bytes()[gt - 1] == b'/' { gt - 1 } else { gt };
        let mut out = String::with_capacity(tag.len() + 24);
        out.push_str(&tag[..insert]);
        out.push_str(&format!(" style=\"{updated}\""));
        out.push_str(&tag[insert..]);
        out
    } else {
        tag.to_string()
    }
}

fn normalize_body_width(html: &str, viewport: f32) -> String {
    map_start_tags(html, "body", |tag| normalize_table_tag(tag, viewport))
}

fn normalize_image_dimensions(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() + 64);
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("<img") {
        let start = pos + rel;
        let after = lower.as_bytes().get(start + 4).copied();
        if !after.is_some_and(|b| b.is_ascii_whitespace() || b == b'>' || b == b'/') {
            out.push_str(&html[pos..start + 4]);
            pos = start + 4;
            continue;
        }
        out.push_str(&html[pos..start]);
        let Some(end) = find_tag_end(html, start) else {
            out.push_str(&html[start..]);
            return out;
        };
        out.push_str(&normalize_image_tag(&html[start..=end]));
        pos = end + 1;
    }
    out.push_str(&html[pos..]);
    out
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
    let class = element
        .attr(local_name!("class"))
        .unwrap_or_default()
        .to_string();
    let element_id = element.attr(local_name!("id")).map(str::to_owned);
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
        "details"
            if class
                .split_whitespace()
                .any(|name| name.eq_ignore_ascii_case("hb-quote")) =>
        {
            if let Some(fold_id) = element_id {
                if prep.open_folds.contains(&fold_id) {
                    mutr.set_attribute(id, attr_name("open"), "");
                } else {
                    let summary = summary_label(mutr.doc, id)
                        .unwrap_or_else(|| "Show quoted text".to_string());
                    prep.folds.insert(id, (fold_id, summary));
                }
            }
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
            if prep.images_allowed {
                if let Some(url) = src.as_deref().map(str::trim).and_then(remote_image_url) {
                    if lookup_remote(prep.remote, &url).is_none()
                        && !prep.missing_remote.iter().any(|known| known == &url)
                    {
                        prep.missing_remote.push(url);
                    }
                }
            }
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

fn summary_label(doc: &BaseDocument, details_id: NodeId) -> Option<String> {
    fn find_summary(doc: &BaseDocument, id: NodeId) -> Option<NodeId> {
        let node = doc.get_node(id)?;
        for &child in node.children.iter() {
            let Some(child_node) = doc.get_node(child) else {
                continue;
            };
            if let Some(element) = child_node.element_data() {
                if element.name.local == local_name!("summary") {
                    return Some(child);
                }
            }
            if let Some(found) = find_summary(doc, child) {
                return Some(found);
            }
        }
        None
    }
    fn text_of(doc: &BaseDocument, id: NodeId, out: &mut String) {
        let Some(node) = doc.get_node(id) else {
            return;
        };
        if let NodeData::Text(data) = &node.data {
            out.push_str(&data.content);
        }
        for &child in node.children.iter() {
            text_of(doc, child, out);
        }
    }
    let summary = find_summary(doc, details_id)?;
    let mut label = String::new();
    text_of(doc, summary, &mut label);
    let label = label.trim().to_string();
    (!label.is_empty()).then_some(label)
}

fn remote_image_url(src: &str) -> Option<String> {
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

fn local_image_bytes(src: &str, prep: &Prepare<'_>) -> Option<Arc<[u8]>> {
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("data:") {
        return decode_data_url(src)
            .filter(|bytes| !bytes.is_empty())
            .map(Arc::from);
    }
    if lower.starts_with("cid:") {
        let id = percent_decode_str(src["cid:".len()..].trim());
        return lookup_cid(prep.cid, &id).map(Arc::from);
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

fn lookup_remote(map: &HashMap<String, Arc<[u8]>>, url: &str) -> Option<Arc<[u8]>> {
    if let Some(bytes) = map.get(url) {
        return Some(Arc::clone(bytes));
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
        .map(|(_, bytes)| Arc::clone(bytes))
}

fn attr_name(name: &'static str) -> QualName {
    let local = match name {
        "href" => local_name!("href"),
        "src" => local_name!("src"),
        "srcset" => local_name!("srcset"),
        "open" => local_name!("open"),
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
    let prefix = src.get(..5)?;
    if !prefix.eq_ignore_ascii_case("data:") {
        return None;
    }
    let rest = src.get(5..)?;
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

            if let Some((fold_id, summary)) = sanitized.folds.get(&node_id) {
                let rect = node_rect(node);
                if !rect.is_empty() {
                    layout.folds.push(MailFold {
                        id: fold_id.clone(),
                        summary: summary.clone(),
                        rect,
                    });
                }
            }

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

struct PendingText {
    run: MailTextRun,
    background: Option<Oklch>,
    span: NodeId,
}

fn css_font_family(styles: &ComputedValues) -> String {
    styles
        .get_font()
        .font_family
        .families
        .iter()
        .map(|family| match family {
            SingleFontFamily::FamilyName(name) => name.name.as_str().to_string(),
            SingleFontFamily::Generic(generic) => match generic {
                GenericFontFamily::Serif => "serif".to_string(),
                GenericFontFamily::SansSerif => "sans-serif".to_string(),
                GenericFontFamily::Monospace => "monospace".to_string(),
                GenericFontFamily::Cursive => "cursive".to_string(),
                GenericFontFamily::Fantasy => "fantasy".to_string(),
                _ => "sans-serif".to_string(),
            },
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn css_letter_spacing(styles: &ComputedValues) -> f32 {
    let font_size = styles.get_font().font_size.computed_size().px();
    styles
        .get_inherited_text()
        .letter_spacing
        .0
        .resolve(Length::new(font_size))
        .px()
}

fn push_pending_text(layout: &mut MailLayout, pending: &mut Option<PendingText>) {
    let Some(pending) = pending.take() else {
        return;
    };
    if pending.run.text.trim().is_empty() || pending.run.rect.is_empty() {
        return;
    }
    if let Some(background) = pending.background {
        layout.boxes.push(MailBox {
            rect: pending.run.rect,
            background: Some(background),
            borders: MailBorders::default(),
        });
    }
    if let Some(url) = &pending.run.link {
        layout.links.push(MailLink {
            rect: pending.run.rect,
            url: url.clone(),
        });
    }
    layout.texts.push(pending.run);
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
        let mut cursor_x =
            content_x + (metrics.offset + metrics.inline_min_coord) / layout_scale;
        let mut pending: Option<PendingText> = None;
        for run in line.runs() {
            for cluster in run.visual_clusters() {
                let advance = (cluster.advance() / layout_scale).max(0.0);
                let raw = inline.text.get(cluster.text_range()).unwrap_or_default();
                let text: String = raw.chars().filter(|ch| *ch != '\u{FFFC}').collect();
                let span_id = cluster.style().brush.id;
                let span_node = doc.get_node(span_id).unwrap_or(root_node);
                let span_styles = span_node.primary_styles();
                let styles: &ComputedValues = span_styles
                    .as_deref()
                    .map(|styles| &**styles)
                    .unwrap_or(root_styles);
                let color = oklch(styles.get_inherited_text().color);
                if color.alpha <= 0.001 {
                    cursor_x += advance;
                    continue;
                }
                if !text.is_empty() {
                    let same_span = pending
                        .as_ref()
                        .is_some_and(|current| current.span == span_id);
                    if !same_span {
                        push_pending_text(layout, &mut pending);
                    }
                    if let Some(current) = pending.as_mut() {
                        current.run.text.push_str(&text);
                        current.run.rect.width = (cursor_x + advance) - current.run.rect.x;
                    } else {
                        let font = styles.get_font();
                        let font_size = (font.font_size.computed_size().px() / layout_scale)
                            .max(1.0);
                        let weight = font.font_weight.value();
                        let tracking = css_letter_spacing(styles) / layout_scale;
                        let family = css_font_family(styles);
                        let italic = font.font_style != style::values::computed::FontStyle::normal();
                        let mono = is_mono_span(doc, span_id);
                        let (underline, strike) = decorations(doc, span_id);
                        let link = link_for_node(doc, span_id, &sanitized.links);
                        let underline = underline || link.is_some();
                        let background = if span_id != root_node.id {
                            let bg = style_color(styles, &styles.get_background().background_color);
                            (bg.alpha > 0.001).then_some(bg)
                        } else {
                            None
                        };
                        pending = Some(PendingText {
                            run: MailTextRun {
                                rect: MailRect {
                                    x: cursor_x,
                                    y: line_top,
                                    width: advance,
                                    height: line_height,
                                },
                                text: text.clone(),
                                color,
                                font_size,
                                line_height,
                                weight,
                                tracking,
                                family,
                                italic,
                                underline,
                                strike,
                                mono,
                                link,
                            },
                            background,
                            span: span_id,
                        });
                    }
                }
                cursor_x += advance;
            }
        }
        push_pending_text(layout, &mut pending);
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


fn disable_narrow_media_queries(html: &str) -> String {
    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while let Some(found) = html[pos..].find("@media") {
        let start = pos + found;
        out.push_str(&html[pos..start]);
        let Some(open_rel) = html[start..].find('{') else {
            out.push_str(&html[start..]);
            return out;
        };
        let open = start + open_rel;
        let mut prelude = html[start..open].to_string();
        let mut search = 0;
        while let Some(rel) = prelude[search..].find("max-width") {
            let at = search + rel;
            let rest = &prelude[at + "max-width".len()..];
            let trimmed = rest.trim_start();
            if let Some(after_colon) = trimmed.strip_prefix(':') {
                let after_space = after_colon.trim_start();
                let digits: String = after_space.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(value) = digits.parse::<u32>() {
                    if value <= 900 {
                        let colon_at = at + "max-width".len() + (rest.len() - trimmed.len());
                        let digits_start = colon_at
                            + 1
                            + (after_colon.len() - after_space.len());
                        let prefix = prelude[..digits_start].to_string();
                        let suffix = prelude[digits_start + digits.len()..].to_string();
                        prelude = format!("{prefix}0{suffix}");
                        search = digits_start + 1;
                        continue;
                    }
                }
            }
            search = at + "max-width".len();
        }
        out.push_str(&prelude);
        out.push('{');
        pos = open + 1;
    }
    out.push_str(&html[pos..]);
    out
}

fn strip_hidden_markup(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let lower_bytes = lower.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut pos = 0usize;
    while pos < html.len() {
        let Some(rel) = html[pos..].find('<') else {
            out.push_str(&html[pos..]);
            break;
        };
        let start = pos + rel;
        if start > pos {
            out.push_str(&html[pos..start]);
        }
        if html[start..].starts_with("<!--") {
            if let Some(end_rel) = html[start + 4..].find("-->") {
                pos = start + 4 + end_rel + 3;
            } else {
                pos = html.len();
            }
            continue;
        }
        let mut hidden: Option<&str> = None;
        for tag in ["script", "noscript", "template"] {
            if lower[start..].starts_with('<')
                && lower[start + 1..].starts_with(tag)
            {
                let after = start + 1 + tag.len();
                if after < bytes.len() {
                    let c = bytes[after];
                    if c.is_ascii_whitespace() || c == b'>' || c == b'/' {
                        hidden = Some(tag);
                        break;
                    }
                }
            }
        }
        if let Some(tag) = hidden {
            let close_pattern = format!("</{tag}");
            let after_open = find_tag_end(html, start).map_or(html.len(), |end| end + 1);
            if let Some(close_rel) = lower[after_open..].find(&close_pattern) {
                let close = after_open + close_rel;
                if let Some(close_end) = find_tag_end(html, close) {
                    pos = close_end + 1;
                } else {
                    pos = html.len();
                }
            } else {
                pos = html.len();
            }
            continue;
        }
        let _ = lower_bytes;
        out.push('<');
        pos = start + 1;
    }
    out
}

fn parse_px_decl(value: &str) -> Option<f32> {
    let value = value.trim().trim_end_matches("!important").trim();
    let lower = value.to_ascii_lowercase();
    let number = lower.strip_suffix("px")?.trim();
    number.parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.0)
}

fn normalize_table_style(style: &str, viewport: f32) -> String {
    let mut has_width = false;
    let mut max_width = None;
    for declaration in style.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let property = property.trim();
        if property.eq_ignore_ascii_case("width") {
            has_width = true;
        } else if property.eq_ignore_ascii_case("max-width") {
            max_width = parse_px_decl(value);
        }
    }
    let Some(max_width) = max_width else {
        return style.to_string();
    };
    if has_width {
        return style.to_string();
    }
    let width = max_width.min(viewport).max(1.0);
    let mut updated = style.trim().trim_end_matches(';').to_string();
    if !updated.is_empty() {
        updated.push(';');
    }
    updated.push_str(&format!("width:{width}px"));
    updated
}

fn normalize_table_tag(tag: &str, viewport: f32) -> String {
    let bytes = tag.as_bytes();
    let mut i = 0usize;
    while i + 5 <= tag.len() {
        let boundary_before = i == 0 || bytes[i - 1].is_ascii_whitespace();
        let boundary_after = i + 5 == tag.len()
            || bytes[i + 5].is_ascii_whitespace()
            || bytes[i + 5] == b'=';
        if boundary_before && boundary_after && tag[i..i + 5].eq_ignore_ascii_case("style") {
            let mut k = i + 5;
            while k < tag.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            if k < tag.len() && bytes[k] == b'=' {
                let mut vstart = k + 1;
                while vstart < tag.len() && bytes[vstart].is_ascii_whitespace() {
                    vstart += 1;
                }
                if vstart < tag.len() && (bytes[vstart] == b'"' || bytes[vstart] == b'\'') {
                    let quote = bytes[vstart];
                    let mut vend = vstart + 1;
                    while vend < tag.len() && bytes[vend] != quote {
                        vend += 1;
                    }
                    if vend < tag.len() {
                        let style = &tag[vstart + 1..vend];
                        let updated = normalize_table_style(style, viewport);
                        if updated != style {
                            let mut out = String::with_capacity(tag.len() + 24);
                            out.push_str(&tag[..vstart + 1]);
                            out.push_str(&updated);
                            out.push_str(&tag[vend..]);
                            return out;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    tag.to_string()
}

fn map_start_tags(html: &str, name: &str, mut map: impl FnMut(&str) -> String) -> String {
    let lower = html.to_ascii_lowercase();
    let needle = format!("<{name}");
    let mut out = String::with_capacity(html.len() + 32);
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find(&needle) {
        let start = pos + rel;
        let after = lower.as_bytes().get(start + needle.len()).copied();
        if !after.is_some_and(|b| b.is_ascii_whitespace() || b == b'>' || b == b'/') {
            out.push_str(&html[pos..start + needle.len()]);
            pos = start + needle.len();
            continue;
        }
        out.push_str(&html[pos..start]);
        let Some(end) = find_tag_end(html, start) else {
            out.push_str(&html[start..]);
            return out;
        };
        out.push_str(&map(&html[start..=end]));
        pos = end + 1;
    }
    out.push_str(&html[pos..]);
    out
}

fn body_max_width(html: &str, viewport: f32) -> f32 {
    let lower = html.to_ascii_lowercase();
    let Some(start) = lower.find("<body") else {
        return viewport;
    };
    let after = lower.as_bytes().get(start + 5).copied();
    if !after.is_some_and(|b| b.is_ascii_whitespace() || b == b'>') {
        return viewport;
    }
    let Some(end) = find_tag_end(html, start) else {
        return viewport;
    };
    let tag = &html[start..=end];
    let Some((s, e)) = find_attr_value(tag, "style") else {
        return viewport;
    };
    let style = &tag[s..e];
    let mut limit = viewport;
    for declaration in style.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let property = property.trim();
        if property.eq_ignore_ascii_case("max-width") || property.eq_ignore_ascii_case("width") {
            if let Some(width) = parse_px_decl(value) {
                limit = limit.min(width);
            }
        }
    }
    limit.max(1.0)
}

fn clamp_attribute_width(tag: &str, max_width: f32) -> String {
    let Some((s, e)) = find_attr_value(tag, "width") else {
        return tag.to_string();
    };
    let value = &tag[s..e];
    let lower = value.trim().to_ascii_lowercase();
    let number = lower.strip_suffix("px").unwrap_or(&lower).trim();
    let Some(width) = number.parse::<f32>().ok().filter(|n| n.is_finite()) else {
        return tag.to_string();
    };
    if width <= max_width {
        return tag.to_string();
    }
    let mut out = String::with_capacity(tag.len() + 2);
    out.push_str(&tag[..s]);
    out.push_str("100%");
    out.push_str(&tag[e..]);
    out
}

fn append_style_declarations(tag: &str, declarations: &str) -> String {
    if let Some((s, e)) = find_attr_value(tag, "style") {
        let style = &tag[s..e];
        let mut updated = style.trim().trim_end_matches(';').to_string();
        if !updated.is_empty() {
            updated.push(';');
        }
        updated.push_str(declarations);
        let mut out = String::with_capacity(tag.len() + declarations.len() + 1);
        out.push_str(&tag[..s]);
        out.push_str(&updated);
        out.push_str(&tag[e..]);
        out
    } else if let Some(gt) = tag.rfind('>') {
        let insert = if gt > 0 && tag.as_bytes()[gt - 1] == b'/' {
            gt - 1
        } else {
            gt
        };
        let mut out = String::with_capacity(tag.len() + declarations.len() + 10);
        out.push_str(&tag[..insert]);
        out.push_str(&format!(" style=\"{declarations}\""));
        out.push_str(&tag[insert..]);
        out
    } else {
        tag.to_string()
    }
}

fn table_align_style(tag: &str) -> String {
    let Some((s, e)) = find_attr_value(tag, "align") else {
        return tag.to_string();
    };
    let align = tag[s..e].trim();
    if align.eq_ignore_ascii_case("center") {
        return append_style_declarations(tag, "margin-left:auto;margin-right:auto");
    }
    if align.eq_ignore_ascii_case("right") {
        return append_style_declarations(tag, "margin-left:auto");
    }
    tag.to_string()
}

fn cell_align_style(tag: &str) -> String {
    let Some((s, e)) = find_attr_value(tag, "align") else {
        return tag.to_string();
    };
    let align = tag[s..e].trim().to_ascii_lowercase();
    if !matches!(align.as_str(), "left" | "center" | "right") {
        return tag.to_string();
    }
    let style = find_attr_value(tag, "style")
        .map(|(s, e)| &tag[s..e])
        .unwrap_or("");
    if style_has_property(style, "text-align") {
        return tag.to_string();
    }
    append_style_declarations(tag, &format!("text-align:{align}"))
}

fn normalize_table_widths(html: &str, viewport: f32) -> String {
    let max_width = body_max_width(html, viewport);
    let normalize = |tag: &str| {
        let clamped = clamp_attribute_width(tag, max_width);
        normalize_table_tag(&clamped, max_width)
    };
    let html = map_start_tags(html, "table", |tag| table_align_style(&normalize(tag)));
    let html = map_start_tags(&html, "td", |tag| cell_align_style(&normalize(tag)));
    map_start_tags(&html, "th", |tag| cell_align_style(&normalize(tag)))
}

fn scale_text_css(html: &str, scale: f32) -> String {
    if !(scale.is_finite() && (scale - 1.0).abs() > 0.0001) {
        return html.to_owned();
    }
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() + 64);
    let mut pos = 0usize;
    while pos < html.len() {
        let Some(rel) = html[pos..].find('<') else {
            out.push_str(&html[pos..]);
            break;
        };
        let start = pos + rel;
        if start > pos {
            out.push_str(&html[pos..start]);
        }
        if html[start..].starts_with("<!--") {
            if let Some(end_rel) = html[start..].find("-->") {
                let end = start + end_rel + 3;
                out.push_str(&html[start..end]);
                pos = end;
            } else {
                out.push_str(&html[start..]);
                break;
            }
            continue;
        }
        let Some(end) = find_tag_end(html, start) else {
            out.push_str(&html[start..]);
            break;
        };
        let tag_lower = &lower[start..=end];
        let is_style = tag_lower.starts_with("<style")
            && tag_lower
                .as_bytes()
                .get(6)
                .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_'));
        let is_script = tag_lower.starts_with("<script")
            && tag_lower
                .as_bytes()
                .get(7)
                .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_'));
        if is_style {
            let after_open = end + 1;
            if let Some(close_rel) = lower[after_open..].find("</style") {
                let close = after_open + close_rel;
                out.push_str(&html[start..after_open]);
                out.push_str(&scale_css(&html[after_open..close], scale));
                if let Some(close_end) = find_tag_end(html, close) {
                    out.push_str(&html[close..=close_end]);
                    pos = close_end + 1;
                } else {
                    out.push_str(&html[close..]);
                    pos = html.len();
                }
            } else {
                out.push_str(&html[start..after_open]);
                out.push_str(&scale_css(&html[after_open..], scale));
                pos = html.len();
            }
            continue;
        }
        if is_script {
            let after_open = end + 1;
            if let Some(close_rel) = lower[after_open..].find("</script") {
                let close = after_open + close_rel;
                if let Some(close_end) = find_tag_end(html, close) {
                    out.push_str(&html[start..=close_end]);
                    pos = close_end + 1;
                } else {
                    out.push_str(&html[start..]);
                    pos = html.len();
                }
            } else {
                out.push_str(&html[start..]);
                pos = html.len();
            }
            continue;
        }
        out.push_str(&rewrite_tag_style_attrs(&html[start..=end], scale));
        pos = end + 1;
    }
    out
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

fn rewrite_tag_style_attrs(tag: &str, scale: f32) -> String {
    let bytes = tag.as_bytes();
    let mut out = String::with_capacity(tag.len() + 16);
    let mut copied = 0usize;
    let mut i = 0usize;
    while i + 5 <= tag.len() {
        let boundary_before = i == 0 || bytes[i - 1].is_ascii_whitespace();
        let boundary_after = i + 5 == tag.len()
            || bytes[i + 5].is_ascii_whitespace()
            || bytes[i + 5] == b'=';
        if boundary_before && boundary_after && tag[i..i + 5].eq_ignore_ascii_case("style") {
            let mut k = i + 5;
            while k < tag.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            if k < tag.len() && bytes[k] == b'=' {
                let mut vstart = k + 1;
                while vstart < tag.len() && bytes[vstart].is_ascii_whitespace() {
                    vstart += 1;
                }
                if vstart < tag.len() && (bytes[vstart] == b'"' || bytes[vstart] == b'\'') {
                    let quote = bytes[vstart];
                    let mut vend = vstart + 1;
                    while vend < tag.len() && bytes[vend] != quote {
                        vend += 1;
                    }
                    if vend < tag.len() {
                        out.push_str(&tag[copied..=vstart]);
                        out.push_str(&scale_css(&tag[vstart + 1..vend], scale));
                        out.push(quote as char);
                        copied = vend + 1;
                        i = vend + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out.push_str(&tag[copied..]);
    out
}

fn scale_css(css: &str, scale: f32) -> String {
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len() + 32);
    let mut i = 0usize;
    while i < css.len() {
        if css[i..].starts_with("/*") {
            if let Some(end_rel) = css[i + 2..].find("*/") {
                let end = i + 2 + end_rel + 2;
                out.push_str(&css[i..end]);
                i = end;
            } else {
                out.push_str(&css[i..]);
                break;
            }
            continue;
        }
        let b = bytes[i];
        if b.is_ascii_alphabetic() || b == b'-' || b == b'_' {
            let start = i;
            let mut j = i + 1;
            while j < css.len()
                && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-' || bytes[j] == b'_')
            {
                j += 1;
            }
            let prop = &css[start..j];
            let mut colon = j;
            while colon < css.len() && bytes[colon].is_ascii_whitespace() {
                colon += 1;
            }
            if colon < css.len()
                && bytes[colon] == b':'
                && (prop.eq_ignore_ascii_case("font-size")
                    || prop.eq_ignore_ascii_case("line-height"))
            {
                let mut vstart = colon + 1;
                while vstart < css.len() && bytes[vstart].is_ascii_whitespace() {
                    vstart += 1;
                }
                let mut vend = vstart;
                let mut depth = 0i32;
                let mut quote: Option<u8> = None;
                while vend < css.len() {
                    let c = bytes[vend];
                    if let Some(q) = quote {
                        if c == b'\\' {
                            vend += 2;
                            continue;
                        }
                        if c == q {
                            quote = None;
                        }
                        vend += 1;
                        continue;
                    }
                    match c {
                        b'"' | b'\'' => quote = Some(c),
                        b'(' => depth += 1,
                        b')' => depth = (depth - 1).max(0),
                        b';' | b'}' if depth == 0 => break,
                        _ => {}
                    }
                    vend += 1;
                }
                let vend = vend.min(css.len());
                out.push_str(&css[start..vstart]);
                out.push_str(&scale_css_value(&css[vstart..vend], scale));
                i = vend;
                continue;
            }
            out.push_str(prop);
            i = j;
            continue;
        }
        let Some(ch) = css[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scale_css_value(value: &str, scale: f32) -> String {
    let trimmed_end = value.trim_end();
    let trailing = &value[trimmed_end.len()..];
    let lower = trimmed_end.to_ascii_lowercase();
    let (body, important) = match lower.rfind("!important") {
        Some(at) => (&trimmed_end[..at], &trimmed_end[at..]),
        None => (trimmed_end, ""),
    };
    let leading = body.len() - body.trim_start().len();
    let name = body.trim();
    let Some((number, unit)) = parse_css_length(name) else {
        return value.to_owned();
    };
    let scaled = number * scale;
    if !scaled.is_finite() {
        return value.to_owned();
    }
    format!(
        "{}{}{}{}{}",
        &body[..leading],
        format_scaled_number(scaled),
        unit,
        important,
        trailing
    )
}

fn parse_css_length(value: &str) -> Option<(f32, &str)> {
    let bytes = value.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            digits = true;
            i += 1;
        }
    }
    if !digits || i >= bytes.len() {
        return None;
    }
    let unit = &value[i..];
    let supported = ["px", "pt", "pc", "in", "cm", "mm"];
    if !supported.iter().any(|u| unit.eq_ignore_ascii_case(u)) {
        return None;
    }
    let number = value[..i].parse::<f32>().ok()?;
    if !number.is_finite() {
        return None;
    }
    Some((number, unit))
}

fn format_scaled_number(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let mut text = format!("{rounded:.2}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};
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
            remote_images: Arc::new(HashMap::new()),
            open_folds: HashSet::new(),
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
            assert_eq!(image.bytes.as_ref(), png.as_slice(), "{image:?}");
        }
        assert!(text_of(&layout).contains("Inline"));
    }

    const WIDE_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAZAAAADICAIAAABJdyC1AAACA0lEQVR42u3UMQ0AAAjAMEAS/gUgCxUcJK2EHcvpDoAPSgLAsAAMCzAsAMMCMCzAsAAMC8CwAMMCMCwAwwIMC8CwAAwLMCwAwwIwLMCwAAwLwLAAwwIwLADDAgwLwLAADAswLADDAgwLwLAADAswLADDAjAswLAADAvAsADDAjAsAMMCDAvAsAAMCzAsAMMCMCzAsAAMC8CwAMMCMCwAwwIMC8CwAAwLMCwAwwIMC8CwAAwLMCwAwwIwLMCwAAwLwLAAwwIwLADDAgwLwLAADAswLADDAjAswLAADAvAsADDAjAsAMMCDAvAsAAMCzAsAMMCDAvAsAAMCzAsAMMCMCzAsAAMC8CwAMMCMCwAwwIMC8CwAAwLMCwAwwIwLMCwAAwLwLAAwwIwLADDAgwLwLAADAswLADDAgwLwLAADAswLADDAjAswLAADAvAsADDAjAsAMMCDAvAsAAMCzAsAMMCMCzAsAAMC8CwAMMCMCwAwwIMC8CwAAwLMCwAwwIMC8CwAAwLMCwAwwIwLMCwAAwLwLAAwwIwLADDAgwLwLAADAswLADDAjAswLAADAvAsADDAjAsAMMCDAvAsAAMCzAsAMMCDAvAsAAMCzAsAMMCMCzAsAAMC8CwAMMCMCwAwwIMC8CwAAwLMCwAwwIwLMCwAAwLwLAAwwIwLADDAgwL4M4CqLoCvG9U14EAAAAASUVORK5CYII=";

    #[test]
    fn image_height_attribute_scales_with_aspect_ratio() {
        let data_uri = format!("data:image/png;base64,{WIDE_PNG_B64}");
        let html = format!(
            r##"<table width="300"><tr><td><img src="{data_uri}" height="30" alt="Logo"></td></tr></table><p style="font-size:14px;line-height:20px">We noticed a new login.</p>"##
        );
        let layout = layout_mail_html(input(&html, theme(false)));
        let image = layout.images.first().expect("image");
        assert!((image.rect.height - 30.0).abs() < 0.5, "{:?}", image.rect);
        assert!((image.rect.width - 60.0).abs() < 0.5, "{:?}", image.rect);
        let run = layout
            .texts
            .iter()
            .find(|run| run.text.contains("We noticed"))
            .expect("text");
        assert!(run.rect.y >= image.rect.bottom() - 0.5, "text {:?} image {:?}", run.rect, image.rect);
    }

    #[test]
    fn table_max_width_wraps_text_inside_centered_body() {
        let html = r#"<body style="max-width:300px;margin:0 auto;"><table style="border-collapse:collapse;max-width:300px;margin:0 auto;"><tr><td><span style="font-size:15px;line-height:20px">Someone just logged into your Meta Account near Grünbach, Germany on Chrome on Linux. If this wasn't you, we're here to help you take some simple steps to secure your account.</span></td></tr></table></body>"#;
        let mut req = input(html, theme(false));
        req.viewport_width = 600.0;
        let layout = layout_mail_html(req);
        assert!(layout.texts.len() >= 2, "{:?}", layout.texts);
        let max_right = layout
            .texts
            .iter()
            .map(|text| text.rect.right())
            .fold(0.0f32, f32::max);
        assert!(max_right <= 452.5, "max_right={max_right} {:?}", layout.texts);
        for text in &layout.texts {
            assert!(text.rect.x >= -0.5, "text x outside body: {:?}", text.rect);
        }
    }

    #[test]
    fn table_max_width_gets_a_definite_width_without_replacing_explicit_width() {
        let html = r#"<table style="max-width:480px"><tr><td>x</td></tr></table><table style="width:200px;max-width:480px"><tr><td>y</td></tr></table>"#;
        let normalized = normalize_table_widths(html, 850.0);
        assert!(normalized.contains("max-width:480px;width:480px"), "{normalized}");
        assert_eq!(normalized.matches("width:200px").count(), 1, "{normalized}");
        assert_eq!(normalized.matches(";width:480px").count(), 1, "{normalized}");
    }

    #[test]
    fn oversized_fixed_table_cell_width_is_clamped() {
        let html = r#"<table width="100%"><tr><td><table><tr><td width="960"><body style="max-width:480px;margin:0 auto;"><table id="email_table" style="max-width:480px;margin:0 auto;"><tr><td><span style="font-size:15px;line-height:20px">Someone just logged into your Meta Account near Grünbach, Germany on Chrome on Linux. More words wrap this paragraph inside the body.</span></td></tr></table></body></td></tr></table></td></tr></table>"#;
        let mut request = input(html, theme(false));
        request.viewport_width = 600.0;
        let layout = layout_mail_html(request);
        assert!(layout.width <= 600.5, "layout width {}", layout.width);
        assert!(layout.texts.len() >= 3, "{:?}", layout.texts);
        let max_right = layout
            .texts
            .iter()
            .map(|text| text.rect.right())
            .fold(0.0f32, f32::max);
        assert!(
            max_right <= 540.5,
            "max_right={max_right} {:?}",
            layout.texts
        );
    }

    #[test]
    fn centered_table_align_attribute_centers_content() {
        let html = r#"<body style="margin:0"><table align="center" style="width:400px"><tr><td><p>Centered text</p></td></tr></table></body>"#;
        let mut request = input(html, theme(false));
        request.viewport_width = 756.0;
        let layout = layout_mail_html(request);
        let text = layout
            .texts
            .iter()
            .find(|text| text.text.contains("Centered text"));
        let text = text.expect("centered text run");
        assert!(
            text.rect.x > 150.0 && text.rect.right() < 600.0,
            "x={} right={}",
            text.rect.x,
            text.rect.right()
        );
    }

    #[test]
    fn blocked_remote_image_never_loads_and_keeps_alt_text() {
        let html = r#"<p>Before <img src="https://example.com/tracker.png"
            width="20" height="20" alt="Tracker"> after</p>"#;
        let mut remote_images = HashMap::new();
        remote_images.insert(
            "https://example.com/tracker.png".to_string(),
            Arc::from(png()),
        );
        let remote_images = Arc::new(remote_images);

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
        assert_eq!(layout.images[0].bytes.as_ref(), png().as_slice());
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

    #[test]
    fn explicit_css_font_sizes_follow_text_scale() {
        let html = r#"<style>.big{font-size:34px;line-height:40px}</style>
            <p class="big">Class sized</p>
            <p style="font-size:24px;line-height:30px">Inline sized</p>"#;
        let mut base = input(html, theme(true));
        base.text_scale = 1.0;
        let layout_base = layout_mail_html(base);
        let mut scaled = input(html, theme(true));
        scaled.text_scale = 1.5;
        let layout_scaled = layout_mail_html(scaled);

        let class_base = layout_base
            .texts
            .iter()
            .find(|run| run.text.contains("Class sized"))
            .expect("class run");
        let class_scaled = layout_scaled
            .texts
            .iter()
            .find(|run| run.text.contains("Class sized"))
            .expect("scaled class run");
        assert!((class_base.font_size - 34.0).abs() < 0.5, "{class_base:?}");
        assert!((class_scaled.font_size - 51.0).abs() < 0.5, "{class_scaled:?}");
        assert!((class_base.line_height - 40.0).abs() < 0.5, "{class_base:?}");
        assert!((class_scaled.line_height - 60.0).abs() < 0.5, "{class_scaled:?}");

        let inline_base = layout_base
            .texts
            .iter()
            .find(|run| run.text.contains("Inline sized"))
            .expect("inline run");
        let inline_scaled = layout_scaled
            .texts
            .iter()
            .find(|run| run.text.contains("Inline sized"))
            .expect("scaled inline run");
        assert!((inline_base.font_size - 24.0).abs() < 0.5, "{inline_base:?}");
        assert!((inline_scaled.font_size - 36.0).abs() < 0.5, "{inline_scaled:?}");
        assert!((inline_scaled.line_height - 45.0).abs() < 0.5, "{inline_scaled:?}");
        assert!(layout_scaled.height > layout_base.height);
    }

    #[test]
    fn wide_fixed_table_fits_viewport() {
        let html = "<table width=\"640\" cellpadding=\"0\" cellspacing=\"0\"><tr><td style=\"padding:0 20px\"><p style=\"font-size:16px;line-height:24px\">Renewal date January 22 2027</p></td></tr></table>";
        let mut req = input(html, theme(false));
        req.viewport_width = 600.0;
        let layout = layout_mail_html(req);
        let max_text = layout
            .texts
            .iter()
            .map(|run| run.rect.right())
            .fold(0.0f32, f32::max);
        assert!(max_text <= 600.5, "text right {max_text} layout width {}", layout.width);
    }

    #[test]
    fn narrow_viewport_reflows_text() {
        let html = "<p style=\"font-size:16px;line-height:24px\">one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty</p>";
        let mut wide = input(html, theme(true));
        wide.viewport_width = 800.0;
        let wide_layout = layout_mail_html(wide);
        let mut narrow = input(html, theme(true));
        narrow.viewport_width = 280.0;
        let narrow_layout = layout_mail_html(narrow);
        assert!(narrow_layout.width <= 280.0, "{}", narrow_layout.width);
        assert!(
            narrow_layout.height > wide_layout.height,
            "narrow={} wide={}",
            narrow_layout.height,
            wide_layout.height
        );
        assert!(narrow_layout.texts.len() > wide_layout.texts.len());
    }

    #[test]
    fn open_folds_render_quoted_content() {
        let quoted = "Quoted body text ".repeat(40);
        let html = format!("<blockquote>{quoted}</blockquote><p>Visible reply</p>");
        let closed = layout_mail_html(input(&html, theme(true)));
        let closed_text = text_of(&closed);
        assert!(closed_text.contains("Show quoted text"), "{closed_text}");
        assert!(!closed_text.contains("Quoted body text"), "{closed_text}");
        assert_eq!(closed.folds.len(), 1, "{:?}", closed.folds);
        assert!(!closed.folds[0].rect.is_empty());
        assert!(closed.folds[0].id.starts_with("hb-quote-"));
        assert_eq!(closed.folds[0].summary, "Show quoted text");

        let mut open = input(&html, theme(true));
        open.open_folds.insert(closed.folds[0].id.clone());
        let expanded = layout_mail_html(open);
        let expanded_text = text_of(&expanded);
        assert!(expanded_text.contains("Quoted body text"), "{expanded_text}");
        assert!(expanded_text.contains("Visible reply"), "{expanded_text}");
        assert!(!expanded_text.contains("Show quoted text"), "{expanded_text}");
        assert!(expanded.folds.is_empty(), "{:?}", expanded.folds);
        assert!(expanded.height > closed.height);
    }

    #[test]
    fn remote_candidates_come_from_sanitized_dom() {
        let html = r#"<!-- <img src="https://example.com/comment.png"> -->
            <script>var x = '<img src="https://example.com/script.png">';</script>
            <template><img src="https://example.com/template.png"></template>
            <noscript><img src="https://example.com/noscript.png"></noscript>
            <p title="<img src=https://example.com/attr.png>">text</p>
            <img src="https://example.com/visible.png" alt="Visible">
            <img src='https://example.com/single.png' alt="Single">"#;
        let mut allowed = input(html, theme(true));
        allowed.images_allowed = true;
        let layout = layout_mail_html(allowed);
        assert_eq!(
            layout.missing_remote_images,
            vec![
                "https://example.com/visible.png".to_string(),
                "https://example.com/single.png".to_string()
            ]
        );

        let mut blocked = input(html, theme(true));
        blocked.images_allowed = false;
        let layout = layout_mail_html(blocked);
        assert!(layout.missing_remote_images.is_empty());
    }

    #[test]
    fn uppercase_data_and_cid_prefixes_load() {
        let png = png();
        let html = format!(
            r#"<p><img src="DATA:image/png;base64,{PNG_B64}" width="2" height="2" alt="Data">
            <img src="CID:logo@example.com" width="2" height="2" alt="Logo"></p>"#
        );
        let mut request = input(&html, theme(true));
        request
            .cid_images
            .insert("logo@example.com".to_string(), png.clone());
        let layout = layout_mail_html(request);
        assert_eq!(layout.images.len(), 2, "{:?}", layout.images);
        assert!(
            layout
                .images
                .iter()
                .all(|image| image.bytes.as_ref() == png.as_slice())
        );
    }

    #[test]
    fn remote_image_buffers_are_shared_with_the_cache() {
        let png = png();
        let shared: Arc<[u8]> = Arc::from(png.clone());
        let mut remote_images = HashMap::new();
        remote_images.insert("https://example.com/shared.png".to_string(), shared.clone());
        let mut request = input(
            r#"<img src="https://example.com/shared.png" width="4" height="4" alt="Shared">"#,
            theme(true),
        );
        request.images_allowed = true;
        request.remote_images = Arc::new(remote_images);
        let layout = layout_mail_html(request);
        assert_eq!(layout.images.len(), 1);
        assert!(
            Arc::ptr_eq(&layout.images[0].bytes, &shared),
            "layout must share the cached remote image buffer"
        );
    }

    #[test]
    fn mixed_inline_and_block_heading_does_not_repeat_text() {
        let html = r##"<table width="600"><tr><td style="font-size:0;text-align:center"><div style="font-family:Arial;font-size:28px;font-weight:700;line-height:36px;text-align:center;color:#1c3ae8"><font color="#585656">Less Planning, Less Hassle.</font>&nbsp;<div>One Plan for Your Group</div></div></td></tr></table>"##;
        let mut req = input(html, theme(false));
        req.viewport_width = 600.0;
        let layout = layout_mail_html(req);
        let joined = layout.texts.iter().map(|run| run.text.as_str()).collect::<String>();
        assert_eq!(joined.matches("Less Planning").count(), 1, "{joined}");
        assert_eq!(joined.matches("Hassle").count(), 1, "{joined}");
        assert_eq!(joined.matches("One Plan").count(), 1, "{joined}");
        for (i, a) in layout.texts.iter().enumerate() {
            for b in layout.texts.iter().skip(i + 1) {
                assert!(!text_rects_overlap(a.rect, b.rect), "overlap {:?} vs {:?}", a.text, b.text);
            }
        }
    }

    #[test]
    fn wrapped_inline_links_are_not_repeated_or_overlapping() {
        let html = r#"<table width="300"><tr><td><p style="font-size:15px;line-height:22px;width:300px">Visit <a href="https://github.com/settings/security-log">https://github.com/settings/security-log</a> and review this and other security events for your account, then run the review.</p></td></tr></table>"#;
        let mut req = input(html, theme(false));
        req.viewport_width = 320.0;
        let layout = layout_mail_html(req);
        let joined = layout.texts.iter().map(|run| run.text.as_str()).collect::<String>();
        assert_eq!(joined.matches("Visit").count(), 1, "{joined}");
        assert_eq!(joined.matches("security-log").count(), 1, "{joined}");
        assert_eq!(joined.matches("review").count(), 2, "{joined}");
        for (i, a) in layout.texts.iter().enumerate() {
            for b in layout.texts.iter().skip(i + 1) {
                assert!(!text_rects_overlap(a.rect, b.rect), "overlap {:?} vs {:?}", a.text, b.text);
            }
        }
    }

    #[test]
    fn narrow_responsive_media_queries_are_disabled() {
        let html = "<style>@media only screen and (max-width: 640px) { .container { width: 95% } } @media (min-width: 100px) { .a { color: red } }</style><p>Body</p>";
        let cleaned = disable_narrow_media_queries(html);
        assert!(cleaned.contains("@media only screen and (max-width: 0px)"), "{cleaned}");
        assert!(cleaned.contains("@media (min-width: 100px)"), "{cleaned}");
    }

    fn text_rects_overlap(a: MailRect, b: MailRect) -> bool {
        let left = a.x.max(b.x);
        let right = a.right().min(b.right());
        let top = a.y.max(b.y);
        let bottom = a.bottom().min(b.bottom());
        right > left + 1.0 && bottom > top + 1.0
    }

    #[test]
    fn table_cells_with_inline_block_display_still_lay_out() {
        let html = r#"<table width="100%" cellpadding="0" cellspacing="0">
            <tbody><tr><td style="display: block; padding: 24px;">
                <h1 style="font-size: 32px; line-height: 38px">Visible heading</h1>
                <p style="font-size: 16px; line-height: 22px">Readable paragraph text</p>
            </td></tr>
            <tr><td style="display:none">Hidden cell</td></tr></tbody>
        </table>"#;
        let layout = layout_mail_html(input(html, theme(true)));
        let text = text_of(&layout);
        assert!(layout.height > 60.0, "height {}", layout.height);
        assert!(text.contains("Visible heading"), "{text}");
        assert!(text.contains("Readable paragraph text"), "{text}");
        assert!(!text.contains("Hidden cell"), "{text}");
    }
}
