use barcode::{Code, Error, Kind, Look};

use crate::{cases, dots};

pub fn kind(name: &str) -> Kind {
    let all = [
        Kind::Code128,
        Kind::Gs1_128,
        Kind::Ean13,
        Kind::Ean8,
        Kind::UpcA,
        Kind::UpcE,
        Kind::Itf14,
        Kind::Itf,
        Kind::Code39,
        Kind::Code93,
        Kind::Codabar,
        Kind::Msi,
        Kind::Pharmacode,
        Kind::DataBar,
        Kind::DataBarStacked,
        Kind::DataBarStackedOmni,
        Kind::DataBarLimited,
        Kind::DataBarExpanded,
        Kind::DataBarExpandedStacked,
        Kind::Qr,
        Kind::Gs1Qr,
        Kind::MicroQr,
        Kind::Rmqr,
        Kind::DataMatrix,
        Kind::Gs1DataMatrix,
        Kind::Aztec,
        Kind::Pdf417,
        Kind::UspsImb,
        Kind::RoyalMail,
        Kind::Kix,
        Kind::JapanPost,
        Kind::AustraliaPost,
    ];
    all.into_iter().find(|k| format!("{k:?}") == name).unwrap()
}

/// The modules of a code, as text: one dot each.
fn modules(code: &Code) -> Vec<String> {
    let look = Look {
        module: Some(0.254),
        height: Some(0.254),
        words: false,
        quiet: false,
        ..Look::default()
    };
    let (width, _, dots) = dots(&code.png(&look, 100).unwrap());
    let one = |d: &u8| if *d == 0 { '1' } else { '0' };
    dots.chunks(width)
        .map(|row| row.iter().map(one).collect())
        .collect()
}

#[test]
fn modules_are_those_other_programs_read() {
    let mut seen = 0;
    let mut missed = Vec::new();
    for case in cases(include_str!("../files/codes.json")) {
        let text = case["text"].as_str().unwrap();
        let name = case["kind"].as_str().unwrap();
        let made = Code::new(kind(name), text);
        let Some(problem) = case["problem"].as_str() else {
            let mut found = modules(&made.unwrap_or_else(|e| panic!("{name} {text:?}: {e}")));
            if let Some(size) = case["size"].as_u64() {
                assert!(found.len() as u64 <= size, "{text:?}: {}", found.len());
                continue;
            }
            let mut expected: Vec<&str> = case["modules"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m.as_str().unwrap())
                .collect();
            if name == "Itf14" {
                // The frame is around it.
                let bars = found.remove(5);
                found = vec![bars.trim_matches('1')[..].into()];
                expected = vec![expected[0].trim_matches('1')];
            }
            if found != expected {
                missed.push(format!(
                    "{name} {text:?} {}",
                    found.join(
                        "
"
                    )
                ));
            }
            seen += 1;
            continue;
        };
        let error = made.unwrap_err();
        let fits = match problem {
            "empty" => error == Error::Empty,
            "charset" => matches!(error, Error::BadLetter(_) | Error::BadPart { .. }),
            "checksum" => matches!(error, Error::BadCheckDigit(_)),
            "length" | "capacity" => matches!(
                error,
                Error::BadLength | Error::TooLong | Error::BadPart { .. }
            ),
            _ => true,
        };
        assert!(fits, "{name} {text:?}: {problem}, {error:?}");
    }
    assert_eq!(missed, [""; 0]);
    assert!(seen > 30, "{seen}");
}

#[test]
fn check_digits_are_added_or_have_to_be_right() {
    for (kind, short, full) in [
        (Kind::Ean13, "400638133393", "4006381333931"),
        (Kind::Ean8, "9638507", "96385074"),
        (Kind::UpcA, "03600029145", "036000291452"),
        (Kind::UpcE, "0425261", "04252614"),
        (Kind::UpcE, "425261", "04252614"),
        (Kind::Itf14, "1540014128876", "15400141288763"),
    ] {
        assert_eq!(Code::new(kind, short).unwrap().text(), full);
        assert_eq!(Code::new(kind, full).unwrap().text(), full);
        let (digits, last) = full.split_at(full.len() - 1);
        let other = if last == "9" { "0" } else { "9" };
        let right = last.chars().next().unwrap();
        assert_eq!(
            Code::new(kind, &format!("{digits}{other}")).unwrap_err(),
            Error::BadCheckDigit(right)
        );
        assert_eq!(Code::new(kind, &full[..4]).unwrap_err(), Error::BadLength);
    }
}

#[test]
fn what_is_too_long_is_said() {
    let long = "a".repeat(3000);
    for kind in [Kind::Code128, Kind::Code39, Kind::Qr, Kind::DataMatrix] {
        assert_eq!(
            Code::new(kind, &long).unwrap_err(),
            Error::TooLong,
            "{kind:?}"
        );
    }
    for (kind, letter, most) in [
        (Kind::Qr, "a", 2331),
        (Kind::Qr, "A", 3391),
        (Kind::Qr, "1", 5596),
        (Kind::DataMatrix, "1", 3116),
        (Kind::Code128, "a", 200),
        (Kind::Itf, "1", 200),
    ] {
        assert!(
            Code::new(kind, &letter.repeat(most)).is_ok(),
            "{kind:?} {letter}"
        );
        assert_eq!(
            Code::new(kind, &letter.repeat(most + 2)).unwrap_err(),
            Error::TooLong,
            "{kind:?} {letter}"
        );
    }
}

#[test]
fn sizes_are_those_asked_for() {
    let code = Code::new(Kind::Ean13, "4006381333931").unwrap();
    let look = Look {
        height: Some(20.0),
        words: false,
        ..Look::default()
    };
    let (width, height) = code.size(&look).unwrap();
    // 95 modules, and 11 and 7 beside them.
    assert!(
        (width - 113.0 * 0.33).abs() < 1e-9 && (20.0..20.4).contains(&height),
        "{width} {height}"
    );
    let (wide, high, _) = dots(&code.png(&look, 300).unwrap());
    assert_eq!(wide, 113 * 4);
    assert!((height / 25.4 * 300.0 - high as f64).abs() < 5.0, "{high}");
    let svg = code.svg(&look).unwrap();
    assert!(
        svg.contains("width=\"37.29mm\"") && svg.contains("viewBox=\"0 0 113 "),
        "{svg}"
    );
    for look in [
        Look {
            module: Some(0.0),
            ..Look::default()
        },
        Look {
            module: Some(f64::NAN),
            ..Look::default()
        },
        Look {
            height: Some(-1.0),
            ..Look::default()
        },
    ] {
        assert_eq!(code.svg(&look).unwrap_err(), Error::BadSize);
        assert_eq!(code.size(&look).unwrap_err(), Error::BadSize);
    }
    // Less than half a dot, dots that are none, and a picture nobody has the memory for.
    assert_eq!(
        code.png(
            &Look {
                module: Some(0.05),
                ..Look::default()
            },
            203
        )
        .unwrap_err(),
        Error::BadSize
    );
    assert_eq!(code.png(&Look::default(), 0).unwrap_err(), Error::BadSize);
    assert_eq!(
        code.png(
            &Look {
                module: Some(100.0),
                ..Look::default()
            },
            2400
        )
        .unwrap_err(),
        Error::BadSize
    );
}

/// Without the space it needs around it: nothing but bars.
#[test]
fn the_space_around_can_be_left_out() {
    let look = Look {
        quiet: false,
        words: false,
        ..Look::default()
    };
    for (kind, text, wide, module) in [
        (Kind::Qr, "HU 4711", 21.0, 0.5),
        (Kind::Code128, "HU 4711", 101.0, 0.33),
        (Kind::Ean8, "9638507", 67.0, 0.33),
    ] {
        let size = Code::new(kind, text).unwrap().size(&look).unwrap();
        assert!(
            (size.0 - wide * module).abs() < 1e-9,
            "{kind:?} {size:?} {}",
            size.0 / module
        );
    }
}
