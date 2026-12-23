//! A symbol as shapes, and these as SVG or dots.

use std::fmt::Write as _;

use crate::glyphs::GLYPHS;
use crate::look::Look;
use crate::picture::Colours;

/// Letters on a line: where they begin, where the line is, how high a letter's square is. In modules.
#[derive(Clone, Debug)]
pub(crate) struct Words {
    pub text: String,
    pub x: f64,
    pub line: f64,
    pub em: f64,
}

/// How wide a letter is, of its square.
pub(crate) const ADVANCE: f64 = 0.6;

/// A symbol with the space around it, in modules, downwards.
#[derive(Clone, Debug, Default)]
pub(crate) struct Drawing {
    pub width: f64,
    pub height: f64,
    /// Dark: from the left, from above, width, height.
    pub bars: Vec<[f64; 4]>,
    pub words: Vec<Words>,
    /// Drawn over the bars, one after the other: where, and whether it is dark.
    pub over: Vec<([f64; 4], bool)>,
    /// And a picture over all.
    pub picture: Option<([f64; 4], Colours)>,
}

/// A colour as SVG has it.
struct Paint([u8; 3]);

impl std::fmt::Display for Paint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b] = self.0;
        // Black and white are the usual ones.
        match self.0 {
            [0, 0, 0] => f.write_str("#000"),
            [255, 255, 255] => f.write_str("#fff"),
            _ => write!(f, "#{r:02x}{g:02x}{b:02x}"),
        }
    }
}

/// Bytes as text, for a picture within SVG.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = (0..3).fold(0_usize, |v, n| {
            v << 8 | three.get(n).copied().map_or(0, usize::from)
        });
        for n in 0..4 {
            let letter = LETTERS.get(all >> (18 - 6 * n) & 63).copied();
            let there = n <= three.len();
            out.push(letter.filter(|_| there).map_or('=', char::from));
        }
    }
    out
}

/// A number with three places at most.
struct Short(f64);

impl std::fmt::Display for Short {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let all = (self.0 * 1000.0).round() as i64;
        if all < 0 {
            f.write_str("-")?;
        }
        write!(f, "{}", all.unsigned_abs() / 1000)?;
        let mut rest = all.unsigned_abs() % 1000;
        let mut places = 3;
        if rest == 0 {
            return Ok(());
        }
        while rest.is_multiple_of(10) {
            rest /= 10;
            places -= 1;
        }
        write!(f, ".{rest:0places$}")
    }
}

/// One of the outlines: its letter, M, L, Q or Z, and its numbers.
fn steps(glyph: &str) -> impl Iterator<Item = (u8, [f64; 4])> {
    glyph.split_inclusive('Z').flat_map(|closed| {
        let mut starts: Vec<usize> = closed
            .match_indices(|c: char| c.is_ascii_uppercase())
            .map(|m| m.0)
            .collect();
        starts.push(closed.len());
        let one = |pair: &[usize; 2]| {
            let step = closed.get(pair[0]..pair[1])?;
            let mut all = [0.0; 4];
            for (to, n) in all.iter_mut().zip(step.get(1..)?.split(' ')) {
                *to = n.parse().unwrap_or(0.0);
            }
            Some((*step.as_bytes().first()?, all))
        };
        starts
            .array_windows::<2>()
            .filter_map(one)
            .collect::<Vec<_>>()
    })
}

fn glyph(letter: char) -> &'static str {
    let n = (letter as usize).checked_sub(32);
    n.and_then(|n| GLYPHS.get(n)).copied().unwrap_or_default()
}

impl Drawing {
    /// Moves all down, for something above.
    pub fn lower(&mut self, by: f64) {
        self.height += by;
        self.words.iter_mut().for_each(|w| w.line += by);
        let bars = self.bars.iter_mut();
        let over = self.over.iter_mut().map(|o| &mut o.0);
        let picture = self.picture.iter_mut().map(|p| &mut p.0);
        for [_, y, _, _] in bars.chain(over).chain(picture) {
            *y += by;
        }
    }

    /// As SVG, with modules of so many millimetres.
    pub fn svg(&self, module: f64, look: &Look) -> String {
        let (w, h) = (Short(self.width), Short(self.height));
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {w} {h}\">",
            Short(self.width * module),
            Short(self.height * module),
        );
        // Writing to a text cannot fail.
        if let Some(light) = look.light {
            let _ = write!(
                out,
                "<path fill=\"{}\" d=\"M0 0h{w}v{h}H0z\"/>",
                Paint(light)
            );
        }
        // What is black needs no colour.
        let fill = match look.dark {
            [0, 0, 0] => String::new(),
            dark => format!(" fill=\"{}\"", Paint(dark)),
        };
        let _ = write!(out, "<path{fill} shape-rendering=\"crispEdges\" d=\"");
        for [x, y, w, h] in &self.bars {
            let (x, y, w, h) = (Short(*x), Short(*y), Short(*w), Short(*h));
            let _ = write!(out, "M{x} {y}h{w}v{h}h-{w}z");
        }
        out.push_str("\"/>");
        for ([x, y, w, h], dark) in &self.over {
            let (x, y, w, h) = (Short(*x), Short(*y), Short(*w), Short(*h));
            let colour = if *dark {
                look.dark
            } else {
                look.light.unwrap_or([255; 3])
            };
            let _ = write!(
                out,
                "<path fill=\"{}\" d=\"M{x} {y}h{w}v{h}h-{w}z\"/>",
                Paint(colour)
            );
        }
        if let Some(([x, y, w, h], picture)) = &self.picture {
            let (x, y, w, h) = (Short(*x), Short(*y), Short(*w), Short(*h));
            let _ = write!(
                out,
                "<image x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" href=\"data:image/png;base64,{}\"/>",
                base64(&picture.bytes)
            );
        }
        if !self.words.is_empty() {
            let _ = write!(out, "<path{fill} d=\"");
            for words in &self.words {
                let scale = words.em / 1000.0;
                let mut x = words.x;
                for letter in words.text.chars() {
                    for (step, n) in steps(glyph(letter)) {
                        out.push(char::from(step));
                        let count = match step {
                            b'Z' => 0,
                            b'Q' => 4,
                            _ => 2,
                        };
                        for (k, n) in n.iter().take(count).enumerate() {
                            let from = if k % 2 == 0 { x } else { words.line };
                            if k > 0 {
                                out.push(' ');
                            }
                            let _ = write!(out, "{}", Short(from + n * scale));
                        }
                    }
                    x += words.em * ADVANCE;
                }
            }
            out.push_str("\"/>");
        }
        out.push_str("</svg>");
        out
    }

    /// As dots, so many a module.
    pub fn sheet(&self, dots: u32) -> Sheet {
        let dots = f64::from(dots);
        let whole = |n: f64| (n * dots).round() as usize;
        let mut sheet = Sheet::new(whole(self.width), whole(self.height));
        for [x, y, w, h] in &self.bars {
            sheet.fill(whole(*x), whole(*y), whole(x + w), whole(y + h), 255);
        }
        for words in &self.words {
            let mut x = words.x * dots;
            let em = words.em * dots;
            for letter in words.text.chars() {
                sheet.outline(glyph(letter), x, words.line * dots, em / 1000.0);
                x += em * ADVANCE;
            }
        }
        for ([x, y, w, h], dark) in &self.over {
            let ink = if *dark { 255 } else { 0 };
            sheet.fill(whole(*x), whole(*y), whole(x + w), whole(y + h), ink);
        }
        if let Some(([x, y, w, h], picture)) = &self.picture {
            let (left, top) = (whole(*x), whole(*y));
            let wide = (whole(x + w) - left).max(1);
            let high = (whole(y + h) - top).max(1);
            sheet.picture = Some(Placed {
                left,
                top,
                width: wide,
                dots: picture.sized(wide, high),
            });
        }
        sheet
    }
}

/// A picture among dots, its colours already less by how much is seen of them.
#[derive(Clone, Debug)]
struct Placed {
    left: usize,
    top: usize,
    width: usize,
    dots: Vec<[u8; 4]>,
}

/// Dots, each from 0, paper, to 255, ink.
#[derive(Clone, Debug)]
pub(crate) struct Sheet {
    pub width: usize,
    pub height: usize,
    pub ink: Vec<u8>,
    picture: Option<Placed>,
}

impl Sheet {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            ink: vec![0; width * height],
            picture: None,
        }
    }

    fn fill(&mut self, left: usize, top: usize, right: usize, bottom: usize, ink: u8) {
        for row in self
            .ink
            .chunks_mut(self.width.max(1))
            .take(bottom)
            .skip(top)
        {
            if let Some(row) = row.get_mut(left..right) {
                row.fill(ink);
            }
        }
    }

    /// Fills an outline: each dot by how much of it is covered, looked at on four lines.
    fn outline(&mut self, glyph: &str, x: f64, y: f64, scale: f64) {
        const LINES: usize = 4;
        let mut edges: Vec<[f64; 4]> = Vec::new();
        let (mut at, mut from) = ((0.0, 0.0), (0.0, 0.0));
        for (step, n) in steps(glyph) {
            let [a, b, c, d] = n;
            let to = |a: f64, b: f64| (x + a * scale, y + b * scale);
            match step {
                b'M' => {
                    at = to(a, b);
                    from = at;
                }
                b'L' => line(&mut edges, &mut at, to(a, b)),
                b'Q' => {
                    let (p, q, r) = (at, to(a, b), to(c, d));
                    for n in 1..=8 {
                        let t = f64::from(n) / 8.0;
                        let mix = |p: f64, q: f64, r: f64| {
                            (1.0 - t) * (1.0 - t) * p + 2.0 * t * (1.0 - t) * q + t * t * r
                        };
                        line(
                            &mut edges,
                            &mut at,
                            (mix(p.0, q.0, r.0), mix(p.1, q.1, r.1)),
                        );
                    }
                }
                _ => line(&mut edges, &mut at, from),
            }
        }
        let low = edges
            .iter()
            .map(|e| e[1].min(e[3]))
            .fold(f64::MAX, f64::min)
            .floor()
            .max(0.0);
        let high = edges
            .iter()
            .map(|e| e[1].max(e[3]))
            .fold(0.0, f64::max)
            .ceil();
        // Only the dots the letter may touch.
        let left = edges
            .iter()
            .map(|e| e[0].min(e[2]))
            .fold(f64::MAX, f64::min);
        let left = left.floor().max(0.0) as usize;
        let right = edges.iter().map(|e| e[0].max(e[2])).fold(0.0, f64::max);
        let right = (right.ceil() as usize).min(self.width);
        let mut row = vec![0.0_f64; right.saturating_sub(left)];
        let mut crossings: Vec<(f64, i32)> = Vec::new();
        for y in low as usize..(high as usize).min(self.height) {
            row.fill(0.0);
            for part in 0..LINES {
                let at = y as f64 + (part as f64 + 0.5) / LINES as f64;
                crossings.clear();
                for [x1, y1, x2, y2] in &edges {
                    if (*y1 <= at) != (*y2 <= at) {
                        let x = x1 + (at - y1) / (y2 - y1) * (x2 - x1) - left as f64;
                        crossings.push((x, if y2 > y1 { 1 } else { -1 }));
                    }
                }
                crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut inside = 0;
                for pair in crossings.array_windows::<2>() {
                    inside += pair[0].1;
                    if inside != 0 {
                        cover(&mut row, pair[0].0, pair[1].0, 1.0 / LINES as f64);
                    }
                }
            }
            let start = y * self.width;
            if let Some(ink) = self.ink.get_mut(start + left..start + right) {
                for (ink, much) in ink.iter_mut().zip(&row) {
                    *ink = (*ink).max((much * 255.0).round().min(255.0) as u8);
                }
            }
        }
    }

    /// The ink of all, a picture made grey.
    #[cfg(feature = "label")]
    pub fn all_ink(mut self) -> Vec<u8> {
        if let Some(picture) = &self.picture {
            for (y, row) in picture.dots.chunks(picture.width).enumerate() {
                let start = (picture.top + y) * self.width + picture.left;
                let to = self.ink.iter_mut().skip(start);
                for (ink, [r, g, b, seen]) in to.zip(row) {
                    let light = crate::picture::grey(*r, *g, *b);
                    *ink = seen.saturating_sub(light);
                }
            }
        }
        self.ink
    }

    /// As a PNG with so many dots an inch: grey if it is black on white, else in colour.
    pub fn png(&self, dpi: f64, look: &Look) -> Vec<u8> {
        let (width, height) = (self.width, self.height);
        if (look.dark, look.light) == ([0; 3], Some([255; 3])) && self.picture.is_none() {
            let paper: Vec<u8> = self.ink.iter().map(|b| 255 - b).collect();
            return write_png(width, height, GREY, &paper, dpi);
        }
        let mix = |light: u8, dark: u8, ink: u8| {
            let ink = u32::from(ink);
            ((u32::from(light) * (255 - ink) + u32::from(dark) * ink + 127) / 255) as u8
        };
        let [dr, dg, db] = look.dark;
        let mut dots: Vec<[u8; 4]> = match look.light {
            Some([r, g, b]) => {
                let one = |i: &u8| [mix(r, dr, *i), mix(g, dg, *i), mix(b, db, *i), 255];
                self.ink.iter().map(one).collect()
            }
            None => self.ink.iter().map(|i| [dr, dg, db, *i]).collect(),
        };
        if let Some(picture) = &self.picture {
            // Behind it is what is light, or white.
            let behind = look.light.unwrap_or([255; 3]);
            for (y, row) in picture.dots.chunks(picture.width).enumerate() {
                let start = (picture.top + y) * width + picture.left;
                for (to, [r, g, b, seen]) in dots.iter_mut().skip(start).zip(row) {
                    let over = |c: u8, light: u8| c.saturating_add(mix(light, 0, *seen));
                    *to = [
                        over(*r, behind[0]),
                        over(*g, behind[1]),
                        over(*b, behind[2]),
                        255,
                    ];
                }
            }
        }
        let sort = (png::ColorType::Rgba, png::BitDepth::Eight);
        write_png(width, height, sort, dots.as_flattened(), dpi)
    }
}

fn line(edges: &mut Vec<[f64; 4]>, at: &mut (f64, f64), to: (f64, f64)) {
    edges.push([at.0, at.1, to.0, to.1]);
    *at = to;
}

fn cover(row: &mut [f64], from: f64, to: f64, much: f64) {
    let from = from.max(0.0);
    let to = to.min(row.len() as f64);
    for n in from as usize..row.len() {
        let left = n as f64;
        if left >= to {
            break;
        }
        if let Some(dot) = row.get_mut(n) {
            *dot += (to.min(left + 1.0) - from.max(left)).max(0.0) * much;
        }
    }
}

/// A dot is a byte, white the highest.
pub(crate) const GREY: (png::ColorType, png::BitDepth) =
    (png::ColorType::Grayscale, png::BitDepth::Eight);

/// Rows of dots.
pub(crate) fn write_png(
    width: usize,
    height: usize,
    (colour, bits): (png::ColorType, png::BitDepth),
    rows: &[u8],
    dpi: f64,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut writer = png::Encoder::new(&mut out, width as u32, height as u32);
    writer.set_color(colour);
    writer.set_depth(bits);
    let metre = (dpi / 0.0254).round() as u32;
    writer.set_pixel_dims(Some(png::PixelDimensions {
        xppu: metre,
        yppu: metre,
        unit: png::Unit::Meter,
    }));
    // The sizes are ours, and writing to memory does not fail.
    let written = writer.write_header().and_then(|mut w| {
        w.write_image_data(rows)?;
        w.finish()
    });
    debug_assert!(written.is_ok(), "{written:?}");
    out
}
