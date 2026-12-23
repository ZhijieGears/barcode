//! Sorts of barcodes against Zint 2.16, and what may be chosen about them.

use barcode::{Code, Error, Kind, Level, Look, Make, Middle};

use crate::codes::kind;
use crate::{cases, dots, light};

/// Rows of dots, those that are alike beside each other once.
fn rows(code: &Code) -> Vec<String> {
    let look = Look {
        module: Some(0.254),
        words: false,
        quiet: false,
        ..Look::default()
    };
    let (width, _, dots) = dots(&code.png(&look, 100).unwrap());
    let one = |d: &u8| if *d == 0 { '1' } else { '0' };
    let rows = dots.chunks(width);
    rows.map(|row| row.iter().map(one).collect()).collect()
}

/// The bars of mail: full, ascending, descending, or neither.
fn bars(rows: &[String]) -> String {
    let is = |y: usize, x: usize| rows[y].as_bytes()[x] == b'1';
    let below = rows.len() - 1;
    let columns = (0..rows[0].len()).filter(|x| (0..=below).any(|y| is(y, *x)));
    let one = |x: usize| match (is(0, x), is(below, x)) {
        (true, true) => 'F',
        (true, false) => 'A',
        (false, true) => 'D',
        (false, false) => 'T',
    };
    columns.map(one).collect()
}

#[test]
fn modules_are_those_of_zint() {
    let mut seen = Vec::new();
    for case in cases(include_str!("../files/zint.json")) {
        let name = case["kind"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let levels = [Level::Low, Level::Medium, Level::High, Level::Highest];
        let make = Make {
            level: case["level"]
                .as_u64()
                .map_or(Level::default(), |n| levels[n as usize]),
            columns: case["columns"].as_u64().map(|n| n as usize),
            ..Make::default()
        };
        let code =
            Code::with(kind(name), text, &make).unwrap_or_else(|e| panic!("{name} {text:?}: {e}"));
        let expected: Vec<&str> = case["modules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_str().unwrap())
            .collect();
        let mut found = rows(&code);
        if ["UspsImb", "RoyalMail", "Kix", "JapanPost", "AustraliaPost"].contains(&name) {
            found = vec![bars(&found)];
        }
        if found.len() > expected.len() {
            found.dedup();
        }
        if name == "Codabar" {
            // Zint makes wide ones twice as wide as thin ones, this crate three times.
            let wide = |row: &str| -> Vec<bool> {
                row.trim_matches('0')
                    .as_bytes()
                    .chunk_by(|a, b| a == b)
                    .map(|run| run.len() > 1)
                    .collect()
            };
            assert_eq!(wide(&found[0]), wide(expected[0]), "{text:?}");
        } else {
            assert_eq!(found, expected, "{name} {text:?}");
        }
        seen.push(name.to_owned());
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 20, "{seen:?}");
}

/// The example of the specification USPS-B-3200.
#[test]
fn mail_in_the_usa_is_as_the_postal_service_shows_it() {
    let code = Code::new(Kind::UspsImb, "0123456709498765432101234567891").unwrap();
    let wanted = "AADTFFDFTDADTAADAATFDTDDAAADDTDTTDAFADADDDTFFFDDTTTADFAAADFTDAADA";
    assert_eq!(bars(&rows(&code)), wanted);
}

#[test]
fn digits_beside_goods_have_to_be_two_or_five() {
    for (kind, text) in [
        (Kind::Ean13, "9771234567003+05"),
        (Kind::Ean13, "9783161484100+52595"),
        (Kind::Ean8, "96385074+12"),
        (Kind::UpcA, "036000291452+12345"),
        (Kind::UpcE, "04252614+99"),
    ] {
        let code = Code::new(kind, text).unwrap();
        assert_eq!(code.text(), text);
        let alone = Code::new(kind, text.split('+').next().unwrap()).unwrap();
        let wide = |code: &Code| code.size(&Look::default()).unwrap().0;
        assert!(wide(&code) > wide(&alone));
    }
    for text in ["9771234567003+5", "9771234567003+", "9771234567003+123"] {
        assert_eq!(
            Code::new(Kind::Ean13, text).unwrap_err(),
            Error::BadLength,
            "{text}"
        );
    }
    assert_eq!(
        Code::new(Kind::Ean13, "9771234567003+0x").unwrap_err(),
        Error::BadLetter(15)
    );
}

#[test]
fn what_a_sort_cannot_do_is_said() {
    let make = |rows: Option<usize>, columns: Option<usize>| Make {
        rows,
        columns,
        ..Make::default()
    };
    for (kind, make) in [
        (Kind::Code128, make(Some(21), None)),
        (Kind::Qr, make(None, Some(21))),
        (Kind::Qr, make(Some(22), None)),
        (Kind::MicroQr, make(Some(21), None)),
        (Kind::Rmqr, make(Some(8), None)),
        (Kind::Aztec, make(Some(17), None)),
        (Kind::DataMatrix, make(Some(11), None)),
        (Kind::Pdf417, make(None, Some(31))),
        (Kind::Pdf417, make(None, Some(0))),
    ] {
        assert_eq!(
            Code::with(kind, "12", &make).unwrap_err(),
            Error::BadSize,
            "{kind:?}"
        );
    }
    for (kind, text, error) in [
        (Kind::Pharmacode, "2", Error::BadLength),
        (Kind::Pharmacode, "131071", Error::TooLong),
        (Kind::Pharmacode, "1a", Error::BadLetter(1)),
        (Kind::Msi, "12a", Error::BadLetter(2)),
        (Kind::Codabar, "A12C3B", Error::BadLetter(3)),
        (Kind::Codabar, "AB", Error::Empty),
        (Kind::Code93, "ü", Error::BadLetter(0)),
        (Kind::DataBarLimited, "20012345678909", Error::BadLetter(0)),
        (Kind::UspsImb, "0123456709498765432", Error::BadLength),
        (Kind::UspsImb, "09234567094987654321", Error::BadLetter(1)),
        (Kind::RoyalMail, "LE28HS 9Z", Error::BadLetter(6)),
        (Kind::AustraliaPost, "3987465", Error::BadLength),
        (Kind::DataBarExpanded, "05", Error::UnknownAi("05".into())),
    ] {
        let found = Code::new(kind, text).unwrap_err();
        assert_eq!(found.code(), error.code(), "{kind:?} {text}: {found}");
    }
    assert_eq!(
        Code::of_bytes(Kind::Code128, b"1", &Make::default()).unwrap_err(),
        Error::NotBytes
    );
    let gs1 = barcode::Gs1::read("(10)A").unwrap();
    assert_eq!(Code::of_gs1(Kind::Qr, &gs1).unwrap_err(), Error::NotGs1);
    // Full to the last byte, and one more.
    let most = [
        (Kind::Qr, Level::Low, 2953),
        (Kind::Qr, Level::Medium, 2331),
        (Kind::Qr, Level::High, 1663),
        (Kind::Qr, Level::Highest, 1273),
        (Kind::MicroQr, Level::Low, 15),
        (Kind::Rmqr, Level::Medium, 150),
        (Kind::Aztec, Level::Medium, 1914),
        (Kind::DataMatrix, Level::Medium, 1556),
        (Kind::Pdf417, Level::Low, 1108),
    ];
    for (kind, level, most) in most {
        let make = Make {
            level,
            ..Make::default()
        };
        // Bytes that are neither letters nor digits.
        let bytes: Vec<u8> = (0..most + 1).map(|n| 0x80 | (n * 37 % 96) as u8).collect();
        assert!(
            Code::of_bytes(kind, &bytes[..most], &make).is_ok(),
            "{kind:?} {level:?}"
        );
        assert_eq!(
            Code::of_bytes(kind, &bytes, &make).unwrap_err(),
            Error::TooLong,
            "{kind:?} {level:?}"
        );
    }
}

#[test]
fn several_codes_hold_a_text_together() {
    let text = "Müller & Söhne, 收货人 ".repeat(20);
    let codes = Code::joined(&text, 5, &Make::default()).unwrap();
    let all: String = codes.iter().map(Code::text).collect();
    assert_eq!(all, text);
    assert_eq!(
        Code::joined(&text, 1, &Make::default()).unwrap_err(),
        Error::BadSize
    );
    assert_eq!(
        Code::joined(&text, 17, &Make::default()).unwrap_err(),
        Error::BadSize
    );
    assert_eq!(
        Code::joined("ab", 3, &Make::default()).unwrap_err(),
        Error::BadLength
    );
}

#[test]
fn colours_scanners_cannot_tell_apart_are_refused() {
    let look = |dark: [u8; 3], light: [u8; 3]| Look {
        dark,
        light: Some(light),
        ..Look::default()
    };
    let bars = Code::new(Kind::Code128, "A").unwrap();
    let square = Code::new(Kind::Qr, "A").unwrap();
    let (black, white, red, blue) = ([0; 3], [255; 3], [220, 0, 0], [0, 0, 160]);
    // Scanners for bars see by red light: red is white to them.
    assert!(bars.svg(&look(blue, white)).is_ok());
    assert_eq!(bars.svg(&look(red, white)).unwrap_err(), Error::BadColours);
    assert_eq!(
        bars.png(&look(white, black), 300).unwrap_err(),
        Error::BadColours
    );
    assert!(square.svg(&look(red, white)).is_ok());
    assert!(square.svg(&look(white, black)).is_ok());
    assert_eq!(
        square.svg(&look([120; 3], [160; 3])).unwrap_err(),
        Error::BadColours
    );

    let svg = square.svg(&look(blue, [255, 240, 200])).unwrap();
    assert!(svg.contains("#0000a0") && svg.contains("#fff0c8"), "{svg}");
    let none = Look {
        light: None,
        ..Look::default()
    };
    let mut decoder = png::Decoder::new(std::io::Cursor::new(square.png(&none, 300).unwrap()));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut all = vec![0; reader.output_buffer_size().unwrap()];
    assert_eq!(
        reader.next_frame(&mut all).unwrap().color_type,
        png::ColorType::Rgba
    );
    assert_eq!(all[3], 0);
}

#[test]
fn a_picture_in_the_middle_leaves_enough_to_be_read() {
    let stamp = include_bytes!("../files/stamp.png").to_vec();
    let look = |middle: Middle| Look {
        middle,
        ..Look::default()
    };
    let make = Make {
        level: Level::Highest,
        ..Make::default()
    };
    let code = Code::with(Kind::Qr, "https://example.com/4711", &make).unwrap();
    let with = code
        .png(&look(Middle::Picture(stamp.clone())), 300)
        .unwrap();
    let without = code.png(&Look::default(), 300).unwrap();
    let (a, b) = (light(&with), light(&without));
    assert_eq!(a.0, b.0);
    let other = a.2.iter().zip(&b.2).filter(|(a, b)| a != b).count();
    // At most half of 30 %, and something.
    assert!(
        other > 100 && other < a.2.len() * 15 / 100,
        "{other} of {}",
        a.2.len()
    );
    assert!(
        code.svg(&look(Middle::Picture(stamp.clone())))
            .unwrap()
            .contains("data:image/png;base64,")
    );

    let bars = Code::new(Kind::Code128, "A").unwrap();
    assert_eq!(
        bars.svg(&look(Middle::Picture(stamp.clone()))).unwrap_err(),
        Error::NoRoom
    );
    let small = Code::with(
        Kind::Qr,
        "1",
        &Make {
            level: Level::Low,
            ..Make::default()
        },
    )
    .unwrap();
    assert_eq!(
        small.svg(&look(Middle::Picture(stamp))).unwrap_err(),
        Error::NoRoom
    );
    assert_eq!(
        code.svg(&look(Middle::Picture(b"none".to_vec())))
            .unwrap_err(),
        Error::BadPicture
    );
}

#[test]
fn a_title_stands_above() {
    let code = Code::new(Kind::Ean13, "9783161484100").unwrap();
    let look = |title: &str| Look {
        title: title.to_owned(),
        ..Look::default()
    };
    let high = |look: &Look| code.size(look).unwrap().1;
    assert!(high(&look("ISBN 978-3-16-148410-0")) > high(&look("")) + 1.0);
    assert_eq!(code.svg(&look("Zürich")).unwrap_err(), Error::BadLetter(1));
    assert_eq!(
        code.svg(&look(&"A".repeat(201))).unwrap_err(),
        Error::TooLong
    );
}
