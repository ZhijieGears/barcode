//! Aztec, ISO/IEC 24778: for tickets, since it needs no space around it.

use crate::correct::Field;
use crate::error::Error;

/// Bits, the first highest.
#[derive(Clone, Debug, Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, value: usize, bits: u32) {
        self.0.extend((0..bits).rev().map(|n| value >> n & 1 == 1));
    }
}

/// The sets of letters: capital, small, others, signs, digits.
const CAPITAL: usize = 0;
const SMALL: usize = 1;
const OTHER: usize = 2;
const SIGNS: usize = 3;
const DIGIT: usize = 4;

/// Each set's letters from its first value on; an empty place is something else.
const SETS: [(usize, &[u8]); 5] = [
    (1, b" ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
    (1, b" abcdefghijklmnopqrstuvwxyz"),
    (
        1,
        b" \x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B\x0C\x0D\x1B\x1C\x1D\x1E\x1F@\\^_`|~\x7F",
    ),
    (6, b"!\"#$%&'()*+,-./:;<=>?[]{}"),
    (1, b" 0123456789,."),
];

/// Signs of two letters, from the value 2 on; 1 is the return alone.
const PAIRS: [&[u8; 2]; 4] = [b"\r\n", b". ", b", ", b": "];

fn place(set: usize, letter: u8) -> Option<usize> {
    if set == SIGNS && letter == b'\r' {
        return Some(1);
    }
    let (first, letters) = SETS.get(set)?;
    Some(first + letters.iter().position(|l| *l == letter)?)
}

/// How many bits a value has in this set.
const fn bits(set: usize) -> u32 {
    if set == DIGIT { 4 } else { 5 }
}

/// The value in one set that goes to another for good, if there is one.
const fn direct(from: usize, to: usize) -> Option<usize> {
    match (from, to) {
        (CAPITAL | OTHER, SMALL) => Some(28),
        (CAPITAL | SMALL, OTHER) | (OTHER, CAPITAL) => Some(29),
        (CAPITAL | SMALL, DIGIT) | (OTHER, SIGNS) => Some(30),
        (SIGNS, CAPITAL) => Some(31),
        (DIGIT, CAPITAL) => Some(14),
        _ => None,
    }
}

/// The sets to go through from one to another, the last included.
fn way(from: usize, to: usize) -> &'static [usize] {
    match (from, to) {
        (CAPITAL, SMALL) | (OTHER, SMALL) => &[SMALL],
        (CAPITAL | SMALL, OTHER) => &[OTHER],
        (CAPITAL | SMALL, DIGIT) => &[DIGIT],
        (CAPITAL | SMALL, SIGNS) => &[OTHER, SIGNS],
        (SMALL, CAPITAL) => &[DIGIT, CAPITAL],
        (OTHER | SIGNS | DIGIT, CAPITAL) => &[CAPITAL],
        (OTHER, SIGNS) => &[SIGNS],
        (OTHER | SIGNS, DIGIT) => &[CAPITAL, DIGIT],
        (SIGNS | DIGIT, SMALL) => &[CAPITAL, SMALL],
        (SIGNS | DIGIT, OTHER) => &[CAPITAL, OTHER],
        (DIGIT, SIGNS) => &[CAPITAL, OTHER, SIGNS],
        _ => &[],
    }
}

fn change(from: usize, to: usize) -> Vec<(usize, u32)> {
    let mut now = from;
    let mut out = Vec::new();
    for next in way(from, to) {
        out.push((direct(now, *next).unwrap_or(0), bits(now)));
        now = *next;
    }
    out
}

/// How a letter, or two of them, or some bytes came to be written.
#[derive(Clone, Debug)]
enum Said {
    Values(Vec<(usize, u32)>),
    /// Bytes from here on, after these values.
    Bytes(Vec<(usize, u32)>),
    /// One byte more.
    More,
}

/// What it costs to be somewhere, and how one came there.
#[derive(Clone, Debug)]
struct Step {
    cost: u32,
    /// How many letters back, and in which state one was there.
    back: usize,
    state: usize,
    /// Of the bytes that are written now, how many there are.
    count: usize,
    said: Said,
}

/// Bytes that are written together at most.
const TOGETHER: usize = 2078;

/// Letters in the fewest bits.
fn say(out: &mut Bits, data: &[u8]) {
    // Five states between letters, one for each set; within bytes three for up to 31 of them, by the set they return to, and three for more, whose count takes longer to write.
    const BYTES: usize = 5;
    const MANY: usize = 8;
    const STATES: usize = 11;
    let empty = || -> [Option<Step>; STATES] { std::array::from_fn(|_| None) };
    let mut all: Vec<[Option<Step>; STATES]> = vec![empty()];
    if let Some(first) = all.first_mut() {
        first[CAPITAL] = Some(Step {
            cost: 0,
            back: 0,
            state: CAPITAL,
            count: 0,
            said: Said::Values(Vec::new()),
        });
    }
    let changes: Vec<Vec<Vec<(usize, u32)>>> = (0..5)
        .map(|a| (0..5).map(|b| change(a, b)).collect())
        .collect();
    let to = |a: usize, b: usize| -> &[(usize, u32)] {
        changes
            .get(a)
            .and_then(|c| c.get(b))
            .map_or(&[], Vec::as_slice)
    };
    let long = |values: &[(usize, u32)]| values.iter().map(|v| v.1).sum::<u32>();
    for (n, letter) in data.iter().enumerate() {
        let mut now = empty();
        let put = |to: &mut [Option<Step>; STATES], state: usize, step: Step| {
            if let Some(best) = to.get_mut(state)
                && best.as_ref().is_none_or(|b| step.cost < b.cost)
            {
                *best = Some(step);
            }
        };
        // With one letter from here, or with two that make one sign.
        let two = n
            .checked_sub(1)
            .and_then(|before| data.get(before..=n))
            .and_then(|two| PAIRS.iter().position(|p| p.as_slice() == two))
            .map(|pair| pair + 2);
        for (back, sign) in [(1, None), (2, two)] {
            if back == 2 && sign.is_none() {
                continue;
            }
            let Some(before) = all.get(n + 1 - back) else {
                continue;
            };
            for (state, step) in before.iter().enumerate() {
                let Some(step) = step else {
                    continue;
                };
                let set = if state >= BYTES {
                    (state - BYTES) % 3
                } else {
                    state
                };
                for next in 0..5 {
                    let value = match sign {
                        Some(sign) if next == SIGNS => Some(sign),
                        Some(_) => None,
                        None => place(next, *letter),
                    };
                    let Some(value) = value else {
                        continue;
                    };
                    let mut said = to(set, next).to_vec();
                    said.push((value, bits(next)));
                    let one = |cost: u32, said: Vec<(usize, u32)>| Step {
                        cost: step.cost + cost,
                        back,
                        state,
                        count: 0,
                        said: Said::Values(said),
                    };
                    put(&mut now, next, one(long(&said), said));
                    // Only for this one: a sign, or a capital letter among small ones or digits.
                    if next == SIGNS && set != SIGNS {
                        let said = vec![(0, bits(set)), (value, 5)];
                        put(&mut now, set, one(long(&said), said));
                    }
                    if next == CAPITAL && matches!(set, SMALL | DIGIT) {
                        let said =
                            vec![(if set == SMALL { 28 } else { 15 }, bits(set)), (value, 5)];
                        put(&mut now, set, one(long(&said), said));
                    }
                }
                if back == 2 {
                    continue;
                }
                let most = if state >= MANY { TOGETHER } else { 31 };
                if state >= BYTES && step.count < most {
                    let more = Step {
                        cost: step.cost + 8,
                        back: 1,
                        state,
                        count: step.count + 1,
                        said: Said::More,
                    };
                    put(&mut now, state, more);
                }
                // Bytes can begin in the first three sets.
                for next in 0..3 {
                    for (first, counted) in [(BYTES, 10), (MANY, 21)] {
                        let said = to(set, next).to_vec();
                        let begin = Step {
                            cost: step.cost + long(&said) + counted + 8,
                            back: 1,
                            state,
                            count: 1,
                            said: Said::Bytes(said),
                        };
                        put(&mut now, first + next, begin);
                    }
                }
            }
        }
        all.push(now);
    }
    let mut at = data.len();
    let last = all.last().and_then(|steps| {
        let there = |n: &usize| steps.get(*n).and_then(Option::as_ref).map(|s| s.cost);
        (0..STATES).filter(|n| there(n).is_some()).min_by_key(there)
    });
    let mut state = last.unwrap_or(CAPITAL);
    let mut path: Vec<(usize, &Step)> = Vec::new();
    while at > 0 {
        let Some(step) = all
            .get(at)
            .and_then(|s| s.get(state))
            .and_then(Option::as_ref)
        else {
            break;
        };
        path.push((at, step));
        at -= step.back;
        state = step.state;
    }
    let mut path = path.into_iter().rev().peekable();
    while let Some((at, step)) = path.next() {
        match &step.said {
            Said::Values(values) => values.iter().for_each(|(v, long)| out.put(*v, *long)),
            Said::More => {}
            Said::Bytes(values) => {
                values.iter().for_each(|(v, long)| out.put(*v, *long));
                let mut count = 1;
                while path
                    .next_if(|(_, s)| matches!(s.said, Said::More))
                    .is_some()
                {
                    count += 1;
                }
                out.put(31, 5);
                if count < 32 {
                    out.put(count, 5);
                } else {
                    out.put(0, 5);
                    out.put(count - 31, 11);
                }
                let part = data.get(at - 1..at - 1 + count).unwrap_or_default();
                part.iter().for_each(|b| out.put(usize::from(*b), 8));
            }
        }
    }
}

/// Fills up to words of so many bits: none is all noughts or all ones, so that there is always an edge.
fn stuffed(bits: &[bool], word: usize) -> Vec<u16> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bits.len() {
        // What is missing at the end is ones.
        let one = |n: usize| bits.get(at + n).copied().unwrap_or(true);
        let first = (0..word - 1).fold(0_u16, |v, n| v << 1 | u16::from(one(n)));
        let most = (1 << (word - 1)) - 1;
        if first == 0 || first == most {
            out.push(first << 1 | u16::from(first == 0));
            at += word - 1;
        } else {
            out.push(first << 1 | u16::from(one(word - 1)));
            at += word;
        }
    }
    out
}

fn field(word: usize) -> Field {
    let polynomial = match word {
        4 => 0x13,
        6 => 0x43,
        8 => 0x12D,
        10 => 0x409,
        _ => 0x1069,
    };
    Field::new(word as u32, polynomial, 1)
}

pub(crate) const fn bits_of(small: bool, layers: usize) -> usize {
    (if small { 88 } else { 112 } + 16 * layers) * layers
}

pub(crate) const fn word_of(layers: usize) -> usize {
    match layers {
        0..=2 => 6,
        3..=8 => 8,
        9..=22 => 10,
        _ => 12,
    }
}

/// How many modules a side has without the lines of the large form, and with them.
const fn base(small: bool, layers: usize) -> usize {
    if small {
        11 + 4 * layers
    } else {
        14 + 4 * layers
    }
}

pub(crate) const fn side(small: bool, layers: usize) -> usize {
    let base = base(small, layers);
    if small {
        base
    } else {
        base + 1 + 2 * ((base / 2 - 1) / 15)
    }
}

/// Encodes bytes, `other` if they are UTF-8 with more than ASCII. `percent` of all words correct the others.
pub(crate) fn encode(
    data: &[u8],
    other: bool,
    percent: usize,
    rows: Option<usize>,
) -> Result<(usize, Vec<bool>), Error> {
    // More than any symbol holds.
    if data.len() > 3832 {
        return Err(Error::TooLong);
    }
    let mut bits = Bits::default();
    if other {
        // A sign that is none, and the number 26 in two digits: what follows is UTF-8.
        for (value, long) in [(0, 5), (0, 5), (2, 3), (4, 4), (8, 4)] {
            bits.put(value, long);
        }
    }
    say(&mut bits, data);
    let wanted = |size: &(bool, usize)| rows.is_none_or(|r| r == side(size.0, size.1));
    // The small form with up to four layers around the middle, then the large one.
    let sizes = (1..=4)
        .map(|l| (true, l))
        .chain((4..=32).map(|l| (false, l)));
    let mut sizes = sizes.filter(wanted).peekable();
    if sizes.peek().is_none() {
        return Err(Error::BadSize);
    }
    let fits = |(small, layers): (bool, usize)| {
        let all = bits_of(small, layers);
        let word = word_of(layers);
        let words = all / word;
        let said = stuffed(&bits.0, word);
        let checks = (words * percent).div_ceil(100) + 3;
        let good = said.len() + checks <= words && (!small || said.len() <= 64);
        good.then_some((small, layers, all, word, words, said))
    };
    let (small, layers, all, word, words, mut said) = sizes.find_map(fits).ok_or(Error::TooLong)?;
    let count = said.len();
    let numbers = field(word);
    said.extend(numbers.correction(said.clone(), &numbers.by(words - count)));
    let mut message = Bits(vec![false; all % word]);
    said.iter()
        .for_each(|w| message.put(usize::from(*w), word as u32));

    // How many layers there are and how many words are data, corrected, around the middle.
    let mut sign = Bits::default();
    if small {
        sign.put(layers - 1, 2);
        sign.put(count - 1, 6);
    } else {
        sign.put(layers - 1, 5);
        sign.put(count - 1, 11);
    }
    let fours: Vec<u16> = sign
        .0
        .chunks(4)
        .map(|four| four.iter().fold(0, |v, b| v << 1 | u16::from(*b)))
        .collect();
    let numbers = field(4);
    let checks = numbers.correction(fours, &numbers.by(if small { 5 } else { 6 }));
    checks.iter().for_each(|w| sign.put(usize::from(*w), 4));

    let side = side(small, layers);
    let mut dark = vec![false; side * side];
    let mut put = |x: usize, y: usize, is: bool| {
        if let Some(dot) = dark.get_mut(y * side + x) {
            *dot = is;
        }
    };
    for (at, _) in places(small, layers)
        .iter()
        .zip(&message.0)
        .filter(|(_, bit)| **bit)
    {
        put(at % side, at / side, true);
    }
    let middle = side / 2;
    if !small {
        for far in (0..=middle).step_by(16) {
            for n in (0..side).filter(|n| n.abs_diff(middle).is_multiple_of(2)) {
                for line in [middle - far, middle + far] {
                    put(line, n, true);
                    put(n, line, true);
                }
            }
        }
    }
    // The rings in the middle, and the marks at three of their corners.
    let rings: usize = if small { 5 } else { 7 };
    for y in 0..=2 * rings {
        for x in 0..=2 * rings {
            let ring = x.abs_diff(rings).max(y.abs_diff(rings));
            if ring < rings {
                put(
                    middle - rings + x,
                    middle - rings + y,
                    ring.is_multiple_of(2),
                );
            }
        }
    }
    let (low, high) = (middle - rings, middle + rings);
    for (x, y) in [
        (low, low),
        (low + 1, low),
        (low, low + 1),
        (high, low),
        (high, low + 1),
        (high, high - 1),
    ] {
        put(x, y, true);
    }
    // Clockwise from above; the large form leaves out the middle of each side.
    let long = if small { 7 } else { 10 };
    for (n, _) in sign.0.iter().enumerate().filter(|(_, bit)| **bit) {
        let (edge, at) = (n / long, n % long);
        let skip = usize::from(!small && at >= 5);
        let (from, back) = (low + 2 + at + skip, high - 2 - at - skip);
        match edge {
            0 => put(from, low, true),
            1 => put(high, from, true),
            2 => put(back, high, true),
            _ => put(low, back, true),
        }
    }
    Ok((side, dark))
}

/// Where each bit of the message stands: row by row, the first at 0.
pub(crate) fn places(small: bool, layers: usize) -> Vec<usize> {
    let (base, side) = (base(small, layers), side(small, layers));
    // Where each of the modules stands that are no line.
    let places: Vec<usize> = if small {
        (0..base).collect()
    } else {
        let (old, new) = (base / 2, side / 2);
        // Beside the line in the middle, and every 16th from it.
        let at = |n: usize| {
            if n < old {
                let from = old - n - 1;
                new - from - from / 15 - 1
            } else {
                let from = n - old;
                new + from + from / 15 + 1
            }
        };
        (0..base).map(at).collect()
    };
    let mut all = Vec::with_capacity(bits_of(small, layers));
    for layer in 0..layers {
        // From the outermost inwards: down on the left, along below, up on the right, back above.
        let long = base - 4 * layer - 2;
        let (low, high) = (layer * 2, base - 1 - layer * 2);
        for edge in 0..4 {
            for n in 0..long {
                for deep in 0..2 {
                    let (x, y) = match edge {
                        0 => (low + deep, low + n),
                        1 => (low + n, high - deep),
                        2 => (high - deep, high - n),
                        _ => (high - n, low + deep),
                    };
                    let at = |n: usize| places.get(n).copied().unwrap_or(0);
                    all.push(at(y) * side + at(x));
                }
            }
        }
    }
    all
}
