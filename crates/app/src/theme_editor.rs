//! `ThemeEditorCore`: the QML adapter for `mailbox_app_core::theme_editor`.
//!
//! The draft and seed model, palette edits, fix/save plans, import naming, theme card order and
//! delete/undo rules live in `app-core`. QML keeps the visual tree, layouts, dialogs, timers,
//! clipboard and file dialogs, focus calls, localized wording, QML item identity and the
//! imperative calls to the theme engine.

#![allow(clippy::too_many_arguments)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ThemeEditorCore = super::ThemeEditorCoreRust;

        #[qinvokable]
        #[cxx_name = "startState"]
        fn start_state(
            &self,
            entry_json: &QString,
            copy: bool,
            scheme: &QString,
            desktop_theme: &QString,
            copy_name: &QString,
            untitled_name: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "savedId"]
        fn saved_id(&self, copy: bool, entry_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "themeText"]
        fn theme_text(&self, draft_json: &QString) -> QString;
        #[qinvokable]
        fn edit(&self, draft_json: &QString, version: &QString, change_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "parseAccentInput"]
        fn parse_accent_input(&self, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "draftPlan"]
        fn draft_plan(
            &self,
            request_id: i32,
            current_request: i32,
            answer_json: &QString,
            version: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "draftPreview"]
        fn draft_preview(&self, answer_json: &QString, version: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "fixPlan"]
        fn fix_plan(&self, draft_json: &QString, answer_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "failVersions"]
        fn fail_versions(&self, made_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "ratioText"]
        fn ratio_text(&self, ratio_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "groupsShown"]
        fn groups_shown(&self, listed_json: &QString, made_version_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "tokenCount"]
        fn token_count(&self, draft_json: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "cancelAction"]
        fn cancel_action(&self, dirty: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "editorSavePlan"]
        fn editor_save_plan(&self, answer_json: &QString, use_theme: bool) -> QString;

        #[qinvokable]
        #[cxx_name = "importBelow"]
        fn import_below(&self, preview_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "existingTheme"]
        fn existing_theme(&self, preview_json: &QString, list_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importStart"]
        fn import_start(&self, source: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "freeName"]
        fn free_name(&self, name: &QString, list_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importResult"]
        fn import_result(&self, answer_json: &QString, list_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "importThemeText"]
        fn import_theme_text(
            &self,
            theme_json: &QString,
            name_text: &QString,
            preview_name: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "importSavePlan"]
        fn import_save_plan(
            &self,
            answer_json: &QString,
            replaced: bool,
            use_theme: bool,
            edit: bool,
            replaced_label: &QString,
            imported_label: &QString,
        ) -> QString;

        #[qinvokable]
        fn cards(
            &self,
            mailbox_json: &QString,
            desktop_json: &QString,
            list_json: &QString,
            deleted_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "lightOptions"]
        fn light_options(
            &self,
            cards_json: &QString,
            desktop_found: bool,
            deleted_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "useTarget"]
        fn use_target(&self, scheme: &QString, theme_light: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "removeRequest"]
        fn remove_request(
            &self,
            entry_json: &QString,
            active_id: &QString,
            theme_light: &QString,
            scheme: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "removePlan"]
        fn remove_plan(
            &self,
            entry_json: &QString,
            answer_json: &QString,
            was_active: bool,
            clear_theme_light: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "undoRequest"]
        fn undo_request(&self, deleted_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "undoPlan"]
        fn undo_plan(&self, answer_json: &QString, was_active: bool, id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "exportFileName"]
        fn export_file_name(&self, name: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "cardBelow"]
        fn card_below(&self, entry_json: &QString, is_deleted: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "canExport"]
        fn can_export(&self, entry_json: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "cardUnavailable"]
        fn card_unavailable(&self, entry_json: &QString, desktop_found: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "ownTheme"]
        fn own_theme(&self, entry_json: &QString) -> bool;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::theme_editor as rules;
use mailbox_app_core::theme_editor::Draft;
use serde::Serialize;
use serde_json::Value;

#[derive(Default)]
pub struct ThemeEditorCoreRust;

fn qtext(value: impl Into<String>) -> QString {
    QString::from(value.into().as_str())
}

fn parse(text: &QString) -> Value {
    serde_json::from_str(&text.to_string()).unwrap_or(Value::Null)
}

fn json_text(value: impl Serialize) -> QString {
    qtext(serde_json::to_string(&value).unwrap_or_else(|_| "null".into()))
}

fn parse_draft(text: &QString) -> Option<Draft> {
    serde_json::from_str(&text.to_string()).ok()
}

impl qobject::ThemeEditorCore {
    fn start_state(
        &self,
        entry_json: &QString,
        copy: bool,
        scheme: &QString,
        desktop_theme: &QString,
        copy_name: &QString,
        untitled_name: &QString,
    ) -> QString {
        let entry = parse(entry_json);
        json_text(rules::start_state(
            &entry,
            copy,
            &scheme.to_string(),
            &desktop_theme.to_string(),
            &copy_name.to_string(),
            &untitled_name.to_string(),
        ))
    }

    fn saved_id(&self, copy: bool, entry_json: &QString) -> QString {
        qtext(rules::saved_id(copy, &parse(entry_json)))
    }

    fn theme_text(&self, draft_json: &QString) -> QString {
        match parse_draft(draft_json) {
            Some(draft) => qtext(rules::theme_text(&draft)),
            None => QString::default(),
        }
    }

    fn edit(&self, draft_json: &QString, version: &QString, change_json: &QString) -> QString {
        let Some(draft) = parse_draft(draft_json) else {
            return qtext("null");
        };
        let next = rules::edit_draft(&draft, &version.to_string(), &parse(change_json));
        json_text(next)
    }

    fn parse_accent_input(&self, text: &QString) -> QString {
        json_text(rules::parse_accent_input(&text.to_string()))
    }

    fn draft_plan(
        &self,
        request_id: i32,
        current_request: i32,
        answer_json: &QString,
        version: &QString,
    ) -> QString {
        json_text(rules::draft_plan(
            request_id,
            current_request,
            &parse(answer_json),
            &version.to_string(),
        ))
    }

    fn draft_preview(&self, answer_json: &QString, version: &QString) -> QString {
        json_text(rules::draft_preview(&parse(answer_json), &version.to_string()))
    }

    fn fix_plan(&self, draft_json: &QString, answer_json: &QString) -> QString {
        let Some(draft) = parse_draft(draft_json) else {
            return qtext(r#"{"ok":false}"#);
        };
        json_text(rules::fix_plan(&draft, &parse(answer_json)))
    }

    fn fail_versions(&self, made_json: &QString) -> QString {
        json_text(rules::fail_versions(&parse(made_json)))
    }

    fn ratio_text(&self, ratio_json: &QString) -> QString {
        qtext(rules::ratio_text(&parse(ratio_json)))
    }

    fn groups_shown(&self, listed_json: &QString, made_version_json: &QString) -> QString {
        json_text(rules::groups_shown(
            &parse(listed_json),
            &parse(made_version_json),
        ))
    }

    fn token_count(&self, draft_json: &QString) -> i32 {
        rules::token_count(&parse(draft_json))
    }

    fn cancel_action(&self, dirty: bool) -> QString {
        qtext(rules::cancel_action(dirty))
    }

    fn editor_save_plan(&self, answer_json: &QString, use_theme: bool) -> QString {
        json_text(rules::editor_save_plan(&parse(answer_json), use_theme))
    }

    fn import_below(&self, preview_json: &QString) -> bool {
        rules::import_below(&parse(preview_json))
    }

    fn existing_theme(&self, preview_json: &QString, list_json: &QString) -> QString {
        json_text(rules::existing_theme(
            &parse(preview_json),
            &parse(list_json),
        ))
    }

    fn import_start(&self, source: &QString) -> QString {
        json_text(rules::import_start(&source.to_string()))
    }

    fn free_name(&self, name: &QString, list_json: &QString) -> QString {
        qtext(rules::free_name(&name.to_string(), &parse(list_json)))
    }

    fn import_result(&self, answer_json: &QString, list_json: &QString) -> QString {
        json_text(rules::import_result(
            &parse(answer_json),
            &parse(list_json),
        ))
    }

    fn import_theme_text(
        &self,
        theme_json: &QString,
        name_text: &QString,
        preview_name: &QString,
    ) -> QString {
        qtext(rules::import_theme_text(
            &theme_json.to_string(),
            &name_text.to_string(),
            &preview_name.to_string(),
        ))
    }

    fn import_save_plan(
        &self,
        answer_json: &QString,
        replaced: bool,
        use_theme: bool,
        edit: bool,
        replaced_label: &QString,
        imported_label: &QString,
    ) -> QString {
        json_text(rules::import_save_plan(
            &parse(answer_json),
            replaced,
            use_theme,
            edit,
            &replaced_label.to_string(),
            &imported_label.to_string(),
        ))
    }

    fn cards(
        &self,
        mailbox_json: &QString,
        desktop_json: &QString,
        list_json: &QString,
        deleted_json: &QString,
    ) -> QString {
        json_text(rules::cards(
            &parse(mailbox_json),
            &parse(desktop_json),
            &parse(list_json),
            &parse(deleted_json),
        ))
    }

    fn light_options(
        &self,
        cards_json: &QString,
        desktop_found: bool,
        deleted_json: &QString,
    ) -> QString {
        json_text(rules::light_options(
            &parse(cards_json),
            desktop_found,
            &parse(deleted_json),
        ))
    }

    fn use_target(&self, scheme: &QString, theme_light: &QString) -> QString {
        qtext(rules::use_target(&scheme.to_string(), &theme_light.to_string()))
    }

    fn remove_request(
        &self,
        entry_json: &QString,
        active_id: &QString,
        theme_light: &QString,
        scheme: &QString,
    ) -> QString {
        json_text(rules::remove_request(
            &parse(entry_json),
            &active_id.to_string(),
            &theme_light.to_string(),
            &scheme.to_string(),
        ))
    }

    fn remove_plan(
        &self,
        entry_json: &QString,
        answer_json: &QString,
        was_active: bool,
        clear_theme_light: bool,
    ) -> QString {
        json_text(rules::remove_plan(
            &parse(entry_json),
            &parse(answer_json),
            was_active,
            clear_theme_light,
        ))
    }

    fn undo_request(&self, deleted_json: &QString) -> QString {
        json_text(rules::undo_request(&parse(deleted_json)))
    }

    fn undo_plan(&self, answer_json: &QString, was_active: bool, id: &QString) -> QString {
        json_text(rules::undo_plan(
            &parse(answer_json),
            was_active,
            &id.to_string(),
        ))
    }

    fn export_file_name(&self, name: &QString) -> QString {
        qtext(rules::export_file_name(&name.to_string()))
    }

    fn card_below(&self, entry_json: &QString, is_deleted: bool) -> bool {
        rules::card_below(&parse(entry_json), is_deleted)
    }

    fn can_export(&self, entry_json: &QString) -> bool {
        rules::can_export(&parse(entry_json))
    }

    fn card_unavailable(&self, entry_json: &QString, desktop_found: bool) -> bool {
        rules::card_unavailable(&parse(entry_json), desktop_found)
    }

    fn own_theme(&self, entry_json: &QString) -> bool {
        rules::own_theme(&parse(entry_json))
    }
}
