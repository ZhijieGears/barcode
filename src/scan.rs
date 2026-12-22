//! Barcodes found in pictures.

use rxing::multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader as _};
use rxing::{
    BarcodeFormat, BinaryBitmap, DecodeHints, Luma8LuminanceSource, MultiUseMultiFormatReader,
};
use rxing::{RXingResultMetadataType, RXingResultMetadataValue, common::HybridBinarizer};

use crate::code::Kind;
use crate::error::Error;
use crate::lines::Lines;
use crate::picture::Grey;

/// A barcode found in a picture.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Found {
    /// Its sort.
    pub kind: Kind,
    /// What it says. For the sorts of GS1 as [`crate::Gs1::read`] takes it.
    pub text: String,
}

/// Finds the barcodes in a photograph or a scan, PNG or JPEG: Code 128, EAN, UPC, ITF of 6 digits and more, Code 39, QR, Data Matrix, and those of GS1. They may stand in any direction. Nothing found is an empty list.
pub fn scan(picture: &[u8]) -> Result<Vec<Found>, Error> {
    let mut picture = Grey::open(picture)?;
    let mut lines = Lines::default();
    let mut squares: Vec<Square> = Vec::new();
    let mut times = 1.0;
    loop {
        lines.look(&picture, times);
        let last = picture.width.max(picture.height) < 1000;
        let mut found = once(&picture, times);
        if found.is_empty() && squares.is_empty() {
            found = parts(&picture, times);
        }
        if last && found.is_empty() && squares.is_empty() {
            found = once(&picture.smooth(), times);
        }
        for square in found {
            if !squares.iter().any(|s| s.found == square.found) {
                squares.push(square);
            }
        }
        if last {
            break;
        }
        // Once more smaller: what is blurred is sharp again, and spots are gone.
        times *= 2.0;
        picture = picture.sized(picture.width.div_ceil(2), picture.height.div_ceil(2));
    }
    let mut all: Vec<Found> = Vec::new();
    for bars in lines.done() {
        let found = Found {
            kind: bars.kind,
            text: bars.text.clone(),
        };
        // Squares have rows that look like bars.
        let inside = squares.iter().any(|s| s.holds(bars.middle()));
        if !inside && !all.contains(&found) {
            all.push(found);
        }
    }
    all.extend(squares.into_iter().map(|s| s.found));
    Ok(all)
}

/// A QR code or a Data Matrix, and where it is: from left, top to right, bottom.
struct Square {
    found: Found,
    area: [f32; 4],
}

impl Square {
    fn holds(&self, (x, y): (f32, f32)) -> bool {
        let [left, top, right, bottom] = self.area;
        left <= x && x <= right && top <= y && y <= bottom
    }
}

/// Looks at nine parts, each half as wide and high: whatever looks for squares begins in the middle, and may never come to one in a corner.
fn parts(picture: &Grey, times: f32) -> Vec<Square> {
    let (width, height) = (picture.width / 2, picture.height / 2);
    let mut all = Vec::new();
    if width.min(height) < 100 {
        return all;
    }
    for n in 0..9 {
        let (left, top) = (n % 3 * width / 2, n / 3 * height / 2);
        let rows = picture.dots.chunks(picture.width).skip(top).take(height);
        let dots: Vec<u8> = rows
            .flat_map(|row| row.get(left..left + width).unwrap_or_default())
            .copied()
            .collect();
        // Nothing but paper or table.
        let (least, most) = (dots.iter().min(), dots.iter().max());
        if least.zip(most).is_none_or(|(a, b)| b - a < 40) {
            continue;
        }
        let part = Grey {
            width,
            height,
            dots,
        };
        for mut square in once(&part, times) {
            let (x, y) = (left as f32 * times, top as f32 * times);
            for (side, more) in square.area.iter_mut().zip([x, y, x, y]) {
                *side += more;
            }
            all.push(square);
        }
    }
    all
}

fn once(picture: &Grey, times: f32) -> Vec<Square> {
    let (width, height) = (picture.width as u32, picture.height as u32);
    let Ok(source) = Luma8LuminanceSource::new(picture.dots.clone(), width, height) else {
        return Vec::new();
    };
    let formats = [BarcodeFormat::QR_CODE, BarcodeFormat::DATA_MATRIX];
    let hints = DecodeHints {
        PossibleFormats: Some(formats.into_iter().collect()),
        TryHarder: Some(true),
        ..DecodeHints::default()
    };
    let mut reader = GenericMultipleBarcodeReader::new(MultiUseMultiFormatReader::default());
    let mut dots = BinaryBitmap::new(HybridBinarizer::new(source));
    let found = reader
        .decode_multiple_with_hints(&mut dots, &hints)
        .unwrap_or_default();
    let square = |one: &rxing::RXingResult| {
        let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for point in one.getPoints() {
            let (x, y) = (point.x * times, point.y * times);
            let [left, top, right, bottom] = area;
            area = [left.min(x), top.min(y), right.max(x), bottom.max(y)];
        }
        Some(Square {
            found: read(one)?,
            area,
        })
    };
    found.iter().filter_map(square).collect()
}

fn read(found: &rxing::RXingResult) -> Option<Found> {
    let sort = found
        .getRXingResultMetadata()
        .get(&RXingResultMetadataType::SYMBOLOGY_IDENTIFIER);
    let sort = match sort {
        Some(RXingResultMetadataValue::SymbologyIdentifier(sort)) => sort.as_str(),
        _ => "",
    };
    let text = found.getText();
    let kind = match found.getBarcodeFormat() {
        BarcodeFormat::QR_CODE if matches!(sort, "]Q3" | "]Q4") => Kind::Gs1Qr,
        BarcodeFormat::QR_CODE => Kind::Qr,
        BarcodeFormat::DATA_MATRIX if sort == "]d2" => Kind::Gs1DataMatrix,
        BarcodeFormat::DATA_MATRIX => Kind::DataMatrix,
        _ => return None,
    };
    let text = match kind {
        Kind::Gs1Qr | Kind::Gs1DataMatrix => text.trim_start_matches(crate::gs1::GS),
        _ => text,
    };
    Some(Found {
        kind,
        text: text.to_owned(),
    })
}
