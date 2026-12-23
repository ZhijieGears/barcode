//! Text on labels: typefaces, how large it may be, and what is done where it does not fit.

use std::sync::Mutex;

use cosmic_text::{
    Align as Side, Attrs, Buffer, Fallback, Family, FontSystem, Metrics, Shaping, SwashCache,
    Weight, Wrap, fontdb,
};
use unicode_script::Script;

use crate::error::Error;
use crate::label::{Area, Block};

/// Typefaces for labels. Make it once and keep it; threads can share it, one at a time writes with it.
pub struct Fonts {
    inner: Mutex<Inner>,
    /// The families by their names, in order.
    order: Vec<String>,
}

struct Inner {
    system: FontSystem,
    letters: SwashCache,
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
            }),
            order,
        })
    }

    /// The families it writes with, in order. Of files whose families nobody knows: `Fonts::new(files, &[])?.families()`.
    pub fn families(&self) -> &[String] {
        &self.order
    }

    /// Lays the text out, as large as it may be, and draws it. Where it stands is not known here.
    pub(crate) fn write(
        &self,
        words: &str,
        how: &Text,
        width: Option<usize>,
        dpi: u32,
    ) -> Result<(Block, Written), Error> {
        let fine = |n: f64| n.is_finite() && (1.0..=2000.0).contains(&n);
        if !fine(how.size) || !how.least.is_none_or(fine) || how.lines == 0 {
            return Err(Error::BadSize);
        }
        if words.trim().is_empty() {
            return Err(Error::Empty);
        }
        // More than any label holds.
        if words.len() > 20_000 {
            return Err(Error::TooLong);
        }
        let place = if how.family.is_empty() {
            Some(0)
        } else {
            self.order.iter().position(|f| *f == how.family)
        };
        let family = place.and_then(|n| ORDER.get(n).copied());
        let family = family.ok_or_else(|| Error::NoFamily(how.family.clone()))?;
        // Whoever wrote with it before may have failed; what it keeps is whole all the same.
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let page = Page {
            inner: &mut inner,
            buffer: Buffer::new_empty(metrics(how.size, dpi)),
            how,
            family,
            width,
            dpi,
        };
        page.write(words)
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
    /// Lines at most, one without it; `usize::MAX` for as many as it takes.
    pub lines: usize,
    /// How high the letters are, in points: 72 are an inch.
    pub size: f64,
    /// How small they may become so that the text fits into `width` and `lines`. Without it they stay as they are. A word is broken only if it is wider than a line even then.
    pub least: Option<f64>,
    /// Text that does not fit even so ends with `…`, or three dots if no typeface has it, and [`Written::rest`] is what was left out. Without it that is `too_long`.
    pub cut: bool,
    /// Stands for each letter that no typeface has, and [`Written::missing`] says which. `□` is always there, any other has to be in a typeface. Without it that is `no_glyph`.
    pub instead: Option<char>,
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
            least: None,
            cut: false,
            instead: None,
            bold: false,
            align: Align::Left,
            family: String::new(),
            white: false,
            turn: 0,
        }
    }
}

/// What became of a text on a label.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// The place it took.
    pub area: Area,
    /// How high its letters are, in points: less than [`Text::size`] if it was made smaller.
    pub size: f64,
    /// What did not fit and is not there, if [`Text::cut`] allows it; empty: all of it is there.
    pub rest: String,
    /// The letters no typeface has, each once, if [`Text::instead`] stands for them; empty: there are none.
    pub missing: Vec<char>,
}

/// What stands for a missing letter even if no typeface has it: then it is drawn here.
const BOX: char = '□';

fn metrics(size: f64, dpi: u32) -> Metrics {
    let dots = (size * f64::from(dpi) / 72.0) as f32;
    Metrics::new(dots, (dots * 1.3).ceil())
}

/// How a text lies: its lines, and how many of them are wider than they may be.
struct Lay {
    lines: usize,
    wide: usize,
}

/// One text, while it is laid out.
struct Page<'a> {
    inner: &'a mut Inner,
    buffer: Buffer,
    how: &'a Text,
    /// Its name inside.
    family: &'static str,
    width: Option<usize>,
    dpi: u32,
}

impl Page<'_> {
    fn write(mut self, words: &str) -> Result<(Block, Written), Error> {
        let words = words.replace("\r\n", "\n").replace('\r', "\n");
        let words = words.trim_end_matches('\n');
        let (text, missing) = self.known(words)?;
        let mut written = Written {
            missing,
            ..Written::default()
        };
        let least = self.how.least.unwrap_or(self.how.size).min(self.how.size);
        match self.fit(least) {
            Some(size) => written.size = size,
            None if self.how.cut => {
                let there = self.cut(&text, least)?;
                // Whatever stands for a letter is one letter, too.
                written.rest = words.chars().skip(there).collect();
                written.rest = written.rest.trim_start().to_owned();
                written.size = least;
            }
            None => return Err(Error::TooLong),
        }
        let block = self.inner.draw(&self.buffer, self.how, self.width)?;
        Ok((block, written))
    }

    fn set(&mut self, text: &str) {
        let weight = if self.how.bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        };
        let attrs = Attrs::new()
            .family(Family::Name(self.family))
            .weight(weight);
        let side = match self.how.align {
            Align::Left => Side::Left,
            Align::Center => Side::Center,
            Align::Right => Side::Right,
        };
        self.buffer
            .set_text(text, &attrs, Shaping::Advanced, Some(side));
    }

    /// Lays it out in this size. Words that are wider than a line are `broken`, or stand out of it.
    fn lay(&mut self, size: f64, broken: bool) -> Lay {
        self.buffer.set_metrics(metrics(size, self.dpi));
        self.buffer.set_wrap(match self.width {
            None => Wrap::None,
            Some(_) if broken => Wrap::WordOrGlyph,
            Some(_) => Wrap::Word,
        });
        let width = self.width.map(|w| w as f32);
        self.buffer.set_size(width, None);
        self.buffer
            .shape_until_scroll(&mut self.inner.system, false);
        let mut lay = Lay { lines: 0, wide: 0 };
        for run in self.buffer.layout_runs() {
            lay.lines += 1;
            lay.wide += usize::from(width.is_some_and(|w| run.line_w > w + 0.5));
        }
        lay
    }

    /// Takes the text, with something in the place of letters that no typeface has, and says which these are.
    fn known(&mut self, words: &str) -> Result<(String, Vec<char>), Error> {
        let instead = self.how.instead;
        if let Some(letter) = instead.filter(|l| *l != BOX) {
            // Known at once, not on the day when a letter is missing.
            self.set(letter.encode_utf8(&mut [0; 4]));
            if letter.is_whitespace() || letter.is_control() || self.lacks().is_some() {
                return Err(Error::NoGlyph(letter));
            }
        }
        let (mut text, mut missing) = (words.to_owned(), Vec::new());
        self.set(&text);
        while let Some(letter) = self.lacks() {
            let instead = instead.ok_or(Error::NoGlyph(letter))?;
            missing.push(letter);
            text = text.replace(letter, instead.encode_utf8(&mut [0; 4]));
            self.set(&text);
        }
        Ok((text, missing))
    }

    /// The first letter that no typeface has. The text has to be set again behind it.
    fn lacks(&mut self) -> Option<char> {
        let first = self.lacking()?;
        // A letter and the signs above it are drawn as one: which of them is it?
        for letter in first.chars() {
            self.set(letter.encode_utf8(&mut [0; 4]));
            if self.lacking().is_some() {
                return Some(letter);
            }
        }
        first.chars().next()
    }

    /// The first letters drawn as one that no typeface has, without those that need none.
    fn lacking(&mut self) -> Option<String> {
        self.lay(self.how.size, false);
        let boxes = self.how.instead == Some(BOX);
        let shown = |c: &char| !c.is_whitespace() && !c.is_control() && !(boxes && *c == BOX);
        self.buffer.layout_runs().find_map(|run| {
            let mut none = run.glyphs.iter().filter(|g| g.glyph_id == 0);
            none.find_map(|glyph| {
                let letters = run.text.get(glyph.start..glyph.end).unwrap_or_default();
                let letters: String = letters.chars().filter(shown).collect();
                (!letters.is_empty()).then_some(letters)
            })
        })
    }

    /// Lays it out in the largest size that fits, not below `least`, and says which it is.
    fn fit(&mut self, least: f64) -> Option<f64> {
        let (size, lines) = (self.how.size, self.how.lines);
        let first = self.lay(size, false);
        if first.lines <= lines && first.wide == 0 {
            return Some(size);
        }
        // Words that are wider than a line even in the smallest letters: they, and no others, are broken.
        let wide = if least < size {
            self.lay(least, false).wide
        } else {
            first.wide
        };
        let mut fits = |size: f64| {
            if wide == 0 {
                let lay = self.lay(size, false);
                return lay.lines <= lines && lay.wide == 0;
            }
            if self.lay(size, false).wide > wide {
                return false;
            }
            let lay = self.lay(size, true);
            lay.lines <= lines && lay.wide == 0
        };
        if wide > 0 && fits(size) {
            return Some(size);
        }
        if !fits(least) {
            return None;
        }
        // Halfway between what is too large and what fits, to a tenth of a point.
        let (mut large, mut small) = (size, least);
        let mut last = true;
        while large - small > 0.1 {
            let middle = f64::midpoint(large, small);
            last = fits(middle);
            if last {
                small = middle;
            } else {
                large = middle;
            }
        }
        if !last {
            fits(small);
        }
        Some(small)
    }

    /// Leaves out the end, so that the rest fits with `…` behind it, and says how many letters are there still.
    fn cut(&mut self, text: &str, least: f64) -> Result<usize, Error> {
        self.set("…");
        let mut dots = "…";
        if self.lacks().is_some() {
            dots = "...";
            self.set(dots);
            if let Some(letter) = self.lacks() {
                return Err(Error::NoGlyph(letter));
            }
        }
        self.set(text);
        self.lay(least, true);
        // Where the last line that there may be can end: behind each of its letters, and before the first.
        let mut starts = vec![0];
        for line in text.split('\n') {
            starts.push(starts.last().copied().unwrap_or(0) + line.len() + 1);
        }
        let mut ends: Vec<usize> = Vec::new();
        if let Some(run) = self.buffer.layout_runs().take(self.how.lines).last() {
            let from = starts.get(run.line_i).copied().unwrap_or(0);
            ends.push(from);
            ends.extend(
                run.glyphs
                    .iter()
                    .flat_map(|g| [from + g.start, from + g.end]),
            );
        }
        ends.sort_unstable();
        ends.dedup();
        let there = |end: usize| text.get(..end).unwrap_or_default().trim_end();
        let mut fits = |end: usize| {
            self.set(&format!("{}{dots}", there(end)));
            let lay = self.lay(least, true);
            lay.lines <= self.how.lines && lay.wide == 0
        };
        // The last one that fits; before the first letter there is nothing to say.
        let count = ends.partition_point(|end| there(*end).is_empty() || fits(*end));
        let end = ends.get(count.wrapping_sub(1)).copied().unwrap_or(0);
        if there(end).is_empty() {
            return Err(Error::TooLong);
        }
        fits(end);
        Ok(there(end).chars().count())
    }
}

impl Inner {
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
                if glyph.glyph_id == 0 {
                    let letters = run.text.get(glyph.start..glyph.end).unwrap_or_default();
                    if letters.contains(BOX) {
                        let em = glyph.font_size;
                        let (left, right) = (glyph.x + em * 0.06, glyph.x + glyph.w - em * 0.06);
                        let thick = (em / if how.bold { 10.0 } else { 18.0 }).max(1.0) as usize;
                        let (left, right) = (left as usize, (right as usize).min(width));
                        let (top, below) = ((down - em * 0.7).max(0.0) as usize, down as usize);
                        for y in top..below.min(height) {
                            for x in left..right {
                                let inside = (left + thick..right.saturating_sub(thick))
                                    .contains(&x)
                                    && (top + thick..below.saturating_sub(thick)).contains(&y);
                                if let Some(dot) = dots.get_mut(y * width + x) {
                                    *dot |= !inside;
                                }
                            }
                        }
                    }
                    // A space that no typeface has is a space all the same.
                    continue;
                }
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
