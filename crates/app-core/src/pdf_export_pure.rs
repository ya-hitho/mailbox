//! A small PDF 1.4 writer for saved mail, with no toolkit or C++ renderer.
//!
//! It lays out A4 pages on white: a message header (subject, from, to, date), the body as
//! wrapped text from HTML or plain text, and JPEG inline images (DCTDecode). Other images show
//! the `[image]` placeholder. Fonts are the built-in Helvetica and Courier families with
//! WinAnsiEncoding.

use std::collections::HashMap;
use std::fmt::Write as _;

const PAGE_WIDTH: f32 = 595.28;
const PAGE_HEIGHT: f32 = 841.89;
const MARGIN_LEFT: f32 = 48.0;
const MARGIN_RIGHT: f32 = 48.0;
const MARGIN_TOP: f32 = 56.0;
const MARGIN_BOTTOM: f32 = 56.0;
const CONTENT_WIDTH: f32 = PAGE_WIDTH - MARGIN_LEFT - MARGIN_RIGHT;

const INK: [f32; 3] = [0.094, 0.094, 0.106];
const MUTED: [f32; 3] = [0.32, 0.32, 0.36];

const MARKER_START: &str = "\u{1}\u{1}HBIMG:";
const MARKER_END: &str = "\u{1}\u{1}";

/// The header at the start of each message in the saved PDF.
pub(crate) struct Header {
    pub subject: String,
    pub from: String,
    pub to: String,
    pub date: String,
}

/// One message's source content.
pub(crate) enum Content {
    Html(String),
    Text(String),
}

/// One message to render: header, body and the image bytes fetched for its body.
pub(crate) struct PartSource {
    pub header: Option<Header>,
    pub content: Content,
    pub images: Vec<(String, Vec<u8>)>,
}

/// Renders `parts` to a complete PDF file in memory.
pub(crate) fn render(parts: &[PartSource], font: &str, size: i32) -> Vec<u8> {
    let base = (size.clamp(6, 32) as f32) * 0.75;
    let lower_font = font.to_ascii_lowercase();
    let body_font = if lower_font.contains("mono") || lower_font.contains("courier") {
        Font::Mono
    } else {
        Font::Regular
    };
    let mut layout = Layout::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            layout.gap(22.0);
        }
        let mut header_items = Vec::new();
        if let Some(header) = &part.header {
            build_header(&mut header_items, header, base);
        }
        let header_height: f32 = header_items.iter().map(item_height).sum();
        if header_height > 0.0 {
            layout.ensure_space(header_height + base * 2.0);
        }
        layout.draw_items(&header_items);
        let mut body_items = Vec::new();
        match &part.content {
            Content::Html(html) => {
                build_html_items(&mut body_items, html, &part.images, body_font, base)
            }
            Content::Text(text) => build_text_items(&mut body_items, text, body_font, base),
        }
        layout.draw_items(&body_items);
    }
    layout.finish()
}

/// Image sources in the document, in order, that may be embedded.
pub(crate) fn image_sources(html: &str, remote: bool) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < html.len() {
        let Some(rel) = html[i..].find('<') else {
            break;
        };
        let lt = i + rel;
        if lower[lt..].starts_with("<!--") {
            if let Some(end) = lower[lt..].find("-->") {
                i = lt + end + 3;
                continue;
            }
            break;
        }
        let Some(gt_rel) = html[lt..].find('>') else {
            break;
        };
        let gt = lt + gt_rel + 1;
        let tag = &html[lt..gt];
        let ltag = &lower[lt..gt];
        if ltag.starts_with("</") {
            i = gt;
            continue;
        }
        let name = tag_name(ltag);
        if name == "script" || name == "style" {
            let close = format!("</{name}");
            if let Some(c) = lower[gt..].find(&close) {
                let cs = gt + c;
                if let Some(e) = html[cs..].find('>') {
                    i = cs + e + 1;
                    continue;
                }
            }
            break;
        }
        let mut candidates: Vec<String> = Vec::new();
        if matches!(name, "img" | "image" | "source" | "input") {
            if let Some(src) = attribute(tag, "src") {
                candidates.push(src);
            }
            if let Some(srcset) = attribute(tag, "srcset") {
                if let Some(first) = srcset.split(',').next() {
                    if let Some(url) = first.split_whitespace().next() {
                        if !url.is_empty() {
                            candidates.push(url.to_string());
                        }
                    }
                }
            }
        }
        if let Some(background) = attribute(tag, "background") {
            candidates.push(background);
        }
        for candidate in candidates {
            let candidate = candidate.trim();
            if candidate.is_empty() {
                continue;
            }
            let c = candidate.to_ascii_lowercase();
            let wanted = c.starts_with("cid:")
                || c.starts_with("data:")
                || (remote && (c.starts_with("http:") || c.starts_with("https:")));
            if wanted && !out.iter().any(|k| k == candidate) {
                out.push(candidate.to_string());
            }
        }
        i = gt;
    }
    out
}

/// Decodes a base64 `data:` URI to bytes.
pub(crate) fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    if !uri
        .as_bytes()
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"data:"))
    {
        return None;
    }
    let rest = &uri[5..];
    let (meta, data) = rest.split_once(',')?;
    if !meta
        .split(';')
        .any(|part| part.eq_ignore_ascii_case("base64"))
    {
        return None;
    }
    base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    fn resource(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Mono => "F3",
        }
    }
}

#[derive(Clone)]
struct JpegImage {
    width: u32,
    height: u32,
    components: u8,
    bytes: Vec<u8>,
    src: String,
}

impl JpegImage {
    fn parse(bytes: &[u8], src: &str) -> Option<Self> {
        if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
            return None;
        }
        let mut i = 2usize;
        while i + 1 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            while i < bytes.len() && bytes[i] == 0xFF {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let marker = bytes[i];
            i += 1;
            if marker == 0xD8 || marker == 0xD9 {
                continue;
            }
            if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                continue;
            }
            if i + 2 > bytes.len() {
                break;
            }
            let len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if len < 2 || i + len > bytes.len() {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof {
                if len < 8 {
                    break;
                }
                let precision = bytes[i + 2];
                let height = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let width = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                let components = bytes[i + 7];
                if precision != 8
                    || width == 0
                    || height == 0
                    || !(components == 1 || components == 3)
                {
                    return None;
                }
                return Some(Self {
                    width,
                    height,
                    components,
                    bytes: bytes.to_vec(),
                    src: src.to_string(),
                });
            }
            i += len;
        }
        None
    }
}

enum Item {
    Line {
        text: String,
        font: Font,
        size: f32,
        color: [f32; 3],
    },
    Gap(f32),
    Image(JpegImage),
}

fn item_height(item: &Item) -> f32 {
    match item {
        Item::Line { size, .. } => size * 1.45,
        Item::Gap(height) => *height,
        Item::Image(image) => {
            let (_, h) = image_placement(image);
            h + 8.0
        }
    }
}

fn build_header(items: &mut Vec<Item>, header: &Header, base: f32) {
    let title = (base * 1.5).clamp(13.0, 20.0);
    let subject = if header.subject.trim().is_empty() {
        "(No subject)"
    } else {
        header.subject.as_str()
    };
    for line in wrap(subject, Font::Bold, title, CONTENT_WIDTH) {
        items.push(Item::Line {
            text: line,
            font: Font::Bold,
            size: title,
            color: INK,
        });
    }
    items.push(Item::Gap(4.0));
    let small = (base * 0.92).clamp(8.5, 12.0);
    for line in wrap(
        &format!("From: {}", header.from),
        Font::Regular,
        small,
        CONTENT_WIDTH,
    ) {
        items.push(Item::Line {
            text: line,
            font: Font::Regular,
            size: small,
            color: INK,
        });
    }
    if !header.to.trim().is_empty() {
        for line in wrap(
            &format!("To: {}", header.to),
            Font::Regular,
            small,
            CONTENT_WIDTH,
        ) {
            items.push(Item::Line {
                text: line,
                font: Font::Regular,
                size: small,
                color: INK,
            });
        }
    }
    if !header.date.trim().is_empty() {
        for line in wrap(&header.date, Font::Regular, small, CONTENT_WIDTH) {
            items.push(Item::Line {
                text: line,
                font: Font::Regular,
                size: small,
                color: MUTED,
            });
        }
    }
    items.push(Item::Gap(12.0));
}

fn build_text_items(items: &mut Vec<Item>, text: &str, font: Font, base: f32) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            items.push(Item::Gap(base * 0.55));
            continue;
        }
        push_wrapped(items, line, font, base, INK);
    }
}

fn build_html_items(
    items: &mut Vec<Item>,
    html: &str,
    images: &[(String, Vec<u8>)],
    font: Font,
    base: f32,
) {
    let (prepared, jpegs) = prepare_html(html, images);
    let plain = mailbox_store::html_to_plain(&prepared);
    push_formatted_text(items, &plain, &jpegs, font, base);
}

fn push_formatted_text(
    items: &mut Vec<Item>,
    plain: &str,
    jpegs: &[JpegImage],
    font: Font,
    base: f32,
) {
    for paragraph in plain.split("\n\n") {
        let mut wrote = false;
        for line in paragraph.lines() {
            let mut rest = line.trim();
            if rest.is_empty() {
                continue;
            }
            wrote = true;
            loop {
                if let Some(pos) = rest.find(MARKER_START) {
                    let before = rest[..pos].trim();
                    if !before.is_empty() {
                        push_wrapped(items, before, font, base, INK);
                    }
                    let after = &rest[pos + MARKER_START.len()..];
                    if let Some(end) = after.find(MARKER_END) {
                        let index: usize = after[..end].trim().parse().unwrap_or(usize::MAX);
                        if let Some(jpeg) = jpegs.get(index) {
                            items.push(Item::Image(jpeg.clone()));
                        } else {
                            push_wrapped(items, "[image]", font, base, INK);
                        }
                        rest = after[end + MARKER_END.len()..].trim();
                        if rest.is_empty() {
                            break;
                        }
                    } else {
                        push_wrapped(items, &rest[pos..], font, base, INK);
                        break;
                    }
                } else {
                    if !rest.is_empty() {
                        push_wrapped(items, rest, font, base, INK);
                    }
                    break;
                }
            }
        }
        if wrote {
            items.push(Item::Gap(base * 0.45));
        }
    }
}

fn push_wrapped(items: &mut Vec<Item>, text: &str, font: Font, size: f32, color: [f32; 3]) {
    for line in wrap(text, font, size, CONTENT_WIDTH) {
        items.push(Item::Line {
            text: line,
            font,
            size,
            color,
        });
    }
}

fn prepare_html(html: &str, images: &[(String, Vec<u8>)]) -> (String, Vec<JpegImage>) {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() + 64);
    let mut jpegs: Vec<JpegImage> = Vec::new();
    let mut anchor: Option<(String, usize)> = None;
    let mut i = 0usize;
    while i < html.len() {
        let Some(rel) = html[i..].find('<') else {
            out.push_str(&html[i..]);
            break;
        };
        let lt = i + rel;
        out.push_str(&html[i..lt]);
        if lower[lt..].starts_with("<!--") {
            if let Some(end) = lower[lt..].find("-->") {
                let end = lt + end + 3;
                out.push_str(&html[lt..end]);
                i = end;
            } else {
                out.push_str(&html[lt..]);
                i = html.len();
            }
            continue;
        }
        let Some(gt_rel) = html[lt..].find('>') else {
            out.push_str(&html[lt..]);
            break;
        };
        let gt = lt + gt_rel + 1;
        let tag = &html[lt..gt];
        let ltag = &lower[lt..gt];
        if ltag.starts_with("</") {
            if tag_name(ltag) == "a" {
                if let Some((href, anchor_start)) = anchor.take() {
                    let visible = plain_text_of(&html[anchor_start..lt]);
                    let lower_href = href.to_ascii_lowercase();
                    let skip = href.is_empty()
                        || visible.contains(href.as_str())
                        || lower_href.starts_with('#')
                        || lower_href.starts_with("javascript:");
                    if !skip {
                        let escaped = escape_text(&href);
                        if visible.is_empty() {
                            out.push_str(&escaped);
                        } else {
                            out.push_str(" (");
                            out.push_str(&escaped);
                            out.push(')');
                        }
                    }
                }
            }
            out.push_str(tag);
            i = gt;
            continue;
        }
        if ltag.starts_with("<!") || ltag.starts_with("<?") {
            out.push_str(tag);
            i = gt;
            continue;
        }
        let name = tag_name(ltag);
        if name == "script" || name == "style" {
            let close = format!("</{name}");
            if let Some(c) = lower[gt..].find(&close) {
                let close_start = gt + c;
                if let Some(e) = html[close_start..].find('>') {
                    let end = close_start + e + 1;
                    out.push_str(&html[lt..end]);
                    i = end;
                    continue;
                }
            }
            out.push_str(&html[lt..]);
            i = html.len();
            continue;
        }
        if name == "a" {
            let href = attribute(tag, "href").unwrap_or_default();
            if !href.trim().is_empty() {
                anchor = Some((href.trim().to_string(), gt));
            }
            out.push_str(tag);
            i = gt;
            continue;
        }
        if name == "img" {
            let src = attribute(tag, "src").unwrap_or_default();
            let found = images
                .iter()
                .find(|(key, _)| key == &src || key.eq_ignore_ascii_case(&src));
            let mut embedded = false;
            if let Some((key, bytes)) = found {
                if let Some(jpeg) = JpegImage::parse(bytes, key) {
                    let index = jpegs.len();
                    jpegs.push(jpeg);
                    let _ = write!(out, " {MARKER_START}{index}{MARKER_END} ");
                    embedded = true;
                }
            }
            if !embedded {
                out.push_str(" [image] ");
            }
            i = gt;
            continue;
        }
        out.push_str(tag);
        i = gt;
    }
    (out, jpegs)
}

fn escape_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn plain_text_of(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start..].find('>') {
            rest = &rest[start + end + 1..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    let decoded = mailbox_mime::decode_entities(&out);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tag_name(tag_lower: &str) -> &str {
    let s = tag_lower.strip_prefix('<').unwrap_or(tag_lower);
    let s = s.trim_start_matches('/');
    let end = s
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == ':' || *c == '-'))
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    &s[..end]
}

fn attribute(tag: &str, wanted: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut i = 1usize;
    if i < bytes.len() && bytes[i] == b'/' {
        i += 1;
    }
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/'
    {
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            return None;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let name = &tag[name_start..i];
        if name.is_empty() {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let value = &tag[start..i];
                if i < bytes.len() {
                    i += 1;
                }
                Some(value)
            } else {
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                Some(&tag[start..i])
            }
        } else {
            None
        };
        if name.eq_ignore_ascii_case(wanted) {
            if let Some(value) = value {
                return Some(mailbox_mime::decode_entities(value));
            }
        }
    }
    None
}

fn image_placement(image: &JpegImage) -> (f32, f32) {
    let mut w = image.width as f32 * 0.5;
    let mut h = image.height as f32 * 0.5;
    if w > CONTENT_WIDTH && w > 0.0 {
        let scale = CONTENT_WIDTH / w;
        w *= scale;
        h *= scale;
    }
    let max_height = PAGE_HEIGHT - MARGIN_TOP - MARGIN_BOTTOM - 40.0;
    if h > max_height && h > 0.0 {
        let scale = max_height / h;
        w *= scale;
        h *= scale;
    }
    (w.max(1.0), h.max(1.0))
}

struct PageBuild {
    ops: String,
    images: Vec<(String, usize)>,
}

struct Layout {
    objects: Vec<Option<Vec<u8>>>,
    catalog_id: usize,
    pages_id: usize,
    fonts: [usize; 3],
    pages: Vec<PageBuild>,
    ops: String,
    page_images: Vec<(String, usize)>,
    y: f32,
    page_used: bool,
    image_cache: HashMap<String, (String, usize)>,
    next_image: usize,
}

impl Layout {
    fn new() -> Self {
        let mut layout = Self {
            objects: Vec::new(),
            catalog_id: 0,
            pages_id: 0,
            fonts: [0; 3],
            pages: Vec::new(),
            ops: String::new(),
            page_images: Vec::new(),
            y: MARGIN_TOP,
            page_used: false,
            image_cache: HashMap::new(),
            next_image: 0,
        };
        layout.catalog_id = layout.reserve();
        layout.pages_id = layout.reserve();
        layout.fonts = [
            layout.add(font_object("Helvetica")),
            layout.add(font_object("Helvetica-Bold")),
            layout.add(font_object("Courier")),
        ];
        layout.start_page();
        layout
    }

    fn reserve(&mut self) -> usize {
        self.objects.push(None);
        self.objects.len()
    }

    fn add(&mut self, bytes: Vec<u8>) -> usize {
        self.objects.push(Some(bytes));
        self.objects.len()
    }

    fn start_page(&mut self) {
        self.ops.clear();
        let _ = writeln!(
            self.ops,
            "1 1 1 rg 0 0 {PAGE_WIDTH:.2} {PAGE_HEIGHT:.2} re f"
        );
        self.page_images.clear();
        self.y = MARGIN_TOP;
        self.page_used = false;
    }

    fn page_break(&mut self) {
        if self.page_used {
            self.pages.push(PageBuild {
                ops: std::mem::take(&mut self.ops),
                images: std::mem::take(&mut self.page_images),
            });
        }
        self.start_page();
    }

    fn ensure_space(&mut self, needed: f32) {
        if self.page_used && self.y + needed > PAGE_HEIGHT - MARGIN_BOTTOM {
            self.page_break();
        }
    }

    fn gap(&mut self, height: f32) {
        if self.page_used {
            self.y += height;
        }
    }

    fn draw_items(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::Line {
                    text,
                    font,
                    size,
                    color,
                } => self.draw_line(text, *font, *size, *color),
                Item::Gap(height) => self.gap(*height),
                Item::Image(image) => self.draw_image(image),
            }
        }
    }

    fn draw_line(&mut self, text: &str, font: Font, size: f32, color: [f32; 3]) {
        if text.is_empty() {
            return;
        }
        let line_height = size * 1.45;
        self.ensure_space(line_height);
        let baseline_from_top = self.y + size * 0.82;
        let y_pdf = PAGE_HEIGHT - baseline_from_top;
        let hex = pdf_hex(text);
        let _ = writeln!(
            self.ops,
            "{:.3} {:.3} {:.3} rg BT /{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm <{}> Tj ET",
            color[0],
            color[1],
            color[2],
            font.resource(),
            size,
            MARGIN_LEFT,
            y_pdf,
            hex
        );
        self.y += line_height;
        self.page_used = true;
    }

    fn draw_image(&mut self, image: &JpegImage) {
        let (w, h) = image_placement(image);
        self.ensure_space(h + 8.0);
        let (name, id) = if let Some(entry) = self.image_cache.get(&image.src).cloned() {
            entry
        } else {
            let id = self.add(image_object(image));
            self.next_image += 1;
            let name = format!("Im{}", self.next_image);
            self.image_cache
                .insert(image.src.clone(), (name.clone(), id));
            (name, id)
        };
        if !self.page_images.iter().any(|(used, _)| used == &name) {
            self.page_images.push((name.clone(), id));
        }
        let y_pdf = PAGE_HEIGHT - (self.y + h);
        let _ = writeln!(
            self.ops,
            "q {:.2} 0 0 {:.2} {:.2} {:.2} cm /{} Do Q",
            w, h, MARGIN_LEFT, y_pdf, name
        );
        self.y += h + 8.0;
        self.page_used = true;
    }

    fn finish(mut self) -> Vec<u8> {
        if self.page_used {
            self.pages.push(PageBuild {
                ops: std::mem::take(&mut self.ops),
                images: std::mem::take(&mut self.page_images),
            });
        } else if self.pages.is_empty() {
            self.pages.push(PageBuild {
                ops: std::mem::take(&mut self.ops),
                images: Vec::new(),
            });
        }
        let pages = std::mem::take(&mut self.pages);
        let mut page_ids = Vec::with_capacity(pages.len());
        for page in pages {
            let content_id = self.add(stream_object(page.ops.as_bytes()));
            let mut resources = format!(
                "<< /Font << /F1 {} 0 R /F2 {} 0 R /F3 {} 0 R >>",
                self.fonts[0], self.fonts[1], self.fonts[2]
            );
            if !page.images.is_empty() {
                resources.push_str(" /XObject <<");
                for (name, id) in &page.images {
                    let _ = write!(resources, " /{name} {id} 0 R");
                }
                resources.push_str(" >>");
            }
            resources.push_str(" >>");
            let page_id = self.add(
                format!(
                    "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 {PAGE_WIDTH:.2} {PAGE_HEIGHT:.2}] /Resources {} /Contents {} 0 R >>",
                    self.pages_id, resources, content_id
                )
                .into_bytes(),
            );
            page_ids.push(page_id);
        }
        let catalog = format!("<< /Type /Catalog /Pages {} 0 R >>", self.pages_id);
        self.objects[self.catalog_id - 1] = Some(catalog.into_bytes());
        let kids = page_ids
            .iter()
            .map(|id| format!("{id} 0 R"))
            .collect::<Vec<_>>()
            .join(" ");
        let pages_obj = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids,
            page_ids.len()
        );
        self.objects[self.pages_id - 1] = Some(pages_obj.into_bytes());
        serialize(&self.objects, self.catalog_id)
    }
}

fn font_object(base_font: &str) -> Vec<u8> {
    format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base_font} /Encoding /WinAnsiEncoding >>")
        .into_bytes()
}

fn stream_object(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 48);
    out.extend_from_slice(format!("<< /Length {} >>\nstream\n", data.len()).as_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn image_object(image: &JpegImage) -> Vec<u8> {
    let color_space = if image.components == 1 {
        "DeviceGray"
    } else {
        "DeviceRGB"
    };
    let mut out = Vec::with_capacity(image.bytes.len() + 160);
    out.extend_from_slice(
        format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            image.width,
            image.height,
            color_space,
            image.bytes.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&image.bytes);
    out.extend_from_slice(b"\nendstream");
    out
}

fn serialize(objects: &[Option<Vec<u8>>], catalog_id: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize; objects.len() + 1];
    for (index, object) in objects.iter().enumerate() {
        let id = index + 1;
        offsets[id] = out.len();
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        if let Some(bytes) = object {
            out.extend_from_slice(bytes);
        }
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for id in 1..=objects.len() {
        out.extend_from_slice(format!("{:010} 00000 n \n", offsets[id]).as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root {} 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            catalog_id,
            xref
        )
        .as_bytes(),
    );
    out
}

fn pdf_hex(text: &str) -> String {
    let bytes = encode_text(text);
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02X}");
    }
    out
}

fn encode_text(text: &str) -> Vec<u8> {
    text.chars().map(encode_char).collect()
}

fn encode_char(c: char) -> u8 {
    let code = c as u32;
    match code {
        0x09 | 0x0A | 0x0D => b' ',
        0x20..=0x7E => code as u8,
        0xA0..=0xFF => code as u8,
        _ => match c {
            '\u{20AC}' => 0x80,
            '\u{201A}' => 0x82,
            '\u{0192}' => 0x83,
            '\u{201E}' => 0x84,
            '\u{2026}' => 0x85,
            '\u{2020}' => 0x86,
            '\u{2021}' => 0x87,
            '\u{02C6}' => 0x88,
            '\u{2030}' => 0x89,
            '\u{0160}' => 0x8A,
            '\u{2039}' => 0x8B,
            '\u{0152}' => 0x8C,
            '\u{017D}' => 0x8E,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{02DC}' => 0x98,
            '\u{2122}' => 0x99,
            '\u{0161}' => 0x9A,
            '\u{203A}' => 0x9B,
            '\u{0153}' => 0x9C,
            '\u{017E}' => 0x9E,
            '\u{0178}' => 0x9F,
            _ => b'?',
        },
    }
}

const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn helvetica_width(byte: u8) -> f32 {
    if (32..=126).contains(&byte) {
        HELVETICA[(byte - 32) as usize] as f32
    } else if byte == 0xA0 {
        278.0
    } else {
        556.0
    }
}

fn char_width(c: char, font: Font, size: f32) -> f32 {
    let byte = encode_char(c);
    let units = match font {
        Font::Mono => 600.0,
        Font::Regular => helvetica_width(byte),
        Font::Bold => helvetica_width(byte) * 1.06,
    };
    units * size / 1000.0
}

fn measure(text: &str, font: Font, size: f32) -> f32 {
    text.chars().map(|c| char_width(c, font, size)).sum()
}

fn wrap(text: &str, font: Font, size: f32, max_width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0.0f32;
    let space_width = char_width(' ', font, size);
    for word in text.split_whitespace() {
        if current.is_empty() {
            push_word(
                &mut lines,
                &mut current,
                &mut current_width,
                word,
                font,
                size,
                max_width,
            );
            continue;
        }
        let word_width = measure(word, font, size);
        if current_width + space_width + word_width <= max_width {
            current.push(' ');
            current.push_str(word);
            current_width += space_width + word_width;
        } else {
            lines.push(std::mem::take(&mut current));
            current_width = 0.0;
            push_word(
                &mut lines,
                &mut current,
                &mut current_width,
                word,
                font,
                size,
                max_width,
            );
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn push_word(
    lines: &mut Vec<String>,
    current: &mut String,
    current_width: &mut f32,
    word: &str,
    font: Font,
    size: f32,
    max_width: f32,
) {
    let word_width = measure(word, font, size);
    if word_width <= max_width {
        current.push_str(word);
        *current_width = word_width;
        return;
    }
    for ch in word.chars() {
        let width = char_width(ch, font, size);
        if *current_width > 0.0 && *current_width + width > max_width {
            lines.push(std::mem::take(current));
            *current_width = 0.0;
        }
        current.push(ch);
        *current_width += width;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_a_valid_multi_page_pdf() {
        let mut paragraphs = String::new();
        for index in 0..80 {
            paragraphs.push_str(&format!(
                "<p>Paragraph {index} with a <a href=\"https://example.com/{index}\">link</a> and more words.</p>"
            ));
        }
        let source = super::PartSource {
            header: Some(super::Header {
                subject: "A subject that is long enough to wrap on the page".into(),
                from: "Lina <lina@example.com>".into(),
                to: "Omar <omar@example.org>".into(),
                date: "2026-12-30 10:00".into(),
            }),
            content: super::Content::Html(format!("<html><body>{paragraphs}</body></html>")),
            images: Vec::new(),
        };
        let pdf = super::render(&[source], "Geist", 14);
        let text = String::from_utf8_lossy(&pdf);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(text.contains("%%EOF"));
        assert!(text.contains("startxref"));
        assert!(text.contains("/MediaBox [0 0 595.28 841.89]"));
        assert!(
            text.matches("/Type /Page ").count() > 1,
            "expected multiple pages"
        );
        assert!(text.contains("/Type /Catalog"));
        assert!(!text.contains("/DCTDecode"));
    }

    #[test]
    fn html_text_keeps_links_and_image_placeholders() {
        let (prepared, jpegs) = super::prepare_html(
            "<p>See <a href=\"https://example.com/x\">the site</a>.<br><img src=\"cid:missing\"></p>",
            &[],
        );
        assert!(jpegs.is_empty());
        let plain = mailbox_store::html_to_plain(&prepared);
        assert!(
            plain.contains("the site (https://example.com/x)"),
            "{plain}"
        );
        assert!(plain.contains("[image]"), "{plain}");
    }

    #[test]
    fn jpeg_images_embed_with_dct_decode() {
        let mut jpeg = Vec::new();
        jpeg.extend_from_slice(&[0xFF, 0xD8]);
        // SOF0: length 17 (8 + 3 * 3 components), precision 8, 20x10, 3 components.
        jpeg.extend_from_slice(&[
            0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x14, 0x00, 0x0A, 0x03, 0x01, 0x11, 0x00, 0x02,
            0x11, 0x01, 0x03, 0x11, 0x01,
        ]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        let source = super::PartSource {
            header: Some(super::Header {
                subject: "Photo".into(),
                from: "lina@example.com".into(),
                to: String::new(),
                date: String::new(),
            }),
            content: super::Content::Html("<p>Before <img src=\"cid:photo\"> after</p>".into()),
            images: vec![("cid:photo".into(), jpeg)],
        };
        let pdf = super::render(&[source], "Geist", 14);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Filter /DCTDecode"));
        assert!(text.contains("/Width 10 /Height 20"));
        assert!(text.contains("/Subtype /Image"));
        assert!(text.contains(" /Im1 Do"));
    }

    #[test]
    fn missing_images_become_a_placeholder() {
        let source = super::PartSource {
            header: None,
            content: super::Content::Html(
                "<p>Text <img src=\"https://example.org/a.png\"> done</p>".into(),
            ),
            images: Vec::new(),
        };
        let pdf = super::render(&[source], "Geist", 14);
        let text = String::from_utf8_lossy(&pdf);
        // Hex for "[image]" inside a Tj string.
        assert!(text.contains("5B696D6167655D"), "missing placeholder");
    }

    #[test]
    fn image_sources_respects_remote_rule() {
        let html = "<img src=\"cid:a\"><img src=\"https://example.org/x.png\"><img src=\"data:image/jpeg;base64,AAAA\"><img src=\"https://example.org/y.png\">";
        let keys = super::image_sources(html, false);
        assert_eq!(keys, vec!["cid:a", "data:image/jpeg;base64,AAAA"]);
        let keys = super::image_sources(html, true);
        assert_eq!(
            keys,
            vec![
                "cid:a",
                "https://example.org/x.png",
                "data:image/jpeg;base64,AAAA",
                "https://example.org/y.png"
            ]
        );
    }

    #[test]
    fn data_uris_decode_and_unicode_maps_to_winansi() {
        assert_eq!(
            super::decode_data_uri("data:text/plain;base64,SGVsbG8="),
            Some(b"Hello".to_vec())
        );
        assert_eq!(super::decode_data_uri("data:text/plain,Hello"), None);
        let bytes = super::encode_text("caf\u{e9} \u{20ac} \u{2014} \u{4e2d}");
        assert_eq!(
            bytes,
            vec![b'c', b'a', b'f', 0xE9, b' ', 0x80, b' ', 0x97, b' ', b'?']
        );
    }

    #[test]
    fn wrapping_keeps_lines_within_width() {
        let size = 10.5;
        let lines = super::wrap(
            &"one two three four five six seven eight nine ten eleven twelve thirteen ".repeat(6),
            super::Font::Regular,
            size,
            super::CONTENT_WIDTH,
        );
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(super::measure(line, super::Font::Regular, size) <= super::CONTENT_WIDTH);
        }
    }
}
