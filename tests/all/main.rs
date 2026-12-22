//! Everything together, as those who use it see it.

#[cfg(all(feature = "label", feature = "scan"))]
mod broken;
mod codes;
mod gs1;
#[cfg(all(feature = "label", feature = "scan"))]
mod labels;
#[cfg(all(feature = "label", feature = "scan"))]
mod photos;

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

fn cases(text: &str) -> Vec<serde_json::Value> {
    serde_json::from_str(text).unwrap()
}
