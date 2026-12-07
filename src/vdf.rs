//! Valve KeyValues readers: the text format (`.vdf`, `.acf`) and the binary format
//! (`appcache/stats/*.bin`, `appcache/appinfo.vdf`). Read-only.

use std::fmt;

/// A KeyValues node. Keys keep their order; lookups ignore ASCII case, like Steam.
#[derive(Clone, Debug, PartialEq)]
pub enum Kv {
    Str(String),
    Int(i32),
    Float(f32),
    U64(u64),
    I64(i64),
    Obj(Vec<(String, Kv)>),
}

impl Kv {
    pub fn get(&self, key: &str) -> Option<&Kv> {
        match self {
            Kv::Obj(items) => items
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// Follows a path of keys.
    pub fn path(&self, keys: &[&str]) -> Option<&Kv> {
        keys.iter().try_fold(self, |node, k| node.get(k))
    }

    pub fn entries(&self) -> &[(String, Kv)] {
        match self {
            Kv::Obj(items) => items,
            _ => &[],
        }
    }

    /// The value as text; numbers are formatted.
    pub fn as_str(&self) -> Option<String> {
        match self {
            Kv::Str(s) => Some(s.clone()),
            Kv::Int(v) => Some(v.to_string()),
            Kv::Float(v) => Some(v.to_string()),
            Kv::U64(v) => Some(v.to_string()),
            Kv::I64(v) => Some(v.to_string()),
            Kv::Obj(_) => None,
        }
    }

    /// The value as an integer; text is parsed.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Kv::Str(s) => s.trim().parse().ok(),
            Kv::Int(v) => Some(i64::from(*v)),
            Kv::U64(v) => i64::try_from(*v).ok(),
            Kv::I64(v) => Some(*v),
            Kv::Float(v) => Some(*v as i64),
            Kv::Obj(_) => None,
        }
    }

    pub fn str_at(&self, key: &str) -> Option<String> {
        self.get(key).and_then(Kv::as_str)
    }

    pub fn i64_at(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Kv::as_i64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VdfError(pub String);

impl fmt::Display for VdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for VdfError {}

fn err(msg: impl Into<String>) -> VdfError {
    VdfError(msg.into())
}

// ---------------------------------------------------------------- text format

/// Parses text KeyValues into an object holding the top-level pairs.
pub fn parse_text(input: &str) -> Result<Kv, VdfError> {
    let mut chars = input.chars().peekable();
    let items = parse_text_obj(&mut chars, true)?;
    Ok(Kv::Obj(items))
}

fn parse_text_obj(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    top: bool,
) -> Result<Vec<(String, Kv)>, VdfError> {
    let mut items = Vec::new();
    loop {
        match next_token(chars)? {
            None if top => return Ok(items),
            None => return Err(err("unexpected end of file inside a block")),
            Some(Token::Close) if !top => return Ok(items),
            Some(Token::Close) => return Err(err("unexpected '}'")),
            Some(Token::Open) => return Err(err("unexpected '{'")),
            Some(Token::Text(key)) => match next_token(chars)? {
                Some(Token::Text(value)) => items.push((key, Kv::Str(value))),
                Some(Token::Open) => items.push((key, Kv::Obj(parse_text_obj(chars, false)?))),
                _ => return Err(err(format!("missing value for key {key:?}"))),
            },
        }
    }
}

enum Token {
    Text(String),
    Open,
    Close,
}

fn next_token(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Result<Option<Token>, VdfError> {
    loop {
        match chars.peek().copied() {
            None => return Ok(None),
            Some(c) if c.is_whitespace() => {
                chars.next();
            }
            Some('/') => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                } else {
                    return Ok(Some(Token::Text(read_bare(chars, "/".into()))));
                }
            }
            Some('[') => {
                // Conditional like [$WIN32]: ignored.
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
            }
            Some('{') => {
                chars.next();
                return Ok(Some(Token::Open));
            }
            Some('}') => {
                chars.next();
                return Ok(Some(Token::Close));
            }
            Some('"') => {
                chars.next();
                let mut s = String::new();
                loop {
                    match chars.next() {
                        None => return Err(err("unterminated string")),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('\\') => s.push('\\'),
                            Some('"') => s.push('"'),
                            Some(other) => {
                                s.push('\\');
                                s.push(other);
                            }
                            None => return Err(err("unterminated string")),
                        },
                        Some(c) => s.push(c),
                    }
                }
                return Ok(Some(Token::Text(s)));
            }
            Some(_) => return Ok(Some(Token::Text(read_bare(chars, String::new())))),
        }
    }
}

fn read_bare(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, mut s: String) -> String {
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
            break;
        }
        s.push(c);
        chars.next();
    }
    s
}

// -------------------------------------------------------------- binary format

const T_OBJ: u8 = 0;
const T_STR: u8 = 1;
const T_INT: u8 = 2;
const T_FLOAT: u8 = 3;
const T_PTR: u8 = 4;
const T_WSTR: u8 = 5;
const T_COLOR: u8 = 6;
const T_U64: u8 = 7;
const T_END: u8 = 8;
const T_I64: u8 = 10;
const T_END_ALT: u8 = 11;

/// Reads binary KeyValues. With `strings`, keys are 32-bit indexes into that table
/// (appinfo.vdf v29); otherwise keys are null-terminated strings.
pub struct BinReader<'a> {
    data: &'a [u8],
    pos: usize,
    strings: Option<&'a [String]>,
}

impl<'a> BinReader<'a> {
    pub fn new(data: &'a [u8], strings: Option<&'a [String]>) -> Self {
        Self {
            data,
            pos: 0,
            strings,
        }
    }

    pub fn at(data: &'a [u8], pos: usize, strings: Option<&'a [String]>) -> Self {
        Self { data, pos, strings }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], VdfError> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.data.len())
            .ok_or_else(|| err("binary data ended early"))?;
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, VdfError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, VdfError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, VdfError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    fn cstr(&mut self) -> Result<String, VdfError> {
        let rest = &self.data[self.pos..];
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| err("unterminated binary string"))?;
        let s = String::from_utf8_lossy(&rest[..len]).into_owned();
        self.pos += len + 1;
        Ok(s)
    }

    fn key(&mut self) -> Result<String, VdfError> {
        match self.strings {
            Some(table) => {
                let i = self.u32()? as usize;
                table
                    .get(i)
                    .cloned()
                    .ok_or_else(|| err("string table index out of range"))
            }
            None => self.cstr(),
        }
    }

    /// Reads pairs until the end marker of the current object.
    pub fn object(&mut self) -> Result<Kv, VdfError> {
        let mut items = Vec::new();
        loop {
            let t = self.u8()?;
            if t == T_END || t == T_END_ALT {
                return Ok(Kv::Obj(items));
            }
            let key = self.key()?;
            let value = match t {
                T_OBJ => self.object()?,
                T_STR => Kv::Str(self.cstr()?),
                T_INT | T_PTR | T_COLOR => Kv::Int(self.u32()? as i32),
                T_FLOAT => Kv::Float(f32::from_bits(self.u32()?)),
                T_U64 => Kv::U64(self.u64()?),
                T_I64 => Kv::I64(self.u64()? as i64),
                T_WSTR => {
                    // UTF-16LE, null-terminated.
                    let mut units = Vec::new();
                    loop {
                        let b = self.take(2)?;
                        let u = u16::from_le_bytes([b[0], b[1]]);
                        if u == 0 {
                            break;
                        }
                        units.push(u);
                    }
                    Kv::Str(String::from_utf16_lossy(&units))
                }
                other => return Err(err(format!("unknown binary type {other}"))),
            };
            items.push((key, value));
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }
}

/// Parses a whole binary KeyValues file (stats schema or user stats).
pub fn parse_binary(data: &[u8]) -> Result<Kv, VdfError> {
    BinReader::new(data, None).object()
}

/// Reads the `common/name` and `common/type` of selected apps from `appinfo.vdf`.
/// Supports versions 27, 28 and 29. Apps not in `wanted` are skipped without parsing.
pub fn appinfo_names(
    data: &[u8],
    wanted: &std::collections::BTreeSet<u32>,
) -> Result<std::collections::BTreeMap<u32, (String, String)>, VdfError> {
    let mut r = BinReader::new(data, None);
    let magic = r.u32()?;
    let _universe = r.u32()?;
    let (header_skip, strings) = match magic {
        0x0756_4427 => (40usize, None),
        0x0756_4428 => (60usize, None),
        0x0756_4429 => {
            let offset = r.u64()? as usize;
            let mut t = BinReader::at(data, offset, None);
            let count = t.u32()? as usize;
            let mut table = Vec::with_capacity(count.min(1 << 20));
            for _ in 0..count {
                table.push(t.cstr()?);
            }
            (60usize, Some(table))
        }
        other => return Err(err(format!("unsupported appinfo.vdf version {other:#x}"))),
    };
    let mut out = std::collections::BTreeMap::new();
    loop {
        let app_id = r.u32()?;
        if app_id == 0 {
            break;
        }
        let size = r.u32()? as usize;
        let start = r.pos();
        let end = start
            .checked_add(size)
            .filter(|&e| e <= data.len())
            .ok_or_else(|| err("appinfo entry runs past the end"))?;
        if wanted.contains(&app_id) {
            let mut kv = BinReader::at(data, start + header_skip, strings.as_deref());
            if let Ok(root) = kv.object() {
                let common = root.path(&["appinfo", "common"]);
                if let Some(name) = common.and_then(|c| c.str_at("name")) {
                    let kind = common.and_then(|c| c.str_at("type")).unwrap_or_default();
                    out.insert(app_id, (name, kind));
                }
            }
        }
        r = BinReader::at(data, end, None);
        if out.len() == wanted.len() {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_nested_and_escapes() {
        let src = r#"
            "AppState"
            {
                "appid"   "42"
                // comment
                "name"    "Some \"quoted\" game"
                "Nested" { "Key" "v" }
                bare value
            }
        "#;
        let kv = parse_text(src).unwrap();
        let app = kv.get("appstate").unwrap();
        assert_eq!(app.i64_at("APPID"), Some(42));
        assert_eq!(app.str_at("name").as_deref(), Some("Some \"quoted\" game"));
        assert_eq!(
            app.path(&["nested", "key"]).and_then(Kv::as_str).as_deref(),
            Some("v")
        );
        assert_eq!(app.str_at("bare").as_deref(), Some("value"));
    }

    #[test]
    fn text_errors_are_reported() {
        assert!(parse_text("\"a\" {").is_err());
        assert!(parse_text("\"a\" \"b").is_err());
        assert!(parse_text("}").is_err());
    }

    fn bin_str(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    #[test]
    fn binary_types() {
        let mut b = Vec::new();
        b.push(T_OBJ);
        bin_str(&mut b, "root");
        b.push(T_STR);
        bin_str(&mut b, "name");
        bin_str(&mut b, "Game");
        b.push(T_INT);
        bin_str(&mut b, "data");
        b.extend_from_slice(&(-5i32).to_le_bytes());
        b.push(T_FLOAT);
        bin_str(&mut b, "f");
        b.extend_from_slice(&1.5f32.to_bits().to_le_bytes());
        b.push(T_U64);
        bin_str(&mut b, "big");
        b.extend_from_slice(&7u64.to_le_bytes());
        b.push(T_END);
        b.push(T_END);
        let kv = parse_binary(&b).unwrap();
        let root = kv.get("ROOT").unwrap();
        assert_eq!(root.str_at("name").as_deref(), Some("Game"));
        assert_eq!(root.i64_at("data"), Some(-5));
        assert_eq!(root.get("f"), Some(&Kv::Float(1.5)));
        assert_eq!(root.i64_at("big"), Some(7));
    }

    #[test]
    fn binary_truncated_is_an_error() {
        let b = [T_INT, b'x', 0, 1, 2];
        assert!(parse_binary(&b).is_err());
    }

    #[test]
    fn appinfo_v29_reads_names() {
        // String table: 0 appinfo, 1 common, 2 name, 3 type.
        let strings = ["appinfo", "common", "name", "type"];
        let mut kv = Vec::new();
        kv.push(T_OBJ);
        kv.extend_from_slice(&0u32.to_le_bytes());
        kv.push(T_OBJ);
        kv.extend_from_slice(&1u32.to_le_bytes());
        kv.push(T_STR);
        kv.extend_from_slice(&2u32.to_le_bytes());
        bin_str(&mut kv, "Test Game");
        kv.push(T_STR);
        kv.extend_from_slice(&3u32.to_le_bytes());
        bin_str(&mut kv, "Game");
        kv.extend_from_slice(&[T_END, T_END, T_END]);

        let mut entry = vec![0u8; 60];
        entry.extend_from_slice(&kv);

        let mut file = Vec::new();
        file.extend_from_slice(&0x0756_4429u32.to_le_bytes());
        file.extend_from_slice(&1u32.to_le_bytes());
        let table_offset_pos = file.len();
        file.extend_from_slice(&0u64.to_le_bytes());
        file.extend_from_slice(&123u32.to_le_bytes());
        file.extend_from_slice(&(entry.len() as u32).to_le_bytes());
        file.extend_from_slice(&entry);
        file.extend_from_slice(&0u32.to_le_bytes());
        let table_offset = file.len() as u64;
        file[table_offset_pos..table_offset_pos + 8].copy_from_slice(&table_offset.to_le_bytes());
        file.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        for s in strings {
            bin_str(&mut file, s);
        }

        let wanted = [123u32].into_iter().collect();
        let names = appinfo_names(&file, &wanted).unwrap();
        assert_eq!(
            names.get(&123),
            Some(&("Test Game".to_owned(), "Game".to_owned()))
        );
    }
}
