use barcode::{Code, Gs1, Kind, Label, Look, scan};

/// The same numbers every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

#[test]
fn spoilt_pictures_end_nothing() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut label = Label::new(50.0, 30.0, 203).unwrap();
    let put = [
        (Kind::Code128, "HU 4711", 1.0, 1.0),
        (Kind::Qr, "HU 4711", 36.0, 1.0),
        (Kind::DataMatrix, "HU 4711", 36.0, 18.0),
    ];
    for (kind, text, x, y) in put {
        let look = Look {
            module: 0.25,
            words: false,
            height: Some(8.0),
            ..Look::default()
        };
        label
            .code(&Code::new(kind, text).unwrap(), &look, x, y, 0)
            .unwrap();
    }
    let jpeg = include_bytes!("../files/held.jpg").to_vec();
    let png = label.png();
    let mut opened = 0;
    for n in 0..300 {
        let mut bytes = if n % 2 == 0 {
            png.clone()
        } else {
            jpeg.clone()
        };
        for _ in 0..=dice.next(3) {
            let at = dice.next(bytes.len());
            bytes[at] = dice.next(256) as u8;
        }
        if dice.next(4) == 0 {
            bytes.truncate(dice.next(bytes.len()));
        }
        opened += usize::from(scan(&bytes).is_ok());
        let _ =
            Label::new(20.0, 20.0, 203)
                .unwrap()
                .picture(&bytes, 0.0, 0.0, 20.0, 20.0, n % 3 == 0);
    }
    assert!(opened > 30, "{opened}");
}

/// Dots at random, and codes with holes: what finds barcodes looks at everything that may be one.
#[test]
fn dirt_is_no_barcode_and_ends_nothing() {
    let mut dice = Dice(0xDEAD_BEEF_1234_5678);
    let code = Code::new(Kind::Qr, "HU 4711 / HU 4712").unwrap();
    let clean = code.png(&Look::default(), 203).unwrap();
    let (wide, high, dots) = crate::dots(&clean);
    let mut found = 0;
    for n in 0..120 {
        let mut dots = dots.clone();
        for _ in 0..n * 4 {
            let (x, y) = (dice.next(wide), dice.next(high));
            let dot = if dice.next(2) == 0 { 0 } else { 255 };
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if x + dx < wide && y + dy < high {
                    dots[(y + dy) * wide + x + dx] = dot;
                }
            }
        }
        let mut png = Vec::new();
        let mut writer = png::Encoder::new(&mut png, wide as u32, high as u32);
        writer.set_color(png::ColorType::Grayscale);
        let mut writer = writer.write_header().unwrap();
        writer.write_image_data(&dots).unwrap();
        writer.finish().unwrap();
        for one in scan(&png).unwrap() {
            assert_eq!(one.text, "HU 4711 / HU 4712");
            found += 1;
        }
    }
    // The clean ones at least.
    assert!(found > 20, "{found}");
}

#[test]
fn whatever_is_scanned_is_read_or_refused() {
    let mut dice = Dice(42);
    let parts = [
        "01",
        "04006381333931",
        "10",
        "(",
        ")",
        "\u{1D}",
        "17",
        "270230",
        "]C1",
        "https://",
        "/",
        "?",
        "%",
        "ü",
        "8",
        "\\",
        "=",
    ];
    for _ in 0..20_000 {
        let text: String = (0..dice.next(9))
            .map(|_| parts[dice.next(parts.len())])
            .collect();
        if let Ok(read) = Gs1::read(&text) {
            // What was read is read again, in every form.
            assert_eq!(Gs1::read(&read.raw()).as_ref(), Ok(&read), "{text:?}");
            assert_eq!(Gs1::read(&read.brackets()).as_ref(), Ok(&read), "{text:?}");
        }
        let _ = (
            barcode::product(&text),
            Code::new(Kind::Gs1_128, &text),
            Code::new(Kind::Code128, &text),
        );
    }
}
