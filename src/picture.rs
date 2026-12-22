//! Pictures as grey dots.

use crate::error::Error;

/// Dots from 0, black, to 255, white. What can be seen through is white.
#[derive(Clone, Debug)]
pub(crate) struct Grey {
    pub width: usize,
    pub height: usize,
    pub dots: Vec<u8>,
}

/// Dots at most: what they unpack to stays below 200 MB.
const MOST: u64 = 50_000_000;

fn grey(red: u8, green: u8, blue: u8) -> u8 {
    ((u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114) / 1000) as u8
}

impl Grey {
    /// Reads a PNG or a JPEG.
    pub fn open(bytes: &[u8]) -> Result<Self, Error> {
        let made = if bytes.starts_with(b"\x89PNG") {
            Self::png(bytes)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            Self::jpeg(bytes)
        } else {
            None
        };
        made.filter(|g| g.width > 0 && g.dots.len() == g.width * g.height)
            .ok_or(Error::BadPicture)
    }

    fn png(bytes: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = (reader.info().width, reader.info().height);
        if u64::from(width) * u64::from(height) > MOST {
            return None;
        }
        let mut data = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut data).ok()?;
        data.truncate(frame.buffer_size());
        let over = |dot: u8, seen: u8| 255 - ((255 - u32::from(dot)) * u32::from(seen) / 255) as u8;
        let dots = match frame.color_type {
            png::ColorType::Grayscale => data,
            png::ColorType::GrayscaleAlpha => data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[g, a]| over(*g, *a))
                .collect(),
            png::ColorType::Rgb => data
                .as_chunks::<3>()
                .0
                .iter()
                .map(|[r, g, b]| grey(*r, *g, *b))
                .collect(),
            png::ColorType::Rgba => {
                let four = data.as_chunks::<4>().0.iter();
                four.map(|[r, g, b, a]| over(grey(*r, *g, *b), *a))
                    .collect()
            }
            png::ColorType::Indexed => return None,
        };
        Some(Self {
            width: width as usize,
            height: height as usize,
            dots,
        })
    }

    fn jpeg(bytes: &[u8]) -> Option<Self> {
        use zune_jpeg::zune_core::{
            bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
        };
        let options = DecoderOptions::default()
            .jpeg_set_out_colorspace(ColorSpace::Luma)
            .set_max_width(65_500)
            .set_max_height(65_500);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
        decoder.decode_headers().ok()?;
        let (width, height) = decoder.dimensions()?;
        if (width * height) as u64 > MOST {
            return None;
        }
        let held = decoder.exif().map_or(1, |exif| held(exif));
        let dots = decoder.decode().ok()?;
        Some(
            Self {
                width,
                height,
                dots,
            }
            .upright(held),
        )
    }

    /// Turns what a camera held on its side says about itself into an upright picture.
    fn upright(self, held: u8) -> Self {
        let (w, h) = (self.width, self.height);
        let (width, height) = if held >= 5 { (h, w) } else { (w, h) };
        if held <= 1 || held > 8 {
            return self;
        }
        let mut dots = Vec::with_capacity(self.dots.len());
        for y in 0..height {
            for x in 0..width {
                let (x, y) = match held {
                    2 => (w - 1 - x, y),
                    3 => (w - 1 - x, h - 1 - y),
                    4 => (x, h - 1 - y),
                    5 => (y, x),
                    6 => (y, h - 1 - x),
                    7 => (w - 1 - y, h - 1 - x),
                    _ => (w - 1 - y, x),
                };
                dots.push(self.dots.get(y * w + x).copied().unwrap_or(255));
            }
        }
        Self {
            width,
            height,
            dots,
        }
    }

    /// Each dot the middle of the nine around it: less noise.
    #[cfg(feature = "scan")]
    pub fn smooth(&self) -> Self {
        let (width, height) = (self.width, self.height);
        let mut sums = vec![0_u16; width];
        let mut dots = Vec::with_capacity(self.dots.len());
        let row = |y: usize| {
            self.dots
                .get(y * width..(y + 1) * width)
                .unwrap_or_default()
        };
        for y in 0..height {
            let rows = [y.saturating_sub(1), y, (y + 1).min(height - 1)].map(row);
            let [a, b, c] = rows;
            for (((sum, a), b), c) in sums.iter_mut().zip(a).zip(b).zip(c) {
                *sum = u16::from(*a) + u16::from(*b) + u16::from(*c);
            }
            let at = |x: usize| sums.get(x).copied().unwrap_or(0);
            let one = |x: usize| (at(x.saturating_sub(1)) + at(x) + at((x + 1).min(width - 1))) / 9;
            dots.extend((0..width).map(|x| one(x) as u8));
        }
        Self {
            width,
            height,
            dots,
        }
    }

    /// Made this large, each dot the middle of those it covers.
    pub fn sized(&self, width: usize, height: usize) -> Self {
        // First across, then down.
        let across = shares(self.width, width);
        let mut lines = Vec::with_capacity(width * self.height);
        for row in self.dots.chunks(self.width) {
            for (from, much) in &across {
                let part = row.get(*from..from + much.len()).unwrap_or_default();
                lines.push(
                    part.iter()
                        .zip(much)
                        .map(|(dot, much)| f32::from(*dot) * much)
                        .sum::<f32>(),
                );
            }
        }
        let mut dots = Vec::with_capacity(width * height);
        let mut sum = vec![0.0_f32; width];
        for (from, much) in shares(self.height, height) {
            sum.fill(0.0);
            for (row, much) in lines.chunks(width).skip(from).zip(&much) {
                for (sum, dot) in sum.iter_mut().zip(row) {
                    *sum += dot * much;
                }
            }
            dots.extend(sum.iter().map(|s| s.round().clamp(0.0, 255.0) as u8));
        }
        Self {
            width,
            height,
            dots,
        }
    }
}

/// For each new dot: the first old one it covers, and how much of itself each is.
fn shares(old: usize, new: usize) -> Vec<(usize, Vec<f32>)> {
    let step = old as f64 / new as f64;
    let one = |n: usize| {
        let (from, to) = (n as f64 * step, (n + 1) as f64 * step);
        let first = (from as usize).min(old - 1);
        let last = (to.ceil() as usize).clamp(first + 1, old);
        let much = |at: usize| (to.min(at as f64 + 1.0) - from.max(at as f64)).max(0.0) / step;
        let mut much: Vec<f32> = (first..last).map(|at| much(at) as f32).collect();
        let all: f32 = much.iter().sum();
        much.iter_mut()
            .for_each(|m| *m /= all.max(f32::MIN_POSITIVE));
        (first, much)
    };
    (0..new).map(one).collect()
}

/// How a camera was held, as EXIF counts it: 1 is upright.
fn held(exif: &[u8]) -> u8 {
    let read = || {
        let small = match exif.get(..2)? {
            b"II" => true,
            b"MM" => false,
            _ => return None,
        };
        let two = |at: usize| {
            let pair = *exif.get(at..)?.first_chunk::<2>()?;
            Some(if small {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            })
        };
        let four = |at: usize| {
            let all = *exif.get(at..)?.first_chunk::<4>()?;
            Some(if small {
                u32::from_le_bytes(all)
            } else {
                u32::from_be_bytes(all)
            })
        };
        let table = four(4)? as usize;
        let count = usize::from(two(table)?);
        let at = (0..count)
            .map(|n| table + 2 + n * 12)
            .find(|at| two(*at) == Some(0x0112))?;
        two(at + 8)
    };
    read().and_then(|n| u8::try_from(n).ok()).unwrap_or(1)
}
