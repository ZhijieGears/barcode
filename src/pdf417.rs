//! PDF417, ISO/IEC 15438: for papers, since scanners for bars read it, too.

use crate::error::Error;
use crate::pdf417_bars::BARS;
use crate::shapes::Rows;

/// Values a codeword has, and codewords a symbol has at most.
const VALUES: u32 = 929;
const MOST: usize = 928;

/// Says that text, bytes, digits, so many bytes that six are taken together, or another set of letters follow.
const TEXT: u16 = 900;
const BYTES: u16 = 901;
const DIGITS: u16 = 902;
const SIXES: u16 = 924;
const LETTERS: u16 = 927;

/// The sets of text: capital letters, small ones, digits, signs. A letter that no set has cannot stand in text.
const SETS: [&[u8]; 4] = [
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZ ",
    b"abcdefghijklmnopqrstuvwxyz ",
    b"0123456789&\r\t,:#-.$/+%*=^\0 ",
    b";<>@[\\]_`~!\r\t,:\n-.$/\"|*()?{}'",
];

fn place(set: usize, letter: u8) -> Option<u16> {
    // The place of 25 in the third is not a letter.
    let place = SETS
        .get(set)?
        .iter()
        .position(|l| *l == letter && letter != 0)?;
    Some(place as u16)
}

/// What goes from one set to another for good.
fn change(from: usize, to: usize) -> &'static [u16] {
    match (from, to) {
        (0, 1) | (2, 1) => &[27],
        (0, 2) | (1, 2) | (2, 0) => &[28],
        (1, 0) => &[28, 28],
        (0 | 1, 3) => &[28, 25],
        (2, 3) => &[25],
        (3, 0) => &[29],
        (3, 1) => &[29, 27],
        (3, 2) => &[29, 28],
        _ => &[],
    }
}

/// Text in the fewest values, two of which make a codeword.
fn text(out: &mut Vec<u16>, letters: &[u8]) {
    const NONE: u32 = u32::MAX / 2;
    // By letter and set in force after it: the cost so far, the set before, and what was written.
    type Step = (u32, usize, Vec<u16>);
    let mut all: Vec<[Step; 4]> = Vec::with_capacity(letters.len());
    let mut costs = [0, NONE, NONE, NONE];
    for letter in letters {
        let mut now: [Step; 4] = std::array::from_fn(|_| (NONE, 0, Vec::new()));
        for (before, cost) in costs.iter().enumerate().filter(|(_, c)| **c < NONE) {
            let mut put = |after: usize, said: Vec<u16>| {
                let cost = cost + said.len() as u32;
                if let Some(best) = now.get_mut(after).filter(|b| cost < b.0) {
                    *best = (cost, before, said);
                }
            };
            for set in 0..4 {
                let Some(value) = place(set, *letter) else {
                    continue;
                };
                let mut said = change(before, set).to_vec();
                said.push(value);
                put(set, said);
                // For one letter only: a capital one among small ones, a sign.
                if (before, set) == (1, 0) {
                    put(before, vec![27, value]);
                }
                if before != 3 && set == 3 {
                    put(before, vec![29, value]);
                }
            }
        }
        costs = std::array::from_fn(|n| now.get(n).map_or(NONE, |s| s.0));
        all.push(now);
    }
    let mut set = (0..4).min_by_key(|n| costs.get(*n)).unwrap_or(0);
    let mut parts = Vec::with_capacity(all.len());
    for step in all.iter().rev() {
        if let Some((_, before, said)) = step.get(set) {
            parts.push(said);
            set = *before;
        }
    }
    let values: Vec<u16> = parts.into_iter().rev().flatten().copied().collect();
    out.extend(values.chunks(2).map(|two| match two {
        [a, b] => a * 30 + b,
        [a] => a * 30 + 29,
        _ => 0,
    }));
}

fn bytes(out: &mut Vec<u16>, all: &[u8]) {
    let (sixes, rest) = all.as_chunks::<6>();
    out.push(if rest.is_empty() { SIXES } else { BYTES });
    for six in sixes {
        let mut value = six.iter().fold(0_u64, |v, b| v << 8 | u64::from(*b));
        let mut five = [0; 5];
        for word in five.iter_mut().rev() {
            *word = (value % 900) as u16;
            value /= 900;
        }
        out.extend(five);
    }
    out.extend(rest.iter().map(|b| u16::from(*b)));
}

fn numbers(out: &mut Vec<u16>, digits: &[u8]) {
    out.push(DIGITS);
    for part in digits.chunks(44) {
        // A one in front, so that noughts are not lost; then divided by 900 again and again.
        let mut number: Vec<u32> = vec![1];
        number.extend(part.iter().map(|d| u32::from(d - b'0')));
        let mut words = Vec::new();
        while !number.is_empty() {
            let mut rest = 0;
            for digit in &mut number {
                rest = rest * 10 + *digit;
                *digit = rest / 900;
                rest %= 900;
            }
            words.push(rest as u16);
            let first = number.iter().position(|d| *d != 0).unwrap_or(number.len());
            number.drain(..first);
        }
        out.extend(words.iter().rev());
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Text,
    Bytes,
    Digits,
}

/// Which parts are best said as digits, as text and as bytes.
fn divide(data: &[u8]) -> Vec<(Mode, usize)> {
    let is_text = |b: &u8| (0..4).any(|set| place(set, *b).is_some());
    let mut parts: Vec<(Mode, usize)> = Vec::new();
    let mut put = |mode: Mode, long: usize| match parts.last_mut() {
        Some(last) if last.0 == mode => last.1 += long,
        _ => parts.push((mode, long)),
    };
    let mut rest = data;
    while let Some(first) = rest.first() {
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        let (mode, long) = if digits >= 13 {
            (Mode::Digits, digits)
        } else if is_text(first) {
            // As far as neither bytes nor many digits come.
            let (mut long, mut digits) = (0, 0);
            for b in rest.iter().take_while(|b| is_text(b)) {
                digits = if b.is_ascii_digit() { digits + 1 } else { 0 };
                long += 1;
                if digits == 13 {
                    long -= 13;
                    break;
                }
            }
            let ends = long == rest.len() || long == data.len();
            // A few letters among bytes are bytes, too.
            (
                if long < 5 && !ends {
                    Mode::Bytes
                } else {
                    Mode::Text
                },
                long,
            )
        } else {
            (Mode::Bytes, rest.iter().take_while(|b| !is_text(b)).count())
        };
        put(mode, long.max(1));
        rest = rest.get(long.max(1)..).unwrap_or_default();
    }
    parts
}

fn words(data: &[u8], other: bool) -> Vec<u16> {
    let mut out = Vec::new();
    if other {
        // What follows is UTF-8.
        out.extend([LETTERS, 26]);
    }
    let mut at = 0;
    // It begins with text.
    let mut before = Mode::Text;
    for (mode, long) in divide(data) {
        let part = data.get(at..at + long).unwrap_or_default();
        at += long;
        match mode {
            Mode::Text => {
                if before != Mode::Text {
                    out.push(TEXT);
                }
                text(&mut out, part);
            }
            Mode::Bytes => bytes(&mut out, part),
            Mode::Digits => numbers(&mut out, part),
        }
        before = mode;
    }
    out
}

/// The codewords that correct the others: as Reed and Solomon, with the 929 numbers that a prime has.
fn correction(data: &[u16], count: usize) -> Vec<u16> {
    let mut by = vec![1_u32];
    let mut root = 1;
    for _ in 0..count {
        root = root * 3 % VALUES;
        let mut next = by.clone();
        next.push(0);
        for (next, b) in next.iter_mut().skip(1).zip(&by) {
            *next = (*next + VALUES * VALUES - b * root) % VALUES;
        }
        by = next;
    }
    let mut rest = vec![0_u32; count];
    for word in data {
        let first = (u32::from(*word) + rest.first().copied().unwrap_or(0)) % VALUES;
        rest.rotate_left(1);
        if let Some(last) = rest.last_mut() {
            *last = 0;
        }
        for (rest, b) in rest.iter_mut().zip(by.iter().skip(1)) {
            *rest = (*rest + VALUES * VALUES - first * b) % VALUES;
        }
    }
    rest.iter()
        .map(|r| ((VALUES - r) % VALUES) as u16)
        .collect()
}

/// How wide its rows are beside the data, in modules: the marks at both ends, and what says which row it is.
const BESIDE: usize = 69;

/// Encodes bytes, `other` if they are UTF-8 with more than ASCII. The level is 0 to 3: 1 is what the standard recommends for so much data, each further corrects twice as much.
pub(crate) fn encode(
    data: &[u8],
    other: bool,
    level: usize,
    columns: Option<usize>,
) -> Result<Rows, Error> {
    if columns.is_some_and(|c| !(1..=30).contains(&c)) {
        return Err(Error::BadSize);
    }
    // More than any symbol holds.
    if data.len() > 2710 {
        return Err(Error::TooLong);
    }
    let words = words(data, other);
    let need = words.len() + 1;
    let usual = match need {
        0..41 => 2,
        41..161 => 3,
        161..321 => 4,
        _ => 5,
    };
    // Near the most it holds there is room for less only.
    let mut strength = usual + level - 1;
    while level < 2 && strength > 0 && need + (2 << strength) > MOST {
        strength -= 1;
    }
    let checks = 2 << strength;
    if need + checks > MOST {
        return Err(Error::TooLong);
    }
    let rows_of = |columns: usize| (need + checks).div_ceil(columns).max(3);
    let fits = |c: &usize| rows_of(*c) <= 90 && rows_of(*c) * c <= MOST;
    let columns = match columns {
        Some(columns) => Some(columns).filter(fits),
        None => (1..=30).filter(fits).min_by_key(|c| {
            // About three times as wide as high.
            (c * 17 + BESIDE).abs_diff(rows_of(*c) * 9)
        }),
    };
    let columns = columns.ok_or(Error::TooLong)?;
    let rows = rows_of(columns);
    let most = rows * columns - checks;
    let mut all = vec![most as u16];
    all.extend(words);
    all.resize(most, TEXT);
    all.extend(correction(&all, checks));

    let mut out = Rows::new(columns * 17 + BESIDE, (2.0, 2.0));
    let ends = [(rows - 1) / 3, strength * 3 + (rows - 1) % 3, columns - 1];
    for (n, words) in all.chunks(columns).enumerate() {
        let set = BARS.get(n % 3);
        let mut row: Vec<bool> = Vec::with_capacity(out.columns);
        let bars = |row: &mut Vec<bool>, value: usize| {
            let between = set.and_then(|s| s.get(value)).copied().unwrap_or(0);
            row.push(true);
            row.extend((0..15).rev().map(|n| between >> n & 1 == 1));
            row.push(false);
        };
        let end = |at: usize| n / 3 * 30 + ends.get(at % 3).copied().unwrap_or(0);
        let mark = |row: &mut Vec<bool>, mark: u32, long: u32| {
            row.extend((0..long).rev().map(|n| mark >> n & 1 == 1));
        };
        mark(&mut row, 0b1_1111_1110_1010_1000, 17);
        bars(&mut row, end(n));
        words.iter().for_each(|w| bars(&mut row, usize::from(*w)));
        bars(&mut row, end(n + 2));
        mark(&mut row, 0b11_1111_1010_0010_1001, 18);
        out.add(&row, 3.0);
    }
    Ok(out)
}
