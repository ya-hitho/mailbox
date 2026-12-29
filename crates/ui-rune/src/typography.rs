//! Bundled fonts and the 14 type styles parsed from `tokens.json`.

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::TextStyle;

const GEIST_REGULAR: &[u8] = include_bytes!("../../ui/fonts/Geist-Regular.ttf");
const GEIST_MEDIUM: &[u8] = include_bytes!("../../ui/fonts/Geist-Medium.ttf");
const GEIST_SEMIBOLD: &[u8] = include_bytes!("../../ui/fonts/Geist-SemiBold.ttf");
const GEIST_MONO_REGULAR: &[u8] = include_bytes!("../../ui/fonts/GeistMono-Regular.ttf");
const GEIST_MONO_MEDIUM: &[u8] = include_bytes!("../../ui/fonts/GeistMono-Medium.ttf");
const GEIST_MONO_SEMIBOLD: &[u8] = include_bytes!("../../ui/fonts/GeistMono-SemiBold.ttf");

/// Custom font files for `AppSpec::fonts`, in the original design's bundled Geist families.
pub static FONTS: &'static [&'static [u8]] = &[
    GEIST_REGULAR,
    GEIST_MEDIUM,
    GEIST_SEMIBOLD,
    GEIST_MONO_REGULAR,
    GEIST_MONO_MEDIUM,
    GEIST_MONO_SEMIBOLD,
];

/// `AppSpec::families`: the sans slot and mono slot names.
pub const FAMILIES: (&str, &str) = ("Geist", "Geist Mono");

#[derive(Clone, Copy, Debug)]
pub enum Text {
    Title,
    Subtitle,
    Heading,
    Body,
    Row,
    Label,
    Control,
    LabelSm,
    Caption,
    Micro,
    Initials,
    Axis,
    MonoKey,
    MonoQuery,
}

impl Text {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Title => "text-title",
            Self::Subtitle => "text-subtitle",
            Self::Heading => "text-heading",
            Self::Body => "text-body",
            Self::Row => "text-row",
            Self::Label => "text-label",
            Self::Control => "text-control",
            Self::LabelSm => "text-label-sm",
            Self::Caption => "text-caption",
            Self::Micro => "text-micro",
            Self::Initials => "text-initials",
            Self::Axis => "text-axis",
            Self::MonoKey => "mono-key",
            Self::MonoQuery => "mono-query",
        }
    }

    /// `textScale` is 0.92, 1.0 or 1.125 from Settings › Appearance › Text.
    pub fn style(self, text_scale: f32) -> TextStyle {
        style(self.token(), text_scale)
    }
}

#[derive(Clone, Copy, Debug)]
struct Spec {
    size: f32,
    line: f32,
    weight: f32,
    tracking: f32,
    mono: bool,
}

static SPECS: OnceLock<HashMap<String, Spec>> = OnceLock::new();

fn specs() -> &'static HashMap<String, Spec> {
    SPECS.get_or_init(|| {
        let tokens = mailbox_tokens::bundled();
        let mut map = HashMap::new();
        for group in &tokens.typography.groups {
            for style in &group.styles {
                let size = mailbox_tokens::model::px(&style.font_size).unwrap_or(13.0) as f32;
                let line = mailbox_tokens::model::px(&style.line_height)
                    .map(|v| v as f32)
                    .unwrap_or(size * 1.25);
                let tracking = match &style.letter_spacing {
                    Some(value) => mailbox_tokens::model::em_to_px(value, size as f64)
                        .map(|v| v as f32)
                        .unwrap_or(0.0),
                    None => 0.0,
                };
                map.insert(
                    style.name.clone(),
                    Spec {
                        size,
                        line,
                        weight: style.font_weight as f32,
                        tracking,
                        mono: group.family == "mono",
                    },
                );
            }
        }
        map
    })
}

/// Looks up a token style by name (`"text-body"`, `"mono-query"`), applying text scale to
/// size, line height and tracking together.
pub fn style(name: &str, text_scale: f32) -> TextStyle {
    let scale = if text_scale.is_finite() && text_scale > 0.0 {
        text_scale
    } else {
        1.0
    };
    let spec = specs().get(name).copied().unwrap_or(Spec {
        size: 13.0,
        line: 18.0,
        weight: 400.0,
        tracking: 0.0,
        mono: false,
    });
    let base = TextStyle::new(spec.size * scale, spec.weight)
        .lh(spec.line * scale)
        .tracking(spec.tracking * scale);
    if spec.mono { base.mono() } else { base }
}

/// Same shape as [`style`] with an explicit weight (unread rows use 600).
pub fn style_weight(name: &str, weight: f32, text_scale: f32) -> TextStyle {
    let base = style(name, text_scale);
    let scale = if text_scale.is_finite() && text_scale > 0.0 {
        text_scale
    } else {
        1.0
    };
    let spec = specs().get(name).copied();
    let mut out = TextStyle::new(base.size, weight).lh(base.line_height).tracking(base.tracking);
    if spec.is_some_and(|s| s.mono) {
        out = out.mono();
    }
    let _ = scale;
    out
}
