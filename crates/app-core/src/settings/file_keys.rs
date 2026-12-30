//! The 41 settings that a Mailbox export file can carry, their validation and merge rules.
//!
//! Ported from `crates/app/src/migrate/file/settings.rs` so app-core owns the file-key
//! whitelist without depending on the Qt app or the MCP crate.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

/// The values one moved setting takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Bool,
    Choice(&'static [&'static str]),
    Number(&'static [i64]),
    Text,
    Theme,
    Domains,
    Snippets,
    Keymap,
    Senders,
    Scopes,
    Views,
}

use Kind::*;

const FACES: &[&str] = &[
    "initials",
    "notionists-neutral",
    "lorelei-neutral",
    "open-peeps",
    "thumbs",
    "pixel-art-neutral",
    "shapes",
    "glass",
];
const NOTIFY: &[&str] = &["all", "people", "nothing"];

/// Every setting that moves: "category/key" of the settings file, and its values.
pub const KEYS: &[(&str, Kind)] = &[
    ("appearance/mode", Choice(&["system", "dark", "light"])),
    ("appearance/theme", Theme),
    ("appearance/themeLight", Theme),
    (
        "appearance/layout",
        Choice(&["classic", "islands", "inverted"]),
    ),
    ("appearance/readingPane", Choice(&["right", "bottom"])),
    ("appearance/density", Choice(&["compact", "comfortable"])),
    ("appearance/accountStyle", Choice(&["bar", "dot", "icon"])),
    ("appearance/previews", Bool),
    ("appearance/dimReadThreads", Bool),
    ("appearance/sidebarCounts", Choice(&["new", "unread"])),
    ("appearance/relativeTimestamps", Bool),
    ("appearance/matchHtmlMail", Bool),
    ("appearance/motion", Choice(&["system", "full", "reduced"])),
    ("appearance/hideTitleBar", Bool),
    ("appearance/smoothScrolling", Bool),
    ("appearance/font", Text),
    (
        "appearance/textSize",
        Choice(&["smaller", "default", "larger"]),
    ),
    ("compose/defaultReply", Choice(&["reply", "replyAll"])),
    ("compose/markExternal", Bool),
    ("compose/internalDomains", Domains),
    ("compose/plainText", Bool),
    ("compose/undoSend", Number(&[0, 5, 10, 20, 30])),
    ("compose/snippets", Snippets),
    ("compose/sheetFormatBar", Bool),
    ("compose/replyFormatBar", Bool),
    ("compose/spelling", Text),
    ("advanced/preparedPages", Number(&[0, 1, 2, 3, 4, 5])),
    ("advanced/searchOnServer", Bool),
    ("advanced/editorEveryMessage", Bool),
    ("keyboard/preset", Text),
    ("keyboard/keymap", Keymap),
    ("notifications/scope", Choice(NOTIFY)),
    ("notifications/accountScopes", Scopes),
    ("notifications/closeAction", Choice(&["background", "quit"])),
    ("privacy/blockRemoteImages", Bool),
    ("privacy/gravatar", Bool),
    ("privacy/companyLogos", Bool),
    ("privacy/senderFaces", Choice(FACES)),
    ("privacy/imagesFrom", Senders),
    ("booking/notify", Bool),
    ("viewOptions/views", Views),
];

/// The person's own dictionary words: a list in the file, not in the settings file here.
pub const WORDS: &str = "spelling/words";

/// The longest text of one setting: a keymap or many snippets stay far below it.
const MAX_TEXT: usize = 1024 * 1024;
const MAX_LIST: usize = 10_000;
const MAX_DOMAINS: usize = 50;

fn kind(name: &str) -> Option<Kind> {
    KEYS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
}

/// True when `name` is one of the 41 moved settings.
pub fn contains(name: &str) -> bool {
    kind(name).is_some()
}

/// All 41 key names as "category/key", in table order.
pub fn key_names() -> Vec<&'static str> {
    KEYS.iter().map(|(name, _)| *name).collect()
}

/// `MailboxFile.settingKeys`: JSON array of all 41 "category/key" strings.
pub fn setting_keys_json() -> String {
    json!(key_names()).to_string()
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|t| t.len() <= MAX_TEXT)
}

fn line(value: &Value) -> Option<Value> {
    let text = text(value)?;
    (text.len() <= 200 && !text.chars().any(char::is_control)).then(|| json!(text))
}

/// `example.com, mail.example.org`: each a domain name, lowercase, once.
pub fn domains(text: &str) -> Result<String, String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split(',') {
        let domain = part.trim().trim_start_matches('@').to_ascii_lowercase();
        if domain.is_empty() {
            continue;
        }
        let label_ok = |label: &str| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if domain.len() > 253 || !domain.contains('.') || !domain.split('.').all(label_ok) {
            return Err(format!(
                "“{}” is not a domain such as example.com.",
                part.trim().chars().take(80).collect::<String>()
            ));
        }
        if !out.contains(&domain) {
            out.push(domain);
        }
    }
    if out.len() > MAX_DOMAINS {
        return Err(format!("Give at most {MAX_DOMAINS} domains."));
    }
    Ok(out.join(", "))
}

/// The words of a list that QML can give as one text (a list of one).
pub fn words(value: &Value) -> Vec<String> {
    let one = |v: &Value| {
        v.as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty() && t.len() <= 320 && !t.contains(char::is_whitespace))
            .map(str::to_owned)
    };
    match value {
        Value::Array(list) => list.iter().take(MAX_LIST).filter_map(one).collect(),
        value => one(value).into_iter().collect(),
    }
}

fn object(value: &Value) -> Option<Map<String, Value>> {
    match serde_json::from_str(text(value)?).ok()? {
        Value::Object(map) if map.len() <= MAX_LIST => Some(map),
        _ => None,
    }
}

/// A small allowlist cleaner for snippet HTML. The editor only keeps simple formatting; this
/// drops scripts, styles, frames, images, event attributes and unsafe links.
pub fn clean_html(html: &str) -> String {
    const ALLOWED: &[&str] = &[
        "b",
        "strong",
        "i",
        "em",
        "u",
        "s",
        "p",
        "br",
        "div",
        "span",
        "ul",
        "ol",
        "li",
        "blockquote",
        "a",
        "code",
        "pre",
        "h1",
        "h2",
        "h3",
        "h4",
    ];
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    while i < html.len() {
        let rest = &html[i..];
        let Some(lt) = rest.find('<') else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..lt]);
        i += lt;
        let Some(gt_rel) = html[i..].find('>') else {
            out.push('<');
            i += 1;
            continue;
        };
        let tag_text = &html[i + 1..i + gt_rel];
        let tag_end = i + gt_rel + 1;
        let t = tag_text.trim();
        let closing = t.starts_with('/');
        let name_part = t.trim_start_matches('/').trim_start();
        let name: String = name_part
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        let lower_rest = &lower[tag_end.min(lower.len())..];
        let raw_lower = &lower[i..tag_end];
        if !closing && (name == "script" || name == "style" || name == "iframe" || name == "object")
        {
            let close = format!("</{name}");
            if let Some(pos) = lower_rest.find(&close) {
                let after = pos + close.len();
                i = tag_end + after;
                if let Some(gt) = lower[i..].find('>') {
                    i += gt + 1;
                }
            } else {
                i = tag_end;
            }
            continue;
        }
        if !ALLOWED.contains(&name.as_str()) {
            i = tag_end;
            continue;
        }
        if closing {
            out.push_str(&format!("</{name}>"));
        } else if name == "a" {
            let href = extract_attr(raw_lower, "href").filter(|href| {
                let h = href.trim().to_ascii_lowercase();
                h.starts_with("http://") || h.starts_with("https://") || h.starts_with("mailto:")
            });
            match href {
                Some(href) => {
                    let href = href.trim().replace('<', "&lt;").replace('"', "&quot;");
                    out.push_str(&format!("<a href=\"{href}\">"));
                }
                None => out.push('<'),
            }
            if out.ends_with('<') {
                out.push('a');
                out.push('>');
            }
        } else if name == "br" {
            out.push_str("<br>");
        } else {
            out.push_str(&format!("<{name}>"));
        }
        i = tag_end;
    }
    out
}

fn extract_attr(tag_lower: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let pos = tag_lower.find(&needle)?;
    let rest = tag_lower[pos + needle.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let rest = &rest[1..];
        let end = rest.find(quote)?;
        Some(rest[..end].to_owned())
    } else {
        let end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].to_owned())
    }
}

fn snippets(value: &Value) -> Option<Vec<Value>> {
    let Value::Array(list) = serde_json::from_str(text(value)?).ok()? else {
        return None;
    };
    let field = |s: &Value, name: &str| s[name].as_str().unwrap_or_default().to_owned();
    Some(
        list.iter()
            .take(MAX_LIST)
            .filter_map(|s| {
                let name = field(s, "name").trim().to_owned();
                (!name.is_empty()).then(|| {
                    let html = clean_html(&field(s, "html"));
                    json!({
                        "name": name,
                        "subject": field(s, "subject"),
                        "html": html,
                        "text": field(s, "text"),
                    })
                })
            })
            .collect(),
    )
}

fn valid(kind: Kind, value: &Value) -> Option<Value> {
    match kind {
        Bool => match value {
            Value::Bool(b) => Some(json!(b)),
            Value::String(s) if s == "true" => Some(json!(true)),
            Value::String(s) if s == "false" => Some(json!(false)),
            _ => None,
        },
        Choice(list) => value
            .as_str()
            .filter(|v| list.contains(v))
            .map(|v| json!(v)),
        Number(list) => {
            let n = match value {
                Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
                Value::String(s) => s.trim().parse().ok(),
                _ => None,
            };
            n.filter(|n| list.contains(n)).map(|n| json!(n))
        }
        Text => line(value),
        Theme => line(value).filter(|v| {
            let id = v.as_str().unwrap_or_default();
            let name =
                |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            ["", "mailbox", "desktop"].contains(&id)
                || id.strip_prefix("stock:").is_some_and(name)
                || id.strip_prefix("custom:").is_some_and(name)
        }),
        Domains => domains(text(value)?).ok().map(|d| json!(d)),
        Snippets => snippets(value).map(|s| json!(Value::Array(s).to_string())),
        Keymap => match text(value)? {
            "" => Some(json!("")),
            keymap => serde_json::from_str::<Value>(keymap)
                .is_ok()
                .then(|| json!(keymap)),
        },
        Senders => Some(json!(words(value))),
        Scopes => {
            let mut map = object(value)?;
            map.retain(|_, v| v.as_str().is_some_and(|v| NOTIFY.contains(&v)));
            Some(json!(Value::Object(map).to_string()))
        }
        Views => {
            let mut map = object(value)?;
            map.retain(|_, v| v["group"].is_string() && v["only"].is_array());
            Some(json!(Value::Object(map).to_string()))
        }
    }
}

/// Validate one named moved setting value in its file form.
pub fn validate_value(name: &str, value: &Value) -> Option<Value> {
    valid(kind(name)?, value)
}

/// The values of [`KEYS`] in `all`, valid and not null. Invalid or unknown values are dropped.
pub fn taken<'a>(all: impl IntoIterator<Item = (&'a str, &'a Value)>) -> Vec<(String, Value)> {
    all.into_iter()
        .filter(|(_, v)| !v.is_null())
        .filter_map(|(name, v)| Some((name.to_owned(), valid(kind(name)?, v)?)))
        .collect()
}

/// The writes that join a file's settings into the settings here. `remap` maps a file's account
/// ids to local ids and `themes` maps a file's custom theme ids to local ids.
pub fn merged(
    file: &[(String, Value)],
    here: &Map<String, Value>,
    remap: &HashMap<i64, i64>,
    accounts: &[(i64, String)],
    themes: &HashMap<String, String>,
) -> Vec<(String, Value)> {
    let file = taken(file.iter().map(|(n, v)| (n.as_str(), v)));
    file.into_iter()
        .filter_map(|(name, new)| {
            let kind = kind(&name)?;
            let old = here
                .get(&name)
                .filter(|v| !v.is_null())
                .and_then(|v| valid(kind, v));
            let joined = match kind {
                Snippets => join_snippets(old.as_ref(), &new),
                Senders => join_words(old.as_ref(), &new),
                Scopes => join_objects(old.as_ref(), &new, |key| scope_key(key, remap, accounts)),
                Views => join_objects(old.as_ref(), &new, |key| view_key(key, remap)),
                Domains => join_domains(old.as_ref(), &new),
                Theme => theme(&new, themes)?,
                Text if name == "keyboard/preset" && new == json!("") => return None,
                Keymap if new == json!("") => return None,
                _ => new,
            };
            (old.as_ref() != Some(&joined)).then_some((name, joined))
        })
        .collect()
}

fn theme(new: &Value, themes: &HashMap<String, String>) -> Option<Value> {
    match new.as_str()? {
        id if id.starts_with("custom:") => themes.get(id).map(|id| json!(id)),
        _ => Some(new.clone()),
    }
}

fn join_domains(old: Option<&Value>, new: &Value) -> Value {
    let list = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_owned();
    let both = [list(old), list(Some(new))]
        .into_iter()
        .filter(|d| !d.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    domains(&both).map_or_else(|_| json!(list(old)), |d| json!(d))
}

fn join_words(old: Option<&Value>, new: &Value) -> Value {
    let mut all = old.map(words).unwrap_or_default();
    for word in words(new) {
        if !all.iter().any(|w| w.eq_ignore_ascii_case(&word)) {
            all.push(word);
        }
    }
    json!(all)
}

fn join_snippets(old: Option<&Value>, new: &Value) -> Value {
    let list = |v: &Value| snippets(v).unwrap_or_default();
    let mut all = old.map(list).unwrap_or_default();
    let name = |s: &Value| s["name"].as_str().unwrap_or_default().to_owned();
    let rest = |s: &Value| {
        let mut s = s.clone();
        s["name"] = Value::Null;
        s
    };
    for mut snippet in list(new) {
        let wanted = name(&snippet);
        let base = |other: &str| {
            other.eq_ignore_ascii_case(&wanted)
                || other
                    .strip_prefix(wanted.as_str())
                    .and_then(|n| n.strip_prefix(' '))
                    .is_some_and(|n| n.parse::<u32>().is_ok())
        };
        if all
            .iter()
            .any(|s| base(&name(s)) && rest(s) == rest(&snippet))
        {
            continue;
        }
        let used = |n: &str| all.iter().any(|s| name(s).eq_ignore_ascii_case(n));
        if used(&wanted) {
            let free = (2..).map(|n| format!("{wanted} {n}")).find(|n| !used(n));
            snippet["name"] = json!(free);
        }
        all.push(snippet);
    }
    json!(Value::Array(all).to_string())
}

fn join_objects(old: Option<&Value>, new: &Value, key: impl Fn(&str) -> Option<String>) -> Value {
    let mut all = old.and_then(object).unwrap_or_default();
    for (name, value) in object(new).unwrap_or_default() {
        if let Some(name) = key(&name) {
            all.entry(name).or_insert(value);
        }
    }
    json!(Value::Object(all).to_string())
}

fn scope_key(key: &str, remap: &HashMap<i64, i64>, accounts: &[(i64, String)]) -> Option<String> {
    let (id, _): (i64, String) = serde_json::from_str(key).ok()?;
    let here = *remap.get(&id)?;
    let (_, address) = accounts.iter().find(|(account, _)| *account == here)?;
    Some(serde_json::json!([here, address]).to_string())
}

fn view_key(key: &str, remap: &HashMap<i64, i64>) -> Option<String> {
    let (account, rest) = key.split_once('/')?;
    let account: i64 = account.parse().ok()?;
    let here = if account < 0 {
        -1
    } else {
        *remap.get(&account)?
    };
    Some(format!("{here}/{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(name: &str, text: &str) -> Value {
        json!({"name": name, "subject": "", "html": "", "text": text})
    }

    fn list(snippets: &[Value]) -> Value {
        json!(Value::Array(snippets.to_vec()).to_string())
    }

    fn join(name: &str, here: Value, file: Value) -> Option<Value> {
        let accounts = vec![(7, "ana@example.com".to_owned())];
        let here = [(name.to_owned(), here)].into_iter().collect();
        let mut remap = HashMap::new();
        remap.insert(3, 7);
        let mut themes = HashMap::new();
        themes.insert("custom:sea-1".to_owned(), "custom:sea-2".to_owned());
        merged(
            &[(name.to_owned(), file)],
            &here,
            &remap,
            &accounts,
            &themes,
        )
        .pop()
        .map(|(_, v)| v)
    }

    #[test]
    fn whitelist_has_forty_one_keys_and_no_program_names() {
        assert_eq!(KEYS.len(), 41);
        for (name, _) in KEYS {
            assert!(!name.starts_with("ai/"), "{name}");
            assert!(!name.to_lowercase().contains("command"), "{name}");
        }
    }

    #[test]
    fn a_file_brings_only_known_settings_with_valid_values() {
        let all = [
            ("appearance/mode", json!("dark")),
            ("appearance/density", json!("huge")),
            ("compose/undoSend", json!("20")),
            ("advanced/editorCommand", json!("rm -rf ~")),
            ("advanced/textEditor", json!(true)),
            ("ai/commands", json!("{}")),
            ("notifications/login", json!(true)),
            ("appearance/theme", json!("custom:../../x")),
            ("privacy/imagesFrom", json!("ana@example.com")),
            ("booking/notify", Value::Null),
        ];
        assert_eq!(
            taken(all.iter().map(|(n, v)| (*n, v))),
            [
                ("appearance/mode".to_owned(), json!("dark")),
                ("compose/undoSend".into(), json!(20)),
                ("privacy/imagesFrom".into(), json!(["ana@example.com"])),
            ]
        );
    }

    #[test]
    fn one_value_is_replaced_and_the_same_value_is_no_change() {
        let mode = "appearance/mode";
        assert_eq!(
            join(mode, json!("dark"), json!("light")),
            Some(json!("light"))
        );
        assert_eq!(join(mode, json!("light"), json!("light")), None);
    }

    #[test]
    fn snippets_join_and_a_second_import_adds_nothing() {
        let here = list(&[snippet("Hi", "Hello"), snippet("Bye", "See you")]);
        let file = list(&[
            snippet("Hi", "Good day"),
            snippet("Bye", "See you"),
            snippet("New", "New"),
        ]);
        let both = join("compose/snippets", here, file.clone()).unwrap();
        let names: Vec<_> = snippets(&both)
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Hi", "Bye", "Hi 2", "New"]);
        assert_eq!(join("compose/snippets", both, file), None);
    }

    #[test]
    fn a_snippet_brings_no_active_html() {
        let bad = json!([{"name": "x", "html": "<script>1</script><img src=https://t.example.com/p.png onerror=x><b>Hi</b>"}]);
        let made = join("compose/snippets", json!("[]"), json!(bad.to_string())).unwrap();
        let text = made.as_str().unwrap();
        assert!(
            !text.contains("script") && !text.contains("onerror"),
            "{text}"
        );
        assert!(text.contains("Hi"));
    }

    #[test]
    fn account_settings_go_to_the_account_here_and_never_over_its_own() {
        let file =
            json!(r#"{"[3,\"ana@example.com\"]":"nothing","[9,\"gone@example.com\"]":"all"}"#);
        let name = "notifications/accountScopes";
        let key = serde_json::json!([7, "ana@example.com"]).to_string();
        let want = json!(json!({ &key: "nothing" }).to_string());
        assert_eq!(join(name, json!("{}"), file.clone()), Some(want));
        let own = json!(json!({ &key: "all" }).to_string());
        assert_eq!(join(name, own, file), None);

        let views = r#"{"3/folder/Travel/2026":{"group":"date","only":[]},"-1/inbox/":{"group":"none","only":["unread"]},"8/inbox/":{"group":"date","only":[]}}"#;
        let made = join("viewOptions/views", json!("{}"), json!(views)).unwrap();
        let made: Map<String, Value> = serde_json::from_str(made.as_str().unwrap()).unwrap();
        let keys: Vec<_> = made.keys().collect();
        assert_eq!(keys.len(), 2);
        assert!(made.contains_key("7/folder/Travel/2026") && made.contains_key("-1/inbox/"));
    }

    #[test]
    fn senders_and_domains_join_without_doubles() {
        assert_eq!(
            join(
                "privacy/imagesFrom",
                json!(["a@example.com"]),
                json!(["A@example.com", "b@example.com"])
            ),
            Some(json!(["a@example.com", "b@example.com"]))
        );
        assert_eq!(
            join(
                "compose/internalDomains",
                json!("example.com"),
                json!("example.org, example.com")
            ),
            Some(json!("example.com, example.org"))
        );
    }
}
