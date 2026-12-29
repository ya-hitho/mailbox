//! Pure account-name rules shared by the account migration and Mailbox files.

/// The other app's label as an account name: cleaned, and not when it is only the address.
pub fn kept_label(address: &str, label: &str) -> Option<String> {
    clean(label).filter(|l| !l.eq_ignore_ascii_case(address.trim()))
}

/// The longest name the import takes, in characters.
const MAX_NAME: usize = 80;

pub fn clean(text: &str) -> Option<String> {
    let text = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty() && text.chars().count() <= MAX_NAME).then_some(text)
}
