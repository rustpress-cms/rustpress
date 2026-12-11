//! The block attributes of a delimiter as `wp_kses()` handles them since 7.2: `json_decode( $json, null, 512,
//! JSON_OBJECT_AS_ARRAY )` into PHP arrays, `filter_block_kses_value()` over them and `serialize_block_attributes()`.
//! PHP arrays are kept as they are (integer keys, lists), because the way they are written back depends on it: an
//! empty object comes back as `[]`, `{"0":"a"}` as `["a"]`.

/// An array key: PHP turns a string of a canonical integer into an integer.
#[derive(Clone, PartialEq, Debug)]
pub enum Key {
    Int(i64),
    Str(String),
}

impl Key {
    /// The key a string becomes (`$array[ $string ]`).
    pub fn from_string(s: String) -> Self {
        // `^(0|-?[1-9][0-9]*)$` within the range of an integer.
        let digits = s.strip_prefix('-').unwrap_or(&s);
        let canonical = s == "0"
            || (!digits.is_empty()
                && !digits.starts_with('0')
                && digits.bytes().all(|b| b.is_ascii_digit()));
        if canonical && let Ok(n) = s.parse::<i64>() {
            return Key::Int(n);
        }
        Key::Str(s)
    }
}

/// A PHP value from `json_decode()`.
#[derive(Clone, PartialEq, Debug)]
pub enum Php {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<(Key, Php)>),
}

/// `$array[ $key ] = $value`: an existing key keeps its place.
pub fn array_set(array: &mut Vec<(Key, Php)>, key: Key, value: Php) {
    if let Some(slot) = array.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
    } else {
        array.push((key, value));
    }
}

// ---------------------------------------------------------------------------------------------- json_decode

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
}

const MAX_DEPTH: usize = 512;

impl Parser<'_> {
    fn ws(&mut self) {
        while self.at < self.text.len()
            && matches!(self.text[self.at], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.at += 1;
        }
    }

    fn value(&mut self, depth: usize) -> Option<Php> {
        self.ws();
        match *self.text.get(self.at)? {
            b'{' => {
                // PHP counts the depth of arrays and objects; past 512 the input is refused.
                if depth >= MAX_DEPTH {
                    return None;
                }
                self.at += 1;
                let mut out = Vec::new();
                self.ws();
                if self.text.get(self.at) == Some(&b'}') {
                    self.at += 1;
                    return Some(Php::Arr(out));
                }
                loop {
                    self.ws();
                    if self.text.get(self.at) != Some(&b'"') {
                        return None;
                    }
                    let key = self.string()?;
                    self.ws();
                    if self.text.get(self.at) != Some(&b':') {
                        return None;
                    }
                    self.at += 1;
                    let value = self.value(depth + 1)?;
                    array_set(&mut out, Key::from_string(key), value);
                    self.ws();
                    match self.text.get(self.at)? {
                        b',' => self.at += 1,
                        b'}' => {
                            self.at += 1;
                            return Some(Php::Arr(out));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                if depth >= MAX_DEPTH {
                    return None;
                }
                self.at += 1;
                let mut out = Vec::new();
                self.ws();
                if self.text.get(self.at) == Some(&b']') {
                    self.at += 1;
                    return Some(Php::Arr(out));
                }
                loop {
                    let value = self.value(depth + 1)?;
                    out.push((Key::Int(out.len() as i64), value));
                    self.ws();
                    match self.text.get(self.at)? {
                        b',' => self.at += 1,
                        b']' => {
                            self.at += 1;
                            return Some(Php::Arr(out));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => self.string().map(Php::Str),
            b't' => self.literal(b"true", Php::Bool(true)),
            b'f' => self.literal(b"false", Php::Bool(false)),
            b'n' => self.literal(b"null", Php::Null),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn literal(&mut self, word: &[u8], value: Php) -> Option<Php> {
        if self.text.get(self.at..self.at + word.len()) == Some(word) {
            self.at += word.len();
            Some(value)
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<Php> {
        let start = self.at;
        if self.text[self.at] == b'-' {
            self.at += 1;
        }
        let int_start = self.at;
        match self.text.get(self.at)? {
            b'0' => self.at += 1,
            b'1'..=b'9' => {
                while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                    self.at += 1;
                }
            }
            _ => return None,
        }
        let int_end = self.at;
        let mut is_float = false;
        if self.text.get(self.at) == Some(&b'.') {
            self.at += 1;
            if !self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
            is_float = true;
        }
        if matches!(self.text.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.text.get(self.at), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
            is_float = true;
        }
        let text = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        if !is_float {
            // `-0` is the integer 0; an integer beyond 64 bits becomes a float.
            if &self.text[int_start..int_end] == b"0" {
                return Some(Php::Int(0));
            }
            if let Ok(n) = text.parse::<i64>() {
                return Some(Php::Int(n));
            }
        }
        text.parse::<f64>().ok().map(Php::Float)
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at + 4)?;
        let value = u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
        self.at += 4;
        Some(value)
    }

    fn string(&mut self) -> Option<String> {
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.text.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.text.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let unit = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&unit) {
                                // A high surrogate needs its low one, or PHP fails (JSON_ERROR_UTF16).
                                if self.text.get(self.at..self.at + 2) != Some(b"\\u") {
                                    return None;
                                }
                                self.at += 2;
                                let low = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&low) {
                                    return None;
                                }
                                0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00)
                            } else if (0xDC00..0xE000).contains(&unit) {
                                return None;
                            } else {
                                unit
                            };
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(
                                char::from_u32(code)?.encode_utf8(&mut buf).as_bytes(),
                            );
                        }
                        _ => return None,
                    }
                }
                0..=0x1f => return None,
                _ => out.push(c),
            }
        }
    }
}

/// `json_decode( $json, null, 512, JSON_OBJECT_AS_ARRAY | JSON_INVALID_UTF8_SUBSTITUTE )`; `None` on an error.
pub fn decode(json: &[u8]) -> Option<Php> {
    let mut parser = Parser { text: json, at: 0 };
    let value = parser.value(0)?;
    parser.ws();
    (parser.at == json.len()).then_some(value)
}

// ---------------------------------------------------------------------------------------------- json_encode

/// A float as `json_encode()` prints it (`serialize_precision` -1).
fn float(f: f64) -> String {
    if f == 0.0 {
        return if f.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sci = format!("{f:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-4..17).contains(&exp) {
        return format!("{f}");
    }
    let mantissa = if mantissa.contains('.') {
        mantissa.to_owned()
    } else {
        format!("{mantissa}.0")
    };
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{}", exp.abs())
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn is_list(array: &[(Key, Php)]) -> bool {
    array
        .iter()
        .enumerate()
        .all(|(i, (k, _))| *k == Key::Int(i as i64))
}

/// `json_encode( $value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE )`; `None` where PHP fails (INF, NAN).
fn encode(out: &mut String, value: &Php) -> Option<()> {
    match value {
        Php::Null => out.push_str("null"),
        Php::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Php::Int(n) => out.push_str(&n.to_string()),
        Php::Float(f) => {
            if !f.is_finite() {
                return None;
            }
            out.push_str(&float(*f));
        }
        Php::Str(s) => write_string(out, s),
        Php::Arr(array) if is_list(array) => {
            out.push('[');
            for (i, (_, v)) in array.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode(out, v)?;
            }
            out.push(']');
        }
        Php::Arr(array) => {
            out.push('{');
            for (i, (k, v)) in array.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match k {
                    Key::Int(n) => write_string(out, &n.to_string()),
                    Key::Str(s) => write_string(out, s),
                }
                out.push(':');
                encode(out, v)?;
            }
            out.push('}');
        }
    }
    Some(())
}

/// `serialize_block_attributes()`: `wp_json_encode()` with the characters a comment must not hold escaped
/// (`strtr()`, which takes the longest key at each place, so `\\` before `\"`).
pub fn serialize_block_attributes(attributes: &Php) -> String {
    let mut encoded = String::new();
    if encode(&mut encoded, attributes).is_none() {
        // `wp_json_encode()` returns false, which `strtr()` reads as ''.
        return String::new();
    }
    let bytes = encoded.as_bytes();
    let mut out = String::with_capacity(encoded.len());
    let mut i = 0;
    while i < bytes.len() {
        let two = bytes.get(i..i + 2);
        let replaced = match two {
            Some(b"\\\\") => Some("\\u005c"),
            Some(b"--") => Some("\\u002d\\u002d"),
            Some(b"\\\"") => Some("\\u0022"),
            _ => None,
        };
        if let Some(r) = replaced {
            out.push_str(r);
            i += 2;
            continue;
        }
        match bytes[i] {
            b'<' => out.push_str("\\u003c"),
            b'>' => out.push_str("\\u003e"),
            b'&' => out.push_str("\\u0026"),
            _ => {
                let c = encoded[i..].chars().next().unwrap_or(' ');
                out.push(c);
                i += c.len_utf8();
                continue;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(json: &str) -> String {
        serialize_block_attributes(&decode(json.as_bytes()).expect("valid"))
    }

    #[test]
    fn arrays_come_back_as_php_writes_them() {
        assert_eq!(
            round(r#"{"a":{},"b":{"0":"x"},"c":{"1":"y"}}"#),
            r#"{"a":[],"b":["x"],"c":{"1":"y"}}"#
        );
        assert_eq!(
            round(r#"{"n":-0,"f":1.0,"g":1e25,"s":"a--b<c>&\"\\"}"#),
            r#"{"n":0,"f":1,"g":1.0e+25,"s":"a\u002d\u002db\u003cc\u003e\u0026\u0022\u005c"}"#
        );
        assert!(decode(br#"{"a":"\ud800"}"#).is_none());
        assert_eq!(Key::from_string("01".into()), Key::Str("01".into()));
        assert_eq!(Key::from_string("-5".into()), Key::Int(-5));
    }
}
