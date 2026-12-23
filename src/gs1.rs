//! What GS1 barcodes hold: elements, each with a number that says what it is.

use std::sync::LazyLock;

use jiff::civil::Date;

use crate::error::{Error, Wrong};

/// Ends an element whose length is not known beforehand.
pub(crate) const GS: char = '\u{1D}';

/// One element: `(17)261231`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    /// Its number, the application identifier: `17`.
    pub ai: String,
    /// What it says.
    pub value: String,
}

/// The elements of a GS1 barcode, checked.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Gs1 {
    parts: Vec<Part>,
}

/// A piece of a value: letters of one set, so many.
#[derive(Debug)]
struct Piece {
    set: u8,
    least: usize,
    most: usize,
    optional: bool,
    checks: Vec<&'static str>,
}

#[derive(Debug)]
struct Rule {
    first: &'static str,
    last: &'static str,
    /// Its length is known by its number: nothing has to end it.
    fixed: bool,
    /// It may stand behind the path of a link.
    linked: bool,
    pieces: Vec<Piece>,
    /// If a link can begin with it: what may follow in the path, in this order.
    key: Option<Vec<Vec<&'static str>>>,
    title: &'static str,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let mut all: Vec<Rule> = include_str!("ai.txt").lines().filter_map(rule).collect();
    all.sort_by_key(|r| r.first);
    all
});

fn rule(line: &'static str) -> Option<Rule> {
    let mut columns = line.split('|');
    let ais = columns.next()?;
    let (first, last) = ais.split_once('-').unwrap_or((ais, ais));
    let marks = columns.next()?;
    let pieces = columns.next()?.split(' ').filter_map(piece).collect();
    let key = match columns.next()? {
        "" => None,
        "-" => Some(Vec::new()),
        all => Some(all.split('/').map(|way| way.split(',').collect()).collect()),
    };
    Some(Rule {
        first,
        last,
        fixed: marks.contains('*'),
        linked: marks.contains('?'),
        pieces,
        key,
        title: columns.next()?,
    })
}

fn piece(text: &'static str) -> Option<Piece> {
    let optional = text.starts_with('[');
    let mut parts = text.split(',');
    let size = parts.next()?.trim_matches(['[', ']']);
    let (least, most) = match size.get(1..)?.split_once("..") {
        Some((_, most)) => (1, most.parse().ok()?),
        None => {
            let n = size.get(1..)?.parse().ok()?;
            (n, n)
        }
    };
    Some(Piece {
        set: *size.as_bytes().first()?,
        least,
        most,
        optional,
        checks: parts.map(|p| p.trim_end_matches(']')).collect(),
    })
}

fn find(ai: &str) -> Option<&'static Rule> {
    let after = RULES.partition_point(|r| r.first <= ai);
    let rule = RULES.get(after.checked_sub(1)?)?;
    (ai <= rule.last && ai.len() == rule.first.len()).then_some(rule)
}

/// The digit that ends a number of GS1, a GTIN say, after these digits.
pub fn check_digit(digits: &str) -> Option<char> {
    let mut sum = 0;
    for (n, digit) in digits.chars().rev().enumerate() {
        sum += digit.to_digit(10)? * if n % 2 == 0 { 3 } else { 1 };
        sum %= 10;
    }
    char::from_digit((10 - sum) % 10, 10)
}

/// Whether the last digit is the right one after the others.
pub(crate) fn right(digits: &str) -> bool {
    digits.len() > 1
        && digits
            .split_at_checked(digits.len() - 1)
            .is_some_and(|(all, last)| check_digit(all).is_some_and(|c| last.starts_with(c)))
}

/// The 13 digits for [`Kind::Ean13`](crate::Kind::Ean13) of a book, a periodical or printed music: an ISBN of 10 or 13 digits, an ISSN of 8, an ISMN of 13 or with an `M` in front. As they are printed, with or without hyphens and the name in front: `ISBN 0-306-40615-2`. The check digit has to be right.
///
/// The digits beside a periodical say its number: `format!("{}+05", book("ISSN 0317-8471")?)`.
pub fn book(number: &str) -> Result<String, Error> {
    let plain = number.replace(['\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}'], "-");
    let from = plain.len() - plain.trim_start().len();
    let name = ["ISBN-13", "ISBN-10", "ISBN", "ISSN", "ISMN"]
        .iter()
        .find(|name| {
            plain
                .get(from..from + name.len())
                .is_some_and(|t| t.eq_ignore_ascii_case(name))
        });
    let from = from + name.map_or(0, |name| name.len());
    let mut all = String::new();
    for (n, letter) in plain.chars().enumerate().skip(from) {
        match letter {
            '0'..='9' => all.push(letter),
            'M' | 'm' if all.is_empty() => all.push_str("9790"),
            // Ten, as the last one.
            'X' | 'x' if matches!(all.len(), 7 | 9) => all.push('X'),
            '-' | ':' => {}
            _ if letter.is_whitespace() => {}
            _ => return Err(Error::BadLetter(n)),
        }
    }
    // The old ones are checked by eleven: each digit times its place from the right.
    let by_eleven = |digits: &str| {
        let sum = digits
            .bytes()
            .rev()
            .zip(2..)
            .map(|(d, n)| u32::from(d & 15) * n);
        match (11 - sum.sum::<u32>() % 11) % 11 {
            10 => 'X',
            n => char::from_digit(n, 10).unwrap_or('0'),
        }
    };
    let (digits, last) = all
        .split_at_checked(all.len().saturating_sub(1))
        .unwrap_or_default();
    let (wide, wanted) = match all.len() {
        10 => (format!("978{digits}"), by_eleven(digits)),
        // Which edition it is of this price: the first.
        8 => (format!("977{digits}00"), by_eleven(digits)),
        13 if ["977", "978", "979"].iter().any(|p| all.starts_with(p)) => {
            (digits.to_owned(), check_digit(digits).unwrap_or('0'))
        }
        _ => return Err(Error::BadLength),
    };
    if !last.starts_with(wanted) {
        return Err(Error::BadCheckDigit(wanted));
    }
    let check = check_digit(&wide).unwrap_or('0');
    Ok(format!("{wide}{check}"))
}

/// What a shop put itself into the number on goods it weighs, by its own pattern: `I` a digit of the item, `V` one of the price or the weight, `.` one to pass over, and a digit that has to be there. `in_store("2012345015500", "20IIIIIVVVVV.")` is `("12345", 1550)`. These patterns are each country's or shop's own: GS1 only says that such numbers begin with 02 or 20 to 29. `None` if it is another number, or its check digit is wrong.
pub fn in_store(number: &str, pattern: &str) -> Option<(String, u64)> {
    let (digits, last) = number.split_at_checked(number.len().checked_sub(1)?)?;
    if number.len() != pattern.len() || number.len() > 14 || !last.starts_with(check_digit(digits)?)
    {
        return None;
    }
    let (mut item, mut value) = (String::new(), 0);
    for (digit, says) in number.chars().zip(pattern.chars()) {
        match says {
            'I' => item.push(digit),
            'V' => value = value * 10 + u64::from(digit.to_digit(10)?),
            '.' => {}
            _ if says == digit => {}
            _ => return None,
        }
    }
    Some((item, value))
}

/// The number of the product behind anything a scanner reads or somebody types: EAN-13, EAN-8, UPC-A, UPC-E, ITF-14, or a GS1 barcode or link that holds one. Always 14 digits, with noughts in front. Digits beside it, behind a plus or run together with it by the scanner, are left aside. A wrong check digit is [`Error::BadCheckDigit`], one that is missing [`Error::BadLength`]; what is no number of a product is [`Error::NoProduct`]. What digits alone are is said at [`Gs1::read`].
pub fn product(scanned: &str) -> Result<String, Error> {
    let text = trimmed(scanned);
    match alone(text) {
        // Asked for a product, a day that could be one is one.
        Some(Err(_)) if is_day(text) => return Err(Error::NoProduct),
        Some(goods) => return goods,
        None => {}
    }
    let read = Gs1::read(text).map_err(|error| match error {
        Error::UnknownAi(_) => Error::NoProduct,
        error => error,
    })?;
    let gtin = read.get("01").or_else(|| read.get("02"));
    gtin.map(str::to_owned).ok_or(Error::NoProduct)
}

fn trimmed(text: &str) -> &str {
    text.trim_matches([' ', '\r', '\n', '\t'])
}

/// Some scanners say first what sort of barcode it was, `]C1`: these two letters, and the rest.
fn sorted(text: &str) -> (&str, &str) {
    let sort = text
        .strip_prefix(']')
        .and_then(|rest| rest.split_at_checked(2));
    sort.unwrap_or(("", text))
}

/// These hold elements of GS1, and nothing else.
fn is_elements(sort: &str) -> bool {
    matches!(
        sort,
        "C1" | "e0" | "e1" | "e2" | "d2" | "d5" | "Q3" | "Q4" | "J1"
    )
}

/// An element that is a day and nothing else, `17271219`: as long as an EAN-8. What a scanner says to be from a shop is none.
fn is_day(text: &str) -> bool {
    let (sort, text) = sorted(text);
    !sort.starts_with('E')
        && text.len() == 8
        && ["11", "12", "13", "15", "16", "17"]
            .iter()
            .any(|ai| text.starts_with(ai))
        && Gs1::from_raw(text).is_ok()
}

/// The 12 digits of the UPC-A that a UPC-E stands for, if its check digit is right.
pub(crate) fn from_upc_e(text: &str) -> Option<String> {
    if text.len() != 8 || !digits(text) || !text.starts_with(['0', '1']) {
        return None;
    }
    let (short, last) = text.split_at_checked(7)?;
    let wide = crate::linear::wide(short)?;
    let check = check_digit(&wide)?;
    last.starts_with(check).then(|| format!("{wide}{check}"))
}

/// The number of a product as 14 digits, if a text is nothing else: as many digits as such a number has, with two or five more behind a plus or not. `None` if it is something else.
fn alone(text: &str) -> Option<Result<String, Error>> {
    let (sort, rest) = sorted(text);
    let goods = match sort {
        _ if is_elements(sort) => return None,
        // With what is beside it.
        "E3" => rest.get(..13).unwrap_or(rest),
        _ => match rest.split_once('+') {
            Some((goods, more)) if matches!(more.len(), 2 | 5) && digits(more) => goods,
            _ => rest,
        },
    };
    if !digits(goods) || !matches!(goods.len(), 8 | 11..=14) {
        return None;
    }
    // A UPC-A without its check digit, which some scanners leave out.
    if goods.len() == 11 {
        return Some(Err(Error::BadLength));
    }
    // An EAN-8 with a nought in front is never sold outside one shop; with a 1 it may be a day, too.
    let short = from_upc_e(goods).filter(|_| sort != "E4");
    let (all, last) = goods.split_at_checked(goods.len() - 1)?;
    let check = check_digit(all)?;
    let is_right = last.starts_with(check);
    Some(match short {
        Some(wide) if goods.starts_with('0') || !is_right && !is_day(text) => {
            Ok(format!("{wide:0>14}"))
        }
        _ if is_right => Ok(format!("{goods:0>14}")),
        _ => Err(Error::BadCheckDigit(check)),
    })
}

impl Gs1 {
    /// Reads what a scanner gives: raw, with the control character 29 after elements of open length; the form for people, `(01)..(10)..`; or a GS1 Digital Link, `https://..`. A scanner may say first which sort of barcode it was, its symbology identifier: `]d2`, `]E0`. Set it so.
    ///
    /// Without that, digits alone could be two things: `4006381333930` is a product's number typed wrong, or the element 400. As many digits as such a number has, 8, 12, 13 or 14, are always that number, and the error is [`Error::BadCheckDigit`] if the last one is wrong; 11 are one without its check digit, [`Error::BadLength`]. Only a day alone, `17271219`, stays an element. Behind `]C1` and the others of GS1 everything is elements.
    pub fn read(text: &str) -> Result<Self, Error> {
        let text = trimmed(text);
        let (sort, rest) = sorted(text);
        if !is_day(text)
            && let Some(goods) = alone(text)
        {
            return Self::new([("01", goods?)]);
        }
        if sort.starts_with('E') {
            // The barcodes of shops hold the number of a product and nothing else.
            return Self::new([("01", format!("{rest:0>14}"))]);
        }
        if rest.starts_with('(') {
            return Self::from_brackets(rest);
        }
        let scheme = rest
            .split_once("://")
            .map(|(scheme, _)| scheme.to_ascii_lowercase());
        if scheme.is_some_and(|s| s == "http" || s == "https") {
            return Self::from_link(rest);
        }
        Self::from_raw(rest)
    }

    fn from_raw(text: &str) -> Result<Self, Error> {
        let mut rest = text.trim_start_matches(GS);
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let known = (2..=4).find_map(|n| {
                let (ai, rest) = rest.split_at_checked(n)?;
                Some((ai, find(ai)?, rest))
            });
            let Some((ai, rule, after)) = known else {
                let ai = rest.chars().take(4).take_while(|c| *c != GS).collect();
                return Err(Error::UnknownAi(ai));
            };
            let end = if rule.fixed {
                rule.pieces.iter().map(|p| p.most).sum()
            } else {
                after.find(GS).unwrap_or(after.len())
            };
            let Some((value, after)) = after.split_at_checked(end) else {
                return Err(bad(ai, Wrong::Length));
            };
            parts.push((ai, value));
            rest = after.trim_start_matches(GS);
        }
        Self::new(parts)
    }

    fn from_brackets(text: &str) -> Result<Self, Error> {
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut rest = text;
        while let Some(after) = rest.strip_prefix('(') {
            let (ai, after) = after.split_once(')').ok_or(Error::BadLetter(text.len()))?;
            let mut value = String::new();
            let mut letters = after.char_indices();
            let mut end = after.len();
            while let Some((at, letter)) = letters.next() {
                match letter {
                    '\\' if after.get(at + 1..).is_some_and(|a| a.starts_with('(')) => {
                        value.push('(');
                        letters.next();
                    }
                    '(' => {
                        end = at;
                        break;
                    }
                    _ => value.push(letter),
                }
            }
            parts.push((ai.to_owned(), value));
            rest = after.get(end..).unwrap_or_default();
        }
        Self::new(parts)
    }

    fn from_link(text: &str) -> Result<Self, Error> {
        let text = text.split('#').next().unwrap_or_default();
        let (path, query) = text.split_once('?').unwrap_or((text, ""));
        let steps: Vec<&str> = path.split('/').skip(3).collect();
        // What comes before the key belongs to the site.
        let is_key = |n: &usize| {
            let rule = steps.get(*n).and_then(|ai| find(ai));
            rule.is_some_and(|r| r.key.is_some()) && (steps.len() - n).is_multiple_of(2)
        };
        let from = (0..steps.len()).find(is_key).ok_or(Error::NoProduct)?;
        let mut parts = Vec::new();
        for pair in steps.get(from..).unwrap_or_default().as_chunks::<2>().0 {
            let [ai, value] = pair;
            parts.push(((*ai).to_owned(), unescape(value)?));
        }
        for pair in query.split(['&', ';']) {
            let Some((ai, value)) = pair.split_once('=') else {
                continue;
            };
            // Names that are numbers are for elements, others for the site.
            if !ai.is_empty() && digits(ai) {
                parts.push((ai.to_owned(), unescape(value)?));
            }
        }
        for (ai, value) in &mut parts {
            // A GTIN may be written shorter there.
            if ai == "01" && matches!(value.len(), 8 | 12 | 13) {
                *value = format!("{value:0>14}");
            }
        }
        Self::new(parts)
    }

    /// Puts elements together, and checks each: its letters, its length, its check digit, its date.
    pub fn new<A: Into<String>, V: Into<String>>(
        parts: impl IntoIterator<Item = (A, V)>,
    ) -> Result<Self, Error> {
        let mut all: Vec<Part> = Vec::new();
        for (ai, value) in parts {
            let (ai, value) = (ai.into(), value.into());
            let rule = find(&ai).ok_or_else(|| Error::UnknownAi(ai.clone()))?;
            check(rule, &value).map_err(|wrong| bad(&ai, wrong))?;
            // Two barcodes on a pallet may say the same twice, but not two things.
            match all.iter().find(|p| p.ai == ai) {
                Some(there) if there.value != value => return Err(bad(&ai, Wrong::Twice)),
                Some(_) => {}
                None => all.push(Part { ai, value }),
            }
        }
        if all.is_empty() {
            return Err(Error::Empty);
        }
        Ok(Self { parts: all })
    }

    /// The elements in order.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// What an element says, by its number.
    pub fn get(&self, ai: &str) -> Option<&str> {
        self.parts
            .iter()
            .find(|p| p.ai == ai)
            .map(|p| p.value.as_str())
    }

    /// The product: 14 digits, element 01.
    pub fn gtin(&self) -> Option<&str> {
        self.get("01")
    }

    /// The box or pallet: 18 digits, element 00.
    pub fn sscc(&self) -> Option<&str> {
        self.get("00")
    }

    /// The batch, element 10.
    pub fn batch(&self) -> Option<&str> {
        self.get("10")
    }

    /// The serial number, element 21.
    pub fn serial(&self) -> Option<&str> {
        self.get("21")
    }

    /// How many: element 30, or 37 for what is in a box.
    pub fn count(&self) -> Option<u64> {
        self.get("30").or_else(|| self.get("37"))?.parse().ok()
    }

    /// The day after which it is not to be used, element 17. A barcode has two digits of the year: `today` tells the century, never more than 50 years away.
    pub fn expiry(&self, today: Date) -> Option<Date> {
        self.date("17", today)
    }

    /// Until when it is best (15).
    pub fn best_before(&self, today: Date) -> Option<Date> {
        self.date("15", today)
    }

    /// Any day: 11 made, 13 packed, 15 best before, 16 sell by, 17 use by. Without a day in the month it is the last.
    pub fn date(&self, ai: &str, today: Date) -> Option<Date> {
        let value = self.get(ai)?;
        let two = |at: usize| value.get(at..at + 2)?.parse::<i16>().ok();
        let (year, month, day) = (two(0)?, two(2)? as i8, two(4)? as i8);
        let mut year = today.year() / 100 * 100 + year;
        // General Specifications, 7.12.
        if year - today.year() >= 51 {
            year -= 100;
        } else if today.year() - year >= 50 {
            year += 100;
        }
        let first = Date::new(year, month, 1).ok()?;
        if day == 0 {
            return Some(first.last_of_month());
        }
        Date::new(year, month, day).ok()
    }

    /// What it costs (392, 393): a decimal, and the currency by its number in ISO 4217, `978` for EUR, if it is said. What is to be paid in all is 390 and 391: see [`Gs1::decimal`].
    pub fn price(&self) -> Option<(String, Option<String>)> {
        if let Some(price) = self.decimal("393") {
            let part = self.parts.iter().find(|p| p.ai.starts_with("393"))?;
            return Some((price, part.value.get(..3).map(str::to_owned)));
        }
        Some((self.decimal("392")?, None))
    }

    /// A weight, a length, an amount, by the first three digits of its number: `310` is the net weight in kilograms. The fourth says how many places it has; here it is a decimal, `1.250`.
    pub fn decimal(&self, ai: &str) -> Option<String> {
        if ai.len() != 3
            || !matches!(
                ai.get(..2),
                Some("31" | "32" | "33" | "34" | "35" | "36" | "39")
            )
        {
            return None;
        }
        let part = self
            .parts
            .iter()
            .find(|p| p.ai.len() == 4 && p.ai.starts_with(ai))?;
        let places = part.ai.chars().next_back()?.to_digit(10)? as usize;
        // With 391 and 393 a currency comes first.
        let digits = if matches!(ai, "391" | "393") {
            part.value.get(3..)?
        } else {
            &part.value
        };
        let digits = format!("{digits:0>width$}", width = places + 1);
        let (whole, rest) = digits.split_at_checked(digits.len() - places)?;
        let whole = whole.trim_start_matches('0');
        let whole = if whole.is_empty() { "0" } else { whole };
        Some(if places == 0 {
            whole.to_owned()
        } else {
            format!("{whole}.{rest}")
        })
    }

    /// The form for people: `(01)04006381333931(10)AB`.
    pub fn brackets(&self) -> String {
        let mut out = String::new();
        for Part { ai, value } in &self.parts {
            out.push('(');
            out.push_str(ai);
            out.push(')');
            out.push_str(&value.replace('(', "\\("));
        }
        out
    }

    /// The form scanners give, the control character 29 after elements of open length. To read it again put `]C1` in front: elements that are digits only may be as long as the number of a product.
    pub fn raw(&self) -> String {
        let mut out = String::new();
        let mut open = false;
        for Part { ai, value } in &self.parts {
            if open {
                out.push(GS);
            }
            out.push_str(ai);
            out.push_str(value);
            open = !find(ai).is_some_and(|r| r.fixed);
        }
        out
    }

    /// A GS1 Digital Link: the address of a site, and after it the elements. None if no element can lead one, or one may not be in it.
    pub fn link(&self, site: &str) -> Option<String> {
        let key = self
            .parts
            .iter()
            .find(|p| find(&p.ai).is_some_and(|r| r.key.is_some()))?;
        let ways = find(&key.ai)?.key.as_ref()?;
        // The way with the most of the elements there are.
        let there = |way: &&Vec<&str>| way.iter().filter(|ai| self.get(ai).is_some()).count();
        let way = ways
            .iter()
            .rev()
            .max_by_key(there)
            .cloned()
            .unwrap_or_default();
        let mut out = site.trim_end_matches('/').to_owned();
        let mut used = vec![key.ai.as_str()];
        used.extend(way.iter().copied().filter(|ai| self.get(ai).is_some()));
        for ai in &used {
            out.push('/');
            out.push_str(ai);
            out.push('/');
            out.push_str(&escape(self.get(ai).unwrap_or_default()));
        }
        let mut before = '?';
        for Part { ai, value } in self.parts.iter().filter(|p| !used.contains(&p.ai.as_str())) {
            if !find(ai).is_some_and(|r| r.linked) {
                return None;
            }
            out.push(before);
            out.push_str(ai);
            out.push('=');
            out.push_str(&escape(value));
            before = '&';
        }
        Some(out)
    }
}

/// What GS1 calls an element: `USE BY or EXPIRY` for 17.
pub fn title(ai: &str) -> Option<&'static str> {
    find(ai).map(|r| r.title)
}

fn bad(ai: &str, wrong: Wrong) -> Error {
    Error::BadPart {
        ai: ai.to_owned(),
        wrong,
    }
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn unescape(text: &str) -> Result<String, Error> {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((b, after)) = rest.split_first() {
        rest = after;
        if *b != b'%' {
            out.push(*b);
            continue;
        }
        let two = after.get(..2).and_then(|two| std::str::from_utf8(two).ok());
        let two = two.and_then(|two| u8::from_str_radix(two, 16).ok());
        out.push(two.ok_or(Error::BadLetter(text.len() - after.len() - 1))?);
        rest = after.get(2..).unwrap_or_default();
    }
    String::from_utf8(out).map_err(|_| Error::BadLetter(0))
}

fn check(rule: &Rule, value: &str) -> Result<(), Wrong> {
    let mut rest = value;
    for piece in &rule.pieces {
        if rest.is_empty() && piece.optional {
            continue;
        }
        let len = rest.len().min(piece.most);
        if len < piece.least {
            return Err(Wrong::Length);
        }
        let (now, after) = rest.split_at_checked(len).ok_or(Wrong::Letter)?;
        let fits = |b: u8| match piece.set {
            b'N' => b.is_ascii_digit(),
            b'X' => b.is_ascii_alphanumeric() || b"!\"%&'()*+,-./:;<=>?_".contains(&b),
            b'Y' => b.is_ascii_digit() || b.is_ascii_uppercase() || b"#-/".contains(&b),
            _ => b.is_ascii_alphanumeric() || b"-_=".contains(&b),
        };
        if !now.bytes().all(fits) {
            return Err(Wrong::Letter);
        }
        for name in &piece.checks {
            one(name, now)?;
        }
        rest = after;
    }
    if rest.is_empty() {
        Ok(())
    } else {
        Err(Wrong::Length)
    }
}

/// The checks the dictionary names. Those against lists of others (countries, currencies, sorts of packages, coupons) are not made.
fn one(name: &str, value: &str) -> Result<(), Wrong> {
    let number = |from: usize, to: usize| {
        value
            .get(from..to)
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(u64::MAX)
    };
    let ok = |yes: bool, wrong: Wrong| if yes { Ok(()) } else { Err(wrong) };
    let day = |year: u64, at: usize, open: bool| {
        let (month, day) = (number(at, at + 2), number(at + 2, at + 4));
        let day = if open && day == 0 { 1 } else { day };
        let date = i16::try_from(year)
            .ok()
            .zip(i8::try_from(month).ok())
            .zip(i8::try_from(day).ok());
        ok(
            date.is_some_and(|((y, m), d)| Date::new(y, m, d).is_ok()),
            Wrong::Date,
        )
    };
    match name {
        "csum" => ok(right(value), Wrong::CheckDigit),
        "csumalpha" => ok(letters_check(value), Wrong::CheckDigit),
        "gcppos1" => ok(value.get(..4).is_some_and(digits), Wrong::Value),
        "gcppos2" => ok(value.get(1..5).is_some_and(digits), Wrong::Value),
        // 2000 had a 29th of February: which century it is cannot be known here, 1900 had none.
        "yymmdd" | "yymmd0" => day(2000 + number(0, 2), 2, name.ends_with('0')),
        "yyyymmdd" | "yyyymmd0" => day(number(0, 4), 4, name.ends_with('0')),
        "hh" => ok(number(0, 2) < 24, Wrong::Date),
        "mi" | "ss" => ok(number(0, 2) < 60, Wrong::Date),
        "hhmi" => ok(number(0, 2) < 24 && number(2, 4) < 60, Wrong::Date),
        "zero" => ok(value.bytes().all(|b| b == b'0'), Wrong::Value),
        "nonzero" => ok(value.bytes().any(|b| b != b'0'), Wrong::Value),
        "nozeroprefix" => ok(value == "0" || !value.starts_with('0'), Wrong::Value),
        "hasnondigit" => ok(!digits(value), Wrong::Value),
        "hyphen" => ok(value.bytes().all(|b| b == b'-'), Wrong::Value),
        "importeridx" => ok(!value.contains('='), Wrong::Letter),
        "yesno" => ok(matches!(value, "0" | "1"), Wrong::Value),
        "winding" => ok(matches!(value, "0" | "1" | "9"), Wrong::Value),
        "iso5218" => ok(matches!(value, "0" | "1" | "2" | "9"), Wrong::Value),
        "latitude" => ok(number(0, 10) <= 1_800_000_000, Wrong::Value),
        "longitude" => ok(number(0, 10) <= 3_600_000_000, Wrong::Value),
        "pieceoftotal" => {
            let half = value.len() / 2;
            let (piece, total) = (number(0, half), number(half, value.len()));
            ok(piece > 0 && piece <= total, Wrong::Value)
        }
        "posinseqslash" => {
            let pair = value
                .split_once('/')
                .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)));
            ok(pair.is_some_and(|(a, b)| a > 0 && a <= b), Wrong::Value)
        }
        "pcenc" => ok(unescape(value).is_ok(), Wrong::Letter),
        "iban" => ok(iban(value), Wrong::CheckDigit),
        _ => Ok(()),
    }
}

fn digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn iban(value: &str) -> bool {
    (11..=34).contains(&value.len()) && in_digits(value) == 1
}

/// What an account or a reference leaves by 97, its first four letters at the end and letters as two digits: 1 if it is right.
pub(crate) fn in_digits(value: &str) -> u32 {
    let turned = value.bytes().cycle().skip(4).take(value.len());
    turned.fold(0, |sum: u32, b| match b {
        b'0'..=b'9' => (sum * 10 + u32::from(b - b'0')) % 97,
        b'A'..=b'Z' => (sum * 100 + u32::from(b - b'A') + 10) % 97,
        _ => 97 * 97,
    })
}

/// Two letters that check a value of letters: General Specifications, 7.9.5.
fn letters_check(value: &str) -> bool {
    const SET: &[u8] =
        b"!\"%&'()*+,-./0123456789:;<=>?ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz";
    const PAIRS: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let bytes = value.as_bytes();
    let Some((all, pair)) = bytes.split_last_chunk::<2>() else {
        return false;
    };
    let primes = (2_usize..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0));
    let mut sum = 0;
    for (b, prime) in all.iter().rev().zip(primes) {
        let Some(weight) = SET.iter().position(|s| s == b) else {
            return false;
        };
        sum = (sum + weight * prime) % 1021;
    }
    [PAIRS.get(sum >> 5), PAIRS.get(sum & 31)] == [pair.first(), pair.last()]
}
