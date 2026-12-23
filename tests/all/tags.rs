use barcode::{Epc, Error, Gs1};

use crate::cases;

/// The examples of annex E.3 of the Tag Data Standard 2.3.
#[test]
fn tags_hold_what_the_standard_shows() {
    let cases = cases(include_str!("../files/epc.json"));
    assert!(cases.len() >= 15);
    for case in cases {
        let gs1 = Gs1::read(case["gs1"].as_str().unwrap()).unwrap();
        let company = case["company"].as_u64().map(|c| c as usize);
        let filter = case["filter"].as_u64().unwrap() as u8;
        let hex = case["hex"].as_str().unwrap();
        let made = Epc::new(&gs1, company, filter).unwrap();
        // Tags may have more words than the code needs.
        assert_eq!(made.hex(), hex[..made.hex().len()], "{gs1:?}");
        assert!(hex[made.hex().len()..].bytes().all(|b| b == b'0'));
        assert_eq!(made.uri().as_deref(), case["uri"].as_str());
        let read = Epc::read(hex).unwrap();
        assert_eq!(
            (read.gs1(), read.filter(), read.company()),
            (&gs1, filter, company)
        );
        assert_eq!(Epc::read(&made.hex().to_lowercase()).unwrap(), made);
    }
}

#[test]
fn whatever_can_be_written_is_read_again() {
    let mut state = 88172645463325252_u64;
    let mut dice = |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let digits = |dice: &mut dyn FnMut(u64) -> u64, count: usize| -> String {
        let one = |_| char::from(b'0' + dice(10) as u8);
        (0..count).map(one).collect()
    };
    let sets = [
        "0123456789",
        "0123456789ABCDEF",
        "0123456789abcdef",
        "ABCXYZ-.:059",
        "ABCabc-_059",
        "!\"%&'()*+,-./:;<=>?_az09",
    ];
    for n in 0..3000 {
        let checked = |digits: String| {
            let last = barcode::check_digit(&digits).unwrap();
            format!("{digits}{last}")
        };
        let long = 1 + dice(16) as usize;
        let set = sets[dice(6) as usize].as_bytes();
        let more: String = (0..long)
            .map(|_| char::from(set[dice(set.len() as u64) as usize]))
            .collect();
        let parts = match n % 6 {
            0 => vec![("01", checked(digits(&mut dice, 13))), ("21", more)],
            1 => vec![("00", checked(digits(&mut dice, 17)))],
            2 => vec![
                ("414", checked(digits(&mut dice, 12))),
                ("254", format!("A{more}")),
            ],
            3 => vec![("414", checked(digits(&mut dice, 12)))],
            4 => vec![("8003", format!("0{}{more}", checked(digits(&mut dice, 12))))],
            _ => vec![("8004", format!("{}{more}", digits(&mut dice, 12)))],
        };
        let gs1 = Gs1::new(parts).unwrap();
        let company = (n % 5 != 0).then(|| 6 + dice(7) as usize);
        let filter = dice(8) as u8;
        let made =
            Epc::new(&gs1, company, filter).unwrap_or_else(|e| panic!("{gs1:?} {company:?}: {e}"));
        let read = Epc::read(&made.hex()).unwrap();
        assert_eq!(read, made);
        assert_eq!(read.gs1(), &gs1);
        // Spoilt ones are read as something else or refused.
        let mut hex = made.hex().into_bytes();
        let at = dice(hex.len() as u64) as usize;
        hex[at] = b"0123456789ABCDEF"[dice(16) as usize];
        let hex = String::from_utf8(hex).unwrap();
        let _ = Epc::read(&hex[..hex.len() - 2 * dice(9) as usize]);
    }
}

#[test]
fn what_is_no_tag_is_said() {
    let new = |text: &str, company, filter| {
        Epc::new(&Gs1::read(text).unwrap(), company, filter)
            .unwrap_err()
            .code()
    };
    assert_eq!(new("(10)A", Some(7), 0), "no_product");
    assert_eq!(new("(01)04006381333931(10)A", Some(7), 0), "bad_part");
    assert_eq!(new("(8003)04006381333931", Some(7), 0), "bad_part");
    assert_eq!(new("(01)04006381333931(21)1", Some(5), 0), "bad_size");
    assert_eq!(new("(01)04006381333931(21)1", Some(7), 8), "bad_size");
    // 0 in front: the long form. Too long for any.
    let gs1 = Gs1::read("(01)04006381333931(21)01").unwrap();
    assert_eq!(Epc::new(&gs1, Some(7), 0).unwrap().bytes().len(), 26);
    for hex in [
        "",
        "3",
        "zz",
        "00000000",
        "3066C4409047E14007",
        "F78095211411234538566CB0AFC4",
        "306FC4409047E140075BCD15",
    ] {
        assert_eq!(Epc::read(hex).unwrap_err(), Error::BadTag, "{hex}");
    }
}
