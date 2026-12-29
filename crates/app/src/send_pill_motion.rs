//! `SendPillMotionCore`: the QML adapter for `mailbox_app_core::send_pill_motion`.
//!
//! The pill motion state, hold timer decisions, timings, geometry windows and ordered effect ops
//! live in `app-core`. This bridge converts JSON and strings. `SendPillMotion.qml` keeps the item
//! tree, item geometry reads, animations and their targets, timers, QML item identity, `qsTr`
//! strings, signals and imperative flow/toast calls.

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
        type SendPillMotionCore = super::SendPillMotionCoreRust;

        #[qinvokable]
        fn finish(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString, now: f64) -> QString;

        #[qinvokable]
        #[cxx_name = "stopHold"]
        fn stop_hold(self: Pin<&mut SendPillMotionCore>) -> QString;

        #[qinvokable]
        fn begin(
            self: Pin<&mut SendPillMotionCore>,
            record_json: &QString,
            toast: &QString,
            name: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "sayContent"]
        fn say_content(
            self: Pin<&mut SendPillMotionCore>,
            content_json: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "enterContinue"]
        fn enter_continue(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "leaveContinue"]
        fn leave_continue(
            self: Pin<&mut SendPillMotionCore>,
            removed: bool,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "jumpPendingAfterShow"]
        fn jump_pending_after_show(
            self: Pin<&mut SendPillMotionCore>,
            record_json: &QString,
            toast: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "jumpKind"]
        fn jump_kind(&self, target: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "jumpNeedsRetext"]
        fn jump_needs_retext(
            &self,
            record_json: &QString,
            content_json: &QString,
            ctx_json: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "jumpSettle"]
        fn jump_settle(
            self: Pin<&mut SendPillMotionCore>,
            record_json: &QString,
            toast: &QString,
            target: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "jumpOther"]
        fn jump_other(
            self: Pin<&mut SendPillMotionCore>,
            record_json: &QString,
            toast: &QString,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        fn land(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString, now: f64) -> QString;

        #[qinvokable]
        fn gone(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString, now: f64) -> QString;

        #[qinvokable]
        fn swap(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString, now: f64) -> QString;

        #[qinvokable]
        #[cxx_name = "holdOver"]
        fn hold_over(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString, now: f64) -> QString;

        #[qinvokable]
        #[cxx_name = "heldPausedChanged"]
        fn held_paused_changed(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "heldVisibleChanged"]
        fn held_visible_changed(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "heldSlotOutboxChanged"]
        fn held_slot_outbox_changed(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "currentSlotOutboxChanged"]
        fn current_slot_outbox_changed(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "currentToastVisibleChanged"]
        fn current_toast_visible_changed(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "currentToastParentChanged"]
        fn current_toast_parent_changed(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "windowChanged"]
        fn window_changed(
            self: Pin<&mut SendPillMotionCore>,
            ctx_json: &QString,
            now: f64,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "litToastClosed"]
        fn lit_toast_closed(self: Pin<&mut SendPillMotionCore>, ctx_json: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "frameSwapped"]
        fn frame_swapped(self: Pin<&mut SendPillMotionCore>) -> QString;

        #[qinvokable]
        #[cxx_name = "deferredRelease"]
        fn deferred_release(self: Pin<&mut SendPillMotionCore>) -> QString;

        #[qinvokable]
        #[cxx_name = "deferredEnd"]
        fn deferred_end(self: Pin<&mut SendPillMotionCore>) -> QString;

        #[qinvokable]
        #[cxx_name = "liveTokens"]
        fn live_tokens(&self) -> QString;

        #[qinvokable]
        #[cxx_name = "sentLife"]
        fn sent_life(&self, window_mode: bool) -> f64;

        #[qinvokable]
        #[cxx_name = "queuedLife"]
        fn queued_life(&self) -> f64;

        #[qinvokable]
        #[cxx_name = "springD"]
        fn spring_d(&self, response: f64, damping: f64, duration: f64, share: f64) -> f64;
    }
}

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::send_pill_motion::PillMotion;
use serde_json::Value;

#[derive(Default)]
pub struct SendPillMotionCoreRust {
    pill: PillMotion,
}

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn json_text(value: Value) -> QString {
    text(serde_json::to_string(&value).unwrap_or_else(|_| "null".into()))
}

impl qobject::SendPillMotionCore {
    fn finish(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.finish(&ctx_json.to_string(), now))
    }

    fn stop_hold(self: std::pin::Pin<&mut Self>) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.stop_hold())
    }

    fn begin(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        toast: &QString,
        name: &QString,
        target: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.begin(
            &record_json.to_string(),
            &toast.to_string(),
            &name.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
            now,
        ))
    }

    fn say_content(
        self: std::pin::Pin<&mut Self>,
        content_json: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.pill
                .say_content(&content_json.to_string(), &ctx_json.to_string(), now),
        )
    }

    fn enter_continue(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.enter_continue(&ctx_json.to_string(), now))
    }

    fn leave_continue(
        self: std::pin::Pin<&mut Self>,
        removed: bool,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.pill
                .leave_continue(removed, &ctx_json.to_string(), now),
        )
    }

    fn jump_pending_after_show(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        toast: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.jump_pending_after_show(
            &record_json.to_string(),
            &toast.to_string(),
            &ctx_json.to_string(),
            now,
        ))
    }

    fn jump_kind(&self, target: &QString) -> QString {
        text(mailbox_app_core::send_pill_motion::jump_kind(&target.to_string()).to_owned())
    }

    fn jump_needs_retext(
        &self,
        record_json: &QString,
        content_json: &QString,
        ctx_json: &QString,
    ) -> bool {
        self.rust().pill.jump_needs_retext(
            &record_json.to_string(),
            &content_json.to_string(),
            &ctx_json.to_string(),
        )
    }

    fn jump_settle(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        toast: &QString,
        target: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.jump_settle(
            &record_json.to_string(),
            &toast.to_string(),
            &target.to_string(),
            &ctx_json.to_string(),
            now,
        ))
    }

    fn jump_other(
        self: std::pin::Pin<&mut Self>,
        record_json: &QString,
        toast: &QString,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.jump_other(
            &record_json.to_string(),
            &toast.to_string(),
            &ctx_json.to_string(),
            now,
        ))
    }

    fn land(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.land(&ctx_json.to_string(), now))
    }

    fn gone(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.gone(&ctx_json.to_string(), now))
    }

    fn swap(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.swap(&ctx_json.to_string(), now))
    }

    fn hold_over(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.hold_over(&ctx_json.to_string(), now))
    }

    fn held_paused_changed(
        self: std::pin::Pin<&mut Self>,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.held_paused_changed(&ctx_json.to_string(), now))
    }

    fn held_visible_changed(self: std::pin::Pin<&mut Self>, ctx_json: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.held_visible_changed(&ctx_json.to_string()))
    }

    fn held_slot_outbox_changed(self: std::pin::Pin<&mut Self>, ctx_json: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.held_slot_outbox_changed(&ctx_json.to_string()))
    }

    fn current_slot_outbox_changed(self: std::pin::Pin<&mut Self>, ctx_json: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.current_slot_outbox_changed(&ctx_json.to_string()))
    }

    fn current_toast_visible_changed(
        self: std::pin::Pin<&mut Self>,
        ctx_json: &QString,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.pill
                .current_toast_visible_changed(&ctx_json.to_string()),
        )
    }

    fn current_toast_parent_changed(
        self: std::pin::Pin<&mut Self>,
        ctx_json: &QString,
        now: f64,
    ) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(
            rust.pill
                .current_toast_parent_changed(&ctx_json.to_string(), now),
        )
    }

    fn window_changed(self: std::pin::Pin<&mut Self>, ctx_json: &QString, now: f64) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.window_changed(&ctx_json.to_string(), now))
    }

    fn lit_toast_closed(self: std::pin::Pin<&mut Self>, ctx_json: &QString) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.lit_toast_closed(&ctx_json.to_string()))
    }

    fn frame_swapped(self: std::pin::Pin<&mut Self>) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.frame_swapped())
    }

    fn deferred_release(self: std::pin::Pin<&mut Self>) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.deferred_release())
    }

    fn deferred_end(self: std::pin::Pin<&mut Self>) -> QString {
        let mut core = self;
        let mut rust = core.as_mut().rust_mut();
        json_text(rust.pill.deferred_end())
    }

    fn live_tokens(&self) -> QString {
        json_text(self.rust().pill.live_tokens())
    }

    fn sent_life(&self, window_mode: bool) -> f64 {
        mailbox_app_core::send_pill_motion::sent_life(window_mode)
    }

    fn queued_life(&self) -> f64 {
        mailbox_app_core::send_pill_motion::queued_life()
    }

    fn spring_d(&self, response: f64, damping: f64, duration: f64, share: f64) -> f64 {
        mailbox_app_core::send_pill_motion::spring_at(response, damping, duration, share)
    }
}
