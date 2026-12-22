//! Barcodes: from a text to what is drawn.

use crate::draw::{ADVANCE, Drawing, Sheet, Words};
use crate::error::Error;
use crate::gs1::{GS, Gs1};
use crate::linear::{self, Linear};
use crate::qr;

/// The sorts of barcodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Any ASCII letters; digits take half the space. For everything inside a company.
    Code128,
    /// Code 128 that holds elements of GS1, 48 letters at most.
    Gs1_128,
    /// Goods in shops: 12 digits, and the check digit.
    Ean13,
    /// Small goods in shops: 7 digits, and the check digit.
    Ean8,
    /// Goods in shops in North America: 11 digits, and the check digit.
    UpcA,
    /// The short form of some UPC-A: 7 digits, and the check digit.
    UpcE,
    /// Boxes of goods, printed on cardboard: 13 digits, and the check digit.
    Itf14,
    /// Digits, an even number of them.
    Itf,
    /// Digits, capital letters, and `-. $/+%`. Long; for what reads nothing else.
    Code39,
    /// Any text, up to 2331 bytes; about 15 % of it may be dirty or torn.
    Qr,
    /// A QR code that holds elements of GS1.
    Gs1Qr,
    /// Any text, up to 1555 letters of ASCII; smaller than a QR code, for small parts.
    DataMatrix,
    /// A Data Matrix that holds elements of GS1: medicines, for one.
    Gs1DataMatrix,
}

/// How a barcode is drawn. All lengths are millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// How wide the thinnest bar, or the smallest square, is. In dots it is rounded to whole ones, so that all are equal.
    pub module: f64,
    /// How high the bars are. Without it as GS1 has it for goods in shops, else 50 modules or 15 % of the width. Squares know their height.
    pub height: Option<f64>,
    /// Writes below what it says. Squares have nothing below.
    pub words: bool,
    /// Leaves the space around it that scanners need. Without it that is up to you.
    pub quiet: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            module: 0.33,
            height: None,
            words: true,
            quiet: true,
        }
    }
}

#[derive(Clone, Debug)]
enum Shape {
    Bars(Linear),
    Squares {
        columns: usize,
        dark: Vec<bool>,
        quiet: u32,
    },
}

/// A barcode, checked and ready to be drawn.
#[derive(Clone, Debug)]
pub struct Code {
    kind: Kind,
    text: String,
    shape: Shape,
}

impl Code {
    /// Makes a barcode of a text. Where the sort has a check digit it may be left out; if it is there it has to be right. For the sorts of GS1 it is any form [`Gs1::read`] knows.
    pub fn new(kind: Kind, text: &str) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::Empty);
        }
        if matches!(kind, Kind::Gs1_128 | Kind::Gs1Qr | Kind::Gs1DataMatrix) {
            return Self::of_gs1(kind, &Gs1::read(text)?);
        }
        let shape = match kind {
            Kind::Code128 | Kind::Gs1_128 => {
                if let Some(n) = text.chars().position(|c| !c.is_ascii()) {
                    return Err(Error::BadLetter(n));
                }
                // Longer than any scanner is wide.
                if text.len() > 200 {
                    return Err(Error::TooLong);
                }
                let data: Vec<Option<u8>> = text.bytes().map(Some).collect();
                Shape::Bars(linear::of_128(&data, text.to_owned()))
            }
            Kind::Ean13 => Shape::Bars(linear::ean_13(text)?),
            Kind::Ean8 => Shape::Bars(linear::ean_8(text)?),
            Kind::UpcA => Shape::Bars(linear::upc_a(text)?),
            Kind::UpcE => Shape::Bars(linear::upc_e(text)?),
            Kind::Itf14 => Shape::Bars(linear::itf_14(text)?),
            Kind::Itf | Kind::Code39 if text.len() > 200 => return Err(Error::TooLong),
            Kind::Itf => Shape::Bars(linear::itf(text)?),
            Kind::Code39 => Shape::Bars(linear::code_39(text)?),
            Kind::Qr | Kind::Gs1Qr => {
                let (columns, dark) = qr::encode(text.as_bytes(), false)?;
                Shape::Squares {
                    columns,
                    dark,
                    quiet: 4,
                }
            }
            Kind::DataMatrix | Kind::Gs1DataMatrix => matrix(text, false)?,
        };
        let text = match &shape {
            Shape::Bars(bars) => bars.text.clone(),
            Shape::Squares { .. } => text.to_owned(),
        };
        Ok(Self { kind, text, shape })
    }

    /// Makes a barcode of elements of GS1: `Gs1_128`, `Gs1Qr` or `Gs1DataMatrix`, others as if it were `Gs1_128`.
    pub fn of_gs1(kind: Kind, gs1: &Gs1) -> Result<Self, Error> {
        let raw = gs1.raw();
        let text = gs1.brackets().replace("\\(", "(");
        let (kind, shape) = match kind {
            Kind::Gs1Qr | Kind::Qr => {
                let (columns, dark) = qr::encode(raw.as_bytes(), true)?;
                (
                    Kind::Gs1Qr,
                    Shape::Squares {
                        columns,
                        dark,
                        quiet: 4,
                    },
                )
            }
            Kind::Gs1DataMatrix | Kind::DataMatrix => (Kind::Gs1DataMatrix, matrix(&raw, true)?),
            Kind::Gs1_128
            | Kind::Code128
            | Kind::Ean13
            | Kind::Ean8
            | Kind::UpcA
            | Kind::UpcE
            | Kind::Itf14
            | Kind::Itf
            | Kind::Code39 => {
                // General Specifications, 5.4.
                if raw.len() > 48 {
                    return Err(Error::TooLong);
                }
                let letters = raw.bytes().map(|b| (char::from(b) != GS).then_some(b));
                let data: Vec<Option<u8>> = std::iter::once(None).chain(letters).collect();
                (
                    Kind::Gs1_128,
                    Shape::Bars(linear::of_128(&data, text.clone())),
                )
            }
        };
        Ok(Self { kind, text, shape })
    }

    /// Its sort.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// What it says, with the check digit; elements of GS1 as people read them.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// How wide and how high it is, in millimetres, all included: exactly so as SVG. In dots every module becomes a whole number of them; take the look from [`Code::fit`] to have it exact there, too.
    pub fn size(&self, look: &Look) -> Result<(f64, f64), Error> {
        let drawing = self.drawing(look, look.module)?;
        Ok((drawing.width * look.module, drawing.height * look.module))
    }

    /// The same look with the largest module, a whole number of dots, for which it is not wider than this, in millimetres: to fill a place, and to know exactly how large it becomes on a printer. `TooLong` if it does not fit with one dot a module.
    pub fn fit(&self, look: &Look, width: f64, dpi: u32) -> Result<Look, Error> {
        if !(50..=2400).contains(&dpi) || !width.is_finite() || width <= 0.0 {
            return Err(Error::BadSize);
        }
        let dot = 25.4 / f64::from(dpi);
        let modules = self.drawing(look, dot)?.width;
        // What misses by less than half a dot fits: so wide is the label itself.
        let dots = ((width / dot + 0.5) / modules).floor();
        if dots < 1.0 {
            return Err(Error::TooLong);
        }
        Ok(Look {
            module: dots * dot,
            ..look.clone()
        })
    }

    /// Draws it as SVG: for pages, for PDF, and for whatever scales.
    pub fn svg(&self, look: &Look) -> Result<String, Error> {
        Ok(self.drawing(look, look.module)?.svg(look.module))
    }

    /// Draws it as PNG with so many dots an inch: for Word and Excel. Every module is a whole number of dots, so its size may differ a little from what was asked: at 300 dots 0.33 mm become 0.339.
    pub fn png(&self, look: &Look, dpi: u32) -> Result<Vec<u8>, Error> {
        Ok(self.sheet(look, dpi)?.png(f64::from(dpi)))
    }

    /// Draws it in dots.
    pub(crate) fn sheet(&self, look: &Look, dpi: u32) -> Result<Sheet, Error> {
        if !(50..=2400).contains(&dpi) {
            return Err(Error::BadSize);
        }
        let dots = (look.module * f64::from(dpi) / 25.4).round();
        if dots < 1.0 {
            return Err(Error::BadSize);
        }
        let drawing = self.drawing(look, dots * 25.4 / f64::from(dpi))?;
        // Four square metres at 200 dots an inch.
        if drawing.width * drawing.height * dots * dots > 250_000_000.0 {
            return Err(Error::BadSize);
        }
        Ok(drawing.sheet(dots as u32))
    }

    fn drawing(&self, look: &Look, module: f64) -> Result<Drawing, Error> {
        let fine = |n: f64| n.is_finite() && n > 0.0 && n <= 1000.0;
        if !fine(look.module) || !look.height.is_none_or(fine) {
            return Err(Error::BadSize);
        }
        match &self.shape {
            Shape::Bars(bars) => Ok(draw_bars(bars, look, module)),
            Shape::Squares {
                columns,
                dark,
                quiet,
            } => Ok(draw_squares(*columns, dark, *quiet, look)),
        }
    }
}

fn matrix(text: &str, gs1: bool) -> Result<Shape, Error> {
    use datamatrix::{DataMatrix, SymbolList};
    let sizes = SymbolList::default().enforce_square();
    let made = if gs1 {
        DataMatrix::encode_gs1(text.as_bytes(), sizes)
    } else {
        DataMatrix::encode_str(text, sizes)
    };
    let bitmap = made.map_err(|_| Error::TooLong)?.bitmap();
    let (columns, rows) = (bitmap.width(), bitmap.height());
    let mut dark = vec![false; columns * rows];
    for (x, y) in bitmap.pixels() {
        if let Some(dot) = dark.get_mut(y * columns + x) {
            *dot = true;
        }
    }
    Ok(Shape::Squares {
        columns,
        dark,
        quiet: 1,
    })
}

/// Runs of dark modules: where each begins, and how long it is.
fn runs(line: &[bool]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut at = 0;
    line.chunk_by(|a, b| a == b).filter_map(move |run| {
        let from = at;
        at += run.len();
        run.first()
            .is_some_and(|dark| *dark)
            .then_some((from, run.len()))
    })
}

fn draw_squares(columns: usize, dark: &[bool], quiet: u32, look: &Look) -> Drawing {
    let quiet = if look.quiet { f64::from(quiet) } else { 0.0 };
    let mut bars = Vec::new();
    for (y, row) in dark.chunks(columns).enumerate() {
        for (x, long) in runs(row) {
            bars.push([x as f64 + quiet, y as f64 + quiet, long as f64, 1.0]);
        }
    }
    Drawing {
        width: columns as f64 + 2.0 * quiet,
        height: (dark.len() / columns) as f64 + 2.0 * quiet,
        bars,
        words: Vec::new(),
    }
}

fn draw_bars(linear: &Linear, look: &Look, module: f64) -> Drawing {
    let wide = linear.bars.len() as f64;
    let high = match (look.height, linear.height) {
        (Some(mm), _) => (mm / module).max(1.0),
        (None, Some(modules)) => f64::from(modules),
        (None, None) => (wide * 0.15).max(50.0).round(),
    };
    let quiet = |n: u32| if look.quiet { f64::from(n) } else { 0.0 };
    let frame = f64::from(linear.frame);
    // What stands beside the bars needs its space in any case.
    let beside = |left: bool| {
        let over = linear
            .digits
            .iter()
            .map(|(_, x)| if left { 3.5 - x } else { x + 3.5 - wide });
        if look.words {
            over.fold(0.0, f64::max)
        } else {
            0.0
        }
    };
    let left = quiet(linear.quiet.0).max(beside(true)) + frame;
    let right = quiet(linear.quiet.1).max(beside(false)) + frame;
    let width = left + wide + right;
    let mut bars = Vec::new();
    let long = |at: usize| look.words && linear.long.iter().any(|r| r.contains(&at));
    for (x, run) in runs(&linear.bars) {
        let high = if long(x) { high + 5.0 } else { high };
        bars.push([x as f64 + left, frame, run as f64, high]);
    }
    if frame > 0.0 {
        bars.push([0.0, 0.0, width, frame]);
        bars.push([0.0, frame + high, width, frame]);
        bars.push([0.0, frame, frame, high]);
        bars.push([width - frame, frame, frame, high]);
    }
    let bottom = high + 2.0 * frame;
    let mut words = Vec::new();
    let mut height = bottom;
    if look.words {
        // A digit is as wide as its seven modules.
        const EM: f64 = 7.0 / ADVANCE;
        /// How high digits are, of their square.
        const TALL: f64 = 0.73;
        /// How far letters reach below their line.
        const DEEP: f64 = 0.22;
        if linear.digits.is_empty() {
            let letters = linear.text.chars().count().max(1) as f64;
            let em = (10.0_f64).min(width / (letters * ADVANCE));
            let line = bottom + 2.0 + em * TALL;
            words.push(Words {
                // What cannot be written stands as an empty place.
                text: linear.text.clone(),
                x: (width - letters * ADVANCE * em) / 2.0,
                line,
                em,
            });
            height = line + em * DEEP;
        } else {
            let line = bottom + 1.0 + EM * TALL;
            for (digit, x) in &linear.digits {
                words.push(Words {
                    text: digit.to_string(),
                    x: left + x - 3.5,
                    line,
                    em: EM,
                });
            }
            height = line + 1.0;
        }
    }
    Drawing {
        width,
        height: height.ceil(),
        bars,
        words,
    }
}
