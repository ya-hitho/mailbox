//! Token-driven UI kit checks that do not need a window.

use mailbox_ui_rune::icons;
use mailbox_ui_rune::motion;
use mailbox_ui_rune::palette::{Layout, Palette};
use mailbox_ui_rune::typography;

#[test]
fn from_colors_carries_layout_and_layout_colors() {
    use std::collections::BTreeMap;

    let base = Palette::load("dark");
    let islands = Palette::from_colors(
        "custom",
        true,
        Layout::Islands,
        BTreeMap::from([
            ("chrome".into(), base.raw("chrome")),
            ("island".into(), base.raw("island")),
            ("inverted-chrome".into(), base.raw("inverted-chrome")),
            ("inverted-island".into(), base.raw("inverted-island")),
        ]),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let inverted = islands.clone().with_layout(Layout::Inverted);
    assert_eq!(islands.layout(), Layout::Islands);
    assert_eq!(inverted.layout(), Layout::Inverted);
    assert!(islands.is_islands() && !islands.is_inverted());
    assert!(inverted.is_islands() && inverted.is_inverted());
    assert_eq!(islands.island(), base.raw("island"));
    assert_eq!(inverted.island(), base.raw("inverted-island"));
    assert_ne!(
        format!("{:?}", islands.chrome()),
        format!("{:?}", inverted.chrome())
    );
    assert_ne!(
        format!("{:?}", islands.island()),
        format!("{:?}", inverted.island())
    );
}

#[test]
fn dark_and_light_palettes_resolve_their_own_tokens() {
    let dark = Palette::load("dark");
    let light = Palette::load("light");
    assert_eq!(dark.theme_id(), "dark");
    assert_eq!(light.theme_id(), "light");
    assert_ne!(format!("{:?}", dark.canvas()), format!("{:?}", light.canvas()));
    assert_ne!(format!("{:?}", dark.fg()), format!("{:?}", light.fg()));
    assert_eq!(dark.layout(), Layout::Classic);
    assert_eq!(dark.with_layout(Layout::Islands).layout(), Layout::Islands);
    assert_eq!(Layout::parse("inverted"), Layout::Inverted);
    assert_eq!(Layout::Classic.next(), Layout::Islands);
    assert_eq!(Layout::Islands.next(), Layout::Inverted);
    assert_eq!(Layout::Inverted.next(), Layout::Classic);
}

#[test]
fn dark_canvas_is_a_linear_near_black() {
    let dark = Palette::load("dark");
    let c = dark.canvas();
    assert!(c.r < 0.02 && c.g < 0.02 && c.b < 0.02, "canvas must be dark linear {c:?}");
    let light = Palette::load("light");
    let l = light.canvas();
    assert!(l.r > 0.9 && l.g > 0.9 && l.b > 0.9, "light canvas must be white linear {l:?}");
}

#[test]
fn unknown_theme_falls_back_and_account_dots_cycle() {
    let fallback = Palette::load("does-not-exist");
    assert!(!fallback.theme_id().is_empty());
    let dark = Palette::load("dark");
    assert!(format!("{:?}", dark.account(1)) != format!("{:?}", dark.account(2)));
    assert_eq!(format!("{:?}", dark.account(1)), format!("{:?}", dark.account(13)));
}

#[test]
fn bundled_type_styles_scale_with_text_size() {
    let normal = typography::style("text-body", 1.0);
    let large = typography::style("text-body", 1.125);
    let small = typography::style("text-body", 0.92);
    assert!(large.size > normal.size);
    assert!(small.size < normal.size);
    assert_eq!(typography::FAMILIES.0, "Geist");
    assert_eq!(typography::FAMILIES.1, "Geist Mono");
    assert_eq!(typography::FONTS.len(), 6);
}

#[test]
fn core_icons_exist_and_unknown_icons_are_rejected() {
    for name in ["pencil", "inbox", "star", "send", "file", "archive", "paperclip", "search", "settings", "calendar"] {
        assert!(icons::exists(name), "missing icon {name}");
    }
    assert!(!icons::exists("not-an-icon"));
}

#[test]
fn motion_scales_and_clamps() {
    assert_eq!(motion::scaled(180.0, 1.0), 180.0);
    assert_eq!(motion::scaled(180.0, 0.5), 90.0);
    assert_eq!(motion::scaled(180.0, 0.0), 0.0);
    assert_eq!(motion::fade(120.0, 1.0), 120.0);
    assert!(motion::fade(120.0, 0.5) <= 120.0);
}
