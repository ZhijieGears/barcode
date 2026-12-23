//! What was drawn is found again: every sort that is looked for, with contents at random.

use barcode::{Code, Kind, Level, Look, Make, Search, join, scan, scan_dots};

use crate::{Dice, dots, light};

const KINDS: [Kind; 23] = [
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
    Kind::DataBar,
    Kind::DataBarStacked,
    Kind::DataBarLimited,
    Kind::DataBarExpanded,
    Kind::DataBarExpandedStacked,
    Kind::Qr,
    Kind::Gs1Qr,
    Kind::MicroQr,
    Kind::Rmqr,
    Kind::DataMatrix,
    Kind::Aztec,
    Kind::Pdf417,
];

fn text(kind: Kind, dice: &mut Dice) -> String {
    let mut some = |letters: &str, count: usize| -> String {
        let letters: Vec<char> = letters.chars().collect();
        (0..count)
            .map(|_| letters[dice.next(letters.len())])
            .collect()
    };
    let digits = "0123456789";
    match kind {
        Kind::Ean13 => format!("4{}", some(digits, 11)),
        Kind::Ean8 => some(digits, 7),
        Kind::UpcA => some(digits, 11),
        Kind::UpcE => format!("0{}", some(digits, 6)),
        Kind::Itf14 | Kind::DataBar | Kind::DataBarStacked => some(digits, 13),
        Kind::DataBarLimited => format!("0{}", some(digits, 12)),
        Kind::Itf => some(digits, 10),
        Kind::Codabar => format!("A{}B", some("0123456789-$:/.+", 9)),
        Kind::Code39 | Kind::Code93 => some("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", 9),
        Kind::MicroQr => some("ABCDEFGHIJ0123456789", 8),
        Kind::Gs1_128 | Kind::Gs1Qr | Kind::DataBarExpanded | Kind::DataBarExpandedStacked => {
            format!(
                "(01)95012345678903(3103)00{}(10){}",
                some(digits, 4),
                some("ABCabc123-/", 6)
            )
        }
        _ => some("ABCDEFGHIJabcdefghij0123456789 -/:.", 18),
    }
}

/// The text `scan` gives for a code.
fn said(code: &Code) -> String {
    match code.kind() {
        Kind::Gs1_128
        | Kind::Gs1Qr
        | Kind::DataBarExpanded
        | Kind::DataBarExpandedStacked
        | Kind::DataBar
        | Kind::DataBarStacked
        | Kind::DataBarLimited => barcode::Gs1::read(code.text()).unwrap().raw(),
        _ => code.text().to_owned(),
    }
}

#[test]
fn every_sort_is_found_and_only_when_asked_for() {
    let mut dice = Dice(77);
    for kind in KINDS {
        for n in 0..12 {
            let code = Code::new(kind, &text(kind, &mut dice)).unwrap();
            let png = code.png(&Look::default(), 200 + 10 * n).unwrap();
            let search = |kinds: Vec<Kind>| Search {
                kinds,
                first: n % 2 == 0,
            };
            for kinds in [vec![], vec![kind], vec![Kind::Code128, kind]] {
                let found = scan(&png, &search(kinds.clone())).unwrap();
                let found: Vec<_> = found.iter().map(|f| (f.kind, f.text.clone())).collect();
                assert_eq!(found, [(kind, said(&code))], "{n} {kinds:?}");
            }
            let others = KINDS.into_iter().filter(|k| *k != kind).collect();
            // A product may be written in both.
            let found = scan(&png, &search(others)).unwrap();
            assert!(found.is_empty(), "{kind:?} {found:?}");
        }
    }
}

#[test]
fn digits_beside_goods_are_found() {
    let mut dice = Dice(5);
    for kind in [Kind::Ean13, Kind::Ean8, Kind::UpcA, Kind::UpcE] {
        for n in 0..20 {
            let more = dice.next(if n % 2 == 0 { 100 } else { 100_000 });
            let text = Code::new(kind, &text(kind, &mut dice))
                .unwrap()
                .text()
                .to_owned();
            let text = if n % 2 == 0 {
                format!("{text}+{more:02}")
            } else {
                format!("{text}+{more:05}")
            };
            let png = Code::new(kind, &text)
                .unwrap()
                .png(&Look::default(), 300)
                .unwrap();
            let found = scan(&png, &Search::default()).unwrap();
            assert_eq!(
                (found.len(), found[0].kind, &found[0].text),
                (1, kind, &text)
            );
        }
    }
}

#[test]
fn bytes_come_back_as_they_were() {
    let mut dice = Dice(9);
    for kind in [
        Kind::Qr,
        Kind::Rmqr,
        Kind::DataMatrix,
        Kind::Aztec,
        Kind::Pdf417,
    ] {
        for level in [Level::Low, Level::Highest] {
            let bytes: Vec<u8> = (0..40).map(|_| dice.next(256) as u8).collect();
            let make = Make {
                level,
                ..Make::default()
            };
            let code = Code::of_bytes(kind, &bytes, &make).unwrap();
            let found = scan(
                &code.png(&Look::default(), 300).unwrap(),
                &Search::default(),
            )
            .unwrap();
            assert_eq!((found.len(), &found[0].bytes), (1, &bytes), "{kind:?}");
        }
        let text = "Größe 12 €, 收货人";
        let png = Code::new(kind, text)
            .unwrap()
            .png(&Look::default(), 300)
            .unwrap();
        assert_eq!(
            scan(&png, &Search::default()).unwrap()[0].text,
            text,
            "{kind:?}"
        );
    }
}

/// Dots of several pictures beside each other, each this far down.
fn beside(pictures: &[(Vec<u8>, usize)]) -> (Vec<u8>, usize) {
    let all: Vec<_> = pictures
        .iter()
        .map(|(png, down)| (light(png), *down))
        .collect();
    let height = all.iter().map(|((_, h, _), down)| h + down).max().unwrap();
    let mut out = Vec::new();
    for y in 0..height {
        for ((w, h, dots), down) in &all {
            match y.checked_sub(*down).filter(|y| y < h) {
                Some(y) => out.extend_from_slice(&dots[y * w..(y + 1) * w]),
                None => out.extend(std::iter::repeat_n(255, *w)),
            }
        }
    }
    let width = out.len() / height;
    (out, width)
}

#[test]
fn several_codes_are_put_together_in_any_order() {
    let text = "Müller & Söhne, 收货人 ".repeat(12);
    let codes = Code::joined(&text, 3, &Make::default()).unwrap();
    let png = |n: usize| codes[n].png(&Look::default(), 200).unwrap();
    let (dots, width) = beside(&[(png(2), 0), (png(0), 30), (png(1), 9)]);
    let mut found = scan_dots(&dots, width, &Search::default()).unwrap();
    assert_eq!(join(&found).as_deref(), Some(text.as_str()));
    let numbers: Vec<_> = found.iter().map(|f| f.joined.unwrap()).collect();
    assert!(
        numbers
            .iter()
            .all(|j| j.count == 3 && j.check == numbers[0].check)
    );
    found.pop();
    assert_eq!(join(&found), None);
    assert_eq!(join(&[]), None);
}

#[test]
fn it_says_where_they_are() {
    let look = Look::default();
    let png = |kind: Kind| Code::new(kind, "4711471").unwrap().png(&look, 300).unwrap();
    let kinds = [
        Kind::Code128,
        Kind::Qr,
        Kind::Pdf417,
        Kind::Aztec,
        Kind::DataMatrix,
    ];
    let pictures: Vec<_> = kinds
        .iter()
        .enumerate()
        .map(|(n, k)| (png(*k), 40 * n))
        .collect();
    let (dots, width) = beside(&pictures);
    let found = scan_dots(&dots, width, &Search::default()).unwrap();
    let mut left = 0;
    for ((png, down), kind) in pictures.iter().zip(kinds) {
        let (wide, high, _) = light(png);
        let spot = found
            .iter()
            .find(|f| f.kind == kind)
            .unwrap_or_else(|| panic!("{kind:?}"))
            .spot;
        let (x, y) = (spot.x as usize, spot.y as usize);
        let (w, h) = (spot.width as usize, spot.height as usize);
        assert!(
            x >= left && x + w <= left + wide && y >= *down && y + h <= down + high,
            "{kind:?} {spot:?}"
        );
        // The space around it is not part of it.
        assert!(
            w * 2 > wide && h * 3 > high,
            "{kind:?} {spot:?} of {wide} x {high}"
        );
        left += wide;
    }
}

#[test]
fn light_on_dark_is_found() {
    for kind in [
        Kind::Qr,
        Kind::DataMatrix,
        Kind::Aztec,
        Kind::MicroQr,
        Kind::Rmqr,
    ] {
        let look = Look {
            dark: [255; 3],
            light: Some([0; 3]),
            ..Look::default()
        };
        let png = Code::new(kind, "HU 4711").unwrap().png(&look, 300).unwrap();
        let found = scan(&png, &Search::default()).unwrap();
        assert_eq!(
            found.first().map(|f| f.text.as_str()),
            Some("HU 4711"),
            "{kind:?}"
        );
    }
}

#[test]
fn dots_have_to_be_whole_rows() {
    let png = Code::new(Kind::Qr, "A")
        .unwrap()
        .png(&Look::default(), 300)
        .unwrap();
    let (width, _, dots) = dots(&png);
    let scan = |dots: &[u8], width: usize| scan_dots(dots, width, &Search::default());
    assert_eq!(scan(&dots, width).unwrap().len(), 1);
    for (dots, width) in [(&dots[1..], width), (&dots[..], 0), (&[], 5)] {
        assert_eq!(scan(dots, width).unwrap_err().code(), "bad_picture");
    }
}

/// Three EAN-8 beside each other, two QR codes, and one of each.
#[cfg(feature = "label")]
#[test]
fn the_first_is_one() {
    let ean = |text: &str| Code::new(Kind::Ean8, text).unwrap();
    let qr = |text: &str| Code::new(Kind::Qr, text).unwrap();
    let picture = |codes: &[Code]| {
        let mut label = barcode::Label::new(110.0, 40.0, 300).unwrap();
        for (n, code) in codes.iter().enumerate() {
            let x = 2.0 + 36.0 * n as f64;
            label.code(code, &Look::default(), x, 4.0, 0).unwrap();
        }
        label.png()
    };
    for codes in [
        vec![ean("9638507"), ean("5512345"), ean("7351353")],
        vec![qr("one"), qr("two")],
        vec![ean("9638507"), qr("two")],
    ] {
        let picture = picture(&codes);
        let all = scan(&picture, &Search::default()).unwrap();
        assert_eq!(all.len(), codes.len());
        let first = Search {
            first: true,
            ..Search::default()
        };
        let one = scan(&picture, &first).unwrap();
        assert_eq!(one.len(), 1, "{one:?}");
        assert!(all.iter().any(|f| f.text == one[0].text));
        assert_eq!(scan(&picture, &first).unwrap(), one);
    }
}

#[test]
fn which_are_missing_is_said() {
    let codes = Code::joined(&"Freight 4711. ".repeat(20), 4, &Default::default()).unwrap();
    let found: Vec<_> = codes
        .iter()
        .flat_map(|code| {
            scan(
                &code.png(&Look::default(), 300).unwrap(),
                &Search::default(),
            )
            .unwrap()
        })
        .collect();
    assert_eq!(barcode::missing(&found), Vec::<usize>::new());
    let some = [found[3].clone(), found[1].clone()];
    assert_eq!(barcode::missing(&some), [0, 2]);
    assert_eq!(barcode::join(&some), None);
    assert_eq!(barcode::missing(&[]), Vec::<usize>::new());
}

/// Digits alone may be two things; a code that was found is one.
#[test]
fn what_was_found_is_understood_without_doubt() {
    for (kind, text, said, elements) in [
        (
            Kind::Gs1_128,
            "(10)1234567890",
            "]C1101234567890",
            "(10)1234567890",
        ),
        (
            Kind::Gs1DataMatrix,
            "(400)6381333930",
            "]d24006381333930",
            "(400)6381333930",
        ),
        (Kind::Gs1Qr, "(17)271231", "]Q317271231", "(17)271231"),
        (
            Kind::DataBar,
            "0950600013435",
            "]e00109506000134352",
            "(01)09506000134352",
        ),
        (
            Kind::Ean13,
            "400638133393",
            "]E04006381333931",
            "(01)04006381333931",
        ),
        (
            Kind::Ean13,
            "400638133393+05",
            "]E3400638133393105",
            "(01)04006381333931",
        ),
        (Kind::Ean8, "9638507", "]E496385074", "(01)00000096385074"),
        (Kind::Ean8, "0425261", "]E404252610", "(01)00000004252610"),
        (
            Kind::UpcA,
            "03600029145",
            "]E00036000291452",
            "(01)00036000291452",
        ),
        (
            Kind::UpcE,
            "0425261",
            "]E00042100005264",
            "(01)00042100005264",
        ),
    ] {
        let code = Code::new(kind, text).unwrap();
        let picture = code.png(&Look::default(), 300).unwrap();
        let found = scan(&picture, &Search::default()).unwrap();
        assert_eq!(found[0].scanned(), said, "{kind:?}");
        let read = barcode::Gs1::read(&found[0].scanned()).unwrap();
        assert_eq!(read.brackets(), elements, "{kind:?}");
    }
}
