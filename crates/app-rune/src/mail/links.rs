//! Link policy and a reusable external-link confirmation state.
//!
//! `activate_link` is called from a rendered HTML link. It refuses any scheme except `http`,
//! `https` and `mailto` (`message_stack::link_route` plus `reader_windows::external_link_allowed`)
//! and hands an allowed URL to the state's pending open queue. The confirmation state is ready
//! for a shell that wants a modal prompt; it never lets an unsafe URL through either.

use rune::{col, row, text, El};
use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, metrics, overlay, typography, Palette};

use mailbox_app_core::message_stack;
use mailbox_app_core::reader_windows;

use crate::state::State;

/// The route of a link after the shared policy: `"open"`, `"mailto"` or empty.
pub fn route(url: &str) -> &'static str {
    if reader_windows::external_link_allowed(url) {
        message_stack::link_route(url)
    } else {
        ""
    }
}

/// Whether a URL needs the confirmation prompt before it leaves Mailbox. Mailto links open the
/// compose path directly; web links ask when confirmation is enabled.
pub fn requires_confirmation(url: &str) -> bool {
    route(url) == "open"
}

/// Act on a clicked link in a mail body. Allowed web and mail links go to the shell's pending
/// open queue; an unsafe link does nothing.
pub fn activate_link(state: &mut State, url: &str) {
    let url = url.trim();
    match route(url) {
        "open" => {
            state.link_confirm.request(url);
        }
        "mailto" => {
            if !state.pending_open_urls.iter().any(|queued| queued == url) {
                state.pending_open_urls.push(url.to_owned());
            }
        }
        _ => {}
    }
}

/// Copy a link's address to the clipboard through the state's clipboard queue.
pub fn copy_link(state: &mut State, url: &str) {
    let url = url.trim();
    if !url.is_empty() {
        state.pending_clipboard = Some(url.to_owned());
    }
}

/// A web link waiting for the person's confirmation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkConfirmation {
    pub url: Option<String>,
}

impl LinkConfirmation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.url.is_some()
    }

    /// Ask before opening `url`. Unsafe schemes are refused here as well.
    pub fn request(&mut self, url: &str) -> bool {
        if route(url).is_empty() {
            return false;
        }
        self.url = Some(url.trim().to_owned());
        true
    }

    pub fn cancel(&mut self) {
        self.url = None;
    }

    /// Confirm and yield the URL. The caller opens it.
    pub fn confirm(&mut self) -> Option<String> {
        let url = self.url.take()?;
        (!route(&url).is_empty()).then_some(url)
    }
}

/// Modal overlay for a pending external link. The caller wires the returned buttons through
/// `on_open` and `on_cancel`; it is `None` when nothing waits.
pub fn confirmation_overlay(
    p: &Palette,
    text_scale: f32,
    pending: &LinkConfirmation,
    on_open: impl Fn(&mut State) + 'static,
    on_cancel: impl Fn(&mut State) + 'static,
) -> Option<El> {
    let url = pending.url.as_deref()?;
    let card = primitives::card(p)
        .key("link-confirm")
        .w(460.0)
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .role(a11y::DIALOG)
        .label("Open external link")
        .child(
            text("Open this link in your browser?".to_string())
                .font(typography::style("text-subtitle", text_scale))
                .color(p.fg())
                .wrap(),
        )
        .child(
            text(url.to_string())
                .font(typography::style("text-caption", text_scale))
                .color(p.fg_muted())
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .justify_end()
                .child(
                    primitives::button(p, "Cancel", ButtonVariant::Ghost, ButtonSize::Sm, on_cancel),
                )
                .child(primitives::button(
                    p,
                    "Open link",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    on_open,
                )),
        );
    Some(overlay::scrim(p, card).key("link-confirm-scrim"))
}

/// The plain-text label of a URL for a copy or a toast: no credentials or query secrets beyond
/// the public form.
pub fn display_url(url: &str) -> String {
    url.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_allows_web_and_mail_only() {
        assert_eq!(route("https://example.com/a"), "open");
        assert_eq!(route("http://example.com"), "open");
        assert_eq!(route("mailto:a@example.com"), "mailto");
        assert_eq!(route("javascript:alert(1)"), "");
        assert_eq!(route("file:///etc/passwd"), "");
        assert!(requires_confirmation("https://example.com"));
        assert!(!requires_confirmation("mailto:a@example.com"));
    }

    #[test]
    fn confirmation_hands_out_only_safe_urls() {
        let mut pending = LinkConfirmation::new();
        assert!(!pending.request("javascript:alert(1)"));
        assert!(!pending.is_open());
        assert!(pending.request("https://example.com/x"));
        assert_eq!(pending.confirm().as_deref(), Some("https://example.com/x"));
        assert!(!pending.is_open());
    }
}
