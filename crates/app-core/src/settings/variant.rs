//! Minimal Qt QDataStream/QVariant codec for the values Mailbox stores in settings.conf.
//!
//! Only the types observed in Qt 6.12 QML `Settings` are decoded. Any other type, any malformed
//! length, or any trailing byte is an error: callers keep the original token opaque and never
//! rewrite it.

use std::collections::BTreeMap;

/// A QRectF stored in a settings value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const ZERO: RectF = RectF {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// A decoded QVariant, for values inside a QVariantMap or QVariantList.
#[derive(Debug, Clone, PartialEq)]
pub enum Variant {
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    StringList(Vec<String>),
    Map(BTreeMap<String, Variant>),
    List(Vec<Variant>),
    RectF(RectF),
    Null,
    Invalid,
}

/// The top-level setting values that QML writes as `@Variant(...)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DecodedVariant {
    Null,
    Map(BTreeMap<String, Variant>),
    List(Vec<Variant>),
    RectF(RectF),
}

const TYPE_NULL: u32 = 0x94;
const TYPE_BOOL: u32 = 1;
const TYPE_INT: u32 = 2;
const TYPE_DOUBLE: u32 = 6;
const TYPE_MAP: u32 = 8;
const TYPE_LIST: u32 = 9;
const TYPE_STRING: u32 = 10;
const TYPE_STRINGLIST: u32 = 11;
const TYPE_RECTF: u32 = 20;

const MAX_ELEMENTS: usize = 1_000_000;

pub(crate) fn encode_variant(value: &Variant) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    write_variant(value, &mut out)?;
    Ok(out)
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn write_qstring(out: &mut Vec<u8>, text: &str) -> Result<(), String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let bytes = units
        .len()
        .checked_mul(2)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| "string is too long for QDataStream".to_owned())?;
    write_u32(out, bytes);
    for unit in units {
        out.extend_from_slice(&unit.to_be_bytes());
    }
    Ok(())
}

fn write_variant(value: &Variant, out: &mut Vec<u8>) -> Result<(), String> {
    match value {
        Variant::Bool(b) => {
            write_u32(out, TYPE_BOOL);
            out.push(u8::from(*b));
        }
        Variant::Int(n) => {
            let n =
                i32::try_from(*n).map_err(|_| "integer does not fit a QVariant int".to_owned())?;
            write_u32(out, TYPE_INT);
            out.extend_from_slice(&n.to_be_bytes());
        }
        Variant::Double(d) => {
            write_u32(out, TYPE_DOUBLE);
            out.extend_from_slice(&d.to_bits().to_be_bytes());
        }
        Variant::String(s) => {
            write_u32(out, TYPE_STRING);
            write_qstring(out, s)?;
        }
        Variant::StringList(items) => {
            let count = u32::try_from(items.len())
                .map_err(|_| "string list is too long for QDataStream".to_owned())?;
            write_u32(out, TYPE_STRINGLIST);
            write_u32(out, count);
            for item in items {
                write_qstring(out, item)?;
            }
        }
        Variant::Map(map) => {
            let count = u32::try_from(map.len())
                .map_err(|_| "map is too long for QDataStream".to_owned())?;
            write_u32(out, TYPE_MAP);
            write_u32(out, count);
            for (key, item) in map {
                write_qstring(out, key)?;
                write_variant(item, out)?;
            }
        }
        Variant::List(items) => {
            let count = u32::try_from(items.len())
                .map_err(|_| "list is too long for QDataStream".to_owned())?;
            write_u32(out, TYPE_LIST);
            write_u32(out, count);
            for item in items {
                write_variant(item, out)?;
            }
        }
        Variant::RectF(r) => {
            write_u32(out, TYPE_RECTF);
            for n in [r.x, r.y, r.width, r.height] {
                out.extend_from_slice(&n.to_bits().to_be_bytes());
            }
        }
        Variant::Null => write_u32(out, TYPE_NULL),
        Variant::Invalid => {
            return Err("cannot encode an invalid QVariant in a container".to_owned());
        }
    }
    Ok(())
}

pub(crate) fn decode_variant(bytes: &[u8]) -> Result<DecodedVariant, String> {
    let mut reader = Reader::new(bytes);
    let variant = reader.read_variant()?;
    if reader.pos != bytes.len() {
        return Err(format!(
            "{} trailing bytes after QVariant",
            bytes.len() - reader.pos
        ));
    }
    match variant {
        Variant::Null => Ok(DecodedVariant::Null),
        Variant::Map(map) => Ok(DecodedVariant::Map(map)),
        Variant::List(items) => Ok(DecodedVariant::List(items)),
        Variant::RectF(rect) => Ok(DecodedVariant::RectF(rect)),
        _ => Err("unsupported top-level QVariant type".to_owned()),
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(count)
            .ok_or_else(|| "length overflow".to_owned())?;
        if end > self.bytes.len() {
            return Err(format!(
                "truncated QVariant: need {count} bytes, have {}",
                self.remaining()
            ));
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_f64(&mut self) -> Result<f64, String> {
        let bytes = self.take(8)?;
        let mut arr = [0u8; 8];
        arr.copy_from_slice(bytes);
        Ok(f64::from_bits(u64::from_be_bytes(arr)))
    }

    fn read_qstring(&mut self) -> Result<String, String> {
        let bytes = self.read_u32()? as usize;
        if bytes % 2 != 0 {
            return Err("odd byte length for a UTF-16 string".to_owned());
        }
        let units = bytes / 2;
        if units > MAX_ELEMENTS {
            return Err("string has too many UTF-16 units".to_owned());
        }
        if bytes > self.remaining() {
            return Err("truncated UTF-16 string".to_owned());
        }
        let raw = self.take(bytes)?;
        let mut decoded = String::with_capacity(units);
        let iter = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair));
        for ch in char::decode_utf16(iter) {
            decoded.push(ch.unwrap_or(char::REPLACEMENT_CHARACTER));
        }
        Ok(decoded)
    }

    fn read_variant(&mut self) -> Result<Variant, String> {
        let type_id = self.read_u32()?;
        match type_id {
            TYPE_NULL => Ok(Variant::Null),
            TYPE_BOOL => Ok(Variant::Bool(self.read_u8()? != 0)),
            TYPE_INT => {
                let bytes = self.take(4)?;
                let n = i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                Ok(Variant::Int(i64::from(n)))
            }
            TYPE_DOUBLE => Ok(Variant::Double(self.read_f64()?)),
            TYPE_STRING => Ok(Variant::String(self.read_qstring()?)),
            TYPE_STRINGLIST => {
                let count = self.read_count(4)?;
                let mut items = Vec::with_capacity(count);
                for _ in 0..count {
                    items.push(self.read_qstring()?);
                }
                Ok(Variant::StringList(items))
            }
            TYPE_MAP => {
                let count = self.read_count(8)?;
                let mut map = BTreeMap::new();
                for _ in 0..count {
                    let key = self.read_qstring()?;
                    let value = self.read_variant()?;
                    map.insert(key, value);
                }
                Ok(Variant::Map(map))
            }
            TYPE_LIST => {
                let count = self.read_count(4)?;
                let mut items = Vec::with_capacity(count);
                for _ in 0..count {
                    items.push(self.read_variant()?);
                }
                Ok(Variant::List(items))
            }
            TYPE_RECTF => {
                let x = self.read_f64()?;
                let y = self.read_f64()?;
                let width = self.read_f64()?;
                let height = self.read_f64()?;
                Ok(Variant::RectF(RectF {
                    x,
                    y,
                    width,
                    height,
                }))
            }
            other => Err(format!("unsupported QVariant type id {other}")),
        }
    }

    fn read_count(&mut self, min_item_bytes: usize) -> Result<usize, String> {
        let count = self.read_u32()? as usize;
        if count > MAX_ELEMENTS {
            return Err("container has too many elements".to_owned());
        }
        let minimum = count
            .checked_mul(min_item_bytes)
            .ok_or_else(|| "container size overflow".to_owned())?;
        if minimum > self.remaining() {
            return Err("container count exceeds remaining bytes".to_owned());
        }
        Ok(count)
    }
}

/// Render bytes into the C-style escape syntax QSettings uses inside `@Variant(...)`.
pub(crate) fn render_variant_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    let mut after_escape = false;
    for &b in bytes {
        if after_escape && b.is_ascii_hexdigit() {
            out.push_str("\\x");
            out.push_str(&format!("{b:x}"));
            after_escape = true;
            continue;
        }
        match b {
            0 => {
                out.push_str("\\0");
                after_escape = true;
            }
            0x07 => {
                out.push_str("\\a");
                after_escape = true;
            }
            0x08 => {
                out.push_str("\\b");
                after_escape = true;
            }
            0x09 => {
                out.push_str("\\t");
                after_escape = true;
            }
            0x0b => {
                out.push_str("\\v");
                after_escape = true;
            }
            0x0c => {
                out.push_str("\\f");
                after_escape = true;
            }
            b'\n' => {
                out.push_str("\\n");
                after_escape = true;
            }
            b'\r' => {
                out.push_str("\\r");
                after_escape = true;
            }
            b'"' => {
                out.push_str("\\\"");
                after_escape = true;
            }
            b'\\' => {
                out.push_str("\\\\");
                after_escape = true;
            }
            0x20..=0x7e => {
                out.push(b as char);
                after_escape = false;
            }
            _ => {
                out.push_str("\\x");
                out.push_str(&format!("{b:x}"));
                after_escape = true;
            }
        }
    }
    out
}

/// Decode the C-style body of an `@Variant(...)` token into raw QDataStream bytes.
pub(crate) fn parse_variant_bytes(raw: &str) -> Result<Vec<u8>, String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            return Err("trailing backslash in variant token".to_owned());
        }
        let c = bytes[i];
        i += 1;
        match c {
            b'0' => out.push(0),
            b'a' => out.push(7),
            b'b' => out.push(8),
            b't' => out.push(9),
            b'n' => out.push(10),
            b'v' => out.push(11),
            b'f' => out.push(12),
            b'r' => out.push(13),
            b'\\' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            b'x' => {
                let start = i;
                let mut value: u32 = 0;
                let mut digits = 0;
                while i < bytes.len() && digits < 2 {
                    let d = match bytes[i] {
                        b'0'..=b'9' => (bytes[i] - b'0') as u32,
                        b'a'..=b'f' => (bytes[i] - b'a' + 10) as u32,
                        b'A'..=b'F' => (bytes[i] - b'A' + 10) as u32,
                        _ => break,
                    };
                    value = value * 16 + d;
                    i += 1;
                    digits += 1;
                }
                if digits == 0 || i == start {
                    return Err("bad hex escape in variant token".to_owned());
                }
                out.push(value as u8);
            }
            other => out.push(other),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_marker_round_trips() {
        let bytes = encode_variant(&Variant::Null).unwrap();
        assert_eq!(bytes, [0, 0, 0, 0x94]);
        assert_eq!(decode_variant(&bytes).unwrap(), DecodedVariant::Null);
    }

    #[test]
    fn empty_map_and_rectf_match_qt_bytes() {
        let empty = encode_variant(&Variant::Map(BTreeMap::new())).unwrap();
        assert_eq!(render_variant_bytes(&empty), "\\0\\0\\0\\b\\0\\0\\0\\0");
        let rect = encode_variant(&Variant::RectF(RectF::new(40.0, 50.0, 1280.0, 800.0))).unwrap();
        let text = render_variant_bytes(&rect);
        assert_eq!(
            text,
            "\\0\\0\\0\\x14@D\\0\\0\\0\\0\\0\\0@I\\0\\0\\0\\0\\0\\0@\\x94\\0\\0\\0\\0\\0\\0@\\x89\\0\\0\\0\\0\\0\\0"
        );
        assert_eq!(
            decode_variant(&parse_variant_bytes(&text).unwrap()).unwrap(),
            DecodedVariant::RectF(RectF::new(40.0, 50.0, 1280.0, 800.0))
        );
    }

    #[test]
    fn map_with_nested_values_decodes_and_reencodes() {
        let mut inner = BTreeMap::new();
        inner.insert("z".to_owned(), Variant::Bool(true));
        let mut map = BTreeMap::new();
        map.insert("a".to_owned(), Variant::String("one".to_owned()));
        map.insert("b".to_owned(), Variant::Int(2));
        map.insert("nested".to_owned(), Variant::Map(inner));
        let bytes = encode_variant(&Variant::Map(map.clone())).unwrap();
        assert_eq!(decode_variant(&bytes).unwrap(), DecodedVariant::Map(map));
    }

    #[test]
    fn malformed_lengths_and_unknown_types_are_errors() {
        for bytes in [
            vec![],
            vec![0, 0, 0],
            vec![0, 0, 0, 8, 0, 0, 0, 1],
            vec![0, 0, 0, 8, 255, 255, 255, 255],
            vec![0, 0, 0, 10, 0, 0, 0, 3, 0, 65, 0],
            vec![0, 0, 0, 99, 1, 2, 3],
            vec![0, 0, 0, 20, 0, 0, 0, 0],
            vec![0, 0, 0, 8, 0, 0, 0, 0, 1],
        ] {
            assert!(decode_variant(&bytes).is_err(), "{bytes:?}");
        }
    }

    #[test]
    fn variant_escape_text_round_trips_bytes() {
        let all: Vec<u8> = (0..=255).collect();
        let rendered = render_variant_bytes(&all);
        assert_eq!(parse_variant_bytes(&rendered).unwrap(), all);
    }
}
