//! The languages of printers.

use std::io::Write as _;

use crate::label::Label;

/// What a graphic field of ZPL holds at most, in bytes.
const FIELD: usize = 99_999;

impl Label {
    /// The rows and bytes with something black on them, in pieces of at most `most` bytes and `rows` rows: from which row, from which byte, how many bytes wide, how many rows.
    fn pieces(&self, most: usize, rows: usize) -> Vec<(usize, usize, usize, usize)> {
        let mut out = Vec::new();
        let step = (most / self.row).clamp(1, rows);
        for from in (0..self.height).step_by(step) {
            let to = (from + step).min(self.height);
            let part = self
                .dots
                .get(from * self.row..to * self.row)
                .unwrap_or_default();
            let lines = || part.chunks(self.row).enumerate();
            let black = |(_, row): &(usize, &[u8])| row.iter().any(|b| *b != 0);
            let Some((first, _)) = lines().find(black) else {
                continue;
            };
            let last = lines().rfind(black).map_or(first, |(n, _)| n);
            let left = lines()
                .filter_map(|(_, row)| row.iter().position(|b| *b != 0))
                .min();
            let right = lines()
                .filter_map(|(_, row)| row.iter().rposition(|b| *b != 0))
                .max();
            let (left, right) = (left.unwrap_or(0), right.unwrap_or(0));
            out.push((from + first, left, right + 1 - left, last + 1 - first));
        }
        out
    }

    fn part(
        &self,
        (top, left, wide, high): (usize, usize, usize, usize),
    ) -> impl Iterator<Item = &[u8]> {
        let rows = self.dots.chunks(self.row).skip(top).take(high);
        rows.map(move |row| row.get(left..left + wide).unwrap_or_default())
    }

    /// For label printers that know ZPL: Zebra, and most others in one of their modes. Send it as it is, to port 9100 for one. It is printed so many times.
    pub fn zpl(&self, copies: u32) -> Vec<u8> {
        let mut out = format!("^XA^PW{}^LL{}^LH0,0^LS0\n", self.width, self.height).into_bytes();
        for piece in self.pieces(FIELD, usize::MAX) {
            let (top, left, wide, high) = piece;
            let bytes = wide * high;
            let _ = write!(out, "^FO{},{top}^GFA,{bytes},{bytes},{wide},", left * 8);
            let mut before: &[u8] = &[];
            for row in self.part(piece) {
                // The same as the row above.
                if row == before {
                    out.push(b':');
                    continue;
                }
                hex(&mut out, row);
                before = row;
            }
            out.extend_from_slice(b"^FS\n");
        }
        let _ = writeln!(out, "^PQ{}^XZ", copies.max(1));
        out
    }

    /// For label printers that know TSPL: TSC, and many made in China. `gap` is the space between two labels in millimetres, 0 for paper without.
    pub fn tspl(&self, copies: u32, gap: f64) -> Vec<u8> {
        let (wide, high) = self.size();
        let mut out = format!("SIZE {wide:.2} mm,{high:.2} mm\r\nGAP {gap:.2} mm,0 mm\r\nDIRECTION 1\r\nREFERENCE 0,0\r\nCLS\r\n").into_bytes();
        for piece in self.pieces(FIELD, usize::MAX) {
            let (top, left, wide, high) = piece;
            let _ = write!(out, "BITMAP {},{top},{wide},{high},0,", left * 8);
            for row in self.part(piece) {
                // 0 is black there.
                out.extend(row.iter().map(|b| !b));
            }
            out.extend_from_slice(b"\r\n");
        }
        let _ = write!(out, "PRINT 1,{}\r\n", copies.max(1));
        out
    }

    /// For receipt printers, which know ESC/POS. `cut` cuts the paper behind it.
    pub fn escpos(&self, cut: bool) -> Vec<u8> {
        let mut out = b"\x1B@".to_vec();
        // Few rows at once: small printers keep no more.
        const ROWS: usize = 128;
        for (n, rows) in self.dots.chunks(self.row * ROWS).enumerate() {
            let high = rows.len() / self.row;
            debug_assert!(n * ROWS + high <= self.height);
            out.extend_from_slice(b"\x1Dv0\0");
            out.extend_from_slice(&(self.row as u16).to_le_bytes());
            out.extend_from_slice(&(high as u16).to_le_bytes());
            out.extend_from_slice(rows);
        }
        if cut {
            // Moves on until the end is past the knife.
            out.extend_from_slice(b"\x1DVB\0");
        }
        out
    }
}

/// A row in hexadecimal digits, with ZPL's short forms: G to Y are 1 to 19 times the next digit, g to z 20 to 400 times; a comma is white to the end, ! black.
fn hex(out: &mut Vec<u8>, row: &[u8]) {
    let digit = |n: usize| {
        row.get(n / 2)
            .map(|b| if n.is_multiple_of(2) { b >> 4 } else { b & 15 })
    };
    let count = row.len() * 2;
    let mut at = 0;
    while let Some(now) = digit(at) {
        let mut long = 1;
        while digit(at + long) == Some(now) {
            long += 1;
        }
        at += long;
        if at == count && (now == 0 || now == 15) {
            out.push(if now == 0 { b',' } else { b'!' });
            return;
        }
        let letter = b"0123456789ABCDEF"
            .get(usize::from(now))
            .copied()
            .unwrap_or(b'0');
        while long > 0 {
            if long < 3 {
                out.extend(std::iter::repeat_n(letter, long));
                break;
            }
            let much = long.min(419);
            if much >= 20 {
                out.push(b'f' + (much / 20) as u8);
            }
            if !much.is_multiple_of(20) {
                out.push(b'F' + (much % 20) as u8);
            }
            out.push(letter);
            long -= much;
        }
    }
}
