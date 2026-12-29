//! Rune views for the attachment previewer overlay and the compose attachment tray.

use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, typography};
use rune::{col, el, row, spacer, text, El, KeyEvent, Tx};

use super::{
    ActionState, Attachment, AttachmentContext, AttachmentHost, AttachmentKind, MailPreview,
    PreviewMode, PreviewPhase, PreviewState,
};

/// Builds the attachment previewer modal overlay. Returns a closed placeholder when no file is
/// open.
pub fn view<S: AttachmentHost + 'static>(s: &S, ctx: AttachmentContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let preview = &s.attachment_state().preview;
    if !preview.open {
        return el().key("attachment-preview-closed");
    }
    let Some(attachment) = preview.selected_attachment() else {
        return el().key("attachment-preview-closed");
    };

    let phase = preview.phase();
    let mode = preview.mode();
    let kind = attachment.kind;
    let name = attachment.name.clone();
    let size = attachment.size_text();
    let meta = attachment.facts();
    let multi = preview.attachments.len() > 1;
    let unavailable = matches!(phase, PreviewPhase::Offline | PreviewPhase::Gone);
    let zoomable = mode.is_zoomable() && phase == PreviewPhase::Ready;
    let idx = preview.selected;
    let actions = preview.actions();

    let mut bar = row()
        .key("attachment-toolbar")
        .w_full()
        .h(52.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .role(a11y::TOOLBAR)
        .label("Attachment preview")
        .child(icons::icon(kind.icon(), 16.0, p.fg_muted()))
        .child(
            text(name.clone())
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        );
    if !meta.is_empty() {
        bar = bar.child(
            text(meta)
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    if multi {
        bar = bar.child(
            text(format!("{} of {}", preview.selected + 1, preview.attachments.len()))
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    if zoomable {
        bar = bar
            .child(
                primitives::icon_button(
                    p,
                    "zoom-out",
                    "Zoom out",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.zoom_out_attachment();
                    },
                )
                .help("Zoom out (-)"),
            )
            .child(
                text(preview.zoom_label())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            )
            .child(
                primitives::icon_button(
                    p,
                    "zoom-in",
                    "Zoom in",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.zoom_in_attachment();
                    },
                )
                .help("Zoom in (+)"),
            )
            .child(
                primitives::icon_button(
                    p,
                    "fit",
                    "Fit to window",
                    preview.is_fit(),
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.fit_attachment();
                    },
                )
                .help("Fit to window (0)"),
            );
    }
    if mode == PreviewMode::Image && phase == PreviewPhase::Ready {
        bar = bar
            .child(
                primitives::icon_button(
                    p,
                    "refresh",
                    "Rotate image",
                    preview.rotation_degrees() != 0,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.rotate_image_attachment();
                    },
                )
                .help("Rotate image (R)"),
            )
            .child(
                text(preview.rotation_label())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            );
    }
    bar = bar
        .child(
            primitives::icon_button(
                p,
                "keyboard",
                "Keyboard shortcuts",
                preview.shortcuts_open,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.toggle_shortcuts_attachment();
                },
            )
            .help("Keyboard shortcuts (?)"),
        )
        .child(
            primitives::button_with_icon(
                p,
                "download",
                if actions.save == ActionState::Pending {
                    "Saving…"
                } else {
                    "Save"
                },
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.save_attachment(idx);
                },
            )
            .disabled(!actions.save.is_enabled())
            .opacity(if actions.save.is_enabled() { 1.0 } else { 0.55 })
            .help("Save (S)"),
        );
    if actions.save_all.is_visible() {
        bar = bar.child(
            primitives::button(
                p,
                "Save all",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.save_all_attachments();
                },
            )
            .disabled(!actions.save_all.is_enabled())
            .opacity(if actions.save_all.is_enabled() { 1.0 } else { 0.55 })
            .help("Save all files"),
        );
    }
    let copy_state = if kind == AttachmentKind::Image {
        actions.copy_image
    } else {
        actions.copy
    };
    if copy_state.is_visible() {
        let copy_label = if kind == AttachmentKind::Image {
            "Copy image"
        } else {
            "Copy"
        };
        bar = bar.child(
            primitives::icon_button(
                p,
                "copy",
                copy_label,
                false,
                ButtonSize::Sm,
                move |state: &mut S| {
                    if kind == AttachmentKind::Image {
                        let _ = state.copy_image(idx);
                    } else {
                        let _ = state.copy_attachment(idx);
                    }
                },
            )
            .disabled(!copy_state.is_enabled())
            .opacity(if copy_state.is_enabled() { 1.0 } else { 0.55 })
            .help(copy_label),
        );
    }
    if actions.open.is_visible() {
        bar = bar
            .child(
                primitives::icon_button(
                    p,
                    "external",
                    "Open in app",
                    false,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.open_attachment(idx, false);
                    },
                )
                .disabled(!actions.open.is_enabled())
                .opacity(if actions.open.is_enabled() { 1.0 } else { 0.55 })
                .help("Open in app"),
            )
            .child(
                primitives::icon_button(
                    p,
                    "more",
                    "Open with…",
                    false,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.open_with(idx);
                    },
                )
                .disabled(!actions.open_with.is_enabled())
                .opacity(if actions.open_with.is_enabled() { 1.0 } else { 0.55 })
                .help("Open with chooser"),
            );
    }
    if actions.show_in_folder.is_visible() {
        bar = bar.child(
            primitives::icon_button(
                p,
                "folder",
                "Show in folder",
                false,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.show_in_folder(idx);
                },
            )
            .disabled(!actions.show_in_folder.is_enabled())
            .opacity(if actions.show_in_folder.is_enabled() { 1.0 } else { 0.55 })
            .help("Show in folder"),
        );
    }
    if actions.retry.is_visible() {
        bar = bar.child(
            primitives::button(
                p,
                "Try again",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.retry_attachment(idx);
                },
            )
            .disabled(!actions.retry.is_enabled())
            .opacity(if actions.retry.is_enabled() { 1.0 } else { 0.55 })
            .help("Try again"),
        );
    }
    if actions.cancel.is_visible() {
        bar = bar.child(
            primitives::button(
                p,
                "Cancel",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.cancel_attachment(idx);
                },
            )
            .help("Cancel transfer"),
        );
    }
    if multi {
        bar = bar
            .child(
                primitives::icon_button(
                    p,
                    "chevron-left",
                    "Previous file",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.previous_attachment();
                    },
                )
                .help("Previous file (Left)"),
            )
            .child(
                primitives::icon_button(
                    p,
                    "chevron-right",
                    "Next file",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.next_attachment();
                    },
                )
                .help("Next file (Right)"),
            );
    }
    bar = bar.child(
        primitives::icon_button(
            p,
            "x",
            "Close preview",
            false,
            ButtonSize::Md,
            |state: &mut S| state.close_attachment_preview(),
        )
        .help("Close preview (Esc)"),
    );

    let body = content::<S>(&ctx, preview, attachment, phase, mode, &size);
    let mut footer = row()
        .key("attachment-footer")
        .w_full()
        .min_h(48.0)
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .role(a11y::TOOLBAR)
        .label("Preview controls");
    if mode == PreviewMode::Pdf && phase == PreviewPhase::Ready {
        footer = footer
            .child(
                primitives::icon_button(
                    p,
                    "chevron-left",
                    "Previous page",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.previous_page_attachment();
                    },
                )
                .help("Previous page (PageUp)"),
            )
            .child(
                text(preview.page_label())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            )
            .child(
                primitives::icon_button(
                    p,
                    "chevron-right",
                    "Next page",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.next_page_attachment();
                    },
                )
                .help("Next page (PageDown)"),
            );
    }
    if mode.is_media() && phase == PreviewPhase::Ready {
        let share = preview.media_position_share().clamp(0.0, 1.0);
        footer = footer
            .child(
                primitives::icon_button(
                    p,
                    "chevron-left",
                    "Back 5 seconds",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.seek_media_attachment(-5_000);
                    },
                )
                .help("Back 5 seconds ([)"),
            )
            .child(
                primitives::icon_button(
                    p,
                    if preview.media.playing { "pause" } else { "play" },
                    preview.media_play_label(),
                    preview.media.playing,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.toggle_media_attachment();
                    },
                )
                .help("Play or pause (Space)"),
            )
            .child(
                row()
                    .key("attachment-media-progress")
                    .w(160.0)
                    .h(4.0)
                    .radius(2.0)
                    .fill(p.control_off())
                    .child(
                        el()
                            .h(4.0)
                            .w((160.0 * share).max(2.0))
                            .radius(2.0)
                            .fill(p.fg()),
                    ),
            )
            .child(
                text(preview.media_time_label())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            )
            .child(
                primitives::icon_button(
                    p,
                    "chevron-right",
                    "Forward 5 seconds",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.seek_media_attachment(5_000);
                    },
                )
                .help("Forward 5 seconds (])"),
            )
            .child(
                primitives::icon_button(
                    p,
                    "volume",
                    if preview.media.muted { "Unmute" } else { "Mute" },
                    preview.media.muted,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.toggle_mute_attachment();
                    },
                )
                .help("Mute or unmute"),
            );
    }
    if mode == PreviewMode::Text && phase == PreviewPhase::Ready {
        footer = footer.child(
            primitives::button(
                p,
                if preview.wrap_text {
                    "Wrap lines on"
                } else {
                    "Wrap lines off"
                },
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.toggle_wrap_attachment();
                },
            )
            .role("switch")
            .checked(preview.wrap_text)
            .help("Wrap lines (W)"),
        );
    }
    if mode == PreviewMode::Image && phase == PreviewPhase::Ready {
        footer = footer.child(
            text(format!(
                "{} · {}",
                preview.rotation_label(),
                preview.zoom_label()
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle()),
        );
    }
    footer = footer.child(spacer()).child(
        text(format!("{} · {}", kind.label(), size))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle()),
    );

    let mut panel = col()
        .key("attachment-preview")
        .w_frac(0.85)
        .min_w(420.0)
        .max_w(1040.0)
        .h_frac(0.85)
        .min_h(360.0)
        .fill(p.surface_raised())
        .radius(metrics::radius::XL)
        .clip_rounded(metrics::radius::XL)
        .border(1.0, p.line())
        .role(a11y::DIALOG)
        .label(format!(
            "Preview, {}{}",
            name,
            if multi {
                format!(", {} of {}", preview.selected + 1, preview.attachments.len())
            } else {
                String::new()
            }
        ))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .on_key(|state: &mut S, event: &KeyEvent, _tx: &mut Tx| {
            state.attachment_state_mut().preview.handle_key(event)
        })
        .modal(true, |state: &mut S| {
            state.close_attachment_preview();
        })
        .child(bar)
        .child(primitives::separator(p))
        .child(body);
    if preview.shortcuts_open {
        panel = panel.child(primitives::separator(p)).child(shortcuts_panel::<S>(ctx, preview));
    }
    if let Some(toast) = &preview.toast {
        panel = panel.child(
            row()
                .key("attachment-toast")
                .w_full()
                .px(metrics::space::S4)
                .py(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .fill(p.accent_soft())
                .role(a11y::STATUS)
                .label(toast.clone())
                .child(icons::icon("info", 14.0, p.accent_on_soft()))
                .child(
                    text(toast.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.accent_on_soft())
                        .wrap(),
                ),
        );
    }
    panel = panel.child(primitives::separator(p)).child(footer);
    overlay::scrim(p, primitives::apply_shadow(panel, p.shadow_popover()))
}

fn shortcuts_panel<S: AttachmentHost + 'static>(
    ctx: AttachmentContext<'_>,
    preview: &PreviewState,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mut panel = col()
        .key("attachment-shortcuts")
        .w_full()
        .px(metrics::space::S4)
        .py(metrics::space::S3)
        .gap(metrics::space::S2)
        .role(a11y::GROUP)
        .label("Keyboard shortcuts");
    for (keys, label) in preview.shortcut_rows() {
        panel = panel.child(
            row()
                .w_full()
                .gap(metrics::space::S3)
                .center_y()
                .child(primitives::kbd(p, keys, scale))
                .child(
                    text(label.to_string())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                ),
        );
    }
    panel.child(
        row()
            .w_full()
            .justify_end()
            .child(primitives::button(
                p,
                "Close shortcuts",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.toggle_shortcuts_attachment();
                },
            )),
    )
}

fn content<S: AttachmentHost + 'static>(
    ctx: &AttachmentContext<'_>,
    preview: &PreviewState,
    attachment: &Attachment,
    phase: PreviewPhase,
    mode: PreviewMode,
    size: &str,
) -> El {
    if phase != PreviewPhase::Ready {
        return phase_card::<S>(ctx, preview, attachment, phase, size);
    }
    match mode {
        PreviewMode::Image => image_view(ctx, preview, attachment),
        PreviewMode::Text => text_view(ctx, preview, attachment),
        PreviewMode::Pdf => pdf_view(ctx, preview, attachment),
        PreviewMode::Audio | PreviewMode::Video => media_view(ctx, preview, attachment, mode),
        PreviewMode::Mail => mail_view(ctx, preview),
        PreviewMode::Unsupported => {
            phase_card::<S>(ctx, preview, attachment, PreviewPhase::Unsupported, size)
        }
    }
}

fn image_view(ctx: &AttachmentContext<'_>, preview: &PreviewState, attachment: &Attachment) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let (width, height) = attachment
        .info
        .as_ref()
        .filter(|info| info.width > 0 && info.height > 0)
        .map(|info| (info.width, info.height))
        .unwrap_or((800, 600));
    let rotated = preview.rotation_degrees() % 180 != 0;
    let (display_w, display_h) = if rotated {
        (height, width)
    } else {
        (width, height)
    };
    let ratio = display_w as f32 / display_h.max(1) as f32;
    let max_w = 640.0;
    let max_h = 420.0;
    let (base_w, base_h) = if ratio >= max_w / max_h {
        (max_w, max_w / ratio)
    } else {
        (max_h * ratio, max_h)
    };
    let box_w = (base_w * preview.zoom).clamp(80.0, 900.0);
    let box_h = (base_h * preview.zoom).clamp(60.0, 700.0);
    let image_box = match attachment
        .decoded_image
        .as_ref()
        .filter(|decoded| decoded.is_valid())
    {
        Some(decoded) => {
            let pixels = rune::Pixels::from_rgba(decoded.width, decoded.height, decoded.rgba.clone());
            el()
                .key("attachment-image-box")
                .w(box_w)
                .h(box_h)
                .radius(metrics::radius::MD)
                .clip_rounded(metrics::radius::MD)
                .pixels(&pixels)
        }
        None => {
            let mut placeholder = col()
                .key("attachment-image-placeholder")
                .center()
                .gap(metrics::space::S2)
                .child(icons::icon("image", 48.0, p.fg_subtle()))
                .child(
                    text(format!("{width} × {height}"))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                );
            if let Some(path) = attachment.local_path.as_ref() {
                placeholder = placeholder.child(
                    text(path.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .truncate(),
                );
            } else if let Some(bytes) = attachment.bytes.as_ref() {
                placeholder = placeholder.child(
                    text(format!("{} bytes ready", bytes.len()))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle()),
                );
            }
            el()
                .key("attachment-image-box")
                .w(box_w)
                .h(box_h)
                .radius(metrics::radius::MD)
                .fill(p.surface_card())
                .border(1.0, p.line())
                .center()
                .child(placeholder)
        }
    };
    let mut stage = col()
        .key("attachment-image-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(metrics::space::S6)
        .gap(metrics::space::S2)
        .role("img")
        .label(format!("Image preview of {}", attachment.name))
        .child(image_box)
        .child(
            text(format!(
                "{} · {} · {}",
                preview.zoom_label(),
                preview.rotation_label(),
                if attachment.decoded_image.is_some() {
                    "Decoded image"
                } else {
                    "Placeholder"
                }
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle()),
        );
    if attachment.format.eq_ignore_ascii_case("GIF")
        || attachment.format.eq_ignore_ascii_case("WebP")
    {
        stage = stage.child(
            text("Animated image")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    stage
}

fn text_view(ctx: &AttachmentContext<'_>, preview: &PreviewState, attachment: &Attachment) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let style = if attachment.kind == AttachmentKind::Code {
        "mono-key"
    } else {
        "text-body"
    };
    let body = if preview.text.is_empty() {
        "No text to show.".to_string()
    } else {
        preview.text.clone()
    };
    let mut content = text(body)
        .key("attachment-text-content")
        .w_full()
        .font(typography::style(style, scale))
        .color(p.fg());
    content = if preview.wrap_text {
        content.wrap()
    } else {
        content.nowrap()
    };
    let mut page = col()
        .key("attachment-text-page")
        .w_full()
        .padding(metrics::space::S6)
        .gap(metrics::space::S2)
        .child(content);
    if preview.text_cut {
        page = page.child(
            text("Showing the first part of this file.")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
        );
    }
    lists::vertical_scroll()
        .key("attachment-text-scroll")
        .child(page)
}

fn pdf_view(
    ctx: &AttachmentContext<'_>,
    preview: &PreviewState,
    attachment: &Attachment,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    col()
        .key("attachment-pdf-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(metrics::space::S6)
        .gap(metrics::space::S2)
        .role("document")
        .label(format!("PDF placeholder, {}", preview.page_label()))
        .child(
            el()
                .key("attachment-pdf-page")
                .w(460.0)
                .h(340.0)
                .radius(metrics::radius::SM)
                .fill(p.surface_card())
                .border(1.0, p.line())
                .center()
                .child(
                    col()
                        .center()
                        .gap(metrics::space::S2)
                        .child(icons::icon("file", 40.0, p.fg_subtle()))
                        .child(
                            text(preview.page_label())
                                .font(typography::style("text-label", scale))
                                .color(p.fg_muted()),
                        )
                        .child(
                            text("PDF page preview")
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle()),
                        ),
                ),
        )
        .child(
            text(format!("{} · {}", attachment.facts(), preview.zoom_label()))
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        )
}

fn media_view(
    ctx: &AttachmentContext<'_>,
    preview: &PreviewState,
    attachment: &Attachment,
    mode: PreviewMode,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let video = mode == PreviewMode::Video;
    let surface_label = if video {
        "Video playback surface"
    } else {
        "Audio playback surface"
    };
    let mut stage = col()
        .key("attachment-media-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .role("group")
        .label(format!("{} for {}", surface_label, attachment.name))
        .child(
            el()
                .key("attachment-media-surface")
                .w(420.0)
                .h(220.0)
                .radius(metrics::radius::LG)
                .fill(p.surface_card())
                .border(1.0, p.line())
                .center()
                .child(icons::icon(
                    if preview.media.playing {
                        "pause"
                    } else if video {
                        "play"
                    } else {
                        "volume"
                    },
                    48.0,
                    p.fg_subtle(),
                )),
        )
        .child(
            text(format!(
                "{} · {}",
                surface_label,
                preview.media.time_label()
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle()),
        );
    if preview.media.muted {
        stage = stage.child(
            text("Muted")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    stage
}

fn mail_view(ctx: &AttachmentContext<'_>, preview: &PreviewState) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let mail = preview.mail.clone().unwrap_or_else(|| MailPreview {
        from: "Unknown sender".to_string(),
        to: String::new(),
        cc: String::new(),
        subject: "Attached message".to_string(),
        date: String::new(),
        body: preview.text.clone(),
        headers: Vec::new(),
    });
    let mut page = col()
        .key("attachment-mail-page")
        .w_full()
        .padding(metrics::space::S6)
        .gap(metrics::space::S2)
        .child(
            text(mail.subject.clone())
                .key("attachment-mail-subject")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg())
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(icons::icon("mail", 16.0, p.fg_muted()))
                .child(
                    text(format!("From: {}", mail.from))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted())
                        .truncate()
                        .grow(1.0),
                ),
        );
    if !mail.to.is_empty() {
        page = page.child(
            text(format!("To: {}", mail.to))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    }
    if !mail.cc.is_empty() {
        page = page.child(
            text(format!("Cc: {}", mail.cc))
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted())
                .wrap(),
        );
    }
    if !mail.date.is_empty() {
        page = page.child(
            text(mail.date.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    if mail.subject.trim().is_empty() {
        page = page.child(
            text("No subject")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    page = page
        .child(primitives::separator(p))
        .child(
            text(mail.body)
                .font(typography::style("text-body", scale))
                .color(p.fg())
                .wrap(),
        );
    lists::vertical_scroll()
        .key("attachment-mail-scroll")
        .child(page)
}

fn phase_card<S: AttachmentHost + 'static>(
    ctx: &AttachmentContext<'_>,
    preview: &PreviewState,
    attachment: &Attachment,
    phase: PreviewPhase,
    size: &str,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let name = attachment.name.clone();
    let idx = preview.selected;
    if phase == PreviewPhase::Loading {
        let share = attachment.progress.unwrap_or(0.0).clamp(0.0, 1.0);
        let percent = (share * 100.0).round() as i32;
        let label = if attachment.progress.is_some() {
            format!("Downloading · {percent}%")
        } else {
            "Downloading…".to_string()
        };
        let mut loading = col()
            .key("attachment-loading")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .padding(metrics::space::S8)
            .gap(metrics::space::S3)
            .role(a11y::STATUS)
            .label(format!("Downloading {name}"))
            .child(icons::icon(attachment.kind.icon(), 40.0, p.fg_muted()))
            .child(
                row()
                    .key("attachment-progress")
                    .w(240.0)
                    .h(2.0)
                    .radius(1.0)
                    .fill(p.control_off())
                    .child(
                        el().h(2.0)
                            .w((240.0 * share).max(2.0))
                            .radius(1.0)
                            .fill(p.accent_solid()),
                    ),
            )
            .child(
                text(label)
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted()),
            );
        if preview.actions_for(idx).cancel.is_visible() {
            loading = loading.child(
                primitives::button(
                    p,
                    "Cancel",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.cancel_attachment(idx);
                    },
                )
                .help("Cancel transfer"),
            );
        }
        return loading;
    }
    let sentence = phase.sentence(size, &preview.retry_at);
    let named = matches!(
        phase,
        PreviewPhase::Unsupported | PreviewPhase::Blocked | PreviewPhase::TooLarge
    );
    let tone = match phase {
        PreviewPhase::Failed | PreviewPhase::CannotRead => p.danger(),
        PreviewPhase::Busy => p.warning(),
        _ => p.fg_muted(),
    };
    let mut inner = col()
        .key("attachment-card")
        .max_w(420.0)
        .gap(metrics::space::S2)
        .items_center()
        .role(a11y::STATUS)
        .label(sentence.clone())
        .child(icons::icon(
            phase.icon(attachment.kind),
            if named { 40.0 } else { 28.0 },
            tone,
        ));
    if named {
        inner = inner
            .child(
                text(name)
                    .font(typography::style("text-subtitle", scale))
                    .color(p.fg())
                    .truncate(),
            )
            .child(
                text(format!("{} · {}", attachment.kind.label(), attachment.facts()))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
    }
    inner = inner.child(
        text(sentence)
            .font(typography::style("text-body", scale))
            .color(p.fg_muted())
            .wrap(),
    );
    if let Some(actions) = phase_actions::<S>(ctx, preview, attachment, phase) {
        inner = inner
            .child(spacer().h(metrics::space::S2))
            .child(actions);
    }
    col().key("attachment-phase-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(metrics::space::S8)
        .child(inner)
}

fn phase_actions<S: AttachmentHost + 'static>(
    ctx: &AttachmentContext<'_>,
    preview: &PreviewState,
    attachment: &Attachment,
    phase: PreviewPhase,
) -> Option<El> {
    let p = ctx.palette;
    let idx = preview.selected;
    let actions_state = preview.actions_for(idx);
    let runs = attachment.runs_code();
    let mut actions = row()
        .key("attachment-card-actions")
        .gap(metrics::space::S2)
        .justify_center();
    let mut any = false;
    let download = || {
        primitives::button(
            p,
            "Download and preview",
            ButtonVariant::Primary,
            ButtonSize::Sm,
            move |state: &mut S| {
                let _ = state.download_attachment(idx);
            },
        )
    };
    let save = || {
        primitives::button(
            p,
            "Save",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            move |state: &mut S| {
                let _ = state.save_attachment(idx);
            },
        )
    };
    let open = |primary: bool| {
        primitives::button(
            p,
            "Open in app",
            if primary {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            move |state: &mut S| {
                let _ = state.open_attachment(idx, false);
            },
        )
    };
    match phase {
        PreviewPhase::Failed | PreviewPhase::Offline => {
            if actions_state.retry.is_visible() {
                any = true;
                actions = actions.child(
                    primitives::button(
                        p,
                        "Try again",
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        move |state: &mut S| {
                            let _ = state.retry_attachment(idx);
                        },
                    )
                    .disabled(!actions_state.retry.is_enabled()),
                );
            }
            if actions_state.save.is_visible() {
                any = true;
                actions = actions.child(save());
            }
            if actions_state.show_in_folder.is_visible() {
                any = true;
                actions = actions.child(primitives::button(
                    p,
                    "Show in folder",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.show_in_folder(idx);
                    },
                ));
            }
        }
        PreviewPhase::TooLarge => {
            any = true;
            actions = actions.child(download());
            actions = actions.child(save());
            if !runs {
                actions = actions.child(open(false));
            }
        }
        PreviewPhase::ImageTooLarge => {
            if !runs {
                any = true;
                actions = actions.child(open(true));
            }
        }
        PreviewPhase::Blocked => {
            any = true;
            actions = actions.child(primitives::button(
                p,
                "Save",
                ButtonVariant::Primary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.save_attachment(idx);
                },
            ));
        }
        PreviewPhase::CannotRead | PreviewPhase::NoPlayer => {
            if !runs {
                any = true;
                actions = actions.child(open(false));
            }
            any = true;
            actions = actions.child(save());
        }
        PreviewPhase::Unsupported => {
            if !runs {
                any = true;
                actions = actions.child(open(true));
                actions = actions.child(primitives::button(
                    p,
                    "Open with…",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.open_with(idx);
                    },
                ));
            }
            any = true;
            actions = actions.child(save());
        }
        _ => {}
    }
    any.then_some(actions)
}
