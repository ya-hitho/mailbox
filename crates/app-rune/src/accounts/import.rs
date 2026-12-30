//! Turning a scan of other mail apps into Accounts screen rows and the settings needed to add
//! each found account.

use std::collections::BTreeMap;

use mailbox_app_core::add_account::{ImapSettings, manual_imap_settings, same_address};
use mailbox_app_core::migrate_accounts::{clean, kept_label};
use mailbox_core::contract::model::Security as CoreSecurity;
use mailbox_migrate::{AccountKind, FoundAccount, FoundApp};

use crate::accounts::state::{self, ImportRow, Provider, ScannerRow, ScannerStatus};

/// One found account, kept beside its screen row until the person signs in to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportTarget {
    /// The settings the other app keeps for this account.
    pub found: FoundAccount,
}

/// The rows for the Import step and the found settings of every row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportScan {
    pub rows: Vec<ScannerRow>,
    pub targets: BTreeMap<String, ImportTarget>,
}

/// Maps scanned app profiles to one `ScannerRow` per app and one `ImportRow` per account.
/// `existing` is every address Mailbox already has (its accounts and their aliases).
pub fn map_scan(apps: &[FoundApp], existing: &[String]) -> ImportScan {
    struct Group {
        key: String,
        app: String,
        profiles: usize,
        problems: usize,
        imports: Vec<ImportRow>,
        targets: Vec<(String, ImportTarget)>,
    }

    let mut groups: Vec<Group> = Vec::new();
    for found in apps {
        let index = match groups.iter().position(|group| group.key == found.app.id) {
            Some(index) => index,
            None => {
                groups.push(Group {
                    key: found.app.id.to_string(),
                    app: found.app.name.to_string(),
                    profiles: 0,
                    problems: 0,
                    imports: Vec::new(),
                    targets: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[index];
        group.profiles += 1;
        group.problems += found.problems.len();
        for account in &found.accounts {
            let key = format!("{}/{}", found.app.id, group.imports.len());
            group.imports.push(ImportRow {
                key: key.clone(),
                app: found.app.name.to_string(),
                address: account.address.trim().to_string(),
                kind: provider_for(account),
                addable: can_import(account, existing),
                checked: false,
            });
            group.targets.push((
                key,
                ImportTarget {
                    found: account.clone(),
                },
            ));
        }
    }

    let mut scan = ImportScan::default();
    for group in groups {
        if group.imports.is_empty() && group.problems == 0 {
            continue;
        }
        let status = if !group.imports.is_empty() {
            ScannerStatus::Found
        } else if group.problems > 0 {
            ScannerStatus::Error
        } else {
            ScannerStatus::NotFound
        };
        scan.rows.push(ScannerRow {
            key: group.key,
            app: group.app,
            profile_count: group.profiles,
            status,
            imports: group.imports,
        });
        scan.targets.extend(group.targets);
    }
    scan
}

/// The provider step an imported account takes. IMAP accounts use password sign-in even when
/// their address has a known domain or server: the other app's servers are used as they are.
pub fn provider_for(found: &FoundAccount) -> Provider {
    match found.kind {
        AccountKind::Google => Provider::Google,
        AccountKind::Microsoft => Provider::Microsoft,
        AccountKind::Imap { .. } | AccountKind::Pop => Provider::Other,
    }
}

/// Whether Mailbox can add this account from the other app without asking the person to check
/// its servers first.
pub fn can_import(found: &FoundAccount, existing: &[String]) -> bool {
    if is_added(found, existing) {
        return false;
    }
    match &found.kind {
        AccountKind::Pop => false,
        AccountKind::Google | AccountKind::Microsoft => true,
        AccountKind::Imap { .. } => imap_settings(found).is_ok(),
    }
}

fn is_added(found: &FoundAccount, existing: &[String]) -> bool {
    existing.iter().any(|own| {
        same_address(own, &found.address)
            || found
                .other_addresses
                .iter()
                .any(|other| same_address(own, other))
    })
}

/// The IMAP and SMTP settings of a found IMAP account. Servers without a known security mode
/// or a missing SMTP server need the person's check, which this wizard does not show, so they
/// are refused here.
pub fn imap_settings(found: &FoundAccount) -> Result<ImapSettings, String> {
    let AccountKind::Imap { imap, smtp } = &found.kind else {
        return Err("This account does not use IMAP.".into());
    };
    let smtp = smtp
        .as_ref()
        .ok_or_else(|| "The other app has no SMTP server for this account.".to_string())?;
    let imap_security = security_key(imap.security)
        .ok_or_else(|| "Check the server security in the other app.".to_string())?;
    let smtp_security = security_key(smtp.security)
        .ok_or_else(|| "Check the server security in the other app.".to_string())?;
    let user = if imap.user.trim().is_empty() {
        found.address.trim()
    } else {
        imap.user.trim()
    };
    manual_imap_settings(
        &imap.host,
        &imap.port.to_string(),
        imap_security,
        &smtp.host,
        &smtp.port.to_string(),
        smtp_security,
        user,
        true,
    )
}

fn security_key(security: Option<CoreSecurity>) -> Option<&'static str> {
    match security {
        Some(CoreSecurity::Tls) => Some("tls"),
        Some(CoreSecurity::StartTls) => Some("starttls"),
        None => None,
    }
}

/// The account name an import starts with: the other app's label when it is a name, else the
/// name from the address.
pub fn import_account_name(found: &FoundAccount) -> String {
    kept_label(&found.address, &found.label)
        .unwrap_or_else(|| state::account_name(provider_for(found), &found.address))
}

/// The other app's label when it is a usable, unique account name; when another account has
/// the label, the address keeps names apart.
pub fn unique_import_name(found: &FoundAccount, taken: &[String]) -> Option<String> {
    let label = kept_label(&found.address, &found.label)?;
    if taken
        .iter()
        .any(|name| name.trim().eq_ignore_ascii_case(label.trim()))
    {
        Some(found.address.trim().to_string())
    } else {
        Some(label)
    }
}

/// The name people see with the address, from the other app's display name.
pub fn import_sender_name(found: &FoundAccount) -> Option<String> {
    found
        .display_name
        .as_deref()
        .and_then(clean)
        .filter(|name| !same_address(name, &found.address))
}

/// Marks an imported row as added, so a later view of the same scan does not offer it again.
pub fn mark_import_added(rows: &mut [ScannerRow], key: &str) {
    for row in rows {
        for import in &mut row.imports {
            if import.key == key {
                import.addable = false;
                import.checked = false;
            }
        }
    }
}

/// The existing Mailbox addresses for [`map_scan`], from a Service's account list.
pub fn existing_addresses(accounts: &[mailbox_core::contract::model::Account]) -> Vec<String> {
    let mut existing = Vec::new();
    for account in accounts {
        existing.push(account.address.clone());
        existing.extend(
            account
                .identities
                .iter()
                .map(|identity| identity.address.email.clone()),
        );
    }
    existing
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailbox_migrate::{App, Install, Server, SignIn};

    fn server(host: &str, port: u16, security: Option<CoreSecurity>) -> Server {
        Server {
            host: host.into(),
            port,
            security,
            user: "ana@example.com".into(),
        }
    }

    fn found_imap(address: &str, security: Option<CoreSecurity>) -> FoundAccount {
        FoundAccount {
            address: address.into(),
            display_name: Some("Ana Lima".into()),
            label: "Work".into(),
            kind: AccountKind::Imap {
                imap: server("imap.example.com", 993, security),
                smtp: Some(server(
                    "smtp.example.com",
                    587,
                    Some(CoreSecurity::StartTls),
                )),
            },
            sign_in: SignIn::Password,
            other_addresses: Vec::new(),
        }
    }

    fn found_app(app: App, accounts: Vec<FoundAccount>) -> FoundApp {
        FoundApp {
            app,
            install: Install::Native,
            profile: "/tmp/profile".into(),
            profile_name: String::new(),
            accounts,
            problems: Vec::new(),
        }
    }

    #[test]
    fn map_scan_groups_profiles_and_marks_addable_rows() {
        let claws = App {
            id: "claws",
            name: "Claws Mail",
        };
        let added = found_imap("already@example.com", Some(CoreSecurity::Tls));
        let plain = found_imap("plain@example.com", None);
        let pop = FoundAccount {
            address: "pop@example.com".into(),
            display_name: None,
            label: "Old".into(),
            kind: AccountKind::Pop,
            sign_in: SignIn::Password,
            other_addresses: Vec::new(),
        };
        let google = FoundAccount {
            address: "ana@gmail.com".into(),
            display_name: None,
            label: "Gmail".into(),
            kind: AccountKind::Google,
            sign_in: SignIn::OAuth,
            other_addresses: Vec::new(),
        };
        let apps = vec![
            found_app(
                claws,
                vec![
                    found_imap("ana@example.com", Some(CoreSecurity::Tls)),
                    added,
                    plain,
                    pop,
                    google,
                ],
            ),
            found_app(
                claws,
                vec![found_imap("second@example.com", Some(CoreSecurity::Tls))],
            ),
        ];

        let scan = map_scan(&apps, &["Already@Example.com".into()]);
        assert_eq!(scan.rows.len(), 1);
        let row = &scan.rows[0];
        assert_eq!(row.key, "claws");
        assert_eq!(row.app, "Claws Mail");
        assert_eq!(row.profile_count, 2);
        assert_eq!(row.status, ScannerStatus::Found);
        assert_eq!(row.imports.len(), 6);
        assert_eq!(row.imports[0].key, "claws/0");
        assert_eq!(row.imports[0].kind, Provider::Other);
        assert!(row.imports[0].addable);
        assert!(!row.imports[1].addable, "already in Mailbox");
        assert!(!row.imports[2].addable, "plain-text server needs a check");
        assert!(!row.imports[3].addable, "POP is not read");
        assert_eq!(row.imports[4].kind, Provider::Google);
        assert!(row.imports[4].addable);
        assert_eq!(row.imports[5].key, "claws/5");
        assert!(row.imports[5].addable);
        assert_eq!(scan.targets.len(), 6);
        assert_eq!(scan.targets["claws/0"].found.address, "ana@example.com");
    }

    #[test]
    fn imap_settings_keep_the_other_apps_servers() {
        let settings =
            imap_settings(&found_imap("ana@example.com", Some(CoreSecurity::Tls))).unwrap();
        assert_eq!(settings.imap.host, "imap.example.com");
        assert_eq!(settings.imap.port, 993);
        assert_eq!(settings.smtp.host, "smtp.example.com");
        assert_eq!(settings.smtp.port, 587);
        assert_eq!(settings.user, "ana@example.com");
        assert!(settings.sent_copy);
        assert!(imap_settings(&found_imap("ana@example.com", None)).is_err());
    }

    #[test]
    fn names_come_from_the_label_and_display_name() {
        let found = found_imap("ana@example.com", Some(CoreSecurity::Tls));
        assert_eq!(import_account_name(&found), "Work");
        assert_eq!(import_sender_name(&found).as_deref(), Some("Ana Lima"));
        assert_eq!(
            unique_import_name(&found, &["work".into()]).as_deref(),
            Some("ana@example.com")
        );
        let mut no_label = found.clone();
        no_label.label = "ana@example.com".into();
        assert_eq!(import_account_name(&no_label), "Ana");
        let mut google = found.clone();
        google.kind = AccountKind::Google;
        google.label = String::new();
        assert_eq!(import_account_name(&google), "Google");
    }

    #[test]
    fn marking_added_clears_the_row() {
        let scan = map_scan(
            &[found_app(
                App {
                    id: "claws",
                    name: "Claws Mail",
                },
                vec![found_imap("ana@example.com", Some(CoreSecurity::Tls))],
            )],
            &[],
        );
        let mut rows = scan.rows;
        mark_import_added(&mut rows, "claws/0");
        assert!(!rows[0].imports[0].addable);
    }
}
