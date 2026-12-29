//! Qt 6.12 `QSettings` INI format parser and canonical writer.

use std::collections::BTreeMap;

use super::schema::format_real;
use super::variant::{self, DecodedVariant, RectF, Variant};
use super::{Entry, Lookup, PathKey, SettingValue, SettingsError, split_path};

/// Parse an INI file into canonical entries. Missing keys are not an error; malformed lines
/// warn and are skipped. Duplicate sections merge and duplicate keys use the last value.
pub(crate) fn parse_bytes(bytes: &[u8], warnings: &mut Vec<String>) -> BTreeMap<PathKey, Entry> {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    if std::str::from_utf8(bytes).is_err() {
        warnings.push("settings file has invalid UTF-8; invalid bytes were replaced".to_owned());
    }
    let text = String::from_utf8_lossy(bytes);
    let mut entries = BTreeMap::new();
    let mut section = CurrentSection::Global;

    for (index, raw_line) in text.split('\n').enumerate() {
        let line_number = index + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed_start = line.trim_start();
        if trimmed_start.trim().is_empty() {
            continue;
        }
        if trimmed_start.starts_with('#') || trimmed_start.starts_with(';') {
            continue;
        }
        if trimmed_start.starts_with('[') {
            match parse_section_line(trimmed_start) {
                Some(Ok(name)) => {
                    section = if name.is_empty() {
                        CurrentSection::Global
                    } else {
                        CurrentSection::Group(name)
                    };
                }
                Some(Err(message)) => {
                    warnings.push(format!("line {line_number}: {message}"));
                }
                None => {
                    warnings.push(format!("line {line_number}: malformed section header"));
                }
            }
            continue;
        }
        let Some(eq) = line.find('=') else {
            warnings.push(format!("line {line_number}: line has no '='"));
            continue;
        };
        let key_part = line[..eq].trim();
        if key_part.is_empty() {
            warnings.push(format!("line {line_number}: empty key"));
            continue;
        }
        let mut key_segments = Vec::new();
        let mut bad = false;
        for segment in key_part.split('\\') {
            let decoded = unescape_percent(segment);
            if decoded.is_empty() {
                bad = true;
                break;
            }
            key_segments.push(decoded);
        }
        if bad || key_segments.is_empty() {
            warnings.push(format!("line {line_number}: malformed key"));
            continue;
        }
        let mut path = match &section {
            CurrentSection::Global => Vec::new(),
            CurrentSection::Group(name) => vec![name.clone()],
        };
        path.extend(key_segments);
        let raw_value = &line[eq + 1..];
        let entry = parse_value(raw_value, warnings, line_number);
        entries.insert(path, entry);
    }
    entries
}

enum CurrentSection {
    Global,
    Group(String),
}

fn parse_section_line(line: &str) -> Option<Result<String, String>> {
    let rest = line.strip_prefix('[')?;
    let end = rest.rfind(']')?;
    let after = rest[end + 1..].trim();
    if !after.is_empty() && !after.starts_with(';') && !after.starts_with('#') {
        return Some(Err("trailing text after section header".to_owned()));
    }
    let raw = rest[..end].trim();
    if raw.is_empty() {
        return Some(Ok(String::new()));
    }
    if raw == "General" {
        return Some(Ok(String::new()));
    }
    if raw == "%General" {
        return Some(Ok("General".to_owned()));
    }
    Some(Ok(unescape_percent(raw)))
}

fn parse_value(raw: &str, warnings: &mut Vec<String>, line_number: usize) -> Entry {
    let value = raw.trim_start_matches([' ', '\t']);
    if let Some(rest) = value.strip_prefix('"') {
        let (inner, closed) = scan_quoted(rest);
        if !closed {
            warnings.push(format!("line {line_number}: unterminated quoted value"));
        }
        let original_raw = if closed {
            let end = value.len() - rest.len() + 1 + inner.len() + 1;
            &value[..end.min(value.len())]
        } else {
            value
        };
        let classified = classify(inner, true, original_raw, warnings);
        return finish_entry(classified, original_raw, warnings);
    }

    let effective_end = find_unquoted_comment(value);
    let token = value[..effective_end].trim_end_matches([' ', '\t']);
    if has_top_level_comma(token) {
        return parse_list_value(token, warnings, line_number);
    }
    let classified = classify(token, false, token, warnings);
    finish_entry(classified, token, warnings)
}

fn finish_entry(classified: Classified, original_raw: &str, warnings: &mut Vec<String>) -> Entry {
    if let Some(raw_token) = classified.raw_token {
        return Entry {
            lookup: classified.lookup,
            token: raw_token,
        };
    }
    match canonical_token(&classified.lookup) {
        Ok(token) => Entry {
            lookup: classified.lookup,
            token,
        },
        Err(err) => {
            warnings.push(format!("value was kept opaque: {err}"));
            Entry {
                lookup: Lookup::Value(SettingValue::Opaque(original_raw.to_owned())),
                token: original_raw.to_owned(),
            }
        }
    }
}

struct Classified {
    lookup: Lookup,
    raw_token: Option<String>,
}

impl Classified {
    fn plain(lookup: Lookup) -> Self {
        Self {
            lookup,
            raw_token: None,
        }
    }

    fn raw(lookup: Lookup, token: &str) -> Self {
        Self {
            lookup,
            raw_token: Some(token.to_owned()),
        }
    }
}

fn classify(
    raw: &str,
    _quoted: bool,
    original_raw: &str,
    warnings: &mut Vec<String>,
) -> Classified {
    if let Some(rest) = raw.strip_prefix("@@") {
        return Classified::plain(Lookup::Value(SettingValue::Text(unescape_general(
            &format!("@{rest}"),
        ))));
    }
    if raw == "@Invalid()" {
        return Classified::plain(Lookup::Invalid);
    }
    if let Some(body) = raw
        .strip_prefix("@Variant(")
        .and_then(|text| text.strip_suffix(')'))
    {
        let decoded =
            variant::parse_variant_bytes(body).and_then(|bytes| variant::decode_variant(&bytes));
        match decoded {
            Ok(DecodedVariant::Null) => return Classified::plain(Lookup::Null),
            Ok(DecodedVariant::Map(map)) => {
                return Classified::plain(Lookup::Value(SettingValue::VariantMap(map)));
            }
            Ok(DecodedVariant::List(list)) => {
                return Classified::plain(Lookup::Value(SettingValue::VariantList(list)));
            }
            Ok(DecodedVariant::RectF(rect)) => {
                return Classified::plain(Lookup::Value(SettingValue::RectF(rect)));
            }
            Err(err) => {
                warnings.push(format!("unknown or malformed @Variant kept opaque: {err}"));
                return Classified::raw(
                    Lookup::Value(SettingValue::Opaque(original_raw.to_owned())),
                    original_raw,
                );
            }
        }
    }
    if let Some(body) = raw
        .strip_prefix("@Rect(")
        .and_then(|text| text.strip_suffix(')'))
    {
        let parts: Vec<&str> = body.split_whitespace().collect();
        if parts.len() == 4
            && let (Ok(x), Ok(y), Ok(width), Ok(height)) = (
                parts[0].parse::<f64>(),
                parts[1].parse::<f64>(),
                parts[2].parse::<f64>(),
                parts[3].parse::<f64>(),
            )
        {
            return Classified::raw(
                Lookup::Value(SettingValue::RectF(RectF::new(x, y, width, height))),
                original_raw,
            );
        }
        warnings.push("malformed @Rect kept opaque".to_owned());
        return Classified::raw(
            Lookup::Value(SettingValue::Opaque(original_raw.to_owned())),
            original_raw,
        );
    }
    Classified::plain(Lookup::Value(SettingValue::Text(unescape_general(raw))))
}

fn parse_list_value(token: &str, warnings: &mut Vec<String>, _line_number: usize) -> Entry {
    let parts = split_list(token);
    let mut special = false;
    for part in &parts {
        if special_element(part).is_some() {
            special = true;
            break;
        }
    }
    if special {
        let mut items = Vec::new();
        for part in &parts {
            if let Some(element) = special_element(part) {
                match element {
                    SpecialElement::Invalid => items.push(Variant::Invalid),
                    SpecialElement::Variant(body) => {
                        let decoded = variant::parse_variant_bytes(body)
                            .and_then(|bytes| variant::decode_variant(&bytes));
                        match decoded {
                            Ok(DecodedVariant::Null) => items.push(Variant::Null),
                            Ok(DecodedVariant::Map(map)) => items.push(Variant::Map(map)),
                            Ok(DecodedVariant::List(list)) => items.push(Variant::List(list)),
                            Ok(DecodedVariant::RectF(rect)) => items.push(Variant::RectF(rect)),
                            Err(err) => {
                                warnings.push(format!(
                                    "malformed variant list element kept opaque: {err}"
                                ));
                                return Entry {
                                    lookup: Lookup::Value(SettingValue::Opaque(token.to_owned())),
                                    token: token.to_owned(),
                                };
                            }
                        }
                    }
                    SpecialElement::Rect(body) => {
                        let numbers: Vec<&str> = body.split_whitespace().collect();
                        let parsed = if numbers.len() == 4 {
                            match (
                                numbers[0].parse::<f64>(),
                                numbers[1].parse::<f64>(),
                                numbers[2].parse::<f64>(),
                                numbers[3].parse::<f64>(),
                            ) {
                                (Ok(x), Ok(y), Ok(w), Ok(h)) => Some(RectF::new(x, y, w, h)),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        if let Some(rect) = parsed {
                            items.push(Variant::RectF(rect));
                        } else {
                            warnings.push("malformed @Rect list element kept opaque".to_owned());
                            return Entry {
                                lookup: Lookup::Value(SettingValue::Opaque(token.to_owned())),
                                token: token.to_owned(),
                            };
                        }
                    }
                }
            } else {
                items.push(Variant::String(parse_list_element(part)));
            }
        }
        let lookup = Lookup::Value(SettingValue::VariantList(items));
        let entry = finish_entry(Classified::plain(lookup), token, warnings);
        return entry;
    }
    let items: Vec<String> = parts.iter().map(|part| parse_list_element(part)).collect();
    finish_entry(
        Classified::plain(Lookup::Value(SettingValue::List(items))),
        token,
        warnings,
    )
}

enum SpecialElement<'a> {
    Invalid,
    Variant(&'a str),
    Rect(&'a str),
}

fn special_element(part: &str) -> Option<SpecialElement<'_>> {
    let trimmed = part.trim();
    let raw = if let Some(rest) = trimmed.strip_prefix('"') {
        let (inner, closed) = scan_quoted(rest);
        if closed { inner } else { trimmed }
    } else {
        trimmed
    };
    if raw == "@Invalid()" {
        return Some(SpecialElement::Invalid);
    }
    if let Some(body) = raw
        .strip_prefix("@Variant(")
        .and_then(|text| text.strip_suffix(')'))
    {
        return Some(SpecialElement::Variant(body));
    }
    if let Some(body) = raw
        .strip_prefix("@Rect(")
        .and_then(|text| text.strip_suffix(')'))
    {
        return Some(SpecialElement::Rect(body));
    }
    None
}

fn parse_list_element(part: &str) -> String {
    let trimmed = part.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let (inner, _) = scan_quoted(rest);
        return unescape_general(inner);
    }
    if let Some(rest) = trimmed.strip_prefix("@@") {
        return unescape_general(&format!("@{rest}"));
    }
    unescape_general(trimmed)
}

fn scan_quoted(rest: &str) -> (&str, bool) {
    let mut escaped = false;
    for (index, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            return (&rest[..index], true);
        }
    }
    (rest, false)
}

fn find_unquoted_comment(value: &str) -> usize {
    let bytes = value.as_bytes();
    let mut in_quote = false;
    let mut escaped = false;
    for (index, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quote = !in_quote;
            continue;
        }
        if b == b';' && !in_quote {
            return index;
        }
    }
    value.len()
}

fn has_top_level_comma(token: &str) -> bool {
    let bytes = token.as_bytes();
    let mut in_quote = false;
    let mut escaped = false;
    for &b in bytes {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quote = !in_quote;
            continue;
        }
        if b == b',' && !in_quote {
            return true;
        }
    }
    false
}

fn split_list(token: &str) -> Vec<&str> {
    let bytes = token.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_quote = false;
    let mut escaped = false;
    for (index, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quote = !in_quote;
            continue;
        }
        if b == b',' && !in_quote {
            parts.push(&token[start..index]);
            start = index + 1;
        }
    }
    parts.push(&token[start..]);
    parts
}

/// Decode scalar escape sequences the way Qt's INI reader does.
fn unescape_general(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else {
            break;
        };
        match next {
            '0' => out.push('\0'),
            'a' => out.push('\u{7}'),
            'b' => out.push('\u{8}'),
            't' => out.push('\t'),
            'n' => out.push('\n'),
            'v' => out.push('\u{b}'),
            'f' => out.push('\u{c}'),
            'r' => out.push('\r'),
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            'x' => {
                let mut digits = String::new();
                while digits.len() < 2 {
                    match chars.peek() {
                        Some(c) if c.is_ascii_hexdigit() => {
                            digits.push(*c);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                if digits.is_empty() {
                    out.push('x');
                } else if let Ok(value) = u32::from_str_radix(&digits, 16)
                    && let Some(c) = char::from_u32(value)
                {
                    out.push(c);
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn unescape_percent(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2]))
        {
            out.push(high * 16 + low);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn escape_component(component: &str) -> String {
    let mut out = String::with_capacity(component.len());
    for &b in component.as_bytes() {
        let escape = matches!(
            b,
            b' ' | b'"' | b'#' | b'%' | b';' | b'=' | b'@' | b'\\' | b'[' | b']' | 0x00
                ..=0x1f | 0x7f
        );
        if escape {
            out.push_str(&format!("%{b:02X}"));
        } else {
            out.push(b as char);
        }
    }
    out
}

/// Canonical scalar escaping for a QString value.
fn escape_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\x");
                out.push_str(&format!("{:x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn needs_quotes(value: &str) -> bool {
    value.starts_with(' ')
        || value.ends_with(' ')
        || value.contains(';')
        || value.contains('=')
        || value.contains(',')
}

fn scalar_text_token(value: &str) -> String {
    let escaped = escape_value(value);
    let body = if value.starts_with('@') {
        format!("@{escaped}")
    } else {
        escaped
    };
    if needs_quotes(value) {
        format!("\"{body}\"")
    } else {
        body
    }
}

fn special_token(token: String) -> String {
    if needs_quotes(&token) {
        format!("\"{token}\"")
    } else {
        token
    }
}

fn list_token(items: &[String]) -> String {
    if items.is_empty() {
        return "@Invalid()".to_owned();
    }
    if items.len() == 1 {
        return scalar_text_token(&items[0]);
    }
    items
        .iter()
        .map(|item| scalar_text_token(item))
        .collect::<Vec<_>>()
        .join(", ")
}

fn variant_token(value: &Variant) -> Result<String, SettingsError> {
    let bytes = variant::encode_variant(value).map_err(SettingsError::Encode)?;
    Ok(special_token(format!(
        "@Variant({})",
        variant::render_variant_bytes(&bytes)
    )))
}

fn variant_list_token(items: &[Variant]) -> Result<String, SettingsError> {
    if items.is_empty() {
        return Ok("@Invalid()".to_owned());
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let part = match item {
            Variant::Bool(true) => "true".to_owned(),
            Variant::Bool(false) => "false".to_owned(),
            Variant::Int(n) => n.to_string(),
            Variant::Double(d) => format_real(*d),
            Variant::String(s) => scalar_text_token(s),
            Variant::Null => variant_token(item)?,
            Variant::Invalid => "@Invalid()".to_owned(),
            Variant::StringList(_) | Variant::Map(_) | Variant::List(_) | Variant::RectF(_) => {
                variant_token(item)?
            }
        };
        parts.push(part);
    }
    Ok(parts.join(", "))
}

/// Encode one decoded value as its canonical INI value token.
pub(crate) fn canonical_token(lookup: &Lookup) -> Result<String, SettingsError> {
    match lookup {
        Lookup::Missing => Ok(String::new()),
        Lookup::Invalid => Ok("@Invalid()".to_owned()),
        Lookup::Null => Ok("@Variant(\\0\\0\\0\\x94)".to_owned()),
        Lookup::Value(SettingValue::Text(text)) => Ok(scalar_text_token(text)),
        Lookup::Value(SettingValue::List(items)) => Ok(list_token(items)),
        Lookup::Value(SettingValue::VariantMap(map)) => variant_token(&Variant::Map(map.clone())),
        Lookup::Value(SettingValue::VariantList(items)) => variant_list_token(items),
        Lookup::Value(SettingValue::RectF(rect)) => variant_token(&Variant::RectF(*rect)),
        Lookup::Value(SettingValue::Opaque(token)) => Ok(token.clone()),
    }
}

/// Write entries in canonical Qt INI layout.
pub(crate) fn serialize_entries(
    entries: &BTreeMap<PathKey, Entry>,
) -> Result<Vec<u8>, SettingsError> {
    let mut sections: BTreeMap<String, Vec<(&PathKey, &Entry)>> = BTreeMap::new();
    for (path, entry) in entries {
        if path.is_empty() {
            continue;
        }
        let (section, _) = if path.len() >= 2 {
            (path[0].clone(), &path[1..])
        } else {
            (String::new(), &path[..])
        };
        sections.entry(section).or_default().push((path, entry));
    }
    let mut out = String::new();
    let mut first_section = true;
    for (section, mut rows) in sections {
        if rows.is_empty() {
            continue;
        }
        if !first_section {
            out.push('\n');
        }
        first_section = false;
        let header = if section.is_empty() {
            "General".to_owned()
        } else if section == "General" {
            "%General".to_owned()
        } else {
            escape_component(&section)
        };
        out.push('[');
        out.push_str(&header);
        out.push_str("]\n");
        rows.sort_by(|(a, _), (b, _)| {
            let ka = key_segments(a).join("/");
            let kb = key_segments(b).join("/");
            ka.cmp(&kb)
        });
        for (path, entry) in rows {
            let segments = key_segments(path);
            let key = segments
                .iter()
                .map(|segment| escape_component(segment))
                .collect::<Vec<_>>()
                .join("\\");
            out.push_str(&key);
            out.push('=');
            out.push_str(&entry.token);
            out.push('\n');
        }
    }
    Ok(out.into_bytes())
}

fn key_segments(path: &PathKey) -> &[String] {
    if path.len() >= 2 { &path[1..] } else { path }
}

/// Build a path from a display key like "appearance/mode", used by tests.
#[allow(dead_code)]
pub(crate) fn path_of_display(display: &str) -> PathKey {
    match display.split_once('/') {
        Some((category, name)) => split_path(category, name),
        None => split_path("", display),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_escaping_matches_qt_chars() {
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("abc".into()))).unwrap(),
            "abc"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("a b".into()))).unwrap(),
            "a b"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text(" leading".into()))).unwrap(),
            "\" leading\""
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("a;b".into()))).unwrap(),
            "\"a;b\""
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("a=b".into()))).unwrap(),
            "\"a=b\""
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("a,b".into()))).unwrap(),
            "\"a,b\""
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("@abc".into()))).unwrap(),
            "@@abc"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("@Invalid()".into()))).unwrap(),
            "@@Invalid()"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("a\"b\\c\nd\te".into()))).unwrap(),
            "a\\\"b\\\\c\\nd\\te"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("\u{1}".into()))).unwrap(),
            "\\x1"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::Text("café 日本語 😀".into()))).unwrap(),
            "café 日本語 😀"
        );
    }

    #[test]
    fn list_and_variant_tokens_match_fixture_shapes() {
        let list = vec![
            "alpha".to_owned(),
            "two words".to_owned(),
            "semi;colon".to_owned(),
            "quote\"here".to_owned(),
            "line\nbreak".to_owned(),
            String::new(),
        ];
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::List(list))).unwrap(),
            "alpha, two words, \"semi;colon\", quote\\\"here, line\\nbreak, "
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::List(vec!["solo".into()]))).unwrap(),
            "solo"
        );
        assert_eq!(
            canonical_token(&Lookup::Value(SettingValue::List(vec![]))).unwrap(),
            "@Invalid()"
        );
        assert_eq!(
            canonical_token(&Lookup::Null).unwrap(),
            "@Variant(\\0\\0\\0\\x94)"
        );
    }

    #[test]
    fn key_and_section_names_escape_like_qt() {
        assert_eq!(escape_component("with space"), "with%20space");
        assert_eq!(escape_component("with\"quote"), "with%22quote");
        assert_eq!(escape_component("with#hash"), "with%23hash");
        assert_eq!(escape_component("with%percent"), "with%25percent");
        assert_eq!(escape_component("with;semi"), "with%3Bsemi");
        assert_eq!(escape_component("with=eq"), "with%3Deq");
        assert_eq!(escape_component("with@at"), "with%40at");
        assert_eq!(escape_component("with[bracket]"), "with%5Bbracket%5D");
        assert_eq!(escape_component("with\\backslash"), "with%5Cbackslash");
        assert_eq!(unescape_percent("with%20space"), "with space");
        assert_eq!(unescape_percent("%3B%5C"), ";\\");
    }

    #[test]
    fn serializer_orders_sections_and_keys_and_uses_percent_general() {
        let mut map = BTreeMap::new();
        let put = |map: &mut BTreeMap<PathKey, Entry>, path: &[&str], token: &str| {
            map.insert(
                path.iter().map(|s| (*s).to_owned()).collect(),
                Entry {
                    lookup: Lookup::Value(SettingValue::Text(token.to_owned())),
                    token: token.to_owned(),
                },
            );
        };
        put(&mut map, &["Zeta", "b"], "1");
        put(&mut map, &["Zeta", "A"], "2");
        put(&mut map, &["General", "gg"], "2");
        put(&mut map, &["top"], "value");
        let bytes = serialize_entries(&map).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "[General]\ntop=value\n\n[%General]\ngg=2\n\n[Zeta]\nA=2\nb=1\n"
        );
    }

    #[test]
    fn parsing_handles_comments_duplicates_and_global_keys() {
        let mut warnings = Vec::new();
        let bytes = b"top=value\nother = spaced\n; comment\n[appearance]\nmode=dark\n[General]\ningeneral=yes\n[appearance]\npreviews=true\n";
        let entries = parse_bytes(bytes, &mut warnings);
        assert_eq!(
            entries.get(&vec!["mode".to_owned()]).map(|e| &e.lookup),
            None
        );
        assert_eq!(
            entries
                .get(&vec!["appearance".to_owned(), "mode".into()])
                .map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("dark".into())))
        );
        assert_eq!(
            entries
                .get(&vec!["appearance".to_owned(), "previews".into()])
                .map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("true".into())))
        );
        assert_eq!(
            entries.get(&vec!["top".to_owned()]).map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("value".into())))
        );
        assert_eq!(
            entries.get(&vec!["other".to_owned()]).map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("spaced".into())))
        );
        assert_eq!(
            entries
                .get(&vec!["ingeneral".to_owned()])
                .map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("yes".into())))
        );
    }

    #[test]
    fn malformed_input_is_bounded_and_never_panics() {
        let mut warnings = Vec::new();
        let malformed = b"\xef\xbb\xbf[appearance]\r\nmode=dark\r\nno equals\r\n=value\r\nkey9=\"unterminated\nkey10=after\r\n[bad\r\n\xff\xfe=x\n";
        let entries = parse_bytes(malformed, &mut warnings);
        assert!(!warnings.is_empty());
        assert_eq!(
            entries
                .get(&vec!["appearance".to_owned(), "mode".into()])
                .map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("dark".into())))
        );
        assert_eq!(
            entries
                .get(&vec!["appearance".to_owned(), "key10".into()])
                .map(|e| &e.lookup),
            Some(&Lookup::Value(SettingValue::Text("after".into())))
        );
    }
}
