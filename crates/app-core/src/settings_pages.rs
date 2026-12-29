//! Toolkit-free state and rules for `SettingsPages.qml`.
//!
//! QML keeps the visual tree, layouts, animations, loaders, dialogs, timers, focus calls,
//! localized sentences, QML object identity, bridge invocations and the actual property
//! mutations. This module owns the navigation stack plans, selection/derivation rules, AI page
//! state transitions, sign-in and account event decisions, health wording kinds, settings value
//! parsing and dialog/removal state.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

const SECTION_ACCOUNTS: i64 = 3;
const SECTION_IMPORT_EXPORT: i64 = 4;
const SECTION_AI: i64 = 8;

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn object(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_owned(), value);
    }
    Value::Object(map)
}

fn plan(updates: Value, actions: Vec<Value>) -> String {
    to_json(json!({ "updates": updates, "actions": actions }))
}

fn plan_json(updates: Vec<(&'static str, Value)>, actions: Vec<Value>) -> String {
    plan(object(updates), actions)
}

fn empty_plan() -> String {
    plan(json!({}), Vec::new())
}

fn array_of(text: &str) -> Vec<Value> {
    match parse(text) {
        Value::Array(items) => items,
        _ => Vec::new(),
    }
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|map| map.get(key))
}

fn get_str<'a>(value: &'a Value, key: &str) -> &'a str {
    get(value, key).and_then(Value::as_str).unwrap_or("")
}

fn get_bool(value: &Value, key: &str) -> bool {
    get(value, key).and_then(Value::as_bool).unwrap_or(false)
}

fn as_number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
        .or_else(|| value.as_u64().map(|n| n as f64))
}

fn get_number(value: &Value, key: &str) -> f64 {
    get(value, key).and_then(as_number).unwrap_or(0.0)
}

fn get_int(value: &Value, key: &str) -> i64 {
    get(value, key)
        .and_then(|item| {
            item.as_i64()
                .or_else(|| item.as_u64().map(|n| n as i64))
                .or_else(|| item.as_f64().map(|n| n.trunc() as i64))
        })
        .unwrap_or(0)
}

fn is_truthy(value: Option<&Value>) -> bool {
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

fn number_to_js_string(number: f64) -> String {
    if number.is_nan() {
        "NaN".into()
    } else if number == f64::INFINITY {
        "Infinity".into()
    } else if number == f64::NEG_INFINITY {
        "-Infinity".into()
    } else if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

/// JavaScript `String(value)` for a JSON value.
fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| number.as_u64().map(|n| n.to_string()))
            .or_else(|| number.as_f64().map(number_to_js_string))
            .unwrap_or_else(|| number.to_string()),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

fn js_number(value: &Value) -> Option<f64> {
    match value {
        Value::Null => Some(0.0),
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Value::Number(_) => as_number(value),
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Some(0.0)
            } else {
                match trimmed {
                    "Infinity" | "+Infinity" => Some(f64::INFINITY),
                    "-Infinity" => Some(f64::NEG_INFINITY),
                    "NaN" => Some(f64::NAN),
                    _ => trimmed.parse::<f64>().ok(),
                }
            }
        }
        _ => None,
    }
}

fn json_key(value: &Value) -> String {
    js_string(value)
}

fn parsed_or_string(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_owned()))
}

fn find_by_id(items: &[Value], id: f64) -> Option<Value> {
    items
        .iter()
        .find(|item| get(item, "id").and_then(as_number) == Some(id))
        .cloned()
}

fn account_by_id(accounts_json: &str, id: f64) -> Option<Value> {
    find_by_id(&array_of(accounts_json), id)
}

fn state_by_id(states_json: &str, id: f64) -> Option<Value> {
    find_by_id(&array_of(states_json), id)
}

/// The desktop's autostart entry changed while this profile is live and ready: follow it.
pub fn follow_login_item(
    live_profile: bool,
    background_ready: bool,
    notification_login: bool,
    system_login_item: bool,
) -> bool {
    live_profile && background_ready && notification_login != system_login_item
}

pub fn login_switch_enabled(live_profile: bool, background_ready: bool) -> bool {
    !live_profile || background_ready
}

pub fn login_switch_checked(enabled: bool, notification_login: bool, requested: bool) -> bool {
    if enabled { notification_login } else { requested }
}

/// `Agents.agentsJson` as a JSON array; invalid or missing input is an empty list.
pub fn agents_json(agents_json: &str) -> String {
    to_json(Value::Array(array_of(agents_json)))
}

/// The agent columns with each account's tone filled in (`{ tone: ... }` before the column's own
/// fields, as `Object.assign({ tone }, column)` does).
pub fn ai_columns_json(columns_json: &str, accounts_json: &str) -> String {
    let mut tones: HashMap<String, Value> = HashMap::new();
    for account in array_of(accounts_json) {
        if let Some(id) = get(&account, "id") {
            tones.insert(
                json_key(id),
                get(&account, "tone").cloned().unwrap_or(Value::Null),
            );
        }
    }
    let columns = array_of(columns_json)
        .into_iter()
        .map(|column| {
            let tone = get(&column, "id")
                .and_then(|id| tones.get(&json_key(id)))
                .filter(|value| !value.is_null())
                .cloned()
                .unwrap_or(json!(1));
            let mut map = Map::new();
            map.insert("tone".into(), tone);
            if let Value::Object(fields) = column {
                for (key, value) in fields {
                    map.insert(key, value);
                }
            }
            Value::Object(map)
        })
        .collect();
    to_json(Value::Array(columns))
}

pub fn agent_json(agents_json: &str, agent_id: f64) -> String {
    to_json(find_by_id(&array_of(agents_json), agent_id).unwrap_or(Value::Null))
}

pub fn account_json(accounts_json: &str, account_id: f64) -> String {
    to_json(account_by_id(accounts_json, account_id).unwrap_or(Value::Null))
}

pub fn account_state_json(states_json: &str, account_id: f64) -> String {
    to_json(state_by_id(states_json, account_id).unwrap_or(Value::Null))
}

pub fn sync_window(accounts_json: &str) -> String {
    let accounts = array_of(accounts_json);
    let Some(first) = accounts.first() else {
        return "14".into();
    };
    get(first, "syncWindow")
        .and_then(Value::as_str)
        .unwrap_or("14")
        .to_owned()
}

pub fn account_signing_in(signing_in: f64, account_id: f64) -> bool {
    signing_in >= 0.0 && signing_in == account_id
}

pub fn account_importing(importing_for: f64, account_id: f64) -> bool {
    importing_for >= 0.0 && importing_for == account_id
}

pub fn account_sign_in_expired(states_json: &str, account_id: f64) -> bool {
    state_by_id(states_json, account_id)
        .and_then(|state| get(&state, "state").and_then(Value::as_str).map(str::to_owned))
        .as_deref()
        == Some("signIn")
}

/// The page stack plan. Page keys are `list`, `section:N`, `account`, `agent`, `connect` and
/// `command`; QML maps them back to its page objects.
pub fn sync_stack_plan(state_json: &str) -> String {
    let state = parse(state_json);
    let narrow = get_bool(&state, "narrow");
    let list_open = get_bool(&state, "listOpen");
    let section_index = get_int(&state, "sectionIndex");
    let has_account = get_bool(&state, "hasAccount");
    let ai_view = get_str(&state, "aiView");
    let has_agent = get_bool(&state, "hasAgent");
    let has_command = get_bool(&state, "hasCommand");
    let was_narrow = get_bool(&state, "wasNarrow");
    let have: Vec<String> = get(&state, "have")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let page = format!("section:{section_index}");
    let mut want: Vec<String> = if narrow {
        if list_open {
            vec!["list".into()]
        } else {
            vec!["list".into(), page]
        }
    } else {
        vec![page]
    };
    let narrow_list = narrow && list_open;
    if section_index == SECTION_ACCOUNTS && has_account && !narrow_list {
        want.push("account".into());
    }
    if section_index == SECTION_AI && !narrow_list {
        let over = match ai_view {
            "agent" if has_agent => Some("agent"),
            "new" => Some("connect"),
            "command" if has_command => Some("command"),
            _ => None,
        };
        if let Some(over) = over {
            want.push(over.into());
        }
    }
    if want == have {
        return to_json(json!({
            "pages": want,
            "action": { "kind": "none" },
            "wasNarrow": was_narrow
        }));
    }
    let action = if narrow != was_narrow || have.is_empty() {
        "set"
    } else if want.len() == have.len() + 1 && want[..have.len()] == have[..] {
        "open"
    } else if want.len() + 1 == have.len() && have[..want.len()] == want[..] {
        "back"
    } else if want.len() == 1 {
        "show"
    } else {
        "set"
    };
    to_json(json!({
        "pages": want,
        "action": { "kind": action },
        "wasNarrow": narrow
    }))
}

/// A swipe took the top page off: bring the state in step with the stack.
pub fn swiped_back_plan(
    ai_view: &str,
    contains_agent: bool,
    contains_connect: bool,
    contains_command: bool,
    account_id: f64,
    contains_account: bool,
    narrow: bool,
    current_is_list: bool,
) -> String {
    let updates = if !ai_view.is_empty() && !(contains_agent || contains_connect || contains_command) {
        json!({ "aiView": "", "agentId": -1, "agentCommand": null })
    } else if account_id >= 0.0 && !contains_account {
        json!({ "accountId": -1 })
    } else if narrow && current_is_list {
        json!({ "listOpen": true })
    } else {
        json!({})
    };
    plan(updates, Vec::new())
}

pub fn open_section_plan(section_index: i64, importing: bool) -> String {
    if !(0..=10).contains(&section_index) {
        return to_json(json!({
            "valid": false,
            "scrollIndex": -1,
            "updates": {},
            "actions": []
        }));
    }
    to_json(json!({
        "valid": true,
        "scrollIndex": section_index,
        "updates": {
            "listOpen": false,
            "adding": false,
            "importingFile": section_index == SECTION_IMPORT_EXPORT && importing,
            "accountId": -1,
            "aiView": "",
            "agentId": -1,
            "agentCommand": null
        },
        "actions": []
    }))
}

pub fn open_agent_plan(agent_id: f64) -> String {
    plan_json(
        vec![("agentId", json!(agent_id)), ("aiView", json!("agent"))],
        vec![
            json!({ "kind": "scrollAgent" }),
            json!({ "kind": "clearActivity" }),
            json!({ "kind": "loadActivity", "id": agent_id, "limit": 4 }),
        ],
    )
}

pub fn connect_agent_plan() -> String {
    plan(
        json!({ "aiView": "new" }),
        vec![json!({ "kind": "resetConnect" })],
    )
}

pub fn close_ai_plan() -> String {
    plan(
        json!({ "aiView": "", "agentId": -1, "agentCommand": null }),
        Vec::new(),
    )
}

pub fn show_list_plan() -> String {
    plan(json!({ "accountId": -1, "listOpen": true }), Vec::new())
}

pub fn open_account_plan(current_account_id: f64, account_id: f64, states_json: &str) -> String {
    let mut actions = Vec::new();
    if current_account_id != account_id {
        actions.push(json!({ "kind": "clearFixStep" }));
    }
    actions.push(json!({ "kind": "scrollAccount" }));
    actions.push(json!({ "kind": "requestServices", "account": account_id }));
    actions.push(json!({ "kind": "clearBridgeFacts" }));
    if state_by_id(states_json, account_id)
        .and_then(|state| {
            get(&state, "fix")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .as_deref()
        == Some("bridgeCert")
    {
        actions.push(json!({ "kind": "requestBridgeCertificates", "account": account_id }));
    }
    plan(json!({ "accountId": account_id }), actions)
}

pub fn request_archive_plan(fresh: bool, account_id: f64, accounts_json: &str) -> String {
    let mut actions = Vec::new();
    if fresh {
        actions.push(json!({ "kind": "clearArchiveFacts" }));
    }
    if let Some(account) = account_by_id(accounts_json, account_id) {
        if is_truthy(get(&account, "archivePicker")) {
            let id = get(&account, "id").cloned().unwrap_or(json!(account_id));
            actions.push(json!({ "kind": "archiveFolders", "account": id }));
        }
    }
    plan(json!({}), actions)
}

pub fn request_bridge_plan(states_json: &str, account_id: f64) -> String {
    let mut actions = vec![json!({ "kind": "clearBridgeFacts" })];
    if state_by_id(states_json, account_id)
        .and_then(|state| {
            get(&state, "fix")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .as_deref()
        == Some("bridgeCert")
    {
        actions.push(json!({ "kind": "requestBridgeCertificates", "account": account_id }));
    }
    plan(json!({}), actions)
}

pub fn reconnect_plan(accounts_json: &str, account_id: f64, signing_in: f64) -> String {
    if signing_in >= 0.0 {
        return empty_plan();
    }
    let Some(account) = account_by_id(accounts_json, account_id) else {
        return empty_plan();
    };
    let sign_in = get_str(&account, "signIn");
    if !matches!(sign_in, "google" | "microsoft") {
        return empty_plan();
    }
    let id = get(&account, "id").cloned().unwrap_or(json!(account_id));
    plan_json(
        vec![("signingIn", id.clone())],
        vec![json!({ "kind": "reconnectAccount", "account": id })],
    )
}

/// `Sign in again` step for Google or Microsoft. The QML side opens URLs, resolves the fix card
/// and shows toasts; the core decides which of those happen.
#[allow(clippy::too_many_arguments)]
pub fn sign_in_step_plan(
    signing_in: f64,
    account: f64,
    state: &str,
    text: &str,
    url: &str,
    fix: &str,
    page_visible: bool,
    sign_in_button_visible: bool,
) -> String {
    if signing_in < 0.0 || account != signing_in {
        return empty_plan();
    }
    if state == "browser" {
        return plan_json(
            vec![("signInUrl", json!(url))],
            vec![json!({ "kind": "openUrl", "url": url })],
        );
    }
    if state == "waiting" {
        return plan(json!({ "signInWaiting": true }), Vec::new());
    }
    let updates = json!({ "signingIn": -1, "signInWaiting": false });
    if state == "cancelled" {
        return plan(updates, Vec::new());
    }
    let mut actions = Vec::new();
    if state == "refused" || (state == "done" && !fix.is_empty()) {
        let answered = if state == "done" { "done" } else { "refused" };
        actions.push(json!({ "kind": "fixAnswered", "state": answered }));
        if state == "refused" {
            return plan(updates, actions);
        }
    }
    actions.push(json!({
        "kind": "showToast",
        "message": text,
        "error": state != "done"
    }));
    if page_visible && sign_in_button_visible {
        actions.push(json!({ "kind": "focusSignIn" }));
    }
    plan(updates, actions)
}

#[allow(clippy::too_many_arguments)]
pub fn microsoft_sign_in_step_plan(
    signing_in: f64,
    account: f64,
    state: &str,
    json_text: &str,
    fix: &str,
    page_visible: bool,
    sign_in_button_visible: bool,
) -> String {
    let step = parse(json_text);
    let text = get_str(&step, "text").to_owned();
    let url = get_str(&step, "url").to_owned();
    sign_in_step_plan(
        signing_in,
        account,
        state,
        &text,
        &url,
        fix,
        page_visible,
        sign_in_button_visible,
    )
}

pub fn health_json(states_json: &str, id: f64) -> String {
    let state = state_by_id(states_json, id);
    let fix = state
        .as_ref()
        .map(|value| get_str(value, "fix"))
        .unwrap_or("");
    if !fix.is_empty()
        && matches!(
            fix,
            "outlookImap" | "fastmailPlan" | "adminConsent" | "bridgeCert"
        )
    {
        return to_json(json!({ "status": "error", "detail": fix }));
    }
    let name = state
        .as_ref()
        .map(|value| get_str(value, "state"))
        .unwrap_or("syncing");
    let (status, detail) = match name {
        "idle" => ("synced", "idle"),
        "offline" => ("error", "offline"),
        "busy" => ("error", "busy"),
        "signIn" => ("error", "signIn"),
        "failed" => ("error", "failed"),
        _ => ("syncing", "syncing"),
    };
    to_json(json!({ "status": status, "detail": detail }))
}

pub fn account_action(fix: &str, state: &str, sign_in: &str) -> &'static str {
    if fix == "bridgeCert" {
        "review"
    } else if !fix.is_empty() {
        "fix"
    } else if state == "signIn" && matches!(sign_in, "google" | "microsoft") {
        "signInAgain"
    } else {
        ""
    }
}

pub fn toast_style(error: bool) -> String {
    to_json(if error {
        json!({ "tone": "error", "icon": "alert" })
    } else {
        json!({ "tone": "", "icon": "check" })
    })
}

pub fn unsent_counted_plan(removing_json: &str, account: f64, outbox: i64, drafts: i64) -> String {
    let removing = parse(removing_json);
    if !removing.is_object() || get_number(&removing, "id") != account {
        return to_json(json!({ "apply": false }));
    }
    to_json(json!({
        "apply": true,
        "unsent": outbox,
        "localDrafts": drafts
    }))
}

pub fn account_removed_plan(
    removing_json: &str,
    account: f64,
    error: &str,
    account_id: f64,
) -> String {
    let removing = parse(removing_json);
    if !removing.is_object() || get_number(&removing, "id") != account {
        return to_json(json!({ "apply": false }));
    }
    let removed = error.is_empty();
    to_json(json!({
        "apply": true,
        "removed": removed,
        "name": get_str(&removing, "name"),
        "error": error,
        "clearAccountId": removed && account_id == account,
        "refreshSetup": removed
    }))
}

pub fn archive_folders_plan(account: f64, account_id: f64, json_text: &str) -> String {
    if account != account_id {
        return to_json(json!({ "apply": false, "facts": null }));
    }
    to_json(json!({ "apply": true, "facts": parse(json_text) }))
}

pub fn account_updated_plan(
    account: f64,
    error: &str,
    account_id: f64,
    importing_for: f64,
) -> String {
    let request_archive = account == account_id;
    let importing = account == importing_for;
    let updates = if importing {
        json!({ "importingFor": -1 })
    } else {
        json!({})
    };
    let mut actions = Vec::new();
    if request_archive {
        actions.push(json!({ "kind": "requestArchive", "fresh": false }));
    }
    if importing && error.is_empty() {
        actions.push(json!({
            "kind": "showToast",
            "toastKind": "gmailAddressesRead",
            "error": false
        }));
    } else if !error.is_empty() {
        actions.push(json!({
            "kind": "showToast",
            "message": error,
            "error": true
        }));
    }
    plan(updates, actions)
}

pub fn error_toast_plan(error: &str) -> String {
    if error.is_empty() {
        return empty_plan();
    }
    plan(
        json!({}),
        vec![json!({ "kind": "showToast", "message": error, "error": true })],
    )
}

pub fn fix_finished_plan(
    account: f64,
    state: &str,
    account_id: f64,
    fixing: &str,
    accounts_json: &str,
) -> String {
    let name = account_by_id(accounts_json, account)
        .map(|value| get_str(&value, "name").to_owned())
        .unwrap_or_default();
    let mut actions = Vec::new();
    if account == account_id {
        if state == "changed" {
            actions.push(json!({ "kind": "requestBridge" }));
        }
        actions.push(json!({ "kind": "fixAnswered", "state": state }));
    }
    if state == "done" {
        let toast_kind = if fixing == "adminConsent" {
            "adminConsentDone"
        } else {
            "done"
        };
        actions.push(json!({
            "kind": "showToast",
            "toastKind": toast_kind,
            "name": name,
            "error": false
        }));
    }
    plan(json!({ "fixing": "" }), actions)
}

pub fn bridge_certificates_plan(account: f64, account_id: f64, json_text: &str) -> String {
    if account != account_id {
        return to_json(json!({ "apply": false, "facts": null }));
    }
    to_json(json!({ "apply": true, "facts": parse(json_text) }))
}

pub fn services_ready_plan(account: f64, account_id: f64, json_text: &str) -> String {
    if account != account_id {
        return to_json(json!({ "apply": false, "calendars": 0 }));
    }
    let value = parse(json_text);
    let calendars = get(&value, "calendars")
        .map(|item| {
            if let Some(int) = item.as_i64() {
                json!(int)
            } else if let Some(number) = as_number(item) {
                json!(number)
            } else {
                json!(0)
            }
        })
        .unwrap_or(json!(0));
    to_json(json!({ "apply": true, "calendars": calendars }))
}

pub fn account_avatar_result_plan(
    account: f64,
    account_id: f64,
    ok: bool,
    message: &str,
) -> String {
    if account != account_id {
        return to_json(json!({ "apply": false }));
    }
    to_json(json!({
        "apply": true,
        "avatarFetching": false,
        "avatarNote": if ok { "" } else { message }
    }))
}

/// Settings values reloaded from the settings file after an agent or a Mailbox-file import wrote
/// them. The raw argument is JSON text from `JSON.stringify(value)` (or `String(...)` for
/// `undefined`), so these match the old `String(value) === "true"` and `Number(value)` rules.
pub fn parse_plain_text(raw_json: &str) -> bool {
    js_string(&parsed_or_string(raw_json)) == "true"
}

pub fn parse_undo_send(raw_json: &str) -> i64 {
    let value = parsed_or_string(raw_json);
    match js_number(&value) {
        Some(number) if number.is_finite() => number.trunc() as i64,
        _ => 0,
    }
}

pub fn parse_booking_notify(raw_json: &str) -> bool {
    js_string(&parsed_or_string(raw_json)) == "true"
}

pub fn undo_send_values() -> String {
    "[0,5,10,20,30]".into()
}

pub fn domains_placeholder(domains_json: &str) -> String {
    array_of(domains_json)
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn system_notifications(state: &str) -> String {
    match state {
        "ok" => to_json(json!({ "warning": false, "kind": "ok" })),
        "needsYou" => to_json(json!({ "warning": true, "kind": "needsYou" })),
        "unknown" => to_json(json!({ "warning": true, "kind": "unknown" })),
        _ => to_json(json!({ "warning": false, "kind": "other" })),
    }
}

pub fn sidebar_counts_value(value: &str) -> String {
    if value == "unread" { "unread" } else { "new" }.into()
}

pub fn match_html_mail_checked(raw: &str) -> bool {
    raw != "false"
}

pub fn sync_window_changed(current: &str, value: &str) -> bool {
    current != value
}

pub fn remove_details(unsent: i64, local_drafts: i64) -> String {
    let mut details = Vec::new();
    if unsent == 1 {
        details.push(json!({ "kind": "unsentOne" }));
    } else if unsent > 1 {
        details.push(json!({ "kind": "unsentMany", "count": unsent }));
    }
    if local_drafts == 1 {
        details.push(json!({ "kind": "draftsOne" }));
    } else if local_drafts > 1 {
        details.push(json!({ "kind": "draftsMany", "count": local_drafts }));
    }
    to_json(Value::Array(details))
}

pub fn account_notify_plan(account_json: &str, scope: &str, default_scope: &str) -> String {
    let account = parse(account_json);
    if account.is_object() && get(&account, "unified") == Some(&json!(false)) {
        return to_json(json!({ "kind": "off" }));
    }
    if scope == "same" {
        to_json(json!({ "kind": "default", "defaultScope": default_scope }))
    } else {
        to_json(json!({ "kind": "custom", "scope": scope }))
    }
}

pub fn account_drag_shown(
    visible: bool,
    is_accounts: bool,
    account_id: f64,
    adding: bool,
    narrow: bool,
    list_open: bool,
) -> bool {
    visible && is_accounts && account_id < 0.0 && !adding && !(narrow && list_open)
}

pub fn command_page_plan(
    agent_command_json: &str,
    agents_json: &str,
    executable: &str,
) -> String {
    let command = parse(agent_command_json);
    if !command.is_object() {
        return to_json(json!({
            "has": false,
            "name": "",
            "kind": "claude",
            "key": "",
            "plain": "",
            "connected": false
        }));
    }
    let name = get_str(&command, "name");
    let kind = get(&command, "kind")
        .and_then(Value::as_str)
        .unwrap_or("claude");
    let key = get_str(&command, "key");
    let connected = get(&command, "agent")
        .and_then(as_number)
        .and_then(|agent| find_by_id(&array_of(agents_json), agent))
        .map(|agent| get_bool(&agent, "connected"))
        .unwrap_or(false);
    to_json(json!({
        "has": true,
        "name": name,
        "kind": kind,
        "key": key,
        "plain": format!("{executable} mcp --key {key}"),
        "connected": connected
    }))
}

pub fn key_made_plan(
    pending_json: &str,
    agent: f64,
    key: &str,
    agents_json: &str,
) -> String {
    let pending = parse(pending_json);
    let known = find_by_id(&array_of(agents_json), agent);
    let (name, kind) = if pending.is_object() {
        (
            get_str(&pending, "name").to_owned(),
            get(&pending, "kind")
                .and_then(Value::as_str)
                .unwrap_or("claude")
                .to_owned(),
        )
    } else if let Some(known) = known {
        (
            get_str(&known, "name").to_owned(),
            get(&known, "kind")
                .and_then(Value::as_str)
                .unwrap_or("other")
                .to_owned(),
        )
    } else {
        (String::new(), "other".to_owned())
    };
    plan_json(
        vec![
            ("pendingCommand", Value::Null),
            (
                "agentCommand",
                json!({ "agent": agent, "name": name, "kind": kind, "key": key }),
            ),
            ("aiView", json!("command")),
            ("agentId", json!(-1)),
        ],
        vec![json!({ "kind": "prepareCommandPage" })],
    )
}

pub fn activity_ready_plan(agent: f64, agent_id: f64, json_text: &str) -> String {
    if agent != agent_id {
        return to_json(json!({ "apply": false, "activity": null }));
    }
    to_json(json!({ "apply": true, "activity": parse(json_text) }))
}

pub fn agent_failed_plan(text: &str) -> String {
    plan(
        json!({}),
        vec![
            json!({ "kind": "clearConnectMaking" }),
            json!({ "kind": "showToast", "message": text, "error": true }),
        ],
    )
}

pub fn agents_json_changed_plan(ai_view: &str, agent_id: f64, all_activity: bool) -> String {
    let reload = ai_view == "agent" && agent_id >= 0.0;
    to_json(json!({
        "reload": reload,
        "agent": agent_id,
        "limit": if all_activity { 500 } else { 4 }
    }))
}

pub fn agent_removed_plan(agent_json: &str, agent_id: f64) -> String {
    let agent = parse(agent_json);
    let name = if agent.is_object() {
        get_str(&agent, "name").to_owned()
    } else {
        String::new()
    };
    plan(
        json!({}),
        vec![
            json!({ "kind": "removeAgent", "agent": agent_id }),
            json!({ "kind": "closeAi" }),
            json!({
                "kind": "showToast",
                "toastKind": "agentRemoved",
                "name": name,
                "error": false
            }),
        ],
    )
}

pub fn agent_open_target_plan(target: &str) -> String {
    let kind = if target.starts_with("drf_") {
        "draft"
    } else if target.starts_with("evt_") {
        "event"
    } else {
        ""
    };
    let id = if kind.is_empty() { "" } else { &target[4..] };
    to_json(json!({ "kind": kind, "target": id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(text: &str) -> Value {
        parse(text)
    }

    fn action_kinds(plan_text: &str) -> Vec<String> {
        values(plan_text)["actions"]
            .as_array()
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|action| action.get("kind").and_then(Value::as_str))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn login_item_follows_only_live_ready_profiles_and_differs() {
        assert!(follow_login_item(true, true, false, true));
        assert!(!follow_login_item(true, true, true, true));
        assert!(!follow_login_item(false, true, false, true));
        assert!(!follow_login_item(true, false, false, true));
        assert!(login_switch_enabled(false, false));
        assert!(!login_switch_enabled(true, false));
        assert!(login_switch_checked(false, false, true));
        assert!(login_switch_checked(true, true, false));
        assert!(!login_switch_checked(true, false, true));
    }

    #[test]
    fn agents_json_normalizes_invalid_input() {
        assert_eq!(agents_json(""), "[]");
        assert_eq!(agents_json("not json"), "[]");
        assert_eq!(agents_json("{\"a\":1}"), "[]");
        assert_eq!(agents_json("[{\"id\":1}]"), "[{\"id\":1}]");
    }

    #[test]
    fn ai_columns_merges_tones_and_keeps_column_fields() {
        let result = values(&ai_columns_json(
            "[{\"id\":1,\"name\":\"Gmail\"},{\"id\":2,\"name\":\"Work\"},{\"id\":3,\"name\":\"Other\",\"tone\":9}]",
            "[{\"id\":1,\"tone\":4},{\"id\":2,\"tone\":null}]",
        ));
        assert_eq!(result[0]["tone"], 4);
        assert_eq!(result[0]["name"], "Gmail");
        assert_eq!(result[1]["tone"], 1);
        assert_eq!(result[2]["tone"], 9);
    }

    #[test]
    fn lookups_find_accounts_agents_and_states() {
        let accounts = "[{\"id\":1,\"name\":\"One\"},{\"id\":2,\"name\":\"Two\"}]";
        assert_eq!(values(&account_json(accounts, 2.0))["name"], "Two");
        assert_eq!(values(&account_json(accounts, 9.0)), Value::Null);
        let agents = "[{\"id\":4,\"name\":\"Claude Code\"}]";
        assert_eq!(values(&agent_json(agents, 4.0))["name"], "Claude Code");
        assert_eq!(values(&agent_json(agents, 5.0)), Value::Null);
        let states = "[{\"id\":1,\"state\":\"idle\",\"fix\":\"\"},{\"id\":2,\"state\":\"signIn\"}]";
        assert_eq!(values(&account_state_json(states, 1.0))["state"], "idle");
        assert_eq!(values(&account_state_json(states, 3.0)), Value::Null);
        assert!(account_sign_in_expired(states, 2.0));
        assert!(!account_sign_in_expired(states, 1.0));
        assert_eq!(sync_window("[]"), "14");
        assert_eq!(sync_window("[{\"syncWindow\":\"90\"}]"), "90");
        assert!(account_signing_in(2.0, 2.0));
        assert!(!account_signing_in(-1.0, -1.0));
        assert!(account_importing(2.0, 2.0));
        assert!(!account_importing(2.0, 1.0));
    }

    #[test]
    fn open_section_plan_sets_all_state_and_importing_flag() {
        let section = values(&open_section_plan(SECTION_IMPORT_EXPORT, true));
        assert_eq!(section["valid"], true);
        assert_eq!(section["scrollIndex"], 4);
        assert_eq!(section["updates"]["importingFile"], true);
        assert_eq!(section["updates"]["listOpen"], false);
        assert_eq!(section["updates"]["adding"], false);
        assert_eq!(section["updates"]["accountId"], -1);
        assert_eq!(section["updates"]["aiView"], "");
        assert_eq!(section["updates"]["agentId"], -1);
        assert!(section["updates"]["agentCommand"].is_null());
        assert_eq!(
            values(&open_section_plan(0, true))["updates"]["importingFile"],
            false
        );
        let invalid = values(&open_section_plan(99, true));
        assert_eq!(invalid["valid"], false);
        assert_eq!(invalid["updates"], json!({}));
    }

    #[test]
    fn navigation_actions_open_agent_connect_command_and_list() {
        let plan = values(&open_agent_plan(7.0));
        assert_eq!(plan["updates"]["agentId"], 7.0);
        assert_eq!(plan["updates"]["aiView"], "agent");
        assert_eq!(
            action_kinds(&open_agent_plan(7.0)),
            vec!["scrollAgent", "clearActivity", "loadActivity"]
        );
        let connect = values(&connect_agent_plan());
        assert_eq!(connect["updates"]["aiView"], "new");
        assert_eq!(action_kinds(&connect_agent_plan()), vec!["resetConnect"]);
        let close = values(&close_ai_plan());
        assert_eq!(close["updates"]["aiView"], "");
        assert_eq!(close["updates"]["agentId"], -1);
        assert!(close["updates"]["agentCommand"].is_null());
        let list = values(&show_list_plan());
        assert_eq!(list["updates"]["accountId"], -1);
        assert_eq!(list["updates"]["listOpen"], true);
    }

    #[allow(clippy::too_many_arguments)]
    fn stack_state(
        narrow: bool,
        list_open: bool,
        section: i64,
        has_account: bool,
        ai_view: &str,
        has_agent: bool,
        has_command: bool,
        was_narrow: bool,
        have: &[&str],
    ) -> String {
        to_json(json!({
            "narrow": narrow,
            "listOpen": list_open,
            "sectionIndex": section,
            "hasAccount": has_account,
            "aiView": ai_view,
            "hasAgent": has_agent,
            "hasCommand": has_command,
            "wasNarrow": was_narrow,
            "have": have
        }))
    }

    #[test]
    fn stack_plan_wide_and_narrow_pages() {
        let wide = values(&sync_stack_plan(&stack_state(
            false,
            false,
            0,
            false,
            "",
            false,
            false,
            false,
            &["section:0"],
        )));
        assert_eq!(wide["action"]["kind"], "none");
        assert_eq!(wide["wasNarrow"], false);

        let moved = values(&sync_stack_plan(&stack_state(
            false,
            false,
            3,
            true,
            "",
            false,
            false,
            false,
            &["section:3"],
        )));
        assert_eq!(moved["action"]["kind"], "open");
        assert_eq!(moved["pages"], json!(["section:3", "account"]));

        let wide_list = values(&sync_stack_plan(&stack_state(
            false,
            true,
            3,
            false,
            "",
            false,
            false,
            false,
            &["section:3"],
        )));
        assert_eq!(wide_list["action"]["kind"], "none");

        let narrow_list = values(&sync_stack_plan(&stack_state(
            true,
            true,
            3,
            true,
            "",
            false,
            false,
            false,
            &["section:3", "account"],
        )));
        assert_eq!(narrow_list["action"]["kind"], "set");
        assert_eq!(narrow_list["pages"], json!(["list"]));
        assert_eq!(narrow_list["wasNarrow"], true);

        let narrow_section = values(&sync_stack_plan(&stack_state(
            true,
            false,
            5,
            false,
            "",
            false,
            false,
            true,
            &["list"],
        )));
        assert_eq!(narrow_section["action"]["kind"], "open");
        assert_eq!(narrow_section["pages"], json!(["list", "section:5"]));

        let narrow_account = values(&sync_stack_plan(&stack_state(
            true,
            false,
            3,
            true,
            "",
            false,
            false,
            true,
            &["list", "section:3"],
        )));
        assert_eq!(narrow_account["action"]["kind"], "open");
        assert_eq!(
            narrow_account["pages"],
            json!(["list", "section:3", "account"])
        );

        let back = values(&sync_stack_plan(&stack_state(
            true,
            true,
            3,
            false,
            "",
            false,
            false,
            true,
            &["list", "section:3"],
        )));
        assert_eq!(back["action"]["kind"], "back");
        assert_eq!(back["pages"], json!(["list"]));

        let show = values(&sync_stack_plan(&stack_state(
            false,
            false,
            2,
            false,
            "",
            false,
            false,
            false,
            &["list", "section:3"],
        )));
        assert_eq!(show["action"]["kind"], "show");
        assert_eq!(show["pages"], json!(["section:2"]));
    }

    #[test]
    fn stack_plan_ai_overlays_and_width_reset() {
        let agent = values(&sync_stack_plan(&stack_state(
            false,
            false,
            8,
            false,
            "agent",
            true,
            false,
            false,
            &["section:8"],
        )));
        assert_eq!(agent["action"]["kind"], "open");
        assert_eq!(agent["pages"], json!(["section:8", "agent"]));
        let no_agent = values(&sync_stack_plan(&stack_state(
            false,
            false,
            8,
            false,
            "agent",
            false,
            false,
            false,
            &["section:8"],
        )));
        assert_eq!(no_agent["action"]["kind"], "none");
        let connect = values(&sync_stack_plan(&stack_state(
            false,
            false,
            8,
            false,
            "new",
            false,
            false,
            false,
            &["section:8"],
        )));
        assert_eq!(connect["pages"], json!(["section:8", "connect"]));
        let command = values(&sync_stack_plan(&stack_state(
            false,
            false,
            8,
            false,
            "command",
            false,
            false,
            false,
            &["section:8"],
        )));
        assert_eq!(command["action"]["kind"], "none");
        let command_ready = values(&sync_stack_plan(&stack_state(
            false,
            false,
            8,
            false,
            "command",
            false,
            true,
            false,
            &["section:8", "connect"],
        )));
        assert_eq!(command_ready["action"]["kind"], "set");
        assert_eq!(command_ready["pages"], json!(["section:8", "command"]));
        let width_reset = values(&sync_stack_plan(&stack_state(
            false,
            true,
            3,
            true,
            "",
            false,
            false,
            true,
            &["list", "section:3"],
        )));
        assert_eq!(width_reset["action"]["kind"], "set");
    }

    #[test]
    fn swiped_back_plan_repairs_ai_account_and_list_state() {
        assert_eq!(
            values(&swiped_back_plan("agent", false, false, false, -1.0, false, false, false))
                ["updates"]["aiView"],
            ""
        );
        assert_eq!(
            values(&swiped_back_plan("agent", true, false, false, 2.0, false, false, false))
                ["updates"]["accountId"],
            -1
        );
        assert_eq!(
            values(&swiped_back_plan("", false, false, false, -1.0, false, true, true))
                ["updates"]["listOpen"],
            true
        );
        assert_eq!(
            values(&swiped_back_plan("", false, false, false, -1.0, false, false, false))
                ["updates"],
            json!({})
        );
    }

    #[test]
    fn open_account_plan_clears_fix_and_requests_services_and_bridge() {
        let states = "[{\"id\":2,\"fix\":\"bridgeCert\"}]";
        let plan = values(&open_account_plan(1.0, 2.0, states));
        assert_eq!(plan["updates"]["accountId"], 2.0);
        assert_eq!(
            action_kinds(&open_account_plan(1.0, 2.0, states)),
            vec![
                "clearFixStep",
                "scrollAccount",
                "requestServices",
                "clearBridgeFacts",
                "requestBridgeCertificates"
            ]
        );
        let same = values(&open_account_plan(2.0, 2.0, "[]"));
        assert_eq!(
            action_kinds(&open_account_plan(2.0, 2.0, "[]")),
            vec!["scrollAccount", "requestServices", "clearBridgeFacts"]
        );
        assert_eq!(same["actions"][1]["account"], 2.0);
    }

    #[test]
    fn archive_and_bridge_request_guards() {
        let accounts = "[{\"id\":2,\"archivePicker\":true}]";
        let plan = values(&request_archive_plan(true, 2.0, accounts));
        assert_eq!(
            action_kinds(&request_archive_plan(true, 2.0, accounts)),
            vec!["clearArchiveFacts", "archiveFolders"]
        );
        assert_eq!(plan["actions"][1]["account"], 2.0);
        let no_picker = values(&request_archive_plan(false, 2.0, "[{\"id\":2}]"));
        assert!(no_picker["actions"].as_array().unwrap().is_empty());

        let states = "[{\"id\":2,\"fix\":\"bridgeCert\"}]";
        assert_eq!(
            action_kinds(&request_bridge_plan(states, 2.0)),
            vec!["clearBridgeFacts", "requestBridgeCertificates"]
        );
        assert_eq!(
            action_kinds(&request_bridge_plan(states, 1.0)),
            vec!["clearBridgeFacts"]
        );
    }

    #[test]
    fn reconnect_accepts_browser_accounts_when_idle() {
        let accounts = "[{\"id\":1,\"signIn\":\"google\"},{\"id\":2,\"signIn\":\"password\"}]";
        let plan = values(&reconnect_plan(accounts, 1.0, -1.0));
        assert_eq!(plan["updates"]["signingIn"], 1.0);
        assert_eq!(
            action_kinds(&reconnect_plan(accounts, 1.0, -1.0)),
            vec!["reconnectAccount"]
        );
        assert_eq!(
            action_kinds(&reconnect_plan(accounts, 1.0, 1.0)),
            Vec::<String>::new()
        );
        assert_eq!(
            action_kinds(&reconnect_plan(accounts, 2.0, -1.0)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn sign_in_steps_cover_browser_wait_cancel_refuse_done_and_focus() {
        let browser = values(&sign_in_step_plan(
            1.0, 1.0, "browser", "", "https://x", "", true, true,
        ));
        assert_eq!(browser["updates"]["signInUrl"], "https://x");
        assert_eq!(action_kinds(&to_json(browser)), vec!["openUrl"]);
        let waiting = values(&sign_in_step_plan(1.0, 1.0, "waiting", "", "", "", true, true));
        assert_eq!(waiting["updates"]["signInWaiting"], true);
        let cancel = values(&sign_in_step_plan(
            1.0, 1.0, "cancelled", "", "", "", true, true,
        ));
        assert_eq!(cancel["updates"]["signingIn"], -1);
        assert_eq!(cancel["updates"]["signInWaiting"], false);
        assert!(cancel["actions"].as_array().unwrap().is_empty());

        let refused = values(&sign_in_step_plan(
            1.0,
            1.0,
            "refused",
            "no",
            "",
            "adminConsent",
            true,
            true,
        ));
        assert_eq!(
            action_kinds(&to_json(refused.clone())),
            vec!["fixAnswered"]
        );
        assert_eq!(refused["actions"][0]["state"], "refused");

        let done_fix = values(&sign_in_step_plan(
            1.0,
            1.0,
            "done",
            "ok",
            "",
            "adminConsent",
            true,
            true,
        ));
        assert_eq!(
            action_kinds(&to_json(done_fix.clone())),
            vec!["fixAnswered", "showToast", "focusSignIn"]
        );
        assert_eq!(done_fix["actions"][1]["error"], false);

        let done_hidden = values(&sign_in_step_plan(
            1.0, 1.0, "done", "ok", "", "", false, false,
        ));
        assert_eq!(action_kinds(&to_json(done_hidden)), vec!["showToast"]);
        let failed_hidden = values(&sign_in_step_plan(
            1.0, 1.0, "failed", "bad", "", "", false, false,
        ));
        assert_eq!(failed_hidden["actions"][0]["error"], true);
        let wrong_account = values(&sign_in_step_plan(
            1.0, 2.0, "waiting", "", "", "", true, true,
        ));
        assert_eq!(wrong_account["updates"], json!({}));
        let microsoft = values(&microsoft_sign_in_step_plan(
            1.0,
            1.0,
            "browser",
            "{\"text\":\"hi\",\"url\":\"https://ms\"}",
            "",
            true,
            true,
        ));
        assert_eq!(microsoft["updates"]["signInUrl"], "https://ms");
    }

    #[test]
    fn health_and_actions_follow_fix_then_state() {
        let states = "[{\"id\":1,\"fix\":\"bridgeCert\",\"state\":\"busy\"},{\"id\":2,\"state\":\"idle\"},{\"id\":3,\"state\":\"offline\"},{\"id\":4,\"state\":\"busy\"},{\"id\":5,\"state\":\"signIn\"},{\"id\":6,\"state\":\"failed\"},{\"id\":7,\"state\":\"unknown\"}]";
        assert_eq!(
            values(&health_json(states, 1.0)),
            json!({"status":"error","detail":"bridgeCert"})
        );
        assert_eq!(
            values(&health_json(states, 2.0)),
            json!({"status":"synced","detail":"idle"})
        );
        assert_eq!(
            values(&health_json(states, 3.0)),
            json!({"status":"error","detail":"offline"})
        );
        assert_eq!(
            values(&health_json(states, 4.0)),
            json!({"status":"error","detail":"busy"})
        );
        assert_eq!(
            values(&health_json(states, 5.0)),
            json!({"status":"error","detail":"signIn"})
        );
        assert_eq!(
            values(&health_json(states, 6.0)),
            json!({"status":"error","detail":"failed"})
        );
        assert_eq!(
            values(&health_json(states, 7.0)),
            json!({"status":"syncing","detail":"syncing"})
        );
        assert_eq!(
            values(&health_json("[]", 1.0)),
            json!({"status":"syncing","detail":"syncing"})
        );
        assert_eq!(account_action("bridgeCert", "signIn", "google"), "review");
        assert_eq!(account_action("adminConsent", "busy", "microsoft"), "fix");
        assert_eq!(account_action("", "signIn", "google"), "signInAgain");
        assert_eq!(account_action("", "signIn", "password"), "");
        assert_eq!(account_action("", "idle", "google"), "");
        assert_eq!(
            values(&toast_style(true)),
            json!({"tone":"error","icon":"alert"})
        );
        assert_eq!(
            values(&toast_style(false)),
            json!({"tone":"","icon":"check"})
        );
    }

    #[test]
    fn removal_plans_guard_identity_and_report_actions() {
        let removing = "{\"id\":2,\"name\":\"Work\"}";
        let unsent = values(&unsent_counted_plan(removing, 2.0, 1, 2));
        assert_eq!(unsent, json!({"apply":true,"unsent":1,"localDrafts":2}));
        assert_eq!(
            values(&unsent_counted_plan(removing, 1.0, 1, 2))["apply"],
            false
        );
        assert_eq!(
            values(&unsent_counted_plan("null", 2.0, 1, 2))["apply"],
            false
        );

        let removed = values(&account_removed_plan(removing, 2.0, "", 2.0));
        assert_eq!(removed["apply"], true);
        assert_eq!(removed["removed"], true);
        assert_eq!(removed["name"], "Work");
        assert_eq!(removed["clearAccountId"], true);
        assert_eq!(removed["refreshSetup"], true);
        let failed = values(&account_removed_plan(removing, 2.0, "no", 2.0));
        assert_eq!(failed["removed"], false);
        assert_eq!(failed["clearAccountId"], false);
        assert_eq!(failed["refreshSetup"], false);
        assert_eq!(failed["error"], "no");
        assert_eq!(
            values(&account_removed_plan(removing, 1.0, "", 2.0))["apply"],
            false
        );

        let details = values(&remove_details(1, 2));
        assert_eq!(
            details,
            json!([
                {"kind":"unsentOne"},
                {"kind":"draftsMany","count":2}
            ])
        );
        let both = values(&remove_details(3, 4));
        assert_eq!(both[0], json!({"kind":"unsentMany","count":3}));
        assert_eq!(both[1], json!({"kind":"draftsMany","count":4}));
        assert_eq!(values(&remove_details(0, 0)), json!([]));
        assert_eq!(
            values(&remove_details(1, 1)),
            json!([{"kind":"unsentOne"},{"kind":"draftsOne"}])
        );
    }

    #[test]
    fn account_events_select_current_account_and_payloads() {
        let updated = values(&account_updated_plan(1.0, "", 1.0, 2.0));
        assert_eq!(updated["updates"], json!({}));
        assert_eq!(action_kinds(&to_json(updated)), vec!["requestArchive"]);
        let gmail = values(&account_updated_plan(2.0, "", 1.0, 2.0));
        assert_eq!(gmail["updates"], json!({"importingFor":-1}));
        assert_eq!(gmail["actions"][0]["toastKind"], "gmailAddressesRead");
        let err = values(&account_updated_plan(2.0, "bad", 1.0, 2.0));
        assert_eq!(err["actions"][0]["message"], "bad");
        assert_eq!(err["actions"][0]["error"], true);
        assert_eq!(action_kinds(&error_toast_plan("")), Vec::<String>::new());
        assert_eq!(action_kinds(&error_toast_plan("boom")), vec!["showToast"]);

        let fix = values(&fix_finished_plan(
            2.0,
            "changed",
            2.0,
            "adminConsent",
            "[{\"id\":2,\"name\":\"Work\"}]",
        ));
        assert_eq!(fix["updates"], json!({"fixing":""}));
        assert_eq!(
            action_kinds(&to_json(fix)),
            vec!["requestBridge", "fixAnswered"]
        );
        let done = values(&fix_finished_plan(
            2.0,
            "done",
            1.0,
            "adminConsent",
            "[{\"id\":2,\"name\":\"Work\"}]",
        ));
        assert_eq!(done["actions"][0]["toastKind"], "adminConsentDone");
        assert_eq!(done["actions"][0]["name"], "Work");
        let plain_done = values(&fix_finished_plan(2.0, "done", 2.0, "", "[]"));
        assert_eq!(
            action_kinds(&to_json(plain_done.clone())),
            vec!["fixAnswered", "showToast"]
        );
        assert_eq!(plain_done["actions"][1]["toastKind"], "done");

        let facts = values(&archive_folders_plan(
            1.0,
            1.0,
            "{\"automatic\":\"Archive\"}",
        ));
        assert_eq!(facts["apply"], true);
        assert_eq!(facts["facts"]["automatic"], "Archive");
        assert_eq!(values(&archive_folders_plan(1.0, 2.0, "{}"))["apply"], false);
        assert_eq!(
            values(&bridge_certificates_plan(1.0, 1.0, "{\"was\":1}"))["apply"],
            true
        );
        assert_eq!(
            values(&bridge_certificates_plan(1.0, 2.0, "{}"))["apply"],
            false
        );
        let services = values(&services_ready_plan(1.0, 1.0, "{\"calendars\":2}"));
        assert_eq!(services["apply"], true);
        assert_eq!(services["calendars"], 2);
        assert_eq!(
            values(&services_ready_plan(1.0, 2.0, "{\"calendars\":2}"))["apply"],
            false
        );
        let avatar = values(&account_avatar_result_plan(1.0, 1.0, false, "bad"));
        assert_eq!(avatar["apply"], true);
        assert_eq!(avatar["avatarFetching"], false);
        assert_eq!(avatar["avatarNote"], "bad");
        assert_eq!(
            values(&account_avatar_result_plan(1.0, 2.0, true, ""))["apply"],
            false
        );
    }

    #[test]
    fn settings_value_parsing_matches_qml_rules() {
        assert!(parse_plain_text("true"));
        assert!(parse_plain_text("\"true\""));
        assert!(!parse_plain_text("false"));
        assert!(!parse_plain_text("\"false\""));
        assert!(!parse_plain_text("1"));
        assert!(!parse_plain_text("undefined"));
        assert!(!parse_plain_text("null"));
        assert_eq!(parse_undo_send("5"), 5);
        assert_eq!(parse_undo_send("\"10\""), 10);
        assert_eq!(parse_undo_send("\" 20 \""), 20);
        assert_eq!(parse_undo_send("true"), 1);
        assert_eq!(parse_undo_send("false"), 0);
        assert_eq!(parse_undo_send("null"), 0);
        assert_eq!(parse_undo_send("\"\""), 0);
        assert_eq!(parse_undo_send("\"nope\""), 0);
        assert_eq!(parse_undo_send("10.9"), 10);
        assert!(parse_booking_notify("true"));
        assert!(!parse_booking_notify("false"));
        assert_eq!(undo_send_values(), "[0,5,10,20,30]");
        assert_eq!(
            domains_placeholder("[\"example.com\",\"work.test\"]"),
            "example.com, work.test"
        );
        assert_eq!(domains_placeholder("null"), "");
        assert_eq!(sidebar_counts_value("unread"), "unread");
        assert_eq!(sidebar_counts_value("new"), "new");
        assert_eq!(sidebar_counts_value("other"), "new");
        assert!(match_html_mail_checked("true"));
        assert!(match_html_mail_checked("undefined"));
        assert!(!match_html_mail_checked("false"));
        assert!(sync_window_changed("14", "90"));
        assert!(!sync_window_changed("14", "14"));
    }

    #[test]
    fn notifications_and_account_display_kinds() {
        assert_eq!(
            values(&system_notifications("ok")),
            json!({"warning":false,"kind":"ok"})
        );
        assert_eq!(
            values(&system_notifications("needsYou")),
            json!({"warning":true,"kind":"needsYou"})
        );
        assert_eq!(
            values(&system_notifications("unknown")),
            json!({"warning":true,"kind":"unknown"})
        );
        assert_eq!(
            values(&system_notifications("unsupported")),
            json!({"warning":false,"kind":"other"})
        );
        assert_eq!(
            values(&account_notify_plan(
                "{\"unified\":false}",
                "all",
                "people"
            )),
            json!({"kind":"off"})
        );
        assert_eq!(
            values(&account_notify_plan("null", "same", "people")),
            json!({"kind":"default","defaultScope":"people"})
        );
        assert_eq!(
            values(&account_notify_plan(
                "{\"unified\":true}",
                "nothing",
                "people"
            )),
            json!({"kind":"custom","scope":"nothing"})
        );
        assert!(account_drag_shown(true, true, -1.0, false, false, false));
        assert!(!account_drag_shown(true, true, -1.0, false, true, true));
        assert!(!account_drag_shown(true, false, -1.0, false, false, false));
        assert!(!account_drag_shown(true, true, 1.0, false, false, false));
    }

    #[test]
    fn command_page_and_agent_events() {
        let agents = "[{\"id\":4,\"name\":\"Claude Code\",\"connected\":true}]";
        let command = values(&command_page_plan(
            "{\"agent\":4,\"name\":\"Claude Code\",\"kind\":\"claude\",\"key\":\"hbk_x\"}",
            agents,
            "/usr/bin/mailbox",
        ));
        assert_eq!(command["has"], true);
        assert_eq!(command["name"], "Claude Code");
        assert_eq!(command["kind"], "claude");
        assert_eq!(command["plain"], "/usr/bin/mailbox mcp --key hbk_x");
        assert_eq!(command["connected"], true);
        let missing = values(&command_page_plan("null", agents, "/usr/bin/mailbox"));
        assert_eq!(missing["has"], false);
        assert_eq!(missing["kind"], "claude");
        assert_eq!(missing["plain"], "");
        let other = values(&command_page_plan(
            "{\"agent\":9,\"name\":\"Other\",\"kind\":\"other\",\"key\":\"k\"}",
            agents,
            "mailbox",
        ));
        assert_eq!(other["connected"], false);

        let key = values(&key_made_plan("null", 4.0, "hbk_new", agents));
        assert_eq!(key["updates"]["pendingCommand"], Value::Null);
        assert_eq!(key["updates"]["agentCommand"]["name"], "Claude Code");
        assert_eq!(key["updates"]["agentCommand"]["kind"], "other");
        assert_eq!(key["updates"]["aiView"], "command");
        assert_eq!(key["updates"]["agentId"], -1);
        assert_eq!(action_kinds(&to_json(key)), vec!["prepareCommandPage"]);
        let pending = values(&key_made_plan(
            "{\"name\":\"Cursor\",\"kind\":\"other\"}",
            9.0,
            "hbk",
            agents,
        ));
        assert_eq!(pending["updates"]["agentCommand"]["name"], "Cursor");
        assert_eq!(pending["updates"]["agentCommand"]["kind"], "other");

        let activity = values(&activity_ready_plan(4.0, 4.0, "[{\"id\":1}]"));
        assert_eq!(activity["apply"], true);
        assert_eq!(activity["activity"][0]["id"], 1);
        assert_eq!(values(&activity_ready_plan(4.0, 5.0, "[]"))["apply"], false);
        let changed = values(&agents_json_changed_plan("agent", 4.0, true));
        assert_eq!(changed["reload"], true);
        assert_eq!(changed["limit"], 500);
        assert_eq!(
            values(&agents_json_changed_plan("new", 4.0, false))["reload"],
            false
        );
        assert_eq!(
            action_kinds(&agent_failed_plan("bad")),
            vec!["clearConnectMaking", "showToast"]
        );
        assert_eq!(values(&agent_failed_plan("bad"))["actions"][1]["message"], "bad");
        let removed = values(&agent_removed_plan("{\"name\":\"Claude Code\"}", 4.0));
        assert_eq!(
            action_kinds(&to_json(removed.clone())),
            vec!["removeAgent", "closeAi", "showToast"]
        );
        assert_eq!(removed["actions"][0]["agent"], 4.0);
        assert_eq!(removed["actions"][2]["name"], "Claude Code");
        assert_eq!(removed["actions"][2]["toastKind"], "agentRemoved");
        let no_agent = values(&agent_removed_plan("null", -1.0));
        assert_eq!(no_agent["actions"][2]["name"], "");
        assert_eq!(
            values(&agent_open_target_plan("drf_abc")),
            json!({"kind":"draft","target":"abc"})
        );
        assert_eq!(
            values(&agent_open_target_plan("evt_12")),
            json!({"kind":"event","target":"12"})
        );
        assert_eq!(
            values(&agent_open_target_plan("other")),
            json!({"kind":"","target":""})
        );
    }
}
