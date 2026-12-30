//! Toolkit-free state and rules for `AccountPage.qml`.
//!
//! The account page's provider/account classification, mark and color maps, name-edit validation,
//! sync/fix state transitions, fix and bridge card action rules, service/status kinds, archive
//! folder choices and avatar fetch reset live here. QML keeps the item tree, layouts, animations,
//! loaders, dialogs, timers, focus calls, localized sentences and imperative UI actions. Functions
//! take primitive values or JSON text and return decisions, kinds or plans (`{ updates/fields,
//! actions }`). Localized text stays in QML through the returned kinds and labels.

use std::collections::HashMap;

use serde_json::{Value, json};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|map| map.get(key))
}

fn get_str<'a>(value: &'a Value, key: &str) -> &'a str {
    get(value, key).and_then(Value::as_str).unwrap_or("")
}

fn as_number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
        .or_else(|| value.as_u64().map(|n| n as f64))
}

fn number_to_text(number: f64) -> String {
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

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| number.as_u64().map(|n| n.to_string()))
            .or_else(|| number.as_f64().map(number_to_text))
            .unwrap_or_else(|| number.to_string()),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() {
                    String::new()
                } else {
                    js_string(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

fn nullish_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(value) => js_string(value),
    }
}

fn text_field(value: &Value, key: &str) -> String {
    nullish_text(get(value, key))
}

fn truthy(value: Option<&Value>) -> bool {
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

fn truthy_field(value: &Value, key: &str) -> bool {
    truthy(get(value, key))
}

fn blocked_from(sync: &Value) -> Value {
    match get(sync, "blocked") {
        Some(value) if value.is_object() => value.clone(),
        _ => json!({}),
    }
}

fn blocked_has(sync: &Value, key: &str) -> bool {
    get(sync, "blocked")
        .and_then(Value::as_object)
        .is_some_and(|map| map.contains_key(key))
}

fn provider_kind(provider: &str) -> &'static str {
    match provider {
        "google" => "google",
        "microsoft" => "microsoft",
        "fastmail" => "fastmail",
        "icloud" => "icloud",
        "yahoo" => "yahoo",
        "proton" => "proton",
        _ => "imap",
    }
}

/// Provider/sign-in flags and the account's display choices.
pub fn account_kind(account_json: &str) -> String {
    let account = parse(account_json);
    let sign_in = get_str(&account, "signIn");
    let google = sign_in == "google";
    let microsoft = sign_in == "microsoft";
    let proton = get_str(&account, "provider") == "proton";
    let imap = !google && !microsoft && !proton;
    let unified = match get(&account, "unified") {
        None | Some(Value::Null) => true,
        Some(value) => truthy(Some(value)),
    };
    let archive_picker = matches!(get(&account, "archivePicker"), Some(Value::Bool(true)));
    to_json(json!({
        "google": google,
        "microsoft": microsoft,
        "proton": proton,
        "imap": imap,
        "providerKind": provider_kind(get_str(&account, "provider")),
        "archivePicker": archive_picker,
        "unified": unified
    }))
}

/// The mark the page heading shows: photo, icon or first letter.
pub fn account_mark(account_json: &str) -> String {
    let account = parse(account_json);
    let avatar = text_field(&account, "avatar");
    let icon_path = text_field(&account, "iconPath");
    let has_avatar = !avatar.is_empty();
    let has_icon = !icon_path.is_empty();
    let letter = match get(&account, "letter") {
        None | Some(Value::Null) => {
            let name = text_field(&account, "name");
            name.chars()
                .next()
                .map(|ch| ch.to_uppercase().collect::<String>())
                .unwrap_or_default()
        }
        Some(value) => js_string(value),
    };
    to_json(json!({
        "hasAvatar": has_avatar,
        "showIcon": !has_avatar && has_icon,
        "showLetter": !has_avatar && !has_icon,
        "letter": letter
    }))
}

/// The other accounts' colors and marks, for the swatches' tooltips.
pub fn used_marks(accounts_json: &str, account_id: f64) -> String {
    let accounts = parse(accounts_json);
    let items = accounts.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut used_by = serde_json::Map::new();
    let mut used_marks = serde_json::Map::new();
    for account in items {
        let same_id = get(account, "id")
            .and_then(as_number)
            .is_some_and(|id| id == account_id);
        if same_id {
            continue;
        }
        let key = match get(account, "tone") {
            None => "undefined".to_owned(),
            Some(value) => js_string(value),
        };
        used_by.insert(key.clone(), json!(text_field(account, "name")));
        used_marks.insert(
            key,
            json!({
                "iconPath": text_field(account, "iconPath"),
                "letter": text_field(account, "letter")
            }),
        );
    }
    to_json(json!({
        "usedBy": Value::Object(used_by),
        "usedMarks": Value::Object(used_marks)
    }))
}

/// "graduation-cap" reads "Graduation cap"; a version suffix goes.
pub fn icon_label(name: &str) -> String {
    let words = name
        .split('-')
        .filter(|word| !(!word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit())))
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = words.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let upper = first.to_uppercase().collect::<String>();
    format!("{upper}{}", chars.as_str())
}

/// The result of saving the account name field: refuse, put the saved name back, save or no
/// change.
pub fn commit_name(text: &str, saved_name: &str, enter: bool) -> String {
    let name = text.trim();
    let action = if name.is_empty() {
        if enter { "error" } else { "restore" }
    } else if name != saved_name {
        "save"
    } else {
        "none"
    };
    to_json(json!({ "action": action, "name": name }))
}

pub fn restore_name(saved_name: &str) -> String {
    to_json(json!({ "text": saved_name, "error": "" }))
}

pub fn name_error_clears(text: &str) -> bool {
    !text.trim().is_empty()
}

pub fn name_escape_accepts(text: &str, saved_name: &str, error: &str) -> bool {
    text != saved_name || !error.is_empty()
}

pub fn avatar_reset() -> String {
    to_json(json!({ "avatarFetching": false, "avatarNote": "" }))
}

/// The sync state fields the account page derives.
pub fn sync_facts(sync_json: &str) -> String {
    let sync = parse(sync_json);
    let live_fix = get_str(&sync, "fix").to_owned();
    let blocked = blocked_from(&sync);
    let graph_send = matches!(get(&sync, "graphSend"), Some(Value::Bool(true)));
    let declined = matches!(get(&sync, "declined"), Some(Value::Bool(true)));
    to_json(json!({
        "liveFix": live_fix,
        "blocked": blocked,
        "graphSend": graph_send,
        "declined": declined
    }))
}

pub fn bridge_failed(fix: &str, fix_step: &str) -> bool {
    fix == "bridgeCert" && (fix_step == "offline" || fix_step == "failed")
}

/// On sync state changing: the card follows the live fix unless a check or sign-in is in flight.
pub fn fix_after_live(live_fix: &str, checking: bool, signing_in: bool) -> String {
    let apply = !live_fix.is_empty() || !(checking || signing_in);
    to_json(json!({ "apply": apply, "value": live_fix }))
}

/// When the sign-in ends: a new live fix applies unless a check still runs.
pub fn fix_after_signing(signing_in: bool, checking: bool, live_fix: &str) -> String {
    let apply = !signing_in && !checking;
    to_json(json!({ "apply": apply, "value": live_fix }))
}

pub fn fix_clears_step(fix: &str) -> bool {
    fix.is_empty()
}

/// The answer to a card action: update the step, clear or follow the fix, and where focus goes.
pub fn fix_answered(state: &str, live_fix: &str, fix: &str) -> String {
    if state == "done" {
        return to_json(json!({
            "fixStep": "",
            "setFix": true,
            "fix": live_fix,
            "focus": "none"
        }));
    }
    if state == "changed" {
        return to_json(json!({
            "fixStep": "",
            "setFix": false,
            "fix": "",
            "focus": "fix"
        }));
    }
    let focus = if fix == "fastmailPlan" {
        "password"
    } else {
        "firstAction"
    };
    to_json(json!({
        "fixStep": state,
        "setFix": false,
        "fix": "",
        "focus": focus
    }))
}

pub fn open_password() -> String {
    to_json(json!({
        "fixStep": "password",
        "clearPassword": true,
        "focus": "password"
    }))
}

pub fn can_submit_password(text: &str, checking: bool) -> bool {
    !text.is_empty() && !checking
}

pub fn close_password() -> String {
    to_json(json!({
        "fixStep": "",
        "clearPassword": true,
        "focus": "firstAction"
    }))
}

pub fn password_edit_resets_step(fix: &str, fix_step: &str) -> bool {
    fix == "fastmailPlan"
        && !fix_step.is_empty()
        && fix_step != "checking"
        && fix_step != "password"
}

pub fn password_error_kind(fix_step: &str) -> &'static str {
    match fix_step {
        "refused" => "refused",
        "offline" => "offline",
        "failed" => "failed",
        _ => "",
    }
}

pub fn focus_fix(fix: &str, bridge_facts_null: bool) -> String {
    let wait = fix == "bridgeCert" && bridge_facts_null;
    to_json(json!({
        "wait": wait,
        "focusFirst": !fix.is_empty()
    }))
}

pub fn focus_fix_resume(focus_waits: bool, bridge_facts_null: bool) -> bool {
    focus_waits && !bridge_facts_null
}

pub fn card_kind(fix: &str) -> &'static str {
    if fix == "bridgeCert" { "bridge" } else { "fix" }
}

pub fn sign_in_button_target(fix: &str, microsoft: bool) -> &'static str {
    if !fix.is_empty() {
        if fix == "adminConsent" {
            "fixAction1"
        } else {
            "fixAction0"
        }
    } else if microsoft {
        "microsoft"
    } else {
        "signIn"
    }
}

/// The archive-folder choices, as descriptors with label kinds for QML to localize.
pub fn archive_options(facts_json: &str) -> String {
    let facts = parse(facts_json);
    if !facts.is_object() {
        return "[]".into();
    }
    let automatic = text_field(&facts, "automatic");
    let mut options = vec![json!({
        "value": "",
        "kind": if automatic.is_empty() { "automaticNone" } else { "automaticFound" },
        "name": automatic,
        "detail": "",
        "disabled": false
    })];
    if truthy_field(&facts, "gone") {
        let chosen = get(&facts, "chosen");
        let chosen_id = chosen
            .and_then(|value| get(value, "id"))
            .cloned()
            .unwrap_or_else(|| json!(""));
        let chosen_name = chosen.map(|value| text_field(value, "name")).unwrap_or_default();
        options.push(json!({
            "value": chosen_id,
            "kind": "gone",
            "name": chosen_name,
            "detail": "",
            "disabled": true
        }));
    }
    let folders = get(&facts, "folders")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut counts: HashMap<String, usize> = HashMap::new();
    for folder in folders {
        let name = text_field(folder, "name");
        *counts.entry(name).or_insert(0) += 1;
    }
    for folder in folders {
        let name = text_field(folder, "name");
        let duplicate = counts.get(&name).copied().unwrap_or(0) > 1;
        let id = get(folder, "id").cloned().unwrap_or_else(|| json!(""));
        let detail = if duplicate { id.clone() } else { json!("") };
        options.push(json!({
            "value": id,
            "kind": "folder",
            "name": name,
            "detail": detail,
            "disabled": false
        }));
    }
    to_json(Value::Array(options))
}

/// The Archive row's warning and description kind.
pub fn archive_row(facts_json: &str) -> String {
    let facts = parse(facts_json);
    if !facts.is_object() {
        return to_json(json!({
            "hasFacts": false,
            "off": false,
            "status": "",
            "descriptionKind": "normal",
            "goneName": "",
            "selectedId": ""
        }));
    }
    let automatic_empty = matches!(get(&facts, "automatic"), Some(Value::String(text)) if text.is_empty());
    let chosen_null = matches!(get(&facts, "chosen"), Some(Value::Null));
    let gone = truthy_field(&facts, "gone");
    let off = gone || (chosen_null && automatic_empty);
    let status = if off { "warning" } else { "" };
    let description_kind = if gone {
        "gone"
    } else if off {
        "none"
    } else {
        "normal"
    };
    let chosen = get(&facts, "chosen");
    let gone_name = chosen
        .filter(|value| value.is_object())
        .map(|value| text_field(value, "name"))
        .unwrap_or_default();
    let selected_id = chosen
        .and_then(|value| get(value, "id"))
        .filter(|id| !id.is_null())
        .cloned()
        .unwrap_or_else(|| json!(""));
    to_json(json!({
        "hasFacts": true,
        "off": off,
        "status": status,
        "descriptionKind": description_kind,
        "goneName": gone_name,
        "selectedId": selected_id
    }))
}

pub fn archive_choice_changed(facts_json: &str, value: &str) -> bool {
    let facts = parse(facts_json);
    if !facts.is_object() {
        return true;
    }
    let current = get(&facts, "chosen")
        .filter(|chosen| chosen.is_object())
        .and_then(|chosen| get(chosen, "id"))
        .filter(|id| !id.is_null())
        .map(js_string)
        .unwrap_or_default();
    value != current
}

pub fn certificate_when_kind(valid_from: &str) -> &'static str {
    if valid_from.is_empty() {
        "fingerprint"
    } else {
        "validFrom"
    }
}

/// The Sign-in section rows: visibility, status and description kinds.
pub fn sign_in_view(
    account_json: &str,
    sync_json: &str,
    fix: &str,
    sign_in_expired: bool,
    sign_in_waiting: bool,
    bridge_failed: bool,
) -> String {
    let account = parse(account_json);
    let sync = parse(sync_json);
    let sign_in = get_str(&account, "signIn");
    let google = sign_in == "google";
    let microsoft = sign_in == "microsoft";
    let proton = get_str(&account, "provider") == "proton";
    let imap = !google && !microsoft && !proton;
    let calendar = truthy_field(&account, "calendar");
    let declined = truthy(get(&sync, "declined"));
    let blocked = blocked_from(&sync);
    let blocked_calendar = truthy(get(&blocked, "calendar"));
    let fix_empty = fix.is_empty();
    let imap_server_kind = if truthy_field(&account, "mailHost") && truthy_field(&account, "sendHost") {
        "hosts"
    } else {
        "server"
    };
    let microsoft_description_kind = if !sign_in_expired {
        "signedIn"
    } else if calendar {
        "expiredCalendar"
    } else {
        "expiredNoCalendar"
    };
    let bridge_description_kind = if bridge_failed {
        "failed"
    } else if declined {
        "declined"
    } else {
        "new"
    };
    let fix_row_description_kind = if fix == "outlookImap" {
        if sign_in_waiting {
            "outlookWaiting"
        } else {
            "outlook"
        }
    } else if fix == "fastmailPlan" {
        if calendar {
            "fastmailCalendar"
        } else {
            "fastmail"
        }
    } else if calendar && !blocked_calendar {
        "adminCalendar"
    } else {
        "admin"
    };
    to_json(json!({
        "imap": imap,
        "google": google,
        "microsoft": microsoft,
        "proton": proton,
        "imapServerVisible": imap && fix_empty,
        "imapServerKind": imap_server_kind,
        "mailHost": text_field(&account, "mailHost"),
        "sendHost": text_field(&account, "sendHost"),
        "server": text_field(&account, "server"),
        "imapPasswordVisible": imap && fix_empty,
        "imapPasswordStatus": if sign_in_expired { "danger" } else { "" },
        "imapPasswordDescriptionKind": if sign_in_expired { "expired" } else { "stored" },
        "protonRowVisible": proton && fix_empty,
        "googleRowVisible": google,
        "googleStatus": if sign_in_expired { "danger" } else { "" },
        "googleDescriptionKind": if sign_in_expired { "expired" } else { "signedIn" },
        "microsoftRowVisible": microsoft && fix_empty,
        "microsoftStatus": if sign_in_expired { "danger" } else { "" },
        "microsoftDescriptionKind": microsoft_description_kind,
        "bridgeRowVisible": fix == "bridgeCert",
        "bridgeRowStatus": "warning",
        "bridgeDescriptionKind": bridge_description_kind,
        "fixRowVisible": !fix.is_empty() && fix != "bridgeCert",
        "fixRowStatus": "danger",
        "fixRowDescriptionKind": fix_row_description_kind,
        "signInButtonTarget": sign_in_button_target(fix, microsoft)
    }))
}

pub fn fix_steps_kind(fix: &str) -> &'static str {
    if fix == "outlookImap" { "outlookImap" } else { "" }
}

/// The fix card's non-action fields and kinds.
pub fn fix_card_info(
    account_json: &str,
    fix: &str,
    fix_step: &str,
    sign_in_waiting: bool,
) -> String {
    let account = parse(account_json);
    let refused = fix_step == "refused";
    let waiting = fix == "outlookImap" && sign_in_waiting;
    let password_open = fix == "fastmailPlan" && !fix_step.is_empty();
    let alert = refused && fix != "fastmailPlan";
    let title_kind = if fix == "outlookImap" {
        if refused { "imapStillOff" } else { "turnOnImap" }
    } else if fix == "fastmailPlan" {
        "fastmailPlan"
    } else if refused {
        "notApproved"
    } else {
        "approveAgain"
    };
    let subtitle_kind = if !refused {
        ""
    } else if fix == "outlookImap" {
        "outlookWait"
    } else if fix == "adminConsent" {
        "checkedAt"
    } else {
        ""
    };
    let help = get(&account, "help");
    let settings = help.and_then(|value| get(value, "settings"));
    let plans = help.and_then(|value| get(value, "plans"));
    let (head_action_kind, head_action_url) =
        if fix == "outlookImap" && truthy(settings) {
            ("outlookSettings", settings.map(js_string).unwrap_or_default())
        } else if fix == "fastmailPlan" && truthy(plans) {
            ("fastmailPlans", plans.map(js_string).unwrap_or_default())
        } else {
            ("", String::new())
        };
    let text_kind = if fix == "fastmailPlan" {
        "fastmail"
    } else if fix == "adminConsent" {
        if refused { "adminRefused" } else { "admin" }
    } else {
        ""
    };
    to_json(json!({
        "refused": refused,
        "waiting": waiting,
        "passwordOpen": password_open,
        "icon": if alert { "alert" } else { "" },
        "tone": if alert { "danger" } else { "" },
        "titleKind": title_kind,
        "subtitleKind": subtitle_kind,
        "headActionKind": head_action_kind,
        "headActionUrl": head_action_url,
        "textKind": text_kind,
        "stepsKind": fix_steps_kind(fix),
        "passwordErrorKind": password_error_kind(fix_step)
    }))
}

fn fix_action(kind: &str, icon: &str, primary: bool, ghost: bool, loading_kind: &str) -> Value {
    json!({
        "kind": kind,
        "icon": icon,
        "primary": primary,
        "ghost": ghost,
        "loadingKind": loading_kind
    })
}

/// The fix card's actions. Depends only on the card's shape so QML keeps its buttons.
pub fn fix_actions(fix: &str, waiting: bool, password_open: bool) -> String {
    let actions = if fix == "outlookImap" {
        if waiting {
            vec![
                fix_action("openBrowserAgain", "external", false, false, ""),
                fix_action("cancel", "", false, true, ""),
            ]
        } else {
            vec![fix_action("signInAgain", "microsoft", true, false, "signingIn")]
        }
    } else if fix == "fastmailPlan" {
        if password_open {
            vec![
                fix_action("signIn", "", true, false, "signingIn"),
                fix_action("cancel", "", false, true, ""),
            ]
        } else {
            vec![fix_action("signInAgain", "", true, false, "")]
        }
    } else {
        vec![
            fix_action("tryAgain", "", true, false, "checking"),
            fix_action("signInAgain", "microsoft", false, false, "signingIn"),
        ]
    };
    to_json(Value::Array(actions))
}

pub fn fix_busy_action(fix: &str, checking: bool, signing_in: bool, waiting: bool) -> i32 {
    if fix == "adminConsent" {
        if checking {
            0
        } else if signing_in {
            1
        } else {
            -1
        }
    } else if checking || (signing_in && !waiting) {
        0
    } else {
        -1
    }
}

/// What a click on the fix card's action does.
pub fn fix_action_plan(
    index: i32,
    fix: &str,
    fix_step: &str,
    sign_in_waiting: bool,
    checking: bool,
) -> String {
    if fix == "outlookImap" {
        if !sign_in_waiting {
            return to_json(json!({ "kind": "signInAgain" }));
        }
        return if index == 0 {
            to_json(json!({ "kind": "openUrl" }))
        } else {
            to_json(json!({ "kind": "cancelSignIn" }))
        };
    }
    if fix == "fastmailPlan" {
        let password_open = !fix_step.is_empty();
        if !password_open {
            return to_json(json!({ "kind": "defer", "call": "openPassword" }));
        }
        if index == 0 {
            return to_json(json!({ "kind": "submitPassword" }));
        }
        return to_json(json!({ "kind": "defer", "call": "closePassword" }));
    }
    if index == 0 {
        if checking {
            return to_json(json!({ "kind": "ignore" }));
        }
        return to_json(json!({ "kind": "retry", "setFixStep": "checking" }));
    }
    to_json(json!({ "kind": "signInAgain" }))
}

pub fn bridge_card_info(bridge_failed: bool, declined: bool) -> String {
    to_json(json!({
        "icon": if bridge_failed { "alert" } else { "" },
        "tone": if bridge_failed { "danger" } else { "" },
        "titleKind": if bridge_failed { "failed" } else { "" },
        "subtitleKind": if bridge_failed { "failed" } else { "" },
        "textKind": if bridge_failed { "failed" } else if declined { "declined" } else { "new" }
    }))
}

/// The Bridge card's actions. Depends only on the facts and the declined state.
pub fn bridge_actions(
    bridge_failed: bool,
    declined: bool,
    launcher: bool,
    now_null: bool,
) -> String {
    let mut actions = Vec::new();
    if bridge_failed {
        actions.push(json!({
            "kind": "retry",
            "icon": "",
            "primary": true,
            "ghost": false,
            "disabled": false,
            "tooltipKind": "",
            "loadingKind": "checking"
        }));
        if launcher {
            actions.push(json!({
                "kind": "openBridge",
                "icon": "external",
                "primary": false,
                "ghost": false,
                "disabled": false,
                "tooltipKind": "",
                "loadingKind": ""
            }));
        }
    } else {
        actions.push(json!({
            "kind": "trust",
            "icon": "",
            "primary": !declined,
            "ghost": false,
            "disabled": now_null,
            "tooltipKind": if now_null { "notReadYet" } else { "" },
            "loadingKind": "connecting"
        }));
        if launcher {
            actions.push(json!({
                "kind": "openBridge",
                "icon": "external",
                "primary": false,
                "ghost": false,
                "disabled": false,
                "tooltipKind": "",
                "loadingKind": ""
            }));
        }
        if !declined {
            actions.push(json!({
                "kind": "decline",
                "icon": "",
                "primary": false,
                "ghost": true,
                "disabled": false,
                "tooltipKind": "",
                "loadingKind": ""
            }));
        }
    }
    to_json(Value::Array(actions))
}

fn bridge_plan(kind: &str, set_fix_step: &str, focus_first: bool) -> String {
    to_json(json!({
        "kind": kind,
        "setFixStep": set_fix_step,
        "focusFirst": focus_first
    }))
}

/// What a click on the Bridge card's action does.
pub fn bridge_action_plan(
    index: i32,
    bridge_failed: bool,
    declined: bool,
    checking: bool,
    launcher: bool,
    now_null: bool,
) -> String {
    if bridge_failed {
        if index == 0 {
            if checking {
                return bridge_plan("ignore", "", false);
            }
            return bridge_plan("retry", "checking", false);
        }
        if launcher && index == 1 {
            return bridge_plan("openBridge", "", false);
        }
        return bridge_plan("ignore", "", false);
    }
    if index == 0 {
        if checking || now_null {
            return bridge_plan("ignore", "", false);
        }
        return bridge_plan("trust", "checking", false);
    }
    if launcher && index == 1 {
        return bridge_plan("openBridge", "", false);
    }
    let decline_index = if launcher { 2 } else { 1 };
    if !declined && index == decline_index {
        if checking {
            return bridge_plan("ignore", "", false);
        }
        return bridge_plan("decline", "", true);
    }
    bridge_plan("ignore", "", false)
}

/// The Services row's visibility and service descriptors.
pub fn services_view(
    account_json: &str,
    sync_json: &str,
    fix: &str,
    bridge_failed: bool,
    calendars: i32,
) -> String {
    let account = parse(account_json);
    let sync = parse(sync_json);
    let proton = get_str(&account, "provider") == "proton";
    let graph_send = matches!(get(&sync, "graphSend"), Some(Value::Bool(true)));
    let declined = truthy(get(&sync, "declined"));
    let paused_reason = if fix == "fastmailPlan" {
        "fastmail"
    } else if fix == "outlookImap" {
        "outlook"
    } else if bridge_failed {
        "bridgeNotRunning"
    } else if fix == "bridgeCert" && declined {
        "bridgeDeclined"
    } else if fix == "bridgeCert" {
        "bridgeChanged"
    } else {
        "approval"
    };
    let paused = |name_kind: &str| {
        json!({
            "nameKind": name_kind,
            "state": "paused",
            "detailKind": "paused",
            "reason": paused_reason
        })
    };
    let mut items = Vec::new();
    if proton {
        if fix == "bridgeCert" {
            items.push(paused("mail"));
            items.push(paused("sending"));
        } else {
            items.push(json!({
                "nameKind": "mail",
                "state": "",
                "detailKind": "bridge",
                "host": text_field(&account, "mailHost"),
                "port": text_field(&account, "mailPort")
            }));
            items.push(json!({
                "nameKind": "sending",
                "state": "",
                "detailKind": "bridge",
                "host": text_field(&account, "sendHost"),
                "port": text_field(&account, "sendPort")
            }));
        }
        items.push(json!({
            "nameKind": "calendar",
            "state": "info",
            "detailKind": "protonCalendar"
        }));
    } else {
        let mail_off = if fix != "adminConsent" {
            !fix.is_empty()
        } else {
            blocked_has(&sync, "mail")
        };
        let submit_off = fix == "fastmailPlan" || blocked_has(&sync, "submit");
        let calendar_off = fix == "fastmailPlan" || blocked_has(&sync, "calendar");
        if mail_off {
            items.push(paused("mail"));
        } else {
            items.push(json!({
                "nameKind": "mail",
                "state": "",
                "detailKind": "text",
                "text": text_field(&account, "mailHost")
            }));
        }
        if graph_send && !submit_off {
            items.push(json!({
                "nameKind": "sending",
                "state": "info",
                "detailKind": "graphSend"
            }));
        } else if submit_off {
            items.push(paused("sending"));
        } else {
            items.push(json!({
                "nameKind": "sending",
                "state": "",
                "detailKind": "text",
                "text": text_field(&account, "sendHost")
            }));
        }
        if truthy_field(&account, "calendar") {
            if calendar_off {
                items.push(paused("calendar"));
            } else {
                items.push(json!({
                    "nameKind": "calendar",
                    "state": "",
                    "detailKind": "calendars",
                    "count": calendars
                }));
            }
        }
    }
    to_json(json!({
        "visible": !fix.is_empty() || proton || graph_send,
        "items": Value::Array(items)
    }))
}

pub fn approval_link(blocked_json: &str) -> String {
    let blocked = parse(blocked_json);
    let Some(map) = blocked.as_object() else {
        return String::new();
    };
    for value in map.values() {
        if let Some(help) = get(value, "help")
            && truthy(Some(help))
        {
            return js_string(help);
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(text: &str) -> Value {
        parse(text)
    }

    fn account(sign_in: &str, provider: &str) -> String {
        json!({
            "id": 7,
            "tone": 3,
            "name": "Work",
            "address": "me@example.com",
            "provider": provider,
            "providerName": "",
            "signIn": sign_in,
            "server": "imap.example.com · smtp.example.com",
            "mailHost": "imap.example.com",
            "sendHost": "smtp.example.com",
            "mailPort": 1143,
            "sendPort": 1025,
            "calendar": false
        })
        .to_string()
    }

    #[test]
    fn account_kind_flags_provider_label_and_display_choices() {
        let google = values(&account_kind(&account("google", "google")));
        assert_eq!(google["google"], true);
        assert_eq!(google["microsoft"], false);
        assert_eq!(google["proton"], false);
        assert_eq!(google["imap"], false);
        assert_eq!(google["providerKind"], "google");
        assert_eq!(google["archivePicker"], false);
        assert_eq!(google["unified"], true);

        let proton = values(&account_kind(&account("password", "proton")));
        assert_eq!(proton["proton"], true);
        assert_eq!(proton["imap"], false);
        assert_eq!(proton["providerKind"], "proton");

        let generic = values(&account_kind(
            r#"{"signIn":"password","provider":"generic","archivePicker":true,"unified":false}"#,
        ));
        assert_eq!(generic["imap"], true);
        assert_eq!(generic["providerKind"], "imap");
        assert_eq!(generic["archivePicker"], true);
        assert_eq!(generic["unified"], false);

        let invalid = values(&account_kind("null"));
        assert_eq!(invalid["imap"], true);
        assert_eq!(invalid["providerKind"], "imap");
    }

    #[test]
    fn account_mark_picks_photo_icon_or_letter() {
        let photo = values(&account_mark(
            r#"{"name":"work","avatar":"file:///a.png","iconPath":"M0 0","letter":"W"}"#,
        ));
        assert_eq!(photo["hasAvatar"], true);
        assert_eq!(photo["showIcon"], false);
        assert_eq!(photo["showLetter"], false);
        assert_eq!(photo["letter"], "W");

        let icon = values(&account_mark(
            r#"{"name":"work","avatar":"","iconPath":"M0 0","letter":"W"}"#,
        ));
        assert_eq!(icon["hasAvatar"], false);
        assert_eq!(icon["showIcon"], true);
        assert_eq!(icon["showLetter"], false);

        let letter = values(&account_mark(r#"{"name":"work"}"#));
        assert_eq!(letter["hasAvatar"], false);
        assert_eq!(letter["showIcon"], false);
        assert_eq!(letter["showLetter"], true);
        assert_eq!(letter["letter"], "W");

        let empty_letter = values(&account_mark(r#"{"name":"work","letter":""}"#));
        assert_eq!(empty_letter["letter"], "");
    }

    #[test]
    fn used_marks_collects_other_accounts_by_tone() {
        let result = values(&used_marks(
            r#"[{"id":1,"tone":1,"name":"Gmail","iconPath":"M1","letter":""},
                {"id":2,"tone":2,"name":"Home","iconPath":"","letter":"H"},
                {"id":3,"tone":2,"name":"Other","letter":"O"}]"#,
            1.0,
        ));
        assert_eq!(result["usedBy"]["2"], "Other");
        assert_eq!(result["usedBy"]["1"], Value::Null);
        assert_eq!(result["usedMarks"]["2"]["iconPath"], "");
        assert_eq!(result["usedMarks"]["2"]["letter"], "O");
    }

    #[test]
    fn icon_label_humanizes_names_and_drops_version_numbers() {
        assert_eq!(icon_label("graduation-cap"), "Graduation cap");
        assert_eq!(icon_label("gamepad-2"), "Gamepad");
        assert_eq!(icon_label("a-12-b"), "A b");
        assert_eq!(icon_label(""), "");
        assert_eq!(icon_label("1-2"), "");
    }

    #[test]
    fn commit_name_refuses_restores_saves_and_ignores_same() {
        let error = values(&commit_name("   ", "Work", true));
        assert_eq!(error["action"], "error");
        let restore = values(&commit_name("   ", "Work", false));
        assert_eq!(restore["action"], "restore");
        let save = values(&commit_name("  Home  ", "Work", true));
        assert_eq!(save["action"], "save");
        assert_eq!(save["name"], "Home");
        let none = values(&commit_name(" Work ", "Work", false));
        assert_eq!(none["action"], "none");
        assert_eq!(values(&restore_name("Work"))["text"], "Work");
        assert_eq!(values(&restore_name("Work"))["error"], "");
        assert!(name_error_clears(" x "));
        assert!(!name_error_clears(" \n "));
        assert!(name_escape_accepts("x", "Work", ""));
        assert!(name_escape_accepts("Work", "Work", "Error"));
        assert!(!name_escape_accepts("Work", "Work", ""));
        assert_eq!(values(&avatar_reset())["avatarNote"], "");
    }

    #[test]
    fn sync_facts_defaults_and_reads_the_state() {
        assert_eq!(
            values(&sync_facts("null")),
            json!({"liveFix":"","blocked":{},"graphSend":false,"declined":false})
        );
        let state = values(&sync_facts(
            r#"{"fix":"bridgeCert","blocked":{"mail":{"help":"u"}},"graphSend":true,"declined":true}"#,
        ));
        assert_eq!(state["liveFix"], "bridgeCert");
        assert_eq!(state["blocked"]["mail"]["help"], "u");
        assert_eq!(state["graphSend"], true);
        assert_eq!(state["declined"], true);
    }

    #[test]
    fn fix_transitions_follow_live_fix_and_clear_the_step() {
        assert_eq!(values(&fix_after_live("bridgeCert", true, true))["apply"], true);
        assert_eq!(values(&fix_after_live("", true, true))["apply"], false);
        assert_eq!(values(&fix_after_live("", false, true))["apply"], false);
        assert_eq!(values(&fix_after_live("", true, false))["apply"], false);
        assert_eq!(values(&fix_after_live("", false, false))["apply"], true);

        assert_eq!(values(&fix_after_signing(false, false, "x"))["apply"], true);
        assert_eq!(values(&fix_after_signing(true, false, "x"))["apply"], false);
        assert_eq!(values(&fix_after_signing(false, true, "x"))["apply"], false);

        assert!(fix_clears_step(""));
        assert!(!fix_clears_step("adminConsent"));
        assert!(bridge_failed("bridgeCert", "offline"));
        assert!(bridge_failed("bridgeCert", "failed"));
        assert!(!bridge_failed("bridgeCert", "refused"));
        assert!(!bridge_failed("adminConsent", "failed"));
        assert_eq!(card_kind("bridgeCert"), "bridge");
        assert_eq!(card_kind("fastmailPlan"), "fix");
    }

    #[test]
    fn fix_answered_sets_step_fix_and_focus() {
        let done = values(&fix_answered("done", "adminConsent", "fastmailPlan"));
        assert_eq!(done["fixStep"], "");
        assert_eq!(done["setFix"], true);
        assert_eq!(done["fix"], "adminConsent");
        assert_eq!(done["focus"], "none");

        let changed = values(&fix_answered("changed", "", "bridgeCert"));
        assert_eq!(changed["fixStep"], "");
        assert_eq!(changed["setFix"], false);
        assert_eq!(changed["focus"], "fix");

        let refused = values(&fix_answered("refused", "", "adminConsent"));
        assert_eq!(refused["fixStep"], "refused");
        assert_eq!(refused["setFix"], false);
        assert_eq!(refused["focus"], "firstAction");

        let password = values(&fix_answered("failed", "", "fastmailPlan"));
        assert_eq!(password["fixStep"], "failed");
        assert_eq!(password["focus"], "password");
    }

    #[test]
    fn password_plans_validate_reset_and_map_errors() {
        let open = values(&open_password());
        assert_eq!(open["fixStep"], "password");
        assert_eq!(open["clearPassword"], true);
        assert_eq!(open["focus"], "password");
        let close = values(&close_password());
        assert_eq!(close["fixStep"], "");
        assert_eq!(close["clearPassword"], true);
        assert_eq!(close["focus"], "firstAction");

        assert!(!can_submit_password("", false));
        assert!(!can_submit_password("x", true));
        assert!(can_submit_password("x", false));

        assert!(password_edit_resets_step("fastmailPlan", "refused"));
        assert!(!password_edit_resets_step("fastmailPlan", "checking"));
        assert!(!password_edit_resets_step("fastmailPlan", "password"));
        assert!(!password_edit_resets_step("fastmailPlan", ""));
        assert!(!password_edit_resets_step("adminConsent", "refused"));

        assert_eq!(password_error_kind("refused"), "refused");
        assert_eq!(password_error_kind("offline"), "offline");
        assert_eq!(password_error_kind("failed"), "failed");
        assert_eq!(password_error_kind("password"), "");
    }

    #[test]
    fn focus_and_sign_in_target_rules() {
        let waiting = values(&focus_fix("bridgeCert", true));
        assert_eq!(waiting["wait"], true);
        assert_eq!(waiting["focusFirst"], true);
        assert_eq!(values(&focus_fix("bridgeCert", false))["wait"], false);
        assert_eq!(values(&focus_fix("", false))["focusFirst"], false);
        assert!(focus_fix_resume(true, false));
        assert!(!focus_fix_resume(true, true));
        assert!(!focus_fix_resume(false, false));

        assert_eq!(sign_in_button_target("", false), "signIn");
        assert_eq!(sign_in_button_target("", true), "microsoft");
        assert_eq!(sign_in_button_target("adminConsent", true), "fixAction1");
        assert_eq!(sign_in_button_target("outlookImap", false), "fixAction0");
        assert_eq!(sign_in_button_target("bridgeCert", false), "fixAction0");
    }

    #[test]
    fn archive_options_name_automatic_gone_and_duplicate_folders() {
        assert_eq!(archive_options("null"), "[]");
        let facts = r#"{"automatic":"Архив","chosen":null,"gone":false,
            "folders":[{"id":"INBOX/Projects","name":"Projects"},{"id":"&BBAEQARFBDgEMg-","name":"Архив"},
                       {"id":"Old/Projects","name":"Projects"}]}"#;
        let options = values(&archive_options(facts));
        assert_eq!(options.as_array().unwrap().len(), 4);
        assert_eq!(options[0]["kind"], "automaticFound");
        assert_eq!(options[0]["name"], "Архив");
        assert_eq!(options[1]["kind"], "folder");
        assert_eq!(options[1]["detail"], "INBOX/Projects");
        assert_eq!(options[2]["kind"], "folder");
        assert_eq!(options[2]["detail"], "");
        assert_eq!(options[3]["detail"], "Old/Projects");

        let none = values(&archive_options(
            r#"{"automatic":"","chosen":null,"gone":false,"folders":[]}"#,
        ));
        assert_eq!(none[0]["kind"], "automaticNone");
        assert_eq!(none[0]["name"], "");

        let gone = values(&archive_options(
            r#"{"automatic":"Архив","chosen":{"id":"Done","name":"Done"},"gone":true,"folders":[]}"#,
        ));
        assert_eq!(gone[1]["kind"], "gone");
        assert_eq!(gone[1]["name"], "Done");
        assert_eq!(gone[1]["value"], "Done");
        assert_eq!(gone[1]["disabled"], true);
    }

    #[test]
    fn archive_row_states_and_choice_guard() {
        let loading = values(&archive_row("null"));
        assert_eq!(loading["hasFacts"], false);
        assert_eq!(loading["off"], false);
        assert_eq!(loading["status"], "");
        assert_eq!(loading["descriptionKind"], "normal");

        let found = values(&archive_row(
            r#"{"automatic":"Архив","chosen":null,"gone":false,"folders":[]}"#,
        ));
        assert_eq!(found["hasFacts"], true);
        assert_eq!(found["off"], false);
        assert_eq!(found["status"], "");
        assert_eq!(found["selectedId"], "");

        let none = values(&archive_row(
            r#"{"automatic":"","chosen":null,"gone":false,"folders":[]}"#,
        ));
        assert_eq!(none["off"], true);
        assert_eq!(none["status"], "warning");
        assert_eq!(none["descriptionKind"], "none");

        let gone = values(&archive_row(
            r#"{"automatic":"Архив","chosen":{"id":"Done","name":"Done 2025"},"gone":true,"folders":[]}"#,
        ));
        assert_eq!(gone["off"], true);
        assert_eq!(gone["status"], "warning");
        assert_eq!(gone["descriptionKind"], "gone");
        assert_eq!(gone["goneName"], "Done 2025");
        assert_eq!(gone["selectedId"], "Done");

        let chosen = r#"{"automatic":"Архив","chosen":{"id":"Done","name":"Done"},"gone":false,"folders":[]}"#;
        assert!(!archive_choice_changed(chosen, "Done"));
        assert!(archive_choice_changed(chosen, ""));
        assert!(archive_choice_changed("null", ""));
    }

    #[test]
    fn certificate_when_kind_and_approval_link() {
        assert_eq!(certificate_when_kind("2026-11-18"), "validFrom");
        assert_eq!(certificate_when_kind(""), "fingerprint");
        assert_eq!(
            approval_link(r#"{"mail":{"help":"https://example.com/admin"}}"#),
            "https://example.com/admin"
        );
        assert_eq!(approval_link(r#"{"mail":{}}"#), "");
        assert_eq!(approval_link("null"), "");
    }

    #[test]
    fn sign_in_view_rows_and_description_kinds() {
        let imap = values(&sign_in_view(
            &account("password", "generic"),
            "null",
            "",
            false,
            false,
            false,
        ));
        assert_eq!(imap["imapServerVisible"], true);
        assert_eq!(imap["imapServerKind"], "hosts");
        assert_eq!(imap["imapPasswordVisible"], true);
        assert_eq!(imap["imapPasswordDescriptionKind"], "stored");
        assert_eq!(imap["googleRowVisible"], false);
        assert_eq!(imap["microsoftRowVisible"], false);
        assert_eq!(imap["signInButtonTarget"], "signIn");

        let google = values(&sign_in_view(
            &account("google", "google"),
            "null",
            "",
            true,
            false,
            false,
        ));
        assert_eq!(google["googleRowVisible"], true);
        assert_eq!(google["googleStatus"], "danger");
        assert_eq!(google["googleDescriptionKind"], "expired");
        assert_eq!(google["imapServerVisible"], false);

        let microsoft = values(&sign_in_view(
            &account("microsoft", "microsoft"),
            "null",
            "adminConsent",
            true,
            false,
            false,
        ));
        assert_eq!(microsoft["microsoftRowVisible"], false);
        assert_eq!(microsoft["microsoftDescriptionKind"], "expiredNoCalendar");
        assert_eq!(microsoft["fixRowVisible"], true);
        assert_eq!(microsoft["fixRowDescriptionKind"], "admin");
        assert_eq!(microsoft["signInButtonTarget"], "fixAction1");

        let microsoft_calendar = values(&sign_in_view(
            r#"{"signIn":"microsoft","provider":"microsoft","calendar":true}"#,
            r#"{"blocked":{"mail":{"help":"u"}}}"#,
            "adminConsent",
            true,
            false,
            false,
        ));
        assert_eq!(microsoft_calendar["microsoftDescriptionKind"], "expiredCalendar");
        assert_eq!(microsoft_calendar["fixRowDescriptionKind"], "adminCalendar");

        let outlook = values(&sign_in_view(
            &account("google", "google"),
            r#"{"fix":"outlookImap"}"#,
            "outlookImap",
            false,
            true,
            false,
        ));
        assert_eq!(outlook["fixRowDescriptionKind"], "outlookWaiting");
        assert_eq!(outlook["googleRowVisible"], true);

        let fastmail = values(&sign_in_view(
            &account("password", "fastmail"),
            "null",
            "fastmailPlan",
            false,
            false,
            false,
        ));
        assert_eq!(fastmail["fixRowDescriptionKind"], "fastmail");

        let bridge = values(&sign_in_view(
            &account("password", "proton"),
            r#"{"fix":"bridgeCert","declined":true}"#,
            "bridgeCert",
            false,
            false,
            false,
        ));
        assert_eq!(bridge["bridgeRowVisible"], true);
        assert_eq!(bridge["bridgeDescriptionKind"], "declined");
        assert_eq!(bridge["imapPasswordVisible"], false);

        let proton = values(&sign_in_view(
            &account("password", "proton"),
            "null",
            "",
            false,
            false,
            false,
        ));
        assert_eq!(proton["protonRowVisible"], true);
    }

    #[test]
    fn fix_card_info_titles_effects_links_and_errors() {
        let outlook = r#"{"providerName":"Outlook","calendar":false,"help":{"settings":"https://support.example/outlook","plans":"https://plans"}}"#;
        let normal = values(&fix_card_info(outlook, "outlookImap", "", false));
        assert_eq!(normal["titleKind"], "turnOnImap");
        assert_eq!(normal["icon"], "");
        assert_eq!(normal["headActionKind"], "outlookSettings");
        assert_eq!(normal["headActionUrl"], "https://support.example/outlook");
        assert_eq!(normal["stepsKind"], "outlookImap");
        assert_eq!(normal["textKind"], "");

        let refused = values(&fix_card_info(outlook, "outlookImap", "refused", false));
        assert_eq!(refused["titleKind"], "imapStillOff");
        assert_eq!(refused["subtitleKind"], "outlookWait");
        assert_eq!(refused["icon"], "alert");
        assert_eq!(refused["tone"], "danger");

        let waiting = values(&fix_card_info(outlook, "outlookImap", "", true));
        assert_eq!(waiting["waiting"], true);

        let fastmail = values(&fix_card_info(
            r#"{"help":{"plans":"https://www.fastmail.com/pricing/"}}"#,
            "fastmailPlan",
            "refused",
            false,
        ));
        assert_eq!(fastmail["titleKind"], "fastmailPlan");
        assert_eq!(fastmail["icon"], "");
        assert_eq!(fastmail["textKind"], "fastmail");
        assert_eq!(fastmail["headActionKind"], "fastmailPlans");
        assert_eq!(fastmail["subtitleKind"], "");
        assert_eq!(fastmail["passwordOpen"], true);
        assert_eq!(fastmail["passwordErrorKind"], "refused");

        let consent = values(&fix_card_info("{}", "adminConsent", "refused", false));
        assert_eq!(consent["titleKind"], "notApproved");
        assert_eq!(consent["subtitleKind"], "checkedAt");
        assert_eq!(consent["textKind"], "adminRefused");
        assert_eq!(consent["stepsKind"], "");

        let consent_normal = values(&fix_card_info("{}", "adminConsent", "", false));
        assert_eq!(consent_normal["titleKind"], "approveAgain");
        assert_eq!(consent_normal["textKind"], "admin");
    }

    #[test]
    fn fix_actions_and_busy_index_follow_card_shape() {
        let waiting = values(&fix_actions("outlookImap", true, false));
        assert_eq!(waiting.as_array().unwrap().len(), 2);
        assert_eq!(waiting[0]["kind"], "openBrowserAgain");
        assert_eq!(waiting[0]["icon"], "external");
        assert_eq!(waiting[1]["kind"], "cancel");
        assert_eq!(waiting[1]["ghost"], true);

        let outlook = values(&fix_actions("outlookImap", false, false));
        assert_eq!(outlook[0]["kind"], "signInAgain");
        assert_eq!(outlook[0]["icon"], "microsoft");
        assert_eq!(outlook[0]["primary"], true);

        let password_closed = values(&fix_actions("fastmailPlan", false, false));
        assert_eq!(password_closed[0]["kind"], "signInAgain");
        assert_eq!(password_closed[0]["icon"], "");
        assert_eq!(password_closed[0]["primary"], true);

        let password_open = values(&fix_actions("fastmailPlan", false, true));
        assert_eq!(password_open[0]["kind"], "signIn");
        assert_eq!(password_open[1]["kind"], "cancel");

        let consent = values(&fix_actions("adminConsent", false, false));
        assert_eq!(consent[0]["kind"], "tryAgain");
        assert_eq!(consent[1]["kind"], "signInAgain");
        assert_eq!(consent[1]["primary"], false);

        assert_eq!(fix_busy_action("adminConsent", true, false, false), 0);
        assert_eq!(fix_busy_action("adminConsent", false, true, false), 1);
        assert_eq!(fix_busy_action("adminConsent", false, false, false), -1);
        assert_eq!(fix_busy_action("outlookImap", false, true, true), -1);
        assert_eq!(fix_busy_action("outlookImap", false, true, false), 0);
        assert_eq!(fix_busy_action("fastmailPlan", true, false, false), 0);
    }

    #[test]
    fn fix_action_plan_covers_each_card_flow() {
        assert_eq!(values(&fix_action_plan(0, "outlookImap", "", false, false))["kind"], "signInAgain");
        assert_eq!(values(&fix_action_plan(0, "outlookImap", "", true, false))["kind"], "openUrl");
        assert_eq!(values(&fix_action_plan(1, "outlookImap", "", true, false))["kind"], "cancelSignIn");

        let open = values(&fix_action_plan(0, "fastmailPlan", "", false, false));
        assert_eq!(open["kind"], "defer");
        assert_eq!(open["call"], "openPassword");
        assert_eq!(values(&fix_action_plan(0, "fastmailPlan", "password", false, false))["kind"], "submitPassword");
        let close = values(&fix_action_plan(1, "fastmailPlan", "password", false, false));
        assert_eq!(close["kind"], "defer");
        assert_eq!(close["call"], "closePassword");

        let retry = values(&fix_action_plan(0, "adminConsent", "", false, false));
        assert_eq!(retry["kind"], "retry");
        assert_eq!(retry["setFixStep"], "checking");
        assert_eq!(values(&fix_action_plan(0, "adminConsent", "", false, true))["kind"], "ignore");
        assert_eq!(values(&fix_action_plan(1, "adminConsent", "", false, true))["kind"], "signInAgain");
    }

    #[test]
    fn bridge_card_info_and_actions_change_with_failure_decline_and_launcher() {
        let normal = values(&bridge_card_info(false, false));
        assert_eq!(normal["icon"], "");
        assert_eq!(normal["textKind"], "new");
        let declined = values(&bridge_card_info(false, true));
        assert_eq!(declined["textKind"], "declined");
        let failed = values(&bridge_card_info(true, false));
        assert_eq!(failed["icon"], "alert");
        assert_eq!(failed["tone"], "danger");
        assert_eq!(failed["titleKind"], "failed");

        let trust = values(&bridge_actions(false, false, true, false));
        assert_eq!(trust.as_array().unwrap().len(), 3);
        assert_eq!(trust[0]["kind"], "trust");
        assert_eq!(trust[0]["primary"], true);
        assert_eq!(trust[0]["disabled"], false);
        assert_eq!(trust[1]["kind"], "openBridge");
        assert_eq!(trust[1]["icon"], "external");
        assert_eq!(trust[2]["kind"], "decline");
        assert_eq!(trust[2]["ghost"], true);

        let quiet = values(&bridge_actions(false, true, true, true));
        assert_eq!(quiet.as_array().unwrap().len(), 2);
        assert_eq!(quiet[0]["kind"], "trust");
        assert_eq!(quiet[0]["primary"], false);
        assert_eq!(quiet[0]["disabled"], true);
        assert_eq!(quiet[0]["tooltipKind"], "notReadYet");
        assert_eq!(quiet[0]["loadingKind"], "connecting");
        assert_eq!(quiet[1]["kind"], "openBridge");

        let no_launcher = values(&bridge_actions(false, false, false, false));
        assert_eq!(no_launcher.as_array().unwrap().len(), 2);
        assert_eq!(no_launcher[1]["kind"], "decline");

        let retry = values(&bridge_actions(true, false, true, true));
        assert_eq!(retry.as_array().unwrap().len(), 2);
        assert_eq!(retry[0]["kind"], "retry");
        assert_eq!(retry[0]["loadingKind"], "checking");
        assert_eq!(retry[1]["kind"], "openBridge");
    }

    #[test]
    fn bridge_action_plan_orders_open_decline_trust_and_retry() {
        assert_eq!(values(&bridge_action_plan(0, false, false, false, true, false))["kind"], "trust");
        assert_eq!(
            values(&bridge_action_plan(0, false, false, false, true, false))["setFixStep"],
            "checking"
        );
        assert_eq!(values(&bridge_action_plan(0, false, false, false, true, true))["kind"], "ignore");
        assert_eq!(
            values(&bridge_action_plan(1, false, false, false, true, false))["kind"],
            "openBridge"
        );
        let decline = values(&bridge_action_plan(2, false, false, false, true, false));
        assert_eq!(decline["kind"], "decline");
        assert_eq!(decline["focusFirst"], true);
        assert_eq!(values(&bridge_action_plan(1, false, false, false, false, false))["kind"], "decline");
        assert_eq!(values(&bridge_action_plan(2, false, true, false, true, false))["kind"], "ignore");
        assert_eq!(values(&bridge_action_plan(2, false, false, true, true, false))["kind"], "ignore");

        assert_eq!(values(&bridge_action_plan(0, true, false, false, true, true))["kind"], "retry");
        assert_eq!(values(&bridge_action_plan(0, true, false, true, true, false))["kind"], "ignore");
        assert_eq!(
            values(&bridge_action_plan(1, true, false, true, true, false))["kind"],
            "openBridge"
        );
        assert_eq!(values(&bridge_action_plan(1, true, false, false, false, false))["kind"], "ignore");
    }

    #[test]
    fn services_view_lists_paused_and_active_services() {
        let fastmail = values(&services_view(
            r#"{"provider":"fastmail","calendar":false}"#,
            "null",
            "fastmailPlan",
            false,
            3,
        ));
        assert_eq!(fastmail["visible"], true);
        assert_eq!(fastmail["items"].as_array().unwrap().len(), 2);
        assert_eq!(fastmail["items"][0]["state"], "paused");
        assert_eq!(fastmail["items"][0]["reason"], "fastmail");
        assert_eq!(fastmail["items"][1]["state"], "paused");

        let outlook = values(&services_view(
            r#"{"provider":"microsoft","calendar":true,"mailHost":"outlook.office365.com","sendHost":"smtp-mail.outlook.com"}"#,
            r#"{"fix":"outlookImap","blocked":{}}"#,
            "outlookImap",
            false,
            2,
        ));
        assert_eq!(outlook["visible"], true);
        assert_eq!(outlook["items"][0]["state"], "paused");
        assert_eq!(outlook["items"][0]["reason"], "outlook");
        assert_eq!(outlook["items"][1]["state"], "");
        assert_eq!(outlook["items"][1]["detailKind"], "text");
        assert_eq!(outlook["items"][1]["text"], "smtp-mail.outlook.com");
        assert_eq!(outlook["items"][2]["detailKind"], "calendars");
        assert_eq!(outlook["items"][2]["count"], 2);

        let consent = values(&services_view(
            r#"{"calendar":true,"mailHost":"imap.example.com","sendHost":"smtp.example.com"}"#,
            r#"{"blocked":{"mail":{"help":"u"}}}"#,
            "adminConsent",
            false,
            4,
        ));
        assert_eq!(consent["items"][0]["reason"], "approval");
        assert_eq!(consent["items"][1]["state"], "");
        assert_eq!(consent["items"][2]["state"], "");

        let graph = values(&services_view(
            r#"{"calendar":true,"mailHost":"outlook.office365.com","sendHost":"smtp.office365.com"}"#,
            r#"{"graphSend":true}"#,
            "",
            false,
            0,
        ));
        assert_eq!(graph["visible"], true);
        assert_eq!(graph["items"][0]["detailKind"], "text");
        assert_eq!(graph["items"][1]["state"], "info");
        assert_eq!(graph["items"][1]["detailKind"], "graphSend");

        let proton_active = values(&services_view(
            r#"{"provider":"proton","mailHost":"127.0.0.1","mailPort":1143,"sendHost":"127.0.0.1","sendPort":1025}"#,
            "null",
            "",
            false,
            0,
        ));
        assert_eq!(proton_active["visible"], true);
        assert_eq!(proton_active["items"].as_array().unwrap().len(), 3);
        assert_eq!(proton_active["items"][0]["detailKind"], "bridge");
        assert_eq!(proton_active["items"][0]["port"], "1143");
        assert_eq!(proton_active["items"][2]["state"], "info");
        assert_eq!(proton_active["items"][2]["detailKind"], "protonCalendar");

        let proton_declined = values(&services_view(
            r#"{"provider":"proton"}"#,
            r#"{"declined":true}"#,
            "bridgeCert",
            false,
            0,
        ));
        assert_eq!(proton_declined["items"][0]["reason"], "bridgeDeclined");
        assert_eq!(proton_declined["items"][1]["state"], "paused");

        let proton_failed = values(&services_view(
            r#"{"provider":"proton"}"#,
            "null",
            "bridgeCert",
            true,
            0,
        ));
        assert_eq!(proton_failed["items"][0]["reason"], "bridgeNotRunning");
        assert_eq!(proton_failed["items"][2]["state"], "info");

        let hidden = values(&services_view(r#"{"provider":"generic"}"#, "null", "", false, 0));
        assert_eq!(hidden["visible"], false);
    }
}
