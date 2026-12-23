//! GS1 DataBar found in pictures. It may stand in rows, so lines find characters only: two beside each finder, which tells their place. What belongs together is put together at the end.

use crate::bars::{Line, OFF, off};
use crate::code::Kind;
use crate::databar::{
    EXPANDED, FINDERS, FINDERS_EXPANDED, INNER, ORDERS, OUTER, SIGNS, Sort, finders, sum, weight,
};
use crate::error::Error;
use crate::gs1::{GS, Gs1, check_digit};

/// Finders remembered, at most.
const MOST: usize = 500;

/// Ways to put finders together that are tried, at most.
const WAYS: usize = 100;

/// How often a character has to be read.
const VOTES: u32 = 2;

/// A character: its value, and its widths.
type Character = (u32, Vec<u8>);

/// The nearest widths that a value has.
pub(crate) fn nearest<const N: usize>(sort: &Sort, widths: &[f32]) -> Option<Character> {
    let modules = sort.groups.first().map_or(0, |g| g.odd.0 + g.even.0);
    let module = widths.iter().sum::<f32>() / modules as f32;
    if module < 0.8 || widths.len() != 2 * N {
        return None;
    }
    // One half, which is so many modules in all: what is missing or too much is because bars are too thick.
    let half = |from: usize, (all, widest): (u32, u32)| -> Option<([u8; N], f32)> {
        let mut own = [0.0_f32; N];
        for (own, width) in own.iter_mut().zip(widths.iter().skip(from).step_by(2)) {
            *own = width / module;
        }
        let thick = (own.iter().sum::<f32>() - all as f32) / N as f32;
        if thick.abs() > 0.6 {
            return None;
        }
        let mut out = own.map(|w| (w - thick).round().clamp(1.0, widest as f32) as u8);
        // Rounded, they may be one too many or too few: the one that is nearest to the other side gives way.
        for _ in 0..3 {
            let now: u32 = out.iter().map(|w| u32::from(*w)).sum();
            let step: i8 = match now.cmp(&all) {
                std::cmp::Ordering::Equal => break,
                std::cmp::Ordering::Less => 1,
                std::cmp::Ordering::Greater => -1,
            };
            let gain = |(o, w): (&u8, &f32)| f32::from(step) * (w - thick - f32::from(*o));
            let fits =
                |o: u8| (1..=widest).contains(&(i32::from(o) + i32::from(step)).unsigned_abs());
            let all = out.iter().zip(&own).enumerate();
            let best = all
                .filter(|(_, (o, _))| fits(**o))
                .max_by(|a, b| gain(a.1).total_cmp(&gain(b.1)))?;
            let place = best.0;
            if let Some(o) = out.get_mut(place) {
                *o = o.saturating_add_signed(step);
            }
        }
        let far = |(o, w): (&u8, &f32)| (w - thick - f32::from(*o)).powi(2);
        let far = out.iter().zip(&own).map(far).sum();
        (out.iter().map(|w| u32::from(*w)).sum::<u32>() == all).then_some((out, far))
    };
    let both = |g: &crate::databar::Group| {
        let (odd, one) = half(0, g.odd)?;
        let (even, two) = half(1, g.even)?;
        Some((odd, even, one + two))
    };
    let best = sort
        .groups
        .iter()
        .filter_map(both)
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    if best.2 > OFF {
        return None;
    }
    let widths: Vec<u8> = best
        .0
        .into_iter()
        .zip(best.1)
        .flat_map(|(a, b)| [a, b])
        .collect();
    Some((sort.value(&widths)?, widths))
}

/// A finder, and what lines have read beside it.
struct Half {
    expanded: bool,
    finder: usize,
    /// Read from the other side.
    turned: bool,
    /// Where it is, how wide a module is, and in which direction it is read.
    at: (f32, f32),
    module: f32,
    along: (f32, f32),
    /// The characters before it and behind it, in the direction in which the finder is read; and how often each was read.
    beside: [Vec<(Character, u32)>; 2],
}

impl Half {
    /// The characters on one side that are sure, the surest first.
    fn sure(&self, side: usize) -> impl Iterator<Item = &Character> {
        let all = self.beside.get(side).into_iter().flatten();
        let mut sure: Vec<&(Character, u32)> = all.filter(|c| c.1 >= VOTES).collect();
        sure.sort_by_key(|c| std::cmp::Reverse(c.1));
        sure.into_iter().map(|c| &c.0)
    }

    fn votes(&self, side: usize) -> u32 {
        let all = self.beside.get(side).into_iter().flatten();
        all.map(|c| c.1).max().unwrap_or(0)
    }

    fn far(&self, other: &Self) -> f32 {
        (self.at.0 - other.at.0).hypot(self.at.1 - other.at.1) / self.module
    }

    /// How far another is along the lines and across them, in modules.
    fn to(&self, other: &Self) -> (f32, f32) {
        let (x, y) = (
            (other.at.0 - self.at.0) / self.module,
            (other.at.1 - self.at.1) / self.module,
        );
        let (dx, dy) = self.along;
        ((x * dx + y * dy).abs(), (y * dx - x * dy).abs())
    }
}

/// A DataBar that was found: its sort, what it says, and the middles of its finders.
pub(crate) struct Whole {
    pub kind: Kind,
    pub text: String,
    pub at: Vec<(f32, f32)>,
    pub module: f32,
    /// The direction in which it is read.
    pub along: (f32, f32),
}

#[derive(Default)]
pub(crate) struct Halves(Vec<Half>);

impl Halves {
    /// Looks at all places of a line. `point` tells where in the picture so much of the line is.
    pub fn look(&mut self, line: Line, point: impl Fn(f32) -> (f32, f32)) {
        let widths = line.0;
        let mut at = 0.0;
        for (n, five) in widths.array_windows::<5>().enumerate() {
            let begin = at;
            at += five[0];
            // Two thin ones after three that are wide together.
            let thin = five[3] + five[4];
            let wide = five[0] + five[1] + five[2];
            if thin * 5.0 > wide
                || thin * 9.0 < wide
                || five[3] > five[4] * 2.5
                || five[4] > five[3] * 2.5
            {
                continue;
            }
            let module = (thin + wide) / 15.0;
            if module < 0.8 {
                continue;
            }
            let before = n
                .checked_sub(8)
                .and_then(|from| widths.get(from..n))
                .unwrap_or_default();
            let behind = widths.get(n + 5..n + 13).unwrap_or_default();
            for expanded in [false, true] {
                let table: &[[u8; 5]] = if expanded {
                    &FINDERS_EXPANDED
                } else {
                    &FINDERS
                };
                // The first, third and fifth are of one colour.
                let dark = (five[0] + five[2] + five[4]) / module;
                let one = |(finder, pattern): (usize, &[u8; 5])| {
                    let wanted = pattern[0] + pattern[2] + pattern[4];
                    let thick = (dark - f32::from(wanted)) / 2.5;
                    (finder, off(five, module, thick, *pattern), thick)
                };
                let best = table
                    .iter()
                    .enumerate()
                    .map(one)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let Some((finder, _, _)) = best.filter(|b| b.1 < OFF && b.2.abs() < 0.6) else {
                    continue;
                };
                // Characters are as wide as they should be beside this finder.
                let fits = |widths: &[f32], modules: f32| {
                    (widths.iter().sum::<f32>() / module / modules - 1.0).abs() < 0.15
                };
                let backwards: Vec<f32> = behind.iter().rev().copied().collect();
                let (first, second) = if expanded {
                    (
                        fits(before, 17.0).then(|| nearest::<4>(&EXPANDED, before)),
                        fits(behind, 17.0).then(|| nearest::<4>(&EXPANDED, &backwards)),
                    )
                } else {
                    (
                        fits(before, 16.0).then(|| nearest::<4>(&OUTER, before)),
                        fits(behind, 15.0).then(|| nearest::<4>(&INNER, &backwards)),
                    )
                };
                let beside = [first.flatten(), second.flatten()];
                // One alone may only be at the end of a DataBar Expanded.
                if beside.iter().all(Option::is_none)
                    || !expanded && beside.iter().any(Option::is_none)
                {
                    continue;
                }
                let (from, to) = (point(begin), point(begin + module * 15.0));
                let long = (to.0 - from.0).hypot(to.1 - from.1).max(0.01);
                self.vote(Half {
                    expanded,
                    finder,
                    turned: n % 2 == 1,
                    at: (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1)),
                    module: long / 15.0,
                    along: ((to.0 - from.0) / long, (to.1 - from.1) / long),
                    beside: beside.map(|b| b.map(|b| (b, 1)).into_iter().collect()),
                });
            }
        }
    }

    fn vote(&mut self, new: Half) {
        let same = |old: &&mut Half| {
            let key = |h: &Half| (h.expanded, h.finder, h.turned);
            let (along, across) = old.to(&new);
            key(old) == key(&new) && along < 8.0 && across < 40.0
        };
        let Some(old) = self.0.iter_mut().find(same) else {
            if self.0.len() < MOST {
                self.0.push(new);
            }
            return;
        };
        for (old, new) in old.beside.iter_mut().zip(new.beside) {
            for (character, votes) in new {
                let room = old.len() < 20;
                match old.iter_mut().find(|o| o.0 == character) {
                    Some(same) => same.1 += votes,
                    None if room => old.push((character, votes)),
                    None => {}
                }
            }
        }
    }

    /// What belongs together.
    pub fn done(&self) -> Vec<Whole> {
        let mut out: Vec<Whole> = Vec::new();
        for first in self.0.iter().filter(|h| !h.turned) {
            let found = if first.expanded {
                self.expanded(first)
            } else {
                self.omni(first)
            };
            // The same finder may have been seen in two places.
            let twice = |w: &Whole| {
                let near = |(x, y): &(f32, f32)| {
                    (x - first.at.0).hypot(y - first.at.1) < 30.0 * first.module
                };
                found.as_ref().is_some_and(|f| f.text == w.text) && w.at.iter().any(near)
            };
            if !out.iter().any(twice) {
                out.extend(found);
            }
        }
        out
    }

    fn omni(&self, left: &Half) -> Option<Whole> {
        let others = self.0.iter().filter(|h| !h.expanded && h.turned);
        for right in others.filter(|r| left.far(r) < 90.0) {
            let four = [left, right].map(|h| (h.sure(0).next(), h.sure(1).next()));
            let [(Some(a), Some(b)), (Some(c), Some(d))] = four else {
                continue;
            };
            let all = [a, b, c, d].into_iter().flat_map(|c| c.1.iter().copied());
            if finders(sum(all, 0, 79)) != (left.finder, right.finder) {
                continue;
            }
            let value = |a: &Character, b: &Character| u64::from(a.0) * 1597 + u64::from(b.0);
            let digits = format!("{:013}", value(a, b) * 4_537_077 + value(c, d));
            // More than any number of a product.
            let Some(check) = check_digit(&digits).filter(|_| digits.len() == 13) else {
                continue;
            };
            let (_, across) = left.to(right);
            return Some(Whole {
                kind: if across < 15.0 && left.to(right).0 > 30.0 {
                    Kind::DataBar
                } else {
                    Kind::DataBarStacked
                },
                text: format!("01{digits}{check}"),
                at: vec![left.at, right.at],
                module: left.module,
                along: left.along,
            });
        }
        None
    }

    fn expanded<'a>(&'a self, first: &'a Half) -> Option<Whole> {
        if first.finder != 0 {
            return None;
        }
        // The first character tells how many there are, and what they add up to.
        for check in first.sure(0) {
            let (count, wanted) = (check.0 as usize / 211 + 4, check.0 % 211);
            let order = ORDERS.get((count.div_ceil(2)).checked_sub(2)?).copied()?;
            // For each finder those that may be it, the one that was read most first: lines askew see some where there are none.
            let mut may: Vec<Vec<&Half>> = vec![vec![first]];
            for (n, name) in order.iter().enumerate().skip(1) {
                let turned = name.is_ascii_uppercase();
                let finder = usize::from(name.to_ascii_lowercase() - b'a');
                // The last one may have one character only; of those turned round it is the second.
                let one = n * 2 + 1 == count;
                let votes = |h: &&Half| {
                    let sides = [h.votes(0), h.votes(1)];
                    match (one, h.turned) {
                        (false, _) => sides[0].min(sides[1]),
                        (true, true) => sides[1],
                        (true, false) => sides[0],
                    }
                };
                let fits = |h: &&Half| {
                    h.expanded
                        && (h.finder, h.turned) == (finder, turned)
                        && first.far(h) < 600.0
                        && votes(h) >= VOTES
                };
                let mut these: Vec<&Half> = self.0.iter().filter(fits).collect();
                these.sort_by_key(|h| std::cmp::Reverse(votes(h)));
                these.truncate(3);
                may.push(these);
            }
            let ways: usize = may.iter().map(Vec::len).product();
            let Some((finders, text)) = (0..ways.min(WAYS)).find_map(|way| {
                let mut rest = way;
                let pick = |these: &Vec<&'a Half>| {
                    let one = these.get(rest % these.len()).copied();
                    rest /= these.len();
                    one
                };
                let finders: Vec<&Half> = may.iter().map(pick).collect::<Option<_>>()?;
                Some((says(&finders, count, wanted)?, finders)).map(|(text, f)| (f, text))
            }) else {
                continue;
            };
            let row = finders.iter().all(|h| first.to(h).1 < 15.0);
            return Some(Whole {
                kind: if row {
                    Kind::DataBarExpanded
                } else {
                    Kind::DataBarExpandedStacked
                },
                text,
                at: finders.iter().map(|h| h.at).collect(),
                module: first.module,
                along: first.along,
            });
        }
        None
    }
}

/// What so many characters beside these finders say, if they add up to what the first one wants.
fn says(finders: &[&Half], count: usize, wanted: u32) -> Option<String> {
    // Left and right of each finder; of those turned round the first is the right one.
    let mut values = Vec::new();
    let mut all = 0;
    for n in 1..count {
        let half = finders.get(n / 2)?;
        let right = n % 2 == 1;
        let character = half.sure(usize::from(right != half.turned)).next()?;
        let by = weight(half.finder, half.turned, right);
        all += sum(character.1.iter().copied(), by, 211);
        values.push(character.0);
    }
    if all % 211 != wanted {
        return None;
    }
    said(&values)
}

/// Bits read from the first on.
struct Bits {
    all: Vec<bool>,
    at: usize,
}

impl Bits {
    fn left(&self) -> usize {
        self.all.len() - self.at
    }

    /// The next bits as a number, without going on.
    fn see(&self, bits: usize) -> Option<u32> {
        let part = self.all.get(self.at..self.at + bits)?;
        Some(part.iter().fold(0, |all, bit| all * 2 + u32::from(*bit)))
    }

    fn take(&mut self, bits: usize) -> Option<u32> {
        let value = self.see(bits)?;
        self.at += bits;
        Some(value)
    }

    /// The number of a product: its first digit is given, then twelve in tens of bits.
    fn gtin(&mut self, first: u32) -> Option<String> {
        let mut digits = first.to_string();
        for _ in 0..4 {
            let three = self.take(10).filter(|v| *v < 1000)?;
            digits.push_str(&format!("{three:03}"));
        }
        let check = check_digit(&digits)?;
        Some(format!("01{digits}{check}"))
    }
}

/// What the characters after the first say, as a scanner gives it.
fn said(values: &[u32]) -> Option<String> {
    // Whether each element begins with a number that GS1 has.
    let known = |text: &str| !matches!(Gs1::read(text), Err(Error::UnknownAi(_)));
    let right = said_by(values, false)?;
    if !right.contains(GS) || known(&right) {
        return Some(right);
    }
    let twice = said_by(values, true).filter(|text| known(text));
    Some(twice.unwrap_or(right))
}

/// `twice`: made by one of those programs that say once more behind the end of an element that digits follow, though the end itself says so.
fn said_by(values: &[u32], twice: bool) -> Option<String> {
    let bits = values
        .iter()
        .flat_map(|v| (0..12).rev().map(move |n| v >> n & 1 == 1));
    let mut bits = Bits {
        all: bits.collect(),
        at: 1,
    };
    let mut out;
    if bits.see(1)? == 1 {
        bits.at += 3;
        let first = bits.take(4).filter(|v| *v < 10)?;
        out = bits.gtin(first)?;
    } else if bits.see(2)? == 0 {
        bits.at += 4;
        out = String::new();
    } else if bits.see(4)? == 0b0100 || bits.see(4)? == 0b0101 {
        let pounds = bits.take(4)? == 0b0101;
        out = bits.gtin(9)?;
        let weight = bits.take(15)?;
        out.push_str(&match (pounds, weight) {
            (false, _) => format!("3103{weight:06}"),
            (true, ..10_000) => format!("3202{weight:06}"),
            (true, _) => format!("3203{:06}", weight - 10_000),
        });
        return Some(out);
    } else if bits.see(5)? == 0b01100 || bits.see(5)? == 0b01101 {
        let currency = bits.take(5)? == 0b01101;
        bits.at += 2;
        out = bits.gtin(9)?;
        let places = bits.take(2)?;
        out.push_str(&format!("39{}{places}", if currency { 3 } else { 2 }));
        if currency {
            out.push_str(&format!("{:03}", bits.take(10).filter(|v| *v < 1000)?));
        }
    } else {
        // 0111, and which date and which weight.
        bits.at += 4;
        let which = bits.take(3)?;
        out = bits.gtin(9)?;
        let (weight, date) = (bits.take(20)?, bits.take(16)?);
        let sort = if which % 2 == 0 { 310 } else { 320 };
        out.push_str(&format!(
            "{sort}{}{:06}",
            weight / 100_000,
            weight % 100_000
        ));
        if weight >= 1_000_000 {
            return None;
        }
        if date < 38_400 {
            let which = [11, 13, 15, 17].get(which as usize / 2)?;
            let (month, day) = (date / 32, date % 32);
            out.push_str(&format!(
                "{which}{:02}{:02}{day:02}",
                month / 12,
                month % 12 + 1
            ));
        }
        return Some(out);
    }
    text(&mut out, &mut bits, twice)?;
    // An element that ends with the barcode needs no end of its own.
    out.truncate(out.trim_end_matches(GS).len());
    (!out.is_empty()).then_some(out)
}

/// Text in pairs of digits, in digits and capital letters, or in all letters.
fn text(out: &mut String, bits: &mut Bits, twice: bool) -> Option<()> {
    let digit = |value: u32| char::from_digit(value, 10).unwrap_or(GS);
    let mut set = 0;
    loop {
        if set == 0 {
            if bits.left() >= 7 {
                if bits.see(4) == Some(0) {
                    bits.at += 4;
                    set = 1;
                    continue;
                }
                let pair = bits.take(7)?.checked_sub(8)?;
                out.extend([digit(pair / 11), digit(pair % 11)]);
                continue;
            }
            // One digit in the last four bits, or nothing.
            if bits.left() >= 4
                && let Some(last) = bits.take(4)?.checked_sub(1)
            {
                out.push(char::from_digit(last, 10)?);
            }
            return Some(());
        }
        if bits.left() < 5 {
            return Some(());
        }
        if bits.see(3) == Some(0) {
            bits.at += 3;
            set = 0;
            continue;
        }
        match bits.see(5)? {
            4 => {
                bits.at += 5;
                set = 3 - set;
                continue;
            }
            15 => {
                bits.at += 5;
                out.push(GS);
                set = 0;
                if twice && bits.see(3) == Some(0) {
                    bits.at += 3;
                }
                continue;
            }
            value @ 5..15 => {
                bits.at += 5;
                out.push(char::from_digit(value - 5, 10)?);
                continue;
            }
            _ => {}
        }
        // What is left is no whole letter: it only fills.
        let Some(value) = bits.see(if set == 1 { 6 } else { 7 }) else {
            return Some(());
        };
        let letter = |first: u8, value: u32| char::from(first + value as u8);
        if set == 1 {
            bits.at += 6;
            out.push(match value {
                32..58 => letter(b'A', value - 32),
                58..63 => char::from(*b"*,-./".get(value as usize - 58)?),
                _ => return None,
            });
        } else if value < 116 {
            bits.at += 7;
            out.push(match value {
                64..90 => letter(b'A', value - 64),
                90..116 => letter(b'a', value - 90),
                _ => return None,
            });
        } else {
            let place = bits.take(8)?.checked_sub(232)?;
            out.push(char::from(*SIGNS.get(place as usize)?));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databar::of_expanded;

    /// Some programs say behind the end of an element once more that digits follow.
    #[test]
    fn what_is_said_twice_is_read() {
        let bits = |parts: &[(u32, usize)]| {
            let mut all: Vec<bool> = Vec::new();
            for (value, long) in parts {
                all.extend((0..*long).rev().map(|n| value >> n & 1 == 1));
            }
            // Filled as the standard has it, to whole characters.
            all.extend(
                [false, false, true, false, false]
                    .into_iter()
                    .cycle()
                    .take(80),
            );
            let long = parts.iter().map(|p| p.1).sum::<usize>().div_ceil(12) * 12;
            let value = |bits: &[bool]| bits.iter().fold(0, |all, bit| all * 2 + u32::from(*bit));
            all.chunks(12)
                .take(long / 12)
                .map(value)
                .collect::<Vec<u32>>()
        };
        // Any elements: `10` in digits, `A` in capital letters, the end of the element.
        let front = [(0, 1), (0, 4), (19, 7), (0, 4), (32, 6), (15, 5)];
        // `21` and `12` in pairs of digits, then again letters.
        let back = [(2 * 11 + 1 + 8, 7), (11 + 2 + 8, 7), (0, 4)];
        let right = bits(&[&front[..], &back].concat());
        let twice = bits(&[&front[..], &[(0, 3)], &back].concat());
        for values in [right, twice] {
            assert_eq!(said(&values).as_deref(), Some("10A\u{1D}2112"));
        }
    }

    #[test]
    fn expanded_says_what_was_written() {
        for text in [
            "(01)90614141000015(3103)001750",
            "(01)90614141000015(3202)000156",
            "(01)90614141000015(3203)001750",
            "(01)90614141000015(3105)012345(15)261231",
            "(01)90614141000015(3922)795",
            "(01)90614141000015(3932)0401234",
            "(01)90614141000015(3933)97888(10)AB325",
            "(01)00614141000012(10)ABC-1/2(21)x&y_z",
            "(10)62QED6O200CMSJOKU3DU",
            "(8110)106141416543213500110000310123196000",
            "(10)1(21)12345",
        ] {
            let gs1 = Gs1::read(text).unwrap();
            let bars = of_expanded(&gs1).unwrap();
            let mut widths: Vec<f32> = vec![20.0];
            let runs = bars.get(1..).unwrap().chunk_by(|a, b| a == b);
            widths.extend(runs.map(|r| r.len() as f32 * 2.0));
            // White first and last.
            if widths.len().is_multiple_of(2) {
                widths.push(20.0);
            }
            let mut halves = Halves::default();
            for back in [false, true, false, true] {
                let mut widths = widths.clone();
                let all: f32 = widths.iter().sum();
                if back {
                    widths.reverse();
                }
                halves.look(Line(&widths), |t| (if back { all - t } else { t }, 0.0));
            }
            let found = halves.done();
            assert_eq!(
                found.first().map(|f| f.text.as_str()),
                Some(gs1.raw().as_str()),
                "{text}"
            );
        }
    }
}
