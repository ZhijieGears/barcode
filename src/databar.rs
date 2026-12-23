//! GS1 DataBar, ISO/IEC 24724: for fresh food, coupons and small things.
//!
//! A character is eight widths, four of bars and four of spaces between them. Which widths a value has is not in a table: it is the place of these widths among all that would do, in order.

use crate::error::Error;
use crate::gs1::Gs1;
use crate::shapes::Rows;

/// Ways to divide so many modules into so many elements, none wider than `widest`; with `one` at least one of them is one module wide.
pub(crate) fn ways(modules: u32, elements: u32, widest: u32, one: bool) -> u32 {
    if elements == 0 {
        return u32::from(modules == 0 && !one);
    }
    if modules < elements || modules > elements * widest {
        return 0;
    }
    (1..=widest.min(modules))
        .map(|width| ways(modules - width, elements - 1, widest, one && width > 1))
        .sum()
}

/// The widths at this place among all ways, those that begin with the narrowest first.
fn widths_at<const N: usize>(place: u32, modules: u32, widest: u32, one: bool) -> [u8; N] {
    let (mut place, mut modules, mut one) = (place, modules, one);
    let mut out = [0; N];
    for (n, out) in out.iter_mut().enumerate() {
        for width in 1..=widest {
            let rest = (N - n - 1) as u32;
            let count = ways(
                modules.saturating_sub(width),
                rest,
                widest,
                one && width > 1,
            );
            if place < count || width == widest {
                *out = width as u8;
                modules = modules.saturating_sub(width);
                one &= width > 1;
                break;
            }
            place -= count;
        }
    }
    out
}

/// The other way round: at which place these widths are.
#[cfg(any(feature = "scan", test))]
pub(crate) fn place_of(widths: &[u8], widest: u32, one: bool) -> u32 {
    let mut modules: u32 = widths.iter().map(|w| u32::from(*w)).sum();
    let (mut place, mut one) = (0, one);
    for (n, width) in widths.iter().enumerate() {
        let (rest, width) = ((widths.len() - n - 1) as u32, u32::from(*width));
        for less in 1..width {
            place += ways(modules - less, rest, widest, one && less > 1);
        }
        modules -= width;
        one &= width > 1;
    }
    place
}

/// Values that share how many modules their bars have.
#[derive(Debug)]
pub(crate) struct Group {
    /// The first value of it.
    pub from: u32,
    /// Modules of the odd elements, the first, third and so on, and how wide one is at most.
    pub odd: (u32, u32),
    /// The same of the even ones.
    pub even: (u32, u32),
    /// How many ways of the half that counts faster are used: not always all there are.
    pub each: u32,
}

const fn group(from: u32, odd: (u32, u32), even: (u32, u32), each: u32) -> Group {
    Group {
        from,
        odd,
        even,
        each,
    }
}

/// A sort of characters: its groups, which of its halves has at least one narrow element, and which counts faster.
#[derive(Debug)]
pub(crate) struct Sort {
    pub groups: &'static [Group],
    pub odd_narrow: bool,
    pub even_first: bool,
}

/// Outer characters of the DataBar with 16 modules.
pub(crate) const OUTER: Sort = Sort {
    groups: &[
        group(0, (12, 8), (4, 1), 1),
        group(161, (10, 6), (6, 3), 10),
        group(961, (8, 4), (8, 5), 34),
        group(2015, (6, 3), (10, 6), 70),
        group(2715, (4, 1), (12, 8), 126),
    ],
    odd_narrow: false,
    even_first: true,
};

/// Inner ones with 15.
pub(crate) const INNER: Sort = Sort {
    groups: &[
        group(0, (5, 2), (10, 7), 4),
        group(336, (7, 4), (8, 5), 20),
        group(1036, (9, 6), (6, 3), 48),
        group(1516, (11, 8), (4, 1), 81),
    ],
    odd_narrow: true,
    even_first: false,
};

/// Characters of DataBar Expanded, 17 modules.
pub(crate) const EXPANDED: Sort = Sort {
    groups: &[
        group(0, (12, 7), (5, 2), 4),
        group(348, (10, 5), (7, 4), 20),
        group(1388, (8, 4), (9, 5), 52),
        group(2948, (6, 3), (11, 6), 104),
        group(3988, (4, 1), (13, 8), 204),
    ],
    odd_narrow: true,
    even_first: true,
};

/// Characters of DataBar Limited: 26 modules in 14 elements.
pub(crate) const LIMITED: Sort = Sort {
    groups: &[
        group(0, (17, 6), (9, 3), 28),
        group(183_064, (13, 5), (13, 4), 728),
        group(820_064, (9, 3), (17, 6), 6454),
        group(1_000_776, (15, 5), (11, 4), 203),
        group(1_491_021, (11, 4), (15, 5), 2408),
        group(1_979_845, (19, 8), (7, 1), 1),
        group(1_996_939, (7, 1), (19, 8), 16_632),
    ],
    odd_narrow: false,
    even_first: true,
};

impl Sort {
    /// The widths of a value, N of each half.
    fn widths<const N: usize>(&self, value: u32) -> Vec<u8> {
        let group = self.groups.iter().rfind(|g| g.from <= value);
        let Some(group) = group else {
            return Vec::new();
        };
        let value = value - group.from;
        let (slow, fast) = (value / group.each, value % group.each);
        let (odd, even) = if self.even_first {
            (slow, fast)
        } else {
            (fast, slow)
        };
        let odd = widths_at::<N>(odd, group.odd.0, group.odd.1, self.odd_narrow);
        let even = widths_at::<N>(even, group.even.0, group.even.1, !self.odd_narrow);
        odd.into_iter()
            .zip(even)
            .flat_map(|(a, b)| [a, b])
            .collect()
    }

    /// The value of widths; none if no value has them.
    #[cfg(any(feature = "scan", test))]
    pub fn value(&self, widths: &[u8]) -> Option<u32> {
        let half =
            |from: usize| -> Vec<u8> { widths.iter().copied().skip(from).step_by(2).collect() };
        let (odd, even) = (half(0), half(1));
        let sum = |half: &[u8]| half.iter().map(|w| u32::from(*w)).sum::<u32>();
        let most = |half: &[u8]| half.iter().copied().max().map_or(0, u32::from);
        let fits = |g: &&Group| {
            g.odd.0 == sum(&odd)
                && g.even.0 == sum(&even)
                && g.odd.1 >= most(&odd)
                && g.even.1 >= most(&even)
        };
        let group = self.groups.iter().find(fits)?;
        let narrow = if self.odd_narrow { &odd } else { &even };
        if !narrow.contains(&1) {
            return None;
        }
        let places = (
            place_of(&odd, group.odd.1, self.odd_narrow),
            place_of(&even, group.even.1, !self.odd_narrow),
        );
        let (slow, fast) = if self.even_first {
            places
        } else {
            (places.1, places.0)
        };
        (fast < group.each).then_some(group.from + slow * group.each + fast)
    }
}

/// The marks that finders look for, by number.
pub(crate) const FINDERS: [[u8; 5]; 9] = [
    [3, 8, 2, 1, 1],
    [3, 5, 5, 1, 1],
    [3, 3, 7, 1, 1],
    [3, 1, 9, 1, 1],
    [2, 7, 4, 1, 1],
    [2, 5, 6, 1, 1],
    [2, 3, 8, 1, 1],
    [1, 5, 7, 1, 1],
    [1, 3, 9, 1, 1],
];

pub(crate) const FINDERS_EXPANDED: [[u8; 5]; 6] = [
    [1, 8, 4, 1, 1],
    [3, 6, 4, 1, 1],
    [3, 4, 6, 1, 1],
    [3, 2, 8, 1, 1],
    [2, 6, 5, 1, 1],
    [2, 2, 9, 1, 1],
];

/// Which finders stand side by side in DataBar Expanded, by how many there are from 2; those in capital letters are turned round.
pub(crate) const ORDERS: [&[u8]; 10] = [
    b"aA",
    b"aBb",
    b"aCbD",
    b"aEbDc",
    b"aEbDdF",
    b"aEbDeFf",
    b"aAbBcCdD",
    b"aAbBcCdEe",
    b"aAbBcCdEfF",
    b"aAbBcDdEeFf",
];

/// What the widths of characters add up to, each times a power of 3.
pub(crate) fn sum(widths: impl IntoIterator<Item = u8>, first: u32, by: u32) -> u32 {
    let (mut weight, mut sum) = (1, 0);
    for _ in 0..first {
        weight = weight * 3 % by;
    }
    for width in widths {
        sum = (sum + weight * u32::from(width)) % by;
        weight = weight * 3 % by;
    }
    sum
}

/// What DataBar Expanded adds up the character beside a finder with: `finder` by number, whether it is turned round, whether the character is right of it.
pub(crate) fn weight(finder: usize, turned: bool, right: bool) -> u32 {
    ((finder * 4 + usize::from(turned) * 2 + usize::from(right)).saturating_sub(1) * 8) as u32
}

/// Splits what the four characters add up to into the numbers of the two finders.
pub(crate) fn finders(sum: u32) -> (usize, usize) {
    let mut sum = sum as usize;
    if sum >= 8 {
        sum += 1;
    }
    if sum >= 72 {
        sum += 1;
    }
    (sum / 9, sum % 9)
}

fn spread(widths: impl IntoIterator<Item = u8>, mut dark: bool) -> Vec<bool> {
    let mut out = Vec::new();
    for width in widths {
        out.extend(std::iter::repeat_n(dark, usize::from(width)));
        dark = !dark;
    }
    out
}

/// The 46 widths of the DataBar, a space first.
fn omni(gtin: &str) -> Vec<u8> {
    // The last digit is not there: the check digit follows from the others.
    let value: u64 = gtin.get(..13).and_then(|g| g.parse().ok()).unwrap_or(0);
    let (left, right) = ((value / 4_537_077) as u32, (value % 4_537_077) as u32);
    let one = OUTER.widths::<4>(left / 1597);
    let two = INNER.widths::<4>(left % 1597);
    let three = OUTER.widths::<4>(right / 1597);
    let four = INNER.widths::<4>(right % 1597);
    let all = [&one, &two, &three, &four];
    let (first, last) = finders(sum(all.into_iter().flatten().copied(), 0, 79));
    let finder = |n: usize| FINDERS.get(n).copied().unwrap_or_default();
    let mut out = vec![1, 1];
    out.extend(one);
    out.extend(finder(first));
    out.extend(two.into_iter().rev());
    out.extend(four);
    out.extend(finder(last).into_iter().rev());
    out.extend(three.into_iter().rev());
    out.extend([1, 1]);
    out
}

pub(crate) fn of_omni(gtin: &str) -> Vec<bool> {
    spread(omni(gtin), false)
}

/// The line beside a row: the other colour; where `alternate` says so, light modules become dark and light by turns.
fn beside(row: &[bool], alternate: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut last = false;
    let one = |(n, dark): (usize, &bool)| {
        last = !dark && !(alternate(n) && last);
        last
    };
    let all: Vec<bool> = row.iter().enumerate().map(one).collect();
    inner(all)
}

/// Light at both ends.
fn inner(mut line: Vec<bool>) -> Vec<bool> {
    let long = line.len();
    for (n, dark) in line.iter_mut().enumerate() {
        *dark &= n >= 4 && n + 4 < long;
    }
    line
}

/// The line in the middle between two rows.
fn dotted(long: usize) -> Vec<bool> {
    inner((0..long).map(|n| n % 2 == 1).collect())
}

/// In two rows one above the other: the lower ones, for the smallest things, or, `high`, the ones scanners read from every side.
pub(crate) fn of_stacked(gtin: &str, high: bool) -> Rows {
    let widths = omni(gtin);
    let (left, right) = widths.split_at_checked(23).unwrap_or_default();
    let upper = spread(left.iter().copied().chain([1, 1]), false);
    let lower = spread([1, 1].into_iter().chain(right.iter().copied()), true);
    let mut rows = Rows::new(upper.len(), (0.0, 0.0));
    if high {
        let finder = |from: usize| move |n: usize| (from..from + 13).contains(&n);
        rows.add(&upper, 33.0);
        rows.add(&beside(&upper, finder(18)), 1.0);
        rows.add(&dotted(upper.len()), 1.0);
        let mut line = beside(&lower, finder(19));
        // With one of the finders the dark module moves from beside the light one to the next.
        if widths.get(31..36) == Some(&[1, 1, 9, 1, 3]) {
            line.swap(28, 29);
        }
        rows.add(&line, 1.0);
        rows.add(&lower, 33.0);
    } else {
        rows.add(&upper, 5.0);
        // Where both rows are alike the other colour, else dark and light by turns.
        let mut last = false;
        let line = upper.iter().zip(&lower).enumerate().map(|(n, (a, b))| {
            last = n > 0 && if a == b { !a } else { !last };
            last
        });
        rows.add(&inner(line.collect()), 1.0);
        rows.add(&lower, 7.0);
    }
    rows
}

/// Which of the 21 by 21 marks DataBar Limited checks with, by what the widths add up to: from, to.
const CHECKS: [(u32, u32); 15] = [
    (0, 43),
    (45, 45),
    (52, 52),
    (57, 57),
    (63, 66),
    (73, 79),
    (82, 82),
    (126, 130),
    (132, 132),
    (141, 146),
    (210, 217),
    (220, 220),
    (316, 320),
    (322, 323),
    (326, 326),
];

/// The mark that checks, by the sum. The last sum has one of its own.
pub(crate) fn limited_check(sum: u32) -> Vec<u8> {
    let mark = CHECKS
        .iter()
        .flat_map(|(from, to)| *from..=*to)
        .chain([337])
        .nth(sum as usize)
        .unwrap_or(0);
    let bars = widths_at::<6>(mark / 21, 8, 3, false);
    let spaces = widths_at::<6>(mark % 21, 8, 3, false);
    let mut out: Vec<u8> = bars
        .into_iter()
        .zip(spaces)
        .flat_map(|(a, b)| [a, b])
        .collect();
    out.extend([1, 1]);
    out
}

/// Values DataBar Limited has for a character.
pub(crate) const LIMITED_EACH: u32 = 2_013_571;

/// DataBar Limited: products whose number begins with 0 or 1.
pub(crate) fn of_limited(gtin: &str) -> Result<Vec<bool>, Error> {
    if !gtin.starts_with(['0', '1']) {
        return Err(Error::BadLetter(0));
    }
    let value: u64 = gtin.get(..13).and_then(|g| g.parse().ok()).unwrap_or(0);
    let each = u64::from(LIMITED_EACH);
    let left = LIMITED.widths::<7>((value / each) as u32);
    let right = LIMITED.widths::<7>((value % each) as u32);
    let check = limited_check(sum(left.iter().chain(&right).copied(), 0, 89));
    let mut out = vec![1, 1];
    out.extend(left);
    out.extend(check);
    out.extend(right);
    out.extend([1, 1, 5]);
    Ok(spread(out, false))
}

/// Bits, the first highest.
#[derive(Clone, Debug, Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, value: u32, bits: u32) {
        self.0.extend((0..bits).rev().map(|n| value >> n & 1 == 1));
    }
}

fn number(text: Option<&str>) -> u32 {
    text.and_then(|t| t.parse().ok()).unwrap_or(0)
}

/// Three digits in ten bits.
fn threes(out: &mut Bits, digits: &str) {
    for three in digits.as_bytes().chunks(3) {
        out.put(number(std::str::from_utf8(three).ok()), 10);
    }
}

/// Characters of DataBar Expanded without the first, which checks the others.
const MOST: usize = 21;

/// How elements of GS1 become bits: what the first ones say in short, and what is left as text. `more` is where the length goes.
struct Short {
    bits: Bits,
    more: Option<usize>,
    rest: String,
}

/// The weight and the date in 36 bits, or what only a price has.
fn shorten(gs1: &Gs1) -> Short {
    let raw = gs1.raw();
    let mut bits = Bits::default();
    // Nothing is linked to it.
    bits.put(0, 1);
    let parts: Vec<(&str, &str)> = gs1
        .parts()
        .iter()
        .map(|p| (p.ai.as_str(), p.value.as_str()))
        .collect();
    let after = |n: usize| -> String { raw.chars().skip(n).collect() };
    match parts.as_slice() {
        [("01", gtin), others @ ..] => {
            let digits = gtin.get(1..13).unwrap_or_default();
            // 9 in front: what is weighed.
            if gtin.starts_with('9') {
                match others {
                    [("3103", weight)] if number(Some(weight)) <= 32_767 => {
                        bits.put(0b0100, 4);
                        threes(&mut bits, digits);
                        bits.put(number(Some(weight)), 15);
                        return Short {
                            bits,
                            more: None,
                            rest: String::new(),
                        };
                    }
                    [(ai @ ("3202" | "3203"), weight)]
                        if number(Some(weight)) <= if *ai == "3202" { 9_999 } else { 22_767 } =>
                    {
                        bits.put(0b0101, 4);
                        threes(&mut bits, digits);
                        bits.put(
                            number(Some(weight)) + if *ai == "3202" { 0 } else { 10_000 },
                            15,
                        );
                        return Short {
                            bits,
                            more: None,
                            rest: String::new(),
                        };
                    }
                    [(ai, weight), day @ ..]
                        if (ai.starts_with("310") || ai.starts_with("320"))
                            && number(Some(weight)) <= 99_999
                            && matches!(day, [] | [("11" | "13" | "15" | "17", _)]) =>
                    {
                        let (which, date) = match day {
                            [(which, date), ..] => {
                                let two = |at: usize| number(date.get(at..at + 2));
                                let which = match *which {
                                    "11" => 0,
                                    "13" => 1,
                                    "15" => 2,
                                    _ => 3,
                                };
                                (which, (two(0) * 12 + two(2) - 1) * 32 + two(4))
                            }
                            [] => (0, 38_400),
                        };
                        bits.put(0b0111, 4);
                        bits.put(which * 2 + u32::from(ai.starts_with("320")), 3);
                        threes(&mut bits, digits);
                        bits.put(number(ai.get(3..)) * 100_000 + number(Some(weight)), 20);
                        bits.put(date, 16);
                        return Short {
                            bits,
                            more: None,
                            rest: String::new(),
                        };
                    }
                    [(ai, price), ..]
                        if (ai.starts_with("392") || ai.starts_with("393"))
                            && matches!(ai.get(3..), Some("0" | "1" | "2" | "3")) =>
                    {
                        let with = ai.starts_with("393");
                        bits.put(if with { 0b01101 } else { 0b01100 }, 5);
                        let more = Some(bits.0.len());
                        bits.put(0, 2);
                        threes(&mut bits, digits);
                        bits.put(number(ai.get(3..)), 2);
                        if with {
                            bits.put(number(price.get(..3)), 10);
                        }
                        let rest = after(if with { 23 } else { 20 });
                        return Short { bits, more, rest };
                    }
                    _ => {}
                }
            }
            bits.put(1, 1);
            let more = Some(bits.0.len());
            bits.put(0, 2);
            bits.put(number(gtin.get(..1)), 4);
            threes(&mut bits, digits);
            Short {
                bits,
                more,
                rest: after(16),
            }
        }
        _ => {
            bits.put(0, 2);
            let more = Some(bits.0.len());
            bits.put(0, 2);
            Short {
                bits,
                more,
                rest: raw,
            }
        }
    }
}

/// Letters of ISO/IEC 646 that DataBar Expanded knows beside digits and letters, from 232 on.
pub(crate) const SIGNS: &[u8] = b"!\"%&'()*+,-./:;<=>?_ ";

/// The sets of letters: digits in pairs, capital letters, all.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Set {
    Pairs,
    Capitals,
    All,
}

const SETS: [Set; 3] = [Set::Pairs, Set::Capitals, Set::All];

impl Set {
    /// A letter: its value, its bits.
    fn letter(self, letter: u8) -> Option<(u32, u32)> {
        match (self, letter) {
            (Self::Pairs, _) => None,
            (_, 0x1D) => Some((15, 5)),
            (_, b'0'..=b'9') => Some((u32::from(letter - b'0') + 5, 5)),
            (Self::Capitals, b'A'..=b'Z') => Some((u32::from(letter - b'A') + 32, 6)),
            (Self::Capitals, _) => {
                let place = b"*,-./".iter().position(|l| *l == letter)?;
                Some((58 + place as u32, 6))
            }
            (Self::All, b'A'..=b'Z') => Some((u32::from(letter - b'A') + 64, 7)),
            (Self::All, b'a'..=b'z') => Some((u32::from(letter - b'a') + 90, 7)),
            (Self::All, _) => {
                let place = SIGNS.iter().position(|l| *l == letter)?;
                Some((232 + place as u32, 8))
            }
        }
    }

    /// What says that another set follows: its value, its bits.
    fn to(self, other: Self) -> &'static [(u32, u32)] {
        match (self, other) {
            (Self::Pairs, Self::Capitals) => &[(0, 4)],
            (Self::Pairs, Self::All) => &[(0, 4), (4, 5)],
            (Self::Capitals | Self::All, Self::Pairs) => &[(0, 3)],
            (Self::Capitals, Self::All) | (Self::All, Self::Capitals) => &[(4, 5)],
            _ => &[],
        }
    }
}

/// Text in the fewest bits; which set it ends in, and the digit that is left over.
fn compact(bits: &mut Bits, text: &str) -> (Set, Option<u32>) {
    const NONE: u32 = u32::MAX / 2;
    let text = text.as_bytes();
    let half = |n: usize| match text.get(n) {
        Some(0x1D) => Some(10),
        Some(b @ b'0'..=b'9') => Some(u32::from(b - b'0')),
        _ => None,
    };
    let pair = |n: usize| {
        let (a, b) = (half(n)?, half(n + 1)?);
        (a.min(b) < 10).then_some(a * 11 + b + 8)
    };
    // From the end: what is left costs in each set, and the set to go on in.
    let mut costs = vec![[(0, 0_usize); 3]; text.len() + 2];
    for (n, letter) in text.iter().enumerate().rev() {
        let after =
            |n: usize, set: usize| costs.get(n).and_then(|c| c.get(set)).map_or(NONE, |c| c.0);
        let mut direct = [NONE; 3];
        for ((s, set), cost) in SETS.iter().enumerate().zip(&mut direct) {
            *cost = if *set == Set::Pairs {
                match pair(n) {
                    Some(_) => after(n + 2, s) + 7,
                    None if n + 1 == text.len() && half(n).is_some_and(|d| d < 10) => 7,
                    None => NONE,
                }
            } else {
                // After the end of an element come pairs of digits.
                let next = if *letter == 0x1D { 0 } else { s };
                set.letter(*letter)
                    .map_or(NONE, |(_, long)| after(n + 1, next) + long)
            };
        }
        let mut now = [(NONE, 0); 3];
        for (set, now) in SETS.iter().zip(&mut now) {
            for (o, other) in SETS.iter().enumerate() {
                let change: u32 = set.to(*other).iter().map(|c| c.1).sum();
                let cost = direct.get(o).copied().unwrap_or(NONE) + change;
                if cost < now.0 || cost == now.0 && set == other {
                    *now = (cost, o);
                }
            }
        }
        if let Some(cost) = costs.get_mut(n) {
            *cost = now;
        }
    }
    let (mut n, mut now) = (0, 0_usize);
    while n < text.len() {
        let next = costs.get(n).and_then(|c| c.get(now)).map_or(2, |c| c.1);
        let set = |n: usize| SETS.get(n).copied().unwrap_or(Set::All);
        for (value, long) in set(now).to(set(next)) {
            bits.put(*value, *long);
        }
        now = next;
        if set(now) == Set::Pairs {
            match pair(n) {
                Some(pair) => bits.put(pair, 7),
                None => return (Set::Pairs, half(n)),
            }
            n += 2;
            continue;
        }
        let letter = text.get(n).copied().unwrap_or(0);
        if let Some((value, long)) = set(now).letter(letter) {
            bits.put(value, long);
        }
        if letter == 0x1D {
            now = 0;
        }
        n += 1;
    }
    (SETS.get(now).copied().unwrap_or(Set::All), None)
}

/// The values of the characters, without the one that checks them.
fn characters(gs1: &Gs1, pairs: usize) -> Result<Vec<u32>, Error> {
    let short = shorten(gs1);
    let mut bits = short.bits;
    let (set, left) = compact(&mut bits, &short.rest);
    let long = bits.0.len();
    let count = |bits: usize| {
        let count = bits.div_ceil(12).max(3);
        // A row of its own needs two characters: with the check there is one more.
        let alone = pairs > 0 && (count + 1) % (2 * pairs) == 1;
        count + usize::from(alone)
    };
    if let Some(digit) = left {
        // One digit alone, if a whole pair has no room any more.
        if (4..7).contains(&(count(long + 4) * 12 - long)) {
            bits.put(digit + 1, 4);
        } else {
            bits.put(digit * 11 + 10 + 8, 7);
        }
    }
    let count = count(bits.0.len());
    if count > MOST {
        return Err(Error::TooLong);
    }
    if let Some(more) = short.more {
        for (n, bit) in [count.is_multiple_of(2), count + 1 > 14]
            .into_iter()
            .enumerate()
        {
            if let Some(to) = bits.0.get_mut(more + n) {
                *to = bit;
            }
        }
    }
    // Filled with what goes to another set.
    if set == Set::Pairs && bits.0.len() < count * 12 {
        bits.put(0, 4);
    }
    while bits.0.len() < count * 12 {
        bits.put(4, 5);
    }
    bits.0.truncate(count * 12);
    let value = |bits: &[bool]| bits.iter().fold(0, |all, bit| all * 2 + u32::from(*bit));
    Ok(bits.0.chunks(12).map(value).collect())
}

/// The characters with the check in front, and the finders between: pieces of a character, a finder, and another character, by their widths.
fn segments(values: &[u32]) -> Vec<Vec<u8>> {
    let count = values.len() + 1;
    let order = ORDERS
        .get(count.div_ceil(2) - 2)
        .copied()
        .unwrap_or_default();
    // The finder beside each character, the check included.
    let place = |n: usize| {
        let finder = order.get(n / 2).copied().unwrap_or(b'a');
        let turned = finder.is_ascii_uppercase();
        (usize::from(finder.to_ascii_lowercase() - b'a'), turned)
    };
    let mut characters: Vec<Vec<u8>> = vec![Vec::new()];
    characters.extend(values.iter().map(|v| EXPANDED.widths::<4>(*v)));
    let mut all = 0;
    for (n, widths) in characters.iter().enumerate().skip(1) {
        let (finder, turned) = place(n);
        all += sum(
            widths.iter().copied(),
            weight(finder, turned, n % 2 == 1),
            211,
        );
    }
    let check = 211 * (count as u32 - 4) + all % 211;
    if let Some(first) = characters.first_mut() {
        *first = EXPANDED.widths::<4>(check);
    }
    let mut out = Vec::new();
    for (n, pair) in characters.chunks(2).enumerate() {
        let (finder, turned) = place(n * 2);
        let mut finder = FINDERS_EXPANDED.get(finder).copied().unwrap_or_default();
        if turned {
            finder.reverse();
        }
        let mut widths = pair.first().cloned().unwrap_or_default();
        widths.extend(finder);
        if let Some(right) = pair.get(1) {
            widths.extend(right.iter().rev());
        }
        out.push(widths);
    }
    out
}

pub(crate) fn of_expanded(gs1: &Gs1) -> Result<Vec<bool>, Error> {
    let segments = segments(&characters(gs1, 0)?);
    let widths = [1, 1]
        .into_iter()
        .chain(segments.into_iter().flatten())
        .chain([1, 1]);
    Ok(spread(widths, false))
}

/// In rows of so many finders each.
pub(crate) fn of_expanded_stacked(gs1: &Gs1, pairs: usize) -> Result<Rows, Error> {
    let segments = segments(&characters(gs1, pairs)?);
    // Each row, and the line beside it.
    let mut rows: Vec<(Vec<bool>, Vec<bool>)> = Vec::new();
    for (n, row) in segments.chunks(pairs).enumerate() {
        // Every second row is turned round, if that brings another finder below each.
        let turned = n % 2 == 1 && pairs.is_multiple_of(2);
        let long: usize = row.iter().flatten().map(|w| usize::from(*w)).sum::<usize>() + 4;
        let widths = [1, 1]
            .into_iter()
            .chain(row.iter().flatten().copied())
            .chain([1, 1]);
        let mut bars = spread(widths, false);
        // Beside the finders, where the line between alternates.
        let mut marks = Vec::with_capacity(long);
        marks.extend([false; 2]);
        for (k, segment) in row.iter().enumerate() {
            let left: usize = segment.iter().take(8).map(|w| usize::from(*w)).sum();
            let all: usize = segment.iter().map(|w| usize::from(*w)).sum();
            // The finder without its last two modules, which are on the other side in every second.
            let first = (n * pairs + k).is_multiple_of(2);
            let skip = if first { left } else { left + 2 };
            marks.extend((0..all).map(|m| (skip..skip + 13).contains(&m)));
        }
        marks.resize(long, false);
        let mut line = beside(&bars, |n| marks.get(n).copied().unwrap_or(false));
        if turned && row.len() == pairs {
            bars.reverse();
            line.reverse();
        } else if turned {
            // The last row, if it cannot be turned: one module to the right.
            bars.insert(0, false);
            line.insert(0, false);
        }
        rows.push((bars, line));
    }
    let columns = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
    let mut out = Rows::new(columns, (0.0, 0.0));
    let count = rows.len();
    for (n, (bars, line)) in rows.iter().enumerate() {
        if n > 0 {
            out.add(&dotted(columns), 1.0);
            out.add(line, 1.0);
        }
        out.add(bars, 34.0);
        if n + 1 < count {
            out.add(line, 1.0);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_has_widths_of_its_own() {
        for (sort, count, step) in [(&OUTER, 2841, 1), (&INNER, 1597, 1), (&EXPANDED, 4192, 1)] {
            for value in (0..count).step_by(step) {
                assert_eq!(sort.value(&sort.widths::<4>(value)), Some(value));
            }
        }
        for value in (0..LIMITED_EACH).step_by(997) {
            assert_eq!(LIMITED.value(&LIMITED.widths::<7>(value)), Some(value));
        }
    }
}
