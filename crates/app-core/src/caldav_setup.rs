//! CalDAV account setup helpers shared by the app core and the QML bridge.

use mailbox_caldav::{Candidate, Discovery, Found as DavFound, Quirks};
use mailbox_core::contract::Error;
use mailbox_providers::{CalendarService, Profile};
use serde_json::{Value, json};

/// The CalDAV host of a provider profile, if its calendar is on CalDAV.
pub fn caldav_host(profile: &Profile) -> Option<&'static str> {
    match profile.calendar.as_ref()?.service {
        CalendarService::CalDav(url) => Some(url),
        _ => None,
    }
}

/// The calendar home of `address`: its own discovery first; when that finds no home, the
/// provider's CalDAV `host`. The provider's host decides about the password; its other failures
/// leave the address's own answer.
pub async fn find_home(
    discovery: &Discovery,
    address: &str,
    host: Option<&str>,
) -> mailbox_core::contract::Result<DavFound> {
    let found = discovery.find(address).await;
    match (found, host.and_then(Candidate::typed)) {
        (Ok(DavFound::Service(s)), _) => Ok(DavFound::Service(s)),
        (found, Some(hint)) => match discovery.connect(hint).await {
            Ok(DavFound::Service(s)) => Ok(DavFound::Service(s)),
            Err(e @ Error::Auth(_)) => Err(e),
            _ => found,
        },
        (found, None) => found,
    }
}

/// The CalDAV calendar's `discovered` facts: the server's quirks, under the field names of
/// `mailbox_caldav::Quirks`, for the backend to read back (docs/adr/0016 D2).
pub fn caldav_discovered(quirks: &Quirks) -> Value {
    json!({
        "quirks": {
            "one_get_at_a_time": quirks.one_get_at_a_time,
            "auth_error_for_missing": quirks.auth_error_for_missing,
            "multiget_omits_missing": quirks.multiget_omits_missing,
            "may_miss_deletions": quirks.may_miss_deletions,
        }
    })
}
