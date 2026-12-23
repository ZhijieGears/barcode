//! How a barcode is drawn.

use crate::code::Kind;
use crate::error::Error;
use crate::picture::Colours;

/// What stands in the middle of a QR code. What it covers has to be corrected when the code is read: where that is not possible it is `no_room`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Middle {
    /// Nothing.
    #[default]
    Nothing,
    /// The bytes of a PNG, drawn so large that half of what can be corrected is left for dirt. With [`Level::Highest`](crate::Level::Highest) there is most.
    Picture(Vec<u8>),
    /// The cross on the payment part of a Swiss QR bill, as large as the rules of SIX want it.
    SwissCross,
}

/// How a barcode is drawn. All lengths are millimetres. On a [`Label`](crate::Label) colours are left aside: it is black.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// How wide the thinnest bar, or the smallest square, is. Without it what is usual for the sort: 0.33 for bars, 0.4 for Data Matrix, 0.5 for the other squares and for mail. In dots it is rounded to whole ones, so that all are equal.
    pub module: Option<f64>,
    /// How high the bars are. Without it: as GS1 has it for goods, else 50 modules, or 15 % of the width if that is more. Squares know their height.
    pub height: Option<f64>,
    /// Writes what it says below it.
    pub words: bool,
    /// Leaves the empty space around it without which scanners do not find it.
    pub quiet: bool,
    /// Written above it: `ISBN 978-3-16-148410-0`. ASCII; empty for nothing.
    pub title: String,
    /// What is dark: red, green, blue.
    pub dark: [u8; 3],
    /// What is light; `None` leaves it as it is behind, which should be white. Squares may be light on dark, but not every telephone reads them.
    pub light: Option<[u8; 3]>,
    /// What stands in the middle of a QR code.
    pub middle: Middle,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            module: None,
            height: None,
            words: true,
            quiet: true,
            title: String::new(),
            dark: [0; 3],
            light: Some([255; 3]),
            middle: Middle::Nothing,
        }
    }
}

/// How much light a colour gives back, 0 to 1, to a red one, as scanners for bars have it, or to all.
fn bright(colour: [u8; 3], red: bool) -> f64 {
    let [r, g, b] = colour.map(|c| (f64::from(c) / 255.0).powi(2));
    if red {
        r
    } else {
        0.21 * r + 0.72 * g + 0.07 * b
    }
}

impl Look {
    /// Whether scanners can tell the colours from each other: a contrast of 40 %, which ISO/IEC 15415 and 15416 call grade C.
    pub(crate) fn check(&self, kind: Kind) -> Result<(), Error> {
        let bars = !kind.is_square();
        let light = self.light.unwrap_or([255; 3]);
        let (dark, light) = (bright(self.dark, bars), bright(light, bars));
        let good = if bars {
            light - dark >= 0.4
        } else {
            (light - dark).abs() >= 0.4
        };
        if !good {
            return Err(Error::BadColours);
        }
        // Longer than any code is wide.
        if self.title.len() > 200 {
            return Err(Error::TooLong);
        }
        let no = |c: char| !(' '..='~').contains(&c);
        match self.title.chars().position(no) {
            Some(n) => Err(Error::BadLetter(n)),
            None => Ok(()),
        }
    }

    pub(crate) fn picture(&self) -> Result<Option<Colours>, Error> {
        match &self.middle {
            Middle::Picture(bytes) => Colours::open(bytes).map(Some),
            _ => Ok(None),
        }
    }
}
