//! Labels: everything is put into one picture of black and white dots, and that is what is shown and what is printed.

use crate::code::Code;
use crate::draw::{GREY, write_png};
use crate::error::Error;
use crate::look::Look;
use crate::picture::Grey;
use crate::words::{Fonts, Text, Written};

/// The place something takes on a label, in millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// From the left edge of the label.
    pub x: f64,
    /// From the upper edge.
    pub y: f64,
    /// How wide it is.
    pub width: f64,
    /// How high it is.
    pub height: f64,
}

/// A label or a receipt, in the dots of its printer.
#[derive(Clone, Debug)]
pub struct Label {
    pub(crate) dpi: u32,
    pub(crate) width: usize,
    pub(crate) height: usize,
    /// Bytes a row.
    pub(crate) row: usize,
    /// Eight dots a byte, the first highest; 1 is black.
    pub(crate) dots: Vec<u8>,
}

/// Black dots that are not on the label yet, one a byte.
pub(crate) struct Block {
    pub width: usize,
    pub height: usize,
    pub dots: Vec<bool>,
}

impl Block {
    fn turned(self, quarters: i32) -> Self {
        let (w, h) = (self.width, self.height);
        let at = |x: usize, y: usize| self.dots.get(y * w + x).copied().unwrap_or(false);
        let (width, height) = if quarters % 2 == 0 { (w, h) } else { (h, w) };
        let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let dots = match quarters.rem_euclid(4) {
            1 => all.map(|(x, y)| at(y, h - 1 - x)).collect(),
            2 => all.map(|(x, y)| at(w - 1 - x, h - 1 - y)).collect(),
            3 => all.map(|(x, y)| at(w - 1 - y, x)).collect(),
            _ => return self,
        };
        Self {
            width,
            height,
            dots,
        }
    }
}

impl Label {
    /// An empty one, in millimetres, for a printer with so many dots an inch: usually 203, 300 or 600.
    pub fn new(width: f64, height: f64, dpi: u32) -> Result<Self, Error> {
        let fine = |n: f64| n.is_finite() && n > 0.0 && n <= 5000.0;
        if !fine(width) || !fine(height) || !(50..=1200).contains(&dpi) {
            return Err(Error::BadSize);
        }
        let dots = |mm: f64| (mm * f64::from(dpi) / 25.4).round() as usize;
        let (width, height) = (dots(width), dots(height));
        if width == 0 || height == 0 || width * height > 100_000_000 {
            return Err(Error::BadSize);
        }
        let row = width.div_ceil(8);
        Ok(Self {
            dpi,
            width,
            height,
            row,
            dots: vec![0; row * height],
        })
    }

    /// Its size now, in millimetres.
    pub fn size(&self) -> (f64, f64) {
        (self.mm(self.width), self.mm(self.height))
    }

    pub(crate) fn mm(&self, dots: usize) -> f64 {
        dots as f64 * 25.4 / f64::from(self.dpi)
    }

    /// Millimetres in dots; what is none, or lies before the edge, is an error.
    fn dot(&self, mm: f64) -> Result<usize, Error> {
        let dots = (mm * f64::from(self.dpi) / 25.4).round();
        if !dots.is_finite() {
            return Err(Error::BadSize);
        }
        if dots < 0.0 || dots > self.width.max(self.height) as f64 {
            return Err(Error::Outside);
        }
        Ok(dots as usize)
    }

    /// From which dot to which something reaches, by where it begins and how long it is: what ends where another begins touches it, and what is as wide as the label fits. At least one dot.
    fn span(&self, from: f64, long: f64, most: usize) -> Result<(usize, usize), Error> {
        let start = self.dot(from)?;
        if !(0.0..=10_000.0).contains(&long) {
            return Err(if long.is_finite() {
                Error::Outside
            } else {
                Error::BadSize
            });
        }
        let end = ((from + long) * f64::from(self.dpi) / 25.4).round() as usize;
        let end = end.max(start + 1);
        // The label itself is a whole number of dots, half a dot less than asked for.
        let end = if end == most + 1 && start < most {
            most
        } else {
            end
        };
        if end > most {
            return Err(Error::Outside);
        }
        Ok((start, end - start))
    }

    /// Makes the dots of a row black, or white.
    fn run(&mut self, x: usize, y: usize, long: usize, black: bool) {
        let row = self
            .dots
            .get_mut(y * self.row..(y + 1) * self.row)
            .unwrap_or_default();
        let (from, to) = (x, x + long);
        for (n, byte) in row
            .iter_mut()
            .enumerate()
            .take(to.div_ceil(8))
            .skip(from / 8)
        {
            let left = 0xFF_u8 >> from.saturating_sub(n * 8).min(7);
            let right = 0xFF_u8 << ((n + 1) * 8).saturating_sub(to).min(7);
            if black {
                *byte |= left & right;
            } else {
                *byte &= !(left & right);
            }
        }
    }

    fn put(&mut self, block: &Block, x: f64, y: f64, black: bool) -> Result<Area, Error> {
        // What is one dot too far, by rounding, is moved.
        let near = |at: usize, long: usize, most: usize| {
            let at = if at + long == most + 1 {
                at.checked_sub(1)
            } else {
                Some(at)
            };
            at.filter(|at| at + long <= most).ok_or(Error::Outside)
        };
        let left = near(self.dot(x)?, block.width, self.width)?;
        let top = near(self.dot(y)?, block.height, self.height)?;
        for (n, row) in block.dots.chunks(block.width.max(1)).enumerate() {
            let mut at = left;
            for run in row.chunk_by(|a, b| a == b) {
                if run.first().is_some_and(|dot| *dot) {
                    self.run(at, top + n, run.len(), black);
                }
                at += run.len();
            }
        }
        Ok(Area {
            x: self.mm(left),
            y: self.mm(top),
            width: self.mm(block.width),
            height: self.mm(block.height),
        })
    }

    /// Puts a barcode on it, its upper left corner here, turned so many quarters to the right.
    pub fn code(
        &mut self,
        code: &Code,
        look: &Look,
        x: f64,
        y: f64,
        turn: i32,
    ) -> Result<Area, Error> {
        let sheet = code.sheet(look, self.dpi)?;
        let (width, height) = (sheet.width, sheet.height);
        let block = Block {
            width,
            height,
            dots: sheet.all_ink().iter().map(|ink| *ink >= 128).collect(),
        };
        self.put(&block.turned(turn), x, y, true)
    }

    /// Fills a rectangle with black: a line, or a bar.
    pub fn bar(&mut self, x: f64, y: f64, width: f64, height: f64) -> Result<Area, Error> {
        let (left, wide) = self.span(x, width, self.width)?;
        let (top, high) = self.span(y, height, self.height)?;
        for y in top..top + high {
            self.run(left, y, wide, true);
        }
        Ok(Area {
            x: self.mm(left),
            y: self.mm(top),
            width: self.mm(wide),
            height: self.mm(high),
        })
    }

    /// Draws a frame, its lines so thick, inside this rectangle.
    pub fn frame(
        &mut self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        thick: f64,
    ) -> Result<Area, Error> {
        if thick * 2.0 > width.min(height) {
            return Err(Error::BadSize);
        }
        let (left, wide) = self.span(x, width, self.width)?;
        let (top, high) = self.span(y, height, self.height)?;
        let thick = self.dot(thick)?.max(1);
        for n in 0..high {
            if n < thick || n >= high - thick.min(high) {
                self.run(left, top + n, wide, true);
            } else {
                self.run(left, top + n, thick.min(wide), true);
                self.run(
                    left + wide - thick.min(wide),
                    top + n,
                    thick.min(wide),
                    true,
                );
            }
        }
        Ok(Area {
            x: self.mm(left),
            y: self.mm(top),
            width: self.mm(wide),
            height: self.mm(high),
        })
    }

    /// Puts a PNG or a JPEG into this rectangle, as large as fits, never distorted, at its upper left corner. `shades`: greys become more or fewer dots, for photographs; else what is darker than the middle is black, for logos.
    pub fn picture(
        &mut self,
        bytes: &[u8],
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        shades: bool,
    ) -> Result<Area, Error> {
        if width <= 0.0 || height <= 0.0 {
            return Err(Error::BadSize);
        }
        let (_, wide) = self.span(x, width, self.width)?;
        let (_, high) = self.span(y, height, self.height)?;
        let picture = Grey::open(bytes)?;
        let by = (wide as f64 / picture.width as f64).min(high as f64 / picture.height as f64);
        let long = |n: usize| ((n as f64 * by).round() as usize).max(1);
        let sized = picture.sized(
            long(picture.width).min(wide),
            long(picture.height).min(high),
        );
        let dots = if shades {
            scattered(&sized)
        } else {
            sized.dots.iter().map(|dot| *dot < 128).collect()
        };
        let block = Block {
            width: sized.width,
            height: sized.height,
            dots,
        };
        self.put(&block, x, y, true)
    }

    /// Writes text. It is `too_long` if it does not fit into `width` and `lines` and may not be cut, and `no_glyph` if no typeface has a letter and nothing stands in for it.
    pub fn text(&mut self, fonts: &Fonts, words: &str, how: &Text) -> Result<Written, Error> {
        let (block, mut written) = self.written(fonts, words, how)?;
        written.area = self.put(&block, how.x, how.y, !how.white)?;
        Ok(written)
    }

    /// What [`Label::text`] would give, without writing it: to put it in the middle of something, or to see first whether all of it fits. What is outside the label is no error here.
    pub fn measure(&self, fonts: &Fonts, words: &str, how: &Text) -> Result<Written, Error> {
        let (block, mut written) = self.written(fonts, words, how)?;
        written.area = Area {
            x: how.x,
            y: how.y,
            width: self.mm(block.width),
            height: self.mm(block.height),
        };
        Ok(written)
    }

    fn written(&self, fonts: &Fonts, words: &str, how: &Text) -> Result<(Block, Written), Error> {
        // Turned by a quarter it goes down or up.
        let (from, most) = if how.turn % 2 == 0 {
            (how.x, self.width)
        } else {
            (how.y, self.height)
        };
        let width = match how.width {
            None => None,
            Some(width) if width > 0.0 => Some(self.span(from, width, most)?.1),
            Some(_) => return Err(Error::BadSize),
        };
        let (block, written) = fonts.write(words, how, width, self.dpi)?;
        Ok((block.turned(how.turn), written))
    }

    /// Cuts it off so far below the last black dot, in millimetres: for receipts, whose length nobody knows before.
    pub fn trim(&mut self, below: f64) -> Result<(), Error> {
        let below = self.dot(below)?;
        let last = self
            .dots
            .iter()
            .rposition(|b| *b != 0)
            .map_or(0, |n| n / self.row + 1);
        self.height = (last + below).clamp(1, self.height);
        self.dots.truncate(self.height * self.row);
        Ok(())
    }

    /// As a PNG: exactly what is printed.
    pub fn png(&self) -> Vec<u8> {
        // 1 is white there.
        let rows: Vec<u8> = self.dots.iter().map(|b| !b).collect();
        write_png(
            self.width,
            self.height,
            (GREY.0, png::BitDepth::One),
            &rows,
            f64::from(self.dpi),
        )
    }
}

/// Greys as black dots among white ones: what a dot is too light or too dark goes to those beside it, as Floyd and Steinberg do.
fn scattered(picture: &Grey) -> Vec<bool> {
    let wide = picture.width;
    let mut out = Vec::with_capacity(picture.dots.len());
    // One more on either side.
    let mut now = vec![0_i32; wide + 2];
    let mut next = vec![0_i32; wide + 2];
    for row in picture.dots.chunks(wide) {
        next.fill(0);
        for (x, dot) in row.iter().enumerate() {
            let value = i32::from(*dot) + now.get(x + 1).copied().unwrap_or(0) / 16;
            let black = value < 128;
            out.push(black);
            let over = value - if black { 0 } else { 255 };
            let give = |line: &mut Vec<i32>, at: usize, much: i32| {
                if let Some(dot) = line.get_mut(at) {
                    *dot += over * much;
                }
            };
            give(&mut now, x + 2, 7);
            give(&mut next, x, 3);
            give(&mut next, x + 1, 5);
            give(&mut next, x + 2, 1);
        }
        std::mem::swap(&mut now, &mut next);
    }
    out
}
