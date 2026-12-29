//! `ReaderActionsCore`: the QML adapter for `mailbox_app_core::reader_actions`.
//!
//! The action menus, target resolution, pending thread-menu state and run plans live in
//! `app-core`. QML keeps the menu/popup object identity, geometry, focus, localized strings, key
//! hints and the calls to `MailService` and the shell.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ReaderActionsCore = super::ReaderActionsCoreRust;

        #[qinvokable]
        fn replies(
            &self,
            all: bool,
            forward_reason: &QString,
            list: bool,
            default_reply_all: bool,
            offline: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fromSender"]
        fn from_sender(&self, name: &QString, address: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openWindow"]
        fn open_window(&self) -> QString;
        #[qinvokable]
        #[cxx_name = "archiveReason"]
        fn archive_reason(&self, rows_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "threadItems"]
        fn thread_items(
            &self,
            rows_json: &QString,
            alone: bool,
            selected_json: &QString,
            windowed: bool,
            in_drafts: bool,
            can_select_unread: bool,
            has_draft: bool,
            default_reply_all: bool,
            offline: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "pageItems"]
        fn page_items(&self, has_page: bool, has_text: bool, has_link: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "messageItems"]
        fn message_items(
            &self,
            message_json: &QString,
            forward_blocked: bool,
            default_reply_all: bool,
            offline: bool,
            details_visible: bool,
            has_design: bool,
            themed: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "pdfRequest"]
        fn pdf_request(
            &self,
            thread: f64,
            message: f64,
            has_reader: bool,
            look: &QString,
            font: &QString,
            size: f64,
            block_remote: bool,
            allowed_json: &QString,
            load_once_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "pdfSavedKind"]
        fn pdf_saved_kind(&self, ok: bool, detail: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "requestPlan"]
        fn request_plan(
            &self,
            id: f64,
            bulk: bool,
            alone: bool,
            in_drafts: bool,
            command: &QString,
            selected_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "refreshCurrentPlan"]
        fn refresh_current_plan(&self, current_json: &QString, current_thread: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "threadMenuReady"]
        fn thread_menu_ready(
            &self,
            pending_json: &QString,
            id: f64,
            json: &QString,
            current_thread: f64,
            selected_json: &QString,
            windowed: bool,
            in_drafts: bool,
            can_select_unread: bool,
            has_draft: bool,
            default_reply_all: bool,
            offline: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "sourceFolder"]
        fn source_folder(
            &self,
            row_json: &QString,
            searching: bool,
            folder: &QString,
            mailbox: &QString,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "movePlan"]
        fn move_plan(
            &self,
            rows_json: &QString,
            destination: f64,
            searching: bool,
            folder: &QString,
            mailbox: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "onChecked"]
        fn on_checked(&self, rows_json: &QString, selected_json: &QString, alone: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "onSelection"]
        fn on_selection(&self, selected_json: &QString, reader_paged: bool) -> bool;
        #[qinvokable]
        fn target(
            &self,
            selected_json: &QString,
            reader_paged: bool,
            current_thread: f64,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "runPlan"]
        fn run_plan(&self, input_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "pickerGroups"]
        fn picker_groups(&self, rows_json: &QString, query: &QString) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::reader_actions as rules;

#[derive(Default)]
pub struct ReaderActionsCoreRust;

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

impl qobject::ReaderActionsCore {
    fn replies(
        &self,
        all: bool,
        forward_reason: &QString,
        list: bool,
        default_reply_all: bool,
        offline: bool,
    ) -> QString {
        text(rules::replies(
            all,
            &forward_reason.to_string(),
            list,
            default_reply_all,
            offline,
        ))
    }

    fn from_sender(&self, name: &QString, address: &QString) -> QString {
        text(rules::from_sender(
            &name.to_string(),
            &address.to_string(),
        ))
    }

    fn open_window(&self) -> QString {
        text(rules::open_window())
    }

    fn archive_reason(&self, rows_json: &QString) -> QString {
        text(rules::archive_reason(&rows_json.to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    fn thread_items(
        &self,
        rows_json: &QString,
        alone: bool,
        selected_json: &QString,
        windowed: bool,
        in_drafts: bool,
        can_select_unread: bool,
        has_draft: bool,
        default_reply_all: bool,
        offline: bool,
    ) -> QString {
        text(rules::thread_items(
            &rows_json.to_string(),
            alone,
            &selected_json.to_string(),
            windowed,
            in_drafts,
            can_select_unread,
            has_draft,
            default_reply_all,
            offline,
        ))
    }

    fn page_items(&self, has_page: bool, has_text: bool, has_link: bool) -> QString {
        text(rules::page_items(has_page, has_text, has_link))
    }

    #[allow(clippy::too_many_arguments)]
    fn message_items(
        &self,
        message_json: &QString,
        forward_blocked: bool,
        default_reply_all: bool,
        offline: bool,
        details_visible: bool,
        has_design: bool,
        themed: bool,
    ) -> QString {
        text(rules::message_items(
            &message_json.to_string(),
            forward_blocked,
            default_reply_all,
            offline,
            details_visible,
            has_design,
            themed,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn pdf_request(
        &self,
        thread: f64,
        message: f64,
        has_reader: bool,
        look: &QString,
        font: &QString,
        size: f64,
        block_remote: bool,
        allowed_json: &QString,
        load_once_json: &QString,
    ) -> QString {
        text(rules::pdf_request(
            thread,
            message,
            has_reader,
            &look.to_string(),
            &font.to_string(),
            size,
            block_remote,
            &allowed_json.to_string(),
            &load_once_json.to_string(),
        ))
    }

    fn pdf_saved_kind(&self, ok: bool, detail: &QString) -> QString {
        QString::from(rules::pdf_saved_kind(ok, &detail.to_string()))
    }

    fn request_plan(
        &self,
        id: f64,
        bulk: bool,
        alone: bool,
        in_drafts: bool,
        command: &QString,
        selected_json: &QString,
    ) -> QString {
        text(rules::request_plan(
            id,
            bulk,
            alone,
            in_drafts,
            &command.to_string(),
            &selected_json.to_string(),
        ))
    }

    fn refresh_current_plan(&self, current_json: &QString, current_thread: f64) -> QString {
        text(rules::refresh_current_plan(
            &current_json.to_string(),
            current_thread,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn thread_menu_ready(
        &self,
        pending_json: &QString,
        id: f64,
        json: &QString,
        current_thread: f64,
        selected_json: &QString,
        windowed: bool,
        in_drafts: bool,
        can_select_unread: bool,
        has_draft: bool,
        default_reply_all: bool,
        offline: bool,
    ) -> QString {
        text(rules::thread_menu_ready_plan(
            &pending_json.to_string(),
            id,
            &json.to_string(),
            current_thread,
            &selected_json.to_string(),
            windowed,
            in_drafts,
            can_select_unread,
            has_draft,
            default_reply_all,
            offline,
        ))
    }

    fn source_folder(
        &self,
        row_json: &QString,
        searching: bool,
        folder: &QString,
        mailbox: &QString,
    ) -> f64 {
        rules::source_folder(
            &row_json.to_string(),
            searching,
            &folder.to_string(),
            &mailbox.to_string(),
        )
    }

    fn move_plan(
        &self,
        rows_json: &QString,
        destination: f64,
        searching: bool,
        folder: &QString,
        mailbox: &QString,
    ) -> QString {
        text(rules::move_plan(
            &rows_json.to_string(),
            destination,
            searching,
            &folder.to_string(),
            &mailbox.to_string(),
        ))
    }

    fn on_checked(&self, rows_json: &QString, selected_json: &QString, alone: bool) -> bool {
        rules::on_checked(
            &rows_json.to_string(),
            &selected_json.to_string(),
            alone,
        )
    }

    fn on_selection(&self, selected_json: &QString, reader_paged: bool) -> bool {
        rules::on_selection(&selected_json.to_string(), reader_paged)
    }

    fn target(
        &self,
        selected_json: &QString,
        reader_paged: bool,
        current_thread: f64,
    ) -> f64 {
        rules::target(
            &selected_json.to_string(),
            reader_paged,
            current_thread,
        )
    }

    fn run_plan(&self, input_json: &QString) -> QString {
        text(rules::run_plan(&input_json.to_string()))
    }

    fn picker_groups(&self, rows_json: &QString, query: &QString) -> QString {
        text(rules::picker_groups(
            &rows_json.to_string(),
            &query.to_string(),
        ))
    }
}
