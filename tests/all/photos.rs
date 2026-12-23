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
