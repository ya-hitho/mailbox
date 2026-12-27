//! SeaMonkey: `profiles.ini` and each profile's prefs (`mozilla.rs`).

use super::mozilla;
use crate::client::{Base, Files, Location, MailClient, Profile};
use crate::found::{App, FoundAccount, Install};
use std::path::Path;

pub(super) struct SeaMonkey;

impl MailClient for SeaMonkey {
    fn app(&self) -> App {
        App {
            id: "seamonkey",
            name: "SeaMonkey",
        }
    }

    fn locations(&self) -> &'static [Location] {
        &[
            Location {
                install: Install::Native,
                base: Base::Home,
                path: ".mozilla/seamonkey",
            },
        ]
    }

    fn profiles(&self, dir: &Path, files: &mut Files) -> Vec<Profile> {
        mozilla::profiles(dir, files)
    }

    fn accounts(&self, profile: &Profile, files: &mut Files) -> Vec<FoundAccount> {
        mozilla::accounts(profile, files)
    }
}
