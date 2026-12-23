//! Barcodes of bars.

use std::ops::Range;

use crate::error::Error;
use crate::gs1::{check_digit, right};

/// The bars of a symbol, without the space around it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Linear {
    /// Whether each module is dark.
    pub bars: Vec<bool>,
    /// The space it needs, left and right, in modules.
    pub quiet: (u32, u32),
    /// How high it usually is, in modules; if not said, by its width.
    pub height: Option<u32>,
    /// Bars that reach down between the digits.
    pub long: Vec<Range<usize>>,
    /// Digits that have a place: in the middle of these modules.
    pub digits: Vec<(char, f64)>,
    /// How thick the frame around it is.
    pub frame: u32,
    /// What is written below.
    pub text: String,
    /// From this module on there is a small barcode of its own, whose digits stand above it.
    pub beside: Option<usize>,
}

/// Bars and spaces by turns, by their widths.
fn widths(out: &mut Vec<bool>, widths: impl IntoIterator<Item = u8>, mut dark: bool) {
    for width in widths {
        out.extend(std::iter::repeat_n(dark, usize::from(width)));
        dark = !dark;
    }
}

/// ISO/IEC 15417, table 1: characters 0 to 106, the last is the stop.
pub(crate) const CODE_128: [&[u8]; 107] = [
    b"212222", b"222122", b"222221", b"121223", b"121322", b"131222", b"122213", b"122312",
    b"132212", b"221213", b"221312", b"231212", b"112232", b"122132", b"122231", b"113222",
    b"123122", b"123221", b"223211", b"221132", b"221231", b"213212", b"223112", b"312131",
    b"311222", b"321122", b"321221", b"312212", b"322112", b"322211", b"212123", b"212321",
    b"232121", b"111323", b"131123", b"131321", b"112313", b"132113", b"132311", b"211313",
    b"231113", b"231311", b"112133", b"112331", b"132131", b"113123", b"113321", b"133121",
    b"313121", b"211331", b"231131", b"213113", b"213311", b"213131", b"311123", b"311321",
    b"331121", b"312113", b"312311", b"332111", b"314111", b"221411", b"431111", b"111224",
    b"111422", b"121124", b"121421", b"141122", b"141221", b"112214", b"112412", b"122114",
    b"122411", b"142112", b"142211", b"241211", b"221114", b"413111", b"241112", b"134111",
    b"111242", b"121142", b"121241", b"114212", b"124112", b"124211", b"411212", b"421112",
    b"421211", b"212141", b"214121", b"412121", b"111143", b"111341", b"131141", b"114113",
    b"114311", b"411113", b"411311", b"113141", b"114131", b"311141", b"411131", b"211412",
    b"211214", b"211232", b"2331112",
];

pub(crate) const SHIFT: u8 = 98;
pub(crate) const FNC1: u8 = 102;
pub(crate) const START_A: u8 = 103;

/// What a letter is in set A (0) or B (1).
fn in_set(letter: u8, set: usize) -> Option<u8> {
    match (set, letter) {
        (0, 0..32) => Some(letter + 64),
        (0, 32..96) | (1, 32..128) => Some(letter - 32),
        _ => None,
    }
}

/// The fewest characters that say it: from the end, what is left costs in each of the sets A, B and C.
fn code_128(data: &[Option<u8>]) -> Vec<u8> {
    const NONE: u32 = u32::MAX / 2;
    /// What to do next, in a set.
    #[derive(Clone, Copy)]
    enum Step {
        To(usize),
        One(u8),
        Shifted(u8),
        Pair(u8),
    }
    let digit = |n: usize| {
        data.get(n)
            .copied()
            .flatten()
            .filter(u8::is_ascii_digit)
            .map(|d| d - b'0')
    };
    let mut after = [(0, Step::To(0)); 3];
    let mut two_after = [(NONE, Step::To(0)); 3];
    let mut steps = Vec::with_capacity(data.len());
    for (n, letter) in data.iter().enumerate().rev() {
        let mut now = [(NONE, Step::To(0)); 3];
        for (set, now) in now.iter_mut().enumerate() {
            let cost = after.get(set).map_or(NONE, |a| a.0);
            *now = match letter {
                None => (cost + 1, Step::One(FNC1)),
                Some(_) if set == 2 => match (digit(n), digit(n + 1)) {
                    (Some(a), Some(b)) => (two_after[2].0 + 1, Step::Pair(a * 10 + b)),
                    _ => (NONE, Step::To(0)),
                },
                Some(letter) => match (in_set(*letter, set), in_set(*letter, 1 - set)) {
                    (Some(value), _) => (cost + 1, Step::One(value)),
                    (None, Some(value)) => (cost + 2, Step::Shifted(value)),
                    (None, None) => (NONE, Step::To(0)),
                },
            };
        }
        let direct = now;
        for (set, now) in now.iter_mut().enumerate() {
            for (other, direct) in direct.iter().enumerate() {
                if other != set && direct.0 + 1 < now.0 {
                    *now = (direct.0 + 1, Step::To(other));
                }
            }
        }
        steps.push(now);
        two_after = after;
        after = now;
    }
    steps.reverse();
    let mut set = (0..3)
        .min_by_key(|s| after.get(*s).map_or(NONE, |a| a.0))
        .unwrap_or(1);
    let mut out = vec![START_A + set as u8];
    let mut n = 0;
    while let Some(now) = steps.get(n) {
        match now.get(set).map(|s| s.1) {
            Some(Step::To(other)) => {
                set = other;
                // 101 to A, 100 to B, 99 to C.
                out.push(101 - set as u8);
                continue;
            }
            Some(Step::One(value)) => out.push(value),
            Some(Step::Shifted(value)) => out.extend([SHIFT, value]),
            Some(Step::Pair(value)) => {
                out.push(value);
                n += 1;
            }
            None => break,
        }
        n += 1;
    }
    let sum: usize = out
        .iter()
        .enumerate()
        .map(|(n, value)| n.max(1) * usize::from(*value))
        .sum();
    out.push((sum % 103) as u8);
    out.push(106);
    out
}

/// Code 128 of letters, and of the mark FNC1 where there is none.
pub(crate) fn of_128(data: &[Option<u8>], text: String) -> Linear {
    let mut bars = Vec::new();
    for value in code_128(data) {
        let pattern = CODE_128
            .get(usize::from(value))
            .copied()
            .unwrap_or_default();
        widths(&mut bars, pattern.iter().map(|b| b - b'0'), true);
    }
    Linear {
        bars,
        quiet: (10, 10),
        text,
        ..Linear::default()
    }
}

/// ISO/IEC 15420: the widths of the digits, a space first.
pub(crate) const DIGITS: [[u8; 4]; 10] = [
    [3, 2, 1, 1],
    [2, 2, 2, 1],
    [2, 1, 2, 2],
    [1, 4, 1, 1],
    [1, 1, 3, 2],
    [1, 2, 3, 1],
    [1, 1, 1, 4],
    [1, 3, 1, 2],
    [1, 2, 1, 3],
    [3, 1, 1, 2],
];

/// Which digits on the left are turned round, by the digit in front; of UPC-E, by the last.
pub(crate) const TURNED: [u8; 10] = [
    0b000_000, 0b001_011, 0b001_101, 0b001_110, 0b010_011, 0b011_001, 0b011_100, 0b010_101,
    0b010_110, 0b011_010,
];

fn left(out: &mut Vec<bool>, digit: u8, turned: bool) {
    let mut pattern = DIGITS.get(usize::from(digit)).copied().unwrap_or_default();
    if turned {
        pattern.reverse();
    }
    widths(out, pattern, false);
}

fn right_side(out: &mut Vec<bool>, digit: u8) {
    widths(
        out,
        DIGITS.get(usize::from(digit)).copied().unwrap_or_default(),
        true,
    );
}

/// Digits, with the check digit put after them if it is not there.
fn checked(text: &str, long: usize) -> Result<String, Error> {
    if let Some(n) = text.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(n));
    }
    let (digits, given) = match text.len() {
        n if n + 1 == long => (text, false),
        n if n == long => (text.get(..n - 1).unwrap_or_default(), true),
        _ => return Err(Error::BadLength),
    };
    let check = check_digit(digits).ok_or(Error::BadLength)?;
    if given && !right(text) {
        return Err(Error::BadCheckDigit(check));
    }
    Ok(format!("{digits}{check}"))
}

fn values(text: &str) -> Vec<u8> {
    text.bytes().map(|b| b - b'0').collect()
}

fn placed(text: &str, from: usize) -> impl Iterator<Item = (char, f64)> + '_ {
    let middle = move |n: usize| (from + 7 * n) as f64 + 3.5;
    text.chars().enumerate().map(move |(n, c)| (c, middle(n)))
}

/// EAN-13 of 13 digits.
fn bars_13(digits: &[u8]) -> Vec<bool> {
    let mut bars = vec![true, false, true];
    let turned = digits
        .first()
        .and_then(|d| TURNED.get(usize::from(*d)))
        .copied()
        .unwrap_or(0);
    for (n, digit) in digits.iter().enumerate().skip(1) {
        if n == 7 {
            bars.extend([false, true, false, true, false]);
        }
        if n < 7 {
            left(&mut bars, *digit, turned >> (6 - n) & 1 == 1);
        } else {
            right_side(&mut bars, *digit);
        }
    }
    bars.extend([true, false, true]);
    bars
}

pub(crate) fn ean_13(text: &str) -> Result<Linear, Error> {
    let text = checked(text, 13)?;
    let part = |from: usize, to: usize| text.get(from..to).unwrap_or_default();
    let mut digits = vec![(text.chars().next().unwrap_or('0'), -5.5)];
    digits.extend(placed(part(1, 7), 3));
    digits.extend(placed(part(7, 13), 50));
    Ok(Linear {
        bars: bars_13(&values(&text)),
        quiet: (11, 7),
        height: Some(69),
        long: vec![0..3, 45..50, 92..95],
        digits,
        text,
        ..Linear::default()
    })
}

pub(crate) fn upc_a(text: &str) -> Result<Linear, Error> {
    let text = checked(text, 12)?;
    let part = |from: usize, to: usize| text.get(from..to).unwrap_or_default();
    let mut digits = vec![(text.chars().next().unwrap_or('0'), -4.5)];
    digits.extend(placed(part(1, 6), 10));
    digits.extend(placed(part(6, 11), 50));
    digits.push((text.chars().next_back().unwrap_or('0'), 99.5));
    Ok(Linear {
        bars: bars_13(&values(&format!("0{text}"))),
        quiet: (9, 9),
        height: Some(69),
        long: vec![0..10, 45..50, 85..95],
        digits,
        text,
        ..Linear::default()
    })
}

pub(crate) fn ean_8(text: &str) -> Result<Linear, Error> {
    let text = checked(text, 8)?;
    let mut bars = vec![true, false, true];
    for (n, digit) in values(&text).into_iter().enumerate() {
        if n == 4 {
            bars.extend([false, true, false, true, false]);
        }
        if n < 4 {
            left(&mut bars, digit, false);
        } else {
            right_side(&mut bars, digit);
        }
    }
    bars.extend([true, false, true]);
    let (a, b) = text.split_at_checked(4).unwrap_or_default();
    Ok(Linear {
        bars,
        quiet: (7, 7),
        height: Some(55),
        long: vec![0..3, 31..36, 64..67],
        digits: placed(a, 3).chain(placed(b, 36)).collect(),
        text,
        ..Linear::default()
    })
}

/// The 11 digits of a UPC-A that 7 of a UPC-E stand for.
pub(crate) fn wide(short: &str) -> Option<String> {
    let part = |from: usize, to: usize| short.get(from..to);
    let (first, last) = (part(0, 1)?, part(6, 7)?);
    Some(match last {
        "0" | "1" | "2" => format!("{first}{}{last}0000{}", part(1, 3)?, part(3, 6)?),
        "3" => format!("{first}{}00000{}", part(1, 4)?, part(4, 6)?),
        "4" => format!("{first}{}00000{}", part(1, 5)?, part(5, 6)?),
        _ => format!("{first}{}0000{last}", part(1, 6)?),
    })
}

/// Puts the two or five digits of a magazine or a book beside a barcode of goods.
fn with_more(mut linear: Linear, more: &str, after: usize) -> Result<Linear, Error> {
    if let Some(n) = more.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(after + 1 + n));
    }
    let digits = values(more);
    let turned = match digits.as_slice() {
        [a, b] => [0b00, 0b01, 0b10, 0b11].get(usize::from((a * 10 + b) % 4)),
        [a, b, c, d, e] => {
            let sum = (a + c + e) * 3 + (b + d) % 10 * 9;
            FIVE.get(usize::from(sum % 10))
        }
        _ => return Err(Error::BadLength),
    };
    let turned = turned.copied().unwrap_or(0);
    let from = linear.bars.len() + MORE_APART;
    linear.bars.resize(from, false);
    linear.bars.extend([true, false, true, true]);
    for (n, digit) in digits.iter().enumerate() {
        if n > 0 {
            linear.bars.extend([false, true]);
        }
        let place = linear.bars.len() as f64 + 3.5;
        left(
            &mut linear.bars,
            *digit,
            turned >> (digits.len() - 1 - n) & 1 == 1,
        );
        linear.digits.push((char::from(b'0' + digit), place));
    }
    linear.beside = Some(from);
    linear.quiet.1 = 5;
    linear.text = format!("{}+{more}", linear.text);
    Ok(linear)
}

/// The space between a barcode of goods and the digits beside it, in modules.
const MORE_APART: usize = 9;

/// Which of five digits beside a barcode are turned round, by their check.
pub(crate) const FIVE: [u8; 10] = [
    0b11000, 0b10100, 0b10010, 0b10001, 0b01100, 0b00110, 0b00011, 0b01010, 0b01001, 0b00101,
];

/// A barcode of goods, with the digits beside it if there is a plus.
pub(crate) fn goods(
    text: &str,
    made: impl Fn(&str) -> Result<Linear, Error>,
) -> Result<Linear, Error> {
    match text.split_once('+') {
        Some((main, more)) => with_more(made(main)?, more, main.chars().count()),
        None => made(text),
    }
}

pub(crate) fn upc_e(text: &str) -> Result<Linear, Error> {
    if let Some(n) = text.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(n));
    }
    // The nought in front is often left out.
    let text = if text.len() == 6 {
        &format!("0{text}")
    } else {
        text
    };
    if !matches!(text.len(), 7 | 8) {
        return Err(Error::BadLength);
    }
    if !text.starts_with(['0', '1']) {
        return Err(Error::BadLetter(0));
    }
    let (short, given) = text.split_at_checked(7).unwrap_or_default();
    let check = wide(short)
        .and_then(|w| check_digit(&w))
        .ok_or(Error::BadLength)?;
    if given.chars().next().is_some_and(|c| c != check) {
        return Err(Error::BadCheckDigit(check));
    }
    let text = format!("{short}{check}");
    let digits = values(&text);
    // The other way round than in EAN-13, and again for those that begin with 1.
    let last = digits.last().map_or(0, |d| usize::from(*d));
    let turned = match last {
        0 => 0b111_000,
        _ => !TURNED.get(last).copied().unwrap_or(0) & 0b111_111,
    };
    let turned = if text.starts_with('1') {
        !turned
    } else {
        turned
    };
    let mut bars = vec![true, false, true];
    for (n, digit) in digits.iter().enumerate().take(7).skip(1) {
        left(&mut bars, *digit, turned >> (6 - n) & 1 == 1);
    }
    bars.extend([false, true, false, true, false, true]);
    let mut words = vec![(text.chars().next().unwrap_or('0'), -4.5)];
    words.extend(placed(text.get(1..7).unwrap_or_default(), 3));
    words.push((check, 55.5));
    Ok(Linear {
        bars,
        quiet: (9, 7),
        height: Some(69),
        long: vec![0..3, 45..51],
        digits: words,
        text,
        ..Linear::default()
    })
}

/// ISO/IEC 16390, table 1: which of the five elements of a digit are wide.
pub(crate) const TWO_OF_FIVE: [u8; 10] = [
    0b00110, 0b10001, 0b01001, 0b11000, 0b00101, 0b10100, 0b01100, 0b00011, 0b10010, 0b01010,
];

/// Interleaved 2 of 5.
pub(crate) fn itf(text: &str) -> Result<Linear, Error> {
    if let Some(n) = text.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(n));
    }
    if !text.len().is_multiple_of(2) {
        return Err(Error::BadLength);
    }
    let mut bars = vec![true, false, true, false];
    for [a, b] in values(text).as_chunks::<2>().0 {
        let wide = |digit: u8| TWO_OF_FIVE.get(usize::from(digit)).copied().unwrap_or(0);
        let (dark, light) = (wide(*a), wide(*b));
        for n in (0..5).rev() {
            let width = |of: u8| if of >> n & 1 == 1 { 3 } else { 1 };
            widths(&mut bars, [width(dark), width(light)], true);
        }
    }
    widths(&mut bars, [3, 1, 1], true);
    Ok(Linear {
        bars,
        quiet: (10, 10),
        text: text.to_owned(),
        ..Linear::default()
    })
}

pub(crate) fn itf_14(text: &str) -> Result<Linear, Error> {
    Ok(Linear {
        frame: 5,
        ..itf(&checked(text, 14)?)?
    })
}

/// ISO/IEC 16388: the letters, and which of their nine elements are wide.
pub(crate) const LETTERS_39: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%";
pub(crate) const CODE_39: [u16; 44] = [
    0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064, 0x109, 0x049, 0x148,
    0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C, 0x103, 0x043, 0x142, 0x013, 0x112, 0x052,
    0x007, 0x106, 0x046, 0x016, 0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, 0x085, 0x184, 0x0C4,
    0x0A8, 0x0A2, 0x08A, 0x02A, 0x094,
];

pub(crate) fn code_39(text: &str) -> Result<Linear, Error> {
    let mut bars = Vec::new();
    let mut one = |n: usize| {
        let wide = CODE_39.get(n).copied().unwrap_or(0);
        widths(
            &mut bars,
            (0..9).rev().map(|n| if wide >> n & 1 == 1 { 3 } else { 1 }),
            true,
        );
        bars.push(false);
    };
    one(43);
    for (n, letter) in text.chars().enumerate() {
        let place = LETTERS_39.iter().position(|b| char::from(*b) == letter);
        one(place.ok_or(Error::BadLetter(n))?);
    }
    one(43);
    bars.pop();
    Ok(Linear {
        bars,
        quiet: (10, 10),
        text: text.to_owned(),
        ..Linear::default()
    })
}

/// The letters of Code 93, and their widths as nine modules. Behind the letters of Code 39 four that make others, and the mark at both ends.
pub(crate) const CODE_93: [u16; 48] = [
    0x114, 0x148, 0x144, 0x142, 0x128, 0x124, 0x122, 0x150, 0x112, 0x10A, 0x1A8, 0x1A4, 0x1A2,
    0x194, 0x192, 0x18A, 0x168, 0x164, 0x162, 0x134, 0x11A, 0x158, 0x14C, 0x146, 0x12C, 0x116,
    0x1B4, 0x1B2, 0x1AC, 0x1A6, 0x196, 0x19A, 0x16C, 0x166, 0x136, 0x13A, 0x12E, 0x1D4, 0x1D2,
    0x1CA, 0x16E, 0x176, 0x1AE, 0x126, 0x1DA, 0x1D6, 0x132, 0x15E,
];

/// The four signs before a letter that make another: ($) (%) (/) (+).
const DOLLAR: u8 = 43;
const PERCENT: u8 = 44;
const SLASH: u8 = 45;
const PLUS: u8 = 46;

/// Any ASCII letter in Code 93: one character or two.
fn in_93(letter: u8) -> (Option<u8>, u8) {
    let place = |b: u8| LETTERS_39.iter().position(|l| *l == b).unwrap_or(0) as u8;
    let with = |sign: u8, first: u8, at: u8| (Some(sign), place(first + letter - at));
    match letter {
        _ if LETTERS_39.contains(&letter) => (None, place(letter)),
        0 => (Some(PERCENT), place(b'U')),
        1..27 => with(DOLLAR, b'A', 1),
        27..=31 => with(PERCENT, b'A', 27),
        b'!'..=b',' => with(SLASH, b'A', b'!'),
        b':' => (Some(SLASH), place(b'Z')),
        b';'..=b'?' => with(PERCENT, b'F', b';'),
        b'@' => (Some(PERCENT), place(b'V')),
        b'['..=b'_' => with(PERCENT, b'K', b'['),
        b'`' => (Some(PERCENT), place(b'W')),
        b'a'..=b'z' => with(PLUS, b'A', b'a'),
        _ => with(PERCENT, b'P', b'{'),
    }
}

/// The two characters that check the others: weights from the end, up to 20 and up to 15.
pub(crate) fn checks_93(values: &[u8]) -> (u8, u8) {
    let sum = |values: &mut dyn Iterator<Item = &u8>, most: usize| {
        let all = values
            .enumerate()
            .map(|(n, v)| (n % most + 1) * usize::from(*v));
        (all.sum::<usize>() % 47) as u8
    };
    let first = sum(&mut values.iter().rev(), 20);
    let second = sum(&mut std::iter::once(&first).chain(values.iter().rev()), 15);
    (first, second)
}

/// What values say; none if a sign stands before a letter it does not go with.
#[cfg(feature = "scan")]
pub(crate) fn said_93(values: &[u8]) -> Option<String> {
    let mut out = String::new();
    let mut rest = values.iter();
    while let Some(value) = rest.next() {
        let letter = if *value < DOLLAR {
            *LETTERS_39.get(usize::from(*value))?
        } else {
            let second = *rest.next()?;
            // Few letters are said with two: what is written so is looked up.
            (0..128).find(|letter| in_93(*letter) == (Some(*value), second))?
        };
        out.push(char::from(letter));
    }
    Some(out)
}

pub(crate) fn code_93(text: &str) -> Result<Linear, Error> {
    if let Some(n) = text.chars().position(|c| !c.is_ascii()) {
        return Err(Error::BadLetter(n));
    }
    let mut values: Vec<u8> = Vec::new();
    for letter in text.bytes() {
        let (sign, letter) = in_93(letter);
        values.extend(sign);
        values.push(letter);
    }
    let (first, second) = checks_93(&values);
    values.extend([first, second]);
    let mut bars = Vec::new();
    for value in std::iter::once(47).chain(values).chain([47]) {
        let modules = CODE_93.get(usize::from(value)).copied().unwrap_or(0);
        bars.extend((0..9).rev().map(|n| modules >> n & 1 == 1));
    }
    bars.push(true);
    Ok(Linear {
        bars,
        quiet: (10, 10),
        text: text.to_owned(),
        ..Linear::default()
    })
}

/// Codabar: its letters, and which of their seven elements are wide. The last four begin and end it.
pub(crate) const LETTERS_CODABAR: &[u8] = b"0123456789-$:/.+ABCD";
pub(crate) const CODABAR: [u8; 20] = [
    0x03, 0x06, 0x09, 0x60, 0x12, 0x42, 0x21, 0x24, 0x30, 0x48, 0x0C, 0x18, 0x45, 0x51, 0x54, 0x15,
    0x1A, 0x29, 0x0B, 0x0E,
];

pub(crate) fn codabar(text: &str) -> Result<Linear, Error> {
    let ends = |b: Option<u8>| b.is_some_and(|b| (b'A'..=b'D').contains(&b));
    let (first, last) = (text.bytes().next(), text.bytes().next_back());
    // Both ends are said, or neither.
    let text = if text.len() > 1 && ends(first) && ends(last) {
        text.to_owned()
    } else {
        format!("A{text}A")
    };
    let added = usize::from(
        !text.starts_with(|c| first.is_some_and(|f| char::from(f) == c))
            || !(ends(first) && ends(last)),
    );
    let long = text.chars().count();
    if long < 3 {
        return Err(Error::Empty);
    }
    let mut bars = Vec::new();
    for (n, letter) in text.chars().enumerate() {
        let place = LETTERS_CODABAR
            .iter()
            .position(|b| char::from(*b) == letter);
        let place = place.filter(|p| (*p < 16) != (n == 0 || n + 1 == long));
        let place = place.ok_or(Error::BadLetter(n.saturating_sub(added)))?;
        let wide = CODABAR.get(place).copied().unwrap_or(0);
        let one = (0..7).rev().map(|n| if wide >> n & 1 == 1 { 3 } else { 1 });
        widths(&mut bars, one, true);
        bars.push(false);
    }
    bars.pop();
    Ok(Linear {
        bars,
        quiet: (10, 10),
        text,
        ..Linear::default()
    })
}

/// MSI, with one check digit as credit cards have it.
pub(crate) fn msi(text: &str) -> Result<Linear, Error> {
    if let Some(n) = text.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(n));
    }
    let mut digits = values(text);
    let twice = |(n, d): (usize, &u8)| {
        let d = u32::from(*d) * if n % 2 == 0 { 2 } else { 1 };
        d / 10 + d % 10
    };
    let sum: u32 = digits.iter().rev().enumerate().map(twice).sum();
    let check = ((10 - sum % 10) % 10) as u8;
    digits.push(check);
    let mut bars = vec![true, true, false];
    for digit in digits {
        for n in (0..4).rev() {
            bars.extend([true, digit >> n & 1 == 1, false]);
        }
    }
    bars.extend([true, false, false, true]);
    Ok(Linear {
        bars,
        quiet: (12, 12),
        text: format!("{text}{check}"),
        ..Linear::default()
    })
}

/// Pharmacode: a number from 3 to 131070, for packages of medicines.
pub(crate) fn pharmacode(text: &str) -> Result<Linear, Error> {
    if let Some(n) = text.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(n));
    }
    let mut number: u32 = text.parse().map_err(|_| Error::TooLong)?;
    if number > 131_070 {
        return Err(Error::TooLong);
    }
    if number < 3 {
        return Err(Error::BadLength);
    }
    let mut bars = Vec::new();
    while number > 0 {
        let wide = number.is_multiple_of(2);
        bars.extend(std::iter::repeat_n(true, if wide { 3 } else { 1 }));
        bars.extend([false, false]);
        number = (number - if wide { 2 } else { 1 }) / 2;
    }
    bars.truncate(bars.len() - 2);
    bars.reverse();
    Ok(Linear {
        bars,
        quiet: (12, 12),
        height: Some(16),
        text: text.to_owned(),
        ..Linear::default()
    })
}
