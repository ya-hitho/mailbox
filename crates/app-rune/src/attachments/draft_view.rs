//! Rune views for the draft attachment previewer and compose tray rows.

use mailbox_ui_rune::primitives::{self, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, metrics, overlay, typography};
use rune::{col, el, row, spacer, text, El, KeyEvent, Tx};

use super::{
    AttachmentContext, AttachmentHost, DraftAttachmentPreviewState, DraftCopyPhase, PreviewMode,
};

/// Builds the draft attachment preview overlay. Returns a closed placeholder when no draft file
/// is open.
pub fn draft_view<S: AttachmentHost + 'static>(s: &S, ctx: AttachmentContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let draft = &s.attachment_state().draft_preview;
    if !draft.open {
        return el().key("draft-preview-closed");
    }
    let Some(item) = draft.current() else {
        return el().key("draft-preview-closed");
    };
    let idx = draft.selected;
    let multi = draft.attachments.len() > 1;
    let kind = item.kind;
    let name = item.name.clone();
    let warning = draft.warning();
    let blocked = item.runs_code();
    let has_copy = item.copy_phase == DraftCopyPhase::Ready;

    let mut bar = row()
        .key("draft-toolbar")
        .w_full()
        .h(52.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .role(a11y::TOOLBAR)
        .label("Draft attachment preview")
        .child(icons::icon(kind.icon(), 16.0, p.fg_muted()))
        .child(
            text(name.clone())
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .truncate()
                .grow(1.0),
        )
        .child(
            text(item.facts())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    if multi {
        bar = bar.child(
            text(format!("{} of {}", draft.selected + 1, draft.attachments.len()))
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    if matches!(draft.mode(), PreviewMode::Image | PreviewMode::Pdf | PreviewMode::Text) {
        bar = bar
            .child(
                primitives::icon_button(
                    p,
                    "zoom-out",
                    "Zoom out",
                    false,
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.draft_zoom_out();
                    },
                )
                .help("Zoom out (-)"),
            )
            .child(
                text(draft.zoom_label())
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
                        let _ = state.draft_zoom_in();
                    },
                )
                .help("Zoom in (+)"),
            )
            .child(
                primitives::icon_button(
                    p,
                    "fit",
                    "Fit to window",
                    draft.is_fit(),
                    ButtonSize::Sm,
                    |state: &mut S| {
                        let _ = state.draft_fit();
                    },
                )
                .help("Fit to window (0)"),
            );
    }
    if draft.mode() == PreviewMode::Image {
        bar = bar.child(
            primitives::icon_button(
                p,
                "refresh",
                "Rotate image",
                draft.rotation != 0,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.draft_rotate();
                },
            )
            .help("Rotate image (R)"),
        );
    }
    bar = bar
        .child(
            primitives::icon_button(
                p,
                "keyboard",
                "Keyboard shortcuts",
                draft.shortcuts_open,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.draft_toggle_shortcuts();
                },
            )
            .help("Keyboard shortcuts (?)"),
        )
        .child(
            primitives::button_with_icon(
                p,
                "download",
                "Save",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.draft_save(idx);
                },
            )
            .help("Save"),
        );
    if multi {
        bar = bar.child(
            primitives::button(
                p,
                "Save all",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |state: &mut S| {
                    let _ = state.draft_save_all();
                },
            )
            .help("Save all draft files"),
        );
    }
    if !blocked {
        bar = bar
            .child(
                primitives::icon_button(
                    p,
                    "external",
                    "Open in app",
                    false,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.draft_open(idx, false);
                    },
                )
                .disabled(!has_copy)
                .opacity(if has_copy { 1.0 } else { 0.55 })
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
                        let _ = state.draft_open_with(idx);
                    },
                )
                .disabled(!has_copy)
                .opacity(if has_copy { 1.0 } else { 0.55 })
                .help("Open with chooser"),
            );
    }
    bar = bar
        .child(
            primitives::icon_button(
                p,
                "copy",
                "Copy",
                false,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.draft_copy(idx);
                },
            )
            .help("Copy"),
        );
    if item.local_path.is_some() {
        bar = bar.child(
            primitives::icon_button(
                p,
                "folder",
                "Show in folder",
                false,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.draft_show_in_folder(idx);
                },
            )
            .help("Show in folder"),
        );
    }
    bar = bar
        .child(
            primitives::icon_button(
                p,
                "trash",
                "Remove attachment",
                false,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.draft_remove(idx);
                },
            )
            .help("Remove attachment (Delete)"),
        );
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
                        let _ = state.draft_previous();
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
                        let _ = state.draft_next();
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
            |state: &mut S| state.close_draft_preview(),
        )
        .help("Close preview (Esc)"),
    );

    let mut body = col()
        .key("draft-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(metrics::space::S6)
        .gap(metrics::space::S3);
    if let Some(warning) = warning {
        body = body.child(
            row()
                .key("draft-warning")
                .w_full()
                .gap(metrics::space::S2)
                .px(metrics::space::S3)
                .py(metrics::space::S2)
                .radius(metrics::radius::MD)
                .fill(p.surface_card())
                .border(1.0, p.warning())
                .role("alert")
                .label(warning.clone())
                .child(icons::icon("shield", 16.0, p.warning()))
                .child(
                    text(warning)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg())
                        .wrap(),
                ),
        );
    }
    body = body.child(
        row()
            .key("draft-copy-phase")
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .role(a11y::STATUS)
            .label(draft.phase_label())
            .child(icons::icon(
                if has_copy { "check" } else { "clock" },
                14.0,
                if has_copy { p.success() } else { p.fg_muted() },
            ))
            .child(
                text(draft.phase_label())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            ),
    );
    if let Some(error) = item.error.as_ref() {
        body = body.child(
            text(error.clone())
                .font(typography::style("text-caption", scale))
                .color(p.danger())
                .wrap(),
        );
    }
    body = body.child(draft_content(ctx, draft, item));
    if draft.shortcuts_open {
        let mut shortcuts = col()
            .key("draft-shortcuts")
            .w_full()
            .gap(metrics::space::S1)
            .role(a11y::GROUP)
            .label("Keyboard shortcuts");
        for (keys, label) in draft.shortcut_rows() {
            shortcuts = shortcuts.child(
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
        body = body.child(shortcuts);
    }
    if let Some(toast) = &draft.toast {
        body = body.child(
            row()
                .key("draft-toast")
                .w_full()
                .gap(metrics::space::S2)
                .px(metrics::space::S3)
                .py(metrics::space::S2)
                .radius(metrics::radius::MD)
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

    let mut panel = col()
        .key("draft-preview")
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
        .label(format!("Preview draft attachment, {name}"))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .on_key(|state: &mut S, event: &KeyEvent, _tx: &mut Tx| {
            state
                .attachment_state_mut()
                .draft_preview
                .handle_key(event)
        })
        .modal(true, |state: &mut S| {
            state.close_draft_preview();
        })
        .child(bar)
        .child(primitives::separator(p))
        .child(body);
    let footer = row()
        .key("draft-footer")
        .w_full()
        .h(44.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .role(a11y::TOOLBAR)
        .label("Draft preview info")
        .child(
            text(format!("{} · {}", kind.label(), item.size_text()))
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        )
        .child(spacer())
        .child(
            text(draft.phase_label())
                .font(typography::style("text-caption", scale))
                .color(p.fg_muted()),
        );
    panel = panel.child(primitives::separator(p)).child(footer);
    overlay::scrim(p, primitives::apply_shadow(panel, p.shadow_popover()))
}

fn draft_content(
    ctx: AttachmentContext<'_>,
    draft: &DraftAttachmentPreviewState,
    item: &super::DraftAttachment,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    match draft.mode() {
        PreviewMode::Text => {
            let body = if item.kind == super::AttachmentKind::Code {
                draft.text.clone()
            } else {
                draft.text.clone()
            };
            let body = if body.is_empty() {
                "No text to show.".to_string()
            } else {
                body
            };
            let mut content = text(body)
                .key("draft-text-content")
                .w_full()
                .font(typography::style(
                    if item.kind == super::AttachmentKind::Code {
                        "mono-key"
                    } else {
                        "text-body"
                    },
                    scale,
                ))
                .color(p.fg());
            content = if draft.wrap_text {
                content.wrap()
            } else {
                content.nowrap()
            };
            content
        }
        PreviewMode::Pdf => col()
            .key("draft-pdf-stage")
            .w_full()
            .grow(1.0)
            .center()
            .gap(metrics::space::S2)
            .role("document")
            .label("Draft PDF preview")
            .child(icons::icon("file", 40.0, p.fg_subtle()))
            .child(
                text(format!("PDF page placeholder · {}", draft.phase_label()))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            ),
        PreviewMode::Image => col()
            .key("draft-image-stage")
            .w_full()
            .grow(1.0)
            .center()
            .gap(metrics::space::S2)
            .role("img")
            .label(format!("Draft image preview of {}", item.name))
            .child(icons::icon("image", 48.0, p.fg_subtle()))
            .child(
                text(if let Some(path) = item.local_path.as_ref() {
                    path.clone()
                } else {
                    format!("{} bytes in the draft", item.size_bytes)
                })
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap(),
            )
            .child(
                text(format!("{} · {}°", draft.zoom_label(), draft.rotation))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            ),
        PreviewMode::Audio | PreviewMode::Video => col()
            .key("draft-media-stage")
            .w_full()
            .grow(1.0)
            .center()
            .gap(metrics::space::S2)
            .role("group")
            .label("Draft media preview")
            .child(icons::icon("play", 40.0, p.fg_subtle()))
            .child(
                text("Media placeholder")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            ),
        PreviewMode::Mail => text(draft.text.clone())
            .key("draft-mail-content")
            .w_full()
            .font(typography::style("text-body", scale))
            .color(p.fg())
            .wrap(),
        PreviewMode::Unsupported => col()
            .key("draft-unsupported-stage")
            .w_full()
            .grow(1.0)
            .center()
            .gap(metrics::space::S2)
            .role(a11y::STATUS)
            .label("Mailbox cannot preview this kind of file.")
            .child(icons::icon("file", 40.0, p.fg_subtle()))
            .child(
                text("Mailbox cannot preview this kind of file. Save it to open it in an app.")
                    .font(typography::style("text-body", scale))
                    .color(p.fg_muted())
                    .wrap(),
            ),
    }
}

/// Builds the draft attachment rows for the compose tray. Each row shows the file kind, the
/// code-running warning and save/open/remove actions.
pub fn draft_tray_view<S: AttachmentHost + 'static>(s: &S, ctx: AttachmentContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let draft = &s.attachment_state().draft_preview;
    let mut root = col()
        .key("draft-tray")
        .w_full()
        .gap(metrics::space::S1)
        .role(a11y::GROUP)
        .label("Draft attachments");
    if draft.attachments.is_empty() {
        return root.child(
            text("No attachments".to_string())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    for (index, item) in draft.attachments.iter().enumerate() {
        let status = item.copy_label();
        let mut row_el = row()
            .key(format!("draft-row-{index}"))
            .w_full()
            .min_h(32.0)
            .px(metrics::space::S2)
            .gap(metrics::space::S2)
            .radius(metrics::radius::MD)
            .center_y()
            .fill(p.surface_card())
            .border(1.0, p.line_strong())
            .role(a11y::LIST_ITEM)
            .label(format!("{}, {}, {}", item.name, item.kind.label(), status))
            .focusable(true)
            .focus_ring(2.0, 2.0, p.focus_color())
            .hover_fill(p.surface_card_hover())
            .press_fill(p.surface_card_pressed())
            .on_press(move |state: &mut S| {
                let _ = state.open_draft_attachment(index);
            })
            .child(icons::icon(item.kind.icon(), 14.0, p.fg_muted()))
            .child(
                text(item.name.clone())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg())
                    .truncate()
                    .grow(1.0),
            )
            .child(
                text(item.kind.label().to_string())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        if item.runs_code() {
            row_el = row_el
                .child(icons::icon("shield", 14.0, p.warning()))
                .child(
                    text("Runs code".to_string())
                        .font(typography::style("text-caption", scale))
                        .color(p.warning()),
                );
        }
        row_el = row_el
            .child(
                text(status.to_string())
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            )
            .child(
                primitives::icon_button(
                    p,
                    "download",
                    format!("Save {}", item.name),
                    false,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.draft_save(index);
                    },
                )
                .help("Save"),
            )
            .child(
                primitives::icon_button(
                    p,
                    "trash",
                    format!("Remove {}", item.name),
                    false,
                    ButtonSize::Sm,
                    move |state: &mut S| {
                        let _ = state.draft_remove(index);
                    },
                )
                .help("Remove"),
            );
        root = root.child(row_el);
    }
    root
}
