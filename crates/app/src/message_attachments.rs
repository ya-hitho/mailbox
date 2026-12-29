//! `MessageAttachmentsCore`: the QML adapter for `mailbox_app_core::message_attachments`.
//!
//! Attachment file state, lookup, fetch, preview, open, save and copy decisions live in
//! `app-core`. This bridge converts JSON and strings; `MessageAttachments.qml` keeps the item
//! tree, dialogs, file menu identity, timers, focus calls, localized text and
//! `AttachmentFiles` invocations.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type MessageAttachmentsCore = super::MessageAttachmentsCoreRust;

        #[qinvokable]
        #[cxx_name = "fileKey"]
        fn file_key(&self, message: f64, part: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fileState"]
        fn file_state(&self, files_json: &QString, message: f64, part: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "patchFile"]
        fn patch_file(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            change_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "inFlight"]
        fn in_flight(&self, state_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "kindOf"]
        fn kind_of(&self, name: &QString, mime: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "previewLimit"]
        fn preview_limit(&self) -> f64;
        #[qinvokable]
        #[cxx_name = "progressOf"]
        fn progress_of(&self, state_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "hasPending"]
        fn has_pending(&self, files_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "tickFiles"]
        fn tick_files(
            &self,
            files_json: &QString,
            now_ms: f64,
            delay_ms: f64,
            toast_life_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "lookupPlan"]
        fn lookup_plan(&self, messages_json: &QString, looked_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "fetchPlan"]
        fn fetch_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            op: &QString,
            offline: bool,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openPlan"]
        fn open_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            ask: bool,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "savePlan"]
        fn save_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            target: &QString,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "saveDialogPlan"]
        fn save_dialog_plan(
            &self,
            message: f64,
            file_json: &QString,
            current_folder: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "nestedSaveDialogPlan"]
        fn nested_save_dialog_plan(
            &self,
            source: &QString,
            name: &QString,
            current_folder: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "copyPlan"]
        fn copy_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            offline: bool,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "saveAllList"]
        fn save_all_list(&self, attachments_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "retryPlan"]
        fn retry_plan(&self, files_json: &QString, message: f64, file_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "folderOf"]
        fn folder_of(&self, file: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "savedFile"]
        fn saved_file(&self, files_json: &QString, message: f64, part: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "tileOf"]
        fn tile_of(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            offline: bool,
            menu_visible: bool,
            menu_message: f64,
            menu_part: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "showPreviewPlan"]
        fn show_preview_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            offline: bool,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "cancelPreviewPlan"]
        fn cancel_preview_plan(
            &self,
            files_json: &QString,
            attachments_json: &QString,
            message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "previewPhase"]
        fn preview_phase(
            &self,
            file_json: &QString,
            state_json: &QString,
            offline: bool,
            preview_limit: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "previewFields"]
        fn preview_fields(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            offline: bool,
            preview_limit: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "progressPlan"]
        fn progress_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            received: f64,
            total: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fetchedPlan"]
        fn fetched_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            file: &QString,
            info_json: &QString,
            attachments_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openedPlan"]
        fn opened_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            file: &QString,
            attachments_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "savedPlan"]
        fn saved_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            file: &QString,
            now_ms: f64,
            attachments_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "savedAllKind"]
        fn saved_all_kind(&self, missing: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "failedPlan"]
        fn failed_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            reason: &QString,
            retry_at: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fileMenuPlan"]
        fn file_menu_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            attachments_json: &QString,
            offline: bool,
            visible: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "attachmentPartAt"]
        fn attachment_part_at(&self, attachments_json: &QString, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "offlineResumePlan"]
        fn offline_resume_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            offline: bool,
            visible: bool,
            now_ms: f64,
            preview_limit: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "busyWaitPlan"]
        fn busy_wait_plan(
            &self,
            files_json: &QString,
            message: f64,
            part: &QString,
            visible: bool,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "busyRetryPlan"]
        fn busy_retry_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            offline: bool,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "downloadRequestPlan"]
        fn download_request_plan(
            &self,
            files_json: &QString,
            message: f64,
            file_json: &QString,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "fileToastTarget"]
        fn file_toast_target(&self, previewer_visible: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "saveDialogAccept"]
        fn save_dialog_accept(&self, local_source: &QString) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::message_attachments as rules;
use serde_json::Value;

#[derive(Default)]
pub struct MessageAttachmentsCoreRust;

fn text(value: &str) -> QString {
    QString::from(value)
}

fn json_text(value: &Value) -> QString {
    text(&serde_json::to_string(value).unwrap_or_else(|_| "null".into()))
}

fn string_text(value: String) -> QString {
    QString::from(value.as_str())
}

fn value(json: &QString) -> Value {
    rules::parse_json_value(&json.to_string())
}

fn array(json: &QString) -> Vec<Value> {
    rules::parse_json_array(&json.to_string())
}

impl qobject::MessageAttachmentsCore {
    fn file_key(&self, message: f64, part: &QString) -> QString {
        string_text(rules::file_key(message, &part.to_string()))
    }

    fn file_state(&self, files_json: &QString, message: f64, part: &QString) -> QString {
        let files = value(files_json);
        json_text(&rules::file_state(&files, message, &part.to_string()))
    }

    fn patch_file(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        change_json: &QString,
    ) -> QString {
        let files = value(files_json);
        let change = value(change_json);
        json_text(&rules::patch_file(
            &files,
            message,
            &part.to_string(),
            &change,
        ))
    }

    fn in_flight(&self, state_json: &QString) -> bool {
        rules::in_flight(&value(state_json))
    }

    fn kind_of(&self, name: &QString, mime: &QString) -> QString {
        text(rules::declared_kind(&name.to_string(), &mime.to_string()))
    }

    fn preview_limit(&self) -> f64 {
        rules::PREVIEW_LIMIT
    }

    fn progress_of(&self, state_json: &QString) -> f64 {
        rules::progress_of(&value(state_json))
    }

    fn has_pending(&self, files_json: &QString) -> bool {
        rules::has_pending(&value(files_json))
    }

    fn tick_files(
        &self,
        files_json: &QString,
        now_ms: f64,
        delay_ms: f64,
        toast_life_ms: f64,
    ) -> QString {
        json_text(&rules::tick_files(
            &value(files_json),
            now_ms,
            delay_ms,
            toast_life_ms,
        ))
    }

    fn lookup_plan(&self, messages_json: &QString, looked_json: &QString) -> QString {
        json_text(&rules::lookup_plan(&array(messages_json), &value(looked_json)))
    }

    fn fetch_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        op: &QString,
        offline: bool,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::fetch_plan(
            &value(files_json),
            message,
            &value(file_json),
            &op.to_string(),
            offline,
            now_ms,
        ))
    }

    fn open_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        ask: bool,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::open_plan(
            &value(files_json),
            message,
            &value(file_json),
            ask,
            now_ms,
        ))
    }

    fn save_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        target: &QString,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::save_plan(
            &value(files_json),
            message,
            &part.to_string(),
            &target.to_string(),
            now_ms,
        ))
    }

    fn save_dialog_plan(
        &self,
        message: f64,
        file_json: &QString,
        current_folder: &QString,
    ) -> QString {
        json_text(&rules::save_dialog_plan(
            message,
            &value(file_json),
            &current_folder.to_string(),
        ))
    }

    fn nested_save_dialog_plan(
        &self,
        source: &QString,
        name: &QString,
        current_folder: &QString,
    ) -> QString {
        json_text(&rules::nested_save_dialog_plan(
            &source.to_string(),
            &name.to_string(),
            &current_folder.to_string(),
        ))
    }

    fn copy_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        offline: bool,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::copy_plan(
            &value(files_json),
            message,
            &value(file_json),
            offline,
            now_ms,
        ))
    }

    fn save_all_list(&self, attachments_json: &QString) -> QString {
        json_text(&rules::save_all_list(&array(attachments_json)))
    }

    fn retry_plan(&self, files_json: &QString, message: f64, file_json: &QString) -> QString {
        json_text(&rules::retry_plan(
            &value(files_json),
            message,
            &value(file_json),
        ))
    }

    fn folder_of(&self, file: &QString) -> QString {
        string_text(rules::folder_of(&file.to_string()))
    }

    fn saved_file(&self, files_json: &QString, message: f64, part: &QString) -> QString {
        string_text(rules::saved_file(
            &value(files_json),
            message,
            &part.to_string(),
        ))
    }

    fn tile_of(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        offline: bool,
        menu_visible: bool,
        menu_message: f64,
        menu_part: &QString,
    ) -> QString {
        json_text(&rules::tile_of(
            &value(files_json),
            message,
            &value(file_json),
            offline,
            menu_visible,
            menu_message,
            &menu_part.to_string(),
        ))
    }

    fn show_preview_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        offline: bool,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::show_preview_plan(
            &value(files_json),
            message,
            &value(file_json),
            offline,
            now_ms,
        ))
    }

    fn cancel_preview_plan(
        &self,
        files_json: &QString,
        attachments_json: &QString,
        message: f64,
    ) -> QString {
        json_text(&rules::cancel_preview_plan(
            &value(files_json),
            &array(attachments_json),
            message,
        ))
    }

    fn preview_phase(
        &self,
        file_json: &QString,
        state_json: &QString,
        offline: bool,
        preview_limit: f64,
    ) -> QString {
        text(rules::preview_phase(
            &value(file_json),
            &value(state_json),
            offline,
            preview_limit,
        ))
    }

    fn preview_fields(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        offline: bool,
        preview_limit: f64,
    ) -> QString {
        json_text(&rules::preview_fields(
            &value(files_json),
            message,
            &value(file_json),
            offline,
            preview_limit,
        ))
    }

    fn progress_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        received: f64,
        total: f64,
    ) -> QString {
        json_text(&rules::progress_plan(
            &value(files_json),
            message,
            &part.to_string(),
            received,
            total,
        ))
    }

    fn fetched_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        file: &QString,
        info_json: &QString,
        attachments_json: &QString,
    ) -> QString {
        json_text(&rules::fetched_plan(
            &value(files_json),
            message,
            &part.to_string(),
            &file.to_string(),
            &info_json.to_string(),
            &array(attachments_json),
        ))
    }

    fn opened_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        file: &QString,
        attachments_json: &QString,
    ) -> QString {
        json_text(&rules::opened_plan(
            &value(files_json),
            message,
            &part.to_string(),
            &file.to_string(),
            &array(attachments_json),
        ))
    }

    fn saved_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        file: &QString,
        now_ms: f64,
        attachments_json: &QString,
    ) -> QString {
        json_text(&rules::saved_plan(
            &value(files_json),
            message,
            &part.to_string(),
            &file.to_string(),
            now_ms,
            &array(attachments_json),
        ))
    }

    fn saved_all_kind(&self, missing: i32) -> QString {
        text(rules::saved_all_kind(missing))
    }

    fn failed_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        reason: &QString,
        retry_at: f64,
    ) -> QString {
        json_text(&rules::failed_plan(
            &value(files_json),
            message,
            &part.to_string(),
            &reason.to_string(),
            retry_at,
        ))
    }

    fn file_menu_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        attachments_json: &QString,
        offline: bool,
        visible: bool,
    ) -> QString {
        json_text(&rules::file_menu_plan(
            &value(files_json),
            message,
            &part.to_string(),
            &array(attachments_json),
            offline,
            visible,
        ))
    }

    fn attachment_part_at(&self, attachments_json: &QString, index: i32) -> QString {
        string_text(rules::attachment_part_at(&array(attachments_json), index))
    }

    #[allow(clippy::too_many_arguments)]
    fn offline_resume_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        offline: bool,
        visible: bool,
        now_ms: f64,
        preview_limit: f64,
    ) -> QString {
        json_text(&rules::offline_resume_plan(
            &value(files_json),
            message,
            &value(file_json),
            offline,
            visible,
            now_ms,
            preview_limit,
        ))
    }

    fn busy_wait_plan(
        &self,
        files_json: &QString,
        message: f64,
        part: &QString,
        visible: bool,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::busy_wait_plan(
            &value(files_json),
            message,
            &part.to_string(),
            visible,
            now_ms,
        ))
    }

    fn busy_retry_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        offline: bool,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::busy_retry_plan(
            &value(files_json),
            message,
            &value(file_json),
            offline,
            now_ms,
        ))
    }

    fn download_request_plan(
        &self,
        files_json: &QString,
        message: f64,
        file_json: &QString,
        now_ms: f64,
    ) -> QString {
        json_text(&rules::download_request_plan(
            &value(files_json),
            message,
            &value(file_json),
            now_ms,
        ))
    }

    fn file_toast_target(&self, previewer_visible: bool) -> QString {
        text(rules::file_toast_target(previewer_visible))
    }

    fn save_dialog_accept(&self, local_source: &QString) -> QString {
        text(rules::save_dialog_accept(&local_source.to_string()))
    }
}
