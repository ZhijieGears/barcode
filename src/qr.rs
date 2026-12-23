//! QR codes, ISO/IEC 18004.

use std::sync::LazyLock;

use crate::correct::Field;
use crate::error::Error;

/// Bytes in all by version, table 1.
const TOTAL: [usize; 40] = [
    26, 44, 70, 100, 134, 172, 196, 242, 292, 346, 404, 466, 532, 581, 655, 733, 815, 901, 991,
    1085, 1156, 1258, 1364, 1474, 1588, 1706, 1828, 1921, 2051, 2185, 2323, 2465, 2611, 2761, 2876,
    3034, 3196, 3362, 3532, 3706,
];

/// Bytes that correct each block, table 9: by level, by version.
const CHECKS: [[usize; 40]; 4] = [
    [
        7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30,
        30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30,
        30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];

/// Into how many blocks the bytes are divided, table 9.
const BLOCKS: [[usize; 40]; 4] = [
    [
        1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13,
        14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
    ],
    [
        1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23,
        25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29,
        34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35,
        37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];

/// Where the small squares stand, table E.1: the second place; the last is 7 from the edge, the steps between are equal.
const SECOND: [usize; 40] = [
    0, 18, 22, 26, 30, 34, 22, 24, 26, 28, 30, 32, 34, 26, 26, 26, 30, 30, 30, 34, 28, 26, 30, 28,
    32, 30, 34, 26, 30, 26, 30, 34, 30, 34, 30, 24, 28, 32, 26, 30,
];

const LETTERS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// Bits, eight a byte.
#[derive(Debug, Default)]
pub(crate) struct Bits {
    pub bytes: Vec<u8>,
    pub len: usize,
}

impl Bits {
    pub fn put(&mut self, value: usize, bits: usize) {
        for n in (0..bits).rev() {
            if self.len.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if value >> n & 1 == 1
                && let Some(last) = self.bytes.last_mut()
            {
                *last |= 0x80 >> (self.len % 8);
            }
            self.len += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Digits,
    Letters,
    Bytes,
}

/// How the sizes of a sort say what follows: which sign each mode has, in how many bits, and how many bits the count has. A count of 0 bits: this size has not the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Heads {
    pub bits: usize,
    pub signs: [usize; 3],
    pub counts: [usize; 3],
}

impl Heads {
    /// Table 3, by version.
    fn of(version: usize) -> Self {
        Self {
            bits: 4,
            signs: [1, 2, 4],
            counts: match version {
                ..10 => [10, 9, 8],
                10..27 => [12, 11, 16],
                _ => [14, 13, 16],
            },
        }
    }

    /// The bits before a part.
    fn head(&self, mode: usize) -> Option<u32> {
        let count = self.counts.get(mode).copied().filter(|c| *c > 0)?;
        Some((self.bits + count) as u32)
    }

    /// The sign and how many bits the count has.
    fn get(&self, mode: Mode) -> (usize, usize) {
        let mode = mode as usize;
        let of = |table: &[usize; 3]| table.get(mode).copied().unwrap_or(0);
        (of(&self.signs), of(&self.counts))
    }
}

const MODES: [Mode; 3] = [Mode::Digits, Mode::Letters, Mode::Bytes];

impl Mode {
    /// Sixths of a bit a byte takes; none if it cannot be said so.
    fn cost(self, byte: u8, gs1: bool) -> Option<u32> {
        match self {
            Self::Digits => byte.is_ascii_digit().then_some(20),
            // The end of an element is said with %, which is then said twice itself.
            Self::Letters if gs1 && byte == 0x1D => Some(33),
            Self::Letters if gs1 && byte == b'%' => Some(66),
            Self::Letters => LETTERS.contains(&byte).then_some(33),
            Self::Bytes => Some(48),
        }
    }
}

/// Divides the data so that it takes the fewest bits; none if a letter can be said in no mode there is.
fn divide(data: &[u8], heads: &Heads, gs1: bool) -> Option<Vec<(Mode, usize, usize)>> {
    const NONE: u32 = u32::MAX / 2;
    // By byte and mode: from which mode it was come to.
    let mut came = Vec::with_capacity(data.len());
    let mut costs = [NONE; 3];
    for (n, byte) in data.iter().enumerate() {
        let best = (0..3)
            .min_by_key(|m| costs.get(*m).copied().unwrap_or(NONE))
            .unwrap_or(2);
        let least = if n == 0 {
            0
        } else {
            costs.get(best).copied().unwrap_or(NONE)
        };
        let mut now = [NONE; 3];
        let mut from = [0_u8; 3];
        for (m, mode) in MODES.iter().enumerate() {
            let (Some(cost), Some(head)) = (mode.cost(*byte, gs1), heads.head(m)) else {
                continue;
            };
            let stay = costs.get(m).copied().unwrap_or(NONE);
            // A new part costs its head, in whole bits.
            let fresh = least.div_ceil(6) * 6 + head * 6;
            let (cost, before) = if stay <= fresh {
                (stay + cost, m)
            } else {
                (fresh + cost, best)
            };
            if let (Some(now), Some(from)) = (now.get_mut(m), from.get_mut(m)) {
                *now = cost;
                *from = before as u8 | if stay <= fresh { 0 } else { 0x80 };
            }
        }
        if now.iter().all(|c| *c >= NONE) {
            return None;
        }
        costs = now;
        came.push(from);
    }
    let mut mode = (0..3)
        .min_by_key(|m| costs.get(*m).copied().unwrap_or(NONE))
        .unwrap_or(2);
    let mut parts = Vec::new();
    let mut end = data.len();
    for (n, from) in came.iter().enumerate().rev() {
        let from = from.get(mode).copied().unwrap_or(0x82);
        if from & 0x80 != 0 {
            parts.push((MODES.get(mode).copied().unwrap_or(Mode::Bytes), n, end));
            end = n;
            mode = usize::from(from & 0x7F);
        }
    }
    parts.reverse();
    Some(parts)
}

/// The data in bits, behind those that are there already.
pub(crate) fn say(out: &mut Bits, data: &[u8], heads: &Heads, gs1: bool) -> Option<()> {
    for (mode, from, to) in divide(data, heads, gs1)? {
        let (sign, count) = heads.get(mode);
        let part = data.get(from..to).unwrap_or_default();
        out.put(sign, heads.bits);
        match mode {
            Mode::Digits => {
                out.put(part.len(), count);
                for three in part.chunks(3) {
                    let value = three.iter().fold(0, |n, d| n * 10 + usize::from(d - b'0'));
                    out.put(value, three.len() * 3 + 1);
                }
            }
            Mode::Letters => {
                let place = |b: u8| LETTERS.iter().position(|l| *l == b).unwrap_or(38);
                let values: Vec<usize> = part
                    .iter()
                    .flat_map(|b| {
                        std::iter::repeat_n(place(*b), if gs1 && *b == b'%' { 2 } else { 1 })
                    })
                    .collect();
                out.put(values.len(), count);
                for two in values.chunks(2) {
                    let value = two.iter().fold(0, |n, v| n * 45 + v);
                    out.put(value, two.len() * 5 + 1);
                }
            }
            Mode::Bytes => {
                out.put(part.len(), count);
                part.iter().for_each(|b| out.put(usize::from(*b), 8));
            }
        }
    }
    Some(())
}

/// Reckoning as all sorts of QR codes do.
pub(crate) static FIELD: LazyLock<Field> = LazyLock::new(|| Field::new(8, 0x11D, 0));

/// Divides bytes into so many blocks, corrects each with so many, and takes one of each by turns.
pub(crate) fn woven(bytes: &[u8], blocks: usize, checks: usize) -> Vec<u8> {
    let by = FIELD.by(checks);
    let short = bytes.len() / blocks;
    let (small, large) = bytes.split_at((blocks - bytes.len() % blocks) * short);
    let parts: Vec<&[u8]> = small.chunks(short).chain(large.chunks(short + 1)).collect();
    let correction = |part: &&[u8]| FIELD.correction(part.iter().map(|b| u16::from(*b)), &by);
    let corrections: Vec<Vec<u16>> = parts.iter().map(correction).collect();
    let mut all: Vec<u8> = Vec::with_capacity(bytes.len() + blocks * checks);
    for n in 0..=short {
        all.extend(parts.iter().filter_map(|part| part.get(n)));
    }
    for n in 0..checks {
        all.extend(
            corrections
                .iter()
                .filter_map(|c| c.get(n))
                .map(|c| *c as u8),
        );
    }
    all
}

/// A row or column of up to 192 modules, the first in the lowest bit.
type Line = [u64; 3];

fn each(a: Line, b: Line, with: impl Fn(u64, u64) -> u64) -> Line {
    [with(a[0], b[0]), with(a[1], b[1]), with(a[2], b[2])]
}

fn both(a: Line, b: Line) -> Line {
    each(a, b, |a, b| a & b)
}

fn not(a: Line) -> Line {
    a.map(|a| !a)
}

/// Every module moved so many places to the front.
fn down(a: Line, by: u32) -> Line {
    if by == 0 {
        return a;
    }
    let next = |n: u64| n << (64 - by);
    [a[0] >> by | next(a[1]), a[1] >> by | next(a[2]), a[2] >> by]
}

fn up(a: Line, by: u32) -> Line {
    let next = |n: u64| n >> (64 - by);
    [a[0] << by, a[1] << by | next(a[0]), a[2] << by | next(a[1])]
}

fn count(a: Line) -> u32 {
    a.iter().map(|a| a.count_ones()).sum()
}

fn first(size: usize) -> Line {
    let part = |from: usize| match size.saturating_sub(from) {
        0 => 0,
        n @ 1..64 => (1 << n) - 1,
        _ => u64::MAX,
    };
    [part(0), part(64), part(128)]
}

/// The square, by rows and by columns.
#[derive(Clone)]
struct Square {
    size: usize,
    rows: Vec<Line>,
    columns: Vec<Line>,
}

impl Square {
    fn new(size: usize) -> Self {
        Self {
            size,
            rows: vec![[0; 3]; size],
            columns: vec![[0; 3]; size],
        }
    }

    fn set(&mut self, row: usize, column: usize, dark: bool) {
        let one = |lines: &mut Vec<Line>, line: usize, at: usize| {
            if let Some(word) = lines.get_mut(line).and_then(|l| l.get_mut(at / 64)) {
                *word = *word & !(1 << (at % 64)) | u64::from(dark) << (at % 64);
            }
        };
        one(&mut self.rows, row, column);
        one(&mut self.columns, column, row);
    }

    fn get(&self, row: usize, column: usize) -> bool {
        let word = self.rows.get(row).and_then(|l| l.get(column / 64));
        word.is_some_and(|w| w >> (column % 64) & 1 == 1)
    }

    /// How badly it would be read, 7.8.3.1.
    fn faults(&self) -> u32 {
        let inside = first(self.size - 1);
        let same = |a: Line| both(not(each(a, down(a, 1), |a, b| a ^ b)), inside);
        let mut sum = 0;
        for line in self.rows.iter().chain(&self.columns) {
            let line = *line;
            // Five and more of a colour in a row: 3, and 1 for each beyond.
            let same = same(line);
            let two = both(same, down(same, 1));
            let five = both(two, down(two, 2));
            let begins = both(five, not(up(five, 1)));
            sum += count(five) + 2 * count(begins);
            // What looks like a corner, with four light ones before or after.
            let light = not(line);
            let at = |by: u32| down(line, by);
            let corner = both(both(both(line, at(2)), both(at(3), at(4))), at(6));
            let corner = both(corner, both(down(light, 1), down(light, 5)));
            let corner = both(corner, first(self.size - 6));
            let lights = both(
                both(light, down(light, 1)),
                both(down(light, 2), down(light, 3)),
            );
            // Beyond the edge it is light.
            let before = each(up(lights, 4), [0b1111, 0, 0], |a, b| a | b);
            let edge = [line[0] & 0b111, 0, 0];
            let clear = |n: u32| edge[0] & ((1 << n) - 1) == 0;
            let mut front = before;
            for n in 1..4 {
                if !clear(n) {
                    front[0] &= !(1 << n);
                }
            }
            let behind = down(lights, 7);
            sum += 40 * count(both(corner, each(front, behind, |a, b| a | b)));
        }
        for pair in self.rows.array_windows::<2>() {
            // Squares of two by two of one colour.
            let [a, b] = *pair;
            let equal = not(each(a, b, |a, b| a ^ b));
            sum += 3 * count(both(equal, both(same(a), down(equal, 1))));
        }
        let dark: u32 = self.rows.iter().map(|r| count(*r)).sum();
        let all = (self.size * self.size) as u32;
        sum + (dark * 20).abs_diff(all * 10) / all * 10
    }
}

pub(crate) fn mask(which: usize, row: usize, column: usize) -> bool {
    let product = row * column;
    match which {
        0 => (row + column).is_multiple_of(2),
        1 => row.is_multiple_of(2),
        2 => column.is_multiple_of(3),
        3 => (row + column).is_multiple_of(3),
        4 => (row / 2 + column / 3).is_multiple_of(2),
        5 => product.is_multiple_of(6),
        6 => (product % 2 + product % 3).is_multiple_of(2),
        _ => ((row + column) % 2 + product % 3).is_multiple_of(2),
    }
}

/// What is left when it is divided by a polynomial.
pub(crate) fn rest(value: usize, polynomial: usize, bits: u32) -> usize {
    let mut rest = value << bits;
    while rest >> bits != 0 {
        rest ^= polynomial << (rest.ilog2() - bits);
    }
    rest
}

/// Says which mask it is, and how much is corrected.
fn format(square: &mut Square, which: usize, level: usize) {
    let sign = [1, 0, 3, 2].get(level).copied().unwrap_or(0) << 3 | which;
    let bits = (sign << 10 | rest(sign, 0x537, 10)) ^ 0x5412;
    let last = square.size - 1;
    for n in 0..15 {
        let dark = bits >> n & 1 == 1;
        let (row, column) = match n {
            0..6 => (n, 8),
            6 => (7, 8),
            7 => (8, 8),
            8 => (8, 7),
            _ => (8, 14 - n),
        };
        square.set(row, column, dark);
        if n < 8 {
            square.set(8, last - n, dark);
        } else {
            square.set(last - 14 + n, 8, dark);
        }
    }
}

/// One of several codes that belong together: which, from 0, of how many, and what all of them say.
pub(crate) type Joined = (usize, usize, u8);

/// A size of QR codes that is large enough.
struct Size {
    version: usize,
    /// Bytes of data.
    data: usize,
    /// Bytes that correct each block, and how many blocks there are.
    checks: usize,
    blocks: usize,
}

impl Size {
    fn of(version: usize, level: usize) -> Option<Self> {
        let of = |table: &[usize; 40]| version.checked_sub(1).and_then(|n| table.get(n)).copied();
        let (checks, blocks) = (of(CHECKS.get(level)?)?, of(BLOCKS.get(level)?)?);
        let data = of(&TOTAL)? - checks * blocks;
        Some(Self {
            version,
            data,
            checks,
            blocks,
        })
    }
}

/// Encodes bytes with a level from 0 to 3, in the smallest size or in that with so many rows: how many modules a side has, and whether each is dark.
pub(crate) fn encode(
    data: &[u8],
    gs1: bool,
    level: usize,
    rows: Option<usize>,
    joined: Option<Joined>,
) -> Result<(usize, Vec<bool>), Error> {
    let versions = match rows {
        None => 1..=40,
        Some(rows) if (21..=177).contains(&rows) && rows % 4 == 1 => {
            let version = (rows - 17) / 4;
            version..=version
        }
        Some(_) => return Err(Error::BadSize),
    };
    let mut bits = Bits::default();
    let mut heads = None;
    let fits = |version: usize| {
        let now = Some(Heads::of(version));
        // The counts grow with the version.
        if heads != now {
            heads = now;
            bits = Bits::default();
            if let Some((which, count, all)) = joined {
                bits.put(3, 4);
                bits.put(which, 4);
                bits.put(count - 1, 4);
                bits.put(usize::from(all), 8);
            }
            if gs1 {
                bits.put(5, 4);
            }
            say(&mut bits, data, &Heads::of(version), gs1)?;
        }
        Size::of(version, level).filter(|size| bits.len <= size.data * 8)
    };
    let size = versions.into_iter().find_map(fits).ok_or(Error::TooLong)?;
    let version = size.version;
    let most = size.data;
    bits.put(0, 4.min(most * 8 - bits.len));
    let mut bytes = bits.bytes;
    let fill = [0xEC, 0x11].into_iter().cycle().take(most - bytes.len());
    bytes.extend(fill);
    let all = woven(&bytes, size.blocks, size.checks);

    let size = 17 + 4 * version;
    let mut square = Square::new(size);
    // Modules that are not data.
    let mut fixed = Square::new(size);
    patterns(&mut square, &mut fixed, version);
    let mut places = places(size);
    'all: for byte in &all {
        for n in (0..8).rev() {
            let Some((row, column)) = places.find(|(row, column)| !fixed.get(*row, *column)) else {
                break 'all;
            };
            square.set(row, column, byte >> n & 1 == 1);
        }
    }

    let masked = |which: usize| {
        let mut new = square.clone();
        // All masks repeat after twelve.
        let line = |n: usize, by_row: bool| -> Line {
            let mut twelve = 0_u64;
            for m in 0..12 {
                let dark = if by_row {
                    mask(which, n, m)
                } else {
                    mask(which, m, n)
                };
                twelve |= u64::from(dark) << m;
            }
            let five =
                twelve | twelve << 12 | twelve << 24 | twelve << 36 | twelve << 48 | twelve << 60;
            // 64 and 128 modules on, the pattern is 4 and 8 further.
            let from = |by: u32| {
                let turned = (twelve >> by | twelve << (12 - by)) & 0xFFF;
                turned | turned << 12 | turned << 24 | turned << 36 | turned << 48 | turned << 60
            };
            [five, from(4), from(8)]
        };
        let rows: Vec<Line> = (0..12).map(|n| line(n, true)).collect();
        let columns: Vec<Line> = (0..12).map(|n| line(n, false)).collect();
        let inside = first(size);
        for (new, fixed, lines) in [
            (&mut new.rows, &fixed.rows, &rows),
            (&mut new.columns, &fixed.columns, &columns),
        ] {
            for ((new, fixed), by) in new.iter_mut().zip(fixed).zip(lines.iter().cycle()) {
                let by = both(both(*by, not(*fixed)), inside);
                *new = each(*new, by, |a, b| a ^ b);
            }
        }
        format(&mut new, which, level);
        new
    };
    let best = (0..8)
        .map(masked)
        .min_by_key(Square::faults)
        .unwrap_or(square);
    let dark = (0..size * size)
        .map(|n| best.get(n / size, n % size))
        .collect();
    Ok((size, dark))
}

/// Where the bits stand, one after the other: from the right, two columns at a time, up and down by turns; the sixth column is left out.
fn places(size: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..size / 2).flat_map(move |pair| {
        let right = size - 1 - 2 * pair;
        let right = if right <= 6 { right - 1 } else { right };
        (0..size).flat_map(move |n| {
            let row = if pair % 2 == 0 { size - 1 - n } else { n };
            [(row, right), (row, right - 1)]
        })
    })
}

/// How large a square in the middle may be covered, in modules, so that only so many parts of what can be corrected are needed for it, 1 all of it, 2 half: 0 if nothing may.
pub(crate) fn room(size: usize, level: usize, part: usize) -> usize {
    let version = (size - 17) / 4;
    let Some(sort) = Size::of(version, level) else {
        return 0;
    };
    let (mut square, mut fixed) = (Square::new(size), Square::new(size));
    patterns(&mut square, &mut fixed, version);
    let free = places(size).filter(|(row, column)| !fixed.get(*row, *column));
    // How far from the middle each module is, and the block of its byte.
    let short = sort.data / sort.blocks;
    let long = sort.data % sort.blocks;
    let block = |byte: usize| {
        if byte < short * sort.blocks {
            byte % sort.blocks
        } else if byte < sort.data {
            sort.blocks - long + byte - short * sort.blocks
        } else {
            (byte - sort.data) % sort.blocks
        }
    };
    let middle = size / 2;
    // For each byte how near its nearest module is.
    let mut nearest = vec![usize::MAX; sort.data + sort.checks * sort.blocks];
    for (n, (row, column)) in free.enumerate() {
        if let Some(near) = nearest.get_mut(n / 8) {
            *near = (*near).min(row.abs_diff(middle).max(column.abs_diff(middle)));
        }
    }
    let good = |far: &usize| {
        let mut lost = vec![0; sort.blocks];
        for (n, _) in nearest.iter().enumerate().filter(|(_, near)| *near <= far) {
            if let Some(lost) = lost.get_mut(block(n)) {
                *lost += 1;
            }
        }
        lost.iter().all(|lost| lost * 2 * part <= sort.checks)
    };
    // Not over the corners.
    let most = middle.saturating_sub(9);
    let far = (0..=most).take_while(good).count();
    if far == 0 { 0 } else { far * 2 - 1 }
}

/// The corners, the small squares, the lines between and what says the version.
fn patterns(square: &mut Square, fixed: &mut Square, version: usize) {
    let size = square.size;
    let mut set = |row: usize, column: usize, dark: bool| {
        square.set(row, column, dark);
        fixed.set(row, column, true);
    };
    for row in 0..9_usize {
        for column in 0..9_usize {
            let ring = row.abs_diff(3).max(column.abs_diff(3));
            let dark = matches!(ring, 0 | 1 | 3);
            set(row, column, dark);
            if column < 8 {
                set(row, size - 1 - column, dark && row < 7);
                set(size - 1 - column, row, dark && row < 7);
            }
        }
    }
    for n in 8..size - 8 {
        set(6, n, n % 2 == 0);
        set(n, 6, n % 2 == 0);
    }
    let second = SECOND.get(version - 1).copied().unwrap_or(0);
    let mut centers = vec![6];
    if version > 1 {
        let last = size - 7;
        let step = if last == second {
            1
        } else {
            (last - second) / (version / 7)
        };
        centers.extend((second..=last).step_by(step));
    }
    let last = centers.last().copied().unwrap_or(6);
    for row in &centers {
        for column in &centers {
            // The corners are there already.
            if [(6, 6), (6, last), (last, 6)].contains(&(*row, *column)) {
                continue;
            }
            for r in 0..5_usize {
                for c in 0..5_usize {
                    let ring = r.abs_diff(2).max(c.abs_diff(2));
                    set(row + r - 2, column + c - 2, ring != 1);
                }
            }
        }
    }
    set(size - 8, 8, true);
    if version >= 7 {
        let bits = version << 12 | rest(version, 0x1F25, 12);
        for n in 0..18 {
            let dark = bits >> n & 1 == 1;
            set(n / 3, size - 11 + n % 3, dark);
            set(size - 11 + n % 3, n / 3, dark);
        }
    }
}
