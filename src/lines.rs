//! Barcodes of bars found in pictures: lines are laid over the picture in many directions, and what several of them say alike is there.

use std::f32::consts::PI;

use crate::code::Kind;
use crate::gs1::{GS, right};
use crate::linear::{
    CODE_39, CODE_128, DIGITS, FNC1, LETTERS_39, SHIFT, START_A, TURNED, TWO_OF_FIVE, wide,
};
use crate::picture::Grey;

/// Directions in half a turn. A line is at most half of the way between two away from any code.
const DIRECTIONS: usize = 16;

/// Lines over the shorter side of the picture.
const LINES: usize = 200;

/// Places where something was read, at most: a picture made of nothing but barcodes has fewer.
const PLACES: usize = 500;

/// How many times the noise a change is at least.
const NOISE: i32 = 5;

/// How far off an element may be from what it should be, squared and added up over a letter: in modules. Two letters are 2 apart at least.
const OFF: f32 = 0.6;

/// Something read by one or more lines.
pub(crate) struct Place {
    pub kind: Kind,
    pub text: String,
    /// How many lines said so.
    pub votes: u32,
    /// The direction of the first line, and what of the picture it was read on: along it from, to, and across it from, to.
    along: (f32, f32),
    area: [f32; 4],
}

impl Place {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = self.along;
        (x * dx + y * dy, y * dx - x * dy)
    }

    /// Whether a point is on it, or this much of its length beside it.
    fn holds(&self, (x, y): (f32, f32), beside: f32) -> bool {
        let (along, across) = self.at(x, y);
        let [from, to, up, down] = self.area;
        let more = (to - from) * beside;
        from - more <= along && along <= to + more && up - more <= across && across <= down + more
    }

    fn add(&mut self, (x, y): (f32, f32)) {
        let (along, across) = self.at(x, y);
        let [from, to, up, down] = self.area;
        self.area = [
            from.min(along),
            to.max(along),
            up.min(across),
            down.max(across),
        ];
    }

    pub fn middle(&self) -> (f32, f32) {
        let [from, to, up, down] = self.area;
        let (along, across) = (f32::midpoint(from, to), f32::midpoint(up, down));
        let (dx, dy) = self.along;
        (along * dx - across * dy, along * dy + across * dx)
    }

    /// Sorts that say little about whether they are right: they are easily seen where nothing is.
    fn is_weak(&self) -> bool {
        match self.kind {
            Kind::Code128 | Kind::Gs1_128 | Kind::Ean13 | Kind::UpcA => false,
            Kind::Code39 => self.text.len() < 4,
            _ => true,
        }
    }

    fn is_sure(&self) -> bool {
        self.votes >= if self.is_weak() { 4 } else { 2 }
    }
}

/// Lays lines over pictures.
#[derive(Default)]
pub(crate) struct Lines {
    places: Vec<Place>,
    /// How bright the line is, dot by dot.
    light: Vec<i32>,
    /// Where it is brightest and darkest, by turns.
    peaks: Vec<(usize, i32)>,
    /// Where it goes from one to the other.
    edges: Vec<f32>,
    /// How wide what lies between is: white, black, ..., white.
    widths: Vec<f32>,
}

impl Lines {
    /// Looks at a picture that is so many times smaller than the first.
    pub fn look(&mut self, picture: &Grey, times: f32) {
        let (width, height) = (picture.width as f32, picture.height as f32);
        if picture.width < 8 || picture.height < 5 {
            return;
        }
        let apart = (picture.width.min(picture.height) / LINES).max(2) as f32;
        for direction in 0..DIRECTIONS {
            let (dy, dx) = (PI * direction as f32 / DIRECTIONS as f32).sin_cos();
            // How far from the middle the outermost line is.
            let far = (width * dy.abs() + height * dx.abs()) / 2.0;
            let count = (far / apart) as i32;
            for n in -count..=count {
                let away = n as f32 * apart;
                let middle = (width / 2.0 - away * dy, height / 2.0 + away * dx);
                let Some((from, to)) = inside(middle, (dx, dy), (width, height)) else {
                    continue;
                };
                let start = (middle.0 + from * dx, middle.1 + from * dy);
                self.sample(picture, start, (dx, dy), (to - from) as usize);
                self.measure();
                self.read(start, (dx, dy), times);
            }
        }
    }

    /// Five lines beside each other, added up: less noise.
    fn sample(&mut self, picture: &Grey, start: (f32, f32), (dx, dy): (f32, f32), count: usize) {
        const ONE: f32 = 65536.0;
        self.light.clear();
        let fixed = |n: f32| (n * ONE) as i64;
        let (dx, dy, x, y) = (fixed(dx), fixed(dy), fixed(start.0), fixed(start.1));
        let width = picture.width as i64;
        let dot = |x: i64, y: i64| {
            let at = (y >> 16) * width + (x >> 16);
            picture
                .dots
                .get(at as usize)
                .copied()
                .map_or(255, i32::from)
        };
        self.light.extend((0..count as i64).map(|n| {
            let (x, y) = (x + n * dx, y + n * dy);
            let near = dot(x - dy, y + dx) + dot(x + dy, y - dx);
            let far = dot(x - 2 * dy, y + 2 * dx) + dot(x + 2 * dy, y - 2 * dx);
            dot(x, y) + near + far
        }));
    }

    /// What counts as a change at least: more than the noise there is.
    fn least(&self) -> i32 {
        /// A twentieth of black to white.
        const LEAST: i32 = 64;
        let mut steps = [0_u32; 256];
        for [a, b] in self.light.array_windows::<2>() {
            // Those above are the edges of bars.
            if let Some(count) = steps.get_mut(a.abs_diff(*b) as usize) {
                *count += 1;
            }
        }
        // The third of the dots that differ least from the next ones: where there are no edges.
        let mut left = self.light.len() as u32 / 3;
        let noise = steps.iter().position(|count| {
            left = left.saturating_sub(*count);
            left == 0
        });
        let (high, low) = (self.light.iter().max(), self.light.iter().min());
        let all = high.zip(low).map_or(0, |(h, l)| h - l);
        (noise.unwrap_or(255) as i32 * NOISE)
            .min(all / 4)
            .max(LEAST)
    }

    /// From light and dark to widths.
    fn measure(&mut self) {
        self.peaks.clear();
        self.edges.clear();
        self.widths.clear();
        let Some(first) = self.light.first() else {
            return;
        };
        // The brightest and the darkest since the last turn; which of them it goes to is not known at first.
        let (mut high, mut low) = ((0, *first), (0, *first));
        let mut up = None;
        let least = self.least();
        let mut change = least;
        for (n, light) in self.light.iter().enumerate() {
            change = (change - (change >> 7)).max(least);
            if *light > high.1 {
                high = (n, *light);
            }
            if *light < low.1 {
                low = (n, *light);
            }
            let falls = up != Some(false) && high.1 - light > change;
            let rises = up != Some(true) && light - low.1 > change;
            if falls || rises {
                let peak = if falls { high } else { low };
                change = ((high.1 - low.1) / 5).max(least);
                self.peaks.push(peak);
                up = Some(rises);
                (high, low) = ((n, *light), (n, *light));
            }
        }
        match up {
            Some(true) => self.peaks.push(high),
            Some(false) => self.peaks.push(low),
            None => return,
        }
        // A blurred thin bar is not as dark as a thick one: its edge lies between the middle of its own height and that of all around.
        for (n, pair) in self.peaks.array_windows::<2>().enumerate() {
            let [(from, a), (to, b)] = *pair;
            let around = self
                .peaks
                .get(n.saturating_sub(5)..(n + 7).min(self.peaks.len()));
            let around = around.unwrap_or_default().iter().map(|p| p.1);
            let all = (around.clone().max().unwrap_or(a) + around.min().unwrap_or(b)) as f32 / 2.0;
            let (low, high) = (a.min(b) as f32, a.max(b) as f32);
            let edge = 0.2 * (high - low);
            let level = f32::midpoint(f32::midpoint(low, high), all).clamp(low + edge, high - edge);
            let part = self.light.get(from..=to).unwrap_or_default();
            let crossing = part.array_windows::<2>().position(|[p, q]| {
                let (p, q) = (*p as f32, *q as f32);
                if a < b {
                    q >= level
                } else {
                    q <= level && p >= level
                }
            });
            let at = crossing.unwrap_or(0);
            let value = |n: usize| part.get(n).copied().unwrap_or(0) as f32;
            let (p, q) = (value(at), value(at + 1));
            let share = if p == q {
                0.5
            } else {
                ((level - p) / (q - p)).clamp(0.0, 1.0)
            };
            self.edges.push((from + at) as f32 + share);
        }
        // White first and last, if need be without any width.
        let mut last = 0.0;
        if self.peaks.first().map(|p| p.1) < self.peaks.get(1).map(|p| p.1) {
            self.widths.push(0.0);
        }
        for edge in &self.edges {
            self.widths.push(edge - last);
            last = *edge;
        }
        self.widths.push(self.light.len() as f32 - last);
        if self.widths.len().is_multiple_of(2) {
            self.widths.push(0.0);
        }
    }

    /// Looks for codes from every bar on, there and back.
    fn read(&mut self, start: (f32, f32), (dx, dy): (f32, f32), times: f32) {
        // The shortest has 27 bars and spaces.
        if self.widths.len() < 27 {
            return;
        }
        let mut found: Vec<(Kind, String, f32, f32)> = Vec::new();
        for back in [false, true] {
            if back {
                self.widths.reverse();
            }
            let line = Line(&self.widths);
            let mut n = 1;
            let (mut at, mut counted) = (0.0, 0);
            while n + 24 < self.widths.len() {
                if let Some((kind, text, count)) = line.code(n) {
                    let sum = |from: usize, to: usize| -> f32 { line.part(from, to).iter().sum() };
                    at += sum(counted, n);
                    let to = at + sum(n, n + count);
                    counted = n;
                    let all = self.light.len() as f32;
                    found.push(if back {
                        (kind, text, all - to, all - at)
                    } else {
                        (kind, text, at, to)
                    });
                    n += count + 1;
                } else {
                    n += 2;
                }
            }
        }
        for (kind, text, from, to) in found {
            let point = |t: f32| ((start.0 + t * dx) * times, (start.1 + t * dy) * times);
            self.vote(kind, text, point(from), point(to));
        }
    }

    fn vote(&mut self, kind: Kind, text: String, from: (f32, f32), to: (f32, f32)) {
        let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
        let same = |p: &&mut Place| p.kind == kind && p.text == text && p.holds(middle, 0.5);
        if let Some(place) = self.places.iter_mut().find(same) {
            place.votes += 1;
            place.add(from);
            place.add(to);
            return;
        }
        if self.places.len() >= PLACES {
            return;
        }
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = dx.hypot(dy).max(1.0);
        let mut place = Place {
            kind,
            text,
            votes: 1,
            along: (dx / long, dy / long),
            area: [f32::MAX, f32::MIN, f32::MAX, f32::MIN],
        };
        place.add(from);
        place.add(to);
        self.places.push(place);
    }

    /// What is there, from the top down. Not what stands on something else that more lines have read.
    pub fn done(mut self) -> Vec<Place> {
        self.places.retain(Place::is_sure);
        self.places
            .sort_by_key(|p| (p.is_weak(), std::cmp::Reverse(p.votes)));
        let mut out: Vec<Place> = Vec::new();
        for place in self.places {
            let over = |other: &Place| {
                let much = if place.is_weak() { 1 } else { 5 };
                other.holds(place.middle(), 0.0) && other.votes >= place.votes * much
            };
            if !out.iter().any(over) {
                out.push(place);
            }
        }
        out
    }
}

/// From where to where a line through a point is inside a picture, two dots from its edge.
fn inside(at: (f32, f32), along: (f32, f32), size: (f32, f32)) -> Option<(f32, f32)> {
    let (mut from, mut to) = (f32::MIN, f32::MAX);
    for (at, along, size) in [(at.0, along.0, size.0), (at.1, along.1, size.1)] {
        let (low, high) = (2.01, size - 2.01);
        if along.abs() < 1e-4 {
            if at < low || at > high {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - at) / along, (high - at) / along);
        from = from.max(a.min(b));
        to = to.min(a.max(b));
    }
    (to - from >= 8.0).then_some((from, to))
}

/// The widths on a line: white at even places, black at odd ones.
#[derive(Clone, Copy)]
struct Line<'a>(&'a [f32]);

/// How well widths go with a pattern, whose bars are so much thicker than they should be.
fn off(widths: &[f32], module: f32, thick: f32, pattern: impl IntoIterator<Item = u8>) -> f32 {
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
    fn part(self, from: usize, to: usize) -> &'a [f32] {
        self.0.get(from..to).unwrap_or_default()
    }

    fn width(self, n: usize) -> f32 {
        self.0.get(n).copied().unwrap_or(0.0)
    }

    /// Whether there is so much white. The edge of the picture will do: many are cut out closely.
    fn is_quiet(self, n: usize, much: f32) -> bool {
        n == 0 || n + 1 == self.0.len() || self.width(n) >= much
    }

    /// The code that begins with this bar, and how many bars and spaces it has.
    fn code(self, n: usize) -> Option<(Kind, String, usize)> {
        let two = self.width(n) + self.width(n + 1);
        // There is white before all of them: 7 modules at least, and the first two elements have 2 to 4.
        if two <= 0.0 || !self.is_quiet(n - 1, two) {
            return None;
        }
        let quiet = |module: f32, count: usize| {
            self.is_quiet(n - 1, 4.0 * module) && self.is_quiet(n + count, 4.0 * module)
        };
        if let Some((data, count, module)) = self.code_128(n)
            && quiet(module, count)
        {
            let gs1 = data.first() == Some(&None);
            let letters = data.iter().skip(usize::from(gs1));
            let text = letters.map(|l| l.unwrap_or(GS)).collect();
            let kind = if gs1 { Kind::Gs1_128 } else { Kind::Code128 };
            return Some((kind, text, count));
        }
        if let Some((kind, text, count, module)) = self.goods(n)
            && quiet(module, count)
        {
            return Some((kind, text, count));
        }
        if let Some((text, count, module)) = self.code_39(n)
            && quiet(module, count)
        {
            return Some((Kind::Code39, text, count));
        }
        let (text, count, module) = self.itf(n)?;
        // Of these a part looks like a whole: where the picture ends says nothing.
        let quiet = |n: usize| self.width(n) >= 4.0 * module;
        if !quiet(n - 1) || !quiet(n + count) {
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
        (best.2 < OFF).then_some((best.0 as u8, best.1))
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
                (width / module - thick - 1.0).abs() < 0.6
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
