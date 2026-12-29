#![allow(clippy::too_many_arguments)]
//! `AppShellCore`: the QML adapter for `mailbox_app_core::app_shell`.
//!
//! The layout, navigation, selection, search/list and reader decisions live in `app-core`.
//! `AppShell.qml` keeps the item tree, layouts, animations, timers, focus calls, localized
//! strings, QML object identity and imperative QML object mutations.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type AppShellCore = super::AppShellCoreRust;

        #[qinvokable]
        #[cxx_name = "widthClass"]
        fn width_class(&self, frame_width: f64, expanded: f64, medium: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "tooLow"]
        fn too_low(
            &self,
            reading_pane: &QString,
            height: f64,
            density: &QString,
            row_comfortable: f64,
            row_compact: f64,
        ) -> bool;
        #[qinvokable]
        fn paged(&self, compact: bool, full_view: bool, too_low: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "fullViewAvailable"]
        fn full_view_available(&self, compact: bool, too_low: bool) -> bool;
        #[qinvokable]
        fn below(&self, reading_pane: &QString, paged: bool) -> bool;
        #[qinvokable]
        fn beside(&self, reading_pane: &QString, paged: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "listAtCorner"]
        fn list_at_corner(&self, paged: bool, page: i32, below: bool, pane_open: bool) -> bool;
        #[qinvokable]
        fn docked(&self, width_class: &QString) -> bool;
        #[qinvokable]
        fn tight(
            &self,
            frame_width: f64,
            compact: bool,
            docked: bool,
            sidebar_expanded: bool,
            sidebar_width: f64,
            beside: bool,
            rail_width: f64,
            list_width_min: f64,
            reader_width_min: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "readerMinimumWidth"]
        fn reader_minimum_width(
            &self,
            beside: bool,
            tight: bool,
            reader_width_tight: f64,
            reader_width_min: f64,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "sidebarChosenWidth"]
        fn sidebar_chosen_width(&self, width: f64, min: f64, max: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "sidebarShownWidth"]
        fn sidebar_shown_width(
            &self,
            chosen: f64,
            sidebar_width: f64,
            frame_width: f64,
            beside: bool,
            list_width_min: f64,
            reader_width_min: f64,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "arrangePlan"]
        fn arrange_plan(
            &self,
            compact: bool,
            overlay_opened: bool,
            paged: bool,
            navigation_has_page: bool,
            pane_open: bool,
            current_thread: f64,
            chosen_thread: f64,
            summary_wanted: bool,
            page: i32,
            last_mail_page: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "chooseMailAction"]
        fn choose_mail_action(
            &self,
            calendar_pending: bool,
            compact: bool,
            page: i32,
            overlay_visible: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "restoreAfterSettingsAllowed"]
        fn restore_after_settings_allowed(
            &self,
            mail_content_active: bool,
            visible: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "focusPageTarget"]
        fn focus_page_target(&self, page: i32, compact: bool, reader_paged: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "focusRegionIndex"]
        fn focus_region_index(&self, count: i32, here: i32, step: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "escapePlan"]
        fn escape_plan(
            &self,
            mail_content_active: bool,
            compact: bool,
            page: i32,
            last_mail_page: i32,
            selecting: bool,
            summary_wanted: bool,
            reader_paged: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "togglePaneAction"]
        fn toggle_pane_action(
            &self,
            paged: bool,
            page: i32,
            pane_open: bool,
            has_thread: bool,
            has_outbox_message: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "toggleFullViewPlan"]
        fn toggle_full_view_plan(
            &self,
            full_view_available: bool,
            full_view: bool,
            page: i32,
            pane_open: bool,
            show_summary: bool,
            added_wanted: bool,
            has_thread_or_outbox: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "paneItemKinds"]
        fn pane_item_kinds(
            &self,
            compact: bool,
            full_view_available: bool,
            reading_pane: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "mailLocationPage"]
        fn mail_location_page(
            &self,
            paged: bool,
            has_page: bool,
            page: i32,
            pane_open: bool,
            thread: f64,
            show_summary: bool,
        ) -> i32;
        #[qinvokable]
        #[cxx_name = "openPagePlan"]
        fn open_page_plan(
            &self,
            thread: f64,
            previous_index_thread: f64,
            pending_thread: f64,
            paged: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "goPlan"]
        fn go_plan(
            &self,
            account: f64,
            key: &QString,
            folder_name: &QString,
            scope: f64,
            mailbox: &QString,
            folder: &QString,
            query: bool,
            single_account: bool,
            first_account: f64,
            compact: bool,
            reader_paged: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "normalizedAccount"]
        fn normalized_account(&self, account: f64, single_account: bool, first_account: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "mailboxSame"]
        fn mailbox_same(
            &self,
            scope: f64,
            mailbox: &QString,
            folder: &QString,
            account: f64,
            key: &QString,
            folder_name: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "restoreMailboxPlan"]
        fn restore_mailbox_plan(
            &self,
            remember: bool,
            chosen: bool,
            accounts_json: &QString,
            saved_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "lastMailboxRecord"]
        fn last_mailbox_record(
            &self,
            accounts_json: &QString,
            account: f64,
            key: &QString,
            folder: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "folderGroupAccounts"]
        fn folder_group_accounts(
            &self,
            accounts_json: &QString,
            scope: f64,
            single_account: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "mailboxTitlePlan"]
        fn mailbox_title_plan(
            &self,
            folder: &QString,
            mailbox: &QString,
            scope: f64,
            single_account: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "locationsSame"]
        fn locations_same(
            &self,
            scope: f64,
            mailbox: &QString,
            folder: &QString,
            text: &QString,
            chips_json: &QString,
            target_json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "followThreadLeave"]
        fn follow_thread_leave(
            &self,
            reader_paged: bool,
            pending_thread: f64,
            paged_thread: f64,
            current_thread: f64,
            drafts_view: bool,
            paged_thread_in_list: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "showDraftThreadPlan"]
        fn show_draft_thread_plan(
            &self,
            thread: f64,
            account: f64,
            accounts_json: &QString,
            current_thread: f64,
            drafts_view: bool,
            scope: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "viewSentListedPlan"]
        fn view_sent_listed_plan(&self, outbox_done_json: &QString, viewing_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountRemovedPlan"]
        fn account_removed_plan(
            &self,
            account: f64,
            has_error: bool,
            scope: f64,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "scopeIndex"]
        fn scope_index(&self, accounts_json: &QString, scope: f64, single_account: bool) -> i32;
        #[qinvokable]
        #[cxx_name = "mailKeysEnabled"]
        fn mail_keys_enabled(
            &self,
            visible: bool,
            mail_content_active: bool,
            overlay_visible: bool,
            menus_open: bool,
            global_menus_open: bool,
            sheet_visible: bool,
            inline_editing: bool,
            search_input_active_focus: bool,
            sender_open: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "paneKeysEnabled"]
        fn pane_keys_enabled(
            &self,
            visible: bool,
            mail_content_active: bool,
            overlay_visible: bool,
            menus_open: bool,
            global_menus_open: bool,
            sheet_visible: bool,
            sender_open: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "selectingChangePlan"]
        fn selecting_change_plan(
            &self,
            selecting: bool,
            reader_paged: bool,
            paged: bool,
            pane_open: bool,
            current_index: i32,
            opened_thread: f64,
            current_thread: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "replyBarWanted"]
        fn reply_bar_wanted(
            &self,
            has_thread: bool,
            replying: bool,
            has_reply_line: bool,
            has_draft_message: bool,
            holds_reply_bar: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "replyBarName"]
        fn reply_bar_name(&self, message_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "threadHasDraft"]
        fn thread_has_draft(
            &self,
            replying: bool,
            has_reply_line: bool,
            has_draft_card: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "draftRowAimed"]
        fn draft_row_aimed(
            &self,
            drafts_view: bool,
            current_index: i32,
            draft_count: i32,
            focus_in_list: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "discardDraftKind"]
        fn discard_draft_kind(
            &self,
            via: &QString,
            draft_row_aimed: bool,
            replying: bool,
            has_reply_line: bool,
            has_draft_card: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "canSelectAll"]
        fn can_select_all(&self, drafts_view: bool, outbox_view: bool, count: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "canSelectUnread"]
        fn can_select_unread(&self, select_all: bool, unread_rows: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "cursorMovedPlan"]
        fn cursor_moved_plan(
            &self,
            drafts_view: bool,
            reader_slot: bool,
            selecting: bool,
            reader_paged: bool,
            current_thread: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "readerUsedWanted"]
        fn reader_used_wanted(
            &self,
            current_thread: f64,
            show_summary: bool,
            chosen_thread: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "readSoonWanted"]
        fn read_soon_wanted(
            &self,
            reader_on_screen: bool,
            current_thread: f64,
            chosen_thread: f64,
            thread_shown: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "newestSentIndex"]
        fn newest_sent_index(&self, messages_json: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "accountMarks"]
        fn account_marks(&self, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "markKey"]
        fn mark_key(&self, account_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "rowHeader"]
        fn row_header(&self, values_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "selectionDetailPlan"]
        fn selection_detail_plan(
            &self,
            selection_json: &QString,
            checked_count: i32,
            list_count: i32,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "listEndState"]
        fn list_end_state(
            &self,
            wanted: &QString,
            filter_end: &QString,
            list_count: i32,
            shows_skeleton: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "emptyStateKind"]
        fn empty_state_kind(
            &self,
            outbox_view: bool,
            filtering: bool,
            drafts_view: bool,
            searching: bool,
            query_error: bool,
            folder_loading: bool,
            search_busy: bool,
            eligible: bool,
            started: bool,
            settled: bool,
            has_problem: bool,
            folder_error: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "searchStatusPlan"]
        fn search_status_plan(
            &self,
            folder_error: &QString,
            prepare_error: bool,
            busy: bool,
            failed_json: &QString,
            capped: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "searchOffline"]
        fn search_offline(
            &self,
            missing_bodies: i32,
            finished_count: i32,
            failed_json: &QString,
            problem_state: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "searchedHereKind"]
        fn searched_here_kind(&self, missing_bodies: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "searchSenderChip"]
        fn search_sender_chip(&self, address: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "moreThreads"]
        fn more_threads(
            &self,
            drafts_view: bool,
            searching: bool,
            list_end_state: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "removalNext"]
        fn removal_next(
            &self,
            ids_json: &QString,
            list_ids_json: &QString,
            positions_json: &QString,
            held_thread: f64,
            held_valid: bool,
            paged: bool,
            pane_open: bool,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "outboxViewState"]
        fn outbox_view_state(&self, mailbox: &QString, folder: &QString, searching: bool)
        -> QString;
        #[qinvokable]
        #[cxx_name = "outboxItems"]
        fn outbox_items(&self, outbox_json: &QString, scheduled: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "unscheduledOutbox"]
        fn unscheduled_outbox(&self, outbox_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "pickOutboxAction"]
        fn pick_outbox_action(
            &self,
            outbox_view: bool,
            outbox_count: i32,
            current_index: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "outboxSidebarCount"]
        fn outbox_sidebar_count(&self, outbox_len: i32, quiet_count: i32) -> f64;
        #[qinvokable]
        #[cxx_name = "sendRows"]
        fn send_rows(&self, row_status_json: &QString, send_rows_still: bool, motion_scale: f64)
        -> QString;
        #[qinvokable]
        #[cxx_name = "sendRowsTimerRunning"]
        fn send_rows_timer_running(
            &self,
            send_rows_active: bool,
            send_rows_still: bool,
            row_status_json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "firstSyncs"]
        fn first_syncs(&self, account_syncs_json: &QString, scope: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "readerState"]
        fn reader_state(
            &self,
            drafts_view: bool,
            outbox_view: bool,
            draft_count: i32,
            outbox_count: i32,
            thread_count: i32,
            searching: bool,
            folder_loading: bool,
            has_problem: bool,
            folder_error: bool,
            added_account: bool,
            has_thread: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "announceAddedNeeded"]
        fn announce_added_needed(&self, added_account: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "sidebarLooking"]
        fn sidebar_looking(
            &self,
            window_active: bool,
            visible: bool,
            mail_content_active: bool,
            mailbox: &QString,
            folder: &QString,
            searching: bool,
            compact: bool,
            page: i32,
        ) -> bool;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::app_shell as rules;

#[derive(Default)]
pub struct AppShellCoreRust;

fn text(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

impl qobject::AppShellCore {
    fn width_class(&self, frame_width: f64, expanded: f64, medium: f64) -> QString {
        text(rules::width_class(frame_width, expanded, medium))
    }

    fn too_low(
        &self,
        reading_pane: &QString,
        height: f64,
        density: &QString,
        row_comfortable: f64,
        row_compact: f64,
    ) -> bool {
        rules::too_low(
            &reading_pane.to_string(),
            height,
            &density.to_string(),
            row_comfortable,
            row_compact,
        )
    }

    fn paged(&self, compact: bool, full_view: bool, too_low: bool) -> bool {
        rules::paged(compact, full_view, too_low)
    }

    fn full_view_available(&self, compact: bool, too_low: bool) -> bool {
        rules::full_view_available(compact, too_low)
    }

    fn below(&self, reading_pane: &QString, paged: bool) -> bool {
        rules::below(&reading_pane.to_string(), paged)
    }

    fn beside(&self, reading_pane: &QString, paged: bool) -> bool {
        rules::beside(&reading_pane.to_string(), paged)
    }

    fn list_at_corner(&self, paged: bool, page: i32, below: bool, pane_open: bool) -> bool {
        rules::list_at_corner(paged, page, below, pane_open)
    }

    fn docked(&self, width_class: &QString) -> bool {
        rules::docked(&width_class.to_string())
    }

    fn tight(
        &self,
        frame_width: f64,
        compact: bool,
        docked: bool,
        sidebar_expanded: bool,
        sidebar_width: f64,
        beside: bool,
        rail_width: f64,
        list_width_min: f64,
        reader_width_min: f64,
    ) -> bool {
        rules::tight(
            frame_width,
            compact,
            docked,
            sidebar_expanded,
            sidebar_width,
            beside,
            rail_width,
            list_width_min,
            reader_width_min,
        )
    }

    fn reader_minimum_width(
        &self,
        beside: bool,
        tight: bool,
        reader_width_tight: f64,
        reader_width_min: f64,
    ) -> f64 {
        rules::reader_minimum_width(beside, tight, reader_width_tight, reader_width_min)
    }

    fn sidebar_chosen_width(&self, width: f64, min: f64, max: f64) -> f64 {
        rules::sidebar_chosen_width(width, min, max)
    }

    fn sidebar_shown_width(
        &self,
        chosen: f64,
        sidebar_width: f64,
        frame_width: f64,
        beside: bool,
        list_width_min: f64,
        reader_width_min: f64,
    ) -> f64 {
        rules::sidebar_shown_width(
            chosen,
            sidebar_width,
            frame_width,
            beside,
            list_width_min,
            reader_width_min,
        )
    }

    fn arrange_plan(
        &self,
        compact: bool,
        overlay_opened: bool,
        paged: bool,
        navigation_has_page: bool,
        pane_open: bool,
        current_thread: f64,
        chosen_thread: f64,
        summary_wanted: bool,
        page: i32,
        last_mail_page: i32,
    ) -> QString {
        text(rules::arrange_plan(
            compact,
            overlay_opened,
            paged,
            navigation_has_page,
            pane_open,
            current_thread,
            chosen_thread,
            summary_wanted,
            page,
            last_mail_page,
        ))
    }

    fn choose_mail_action(
        &self,
        calendar_pending: bool,
        compact: bool,
        page: i32,
        overlay_visible: bool,
    ) -> QString {
        text(rules::choose_mail_action(
            calendar_pending,
            compact,
            page,
            overlay_visible,
        ))
    }

    fn restore_after_settings_allowed(&self, mail_content_active: bool, visible: bool) -> bool {
        rules::restore_after_settings_allowed(mail_content_active, visible)
    }

    fn focus_page_target(&self, page: i32, compact: bool, reader_paged: bool) -> QString {
        text(rules::focus_page_target(page, compact, reader_paged))
    }

    fn focus_region_index(&self, count: i32, here: i32, step: i32) -> i32 {
        rules::focus_region_index(count, here, step)
    }

    fn escape_plan(
        &self,
        mail_content_active: bool,
        compact: bool,
        page: i32,
        last_mail_page: i32,
        selecting: bool,
        summary_wanted: bool,
        reader_paged: bool,
    ) -> QString {
        text(rules::escape_plan(
            mail_content_active,
            compact,
            page,
            last_mail_page,
            selecting,
            summary_wanted,
            reader_paged,
        ))
    }

    fn toggle_pane_action(
        &self,
        paged: bool,
        page: i32,
        pane_open: bool,
        has_thread: bool,
        has_outbox_message: bool,
    ) -> QString {
        text(rules::toggle_pane_action(
            paged,
            page,
            pane_open,
            has_thread,
            has_outbox_message,
        ))
    }

    fn toggle_full_view_plan(
        &self,
        full_view_available: bool,
        full_view: bool,
        page: i32,
        pane_open: bool,
        show_summary: bool,
        added_wanted: bool,
        has_thread_or_outbox: bool,
    ) -> QString {
        text(rules::toggle_full_view_plan(
            full_view_available,
            full_view,
            page,
            pane_open,
            show_summary,
            added_wanted,
            has_thread_or_outbox,
        ))
    }

    fn pane_item_kinds(
        &self,
        compact: bool,
        full_view_available: bool,
        reading_pane: &QString,
    ) -> QString {
        text(rules::pane_item_kinds(
            compact,
            full_view_available,
            &reading_pane.to_string(),
        ))
    }

    fn mail_location_page(
        &self,
        paged: bool,
        has_page: bool,
        page: i32,
        pane_open: bool,
        thread: f64,
        show_summary: bool,
    ) -> i32 {
        rules::mail_location_page(paged, has_page, page, pane_open, thread, show_summary)
    }

    fn open_page_plan(
        &self,
        thread: f64,
        previous_index_thread: f64,
        pending_thread: f64,
        paged: bool,
    ) -> QString {
        text(rules::open_page_plan(
            thread,
            previous_index_thread,
            pending_thread,
            paged,
        ))
    }

    fn go_plan(
        &self,
        account: f64,
        key: &QString,
        folder_name: &QString,
        scope: f64,
        mailbox: &QString,
        folder: &QString,
        query: bool,
        single_account: bool,
        first_account: f64,
        compact: bool,
        reader_paged: bool,
    ) -> QString {
        text(rules::go_plan(
            account,
            &key.to_string(),
            &folder_name.to_string(),
            scope,
            &mailbox.to_string(),
            &folder.to_string(),
            query,
            single_account,
            first_account,
            compact,
            reader_paged,
        ))
    }

    fn normalized_account(&self, account: f64, single_account: bool, first_account: f64) -> f64 {
        rules::normalized_account(account, single_account, first_account)
    }

    fn mailbox_same(
        &self,
        scope: f64,
        mailbox: &QString,
        folder: &QString,
        account: f64,
        key: &QString,
        folder_name: &QString,
    ) -> bool {
        rules::mailbox_same(
            scope,
            &mailbox.to_string(),
            &folder.to_string(),
            account,
            &key.to_string(),
            &folder_name.to_string(),
        )
    }

    fn restore_mailbox_plan(
        &self,
        remember: bool,
        chosen: bool,
        accounts_json: &QString,
        saved_json: &QString,
    ) -> QString {
        text(rules::restore_mailbox_plan(
            remember,
            chosen,
            &accounts_json.to_string(),
            &saved_json.to_string(),
        ))
    }

    fn last_mailbox_record(
        &self,
        accounts_json: &QString,
        account: f64,
        key: &QString,
        folder: &QString,
    ) -> QString {
        text(rules::last_mailbox_record(
            &accounts_json.to_string(),
            account,
            &key.to_string(),
            &folder.to_string(),
        ))
    }

    fn folder_group_accounts(
        &self,
        accounts_json: &QString,
        scope: f64,
        single_account: bool,
    ) -> QString {
        text(rules::folder_group_accounts(
            &accounts_json.to_string(),
            scope,
            single_account,
        ))
    }

    fn mailbox_title_plan(
        &self,
        folder: &QString,
        mailbox: &QString,
        scope: f64,
        single_account: bool,
    ) -> QString {
        text(rules::mailbox_title_plan(
            &folder.to_string(),
            &mailbox.to_string(),
            scope,
            single_account,
        ))
    }

    fn locations_same(
        &self,
        scope: f64,
        mailbox: &QString,
        folder: &QString,
        text_value: &QString,
        chips_json: &QString,
        target_json: &QString,
    ) -> bool {
        rules::locations_same(
            scope,
            &mailbox.to_string(),
            &folder.to_string(),
            &text_value.to_string(),
            &chips_json.to_string(),
            &target_json.to_string(),
        )
    }

    fn follow_thread_leave(
        &self,
        reader_paged: bool,
        pending_thread: f64,
        paged_thread: f64,
        current_thread: f64,
        drafts_view: bool,
        paged_thread_in_list: bool,
    ) -> bool {
        rules::follow_thread_leave(
            reader_paged,
            pending_thread,
            paged_thread,
            current_thread,
            drafts_view,
            paged_thread_in_list,
        )
    }

    fn show_draft_thread_plan(
        &self,
        thread: f64,
        account: f64,
        accounts_json: &QString,
        current_thread: f64,
        drafts_view: bool,
        scope: f64,
    ) -> QString {
        text(rules::show_draft_thread_plan(
            thread,
            account,
            &accounts_json.to_string(),
            current_thread,
            drafts_view,
            scope,
        ))
    }

    fn view_sent_listed_plan(&self, outbox_done_json: &QString, viewing_json: &QString) -> QString {
        text(rules::view_sent_listed_plan(
            &outbox_done_json.to_string(),
            &viewing_json.to_string(),
        ))
    }

    fn account_removed_plan(
        &self,
        account: f64,
        has_error: bool,
        scope: f64,
        accounts_json: &QString,
    ) -> QString {
        text(rules::account_removed_plan(
            account,
            has_error,
            scope,
            &accounts_json.to_string(),
        ))
    }

    fn scope_index(&self, accounts_json: &QString, scope: f64, single_account: bool) -> i32 {
        rules::scope_index(&accounts_json.to_string(), scope, single_account)
    }

    fn mail_keys_enabled(
        &self,
        visible: bool,
        mail_content_active: bool,
        overlay_visible: bool,
        menus_open: bool,
        global_menus_open: bool,
        sheet_visible: bool,
        inline_editing: bool,
        search_input_active_focus: bool,
        sender_open: bool,
    ) -> bool {
        rules::mail_keys_enabled(
            visible,
            mail_content_active,
            overlay_visible,
            menus_open,
            global_menus_open,
            sheet_visible,
            inline_editing,
            search_input_active_focus,
            sender_open,
        )
    }

    fn pane_keys_enabled(
        &self,
        visible: bool,
        mail_content_active: bool,
        overlay_visible: bool,
        menus_open: bool,
        global_menus_open: bool,
        sheet_visible: bool,
        sender_open: bool,
    ) -> bool {
        rules::pane_keys_enabled(
            visible,
            mail_content_active,
            overlay_visible,
            menus_open,
            global_menus_open,
            sheet_visible,
            sender_open,
        )
    }

    fn selecting_change_plan(
        &self,
        selecting: bool,
        reader_paged: bool,
        paged: bool,
        pane_open: bool,
        current_index: i32,
        opened_thread: f64,
        current_thread: f64,
    ) -> QString {
        text(rules::selecting_change_plan(
            selecting,
            reader_paged,
            paged,
            pane_open,
            current_index,
            opened_thread,
            current_thread,
        ))
    }

    fn reply_bar_wanted(
        &self,
        has_thread: bool,
        replying: bool,
        has_reply_line: bool,
        has_draft_message: bool,
        holds_reply_bar: bool,
    ) -> bool {
        rules::reply_bar_wanted(
            has_thread,
            replying,
            has_reply_line,
            has_draft_message,
            holds_reply_bar,
        )
    }

    fn reply_bar_name(&self, message_json: &QString) -> QString {
        text(rules::reply_bar_name(&message_json.to_string()))
    }

    fn thread_has_draft(
        &self,
        replying: bool,
        has_reply_line: bool,
        has_draft_card: bool,
    ) -> bool {
        rules::thread_has_draft(replying, has_reply_line, has_draft_card)
    }

    fn draft_row_aimed(
        &self,
        drafts_view: bool,
        current_index: i32,
        draft_count: i32,
        focus_in_list: bool,
    ) -> bool {
        rules::draft_row_aimed(drafts_view, current_index, draft_count, focus_in_list)
    }

    fn discard_draft_kind(
        &self,
        via: &QString,
        draft_row_aimed: bool,
        replying: bool,
        has_reply_line: bool,
        has_draft_card: bool,
    ) -> QString {
        text(rules::discard_draft_kind(
            &via.to_string(),
            draft_row_aimed,
            replying,
            has_reply_line,
            has_draft_card,
        ))
    }

    fn can_select_all(&self, drafts_view: bool, outbox_view: bool, count: i32) -> bool {
        rules::can_select_all(drafts_view, outbox_view, count)
    }

    fn can_select_unread(&self, select_all: bool, unread_rows: i32) -> bool {
        rules::can_select_unread(select_all, unread_rows)
    }

    fn cursor_moved_plan(
        &self,
        drafts_view: bool,
        reader_slot: bool,
        selecting: bool,
        reader_paged: bool,
        current_thread: f64,
    ) -> QString {
        text(rules::cursor_moved_plan(
            drafts_view,
            reader_slot,
            selecting,
            reader_paged,
            current_thread,
        ))
    }

    fn reader_used_wanted(
        &self,
        current_thread: f64,
        show_summary: bool,
        chosen_thread: f64,
    ) -> bool {
        rules::reader_used_wanted(current_thread, show_summary, chosen_thread)
    }

    fn read_soon_wanted(
        &self,
        reader_on_screen: bool,
        current_thread: f64,
        chosen_thread: f64,
        thread_shown: f64,
    ) -> bool {
        rules::read_soon_wanted(reader_on_screen, current_thread, chosen_thread, thread_shown)
    }

    fn newest_sent_index(&self, messages_json: &QString) -> i32 {
        rules::newest_sent_index(&messages_json.to_string())
    }

    fn account_marks(&self, accounts_json: &QString) -> QString {
        text(rules::account_marks(&accounts_json.to_string()))
    }

    fn mark_key(&self, account_json: &QString) -> QString {
        text(rules::mark_key(&account_json.to_string()))
    }

    fn row_header(&self, values_json: &QString, accounts_json: &QString) -> QString {
        text(rules::row_header(
            &values_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn selection_detail_plan(
        &self,
        selection_json: &QString,
        checked_count: i32,
        list_count: i32,
        accounts_json: &QString,
    ) -> QString {
        text(rules::selection_detail_plan(
            &selection_json.to_string(),
            checked_count,
            list_count,
            &accounts_json.to_string(),
        ))
    }

    fn list_end_state(
        &self,
        wanted: &QString,
        filter_end: &QString,
        list_count: i32,
        shows_skeleton: bool,
    ) -> QString {
        text(rules::list_end_state(
            &wanted.to_string(),
            &filter_end.to_string(),
            list_count,
            shows_skeleton,
        ))
    }

    fn empty_state_kind(
        &self,
        outbox_view: bool,
        filtering: bool,
        drafts_view: bool,
        searching: bool,
        query_error: bool,
        folder_loading: bool,
        search_busy: bool,
        eligible: bool,
        started: bool,
        settled: bool,
        has_problem: bool,
        folder_error: bool,
    ) -> QString {
        text(rules::empty_state_kind(
            outbox_view,
            filtering,
            drafts_view,
            searching,
            query_error,
            folder_loading,
            search_busy,
            eligible,
            started,
            settled,
            has_problem,
            folder_error,
        ))
    }

    fn search_status_plan(
        &self,
        folder_error: &QString,
        prepare_error: bool,
        busy: bool,
        failed_json: &QString,
        capped: bool,
    ) -> QString {
        text(rules::search_status_plan(
            &folder_error.to_string(),
            prepare_error,
            busy,
            &failed_json.to_string(),
            capped,
        ))
    }

    fn search_offline(
        &self,
        missing_bodies: i32,
        finished_count: i32,
        failed_json: &QString,
        problem_state: &QString,
    ) -> bool {
        rules::search_offline(
            missing_bodies,
            finished_count,
            &failed_json.to_string(),
            &problem_state.to_string(),
        )
    }

    fn searched_here_kind(&self, missing_bodies: i32) -> QString {
        text(rules::searched_here_kind(missing_bodies))
    }

    fn search_sender_chip(&self, address: &QString) -> QString {
        text(rules::search_sender_chip(&address.to_string()))
    }

    fn more_threads(
        &self,
        drafts_view: bool,
        searching: bool,
        list_end_state: &QString,
    ) -> bool {
        rules::more_threads(drafts_view, searching, &list_end_state.to_string())
    }

    fn removal_next(
        &self,
        ids_json: &QString,
        list_ids_json: &QString,
        positions_json: &QString,
        held_thread: f64,
        held_valid: bool,
        paged: bool,
        pane_open: bool,
    ) -> f64 {
        rules::removal_next(
            &ids_json.to_string(),
            &list_ids_json.to_string(),
            &positions_json.to_string(),
            held_thread,
            held_valid,
            paged,
            pane_open,
        )
    }

    fn outbox_view_state(
        &self,
        mailbox: &QString,
        folder: &QString,
        searching: bool,
    ) -> QString {
        text(rules::outbox_view_state(
            &mailbox.to_string(),
            &folder.to_string(),
            searching,
        ))
    }

    fn outbox_items(&self, outbox_json: &QString, scheduled: bool) -> QString {
        text(rules::outbox_items(&outbox_json.to_string(), scheduled))
    }

    fn unscheduled_outbox(&self, outbox_json: &QString) -> QString {
        text(rules::unscheduled_outbox(&outbox_json.to_string()))
    }

    fn pick_outbox_action(
        &self,
        outbox_view: bool,
        outbox_count: i32,
        current_index: i32,
    ) -> QString {
        text(rules::pick_outbox_action(
            outbox_view,
            outbox_count,
            current_index,
        ))
    }

    fn outbox_sidebar_count(&self, outbox_len: i32, quiet_count: i32) -> f64 {
        rules::outbox_sidebar_count(outbox_len, quiet_count)
    }

    fn send_rows(
        &self,
        row_status_json: &QString,
        send_rows_still: bool,
        motion_scale: f64,
    ) -> QString {
        text(rules::send_rows(
            &row_status_json.to_string(),
            send_rows_still,
            motion_scale,
        ))
    }

    fn send_rows_timer_running(
        &self,
        send_rows_active: bool,
        send_rows_still: bool,
        row_status_json: &QString,
    ) -> bool {
        rules::send_rows_timer_running(
            send_rows_active,
            send_rows_still,
            &row_status_json.to_string(),
        )
    }

    fn first_syncs(&self, account_syncs_json: &QString, scope: f64) -> QString {
        text(rules::first_syncs(&account_syncs_json.to_string(), scope))
    }

    fn reader_state(
        &self,
        drafts_view: bool,
        outbox_view: bool,
        draft_count: i32,
        outbox_count: i32,
        thread_count: i32,
        searching: bool,
        folder_loading: bool,
        has_problem: bool,
        folder_error: bool,
        added_account: bool,
        has_thread: bool,
    ) -> QString {
        text(rules::reader_state(
            drafts_view,
            outbox_view,
            draft_count,
            outbox_count,
            thread_count,
            searching,
            folder_loading,
            has_problem,
            folder_error,
            added_account,
            has_thread,
        ))
    }

    fn announce_added_needed(&self, added_account: &QString) -> bool {
        rules::announce_added_needed(&added_account.to_string())
    }

    fn sidebar_looking(
        &self,
        window_active: bool,
        visible: bool,
        mail_content_active: bool,
        mailbox: &QString,
        folder: &QString,
        searching: bool,
        compact: bool,
        page: i32,
    ) -> bool {
        rules::sidebar_looking(
            window_active,
            visible,
            mail_content_active,
            &mailbox.to_string(),
            &folder.to_string(),
            searching,
            compact,
            page,
        )
    }
}
