//! Toolkit-free state and rules for `AddAccount.qml` (account onboarding and the import of
//! accounts from other mail apps, docs/adr/0016 and 0027).
//!
//! The module owns the wizard's derived state, copy-selection kinds, provider/account checks,
//! import selection and queue planning, request record builders and the transition plans for
//! bridge answers and user actions. QML keeps the item tree, animations, timers, focus calls,
//! dialogs, `qsTr` text, bridge calls (`AccountSetup`, `MailService`, `Migrate`) and the actual
//! QML property mutations. Functions take JSON state and return JSON decisions/plans:
//! `{ updates: {...}, actions: [{ kind, ... }] }`. Localized text stays in QML.

use serde_json::{Map, Value, json};

const KEYRING_KIND: &str = "keyring";

fn parse_value(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn parse_state(text: &str) -> Value {
    parse_value(text)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn string(value: &Value, key: &str) -> String {
    text(value, key).to_owned()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn number(value: &Value, key: &str) -> f64 {
    value
        .get(key)
        .and_then(|item| {
            item.as_f64()
                .or_else(|| item.as_i64().map(|n| n as f64))
                .or_else(|| item.as_u64().map(|n| n as f64))
        })
        .unwrap_or(0.0)
}

fn integer(value: &Value, key: &str) -> i64 {
    value
        .get(key)
        .and_then(|item| {
            item.as_i64()
                .or_else(|| item.as_f64().map(|n| n.trunc() as i64))
        })
        .unwrap_or(0)
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn present(value: &Value, key: &str) -> bool {
    !matches!(value.get(key), None | Some(Value::Null))
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn json_string_list(values: impl IntoIterator<Item = String>) -> Value {
    Value::Array(values.into_iter().map(Value::String).collect())
}

fn non_empty(value: &str) -> bool {
    !value.trim().is_empty()
}

fn no_refusal_for(state: &Value) -> &'static str {
    if flag(state, "googleSignIn") {
        "none"
    } else {
        "limit"
    }
}

fn current_app(state: &Value) -> Option<Value> {
    let queue = array(state, "importQueue");
    let index = integer(state, "importIndex");
    if index < 0 || index as usize >= queue.len() {
        return None;
    }
    queue[index as usize].get("account").cloned()
}

fn importing(state: &Value) -> bool {
    let len = array(state, "importQueue").len() as i64;
    let index = integer(state, "importIndex");
    index >= 0 && index < len
}

fn import_done_count(state: &Value) -> usize {
    array(state, "importResults")
        .iter()
        .filter(|row| flag(row, "done"))
        .count()
}

/// The security display name used by the facts rows.
pub fn security_name(security: &str) -> &'static str {
    if security == "tls" { "TLS" } else { "STARTTLS" }
}

/// Whether an account found in another mail app can be added (not already in Mailbox, not POP,
/// with settings Mailbox can take).
pub fn can_import(account: &Value) -> bool {
    !flag(account, "added")
        && text(account, "kind") != "pop"
        && account.get("found").is_some_and(is_truthy)
}

/// Same address up to outer whitespace and letter case.
pub fn same_address(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn app_groups(mail_apps: &Value) -> &[Value] {
    mail_apps.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn account_rows(mail_apps: &Value) -> Vec<(String, usize, usize)> {
    let mut rows = Vec::new();
    for (g, app) in app_groups(mail_apps).iter().enumerate() {
        for (i, _) in array(app, "accounts").iter().enumerate() {
            rows.push((format!("{g}/{i}"), g, i));
        }
    }
    rows
}

fn row_at<'a>(mail_apps: &'a Value, g: usize, i: usize) -> Option<&'a Value> {
    app_groups(mail_apps)
        .get(g)
        .and_then(|app| app.get("accounts"))
        .and_then(Value::as_array)
        .and_then(|accounts| accounts.get(i))
}

fn row_for_key<'a>(mail_apps: &'a Value, key: &str) -> Option<(usize, usize)> {
    let (g, i) = key.split_once('/')?;
    let g = g.parse::<usize>().ok()?;
    let i = i.parse::<usize>().ok()?;
    row_at(mail_apps, g, i).map(|_| (g, i))
}

/// The choose-step rows, each `{ key, app, account }` in app/account order.
pub fn import_rows(mail_apps: &Value) -> Value {
    let mut rows = Vec::new();
    for (key, g, i) in account_rows(mail_apps) {
        if let (Some(app), Some(account)) = (app_groups(mail_apps).get(g), row_at(mail_apps, g, i)) {
            rows.push(json!({ "key": key, "app": app, "account": account }));
        }
    }
    Value::Array(rows)
}

pub fn import_app_names(mail_apps: &Value) -> Vec<String> {
    let mut names = Vec::new();
    for app in app_groups(mail_apps) {
        let name = string(app, "name");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

pub fn import_addresses(mail_apps: &Value) -> Vec<String> {
    let mut addresses = Vec::new();
    for (_, g, i) in account_rows(mail_apps) {
        let Some(account) = row_at(mail_apps, g, i) else {
            continue;
        };
        if !can_import(account) {
            continue;
        }
        let address = string(account, "address").to_lowercase();
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    addresses
}

pub fn import_count(mail_apps: &Value, checked: &Value) -> usize {
    let mut count = 0;
    for (key, g, i) in account_rows(mail_apps) {
        let Some(account) = row_at(mail_apps, g, i) else {
            continue;
        };
        if can_import(account)
            && checked.get(&key).and_then(Value::as_bool) == Some(true)
        {
            count += 1;
        }
    }
    count
}

/// The choose step's checked map: each addable address on once, at its first app's row.
pub fn choose_imports(mail_apps: &Value) -> Value {
    let mut on = Map::new();
    let mut seen: Vec<String> = Vec::new();
    for (key, g, i) in account_rows(mail_apps) {
        let Some(account) = row_at(mail_apps, g, i) else {
            continue;
        };
        if !can_import(account) {
            continue;
        }
        let address = string(account, "address").to_lowercase();
        if seen.contains(&address) {
            continue;
        }
        seen.push(address);
        on.insert(key, Value::Bool(true));
    }
    Value::Object(on)
}

/// Toggle one row's check; off once per address. Returns `{ changed, checked }`.
pub fn toggle_import(mail_apps: &Value, checked: &Value, key: &str) -> Value {
    let Some((g, i)) = row_for_key(mail_apps, key) else {
        return json!({ "changed": false, "checked": checked });
    };
    let Some(account) = row_at(mail_apps, g, i) else {
        return json!({ "changed": false, "checked": checked });
    };
    if !can_import(account) {
        return json!({ "changed": false, "checked": checked });
    }
    let mut on = checked.as_object().cloned().unwrap_or_default();
    let was_on = on.get(key).is_some_and(is_truthy);
    if was_on {
        on.remove(key);
    } else {
        let row_address = string(account, "address");
        for (other_key, og, oi) in account_rows(mail_apps) {
            if other_key == key {
                continue;
            }
            if let Some(other) = row_at(mail_apps, og, oi)
                && same_address(&string(other, "address"), &row_address)
            {
                on.remove(&other_key);
            }
        }
        on.insert(key.to_owned(), Value::Bool(true));
    }
    json!({ "changed": true, "checked": Value::Object(on) })
}

/// The queue of the list's checked addable rows: `[{ account, app }]`.
pub fn start_import_queue(mail_apps: &Value, checked: &Value) -> Value {
    let mut queue = Vec::new();
    for (key, g, i) in account_rows(mail_apps) {
        let Some(account) = row_at(mail_apps, g, i) else {
            continue;
        };
        if !can_import(account)
            || checked.get(&key).and_then(Value::as_bool) != Some(true)
        {
            continue;
        }
        let app_name = string(app_groups(mail_apps).get(g).unwrap_or(&Value::Null), "name");
        queue.push(json!({ "account": account, "app": app_name }));
    }
    Value::Array(queue)
}

#[derive(Default)]
struct Updates(Map<String, Value>);

impl Updates {
    fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_owned(), value);
    }

    fn null(&mut self, key: &str) {
        self.set(key, Value::Null);
    }

    fn finish(self, actions: Vec<Value>) -> String {
        to_json(json!({ "updates": Value::Object(self.0), "actions": actions }))
    }
}

fn act(kind: &str) -> Value {
    json!({ "kind": kind })
}

fn act_with(kind: &str, extra: Value) -> Value {
    let mut value = extra;
    if let Value::Object(map) = &mut value {
        map.insert("kind".into(), json!(kind));
        value
    } else {
        json!({ "kind": kind })
    }
}

fn parse_plan(text: &str) -> Value {
    parse_value(text)
}

fn plan_with(updates: Value, actions: Vec<Value>) -> String {
    to_json(json!({ "updates": updates, "actions": actions }))
}

fn no_plan() -> String {
    plan_with(json!({}), Vec::new())
}

/// Fill fields from a `found` answer: settings and `found` for the form.
pub fn fill_fields(answer: &Value) -> Value {
    let settings = get(answer, "settings");
    let imap = get(settings, "imap");
    let smtp = get(settings, "smtp");
    json!({
        "found": answer,
        "confirmed": false,
        "user": get(settings, "user").clone(),
        "imapHost": get(imap, "host").clone(),
        "imapSecurity": get(imap, "security").clone(),
        "imapPort": get(imap, "port").clone(),
        "smtpHost": get(smtp, "host").clone(),
        "smtpSecurity": get(smtp, "security").clone(),
        "smtpPort": get(smtp, "port").clone(),
        "sentCopy": get(settings, "sent_copy").clone(),
    })
}

fn settings_object(state: &Value) -> Value {
    let server = |host_key: &str, port_key: &str, security_key: &str| {
        json!({
            "host": string(state, host_key).trim().to_owned(),
            "port": integer(state, port_key),
            "security": string(state, security_key),
        })
    };
    json!({
        "imap": server("imapHost", "imapPort", "imapSecurity"),
        "smtp": server("smtpHost", "smtpPort", "smtpSecurity"),
        "user": string(state, "user").trim().to_owned(),
        "sent_copy": flag(state, "sentCopy"),
    })
}

pub fn settings_json(state: &Value) -> String {
    to_json(settings_object(state))
}

fn app_password_text(password: &str) -> String {
    password.chars().filter(|c| !c.is_whitespace()).collect()
}

fn app_password_valid(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|b| b.is_ascii_alphabetic())
}

fn sent_password_value(state: &Value) -> String {
    if text(state, "checkStep") == "gmailPassword" {
        app_password_text(&string(state, "password"))
    } else {
        string(state, "password")
    }
}

pub fn sent_password(state: &Value) -> String {
    sent_password_value(state)
}

pub fn check_request_json(state: &Value) -> String {
    let found = get(state, "found");
    let has_found = present(state, "found");
    let check_step = text(state, "checkStep");
    let certificate = if check_step == "proton" {
        get(state, "bridgeCertificate").clone()
    } else {
        Value::Null
    };
    let jmap = if has_found
        && is_truthy(get(found, "jmap"))
        && check_step != "manual"
        && check_step != "proton"
    {
        get(found, "jmap").clone()
    } else {
        Value::Null
    };
    let mut request = Map::new();
    request.insert(
        "address".into(),
        json!(string(state, "address").trim().to_owned()),
    );
    request.insert("settings".into(), settings_object(state));
    request.insert(
        "fallback_user".into(),
        if has_found {
            get(found, "fallback_user").clone()
        } else {
            Value::Null
        },
    );
    request.insert("certificate".into(), certificate);
    request.insert("jmap".into(), jmap);
    to_json(Value::Object(request))
}

fn provider_name(state: &Value) -> String {
    let found = get(state, "found");
    if present(state, "found") {
        let name = string(found, "name");
        if !name.is_empty() {
            return name;
        }
    }
    domain_of(&string(state, "address"))
}

fn domain_of(address: &str) -> String {
    match address.rfind('@') {
        Some(index) => address[index + 1..].trim().to_lowercase(),
        None => String::new(),
    }
}

fn preset_of(state: &Value) -> String {
    let found = get(state, "found");
    if present(state, "found") {
        string(found, "known")
    } else {
        String::new()
    }
}

fn has_settings(state: &Value) -> bool {
    present(state, "found") && present(get(state, "found"), "settings")
}

fn unverified(state: &Value) -> bool {
    present(state, "found")
        && text(get(state, "found"), "source") != "none"
        && get(state, "found").get("verified").and_then(Value::as_bool) == Some(false)
}

fn google_address(state: &Value) -> bool {
    present(state, "found")
        && (text(get(state, "found"), "known") == "gmail"
            || text(get(state, "found"), "profile") == "google")
}

fn workspace(state: &Value) -> bool {
    let domain = domain_of(&string(state, "address"));
    !domain.is_empty() && domain != "gmail.com" && domain != "googlemail.com"
}

fn result_kind(state: &Value) -> &'static str {
    if text(state, "step") != "address"
        || !present(state, "found")
        || text(state, "busy") == "finding"
    {
        return "";
    }
    if google_address(state) {
        return "google";
    }
    let found = get(state, "found");
    match text(found, "profile") {
        "microsoft" => return "microsoft",
        "proton" => return "proton",
        _ => {}
    }
    if text(found, "source") == "none" {
        return "notFound";
    }
    if !app_password_hint(&preset_of(state)).is_empty() {
        return "provider";
    }
    if unverified(state) {
        "unverified"
    } else {
        "settings"
    }
}

fn app_password_hint(preset: &str) -> &'static str {
    match preset {
        "fastmail" => "fastmail",
        "icloud" => "icloud",
        "yahoo" => "yahoo",
        _ => "",
    }
}

fn wants_password(state: &Value) -> bool {
    let result = result_kind(state);
    matches!(result, "provider" | "settings")
        || (result == "unverified" && flag(state, "confirmed"))
}

fn consent_or_keyring_error(state: &Value) -> bool {
    let found = get(state, "found");
    present(state, "found")
        && (is_truthy(get(found, "calendar_host")) || text(found, "profile") == "generic")
}

fn calendar_kind(state: &Value) -> String {
    if present(state, "calendarProblem") {
        string(get(state, "calendarProblem"), "kind")
    } else {
        String::new()
    }
}

fn calendar_address_card(state: &Value) -> bool {
    matches!(
        calendar_kind(state).as_str(),
        "not_found" | "not_calendar" | "invalid" | "offline"
    )
}

fn calendar_start(state: &Value) -> String {
    if present(state, "found") && is_truthy(get(get(state, "found"), "calendar_host")) {
        string(get(state, "found"), "calendar_host")
    } else {
        domain_of(&string(state, "address"))
    }
}

fn checking_host(state: &Value) -> String {
    let request = get(state, "calendarRequest");
    let url = if present(state, "calendarRequest") {
        string(request, "url")
    } else {
        String::new()
    };
    if let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .or_else(|| {
            if url.len() >= 7 && url[..7].eq_ignore_ascii_case("http://") {
                Some(&url[7..])
            } else if url.len() >= 8 && url[..8].eq_ignore_ascii_case("https://") {
                Some(&url[8..])
            } else {
                None
            }
        })
    {
        let host: String = rest
            .chars()
            .take_while(|c| !matches!(c, '/' | ':' | '?' | '#'))
            .collect();
        if !host.is_empty() {
            return host;
        }
    }
    calendar_start(state)
}

fn jmap_session(state: &Value) -> String {
    if present(state, "checked") {
        let checked = get(state, "checked");
        if present(checked, "jmap") && !matches!(get(checked, "jmap"), Value::Null) {
            return string(checked, "jmap");
        }
        return String::new();
    }
    let found = get(state, "found");
    if present(state, "found")
        && is_truthy(get(found, "jmap"))
        && text(state, "step") != "manual"
        && text(state, "checkStep") != "manual"
    {
        string(found, "jmap")
    } else {
        String::new()
    }
}

fn jmap_host_from_session(session: &str) -> String {
    let Some(rest) = session.strip_prefix("https://") else {
        return session.to_owned();
    };
    let host: String = rest
        .chars()
        .take_while(|c| !matches!(c, '/' | ':' | '?' | '#'))
        .collect();
    if host.is_empty() {
        session.to_owned()
    } else {
        host
    }
}

fn client_file_ok(client_file: &Value) -> bool {
    flag(client_file, "ok")
}

fn working(state: &Value) -> bool {
    !text(state, "busy").is_empty()
}

fn problem_kind(state: &Value) -> String {
    if present(state, "problem") {
        string(get(state, "problem"), "kind")
    } else {
        String::new()
    }
}

fn sending_problem(state: &Value) -> bool {
    present(state, "problem") && text(get(state, "problem"), "side") == "smtp"
}

fn connecting(state: &Value) -> bool {
    let busy = text(state, "busy");
    matches!(busy, "imap" | "smtp" | "saving")
        || (busy == "calendar" && text(state, "step") != "calendar")
}

fn in_browser(state: &Value) -> bool {
    matches!(text(state, "step"), "google" | "microsoft")
}

fn google_state(state: &Value) -> String {
    if text(state, "step") == "google" && present(state, "googleError") {
        string(get(state, "googleError"), "state")
    } else {
        String::new()
    }
}

fn google_refusal(state: &Value) -> bool {
    matches!(
        google_state(state).as_str(),
        "refused" | "refusedAdmin" | "denied" | "partial"
    )
}

fn waiting_for_google(state: &Value) -> bool {
    text(state, "step") == "google"
        && text(state, "browserIssuer") == "google"
        && !present(state, "googleError")
        && text(state, "busy").is_empty()
        && !present(state, "pendingAnswer")
}

fn error_in_help_or_sync(kind: &str) -> bool {
    matches!(
        kind,
        "password" | "connect" | "offline" | "keyring" | "failed"
    )
}

fn primary_text_spec(state: &Value) -> Value {
    let step = text(state, "step");
    let busy = text(state, "busy");
    let result = result_kind(state);
    let pkind = problem_kind(state);
    let gstate = google_state(state);
    if flag(state, "connected") {
        return json!({ "key": "connected" });
    }
    if step == "importChoose" {
        let n = import_count(get(state, "mailApps"), get(state, "importChecked"));
        return if n == 1 {
            json!({ "key": "addOneAccount" })
        } else {
            json!({ "key": "addAccounts", "count": n })
        };
    }
    if step == "importSummary" {
        return json!({ "key": "openInbox" });
    }
    if step == "importSignIn" {
        let import_kind = current_app(state)
            .map(|account| string(&account, "kind"))
            .unwrap_or_default();
        if import_kind == "google" {
            return json!({ "key": "continueGoogle" });
        }
        if import_kind == "microsoft" {
            return json!({ "key": "continueMicrosoft" });
        }
        return if matches!(
            pkind.as_str(),
            "password" | "connect" | "offline" | "keyring" | "failed"
        ) {
            json!({ "key": "tryAgain" })
        } else {
            json!({ "key": "continue" })
        };
    }
    if step == "calendar" {
        let kind = calendar_kind(state);
        return if kind == "other_host" {
            json!({ "key": "useHost", "host": calendar_host(state) })
        } else if kind == "offline" {
            json!({ "key": "tryAgain" })
        } else {
            json!({ "key": "connect" })
        };
    }
    if step == "gmail" {
        return json!({ "key": "continueGoogle" });
    }
    if step == "gmailPassword" {
        return if pkind == "password" && !sending_problem(state) {
            json!({ "key": "tryAgain" })
        } else {
            json!({ "key": "continue" })
        };
    }
    if step == "gmailHelp" {
        return json!({ "key": "openTwoStep" });
    }
    if step == "ownApp" {
        let file = get(state, "clientFile");
        return if !present(state, "clientFile") {
            json!({ "key": "chooseJson" })
        } else if client_file_ok(file) {
            json!({ "key": "continueGoogle" })
        } else {
            json!({ "key": "chooseAnotherJson" })
        };
    }
    if step == "gmailCalendar" {
        let no = text(state, "refusedBy") == "none";
        let not_connected = text(state, "calendarSignIn") != "connected";
        return if no && not_connected {
            json!({ "key": "signInCalendar" })
        } else if importing(state) {
            json!({ "key": "continue" })
        } else {
            json!({ "key": "goToMail" })
        };
    }
    if step == "ownAppTesting" {
        return json!({ "key": "signInAgain" });
    }
    if matches!(gstate.as_str(), "refused" | "refusedAdmin") {
        return json!({ "key": "useAppPassword" });
    }
    if matches!(gstate.as_str(), "denied" | "partial") {
        return json!({ "key": "signInAgain" });
    }
    if in_browser(state) {
        let dup = present(state, "googleError")
            && text(get(state, "googleError"), "state") == "duplicate";
        return if dup {
            json!({ "key": "openIt" })
        } else {
            json!({ "key": "tryAgain" })
        };
    }
    if step == "microsoftConfirm" {
        return if busy == "saving" {
            json!({ "key": "adding" })
        } else {
            json!({ "key": "addAccount" })
        };
    }
    if pkind == "duplicate" {
        return json!({ "key": "openIt" });
    }
    if step == "limits" {
        return json!({ "key": "continue" });
    }
    if step == "proton" {
        let bridge = text(state, "bridge");
        if bridge == "trust" {
            return json!({ "key": "trustConnect" });
        }
        if bridge == "notRunning" || bridge == "looking" {
            return json!({ "key": "tryAgain" });
        }
    }
    if step == "address" {
        match result {
            "proton" => {
                let known = present(state, "found")
                    && text(get(state, "found"), "from") == "profile";
                return json!({ "key": if known { "setUpBridge" } else { "useBridge" } });
            }
            "google" => {
                return if flag(state, "googleSignIn") {
                    json!({ "key": "continueGoogle" })
                } else {
                    json!({ "key": "continue" })
                };
            }
            "microsoft" => return json!({ "key": "continueMicrosoft" }),
            "notFound" => return json!({ "key": "typeSettings" }),
            "unverified" if !flag(state, "confirmed") => {
                return json!({ "key": "useTheseServers" });
            }
            _ => {}
        }
        if !wants_password(state) {
            return json!({ "key": "continue" });
        }
        return if error_in_help_or_sync(&pkind) {
            json!({ "key": "tryAgain" })
        } else {
            json!({ "key": "continue" })
        };
    }
    if error_in_help_or_sync(&pkind) {
        return json!({ "key": "tryAgain" });
    }
    json!({ "key": "connect" })
}

fn calendar_host(state: &Value) -> String {
    if present(state, "calendarProblem") {
        string(get(state, "calendarProblem"), "host")
    } else {
        String::new()
    }
}

fn primary_icon(state: &Value) -> &'static str {
    let step = text(state, "step");
    let gstate = google_state(state);
    let result = result_kind(state);
    if flag(state, "connected") {
        return "check";
    }
    let client_ok = present(state, "clientFile") && client_file_ok(get(state, "clientFile"));
    let text_spec = primary_text_spec(state);
    let sign_calendar = text(&text_spec, "key") == "signInCalendar";
    let import_kind = current_app(state)
        .map(|account| string(&account, "kind"))
        .unwrap_or_default();
    if matches!(step, "gmail" | "ownAppTesting")
        || matches!(gstate.as_str(), "denied" | "partial")
        || (step == "ownApp" && client_ok)
        || (step == "gmailCalendar" && sign_calendar)
    {
        return "google";
    }
    if matches!(gstate.as_str(), "refused" | "refusedAdmin") {
        return "lock";
    }
    if step == "gmailHelp" {
        return "external";
    }
    if step == "ownApp" {
        return "file";
    }
    if step == "importSignIn" && import_kind == "google" {
        return "google";
    }
    if result == "microsoft" || (step == "importSignIn" && import_kind == "microsoft") {
        return "microsoft";
    }
    ""
}

fn primary_enabled(state: &Value) -> bool {
    if flag(state, "connected") {
        return true;
    }
    if working(state) {
        return false;
    }
    let pkind = problem_kind(state);
    if pkind == "duplicate" {
        return true;
    }
    let step = text(state, "step");
    let password = string(state, "password");
    match step {
        "importChoose" => {
            return import_count(get(state, "mailApps"), get(state, "importChecked")) > 0;
        }
        "importSignIn" => {
            let import_kind = current_app(state)
                .map(|account| string(&account, "kind"))
                .unwrap_or_default();
            return import_kind != "imap" || !password.is_empty();
        }
        "address" => {
            if wants_password(state) {
                return !password.is_empty();
            }
            return !result_kind(state).is_empty() || flag(state, "addressValid");
        }
        "manual" => {
            return !password.is_empty()
                && non_empty(&string(state, "imapHost"))
                && non_empty(&string(state, "smtpHost"))
                && non_empty(&string(state, "user"));
        }
        "gmailPassword" => {
            return flag(state, "addressValid")
                && app_password_valid(&app_password_text(&password));
        }
        "proton" if text(state, "bridge") == "password" => {
            return !password.is_empty();
        }
        "calendar" => {
            let kind = calendar_kind(state);
            if kind == "password" {
                return !string(state, "calendarPassword").is_empty();
            }
            if kind == "offline" || kind == "other_host" {
                return true;
            }
            return non_empty(&string(state, "calendarUrl"));
        }
        _ => {}
    }
    true
}

fn primary_loading(state: &Value) -> bool {
    if flag(state, "connected") {
        return false;
    }
    let busy = text(state, "busy");
    let step = text(state, "step");
    busy == "finding"
        || connecting(state)
        || (step == "calendar" && busy == "calendar")
        || (step == "proton" && text(state, "bridge") == "looking")
        || busy == "client"
        || text(state, "calendarSignIn") == "waiting"
}

fn primary_loading_text_key(state: &Value) -> &'static str {
    let busy = text(state, "busy");
    if busy == "finding" || (text(state, "step") == "proton" && text(state, "bridge") == "looking") {
        "looking"
    } else if text(state, "calendarSignIn") == "waiting" {
        "waiting"
    } else if busy == "client" {
        "working"
    } else {
        "connecting"
    }
}

fn view_of(state: &Value) -> String {
    let hold = text(state, "hold");
    if !hold.is_empty() {
        return hold.to_owned();
    }
    let step = text(state, "step");
    if step == "welcome" {
        return "welcome".into();
    }
    if step == "importChoose" || step == "importSummary" {
        return step.to_owned();
    }
    if in_browser(state) {
        return if present(state, "googleError") {
            "browserError".into()
        } else {
            "waiting".into()
        };
    }
    if step == "microsoftConfirm" {
        return "confirm".into();
    }
    if step == "calendar" {
        return "calendar".into();
    }
    if connecting(state) || flag(state, "connected") {
        return "checking".into();
    }
    if matches!(
        step,
        "gmail" | "gmailPassword" | "gmailHelp" | "ownApp" | "gmailCalendar" | "ownAppTesting"
    ) {
        return step.to_owned();
    }
    match step {
        "address" => {
            if text(state, "busy") == "finding" && flag(state, "lookingShown") {
                "looking".into()
            } else if result_kind(state).is_empty() {
                "address".into()
            } else if wants_password(state) {
                "password".into()
            } else {
                "found".into()
            }
        }
        "proton" => {
            if text(state, "bridge") == "trust" {
                "trust".into()
            } else {
                "proton".into()
            }
        }
        _ => step.to_owned(),
    }
}

fn view_key(state: &Value) -> String {
    let view = view_of(state);
    let suffix = match view.as_str() {
        "found" => result_kind(state).to_owned(),
        "proton" => {
            if text(state, "bridge") == "password" {
                "password".into()
            } else {
                "setup".into()
            }
        }
        "calendar" => {
            if calendar_address_card(state) {
                "address".into()
            } else {
                calendar_kind(state)
            }
        }
        "browserError" if google_refusal(state) => google_state(state),
        _ => String::new(),
    };
    let mut key = format!("{view}/{suffix}");
    if importing(state) {
        key.push('/');
        key.push_str(&integer(state, "importIndex").to_string());
    }
    key
}

fn scene_mode(state: &Value) -> &'static str {
    let hold = text(state, "hold");
    if !hold.is_empty() {
        return match hold {
            "syncing" => "syncing",
            "done" => "done",
            _ => "rest",
        };
    }
    let view = view_of(state);
    if view == "welcome" {
        "idle"
    } else if view == "waiting"
        || view == "looking"
        || view == "checking"
        || working(state)
        || (text(state, "step") == "proton" && text(state, "bridge") == "looking")
    {
        "waiting"
    } else {
        "rest"
    }
}

fn compact_scene(state: &Value) -> bool {
    if !text(state, "hold").is_empty() {
        return false;
    }
    let shown = text(state, "shownView");
    matches!(
        shown,
        "manual"
            | "proton"
            | "trust"
            | "gmailPassword"
            | "gmailHelp"
            | "ownApp"
            | "gmailCalendar"
            | "ownAppTesting"
            | "importChoose"
    ) || (shown == "checking"
        && matches!(text(state, "step"), "manual" | "proton" | "gmailPassword"))
}

fn form_view(state: &Value) -> bool {
    !matches!(
        text(state, "shownView"),
        "welcome" | "waiting" | "syncing" | "done"
    )
}

fn banner_view(state: &Value) -> bool {
    matches!(
        text(state, "shownView"),
        "address"
            | "found"
            | "password"
            | "manual"
            | "limits"
            | "proton"
            | "trust"
            | "gmailPassword"
            | "importSignIn"
    )
}

fn keep_open(state: &Value) -> bool {
    let step = text(state, "step");
    flag(state, "connected")
        || !text(state, "hold").is_empty()
        || in_browser(state)
        || step == "microsoftConfirm"
        || step == "gmailCalendar"
        || step == "ownAppTesting"
        || (step == "ownApp" && flag(state, "ownForCalendar"))
        || importing(state)
        || step == "importSummary"
}

fn google_banner(state: &Value) -> Value {
    if !present(state, "googleError") {
        return Value::Null;
    }
    let st = string(get(state, "googleError"), "state");
    let tone = if st == "offline" || st == "partial" {
        "warning"
    } else if st == "duplicate" {
        ""
    } else {
        "danger"
    };
    let icon = if st == "offline" {
        "wifi-off"
    } else if st == "keyring" {
        "lock"
    } else if st == "duplicate" {
        "check"
    } else {
        "alert"
    };
    let text_kind = if st == "refused" { "limit" } else { "error" };
    json!({ "tone": tone, "icon": icon, "textKind": text_kind })
}

fn banner(state: &Value) -> Value {
    let pkind = problem_kind(state);
    let sending = sending_problem(state);
    match pkind.as_str() {
        "connect" => {
            if sending {
                json!({
                    "kind": "connectSmtp", "tone": "danger", "icon": "alert",
                    "actionKind": "editSending", "host": string(state, "smtpHost"),
                    "port": integer(state, "smtpPort"), "reasonKind": "", "address": ""
                })
            } else {
                json!({
                    "kind": "connectImap", "tone": "danger", "icon": "alert",
                    "actionKind": "edit", "host": string(state, "imapHost"),
                    "port": integer(state, "imapPort"), "reasonKind": "", "address": ""
                })
            }
        }
        "password" => {
            if sending {
                json!({
                    "kind": "passwordSmtp", "tone": "danger", "icon": "alert",
                    "actionKind": "editSending", "host": string(state, "smtpHost"),
                    "port": 0, "reasonKind": "", "address": ""
                })
            } else {
                Value::Null
            }
        }
        "certificate" => {
            let reason = if present(state, "problem") {
                string(get(state, "problem"), "reason")
            } else {
                String::new()
            };
            let reason_kind = match reason.as_str() {
                "unknown_issuer" | "expired" | "wrong_name" | "other" => reason,
                _ => "other".into(),
            };
            let host = if sending {
                string(state, "smtpHost")
            } else {
                string(state, "imapHost")
            };
            json!({
                "kind": "certificate", "tone": "danger", "icon": "shield-off",
                "actionKind": "edit", "host": host, "port": 0,
                "reasonKind": reason_kind, "address": ""
            })
        }
        "offline" => json!({
            "kind": "offline", "tone": "warning", "icon": "wifi-off",
            "actionKind": "", "host": "", "port": 0, "reasonKind": "", "address": ""
        }),
        "keyring" => json!({
            "kind": "keyring", "tone": "danger", "icon": "lock",
            "actionKind": "", "host": "", "port": 0, "reasonKind": "", "address": ""
        }),
        "duplicate" => json!({
            "kind": "duplicate", "tone": "", "icon": "check",
            "actionKind": "", "host": "", "port": 0, "reasonKind": "",
            "address": string(state, "address").trim().to_owned()
        }),
        "failed" => json!({
            "kind": "failed", "tone": "danger", "icon": "alert",
            "actionKind": "", "host": "", "port": 0, "reasonKind": "", "address": ""
        }),
        _ => Value::Null,
    }
}

fn password_error_kind(state: &Value) -> String {
    if text(state, "step") == "gmailPassword" {
        return gmail_password_error_kind(state);
    }
    if problem_kind(state) != "password" || sending_problem(state) {
        return String::new();
    }
    let preset = preset_of(state);
    match preset.as_str() {
        "fastmail" | "icloud" | "yahoo" => preset,
        _ => "generic".into(),
    }
}

fn gmail_password_error_kind(state: &Value) -> String {
    if text(state, "step") != "gmailPassword" {
        return String::new();
    }
    let pkind = problem_kind(state);
    if pkind == "password" && !sending_problem(state) {
        return "googleRejected".into();
    }
    let password = string(state, "password");
    if flag(state, "passwordTried")
        && !password.is_empty()
        && !app_password_valid(&app_password_text(&password))
    {
        return "googleShort".into();
    }
    String::new()
}

fn found_info(state: &Value) -> Value {
    let result = result_kind(state);
    let found = get(state, "found");
    let known = present(state, "found") && text(found, "from") == "profile";
    let domain = domain_of(&string(state, "address"));
    let provider = provider_name(state);
    let jmap_host = jmap_host_from_session(&jmap_session(state));
    let servers = if !jmap_host.is_empty() {
        json!({
            "kind": "jmap",
            "mail": format!("{jmap_host} · JMAP"),
            "sending": format!("{jmap_host} · JMAP"),
        })
    } else {
        let settings = settings_object(state);
        let imap = get(&settings, "imap");
        let smtp = get(&settings, "smtp");
        json!({
            "kind": "servers",
            "mail": format!("{} · {} · {}", text(imap, "host"), integer(imap, "port"), security_name(text(imap, "security"))),
            "sending": format!("{} · {} · {}", text(smtp, "host"), integer(smtp, "port"), security_name(text(smtp, "security"))),
        })
    };
    match result {
        "provider" => json!({
            "kind": "provider", "known": known, "domain": domain, "providerName": provider,
            "factsKind": "none"
        }),
        "microsoft" => json!({
            "kind": "microsoft", "known": known, "domain": domain, "providerName": provider,
            "factsKind": "none"
        }),
        "proton" => {
            if known {
                json!({ "kind": "protonKnown", "factsKind": "none" })
            } else {
                json!({ "kind": "protonCustom", "domain": domain, "factsKind": "protonBridge" })
            }
        }
        "unverified" => json!({
            "kind": "unverified",
            "fromProbe": present(state, "found") && text(found, "from") == "probe",
            "domain": domain, "factsKind": "servers",
            "mail": get(&servers, "mail").clone(), "sending": get(&servers, "sending").clone(),
            "facts": servers
        }),
        "settings" => json!({
            "kind": "settings", "domain": domain, "factsKind": "servers",
            "mail": get(&servers, "mail").clone(), "sending": get(&servers, "sending").clone(),
            "facts": servers
        }),
        "notFound" => json!({
            "kind": "notFound", "domain": domain, "factsKind": "none"
        }),
        _ => Value::Null,
    }
}

fn words_spec(state: &Value) -> Value {
    let view = view_of(state);
    let addr = string(state, "address").trim().to_owned();
    let domain = domain_of(&string(state, "address"));
    let provider = provider_name(state);
    match view.as_str() {
        "welcome" => json!({
            "key": if flag(state, "firstRun") { "welcomeFirst" } else { "welcomeOther" }
        }),
        "waiting" => json!({ "key": "waiting", "issuer": text(state, "browserIssuer") }),
        "browserError" => match google_state(state).as_str() {
            "refused" | "refusedAdmin" => json!({ "key": "googleRefused" }),
            "denied" => json!({ "key": "googleDenied" }),
            "partial" => json!({
                "key": "googlePartial",
                "address": if flag(state, "addressValid") { addr } else { String::new() }
            }),
            _ => json!({ "key": "waiting", "issuer": text(state, "browserIssuer") }),
        },
        "gmail" => json!({
            "key": "gmail", "from": text(state, "gmailFrom"),
            "workspace": workspace(state), "domain": domain, "address": addr
        }),
        "gmailPassword" => json!({ "key": "gmailPassword" }),
        "gmailHelp" => json!({ "key": "gmailHelp", "address": addr }),
        "ownApp" => json!({ "key": "ownApp" }),
        "gmailCalendar" => {
            let offer = text(state, "refusedBy") == "none"
                && text(state, "calendarSignIn") != "connected";
            json!({
                "key": if offer { "gmailCalendarOffer" } else { "gmailCalendarConnected" },
                "address": addr
            })
        }
        "ownAppTesting" => json!({
            "key": "ownAppTesting", "name": string(state, "addedName")
        }),
        "address" => json!({ "key": "address" }),
        "looking" => json!({ "key": "looking", "address": addr }),
        "found" => json!({ "key": "found", "address": addr }),
        "password" => json!({
            "key": "password", "providerName": provider, "address": addr
        }),
        "checking" => json!({
            "key": "checking", "providerName": provider, "address": addr
        }),
        "manual" => {
            let check = present(state, "found")
                && text(get(state, "found"), "source") != "none";
            json!({
                "key": if check { "manualCheck" } else { "manualNone" }, "domain": domain
            })
        }
        "proton" => json!({ "key": "proton" }),
        "trust" => json!({ "key": "trust" }),
        "limits" => json!({ "key": "limits" }),
        "confirm" => json!({
            "key": "confirm",
            "address": if present(state, "microsoftSignedIn") {
                string(get(state, "microsoftSignedIn"), "address")
            } else {
                String::new()
            }
        }),
        "calendar" => json!({ "key": "calendar" }),
        "syncing" => json!({ "key": "syncing" }),
        "done" => json!({ "key": "done", "address": string(state, "addedAddress") }),
        "importChoose" => {
            let names = import_app_names(get(state, "mailApps"));
            json!({ "key": "importChoose", "appNames": json_string_list(names) })
        }
        "importSignIn" => {
            let queue = array(state, "importQueue");
            let index = integer(state, "importIndex");
            let app_name = queue
                .get(index.max(0) as usize)
                .map(|entry| string(entry, "app"))
                .unwrap_or_default();
            json!({
                "key": "importSignIn",
                "address": addr,
                "index": index + 1,
                "total": queue.len(),
                "app": app_name
            })
        }
        "importSummary" => json!({
            "key": "importSummary", "done": import_done_count(state)
        }),
        _ => json!({ "key": "empty" }),
    }
}

fn import_steps_kinds(results: &Value) -> Value {
    let rows = results.as_array().cloned().unwrap_or_default();
    Value::Array(
        rows.iter()
            .map(|row| {
                if flag(row, "done") {
                    json!({
                        "state": "done",
                        "label": string(row, "address"),
                        "kind": "account",
                        "providerKind": string(row, "kind"),
                    })
                } else {
                    json!({
                        "state": "info",
                        "label": string(row, "address"),
                        "kind": "skipped",
                        "reason": string(row, "reason"),
                        "reasonKind": string(row, "reasonKind"),
                        "reasonArg": string(row, "reasonArg"),
                    })
                }
            })
            .collect(),
    )
}

fn focus_target(state: &Value) -> Value {
    let locked = connecting(state) || flag(state, "connected");
    if locked {
        return json!({ "target": "none", "select": false });
    }
    let shown = text(state, "shownView");
    let pkind = problem_kind(state);
    match shown {
        "welcome" => json!({ "target": "googleButton", "select": false }),
        "waiting" => json!({ "target": "sceneCancel", "select": false }),
        "gmail" | "gmailHelp" | "gmailCalendar" | "ownAppTesting" => {
            json!({ "target": "primary", "select": false })
        }
        "ownApp" => json!({ "target": "primary", "select": false }),
        "gmailPassword" => {
            if pkind == "password" {
                json!({ "target": "password", "select": true })
            } else if flag(state, "addressValid") {
                json!({ "target": "password", "select": false })
            } else {
                json!({ "target": "address", "select": false })
            }
        }
        "address" => {
            if !working(state) {
                json!({ "target": "address", "select": false })
            } else {
                json!({ "target": "none", "select": false })
            }
        }
        "password" => json!({
            "target": "password", "select": pkind == "password"
        }),
        "importSignIn" => {
            let import_kind = current_app(state)
                .map(|account| string(&account, "kind"))
                .unwrap_or_default();
            if import_kind != "imap" {
                json!({ "target": "primary", "select": false })
            } else {
                json!({ "target": "password", "select": pkind == "password" })
            }
        }
        "importChoose" => {
            let count = import_count(get(state, "mailApps"), get(state, "importChecked"));
            if count > 0 {
                json!({ "target": "primary", "select": false })
            } else {
                json!({ "target": "importListFirst", "select": false })
            }
        }
        "importSummary" => json!({ "target": "primary", "select": false }),
        "manual" => {
            let target = if flag(state, "focusSmtp") {
                "smtpHost"
            } else {
                "imapHost"
            };
            json!({ "target": target, "select": false, "resetFocusSmtp": true })
        }
        "proton" => {
            let bridge = text(state, "bridge");
            if bridge == "password" {
                json!({
                    "target": "bridgePassword", "select": pkind == "password"
                })
            } else if bridge == "looking" {
                json!({ "target": "protonLooking", "select": false })
            } else {
                json!({ "target": "primary", "select": false })
            }
        }
        "found" | "trust" | "limits" | "confirm" => {
            json!({ "target": "primary", "select": false })
        }
        "browserError" => json!({ "target": "browserErrorPrimary", "select": false }),
        "calendar" => {
            let kind = calendar_kind(state);
            if kind == "password" {
                json!({ "target": "calendarPassword", "select": false })
            } else if calendar_address_card(state) {
                json!({ "target": "calendarUrl", "select": false })
            } else if kind == "other_host" {
                json!({ "target": "primary", "select": false })
            } else {
                json!({ "target": "none", "select": false })
            }
        }
        _ => json!({ "target": "none", "select": false }),
    }
}

fn shown_links(state: &Value) -> Value {
    let shown = text(state, "shownView");
    let mut keys: Vec<&str> = Vec::new();
    match shown {
        "gmail" => {
            if !string(state, "ownProject").is_empty() {
                keys.push("password");
            }
        }
        "gmailPassword" => {
            if !flag(state, "googleSignIn") {
                keys.push("ownapp");
            }
        }
        "browserError" => {
            if text(state, "browserIssuer") != "google" {
                return json_string_list(Vec::new());
            }
            let gstate = google_state(state);
            if gstate == "refused" {
                keys.push("ownapp");
            } else if matches!(
                gstate.as_str(),
                "denied" | "partial" | "timedOut" | "noClient" | "badClient"
            ) {
                keys.push("password");
            }
        }
        "gmailHelp" => {
            if workspace(state) {
                if text(state, "refusedBy") != "admin" {
                    keys.push("ownapp");
                }
            } else {
                match text(state, "refusedBy") {
                    "none" => keys.push("signin"),
                    "limit" => keys.push("ownapp"),
                    _ => {}
                }
            }
        }
        "gmailCalendar" => {
            if text(state, "refusedBy") == "limit"
                && !workspace(state)
                && text(state, "calendarSignIn") != "connected"
            {
                keys.push("ownapp");
            }
        }
        _ => {}
    }
    json_string_list(keys.into_iter().map(str::to_owned))
}

fn settings_text_kind(state: &Value) -> Value {
    let shown = text(state, "shownView");
    let help = found_help_page(state, "app_password");
    let hint = app_password_hint(&preset_of(state));
    if !matches!(shown, "password" | "importSignIn") || help.is_empty() || hint.is_empty() {
        return Value::Null;
    }
    json!({ "kind": "openSettings", "providerName": provider_name(state) })
}

fn found_help_page(state: &Value, name: &str) -> String {
    if !present(state, "found") {
        return String::new();
    }
    let help = get(get(state, "found"), "help");
    if !is_truthy(help) {
        return String::new();
    }
    string(help, name)
}

pub fn help_page(found_json: &str, name: &str) -> String {
    let found = parse_value(found_json);
    if !is_truthy(&found) {
        return String::new();
    }
    string(get(&found, "help"), name)
}

fn primary_visible(state: &Value) -> bool {
    let shown = text(state, "shownView");
    shown != "browserError"
        || !(present(state, "googleError")
            && text(get(state, "googleError"), "state") == "badClient")
}

fn back_visible(state: &Value) -> bool {
    let shown = text(state, "shownView");
    if flag(state, "connected")
        || matches!(
            shown,
            "confirm" | "gmailCalendar" | "ownAppTesting" | "importSignIn" | "importSummary"
        )
    {
        return false;
    }
    if importing(state) {
        let import_check = current_app(state)
            .map(|account| string(&account, "check"))
            .unwrap_or_default();
        if matches!(shown, "proton" | "trust")
            || (shown == "manual" && !import_check.is_empty())
            || (shown == "gmailPassword" && !flag(state, "googleSignIn"))
        {
            return false;
        }
    }
    true
}

fn back_text_key(state: &Value) -> &'static str {
    let shown = text(state, "shownView");
    if shown == "calendar" {
        "skipCalendar"
    } else if (working(state) && text(state, "busy") != KEYRING_KIND)
        || (in_browser(state) && !google_refusal(state))
    {
        "cancel"
    } else {
        "back"
    }
}

/// Derive all state-driven rules from the snapshot. Returns JSON.
pub fn decide(state: &Value) -> Value {
    let import_apps = get(state, "mailApps");
    let checked = get(state, "importChecked");
    let result = result_kind(state);
    let pkind = problem_kind(state);
    let gstate = google_state(state);
    let app_password = app_password_text(&string(state, "password"));
    let app_valid = app_password_valid(&app_password);
    let cal_kind = calendar_kind(state);
    let cal_addr_card = calendar_address_card(state);
    let jmap_session = jmap_session(state);
    let jmap_host = jmap_host_from_session(&jmap_session);
    let imap_host = string(state, "imapHost");
    let smtp_host = string(state, "smtpHost");
    let calendar_copy_kind = if cal_kind == "other_host" {
        "otherHost"
    } else if cal_kind == "password" {
        "password"
    } else {
        "notFound"
    };
    let app_addresses = import_addresses(import_apps);
    let app_names = import_app_names(import_apps);
    let importing_now = importing(state);
    let import_done = import_done_count(state);
    let result_list: Value = json!({
        "preset": preset_of(state),
        "domain": domain_of(&string(state, "address")),
        "providerName": provider_name(state),
        "hasSettings": has_settings(state),
        "unverified": unverified(state),
        "googleAddress": google_address(state),
        "workspace": workspace(state),
        "appPasswordText": app_password,
        "appPasswordValid": app_valid,
        "working": working(state),
        "problemKind": pkind,
        "sendingProblem": sending_problem(state),
        "connecting": connecting(state),
        "wantsCalendar": consent_or_keyring_error(state),
        "calendarKind": cal_kind,
        "calendarAddressCard": cal_addr_card,
        "calendarHost": calendar_host(state),
        "calendarStart": calendar_start(state),
        "result": result,
        "wantsPassword": wants_password(state),
        "googleRefusal": google_refusal(state),
        "inBrowser": in_browser(state),
        "googleState": gstate,
        "noRefusal": no_refusal_for(state),
        "gmailPasswordErrorKind": gmail_password_error_kind(state),
        "passwordErrorKind": password_error_kind(state),
        "googleBanner": google_banner(state),
        "banner": banner(state),
        "primaryText": primary_text_spec(state),
        "primaryLoading": primary_loading(state),
        "primaryLoadingTextKey": primary_loading_text_key(state),
        "primaryIcon": primary_icon(state),
        "primaryEnabled": primary_enabled(state),
        "view": view_of(state),
        "viewKey": view_key(state),
        "sceneMode": scene_mode(state),
        "compactScene": compact_scene(state),
        "formView": form_view(state),
        "bannerView": banner_view(state),
        "keepOpen": keep_open(state),
        "locked": connecting(state) || flag(state, "connected"),
        "waitingForGoogle": waiting_for_google(state),
        "hasDetails": present(state, "googleError")
            && text(get(state, "googleError"), "details") != "",
        "importing": importing_now,
        "importCount": import_count(import_apps, checked),
        "importOffered": !app_addresses.is_empty(),
        "importAppNames": json_string_list(app_names),
        "importAddresses": json_string_list(app_addresses),
        "importDone": import_done,
        "importSteps": import_steps_kinds(get(state, "importResults")),
        "calendarTitleKey": calendar_copy_kind,
        "calendarBodyKey": calendar_copy_kind,
        "calendarDomain": domain_of(&string(state, "address")),
        "foundInfo": found_info(state),
        "words": words_spec(state),
        "focusTarget": focus_target(state),
        "shownLinks": shown_links(state),
        "settingsText": settings_text_kind(state),
        "jmapSession": jmap_session,
        "jmapHost": jmap_host,
        "mailHostShown": if !jmap_host.is_empty() { jmap_host.clone() } else { imap_host },
        "sendHostShown": if !jmap_host.is_empty() { jmap_host } else { smtp_host },
        "checkingHost": checking_host(state),
        "bridgePasswordErrorKind": if pkind == "password" && text(state, "step") == "proton" {
            "bridgeRejected"
        } else {
            ""
        },
        "isKeyringBusy": text(state, "busy") == KEYRING_KIND,
        "backVisible": back_visible(state),
        "backTextKey": back_text_key(state),
        "backEnabled": text(state, "busy") != "cancelling" && text(state, "busy") != "saving",
        "primaryVisible": primary_visible(state),
    });
    result_list
}

pub fn decide_json(state_json: &str) -> String {
    to_json(decide(&parse_state(state_json)))
}

pub fn decide_with_shown_json(state_json: &str, shown_view: &str) -> String {
    let mut state = parse_state(state_json);
    if let Value::Object(map) = &mut state {
        map.insert("shownView".into(), json!(shown_view));
    }
    to_json(decide(&state))
}

pub fn import_rows_json(mail_apps_json: &str) -> String {
    to_json(import_rows(&parse_value(mail_apps_json)))
}

pub fn choose_imports_json(mail_apps_json: &str) -> String {
    to_json(choose_imports(&parse_value(mail_apps_json)))
}
pub fn choose_imports_plan_json(mail_apps_json: &str) -> String {
    let mail_apps = parse_value(mail_apps_json);
    let checked = choose_imports(&mail_apps);
    plan_with(
        json!({
            "importChecked": checked,
            "problem": null,
            "step": "importChoose"
        }),
        Vec::new(),
    )
}

pub fn toggle_import_json(mail_apps_json: &str, checked_json: &str, key: &str) -> String {
    to_json(toggle_import(
        &parse_value(mail_apps_json),
        &parse_value(checked_json),
        key,
    ))
}

/// Everything importNext needs before calling Migrate.keepNames: the account's address and
/// labels when the result is a saved account under the same address.
pub fn import_keep_request(state: &Value, result: &Value) -> Value {
    if !present(state, "importQueue") || result.is_null() || !importing(state) {
        return Value::Null;
    }
    if !is_truthy(result) {
        return Value::Null;
    }
    let Some(account) = current_app(state) else {
        return Value::Null;
    };
    let done = flag(result, "done");
    let saved = string(result, "saved");
    let address = string(&account, "address");
    if !done || !saved.is_empty() && !same_address(&saved, &address) {
        return Value::Null;
    }
    if !done {
        return Value::Null;
    }
    json!({
        "address": address,
        "label": string(&account, "label"),
        "name": string(&account, "name"),
    })
}

fn materialize_reason(row: &mut Map<String, Value>) {
    if row.contains_key("reason") {
        return;
    }
    if let Some(Value::String(kind)) = row.get("reasonKind")
        && kind == "signedInInstead"
    {
        let arg = row
            .get("reasonArg")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        row.insert("reasonKind".into(), Value::String(kind.clone()));
        row.insert("reasonArg".into(), Value::String(arg));
        row.insert("reason".into(), Value::String(String::new()));
    }
}

fn end_import_plan(_state: &Value, results: &[Value], updates: &mut Updates, actions: &mut Vec<Value>) {
    updates.set("importIndex".into(), json!(-1));
    updates.set("importQueue".into(), json!([]));
    let done = results.iter().filter(|row| flag(row, "done")).count();
    if done > 0 {
        updates.set("step".into(), json!("importSummary"));
        updates.set("importResults".into(), Value::Array(results.to_vec()));
    } else {
        updates.set("importResults".into(), json!([]));
        updates.set("address".into(), json!(""));
        updates.null("found");
        updates.set("profile".into(), json!(""));
        updates.set("step".into(), json!("welcome"));
        let _ = actions;
    }
}

fn import_next_value(
    state: &Value,
    result: &Value,
    kept_name: &str,
) -> Value {
    let mut updates = Updates::default();
    let mut actions: Vec<Value> = vec![act("stopConnectedHold")];
    let mut results: Vec<Value> = array(state, "importResults").to_vec();
    let was_importing = importing(state);
    if !result.is_null() && was_importing {
        let Some(account) = current_app(state) else {
            return parse_plan(&plan_with(json!({}), Vec::new()));
        };
        let mut row = Map::new();
        row.insert("address".into(), json!(string(&account, "address")));
        row.insert("kind".into(), json!(string(&account, "kind")));
        row.insert("name".into(), json!(""));
        row.insert("calendars".into(), json!([]));
        row.insert("done".into(), json!(false));
        row.insert("reason".into(), json!(""));
        if let Value::Object(extra) = result {
            for (key, value) in extra {
                row.insert(key.clone(), value.clone());
            }
        }
        let saved = string(result, "saved");
        let account_address = string(&account, "address");
        let done = flag(result, "done");
        if done && !saved.is_empty() && !same_address(&saved, &account_address) {
            let mut first = row.clone();
            first.insert("address".into(), json!(saved));
            let mut second = row.clone();
            second.insert("done".into(), json!(false));
            second.insert("calendars".into(), json!([]));
            second.insert("reasonKind".into(), json!("signedInInstead"));
            second.insert("reasonArg".into(), json!(saved));
            second.remove("reason");
            materialize_reason(&mut second);
            results.push(Value::Object(first));
            results.push(Value::Object(second));
        } else {
            if done && !kept_name.is_empty() {
                row.insert("name".into(), json!(kept_name));
            }
            results.push(Value::Object(row));
        }
    }

    let cleanup = |updates: &mut Updates| {
        updates.set("connected".into(), json!(false));
        updates.set("busy".into(), json!(""));
        updates.null("problem");
        updates.null("checked");
        updates.null("calendar");
        updates.null("calendarProblem");
        updates.null("googleError");
        updates.null("microsoftSignedIn");
        updates.set("password".into(), json!(""));
        updates.set("passwordTried".into(), json!(false));
        updates.set("googleBlocked".into(), json!(false));
        updates.set("refusedBy".into(), json!(no_refusal_for(state)));
        updates.null("lastRefusal");
        updates.null("bridgeCertificate");
    };
    cleanup(&mut updates);

    let mut index = integer(state, "importIndex") + 1;
    let queue = array(state, "importQueue");
    loop {
        if index < 0 || index as usize >= queue.len() {
            updates.set("importIndex".into(), json!(index));
            end_import_plan(state, &results, &mut updates, &mut actions);
            return parse_plan(&updates.finish(actions));
        }
        let entry = &queue[index as usize];
        let Some(account) = entry.get("account") else {
            index += 1;
            continue;
        };
        let address = string(account, "address");
        let already = results.iter().any(|row| {
            flag(row, "done") && same_address(&string(row, "address"), &address)
        });
        if already {
            index += 1;
            continue;
        }
        updates.set("importIndex".into(), json!(index));
        updates.set("importResults".into(), Value::Array(results.clone()));
        updates.set("address".into(), json!(address));
        let found = get(account, "found").clone();
        if let Value::Object(fields) = fill_fields(&found) {
            for (key, value) in fields {
                updates.set(&key, value);
            }
        }
        updates.set(
            "profile".into(),
            json!(match text(account, "kind") {
                "google" => "google",
                "microsoft" => "microsoft",
                _ => "",
            }),
        );
        let is_proton = text(&found, "profile") == "proton";
        if is_proton {
            updates.set("resetPorts".into(), json!(true));
            actions.push(act("focusStepLater"));
            actions.push(act("setUpBridge"));
            return parse_plan(&updates.finish(actions));
        }
        let needs_check = flag(account, "needs_check");
        let kind = text(account, "kind");
        let next_step = if needs_check {
            "manual"
        } else if kind == "google" && !flag(state, "googleSignIn") {
            "gmailPassword"
        } else {
            "importSignIn"
        };
        updates.set("step".into(), json!(next_step));
        updates.set("resetPorts".into(), json!(true));
        actions.push(act("focusStepLater"));
        return parse_plan(&updates.finish(actions));
    }
}

pub fn import_keep_request_json(state_json: &str, result_json: &str) -> String {
    let state = parse_state(state_json);
    let result = parse_value(result_json);
    let request = import_keep_request(&state, &result);
    if request.is_null() {
        String::new()
    } else {
        to_json(request)
    }
}

pub fn import_next_plan_with(
    state: &Value,
    result: &Value,
    kept_name: &str,
) -> Value {
    import_next_value(state, result, kept_name)
}

pub fn import_next_plan_json(
    state_json: &str,
    result_json: &str,
    kept_name: &str,
) -> String {
    let state = parse_state(state_json);
    let result = parse_value(result_json);
    to_json(import_next_value(&state, &result, kept_name))
}

pub fn start_import_plan(state: &Value) -> Value {
    let queue = start_import_queue(get(state, "mailApps"), get(state, "importChecked"));
    let mut next_state = state.clone();
    if let Value::Object(map) = &mut next_state {
        map.insert("importQueue".into(), queue.clone());
        map.insert("importResults".into(), json!([]));
        map.insert("importIndex".into(), json!(-1));
    }
    let mut plan = import_next_value(&next_state, &Value::Null, "");
    if let Value::Object(map) = &mut plan
        && let Some(Value::Object(updates)) = map.get_mut("updates")
    {
        updates.insert("importQueue".into(), queue);
    }
    plan
}

pub fn start_import_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    to_json(start_import_plan(&state))
}

pub fn skip_import_allowed(state: &Value) -> bool {
    importing(state)
        && text(state, "busy") != "saving"
        && !flag(state, "connected")
        && !flag(state, "ownForCalendar")
}

pub fn skip_import_plan(state: &Value, reason: &str) -> Value {
    if !skip_import_allowed(state) {
        return parse_plan(&no_plan());
    }
    let mut actions = Vec::new();
    if working(state) || text(state, "step") == "proton" {
        actions.push(act("accountSetupCancel"));
    }
    actions.push(act("stopLookingHold"));
    let result = json!({ "done": false, "reason": reason });
    let mut plan = import_next_value(state, &result, "");
    if let Value::Object(map) = &mut plan
        && let Some(Value::Array(existing)) = map.get_mut("actions")
    {
        let mut all = actions;
        all.append(existing);
        *existing = all;
    }
    plan
}

pub fn skip_import_plan_json(state_json: &str, reason: &str) -> String {
    let state = parse_state(state_json);
    to_json(skip_import_plan(&state, reason))
}

pub fn end_import_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    let results = array(&state, "importResults").to_vec();
    end_import_plan(&state, &results, &mut updates, &mut actions);
    updates.finish(actions)
}

pub fn open_inbox_plan(state: &Value) -> String {
    let results = array(state, "importResults");
    let done: Vec<&Value> = results.iter().filter(|row| flag(row, "done")).collect();
    if done.is_empty() || flag(state, "handedOff") {
        return no_plan();
    }
    let name = string(done[0], "name");
    let mut calendars = Vec::new();
    for row in &done {
        if let Some(Value::Array(list)) = row.get("calendars") {
            calendars.extend(list.iter().cloned());
        }
    }
    let mut updates = Updates::default();
    updates.set("handedOff".into(), json!(true));
    updates.finish(vec![act_with(
        "added",
        json!({ "name": name, "calendars": calendars }),
    )])
}

pub fn open_inbox_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    open_inbox_plan(&state)
}

pub fn import_steps_json(results_json: &str) -> String {
    to_json(import_steps_kinds(&parse_value(results_json)))
}

pub fn port_for_security(kind: &str, security: &str) -> i32 {
    if kind == "imap" {
        if security == "tls" { 993 } else { 143 }
    } else if security == "tls" {
        465
    } else {
        587
    }
}

// ---------- action plans ----------

pub fn pick_plan(state: &Value, key: &str) -> String {
    let mut updates = Updates::default();
    updates.set(
        "profile".into(),
        json!(if key == "other" { "" } else { key }),
    );
    updates.null("problem");
    let mut actions = Vec::new();
    match key {
        "google" => actions.push(act_with("openGmail", json!({ "from": "welcome" }))),
        "microsoft" => actions.push(act("continueWithMicrosoft")),
        "other" => updates.set("step".into(), json!("address")),
        _ => {}
    }
    let _ = state;
    updates.finish(actions)
}

fn back_from_gmail_plan(state: &Value, updates: &mut Updates, actions: &mut Vec<Value>) {
    if importing(state) {
        if flag(state, "googleSignIn") {
            updates.set("step".into(), json!("importSignIn"));
        }
    } else if text(state, "gmailFrom") == "address" {
        updates.null("found");
        updates.set("step".into(), json!("address"));
    } else {
        updates.set("profile".into(), json!(""));
        updates.set("step".into(), json!("welcome"));
    }
    let _ = actions;
}

fn back_from_path_into(state: &Value, updates: &mut Updates, actions: &mut Vec<Value>) {
    updates.null("problem");
    if flag(state, "ownForCalendar") {
        updates.set("ownForCalendar".into(), json!(false));
        updates.set("step".into(), json!("gmailCalendar"));
    } else if text(state, "refusedBy") != "none"
        && present(state, "lastRefusal")
        && text(state, "step") != text(state, "googleFrom")
    {
        updates.set("googleError".into(), get(state, "lastRefusal").clone());
        updates.set("step".into(), json!("google"));
    } else if flag(state, "googleSignIn") {
        updates.set(
            "step".into(),
            json!(if importing(state) {
                "importSignIn"
            } else {
                "gmail"
            }),
        );
    } else if text(state, "step") == "ownApp" {
        updates.set("step".into(), json!("gmailPassword"));
    } else {
        back_from_gmail_plan(state, updates, actions);
    }
}

pub fn back_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions: Vec<Value> = Vec::new();
    let busy = text(state, "busy");
    let step = text(state, "step");
    if busy == "cancelling"
        || busy == "saving"
        || flag(state, "connected")
        || !text(state, "hold").is_empty()
    {
        return no_plan();
    }
    if step == "calendar" {
        actions.push(act("skipCalendar"));
        return plan_with(json!({}), actions);
    }
    if step == "gmailCalendar" || step == "ownAppTesting" {
        return no_plan();
    }
    if working(state) && !in_browser(state) && step != "microsoftConfirm" {
        actions.push(act("accountSetupCancel"));
        actions.push(act("stopLookingHold"));
        updates.set("busy".into(), json!(""));
        return updates.finish(actions);
    }
    updates.null("problem");
    match step {
        "welcome" => {
            if !flag(state, "firstRun") {
                actions.push(act("closed"));
            }
        }
        "address" => {
            if present(state, "found") {
                actions.push(act("forget"));
            } else {
                updates.set("profile".into(), json!(""));
                updates.set("step".into(), json!("welcome"));
            }
        }
        "manual" => {
            let import_check = current_app(state)
                .map(|account| string(&account, "check"))
                .unwrap_or_default();
            if importing(state) && !import_check.is_empty() {
                // Stay on the form.
            } else {
                updates.set(
                    "step".into(),
                    json!(if importing(state) {
                        "importSignIn"
                    } else {
                        "address"
                    }),
                );
            }
        }
        "importSignIn" | "importSummary" => {}
        "importChoose" => {
            if flag(state, "fromApps") {
                actions.push(act("closed"));
            } else {
                updates.set("step".into(), json!("welcome"));
            }
        }
        "proton" => {
            if !importing(state) {
                actions.push(act("accountSetupCancel"));
                updates.null("bridgeCertificate");
                updates.set("step".into(), json!("address"));
            }
        }
        "limits" => updates.set("step".into(), json!(string(state, "checkStep"))),
        "gmail" => back_from_gmail_plan(state, &mut updates, &mut actions),
        "gmailPassword" => back_from_path_into(state, &mut updates, &mut actions),
        "ownApp" => back_from_path_into(state, &mut updates, &mut actions),
        "gmailHelp" => updates.set("step".into(), json!("gmailPassword")),
        "google" | "microsoft" => {
            if present(state, "googleError") {
                updates.null("googleError");
                updates.set("step".into(), json!(string(state, "googleFrom")));
            } else {
                updates.set("busy".into(), json!("cancelling"));
                actions.push(act("mailServiceCancelSignIn"));
            }
        }
        "microsoftConfirm" => {
            actions.push(act("mailServiceDiscardMicrosoftSignIn"));
            updates.null("microsoftSignedIn");
            updates.null("googleError");
            updates.set("step".into(), json!(string(state, "googleFrom")));
        }
        _ => {}
    }
    updates.finish(actions)
}

pub fn back_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    back_plan(&state)
}

pub fn primary_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    let step = text(state, "step");
    let password = string(state, "password");
    if step == "gmailPassword" && !primary_enabled(state) && !password.is_empty() {
        updates.set("passwordTried".into(), json!(true));
    }
    if !primary_enabled(state) || flag(state, "connected") || !text(state, "hold").is_empty() {
        return updates.finish(actions);
    }
    match step {
        "gmail" => actions.push(act("continueWithGoogle")),
        "gmailPassword" => actions.push(act("connectAppPassword")),
        "gmailHelp" => actions.push(act_with("openUrlKey", json!({ "key": "twoStep" }))),
        "ownApp" => {
            let ok = present(state, "clientFile") && client_file_ok(get(state, "clientFile"));
            actions.push(act(if ok { "useClientFile" } else { "chooseClientFile" }));
        }
        "gmailCalendar" => {
            if text(state, "refusedBy") == "none"
                && text(state, "calendarSignIn") != "connected"
            {
                actions.push(act("addCalendar"));
            } else {
                actions.push(act("finishGmail"));
            }
        }
        "ownAppTesting" => actions.push(act("signInAgain")),
        "importChoose" => actions.push(act("startImport")),
        "importSummary" => actions.push(act("openInbox")),
        "importSignIn" => {
            let kind = current_app(state)
                .map(|account| string(&account, "kind"))
                .unwrap_or_default();
            if kind == "google" {
                actions.push(act("continueWithGoogle"));
            } else if kind == "microsoft" {
                actions.push(act("continueWithMicrosoft"));
            } else {
                actions.push(act("connect"));
            }
        }
        _ => {}
    }
    if actions.is_empty() {
        let gstate = google_state(state);
        if matches!(gstate.as_str(), "refused" | "refusedAdmin") {
            actions.push(act("useAppPassword"));
        } else if in_browser(state) {
            if !present(state, "googleError") {
                return updates.finish(actions);
            }
            let state_str = string(get(state, "googleError"), "state");
            if state_str == "duplicate" {
                actions.push(act("closed"));
            } else if step == "microsoft" {
                actions.push(act("continueWithMicrosoft"));
            } else {
                actions.push(act("continueWithGoogle"));
            }
        } else if step == "microsoftConfirm" {
            updates.set("busy".into(), json!("saving"));
            actions.push(act("mailServiceConfirmMicrosoftAccount"));
        } else if problem_kind(state) == "duplicate" {
            actions.push(act("closed"));
        } else if step == "limits" {
            actions.push(act("afterCheck"));
        } else if step == "proton" {
            let bridge = text(state, "bridge");
            if bridge == "notRunning" {
                actions.push(act("findBridge"));
            } else if bridge == "password" {
                updates.null("problem");
                updates.set("bridge".into(), json!("trust"));
            } else if bridge == "trust" {
                updates.set("user".into(), json!(string(state, "address").trim().to_owned()));
                actions.push(act("connect"));
            }
        } else if step == "calendar" {
            let kind = calendar_kind(state);
            let request = get(state, "calendarRequest");
            let req_own = flag(request, "own");
            let req_url = get(request, "url").clone();
            let cal_url = string(state, "calendarUrl").trim().to_owned();
            if kind == "other_host" {
                actions.push(act_with(
                    "findCalendar",
                    json!({ "url": get(state, "calendarProblem").get("url").cloned().unwrap_or(Value::Null), "own": req_own }),
                ));
            } else if kind == "password" {
                actions.push(act_with(
                    "findCalendar",
                    json!({ "url": req_url, "own": true }),
                ));
            } else if kind == "offline" && cal_url.is_empty() {
                actions.push(act_with(
                    "findCalendar",
                    json!({ "url": req_url, "own": req_own }),
                ));
            } else {
                actions.push(act_with(
                    "findCalendar",
                    json!({ "url": cal_url, "own": req_own }),
                ));
            }
        } else if step == "address" {
            match result_kind(state) {
                "" => actions.push(act("find")),
                "google" => {
                    updates.set("profile".into(), json!("google"));
                    if flag(state, "googleSignIn") {
                        actions.push(act("continueWithGoogle"));
                    } else {
                        actions.push(act_with("openGmail", json!({ "from": "address" })));
                    }
                }
                "microsoft" => {
                    updates.set("profile".into(), json!("microsoft"));
                    actions.push(act("continueWithMicrosoft"));
                }
                "notFound" => actions.push(act("edit")),
                "proton" => actions.push(act("setUpBridge")),
                "unverified" => {
                    if !flag(state, "confirmed") {
                        updates.set("confirmed".into(), json!(true));
                        return updates.finish(actions);
                    }
                    actions.push(act("connect"));
                }
                _ => actions.push(act("connect")),
            }
        } else {
            actions.push(act("connect"));
        }
    }
    updates.finish(actions)
}

pub fn primary_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    primary_plan(&state)
}

pub fn find_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    if !flag(state, "addressValid") {
        updates.set("problem".into(), json!({ "kind": "invalid" }));
        actions.push(act("focusAddress"));
        return updates.finish(actions);
    }
    updates.null("problem");
    updates.null("found");
    updates.set("busy".into(), json!("finding"));
    actions.push(act_with(
        "accountSetupFind",
        json!({ "address": string(state, "address").trim().to_owned() }),
    ));
    updates.finish(actions)
}

pub fn find_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    find_plan(&state)
}

pub fn apply_found_plan(state: &Value, answer: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    actions.push(act("stopLookingHold"));
    updates.set("busy".into(), json!(""));
    if flag(answer, "duplicate") {
        updates.set("problem".into(), json!({ "kind": "duplicate" }));
        return updates.finish(actions);
    }
    let fields = fill_fields(answer);
    if let Value::Object(map) = fields {
        for (key, value) in map {
            updates.set(&key, value);
        }
    }
    actions.push(act("resetPorts"));
    let has_settings = present(answer, "settings");
    let google = text(answer, "known") == "gmail" || text(answer, "profile") == "google";
    if text(state, "step") == "gmailPassword" {
        if has_settings {
            actions.push(act("connect"));
        } else {
            updates.set("problem".into(), json!({ "kind": "invalid" }));
        }
    } else if google {
        actions.push(act_with("openGmail", json!({ "from": "address" })));
    }
    updates.finish(actions)
}

pub fn apply_found_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    apply_found_plan(&state, &answer)
}

pub fn connect_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    updates.null("problem");
    updates.set("checkStep".into(), json!(text(state, "step")));
    updates.set("busy".into(), json!("imap"));
    let mut effective = state.clone();
    if let Value::Object(map) = &mut effective {
        map.insert("checkStep".into(), json!(text(state, "step")));
    }
    let request = check_request_json(&effective);
    let password = sent_password(&effective);
    updates.finish(vec![act_with(
        "accountSetupCheck",
        json!({ "request": request, "password": password }),
    )])
}

pub fn connect_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    connect_plan(&state)
}

pub fn save_request_json(state: &Value) -> String {
    let found = get(state, "found");
    let checked = get(state, "checked");
    let profile = if present(state, "found") && !string(found, "profile").is_empty() {
        string(found, "profile")
    } else {
        "generic".into()
    };
    let mut request = Map::new();
    request.insert(
        "address".into(),
        json!(string(state, "address").trim().to_owned()),
    );
    request.insert("name".into(), json!(provider_name(state)));
    request.insert("settings".into(), get(checked, "settings").clone());
    request.insert("profile".into(), json!(profile));
    let calendar = if present(state, "calendar") {
        let cal = get(state, "calendar");
        let discovered = cal.get("discovered").cloned().unwrap_or(Value::Null);
        let home_set = cal.get("home_set").cloned().unwrap_or(Value::Null);
        json!({ "home_set": home_set, "discovered": discovered })
    } else {
        Value::Null
    };
    request.insert("calendar".into(), calendar);
    request.insert(
        "certificate".into(),
        if text(state, "checkStep") == "proton" {
            get(state, "bridgeCertificate").clone()
        } else {
            Value::Null
        },
    );
    request.insert(
        "jmap".into(),
        if present(state, "checked") && present(checked, "jmap") {
            get(checked, "jmap").clone()
        } else {
            Value::Null
        },
    );
    to_json(Value::Object(request))
}

pub fn save_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    updates.null("problem");
    updates.set("busy".into(), json!("saving"));
    let request = save_request_json(state);
    let password = sent_password(state);
    let calendar_password = if present(state, "calendar")
        && is_truthy(get(get(state, "calendar"), "own"))
    {
        string(state, "calendarPassword")
    } else {
        String::new()
    };
    updates.finish(vec![act_with(
        "accountSetupSave",
        json!({
            "request": request,
            "password": password,
            "calendarPassword": calendar_password
        }),
    )])
}

pub fn save_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    save_plan(&state)
}

pub fn after_check_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    updates.null("calendar");
    updates.set("mailStep".into(), json!(text(state, "step")));
    if !consent_or_keyring_error(state) {
        actions.push(act("save"));
        return updates.finish(actions);
    }
    updates.null("calendarProblem");
    updates.set("calendarUrl".into(), json!(""));
    updates.set("calendarPassword".into(), json!(""));
    actions.push(act_with(
        "findCalendar",
        json!({ "url": Value::Null, "own": false }),
    ));
    updates.finish(actions)
}

pub fn after_check_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    after_check_plan(&state)
}

pub fn find_calendar_plan(state: &Value, url: Value, own: bool) -> String {
    let mut updates = Updates::default();
    let calendar_request = json!({
        "url": url,
        "own": own
    });
    updates.set("calendarRequest".into(), calendar_request);
    updates.set("busy".into(), json!("calendar"));
    let mut request = Map::new();
    request.insert(
        "address".into(),
        json!(string(state, "address").trim().to_owned()),
    );
    let checked = get(state, "checked");
    request.insert(
        "user".into(),
        get(get(checked, "settings"), "user").clone(),
    );
    if present(state, "found") {
        request.insert("profile".into(), get(get(state, "found"), "profile").clone());
    } else {
        request.insert("profile".into(), Value::Null);
    }
    request.insert("url".into(), url);
    let password = if own {
        string(state, "calendarPassword")
    } else {
        string(state, "password")
    };
    updates.finish(vec![act_with(
        "accountSetupFindCalendar",
        json!({ "request": to_json(Value::Object(request)), "password": password }),
    )])
}

pub fn find_calendar_plan_json(state_json: &str, url_json: &str, own: bool) -> String {
    let state = parse_state(state_json);
    let url = if url_json.is_empty() {
        Value::Null
    } else {
        parse_value(url_json)
    };
    find_calendar_plan(&state, url, own)
}

pub fn skip_calendar_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    if text(state, "busy") == "calendar" {
        actions.push(act("accountSetupCancel"));
    }
    updates.set("busy".into(), json!(""));
    updates.null("calendar");
    actions.push(act("save"));
    updates.finish(actions)
}

pub fn skip_calendar_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    skip_calendar_plan(&state)
}

pub fn edit_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    if !has_settings(state) {
        updates.set("problem".into(), json!({ "kind": "invalid" }));
        return updates.finish(actions);
    }
    updates.set("focusSmtp".into(), json!(sending_problem(state)));
    if problem_kind(state) != "not_found" {
        updates.null("problem");
    }
    updates.set("step".into(), json!("manual"));
    actions.push(act("focusStepLater"));
    updates.finish(actions)
}

pub fn edit_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    edit_plan(&state)
}

pub fn set_up_bridge_plan(_state: &Value) -> String {
    let mut updates = Updates::default();
    updates.null("problem");
    updates.set("password".into(), json!(""));
    updates.set("step".into(), json!("proton"));
    updates.finish(vec![act("findBridge")])
}

pub fn set_up_bridge_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    set_up_bridge_plan(&state)
}

pub fn find_bridge_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    updates.null("bridgeCertificate");
    updates.set("bridge".into(), json!("looking"));
    let settings = settings_json(state);
    updates.finish(vec![act_with(
        "accountSetupFindBridge",
        json!({ "settings": settings }),
    )])
}

pub fn find_bridge_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    find_bridge_plan(&state)
}

pub fn start_browser_plan(state: &Value, issuer: &str) -> String {
    let mut updates = Updates::default();
    let step = text(state, "step");
    if !in_browser(state) && step != "microsoftConfirm" {
        updates.set("googleFrom".into(), json!(step));
    }
    updates.set("browserIssuer".into(), json!(issuer));
    updates.null("problem");
    updates.null("googleError");
    updates.set("googleBlocked".into(), json!(false));
    updates.set("blockDue".into(), json!(false));
    updates.set("browserSince".into(), json!(0));
    updates.set("showDetails".into(), json!(false));
    updates.null("microsoftSignedIn");
    if issuer == "google" {
        updates.set("refusedBy".into(), json!(no_refusal_for(state)));
        updates.null("lastRefusal");
    }
    updates.set("busy".into(), json!(KEYRING_KIND));
    updates.finish(vec![act("accountSetupCheckKeyring")])
}

pub fn start_browser_plan_json(state_json: &str, issuer: &str) -> String {
    let state = parse_state(state_json);
    start_browser_plan(&state, issuer)
}

pub fn use_another_account_plan(state: &Value) -> String {
    if text(state, "busy") == "saving" {
        return no_plan();
    }
    let mut actions = vec![act("mailServiceDiscardMicrosoftSignIn")];
    actions.push(act_with(
        "startBrowserSignIn",
        json!({ "issuer": "microsoft" }),
    ));
    plan_with(json!({}), actions)
}

pub fn use_another_account_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    use_another_account_plan(&state)
}

pub fn open_gmail_plan(state: &Value, from: &str) -> String {
    let mut updates = Updates::default();
    updates.set("gmailFrom".into(), json!(from));
    updates.set("profile".into(), json!("google"));
    updates.null("problem");
    if flag(state, "googleSignIn") {
        updates.set("step".into(), json!("gmail"));
    } else {
        updates.set("password".into(), json!(""));
        updates.set("passwordTried".into(), json!(false));
        updates.set("step".into(), json!("gmailPassword"));
    }
    updates.finish(Vec::new())
}

pub fn open_gmail_plan_json(state_json: &str, from: &str) -> String {
    let state = parse_state(state_json);
    open_gmail_plan(&state, from)
}

fn leave_for_path(state: &Value, updates: &mut Updates, actions: &mut Vec<Value>) {
    if text(state, "step") == "google" && !present(state, "googleError") {
        actions.push(act("mailServiceCancelSignIn"));
    }
    let gstate = google_state(state);
    if matches!(gstate.as_str(), "refused" | "refusedAdmin") {
        updates.set("lastRefusal".into(), get(state, "googleError").clone());
    }
    updates.null("googleError");
    updates.set("googleBlocked".into(), json!(false));
    updates.set("busy".into(), json!(""));
    updates.null("problem");
}

pub fn leave_for_path_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    leave_for_path(state, &mut updates, &mut actions);
    updates.finish(actions)
}

pub fn use_app_password_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    leave_for_path(state, &mut updates, &mut actions);
    updates.set("password".into(), json!(""));
    updates.set("passwordTried".into(), json!(false));
    updates.set("step".into(), json!("gmailPassword"));
    updates.finish(actions)
}

pub fn use_app_password_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    use_app_password_plan(&state)
}

pub fn use_own_app_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    updates.set(
        "ownForCalendar".into(),
        json!(text(state, "step") == "gmailCalendar"),
    );
    leave_for_path(state, &mut updates, &mut actions);
    updates.set("clientFileUrl".into(), json!(""));
    updates.null("clientFile");
    updates.set("ownSteps".into(), json!(false));
    updates.set("step".into(), json!("ownApp"));
    updates.finish(actions)
}

pub fn use_own_app_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    use_own_app_plan(&state)
}

pub fn back_from_path_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    back_from_path_into(state, &mut updates, &mut actions);
    updates.finish(actions)
}

pub fn back_from_path_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    back_from_path_into(&state, &mut updates, &mut actions);
    updates.finish(actions)
}

pub fn connect_app_password_plan(state: &Value) -> String {
    let same = present(state, "found")
        && text(get(state, "found"), "address") == string(state, "address").trim()
        && has_settings(state);
    if same {
        plan_with(json!({}), vec![act("connect")])
    } else {
        plan_with(json!({}), vec![act("find")])
    }
}

pub fn connect_app_password_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    connect_app_password_plan(&state)
}

pub fn finish_gmail_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    if text(state, "calendarSignIn") == "waiting" {
        actions.push(act("accountSetupCancelGoogleCalendar"));
    }
    updates.set("calendarSignIn".into(), json!(""));
    actions.push(act_with(
        "accountIn",
        json!({
            "name": string(state, "addedName"),
            "calendars": [],
            "address": string(state, "address").trim().to_owned()
        }),
    ));
    updates.finish(actions)
}

pub fn finish_gmail_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    finish_gmail_plan(&state)
}

pub fn add_calendar_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    updates.set("calendarSignIn".into(), json!("waiting"));
    updates.set("calendarSignInText".into(), json!(""));
    let id = if present(state, "savedAccount") {
        integer(get(state, "savedAccount"), "id")
    } else {
        -1
    };
    updates.finish(vec![act_with(
        "accountSetupAddGoogleCalendar",
        json!({ "account": id }),
    )])
}

pub fn add_calendar_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    add_calendar_plan(&state)
}

pub fn read_client_file_plan(state: &Value, url: &str) -> String {
    let mut updates = Updates::default();
    updates.set("clientFileUrl".into(), json!(url));
    updates.set("busy".into(), json!("client"));
    let _ = state;
    updates.finish(vec![act_with(
        "accountSetupReadGoogleClient",
        json!({ "file": url }),
    )])
}

pub fn read_client_file_plan_json(state_json: &str, url: &str) -> String {
    let state = parse_state(state_json);
    read_client_file_plan(&state, url)
}

pub fn use_client_file_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    updates.set("busy".into(), json!("client"));
    updates.finish(vec![act_with(
        "accountSetupSaveGoogleClient",
        json!({ "file": string(state, "clientFileUrl") }),
    )])
}

pub fn use_client_file_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    use_client_file_plan(&state)
}

pub fn sign_in_again_plan(state: &Value) -> String {
    let mut updates = Updates::default();
    updates.set("googleFrom".into(), json!("ownAppTesting"));
    updates.set("browserIssuer".into(), json!("google"));
    updates.null("googleError");
    updates.set("googleUrl".into(), json!(""));
    updates.set("step".into(), json!("google"));
    updates.finish(vec![act_with(
        "mailServiceReconnectAccount",
        json!({ "account": integer(state, "testingAccount") }),
    )])
}

pub fn sign_in_again_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    sign_in_again_plan(&state)
}

pub fn account_in_plan(state: &Value, name: &str, calendars: Value, address: &str) -> String {
    if importing(state) {
        return plan_with(
            json!({}),
            vec![act_with(
                "importNext",
                json!({
                    "result": {
                        "done": true,
                        "name": name,
                        "calendars": calendars,
                        "saved": address
                    }
                }),
            )],
        );
    }
    if flag(state, "onboarding") {
        return plan_with(
            json!({}),
            vec![act_with(
                "holdFirstSync",
                json!({ "name": name, "address": address }),
            )],
        );
    }
    plan_with(
        json!({}),
        vec![act_with(
            "added",
            json!({ "name": name, "calendars": calendars }),
        )],
    )
}

pub fn account_in_plan_json(state_json: &str, name: &str, calendars_json: &str, address: &str) -> String {
    let state = parse_state(state_json);
    let calendars = parse_value(calendars_json);
    account_in_plan(&state, name, calendars, address)
}

pub fn hand_off_plan(state: &Value) -> String {
    let calendars = if present(state, "calendar")
        && get(get(state, "calendar"), "calendars").is_array()
    {
        get(get(state, "calendar"), "calendars").clone()
    } else {
        json!([])
    };
    plan_with(
        json!({}),
        vec![act_with(
            "added",
            json!({ "name": string(state, "addedName"), "calendars": calendars }),
        )],
    )
}

pub fn hand_off_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    hand_off_plan(&state)
}

pub fn hold_first_sync_plan(_state: &Value, name: &str, address: &str) -> String {
    let mut updates = Updates::default();
    updates.set("addedName".into(), json!(name));
    updates.set("addedAddress".into(), json!(address));
    updates.set("waitedEnough".into(), json!(false));
    updates.set("shownEnough".into(), json!(false));
    updates.set("hold".into(), json!("syncing"));
    updates.finish(vec![
        act("restartSyncCap"),
        act("restartSyncMin"),
        act("settleSync"),
    ])
}

pub fn hold_first_sync_plan_json(state_json: &str, name: &str, address: &str) -> String {
    let state = parse_state(state_json);
    hold_first_sync_plan(&state, name, address)
}

pub fn to_inbox_plan(state: &Value) -> String {
    if flag(state, "handedOff") {
        return no_plan();
    }
    let mut updates = Updates::default();
    updates.set("handedOff".into(), json!(true));
    updates.finish(vec![act("handOff")])
}

pub fn to_inbox_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    to_inbox_plan(&state)
}

pub fn settle_sync_plan(state: &Value) -> String {
    if text(state, "hold") != "syncing" || flag(state, "handedOff") {
        return no_plan();
    }
    let added = string(state, "addedName");
    let held_state = array(state, "accountStates")
        .iter()
        .find(|account| string(account, "name") == added);
    let sync_state = held_state.map(|account| string(account, "state")).unwrap_or_default();
    if matches!(
        sync_state.as_str(),
        "offline" | "signIn" | "blocked" | "busy" | "failed"
    ) {
        return plan_with(json!({}), vec![act("toInbox")]);
    }
    let held_progress = parse_value(&string(state, "syncingJson"));
    let messages = held_progress
        .as_array()
        .and_then(|list| list.iter().find(|entry| string(entry, "name") == added))
        .map(|entry| number(entry, "messages"))
        .unwrap_or(0.0);
    let mail_in = messages > 0.0;
    if flag(state, "waitedEnough")
        || (flag(state, "shownEnough") && (mail_in || sync_state == "idle"))
    {
        let mut updates = Updates::default();
        updates.set("hold".into(), json!("done"));
        let actions = if number(state, "motionScale") == 0.0 {
            vec![act("toInbox")]
        } else {
            Vec::new()
        };
        updates.finish(actions)
    } else {
        no_plan()
    }
}

pub fn settle_sync_plan_json(state_json: &str) -> String {
    let state = parse_state(state_json);
    settle_sync_plan(&state)
}

pub fn found_arrival_plan(state: &Value, now_ms: f64, min_spinner_ms: f64) -> String {
    let wait = if flag(state, "lookingShown") {
        number(state, "lookingSince") + min_spinner_ms - now_ms
    } else {
        0.0
    };
    if wait > 0.0 && text(state, "busy") == "finding" {
        json!({ "delay": wait, "apply": false }).to_string()
    } else {
        json!({ "delay": 0.0, "apply": true }).to_string()
    }
}

pub fn found_arrival_plan_json(state_json: &str, now_ms: f64, min_spinner_ms: f64) -> String {
    let state = parse_state(state_json);
    found_arrival_plan(&state, now_ms, min_spinner_ms)
}

pub fn google_answered_plan(state: &Value, answer_state: &str, text_value: &str, details: &str) -> String {
    if text(state, "step") != "google" {
        return no_plan();
    }
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    if answer_state == "done" {
        let name = if let Some(stripped) = text_value.strip_suffix(" added") {
            stripped.to_owned()
        } else if let Some(stripped) = text_value.strip_suffix(" is signed in again") {
            stripped.to_owned()
        } else {
            "Gmail".to_owned()
        };
        let signed_in = if details.is_empty() {
            json!({ "id": -1, "ends": null })
        } else {
            parse_value(details)
        };
        if text(state, "googleFrom") != "ownAppTesting" {
            actions.push(act("accountSetupRefresh"));
        }
        let ends = get(&signed_in, "ends");
        if is_truthy(ends) {
            updates.set("addedName".into(), json!(name));
            updates.set("testingAccount".into(), get(&signed_in, "id").clone());
            updates.set("testingEnds".into(), ends.clone());
            updates.set("step".into(), json!("ownAppTesting"));
            return updates.finish(actions);
        }
        if text(state, "googleFrom") == "ownAppTesting" {
            actions.push(act_with("finishOwnApp", json!({ "name": name })));
            return updates.finish(actions);
        }
        actions.push(act_with(
            "accountIn",
            json!({ "name": name, "calendars": [], "address": name }),
        ));
        return updates.finish(actions);
    }
    if answer_state == "duplicate" && importing(state) {
        actions.push(act_with(
            "skipImport",
            json!({ "reasonKind": "signedInAlreadyIn" }),
        ));
        return updates.finish(actions);
    }
    if answer_state == "refused" {
        updates.set("refusedBy".into(), json!("limit"));
    } else if answer_state == "refusedAdmin" {
        updates.set("refusedBy".into(), json!("admin"));
    }
    updates.set(
        "googleError".into(),
        json!({ "state": answer_state, "text": text_value, "details": details }),
    );
    updates.set("googleBlocked".into(), json!(false));
    updates.set("showDetails".into(), json!(false));
    updates.finish(actions)
}

pub fn google_answered_plan_json(
    state_json: &str,
    answer_state: &str,
    text: &str,
    details: &str,
) -> String {
    let state = parse_state(state_json);
    google_answered_plan(&state, answer_state, text, details)
}

pub fn microsoft_sign_in_plan(
    state: &Value,
    account: i64,
    answer_state: &str,
    json_text: &str,
) -> String {
    let step = string(state, "step");
    if account != -1 || !matches!(step.as_str(), "microsoft" | "microsoftConfirm") {
        return no_plan();
    }
    let step_obj = parse_value(json_text);
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    if answer_state == "browser" {
        let url = string(&step_obj, "url");
        updates.set("googleUrl".into(), json!(url));
        actions.push(act_with("openUrl", json!({ "url": url })));
        return updates.finish(actions);
    }
    if answer_state == "waiting" {
        return no_plan();
    }
    updates.set("busy".into(), json!(""));
    if answer_state == "signedIn" {
        updates.set("microsoftSignedIn".into(), step_obj);
        updates.set("step".into(), json!("microsoftConfirm"));
    } else if answer_state == "done" {
        let answer_text = string(&step_obj, "text");
        let name = answer_text
            .strip_suffix(" added")
            .unwrap_or("Microsoft")
            .to_owned();
        let address = if present(state, "microsoftSignedIn") {
            string(get(state, "microsoftSignedIn"), "address")
        } else {
            name.clone()
        };
        actions.push(act_with(
            "accountIn",
            json!({ "name": name, "calendars": [], "address": address }),
        ));
        actions.push(act("accountSetupRefresh"));
    } else if answer_state == "cancelled" || answer_state == "replaced" {
        updates.set("step".into(), json!(string(state, "googleFrom")));
    } else if answer_state == "duplicate" && importing(state) {
        actions.push(act_with(
            "skipImport",
            json!({ "reasonKind": "signedInAlreadyIn" }),
        ));
    } else {
        updates.set("step".into(), json!("microsoft"));
        updates.set(
            "googleError".into(),
            json!({
                "state": answer_state,
                "text": string(&step_obj, "text"),
                "details": string(&step_obj, "details")
            }),
        );
        updates.set("showDetails".into(), json!(false));
    }
    updates.finish(actions)
}

pub fn microsoft_sign_in_plan_json(
    state_json: &str,
    account: i64,
    answer_state: &str,
    json_text: &str,
) -> String {
    let state = parse_state(state_json);
    microsoft_sign_in_plan(&state, account, answer_state, json_text)
}

pub fn keyring_checked_plan(state: &Value, ready: bool) -> String {
    if text(state, "busy") != KEYRING_KIND {
        return no_plan();
    }
    let mut updates = Updates::default();
    updates.set("busy".into(), json!(""));
    if !ready {
        if in_browser(state) {
            updates.set(
                "googleError".into(),
                json!({ "state": KEYRING_KIND, "textKey": "keyringText", "details": "" }),
            );
        } else {
            updates.set("problem".into(), json!({ "kind": KEYRING_KIND }));
        }
        return updates.finish(Vec::new());
    }
    updates.set("googleUrl".into(), json!(""));
    updates.set("step".into(), json!(text(state, "browserIssuer")));
    let hint = if flag(state, "addressValid") {
        string(state, "address").trim().to_owned()
    } else {
        String::new()
    };
    let action = if text(state, "browserIssuer") == "microsoft" {
        act_with("mailServiceAddMicrosoftAccount", json!({ "hint": hint }))
    } else {
        act_with("mailServiceAddGmailAccount", json!({ "hint": hint }))
    };
    updates.finish(vec![action])
}

pub fn keyring_checked_plan_json(state_json: &str, ready: bool) -> String {
    let state = parse_state(state_json);
    keyring_checked_plan(&state, ready)
}

pub fn bridge_found_plan(state: &Value, answer: &Value) -> String {
    if text(state, "step") != "proton" || text(state, "bridge") != "looking" {
        return no_plan();
    }
    let mut updates = Updates::default();
    let ok = flag(answer, "ok");
    if ok {
        updates.set(
            "bridgeCertificate".into(),
            json!({
                "fingerprint": string(answer, "fingerprint"),
                "valid_from": get(answer, "valid_from").clone()
            }),
        );
        updates.set("bridge".into(), json!("password"));
    } else {
        updates.null("bridgeCertificate");
        updates.set("bridge".into(), json!("notRunning"));
    }
    updates.finish(vec![act("focusStepLater")])
}

pub fn bridge_found_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    bridge_found_plan(&state, &answer)
}

pub fn checked_plan(state: &Value, answer: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    let ok = flag(answer, "ok");
    if !ok && text(state, "step") == "proton" {
        updates.set("busy".into(), json!(""));
        let kind = string(answer, "kind");
        if kind == "password" {
            updates.set("problem".into(), answer.clone());
            updates.set("bridge".into(), json!("password"));
        } else if kind == "certificate" && string(answer, "reason") == "changed" {
            updates.null("problem");
            actions.push(act("findBridge"));
        } else if kind == "connect" || kind == "offline" {
            updates.null("problem");
            updates.set("bridge".into(), json!("notRunning"));
        } else {
            updates.set("problem".into(), answer.clone());
        }
        return updates.finish(actions);
    }
    if !ok {
        updates.set("busy".into(), json!(""));
        updates.set("problem".into(), answer.clone());
        if string(answer, "kind") == "not_found" {
            actions.push(act("edit"));
        }
        return updates.finish(actions);
    }
    updates.set("checked".into(), answer.clone());
    updates.set(
        "user".into(),
        get(get(answer, "settings"), "user").clone(),
    );
    updates.set(
        "sentCopy".into(),
        get(get(answer, "settings"), "sent_copy").clone(),
    );
    if !flag(answer, "can_move") || !flag(answer, "has_archive") {
        updates.set("busy".into(), json!(""));
        updates.set("step".into(), json!("limits"));
    } else {
        actions.push(act("afterCheck"));
    }
    updates.finish(actions)
}

pub fn checked_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    checked_plan(&state, &answer)
}

pub fn calendar_found_plan(state: &Value, answer: &Value) -> String {
    if text(state, "busy") != "calendar" {
        return no_plan();
    }
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    updates.set("busy".into(), json!(""));
    if flag(answer, "ok") {
        let own = if present(state, "calendarRequest") {
            flag(get(state, "calendarRequest"), "own")
        } else {
            false
        };
        let mut calendar = answer.as_object().cloned().unwrap_or_default();
        calendar.insert("own".into(), json!(own));
        updates.set("calendar".into(), Value::Object(calendar));
        actions.push(act("save"));
    } else {
        updates.set("calendarProblem".into(), answer.clone());
        updates.set("step".into(), json!("calendar"));
        actions.push(act("focusStepLater"));
    }
    updates.finish(actions)
}

pub fn calendar_found_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    calendar_found_plan(&state, &answer)
}

pub fn saved_plan(state: &Value, answer: &Value) -> String {
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    updates.set("busy".into(), json!(""));
    if flag(answer, "ok") {
        let name = string(answer, "name");
        updates.set("addedName".into(), json!(name));
        if text(state, "checkStep") == "gmailPassword" {
            updates.set(
                "savedAccount".into(),
                json!({ "id": get(answer, "id").clone(), "name": get(answer, "name").clone() }),
            );
            updates.set("calendarSignIn".into(), json!(""));
            updates.set("step".into(), json!("gmailCalendar"));
            return updates.finish(actions);
        }
        updates.set("connected".into(), json!(true));
        actions.push(act("restartConnectedHold"));
    } else {
        if text(state, "step") == "calendar" {
            updates.set("step".into(), json!(string(state, "mailStep")));
        }
        updates.set("problem".into(), json!({ "kind": string(answer, "kind") }));
    }
    updates.finish(actions)
}

pub fn saved_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    saved_plan(&state, &answer)
}

pub fn google_client_read_plan(state: &Value, answer: &Value) -> Value {
    if text(state, "step") != "ownApp" || text(state, "busy") != "client" {
        return json!({ "apply": false });
    }
    json!({
        "apply": true,
        "updates": {
            "busy": "",
            "clientFile": answer,
            "ownSteps": false
        }
    })
}

pub fn google_client_saved_plan(state: &Value, answer: &Value) -> String {
    if text(state, "step") != "ownApp" || text(state, "busy") != "client" {
        return no_plan();
    }
    let mut updates = Updates::default();
    let mut actions = Vec::new();
    updates.set("busy".into(), json!(""));
    if !flag(answer, "ok") {
        updates.set("clientFile".into(), answer.clone());
        return updates.finish(actions);
    }
    if flag(state, "ownForCalendar") {
        updates.set("ownForCalendar".into(), json!(false));
        updates.set("step".into(), json!("gmailCalendar"));
        actions.push(act("addCalendar"));
    } else {
        actions.push(act("continueWithGoogle"));
    }
    updates.finish(actions)
}

pub fn google_client_saved_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    google_client_saved_plan(&state, &answer)
}

pub fn calendar_sign_in_plan(state: &Value, answer_state: &str, text_value: &str, url: &str) -> Value {
    if text(state, "step") != "gmailCalendar" || text(state, "calendarSignIn") != "waiting" {
        return json!({ "apply": false });
    }
    if answer_state == "browser" {
        return json!({
            "apply": true,
            "browser": true,
            "url": url,
            "updates": {}
        });
    }
    let next_state = if answer_state == "connected" {
        "connected"
    } else if answer_state == "cancelled" {
        ""
    } else {
        "failed"
    };
    json!({
        "apply": true,
        "browser": false,
        "updates": {
            "calendarSignIn": next_state,
            "calendarSignInText": text_value
        }
    })
}

pub fn window_active_plan(state: &Value, now_ms: f64) -> String {
    let step = text(state, "step");
    let issuer = text(state, "browserIssuer");
    let show = step == "google"
        && issuer == "google"
        && !present(state, "googleError")
        && text(state, "busy").is_empty()
        && !present(state, "pendingAnswer")
        && (flag(state, "blockDue")
            || (number(state, "browserSince") > 0.0
                && now_ms - number(state, "browserSince") >= number(state, "returnAfter")));
    if show {
        plan_with(json!({ "googleBlocked": true }), Vec::new())
    } else {
        no_plan()
    }
}

pub fn window_active_plan_json(state_json: &str, now_ms: f64) -> String {
    let state = parse_state(state_json);
    window_active_plan(&state, now_ms)
}

pub fn enter_plan(step: &str, own_enter: bool) -> &'static str {
    if step == "welcome" {
        "ignore"
    } else if own_enter {
        "ownEnter"
    } else {
        "primary"
    }
}

pub fn forget_plan() -> String {
    plan_with(
        json!({
            "found": null,
            "checked": null,
            "confirmed": false,
            "password": "",
            "problem": null
        }),
        Vec::new(),
    )
}

pub fn fill_fields_json(answer_json: &str) -> String {
    to_json(fill_fields(&parse_value(answer_json)))
}

pub fn google_client_read_plan_json(state_json: &str, answer_json: &str) -> String {
    let state = parse_state(state_json);
    let answer = parse_value(answer_json);
    to_json(google_client_read_plan(&state, &answer))
}

pub fn calendar_sign_in_plan_json(
    state_json: &str,
    answer_state: &str,
    text_value: &str,
    url: &str,
) -> String {
    let state = parse_state(state_json);
    to_json(calendar_sign_in_plan(&state, answer_state, text_value, url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(value: Value) -> Value {
        value
    }

    fn found(address: &str, extra: Value) -> Value {
        let mut base = json!({
            "address": address,
            "duplicate": false,
            "known": "",
            "name": "Example",
            "source": "autoconfig",
            "from": "mx",
            "verified": true,
            "calendar": false,
            "calendar_host": null,
            "profile": "generic",
            "fallback_user": null,
            "help": { "app_password": null, "settings": null, "plans": null },
            "settings": {
                "imap": { "host": "imap.example.com", "port": 993, "security": "tls" },
                "smtp": { "host": "smtp.example.com", "port": 465, "security": "tls" },
                "user": address,
                "sent_copy": true
            }
        });
        if let (Value::Object(dst), Value::Object(src)) = (&mut base, extra) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        base
    }

    fn account(address: &str, kind: &str, extra: Value) -> Value {
        let mut base = json!({
            "address": address,
            "name": "",
            "label": "",
            "kind": kind,
            "sign_in": "password",
            "needs_check": false,
            "check": "",
            "added": false,
            "found": found(address, json!({ "profile": if kind == "google" { "google" } else { "generic" } }))
        });
        if let (Value::Object(dst), Value::Object(src)) = (&mut base, extra) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        base
    }

    fn apps() -> Value {
        json!([
            { "app": "thunderbird", "name": "Thunderbird", "accounts": [
                account("a@example.com", "imap", json!({})),
                account("b@example.com", "google", json!({})),
                account("c@example.com", "pop", json!({ "found": null })),
                account("d@example.com", "imap", json!({ "added": true }))
            ]},
            { "app": "geary", "name": "Geary", "accounts": [
                account("b@example.com", "google", json!({ "found": found("b@example.com", json!({})) }))
            ]}
        ])
    }

    #[test]
    fn security_names_and_ports() {
        assert_eq!(security_name("tls"), "TLS");
        assert_eq!(security_name("starttls"), "STARTTLS");
        assert_eq!(port_for_security("imap", "tls"), 993);
        assert_eq!(port_for_security("imap", "starttls"), 143);
        assert_eq!(port_for_security("smtp", "tls"), 465);
        assert_eq!(port_for_security("smtp", "starttls"), 587);
    }

    #[test]
    fn import_checks_and_selection() {
        let apps = apps();
        assert!(can_import(&account("x@example.com", "imap", json!({}))));
        assert!(!can_import(&account("x@example.com", "pop", json!({ "found": null }))));
        assert!(!can_import(&account("x@example.com", "imap", json!({ "added": true }))));
        assert!(!can_import(&account("x@example.com", "imap", json!({ "found": null }))));
        assert!(same_address(" A@Example.com ", "a@example.com"));
        assert!(!same_address("a@example.com", "b@example.com"));
        assert_eq!(import_app_names(&apps), vec!["Thunderbird", "Geary"]);
        assert_eq!(import_addresses(&apps), vec!["a@example.com", "b@example.com"]);
        let checked = choose_imports(&apps);
        assert_eq!(checked, json!({ "0/0": true, "0/1": true }));
        assert_eq!(import_count(&apps, &checked), 2);
        let toggled = toggle_import(&apps, &checked, "1/0");
        assert_eq!(toggled["changed"], json!(true));
        assert_eq!(toggled["checked"], json!({ "0/0": true, "1/0": true }));
        let off = toggle_import(&apps, &toggled["checked"], "0/0");
        assert_eq!(off["checked"], json!({ "1/0": true }));
        let blocked = toggle_import(&apps, &checked, "0/2");
        assert_eq!(blocked["changed"], json!(false));
        let queue = start_import_queue(&apps, &toggled["checked"]);
        assert_eq!(queue.as_array().unwrap().len(), 2);
        assert_eq!(queue[1]["app"], json!("Geary"));
        assert_eq!(queue[1]["account"]["address"], json!("b@example.com"));
        let rows = import_rows(&apps);
        assert_eq!(rows.as_array().unwrap().len(), 5);
        assert_eq!(rows[0]["key"], json!("0/0"));
    }

    #[test]
    fn import_plan_walks_queue_skips_duplicates_and_summarizes() {
        let apps = json!([
            { "app": "thunderbird", "name": "Thunderbird", "accounts": [
                account("a@example.com", "imap", json!({})),
                account("b@example.com", "google", json!({})),
                account("c@example.com", "microsoft", json!({}))
            ]}
        ]);
        let checked = json!({ "0/0": true, "0/1": true, "0/2": true });
        let mut st = state(json!({
            "mailApps": apps, "importChecked": checked, "importQueue": [], "importIndex": -1,
            "importResults": [], "googleSignIn": true, "busy": "", "step": "importChoose"
        }));
        let start = start_import_plan(&st);
        let plan = &start;
        let u = &plan["updates"];
        assert_eq!(u["importIndex"], json!(0));
        assert_eq!(u["address"], json!("a@example.com"));
        assert_eq!(u["step"], json!("importSignIn"));
        assert_eq!(u["importQueue"].as_array().unwrap().len(), 3);
        // Apply the first step's updates to state.
        if let Value::Object(src) = u {
            if let Value::Object(dst) = &mut st {
                for (k, v) in src {
                    dst.insert(k.clone(), v.clone());
                }
            }
        }
        // Skip account 1.
        let skip = skip_import_plan(&st, "");
        let su = &skip["updates"];
        assert_eq!(su["importIndex"], json!(1));
        assert_eq!(su["address"], json!("b@example.com"));
        assert_eq!(su["importResults"].as_array().unwrap().len(), 1);
        assert_eq!(su["importResults"][0]["address"], json!("a@example.com"));
        assert_eq!(su["importResults"][0]["done"], json!(false));
        if let Value::Object(src) = su {
            if let Value::Object(dst) = &mut st {
                for (k, v) in src {
                    dst.insert(k.clone(), v.clone());
                }
            }
        }
        // Account 2 saved under a different signed-in address.
        let result = json!({ "done": true, "saved": "x@example.com", "name": "x@example.com" });
        let keep = import_keep_request(&st, &result);
        assert!(keep.is_null());
        let next = import_next_value(&st, &result, "");
        let nu = &next["updates"];
        assert_eq!(nu["importIndex"], json!(2));
        assert_eq!(nu["address"], json!("c@example.com"));
        let results = nu["importResults"].as_array().unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[1]["address"], json!("x@example.com"));
        assert_eq!(results[1]["done"], json!(true));
        assert_eq!(results[2]["address"], json!("b@example.com"));
        assert_eq!(results[2]["done"], json!(false));
        assert_eq!(results[2]["reasonKind"], json!("signedInInstead"));
        assert_eq!(results[2]["reasonArg"], json!("x@example.com"));
        if let Value::Object(src) = nu {
            if let Value::Object(dst) = &mut st {
                for (k, v) in src {
                    dst.insert(k.clone(), v.clone());
                }
            }
        }
        // Account 3 comes in with kept name, then the summary.
        let result = json!({ "done": true, "saved": "c@example.com", "name": "c", "calendars": [] });
        let keep = import_keep_request(&st, &result);
        assert_eq!(keep["address"], json!("c@example.com"));
        let next = import_next_value(&st, &result, "Kept Name");
        let nu = &next["updates"];
        assert_eq!(nu["step"], json!("importSummary"));
        assert_eq!(nu["importIndex"], json!(-1));
        assert_eq!(nu["importQueue"], json!([]));
        let results = nu["importResults"].as_array().unwrap();
        assert_eq!(results.len(), 4);
        assert_eq!(results[3]["name"], json!("Kept Name"));
        let steps = import_steps_kinds(&Value::Array(results.clone()));
        assert_eq!(steps.as_array().unwrap().len(), 4);
        assert_eq!(steps[0]["kind"], json!("skipped"));
        assert_eq!(steps[1]["kind"], json!("account"));
        assert_eq!(steps[2]["kind"], json!("skipped"));
        assert_eq!(steps[3]["providerKind"], json!("microsoft"));
        if let Value::Object(src) = nu {
            if let Value::Object(dst) = &mut st {
                for (k, v) in src {
                    dst.insert(k.clone(), v.clone());
                }
            }
        }
        // Open inbox takes the first done account and its calendars.
        let inbox_text = open_inbox_plan(&st);
        let inbox = parse_value(&inbox_text);
        assert_eq!(inbox["updates"]["handedOff"], json!(true));
        assert_eq!(inbox["actions"][0]["kind"], json!("added"));
        assert_eq!(inbox["actions"][0]["name"], json!("x@example.com"));
    }

    #[test]
    fn import_next_skips_already_saved_account_and_ends_without_summary() {
        let apps = json!([
            { "app": "thunderbird", "name": "Thunderbird", "accounts": [
                account("a@example.com", "imap", json!({})),
                account("b@example.com", "imap", json!({}))
            ]}
        ]);
        let st = json!({
            "mailApps": apps, "importChecked": {"0/0": true, "0/1": true},
            "importQueue": [
                {"account": account("a@example.com", "imap", json!({})), "app": "Thunderbird"},
                {"account": account("b@example.com", "imap", json!({})), "app": "Thunderbird"}
            ],
            "importIndex": 0, "importResults": [
                {"address": "b@example.com", "kind": "imap", "name": "", "calendars": [], "done": true, "reason": ""}
            ],
            "googleSignIn": true, "busy": "imap", "step": "importSignIn"
        });
        let plan = import_next_value(&st, &json!({ "done": false, "reason": "skip" }), "");
        let u = &plan["updates"];
        // b is already done: the queue ends and the summary stays.
        assert_eq!(u["step"], json!("importSummary"));
        assert_eq!(u["importIndex"], json!(-1));
        // When nothing came in, endImport returns to the chooser and clears the address.
        let st2 = json!({
            "mailApps": apps, "importChecked": {"0/0": true},
            "importQueue": [{"account": account("a@example.com", "imap", json!({})), "app": "Thunderbird"}],
            "importIndex": 0, "importResults": [],
            "googleSignIn": true, "busy": "", "step": "importSignIn",
            "address": "a@example.com", "found": found("a@example.com", json!({})), "profile": "generic"
        });
        let plan = import_next_value(&st2, &json!({ "done": false, "reason": "" }), "");
        let u = &plan["updates"];
        assert_eq!(u["step"], json!("welcome"));
        assert_eq!(u["address"], json!(""));
        assert_eq!(u["found"], Value::Null);
        assert_eq!(u["profile"], json!(""));
        assert_eq!(u["importResults"], json!([]));
    }

    #[test]
    fn provider_classification_and_copy_kinds() {
        let st = json!({
            "step": "address", "busy": "", "address": "lina@fastmail.com",
            "found": found("lina@fastmail.com", json!({ "known": "fastmail", "name": "Fastmail", "from": "profile", "profile": "fastmail", "calendar_host": "caldav.fastmail.com", "help": { "app_password": "https://example.com/app-password" } })),
            "confirmed": false, "problem": null, "checked": null, "calendarProblem": null,
            "calendarRequest": null, "bridge": "looking", "bridgeCertificate": null,
            "googleError": null, "googleSignIn": true, "clientFile": null, "refusedBy": "none",
            "calendarSignIn": "", "mailApps": [], "importChecked": {}, "importQueue": [],
            "importIndex": -1, "importResults": [], "addressValid": true, "shownView": "password",
            "googleFrom": "address", "gmailFrom": "welcome", "ownProject": "", "microsoftSignedIn": null,
            "firstRun": true, "hold": "", "connected": false, "onboarding": false, "ownForCalendar": false,
            "mailApps": [], "importing": false
        });
        let d = decide(&st);
        assert_eq!(d["result"], json!("provider"));
        assert_eq!(d["wantsPassword"], json!(true));
        assert_eq!(d["preset"], json!("fastmail"));
        assert_eq!(d["domain"], json!("fastmail.com"));
        assert_eq!(d["providerName"], json!("Fastmail"));
        assert_eq!(d["wantsCalendar"], json!(true));
        assert_eq!(d["view"], json!("password"));
        assert_eq!(d["primaryText"]["key"], json!("continue"));
        assert_eq!(d["primaryEnabled"], json!(false));
        assert_eq!(d["calendarTitleKey"], json!("notFound"));
        assert_eq!(d["words"]["key"], json!("password"));
        assert_eq!(d["words"]["providerName"], json!("Fastmail"));
        assert_eq!(d["settingsText"]["kind"], json!("openSettings"));
        assert_eq!(d["words"]["address"], json!("lina@fastmail.com"));
        assert_eq!(d["focusTarget"]["target"], json!("password"));
        assert_eq!(d["shownLinks"], json!([]));
        let found_info = &d["foundInfo"];
        assert_eq!(found_info["kind"], json!("provider"));
        assert_eq!(found_info["known"], json!(true));
        let st2 = json!({
            "step": "address", "busy": "", "address": "sam@studio.example",
            "found": found("sam@studio.example", json!({ "known": "gmail", "profile": "google", "from": "mx", "verified": true })),
            "confirmed": false, "problem": null, "checked": null, "calendarProblem": null,
            "calendarRequest": null, "bridge": "looking", "bridgeCertificate": null,
            "googleError": null, "googleSignIn": true, "clientFile": null, "refusedBy": "none",
            "calendarSignIn": "", "mailApps": [], "importChecked": {}, "importQueue": [],
            "importIndex": -1, "importResults": [], "addressValid": true, "shownView": "found",
            "googleFrom": "address", "gmailFrom": "welcome", "ownProject": "", "microsoftSignedIn": null,
            "firstRun": true, "hold": "", "connected": false, "onboarding": false, "ownForCalendar": false
        });
        let d = decide(&st2);
        assert_eq!(d["result"], json!("google"));
        assert_eq!(d["googleAddress"], json!(true));
        assert_eq!(d["workspace"], json!(true));
        assert_eq!(d["primaryText"]["key"], json!("continueGoogle"));
        assert_eq!(d["primaryIcon"], json!(""));
        assert_eq!(d["words"]["key"], json!("found"));
        assert_eq!(d["words"]["address"], json!("sam@studio.example"));
    }

    #[test]
    fn gmail_password_and_banner_rules() {
        let st = json!({
            "step": "gmailPassword", "busy": "", "address": "you@gmail.com", "addressValid": true,
            "password": "abcd efgh ijkl mnop", "passwordTried": false,
            "problem": null, "googleError": null, "googleSignIn": true,
            "found": found("you@gmail.com", json!({ "known": "gmail", "profile": "google" })),
            "calendarSignIn": "", "importing": false
        });
        let d = decide(&st);
        assert_eq!(d["appPasswordText"], json!("abcdefghijklmnop"));
        assert_eq!(d["appPasswordValid"], json!(true));
        assert_eq!(d["primaryEnabled"], json!(true));
        assert_eq!(d["primaryText"]["key"], json!("continue"));
        assert_eq!(d["gmailPasswordErrorKind"], json!(""));
        let mut st2 = st.clone();
        st2["password"] = json!("short");
        st2["passwordTried"] = json!(true);
        let d = decide(&st2);
        assert_eq!(d["gmailPasswordErrorKind"], json!("googleShort"));
        assert_eq!(d["primaryEnabled"], json!(false));
        let mut st3 = st.clone();
        st3["problem"] = json!({"kind": "password", "side": "imap"});
        let d = decide(&st3);
        assert_eq!(d["gmailPasswordErrorKind"], json!("googleRejected"));
        assert_eq!(d["primaryText"]["key"], json!("tryAgain"));
        assert_eq!(d["banner"], Value::Null);
        // Sending password error: no field error and no banner either.
        st3["problem"] = json!({"kind": "password", "side": "smtp"});
        let d = decide(&st3);
        assert_eq!(d["gmailPasswordErrorKind"], json!(""));
        assert_eq!(d["banner"]["kind"], json!("passwordSmtp"));
        assert_eq!(d["banner"]["actionKind"], json!("editSending"));
        // Google banner tones and icons.
        let mut st4 = st.clone();
        st4["step"] = json!("google");
        st4["googleError"] = json!({"state": "refused", "text": "", "details": ""});
        let d = decide(&st4);
        assert_eq!(d["googleBanner"]["textKind"], json!("limit"));
        assert_eq!(d["googleBanner"]["tone"], json!("danger"));
        assert_eq!(d["googleBanner"]["icon"], json!("alert"));
        st4["googleError"] = json!({"state": "offline", "text": "off", "details": ""});
        let d = decide(&st4);
        assert_eq!(d["googleBanner"]["tone"], json!("warning"));
        assert_eq!(d["googleBanner"]["icon"], json!("wifi-off"));
        assert_eq!(d["googleBanner"]["textKind"], json!("error"));
    }

    #[test]
    fn actions_choose_steps_and_build_requests() {
        let st = json!({
            "step": "address", "busy": "", "address": " lina@north.example ", "addressValid": true,
            "found": found("lina@north.example", json!({ "profile": "generic", "calendar_host": null, "verified": false })),
            "confirmed": false, "password": "secret", "user": "lina@north.example",
            "imapHost": "imap.north.example", "imapPort": 993, "imapSecurity": "tls",
            "smtpHost": "smtp.north.example", "smtpPort": 465, "smtpSecurity": "tls",
            "sentCopy": true, "checked": null, "checkStep": "address", "mailStep": "address",
            "calendar": null, "calendarProblem": null, "calendarUrl": "", "calendarPassword": "",
            "calendarRequest": null, "bridge": "looking", "bridgeCertificate": null,
            "googleSignIn": true, "googleError": null, "googleFrom": "welcome", "gmailFrom": "welcome",
            "refusedBy": "none", "lastRefusal": null, "ownForCalendar": false, "importing": false
        });
        let d = decide(&st);
        assert_eq!(d["result"], json!("unverified"));
        assert_eq!(d["wantsPassword"], json!(false));
        assert_eq!(d["primaryText"]["key"], json!("useTheseServers"));
        let plan = primary_plan(&st);
        let p = parse_value(&plan);
        assert_eq!(p["updates"]["confirmed"], json!(true));
        let mut st2 = st.clone();
        st2["confirmed"] = json!(true);
        let d = decide(&st2);
        assert_eq!(d["wantsPassword"], json!(true));
        assert_eq!(d["view"], json!("password"));
        assert_eq!(d["primaryEnabled"], json!(true));
        let p = parse_value(&primary_plan(&st2));
        assert_eq!(p["actions"][0]["kind"], json!("connect"));
        let settings = parse_value(&settings_json(&st2));
        assert_eq!(settings["imap"]["host"], json!("imap.north.example"));
        assert_eq!(settings["user"], json!("lina@north.example"));
        let request = parse_value(&check_request_json(&st2));
        assert_eq!(request["address"], json!("lina@north.example"));
        assert_eq!(request["settings"]["smtp"]["port"], json!(465));
        assert_eq!(request["jmap"], Value::Null);
        let connect = parse_value(&connect_plan(&st2));
        assert_eq!(connect["updates"]["busy"], json!("imap"));
        assert_eq!(connect["updates"]["checkStep"], json!("address"));
        assert_eq!(connect["actions"][0]["kind"], json!("accountSetupCheck"));
        assert!(connect["actions"][0]["request"].as_str().unwrap().contains("\"user\":\"lina@north.example\""));
        assert_eq!(connect["actions"][0]["password"], json!("secret"));
        let save = parse_value(&save_request_json(&json!({
            "address": "lina@north.example", "found": found("lina@north.example", json!({ "profile": "fastmail" })),
            "checked": { "settings": settings, "jmap": null },
            "calendar": { "home_set": "https://home/", "discovered": { "quirks": {} } },
            "checkStep": "address", "bridgeCertificate": null
        })));
        assert_eq!(save["address"], json!("lina@north.example"));
        assert_eq!(save["profile"], json!("fastmail"));
        assert_eq!(save["calendar"]["home_set"], json!("https://home/"));
        assert_eq!(save["jmap"], Value::Null);
    }

    #[test]
    fn back_and_primary_navigation() {
        let base = json!({
            "firstRun": false, "step": "welcome", "busy": "", "connected": false, "hold": "",
            "problem": null, "found": null, "checked": null, "confirmed": false, "calendarProblem": null,
            "bridge": "looking", "bridgeCertificate": null, "googleError": null, "googleFrom": "welcome",
            "microsoftSignedIn": null, "importing": false, "fromApps": false, "googleSignIn": true,
            "refusedBy": "none", "lastRefusal": null, "ownForCalendar": false, "gmailFrom": "welcome",
            "profile": "google", "ownProject": "", "clientFile": null, "address": "", "addressValid": false,
            "password": "", "passwordTried": false, "checkStep": "address", "mailStep": "address",
            "calendarUrl": "", "calendarPassword": "", "calendarRequest": null,
            "calendarSignIn": "", "addedName": "", "addedAddress": "", "handedOff": false,
            "onboarding": false, "accountStates": [], "syncingJson": "[]", "waitedEnough": false,
            "shownEnough": false, "motionScale": 1, "shownView": "welcome", "step": "welcome",
            "importQueue": [], "importIndex": -1, "importResults": [], "mailApps": [], "importChecked": {}
        });
        let p = parse_value(&back_plan(&base));
        assert_eq!(p["actions"][0]["kind"], json!("closed"));
        // Back from address with found forgets it.
        let mut st = base.clone();
        st["step"] = json!("address");
        st["found"] = found("a@example.com", json!({}));
        let p = parse_value(&back_plan(&st));
        assert_eq!(p["actions"][0]["kind"], json!("forget"));
        assert_eq!(p["updates"]["problem"], Value::Null);
        // Working lookup cancels without clearing the step.
        st["busy"] = json!("finding");
        let p = parse_value(&back_plan(&st));
        assert_eq!(p["updates"]["busy"], json!(""));
        assert_eq!(p["actions"][0]["kind"], json!("accountSetupCancel"));
        // Pick other.
        let p = parse_value(&pick_plan(&base, "other"));
        assert_eq!(p["updates"]["profile"], json!(""));
        assert_eq!(p["updates"]["step"], json!("address"));
        // Gmail off opens app password.
        let p = parse_value(&open_gmail_plan(&json!({ "googleSignIn": false }), "address"));
        assert_eq!(p["updates"]["gmailFrom"], json!("address"));
        assert_eq!(p["updates"]["step"], json!("gmailPassword"));
        assert_eq!(p["updates"]["password"], json!(""));
        // Primary on import choose starts import.
        let mut st = base.clone();
        st["step"] = json!("importChoose");
        st["mailApps"] = apps();
        st["importChecked"] = json!({ "0/0": true });
        let d = decide(&st);
        assert_eq!(d["primaryEnabled"], json!(true));
        assert_eq!(d["primaryText"]["key"], json!("addOneAccount"));
        let p = parse_value(&primary_plan(&st));
        assert_eq!(p["actions"][0]["kind"], json!("startImport"));
        // Google answered duplicate in import skips with the QML reason kind.
        let mut st = base.clone();
        st["step"] = json!("google");
        st["importQueue"] = json!([{"account": account("a@example.com", "imap", json!({})), "app": "Thunderbird"}]);
        st["importIndex"] = json!(0);
        let p = parse_value(&google_answered_plan(&st, "duplicate", "", ""));
        assert_eq!(p["actions"][0]["kind"], json!("skipImport"));
        assert_eq!(p["actions"][0]["reasonKind"], json!("signedInAlreadyIn"));
        // Google refused sets refusedBy limit and error.
        st["importQueue"] = json!([]);
        st["importIndex"] = json!(-1);
        let p = parse_value(&google_answered_plan(&st, "refused", "no", "d"));
        assert_eq!(p["updates"]["refusedBy"], json!("limit"));
        assert_eq!(p["updates"]["googleError"]["state"], json!("refused"));
        // Google done adds the account and refreshes.
        let p = parse_value(&google_answered_plan(&st, "done", "you@example.com added", ""));
        assert_eq!(p["actions"][0]["kind"], json!("accountSetupRefresh"));
        assert_eq!(p["actions"][1]["kind"], json!("accountIn"));
        assert_eq!(p["actions"][1]["name"], json!("you@example.com"));
        // Done with Testing ends sets ownAppTesting.
        let details = json!({ "id": 9, "ends": 1796850000000.0 }).to_string();
        let p = parse_value(&google_answered_plan(&st, "done", "you@example.com added", &details));
        assert_eq!(p["updates"]["step"], json!("ownAppTesting"));
        assert_eq!(p["updates"]["testingAccount"], json!(9));
        assert_eq!(p["updates"]["addedName"], json!("you@example.com"));
    }

    #[test]
    fn microsoft_keyring_and_bridge_plans() {
        let st = json!({
            "step": "microsoft", "busy": "", "googleFrom": "welcome", "microsoftSignedIn": null,
            "importing": false, "googleError": null, "googleUrl": "", "address": "a@b.com", "addressValid": true,
            "browserIssuer": "microsoft", "windowActive": true, "shownView": "waiting"
        });
        let p = parse_value(&microsoft_sign_in_plan(&st, -1, "browser", &json!({"url": "https://x"}).to_string()));
        assert_eq!(p["updates"]["googleUrl"], json!("https://x"));
        assert_eq!(p["actions"][0]["kind"], json!("openUrl"));
        let p = parse_value(&microsoft_sign_in_plan(&st, -1, "signedIn", &json!({"address": "you@outlook.com", "mail": "", "sending": ""}).to_string()));
        assert_eq!(p["updates"]["step"], json!("microsoftConfirm"));
        assert_eq!(p["updates"]["microsoftSignedIn"]["address"], json!("you@outlook.com"));
        let p = parse_value(&microsoft_sign_in_plan(&st, -1, "done", &json!({"text": "Microsoft 365 added", "url": "", "details": ""}).to_string()));
        assert_eq!(p["actions"][0]["kind"], json!("accountIn"));
        assert_eq!(p["actions"][0]["name"], json!("Microsoft 365"));
        assert_eq!(p["actions"][1]["kind"], json!("accountSetupRefresh"));
        let mut st2 = st.clone();
        st2["step"] = json!("microsoft");
        st2["busy"] = json!(KEYRING_KIND);
        let p = parse_value(&keyring_checked_plan(&st2, true));
        assert_eq!(p["updates"]["step"], json!("microsoft"));
        assert_eq!(p["actions"][0]["kind"], json!("mailServiceAddMicrosoftAccount"));
        let p = parse_value(&keyring_checked_plan(&st2, false));
        assert_eq!(p["updates"]["googleError"]["state"], json!(KEYRING_KIND));
        let mut st_no_browser = st2.clone();
        st_no_browser["step"] = json!("welcome");
        let p = parse_value(&keyring_checked_plan(&st_no_browser, false));
        assert_eq!(p["updates"]["problem"]["kind"], json!(KEYRING_KIND));
        let mut st3 = st.clone();
        st3["step"] = json!("proton");
        st3["bridge"] = json!("looking");
        let p = parse_value(&bridge_found_plan(&st3, &json!({"ok": true, "fingerprint": "abc", "valid_from": "2026-11-18"})));
        assert_eq!(p["updates"]["bridge"], json!("password"));
        assert_eq!(p["updates"]["bridgeCertificate"]["fingerprint"], json!("abc"));
        let p = parse_value(&bridge_found_plan(&st3, &json!({"ok": false})));
        assert_eq!(p["updates"]["bridge"], json!("notRunning"));
        assert_eq!(p["updates"]["bridgeCertificate"], Value::Null);
        // Changed certificate reads Bridge again.
        let mut st4 = json!({
            "step": "proton", "busy": "imap", "bridge": "trust", "bridgeCertificate": {"fingerprint": "abc"},
            "checked": null, "problem": null
        });
        let p = parse_value(&checked_plan(&st4, &json!({"ok": false, "side": "imap", "kind": "certificate", "reason": "changed"})));
        assert_eq!(p["updates"]["problem"], Value::Null);
        assert_eq!(p["actions"][0]["kind"], json!("findBridge"));
        st4["bridge"] = json!("password");
        let p = parse_value(&checked_plan(&st4, &json!({"ok": false, "side": "imap", "kind": "password"})));
        assert_eq!(p["updates"]["bridge"], json!("password"));
        assert_eq!(p["updates"]["problem"]["kind"], json!("password"));
        st4["bridge"] = json!("trust");
        let p = parse_value(&checked_plan(&st4, &json!({"ok": false, "side": "imap", "kind": "connect"})));
        assert_eq!(p["updates"]["bridge"], json!("notRunning"));
        assert_eq!(p["updates"]["problem"], Value::Null);
        let p = parse_value(&checked_plan(&st4, &json!({"ok": false, "side": "imap", "kind": "connect"})));
        assert_eq!(p["updates"]["problem"], Value::Null);
    }

    #[test]
    fn checked_calendar_saved_and_sync_plans() {
        let mut st = json!({
            "step": "address", "busy": "imap", "checkStep": "address", "mailStep": "address",
            "problem": null, "found": found("a@example.com", json!({"calendar_host": null, "profile": "generic"})),
            "calendar": null, "calendarProblem": null, "calendarRequest": null, "calendarUrl": "",
            "calendarPassword": "", "password": "secret", "address": "a@example.com",
            "addressValid": true, "user": "", "sentCopy": true, "checked": null,
            "calendarSignIn": "", "savedAccount": null, "addedName": "", "addedAddress": "",
            "hold": "", "handedOff": false, "accountStates": [], "syncingJson": "[]",
            "waitedEnough": false, "shownEnough": false, "motionScale": 1, "onboarding": true,
            "importing": false, "importQueue": [], "importIndex": -1, "importResults": []
        });
        // Refused mail check.
        let p = parse_value(&checked_plan(&st, &json!({"ok": false, "side": "imap", "kind": "not_found"})));
        assert_eq!(p["updates"]["busy"], json!(""));
        assert_eq!(p["actions"][0]["kind"], json!("edit"));
        // Passing check with no calendar goes straight to save.
        let settings = json!({"imap": {"host": "imap.example.com", "port": 993, "security": "tls"},
            "smtp": {"host": "smtp.example.com", "port": 465, "security": "tls"},
            "user": "a@example.com", "sent_copy": true});
        let p = parse_value(&checked_plan(&st, &json!({"ok": true, "can_move": true, "has_archive": true, "settings": settings})));
        assert_eq!(p["updates"]["user"], json!("a@example.com"));
        assert_eq!(p["actions"][0]["kind"], json!("afterCheck"));
        // Limits step.
        let p = parse_value(&checked_plan(&st, &json!({"ok": true, "can_move": false, "has_archive": true, "settings": settings})));
        assert_eq!(p["updates"]["step"], json!("limits"));
        assert_eq!(p["updates"]["busy"], json!(""));
        // afterCheck with a calendar runs the calendar check.
        st["found"] = found("a@example.com", json!({"calendar_host": "caldav.example.com"}));
        let p = parse_value(&after_check_plan(&st));
        assert_eq!(p["updates"]["mailStep"], json!("address"));
        assert_eq!(p["updates"]["calendarUrl"], json!(""));
        assert_eq!(p["actions"][0]["kind"], json!("findCalendar"));
        // findCalendar builds the request and chooses the own password.
        let f = parse_value(&find_calendar_plan_json(serde_json::to_string(&st).unwrap().as_str(), "\"https://dav.example.com/\"", true));
        assert_eq!(f["updates"]["busy"], json!("calendar"));
        assert_eq!(f["updates"]["calendarRequest"]["url"], json!("https://dav.example.com/"));
        assert_eq!(f["updates"]["calendarRequest"]["own"], json!(true));
        assert_eq!(f["actions"][0]["password"], json!(""));
        st["calendarPassword"] = json!("cal-pass");
        let f = parse_value(&find_calendar_plan_json(serde_json::to_string(&st).unwrap().as_str(), "\"https://dav.example.com/\"", true));
        assert_eq!(f["actions"][0]["password"], json!("cal-pass"));
        // Calendar answer ok stores own and saves.
        st["busy"] = json!("calendar");
        st["calendarRequest"] = json!({"url": "https://dav.example.com/", "own": true});
        let p = parse_value(&calendar_found_plan(&st, &json!({"ok": true, "home_set": "https://home/", "discovered": {}, "calendars": [{"name": "Personal", "color": null}]})));
        assert_eq!(p["updates"]["calendar"]["own"], json!(true));
        assert_eq!(p["actions"][0]["kind"], json!("save"));
        st["calendar"] = p["updates"]["calendar"].clone();
        // Saved with gmailPassword goes to the calendar sign-in page.
        st["checkStep"] = json!("gmailPassword");
        let p = parse_value(&saved_plan(&st, &json!({"ok": true, "id": 7, "name": "you@gmail.com", "tone": 1})));
        assert_eq!(p["updates"]["step"], json!("gmailCalendar"));
        assert_eq!(p["updates"]["savedAccount"]["id"], json!(7));
        // Saved normal holds connected.
        st["checkStep"] = json!("address");
        let p = parse_value(&saved_plan(&st, &json!({"ok": true, "id": 7, "name": "Fastmail", "tone": 1})));
        assert_eq!(p["updates"]["connected"], json!(true));
        assert_eq!(p["actions"][0]["kind"], json!("restartConnectedHold"));
        // Failed save on calendar goes back to mailStep.
        st["step"] = json!("calendar");
        let p = parse_value(&saved_plan(&st, &json!({"ok": false, "kind": "failed"})));
        assert_eq!(p["updates"]["step"], json!("address"));
        assert_eq!(p["updates"]["problem"]["kind"], json!("failed"));
        // First sync settles once mail is in, or the sync fails.
        let mut sync = json!({
            "hold": "syncing", "handedOff": false, "addedName": "you@example.com",
            "accountStates": [{"name": "you@example.com", "state": "syncing"}],
            "syncingJson": "[{\"name\":\"you@example.com\",\"messages\":3,\"total\":3}]",
            "waitedEnough": false, "shownEnough": true, "motionScale": 1
        });
        let p = parse_value(&settle_sync_plan(&sync));
        assert_eq!(p["updates"]["hold"], json!("done"));
        assert_eq!(p["actions"].as_array().unwrap().len(), 0);
        sync["shownEnough"] = json!(false);
        let p = parse_value(&settle_sync_plan(&sync));
        assert_eq!(p["updates"], json!({}));
        sync["accountStates"] = json!([{"name": "other@example.com", "state": "failed"}]);
        let p = parse_value(&settle_sync_plan(&sync));
        assert_eq!(p["actions"].as_array().unwrap().len(), 0);
        sync["accountStates"] = json!([{"name": "you@example.com", "state": "failed"}]);
        let p = parse_value(&settle_sync_plan(&sync));
        assert_eq!(p["actions"][0]["kind"], json!("toInbox"));
        // holdFirstSync resets and restarts the timers.
        let p = parse_value(&hold_first_sync_plan(&sync, "you@example.com", "you@example.com"));
        assert_eq!(p["updates"]["hold"], json!("syncing"));
        assert_eq!(p["updates"]["waitedEnough"], json!(false));
        assert_eq!(p["actions"][2]["kind"], json!("settleSync"));
    }

    #[test]
    fn window_active_waits_for_return_after_and_blocks_an_early_return() {
        let base = json!({
            "step": "google", "browserIssuer": "google", "googleError": null, "busy": "",
            "blockDue": false, "browserSince": 100.0, "returnAfter": 200.0,
            "pendingAnswer": null, "googleBlocked": false
        });
        let early = parse_value(&window_active_plan(&base, 299.0));
        assert_eq!(early["updates"], json!({}));
        let due = parse_value(&window_active_plan(&base, 300.0));
        assert_eq!(due["updates"]["googleBlocked"], json!(true));
        let mut flagged = base.clone();
        flagged["blockDue"] = json!(true);
        flagged["browserSince"] = json!(0.0);
        let due = parse_value(&window_active_plan(&flagged, 1000.0));
        assert_eq!(due["updates"]["googleBlocked"], json!(true));
        // A due banner waits while the answer still waits for the active window.
        flagged["pendingAnswer"] = json!(true);
        let wait = parse_value(&window_active_plan(&flagged, 1000.0));
        assert_eq!(wait["updates"], json!({}));
        // The browser must have opened before the elapsed time counts.
        let mut not_opened = base.clone();
        not_opened["browserSince"] = json!(0.0);
        let wait = parse_value(&window_active_plan(&not_opened, 10000.0));
        assert_eq!(wait["updates"], json!({}));
    }

    #[test]
    fn choose_imports_plan_sets_the_chooser_state() {
        let plan = parse_value(&choose_imports_plan_json(&apps().to_string()));
        assert_eq!(plan["updates"]["step"], json!("importChoose"));
        assert_eq!(plan["updates"]["problem"], Value::Null);
        assert_eq!(plan["updates"]["importChecked"], json!({ "0/0": true, "0/1": true }));
    }

    #[test]
    fn focus_links_and_found_facts() {
        let mut st = json!({
            "step": "address", "busy": "", "address": "sam@studio.example", "addressValid": true,
            "found": found("sam@studio.example", json!({
                "known": "gmail", "profile": "google", "name": "Gmail", "from": "profile",
                "calendar_host": null, "verified": true
            })),
            "confirmed": false, "problem": null, "checked": null, "calendarProblem": null,
            "calendarRequest": null, "googleSignIn": true, "googleError": null, "clientFile": null,
            "ownProject": "", "refusedBy": "none", "calendarSignIn": "", "browserIssuer": "google",
            "gmailFrom": "welcome", "microsoftSignedIn": null, "linked": false, "shownView": "found",
            "importQueue": [], "importIndex": -1, "importResults": [], "mailApps": [], "importChecked": {},
            "ownForCalendar": false, "hold": "", "firstRun": true, "bridge": "looking",
            "focusSmtp": false, "password": "", "passwordTried": false, "calendarUrl": "",
            "calendarPassword": "", "sentCopy": true, "user": "", "imapHost": "", "imapPort": 993,
            "imapSecurity": "tls", "smtpHost": "", "smtpPort": 465, "smtpSecurity": "tls",
            "connected": false, "addedName": "", "addedAddress": "", "ownAppTesting": false
        });
        let d = decide(&st);
        assert_eq!(d["result"], json!("google"));
        assert_eq!(d["foundInfo"], Value::Null);
        // Gmail on shown views: links.
        st["shownView"] = json!("gmail");
        let d = decide(&st);
        assert_eq!(d["shownLinks"], json!([]));
        st["ownProject"] = json!("proj-1");
        let d = decide(&st);
        assert_eq!(d["shownLinks"], json!(["password"]));
        st["shownView"] = json!("gmailPassword");
        st["googleSignIn"] = json!(false);
        let d = decide(&st);
        assert_eq!(d["shownLinks"], json!(["ownapp"]));
        st["shownView"] = json!("browserError");
        st["step"] = json!("google");
        st["googleError"] = json!({"state": "refused", "text": "", "details": ""});
        st["refusedBy"] = json!("limit");
        let d = decide(&st);
        assert_eq!(d["shownLinks"], json!(["ownapp"]));
        st["googleError"] = json!({"state": "denied", "text": "", "details": ""});
        let d = decide(&st);
        assert_eq!(d["shownLinks"], json!(["password"]));
        // Words and focus for the confirmation page.
        let mut st2 = st.clone();
        st2["step"] = json!("microsoftConfirm");
        st2["shownView"] = json!("confirm");
        st2["microsoftSignedIn"] = json!({"address": "<b>x</b>@example.com"});
        st2["googleError"] = Value::Null;
        let d = decide(&st2);
        assert_eq!(d["words"]["key"], json!("confirm"));
        assert_eq!(d["words"]["address"], json!("<b>x</b>@example.com"));
        assert_eq!(d["focusTarget"]["target"], json!("primary"));
        // Shown links keys stay localized in QML.
        let _ = json!({"note": "focus/links tested"});
    }
}


/// The IMAP/SMTP settings type a new password account is saved with.
pub use mailbox_imap::{Fingerprint, ImapSettings, Security as ImapSecurity, Server as ImapServer};

/// Parse the wizard's security key (`tls` or `starttls`).
pub fn imap_security(key: &str) -> Option<ImapSecurity> {
    match key {
        "tls" => Some(ImapSecurity::Tls),
        "starttls" => Some(ImapSecurity::StartTls),
        _ => None,
    }
}

/// Build the server settings of a manual IMAP/SMTP account, with the wizard's validation.
#[allow(clippy::too_many_arguments)]
pub fn manual_imap_settings(
    imap_host: &str,
    imap_port: &str,
    imap_security_key: &str,
    smtp_host: &str,
    smtp_port: &str,
    smtp_security_key: &str,
    username: &str,
    sent_copy: bool,
) -> Result<ImapSettings, String> {
    let imap_host = imap_host.trim();
    let smtp_host = smtp_host.trim();
    if imap_host.is_empty() || smtp_host.is_empty() {
        return Err("Enter the IMAP and SMTP server names.".into());
    }
    let imap_port = imap_port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| "Enter a valid port number.".to_string())?;
    let smtp_port = smtp_port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| "Enter a valid port number.".to_string())?;
    if username.trim().is_empty() {
        return Err("Enter the user name.".into());
    }
    let imap_tls = imap_security(imap_security_key)
        .ok_or_else(|| "Choose a valid IMAP security.".to_string())?;
    let smtp_security = imap_security(smtp_security_key)
        .ok_or_else(|| "Choose a valid SMTP security.".to_string())?;
    Ok(ImapSettings {
        imap: ImapServer {
            host: imap_host.to_owned(),
            port: imap_port,
            security: imap_tls,
        },
        smtp: ImapServer {
            host: smtp_host.to_owned(),
            port: smtp_port,
            security: smtp_security,
        },
        user: username.trim().to_owned(),
        sent_copy,
    })
}

/// The certificate a local Proton Mail Bridge showed, before any password is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeCertificateInfo {
    pub fingerprint: String,
    pub valid_from: Option<String>,
}

/// Read the Bridge certificate with no sign-in. Only a loopback host is accepted.
pub async fn probe_bridge_certificate(
    host: &str,
    port: u16,
    security: &str,
) -> Result<BridgeCertificateInfo, String> {
    let security = imap_security(security)
        .ok_or_else(|| "Choose a valid IMAP security.".to_string())?;
    let server = ImapServer {
        host: host.trim().to_owned(),
        port,
        security,
    };
    let seen = mailbox_imap::setup::bridge_certificate(&server)
        .await
        .map_err(|_| {
            "Mailbox could not reach Proton Mail Bridge on this computer. Start Bridge, then try again."
                .to_string()
        })?;
    Ok(BridgeCertificateInfo {
        fingerprint: seen.fingerprint.to_string(),
        valid_from: seen.valid_from_text(),
    })
}

/// The trusted certificate value a new Bridge account is saved with.
pub fn trusted_bridge(
    fingerprint: &str,
    valid_from: Option<String>,
) -> Result<crate::service::bridge::Trusted, String> {
    let fingerprint = mailbox_imap::Fingerprint::parse(fingerprint.trim())
        .ok_or_else(|| "The Bridge certificate fingerprint is not valid.".to_string())?;
    Ok(crate::service::bridge::Trusted {
        fingerprint,
        valid_from,
    })
}

#[cfg(test)]
mod manual_imap_tests {
    use super::*;

    #[test]
    fn manual_imap_settings_validates_fields_and_ports() {
        assert!(manual_imap_settings("", "993", "tls", "smtp.example.com", "465", "tls", "me@example.com", true).is_err());
        assert!(manual_imap_settings("imap.example.com", "0", "tls", "smtp.example.com", "465", "tls", "me@example.com", true).is_err());
        assert!(manual_imap_settings("imap.example.com", "993", "ssl", "smtp.example.com", "465", "tls", "me@example.com", true).is_err());
        assert!(manual_imap_settings("imap.example.com", "993", "tls", "smtp.example.com", "465", "tls", "  ", true).is_err());
        let settings = manual_imap_settings(
            "imap.example.com",
            "143",
            "starttls",
            "smtp.example.com",
            "587",
            "starttls",
            " me@example.com ",
            false,
        )
        .unwrap();
        assert_eq!(settings.imap.host, "imap.example.com");
        assert_eq!(settings.imap.port, 143);
        assert_eq!(settings.imap.security, ImapSecurity::StartTls);
        assert_eq!(settings.smtp.port, 587);
        assert_eq!(settings.user, "me@example.com");
        assert!(!settings.sent_copy);
        assert!(trusted_bridge("not-a-fingerprint", None).is_err());
    }
}
