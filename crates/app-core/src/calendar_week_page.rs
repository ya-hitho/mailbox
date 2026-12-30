//! Toolkit-free rules for `CalendarWeekPage.qml` (ADR 0032).
//!
//! The page keeps the QML item tree, focus, timers, dialogs and view geometry. This module owns
//! the state decisions those items use: workspace navigation and focus choices, date and view
//! movement, account/calendar scope selection, quick create and draft restore, event actions,
//! conflict choices, and zoom steps. Functions take primitive values or JSON text and return JSON
//! decisions, so the QML bridge only converts arguments.

use serde_json::{Map, Value, json};

use crate::calendar_month::{civil_date, day_number, start_of_week};

type Date = (i32, i32, i32);

fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<i32>().ok()?;
    let day = parts.next()?.parse::<i32>().ok()?;
    if parts.next().is_some()
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
    {
        return None;
    }
    Some((year, month, day))
}

fn iso_date((year, month, day): Date) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

fn date_from_day(day: i32) -> Date {
    let value = civil_date(day);
    (value.year, value.month, value.day)
}

fn add_days((year, month, day): Date, offset: i32) -> Date {
    date_from_day(day_number(year, month, day).saturating_add(offset))
}

fn week_start(date: Date, first_day: i32) -> Date {
    let (year, month, day) = date;
    date_from_day(start_of_week(year, month, day, first_day))
}

fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn add_months_clamped((year, month, day): Date, step: i32) -> Date {
    let total = i64::from(year) * 12 + i64::from(month - 1) + i64::from(step);
    let target_year = total.div_euclid(12) as i32;
    let target_month = total.rem_euclid(12) as i32 + 1;
    let target_day = day.min(days_in_month(target_year, target_month));
    (target_year, target_month, target_day)
}

fn parse_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: Value) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "{}".into())
}

fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn bool_of(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn array_of(value: &Value) -> &[Value] {
    value
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn accounts_of(value: &Value) -> &[Value] {
    array_of(value)
}

fn calendars_of(account: &Value) -> &[Value] {
    account
        .get("calendars")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn string_list(value: &Value) -> Vec<String> {
    array_of(value)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn account_key(account: &Value) -> &str {
    text_of(account, "key")
}

fn calendar_key(calendar: &Value) -> &str {
    text_of(calendar, "key")
}

fn is_writable(calendar: &Value) -> bool {
    bool_of(calendar, "writable")
}

fn is_connected(account: &Value) -> bool {
    bool_of(account, "connected")
}

fn can_turn_on(account: &Value) -> bool {
    bool_of(account, "google") || bool_of(account, "caldav")
}

fn account_has_calendars(account: &Value) -> bool {
    !calendars_of(account).is_empty()
}

fn account_is_shown(account: &Value) -> bool {
    is_connected(account) || account_has_calendars(account) || can_turn_on(account)
}

fn scope_matches_account_or_calendar(account: &Value, scope: &str) -> bool {
    account_key(account) == scope
        || calendars_of(account)
            .iter()
            .any(|calendar| calendar_key(calendar) == scope)
}

fn calendar_in_scope(account: &Value, calendar: &Value, scope: &str) -> bool {
    scope.is_empty()
        || account_key(account) == scope
        || calendar_key(calendar) == scope
}

fn calendar_writable_in_scope(accounts: &[Value], scope: &str, key: &str) -> bool {
    accounts.iter().any(|account| {
        calendars_of(account).iter().any(|calendar| {
            is_writable(calendar) && calendar_key(calendar) == key
                && calendar_in_scope(account, calendar, scope)
        })
    })
}

fn writable_choices(accounts: &[Value], scope: &str) -> Vec<Value> {
    let mut choices = Vec::new();
    for account in accounts {
        for calendar in calendars_of(account) {
            if !is_writable(calendar) || !calendar_in_scope(account, calendar, scope) {
                continue;
            }
            let label = text_of(calendar, "name");
            let account_name = text_of(account, "name");
            let hint = if label.trim().to_lowercase() == account_name.trim().to_lowercase() {
                ""
            } else {
                account_name
            };
            choices.push(json!({
                "value": calendar_key(calendar),
                "label": label,
                "hint": hint,
                "account": account.get("tone").cloned().unwrap_or(Value::Null),
                "accountKey": account_key(account),
                "address": account.get("address").and_then(Value::as_str).unwrap_or(""),
                "primary": bool_of(calendar, "primary"),
                "shade": calendar.get("shade").cloned().unwrap_or(Value::Null),
            }));
        }
    }
    choices
}

fn account_of_value(accounts: &[Value], key: &str) -> i32 {
    if key.is_empty() {
        return -1;
    }
    let owner = accounts
        .iter()
        .find(|account| scope_matches_account_or_calendar(account, key));
    let source = owner.map(account_key).unwrap_or(key);
    source
        .strip_prefix("a:")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(-1)
}

/// Focus target for a navigation toggle: the compact back button or the rail's toggle.
pub fn focus_navigation_toggle(compact: bool) -> &'static str {
    if compact { "back" } else { "railToggle" }
}

/// Focus target after a workspace/navigation change.
pub fn focus_destination(
    compact: bool,
    navigation_open: bool,
    docked: bool,
    sidebar_expanded: bool,
) -> &'static str {
    if compact && !navigation_open {
        "back"
    } else if navigation_open || (docked && sidebar_expanded) {
        "navigationPanel"
    } else {
        "railCurrent"
    }
}

/// What `toggleNavigation` does from the current layout.
pub fn toggle_navigation_plan(
    active_page: bool,
    embedded: bool,
    docked: bool,
    navigation_open: bool,
    sidebar_expanded: bool,
) -> String {
    let plan = if !active_page {
        json!({"action": "none"})
    } else if docked {
        let next = !sidebar_expanded;
        json!({
            "action": "dock",
            "sidebarExpanded": next,
            "applySidebar": !embedded,
            "expandRequested": next,
            "focusLater": "toggle",
        })
    } else if navigation_open {
        json!({"action": "close"})
    } else {
        json!({"action": "open"})
    };
    to_json(plan)
}

/// What `closeNavigation` does: whether it changes state and where focus goes.
pub fn close_navigation_plan(
    navigation_open: bool,
    active_page: bool,
    return_usable: bool,
) -> String {
    let plan = if !navigation_open {
        json!({"changed": false, "focus": "none", "clearReturn": false})
    } else if !active_page {
        json!({"changed": true, "focus": "none", "clearReturn": false})
    } else if return_usable {
        json!({"changed": true, "focus": "return", "clearReturn": true})
    } else {
        json!({"changed": true, "focus": "toggle", "clearReturn": true})
    };
    to_json(plan)
}

/// Where `restoreWorkspaceFocus` sends focus, and whether it clears the saved item.
pub fn workspace_focus_plan(
    active_page: bool,
    workspace_usable: bool,
    compact: bool,
    navigation_open: bool,
    docked: bool,
    sidebar_expanded: bool,
) -> String {
    let plan = if !active_page {
        json!({"focus": "none", "clear": false})
    } else if workspace_usable {
        json!({"focus": "workspace", "clear": true})
    } else {
        json!({
            "focus": focus_destination(compact, navigation_open, docked, sidebar_expanded),
            "clear": true,
        })
    };
    to_json(plan)
}

/// Whether `restoreAfterSettings` reopens the floating navigation.
pub fn restore_after_settings_reopen(settings_from_navigation: bool, docked: bool) -> bool {
    settings_from_navigation && !docked
}

/// Focus plan after the settings page closes and the later event-loop turn runs.
#[allow(clippy::too_many_arguments)]
pub fn after_settings_plan(
    active_page: bool,
    settings_footer_opener: bool,
    has_app_rail: bool,
    workspace_usable: bool,
    compact: bool,
    navigation_open: bool,
    docked: bool,
    sidebar_expanded: bool,
) -> String {
    let destination = focus_destination(compact, navigation_open, docked, sidebar_expanded);
    let plan = if !active_page {
        json!({"focus": "none", "clearWorkspace": false, "clearFooter": false})
    } else if settings_footer_opener {
        let target = if has_app_rail {
            "railSettings"
        } else {
            destination
        };
        json!({"focus": target, "clearWorkspace": true, "clearFooter": true})
    } else {
        let target = if workspace_usable {
            "workspace"
        } else {
            destination
        };
        json!({"focus": target, "clearWorkspace": true, "clearFooter": true})
    };
    to_json(plan)
}

/// What `prepareWorkspaceLeave` records before asking the draft store.
pub fn leave_prepare_plan(
    leave_approved: bool,
    destination: &str,
    navigation_open: bool,
    focus_object_name: &str,
) -> String {
    let capture = !leave_approved;
    let settings = capture && destination == "settings";
    to_json(json!({
        "captureFocus": capture,
        "settingsFromNavigation": settings && navigation_open,
        "settingsFooterOpener": settings && focus_object_name == "workspaceSettings",
    }))
}

/// View change decision: whether the view changes and whether it animates.
pub fn change_view_plan(current_mode: &str, requested_mode: &str, immediate: bool) -> String {
    if current_mode == requested_mode {
        to_json(json!({"changed": false}))
    } else {
        to_json(json!({"changed": true, "animated": !immediate}))
    }
}

/// The first day of the data for a view mode and date (YYYY-MM-DD).
pub fn data_start(view_mode: &str, year: i32, month: i32, day: i32, first_day: i32) -> String {
    let date = if view_mode == "month" {
        week_start((year, month, 1), first_day)
    } else {
        week_start((year, month, day), first_day)
    };
    iso_date(date)
}

/// The date `step` ranges from the current date (YYYY-MM-DD).
pub fn step_date(view_mode: &str, year: i32, month: i32, day: i32, step: i32) -> String {
    let date = (year, month, day);
    let target = match view_mode {
        "month" => add_months_clamped(date, step),
        "day" => add_days(date, step),
        _ => add_days(date, step.saturating_mul(7)),
    };
    iso_date(target)
}

/// When Today scrolls the now line into view.
pub fn go_today_scroll_to_now(view_mode: &str) -> bool {
    view_mode != "month"
}

/// Whether Today scrolls now: same mode and week as the frame on the screen.
pub fn go_today_scroll_now(
    scroll_to_now: bool,
    view_mode: &str,
    today: &str,
    frame_mode: &str,
    frame_start: &str,
    first_day: i32,
) -> bool {
    if !scroll_to_now || frame_mode != view_mode {
        return false;
    }
    let (Some(today), Some(frame_start)) = (parse_date(today), parse_date(frame_start)) else {
        return false;
    };
    let week = week_start(today, first_day);
    day_number(week.0, week.1, week.2) == day_number(frame_start.0, frame_start.1, frame_start.2)
}

/// A committed frame asks for the now scroll when Today flagged it for this view.
pub fn commit_scrolls(scroll_to_now: bool, next_mode: &str, view_mode: &str) -> bool {
    scroll_to_now && next_mode != "month" && next_mode == view_mode
}

/// Plan for a sideways swipe or wheel day shift.
pub fn shift_days_plan(
    shown_mode: &str,
    frame_start: &str,
    frame_first: i32,
    view_date: &str,
    days: i32,
    settled: bool,
    first_day: i32,
) -> String {
    if shown_mode == "month" || days == 0 {
        return to_json(json!({"active": false}));
    }
    let (Some(frame_start), Some(view_date)) =
        (parse_date(frame_start), parse_date(view_date))
    else {
        return to_json(json!({"active": false}));
    };
    let first_day_shown = add_days(frame_start, frame_first.saturating_add(days));
    let new_view = if shown_mode == "day" {
        first_day_shown
    } else {
        add_days(view_date, days)
    };
    let requested = if shown_mode == "day" {
        week_start(first_day_shown, first_day)
    } else {
        first_day_shown
    };
    to_json(json!({
        "active": true,
        "viewDate": iso_date(new_view),
        "requestedStart": iso_date(requested),
        "kind": if settled { "adopt" } else { "shift" },
    }))
}

/// Plan for a month vertical shift of `weeks` row steps.
pub fn shift_weeks_plan(
    shown_mode: &str,
    frame_start: &str,
    requested_start: &str,
    view_date: &str,
    weeks: i32,
    kind: &str,
) -> String {
    if shown_mode != "month" || weeks == 0 {
        return to_json(json!({"active": false}));
    }
    let (Some(frame_start), Some(requested_start), Some(view_date)) = (
        parse_date(frame_start),
        parse_date(requested_start),
        parse_date(view_date),
    ) else {
        return to_json(json!({"active": false}));
    };
    let base = if kind == "adopt" {
        frame_start
    } else {
        requested_start
    };
    let requested = add_days(base, weeks.saturating_mul(7));
    let focus = add_days(requested, 17);
    let change_view = focus.0 != view_date.0 || focus.1 != view_date.1;
    let new_view = if change_view {
        (focus.0, focus.1, 1)
    } else {
        view_date
    };
    to_json(json!({
        "active": true,
        "requestedStart": iso_date(requested),
        "changeView": change_view,
        "viewDate": iso_date(new_view),
        "requestKind": kind,
    }))
}

/// The first day of the data for a view date.
pub fn day_column(date: &str, range_start: &str) -> i32 {
    let (Some(date), Some(range_start)) = (parse_date(date), parse_date(range_start)) else {
        return 0;
    };
    day_number(date.0, date.1, date.2) - day_number(range_start.0, range_start.1, range_start.2)
}

/// Week starts to sync for a range (one week, or six for the month view).
pub fn weeks_to_sync(start: &str, view_mode: &str) -> String {
    let Some(start) = parse_date(start) else {
        return "[]".into();
    };
    let count = if view_mode == "month" { 6 } else { 1 };
    let weeks: Vec<String> = (0..count)
        .map(|index| iso_date(add_days(start, index * 7)))
        .collect();
    to_json(Value::Array(
        weeks.into_iter().map(Value::String).collect(),
    ))
}

/// `openDay` chooses a date selection in day view, else changes the view.
pub fn open_day_action(view_mode: &str) -> &'static str {
    if view_mode == "day" { "select" } else { "change" }
}

fn in_scope(account: &Value, scope: &str) -> bool {
    scope.is_empty()
        || account_key(account) == scope
        || calendars_of(account)
            .iter()
            .any(|calendar| calendar_key(calendar) == scope)
}

fn indexes(values: Vec<usize>) -> String {
    to_json(Value::Array(
        values
            .into_iter()
            .map(|index| Value::Number((index as u64).into()))
            .collect(),
    ))
}

/// Indexes of the accounts in scope. The page maps them to its own account objects so object
/// identity stays stable across derived lists.
pub fn scoped_accounts(accounts_json: &str, scope: &str) -> String {
    let accounts = parse_json(accounts_json);
    indexes(
        accounts_of(&accounts)
            .iter()
            .enumerate()
            .filter(|(_, account)| in_scope(account, scope))
            .map(|(index, _)| index)
            .collect(),
    )
}

pub fn sync_accounts(accounts_json: &str, scope: &str) -> String {
    let accounts = parse_json(accounts_json);
    let keys: Vec<Value> = accounts_of(&accounts)
        .iter()
        .filter(|account| in_scope(account, scope) && is_connected(account))
        .map(|account| Value::String(account_key(account).to_owned()))
        .collect();
    to_json(Value::Array(keys))
}

pub fn connect_accounts(accounts_json: &str, scope: &str) -> String {
    let accounts = parse_json(accounts_json);
    indexes(
        accounts_of(&accounts)
            .iter()
            .enumerate()
            .filter(|(_, account)| {
                in_scope(account, scope) && can_turn_on(account) && !is_connected(account)
            })
            .map(|(index, _)| index)
            .collect(),
    )
}

pub fn calendarless(accounts_json: &str, scope: &str) -> String {
    let accounts = parse_json(accounts_json);
    let mut names: Vec<String> = Vec::new();
    for account in accounts_of(&accounts).iter().filter(|a| in_scope(a, scope)) {
        if !bool_of(account, "calendarless") || account_has_calendars(account) {
            continue;
        }
        let name = ["provider", "service", "name"]
            .iter()
            .filter_map(|key| account.get(*key).and_then(Value::as_str))
            .find(|value| !value.is_empty())
            .unwrap_or("");
        if !name.is_empty() && !names.iter().any(|existing| existing == name) {
            names.push(name.to_owned());
        }
    }
    to_json(Value::Array(
        names.into_iter().map(Value::String).collect(),
    ))
}

/// Index of the scoped account that has no calendar and cannot turn one on, or -1.
pub fn calendarless_scope(accounts_json: &str, scope: &str) -> i32 {
    let accounts = parse_json(accounts_json);
    if !scope.starts_with("a:") {
        return -1;
    }
    let list = accounts_of(&accounts);
    let Some(index) = list
        .iter()
        .position(|account| account_key(account) == scope)
    else {
        return -1;
    };
    let account = &list[index];
    if !account_is_shown(account) && list.iter().any(account_is_shown) {
        index as i32
    } else {
        -1
    }
}

pub fn off_accounts(accounts_json: &str, connecting_key: &str) -> String {
    let accounts = parse_json(accounts_json);
    indexes(
        accounts_of(&accounts)
            .iter()
            .enumerate()
            .filter(|(_, account)| {
                (!is_connected(account) && !account_has_calendars(account) && can_turn_on(account))
                    || account_key(account) == connecting_key
            })
            .map(|(index, _)| index)
            .collect(),
    )
}

pub fn calendar_accounts(accounts_json: &str, connecting_key: &str) -> String {
    let accounts = parse_json(accounts_json);
    indexes(
        accounts_of(&accounts)
            .iter()
            .enumerate()
            .filter(|(_, account)| {
                (is_connected(account) || account_has_calendars(account))
                    && account_key(account) != connecting_key
            })
            .map(|(index, _)| index)
            .collect(),
    )
}

pub fn sidebar_accounts(accounts_json: &str, connecting_key: &str) -> String {
    let mut list = array_of(&parse_json(&calendar_accounts(accounts_json, connecting_key))).to_vec();
    list.extend_from_slice(array_of(&parse_json(&off_accounts(accounts_json, connecting_key))));
    to_json(Value::Array(list))
}

pub fn calendars_available(accounts_json: &str, scope: &str) -> bool {
    let accounts = parse_json(accounts_json);
    accounts_of(&accounts).iter().any(|account| {
        account_has_calendars(account)
            && (!scope.starts_with("a:") || account_key(account) == scope)
    })
}

pub fn writable_calendars(accounts_json: &str, scope: &str) -> String {
    let accounts = parse_json(accounts_json);
    to_json(Value::Array(writable_choices(accounts_of(&accounts), scope)))
}

pub fn default_calendar_index(choices_json: &str, scope: &str) -> i32 {
    let choices = parse_json(choices_json);
    let list = array_of(&choices);
    let find = |predicate: &dyn Fn(&Value) -> bool| list.iter().position(predicate);
    let index = find(&|choice| text_of(choice, "value") == scope)
        .or_else(|| {
            find(&|choice| {
                text_of(choice, "accountKey") == scope && bool_of(choice, "primary")
            })
        })
        .or_else(|| find(&|choice| text_of(choice, "accountKey") == scope))
        .or_else(|| find(&|choice| bool_of(choice, "primary")))
        .or_else(|| (!list.is_empty()).then_some(0));
    index.map_or(-1, |index| index as i32)
}

pub fn scope_name(accounts_json: &str, scope: &str) -> String {
    let accounts = parse_json(accounts_json);
    for account in accounts_of(&accounts) {
        if account_key(account) == scope {
            return text_of(account, "name").to_owned();
        }
        if let Some(calendar) = calendars_of(account)
            .iter()
            .find(|calendar| calendar_key(calendar) == scope)
        {
            return format!(
                "{} · {}",
                text_of(calendar, "name"),
                text_of(account, "name")
            );
        }
    }
    String::new()
}

pub fn account_of(accounts_json: &str, key: &str) -> i32 {
    let accounts = parse_json(accounts_json);
    account_of_value(accounts_of(&accounts), key)
}

pub fn choose_scope_plan(
    accounts_json: &str,
    key: &str,
    current_scope: &str,
    open_groups_json: &str,
    account_scope: f64,
) -> String {
    let accounts = parse_json(accounts_json);
    let account_list = accounts_of(&accounts);
    let open_groups = string_list(&parse_json(open_groups_json));
    let owner = account_list
        .iter()
        .find(|account| calendars_of(account).iter().any(|c| calendar_key(c) == key));
    let owner_key = owner.map(account_key).unwrap_or("");
    let account = account_of_value(account_list, key);
    to_json(json!({
        "changed": current_scope != key,
        "ownerKey": owner_key,
        "addGroup": !owner_key.is_empty() && !open_groups.iter().any(|key| key == owner_key),
        "account": account,
        "notifyAccount": f64::from(account) != account_scope,
    }))
}

pub fn account_scope_plan(accounts_json: &str, scope: &str, account_scope: f64) -> String {
    let accounts = parse_json(accounts_json);
    let account = account_of_value(accounts_of(&accounts), scope);
    if f64::from(account) == account_scope {
        return to_json(json!({"changed": false, "scope": scope}));
    }
    let next = if account_scope < 0.0 {
        String::new()
    } else {
        format!("a:{}", account_scope.trunc() as i64)
    };
    to_json(json!({"changed": true, "scope": next}))
}

pub fn show_only(accounts_json: &str, hidden_json: &str, key: &str) -> String {
    let accounts = parse_json(accounts_json);
    let hidden = string_list(&parse_json(hidden_json));
    let others: Vec<String> = accounts_of(&accounts)
        .iter()
        .find(|account| calendars_of(account).iter().any(|c| calendar_key(c) == key))
        .map(|account| {
            calendars_of(account)
                .iter()
                .map(calendar_key)
                .filter(|calendar| *calendar != key)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let alone = !hidden.iter().any(|calendar| calendar == key)
        && others.iter().all(|other| hidden.iter().any(|calendar| calendar == other));
    let next: Vec<String> = if alone {
        hidden
            .into_iter()
            .filter(|calendar| !others.iter().any(|other| other == calendar))
            .collect()
    } else {
        let mut list: Vec<String> = hidden
            .into_iter()
            .filter(|calendar| calendar != key && !others.iter().any(|other| other == calendar))
            .collect();
        list.extend(others);
        list
    };
    to_json(Value::Array(
        next.into_iter().map(Value::String).collect(),
    ))
}

pub fn toggle_calendar(hidden_json: &str, key: &str) -> String {
    let hidden = string_list(&parse_json(hidden_json));
    let next: Vec<String> = if hidden.iter().any(|calendar| calendar == key) {
        hidden.into_iter().filter(|calendar| calendar != key).collect()
    } else {
        let mut list = hidden;
        list.push(key.to_owned());
        list
    };
    to_json(Value::Array(
        next.into_iter().map(Value::String).collect(),
    ))
}

/// Whether the scope vanished from the week's accounts.
pub fn scope_missing(accounts_json: &str, scope: &str, week_start_date: &str) -> bool {
    if scope.is_empty() || week_start_date.is_empty() {
        return false;
    }
    let accounts = parse_json(accounts_json);
    !accounts_of(&accounts)
        .iter()
        .any(|account| scope_matches_account_or_calendar(account, scope))
}

/// Scoped accounts whose mail came back online while their calendar still shows offline.
pub fn reconnected_accounts(
    accounts_json: &str,
    scope: &str,
    states_json: &str,
    previous_offline_json: &str,
    offline_json: &str,
) -> String {
    let accounts = parse_json(accounts_json);
    let states = parse_json(states_json);
    let previous = string_list(&parse_json(previous_offline_json));
    let offline = string_list(&parse_json(offline_json));
    let keys: Vec<Value> = accounts_of(&accounts)
        .iter()
        .filter(|account| in_scope(account, scope))
        .filter(|account| {
            let key = account_key(account);
            let address = text_of(account, "address");
            states
                .get(key)
                .and_then(|state| state.get("state"))
                .and_then(Value::as_str)
                == Some("offline")
                && previous.iter().any(|item| item == address)
                && !offline.iter().any(|item| item == address)
        })
        .map(|account| Value::String(account_key(account).to_owned()))
        .collect();
    to_json(Value::Array(keys))
}

/// Event counts for the sidebar mini month (42 days for the month, else 7).
pub fn busy_days(events_json: &str, length: usize) -> String {
    let events = parse_json(events_json);
    let mut counts = vec![0_i64; length];
    for event in array_of(&events) {
        let day = event.get("day").and_then(Value::as_i64).unwrap_or(0);
        let all_day = bool_of(event, "allDay");
        let span = if all_day {
            event.get("span").and_then(Value::as_i64).unwrap_or(1)
        } else {
            1
        };
        let end = (day.saturating_add(span)).min(length as i64);
        for column in day..end {
            if column >= 0 && (column as usize) < counts.len() {
                counts[column as usize] += 1;
            }
        }
    }
    to_json(json!(counts))
}

/// Normalized search text (trimmed, lowercase).
pub fn search_text(text: &str) -> String {
    text.trim().to_lowercase()
}

/// Whether an event matches the search across title, location and calendar name.
pub fn matches(search: &str, title: &str, location: &str, calendar: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    let search = search.to_lowercase();
    format!("{title} {location} {calendar}")
        .to_lowercase()
        .contains(&search)
}

/// Quick create draft snapshot from the create form.
pub fn draft_create(
    calendar_key: &str,
    year: i32,
    month: i32,
    day: i32,
    first: i64,
    last: i64,
    fields_json: &str,
) -> String {
    let fields = parse_json(fields_json);
    to_json(json!({
        "version": 1,
        "kind": "create",
        "calendarKey": calendar_key,
        "day": iso_date((year, month, day)),
        "first": first,
        "last": last,
        "fields": fields,
    }))
}

/// Edit draft snapshot from the event editor form.
pub fn draft_edit(calendar_key: &str, fields_json: &str) -> String {
    let fields = parse_json(fields_json);
    to_json(json!({
        "version": 1,
        "kind": "edit",
        "calendarKey": calendar_key,
        "fields": fields,
    }))
}

/// What `createOnDate` does: create on the date, resume a kept draft, or ignore the press.
#[allow(clippy::too_many_arguments)]
pub fn create_on_date_plan(
    active_page: bool,
    has_default_calendar: bool,
    creating: bool,
    editing: bool,
    draft_available: bool,
    has_retained: bool,
    date: &str,
    range_start: &str,
    minute: f64,
    anchor_present: bool,
    shown_mode: &str,
    first_visible_day: i32,
    day_count: i32,
    has_front: bool,
) -> String {
    if !active_page || !has_default_calendar || creating || editing || !draft_available {
        return to_json(json!({"action": "none"}));
    }
    if has_retained {
        return to_json(json!({"action": "resume"}));
    }
    let (Some(date), Some(range_start)) = (parse_date(date), parse_date(range_start)) else {
        return to_json(json!({"action": "none"}));
    };
    let column = day_number(date.0, date.1, date.2)
        - day_number(range_start.0, range_start.1, range_start.2);
    let first = ((minute / 15.0).floor() * 15.0).clamp(0.0, 1425.0) as i64;
    let last = (first + 60).min(1440);
    let slot_anchor = !anchor_present
        && shown_mode != "month"
        && has_front
        && column >= first_visible_day
        && column < first_visible_day.saturating_add(day_count);
    to_json(json!({
        "action": "open",
        "column": column,
        "first": first,
        "last": last,
        "slotAnchor": slot_anchor,
    }))
}

/// Guard order for opening the quick create card.
pub fn open_quick_create_action(
    draft_available: bool,
    has_default_calendar: bool,
    has_retained: bool,
) -> &'static str {
    if !draft_available || !has_default_calendar {
        "none"
    } else if has_retained {
        "resume"
    } else {
        "open"
    }
}

/// What `resumeDraft` does with the retained draft.
pub fn resume_draft_plan(
    draft_json: &str,
    active_page: bool,
    suspending: bool,
    draft_available: bool,
    scope: &str,
    accounts_json: &str,
) -> String {
    let draft = parse_json(draft_json);
    if !draft.is_object() || !active_page || suspending || !draft_available {
        return to_json(json!({"action": "ignore"}));
    }
    let key = text_of(&draft, "calendarKey");
    let accounts = parse_json(accounts_json);
    let accounts = accounts_of(&accounts);
    let exists = accounts.iter().any(|account| {
        calendars_of(account)
            .iter()
            .any(|calendar| calendar_key(calendar) == key && is_writable(calendar))
    });
    if !exists {
        return to_json(json!({"action": "unavailable"}));
    }
    let kind = text_of(&draft, "kind");
    if kind == "create" {
        let Some(day) = draft.get("day").and_then(Value::as_str) else {
            return to_json(json!({"action": "ignore"}));
        };
        if parse_date(day).is_none() {
            return to_json(json!({"action": "ignore"}));
        }
        let first = draft
            .get("first")
            .and_then(Value::as_i64)
            .or_else(|| {
                draft
                    .get("first")
                    .and_then(Value::as_f64)
                    .map(|value| value as i64)
            })
            .unwrap_or(0);
        let last = draft
            .get("last")
            .and_then(Value::as_i64)
            .or_else(|| {
                draft
                    .get("last")
                    .and_then(Value::as_f64)
                    .map(|value| value as i64)
            })
            .unwrap_or(0);
        to_json(json!({
            "action": "create",
            "calendarKey": key,
            "chooseScope": !calendar_writable_in_scope(accounts, scope, key),
            "day": day,
            "first": first,
            "last": last,
        }))
    } else {
        let selected = draft
            .get("fields")
            .and_then(|fields| fields.get("occurrence"))
            .and_then(|occurrence| occurrence.get("key"))
            .and_then(Value::as_str)
            .unwrap_or("");
        to_json(json!({
            "action": "edit",
            "selectedKey": selected,
        }))
    }
}

/// Whether the details card may open.
pub fn can_show_details(event_present: bool, editing: bool, creating: bool) -> bool {
    event_present && !editing && !creating
}

/// Whether the event menu may open.
pub fn can_show_menu(creating: bool, editing: bool, action_panel_visible: bool) -> bool {
    !(creating || editing || action_panel_visible)
}

fn join_url_ok(url: &str) -> bool {
    url.get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
        && url.len() > 8
        && !url[8..].chars().any(char::is_whitespace)
}

/// The actions an event offers, in menu order, without localized labels.
pub fn event_actions(occurrence_json: &str) -> String {
    let occurrence = parse_json(occurrence_json);
    if !occurrence.is_object() {
        return "[]".into();
    }
    let cancelled = bool_of(&occurrence, "cancelled");
    let editable = bool_of(&occurrence, "editable");
    let can_respond = bool_of(&occurrence, "canRespond");
    let can_remove = bool_of(&occurrence, "canRemove");
    let mut actions = vec![json!({"id": "open"})];
    if !cancelled && join_url_ok(text_of(&occurrence, "joinUrl")) {
        actions.push(json!({"id": "join"}));
        actions.push(json!({"id": "copy"}));
    }
    if editable {
        actions.push(json!({"id": "edit"}));
    }
    if can_respond && !cancelled {
        let response = text_of(&occurrence, "response");
        for (id, value) in [
            ("accepted", "yes"),
            ("tentative", "maybe"),
            ("declined", "no"),
        ] {
            actions.push(json!({"id": id, "current": response == value}));
        }
    }
    if (editable || can_remove) && !cancelled {
        actions.push(json!({"id": if editable { "delete" } else { "remove" }}));
    }
    to_json(Value::Array(actions))
}

/// Whether an event may be dragged to a new time: writable, not cancelled, no guests.
pub fn can_move(editable: bool, cancelled: bool, guests_json: &str) -> bool {
    if !editable || cancelled {
        return false;
    }
    let guests = parse_json(guests_json);
    !array_of(&guests).iter().any(|guest| {
        guest.get("status").and_then(Value::as_str) != Some("organizer")
    })
}

/// What `invokeEventAction` does for an event and action.
#[allow(clippy::too_many_arguments)]
pub fn invoke_action_plan(
    occurrence_json: &str,
    action: &str,
    creating: bool,
    editing: bool,
    action_panel_visible: bool,
    draft_available: bool,
    has_retained: bool,
    details_visible: bool,
) -> String {
    let occurrence = parse_json(occurrence_json);
    if !occurrence.is_object() || creating || editing || action_panel_visible {
        return to_json(json!({"effect": "none"}));
    }
    let cancelled = bool_of(&occurrence, "cancelled");
    let editable = bool_of(&occurrence, "editable");
    if action == "open" {
        return to_json(json!({"effect": "open"}));
    }
    if action == "copy" || action == "join" {
        if cancelled || !join_url_ok(text_of(&occurrence, "joinUrl")) {
            return to_json(json!({"effect": "none"}));
        }
        return to_json(json!({"effect": action}));
    }
    if cancelled {
        return to_json(json!({"effect": "none"}));
    }
    let allowed = match action {
        "remove" => bool_of(&occurrence, "canRemove"),
        "delete" | "edit" => editable,
        _ => bool_of(&occurrence, "canRespond"),
    };
    if !allowed {
        return to_json(json!({"effect": "none"}));
    }
    if action == "edit" && (!draft_available || has_retained) {
        return to_json(json!({
            "effect": "editBlocked",
            "closeDetails": details_visible,
            "resumeDraft": has_retained,
        }));
    }
    to_json(json!({
        "effect": if action == "edit" { "edit" } else { "panel" },
        "selectKey": true,
        "closeDetails": details_visible,
    }))
}

/// The conflict choice record for a "Keep mine" / "Use provider" click.
pub fn conflict_choice_record(event_json: &str, keep: bool) -> String {
    let event = parse_json(event_json);
    let Some(conflict) = event.get("conflict").filter(|value| value.is_object()) else {
        return String::new();
    };
    let title = conflict
        .get("title")
        .and_then(Value::as_str)
        .filter(|title| !title.is_empty())
        .or_else(|| event.get("title").and_then(Value::as_str))
        .unwrap_or("");
    to_json(json!({
        "keep": keep,
        "uid": text_of(conflict, "uid"),
        "calendar": text_of(conflict, "calendar"),
        "kind": text_of(conflict, "kind"),
        "title": title,
        "provider": text_of(conflict, "provider"),
        "key": text_of(&event, "key"),
    }))
}

/// The record for undoing "Use <Provider>'s".
pub fn undo_conflict_record(choice_json: &str) -> String {
    let mut choice = parse_json(choice_json);
    let Some(object) = choice.as_object_mut() else {
        return String::new();
    };
    object.insert("keep".into(), Value::Bool(true));
    object.insert("undo".into(), Value::Bool(true));
    to_json(choice)
}

/// What a conflict choice state does to the card and the toast.
pub fn conflict_choice_plan(choice_json: &str, state: &str, shown: bool) -> String {
    let choice = parse_json(choice_json);
    if !choice.is_object() {
        return to_json(json!({"present": false}));
    }
    let kind = text_of(&choice, "kind");
    let keep = bool_of(&choice, "keep");
    let mut plan = Map::new();
    plan.insert("present".into(), Value::Bool(true));
    plan.insert("clearChoosing".into(), Value::Bool(shown));
    plan.insert("cardRefused".into(), Value::Bool(false));
    plan.insert("deleteChoice".into(), Value::Bool(false));
    let toast = match state {
        "keeping" | "undone" => json!({
            "kind": if kind == "deleted" { "keepingDeleted" }
                else if kind == "deletedHere" { "keepingDeletedHere" }
                else { "keeping" },
            "icon": "",
            "tone": "",
            "action": "",
            "lifetime": 0,
        }),
        "keptOffline" => json!({
            "kind": "keptOffline",
            "icon": "wifi-off",
            "tone": "",
            "action": "",
            "lifetime": 0,
        }),
        "taken" => json!({
            "kind": if kind == "deleted" { "takenDeleted" } else { "taken" },
            "icon": "",
            "tone": "",
            "action": "undo",
            "lifetime": 6000,
        }),
        "failed" => {
            if keep && shown {
                plan.insert("cardRefused".into(), Value::Bool(true));
                plan.insert("deleteChoice".into(), Value::Bool(true));
                Value::Null
            } else {
                plan.insert("deleteChoice".into(), Value::Bool(true));
                if keep {
                    json!({
                        "kind": "keepFailed",
                        "icon": "",
                        "tone": "error",
                        "action": "show",
                        "lifetime": 0,
                    })
                } else {
                    json!({
                        "kind": "providerMessage",
                        "icon": "",
                        "tone": "error",
                        "action": "",
                        "lifetime": 0,
                    })
                }
            }
        }
        _ => {
            plan.insert("deleteChoice".into(), Value::Bool(true));
            Value::Null
        }
    };
    plan.insert("toast".into(), toast);
    to_json(Value::Object(plan))
}

/// Which of the freshly found conflicts show, for one toast.
pub fn announce_conflicts_plan(found_json: &str, events_json: &str) -> String {
    let found = parse_json(found_json);
    let events = parse_json(events_json);
    let mut shown: Vec<&Value> = Vec::new();
    for conflict in array_of(&found) {
        let calendar = text_of(conflict, "calendar");
        let uid = text_of(conflict, "uid");
        if let Some(event) = array_of(&events).iter().find(|event| {
            event
                .get("conflict")
                .is_some_and(|view| {
                    view.is_object()
                        && text_of(view, "calendar") == calendar
                        && text_of(view, "uid") == uid
                })
        }) {
            shown.push(event);
        }
    }
    if shown.is_empty() {
        return to_json(json!({"none": true}));
    }
    let first = shown[0];
    let conflict = first.get("conflict").cloned().unwrap_or(Value::Null);
    to_json(json!({
        "none": false,
        "count": shown.len(),
        "provider": text_of(&conflict, "provider"),
        "title": text_of(first, "title"),
        "key": text_of(first, "key"),
    }))
}

/// The update payload for dragging an event to new times.
pub fn move_event_payload(event_json: &str, start_ms: f64, end_ms: f64) -> String {
    let event = parse_json(event_json);
    let etag = event
        .get("etag")
        .and_then(Value::as_str)
        .unwrap_or("");
    let guests: Vec<Value> = array_of(event.get("guests").unwrap_or(&Value::Null))
        .iter()
        .filter_map(|guest| guest.get("email").and_then(Value::as_str))
        .filter(|email| !email.is_empty())
        .map(|email| Value::String(email.to_owned()))
        .collect();
    to_json(json!({
        "key": text_of(&event, "key"),
        "etag": etag,
        "title": text_of(&event, "title"),
        "addMeet": false,
        "guests": guests,
        "removedGuests": [],
        "startMs": start_ms as i64,
        "endMs": end_ms as i64,
    }))
}

/// How an event write answer decides the reload kind and any refused-drop toast.
pub fn event_created_plan(
    stored_kind: &str,
    panel_matches: bool,
    panel_deleting: bool,
    panel_removing: bool,
    error: &str,
    has_settle_key: bool,
) -> String {
    let kind = if stored_kind.is_empty() {
        if panel_matches && (panel_deleting || panel_removing) {
            "delete"
        } else {
            "move"
        }
    } else {
        stored_kind
    };
    let failed = !error.is_empty();
    to_json(json!({
        "kind": kind,
        "reloadKind": if failed { "" } else { kind },
        "errorMove": failed && kind == "move" && has_settle_key,
    }))
}

/// The queued change's reload kind, "refresh" when the write stored none.
pub fn write_kind_or_refresh(kind: &str) -> String {
    if kind.is_empty() {
        "refresh".into()
    } else {
        kind.to_owned()
    }
}

/// What `openBooking` does: open settings, ignore, or show the bookings list.
pub fn open_booking_plan(
    view: &str,
    active_page: bool,
    embedded: bool,
    details_visible: bool,
) -> String {
    if view != "bookings" {
        return to_json(json!({"action": "settings"}));
    }
    if !active_page && !embedded {
        return to_json(json!({"action": "none"}));
    }
    to_json(json!({
        "action": "bookings",
        "dismissDraft": true,
        "closeDetails": details_visible,
        "closeNavigation": true,
        "focusLater": true,
    }))
}

/// Zoom level of a view and hour zoom: month 0, week 1, day 2 plus hour steps.
pub fn zoom_level(view_mode: &str, hour_zoom: f64) -> i32 {
    match view_mode {
        "month" => 0,
        "week" => 1,
        _ => 2 + hour_zoom.round() as i32,
    }
}

/// Zoom limits for a pinch begin.
pub fn zoom_limits(view_mode: &str, hour_zoom: f64, max_hour_zoom: i32) -> String {
    let level = zoom_level(view_mode, hour_zoom);
    to_json(json!({
        "level": level,
        "canIn": level < 2 + max_hour_zoom,
        "canOut": level > 0,
    }))
}

/// Applying `n` zoom steps: change hour zoom, or change the view around a date.
pub fn zoom_apply_plan(
    view_mode: &str,
    hour_zoom: f64,
    max_hour_zoom: i32,
    n: f64,
    has_date: bool,
) -> String {
    let from = zoom_level(view_mode, hour_zoom);
    let target = (f64::from(from) + n).clamp(0.0, f64::from(2 + max_hour_zoom));
    let to = target.round() as i32;
    if to == from {
        return to_json(json!({"action": "none"}));
    }
    if from >= 2 && to >= 2 {
        return to_json(json!({"action": "hours", "hourDelta": to - from}));
    }
    let view = match to {
        value if value <= 0 => "month",
        1 => "week",
        _ => "day",
    };
    to_json(json!({
        "action": "view",
        "viewMode": view,
        "hourZoom": (to - 2).max(0),
        "setDate": to > from && has_date,
    }))
}

/// Zoom steps after a pinch releases.
pub fn zoom_release_steps(steps: f64, commit: f64) -> f64 {
    let sign = if steps > 0.0 {
        1.0
    } else if steps < 0.0 {
        -1.0
    } else {
        0.0
    };
    sign * (steps.abs() + 1.0 - commit).floor()
}

/// Whether an auto-repeating key arrives within the repeat window of the previous press.
pub fn is_repeated(
    last_name: &str,
    last_at: f64,
    now: f64,
    rate: f64,
    name: &str,
) -> bool {
    let effective = if rate > 0.0 && rate.is_finite() {
        rate
    } else {
        30.0
    };
    let denominator = effective.max(1.0);
    let interval = 1000.0 / denominator;
    let threshold = 60.0_f64.max(interval * 1.6);
    last_name == name && now - last_at < threshold
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNTS: &str = r#"[
        {"key":"a:1","name":"Work","address":"work@example.com","tone":1,"connected":true,"google":true,
         "calendars":[{"key":"c:1","name":"Work","shade":1,"writable":true,"primary":true},
                      {"key":"c:2","name":"Team","shade":2,"writable":false,"primary":false}]},
        {"key":"a:2","name":"Home","address":"home@example.com","tone":2,"connected":false,"caldav":true,
         "calendars":[]},
        {"key":"a:3","name":"Proton","tone":3,"connected":false,"calendarless":true,"service":"Proton",
         "calendars":[]},
        {"key":"a:4","name":"Office","tone":4,"connected":false,"google":true,
         "calendars":[{"key":"c:4","name":"Meetings","shade":1,"writable":true,"primary":false}]}
    ]"#;

    fn parsed(json: &str) -> Value {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn step_date_clamps_the_month_day_and_crosses_years() {
        assert_eq!(step_date("month", 2026, 1, 31, 1), "2026-02-28");
        assert_eq!(step_date("month", 2024, 1, 31, 1), "2024-02-29");
        assert_eq!(step_date("month", 2025, 12, 31, 1), "2026-01-31");
        assert_eq!(step_date("month", 2026, 3, 31, -1), "2026-02-28");
        assert_eq!(step_date("week", 2026, 12, 28, 1), "2027-01-04");
        assert_eq!(step_date("day", 2026, 12, 31, 1), "2027-01-01");
    }

    #[test]
    fn data_start_uses_the_month_first_or_week_start() {
        assert_eq!(data_start("week", 2026, 11, 12, 1), "2026-11-09");
        assert_eq!(data_start("month", 2026, 11, 12, 1), "2026-10-26");
        assert_eq!(data_start("day", 2026, 11, 12, 0), "2026-11-08");
    }

    #[test]
    fn shift_days_plans_day_and_week_views() {
        let day = parsed(&shift_days_plan(
            "day", "2026-11-09", 3, "2026-11-12", -1, false, 1,
        ));
        assert_eq!(day["active"], true);
        assert_eq!(day["viewDate"], "2026-11-11");
        assert_eq!(day["requestedStart"], "2026-11-09");
        assert_eq!(day["kind"], "shift");

        let week = parsed(&shift_days_plan(
            "week", "2026-11-09", 0, "2026-11-12", 7, true, 1,
        ));
        assert_eq!(week["viewDate"], "2026-11-19");
        assert_eq!(week["requestedStart"], "2026-11-16");
        assert_eq!(week["kind"], "adopt");
        assert_eq!(parsed(&shift_days_plan("month", "2026-11-01", 0, "2026-11-12", 1, false, 1))["active"], false);
    }

    #[test]
    fn shift_weeks_moves_the_month_only_when_the_focus_month_changes() {
        let same = parsed(&shift_weeks_plan(
            "month", "2026-10-26", "2026-10-26", "2026-11-12", 1, "notch",
        ));
        assert_eq!(same["active"], true);
        assert_eq!(same["requestedStart"], "2026-11-02");
        assert_eq!(same["changeView"], false);
        assert_eq!(same["requestKind"], "notch");

        let next = parsed(&shift_weeks_plan(
            "month", "2026-10-26", "2026-10-26", "2026-11-12", 4, "adopt",
        ));
        assert_eq!(next["requestedStart"], "2026-11-23");
        assert_eq!(next["changeView"], true);
        assert_eq!(next["viewDate"], "2026-12-01");
    }

    #[test]
    fn navigation_focus_targets_follow_the_layout() {
        assert_eq!(focus_navigation_toggle(true), "back");
        assert_eq!(focus_navigation_toggle(false), "railToggle");
        assert_eq!(focus_destination(true, false, false, true), "back");
        assert_eq!(focus_destination(true, true, false, true), "navigationPanel");
        assert_eq!(focus_destination(false, false, true, true), "navigationPanel");
        assert_eq!(focus_destination(false, false, false, true), "railCurrent");
        assert_eq!(focus_destination(false, true, false, false), "navigationPanel");
    }

    #[test]
    fn toggle_navigation_plans_dock_close_open_and_inactive() {
        let dock = parsed(&toggle_navigation_plan(true, false, true, false, true));
        assert_eq!(dock["action"], "dock");
        assert_eq!(dock["sidebarExpanded"], false);
        assert_eq!(dock["applySidebar"], true);
        assert_eq!(dock["expandRequested"], false);
        let embedded = parsed(&toggle_navigation_plan(true, true, true, false, false));
        assert_eq!(embedded["applySidebar"], false);
        assert_eq!(embedded["sidebarExpanded"], true);
        assert_eq!(parsed(&toggle_navigation_plan(true, true, false, true, true))["action"], "close");
        assert_eq!(parsed(&toggle_navigation_plan(true, true, false, false, true))["action"], "open");
        assert_eq!(parsed(&toggle_navigation_plan(false, true, false, false, true))["action"], "none");
    }

    #[test]
    fn close_and_restore_workspace_focus_plans() {
        let unchanged = parsed(&close_navigation_plan(false, true, true));
        assert_eq!(unchanged["changed"], false);
        let inactive = parsed(&close_navigation_plan(true, false, true));
        assert_eq!(inactive["changed"], true);
        assert_eq!(inactive["focus"], "none");
        assert_eq!(inactive["clearReturn"], false);
        assert_eq!(parsed(&close_navigation_plan(true, true, true))["focus"], "return");
        assert_eq!(parsed(&close_navigation_plan(true, true, false))["focus"], "toggle");

        let workspace = parsed(&workspace_focus_plan(true, true, false, false, true, true));
        assert_eq!(workspace["focus"], "workspace");
        assert_eq!(workspace["clear"], true);
        let destination = parsed(&workspace_focus_plan(true, false, false, false, true, true));
        assert_eq!(destination["focus"], "navigationPanel");
        let inactive = parsed(&workspace_focus_plan(false, true, false, false, true, true));
        assert_eq!(inactive["focus"], "none");
        assert_eq!(inactive["clear"], false);
    }

    #[test]
    fn settings_restore_plans_footer_focus_and_reopen() {
        assert_eq!(restore_after_settings_reopen(true, false), true);
        assert_eq!(restore_after_settings_reopen(true, true), false);
        let footer = parsed(&after_settings_plan(true, true, true, true, false, false, true, true));
        assert_eq!(footer["focus"], "railSettings");
        assert_eq!(footer["clearWorkspace"], true);
        assert_eq!(footer["clearFooter"], true);
        let no_rail = parsed(&after_settings_plan(true, true, false, false, true, false, false, true));
        assert_eq!(no_rail["focus"], "back");
        let closed = parsed(&after_settings_plan(false, true, true, true, false, false, true, true));
        assert_eq!(closed["focus"], "none");
        assert_eq!(closed["clearFooter"], false);
        let workspace = parsed(&after_settings_plan(true, false, false, true, false, false, true, true));
        assert_eq!(workspace["focus"], "workspace");
    }

    #[test]
    fn leave_context_records_focus_and_settings_origin() {
        let first = parsed(&leave_prepare_plan(false, "settings", true, "workspaceSettings"));
        assert_eq!(first["captureFocus"], true);
        assert_eq!(first["settingsFromNavigation"], true);
        assert_eq!(first["settingsFooterOpener"], true);
        let mail = parsed(&leave_prepare_plan(false, "mail", true, "workspaceSettings"));
        assert_eq!(mail["settingsFromNavigation"], false);
        assert_eq!(mail["settingsFooterOpener"], false);
        let approved = parsed(&leave_prepare_plan(true, "settings", true, "workspaceSettings"));
        assert_eq!(approved["captureFocus"], false);
        assert_eq!(approved["settingsFooterOpener"], false);
    }

    #[test]
    fn change_view_and_open_day_plans() {
        assert_eq!(parsed(&change_view_plan("week", "week", false))["changed"], false);
        let animated = parsed(&change_view_plan("week", "month", false));
        assert_eq!(animated["changed"], true);
        assert_eq!(animated["animated"], true);
        assert_eq!(parsed(&change_view_plan("week", "month", true))["animated"], false);
        assert_eq!(open_day_action("day"), "select");
        assert_eq!(open_day_action("week"), "change");
        assert_eq!(open_day_action("month"), "change");
    }

    #[test]
    fn go_today_plans_scroll_for_the_week_on_screen() {
        assert_eq!(go_today_scroll_to_now("week"), true);
        assert_eq!(go_today_scroll_to_now("month"), false);
        assert_eq!(
            go_today_scroll_now(true, "week", "2026-11-12", "week", "2026-11-09", 1),
            true
        );
        assert_eq!(
            go_today_scroll_now(true, "day", "2026-11-12", "day", "2026-11-09", 1),
            true
        );
        assert_eq!(
            go_today_scroll_now(true, "day", "2026-11-12", "day", "2026-11-02", 1),
            false
        );
        assert_eq!(
            go_today_scroll_now(true, "week", "2026-11-12", "month", "2026-11-09", 1),
            false
        );
        assert_eq!(go_today_scroll_now(false, "week", "2026-11-12", "week", "2026-11-09", 1), false);
        assert_eq!(commit_scrolls(true, "week", "week"), true);
        assert_eq!(commit_scrolls(true, "month", "week"), false);
    }

    #[test]
    fn day_column_and_weeks_to_sync_are_pure_date_math() {
        assert_eq!(day_column("2026-11-12", "2026-11-09"), 3);
        assert_eq!(day_column("2026-11-08", "2026-11-09"), -1);
        let weeks = parsed(&weeks_to_sync("2026-11-09", "month"));
        assert_eq!(weeks.as_array().unwrap().len(), 6);
        assert_eq!(weeks[0], "2026-11-09");
        assert_eq!(weeks[5], "2026-12-14");
        assert_eq!(parsed(&weeks_to_sync("2026-11-09", "week"))[0], "2026-11-09");
    }

    #[test]
    fn derived_account_lists_filter_by_scope_and_connection() {
        let all = parsed(ACCOUNTS);
        let accounts = all.as_array().unwrap();
        let keys = |json: String| -> Vec<String> {
            parsed(&json)
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_u64)
                .map(|index| text_of(&accounts[index as usize], "key").to_owned())
                .collect()
        };
        assert_eq!(keys(scoped_accounts(ACCOUNTS, "c:1")), ["a:1"]);
        assert_eq!(keys(scoped_accounts(ACCOUNTS, "")), ["a:1", "a:2", "a:3", "a:4"]);
        assert_eq!(parsed(&sync_accounts(ACCOUNTS, ""))[0], "a:1");
        assert_eq!(keys(connect_accounts(ACCOUNTS, "")), ["a:2", "a:4"]);
        assert_eq!(parsed(&calendarless(ACCOUNTS, ""))[0], "Proton");
        assert_eq!(calendars_available(ACCOUNTS, ""), true);
        assert_eq!(calendars_available(ACCOUNTS, "a:2"), false);
        assert_eq!(calendars_available(ACCOUNTS, "a:3"), false);
        assert_eq!(calendars_available(ACCOUNTS, "a:1"), true);
    }

    #[test]
    fn calendarless_scope_finds_an_account_without_a_calendar_way() {
        assert_eq!(calendarless_scope(ACCOUNTS, "a:3"), 2);
        assert_eq!(calendarless_scope(ACCOUNTS, "a:2"), -1);
        assert_eq!(calendarless_scope(ACCOUNTS, ""), -1);
    }

    #[test]
    fn off_and_calendar_accounts_order_the_sidebar() {
        let all = parsed(ACCOUNTS);
        let accounts = all.as_array().unwrap();
        let keys = |value: &Value| -> Vec<String> {
            value
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_u64)
                .map(|index| text_of(&accounts[index as usize], "key").to_owned())
                .collect()
        };
        assert_eq!(keys(&parsed(&off_accounts(ACCOUNTS, ""))), ["a:2"]);
        assert_eq!(keys(&parsed(&calendar_accounts(ACCOUNTS, ""))), ["a:1", "a:4"]);
        assert_eq!(keys(&parsed(&calendar_accounts(ACCOUNTS, "a:4"))), ["a:1"]);
        assert_eq!(keys(&parsed(&sidebar_accounts(ACCOUNTS, "a:4"))), ["a:1", "a:2", "a:4"]);
    }

    #[test]
    fn writable_calendars_and_default_calendar_follow_scope() {
        let choices = parsed(&writable_calendars(ACCOUNTS, ""));
        assert_eq!(choices.as_array().unwrap().len(), 2);
        assert_eq!(choices[0]["value"], "c:1");
        assert_eq!(choices[0]["hint"], "");
        assert_eq!(choices[1]["value"], "c:4");
        assert_eq!(choices[1]["hint"], "Office");
        assert_eq!(choices[0]["color"], Value::Null);

        let scoped = parsed(&writable_calendars(ACCOUNTS, "a:1"));
        assert_eq!(scoped.as_array().unwrap().len(), 1);
        assert_eq!(scoped[0]["value"], "c:1");
        assert_eq!(default_calendar_index(&choices.to_string(), ""), 0);
        assert_eq!(default_calendar_index(&choices.to_string(), "c:4"), 1);
        assert_eq!(default_calendar_index(&choices.to_string(), "a:4"), 1);
        assert_eq!(default_calendar_index(&choices.to_string(), "a:99"), 0);
        assert_eq!(default_calendar_index("[]", ""), -1);
    }

    #[test]
    fn scope_name_and_account_of_resolve_accounts_and_calendars() {
        assert_eq!(scope_name(ACCOUNTS, "a:1"), "Work");
        assert_eq!(scope_name(ACCOUNTS, "c:4"), "Meetings · Office");
        assert_eq!(scope_name(ACCOUNTS, ""), "");
        assert_eq!(account_of(ACCOUNTS, ""), -1);
        assert_eq!(account_of(ACCOUNTS, "a:4"), 4);
        assert_eq!(account_of(ACCOUNTS, "c:4"), 4);
        assert_eq!(account_of(ACCOUNTS, "unknown"), -1);
    }

    #[test]
    fn scope_changes_plan_groups_and_account_notification() {
        let plan = parsed(&choose_scope_plan(ACCOUNTS, "c:4", "", "[]", -1.0));
        assert_eq!(plan["changed"], true);
        assert_eq!(plan["ownerKey"], "a:4");
        assert_eq!(plan["addGroup"], true);
        assert_eq!(plan["account"], 4);
        assert_eq!(plan["notifyAccount"], true);

        let unchanged = parsed(&choose_scope_plan(ACCOUNTS, "", "", "[]", -1.0));
        assert_eq!(unchanged["changed"], false);

        let open = parsed(&choose_scope_plan(ACCOUNTS, "c:1", "", "[\"a:1\"]", 1.0));
        assert_eq!(open["addGroup"], false);
        assert_eq!(open["notifyAccount"], false);

        let account = parsed(&account_scope_plan(ACCOUNTS, "c:1", 4.0));
        assert_eq!(account["changed"], true);
        assert_eq!(account["scope"], "a:4");
        assert_eq!(parsed(&account_scope_plan(ACCOUNTS, "a:1", 1.0))["changed"], false);
        assert_eq!(parsed(&account_scope_plan(ACCOUNTS, "a:1", -1.0))["scope"], "");
        assert_eq!(parsed(&account_scope_plan(ACCOUNTS, "c:1", 0.0))["scope"], "a:0");
    }

    #[test]
    fn show_only_and_toggle_calendar_update_hidden_lists() {
        let show = parsed(&show_only(ACCOUNTS, "[]", "c:1"));
        assert_eq!(show, json!(["c:2"]));
        let alone = parsed(&show_only(ACCOUNTS, "[\"c:2\"]", "c:1"));
        assert_eq!(alone, json!([]));
        assert_eq!(parsed(&toggle_calendar("[]", "c:2")), json!(["c:2"]));
        assert_eq!(parsed(&toggle_calendar("[\"c:2\"]", "c:2")), json!([]));
    }

    #[test]
    fn missing_scope_is_checked_against_week_accounts_and_start_date() {
        assert_eq!(scope_missing(ACCOUNTS, "c:1", "2026-11-09"), false);
        assert_eq!(scope_missing(ACCOUNTS, "c:9", "2026-11-09"), true);
        assert_eq!(scope_missing(ACCOUNTS, "", "2026-11-09"), false);
        assert_eq!(scope_missing(ACCOUNTS, "c:9", ""), false);
    }

    #[test]
    fn busy_days_count_event_days_and_all_day_spans() {
        let events = r#"[
            {"day":0,"span":1,"allDay":false},
            {"day":0,"span":3,"allDay":true},
            {"day":1,"span":1,"allDay":false}
        ]"#;
        assert_eq!(parsed(&busy_days(events, 7)), json!([2, 2, 1, 0, 0, 0, 0]));
        assert_eq!(parsed(&busy_days("[]", 42)).as_array().unwrap().len(), 42);
    }

    #[test]
    fn reconnected_accounts_refresh_only_those_that_were_offline() {
        let states = r#"{"a:1":{"state":"offline"},"a:2":{"state":"offline"}}"#;
        let keys = parsed(&reconnected_accounts(
            ACCOUNTS,
            "",
            states,
            r#"["work@example.com","home@example.com"]"#,
            r#"["home@example.com"]"#,
        ));
        assert_eq!(keys, json!(["a:1"]));
        let online = parsed(&reconnected_accounts(
            ACCOUNTS,
            "",
            r#"{"a:1":{"state":"synced"}}"#,
            r#"["work@example.com"]"#,
            "[]",
        ));
        assert_eq!(online, json!([]));
    }

    #[test]
    fn search_matches_title_location_and_calendar_case_insensitively() {
        assert_eq!(search_text("  Product Sync  "), "product sync");
        assert_eq!(matches("", "a", "b", "c"), true);
        assert_eq!(matches("sync", "Product Sync", "Room 1", "Work"), true);
        assert_eq!(matches("room", "Product Sync", "Room 1", "Work"), true);
        assert_eq!(matches("work", "Product Sync", "Room 1", "Work"), true);
        assert_eq!(matches("missing", "Product Sync", "Room 1", "Work"), false);
    }

    #[test]
    fn quick_create_drafts_build_the_versioned_shape() {
        let create = parsed(&draft_create("c:1", 2026, 11, 12, 540, 600, r#"{"title":"Plan"}"#));
        assert_eq!(create["version"], 1);
        assert_eq!(create["kind"], "create");
        assert_eq!(create["calendarKey"], "c:1");
        assert_eq!(create["day"], "2026-11-12");
        assert_eq!(create["first"], 540);
        assert_eq!(create["last"], 600);
        assert_eq!(create["fields"]["title"], "Plan");
        let edit = parsed(&draft_edit("c:2", r#"{"title":"Edit"}"#));
        assert_eq!(edit["kind"], "edit");
        assert_eq!(edit["calendarKey"], "c:2");
        assert_eq!(edit["fields"]["title"], "Edit");
        assert!(edit.get("day").is_none());
    }

    #[test]
    fn create_on_date_clamps_minutes_and_selects_the_slot_anchor() {
        let open = parsed(&create_on_date_plan(
            true, true, false, false, true, false,
            "2026-11-12", "2026-11-09", 547.0, false, "week", 0, 7, true,
        ));
        assert_eq!(open["action"], "open");
        assert_eq!(open["column"], 3);
        assert_eq!(open["first"], 540);
        assert_eq!(open["last"], 600);
        assert_eq!(open["slotAnchor"], true);

        let clamped = parsed(&create_on_date_plan(
            true, true, false, false, true, false,
            "2026-11-12", "2026-11-09", 1430.0, true, "week", 0, 7, true,
        ));
        assert_eq!(clamped["first"], 1425);
        assert_eq!(clamped["last"], 1440);
        assert_eq!(clamped["slotAnchor"], false);

        let month = parsed(&create_on_date_plan(
            true, true, false, false, true, false,
            "2026-11-12", "2026-11-09", 540.0, false, "month", 0, 7, true,
        ));
        assert_eq!(month["slotAnchor"], false);
        assert_eq!(parsed(&create_on_date_plan(true, true, false, false, true, true, "2026-11-12", "2026-11-09", 540.0, false, "week", 0, 7, true))["action"], "resume");
        assert_eq!(parsed(&create_on_date_plan(false, true, false, false, true, false, "2026-11-12", "2026-11-09", 540.0, false, "week", 0, 7, true))["action"], "none");
    }

    #[test]
    fn open_quick_create_uses_guard_order() {
        assert_eq!(open_quick_create_action(true, true, false), "open");
        assert_eq!(open_quick_create_action(true, true, true), "resume");
        assert_eq!(open_quick_create_action(false, true, true), "none");
        assert_eq!(open_quick_create_action(true, false, false), "none");
    }

    #[test]
    fn resume_draft_plan_handles_create_edit_unavailable_and_blocked() {
        let create = r#"{"version":1,"kind":"create","calendarKey":"c:4","day":"2026-11-12","first":540,"last":600,"fields":{"requestId":"r1"}}"#;
        let plan = parsed(&resume_draft_plan(create, true, false, true, "", ACCOUNTS));
        assert_eq!(plan["action"], "create");
        assert_eq!(plan["calendarKey"], "c:4");
        assert_eq!(plan["chooseScope"], false);
        assert_eq!(plan["day"], "2026-11-12");
        assert_eq!(plan["first"], 540);
        assert_eq!(plan["last"], 600);

        let scoped = parsed(&resume_draft_plan(create, true, false, true, "a:1", ACCOUNTS));
        assert_eq!(scoped["chooseScope"], true);

        let edit = r#"{"version":1,"kind":"edit","calendarKey":"c:1","fields":{"occurrence":{"key":"e:1"}}}"#;
        let plan = parsed(&resume_draft_plan(edit, true, false, true, "", ACCOUNTS));
        assert_eq!(plan["action"], "edit");
        assert_eq!(plan["selectedKey"], "e:1");

        let missing = r#"{"version":1,"kind":"create","calendarKey":"c:2","day":"2026-11-12","first":0,"last":60,"fields":{}}"#;
        assert_eq!(parsed(&resume_draft_plan(missing, true, false, true, "", ACCOUNTS))["action"], "unavailable");
        assert_eq!(parsed(&resume_draft_plan(create, false, false, true, "", ACCOUNTS))["action"], "ignore");
        assert_eq!(parsed(&resume_draft_plan(create, true, true, true, "", ACCOUNTS))["action"], "ignore");
        assert_eq!(parsed(&resume_draft_plan(create, true, false, false, "", ACCOUNTS))["action"], "ignore");
    }

    #[test]
    fn event_actions_follow_the_occurrence_flags() {
        let actions = parsed(&event_actions(r#"{
            "editable":true,"cancelled":false,"canRespond":true,"canRemove":true,
            "response":"yes","joinUrl":"https://meet.example/room"
        }"#));
        let ids: Vec<&str> = actions
            .as_array()
            .unwrap()
            .iter()
            .map(|action| text_of(action, "id"))
            .collect();
        assert_eq!(ids, ["open", "join", "copy", "edit", "accepted", "tentative", "declined", "delete"]);
        assert_eq!(actions[4]["current"], true);
        assert_eq!(actions[5]["current"], false);

        let guest = parsed(&event_actions(r#"{
            "editable":false,"cancelled":false,"canRespond":true,"canRemove":true,"response":"no"
        }"#));
        let ids: Vec<&str> = guest
            .as_array()
            .unwrap()
            .iter()
            .map(|action| text_of(action, "id"))
            .collect();
        assert_eq!(ids, ["open", "accepted", "tentative", "declined", "remove"]);
        assert_eq!(guest[4]["id"], "remove");

        let bad_url = parsed(&event_actions(r#"{"editable":false,"cancelled":false,"joinUrl":"http://x"}"#));
        assert_eq!(bad_url.as_array().unwrap().len(), 1);
        let cancelled = parsed(&event_actions(r#"{"editable":true,"cancelled":true,"canRespond":true,"canRemove":true,"joinUrl":"https://x.example/a"}"#));
        assert_eq!(cancelled.as_array().unwrap().len(), 2);
    }

    #[test]
    fn can_move_blocks_cancelled_read_only_and_guest_events() {
        assert_eq!(can_move(true, false, "[]"), true);
        assert_eq!(can_move(false, false, "[]"), false);
        assert_eq!(can_move(true, true, "[]"), false);
        assert_eq!(
            can_move(true, false, r#"[{"status":"organizer"}]"#),
            true
        );
        assert_eq!(can_move(true, false, r#"[{"status":"accepted"}]"#), false);
        assert_eq!(can_move(true, false, r#"[{"status":"organizer"},{"status":"no"}]"#), false);
    }

    #[test]
    fn invoke_action_plan_handles_each_branch() {
        let editable = r#"{"key":"e:1","editable":true,"canRespond":true,"canRemove":true,"joinUrl":"https://meet.example/a","response":"yes"}"#;
        assert_eq!(parsed(&invoke_action_plan(editable, "open", false, false, false, true, false, false))["effect"], "open");
        assert_eq!(parsed(&invoke_action_plan(editable, "copy", false, false, false, true, false, false))["effect"], "copy");
        assert_eq!(parsed(&invoke_action_plan(editable, "join", false, false, false, true, false, false))["effect"], "join");
        let edit = parsed(&invoke_action_plan(editable, "edit", false, false, false, true, false, true));
        assert_eq!(edit["effect"], "edit");
        assert_eq!(edit["selectKey"], true);
        assert_eq!(edit["closeDetails"], true);
        let blocked = parsed(&invoke_action_plan(editable, "edit", false, false, false, true, true, true));
        assert_eq!(blocked["effect"], "editBlocked");
        assert_eq!(blocked["resumeDraft"], true);
        assert_eq!(parsed(&invoke_action_plan(editable, "edit", false, false, false, false, false, false))["effect"], "editBlocked");
        assert_eq!(parsed(&invoke_action_plan(editable, "delete", false, false, false, true, false, false))["effect"], "panel");
        assert_eq!(parsed(&invoke_action_plan(editable, "accepted", false, false, false, true, false, false))["effect"], "panel");
        assert_eq!(parsed(&invoke_action_plan(editable, "remove", true, false, false, true, false, false))["effect"], "none");
        assert_eq!(parsed(&invoke_action_plan(editable, "remove", false, false, true, true, false, false))["effect"], "none");
        assert_eq!(parsed(&invoke_action_plan("", "open", false, false, false, true, false, false))["effect"], "none");

        let read_only = r#"{"editable":false,"canRespond":false,"canRemove":false}"#;
        assert_eq!(parsed(&invoke_action_plan(read_only, "delete", false, false, false, true, false, false))["effect"], "none");
        assert_eq!(parsed(&invoke_action_plan(read_only, "accepted", false, false, false, true, false, false))["effect"], "none");

        let cancelled = r#"{"editable":true,"cancelled":true,"joinUrl":"https://x.example/a"}"#;
        assert_eq!(parsed(&invoke_action_plan(cancelled, "join", false, false, false, true, false, false))["effect"], "none");
        assert_eq!(parsed(&invoke_action_plan(cancelled, "edit", false, false, false, true, false, false))["effect"], "none");

        assert_eq!(can_show_details(false, false, false), false);
        assert_eq!(can_show_details(true, true, false), false);
        assert_eq!(can_show_details(true, false, false), true);
        assert_eq!(can_show_menu(false, false, false), true);
        assert_eq!(can_show_menu(false, true, false), false);
        assert_eq!(can_show_menu(false, false, true), false);
    }

    #[test]
    fn conflict_choice_plans_toast_kinds_and_card_refusal() {
        let event = r#"{
            "key":"e:1","title":"Fallback",
            "conflict":{"uid":"u1","calendar":"c:1","kind":"changed","title":"","provider":"Google"}
        }"#;
        let record = parsed(&conflict_choice_record(event, true));
        assert_eq!(record["keep"], true);
        assert_eq!(record["title"], "Fallback");
        assert_eq!(record["provider"], "Google");
        assert_eq!(conflict_choice_record("{}", true), "");

        let choice = record.to_string();
        let keeping = parsed(&conflict_choice_plan(&choice, "keeping", true));
        assert_eq!(keeping["clearChoosing"], true);
        assert_eq!(keeping["toast"]["kind"], "keeping");
        let deleted = parsed(&conflict_choice_plan(r#"{"keep":true,"kind":"deleted"}"#, "undone", false));
        assert_eq!(deleted["toast"]["kind"], "keepingDeleted");
        let here = parsed(&conflict_choice_plan(r#"{"keep":true,"kind":"deletedHere"}"#, "keeping", false));
        assert_eq!(here["toast"]["kind"], "keepingDeletedHere");
        let offline = parsed(&conflict_choice_plan(&choice, "keptOffline", false));
        assert_eq!(offline["toast"]["icon"], "wifi-off");
        let taken = parsed(&conflict_choice_plan(&choice, "taken", true));
        assert_eq!(taken["toast"]["kind"], "taken");
        assert_eq!(taken["toast"]["action"], "undo");
        assert_eq!(taken["toast"]["lifetime"], 6000);
        let failed = parsed(&conflict_choice_plan(&choice, "failed", true));
        assert_eq!(failed["cardRefused"], true);
        assert_eq!(failed["toast"], Value::Null);
        assert_eq!(failed["deleteChoice"], true);
        let failed_hidden = parsed(&conflict_choice_plan(&choice, "failed", false));
        assert_eq!(failed_hidden["toast"]["kind"], "keepFailed");
        assert_eq!(failed_hidden["toast"]["action"], "show");
        let provider_failed = parsed(&conflict_choice_plan(
            r#"{"keep":false,"kind":"changed"}"#,
            "failed",
            false,
        ));
        assert_eq!(provider_failed["toast"]["kind"], "providerMessage");
        assert_eq!(parsed(&conflict_choice_plan(&choice, "kept", false))["deleteChoice"], true);

        let undo = parsed(&undo_conflict_record(&choice));
        assert_eq!(undo["keep"], true);
        assert_eq!(undo["undo"], true);
        assert_eq!(parsed(&conflict_choice_plan("not json", "taken", false))["present"], false);
    }

    #[test]
    fn announce_conflicts_picks_the_shown_events() {
        let events = r#"[
            {"key":"e:1","title":"One","conflict":{"calendar":"c:1","uid":"u1","provider":"Google"}},
            {"key":"e:2","title":"Two","conflict":{"calendar":"c:1","uid":"u2","provider":"Google"}}
        ]"#;
        let plan = parsed(&announce_conflicts_plan(r#"[{"calendar":"c:1","uid":"u2"}]"#, events));
        assert_eq!(plan["count"], 1);
        assert_eq!(plan["title"], "Two");
        assert_eq!(plan["key"], "e:2");
        let none = parsed(&announce_conflicts_plan(r#"[{"calendar":"c:1","uid":"u9"}]"#, events));
        assert_eq!(none["none"], true);
        assert_eq!(parsed(&announce_conflicts_plan("[]", events))["none"], true);
    }

    #[test]
    fn move_payload_and_event_created_plans() {
        let payload = parsed(&move_event_payload(
            r#"{"key":"e:1","etag":"v1","title":"Move","guests":[{"email":"a@example.com"},{"email":""},{"email":"b@example.com"}]}"#,
            1_700_000_000_000.0,
            1_700_003_600_000.0,
        ));
        assert_eq!(payload["key"], "e:1");
        assert_eq!(payload["etag"], "v1");
        assert_eq!(payload["guests"], json!(["a@example.com", "b@example.com"]));
        assert_eq!(payload["removedGuests"], json!([]));
        assert_eq!(payload["addMeet"], false);
        assert_eq!(payload["startMs"], 1_700_000_000_000_i64);
        assert_eq!(payload["endMs"], 1_700_003_600_000_i64);

        let create = parsed(&event_created_plan("create", false, false, false, "", false));
        assert_eq!(create["kind"], "create");
        assert_eq!(create["reloadKind"], "create");
        let stayed = parsed(&event_created_plan("", false, true, false, "", false));
        assert_eq!(stayed["kind"], "move");
        let deleted = parsed(&event_created_plan("", true, false, true, "", false));
        assert_eq!(deleted["kind"], "delete");
        let failed_move = parsed(&event_created_plan("move", false, false, false, "Nope", true));
        assert_eq!(failed_move["reloadKind"], "");
        assert_eq!(failed_move["errorMove"], true);
        let failed_create = parsed(&event_created_plan("create", false, false, false, "Nope", true));
        assert_eq!(failed_create["errorMove"], false);
        assert_eq!(write_kind_or_refresh(""), "refresh");
        assert_eq!(write_kind_or_refresh("move"), "move");
    }

    #[test]
    fn open_booking_plan_chooses_settings_bookings_or_none() {
        assert_eq!(parsed(&open_booking_plan("setup", true, false, false))["action"], "settings");
        assert_eq!(parsed(&open_booking_plan("bookings", false, false, false))["action"], "none");
        let bookings = parsed(&open_booking_plan("bookings", false, true, true));
        assert_eq!(bookings["action"], "bookings");
        assert_eq!(bookings["dismissDraft"], true);
        assert_eq!(bookings["closeDetails"], true);
        assert_eq!(bookings["focusLater"], true);
    }

    #[test]
    fn zoom_levels_limits_steps_and_apply_plans() {
        assert_eq!(zoom_level("month", 0.0), 0);
        assert_eq!(zoom_level("week", 2.0), 1);
        assert_eq!(zoom_level("day", 1.0), 3);
        let limits = parsed(&zoom_limits("day", 1.0, 2));
        assert_eq!(limits["level"], 3);
        assert_eq!(limits["canIn"], true);
        assert_eq!(limits["canOut"], true);
        assert_eq!(parsed(&zoom_limits("month", 0.0, 2))["canOut"], false);
        let open_day = parsed(&zoom_apply_plan("week", 0.0, 2, 1.0, true));
        assert_eq!(open_day["viewMode"], "day");
        assert_eq!(open_day["hourZoom"], 0);
        assert_eq!(open_day["setDate"], true);
        let hours = parsed(&zoom_apply_plan("day", 1.0, 2, 1.0, false));
        assert_eq!(hours["action"], "hours");
        assert_eq!(hours["hourDelta"], 1);
        let out = parsed(&zoom_apply_plan("week", 0.0, 2, -1.0, true));
        assert_eq!(out["viewMode"], "month");
        assert_eq!(out["setDate"], false);
        assert_eq!(parsed(&zoom_apply_plan("week", 0.0, 2, 0.0, false))["action"], "none");
        assert_eq!(zoom_release_steps(1.0, 0.25), 1.0);
        assert_eq!(zoom_release_steps(0.2, 0.25), 0.0);
        assert_eq!(zoom_release_steps(-1.0, 0.25), -1.0);
    }

    #[test]
    fn repeat_window_matches_the_original_formula() {
        assert_eq!(is_repeated("a", 1000.0, 1030.0, 30.0, "a"), true);
        assert_eq!(is_repeated("a", 1000.0, 1200.0, 30.0, "a"), false);
        assert_eq!(is_repeated("a", 1000.0, 1030.0, 30.0, "b"), false);
        assert_eq!(is_repeated("a", 1000.0, 1061.0, 30.0, "a"), false);
        assert_eq!(is_repeated("a", 1000.0, 1060.0, 0.0, "a"), false);
        assert_eq!(is_repeated("a", 1000.0, 1059.0, 0.0, "a"), true);
    }
}
