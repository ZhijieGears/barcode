//! What a line across a barcode of bars says, by the widths of its bars and spaces.

use crate::code::Kind;
use crate::databar::{self, LIMITED};
use crate::databar_read::nearest;
use crate::gs1::{GS, check_digit, right};
use crate::linear::{
    CODABAR, CODE_39, CODE_93, CODE_128, DIGITS, FIVE, FNC1, LETTERS_39, LETTERS_CODABAR, SHIFT,
    START_A, TURNED, TWO_OF_FIVE, checks_93, said_93, wide,
};

/// How far off an element may be from what it should be, squared and added up over a letter: in modules. Two letters are 2 apart at least.
pub(crate) const OFF: f32 = 0.6;

/// The same for the digits of goods, which are checked in more ways than others: by where they are turned round, and by a check digit.
const OFF_GOODS: f32 = 1.0;

/// Which sorts are looked for: each takes time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sorts {
    pub code_128: bool,
    pub goods: bool,
    pub code_39: bool,
    pub code_93: bool,
    pub codabar: bool,
    pub itf: bool,
    pub limited: bool,
    pub halves: bool,
    /// Where one begins: what it says is read as a square.
    pub pdf417: bool,
}

impl Sorts {
    pub fn of(wanted: impl Fn(Kind) -> bool) -> Self {
        let any = |kinds: &[Kind]| kinds.iter().any(|k| wanted(*k));
        Self {
            code_128: any(&[Kind::Code128, Kind::Gs1_128]),
            goods: any(&[Kind::Ean13, Kind::Ean8, Kind::UpcA, Kind::UpcE]),
            code_39: any(&[Kind::Code39]),
            code_93: any(&[Kind::Code93]),
            codabar: any(&[Kind::Codabar]),
            itf: any(&[Kind::Itf, Kind::Itf14]),
            limited: any(&[Kind::DataBarLimited]),
            halves: any(&[
                Kind::DataBar,
                Kind::DataBarStacked,
                Kind::DataBarExpanded,
                Kind::DataBarExpandedStacked,
            ]),
            pdf417: wanted(Kind::Pdf417),
        }
    }

    /// Whether there is anything to look for.
    pub fn any(&self) -> bool {
        self.whole() || self.halves || self.pdf417
    }

    /// Whether there is any that is read from one line.
    pub fn whole(&self) -> bool {
        self.code_128
            || self.goods
            || self.code_39
            || self.code_93
            || self.codabar
            || self.itf
            || self.limited
    }
}

/// The widths on a line: white at even places, black at odd ones.
#[derive(Clone, Copy)]
pub(crate) struct Line<'a>(pub &'a [f32]);

/// How well widths go with a pattern, whose bars are so much thicker than they should be.
pub(crate) fn off(
    widths: &[f32],
    module: f32,
    thick: f32,
    pattern: impl IntoIterator<Item = u8>,
) -> f32 {
    let mut thick = thick;
    let mut sum = 0.0;
    for (width, wanted) in widths.iter().zip(pattern) {
        let off = width / module - thick - f32::from(wanted);
        sum += off * off;
        thick = -thick;
    }
    sum
}

impl<'a> Line<'a> {
    pub fn part(self, from: usize, to: usize) -> &'a [f32] {
        self.0.get(from..to).unwrap_or_default()
    }

    /// How wide a module is, if a PDF417 begins with this bar: 8 modules, and seven of 1, 1, 1, 1, 1, 1, 3.
    pub fn pdf417(self, n: usize) -> Option<f32> {
        const START: [u8; 8] = [8, 1, 1, 1, 1, 1, 1, 3];
        if self.width(n) < 4.0 * self.width(n + 1) {
            return None;
        }
        let all = self.part(n, n + START.len());
        let module = all.iter().sum::<f32>() / 17.0;
        let good = all.len() == START.len() && module >= 1.0 && off(all, module, 0.0, START) < 1.2;
        good.then_some(module)
    }

    fn width(self, n: usize) -> f32 {
        self.0.get(n).copied().unwrap_or(0.0)
    }

    /// Whether there is so much white. The edge of the picture will do: many are cut out closely.
    fn is_quiet(self, n: usize, much: f32) -> bool {
        n == 0 || n + 1 == self.0.len() || self.width(n) >= much
    }

    /// The code that begins with this bar, and how many bars and spaces it has.
    pub fn code(self, n: usize, sorts: Sorts) -> Option<(Kind, String, usize)> {
        let two = self.width(n) + self.width(n + 1);
        // There is white before all of them: 7 modules at least, and the first two elements have 2 to 4.
        if two <= 0.0 || !self.is_quiet(n - 1, two) {
            return None;
        }
        let quiet = |module: f32, count: usize| {
            self.is_quiet(n - 1, 4.0 * module) && self.is_quiet(n + count, 4.0 * module)
        };
        // Of some a part looks like a whole: for them it says nothing where the picture ends.
        let ends = |module: f32, count: usize| {
            self.width(n - 1) >= 4.0 * module && self.width(n + count) >= 4.0 * module
        };
        if sorts.code_128
            && let Some((data, count, module)) = self.code_128(n)
            && quiet(module, count)
        {
            let gs1 = data.first() == Some(&None);
            let letters = data.iter().skip(usize::from(gs1));
            let text = letters.map(|l| l.unwrap_or(GS)).collect();
            let kind = if gs1 { Kind::Gs1_128 } else { Kind::Code128 };
            return Some((kind, text, count));
        }
        if sorts.goods
            && let Some((kind, mut text, mut count, module)) = self.goods(n)
            && quiet(module, count)
            && (kind != Kind::UpcE || ends(module, count))
        {
            if let Some((more, elements)) = self.beside(n + count, module) {
                text.push('+');
                text.push_str(&more);
                count += elements;
            }
            return Some((kind, text, count));
        }
        if sorts.code_39
            && let Some((text, count, module)) = self.code_39(n)
            && quiet(module, count)
        {
            return Some((Kind::Code39, text, count));
        }
        if sorts.code_93
            && let Some((text, count, module)) = self.code_93(n)
            && quiet(module, count)
        {
            return Some((Kind::Code93, text, count));
        }
        if sorts.limited
            && let Some((text, count)) = self.limited(n)
        {
            return Some((Kind::DataBarLimited, text, count));
        }
        if sorts.codabar
            && let Some((text, count, module)) = self.codabar(n)
            && quiet(module, count)
        {
            return Some((Kind::Codabar, text, count));
        }
        if !sorts.itf {
            return None;
        }
        let (text, count, module) = self.itf(n)?;
        if !ends(module, count) {
            return None;
        }
        let kind = if text.len() == 14 && right(&text) {
            Kind::Itf14
        } else {
            Kind::Itf
        };
        Some((kind, text, count))
    }

    /// Letters, None for FNC1; how many elements; how wide a module is.
    fn code_128(self, n: usize) -> Option<(Vec<Option<char>>, usize, f32)> {
        let letter = |n: usize, thick: Option<f32>, among: std::ops::Range<usize>| {
            let widths = self.part(n, n + 6);
            let module = widths.iter().sum::<f32>() / 11.0;
            if widths.len() < 6 || module < 0.8 {
                return None;
            }
            let dark = widths.iter().step_by(2).sum::<f32>() / module;
            let patterns = CODE_128
                .iter()
                .enumerate()
                .take(among.end)
                .skip(among.start);
            let one = |(value, pattern): (usize, &&[u8])| {
                let pattern = pattern.iter().take(6).map(|b| b - b'0');
                // The start tells how much too thick bars are.
                let wanted: u8 = pattern.clone().step_by(2).sum();
                let thick = thick.unwrap_or((dark - f32::from(wanted)) / 3.0);
                (value, off(widths, module, thick, pattern), thick)
            };
            let best = patterns.map(one).min_by(|a, b| a.1.total_cmp(&b.1))?;
            (best.1 < OFF && best.2.abs() < 0.6).then_some((best.0 as u8, module, best.2))
        };
        let (start, first, thick) = letter(n, None, 103..106)?;
        let mut module = first;
        let mut values = Vec::new();
        let mut at = n + 6;
        loop {
            let (value, now, _) = letter(at, Some(thick), 0..107)?;
            // Letters of one code are as wide as those beside them.
            if (now / module - 1.0).abs() > 0.3 {
                return None;
            }
            // The stop, which has a bar more.
            if value == 106 {
                break;
            }
            module = now;
            values.push(value);
            at += 6;
        }
        let check = values.pop()?;
        let sum = values
            .iter()
            .enumerate()
            .map(|(n, v)| (n + 1) * usize::from(*v));
        if (usize::from(start) + sum.sum::<usize>()) % 103 != usize::from(check) {
            return None;
        }
        Some((said_128(start, &values)?, at + 7 - n, first))
    }

    /// A digit of goods in four elements, and whether it is turned round.
    fn digit(self, n: usize, module: f32, thick: f32) -> Option<(u8, bool)> {
        let widths = self.part(n, n + 4);
        let own = widths.iter().sum::<f32>() / 7.0;
        if widths.len() < 4 || (own / module - 1.0).abs() > 0.35 {
            return None;
        }
        // On the left half they begin with a space.
        let thick = if n.is_multiple_of(2) { -thick } else { thick };
        let both = |(value, pattern): (usize, &[u8; 4])| {
            let straight = off(widths, own, thick, pattern.iter().copied());
            let turned = off(widths, own, thick, pattern.iter().rev().copied());
            [(value, false, straight), (value, true, turned)]
        };
        let all = DIGITS.iter().enumerate().flat_map(both);
        let best = all.min_by(|a, b| a.2.total_cmp(&b.2))?;
        (best.2 < OFF_GOODS).then_some((best.0 as u8, best.1))
    }

    /// EAN-13, UPC-A, EAN-8 and UPC-E.
    fn goods(self, n: usize) -> Option<(Kind, String, usize, f32)> {
        let thin = |n: usize, count: usize, module: f32, thick: f32| {
            let one = |(k, width): (usize, &f32)| {
                let thick = if (n + k).is_multiple_of(2) {
                    -thick
                } else {
                    thick
                };
                (width / module - thick - 1.0).abs() < 0.9
            };
            let widths = self.part(n, n + count);
            widths.len() == count && widths.iter().enumerate().all(one)
        };
        let begin = self.part(n, n + 3).iter().sum::<f32>() / 3.0;
        // How many elements, modules, digits before the middle and after it.
        for (elements, modules, before, after) in [(59, 95, 6, 6), (43, 67, 4, 4), (33, 51, 6, 0)] {
            let all = self.part(n, n + elements);
            let module = all.iter().sum::<f32>() / modules as f32;
            if all.len() < elements || module < 0.8 || (begin / module - 1.0).abs() > 0.5 {
                continue;
            }
            // The three thin ones it begins with tell how much too thick bars are.
            let thick = (self.width(n) + self.width(n + 2)) / 2.0 - self.width(n + 1);
            let thick = thick / 2.0 / module;
            let middle = n + 3 + before * 4;
            let end = n + elements - 3;
            let ends = if after == 0 {
                thin(middle, 6, module, thick)
            } else {
                thin(middle, 5, module, thick) && thin(end, 3, module, thick)
            };
            if thick.abs() > 0.6 || !thin(n, 3, module, thick) || !ends {
                continue;
            }
            let mut text = String::new();
            let mut turned = 0_u8;
            let places = (0..before).map(|k| n + 3 + k * 4);
            let places = places.chain((0..after).map(|k| middle + 5 + k * 4));
            let mut good = true;
            for (k, place) in places.enumerate() {
                let Some((digit, round)) = self.digit(place, module, thick) else {
                    good = false;
                    break;
                };
                text.push(char::from(b'0' + digit));
                if k < before {
                    turned = turned << 1 | u8::from(round);
                } else {
                    good &= !round;
                }
            }
            if !good {
                continue;
            }
            let first = |turned: u8| TURNED.iter().position(|t| *t == turned);
            let found = if after == 6 {
                match first(turned) {
                    Some(0) => (Kind::UpcA, text),
                    Some(first) => (Kind::Ean13, format!("{first}{text}")),
                    None => continue,
                }
            } else if after == 4 {
                if turned != 0 {
                    continue;
                }
                (Kind::Ean8, text)
            } else {
                // The digits are turned the other way round than in EAN-13, and again for those that begin with 1.
                let front = |t: u8| {
                    if t == 0b111_000 {
                        Some(0)
                    } else {
                        first(!t & 0b111_111).filter(|c| *c > 0)
                    }
                };
                let (system, check) = match (front(turned), front(!turned & 0b111_111)) {
                    (Some(check), _) => (0, check),
                    (None, Some(check)) => (1, check),
                    (None, None) => continue,
                };
                let text = format!("{system}{text}{check}");
                let whole = wide(text.get(..7)?).map(|w| format!("{w}{check}"));
                if !whole.is_some_and(|w| right(&w)) {
                    continue;
                }
                return Some((Kind::UpcE, text, elements, module));
            };
            if right(&found.1) {
                return Some((found.0, found.1, elements, module));
            }
        }
        None
    }

    /// The two or five digits right of a code of goods that ends before this space, and how many elements they have with it.
    fn beside(self, n: usize, module: f32) -> Option<(String, usize)> {
        let gap = self.width(n) / module;
        if !(5.0..14.0).contains(&gap) {
            return None;
        }
        let is = |n: usize, modules: f32| (self.width(n) / module - modules).abs() < 0.7;
        if !is(n + 1, 1.0) || !is(n + 2, 1.0) || !is(n + 3, 2.0) {
            return None;
        }
        for count in [5, 2] {
            // The space, the beginning, and each digit with the two thin ones between.
            let elements = 4 + count * 4 + (count - 1) * 2;
            // Two of five that go on outside the picture are not two.
            let quiet = if count == 2 {
                3.0 * module <= self.width(n + elements)
            } else {
                self.is_quiet(n + elements, 4.0 * module)
            };
            if !quiet {
                continue;
            }
            let one = |k: usize| {
                let at = n + 4 + k * 6;
                let between = k == 0 || is(at - 2, 1.0) && is(at - 1, 1.0);
                self.digit(at, module, 0.0).filter(|_| between)
            };
            let digits: Option<Vec<(u8, bool)>> = (0..count).map(one).collect();
            let Some(digits) = digits else {
                continue;
            };
            let turned = digits.iter().fold(0_u8, |all, d| all << 1 | u8::from(d.1));
            let value = digits
                .iter()
                .fold(0_u32, |all, d| all * 10 + u32::from(d.0));
            let good = if count == 2 {
                u32::from(turned) == value % 4
            } else {
                let sum = digits
                    .iter()
                    .enumerate()
                    .map(|(k, d)| usize::from(d.0) * if k % 2 == 0 { 3 } else { 9 });
                FIVE.get(sum.sum::<usize>() % 10) == Some(&turned)
            };
            if good {
                return Some((format!("{value:0count$}"), elements));
            }
        }
        None
    }

    /// Letters of nine modules in three bars and three spaces.
    fn code_93(self, n: usize) -> Option<(String, usize, f32)> {
        const STAR: u8 = 47;
        let letter = |n: usize| {
            let widths = self.part(n, n + 6);
            let module = widths.iter().sum::<f32>() / 9.0;
            if widths.len() < 6 || module < 0.8 {
                return None;
            }
            let dark = widths.iter().step_by(2).sum::<f32>() / module;
            let one = |(value, modules): (usize, &u16)| {
                let mut pattern = [0_u8; 6];
                let mut at = 0_usize;
                for n in (0..9).rev() {
                    // Bars are at even places.
                    if (modules >> n & 1 == 1) != at.is_multiple_of(2) {
                        at += 1;
                    }
                    if let Some(width) = pattern.get_mut(at) {
                        *width += 1;
                    }
                }
                let wanted: u8 = pattern.iter().step_by(2).sum();
                let thick = (dark - f32::from(wanted)) / 3.0;
                (value as u8, off(widths, module, thick, pattern), thick)
            };
            let best = CODE_93
                .iter()
                .enumerate()
                .map(one)
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            (best.1 < OFF && best.2.abs() < 0.6).then_some((best.0, module))
        };
        // The star: four thin ones, a wide one, a thin one.
        let begin = self.part(n, n + 6);
        let wide = begin.get(4)?;
        if begin.iter().sum::<f32>() - wide > wide * 2.0 {
            return None;
        }
        let (star, module) = letter(n)?;
        if star != STAR {
            return None;
        }
        let mut values = Vec::new();
        let mut at = n + 6;
        loop {
            let (value, now) = letter(at)?;
            if (now / module - 1.0).abs() > 0.3 {
                return None;
            }
            at += 6;
            if value == STAR {
                break;
            }
            values.push(value);
        }
        let last = values.len().checked_sub(2).filter(|l| *l > 0)?;
        let (values, checks) = values.split_at_checked(last)?;
        let (one, two) = checks_93(values);
        if checks != [one, two] {
            return None;
        }
        // One bar more ends it.
        Some((said_93(values)?, at + 1 - n, module))
    }

    /// Seven elements a letter, some of them wide. Nothing checks it: it has to be even, and to have four letters between its ends.
    fn codabar(self, n: usize) -> Option<(String, usize, f32)> {
        let letter = |n: usize| {
            let widths: [f32; 7] = self.part(n, n + 7).try_into().ok()?;
            // Bars and spaces for themselves, since bars may be too thick.
            let level = |from: usize| {
                let own = widths.iter().skip(from).step_by(2);
                let least = own.clone().copied().fold(f32::MAX, f32::min);
                let most = own.copied().fold(0.0, f32::max);
                (least, most)
            };
            let (bars, spaces) = (level(0), level(1));
            let thin = f32::midpoint(bars.0, spaces.0);
            if thin < 0.8 || bars.0 > spaces.0 * 2.2 || spaces.0 > bars.0 * 2.2 {
                return None;
            }
            let bits = widths.iter().enumerate().fold(0_u8, |all, (k, w)| {
                let (least, most) = if k.is_multiple_of(2) { bars } else { spaces };
                // Some letters have no wide bar, or no wide space.
                let level = if most > least * 1.5 {
                    f32::midpoint(least, most)
                } else {
                    f32::MAX
                };
                all << 1 | u8::from(*w > level)
            });
            let place = CODABAR.iter().position(|c| *c == bits)?;
            let most = bars.1.max(spaces.1);
            (most < thin * 4.5).then_some((place, thin))
        };
        let (first, module) = letter(n)?;
        if first < 16 {
            return None;
        }
        let mut text = String::new();
        let mut at = n;
        loop {
            let (place, thin) = letter(at)?;
            let gap = if at == n { module } else { self.width(at - 1) };
            if (thin / module - 1.0).abs() > 0.4 || !(module * 0.4..module * 4.0).contains(&gap) {
                return None;
            }
            text.push(char::from(*LETTERS_CODABAR.get(place)?));
            at += 8;
            if place >= 16 && text.len() > 1 {
                break;
            }
        }
        (text.len() >= 6).then_some((text, at - 1 - n, module))
    }

    /// DataBar Limited: a bar, 26 modules, a mark of 18 that checks, 26 modules, a space and a bar, and light of its own.
    fn limited(self, n: usize) -> Option<(String, usize)> {
        const ELEMENTS: usize = 45;
        let all = self.part(n, n + ELEMENTS);
        let module = all.iter().sum::<f32>() / 73.0;
        let is = |k: usize| (0.4..1.7).contains(&(self.width(n + k) / module));
        if all.len() < ELEMENTS || module < 0.8 || ![0, 27, 28, 43, 44].into_iter().all(is) {
            return None;
        }
        let long =
            |from: usize, count: usize| all.iter().skip(from).take(count).sum::<f32>() / module;
        if (long(1, 14) - 26.0).abs() > 1.5
            || (long(15, 14) - 18.0).abs() > 1.5
            || !self.is_quiet(n + ELEMENTS, 3.0 * module)
        {
            return None;
        }
        let left = nearest::<7>(&LIMITED, all.get(1..15)?)?;
        let right = nearest::<7>(&LIMITED, all.get(29..43)?)?;
        let check =
            databar::limited_check(databar::sum(left.1.iter().chain(&right.1).copied(), 0, 89));
        let own = all.get(15..29)?;
        let module = own.iter().sum::<f32>() / 18.0;
        let dark = own.iter().skip(1).step_by(2).sum::<f32>() / module;
        let wanted: u8 = check.iter().skip(1).step_by(2).sum();
        // Its first element is light.
        let thick = (f32::from(wanted) - dark) / 7.0;
        if thick.abs() > 0.6 || off(own, module, thick, check) > OFF * 1.5 {
            return None;
        }
        let value = u64::from(left.0) * u64::from(databar::LIMITED_EACH) + u64::from(right.0);
        let digits = format!("{value:013}");
        let check =
            check_digit(&digits).filter(|_| digits.len() == 13 && value < 2_000_000_000_000)?;
        Some((format!("01{digits}{check}"), ELEMENTS))
    }

    fn code_39(self, n: usize) -> Option<(String, usize, f32)> {
        // Nine elements, three of them wide: which letter, and how wide the thin ones are.
        let letter = |n: usize, thick: f32| {
            let mut widths: [f32; 9] = self.part(n, n + 9).try_into().ok()?;
            for (k, width) in widths.iter_mut().enumerate() {
                *width += if k.is_multiple_of(2) { -thick } else { thick };
            }
            let mut sorted = widths;
            sorted.sort_by(f32::total_cmp);
            let [_, _, _, _, _, thin, broad, _, most] = sorted;
            let usual = sorted.iter().take(6).sum::<f32>() / 6.0;
            if usual < 0.8 || broad < thin * 1.35 || most > usual * 5.0 {
                return None;
            }
            let level = f32::midpoint(thin, broad);
            let bits = widths
                .iter()
                .fold(0_u16, |all, w| all << 1 | u16::from(*w > level));
            Some((CODE_39.iter().position(|c| *c == bits)?, usual))
        };
        // The star it begins with: thin bars are the first, the third, the ninth, thin spaces the others.
        let first = self.part(n, n + 9);
        let mean =
            |places: [usize; 3]| places.iter().filter_map(|p| first.get(*p)).sum::<f32>() / 3.0;
        let thick = (mean([0, 2, 8]) - mean([3, 5, 7])) / 2.0;
        let (star, module) = letter(n, thick)?;
        if star != 43 || thick.abs() > module * 0.7 {
            return None;
        }
        let mut text = String::new();
        let mut at = n + 10;
        loop {
            let (letter, usual) = letter(at, thick)?;
            let gap = self.width(at - 1);
            if (usual / module - 1.0).abs() > 0.4 || gap > module * 6.0 {
                return None;
            }
            match LETTERS_39.get(letter) {
                Some(letter) => text.push(char::from(*letter)),
                None => break,
            }
            at += 10;
        }
        (!text.is_empty()).then_some((text, at + 9 - n, module))
    }

    fn itf(self, n: usize) -> Option<(String, usize, f32)> {
        let begin = self.part(n, n + 4);
        let module = begin.iter().sum::<f32>() / 4.0;
        let even = |widths: &[f32]| widths.iter().all(|w| (0.4..1.7).contains(&(w / module)));
        if module < 0.8 || begin.len() < 4 || !even(begin) {
            return None;
        }
        // Two of five are wide: bars and spaces for themselves, since bars may be too thick.
        let digit = |n: usize| {
            let mut widths = [0.0_f32; 5];
            for (k, width) in widths.iter_mut().enumerate() {
                *width = self.width(n + 2 * k);
            }
            let mut sorted = widths;
            sorted.sort_by(f32::total_cmp);
            let [least, _, thin, broad, most] = sorted;
            if broad < thin * 1.35
                || least < module * 0.3
                || most > module * 5.0
                || most > broad * 1.5
            {
                return None;
            }
            let level = f32::midpoint(thin, broad);
            let bits = widths
                .iter()
                .fold(0_u8, |all, w| all << 1 | u8::from(*w > level));
            let digit = TWO_OF_FIVE.iter().position(|d| *d == bits)?;
            Some((char::from(b'0' + digit as u8), sorted.iter().sum::<f32>()))
        };
        let mut text = String::new();
        let mut at = n + 4;
        let mut usual: Option<f32> = None;
        loop {
            let [broad, a, b] = *self.part(at, at + 3) else {
                return None;
            };
            if self.width(at + 3) >= 4.0 * module {
                let ends = (1.5..5.0).contains(&(broad / module)) && even(&[a, b]);
                return (ends && text.len() >= 6).then_some((text, at + 3 - n, module));
            }
            let (one, two) = (digit(at)?, digit(at + 1)?);
            let both = one.1 + two.1;
            if usual.is_some_and(|u| (both / u - 1.0).abs() > 0.3) {
                return None;
            }
            usual = Some(both);
            text.extend([one.0, two.0]);
            at += 10;
        }
    }
}

/// What the characters of Code 128 say; None for FNC1.
fn said_128(start: u8, values: &[u8]) -> Option<Vec<Option<char>>> {
    const FNC4: [u8; 2] = [101, 100];
    let mut set = start - START_A;
    let mut out = Vec::new();
    let mut shifted = false;
    // Letters above 127: the next one, or all from here on.
    let (mut high, mut all_high) = (false, false);
    for value in values {
        let now = if std::mem::take(&mut shifted) {
            1 - set
        } else {
            set
        };
        if *value == FNC1 {
            out.push(None);
            continue;
        }
        if now == 2 {
            match value {
                0..=99 => out.extend([
                    Some(char::from(b'0' + value / 10)),
                    Some(char::from(b'0' + value % 10)),
                ]),
                _ => set = 101 - value,
            }
            continue;
        }
        let letter = match (now, *value) {
            (0, 0..64) | (1, 0..96) => value + 32,
            (0, 64..96) => value - 64,
            (_, SHIFT) => {
                shifted = true;
                continue;
            }
            (now, value) if FNC4.get(usize::from(now)) == Some(&value) => {
                if high {
                    all_high = !all_high;
                }
                high = !high;
                continue;
            }
            (_, 99..=101) => {
                set = 101 - value;
                continue;
            }
            _ => continue,
        };
        let above = std::mem::take(&mut high) != all_high;
        out.push(Some(char::from(if above { letter + 128 } else { letter })));
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linear::of_128;

    #[test]
    fn code_128_says_what_was_written() {
        for text in [
            "HU 4711",
            "a\u{1}B\u{7f}`\u{1f}",
            "12345",
            "1234567890",
            "x12345678y",
            " ",
        ] {
            let data: Vec<Option<u8>> = [None].into_iter().chain(text.bytes().map(Some)).collect();
            let bars = of_128(&data, String::new()).bars;
            let mut widths = vec![40.0];
            for dark in bars.chunk_by(|a, b| a == b) {
                widths.push(dark.len() as f32 * 2.0);
            }
            widths.push(40.0);
            let (said, count, module) = Line(&widths).code_128(1).unwrap();
            assert_eq!(said.first(), Some(&None));
            assert_eq!(said.iter().flatten().collect::<String>(), text);
            assert_eq!((count, module), (widths.len() - 2, 2.0));
        }
        // Letters above 127, one by one and all from here on.
        assert_eq!(
            said_128(104, &[100, 38, 38]),
            Some(vec![Some('Æ'), Some('F')])
        );
        let latched = said_128(104, &[100, 100, 38, 38, 100, 38, 100, 100, 38]).unwrap();
        assert_eq!(latched.into_iter().flatten().collect::<String>(), "ÆÆFF");
    }
}
