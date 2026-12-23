//! Everything together, as those who use it see it.

#[cfg(all(feature = "label", feature = "scan"))]
mod broken;
mod codes;
mod content;
#[cfg(feature = "scan")]
mod found;
mod gs1;
#[cfg(all(feature = "label", feature = "scan"))]
mod labels;
#[cfg(all(feature = "label", feature = "scan"))]
mod photos;
mod sorts;
mod tags;

/// A picture read again: how wide, how high, and its dots from 0, dark, to 255.
fn dots(png: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut all = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut all).unwrap();
    assert_eq!(info.color_type, png::ColorType::Grayscale);
    (info.width as usize, info.height as usize, all)
}

/// The same of a picture in colours: how light they are.
fn light(png: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut all = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut all).unwrap();
    let each = info.color_type.samples();
    let one = |dot: &[u8]| {
        dot[..each.min(3)]
            .iter()
            .map(|c| u32::from(*c))
            .sum::<u32>()
            / each.min(3) as u32
    };
    let dots = all.chunks(each).map(|dot| one(dot) as u8).collect();
    (info.width as usize, info.height as usize, dots)
}

/// The same numbers every time.
#[cfg(feature = "scan")]
struct Dice(u64);

#[cfg(feature = "scan")]
impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

fn cases(text: &str) -> Vec<serde_json::Value> {
    serde_json::from_str(text).unwrap()
}
