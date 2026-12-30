use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use mailbox_app_core::profile::{LockError, ProfileLock};
use mailbox_app_core::settings::*;
use serde_json::{Value as JsonValue, json};
use tempfile::TempDir;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/settings");

fn fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(FIXTURES).join(name)).unwrap()
}

struct Env {
    dir: TempDir,
    lock: ProfileLock,
    store: SettingsStore,
    path: PathBuf,
}

fn open_bytes(bytes: &[u8]) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.conf");
    fs::write(&path, bytes).unwrap();
    let lock = ProfileLock::acquire(dir.path()).unwrap();
    let store = SettingsStore::open(&path, &lock).unwrap();
    Env {
        dir,
        lock,
        store,
        path,
    }
}

fn open_empty() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.conf");
    let lock = ProfileLock::acquire(dir.path()).unwrap();
    let store = SettingsStore::open(&path, &lock).unwrap();
    Env {
        dir,
        lock,
        store,
        path,
    }
}

fn open_fixture(name: &str) -> Env {
    open_bytes(&fixture(name))
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap()
}

#[test]
fn old_app_fixture_round_trips_and_canonical_rewrite_is_byte_identical() {
    let bytes = fixture("old-app-settings.conf");
    let env = open_fixture("old-app-settings.conf");
    let store = &env.store;

    assert_eq!(store.get(ADVANCED_EDITOR_COMMAND), "hx %F");
    assert!(store.get(ADVANCED_EDITOR_EVERY_MESSAGE));
    assert_eq!(store.get(ADVANCED_PREPARED_PAGES), 3);
    assert!(!store.get(ADVANCED_SEARCH_ON_SERVER));
    assert!(store.get(ADVANCED_TEXT_EDITOR));

    assert_eq!(store.get(AI_BACKEND), "codex");
    assert_eq!(store.get(AI_COMMANDS), json!({"codex": "my-codex run"}));
    assert!(store.get(AI_ENABLED));
    assert_eq!(store.get(AI_MODEL), "example-model");
    assert_eq!(store.get(AI_TOOL), "");

    assert_eq!(store.get(APPEARANCE_ACCOUNT_STYLE), "dot");
    assert_eq!(store.get(APPEARANCE_DENSITY), "comfortable");
    assert!(store.get(APPEARANCE_DIM_READ_THREADS));
    assert_eq!(store.get(APPEARANCE_FONT), "IBM Plex Sans");
    assert!(!store.get(APPEARANCE_HIDE_TITLE_BAR));
    assert_eq!(store.get(APPEARANCE_LAYOUT), "islands");
    assert!(store.get(APPEARANCE_MATCH_HTML_MAIL));
    assert_eq!(store.get(APPEARANCE_MODE), "light");
    assert_eq!(store.get(APPEARANCE_MOTION), "reduced");
    assert!(!store.get(APPEARANCE_PREVIEWS));
    assert_eq!(store.get(APPEARANCE_READING_PANE), "bottom");
    assert!(!store.get(APPEARANCE_RELATIVE_TIMESTAMPS));
    assert_eq!(store.get(APPEARANCE_SIDEBAR_COUNTS), "unread");
    assert!(store.get(APPEARANCE_SMOOTH_SCROLLING));
    assert_eq!(store.get(APPEARANCE_TEXT_SIZE), "default");
    assert_eq!(store.get(APPEARANCE_THEME), "mailbox");
    assert_eq!(store.get(APPEARANCE_THEME_LIGHT), "");

    assert!(!store.get(BOOKING_NOTIFY));
    assert_eq!(store.get(CALENDAR_OPEN_GROUPS), json!(["a:1"]));
    assert_eq!(store.get(COMPOSE_DEFAULT_REPLY), "replyAll");
    assert_eq!(
        store.get(COMPOSE_INTERNAL_DOMAINS),
        "example.com, mail.example.org"
    );
    assert_eq!(store.get(COMPOSE_LAST_FROM), "ana@example.com");
    assert!(store.get(COMPOSE_MARK_EXTERNAL));
    assert!(!store.get(COMPOSE_PLAIN_TEXT));
    assert!(store.get(COMPOSE_REPLY_FORMAT_BAR));
    assert!(store.get(COMPOSE_SHEET_FORMAT_BAR));
    assert_eq!(
        store.get(COMPOSE_SNIPPETS),
        json!([{"name":"Intro","subject":"Hello","html":"<b>Hi {first_name}</b>","text":"Hi {first_name}"}])
    );
    assert_eq!(store.get(COMPOSE_SPELLING), "en_US");
    assert_eq!(store.get(COMPOSE_UNDO_SEND), 10);

    let marks = store.get(COUNTS_MARKS);
    assert_eq!(
        marks.get("[1,\"ana@example.com\"]"),
        Some(&Variant::Int(1765000000))
    );
    assert_eq!(
        marks.get("[2,\"bo@example.com\"]"),
        Some(&Variant::Int(1765000100))
    );

    assert_eq!(store.get(KEYBOARD_PRESET), "default");
    assert_eq!(
        store.get(KEYBOARD_KEYMAP),
        json!({"version": 1, "bindings": []})
    );
    assert!(store.get(LAST_SHOWN_THEME_DARK));
    assert_eq!(
        store.get(LAST_SHOWN_THEME_PALETTES),
        json!({"light":{"id":"mailbox","palette":{"canvas":"oklch(0.98 0 0)"}}})
    );

    assert_eq!(
        store.get(NOTIFICATIONS_ACCOUNT_SCOPES),
        json!({"[1,\"ana@example.com\"]": "nothing"})
    );
    assert_eq!(store.get(NOTIFICATIONS_CLOSE_ACTION), "quit");
    assert!(store.get(NOTIFICATIONS_EXPLAINED_BACKGROUND));
    assert!(!store.get(NOTIFICATIONS_EXPLAINED_DENIAL));
    assert!(!store.get(NOTIFICATIONS_LOGIN));
    assert_eq!(store.lookup("notifications", "muted"), Lookup::Invalid);
    assert!(store.get(NOTIFICATIONS_PEOPLE));
    assert_eq!(store.get(NOTIFICATIONS_SCOPE), "all");
    assert_eq!(store.get(NOTIFICATIONS_VERSION), 3);

    assert!(!store.get(PRIVACY_BLOCK_REMOTE_IMAGES));
    assert!(store.get(PRIVACY_COMPANY_LOGOS));
    assert!(store.get(PRIVACY_GRAVATAR));
    assert_eq!(
        store.get(PRIVACY_IMAGES_FROM),
        vec!["ana@example.com", "two words@example.com"]
    );
    assert_eq!(store.get(PRIVACY_SENDER_FACES), "notionists-neutral");

    assert_eq!(
        store.get(SEARCH_RECENT),
        json!([{"chips":["from:ana@example.com"],"text":"café; #hash = eq \\ line\nbreak","names":["ana@example.com"]}])
    );
    assert!(store.get(SIGNATURE_AI_TIP_HIDDEN));
    assert_eq!(
        store.get(VIEW_OPTIONS_VIEWS),
        json!({
            "-1/inbox/":{"group":"date","only":["unread"]},
            "1/folder/Travel":{"group":"account","only":["files","people"]}
        })
    );

    assert!(!store.get(WINDOW_FULL_VIEW));
    let mailbox = store.get(WINDOW_LAST_MAILBOX);
    assert_eq!(mailbox.get("account"), Some(&Variant::Int(1)));
    assert_eq!(
        mailbox.get("address"),
        Some(&Variant::String("ana@example.com".into()))
    );
    assert_eq!(mailbox.get("key"), Some(&Variant::String("inbox".into())));
    assert_eq!(
        mailbox.get("folder"),
        Some(&Variant::String("Travel".into()))
    );
    assert_eq!(store.get(WINDOW_LIST_HEIGHT), 512.0);
    assert_eq!(store.get(WINDOW_LIST_WIDTH), 360.5);
    assert!(!store.get(WINDOW_MAXIMIZED));
    assert_eq!(
        store.get(WINDOW_NORMAL_BOUNDS),
        RectF::new(40.0, 50.0, 1280.0, 800.0)
    );
    assert_eq!(store.get(WINDOW_OPEN_ACCOUNTS), json!({"1": true}));
    assert!(!store.get(WINDOW_PANE_OPEN));
    assert!(!store.get(WINDOW_SIDEBAR_EXPANDED));
    assert_eq!(store.get(WINDOW_SIDEBAR_WIDTH), 276.5);

    // Nothing changed: flush writes nothing.
    assert_eq!(store.revision(), 0);
    store.flush().unwrap();
    assert_eq!(read(&env.path), bytes);

    // Force a real write, then put the value back: canonical bytes equal the fixture.
    assert!(store.set(ADVANCED_EDITOR_COMMAND, "other".into()).unwrap());
    store.flush().unwrap();
    assert_ne!(read(&env.path), bytes);
    assert!(store.set(ADVANCED_EDITOR_COMMAND, "hx %F".into()).unwrap());
    store.flush().unwrap();
    assert_eq!(read(&env.path), bytes);

    let _ = env.lock;
    let _ = env.dir;
}

#[test]
fn writer_golden_escaping_matches_qt_chars_fixture() {
    let env = open_empty();
    let store = &env.store;
    let values: &[(&str, &str)] = &[
        ("plain", "abc"),
        ("space", "a b"),
        ("two_lead", "  lead"),
        ("two_trail", "trail  "),
        ("only_space", " "),
        ("empty", ""),
        ("tab", "\t"),
        ("newline", "\n"),
        ("cr", "\r"),
        ("crlf", "\r\n"),
        ("quote", "\""),
        ("quoted_mid", "a\"b"),
        ("quote_start", "\"start"),
        ("apostrophe", "'"),
        ("semi", ";"),
        ("semi_mid", "a;b"),
        ("semi_end", "ab;"),
        ("hash", "#"),
        ("hash_mid", "a#b"),
        ("hash_start", "#abc"),
        ("eq", "="),
        ("eq_mid", "a=b"),
        ("comma", ","),
        ("comma_mid", "a,b"),
        ("backslash", "\\"),
        ("backslash_mid", "a\\b"),
        ("dollar", "$HOME"),
        ("percent", "%20"),
        ("bracket", "[x]"),
        ("brace", "{x}"),
        ("colon", "a:b"),
        ("at", "@abc"),
        ("at_at", "@@abc"),
        ("looks_invalid", "@Invalid()"),
        ("looks_variant", "@Variant(x)"),
        ("nul_like", "a\\0b"),
        ("ctrl01", "\u{1}"),
        ("ctrl7f", "\u{7f}"),
        ("unicode", "café 日本語 😀"),
        ("emoji", "😀"),
        ("list_of_comma", "a,b"),
        ("slash", "a/b"),
        ("dot", "a.b"),
    ];
    for (key, value) in values {
        store.set_raw_text("values", key, value).unwrap();
    }
    store.set_raw_text("group with space", "key", "v").unwrap();
    store
        .set_raw_text("group;hash#eq=test", "key", "v")
        .unwrap();
    store.set_raw_text("group/slash", "k", "v").unwrap();
    let keys: &[(&str, &str)] = &[
        ("with space", "v"),
        ("with;semi", "v"),
        ("with#hash", "v"),
        ("with=eq", "v"),
        ("with[bracket]", "v"),
        ("with%percent", "v"),
        ("with\"quote", "v"),
        ("with\\backslash", "v"),
        ("with/slash", "v"),
        ("with@at", "v"),
    ];
    for (key, value) in keys {
        store.set_raw_text("keys", key, value).unwrap();
    }
    store.flush().unwrap();
    assert_eq!(read(&env.path), fixture("escaping.conf"));
}

#[test]
fn writer_golden_kinds_order_and_removal() {
    let env = open_empty();
    let store = &env.store;
    store.set_raw_text("appearance", "mode", "dark").unwrap();
    store.set(APPEARANCE_PREVIEWS, true).unwrap();
    store.set(APPEARANCE_HIDE_TITLE_BAR, false).unwrap();
    store.set(ADVANCED_PREPARED_PAGES, 3).unwrap();
    store.set(WINDOW_SIDEBAR_WIDTH, 260.5).unwrap();
    store
        .set(WINDOW_NORMAL_BOUNDS, RectF::new(40.0, 50.0, 1280.0, 800.0))
        .unwrap();
    let mut map = BTreeMap::new();
    map.insert("folder".into(), Variant::String(String::new()));
    map.insert("account".into(), Variant::Int(3));
    map.insert("address".into(), Variant::String("ana@example.com".into()));
    map.insert("key".into(), Variant::String("inbox".into()));
    store.set(WINDOW_LAST_MAILBOX, map).unwrap();
    store
        .set(
            PRIVACY_IMAGES_FROM,
            vec!["ana@example.com".into(), "two words@example.com".into()],
        )
        .unwrap();
    store.set(COMPOSE_SNIPPETS, json!([{"name":"Hi"}])).unwrap();
    store.set_raw_text("future", "keep", "yes").unwrap();
    store.flush().unwrap();

    let text = String::from_utf8(read(&env.path)).unwrap();
    assert!(text.starts_with("[advanced]\npreparedPages=3\n\n[appearance]\n"));
    assert!(text.contains("\n[future]\nkeep=yes\n"));
    assert!(text.contains("\n[window]\nlastMailbox=@Variant("));
    assert!(text.contains("normalBounds=@Variant(\\0\\0\\0\\x14@D"));
    assert!(text.contains("sidebarWidth=260.5\n"));
    assert!(text.contains("\n[privacy]\nimagesFrom=ana@example.com, two words@example.com\n"));
    assert!(text.contains("\n[compose]\nsnippets=[{\\\"name\\\":\\\"Hi\\\"}]\n"));
    assert!(text.ends_with("sidebarWidth=260.5\n") || text.contains("sidebarWidth=260.5\n"));
    assert!(!text.contains("[appearance]\npreviews=true")); // default was not written
    assert!(text.contains("hideTitleBar=false"));

    // A list with a trailing empty item matches Qt's trailing separator space.
    store
        .set(
            PRIVACY_IMAGES_FROM,
            vec![
                "alpha".into(),
                "two words".into(),
                "semi;colon".into(),
                "quote\"here".into(),
                "line\nbreak".into(),
                String::new(),
            ],
        )
        .unwrap();
    store.flush().unwrap();
    let text = String::from_utf8(read(&env.path)).unwrap();
    assert!(
        text.contains(
            "imagesFrom=alpha, two words, \"semi;colon\", quote\\\"here, line\\nbreak, \n"
        )
    );

    // Empty list writes @Invalid(); removing deletes the line and an empty section.
    store
        .set(PRIVACY_IMAGES_FROM, Vec::<String>::new())
        .unwrap();
    store.flush().unwrap();
    let text = String::from_utf8(read(&env.path)).unwrap();
    assert!(text.contains("[privacy]\nimagesFrom=@Invalid()\n"));
    store.set_raw_text("future", "keep", "yes").unwrap();
    store.remove("future", "keep").unwrap();
    store.flush().unwrap();
    let text = String::from_utf8(read(&env.path)).unwrap();
    assert!(!text.contains("[future]"));
    assert!(!text.contains("keep=yes"));
}

#[test]
fn qt_qsettings_fixture_canonical_rewrite_is_byte_identical() {
    let bytes = fixture("qt-qsettings.conf");
    let env = open_fixture("qt-qsettings.conf");
    assert!(env.store.set(WINDOW_MAXIMIZED, true).unwrap());
    env.store.flush().unwrap();
    assert!(env.store.set(WINDOW_MAXIMIZED, false).unwrap());
    env.store.flush().unwrap();
    assert_eq!(read(&env.path), bytes);
    let _ = (env.lock, env.dir);
}

#[test]
fn unknown_global_and_general_entries_are_preserved_and_comments_drop() {
    let source = concat!(
        "# a comment\n",
        "top=value\n",
        "other = spaced ; inline\n",
        "[%General]\n",
        "gg=group\n",
        "[future]\n",
        "unknown=keep me\n",
        "weird=@Variant(\\0\\0\\0\\x7f\\0\\0\\0\\tQJSValue)\n",
        "rect=@Rect(10 20 1280 800)\n",
        "[appearance]\n",
        "; comment\n",
        "mode=dark\n",
    );
    let env = open_bytes(source.as_bytes());
    let store = &env.store;
    assert_eq!(
        store.lookup("", "top"),
        Lookup::Value(SettingValue::Text("value".into()))
    );
    assert_eq!(
        store.lookup("", "other"),
        Lookup::Value(SettingValue::Text("spaced".into()))
    );
    assert_eq!(
        store.lookup("General", "gg"),
        Lookup::Value(SettingValue::Text("group".into()))
    );
    assert_eq!(
        store.lookup("future", "unknown"),
        Lookup::Value(SettingValue::Text("keep me".into()))
    );
    assert!(matches!(
        store.lookup("future", "weird"),
        Lookup::Value(SettingValue::Opaque(_))
    ));
    assert_eq!(
        store.lookup("future", "rect"),
        Lookup::Value(SettingValue::RectF(RectF::new(10.0, 20.0, 1280.0, 800.0)))
    );
    let weird_token = store.get_raw_text("future", "weird").unwrap();
    let rect_token = store.get_raw_text("future", "rect").unwrap();

    store.set(APPEARANCE_MODE, "light".into()).unwrap();
    store.flush().unwrap();
    let text = String::from_utf8(read(&env.path)).unwrap();
    assert!(!text.contains("comment"));
    assert!(text.starts_with("[General]\nother=spaced\ntop=value\n\n[%General]\ngg=group\n\n[appearance]\nmode=light\n\n[future]\n"));
    assert!(text.contains(&format!("weird={weird_token}\n")));
    assert!(text.contains(&format!("rect={rect_token}\n")));
    assert!(text.contains("rect=@Rect(10 20 1280 800)\n"));
    assert!(text.contains("unknown=keep me\n"));

    // Unknown entries survive a reopen.
    drop(env.store);
    let reopened = SettingsStore::open(&env.path, &env.lock).unwrap();
    assert!(matches!(
        reopened.lookup("future", "weird"),
        Lookup::Value(SettingValue::Opaque(_))
    ));
    assert_eq!(
        reopened.get_raw_text("future", "rect").as_deref(),
        Some("@Rect(10 20 1280 800)")
    );
    let _ = env.dir;
}

#[test]
fn parsing_handles_missing_empty_bom_crlf_duplicates_malformed_and_escapes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.conf");
    let lock = ProfileLock::acquire(dir.path()).unwrap();
    let store = SettingsStore::open(&path, &lock).unwrap();
    assert_eq!(store.get(APPEARANCE_MODE), "system");
    assert!(!path.exists());
    store.flush().unwrap();
    assert!(!path.exists());

    let empty = open_bytes(b"");
    assert_eq!(empty.store.get(APPEARANCE_MODE), "system");
    empty.store.flush().unwrap();
    assert_eq!(read(&empty.path), b"");
    let _ = (empty.lock, empty.dir);

    let bom = open_fixture("read-bom-crlf.conf");
    assert_eq!(bom.store.get(APPEARANCE_MODE), "dark");
    assert!(!bom.store.get(APPEARANCE_PREVIEWS));
    assert_eq!(bom.store.get(COMPOSE_UNDO_SEND), 20);
    assert_eq!(bom.store.get(COMPOSE_SNIPPETS), json!([{"a": "b;c"}]));
    let _ = (bom.lock, bom.dir);

    let dups = open_fixture("read-comments-dups.conf");
    assert_eq!(dups.store.get_raw_text("B", "k"), Some("2".into()));
    assert_eq!(
        dups.store.lookup("A", "x"),
        Lookup::Value(SettingValue::Text("quoted; value".into()))
    );
    assert_eq!(
        dups.store.lookup("A", "y"),
        Lookup::Value(SettingValue::Text("raw # hash # inline".into()))
    );
    assert_eq!(
        dups.store.lookup("A", "z"),
        Lookup::Value(SettingValue::Text("value".into()))
    );
    assert_eq!(
        dups.store.lookup("A", "empty"),
        Lookup::Value(SettingValue::Text(String::new()))
    );
    assert_eq!(
        dups.store.lookup("", "weird"),
        Lookup::Value(SettingValue::Text("1".into()))
    );
    let _ = (dups.lock, dups.dir);

    let global = open_fixture("read-global.conf");
    assert_eq!(
        global.store.lookup("", "top"),
        Lookup::Value(SettingValue::Text("value".into()))
    );
    assert_eq!(
        global.store.lookup("", "other"),
        Lookup::Value(SettingValue::Text("spaced".into()))
    );
    assert_eq!(
        global.store.lookup("", "ingeneral"),
        Lookup::Value(SettingValue::Text("yes".into()))
    );
    let _ = (global.lock, global.dir);

    let ws = open_fixture("read-section-ws.conf");
    assert_eq!(ws.store.get(APPEARANCE_MODE), "dark");
    assert!(ws.store.get(APPEARANCE_PREVIEWS));
    assert_eq!(
        ws.store.lookup("", "g"),
        Lookup::Value(SettingValue::Text("1".into()))
    );
    assert_eq!(
        ws.store.lookup("General", "gg"),
        Lookup::Value(SettingValue::Text("2".into()))
    );
    assert_eq!(
        ws.store.lookup("", "x"),
        Lookup::Value(SettingValue::Text("1".into()))
    );
    let _ = (ws.lock, ws.dir);

    let no_section = open_fixture("read-no-section.conf");
    assert_eq!(
        no_section.store.lookup("", "foo"),
        Lookup::Value(SettingValue::Text("bar".into()))
    );
    assert_eq!(
        no_section.store.lookup("", "other"),
        Lookup::Value(SettingValue::Text("two words".into()))
    );
    let _ = (no_section.lock, no_section.dir);

    let malformed = open_fixture("read-malformed-lines.conf");
    assert_eq!(malformed.store.get(APPEARANCE_MODE), "dark");
    assert!(!malformed.store.warnings().is_empty());
    let _ = (malformed.lock, malformed.dir);

    let malformed2 = open_fixture("read-malformed2.conf");
    assert_eq!(
        malformed2.store.lookup("appearance", "key11"),
        Lookup::Value(SettingValue::Text(" edge ".into()))
    );
    assert_eq!(
        malformed2.store.lookup("appearance", "key12"),
        Lookup::Value(SettingValue::Text("edge".into()))
    );
    let _ = (malformed2.lock, malformed2.dir);

    let escapes = open_fixture("read-escapes.conf");
    assert_eq!(
        escapes.store.lookup("e", "a"),
        Lookup::Value(SettingValue::Text("\n\t\r\\\"\u{1f}\0".into()))
    );
    assert_eq!(
        escapes.store.lookup("e", "b"),
        Lookup::Value(SettingValue::Text("line\nbreak".into()))
    );
    assert_eq!(
        escapes.store.lookup("e", "c"),
        Lookup::Value(SettingValue::Text("back\\slash".into()))
    );
    assert_eq!(
        escapes.store.lookup("e", "d"),
        Lookup::Value(SettingValue::Text("quote\"mid".into()))
    );
    assert_eq!(
        escapes.store.lookup("e", "e"),
        Lookup::Value(SettingValue::Text("unknownqescape".into()))
    );
    assert_eq!(
        escapes.store.lookup("e", "f"),
        Lookup::Value(SettingValue::Text("quoted value".into()))
    );
    assert_eq!(
        escapes.store.lookup("e", "g"),
        Lookup::Value(SettingValue::Text(String::new()))
    );
    assert_eq!(
        escapes.store.lookup("e", "h"),
        Lookup::Value(SettingValue::Text("quoted with edge".into()))
    );
    let _ = (escapes.lock, escapes.dir);

    let invalid_utf8 = open_bytes(b"[appearance]\nmode=\xff\xfe\nkey=ok\n");
    assert!(!invalid_utf8.store.warnings().is_empty());
    assert!(matches!(
        invalid_utf8.store.lookup("appearance", "key"),
        Lookup::Value(_)
    ));
    let _ = (invalid_utf8.lock, invalid_utf8.dir);

    let dir_path = tempfile::tempdir().unwrap();
    let lock = ProfileLock::acquire(dir_path.path()).unwrap();
    let bug = SettingsStore::open(dir_path.path(), &lock);
    assert!(matches!(bug, Err(SettingsError::Io { .. })));
}

#[test]
fn defaults_are_read_without_creating_or_dirtying_the_file() {
    let env = open_empty();
    let store = &env.store;
    for meta in SCHEMA_ALL_FOR_TEST {
        let read_ok = match meta.kind {
            SettingKind::Bool => {
                let key =
                    SettingKey::<bool>::new(meta.category, meta.name, meta.kind, meta.default);
                store.get(key) == <bool as SettingType>::from_default(meta.default)
            }
            SettingKind::I64 => {
                let key = SettingKey::<i64>::new(meta.category, meta.name, meta.kind, meta.default);
                store.get(key) == <i64 as SettingType>::from_default(meta.default)
            }
            SettingKind::F64 => {
                let key = SettingKey::<f64>::new(meta.category, meta.name, meta.kind, meta.default);
                store.get(key) == <f64 as SettingType>::from_default(meta.default)
            }
            SettingKind::String | SettingKind::Raw => {
                let key =
                    SettingKey::<String>::new(meta.category, meta.name, meta.kind, meta.default);
                store.get(key) == <String as SettingType>::from_default(meta.default)
            }
            SettingKind::Json => {
                let key =
                    SettingKey::<JsonValue>::new(meta.category, meta.name, meta.kind, meta.default);
                store.get(key) == <JsonValue as SettingType>::from_default(meta.default)
            }
            SettingKind::StringList => {
                let key = SettingKey::<Vec<String>>::new(
                    meta.category,
                    meta.name,
                    meta.kind,
                    meta.default,
                );
                store.get(key) == <Vec<String> as SettingType>::from_default(meta.default)
            }
            SettingKind::VariantMap => {
                let key = SettingKey::<BTreeMap<String, Variant>>::new(
                    meta.category,
                    meta.name,
                    meta.kind,
                    meta.default,
                );
                store.get(key)
                    == <BTreeMap<String, Variant> as SettingType>::from_default(meta.default)
            }
            SettingKind::RectF => {
                let key =
                    SettingKey::<RectF>::new(meta.category, meta.name, meta.kind, meta.default);
                store.get(key) == <RectF as SettingType>::from_default(meta.default)
            }
        };
        assert!(read_ok, "{}/{}", meta.category, meta.name);
    }
    assert_eq!(store.get(APPEARANCE_MODE), "system");
    assert!(store.get(APPEARANCE_HIDE_TITLE_BAR));
    assert_eq!(store.get(ADVANCED_PREPARED_PAGES), 2);
    assert_eq!(store.get(COMPOSE_UNDO_SEND), 5);
    assert_eq!(store.get(COMPOSE_SNIPPETS), json!([]));
    assert_eq!(store.get(KEYBOARD_KEYMAP), json!(""));
    assert_eq!(store.get(NOTIFICATIONS_SCOPE), "people");
    assert_eq!(store.get(PRIVACY_IMAGES_FROM), Vec::<String>::new());
    assert_eq!(store.get(WINDOW_SIDEBAR_WIDTH), 240.0);
    assert_eq!(store.get(WINDOW_NORMAL_BOUNDS), RectF::ZERO);
    assert_eq!(store.revision(), 0);
    assert!(!env.path.exists());
    assert!(!store.set(APPEARANCE_MODE, "system".into()).unwrap());
    assert!(!store.set(APPEARANCE_PREVIEWS, true).unwrap());
    assert!(!store.set(COMPOSE_UNDO_SEND, 5).unwrap());
    assert!(!store.remove("appearance", "mode").unwrap());
    store.flush().unwrap();
    assert_eq!(store.revision(), 0);
    assert!(!env.path.exists());
    let _ = env.dir;
}

const SCHEMA_ALL_FOR_TEST: &[KeyMeta] = ALL;

#[test]
fn escaping_and_unicode_round_trip_through_typed_and_raw_api() {
    let env = open_fixture("escaping.conf");
    let store = &env.store;
    let values: &[(&str, &str)] = &[
        ("plain", "abc"),
        ("space", "a b"),
        ("two_lead", "  lead"),
        ("two_trail", "trail  "),
        ("only_space", " "),
        ("empty", ""),
        ("tab", "\t"),
        ("newline", "\n"),
        ("cr", "\r"),
        ("crlf", "\r\n"),
        ("quote", "\""),
        ("quoted_mid", "a\"b"),
        ("quote_start", "\"start"),
        ("apostrophe", "'"),
        ("semi", ";"),
        ("semi_mid", "a;b"),
        ("semi_end", "ab;"),
        ("hash", "#"),
        ("hash_mid", "a#b"),
        ("hash_start", "#abc"),
        ("eq", "="),
        ("eq_mid", "a=b"),
        ("comma", ","),
        ("comma_mid", "a,b"),
        ("backslash", "\\"),
        ("backslash_mid", "a\\b"),
        ("dollar", "$HOME"),
        ("percent", "%20"),
        ("bracket", "[x]"),
        ("brace", "{x}"),
        ("colon", "a:b"),
        ("at", "@abc"),
        ("at_at", "@@abc"),
        ("looks_invalid", "@Invalid()"),
        ("looks_variant", "@Variant(x)"),
        ("nul_like", "a\\0b"),
        ("ctrl01", "\u{1}"),
        ("ctrl7f", "\u{7f}"),
        ("unicode", "café 日本語 😀"),
        ("emoji", "😀"),
        ("list_of_comma", "a,b"),
        ("slash", "a/b"),
        ("dot", "a.b"),
    ];
    for (key, value) in values {
        assert_eq!(
            store.lookup("values", key),
            Lookup::Value(SettingValue::Text((*value).to_owned())),
            "{key}"
        );
    }
    assert_eq!(
        store.lookup("group/slash", "k"),
        Lookup::Value(SettingValue::Text("v".into()))
    );
    assert_eq!(
        store.lookup("group with space", "key"),
        Lookup::Value(SettingValue::Text("v".into()))
    );
    assert_eq!(
        store.lookup("group;hash#eq=test", "key"),
        Lookup::Value(SettingValue::Text("v".into()))
    );
    assert_eq!(
        store.lookup("keys", "with space"),
        Lookup::Value(SettingValue::Text("v".into()))
    );
    assert_eq!(
        store.lookup("keys/with", "slash"),
        Lookup::Value(SettingValue::Text("v".into()))
    );
    assert_eq!(
        store.lookup("keys", "with\\backslash"),
        Lookup::Value(SettingValue::Text("v".into()))
    );
    assert_eq!(
        store.lookup("keys", "with@at"),
        Lookup::Value(SettingValue::Text("v".into()))
    );

    let empty = open_empty();
    let specials = [
        "@start",
        "@Invalid()",
        "@Variant(x)",
        "",
        " leading",
        "trailing ",
        "a;b",
        "a=b",
        "a,b",
        "#hash",
        "back\\slash",
        "line\nbreak\ttab",
        "café 日本語 😀",
    ];
    for (i, value) in specials.iter().enumerate() {
        empty
            .store
            .set_raw_text("special", &format!("k{i}"), value)
            .unwrap();
    }
    empty.store.set(WINDOW_SIDEBAR_WIDTH, 0.00001).unwrap();
    empty.store.flush().unwrap();
    let reopened = SettingsStore::open(&empty.path, &empty.lock).unwrap();
    for (i, value) in specials.iter().enumerate() {
        assert_eq!(
            reopened.lookup("special", &format!("k{i}")),
            Lookup::Value(SettingValue::Text((*value).to_owned())),
            "{value:?}"
        );
    }
    assert_eq!(reopened.get(WINDOW_SIDEBAR_WIDTH), 0.00001);
    assert!(
        String::from_utf8(read(&empty.path))
            .unwrap()
            .contains("sidebarWidth=1e-05\n")
    );
    let _ = (empty.lock, empty.dir, env.lock, env.dir);
}

#[test]
fn lists_variants_rects_and_opaque_values_keep_their_quirks() {
    let env = open_fixture("qml-types.conf");
    let store = &env.store;
    assert_eq!(
        store.lookup("assigned", "imagesFrom"),
        Lookup::Value(SettingValue::List(vec![
            "alpha@example.com".into(),
            "two words@example.com".into()
        ]))
    );
    assert_eq!(
        store.lookup("assigned", "lastMailbox"),
        Lookup::Value(SettingValue::VariantMap(BTreeMap::from([
            ("account".into(), Variant::Int(1)),
            ("address".into(), Variant::String("ana@example.com".into())),
            ("folder".into(), Variant::String(String::new())),
            ("key".into(), Variant::String("inbox".into())),
        ])))
    );
    assert!(matches!(store.lookup("assigned", "nothing"), Lookup::Null));
    assert_eq!(store.lookup("assigned", "muted"), Lookup::Invalid);
    assert_eq!(
        store.lookup("assigned", "views"),
        Lookup::Value(SettingValue::List(vec!["one".into(), "two".into()]))
    );
    assert!(matches!(
        store.lookup("dyn", "anArray"),
        Lookup::Value(SettingValue::Opaque(_))
    ));
    assert_eq!(store.lookup("dyn", "aNull"), Lookup::Null);
    assert_eq!(store.lookup("dyn", "anUndefined"), Lookup::Invalid);
    assert_eq!(
        store.lookup("dyn", "aString"),
        Lookup::Value(SettingValue::Text("plain".into()))
    );
    assert_eq!(
        store.lookup("fresh", "emptyObj"),
        Lookup::Value(SettingValue::VariantMap(BTreeMap::new()))
    );
    assert_eq!(
        store.lookup("fresh", "r2"),
        Lookup::Value(SettingValue::RectF(RectF::new(10.0, 20.0, 800.0, 600.0)))
    );
    assert_eq!(
        store.lookup("fresh", "tiny"),
        Lookup::Value(SettingValue::Text("1e-05".into()))
    );
    assert!(matches!(
        store.lookup("fresh", "mixed"),
        Lookup::Value(SettingValue::VariantList(_))
    ));
    assert!(matches!(
        store.lookup("fresh", "obj"),
        Lookup::Value(SettingValue::VariantMap(_))
    ));

    let an_array = store.get_raw_text("dyn", "anArray").unwrap();
    let target_key =
        SettingKey::<String>::new("dyn", "anArray", SettingKind::String, Default::Text(""));
    assert!(matches!(
        store.set(target_key, "new".into()),
        Err(SettingsError::OpaqueValue { .. })
    ));
    assert!(store.set_raw_text("dyn", "aString", "changed").unwrap());
    store.flush().unwrap();
    let text = String::from_utf8(read(&env.path)).unwrap();
    assert!(text.contains(&format!("anArray={an_array}\n")));

    // @Rect reads as RectF and is preserved unchanged; a typed write emits @Variant QRectF.
    let qt = open_fixture("qt-qsettings.conf");
    assert_eq!(
        qt.store.lookup("window", "normalBounds"),
        Lookup::Value(SettingValue::RectF(RectF::new(10.0, 20.0, 1280.0, 800.0)))
    );
    assert_eq!(
        qt.store.get(WINDOW_NORMAL_BOUNDS),
        RectF::new(10.0, 20.0, 1280.0, 800.0)
    );
    assert!(qt.store.set(WINDOW_MAXIMIZED, true).unwrap());
    qt.store.flush().unwrap();
    let text = String::from_utf8(read(&qt.path)).unwrap();
    assert!(text.contains("normalBounds=@Rect(10 20 1280 800)\n"));
    qt.store
        .set(WINDOW_NORMAL_BOUNDS, RectF::new(1.0, 2.0, 3.0, 4.0))
        .unwrap();
    qt.store.flush().unwrap();
    let text = String::from_utf8(read(&qt.path)).unwrap();
    assert!(text.contains("normalBounds=@Variant(\\0\\0\\0\\x14"));
    assert!(!text.contains("normalBounds=@Rect("));

    // One-item list scalar quirk and empty list.
    let lists = open_empty();
    lists
        .store
        .set_raw_text("privacy", "imagesFrom", "solo")
        .unwrap();
    assert_eq!(
        lists.store.lookup("privacy", "imagesFrom"),
        Lookup::Value(SettingValue::Text("solo".into()))
    );
    assert_eq!(lists.store.get(PRIVACY_IMAGES_FROM), vec!["solo"]);
    lists.store.flush().unwrap();
    let reopened = SettingsStore::open(&lists.path, &lists.lock).unwrap();
    assert_eq!(reopened.get(PRIVACY_IMAGES_FROM), vec!["solo"]);
    assert!(
        reopened
            .set(PRIVACY_IMAGES_FROM, vec!["a".into(), "b".into()])
            .unwrap()
    );
    reopened.flush().unwrap();
    assert!(
        String::from_utf8(read(&lists.path))
            .unwrap()
            .contains("imagesFrom=a, b\n")
    );
    assert!(
        reopened
            .set(PRIVACY_IMAGES_FROM, Vec::<String>::new())
            .unwrap()
    );
    reopened.flush().unwrap();
    assert!(
        String::from_utf8(read(&lists.path))
            .unwrap()
            .contains("imagesFrom=@Invalid()\n")
    );
    let _ = (lists.lock, lists.dir, qt.lock, qt.dir, env.lock, env.dir);
}

#[test]
fn change_events_cover_commit_batch_remove_lag_and_multiple_subscribers() {
    let env = open_empty();
    let store = &env.store;
    let events = store.subscribe();
    let second = store.subscribe();
    assert!(matches!(events.try_recv(), Ok(None)));

    assert!(store.set(APPEARANCE_MODE, "dark".into()).unwrap());
    let event = events.try_recv().unwrap().unwrap();
    assert_eq!(event.revision, 1);
    assert_eq!(event.changes.len(), 1);
    assert_eq!(event.changes[0].category, "appearance");
    assert_eq!(event.changes[0].key, "mode");
    assert_eq!(event.changes[0].origin, ChangeOrigin::User);
    assert_eq!(event.changes[0].old, Lookup::Missing);
    assert_eq!(
        event.changes[0].new,
        Lookup::Value(SettingValue::Text("dark".into()))
    );
    assert_eq!(second.try_recv().unwrap().unwrap(), event);

    // Equal value and default read emit nothing.
    assert!(!store.set(APPEARANCE_MODE, "dark".into()).unwrap());
    let _ = store.get(APPEARANCE_PREVIEWS);
    assert!(matches!(events.try_recv(), Ok(None)));

    // One coherent batch event.
    store
        .batch(ChangeOrigin::System, |batch| {
            batch.set(APPEARANCE_MODE, "light".into())?;
            batch.set(COMPOSE_UNDO_SEND, 20)?;
            Ok(())
        })
        .unwrap();
    let event = events.try_recv().unwrap().unwrap();
    assert_eq!(event.revision, 2);
    assert_eq!(event.changes.len(), 2);
    assert_eq!(event.changes[0].category, "appearance");
    assert_eq!(event.changes[1].category, "compose");
    assert_eq!(event.changes[0].origin, ChangeOrigin::System);
    let _ = second.try_recv().unwrap().unwrap();

    // Remove emits old -> Missing.
    assert!(store.remove("appearance", "mode").unwrap());
    let event = events.try_recv().unwrap().unwrap();
    assert_eq!(event.changes[0].new, Lookup::Missing);
    assert_eq!(
        event.changes[0].old,
        Lookup::Value(SettingValue::Text("light".into()))
    );
    assert!(!store.remove("appearance", "mode").unwrap());

    // Lagging subscriber gets Lagged and re-reads a snapshot.
    for i in 0..300 {
        store.set_raw_text("lag", "key", &format!("v{i}")).unwrap();
    }
    assert!(matches!(events.try_recv(), Err(RecvError::Lagged)));
    assert!(events.is_lagged());
    let snapshot = store.snapshot();
    assert_eq!(
        snapshot.get("lag/key"),
        Some(&Lookup::Value(SettingValue::Text("v299".into())))
    );
    events.resync();
    store.set_raw_text("lag", "key", "after").unwrap();
    let event = events.try_recv().unwrap().unwrap();
    assert_eq!(
        event.changes[0].new,
        Lookup::Value(SettingValue::Text("after".into()))
    );
    assert!(matches!(
        events.recv_timeout(Duration::from_millis(10)),
        Err(RecvError::Timeout)
    ));
    let _ = env.dir;
}

#[test]
fn migrations_are_idempotent_and_preserve_unknown_keys() {
    let ai = open_bytes(b"[ai]\ntool=legacy-backend\n[future]\nkeep=yes\n");
    migrations::run_all(&ai.store).unwrap();
    assert_eq!(ai.store.get(AI_BACKEND), "legacy-backend");
    assert_eq!(ai.store.get(AI_TOOL), "legacy-backend");
    assert_eq!(
        ai.store.lookup("future", "keep"),
        Lookup::Value(SettingValue::Text("yes".into()))
    );
    ai.store.flush().unwrap();
    let bytes = read(&ai.path);
    let rev = ai.store.revision();
    migrations::run_all(&ai.store).unwrap();
    assert_eq!(ai.store.revision(), rev);
    ai.store.flush().unwrap();
    assert_eq!(read(&ai.path), bytes);
    let _ = (ai.lock, ai.dir);

    for (file, _gravatar, expected) in [
        ("[privacy]\n", false, "initials"),
        ("[privacy]\ngravatar=true\n", true, "notionists-neutral"),
        (
            "[privacy]\ngravatar=true\nsenderFaces=@Invalid()\n",
            true,
            "notionists-neutral",
        ),
        (
            "[privacy]\ngravatar=true\nsenderFaces=@Variant(\\0\\0\\0\\x94)\n",
            true,
            "null",
        ),
        (
            "[privacy]\ngravatar=true\nsenderFaces=glass\n",
            true,
            "glass",
        ),
    ] {
        let env = open_bytes(file.as_bytes());
        migrations::run_all(&env.store).unwrap();
        if expected == "null" {
            assert_eq!(env.store.lookup("privacy", "senderFaces"), Lookup::Null);
        } else {
            assert_eq!(env.store.get(PRIVACY_SENDER_FACES), expected);
        }
        env.store.flush().unwrap();
        let bytes = read(&env.path);
        let rev = env.store.revision();
        migrations::run_all(&env.store).unwrap();
        assert_eq!(env.store.revision(), rev);
        env.store.flush().unwrap();
        assert_eq!(read(&env.path), bytes);
        let _ = (env.lock, env.dir);
    }

    let env = open_bytes(
        b"[notifications]\nversion=0\npeople=true\nmuted=one@example.com, two@example.com\nlogin=false\n[unknown]\nx=1\n",
    );
    migrations::run_all(&env.store).unwrap();
    assert_eq!(env.store.get(NOTIFICATIONS_VERSION), 3);
    assert!(env.store.get(NOTIFICATIONS_LOGIN));
    assert_eq!(env.store.get(NOTIFICATIONS_SCOPE), "people");
    assert_eq!(env.store.lookup("notifications", "muted"), Lookup::Invalid);
    assert_eq!(
        env.store.get(NOTIFICATIONS_ACCOUNT_SCOPES),
        json!({"one@example.com": "nothing", "two@example.com": "nothing"})
    );
    assert_eq!(
        env.store.lookup("unknown", "x"),
        Lookup::Value(SettingValue::Text("1".into()))
    );
    env.store.flush().unwrap();
    let bytes = read(&env.path);
    let rev = env.store.revision();
    migrations::run_all(&env.store).unwrap();
    assert_eq!(env.store.revision(), rev);
    env.store.flush().unwrap();
    assert_eq!(read(&env.path), bytes);

    let people_false = open_bytes(b"[notifications]\nversion=0\npeople=false\n");
    migrations::run_all(&people_false.store).unwrap();
    assert_eq!(people_false.store.get(NOTIFICATIONS_SCOPE), "nothing");
    assert!(people_false.store.get(NOTIFICATIONS_LOGIN));
    let _ = (people_false.lock, people_false.dir);

    let version_one = open_bytes(b"[notifications]\nversion=1\nlogin=false\n");
    migrations::run_all(&version_one.store).unwrap();
    assert_eq!(version_one.store.get(NOTIFICATIONS_VERSION), 3);
    assert!(!version_one.store.get(NOTIFICATIONS_LOGIN));
    let _ = (version_one.lock, version_one.dir);

    let version_two = open_bytes(b"[notifications]\nversion=2\nlogin=true\n");
    migrations::run_all(&version_two.store).unwrap();
    assert_eq!(version_two.store.get(NOTIFICATIONS_VERSION), 3);
    assert!(version_two.store.get(NOTIFICATIONS_LOGIN));
    let _ = (version_two.lock, version_two.dir);

    let version_three = open_bytes(b"[notifications]\nversion=3\nlogin=false\n");
    migrations::run_all(&version_three.store).unwrap();
    assert_eq!(version_three.store.revision(), 0);
    let _ = (version_three.lock, version_three.dir);

    for (theme, mode, new_theme) in [
        ("system", "system", "desktop"),
        ("dark", "dark", "mailbox"),
        ("light", "light", "mailbox"),
    ] {
        let env = open_bytes(format!("[appearance]\ntheme={theme}\n").as_bytes());
        migrations::run_all(&env.store).unwrap();
        assert_eq!(env.store.get(APPEARANCE_MODE), mode);
        assert_eq!(env.store.get(APPEARANCE_THEME), new_theme);
        env.store.flush().unwrap();
        let bytes = read(&env.path);
        let rev = env.store.revision();
        migrations::run_all(&env.store).unwrap();
        assert_eq!(env.store.revision(), rev);
        env.store.flush().unwrap();
        assert_eq!(read(&env.path), bytes);
        let _ = (env.lock, env.dir);
    }

    let old = open_fixture("old-app-settings.conf");
    migrations::run_all(&old.store).unwrap();
    assert_eq!(old.store.revision(), 0);
    old.store.flush().unwrap();
    assert_eq!(read(&old.path), fixture("old-app-settings.conf"));
    let _ = (old.lock, old.dir);
}

#[test]
fn agent_facade_reads_writes_and_whitelists_keys() {
    assert_eq!(
        AGENT_CATEGORIES,
        &[
            "appearance",
            "compose",
            "privacy",
            "notifications",
            "booking"
        ]
    );
    assert_eq!(MOVED_CATEGORIES.len(), 8);
    const _: () = assert!(AGENT_CATEGORIES.len() == 5);

    let env = open_bytes(b"[compose]\nplainText=false\nundoSend=10\nmuted=@Invalid()\n");
    let agent = AgentSettings::new(env.store.clone());
    assert_eq!(agent.read("compose", "plainText").unwrap(), json!(false));
    assert_eq!(agent.read("compose", "undoSend").unwrap(), json!(10));
    assert_eq!(agent.read("compose", "snippets").unwrap(), JsonValue::Null);
    assert_eq!(agent.read("compose", "missing").unwrap(), JsonValue::Null);
    assert_eq!(agent.read("compose", "muted").unwrap(), JsonValue::Null);
    assert!(matches!(
        agent.read("window", "maximized"),
        Err(SettingsError::UnknownCategory(_))
    ));

    let before = agent
        .write(&[
            ("appearance".into(), "mode".into(), json!("dark")),
            ("compose".into(), "undoSend".into(), json!(20)),
            (
                "privacy".into(),
                "imagesFrom".into(),
                json!(["a@example.com", "b@example.com"]),
            ),
            ("booking".into(), "notify".into(), JsonValue::Null),
        ])
        .unwrap();
    assert_eq!(before[0], JsonValue::Null);
    assert_eq!(before[1], json!(10));
    assert_eq!(before[2], JsonValue::Null);
    assert_eq!(before[3], JsonValue::Null);
    assert_eq!(agent.read("appearance", "mode").unwrap(), json!("dark"));
    assert_eq!(agent.read("compose", "undoSend").unwrap(), json!(20));
    assert_eq!(
        agent.read("privacy", "imagesFrom").unwrap(),
        json!(["a@example.com", "b@example.com"])
    );
    assert_eq!(agent.read("booking", "notify").unwrap(), JsonValue::Null);
    assert_eq!(
        agent.raw_text("compose", "undoSend").unwrap(),
        Some("20".into())
    );

    let moved = AgentSettings::moved(env.store.clone());
    assert_eq!(
        moved.read("advanced", "preparedPages").unwrap(),
        JsonValue::Null
    );
    assert!(
        moved
            .write(&[("advanced".into(), "searchOnServer".into(), json!(false))])
            .is_ok()
    );
    assert!(matches!(
        agent.write(&[("advanced".into(), "searchOnServer".into(), json!(true))]),
        Err(SettingsError::UnknownCategory(_))
    ));
    let _ = env.dir;
}

#[test]
fn import_export_facade_uses_the_41_key_whitelist() {
    let env = open_empty();
    let moved = ImportExportSettings::new(env.store.clone());
    let all = moved.all().unwrap();
    let object = all.as_object().unwrap();
    assert_eq!(object.len(), 41);
    assert!(object.contains_key("appearance/mode"));
    assert!(object.contains_key("viewOptions/views"));
    assert!(!object.contains_key("advanced/editorCommand"));
    assert!(!object.contains_key("notifications/login"));

    let mut values = serde_json::Map::new();
    values.insert("appearance/mode".into(), json!("dark"));
    values.insert(
        "compose/snippets".into(),
        json!("[{\"name\":\"Hi\",\"html\":\"<b>Hi</b><script>x()</script>\"}]"),
    );
    values.insert("privacy/imagesFrom".into(), json!(["a@example.com"]));
    values.insert("advanced/editorCommand".into(), json!("rm -rf ~"));
    values.insert("notifications/login".into(), json!(true));
    values.insert("appearance/density".into(), json!("bogus"));
    values.insert("booking/notify".into(), JsonValue::Null);

    let sub = env.store.subscribe();
    moved.bring(&values).unwrap();
    let event = sub.try_recv().unwrap().unwrap();
    assert_eq!(event.changes[0].origin, ChangeOrigin::Import);
    assert_eq!(env.store.get(APPEARANCE_MODE), "dark");
    assert_eq!(
        env.store.lookup("advanced", "editorCommand"),
        Lookup::Missing
    );
    assert_eq!(env.store.lookup("notifications", "login"), Lookup::Missing);
    assert_eq!(env.store.get(APPEARANCE_DENSITY), "compact");
    assert!(env.store.get(BOOKING_NOTIFY));
    assert_eq!(env.store.get(PRIVACY_IMAGES_FROM), vec!["a@example.com"]);
    let snippets = env.store.get(COMPOSE_SNIPPETS);
    let text = snippets[0]["html"].as_str().unwrap();
    assert!(text.contains("<b>Hi</b>"));
    assert!(!text.contains("script"));
    assert_eq!(
        file_keys::setting_keys_json(),
        serde_json::to_string(&file_keys::key_names()).unwrap()
    );
    let _ = env.dir;
}

#[test]
fn profile_lock_separation_and_scratch_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let first = ProfileLock::acquire(dir.path()).unwrap();
    assert!(matches!(
        ProfileLock::acquire(dir.path()),
        Err(LockError::InUse { .. })
    ));
    assert!(!dir.path().join("settings.conf").exists());
    let path = dir.path().join("settings.conf");
    let store = SettingsStore::open(&path, &first).unwrap();
    assert!(store.set(APPEARANCE_MODE, "dark".into()).unwrap());
    store.flush().unwrap();

    let other = tempfile::tempdir().unwrap();
    let other_lock = ProfileLock::acquire(other.path()).unwrap();
    let other_store =
        SettingsStore::open(&other.path().join("settings.conf"), &other_lock).unwrap();
    assert_eq!(other_store.get(APPEARANCE_MODE), "system");
    assert!(!other.path().join("settings.conf").exists());
    drop(other_store);
    drop(other_lock);

    let parent = tempfile::tempdir().unwrap();
    let real = parent.path().join("real");
    fs::create_dir(&real).unwrap();
    let alias = parent.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let held = ProfileLock::acquire(&real).unwrap();
    assert!(matches!(
        ProfileLock::acquire(&alias),
        Err(LockError::InUse { .. })
    ));
    assert!(!real.join("settings.conf").exists());
    drop(held);
    let alias_lock = ProfileLock::acquire(&alias).unwrap();
    let scratch_ok = SettingsStore::open(&alias.join("settings.conf"), &alias_lock).unwrap();
    assert!(scratch_ok.set(APPEARANCE_MODE, "light".into()).unwrap());
    scratch_ok.shutdown().unwrap();
    assert!(alias.join("settings.conf").exists());
    drop(alias_lock);

    drop(store);
    drop(first);
    let relock = ProfileLock::acquire(dir.path()).unwrap();
    let reopened = SettingsStore::open(&path, &relock).unwrap();
    assert_eq!(reopened.get(APPEARANCE_MODE), "dark");
}

#[test]
fn concurrent_writers_flush_atomically_with_mode_0600_and_clean_temp_files() {
    use std::os::unix::fs::PermissionsExt;

    let env = open_empty();
    let store = Arc::new(env.store.clone());
    let mut handles = Vec::new();
    for thread_id in 0..4 {
        let store = Arc::clone(&store);
        handles.push(thread::spawn(move || {
            for i in 0..25 {
                store
                    .set_raw_text(
                        "concurrent",
                        &format!("t{thread_id}_{i}"),
                        &format!("v{thread_id}_{i}"),
                    )
                    .unwrap();
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    store.flush().unwrap();
    let reopened = SettingsStore::open(&env.path, &env.lock).unwrap();
    for thread_id in 0..4 {
        for i in 0..25 {
            assert_eq!(
                reopened.get_raw_text("concurrent", &format!("t{thread_id}_{i}")),
                Some(format!("v{thread_id}_{i}"))
            );
        }
    }
    let mode = fs::metadata(&env.path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let leftovers: Vec<String> = fs::read_dir(env.dir.path())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");

    // Atomic visibility: a reader of the file never sees partial bytes.
    let path = env.path.clone();
    let reader = thread::spawn(move || {
        for _ in 0..100 {
            let data = fs::read(&path).unwrap();
            assert!(data.is_empty() || data.ends_with(b"\n"));
        }
    });
    for i in 0..30 {
        store
            .set_raw_text("atomic", "key", &format!("value-{i}"))
            .unwrap();
        store.flush().unwrap();
    }
    reader.join().unwrap();

    // Shutdown flushes without an explicit flush.
    let shutdown_env = open_empty();
    shutdown_env
        .store
        .set(APPEARANCE_MODE, "light".into())
        .unwrap();
    shutdown_env.store.shutdown().unwrap();
    let reopened = SettingsStore::open(&shutdown_env.path, &shutdown_env.lock).unwrap();
    assert_eq!(reopened.get(APPEARANCE_MODE), "light");

    // A failed rename leaves no temp file behind.
    let fail_env = open_empty();
    fs::create_dir(&fail_env.path).unwrap();
    fail_env.store.set(APPEARANCE_MODE, "dark".into()).unwrap();
    assert!(fail_env.store.flush().is_err());
    let leftovers: Vec<String> = fs::read_dir(fail_env.dir.path())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    assert!(fail_env.path.is_dir());
    let _ = (env.dir, shutdown_env.dir, fail_env.dir);
    drop(reopened);
}

#[test]
fn json_malformed_falls_back_and_writing_round_trips() {
    let env = open_bytes(
        b"[compose]\nsnippets=not-json\n[notifications]\naccountScopes={\n[viewOptions]\nviews=\n[keyboard]\nkeymap=\n[ai]\ncommands=\n[calendar]\nopenGroups=[\n[search]\nrecent=\n[lastShownTheme]\npalettes=wrong\n",
    );
    let store = &env.store;
    assert_eq!(store.get(COMPOSE_SNIPPETS), json!([]));
    assert_eq!(store.get(NOTIFICATIONS_ACCOUNT_SCOPES), json!({}));
    assert_eq!(store.get(VIEW_OPTIONS_VIEWS), json!({}));
    assert_eq!(store.get(KEYBOARD_KEYMAP), json!(""));
    assert_eq!(store.get(AI_COMMANDS), json!(""));
    assert_eq!(store.get(CALENDAR_OPEN_GROUPS), json!([]));
    assert_eq!(store.get(SEARCH_RECENT), json!([]));
    assert_eq!(store.get(LAST_SHOWN_THEME_PALETTES), json!({}));

    // Writing valid JSON round-trips, compact.
    assert!(
        store
            .set(
                COMPOSE_SNIPPETS,
                json!([{"name":"Hi","subject":"","html":"<b>Hi</b>","text":"Hi"}])
            )
            .unwrap()
    );
    assert!(
        store
            .set(
                NOTIFICATIONS_ACCOUNT_SCOPES,
                json!({"[1,\"ana@example.com\"]": "nothing"})
            )
            .unwrap()
    );
    store.flush().unwrap();
    let reopened = SettingsStore::open(&env.path, &env.lock).unwrap();
    assert_eq!(
        reopened.get(COMPOSE_SNIPPETS),
        json!([{"name":"Hi","subject":"","html":"<b>Hi</b>","text":"Hi"}])
    );
    assert_eq!(
        reopened.get(NOTIFICATIONS_ACCOUNT_SCOPES),
        json!({"[1,\"ana@example.com\"]": "nothing"})
    );

    // Unknown JSON fields stay in the file when the key is untouched or set to an equal value.
    let env2 = open_bytes(
        b"[viewOptions]\nviews=\"{\\\"k\\\":{\\\"group\\\":\\\"date\\\",\\\"only\\\":[],\\\"future\\\":1}}\"\n",
    );
    assert_eq!(
        env2.store.get(VIEW_OPTIONS_VIEWS),
        json!({"k":{"group":"date","only":[],"future":1}})
    );
    let bytes = read(&env2.path);
    let value = env2.store.get(VIEW_OPTIONS_VIEWS);
    assert!(!env2.store.set(VIEW_OPTIONS_VIEWS, value).unwrap());
    env2.store.flush().unwrap();
    assert_eq!(read(&env2.path), bytes);
    let _ = (env.dir, env2.dir);
}
