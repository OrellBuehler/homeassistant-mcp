const DAY_MS: i64 = 86_400_000;
const MAX_TIME_MS: i64 = 8_640_000_000_000_000;
const NONE: i64 = i64::MAX;
const SMI_MAX: u32 = 0x7fff_ffff;

#[derive(Clone, Copy, PartialEq)]
enum Word {
    Garbage,
    Month,
    AmPm,
    Zone,
    Separator,
}

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Invalid,
    Unknown,
    Number(i64, usize),
    Symbol(char),
    Space,
    Keyword(Word, i64, usize),
    End,
}

impl Tok {
    fn is_sign(self) -> bool {
        matches!(self, Tok::Symbol('+' | '-'))
    }

    fn sign(self) -> i64 {
        if self == Tok::Symbol('-') {
            -1
        } else {
            1
        }
    }

    fn is_zulu(self) -> bool {
        matches!(self, Tok::Keyword(Word::Zone, _, 1))
    }

    fn fixed(self, digits: usize) -> Option<i64> {
        match self {
            Tok::Number(n, len) if len == digits => Some(n),
            _ => None,
        }
    }
}

const KEYWORDS: [(&str, Word, i64); 28] = [
    ("jan", Word::Month, 1),
    ("feb", Word::Month, 2),
    ("mar", Word::Month, 3),
    ("apr", Word::Month, 4),
    ("may", Word::Month, 5),
    ("jun", Word::Month, 6),
    ("jul", Word::Month, 7),
    ("aug", Word::Month, 8),
    ("sep", Word::Month, 9),
    ("oct", Word::Month, 10),
    ("nov", Word::Month, 11),
    ("dec", Word::Month, 12),
    ("am", Word::AmPm, 0),
    ("pm", Word::AmPm, 12),
    ("ut", Word::Zone, 0),
    ("utc", Word::Zone, 0),
    ("z", Word::Zone, 0),
    ("gmt", Word::Zone, 0),
    ("cdt", Word::Zone, -5),
    ("cst", Word::Zone, -6),
    ("edt", Word::Zone, -4),
    ("est", Word::Zone, -5),
    ("mdt", Word::Zone, -6),
    ("mst", Word::Zone, -7),
    ("pdt", Word::Zone, -7),
    ("pst", Word::Zone, -8),
    ("t", Word::Separator, 0),
    ("", Word::Garbage, 0),
];

fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

struct Scanner {
    chars: Vec<char>,
    pos: usize,
    next: Tok,
}

impl Scanner {
    fn new(text: &str) -> Self {
        let mut scanner = Self {
            chars: text.chars().collect(),
            pos: 0,
            next: Tok::End,
        };
        scanner.next = scanner.scan();
        scanner
    }

    fn at(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn scan(&mut self) -> Tok {
        let start = self.pos;
        let Some(c) = self.at() else {
            return Tok::End;
        };
        if c.is_ascii_digit() {
            while self.at() == Some('0') {
                self.pos += 1;
            }
            let mut value = 0i64;
            let mut digits = 0;
            while let Some(d) = self.at().filter(char::is_ascii_digit) {
                if digits < 9 {
                    value = value * 10 + i64::from(d as u8 - b'0');
                }
                digits += 1;
                self.pos += 1;
            }
            return Tok::Number(value, self.pos - start);
        }
        if matches!(c, ':' | '-' | '+' | '.' | ')') {
            self.pos += 1;
            return Tok::Symbol(c);
        }
        if c >= 'A' && !is_space(c) {
            let mut prefix = ['\0'; 3];
            let mut length = 0;
            while let Some(c) = self.at().filter(|c| *c >= 'A' && !is_space(*c)) {
                if length < 3 {
                    prefix[length] = char::from_u32(c as u32 | 0x20).unwrap_or(c);
                }
                length += 1;
                self.pos += 1;
            }
            for (name, word, value) in KEYWORDS {
                let mut expected = ['\0'; 3];
                for (slot, ch) in expected.iter_mut().zip(name.chars()) {
                    *slot = ch;
                }
                if expected == prefix && (length <= 3 || word == Word::Month) {
                    return Tok::Keyword(word, value, length);
                }
            }
            return Tok::Keyword(Word::Garbage, 0, length);
        }
        if is_space(c) {
            while self.at().is_some_and(is_space) {
                self.pos += 1;
            }
            return Tok::Space;
        }
        if c == '(' {
            let mut balance = 0;
            loop {
                match self.at() {
                    Some(')') => balance -= 1,
                    Some('(') => balance += 1,
                    _ => {}
                }
                self.pos += 1;
                if balance <= 0 || self.at().is_none() {
                    break;
                }
            }
            return Tok::Unknown;
        }
        self.pos += 1;
        Tok::Unknown
    }

    fn peek(&self) -> Tok {
        self.next
    }

    fn advance(&mut self) -> Tok {
        let token = self.next;
        self.next = self.scan();
        token
    }

    fn skip(&mut self, symbol: char) -> bool {
        if self.next == Tok::Symbol(symbol) {
            self.next = self.scan();
            true
        } else {
            false
        }
    }
}

fn milliseconds(number: i64, length: usize) -> i64 {
    match length {
        1 => number * 100,
        2 => number * 10,
        3 => number,
        _ => {
            let mut length = length.min(9);
            let mut factor = 1;
            while length > 3 {
                factor *= 10;
                length -= 1;
            }
            number / factor
        }
    }
}

fn is_day(n: i64) -> bool {
    (1..=31).contains(&n)
}

fn is_month(n: i64) -> bool {
    (1..=12).contains(&n)
}

fn is_hour(n: i64) -> bool {
    (0..=23).contains(&n)
}

fn is_minute(n: i64) -> bool {
    (0..=59).contains(&n)
}

#[derive(Default)]
struct Day {
    parts: Vec<i64>,
    month_name: Option<i64>,
    iso: bool,
}

impl Day {
    fn add(&mut self, n: i64) -> bool {
        if self.parts.len() < 3 {
            self.parts.push(n);
            true
        } else {
            false
        }
    }

    fn write(&self) -> Option<(i64, i64, i64)> {
        if self.parts.is_empty() {
            return None;
        }
        let mut c = self.parts.clone();
        c.resize(3, 1);
        let (mut year, month, day) = match self.month_name {
            None => {
                if self.iso || !is_day(c[0]) {
                    (c[0], c[1], c[2])
                } else {
                    (c[2], c[0], c[1])
                }
            }
            Some(month) => {
                if !is_day(c[0]) {
                    (c[0], month, c[1])
                } else {
                    (c[1], month, c[0])
                }
            }
        };
        if !self.iso {
            if (0..=49).contains(&year) {
                year += 2000;
            } else if (50..=99).contains(&year) {
                year += 1900;
            }
        }
        if !is_month(month) || !is_day(day) {
            return None;
        }
        Some((year, month - 1, day))
    }
}

#[derive(Default)]
struct Clock {
    parts: Vec<i64>,
    hour_offset: Option<i64>,
}

impl Clock {
    fn add(&mut self, n: i64) -> bool {
        if self.parts.len() < 4 {
            self.parts.push(n);
            true
        } else {
            false
        }
    }

    fn add_final(&mut self, n: i64) -> bool {
        if !self.add(n) {
            return false;
        }
        self.parts.resize(4, 0);
        true
    }

    fn expecting(&self, n: i64) -> bool {
        match self.parts.len() {
            1 => is_minute(n),
            2 => is_minute(n),
            3 => (0..=999).contains(&n),
            _ => false,
        }
    }

    fn write(&self) -> Option<[i64; 4]> {
        let mut c = self.parts.clone();
        c.resize(4, 0);
        if let Some(offset) = self.hour_offset {
            if !(0..=12).contains(&c[0]) {
                return None;
            }
            c[0] = c[0] % 12 + offset;
        }
        let valid =
            is_hour(c[0]) && is_minute(c[1]) && is_minute(c[2]) && (0..=999).contains(&c[3]);
        if !valid && (c[0] != 24 || c[1] != 0 || c[2] != 0 || c[3] != 0) {
            return None;
        }
        Some([c[0], c[1], c[2], c[3]])
    }
}

struct Zone {
    sign: i64,
    hour: i64,
    minute: i64,
}

impl Zone {
    fn new() -> Self {
        Self {
            sign: NONE,
            hour: NONE,
            minute: NONE,
        }
    }

    fn set(&mut self, hours: i64) {
        self.sign = if hours < 0 { -1 } else { 1 };
        self.hour = hours.abs();
        self.minute = 0;
    }

    fn set_sign(&mut self, sign: i64) {
        self.sign = if sign < 0 { -1 } else { 1 };
    }

    fn expecting(&self, n: i64) -> bool {
        self.hour != NONE && self.minute == NONE && is_minute(n)
    }

    fn is_utc(&self) -> bool {
        self.hour == 0 && self.minute == 0
    }

    fn is_empty(&self) -> bool {
        self.hour == NONE
    }

    fn write(&self) -> Option<Option<i64>> {
        if self.sign == NONE {
            return Some(None);
        }
        let hour = if self.hour == NONE { 0 } else { self.hour };
        let minute = if self.minute == NONE { 0 } else { self.minute };
        let seconds = (hour as u32)
            .wrapping_mul(3600)
            .wrapping_add((minute as u32).wrapping_mul(60));
        if seconds > SMI_MAX {
            return None;
        }
        Some(Some(i64::from(seconds) * self.sign))
    }
}

fn iso_datetime(scanner: &mut Scanner, day: &mut Day, time: &mut Clock, zone: &mut Zone) -> Tok {
    if scanner.peek().is_sign() {
        let sign_token = scanner.advance();
        let Some(year) = scanner.peek().fixed(6) else {
            return sign_token;
        };
        scanner.advance();
        if sign_token.sign() < 0 && year == 0 {
            return sign_token;
        }
        day.add(sign_token.sign() * year);
    } else if let Some(year) = scanner.peek().fixed(4) {
        scanner.advance();
        day.add(year);
    } else {
        return scanner.advance();
    }
    if scanner.skip('-') {
        match scanner.peek().fixed(2) {
            Some(month) if is_month(month) => {
                scanner.advance();
                day.add(month);
            }
            _ => return scanner.advance(),
        }
        if scanner.skip('-') {
            match scanner.peek().fixed(2) {
                Some(d) if is_day(d) => {
                    scanner.advance();
                    day.add(d);
                }
                _ => return scanner.advance(),
            }
        }
    }
    if !matches!(scanner.peek(), Tok::Keyword(Word::Separator, _, _)) {
        if scanner.peek() != Tok::End {
            return scanner.advance();
        }
    } else {
        scanner.advance();
        let Some(hour) = scanner.peek().fixed(2).filter(|h| (0..=24).contains(h)) else {
            return Tok::Invalid;
        };
        let hour_is_24 = hour == 24;
        scanner.advance();
        time.add(hour);
        if !scanner.skip(':') {
            return Tok::Invalid;
        }
        match scanner.peek().fixed(2) {
            Some(m) if is_minute(m) && !(hour_is_24 && m > 0) => {
                scanner.advance();
                time.add(m);
            }
            _ => return Tok::Invalid,
        }
        if scanner.skip(':') {
            match scanner.peek().fixed(2) {
                Some(s) if is_minute(s) && !(hour_is_24 && s > 0) => {
                    scanner.advance();
                    time.add(s);
                }
                _ => return Tok::Invalid,
            }
            if scanner.skip('.') {
                match scanner.peek() {
                    Tok::Number(n, len) if !(hour_is_24 && n > 0) => {
                        scanner.advance();
                        time.add(milliseconds(n, len));
                    }
                    _ => return Tok::Invalid,
                }
            }
        }
        if scanner.peek().is_zulu() {
            scanner.advance();
            zone.set(0);
        } else if scanner.peek().is_sign() {
            zone.set_sign(scanner.advance().sign());
            if let Some(hourmin) = scanner.peek().fixed(4) {
                scanner.advance();
                let (h, m) = (hourmin / 100, hourmin % 100);
                if !is_hour(h) || !is_minute(m) {
                    return Tok::Invalid;
                }
                zone.hour = h;
                zone.minute = m;
            } else {
                match scanner.peek().fixed(2) {
                    Some(h) if is_hour(h) => {
                        scanner.advance();
                        zone.hour = h;
                    }
                    _ => return Tok::Invalid,
                }
                if !scanner.skip(':') {
                    return Tok::Invalid;
                }
                match scanner.peek().fixed(2) {
                    Some(m) if is_minute(m) => {
                        scanner.advance();
                        zone.minute = m;
                    }
                    _ => return Tok::Invalid,
                }
            }
        }
        if scanner.peek() != Tok::End {
            return Tok::Invalid;
        }
    }
    if zone.is_empty() && time.parts.is_empty() {
        zone.set(0);
    }
    day.iso = true;
    Tok::End
}

pub fn parse(text: &str) -> Option<i64> {
    let mut scanner = Scanner::new(text);
    let mut day = Day::default();
    let mut time = Clock::default();
    let mut zone = Zone::new();
    let mut token = iso_datetime(&mut scanner, &mut day, &mut time, &mut zone);
    if token == Tok::Invalid {
        return None;
    }
    let mut has_read_number = !day.parts.is_empty();
    while token != Tok::End {
        match token {
            Tok::Number(n, _) => {
                has_read_number = true;
                if scanner.skip(':') {
                    if scanner.skip(':') {
                        if !time.parts.is_empty() {
                            return None;
                        }
                        time.add(n);
                        time.add(0);
                    } else {
                        if !time.add(n) {
                            return None;
                        }
                        if scanner.peek() == Tok::Symbol('.') {
                            scanner.advance();
                        }
                    }
                } else if scanner.skip('.') && time.expecting(n) {
                    time.add(n);
                    let Tok::Number(ms, len) = scanner.peek() else {
                        return None;
                    };
                    scanner.advance();
                    time.add_final(milliseconds(ms, len));
                } else if zone.expecting(n) {
                    zone.minute = n;
                } else if time.expecting(n) {
                    time.add_final(n);
                    let peek = scanner.peek();
                    if !(peek == Tok::End || peek == Tok::Space || peek.is_zulu() || peek.is_sign())
                    {
                        return None;
                    }
                } else {
                    if !day.add(n) {
                        return None;
                    }
                    scanner.skip('-');
                }
            }
            Tok::Keyword(word, value, _) => {
                if word == Word::AmPm && !time.parts.is_empty() {
                    time.hour_offset = Some(value);
                } else if word == Word::Month {
                    day.month_name = Some(value);
                    scanner.skip('-');
                } else if word == Word::Zone && has_read_number {
                    zone.set(value);
                } else {
                    if has_read_number {
                        return None;
                    }
                    if matches!(scanner.peek(), Tok::Number(..)) {
                        return None;
                    }
                }
            }
            t if t.is_sign() && (zone.is_utc() || !time.parts.is_empty()) => {
                zone.set_sign(t.sign());
                let mut n = 0;
                let mut length = 0;
                if let Tok::Number(value, len) = scanner.peek() {
                    scanner.advance();
                    n = value;
                    length = len;
                }
                has_read_number = true;
                if scanner.peek() == Tok::Symbol(':') {
                    zone.hour = n;
                    zone.minute = NONE;
                } else if length == 1 || length == 2 {
                    zone.hour = n;
                    zone.minute = 0;
                } else if length == 3 || length == 4 {
                    zone.hour = n / 100;
                    zone.minute = n % 100;
                } else {
                    return None;
                }
            }
            t if (t.is_sign() || t == Tok::Symbol(')')) && has_read_number => return None,
            _ => {}
        }
        token = scanner.advance();
    }
    let (year, month, d) = day.write()?;
    let [hour, minute, second, ms] = time.write()?;
    let offset = zone.write()?;
    if !(-1_000_000..=1_000_000).contains(&year) {
        return None;
    }
    let days = days_from_civil(year, month + 1, 1) + d - 1;
    let local = days * DAY_MS + ((hour * 60 + minute) * 60 + second) * 1000 + ms;
    let utc = match offset {
        Some(seconds) => local - seconds * 1000,
        None => {
            if local.abs() > MAX_TIME_MS + DAY_MS {
                return None;
            }
            local_to_utc(local)
        }
    };
    (utc.abs() <= MAX_TIME_MS).then_some(utc)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year + (month - 1).div_euclid(12);
    let month = (month - 1).rem_euclid(12) + 1;
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    wday: i32,
    yday: i32,
    isdst: i32,
    spare: [u64; 8],
}

#[cfg(unix)]
extern "C" {
    fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
}

#[cfg(windows)]
extern "C" {
    fn _localtime64_s(out: *mut Tm, time: *const i64) -> i32;
}

fn local_offset_ms(utc_ms: i64) -> i64 {
    let seconds = utc_ms.div_euclid(1000);
    let mut tm = Tm {
        sec: 0,
        min: 0,
        hour: 0,
        mday: 0,
        mon: 0,
        year: 0,
        wday: 0,
        yday: 0,
        isdst: 0,
        spare: [0; 8],
    };
    #[cfg(unix)]
    let ok = unsafe { !localtime_r(&seconds, &mut tm).is_null() };
    #[cfg(windows)]
    let ok = unsafe { _localtime64_s(&mut tm, &seconds) == 0 };
    #[cfg(not(any(unix, windows)))]
    let ok = false;
    if !ok {
        return 0;
    }
    let wall = days_from_civil(
        i64::from(tm.year) + 1900,
        i64::from(tm.mon) + 1,
        i64::from(tm.mday),
    ) * 86_400
        + i64::from(tm.hour) * 3600
        + i64::from(tm.min) * 60
        + i64::from(tm.sec);
    (wall - seconds) * 1000
}

fn local_to_utc(local: i64) -> i64 {
    let before = local_offset_ms(local - DAY_MS);
    let after = local_offset_ms(local + DAY_MS);
    let mut candidates = vec![local - before];
    if after != before {
        candidates.push(local - after);
    }
    candidates
        .iter()
        .copied()
        .filter(|utc| local_offset_ms(*utc) == local - utc)
        .min()
        .unwrap_or(local - before)
}
