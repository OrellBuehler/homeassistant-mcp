use serde_json::{Map, Number, Value};
use std::cmp::Ordering;

const MAX_SAFE: f64 = 9_007_199_254_740_992.0;

pub fn number_to_string(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-Infinity" } else { "Infinity" }.into();
    }
    if x < 0.0 {
        return format!("-{}", number_to_string(-x));
    }
    let sci = format!("{x:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp + 1;
    if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let sign = if e < 0 { '-' } else { '+' };
        if k == 1 {
            format!("{digits}e{sign}{}", e.abs())
        } else {
            format!("{}.{}e{sign}{}", &digits[..1], &digits[1..], e.abs())
        }
    }
}

fn number_text(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        if (i as f64).abs() < MAX_SAFE {
            return i.to_string();
        }
    }
    if let Some(u) = n.as_u64() {
        if (u as f64) < MAX_SAFE {
            return u.to_string();
        }
    }
    number_to_string(n.as_f64().unwrap_or(0.0))
}

fn is_array_index(key: &str) -> bool {
    let b = key.as_bytes();
    if b.is_empty() || b.len() > 10 || !b.iter().all(u8::is_ascii_digit) {
        return false;
    }
    if b.len() > 1 && b[0] == b'0' {
        return false;
    }
    key.parse::<u64>()
        .map(|n| n < 4_294_967_295)
        .unwrap_or(false)
}

pub fn ordered_keys(map: &Map<String, Value>) -> Vec<&String> {
    let mut indices: Vec<&String> = map.keys().filter(|k| is_array_index(k)).collect();
    if indices.is_empty() {
        return map.keys().collect();
    }
    indices.sort_by_key(|k| k.parse::<u64>().unwrap_or(0));
    indices.extend(map.keys().filter(|k| !is_array_index(k)));
    indices
}

pub fn stringify(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, &mut out);
    out
}

fn write_string(s: &str, out: &mut String) {
    out.push_str(&serde_json::to_string(s).unwrap_or_default());
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            let text = number_text(n);
            if text == "NaN" || text.ends_with("Infinity") {
                out.push_str("null");
            } else {
                out.push_str(&text);
            }
        }
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (i, key) in ordered_keys(map).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write_value(&map[key], out);
            }
            out.push('}');
        }
    }
}

pub fn normalize(value: Value) -> Value {
    match value {
        Value::Number(n) => Value::Number(normalize_number(n)),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize).collect()),
        Value::Object(map) => {
            let keys: Vec<String> = ordered_keys(&map).into_iter().cloned().collect();
            let mut map = map;
            let mut out = Map::new();
            for key in keys {
                if let Some(v) = map.remove(&key) {
                    out.insert(key, normalize(v));
                }
            }
            Value::Object(out)
        }
        other => other,
    }
}

fn normalize_number(n: Number) -> Number {
    if let Some(i) = n.as_i64() {
        if (i as f64).abs() < MAX_SAFE {
            return n;
        }
        return Number::from_f64(i as f64).unwrap_or(n);
    }
    if let Some(u) = n.as_u64() {
        if (u as f64) < MAX_SAFE {
            return n;
        }
        return Number::from_f64(u as f64).unwrap_or(n);
    }
    match n.as_f64() {
        Some(f) if f.fract() == 0.0 && f.abs() < MAX_SAFE => Number::from(f as i64),
        _ => n,
    }
}

pub fn parse(text: &str) -> std::result::Result<Value, serde_json::Error> {
    serde_json::from_str::<Value>(text).map(normalize)
}

pub fn to_js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_text(n),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|v| match v {
                Value::Null => String::new(),
                other => to_js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn cmp_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub fn sort_strings(items: &mut [String]) {
    items.sort_by(|a, b| cmp_utf16(a, b));
}

const PUNCTUATION: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
const LATIN1_BASE: &str = "AAAAAA?CEEEEIIII?NOOOOO?OUUUUY??aaaaaa?ceeeeiiii?nooooo?ouuuuy?y";

fn fold(c: char) -> (char, bool) {
    let code = c as u32;
    if (0xC0..=0xFF).contains(&code) {
        let base = LATIN1_BASE
            .chars()
            .nth((code - 0xC0) as usize)
            .unwrap_or('?');
        if base != '?' {
            return (base, true);
        }
    }
    (c, false)
}

fn primary(c: char) -> Option<u32> {
    let (c, _) = fold(c);
    match c {
        c if c.is_control() => None,
        ' ' => Some(1),
        c if c.is_ascii_digit() => Some(100 + c as u32 - '0' as u32),
        c if c.is_ascii_alphabetic() => Some(200 + c.to_ascii_lowercase() as u32 - 'a' as u32),
        c if c.is_ascii() => Some(2 + PUNCTUATION.find(c).unwrap_or(0) as u32),
        c => Some(1000 + c as u32),
    }
}

pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let pa: Vec<u32> = a.chars().filter_map(primary).collect();
    let pb: Vec<u32> = b.chars().filter_map(primary).collect();
    pa.cmp(&pb)
        .then_with(|| {
            let sa: Vec<bool> = a
                .chars()
                .filter(|c| primary(*c).is_some())
                .map(|c| fold(c).1)
                .collect();
            let sb: Vec<bool> = b
                .chars()
                .filter(|c| primary(*c).is_some())
                .map(|c| fold(c).1)
                .collect();
            sa.cmp(&sb)
        })
        .then_with(|| {
            for (x, y) in a.chars().zip(b.chars()) {
                if x != y && x.to_lowercase().eq(y.to_lowercase()) {
                    return if x.is_lowercase() {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
            }
            Ordering::Equal
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn formats_numbers_like_javascript() {
        let cases = [
            (1.0, "1"),
            (0.5, "0.5"),
            (-0.0, "0"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (1.5e300, "1.5e+300"),
            (0.00001, "0.00001"),
            (0.000001, "0.000001"),
            (0.0000001, "1e-7"),
            (1.2345e-7, "1.2345e-7"),
            (123456789.125, "123456789.125"),
            (-2.5, "-2.5"),
            (5e-324, "5e-324"),
            (0.1 + 0.2, "0.30000000000000004"),
        ];
        for (x, expected) in cases {
            assert_eq!(number_to_string(x), expected, "{x}");
        }
    }

    #[test]
    fn stringify_matches_json_stringify() {
        let value = json!({"b": 1, "2": "x", "1": [1.0, 2.5, null], "a": {"z": true}, "s": "é\n\u{7f}\u{1}"});
        let value = parse(&serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(
            stringify(&value),
            "{\"1\":[1,2.5,null],\"2\":\"x\",\"b\":1,\"a\":{\"z\":true},\"s\":\"é\\n\u{7f}\\u0001\"}"
        );
        assert_eq!(
            stringify(&parse("{\"a\":1.0,\"b\":1e-5,\"c\":12345678901234567890}").unwrap()),
            "{\"a\":1,\"b\":0.00001,\"c\":12345678901234567000}"
        );
    }

    #[test]
    fn orders_array_index_keys_first() {
        let v = parse("{\"b\":1,\"10\":2,\"2\":3,\"01\":4,\"a\":5}").unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["2", "10", "b", "01", "a"]);
    }

    #[test]
    fn converts_values_to_strings_like_string() {
        assert_eq!(to_js_string(&json!([1, null, "a", [2, 3]])), "1,,a,2,3");
        assert_eq!(to_js_string(&json!({"a": 1})), "[object Object]");
        assert_eq!(to_js_string(&json!(1.5)), "1.5");
    }

    #[test]
    fn encodes_like_encode_uri_component() {
        assert_eq!(encode_uri_component("a b/c:d"), "a%20b%2Fc%3Ad");
        assert_eq!(encode_uri_component("it's(ok)*~!"), "it's(ok)*~!");
        assert_eq!(encode_uri_component("ä"), "%C3%A4");
    }

    #[test]
    fn compares_like_locale_compare() {
        let mut items = vec![
            "sensor",
            "binary_sensor",
            "light",
            "input_boolean",
            "input_button",
            "Light",
            "a1",
            "a_b",
            "ab",
            "ä",
            "9",
        ];
        items.sort_by(|a, b| locale_compare(a, b));
        assert_eq!(
            items,
            [
                "9",
                "ä",
                "a_b",
                "a1",
                "ab",
                "binary_sensor",
                "input_boolean",
                "input_button",
                "light",
                "Light",
                "sensor"
            ]
        );
    }

    #[test]
    fn sorts_by_utf16_code_units() {
        let mut items = vec![
            "sensor.template".to_string(),
            "light".into(),
            "api".into(),
            "Zed".into(),
            "😀".into(),
            "\u{ff5e}".into(),
        ];
        sort_strings(&mut items);
        assert_eq!(
            items,
            ["Zed", "api", "light", "sensor.template", "😀", "\u{ff5e}"]
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Eos,
    Str,
    Num,
    Other,
}

struct V8Json<'a> {
    s: &'a [u16],
    pos: usize,
}

type JsonFail = String;

impl V8Json<'_> {
    fn peek(&self) -> Option<u16> {
        self.s.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(0x20 | 0x09 | 0x0a | 0x0d)) {
            self.pos += 1;
        }
    }

    fn token_at(&self, pos: usize) -> Tok {
        match self.s.get(pos) {
            None => Tok::Eos,
            Some(0x22) => Tok::Str,
            Some(0x2d | 0x30..=0x39) => Tok::Num,
            Some(_) => Tok::Other,
        }
    }

    fn line_col(&self, pos: usize) -> (usize, usize) {
        let mut line = 1;
        let mut start = 0;
        let mut i = 0;
        while i < pos.min(self.s.len()) {
            let c = self.s[i];
            if c == 0x0a || (c == 0x0d && self.s.get(i + 1) != Some(&0x0a)) {
                line += 1;
                start = i + 1;
            }
            i += 1;
        }
        (line, pos - start + 1)
    }

    fn at(&self, template: &str, pos: usize) -> JsonFail {
        let (line, col) = self.line_col(pos);
        format!("{template} in JSON at position {pos} (line {line} column {col})")
    }

    fn explicit(&self, template: &str) -> JsonFail {
        self.at(template, self.pos)
    }

    fn unexpected(&self) -> JsonFail {
        self.unexpected_at(self.pos)
    }

    fn unexpected_at(&self, pos: usize) -> JsonFail {
        match self.token_at(pos) {
            Tok::Eos => "Unexpected end of JSON input".into(),
            Tok::Num => self.at("Unexpected number", pos),
            Tok::Str => self.at("Unexpected string", pos),
            Tok::Other => {
                let whole = String::from_utf16_lossy(self.s);
                if matches!(
                    whole.as_str(),
                    "NaN" | "Infinity" | "undefined" | "[object Object]"
                ) {
                    return format!("\"{whole}\" is not valid JSON");
                }
                const CONTEXT: usize = 10;
                let len = self.s.len();
                let token = String::from_utf16_lossy(&self.s[pos..pos + 1]);
                let slice = |a: usize, b: usize| String::from_utf16_lossy(&self.s[a..b]);
                if len > CONTEXT * 2 {
                    if pos < CONTEXT {
                        format!(
                            "Unexpected token '{token}', \"{}\"... is not valid JSON",
                            slice(0, pos + CONTEXT)
                        )
                    } else if pos < len - CONTEXT {
                        format!(
                            "Unexpected token '{token}', ...\"{}\"... is not valid JSON",
                            slice(pos - CONTEXT, pos + CONTEXT)
                        )
                    } else {
                        format!(
                            "Unexpected token '{token}', ...\"{}\" is not valid JSON",
                            slice(pos - CONTEXT, len)
                        )
                    }
                } else {
                    format!("Unexpected token '{token}', \"{whole}\" is not valid JSON")
                }
            }
        }
    }

    fn expect(&mut self, c: u16, template: Option<&str>) -> std::result::Result<(), JsonFail> {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(match template {
                Some(t) => self.explicit(t),
                None => self.unexpected(),
            })
        }
    }

    fn check(&mut self, c: u16) -> bool {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> std::result::Result<(), JsonFail> {
        self.skip_ws();
        match self.peek() {
            Some(0x22) => self.string(),
            Some(0x2d | 0x30..=0x39) => self.number(),
            Some(0x7b) => {
                self.pos += 1;
                if self.check(0x7d) {
                    return Ok(());
                }
                self.skip_ws();
                if self.peek() != Some(0x22) {
                    return Err(self.explicit("Expected property name or '}'"));
                }
                self.string()?;
                self.expect(0x3a, Some("Expected ':' after property name"))?;
                loop {
                    self.value()?;
                    if self.check(0x2c) {
                        self.skip_ws();
                        if self.peek() != Some(0x22) {
                            return Err(self.explicit("Expected double-quoted property name"));
                        }
                        self.string()?;
                        self.expect(0x3a, Some("Expected ':' after property name"))?;
                        continue;
                    }
                    return self.expect(0x7d, Some("Expected ',' or '}' after property value"));
                }
            }
            Some(0x5b) => {
                self.pos += 1;
                if self.check(0x5d) {
                    return Ok(());
                }
                loop {
                    self.value()?;
                    if self.check(0x2c) {
                        continue;
                    }
                    return self.expect(0x5d, Some("Expected ',' or ']' after array element"));
                }
            }
            Some(0x74) => self.literal("true"),
            Some(0x66) => self.literal("false"),
            Some(0x6e) => self.literal("null"),
            _ => Err(self.unexpected()),
        }
    }

    fn literal(&mut self, word: &str) -> std::result::Result<(), JsonFail> {
        for (i, b) in word.bytes().enumerate() {
            if self.s.get(self.pos + i) != Some(&(b as u16)) {
                return Err(self.unexpected_at(self.pos + i));
            }
        }
        self.pos += word.len();
        Ok(())
    }

    fn string(&mut self) -> std::result::Result<(), JsonFail> {
        self.pos += 1;
        loop {
            match self.peek() {
                None => return Err(self.explicit("Unterminated string")),
                Some(0x22) => {
                    self.pos += 1;
                    return Ok(());
                }
                Some(c) if c < 0x20 => {
                    return Err(self.explicit("Bad control character in string literal"))
                }
                Some(0x5c) => {
                    self.pos += 1;
                    match self.peek() {
                        Some(0x22 | 0x5c | 0x2f | 0x62 | 0x66 | 0x6e | 0x72 | 0x74) => {
                            self.pos += 1
                        }
                        Some(0x75) => {
                            self.pos += 1;
                            for _ in 0..4 {
                                match self.peek() {
                                    Some(c)
                                        if char::from_u32(c as u32)
                                            .is_some_and(|c| c.is_ascii_hexdigit()) =>
                                    {
                                        self.pos += 1
                                    }
                                    _ => return Err(self.explicit("Bad Unicode escape")),
                                }
                            }
                        }
                        None => return Err(self.explicit("Unterminated string")),
                        Some(_) => return Err(self.explicit("Bad escaped character")),
                    }
                }
                Some(_) => self.pos += 1,
            }
        }
    }

    fn digits(&mut self) {
        while matches!(self.peek(), Some(0x30..=0x39)) {
            self.pos += 1;
        }
    }

    fn number(&mut self) -> std::result::Result<(), JsonFail> {
        if self.peek() == Some(0x2d) {
            self.pos += 1;
            if !matches!(self.peek(), Some(0x30..=0x39)) {
                return Err(self.explicit("No number after minus sign"));
            }
        }
        if self.peek() == Some(0x30) {
            self.pos += 1;
            if matches!(self.peek(), Some(0x30..=0x39)) {
                return Err(self.unexpected());
            }
        } else {
            self.digits();
        }
        if self.peek() == Some(0x2e) {
            self.pos += 1;
            if !matches!(self.peek(), Some(0x30..=0x39)) {
                return Err(self.explicit("Unterminated fractional number"));
            }
            self.digits();
        }
        if matches!(self.peek(), Some(0x65 | 0x45)) {
            self.pos += 1;
            if matches!(self.peek(), Some(0x2b | 0x2d)) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(0x30..=0x39)) {
                return Err(self.explicit("Exponent part is missing a number"));
            }
            self.digits();
        }
        Ok(())
    }
}

pub fn v8_json_error(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut p = V8Json { s: &units, pos: 0 };
    let result = p.value().and_then(|()| {
        p.skip_ws();
        if p.pos < p.s.len() {
            Err(p
                .explicit("Unexpected non-whitespace character after JSON")
                .replace("JSON in JSON at", "JSON at"))
        } else {
            Ok(())
        }
    });
    result.err()
}

#[cfg(test)]
mod v8_json_tests {
    use super::*;

    #[test]
    fn reports_json_syntax_errors_like_v8() {
        let cases = [
            ("", "Unexpected end of JSON input"),
            ("  ", "Unexpected end of JSON input"),
            ("x", "Unexpected token 'x', \"x\" is not valid JSON"),
            ("hello", "Unexpected token 'h', \"hello\" is not valid JSON"),
            ("hello world", "Unexpected token 'h', \"hello world\" is not valid JSON"),
            ("undefined", "\"undefined\" is not valid JSON"),
            ("NaN", "\"NaN\" is not valid JSON"),
            ("Infinity", "\"Infinity\" is not valid JSON"),
            ("[object Object]", "\"[object Object]\" is not valid JSON"),
            ("nul", "Unexpected end of JSON input"),
            ("nulx", "Unexpected token 'x', \"nulx\" is not valid JSON"),
            ("tru", "Unexpected end of JSON input"),
            ("true false", "Unexpected non-whitespace character after JSON at position 5 (line 1 column 6)"),
            ("truee", "Unexpected non-whitespace character after JSON at position 4 (line 1 column 5)"),
            ("fals", "Unexpected end of JSON input"),
            ("{", "Expected property name or '}' in JSON at position 1 (line 1 column 2)"),
            ("{ ", "Expected property name or '}' in JSON at position 2 (line 1 column 3)"),
            ("{\"a\"", "Expected ':' after property name in JSON at position 4 (line 1 column 5)"),
            ("{\"a\":", "Unexpected end of JSON input"),
            ("{\"a\":1", "Expected ',' or '}' after property value in JSON at position 6 (line 1 column 7)"),
            ("{\"a\":1,", "Expected double-quoted property name in JSON at position 7 (line 1 column 8)"),
            ("{\"a\":1,}", "Expected double-quoted property name in JSON at position 7 (line 1 column 8)"),
            ("{a:1}", "Expected property name or '}' in JSON at position 1 (line 1 column 2)"),
            ("{\"a\" 1}", "Expected ':' after property name in JSON at position 5 (line 1 column 6)"),
            ("{\"a\":1 \"b\":2}", "Expected ',' or '}' after property value in JSON at position 7 (line 1 column 8)"),
            ("[", "Unexpected end of JSON input"),
            ("[1", "Expected ',' or ']' after array element in JSON at position 2 (line 1 column 3)"),
            ("[1,", "Unexpected end of JSON input"),
            ("[1,]", "Unexpected token ']', \"[1,]\" is not valid JSON"),
            ("[1 2]", "Expected ',' or ']' after array element in JSON at position 3 (line 1 column 4)"),
            ("[,1]", "Unexpected token ',', \"[,1]\" is not valid JSON"),
            ("[1,,2]", "Unexpected token ',', \"[1,,2]\" is not valid JSON"),
            ("]", "Unexpected token ']', \"]\" is not valid JSON"),
            ("}", "Unexpected token '}', \"}\" is not valid JSON"),
            ("\"abc", "Unterminated string in JSON at position 4 (line 1 column 5)"),
            ("\"a\\qb\"", "Bad escaped character in JSON at position 3 (line 1 column 4)"),
            ("\"a\\u12\"", "Bad Unicode escape in JSON at position 6 (line 1 column 7)"),
            ("\"a\\uZZZZ\"", "Bad Unicode escape in JSON at position 4 (line 1 column 5)"),
            ("\"a\nb\"", "Bad control character in string literal in JSON at position 2 (line 1 column 3)"),
            ("\"a\tb\"", "Bad control character in string literal in JSON at position 2 (line 1 column 3)"),
            ("-", "No number after minus sign in JSON at position 1 (line 1 column 2)"),
            ("-a", "No number after minus sign in JSON at position 1 (line 1 column 2)"),
            ("01", "Unexpected number in JSON at position 1 (line 1 column 2)"),
            ("1.", "Unterminated fractional number in JSON at position 2 (line 1 column 3)"),
            ("1.e5", "Unterminated fractional number in JSON at position 2 (line 1 column 3)"),
            ("1e", "Exponent part is missing a number in JSON at position 2 (line 1 column 3)"),
            ("1e+", "Exponent part is missing a number in JSON at position 3 (line 1 column 4)"),
            ("1.5.5", "Unexpected non-whitespace character after JSON at position 3 (line 1 column 4)"),
            ("--1", "No number after minus sign in JSON at position 1 (line 1 column 2)"),
            ("+1", "Unexpected token '+', \"+1\" is not valid JSON"),
            ("0x1", "Unexpected non-whitespace character after JSON at position 1 (line 1 column 2)"),
            ("1 2", "Unexpected non-whitespace character after JSON at position 2 (line 1 column 3)"),
            ("{}x", "Unexpected non-whitespace character after JSON at position 2 (line 1 column 3)"),
            ("[]]", "Unexpected non-whitespace character after JSON at position 2 (line 1 column 3)"),
            ("{\"a\":1}}", "Unexpected non-whitespace character after JSON at position 7 (line 1 column 8)"),
            ("  [1, 2,\n 3 x ]", "Expected ',' or ']' after array element in JSON at position 12 (line 2 column 4)"),
            ("{\"id\":1,\"type\":\"result\",\"success\":tru}", "Unexpected token '}', ...\"ccess\":tru}\" is not valid JSON"),
            ("{\"result\":[{\"a\":1},{\"b\":2},],\"x\":1}", "Unexpected token ']', ...\"},{\"b\":2},],\"x\":1}\" is not valid JSON"),
            ("<html><body>502 Bad Gateway</body></html>", "Unexpected token '<', \"<html><bod\"... is not valid JSON"),
            ("{\"a\":1,\"b\":[1,2,3,{\"c\":null}]}garbage", "Unexpected non-whitespace character after JSON at position 30 (line 1 column 31)"),
            ("éééééééé x", "Unexpected token 'é', \"éééééééé x\" is not valid JSON"),
            ("{\"k\":\"éééééééééééé\" bad}", "Expected ',' or '}' after property value in JSON at position 20 (line 1 column 21)"),
            ("nul1", "Unexpected number in JSON at position 3 (line 1 column 4)"),
            ("nul\"", "Unexpected string in JSON at position 3 (line 1 column 4)"),
            ("\n\n  x", "Unexpected token 'x', \"\n\n  x\" is not valid JSON"),
            ("a\r\nb", "Unexpected token 'a', \"a\r\nb\" is not valid JSON"),
            ("{\r\n\"a\":\r\n1,\r\n}", "Expected double-quoted property name in JSON at position 13 (line 4 column 1)"),
            ("\"😀\" x", "Unexpected non-whitespace character after JSON at position 5 (line 1 column 6)"),
            ("[1,2,3,4,5,6,7,8,9,10,11,12,x]", "Unexpected token 'x', ...\",10,11,12,x]\" is not valid JSON"),
            ("abcdefghijklmnopqrstuvwxyz", "Unexpected token 'a', \"abcdefghij\"... is not valid JSON"),
            ("abcdefghij", "Unexpected token 'a', \"abcdefghij\" is not valid JSON"),
            ("abcdefghijk", "Unexpected token 'a', \"abcdefghijk\" is not valid JSON"),
            ("abcdefghijklmnopqrstu", "Unexpected token 'a', \"abcdefghij\"... is not valid JSON"),
            ("{\"a\":0123}", "Unexpected number in JSON at position 6 (line 1 column 7)"),
            ("{\"a\":-}", "No number after minus sign in JSON at position 6 (line 1 column 7)"),
            ("[tru e]", "Unexpected token ' ', \"[tru e]\" is not valid JSON"),
        ];
        for (text, expected) in cases {
            assert_eq!(v8_json_error(text).as_deref(), Some(expected), "{text:?}");
        }
        assert_eq!(
            v8_json_error("{\"a\":[1,2.5e3,-0,true,null,\"x\\u00e9\"]}"),
            None
        );
    }
}
