//! `MessageStackCore`: the QML adapter for `mailbox_app_core::message_stack`.
//!
//! The rules and state transitions live in `app-core`. QML keeps the item tree, animations,
//! timers, focus calls, geometry mapping, QML object identity, localized strings and the
//! imperative QML object mutations. JSON descriptors cross this bridge.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type MessageStackCore = super::MessageStackCoreRust;

        #[qinvokable]
        #[cxx_name = "outgoingCardIndex"]
        fn outgoing_card_index(&self, outboxes_json: &QString, outbox: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "outgoingOfIndex"]
        fn outgoing_of_index(&self, cards_json: &QString, id: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "outgoingMessageField"]
        fn outgoing_message_field(
            &self,
            id: f64,
            card_message_id: f64,
            has_copy: bool,
        ) -> QString;
        #[qinvokable]
        fn relays(&self, messages_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "photoEmail"]
        fn photo_email(&self, email: &QString, is_relay: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "withOutgoing"]
        fn with_outgoing(
            &self,
            stacked_json: &QString,
            outgoing_json: &QString,
            dates_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "stackItems"]
        fn stack_items(
            &self,
            messages_json: &QString,
            has_history: bool,
            plan_items_json: &QString,
            outgoing_json: &QString,
            dates_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "rebuildOps"]
        fn rebuild_ops(
            &self,
            card_keys_json: &QString,
            items_json: &QString,
            first_frame_cards: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "olderCardsPlan"]
        fn older_cards_plan(&self, first_card: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "newestMessageIndex"]
        fn newest_message_index(&self, kinds_json: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "keyTarget"]
        fn key_target(
            &self,
            focus_json: &QString,
            last_message_id: f64,
            newest_json: &QString,
            cards_json: &QString,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "contextId"]
        fn context_id(
            &self,
            focus_json: &QString,
            message_ids_json: &QString,
            open_json: &QString,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "detailsVisible"]
        fn details_visible(
            &self,
            id: f64,
            expanded_json: &QString,
            has_by_id: bool,
            outgoing_shown: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "toggleDetailsPlan"]
        fn toggle_details_plan(
            &self,
            has_by_id: bool,
            has_outgoing: bool,
            open: bool,
            visible: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "forwardBlocked"]
        fn forward_blocked(&self, offline: bool, loading: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "caretScroll"]
        fn caret_scroll(
            &self,
            active_focus: bool,
            reveal_running: bool,
            follow_running: bool,
            line_y: f64,
            line_height: f64,
            content_y: f64,
            viewport_height: f64,
            origin_y: f64,
            foot_height: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "replyRevealTarget"]
        fn reply_reveal_target(&self, input_json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "revealMode"]
        fn reveal_mode(&self, target: f64, instant_motion: bool, motion_scale: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "shouldExpandReply"]
        fn should_expand_reply(&self, reply_message: f64, has_outgoing: bool, open: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "bodyState"]
        fn body_state(&self, loading: bool, offline: bool, failed_kind: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "imagesAllowed"]
        fn images_allowed(
            &self,
            block_remote: bool,
            load_once: bool,
            sender: &QString,
            images_from_json: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "imagesBlocked"]
        fn images_blocked(
            &self,
            has_message: bool,
            html: bool,
            remote_content: bool,
            images: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "nearestZoom"]
        fn nearest_zoom(&self, zoom: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "stepZoom"]
        fn step_zoom(&self, text_zoom: f64, steps: i32) -> f64;
        #[qinvokable]
        #[cxx_name = "themedFor"]
        fn themed_for(&self, id: f64, overrides_json: &QString, match_html: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "toggleMailColors"]
        fn toggle_mail_colors(&self, overrides_json: &QString, id: f64, match_html: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "linkRoute"]
        fn link_route(&self, url: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "allowImagesFrom"]
        fn allow_images_from(&self, images_from_json: &QString, who: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "peopleRow"]
        fn people_row(&self, addresses_json: &QString, expanded: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "accountLine"]
        fn account_line(&self, account_name: &QString, folders_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "bodyClosed"]
        fn body_closed(
            &self,
            kept_json: &QString,
            id: f64,
            closed: bool,
            prepared_json: &QString,
            kept_count: i32,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "trimPrepared"]
        fn trim_prepared(&self, prepared_json: &QString, prepared_pages: f64) -> QString;
        #[qinvokable]
        #[cxx_name = "prepareBodyPlan"]
        fn prepare_body_plan(
            &self,
            cards_json: &QString,
            prepared_json: &QString,
            id: f64,
            prepared_pages: f64,
            open: bool,
            kept_json: &QString,
            moving: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "prepareLikelyId"]
        fn prepare_likely_id(
            &self,
            message_ids_json: &QString,
            plan_unread_json: &QString,
            open_json: &QString,
        ) -> f64;
        #[qinvokable]
        #[cxx_name = "takePage"]
        fn take_page(
            &self,
            message: f64,
            document: &QString,
            has_pending: bool,
            pending_html: &QString,
            shelf_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "givePagePlan"]
        fn give_page_plan(
            &self,
            message: f64,
            failed: bool,
            prepared: bool,
            prepared_pages: f64,
            kept_pages: f64,
            pinned_message: f64,
            existing_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "prepareThreadPlan"]
        fn prepare_thread_plan(
            &self,
            newest_json: &QString,
            prepared_pages: f64,
            page_width: f64,
            inset: f64,
            block_remote: bool,
            look: &QString,
            overrides_json: &QString,
            match_html: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "preparePendingPlan"]
        fn prepare_pending_plan(
            &self,
            view_json: &QString,
            has_reader: bool,
            pending_ids_json: &QString,
            block_remote: bool,
            images_from_json: &QString,
            inset: f64,
            look: &QString,
            overrides_json: &QString,
            match_html: bool,
            page_width: f64,
            stack_width: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "requestMatches"]
        fn request_matches(
            &self,
            request_json: &QString,
            images: bool,
            look: &QString,
            themed: bool,
            document: &QString,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "shelvePlan"]
        fn shelve_plan(
            &self,
            request_json: &QString,
            document: &QString,
            page_width: f64,
            inset: f64,
            shelf_json: &QString,
            live_ids_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "keepPendingAllowed"]
        fn keep_pending_allowed(&self, page_failed: bool, record_exists: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "previewEligible"]
        fn preview_eligible(
            &self,
            has_record: bool,
            mode: &QString,
            is_reply: bool,
            answer_view: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "newestPageMessage"]
        fn newest_page_message(&self, json: &QString) -> f64;
        #[qinvokable]
        #[cxx_name = "foldShownFromHistory"]
        fn fold_shown_from_history(&self, ids_json: &QString, unfolded_json: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "foldDescription"]
        fn fold_description(
            &self,
            ids_json: &QString,
            hidden: f64,
            meta_json: &QString,
            relays_json: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "foldUnfoldPlan"]
        fn fold_unfold_plan(&self, hidden: f64, all: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "foldScrollBy"]
        fn fold_scroll_by(
            &self,
            top: f64,
            view_height: f64,
            fold_height: f64,
            last: bool,
            row_height: f64,
        ) -> f64;

        #[qinvokable]
        #[cxx_name = "bodyRequestPlan"]
        fn body_request_plan(&self, input_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "retainFailedBodies"]
        fn retain_failed_bodies(&self, failed_json: &QString, loading_json: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "retryBody"]
        fn retry_body(
            &self,
            failed_json: &QString,
            id: f64,
            has_reader: bool,
            loading: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "bodiesUnavailable"]
        fn bodies_unavailable(
            &self,
            failed_json: &QString,
            waits_json: &QString,
            ids_json: &QString,
            loading_json: &QString,
            kind: &QString,
            retry_at: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "retryWhere"]
        fn retry_where(
            &self,
            failed_json: &QString,
            waits_json: &QString,
            mode: &QString,
            now_ms: f64,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "busyWaitPlan"]
        fn busy_wait_plan(
            &self,
            failed_json: &QString,
            waits_json: &QString,
            now_ms: f64,
        ) -> QString;
    }
}

use cxx_qt_lib::QString;
use mailbox_app_core::message_stack as rules;
use serde_json::{Value, json};

#[derive(Default)]
pub struct MessageStackCoreRust;

fn text(value: String) -> QString {
    QString::from(value.as_str())
}

fn json_text<T: serde::Serialize>(value: &T) -> QString {
    text(serde_json::to_string(value).unwrap_or_else(|_| "null".into()))
}

fn json_value(text: &QString) -> Value {
    rules::parse_json_value(&text.to_string())
}

fn array_from(text: &QString) -> Vec<Value> {
    rules::parse_array_json(&text.to_string())
}

fn numbers_from(text: &QString) -> Vec<i64> {
    rules::parse_number_array(&text.to_string())
}

fn strings_from(text: &QString) -> Vec<String> {
    rules::parse_text_array(&text.to_string())
}

fn id(value: f64) -> i64 {
    if value.is_finite() { value as i64 } else { -1 }
}

fn num(value: i64) -> f64 {
    value as f64
}

impl qobject::MessageStackCore {
    fn outgoing_card_index(&self, outboxes_json: &QString, outbox: f64) -> i32 {
        rules::outgoing_card_index(&array_from(outboxes_json), id(outbox)) as i32
    }

    fn outgoing_of_index(&self, cards_json: &QString, id_value: f64) -> i32 {
        rules::outgoing_of_index(&array_from(cards_json), id(id_value)) as i32
    }

    fn outgoing_message_field(
        &self,
        id_value: f64,
        card_message_id: f64,
        has_copy: bool,
    ) -> QString {
        text(
            rules::outgoing_message_field(id(id_value), id(card_message_id), has_copy).to_owned(),
        )
    }

    fn relays(&self, messages_json: &QString) -> QString {
        json_text(&rules::relays(&array_from(messages_json)))
    }

    fn photo_email(&self, email: &QString, is_relay: bool) -> QString {
        text(rules::photo_email(&email.to_string(), is_relay))
    }

    fn with_outgoing(
        &self,
        stacked_json: &QString,
        outgoing_json: &QString,
        dates_json: &QString,
    ) -> QString {
        let stacked = array_from(stacked_json);
        let outgoing = array_from(outgoing_json);
        let dates = json_value(dates_json);
        json_text(&rules::with_outgoing(&stacked, &outgoing, &dates))
    }

    fn stack_items(
        &self,
        messages_json: &QString,
        has_history: bool,
        plan_items_json: &QString,
        outgoing_json: &QString,
        dates_json: &QString,
    ) -> QString {
        let messages = array_from(messages_json);
        let outgoing = array_from(outgoing_json);
        let dates = json_value(dates_json);
        let plan = if has_history && !plan_items_json.to_string().is_empty() {
            Some(array_from(plan_items_json))
        } else {
            None
        };
        rules::stack_items(
            &messages,
            has_history,
            plan.as_deref(),
            &outgoing,
            &dates,
        )
        .map_or_else(QString::default, |items| json_text(&items))
    }

    fn rebuild_ops(
        &self,
        card_keys_json: &QString,
        items_json: &QString,
        first_frame_cards: i32,
    ) -> QString {
        let keys: Vec<String> = array_from(card_keys_json)
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        let items = array_from(items_json);
        json_text(&rules::rebuild_ops(
            &keys,
            &items,
            first_frame_cards.max(0) as usize,
        ))
    }

    fn older_cards_plan(&self, first_card: i32) -> QString {
        json_text(&rules::older_cards_plan(first_card.max(0) as usize))
    }

    fn newest_message_index(&self, kinds_json: &QString) -> i32 {
        let kinds_owned: Vec<String> = array_from(kinds_json)
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        let kinds: Vec<&str> = kinds_owned.iter().map(String::as_str).collect();
        rules::newest_message_index(&kinds) as i32
    }

    fn key_target(
        &self,
        focus_json: &QString,
        last_message_id: f64,
        newest_json: &QString,
        cards_json: &QString,
    ) -> f64 {
        let focus = array_from(focus_json);
        let cards = array_from(cards_json);
        let newest_text = newest_json.to_string();
        let newest = if newest_text.is_empty() || newest_text == "null" {
            None
        } else {
            Some(rules::parse_json_value(&newest_text))
        };
        num(rules::key_target(
            &focus,
            id(last_message_id),
            newest.as_ref(),
            &cards,
        ))
    }

    fn context_id(&self, focus_json: &QString, message_ids_json: &QString, open_json: &QString) -> f64 {
        let focus = array_from(focus_json);
        let message_ids = numbers_from(message_ids_json);
        let open = json_value(open_json);
        num(rules::context_id(&focus, &message_ids, &open))
    }

    fn details_visible(
        &self,
        id_value: f64,
        expanded_json: &QString,
        has_by_id: bool,
        outgoing_shown: bool,
    ) -> bool {
        rules::details_visible(
            id(id_value),
            &json_value(expanded_json),
            has_by_id,
            outgoing_shown,
        )
    }

    fn toggle_details_plan(
        &self,
        has_by_id: bool,
        has_outgoing: bool,
        open: bool,
        visible: bool,
    ) -> QString {
        json_text(&rules::toggle_details_plan(
            has_by_id,
            has_outgoing,
            open,
            visible,
        ))
    }

    fn forward_blocked(&self, offline: bool, loading: bool) -> bool {
        rules::forward_blocked(offline, loading)
    }

    #[allow(clippy::too_many_arguments)]
    fn caret_scroll(
        &self,
        active_focus: bool,
        reveal_running: bool,
        follow_running: bool,
        line_y: f64,
        line_height: f64,
        content_y: f64,
        viewport_height: f64,
        origin_y: f64,
        foot_height: f64,
    ) -> QString {
        rules::caret_scroll(
            active_focus,
            reveal_running,
            follow_running,
            line_y,
            line_height,
            content_y,
            viewport_height,
            origin_y,
            foot_height,
        )
        .map_or_else(QString::default, |value| text(value.to_string()))
    }

    fn reply_reveal_target(&self, input_json: &QString) -> f64 {
        rules::reply_reveal_target(&json_value(input_json))
    }

    fn reveal_mode(&self, target: f64, instant_motion: bool, motion_scale: f64) -> QString {
        text(rules::reveal_mode(target, instant_motion, motion_scale).to_owned())
    }

    fn should_expand_reply(&self, reply_message: f64, has_outgoing: bool, open: bool) -> bool {
        rules::should_expand_reply(id(reply_message), has_outgoing, open)
    }

    fn body_state(&self, loading: bool, offline: bool, failed_kind: &QString) -> QString {
        text(rules::body_state(loading, offline, &failed_kind.to_string()))
    }

    fn images_allowed(
        &self,
        block_remote: bool,
        load_once: bool,
        sender: &QString,
        images_from_json: &QString,
    ) -> bool {
        rules::images_allowed(
            block_remote,
            load_once,
            &sender.to_string(),
            &strings_from(images_from_json),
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

    fn nearest_zoom(&self, zoom: f64) -> f64 {
        rules::nearest_zoom(zoom)
    }

    fn step_zoom(&self, text_zoom: f64, steps: i32) -> f64 {
        rules::step_zoom(text_zoom, steps)
    }

    fn themed_for(&self, id_value: f64, overrides_json: &QString, match_html: bool) -> bool {
        rules::themed_for(id(id_value), &json_value(overrides_json), match_html)
    }

    fn toggle_mail_colors(
        &self,
        overrides_json: &QString,
        id_value: f64,
        match_html: bool,
    ) -> QString {
        json_text(&rules::toggle_mail_colors(
            &json_value(overrides_json),
            id(id_value),
            match_html,
        ))
    }

    fn link_route(&self, url: &QString) -> QString {
        text(rules::link_route(&url.to_string()).to_owned())
    }

    fn allow_images_from(&self, images_from_json: &QString, who: &QString) -> QString {
        rules::allow_images_from(&strings_from(images_from_json), &who.to_string())
            .map_or_else(QString::default, |list| json_text(&list))
    }

    fn people_row(&self, addresses_json: &QString, expanded: bool) -> QString {
        json_text(&rules::people_row(&array_from(addresses_json), expanded))
    }

    fn account_line(&self, account_name: &QString, folders_json: &QString) -> QString {
        text(rules::account_line(
            &account_name.to_string(),
            &array_from(folders_json),
        ))
    }

    fn body_closed(
        &self,
        kept_json: &QString,
        id_value: f64,
        closed: bool,
        prepared_json: &QString,
        kept_count: i32,
    ) -> QString {
        let (kept, prepared) = rules::kept_body_closed(
            &numbers_from(kept_json),
            id(id_value),
            closed,
            &numbers_from(prepared_json),
            kept_count.max(0) as usize,
        );
        json_text(&json!({"keptBodies": kept, "preparedBodies": prepared}))
    }

    fn trim_prepared(&self, prepared_json: &QString, prepared_pages: f64) -> QString {
        json_text(&rules::trim_prepared(
            &numbers_from(prepared_json),
            id(prepared_pages),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_body_plan(
        &self,
        cards_json: &QString,
        prepared_json: &QString,
        id_value: f64,
        prepared_pages: f64,
        open: bool,
        kept_json: &QString,
        moving: bool,
    ) -> QString {
        rules::prepare_body_plan(
            &array_from(cards_json),
            &numbers_from(prepared_json),
            id(id_value),
            id(prepared_pages),
            open,
            &numbers_from(kept_json),
            moving,
        )
        .map_or_else(QString::default, |prepared| json_text(&prepared))
    }

    fn prepare_likely_id(
        &self,
        message_ids_json: &QString,
        plan_unread_json: &QString,
        open_json: &QString,
    ) -> f64 {
        num(rules::prepare_likely_id(
            &numbers_from(message_ids_json),
            &numbers_from(plan_unread_json),
            &json_value(open_json),
        ))
    }

    fn take_page(
        &self,
        message: f64,
        document: &QString,
        has_pending: bool,
        pending_html: &QString,
        shelf_json: &QString,
    ) -> QString {
        json_text(&rules::take_page_plan(
            id(message),
            &document.to_string(),
            has_pending,
            &pending_html.to_string(),
            &array_from(shelf_json),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn give_page_plan(
        &self,
        message: f64,
        failed: bool,
        prepared: bool,
        prepared_pages: f64,
        kept_pages: f64,
        pinned_message: f64,
        existing_json: &QString,
    ) -> QString {
        json_text(&rules::give_page_plan(
            id(message),
            failed,
            prepared,
            id(prepared_pages),
            id(kept_pages),
            id(pinned_message),
            &array_from(existing_json),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_thread_plan(
        &self,
        newest_json: &QString,
        prepared_pages: f64,
        page_width: f64,
        inset: f64,
        block_remote: bool,
        look: &QString,
        overrides_json: &QString,
        match_html: bool,
    ) -> QString {
        rules::prepare_thread_plan(
            &newest_json.to_string(),
            id(prepared_pages),
            page_width,
            inset,
            block_remote,
            &look.to_string(),
            &json_value(overrides_json),
            match_html,
        )
        .map_or_else(QString::default, |plan| json_text(&plan))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_pending_plan(
        &self,
        view_json: &QString,
        has_reader: bool,
        pending_ids_json: &QString,
        block_remote: bool,
        images_from_json: &QString,
        inset: f64,
        look: &QString,
        overrides_json: &QString,
        match_html: bool,
        page_width: f64,
        stack_width: f64,
    ) -> QString {
        rules::prepare_pending_plan(
            &json_value(view_json),
            has_reader,
            &numbers_from(pending_ids_json),
            block_remote,
            &strings_from(images_from_json),
            inset,
            &look.to_string(),
            &json_value(overrides_json),
            match_html,
            page_width,
            stack_width,
        )
        .map_or_else(QString::default, |plan| json_text(&plan))
    }

    fn request_matches(
        &self,
        request_json: &QString,
        images: bool,
        look: &QString,
        themed: bool,
        document: &QString,
    ) -> bool {
        rules::request_matches(
            &json_value(request_json),
            images,
            &look.to_string(),
            themed,
            &document.to_string(),
        )
    }

    fn shelve_plan(
        &self,
        request_json: &QString,
        document: &QString,
        page_width: f64,
        inset: f64,
        shelf_json: &QString,
        live_ids_json: &QString,
    ) -> QString {
        rules::shelve_plan(
            &json_value(request_json),
            &document.to_string(),
            page_width,
            inset,
            &array_from(shelf_json),
            &numbers_from(live_ids_json),
        )
        .map_or_else(QString::default, |plan| json_text(&plan))
    }

    fn keep_pending_allowed(&self, page_failed: bool, record_exists: bool) -> bool {
        rules::keep_pending_allowed(page_failed, record_exists)
    }

    fn preview_eligible(
        &self,
        has_record: bool,
        mode: &QString,
        is_reply: bool,
        answer_view: bool,
    ) -> bool {
        rules::preview_eligible(has_record, &mode.to_string(), is_reply, answer_view)
    }

    fn newest_page_message(&self, json: &QString) -> f64 {
        num(rules::newest_page_message(&json.to_string()))
    }

    fn fold_shown_from_history(&self, ids_json: &QString, unfolded_json: &QString) -> i32 {
        rules::fold_shown_from_history(&array_from(ids_json), &json_value(unfolded_json)) as i32
    }

    fn fold_description(
        &self,
        ids_json: &QString,
        hidden: f64,
        meta_json: &QString,
        relays_json: &QString,
    ) -> QString {
        let hidden = if hidden.is_finite() && hidden > 0.0 {
            hidden as usize
        } else {
            0
        };
        rules::fold_description(
            &numbers_from(ids_json),
            hidden,
            &array_from(meta_json),
            &strings_from(relays_json),
        )
        .map_or_else(QString::default, |description| json_text(&description))
    }

    fn fold_unfold_plan(&self, hidden: f64, all: bool) -> QString {
        let hidden = if hidden.is_finite() && hidden > 0.0 {
            hidden as usize
        } else {
            0
        };
        rules::fold_unfold_plan(hidden, all)
            .map_or_else(QString::default, |plan| json_text(&plan))
    }

    fn fold_scroll_by(
        &self,
        top: f64,
        view_height: f64,
        fold_height: f64,
        last: bool,
        row_height: f64,
    ) -> f64 {
        rules::fold_scroll_by(top, view_height, fold_height, last, row_height)
    }

    fn body_request_plan(&self, input_json: &QString) -> QString {
        json_text(&rules::body_request_plan(&json_value(input_json)))
    }

    fn retain_failed_bodies(&self, failed_json: &QString, loading_json: &QString) -> QString {
        let (failed, changed) =
            rules::retain_failed_bodies(&json_value(failed_json), &numbers_from(loading_json));
        json_text(&json!({"failed": failed, "changed": changed}))
    }

    fn retry_body(
        &self,
        failed_json: &QString,
        id_value: f64,
        has_reader: bool,
        loading: bool,
    ) -> QString {
        rules::retry_body(&json_value(failed_json), id(id_value), has_reader, loading)
            .map_or_else(QString::default, |failed| json_text(&failed))
    }

    fn bodies_unavailable(
        &self,
        failed_json: &QString,
        waits_json: &QString,
        ids_json: &QString,
        loading_json: &QString,
        kind: &QString,
        retry_at: f64,
    ) -> QString {
        let ids = array_from(ids_json);
        let (failed, waits) = rules::unavailable_update(
            &json_value(failed_json),
            &json_value(waits_json),
            &ids,
            &numbers_from(loading_json),
            &kind.to_string(),
            retry_at,
        );
        json_text(&json!({"failed": failed, "waits": waits}))
    }

    fn retry_where(
        &self,
        failed_json: &QString,
        waits_json: &QString,
        mode: &QString,
        now_ms: f64,
    ) -> QString {
        let (failed, changed) = rules::retry_where(
            &json_value(failed_json),
            &json_value(waits_json),
            &mode.to_string(),
            now_ms,
        );
        json_text(&json!({"failed": failed, "changed": changed}))
    }

    fn busy_wait_plan(&self, failed_json: &QString, waits_json: &QString, now_ms: f64) -> QString {
        json_text(&rules::busy_wait_plan(
            &json_value(failed_json),
            &json_value(waits_json),
            now_ms,
        ))
    }
}
