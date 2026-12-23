use barcode::{Code, Found, Gs1, Kind, Label, Look, Search, scan};

/// Seven codes on one label.
fn many() -> (Label, Vec<(Kind, String)>) {
    let mut label = Label::new(120.0, 90.0, 300).unwrap();
    let all = [
        (Kind::Gs1_128, "(17)271231(10)AB-12(37)144", 5.0, 5.0),
        (Kind::Code128, "hu-4711/Ab 0123456789", 5.0, 25.0),
        (Kind::Code39, "A-12 $/+%", 5.0, 45.0),
        (Kind::Itf14, "15400141288763", 5.0, 65.0),
        (Kind::Ean13, "4006381333931", 78.0, 5.0),
        (Kind::UpcE, "04252614", 78.0, 25.0),
        (Kind::Ean8, "96385074", 78.0, 45.0),
        (
            Kind::Gs1DataMatrix,
            "(01)04006381333931(10)A(21)7",
            78.0,
            65.0,
        ),
    ];
    let mut wanted = Vec::new();
    for (kind, text, x, y) in all {
        let code = Code::new(kind, text).unwrap();
        let look = Look {
            height: Some(14.0),
            words: false,
            // Three dots, and five for the squares.
            module: Some(if kind == Kind::Gs1DataMatrix {
                0.42
            } else {
                0.25
            }),
            ..Look::default()
        };
        label.code(&code, &look, x, y, 0).unwrap();
        let text = if text.starts_with('(') {
            Gs1::read(text).unwrap().raw()
        } else {
            text.to_owned()
        };
        wanted.push((kind, text));
    }
    (label, wanted)
}

/// Laid on a grey table, turned by an angle, out of focus, and lit from one side.
fn photo(png: &[u8], degrees: f64) -> Vec<u8> {
    let (wide, high, dots) = crate::dots(png);
    let side = 2000;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut out = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f64 - 1000.0, y as f64 - 1000.0);
            let mut sum = 0;
            for (ax, ay) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                let (dx, dy) = (dx + ax, dy + ay);
                let from_x = dx * cos + dy * sin + wide as f64 / 2.0;
                let from_y = dy * cos - dx * sin + high as f64 / 2.0;
                let there =
                    (0.0..wide as f64).contains(&from_x) && (0.0..high as f64).contains(&from_y);
                sum += if there {
                    usize::from(dots[from_y as usize * wide + from_x as usize]) * 200 / 255 + 30
                } else {
                    120
                };
            }
            out.push((sum / 4 * (2000 + x) / 4000) as u8);
        }
    }
    let mut png = Vec::new();
    let mut writer = png::Encoder::new(&mut png, side as u32, side as u32);
    writer.set_color(png::ColorType::Grayscale);
    let mut writer = writer.write_header().unwrap();
    writer.write_image_data(&out).unwrap();
    writer.finish().unwrap();
    png
}

#[test]
fn all_codes_are_found_in_any_direction_and_nothing_else() {
    let (label, mut wanted) = many();
    wanted.sort_by(|a, b| a.1.cmp(&b.1));
    for degrees in [0.0, 8.0, 21.0, 45.0, 90.0, 133.0, 180.0, 275.0] {
        let found = scan(&photo(&label.png(), degrees), &Search::default()).unwrap();
        let mut found: Vec<_> = found.into_iter().map(|f| (f.kind, f.text)).collect();
        found.sort_by(|a, b| a.1.cmp(&b.1));
        assert_eq!(found, wanted, "{degrees}");
    }
}

/// Those that lie askew have to be turned back before they can be read. Some are missed, most of all small QR codes, which have one mark only that says how they lie.
#[test]
fn long_ones_are_found_in_any_direction() {
    for (kind, text, least) in [
        (Kind::Pdf417, "Freight 4711, 12 pallets", 9),
        (Kind::Aztec, "HELLO-1234567", 8),
        (Kind::Rmqr, "HELLO-1234567", 5),
    ] {
        let mut label = Label::new(80.0, 60.0, 300).unwrap();
        let look = Look {
            module: Some(0.5),
            ..Look::default()
        };
        let code = Code::new(kind, text).unwrap();
        label.code(&code, &look, 8.0, 20.0, 0).unwrap();
        let mut count = 0;
        for degrees in (0..9).map(|n| f64::from(n) * 40.0 + 3.0) {
            let found = scan(&photo(&label.png(), degrees), &Search::default()).unwrap();
            for one in found {
                assert_eq!((one.kind, one.text.as_str()), (kind, text), "{degrees}");
                // Where it is said to be, near the middle.
                let spot = one.spot;
                let middle = (spot.x + spot.width / 2, spot.y + spot.height / 2);
                let near = middle.0.abs_diff(1000).max(middle.1.abs_diff(1000));
                assert!(near < 500, "{middle:?}");
                count += 1;
            }
        }
        assert!(count >= least, "{kind:?} {count}");
    }
}

/// Close to each other, what is found first decides where the search goes on: it has to be the same each time.
#[test]
fn the_same_picture_gives_the_same_codes() {
    let mut label = Label::new(62.0, 52.0, 203).unwrap();
    for (kind, text, x, y) in [
        (Kind::Pdf417, "PDF417 Code", 18.0, 1.0),
        (Kind::Qr, "QR Code", 1.0, 22.0),
        (Kind::DataMatrix, "Data Matrix Code", 26.0, 22.0),
        (Kind::MicroQr, "12345", 40.0, 30.0),
        (Kind::Qr, "another QR Code", 26.0, 33.0),
    ] {
        let look = Look {
            quiet: false,
            ..Look::default()
        };
        let code = Code::new(kind, text).unwrap();
        label.code(&code, &look, x, y, 0).unwrap();
    }
    let picture = label.png();
    let first = scan(&picture, &Search::default()).unwrap();
    assert!(first.len() > 2, "{first:?}");
    for _ in 0..30 {
        assert_eq!(scan(&picture, &Search::default()).unwrap(), first);
    }
}

/// Bars of any width are no barcode.
#[test]
fn stripes_are_nothing() {
    let mut now = 1_u64;
    let mut dice = |to: u64| {
        now = now
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (now >> 33) % to
    };
    for _ in 0..12 {
        let mut label = Label::new(100.0, 40.0, 203).unwrap();
        let mut x = 5.0;
        loop {
            let (space, bar) = ((1 + dice(4)) as f64 * 0.3, (1 + dice(4)) as f64 * 0.3);
            if x + space + bar > 95.0 {
                break;
            }
            label.bar(x + space, 5.0, bar, 30.0).unwrap();
            x += space + bar;
        }
        assert_eq!(
            scan(&label.png(), &Search::default()).unwrap(),
            [] as [Found; 0]
        );
    }
}
