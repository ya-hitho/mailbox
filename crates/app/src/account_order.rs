//! `AccountOrderCore`: the QML adapter for `mailbox_app_core::account_order`.
//!
//! The drag/reorder state and decision rules live in `app-core`. QML keeps the row items, pointer
//! handlers, focus calls, public state properties, `MailService.reorderAccounts` and localized
//! error text. Each call passes the current public state as JSON and applies the returned plan.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type AccountOrderCore = super::AccountOrderCoreRust;

        #[qinvokable]
        #[cxx_name = "sameIds"]
        fn same_ids(&self, a_json: &QString, b_json: &QString) -> bool;
        #[qinvokable]
        fn dispatch(&self, state_json: &QString, ids_json: &QString) -> QString;
        #[qinvokable]
        fn begin(
            &self,
            state_json: &QString,
            rows_json: &QString,
            index: i32,
            has_row: bool,
            row_y: f64,
            row_height: f64,
            pointer_in_row_y: f64,
        ) -> QString;
        #[qinvokable]
        fn update(&self, state_json: &QString, rows_json: &QString, delta_y: f64) -> QString;
        #[qinvokable]
        fn commit(
            &self,
            state_json: &QString,
            accounts_json: &QString,
            rows_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "clearDrag"]
        fn clear_drag(&self, state_json: &QString) -> QString;
        #[qinvokable]
        fn cancel(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "resetForLeave"]
        fn reset_for_leave(&self, state_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "focusIndex"]
        fn focus_index(&self, accounts_json: &QString, id: f64, shown: bool) -> i32;
        #[qinvokable]
        #[cxx_name = "restoreFocus"]
        fn restore_focus(
            &self,
            pending_focus_id: f64,
            has_model: bool,
            model_id: f64,
            has_handle: bool,
            shown: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "rowOffset"]
        fn row_offset(
            &self,
            holding: bool,
            from_index: i32,
            to_index: i32,
            offset_y: f64,
            row_height: f64,
            index: i32,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "rowDropEdge"]
        fn row_drop_edge(
            &self,
            active: bool,
            from_index: i32,
            to_index: i32,
            index: i32,
        ) -> i32;
        #[qinvokable]
        #[cxx_name = "moveBy"]
        fn move_by(
            &self,
            state_json: &QString,
            accounts_json: &QString,
            account_id: f64,
            delta: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "onSaved"]
        fn on_saved(
            &self,
            state_json: &QString,
            error: &QString,
            accounts_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "shownChanged"]
        fn shown_changed(&self, state_json: &QString, shown: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "accountsChanged"]
        fn accounts_changed(&self, state_json: &QString, accounts_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "focusRetry"]
        fn focus_retry(&self, state_json: &QString, id: f64) -> QString;
    }
}

pub use mailbox_app_core::account_order::*;

use cxx_qt_lib::QString;
use serde_json::{Value, json};

#[derive(Default)]
pub struct AccountOrderCoreRust;

fn qtext(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

fn emit(
    state: &DragState,
    send: Option<Vec<i64>>,
    save_failed: Option<String>,
    focus_id: i64,
    focus: bool,
) -> QString {
    let value = json!({
        "state": state,
        "send": send,
        "saveFailed": save_failed,
        "focusId": focus_id,
        "focus": focus,
    });
    qtext(serde_json::to_string(&value).unwrap_or_else(|_| "{}".into()))
}

fn emit_state(state: &DragState) -> QString {
    emit(state, None, None, state.pending_focus_id, false)
}

impl qobject::AccountOrderCore {
    fn same_ids(&self, a_json: &QString, b_json: &QString) -> bool {
        same_ids_json(&a_json.to_string(), &b_json.to_string())
    }

    fn dispatch(&self, state_json: &QString, ids_json: &QString) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let ids = parse_id_list(&ids_json.to_string());
        let send = state.dispatch(&ids);
        emit(&state, send, None, -1, false)
    }

    fn begin(
        &self,
        state_json: &QString,
        rows_json: &QString,
        index: i32,
        has_row: bool,
        row_y: f64,
        row_height: f64,
        pointer_in_row_y: f64,
    ) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let rows = parse_rows(&rows_json.to_string());
        state.begin(
            index,
            &rows,
            has_row,
            row_y,
            row_height,
            pointer_in_row_y,
        );
        emit_state(&state)
    }

    fn update(&self, state_json: &QString, rows_json: &QString, delta_y: f64) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let rows = parse_rows(&rows_json.to_string());
        state.update(delta_y, &rows);
        emit_state(&state)
    }

    fn commit(
        &self,
        state_json: &QString,
        accounts_json: &QString,
        rows_json: &QString,
    ) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let accounts = account_ids(&accounts_json.to_string());
        let rows = parse_rows(&rows_json.to_string());
        let send = state.commit(&accounts, &rows);
        emit(&state, send, None, -1, false)
    }

    fn clear_drag(&self, state_json: &QString) -> QString {
        let mut state = parse_state(&state_json.to_string());
        state.clear_drag();
        emit_state(&state)
    }

    fn cancel(&self, state_json: &QString) -> QString {
        let mut state = parse_state(&state_json.to_string());
        state.cancel();
        emit_state(&state)
    }

    fn reset_for_leave(&self, state_json: &QString) -> QString {
        let mut state = parse_state(&state_json.to_string());
        state.reset_for_leave();
        emit_state(&state)
    }

    fn focus_index(&self, accounts_json: &QString, id: f64, shown: bool) -> i32 {
        focus_index(&account_ids(&accounts_json.to_string()), id as i64, shown)
    }

    fn restore_focus(
        &self,
        pending_focus_id: f64,
        has_model: bool,
        model_id: f64,
        has_handle: bool,
        shown: bool,
    ) -> bool {
        restore_focus(
            pending_focus_id as i64,
            has_model,
            model_id as i64,
            has_handle,
            shown,
        )
    }

    fn row_offset(
        &self,
        holding: bool,
        from_index: i32,
        to_index: i32,
        offset_y: f64,
        row_height: f64,
        index: i32,
    ) -> f64 {
        row_offset_at(
            holding,
            from_index,
            to_index,
            offset_y,
            row_height,
            index,
        )
    }

    fn row_drop_edge(&self, active: bool, from_index: i32, to_index: i32, index: i32) -> i32 {
        row_drop_edge_at(active, from_index, to_index, index)
    }

    fn move_by(
        &self,
        state_json: &QString,
        accounts_json: &QString,
        account_id: f64,
        delta: i32,
    ) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let accounts = account_ids(&accounts_json.to_string());
        let send = state.move_by(&accounts, account_id as i64, delta);
        emit(&state, send, None, -1, false)
    }

    fn on_saved(
        &self,
        state_json: &QString,
        error: &QString,
        accounts_json: &QString,
    ) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let accounts = account_ids(&accounts_json.to_string());
        let outcome = state.on_saved(&error.to_string(), &accounts);
        emit(
            &state,
            outcome.send,
            outcome.save_failed,
            state.pending_focus_id,
            false,
        )
    }

    fn shown_changed(&self, state_json: &QString, shown: bool) -> QString {
        let mut state = parse_state(&state_json.to_string());
        state.on_shown_changed(shown);
        emit_state(&state)
    }

    fn accounts_changed(&self, state_json: &QString, accounts_json: &QString) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let accounts = account_ids(&accounts_json.to_string());
        let focus_id = state.on_accounts_changed(&accounts);
        emit(&state, None, None, focus_id, false)
    }

    fn focus_retry(&self, state_json: &QString, id: f64) -> QString {
        let mut state = parse_state(&state_json.to_string());
        let focus = state.focus_retry(id as i64);
        let value = json!({
            "state": state,
            "send": Value::Null,
            "saveFailed": Value::Null,
            "focusId": -1,
            "focus": focus,
        });
        qtext(serde_json::to_string(&value).unwrap_or_else(|_| "{}".into()))
    }
}
