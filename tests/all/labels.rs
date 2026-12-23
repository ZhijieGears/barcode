use std::sync::LazyLock;

use barcode::{Align, Area, Code, Error, Fonts, Kind, Label, Look, Search, Text, scan};

use crate::dots;

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    let latin = include_bytes!("../files/latin.ttf").to_vec();
    let han = include_bytes!("../files/han.otf").to_vec();
    Fonts::new([latin, han], &[]).unwrap()
});

/// Black dots by rows.
fn black(label: &Label) -> Vec<Vec<bool>> {
    let png = label.png();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&png))
        .read_info()
        .unwrap();
    let mut all = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut all).unwrap();
    assert_eq!(info.bit_depth, png::BitDepth::One);
    let wide = info.width as usize;
    let one = |row: &[u8]| {
        (0..wide)
            .map(|x| row[x / 8] >> (7 - x % 8) & 1 == 0)
            .collect()
    };
    all.chunks(wide.div_ceil(8)).map(one).collect()
}

/// The rectangle around all that is black: left, top, right, bottom.
fn edges(rows: &[Vec<bool>]) -> (usize, usize, usize, usize) {
    let top = rows.iter().position(|r| r.contains(&true)).unwrap();
    let bottom = rows.iter().rposition(|r| r.contains(&true)).unwrap() + 1;
    let left = rows
        .iter()
        .filter_map(|r| r.iter().position(|b| *b))
        .min()
        .unwrap();
    let right = rows
        .iter()
        .filter_map(|r| r.iter().rposition(|b| *b))
        .max()
        .unwrap()
        + 1;
    (left, top, right, bottom)
}

/// 25.4 mm at 100 dots an inch: 100 dots.
fn small() -> Label {
    Label::new(25.4, 25.4, 100).unwrap()
}

/// So many dots of it, in millimetres.
fn mm(dots: usize) -> f64 {
    dots as f64 * 25.4 / 100.0
}

fn full() -> Label {
    let mut label = Label::new(100.0, 60.0, 203).unwrap();
    label.bar(0.0, 0.0, 100.0, 8.0).unwrap();
    let head = Text {
        x: 2.0,
        y: 1.0,
        size: 14.0,
        bold: true,
        white: true,
        ..Text::default()
    };
    label.text(&FONTS, "易碎 FRAGILE", &head).unwrap();
    let code = Code::new(Kind::Code128, "HU 4711").unwrap();
    label.code(&code, &Look::default(), 2.0, 10.0, 0).unwrap();
    let code = Code::new(Kind::Qr, "收货人 1").unwrap();
    label
        .code(
            &code,
            &Look {
                module: Some(0.75),
                ..Look::default()
            },
            60.0,
            10.0,
            0,
        )
        .unwrap();
    label
        .picture(
            include_bytes!("../files/held.jpg"),
            2.0,
            40.0,
            20.0,
            18.0,
            true,
        )
        .unwrap();
    label
}

#[test]
fn bars_and_frames_stand_where_they_were_put() {
    let mut label = small();
    let area = label.bar(mm(3), mm(5), mm(30), mm(2)).unwrap();
    assert_eq!(edges(&black(&label)), (3, 5, 33, 7));
    assert_eq!(
        area,
        Area {
            x: mm(3),
            y: mm(5),
            width: mm(30),
            height: mm(2)
        }
    );
    let mut label = small();
    label.frame(mm(10), mm(20), mm(40), mm(30), mm(3)).unwrap();
    let rows = black(&label);
    assert_eq!(edges(&rows), (10, 20, 50, 50));
    let inside = rows.iter().flatten().filter(|b| **b).count();
    assert_eq!(inside, 40 * 30 - 34 * 24);
    // The last dot of the label can be black, the one behind it not.
    label.bar(mm(99), mm(99), mm(1), mm(1)).unwrap();
    assert!(black(&label)[99][99]);
    assert_eq!(
        label.bar(mm(99), mm(99), mm(3), mm(1)).unwrap_err(),
        Error::Outside
    );
    assert_eq!(label.bar(-1.0, 0.0, 1.0, 1.0).unwrap_err(), Error::Outside);
    assert_eq!(
        label.bar(f64::NAN, 0.0, 1.0, 1.0).unwrap_err(),
        Error::BadSize
    );
    assert_eq!(
        label.frame(0.0, 0.0, 2.0, 2.0, 1.5).unwrap_err(),
        Error::BadSize
    );
}

#[test]
fn sizes_that_are_none_are_refused() {
    for (width, height, dpi) in [
        (0.0, 10.0, 203),
        (10.0, f64::NAN, 203),
        (10.0, 10.0, 0),
        (5000.0, 5000.0, 1200),
    ] {
        assert_eq!(Label::new(width, height, dpi).unwrap_err(), Error::BadSize);
    }
}

#[test]
fn text_takes_the_place_it_says() {
    let mut label = Label::new(100.0, 40.0, 203).unwrap();
    let how = Text {
        x: 10.0,
        y: 5.0,
        size: 12.0,
        ..Text::default()
    };
    let area = label.text(&FONTS, "Größe 收货人", &how).unwrap();
    let (left, top, right, bottom) = edges(&black(&label));
    let dot = 25.4 / 203.0;
    assert!((area.x - 10.0).abs() < dot && (area.y - 5.0).abs() < dot);
    assert!(left as f64 * dot >= area.x && right as f64 * dot <= area.x + area.width + dot);
    assert!(top as f64 * dot >= area.y && bottom as f64 * dot <= area.y + area.height + dot);
    // Seven letters of the usual width and three square ones of 12 points.
    assert!((22.0..32.0).contains(&area.width), "{area:?}");
}

#[test]
fn text_turns_and_keeps_its_dots() {
    let mut areas = Vec::new();
    let mut counts = Vec::new();
    for turn in [0, 1, 2, 3, -1, 4] {
        let mut label = small();
        let how = Text {
            x: 2.0,
            y: 2.0,
            turn,
            ..Text::default()
        };
        areas.push(label.text(&FONTS, "Lp", &how).unwrap());
        let rows = black(&label);
        counts.push(rows.iter().flatten().filter(|b| **b).count());
    }
    assert!(counts.iter().all(|c| *c == counts[0]), "{counts:?}");
    assert!(areas[0].width < areas[0].height);
    assert_eq!(
        (areas[0].width, areas[0].height),
        (areas[1].height, areas[1].width)
    );
    assert_eq!((areas[3], areas[0]), (areas[4], areas[5]));
}

#[test]
fn text_wraps_shrinks_and_says_when_it_does_not_fit() {
    let write = |words: &str, how: Text| {
        Label::new(60.0, 40.0, 203)
            .unwrap()
            .text(&FONTS, words, &how)
    };
    let how = Text {
        width: Some(30.0),
        ..Text::default()
    };
    let long = "one two three four five six seven";
    assert_eq!(write(long, how.clone()).unwrap_err(), Error::TooLong);
    let three = write(
        long,
        Text {
            lines: 3,
            ..how.clone()
        },
    )
    .unwrap();
    let one = write(
        "one",
        Text {
            lines: 3,
            ..how.clone()
        },
    )
    .unwrap();
    assert!(
        (three.height / one.height - 2.0).abs() < 0.01,
        "{three:?} {one:?}"
    );
    let shrunk = write(
        long,
        Text {
            least: 3.0,
            ..how.clone()
        },
    )
    .unwrap();
    assert!(shrunk.height < one.height * 0.7);
    // A word that is wider than the line is broken; one without spaces is Chinese, and breaks anywhere.
    assert!(
        write(
            "收货人王小明上海市浦东新区",
            Text {
                lines: 2,
                ..how.clone()
            }
        )
        .is_ok()
    );
    assert!(
        write(
            "A\nB",
            Text {
                lines: 1,
                ..how.clone()
            }
        )
        .is_err()
    );
    assert!(write("A\nB\n", Text { lines: 2, ..how }).is_ok());
}

#[test]
fn a_letter_nobody_has_is_said() {
    let mut label = small();
    let error = label.text(&FONTS, "A 国", &Text::default()).unwrap_err();
    assert_eq!(error, Error::NoGlyph('国'));
    assert_eq!(
        label.text(&FONTS, "  ", &Text::default()).unwrap_err(),
        Error::Empty
    );
    let other = Text {
        family: "Arial".into(),
        ..Text::default()
    };
    assert_eq!(
        label.text(&FONTS, "A", &other).unwrap_err(),
        Error::NoFamily("Arial".into())
    );
    let latin = include_bytes!("../files/latin.ttf").to_vec();
    assert_eq!(
        Fonts::new([latin.clone(), vec![1, 2]], &[]).unwrap_err(),
        Error::BadFont(1)
    );
    assert_eq!(
        Fonts::new([latin], &["None"]).unwrap_err(),
        Error::NoFamily("None".into())
    );
    assert_eq!(Fonts::new([], &[]).unwrap_err(), Error::BadFont(0));
    for size in [0.0, f64::INFINITY] {
        assert_eq!(
            label
                .text(
                    &FONTS,
                    "A",
                    &Text {
                        size,
                        ..Text::default()
                    }
                )
                .unwrap_err(),
            Error::BadSize
        );
    }
}

#[test]
fn lines_stand_where_they_are_aligned() {
    let left = |align| {
        let mut label = Label::new(60.0, 10.0, 203).unwrap();
        let how = Text {
            width: Some(60.0),
            align,
            ..Text::default()
        };
        label.text(&FONTS, "II", &how).unwrap();
        edges(&black(&label))
    };
    let all = Label::new(60.0, 10.0, 203).unwrap();
    let wide = (all.size().0 / 25.4 * 203.0).round() as usize;
    let (a, b, c) = (left(Align::Left), left(Align::Center), left(Align::Right));
    assert!(a.0 < 6 && wide - c.2 < 6, "{a:?} {c:?}");
    assert!((b.0 + b.2).abs_diff(wide) < 6, "{b:?}");
}

#[test]
fn pictures_keep_their_shape_and_stand_upright() {
    let mut label = small();
    // 30 by 30 dots of its own: as large as the shorter side.
    let area = label
        .picture(
            include_bytes!("../files/stamp.png"),
            0.0,
            0.0,
            20.0,
            10.0,
            false,
        )
        .unwrap();
    assert!(
        (area.width - area.height).abs() < 0.3 && (area.width - 10.0).abs() < 0.3,
        "{area:?}"
    );
    assert_eq!(
        label
            .picture(b"GIF89a", 0.0, 0.0, 9.0, 9.0, false)
            .unwrap_err(),
        Error::BadPicture
    );
}

/// Greys become as many black dots as they are dark.
#[test]
fn shades_are_as_dark_as_they_were() {
    let mut png = Vec::new();
    let mut writer = png::Encoder::new(&mut png, 50, 50);
    writer.set_color(png::ColorType::Grayscale);
    let mut writer = writer.write_header().unwrap();
    writer.write_image_data(&[191; 2500]).unwrap();
    writer.finish().unwrap();
    let mut label = small();
    label.picture(&png, 0.0, 0.0, 25.4, 25.4, true).unwrap();
    let count = black(&label).iter().flatten().filter(|b| **b).count();
    assert!((2300..2700).contains(&count), "{count}");
    let mut label = small();
    label.picture(&png, 0.0, 0.0, 25.4, 25.4, false).unwrap();
    assert!(!black(&label).iter().flatten().any(|b| *b));
}

#[test]
fn a_receipt_is_as_long_as_what_is_on_it() {
    let mut label = Label::new(72.0, 1000.0, 203).unwrap();
    label.bar(0.0, 100.0, 10.0, 1.0).unwrap();
    label.trim(5.0).unwrap();
    assert!((label.size().1 - 106.0).abs() < 0.2, "{:?}", label.size());
    assert_eq!(
        black(&label).len(),
        (label.size().1 / 25.4 * 203.0).round() as usize
    );
}

/// Reads ZPL as its handbook has it: only what this crate writes.
fn read_zpl(zpl: &[u8]) -> Vec<Vec<bool>> {
    let text = std::str::from_utf8(zpl).unwrap();
    let number = |after: &str, end: &[char]| -> usize {
        let rest = text.split_once(after).unwrap().1;
        rest.split(end).next().unwrap().parse().unwrap()
    };
    let (wide, high) = (number("^PW", &['^']), number("^LL", &['^']));
    let mut rows = vec![vec![false; wide]; high];
    for field in text.split("^FO").skip(1) {
        let (place, rest) = field.split_once("^GFA,").unwrap();
        let (x, y) = place.split_once(',').unwrap();
        let (x, y): (usize, usize) = (x.parse().unwrap(), y.parse().unwrap());
        let mut parts = rest.split("^FS").next().unwrap().splitn(4, ',');
        let mut next = || parts.next().unwrap();
        let (all, total, bytes) = (next(), next(), next().parse::<usize>().unwrap());
        assert_eq!(all, total);
        let (mut done, mut line, mut times) = (Vec::<String>::new(), String::new(), 0);
        for letter in next().chars() {
            match letter {
                'G'..='Y' => times += letter as usize - 'F' as usize,
                'g'..='z' => times += (letter as usize - 'f' as usize) * 20,
                ',' => line.extend(std::iter::repeat_n('0', bytes * 2 - line.len())),
                '!' => line.extend(std::iter::repeat_n('F', bytes * 2 - line.len())),
                ':' => line = done.last().unwrap().clone(),
                digit => {
                    assert!(digit.is_ascii_hexdigit());
                    line.extend(std::iter::repeat_n(digit, times.max(1)));
                    times = 0;
                }
            }
            if line.len() == bytes * 2 {
                done.push(std::mem::take(&mut line));
            }
        }
        assert!(line.is_empty());
        assert_eq!(done.len() * bytes, total.parse::<usize>().unwrap());
        for (n, line) in done.iter().enumerate() {
            for (m, digit) in line.chars().enumerate() {
                for bit in 0..4 {
                    if digit.to_digit(16).unwrap() >> (3 - bit) & 1 == 1 {
                        rows[y + n][x + m * 4 + bit] = true;
                    }
                }
            }
        }
    }
    rows
}

#[test]
fn what_is_printed_is_what_is_shown() {
    for label in [full(), small()] {
        let shown = black(&label);
        assert_eq!(read_zpl(&label.zpl(3)), shown);
        assert!(label.zpl(3).ends_with(b"^PQ3^XZ\n"));
        // Bytes, 0 is black.
        let tspl = label.tspl(2, 3.0);
        let mut rows = vec![vec![false; shown[0].len()]; shown.len()];
        if let Some(at) = tspl.windows(7).position(|w| w == b"BITMAP ") {
            let rest = &tspl[at + 7..];
            let commas: Vec<usize> = rest
                .iter()
                .enumerate()
                .filter(|b| *b.1 == b',')
                .map(|b| b.0)
                .take(5)
                .collect();
            let head = std::str::from_utf8(&rest[..commas[4]]).unwrap();
            let n: Vec<usize> = head.split(',').map(|n| n.parse().unwrap()).collect();
            let data = &rest[commas[4] + 1..];
            for y in 0..n[3] {
                for x in 0..n[2] * 8 {
                    if data[y * n[2] + x / 8] >> (7 - x % 8) & 1 == 0 {
                        rows[n[1] + y][n[0] + x] = true;
                    }
                }
            }
            assert!(data[n[2] * n[3]..].starts_with(b"\r\n"));
        }
        assert_eq!(rows, shown);
        assert!(tspl.ends_with(b"PRINT 1,2\r\n"));
        // Bytes, 1 is black, in pieces.
        let escpos = label.escpos(true);
        let mut rest = escpos.strip_prefix(b"\x1B@").unwrap();
        let mut rows = Vec::new();
        while let Some(piece) = rest.strip_prefix(b"\x1Dv0\0") {
            let (wide, high) = (
                usize::from(piece[0]) + usize::from(piece[1]) * 256,
                usize::from(piece[2]),
            );
            let data = &piece[4..4 + wide * high];
            let one = |row: &[u8]| {
                (0..shown[0].len())
                    .map(|x| row[x / 8] >> (7 - x % 8) & 1 == 1)
                    .collect()
            };
            rows.extend(data.chunks(wide).map(one).collect::<Vec<Vec<bool>>>());
            rest = &piece[4 + wide * high..];
        }
        assert_eq!(rows, shown);
        assert_eq!(rest, b"\x1DVB\0");
    }
}

#[test]
fn codes_on_a_label_are_read_again() {
    let mut label = Label::new(100.0, 80.0, 203).unwrap();
    let put = [
        (Kind::Code128, "HU 4711", 2.0, 2.0, 0),
        (Kind::Gs1_128, "(00)340123450000000017", 2.0, 40.0, 0),
        (Kind::Qr, "收货人 1", 70.0, 2.0, 1),
    ];
    for (kind, text, x, y, turn) in put {
        let look = Look {
            module: Some(if kind == Kind::Qr { 0.75 } else { 0.25 }),
            ..Look::default()
        };
        label
            .code(&Code::new(kind, text).unwrap(), &look, x, y, turn)
            .unwrap();
    }
    let found = scan(&label.png(), &Search::default()).unwrap();
    let mut texts: Vec<_> = found.iter().map(|f| (f.kind, f.text.as_str())).collect();
    texts.sort_by_key(|t| t.1);
    let right = [
        (Kind::Gs1_128, "00340123450000000017"),
        (Kind::Code128, "HU 4711"),
        (Kind::Qr, "收货人 1"),
    ];
    assert_eq!(texts, right);
    let far = label.code(
        &Code::new(Kind::Code128, "HU 4711").unwrap(),
        &Look::default(),
        80.0,
        0.0,
        0,
    );
    assert_eq!(far.unwrap_err(), Error::Outside);
    assert_eq!(scan(&small().png(), &Search::default()).unwrap(), []);
    assert_eq!(
        scan(b"none", &Search::default()).unwrap_err(),
        Error::BadPicture
    );
}

#[test]
fn the_same_label_is_the_same_bytes() {
    let (a, b) = (full(), full());
    assert_eq!(a.zpl(1), b.zpl(1));
    assert_eq!(
        dots(
            &Code::new(Kind::Qr, "x")
                .unwrap()
                .png(&Look::default(), 300)
                .unwrap()
        )
        .0 % 29,
        0
    );
}

#[test]
fn what_is_as_wide_as_the_label_fits() {
    // 72 mm are 575.4 dots: whatever ends there fits, wherever it begins.
    for tenth in 0..719 {
        let x = f64::from(tenth) / 10.0;
        let mut label = Label::new(72.0, 30.0, 203).unwrap();
        let area = label.bar(x, 0.0, 72.0 - x, 30.0).unwrap();
        assert!((area.x + area.width - label.size().0).abs() < 1e-9, "{x}");
        label.frame(x, 0.0, 72.0 - x, 30.0, 0.1).unwrap();
        let how = Text {
            x,
            width: Some(72.0 - x),
            align: Align::Right,
            ..Text::default()
        };
        if x < 60.0 {
            label.text(&FONTS, "12.50", &how).unwrap();
        }
    }
    let mut label = Label::new(72.0, 30.0, 203).unwrap();
    assert_eq!(label.bar(40.0, 0.0, 32.3, 5.0).unwrap_err(), Error::Outside);
}

/// Left in Chinese, right in digits: on one line all the same.
#[test]
fn all_typefaces_stand_on_one_line() {
    let lowest = |words: &str| {
        let mut label = Label::new(60.0, 20.0, 300).unwrap();
        label
            .text(
                &FONTS,
                words,
                &Text {
                    size: 20.0,
                    ..Text::default()
                },
            )
            .unwrap();
        let (wide, _, dots) = crate::dots(&label.png());
        dots.iter().rposition(|d| *d == 0).unwrap() / wide
    };
    let alone = lowest("12");
    // The same digits beside a letter of another typeface, white over all that is not theirs.
    let mut label = Label::new(60.0, 20.0, 300).unwrap();
    label
        .text(
            &FONTS,
            "12收",
            &Text {
                size: 20.0,
                ..Text::default()
            },
        )
        .unwrap();
    let digits = label
        .measure(
            &FONTS,
            "12",
            &Text {
                size: 20.0,
                ..Text::default()
            },
        )
        .unwrap();
    let (wide, _, dots) = crate::dots(&label.png());
    let columns = (digits.width / 25.4 * 300.0) as usize - 2;
    let last = dots
        .chunks(wide)
        .rposition(|row| row[..columns].contains(&0))
        .unwrap();
    assert_eq!(last, alone);
}

#[test]
fn a_code_can_fill_a_place() {
    let code = Code::new(Kind::Code128, "HU 4711").unwrap();
    let look = code.fit(&Look::default(), 60.0, 203).unwrap();
    let size = code.size(&look).unwrap();
    let mut label = Label::new(60.0, 30.0, 203).unwrap();
    let x = (60.0 - size.0) / 2.0;
    let area = label.code(&code, &look, x, 0.0, 0).unwrap();
    assert!(
        (area.width - size.0).abs() < 1e-9 && size.0 > 40.0,
        "{size:?}"
    );
    assert_eq!(code.fit(&look, 10.0, 203).unwrap_err(), Error::TooLong);
    assert_eq!(code.fit(&look, f64::NAN, 203).unwrap_err(), Error::BadSize);
}
