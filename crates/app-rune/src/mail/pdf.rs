//! Save as PDF through `mailbox_app_core::pdf_export` (`mailbox_render::write_pdf`).
//!
//! `state.rs` calls [`save_thread`] from the Save as PDF action after its save dialog returns a
//! path. The call runs on the app's service runtime, writes a partial file and renames it only
//! when the whole PDF is on disk, and returns the written file's URL.

use mailbox_app_core::pdf_export::{self, Failure, Request};
use mailbox_ui_rune::Palette;

use crate::state::State;

/// The URL of the saved PDF, or the failure kind.
pub fn save_thread(
    s: &State,
    path: &str,
    message_id: Option<&str>,
) -> Result<String, Failure> {
    let Some(service) = mailbox_app_core::service::started() else {
        return Err(Failure::Failed);
    };
    let thread = s
        .selected_thread
        .as_deref()
        .and_then(|id| id.parse::<i64>().ok())
        .ok_or(Failure::Failed)?;
    let message = message_id
        .and_then(|id| id.parse::<i64>().ok())
        .unwrap_or(-1);
    let look = look_for(s.palette());
    let request = Request {
        thread,
        message,
        file: path.to_owned(),
        look,
        font: "Geist".to_string(),
        size: (14.0 * s.text_scale).round() as i32,
        block_remote: true,
        allowed: s.allowed_image_senders.clone(),
        once: Vec::new(),
    };
    service.block_on(pdf_export::save(service, request))
}

/// A request for the current thread with the reader's image rules, ready for `Service::spawn`.
pub fn thread_request(s: &State, path: &str, message_id: Option<&str>) -> Option<Request> {
    let thread = s
        .selected_thread
        .as_deref()
        .and_then(|id| id.parse::<i64>().ok())?;
    Some(Request {
        thread,
        message: message_id
            .and_then(|id| id.parse::<i64>().ok())
            .unwrap_or(-1),
        file: path.to_owned(),
        look: look_for(s.palette()),
        font: "Geist".to_string(),
        size: (14.0 * s.text_scale).round() as i32,
        block_remote: true,
        allowed: s.allowed_image_senders.clone(),
        once: Vec::new(),
    })
}

/// A suggested file name for a thread subject.
pub fn suggested_name(subject: &str) -> String {
    pdf_export::pdf_filename(subject)
}

/// The CSS custom properties of the reader's look for the white print page.
pub fn look_for(p: &Palette) -> String {
    fn css(color: rune::Color) -> String {
        fn srgb(v: f32) -> u8 {
            let v = v.clamp(0.0, 1.0) as f64;
            let s = if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (s.clamp(0.0, 1.0) * 255.0).round() as u8
        }
        format!("#{:02x}{:02x}{:02x}", srgb(color.r), srgb(color.g), srgb(color.b))
    }
    format!(
        "--hb-surface:{};--hb-fg:{};--hb-muted:{};--hb-subtle:{};--hb-link:{};--hb-quote:{};--hb-hover:{};--hb-pressed:{};--hb-font:Geist;--hb-size:14px;--hb-line:20px;--hb-scheme:{};--hb-show:\"Show quoted text\"",
        css(p.surface_card()),
        css(p.fg()),
        css(p.fg_muted()),
        css(p.fg_subtle()),
        css(p.accent_solid()),
        css(p.line()),
        css(p.surface_hover()),
        css(p.surface_pressed()),
        if p.dark() { "dark" } else { "light" },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_has_all_reader_variables() {
        let p = Palette::load("dark");
        let look = look_for(&p);
        for key in [
            "--hb-surface",
            "--hb-fg",
            "--hb-muted",
            "--hb-subtle",
            "--hb-link",
            "--hb-quote",
            "--hb-hover",
            "--hb-pressed",
            "--hb-scheme",
            "--hb-show",
        ] {
            assert!(look.contains(key), "missing {key}");
        }
        assert_eq!(suggested_name("Hi: there?"), "Hi- there-.pdf");
    }
}
