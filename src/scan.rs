//! Barcodes found in pictures.

use crate::bars::Sorts;
use crate::code::Kind;
use crate::error::Error;
use crate::lines::Lines;
use crate::picture::Grey;
use crate::squares::{Formats, Square, squares, turned};

/// What to look for. `Search::default()` finds every sort that can be found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    /// Only these sorts, which takes less time; empty for all. A sort of GS1 comes only if it is among them, `Gs1Qr` beside `Qr`.
    pub kinds: Vec<Kind>,
    /// Stops at the first one, and gives no more than that: for a picture that shows one barcode. Of several it is any one, not the leftmost, but always the same for the same picture.
    pub first: bool,
}

/// Where something is in a picture: a rectangle around it, in dots from the upper left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "their names say it")]
pub struct Spot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Which of several QR codes that belong together one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Joined {
    /// From 0.
    pub number: usize,
    /// How many there are.
    pub count: usize,
    /// The same in all of them.
    pub check: u8,
}

/// A barcode found in a picture.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Found {
    /// Its sort.
    pub kind: Kind,
    /// What it says. For the sorts of GS1 as [`crate::Gs1::read`] takes it; with a plus before the digits beside goods.
    pub text: String,
    /// The same as it was written, before it became text: of a QR code, a Data Matrix, an Aztec or a PDF417 that holds no text.
    pub bytes: Vec<u8>,
    /// About where it is; after a photograph was held on its side, in the upright picture.
    pub spot: Spot,
    /// Of one of several QR codes that hold a text together.
    pub joined: Option<Joined>,
}

impl Found {
    /// What a scanner would send that says first which sort it was, its symbology identifier: `]C1101234567`. This is what [`crate::Gs1::read`] and [`crate::product`] understand without doubt; of `text` alone digits may be the number of a product or elements of GS1.
    pub fn scanned(&self) -> String {
        let sort = match self.kind {
            Kind::Gs1_128 => "C1",
            Kind::Code128 => "C0",
            Kind::Ean8 if !self.text.contains('+') => "E4",
            Kind::Ean13 | Kind::Ean8 | Kind::UpcA | Kind::UpcE => return self.goods(),
            Kind::DataBar
            | Kind::DataBarStacked
            | Kind::DataBarStackedOmni
            | Kind::DataBarLimited
            | Kind::DataBarExpanded
            | Kind::DataBarExpandedStacked => "e0",
            Kind::Itf | Kind::Itf14 => "I0",
            Kind::Code39 => "A0",
            Kind::Code93 => "G0",
            Kind::Codabar => "F0",
            Kind::Gs1Qr => "Q3",
            Kind::Qr | Kind::MicroQr | Kind::Rmqr => "Q1",
            Kind::Gs1DataMatrix => "d2",
            Kind::DataMatrix => "d1",
            Kind::Aztec => "z0",
            Kind::Pdf417 => "L0",
            // These are not found.
            Kind::Msi
            | Kind::Pharmacode
            | Kind::UspsImb
            | Kind::RoyalMail
            | Kind::Kix
            | Kind::JapanPost
            | Kind::AustraliaPost => "X0",
        };
        format!("]{sort}{}", self.text)
    }

    /// The same of goods: always 13 digits, those beside it behind them.
    fn goods(&self) -> String {
        let (goods, more) = self.text.split_once('+').unwrap_or((&self.text, ""));
        let wide = match self.kind {
            Kind::UpcE => crate::gs1::from_upc_e(goods),
            _ => None,
        };
        let goods = wide.as_deref().unwrap_or(goods);
        let sort = if more.is_empty() { "E0" } else { "E3" };
        format!("]{sort}{goods:0>13}{more}")
    }
}

/// Finds the barcodes in a photograph or a scan, PNG or JPEG. They may stand in any direction. Nothing found is an empty list.
pub fn scan(picture: &[u8], search: &Search) -> Result<Vec<Found>, Error> {
    Ok(look(Grey::open(picture)?, search))
}

/// The same in dots as a camera gives them, row by row, from 0, black, to 255, white; there have to be as many as `width` times a whole number.
pub fn scan_dots(dots: &[u8], width: usize, search: &Search) -> Result<Vec<Found>, Error> {
    let rows = dots.len().checked_div(width).unwrap_or(0);
    if rows == 0 || rows * width != dots.len() || dots.len() > 50_000_000 {
        return Err(Error::BadPicture);
    }
    let picture = Grey {
        width,
        height: rows,
        dots: dots.to_vec(),
    };
    Ok(look(picture, search))
}

/// Puts together what several QR codes say, in whatever order they were found: `None` while one is [`missing`].
pub fn join(found: &[Found]) -> Option<String> {
    let first = found.iter().find_map(|f| f.joined)?;
    let one = |n: usize| {
        let mut all = found.iter();
        all.find(|f| {
            f.joined
                .is_some_and(|j| (j.number, j.count, j.check) == (n, first.count, first.check))
        })
    };
    let parts: Option<Vec<&Found>> = (0..first.count).map(one).collect();
    let bytes: Vec<u8> = parts?
        .iter()
        .flat_map(|f| f.bytes.iter().copied())
        .collect();
    // All bytes together tell whether they are those that were written.
    if bytes.iter().fold(0, |all, b| all ^ b) != first.check {
        return None;
    }
    Some(crate::squares::text(Kind::Qr, &bytes))
}

/// Which of several QR codes that belong together are not there, by their numbers from 0: those that belong to the first of them that was found. Empty if all are there, or if there are none that belong together.
pub fn missing(found: &[Found]) -> Vec<usize> {
    let Some(first) = found.iter().find_map(|f| f.joined) else {
        return Vec::new();
    };
    let there = |n: &usize| {
        let mut all = found.iter().filter_map(|f| f.joined);
        all.any(|j| (j.number, j.count, j.check) == (*n, first.count, first.check))
    };
    (0..first.count).filter(|n| !there(n)).collect()
}

fn look(mut picture: Grey, search: &Search) -> Vec<Found> {
    let wanted = |kind: Kind| search.kinds.is_empty() || search.kinds.contains(&kind);
    let sorts = Sorts::of(wanted);
    let formats = Formats::of(wanted);
    let (width, height) = (picture.width as f32, picture.height as f32);
    let mut lines = Lines::new(sorts);
    let mut found: Vec<Square> = Vec::new();
    let mut times = 1.0;
    loop {
        if sorts.any() {
            lines.look(&picture, times);
        }
        let last = picture.width.max(picture.height) < 1000;
        if !(search.first && lines.any()) {
            let mut squares = squares(&picture, times, &formats, last, found.is_empty());
            for angle in lines.turned() {
                squares.extend(turned(&picture, times, Kind::Pdf417, angle));
            }
            for square in squares.into_iter().filter(|s| wanted(s.kind)) {
                let same = |s: &Square| {
                    (s.kind, &s.bytes, s.joined) == (square.kind, &square.bytes, square.joined)
                };
                if !found.iter().any(same) {
                    found.push(square);
                }
            }
        }
        if last || search.first && (lines.any() || !found.is_empty()) {
            break;
        }
        // Once more smaller: what is blurred is sharp again, and spots are gone.
        times *= 2.0;
        picture = picture.sized(picture.width.div_ceil(2), picture.height.div_ceil(2));
    }
    let spot = |points: &[(f32, f32)]| {
        let mut sides = [f32::MAX, f32::MAX, 0.0_f32, 0.0_f32];
        for (x, y) in points {
            let (x, y) = (x.clamp(0.0, width), y.clamp(0.0, height));
            sides = [
                sides[0].min(x),
                sides[1].min(y),
                sides[2].max(x),
                sides[3].max(y),
            ];
        }
        let [left, top, right, bottom] = sides.map(|s| s.round() as u32);
        Spot {
            x: left.min(right),
            y: top.min(bottom),
            width: right.saturating_sub(left),
            height: bottom.saturating_sub(top),
        }
    };
    let mut all: Vec<Found> = Vec::new();
    for bars in lines.done() {
        // Squares have rows that look like bars.
        if found.iter().any(|s| s.holds(bars.middle())) {
            continue;
        }
        if wanted(bars.kind)
            && !all
                .iter()
                .any(|f| (f.kind, &f.text) == (bars.kind, &bars.text))
        {
            all.push(Found {
                kind: bars.kind,
                bytes: bars.text.clone().into_bytes(),
                spot: spot(&bars.corners()),
                text: bars.text,
                joined: None,
            });
        }
    }
    all.extend(found.into_iter().map(|s| Found {
        kind: s.kind,
        spot: spot(&s.points),
        text: s.text,
        bytes: s.bytes,
        joined: s.joined,
    }));
    if search.first {
        all.truncate(1);
    }
    all
}
