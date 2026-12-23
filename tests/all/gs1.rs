use barcode::{Error, Gs1, Wrong};

use crate::cases;

/// What the engine of GS1 checks and this crate does not: which elements need or forbid others, and lists that others keep.
const NOT_HERE: [&str; 6] = [
    "missing_ai",
    "exclusive_ai",
    "coupon",
    "serial_required",
    "code",
    "company_prefix",
];

#[test]
fn reads_what_the_engine_of_gs1_reads() {
    let mut seen = 0;
    let mut missed = Vec::new();
    for case in cases(include_str!("../files/gs1.json")) {
        let text = case["text"].as_str().unwrap();
        let read = Gs1::read(text);
        let Some(problem) = case["problem"].as_str() else {
            let read = read.unwrap_or_else(|e| panic!("{text:?}: {e}"));
            let as_is = |name: &str| case[name].as_str().unwrap_or_default();
            // Said twice, the same is kept once here.
            let twice =
                |p: &barcode::Part| as_is("brackets").matches(&format!("({})", p.ai)).count() > 1;
            if !read.parts().iter().any(twice) {
                assert_eq!(read.brackets(), as_is("brackets"), "{text:?}");
                assert_eq!(read.raw(), as_is("raw"), "{text:?}");
                assert_eq!(
                    read.link("https://id.gs1.org").unwrap_or_default(),
                    as_is("link"),
                    "{text:?}"
                );
            }
            seen += 1;
            continue;
        };
        if NOT_HERE.contains(&problem) {
            continue;
        }
        if read.is_ok() {
            missed.push(format!("{text:?}: {problem}"));
        }
    }
    // Read all the same: what they say is clear.
    let clear = [
        "\"(8030)123=\": charset",
        "\"HtTp://a/b/00/006141411234567890\": not_gs1",
        "\"https://a/01/02345673\": length",
        "\"https://a/01/12312312312333/22/ABC%2d123?99=ABC&98=XYZ+987\": charset",
        "\"https://a/01/12312312312333/99/ABC\": key_qualifiers",
        "\"https://example.com/01/09520123456788?10=ABC123\": belongs_in_path",
        "\"https://id.gs1.org/01/09520123456788/10/ABC123?99=XYZ789&01=09520123456788\": duplicate_ai",
        "\"]E0123456789012\": length",
        "\"https://example.com/shop/01/9520123456788?17=251231&linkType=gs1:pip\": length",
    ];
    assert_eq!(missed, clear);
    assert!(seen > 35, "{seen}");
}

#[test]
fn says_what_is_wrong() {
    let wrong = |text: &str| Gs1::read(text).unwrap_err();
    let bad = |ai: &str, wrong| Error::BadPart {
        ai: ai.into(),
        wrong,
    };
    assert_eq!(wrong("(01)04006381333930"), bad("01", Wrong::CheckDigit));
    assert_eq!(wrong("(17)261331"), bad("17", Wrong::Date));
    assert_eq!(wrong("(3103)12"), bad("3103", Wrong::Length));
    assert_eq!(wrong("(10)A\u{e4}"), bad("10", Wrong::Letter));
    assert_eq!(wrong("(10)A(10)B"), bad("10", Wrong::Twice));
    assert_eq!(wrong("(8018)0"), bad("8018", Wrong::Length));
    assert_eq!(wrong("(05)1"), Error::UnknownAi("05".into()));
    assert_eq!(wrong(""), Error::Empty);
}

#[test]
fn a_two_digit_year_is_never_far_from_today() {
    use jiff::civil::date;
    let read = |day: &str, today| Gs1::read(&format!("17{day}")).unwrap().expiry(today);
    // General Specifications, 7.12: 51 to 99 years ahead is the century before, 50 to 99 behind the one after.
    assert_eq!(read("261231", date(2026, 12, 22)), Some(date(2026, 12, 31)));
    assert_eq!(read("760101", date(2026, 1, 1)), Some(date(2076, 1, 1)));
    assert_eq!(read("770101", date(2026, 1, 1)), Some(date(1977, 1, 1)));
    assert_eq!(read("010101", date(2099, 1, 1)), Some(date(2101, 1, 1)));
    // Without a day it is the last.
    assert_eq!(read("280200", date(2026, 1, 1)), Some(date(2028, 2, 29)));
    let made = Gs1::read("(11)260101(15)260601").unwrap();
    assert_eq!(made.date("15", date(2026, 1, 1)), Some(date(2026, 6, 1)));
    assert_eq!(
        (made.expiry(date(2026, 1, 1)), made.gtin(), made.count()),
        (None, None, None)
    );
}

#[test]
fn amounts_and_weights_are_decimals() {
    let read = Gs1::read("(01)90614141000015(3103)001250(3922)0599").unwrap();
    assert_eq!(read.decimal("310").as_deref(), Some("1.250"));
    assert_eq!(read.decimal("392").as_deref(), Some("5.99"));
    let read = Gs1::read("(3932)9780599(3100)000007(3205)000007").unwrap();
    assert_eq!(read.decimal("393").as_deref(), Some("5.99"));
    assert_eq!(read.decimal("310").as_deref(), Some("7"));
    assert_eq!(read.decimal("320").as_deref(), Some("0.00007"));
    assert_eq!(
        (
            read.decimal("10"),
            read.decimal("391"),
            read.decimal("3100")
        ),
        (None, None, None)
    );
}

#[test]
fn every_way_to_say_a_product_is_the_same() {
    let same = "04006381333931";
    for text in [
        "4006381333931",
        "04006381333931",
        "]E04006381333931",
        "]C10104006381333931",
        "\u{1D}0104006381333931",
        "https://shop.example/x/01/4006381333931?utm=1",
        "(01)04006381333931(10)A",
        " 4006381333931\r\n",
        "4006381333931+05",
        "]E3400638133393152595",
    ] {
        assert_eq!(barcode::product(text).as_deref(), Ok(same), "{text:?}");
    }
    assert_eq!(
        barcode::product("036000291452").as_deref(),
        Ok("00036000291452")
    );
    assert_eq!(barcode::product("(10)A").unwrap_err(), Error::NoProduct);
    assert_eq!(
        barcode::product("https://shop.example/").unwrap_err(),
        Error::NoProduct
    );
}

#[test]
fn a_product_alone_is_no_list_of_elements() {
    for (text, gtin) in [
        ("4006381333931", "04006381333931"),
        ("036000291452", "00036000291452"),
        ("96385074", "00000096385074"),
        ("15400141288763", "15400141288763"),
    ] {
        assert_eq!(Gs1::read(text).unwrap().gtin(), Some(gtin));
    }
    // A day whose last digit is by chance a check digit; and what is no day.
    let read = |text: &str| Gs1::read(text).unwrap().brackets();
    assert_eq!(read("17271219"), "(17)271219");
    assert_eq!(read("17271233"), "(01)00000017271233");
    assert_eq!(barcode::product("HU 4711").unwrap_err(), Error::NoProduct);
}

/// What people type wrong every day: numbers of Germany begin with 400, which is an element, too.
#[test]
fn a_product_typed_wrong_is_no_list_of_elements() {
    for (text, error) in [
        ("4006381333930", Error::BadCheckDigit('1')),
        ("4006381333930+05", Error::BadCheckDigit('1')),
        (" 4006381333930\n", Error::BadCheckDigit('1')),
        // Without the check digit it is as long as a UPC-A.
        ("400638133393", Error::BadCheckDigit('0')),
        ("036000291453", Error::BadCheckDigit('2')),
        ("96385075", Error::BadCheckDigit('4')),
        ("15400141288764", Error::BadCheckDigit('3')),
        ("10123456789012", Error::BadCheckDigit('9')),
        // A UPC-A without its check digit.
        ("41234567890", Error::BadLength),
        ("]E04006381333930", Error::BadCheckDigit('1')),
    ] {
        assert_eq!(Gs1::read(text).unwrap_err(), error, "{text}");
        assert_eq!(barcode::product(text).unwrap_err(), error, "{text}");
    }
    // With the digits of an issue beside it, as `product` has it.
    let read = |text: &str| Gs1::read(text).map(|g| g.brackets());
    assert_eq!(read("4006381333931+05").unwrap(), "(01)04006381333931");
    assert_eq!(read("]E3400638133393152595").unwrap(), "(01)04006381333931");
    // A scanner that says so, brackets, and control characters leave no doubt.
    assert_eq!(read("]C14006381333930").unwrap(), "(400)6381333930");
    assert_eq!(read("]C14006381333931").unwrap(), "(400)6381333931");
    assert_eq!(read("(400)6381333930").unwrap(), "(400)6381333930");
    assert_eq!(read("]C110123456789012").unwrap(), "(10)123456789012");
    assert_eq!(read("40063813\u{1D}3021").unwrap(), "(400)63813(30)21");
    assert_eq!(
        barcode::product("]C14006381333931").unwrap_err(),
        Error::NoProduct
    );
    // Days are as long as an EAN-8.
    assert_eq!(read("17271231").unwrap(), "(17)271231");
    assert_eq!(barcode::product("17271219").unwrap(), "00000017271219");
    assert_eq!(barcode::product("17271231").unwrap_err(), Error::NoProduct);
}

/// 04252614 is 042100005264 written short, as the General Specifications have it.
#[test]
fn the_short_form_of_a_upc_is_the_same_product() {
    assert_eq!(
        barcode::product("04252614").as_deref(),
        Ok("00042100005264")
    );
    assert_eq!(
        Gs1::read("04252614").unwrap().gtin(),
        Some("00042100005264")
    );
    assert_eq!(
        barcode::product("04252615").unwrap_err().code(),
        "bad_check_digit"
    );
}

#[test]
fn prices_come_with_their_currency() {
    let price = |text: &str| Gs1::read(text).unwrap().price();
    assert_eq!(
        price("(01)90614141000015(3922)1999"),
        Some(("19.99".into(), None))
    );
    assert_eq!(
        price("(01)90614141000015(3932)9781999"),
        Some(("19.99".into(), Some("978".into())))
    );
    assert_eq!(price("(01)90614141000015"), None);
}

/// The examples of the agencies for ISBN, ISSN and ISMN.
#[test]
fn books_have_thirteen_digits() {
    for (text, wanted) in [
        ("ISBN 0-306-40615-2", "9780306406157"),
        ("978-3-16-148410-0", "9783161484100"),
        ("isbn-10: 0-8044-2957-X", "9780804429573"),
        ("ISSN 0317-8471", "9770317847001"),
        ("2434-561X", "9772434561006"),
        ("ISMN 979-0-2600-0043-8", "9790260000438"),
        ("M-2306-7118-7", "9790230671187"),
        (
            "ISBN\u{2010}13 978\u{2011}3\u{2011}16\u{2011}148410\u{2011}0",
            "9783161484100",
        ),
    ] {
        assert_eq!(barcode::book(text).as_deref(), Ok(wanted), "{text}");
        assert_eq!(barcode::product(wanted).unwrap(), format!("0{wanted}"));
    }
    for (text, error) in [
        ("0-306-40615-3", Error::BadCheckDigit('2')),
        ("0-8044-2957-1", Error::BadCheckDigit('X')),
        ("0317-8470", Error::BadCheckDigit('1')),
        ("978-3-16-148410-1", Error::BadCheckDigit('0')),
        ("4006381333931", Error::BadLength),
        ("", Error::BadLength),
        (" ISBN 0-306-4061A-2", Error::BadLetter(16)),
        ("üü", Error::BadLetter(0)),
    ] {
        assert_eq!(barcode::book(text).unwrap_err(), error, "{text}");
    }
}
