//! Labels: everything is put into one picture of black and white dots, and that is what is shown and what is printed.

use std::sync::Mutex;

use cosmic_text::{
    Align as Side, Attrs, Buffer, Fallback, Family, FontSystem, Metrics, Shaping, SwashCache,
    Weight, Wrap, fontdb,
};

use unicode_script::Script;

use crate::code::Code;
use crate::draw::{GREY, write_png};
use crate::error::Error;
use crate::look::Look;
use crate::picture::Grey;

/// Typefaces for labels. Make it once and keep it; threads can share it, one at a time writes with it.
pub struct Fonts {
    inner: Mutex<Inner>,
}

struct Inner {
    system: FontSystem,
    letters: SwashCache,
    /// The families by their names, in order.
    order: Vec<String>,
}

/// Letters kept ready at most: some MB of the usual sizes.
const LETTERS: usize = 4096;

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fonts").finish_non_exhaustive()
    }
}

impl Fonts {
    /// Takes typefaces: TTF, OTF, TTC, OTC. `families` says which to use and in what order: each word is written with the first that has its letters. Empty: all, in the order they are given.
    pub fn new(fonts: impl IntoIterator<Item = Vec<u8>>, families: &[&str]) -> Result<Self, Error> {
        let mut read = fontdb::Database::new();
        let mut before = 0;
        for (n, font) in fonts.into_iter().enumerate() {
            read.load_font_data(font);
            if read.len() == before {
                return Err(Error::BadFont(n));
            }
            before = read.len();
        }
        let named = |f: &fontdb::FaceInfo| f.families.first().map(|(name, _)| name.clone());
        let mut order: Vec<String> = families.iter().map(|f| (*f).to_owned()).collect();
        if order.is_empty() {
            for name in read.faces().filter_map(named) {
                if !order.contains(&name) {
                    order.push(name);
                }
            }
        }
        let mut db = fontdb::Database::new();
        for (n, family) in order.iter().enumerate() {
            let place = ORDER.get(n).ok_or(Error::BadFont(n))?;
            let known = |f: &&fontdb::FaceInfo| f.families.iter().any(|(name, _)| name == family);
            let mut faces = read.faces().filter(known).peekable();
            if faces.peek().is_none() {
                return Err(Error::NoFamily(family.clone()));
            }
            for face in faces {
                let mut face = face.clone();
                face.families = vec![((*place).to_owned(), fontdb::Language::English_UnitedStates)];
                db.push_face_info(face);
            }
        }
        if order.is_empty() {
            return Err(Error::BadFont(0));
        }
        let system = FontSystem::new_with_locale_and_db_and_fallback("en".to_owned(), db, InOrder);
        Ok(Self {
            inner: Mutex::new(Inner {
                system,
                letters: SwashCache::new(),
                order,
            }),
        })
    }
}

/// What the families are called inside, by their order: it is looked through by names that never change.
const ORDER: [&str; 32] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z", "A", "B", "C", "D", "E", "F",
];

/// The families one after the other, on every system the same.
struct InOrder;

impl Fallback for InOrder {
    fn common_fallback(&self) -> &[&'static str] {
        &ORDER
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }

    fn script_fallback(&self, _: Script, _: &str) -> &[&'static str] {
        &[]
    }
}

/// Where lines of text begin or end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// At the left.
    #[default]
    Left,
    /// In the middle.
    Center,
    /// At the right.
    Right,
}

/// How text is written, and where. Lengths are millimetres, the size of letters is points.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// From the left edge of the label.
    pub x: f64,
    /// From the upper edge.
    pub y: f64,
    /// How wide a line may be. Without it a line goes on until the text breaks it.
    pub width: Option<f64>,
    /// Lines at most. A text that needs more is made smaller, down to `least`; if that is not enough it is an error.
    pub lines: usize,
    /// How high the letters are, in points: 72 are an inch.
    pub size: f64,
    /// How small they may become so that the text fits.
    pub least: f64,
    /// Bold. A typeface without bold letters is made thicker.
    pub bold: bool,
    /// Where in `width` a line is.
    pub align: Align,
    /// The family to write with, one of [`Fonts`]; empty: the first.
    pub family: String,
    /// White letters, for a bar that is there already.
    pub white: bool,
    /// Turned so many quarters to the right; to the left if below nought.
    pub turn: i32,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: None,
            lines: 1,
            size: 10.0,
            least: 10.0,
            bold: false,
            align: Align::Left,
            family: String::new(),
            white: false,
            turn: 0,
        }
    }
}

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
struct Block {
    width: usize,
    height: usize,
    dots: Vec<bool>,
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

    /// Writes text. The error is `too_long` if it does not fit into `width` and `lines`, and `no_glyph` if no typeface has a letter.
    pub fn text(&mut self, fonts: &Fonts, words: &str, how: &Text) -> Result<Area, Error> {
        let block = self.written(fonts, words, how)?;
        self.put(&block, how.x, how.y, !how.white)
    }

    /// The place a text would take, without writing it: to put it in the middle of something. What is outside the label is no error here.
    pub fn measure(&self, fonts: &Fonts, words: &str, how: &Text) -> Result<Area, Error> {
        let block = self.written(fonts, words, how)?;
        Ok(Area {
            x: how.x,
            y: how.y,
            width: self.mm(block.width),
            height: self.mm(block.height),
        })
    }

    fn written(&self, fonts: &Fonts, words: &str, how: &Text) -> Result<Block, Error> {
        let fine = |n: f64| n.is_finite() && (1.0..=2000.0).contains(&n);
        if !fine(how.size) || !fine(how.least) || how.lines == 0 {
            return Err(Error::BadSize);
        }
        if words.trim().is_empty() {
            return Err(Error::Empty);
        }
        // More than any label holds.
        if words.len() > 20_000 {
            return Err(Error::TooLong);
        }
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
        // Whoever wrote with it before may have failed; what it keeps is whole all the same.
        let mut inner = fonts.inner.lock().unwrap_or_else(|e| e.into_inner());
        let block = inner.write(words, how, width, self.dpi, how.size)?;
        Ok(block.turned(how.turn))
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

impl Inner {
    /// Lays the text out, smaller and smaller until it fits.
    fn write(
        &mut self,
        words: &str,
        how: &Text,
        width: Option<usize>,
        dpi: u32,
        size: f64,
    ) -> Result<Block, Error> {
        let (mut large, mut small) = (size, how.least.min(size));
        let mut fits = self.lay(words, how, width, dpi, large)?;
        if fits.is_none() {
            // Halfway between what is too large and what fits, to a tenth of a point.
            fits = self.lay(words, how, width, dpi, small)?;
            while fits.is_some() && large - small > 0.1 {
                let middle = f64::midpoint(large, small);
                match self.lay(words, how, width, dpi, middle)? {
                    Some(buffer) => {
                        fits = Some(buffer);
                        small = middle;
                    }
                    None => large = middle,
                }
            }
        }
        let buffer = fits.ok_or(Error::TooLong)?;
        self.draw(&buffer, how, width)
    }

    /// None if it is too wide, or has too many lines.
    fn lay(
        &mut self,
        words: &str,
        how: &Text,
        width: Option<usize>,
        dpi: u32,
        size: f64,
    ) -> Result<Option<Buffer>, Error> {
        let dots = (size * f64::from(dpi) / 72.0) as f32;
        let mut buffer = Buffer::new_empty(Metrics::new(dots, (dots * 1.3).ceil()));
        buffer.set_wrap(if width.is_some() {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        });
        buffer.set_size(width.map(|w| w as f32), None);
        let place = self.order.iter().position(|f| *f == how.family);
        let place = place.or(how.family.is_empty().then_some(0));
        let place = place.ok_or_else(|| Error::NoFamily(how.family.clone()))?;
        let family = ORDER.get(place).copied().unwrap_or_default();
        let weight = if how.bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        };
        let attrs = Attrs::new().family(Family::Name(family)).weight(weight);
        let side = match how.align {
            Align::Left => Side::Left,
            Align::Center => Side::Center,
            Align::Right => Side::Right,
        };
        let words = words.trim_end_matches(['\n', '\r']);
        buffer.set_text(words, &attrs, Shaping::Advanced, Some(side));
        buffer.shape_until_scroll(&mut self.system, false);
        let mut lines = 0;
        let mut fits = true;
        for run in buffer.layout_runs() {
            lines += 1;
            fits &= width.is_none_or(|w| run.line_w <= w as f32 + 0.5);
            for glyph in run.glyphs.iter().filter(|g| g.glyph_id == 0) {
                let letters = run.text.get(glyph.start..glyph.end).unwrap_or_default();
                if let Some(letter) = letters
                    .chars()
                    .find(|c| !c.is_whitespace() && !c.is_control())
                {
                    return Err(Error::NoGlyph(letter));
                }
            }
        }
        Ok((fits && lines <= how.lines).then_some(buffer))
    }

    fn draw(&mut self, buffer: &Buffer, how: &Text, width: Option<usize>) -> Result<Block, Error> {
        let high = buffer.metrics().line_height;
        let lines = buffer.layout_runs().count();
        let widest = buffer
            .layout_runs()
            .map(|r| r.line_w)
            .fold(0.0, f32::max)
            .ceil() as usize;
        // Letters may reach a little beyond their place.
        let (width, height) = (
            width.unwrap_or(widest + 1).max(1),
            (high * lines as f32) as usize,
        );
        if width * height > 100_000_000 {
            return Err(Error::BadSize);
        }
        let mut dots = vec![false; width * height];
        if self.letters.image_cache.len() > LETTERS {
            self.letters.image_cache.clear();
        }
        // The same for all typefaces, so that what stands side by side is on one line.
        let base = (buffer.metrics().font_size * 1.04).round();
        for run in buffer.layout_runs() {
            let down = (run.line_top + base).round();
            for glyph in run.glyphs {
                let weight = self
                    .system
                    .db()
                    .face(glyph.font_id)
                    .map_or(400, |f| f.weight.0);
                let thicker = if how.bold && weight < 600 {
                    (glyph.font_size / 24.0).round().max(1.0) as i32
                } else {
                    0
                };
                let place = glyph.physical((0.0, down), 1.0);
                let Some(image) = self.letters.get_image(&mut self.system, place.cache_key) else {
                    continue;
                };
                let deep = image.data.len()
                    / (image.placement.width * image.placement.height).max(1) as usize;
                let (left, top) = (
                    place.x + image.placement.left,
                    place.y - image.placement.top,
                );
                let rows = image
                    .data
                    .chunks((image.placement.width as usize * deep).max(1));
                for (y, row) in rows.enumerate() {
                    let y = top + y as i32;
                    for (x, dot) in row.chunks(deep.max(1)).enumerate() {
                        // Of a coloured letter how much of it is there.
                        if dot.last().is_none_or(|ink| *ink < 112) {
                            continue;
                        }
                        for more in 0..=thicker {
                            let x = left + x as i32 + more;
                            let inside =
                                (0..width as i32).contains(&x) && (0..height as i32).contains(&y);
                            if inside
                                && let Some(dot) = dots.get_mut(y as usize * width + x as usize)
                            {
                                *dot = true;
                            }
                        }
                    }
                }
            }
        }
        Ok(Block {
            width,
            height,
            dots,
        })
    }
}
