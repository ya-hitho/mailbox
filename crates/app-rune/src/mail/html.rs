//! Real HTML mail for the Rune reader.
//!
//! The store keeps only parsed bodies; `ServiceAdapter` remembers each message's HTML part here
//! when it loads a thread. This module turns that HTML into a Rune element tree using a small,
//! tolerant tokenizer and a block/inline layout. It never interprets scripts or loads a URL
//! unless the reader's remote-image policy allows it, and links only open `http`, `https` and
//! `mailto` through `message_stack::link_route`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};

use rune::{col, el, row, text, Align, Color, El, ImageCache, Link, Span};
use mailbox_ui_rune::{metrics, typography, Palette};

use crate::adapter::Message;
use crate::state::State;

/// Remembered message HTML, bounded. Keyed by the adapter's message id.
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

/// Inline image bytes fetched from a message (cid) or a local attachment, by key.
fn part_bytes() -> &'static Mutex<HashMap<String, Option<Vec<u8>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Vec<u8>>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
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

fn theme_for(p: &Palette) -> mailbox_app_core::mail_theme::MailTheme {
    use mailbox_app_core::mail_theme::{MailTheme, Poles};
    MailTheme::new(Poles {
        surface: oklch_of(p.surface_card()),
        fg: oklch_of(p.fg()),
        link: oklch_of(p.accent_solid()),
        dark: p.dark(),
    })
}

fn oklch_color(color: mailbox_tokens::color::Oklch) -> Color {
    let [r, g, b] = color.srgb();
    color_from_srgb([r, g, b], color.alpha)
}

fn over_color(top: Color, bottom: Color) -> Color {
    let a = top.a.clamp(0.0, 1.0);
    Color {
        r: top.r * a + bottom.r * (1.0 - a),
        g: top.g * a + bottom.g * (1.0 - a),
        b: top.b * a + bottom.b * (1.0 - a),
        a: 1.0,
    }
}

fn same_color(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.002 && (a.g - b.g).abs() < 0.002 && (a.b - b.b).abs() < 0.002
}

// ---------------------------------------------------------------------------------------------
// A small HTML tree
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Node {
    Text(String),
    Element {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<Node>,
    },
}

impl Node {
    fn attr(&self, name: &str) -> Option<&str> {
        match self {
            Node::Text(_) => None,
            Node::Element { attrs, .. } => attrs
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.as_str()),
        }
    }
}

fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input" | "link" | "meta"
            | "param" | "source" | "track" | "wbr"
    )
}

fn is_hidden(tag: &str) -> bool {
    matches!(tag, "script" | "style" | "head" | "title" | "noscript" | "template")
}

fn named_entity(entity: &str) -> Option<&'static str> {
    Some(match entity {
        "AElig" => "Æ",
        "Aacute" => "Á",
        "Acirc" => "Â",
        "Agrave" => "À",
        "Alpha" => "Α",
        "Aring" => "Å",
        "Atilde" => "Ã",
        "Auml" => "Ä",
        "Beta" => "Β",
        "Ccedil" => "Ç",
        "Chi" => "Χ",
        "Dagger" => "‡",
        "Delta" => "Δ",
        "ETH" => "Ð",
        "Eacute" => "É",
        "Ecirc" => "Ê",
        "Egrave" => "È",
        "Epsilon" => "Ε",
        "Eta" => "Η",
        "Euml" => "Ë",
        "Gamma" => "Γ",
        "Iacute" => "Í",
        "Icirc" => "Î",
        "Igrave" => "Ì",
        "Iota" => "Ι",
        "Iuml" => "Ï",
        "Kappa" => "Κ",
        "Lambda" => "Λ",
        "Mu" => "Μ",
        "Ntilde" => "Ñ",
        "Nu" => "Ν",
        "OElig" => "Œ",
        "Oacute" => "Ó",
        "Ocirc" => "Ô",
        "Ograve" => "Ò",
        "Omega" => "Ω",
        "Omicron" => "Ο",
        "Oslash" => "Ø",
        "Otilde" => "Õ",
        "Ouml" => "Ö",
        "Phi" => "Φ",
        "Pi" => "Π",
        "Prime" => "″",
        "Psi" => "Ψ",
        "Rho" => "Ρ",
        "Scaron" => "Š",
        "Sigma" => "Σ",
        "THORN" => "Þ",
        "Tau" => "Τ",
        "Theta" => "Θ",
        "Uacute" => "Ú",
        "Ucirc" => "Û",
        "Ugrave" => "Ù",
        "Upsilon" => "Υ",
        "Uuml" => "Ü",
        "Xi" => "Ξ",
        "Yacute" => "Ý",
        "Yuml" => "Ÿ",
        "Zeta" => "Ζ",
        "aacute" => "á",
        "acirc" => "â",
        "acute" => "´",
        "aelig" => "æ",
        "agrave" => "à",
        "alefsym" => "ℵ",
        "alpha" => "α",
        "amp" => "&",
        "and" => "∧",
        "ang" => "∠",
        "aring" => "å",
        "asymp" => "≈",
        "atilde" => "ã",
        "auml" => "ä",
        "bdquo" => "„",
        "beta" => "β",
        "brvbar" => "¦",
        "bull" => "•",
        "cap" => "∩",
        "ccedil" => "ç",
        "cedil" => "¸",
        "cent" => "¢",
        "chi" => "χ",
        "circ" => "ˆ",
        "clubs" => "♣",
        "cong" => "≅",
        "copy" => "©",
        "crarr" => "↵",
        "cup" => "∪",
        "curren" => "¤",
        "dArr" => "⇓",
        "dagger" => "†",
        "darr" => "↓",
        "deg" => "°",
        "delta" => "δ",
        "diams" => "♦",
        "divide" => "÷",
        "eacute" => "é",
        "ecirc" => "ê",
        "egrave" => "è",
        "empty" => "∅",
        "emsp" => " ",
        "ensp" => " ",
        "epsilon" => "ε",
        "equiv" => "≡",
        "eta" => "η",
        "eth" => "ð",
        "euml" => "ë",
        "euro" => "€",
        "exist" => "∃",
        "fnof" => "ƒ",
        "forall" => "∀",
        "frac12" => "½",
        "frac14" => "¼",
        "frac34" => "¾",
        "frasl" => "⁄",
        "gamma" => "γ",
        "ge" => "≥",
        "gt" => ">",
        "hArr" => "⇔",
        "harr" => "↔",
        "hearts" => "♥",
        "hellip" => "…",
        "iacute" => "í",
        "icirc" => "î",
        "iexcl" => "¡",
        "igrave" => "ì",
        "image" => "ℑ",
        "infin" => "∞",
        "int" => "∫",
        "iota" => "ι",
        "iquest" => "¿",
        "isin" => "∈",
        "iuml" => "ï",
        "kappa" => "κ",
        "lArr" => "⇐",
        "lambda" => "λ",
        "lang" => "〈",
        "laquo" => "«",
        "larr" => "←",
        "lceil" => "⌈",
        "ldquo" => "“",
        "le" => "≤",
        "lfloor" => "⌊",
        "lowast" => "∗",
        "loz" => "◊",
        "lrm" => "‎",
        "lsaquo" => "‹",
        "lsquo" => "‘",
        "lt" => "<",
        "macr" => "¯",
        "mdash" => "—",
        "micro" => "µ",
        "middot" => "·",
        "minus" => "−",
        "mu" => "μ",
        "nabla" => "∇",
        "nbsp" => " ",
        "ndash" => "–",
        "ne" => "≠",
        "ni" => "∋",
        "not" => "¬",
        "notin" => "∉",
        "nsub" => "⊄",
        "ntilde" => "ñ",
        "nu" => "ν",
        "oacute" => "ó",
        "ocirc" => "ô",
        "oelig" => "œ",
        "ograve" => "ò",
        "oline" => "‾",
        "omega" => "ω",
        "omicron" => "ο",
        "oplus" => "⊕",
        "or" => "∨",
        "ordf" => "ª",
        "ordm" => "º",
        "oslash" => "ø",
        "otilde" => "õ",
        "otimes" => "⊗",
        "ouml" => "ö",
        "para" => "¶",
        "part" => "∂",
        "permil" => "‰",
        "perp" => "⊥",
        "phi" => "φ",
        "pi" => "π",
        "piv" => "ϖ",
        "plusmn" => "±",
        "pound" => "£",
        "prime" => "′",
        "prod" => "∏",
        "prop" => "∝",
        "psi" => "ψ",
        "quot" => "\"",
        "rArr" => "⇒",
        "radic" => "√",
        "rang" => "〉",
        "raquo" => "»",
        "rarr" => "→",
        "rceil" => "⌉",
        "rdquo" => "”",
        "real" => "ℜ",
        "reg" => "®",
        "rfloor" => "⌋",
        "rho" => "ρ",
        "rlm" => "‏",
        "rsaquo" => "›",
        "rsquo" => "’",
        "sbquo" => "‚",
        "scaron" => "š",
        "sdot" => "⋅",
        "sect" => "§",
        "shy" => "­",
        "sigma" => "σ",
        "sigmaf" => "ς",
        "sim" => "∼",
        "spades" => "♠",
        "sub" => "⊂",
        "sube" => "⊆",
        "sum" => "∑",
        "sup" => "⊃",
        "sup1" => "¹",
        "sup2" => "²",
        "sup3" => "³",
        "supe" => "⊇",
        "szlig" => "ß",
        "tau" => "τ",
        "there4" => "∴",
        "theta" => "θ",
        "thetasym" => "ϑ",
        "thinsp" => " ",
        "thorn" => "þ",
        "tilde" => "˜",
        "times" => "×",
        "trade" => "™",
        "uArr" => "⇑",
        "uacute" => "ú",
        "uarr" => "↑",
        "ucirc" => "û",
        "ugrave" => "ù",
        "uml" => "¨",
        "upsih" => "ϒ",
        "upsilon" => "υ",
        "uuml" => "ü",
        "weierp" => "℘",
        "xi" => "ξ",
        "yacute" => "ý",
        "yen" => "¥",
        "yuml" => "ÿ",
        "zeta" => "ζ",
        "zwj" => "‍",
        "zwnj" => "‌",
        "apos" => "'",
        _ => return None,
    })
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if ch != '&' {
            out.push(ch);
            continue;
        }
        let rest = &input[index + 1..];
        let Some(end) = rest.find(';').filter(|end| *end <= 12) else {
            out.push('&');
            continue;
        };
        let entity = &rest[..end];
        let decoded = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            named_entity(entity)
                .or_else(|| named_entity(&entity.to_ascii_lowercase()))
                .and_then(|value| value.chars().next())
        };
        if let Some(ch) = decoded {
            out.push(ch);
            for _ in 0..=end {
                chars.next();
            }
        } else {
            out.push('&');
        }
    }
    out
}

fn parse_html(input: &str) -> Vec<Node> {
    let mut root: Vec<Node> = Vec::new();
    let mut stack: Vec<(String, Vec<(String, String)>, Vec<Node>)> = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        let Some(lt_rel) = input[pos..].find('<') else {
            let chunk = decode_entities(&input[pos..]);
            push_node(&mut root, &mut stack, Node::Text(chunk));
            break;
        };
        let lt = pos + lt_rel;
        if lt > pos {
            let chunk = decode_entities(&input[pos..lt]);
            push_node(&mut root, &mut stack, Node::Text(chunk));
        }
        if input[lt..].starts_with("<!--") {
            if let Some(end) = input[lt + 4..].find("-->") {
                pos = lt + 4 + end + 3;
            } else {
                break;
            }
            continue;
        }
        if input[lt..].starts_with("<!") || input[lt..].starts_with("<?") {
            if let Some(end) = input[lt..].find('>') {
                pos = lt + end + 1;
            } else {
                break;
            }
            continue;
        }
        let Some(gt_rel) = find_tag_end(input, lt + 1) else {
            break;
        };
        let raw_tag = &input[lt + 1..gt_rel];
        pos = gt_rel + 1;
        let raw_tag = raw_tag.trim();
        if raw_tag.is_empty() {
            continue;
        }
        if let Some(close) = raw_tag.strip_prefix('/') {
            let name = close
                .split(|c: char| c.is_whitespace())
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if let Some(at) = stack.iter().rposition(|(tag, _, _)| *tag == name) {
                while stack.len() > at {
                    let (tag, attrs, children) = stack.pop().expect("stack has entry");
                    let node = Node::Element {
                        tag: tag.clone(),
                        attrs,
                        children,
                    };
                    push_node(&mut root, &mut stack, node);
                }
            }
            continue;
        }
        let self_closing = raw_tag.ends_with('/');
        let ended = raw_tag.trim_end_matches('/').trim_end();
        let mut parts = ended.splitn(2, |c: char| c.is_whitespace());
        let tag = parts.next().unwrap_or("").to_ascii_lowercase();
        if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ':') {
            continue;
        }
        let attrs = parse_attrs(parts.next().unwrap_or(""));
        if is_hidden(&tag) {
            let close = format!("</{tag}");
            let lower = input[pos..].to_ascii_lowercase();
            if let Some(at) = lower.find(&close) {
                let after = pos + at + close.len();
                pos = input[after..].find('>').map_or(input.len(), |end| after + end + 1);
            } else {
                pos = input.len();
            }
            continue;
        }
        if self_closing || is_void(&tag) {
            push_node(
                &mut root,
                &mut stack,
                Node::Element {
                    tag,
                    attrs,
                    children: Vec::new(),
                },
            );
            continue;
        }
        let closes = match tag.as_str() {
            "p" => matches!(stack.last(), Some((top, _, _)) if top == "p"),
            "li" => matches!(stack.last(), Some((top, _, _)) if top == "li"),
            "tr" => matches!(stack.last(), Some((top, _, _)) if top == "tr"),
            "td" | "th" => matches!(stack.last(), Some((top, _, _)) if top == "td" || top == "th"),
            _ => false,
        };
        if closes {
            if let Some((top, top_attrs, children)) = stack.pop() {
                let node = Node::Element {
                    tag: top,
                    attrs: top_attrs,
                    children,
                };
                push_node(&mut root, &mut stack, node);
            }
        }
        stack.push((tag, attrs, Vec::new()));
    }
    while let Some((tag, attrs, children)) = stack.pop() {
        let node = Node::Element {
            tag,
            attrs,
            children,
        };
        push_node(&mut root, &mut stack, node);
    }
    root
}

fn push_node(
    root: &mut Vec<Node>,
    stack: &mut [(String, Vec<(String, String)>, Vec<Node>)],
    node: Node,
) {
    if let Some((_, _, children)) = stack.last_mut() {
        children.push(node);
    } else {
        root.push(node);
    }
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

fn parse_attrs(input: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut pos = 0;
    let bytes = input.as_bytes();
    while pos < input.len() {
        while pos < input.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b'/') {
            pos += 1;
        }
        if pos >= input.len() {
            break;
        }
        let name_start = pos;
        while pos < input.len()
            && !bytes[pos].is_ascii_whitespace()
            && bytes[pos] != b'='
            && bytes[pos] != b'>'
        {
            pos += 1;
        }
        let name = input[name_start..pos].to_ascii_lowercase();
        while pos < input.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let mut value = String::new();
        if pos < input.len() && bytes[pos] == b'=' {
            pos += 1;
            while pos < input.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < input.len() && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
                let quote = bytes[pos] as char;
                pos += 1;
                let start = pos;
                while pos < input.len() && bytes[pos] as char != quote {
                    pos += 1;
                }
                value = input[start..pos].to_owned();
                if pos < input.len() {
                    pos += 1;
                }
            } else {
                let start = pos;
                while pos < input.len() && !bytes[pos].is_ascii_whitespace() {
                    pos += 1;
                }
                value = input[start..pos].to_owned();
            }
        }
        if !name.is_empty() {
            out.push((name, decode_entities(&value)));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Inline buffer
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct InlineCtx {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    mono: bool,
    size: Option<f32>,
    color: Option<Color>,
    ground: Option<Color>,
    align: Align,
    link: Option<String>,
    pre: bool,
}

impl Default for InlineCtx {
    fn default() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            mono: false,
            size: None,
            color: None,
            ground: None,
            align: Align::Start,
            link: None,
            pre: false,
        }
    }
}

struct Rich {
    content: String,
    spans: Vec<Span>,
    links: Vec<(usize, usize, String)>,
    style: &'static str,
    weight: f32,
    base: Color,
    align: Align,
    pre: bool,
    last_space: bool,
}

impl Rich {
    fn new(
        p: &Palette,
        style: &'static str,
        weight: f32,
        base: Color,
        align: Align,
        pre: bool,
    ) -> Self {
        let _ = p;
        Self {
            content: String::new(),
            spans: Vec::new(),
            links: Vec::new(),
            style,
            weight,
            base,
            align,
            pre,
            last_space: true,
        }
    }

    fn push(&mut self, raw: &str, ctx: &InlineCtx, link_color: Color, p: &Palette) {
        let mut text = String::new();
        if ctx.pre || self.pre {
            text.push_str(raw);
        } else {
            for ch in raw.chars() {
                if ch.is_whitespace() {
                    if !self.last_space {
                        text.push(' ');
                        self.last_space = true;
                    }
                } else {
                    text.push(ch);
                    self.last_space = false;
                }
            }
        }
        if text.is_empty() {
            return;
        }
        if self.content.is_empty() && text.starts_with(' ') && !ctx.pre {
            text.remove(0);
            if text.is_empty() {
                return;
            }
        }
        let start = self.content.len();
        self.content.push_str(&text);
        let end = self.content.len();
        if ctx.pre {
            self.last_space = false;
        }
        let styled = ctx.bold
            || ctx.italic
            || ctx.underline
            || ctx.strike
            || ctx.mono
            || ctx.size.is_some()
            || ctx.color.is_some()
            || ctx.link.is_some();
        if styled && start < end {
            let mut span = Span::new(start, end);
            if ctx.bold {
                span = span.weight(600.0);
            }
            if ctx.italic {
                span = span.italic();
            }
            if ctx.mono {
                span = span.mono();
            }
            if let Some(size) = ctx.size {
                span = span.size(size);
            }
            if let Some(color) = ctx.color {
                span = span.color(color);
            }
            if ctx.underline || ctx.link.is_some() {
                span = span.underline(if ctx.link.is_some() {
                    link_color
                } else {
                    p.fg()
                });
            }
            if ctx.link.is_some() {
                span = span.color(link_color);
            }
            if ctx.strike {
                span = span.color(p.fg_muted());
            }
            self.spans.push(span);
        }
        if let Some(url) = &ctx.link {
            self.links.push((start, end, url.clone()));
        }
    }

    fn flush(&mut self, out: &mut Vec<El>, p: &Palette, key: String, scale: f32) {
        let trimmed = self.content.trim_end().len();
        if trimmed == 0 {
            self.clear();
            return;
        }
        let content: String = self.content[..trimmed].to_owned();
        let mut spans = std::mem::take(&mut self.spans);
        let links = std::mem::take(&mut self.links);
        self.content.clear();
        self.last_space = true;
        for span in &mut spans {
            span.end = span.end.min(trimmed as u32);
        }
        spans.retain(|span| span.start < span.end);
        let mut element = text(content)
            .key(key)
            .w_full()
            .font(typography::style_weight(self.style, self.weight, scale))
            .color(self.base)
            .align(self.align)
            .wrap();
        if !spans.is_empty() {
            element = element.spans(spans);
        }
        let mut has_link = false;
        for (start, end, url) in links {
            let end = end.min(trimmed);
            if start >= trimmed || start >= end {
                continue;
            }
            element = element.link(Link::new(start..end, url.clone()).href(url));
            has_link = true;
        }
        if has_link {
            element = element.on_link(|state: &mut State, url: &str, _tx: &mut rune::Tx| {
                crate::mail::links::activate_link(state, url);
            });
        }
        out.push(element);
    }

    fn clear(&mut self) {
        self.content.clear();
        self.spans.clear();
        self.links.clear();
        self.last_space = true;
    }
}

// ---------------------------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------------------------

struct Renderer<'a> {
    p: &'a Palette,
    scale: f32,
    message_id: &'a str,
    images_allowed: bool,
    theme: mailbox_app_core::mail_theme::MailTheme,
    counter: usize,
    quote_depth: usize,
}

impl<'a> Renderer<'a> {
    fn next_key(&mut self, prefix: &str) -> String {
        self.counter += 1;
        format!("{prefix}-{}", self.counter)
    }

    fn base_ground(&self) -> Color {
        self.p.surface_card()
    }

    fn map_background(&mut self, raw: &str) -> Option<Color> {
        use mailbox_app_core::mail_theme::{parse_color, Role};
        let color = parse_color(raw.trim())?;
        let mapped = self.theme.map(color, Role::Background);
        Some(oklch_color(mapped))
    }

    fn map_text(&mut self, raw: &str, ground: Color) -> Option<Color> {
        use mailbox_app_core::mail_theme::{parse_color, Role};
        let color = parse_color(raw.trim())?;
        let mapped = self.theme.map(color, Role::Text);
        let fixed = self.theme.readable(mapped, oklch_of(ground));
        Some(oklch_color(fixed))
    }

    fn ground_of(&self, ctx: &InlineCtx) -> Color {
        ctx.ground.unwrap_or_else(|| self.base_ground())
    }

    fn new_rich(&self, ctx: &InlineCtx) -> Rich {
        let base = ctx.color.unwrap_or_else(|| {
            if self.quote_depth > 0 {
                self.p.fg_muted()
            } else {
                self.p.fg()
            }
        });
        Rich::new(
            self.p,
            "text-body",
            if ctx.bold { 600.0 } else { 400.0 },
            base,
            ctx.align,
            ctx.pre,
        )
    }

    fn node_fill(&mut self, node: &Node) -> Option<Color> {
        if let Some(raw) = node.attr("bgcolor") {
            if let Some(fill) = self.map_background(raw) {
                return Some(fill);
            }
        }
        if let Some(raw) = node.attr("background") {
            if raw.trim().starts_with('#') {
                if let Some(fill) = self.map_background(raw) {
                    return Some(fill);
                }
            }
        }
        let style = node.attr("style")?;
        let raw = style_decl(style, "background-color")
            .or_else(|| style_decl(style, "background"))?;
        if raw.to_ascii_lowercase().contains("url(") {
            return None;
        }
        self.map_background(raw)
    }

    fn style_ctx(&mut self, style: &str, ctx: &mut InlineCtx) {
        for decl in style.split(';') {
            let Some((name, value)) = decl.split_once(':') else { continue };
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            let lower = value.to_ascii_lowercase();
            match name.as_str() {
                "color" => {
                    let ground = self.ground_of(ctx);
                    if let Some(color) = self.map_text(value, ground) {
                        ctx.color = Some(color);
                    }
                }
                "background-color" | "background" => {
                    if !lower.contains("url(") {
                        if let Some(fill) = self.map_background(value) {
                            let ground = self.ground_of(ctx);
                            ctx.ground = Some(over_color(fill, ground));
                        }
                    }
                }
                "font-weight" => {
                    if lower == "bold"
                        || lower == "bolder"
                        || lower
                            .parse::<u32>()
                            .is_ok_and(|weight| weight >= 600)
                    {
                        ctx.bold = true;
                    }
                }
                "font-style" => {
                    if lower == "italic" || lower == "oblique" {
                        ctx.italic = true;
                    }
                }
                "text-decoration" | "text-decoration-line" => {
                    if lower.contains("underline") {
                        ctx.underline = true;
                    }
                    if lower.contains("line-through") {
                        ctx.strike = true;
                    }
                }
                "font-family" => {
                    if lower.contains("mono")
                        || lower.contains("courier")
                        || lower.contains("consolas")
                    {
                        ctx.mono = true;
                    }
                }
                "font-size" => {
                    if let Some(px) = px_value(value) {
                        if (8.0..=48.0).contains(&px) {
                            ctx.size = Some(px * self.scale);
                        }
                    }
                }
                "text-align" => {
                    ctx.align = match lower.as_str() {
                        "center" => Align::Center,
                        "right" | "end" => Align::End,
                        _ => Align::Start,
                    };
                }
                _ => {}
            }
        }
    }

    fn render_nodes(&mut self, nodes: &[Node], ctx: &InlineCtx, out: &mut Vec<El>) {
        let mut inline: Option<Rich> = None;
        for node in nodes {
            if node_hidden(node) {
                continue;
            }
            match node {
                Node::Text(value) => {
                    let rich = inline.get_or_insert_with(|| self.new_rich(ctx));
                    rich.push(value, ctx, self.p.accent_solid(), self.p);
                }
                Node::Element { tag, .. } => {
                    let tag = tag.as_str();
                    if tag == "br" {
                        let rich = inline.get_or_insert_with(|| self.new_rich(ctx));
                        rich.push("\n", ctx, self.p.accent_solid(), self.p);
                        continue;
                    }
                    if tag == "img" {
                        if let Some(mut rich) = inline.take() {
                            rich.flush(out, self.p, self.next_key("mail-p"), self.scale);
                        }
                        if let Some(image) = self.render_image(node) {
                            out.push(image);
                        }
                        continue;
                    }
                    if is_block(tag) {
                        if let Some(mut rich) = inline.take() {
                            rich.flush(out, self.p, self.next_key("mail-p"), self.scale);
                        }
                        self.render_block(node, ctx, out);
                        continue;
                    }
                    let mut child_ctx = ctx.clone();
                    self.apply_inline(tag, node, &mut child_ctx);
                    if let Some(url) = node.attr("href") {
                        if let Some(target) = normalize_link(url) {
                            child_ctx.link = Some(target);
                        }
                    }
                    let rich = inline.get_or_insert_with(|| self.new_rich(&child_ctx));
                    if child_ctx.align != rich.align && rich.content.is_empty() {
                        rich.align = child_ctx.align;
                    }
                    if let Some(color) = child_ctx.color {
                        // Style on an inline wrapper applies to its text; push uses ctx.
                        let _ = color;
                    }
                    self.render_inline_children(node.children(), &child_ctx, rich);
                }
            }
        }
        if let Some(mut rich) = inline.take() {
            rich.flush(out, self.p, self.next_key("mail-p"), self.scale);
        }
    }

    fn render_inline_children(&mut self, nodes: &[Node], ctx: &InlineCtx, rich: &mut Rich) {
        for node in nodes {
            if node_hidden(node) {
                continue;
            }
            match node {
                Node::Text(value) => rich.push(value, ctx, self.p.accent_solid(), self.p),
                Node::Element { tag, children, .. } => {
                    let tag = tag.as_str();
                    if tag == "br" {
                        rich.push("\n", ctx, self.p.accent_solid(), self.p);
                        continue;
                    }
                    if tag == "img" {
                        let alt = node.attr("alt").unwrap_or("").trim();
                        if !alt.is_empty() {
                            rich.push(alt, ctx, self.p.accent_solid(), self.p);
                        }
                        continue;
                    }
                    let mut child_ctx = ctx.clone();
                    self.apply_inline(tag, node, &mut child_ctx);
                    if let Some(url) = node.attr("href") {
                        if let Some(target) = normalize_link(url) {
                            child_ctx.link = Some(target);
                        }
                    }
                    self.render_inline_children(children, &child_ctx, rich);
                }
            }
        }
    }

    fn apply_inline(&mut self, tag: &str, node: &Node, ctx: &mut InlineCtx) {
        match tag {
            "b" | "strong" => ctx.bold = true,
            "i" | "em" | "cite" | "var" => ctx.italic = true,
            "u" | "ins" => ctx.underline = true,
            "s" | "strike" | "del" => ctx.strike = true,
            "code" | "kbd" | "samp" | "tt" => ctx.mono = true,
            "small" => ctx.size = Some(11.0 * self.scale),
            "big" => ctx.size = Some(15.0 * self.scale),
            "pre" => ctx.pre = true,
            "font" => {
                if let Some(color) = node.attr("color") {
                    let ground = self.ground_of(ctx);
                    if let Some(mapped) = self.map_text(color, ground) {
                        ctx.color = Some(mapped);
                    }
                }
            }
            _ => {}
        }
        if let Some(align) = node.attr("align") {
            ctx.align = match align.trim().to_ascii_lowercase().as_str() {
                "center" => Align::Center,
                "right" | "end" => Align::End,
                _ => Align::Start,
            };
        }
        if let Some(style) = node.attr("style") {
            self.style_ctx(style, ctx);
        }
    }

    fn block_ctx(&mut self, node: &Node, ctx: &InlineCtx) -> InlineCtx {
        let mut c = ctx.clone();
        let parent_ground = self.ground_of(&c);
        if let Some(fill) = self.node_fill(node) {
            c.ground = Some(over_color(fill, parent_ground));
        }
        if let Some(align) = node.attr("align") {
            c.align = match align.trim().to_ascii_lowercase().as_str() {
                "center" => Align::Center,
                "right" | "end" => Align::End,
                _ => Align::Start,
            };
        }
        if let Some(style) = node.attr("style") {
            self.style_ctx(style, &mut c);
        }
        c
    }

    fn render_block(&mut self, node: &Node, ctx: &InlineCtx, out: &mut Vec<El>) {
        let Node::Element { tag, children, .. } = node else {
            return;
        };
        if node_hidden(node) {
            return;
        }
        let tag = tag.as_str();
        let parent_ground = self.ground_of(ctx);
        let c = self.block_ctx(node, ctx);
        let pad = box_padding(node.attr("style").unwrap_or(""));
        let align_attr = c.align;
        match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let style = match tag {
                    "h1" => "text-title",
                    "h2" => "text-subtitle",
                    "h3" | "h4" => "text-heading",
                    _ => "text-label",
                };
                let base = c.color.unwrap_or(self.p.fg());
                let rich_ctx = InlineCtx {
                    color: Some(base),
                    align: align_attr,
                    ..c.clone()
                };
                let mut rich = Rich::new(self.p, style, 600.0, base, align_attr, false);
                self.render_inline_children(children, &rich_ctx, &mut rich);
                let mut blocks = Vec::new();
                rich.flush(&mut blocks, self.p, self.next_key("mail-h"), self.scale);
                out.extend(pad_blocks(pad, blocks));
            }
            "p" => {
                let base = c.color.unwrap_or_else(|| {
                    if self.quote_depth > 0 {
                        self.p.fg_muted()
                    } else {
                        self.p.fg()
                    }
                });
                let rich_ctx = InlineCtx {
                    color: Some(base),
                    ..c.clone()
                };
                let mut rich = Rich::new(
                    self.p,
                    "text-body",
                    400.0,
                    base,
                    align_attr,
                    c.pre,
                );
                self.render_inline_children(children, &rich_ctx, &mut rich);
                let mut blocks = Vec::new();
                rich.flush(&mut blocks, self.p, self.next_key("mail-p"), self.scale);
                out.extend(pad_blocks(pad, blocks));
            }
            "blockquote" => {
                let mut blocks = Vec::new();
                self.quote_depth += 1;
                let mut q = c.clone();
                if q.color.is_none() {
                    q.color = Some(self.p.fg_muted());
                }
                self.render_nodes(children, &q, &mut blocks);
                self.quote_depth -= 1;
                if !blocks.is_empty() {
                    out.push(
                        row()
                            .key(self.next_key("mail-quote"))
                            .w_full()
                            .gap(metrics::space::S3)
                            .items_start()
                            .pt(pad.0)
                            .pr(pad.1)
                            .pb(pad.2)
                            .pl(pad.3)
                            .child(el().w(2.0).h(20.0).fill(self.p.line_strong()))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(metrics::space::S2)
                                    .children(blocks),
                            ),
                    );
                }
            }
            "ul" | "ol" => {
                let ordered = tag == "ol";
                let mut list = col()
                    .key(self.next_key("mail-list"))
                    .w_full()
                    .pt(pad.0)
                    .pr(pad.1)
                    .pb(pad.2)
                    .pl(pad.3)
                    .gap(metrics::space::S1);
                let mut index = 1usize;
                for child in children {
                    if node_hidden(child) {
                        continue;
                    }
                    match child {
                        Node::Element {
                            tag,
                            children: items,
                            ..
                        } if tag == "li" => {
                            let marker = if ordered {
                                format!("{index}.")
                            } else {
                                "\u{2022}".to_string()
                            };
                            index += 1;
                            let mut item_blocks = Vec::new();
                            self.render_nodes(items, &c, &mut item_blocks);
                            if !item_blocks.is_empty() {
                                list = list.child(
                                    row()
                                        .key(self.next_key("mail-li"))
                                        .w_full()
                                        .gap(metrics::space::S2)
                                        .items_start()
                                        .child(
                                            text(marker)
                                                .w(20.0)
                                                .font(typography::style("text-body", self.scale))
                                                .color(self.p.fg_subtle()),
                                        )
                                        .child(
                                            col()
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .gap(metrics::space::S1)
                                                .children(item_blocks),
                                        ),
                                );
                            }
                        }
                        other => {
                            let mut blocks = Vec::new();
                            self.render_nodes(std::slice::from_ref(other), &c, &mut blocks);
                            for block in blocks {
                                list = list.child(block);
                            }
                        }
                    }
                }
                out.push(list);
            }
            "table" => self.render_table(node, ctx, out),
            "pre" => {
                let mut pc = c.clone();
                pc.pre = true;
                pc.mono = true;
                let base = pc.color.unwrap_or(self.p.fg());
                let mut rich = Rich::new(
                    self.p,
                    "text-body",
                    400.0,
                    base,
                    align_attr,
                    true,
                );
                self.render_inline_children(children, &pc, &mut rich);
                let mut blocks = Vec::new();
                rich.flush(&mut blocks, self.p, self.next_key("mail-pre"), self.scale);
                for block in blocks {
                    out.push(
                        col()
                            .w_full()
                            .padding(metrics::space::S3)
                            .radius(metrics::radius::MD)
                            .fill(self.p.surface_raised())
                            .child(block),
                    );
                }
            }
            "hr" => {
                out.push(
                    el()
                        .key(self.next_key("mail-hr"))
                        .w_full()
                        .my(metrics::space::S2)
                        .h(1.0)
                        .fill(self.p.line()),
                );
            }
            "img" => {
                if let Some(image) = self.render_image(node) {
                    out.push(image);
                }
            }
            _ => {
                let fill = self.node_fill(node);
                let mut blocks = Vec::new();
                self.render_nodes(children, &c, &mut blocks);
                let height = node
                    .attr("height")
                    .and_then(|v| px_value(v))
                    .or_else(|| style_decl(node.attr("style").unwrap_or(""), "height").and_then(px_value));
                if blocks.is_empty() {
                    if let Some(height) = height.filter(|height| (2.0..=80.0).contains(height)) {
                        out.push(
                            col()
                                .key(self.next_key("mail-space"))
                                .w_full()
                                .pt(pad.0)
                                .pb(pad.2)
                                .child(el().w_full().h(height)),
                        );
                    }
                    return;
                }
                let has_pad = pad.0 > 0.0 || pad.1 > 0.0 || pad.2 > 0.0 || pad.3 > 0.0;
                let distinct_fill = fill
                    .filter(|fill| fill.a > 0.01)
                    .filter(|fill| !same_color(over_color(*fill, parent_ground), parent_ground));
                if distinct_fill.is_some() || has_pad {
                    let mut tile = col()
                        .key(self.next_key("mail-tile"))
                        .w_full()
                        .pt(pad.0)
                        .pr(pad.1)
                        .pb(pad.2)
                        .pl(pad.3)
                        .gap(metrics::space::S2)
                        .children(blocks);
                    if let Some(fill) = distinct_fill {
                        tile = tile.fill(over_color(fill, parent_ground));
                    }
                    out.push(tile);
                } else {
                    out.extend(blocks);
                }
            }
        }
    }

    fn render_table(&mut self, node: &Node, ctx: &InlineCtx, out: &mut Vec<El>) {
        let Node::Element { children, .. } = node else {
            return;
        };
        if node_hidden(node) {
            return;
        }
        let table_border = node
            .attr("border")
            .and_then(|value| value.trim().parse::<f32>().ok())
            .filter(|border| *border > 0.0);
        let cellpadding = node
            .attr("cellpadding")
            .and_then(|value| value.trim().parse::<f32>().ok())
            .unwrap_or(0.0)
            .clamp(0.0, 24.0);
        let mut rows = Vec::new();
        fn collect_rows<'a>(nodes: &'a [Node], rows: &mut Vec<&'a Node>) {
            for node in nodes {
                if node_hidden(node) {
                    continue;
                }
                if let Node::Element { tag, children, .. } = node {
                    if tag == "tr" {
                        rows.push(node);
                    } else if matches!(tag.as_str(), "thead" | "tbody" | "tfoot") {
                        collect_rows(children, rows);
                    }
                }
            }
        }
        collect_rows(children, &mut rows);
        if rows.is_empty() {
            let mut blocks = Vec::new();
            self.render_nodes(children, ctx, &mut blocks);
            out.extend(blocks);
            return;
        }
        let table_parent_ground = self.ground_of(ctx);
        let mapped_table_fill = self.node_fill(node);
        let mut table_ctx = ctx.clone();
        if let Some(fill) = mapped_table_fill {
            table_ctx.ground = Some(over_color(fill, table_parent_ground));
        }
        if let Some(style) = node.attr("style") {
            self.style_ctx(style, &mut table_ctx);
        }
        if let Some(align) = node.attr("align") {
            table_ctx.align = match align.trim().to_ascii_lowercase().as_str() {
                "center" => Align::Center,
                "right" | "end" => Align::End,
                _ => Align::Start,
            };
        }
        let table_fill = mapped_table_fill
            .filter(|fill| fill.a > 0.01)
            .filter(|fill| {
                !same_color(
                    over_color(*fill, table_parent_ground),
                    table_parent_ground,
                )
            });
        let pad = box_padding(node.attr("style").unwrap_or(""));
        let mut table = col()
            .key(self.next_key("mail-table"))
            .w_full()
            .gap(0.0);
        if let Some(fill) = table_fill {
            table = table.fill(over_color(fill, table_parent_ground));
        }
        if let Some(border) = table_border {
            table = table
                .border(border.min(2.0), self.p.line())
                .gap(border.min(2.0))
                .clip_rounded(metrics::radius::SM);
        }
        let max_width = node
            .attr("width")
            .and_then(width_px)
            .or_else(|| style_decl(node.attr("style").unwrap_or(""), "max-width").and_then(px_value))
            .filter(|width| (160.0..=760.0).contains(width));
        let mut any_row = false;
        for row_node in rows {
            let Node::Element { children: cells, .. } = row_node else {
                continue;
            };
            if node_hidden(row_node) {
                continue;
            }
            let mut visible_cells = Vec::new();
            for cell in cells {
                if node_hidden(cell) {
                    continue;
                }
                if let Node::Element { tag, .. } = cell {
                    if matches!(tag.as_str(), "td" | "th") {
                        visible_cells.push(cell);
                    }
                }
            }
            if visible_cells.is_empty() {
                continue;
            }
            let single = visible_cells.len() == 1;
            let mut row_el = row()
                .key(self.next_key("mail-tr"))
                .w_full()
                .gap(if table_border.is_some() { table_border.unwrap_or(1.0) } else { 0.0 })
                .items_start();
            let mut single_cell: Option<El> = None;
            for cell in visible_cells {
                let Node::Element { tag, children, .. } = cell else {
                    continue;
                };
                let mut cell_ctx = table_ctx.clone();
                if tag == "th" {
                    cell_ctx.bold = true;
                }
                let parent_ground = self.ground_of(&cell_ctx);
                let mapped_fill = self.node_fill(cell);
                if let Some(fill) = mapped_fill {
                    cell_ctx.ground = Some(over_color(fill, parent_ground));
                }
                if let Some(align) = cell.attr("align") {
                    cell_ctx.align = match align.trim().to_ascii_lowercase().as_str() {
                        "center" => Align::Center,
                        "right" | "end" => Align::End,
                        _ => Align::Start,
                    };
                }
                if let Some(style) = cell.attr("style") {
                    self.style_ctx(style, &mut cell_ctx);
                }
                let cell_pad = cell_padding(cell.attr("style").unwrap_or(""), cellpadding);
                let mut blocks = Vec::new();
                self.render_nodes(children, &cell_ctx, &mut blocks);
                let height = cell
                    .attr("height")
                    .and_then(|value| px_value(value))
                    .or_else(|| {
                        style_decl(cell.attr("style").unwrap_or(""), "height").and_then(px_value)
                    });
                if blocks.is_empty() {
                    if let Some(height) = height.filter(|height| (2.0..=80.0).contains(height)) {
                        blocks.push(
                            col()
                                .key(self.next_key("mail-space"))
                                .w_full()
                                .h(height),
                        );
                    }
                }
                if blocks.is_empty() && cell_pad == (0.0, 0.0, 0.0, 0.0) {
                    continue;
                }
                let fill = mapped_fill
                    .filter(|fill| fill.a > 0.01)
                    .filter(|fill| !same_color(over_color(*fill, parent_ground), parent_ground));
                let mut cell_el = col()
                    .key(self.next_key("mail-td"))
                    .pt(cell_pad.0)
                    .pr(cell_pad.1)
                    .pb(cell_pad.2)
                    .pl(cell_pad.3)
                    .gap(0.0)
                    .min_w(0.0)
                    .children(blocks);
                if single {
                    cell_el = cell_el.w_full();
                } else {
                    match cell_width(cell) {
                        Some(CellWidth::Fixed(width)) => {
                            cell_el = cell_el.w(width).shrink_by(0.0);
                        }
                        Some(CellWidth::Flex(weight)) => {
                            cell_el = cell_el.grow(weight).min_w(0.0);
                        }
                        None => {
                            cell_el = cell_el.grow(1.0).min_w(0.0);
                        }
                    }
                }
                if let Some(fill) = fill {
                    cell_el = cell_el.fill(over_color(fill, parent_ground));
                } else if table_border.is_some() {
                    cell_el = cell_el.fill(self.p.surface_card());
                }
                if single {
                    single_cell = Some(cell_el);
                } else {
                    row_el = row_el.child(cell_el);
                }
            }
            if let Some(cell) = single_cell {
                table = table.child(cell);
                any_row = true;
            } else {
                table = table.child(row_el);
                any_row = true;
            }
        }
        if !any_row {
            out.push(table);
        } else {
            let mut wrapper = col().w_full().gap(0.0);
            if let Some(width) = max_width {
                wrapper = wrapper.max_w(width).self_center();
            }
            let table_align = node
                .attr("align")
                .map(|value| value.trim().to_ascii_lowercase());
            if table_align.as_deref() == Some("center") {
                wrapper = wrapper.self_center();
            }
            out.push(wrapper.pt(pad.0).pr(pad.1).pb(pad.2).pl(pad.3).child(table));
        }
    }

    fn render_image(&mut self, node: &Node) -> Option<El> {
        let src = node.attr("src").unwrap_or("").trim();
        let alt = node.attr("alt").unwrap_or("").trim();
        let width = node
            .attr("width")
            .and_then(width_px)
            .or_else(|| style_decl(node.attr("style").unwrap_or(""), "width").and_then(width_px));
        let height = node
            .attr("height")
            .and_then(width_px)
            .or_else(|| style_decl(node.attr("style").unwrap_or(""), "height").and_then(width_px));
        if width.is_some_and(|w| w <= 2.0) && height.is_some_and(|h| h <= 2.0) {
            return None;
        }
        if src.is_empty() {
            return None;
        }
        let max_w = node
            .attr("width")
            .and_then(width_px)
            .map(|w| w.clamp(16.0, 560.0));
        let (bytes, remote_blocked) = self.image_bytes(src);
        if remote_blocked {
            // Like litehtml, a blocked remote image keeps its alt text and otherwise leaves no
            // box. The reader's image control shows and loads images for a message.
            if alt.is_empty() {
                return None;
            }
            return Some(
                text(alt.to_string())
                    .key(self.next_key("mail-img-alt"))
                    .font(typography::style("text-caption", self.scale))
                    .color(self.p.fg_muted())
                    .wrap(),
            );
        }
        if let Some(bytes) = bytes {
            let cache = image_cache();
            let image = cache.load(bytes.as_slice());
            if rune::is_headless() {
                let _ = image.wait();
            }
            if image.is_ready() {
                let label = if alt.is_empty() {
                    "Image".to_string()
                } else {
                    alt.to_string()
                };
                let pixels = image.pixels();
                let mut image_el = el()
                    .key(self.next_key("mail-img"))
                    .max_w(max_w.unwrap_or(560.0).max(16.0))
                    .radius(metrics::radius::SM)
                    .clip_rounded(metrics::radius::SM)
                    .role("img")
                    .label(label)
                    .pixels(pixels);
                if width.is_none() || width.unwrap_or(0.0) > 320.0 {
                    image_el = image_el.w_full();
                }
                return Some(image_el);
            }
        }
        if alt.is_empty() {
            return None;
        }
        Some(
            text(alt.to_string())
                .key(self.next_key("mail-img-alt"))
                .font(typography::style("text-caption", self.scale))
                .color(self.p.fg_muted())
                .wrap(),
        )
    }

    fn image_bytes(&self, src: &str) -> (Option<Vec<u8>>, bool) {
        if let Some(rest) = src.strip_prefix("data:") {
            let Some((meta, data)) = rest.split_once(',') else {
                return (None, false);
            };
            let bytes = if meta.to_ascii_lowercase().contains(";base64") {
                decode_base64(data)
            } else {
                Some(percent_decode(data).into_bytes())
            };
            return (bytes.filter(|b| !b.is_empty()), false);
        }
        if let Some(rest) = src.strip_prefix("cid:") {
            let id = percent_decode(rest.trim());
            let key = format!("{}::cid::{}", self.message_id, id);
            if let Ok(cache) = part_bytes().lock() {
                if let Some(hit) = cache.get(&key) {
                    return (hit.clone(), false);
                }
            }
            let bytes = adapter_cid_bytes(self.message_id, &id);
            if let Ok(mut cache) = part_bytes().lock() {
                cache.insert(key, bytes.clone());
            }
            return (bytes, false);
        }
        let lower = src.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("//")
        {
            if !self.images_allowed {
                return (None, true);
            }
            let url = if lower.starts_with("//") {
                format!("https:{src}")
            } else {
                src.to_owned()
            };
            if let Ok(cache) = remote_bytes().lock() {
                if let Some(bytes) = cache.get(&url) {
                    return (Some(bytes.clone()), false);
                }
            }
            if let Ok(mut pending) = pending_remote().lock() {
                if pending.insert(url.clone()) {
                    if let Some(service) = mailbox_app_core::service::started() {
                        let fetch_url = url.clone();
                        service.spawn(async move {
                            let bytes =
                                mailbox_app_core::public_host::fetch_image(&fetch_url).await;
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
            return (None, false);
        }
        (None, false)
    }
}

fn node_hidden(node: &Node) -> bool {
    let Node::Element { attrs, .. } = node else {
        return false;
    };
    for (key, value) in attrs {
        if key.eq_ignore_ascii_case("hidden") && !value.eq_ignore_ascii_case("false") {
            return true;
        }
    }
    let Some(style) = node.attr("style") else {
        return false;
    };
    let compact: String = style
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    compact.contains("display:none")
        || compact.contains("visibility:hidden")
        || compact.contains("mso-hide:all")
}

fn px_value(value: &str) -> Option<f32> {
    let value = value.trim().trim_end_matches("!important").trim();
    if value.is_empty() {
        return None;
    }
    let number = value
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim();
    number.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn width_px(value: &str) -> Option<f32> {
    let value = value.trim();
    if value.ends_with('%') {
        return None;
    }
    px_value(value).filter(|v| *v >= 0.0)
}

fn box_padding(style: &str) -> (f32, f32, f32, f32) {
    let mut pt = 0.0;
    let mut pr = 0.0;
    let mut pb = 0.0;
    let mut pl = 0.0;
    if let Some(raw) = style_decl(style, "padding") {
        let parts: Vec<f32> = raw
            .split_whitespace()
            .filter_map(px_value)
            .collect();
        match parts.as_slice() {
            [all] => {
                pt = *all;
                pr = *all;
                pb = *all;
                pl = *all;
            }
            [vertical, horizontal] => {
                pt = *vertical;
                pr = *horizontal;
                pb = *vertical;
                pl = *horizontal;
            }
            [top, horizontal, bottom] => {
                pt = *top;
                pr = *horizontal;
                pb = *bottom;
                pl = *horizontal;
            }
            [top, right, bottom, left] => {
                pt = *top;
                pr = *right;
                pb = *bottom;
                pl = *left;
            }
            _ => {}
        }
    }
    if let Some(v) = style_decl(style, "padding-top").and_then(px_value) {
        pt = v;
    }
    if let Some(v) = style_decl(style, "padding-right").and_then(px_value) {
        pr = v;
    }
    if let Some(v) = style_decl(style, "padding-bottom").and_then(px_value) {
        pb = v;
    }
    if let Some(v) = style_decl(style, "padding-left").and_then(px_value) {
        pl = v;
    }
    (
        pt.clamp(0.0, 80.0),
        pr.clamp(0.0, 80.0),
        pb.clamp(0.0, 80.0),
        pl.clamp(0.0, 80.0),
    )
}

fn cell_padding(style: &str, cellpadding: f32) -> (f32, f32, f32, f32) {
    let pad = box_padding(style);
    if pad != (0.0, 0.0, 0.0, 0.0) {
        return pad;
    }
    let base = cellpadding.clamp(0.0, 24.0);
    (base, base, base, base)
}

enum CellWidth {
    Fixed(f32),
    Flex(f32),
}

fn cell_width(cell: &Node) -> Option<CellWidth> {
    let raw = cell
        .attr("width")
        .or_else(|| style_decl(cell.attr("style").unwrap_or(""), "width"))?;
    let raw = raw.trim();
    if raw.ends_with('%') {
        return raw
            .trim_end_matches('%')
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|value| *value > 0.0)
            .map(CellWidth::Flex);
    }
    if raw.eq_ignore_ascii_case("auto") {
        return None;
    }
    px_value(raw)
        .filter(|value| *value > 0.0)
        .map(|value| CellWidth::Fixed(value.clamp(8.0, 600.0)))
}

fn pad_blocks(pad: (f32, f32, f32, f32), blocks: Vec<El>) -> Vec<El> {
    if blocks.is_empty() {
        return blocks;
    }
    if pad == (0.0, 0.0, 0.0, 0.0) {
        return blocks;
    }
    vec![
        col()
            .w_full()
            .pt(pad.0)
            .pr(pad.1)
            .pb(pad.2)
            .pl(pad.3)
            .gap(metrics::space::S2)
            .children(blocks),
    ]
}

impl Node {
    fn children(&self) -> &[Node] {
        match self {
            Node::Element { children, .. } => children,
            Node::Text(_) => &[],
        }
    }
}

fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "html" | "body" | "p" | "div" | "section" | "article" | "header" | "footer" | "main"
            | "aside" | "nav" | "blockquote" | "ul" | "ol" | "li" | "table" | "thead" | "tbody"
            | "tfoot" | "tr" | "td" | "th" | "pre" | "hr" | "h1" | "h2" | "h3" | "h4" | "h5"
            | "h6" | "figure" | "figcaption" | "center" | "address" | "details" | "summary"
            | "dl" | "dt" | "dd" | "form"
    )
}

fn style_decl<'a>(style: &'a str, property: &str) -> Option<&'a str> {
    style.split(';').find_map(|decl| {
        let (name, value) = decl.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case(property)
            .then(|| value.trim())
    })
}

fn normalize_link(raw: &str) -> Option<String> {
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

fn decode_base64(input: &str) -> Option<Vec<u8>> {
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

fn percent_decode(input: &str) -> String {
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

fn adapter_cid_bytes(message_id: &str, cid: &str) -> Option<Vec<u8>> {
    CID_FALLBACK.with(|cell| {
        let borrow = cell.borrow();
        let (id, pairs) = borrow.as_ref()?;
        if id != message_id {
            return None;
        }
        pairs
            .iter()
            .find(|(key, _)| {
                key.eq_ignore_ascii_case(cid) || key.split('@').next() == Some(cid)
            })
            .map(|(_, bytes)| bytes.clone())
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
    let nodes = parse_html(html);
    let mut renderer = Renderer {
        p,
        scale,
        message_id,
        images_allowed,
        theme: theme_for(p),
        counter: index * 1000,
        quote_depth: 0,
    };
    let mut blocks = Vec::new();
    renderer.render_nodes(&nodes, &InlineCtx::default(), &mut blocks);
    if blocks.is_empty() {
        let plain = mailbox_store::html_to_plain(html);
        if !plain.trim().is_empty() {
            blocks.push(
                text(plain.trim().to_string())
                    .key(format!("mail-fallback-{index}"))
                    .w_full()
                    .font(typography::style("text-body", scale))
                    .color(p.fg())
                    .wrap(),
            );
        }
    }
    col()
        .key(format!("mail-html-{index}"))
        .w_full()
        .gap(metrics::space::S2)
        .children(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_nests_tags_and_decodes_entities() {
        let nodes = parse_html("<p>Hi &amp; <b>bye</b><br>next</p><ul><li>A</li><li>B</li></ul>");
        assert_eq!(nodes.len(), 2);
        let Node::Element { tag, children, .. } = &nodes[0] else {
            panic!()
        };
        assert_eq!(tag, "p");
        assert!(children.iter().any(|child| matches!(child, Node::Text(t) if t == "Hi & ")));
        let Node::Element { tag, children, .. } = &nodes[1] else {
            panic!()
        };
        assert_eq!(tag, "ul");
        assert_eq!(children.len(), 2);
    }

    #[test]
    fn scripts_and_style_are_skipped() {
        let nodes = parse_html("<style>p{color:red}</style><script>alert(1)</script><p>ok</p>");
        assert_eq!(nodes.len(), 1);
        assert!(matches!(&nodes[0], Node::Element { tag, .. } if tag == "p"));
    }

    #[test]
    fn links_only_allow_web_and_mail() {
        assert_eq!(
            normalize_link("https://example.com/x").as_deref(),
            Some("https://example.com/x")
        );
        assert_eq!(
            normalize_link("mailto:a@example.com").as_deref(),
            Some("mailto:a@example.com")
        );
        assert_eq!(normalize_link("javascript:alert(1)"), None);
        assert_eq!(normalize_link("file:///etc/passwd"), None);
        assert_eq!(normalize_link("#top"), None);
    }

    #[test]
    fn base64_and_entities_decode() {
        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
        assert_eq!(decode_entities("A &amp; B &#65; &#x42;"), "A & B A B");
    }

    #[test]
    fn store_remembers_and_evicts() {
        clear();
        remember("a", "<p>one</p>");
        assert_eq!(html_for("a").as_deref(), Some("<p>one</p>"));
        clear();
        assert!(html_for("a").is_none());
    }
    #[test]
    fn named_entities_cover_shy_arrows_and_accents() {
        assert_eq!(
            decode_entities("A&shy;B &rarr; &Eacute; &nbsp;&amp; &#847;"),
            "A\u{ad}B → É \u{a0}& \u{34f}"
        );
    }

    #[test]
    fn hidden_preheaders_and_mobile_blocks_are_detected() {
        let nodes = parse_html(
            "<span style=\"display: none; max-height: 0px\">hidden</span><div class=\"show414\" style=\"mso-hide:all; display:none\">dup</div><p>shown</p>",
        );
        assert!(node_hidden(&nodes[0]));
        assert!(node_hidden(&nodes[1]));
        assert!(!node_hidden(&nodes[2]));
    }

    #[test]
    fn white_text_on_a_mapped_ground_stays_readable() {
        let p = Palette::load("light");
        let mut renderer = Renderer {
            p: &p,
            scale: 1.0,
            message_id: "m",
            images_allowed: false,
            theme: theme_for(&p),
            counter: 0,
            quote_depth: 0,
        };
        let ground = p.surface_card();
        let ink = renderer.map_text("#ffffff", ground).expect("mapped text");
        assert!(ink.r < 0.1 && ink.g < 0.1 && ink.b < 0.1, "white text must darken: {ink:?}");
        let headline = renderer
            .map_text("#77d5e3", ground)
            .expect("mapped headline");
        assert!(headline.r + headline.g + headline.b < 2.4, "cyan headline must gain contrast");
        let background = renderer
            .map_background("#000000")
            .expect("mapped background");
        assert!(
            background.r + background.g + background.b < 0.2,
            "a black ground stays dark: {background:?}"
        );
        let on_black = renderer
            .map_text("#ffffff", background)
            .expect("mapped text on black");
        assert!(
            on_black.r > 0.5 && on_black.g > 0.5 && on_black.b > 0.5,
            "white text stays light on the dark ground: {on_black:?}"
        );
    }

    #[test]
    fn padding_shorthand_and_table_cell_padding_parse() {
        assert_eq!(box_padding("padding: 10px 14px 10px 14px"), (10.0, 14.0, 10.0, 14.0));
        assert_eq!(box_padding("padding: 4px 8px"), (4.0, 8.0, 4.0, 8.0));
        assert_eq!(
            box_padding("padding-left: 3px; padding-top: 7px"),
            (7.0, 0.0, 0.0, 3.0)
        );
        assert_eq!(cell_padding("color: #fff", 6.0), (6.0, 6.0, 6.0, 6.0));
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
