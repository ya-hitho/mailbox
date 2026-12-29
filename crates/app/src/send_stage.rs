//! `SendStageCore`: the QML adapter for `mailbox_app_core::send_stage`.
//!
//! The send stage's play state and decision rules live in `app-core`. This bridge converts JSON
//! and strings. `SendStage.qml` keeps the item tree, geometry mapping, animations, stills, shell
//! and scrim objects, timers, QML item/play parts and localized text.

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
        type SendStageCore = super::SendStageCoreRust;

        #[qinvokable]
        fn sync(self: Pin<&mut SendStageCore>, records_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "cardPath"]
        fn card_path(
            &self,
            record_json: &QString,
            thread: f64,
            reader_shows: bool,
            window_visible: bool,
        ) -> bool;

        #[qinvokable]
        fn news(&self, target: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "pillStepFor"]
        fn pill_step_for(&self, target: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "wakePlan"]
        fn wake_plan(
            &self,
            wake_running: bool,
            wake_due: f64,
            at: f64,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn countdown(&self, slots_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "scrollFinish"]
        fn scroll_finish(&self, steps_json: &QString) -> bool;

        #[qinvokable]
        fn play(self: Pin<&mut SendStageCore>, key: f64) -> QString;

        #[qinvokable]
        #[cxx_name = "shownOf"]
        fn shown_of(&self, key: f64, record_shown: &QString) -> QString;

        #[qinvokable]
        fn mark(self: Pin<&mut SendStageCore>, key: f64, shown: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "clearShownIf"]
        fn clear_shown_if(
            self: Pin<&mut SendStageCore>,
            key: f64,
            shown: &QString,
        ) -> QString;

        #[qinvokable]
        fn present(&self, record_json: &QString, how: &QString) -> QString;

        #[qinvokable]
        fn launched(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        fn advance(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn jump(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            shown: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn submitted(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn counting(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "afterLaunch"]
        fn after_launch(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            shown: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "pillStep"]
        fn pill_step(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            name: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn launch(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "launchPill"]
        fn launch_pill(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "directRise"]
        fn direct_rise(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "cardAdded"]
        fn card_added(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn fold(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            sending: bool,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn folded(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            sending: bool,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "foldGo"]
        fn fold_go(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn archive(&self, record_json: &QString, ctx_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "pillEnd"]
        fn pill_end(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "windowPill"]
        fn window_pill(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "undoPress"]
        fn undo_press(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn reverse(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        fn unfold(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "unfoldGoStart"]
        fn unfold_go_start(&self, record_json: &QString, ctx_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "unfoldGoPlan"]
        fn unfold_go_plan(
            self: Pin<&mut SendStageCore>,
            key: f64,
            record_json: &QString,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "endStep"]
        fn end_step(self: Pin<&mut SendStageCore>, key: f64) -> QString;

        #[qinvokable]
        #[cxx_name = "beginPart"]
        fn begin_part(
            self: Pin<&mut SendStageCore>,
            key: f64,
            name: &QString,
            target: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "restoreNow"]
        fn restore_now(
            self: Pin<&mut SendStageCore>,
            record_json: &QString,
            host_present: bool,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "partLanded"]
        fn part_landed(
            self: Pin<&mut SendStageCore>,
            key: &QString,
            name: &QString,
            record_json: &QString,
        ) -> QString;

        #[qinvokable]
        fn entered(self: Pin<&mut SendStageCore>, record_json: &QString) -> QString;

        #[qinvokable]
        fn revision(
            self: Pin<&mut SendStageCore>,
            records_json: &QString,
            pane_at_y_end: bool,
        ) -> QString;

        #[qinvokable]
        fn restored(
            self: Pin<&mut SendStageCore>,
            candidates_json: &QString,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        fn finish(
            self: Pin<&mut SendStageCore>,
            has_carried: bool,
            carried_key: f64,
        ) -> QString;
    }
}

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::send_stage::Stage;
use serde_json::Value;

#[derive(Default)]
pub struct SendStageCoreRust {
    stage: Stage,
}

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn json_text(value: Value) -> QString {
    text(serde_json::to_string(&value).unwrap_or_else(|_| "null".into()))
}

impl qobject::SendStageCore {
    fn sync(self: std::pin::Pin<&mut Self>, records_json: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.sync(&records_json.to_string()))
    }

    fn card_path(
        &self,
        record_json: &QString,
        thread: f64,
        reader_shows: bool,
        window_visible: bool,
    ) -> bool {
        mailbox_app_core::send_stage::card_path_bridge(
            &record_json.to_string(),
            thread,
            reader_shows,
            window_visible,
        )
    }

    fn news(&self, target: &QString) -> bool {
        mailbox_app_core::send_stage::news(&target.to_string())
    }

    fn pill_step_for(&self, target: &QString) -> QString {
        text(
            mailbox_app_core::send_stage::pill_step_for(&target.to_string()).to_owned(),
        )
    }

    fn wake_plan(
        &self,
        wake_running: bool,
        wake_due: f64,
        at: f64,
        now: f64,
    ) -> QString {
        let plan = mailbox_app_core::send_stage::wake_plan(wake_running, wake_due, at, now);
        json_text(plan)
    }

    fn countdown(&self, slots_json: &QString) -> QString {
        let slots = serde_json::from_str::<Value>(&slots_json.to_string()).unwrap_or(Value::Null);
        let array = slots.as_array().cloned().unwrap_or_default();
        let plan = mailbox_app_core::send_stage::countdown_plan(&array);
        json_text(plan)
    }

    fn scroll_finish(&self, steps_json: &QString) -> bool {
        let steps = serde_json::from_str::<Value>(&steps_json.to_string()).unwrap_or(Value::Null);
        let array = steps.as_array().cloned().unwrap_or_default();
        mailbox_app_core::send_stage::scroll_finish(&array)
    }

    fn play(self: std::pin::Pin<&mut Self>, key: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.ensure_play(key))
    }

    fn shown_of(&self, key: f64, record_shown: &QString) -> QString {
        self.rust()
            .stage
            .shown_of_bridge(key, &record_shown.to_string())
            .into()
    }

    fn mark(self: std::pin::Pin<&mut Self>, key: f64, shown: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.mark(key, &shown.to_string()))
    }

    fn clear_shown_if(
        self: std::pin::Pin<&mut Self>,
        key: f64,
        shown: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.clear_shown_if(key, &shown.to_string()))
    }

    fn present(&self, record_json: &QString, how: &QString) -> QString {
        let value = self
            .rust()
            .stage
            .present(&record_json.to_string(), &how.to_string());
        json_text(value)
    }

    fn launched(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.stage
                .launched(&record_json.to_string(), &ctx_json.to_string()),
        )
    }

    fn advance(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.stage
                .advance(&record_json.to_string(), &ctx_json.to_string()),
        )
    }

    fn jump(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        shown: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.jump(
            &record_json.to_string(),
            &target.to_string(),
            &shown.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn submitted(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.submitted(
            &record_json.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn counting(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.counting(
            &record_json.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn after_launch(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        shown: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.after_launch(
            &record_json.to_string(),
            &target.to_string(),
            &shown.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn pill_step(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        name: &QString,
        target: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.pill_step(
            &record_json.to_string(),
            &name.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn launch(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.launch(
            &record_json.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn launch_pill(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.launch_pill(
            &record_json.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn direct_rise(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.direct_rise(
            &record_json.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn card_added(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.card_added(
            &record_json.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn fold(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        sending: bool,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.fold(
            &record_json.to_string(),
            sending,
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn folded(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        sending: bool,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.folded(
            &record_json.to_string(),
            sending,
            &ctx_json.to_string(),
        ))
    }

    fn fold_go(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.stage
                .fold_go(&record_json.to_string(), &ctx_json.to_string()),
        )
    }

    fn archive(&self, record_json: &QString, ctx_json: &QString) -> QString {
        let value = self
            .rust()
            .stage
            .archive(&record_json.to_string(), &ctx_json.to_string());
        json_text(value)
    }

    fn pill_end(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.pill_end_plan(
            &record_json.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn window_pill(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        target: &QString,
        ctx_json: &QString,
        _now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.window_pill(
            &record_json.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn undo_press(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.undo_press(
            &record_json.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn reverse(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.stage
                .reverse(&record_json.to_string(), &ctx_json.to_string()),
        )
    }

    fn unfold(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.unfold(
            &record_json.to_string(),
            &ctx_json.to_string(),
            now as i64,
        ))
    }

    fn unfold_go_start(&self, record_json: &QString, ctx_json: &QString) -> QString {
        json_text(
            self.rust()
                .stage
                .unfold_go_start(&record_json.to_string(), &ctx_json.to_string()),
        )
    }

    fn unfold_go_plan(
        self: std::pin::Pin<&mut Self>,
        key: f64,
        record_json: &QString,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.unfold_go_plan(
            key,
            &record_json.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn end_step(self: std::pin::Pin<&mut Self>, key: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.end_step(key))
    }

    fn begin_part(
        self: std::pin::Pin<&mut Self>,
        key: f64,
        name: &QString,
        target: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.begin_part(key, &name.to_string(), &target.to_string()))
    }

    fn restore_now(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        host_present: bool,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.restore_now(
            &record_json.to_string(),
            host_present,
            &ctx_json.to_string(),
        ))
    }

    fn part_landed(
        self: std::pin::Pin<&mut Self>,
        key: &QString,
        name: &QString,
        record_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.part_landed(
            &key.to_string(),
            &name.to_string(),
            &record_json.to_string(),
        ))
    }

    fn entered(self: std::pin::Pin<&mut Self>, record_json: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.entered(&record_json.to_string()))
    }

    fn revision(
        self: std::pin::Pin<&mut Self>,
        records_json: &QString,
        pane_at_y_end: bool,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.stage
                .revision(&records_json.to_string(), pane_at_y_end),
        )
    }

    fn restored(
        self: std::pin::Pin<&mut Self>,
        candidates_json: &QString,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.restored(
            &candidates_json.to_string(),
            &ctx_json.to_string(),
        ))
    }

    fn finish(
        self: std::pin::Pin<&mut Self>,
        has_carried: bool,
        carried_key: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.stage.finish(has_carried, carried_key))
    }
}
