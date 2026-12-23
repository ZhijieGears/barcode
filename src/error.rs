use std::fmt;

/// What is wrong with an element of a GS1 barcode, or a field of a [`Content`](crate::Content).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wrong {
    /// Too short or too long.
    Length,
    /// A letter it cannot have.
    Letter,
    /// Its check digit is another.
    CheckDigit,
    /// There is no such day or time.
    Date,
    /// Something it cannot say.
    Value,
    /// It is there twice, and says two things; or two are there of which only one may be.
    Twice,
}

impl Wrong {
    /// Its name in small letters.
    pub fn code(self) -> &'static str {
        match self {
            Self::Length => "length",
            Self::Letter => "letter",
            Self::CheckDigit => "check_digit",
            Self::Date => "date",
            Self::Value => "value",
            Self::Twice => "twice",
        }
    }
}

/// Why something could not be done. [`Error::code`] is what programs go by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// There is nothing to write or read.
    Empty,
    /// This sort of barcode cannot have the letter at this place, from 0.
    BadLetter(usize),
    /// This sort of barcode has another number of digits.
    BadLength,
    /// This sort of barcode holds no elements of GS1.
    NotGs1,
    /// This sort of barcode holds text only, no other bytes.
    NotBytes,
    /// The check digit should be this one.
    BadCheckDigit(char),
    /// It does not fit: into the largest barcode, or into the space there is.
    TooLong,
    /// No element of GS1 has this number.
    UnknownAi(String),
    /// An element of GS1 that cannot be so.
    BadPart {
        /// Its number.
        ai: String,
        /// What is wrong with it.
        wrong: Wrong,
    },
    /// A field of a [`Content`](crate::Content) that cannot be so.
    BadField {
        /// Its name.
        name: &'static str,
        /// What is wrong with it.
        wrong: Wrong,
    },
    /// Nothing that [`Content`](crate::Content) knows.
    NoContent,
    /// No number of a product in it; for a tag, none of anything that can have one.
    NoProduct,
    /// A size or place that is none: nought, less, or beyond reason.
    BadSize,
    /// Scanners cannot tell these colours from each other: the dark one is too light, the light one too dark, or bars are light on dark.
    BadColours,
    /// There is no room in the middle: another sort than a QR code, or one that is too small or corrects too little.
    NoRoom,
    /// It would stand partly outside the label.
    Outside,
    /// Neither a PNG nor a JPEG, a broken one, or one too large.
    BadPicture,
    /// The typeface at this place of those given, from 0, is none.
    BadFont(usize),
    /// No EPC in it that is read here.
    BadTag,
    /// This printer language has no way to say what was asked for: `tag`, `speed` or `after`.
    Cannot(&'static str),
    /// No printer answers so.
    BadAnswer,
    /// None of the typefaces is of this family.
    NoFamily(String),
    /// No typeface has this letter.
    NoGlyph(char),
}

impl Error {
    /// What it is called: never changes once published.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::BadLetter(_) => "bad_letter",
            Self::BadLength => "bad_length",
            Self::NotGs1 => "not_gs1",
            Self::NotBytes => "not_bytes",
            Self::BadCheckDigit(_) => "bad_check_digit",
            Self::TooLong => "too_long",
            Self::UnknownAi(_) => "unknown_ai",
            Self::BadPart { .. } => "bad_part",
            Self::BadField { .. } => "bad_field",
            Self::NoContent => "no_content",
            Self::NoProduct => "no_product",
            Self::BadSize => "bad_size",
            Self::BadColours => "bad_colours",
            Self::NoRoom => "no_room",
            Self::Outside => "outside",
            Self::BadPicture => "bad_picture",
            Self::BadFont(_) => "bad_font",
            Self::BadTag => "bad_tag",
            Self::Cannot(_) => "cannot",
            Self::BadAnswer => "bad_answer",
            Self::NoFamily(_) => "no_family",
            Self::NoGlyph(_) => "no_glyph",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())?;
        match self {
            Self::BadLetter(n) | Self::BadFont(n) => write!(f, ": {n}"),
            Self::BadCheckDigit(c) | Self::NoGlyph(c) => write!(f, ": {c}"),
            Self::UnknownAi(text) | Self::NoFamily(text) => write!(f, ": {text}"),
            Self::Cannot(what) => write!(f, ": {what}"),
            Self::BadPart { ai, wrong } => write!(f, ": {ai}: {}", wrong.code()),
            Self::BadField { name, wrong } => write!(f, ": {name}: {}", wrong.code()),
            Self::Empty
            | Self::NoContent
            | Self::BadLength
            | Self::NotGs1
            | Self::NotBytes
            | Self::TooLong
            | Self::NoProduct
            | Self::BadSize
            | Self::BadColours
            | Self::NoRoom
            | Self::Outside
            | Self::BadPicture
            | Self::BadTag
            | Self::BadAnswer => Ok(()),
        }
    }
}

impl std::error::Error for Error {}
