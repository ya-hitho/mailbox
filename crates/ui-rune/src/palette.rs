//! Token palette and layout role mapping for Rune.
//!
//! `tokens.json` is the source. `Dark` and `Light` are the two built-in run themes; the
//! System, stock and custom palettes of the theme engine plug in through [`Palette::from_colors`]
//! when Phase 5 wires the desktop theme store. Layout switching mirrors `Theme.qml`.

use std::collections::BTreeMap;

use rune::{Color, Shadow};
use mailbox_tokens::Tokens;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Classic,
    Islands,
    Inverted,
}

impl Layout {
    pub fn parse(value: &str) -> Self {
        match value {
            "islands" => Self::Islands,
            "inverted" => Self::Inverted,
            _ => Self::Classic,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Islands => "islands",
            Self::Inverted => "inverted",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Classic => Self::Islands,
            Self::Islands => Self::Inverted,
            Self::Inverted => Self::Classic,
        }
    }

    pub const fn is_islands(self) -> bool {
        !matches!(self, Self::Classic)
    }

    pub const fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }
}

#[derive(Clone, Debug)]
pub struct Palette {
    theme_id: String,
    dark: bool,
    layout: Layout,
    colors: BTreeMap<String, Color>,
    shadow_card: Vec<Shadow>,
    shadow_popover: Vec<Shadow>,
    shadow_focus: Vec<Shadow>,
}

impl Palette {
    /// Loads `dark` or `light` from the bundled tokens (the two run themes of Phase 3).
    pub fn load(theme_id: &str) -> Self {
        let tokens = mailbox_tokens::bundled();
        Self::from_tokens(&tokens, theme_id, Layout::Classic)
    }

    pub fn load_for(theme_id: &str, layout: Layout) -> Self {
        let tokens = mailbox_tokens::bundled();
        Self::from_tokens(&tokens, theme_id, layout)
    }

    pub fn from_tokens(tokens: &Tokens, theme_id: &str, layout: Layout) -> Self {
        let first = tokens.first_theme();
        let resolved = if tokens.theme_ids().any(|id| id == theme_id) {
            theme_id.to_string()
        } else {
            first.to_string()
        };
        let raw_colors = tokens.colors(&resolved).unwrap_or_default();
        let mut colors = BTreeMap::new();
        for (name, value) in raw_colors {
            if let Ok(rgba) = mailbox_tokens::color::parse(&value) {
                colors.insert(
                    name,
                    Color {
                        r: srgb_to_linear(rgba.r),
                        g: srgb_to_linear(rgba.g),
                        b: srgb_to_linear(rgba.b),
                        a: rgba.a as f32,
                    },
                );
            }
        }
        let raw_shadows = tokens.shadows(&resolved).unwrap_or_default();
        let shadows = |name: &str| -> Vec<Shadow> {
            raw_shadows
                .get(name)
                .and_then(|css| mailbox_tokens::shadow::parse(css).ok())
                .map(|layers| layers.into_iter().map(shadow_from_layer).collect())
                .unwrap_or_default()
        };
        Self {
            dark: resolved != "light" && resolved != "system-light",
            theme_id: resolved,
            layout,
            colors,
            shadow_card: shadows("shadow-card"),
            shadow_popover: shadows("shadow-popover"),
            shadow_focus: shadows("shadow-focus"),
        }
    }

    /// Builds a palette from a resolved theme engine palette (`Theme.qml`'s `_palettes` keys
    /// are kebab-case token names once the engine emits Rust data).
    pub fn from_colors(
        theme_id: impl Into<String>,
        dark: bool,
        layout: Layout,
        colors: BTreeMap<String, Color>,
        shadow_card: Vec<Shadow>,
        shadow_popover: Vec<Shadow>,
        shadow_focus: Vec<Shadow>,
    ) -> Self {
        Self {
            theme_id: theme_id.into(),
            dark,
            layout,
            colors,
            shadow_card,
            shadow_popover,
            shadow_focus,
        }
    }

    pub fn with_layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    pub fn theme_id(&self) -> &str {
        &self.theme_id
    }

    pub const fn dark(&self) -> bool {
        self.dark
    }

    pub const fn layout(&self) -> Layout {
        self.layout
    }

    pub const fn is_islands(&self) -> bool {
        self.layout.is_islands()
    }

    pub const fn is_inverted(&self) -> bool {
        self.layout.is_inverted()
    }

    /// Raw color token by its `tokens.json` name (`"surface-card"`, `"fg-muted"`).
    pub fn raw(&self, name: &str) -> Color {
        self.colors.get(name).copied().unwrap_or_else(|| {
            self.colors.get("fg").copied().unwrap_or(Color::WHITE)
        })
    }

    fn layout_color(&self, classic: &str, inverted: &str) -> Color {
        self.raw(if self.is_inverted() { inverted } else { classic })
    }

    // Surfaces.
    pub fn canvas(&self) -> Color {
        self.raw("canvas")
    }
    pub fn surface(&self) -> Color {
        self.raw("surface")
    }
    pub fn surface_card(&self) -> Color {
        if self.is_islands() {
            self.island_card()
        } else {
            self.raw("surface-card")
        }
    }
    pub fn surface_card_hover(&self) -> Color {
        if self.is_islands() {
            self.island_card_hover()
        } else {
            self.raw("surface-card-hover")
        }
    }
    pub fn surface_card_pressed(&self) -> Color {
        if self.is_islands() {
            self.island_card_pressed()
        } else {
            self.raw("surface-card-pressed")
        }
    }
    pub fn surface_raised(&self) -> Color {
        self.raw("surface-raised")
    }
    pub fn surface_raised_hover(&self) -> Color {
        self.raw("surface-raised-hover")
    }
    pub fn surface_raised_selected(&self) -> Color {
        self.raw("surface-raised-selected")
    }
    pub fn surface_hover(&self) -> Color {
        if self.is_islands() {
            self.island_hover()
        } else {
            self.raw("surface-hover")
        }
    }
    pub fn surface_selected(&self) -> Color {
        if self.is_islands() {
            self.island_selected()
        } else {
            self.raw("surface-selected")
        }
    }
    pub fn surface_pressed(&self) -> Color {
        if self.is_islands() {
            self.island_pressed()
        } else {
            self.raw("surface-pressed")
        }
    }
    pub fn chrome(&self) -> Color {
        self.layout_color("chrome", "inverted-chrome")
    }
    pub fn chrome_hover(&self) -> Color {
        self.layout_color("chrome-hover", "inverted-chrome-hover")
    }
    pub fn chrome_selected(&self) -> Color {
        self.layout_color("chrome-selected", "inverted-chrome-selected")
    }
    pub fn chrome_pressed(&self) -> Color {
        self.layout_color("chrome-pressed", "inverted-chrome-pressed")
    }
    fn island_name(&self, base: &str) -> String {
        if self.is_inverted() {
            format!("inverted-{base}")
        } else {
            base.to_string()
        }
    }
    pub fn island(&self) -> Color {
        self.raw(&self.island_name("island"))
    }
    pub fn island_card(&self) -> Color {
        self.raw(&self.island_name("island-card"))
    }
    pub fn island_card_hover(&self) -> Color {
        self.raw(&self.island_name("island-card-hover"))
    }
    pub fn island_card_pressed(&self) -> Color {
        self.raw(&self.island_name("island-card-pressed"))
    }
    pub fn island_hover(&self) -> Color {
        self.raw(&self.island_name("island-hover"))
    }
    pub fn island_selected(&self) -> Color {
        self.raw(&self.island_name("island-selected"))
    }
    pub fn island_pressed(&self) -> Color {
        self.raw(&self.island_name("island-pressed"))
    }

    // Layout semantic roles (Theme.qml navGround / navHover / navSelected / navPressed /
    // pageGround).
    pub fn nav_ground(&self) -> Color {
        if self.is_islands() {
            self.chrome()
        } else {
            self.surface()
        }
    }
    pub fn nav_hover(&self) -> Color {
        if self.is_islands() {
            self.chrome_hover()
        } else {
            self.surface_hover()
        }
    }
    pub fn nav_selected(&self) -> Color {
        if self.is_islands() {
            self.chrome_selected()
        } else {
            self.surface_selected()
        }
    }
    pub fn nav_pressed(&self) -> Color {
        if self.is_islands() {
            self.chrome_pressed()
        } else {
            self.surface_pressed()
        }
    }
    pub fn page_ground(&self) -> Color {
        if self.is_islands() { self.island() } else { self.canvas() }
    }

    // Lines and controls.
    pub fn line(&self) -> Color {
        self.raw("line")
    }
    pub fn line_strong(&self) -> Color {
        self.raw("line-strong")
    }
    pub fn control_thumb(&self) -> Color {
        self.raw("control-thumb")
    }
    pub fn control_off(&self) -> Color {
        self.raw("control-off")
    }
    pub fn control_hover(&self) -> Color {
        self.raw("control-hover")
    }
    pub fn control_locked(&self) -> Color {
        self.raw("control-locked")
    }
    pub fn control_locked_fill(&self) -> Color {
        self.raw("control-locked-fill")
    }

    // Text and primary.
    pub fn fg(&self) -> Color {
        self.raw("fg")
    }
    pub fn fg_muted(&self) -> Color {
        self.raw("fg-muted")
    }
    pub fn fg_subtle(&self) -> Color {
        self.raw("fg-subtle")
    }
    pub fn fg_disabled(&self) -> Color {
        self.raw("fg-disabled")
    }
    pub fn primary(&self) -> Color {
        self.raw("primary")
    }
    pub fn primary_hover(&self) -> Color {
        self.raw("primary-hover")
    }
    pub fn primary_active(&self) -> Color {
        self.raw("primary-active")
    }
    pub fn fg_on_primary(&self) -> Color {
        self.raw("fg-on-primary")
    }

    // Accent and attention.
    pub fn accent(&self) -> Color {
        self.raw("accent")
    }
    pub fn accent_solid(&self) -> Color {
        self.raw("accent-solid")
    }
    pub fn accent_soft(&self) -> Color {
        self.raw("accent-soft")
    }
    pub fn accent_on_soft(&self) -> Color {
        self.raw("accent-on-soft")
    }
    pub fn highlight(&self) -> Color {
        self.raw("highlight")
    }
    pub fn scrim(&self) -> Color {
        self.raw("scrim")
    }

    // Status and code.
    pub fn danger(&self) -> Color {
        self.raw("danger")
    }
    pub fn danger_soft(&self) -> Color {
        self.raw("danger-soft")
    }
    pub fn danger_on_soft(&self) -> Color {
        self.raw("danger-on-soft")
    }
    pub fn warning(&self) -> Color {
        self.raw("warning")
    }
    pub fn success(&self) -> Color {
        self.raw("success")
    }
    pub fn star(&self) -> Color {
        self.raw("star")
    }
    pub fn code_name(&self) -> Color {
        self.raw("code-name")
    }
    pub fn code_attr(&self) -> Color {
        self.raw("code-attr")
    }
    pub fn code_value(&self) -> Color {
        self.raw("code-value")
    }
    pub fn code_mark(&self) -> Color {
        self.raw("code-mark")
    }

    /// Account color for `tone` 1..=12; tones repeat after 12.
    pub fn account(&self, tone: usize) -> Color {
        let n = ((tone.max(1) - 1) % 12) + 1;
        self.raw(&format!("acct-{n}"))
    }

    /// Shadows for the card, popover and focus tokens, as Rune `Shadow` layers.
    pub fn shadow_card(&self) -> &[Shadow] {
        &self.shadow_card
    }
    pub fn shadow_popover(&self) -> &[Shadow] {
        &self.shadow_popover
    }
    pub fn shadow_focus(&self) -> &[Shadow] {
        &self.shadow_focus
    }

    pub fn focus_color(&self) -> Color {
        self.accent_solid()
    }
}

/// Rune `Color` channels are linear sRGB; tokens store gamma-encoded sRGB.
fn srgb_to_linear(channel: f64) -> f32 {
    let c = channel.clamp(0.0, 1.0);
    if c <= 0.04045 {
        (c / 12.92) as f32
    } else {
        ((c + 0.055) / 1.055).powf(2.4) as f32
    }
}

fn shadow_from_layer(layer: mailbox_tokens::shadow::Layer) -> Shadow {
    use mailbox_tokens::shadow::Layer;
    let color = |c: mailbox_tokens::color::Rgba| Color {
        r: srgb_to_linear(c.r),
        g: srgb_to_linear(c.g),
        b: srgb_to_linear(c.b),
        a: c.a as f32,
    };
    match layer {
        Layer::Ring { width, color: c } => Shadow {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            spread: width as f32,
            color: color(c),
            inset: false,
        },
        Layer::Highlight { y, color: c } => Shadow {
            x: 0.0,
            y: y as f32,
            blur: 0.0,
            spread: 0.0,
            color: color(c),
            inset: true,
        },
        Layer::Blur(blur) => Shadow {
            x: blur.x as f32,
            y: blur.y as f32,
            blur: blur.blur as f32,
            spread: blur.spread as f32,
            color: color(blur.color),
            inset: false,
        },
    }
}
