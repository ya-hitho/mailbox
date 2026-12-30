//! Pure decision tests for the Keyboard editor screen.

use crate::keyboard::*;
use rune::{Key, KeyEvent, Mods};

fn press(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods::NONE,
    }
}

fn add_key(state: &mut KeyboardState, action: &str, keys: &str) {
    assert!(state.start_recording_for(action), "start {action}");
    for part in keys.split(',') {
        assert!(state.record_press(part), "record {part}");
    }
    assert_eq!(state.commit_recording(), Ok(()), "commit {action} {keys}");
}

#[test]
fn demo_groups_actions_presets_and_default_selection() {
    let state = KeyboardState::demo();
    assert_eq!(state.active_preset, "mailbox");
    assert_eq!(state.active_preset_name(), "Mailbox");
    assert_eq!(state.selected_action, Some("app.commandPalette"));
    assert_eq!(state.status, SaveStatus::Idle);
    assert!(!state.dirty);
    assert!(state.bindings.is_empty());
    assert!(state.set_aside.is_empty());
    let sections: Vec<&str> = KeyboardSection::ALL.iter().map(|s| s.title()).collect();
    assert_eq!(sections, vec!["Navigate", "Act", "Write", "Format", "Layout"]);
    for section in KeyboardSection::ALL {
        assert!(
            ACTIONS.iter().any(|action| action.section == section),
            "section {}",
            section.title()
        );
        assert!(!section.key().is_empty());
    }
    assert_eq!(
        state.keys_for("mail.archive"),
        vec![KeyChip {
            keys: "E".into(),
            built_in: true
        }]
    );
    let presets: Vec<(&str, &str)> = PRESETS.iter().map(|p| (p.id, p.name)).collect();
    assert_eq!(
        presets,
        vec![
            ("mailbox", "Mailbox"),
            ("superhuman", "Superhuman"),
            ("gmail", "Gmail"),
            ("thunderbird", "Thunderbird"),
        ]
    );
    assert_eq!(find_action("mail.archive").unwrap().label, "Archive");
    assert_eq!(action_label("missing.action"), "Unknown action");
}

#[test]
fn search_filters_by_label_words_and_key_hints_and_resets_selection() {
    let mut state = KeyboardState::demo();
    let all = state.visible_actions().len();
    assert_eq!(all, ACTIONS.len());
    state.set_query("arch");
    let ids: Vec<&str> = state.visible_actions().iter().map(|a| a.id).collect();
    assert!(ids.contains(&"mail.archive"));
    assert!(!ids.contains(&"mail.star"));
    state.set_query("go to star");
    assert_eq!(state.selected_action, Some("mail.goStarred"));
    assert_eq!(
        state.visible_actions().iter().map(|a| a.id).collect::<Vec<_>>(),
        vec!["mail.goStarred"]
    );
    state.set_query("ctrl shift l");
    assert_eq!(
        state.visible_actions().iter().map(|a| a.id).collect::<Vec<_>>(),
        vec!["mail.replyList", "compose.sendLater"]
    );
    state.set_query("zzzz");
    assert!(state.visible_actions().is_empty());
    assert!(state.visible_sections().is_empty());
    assert_eq!(state.selected_action, None);
    state.set_query("");
    assert_eq!(state.visible_actions().len(), all);
    assert_eq!(state.selected_action, Some("app.commandPalette"));
    state.move_selection(-1);
    assert_eq!(state.selected_action, Some(ACTIONS.last().unwrap().id));
    state.move_selection(1);
    assert_eq!(state.selected_action, Some(ACTIONS[0].id));
}

#[test]
fn chord_recording_starts_appends_backspaces_cancels_and_commits() {
    let mut state = KeyboardState::demo();
    assert!(state.start_recording());
    assert_eq!(
        state.recording.as_ref().map(|r| r.action),
        Some("app.commandPalette")
    );
    assert_eq!(
        state.recording_prompt().as_deref(),
        Some("Press a key for Command palette. Press Enter to keep, Esc to cancel.")
    );
    assert!(state.record_press("Y"));
    assert!(state.record_press("U"));
    assert_eq!(state.recording.as_ref().unwrap().presses, vec!["Y", "U"]);
    assert_eq!(
        state.recording_prompt().as_deref(),
        Some("Y then U then Enter. Backspace removes the last press.")
    );
    assert!(state.backspace_recording());
    assert_eq!(state.recording.as_ref().unwrap().presses, vec!["Y"]);
    assert_eq!(state.cancel_recording(), Some("app.commandPalette"));
    assert!(state.recording.is_none());
    assert_eq!(state.recording_prompt(), None);
    assert!(!state.dirty);
    assert!(!state.start_recording_for("gone.action"));
    assert!(state.start_recording_for("mail.star"));
    assert!(state.record_press("Y"));
    assert_eq!(state.commit_recording(), Ok(()));
    assert!(state.recording.is_none());
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "mail.star",
            keys: "Y".into()
        }]
    );
    assert!(state.dirty);
    assert_eq!(state.status, SaveStatus::Dirty);
    assert_eq!(
        state.keys_for("mail.star"),
        vec![
            KeyChip {
                keys: "S".into(),
                built_in: true
            },
            KeyChip {
                keys: "Y".into(),
                built_in: false
            },
        ]
    );
}

#[test]
fn key_events_map_to_presses_and_tab_is_refused() {
    let mut state = KeyboardState::demo();
    assert!(state.start_recording_for("mail.archive"));
    assert!(state.handle_key(&press(Key::Text("g".into()))));
    assert!(state.handle_key(&press(Key::Text("u".into()))));
    assert_eq!(state.recording.as_ref().unwrap().presses, vec!["G", "U"]);
    assert!(state.handle_key(&press(Key::Enter)));
    assert!(state.recording.is_none());
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "mail.archive",
            keys: "G,U".into()
        }]
    );
    assert!(state.start_recording_for("mail.star"));
    assert!(state.handle_key(&press(Key::Tab)));
    assert_eq!(
        state.record_error.as_deref(),
        Some("Tab moves between controls. Press another key.")
    );
    assert!(state.recording.is_some());
    assert!(state.handle_key(&press(Key::Escape)));
    assert!(state.recording.is_none());
    assert!(state.start_recording_for("mail.details"));
    let ctrl_k = KeyEvent {
        key: Key::Text("k".into()),
        mods: Mods {
            ctrl: true,
            ..Mods::NONE
        },
    };
    assert!(state.handle_key(&ctrl_k));
    assert_eq!(
        state.recording.as_ref().unwrap().presses,
        vec!["Ctrl+K"]
    );
}

#[test]
fn reserved_system_one_step_and_text_keys_are_refused() {
    let mut state = KeyboardState::demo();
    assert!(state.start_recording_for("mail.star"));
    assert!(state.record_press("Delete"));
    let error = state.commit_recording().unwrap_err();
    assert_eq!(error, KeyboardError::Reserved("Delete".into()));
    assert_eq!(
        state.record_error.as_deref(),
        Some("Delete belongs to text fields and lists. Press another key.")
    );
    assert!(state.recording.is_some());
    assert!(state.recording.as_ref().unwrap().presses.is_empty());
    assert!(state.bindings.is_empty());
    assert!(!state.dirty);
    assert!(state.record_press("Meta+X"));
    let error = state.commit_recording().unwrap_err();
    assert_eq!(error, KeyboardError::System("Meta+X".into()));
    assert_eq!(
        state.record_error.as_deref(),
        Some("Your desktop uses Meta+X. Press another key.")
    );
    assert_eq!(
        state.check_keys("mail.star", "Ctrl+A"),
        Err(KeyboardError::Reserved("Ctrl+A".into()))
    );
    assert_eq!(
        state.check_keys("compose.send", "G,U"),
        Err(KeyboardError::OneStepOnly {
            action: "compose.send".into(),
            key: "G,U".into()
        })
    );
    assert_eq!(
        state.check_keys("compose.send", "G,U").unwrap_err().message(),
        "Send takes one press, not G U. Press one key."
    );
    assert_eq!(
        state.check_keys("compose.attach", "A"),
        Err(KeyboardError::TypesText("A".into()))
    );
    assert_eq!(
        state.check_keys("compose.attach", "A").unwrap_err().message(),
        "A types text while you write. Add Ctrl or Alt."
    );
}

#[test]
fn clashes_refuse_commit_list_the_other_action_and_allow_shadows() {
    let mut state = KeyboardState::demo();
    assert!(state.start_recording_for("mail.star"));
    assert!(state.record_press("E"));
    let error = state.commit_recording().unwrap_err();
    match &error {
        KeyboardError::Clashes { key, clashes } => {
            assert_eq!(key, "E");
            assert_eq!(clashes.len(), 1);
            assert_eq!(clashes[0].action, "mail.archive");
            assert_eq!(clashes[0].kind, ClashKind::Conflict);
            assert!(clashes[0].built_in);
            assert!(clashes[0].blocks());
        }
        other => panic!("expected clash, got {other:?}"),
    }
    assert_eq!(
        state.record_error.as_deref(),
        Some("E is already used by Archive. Press another key.")
    );
    assert!(state.refusal.is_some());
    assert!(state.bindings.is_empty());
    assert!(state.recording.is_some());
    assert!(state.recording.as_ref().unwrap().presses.is_empty());
    match state.check_keys("mail.star", "G").unwrap_err() {
        KeyboardError::Clashes { key, clashes } => {
            assert_eq!(key, "G");
            let first = clashes.first().unwrap();
            assert_eq!(first.kind, ClashKind::Prefix);
            assert_eq!(first.action, "app.goMail");
            assert!(first.shorter);
            assert!(first.built_in);
            assert!(clashes.iter().all(|clash| clash.kind == ClashKind::Prefix));
        }
        other => panic!("expected prefix clash, got {other:?}"),
    }
    let shadows = state.check_keys("compose.attach", "Ctrl+B").unwrap();
    assert_eq!(shadows.len(), 1);
    assert_eq!(shadows[0].kind, ClashKind::Shadow);
    assert_eq!(shadows[0].action, "editor.bold");
    assert!(!shadows[0].blocks());
    assert!(!shadows[0].narrower);
}

#[test]
fn preset_switch_switches_keys_and_keeps_user_keys_aside_until_it_can_restore() {
    let mut state = KeyboardState::demo();
    add_key(&mut state, "app.commandPalette", "Ctrl+Shift+P");
    let preview = state.preset_clashes("superhuman");
    assert_eq!(
        preview,
        vec![SetAside {
            action: "app.commandPalette",
            keys: "Ctrl+Shift+P".into(),
            blocked_by: "compose.popOut".into(),
            blocked_keys: "Ctrl+Shift+P".into(),
        }]
    );
    assert_eq!(state.bindings.len(), 1);
    assert!(!state.apply_preset("missing"));
    assert_eq!(state.active_preset, "mailbox");
    assert!(state.apply_preset("superhuman"));
    assert_eq!(state.active_preset, "superhuman");
    assert_eq!(
        state.keys_for("mail.selectAll"),
        vec![KeyChip {
            keys: "Ctrl+Shift+A".into(),
            built_in: true
        }]
    );
    assert!(state.bindings.is_empty());
    assert_eq!(
        state.set_aside,
        vec![SetAside {
            action: "app.commandPalette",
            keys: "Ctrl+Shift+P".into(),
            blocked_by: "compose.popOut".into(),
            blocked_keys: "Ctrl+Shift+P".into(),
        }]
    );
    assert!(state.apply_preset("mailbox"));
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "app.commandPalette",
            keys: "Ctrl+Shift+P".into()
        }]
    );
    assert!(state.set_aside.is_empty());
    assert!(!state.apply_preset("mailbox"));
}

#[test]
fn reset_undo_redo_remove_and_save_status_keep_expected_payloads() {
    let mut state = KeyboardState::demo();
    assert!(!state.reset_to_default());
    assert!(!state.undo());
    assert!(!state.redo());
    add_key(&mut state, "mail.archive", "Y");
    assert!(state.apply_preset("gmail"));
    assert!(state.reset_to_default());
    assert_eq!(state.active_preset, "mailbox");
    assert!(state.bindings.is_empty());
    assert!(state.set_aside.is_empty());
    assert!(state.dirty);
    assert!(state.undo());
    assert_eq!(state.active_preset, "gmail");
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "mail.archive",
            keys: "Y".into()
        }]
    );
    assert!(state.can_redo());
    assert!(state.redo());
    assert_eq!(state.active_preset, "mailbox");
    assert!(state.bindings.is_empty());
    add_key(&mut state, "mail.archive", "Y");
    let save = state.save();
    assert_eq!(save.preset, "mailbox");
    assert_eq!(save.saved, r#"[{"action":"mail.archive","keys":"Y"}]"#);
    assert_eq!(
        state.status,
        SaveStatus::Saved("Saved for this session".into())
    );
    assert!(!state.dirty);
    assert_eq!(
        state.save_payload(),
        KeyboardSave {
            preset: "mailbox".into(),
            saved: r#"[{"action":"mail.archive","keys":"Y"}]"#.into()
        }
    );
    add_key(&mut state, "mail.star", "Ctrl+Shift+Y");
    assert!(state.dirty);
    assert_eq!(state.status, SaveStatus::Dirty);
    state.begin_save();
    assert_eq!(state.status, SaveStatus::Saving);
    state.fail_save("Profile is read-only");
    assert_eq!(
        state.status,
        SaveStatus::Error("Profile is read-only".into())
    );
    assert!(state.dirty);
    assert!(state.remove_user_binding("mail.star", "Ctrl+Shift+Y"));
    assert!(!state.remove_user_binding("mail.star", "Ctrl+Shift+Y"));
    assert_eq!(state.user_bindings_for("mail.star").len(), 0);
}

#[test]
fn duplicate_keys_load_errors_and_save_errors_have_plain_messages() {
    let mut state = KeyboardState::demo();
    add_key(&mut state, "mail.archive", "Y");
    assert_eq!(
        state.check_keys("mail.archive", "Y"),
        Err(KeyboardError::Duplicate {
            action: "mail.archive".into(),
            key: "Y".into()
        })
    );
    assert_eq!(
        state.check_keys("mail.archive", "Y").unwrap_err().message(),
        "Archive has Y already. Press another key."
    );
    assert_eq!(
        state.check_keys("missing.action", "Y"),
        Err(KeyboardError::UnknownAction("missing.action".into()))
    );
    assert_eq!(
        state.check_keys("mail.star", "G,,U"),
        Err(KeyboardError::InvalidKeys("G,,U".into()))
    );
    state.load_error = Some("The profile could not be read.".into());
    state.clear_load_error();
    assert!(state.load_error.is_none());
    assert_eq!(KeyboardError::NotRecording.message(), "Start a recording first.");
    assert_eq!(KeyboardError::EmptyKey.message(), "Press a key first.");
    assert_eq!(KeyboardError::TooMany.message(), "A key can have four presses at most.");
    assert_eq!(
        KeyboardError::Save("Profile is read-only".into()).message(),
        "Profile is read-only"
    );
    state.start_recording_for("mail.star");
    assert_eq!(state.commit_recording(), Err(KeyboardError::EmptyKey));
    assert!(state.recording_prompt().is_some());
    assert_eq!(state.cancel_recording(), Some("mail.star"));
    assert_eq!(state.cancel_recording(), None);
}

#[test]
fn action_table_covers_all_keymap_actions_and_presets() {
    use std::collections::BTreeSet;
    assert_eq!(ACTIONS.len(), 96);
    let ids: BTreeSet<&str> = ACTIONS.iter().map(|def| def.id).collect();
    assert_eq!(ids.len(), 96);
    for def in ACTIONS {
        assert!(!def.label.is_empty(), "label {}", def.id);
        assert!(!def.scopes.is_empty(), "scopes {}", def.id);
        assert!(!def.keys.is_empty(), "keys {}", def.id);
    }
    for section in KeyboardSection::ALL {
        assert!(
            ACTIONS.iter().any(|def| def.section == section),
            "section {}",
            section.title()
        );
    }
    assert_eq!(
        find_action("editor.outdent").unwrap().keys.to_vec(),
        vec!["Ctrl+["]
    );
    assert_eq!(
        find_action("calendar.today").unwrap().keys.to_vec(),
        vec!["T"]
    );
    assert_eq!(
        find_action("booking.confirm").unwrap().keys.to_vec(),
        vec!["Ctrl+Enter"]
    );
    assert_eq!(
        find_action("mail.selectDown").unwrap().scopes.to_vec(),
        vec![Scope::Mail]
    );
    assert_eq!(
        find_action("attachment.save").unwrap().scopes.to_vec(),
        vec![Scope::Attachment, Scope::Preview]
    );
    for preset in PRESETS {
        for def in ACTIONS {
            assert!(
                !preset.keys_of(def).is_empty(),
                "{} {}",
                preset.id,
                def.id
            );
        }
    }
    let superhuman = preset_by_id("superhuman").unwrap();
    assert_eq!(
        superhuman
            .keys_of(find_action("calendar.newEvent").unwrap())
            .to_vec(),
        vec!["B", "Ctrl+N"]
    );
    let thunderbird = preset_by_id("thunderbird").unwrap();
    assert_eq!(
        thunderbird
            .keys_of(find_action("calendar.today").unwrap())
            .to_vec(),
        vec!["Alt+End"]
    );
}

#[test]
fn conflict_offers_move_replace_and_replace_them() {
    // Move it here: a conflict with one key of one's own moves that binding aside.
    let mut state = KeyboardState::demo();
    add_key(&mut state, "mail.star", "Y");
    assert!(state.start_recording_for("mail.archive"));
    assert!(state.record_press("Y"));
    assert!(matches!(
        state.commit_recording(),
        Err(KeyboardError::Clashes { .. })
    ));
    let pending = state.pending_conflict.clone().expect("pending conflict");
    assert_eq!(pending.offer, ConflictOffer::MoveHere);
    assert_eq!(pending.keys, "Y");
    assert_eq!(pending.clashes.len(), 1);
    assert_eq!(pending.clashes[0].action, "mail.star");
    assert!(state.recording.is_some());
    match state.move_conflict() {
        Ok(outcome) => {
            assert_eq!(outcome.offer, ConflictOffer::MoveHere);
            assert_eq!(outcome.moved_aside.len(), 1);
        }
        other => panic!("expected move outcome, got {other:?}"),
    }
    assert!(state.pending_conflict.is_none());
    assert!(state.recording.is_none());
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "mail.archive",
            keys: "Y".into()
        }]
    );
    assert_eq!(
        state.set_aside,
        vec![SetAside {
            action: "mail.star",
            keys: "Y".into(),
            blocked_by: "mail.archive",
            blocked_keys: "Y".into(),
        }]
    );

    // Replace it: a prefix clash with one key of one's own removes that key.
    let mut state = KeyboardState::demo();
    add_key(&mut state, "mail.star", "Y,U");
    assert!(state.start_recording_for("mail.archive"));
    assert!(state.record_press("Y"));
    assert!(state.commit_recording().is_err());
    let pending = state.pending_conflict.clone().expect("pending conflict");
    assert_eq!(pending.offer, ConflictOffer::ReplaceIt);
    let outcome = state.accept_conflict().expect("replace");
    assert_eq!(outcome.offer, ConflictOffer::ReplaceIt);
    assert_eq!(
        outcome.removed,
        vec![UserBinding {
            action: "mail.star",
            keys: "Y,U".into()
        }]
    );
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "mail.archive",
            keys: "Y".into()
        }]
    );
    assert!(state.set_aside.is_empty());

    // Replace them: several keys of one's own that block the recorded key.
    let mut state = KeyboardState::demo();
    add_key(&mut state, "mail.star", "Y,Z");
    add_key(&mut state, "mail.move", "Y,U");
    assert!(state.start_recording_for("mail.archive"));
    assert!(state.record_press("Y"));
    assert!(state.commit_recording().is_err());
    let pending = state.pending_conflict.clone().expect("pending conflict");
    assert_eq!(pending.offer, ConflictOffer::ReplaceThem);
    assert_eq!(pending.clashes.len(), 2);
    let outcome = state.replace_all_conflicts().expect("replace them");
    assert_eq!(outcome.removed.len(), 2);
    assert_eq!(
        state.bindings,
        vec![UserBinding {
            action: "mail.archive",
            keys: "Y".into()
        }]
    );
    assert!(state.set_aside.is_empty());

    // Cancel clears the offer and the recording.
    let mut state = KeyboardState::demo();
    add_key(&mut state, "mail.star", "Y");
    assert!(state.start_recording_for("mail.archive"));
    assert!(state.record_press("Y"));
    assert!(state.commit_recording().is_err());
    assert!(state.cancel_conflict());
    assert!(state.pending_conflict.is_none());
    assert!(state.recording.is_none());
    assert_eq!(state.bindings.len(), 1);

    // A built-in clash stays a refusal with no offer.
    let mut state = KeyboardState::demo();
    assert!(state.start_recording_for("mail.star"));
    assert!(state.record_press("E"));
    assert!(state.commit_recording().is_err());
    assert!(state.pending_conflict.is_none());
    assert_eq!(state.recording.as_ref().unwrap().presses.len(), 0);
}

#[test]
fn preset_switch_and_reset_ask_for_confirmation() {
    let mut state = KeyboardState::demo();
    add_key(&mut state, "app.commandPalette", "Ctrl+Shift+P");
    assert!(state.choose_preset("superhuman"));
    assert_eq!(state.active_preset, "mailbox");
    let prompt = state.pending_preset.clone().expect("preset prompt");
    assert_eq!(prompt.preset, "superhuman");
    assert_eq!(prompt.clashes.len(), 1);
    assert_eq!(prompt.clashes[0].action, "app.commandPalette");
    assert!(state.cancel_preset());
    assert!(state.pending_preset.is_none());
    assert_eq!(state.active_preset, "mailbox");
    assert!(state.choose_preset("superhuman"));
    assert!(state.confirm_preset());
    assert_eq!(state.active_preset, "superhuman");
    assert!(state.bindings.is_empty());
    assert_eq!(state.set_aside.len(), 1);
    assert!(state.apply_preset("gmail"));
    assert!(!state.choose_preset("gmail"));
    assert!(!state.choose_preset("missing"));

    // Reset lists own keys and set-aside keys, and Undo restores them.
    let mut state = KeyboardState::demo();
    add_key(&mut state, "mail.archive", "Y");
    add_key(&mut state, "app.commandPalette", "Ctrl+Shift+P");
    assert!(state.choose_preset("superhuman"));
    assert!(state.confirm_preset());
    assert!(state.request_reset());
    let prompt = state.pending_reset.clone().expect("reset prompt");
    assert!(!prompt.unreadable);
    assert_eq!(prompt.entries.len(), 2);
    assert_eq!(prompt.entries[0].kind, ResetEntryKind::Own);
    assert_eq!(prompt.entries[0].action, "mail.archive");
    assert_eq!(prompt.entries[1].kind, ResetEntryKind::Aside);
    assert_eq!(prompt.entries[1].action, "app.commandPalette");
    assert!(state.cancel_reset());
    assert_eq!(state.active_preset, "superhuman");
    assert_eq!(state.bindings.len(), 1);
    assert!(state.request_reset());
    assert!(state.confirm_reset());
    assert_eq!(state.active_preset, "mailbox");
    assert!(state.bindings.is_empty());
    assert!(state.set_aside.is_empty());
    assert!(state.undo());
    assert_eq!(state.active_preset, "superhuman");
    assert_eq!(state.bindings.len(), 1);
    assert_eq!(state.set_aside.len(), 1);
}

#[test]
fn key_search_matches_keys_and_carries_an_unmatched_key_to_the_recorder() {
    let mut state = KeyboardState::demo();
    assert!(state.set_key_search(true));
    assert!(state.add_key_search_press("G"));
    assert!(state.add_key_search_press("M"));
    assert_eq!(state.key_search_query(), "G,M");
    let ids: Vec<&str> = state
        .visible_actions()
        .iter()
        .map(|def| def.id)
        .collect();
    assert_eq!(ids, vec!["app.goMail"]);
    assert!(state.backspace_key_search());
    assert_eq!(state.key_search_query(), "G");
    assert!(state.visible_actions().is_empty());
    assert!(state.backspace_key_search());
    assert_eq!(state.key_search_query(), "");
    assert_eq!(state.visible_actions().len(), ACTIONS.len());

    // No match + clear leaves the pressed key waiting for the next recorder.
    assert!(state.set_key_search(false));
    assert!(state.set_key_search(true));
    assert!(state.add_key_search_press("Z"));
    assert!(state.add_key_search_press("Q"));
    assert!(state.visible_actions().is_empty());
    assert!(state.clear_search());
    assert!(state.waiting_key.is_some());
    assert_eq!(
        state.waiting_key.as_deref(),
        Some(&["Z".to_string(), "Q".to_string()][..])
    );
    assert!(!state.key_search);
    assert!(state.start_recording_for("mail.star"));
    assert_eq!(
        state.recording.as_ref().unwrap().presses,
        vec!["Z".to_string(), "Q".to_string()]
    );
    assert!(state.waiting_key.is_none());
    assert!(state.cancel_recording().is_some());

    // A key search with a match does not leave a waiting key.
    assert!(state.set_key_search(true));
    assert!(state.add_key_search_press("G"));
    assert!(state.add_key_search_press("S"));
    assert!(!state.visible_actions().is_empty());
    assert!(state.clear_search());
    assert!(state.waiting_key.is_none());

    // Key events route to the key search field while it is open.
    assert!(state.set_key_search(true));
    assert!(state.handle_key(&press(Key::Text("g".into()))));
    assert!(state.handle_key(&press(Key::Text("i".into()))));
    assert_eq!(state.key_search_query(), "G,I");
    assert!(state.handle_key(&press(Key::Escape)));
    assert!(!state.key_search);
    assert!(state.waiting_key.is_none());
}

#[test]
fn problems_model_unreadable_mixed_aside_and_actions() {
    let mut state = KeyboardState::demo();
    let saved = r#"[{"action":"mail.archive","keys":"Y"},{"action":"app.commandPalette","keys":"Ctrl+Shift+P"},{"action":"gone.action","keys":"Z"},{"action":"mail.star","keys":"G,,U"}]"#;
    state.load_saved("superhuman", saved);
    assert_eq!(state.active_preset, "superhuman");
    assert_eq!(state.bindings.len(), 1);
    assert_eq!(state.set_aside.len(), 1);
    assert_eq!(state.load_problems.len(), 2);
    assert_eq!(state.problem_kind(), ProblemKind::Mixed);
    assert!(!state.whole_problem());
    let problems = state.keyboard_problems();
    assert_eq!(problems.len(), 3);
    assert_eq!(problems[0].reason, ProblemReason::UnknownAction);
    assert_eq!(problems[1].reason, ProblemReason::DidNotLoad);
    assert_eq!(problems[2].reason, ProblemReason::Aside);
    assert!(problems[2].is_aside());
    assert!(state.remove_problem_at(0));
    assert_eq!(state.keyboard_problems().len(), 2);
    assert!(state.remove_problem_at(1));
    assert_eq!(state.keyboard_problems().len(), 1);
    assert!(state.clear_problems());
    assert!(state.keyboard_problems().is_empty());
    assert!(state.undo());
    assert_eq!(state.keyboard_problems().len(), 1);
    assert!(!state.remove_problem_at(5));

    let mut state = KeyboardState::demo();
    state.load_saved("mailbox", "not json");
    assert!(state.whole_problem());
    assert_eq!(state.problem_kind(), ProblemKind::Load);
    assert!(state.request_reset());
    let prompt = state.pending_reset.clone().expect("reset prompt");
    assert!(prompt.unreadable);
    assert!(prompt.entries.is_empty());
    assert!(state.confirm_reset());
    assert!(state.load_problems.is_empty());
    assert!(!state.whole_problem());
}
