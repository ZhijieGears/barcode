use barcode::{
    Bill, Contact, Content, Error, Event, Fields, Kind, Lock, Look, Middle, Party, Payment, Place,
    When, Wifi, Wrong,
};
use jiff::civil::date;

fn said(content: &Content) -> String {
    let text = content
        .text()
        .unwrap_or_else(|e| panic!("{content:?}: {e}"));
    let read = Content::read(&text).unwrap_or_else(|e| panic!("{text:?}: {e}"));
    assert_eq!(&read, content, "{text}");
    text
}

fn wrong(content: Content) -> (&'static str, Wrong) {
    match content.text() {
        Err(Error::BadField { name, wrong }) => (name, wrong),
        other => panic!("{other:?}"),
    }
}

/// The two examples of EPC069-12, 2.3.
#[test]
fn payments_are_as_the_council_has_them() {
    let first = "BCD\n001\n1\nSCT\nBHBLDEHHXXX\nFranz Mustermänn\nDE71110220330123456789\nEUR12.3\nGDDS\nRF18539007547034";
    assert_eq!((first.chars().count(), first.len()), (95, 96));
    let payment = Payment {
        name: "Franz Mustermänn".into(),
        iban: "DE71110220330123456789".into(),
        bic: "BHBLDEHHXXX".into(),
        cents: Some(1230),
        purpose: "GDDS".into(),
        reference: "RF18539007547034".into(),
        ..Payment::default()
    };
    assert_eq!(
        Content::read(first).unwrap(),
        Content::Payment(payment.clone())
    );
    let text = said(&Content::Payment(payment.clone()));
    assert_eq!(text, first.replace("001", "002").replace("12.3", "12.30"));
    let second = "BCD\r\n002\r\n2\r\nSCT\r\n\r\nFrançois D'Alsace S.A.\r\nFR1420041010050500013M02606\r\nEUR12.3\r\n\r\n\r\nClient:Marie Louise La Lune";
    let Content::Payment(read) = Content::read(second).unwrap() else {
        panic!();
    };
    assert_eq!(read.text, "Client:Marie Louise La Lune");
    assert_eq!((read.bic.as_str(), read.cents), ("", Some(1230)));

    let with = |change: &dyn Fn(&mut Payment)| {
        let mut payment = payment.clone();
        change(&mut payment);
        wrong(Content::Payment(payment))
    };
    assert_eq!(
        with(&|p| p.iban = "DE71110220330123456788".into()),
        ("iban", Wrong::CheckDigit)
    );
    assert_eq!(with(&|p| p.cents = Some(0)), ("cents", Wrong::Value));
    assert_eq!(
        with(&|p| p.cents = Some(100_000_000_000)),
        ("cents", Wrong::Value)
    );
    assert_eq!(with(&|p| p.name.clear()), ("name", Wrong::Length));
    assert_eq!(with(&|p| p.name = "a\nb".into()), ("name", Wrong::Letter));
    assert_eq!(with(&|p| p.text = "both".into()), ("text", Wrong::Twice));
    assert_eq!(
        with(&|p| p.reference = "RF18539007547035".into()),
        ("reference", Wrong::CheckDigit)
    );
}

/// Examples 1 to 6 of annex A of the Swiss guidelines 2.4. In the fourth they print `RF72`, for which the check of ISO 11649 they ask for does not come out: it is `RF24` here.
#[test]
fn swiss_bills_are_as_the_guidelines_have_them() {
    let creditor = "S|Max Muster & Söhne (sample company)|Musterstrasse|123|8000|Seldwyla|CH";
    let simon = "S|Simon Muster|Musterstrasse|1|8000|Seldwyla|CH";
    let sarah = "S|Sarah Beispiel|Musterstrasse|1|8000|Seldwyla|CH";
    let vaduz = "S|Max Muster & Söhne (sample company)|Musterstrasse|123|9490|Vaduz|LI";
    let konstanz = "S|Sarah Beispiel|Musterstrasse|1|78462|Konstanz|DE";
    let none = "||||||";
    let all = [
        format!(
            "SPC|0200|1|CH6431961000004421557|{creditor}|{none}|50.00|CHF|{simon}|QRR|000008207791225857421286694|Payment of travel|EPD||"
        ),
        format!(
            "SPC|0200|1|CH4431999123000889012|{creditor}|{none}|1949.75|CHF|{simon}|QRR|210000000003139471430009017|Order from 15.10.2020|EPD|//S1/10/1234/11/201021/30/102673386/32/7.7/40/0:30|eBill/B/simon.muster@example.com"
        ),
        format!(
            "SPC|0200|1|CH5204835012345671000|S|Muster Stiftung (sample foundation)|P.O. box||3001|Bern|CH|{none}||CHF|{none}|NON|||EPD"
        ),
        format!(
            "SPC|0200|1|CH5800791123000889012|S|Muster Krankenkasse (sample health insurer)|Musterstrasse|12|8000|Seldwyla|CH|{none}|211.00|CHF|{sarah}|SCOR|RF240191230100405JSH0438||EPD"
        ),
        format!(
            "SPC|0200|1|CH5800791123000889012|{vaduz}|{none}|199.95|CHF|{sarah}|SCOR|RF18539007547034||EPD"
        ),
        format!(
            "SPC|0200|1|CH5800791123000889012|{creditor}|{none}|199.95|CHF|{konstanz}|SCOR|RF18539007547034||EPD"
        ),
    ];
    for one in all {
        for end in ["\n", "\r\n"] {
            let text = one.replace('|', end);
            let read = Content::read(&text).unwrap_or_else(|e| panic!("{one}: {e}"));
            assert_eq!(said(&read), one.trim_end_matches('|').replace('|', "\n"));
            let Content::Bill(mut bill) = read else {
                panic!();
            };
            if bill.reference.starts_with("RF24") {
                let printed = text.replace("RF24", "RF72");
                let error = Error::BadField {
                    name: "reference",
                    wrong: Wrong::CheckDigit,
                };
                assert_eq!(Content::read(&printed).unwrap_err(), error);
            }
            // The last digit of a reference is reckoned.
            if bill.reference.len() == 27 {
                bill.reference.pop();
                assert_eq!(
                    Content::Bill(bill).text().unwrap(),
                    text.trim_end().replace("\r\n", "\n")
                );
            }
        }
    }
}

#[test]
fn swiss_bills_that_banks_refuse_are_not_made() {
    let party = Party {
        name: "Muster AG".into(),
        postcode: "8000".into(),
        town: "Seldwyla".into(),
        country: "CH".into(),
        ..Party::default()
    };
    let bill = Bill {
        iban: "CH64 3196 1000 0044 2155 7".into(),
        creditor: party.clone(),
        cents: Some(5000),
        currency: "CHF".into(),
        reference: "00 00082 07791 22585 74212 86694".into(),
        ..Bill::default()
    };
    let content = Content::Bill(bill.clone());
    let look = Look {
        quiet: false,
        middle: Middle::SwissCross,
        ..Look::default()
    };
    let code = content.code().unwrap();
    // 46 mm wide, whatever stands in it.
    let look = Look {
        module: Some(
            0.33 * 46.0
                / code
                    .size(&Look {
                        module: Some(0.33),
                        ..look.clone()
                    })
                    .unwrap()
                    .0,
        ),
        ..look
    };
    assert!((code.size(&look).unwrap().0 - 46.0).abs() < 1e-9);

    let with = |change: &dyn Fn(&mut Bill)| {
        let mut bill = bill.clone();
        change(&mut bill);
        wrong(Content::Bill(bill))
    };
    assert_eq!(
        with(&|b| b.reference = "000008207791225857421286695".into()),
        ("reference", Wrong::CheckDigit)
    );
    assert_eq!(with(&|b| b.reference.clear()), ("reference", Wrong::Length));
    assert_eq!(
        with(&|b| b.iban = "CH5800791123000889012".into()),
        ("reference", Wrong::Value)
    );
    assert_eq!(
        with(&|b| b.iban = "DE71110220330123456789".into()),
        ("iban", Wrong::Value)
    );
    assert_eq!(
        with(&|b| b.currency = "USD".into()),
        ("currency", Wrong::Value)
    );
    assert_eq!(
        with(&|b| b.currency = "EUR".into()),
        ("currency", Wrong::Value)
    );
    assert_eq!(
        with(&|b| b.creditor.town.clear()),
        ("creditor.town", Wrong::Length)
    );
    assert_eq!(
        with(&|b| b.debtor = Some(Party::default())),
        ("debtor.name", Wrong::Length)
    );
    assert_eq!(
        with(&|b| b.creditor.country = "Schweiz".into()),
        ("creditor.country", Wrong::Length)
    );
    assert_eq!(
        with(&|b| b.creditor.street = "Οδός".into()),
        ("creditor.street", Wrong::Letter)
    );
    assert_eq!(
        with(&|b| b.message = "λ".into()),
        ("message", Wrong::Letter)
    );
    assert_eq!(
        with(&|b| b.billing = "S1".into()),
        ("billing", Wrong::Value)
    );
}

/// The example of the EMV specification for merchant-presented codes.
#[test]
fn shops_show_what_is_to_be_paid() {
    let text = "00020101021229300012D156000000000510A93FO3230Q31280012D15600000001030812345678520441115802CN5914BEST TRANSPORT6007BEIJING64200002ZH0104最佳运输0202北京540523.7253031565502016233030412340603***0708A60086670902ME91320016A0112233449988770708123456786304A13A";
    let read = Content::read(text).unwrap();
    assert_eq!(said(&read), text);
    let Content::Merchant(fields) = read else {
        panic!();
    };
    assert_eq!(fields.get(54), Some("23.72"));
    let inside = Fields::read(fields.get(62).unwrap()).unwrap();
    assert_eq!(inside.get(3), Some("1234"));
    assert_eq!(inside.inside().unwrap(), fields.get(62).unwrap());
    let spoilt = text.replace("23.72", "13.72");
    assert_eq!(
        Content::read(&spoilt).unwrap_err(),
        Error::BadField {
            name: "merchant",
            wrong: Wrong::CheckDigit
        }
    );
    let twice = Fields(vec![(1, "12".into()), (1, "11".into())]);
    assert_eq!(wrong(Content::Merchant(twice)), ("merchant", Wrong::Twice));
}

#[test]
fn networks_are_named() {
    let wifi = |name: &str, password: &str| Wifi {
        name: name.into(),
        password: password.into(),
        ..Wifi::default()
    };
    // The examples of the wiki of ZXing.
    let read = |text: &str| match Content::read(text) {
        Ok(Content::Wifi(wifi)) => wifi,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        read("WIFI:T:WPA;S:mynetwork;P:mypass;;"),
        wifi("mynetwork", "mypass")
    );
    assert_eq!(
        read(r#"WIFI:S:\"foo\;bar\\baz\";;"#),
        Wifi {
            lock: Lock::Open,
            ..wifi(r#""foo;bar\baz""#, "")
        }
    );
    assert_eq!(read(r#"WIFI:S:"ABCD";;"#).name, "ABCD");
    assert_eq!(
        said(&Content::Wifi(wifi("Gäste, 2. Stock", r#"p;a:s\s"word"#))),
        r#"WIFI:T:WPA;S:Gäste\, 2. Stock;P:p\;a\:s\\s\"word;;"#
    );
    let hidden = Wifi {
        hidden: true,
        lock: Lock::Other("WPA2-EAP".into()),
        more: vec![("E".into(), "PWD".into()), ("I".into(), "me".into())],
        ..wifi("Office", "secret")
    };
    assert_eq!(
        said(&Content::Wifi(hidden.clone())),
        "WIFI:T:WPA2-EAP;S:Office;P:secret;H:true;E:PWD;I:me;;"
    );
    assert!(!format!("{hidden:?}").contains("secret"));
    assert_eq!(
        wrong(Content::Wifi(wifi("a", "short"))),
        ("password", Wrong::Length)
    );
    assert_eq!(
        wrong(Content::Wifi(wifi("", "long enough"))),
        ("name", Wrong::Length)
    );
}

#[test]
fn people_go_into_the_address_book() {
    let contact = Contact {
        first: "Anna; Maria".into(),
        last: "Müller, geb. Vogt".into(),
        company: "Muster\\Söhne".into(),
        title: "Einkauf".into(),
        phones: vec![
            ("CELL".into(), "+49 151 23456789".into()),
            (String::new(), "030 1234".into()),
        ],
        mails: vec!["anna@example.com".into()],
        sites: vec!["https://example.com/a;b,c".into()],
        street: "Hauptstr. 1".into(),
        town: "Berlin".into(),
        postcode: "10115".into(),
        country: "Germany".into(),
        note: "Two\nlines".into(),
        more: vec!["BDAY:1980-01-02".into()],
        ..Contact::default()
    };
    let text = said(&Content::Contact(contact.clone()));
    assert!(text.contains(
        "\r\nN:Müller\\, geb. Vogt;Anna\\; Maria;;;\r\nFN:Anna\\; Maria Müller\\, geb. Vogt\r\n"
    ));
    assert!(text.contains("\r\nTEL;TYPE=CELL:+49 151 23456789\r\nTEL:030 1234\r\n"));
    assert!(text.contains("\r\nADR:;;Hauptstr. 1;Berlin;;10115;Germany\r\nNOTE:Two\\nlines\r\n"));

    let read = |text: &str| match Content::read(text) {
        Ok(Content::Contact(contact)) => contact,
        other => panic!("{other:?}"),
    };
    // The example of RFC 6350, and what older telephones write.
    let simon = read(
        "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Simon Perreault\r\nN:Perreault;Simon;;;ing. jr,M.Sc.\r\nBDAY:--0203\r\nORG;TYPE=work:Viagenie\r\nADR;TYPE=work:;Suite D2-630;2875 Laurier;\r\n Quebec;QC;G1V 2M2;Canada\r\nTEL;VALUE=uri;TYPE=\"work,voice\";PREF=1:tel:+1-418-656-9254;ext=102\r\nEMAIL;TYPE=work:simon.perreault@example.com\r\nEND:VCARD\r\n",
    );
    assert_eq!(
        (
            simon.first.as_str(),
            simon.last.as_str(),
            simon.company.as_str()
        ),
        ("Simon", "Perreault", "Viagenie")
    );
    assert_eq!(
        (
            simon.street.as_str(),
            simon.town.as_str(),
            simon.postcode.as_str()
        ),
        ("2875 Laurier, Suite D2-630", "Quebec", "G1V 2M2")
    );
    assert_eq!(
        simon.phones,
        [("WORK".to_owned(), "+1-418-656-9254;ext=102".to_owned())]
    );
    assert_eq!(
        simon.more,
        ["N:Perreault;Simon;;;ing. jr,M.Sc.", "BDAY:--0203"]
    );
    let old = read(
        "BEGIN:VCARD\nVERSION:2.1\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:M=C3=BCller;An=\nna\nitem1.TEL;CELL;VOICE:0151\nEND:VCARD",
    );
    assert_eq!((old.last.as_str(), old.first.as_str()), ("Müller", "Anna"));
    assert_eq!(old.phones, [("CELL".to_owned(), "0151".to_owned())]);
    let short = read(
        "MECARD:N:Owen,Sean;ADR:76 9th Avenue, 4th Floor, New York, NY 10011;TEL:12125551212;EMAIL:sean@example.com;;",
    );
    assert_eq!(
        (short.last.as_str(), short.first.as_str()),
        ("Owen", "Sean")
    );
    assert_eq!(short.street, "76 9th Avenue, 4th Floor, New York, NY 10011");

    assert_eq!(
        wrong(Content::Contact(Contact::default())),
        ("last", Wrong::Length)
    );
    let mut broken = contact;
    broken.more = vec!["END:VCARD".into()];
    assert_eq!(wrong(Content::Contact(broken)), ("more", Wrong::Value));
}

#[test]
fn days_go_into_the_calendar() {
    let event = Event {
        title: "Inventur, Halle 2".into(),
        start: When::In(date(2026, 12, 30).at(8, 0, 0, 0), "Europe/Berlin".into()),
        end: Some(When::In(
            date(2026, 12, 30).at(17, 30, 0, 0),
            "Europe/Berlin".into(),
        )),
        place: "Berlin".into(),
        note: String::new(),
        more: vec!["RRULE:FREQ=YEARLY".into()],
    };
    assert_eq!(
        said(&Content::Event(event.clone())),
        "BEGIN:VEVENT\r\nSUMMARY:Inventur\\, Halle 2\r\nDTSTART;TZID=Europe/Berlin:20261230T080000\r\nDTEND;TZID=Europe/Berlin:20261230T173000\r\nLOCATION:Berlin\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT"
    );
    // An example of RFC 5545, 3.6.1.
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:19970901T130000Z-123403@example.com\r\nDTSTAMP:19970901T130000Z\r\nDTSTART;VALUE=DATE:19971102\r\nSUMMARY:Our Blissful Anniversary\r\nTRANSP:TRANSPARENT\r\nCLASS:CONFIDENTIAL\r\nEND:VEVENT\r\nEND:VCALENDAR";
    let Content::Event(read) = Content::read(text).unwrap() else {
        panic!();
    };
    assert_eq!(
        (read.title.as_str(), read.start, read.more.len()),
        ("Our Blissful Anniversary", When::Day(date(1997, 11, 2)), 4)
    );
    let Content::Event(read) = Content::read("BEGIN:VEVENT\nSUMMARY:Summer+Vacation!\nDTSTART:20180601T070000Z\nDTEND:20180831T070000Z\nEND:VEVENT").unwrap() else {
        panic!();
    };
    assert_eq!(
        read.start,
        When::Moment("2018-06-01T07:00:00Z".parse().unwrap())
    );
    let turned = Event {
        end: Some(When::In(
            date(2026, 12, 29).at(8, 0, 0, 0),
            "Europe/Berlin".into(),
        )),
        ..event
    };
    assert_eq!(wrong(Content::Event(turned)), ("end", Wrong::Date));
}

#[test]
fn numbers_places_and_messages() {
    // RFC 5870, 3966, 5724 and 6068.
    for (text, wanted) in [
        (
            "geo:13.4125,103.8667",
            Content::Place(Place {
                latitude: 13.4125,
                longitude: 103.8667,
                ..Place::default()
            }),
        ),
        (
            "geo:48.2010,16.3695,183;u=35",
            Content::Place(Place {
                latitude: 48.201,
                longitude: 16.3695,
                altitude: Some(183.0),
                more: ";u=35".into(),
            }),
        ),
        (
            "tel:+1-201-555-0123",
            Content::Phone("+1-201-555-0123".into()),
        ),
        (
            "sms:+15105550101?body=hello%20there",
            Content::Message {
                to: "+15105550101".into(),
                text: "hello there".into(),
            },
        ),
        (
            "SMSTO:+15105550101:hello: there",
            Content::Message {
                to: "+15105550101".into(),
                text: "hello: there".into(),
            },
        ),
        (
            "mailto:infobot@example.com?subject=current-issue&body=send%20current-issue%0D%0Asend%20index",
            Content::Mail {
                to: "infobot@example.com".into(),
                subject: "current-issue".into(),
                body: "send current-issue\nsend index".into(),
            },
        ),
        (
            "MATMSG:TO:a@example.com;SUB:Hi;BODY:You\\; there;;",
            Content::Mail {
                to: "a@example.com".into(),
                subject: "Hi".into(),
                body: "You; there".into(),
            },
        ),
    ] {
        assert_eq!(Content::read(text).unwrap(), wanted);
        let made = said(&wanted);
        if text.starts_with(['t', 's', 'm']) {
            assert_eq!(made, text);
        }
    }
    assert_eq!(wrong(Content::Phone("call me".into())).0, "phone");
    assert_eq!(
        wrong(Content::Place(Place {
            latitude: 91.0,
            ..Place::default()
        }))
        .0,
        "latitude"
    );
    for other in [
        "https://example.com",
        "4006381333931",
        "",
        "WIFI",
        "BCD\n003",
        "SPC\n0300",
    ] {
        assert_eq!(
            Content::read(other).unwrap_err(),
            Error::NoContent,
            "{other}"
        );
    }
}

#[test]
fn goods_of_industry_say_what_they_are() {
    let goods = Content::Goods(vec![
        ("P".into(), "4711-A".into()),
        ("Q".into(), "2500".into()),
        ("1T".into(), "L 26/12".into()),
    ]);
    assert_eq!(
        said(&goods),
        "[)>\u{1E}06\u{1D}P4711-A\u{1D}Q2500\u{1D}1TL 26/12\u{1E}\u{4}"
    );
    assert_eq!(goods.code().unwrap().kind(), Kind::DataMatrix);
    // Without the first separator, as large distributors write it.
    assert_eq!(
        Content::read("[)>06\u{1D}P4711-A\u{1D}Q2500\u{1D}1TL 26/12\u{1E}\u{4}").unwrap(),
        goods
    );
    assert_eq!(barcode::in_store("2012345015508", "20IIIIIVVVVV."), None);
    let check = barcode::check_digit("201234501550").unwrap();
    assert_eq!(
        barcode::in_store(&format!("201234501550{check}"), "20IIIIIVVVVV."),
        Some(("12345".into(), 1550))
    );
    assert_eq!(barcode::in_store("4006381333931", "20IIIIIVVVVV."), None);
}

/// Nothing that comes from outside breaks it, and what is read can be written again or is refused with a name.
#[test]
fn spoilt_texts_are_read_or_refused() {
    let whole = [
        "BCD\n002\n1\nSCT\nBHBLDEHHXXX\nFranz Mustermänn\nDE71110220330123456789\nEUR12.3\nGDDS\nRF18539007547034",
        "SPC\n0200\n1\nCH5204835012345671000\nS\nMuster\nP.O. box\n\n3001\nBern\nCH\n\n\n\n\n\n\n\n\nCHF\n\n\n\n\n\n\n\nNON\n\n\nEPD",
        "00020101021229300012D156000000000510A93FO3230Q5802CN5914BEST TRANSPORT6007BEIJING6304A13A",
        r"WIFI:T:WPA;S:my\;net;P:mypassword;H:true;;",
        "BEGIN:VCARD\nVERSION:2.1\nN;ENCODING=QUOTED-PRINTABLE:M=C3=BCller;An=\nna\nTEL;CELL:0151\nADR:a;b;c;d;e;f;g\nEND:VCARD",
        "BEGIN:VEVENT\nSUMMARY:S\\nV\nDTSTART:20180601T070000Z\nDTEND;TZID=Europe/Berlin:20180831T070000\nEND:VEVENT",
        "geo:48.2010,16.3695,183;u=35",
        "mailto:a@example.com?subject=%C3%BC&body=x",
        "[)>\u{1E}06\u{1D}P4711-A\u{1D}Q2500\u{1E}\u{4}",
        "MECARD:N:Owen,Sean;ADR:76 9th Avenue;TEL:12125551212;;",
    ];
    let mut state = 0x2545F4914F6CDD1D_u64;
    let mut dice = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let odd: Vec<char> = "\n\r\\;:,=%?&\"\u{1D}\u{1E}\u{0}ü最9A-.+".chars().collect();
    let (mut read, mut refused) = (0, 0);
    for n in 0..30_000 {
        let mut letters: Vec<char> = whole[n % whole.len()].chars().collect();
        for _ in 0..1 + dice(3) {
            let at = dice(letters.len().max(1));
            match dice(if letters.is_empty() { 0 } else { 4 }.max(1)) {
                0 if letters.is_empty() => {}
                0 => letters[at] = odd[dice(odd.len())],
                1 => letters.insert(at, odd[dice(odd.len())]),
                2 => drop(letters.remove(at)),
                _ => letters.truncate(at.max(1)),
            }
        }
        let text: String = letters.into_iter().collect();
        match Content::read(&text) {
            Ok(content) => {
                read += 1;
                // What can be written says the same.
                if let Ok(text) = content.text() {
                    assert_eq!(Content::read(&text).as_ref(), Ok(&content), "{text:?}");
                }
            }
            Err(error) => {
                refused += 1;
                assert!(["bad_field", "no_content", "too_long"].contains(&error.code()));
            }
        }
    }
    assert!(read > 3000 && refused > 3000, "{read} {refused}");
    assert_eq!(
        Content::read(&"BEGIN:VCARD\n".repeat(1_000_000)).unwrap_err(),
        Error::TooLong
    );
}
