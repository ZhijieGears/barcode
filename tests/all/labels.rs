use std::sync::LazyLock;

use barcode::{
    After, Align, Area, Code, Epc, Error, Fonts, Gs1, Kind, Label, Look, Paper, Print, Receipt,
    Search, State, Text, scan,
};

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
    let area = label.text(&FONTS, "Größe 收货人", &how).unwrap().area;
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
    assert!(areas[0].area.width < areas[0].area.height);
    assert_eq!(
        (areas[0].area.width, areas[0].area.height),
        (areas[1].area.height, areas[1].area.width)
    );
    assert_eq!((&areas[3], &areas[0]), (&areas[4], &areas[5]));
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
        (three.area.height / one.area.height - 2.0).abs() < 0.01,
        "{three:?} {one:?}"
    );
    let shrunk = write(
        long,
        Text {
            least: Some(3.0),
            ..how.clone()
        },
    )
    .unwrap();
    assert!(shrunk.area.height < one.area.height * 0.7);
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

/// Pictures of bytes behind a command, `x,y,` bytes a row, rows, and the first letters of what follows: 0 is black. What is left between them is the commands.
fn read_bytes(
    sent: &[u8],
    word: &str,
    tail: &str,
    shown: &[Vec<bool>],
) -> (Vec<Vec<bool>>, String) {
    let mut rows = vec![vec![false; shown[0].len()]; shown.len()];
    let (mut rest, mut said) = (sent, String::new());
    while let Some(at) = rest.windows(word.len()).position(|w| w == word.as_bytes()) {
        said.push_str(std::str::from_utf8(&rest[..at]).unwrap());
        rest = &rest[at + word.len()..];
        let mut next = || {
            let end = rest.iter().position(|b| *b == b',').unwrap();
            let number = std::str::from_utf8(&rest[..end]).unwrap().parse::<usize>();
            rest = &rest[end + 1..];
            number.unwrap()
        };
        let (x, y, wide, high) = (next(), next(), next(), next());
        rest = rest.strip_prefix(tail.as_bytes()).unwrap();
        for (n, row) in rest[..wide * high].chunks(wide).enumerate() {
            for dot in 0..wide * 8 {
                if row[dot / 8] >> (7 - dot % 8) & 1 == 0 {
                    rows[y + n][x + dot] = true;
                }
            }
        }
        rest = &rest[wide * high..];
    }
    said.push_str(std::str::from_utf8(rest).unwrap());
    (rows, said)
}

/// The rows of a receipt, and what stands before and behind them.
fn read_escpos(sent: &[u8], wide: usize) -> (Vec<Vec<bool>>, Vec<u8>, Vec<u8>) {
    let start = sent.windows(4).position(|w| w == b"\x1Dv0\0").unwrap();
    let mut rest = &sent[start..];
    let mut rows = Vec::new();
    while let Some(piece) = rest.strip_prefix(b"\x1Dv0\0") {
        let number = |n: usize| usize::from(piece[n]) + usize::from(piece[n + 1]) * 256;
        let (bytes, high) = (number(0), number(2));
        for row in piece[4..4 + bytes * high].chunks(bytes) {
            let dot = |x: usize| row.get(x / 8).is_some_and(|b| b >> (7 - x % 8) & 1 == 1);
            rows.push((0..wide).map(dot).collect());
        }
        rest = &piece[4 + bytes * high..];
    }
    (rows, sent[..start].to_vec(), rest.to_vec())
}

#[test]
fn what_is_printed_is_what_is_shown() {
    for label in [full(), small()] {
        let shown = black(&label);
        let print = Print {
            copies: 3,
            ..Print::default()
        };
        let zpl = label.zpl(&print).unwrap();
        assert_eq!(read_zpl(&zpl), shown);
        assert!(zpl.ends_with(b"^PQ3^XZ\n"));
        let (rows, said) = read_bytes(&label.tspl(&print).unwrap(), "BITMAP ", "0,", &shown);
        assert_eq!(rows, shown);
        assert!(said.starts_with("SIZE ") && said.ends_with("\r\nPRINT 1,3\r\n"));
        let (rows, said) = read_bytes(&label.epl(&print).unwrap(), "GW", "", &shown);
        assert_eq!(rows, shown);
        assert!(said.starts_with("\nN\nq") && said.ends_with("\nP3\n"));
        let receipt = Receipt {
            cut: true,
            ..Receipt::default()
        };
        let sent = label.escpos(&receipt).unwrap();
        let (rows, before, behind) = read_escpos(&sent, shown[0].len());
        assert_eq!(rows, shown);
        assert_eq!(
            (before.as_slice(), behind.as_slice()),
            (&b"\x1B@"[..], &b"\x1DVB\0"[..])
        );
    }
}

/// The commands as the handbooks of the printers have them.
#[test]
fn printers_are_told_how() {
    let mut label = Label::new(50.0, 30.0, 203).unwrap();
    label.bar(5.0, 5.0, 10.0, 10.0).unwrap();
    let gs1 = Gs1::read("(01)09506000134352(21)123456789").unwrap();
    let mut print = Print {
        copies: 2,
        paper: Paper::Gap(3.0),
        dark: Some(50),
        speed: Some(4),
        after: After::Peel,
        turned: true,
        tag: Some(Epc::new(&gs1, Some(11), 3).unwrap()),
    };
    let zpl = String::from_utf8(label.zpl(&print).unwrap()).unwrap();
    let lines: Vec<&str> = zpl.lines().collect();
    assert_eq!(lines[0], "~SD15");
    assert_eq!(lines[1], "^XA^PW400^LL240^LH0,0^LS0^POI^MNY^MMP^PR4");
    assert_eq!(lines[2], "^RS8^RFW,H^FD3066C4409047E140075BCD15^FS");
    assert_eq!(lines.last(), Some(&"^PQ2^XZ"));
    assert_eq!(label.tspl(&print).unwrap_err(), Error::Cannot("tag"));
    assert_eq!(label.epl(&print).unwrap_err(), Error::Cannot("tag"));
    print.tag = None;
    let tspl = label.tspl(&print).unwrap();
    let head = "SIZE 50.05 mm,30.03 mm\r\nGAP 3.00 mm,0 mm\r\nSET CUTTER OFF\r\nSET TEAR OFF\r\nSET PEEL ON\r\nDENSITY 8\r\nSPEED 4\r\nDIRECTION 0\r\nREFERENCE 0,0\r\nCLS\r\nBITMAP ";
    assert!(tspl.starts_with(head.as_bytes()));
    assert_eq!(label.epl(&print).unwrap_err(), Error::Cannot("speed"));
    print.speed = None;
    assert_eq!(label.epl(&print).unwrap_err(), Error::Cannot("after"));
    print.after = After::AsSet;
    assert!(
        label
            .epl(&print)
            .unwrap()
            .starts_with(b"\nN\nq400\nQ240,24\nD8\nZB\nGW")
    );
    print.paper = Paper::Mark(5.0);
    assert!(
        label
            .epl(&print)
            .unwrap()
            .starts_with(b"\nN\nq400\nQ240,B40,0\n")
    );

    let receipt = Receipt {
        cut: true,
        drawer: 1,
        beeps: 2,
    };
    let (_, before, behind) = read_escpos(&label.escpos(&receipt).unwrap(), 400);
    assert_eq!(before, b"\x1B@\x1Bp\0\x19\xFA");
    assert_eq!(behind, b"\x1DVB\0\x1BB\x02\x04");

    for wrong in [
        Print {
            copies: 0,
            ..Print::default()
        },
        Print {
            paper: Paper::Gap(f64::NAN),
            ..Print::default()
        },
        Print {
            dark: Some(101),
            ..Print::default()
        },
        Print {
            speed: Some(0),
            ..Print::default()
        },
    ] {
        assert_eq!(label.zpl(&wrong).unwrap_err(), Error::BadSize);
        assert_eq!(label.tspl(&wrong).unwrap_err(), Error::BadSize);
        assert_eq!(label.epl(&wrong).unwrap_err(), Error::BadSize);
    }
    let wrong = Receipt {
        drawer: 3,
        ..Receipt::default()
    };
    assert_eq!(label.escpos(&wrong).unwrap_err(), Error::BadSize);
}

#[test]
fn printers_say_how_they_are() {
    // As Zebra's handbook has the three lines.
    let hs = |first: &str, second: &str| {
        State::of_zpl(
            format!("\x02{first}\x03\r\n\x02{second}\x03\r\n\x021234,0\x03\r\n").as_bytes(),
        )
    };
    let fine = "030,0,0,1245,000,0,0,0,000,0,0,0";
    let state = hs(fine, "000,0,0,0,0,2,4,0,00000000,1,000").unwrap();
    assert_eq!(state, State::default());
    assert!(state.is_ready());
    let state = hs(fine, "000,0,0,0,0,2,4,0,00000012,1,000").unwrap();
    assert!(state.busy && state.is_ready() && state.left == 12);
    let state = hs(
        "030,1,1,1245,000,0,0,0,000,0,0,1",
        "001,0,1,1,1,1,4,1,00000003,1,000",
    )
    .unwrap();
    assert!(state.no_paper && state.paused && state.heat && state.open && state.no_ribbon);
    assert!(state.waiting && !state.is_ready());

    let tspl = |byte: u8| State::of_tspl(&[byte]).unwrap();
    assert!(tspl(0).is_ready() && tspl(0x20).is_ready() && tspl(0x20).busy);
    assert!(tspl(0x05).no_paper && tspl(0x05).open && !tspl(0x05).is_ready());
    assert!(tspl(0x0A).stuck && tspl(0x0A).no_ribbon);
    assert!(tspl(0x10).paused && tspl(0x80).fault);

    let esc = |bytes: [u8; 4]| State::of_escpos(&bytes).unwrap();
    assert_eq!(esc([0x12; 4]), State::default());
    // The drawer is none of its faults.
    assert_eq!(esc([0x16, 0x12, 0x12, 0x12]), State::default());
    let open = esc([0x1A, 0x16, 0x12, 0x12]);
    assert!(open.open && !open.fault && !open.is_ready());
    let empty = esc([0x1A, 0x32, 0x12, 0x7E]);
    assert!(empty.no_paper && empty.little_paper && !empty.is_ready());
    assert!(esc([0x12, 0x12, 0x12, 0x1E]).little_paper);
    assert!(esc([0x1A, 0x52, 0x1A, 0x12]).stuck);
    assert!(esc([0x1A, 0x12, 0x12, 0x12]).fault);

    for wrong in [
        &b""[..],
        b"abc",
        b"\x02\x03",
        b"\x02a,b\x03\x02c\x03",
        &[0; 4],
        &[0xFF; 4],
    ] {
        assert_eq!(State::of_zpl(wrong).unwrap_err(), Error::BadAnswer);
        assert_eq!(State::of_tspl(wrong).unwrap_err(), Error::BadAnswer);
        assert_eq!(State::of_escpos(wrong).unwrap_err(), Error::BadAnswer);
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
    assert_eq!(a.zpl(&Print::default()), b.zpl(&Print::default()));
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
    let columns = (digits.area.width / 25.4 * 300.0) as usize - 2;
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

/// How the lines of a text are, in millimetres, on a label of 100 by 100.
fn write(words: &str, how: &Text) -> Result<barcode::Written, Error> {
    Label::new(100.0, 100.0, 203)
        .unwrap()
        .text(&FONTS, words, how)
}

#[test]
fn a_word_is_made_smaller_before_it_is_broken() {
    let long = "Donaudampfschifffahrtsgesellschaft";
    let how = Text {
        width: Some(60.0),
        size: 16.0,
        lines: 2,
        least: Some(7.0),
        ..Text::default()
    };
    let alone = |words: &str, size: f64| {
        let how = Text {
            size,
            ..Text::default()
        };
        write(words, &how).unwrap().area.width
    };
    assert!(alone(long, 16.0) > 60.0 && alone(long, 7.0) < 60.0);
    let written = write(long, &how).unwrap();
    // As large as one line takes, and no larger.
    assert!(alone(long, written.size) < 60.3, "{written:?}");
    assert!(alone(long, written.size + 0.3) > 60.0, "{written:?}");
    let line = write(
        "A",
        &Text {
            size: written.size,
            ..Text::default()
        },
    )
    .unwrap();
    assert_eq!(written.area.height, line.area.height);
    // Not even the smallest letters help: it is broken, and stays as large as it fits.
    let longer = long.repeat(3);
    let broken = write(
        &longer,
        &Text {
            lines: 9,
            ..how.clone()
        },
    )
    .unwrap();
    assert_eq!(broken.size, 16.0);
    // Beside it a word that fits in small letters is not broken.
    let both = format!("{longer} {long}");
    let both = write(
        &both,
        &Text {
            lines: 99,
            ..how.clone()
        },
    )
    .unwrap();
    assert!(alone(long, both.size) < 60.3, "{both:?}");
    // Without a least size nothing is made smaller, and the word has to be broken.
    let kept = write(long, &Text { least: None, ..how }).unwrap();
    assert_eq!(kept.size, 16.0);
}

#[test]
fn letters_stay_as_large_as_asked_for() {
    let how = Text {
        width: Some(30.0),
        size: 16.0,
        ..Text::default()
    };
    let words = "one two three four";
    assert_eq!(write(words, &how).unwrap_err(), Error::TooLong);
    let small = Text {
        least: Some(4.0),
        ..how
    };
    let small = write(words, &small).unwrap();
    assert!(small.size < 12.0 && small.rest.is_empty(), "{small:?}");
}

/// The dots of a text by itself.
fn drawn(words: &str, how: &Text) -> (Vec<u8>, barcode::Written) {
    let mut label = Label::new(100.0, 100.0, 203).unwrap();
    let written = label.text(&FONTS, words, how).unwrap();
    (label.png(), written)
}

#[test]
fn what_does_not_fit_is_cut_if_that_is_asked_for() {
    let how = Text {
        width: Some(40.0),
        lines: 2,
        size: 12.0,
        least: Some(9.0),
        cut: true,
        ..Text::default()
    };
    for words in [
        "Hauptstraße 1, Hinterhaus, 10115 Berlin, beim Pförtner klingeln und warten",
        "收货人王小明上海市浦东新区小明上海市浦东新区小明上海市浦东新区",
        "Donaudampfschifffahrtsgesellschaftsdirektionskonferenz",
        "Berlin\r\nHauptstraße\r\nHof",
    ] {
        let refused = write(
            words,
            &Text {
                cut: false,
                ..how.clone()
            },
        );
        assert_eq!(refused.unwrap_err(), Error::TooLong, "{words}");
        let (png, written) = drawn(words, &how);
        assert_eq!(written.size, 9.0);
        let words = words.replace("\r\n", "\n");
        let there = words.strip_suffix(&written.rest).unwrap().trim_end();
        assert!(!written.rest.is_empty() && !there.is_empty(), "{written:?}");
        // The typefaces of the tests have no `…`: three dots do.
        // It is what the caller would have written himself, and one letter more does not fit.
        let own = |words: &str| {
            let how = Text {
                size: 9.0,
                least: None,
                cut: false,
                ..how.clone()
            };
            let mut label = Label::new(100.0, 100.0, 203).unwrap();
            label.text(&FONTS, words, &how).map(|_| label.png())
        };
        assert_eq!(png, own(&format!("{there}...")).unwrap(), "{written:?}");
        let more = words
            .chars()
            .take(there.chars().count() + 1)
            .collect::<String>();
        if !more.ends_with('\n') {
            assert!(own(&format!("{}...", more.trim_end())).is_err() || more.ends_with(' '));
        }
    }
    // What fits is left alone.
    let (_, all) = drawn("Berlin", &how);
    assert_eq!((all.rest.as_str(), all.size), ("", 12.0));
    // Not even one letter.
    let narrow = Text {
        width: Some(1.0),
        ..how
    };
    assert_eq!(write("Berlin", &narrow).unwrap_err(), Error::TooLong);
}

#[test]
fn something_stands_for_a_letter_nobody_has_if_that_is_asked_for() {
    let with = |instead: char| Text {
        size: 20.0,
        instead: Some(instead),
        ..Text::default()
    };
    // The typefaces of the tests have neither of these.
    let (png, written) = drawn("A国B國国", &with('?'));
    assert_eq!(written.missing, ['国', '國']);
    let plain = Text {
        size: 20.0,
        ..Text::default()
    };
    assert_eq!(png, drawn("A?B??", &plain).0);
    // The box is drawn even if no typeface has it.
    assert_eq!(write("□", &plain).unwrap_err(), Error::NoGlyph('□'));
    let (boxes, written) = drawn("A国B", &with('□'));
    assert_eq!(written.missing, ['国']);
    assert_ne!(boxes, drawn("A B", &plain).0);
    assert_eq!(boxes, drawn("A□B", &with('□')).0);
    // It is said before it is needed that a letter cannot stand for others.
    assert_eq!(write("A", &with('國')).unwrap_err(), Error::NoGlyph('國'));
    // Which of the letters drawn as one is missing.
    assert_eq!(
        write("e\u{0A3C}", &plain).unwrap_err(),
        Error::NoGlyph('\u{0A3C}')
    );
    // Cut and replaced at once: what is left out is as it was.
    let both = Text {
        width: Some(30.0),
        cut: true,
        ..with('□')
    };
    let written = write("国 one two three 國 four", &both).unwrap();
    assert!(written.rest.ends_with("國 four"), "{written:?}");
}

#[test]
fn typefaces_say_their_families() {
    assert_eq!(FONTS.families(), ["Noto Sans", "Noto Sans CJK SC"]);
}

#[test]
fn a_code_is_as_wide_as_a_page_wants_it() {
    let bill = Look {
        quiet: false,
        middle: barcode::Middle::SwissCross,
        ..Look::default()
    };
    for (kind, text, look, width) in [
        (Kind::Ean13, "400638133393+05", Look::default(), 40.0),
        (
            Kind::Qr,
            "a bill, more or less, with some text in it",
            bill,
            46.0,
        ),
        (Kind::RoyalMail, "LE28HS9Z", Look::default(), 61.3),
    ] {
        let code = Code::new(kind, text).unwrap();
        let look = code.fit_svg(&look, width).unwrap();
        assert!((code.size(&look).unwrap().0 - width).abs() < 1e-9);
        let svg = code.svg(&look).unwrap();
        assert!(
            svg.contains(&format!("width=\"{width}mm\"")),
            "{}",
            &svg[..200]
        );
        for none in [0.0, f64::NAN] {
            assert_eq!(code.fit_svg(&look, none).unwrap_err(), Error::BadSize);
        }
    }
}

/// Whatever somebody typed: with everything allowed it is there, or not even one letter of it fits.
#[test]
fn any_text_is_cut_and_replaced_without_loss() {
    let mut dice = crate::Dice(7);
    let parts = [
        "Hauptstraße",
        " ",
        "  ",
        "\n",
        "国",
        "收货人",
        "e\u{301}",
        "\u{1F468}\u{200D}\u{1F469}",
        "مرحبا",
        "שלום",
        "\u{202E}",
        "\t",
        "\u{AD}",
        "\u{A0}",
        "नमस्ते",
        "\r\n",
        "\u{0}",
        "...",
        "Donaudampfschifffahrtsgesellschaft",
        "1",
    ];
    for _ in 0..1500 {
        let words: String = (0..=dice.next(12))
            .map(|_| parts[dice.next(parts.len())])
            .collect();
        let how = Text {
            width: Some(1.0 + dice.next(40) as f64),
            lines: 1 + dice.next(4),
            size: 6.0 + dice.next(12) as f64,
            least: (dice.next(2) == 0).then_some(5.0),
            cut: true,
            instead: Some('□'),
            ..Text::default()
        };
        match write(&words, &how) {
            Ok(written) => {
                let words = words.replace("\r\n", "\n");
                let words = words.trim_end_matches('\n');
                assert!(words.ends_with(&written.rest), "{words:?} {written:?}");
                for letter in &written.missing {
                    assert!(words.contains(*letter), "{words:?} {written:?}");
                }
            }
            Err(error) => assert!(
                matches!(error, Error::TooLong | Error::Empty),
                "{words:?} {error:?}"
            ),
        }
    }
}
