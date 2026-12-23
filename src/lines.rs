//! Barcodes of bars found in pictures: lines are laid over the picture in many directions, and what several of them say alike is there.

use std::f32::consts::PI;

use crate::bars::{Line, Sorts};
use crate::code::Kind;
use crate::databar_read::{Halves, Whole};
use crate::picture::Grey;

/// Directions in half a turn. A line is at most half of the way between two away from any code.
const DIRECTIONS: usize = 16;

/// Lines over the shorter side of the picture.
const LINES: usize = 200;

/// Places where something was read, at most: a picture made of nothing but barcodes has fewer.
const PLACES: usize = 500;

/// How many times the noise a change is at least.
const NOISE: i32 = 5;

/// Bars and spaces of the shortest: a row of DataBar without its ends. Others have 27.
const SHORTEST: usize = 21;

/// Votes of what is sure for other reasons.
const SURE: u32 = 10;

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
    /// What was put together from finders: from the first to the last, and the characters beside them.
    fn of(whole: Whole) -> Option<Self> {
        let along = whole.along;
        let mut place = Self {
            kind: whole.kind,
            text: whole.text,
            votes: SURE,
            along,
            area: [f32::MAX, f32::MIN, f32::MAX, f32::MIN],
        };
        // 25 modules on both sides, and a line's width above and below.
        let (x, y) = (along.0 * 25.0 * whole.module, along.1 * 25.0 * whole.module);
        for at in &whole.at {
            place.add((at.0 - x, at.1 - y));
            place.add((at.0 + x, at.1 + y));
        }
        (!whole.at.is_empty()).then_some(place)
    }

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

    /// The corners of what was read: around it all lines went.
    pub fn corners(&self) -> [(f32, f32); 4] {
        let [from, to, up, down] = self.area;
        let (dx, dy) = self.along;
        [(from, up), (to, up), (to, down), (from, down)]
            .map(|(along, across)| (along * dx - across * dy, along * dy + across * dx))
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
            Kind::Code128 | Kind::Gs1_128 | Kind::Ean13 | Kind::UpcA | Kind::Code93 => false,
            Kind::DataBarLimited => false,
            Kind::Code39 => self.text.len() < 4,
            _ => true,
        }
    }

    fn is_sure(&self) -> bool {
        self.votes
            >= match self.kind {
                Kind::UpcE => 8,
                _ if self.is_weak() => 4,
                Kind::Ean13 | Kind::UpcA => 3,
                _ => 2,
            }
    }
}

/// Where a line goes into a PDF417, in which direction, and how wide a module is there.
#[derive(Clone, Copy)]
struct Start {
    at: (f32, f32),
    along: (f32, f32),
    module: f32,
}

impl Start {
    /// Whether both may be on one left edge, which is less than an eighth of a turn away from upright on the lines.
    fn is_beside(&self, other: &Self) -> bool {
        let (dx, dy) = other.along;
        let (x, y) = (self.at.0 - other.at.0, self.at.1 - other.at.1);
        let (along, across) = (x * dx + y * dy, y * dx - x * dy);
        let same = self.along.0 * dx + self.along.1 * dy > 0.8;
        same && along.abs() < across.abs() * 0.5 + 3.0 * other.module && {
            let times = self.module / other.module;
            (0.6..1.6).contains(&times)
        }
    }
}

/// The direction of the rows, sine and cosine, whose left edge goes through these; none if they do not lie on one.
fn edge(starts: Vec<Start>) -> Option<(f32, f32)> {
    if starts.len() < 6 {
        return None;
    }
    let count = starts.len() as f32;
    let mean = |of: &dyn Fn(&Start) -> f32| starts.iter().map(of).sum::<f32>() / count;
    let (x, y) = (mean(&|s| s.at.0), mean(&|s| s.at.1));
    let xx = mean(&|s| (s.at.0 - x).powi(2));
    let yy = mean(&|s| (s.at.1 - y).powi(2));
    let xy = mean(&|s| (s.at.0 - x) * (s.at.1 - y));
    // It goes where the points lie farthest apart; the rows stand upright on it.
    let (sin, cos) = ((2.0 * xy).atan2(xx - yy) / 2.0 + PI / 2.0).sin_cos();
    let (dx, dy) = (mean(&|s| s.along.0), mean(&|s| s.along.1));
    let forward = cos * dx + sin * dy;
    // How far they are from it, and along it.
    let off = xx * cos * cos + yy * sin * sin + 2.0 * xy * sin * cos;
    let long = xx + yy - off;
    let module = mean(&|s| s.module);
    let good = off.max(0.0).sqrt() < module && long.sqrt() > 1.5 * module && forward.abs() > 0.8;
    good.then_some(if forward < 0.0 {
        (-sin, -cos)
    } else {
        (sin, cos)
    })
}

/// Lays lines over pictures.
pub(crate) struct Lines {
    sorts: Sorts,
    places: Vec<Place>,
    halves: Halves,
    /// Where lines go into a PDF417, and in which direction.
    starts: Vec<Start>,
    /// Whether small changes count: blurred and dark codes are read by it, noisy ones without.
    fine: bool,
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
    pub fn new(sorts: Sorts) -> Self {
        Self {
            sorts,
            places: Vec::new(),
            halves: Halves::default(),
            starts: Vec::new(),
            fine: false,
            light: Vec::new(),
            peaks: Vec::new(),
            edges: Vec::new(),
            widths: Vec::new(),
        }
    }

    /// Whether something was read that is sure.
    pub fn any(&self) -> bool {
        self.places.iter().any(Place::is_sure) || !self.halves.done().is_empty()
    }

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
                self.fine = n % 2 == 0;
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
        // A twentieth of black to white, or a fortieth.
        let (part, most, least) = if self.fine { (6, 12, 32) } else { (3, 4, 64) };
        let mut steps = [0_u32; 256];
        for [a, b] in self.light.array_windows::<2>() {
            // Those above are the edges of bars.
            if let Some(count) = steps.get_mut(a.abs_diff(*b) as usize) {
                *count += 1;
            }
        }
        // The part of the dots that differ least from the next ones: where there are no edges.
        let mut left = self.light.len() as u32 / part;
        let noise = steps.iter().position(|count| {
            left = left.saturating_sub(*count);
            left == 0
        });
        let (high, low) = (self.light.iter().max(), self.light.iter().min());
        let all = high.zip(low).map_or(0, |(h, l)| h - l);
        (noise.unwrap_or(255) as i32 * NOISE)
            .min(all / most)
            .max(least)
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
        let share = if self.fine { 7 } else { 5 };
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
                change = ((high.1 - low.1) / share).max(least);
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
        // Too few for any code.
        if self.peaks.len() + 2 < SHORTEST {
            return;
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
            // It begins on one side of the level: the first dot on the other is behind the edge.
            let crossing = if a < b {
                let level = level.ceil() as i32;
                part.iter().position(|q| *q >= level)
            } else {
                let level = level.floor() as i32;
                part.iter().position(|q| *q <= level)
            };
            let at = crossing.unwrap_or(0).saturating_sub(1);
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
        if self.widths.len() < SHORTEST {
            return;
        }
        let all = self.light.len() as f32;
        let place = |t: f32| ((start.0 + t * dx) * times, (start.1 + t * dy) * times);
        let mut found: Vec<(Kind, String, f32, f32)> = Vec::new();
        for back in [false, true] {
            if back {
                self.widths.reverse();
            }
            let line = Line(&self.widths);
            if self.sorts.halves {
                self.halves
                    .look(line, |t| place(if back { all - t } else { t }));
            }
            if self.sorts.pdf417 && self.starts.len() < PLACES {
                let sign = if back { -1.0 } else { 1.0 };
                let mut at = 0.0;
                for (n, pair) in self.widths.as_chunks::<2>().0.iter().enumerate() {
                    at += pair[0];
                    if let Some(module) = line.pdf417(2 * n + 1) {
                        self.starts.push(Start {
                            at: place(if back { all - at } else { at }),
                            along: (sign * dx, sign * dy),
                            module: module * times,
                        });
                    }
                    at += pair[1];
                }
            }
            if !self.sorts.whole() {
                continue;
            }
            let mut n = 1;
            let (mut at, mut counted) = (0.0, 0);
            while n + 24 < self.widths.len() {
                if let Some((kind, text, count)) = line.code(n, self.sorts) {
                    let sum = |from: usize, to: usize| -> f32 { line.part(from, to).iter().sum() };
                    at += sum(counted, n);
                    let to = at + sum(n, n + count);
                    counted = n;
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
            self.vote(kind, text, place(from), place(to));
        }
    }

    /// How the PDF417 are turned that were seen since the last time and do not lie along the rows, in radians, three at most.
    pub fn turned(&mut self) -> Vec<f32> {
        let mut left = std::mem::take(&mut self.starts);
        let mut out = Vec::new();
        while let Some(first) = left.first().copied()
            && out.len() < 3
        {
            // Lines in about the same direction go into the same one, through its left edge.
            let (near, far) = left.into_iter().partition(|s| s.is_beside(&first));
            left = far;
            let turned = edge(near).filter(|(sin, cos)| sin.abs().min(cos.abs()) > 0.03);
            out.extend(turned.map(|(sin, cos)| sin.atan2(cos)));
        }
        out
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
    pub fn done(self) -> Vec<Place> {
        let mut places = self.places;
        for whole in self.halves.done() {
            places.extend(Place::of(whole));
        }
        places.retain(Place::is_sure);
        // Lines that miss the digits beside goods read the goods alone.
        let more: Vec<(String, (f32, f32))> = places
            .iter()
            .filter_map(|p| Some((p.text.split_once('+')?.0.to_owned(), p.middle())))
            .collect();
        places.retain(|p| {
            let is_goods = matches!(p.kind, Kind::Ean13 | Kind::Ean8 | Kind::UpcA | Kind::UpcE);
            !is_goods
                || !more
                    .iter()
                    .any(|(text, at)| *text == p.text && p.holds(*at, 0.5))
        });
        places.sort_by_key(|p| (p.is_weak(), std::cmp::Reverse(p.votes)));
        let mut out: Vec<Place> = Vec::new();
        for place in places {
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
