//! The small relatives of the QR code: Micro QR (ISO/IEC 18004) with one corner mark, and rMQR (ISO/IEC 23941), low and long.

use crate::error::Error;
use crate::qr::{Bits, Heads, mask, rest, say, woven};

/// Modules, and which of them are not data.
struct Grid {
    columns: usize,
    rows: usize,
    dark: Vec<bool>,
    fixed: Vec<bool>,
}

impl Grid {
    fn new(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rows,
            dark: vec![false; columns * rows],
            fixed: vec![false; columns * rows],
        }
    }

    fn set(&mut self, row: usize, column: usize, dark: bool) {
        let at = row * self.columns + column;
        if row < self.rows && column < self.columns {
            if let Some(to) = self.dark.get_mut(at) {
                *to = dark;
            }
            if let Some(to) = self.fixed.get_mut(at) {
                *to = true;
            }
        }
    }

    fn is_fixed(&self, row: usize, column: usize) -> bool {
        let at = row * self.columns + column;
        self.fixed.get(at).copied().unwrap_or(true)
    }

    fn is_dark(&self, row: usize, column: usize) -> bool {
        let at = row * self.columns + column;
        self.dark.get(at).copied().unwrap_or(false)
    }

    /// The mark in the upper left corner, and the light around it.
    fn corner(&mut self) {
        for row in 0..8_usize {
            for column in 0..8_usize {
                let ring = row.abs_diff(3).max(column.abs_diff(3));
                self.set(row, column, matches!(ring, 0 | 1 | 3));
            }
        }
    }

    /// Puts bits into two columns at a time from `right` on, up and down by turns.
    fn fill(&mut self, right: usize, mut bits: impl Iterator<Item = bool>) {
        let pairs = (1..=right).rev().step_by(2);
        for (pair, right) in pairs.enumerate() {
            for n in 0..self.rows {
                let row = if pair % 2 == 0 { self.rows - 1 - n } else { n };
                for column in [right, right - 1] {
                    if self.is_fixed(row, column) {
                        continue;
                    }
                    let at = row * self.columns + column;
                    let dark = bits.next().unwrap_or(false);
                    if let Some(to) = self.dark.get_mut(at) {
                        *to = dark;
                    }
                }
            }
        }
    }

    fn masked(&mut self, which: usize) {
        for row in 0..self.rows {
            for column in 0..self.columns {
                if !self.is_fixed(row, column)
                    && let Some(dark) = self.dark.get_mut(row * self.columns + column)
                {
                    *dark ^= mask(which, row, column);
                }
            }
        }
    }
}

fn bits(bytes: &[u8]) -> impl Iterator<Item = bool> + '_ {
    bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |n| b >> n & 1 == 1))
}

/// Sizes of Micro QR from the smallest: version, level, bits of data, bytes that correct them.
const MICRO: [(usize, usize, usize, usize); 8] = [
    (1, 0, 20, 2),
    (2, 0, 40, 5),
    (2, 1, 32, 6),
    (3, 0, 84, 6),
    (3, 1, 68, 8),
    (4, 0, 128, 8),
    (4, 1, 112, 10),
    (4, 2, 80, 14),
];

/// Micro QR of at least this level, 0 to 2, in the smallest size or in that with so many rows. The smallest one only finds that something is wrong, and corrects nothing.
pub(crate) fn micro(
    data: &[u8],
    level: usize,
    rows: Option<usize>,
) -> Result<(usize, Vec<bool>), Error> {
    if level > 2 || !rows.is_none_or(|r| matches!(r, 11 | 13 | 15 | 17)) {
        return Err(Error::BadSize);
    }
    let fits = |(number, size): (usize, &(usize, usize, usize, usize))| {
        let (version, has, most, checks) = *size;
        let wanted = rows.is_none_or(|r| r == 9 + 2 * version);
        if !wanted || has < level || (version == 1 && level > 0) {
            return None;
        }
        let heads = Heads {
            bits: version - 1,
            signs: [0, 1, 2],
            counts: match version {
                1 => [3, 0, 0],
                2 => [4, 3, 0],
                3 => [5, 4, 4],
                _ => [6, 5, 5],
            },
        };
        let mut bits = Bits::default();
        say(&mut bits, data, &heads, false)?;
        (bits.len <= most).then_some((number, version, bits, most, checks))
    };
    let found = MICRO.iter().enumerate().find_map(fits);
    let (number, version, mut said, most, checks) = found.ok_or(Error::TooLong)?;
    said.put(0, (version * 2 + 1).min(most - said.len));
    let mut bytes = said.bytes;
    let fill = [0xEC, 0x11].into_iter().cycle();
    bytes.extend(fill.take(most.div_ceil(8) - bytes.len()));
    // In two of the versions the last byte of data has four bits only.
    let half = most % 8 == 4;
    if half && let Some(last) = bytes.last_mut() {
        if said.len <= most - 4 {
            *last = 0;
        }
        *last &= 0xF0;
    }
    let all = woven(&bytes, 1, checks);
    let (first, second) = all.split_at(bytes.len());
    let side = 9 + 2 * version;
    let mut grid = Grid::new(side, side);
    grid.corner();
    for n in 8..side {
        grid.set(0, n, n % 2 == 0);
        grid.set(n, 0, n % 2 == 0);
    }
    for n in 1..9 {
        grid.set(8, n, false);
        grid.set(n, 8, false);
    }
    let first: Vec<bool> = bits(first).take(most).collect();
    grid.fill(side - 1, first.into_iter().chain(bits(second)));
    let made = [1, 4, 6, 7]
        .into_iter()
        .enumerate()
        .map(|(which, pattern)| {
            let mut new = Grid {
                dark: grid.dark.clone(),
                fixed: grid.fixed.clone(),
                ..grid
            };
            new.masked(pattern);
            let sign = number << 2 | which;
            let format = (sign << 10 | rest(sign, 0x537, 10)) ^ 0x4445;
            for n in 0..15 {
                let dark = format >> n & 1 == 1;
                if n < 8 {
                    new.set(n + 1, 8, dark);
                } else {
                    new.set(8, 15 - n, dark);
                }
            }
            // Many dark ones on the edges without a mark are good.
            let right = (1..side).filter(|n| new.is_dark(*n, side - 1)).count();
            let below = (1..side).filter(|n| new.is_dark(side - 1, *n)).count();
            (right.min(below) * 16 + right.max(below), new.dark)
        });
    // The first of the best.
    let best = made.reduce(|a, b| if b.0 > a.0 { b } else { a });
    Ok((side, best.map(|b| b.1).unwrap_or_default()))
}

/// Sizes of rMQR: rows, columns, bytes that correct a block, blocks and bytes of data for the levels M and H, bits of the counts.
type Long = (usize, usize, [Part; 2], [usize; 3]);
type Part = (usize, usize, usize);

#[rustfmt::skip]
const LONG: [Long; 32] = [
    (7, 43, [(7, 1, 6), (10, 1, 3)], [4, 3, 3]),
    (7, 59, [(9, 1, 12), (14, 1, 7)], [5, 5, 4]),
    (7, 77, [(12, 1, 20), (22, 1, 10)], [6, 5, 5]),
    (7, 99, [(16, 1, 28), (30, 1, 14)], [7, 6, 5]),
    (7, 139, [(24, 1, 44), (22, 2, 24)], [7, 6, 6]),
    (9, 43, [(9, 1, 12), (14, 1, 7)], [5, 5, 4]),
    (9, 59, [(12, 1, 21), (22, 1, 11)], [6, 5, 5]),
    (9, 77, [(18, 1, 31), (16, 2, 17)], [7, 6, 5]),
    (9, 99, [(24, 1, 42), (22, 2, 22)], [7, 6, 6]),
    (9, 139, [(18, 2, 63), (22, 3, 33)], [8, 7, 6]),
    (11, 27, [(8, 1, 7), (10, 1, 5)], [4, 4, 3]),
    (11, 43, [(12, 1, 19), (20, 1, 11)], [6, 5, 5]),
    (11, 59, [(16, 1, 31), (16, 2, 15)], [7, 6, 5]),
    (11, 77, [(24, 1, 43), (22, 2, 23)], [7, 6, 6]),
    (11, 99, [(16, 2, 57), (30, 2, 29)], [8, 7, 6]),
    (11, 139, [(24, 2, 84), (30, 3, 42)], [8, 7, 7]),
    (13, 27, [(9, 1, 12), (14, 1, 7)], [5, 5, 4]),
    (13, 43, [(14, 1, 27), (28, 1, 13)], [6, 6, 5]),
    (13, 59, [(22, 1, 38), (20, 2, 20)], [7, 6, 6]),
    (13, 77, [(16, 2, 53), (28, 2, 29)], [7, 7, 6]),
    (13, 99, [(20, 2, 73), (26, 3, 35)], [8, 7, 7]),
    (13, 139, [(20, 3, 106), (28, 4, 54)], [8, 8, 7]),
    (15, 43, [(18, 1, 33), (18, 2, 15)], [7, 6, 6]),
    (15, 59, [(26, 1, 48), (24, 2, 26)], [7, 7, 6]),
    (15, 77, [(18, 2, 67), (24, 3, 31)], [8, 7, 7]),
    (15, 99, [(24, 2, 88), (22, 4, 48)], [8, 7, 7]),
    (15, 139, [(24, 3, 127), (26, 5, 69)], [9, 8, 7]),
    (17, 43, [(22, 1, 39), (20, 2, 21)], [7, 6, 6]),
    (17, 59, [(16, 2, 56), (30, 2, 28)], [8, 7, 6]),
    (17, 77, [(22, 2, 78), (28, 3, 38)], [8, 7, 7]),
    (17, 99, [(20, 3, 100), (26, 4, 56)], [8, 8, 7]),
    (17, 139, [(20, 4, 152), (26, 6, 76)], [9, 8, 8]),
];

/// rMQR with 15 % correction, or 30 % with `high`: the one that takes the least room, or the least of those with so many rows.
pub(crate) fn long(
    data: &[u8],
    high: bool,
    rows: Option<usize>,
) -> Result<(usize, Vec<bool>), Error> {
    if rows.is_some_and(|r| !LONG.iter().any(|l| l.0 == r)) {
        return Err(Error::BadSize);
    }
    let mut best: Option<(usize, &Long, &Part, Bits)> = None;
    for (number, size) in LONG.iter().enumerate() {
        let (high_, wide, levels, counts) = size;
        let smaller = best
            .as_ref()
            .is_none_or(|(_, b, ..)| high_ * wide < b.0 * b.1);
        if rows.is_some_and(|r| r != *high_) || !smaller {
            continue;
        }
        let heads = Heads {
            bits: 3,
            signs: [1, 2, 3],
            counts: *counts,
        };
        let mut bits = Bits::default();
        let [usual, highest] = levels;
        let level = if high { highest } else { usual };
        if say(&mut bits, data, &heads, false).is_some() && bits.len <= level.2 * 8 {
            best = Some((number, size, level, bits));
        }
    }
    let (number, (rows, columns, ..), level, mut said) = best.ok_or(Error::TooLong)?;
    let (rows, columns, (checks, blocks, most)) = (*rows, *columns, *level);
    said.put(0, 3.min(most * 8 - said.len));
    let mut bytes = said.bytes;
    let fill = [0xEC, 0x11].into_iter().cycle();
    bytes.extend(fill.take(most - bytes.len()));
    let all = woven(&bytes, blocks, checks);

    let mut grid = Grid::new(columns, rows);
    for n in 0..columns {
        grid.set(0, n, n % 2 == 0);
        grid.set(rows - 1, n, n % 2 == 0);
    }
    for n in 0..rows {
        grid.set(n, 0, n % 2 == 0);
        grid.set(n, columns - 1, n % 2 == 0);
    }
    // The lines between, with a small square above and below.
    let between: &[usize] = match columns {
        43 => &[21],
        59 => &[19, 39],
        77 => &[25, 51],
        99 => &[23, 49, 75],
        139 => &[27, 55, 83, 111],
        _ => &[],
    };
    for at in between {
        for row in 1..rows - 1 {
            grid.set(row, *at, row % 2 == 0);
        }
        for from in [0, rows - 3] {
            for row in 0..3 {
                for column in 0..3 {
                    grid.set(from + row, at - 1 + column, (row, column) != (1, 1));
                }
            }
        }
    }
    grid.corner();
    if rows == 7 {
        // No light row has room below the mark.
        for n in 0..7 {
            grid.set(6, n, true);
        }
    }
    // The small mark in the lower right corner, and three modules in each of the others.
    for row in 0..5_usize {
        for column in 0..5_usize {
            let ring = row.abs_diff(2).max(column.abs_diff(2));
            grid.set(rows - 5 + row, columns - 5 + column, ring != 1);
        }
    }
    grid.set(0, columns - 2, true);
    grid.set(0, columns - 1, true);
    grid.set(1, columns - 1, true);
    grid.set(1, columns - 2, false);
    if rows > 7 {
        grid.set(rows - 1, 1, true);
        // With nine rows this is the light one below the mark.
        grid.set(rows - 2, 0, rows > 9);
        grid.set(rows - 2, 1, false);
    }
    let sign = usize::from(high) << 5 | number;
    let format = sign << 12 | rest(sign, 0x1F25, 12);
    for n in 0..18 {
        let (row, column) = (n % 5, n / 5);
        grid.set(1 + row, 8 + column, (format ^ 0x1FAB2) >> n & 1 == 1);
        let dark = (format ^ 0x20A7B) >> n & 1 == 1;
        if n < 15 {
            grid.set(rows - 6 + row, columns - 8 + column, dark);
        } else {
            grid.set(rows - 6, columns - 5 + row, dark);
        }
    }
    grid.fill(columns - 2, bits(&all));
    grid.masked(4);
    Ok((columns, grid.dark))
}
