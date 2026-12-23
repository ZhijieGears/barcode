//! Aztec found in pictures: the rings in the middle, how the symbol lies around them, and its modules. What they say is read by `rxing`.

use rxing::aztec::decoder;
use rxing::common::BitMatrix;
use rxing::common::reedsolomon::{PredefinedGenericGF, ReedSolomonDecoder};

use crate::aztec::{bits_of, places, side, word_of};

/// Rings looked at in one picture, at most, and how many places may look like some.
const EYES: usize = 12;
const PLACES: usize = 300;

/// Modules asked for one try to lay the grid, about.
const ASKED: usize = 3000;

/// What the symbols in a picture say, and their corners.
pub(crate) fn aztec(
    dark: &BitMatrix,
    width: usize,
    height: usize,
) -> Vec<(String, [(f32, f32); 4])> {
    let mut out: Vec<(String, [(f32, f32); 4])> = Vec::new();
    for corners in eyes(dark, width, height) {
        if let Some(found) = one(dark, corners)
            && !out.iter().any(|f| f.1 == found.1)
        {
            out.push(found);
        }
    }
    out
}

fn one(dark: &BitMatrix, corners: [(f32, f32); 4]) -> Option<(String, [(f32, f32); 4])> {
    let mut grid = Grid {
        dark,
        corners,
        far: 3.5,
    };
    // The rings are known: they tell how the symbol lies.
    grid.grow(4.5);
    let (small, turned, layers, words) = grid.sign(true).or_else(|| {
        grid.grow(5.5);
        grid.grow(6.5);
        grid.sign(false)
    })?;
    let side = side(small, layers);
    let half = side as f32 / 2.0;
    while grid.far < half {
        grid.grow((grid.far * 1.3).min(half));
    }
    let map = grid.map();
    let middle = (side / 2) as i32;
    let one = |at: usize| {
        let (x, y) = ((at % side) as i32 - middle, (at / side) as i32 - middle);
        let (across, down) = turn((x, y), turned);
        grid.is_dark(&map, across as f32, down as f32)
    };
    let all: Vec<bool> = places(small, layers).into_iter().map(one).collect();
    let long = word_of(layers);
    let mut said: Vec<i32> = all
        .get(bits_of(small, layers) % long..)?
        .chunks(long)
        .map(|word| word.iter().fold(0, |all, bit| all << 1 | i32::from(*bit)))
        .collect();
    let field = match long {
        6 => PredefinedGenericGF::AztecData6,
        8 => PredefinedGenericGF::AztecData8,
        10 => PredefinedGenericGF::AztecData10,
        _ => PredefinedGenericGF::AztecData12,
    };
    let checks = said.len().checked_sub(words).filter(|c| *c > 0)?;
    let field = ReedSolomonDecoder::new(field.into());
    field.decode(&mut said, checks as i32).ok()?;
    let mut bits = Vec::new();
    for word in said.iter().take(words) {
        // None is written with the same bits only: that is a plain area.
        if *word == 0 || *word == (1 << long) - 1 {
            return None;
        }
        // One of the same bits only has another at its end, which says nothing.
        let same = *word == 1 || *word == (1 << long) - 2;
        bits.extend((usize::from(same)..long).rev().map(|n| word >> n & 1 == 1));
    }
    let text = decoder::highLevelDecode(&bits).ok()?;
    Some((text, grid.corners))
}

/// One of the eight ways a square may lie: by quarters, and seen from behind.
const fn turn((x, y): (i32, i32), way: usize) -> (i32, i32) {
    let x = if way >= 4 { -x } else { x };
    match way % 4 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
}

/// Where modules lie in the picture.
struct Grid<'a> {
    dark: &'a BitMatrix,
    /// The corners of the square around the middle whose sides are so many modules away from it: from the first clockwise or not.
    corners: [(f32, f32); 4],
    far: f32,
}

/// How a square becomes the four corners a camera sees.
struct Map([f32; 8]);

impl Map {
    fn new([a, b, c, d]: [(f32, f32); 4]) -> Self {
        let (ex, ey) = (a.0 - b.0 + c.0 - d.0, a.1 - b.1 + c.1 - d.1);
        let (ux, uy) = (b.0 - c.0, b.1 - c.1);
        let (vx, vy) = (d.0 - c.0, d.1 - c.1);
        let all = ux * vy - vx * uy;
        let (g, h) = if all.abs() < 1e-3 {
            (0.0, 0.0)
        } else {
            ((ex * vy - vx * ey) / all, (ux * ey - ex * uy) / all)
        };
        Self([
            b.0 - a.0 + g * b.0,
            d.0 - a.0 + h * d.0,
            a.0,
            b.1 - a.1 + g * b.1,
            d.1 - a.1 + h * d.1,
            a.1,
            g,
            h,
        ])
    }

    /// A point of the square from 0 to 1.
    fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let [a, b, c, d, e, f, g, h] = self.0;
        let under = g * u + h * v + 1.0;
        // Behind the camera.
        if under < 0.05 {
            return (-1.0, -1.0);
        }
        ((a * u + b * v + c) / under, (d * u + e * v + f) / under)
    }
}

impl Grid<'_> {
    fn map(&self) -> Map {
        Map::new(self.corners)
    }

    fn place(&self, map: &Map, x: f32, y: f32) -> (f32, f32) {
        let part = |n: f32| (n / self.far + 1.0) / 2.0;
        map.at(part(x), part(y))
    }

    fn is_dark(&self, map: &Map, x: f32, y: f32) -> bool {
        let (x, y) = self.place(map, x, y);
        x >= 0.0 && y >= 0.0 && self.dark.try_get(x as u32, y as u32) == Some(true)
    }

    /// How many modules look the same around their middles as there: most of them where the grid lies right.
    fn fits(&self) -> usize {
        let map = self.map();
        let far = (self.far - 0.5) as i32;
        let each = (((2 * far + 1).pow(2) as usize) / ASKED).max(1);
        let all = (-far..=far).flat_map(|y| (-far..=far).map(move |x| (x as f32, y as f32)));
        let one = |(x, y): (f32, f32)| {
            let middle = self.is_dark(&map, x, y);
            let around = [(-0.25, -0.25), (0.25, -0.25), (0.25, 0.25), (-0.25, 0.25)];
            let same = |(dx, dy): &(f32, f32)| self.is_dark(&map, x + dx, y + dy) == middle;
            around.iter().filter(|a| same(a)).count()
        };
        all.step_by(each).map(one).sum()
    }

    /// Goes on to a larger square, and moves its corners to where it lies best.
    fn grow(&mut self, far: f32) {
        let map = self.map();
        let corners = [(-far, -far), (far, -far), (far, far), (-far, far)];
        self.corners = corners.map(|(x, y)| self.place(&map, x, y));
        self.far = far;
        let [a, b, ..] = self.corners;
        let module = (a.0 - b.0).hypot(a.1 - b.1) / 2.0 / far;
        let mut best = self.fits();
        for step in [0.6, 0.3, 0.15] {
            for n in 0..4 {
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    let before = self.corners;
                    if let Some(corner) = self.corners.get_mut(n) {
                        corner.0 += dx * step * module;
                        corner.1 += dy * step * module;
                    }
                    let now = self.fits();
                    if now > best {
                        best = now;
                    } else {
                        self.corners = before;
                    }
                }
            }
        }
    }

    /// What is written around the rings: how the symbol is turned, how many layers it has, how many words.
    fn sign(&self, small: bool) -> Option<(bool, usize, usize, usize)> {
        let map = self.map();
        let ring = if small { 5 } else { 7 };
        let dark = |x: i32, y: i32, way: usize| {
            let (x, y) = turn((x, y), way);
            self.is_dark(&map, x as f32, y as f32)
        };
        // Three modules at each corner say how it is turned.
        let wrong = |way: usize| {
            let corner = |(right, below): (bool, bool)| {
                let (x, y) = (
                    if right { ring } else { -ring },
                    if below { ring } else { -ring },
                );
                let (along, up) = (if right { -1 } else { 1 }, if below { -1 } else { 1 });
                [(x, y), (x + along, y), (x, y + up)].map(|(x, y)| dark(x, y, way))
            };
            let seen = [(false, false), (true, false), (true, true), (false, true)].map(corner);
            let wanted = [
                [true; 3],
                [true, false, true],
                [false, false, true],
                [false; 3],
            ];
            let pairs = seen.iter().flatten().zip(wanted.iter().flatten());
            pairs.filter(|(a, b)| a != b).count()
        };
        let way = (0..8)
            .min_by_key(|way| wrong(*way))
            .filter(|way| wrong(*way) < 3)?;
        let long = if small { 7 } else { 10 };
        let bit = |n: usize| {
            let (edge, at) = (n / long, n % long);
            let from = -ring + 2 + at as i32 + i32::from(!small && at >= 5);
            match edge {
                0 => dark(from, -ring, way),
                1 => dark(ring, from, way),
                2 => dark(-from, ring, way),
                _ => dark(-ring, -from, way),
            }
        };
        let four = |k: usize| (0..4).fold(0_i32, |all, n| all << 1 | i32::from(bit(k * 4 + n)));
        let mut fours: Vec<i32> = (0..long).map(four).collect();
        let checks = if small { 5 } else { 6 };
        let field = ReedSolomonDecoder::new(PredefinedGenericGF::AztecParam.into());
        field.decode(&mut fours, checks).ok()?;
        let said = fours
            .iter()
            .take(long - checks as usize)
            .fold(0, |all, f| all << 4 | *f as usize);
        let bits = if small { 6 } else { 11 };
        let (layers, words) = ((said >> bits) + 1, (said & ((1 << bits) - 1)) + 1);
        Some((small, way, layers, words))
    }
}

/// The corners of the light ring around the dark one in the middle, seven modules wide.
fn ring(dark: &BitMatrix, (x, y, module): (f32, f32, f32)) -> Option<[(f32, f32); 4]> {
    let long = module * 9.0;
    // From the middle to the right: dark, light, dark, and then it.
    let mut at = x as i64;
    let row = y as i64;
    let get = |x: i64| dark.try_get(x as u32, row as u32);
    for wanted in [true, false, true] {
        while get(at)? == wanted {
            at += 1;
        }
    }
    let side = (long * 2.0) as i64 + 1;
    let (left, top) = (x as i64 - side / 2, row - side / 2);
    let mut seen = vec![false; (side * side) as usize];
    let mut next = vec![(at, row)];
    let mut all: Vec<(f32, f32)> = Vec::new();
    while let Some((x, y)) = next.pop() {
        // One that goes that far is none: something else is beside it.
        if x <= left || y <= top || x >= left + side || y >= top + side {
            return None;
        }
        let spot = seen.get_mut(((y - top) * side + x - left) as usize)?;
        let light = u32::try_from(x)
            .ok()
            .zip(u32::try_from(y).ok())
            .and_then(|(x, y)| dark.try_get(x, y));
        if *spot || light != Some(false) {
            continue;
        }
        *spot = true;
        all.push((x as f32 + 0.5, y as f32 + 0.5));
        next.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
    }
    let most = |far: &dyn Fn(&(f32, f32)) -> f32| {
        all.iter().copied().max_by(|a, b| far(a).total_cmp(&far(b)))
    };
    // The one farthest from the middle, the one farthest from it, and the ones farthest from the line between them.
    let a = most(&|p| (p.0 - x).hypot(p.1 - y))?;
    let c = most(&|p| (p.0 - a.0).hypot(p.1 - a.1))?;
    let line = |p: &(f32, f32)| (c.0 - a.0) * (p.1 - a.1) - (c.1 - a.1) * (p.0 - a.0);
    let b = most(&|p| line(p))?;
    let d = most(&|p| -line(p))?;
    // To the outer edge of the last dot.
    let middle = ((a.0 + b.0 + c.0 + d.0) / 4.0, (a.1 + b.1 + c.1 + d.1) / 4.0);
    let out = |p: (f32, f32)| {
        (
            p.0 + 0.5 * (p.0 - middle.0).signum(),
            p.1 + 0.5 * (p.1 - middle.1).signum(),
        )
    };
    // The ring is about half of the square that it fills; crossing lines are less, and what is no square is more.
    let square = (line(&b) - line(&d)) / 2.0;
    let part = all.len() as f32 / square.max(1.0);
    (0.35..0.7).contains(&part).then(|| [a, b, c, d].map(out))
}

/// Where rings of one width stand within each other: the corners of the outer light one.
fn eyes(dark: &BitMatrix, width: usize, height: usize) -> Vec<[(f32, f32); 4]> {
    // Dark, light, and so on, nine in all: as wide as each other wherever a line crosses the middle.
    const RINGS: usize = 9;
    let even = |runs: &[f32]| {
        // The outermost may touch dark ones outside.
        let [first, inner @ .., last] = runs else {
            return None;
        };
        let module = inner.iter().sum::<f32>() / (RINGS - 2) as f32;
        let good = |r: &f32| (r / module - 1.0).abs() < 0.6;
        let ends = first.min(*last) > module * 0.4;
        (module >= 1.0 && ends && runs.len() == RINGS && inner.iter().all(good)).then_some(module)
    };
    let get = |x: usize, y: usize| dark.get(x as u32, y as u32);
    let mut places: Vec<(f32, f32, f32)> = Vec::new();
    let mut out = Vec::new();
    let mut runs: Vec<f32> = Vec::new();
    for y in (0..height).step_by(if height < 200 { 1 } else { 2 }) {
        runs.clear();
        let mut last = false;
        let mut long = 0;
        for x in 0..=width {
            let now = x < width && get(x, y);
            if x < width && now == last {
                long += 1;
                continue;
            }
            runs.push(long as f32);
            (last, long) = (now, 1);
            // A dark one ended.
            let nine = runs
                .len()
                .checked_sub(RINGS)
                .and_then(|from| runs.get(from..));
            let Some(module) = nine.filter(|_| !now).and_then(even) else {
                continue;
            };
            let outer = runs.last().copied().unwrap_or(0.0);
            let middle = x as f32 - outer - module * (RINGS - 2) as f32 / 2.0;
            // The same from there up and down.
            let at = middle as usize;
            let arm = |step: i64| {
                let mut arms = [0.0_f32; 5];
                let (mut n, mut wanted, mut row) = (0, true, y as i64);
                while n < arms.len() && row >= 0 && (row as usize) < height {
                    if get(at, row as usize) == wanted {
                        if let Some(arm) = arms.get_mut(n) {
                            *arm += 1.0;
                        }
                        row += step;
                    } else {
                        n += 1;
                        wanted = !wanted;
                    }
                }
                arms
            };
            let (up, down) = (arm(-1), arm(1));
            let mut all: Vec<f32> = up.iter().skip(1).rev().copied().collect();
            all.push(up[0] + down[0] - 1.0);
            all.extend(down.iter().skip(1));
            let Some(other) = even(&all) else {
                continue;
            };
            let inner = |arms: [f32; 5]| arms.iter().take(4).sum::<f32>();
            let centre = y as f32 + (inner(down) - inner(up)) / 2.0;
            if module.max(other) > module.min(other) * 2.0 {
                continue;
            }
            let near =
                |e: &(f32, f32, f32)| (e.0 - middle).hypot(e.1 - centre) < e.2.min(module) * 3.0;
            if places.iter().any(near) {
                continue;
            }
            let place = (middle, centre, module.max(other));
            places.push(place);
            out.extend(ring(dark, place));
            if places.len() >= PLACES || out.len() >= EYES {
                return out;
            }
        }
    }
    out
}
