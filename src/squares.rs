//! Squares found in pictures: QR and its relatives, Data Matrix, Aztec, and PDF417. What reads them is `rxing`; here is where to look, and what comes out.

use rxing::common::{CharacterSet, HybridBinarizer, Result, string_utils::guessCharset};
use rxing::multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader as _};
use rxing::{
    BarcodeFormat, Binarizer, BinaryBitmap, DecodeHints, Exceptions, Luma8LuminanceSource,
    MultiUseMultiFormatReader, RXingResult, RXingResultMetadataType, RXingResultMetadataValue,
    Reader,
};

use crate::code::Kind;
use crate::picture::Grey;
use crate::scan::Joined;

/// What was found, and points of it: mostly the middles of the marks in its corners.
pub(crate) struct Square {
    pub kind: Kind,
    pub text: String,
    pub bytes: Vec<u8>,
    pub joined: Option<Joined>,
    pub points: Vec<(f32, f32)>,
}

impl Square {
    pub fn holds(&self, (x, y): (f32, f32)) -> bool {
        let between = |of: fn(&(f32, f32)) -> f32, at: f32| {
            let all = self.points.iter().map(of);
            all.clone().fold(f32::MAX, f32::min) <= at && at <= all.fold(f32::MIN, f32::max)
        };
        between(|p| p.0, x) && between(|p| p.1, y)
    }
}

/// Which of them are looked for.
pub(crate) struct Formats {
    /// In the order they are looked for; those together that one reader finds.
    all: Vec<Vec<BarcodeFormat>>,
    aztec: bool,
    small: bool,
}

impl Formats {
    pub fn of(wanted: impl Fn(Kind) -> bool) -> Self {
        let small = wanted(Kind::MicroQr) || wanted(Kind::Rmqr);
        let sorts = [
            (
                wanted(Kind::Qr) || wanted(Kind::Gs1Qr),
                vec![BarcodeFormat::QR_CODE],
            ),
            (
                wanted(Kind::DataMatrix) || wanted(Kind::Gs1DataMatrix),
                vec![BarcodeFormat::DATA_MATRIX],
            ),
            (wanted(Kind::Pdf417), vec![BarcodeFormat::PDF_417]),
            // The second is found only if the first is asked for, too.
            (
                small,
                vec![
                    BarcodeFormat::MICRO_QR_CODE,
                    BarcodeFormat::RECTANGULAR_MICRO_QR_CODE,
                ],
            ),
        ];
        let all = sorts.into_iter().filter(|s| s.0).map(|s| s.1).collect();
        Self {
            all,
            aztec: wanted(Kind::Aztec),
            small,
        }
    }
}

/// Looks at a picture that is so many times smaller than the first; `last` if it is not made smaller still, `none` if there was nothing in the larger ones.
pub(crate) fn squares(
    picture: &Grey,
    times: f32,
    formats: &Formats,
    last: bool,
    none: bool,
) -> Vec<Square> {
    let mut found = Vec::new();
    if !formats.all.is_empty() {
        found = once(picture, times, formats, false);
        if found.is_empty() && none {
            found = parts(picture, times, formats);
        }
        if last && found.is_empty() && none {
            found = once(&picture.smooth(), times, formats, false);
        }
        if last && found.is_empty() && none {
            found = once(picture, times, formats, true);
        }
        if found.is_empty() && none && formats.small {
            found = leaning(picture, times);
        }
    }
    if formats.aztec {
        let mut more = aztec(picture, times);
        if last && more.is_empty() && none {
            more = aztec(&picture.smooth(), times);
        }
        if last && more.is_empty() && none {
            more = aztec(&picture.inverted(), times);
        }
        found.extend(more);
    }
    found
}

/// Looks for one sort once more, turned back so that it lies along the rows: what reads it finds it only so.
pub(crate) fn turned(picture: &Grey, times: f32, kind: Kind, angle: f32) -> Vec<Square> {
    // Twice as many dots take long: a smaller picture follows.
    if picture.dots.len() > 6_000_000 {
        return Vec::new();
    }
    // What has few dots a module is read better with more.
    let larger = if picture.dots.len() < 1_000_000 {
        2.0
    } else {
        1.0
    };
    let (straight, was) = picture.turned(angle, larger);
    let formats = Formats::of(|k| k == kind);
    let mut found = once(&straight, 1.0, &formats, false);
    if found.is_empty() {
        found = once(&straight.smooth(), 1.0, &formats, false);
    }
    for point in found.iter_mut().flat_map(|s| &mut s.points) {
        let (x, y) = was(*point);
        *point = (x * times, y * times);
    }
    found
}

/// The small QR codes have one mark only: it says how to turn them.
fn leaning(picture: &Grey, times: f32) -> Vec<Square> {
    let Some(source) = source(picture) else {
        return Vec::new();
    };
    let dark = HybridBinarizer::new(source);
    let Ok(dark) = dark.get_black_matrix() else {
        return Vec::new();
    };
    let angles = crate::aztec_read::leaning(dark, picture.width, picture.height);
    let one = |angle: f32| turned(picture, times, Kind::Rmqr, angle);
    angles.into_iter().take(2).flat_map(one).collect()
}

/// Looks at nine parts, each half as wide and high: whatever looks for squares begins in the middle, and may never come to one in a corner.
fn parts(picture: &Grey, times: f32, formats: &Formats) -> Vec<Square> {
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
        for mut square in once(&part, times, formats, false) {
            for point in &mut square.points {
                point.0 += left as f32 * times;
                point.1 += top as f32 * times;
            }
            all.push(square);
        }
    }
    all
}

fn source(picture: &Grey) -> Option<Luma8LuminanceSource> {
    let (width, height) = (picture.width as u32, picture.height as u32);
    Luma8LuminanceSource::new(picture.dots.clone(), width, height).ok()
}

/// Looks for one sort after the other. Given all at once, `rxing` takes them in the order of a set, which is another in each run; and what it finds first decides where it goes on.
struct InOrder(Vec<(DecodeHints, MultiUseMultiFormatReader)>);

impl Reader for InOrder {
    fn decode<B: Binarizer>(&mut self, dots: &mut BinaryBitmap<B>) -> Result<RXingResult> {
        for (hints, reader) in &mut self.0 {
            if let Ok(found) = reader.decode_with_hints(dots, hints) {
                return Ok(found);
            }
        }
        Err(Exceptions::NOT_FOUND)
    }

    fn decode_with_hints<B: Binarizer>(
        &mut self,
        dots: &mut BinaryBitmap<B>,
        _: &DecodeHints,
    ) -> Result<RXingResult> {
        self.decode(dots)
    }
}

/// `inverted` looks for light ones on dark, too.
fn once(picture: &Grey, times: f32, formats: &Formats, inverted: bool) -> Vec<Square> {
    let Some(source) = source(picture) else {
        return Vec::new();
    };
    let one = |formats: &Vec<BarcodeFormat>| {
        let hints = DecodeHints {
            PossibleFormats: Some(formats.iter().copied().collect()),
            TryHarder: Some(true),
            AlsoInverted: Some(inverted),
            // So that each byte becomes a letter: which text they are is found out below.
            CharacterSet: Some("ISO-8859-1".to_owned()),
            ..DecodeHints::default()
        };
        (hints, MultiUseMultiFormatReader::default())
    };
    let readers = InOrder(formats.all.iter().map(one).collect());
    let mut dots = BinaryBitmap::new(HybridBinarizer::new(source));
    let found = GenericMultipleBarcodeReader::new(readers)
        .decode_multiple(&mut dots)
        .unwrap_or_default();
    found.iter().filter_map(|f| read(f, times)).collect()
}

/// Bytes as text: UTF-8 if they are, else Latin-1; those of QR codes that are not are often Japanese or Chinese.
pub(crate) fn text(kind: Kind, bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    let latin = || bytes.iter().copied().map(char::from).collect();
    if !matches!(kind, Kind::Qr | Kind::MicroQr | Kind::Rmqr) {
        return latin();
    }
    let set = guessCharset(bytes, &DecodeHints::default()).unwrap_or(CharacterSet::ISO8859_1);
    set.decode(bytes).unwrap_or_else(|_| latin())
}

/// What was read as text and as bytes; unless it is text already, each letter is a byte.
fn said_as(kind: Kind, said: &str, is_text: bool) -> (String, Vec<u8>) {
    let one = |c: char| u8::try_from(u32::from(c)).ok();
    let bytes: Option<Vec<u8>> = said.chars().map(one).collect();
    let said = match bytes {
        _ if is_text => said.to_owned(),
        Some(bytes) => return (text(kind, &bytes), bytes),
        // Japanese signs were text already; the bytes between them are not.
        None => {
            let letters: Vec<char> = said.chars().collect();
            let parts = letters.chunk_by(|a, b| one(*a).is_some() == one(*b).is_some());
            let part =
                |part: &[char]| match part.iter().copied().map(one).collect::<Option<Vec<u8>>>() {
                    Some(bytes) => text(kind, &bytes),
                    None => part.iter().collect(),
                };
            parts.map(part).collect()
        }
    };
    let bytes = said.as_bytes().to_vec();
    (said, bytes)
}

fn read(found: &RXingResult, times: f32) -> Option<Square> {
    let more = found.getRXingResultMetadata();
    let sort = match more.get(&RXingResultMetadataType::SYMBOLOGY_IDENTIFIER) {
        Some(RXingResultMetadataValue::SymbologyIdentifier(sort)) => sort.as_str(),
        _ => "",
    };
    let kind = match found.getBarcodeFormat() {
        BarcodeFormat::QR_CODE if matches!(sort, "]Q3" | "]Q4") => Kind::Gs1Qr,
        BarcodeFormat::QR_CODE => Kind::Qr,
        BarcodeFormat::MICRO_QR_CODE => Kind::MicroQr,
        BarcodeFormat::RECTANGULAR_MICRO_QR_CODE => Kind::Rmqr,
        BarcodeFormat::DATA_MATRIX if matches!(sort, "]d2" | "]d5") => Kind::Gs1DataMatrix,
        BarcodeFormat::DATA_MATRIX => Kind::DataMatrix,
        BarcodeFormat::AZTEC => Kind::Aztec,
        BarcodeFormat::PDF_417 => Kind::Pdf417,
        _ => return None,
    };
    let said = match kind {
        Kind::Gs1Qr | Kind::Gs1DataMatrix => found.getText().trim_start_matches(crate::gs1::GS),
        _ => found.getText(),
    };
    // Those that say which letters they hold are text already; of all others each letter is a byte.
    let is_text = matches!(
        sort,
        "]Q2" | "]Q4" | "]Q6" | "]d4" | "]d5" | "]d6" | "]z3" | "]z4" | "]z5" | "]L1"
    );
    let (text, bytes) = said_as(kind, said, is_text);
    let number = |name| match more.get(name) {
        Some(RXingResultMetadataValue::StructuredAppendSequence(n)) => Some(*n),
        Some(RXingResultMetadataValue::StructuredAppendParity(n)) => Some(*n),
        _ => None,
    };
    let sequence = number(&RXingResultMetadataType::STRUCTURED_APPEND_SEQUENCE);
    let check = number(&RXingResultMetadataType::STRUCTURED_APPEND_PARITY);
    let joined = sequence.zip(check).map(|(sequence, check)| Joined {
        number: (sequence >> 4 & 15) as usize,
        count: (sequence & 15) as usize + 1,
        check: check as u8,
    });
    let point = |p: &rxing::Point| (p.x * times, p.y * times);
    Some(Square {
        kind,
        text,
        bytes,
        joined,
        points: found.getPoints().iter().map(point).collect(),
    })
}

fn aztec(picture: &Grey, times: f32) -> Vec<Square> {
    let Some(source) = source(picture) else {
        return Vec::new();
    };
    let dark = HybridBinarizer::new(source);
    let Ok(dark) = dark.get_black_matrix() else {
        return Vec::new();
    };
    let found = crate::aztec_read::aztec(dark, picture.width, picture.height);
    let one = |(said, corners): (String, [(f32, f32); 4])| {
        let (text, bytes) = said_as(Kind::Aztec, &said, false);
        Square {
            kind: Kind::Aztec,
            text,
            bytes,
            joined: None,
            points: corners.map(|(x, y)| (x * times, y * times)).to_vec(),
        }
    };
    found.into_iter().map(one).collect()
}
