//! QR codes, ISO/IEC 18004, with medium correction: 15 % of it may be lost.

use crate::error::Error;

/// Bytes of data by version, table 7, level M.
const DATA: [usize; 40] = [
    16, 28, 44, 64, 86, 108, 124, 154, 182, 216, 254, 290, 334, 365, 415, 453, 507, 563, 627, 669,
    714, 782, 860, 914, 1000, 1062, 1128, 1193, 1267, 1373, 1455, 1541, 1631, 1725, 1812, 1914,
    1992, 2102, 2216, 2334,
];

/// Bytes in all by version, table 1.
const TOTAL: [usize; 40] = [
    26, 44, 70, 100, 134, 172, 196, 242, 292, 346, 404, 466, 532, 581, 655, 733, 815, 901, 991,
    1085, 1156, 1258, 1364, 1474, 1588, 1706, 1828, 1921, 2051, 2185, 2323, 2465, 2611, 2761, 2876,
    3034, 3196, 3362, 3532, 3706,
];

/// Into how many blocks they are divided, table 9, level M.
const BLOCKS: [usize; 40] = [
    1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25,
    26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
];

/// Where the small squares stand, table E.1: the second place; the last is 7 from the edge, the steps between are equal.
const SECOND: [usize; 40] = [
    0, 18, 22, 26, 30, 34, 22, 24, 26, 28, 30, 32, 34, 26, 26, 26, 30, 30, 30, 34, 28, 26, 30, 28,
    32, 30, 34, 26, 30, 26, 30, 34, 30, 34, 30, 24, 28, 32, 26, 30,
];

const LETTERS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    len: usize,
}

impl Bits {
    fn put(&mut self, value: usize, bits: usize) {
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

const MODES: [Mode; 3] = [Mode::Digits, Mode::Letters, Mode::Bytes];

impl Mode {
    fn sign(self) -> usize {
        match self {
            Self::Digits => 1,
            Self::Letters => 2,
            Self::Bytes => 4,
        }
    }

    /// Bits of the count, table 3.
    fn count(self, version: usize) -> usize {
        let of = |a, b, c| match version {
            ..10 => a,
            10..27 => b,
            _ => c,
        };
        match self {
            Self::Digits => of(10, 12, 14),
            Self::Letters => of(9, 11, 13),
            Self::Bytes => of(8, 16, 16),
        }
    }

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

/// Divides the data so that it takes the fewest bits.
fn divide(data: &[u8], version: usize, gs1: bool) -> Vec<(Mode, usize, usize)> {
    const NONE: u32 = u32::MAX / 2;
    let head = |mode: Mode| (4 + mode.count(version) as u32) * 6;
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
            let Some(cost) = mode.cost(*byte, gs1) else {
                continue;
            };
            let stay = costs.get(m).copied().unwrap_or(NONE);
            // A new part costs its head, in whole bits.
            let fresh = least.div_ceil(6) * 6 + head(*mode);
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
    parts
}

fn say(data: &[u8], version: usize, gs1: bool) -> Bits {
    let mut out = Bits::default();
    if gs1 {
        out.put(5, 4);
    }
    for (mode, from, to) in divide(data, version, gs1) {
        let part = data.get(from..to).unwrap_or_default();
        out.put(mode.sign(), 4);
        match mode {
            Mode::Digits => {
                out.put(part.len(), mode.count(version));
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
                out.put(values.len(), mode.count(version));
                for two in values.chunks(2) {
                    let value = two.iter().fold(0, |n, v| n * 45 + v);
                    out.put(value, two.len() * 5 + 1);
                }
            }
            Mode::Bytes => {
                out.put(part.len(), mode.count(version));
                part.iter().for_each(|b| out.put(usize::from(*b), 8));
            }
        }
    }
    out
}

/// Reckoning with 256 numbers, as Reed and Solomon do.
struct Field {
    power: [u8; 512],
    log: [u8; 256],
}

const fn field() -> Field {
    let (mut power, mut log) = ([0; 512], [0; 256]);
    let mut value = 1_usize;
    let mut n = 0;
    while n < 255 {
        #[allow(clippy::indexing_slicing, reason = "reckoned while compiling")]
        {
            power[n] = value as u8;
            power[n + 255] = value as u8;
            log[value] = n as u8;
        }
        value <<= 1;
        if value > 255 {
            value ^= 0x11D;
        }
        n += 1;
    }
    Field { power, log }
}

static FIELD: Field = field();

fn times(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        return 0;
    }
    let log = |n: u8| {
        FIELD
            .log
            .get(usize::from(n))
            .copied()
            .map_or(0, usize::from)
    };
    FIELD.power.get(log(a) + log(b)).copied().unwrap_or(0)
}

/// The bytes that correct a block.
fn correction(data: &[u8], by: &[u8]) -> Vec<u8> {
    let mut rest = vec![0; by.len()];
    for byte in data {
        let first = byte ^ rest.first().copied().unwrap_or(0);
        rest.rotate_left(1);
        if let Some(last) = rest.last_mut() {
            *last = 0;
        }
        for (rest, by) in rest.iter_mut().zip(by) {
            *rest ^= times(first, *by);
        }
    }
    rest
}

/// The polynomial for so many correcting bytes, without its first, which is 1.
fn polynomial(count: usize) -> Vec<u8> {
    let mut all = vec![1];
    for n in 0..count {
        let root = FIELD.power.get(n).copied().unwrap_or(0);
        let mut next = all.clone();
        next.push(0);
        for (next, coefficient) in next.iter_mut().skip(1).zip(&all) {
            *next ^= times(*coefficient, root);
        }
        all = next;
    }
    all.split_off(1)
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

fn mask(which: usize, row: usize, column: usize) -> bool {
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
fn rest(value: usize, polynomial: usize, bits: u32) -> usize {
    let mut rest = value << bits;
    while rest >> bits != 0 {
        rest ^= polynomial << (rest.ilog2() - bits);
    }
    rest
}

/// Says which mask it is, and how much is corrected.
fn format(square: &mut Square, which: usize) {
    // Level M is 00.
    let bits = (which << 10 | rest(which, 0x537, 10)) ^ 0x5412;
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

/// Encodes bytes: how many modules a side has, and whether each is dark.
pub(crate) fn encode(data: &[u8], gs1: bool) -> Result<(usize, Vec<bool>), Error> {
    let mut bits = Bits::default();
    let mut version = 0;
    for (n, most) in DATA.iter().enumerate() {
        // The counts grow with the version.
        if matches!(n, 0 | 9 | 26) {
            bits = say(data, n + 1, gs1);
        }
        if bits.len <= most * 8 {
            version = n + 1;
            break;
        }
    }
    let of = |table: &[usize; 40]| version.checked_sub(1).and_then(|n| table.get(n)).copied();
    let (Some(most), Some(total), Some(blocks)) = (of(&DATA), of(&TOTAL), of(&BLOCKS)) else {
        return Err(Error::TooLong);
    };
    bits.put(0, 4.min(most * 8 - bits.len));
    let mut bytes = bits.bytes;
    let fill = [0xEC, 0x11].into_iter().cycle().take(most - bytes.len());
    bytes.extend(fill);

    let by = polynomial((total - most) / blocks);
    let short = most / blocks;
    let (small, large) = bytes.split_at((blocks - most % blocks) * short);
    let parts: Vec<&[u8]> = small.chunks(short).chain(large.chunks(short + 1)).collect();
    let checks: Vec<Vec<u8>> = parts.iter().map(|part| correction(part, &by)).collect();
    let mut all: Vec<u8> = Vec::with_capacity(total);
    for n in 0..=short {
        all.extend(parts.iter().filter_map(|part| part.get(n)));
    }
    for n in 0..by.len() {
        all.extend(checks.iter().filter_map(|check| check.get(n)));
    }

    let size = 17 + 4 * version;
    let mut square = Square::new(size);
    // Modules that are not data.
    let mut fixed = Square::new(size);
    patterns(&mut square, &mut fixed, version);
    let mut places = (0..size / 2).flat_map(|pair| {
        // From the right, two columns at a time, up and down by turns; the sixth column is left out.
        let right = size - 1 - 2 * pair;
        let right = if right <= 6 { right - 1 } else { right };
        (0..size).flat_map(move |n| {
            let row = if pair % 2 == 0 { size - 1 - n } else { n };
            [(row, right), (row, right - 1)]
        })
    });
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
        format(&mut new, which);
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
