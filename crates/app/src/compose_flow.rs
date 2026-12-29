//! `ComposeFlowCore`: the QML adapter for `mailbox_app_core::compose_flow`.
//!
//! The compose, reply, forward, draft and send rules live in `app-core`. This bridge only
//! converts JSON and strings; `ComposeFlow.qml` keeps the editor, window, popup, timer and
//! animation objects and the localized text.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ComposeFlowCore = super::ComposeFlowCoreRust;

        #[qinvokable]
        #[cxx_name = "mailtoFields"]
        fn mailto_fields(&self, link: &QString) -> QString;
        #[qinvokable]
        fn senders(&self, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sameAddress"]
        fn same_address(&self, a: &QString, b: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "senderOf"]
        fn sender_of(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "senderAt"]
        fn sender_at(&self, address: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        fn account(&self, id: f64, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountAt"]
        fn account_at(&self, address: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "withAvailableSender"]
        fn with_available_sender(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "providerOf"]
        fn provider_of(&self, id: f64, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "inThread"]
        fn in_thread(
            &self,
            id: f64,
            message: f64,
            thread_messages_json: &QString,
            send_records_json: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "isReply"]
        fn is_reply(&self, kind: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "keyOf"]
        fn key_of(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "titleKey"]
        fn title_key(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn empty(&self, state_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "typedText"]
        fn typed_text(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "withReplyMode"]
        fn with_reply_mode(&self, state_json: &QString, kind: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "modeSubject"]
        fn mode_subject(&self, state_json: &QString, kind: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "withForwardedFiles"]
        fn with_forwarded_files(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn moved(&self, state_json: &QString, start_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "moveReplyUndoState"]
        fn move_reply_undo_state(&self, now_json: &QString, from_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "editRecipients"]
        fn edit_recipients(
            &self,
            state_json: &QString,
            entries_json: &QString,
            field: &QString,
            remove_index: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "externalOf"]
        fn external_of(&self, state_json: &QString, domains_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "signatureFor"]
        fn signature_for(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "withSignature"]
        fn with_signature(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "signatureSwapPlan"]
        fn signature_swap_plan(
            &self,
            state_json: &QString,
            editor_text: &QString,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "signatureUse"]
        fn signature_use(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "blockOf"]
        fn block_of(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "signatureRefresh"]
        fn signature_refresh(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "signatureEditTarget"]
        fn signature_edit_target(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "parseSnippets"]
        fn parse_snippets(&self, value: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "snippetRows"]
        fn snippet_rows(&self, snippets_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "snippetValues"]
        fn snippet_values(
            &self,
            state_json: &QString,
            accounts_json: &QString,
            date_text: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "fileName"]
        fn file_name(&self, url: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "quoteKind"]
        fn quote_kind(&self, kind: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "canUnfold"]
        fn can_unfold(&self, state_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "needsOriginal"]
        fn needs_original(&self, state_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "originalStatus"]
        fn original_status(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "nextFilePosition"]
        fn next_file_position(&self, state_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "nextOriginalPosition"]
        fn next_original_position(&self, state_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "withInline"]
        fn with_inline(
            &self,
            state_json: &QString,
            shown_ids_json: &QString,
            pasted_images_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "inlineIds"]
        fn inline_ids(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "hasRecipient"]
        fn has_recipient(&self, state_json: &QString, pending_inputs_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "fileStatus"]
        fn file_status(
            &self,
            state_json: &QString,
            account_json: &QString,
            send_limit: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "canSendAndArchive"]
        fn can_send_and_archive(&self, state_json: &QString, can_archive: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "addFilesPlan"]
        fn add_files_plan(&self, state_json: &QString, urls_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "removeFilePlan"]
        fn remove_file_plan(&self, state_json: &QString, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "savedDraft"]
        fn saved_draft(&self, id: &QString, drafts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "storedReply"]
        fn stored_reply(
            &self,
            replying: bool,
            drafts_json: &QString,
            thread_messages_json: &QString,
            window_states_json: &QString,
            send_records_json: &QString,
            message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "replyLine"]
        fn reply_line(
            &self,
            replying: bool,
            closed_reply_json: &QString,
            stored_reply_json: &QString,
            drafts_json: &QString,
            thread_messages_json: &QString,
            send_records_json: &QString,
            message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "shownDraftKeys"]
        fn shown_draft_keys(
            &self,
            drafts_json: &QString,
            states_json: &QString,
            thread_messages_json: &QString,
            send_records_json: &QString,
            message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "coversDraft"]
        fn covers_draft(&self, message_json: &QString, keys_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "holdsDraft"]
        fn holds_draft(&self, message_json: &QString, states_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "editDraftPlan"]
        fn edit_draft_plan(
            &self,
            message_json: &QString,
            drafts_json: &QString,
            in_window: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "discardDraftMessagePlan"]
        fn discard_draft_message_plan(
            &self,
            message_json: &QString,
            drafts_json: &QString,
            discarding_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "discardSavedPlan"]
        fn discard_saved_plan(
            &self,
            id: &QString,
            discarding_json: &QString,
            has_window: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "takeDiscarding"]
        fn take_discarding(&self, asked: &QString, discarding_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openLinePlan"]
        fn open_line_plan(
            &self,
            closed_reply_json: &QString,
            stored_reply_json: &QString,
            thread_messages_json: &QString,
            send_records_json: &QString,
            message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "discardLinePlan"]
        fn discard_line_plan(
            &self,
            closed_reply_json: &QString,
            stored_reply_json: &QString,
            thread_messages_json: &QString,
            send_records_json: &QString,
            message: f64,
        ) -> QString;
        #[qinvokable]
        fn awaits(&self, awaiting_json: &QString, asked: &QString) -> bool;
        #[qinvokable]
        fn revision(&self, state_json: &QString, versions_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "submitPlan"]
        fn submit_plan(
            &self,
            state_json: &QString,
            remove: bool,
            versions_json: &QString,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "retrySendKind"]
        fn retry_send_kind(&self, record_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "foldMs"]
        fn fold_ms(&self, origin: &QString, motion_scale: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "undoMs"]
        fn undo_ms(&self, seconds: f64, origin: &QString, motion_scale: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "watchValues"]
        fn watch_values(
            &self,
            remind_ms: f64,
            cancel_on_reply: bool,
            has_at: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "linkRecipients"]
        fn link_recipients(&self, cc: &QString, bcc: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "sendCheckInput"]
        fn send_check_input(
            &self,
            state_json: &QString,
            internal_domains_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "sendRequest"]
        fn send_request(
            &self,
            state_json: &QString,
            accounts_json: &QString,
            at_seconds: f64,
            remind_at: &QString,
            cancel_on_reply: bool,
            undo_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "modesOf"]
        fn modes_of(
            &self,
            state_json: &QString,
            forward_blocked: &QString,
            labels_json: &QString,
        ) -> QString;
        #[qinvokable]
        fn unfolds(
            &self,
            stage_present: bool,
            record_json: &QString,
            via: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "checkQuitPlan"]
        fn check_quit_plan(
            &self,
            quit_when_sent: bool,
            outbox_json: &QString,
            failures_when_quitting_json: &QString,
            unacked_waiting: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "quitPlan"]
        fn quit_plan(
            &self,
            quitting: bool,
            flush_ok: bool,
            pending: f64,
            unacked_waiting: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "failureLists"]
        fn failure_lists(
            &self,
            outbox_json: &QString,
            previous_json: &QString,
            pending_json: &QString,
            tracked_ids_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "startedPlan"]
        fn started_plan(
            &self,
            awaiting_json: &QString,
            started_json: &QString,
            context_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "attachedState"]
        fn attached_state(
            &self,
            attached_json: &QString,
            message: f64,
            in_window: bool,
            key: f64,
            draft_id: &QString,
            plain_default: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "draftOpenedPlan"]
        fn draft_opened_plan(
            &self,
            discarding_json: &QString,
            awaiting_json: &QString,
            asked: &QString,
            draft_json: &QString,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "originalTextState"]
        fn original_text_state(&self, state_json: &QString, message: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "originalFilesDecision"]
        fn original_files_decision(
            &self,
            state_json: &QString,
            message: f64,
            files_raw_json: &QString,
            forward_error: &QString,
            reply_error: &QString,
            reply_quote_missing: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "onUndoneState"]
        fn on_undone_state(
            &self,
            record_json: &QString,
            draft_json: &QString,
            key: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "pillKind"]
        fn pill_kind(
            &self,
            record_json: &QString,
            target: &QString,
            main: bool,
            accounts_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "outboxCounts"]
        fn outbox_counts(&self, outbox_json: &QString, unacked_waiting: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceSuspendPlan"]
        fn workspace_suspend_plan(
            &self,
            has_work: bool,
            flush_ok: bool,
            sheet_visible: bool,
            has_sheet_state: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "workspaceRestorePlan"]
        fn workspace_restore_plan(
            &self,
            sheet_suspended: bool,
            has_sheet_state: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "restoredPlan"]
        fn restored_plan(&self, state_json: &QString, key: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "windowDraftIndex"]
        fn window_draft_index(
            &self,
            window_draft_ids_json: &QString,
            draft_id: &QString,
        ) -> i32;
        #[qinvokable]
        #[cxx_name = "windowPoolPlan"]
        fn window_pool_plan(&self, entries_json: &QString, draft_id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "windowState"]
        fn window_state(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "closeWindowPlan"]
        fn close_window_plan(&self, input_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "closeWindowDraftPlan"]
        fn close_window_draft_plan(
            &self,
            empty: bool,
            has_account: bool,
            flush_ok: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "handOverPlan"]
        fn hand_over_plan(&self, target: &QString, main_shows: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "leavePlan"]
        fn leave_plan(
            &self,
            record_json: &QString,
            sheet_key: f64,
            reply_key: f64,
            window_keys_json: &QString,
            stage_present: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "popOutPlan"]
        fn pop_out_plan(
            &self,
            has_state: bool,
            submitting: bool,
            is_sheet: bool,
            is_reply: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "showPlan"]
        fn show_plan(&self, context_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openSavedPlan"]
        fn open_saved_plan(
            &self,
            state_json: &QString,
            beside: bool,
            send_records_json: &QString,
            current_message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openReplyCheck"]
        fn open_reply_check(
            &self,
            kind: &QString,
            message: f64,
            reply_json: &QString,
            in_thread_msg: bool,
            submitting: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openPlan"]
        fn open_plan(&self, context_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "openBesidePlan"]
        fn open_beside_plan(&self, context_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "replyKeyKind"]
        fn reply_key_kind(
            &self,
            target: f64,
            default_reply_all: bool,
            other: bool,
            can_reply_all: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "replyListKind"]
        fn reply_list_kind(&self, target: f64, can_reply_list: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "modeQuotePlan"]
        fn mode_quote_plan(&self, next_json: &QString, editor_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "plainTextPlan"]
        fn plain_text_plan(
            &self,
            old_state_json: &QString,
            next_state_json: &QString,
            shown_ids_json: &QString,
            pasted_images_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "draftFileProgress"]
        fn draft_file_progress(
            &self,
            state_json: &QString,
            file_id: &QString,
            name: &QString,
            progress: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "mergeSavedFiles"]
        fn merge_saved_files(&self, state_json: &QString, saved_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "replyNotSubmitting"]
        fn reply_not_submitting(&self, has_reply: bool, submitting: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "closeReplyState"]
        fn close_reply_state(&self, reply_json: &QString, cursor: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "focusReplyTarget"]
        fn focus_reply_target(
            &self,
            workspace_active: bool,
            reply_json: &QString,
            editor_length: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "discardDraftTarget"]
        fn discard_draft_target(
            &self,
            id: &QString,
            reply_draft_id: &QString,
            closed_draft_id: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "threadChangePlan"]
        fn thread_change_plan(
            &self,
            reply_json: &QString,
            closed_json: &QString,
            thread_messages_json: &QString,
            send_records_json: &QString,
            current_message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "openingReplyReady"]
        fn opening_reply_ready(
            &self,
            opening_json: &QString,
            thread_id: f64,
            message: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "failureHand"]
        fn failure_hand(
            &self,
            outbox_json: &QString,
            sent_outbox: f64,
            pending_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "failureOpen"]
        fn failure_open(
            &self,
            outbox_json: &QString,
            id: f64,
            pending_json: &QString,
            toast_error_visible: bool,
            toast_outbox: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "failureReopen"]
        fn failure_reopen(&self, outbox_json: &QString, toast_outbox: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "failureNext"]
        fn failure_next(
            &self,
            can_show: bool,
            pending_json: &QString,
            toast_error_visible: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "failureRefreshPlan"]
        fn failure_refresh_plan(
            &self,
            outbox_json: &QString,
            previous_json: &QString,
            pending_json: &QString,
            tracked_ids_json: &QString,
            sending_or_quitting: bool,
            toast_error_visible: bool,
            toast_outbox: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "sentPlan"]
        fn sent_plan(&self, record_json: &QString, stage_present: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "sendBlocked"]
        fn send_blocked(
            &self,
            file_status_text: &QString,
            submitting: bool,
            has_account: bool,
            locked: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "sendUndoPlan"]
        fn send_undo_plan(
            &self,
            at_present: bool,
            undo_seconds: f64,
            origin: &QString,
            motion_scale: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "restoreSendPlan"]
        fn restore_send_plan(&self, record_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "resumeSendPlan"]
        fn resume_send_plan(
            &self,
            reply_key: f64,
            record_key: f64,
            reply_message: f64,
            thread_messages_json: &QString,
            send_records_json: &QString,
            current_message: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "undoPlan"]
        fn undo_plan(
            &self,
            record_json: &QString,
            draft_json: &QString,
            via: &QString,
            next_key: i32,
            stage_present: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "stateAccountMissing"]
        fn state_account_missing(&self, state_json: &QString, accounts_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "completeRecipientsShouldCommit"]
        fn complete_recipients_should_commit(&self, recipients_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "suggestInput"]
        fn suggest_input(&self, state_json: &QString, input_text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "answerNeedsSelection"]
        fn answer_needs_selection(
            &self,
            has_selection_of: bool,
            reply_json: &QString,
            message: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "subjectOf"]
        fn subject_of(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "quitDialogState"]
        fn quit_dialog_state(&self, waiting: f64, failed: f64, offline: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "quitSendNowPlan"]
        fn quit_send_now_plan(&self, can_send_now: bool, outbox_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "refusedRejectDialog"]
        fn refused_reject_dialog(
            &self,
            dialog_visible: bool,
            dialog_busy: bool,
            outbox_len: f64,
            unacked_waiting: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "undoFailedWindow"]
        fn undo_failed_window(&self, window_outboxes_json: &QString, outbox: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "attachedAwaiting"]
        fn attached_awaiting(&self, awaiting_json: &QString, message: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "toastWaitDecision"]
        fn toast_wait_decision(
            &self,
            visible: bool,
            closing: bool,
            error: bool,
            tone: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "pillAccept"]
        fn pill_accept(&self, has_pill: bool, target: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "pillCounts"]
        fn pill_counts(&self, undo_ms_value: f64, target: &QString) -> bool;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::compose_flow as rules;

#[derive(Default)]
pub struct ComposeFlowCoreRust;

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

impl qobject::ComposeFlowCore {
    fn mailto_fields(&self, link: &QString) -> QString {
        text(rules::mailto_fields_json(&link.to_string()))
    }

    fn senders(&self, accounts_json: &QString) -> QString {
        text(rules::senders(&accounts_json.to_string()))
    }

    fn same_address(&self, a: &QString, b: &QString) -> bool {
        rules::same_address(&a.to_string(), &b.to_string())
    }

    fn sender_of(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::sender_of(&state_json.to_string(), &accounts_json.to_string()))
    }

    fn sender_at(&self, address: &QString, accounts_json: &QString) -> QString {
        text(rules::sender_at(&address.to_string(), &accounts_json.to_string()))
    }

    fn account(&self, id: f64, accounts_json: &QString) -> QString {
        text(rules::account_json(id, &accounts_json.to_string()))
    }

    fn account_at(&self, address: &QString, accounts_json: &QString) -> QString {
        text(rules::account_at(&address.to_string(), &accounts_json.to_string()))
    }

    fn with_available_sender(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::with_available_sender(
            &state_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn provider_of(&self, id: f64, accounts_json: &QString) -> QString {
        text(rules::provider_of(id, &accounts_json.to_string()))
    }

    fn in_thread(
        &self,
        id: f64,
        message: f64,
        thread_messages_json: &QString,
        send_records_json: &QString,
    ) -> bool {
        rules::in_thread(
            id,
            message,
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
        )
    }

    fn is_reply(&self, kind: &QString) -> bool {
        rules::is_reply(&kind.to_string())
    }

    fn key_of(&self, state_json: &QString) -> QString {
        text(rules::key_of(&state_json.to_string()))
    }

    fn title_key(&self, state_json: &QString) -> QString {
        text(rules::title_key(&state_json.to_string()))
    }

    fn empty(&self, state_json: &QString) -> bool {
        rules::empty_state(&state_json.to_string())
    }

    fn typed_text(&self, state_json: &QString) -> QString {
        text(rules::typed_text(&state_json.to_string()))
    }

    fn with_reply_mode(&self, state_json: &QString, kind: &QString) -> QString {
        text(rules::with_reply_mode(
            &state_json.to_string(),
            &kind.to_string(),
        ))
    }

    fn mode_subject(&self, state_json: &QString, kind: &QString) -> QString {
        text(rules::mode_subject(
            &state_json.to_string(),
            &kind.to_string(),
        ))
    }

    fn with_forwarded_files(&self, state_json: &QString) -> QString {
        text(rules::with_forwarded_files(&state_json.to_string()))
    }

    fn moved(&self, state_json: &QString, start_json: &QString) -> QString {
        text(rules::moved_state(
            &state_json.to_string(),
            &start_json.to_string(),
        ))
    }

    fn move_reply_undo_state(&self, now_json: &QString, from_json: &QString) -> QString {
        text(rules::move_reply_undo_state(
            &now_json.to_string(),
            &from_json.to_string(),
        ))
    }

    fn edit_recipients(
        &self,
        state_json: &QString,
        entries_json: &QString,
        field: &QString,
        remove_index: i32,
    ) -> QString {
        text(rules::edit_recipients(
            &state_json.to_string(),
            &entries_json.to_string(),
            &field.to_string(),
            remove_index,
        ))
    }

    fn external_of(&self, state_json: &QString, domains_json: &QString) -> QString {
        text(rules::external_of(
            &state_json.to_string(),
            &domains_json.to_string(),
        ))
    }

    fn signature_for(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::signature_for(
            &state_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn with_signature(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::with_signature(
            &state_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn signature_swap_plan(
        &self,
        state_json: &QString,
        editor_text: &QString,
        accounts_json: &QString,
    ) -> QString {
        text(rules::signature_swap_plan(
            &state_json.to_string(),
            &editor_text.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn signature_use(&self, state_json: &QString) -> QString {
        text(rules::signature_use(&state_json.to_string()))
    }

    fn block_of(&self, state_json: &QString) -> QString {
        text(rules::block_of(&state_json.to_string()))
    }

    fn signature_refresh(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::signature_refresh(
            &state_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn signature_edit_target(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::signature_edit_target(
            &state_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn parse_snippets(&self, value: &QString) -> QString {
        text(rules::parse_snippets(&value.to_string()))
    }

    fn snippet_rows(&self, snippets_json: &QString) -> QString {
        text(rules::snippet_rows(&snippets_json.to_string()))
    }

    fn snippet_values(
        &self,
        state_json: &QString,
        accounts_json: &QString,
        date_text: &QString,
    ) -> QString {
        text(rules::snippet_values(
            &state_json.to_string(),
            &accounts_json.to_string(),
            &date_text.to_string(),
        ))
    }

    fn file_name(&self, url: &QString) -> QString {
        text(rules::file_name(&url.to_string()))
    }

    fn quote_kind(&self, kind: &QString) -> QString {
        text(rules::quote_kind(&kind.to_string()).to_owned())
    }

    fn can_unfold(&self, state_json: &QString) -> bool {
        rules::can_unfold(&state_json.to_string())
    }

    fn needs_original(&self, state_json: &QString) -> bool {
        rules::needs_original(&state_json.to_string())
    }

    fn original_status(&self, state_json: &QString) -> QString {
        text(rules::original_status(&state_json.to_string()))
    }

    fn next_file_position(&self, state_json: &QString) -> f64 {
        rules::next_file_position(&state_json.to_string()) as f64
    }

    fn next_original_position(&self, state_json: &QString) -> f64 {
        rules::next_original_position(&state_json.to_string()) as f64
    }

    fn with_inline(
        &self,
        state_json: &QString,
        shown_ids_json: &QString,
        pasted_images_json: &QString,
    ) -> QString {
        text(rules::with_inline(
            &state_json.to_string(),
            &shown_ids_json.to_string(),
            &pasted_images_json.to_string(),
        ))
    }

    fn inline_ids(&self, state_json: &QString) -> QString {
        text(rules::inline_ids(&state_json.to_string()))
    }

    fn has_recipient(&self, state_json: &QString, pending_inputs_json: &QString) -> bool {
        rules::has_recipient(
            &state_json.to_string(),
            &pending_inputs_json.to_string(),
        )
    }

    fn file_status(
        &self,
        state_json: &QString,
        account_json: &QString,
        send_limit: i32,
    ) -> QString {
        text(rules::file_status(
            &state_json.to_string(),
            &account_json.to_string(),
            send_limit as i64,
        ))
    }

    fn can_send_and_archive(&self, state_json: &QString, can_archive: bool) -> bool {
        rules::can_send_and_archive(&state_json.to_string(), can_archive)
    }

    fn add_files_plan(&self, state_json: &QString, urls_json: &QString) -> QString {
        text(rules::add_files_plan(
            &state_json.to_string(),
            &urls_json.to_string(),
        ))
    }

    fn remove_file_plan(&self, state_json: &QString, index: i32) -> QString {
        text(rules::remove_file_plan(&state_json.to_string(), index))
    }

    fn saved_draft(&self, id: &QString, drafts_json: &QString) -> QString {
        text(rules::saved_draft(&id.to_string(), &drafts_json.to_string()))
    }

    fn stored_reply(
        &self,
        replying: bool,
        drafts_json: &QString,
        thread_messages_json: &QString,
        window_states_json: &QString,
        send_records_json: &QString,
        message: f64,
    ) -> QString {
        text(rules::stored_reply(
            replying,
            &drafts_json.to_string(),
            &thread_messages_json.to_string(),
            &window_states_json.to_string(),
            &send_records_json.to_string(),
            message,
        ))
    }

    fn reply_line(
        &self,
        replying: bool,
        closed_reply_json: &QString,
        stored_reply_json: &QString,
        drafts_json: &QString,
        thread_messages_json: &QString,
        send_records_json: &QString,
        message: f64,
    ) -> QString {
        text(rules::reply_line(
            replying,
            &closed_reply_json.to_string(),
            &stored_reply_json.to_string(),
            &drafts_json.to_string(),
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
            message,
        ))
    }

    fn shown_draft_keys(
        &self,
        drafts_json: &QString,
        states_json: &QString,
        thread_messages_json: &QString,
        send_records_json: &QString,
        message: f64,
    ) -> QString {
        text(rules::shown_draft_keys(
            &drafts_json.to_string(),
            &states_json.to_string(),
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
            message,
        ))
    }

    fn covers_draft(&self, message_json: &QString, keys_json: &QString) -> bool {
        rules::covers_draft(&message_json.to_string(), &keys_json.to_string())
    }

    fn holds_draft(&self, message_json: &QString, states_json: &QString) -> bool {
        rules::holds_draft(&message_json.to_string(), &states_json.to_string())
    }

    fn edit_draft_plan(
        &self,
        message_json: &QString,
        drafts_json: &QString,
        in_window: bool,
    ) -> QString {
        text(rules::edit_draft_plan(
            &message_json.to_string(),
            &drafts_json.to_string(),
            in_window,
        ))
    }

    fn discard_draft_message_plan(
        &self,
        message_json: &QString,
        drafts_json: &QString,
        discarding_json: &QString,
    ) -> QString {
        text(rules::discard_draft_message_plan(
            &message_json.to_string(),
            &drafts_json.to_string(),
            &discarding_json.to_string(),
        ))
    }

    fn discard_saved_plan(
        &self,
        id: &QString,
        discarding_json: &QString,
        has_window: bool,
    ) -> QString {
        text(rules::discard_saved_plan(
            &id.to_string(),
            &discarding_json.to_string(),
            has_window,
        ))
    }

    fn take_discarding(&self, asked: &QString, discarding_json: &QString) -> QString {
        text(rules::take_discarding(
            &asked.to_string(),
            &discarding_json.to_string(),
        ))
    }

    fn open_line_plan(
        &self,
        closed_reply_json: &QString,
        stored_reply_json: &QString,
        thread_messages_json: &QString,
        send_records_json: &QString,
        message: f64,
    ) -> QString {
        text(rules::open_line_plan(
            &closed_reply_json.to_string(),
            &stored_reply_json.to_string(),
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
            message,
        ))
    }

    fn discard_line_plan(
        &self,
        closed_reply_json: &QString,
        stored_reply_json: &QString,
        thread_messages_json: &QString,
        send_records_json: &QString,
        message: f64,
    ) -> QString {
        text(rules::discard_line_plan(
            &closed_reply_json.to_string(),
            &stored_reply_json.to_string(),
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
            message,
        ))
    }

    fn awaits(&self, awaiting_json: &QString, asked: &QString) -> bool {
        rules::awaits(&awaiting_json.to_string(), &asked.to_string())
    }

    fn revision(&self, state_json: &QString, versions_json: &QString) -> f64 {
        rules::revision(&state_json.to_string(), &versions_json.to_string())
    }

    fn submit_plan(
        &self,
        state_json: &QString,
        remove: bool,
        versions_json: &QString,
        accounts_json: &QString,
    ) -> QString {
        text(rules::submit_plan(
            &state_json.to_string(),
            remove,
            &versions_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn retry_send_kind(&self, record_json: &QString) -> QString {
        text(rules::retry_send_kind(&record_json.to_string()))
    }

    fn fold_ms(&self, origin: &QString, motion_scale: f64) -> i32 {
        rules::fold_ms(&origin.to_string(), motion_scale) as i32
    }

    fn undo_ms(&self, seconds: f64, origin: &QString, motion_scale: f64) -> i32 {
        rules::undo_ms(seconds, &origin.to_string(), motion_scale) as i32
    }

    fn watch_values(&self, remind_ms: f64, cancel_on_reply: bool, has_at: bool) -> QString {
        text(rules::watch_values(remind_ms, cancel_on_reply, has_at))
    }

    fn link_recipients(&self, cc: &QString, bcc: &QString) -> QString {
        text(rules::link_recipients(&cc.to_string(), &bcc.to_string()))
    }

    fn send_check_input(&self, state_json: &QString, internal_domains_json: &QString) -> QString {
        text(rules::send_check_input(
            &state_json.to_string(),
            &internal_domains_json.to_string(),
        ))
    }

    fn send_request(
        &self,
        state_json: &QString,
        accounts_json: &QString,
        at_seconds: f64,
        remind_at: &QString,
        cancel_on_reply: bool,
        undo_ms: f64,
    ) -> QString {
        text(rules::send_request(
            &state_json.to_string(),
            &accounts_json.to_string(),
            at_seconds,
            &remind_at.to_string(),
            cancel_on_reply,
            undo_ms,
        ))
    }

    fn modes_of(&self, state_json: &QString, forward_blocked: &QString, labels_json: &QString) -> QString {
        text(rules::modes_of(
            &state_json.to_string(),
            &forward_blocked.to_string(),
            &labels_json.to_string(),
        ))
    }

    fn unfolds(&self, stage_present: bool, record_json: &QString, via: &QString) -> bool {
        rules::unfolds_record(stage_present, &record_json.to_string(), &via.to_string())
    }

    fn check_quit_plan(
        &self,
        quit_when_sent: bool,
        outbox_json: &QString,
        failures_when_quitting_json: &QString,
        unacked_waiting: f64,
    ) -> QString {
        text(rules::check_quit_plan(
            quit_when_sent,
            &outbox_json.to_string(),
            &failures_when_quitting_json.to_string(),
            unacked_waiting as i64,
        ))
    }

    fn quit_plan(
        &self,
        quitting: bool,
        flush_ok: bool,
        pending: f64,
        unacked_waiting: f64,
    ) -> QString {
        text(rules::quit_plan(
            quitting,
            flush_ok,
            pending as i64,
            unacked_waiting as i64,
        ))
    }

    fn failure_lists(
        &self,
        outbox_json: &QString,
        previous_json: &QString,
        pending_json: &QString,
        tracked_ids_json: &QString,
    ) -> QString {
        text(rules::failure_lists(
            &outbox_json.to_string(),
            &previous_json.to_string(),
            &pending_json.to_string(),
            &tracked_ids_json.to_string(),
        ))
    }

    fn started_plan(
        &self,
        awaiting_json: &QString,
        started_json: &QString,
        context_json: &QString,
    ) -> QString {
        text(rules::started_plan(
            &awaiting_json.to_string(),
            &started_json.to_string(),
            &context_json.to_string(),
        ))
    }

    fn attached_state(
        &self,
        attached_json: &QString,
        message: f64,
        in_window: bool,
        key: f64,
        draft_id: &QString,
        plain_default: bool,
    ) -> QString {
        text(rules::attached_state(
            &attached_json.to_string(),
            message,
            in_window,
            key as i64,
            &draft_id.to_string(),
            plain_default,
        ))
    }

    fn draft_opened_plan(
        &self,
        discarding_json: &QString,
        awaiting_json: &QString,
        asked: &QString,
        draft_json: &QString,
        accounts_json: &QString,
    ) -> QString {
        text(rules::draft_opened_plan(
            &discarding_json.to_string(),
            &awaiting_json.to_string(),
            &asked.to_string(),
            &draft_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn original_text_state(&self, state_json: &QString, message: f64) -> QString {
        text(rules::original_text_state(&state_json.to_string(), message))
    }

    fn original_files_decision(
        &self,
        state_json: &QString,
        message: f64,
        files_raw_json: &QString,
        forward_error: &QString,
        reply_error: &QString,
        reply_quote_missing: bool,
    ) -> QString {
        text(rules::original_files_decision(
            &state_json.to_string(),
            message,
            &files_raw_json.to_string(),
            &forward_error.to_string(),
            &reply_error.to_string(),
            reply_quote_missing,
        ))
    }

    fn on_undone_state(
        &self,
        record_json: &QString,
        draft_json: &QString,
        key: f64,
    ) -> QString {
        text(rules::on_undone_state(
            &record_json.to_string(),
            &draft_json.to_string(),
            key as i64,
        ))
    }

    fn pill_kind(
        &self,
        record_json: &QString,
        target: &QString,
        main: bool,
        accounts_json: &QString,
    ) -> QString {
        text(rules::pill_kind(
            &record_json.to_string(),
            &target.to_string(),
            main,
            &accounts_json.to_string(),
        ))
    }

    fn outbox_counts(&self, outbox_json: &QString, unacked_waiting: f64) -> QString {
        text(rules::outbox_counts(
            &outbox_json.to_string(),
            unacked_waiting,
        ))
    }

    fn workspace_suspend_plan(
        &self,
        has_work: bool,
        flush_ok: bool,
        sheet_visible: bool,
        has_sheet_state: bool,
    ) -> QString {
        text(rules::workspace_suspend_plan(
            has_work,
            flush_ok,
            sheet_visible,
            has_sheet_state,
        ))
    }

    fn workspace_restore_plan(
        &self,
        sheet_suspended: bool,
        has_sheet_state: bool,
    ) -> QString {
        text(rules::workspace_restore_plan(sheet_suspended, has_sheet_state))
    }

    fn restored_plan(&self, state_json: &QString, key: f64) -> QString {
        text(rules::restored_plan(&state_json.to_string(), key))
    }

    fn window_draft_index(
        &self,
        window_draft_ids_json: &QString,
        draft_id: &QString,
    ) -> i32 {
        rules::window_draft_index(
            &window_draft_ids_json.to_string(),
            &draft_id.to_string(),
        )
    }

    fn window_pool_plan(&self, entries_json: &QString, draft_id: &QString) -> QString {
        text(rules::window_pool_plan(
            &entries_json.to_string(),
            &draft_id.to_string(),
        ))
    }

    fn window_state(&self, state_json: &QString, accounts_json: &QString) -> QString {
        text(rules::window_state(
            &state_json.to_string(),
            &accounts_json.to_string(),
        ))
    }

    fn close_window_plan(&self, input_json: &QString) -> QString {
        text(rules::close_window_plan(&input_json.to_string()))
    }

    fn close_window_draft_plan(
        &self,
        empty: bool,
        has_account: bool,
        flush_ok: bool,
    ) -> QString {
        text(rules::close_window_draft_plan(empty, has_account, flush_ok))
    }

    fn hand_over_plan(&self, target: &QString, main_shows: bool) -> QString {
        text(rules::hand_over_plan(&target.to_string(), main_shows))
    }

    fn leave_plan(
        &self,
        record_json: &QString,
        sheet_key: f64,
        reply_key: f64,
        window_keys_json: &QString,
        stage_present: bool,
    ) -> QString {
        text(rules::leave_plan(
            &record_json.to_string(),
            sheet_key,
            reply_key,
            &window_keys_json.to_string(),
            stage_present,
        ))
    }

    fn pop_out_plan(
        &self,
        has_state: bool,
        submitting: bool,
        is_sheet: bool,
        is_reply: bool,
    ) -> QString {
        text(rules::pop_out_plan(has_state, submitting, is_sheet, is_reply))
    }

    fn show_plan(&self, context_json: &QString) -> QString {
        text(rules::show_plan(&context_json.to_string()))
    }

    fn open_saved_plan(
        &self,
        state_json: &QString,
        beside: bool,
        send_records_json: &QString,
        current_message: f64,
    ) -> QString {
        text(rules::open_saved_plan(
            &state_json.to_string(),
            beside,
            &send_records_json.to_string(),
            current_message,
        ))
    }

    fn open_reply_check(
        &self,
        kind: &QString,
        message: f64,
        reply_json: &QString,
        in_thread_msg: bool,
        submitting: bool,
    ) -> QString {
        text(rules::open_reply_check(
            &kind.to_string(),
            message,
            &reply_json.to_string(),
            in_thread_msg,
            submitting,
        ))
    }

    fn open_plan(&self, context_json: &QString) -> QString {
        text(rules::open_plan(&context_json.to_string()))
    }

    fn open_beside_plan(&self, context_json: &QString) -> QString {
        text(rules::open_beside_plan(&context_json.to_string()))
    }

    fn reply_key_kind(
        &self,
        target: f64,
        default_reply_all: bool,
        other: bool,
        can_reply_all: bool,
    ) -> QString {
        text(rules::reply_key_kind(
            target,
            default_reply_all,
            other,
            can_reply_all,
        ))
    }

    fn reply_list_kind(&self, target: f64, can_reply_list: bool) -> QString {
        text(rules::reply_list_kind(target, can_reply_list))
    }

    fn mode_quote_plan(&self, next_json: &QString, editor_text: &QString) -> QString {
        text(rules::mode_quote_plan(
            &next_json.to_string(),
            &editor_text.to_string(),
        ))
    }

    fn plain_text_plan(
        &self,
        old_state_json: &QString,
        next_state_json: &QString,
        shown_ids_json: &QString,
        pasted_images_json: &QString,
    ) -> QString {
        text(rules::plain_text_plan(
            &old_state_json.to_string(),
            &next_state_json.to_string(),
            &shown_ids_json.to_string(),
            &pasted_images_json.to_string(),
        ))
    }

    fn draft_file_progress(
        &self,
        state_json: &QString,
        file_id: &QString,
        name: &QString,
        progress: f64,
    ) -> QString {
        text(rules::draft_file_progress(
            &state_json.to_string(),
            &file_id.to_string(),
            &name.to_string(),
            progress,
        ))
    }

    fn merge_saved_files(&self, state_json: &QString, saved_json: &QString) -> QString {
        text(rules::merge_saved_files(
            &state_json.to_string(),
            &saved_json.to_string(),
        ))
    }

    fn reply_not_submitting(&self, has_reply: bool, submitting: bool) -> bool {
        rules::reply_not_submitting(has_reply, submitting)
    }

    fn close_reply_state(&self, reply_json: &QString, cursor: f64) -> QString {
        text(rules::close_reply_state(&reply_json.to_string(), cursor))
    }

    fn focus_reply_target(
        &self,
        workspace_active: bool,
        reply_json: &QString,
        editor_length: f64,
    ) -> QString {
        text(rules::focus_reply_target(
            workspace_active,
            &reply_json.to_string(),
            editor_length,
        ))
    }

    fn discard_draft_target(
        &self,
        id: &QString,
        reply_draft_id: &QString,
        closed_draft_id: &QString,
    ) -> QString {
        text(rules::discard_draft_target(
            &id.to_string(),
            &reply_draft_id.to_string(),
            &closed_draft_id.to_string(),
        ))
    }

    fn thread_change_plan(
        &self,
        reply_json: &QString,
        closed_json: &QString,
        thread_messages_json: &QString,
        send_records_json: &QString,
        current_message: f64,
    ) -> QString {
        text(rules::thread_change_plan(
            &reply_json.to_string(),
            &closed_json.to_string(),
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
            current_message,
        ))
    }

    fn opening_reply_ready(
        &self,
        opening_json: &QString,
        thread_id: f64,
        message: f64,
    ) -> bool {
        rules::opening_reply_ready(&opening_json.to_string(), thread_id, message)
    }

    fn failure_hand(
        &self,
        outbox_json: &QString,
        sent_outbox: f64,
        pending_json: &QString,
    ) -> QString {
        text(rules::failure_hand(
            &outbox_json.to_string(),
            sent_outbox,
            &pending_json.to_string(),
        ))
    }

    fn failure_open(
        &self,
        outbox_json: &QString,
        id: f64,
        pending_json: &QString,
        toast_error_visible: bool,
        toast_outbox: f64,
    ) -> QString {
        text(rules::failure_open(
            &outbox_json.to_string(),
            id,
            &pending_json.to_string(),
            toast_error_visible,
            toast_outbox,
        ))
    }

    fn failure_reopen(&self, outbox_json: &QString, toast_outbox: f64) -> QString {
        text(rules::failure_reopen(&outbox_json.to_string(), toast_outbox))
    }

    fn failure_next(
        &self,
        can_show: bool,
        pending_json: &QString,
        toast_error_visible: bool,
    ) -> QString {
        text(rules::failure_next(
            can_show,
            &pending_json.to_string(),
            toast_error_visible,
        ))
    }

    fn failure_refresh_plan(
        &self,
        outbox_json: &QString,
        previous_json: &QString,
        pending_json: &QString,
        tracked_ids_json: &QString,
        sending_or_quitting: bool,
        toast_error_visible: bool,
        toast_outbox: f64,
    ) -> QString {
        text(rules::failure_refresh_plan(
            &outbox_json.to_string(),
            &previous_json.to_string(),
            &pending_json.to_string(),
            &tracked_ids_json.to_string(),
            sending_or_quitting,
            toast_error_visible,
            toast_outbox,
        ))
    }

    fn sent_plan(&self, record_json: &QString, stage_present: bool) -> QString {
        text(rules::sent_plan(&record_json.to_string(), stage_present))
    }

    fn send_blocked(
        &self,
        file_status_text: &QString,
        submitting: bool,
        has_account: bool,
        locked: bool,
    ) -> bool {
        rules::send_blocked(
            &file_status_text.to_string(),
            submitting,
            has_account,
            locked,
        )
    }

    fn send_undo_plan(
        &self,
        at_present: bool,
        undo_seconds: f64,
        origin: &QString,
        motion_scale: f64,
    ) -> QString {
        text(rules::send_undo_plan(
            at_present,
            undo_seconds,
            &origin.to_string(),
            motion_scale,
        ))
    }

    fn restore_send_plan(&self, record_json: &QString) -> QString {
        text(rules::restore_send_plan(&record_json.to_string()))
    }

    fn resume_send_plan(
        &self,
        reply_key: f64,
        record_key: f64,
        reply_message: f64,
        thread_messages_json: &QString,
        send_records_json: &QString,
        current_message: f64,
    ) -> QString {
        text(rules::resume_send_plan(
            reply_key,
            record_key,
            reply_message,
            &thread_messages_json.to_string(),
            &send_records_json.to_string(),
            current_message,
        ))
    }

    fn undo_plan(
        &self,
        record_json: &QString,
        draft_json: &QString,
        via: &QString,
        next_key: i32,
        stage_present: bool,
    ) -> QString {
        text(rules::undo_plan(
            &record_json.to_string(),
            &draft_json.to_string(),
            &via.to_string(),
            next_key as i64,
            stage_present,
        ))
    }

    fn state_account_missing(&self, state_json: &QString, accounts_json: &QString) -> bool {
        rules::state_account_missing(
            &state_json.to_string(),
            &accounts_json.to_string(),
        )
    }

    fn complete_recipients_should_commit(&self, recipients_json: &QString) -> bool {
        rules::complete_recipients_should_commit(&recipients_json.to_string())
    }

    fn suggest_input(&self, state_json: &QString, input_text: &QString) -> QString {
        text(rules::suggest_input(
            &state_json.to_string(),
            &input_text.to_string(),
        ))
    }

    fn answer_needs_selection(
        &self,
        has_selection_of: bool,
        reply_json: &QString,
        message: f64,
    ) -> bool {
        rules::answer_needs_selection(
            has_selection_of,
            &reply_json.to_string(),
            message,
        )
    }

    fn subject_of(&self, state_json: &QString) -> QString {
        text(rules::subject_of(&state_json.to_string()))
    }

    fn quit_dialog_state(&self, waiting: f64, failed: f64, offline: bool) -> QString {
        text(rules::quit_dialog_state(waiting, failed, offline))
    }

    fn quit_send_now_plan(&self, can_send_now: bool, outbox_json: &QString) -> QString {
        text(rules::quit_send_now_plan(
            can_send_now,
            &outbox_json.to_string(),
        ))
    }

    fn refused_reject_dialog(
        &self,
        dialog_visible: bool,
        dialog_busy: bool,
        outbox_len: f64,
        unacked_waiting: f64,
    ) -> bool {
        rules::refused_reject_dialog(
            dialog_visible,
            dialog_busy,
            outbox_len,
            unacked_waiting,
        )
    }

    fn undo_failed_window(&self, window_outboxes_json: &QString, outbox: f64) -> i32 {
        rules::undo_failed_window(&window_outboxes_json.to_string(), outbox)
    }

    fn attached_awaiting(&self, awaiting_json: &QString, message: f64) -> QString {
        text(rules::attached_awaiting(
            &awaiting_json.to_string(),
            message,
        ))
    }

    fn toast_wait_decision(
        &self,
        visible: bool,
        closing: bool,
        error: bool,
        tone: &QString,
    ) -> bool {
        rules::toast_wait_decision(visible, closing, error, &tone.to_string())
    }

    fn pill_accept(&self, has_pill: bool, target: &QString) -> bool {
        rules::pill_accept(has_pill, &target.to_string())
    }

    fn pill_counts(&self, undo_ms_value: f64, target: &QString) -> bool {
        rules::pill_counts(undo_ms_value, &target.to_string())
    }
}
