//! `KeymapEngine`: the keymap (`mailbox-keymap`) for QML. QML reads it through the `Keymap`
//! singleton (`qml/foundation/Keymap.qml`), which parses `table` once per change; the app keeps
//! `savedPreset` and `saved` in its settings and gives them back with `load` at start.
//!
//! Undo is one level, for the last toast only: a remove, a replace, a reset, a change of preset or
//! a removed problem keeps a copy of the keymap from before it (`Keymap` is `Clone`), and `undo`
//! puts it back. A plain add drops the copy, so an Undo can never take back a key added after its
//! act.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// Every action's keys, as JSON (`mailbox_keymap::table_json`).
        #[qproperty(QString, table, READ, NOTIFY)]
        /// The person's own keys, as the app saves them: empty for none.
        #[qproperty(QString, saved, READ, NOTIFY)]
        /// The chosen preset, as the app saves it: empty for a person who chose none. The preset
        /// in use is the table's `preset`.
        #[qproperty(QString, saved_preset, cxx_name = "savedPreset", READ, NOTIFY)]
        /// The last act can be undone (`undo`).
        #[qproperty(bool, can_undo, cxx_name = "canUndo", READ, NOTIFY)]
        type KeymapEngine = super::KeymapEngineRust;

        /// The person's saved preset and keys. A preset this version does not have is the
        /// default one. Entries that do not work any more are left out and listed in the
        /// table's `problems`.
        #[qinvokable]
        fn load(self: Pin<&mut KeymapEngine>, preset: &QString, saved: &QString);
        /// The keys of the person's own that work now and would not with the preset `id`: a JSON
        /// list as the table's `problems`, with no change.
        #[qinvokable]
        #[cxx_name = "presetClashes"]
        fn preset_clashes(self: &KeymapEngine, id: &QString) -> QString;
        /// Takes the built-in keys of the preset `id`. The person's own keys stay; one that
        /// clashes is set aside in the table's `problems`. It can be undone. False: nothing
        /// changed.
        #[qinvokable]
        #[cxx_name = "setPreset"]
        fn set_preset(self: Pin<&mut KeymapEngine>, id: &QString) -> bool;
        /// Gives `action` a key of the person's own (portable text, `Ctrl+Shift+L` or `G,I`).
        /// With `replace`, a key of the person's own that blocks it goes. The answer is JSON:
        /// `{ ok, removed }` or `{ ok: false, reason, clashes }`. A replace can be undone.
        #[qinvokable]
        fn add(
            self: Pin<&mut KeymapEngine>,
            action: &QString,
            keys: &QString,
            replace: bool,
        ) -> QString;
        /// Takes a key of the person's own from `action`: the same JSON answer. It can be undone.
        #[qinvokable]
        fn remove(self: Pin<&mut KeymapEngine>, action: &QString, keys: &QString) -> QString;
        /// What `add(action, keys, false)` would answer, with no change: JSON
        /// `{ ok, reason, clashes, shadows }`.
        #[qinvokable]
        fn check(self: &KeymapEngine, action: &QString, keys: &QString) -> QString;
        /// One press of a key event (`event.key`, `event.modifiers`), as a recorder takes it:
        /// JSON `{ kind: "key", keys, hint }`, `{ kind: "modifiers", hint }` or `{ kind: "unknown" }`.
        #[qinvokable]
        #[cxx_name = "pressText"]
        fn press_text(self: &KeymapEngine, key: i32, modifiers: i32) -> QString;
        /// Each press of a portable text as the design writes it: a JSON list (empty for a text
        /// that is no key).
        #[qinvokable]
        fn presses(self: &KeymapEngine, keys: &QString) -> QString;
        /// Takes the problem at `position` in the table's `problems`, and its saved entry. It
        /// can be undone.
        #[qinvokable]
        #[cxx_name = "removeProblem"]
        fn remove_problem(self: Pin<&mut KeymapEngine>, position: i32) -> bool;
        /// Takes every saved entry that did not load; the working keys stay. It can be undone.
        #[qinvokable]
        #[cxx_name = "clearProblems"]
        fn clear_problems(self: Pin<&mut KeymapEngine>);
        /// Puts back the keymap from before the last act that can be undone.
        #[qinvokable]
        fn undo(self: Pin<&mut KeymapEngine>) -> bool;
        /// The last act's toast went: its undo goes with it.
        #[qinvokable]
        #[cxx_name = "dropUndo"]
        fn drop_undo(self: Pin<&mut KeymapEngine>);
        /// Everything `keys` would clash with if `action` had it, shadows too, the worst first:
        /// a JSON list (empty for a key that is no key).
        #[qinvokable]
        fn clashes(self: &KeymapEngine, action: &QString, keys: &QString) -> QString;
        /// Takes every key of the person's own from `action`. It can be undone.
        #[qinvokable]
        fn reset(self: Pin<&mut KeymapEngine>, action: &QString);
        /// Takes every key of the person's own, and every saved entry. It can be undone.
        #[qinvokable]
        #[cxx_name = "resetAll"]
        fn reset_all(self: Pin<&mut KeymapEngine>);
        /// A key event (`event.key`, `event.modifiers`) is one of `action`'s one-step keys.
        #[qinvokable]
        fn matches(self: &KeymapEngine, action: &QString, key: i32, modifiers: i32) -> bool;
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::keymap::{KeymapSession, KeymapState};

pub struct KeymapEngineRust {
    session: KeymapSession,
    table: QString,
    saved: QString,
    saved_preset: QString,
    can_undo: bool,
}

impl Default for KeymapEngineRust {
    fn default() -> Self {
        let session = KeymapSession::new();
        let state = session.state();
        Self {
            session,
            table: QString::from(&state.table),
            saved: QString::from(&state.saved),
            saved_preset: QString::from(&state.saved_preset),
            can_undo: state.can_undo,
        }
    }
}

impl qobject::KeymapEngine {
    fn load(mut self: Pin<&mut Self>, preset: &QString, saved: &QString) {
        let preset = preset.to_string();
        let saved = saved.to_string();
        self.as_mut().rust_mut().session.load(&preset, &saved);
        let state = self.rust().session.state();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.saved = QString::from(&state.saved);
            rust.saved_preset = QString::from(&preset);
        }
        self.publish();
    }

    fn preset_clashes(&self, id: &QString) -> QString {
        let session = &self.rust().session;
        QString::from(&session.preset_clashes(&id.to_string()))
    }

    fn set_preset(mut self: Pin<&mut Self>, id: &QString) -> bool {
        let changed = self.as_mut().rust_mut().session.set_preset(&id.to_string());
        if changed {
            self.publish();
        }
        changed
    }

    fn add(mut self: Pin<&mut Self>, action: &QString, keys: &QString, replace: bool) -> QString {
        let result =
            self.as_mut()
                .rust_mut()
                .session
                .add(&action.to_string(), &keys.to_string(), replace);
        self.publish();
        QString::from(&result)
    }

    fn remove(mut self: Pin<&mut Self>, action: &QString, keys: &QString) -> QString {
        let result = self
            .as_mut()
            .rust_mut()
            .session
            .remove(&action.to_string(), &keys.to_string());
        self.publish();
        QString::from(&result)
    }

    fn check(&self, action: &QString, keys: &QString) -> QString {
        let result = self
            .rust()
            .session
            .check(&action.to_string(), &keys.to_string());
        QString::from(&result)
    }

    fn press_text(&self, key: i32, modifiers: i32) -> QString {
        let result = self.rust().session.press_text(key, modifiers);
        QString::from(&result)
    }

    fn presses(&self, keys: &QString) -> QString {
        let result = self.rust().session.presses(&keys.to_string());
        QString::from(&result)
    }

    fn remove_problem(mut self: Pin<&mut Self>, position: i32) -> bool {
        let changed = self.as_mut().rust_mut().session.remove_problem(position);
        if changed {
            self.publish();
        }
        changed
    }

    fn clear_problems(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().session.clear_problems();
        self.publish();
    }

    fn undo(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().session.undo();
        if changed {
            self.publish();
        }
        changed
    }

    fn drop_undo(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().session.drop_undo();
        self.publish();
    }

    fn clashes(&self, action: &QString, keys: &QString) -> QString {
        let result = self
            .rust()
            .session
            .clashes(&action.to_string(), &keys.to_string());
        QString::from(&result)
    }

    fn reset(mut self: Pin<&mut Self>, action: &QString) {
        self.as_mut().rust_mut().session.reset(&action.to_string());
        self.publish();
    }

    fn reset_all(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().session.reset_all();
        self.publish();
    }

    fn matches(&self, action: &QString, key: i32, modifiers: i32) -> bool {
        self.rust()
            .session
            .matches(&action.to_string(), key, modifiers)
    }

    /// Sends the new table, saved form and undo state to QML, each only when it changed.
    fn publish(self: Pin<&mut Self>) {
        let state = self.rust().session.state();
        self.apply_state(state);
    }
}

impl qobject::KeymapEngine {
    fn apply_state(mut self: Pin<&mut Self>, state: KeymapState) {
        if state.can_undo != self.rust().can_undo {
            self.as_mut().rust_mut().can_undo = state.can_undo;
            self.as_mut().can_undo_changed();
        }
        let table = QString::from(&state.table);
        if table != self.rust().table {
            self.as_mut().rust_mut().table = table;
            self.as_mut().table_changed();
        }
        let saved = QString::from(&state.saved);
        if saved != self.rust().saved {
            self.as_mut().rust_mut().saved = saved;
            self.as_mut().saved_changed();
        }
        let saved_preset = QString::from(&state.saved_preset);
        if saved_preset != self.rust().saved_preset {
            self.as_mut().rust_mut().saved_preset = saved_preset;
            self.as_mut().saved_preset_changed();
        }
    }
}
