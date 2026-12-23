//! Barcodes: from a text to what is drawn.

use std::borrow::Cow;

use crate::draw::{Drawing, Sheet};
use crate::error::Error;
use crate::gs1::{GS, Gs1, check_digit, right};
use crate::linear::{self, Linear};
use crate::look::Look;
use crate::post::{self, Post};
use crate::shapes::Shape;
use crate::{aztec, databar, pdf417, qr, qr_small};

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
    /// The number of a product, for small and fresh goods: 13 digits, and the check digit.
    DataBar,
    /// The same in two low rows: the smallest of all, for single pieces of fruit.
    DataBarStacked,
    /// The same in two high rows, for the scanners at a till.
    DataBarStackedOmni,
    /// The same, narrower and low, for what is not sold at a till: only numbers that begin with 0 or 1.
    DataBarLimited,
    /// Elements of GS1, up to 74 digits or 41 letters: fresh food with its weight and day, coupons.
    DataBarExpanded,
    /// The same in several rows.
    DataBarExpandedStacked,
    /// All of ASCII, shorter than Code 39: parcels, parts.
    Code93,
    /// Digits and `-$:/.+`, between two of the letters A to D: blood, libraries, parcels.
    Codabar,
    /// Digits; one that checks them is added: shelves of shops.
    Msi,
    /// A number from 3 to 131070: which leaflet and which box belong to a medicine.
    Pharmacode,
    /// Any text, up to 2331 bytes with the usual correction.
    Qr,
    /// A QR code that holds elements of GS1.
    Gs1Qr,
    /// The smallest QR codes, up to 30 digits or 13 bytes, 35 or 15 at [`Level::Low`]: for small parts.
    MicroQr,
    /// QR codes low and long, up to 361 digits or 150 bytes: for the edge of a board, the side of a tube.
    Rmqr,
    /// Any text, up to 1555 letters of ASCII; smaller than a QR code, for small parts.
    DataMatrix,
    /// A Data Matrix that holds elements of GS1: medicines, for one.
    Gs1DataMatrix,
    /// Any text, up to 1914 bytes; needs no space around it: tickets.
    Aztec,
    /// Any text, up to 1108 bytes: papers of freight, identity cards.
    Pdf417,
    /// Mail in the USA, Intelligent Mail: 20 digits, and 5, 9 or 11 of the ZIP code or none.
    UspsImb,
    /// Mail in Great Britain, RM4SCC: postcode and delivery point, digits and capital letters without a space.
    RoyalMail,
    /// Mail in the Netherlands, KIX: postcode, number of the house, and `X` with what is added to it.
    Kix,
    /// Mail in Japan: the postcode without its hyphen, and the numbers of the address with theirs.
    JapanPost,
    /// Mail in Australia: the 8 digits of the address, and up to 15 digits or 10 letters of your own.
    AustraliaPost,
}

impl Kind {
    /// Whether it is made of squares: seen by cameras only, never by a red line of light.
    pub(crate) fn is_square(self) -> bool {
        matches!(
            self,
            Self::Qr
                | Self::Gs1Qr
                | Self::MicroQr
                | Self::Rmqr
                | Self::DataMatrix
                | Self::Gs1DataMatrix
                | Self::Aztec
        )
    }

    /// Whether it holds elements of GS1 of any sort, not only the number of a product.
    fn is_gs1(self) -> bool {
        matches!(
            self,
            Self::Gs1_128
                | Self::Gs1Qr
                | Self::Gs1DataMatrix
                | Self::DataBarExpanded
                | Self::DataBarExpandedStacked
        )
    }
}

/// How much of a barcode may be lost, of the sorts where that can be chosen: QR and its relatives, Aztec, PDF417. The more, the larger it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Level {
    /// Some 7 %: on a screen.
    Low,
    /// Some 15 %: on paper.
    #[default]
    Medium,
    /// Some 25 %.
    High,
    /// Some 30 %: where it gets dirty, and with a picture in the middle.
    Highest,
}

/// How a barcode is made, where its sort leaves a choice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Make {
    /// How much of it may be lost.
    pub level: Level,
    /// How many rows of modules it has, so that all labels look the same: any size there is of QR (21 to 177), Micro QR (11 to 17), rMQR (7 to 17), Aztec (15 to 151) and Data Matrix (10 to 144; with 8 it is wider than high, with 12 or 16 it is if it has to be). Without it the smallest that holds the text, for Data Matrix the smallest square.
    pub rows: Option<usize>,
    /// How many columns: modules of a Data Matrix; columns of data of a PDF417, 1 to 30, which else becomes three times as wide as high; finders beside each other of a DataBar Expanded in rows, 1 to 11, else 2.
    pub columns: Option<usize>,
}

impl Make {
    /// What is asked for has to be something this sort has.
    fn check(&self, kind: Kind) -> Result<(), Error> {
        let columns = matches!(
            kind,
            Kind::Pdf417 | Kind::DataBarExpandedStacked | Kind::DataMatrix | Kind::Gs1DataMatrix
        );
        if (self.rows.is_some() && !kind.is_square()) || (self.columns.is_some() && !columns) {
            return Err(Error::BadSize);
        }
        Ok(())
    }
}

/// The sorts that hold any bytes; `other`, if they are UTF-8 with more than ASCII, which some of them have to say.
fn squares(kind: Kind, bytes: &[u8], other: bool, make: &Make) -> Result<Shape, Error> {
    let level = make.level as usize;
    let rows = make.rows;
    Ok(match kind {
        Kind::Qr => Shape::squares(
            qr::encode(bytes, false, level, rows, None)?,
            4.0,
            Some(level),
        ),
        Kind::MicroQr => Shape::squares(qr_small::micro(bytes, level, rows)?, 2.0, None),
        Kind::Rmqr => Shape::squares(qr_small::long(bytes, level > 1, rows)?, 2.0, None),
        Kind::DataMatrix => {
            let made = match std::str::from_utf8(bytes) {
                Ok(text) if other || bytes.is_ascii() => matrix(text, false, make)?,
                _ => matrix_of(datamatrix::DataMatrix::encode(bytes, sizes(make)?))?,
            };
            Shape::squares(made, 1.0, None)
        }
        Kind::Aztec => {
            let percent = [10, 23, 36, 50].get(level).copied().unwrap_or(23);
            Shape::squares(aztec::encode(bytes, other, percent, rows)?, 0.0, None)
        }
        Kind::Pdf417 => Shape::Rows(pdf417::encode(bytes, other, level, make.columns)?),
        _ => return Err(Error::NotBytes),
    })
}

/// A barcode, checked and ready to be drawn.
#[derive(Clone, Debug)]
pub struct Code {
    kind: Kind,
    text: String,
    shape: Shape,
}

impl Code {
    /// Makes a barcode of a text. Where the sort has a check digit it may be left out; if it is there it has to be right. For the sorts of GS1 it is any form [`Gs1::read`] knows. Beside `Ean13`, `Ean8`, `UpcA` and `UpcE` two or five digits more may stand behind a plus: `9771234567003+05`.
    pub fn new(kind: Kind, text: &str) -> Result<Self, Error> {
        Self::with(kind, text, &Make::default())
    }

    /// The same, where the sort leaves a choice: how much of it may be lost, how many rows or columns it has.
    pub fn with(kind: Kind, text: &str, make: &Make) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::Empty);
        }
        if kind.is_gs1() {
            return Self::elements(kind, &Gs1::read(text)?, make);
        }
        make.check(kind)?;
        if kind.is_square() || kind == Kind::Pdf417 {
            let shape = squares(kind, text.as_bytes(), !text.is_ascii(), make)?;
            return Ok(Self {
                kind,
                text: text.to_owned(),
                shape,
            });
        }
        let bars = |linear: Linear| (linear.text.clone(), Shape::Bars(linear));
        let post = |post: Post| (text.to_owned(), Shape::Post(post));
        // Longer than any scanner is wide.
        if text.len() > 200 {
            return Err(Error::TooLong);
        }
        let (text, shape) = match kind {
            Kind::Ean13 => bars(linear::goods(text, linear::ean_13)?),
            Kind::Ean8 => bars(linear::goods(text, linear::ean_8)?),
            Kind::UpcA => bars(linear::goods(text, linear::upc_a)?),
            Kind::UpcE => bars(linear::goods(text, linear::upc_e)?),
            Kind::Itf14 => bars(linear::itf_14(text)?),
            Kind::Itf => bars(linear::itf(text)?),
            Kind::Code39 => bars(linear::code_39(text)?),
            Kind::Code93 => bars(linear::code_93(text)?),
            Kind::Codabar => bars(linear::codabar(text)?),
            Kind::Msi => bars(linear::msi(text)?),
            Kind::Pharmacode => bars(linear::pharmacode(text)?),
            Kind::UspsImb => post(post::usps(text)?),
            Kind::RoyalMail => post(post::royal(text, true)?),
            Kind::Kix => post(post::royal(text, false)?),
            Kind::JapanPost => post(post::japan(text)?),
            Kind::AustraliaPost => post(post::australia(text)?),
            Kind::DataBar
            | Kind::DataBarStacked
            | Kind::DataBarStackedOmni
            | Kind::DataBarLimited => {
                let gtin = gtin(text)?;
                let words = format!("(01){gtin}");
                let low = |bars: Vec<bool>, high: u32| {
                    Shape::Bars(Linear {
                        bars,
                        height: Some(high),
                        text: words.clone(),
                        ..Linear::default()
                    })
                };
                let shape = match kind {
                    Kind::DataBar => low(databar::of_omni(&gtin), 33),
                    Kind::DataBarLimited => low(databar::of_limited(&gtin)?, 10),
                    _ => Shape::Rows(databar::of_stacked(&gtin, kind == Kind::DataBarStackedOmni)),
                };
                (words, shape)
            }
            // Code 128.
            _ => {
                if let Some(n) = text.chars().position(|c| !c.is_ascii()) {
                    return Err(Error::BadLetter(n));
                }
                let data: Vec<Option<u8>> = text.bytes().map(Some).collect();
                bars(linear::of_128(&data, text.to_owned()))
            }
        };
        Ok(Self { kind, text, shape })
    }

    /// Makes a barcode of bytes that need not be text, signed tickets for one: `Qr`, `MicroQr`, `Rmqr`, `DataMatrix`, `Aztec` or `Pdf417`. Its `text` is what they are as UTF-8.
    pub fn of_bytes(kind: Kind, bytes: &[u8], make: &Make) -> Result<Self, Error> {
        if bytes.is_empty() {
            return Err(Error::Empty);
        }
        make.check(kind)?;
        Ok(Self {
            kind,
            text: String::from_utf8_lossy(bytes).into_owned(),
            shape: squares(kind, bytes, false, make)?,
        })
    }

    /// Makes several QR codes, 2 to 16, that hold a text together: what is too long for one, or would be too large. Telephones and `join` put them together in whatever order they are read.
    pub fn joined(text: &str, count: usize, make: &Make) -> Result<Vec<Self>, Error> {
        make.check(Kind::Qr)?;
        if !(2..=16).contains(&count) {
            return Err(Error::BadSize);
        }
        let mut letters = text.chars().count();
        if letters < count {
            return Err(Error::BadLength);
        }
        let all = text.bytes().fold(0, |all, b| all ^ b);
        let mut rest = text;
        let one = |n: usize| {
            let much = letters.div_ceil(count - n);
            letters -= much;
            let end = rest.char_indices().nth(much).map_or(rest.len(), |c| c.0);
            let (part, after) = rest.split_at(end);
            rest = after;
            let level = make.level as usize;
            let made = qr::encode(
                part.as_bytes(),
                false,
                level,
                make.rows,
                Some((n, count, all)),
            );
            Ok(Self {
                kind: Kind::Qr,
                text: part.to_owned(),
                shape: Shape::squares(made?, 4.0, Some(level)),
            })
        };
        (0..count).map(one).collect()
    }

    /// Makes a barcode of elements of GS1, of one of the sorts that hold them. Any other is `not_gs1`.
    pub fn of_gs1(kind: Kind, gs1: &Gs1) -> Result<Self, Error> {
        Self::elements(kind, gs1, &Make::default())
    }

    fn elements(kind: Kind, gs1: &Gs1, make: &Make) -> Result<Self, Error> {
        make.check(kind)?;
        let raw = gs1.raw();
        let text = gs1.brackets().replace("\\(", "(");
        let shape = match kind {
            Kind::Gs1Qr => {
                let level = make.level as usize;
                let made = qr::encode(raw.as_bytes(), true, level, make.rows, None)?;
                Shape::squares(made, 4.0, Some(level))
            }
            Kind::Gs1DataMatrix => Shape::squares(matrix(&raw, true, make)?, 1.0, None),
            Kind::DataBarExpanded => Shape::Bars(Linear {
                bars: databar::of_expanded(gs1)?,
                height: Some(34),
                text: text.clone(),
                ..Linear::default()
            }),
            Kind::DataBarExpandedStacked => {
                let columns = make.columns.unwrap_or(2);
                if !(1..=11).contains(&columns) {
                    return Err(Error::BadSize);
                }
                Shape::Rows(databar::of_expanded_stacked(gs1, columns)?)
            }
            Kind::Gs1_128 => {
                // General Specifications, 5.4.
                if raw.len() > 48 {
                    return Err(Error::TooLong);
                }
                let letters = raw.bytes().map(|b| (char::from(b) != GS).then_some(b));
                let data: Vec<Option<u8>> = std::iter::once(None).chain(letters).collect();
                Shape::Bars(linear::of_128(&data, text.clone()))
            }
            _ => return Err(Error::NotGs1),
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
        let module = self.module(look);
        let drawing = self.drawing(look, module)?;
        Ok((drawing.width * module, drawing.height * module))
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
            module: Some(dots * dot),
            ..look.clone()
        })
    }

    /// The same look with the module for which it is exactly so wide as SVG, in millimetres, all included. In dots only whole ones are possible: there it is [`Code::fit`].
    pub fn fit_svg(&self, look: &Look, width: f64) -> Result<Look, Error> {
        if !width.is_finite() || width <= 0.0 {
            return Err(Error::BadSize);
        }
        // How many modules it is wide does not depend on how wide they are.
        let modules = self.drawing(look, self.module(look))?.width;
        Ok(Look {
            module: Some(width / modules),
            ..look.clone()
        })
    }

    /// Draws it as SVG: for pages, for PDF, and for whatever scales.
    pub fn svg(&self, look: &Look) -> Result<String, Error> {
        let module = self.module(look);
        Ok(self.drawing(look, module)?.svg(module, look))
    }

    /// Draws it as PNG with so many dots an inch: for Word and Excel. Every module is a whole number of dots, so its size may differ a little from what was asked: at 300 dots 0.33 mm become 0.339.
    pub fn png(&self, look: &Look, dpi: u32) -> Result<Vec<u8>, Error> {
        Ok(self.sheet(look, dpi)?.png(f64::from(dpi), look))
    }

    /// How wide a module is.
    fn module(&self, look: &Look) -> f64 {
        look.module.unwrap_or(match self.kind {
            Kind::Qr | Kind::Gs1Qr | Kind::MicroQr | Kind::Rmqr | Kind::Aztec => 0.5,
            Kind::DataMatrix | Kind::Gs1DataMatrix => 0.4,
            Kind::Pharmacode
            | Kind::UspsImb
            | Kind::RoyalMail
            | Kind::Kix
            | Kind::AustraliaPost => 0.5,
            Kind::JapanPost => 0.6,
            _ => 0.33,
        })
    }

    /// What is written below rows: only DataBar has it.
    fn words(&self) -> Option<&str> {
        matches!(
            self.kind,
            Kind::DataBarStacked | Kind::DataBarStackedOmni | Kind::DataBarExpandedStacked
        )
        .then_some(self.text.as_str())
    }

    /// Draws it in dots.
    pub(crate) fn sheet(&self, look: &Look, dpi: u32) -> Result<Sheet, Error> {
        if !(50..=2400).contains(&dpi) {
            return Err(Error::BadSize);
        }
        let dots = (self.module(look) * f64::from(dpi) / 25.4).round();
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
        if !fine(module) || !look.height.is_none_or(fine) {
            return Err(Error::BadSize);
        }
        look.check(self.kind)?;
        self.shape.drawing(self.words(), look, module)
    }
}

/// The number of a product as 14 digits, of 13 or of all, or as the element 01.
fn gtin(text: &str) -> Result<String, Error> {
    let text: Cow<str> = if text.starts_with(['(', ']']) {
        let gs1 = Gs1::read(text)?;
        match gs1.parts() {
            [one] if one.ai == "01" => one.value.clone().into(),
            _ => return Err(Error::TooLong),
        }
    } else {
        text.into()
    };
    if let Some(n) = text.chars().position(|c| !c.is_ascii_digit()) {
        return Err(Error::BadLetter(n));
    }
    let digits = text.get(..13).ok_or(Error::BadLength)?;
    let check = check_digit(digits).ok_or(Error::BadLength)?;
    match text.len() {
        13 => Ok(format!("{digits}{check}")),
        14 if right(&text) => Ok(text.into_owned()),
        14 => Err(Error::BadCheckDigit(check)),
        _ => Err(Error::BadLength),
    }
}

/// The sizes of a Data Matrix: squares, or those with so many rows and columns.
fn sizes(make: &Make) -> Result<datamatrix::SymbolList, Error> {
    let all = datamatrix::SymbolList::default();
    let (rows, columns) = (make.rows, make.columns);
    if rows.or(columns).is_none() {
        return Ok(all.enforce_square());
    }
    let (low, high) = (rows.unwrap_or(0), rows.unwrap_or(1000));
    let (left, right) = (columns.unwrap_or(0), columns.unwrap_or(1000));
    let sizes = all
        .enforce_height_in(low..=high)
        .enforce_width_in(left..=right);
    if sizes.iter().next().is_none() {
        return Err(Error::BadSize);
    }
    Ok(sizes)
}

fn matrix(text: &str, gs1: bool, make: &Make) -> Result<(usize, Vec<bool>), Error> {
    use datamatrix::DataMatrix;
    let sizes = sizes(make)?;
    matrix_of(if gs1 {
        DataMatrix::encode_gs1(text.as_bytes(), sizes)
    } else {
        DataMatrix::encode_str(text, sizes)
    })
}

fn matrix_of<E>(made: Result<datamatrix::DataMatrix, E>) -> Result<(usize, Vec<bool>), Error> {
    let bitmap = made.map_err(|_| Error::TooLong)?.bitmap();
    let (columns, rows) = (bitmap.width(), bitmap.height());
    let mut dark = vec![false; columns * rows];
    for (x, y) in bitmap.pixels() {
        if let Some(dot) = dark.get_mut(y * columns + x) {
            *dot = true;
        }
    }
    Ok((columns, dark))
}
