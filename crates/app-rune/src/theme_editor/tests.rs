//! Pure decision and formatting tests for the Theme Editor screen.

use crate::theme_editor::*;

const LAGOON_IMPORT: &str = r#"{"format":"mailbox-theme","version":1,"name":"Lagoon","dark":{"accent":"oklch(0.7000 0.1300 210.0)"},"light":{"accent":"oklch(0.5000 0.1200 210.0)"}}"#;
const MOSS_IMPORT: &str = r#"{"format":"mailbox-theme","version":1,"name":"Moss","dark":{"accent":"oklch(0.7000 0.1300 210.0)"},"light":{"accent":"oklch(0.5000 0.1200 210.0)"}}"#;
const FAILING_IMPORT: &str = r#"{"format":"mailbox-theme","version":1,"name":"Low Contrast","dark":{"accent":"oklch(0.7000 0.1300 210.0)","tokens":{"fg-subtle":"oklch(0.5000 0.0100 152.0)"}},"light":{"accent":"oklch(0.5000 0.1200 210.0)","tokens":{"fg-subtle":"oklch(0.8500 0.0100 152.0)"}}}"#;

fn select_moss(state: &mut ThemeEditorState) {
    let outcome = state.apply(ThemeEditorAction::SelectTheme("custom-moss".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Selected("custom-moss".to_owned())
    );
}

#[test]
fn demo_lists_builtin_personal_and_stock_themes_in_order() {
    let state = ThemeEditorState::demo();
    assert_eq!(state.entries[0].id, THEME_ID_MAILBOX);
    assert_eq!(state.entries[1].id, THEME_ID_DESKTOP);
    assert_eq!(state.entries[0].kind, ThemeKind::Builtin);
    assert_eq!(state.selected_id, THEME_ID_MAILBOX);
    assert_eq!(state.active_name(), "Mailbox");
    assert!(state.entries.iter().any(|entry| {
        entry.kind == ThemeKind::Custom && entry.id == "custom-moss" && entry.name == "Moss"
    }));
    assert!(state.entries.iter().any(|entry| {
        entry.kind == ThemeKind::Stock
            && entry.id == "stock:catppuccin"
            && entry.name == "Catppuccin"
    }));
    let stock_count = state
        .entries
        .iter()
        .filter(|entry| entry.kind == ThemeKind::Stock)
        .count();
    assert!(stock_count >= 4);
    assert!(state
        .entries
        .iter()
        .all(|entry| !entry.dark_eval.colors.is_empty()));
    assert!(state.entries.iter().all(|entry| !entry.light_eval.colors.is_empty()));
    assert!(!state.dirty);
    assert!(!state.editable());
}

#[test]
fn selecting_a_personal_theme_updates_the_draft_and_clears_dirty() {
    let mut state = ThemeEditorState::demo();
    let outcome = state.apply(ThemeEditorAction::SelectTheme("custom-moss".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Selected("custom-moss".to_owned())
    );
    assert_eq!(state.selected_name(), "Moss");
    assert_eq!(state.draft.name, "Moss");
    assert_eq!(state.draft.dark.accent_h, 152.0);
    assert!(state.editable());
    assert!(!state.dirty);
    assert!(state.draft.matches_entry(state.selected().unwrap()));

    assert_eq!(
        state.apply(ThemeEditorAction::SelectTheme("custom-moss".to_owned())),
        ThemeEditorOutcome::Unchanged
    );
    assert!(matches!(
        state.apply(ThemeEditorAction::SelectTheme("missing".to_owned())),
        ThemeEditorOutcome::Error(_)
    ));
    assert_eq!(state.status.kind, ThemeStatusKind::Error);
}

#[test]
fn editing_accent_marks_dirty_changes_the_palette_and_cancel_reverts() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    let before = state.current_eval().color("accent").map(str::to_owned);
    let outcome = state.apply(ThemeEditorAction::SetQuickHue(210.0));
    assert_eq!(outcome, ThemeEditorOutcome::Edited);
    assert!(state.dirty);
    assert_eq!(state.draft.dark.accent_h, 210.0);
    let after = state.current_eval().color("accent").map(str::to_owned);
    assert_ne!(before, after);
    assert!(state.accent_field().text.contains("210.0"));

    state.apply(ThemeEditorAction::StepAccentChroma(1.0));
    assert!(state.draft.dark.accent_c <= 0.2);
    state.apply(ThemeEditorAction::StepTint(0.01));
    assert!(state.draft.dark.tint <= 0.04);
    assert!(state.draft.dark.tint > 0.0);

    let outcome = state.apply(ThemeEditorAction::CancelEdit);
    assert_eq!(outcome, ThemeEditorOutcome::Reverted);
    assert!(!state.dirty);
    assert_eq!(state.draft.dark.accent_h, 152.0);
    assert_eq!(state.status.message, "Changes discarded");
}

#[test]
fn accent_input_validates_hex_and_oklch_and_reports_errors() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    state.set_accent_text("not a color");
    let outcome = state.apply(ThemeEditorAction::ApplyAccent);
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Error("Enter a hex or oklch() color.".to_owned())
    );
    assert_eq!(
        state.validation_error.as_deref(),
        Some("Enter a hex or oklch() color.")
    );
    assert_eq!(state.draft.dark.accent_h, 152.0);
    assert!(!state.dirty);

    state.set_accent_text("#3366ff");
    assert_eq!(
        state.apply(ThemeEditorAction::ApplyAccent),
        ThemeEditorOutcome::Edited
    );
    assert!(state.validation_error.is_none());
    assert!(state.dirty);
    assert!(state.draft.dark.accent_h > 240.0 && state.draft.dark.accent_h < 290.0);

    state.set_accent_text("oklch(0.6500 0.1200 40.0)");
    assert_eq!(
        state.apply(ThemeEditorAction::ApplyAccent),
        ThemeEditorOutcome::Edited
    );
    assert!((state.draft.dark.accent_h - 40.0).abs() < 0.001);
    assert!((state.draft.dark.accent_l - 0.65).abs() < 0.001);
}

#[test]
fn token_edits_validate_fix_failing_colors_and_update_the_result_text() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    assert_eq!(state.draft_result_text(), "Every text color meets AAA (7:1)");

    let outcome = state.apply(ThemeEditorAction::SetTokenColor {
        token: "fg-subtle".to_owned(),
        value: "oklch(0.5000 0.0100 152.0)".to_owned(),
    });
    assert_eq!(outcome, ThemeEditorOutcome::Edited);
    assert!(state.dirty);
    assert!(state.draft_has_fails());
    assert!(token_below(&state.draft_dark, "fg-subtle"));
    assert!(state.draft_result_text().starts_with("Below AAA in"));
    assert!(state.draft_result_text().contains("Dark"));
    assert!(state.current_seed().tokens.contains_key("fg-subtle"));

    let outcome = state.apply(ThemeEditorAction::FixColors);
    assert_eq!(outcome, ThemeEditorOutcome::Fixed);
    assert!(!state.draft_has_fails());
    assert!(state.fixed_note);
    assert_eq!(state.draft_result_text(), "Mailbox fixed the colors");
    assert_eq!(state.status.kind, ThemeStatusKind::Saved);
    assert_eq!(state.status.message, "Mailbox fixed the colors");

    let outcome = state.apply(ThemeEditorAction::SetTokenColor {
        token: "fg".to_owned(),
        value: "nope".to_owned(),
    });
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Error("Enter a valid color for fg.".to_owned())
    );
    assert_eq!(
        state.validation_error.as_deref(),
        Some("Enter a valid color for fg.")
    );
    assert!(!state.draft_has_fails());
}

#[test]
fn fixing_a_passing_theme_reports_the_aaa_message() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    assert_eq!(
        state.apply(ThemeEditorAction::FixColors),
        ThemeEditorOutcome::Info("Every text color meets AAA (7:1)".to_owned())
    );
    assert!(!state.dirty);
    assert!(!state.fixed_note);
    assert_eq!(state.status.kind, ThemeStatusKind::Info);
}

#[test]
fn save_commits_the_draft_clears_dirty_and_can_activate_the_theme() {
    let mut state = ThemeEditorState::demo();
    state.apply(ThemeEditorAction::SelectTheme("custom-paper".to_owned()));
    state.apply(ThemeEditorAction::SetQuickHue(25.0));
    assert!(state.dirty);

    let outcome = state.apply(ThemeEditorAction::Save { use_theme: true });
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Saved {
            id: "custom-paper".to_owned(),
            used: true,
        }
    );
    assert!(!state.dirty);
    assert_eq!(state.active_id, "custom-paper");
    assert_eq!(state.active_name(), "Paper");
    assert_eq!(state.status.kind, ThemeStatusKind::Saved);
    assert_eq!(state.status.message, "Theme saved and in use");
    assert_eq!(state.selected().unwrap().dark_seed.accent_h, 25.0);
    assert_eq!(state.draft.dark.accent_h, 25.0);
    assert!(state.draft.matches_entry(state.selected().unwrap()));

    state.apply(ThemeEditorAction::SetQuickHue(55.0));
    let outcome = state.apply(ThemeEditorAction::Save { use_theme: false });
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Saved {
            id: "custom-paper".to_owned(),
            used: false,
        }
    );
    assert_eq!(state.status.message, "Theme saved");
    assert_eq!(state.active_id, "custom-paper");
}

#[test]
fn builtin_and_stock_themes_are_read_only_and_protected() {
    let mut state = ThemeEditorState::demo();
    let edit = state.apply(ThemeEditorAction::StepAccentHue(15.0));
    assert!(matches!(edit, ThemeEditorOutcome::Error(_)));
    assert!(state.validation_error.is_some());
    assert!(!state.dirty);

    let delete = state.apply(ThemeEditorAction::DeleteSelected);
    assert!(matches!(delete, ThemeEditorOutcome::Error(_)));
    let export = state.apply(ThemeEditorAction::ExportSelected);
    assert!(matches!(export, ThemeEditorOutcome::Error(_)));
    assert!(state.deleted.is_none());

    state.apply(ThemeEditorAction::SelectTheme("stock:catppuccin".to_owned()));
    assert!(!state.editable());
    let delete = state.apply(ThemeEditorAction::DeleteSelected);
    assert_eq!(
        delete,
        ThemeEditorOutcome::Error("Built-in and stock themes cannot be deleted.".to_owned())
    );
    let export = state.apply(ThemeEditorAction::ExportSelected);
    assert_eq!(
        export,
        ThemeEditorOutcome::Exported("Catppuccin.mailbox-theme".to_owned())
    );
    assert!(state.export_text.as_deref().is_some_and(|text| {
        text.contains("mailbox-theme") && text.contains("Catppuccin")
    }));
}

#[test]
fn delete_switches_active_to_mailbox_and_undo_restores_the_theme() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    state.apply(ThemeEditorAction::Save { use_theme: true });
    assert_eq!(state.active_id, "custom-moss");

    let outcome = state.apply(ThemeEditorAction::DeleteSelected);
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Deleted {
            id: "custom-moss".to_owned(),
            was_active: true,
        }
    );
    assert!(state.entry("custom-moss").is_none());
    assert_eq!(state.active_id, THEME_ID_MAILBOX);
    assert_eq!(state.selected_id, THEME_ID_MAILBOX);
    assert_eq!(state.status.kind, ThemeStatusKind::Info);
    assert_eq!(state.status.message, "Deleted Moss");
    let deleted = state.deleted.as_ref().unwrap();
    assert_eq!(deleted.entry.id, "custom-moss");
    assert!(deleted.was_active);

    let outcome = state.apply(ThemeEditorAction::UndoDelete);
    assert_eq!(outcome, ThemeEditorOutcome::Undone("custom-moss".to_owned()));
    assert!(state.entry("custom-moss").is_some());
    assert_eq!(state.active_id, "custom-moss");
    assert_eq!(state.selected_id, "custom-moss");
    assert!(state.deleted.is_none());
    assert_eq!(state.status.kind, ThemeStatusKind::Saved);
    assert_eq!(state.status.message, "Restored Moss");
    assert!(!state.dirty);

    let again = state.apply(ThemeEditorAction::UndoDelete);
    assert_eq!(
        again,
        ThemeEditorOutcome::Info("Nothing to undo.".to_owned())
    );
}

#[test]
fn import_requires_input_reports_invalid_text_and_imports_valid_themes() {
    let mut state = ThemeEditorState::demo();
    state.set_import_text("   ");
    assert!(!state.import.ready);
    let outcome = state.apply(ThemeEditorAction::InspectImport);
    assert!(matches!(outcome, ThemeEditorOutcome::Error(_)));
    assert!(state.import.error.is_some());
    assert!(state.import.preview.is_none());

    state.set_import_text("this is not a theme");
    let outcome = state.apply(ThemeEditorAction::InspectImport);
    assert!(matches!(outcome, ThemeEditorOutcome::Error(_)));
    assert!(state
        .import
        .error
        .as_deref()
        .is_some_and(|message| message.contains("Mailbox could not read this theme")));

    state.set_import_text(LAGOON_IMPORT);
    assert!(state.import.ready);
    assert_eq!(
        state.apply(ThemeEditorAction::InspectImport),
        ThemeEditorOutcome::Info("Theme ready to import".to_owned())
    );
    let preview = state.import.preview.as_ref().unwrap();
    assert_eq!(preview.name, "Lagoon");
    assert!(!preview.below());
    assert_eq!(state.import.name, "Lagoon");
    assert!(state.import.existing_id.is_none());
    let decision = state.import_decision().unwrap();
    assert_eq!(decision.primary_label, "Import and use");
    assert!(decision.primary_use);
    assert!(!decision.primary_replace);
    assert_eq!(decision.secondary_label.as_deref(), Some("Only import"));

    let outcome = state.apply(ThemeEditorAction::ConfirmImport {
        replace: false,
        use_theme: true,
    });
    assert!(matches!(
        outcome,
        ThemeEditorOutcome::Imported {
            used: true,
            replaced: false,
            ..
        }
    ));
    let id = match outcome {
        ThemeEditorOutcome::Imported { id, .. } => id,
        _ => unreachable!(),
    };
    assert_eq!(state.active_id, id);
    assert_eq!(state.selected_id, id);
    assert_eq!(state.selected_name(), "Lagoon");
    assert_eq!(state.status.message, "Theme imported");
    assert!(state.import.preview.is_none());
    assert!(!state.dirty);
    assert!(state.entry(&id).is_some_and(|entry| entry.kind == ThemeKind::Custom));
}

#[test]
fn import_conflicts_get_a_free_name_and_below_aaa_themes_cannot_be_used() {
    let mut state = ThemeEditorState::demo();
    state.set_import_text(MOSS_IMPORT);
    assert_eq!(
        state.apply(ThemeEditorAction::InspectImport),
        ThemeEditorOutcome::Info("Theme ready to import".to_owned())
    );
    assert_eq!(state.import.name, "Moss 2");
    assert_eq!(state.import.existing_id.as_deref(), Some("custom-moss"));
    assert_eq!(state.import.existing_name.as_deref(), Some("Moss"));
    let decision = state.import_decision().unwrap();
    assert_eq!(decision.primary_label, "Replace Moss");
    assert!(decision.primary_replace);
    assert!(decision.primary_use);

    state.set_import_text(FAILING_IMPORT);
    assert_eq!(
        state.apply(ThemeEditorAction::InspectImport),
        ThemeEditorOutcome::Info("Theme ready to import".to_owned())
    );
    assert!(state.import.preview.as_ref().unwrap().below());
    let decision = state.import_decision().unwrap();
    assert!(decision.below);
    assert_eq!(decision.primary_label, "Import and edit");
    assert!(!decision.primary_use);
    assert_eq!(decision.secondary_label.as_deref(), Some("Only import"));

    let blocked = state.apply(ThemeEditorAction::ConfirmImport {
        replace: false,
        use_theme: true,
    });
    assert!(matches!(blocked, ThemeEditorOutcome::Error(_)));
    assert_eq!(state.active_id, THEME_ID_MAILBOX);
    assert!(state.entry("Lagoon").is_none());

    let imported = state.apply(ThemeEditorAction::ConfirmImport {
        replace: false,
        use_theme: false,
    });
    assert!(matches!(
        imported,
        ThemeEditorOutcome::Imported {
            used: false,
            replaced: false,
            ..
        }
    ));
    assert_eq!(state.active_id, THEME_ID_MAILBOX);
    assert_eq!(state.selected_name(), "Low Contrast");
    assert!(!state.draft_failing_versions().is_empty());
    assert_eq!(state.status.message, "Theme imported");
}

#[test]
fn import_from_file_sets_readiness_and_replaces_an_existing_theme() {
    let mut state = ThemeEditorState::demo();
    let outcome = state.apply(ThemeEditorAction::ImportSetFile {
        name: "Moss.mailbox-theme".to_owned(),
        text: MOSS_IMPORT.to_owned(),
    });
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Info("Theme ready to import".to_owned())
    );
    assert_eq!(state.import.source, ImportSource::File);
    assert_eq!(state.import.file_name, "Moss.mailbox-theme");
    let outcome = state.apply(ThemeEditorAction::ConfirmImport {
        replace: true,
        use_theme: true,
    });
    assert!(matches!(
        outcome,
        ThemeEditorOutcome::Imported {
            used: true,
            replaced: true,
            ..
        }
    ));
    assert_eq!(state.active_id, "custom-moss");
    assert_eq!(state.selected_name(), "Moss");
    assert_eq!(state.status.message, "Theme replaced");
    assert_eq!(state.entry("custom-moss").unwrap().dark_seed.accent_h, 210.0);
    assert!(state.import.preview.is_none());
}

#[test]
fn export_file_names_and_status_formatting_are_deterministic() {
    assert_eq!(export_file_name("Moss"), "Moss.mailbox-theme");
    assert_eq!(
        export_file_name("My Cool/Theme!"),
        "My-Cool-Theme.mailbox-theme"
    );
    assert_eq!(export_file_name("   "), "theme.mailbox-theme");
    assert_eq!(ratio_text(Some(8.25)), "8.3:1");
    assert_eq!(ratio_text(Some(7.0)), "7.0:1");
    assert_eq!(ratio_text(None), "Not checked");
    assert_eq!(token_need("fg-muted"), 8.5);
    assert_eq!(token_need("accent-solid"), 3.0);
    assert_eq!(token_need("fg"), 7.0);
    assert_eq!(token_need("fg-disabled"), 0.0);

    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    let outcome = state.apply(ThemeEditorAction::ExportSelected);
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Exported("Moss.mailbox-theme".to_owned())
    );
    assert_eq!(state.status.kind, ThemeStatusKind::Info);
    assert_eq!(state.status.message, "Exported Moss.mailbox-theme");
    assert!(state.export_text.as_deref().is_some_and(|text| {
        text.contains("\"name\": \"Moss\"") && text.contains("\"format\": \"mailbox-theme\"")
    }));
}

#[test]
fn empty_state_creates_a_theme_and_status_can_be_dismissed() {
    let mut state = ThemeEditorState::empty();
    assert!(state.entries.is_empty());
    assert!(state.selected().is_none());
    assert!(!state.editable());
    let outcome = state.apply(ThemeEditorAction::NewTheme);
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Created("custom-1".to_owned())
    );
    assert_eq!(state.entries.len(), 1);
    assert_eq!(state.selected_id, "custom-1");
    assert_eq!(state.selected_name(), "Untitled theme");
    assert!(state.editable());
    assert_eq!(state.status.kind, ThemeStatusKind::Info);
    assert_eq!(state.status.message, "New theme ready to edit");
    assert_eq!(
        state.apply(ThemeEditorAction::DismissStatus),
        ThemeEditorOutcome::Dismissed
    );
    assert_eq!(state.status.kind, ThemeStatusKind::Idle);
    assert!(!state.status.is_visible());
}

#[test]
fn duplicate_adds_a_personal_copy_with_a_unique_name() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    let outcome = state.apply(ThemeEditorAction::DuplicateSelected);
    assert!(matches!(outcome, ThemeEditorOutcome::Created(_)));
    let copy = state.selected().unwrap();
    assert_eq!(copy.name, "Moss copy");
    assert_eq!(copy.kind, ThemeKind::Custom);
    assert_eq!(copy.dark_seed, state.entry("custom-moss").unwrap().dark_seed);
    assert_eq!(state.active_id, THEME_ID_MAILBOX);
    assert!(!state.dirty);

    let outcome = state.apply(ThemeEditorAction::DuplicateSelected);
    assert!(matches!(outcome, ThemeEditorOutcome::Created(_)));
    assert_eq!(state.selected_name(), "Moss copy copy");
}

#[test]
fn tint_hue_edits_when_same_hue_is_off() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    assert!(state.current_seed().same_hue);
    let before = state.current_eval().color("surface-card").map(str::to_owned);
    assert_eq!(
        state.apply(ThemeEditorAction::ToggleSameHue),
        ThemeEditorOutcome::Edited
    );
    assert!(!state.current_seed().same_hue);
    assert_eq!(state.current_seed().tint_hue, 152.0);

    assert_eq!(
        state.apply(ThemeEditorAction::StepTintHue(60.0)),
        ThemeEditorOutcome::Edited
    );
    assert!((state.current_seed().tint_hue - 212.0).abs() < 0.001);
    assert_eq!(
        state.apply(ThemeEditorAction::SetTintHue(-30.0)),
        ThemeEditorOutcome::Edited
    );
    assert!((state.current_seed().tint_hue - 330.0).abs() < 0.001);
    let after = state.current_eval().color("surface-card").map(str::to_owned);
    assert_ne!(before, after);
    assert!(state.dirty);

    assert_eq!(
        state.apply(ThemeEditorAction::CancelEdit),
        ThemeEditorOutcome::Reverted
    );
    assert!(state.current_seed().same_hue);
    assert_eq!(state.current_seed().tint_hue, 152.0);
}

#[test]
fn activation_and_light_mode_theme_choice_update_active_ids() {
    let mut state = ThemeEditorState::demo();
    let outcome = state.apply(ThemeEditorAction::ActivateTheme("custom-moss".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Activated("custom-moss".to_owned())
    );
    assert_eq!(state.active_id, "custom-moss");
    assert_eq!(state.selected_id, "custom-moss");
    assert_eq!(state.active_name(), "Moss");
    assert_eq!(state.active_light_name(), "Moss");
    assert!(!state.has_light_override());

    let outcome = state.apply(ThemeEditorAction::SetLightTheme("custom-paper".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::LightThemeSet("custom-paper".to_owned())
    );
    assert_eq!(state.active_id_light, "custom-paper");
    assert_eq!(state.active_name(), "Moss");
    assert_eq!(state.active_light_name(), "Paper");
    assert_eq!(state.active_light_id(), "custom-paper");
    assert!(state.has_light_override());

    let outcome = state.apply(ThemeEditorAction::SetLightTheme(String::new()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::LightThemeSet(String::new())
    );
    assert!(!state.has_light_override());
    assert_eq!(state.active_light_id(), "custom-moss");

    assert!(matches!(
        state.apply(ThemeEditorAction::ActivateTheme("missing".to_owned())),
        ThemeEditorOutcome::Error(_)
    ));
    assert_eq!(state.active_id, "custom-moss");
}

#[test]
fn desktop_theme_unavailable_state_blocks_activation_and_light_choice() {
    let mut state = ThemeEditorState::demo_without_desktop();
    assert!(state.desktop_unavailable());
    assert!(state.entry_unavailable(state.entry(THEME_ID_DESKTOP).unwrap()));
    assert!(!state.entry_unavailable(state.entry(THEME_ID_MAILBOX).unwrap()));
    assert!(matches!(
        state.apply(ThemeEditorAction::ActivateTheme(THEME_ID_DESKTOP.to_owned())),
        ThemeEditorOutcome::Error(_)
    ));
    assert!(matches!(
        state.apply(ThemeEditorAction::SetLightTheme(THEME_ID_DESKTOP.to_owned())),
        ThemeEditorOutcome::Error(_)
    ));
    assert_eq!(state.active_id, THEME_ID_MAILBOX);
}

#[test]
fn delete_undo_window_expires_and_restores_the_light_choice() {
    let mut state = ThemeEditorState::demo();
    state.apply(ThemeEditorAction::ActivateTheme("custom-moss".to_owned()));
    state.apply(ThemeEditorAction::SetLightTheme("custom-paper".to_owned()));
    assert_eq!(state.selected_id, "custom-moss");
    assert_eq!(state.active_id_light, "custom-paper");

    let outcome = state.apply(ThemeEditorAction::DeleteTheme("custom-paper".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Deleted {
            id: "custom-paper".to_owned(),
            was_active: false,
        }
    );
    assert!(state.entry("custom-paper").is_none());
    assert_eq!(state.active_id_light, "");
    let deleted = state.deleted.as_ref().unwrap();
    assert!(deleted.was_active_light);
    assert_eq!(deleted.remaining_ms, UNDO_WINDOW_MS);
    assert_eq!(state.undo_remaining_seconds(), Some(8));

    assert!(!state.tick(4_000));
    assert_eq!(state.undo_remaining_seconds(), Some(4));
    let outcome = state.apply(ThemeEditorAction::UndoDelete);
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Undone("custom-paper".to_owned())
    );
    assert_eq!(state.active_id_light, "custom-paper");
    assert!(state.deleted.is_none());

    select_moss(&mut state);
    state.apply(ThemeEditorAction::SelectTheme("custom-paper".to_owned()));
    state.apply(ThemeEditorAction::DeleteSelected);
    assert!(state.deleted.is_some());
    assert!(!state.tick(7_999));
    assert!(state.deleted.is_some());
    assert!(state.tick(1));
    assert!(state.deleted.is_none());
    assert_eq!(
        state.apply(ThemeEditorAction::UndoDelete),
        ThemeEditorOutcome::Info("Nothing to undo.".to_owned())
    );
}

#[test]
fn import_errors_list_every_supported_source_and_capture_preview_data() {
    let mut state = ThemeEditorState::demo();
    state.set_import_text("this is not a theme");
    let outcome = state.apply(ThemeEditorAction::InspectImport);
    assert!(matches!(outcome, ThemeEditorOutcome::Error(_)));
    let error = state.import.error.clone().unwrap();
    for source in IMPORT_SOURCES {
        assert!(error.contains(source), "missing {source} in {error}");
    }
    assert!(error.contains(IMPORT_SOURCES_TEXT));

    let base16 = "base00: \"1e1e2e\"\nbase05: \"cdd6f4\"\nbase0D: \"89b4fa\"\n";
    state.set_import_text(base16);
    assert_eq!(
        state.apply(ThemeEditorAction::InspectImport),
        ThemeEditorOutcome::Info("Theme ready to import".to_owned())
    );
    let preview = state.import.preview.as_ref().unwrap();
    assert_eq!(preview.kind, "A base16 scheme");
    assert_eq!(preview.source_colors.len(), 3);
    assert!(preview.source_colors.iter().all(|color| color.starts_with('#')));
    assert!(preview.dark_only);
    assert!(!preview.light_only);
    assert!(state.import.error.is_none());
}

#[test]
fn single_color_groups_and_ground_explanations_follow_the_palette() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    assert_eq!(token_group("fg"), "text");
    assert_eq!(token_group("accent-solid"), "accent");
    assert_eq!(token_group("surface"), "surfaces");
    assert_eq!(ground_label("surface-card"), "message card");
    let groups = token_groups(&state.draft_dark);
    assert_eq!(groups.first().unwrap().0, "text");
    let explanation = token_explanation(&state.draft_dark, "fg").unwrap();
    assert!(explanation.starts_with("The lowest ratio is "));
    assert!(explanation.contains(":1, on the "));
    let ground = token_ground(&state.draft_dark, "fg").unwrap();
    assert!(!ground.is_empty());

    state.apply(ThemeEditorAction::SetTokenColor {
        token: "fg-subtle".to_owned(),
        value: "oklch(0.5000 0.0100 152.0)".to_owned(),
    });
    let groups = token_groups(&state.draft_dark);
    assert_eq!(groups.first().unwrap().0, "below");
    assert_eq!(groups.first().unwrap().1.len(), 1);
    assert_eq!(groups.first().unwrap().1[0].0, "fg-subtle");
    assert!(token_below(&state.draft_dark, "fg-subtle"));
}

#[test]
fn token_lightness_steps_and_reset_restore_the_original_color() {
    let mut state = ThemeEditorState::demo();
    select_moss(&mut state);
    let before = state.current_eval().color("fg").map(str::to_owned);
    assert_eq!(
        state.apply(ThemeEditorAction::StepTokenLightness {
            token: "fg".to_owned(),
            delta: -0.03,
        }),
        ThemeEditorOutcome::Edited
    );
    assert!(state.dirty);
    assert!(state.current_seed().tokens.contains_key("fg"));
    assert_ne!(state.current_eval().color("fg").map(str::to_owned), before);
    assert_eq!(
        state.apply(ThemeEditorAction::ResetToken("fg".to_owned())),
        ThemeEditorOutcome::Edited
    );
    assert_eq!(state.current_eval().color("fg").map(str::to_owned), before);
    assert!(!state.current_seed().tokens.contains_key("fg"));
    assert!(!state.dirty);
}

#[test]
fn context_menu_copy_export_and_delete_work_for_a_theme() {
    let mut state = ThemeEditorState::demo();
    assert_eq!(
        state.apply(ThemeEditorAction::OpenThemeMenu("custom-moss".to_owned())),
        ThemeEditorOutcome::MenuOpened("custom-moss".to_owned())
    );
    assert_eq!(state.menu_for.as_deref(), Some("custom-moss"));
    assert_eq!(
        state.apply(ThemeEditorAction::CloseThemeMenu),
        ThemeEditorOutcome::Closed
    );
    assert!(state.menu_for.is_none());

    let outcome = state.apply(ThemeEditorAction::CopyAsText("custom-moss".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Copied("custom-moss".to_owned())
    );
    assert!(state.copied_text.as_deref().is_some_and(|text| {
        text.contains("\"name\": \"Moss\"") && text.contains("mailbox-theme")
    }));
    assert_eq!(state.status.message, "Copied Moss as text");
    assert!(matches!(
        state.apply(ThemeEditorAction::CopyAsText(THEME_ID_MAILBOX.to_owned())),
        ThemeEditorOutcome::Error(_)
    ));

    let outcome = state.apply(ThemeEditorAction::ExportTheme("custom-moss".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Exported("Moss.mailbox-theme".to_owned())
    );
    assert!(state.export_text.as_deref().is_some_and(|text| {
        text.contains("\"name\": \"Moss\"") && text.contains("mailbox-theme")
    }));
    assert_eq!(state.status.message, "Exported Moss.mailbox-theme");

    let outcome = state.apply(ThemeEditorAction::DeleteTheme("custom-moss".to_owned()));
    assert_eq!(
        outcome,
        ThemeEditorOutcome::Deleted {
            id: "custom-moss".to_owned(),
            was_active: false,
        }
    );
    assert!(state.entry("custom-moss").is_none());
    assert!(state.deleted.is_some());
}

#[test]
fn active_palette_carries_layout_and_dark_inverted_colors() {
    let state = ThemeEditorState::demo();
    assert!(!state.entries.is_empty());

    let classic = state.active_palette(Layout::Classic, true);
    let islands = state.active_palette(Layout::Islands, true);
    let inverted = state.active_palette(Layout::Inverted, true);

    assert_eq!(classic.layout(), Layout::Classic);
    assert_eq!(islands.layout(), Layout::Islands);
    assert_eq!(inverted.layout(), Layout::Inverted);
    assert!(!classic.is_islands());
    assert!(islands.is_islands() && !islands.is_inverted());
    assert!(inverted.is_islands() && inverted.is_inverted());

    assert_eq!(islands.chrome(), islands.raw("chrome"));
    assert_eq!(islands.island(), islands.raw("island"));
    assert_eq!(inverted.chrome(), inverted.raw("inverted-chrome"));
    assert_eq!(inverted.island(), inverted.raw("inverted-island"));
    assert_ne!(
        format!("{:?}", islands.chrome()),
        format!("{:?}", inverted.chrome()),
        "dark inverted chrome must differ from islands chrome"
    );
    assert_ne!(
        format!("{:?}", islands.island()),
        format!("{:?}", inverted.island()),
        "dark inverted island must differ from islands island"
    );
    assert_ne!(
        format!("{:?}", islands.surface_card()),
        format!("{:?}", inverted.surface_card()),
        "dark inverted island card must differ from islands card"
    );
}

