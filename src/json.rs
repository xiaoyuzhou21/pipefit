//! Minimal JSON value + parser + serializer (zero dependencies).
//!
//! Just enough for the MCP stdio transport and for reading a baseline
//! report back in `--baseline`. Not a general-purpose JSON library:
//! numbers are f64, object key order is preserved as inserted.

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    pub fn to_string_compact(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15 {
                    out.push_str(&format!("{}", *n as i64));
                } else {
                    out.push_str(&format!("{}", n));
                }
            }
            Json::Str(s) => write_escaped(out, s),
            Json::Arr(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Obj(pairs) => {
                out.push('{');
                for (i, (k, v)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_escaped(out, k);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

pub fn write_escaped(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn escape(s: &str) -> String {
    let mut out = String::new();
    write_escaped(&mut out, s);
    // Strip the surrounding quotes for callers that add their own.
    out[1..out.len() - 1].to_string()
}

const MAX_DEPTH: usize = 128;

pub fn parse(input: &str) -> Result<Json, String> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let value = parse_value(bytes, &mut pos, 0)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing characters at byte {}", pos));
    }
    Ok(value)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

fn parse_value(bytes: &[u8], pos: &mut usize, depth: usize) -> Result<Json, String> {
    if depth > MAX_DEPTH {
        return Err("nesting too deep".to_string());
    }
    skip_ws(bytes, pos);
    let Some(&b) = bytes.get(*pos) else {
        return Err("unexpected end of input".to_string());
    };
    match b {
        b'{' => {
            *pos += 1;
            let mut pairs = Vec::new();
            skip_ws(bytes, pos);
            if bytes.get(*pos) == Some(&b'}') {
                *pos += 1;
                return Ok(Json::Obj(pairs));
            }
            loop {
                skip_ws(bytes, pos);
                let key = match parse_value(bytes, pos, depth + 1)? {
                    Json::Str(s) => s,
                    _ => return Err("object key must be a string".to_string()),
                };
                skip_ws(bytes, pos);
                if bytes.get(*pos) != Some(&b':') {
                    return Err("expected ':' in object".to_string());
                }
                *pos += 1;
                let value = parse_value(bytes, pos, depth + 1)?;
                pairs.push((key, value));
                skip_ws(bytes, pos);
                match bytes.get(*pos) {
                    Some(b',') => *pos += 1,
                    Some(b'}') => {
                        *pos += 1;
                        return Ok(Json::Obj(pairs));
                    }
                    _ => return Err("expected ',' or '}' in object".to_string()),
                }
            }
        }
        b'[' => {
            *pos += 1;
            let mut items = Vec::new();
            skip_ws(bytes, pos);
            if bytes.get(*pos) == Some(&b']') {
                *pos += 1;
                return Ok(Json::Arr(items));
            }
            loop {
                items.push(parse_value(bytes, pos, depth + 1)?);
                skip_ws(bytes, pos);
                match bytes.get(*pos) {
                    Some(b',') => *pos += 1,
                    Some(b']') => {
                        *pos += 1;
                        return Ok(Json::Arr(items));
                    }
                    _ => return Err("expected ',' or ']' in array".to_string()),
                }
            }
        }
        b'"' => Ok(Json::Str(parse_string(bytes, pos)?)),
        b't' => expect_lit(bytes, pos, "true", Json::Bool(true)),
        b'f' => expect_lit(bytes, pos, "false", Json::Bool(false)),
        b'n' => expect_lit(bytes, pos, "null", Json::Null),
        b'-' | b'0'..=b'9' => parse_number(bytes, pos),
        _ => Err(format!("unexpected byte 0x{:02x} at {}", b, pos)),
    }
}

fn expect_lit(bytes: &[u8], pos: &mut usize, lit: &str, value: Json) -> Result<Json, String> {
    if bytes[*pos..].starts_with(lit.as_bytes()) {
        *pos += lit.len();
        Ok(value)
    } else {
        Err(format!("invalid literal at byte {}", pos))
    }
}

fn parse_number(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    // Strict RFC 8259 grammar: -?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?
    // The lenient version accepted `01`, `-.5` and `1.` — documents the
    // real host rejects — and `1e999` became f64 infinity, which the
    // serializer then wrote back as the invalid JSON token `inf`.
    let start = *pos;
    if bytes.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    match bytes.get(*pos) {
        Some(b'0') => *pos += 1,
        Some(b'1'..=b'9') => {
            while matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
                *pos += 1;
            }
        }
        _ => return Err(format!("bad number at byte {}", start)),
    }
    if bytes.get(*pos) == Some(&b'.') {
        *pos += 1;
        if !matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            return Err(format!("bad number at byte {}", start));
        }
        while matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            *pos += 1;
        }
    }
    if matches!(bytes.get(*pos), Some(b'e') | Some(b'E')) {
        *pos += 1;
        if matches!(bytes.get(*pos), Some(b'+') | Some(b'-')) {
            *pos += 1;
        }
        if !matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            return Err(format!("bad number at byte {}", start));
        }
        while matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            *pos += 1;
        }
    }
    let text = std::str::from_utf8(&bytes[start..*pos]).map_err(|_| "bad number")?;
    let n: f64 = text.parse().map_err(|_| format!("bad number `{}`", text))?;
    if !n.is_finite() {
        return Err(format!("number out of range `{}`", text));
    }
    Ok(Json::Num(n))
}

fn parse_string(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
    // Caller guarantees bytes[*pos] == '"'. Input is &str, so raw bytes
    // outside escapes are valid UTF-8 sequences; copy them through.
    *pos += 1;
    let mut out = String::new();
    loop {
        let Some(&b) = bytes.get(*pos) else {
            return Err("unterminated string".to_string());
        };
        match b {
            b'"' => {
                *pos += 1;
                return Ok(out);
            }
            b'\\' => {
                *pos += 1;
                let Some(&e) = bytes.get(*pos) else {
                    return Err("unterminated escape".to_string());
                };
                *pos += 1;
                match e {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let hi = parse_hex4(bytes, pos)?;
                        if (0xD800..0xDC00).contains(&hi) {
                            // High surrogate: expect a low surrogate pair.
                            if bytes.get(*pos) == Some(&b'\\') && bytes.get(*pos + 1) == Some(&b'u')
                            {
                                *pos += 2;
                                let lo = parse_hex4(bytes, pos)?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    let c = 0x10000
                                        + (((hi - 0xD800) as u32) << 10)
                                        + (lo - 0xDC00) as u32;
                                    out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                } else {
                                    // Lone high surrogate: replace it,
                                    // but keep the following escape's
                                    // character instead of dropping it.
                                    out.push('\u{FFFD}');
                                    out.push(char::from_u32(lo as u32).unwrap_or('\u{FFFD}'));
                                }
                            } else {
                                out.push('\u{FFFD}');
                            }
                        } else {
                            out.push(char::from_u32(hi as u32).unwrap_or('\u{FFFD}'));
                        }
                    }
                    _ => return Err("invalid escape".to_string()),
                }
            }
            _ => {
                // Copy one UTF-8 scalar.
                let rest =
                    std::str::from_utf8(&bytes[*pos..]).map_err(|_| "invalid UTF-8 in string")?;
                let c = rest.chars().next().ok_or("unterminated string")?;
                if (c as u32) < 0x20 {
                    return Err("control character in string".to_string());
                }
                out.push(c);
                *pos += c.len_utf8();
            }
        }
    }
}

fn parse_hex4(bytes: &[u8], pos: &mut usize) -> Result<u16, String> {
    if *pos + 4 > bytes.len() {
        return Err("bad \\u escape".to_string());
    }
    let text = std::str::from_utf8(&bytes[*pos..*pos + 4]).map_err(|_| "bad \\u escape")?;
    let value = u16::from_str_radix(text, 16).map_err(|_| "bad \\u escape")?;
    *pos += 4;
    Ok(value)
}

/// Chinese rendering of a JSON parse error (inner technical detail
/// of baseline parsing; English original stays available).
pub fn localize_error(en: &str) -> String {
    const EXACT: &[(&str, &str)] = &[
        ("nesting too deep", "嵌套太深"),
        ("unexpected end of input", "输入意外结束"),
        ("object key must be a string", "对象键必须是字符串"),
        ("expected ':' in object", "对象中应有 ':'"),
        ("expected ',' or '}' in object", "对象中应有 ',' 或 '}'"),
        ("expected ',' or ']' in array", "数组中应有 ',' 或 ']'"),
        ("unterminated string", "字符串未闭合"),
        ("unterminated escape", "转义未闭合"),
        ("invalid escape", "无效转义"),
        ("control character in string", "字符串中有控制字符"),
        ("bad \\u escape", "\\u 转义错误"),
    ];
    for (e, z) in EXACT {
        if en == *e {
            return z.to_string();
        }
    }
    if let Some(rest) = en.strip_prefix("trailing characters at byte ") {
        return format!("第 {} 字节处有多余字符", rest);
    }
    if let Some(rest) = en.strip_prefix("bad number at byte ") {
        return format!("第 {} 字节处数字无效", rest);
    }
    if let Some(rest) = en.strip_prefix("number out of range ") {
        return format!("数字超出范围 {}", rest);
    }
    if let Some(rest) = en.strip_prefix("invalid literal at byte ") {
        return format!("第 {} 字节处字面量无效", rest);
    }
    if let Some(rest) = en.strip_prefix("unexpected byte ") {
        return format!("意外的字节 {}", rest.replace(" at ", "，位于 "));
    }
    en.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let src = r#"{"a":[1,2.5,true,null,"x\ny\"z"],"b":{"c":"中文😀"},"n":-3e2}"#;
        let v = parse(src).unwrap();
        assert_eq!(v.get("n").unwrap().as_f64(), Some(-300.0));
        let again = parse(&v.to_string_compact()).unwrap();
        assert_eq!(v, again);
    }

    #[test]
    fn surrogate_pairs_and_escapes() {
        let v = parse(r#""\ud83d\ude00A""#).unwrap();
        assert_eq!(v.as_str(), Some("😀A"));
        assert_eq!(escape("a\"b\nc"), "a\\\"b\\nc");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("").is_err());
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("{} extra").is_err());
        assert!(parse(&"[".repeat(500)).is_err());
    }

    #[test]
    fn rejects_non_rfc8259_numbers() {
        // Regression: the lenient scanner accepted `01`, `-.5`, `1.`
        // (invalid JSON a real host rejects) and turned `1e999` into
        // infinity, which serialized back as the invalid token `inf`.
        for bad in [
            "01", "-.5", "1.", "1e", "1e+", "-", "-01", "1e999", "-1e999",
        ] {
            assert!(parse(bad).is_err(), "{bad} must be rejected");
            assert!(
                parse(&format!("[{bad}]")).is_err(),
                "[{bad}] must be rejected"
            );
        }
        for good in ["0", "-0", "10", "0.5", "-12.25e+3", "6E-2", "1e308"] {
            assert!(parse(good).is_ok(), "{good} must parse");
        }
    }

    #[test]
    fn lone_high_surrogate_keeps_following_escape() {
        let v = parse(r#""\ud800A""#).unwrap();
        assert_eq!(v.as_str(), Some("\u{FFFD}A"));
        let v = parse(r#""\ud800\n""#).unwrap();
        assert_eq!(v.as_str(), Some("\u{FFFD}\n"));
    }
}
