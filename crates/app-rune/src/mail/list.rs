//! Mail list helpers: the per-account folder tree, page cursors, and shift-range selection.
//!
//! These are pure models. `ServiceAdapter` builds real folder rows and pages from the store;
//! `State` and `shell` consume them, while the existing flat `FolderItem` list stays compatible.

use std::collections::HashSet;

/// One Folder in an Account's tree. `path` is the full IMAP-style path; `name` is the last part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRow {
    pub account_id: i64,
    pub account_name: String,
    pub account_tone: u8,
    pub folder_id: i64,
    /// The store's folder id as a destination key: `folder:<account>:<folder_id>`.
    pub key: String,
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub role: Option<String>,
    pub unread: Option<usize>,
    pub total: Option<usize>,
    pub found: bool,
}

/// One Account section of the folder tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountFolders {
    pub account_id: i64,
    pub account_name: String,
    pub account_address: String,
    pub account_tone: u8,
    pub rows: Vec<FolderRow>,
}

/// The folder tree: one section per Account in sidebar order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderTree {
    pub accounts: Vec<AccountFolders>,
}

impl FolderTree {
    pub fn rows(&self) -> impl Iterator<Item = &FolderRow> {
        self.accounts.iter().flat_map(|account| account.rows.iter())
    }

    pub fn find(&self, key: &str) -> Option<&FolderRow> {
        self.rows().find(|row| row.key == key)
    }
}

/// A raw folder record before layout, as `ServiceAdapter` reads it from the store.
#[derive(Clone, Debug)]
pub struct FolderRecord {
    pub account_id: i64,
    pub account_name: String,
    pub account_address: String,
    pub account_tone: u8,
    pub folder_id: i64,
    pub path: String,
    pub role: Option<String>,
    pub unread: Option<usize>,
    pub total: Option<usize>,
}

/// Build a per-Account tree from flat records. A Folder is nested under its parent path when
/// that parent is in the same Account; paths sort by depth then case-insensitive path. System
/// folders keep their role; user folders keep their path and depth.
pub fn build_tree(records: &[FolderRecord]) -> FolderTree {
    let mut by_account: std::collections::BTreeMap<i64, AccountFolders> = Default::default();
    for record in records {
        let account = by_account
            .entry(record.account_id)
            .or_insert_with(|| AccountFolders {
                account_id: record.account_id,
                account_name: record.account_name.clone(),
                account_address: record.account_address.clone(),
                account_tone: record.account_tone,
                rows: Vec::new(),
            });
        account.rows.push(FolderRow {
            account_id: record.account_id,
            account_name: record.account_name.clone(),
            account_tone: record.account_tone,
            folder_id: record.folder_id,
            key: format!("folder:{}:{}", record.account_id, record.folder_id),
            path: record.path.clone(),
            name: record
                .path
                .rsplit('/')
                .next()
                .unwrap_or(&record.path)
                .to_owned(),
            depth: record.path.matches('/').count(),
            role: record.role.clone(),
            unread: record.unread,
            total: record.total,
            found: true,
        });
    }
    let mut accounts: Vec<AccountFolders> = by_account.into_values().collect();
    for account in &mut accounts {
        // System folders first (Inbox, Sent, Drafts, Archive, Spam, Trash...), then user folders
        // A-Z by path segments. Stable sort keeps records in the order given when equal.
        account.rows.sort_by(|a, b| {
            let a_system = a.role.is_some();
            let b_system = b.role.is_some();
            b_system
                .cmp(&a_system)
                .then_with(|| {
                    let segments = |row: &FolderRow| {
                        row.path
                            .split('/')
                            .map(str::to_lowercase)
                            .collect::<Vec<_>>()
                    };
                    segments(a).cmp(&segments(b))
                })
        });
    }
    FolderTree { accounts }
}

/// One page request over the thread list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageCursor {
    pub before: Option<(i64, String)>,
    pub limit: u32,
}

impl PageCursor {
    pub fn first(limit: u32) -> Self {
        Self {
            before: None,
            limit: limit.clamp(1, 500),
        }
    }

    pub fn after_row(&self, last_time: i64, last_id: &str) -> Self {
        Self {
            before: Some((last_time, last_id.to_owned())),
            limit: self.limit,
        }
    }
}

/// Paging state the list pane keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageState {
    pub cursor: PageCursor,
    pub loading: bool,
    pub ended: bool,
    pub error: Option<String>,
    pub loaded: usize,
}

impl PageState {
    pub fn new(limit: u32) -> Self {
        Self {
            cursor: PageCursor::first(limit),
            loading: false,
            ended: false,
            error: None,
            loaded: 0,
        }
    }

    pub fn reset(&mut self, limit: u32) {
        self.cursor = PageCursor::first(limit);
        self.loading = false;
        self.ended = false;
        self.error = None;
        self.loaded = 0;
    }

    pub fn start_next(&mut self, last: Option<(i64, String)>) -> bool {
        if self.loading || self.ended {
            return false;
        }
        let Some((time, id)) = last else {
            self.ended = true;
            return false;
        };
        self.cursor = self.cursor.after_row(time, &id);
        self.loading = true;
        self.error = None;
        true
    }

    pub fn finish(&mut self, count: usize, more: bool) {
        self.loading = false;
        self.loaded += count;
        if !more {
            self.ended = true;
        } else if let Some((time, id)) = self.cursor.before.clone() {
            let _ = (time, id);
        }
    }

    pub fn fail(&mut self, reason: &str) {
        self.loading = false;
        self.error = Some(reason.to_owned());
    }
}

/// Append a page of thread summaries to the list, dropping ids already present.
/// `id_time` returns the sort timestamp and id used to build the next cursor; here the time is
/// taken from the caller because `ThreadSummary` has no raw timestamp.
pub fn merge_page<T: Clone>(
    existing: &mut Vec<T>,
    page: Vec<T>,
    id_of: impl Fn(&T) -> &str,
) -> usize {
    let mut seen: HashSet<String> = existing.iter().map(|t| id_of(t).to_owned()).collect();
    let mut added = 0;
    for item in page {
        if seen.insert(id_of(&item).to_owned()) {
            existing.push(item);
            added += 1;
        }
    }
    added
}

/// Shift-range selection over ordered thread ids. Mirrors app-core's `thread_list_model::Selection`
/// for String ids in the Rune list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RangeSelection {
    checked: Vec<String>,
    anchor: Option<String>,
    base: Option<Vec<String>>,
}

impl RangeSelection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ids(&self) -> &[String] {
        &self.checked
    }

    pub fn is_empty(&self) -> bool {
        self.checked.is_empty()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.checked.iter().any(|checked| checked == id)
    }

    pub fn toggle(&mut self, id: &str) {
        if let Some(at) = self.checked.iter().position(|checked| checked == id) {
            self.checked.remove(at);
        } else {
            self.checked.push(id.to_owned());
        }
        self.anchor = Some(id.to_owned());
        self.base = None;
    }

    pub fn set_anchor(&mut self, id: &str) {
        self.anchor = Some(id.to_owned());
        self.base = None;
    }

    /// Shift range from the anchor to the row at `target` in `order`. Replaces the previous
    /// range but keeps rows checked outside it.
    pub fn range_to(&mut self, order: &[String], target: usize) -> bool {
        if order.is_empty() {
            return false;
        }
        let target = target.min(order.len() - 1);
        let anchor_index = self
            .anchor
            .as_deref()
            .and_then(|anchor| order.iter().position(|id| id == anchor))
            .unwrap_or(target);
        if self.anchor.is_none() {
            self.anchor = Some(order[target].clone());
        }
        let base = self.base.get_or_insert_with(|| self.checked.clone()).clone();
        let (lo, hi) = if anchor_index <= target {
            (anchor_index, target)
        } else {
            (target, anchor_index)
        };
        let span: HashSet<&String> = order[lo..=hi].iter().collect();
        self.checked = base
            .into_iter()
            .filter(|id| !span.contains(id))
            .collect();
        if anchor_index <= target {
            self.checked.extend(order[lo..=hi].iter().cloned());
        } else {
            self.checked.extend(order[lo..=hi].iter().rev().cloned());
        }
        true
    }

    pub fn all(&mut self, order: &[String]) {
        self.checked = order.iter().rev().cloned().collect();
        self.base = None;
    }

    pub fn clear(&mut self) {
        self.checked.clear();
        self.anchor = None;
        self.base = None;
    }

    pub fn retain(&mut self, shown: &HashSet<String>) {
        self.checked.retain(|id| shown.contains(id));
        if self.anchor.as_ref().is_some_and(|a| !shown.contains(a)) {
            self.anchor = None;
            self.base = None;
        }
    }
}

/// A stable destination name for a Folder key: a plain role (`archive`, `trash`, `spam`) or
/// `folder:<account>:<folder_id>`.
pub fn destination_label(key: &str, tree: &FolderTree) -> String {
    if let Some(row) = tree.find(key) {
        return row.path.clone();
    }
    match key {
        "archive" => "Archive".to_string(),
        "spam" => "Spam".to_string(),
        "trash" => "Trash".to_string(),
        other => other.to_string(),
    }
}

/// The destination keys offered in a move menu for the Account of `thread_account` (plus the
/// shared Archive/Spam/Trash roles). User folders appear with their full path and indentation.
pub fn move_destinations(tree: &FolderTree, thread_account: Option<i64>) -> Vec<(String, String, usize)> {
    let mut out = vec![
        ("archive".to_string(), "Archive".to_string(), 0),
        ("spam".to_string(), "Spam".to_string(), 0),
        ("trash".to_string(), "Trash".to_string(), 0),
    ];
    for account in &tree.accounts {
        if thread_account.is_some_and(|id| id != account.account_id) {
            continue;
        }
        for row in &account.rows {
            if row.role.is_some() {
                continue;
            }
            out.push((row.key.clone(), row.name.clone(), row.depth));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(account: i64, id: i64, path: &str, role: Option<&str>) -> FolderRecord {
        FolderRecord {
            account_id: account,
            account_name: format!("Account {account}"),
            account_address: format!("a{account}@example.com"),
            account_tone: 1,
            folder_id: id,
            path: path.into(),
            role: role.map(str::to_owned),
            unread: None,
            total: None,
        }
    }

    #[test]
    fn tree_groups_by_account_orders_system_first_and_user_folders_by_path() {
        let tree = build_tree(&[
            folder(2, 9, "Work/Clients", None),
            folder(1, 3, "Inbox", Some("inbox")),
            folder(1, 4, "Work", None),
            folder(1, 5, "Work/Clients", None),
            folder(1, 6, "Archive", None),
        ]);
        assert_eq!(tree.accounts.len(), 2);
        let account1 = &tree.accounts[0];
        assert_eq!(account1.rows[0].path, "Inbox");
        assert_eq!(account1.rows[1].path, "Archive");
        assert_eq!(account1.rows[2].name, "Work");
        assert_eq!(account1.rows[2].depth, 0);
        assert_eq!(account1.rows[3].name, "Clients");
        assert_eq!(account1.rows[3].depth, 1);
        assert!(account1.rows[3].key.starts_with("folder:1:"));
        assert_eq!(tree.accounts[1].rows.len(), 1);
        assert_eq!(tree.accounts[1].rows[0].account_id, 2);
    }

    #[test]
    fn destination_uses_folder_path_or_role() {
        let tree = build_tree(&[folder(1, 5, "Work/Clients", None)]);
        let key = tree.accounts[0].rows[0].key.clone();
        assert_eq!(destination_label(&key, &tree), "Work/Clients");
        assert_eq!(destination_label("archive", &tree), "Archive");
        let destinations = move_destinations(&tree, Some(1));
        assert!(destinations.iter().any(|(k, name, _)| *k == key && name == "Clients"));
        assert!(!destinations.iter().any(|(k, _, _)| k == "folder:2:1"));
    }

    #[test]
    fn page_state_advances_and_ends() {
        let mut page = PageState::new(50);
        assert!(page.start_next(Some((100, "9".into()))));
        assert_eq!(page.cursor.before, Some((100, "9".into())));
        assert!(!page.start_next(Some((100, "9".into()))));
        page.finish(50, true);
        assert!(!page.loading && !page.ended);
        assert_eq!(page.loaded, 50);
        page.start_next(Some((50, "5".into())));
        page.finish(10, false);
        assert!(page.ended);
        assert!(!page.start_next(Some((50, "5".into()))));
    }

    #[test]
    fn merge_page_drops_duplicate_ids() {
        let mut list: Vec<(String, u8)> = vec![("a".into(), 1)];
        let added = merge_page(
            &mut list,
            vec![("a".into(), 2), ("b".into(), 3)],
            |item| item.0.as_str(),
        );
        assert_eq!(added, 1);
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn range_selection_keeps_outside_checks_and_replaces_the_previous_range() {
        let order: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let mut sel = RangeSelection::new();
        sel.toggle("c");
        sel.set_anchor("a");
        sel.range_to(&order, 2);
        assert_eq!(sel.ids(), &["a".to_string(), "b".into(), "c".into()]);
        sel.range_to(&order, 0);
        assert_eq!(sel.ids(), &["c".to_string(), "a".into()]);
        sel.all(&order);
        assert_eq!(sel.ids().len(), 4);
        sel.clear();
        assert!(sel.is_empty());
    }
}
