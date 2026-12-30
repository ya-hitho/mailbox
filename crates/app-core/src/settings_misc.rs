//! Toolkit-free state and decision rules for the remaining settings QML screens.
//!
//! QML keeps the layouts, localized sentences, formatting, QML object identity, dialogs, timers,
//! focus calls, clipboard/file/portal calls and imperative property mutations. This module owns
//! the Mailbox-file flow, import/export choices, AI page decisions, agent settings request plans,
//! agent connect defaults, text editor checks/outcomes and account sending state decisions.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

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

fn get_i64(value: &Value, key: &str) -> i64 {
    get(value, key)
        .and_then(|item| {
            item.as_i64()
                .or_else(|| item.as_u64().map(|n| n as i64))
                .or_else(|| item.as_f64().map(|n| n.trunc() as i64))
        })
        .unwrap_or(0)
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| number.as_u64().map(|n| n.to_string()))
            .or_else(|| {
                number.as_f64().map(|n| {
                    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
                        format!("{}", n as i64)
                    } else {
                        format!("{n}")
                    }
                })
            })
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

fn value_to_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => js_string(other),
    }
}

fn field_text(value: &Value, key: &str) -> String {
    match get(value, key) {
        None | Some(Value::Null) => String::new(),
        Some(other) => value_to_text(other),
    }
}

// ---- FileImport.qml ----

/// The view token for the current import answer, plan presence and unlocking flag.
pub fn file_import_view(answered: &str, plan_present: bool, unlocking: bool) -> String {
    match answered {
        "" => String::new(),
        "open" => "choose".into(),
        "full" => {
            if plan_present {
                "ended".into()
            } else {
                "room".into()
            }
        }
        "running" => "running".into(),
        "done" => "summary".into(),
        "stopped" | "failed" => "ended".into(),
        "opening" => {
            if unlocking {
                "locked".into()
            } else {
                "opening".into()
            }
        }
        other => other.to_owned(),
    }
}

/// The first choices when the file opened: JSON `{ apply, take }`.
pub fn file_import_settle(answer_json: &str, first_run: bool) -> String {
    let answer = parse(answer_json);
    if get_str(&answer, "state") != "open" {
        return to_json(json!({ "apply": false }));
    }
    let parts = get(&answer, "parts").cloned().unwrap_or_else(|| json!({}));
    let accounts = get(&parts, "accounts").cloned().unwrap_or(json!(false));
    let sign_ins = if truthy(get(&parts, "accounts")) {
        get(&parts, "signIns").cloned().unwrap_or(json!(false))
    } else {
        json!(false)
    };
    let settings = if truthy(get(&parts, "settings")) {
        json!(first_run)
    } else {
        json!(false)
    };
    to_json(json!({
        "apply": true,
        "take": { "accounts": accounts, "signIns": sign_ins, "settings": settings }
    }))
}

/// A new file chosen: JSON `{ path, password, unlocking, action }`.
pub fn file_import_open(url: &str) -> String {
    to_json(json!({
        "path": url,
        "password": "",
        "unlocking": false,
        "action": "openFile"
    }))
}

/// The person gave a password: JSON `{ apply, password?, unlocking? }`.
pub fn file_import_unlock(field_text: &str, answered: &str) -> String {
    if field_text.is_empty() || answered == "opening" {
        return to_json(json!({ "apply": false }));
    }
    to_json(json!({
        "apply": true,
        "password": String::from(field_text),
        "unlocking": true
    }))
}

/// Open the same file again, or ask for one when no path is known.
pub fn file_import_again(path: &str, password: &str) -> String {
    if path.is_empty() {
        return to_json(json!({ "action": "openDialog" }));
    }
    to_json(json!({
        "action": "openFile",
        "path": path,
        "password": password
    }))
}

pub fn file_import_close() -> String {
    to_json(json!({ "closeFile": true, "signal": "closed" }))
}

/// Back on the import page: `none`, `done` or `close`.
pub fn file_import_back(view: &str) -> String {
    let action = match view {
        "running" => "none",
        "summary" => "done",
        _ => "close",
    };
    to_json(json!({ "action": action }))
}

pub fn file_import_done(answer_json: &str) -> String {
    let answer = parse(answer_json);
    to_json(json!({ "name": get_str(&answer, "name") }))
}

/// Whether the import can start and the choices to send: JSON `{ start, take }`.
pub fn file_import_start(take_json: &str) -> String {
    let take = parse(take_json);
    let can = take
        .as_object()
        .is_some_and(|map| map.values().any(|value| truthy(Some(value))));
    let serialized = if take.is_object() {
        to_json(take)
    } else {
        "{}".into()
    };
    to_json(json!({ "start": can, "take": serialized }))
}

/// Toggle one part; sign-ins follow accounts. JSON `{ take }`.
pub fn file_import_toggle(take_json: &str, plan_json: &str, part: &str) -> String {
    let mut take = match parse(take_json) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    let plan = parse(plan_json);
    let current = take.get(part).cloned().unwrap_or(Value::Null);
    take.insert(part.to_owned(), json!(!truthy(Some(&current))));
    if part == "accounts" {
        let accounts = take.get("accounts").cloned().unwrap_or(json!(false));
        let parts_has_sign_ins = get(&plan, "parts").is_some_and(|parts| truthy(get(parts, "signIns")));
        let sign_ins = truthy(Some(&accounts)) && parts_has_sign_ins;
        take.insert("signIns".into(), json!(sign_ins));
    }
    to_json(json!({ "take": Value::Object(take) }))
}

/// The primary button action for a shown view.
pub fn file_import_primary(view: &str) -> String {
    let action = match view {
        "locked" => "unlock",
        "newer" => "openReleases",
        "damaged" | "unreadable" => "chooseFile",
        "room" | "ended" => "again",
        "choose" => "start",
        "running" => "stop",
        "summary" => "done",
        _ => "none",
    };
    to_json(json!({ "action": action }))
}

/// How the page changes to a new view: `none`, `swap` or `change`.
pub fn file_import_transition(view: &str, shown_view: &str) -> String {
    let action = if view == shown_view {
        "none"
    } else if view.is_empty() || shown_view.is_empty() {
        "swap"
    } else {
        "change"
    };
    to_json(json!({ "action": action }))
}

/// The parts rows and their metadata: JSON `{ parts, partNames, newAccounts, note }`.
pub fn file_import_rows(plan_json: &str, take_json: &str, first_run: bool) -> String {
    let plan = parse(plan_json);
    let take = parse(take_json);
    if !plan.is_object() {
        return to_json(json!({
            "parts": [],
            "partNames": "",
            "newAccounts": 0,
            "note": "none"
        }));
    }
    let accounts = get_i64(&plan, "accounts");
    let known = get_i64(&plan, "known");
    let new_accounts = accounts - known;
    let has_parts = get(&plan, "parts");
    let has_part = |part: &str| has_parts.is_some_and(|parts| truthy(get(parts, part)));
    let mut parts = Vec::new();
    if has_part("accounts") {
        let detail = if known == 0 {
            if accounts == 1 {
                json!({ "kind": "oneAccount", "count": accounts })
            } else {
                json!({ "kind": "accountsCount", "count": accounts })
            }
        } else if new_accounts == 0 {
            json!({ "kind": "allHere" })
        } else {
            json!({ "kind": "newAndKnown", "new": new_accounts, "known": known })
        };
        parts.push(json!({ "part": "accounts", "off": false, "detail": detail }));
    }
    if has_part("signIns") {
        let off = !take.get("accounts").is_some_and(|value| truthy(Some(value)));
        parts.push(json!({
            "part": "signIns",
            "off": off,
            "detail": { "kind": "noNewSignIn" }
        }));
    }
    if has_part("settings") {
        let detail = json!({
            "kind": if first_run { "appearanceKeyboardMore" } else { "replacesSettings" }
        });
        parts.push(json!({ "part": "settings", "off": false, "detail": detail }));
    }
    let part_names = ["accounts", "signIns", "settings"]
        .iter()
        .filter(|part| has_part(*part))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let note = if first_run {
        "none"
    } else if has_part("signIns") || new_accounts == 0 {
        "safe"
    } else if new_accounts == 1 {
        "noPasswordsOne"
    } else {
        "noPasswordsMany"
    };
    to_json(json!({
        "parts": parts,
        "partNames": part_names,
        "newAccounts": new_accounts,
        "note": note
    }))
}

/// The step list of the import: JSON array of `{ kind, state, ... }`.
pub fn file_import_steps(answer_json: &str, take_json: &str, shown_view: &str) -> String {
    let answer = parse(answer_json);
    let take = parse(take_json);
    let ended = shown_view == "summary";
    let take_accounts = truthy(get(&take, "accounts"));
    let take_settings = truthy(get(&take, "settings"));
    let mut steps = Vec::new();
    if take_accounts {
        let mut step = Map::new();
        step.insert("kind".into(), json!("accounts"));
        step.insert("state".into(), json!(if ended { "done" } else { "run" }));
        if ended {
            let added = get_i64(&answer, "added");
            if added > 0 {
                step.insert("metaKind".into(), json!("added"));
                step.insert("added".into(), json!(added));
            } else {
                step.insert("metaKind".into(), json!("nothingNew"));
            }
        } else {
            step.insert("metaKind".into(), json!("empty"));
        }
        steps.push(Value::Object(step));
        if ended {
            let failed = get(&answer, "failed")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if !failed.is_empty() {
                steps.push(json!({
                    "kind": "failed",
                    "state": "warn",
                    "failed": failed,
                    "why": get_str(&answer, "why")
                }));
            }
            let ask = get_i64(&answer, "askSignIn");
            if ask > 0 {
                steps.push(json!({
                    "kind": "askSignIn",
                    "state": "info",
                    "askSignIn": ask
                }));
            }
        }
    }
    if take_settings {
        let state = if ended {
            "done"
        } else if take_accounts {
            "wait"
        } else {
            "run"
        };
        steps.push(json!({ "kind": "settings", "state": state }));
    }
    to_json(Value::Array(steps))
}

// ---- ImportExportPage.qml ----

/// Parsed export/import state for the page.
pub fn import_export_state(export_json: &str, import_json: &str) -> String {
    let exporting = parse(export_json);
    let exported = get_str(&exporting, "state").to_owned();
    let working = exported == "running";
    let import_state = parse(import_json);
    let importing = matches!(get_str(&import_state, "state"), "running" | "done");
    to_json(json!({
        "exporting": exporting,
        "exported": exported,
        "working": working,
        "importing": importing
    }))
}

/// The export choice readiness: JSON `{ anything, locked, passwordReady, passwordsDiffer }`.
pub fn import_export_ready(
    state_json: &str,
    password: &str,
    repeat: &str,
    repeat_focused: bool,
) -> String {
    let state = parse(state_json);
    let with_accounts = truthy(get(&state, "accounts"));
    let with_settings = truthy(get(&state, "settings"));
    let with_sign_ins = truthy(get(&state, "signIns"));
    let lock_chosen = truthy(get(&state, "lock"));
    let anything = with_accounts || with_settings || with_sign_ins;
    let locked = with_sign_ins || lock_chosen;
    let password_ready = !locked || (!password.is_empty() && password == repeat);
    let passwords_differ = !repeat.is_empty()
        && password != repeat
        && !(repeat_focused && password.starts_with(repeat));
    to_json(json!({
        "anything": anything,
        "locked": locked,
        "passwordReady": password_ready,
        "passwordsDiffer": passwords_differ
    }))
}

/// One part toggled: JSON object with the properties to update.
pub fn import_export_toggle(part: &str, state_json: &str, on: bool) -> String {
    let state = parse(state_json);
    let updates = match part {
        "accounts" => {
            if truthy(get(&state, "accounts")) {
                json!({ "accounts": false, "signIns": false })
            } else {
                json!({ "accounts": true })
            }
        }
        "settings" => json!({ "settings": !truthy(get(&state, "settings")) }),
        "signIns" => {
            if truthy(get(&state, "signIns")) {
                json!({ "signIns": false })
            } else {
                json!({ "signIns": true, "accounts": true })
            }
        }
        "lock" => json!({ "lock": on }),
        _ => json!({}),
    };
    to_json(updates)
}

/// Whether a choice change runs, and whether it clears the last export result.
pub fn import_export_choose(working: bool, exported: &str) -> String {
    let apply = !working;
    to_json(json!({
        "apply": apply,
        "closeExport": apply && !exported.is_empty()
    }))
}

/// The export request JSON passed to the bridge.
pub fn import_export_payload(state_json: &str, locked: bool, password: &str, url: &str) -> String {
    let state = parse(state_json);
    to_json(json!({
        "accounts": truthy(get(&state, "accounts")),
        "settings": truthy(get(&state, "settings")),
        "signIns": truthy(get(&state, "signIns")),
        "password": if locked { password } else { "" },
        "file": url
    }))
}

/// The toast decision after an export: JSON `{ done, path, base }`.
pub fn import_export_exported(exported: &str, exporting_json: &str) -> String {
    if exported != "done" {
        return to_json(json!({ "done": false, "path": "", "base": "" }));
    }
    let exporting = parse(exporting_json);
    let path = get_str(&exporting, "file").to_owned();
    let base = path
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .unwrap_or(&path)
        .to_owned();
    to_json(json!({ "done": true, "path": path, "base": base }))
}

/// The default export file name for a formatted date.
pub fn import_export_target_name(date_text: &str) -> String {
    format!("Mailbox {date_text}.mailbox")
}

/// The status row kind and tone: JSON `{ kind, tone }`.
pub fn import_export_status(exported: &str, anything: bool) -> String {
    let (kind, tone) = match exported {
        "done" => ("done", "ok"),
        "full" => ("full", "danger"),
        "failed" => ("failed", "danger"),
        _ => {
            if anything {
                ("ready", "")
            } else {
                ("empty", "")
            }
        }
    };
    to_json(json!({ "kind": kind, "tone": tone }))
}

/// The other mail apps and their addable addresses:
/// JSON `{ offered, count, names, kind }`.
pub fn import_export_apps(mail_apps_json: &str) -> String {
    let value = parse(mail_apps_json);
    let looking = value.is_null();
    let apps = value.as_array().cloned().unwrap_or_default();
    let mut offered = Vec::new();
    let mut all_addresses: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    if !looking {
        for app in &apps {
            let name = get_str(app, "name").to_owned();
            let accounts = get(app, "accounts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut addresses = Vec::new();
            for account in accounts {
                if truthy(get(&account, "added")) || get_str(&account, "kind") == "pop" {
                    continue;
                }
                addresses.push(get_str(&account, "address").to_lowercase());
            }
            if addresses.is_empty() {
                continue;
            }
            for address in &addresses {
                if !all_addresses.contains(address) {
                    all_addresses.push(address.clone());
                }
            }
            offered.push(json!({ "name": name, "addresses": addresses }));
            if !names.iter().any(|known| known == &name) {
                names.push(name);
            }
        }
    }
    let count = all_addresses.len();
    let kind = if looking {
        "looking"
    } else if apps.is_empty() {
        "none"
    } else if count == 0 {
        "allHere"
    } else {
        "offers"
    };
    to_json(json!({
        "offered": offered,
        "count": count,
        "names": names,
        "kind": kind
    }))
}

// ---- AiPage.qml ----

fn commands_map(json: &str) -> Map<String, Value> {
    match parse(json) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

pub fn ai_commands_of(json: &str) -> String {
    to_json(Value::Object(commands_map(json)))
}

pub fn ai_command(commands_json: &str, backend_id: &str) -> String {
    match commands_map(commands_json).get(backend_id) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => js_string(other),
    }
}

pub fn ai_command_typed(draft: &str, command: &str) -> bool {
    draft.trim() != command
}

/// Save the typed command for the backend: JSON `{ apply, backend?, commands?, draft?, look? }`.
pub fn ai_save_command(state_json: &str) -> String {
    let state = parse(state_json);
    let backend_id = get_str(&state, "backendId");
    let draft = get_str(&state, "commandDraft");
    let command = get_str(&state, "command");
    let commands = get_str(&state, "commands");
    let visible = truthy(get(&state, "visible"));
    let enabled = truthy(get(&state, "enabled"));
    let typed = draft.trim();
    if typed == command || backend_id.is_empty() {
        return to_json(json!({ "apply": false }));
    }
    let mut all = commands_map(commands);
    let next_draft;
    if !typed.is_empty() {
        all.insert(backend_id.to_owned(), Value::String(typed.to_owned()));
        next_draft = typed.to_owned();
    } else {
        all.remove(backend_id);
        next_draft = String::new();
    }
    let serialized = if all.is_empty() {
        String::new()
    } else {
        to_json(Value::Object(all))
    };
    to_json(json!({
        "apply": true,
        "backend": backend_id,
        "commands": serialized,
        "draft": next_draft,
        "look": visible && enabled
    }))
}

/// The chosen backend, else the first ready, else the first signed out or unknown, else the first.
pub fn ai_backend(backends_json: &str, chosen: &str) -> String {
    let backends = match parse(backends_json) {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    let selected = backends
        .iter()
        .find(|item| get_str(*item, "id") == chosen)
        .or_else(|| {
            backends
                .iter()
                .find(|item| get_str(*item, "state") == "ready")
        })
        .or_else(|| {
            backends.iter().find(|item| {
                matches!(get_str(*item, "state"), "signedOut" | "unknown")
            })
        })
        .or_else(|| backends.first())
        .cloned()
        .unwrap_or(Value::Null);
    to_json(selected)
}

pub fn ai_no_backend(looked: bool, backends_json: &str) -> bool {
    if !looked {
        return false;
    }
    let backends = match parse(backends_json) {
        Value::Array(items) => items,
        _ => return false,
    };
    if backends.is_empty() {
        return false;
    }
    backends.iter().all(|item| {
        get_str(item, "state") == "missing"
            && get(item, "problem").and_then(Value::as_str) == Some("")
    })
}

pub fn ai_command_checked(looked: bool, backend_json: &str, command: &str) -> bool {
    if !looked {
        return false;
    }
    let backend = parse(backend_json);
    get(&backend, "command").and_then(Value::as_str) == Some(command)
}

pub fn ai_command_fails(command_checked: bool, command: &str, backend_json: &str) -> bool {
    if !command_checked || command.is_empty() {
        return false;
    }
    let backend = parse(backend_json);
    get_str(&backend, "state") == "missing"
        || get(&backend, "version").and_then(Value::as_str) == Some("")
}

pub fn ai_needs_command(
    command_fails: bool,
    command_checked: bool,
    selected_backend: &str,
    backend_id: &str,
    backend_json: &str,
) -> bool {
    if command_fails {
        return true;
    }
    if !command_checked || selected_backend != backend_id {
        return false;
    }
    let backend = parse(backend_json);
    get_str(&backend, "state") == "missing"
}

pub fn has_env_assignment(command: &str) -> bool {
    let mut chars = command.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    for c in chars {
        if c == '=' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || c == '_') {
            return false;
        }
    }
    false
}

/// The command status line kind and fields: JSON `{ kind, tone, ... }`.
pub fn ai_command_status(
    command_typed: bool,
    command_checked: bool,
    command: &str,
    backend_json: &str,
) -> String {
    let backend = parse(backend_json);
    if command_typed {
        return to_json(json!({ "kind": "typing", "tone": "" }));
    }
    if !command_checked {
        return to_json(json!({ "kind": "checking", "tone": "" }));
    }
    let name = field_text(&backend, "name");
    let problem = get(&backend, "problem").and_then(Value::as_str);
    if problem == Some("unreadable") {
        return to_json(json!({ "kind": "unreadable", "tone": "danger" }));
    }
    if problem == Some("noProgram") {
        return to_json(json!({
            "kind": "noProgram",
            "tone": "danger",
            "program": field_text(&backend, "program")
        }));
    }
    if get_str(&backend, "state") == "missing" {
        return to_json(json!({
            "kind": "missing",
            "tone": "warning",
            "name": name
        }));
    }
    if command.is_empty() {
        return to_json(json!({
            "kind": "found",
            "tone": "ok",
            "path": field_text(&backend, "path")
        }));
    }
    if get(&backend, "version").and_then(Value::as_str) == Some("") {
        return to_json(json!({
            "kind": "notAnswer",
            "tone": "danger",
            "name": name
        }));
    }
    let kind = if has_env_assignment(command) {
        "worksPlain"
    } else {
        "works"
    };
    to_json(json!({
        "kind": kind,
        "tone": "ok",
        "name": name,
        "version": field_text(&backend, "version")
    }))
}

/// Whether models should be requested: JSON `{ request, id }`.
pub fn ai_request_models(
    visible: bool,
    enabled: bool,
    looked: bool,
    backend_json: &str,
) -> String {
    if !visible || !enabled || !looked {
        return to_json(json!({ "request": false, "id": null }));
    }
    let backend = parse(backend_json);
    if backend.is_null() {
        return to_json(json!({ "request": false, "id": null }));
    }
    let state = get_str(&backend, "state");
    if state == "missing" || state == "signedOut" {
        return to_json(json!({ "request": false, "id": null }));
    }
    to_json(json!({
        "request": true,
        "id": get(&backend, "id").cloned().unwrap_or(Value::Null)
    }))
}

pub fn ai_backend_hint_kind(state: &str) -> String {
    match state {
        "ready" => "ready",
        "signedOut" => "signedOut",
        "missing" => "missing",
        _ => "",
    }
    .into()
}

pub fn ai_backend_words_kind(
    no_backend: bool,
    command_fails: bool,
    backend_json: &str,
) -> String {
    if no_backend {
        return "choose".into();
    }
    if command_fails {
        return "commandFails".into();
    }
    let backend = parse(backend_json);
    match get(&backend, "state").and_then(Value::as_str) {
        Some("signedOut") => "signedOut".into(),
        Some("missing") => "missing".into(),
        Some("unknown") => "unknown".into(),
        _ => "ownSignIn".into(),
    }
}

pub fn ai_agent_status_kind(allowed: bool, connected: bool, used: f64) -> String {
    if !allowed {
        "paused".into()
    } else if connected {
        "connected".into()
    } else if used > 0.0 {
        "notConnected".into()
    } else {
        "waiting".into()
    }
}

// ---- AgentSettings.qml ----

fn key_set(keys_json: &str) -> HashSet<String> {
    match parse(keys_json) {
        Value::Array(items) => items
            .into_iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect(),
        _ => HashSet::new(),
    }
}

fn store_error(category: &str, keys: &HashSet<String>) -> Option<String> {
    if keys.contains(category) {
        None
    } else {
        Some(format!("Mailbox has no settings named {category}."))
    }
}

/// The store error text for a category, or empty when the window has it.
pub fn agent_store_error(category: &str, keys_json: &str) -> String {
    let keys = key_set(keys_json);
    store_error(category, &keys).unwrap_or_default()
}

/// Whether a read uses the declared property or the value cache: JSON `{ source }` or `{ error }`.
pub fn agent_read_plan(
    category: &str,
    _name: &str,
    has_property: bool,
    keys_json: &str,
) -> String {
    let keys = key_set(keys_json);
    if let Some(error) = store_error(category, &keys) {
        return to_json(json!({ "error": error }));
    }
    to_json(json!({
        "source": if has_property { "property" } else { "value" }
    }))
}

fn write_plan_value(values: &Value, keys: &HashSet<String>) -> Result<Value, String> {
    let items = values
        .as_array()
        .ok_or_else(|| "Mailbox could not read the settings to write.".to_owned())?;
    let mut before = Vec::new();
    let mut entries: Vec<(String, String, Option<Value>)> = Vec::new();
    for item in items {
        let parts = item
            .as_array()
            .ok_or_else(|| "Mailbox could not read the settings to write.".to_owned())?;
        let category = parts
            .first()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let name = parts
            .get(1)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if let Some(error) = store_error(&category, keys) {
            return Err(error);
        }
        before.push(json!({ "category": category, "name": name }));
        entries.push((category, name, parts.get(2).cloned()));
    }
    let mut writes = Vec::new();
    let mut changed: Vec<String> = Vec::new();
    for (category, name, value) in entries {
        match value {
            None | Some(Value::Null) => continue,
            Some(value) => {
                if !changed.contains(&category) {
                    changed.push(category.clone());
                }
                writes.push(json!({
                    "category": category,
                    "name": name,
                    "value": value
                }));
            }
        }
    }
    Ok(json!({
        "beforeReads": before,
        "writes": writes,
        "changed": changed
    }))
}

/// The write plan: JSON `{ beforeReads, writes, changed }` or `{ error }`.
pub fn agent_write_plan(values_json: &str, keys_json: &str) -> String {
    let keys = key_set(keys_json);
    let values = parse(values_json);
    match write_plan_value(&values, &keys) {
        Ok(plan) => to_json(plan),
        Err(error) => to_json(json!({ "error": error })),
    }
}

/// The run plan for an agent's window request: JSON `{ op, ... }` or `{ error }`.
pub fn agent_run_plan(op: &str, args_json: &str, keys_json: &str) -> String {
    let keys = key_set(keys_json);
    if op == "themes" {
        return to_json(json!({ "op": "themes" }));
    }
    let args = parse(args_json);
    if !args.is_object() {
        return to_json(json!({ "error": "Mailbox could not read the request." }));
    }
    match op {
        "read" => {
            let Some(items) = get(&args, "keys").and_then(Value::as_array) else {
                return to_json(json!({ "error": "Mailbox could not read the request." }));
            };
            let mut reads = Vec::new();
            for item in items {
                let Some(pair) = item.as_array() else {
                    return to_json(json!({ "error": "Mailbox could not read the request." }));
                };
                let category = pair
                    .first()
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let name = pair
                    .get(1)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if let Some(error) = store_error(&category, &keys) {
                    return to_json(json!({ "error": error }));
                }
                reads.push(json!({ "category": category, "name": name }));
            }
            to_json(json!({ "op": "read", "reads": reads }))
        }
        "write" => {
            let values = get(&args, "values").cloned().unwrap_or(Value::Null);
            match write_plan_value(&values, &keys) {
                Ok(mut plan) => {
                    if let Value::Object(map) = &mut plan {
                        map.insert("op".into(), json!("write"));
                    }
                    to_json(plan)
                }
                Err(error) => to_json(json!({ "error": error })),
            }
        }
        _ => to_json(json!({
            "error": format!("Mailbox cannot do {op} in the window.")
        })),
    }
}

// ---- AgentConnectPage.qml ----

fn agent_connect_access(columns_json: &str) -> Value {
    let columns = match parse(columns_json) {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    let mut accounts = Map::new();
    for column in columns {
        let id = match get(&column, "id") {
            Some(value) => js_string(value),
            None => "undefined".into(),
        };
        let calendar = truthy(get(&column, "calendar"));
        accounts.insert(
            id,
            if calendar {
                json!(["read", "see"])
            } else {
                json!(["read"])
            },
        );
    }
    json!({
        "accounts": Value::Object(accounts),
        "later": [],
        "mailbox": []
    })
}

pub fn agent_connect_read_only(columns_json: &str) -> String {
    to_json(agent_connect_access(columns_json))
}

pub fn agent_connect_reset(columns_json: &str) -> String {
    to_json(json!({
        "kind": "claude",
        "name": "",
        "making": false,
        "access": agent_connect_access(columns_json)
    }))
}

// ---- TextEditorSettings.qml ----

/// Whether to check the command now and its trimmed text: JSON `{ check, command }`.
pub fn text_editor_refresh(enabled: bool, field_text: &str) -> String {
    to_json(json!({
        "check": enabled,
        "command": field_text.trim()
    }))
}

/// The where() shape: JSON `{ kind: plain | yourTerminal | terminal, name, terminal? }`.
pub fn text_editor_where(c_json: &str) -> String {
    let c = parse(c_json);
    let name = field_text(&c, "name");
    let terminal = get(&c, "terminal");
    if !truthy(terminal) {
        return to_json(json!({ "kind": "plain", "name": name }));
    }
    let terminal_text = terminal.map(value_to_text).unwrap_or_default();
    let kind = if terminal_text == "your terminal" {
        "yourTerminal"
    } else {
        "terminal"
    };
    to_json(json!({
        "kind": kind,
        "name": name,
        "terminal": terminal_text
    }))
}

fn problem_kind_value(c: &Value) -> Value {
    let problem = get(c, "problem").and_then(Value::as_str).unwrap_or("");
    match problem {
        "notFound" => json!({
            "kind": "notFound",
            "program": field_text(c, "program")
        }),
        "noWait" => json!({
            "kind": "noWait",
            "name": field_text(c, "name"),
            "fix": field_text(c, "fix")
        }),
        "noTerminal" => json!({
            "kind": "noTerminal",
            "name": field_text(c, "name")
        }),
        "unreadable" => json!({ "kind": "unreadable" }),
        "empty" => json!({ "kind": "empty" }),
        _ => json!({ "kind": "none" }),
    }
}

/// The problem kind and fields for a failed check or outcome.
pub fn text_editor_problem_kind(c_json: &str) -> String {
    let c = parse(c_json);
    to_json(problem_kind_value(&c))
}

/// The status line without a test result: JSON `{ kind, tone, ... }`.
pub fn text_editor_status(check_json: &str) -> String {
    let check = parse(check_json);
    let Some(ok) = get(&check, "ok") else {
        return to_json(json!({ "kind": "none", "tone": "" }));
    };
    if !truthy(Some(ok)) {
        return to_json(json!({ "kind": "problem", "tone": "danger" }));
    }
    let from_env = get(&check, "fromEnv");
    if truthy(from_env) {
        return to_json(json!({
            "kind": "fromEnv",
            "tone": "info",
            "fromEnv": from_env.map(value_to_text).unwrap_or_default()
        }));
    }
    let terminal = get(&check, "terminal");
    if !truthy(terminal) {
        return to_json(json!({
            "kind": "name",
            "tone": "ok",
            "name": field_text(&check, "name")
        }));
    }
    let terminal_text = terminal.map(value_to_text).unwrap_or_default();
    let kind = if terminal_text == "your terminal" {
        "yourTerminal"
    } else {
        "defaultTerminal"
    };
    to_json(json!({ "kind": kind, "tone": "ok" }))
}

pub fn text_editor_test_handed_off(draft: &str, test_draft: &str) -> bool {
    draft == test_draft
}

/// The result of a Test's end: JSON `{ apply, kind, ... }`.
pub fn text_editor_test_ended(
    draft: &str,
    test_draft: &str,
    outcome: &str,
    detail: &str,
    check_json: &str,
    name: &str,
) -> String {
    if draft != test_draft {
        return to_json(json!({ "apply": false }));
    }
    match outcome {
        "failed" => to_json(json!({
            "apply": true,
            "kind": "failed",
            "detail": detail
        })),
        "notStarted" => {
            let parsed = serde_json::from_str::<Value>(detail).ok();
            if let Some(p) = parsed.filter(|value| truthy(Some(value))) {
                if let Value::Object(map) = p {
                    let mut merged = map;
                    if !merged.contains_key("name") {
                        merged.insert("name".into(), json!(name));
                    }
                    let value = Value::Object(merged);
                    let kind = problem_kind_value(&value);
                    if get_str(&kind, "kind") != "none" {
                        return to_json(json!({
                            "apply": true,
                            "kind": "problem",
                            "problem": value
                        }));
                    }
                }
            }
            to_json(json!({ "apply": true, "kind": "fallback" }))
        }
        _ => {
            let check = parse(check_json);
            let terminal = get(&check, "terminal");
            if !truthy(terminal) {
                return to_json(json!({ "apply": true, "kind": "ok" }));
            }
            let terminal_text = terminal.map(value_to_text).unwrap_or_default();
            if terminal_text == "your terminal" {
                to_json(json!({ "apply": true, "kind": "okYourTerminal" }))
            } else {
                to_json(json!({
                    "apply": true,
                    "kind": "okTerminal",
                    "terminal": terminal_text
                }))
            }
        }
    }
}

// ---- AccountSending.qml ----

fn account_addresses(account: &Value) -> Vec<Value> {
    get(account, "addresses")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The account's address rows, own address, aliases and Google flag.
pub fn account_sending_state(account_json: &str) -> String {
    let account = parse(account_json);
    let addresses = account_addresses(&account);
    let own = addresses
        .iter()
        .find(|item| truthy(get(*item, "own")))
        .cloned()
        .unwrap_or_else(|| {
            json!({
                "address": get_str(&account, "address"),
                "name": "",
                "own": true,
                "signature": null
            })
        });
    let aliases = addresses
        .iter()
        .filter(|item| !truthy(get(*item, "own")))
        .cloned()
        .collect::<Vec<_>>();
    let google = get_str(&account, "signIn") == "google";
    to_json(json!({
        "addresses": addresses,
        "own": own,
        "aliases": aliases,
        "google": google
    }))
}

/// The address row for the chosen address, else the own row.
pub fn account_sending_current(addresses_json: &str, own_json: &str, chosen: &str) -> String {
    let addresses = match parse(addresses_json) {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    let own = parse(own_json);
    let chosen_lower = chosen.to_lowercase();
    let current = addresses
        .iter()
        .find(|item| get_str(*item, "address").to_lowercase() == chosen_lower)
        .cloned()
        .unwrap_or(own);
    to_json(current)
}

/// The name a new signature starts from.
pub fn account_sending_start_name(
    current_json: &str,
    own_json: &str,
    account_json: &str,
) -> String {
    let current = parse(current_json);
    let own = parse(own_json);
    let account = parse(account_json);
    for source in [&current, &own, &account] {
        if let Some(name) = get(source, "name") {
            if truthy(Some(name)) {
                return value_to_text(name);
            }
        }
    }
    String::new()
}

/// What the sent-mail search looks for, or empty when there is no signature search.
pub fn account_sending_search_key(
    has_signature: bool,
    account_json: &str,
    current_json: &str,
) -> String {
    let account = parse(account_json);
    if has_signature || !truthy(Some(&account)) {
        return String::new();
    }
    let current = parse(current_json);
    let id = get(&account, "id")
        .map(js_string)
        .unwrap_or_else(|| "undefined".into());
    let address = get(&current, "address")
        .map(js_string)
        .unwrap_or_else(|| "undefined".into());
    format!("{id}:{address}")
}

/// Whether Enter/leaving saves the name, and the trimmed name: JSON `{ save, name }`.
pub fn account_sending_commit_name(field_text: &str, own_name: &str) -> String {
    let name = field_text.trim();
    to_json(json!({
        "save": name != own_name,
        "name": name
    }))
}

pub fn account_sending_restore_name(own_name: &str) -> String {
    own_name.to_owned()
}

pub fn account_sending_ask(address: &str) -> String {
    to_json(json!({ "address": address, "open": true }))
}

/// The dialog values for adding or editing an address: JSON `{ editing, address, name }`.
pub fn account_sending_edit(alias_json: &str) -> String {
    let alias = parse(alias_json);
    let address = match get(&alias, "address") {
        None | Some(Value::Null) => String::new(),
        Some(value) => value_to_text(value),
    };
    let name = match get(&alias, "name") {
        None | Some(Value::Null) => String::new(),
        Some(value) => value_to_text(value),
    };
    to_json(json!({
        "editing": alias,
        "address": address,
        "name": name
    }))
}

/// The address dialog's accepted values: JSON `{ save, address, name }`.
pub fn account_sending_edit_accept(
    editing_json: &str,
    address_field: &str,
    name_field: &str,
) -> String {
    let editing = parse(editing_json);
    let address = if truthy(Some(&editing)) {
        match get(&editing, "address") {
            None | Some(Value::Null) => String::new(),
            Some(value) => value_to_text(value),
        }
    } else {
        address_field.trim().to_owned()
    };
    let name = name_field.trim().to_owned();
    to_json(json!({
        "save": !address.is_empty(),
        "address": address,
        "name": name
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn file_import_view_maps_answers_and_state() {
        assert_eq!(file_import_view("", false, false), "");
        assert_eq!(file_import_view("open", false, false), "choose");
        assert_eq!(file_import_view("full", false, false), "room");
        assert_eq!(file_import_view("full", true, false), "ended");
        assert_eq!(file_import_view("opening", false, true), "locked");
        assert_eq!(file_import_view("opening", false, false), "opening");
        assert_eq!(file_import_view("stopped", false, false), "ended");
        assert_eq!(file_import_view("done", false, false), "summary");
        assert_eq!(file_import_view("other", false, false), "other");
    }

    #[test]
    fn file_import_settle_and_toggle_keep_initial_choices() {
        let plan = json!({
            "state": "open",
            "parts": { "accounts": true, "signIns": true, "settings": true }
        })
        .to_string();
        let settle = parsed(&file_import_settle(&plan, false));
        assert_eq!(settle["apply"], true);
        assert_eq!(
            settle["take"],
            json!({ "accounts": true, "signIns": true, "settings": false })
        );
        assert_eq!(
            parsed(&file_import_settle(&plan, true))["take"]["settings"],
            true
        );
        let normal = json!({ "state": "running" }).to_string();
        assert_eq!(parsed(&file_import_settle(&normal, false))["apply"], false);

        let take = json!({ "accounts": true, "signIns": true, "settings": false }).to_string();
        let toggled = parsed(&file_import_toggle(&take, &plan, "accounts"));
        assert_eq!(
            toggled["take"],
            json!({ "accounts": false, "signIns": false, "settings": false })
        );
        let toggled = parsed(&file_import_toggle(
            &json!({ "accounts": false, "settings": true }).to_string(),
            &plan,
            "accounts",
        ));
        assert_eq!(toggled["take"]["accounts"], true);
        assert_eq!(toggled["take"]["signIns"], true);
    }

    #[test]
    fn file_import_actions_follow_state() {
        assert_eq!(parsed(&file_import_open("file:///a"))["path"], "file:///a");
        assert_eq!(
            parsed(&file_import_unlock("", "locked"))["apply"],
            false
        );
        assert_eq!(
            parsed(&file_import_unlock("secret", "locked"))["password"],
            "secret"
        );
        assert_eq!(
            parsed(&file_import_unlock("secret", "opening"))["apply"],
            false
        );
        assert_eq!(
            parsed(&file_import_again("", ""))["action"],
            "openDialog"
        );
        assert_eq!(
            parsed(&file_import_again("file:///a", "secret"))["password"],
            "secret"
        );
        assert_eq!(parsed(&file_import_back("running"))["action"], "none");
        assert_eq!(parsed(&file_import_back("summary"))["action"], "done");
        assert_eq!(parsed(&file_import_back("choose"))["action"], "close");
        assert_eq!(
            parsed(&file_import_done(r#"{"name":"Work"}"#))["name"],
            "Work"
        );
        assert_eq!(parsed(&file_import_primary("locked"))["action"], "unlock");
        assert_eq!(
            parsed(&file_import_primary("unreadable"))["action"],
            "chooseFile"
        );
        assert_eq!(parsed(&file_import_primary("room"))["action"], "again");
        assert_eq!(parsed(&file_import_primary("summary"))["action"], "done");
        assert_eq!(parsed(&file_import_primary("x"))["action"], "none");
        assert_eq!(parsed(&file_import_transition("a", "a"))["action"], "none");
        assert_eq!(parsed(&file_import_transition("a", ""))["action"], "swap");
        assert_eq!(parsed(&file_import_transition("b", "a"))["action"], "change");
    }

    #[test]
    fn file_import_start_requires_a_choice() {
        let empty = file_import_start(r#"{"accounts":false,"settings":false}"#);
        assert_eq!(parsed(&empty)["start"], false);
        let ready = file_import_start(r#"{"accounts":true,"settings":false}"#);
        let plan = parsed(&ready);
        assert_eq!(plan["start"], true);
        assert_eq!(parsed(plan["take"].as_str().unwrap())["accounts"], true);
    }

    #[test]
    fn file_import_rows_and_steps_report_choices_and_results() {
        let plan = json!({
            "state": "open", "exportedAt": 1, "accounts": 3, "known": 2,
            "parts": { "accounts": true, "signIns": true, "settings": true }
        })
        .to_string();
        let take = json!({ "accounts": true, "signIns": true, "settings": false }).to_string();
        let rows = parsed(&file_import_rows(&plan, &take, false));
        assert_eq!(rows["newAccounts"], 1);
        assert_eq!(rows["partNames"], "accounts signIns settings");
        assert_eq!(rows["parts"][0]["detail"]["kind"], "newAndKnown");
        assert_eq!(rows["parts"][0]["detail"]["new"], 1);
        assert_eq!(rows["parts"][0]["detail"]["known"], 2);
        assert_eq!(rows["parts"][1]["part"], "signIns");
        assert_eq!(rows["parts"][1]["off"], false);
        assert_eq!(rows["note"], "safe");
        let no_passwords = json!({
            "state": "open", "accounts": 2, "known": 0,
            "parts": { "accounts": true, "signIns": false, "settings": false }
        })
        .to_string();
        let rows = parsed(&file_import_rows(&no_passwords, &take, false));
        assert_eq!(rows["note"], "noPasswordsMany");
        let first = parsed(&file_import_rows(&no_passwords, &take, true));
        assert_eq!(first["note"], "none");
        let with_settings = json!({
            "state": "open", "accounts": 1, "known": 0,
            "parts": { "accounts": true, "signIns": true, "settings": true }
        })
        .to_string();
        let first = parsed(&file_import_rows(&with_settings, &take, true));
        assert_eq!(first["parts"][2]["detail"]["kind"], "appearanceKeyboardMore");
        let empty = parsed(&file_import_rows("null", &take, false));
        assert_eq!(empty["parts"], json!([]));

        let running = parsed(&file_import_steps("null", &take, "running"));
        assert_eq!(running[0]["state"], "run");
        assert_eq!(running[0]["metaKind"], "empty");
        let answer = json!({
            "state": "done", "added": 2, "askSignIn": 1,
            "failed": ["ana@example.org"], "why": "no store"
        })
        .to_string();
        let summary_take = json!({ "accounts": true, "settings": true }).to_string();
        let summary = parsed(&file_import_steps(&answer, &summary_take, "summary"));
        assert_eq!(summary[0]["state"], "done");
        assert_eq!(summary[0]["metaKind"], "added");
        assert_eq!(summary[1]["kind"], "failed");
        assert_eq!(summary[1]["failed"][0], "ana@example.org");
        assert_eq!(summary[2]["kind"], "askSignIn");
        assert_eq!(summary[2]["state"], "info");
        assert_eq!(summary[3]["kind"], "settings");
        assert_eq!(summary[3]["state"], "done");
    }

    #[test]
    fn import_export_choices_and_payload() {
        let state = json!({ "accounts": true, "settings": true, "signIns": false, "lock": false }).to_string();
        let ready = parsed(&import_export_ready(&state, "a", "a", false));
        assert_eq!(ready["anything"], true);
        assert_eq!(ready["locked"], false);
        assert_eq!(ready["passwordReady"], true);
        let ready = parsed(&import_export_ready(&state, "a", "b", false));
        assert_eq!(ready["passwordsDiffer"], true);
        let ready = parsed(&import_export_ready(&state, "ab", "a", true));
        assert_eq!(ready["passwordsDiffer"], false);
        assert_eq!(
            parsed(&import_export_toggle("accounts", &state, false))["signIns"],
            false
        );
        assert_eq!(
            parsed(&import_export_toggle("settings", &state, false))["settings"],
            false
        );
        let no_sign_in = json!({ "accounts": false, "settings": false, "signIns": false }).to_string();
        let turned = parsed(&import_export_toggle("signIns", &no_sign_in, false));
        assert_eq!(turned["signIns"], true);
        assert_eq!(turned["accounts"], true);
        assert_eq!(parsed(&import_export_toggle("lock", &state, true))["lock"], true);
        let choose = parsed(&import_export_choose(false, "done"));
        assert_eq!(choose["apply"], true);
        assert_eq!(choose["closeExport"], true);
        assert_eq!(parsed(&import_export_choose(true, "done"))["apply"], false);
        let payload = parsed(&import_export_payload(&state, true, "pw", "file:///x"));
        assert_eq!(payload["password"], "pw");
        assert_eq!(payload["file"], "file:///x");
        let payload = parsed(&import_export_payload(&state, false, "pw", "file:///x"));
        assert_eq!(payload["password"], "");
        assert_eq!(
            import_export_target_name("2026-12-29"),
            "Mailbox 2026-12-29.mailbox"
        );
    }

    #[test]
    fn import_export_state_status_and_exported_toast() {
        let state = parsed(&import_export_state(
            r#"{"state":"running"}"#,
            r#"{"state":"done"}"#,
        ));
        assert_eq!(state["working"], true);
        assert_eq!(state["importing"], true);
        assert_eq!(state["exported"], "running");
        let exported = parsed(&import_export_exported(
            "done",
            r#"{"state":"done","file":"/home/x/Mailbox.mailbox"}"#,
        ));
        assert_eq!(exported["done"], true);
        assert_eq!(exported["base"], "Mailbox.mailbox");
        assert_eq!(exported["path"], "/home/x/Mailbox.mailbox");
        assert_eq!(parsed(&import_export_exported("running", "{}"))["done"], false);
        assert_eq!(parsed(&import_export_status("done", true))["kind"], "done");
        assert_eq!(parsed(&import_export_status("full", true))["tone"], "danger");
        assert_eq!(parsed(&import_export_status("", false))["kind"], "empty");
        assert_eq!(parsed(&import_export_status("", true))["kind"], "ready");
    }

    #[test]
    fn import_export_apps_lists_offered_addresses_once() {
        let apps = json!([
            { "name": "Thunderbird", "accounts": [
                { "address": "A@example.com", "kind": "imap" },
                { "address": "b@example.com", "kind": "pop" },
                { "address": "c@example.com", "kind": "imap", "added": true }
            ] },
            { "name": "Geary", "accounts": [{ "address": "a@example.com", "kind": "imap" }] },
            { "name": "Empty", "accounts": [] }
        ])
        .to_string();
        let result = parsed(&import_export_apps(&apps));
        assert_eq!(result["count"], 1);
        assert_eq!(result["names"], json!(["Thunderbird", "Geary"]));
        assert_eq!(result["offered"][0]["addresses"], json!(["a@example.com"]));
        assert_eq!(result["kind"], "offers");
        assert_eq!(parsed(&import_export_apps("null"))["kind"], "looking");
        assert_eq!(parsed(&import_export_apps("[]"))["kind"], "none");
        assert_eq!(
            parsed(&import_export_apps(r#"[{"name":"App","accounts":[{"address":"x","kind":"pop"}]}]"#))["kind"],
            "allHere"
        );
    }

    #[test]
    fn ai_commands_save_and_backend_selection() {
        assert_eq!(parsed(&ai_commands_of("not json")), json!({}));
        assert_eq!(ai_command(r#"{"codex":"x y"}"#, "codex"), "x y");
        assert_eq!(ai_command("", "codex"), "");
        let state = json!({
            "backendId": "codex", "command": "", "commandDraft": "  codex --x  ",
            "commands": "", "visible": true, "enabled": true
        })
        .to_string();
        let plan = parsed(&ai_save_command(&state));
        assert_eq!(plan["apply"], true);
        assert_eq!(plan["backend"], "codex");
        assert_eq!(plan["draft"], "codex --x");
        assert_eq!(plan["look"], true);
        assert_eq!(parsed(plan["commands"].as_str().unwrap())["codex"], "codex --x");
        let commands_text = plan["commands"].as_str().unwrap().to_owned();
        let deleting = json!({
            "backendId": "codex", "command": "codex --x", "commandDraft": " ",
            "commands": commands_text, "visible": false, "enabled": true
        })
        .to_string();
        let cleared = parsed(&ai_save_command(&deleting));
        assert_eq!(cleared["commands"], "");
        assert_eq!(cleared["draft"], "");
        assert_eq!(cleared["look"], false);
        let unchanged = json!({
            "backendId": "codex", "command": "x", "commandDraft": "x",
            "commands": "{}", "visible": true, "enabled": true
        })
        .to_string();
        assert_eq!(parsed(&ai_save_command(&unchanged))["apply"], false);

        let backends = json!([
            { "id": "claude", "state": "signedOut" },
            { "id": "codex", "state": "ready" }
        ])
        .to_string();
        assert_eq!(parsed(&ai_backend(&backends, ""))["id"], "codex");
        let chosen = json!([
            { "id": "claude", "state": "signedOut" },
            { "id": "codex", "state": "ready" }
        ])
        .to_string();
        assert_eq!(parsed(&ai_backend(&chosen, "claude"))["id"], "claude");
        assert_eq!(ai_no_backend(false, r#"[{"state":"missing","problem":""}]"#), false);
        assert_eq!(ai_no_backend(true, r#"[{"state":"missing","problem":""}]"#), true);
        assert_eq!(ai_no_backend(true, r#"[{"state":"missing"}]"#), false);
    }

    #[test]
    fn ai_command_status_and_words_kinds() {
        let backend = json!({
            "id": "claude", "name": "Claude Code", "state": "ready",
            "path": "/bin/claude", "version": "1.2", "problem": ""
        })
        .to_string();
        assert_eq!(ai_command_typed(" a", "a"), false);
        assert_eq!(parsed(&ai_command_status(true, true, "a", &backend))["kind"], "typing");
        assert_eq!(parsed(&ai_command_status(false, false, "", &backend))["kind"], "checking");
        let found = parsed(&ai_command_status(false, true, "", &backend));
        assert_eq!(found["kind"], "found");
        assert_eq!(found["path"], "/bin/claude");
        let works = parsed(&ai_command_status(false, true, "CLAUDE=1 claude", &backend));
        assert_eq!(works["kind"], "worksPlain");
        assert_eq!(works["name"], "Claude Code");
        let backend_checked = json!({ "id": "claude", "command": "a" }).to_string();
        assert!(ai_command_checked(true, &backend_checked, "a"));
        assert!(!ai_command_checked(false, &backend_checked, "a"));
        assert!(ai_command_fails(true, "a", r#"{"state":"missing"}"#));
        assert!(!ai_command_fails(false, "a", r#"{"state":"missing"}"#));
        assert!(ai_needs_command(false, true, "claude", "claude", r#"{"state":"missing"}"#));
        assert!(!ai_needs_command(false, true, "codex", "claude", r#"{"state":"missing"}"#));
        let requested = parsed(&ai_request_models(true, true, true, r#"{"id":"codex","state":"ready"}"#));
        assert_eq!(requested["request"], true);
        assert_eq!(requested["id"], "codex");
        assert_eq!(
            parsed(&ai_request_models(true, true, true, r#"{"id":"codex","state":"signedOut"}"#))["request"],
            false
        );
        assert_eq!(ai_backend_hint_kind("ready"), "ready");
        assert_eq!(ai_backend_hint_kind("other"), "");
        assert_eq!(ai_backend_words_kind(true, false, "null"), "choose");
        assert_eq!(ai_backend_words_kind(false, true, "null"), "commandFails");
        assert_eq!(
            ai_backend_words_kind(false, false, r#"{"state":"missing"}"#),
            "missing"
        );
        assert_eq!(ai_agent_status_kind(false, true, 9.0), "paused");
        assert_eq!(ai_agent_status_kind(true, true, 0.0), "connected");
        assert_eq!(ai_agent_status_kind(true, false, 1.0), "notConnected");
        assert_eq!(ai_agent_status_kind(true, false, 0.0), "waiting");
    }

    #[test]
    fn agent_settings_plans_validate_stores_and_skip_null_writes() {
        let keys = r#"["appearance","compose"]"#;
        assert_eq!(agent_store_error("appearance", keys), "");
        assert_eq!(
            agent_store_error("ai", keys),
            "Mailbox has no settings named ai."
        );
        assert_eq!(
            parsed(&agent_read_plan("appearance", "mode", true, keys))["source"],
            "property"
        );
        assert_eq!(
            parsed(&agent_read_plan("compose", "undoSend", false, keys))["source"],
            "value"
        );
        let values = json!([
            ["appearance", "mode", "dark"],
            ["booking", "notify", null]
        ])
        .to_string();
        assert_eq!(
            parsed(&agent_write_plan(&values, keys))["error"],
            "Mailbox has no settings named booking."
        );
        let values = json!([
            ["appearance", "mode", "dark"],
            ["compose", "undoSend", null],
            ["appearance", "accent", 2]
        ])
        .to_string();
        let plan = parsed(&agent_write_plan(&values, keys));
        assert_eq!(plan["beforeReads"].as_array().unwrap().len(), 3);
        assert_eq!(plan["writes"].as_array().unwrap().len(), 2);
        assert_eq!(plan["changed"], json!(["appearance"]));
        let run = parsed(&agent_run_plan(
            "read",
            r#"{"keys":[["appearance","mode"]]}"#,
            keys,
        ));
        assert_eq!(run["op"], "read");
        assert_eq!(run["reads"][0]["name"], "mode");
        assert_eq!(
            parsed(&agent_run_plan("write", r#"{"values":[]}"#, keys))["op"],
            "write"
        );
        assert_eq!(parsed(&agent_run_plan("themes", "null", keys))["op"], "themes");
        assert_eq!(
            parsed(&agent_run_plan("other", "{}", keys))["error"],
            "Mailbox cannot do other in the window."
        );
    }

    #[test]
    fn agent_connect_defaults_mark_calendar_accounts() {
        let columns = json!([
            { "id": 7, "name": "Gmail", "calendar": true },
            { "id": 8, "name": "Work", "calendar": false }
        ])
        .to_string();
        let access = parsed(&agent_connect_read_only(&columns));
        assert_eq!(access["accounts"]["7"], json!(["read", "see"]));
        assert_eq!(access["accounts"]["8"], json!(["read"]));
        assert_eq!(access["later"], json!([]));
        assert_eq!(access["mailbox"], json!([]));
        let reset = parsed(&agent_connect_reset(&columns));
        assert_eq!(reset["kind"], "claude");
        assert_eq!(reset["name"], "");
        assert_eq!(reset["making"], false);
        assert_eq!(reset["access"]["accounts"]["7"], json!(["read", "see"]));
    }

    #[test]
    fn text_editor_refresh_where_and_problem_kinds() {
        let refresh = parsed(&text_editor_refresh(true, "  nvim  "));
        assert_eq!(refresh["check"], true);
        assert_eq!(refresh["command"], "nvim");
        assert_eq!(parsed(&text_editor_refresh(false, "nvim"))["check"], false);
        assert_eq!(
            parsed(&text_editor_where(r#"{"name":"Vim","terminal":""}"#))["kind"],
            "plain"
        );
        let where_term = parsed(&text_editor_where(r#"{"name":"Vim","terminal":"Kitty"}"#));
        assert_eq!(where_term["kind"], "terminal");
        assert_eq!(where_term["terminal"], "Kitty");
        assert_eq!(
            parsed(&text_editor_where(r#"{"name":"Vim","terminal":"your terminal"}"#))["kind"],
            "yourTerminal"
        );
        let not_found = parsed(&text_editor_problem_kind(r#"{"problem":"notFound","program":"nvim"}"#));
        assert_eq!(not_found["kind"], "notFound");
        assert_eq!(not_found["program"], "nvim");
        let no_wait = parsed(&text_editor_problem_kind(
            r#"{"problem":"noWait","name":"VS Code","fix":"code --wait"}"#,
        ));
        assert_eq!(no_wait["fix"], "code --wait");
        assert_eq!(
            parsed(&text_editor_problem_kind(r#"{"problem":"other"}"#))["kind"],
            "none"
        );
    }

    #[test]
    fn text_editor_status_and_test_outcomes() {
        assert_eq!(parsed(&text_editor_status("{}"))["kind"], "none");
        assert_eq!(
            parsed(&text_editor_status(r#"{"ok":false,"problem":"empty"}"#))["tone"],
            "danger"
        );
        let from_env = parsed(&text_editor_status(
            r#"{"ok":true,"fromEnv":"$EDITOR","name":"Bash","terminal":""}"#,
        ));
        assert_eq!(from_env["kind"], "fromEnv");
        assert_eq!(from_env["fromEnv"], "$EDITOR");
        assert_eq!(
            parsed(&text_editor_status(r#"{"ok":true,"name":"Neovim","terminal":"Kitty"}"#))["kind"],
            "defaultTerminal"
        );
        assert!(text_editor_test_handed_off("d", "d"));
        assert!(!text_editor_test_handed_off("x", "d"));
        let failed = parsed(&text_editor_test_ended("d", "d", "failed", "3", "{}", "sh"));
        assert_eq!(failed["kind"], "failed");
        assert_eq!(failed["detail"], "3");
        let problem = parsed(&text_editor_test_ended(
            "d",
            "d",
            "notStarted",
            r#"{"problem":"noWait","name":"sh","fix":"sh --wait"}"#,
            "{}",
            "sh",
        ));
        assert_eq!(problem["kind"], "problem");
        assert_eq!(problem["problem"]["fix"], "sh --wait");
        let fallback = parsed(&text_editor_test_ended("d", "d", "notStarted", "bad", "{}", "sh"));
        assert_eq!(fallback["kind"], "fallback");
        let ok = parsed(&text_editor_test_ended(
            "d",
            "d",
            "done",
            "",
            r#"{"terminal":"your terminal"}"#,
            "sh",
        ));
        assert_eq!(ok["kind"], "okYourTerminal");
        let ok_term = parsed(&text_editor_test_ended(
            "d",
            "d",
            "done",
            "",
            r#"{"terminal":"Kitty"}"#,
            "nvim",
        ));
        assert_eq!(ok_term["terminal"], "Kitty");
        let ok_plain = parsed(&text_editor_test_ended(
            "d",
            "d",
            "done",
            "",
            r#"{"terminal":""}"#,
            "gedit",
        ));
        assert_eq!(ok_plain["kind"], "ok");
        assert_eq!(
            parsed(&text_editor_test_ended("x", "d", "done", "", "{}", "sh"))["apply"],
            false
        );
    }

    #[test]
    fn account_sending_state_and_name_edit_decisions() {
        let account = json!({
            "id": 7, "name": "Gmail", "address": "sam@example.com", "signIn": "google",
            "addresses": [
                { "address": "sam@example.com", "name": "Sam", "own": true, "signature": null },
                { "address": "help@example.com", "name": "", "own": false, "signature": null }
            ]
        })
        .to_string();
        let state = parsed(&account_sending_state(&account));
        assert_eq!(state["own"]["address"], "sam@example.com");
        assert_eq!(state["aliases"][0]["address"], "help@example.com");
        assert_eq!(state["google"], true);
        let current = parsed(&account_sending_current(
            &state["addresses"].to_string(),
            &state["own"].to_string(),
            "HELP@example.com",
        ));
        assert_eq!(current["address"], "help@example.com");
        let current = parsed(&account_sending_current(
            &state["addresses"].to_string(),
            &state["own"].to_string(),
            "missing@example.com",
        ));
        assert_eq!(current["address"], "sam@example.com");
        assert_eq!(
            account_sending_start_name(&state["own"].to_string(), &state["own"].to_string(), &account),
            "Sam"
        );
        assert_eq!(
            account_sending_start_name(
                r#"{"address":"x","name":""}"#,
                r#"{"address":"y","name":""}"#,
                &account,
            ),
            "Gmail"
        );
        let help = parsed(&account_sending_current(
            &state["addresses"].to_string(),
            &state["own"].to_string(),
            "help@example.com",
        ));
        assert_eq!(
            account_sending_search_key(false, &account, &help.to_string()),
            "7:help@example.com"
        );
        assert_eq!(
            account_sending_search_key(true, &account, &help.to_string()),
            ""
        );
        let name = parsed(&account_sending_commit_name("  Sam Rivera ", "Sam Rivera"));
        assert_eq!(name["save"], false);
        let name = parsed(&account_sending_commit_name("  Sam Rivera ", ""));
        assert_eq!(name["save"], true);
        assert_eq!(name["name"], "Sam Rivera");
        assert_eq!(account_sending_restore_name("Sam"), "Sam");
        let ask = parsed(&account_sending_ask("help@example.com"));
        assert_eq!(ask["address"], "help@example.com");
        let edit = parsed(&account_sending_edit(
            r#"{"address":"help@example.com","name":"Support"}"#,
        ));
        assert_eq!(edit["address"], "help@example.com");
        assert_eq!(edit["name"], "Support");
        let new_edit = parsed(&account_sending_edit("null"));
        assert_eq!(new_edit["editing"], Value::Null);
        assert_eq!(new_edit["address"], "");
        let accepted = parsed(&account_sending_edit_accept(
            "null",
            "  help@example.com ",
            " Support ",
        ));
        assert_eq!(accepted["save"], true);
        assert_eq!(accepted["address"], "help@example.com");
        assert_eq!(accepted["name"], "Support");
        let edited = parsed(&account_sending_edit_accept(
            r#"{"address":"help@example.com","name":"Old"}"#,
            "ignored",
            " New ",
        ));
        assert_eq!(edited["address"], "help@example.com");
        assert_eq!(edited["name"], "New");
        let empty = parsed(&account_sending_edit_accept("null", "  ", "x"));
        assert_eq!(empty["save"], false);
    }
}
