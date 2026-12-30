use super::*;

fn key(key: rune::Key) -> rune::KeyEvent {
    rune::KeyEvent {
        key,
        mods: rune::Mods::default(),
    }
}

fn small_file(name: &str, mime: &str) -> Attachment {
    Attachment::new(name, mime, 2048)
}

#[test]
fn kinds_and_size_labels_follow_app_core_rules() {
    assert_eq!(kind_of("photo.JPG", ""), AttachmentKind::Image);
    assert_eq!(kind_of("report.pdf", "application/octet-stream"), AttachmentKind::Pdf);
    assert_eq!(kind_of("notes.txt", "text/plain"), AttachmentKind::Text);
    assert_eq!(kind_of("main.rs", "text/x-rust"), AttachmentKind::Code);
    assert_eq!(kind_of("run.sh", "application/x-sh"), AttachmentKind::Code);
    assert_eq!(kind_of("setup.exe", ""), AttachmentKind::Program);
    assert_eq!(kind_of("fwd.eml", ""), AttachmentKind::Mail);
    assert_eq!(kind_of("clip.webm", ""), AttachmentKind::Video);
    assert_eq!(kind_of("song.mp3", "audio/mpeg"), AttachmentKind::Audio);
    assert_eq!(kind_of("contract.docx", ""), AttachmentKind::Other);
    assert_eq!(AttachmentKind::Image.as_str(), "image");
    assert_eq!(AttachmentKind::Pdf.label(), "PDF");
    assert_eq!(AttachmentKind::Mail.icon(), "mail");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2.0 KB");
    assert_eq!(format_size(10 * 1024), "10 KB");
    assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
    let png = Attachment::from_bytes("photo.png", "image/png", DEMO_PNG);
    assert_eq!((png.kind, png.format.as_str(), png.size_bytes), (AttachmentKind::Image, "PNG", 29));
    let info = png.info.unwrap();
    assert_eq!((info.damaged, info.width, info.height), (false, 800, 600));
    let broken = Attachment::from_bytes("broken.pdf", "application/pdf", b"not pdf");
    assert!(broken.info.unwrap().damaged);
}

#[test]
fn preview_phase_uses_app_core_limits_and_local_inspection() {
    let mut state = PreviewState::new();
    state.open_with(vec![Attachment::new("big.pdf", "application/pdf", 30 * 1024 * 1024)], 0);
    assert_eq!(state.phase(), PreviewPhase::TooLarge);
    assert_eq!(
        state.phase().sentence("30.0 MB", ""),
        "This file is 30.0 MB. Download it to preview it."
    );

    state.open_with(vec![small_file("report.pdf", "application/pdf")], 0);
    assert_eq!(state.phase(), PreviewPhase::Loading);
    state.set_busy("09:52");
    assert_eq!(state.phase(), PreviewPhase::Busy);
    assert_eq!(
        state.phase().sentence("2.0 KB", &state.retry_at),
        "Mailbox asked the server to wait. The file downloads at 09:52."
    );
    state.clear_busy();
    state.set_offline(true);
    assert_eq!(state.phase(), PreviewPhase::Offline);
    assert_eq!(
        state.phase().sentence("2.0 KB", ""),
        "This file is not on this computer yet. Connect to the internet to preview it."
    );

    let mut damaged = Attachment::from_bytes("broken.pdf", "application/pdf", b"not pdf").ready();
    damaged.info.as_mut().unwrap().damaged = true;
    state.set_offline(false);
    state.open_with(vec![damaged], 0);
    assert_eq!(state.phase(), PreviewPhase::CannotRead);

    let mut huge = Attachment::new("huge.png", "image/png", 1024).ready();
    huge.info = Some(FileInfo {
        damaged: false,
        format: "PNG".into(),
        width: 20000,
        height: 20000,
    });
    state.open_with(vec![huge], 0);
    assert_eq!(state.phase(), PreviewPhase::ImageTooLarge);

    state.open_with(vec![Attachment::new("setup.exe", "", 1024).ready()], 0);
    assert_eq!(state.phase(), PreviewPhase::Blocked);
    assert_eq!(
        state.phase().sentence("1.0 KB", ""),
        "Mailbox does not open files that can run programs. You can save it."
    );
    state.open_with(vec![Attachment::new("contract.docx", "", 1024).ready()], 0);
    assert_eq!(state.phase(), PreviewPhase::Unsupported);
    assert_eq!(state.phase().as_str(), "unsupported");
}

#[test]
fn selection_and_navigation_wrap_and_clear_toast() {
    let mut state = PreviewState::new();
    state.open_with(demo_attachments(), 0);
    assert!(state.open);
    assert_eq!(state.selected_attachment().unwrap().name, "itinerary.pdf");
    assert_eq!(state.mode(), PreviewMode::Pdf);
    assert!(state.select(5));
    assert_eq!(state.selected_attachment().unwrap().name, "song.mp3");
    assert_eq!(state.mode(), PreviewMode::Audio);
    assert!(state.next());
    assert_eq!(state.selected, 0);
    assert!(state.previous());
    assert_eq!(state.selected, 5);
    assert!(!state.select(99));
    assert_eq!(state.selected, 5);
    assert!(state.select(2));
    assert_eq!(state.mode(), PreviewMode::Text);
    assert_eq!(state.text, DEMO_TEXT);
    assert!(!state.text_cut);
}

#[test]
fn zoom_clamps_and_pdf_pages_navigate() {
    let mut state = PreviewState::demo();
    assert_eq!(state.zoom_label(), "100%");
    assert!(state.zoom_in());
    assert_eq!(state.zoom, 1.25);
    assert_eq!(state.zoom_label(), "125%");
    assert!(state.zoom_out());
    assert_eq!(state.zoom_label(), "100%");
    for _ in 0..20 {
        state.zoom_in();
    }
    assert_eq!(state.zoom, ZOOM_MAX);
    assert_eq!(state.zoom_label(), "400%");
    for _ in 0..30 {
        state.zoom_out();
    }
    assert_eq!(state.zoom, ZOOM_MIN);
    assert_eq!(state.zoom_label(), "25%");
    assert!(state.zoom_reset());
    assert!(state.is_fit());
    assert!(!state.zoom_reset());

    assert_eq!(state.mode(), PreviewMode::Pdf);
    assert_eq!(state.page_label(), "Page 1 of 3");
    assert!(state.next_page());
    assert_eq!(state.page_label(), "Page 2 of 3");
    assert!(state.go_to_page(9));
    assert_eq!(state.page, 2);
    assert!(!state.next_page());
    assert!(state.previous_page());
    assert_eq!(state.page_label(), "Page 2 of 3");
    state.select(1);
    assert!(!state.next_page());
    assert_eq!(state.phase(), PreviewPhase::Ready);
}

#[test]
fn download_progress_offline_and_completion_plans() {
    let mut state = PreviewState::new();
    state.open_with(vec![small_file("report.pdf", "application/pdf")], 0);
    assert_eq!(state.phase(), PreviewPhase::Loading);
    assert_eq!(
        state.request_download(),
        Intent::Download {
            name: "report.pdf".into()
        }
    );
    assert_eq!(state.attachments[0].status, AttachmentStatus::Waiting);
    assert_eq!(state.attachments[0].progress, Some(0.0));
    assert_eq!(state.advance_progress(0.5), 50);
    assert_eq!(state.attachments[0].status, AttachmentStatus::Downloading);
    assert_eq!(state.attachments[0].status_label(), "Downloading… 50%");
    assert_eq!(state.advance_progress(2.0), 100);
    assert_eq!(state.attachments[0].progress, Some(1.0));
    state.complete_download();
    assert!(state.attachments[0].cached);
    assert_eq!(state.attachments[0].status, AttachmentStatus::Idle);
    assert_eq!(state.attachments[0].progress, None);
    assert_eq!(state.phase(), PreviewPhase::Ready);
    assert_eq!(state.request_download(), Intent::None);

    let mut offline = PreviewState::new();
    offline.open_with(vec![small_file("report.pdf", "application/pdf")], 0);
    offline.set_offline(true);
    assert_eq!(offline.phase(), PreviewPhase::Offline);
    assert_eq!(offline.request_download(), Intent::None);
    assert_eq!(offline.attachments[0].status, AttachmentStatus::Offline);
    assert_eq!(
        offline.toast.as_deref(),
        Some("Connect to the internet to download this file.")
    );
    offline.set_offline(false);
    assert_eq!(offline.attachments[0].status, AttachmentStatus::Idle);
    assert_eq!(offline.phase(), PreviewPhase::Loading);
}

#[test]
fn failed_download_retry_and_save_retry_plans() {
    let mut state = PreviewState::new();
    state.open_with(vec![small_file("report.pdf", "application/pdf")], 0);
    assert_eq!(state.request_download(), Intent::Download {
        name: "report.pdf".into()
    });
    assert_eq!(state.advance_progress(0.25), 25);
    state.fail_download("server");
    assert_eq!(state.attachments[0].status, AttachmentStatus::Failed);
    assert_eq!(state.attachments[0].error.as_deref(), Some("server"));
    assert_eq!(state.phase(), PreviewPhase::Failed);
    assert_eq!(state.attachments[0].retry_kind, RetryKind::Fetch);
    assert_eq!(
        state.request_retry(),
        Intent::Retry {
            name: "report.pdf".into(),
            kind: RetryKind::Fetch,
            target: None,
        }
    );
    assert_eq!(state.attachments[0].status, AttachmentStatus::Waiting);
    assert!(state.attachments[0].error.is_none());
    assert_eq!(state.phase(), PreviewPhase::Loading);

    let target = "file:///tmp/report.pdf";
    assert_eq!(
        state.request_save(target),
        Intent::Save {
            name: "report.pdf".into(),
            target: target.into(),
        }
    );
    state.fail_download("offline");
    assert_eq!(state.attachments[0].status, AttachmentStatus::Offline);
    assert_eq!(
        state.request_retry(),
        Intent::Retry {
            name: "report.pdf".into(),
            kind: RetryKind::Save,
            target: Some(target.into()),
        }
    );
    assert_eq!(
        state.toast, None
    );
}

#[test]
fn open_save_and_copy_intents_respect_cached_offline_and_code() {
    let mut state = PreviewState::new();
    let mut pdf = small_file("report.pdf", "application/pdf").ready();
    pdf.saved = true;
    state.open_with(vec![pdf], 0);
    assert_eq!(
        state.request_open(false),
        Intent::Open {
            name: "report.pdf".into(),
            ask: false,
        }
    );
    assert_eq!(
        state.request_open(true),
        Intent::Open {
            name: "report.pdf".into(),
            ask: true,
        }
    );
    assert_eq!(
        state.request_save("file:///tmp/x.pdf"),
        Intent::Save {
            name: "report.pdf".into(),
            target: "file:///tmp/x.pdf".into(),
        }
    );
    assert_eq!(
        state.request_save(""),
        Intent::Save {
            name: "report.pdf".into(),
            target: "Downloads/report.pdf".into(),
        }
    );
    assert_eq!(
        state.request_copy(),
        Intent::Copy {
            name: "report.pdf".into(),
            image: false,
        }
    );
    state.open_with(
        vec![Attachment::new("photo.png", "image/png", 1024).ready()],
        0,
    );
    assert_eq!(
        state.request_copy(),
        Intent::Copy {
            name: "photo.png".into(),
            image: true,
        }
    );

    state.open_with(vec![Attachment::new("quarterly report.pdf", "application/pdf", 1024).ready()], 0);
    assert_eq!(
        state.request_save(""),
        Intent::Save {
            name: "quarterly report.pdf".into(),
            target: "Downloads/quarterly%20report.pdf".into(),
        }
    );

    state.open_with(vec![Attachment::new("run.sh", "application/x-sh", 1024).ready()], 0);
    assert_eq!(state.request_open(false), Intent::None);
    assert_eq!(
        state.toast.as_deref(),
        Some("Mailbox does not open files that can run programs.")
    );

    state.open_with(vec![small_file("missing.pdf", "application/pdf")], 0);
    assert_eq!(
        state.request_copy(),
        Intent::Download {
            name: "missing.pdf".into()
        }
    );
    assert_eq!(state.attachments[0].status, AttachmentStatus::Waiting);
    state.set_offline(true);
    state.attachments[0].status = AttachmentStatus::Idle;
    state.attachments[0].progress = None;
    assert_eq!(state.request_save(""), Intent::None);
    assert_eq!(state.request_copy(), Intent::None);
    assert_eq!(state.request_open(false), Intent::None);
    assert_eq!(
        state.toast.as_deref(),
        Some("Connect to the internet to download this file.")
    );
}

#[test]
fn text_mail_and_media_previews_load_demo_fixture_content() {
    let mut state = PreviewState::demo();
    assert_eq!(state.attachments.len(), 6);
    assert_eq!(state.selected_attachment().unwrap().name, "itinerary.pdf");
    assert_eq!(state.page_label(), "Page 1 of 3");
    assert!(state.attachments[0].facts().starts_with("PDF · 3 pages ·"));

    assert!(state.select(2));
    assert_eq!(state.mode(), PreviewMode::Text);
    assert_eq!(state.text, DEMO_TEXT);
    assert!(!state.text_cut);

    assert!(state.select(3));
    assert_eq!(state.mode(), PreviewMode::Mail);
    let mail = state.mail.clone().unwrap();
    assert_eq!(mail.from, "Lina Haddad <lina@example.com>");
    assert_eq!(mail.subject, "Flight change");
    assert_eq!(mail.date, "Mon, 28 Dec 2026 09:40:00 +0100");
    assert_eq!(mail.body, "The flight now leaves at 18:25 from gate B12.");

    assert!(state.select(5));
    assert_eq!(state.mode(), PreviewMode::Audio);
    assert_eq!(PreviewMode::of(AttachmentKind::Code), PreviewMode::Text);
    assert_eq!(PreviewMode::of(AttachmentKind::Other), PreviewMode::Unsupported);
    assert!(PreviewMode::Image.is_zoomable());
    assert!(!PreviewMode::Audio.is_zoomable());
}

#[test]
fn closing_cancels_downloads_and_resets_preview_state() {
    let mut state = PreviewState::new();
    state.open_with(
        vec![
            small_file("a.pdf", "application/pdf"),
            Attachment::new("b.txt", "text/plain", 100).ready(),
        ],
        0,
    );
    assert_eq!(state.request_download(), Intent::Download {
        name: "a.pdf".into()
    });
    assert_eq!(state.attachments[0].status, AttachmentStatus::Waiting);
    state.close();
    assert!(!state.open);
    assert_eq!(state.attachments[0].status, AttachmentStatus::Idle);
    assert_eq!(state.attachments[0].progress, None);
    assert!(!state.attachments[0].cached);
    assert!(state.attachments[1].cached);
    assert_eq!(state.toast, None);
    assert_eq!(state.last_intent, Intent::None);
}

#[test]
fn tray_adds_dedupes_limits_progress_and_removes() {
    let mut tray = AttachmentTray::new();
    assert!(tray.is_empty());
    assert!(tray.add_named("report.pdf", "application/pdf", 2048));
    assert!(tray.contains("REPORT.PDF"));
    assert!(!tray.add_named("report.pdf", "application/pdf", 2048));
    assert!(!tray.add_placeholder("   "));
    assert!(tray.add_placeholder("notes.txt"));
    assert_eq!(tray.len(), 2);
    assert_eq!(tray.find("notes.txt").unwrap().status, AttachmentStatus::Waiting);
    assert!(tray.set_progress("NOTES.TXT", 0.5));
    assert_eq!(
        tray.find("notes.txt").unwrap().status_label(),
        "Downloading… 50%"
    );
    assert!(tray.set_status("report.pdf", AttachmentStatus::Saved));
    let saved = tray.find("report.pdf").unwrap();
    assert_eq!((saved.status_label().as_str(), saved.progress), ("Saved", None));
    assert!(tray.remove(0));
    assert_eq!(tray.len(), 1);
    assert_eq!(tray.items[0].name, "notes.txt");
    assert!(tray.remove_by_name("notes.txt"));
    assert!(!tray.remove(0));
    assert!(!tray.set_status("missing", AttachmentStatus::Saved));
    assert!(!tray.set_progress("missing", 0.5));

    assert!(tray.add_next_placeholder());
    assert_eq!(tray.items[0].name, "Attachment.pdf");
    assert!(tray.add_next_placeholder());
    assert_eq!(tray.items[1].name, "Attachment 2.pdf");
    for index in 3..=MAX_TRAY {
        assert!(tray.add_named(&format!("f{index}.txt"), "text/plain", 10));
    }
    assert_eq!(tray.len(), MAX_TRAY);
    assert!(!tray.add_named("overflow.txt", "text/plain", 10));
    assert!(!tray.add_next_placeholder());
    let demo = AttachmentTray::demo();
    assert_eq!(demo.len(), 3);
    assert_eq!(demo.items[0].name, "itinerary.pdf");
}

#[test]
fn keyboard_navigation_zoom_pages_and_escape() {
    let mut state = PreviewState::demo();
    assert!(state.handle_key(&key(rune::Key::Right)));
    assert_eq!(state.selected, 1);
    assert_eq!(state.mode(), PreviewMode::Image);
    assert!(state.handle_key(&key(rune::Key::Left)));
    assert_eq!(state.selected, 0);
    assert!(state.handle_key(&key(rune::Key::Text("+".into()))));
    assert_eq!(state.zoom_label(), "125%");
    assert!(state.handle_key(&key(rune::Key::Text("-".into()))));
    assert_eq!(state.zoom_label(), "100%");
    assert!(state.handle_key(&key(rune::Key::Text("+".into()))));
    assert!(state.handle_key(&key(rune::Key::Text("0".into()))));
    assert_eq!(state.zoom_label(), "100%");
    assert!(state.handle_key(&key(rune::Key::PageDown)));
    assert_eq!(state.page_label(), "Page 2 of 3");
    assert!(state.handle_key(&key(rune::Key::End)));
    assert_eq!(state.page_label(), "Page 3 of 3");
    assert!(state.handle_key(&key(rune::Key::PageUp)));
    assert_eq!(state.page_label(), "Page 2 of 3");
    assert!(state.handle_key(&key(rune::Key::Home)));
    assert_eq!(state.page_label(), "Page 1 of 3");
    assert!(state.handle_key(&key(rune::Key::Escape)));
    assert!(!state.open);
    assert!(!state.handle_key(&key(rune::Key::Escape)));
}

#[test]
fn message_attachments_carry_real_data_and_open_clicked_index() {
    let invoice = Attachment::from_message_attachments(
        "invoice.pdf",
        38 * 1024,
        "application/pdf",
        "2",
    );
    assert_eq!(invoice.name, "invoice.pdf");
    assert_eq!(invoice.size_bytes, 38 * 1024);
    assert_eq!(invoice.part, "2");
    assert_eq!(invoice.kind, AttachmentKind::Pdf);

    let labelled =
        Attachment::from_message_attachments("note.txt", "1.5 KB", "text/plain", "3");
    assert_eq!(labelled.size_bytes, 1536);
    assert_eq!(labelled.kind, AttachmentKind::Text);

    let single = AttachmentState::from_message_attachments(
        "letter.txt",
        5u64,
        "text/plain",
        "1",
    );
    assert!(single.preview.open);
    assert_eq!(single.preview.selected, 0);
    assert_eq!(single.preview.selected_attachment().unwrap().name, "letter.txt");
    assert_eq!(single.preview.selected_attachment().unwrap().part, "1");

    let first = Attachment::from_message_attachments("a.txt", 7u64, "text/plain", "1")
        .with_bytes(b"alpha")
        .with_local_path("/tmp/a.txt");
    assert_eq!(first.source_path(), Some("/tmp/a.txt"));
    assert_eq!(first.source_bytes(), Some(&b"alpha"[..]));
    assert!(first.has_local_copy());
    let second = Attachment::from_message_attachments("b.txt", 4u64, "text/plain", "2")
        .with_bytes(b"beta");
    let mut state = AttachmentState::new();
    assert!(state.open_for_message(vec![first, second], 1));
    assert_eq!(state.preview.selected, 1);
    assert_eq!(state.preview.selected_attachment().unwrap().name, "b.txt");
    assert_eq!(state.preview.selected_attachment().unwrap().part, "2");
    assert_eq!(state.preview.text, "beta");
    assert_eq!(state.preview.phase(), PreviewPhase::Ready);
}

#[test]
fn transfer_states_and_action_availability_cover_all_buttons() {
    let mut waiting = Attachment::new("wait.pdf", "application/pdf", 100);
    waiting.status = AttachmentStatus::Waiting;
    assert_eq!(waiting.transfer_state(), TransferState::Pending);
    waiting.status = AttachmentStatus::Downloading;
    assert_eq!(waiting.transfer_state(), TransferState::Downloading);
    assert_eq!(
        Attachment::new("big.pdf", "application/pdf", 30 * 1024 * 1024).transfer_state(),
        TransferState::TooLarge
    );
    assert_eq!(
        Attachment::new("contract.docx", "", 10).transfer_state(),
        TransferState::Unsupported
    );
    assert_eq!(
        Attachment::new("report.pdf", "application/pdf", 10)
            .ready()
            .transfer_state(),
        TransferState::Ready
    );
    let mut failed = Attachment::new("report.pdf", "application/pdf", 10);
    failed.status = AttachmentStatus::Failed;
    assert_eq!(failed.transfer_state(), TransferState::Failed);
    let mut offline = Attachment::new("report.pdf", "application/pdf", 10);
    offline.status = AttachmentStatus::Offline;
    assert_eq!(offline.transfer_state(), TransferState::Offline);
    let mut gone = Attachment::new("report.pdf", "application/pdf", 10);
    gone.status = AttachmentStatus::Gone;
    assert_eq!(gone.transfer_state(), TransferState::Gone);
    assert_eq!(TransferState::ALL.len(), 8);
    assert!(TransferState::Pending.is_busy());

    let image = Attachment::from_bytes("photo.png", "image/png", DEMO_PNG)
        .with_local_path("/tmp/photo.png");
    let pdf = Attachment::new("report.pdf", "application/pdf", 2048).ready();
    let mut state = PreviewState::new();
    state.open_with(vec![image, pdf], 0);
    let actions = state.actions();
    assert_eq!(actions.save, ActionState::Available);
    assert_eq!(actions.save_all, ActionState::Available);
    assert_eq!(actions.copy, ActionState::Available);
    assert_eq!(actions.copy_image, ActionState::Available);
    assert_eq!(actions.open, ActionState::Available);
    assert_eq!(actions.open_with, ActionState::Available);
    assert_eq!(actions.show_in_folder, ActionState::Available);
    assert_eq!(actions.retry, ActionState::Hidden);
    assert_eq!(actions.cancel, ActionState::Hidden);

    assert_eq!(state.request_save(""), Intent::Save {
        name: "photo.png".into(),
        target: "Downloads/photo.png".into(),
    });
    assert_eq!(state.actions().save, ActionState::Pending);
    assert_eq!(state.actions().cancel, ActionState::Available);
    assert_eq!(state.request_cancel(), Intent::Cancel {
        name: "photo.png".into(),
    });
    assert_eq!(state.attachments[0].status, AttachmentStatus::Cancelled);
    assert_eq!(state.actions().save, ActionState::Available);
    assert_eq!(state.actions().cancel, ActionState::Hidden);

    state.open_with(
        vec![Attachment::new("run.sh", "application/x-sh", 100).ready()],
        0,
    );
    let actions = state.actions();
    assert_eq!(actions.save_all, ActionState::Hidden);
    assert_eq!(actions.copy_image, ActionState::Hidden);
    assert_eq!(actions.open, ActionState::Hidden);
    assert_eq!(actions.open_with, ActionState::Hidden);
    assert_eq!(actions.save, ActionState::Available);
}

#[test]
fn save_all_show_folder_copy_image_and_open_with_requests() {
    let first = Attachment::new("report.pdf", "application/pdf", 2048)
        .with_local_path("/tmp/report.pdf");
    let second = Attachment::new("photo.png", "image/png", 2048);
    let mut state = AttachmentState::new();
    assert!(state.open_for_message(vec![first, second], 1));
    assert_eq!(state.preview.request_show_in_folder(), Intent::None);
    assert_eq!(state.preview.toast.as_deref(), Some("Save this file first."));

    let all = state.save_all_attachments();
    let Intent::SaveAll { requests } = all else {
        panic!("expected SaveAll intent");
    };
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].name, "report.pdf");
    assert_eq!(requests[0].target, "Downloads/report.pdf");
    assert_eq!(requests[1].name, "photo.png");
    assert_eq!(requests[1].target, "Downloads/photo.png");
    assert_eq!(state.preview.save_all_requests().len(), 2);
    assert!(state.preview.attachments[1].save_pending);
    assert_eq!(
        state.preview.attachments[1].status,
        AttachmentStatus::Waiting
    );
    assert_eq!(state.copy_image(1), Intent::Download {
        name: "photo.png".into(),
    });

    assert_eq!(state.save_attachment(0), Intent::Save {
        name: "report.pdf".into(),
        target: "Downloads/report.pdf".into(),
    });
    assert_eq!(state.show_in_folder(0), Intent::ShowInFolder {
        name: "report.pdf".into(),
        path: Some("/tmp/report.pdf".into()),
    });
    assert_eq!(
        state.preview.request_open_with_at(0),
        Intent::Open {
            name: "report.pdf".into(),
            ask: true,
        }
    );
    assert_eq!(state.preview.request_copy_image_at(0), Intent::None);
    assert_eq!(state.preview.toast.as_deref(), Some("This file is not an image."));

    state.preview.attachments[1].cached = true;
    state.preview.attachments[1].status = AttachmentStatus::Idle;
    state.preview.attachments[1].save_pending = false;
    assert_eq!(state.cancel_attachment(1), Intent::None);

    let mut offline = PreviewState::new();
    offline.open_with(
        vec![Attachment::new("photo.png", "image/png", 2048)],
        0,
    );
    offline.set_offline(true);
    assert_eq!(offline.request_copy_image_at(0), Intent::None);
    assert_eq!(
        offline.toast.as_deref(),
        Some("Connect to the internet to download this file.")
    );
}

#[test]
fn zoom_page_rotation_wrap_and_media_bounds() {
    let mut state = PreviewState::demo();
    assert!(!state.set_zoom(f32::NAN));
    assert!(state.set_zoom(99.0));
    assert_eq!(state.zoom, ZOOM_MAX);
    assert!(state.set_zoom(0.001));
    assert_eq!(state.zoom, ZOOM_MIN);
    assert!(state.set_zoom(1.5));
    assert!(state.actual_size());
    assert!(state.is_fit());
    assert!(state.zoom_in());
    assert!(state.fit());
    assert!(state.is_fit());
    assert_eq!(state.page_count(), 3);
    assert!(state.go_to_page(99));
    assert_eq!(state.page, 2);
    assert!(!state.next_page());
    assert!(state.previous_page());
    assert_eq!(state.page_label(), "Page 2 of 3");
    assert!(!state.rotate_cw());

    assert!(state.select(1));
    assert_eq!(state.mode(), PreviewMode::Image);
    assert!(state.rotate_cw());
    assert_eq!(state.rotation_label(), "90°");
    assert!(state.rotate_cw());
    assert_eq!(state.rotation_label(), "180°");
    assert!(state.rotate_ccw());
    assert_eq!(state.rotation_degrees(), 90);
    assert!(state.rotate_reset());
    assert_eq!(state.rotation_degrees(), 0);
    assert!(!state.toggle_wrap());

    assert!(state.select(2));
    assert_eq!(state.mode(), PreviewMode::Text);
    assert!(state.wrap_text);
    assert!(state.toggle_wrap());
    assert!(!state.wrap_text);
    assert!(state.toggle_wrap());
    assert!(state.wrap_text);

    assert!(state.select(5));
    assert_eq!(state.mode(), PreviewMode::Audio);
    assert!(state.set_media_duration(10_000));
    assert!(state.toggle_play());
    assert!(state.media.playing);
    assert!(state.seek_media(15_000));
    assert_eq!(state.media.position_ms, 10_000);
    assert!(state.seek_media_relative(-5_000));
    assert_eq!(state.media.position_ms, 5_000);
    assert!(state.tick(1_000));
    assert_eq!(state.media.position_ms, 6_000);
    assert!(state.toggle_mute());
    assert!(state.media.muted);
    assert!(state.tick(5_000));
    assert_eq!(state.media.position_ms, 10_000);
    assert!(!state.media.playing);
    assert_eq!(state.media_time_label(), "0:10 / 0:10");
}

#[test]
fn draft_preview_warns_copy_phase_saves_opens_and_removes() {
    let mut draft = DraftAttachmentPreviewState::new();
    let items = vec![
        DraftAttachment::from_bytes(
            "draft-1",
            "file-1",
            "install.sh",
            "application/x-sh",
            b"#!/bin/sh\n",
        ),
        DraftAttachment::from_bytes(
            "draft-1",
            "file-2",
            "notes.txt",
            "text/plain",
            b"hello\n",
        ),
    ];
    assert!(draft.open_with("draft-1", items, 0));
    assert!(draft.current().unwrap().runs_code());
    assert_eq!(draft.current().unwrap().warning().as_deref(), Some(CODE_RUNNING_WARNING));
    assert_eq!(draft.warning().as_deref(), Some(CODE_RUNNING_WARNING));
    assert_eq!(draft.request_open(0, false), DraftIntent::None);
    assert_eq!(draft.toast.as_deref(), Some(CODE_RUNNING_WARNING));
    assert_eq!(draft.request_open_with(0), DraftIntent::None);

    assert_eq!(draft.request_save(0), DraftIntent::PrepareLocalCopy {
        draft_id: "draft-1".into(),
        file_id: "file-1".into(),
        name: "install.sh".into(),
    });
    assert_eq!(draft.copy_phase(), DraftCopyPhase::Preparing);
    assert_eq!(draft.copy_label(), "Preparing local copy…");
    assert!(draft.mark_copy_ready(0, "/tmp/install.sh", "file:///tmp/install.sh"));
    assert_eq!(draft.copy_phase(), DraftCopyPhase::Ready);
    assert_eq!(draft.copy_label(), "Local copy ready");
    match draft.request_save(0) {
        DraftIntent::Save {
            name,
            target,
            local_path,
            ..
        } => {
            assert_eq!(name, "install.sh");
            assert_eq!(target, "Downloads/install.sh");
            assert_eq!(local_path.as_deref(), Some("/tmp/install.sh"));
        }
        other => panic!("unexpected intent {other:?}"),
    }

    assert!(draft.select(1));
    assert_eq!(draft.warning(), None);
    assert_eq!(draft.request_prepare_copy(1), DraftIntent::PrepareLocalCopy {
        draft_id: "draft-1".into(),
        file_id: "file-2".into(),
        name: "notes.txt".into(),
    });
    assert!(draft.mark_copy_ready(1, "/tmp/notes.txt", "file:///tmp/notes.txt"));
    match draft.request_open(1, false) {
        DraftIntent::Open {
            name,
            local_path,
            ask,
            ..
        } => {
            assert_eq!(name, "notes.txt");
            assert_eq!(local_path.as_deref(), Some("/tmp/notes.txt"));
            assert!(!ask);
        }
        other => panic!("unexpected intent {other:?}"),
    }
    match draft.request_open_with(1) {
        DraftIntent::Open { ask, .. } => assert!(ask),
        other => panic!("unexpected intent {other:?}"),
    }
    assert_eq!(draft.request_show_in_folder(1), DraftIntent::ShowInFolder {
        name: "notes.txt".into(),
        path: Some("/tmp/notes.txt".into()),
    });
    match draft.request_save_all() {
        DraftIntent::SaveAll { items } => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].name, "install.sh");
            assert_eq!(items[1].name, "notes.txt");
        }
        other => panic!("unexpected intent {other:?}"),
    }

    assert!(draft.mark_copy_failed(0, "disk full"));
    assert_eq!(draft.attachments[0].copy_phase, DraftCopyPhase::Failed);
    assert_eq!(draft.attachments[0].error.as_deref(), Some("disk full"));
    assert_eq!(draft.request_remove(0), DraftIntent::Remove {
        index: 0,
        name: "install.sh".into(),
    });
    assert_eq!(draft.attachments.len(), 1);
    assert_eq!(draft.current().unwrap().name, "notes.txt");
    assert_eq!(draft.request_remove(0), DraftIntent::Remove {
        index: 0,
        name: "notes.txt".into(),
    });
    assert!(!draft.open);
    assert!(draft.attachments.is_empty());
}

#[test]
fn keyboard_handles_shortcuts_rotate_wrap_media_and_shortcuts_panel() {
    let mut photo = Attachment::from_bytes("photo.png", "image/png", DEMO_PNG).ready();
    photo.info.as_mut().unwrap().width = 800;
    photo.info.as_mut().unwrap().height = 600;
    let mut song = Attachment::new("song.mp3", "audio/mpeg", 2048).ready();
    song.duration_ms = 10_000;
    let notes = Attachment::from_bytes("notes.txt", "text/plain", b"hello\n").ready();
    let mut state = PreviewState::new();
    state.open_with(vec![photo, notes, song], 0);

    assert!(state.handle_key(&key(rune::Key::Text("r".into()))));
    assert_eq!(state.rotation_label(), "90°");
    assert!(!state.handle_key(&key(rune::Key::Text("w".into()))));
    assert!(state.handle_key(&key(rune::Key::Text("?".into()))));
    assert!(state.shortcuts_open);
    assert!(state.shortcut_rows().iter().any(|(keys, _)| *keys == "?"));
    assert!(state.handle_key(&key(rune::Key::Escape)));
    assert!(!state.shortcuts_open);
    assert!(state.open);

    assert!(state.handle_key(&key(rune::Key::Right)));
    assert_eq!(state.mode(), PreviewMode::Text);
    assert!(state.handle_key(&key(rune::Key::Text("w".into()))));
    assert!(!state.wrap_text);
    assert!(state.handle_key(&key(rune::Key::Right)));
    assert_eq!(state.mode(), PreviewMode::Audio);
    assert!(state.handle_key(&key(rune::Key::Text(" ".into()))));
    assert!(state.media.playing);
    assert!(state.handle_key(&key(rune::Key::Text("]".into()))));
    assert_eq!(state.media.position_ms, 5_000);
    assert!(state.handle_key(&key(rune::Key::Text("[".into()))));
    assert_eq!(state.media.position_ms, 0);

    assert!(state.handle_key(&key(rune::Key::Text("?".into()))));
    assert!(state.shortcuts_open);
    assert!(state.handle_key(&key(rune::Key::Escape)));
    assert!(!state.shortcuts_open);
    assert!(state.open);
    assert!(state.handle_key(&key(rune::Key::Escape)));
    assert!(!state.open);
}

#[test]
fn draft_view_keyboard_removes_navigates_and_closes() {
    let mut draft = DraftAttachmentPreviewState::demo();
    assert_eq!(draft.attachments.len(), 3);
    assert!(draft.handle_key(&key(rune::Key::Right)));
    assert_eq!(draft.current().unwrap().name, "install.sh");
    assert!(draft.warning().is_some());
    assert!(draft.handle_key(&key(rune::Key::Text("?".into()))));
    assert!(draft.shortcuts_open);
    assert!(draft.handle_key(&key(rune::Key::Escape)));
    assert!(!draft.shortcuts_open);
    assert!(draft.open);
    assert!(draft.handle_key(&key(rune::Key::Delete)));
    assert_eq!(draft.attachments.len(), 2);
    assert!(draft.handle_key(&key(rune::Key::Text("+".into()))));
    assert_eq!(draft.zoom_label(), "125%");
    assert!(draft.handle_key(&key(rune::Key::Text("0".into()))));
    assert_eq!(draft.zoom_label(), "100%");
    assert!(draft.handle_key(&key(rune::Key::Escape)));
    assert!(!draft.open);
}
