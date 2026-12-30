//! The display order of connected Accounts, stored in `account.settings["sort_order"]`.
//!
//! Accounts with an explicit `sort_order` appear first in ascending order. Accounts without one
//! (upgraded stores or freshly added accounts before any reorder) keep the deterministic fallback
//! order `(tone, id)` after explicitly ordered accounts.

use std::collections::{HashMap, HashSet};

use mailbox_core::contract::model::{Account, AccountId};
use mailbox_core::contract::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SORT_ORDER: &str = "sort_order";

/// The explicit display position stored in `account.settings`, if any.
pub fn position(account: &Account) -> Option<u64> {
    account.settings.get(SORT_ORDER).and_then(Value::as_u64)
}

/// Returns `settings` with `sort_order` set to `position`.
pub fn with_position(settings: &Value, position: u64) -> Value {
    let mut settings = settings.clone();
    if !settings.is_object() {
        settings = json!({});
    }
    settings[SORT_ORDER] = json!(position);
    settings
}

/// Sorts accounts in place by custom `sort_order`, then deterministically by `(tone, id)`.
pub fn sort(accounts: &mut [Account]) {
    accounts.sort_by_key(|a| {
        let pos = position(a);
        (pos.is_none(), pos.unwrap_or(u64::MAX), a.tone, a.id)
    });
}

/// Next append position when at least one existing account already has an explicit `sort_order`.
/// Returns `None` when no custom order has been saved yet.
pub fn next_position<'a>(accounts: impl IntoIterator<Item = &'a Account>) -> Option<u64> {
    accounts
        .into_iter()
        .filter_map(position)
        .max()
        .map(|max| max.saturating_add(1))
}

/// Parses a JSON array of positive integer account IDs (`[1, 2, 3]`) from QML.
pub fn parse_ids(json: &str) -> Result<Vec<AccountId>> {
    let value: Value = serde_json::from_str(json)
        .map_err(|_| Error::Invalid("Account order is not valid.".into()))?;
    let Some(items) = value.as_array() else {
        return Err(Error::Invalid("Account order is not valid.".into()));
    };
    let mut ids = Vec::with_capacity(items.len());
    for item in items {
        let Some(raw) = item.as_i64().filter(|&id| id > 0) else {
            return Err(Error::Invalid("Account order is not valid.".into()));
        };
        ids.push(AccountId(raw));
    }
    Ok(ids)
}

/// Validates `order` against `current` and returns the updated accounts with dense `0..n`
/// `sort_order` values, or `Ok(None)` when `current` already matches `order` with dense positions.
pub fn reorder(current: &[Account], order: &[AccountId]) -> Result<Option<Vec<Account>>> {
    let mut seen = HashSet::with_capacity(order.len());
    for &id in order {
        if !seen.insert(id) {
            return Err(Error::Invalid(
                "Account order contains a duplicate account.".into(),
            ));
        }
    }
    let by_id: HashMap<AccountId, &Account> = current.iter().map(|a| (a.id, a)).collect();
    for &id in order {
        if !by_id.contains_key(&id) {
            return Err(Error::NotFound("This account is removed.".into()));
        }
    }
    if order.len() != current.len() {
        return Err(Error::Invalid(
            "Account order must include every account.".into(),
        ));
    }
    let already_dense = current
        .iter()
        .zip(order.iter())
        .enumerate()
        .all(|(idx, (account, &id))| account.id == id && position(account) == Some(idx as u64));
    if already_dense {
        return Ok(None);
    }
    let updated = order
        .iter()
        .enumerate()
        .map(|(idx, id)| {
            let account = by_id[id];
            Account {
                settings: with_position(&account.settings, idx as u64),
                ..account.clone()
            }
        })
        .collect();
    Ok(Some(updated))
}

/// One Settings account row's vertical geometry. QML supplies it because the rows are QML items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RowBox {
    pub y: f64,
    pub height: f64,
}

/// The drag, keyboard reorder and async save state of Settings › Accounts.
///
/// The field names match `AccountOrder.qml`'s public state so the bridge can pass the whole
/// state in one JSON object. QML keeps the row items, pointer handlers and focus calls; this owns
/// the decisions: boundaries, target index, drop edges, offsets, queueing and focus retry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DragState {
    pub from_index: i32,
    pub to_index: i32,
    pub offset_y: f64,
    pub row_height: f64,
    pub min_offset_y: f64,
    pub max_offset_y: f64,
    pub start_pointer_y: f64,
    pub pending_focus_id: i64,
    pub pending: bool,
    pub in_flight: bool,
    pub sent_ids: Option<Vec<i64>>,
    pub queued_ids: Option<Vec<i64>>,
}

impl Default for DragState {
    fn default() -> Self {
        Self {
            from_index: -1,
            to_index: -1,
            offset_y: 0.0,
            row_height: 0.0,
            min_offset_y: 0.0,
            max_offset_y: 0.0,
            start_pointer_y: 0.0,
            pending_focus_id: -1,
            pending: false,
            in_flight: false,
            sent_ids: None,
            queued_ids: None,
        }
    }
}

/// What a finished save reports to QML: a queued reorder to send, or the error toast text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedOutcome {
    pub send: Option<Vec<i64>>,
    pub save_failed: Option<String>,
}

impl DragState {
    pub fn active(&self) -> bool {
        self.from_index >= 0 && !self.pending
    }

    pub fn holding(&self) -> bool {
        self.from_index >= 0
    }

    /// Starts a drag at `index`. Rejected while pending/in-flight, with fewer than two rows, an
    /// invalid index, or no QML row item. `rows` are the live non-null row items; `row_y` and
    /// `row_height` are the dragged item's geometry.
    pub fn begin(
        &mut self,
        index: i32,
        rows: &[RowBox],
        has_row: bool,
        row_y: f64,
        row_height: f64,
        pointer_in_row_y: f64,
    ) -> bool {
        if self.pending
            || self.in_flight
            || rows.len() < 2
            || index < 0
            || index >= rows.len() as i32
            || !has_row
        {
            return false;
        }
        let first = rows[0];
        let last = rows[rows.len() - 1];
        self.pending = false;
        self.from_index = index;
        self.to_index = index;
        self.row_height = row_height;
        self.min_offset_y = first.y - row_y;
        self.max_offset_y = (last.y + last.height) - (row_y + row_height);
        self.start_pointer_y = row_y + pointer_in_row_y;
        self.offset_y = 0.0;
        true
    }

    /// Moves the dragged row by `delta_y`: clamp the visual offset and choose the target index
    /// from the pointer's position over the other rows' midpoints.
    pub fn update(&mut self, delta_y: f64, rows: &[RowBox]) -> bool {
        if !self.active() {
            return false;
        }
        self.offset_y = delta_y.min(self.max_offset_y).max(self.min_offset_y);
        let pointer_y = self.start_pointer_y + delta_y;
        let mut target: i32 = 0;
        for (i, row) in rows.iter().enumerate() {
            let i = i as i32;
            if i == self.from_index {
                continue;
            }
            let mid = row.y + row.height / 2.0;
            let crossed = if i > self.from_index {
                pointer_y >= mid
            } else {
                pointer_y > mid
            };
            if crossed {
                target += 1;
            }
        }
        let max = rows.len() as i32 - 1;
        self.to_index = target.min(max).max(0);
        true
    }

    /// Finishes a drag. Returns the ids to send to `MailService` when the reorder starts a save.
    /// An unchanged or out-of-range drop cancels. A real drop holds the settled offset and stays
    /// pending until the accounts change.
    pub fn commit(&mut self, accounts: &[i64], rows: &[RowBox]) -> Option<Vec<i64>> {
        if !self.active() {
            return None;
        }
        let from = self.from_index;
        let to = self.to_index;
        if from == to
            || from < 0
            || to < 0
            || from as usize >= accounts.len()
            || to as usize >= accounts.len()
        {
            self.cancel();
            return None;
        }
        let from_index = from as usize;
        let to_index = to as usize;
        if from_index < rows.len() && to_index < rows.len() {
            let settled = if to > from {
                (rows[to_index].y + rows[to_index].height)
                    - (rows[from_index].y + rows[from_index].height)
            } else {
                rows[to_index].y - rows[from_index].y
            };
            self.offset_y = settled.min(self.max_offset_y).max(self.min_offset_y);
        }
        self.pending = true;
        let mut ids = accounts.to_vec();
        let moved = ids.remove(from_index);
        ids.insert(to_index, moved);
        self.dispatch(&ids)
    }

    pub fn clear_drag(&mut self) {
        self.from_index = -1;
        self.to_index = -1;
        self.offset_y = 0.0;
        self.row_height = 0.0;
        self.pending = false;
    }

    pub fn cancel(&mut self) {
        self.clear_drag();
    }

    pub fn reset_for_leave(&mut self) {
        self.clear_drag();
        self.queued_ids = None;
        self.pending_focus_id = -1;
    }

    /// Sends one reorder now, or queues it behind the in-flight save.
    pub fn dispatch(&mut self, ids: &[i64]) -> Option<Vec<i64>> {
        if self.in_flight {
            self.queued_ids = Some(ids.to_vec());
            return None;
        }
        self.in_flight = true;
        self.sent_ids = Some(ids.to_vec());
        self.queued_ids = None;
        Some(ids.to_vec())
    }

    pub fn row_offset(&self, index: i32) -> f64 {
        row_offset_at(
            self.holding(),
            self.from_index,
            self.to_index,
            self.offset_y,
            self.row_height,
            index,
        )
    }

    pub fn row_drop_edge(&self, index: i32) -> i32 {
        row_drop_edge_at(self.active(), self.from_index, self.to_index, index)
    }

    /// Keyboard Up/Down on an account handle. Uses the pending save's order when there is one,
    /// so rapid presses stack correctly, and leaves focus on the moved account.
    pub fn move_by(
        &mut self,
        accounts: &[i64],
        account_id: i64,
        delta: i32,
    ) -> Option<Vec<i64>> {
        let mut base = self
            .queued_ids
            .clone()
            .or_else(|| self.sent_ids.clone())
            .unwrap_or_else(|| accounts.to_vec());
        let Some(from) = base.iter().position(|&id| id == account_id) else {
            return None;
        };
        let to = from as i64 + i64::from(delta);
        if to < 0 || to >= base.len() as i64 {
            return None;
        }
        let moved = base.remove(from);
        base.insert(to as usize, moved);
        self.pending_focus_id = moved;
        self.dispatch(&base)
    }

    /// Handles `MailService.accountOrderSaved`: errors clear the drag and ask for the error toast;
    /// success sends a queued order next, or settles once the accounts match the sent order.
    pub fn on_saved(&mut self, error: &str, current_ids: &[i64]) -> SavedOutcome {
        self.in_flight = false;
        if !error.is_empty() {
            self.sent_ids = None;
            self.queued_ids = None;
            self.pending_focus_id = -1;
            self.clear_drag();
            return SavedOutcome {
                send: None,
                save_failed: Some(error.to_owned()),
            };
        }
        if let Some(next) = self.queued_ids.take() {
            let send = self.dispatch(&next);
            return SavedOutcome {
                send,
                save_failed: None,
            };
        }
        let matches_sent = match &self.sent_ids {
            None => true,
            Some(sent) => ids_equal(current_ids, sent),
        };
        if matches_sent {
            self.sent_ids = None;
            self.clear_drag();
            self.pending_focus_id = -1;
        }
        SavedOutcome::default()
    }

    pub fn on_shown_changed(&mut self, shown: bool) {
        if !shown {
            self.reset_for_leave();
        }
    }

    /// Clears any drag when the accounts list changes, settles the sent order, and returns the
    /// pending focus id (or -1) for QML to focus and retry.
    pub fn on_accounts_changed(&mut self, current_ids: &[i64]) -> i64 {
        self.clear_drag();
        if let Some(sent) = self.sent_ids.clone() {
            if ids_equal(current_ids, &sent) {
                self.sent_ids = None;
            } else if current_ids.len() != sent.len()
                || !current_ids.iter().all(|id| sent.contains(id))
            {
                self.sent_ids = None;
                self.queued_ids = None;
                self.pending_focus_id = -1;
            }
        }
        self.pending_focus_id
    }

    /// The deferred focus retry after accounts change. Returns true when the pending focus still
    /// names `id`; clears it once no save is in flight or queued.
    pub fn focus_retry(&mut self, id: i64) -> bool {
        if self.pending_focus_id != id {
            return false;
        }
        if !self.in_flight && self.queued_ids.is_none() && self.sent_ids.is_none() {
            self.pending_focus_id = -1;
        }
        true
    }
}

/// Vertical offset of row `index` while a drag holds: the dragged row follows the pointer, the
/// rows crossed move by one row height.
pub fn row_offset_at(
    holding: bool,
    from_index: i32,
    to_index: i32,
    offset_y: f64,
    row_height: f64,
    index: i32,
) -> f64 {
    if !holding {
        return 0.0;
    }
    if from_index == index {
        return offset_y;
    }
    if from_index < to_index && index > from_index && index <= to_index {
        return -row_height;
    }
    if from_index > to_index && index >= to_index && index < from_index {
        return row_height;
    }
    0.0
}

/// The drop-edge marker of row `index`: -1 above, 1 below, 0 when not the target or not active.
pub fn row_drop_edge_at(active: bool, from_index: i32, to_index: i32, index: i32) -> i32 {
    if !active || from_index == index || index != to_index {
        return 0;
    }
    if to_index < from_index {
        -1
    } else if to_index > from_index {
        1
    } else {
        0
    }
}

/// The account row index a focus request targets, or -1 when hidden or absent.
pub fn focus_index(account_ids: &[i64], id: i64, shown: bool) -> i32 {
    if id < 0 || !shown {
        return -1;
    }
    account_ids
        .iter()
        .position(|&account| account == id)
        .map_or(-1, |index| index as i32)
}

/// Whether a newly added row should take focus for the pending keyboard move.
pub fn restore_focus(
    pending_focus_id: i64,
    has_model: bool,
    model_id: i64,
    has_handle: bool,
    shown: bool,
) -> bool {
    pending_focus_id >= 0 && has_model && model_id == pending_focus_id && has_handle && shown
}

fn ids_equal(a: &[i64], b: &[i64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(left, right)| left == right)
}

/// Parses a saved `DragState` JSON object; invalid or missing text starts from the defaults.
pub fn parse_state(text: &str) -> DragState {
    serde_json::from_str(text).unwrap_or_default()
}

/// Reads row geometry (`[{ y, height }]`) from QML.
pub fn parse_rows(text: &str) -> Vec<RowBox> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Reads the id list out of the QML `accounts` array (`[{ id, ... }]`).
pub fn account_ids(accounts_json: &str) -> Vec<i64> {
    let Ok(value) = serde_json::from_str::<Value>(accounts_json) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|account| {
            let id = account.get("id")?;
            id.as_i64()
                .or_else(|| id.as_u64().map(|number| number as i64))
                .or_else(|| id.as_f64().map(|number| number as i64))
        })
        .collect()
}

/// Reads a JSON array of numeric account ids (`[1, 2, 3]`), as QML passes to the reorder queue.
pub fn parse_id_list(text: &str) -> Vec<i64> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            item.as_i64()
                .or_else(|| item.as_u64().map(|number| number as i64))
                .or_else(|| item.as_f64().map(|number| number as i64))
        })
        .collect()
}

/// JavaScript `sameIds(a, b)`: both must be arrays with the same elements in the same order.
pub fn same_ids_json(a_json: &str, b_json: &str) -> bool {
    let (Ok(a), Ok(b)) = (
        serde_json::from_str::<Value>(a_json),
        serde_json::from_str::<Value>(b_json),
    ) else {
        return false;
    };
    let (Some(a), Some(b)) = (a.as_array(), b.as_array()) else {
        return false;
    };
    a.len() == b.len()
        && a.iter().zip(b).all(|(left, right)| match (left, right) {
            (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
            _ => left == right,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_demo::demo_accounts;

    fn sample_accounts() -> Vec<Account> {
        demo_accounts()
            .into_iter()
            .enumerate()
            .map(|(i, mut a)| {
                a.id = AccountId((i + 1) as i64);
                a.tone = (i + 1) as u8;
                a
            })
            .collect()
    }

    #[test]
    fn sort_falls_back_to_tone_and_id_when_unset() {
        let mut accounts = sample_accounts();
        accounts.reverse();
        sort(&mut accounts);
        let ids: Vec<i64> = accounts.iter().map(|a| a.id.0).collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn sort_uses_explicit_positions_and_appends_unordered_accounts() {
        let mut accounts = sample_accounts();
        accounts[2].settings = with_position(&accounts[2].settings, 0);
        accounts[0].settings = with_position(&accounts[0].settings, 1);
        // accounts[1] has no sort_order: appends after explicitly ordered accounts.
        sort(&mut accounts);
        let ids: Vec<i64> = accounts.iter().map(|a| a.id.0).collect();
        assert_eq!(ids, vec![3, 1, 2]);
    }

    #[test]
    fn position_ignores_non_integer_and_negative_values() {
        let mut account = sample_accounts().remove(0);
        for bad in [json!(-1), json!(1.5), json!("0"), json!(null), json!(true)] {
            account.settings = json!({ "sort_order": bad });
            assert_eq!(position(&account), None);
        }
        account.settings = json!({ "sort_order": 4 });
        assert_eq!(position(&account), Some(4));
    }

    #[test]
    fn reorder_assigns_dense_positions_and_preserves_other_settings() {
        let current = sample_accounts();
        let updated = reorder(&current, &[AccountId(3), AccountId(1), AccountId(2)])
            .unwrap()
            .expect("reorder should produce updates");
        let pairs: Vec<(i64, Option<u64>)> =
            updated.iter().map(|a| (a.id.0, position(a))).collect();
        assert_eq!(pairs, vec![(3, Some(0)), (1, Some(1)), (2, Some(2))]);
        assert_eq!(updated[0].settings["demo"], json!(true));

        // Second identical reorder is a clean no-op.
        assert_eq!(
            reorder(&updated, &[AccountId(3), AccountId(1), AccountId(2)]).unwrap(),
            None
        );
    }

    #[test]
    fn reorder_rejects_duplicate_unknown_and_missing_ids() {
        let current = sample_accounts();
        assert!(matches!(
            reorder(&current, &[AccountId(1), AccountId(1), AccountId(2)]),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            reorder(&current, &[AccountId(1), AccountId(2), AccountId(99)]),
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            reorder(&current, &[AccountId(1), AccountId(2)]),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn parse_ids_rejects_invalid_payloads() {
        assert_eq!(
            parse_ids("[3, 1, 2]").unwrap(),
            vec![AccountId(3), AccountId(1), AccountId(2)]
        );
        for bad in ["", "{}", "[1, \"2\"]", "[1.5]", "[0]", "[-1]", "not json"] {
            assert!(matches!(parse_ids(bad), Err(Error::Invalid(_))), "{bad}");
        }
    }

    #[test]
    fn next_position_appends_only_after_custom_order_exists() {
        let mut accounts = sample_accounts();
        assert_eq!(next_position(&accounts), None);
        accounts[0].settings = with_position(&accounts[0].settings, 0);
        accounts[1].settings = with_position(&accounts[1].settings, 2);
        assert_eq!(next_position(&accounts), Some(3));
    }

    fn rows() -> Vec<RowBox> {
        (0..3)
            .map(|index| RowBox {
                y: f64::from(index) * 60.0,
                height: 60.0,
            })
            .collect()
    }

    #[test]
    fn begin_requires_two_rows_idle_and_a_row_item() {
        let mut state = DragState::default();
        assert!(!state.begin(0, &rows()[..1], true, 0.0, 60.0, 30.0));
        assert!(!state.begin(3, &rows(), true, 0.0, 60.0, 30.0));
        assert!(!state.begin(-1, &rows(), true, 0.0, 60.0, 30.0));
        assert!(!state.begin(0, &rows(), false, 0.0, 60.0, 30.0));
        assert!(!state.holding());
        assert!(state.begin(1, &rows(), true, 60.0, 60.0, 30.0));
        assert_eq!(state.from_index, 1);
        assert_eq!(state.to_index, 1);
        assert_eq!(state.row_height, 60.0);
        assert_eq!(state.min_offset_y, -60.0);
        assert_eq!(state.max_offset_y, 60.0);
        assert_eq!(state.start_pointer_y, 90.0);
        assert_eq!(state.offset_y, 0.0);
        assert!(state.active());
        assert!(state.holding());

        let mut pending = state.clone();
        pending.pending = true;
        assert!(!pending.begin(0, &rows(), true, 0.0, 60.0, 30.0));
        let mut in_flight = DragState::default();
        in_flight.in_flight = true;
        assert!(!in_flight.begin(0, &rows(), true, 0.0, 60.0, 30.0));
    }

    #[test]
    fn update_clamps_offset_and_crosses_midpoints_both_ways() {
        let geometry = rows();
        let mut down = DragState::default();
        assert!(down.begin(0, &geometry, true, 0.0, 60.0, 30.0));
        assert!(down.update(-500.0, &geometry));
        assert_eq!(down.offset_y, 0.0);
        assert_eq!(down.to_index, 0);

        // Moving down crosses at the midpoint (`>=`).
        assert!(down.update(59.0, &geometry));
        assert_eq!(down.to_index, 0);
        assert!(down.update(60.0, &geometry));
        assert_eq!(down.to_index, 1);
        assert_eq!(down.offset_y, 60.0);
        assert!(down.update(500.0, &geometry));
        assert_eq!(down.offset_y, 120.0);
        assert_eq!(down.to_index, 2);

        let mut up = DragState::default();
        assert!(up.begin(2, &geometry, true, 120.0, 60.0, 30.0));
        assert!(up.update(500.0, &geometry));
        assert_eq!(up.offset_y, 0.0);
        assert_eq!(up.to_index, 2);

        // Moving up crosses only past the midpoint (`>`), not on it.
        assert!(up.update(-120.0, &geometry));
        assert_eq!(up.to_index, 0);
        assert_eq!(up.offset_y, -120.0);
        assert!(up.update(-119.0, &geometry));
        assert_eq!(up.to_index, 1);
        assert!(up.update(-500.0, &geometry));
        assert_eq!(up.offset_y, -120.0);

        let mut inactive = DragState::default();
        assert!(!inactive.update(40.0, &geometry));
    }

    #[test]
    fn commit_cancels_unchanged_and_out_of_range_drops() {
        let geometry = rows();
        let accounts = vec![1, 2, 3];
        let mut state = DragState::default();
        assert!(state.begin(1, &geometry, true, 60.0, 60.0, 30.0));
        assert_eq!(state.commit(&accounts, &geometry), None);
        assert!(!state.holding());
        assert_eq!(state.from_index, -1);

        let mut out_of_range = DragState::default();
        assert!(out_of_range.begin(0, &geometry, true, 0.0, 60.0, 30.0));
        out_of_range.to_index = 3;
        assert_eq!(out_of_range.commit(&accounts, &geometry), None);
        assert!(!out_of_range.holding());

        let mut idle = DragState::default();
        assert_eq!(idle.commit(&accounts, &geometry), None);
    }

    #[test]
    fn commit_holds_settled_offset_and_dispatches_reordered_ids() {
        let geometry = rows();
        let accounts = vec![1, 2, 3];
        let mut down = DragState::default();
        assert!(down.begin(0, &geometry, true, 0.0, 60.0, 30.0));
        assert!(down.update(120.0, &geometry));
        assert_eq!(down.commit(&accounts, &geometry), Some(vec![2, 3, 1]));
        assert!(down.pending);
        assert!(!down.active());
        assert!(down.holding());
        assert!(down.in_flight);
        assert_eq!(down.sent_ids, Some(vec![2, 3, 1]));
        assert_eq!(down.queued_ids, None);
        assert_eq!(down.offset_y, 120.0);

        let mut up = DragState::default();
        assert!(up.begin(2, &geometry, true, 120.0, 60.0, 30.0));
        assert!(up.update(-120.0, &geometry));
        assert_eq!(up.commit(&accounts, &geometry), Some(vec![3, 1, 2]));
        assert_eq!(up.offset_y, -120.0);

        let mut out = DragState::default();
        assert!(out.begin(0, &geometry[..2], true, 0.0, 60.0, 30.0));
        out.to_index = 2;
        assert_eq!(out.commit(&accounts[..2], &geometry[..2]), None);
        assert!(!out.holding());
    }

    #[test]
    fn row_offsets_and_drop_edges_follow_the_direction() {
        let holding = true;
        assert_eq!(row_offset_at(false, 0, 2, 90.0, 60.0, 0), 0.0);
        assert_eq!(row_offset_at(holding, 0, 2, 30.0, 60.0, 0), 30.0);
        assert_eq!(row_offset_at(holding, 0, 2, 30.0, 60.0, 1), -60.0);
        assert_eq!(row_offset_at(holding, 0, 2, 30.0, 60.0, 2), -60.0);
        assert_eq!(row_offset_at(holding, 2, 0, -30.0, 60.0, 2), -30.0);
        assert_eq!(row_offset_at(holding, 2, 0, -30.0, 60.0, 1), 60.0);
        assert_eq!(row_offset_at(holding, 2, 0, -30.0, 60.0, 0), 60.0);
        assert_eq!(row_offset_at(holding, 0, 0, 30.0, 60.0, 1), 0.0);

        assert_eq!(row_drop_edge_at(false, 0, 2, 2), 0);
        assert_eq!(row_drop_edge_at(true, 0, 2, 0), 0);
        assert_eq!(row_drop_edge_at(true, 0, 2, 1), 0);
        assert_eq!(row_drop_edge_at(true, 0, 2, 2), 1);
        assert_eq!(row_drop_edge_at(true, 2, 0, 0), -1);
        assert_eq!(row_drop_edge_at(true, 0, 0, 0), 0);
    }

    #[test]
    fn dispatch_queues_behind_an_in_flight_save() {
        let mut state = DragState::default();
        assert_eq!(state.dispatch(&[2, 1, 3]), Some(vec![2, 1, 3]));
        assert!(state.in_flight);
        assert_eq!(state.sent_ids, Some(vec![2, 1, 3]));
        assert_eq!(state.dispatch(&[3, 1, 2]), None);
        assert_eq!(state.queued_ids, Some(vec![3, 1, 2]));
        assert_eq!(state.sent_ids, Some(vec![2, 1, 3]));

        let outcome = state.on_saved("", &[2, 1, 3]);
        assert_eq!(outcome.send, Some(vec![3, 1, 2]));
        assert_eq!(outcome.save_failed, None);
        assert!(state.in_flight);
        assert_eq!(state.sent_ids, Some(vec![3, 1, 2]));
        assert_eq!(state.queued_ids, None);

        let settled = state.on_saved("", &[3, 1, 2]);
        assert_eq!(settled.send, None);
        assert_eq!(settled.save_failed, None);
        assert!(!state.in_flight);
        assert_eq!(state.sent_ids, None);
        assert!(!state.holding());
        assert_eq!(state.pending_focus_id, -1);
    }

    #[test]
    fn save_error_clears_all_pending_state_and_reports_the_message() {
        let mut state = DragState {
            from_index: 1,
            to_index: 2,
            pending: true,
            in_flight: true,
            pending_focus_id: 3,
            sent_ids: Some(vec![2, 3, 1]),
            queued_ids: Some(vec![3, 2, 1]),
            ..DragState::default()
        };
        let outcome = state.on_saved("backend failed", &[1, 2, 3]);
        assert_eq!(outcome.send, None);
        assert_eq!(outcome.save_failed, Some("backend failed".into()));
        assert!(!state.in_flight);
        assert!(!state.holding());
        assert_eq!(state.pending_focus_id, -1);
        assert_eq!(state.sent_ids, None);
        assert_eq!(state.queued_ids, None);
    }

    #[test]
    fn keyboard_moves_use_queued_then_sent_order_and_boundaries() {
        let accounts = vec![1, 2, 3];
        let mut state = DragState::default();
        state.in_flight = true;
        state.sent_ids = Some(vec![1, 2, 3]);
        assert_eq!(state.move_by(&accounts, 3, -1), None);
        assert_eq!(state.pending_focus_id, 3);
        assert_eq!(state.queued_ids, Some(vec![1, 3, 2]));
        // The next rapid key press stacks on the queued order.
        assert_eq!(state.move_by(&accounts, 3, -1), None);
        assert_eq!(state.pending_focus_id, 3);
        assert_eq!(state.queued_ids, Some(vec![3, 1, 2]));

        let mut idle = DragState::default();
        assert_eq!(idle.move_by(&accounts, 99, 1), None);
        assert_eq!(idle.move_by(&accounts, 3, 1), None);
        assert_eq!(idle.move_by(&accounts, 1, -1), None);
        assert_eq!(idle.move_by(&accounts, 1, 1), Some(vec![2, 1, 3]));
        assert_eq!(idle.pending_focus_id, 1);
    }

    #[test]
    fn accounts_changed_clears_drag_and_settles_or_drops_sent_order() {
        let mut matching = DragState {
            from_index: 1,
            to_index: 2,
            pending: true,
            in_flight: true,
            pending_focus_id: 3,
            sent_ids: Some(vec![2, 3, 1]),
            ..DragState::default()
        };
        assert_eq!(matching.on_accounts_changed(&[2, 3, 1]), 3);
        assert!(!matching.holding());
        assert_eq!(matching.sent_ids, None);
        assert_eq!(matching.pending_focus_id, 3);

        let mut mismatch = DragState {
            in_flight: true,
            pending_focus_id: 3,
            sent_ids: Some(vec![2, 3, 1]),
            queued_ids: Some(vec![1, 2, 3]),
            ..DragState::default()
        };
        assert_eq!(mismatch.on_accounts_changed(&[1, 2]), -1);
        assert_eq!(mismatch.sent_ids, None);
        assert_eq!(mismatch.queued_ids, None);
        assert_eq!(mismatch.pending_focus_id, -1);

        // The same set in another order is not equal to the sent order, but keeps sent_ids.
        let mut same_set = DragState {
            pending_focus_id: 2,
            sent_ids: Some(vec![1, 2, 3]),
            ..DragState::default()
        };
        assert_eq!(same_set.on_accounts_changed(&[3, 2, 1]), 2);
        assert_eq!(same_set.sent_ids, Some(vec![1, 2, 3]));
    }

    #[test]
    fn focus_helpers_respect_visibility_identity_and_idle_state() {
        let accounts = vec![5, 7, 9];
        assert_eq!(focus_index(&accounts, 7, true), 1);
        assert_eq!(focus_index(&accounts, 7, false), -1);
        assert_eq!(focus_index(&accounts, -1, true), -1);
        assert_eq!(focus_index(&accounts, 42, true), -1);

        assert!(restore_focus(7, true, 7, true, true));
        assert!(!restore_focus(-1, true, 7, true, true));
        assert!(!restore_focus(7, false, 7, true, true));
        assert!(!restore_focus(7, true, 8, true, true));
        assert!(!restore_focus(7, true, 7, false, true));
        assert!(!restore_focus(7, true, 7, true, false));

        let mut retry = DragState {
            pending_focus_id: 7,
            in_flight: true,
            sent_ids: Some(vec![5, 7, 9]),
            ..DragState::default()
        };
        assert!(!retry.focus_retry(9));
        assert_eq!(retry.pending_focus_id, 7);
        assert!(retry.focus_retry(7));
        assert_eq!(retry.pending_focus_id, 7);

        retry.in_flight = false;
        retry.sent_ids = None;
        assert!(retry.focus_retry(7));
        assert_eq!(retry.pending_focus_id, -1);
    }

    #[test]
    fn hiding_resets_drag_queue_and_pending_focus_but_showing_keeps_state() {
        let mut state = DragState {
            from_index: 1,
            to_index: 2,
            offset_y: 30.0,
            pending: true,
            in_flight: true,
            pending_focus_id: 4,
            sent_ids: Some(vec![1, 2]),
            queued_ids: Some(vec![2, 1]),
            ..DragState::default()
        };
        state.on_shown_changed(true);
        assert_eq!(state.from_index, 1);
        assert_eq!(state.queued_ids, Some(vec![2, 1]));
        state.on_shown_changed(false);
        assert_eq!(state.from_index, -1);
        assert_eq!(state.to_index, -1);
        assert_eq!(state.offset_y, 0.0);
        assert_eq!(state.row_height, 0.0);
        assert!(!state.pending);
        assert_eq!(state.queued_ids, None);
        assert_eq!(state.pending_focus_id, -1);
        // A save in flight keeps its record across a page leave.
        assert!(state.in_flight);
        assert_eq!(state.sent_ids, Some(vec![1, 2]));
    }

    #[test]
    fn json_helpers_parse_qml_state_rows_accounts_and_ids() {
        let state = DragState {
            from_index: 1,
            to_index: 2,
            offset_y: 12.5,
            pending: true,
            pending_focus_id: 7,
            sent_ids: Some(vec![2, 1]),
            ..DragState::default()
        };
        let text = serde_json::to_string(&state).expect("state json");
        assert!(text.contains("\"fromIndex\":1"));
        assert!(text.contains("\"pendingFocusId\":7"));
        assert_eq!(parse_state(&text), state);
        assert_eq!(parse_state("not json"), DragState::default());

        let geometry = parse_rows("[{\"y\":0,\"height\":60},{\"y\":60,\"height\":60}]");
        assert_eq!(
            geometry,
            vec![
                RowBox { y: 0.0, height: 60.0 },
                RowBox {
                    y: 60.0,
                    height: 60.0
                }
            ]
        );
        assert_eq!(parse_rows("bad"), Vec::<RowBox>::new());

        assert_eq!(
            account_ids("[{\"id\":1,\"name\":\"A\"},{\"id\":3},{\"name\":\"B\"}]"),
            vec![1, 3]
        );
        assert_eq!(account_ids("{}"), Vec::<i64>::new());
        assert_eq!(parse_id_list("[3, 1, 2]"), vec![3, 1, 2]);
        assert_eq!(parse_id_list("not json"), Vec::<i64>::new());

        assert!(same_ids_json("[1, 2, 3]", "[1, 2, 3]"));
        assert!(!same_ids_json("[1, 2, 3]", "[1, 3, 2]"));
        assert!(!same_ids_json("[1, 2]", "[1, 2, 3]"));
        assert!(!same_ids_json("null", "null"));
        assert!(!same_ids_json("[1, 2]", "bad"));
    }
}
