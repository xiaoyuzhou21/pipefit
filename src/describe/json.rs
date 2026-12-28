//! Minimal JSON parser/serializer (zero-dependency constraint).
//! Enough for MCP config files and MCP stdio JSON-RPC. Not a general JSON library.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(BTreeMap<String, Value>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(m) => m.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_obj(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Obj(m) => Some(m),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn to_string_compact(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
    fn write(&self, out: &mut String) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 9e15 {
                    out.push_str(&format!("{}", *n as i64));
                } else {
                    out.push_str(&format!("{n}"));
                }
            }
            Value::Str(s) => write_escaped(out, s),
            Value::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Value::Obj(m) => {
                out.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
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

pub fn escape(s: &str) -> String {
    let mut out = String::new();
    write_escaped(&mut out, s);
    out
}

fn write_escaped(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Same nesting cap as the main parser (`src/json.rs`): MCP configs and
/// probe responses are untrusted input, and unbounded recursion here
/// turned a deeply nested document into a stack-overflow abort.
const MAX_DEPTH: usize = 128;

pub fn parse(input: &str) -> Result<Value, String> {
    let bytes: Vec<char> = input.chars().collect();
    let mut p = Parser {
        chars: &bytes,
        pos: 0,
    };
    p.skip_ws();
    let v = p.value(0)?;
    p.skip_ws();
    if p.pos != p.chars.len() {
        return Err(format!("trailing characters at {}", p.pos));
    }
    Ok(v)
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }
    fn skip_ws(&mut self) {
        // RFC 8259 whitespace only. `char::is_whitespace` also accepts
        // NBSP, vertical tab, form feed etc., so a config the real
        // host rejects parsed here as clean.
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }
    fn expect(&mut self, want: char) -> Result<(), String> {
        self.skip_ws();
        if self.bump() == Some(want) {
            Ok(())
        } else {
            Err(format!("expected '{want}' at {}", self.pos))
        }
    }
    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err("nesting too deep".to_string());
        }
        self.skip_ws();
        match self.peek() {
            Some('{') => {
                self.bump();
                let mut map = BTreeMap::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.bump();
                    return Ok(Value::Obj(map));
                }
                loop {
                    self.skip_ws();
                    let key = match self.value(depth + 1)? {
                        Value::Str(s) => s,
                        _ => return Err(format!("object key must be string at {}", self.pos)),
                    };
                    self.expect(':')?;
                    let val = self.value(depth + 1)?;
                    map.insert(key, val);
                    self.skip_ws();
                    match self.bump() {
                        Some(',') => continue,
                        Some('}') => break,
                        other => return Err(format!("expected , or }} got {other:?}")),
                    }
                }
                Ok(Value::Obj(map))
            }
            Some('[') => {
                self.bump();
                let mut arr = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.bump();
                    return Ok(Value::Arr(arr));
                }
                loop {
                    arr.push(self.value(depth + 1)?);
                    self.skip_ws();
                    match self.bump() {
                        Some(',') => continue,
                        Some(']') => break,
                        other => return Err(format!("expected , or ] got {other:?}")),
                    }
                }
                Ok(Value::Arr(arr))
            }
            Some('"') => Ok(Value::Str(self.string()?)),
            Some('t') => self.literal("true", Value::Bool(true)),
            Some('f') => self.literal("false", Value::Bool(false)),
            Some('n') => self.literal("null", Value::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            other => Err(format!("unexpected {other:?} at {}", self.pos)),
        }
    }
    fn literal(&mut self, lit: &str, val: Value) -> Result<Value, String> {
        for want in lit.chars() {
            if self.bump() != Some(want) {
                return Err(format!("bad literal, expected {lit}"));
            }
        }
        Ok(val)
    }
    fn number(&mut self) -> Result<Value, String> {
        // Strict RFC 8259 grammar, same as the main parser: the old
        // scan-any-of-`-+ .eE` loop accepted `01`, `-.5`, `1.` and
        // turned `1e999` into infinity (serialized back as `inf`).
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        match self.peek() {
            Some('0') => self.pos += 1,
            Some('1'..='9') => {
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("bad number at {}", start)),
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(format!("bad number at {}", start));
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(format!("bad number at {}", start));
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let s: String = self.chars[start..self.pos].iter().collect();
        let n: f64 = s.parse().map_err(|e| format!("bad number {s}: {e}"))?;
        if !n.is_finite() {
            return Err(format!("number out of range {s}"));
        }
        Ok(Value::Num(n))
    }
    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            match self.bump() {
                None => return Err("unterminated string".into()),
                Some('"') => break,
                Some('\\') => match self.bump() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000c}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let hi = self.hex4()?;
                        if (0xd800..0xdc00).contains(&hi) {
                            // Surrogate pair only if a `\u` escape
                            // actually follows; peek instead of
                            // bump-eating, which used to swallow a
                            // following escape (`\ud800\n` lost the
                            // newline) or plain characters.
                            let pair_follows = self.chars.get(self.pos) == Some(&'\\')
                                && self.chars.get(self.pos + 1) == Some(&'u');
                            if pair_follows {
                                self.pos += 2;
                                let lo = self.hex4()?;
                                if (0xdc00..0xe000).contains(&lo) {
                                    let cp = 0x10000 + ((hi - 0xd800) << 10) + (lo - 0xdc00);
                                    out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                                } else {
                                    out.push('\u{fffd}');
                                    out.push(char::from_u32(lo).unwrap_or('\u{fffd}'));
                                }
                            } else {
                                out.push('\u{fffd}');
                            }
                        } else {
                            out.push(char::from_u32(hi).unwrap_or('\u{fffd}'));
                        }
                    }
                    other => return Err(format!("bad escape {other:?}")),
                },
                // Raw control characters are invalid in JSON strings;
                // the main parser already rejects them.
                Some(c) if (c as u32) < 0x20 => {
                    return Err("control character in string".into());
                }
                Some(c) => out.push(c),
            }
        }
        Ok(out)
    }
    fn hex4(&mut self) -> Result<u32, String> {
        let mut v = 0u32;
        for _ in 0..4 {
            let c = self.bump().ok_or("short \\u escape")?;
            v = v * 16 + c.to_digit(16).ok_or("bad hex digit")?;
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let v = parse(r#"{"a":[1,true,null,"x\n中"],"b":{"c":1.5}}"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_arr().unwrap().len(), 4);
        let s = v.to_string_compact();
        assert_eq!(parse(&s).unwrap(), v);
    }
    #[test]
    fn surrogate_pair() {
        let v = parse(r#""\ud83d\ude00""#).unwrap();
        assert_eq!(v.as_str().unwrap(), "😀");
    }
    #[test]
    fn rejects_deep_nesting_instead_of_overflowing() {
        // Regression: unbounded recursion aborted the process (stack
        // overflow) on a deeply nested MCP config / probe response.
        let deep_arr = "[".repeat(10_000) + &"]".repeat(10_000);
        assert_eq!(parse(&deep_arr).unwrap_err(), "nesting too deep");
        let deep_obj = "{\"a\":".repeat(10_000) + "1" + &"}".repeat(10_000);
        assert_eq!(parse(&deep_obj).unwrap_err(), "nesting too deep");
        // Ordinary nesting well under the cap still parses.
        let ok = "[".repeat(64) + "1" + &"]".repeat(64);
        assert!(parse(&ok).is_ok());
    }
    #[test]
    fn rejects_garbage() {
        assert!(parse("{oops}").is_err());
        assert!(parse("{} extra").is_err());
    }
    #[test]
    fn rejects_non_rfc8259_documents() {
        // Regression: `01` args and a raw newline inside a string in
        // an MCP config were reported clean, though the real host
        // rejects that config outright.
        for bad in [
            "01",
            "-.5",
            "1.",
            "1e",
            "1e999",
            "{\"a\":01}",
            "{\"a\":\"x\ny\"}",
            "\u{00a0}{}",
            "{\u{000b}\"a\":1}",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} must be rejected");
        }
        for good in ["0", "-0.5e+2", " { \"a\" : [ 1 , 2 ] } "] {
            assert!(parse(good).is_ok(), "{good:?} must parse");
        }
    }
    #[test]
    fn lone_high_surrogate_keeps_following_escape() {
        assert_eq!(
            parse(r#""\ud800A""#).unwrap().as_str().unwrap(),
            "\u{fffd}A"
        );
        assert_eq!(
            parse(r#""\ud800\n""#).unwrap().as_str().unwrap(),
            "\u{fffd}\n"
        );
    }
}
