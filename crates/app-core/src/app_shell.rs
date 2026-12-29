//! Toolkit-free rules for `AppShell.qml`: layout classes, mailbox navigation and history plans,
//! selection/reader state decisions, search/list status selection, account marks, removal and
//! toolbar/outbox decisions.
//!
//! QML keeps the item tree, layouts, animations, timers, focus calls, localized strings, QML
//! object identity and imperative QML object mutations. Functions here take primitive values or
//! JSON text and return decisions or JSON descriptors.

use serde_json::{Map, Value, json};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".to_owned())
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

fn field_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    field(value, key).and_then(Value::as_str)
}

fn number_array(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_f64)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn js_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number
            .as_f64()
            .is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

fn js_number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

fn json_number(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        json!(number as i64)
    } else {
        serde_json::Number::from_f64(number)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn strict_eq(left: &Value, right: &Value) -> bool {
    match (left, right) {
        // JS `===`: numbers compare by value; strings, booleans and null by value.
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Null, Value::Null) => true,
        _ => false,
    }
}

fn strict_field(value: &Value, key: &str, expected: &Value) -> bool {
    field(value, key).is_some_and(|found| strict_eq(found, expected))
}

fn or_empty(value: Option<&Value>) -> Value {
    match value {
        None | Some(Value::Null) => Value::String(String::new()),
        Some(value) => value.clone(),
    }
}

fn response(pairs: Vec<(&str, Value)>) -> String {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(key.to_owned(), value);
    }
    to_json(Value::Object(map))
}

/// The width class of the shell (`expanded`, `medium`, `compact`).
pub fn width_class(frame_width: f64, expanded: f64, medium: f64) -> &'static str {
    if frame_width >= expanded {
        "expanded"
    } else if frame_width >= medium {
        "medium"
    } else {
        "compact"
    }
}

/// Whether a bottom reader pane has too little room beside the list's minimum rows.
pub fn too_low(
    reading_pane: &str,
    height: f64,
    density: &str,
    row_comfortable: f64,
    row_compact: f64,
) -> bool {
    let row = if density == "comfortable" {
        row_comfortable
    } else {
        row_compact
    };
    reading_pane == "bottom" && height < 240.0 + 120.0 + 4.0 * row
}

pub fn paged(compact: bool, full_view: bool, too_low: bool) -> bool {
    compact || full_view || too_low
}

pub fn full_view_available(compact: bool, too_low: bool) -> bool {
    !compact && !too_low
}

pub fn below(reading_pane: &str, paged: bool) -> bool {
    !paged && reading_pane == "bottom"
}

pub fn beside(reading_pane: &str, paged: bool) -> bool {
    !paged && reading_pane == "right"
}

pub fn list_at_corner(paged: bool, page: i32, below: bool, pane_open: bool) -> bool {
    if paged {
        page == 1
    } else {
        below || !pane_open
    }
}

pub fn docked(width_class: &str) -> bool {
    width_class == "expanded"
}

#[allow(clippy::too_many_arguments)]
pub fn tight(
    frame_width: f64,
    compact: bool,
    docked: bool,
    sidebar_expanded: bool,
    sidebar_width: f64,
    beside: bool,
    rail_width: f64,
    list_width_min: f64,
    reader_width_min: f64,
) -> bool {
    compact
        || frame_width
            < rail_width
                + if docked && sidebar_expanded {
                    sidebar_width
                } else {
                    0.0
                }
                + if beside { list_width_min } else { 0.0 }
                + reader_width_min
}

pub fn reader_minimum_width(
    beside: bool,
    tight: bool,
    reader_width_tight: f64,
    reader_width_min: f64,
) -> f64 {
    if !beside {
        0.0
    } else if tight {
        reader_width_tight
    } else {
        reader_width_min
    }
}

pub fn sidebar_chosen_width(width: f64, min: f64, max: f64) -> f64 {
    width.max(min).min(max)
}

pub fn sidebar_shown_width(
    chosen: f64,
    sidebar_width: f64,
    frame_width: f64,
    beside: bool,
    list_width_min: f64,
    reader_width_min: f64,
) -> f64 {
    chosen.min(sidebar_width.max(
        frame_width
            - if beside { list_width_min } else { 0.0 }
            - reader_width_min,
    ))
}

/// The page/overlay plan for a change of width class or reading pane layout.
#[allow(clippy::too_many_arguments)]
pub fn arrange_plan(
    compact: bool,
    overlay_opened: bool,
    paged: bool,
    navigation_has_page: bool,
    pane_open: bool,
    current_thread: f64,
    chosen_thread: f64,
    summary_wanted: bool,
    page: i32,
    last_mail_page: i32,
) -> String {
    let mut next_page = page;
    let mut set_has_page = Value::Null;
    let mut set_pane_open = Value::Null;
    let mut close_overlay = false;
    if compact && overlay_opened {
        next_page = 0;
        set_has_page = Value::Bool(true);
    } else if paged && !navigation_has_page {
        next_page = if pane_open
            && current_thread >= 0.0
            && chosen_thread == current_thread
            && !summary_wanted
        {
            2
        } else {
            1
        };
    } else if !paged && navigation_has_page && page == 2 {
        set_pane_open = Value::Bool(true);
    } else if !compact && page == 0 {
        next_page = last_mail_page;
    }
    if compact {
        close_overlay = true;
    }
    response(vec![
        ("page", json!(next_page)),
        ("hasPage", set_has_page),
        ("paneOpen", set_pane_open),
        ("closeOverlay", Value::Bool(close_overlay)),
    ])
}

pub fn choose_mail_action(
    calendar_pending: bool,
    compact: bool,
    page: i32,
    overlay_visible: bool,
) -> &'static str {
    if calendar_pending {
        "request"
    } else if compact && page == 0 {
        "showLastPage"
    } else if overlay_visible {
        "closeOverlay"
    } else {
        "none"
    }
}

pub fn restore_after_settings_allowed(mail_content_active: bool, visible: bool) -> bool {
    mail_content_active && visible
}

pub fn focus_page_target(page: i32, compact: bool, reader_paged: bool) -> &'static str {
    if page == 0 && compact {
        "sidebar"
    } else if reader_paged {
        "pane"
    } else {
        "list"
    }
}

pub fn focus_region_index(count: i32, here: i32, step: i32) -> i32 {
    if count <= 0 {
        return -1;
    }
    (here + step + count).rem_euclid(count)
}

/// The Esc key routing decision once mail content is active.
#[allow(clippy::too_many_arguments)]
pub fn escape_plan(
    mail_content_active: bool,
    compact: bool,
    page: i32,
    last_mail_page: i32,
    selecting: bool,
    summary_wanted: bool,
    reader_paged: bool,
) -> String {
    if !mail_content_active {
        return response(vec![("accept", Value::Bool(false))]);
    }
    if compact && page == 0 {
        return response(vec![
            ("accept", Value::Bool(true)),
            ("showPage", json!(last_mail_page)),
            ("setOpenedThread", Value::Null),
            ("clearChecked", Value::Bool(false)),
            ("focusList", Value::Bool(false)),
        ]);
    }
    if selecting && !summary_wanted {
        return response(vec![
            ("accept", Value::Bool(true)),
            ("showPage", if reader_paged { json!(1) } else { Value::Null }),
            ("setOpenedThread", json!(-1)),
            ("clearChecked", Value::Bool(false)),
            ("focusList", Value::Bool(true)),
        ]);
    }
    response(vec![
        ("accept", Value::Bool(true)),
        ("showPage", Value::Null),
        ("setOpenedThread", Value::Null),
        ("clearChecked", Value::Bool(true)),
        ("focusList", Value::Bool(true)),
    ])
}

pub fn toggle_pane_action(
    paged: bool,
    page: i32,
    pane_open: bool,
    has_thread: bool,
    has_outbox_message: bool,
) -> &'static str {
    if !paged {
        if pane_open { "closePane" } else { "openReader" }
    } else if page == 2 {
        "back"
    } else if page == 1 && (has_thread || has_outbox_message) {
        "openThread"
    } else {
        "none"
    }
}

#[allow(clippy::too_many_arguments)]
pub fn toggle_full_view_plan(
    full_view_available: bool,
    full_view: bool,
    page: i32,
    pane_open: bool,
    show_summary: bool,
    added_wanted: bool,
    has_thread_or_outbox: bool,
) -> String {
    if !full_view_available {
        return response(vec![
            ("allowed", Value::Bool(false)),
            ("exit", Value::Bool(false)),
            ("threadShows", Value::Bool(false)),
            ("page", json!(1)),
        ]);
    }
    if full_view {
        return response(vec![
            ("allowed", Value::Bool(true)),
            ("exit", Value::Bool(true)),
            ("threadShows", Value::Bool(page == 2)),
            ("page", json!(page)),
        ]);
    }
    let thread_shows =
        pane_open && !show_summary && !added_wanted && has_thread_or_outbox;
    response(vec![
        ("allowed", Value::Bool(true)),
        ("exit", Value::Bool(false)),
        ("threadShows", Value::Bool(thread_shows)),
        ("page", json!(if thread_shows { 2 } else { 1 })),
    ])
}

pub fn pane_item_kinds(
    compact: bool,
    full_view_available: bool,
    reading_pane: &str,
) -> String {
    if compact {
        return "[]".to_owned();
    }
    let mut kinds = vec!["togglePane"];
    if full_view_available {
        kinds.push("toggleFullView");
    }
    kinds.push(if reading_pane == "right" {
        "layoutBottom"
    } else {
        "layoutRight"
    });
    to_json(Value::Array(
        kinds.into_iter().map(|kind| json!(kind)).collect(),
    ))
}

pub fn mail_location_page(
    paged: bool,
    has_page: bool,
    page: i32,
    pane_open: bool,
    thread: f64,
    show_summary: bool,
) -> i32 {
    if paged || has_page {
        page
    } else if pane_open && thread >= 0.0 && !show_summary {
        2
    } else {
        1
    }
}

pub fn open_page_plan(
    thread: f64,
    previous_index_thread: f64,
    pending_thread: f64,
    paged: bool,
) -> String {
    if thread < 0.0 {
        return response(vec![("open", Value::Bool(false))]);
    }
    let previous = if pending_thread >= 0.0 {
        pending_thread
    } else {
        previous_index_thread
    };
    response(vec![
        ("open", Value::Bool(true)),
        ("previous", json_number(previous)),
        ("leave", Value::Bool(paged || previous != thread)),
    ])
}

#[allow(clippy::too_many_arguments)]
pub fn go_plan(
    account: f64,
    key: &str,
    folder_name: &str,
    scope: f64,
    mailbox: &str,
    folder: &str,
    query: bool,
    single_account: bool,
    first_account: f64,
    compact: bool,
    reader_paged: bool,
) -> String {
    let account = normalized_account(account, single_account, first_account);
    let same = scope == account && mailbox == key && folder == folder_name;
    response(vec![
        ("account", json_number(account)),
        ("same", Value::Bool(same)),
        ("scrollTop", Value::Bool(same && !query)),
        (
            "leaving",
            Value::Bool(
                compact || scope != account || mailbox != key || folder != folder_name || query,
            ),
        ),
        ("showListPage", Value::Bool(reader_paged)),
    ])
}

pub fn normalized_account(account: f64, single_account: bool, first_account: f64) -> f64 {
    if single_account && account < 0.0 {
        first_account
    } else {
        account
    }
}

pub fn mailbox_same(
    scope: f64,
    mailbox: &str,
    folder: &str,
    account: f64,
    key: &str,
    folder_name: &str,
) -> bool {
    scope == account && mailbox == key && folder == folder_name
}

pub fn last_mailbox_record(
    accounts_json: &str,
    account: f64,
    key: &str,
    folder: &str,
) -> String {
    let accounts = parse(accounts_json);
    let account_value = json_number(account);
    let owner = accounts
        .as_array()
        .and_then(|accounts| {
            accounts
                .iter()
                .find(|item| strict_field(item, "id", &account_value))
        });
    let address = or_empty(owner.and_then(|owner| field(owner, "address")));
    to_json(json!({
        "account": json_number(account),
        "address": address,
        "key": key,
        "folder": folder,
    }))
}

pub fn restore_mailbox_plan(
    remember: bool,
    chosen: bool,
    accounts_json: &str,
    saved_json: &str,
) -> String {
    let accounts = parse(accounts_json);
    let accounts = accounts.as_array().map(Vec::as_slice).unwrap_or(&[]);
    if !remember || chosen || accounts.is_empty() {
        return response(vec![("action", json!("none"))]);
    }
    let saved = parse(saved_json);
    let saved_key = match saved.as_object() {
        Some(_) => field_str(&saved, "key"),
        None => None,
    };
    let Some(saved_key) = saved_key else {
        return response(vec![("action", json!("chosen"))]);
    };
    let saved_account = field(&saved, "account");
    let saved_address = field(&saved, "address");
    let owner = accounts.iter().find(|account| {
        saved_account.is_some_and(|id| strict_field(account, "id", id))
            && saved_address.is_some_and(|address| strict_field(account, "address", address))
    });
    let saved_account_non_negative = saved_account
        .and_then(Value::as_f64)
        .is_some_and(|account| account >= 0.0);
    if saved_account_non_negative && owner.is_none() {
        return response(vec![
            ("action", json!("set")),
            ("account", json!(-1)),
            ("key", json!("inbox")),
            ("folder", json!("")),
            ("reveal", Value::Bool(false)),
        ]);
    }
    let owner_account = owner.and_then(|owner| field(owner, "id")).cloned();
    let available = owner.unwrap_or(&accounts[0]);
    let rows = field(available, "rows")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let saved_folder = field(&saved, "folder");
    let row_matches = rows.iter().any(|row| {
        field_str(row, "key") == Some(saved_key)
            && saved_folder.is_some_and(|folder| strict_field(row, "folder", folder))
    });
    let account_value = owner_account.unwrap_or(json!(-1));
    if row_matches {
        response(vec![
            ("action", json!("set")),
            ("account", account_value),
            ("key", json!(saved_key)),
            (
                "folder",
                saved_folder.cloned().unwrap_or_else(|| json!("")),
            ),
            ("reveal", Value::Bool(false)),
        ])
    } else {
        response(vec![
            ("action", json!("set")),
            ("account", account_value),
            ("key", json!("inbox")),
            ("folder", json!("")),
            ("reveal", Value::Bool(false)),
        ])
    }
}

pub fn folder_group_accounts(accounts_json: &str, scope: f64, single_account: bool) -> String {
    if scope >= 0.0 || single_account {
        return "[]".to_owned();
    }
    let accounts = parse(accounts_json);
    let accounts = accounts.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let matching: Vec<&Value> = accounts
        .iter()
        .filter(|account| {
            field(account, "rows")
                .and_then(Value::as_array)
                .is_some_and(|rows| {
                    rows.iter().any(|row| {
                        !matches!(field(row, "folder"), Some(Value::String(folder)) if folder.is_empty())
                    })
                })
        })
        .collect();
    if matching.len() < 2 {
        return "[]".to_owned();
    }
    let ids: Vec<Value> = matching
        .iter()
        .filter_map(|account| field(account, "id").cloned())
        .collect();
    to_json(Value::Array(ids))
}

pub fn mailbox_title_plan(
    folder: &str,
    mailbox: &str,
    scope: f64,
    single_account: bool,
) -> String {
    if !folder.is_empty() {
        let leaf = folder.rsplit('/').next().unwrap_or("");
        return response(vec![
            ("kind", json!("folder")),
            ("folderLeaf", json!(leaf)),
        ]);
    }
    if mailbox == "inbox" {
        let kind = if scope < 0.0 && !single_account {
            "unified"
        } else {
            "inbox"
        };
        return response(vec![("kind", json!(kind))]);
    }
    match mailbox {
        "outbox" | "scheduled" | "starred" | "sent" | "drafts" | "archive" | "spam"
        | "trash" => response(vec![("kind", json!("named")), ("key", json!(mailbox))]),
        _ => response(vec![("kind", json!("empty"))]),
    }
}

pub fn locations_same(
    scope: f64,
    mailbox: &str,
    folder: &str,
    text: &str,
    chips_json: &str,
    target_json: &str,
) -> bool {
    let target = parse(target_json);
    if !target.is_object() {
        return false;
    }
    let chips = parse(chips_json);
    strict_field(&target, "account", &json_number(scope))
        && strict_field(&target, "key", &json!(mailbox))
        && strict_field(&target, "folder", &json!(folder))
        && strict_field(&target, "text", &json!(text))
        && field(&target, "chips")
            .is_some_and(|target_chips| to_json(target_chips.clone()) == to_json(chips.clone()))
}

pub fn follow_thread_leave(
    reader_paged: bool,
    pending_thread: f64,
    paged_thread: f64,
    current_thread: f64,
    drafts_view: bool,
    paged_thread_in_list: bool,
) -> bool {
    reader_paged
        && pending_thread < 0.0
        && paged_thread >= 0.0
        && paged_thread != current_thread
        && (current_thread < 0.0 || (!drafts_view && !paged_thread_in_list))
}

pub fn show_draft_thread_plan(
    thread: f64,
    account: f64,
    accounts_json: &str,
    current_thread: f64,
    drafts_view: bool,
    scope: f64,
) -> String {
    let accounts = parse(accounts_json);
    let account_value = json_number(account);
    let exists = accounts.as_array().is_some_and(|accounts| {
        accounts
            .iter()
            .any(|item| strict_field(item, "id", &account_value))
    });
    if thread <= 0.0 || !exists {
        return response(vec![("allowed", Value::Bool(false))]);
    }
    let changed = current_thread != thread;
    let navigate = changed && (!drafts_view || (scope >= 0.0 && scope != account));
    response(vec![
        ("allowed", Value::Bool(true)),
        ("changed", Value::Bool(changed)),
        ("navigate", Value::Bool(navigate)),
    ])
}

pub fn view_sent_listed_plan(outbox_done_json: &str, viewing_json: &str) -> String {
    let viewing = parse(viewing_json);
    if !field(&viewing, "listed").is_some_and(|listed| js_truthy(Some(listed))) {
        return response(vec![("proceed", Value::Bool(false))]);
    }
    let done = parse(outbox_done_json);
    let outbox = field(&viewing, "outbox").cloned().unwrap_or(Value::Null);
    let outcome = done.as_array().and_then(|items| {
        items
            .iter()
            .find(|item| strict_field(item, "id", &outbox))
    });
    let thread = outcome
        .and_then(|outcome| field(outcome, "copy"))
        .filter(|copy| js_truthy(Some(copy)))
        .and_then(|copy| field(copy, "thread"))
        .cloned();
    match thread {
        Some(thread) => response(vec![
            ("proceed", Value::Bool(true)),
            ("thread", thread),
        ]),
        None => response(vec![("proceed", Value::Bool(false))]),
    }
}

pub fn account_removed_plan(
    account: f64,
    has_error: bool,
    scope: f64,
    accounts_json: &str,
) -> String {
    if has_error {
        return response(vec![
            ("clearNavigation", Value::Bool(false)),
            ("switchAccount", Value::Bool(false)),
        ]);
    }
    let accounts = parse(accounts_json);
    let remaining: Vec<&Value> = accounts
        .as_array()
        .map(|accounts| {
            accounts
                .iter()
                .filter(|item| {
                    !field(item, "id")
                        .is_some_and(|id| strict_eq(id, &json_number(account)))
                })
                .collect()
        })
        .unwrap_or_default();
    let switch = account == scope;
    let target = if switch && remaining.len() == 1 {
        field(remaining[0], "id").cloned().unwrap_or(json!(-1))
    } else {
        json!(-1)
    };
    response(vec![
        ("clearNavigation", Value::Bool(true)),
        ("switchAccount", Value::Bool(switch)),
        ("targetAccount", target),
        ("key", json!("inbox")),
        ("folder", json!("")),
    ])
}

pub fn scope_index(accounts_json: &str, scope: f64, single_account: bool) -> i32 {
    if single_account {
        return -1;
    }
    let accounts = parse(accounts_json);
    let value = json_number(scope);
    accounts
        .as_array()
        .and_then(|accounts| {
            accounts
                .iter()
                .position(|account| strict_field(account, "id", &value))
        })
        .map_or(-1, |index| index as i32)
}

#[allow(clippy::too_many_arguments)]
pub fn mail_keys_enabled(
    visible: bool,
    mail_content_active: bool,
    overlay_visible: bool,
    menus_open: bool,
    global_menus_open: bool,
    sheet_visible: bool,
    inline_editing: bool,
    search_input_active_focus: bool,
    sender_open: bool,
) -> bool {
    visible
        && mail_content_active
        && !overlay_visible
        && !menus_open
        && !global_menus_open
        && !sheet_visible
        && !inline_editing
        && !search_input_active_focus
        && !sender_open
}

#[allow(clippy::too_many_arguments)]
pub fn pane_keys_enabled(
    visible: bool,
    mail_content_active: bool,
    overlay_visible: bool,
    menus_open: bool,
    global_menus_open: bool,
    sheet_visible: bool,
    sender_open: bool,
) -> bool {
    visible
        && mail_content_active
        && !overlay_visible
        && !menus_open
        && !global_menus_open
        && !sheet_visible
        && !sender_open
}

#[allow(clippy::too_many_arguments)]
pub fn selecting_change_plan(
    selecting: bool,
    reader_paged: bool,
    paged: bool,
    pane_open: bool,
    current_index: i32,
    opened_thread: f64,
    current_thread: f64,
) -> String {
    if selecting {
        return response(vec![
            ("enter", Value::Bool(true)),
            ("showPage", if reader_paged { json!(1) } else { Value::Null }),
        ]);
    }
    let lookup = !paged
        && pane_open
        && current_index >= 0
        && opened_thread != current_thread;
    response(vec![
        ("enter", Value::Bool(false)),
        ("lookupHeldRow", Value::Bool(lookup)),
    ])
}

pub fn reply_bar_wanted(
    has_thread: bool,
    replying: bool,
    has_reply_line: bool,
    has_draft_message: bool,
    holds_reply_bar: bool,
) -> bool {
    has_thread && !replying && !has_reply_line && !has_draft_message && !holds_reply_bar
}

pub fn reply_bar_name(message_json: &str) -> String {
    let message = parse(message_json);
    if !message.is_object() {
        return String::new();
    }
    let from = field_str(&message, "from").unwrap_or("");
    let who = if from != "You" {
        from
    } else {
        let to = field(&message, "to")
            .and_then(Value::as_array)
            .and_then(|items| items.first());
        let Some(to) = to else {
            return String::new();
        };
        let name = field_str(to, "name").unwrap_or("");
        if name.is_empty() {
            field_str(to, "email")
                .unwrap_or("")
                .split('@')
                .next()
                .unwrap_or("")
        } else {
            name
        }
    };
    who.split(' ').next().unwrap_or("").to_owned()
}

pub fn thread_has_draft(replying: bool, has_reply_line: bool, has_draft_card: bool) -> bool {
    replying || has_reply_line || has_draft_card
}

pub fn draft_row_aimed(
    drafts_view: bool,
    current_index: i32,
    draft_count: i32,
    focus_in_list: bool,
) -> bool {
    drafts_view && current_index >= 0 && current_index < draft_count && focus_in_list
}

pub fn discard_draft_kind(
    via: &str,
    draft_row_aimed: bool,
    replying: bool,
    has_reply_line: bool,
    has_draft_card: bool,
) -> &'static str {
    if via == "shortcut" && draft_row_aimed {
        "row"
    } else if replying {
        "reply"
    } else if has_reply_line {
        "line"
    } else if has_draft_card {
        "card"
    } else {
        "none"
    }
}

pub fn can_select_all(drafts_view: bool, outbox_view: bool, count: i32) -> bool {
    !drafts_view && !outbox_view && count > 0
}

pub fn can_select_unread(select_all: bool, unread_rows: i32) -> bool {
    select_all && unread_rows > 0
}

pub fn cursor_moved_plan(
    drafts_view: bool,
    reader_slot: bool,
    selecting: bool,
    reader_paged: bool,
    current_thread: f64,
) -> String {
    if drafts_view || !reader_slot {
        return response(vec![("proceed", Value::Bool(false))]);
    }
    response(vec![
        ("proceed", Value::Bool(true)),
        (
            "openedThread",
            if selecting && reader_paged {
                json_number(current_thread)
            } else {
                Value::Null
            },
        ),
    ])
}

pub fn reader_used_wanted(
    current_thread: f64,
    show_summary: bool,
    chosen_thread: f64,
) -> bool {
    current_thread >= 0.0 && !show_summary && chosen_thread != current_thread
}

pub fn read_soon_wanted(
    reader_on_screen: bool,
    current_thread: f64,
    chosen_thread: f64,
    thread_shown: f64,
) -> bool {
    reader_on_screen
        && current_thread >= 0.0
        && chosen_thread == current_thread
        && thread_shown == current_thread
}

pub fn newest_sent_index(messages_json: &str) -> i32 {
    let messages = parse(messages_json);
    let messages = messages.as_array().map(Vec::as_slice).unwrap_or(&[]);
    for index in (0..messages.len()).rev() {
        if !js_truthy(field(&messages[index], "draft")) {
            return index as i32;
        }
    }
    -1
}

pub fn account_marks(accounts_json: &str) -> String {
    let accounts = parse(accounts_json);
    let mut marks = Map::new();
    for account in accounts.as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let key = match field(account, "id") {
            Some(Value::Number(number)) => number
                .as_f64()
                .map(js_number)
                .unwrap_or_default(),
            Some(Value::String(text)) => text.clone(),
            Some(Value::Bool(flag)) => flag.to_string(),
            Some(Value::Null) | None => "null".to_owned(),
            Some(other) => to_json(other.clone()),
        };
        marks.insert(
            key,
            json!({
                "iconPath": or_empty(field(account, "iconPath")),
                "letter": or_empty(field(account, "letter")),
                "avatar": or_empty(field(account, "avatar")),
            }),
        );
    }
    to_json(Value::Object(marks))
}

pub fn mark_key(account_json: &str) -> String {
    let account = parse(account_json);
    let id = field(&account, "id").cloned().unwrap_or(Value::Null);
    let address = field(&account, "address").cloned().unwrap_or(Value::Null);
    to_json(json!([id, address]))
}

pub fn row_header(values_json: &str, accounts_json: &str) -> String {
    let values = parse(values_json);
    let values = values.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let subject = values.first().cloned().unwrap_or(Value::Null);
    let account_id = values.get(1).cloned().unwrap_or(Value::Null);
    let accounts = parse(accounts_json);
    let account = accounts.as_array().and_then(|accounts| {
        accounts
            .iter()
            .find(|account| strict_field(account, "id", &account_id))
    });
    let Some(account) = account else {
        return "null".to_owned();
    };
    let tone = match field(account, "tone") {
        Some(Value::Null) | None => json!(1),
        Some(value) => value.clone(),
    };
    let id = match field(account, "id") {
        Some(Value::Null) | None => json!(-1),
        Some(value) => value.clone(),
    };
    to_json(json!({
        "subject": subject,
        "tone": tone,
        "id": id,
        "account": or_empty(field(account, "name")),
        "address": or_empty(field(account, "address")),
    }))
}

pub fn selection_detail_plan(
    selection_json: &str,
    checked_count: i32,
    list_count: i32,
    accounts_json: &str,
) -> String {
    let selection = parse(selection_json);
    let senders = selection
        .get("senders")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let who_kind = if checked_count > 1 && checked_count == list_count {
        "all"
    } else if senders.len() > 3 {
        "many"
    } else {
        "join"
    };
    let accounts = parse(accounts_json);
    let account_ids = selection
        .get("accounts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let account_names: Vec<Value> = account_ids
        .iter()
        .filter_map(|id| {
            accounts.as_array().and_then(|accounts| {
                accounts
                    .iter()
                    .find(|account| {
                        field(account, "id").is_some_and(|account_id| strict_eq(account_id, id))
                    })
                    .and_then(|account| field(account, "name"))
                    .filter(|name| js_truthy(Some(name)))
                    .cloned()
            })
        })
        .collect();
    let others = if who_kind == "many" {
        senders.len().saturating_sub(3)
    } else {
        0
    };
    response(vec![
        ("whoKind", json!(who_kind)),
        ("senders", Value::Array(senders)),
        ("others", json!(others)),
        ("accountNames", Value::Array(account_names)),
    ])
}

pub fn list_end_state(
    wanted: &str,
    filter_end: &str,
    list_count: i32,
    shows_skeleton: bool,
) -> String {
    if wanted == "end" && !filter_end.is_empty() {
        return String::new();
    }
    if list_count == 0 && (wanted != "loading" || shows_skeleton) {
        return String::new();
    }
    wanted.to_owned()
}

#[allow(clippy::too_many_arguments)]
pub fn empty_state_kind(
    outbox_view: bool,
    filtering: bool,
    drafts_view: bool,
    searching: bool,
    query_error: bool,
    folder_loading: bool,
    search_busy: bool,
    eligible: bool,
    started: bool,
    settled: bool,
    has_problem: bool,
    folder_error: bool,
) -> &'static str {
    if outbox_view || (filtering && !drafts_view) {
        return "none";
    }
    if searching {
        if query_error
            || folder_loading
            || search_busy
            || (eligible && !started && !settled)
        {
            "none"
        } else {
            "noMatches"
        }
    } else if has_problem || folder_error {
        "noMailYet"
    } else {
        "mailboxEmpty"
    }
}

pub fn search_status_plan(
    folder_error: &str,
    prepare_error: bool,
    busy: bool,
    failed_json: &str,
    capped: bool,
) -> String {
    if !folder_error.is_empty() {
        return response(vec![
            ("kind", json!("folderError")),
            ("text", json!(folder_error)),
        ]);
    }
    if prepare_error {
        return response(vec![("kind", json!("prepareError"))]);
    }
    if busy {
        return response(vec![("kind", json!("busy"))]);
    }
    let failed = parse(failed_json);
    let issue = failed
        .as_array()
        .and_then(|items| items.first())
        .cloned()
        .unwrap_or(Value::Null);
    response(vec![
        ("kind", json!("settled")),
        ("capped", Value::Bool(capped)),
        ("issue", issue),
    ])
}

pub fn search_offline(
    missing_bodies: i32,
    finished_count: i32,
    failed_json: &str,
    problem_state: &str,
) -> bool {
    if missing_bodies <= 0 || finished_count != 0 {
        return false;
    }
    let failed = parse(failed_json);
    let failed_offline = failed.as_array().is_some_and(|items| {
        items.iter().any(|item| {
            field_str(item, "state") == Some("offline")
        })
    });
    failed_offline || problem_state == "offline"
}

pub fn searched_here_kind(missing_bodies: i32) -> &'static str {
    if missing_bodies > 0 {
        "missing"
    } else {
        "complete"
    }
}

pub fn search_sender_chip(address: &str) -> String {
    if address.is_empty() {
        return String::new();
    }
    format!("from:\"{}\"", address.replace('"', ""))
}

pub fn more_threads(drafts_view: bool, searching: bool, list_end_state: &str) -> bool {
    !drafts_view
        && !searching
        && (list_end_state.is_empty() || list_end_state == "loading")
}

pub fn removal_next(
    ids_json: &str,
    list_ids_json: &str,
    positions_json: &str,
    held_thread: f64,
    held_valid: bool,
    paged: bool,
    pane_open: bool,
) -> f64 {
    let ids = number_array(&parse(ids_json));
    let list_ids = number_array(&parse(list_ids_json));
    let positions = number_array(&parse(positions_json));
    let mut next: Option<f64> = if !paged
        && pane_open
        && held_valid
        && !ids.contains(&held_thread)
    {
        Some(held_thread)
    } else {
        None
    };
    if !positions.is_empty() && next.is_none() {
        let max_position = positions
            .iter()
            .fold(f64::NEG_INFINITY, |max, value| max.max(*value)) as i64;
        let min_position = positions
            .iter()
            .fold(f64::INFINITY, |min, value| min.min(*value)) as i64;
        for index in max_position + 1..list_ids.len() as i64 {
            let id = list_ids[index as usize];
            if !ids.contains(&id) {
                next = Some(id);
                break;
            }
        }
        if next.is_none() {
            for index in (0..min_position).rev() {
                if index < 0 || index as usize >= list_ids.len() {
                    continue;
                }
                let id = list_ids[index as usize];
                if !ids.contains(&id) {
                    next = Some(id);
                    break;
                }
            }
        }
    }
    next.unwrap_or(-1.0)
}

pub fn outbox_view_state(mailbox: &str, folder: &str, searching: bool) -> String {
    let scheduled = mailbox == "scheduled" && folder.is_empty() && !searching;
    let outbox = (mailbox == "outbox" || scheduled) && folder.is_empty() && !searching;
    response(vec![
        ("scheduledView", Value::Bool(scheduled)),
        ("outboxView", Value::Bool(outbox)),
    ])
}

pub fn outbox_items(outbox_json: &str, scheduled: bool) -> String {
    let outbox = parse(outbox_json);
    let items: Vec<Value> = outbox
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|item| js_truthy(field(item, "scheduled")) == scheduled)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    to_json(Value::Array(items))
}

pub fn unscheduled_outbox(outbox_json: &str) -> String {
    let outbox = parse(outbox_json);
    let items: Vec<Value> = outbox
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|item| !js_truthy(field(item, "scheduled")))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    to_json(Value::Array(items))
}

pub fn pick_outbox_action(
    outbox_view: bool,
    outbox_count: i32,
    current_index: i32,
) -> &'static str {
    if !outbox_view {
        "none"
    } else if outbox_count == 0 {
        "inbox"
    } else if current_index < 0 || current_index >= outbox_count {
        "selectFirst"
    } else {
        "none"
    }
}

pub fn outbox_sidebar_count(outbox_len: i32, quiet_count: i32) -> f64 {
    ((outbox_len - quiet_count).max(0)) as f64
}

pub fn send_rows(row_status_json: &str, send_rows_still: bool, motion_scale: f64) -> String {
    let rows = parse(row_status_json);
    if !send_rows_still && motion_scale > 0.0 {
        return to_json(rows);
    }
    let mut still = Map::new();
    if let Some(object) = rows.as_object() {
        for (thread, row) in object {
            let mut copy = row.as_object().cloned().unwrap_or_default();
            copy.insert("live".to_owned(), Value::Bool(false));
            still.insert(thread.clone(), Value::Object(copy));
        }
    }
    to_json(Value::Object(still))
}

pub fn send_rows_timer_running(
    send_rows_active: bool,
    send_rows_still: bool,
    row_status_json: &str,
) -> bool {
    if send_rows_active || send_rows_still {
        return false;
    }
    let rows = parse(row_status_json);
    rows.as_object().is_some_and(|object| {
        object.values().any(|row| {
            field_str(row, "status") == Some("sending")
        })
    })
}

pub fn first_syncs(account_syncs_json: &str, scope: f64) -> String {
    let syncs = parse(account_syncs_json);
    let filtered: Vec<Value> = syncs
        .as_array()
        .map(|syncs| {
            syncs
                .iter()
                .filter(|sync| scope < 0.0 || strict_field(sync, "id", &json_number(scope)))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    to_json(Value::Array(filtered))
}

#[allow(clippy::too_many_arguments)]
pub fn reader_state(
    drafts_view: bool,
    outbox_view: bool,
    draft_count: i32,
    outbox_count: i32,
    thread_count: i32,
    searching: bool,
    folder_loading: bool,
    has_problem: bool,
    folder_error: bool,
    added_account: bool,
    has_thread: bool,
) -> String {
    let list_empty = if drafts_view {
        draft_count == 0
    } else if outbox_view {
        outbox_count == 0
    } else {
        thread_count == 0
    };
    let show_added = added_account && !has_thread;
    let first_load =
        list_empty && !searching && folder_loading && !has_problem && !folder_error;
    let show_pick = !show_added && first_load;
    let show_waiting =
        !show_added && !show_pick && has_problem && list_empty && !searching;
    response(vec![
        ("listEmpty", Value::Bool(list_empty)),
        ("firstLoad", Value::Bool(first_load)),
        ("showAdded", Value::Bool(show_added)),
        ("showPick", Value::Bool(show_pick)),
        ("showWaiting", Value::Bool(show_waiting)),
    ])
}

pub fn announce_added_needed(added_account: &str) -> bool {
    !added_account.is_empty()
}

pub fn sidebar_looking(
    window_active: bool,
    visible: bool,
    mail_content_active: bool,
    mailbox: &str,
    folder: &str,
    searching: bool,
    compact: bool,
    page: i32,
) -> bool {
    window_active
        && visible
        && mail_content_active
        && mailbox == "inbox"
        && folder.is_empty()
        && !searching
        && (!compact || page > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn value(text: &str) -> Value {
        serde_json::from_str(text).expect("valid json")
    }

    #[test]
    fn width_classes_and_layout_rules_follow_the_breakpoints() {
        assert_eq!(width_class(1400.0, 1200.0, 900.0), "expanded");
        assert_eq!(width_class(1200.0, 1200.0, 900.0), "expanded");
        assert_eq!(width_class(1000.0, 1200.0, 900.0), "medium");
        assert_eq!(width_class(899.0, 1200.0, 900.0), "compact");

        assert!(too_low("bottom", 300.0, "compact", 36.0, 32.0));
        assert!(!too_low("right", 300.0, "compact", 36.0, 32.0));
        assert!(!too_low("bottom", 600.0, "comfortable", 44.0, 32.0));
        assert!(too_low("bottom", 599.0, "comfortable", 60.0, 32.0));

        assert!(paged(true, false, false));
        assert!(paged(false, true, false));
        assert!(paged(false, false, true));
        assert!(!paged(false, false, false));
        assert!(full_view_available(false, false));
        assert!(!full_view_available(true, false));
        assert!(below("bottom", false));
        assert!(!below("right", false));
        assert!(beside("right", false));
        assert!(!beside("bottom", false));

        assert!(list_at_corner(true, 1, false, true));
        assert!(!list_at_corner(true, 2, false, true));
        assert!(list_at_corner(false, 1, true, true));
        assert!(list_at_corner(false, 1, false, false));
        assert!(!list_at_corner(false, 1, false, true));
        assert!(docked("expanded"));
        assert!(!docked("medium"));
    }

    #[test]
    fn tight_and_sidebar_widths_use_the_available_columns() {
        assert!(tight(1000.0, false, true, true, 260.0, true, 60.0, 320.0, 420.0));
        assert!(!tight(1200.0, false, true, true, 260.0, true, 60.0, 320.0, 420.0));
        assert!(tight(500.0, true, false, false, 260.0, false, 60.0, 320.0, 420.0));
        assert_eq!(reader_minimum_width(false, false, 360.0, 420.0), 0.0);
        assert_eq!(reader_minimum_width(true, true, 360.0, 420.0), 360.0);
        assert_eq!(reader_minimum_width(true, false, 360.0, 420.0), 420.0);
        assert_eq!(sidebar_chosen_width(100.0, 220.0, 340.0), 220.0);
        assert_eq!(sidebar_chosen_width(280.0, 220.0, 340.0), 280.0);
        assert_eq!(sidebar_chosen_width(500.0, 220.0, 340.0), 340.0);
        assert_eq!(
            sidebar_shown_width(300.0, 260.0, 1000.0, true, 320.0, 420.0),
            260.0
        );
        assert_eq!(
            sidebar_shown_width(300.0, 260.0, 1400.0, true, 320.0, 420.0),
            300.0
        );
    }

    #[test]
    fn arrange_plan_keeps_open_pages_and_closes_the_drawer() {
        let plan = value(&arrange_plan(false, false, true, true, true, 5.0, 5.0, false, 2, 1));
        assert_eq!(plan["page"], 2);
        assert!(plan["hasPage"].is_null());
        assert!(plan["paneOpen"].is_null());
        assert_eq!(plan["closeOverlay"], false);

        let plan = value(&arrange_plan(true, true, true, false, true, 5.0, 5.0, false, 2, 1));
        assert_eq!(plan["page"], 0);
        assert_eq!(plan["hasPage"], true);
        assert_eq!(plan["closeOverlay"], true);

        let plan = value(&arrange_plan(false, false, true, false, true, 5.0, 5.0, false, 1, 1));
        assert_eq!(plan["page"], 2);
        let plan = value(&arrange_plan(false, false, true, false, true, 5.0, 4.0, false, 1, 1));
        assert_eq!(plan["page"], 1);
        let plan = value(&arrange_plan(false, false, false, true, true, 5.0, 5.0, false, 2, 1));
        assert_eq!(plan["paneOpen"], true);
        assert_eq!(plan["page"], 2);
        let plan = value(&arrange_plan(false, false, false, false, true, 5.0, 5.0, false, 0, 3));
        assert_eq!(plan["page"], 3);
    }

    #[test]
    fn choose_mail_and_after_settings_guards() {
        assert_eq!(choose_mail_action(true, false, 1, false), "request");
        assert_eq!(choose_mail_action(false, true, 0, false), "showLastPage");
        assert_eq!(choose_mail_action(false, false, 1, true), "closeOverlay");
        assert_eq!(choose_mail_action(false, false, 1, false), "none");
        assert!(restore_after_settings_allowed(true, true));
        assert!(!restore_after_settings_allowed(true, false));
        assert!(!restore_after_settings_allowed(false, true));
    }

    #[test]
    fn focus_and_pane_actions_route_by_page_and_layout() {
        assert_eq!(focus_page_target(0, true, false), "sidebar");
        assert_eq!(focus_page_target(2, false, true), "pane");
        assert_eq!(focus_page_target(1, false, true), "pane");
        assert_eq!(focus_page_target(1, false, false), "list");
        assert_eq!(focus_region_index(3, 2, 1), 0);
        assert_eq!(focus_region_index(3, 0, -1), 2);
        assert_eq!(focus_region_index(3, -1, 1), 0);
        assert_eq!(focus_region_index(0, 0, 1), -1);

        assert_eq!(toggle_pane_action(false, 1, true, true, false), "closePane");
        assert_eq!(toggle_pane_action(false, 1, false, true, false), "openReader");
        assert_eq!(toggle_pane_action(true, 2, true, true, false), "back");
        assert_eq!(toggle_pane_action(true, 1, true, true, false), "openThread");
        assert_eq!(toggle_pane_action(true, 1, true, false, true), "openThread");
        assert_eq!(toggle_pane_action(true, 1, true, false, false), "none");

        let plan = value(&toggle_full_view_plan(true, false, 1, true, false, false, true));
        assert_eq!(plan["threadShows"], true);
        assert_eq!(plan["page"], 2);
        let plan = value(&toggle_full_view_plan(true, false, 1, true, true, false, true));
        assert_eq!(plan["threadShows"], false);
        assert_eq!(plan["page"], 1);
        let plan = value(&toggle_full_view_plan(true, true, 2, true, false, false, true));
        assert_eq!(plan["exit"], true);
        assert_eq!(plan["threadShows"], true);
        let plan = value(&toggle_full_view_plan(false, false, 1, true, false, false, true));
        assert_eq!(plan["allowed"], false);

        assert_eq!(
            pane_item_kinds(true, true, "right"),
            "[]"
        );
        assert_eq!(
            pane_item_kinds(false, true, "right"),
            r#"["togglePane","toggleFullView","layoutBottom"]"#
        );
        assert_eq!(
            pane_item_kinds(false, false, "bottom"),
            r#"["togglePane","layoutRight"]"#
        );
    }

    #[test]
    fn escape_plan_handles_drawer_selection_and_clear() {
        let plan = value(&escape_plan(false, false, 1, 1, false, false, false));
        assert_eq!(plan["accept"], false);
        let plan = value(&escape_plan(true, true, 0, 2, false, false, false));
        assert_eq!(plan["showPage"], 2);
        assert_eq!(plan["focusList"], false);
        let plan = value(&escape_plan(true, false, 2, 1, true, false, true));
        assert_eq!(plan["setOpenedThread"], -1);
        assert_eq!(plan["showPage"], 1);
        assert_eq!(plan["clearChecked"], false);
        assert_eq!(plan["focusList"], true);
        let plan = value(&escape_plan(true, false, 1, 1, true, true, false));
        assert_eq!(plan["clearChecked"], true);
        assert_eq!(plan["setOpenedThread"], Value::Null);
        let plan = value(&escape_plan(true, false, 1, 1, false, false, false));
        assert_eq!(plan["clearChecked"], true);
    }

    #[test]
    fn location_and_history_helpers_match_page_rules() {
        assert_eq!(mail_location_page(false, false, 1, true, 10.0, false), 2);
        assert_eq!(mail_location_page(false, false, 1, true, -1.0, false), 1);
        assert_eq!(mail_location_page(false, false, 1, true, 10.0, true), 1);
        assert_eq!(mail_location_page(true, true, 2, true, 10.0, false), 2);
        assert_eq!(mail_location_page(false, true, 3, true, 10.0, false), 3);

        let plan = value(&open_page_plan(7.0, 5.0, 9.0, false));
        assert_eq!(plan["open"], true);
        assert_eq!(plan["previous"], 9);
        assert_eq!(plan["leave"], true);
        let plan = value(&open_page_plan(7.0, 7.0, -1.0, false));
        assert_eq!(plan["previous"], 7);
        assert_eq!(plan["leave"], false);
        let plan = value(&open_page_plan(-1.0, 7.0, -1.0, false));
        assert_eq!(plan["open"], false);

        let plan = value(&go_plan(-1.0, "inbox", "", 1.0, "inbox", "", false, true, 1.0, false, false));
        assert_eq!(plan["account"], 1);
        assert_eq!(plan["scrollTop"], true);
        assert_eq!(plan["leaving"], false);
        let plan = value(&go_plan(3.0, "inbox", "", 3.0, "inbox", "", false, false, 1.0, false, false));
        assert_eq!(plan["scrollTop"], true);
        let plan = value(&go_plan(3.0, "inbox", "", 3.0, "inbox", "", true, false, 1.0, false, false));
        assert_eq!(plan["scrollTop"], false);
        assert_eq!(plan["leaving"], true);
        let plan = value(&go_plan(3.0, "starred", "", 3.0, "inbox", "", false, false, 1.0, false, true));
        assert_eq!(plan["showListPage"], true);
        assert!(mailbox_same(3.0, "inbox", "", 3.0, "inbox", ""));
        assert!(!mailbox_same(3.0, "inbox", "", 4.0, "inbox", ""));

        assert_eq!(
            mailbox_title_plan("Clients/North", "inbox", -1.0, false),
            r#"{"kind":"folder","folderLeaf":"North"}"#
        );
        assert_eq!(
            mailbox_title_plan("", "inbox", -1.0, false),
            r#"{"kind":"unified"}"#
        );
        assert_eq!(
            mailbox_title_plan("", "inbox", -1.0, true),
            r#"{"kind":"inbox"}"#
        );
        assert_eq!(
            mailbox_title_plan("", "starred", 1.0, false),
            r#"{"kind":"named","key":"starred"}"#
        );
        assert_eq!(
            mailbox_title_plan("", "", 1.0, false),
            r#"{"kind":"empty"}"#
        );

        assert!(locations_same(
            3.0,
            "inbox",
            "",
            "from:a",
            r#"["from:a","is:unread"]"#,
            r#"{"account":3,"key":"inbox","folder":"","text":"from:a","chips":["from:a","is:unread"],"thread":1,"page":1}"#
        ));
        assert!(!locations_same(
            3.0,
            "inbox",
            "",
            "from:a",
            r#"["from:a"]"#,
            r#"{"account":3,"key":"inbox","folder":"","text":"from:a","chips":["from:a","is:unread"],"thread":1,"page":1}"#
        ));
        assert!(!locations_same(
            3.0,
            "inbox",
            "",
            "from:a",
            r#"["from:a"]"#,
            r#"{"account":4,"key":"inbox","folder":"","text":"from:a","chips":["from:a"]}"#
        ));

        assert!(follow_thread_leave(true, -1.0, 5.0, 6.0, false, false));
        assert!(!follow_thread_leave(true, -1.0, 5.0, 6.0, false, true));
        assert!(!follow_thread_leave(true, 9.0, 5.0, 6.0, false, false));
        assert!(!follow_thread_leave(false, -1.0, 5.0, 6.0, false, false));
        assert!(follow_thread_leave(true, -1.0, 5.0, -1.0, false, false));
    }

    #[test]
    fn restore_mailbox_plan_restores_saved_folder_or_falls_back() {
        let accounts = r#"[
            {"id": 1, "address": "a@example.com", "rows": [
                {"key":"inbox","folder":""},{"key":"","folder":"Clients/North"}
            ]},
            {"id": 2, "address": "b@example.com", "rows": [
                {"key":"inbox","folder":""}
            ]}
        ]"#;
        let plan = value(&restore_mailbox_plan(false, false, accounts, r#"{}"#));
        assert_eq!(plan["action"], "none");
        let plan = value(&restore_mailbox_plan(true, true, accounts, r#"{}"#));
        assert_eq!(plan["action"], "none");
        let plan = value(&restore_mailbox_plan(true, false, "[]", r#"{}"#));
        assert_eq!(plan["action"], "none");
        let plan = value(&restore_mailbox_plan(true, false, accounts, r#"{}"#));
        assert_eq!(plan["action"], "chosen");
        let plan = value(&restore_mailbox_plan(
            true,
            false,
            accounts,
            r#"{"account":1,"address":"a@example.com","key":"","folder":"Clients/North"}"#,
        ));
        assert_eq!(plan["action"], "set");
        assert_eq!(plan["account"], 1);
        assert_eq!(plan["key"], "");
        assert_eq!(plan["folder"], "Clients/North");
        assert_eq!(plan["reveal"], false);
        let plan = value(&restore_mailbox_plan(
            true,
            false,
            accounts,
            r#"{"account":1,"address":"a@example.com","key":"trash","folder":""}"#,
        ));
        assert_eq!(plan["key"], "inbox");
        assert_eq!(plan["folder"], "");
        let plan = value(&restore_mailbox_plan(
            true,
            false,
            accounts,
            r#"{"account":9,"address":"gone@example.com","key":"inbox","folder":""}"#,
        ));
        assert_eq!(plan["account"], -1);
        assert_eq!(plan["key"], "inbox");
        let plan = value(&restore_mailbox_plan(
            true,
            false,
            accounts,
            r#"{"account":-1,"address":"","key":"inbox","folder":""}"#,
        ));
        assert_eq!(plan["account"], -1);
        assert_eq!(plan["key"], "inbox");
        // Saved folder on the first account applies when the saved scope was all accounts.
        let plan = value(&restore_mailbox_plan(
            true,
            false,
            accounts,
            r#"{"account":-1,"address":"","key":"","folder":"Clients/North"}"#,
        ));
        assert_eq!(plan["account"], -1);
        assert_eq!(plan["folder"], "Clients/North");
    }

    #[test]
    fn last_mailbox_and_folder_groups_read_accounts() {
        let accounts = r#"[
            {"id": 1, "address": "a@example.com", "rows": [{"key":"inbox","folder":""},{"key":"","folder":"Clients"}]},
            {"id": 2, "address": "b@example.com", "rows": [{"key":"inbox","folder":""}]},
            {"id": 3, "address": "c@example.com", "rows": [{"key":"inbox","folder":""},{"key":"","folder":"Travel"}]}
        ]"#;
        let record = value(&last_mailbox_record(accounts, 2.0, "sent", ""));
        assert_eq!(record["account"], 2);
        assert_eq!(record["address"], "b@example.com");
        assert_eq!(record["key"], "sent");
        assert_eq!(record["folder"], "");
        let record = value(&last_mailbox_record(accounts, 9.0, "inbox", ""));
        assert_eq!(record["address"], "");

        assert_eq!(folder_group_accounts(accounts, 1.0, false), "[]");
        assert_eq!(folder_group_accounts(accounts, -1.0, true), "[]");
        assert_eq!(folder_group_accounts(r#"[{"id":1,"rows":[{"folder":"A"}]}]"#, -1.0, false), "[]");
        assert_eq!(folder_group_accounts(accounts, -1.0, false), "[1,3]");
        assert_eq!(scope_index(accounts, 2.0, false), 1);
        assert_eq!(scope_index(accounts, 2.0, true), -1);
        assert_eq!(scope_index(accounts, 9.0, false), -1);
    }

    #[test]
    fn account_removal_clears_history_and_switches_to_the_last_account() {
        let accounts = r#"[{"id":1,"address":"a@example.com"},{"id":2,"address":"b@example.com"}]"#;
        let plan = value(&account_removed_plan(1.0, true, 1.0, accounts));
        assert_eq!(plan["clearNavigation"], false);
        assert_eq!(plan["switchAccount"], false);
        let plan = value(&account_removed_plan(1.0, false, 1.0, accounts));
        assert_eq!(plan["clearNavigation"], true);
        assert_eq!(plan["switchAccount"], true);
        assert_eq!(plan["targetAccount"], 2);
        assert_eq!(plan["key"], "inbox");
        let plan = value(&account_removed_plan(1.0, false, -1.0, accounts));
        assert_eq!(plan["clearNavigation"], true);
        assert_eq!(plan["switchAccount"], false);
        let plan = value(&account_removed_plan(
            1.0,
            false,
            1.0,
            r#"[{"id":1},{"id":2},{"id":3}]"#,
        ));
        assert_eq!(plan["targetAccount"], -1);
    }

    #[test]
    fn key_guards_and_selection_plans() {
        assert!(mail_keys_enabled(
            true, true, false, false, false, false, false, false, false
        ));
        assert!(!mail_keys_enabled(
            true, true, false, false, false, false, false, true, false
        ));
        assert!(pane_keys_enabled(
            true, true, false, false, false, false, false
        ));
        assert!(!pane_keys_enabled(
            true, true, false, true, false, false, false
        ));

        let plan = value(&selecting_change_plan(true, true, true, true, 0, -1.0, 7.0));
        assert_eq!(plan["enter"], true);
        assert_eq!(plan["showPage"], 1);
        let plan = value(&selecting_change_plan(true, false, true, true, 0, -1.0, 7.0));
        assert_eq!(plan["showPage"], Value::Null);
        let plan = value(&selecting_change_plan(false, false, false, true, 2, 3.0, 7.0));
        assert_eq!(plan["enter"], false);
        assert_eq!(plan["lookupHeldRow"], true);
        let plan = value(&selecting_change_plan(false, false, false, true, 2, 7.0, 7.0));
        assert_eq!(plan["lookupHeldRow"], false);
        let plan = value(&selecting_change_plan(false, false, true, true, 2, 3.0, 7.0));
        assert_eq!(plan["lookupHeldRow"], false);

        assert!(can_select_all(false, false, 3));
        assert!(!can_select_all(true, false, 3));
        assert!(!can_select_all(false, true, 3));
        assert!(!can_select_all(false, false, 0));
        assert!(can_select_unread(true, 2));
        assert!(!can_select_unread(true, 0));

        let plan = value(&cursor_moved_plan(false, true, true, true, 8.0));
        assert_eq!(plan["proceed"], true);
        assert_eq!(plan["openedThread"], 8);
        let plan = value(&cursor_moved_plan(false, true, true, false, 8.0));
        assert_eq!(plan["openedThread"], Value::Null);
        let plan = value(&cursor_moved_plan(true, true, false, false, 8.0));
        assert_eq!(plan["proceed"], false);

        assert!(reader_used_wanted(5.0, false, -1.0));
        assert!(!reader_used_wanted(5.0, true, -1.0));
        assert!(!reader_used_wanted(-1.0, false, -1.0));
        assert!(read_soon_wanted(true, 5.0, 5.0, 5.0));
        assert!(!read_soon_wanted(false, 5.0, 5.0, 5.0));
        assert!(!read_soon_wanted(true, 5.0, -1.0, 5.0));
        assert!(!read_soon_wanted(true, 5.0, 5.0, 4.0));
    }

    #[test]
    fn reader_reply_and_draft_rules() {
        assert!(reply_bar_wanted(true, false, false, false, false));
        assert!(!reply_bar_wanted(false, false, false, false, false));
        assert!(!reply_bar_wanted(true, true, false, false, false));
        assert!(!reply_bar_wanted(true, false, true, false, false));
        assert!(!reply_bar_wanted(true, false, false, true, false));
        assert!(!reply_bar_wanted(true, false, false, false, true));

        assert_eq!(
            reply_bar_name(r#"{"from":"Ada Lovelace","to":[{"name":"Grace","email":"g@example.com"}]}"#),
            "Ada"
        );
        assert_eq!(
            reply_bar_name(r#"{"from":"You","to":[{"name":"","email":"grace@example.com"}]}"#),
            "grace"
        );
        assert_eq!(
            reply_bar_name(r#"{"from":"You","to":[{"name":"Grace Hopper","email":"g@example.com"}]}"#),
            "Grace"
        );
        assert_eq!(reply_bar_name(r#"{"from":"You","to":[]}"#), "");
        assert_eq!(reply_bar_name("null"), "");

        assert!(thread_has_draft(true, false, false));
        assert!(thread_has_draft(false, true, false));
        assert!(thread_has_draft(false, false, true));
        assert!(!thread_has_draft(false, false, false));

        assert!(draft_row_aimed(true, 0, 2, true));
        assert!(!draft_row_aimed(true, 2, 2, true));
        assert!(!draft_row_aimed(false, 0, 2, true));
        assert!(!draft_row_aimed(true, 0, 2, false));
        assert_eq!(discard_draft_kind("shortcut", true, true, true, true), "row");
        assert_eq!(discard_draft_kind("toolbar", true, true, true, true), "reply");
        assert_eq!(discard_draft_kind("toolbar", false, false, true, true), "line");
        assert_eq!(discard_draft_kind("toolbar", false, false, false, true), "card");
        assert_eq!(discard_draft_kind("toolbar", false, false, false, false), "none");
    }

    #[test]
    fn newest_sent_uses_the_last_non_draft_message() {
        let messages = r#"[
            {"id": 1}, {"id": 2, "draft": true}, {"id": 3}, {"id": 4, "draft": true}
        ]"#;
        assert_eq!(newest_sent_index(messages), 2);
        assert_eq!(newest_sent_index(r#"[{"id":1,"draft":true}]"#), -1);
        assert_eq!(newest_sent_index("[]"), -1);
        assert_eq!(newest_sent_index("not json"), -1);
    }

    #[test]
    fn account_marks_and_mark_key_match_the_inbox_marks() {
        let accounts = r#"[
            {"id": 1, "address": "a@example.com", "iconPath": "icons/a.svg", "letter": "A", "avatar": "a.png"},
            {"id": 2, "address": "b@example.com"}
        ]"#;
        let marks = value(&account_marks(accounts));
        assert_eq!(marks["1"]["iconPath"], "icons/a.svg");
        assert_eq!(marks["1"]["letter"], "A");
        assert_eq!(marks["1"]["avatar"], "a.png");
        assert_eq!(marks["2"]["iconPath"], "");
        assert_eq!(marks["2"]["letter"], "");
        assert_eq!(marks["2"]["avatar"], "");
        assert_eq!(account_marks("not json"), "{}");

        assert_eq!(mark_key(r#"{"id":42,"address":"a@example.com"}"#), r#"[42,"a@example.com"]"#);
        assert_eq!(mark_key(r#"{"id":1}"#), r#"[1,null]"#);
        assert_eq!(mark_key("{}"), r#"[null,null]"#);
    }

    #[test]
    fn row_header_and_selection_detail_select_account_data() {
        let accounts = r#"[
            {"id": 1, "name": "Work", "address": "work@example.com", "tone": 2},
            {"id": 2, "name": "Home", "address": "home@example.com"}
        ]"#;
        let header = value(&row_header(r#"["Subject", 1]"#, accounts));
        assert_eq!(header["subject"], "Subject");
        assert_eq!(header["tone"], 2);
        assert_eq!(header["id"], 1);
        assert_eq!(header["account"], "Work");
        assert_eq!(header["address"], "work@example.com");
        assert_eq!(row_header(r#"["Subject", 9]"#, accounts), "null");
        let header = value(&row_header(r#"["Subject", 2]"#, accounts));
        assert_eq!(header["tone"], 1);

        let selection = r#"{"senders":["Ada","Grace","Linus","Alan"],"accounts":[1,2,9]}"#;
        let plan = value(&selection_detail_plan(selection, 4, 10, accounts));
        assert_eq!(plan["whoKind"], "many");
        assert_eq!(plan["others"], 1);
        let plan = value(&selection_detail_plan(selection, 10, 10, accounts));
        assert_eq!(plan["whoKind"], "all");
        assert_eq!(plan["accountNames"], json!(["Work", "Home"]));
        let plan = value(&selection_detail_plan(selection, 1, 10, accounts));
        assert_eq!(plan["whoKind"], "many");
        let selection = r#"{"senders":["Ada","Grace"],"accounts":[1]}"#;
        let plan = value(&selection_detail_plan(selection, 1, 10, accounts));
        assert_eq!(plan["whoKind"], "join");
        assert_eq!(plan["senders"], json!(["Ada", "Grace"]));
    }

    #[test]
    fn list_end_and_empty_state_selection() {
        assert_eq!(list_end_state("end", "Show only", 5, false), "");
        assert_eq!(list_end_state("end", "", 5, false), "end");
        assert_eq!(list_end_state("loading", "", 0, false), "loading");
        assert_eq!(list_end_state("loading", "", 0, true), "");
        assert_eq!(list_end_state("loading", "", 5, false), "loading");
        assert_eq!(list_end_state("more", "", 0, false), "");
        assert_eq!(list_end_state("more", "", 5, false), "more");

        assert_eq!(
            empty_state_kind(true, false, false, false, false, false, false, false, false, false, false, false),
            "none"
        );
        assert_eq!(
            empty_state_kind(false, true, false, true, false, false, false, false, false, false, false, false),
            "none"
        );
        assert_eq!(
            empty_state_kind(false, true, true, true, false, false, false, false, false, false, false, false),
            "noMatches"
        );
        assert_eq!(
            empty_state_kind(false, false, false, true, false, false, false, false, false, false, false, false),
            "noMatches"
        );
        assert_eq!(
            empty_state_kind(false, false, false, true, true, false, false, false, false, false, false, false),
            "none"
        );
        assert_eq!(
            empty_state_kind(false, false, false, true, false, false, false, true, false, false, false, false),
            "none"
        );
        assert_eq!(
            empty_state_kind(false, false, false, true, false, false, false, true, false, true, false, false),
            "noMatches"
        );
        assert_eq!(
            empty_state_kind(false, false, false, false, false, false, false, false, false, false, true, false),
            "noMailYet"
        );
        assert_eq!(
            empty_state_kind(false, false, false, false, false, false, false, false, false, false, false, true),
            "noMailYet"
        );
        assert_eq!(
            empty_state_kind(false, false, false, false, false, false, false, false, false, false, false, false),
            "mailboxEmpty"
        );
    }

    #[test]
    fn search_status_and_offline_selection() {
        let plan = value(&search_status_plan(
            "Folder failed",
            true,
            true,
            r#"[{"state":"offline"}]"#,
            true,
        ));
        assert_eq!(plan["kind"], "folderError");
        assert_eq!(plan["text"], "Folder failed");
        let plan = value(&search_status_plan("", true, true, "[]", false));
        assert_eq!(plan["kind"], "prepareError");
        let plan = value(&search_status_plan("", false, true, "[]", false));
        assert_eq!(plan["kind"], "busy");
        let plan = value(&search_status_plan(
            "",
            false,
            false,
            r#"[{"state":"wait","name":"Work","retryAt":1234}]"#,
            true,
        ));
        assert_eq!(plan["kind"], "settled");
        assert_eq!(plan["capped"], true);
        assert_eq!(plan["issue"]["state"], "wait");
        assert_eq!(plan["issue"]["retryAt"], 1234);
        let plan = value(&search_status_plan("", false, false, "[]", false));
        assert_eq!(plan["issue"], Value::Null);

        assert!(search_offline(2, 0, r#"[{"state":"offline"}]"#, ""));
        assert!(search_offline(2, 0, "[]", "offline"));
        assert!(!search_offline(0, 0, r#"[{"state":"offline"}]"#, "offline"));
        assert!(!search_offline(2, 1, r#"[{"state":"offline"}]"#, "offline"));
        assert_eq!(searched_here_kind(1), "missing");
        assert_eq!(searched_here_kind(0), "complete");
        assert_eq!(
            search_sender_chip("a@example.com"),
            r#"from:"a@example.com""#
        );
        assert_eq!(search_sender_chip(""), "");
        assert_eq!(
            search_sender_chip(r#"a"b@example.com"#),
            r#"from:"ab@example.com""#
        );
    }

    #[test]
    fn list_and_outbox_states() {
        assert!(more_threads(false, false, ""));
        assert!(more_threads(false, false, "loading"));
        assert!(!more_threads(false, false, "end"));
        assert!(!more_threads(true, false, ""));
        assert!(!more_threads(false, true, ""));

        let state = value(&outbox_view_state("outbox", "", false));
        assert_eq!(state["outboxView"], true);
        assert_eq!(state["scheduledView"], false);
        let state = value(&outbox_view_state("scheduled", "", false));
        assert_eq!(state["outboxView"], true);
        assert_eq!(state["scheduledView"], true);
        let state = value(&outbox_view_state("outbox", "Folder", false));
        assert_eq!(state["outboxView"], false);
        let state = value(&outbox_view_state("outbox", "", true));
        assert_eq!(state["outboxView"], false);

        let outbox = r#"[
            {"id":1,"state":"failed"},
            {"id":2,"scheduled":true},
            {"id":3,"scheduled":false}
        ]"#;
        let items = value(&outbox_items(outbox, false));
        assert_eq!(items.as_array().unwrap().len(), 2);
        assert_eq!(items[0]["id"], 1);
        assert_eq!(items[1]["id"], 3);
        let items = value(&outbox_items(outbox, true));
        assert_eq!(items.as_array().unwrap().len(), 1);
        assert_eq!(items[0]["id"], 2);
        assert_eq!(outbox_items("not json", false), "[]");
        let items = value(&unscheduled_outbox(outbox));
        assert_eq!(items.as_array().unwrap().len(), 2);
        assert_eq!(unscheduled_outbox("null"), "[]");

        assert_eq!(pick_outbox_action(false, 0, -1), "none");
        assert_eq!(pick_outbox_action(true, 0, -1), "inbox");
        assert_eq!(pick_outbox_action(true, 2, -1), "selectFirst");
        assert_eq!(pick_outbox_action(true, 2, 2), "selectFirst");
        assert_eq!(pick_outbox_action(true, 2, 1), "none");
        assert_eq!(outbox_sidebar_count(3, 1), 2.0);
        assert_eq!(outbox_sidebar_count(1, 3), 0.0);
    }

    #[test]
    fn send_rows_freeze_and_timer_rules() {
        let rows = r#"{"1":{"status":"sending","live":true},"2":{"status":"sent","live":true}}"#;
        assert_eq!(send_rows(rows, false, 1.0), rows);
        let still = value(&send_rows(rows, true, 1.0));
        assert_eq!(still["1"]["status"], "sending");
        assert_eq!(still["1"]["live"], false);
        let still = value(&send_rows(rows, false, 0.0));
        assert_eq!(still["2"]["live"], false);
        assert_eq!(send_rows("[]", true, 0.0), "{}");

        assert!(send_rows_timer_running(false, false, rows));
        assert!(!send_rows_timer_running(true, false, rows));
        assert!(!send_rows_timer_running(false, true, rows));
        assert!(!send_rows_timer_running(false, false, r#"{"1":{"status":"sent"}}"#));
        assert!(!send_rows_timer_running(false, false, "[]"));
    }

    #[test]
    fn first_syncs_and_reader_state() {
        let syncs = r#"[{"id":1,"name":"Work"},{"id":2,"name":"Home"}]"#;
        assert_eq!(first_syncs(syncs, -1.0), r#"[{"id":1,"name":"Work"},{"id":2,"name":"Home"}]"#);
        assert_eq!(first_syncs(syncs, 2.0), r#"[{"id":2,"name":"Home"}]"#);
        assert_eq!(first_syncs(syncs, 3.0), "[]");

        let state = value(&reader_state(
            false, false, 0, 0, 0, false, true, false, false, false, false,
        ));
        assert_eq!(state["listEmpty"], true);
        assert_eq!(state["firstLoad"], true);
        assert_eq!(state["showPick"], true);
        assert_eq!(state["showWaiting"], false);
        let state = value(&reader_state(
            false, false, 0, 0, 0, false, true, false, false, true, false,
        ));
        assert_eq!(state["showAdded"], true);
        assert_eq!(state["showPick"], false);
        let state = value(&reader_state(
            false, false, 0, 0, 0, false, false, true, false, false, false,
        ));
        assert_eq!(state["listEmpty"], true);
        assert_eq!(state["showWaiting"], true);
        let state = value(&reader_state(
            true, false, 0, 0, 5, false, true, false, false, false, true,
        ));
        assert_eq!(state["listEmpty"], true);
        let state = value(&reader_state(
            false, true, 5, 2, 5, false, true, false, false, false, true,
        ));
        assert_eq!(state["listEmpty"], false);
        let state = value(&reader_state(
            false, false, 5, 2, 0, false, false, false, true, false, false,
        ));
        assert_eq!(state["listEmpty"], true);
        assert_eq!(state["firstLoad"], false);

        assert!(announce_added_needed("Work"));
        assert!(!announce_added_needed(""));
        assert!(sidebar_looking(
            true, true, true, "inbox", "", false, false, 1
        ));
        assert!(!sidebar_looking(
            true, true, true, "inbox", "", false, true, 0
        ));
        assert!(sidebar_looking(
            true, true, true, "inbox", "", false, true, 1
        ));
        assert!(!sidebar_looking(
            true, true, true, "archive", "", false, false, 1
        ));
    }

    #[test]
    fn draft_thread_and_sent_listing_plans() {
        let accounts = r#"[{"id":1},{"id":2}]"#;
        let plan = value(&show_draft_thread_plan(5.0, 1.0, accounts, 6.0, false, -1.0));
        assert_eq!(plan["allowed"], true);
        assert_eq!(plan["changed"], true);
        assert_eq!(plan["navigate"], true);
        let plan = value(&show_draft_thread_plan(5.0, 1.0, accounts, 5.0, false, -1.0));
        assert_eq!(plan["changed"], false);
        let plan = value(&show_draft_thread_plan(5.0, 1.0, accounts, 6.0, true, 1.0));
        assert_eq!(plan["navigate"], false);
        let plan = value(&show_draft_thread_plan(5.0, 1.0, accounts, 6.0, true, -1.0));
        assert_eq!(plan["navigate"], false);
        let plan = value(&show_draft_thread_plan(5.0, 1.0, accounts, 6.0, true, 2.0));
        assert_eq!(plan["navigate"], true);
        let plan = value(&show_draft_thread_plan(0.0, 1.0, accounts, 6.0, false, -1.0));
        assert_eq!(plan["allowed"], false);
        let plan = value(&show_draft_thread_plan(5.0, 9.0, accounts, 6.0, false, -1.0));
        assert_eq!(plan["allowed"], false);

        let done = r#"[{"id":11,"copy":{"thread":7}}]"#;
        let plan = value(&view_sent_listed_plan(
            done,
            r#"{"outbox":11,"listed":true}"#,
        ));
        assert_eq!(plan["proceed"], true);
        assert_eq!(plan["thread"], 7);
        let plan = value(&view_sent_listed_plan(
            done,
            r#"{"outbox":11,"listed":false}"#,
        ));
        assert_eq!(plan["proceed"], false);
        let plan = value(&view_sent_listed_plan(
            done,
            r#"{"outbox":12,"listed":true}"#,
        ));
        assert_eq!(plan["proceed"], false);
    }

    #[test]
    fn removal_next_prefers_held_then_later_then_earlier_rows() {
        let ids = "[10,20]";
        let list = "[1,2,10,3,20,4]";
        let positions = "[2,4]";
        assert_eq!(removal_next(ids, list, positions, 9.0, true, false, true), 9.0);
        assert_eq!(removal_next(ids, list, positions, 10.0, true, false, true), 4.0);
        assert_eq!(removal_next(ids, list, positions, 9.0, true, true, true), 4.0);
        assert_eq!(removal_next(ids, list, positions, 9.0, true, false, false), 4.0);
        let ids = "[10,20,3,4]";
        let positions = "[2,4,3,5]";
        assert_eq!(removal_next(ids, list, positions, -1.0, false, false, true), 2.0);
        let ids = "[10,20,4]";
        assert_eq!(removal_next(ids, list, "[2,4,5]", -1.0, false, false, true), 2.0);
        assert_eq!(removal_next("[1]", "[1,2]", "[0]", -1.0, false, false, true), 2.0);
    }
}
