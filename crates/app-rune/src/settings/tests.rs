//! Pure decision and formatting tests for the Settings screen.

use std::collections::BTreeMap;

use crate::settings::*;
use mailbox_app_core::settings::{AccountNotifyScope, NotifyScope, ThemeMode};
use mailbox_ui_rune::{Layout, Palette};
use rune::{El, TextEdit};

#[test]
fn sections_keep_order_labels_icons_and_wrap_navigation() {
    let titles: Vec<&str> = Section::ALL.iter().map(|section| section.title()).collect();
    assert_eq!(
        titles,
        vec![
            "General",
            "Appearance",
            "Compose",
            "Keyboard",
            "Accounts",
            "Import and export",
            "Notifications",
            "Privacy",
            "Booking",
            "AI",
            "Advanced",
            "About",
        ]
    );
    for (index, section) in Section::ALL.iter().enumerate() {
        assert_eq!(section.index(), index);
        assert!(!section.key().is_empty());
        assert!(!section.icon().is_empty());
        assert!(!section.summary().is_empty());
        assert!(mailbox_ui_rune::icons::exists(section.icon()));
    }
    assert_eq!(Section::General.previous(), Section::About);
    assert_eq!(Section::About.next(), Section::General);
    assert_eq!(Section::Appearance.next(), Section::Compose);
    assert_eq!(Section::Compose.next(), Section::Keyboard);
    assert_eq!(Section::Keyboard.next(), Section::Accounts);
    assert_eq!(Section::Privacy.next(), Section::Booking);
    assert_eq!(Section::Compose.title(), "Compose");
    assert_eq!(Section::Keyboard.title(), "Keyboard");
    assert_eq!(Section::Privacy.title(), "Privacy");
    assert_eq!(Section::Privacy.icon(), "shield");
    assert_eq!(Section::Keyboard.icon(), "keyboard");
    assert_eq!(Section::Compose.icon(), "pencil");
}

#[test]
fn section_navigation_uses_actions_and_rejects_planning() {
    let mut state = SettingsState::demo();
    assert_eq!(state.section, Section::General);
    assert_eq!(
        state.apply(SettingsAction::SelectSection(Section::Accounts)),
        ApplyOutcome::Section(Section::Accounts)
    );
    assert_eq!(state.section, Section::Accounts);
    assert_eq!(
        state.apply(SettingsAction::SelectSection(Section::Accounts)),
        ApplyOutcome::Unchanged
    );
    assert_eq!(
        state.apply(SettingsAction::NextSection),
        ApplyOutcome::Section(Section::ImportExport)
    );
    assert_eq!(
        state.apply(SettingsAction::PreviousSection),
        ApplyOutcome::Section(Section::Accounts)
    );
    assert_eq!(
        state.apply(SettingsAction::SelectSection(Section::Keyboard)),
        ApplyOutcome::Section(Section::Keyboard)
    );
    assert_eq!(
        state.apply(SettingsAction::SelectSection(Section::Privacy)),
        ApplyOutcome::Section(Section::Privacy)
    );
    state.section = Section::About;
    assert_eq!(
        state.apply(SettingsAction::NextSection),
        ApplyOutcome::Section(Section::General)
    );

    let rejected = plan_setting(&state, &SettingsAction::SelectSection(Section::About));
    assert_eq!(
        rejected,
        Err(Reject {
            message: strings::REJECT_UNSUPPORTED.to_owned(),
        })
    );
    for action in [
        SettingsAction::NextSection,
        SettingsAction::PreviousSection,
        SettingsAction::RequestExport,
        SettingsAction::RequestImport,
        SettingsAction::RequestDefaultMail,
        SettingsAction::SetKeyboardQuery("quit".to_owned()),
        SettingsAction::ResetKeyboard,
        SettingsAction::DismissStatus,
    ] {
        assert_eq!(
            plan_setting(&state, &action),
            Err(Reject {
                message: strings::REJECT_UNSUPPORTED.to_owned(),
            })
        );
    }
}

#[test]
fn keyboard_rows_filter_by_name_and_keys_and_keyboard_actions_work() {
    use super::view::keyboard_row_matches;
    let mut state = SettingsState::demo();
    assert_eq!(
        state.apply(SettingsAction::SetKeyboardQuery("ctrl+q".to_owned())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(state.keyboard_query.text, "ctrl+q");
    assert!(keyboard_row_matches("Quit", &["Ctrl+Q"], &[], "quit"));
    assert!(keyboard_row_matches("Quit", &["Ctrl+Q"], &[], "ctrl+q"));
    assert!(keyboard_row_matches("Quit", &["Ctrl+Q"], &[], "ctrl + q"));
    assert!(keyboard_row_matches(
        "Command palette",
        &["Ctrl+.", "Ctrl+P"],
        &["X"],
        "x"
    ));
    assert!(keyboard_row_matches("Archive", &["E"], &[], "arch"));
    assert!(keyboard_row_matches("Delete", &["#", "Delete"], &[], "delete"));
    assert!(!keyboard_row_matches("Archive", &["E"], &[], "ctrl+q"));
    assert!(keyboard_row_matches("Archive", &["E"], &[], "   "));
    assert_eq!(
        state.apply(SettingsAction::SetKeyboardQuery(String::new())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(state.keyboard_query.text, "");
    assert_eq!(
        state.apply(SettingsAction::ResetKeyboard),
        ApplyOutcome::Info(strings::RESET_KEYS_INFO.to_owned())
    );
    assert_eq!(state.status, WriteStatus::info(strings::RESET_KEYS_INFO));
}

#[test]
fn booking_email_and_own_editor_plans_and_apply() {
    let mut state = SettingsState::demo();
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetBookingNotifyEmail(false)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::BookingNotifyEmail(false),
            writes: vec![StoreWrite::BookingNotifyEmail(false)],
        }))
    );
    assert_eq!(
        StoreWrite::BookingNotifyEmail(false).key(),
        "booking/notifyEmail"
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetBookingNotifyEmail(true)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetOwnEditor(true)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::OwnEditor(true),
            writes: vec![StoreWrite::OwnEditor(true)],
        }))
    );
    assert_eq!(StoreWrite::OwnEditor(true).key(), "advanced/textEditor");
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetOwnEditor(false)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        state.apply(SettingsAction::SetBookingNotifyEmail(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::BookingNotifyEmail(false),
            persisted: false,
        }
    );
    assert!(!state.booking_notify_email);
    assert_eq!(
        state.apply(SettingsAction::SetOwnEditor(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::OwnEditor(true),
            persisted: false,
        }
    );
    assert!(state.own_editor);
}

#[test]
fn appearance_plans_name_typed_store_keys_and_demo_writes_are_session_only() {
    let state = SettingsState::demo();
    let cases = [
        (
            SettingsAction::SetMode(ThemeMode::Dark),
            SettingsChange::Mode(ThemeMode::Dark),
            StoreWrite::Mode(ThemeMode::Dark),
            "appearance/mode",
        ),
        (
            SettingsAction::SetLayout(Layout::Islands),
            SettingsChange::Layout(Layout::Islands),
            StoreWrite::Layout(Layout::Islands),
            "appearance/layout",
        ),
        (
            SettingsAction::SetDensity(Density::Comfortable),
            SettingsChange::Density(Density::Comfortable),
            StoreWrite::Density(Density::Comfortable),
            "appearance/density",
        ),
        (
            SettingsAction::SetTextSize(TextSize::Larger),
            SettingsChange::TextSize(TextSize::Larger),
            StoreWrite::TextSize(TextSize::Larger),
            "appearance/textSize",
        ),
        (
            SettingsAction::SetReadingPane(ReadingPane::Bottom),
            SettingsChange::ReadingPane(ReadingPane::Bottom),
            StoreWrite::ReadingPane(ReadingPane::Bottom),
            "appearance/readingPane",
        ),
        (
            SettingsAction::SetSidebarCounts(SidebarCounts::Unread),
            SettingsChange::SidebarCounts(SidebarCounts::Unread),
            StoreWrite::SidebarCounts(SidebarCounts::Unread),
            "appearance/sidebarCounts",
        ),
        (
            SettingsAction::SetMotion(MotionPreference::Reduced),
            SettingsChange::Motion(MotionPreference::Reduced),
            StoreWrite::Motion(MotionPreference::Reduced),
            "appearance/motion",
        ),
        (
            SettingsAction::SetSmoothScrolling(false),
            SettingsChange::SmoothScrolling(false),
            StoreWrite::SmoothScrolling(false),
            "appearance/smoothScrolling",
        ),
    ];
    for (action, change, write, key) in cases {
        assert_eq!(write.key(), key);
        assert_eq!(
            plan_setting(&state, &action),
            Ok(PlanResult::Change(SettingPlan {
                change,
                writes: vec![write],
            }))
        );
    }
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetMode(ThemeMode::System)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetLayout(Layout::Classic)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(
            &state,
            &SettingsAction::SetReadingPane(ReadingPane::Right)
        ),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(
            &state,
            &SettingsAction::SetSidebarCounts(SidebarCounts::New)
        ),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetMotion(MotionPreference::System)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetSmoothScrolling(true)),
        Ok(PlanResult::Unchanged)
    );

    let mut state = state;
    assert_eq!(
        state.apply(SettingsAction::SetMode(ThemeMode::Dark)),
        ApplyOutcome::Applied {
            change: SettingsChange::Mode(ThemeMode::Dark),
            persisted: false,
        }
    );
    assert_eq!(state.mode, ThemeMode::Dark);
    assert_eq!(state.status, WriteStatus::saved(strings::STATUS_SESSION));
    let outcome = state.apply(SettingsAction::SetLayout(Layout::Inverted));
    assert_eq!(
        outcome,
        ApplyOutcome::Applied {
            change: SettingsChange::Layout(Layout::Inverted),
            persisted: false,
        }
    );
    assert_eq!(state.layout, Layout::Inverted);
    assert_eq!(
        state.apply(SettingsAction::SetTextSize(TextSize::Smaller)),
        ApplyOutcome::Applied {
            change: SettingsChange::TextSize(TextSize::Smaller),
            persisted: false,
        }
    );
    assert_eq!(state.text_size, TextSize::Smaller);
    assert_eq!(
        state.apply(SettingsAction::SetReadingPane(ReadingPane::Bottom)),
        ApplyOutcome::Applied {
            change: SettingsChange::ReadingPane(ReadingPane::Bottom),
            persisted: false,
        }
    );
    assert_eq!(state.reading_pane, ReadingPane::Bottom);
    assert_eq!(
        state.apply(SettingsAction::SetSidebarCounts(SidebarCounts::Unread)),
        ApplyOutcome::Applied {
            change: SettingsChange::SidebarCounts(SidebarCounts::Unread),
            persisted: false,
        }
    );
    assert_eq!(state.sidebar_counts, SidebarCounts::Unread);
    assert_eq!(
        state.apply(SettingsAction::SetMotion(MotionPreference::Full)),
        ApplyOutcome::Applied {
            change: SettingsChange::Motion(MotionPreference::Full),
            persisted: false,
        }
    );
    assert_eq!(state.motion, MotionPreference::Full);
    assert_eq!(
        state.apply(SettingsAction::SetSmoothScrolling(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::SmoothScrolling(false),
            persisted: false,
        }
    );
    assert!(!state.smooth_scrolling);
}

#[test]
fn general_photos_privacy_and_sync_plans_keep_typed_keys_and_session_only_fields() {
    let mut state = SettingsState::demo();
    let cases = [
        (
            SettingsAction::SetCloseAction(CloseAction::Quit),
            SettingsChange::CloseAction(CloseAction::Quit),
            StoreWrite::CloseAction(CloseAction::Quit),
            "notifications/closeAction",
        ),
        (
            SettingsAction::SetGravatar(true),
            SettingsChange::Gravatar(true),
            StoreWrite::Gravatar(true),
            "privacy/gravatar",
        ),
        (
            SettingsAction::SetCompanyLogos(true),
            SettingsChange::CompanyLogos(true),
            StoreWrite::CompanyLogos(true),
            "privacy/companyLogos",
        ),
        (
            SettingsAction::SetRemoteImages(true),
            SettingsChange::RemoteImages(true),
            StoreWrite::BlockRemoteImages(false),
            "privacy/blockRemoteImages",
        ),
    ];
    for (action, change, write, key) in cases {
        assert_eq!(write.key(), key);
        assert_eq!(
            plan_setting(&state, &action),
            Ok(PlanResult::Change(SettingPlan {
                change,
                writes: vec![write],
            }))
        );
    }
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetCloseAction(CloseAction::Background)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetGravatar(false)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetCompanyLogos(false)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetRemoteImages(false)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetAvatarStyle(AvatarStyle::Initials)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetSyncWindow(SyncWindow::Days14)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetAvatarStyle(AvatarStyle::Notionists)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::AvatarStyle(AvatarStyle::Notionists),
            writes: vec![StoreWrite::AvatarStyle(AvatarStyle::Notionists)],
        }))
    );
    assert_eq!(
        StoreWrite::AvatarStyle(AvatarStyle::Notionists).key(),
        "appearance/senderFace"
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetSyncWindow(SyncWindow::Days30)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::SyncWindow(SyncWindow::Days30),
            writes: Vec::new(),
        }))
    );

    assert_eq!(
        state.apply(SettingsAction::SetCloseAction(CloseAction::Quit)),
        ApplyOutcome::Applied {
            change: SettingsChange::CloseAction(CloseAction::Quit),
            persisted: false,
        }
    );
    assert_eq!(state.close_action, CloseAction::Quit);
    assert_eq!(
        state.apply(SettingsAction::SetAvatarStyle(AvatarStyle::OpenPeeps)),
        ApplyOutcome::Applied {
            change: SettingsChange::AvatarStyle(AvatarStyle::OpenPeeps),
            persisted: false,
        }
    );
    assert_eq!(state.avatar_style, AvatarStyle::OpenPeeps);
    assert_eq!(
        state.apply(SettingsAction::SetSyncWindow(SyncWindow::Year)),
        ApplyOutcome::Applied {
            change: SettingsChange::SyncWindow(SyncWindow::Year),
            persisted: false,
        }
    );
    assert_eq!(state.sync_window, SyncWindow::Year);
    assert_eq!(
        state.apply(SettingsAction::SetGravatar(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::Gravatar(true),
            persisted: false,
        }
    );
    assert!(state.gravatar);
    assert_eq!(
        state.apply(SettingsAction::SetCompanyLogos(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::CompanyLogos(true),
            persisted: false,
        }
    );
    assert!(state.company_logos);
    assert_eq!(
        state.apply(SettingsAction::SetRemoteImages(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::RemoteImages(true),
            persisted: false,
        }
    );
    assert!(state.remote_images);
    assert_eq!(
        state.apply(SettingsAction::RequestDefaultMail),
        ApplyOutcome::Info(strings::DEFAULT_MAIL_INFO.to_owned())
    );
    assert_eq!(state.status, WriteStatus::info(strings::DEFAULT_MAIL_INFO));
}

#[test]
fn invalid_prepared_pages_are_rejected_and_values_snap_for_loading() {
    let mut state = SettingsState::demo();
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetPreparedPages(3)),
        Err(Reject {
            message: strings::REJECT_PREPARED.to_owned(),
        })
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetPreparedPages(-2)),
        Err(Reject {
            message: strings::REJECT_PREPARED.to_owned(),
        })
    );
    assert_eq!(
        state.apply(SettingsAction::SetPreparedPages(3)),
        ApplyOutcome::Error(strings::REJECT_PREPARED.to_owned())
    );
    assert_eq!(state.prepared_pages, 2);
    assert_eq!(state.status, WriteStatus::error(strings::REJECT_PREPARED));

    assert_eq!(
        plan_setting(&state, &SettingsAction::SetPreparedPages(4)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::PreparedPages(4),
            writes: vec![StoreWrite::PreparedPages(4)],
        }))
    );
    assert_eq!(
        state.apply(SettingsAction::SetPreparedPages(0)),
        ApplyOutcome::Applied {
            change: SettingsChange::PreparedPages(0),
            persisted: false,
        }
    );
    assert_eq!(state.prepared_pages, 0);

    assert_eq!(normalize_prepared_pages(-10), 0);
    assert_eq!(normalize_prepared_pages(1), 0);
    assert_eq!(normalize_prepared_pages(2), 2);
    assert_eq!(normalize_prepared_pages(3), 2);
    assert_eq!(normalize_prepared_pages(4), 4);
    assert_eq!(normalize_prepared_pages(99), 4);
}

#[test]
fn notification_booking_agent_and_advanced_plans_use_expected_keys() {
    let state = SettingsState::demo();
    let cases = [
        (
            SettingsAction::SetNotifyScope(NotifyScope::All),
            SettingsChange::NotifyScope(NotifyScope::All),
            StoreWrite::NotifyScope(NotifyScope::All),
            "notifications/scope",
        ),
        (
            SettingsAction::SetNotifyPeople(false),
            SettingsChange::NotifyPeople(false),
            StoreWrite::NotifyPeople(false),
            "notifications/people",
        ),
        (
            SettingsAction::SetNotifyLogin(false),
            SettingsChange::NotifyLogin(false),
            StoreWrite::NotifyLogin(false),
            "notifications/login",
        ),
        (
            SettingsAction::SetBookingNotify(false),
            SettingsChange::BookingNotify(false),
            StoreWrite::BookingNotify(false),
            "booking/notify",
        ),
        (
            SettingsAction::SetSearchOnServer(false),
            SettingsChange::SearchOnServer(false),
            StoreWrite::SearchOnServer(false),
            "advanced/searchOnServer",
        ),
    ];
    for (action, change, write, key) in cases {
        assert_eq!(write.key(), key);
        assert_eq!(
            plan_setting(&state, &action),
            Ok(PlanResult::Change(SettingPlan {
                change,
                writes: vec![write],
            }))
        );
    }
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetAgentAccess(AgentAccess::ReadOnly)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::AgentAccess(AgentAccess::ReadOnly),
            writes: vec![StoreWrite::AgentEnabled(true)],
        }))
    );
    assert_eq!(StoreWrite::AgentEnabled(true).key(), "ai/enabled");
    assert_eq!(
        for_agent_plan(&state),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::AgentAccess(AgentAccess::ReadWrite),
            writes: vec![StoreWrite::AgentEnabled(true)],
        }))
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetAgentAccess(AgentAccess::Off)),
        Ok(PlanResult::Unchanged)
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetKeyboardHints(false)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::KeyboardHints(false),
            writes: vec![StoreWrite::KeyboardHints(false)],
        }))
    );
    assert_eq!(
        StoreWrite::KeyboardHints(false).key(),
        "appearance/keyboardHints"
    );

    let mut state = state;
    assert_eq!(
        state.apply(SettingsAction::SetAgentAccess(AgentAccess::ReadWrite)),
        ApplyOutcome::Applied {
            change: SettingsChange::AgentAccess(AgentAccess::ReadWrite),
            persisted: false,
        }
    );
    assert_eq!(state.agent_access, AgentAccess::ReadWrite);
    assert_eq!(
        state.apply(SettingsAction::SetKeyboardHints(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::KeyboardHints(false),
            persisted: false,
        }
    );
    assert!(!state.keyboard_hints);
}

fn for_agent_plan(state: &SettingsState) -> Result<PlanResult, Reject> {
    plan_setting(state, &SettingsAction::SetAgentAccess(AgentAccess::ReadWrite))
}

#[test]
fn demo_and_no_profile_runs_stay_in_memory_and_block_backup_actions() {
    let mut demo = SettingsState::demo();
    assert_eq!(demo.storage_kind(), StorageKind::Demo);
    assert_eq!(demo.storage_kind().label(), strings::STORAGE_DEMO);
    assert_eq!(
        demo.storage_kind().description(),
        strings::STORAGE_SESSION_DESC
    );
    assert_eq!(demo.readiness(), ImportExportReadiness::Demo);
    assert!(!demo.readiness().is_ready());
    assert_eq!(demo.readiness().label(), strings::UNAVAILABLE);
    assert_eq!(demo.readiness().message(), strings::IMPORT_EXPORT_UNAVAILABLE);
    assert_eq!(
        demo.apply(SettingsAction::RequestExport),
        ApplyOutcome::Error(strings::EXPORT_UNAVAILABLE.to_owned())
    );
    assert_eq!(demo.status, WriteStatus::error(strings::EXPORT_UNAVAILABLE));
    assert_eq!(
        demo.apply(SettingsAction::RequestImport),
        ApplyOutcome::Error(strings::IMPORT_UNAVAILABLE.to_owned())
    );
    assert_eq!(
        demo.apply(SettingsAction::RequestExport),
        ApplyOutcome::Error(strings::EXPORT_UNAVAILABLE.to_owned())
    );

    let mut memory = SettingsState::in_memory();
    assert_eq!(memory.storage_kind(), StorageKind::NoProfile);
    assert_eq!(memory.storage_kind().label(), strings::STORAGE_IN_MEMORY);
    assert_eq!(memory.readiness(), ImportExportReadiness::NoProfile);
    assert_eq!(
        memory.apply(SettingsAction::SetDensity(Density::Comfortable)),
        ApplyOutcome::Applied {
            change: SettingsChange::Density(Density::Comfortable),
            persisted: false,
        }
    );
    assert_eq!(memory.density, Density::Comfortable);
    assert_eq!(memory.status, WriteStatus::saved(strings::STATUS_SESSION));

    assert_eq!(
        SettingsState::from_optional_store(None, true).storage_kind(),
        StorageKind::Demo
    );
    assert_eq!(
        SettingsState::from_optional_store(None, false).storage_kind(),
        StorageKind::NoProfile
    );
}

#[test]
fn store_failure_keeps_the_old_value_and_a_retry_commits() {
    let mut state = SettingsState::in_memory();
    state.mode = ThemeMode::Light;
    let plan = match plan_setting(&state, &SettingsAction::SetMode(ThemeMode::Dark)) {
        Ok(PlanResult::Change(plan)) => plan,
        other => panic!("expected a change plan, got {other:?}"),
    };
    assert_eq!(
        state.finish_plan(plan.clone(), Err(())),
        ApplyOutcome::Error(strings::STATUS_SAVE_ERROR.to_owned())
    );
    assert_eq!(state.mode, ThemeMode::Light);
    assert_eq!(state.status, WriteStatus::error(strings::STATUS_SAVE_ERROR));

    assert_eq!(
        state.finish_plan(plan, Ok(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::Mode(ThemeMode::Dark),
            persisted: true,
        }
    );
    assert_eq!(state.mode, ThemeMode::Dark);
    assert_eq!(state.status, WriteStatus::saved(strings::STATUS_SAVED));
}

#[test]
fn labels_scales_about_info_and_loading_status_format_cleanly() {
    assert_eq!(TextSize::Smaller.scale(), 0.92);
    assert_eq!(TextSize::Default.scale(), 1.0);
    assert_eq!(TextSize::Larger.scale(), 1.125);
    assert_eq!(TextSize::parse("smaller"), Some(TextSize::Smaller));
    assert_eq!(TextSize::parse("default"), Some(TextSize::Default));
    assert_eq!(TextSize::parse("larger"), Some(TextSize::Larger));
    assert_eq!(TextSize::parse("huge"), None);
    assert_eq!(Density::Compact.as_str(), "compact");
    assert_eq!(Density::Comfortable.as_str(), "comfortable");
    assert_eq!(Density::parse("comfortable"), Some(Density::Comfortable));
    assert_eq!(Density::parse("wide"), None);
    assert_eq!(Density::Compact.label(), strings::COMPACT);

    assert_eq!(ReadingPane::Right.as_str(), "right");
    assert_eq!(ReadingPane::Bottom.as_str(), "bottom");
    assert_eq!(ReadingPane::parse("bottom"), Some(ReadingPane::Bottom));
    assert_eq!(ReadingPane::parse("left"), None);
    assert_eq!(ReadingPane::Right.label(), strings::READING_PANE_RIGHT);
    assert_eq!(ReadingPane::Bottom.detail(), strings::READING_PANE_BOTTOM_DETAIL);

    assert_eq!(SidebarCounts::New.as_str(), "new");
    assert_eq!(SidebarCounts::Unread.as_str(), "unread");
    assert_eq!(SidebarCounts::parse("unread"), Some(SidebarCounts::Unread));
    assert_eq!(SidebarCounts::parse("all"), None);
    assert_eq!(SidebarCounts::New.next(), SidebarCounts::Unread);
    assert_eq!(SidebarCounts::Unread.label(), strings::SIDEBAR_COUNTS_UNREAD);
    assert_eq!(
        SidebarCounts::New.description(),
        strings::SIDEBAR_COUNTS_NEW_DESC
    );

    assert_eq!(MotionPreference::System.as_str(), "system");
    assert_eq!(MotionPreference::Full.as_str(), "full");
    assert_eq!(MotionPreference::Reduced.as_str(), "reduced");
    assert_eq!(MotionPreference::parse("full"), Some(MotionPreference::Full));
    assert_eq!(MotionPreference::parse("none"), None);
    assert_eq!(
        MotionPreference::Reduced.label(),
        strings::MOTION_REDUCED
    );

    assert_eq!(CloseAction::Background.as_str(), "background");
    assert_eq!(CloseAction::Quit.as_str(), "quit");
    assert_eq!(CloseAction::parse("quit"), Some(CloseAction::Quit));
    assert_eq!(CloseAction::parse("sleep"), None);
    assert_eq!(CloseAction::Background.next(), CloseAction::Quit);
    assert_eq!(CloseAction::Quit.label(), strings::CLOSE_ACTION_QUIT);

    assert_eq!(AvatarStyle::ALL.len(), 8);
    assert_eq!(AvatarStyle::parse("initials"), Some(AvatarStyle::Initials));
    assert_eq!(
        AvatarStyle::parse("open-peeps"),
        Some(AvatarStyle::OpenPeeps)
    );
    assert_eq!(
        AvatarStyle::parse("notionists-neutral"),
        Some(AvatarStyle::Notionists)
    );
    assert_eq!(
        AvatarStyle::parse("lorelei-neutral"),
        Some(AvatarStyle::Lorelei)
    );
    assert_eq!(AvatarStyle::parse("adventurer"), Some(AvatarStyle::Adventurer));
    assert_eq!(AvatarStyle::parse("micah"), Some(AvatarStyle::Micah));
    assert_eq!(AvatarStyle::parse("thumbs"), Some(AvatarStyle::Thumbs));
    assert_eq!(AvatarStyle::parse("big-smile"), Some(AvatarStyle::BigSmile));
    assert_eq!(AvatarStyle::parse("unknown"), None);
    assert_eq!(AvatarStyle::Initials.label(), strings::AVATAR_INITIALS);
    assert_eq!(AvatarStyle::OpenPeeps.label(), strings::AVATAR_OPEN_PEEPS);
    assert_eq!(AvatarStyle::BigSmile.label(), strings::AVATAR_BIG_SMILE);
    assert_eq!(AvatarStyle::BigSmile.as_str(), "big-smile");
    assert!(AvatarStyle::Initials.is_initials());
    assert!(!AvatarStyle::Lorelei.is_initials());

    assert_eq!(SyncWindow::ALL.len(), 5);
    assert_eq!(SyncWindow::Days14.as_str(), "14");
    assert_eq!(SyncWindow::Year.as_str(), "365");
    assert_eq!(SyncWindow::All.as_str(), "all");
    assert_eq!(SyncWindow::parse("all"), Some(SyncWindow::All));
    assert_eq!(SyncWindow::parse("7"), None);
    assert_eq!(SyncWindow::All.next(), SyncWindow::Days14);
    assert_eq!(SyncWindow::Year.label(), strings::SYNC_WINDOW_YEAR);

    assert_eq!(AgentAccess::Off.is_enabled(), false);
    assert_eq!(AgentAccess::ReadOnly.is_enabled(), true);
    assert_eq!(AgentAccess::ReadWrite.as_str(), "read-write");
    assert_eq!(AgentAccess::ReadWrite.label(), strings::AGENT_READ_WRITE);
    assert_eq!(
        AgentAccess::ReadOnly.description(),
        strings::AGENT_READ_ONLY_DESC
    );

    assert_eq!(theme_is_dark(ThemeMode::Dark, false), true);
    assert_eq!(theme_is_dark(ThemeMode::Light, true), false);
    assert_eq!(theme_is_dark(ThemeMode::System, true), true);
    assert_eq!(theme_is_dark(ThemeMode::System, false), false);
    assert_eq!(effective_text_scale(f32::NAN), 1.0);
    assert_eq!(effective_text_scale(0.0), 1.0);
    assert_eq!(effective_text_scale(1.125), 1.125);

    let about = AboutInfo::new("1.2.3", "email.mailbox.Mailbox", "/tmp/profile");
    assert_eq!(about.version, "1.2.3");
    assert_eq!(about.app_id, "email.mailbox.Mailbox");
    assert_eq!(about.profile, "/tmp/profile");
    assert_eq!(about.license, strings::LICENSE_TEXT);

    let mut state = SettingsState::in_memory();
    state.begin_save();
    assert_eq!(state.status, WriteStatus::saving());
    assert_eq!(state.status.kind, StatusKind::Saving);
    assert_eq!(state.apply(SettingsAction::DismissStatus), ApplyOutcome::Dismissed);
    assert_eq!(state.status, WriteStatus::idle());
    assert_eq!(state.status.kind, StatusKind::Idle);
    assert_eq!(WriteStatus::info("Ready").kind, StatusKind::Info);
}

#[test]
fn appearance_missing_controls_plan_apply_and_font_picker_filter() {
    let mut state = SettingsState::demo();
    let cases = [
        (
            SettingsAction::SetHideTitleBar(false),
            SettingsChange::HideTitleBar(false),
            StoreWrite::HideTitleBar(false),
            "appearance/hideTitleBar",
        ),
        (
            SettingsAction::SetFont("Geist Mono".to_owned()),
            SettingsChange::Font("Geist Mono".to_owned()),
            StoreWrite::Font("Geist Mono".to_owned()),
            "appearance/font",
        ),
        (
            SettingsAction::SetAccountStyle(AccountStyle::Dot),
            SettingsChange::AccountStyle(AccountStyle::Dot),
            StoreWrite::AccountStyle(AccountStyle::Dot),
            "appearance/accountStyle",
        ),
        (
            SettingsAction::SetRelativeTimestamps(false),
            SettingsChange::RelativeTimestamps(false),
            StoreWrite::RelativeTimestamps(false),
            "appearance/relativeTimestamps",
        ),
        (
            SettingsAction::SetDimReadThreads(false),
            SettingsChange::DimReadThreads(false),
            StoreWrite::DimReadThreads(false),
            "appearance/dimReadThreads",
        ),
        (
            SettingsAction::SetMatchHtmlMail(false),
            SettingsChange::MatchHtmlMail(false),
            StoreWrite::MatchHtmlMail(false),
            "appearance/matchHtmlMail",
        ),
    ];
    for (action, change, write, key) in cases {
        assert_eq!(write.key(), key);
        assert_eq!(
            plan_setting(&state, &action),
            Ok(PlanResult::Change(SettingPlan {
                change,
                writes: vec![write],
            }))
        );
    }
    for action in [
        SettingsAction::SetHideTitleBar(true),
        SettingsAction::SetFont("System".to_owned()),
        SettingsAction::SetFont(" system ".to_owned()),
        SettingsAction::SetAccountStyle(AccountStyle::Bar),
        SettingsAction::SetRelativeTimestamps(true),
        SettingsAction::SetDimReadThreads(true),
        SettingsAction::SetMatchHtmlMail(true),
    ] {
        assert_eq!(plan_setting(&state, &action), Ok(PlanResult::Unchanged));
    }
    assert_eq!(
        plan_setting(&state, &SettingsAction::SetFont("   ".to_owned())),
        Err(Reject {
            message: strings::REJECT_FONT.to_owned(),
        })
    );
    assert_eq!(
        state.apply(SettingsAction::SetFont("  ".to_owned())),
        ApplyOutcome::Error(strings::REJECT_FONT.to_owned())
    );

    assert_eq!(
        state.apply(SettingsAction::SetHideTitleBar(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::HideTitleBar(false),
            persisted: false,
        }
    );
    assert!(!state.hide_title_bar);
    assert_eq!(
        state.apply(SettingsAction::SetFont("Geist".to_owned())),
        ApplyOutcome::Applied {
            change: SettingsChange::Font("Geist".to_owned()),
            persisted: false,
        }
    );
    assert_eq!(state.font, "Geist");
    assert_eq!(
        state.apply(SettingsAction::SetAccountStyle(AccountStyle::Icon)),
        ApplyOutcome::Applied {
            change: SettingsChange::AccountStyle(AccountStyle::Icon),
            persisted: false,
        }
    );
    assert_eq!(state.account_style, AccountStyle::Icon);
    assert_eq!(
        state.apply(SettingsAction::SetRelativeTimestamps(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::RelativeTimestamps(false),
            persisted: false,
        }
    );
    assert!(!state.relative_timestamps);
    assert_eq!(
        state.apply(SettingsAction::SetDimReadThreads(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::DimReadThreads(false),
            persisted: false,
        }
    );
    assert!(!state.dim_read_threads);
    assert_eq!(
        state.apply(SettingsAction::SetMatchHtmlMail(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::MatchHtmlMail(false),
            persisted: false,
        }
    );
    assert!(!state.match_html_mail);

    assert_eq!(
        FONT_CHOICES.to_vec(),
        vec![
            "System",
            "Geist",
            "Geist Mono",
            "Noto Sans",
            "JetBrains Mono"
        ]
    );
    assert_eq!(font_display_label(""), "System");
    assert_eq!(font_display_label("system"), "System");
    assert_eq!(font_display_label("Noto Sans"), "Noto Sans");
    assert_eq!(font_store_value("System"), "system");
    assert_eq!(font_store_value("Geist"), "Geist");
    assert_eq!(state.apply(SettingsAction::SetFontQuery("mono".to_owned())), ApplyOutcome::Unchanged);
    assert_eq!(
        state.filtered_font_choices(),
        vec!["Geist Mono", "JetBrains Mono"]
    );
    assert_eq!(state.apply(SettingsAction::SetFontQuery("geist".to_owned())), ApplyOutcome::Unchanged);
    assert_eq!(state.filtered_font_choices(), vec!["Geist", "Geist Mono"]);
    assert_eq!(state.apply(SettingsAction::SetFontQuery("none".to_owned())), ApplyOutcome::Unchanged);
    assert!(state.filtered_font_choices().is_empty());

    assert_eq!(AccountStyle::ALL.len(), 4);
    assert_eq!(AccountStyle::parse("avatar"), Some(AccountStyle::Avatar));
    assert_eq!(AccountStyle::parse("missing"), None);
    assert_eq!(AccountStyle::Avatar.next(), AccountStyle::Bar);
    assert_eq!(AccountStyle::Dot.label(), strings::ACCOUNT_STYLE_DOT);
    assert_eq!(AccountStyle::Icon.detail(), strings::ACCOUNT_STYLE_ICON_DETAIL);
}

#[test]
fn compose_settings_plans_apply_domains_and_snippets() {
    let mut state = SettingsState::demo();
    let cases = [
        (
            SettingsAction::SetPlainText(true),
            SettingsChange::PlainText(true),
            StoreWrite::PlainText(true),
            "compose/plainText",
        ),
        (
            SettingsAction::SetUndoSend(UndoSend::Seconds10),
            SettingsChange::UndoSend(UndoSend::Seconds10),
            StoreWrite::UndoSend(UndoSend::Seconds10),
            "compose/undoSend",
        ),
        (
            SettingsAction::SetReplyDefault(ReplyDefault::ReplyAll),
            SettingsChange::ReplyDefault(ReplyDefault::ReplyAll),
            StoreWrite::ReplyDefault(ReplyDefault::ReplyAll),
            "compose/replyDefault",
        ),
        (
            SettingsAction::SetMarkExternal(true),
            SettingsChange::MarkExternal(true),
            StoreWrite::MarkExternal(true),
            "compose/markExternal",
        ),
        (
            SettingsAction::SetInternalDomains("example.com, example.org".to_owned()),
            SettingsChange::InternalDomains("example.com, example.org".to_owned()),
            StoreWrite::InternalDomains("example.com, example.org".to_owned()),
            "compose/internalDomains",
        ),
    ];
    for (action, change, write, key) in cases {
        assert_eq!(write.key(), key);
        assert_eq!(
            plan_setting(&state, &action),
            Ok(PlanResult::Change(SettingPlan {
                change,
                writes: vec![write],
            }))
        );
    }
    for action in [
        SettingsAction::SetPlainText(false),
        SettingsAction::SetUndoSend(UndoSend::Seconds5),
        SettingsAction::SetReplyDefault(ReplyDefault::Reply),
        SettingsAction::SetMarkExternal(false),
        SettingsAction::SetInternalDomains("   ".to_owned()),
    ] {
        assert_eq!(plan_setting(&state, &action), Ok(PlanResult::Unchanged));
    }

    assert_eq!(
        state.apply(SettingsAction::SetPlainText(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::PlainText(true),
            persisted: false,
        }
    );
    assert!(state.compose_plain_text);
    assert_eq!(
        state.apply(SettingsAction::SetUndoSend(UndoSend::Seconds30)),
        ApplyOutcome::Applied {
            change: SettingsChange::UndoSend(UndoSend::Seconds30),
            persisted: false,
        }
    );
    assert_eq!(state.undo_send, UndoSend::Seconds30);
    assert_eq!(
        state.apply(SettingsAction::SetReplyDefault(ReplyDefault::ReplyAll)),
        ApplyOutcome::Applied {
            change: SettingsChange::ReplyDefault(ReplyDefault::ReplyAll),
            persisted: false,
        }
    );
    assert_eq!(state.reply_default, ReplyDefault::ReplyAll);
    assert_eq!(
        state.apply(SettingsAction::SetMarkExternal(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::MarkExternal(true),
            persisted: false,
        }
    );
    assert!(state.mark_external);
    assert_eq!(
        state.apply(SettingsAction::SetInternalDomains(
            "  example.com, example.org  ".to_owned()
        )),
        ApplyOutcome::Applied {
            change: SettingsChange::InternalDomains("example.com, example.org".to_owned()),
            persisted: false,
        }
    );
    assert_eq!(state.internal_domains, "example.com, example.org");
    assert_eq!(state.domains_input.text, "example.com, example.org");

    assert_eq!(
        state.apply(SettingsAction::SetDomainsInput("example.net".to_owned())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(state.domains_input.text, "example.net");
    assert_eq!(
        plan_setting(&state, &SettingsAction::SubmitInternalDomains),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::InternalDomains("example.net".to_owned()),
            writes: vec![StoreWrite::InternalDomains("example.net".to_owned())],
        }))
    );
    assert_eq!(
        state.apply(SettingsAction::SubmitInternalDomains),
        ApplyOutcome::Applied {
            change: SettingsChange::InternalDomains("example.net".to_owned()),
            persisted: false,
        }
    );
    assert_eq!(state.internal_domains, "example.net");
    assert_eq!(
        state.apply(SettingsAction::SubmitInternalDomains),
        ApplyOutcome::Unchanged
    );

    assert_eq!(UndoSend::ALL.len(), 5);
    assert_eq!(UndoSend::parse("10"), Some(UndoSend::Seconds10));
    assert_eq!(UndoSend::parse("15"), None);
    assert_eq!(UndoSend::Off.seconds(), 0);
    assert_eq!(UndoSend::Seconds20.label(), strings::UNDO_SEND_20);
    assert_eq!(UndoSend::Seconds30.next(), UndoSend::Off);
    assert_eq!(ReplyDefault::parse("replyAll"), Some(ReplyDefault::ReplyAll));
    assert_eq!(ReplyDefault::parse("reply-all"), Some(ReplyDefault::ReplyAll));
    assert_eq!(ReplyDefault::parse("other"), None);
    assert_eq!(ReplyDefault::ReplyAll.as_str(), "replyAll");
    assert_eq!(ReplyDefault::Reply.next(), ReplyDefault::ReplyAll);
    assert_eq!(ReplyDefault::ReplyAll.label(), strings::REPLY_DEFAULT_REPLY_ALL);

    let mut state = SettingsState::demo();
    assert_eq!(
        state.apply(SettingsAction::SetSnippetName("Intro".to_owned())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(
        state.apply(SettingsAction::SetSnippetSubject("Hello".to_owned())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(
        state.apply(SettingsAction::SetSnippetBody("Hi {first_name}".to_owned())),
        ApplyOutcome::Unchanged
    );
    let first = Snippet::new("Intro", "Hello", "Hi {first_name}");
    assert_eq!(
        plan_setting(&state, &SettingsAction::AddSnippet),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::Snippets(vec![first.clone()]),
            writes: vec![StoreWrite::Snippets(vec![first.clone()])],
        }))
    );
    assert_eq!(StoreWrite::Snippets(vec![first.clone()]).key(), "compose/snippets");
    assert_eq!(
        state.apply(SettingsAction::AddSnippet),
        ApplyOutcome::Applied {
            change: SettingsChange::Snippets(vec![first.clone()]),
            persisted: false,
        }
    );
    assert_eq!(state.snippets, vec![first.clone()]);
    assert_eq!(state.snippet_name.text, "");
    assert_eq!(state.snippet_subject.text, "");
    assert_eq!(state.snippet_body.text, "");
    assert_eq!(first.summary(), "Hello");
    assert_eq!(
        Snippet::new("Thanks", "", "Thanks!\nBest").summary(),
        "Thanks!"
    );
    assert_eq!(Snippet::new("Blank", "", "").summary(), strings::SNIPPET_NO_TEXT);

    assert_eq!(
        state.apply(SettingsAction::AddSnippet),
        ApplyOutcome::Error(strings::REJECT_SNIPPET_NAME.to_owned())
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::RemoveSnippet(9)),
        Err(Reject {
            message: strings::REJECT_SNIPPET_MISSING.to_owned(),
        })
    );
    let second = Snippet::new("Follow up", "", "Just checking in");
    assert_eq!(state.apply(SettingsAction::SetSnippetName("Follow up".to_owned())), ApplyOutcome::Unchanged);
    assert_eq!(state.apply(SettingsAction::SetSnippetBody("Just checking in".to_owned())), ApplyOutcome::Unchanged);
    assert_eq!(state.apply(SettingsAction::AddSnippet), ApplyOutcome::Applied {
        change: SettingsChange::Snippets(vec![first.clone(), second.clone()]),
        persisted: false,
    });
    assert_eq!(state.snippets.len(), 2);
    assert_eq!(
        state.apply(SettingsAction::RemoveSnippet(0)),
        ApplyOutcome::Applied {
            change: SettingsChange::Snippets(vec![second.clone()]),
            persisted: false,
        }
    );
    assert_eq!(state.snippets, vec![second]);

    let json = snippets_json_value(&state.snippets);
    assert_eq!(parse_snippets(&json), state.snippets);
    let legacy = serde_json::json!([
        {"name": "Hi", "subject": "", "text": "Hello", "html": "<b>Hello</b>"}
    ]);
    assert_eq!(
        parse_snippets(&legacy),
        vec![Snippet::new("Hi", "", "Hello")]
    );
    assert_eq!(parse_snippets(&serde_json::json!("not json")), Vec::<Snippet>::new());
    assert_eq!(
        parse_snippets(&serde_json::json!(snippets_json(&state.snippets))),
        state.snippets
    );
}

#[test]
fn notification_account_scopes_cycle_and_booking_email_persist() {
    let mut state = SettingsState::demo();
    let address = "sam@example.com";
    assert_eq!(state.account_scope(address), AccountNotifyScope::Same);
    assert_eq!(
        plan_setting(
            &state,
            &SettingsAction::CycleAccountNotify(address.to_owned())
        ),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::AccountScopes(BTreeMap::from([(
                address.to_owned(),
                AccountNotifyScope::All
            )])),
            writes: vec![StoreWrite::AccountScopes(BTreeMap::from([(
                address.to_owned(),
                AccountNotifyScope::All
            )]))],
        }))
    );
    assert_eq!(
        StoreWrite::AccountScopes(BTreeMap::new()).key(),
        "notifications/accountScopes"
    );
    assert_eq!(
        state.apply(SettingsAction::CycleAccountNotify(address.to_owned())),
        ApplyOutcome::Applied {
            change: SettingsChange::AccountScopes(BTreeMap::from([(
                address.to_owned(),
                AccountNotifyScope::All
            )])),
            persisted: false,
        }
    );
    assert_eq!(state.account_scope(address), AccountNotifyScope::All);
    for expected in [
        AccountNotifyScope::People,
        AccountNotifyScope::Nothing,
        AccountNotifyScope::Same,
    ] {
        assert_eq!(
            state.apply(SettingsAction::CycleAccountNotify(address.to_owned())),
            ApplyOutcome::Applied {
                change: SettingsChange::AccountScopes(if expected == AccountNotifyScope::Same {
                    BTreeMap::new()
                } else {
                    BTreeMap::from([(address.to_owned(), expected)])
                }),
                persisted: false,
            }
        );
        assert_eq!(state.account_scope(address), expected);
    }
    assert!(
        plan_setting(
            &state,
            &SettingsAction::CycleAccountNotify("  ".to_owned())
        )
        .is_err()
    );
    assert_eq!(
        state.apply(SettingsAction::SetAccountNotifyScope {
            address: address.to_owned(),
            scope: AccountNotifyScope::People,
        }),
        ApplyOutcome::Applied {
            change: SettingsChange::AccountScopes(BTreeMap::from([(
                address.to_owned(),
                AccountNotifyScope::People
            )])),
            persisted: false,
        }
    );
    assert_eq!(
        state.apply(SettingsAction::SetAccountNotifyScope {
            address: address.to_owned(),
            scope: AccountNotifyScope::People,
        }),
        ApplyOutcome::Unchanged
    );

    let scopes = BTreeMap::from([
        ("sam@example.com".to_owned(), AccountNotifyScope::All),
        ("sam@example.net".to_owned(), AccountNotifyScope::Nothing),
    ]);
    let json = account_scopes_json(&scopes);
    let parsed = parse_account_scopes(&serde_json::from_str(&json).unwrap());
    assert_eq!(parsed, scopes);
    let legacy = serde_json::json!({
        "[7,\"sam@example.com\"]": "all",
        "sam@example.net": "nothing",
        "sam@example.org": "same",
    });
    assert_eq!(
        parse_account_scopes(&legacy),
        BTreeMap::from([
            ("sam@example.com".to_owned(), AccountNotifyScope::All),
            ("sam@example.net".to_owned(), AccountNotifyScope::Nothing),
        ])
    );
    assert_eq!(parse_account_scopes(&serde_json::json!("bad")), BTreeMap::new());
    assert_eq!(next_account_scope(AccountNotifyScope::Same), AccountNotifyScope::All);
    assert_eq!(next_account_scope(AccountNotifyScope::Nothing), AccountNotifyScope::Same);

    let booking = plan_setting(&state, &SettingsAction::SetBookingNotifyEmail(false));
    assert_eq!(
        booking,
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::BookingNotifyEmail(false),
            writes: vec![StoreWrite::BookingNotifyEmail(false)],
        }))
    );
    assert_eq!(
        state.apply(SettingsAction::SetBookingNotifyEmail(false)),
        ApplyOutcome::Applied {
            change: SettingsChange::BookingNotifyEmail(false),
            persisted: false,
        }
    );
    assert!(!state.booking_notify_email);
}

#[test]
fn advanced_editor_command_plans_and_validation() {
    let mut state = SettingsState::demo();
    assert_eq!(state.editor_command_status(), EditorCommandStatus::Environment);
    assert!(
        state
            .editor_command_status()
            .message()
            .contains("$VISUAL")
    );
    assert_eq!(EDITOR_ENV_PLACEHOLDER, "$VISUAL, then $EDITOR");
    assert_eq!(validate_editor_command(""), EditorCommandStatus::Environment);
    assert_eq!(validate_editor_command("   "), EditorCommandStatus::Environment);
    assert_eq!(
        validate_editor_command("nvim --wait"),
        EditorCommandStatus::Valid {
            program: "nvim".to_owned()
        }
    );
    assert_eq!(
        validate_editor_command("\"my editor\" --wait"),
        EditorCommandStatus::Valid {
            program: "my editor".to_owned()
        }
    );
    assert!(validate_editor_command("\"unterminated").is_invalid());
    assert!(validate_editor_command("'unterminated").is_invalid());
    assert!(validate_editor_command("\"\"").is_invalid());

    assert_eq!(
        plan_setting(&state, &SettingsAction::SetOwnEditor(true)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::OwnEditor(true),
            writes: vec![StoreWrite::OwnEditor(true)],
        }))
    );
    assert_eq!(
        state.apply(SettingsAction::SetOwnEditor(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::OwnEditor(true),
            persisted: false,
        }
    );
    assert!(state.own_editor);
    assert_eq!(
        plan_setting(
            &state,
            &SettingsAction::SetEditorCommand(" nvim --wait ".to_owned())
        ),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::EditorCommand("nvim --wait".to_owned()),
            writes: vec![StoreWrite::EditorCommand("nvim --wait".to_owned())],
        }))
    );
    assert_eq!(
        StoreWrite::EditorCommand("nvim --wait".to_owned()).key(),
        "advanced/editorCommand"
    );
    assert_eq!(
        state.apply(SettingsAction::SetEditorCommand("nvim --wait".to_owned())),
        ApplyOutcome::Applied {
            change: SettingsChange::EditorCommand("nvim --wait".to_owned()),
            persisted: false,
        }
    );
    assert_eq!(state.editor_command, "nvim --wait");
    assert_eq!(
        state.editor_command_status(),
        EditorCommandStatus::Valid {
            program: "nvim".to_owned()
        }
    );
    assert_eq!(
        state.apply(SettingsAction::SetEditorCommand("nvim --wait".to_owned())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(
        state.apply(SettingsAction::SetEditorCommandInput("  ".to_owned())),
        ApplyOutcome::Unchanged
    );
    assert_eq!(
        plan_setting(&state, &SettingsAction::SubmitEditorCommand),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::EditorCommand(String::new()),
            writes: vec![StoreWrite::EditorCommand(String::new())],
        }))
    );
    assert_eq!(
        state.apply(SettingsAction::SubmitEditorCommand),
        ApplyOutcome::Applied {
            change: SettingsChange::EditorCommand(String::new()),
            persisted: false,
        }
    );
    assert_eq!(state.editor_command, "");
    assert_eq!(state.editor_command_status(), EditorCommandStatus::Environment);

    assert_eq!(
        plan_setting(&state, &SettingsAction::SetEditorEveryMessage(true)),
        Ok(PlanResult::Change(SettingPlan {
            change: SettingsChange::EditorEveryMessage(true),
            writes: vec![StoreWrite::EditorEveryMessage(true)],
        }))
    );
    assert_eq!(
        StoreWrite::EditorEveryMessage(true).key(),
        "advanced/editorEveryMessage"
    );
    assert_eq!(
        state.apply(SettingsAction::SetEditorEveryMessage(true)),
        ApplyOutcome::Applied {
            change: SettingsChange::EditorEveryMessage(true),
            persisted: false,
        }
    );
    assert!(state.editor_every_message);
    assert_eq!(
        state.apply(SettingsAction::SetEditorEveryMessage(true)),
        ApplyOutcome::Unchanged
    );
}

fn collect_keys(element: &El, out: &mut Vec<String>) {
    if let Some(key) = element.key_ref() {
        out.push(key.to_owned());
    }
    for child in &element.children {
        collect_keys(child, out);
    }
}

fn test_accounts() -> Vec<AccountSummary> {
    vec![
        AccountSummary::new("Gmail", "sam@example.com", 1),
        AccountSummary::new("Fastmail", "sam@example.net", 2),
        AccountSummary::new("Work", "sam@example.org", 3),
    ]
}

#[test]
fn views_render_all_sections_and_new_controls_in_both_themes() {
    let accounts = test_accounts();
    for theme in ["dark", "light"] {
        let palette = Palette::load(theme);
        let mut state = SettingsState::demo();
        state.own_editor = true;
        state.editor_command = "nvim --wait".to_owned();
        state.editor_command_input = TextEdit::new("nvim --wait");
        state.snippets = vec![Snippet::new("Intro", "Hello", "Hi {first_name}")];
        let ctx = SettingsContext::new(&palette, 1.0).with_accounts(&accounts);
        for section in Section::ALL {
            state.section = section;
            let element = view(&state, ctx);
            let mut keys = Vec::new();
            collect_keys(&element, &mut keys);
            assert!(
                keys.iter()
                    .any(|key| key == &format!("settings-nav-{}", section.key())),
                "section {} nav item",
                section.title()
            );
            assert!(keys.iter().any(|key| key == "settings-page"));
            if section == Section::Appearance {
                let mut open_state = SettingsState::demo();
                open_state.section = Section::Appearance;
                open_state.font_picker_open = true;
                let opened = view(&open_state, SettingsContext::new(&palette, 1.0).with_accounts(&accounts));
                let mut open_keys = Vec::new();
                collect_keys(&opened, &mut open_keys);
                for key in [
                    "settings-row-font",
                    "settings-font-choice-system",
                    "settings-font-choice-geist-mono",
                ] {
                    assert!(open_keys.iter().any(|found| found == key), "missing {key}");
                }
                for key in [
                    "settings-toggle-hide-title-bar",
                    "settings-segment-account-style",
                    "settings-segment-account-style-dot",
                    "settings-toggle-relative-timestamps",
                    "settings-toggle-dim-read-threads",
                    "settings-toggle-match-html-mail",
                ] {
                    assert!(keys.iter().any(|found| found == key), "missing {key}");
                }
            }
            if section == Section::Compose {
                for key in [
                    "settings-toggle-compose-plain-text",
                    "settings-select-undo-send",
                    "settings-segment-reply-default",
                    "settings-toggle-mark-external",
                    "settings-domains-input",
                    "settings-save-domains",
                    "settings-remove-snippet-0",
                    "settings-snippet-name",
                    "settings-snippet-subject",
                    "settings-snippet-body",
                    "settings-add-snippet",
                ] {
                    assert!(keys.iter().any(|found| found == key), "missing {key}");
                }
            }
            if section == Section::Notifications {
                for key in [
                    "settings-select-notify-scope",
                    "settings-select-notify-account-0",
                    "settings-select-notify-account-1",
                    "settings-select-notify-account-2",
                    "settings-toggle-booking-notify-email",
                ] {
                    assert!(keys.iter().any(|found| found == key), "missing {key}");
                }
            }
            if section == Section::Advanced {
                for key in [
                    "settings-toggle-own-editor",
                    "settings-editor-command",
                    "editor-command-status",
                    "settings-toggle-editor-every-message",
                ] {
                    assert!(keys.iter().any(|found| found == key), "missing {key}");
                }
            }
        }
    }
}

#[test]
fn views_render_empty_snippets_and_font_search_filter() {
    let palette = Palette::load("dark");
    let accounts = test_accounts();
    let mut state = SettingsState::demo();
    state.section = Section::Compose;
    let element = view(
        &state,
        SettingsContext::new(&palette, 1.0).with_accounts(&accounts),
    );
    let mut keys = Vec::new();
    collect_keys(&element, &mut keys);
    assert!(keys.iter().any(|key| key == "settings-section-snippets"));
    assert!(!keys.iter().any(|key| key == "settings-remove-snippet-0"));

    state.section = Section::Appearance;
    state.font_picker_open = true;
    state.font_query = TextEdit::new("jetbrains");
    let element = view(
        &state,
        SettingsContext::new(&palette, 1.0).with_accounts(&accounts),
    );
    let mut keys = Vec::new();
    collect_keys(&element, &mut keys);
    assert!(keys.iter().any(|key| key == "settings-font-choice-jetbrains-mono"));
    assert!(!keys.iter().any(|key| key == "settings-font-choice-system"));
    assert!(!keys.iter().any(|key| key == "settings-font-choice-geist"));

    state.section = Section::Advanced;
    state.own_editor = false;
    let element = view(
        &state,
        SettingsContext::new(&palette, 1.0).with_accounts(&accounts),
    );
    let mut keys = Vec::new();
    collect_keys(&element, &mut keys);
    assert!(keys.iter().any(|key| key == "settings-toggle-own-editor"));
    assert!(!keys.iter().any(|key| key == "settings-editor-command"));

    state.section = Section::Notifications;
    let single = [AccountSummary::new("Gmail", "sam@example.com", 1)];
    let element = view(
        &state,
        SettingsContext::new(&palette, 1.0).with_accounts(&single),
    );
    let mut keys = Vec::new();
    collect_keys(&element, &mut keys);
    assert!(!keys.iter().any(|key| key == "settings-section-by-account"));
}

#[test]
fn appearance_account_style_choice_cards_render_all_four_options() {
    let palette = Palette::load("dark");
    let accounts = test_accounts();
    let mut state = SettingsState::demo();
    state.section = Section::Appearance;
    for style in AccountStyle::ALL {
        state.account_style = style;
        let element = view(
            &state,
            SettingsContext::new(&palette, 1.0).with_accounts(&accounts),
        );
        let mut keys = Vec::new();
        collect_keys(&element, &mut keys);
        for key in [
            "settings-choice-account-style",
            "settings-segment-account-style",
            "settings-segment-account-style-bar",
            "settings-segment-account-style-dot",
            "settings-segment-account-style-icon",
            "settings-segment-account-style-avatar",
        ] {
            assert!(keys.iter().any(|found| found == key), "missing {key}");
        }
    }
}

#[test]
fn account_style_applies_and_persists_to_the_store() {
    use mailbox_app_core::profile::ProfileLock;
    use mailbox_app_core::settings::{APPEARANCE_ACCOUNT_STYLE, SettingsStore};

    let dir = tempfile::tempdir().unwrap();
    let lock = ProfileLock::acquire(dir.path()).unwrap();
    let path = dir.path().join("settings.conf");
    let store = SettingsStore::open(&path, &lock).unwrap();
    let mut state = SettingsState::from_store(store.clone());
    assert_eq!(state.account_style, AccountStyle::Bar);
    assert_eq!(
        state.apply(SettingsAction::SetAccountStyle(AccountStyle::Avatar)),
        ApplyOutcome::Applied {
            change: SettingsChange::AccountStyle(AccountStyle::Avatar),
            persisted: true,
        }
    );
    assert_eq!(state.account_style, AccountStyle::Avatar);
    store.flush().unwrap();
    assert_eq!(store.get(APPEARANCE_ACCOUNT_STYLE), "avatar".to_owned());
    let reloaded = SettingsState::from_store(SettingsStore::open(&path, &lock).unwrap());
    assert_eq!(reloaded.account_style, AccountStyle::Avatar);
}

#[test]
fn layout_previews_are_distinct_in_both_themes() {
    use crate::settings::view::preview_spec;
    for theme in ["dark", "light"] {
        let p = Palette::load(theme);
        let classic = preview_spec(&p, Layout::Classic);
        let islands = preview_spec(&p, Layout::Islands);
        let inverted = preview_spec(&p, Layout::Inverted);
        assert_ne!(classic, islands, "{theme}: classic and islands previews must differ");
        assert_ne!(classic, inverted, "{theme}: classic and inverted previews must differ");
        assert_ne!(islands, inverted, "{theme}: islands and inverted previews must differ");
        assert_eq!(classic.radius, 0.0);
        assert_eq!(classic.gap, 0.0);
        assert!(islands.radius > 0.0);
        assert!(islands.gap > 0.0);
        assert!(inverted.radius > 0.0);
        assert!(inverted.gap > 0.0);
        assert_eq!(islands.ground, p.raw("chrome"));
        assert_eq!(islands.pane, p.raw("island"));
        assert_eq!(inverted.ground, p.raw("inverted-chrome"));
        assert_eq!(inverted.pane, p.raw("inverted-island"));
        assert!(inverted.rail_panel, "{theme}: inverted has a lighter rail plate");
        assert!(!islands.rail_panel, "{theme}: islands rail sits on the ground");
        assert!(inverted.pane_border, "{theme}: inverted panes have a border");
        assert!(!islands.pane_border);
    }
}
