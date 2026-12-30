//! Account marks: the colored circle with the chosen Lucide icon inside, or the first letter.

use mailbox_ui_rune::{icons, metrics, typography, Palette};
use rune::{el, text, Color, El};

use crate::adapter::AccountSummary;

/// The first letter Mailbox shows when an account has no icon.
pub fn letter_for(name: &str, address: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .or_else(|| address.chars().find(|c| c.is_alphanumeric()))
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_string())
}

/// A colored account disc with the chosen icon inside, or the first letter.
pub fn mark(p: &Palette, tone: usize, icon: &str, letter: &str, size: f32) -> El {
    let glyph_color = p.page_ground();
    let icon_size = (size * 0.56).max(10.0);
    let glyph = if let Some(path) = mailbox_app_core::account_icons::path(icon) {
        icons::lucide_path(icon, path, icon_size, glyph_color)
    } else {
        text(letter.to_string())
            .font(typography::style("text-label-sm", 1.0))
            .color(glyph_color)
    };
    el()
        .size(size, size)
        .radius(size * 0.5)
        .center()
        .fill(p.account(tone))
        .child(glyph)
}

/// A mark for an account summary from the mail adapter.
pub fn for_summary(p: &Palette, account: &AccountSummary, size: f32) -> El {
    mark(
        p,
        account.tone as usize,
        &account.icon,
        &letter_for(&account.name, &account.address),
        size,
    )
}
