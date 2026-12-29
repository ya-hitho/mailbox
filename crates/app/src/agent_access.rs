//! `AgentAccessCore`: the QML adapter for `mailbox_app_core::agent_access`.
//!
//! The rules and state live in `app-core`. QML keeps the localized group and preset
//! labels, the layout and the motion, and passes JSON to this object.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type AgentAccessCore = super::AgentAccessCoreRust;

        #[qinvokable]
        #[cxx_name = "allColumn"]
        fn all_column(&self, columns_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "appCol"]
        fn app_col(&self, columns_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "accountKeys"]
        fn account_keys(&self, columns_json: &QString) -> QString;
        #[qinvokable]
        fn rows(&self, groups_json: &QString) -> QString;
        #[qinvokable]
        fn cols(
            &self,
            columns_json: &QString,
            all_label: &QString,
            later_label: &QString,
        ) -> QString;
        #[qinvokable]
        fn have(&self, access_json: &QString, col: &QString) -> QString;
        #[qinvokable]
        fn column(
            &self,
            columns_json: &QString,
            key: &QString,
            all_label: &QString,
            later_label: &QString,
        ) -> QString;
        #[qinvokable]
        fn applies(&self, columns_json: &QString, group: &QString, col: &QString) -> bool;
        #[qinvokable]
        fn cell(
            &self,
            access_json: &QString,
            columns_json: &QString,
            row_key: &QString,
            col: &QString,
        ) -> QString;
        #[qinvokable]
        fn aggregate(&self, states_json: &QString) -> QString;
        #[qinvokable]
        fn state(
            &self,
            access_json: &QString,
            columns_json: &QString,
            row_key: &QString,
            col: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "rowOf"]
        fn row_of(&self, groups_json: &QString, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "groupOf"]
        fn group_of(&self, groups_json: &QString, action: &QString) -> QString;
        #[qinvokable]
        fn copy(&self, access_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setApp"]
        fn set_app(&self, access_json: &QString, key: &QString, on: bool) -> QString;
        #[qinvokable]
        fn set(&self, access_json: &QString, col: &QString, key: &QString, on: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "presetOf"]
        fn preset_of(&self, access_json: &QString, columns_json: &QString) -> QString;
        #[qinvokable]
        fn preset(&self, access_json: &QString, columns_json: &QString) -> QString;
        #[qinvokable]
        fn changed(
            &self,
            before_json: &QString,
            after_json: &QString,
            columns_json: &QString,
        ) -> QString;
        #[qinvokable]
        fn activate(
            &self,
            access_json: &QString,
            columns_json: &QString,
            row_key: &QString,
            col: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "choosePreset"]
        fn choose_preset(
            &self,
            access_json: &QString,
            columns_json: &QString,
            value: &QString,
        ) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::agent_access as rules;

#[derive(Default)]
pub struct AgentAccessCoreRust;

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

impl qobject::AgentAccessCore {
    fn all_column(&self, columns_json: &QString) -> bool {
        rules::all_column(&rules::columns_from_json(&columns_json.to_string()))
    }

    fn app_col(&self, columns_json: &QString) -> QString {
        text(rules::app_col(&rules::columns_from_json(
            &columns_json.to_string(),
        )))
    }

    fn account_keys(&self, columns_json: &QString) -> QString {
        let columns = rules::columns_from_json(&columns_json.to_string());
        text(
            serde_json::to_string(&rules::account_keys(&columns))
                .unwrap_or_else(|_| "[]".to_string()),
        )
    }

    fn rows(&self, groups_json: &QString) -> QString {
        text(rules::localized_rows_json(&groups_json.to_string()))
    }

    fn cols(
        &self,
        columns_json: &QString,
        all_label: &QString,
        later_label: &QString,
    ) -> QString {
        text(rules::cols_json(
            &columns_json.to_string(),
            &all_label.to_string(),
            &later_label.to_string(),
        ))
    }

    fn have(&self, access_json: &QString, col: &QString) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        let actions = rules::have(&access, &col.to_string());
        text(serde_json::to_string(actions).unwrap_or_else(|_| "[]".to_string()))
    }

    fn column(
        &self,
        columns_json: &QString,
        key: &QString,
        all_label: &QString,
        later_label: &QString,
    ) -> QString {
        rules::column_json(
            &columns_json.to_string(),
            &key.to_string(),
            &all_label.to_string(),
            &later_label.to_string(),
        )
        .map_or_else(QString::default, text)
    }

    fn applies(&self, columns_json: &QString, group: &QString, col: &QString) -> bool {
        let columns = rules::columns_from_json(&columns_json.to_string());
        rules::applies(&group.to_string(), &col.to_string(), &columns)
    }

    fn cell(
        &self,
        access_json: &QString,
        columns_json: &QString,
        row_key: &QString,
        col: &QString,
    ) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        let columns = rules::columns_from_json(&columns_json.to_string());
        text(
            rules::cell(
                &access,
                &row_key.to_string(),
                &col.to_string(),
                &columns,
            )
            .as_str()
            .to_string(),
        )
    }

    fn aggregate(&self, states_json: &QString) -> QString {
        text(rules::aggregate_json(&states_json.to_string())
            .as_str()
            .to_string())
    }

    fn state(
        &self,
        access_json: &QString,
        columns_json: &QString,
        row_key: &QString,
        col: &QString,
    ) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        let columns = rules::columns_from_json(&columns_json.to_string());
        text(
            rules::state(
                &access,
                &row_key.to_string(),
                &col.to_string(),
                &columns,
            )
            .as_str()
            .to_string(),
        )
    }

    fn row_of(&self, groups_json: &QString, key: &QString) -> QString {
        rules::localized_row_of(&groups_json.to_string(), &key.to_string())
            .map_or_else(QString::default, text)
    }

    fn group_of(&self, groups_json: &QString, action: &QString) -> QString {
        rules::localized_group_of(&groups_json.to_string(), &action.to_string())
            .map_or_else(QString::default, text)
    }

    fn copy(&self, access_json: &QString) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        text(rules::access_json(&rules::copy(&access)))
    }

    fn set_app(&self, access_json: &QString, key: &QString, on: bool) -> QString {
        let mut access = rules::access_from_json(&access_json.to_string());
        rules::set_app(&mut access, &key.to_string(), on);
        text(rules::access_json(&access))
    }

    fn set(&self, access_json: &QString, col: &QString, key: &QString, on: bool) -> QString {
        let mut access = rules::access_from_json(&access_json.to_string());
        rules::set(&mut access, &col.to_string(), &key.to_string(), on);
        text(rules::access_json(&access))
    }

    fn preset_of(&self, access_json: &QString, columns_json: &QString) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        let columns = rules::columns_from_json(&columns_json.to_string());
        text(rules::preset_of(&access, &columns).to_string())
    }

    fn preset(&self, access_json: &QString, columns_json: &QString) -> QString {
        self.preset_of(access_json, columns_json)
    }

    fn changed(
        &self,
        before_json: &QString,
        after_json: &QString,
        columns_json: &QString,
    ) -> QString {
        let before = rules::access_from_json(&before_json.to_string());
        let after = rules::access_from_json(&after_json.to_string());
        let columns = rules::columns_from_json(&columns_json.to_string());
        text(
            serde_json::to_string(&rules::changed(&before, &after, &columns))
                .unwrap_or_else(|_| "[]".to_string()),
        )
    }

    fn activate(
        &self,
        access_json: &QString,
        columns_json: &QString,
        row_key: &QString,
        col: &QString,
    ) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        let columns = rules::columns_from_json(&columns_json.to_string());
        rules::activate(
            &access,
            &columns,
            &row_key.to_string(),
            &col.to_string(),
        )
        .and_then(|plan| serde_json::to_string(&plan).ok())
        .map_or_else(QString::default, text)
    }

    fn choose_preset(
        &self,
        access_json: &QString,
        columns_json: &QString,
        value: &QString,
    ) -> QString {
        let access = rules::access_from_json(&access_json.to_string());
        let columns = rules::columns_from_json(&columns_json.to_string());
        rules::choose_preset(&access, &columns, &value.to_string())
            .and_then(|plan| serde_json::to_string(&plan).ok())
            .map_or_else(QString::default, text)
    }
}
