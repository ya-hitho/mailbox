//! `ReaderWindowsCore`: the QML adapter for `mailbox_app_core::reader_windows`.
//!
//! Reader window routing, draft attachment preview state, View original find/save/preview
//! plans, Parts tree decisions, source selection ranges and outgoing card decisions live in
//! `app-core`. QML keeps the item tree, dialogs, menus, animations, focus, timers, localized
//! strings, formatting and clipboard/file/portal calls.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ReaderWindowsCore = super::ReaderWindowsCoreRust;

        // ReaderWindow
        #[qinvokable]
        #[cxx_name = "closingAllowed"]
        fn closing_allowed(&self, quitting: bool, loaded: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "showToastPlan"]
        fn show_toast_plan(&self, options_json: &QString, has_action: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "notifyPlan"]
        fn notify_plan(&self, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "answerPlan"]
        fn answer_plan(&self, kind: &QString, message: f64, blocked: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "replySelection"]
        fn reply_selection(&self, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "replyKind"]
        fn reply_kind(&self, all: bool, can_reply_all: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "replyByKeyAll"]
        fn reply_by_key_all(&self, other: bool, default_reply_all: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "replyBarName"]
        fn reply_bar_name(&self, from: &QString, to_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "replyBarVisible"]
        fn reply_bar_visible(&self, has_answered: bool, has_draft: bool, holds_reply_bar: bool)
            -> bool;
        #[qinvokable]
        #[cxx_name = "replyBarForwardOffline"]
        fn reply_bar_forward_offline(&self, has_answered: bool, blocked: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "readerKeysEnabled"]
        fn reader_keys_enabled(&self, has_thread: bool, menus_open: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "outgoingCardFollow"]
        fn outgoing_card_follow(&self, shown: &QString, at_y_end: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "threadGone"]
        fn thread_gone(
            &self,
            window_thread: f64,
            event_id: f64,
            asked: bool,
            json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "imagesFromSync"]
        fn images_from_sync(&self, current_len: f64, incoming_len: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "movedIncludes"]
        fn moved_includes(&self, ids_json: &QString, thread: f64) -> bool;

        // DraftAttachmentPreview
        #[qinvokable]
        #[cxx_name = "draftKey"]
        fn draft_key(&self, file_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "draftFileReady"]
        fn draft_file_ready(&self, file_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "draftLocalPlan"]
        fn draft_local_plan(&self, file_json: &QString, has_cache: bool, has_pending: bool)
            -> QString;
        #[qinvokable]
        #[cxx_name = "preparedPlan"]
        fn prepared_plan(
            &self,
            copy: &QString,
            error: &QString,
            path: &QString,
            calls: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "attachmentMime"]
        fn attachment_mime(&self, file_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "localPhase"]
        fn local_phase(&self, info_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "draftKind"]
        fn draft_kind(&self, current_json: &QString, inspection_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "draftFormat"]
        fn draft_format(&self, current_json: &QString, inspection_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "draftAnimated"]
        fn draft_animated(&self, format: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "draftRunsCode"]
        fn draft_runs_code(&self, current_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "draftSaved"]
        fn draft_saved(&self, current_json: &QString, saved_files_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "draftShowAllowed"]
        fn draft_show_allowed(&self, attachments_json: &QString, at: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "draftOpenPlan"]
        fn draft_open_plan(&self, file_json: &QString, ask: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "draftCopyImage"]
        fn draft_copy_image(&self, file_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "saveDialogPlan"]
        fn save_dialog_plan(
            &self,
            source: &QString,
            name: &QString,
            file_key: &QString,
            folder: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "externalLinkAllowed"]
        fn external_link_allowed(&self, url: &QString) -> bool;

        // OriginalFrame
        #[qinvokable]
        #[cxx_name = "findPlan"]
        fn find_plan(&self, ready: bool, narrow: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "stepPlan"]
        fn step_plan(&self, ready: bool, query_empty: bool, narrow: bool, by: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "closeFindPlan"]
        fn close_find_plan(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "findKeyPlan"]
        fn find_key_plan(&self, key: &QString, shift: bool, has_query: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "showInSourcePlan"]
        fn show_in_source_plan(&self, at: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "headerSourceAt"]
        fn header_source_at(&self, tab: &QString, info_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "defaultPartName"]
        fn default_part_name(&self, part_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "savePlan"]
        fn save_plan(
            &self,
            ready: bool,
            part: f64,
            head_json: &QString,
            info_json: &QString,
            folder: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "copySourceAllowed"]
        fn copy_source_allowed(&self, ready: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "previewPartPlan"]
        fn preview_part_plan(&self, info_json: &QString, part: f64, file: &QString) -> QString;

        // OriginalParts
        #[qinvokable]
        #[cxx_name = "visibleRows"]
        fn visible_rows(&self, parts_json: &QString, closed_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "partNamePlan"]
        fn part_name_plan(&self, part_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "partIcon"]
        fn part_icon(&self, part_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "partEncoding"]
        fn part_encoding(&self, part_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "choosePlan"]
        fn choose_plan(
            &self,
            parts_json: &QString,
            closed_json: &QString,
            found_json: &QString,
            at: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "initialPart"]
        fn initial_part(&self, parts_json: &QString, narrow: bool) -> f64;
        #[qinvokable]
        #[cxx_name = "inspectedPlan"]
        fn inspected_plan(&self, found_json: &QString, part: f64, info_json: &QString)
            -> QString;
        #[qinvokable]
        #[cxx_name = "reloadPlan"]
        fn reload_plan(
            &self,
            parts_json: &QString,
            current: f64,
            key: f64,
            decoded: bool,
        ) -> QString;

        // SourceView
        #[qinvokable]
        #[cxx_name = "selectionRange"]
        fn selection_range(&self, from_json: &QString, to_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "selectAllRange"]
        fn select_all_range(&self, count: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "pressSelection"]
        fn press_selection(&self, at_json: &QString, shift: bool, has_from: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "wholeRowRange"]
        fn whole_row_range(&self, at_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "wordRange"]
        fn word_range(&self, text: &QString, place: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "markPlan"]
        fn mark_plan(
            &self,
            range_json: &QString,
            index: f64,
            fold_lines: f64,
            length: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "copyPlan"]
        fn copy_plan(&self, range_json: &QString) -> QString;

        // OutgoingCard
        #[qinvokable]
        #[cxx_name = "toggleDetailsPlan"]
        fn toggle_details_plan(&self, collapsed: bool, details_shown: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "copiedFileAvailable"]
        fn copied_file_available(
            &self,
            tiles_json: &QString,
            copy_json: &QString,
            index: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "attachmentActionPlan"]
        fn attachment_action_plan(
            &self,
            tiles_json: &QString,
            copy_json: &QString,
            index: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "allCopied"]
        fn all_copied(&self, tiles_json: &QString, copy_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "bannerChangePlan"]
        fn banner_change_plan(
            &self,
            banner_json: &QString,
            shown_json: &QString,
            made: bool,
            fading_out: bool,
            has_note_item: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fadeFinishedPlan"]
        fn fade_finished_plan(&self, to: f64, has_banner: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "bannerTextPlan"]
        fn banner_text_plan(
            &self,
            banner_json: &QString,
            provider: &QString,
            account_name: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fixPlan"]
        fn fix_plan(&self, banner_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "menuTarget"]
        fn menu_target(&self, has_copy: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "menuPagePlan"]
        fn menu_page_plan(&self, page_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "peopleRow"]
        fn people_row(&self, addresses_json: &QString, expanded: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "accountLine"]
        fn account_line(&self, account_name: &QString, folders_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "imagesAllowed"]
        fn images_allowed(
            &self,
            block_remote: bool,
            load_once: bool,
            images_from: &QString,
            allowed_json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "imagesBlocked"]
        fn images_blocked(&self, has_message: bool, html: bool, remote_content: bool, images: bool)
            -> bool;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::reader_windows as rules;

#[derive(Default)]
pub struct ReaderWindowsCoreRust;

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn qstr(value: &str) -> QString {
    QString::from(value)
}

impl qobject::ReaderWindowsCore {
    fn closing_allowed(&self, quitting: bool, loaded: bool) -> bool {
        rules::closing_allowed(quitting, loaded)
    }

    fn show_toast_plan(&self, options_json: &QString, has_action: bool) -> QString {
        text(rules::show_toast_plan(&options_json.to_string(), has_action))
    }

    fn notify_plan(&self, text_value: &QString) -> QString {
        text(rules::notify_plan(&text_value.to_string()))
    }

    fn answer_plan(&self, kind: &QString, message: f64, blocked: &QString) -> QString {
        text(rules::answer_plan(
            &kind.to_string(),
            message,
            &blocked.to_string(),
        ))
    }

    fn reply_selection(&self, reply: &QString) -> QString {
        text(rules::reply_selection(&reply.to_string()))
    }

    fn reply_kind(&self, all: bool, can_reply_all: bool) -> QString {
        qstr(rules::reply_kind(all, can_reply_all))
    }

    fn reply_by_key_all(&self, other: bool, default_reply_all: bool) -> bool {
        rules::reply_by_key_all(other, default_reply_all)
    }

    fn reply_bar_name(&self, from: &QString, to_json: &QString) -> QString {
        text(rules::reply_bar_name(
            &from.to_string(),
            &to_json.to_string(),
        ))
    }

    fn reply_bar_visible(
        &self,
        has_answered: bool,
        has_draft: bool,
        holds_reply_bar: bool,
    ) -> bool {
        rules::reply_bar_visible(has_answered, has_draft, holds_reply_bar)
    }

    fn reply_bar_forward_offline(&self, has_answered: bool, blocked: bool) -> bool {
        rules::reply_bar_forward_offline(has_answered, blocked)
    }

    fn reader_keys_enabled(&self, has_thread: bool, menus_open: bool) -> bool {
        rules::reader_keys_enabled(has_thread, menus_open)
    }

    fn outgoing_card_follow(&self, shown: &QString, at_y_end: bool) -> bool {
        rules::outgoing_card_follow(&shown.to_string(), at_y_end)
    }

    fn thread_gone(
        &self,
        window_thread: f64,
        event_id: f64,
        asked: bool,
        json: &QString,
    ) -> bool {
        rules::thread_gone(window_thread, event_id, asked, &json.to_string())
    }

    fn images_from_sync(&self, current_len: f64, incoming_len: f64) -> bool {
        rules::images_from_sync(current_len, incoming_len)
    }

    fn moved_includes(&self, ids_json: &QString, thread: f64) -> bool {
        rules::moved_includes(&ids_json.to_string(), thread)
    }

    fn draft_key(&self, file_json: &QString) -> QString {
        text(rules::draft_key(&file_json.to_string()))
    }

    fn draft_file_ready(&self, file_json: &QString) -> bool {
        rules::draft_file_ready(&file_json.to_string())
    }

    fn draft_local_plan(
        &self,
        file_json: &QString,
        has_cache: bool,
        has_pending: bool,
    ) -> QString {
        text(rules::draft_local_plan(
            &file_json.to_string(),
            has_cache,
            has_pending,
        ))
    }

    fn prepared_plan(
        &self,
        copy: &QString,
        error: &QString,
        path: &QString,
        calls: f64,
    ) -> QString {
        text(rules::prepared_plan(
            &copy.to_string(),
            &error.to_string(),
            &path.to_string(),
            calls,
        ))
    }

    fn attachment_mime(&self, file_json: &QString) -> QString {
        text(rules::attachment_mime(&file_json.to_string()))
    }

    fn local_phase(&self, info_json: &QString) -> QString {
        text(rules::local_phase(&info_json.to_string()))
    }

    fn draft_kind(&self, current_json: &QString, inspection_json: &QString) -> QString {
        text(rules::draft_kind(
            &current_json.to_string(),
            &inspection_json.to_string(),
        ))
    }

    fn draft_format(&self, current_json: &QString, inspection_json: &QString) -> QString {
        text(rules::draft_format(
            &current_json.to_string(),
            &inspection_json.to_string(),
        ))
    }

    fn draft_animated(&self, format: &QString) -> bool {
        rules::draft_animated(&format.to_string())
    }

    fn draft_runs_code(&self, current_json: &QString) -> bool {
        rules::draft_runs_code(&current_json.to_string())
    }

    fn draft_saved(&self, current_json: &QString, saved_files_json: &QString) -> bool {
        rules::draft_saved(
            &current_json.to_string(),
            &saved_files_json.to_string(),
        )
    }

    fn draft_show_allowed(&self, attachments_json: &QString, at: f64) -> bool {
        rules::draft_show_allowed(&attachments_json.to_string(), at)
    }

    fn draft_open_plan(&self, file_json: &QString, ask: bool) -> QString {
        text(rules::draft_open_plan(&file_json.to_string(), ask))
    }

    fn draft_copy_image(&self, file_json: &QString) -> bool {
        rules::draft_copy_image(&file_json.to_string())
    }

    fn save_dialog_plan(
        &self,
        source: &QString,
        name: &QString,
        file_key: &QString,
        folder: &QString,
    ) -> QString {
        text(rules::save_dialog_plan(
            &source.to_string(),
            &name.to_string(),
            &file_key.to_string(),
            &folder.to_string(),
        ))
    }

    fn external_link_allowed(&self, url: &QString) -> bool {
        rules::external_link_allowed(&url.to_string())
    }

    fn find_plan(&self, ready: bool, narrow: bool) -> QString {
        text(rules::find_plan(ready, narrow))
    }

    fn step_plan(&self, ready: bool, query_empty: bool, narrow: bool, by: f64) -> QString {
        text(rules::step_plan(ready, query_empty, narrow, by))
    }

    fn close_find_plan(&self) -> QString {
        text(rules::close_find_plan())
    }

    fn find_key_plan(&self, key: &QString, shift: bool, has_query: bool) -> QString {
        text(rules::find_key_plan(&key.to_string(), shift, has_query))
    }

    fn show_in_source_plan(&self, at: f64) -> QString {
        text(rules::show_in_source_plan(at))
    }

    fn header_source_at(&self, tab: &QString, info_json: &QString) -> f64 {
        rules::header_source_at(&tab.to_string(), &info_json.to_string())
    }

    fn default_part_name(&self, part_json: &QString) -> QString {
        text(rules::default_part_name(&part_json.to_string()))
    }

    fn save_plan(
        &self,
        ready: bool,
        part: f64,
        head_json: &QString,
        info_json: &QString,
        folder: &QString,
    ) -> QString {
        text(rules::save_plan(
            ready,
            part,
            &head_json.to_string(),
            &info_json.to_string(),
            &folder.to_string(),
        ))
    }

    fn copy_source_allowed(&self, ready: bool) -> bool {
        rules::copy_source_allowed(ready)
    }

    fn preview_part_plan(&self, info_json: &QString, part: f64, file: &QString) -> QString {
        text(rules::preview_part_plan(
            &info_json.to_string(),
            part,
            &file.to_string(),
        ))
    }

    fn visible_rows(&self, parts_json: &QString, closed_json: &QString) -> QString {
        text(rules::visible_rows(
            &parts_json.to_string(),
            &closed_json.to_string(),
        ))
    }

    fn part_name_plan(&self, part_json: &QString) -> QString {
        text(rules::part_name_plan(&part_json.to_string()))
    }

    fn part_icon(&self, part_json: &QString) -> QString {
        text(rules::part_icon(&part_json.to_string()))
    }

    fn part_encoding(&self, part_json: &QString) -> QString {
        text(rules::part_encoding(&part_json.to_string()))
    }

    fn choose_plan(
        &self,
        parts_json: &QString,
        closed_json: &QString,
        found_json: &QString,
        at: f64,
    ) -> QString {
        text(rules::choose_plan(
            &parts_json.to_string(),
            &closed_json.to_string(),
            &found_json.to_string(),
            at,
        ))
    }

    fn initial_part(&self, parts_json: &QString, narrow: bool) -> f64 {
        rules::initial_part(&parts_json.to_string(), narrow)
    }

    fn inspected_plan(&self, found_json: &QString, part: f64, info_json: &QString) -> QString {
        text(rules::inspected_plan(
            &found_json.to_string(),
            part,
            &info_json.to_string(),
        ))
    }

    fn reload_plan(
        &self,
        parts_json: &QString,
        current: f64,
        key: f64,
        decoded: bool,
    ) -> QString {
        text(rules::reload_plan(
            &parts_json.to_string(),
            current,
            key,
            decoded,
        ))
    }

    fn selection_range(&self, from_json: &QString, to_json: &QString) -> QString {
        text(rules::selection_range(
            &from_json.to_string(),
            &to_json.to_string(),
        ))
    }

    fn select_all_range(&self, count: f64) -> QString {
        text(rules::select_all_range(count))
    }

    fn press_selection(&self, at_json: &QString, shift: bool, has_from: bool) -> QString {
        text(rules::press_selection(
            &at_json.to_string(),
            shift,
            has_from,
        ))
    }

    fn whole_row_range(&self, at_json: &QString) -> QString {
        text(rules::whole_row_range(&at_json.to_string()))
    }

    fn word_range(&self, text_value: &QString, place: f64) -> QString {
        text(rules::word_range(&text_value.to_string(), place))
    }

    fn mark_plan(
        &self,
        range_json: &QString,
        index: f64,
        fold_lines: f64,
        length: f64,
    ) -> QString {
        text(rules::mark_plan(
            &range_json.to_string(),
            index,
            fold_lines,
            length,
        ))
    }

    fn copy_plan(&self, range_json: &QString) -> QString {
        text(rules::copy_plan(&range_json.to_string()))
    }

    fn toggle_details_plan(&self, collapsed: bool, details_shown: bool) -> QString {
        text(rules::toggle_details_plan(collapsed, details_shown))
    }

    fn copied_file_available(
        &self,
        tiles_json: &QString,
        copy_json: &QString,
        index: f64,
    ) -> bool {
        rules::copied_file_available(
            &tiles_json.to_string(),
            &copy_json.to_string(),
            index,
        )
    }

    fn attachment_action_plan(
        &self,
        tiles_json: &QString,
        copy_json: &QString,
        index: f64,
    ) -> QString {
        text(rules::attachment_action_plan(
            &tiles_json.to_string(),
            &copy_json.to_string(),
            index,
        ))
    }

    fn all_copied(&self, tiles_json: &QString, copy_json: &QString) -> bool {
        rules::all_copied(&tiles_json.to_string(), &copy_json.to_string())
    }

    fn banner_change_plan(
        &self,
        banner_json: &QString,
        shown_json: &QString,
        made: bool,
        fading_out: bool,
        has_note_item: bool,
    ) -> QString {
        text(rules::banner_change_plan(
            &banner_json.to_string(),
            &shown_json.to_string(),
            made,
            fading_out,
            has_note_item,
        ))
    }

    fn fade_finished_plan(&self, to: f64, has_banner: bool) -> bool {
        rules::fade_finished_plan(to, has_banner)
    }

    fn banner_text_plan(
        &self,
        banner_json: &QString,
        provider: &QString,
        account_name: &QString,
    ) -> QString {
        text(rules::banner_text_plan(
            &banner_json.to_string(),
            &provider.to_string(),
            &account_name.to_string(),
        ))
    }

    fn fix_plan(&self, banner_json: &QString) -> QString {
        text(rules::fix_plan(&banner_json.to_string()))
    }

    fn menu_target(&self, has_copy: bool) -> QString {
        text(rules::menu_target(has_copy))
    }

    fn menu_page_plan(&self, page_json: &QString) -> QString {
        text(rules::menu_page_plan(&page_json.to_string()))
    }

    fn people_row(&self, addresses_json: &QString, expanded: bool) -> QString {
        text(rules::people_row(&addresses_json.to_string(), expanded))
    }

    fn account_line(&self, account_name: &QString, folders_json: &QString) -> QString {
        text(rules::account_line(
            &account_name.to_string(),
            &folders_json.to_string(),
        ))
    }

    fn images_allowed(
        &self,
        block_remote: bool,
        load_once: bool,
        images_from: &QString,
        allowed_json: &QString,
    ) -> bool {
        rules::images_allowed(
            block_remote,
            load_once,
            &images_from.to_string(),
            &allowed_json.to_string(),
        )
    }

    fn images_blocked(
        &self,
        has_message: bool,
        html: bool,
        remote_content: bool,
        images: bool,
    ) -> bool {
        rules::images_blocked(has_message, html, remote_content, images)
    }
}
