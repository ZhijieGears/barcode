//! What stands in an RFID tag: the EPC of GS1's Tag Data Standard 2.3.

use crate::error::{Error, Wrong};
use crate::gs1::{Gs1, check_digit};

/// Bits, the first on the left.
#[derive(Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, value: u128, count: usize) {
        self.0
            .extend((0..count).rev().map(|n| n < 128 && value >> n & 1 == 1));
    }

    /// Whole words of 16 bits, `least` bits at least.
    fn bytes(mut self, least: usize) -> Vec<u8> {
        let all = self.0.len().max(least).next_multiple_of(16);
        self.0.resize(all, false);
        let one = |eight: &[bool]| eight.iter().fold(0, |all, bit| all << 1 | u8::from(*bit));
        self.0.chunks(8).map(one).collect()
    }
}

/// The same read, from the left.
struct Reader<'a>(&'a [u8], usize);

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<u128, Error> {
        let mut all = 0;
        for _ in 0..count {
            let byte = self.0.get(self.1 / 8).ok_or(Error::BadTag)?;
            all = all << 1 | u128::from(byte >> (7 - self.1 % 8) & 1);
            self.1 += 1;
        }
        Ok(all)
    }

    /// A number of so many digits.
    fn digits(&mut self, bits: usize, digits: usize) -> Result<String, Error> {
        let value = self.take(bits)?;
        if digits == 0 {
            return if value == 0 {
                Ok(String::new())
            } else {
                Err(Error::BadTag)
            };
        }
        let text = format!("{value:0digits$}");
        if text.len() > digits {
            Err(Error::BadTag)
        } else {
            Ok(text)
        }
    }
}

/// What is numbered: the elements that say it, and how the parts are laid out in a tag.
struct Sort {
    /// What the number is in GS1, and what may follow it.
    ai: &'static str,
    more: Option<&'static str>,
    /// Which layout it is: in 96 bits, in more, and without the length of the company's part.
    short: u8,
    long: Option<u8>,
    plus: u8,
    name: &'static str,
}

const SORTS: [Sort; 5] = [
    Sort {
        ai: "01",
        more: Some("21"),
        short: 0x30,
        long: Some(0x36),
        plus: 0xF7,
        name: "sgtin",
    },
    Sort {
        ai: "00",
        more: None,
        short: 0x31,
        long: None,
        plus: 0xF9,
        name: "sscc",
    },
    Sort {
        ai: "414",
        more: Some("254"),
        short: 0x32,
        long: Some(0x39),
        plus: 0xF2,
        name: "sgln",
    },
    Sort {
        ai: "8003",
        more: None,
        short: 0x33,
        long: Some(0x37),
        plus: 0xF1,
        name: "grai",
    },
    Sort {
        ai: "8004",
        more: None,
        short: 0x34,
        long: Some(0x38),
        plus: 0xFA,
        name: "giai",
    },
];

/// Bits of the company's part, of 12 digits down to 6.
const COMPANY: [usize; 7] = [40, 37, 34, 30, 27, 24, 20];

/// Bits of the numbers that have so many digits.
fn bits_of(digits: usize) -> usize {
    (128 - (10_u128.pow(digits as u32) - 1).leading_zeros()) as usize
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";
const SMALL_HEX: &[u8; 16] = b"0123456789abcdef";
const BASE_64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const FORTY: &[u8; 39] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ-.:0123456789";

fn place(among: &[u8], letter: u8) -> Option<u128> {
    let place = among.iter().position(|l| *l == letter);
    place.map(|p| p as u128)
}

/// Letters and digits in as few bits as they need: which sort they are, how many, and they themselves.
fn put_letters(out: &mut Bits, text: &str) {
    let all = |among: &[u8]| text.bytes().all(|b| place(among, b).is_some());
    let count = text.len();
    let each = |out: &mut Bits, sort: u128, among: Option<&[u8]>, bits: usize| {
        out.put(sort, 3);
        out.put(count as u128, 5);
        for letter in text.bytes() {
            let value = among.map_or(Some(u128::from(letter)), |a| place(a, letter));
            out.put(value.unwrap_or(0), bits);
        }
    };
    if text.bytes().all(|b| b.is_ascii_digit()) {
        out.put(0, 3);
        out.put(count as u128, 5);
        out.put(
            text.parse().unwrap_or(0),
            if count == 0 { 0 } else { bits_of(count) },
        );
    } else if all(HEX) {
        each(out, 1, Some(HEX), 4);
    } else if all(SMALL_HEX) {
        each(out, 2, Some(SMALL_HEX), 4);
    } else if all(FORTY) && !(all(BASE_64) && 6 * count < 16 * count.div_ceil(3)) {
        out.put(5, 3);
        out.put(count as u128, 5);
        for three in text.as_bytes().chunks(3) {
            let one = |n: usize| {
                three
                    .get(n)
                    .and_then(|l| place(FORTY, *l))
                    .map_or(0, |p| p + 1)
            };
            out.put(1600 * one(0) + 40 * one(1) + one(2) + 1, 16);
        }
    } else if all(BASE_64) {
        each(out, 3, Some(BASE_64), 6);
    } else {
        each(out, 4, None, 7);
    }
}

fn letters(from: &mut Reader) -> Result<String, Error> {
    let sort = from.take(3)?;
    let count = from.take(5)? as usize;
    let mut out = String::new();
    let (among, bits): (&[u8], usize) = match sort {
        0 => {
            let bits = if count == 0 { 0 } else { bits_of(count) };
            return from.digits(bits, count);
        }
        1 => (HEX, 4),
        2 => (SMALL_HEX, 4),
        3 => (BASE_64, 6),
        4 => (&[], 7),
        5 => {
            for _ in 0..count.div_ceil(3) {
                let value = from.take(16)?.checked_sub(1).ok_or(Error::BadTag)? as usize;
                for n in [value / 1600, value / 40 % 40, value % 40] {
                    let letter = n.checked_sub(1).and_then(|n| FORTY.get(n));
                    // Only what is missing at the end is none.
                    if letter.is_some() != (out.len() < count) {
                        return Err(Error::BadTag);
                    }
                    out.extend(letter.map(|l| char::from(*l)));
                }
            }
            return Ok(out);
        }
        _ => return Err(Error::BadTag),
    };
    for _ in 0..count {
        let value = from.take(bits)? as usize;
        let letter = if sort == 4 {
            Some(value as u8)
        } else {
            among.get(value).copied()
        };
        out.push(letter.map(char::from).ok_or(Error::BadTag)?);
    }
    Ok(out)
}

/// The electronic product code of an RFID tag: a product with its serial number, a pallet or parcel, a place, or something that comes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Epc {
    bytes: Vec<u8>,
    gs1: Gs1,
    filter: u8,
    company: Option<usize>,
}

impl Epc {
    /// The code of the elements that number something for good: 01 with 21, 00, 414 alone or with 254, 8003 with a serial number, or 8004; others are left aside.
    ///
    /// `company` is how many digits, 6 to 12, the company's own number has, which GS1 gave to it: most readers and programs know only tags that say so. `None` writes the forms of 2022, which do without. `filter` says on what the tag is, for readers that look for one sort only: 0 anything; for products 1 a piece for the shop, 2 a full box, 6 the unit load; for an SSCC 2 a full box, 6 a pallet.
    pub fn new(gs1: &Gs1, company: Option<usize>, filter: u8) -> Result<Self, Error> {
        let (sort, value) = SORTS
            .iter()
            .find_map(|sort| Some((sort, gs1.get(sort.ai)?)))
            .ok_or(Error::NoProduct)?;
        if filter > 7 || company.is_some_and(|c| !(6..=12).contains(&c)) {
            return Err(Error::BadSize);
        }
        let missing = |ai: &str| Error::BadPart {
            ai: ai.to_owned(),
            wrong: Wrong::Length,
        };
        let more = match (sort.ai, sort.more) {
            // A thing without a number of its own has no code.
            ("01", _) => Some(gs1.get("21").ok_or_else(|| missing("21"))?),
            ("8003", _) if value.len() < 15 => return Err(missing("8003")),
            (_, more) => more.and_then(|ai| gs1.get(ai)),
        };
        let bytes = match company {
            Some(company) => classic(sort, value, more, company, filter),
            None => plus(sort, value, more, filter),
        };
        let mut parts = vec![(sort.ai, value)];
        parts.extend(sort.more.zip(more));
        Ok(Self {
            bytes: bytes.ok_or(Error::TooLong)?,
            gs1: Gs1::new(parts)?,
            filter,
            company,
        })
    }

    /// Reads what a reader of tags gives: the EPC in hexadecimal digits. What is no code of these sorts is `bad_tag`; one that holds elements beside them, as those of 2022 can, too.
    pub fn read(hex: &str) -> Result<Self, Error> {
        let hex = hex.trim();
        if hex.len() > 124 || !hex.len().is_multiple_of(2) {
            return Err(Error::BadTag);
        }
        let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
        let pairs = hex.as_bytes().as_chunks::<2>().0.iter();
        let bytes: Option<Vec<u8>> = pairs
            .map(|[a, b]| Some(digit(*a)? << 4 | digit(*b)?))
            .collect();
        let bytes = bytes.ok_or(Error::BadTag)?;
        let mut from = Reader(&bytes, 0);
        let header = from.take(8)? as u8;
        let is = |s: &&Sort| s.short == header || s.long == Some(header) || s.plus == header;
        let sort = SORTS.iter().find(is).ok_or(Error::BadTag)?;
        let (value, more, filter, company) = if sort.plus == header {
            if from.take(1)? == 1 {
                return Err(Error::BadTag);
            }
            let filter = from.take(3)? as u8;
            let (value, more) = read_plus(sort, &mut from)?;
            (value, more, filter, None)
        } else {
            let filter = from.take(3)? as u8;
            let part = from.take(3)? as usize;
            let (value, more) = read_classic(sort, sort.short == header, part, &mut from)?;
            (value, more, filter, Some(12 - part))
        };
        let mut parts = vec![(sort.ai, value)];
        parts.extend(sort.more.zip(more));
        Ok(Self {
            gs1: Gs1::new(parts)?,
            bytes,
            filter,
            company,
        })
    }

    /// The elements of GS1 it says.
    pub fn gs1(&self) -> &Gs1 {
        &self.gs1
    }

    /// On what the tag is, 0 to 7.
    pub fn filter(&self) -> u8 {
        self.filter
    }

    /// How many digits the company's number has, if the tag says it.
    pub fn company(&self) -> Option<usize> {
        self.company
    }

    /// What is written into the tag, 12 bytes for most: whole words of 16 bits.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The same in hexadecimal digits, as readers and printers have it.
    pub fn hex(&self) -> String {
        self.bytes.iter().map(|b| format!("{b:02X}")).collect()
    }

    /// The code as an address, `urn:epc:id:sgtin:4006381.033393.17`, as programs for EPCIS exchange it. `None` for the forms of 2022, for which it is [`Gs1::link`].
    pub fn uri(&self) -> Option<String> {
        let company = self.company?;
        let sort = SORTS.iter().find(|s| self.gs1.get(s.ai).is_some())?;
        let value = self.gs1.get(sort.ai)?;
        let (first, second, more) = split(sort, value, company)?;
        let more = sort.more.map_or(more, |ai| self.gs1.get(ai).unwrap_or("0"));
        let mut text = format!("urn:epc:id:{}:{first}", sort.name);
        if sort.ai != "8004" {
            text.push('.');
            text.push_str(&second);
        }
        if sort.ai != "00" {
            text.push('.');
            for b in more.bytes() {
                match b {
                    b'"' | b'%' | b'&' | b'/' | b'<' | b'>' | b'?' | b'#' => {
                        text.push_str(&format!("%{b:02X}"));
                    }
                    _ => text.push(char::from(b)),
                }
            }
        }
        Some(text)
    }
}

/// The company's number, what it gave a number, and the serial number behind it.
fn split<'a>(sort: &Sort, value: &'a str, company: usize) -> Option<(&'a str, String, &'a str)> {
    let first = |from: usize| value.get(from..from + company);
    Some(match sort.ai {
        // The digit in front goes with the number of the product or the box.
        "01" => (
            first(1)?,
            format!("{}{}", value.get(..1)?, value.get(1 + company..13)?),
            "",
        ),
        "00" => (
            first(1)?,
            format!("{}{}", value.get(..1)?, value.get(1 + company..17)?),
            "",
        ),
        "414" => (first(0)?, value.get(company..12)?.to_owned(), ""),
        "8003" => (
            first(1)?,
            value.get(1 + company..13)?.to_owned(),
            value.get(14..)?,
        ),
        _ => (first(0)?, String::new(), value.get(company..)?),
    })
}

/// Bits of a serial number in a tag of 96 bits, and in a longer one.
fn serial(sort: &Sort, part: usize) -> (usize, usize) {
    match sort.ai {
        "00" => (0, 0),
        "414" => (41, 140),
        "8003" => (38, 112),
        "8004" => {
            let less = |all: usize| all - COMPANY.get(part).copied().unwrap_or(0);
            (less(82), less(188))
        }
        _ => (38, 140),
    }
}

/// Digits of what the company gave a number.
const fn own(sort: &Sort, part: usize) -> usize {
    match sort.ai.as_bytes() {
        b"01" => 1 + part,
        b"00" => 5 + part,
        b"8004" => 0,
        _ => part,
    }
}

/// How many bits these digits have: the company's number and they always make as many together.
fn own_bits(sort: &Sort, part: usize) -> usize {
    let company = COMPANY.get(part).copied().unwrap_or(0);
    match sort.ai {
        "01" | "8003" => 44 - company,
        "00" => 58 - company,
        "414" => 41 - company,
        _ => 0,
    }
}

fn classic(
    sort: &Sort,
    value: &str,
    more: Option<&str>,
    company: usize,
    filter: u8,
) -> Option<Vec<u8>> {
    let part = 12 - company;
    let (first, second, rest) = split(sort, value, company)?;
    let rest = more.unwrap_or(if sort.ai == "414" { "0" } else { rest });
    let (short, long) = serial(sort, part);
    // A number without noughts in front fits into the short one.
    let plain = rest.bytes().all(|b| b.is_ascii_digit()) && (rest == "0" || !rest.starts_with('0'));
    let number = rest
        .parse::<u128>()
        .ok()
        .filter(|n| plain && *n < 1 << short);
    let mut out = Bits::default();
    let header = match number {
        _ if sort.ai == "00" => sort.short,
        Some(_) => sort.short,
        None => sort.long?,
    };
    out.put(u128::from(header), 8);
    out.put(u128::from(filter), 3);
    out.put(part as u128, 3);
    out.put(first.parse().ok()?, COMPANY.get(part).copied()?);
    out.put(second.parse().unwrap_or(0), own_bits(sort, part));
    match number {
        _ if sort.ai == "00" => {}
        Some(number) => out.put(number, short),
        None => {
            if rest.len() * 7 > long || rest.is_empty() {
                return None;
            }
            rest.bytes().for_each(|b| out.put(u128::from(b), 7));
            out.put(0, long - rest.len() * 7);
        }
    }
    Some(out.bytes(96))
}

fn read_classic(
    sort: &Sort,
    short: bool,
    part: usize,
    from: &mut Reader,
) -> Result<(String, Option<String>), Error> {
    let bits = COMPANY.get(part).copied().ok_or(Error::BadTag)?;
    let company = 12 - part;
    let first = from.digits(bits, company)?;
    let second = from.digits(own_bits(sort, part), own(sort, part))?;
    let (narrow, wide) = serial(sort, part);
    let rest = if sort.ai == "00" {
        String::new()
    } else if short {
        from.take(narrow)?.to_string()
    } else {
        let mut text = String::new();
        let mut ended = false;
        for _ in 0..wide / 7 {
            let letter = from.take(7)? as u8;
            // Nothing follows the end.
            if ended && letter != 0 {
                return Err(Error::BadTag);
            }
            ended |= letter == 0;
            text.extend((!ended).then_some(char::from(letter)));
        }
        text
    };
    let checked = |digits: String| {
        let last = check_digit(&digits).ok_or(Error::BadTag)?;
        Ok::<_, Error>(format!("{digits}{last}"))
    };
    // The digit in front of the company's number stands behind it.
    let turned = || {
        let (front, after) = second.split_at_checked(1).ok_or(Error::BadTag)?;
        checked(format!("{front}{first}{after}"))
    };
    Ok(match sort.ai {
        "01" => (turned()?, Some(rest)),
        "00" => (turned()?, None),
        "414" => (
            checked(format!("{first}{second}"))?,
            Some(rest).filter(|r| r != "0"),
        ),
        "8003" => (
            format!("0{}{rest}", checked(format!("{first}{second}"))?),
            None,
        ),
        _ => (format!("{first}{rest}"), None),
    })
}

fn plus(sort: &Sort, value: &str, more: Option<&str>, filter: u8) -> Option<Vec<u8>> {
    let mut out = Bits::default();
    out.put(u128::from(sort.plus), 8);
    // No other elements behind it.
    out.put(0, 1);
    out.put(u128::from(filter), 3);
    let nibbles = |out: &mut Bits, digits: &str| {
        digits.bytes().for_each(|b| out.put(u128::from(b & 15), 4));
    };
    match sort.ai {
        "8003" => {
            let (number, rest) = value.split_at_checked(14)?;
            nibbles(&mut out, number);
            put_letters(&mut out, rest);
        }
        "8004" => {
            let count = value.bytes().take_while(u8::is_ascii_digit).count();
            let (digits, rest) = value.split_at_checked(count)?;
            nibbles(&mut out, digits);
            out.put(if rest.is_empty() { 15 } else { 14 }, 4);
            if !rest.is_empty() {
                put_letters(&mut out, rest);
            }
        }
        _ => {
            nibbles(&mut out, value);
            if sort.more.is_some() {
                put_letters(&mut out, more.unwrap_or(""));
            }
        }
    }
    Some(out.bytes(0))
}

fn read_plus(sort: &Sort, from: &mut Reader) -> Result<(String, Option<String>), Error> {
    let mut value = String::new();
    let count = match sort.ai {
        "00" => 18,
        "414" => 13,
        "8004" => 30,
        _ => 14,
    };
    for _ in 0..count {
        match from.take(4)? as u8 {
            digit @ 0..=9 => value.push(char::from(b'0' + digit)),
            15 if sort.ai == "8004" => return Ok((value, None)),
            14 if sort.ai == "8004" => {
                value.push_str(&letters(from)?);
                return Ok((value, None));
            }
            _ => return Err(Error::BadTag),
        }
    }
    match sort.ai {
        // As many digits as there may be, and the end behind them.
        "8004" if from.take(4)? != 15 => return Err(Error::BadTag),
        "8003" => value.push_str(&letters(from)?),
        "00" | "8004" => {}
        _ => {
            let more = letters(from)?;
            return Ok((
                value,
                Some(more).filter(|m| sort.ai == "01" || !m.is_empty()),
            ));
        }
    }
    Ok((value, None))
}
