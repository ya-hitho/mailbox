//! Compose tray view: header, attach button and attachment chips with state and progress.

use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, typography};
use rune::{col, el, row, spacer, text, El};

use super::{Attachment, AttachmentContext, AttachmentHost, AttachmentStatus};

/// Builds the compose attachment tray: header, add button and chips with state, warning and
/// remove.
pub fn tray_view<S: AttachmentHost + 'static>(s: &S, ctx: AttachmentContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let tray = &s.attachment_state().tray;
    let mut header = row()
        .key("attachment-tray-header")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .child(icons::icon("paperclip", 14.0, p.fg_muted()))
        .child(
            text("Attachments".to_string())
                .font(typography::style("text-label-sm", scale))
                .color(p.fg_subtle()),
        )
        .child(spacer());
    if !tray.is_empty() {
        header = header.child(primitives::badge(
            p,
            format!("{}", tray.len()),
            BadgeTone::Outline,
            scale,
        ));
    }
    header = header.child(
        primitives::button_with_icon(
            p,
            "plus",
            "Attach file",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |state: &mut S| {
                let _ = state.add_tray_attachment();
            },
        )
        .help("Attach a file"),
    );
    let mut root = col()
        .key("attachment-tray")
        .w_full()
        .gap(metrics::space::S2)
        .role(a11y::GROUP)
        .label("Attachments")
        .child(header);
    if tray.is_empty() {
        return root.child(
            text("No attachments".to_string())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    }
    let mut strip = row()
        .key("attachment-chips")
        .gap(metrics::space::S2)
        .items_center();
    for (index, attachment) in tray.items.iter().enumerate() {
        strip = strip.child(tray_chip::<S>(&ctx, index, attachment));
    }
    root.child(
        lists::horizontal_scroll()
            .key("attachment-tray-scroll")
            .child(strip),
    )
}

fn tray_chip<S: AttachmentHost + 'static>(
    ctx: &AttachmentContext<'_>,
    index: usize,
    attachment: &Attachment,
) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let status = attachment.status_label();
    let border = match attachment.status {
        AttachmentStatus::Failed => p.danger(),
        AttachmentStatus::Waiting | AttachmentStatus::Downloading => p.warning(),
        _ => p.line_strong(),
    };
    let status_color = match attachment.status {
        AttachmentStatus::Failed => p.danger(),
        AttachmentStatus::Saved => p.success(),
        AttachmentStatus::Waiting | AttachmentStatus::Downloading => p.accent_solid(),
        _ => p.fg_subtle(),
    };
    let mut chip = row()
        .key(format!("attachment-chip-{index}"))
        .h(32.0)
        .px(metrics::space::S2)
        .gap(metrics::space::S1)
        .radius(metrics::radius::MD)
        .center_y()
        .fill(p.surface_card())
        .border(1.0, border)
        .role(a11y::LIST_ITEM)
        .label(format!("{}, {}", attachment.name, status))
        .description(format!("Open {} in preview", attachment.name))
        .focusable(true)
        .focus_ring(2.0, 2.0, p.focus_color())
        .hover_fill(p.surface_card_hover())
        .press_fill(p.surface_card_pressed())
        .on_press(move |state: &mut S| {
            let _ = state.open_tray_attachment(index);
        })
        .child(icons::icon(attachment.kind.icon(), 14.0, p.fg_muted()))
        .child(
            text(attachment.name.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg())
                .truncate(),
        );
    if attachment.runs_code() {
        chip = chip
            .child(icons::icon("shield", 14.0, p.warning()))
            .help(format!("{} can run programs", attachment.name));
    }
    if let Some(share) = attachment
        .progress
        .filter(|_| {
            matches!(
                attachment.status,
                AttachmentStatus::Waiting | AttachmentStatus::Downloading
            )
        })
    {
        let share = share.clamp(0.0, 1.0);
        chip = chip.child(
            row()
                .key("attachment-chip-progress")
                .w(40.0)
                .h(3.0)
                .radius(1.5)
                .fill(p.control_off())
                .child(
                    el().h(3.0)
                        .w((40.0 * share).max(2.0))
                        .radius(1.5)
                        .fill(p.accent_solid()),
                ),
        );
    }
    chip = chip
        .child(
            text(status)
                .font(typography::style("text-caption", scale))
                .color(status_color),
        )
        .child(
            primitives::icon_button(
                p,
                "x",
                format!("Remove {}", attachment.name),
                false,
                ButtonSize::Sm,
                move |state: &mut S| {
                    let _ = state.remove_tray_attachment(index);
                },
            )
            .help(format!("Remove {}", attachment.name)),
        );
    chip
}
