//! Minimal `no_std` JSON parser for embedded Minecraft worldgen data.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

#[allow(dead_code)]
impl Json {
    pub(crate) fn parse(input: &str) -> Result<Json, &'static str> {
        let mut parser = Parser {
            bytes: input.as_bytes(),
            pos: 0,
        };
        parser.skip_ws();
        let value = parser.parse_value()?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err("trailing JSON data");
        }
        Ok(value)
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(map) => map.get(key),
            _ => None,
        }
    }

    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub(crate) fn as_i32(&self) -> Option<i32> {
        self.as_f64().map(|n| n as i32)
    }
    pub(crate) fn as_usize(&self) -> Option<usize> {
        self.as_f64().map(|n| n as usize)
    }
    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub(crate) fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }
    pub(crate) fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Object(o) => Some(o),
            _ => None,
        }
    }
    pub(crate) fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\n' | b'\t' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, b: u8) -> Result<(), &'static str> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err("invalid JSON character")
        }
    }

    fn parse_value(&mut self) -> Result<Json, &'static str> {
        self.skip_ws();
        match self.peek().ok_or("unexpected end of JSON")? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => Ok(Json::Str(self.parse_string()?)),
            b't' => {
                if self.bytes[self.pos..].starts_with(b"true") {
                    self.pos += 4;
                    Ok(Json::Bool(true))
                } else {
                    Err("invalid literal")
                }
            }
            b'f' => {
                if self.bytes[self.pos..].starts_with(b"false") {
                    self.pos += 5;
                    Ok(Json::Bool(false))
                } else {
                    Err("invalid literal")
                }
            }
            b'n' => {
                if self.bytes[self.pos..].starts_with(b"null") {
                    self.pos += 4;
                    Ok(Json::Null)
                } else {
                    Err("invalid literal")
                }
            }
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err("unexpected JSON token"),
        }
    }

    fn parse_object(&mut self) -> Result<Json, &'static str> {
        self.expect(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(map));
                }
                _ => return Err("expected comma or object end"),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, &'static str> {
        self.expect(b'[')?;
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(arr));
        }
        loop {
            arr.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(arr));
                }
                _ => return Err("expected comma or array end"),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, &'static str> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let b = *self.bytes.get(self.pos).ok_or("unterminated string")?;
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *self.bytes.get(self.pos).ok_or("bad escape")?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if let Some(c) = char::from_u32(code as u32) {
                                out.push(c);
                            } else {
                                out.push('\u{fffd}');
                            }
                        }
                        _ => return Err("bad escape"),
                    }
                }
                _ => {
                    if b < 0x80 {
                        out.push(b as char);
                    } else if b & 0xE0 == 0xC0 {
                        let b2 = *self.bytes.get(self.pos).ok_or("bad utf8")?;
                        self.pos += 1;
                        let cp = (((b & 0x1F) as u32) << 6) | ((b2 & 0x3F) as u32);
                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                    } else if b & 0xF0 == 0xE0 {
                        let b2 = *self.bytes.get(self.pos).ok_or("bad utf8")?;
                        let b3 = *self.bytes.get(self.pos + 1).ok_or("bad utf8")?;
                        self.pos += 2;
                        let cp = (((b & 0x0F) as u32) << 12)
                            | (((b2 & 0x3F) as u32) << 6)
                            | ((b3 & 0x3F) as u32);
                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                    } else if b & 0xF8 == 0xF0 {
                        let b2 = *self.bytes.get(self.pos).ok_or("bad utf8")?;
                        let b3 = *self.bytes.get(self.pos + 1).ok_or("bad utf8")?;
                        let b4 = *self.bytes.get(self.pos + 2).ok_or("bad utf8")?;
                        self.pos += 3;
                        let cp = (((b & 0x07) as u32) << 18)
                            | (((b2 & 0x3F) as u32) << 12)
                            | (((b3 & 0x3F) as u32) << 6)
                            | ((b4 & 0x3F) as u32);
                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                    } else {
                        return Err("bad utf8");
                    }
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, &'static str> {
        let mut value = 0u16;
        for _ in 0..4 {
            let b = *self.bytes.get(self.pos).ok_or("bad unicode escape")?;
            self.pos += 1;
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => return Err("bad unicode escape"),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Json, &'static str> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let s = core::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "bad number")?;
        let n: f64 = s.parse().map_err(|_| "bad number")?;
        Ok(Json::Number(n))
    }
}
