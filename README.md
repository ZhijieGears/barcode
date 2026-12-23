# barcode

Barcodes and labels for programs written in Rust:

- **Draws barcodes** as SVG and PNG, 32 sorts (symbologies): those of shops, boxes and pallets, QR codes of every kind, Data Matrix, Aztec, PDF417, and those of the mail. Their check digits are reckoned; a wrong one is an error.
- **Finds barcodes in photographs** (feature `scan`), 25 of these sorts, in any direction.
- **Prints labels and receipts** (feature `label`): text in any language, barcodes, lines, pictures, for printers that know ZPL, TSPL, EPL or ESC/POS; the preview is what is printed, dot by dot. Says how a printer is by what it answers.
- **Reads what GS1 barcodes hold**, and writes them: product, batch, expiry, quantity, weight, in every form a scanner or a phone gives them; and the number in an RFID tag.
- **Makes and reads what QR codes say** to phones and banks: payments in euros, Swiss bills, what shops show to be paid, wireless networks, people, days, places.

Everything is a plain function: no file is opened, no network, clock or random source is used. The same input gives the same bytes. There is no `unsafe` code in this crate.

What it does **not** do: send anything to a printer, or ask it; show what somebody else's ZPL looks like (the crate `labelize` does); MaxiCode, Han Xin, DotCode, the GS1 composite beside a barcode, and sorts that are no longer used.

```toml
[dependencies]
barcode = { git = "https://github.com/ZhijieGears/barcode", tag = "v0.2.1", features = ["label", "scan"] }
jiff = "1.1" # for the days in GS1 barcodes and calendars
```

Lengths are millimetres as `f64`, the size of letters is in points, places in a text are counted from 0, money is in hundredths. All types are `Clone` and `Debug`; all options have `Default`.

## Draw a barcode

```rust
use barcode::{Code, Error, Kind, Look};

let code = Code::new(Kind::Ean13, "400638133393")?; // the check digit may be left out
assert_eq!(code.text(), "4006381333931");
let svg: String = code.svg(&Look::default())?;      // for pages and PDF
let png: Vec<u8> = code.png(&Look::default(), 300)?; // for Word and Excel, 300 dots an inch
let (width, height) = code.size(&Look::default())?; // millimetres, the space around it too
# assert!(svg.starts_with("<svg") && png.starts_with(b"\x89PNG") && width > 30.0 && height > 20.0);

let wrong = Code::new(Kind::Ean13, "4006381333930");
assert_eq!(wrong.unwrap_err(), Error::BadCheckDigit('1'));
# Ok::<(), Error>(())
```

| `Kind` | Takes | For |
| --- | --- | --- |
| `Qr` | Any text, up to 2331 bytes or 5596 digits; 2953 or 7089 at `Level::Low` | Phones |
| `DataMatrix` | Any text, up to 1555 letters or 3116 digits | Small parts: the smallest |
| `Code128` | ASCII, up to 200 letters | Whatever stays in the company: places in a warehouse, orders |
| `Ean13`, `Ean8`, `UpcA`, `UpcE` | 12, 7, 11, 6 or 7 digits, and the check digit; two or five more behind a plus, `9771234567003+05` | Goods in shops; UPC in North America. `book(number)?` makes the 13 digits of an ISBN, ISSN or ISMN |
| `Gs1Qr`, `Gs1DataMatrix` | Elements of GS1, `(01)04006381333931(10)AB-12` | Goods in shops from 2027 on; medicines |
| `Gs1_128` | The same, up to 48 letters with their numbers and one between elements of open length: more goes into a second barcode | Boxes and pallets between companies |
| `Itf14` | 13 digits, and the check digit | Boxes of goods, on cardboard |
| `DataBar`, `DataBarStacked`, `DataBarStackedOmni`, `DataBarLimited` | The same; Limited only what begins with 0 or 1 | Small and fresh goods; the stacked ones on single fruit, the others at a till |
| `DataBarExpanded`, `DataBarExpandedStacked` | Elements of GS1, up to 74 digits or 41 letters | Fresh food with its weight and day |
| `MicroQr`, `Rmqr` | Up to 30 digits or 13 bytes, 35 or 15 at `Level::Low`; up to 361 or 150 | Tiny parts; edges and tubes |
| `Aztec` | Any text, up to 1914 bytes | Tickets: needs no space around it |
| `Pdf417` | Any text, up to 1108 bytes | Papers of freight, identity cards |
| `Itf`, `Code39`, `Code93`, `Codabar` | Digits, an even number; digits, capital letters, `-. $/+%`; ASCII; digits and `-$:/.+` between two of A to D | What asks for them |
| `Msi`, `Pharmacode` | Digits; a number from 3 to 131070 | Shelves; which leaflet belongs to a medicine |
| `UspsImb`, `RoyalMail`, `Kix`, `JapanPost`, `AustraliaPost` | What each mail wants, see their descriptions | Letters |

Where a sort leaves a choice, `Code::with(kind, text, &Make { level, rows, columns })`: `level` is how much of it may be lost, `Low`, `Medium` (15 %, without it), `High`, `Highest`; `rows` and `columns` fix the size, so that all labels look the same, or make a Data Matrix longer than high. `Code::of_bytes` takes bytes that are no text; `Code::joined(text, 3, &make)` makes several QR codes that hold a text together.

`Look`, how it is drawn:

| Field | Without | |
| --- | --- | --- |
| `module: Option<f64>` | `None` | How wide the thinnest bar or the smallest square, a module, is. `None`: 0.33 for bars, 0.4 for Data Matrix, 0.5 for the others and for mail. 0.25 is the least that a usual printer and a usual scanner get right. In dots it becomes a whole number of them, so that all are equal: at 203 dots an inch 0.33 is 3 dots, 0.375 mm |
| `height: Option<f64>` | `None` | How high the bars are. `None`: as GS1 has it for goods, else 50 modules or 15 % of the width. Squares know their height |
| `words: bool` | `true` | Writes below what it says |
| `quiet: bool` | `true` | Leaves the empty space around it, the quiet zone, without which scanners do not find it |
| `title: String` | empty | Written above it, `ISBN 978-3-16-148410-0`; ASCII |
| `dark: [u8; 3]`, `light: Option<[u8; 3]>` | black, white | Red, green, blue; `None` is transparent. Colours that scanners cannot tell apart are `bad_colours`: they see red as white |
| `middle: Middle` | `Nothing` | `Picture(png)` in the middle of a QR code, or `SwissCross`; see below |

`Code` can be kept and drawn as often as you like; `kind()` and `text()` say what it is; `size(&look)?` is exact for `svg`.

**So wide and no wider.** An SVG can have any width: `code.fit_svg(&look, 46.0)?` gives the `Look` with the module that makes it exactly 46 mm, the quiet zone and digits beside it included. Dots only have steps, a whole number of them for each module: `code.fit(&look, 46.0, 203)?` gives the largest that fits, and `size` is exact there, too. An EAN-13 in 40 mm becomes 35.03 at 203 dots an inch; a Swiss code, which has to be 46 mm, 45.72 at 600. Where the width is prescribed print the SVG, or as many dots an inch as the printer has.

**A picture in the middle** covers part of the code, which has to be repaired by the reader. It gets half of what `level` can repair, so that dirt is still forgiven, and is so wide, in percent of the code without its quiet zone:

| Letters in the code | `Low` | `Medium` | `High` | `Highest` |
| --- | --- | --- | --- | --- |
| 20 | `no_room` | 8 | 8 | 14 |
| 45 | 7 | 12 | 18 | 29 |
| 100 | 5 | 15 | 24 | 28 |
| 200 | 15 | 21 | 25 | 18 |
| 400 | 14 | 18 | 22 | 26 |

So take `Highest`, and for a short text a larger code as well: with `Make { level: Level::Highest, rows: Some(41), ..Make::default() }` 20 letters have the 29, too.

## Find barcodes in a picture

```rust
use barcode::{Code, Kind, Look, Search, scan};

let picture = Code::new(Kind::Qr, "HU 4711")?.png(&Look::default(), 300)?;
let found = scan(&picture, &Search::default())?; // PNG or JPEG
assert_eq!((found[0].kind, found[0].text.as_str()), (Kind::Qr, "HU 4711"));

// Quicker: only what is expected, and one at most: any one, not the leftmost.
let goods = Search { kinds: vec![Kind::Ean13, Kind::UpcA], first: true };
assert!(scan(&picture, &goods)?.is_empty());
# Ok::<(), barcode::Error>(())
```

It returns `Vec<Found>`, each code once, in no order to go by; nothing found is an empty list:

| Field of `Found` | |
| --- | --- |
| `kind: Kind` | |
| `text: String` | What it says; the digits beside goods behind a plus. For `Gs1::read` and `product` take `scanned()`: the same with its sort in front, as a scanner sends it |
| `bytes: Vec<u8>` | The same as it was written, for what is no text |
| `spot: Spot` | About where: `x`, `y`, `width`, `height`, each `u32`, in dots; without the quiet zone and the digits below |
| `joined: Option<Joined>` | Of one of several QR codes that belong together: its `number: usize` from 0, their `count: usize`, and `check: u8`, the same in all. `join(&found)` is the whole text, `None` while one is missing; `missing(&found)` says which, `[0, 2]` |

`scan_dots(&dots, width, &search)` takes the grey dots of a camera, a byte each.

- Found is every sort of the table but `Msi`, `Pharmacode` and those of the mail. An EAN-13 with a 0 in front is a UPC-A and comes as one, with 12 digits; `product` makes both the same. `DataBarStackedOmni` comes as `DataBarStacked`. An ITF of fewer than 6 digits is not looked for: its few bars are seen where nothing is.
- Bars are found in any direction; what they say has been read alike on several lines. Squares may be light on dark.
- Of 780 photographs that the project ZXing tests itself with, 681 were read right; zxing-cpp 3.2 reads 680, 17 of them of sorts that are not looked for here. In 46 pictures without any code neither saw one. In 480 pictures made here, each code turned by any angle, in uneven light, half of them noisy and with spots, 459 were read, and nothing was read wrong. What was missed is mostly `Rmqr`, which is not found about one time in four when it lies askew and small.

## What GS1 barcodes hold

```rust
use barcode::{Code, Error, Gs1, Kind, check_digit, product, title};
use jiff::civil::date;

// As a scanner gives it: elements of open length end with the control character 29.
let read = Gs1::read("01040063813339311727123110AB-12\u{1D}37144")?;
let today = date(2026, 12, 22);
assert_eq!(read.gtin(), Some("04006381333931"));             // the product
assert_eq!(read.batch(), Some("AB-12"));
assert_eq!(read.expiry(today), Some(date(2027, 12, 31)));    // two digits of the year: `today` tells the century
assert_eq!(read.count(), Some(144));
// As people read it, and as a link: `read` takes these too.
assert_eq!(read.brackets(), "(01)04006381333931(17)271231(10)AB-12(37)144");
assert_eq!(read.link("https://id.gs1.org").as_deref(), Some("https://id.gs1.org/01/04006381333931/10/AB-12?17=271231&37=144"));

// Put together, checked, and drawn. Those of open length last make the shortest barcode.
let made = Gs1::new([("01", "04006381333931"), ("3103", "001250"), ("10", "AB-12")])?;
assert_eq!(made.decimal("310").as_deref(), Some("1.250"));   // net weight in kilograms
let code = Code::of_gs1(Kind::Gs1DataMatrix, &made)?;        // the same as Code::new with the brackets as text
# assert_eq!(code.text(), made.brackets());

// Whatever was scanned, which product is it? Always 14 digits.
assert_eq!(product("4006381333931")?, "04006381333931");
assert_eq!(product("]d20104006381333931")?, "04006381333931");
assert_eq!(product("4006381333930"), Err(Error::BadCheckDigit('1'))); // typed wrong
assert_eq!(check_digit("400638133393"), Some('1'));          // of any of these numbers: for an SSCC of 17 digits, too
assert_eq!(title("17"), Some("USE BY or EXPIRY"));
# Ok::<(), barcode::Error>(())
```

`Gs1::read` takes the raw text of a scanner, brackets, and http links, also those with a path of the shop in front and other questions behind. What is no GS1 barcode at all is an error, mostly `unknown_ai`.

**Set your scanners to send symbology identifiers**: three signs in front that say which sort it was, `]C1`, `]d2`, `]Q3`, `]E0`. Without them digits alone may be two things: `4006381333930` is the number of a German pen with a wrong last digit, or element 400, an order's number. `Gs1::read` and `product` decide it so:

| Digits alone | Are |
| --- | --- |
| 12, 13, 14, also with two or five more behind a plus | The number of a product; `bad_check_digit` if the last is wrong, whatever elements they could be |
| 8 | The same, EAN-8 or, with 0 in front, UPC-E; but a day such as `17271231` is the element. `product` takes it as a number if its check digit is right, else it is `no_product` |
| 11 | A UPC-A without its check digit: `bad_length` |
| Any other number of digits | Elements |
| Behind `]C1`, `]e0`, `]d2`, `]Q3`, or with brackets or the character 29 | Elements, never the number alone |

Of a `Gs1`:

| | Gives |
| --- | --- |
| `parts() -> &[Part]` | All elements in order: `Part { ai: String, value: String }` |
| `get(ai) -> Option<&str>` | What one says, by its number |
| `gtin()`, `sscc()`, `batch()`, `serial()` | `Option<&str>` of 01, 00, 10, 21 |
| `count() -> Option<u64>` | 30, or 37 |
| `price() -> Option<(String, Option<String>)>` | 392 or 393: a decimal, and the currency by its number, `978` for EUR, if it is said |
| `expiry(today)`, `best_before(today)`, `date(ai, today)` | `Option<jiff::civil::Date>` of 17; of 15, which most food has instead; of any: 11 made, 12 due, 13 packed, 16 sell by. Day 00 is the last of the month |
| `decimal(three digits) -> Option<String>` | A decimal in text: weights and lengths (`310` net kilograms, `320` net pounds, `311` metres), amounts to be paid (`390`, `391`). `get` wants all four digits, `3103` |
| `brackets()`, `raw()`, `link(site)` | The three forms. To read `raw()` again put `]C1` in front. `link` is `None` if no element can lead one |

All numbers of the GS1 General Specifications of January 2026 are known. Each is checked by itself: letters, length, check digit, date, time. **Check digits within elements are not reckoned**: `(01)400638133393` is an error, so put `check_digit` behind it before. Not checked: whether elements go together (a batch without a product), and what other lists hold (countries, currencies, sorts of packages, coupons). An element said twice alike is there once.

Goods that a shop weighs and numbers itself follow no common rule: `in_store("2012345015500", "20IIIIIVVVVV.")` takes its own pattern, `I` for the item, `V` for the price or the weight, and gives both, or `None`.

### RFID

```rust
use barcode::{Epc, Gs1};

let gs1 = Gs1::read("(01)09506000134352(21)123456789")?;
let epc = Epc::new(&gs1, Some(11), 3)?;             // 11 digits of it are the company's; 3: on what the tag is
assert_eq!(epc.hex(), "3066C4409047E140075BCD15");  // for `Print::tag`, or any other writer
let read = Epc::read("3066C4409047E140075BCD15")?;  // as a reader gives it
assert_eq!(read.gs1(), &gs1);
assert_eq!(read.uri().as_deref(), Some("urn:epc:id:sgtin:95060001343.05.123456789"));
# Ok::<(), barcode::Error>(())
```

These are the numbers of GS1's Tag Data Standard 2.3 for products with a serial number, `00`, `414` with or without `254`, `8003` and `8004`: in 96 bits where the serial number is digits that fit, else in more. How many digits are the company's is in its contract with GS1; with `None` it is written in the forms of 2022, which do without and which few readers know yet. A tag that holds other elements beside the number is `bad_tag`.

## What QR codes say to phones and banks

```rust
use barcode::{Content, Look, Payment, Wifi};

let content = Content::Payment(Payment {
    name: "Franz Mustermänn".into(),
    iban: "DE71 1102 2033 0123 4567 89".into(),
    cents: Some(1230),
    reference: "RF18539007547034".into(),
    ..Payment::default()
});
let svg = content.code()?.svg(&Look::default())?; // checked, and as its standard wants it
# assert!(svg.starts_with("<svg"));

let text = Content::Wifi(Wifi { name: "Guests".into(), password: "long enough".into(), ..Wifi::default() }).text()?;
assert_eq!(text, "WIFI:T:WPA;S:Guests;P:long enough;;");
assert!(matches!(Content::read(&text)?, Content::Wifi(wifi) if wifi.name == "Guests"));
# Ok::<(), barcode::Error>(())
```

`content.text()?` is what stands in the code, `content.code()?` the code, `Content::read(text)?` the way back. What is none of these, an address in the web for one, is `no_content`; a field that cannot be so is `bad_field` with its name.

| `Content` | By | |
| --- | --- | --- |
| `Payment` | EPC069-12, version 3.1 | A transfer in euros for banking apps ("GiroCode") |
| `Bill` | Swiss Implementation Guidelines QR-bill 2.4 | What every Swiss bill has. Draw it with `middle: Middle::SwissCross`, `quiet: false`, and `fit_svg` or `fit` to 46 mm. The words beside the code are yours to print |
| `Merchant(Fields(Vec<(u8, String)>))` | EMV, merchant-presented | What shops show to be paid in much of Asia and in Brazil (Pix, PromptPay, PayNow, ...). Lengths and the check are reckoned; what each field holds is said by the scheme. `Fields::inside` and `Fields::read` are for fields in fields |
| `Wifi` | What phones read | Its password is not shown by `{:?}` |
| `Contact` | vCard 3.0 | Reads 2.1 to 4.0 and MECARD, too |
| `Event` | iCalendar, RFC 5545 | One event |
| `Place`, `Phone(String)`, `Message { .. }`, `Mail { .. }` | RFC 5870, 3966, 5724, 6068 | |
| `Goods(Vec<(String, String)>)` | ISO/IEC 15434, format 06 | What suppliers of industry write on reels and boxes, `("1P", "4711-A")`; its code is a Data Matrix |

These are all their fields. What is empty or `None` is left out; what has to be there is marked with *, and more letters than said are an error.

```rust
use barcode::{Bill, Contact, Content, Event, Lock, Party, Payment, Place, When, Wifi};
use jiff::civil::date;

let payment = Payment {
    name: "Franz Mustermänn".into(),           // * who gets it, 70 letters
    iban: "DE71110220330123456789".into(),     // *
    bic: String::new(),                        // the bank, outside the European Economic Area
    cents: Some(1230),                         // Option<u64>; None: the one who pays says it
    purpose: "GDDS".into(),                    // four letters of ISO 20022
    reference: String::new(),                  // what programs read, 35 letters: this
    text: "Invoice 4711".into(),               // or this, 140 letters; both go to the one who is paid
    note: "Thank you".into(),                  // shown to the one who pays, 70 letters
};
let party = Party {
    name: "Muster AG".into(),                  // * 70
    street: "Musterstrasse".into(),            // 70
    house: "123".into(),                       // 16
    postcode: "8000".into(),                   // * 16
    town: "Seldwyla".into(),                   // * 35
    country: "CH".into(),                      // * two capital letters
};
let bill = Bill {
    iban: "CH6431961000004421557".into(),      // * CH or LI
    creditor: party.clone(),                   // * who gets it
    cents: Some(5000),                         // Option<u64>; None: the one who pays says it
    currency: "CHF".into(),                    // * or EUR
    debtor: Some(party),                       // Option<Party>, who pays
    reference: "000008207791225857421286694".into(), // * for a QR-IBAN, the last digit may be left out; else RF.. or empty
    message: "Order 4711".into(),              // 140 letters together with `billing`
    billing: String::new(),                    // for programs, begins with //
    others: vec![],                            // Vec<String>, other ways to pay: two of 100 letters
};
let wifi = Wifi {
    name: "Guests".into(),                     // * 32 bytes
    password: "long enough".into(),            // 8 to 63
    lock: Lock::Wpa,                           // Wep, Open, Other(String)
    hidden: false,
    more: vec![],                              // Vec<(String, String)>
};
let contact = Contact {
    first: "Anna".into(),                      // * one of `first`, `last`, `company`
    last: "Muster".into(),
    company: String::new(),
    title: "Buyer".into(),
    phones: vec![("CELL".into(), "+41 44 000 00 00".into())], // CELL, WORK, HOME, FAX or empty; the number
    mails: vec![],                             // Vec<String>
    sites: vec![],                             // Vec<String>
    street: String::new(),                     // with the house
    town: String::new(),
    region: String::new(),
    postcode: String::new(),
    country: String::new(),                    // by its name
    note: String::new(),
    more: vec![],                              // Vec<String>, other lines of a vCard
};
let event = Event {                            // has no `Default`, since `start` has none
    title: "Stocktaking".into(),               // *
    start: When::In(date(2027, 1, 4).at(8, 0, 0, 0), "Europe/Berlin".into()), // * or
    end: None,                                 // Day(Date), Local(DateTime), Moment(Timestamp); a last Day is the day after
    place: "Hall 2".into(),
    note: String::new(),
    more: vec![],                              // Vec<String>, other lines of an event
};
let place = Place { latitude: 52.52, longitude: 13.405, altitude: None, more: String::new() }; // f64, metres; `?q=..` as it is
let message = Content::Message { to: "+41440000000".into(), text: "HU 4711".into() };  // to *
let mail = Content::Mail { to: "stock@example.com".into(), subject: "HU 4711".into(), body: String::new() }; // to *
for content in [
    Content::Payment(payment), Content::Bill(bill), Content::Wifi(wifi), Content::Contact(contact),
    Content::Event(event), Content::Place(place), message, mail,
] {
    content.code()?;
}
# Ok::<(), barcode::Error>(())
```

Lines and fields that are read and have no place here are kept in `more`. All text is checked, not whether it is true: the account is well-formed, whether it exists the bank knows. `bic` and `purpose` are not looked up.

## Labels and receipts

```rust
use barcode::{Align, Code, Error, Fonts, Kind, Label, Look, Print, Text};

// Once, when the program starts: typefaces (TTF, OTF, TTC, OTC), and which families to use in what order.
# let read = |name: &str| std::fs::read(format!("tests/files/{name}")).unwrap();
let fonts = Fonts::new([read("latin.ttf"), read("han.otf")], &["Noto Sans", "Noto Sans CJK SC"])?;

let mut label = Label::new(100.0, 60.0, 203)?; // width, height, dots an inch of the printer
label.bar(0.0, 0.0, 100.0, 9.0)?;              // x, y, width, height: black
label.text(&fonts, "FRAGILE 易碎", &Text { x: 3.0, y: 1.0, size: 16.0, bold: true, white: true, ..Text::default() })?;
let to = label.text(&fonts, "收货人 王小明\nHauptstraße 1, 10115 Berlin", &Text {
    x: 3.0, y: 12.0, width: Some(60.0), lines: 4, size: 14.0, least: Some(7.0), ..Text::default()
})?;                                           // Written { area: Area { x, y, width, height }, .. }
let below = to.area.y + to.area.height + 2.0;
label.code(&Code::new(Kind::Code128, "HU 4711")?, &Look::default(), 3.0, below, 0)?; // x, y, quarters to the right
label.code(&Code::new(Kind::Qr, "HU 4711")?, &Look { module: Some(0.75), ..Look::default() }, 70.0, 12.0, 0)?;
label.frame(68.0, 10.0, 31.0, 31.0, 0.3)?;     // x, y, width, height, how thick
# let logo = read("stamp.png");
label.picture(&logo, 85.0, 45.0, 12.0, 12.0, false)?; // PNG or JPEG; x, y, width, height at most

let shown: Vec<u8> = label.png();              // exactly what is printed
let printed: Vec<u8> = label.zpl(&Print { copies: 2, ..Print::default() })?; // send it to the printer as it is
# assert!(shown.starts_with(b"\x89PNG") && printed.starts_with(b"^XA"));
# let _ = Align::Center;
# Ok::<(), Error>(())
```

Places are those of the upper left corner, also of what is turned. Each call draws at once and returns the place it took, `Area { x, y, width, height }`; `text` returns `Written`, in which `area` has the whole `width` it was given. What would stand partly outside the label is an error, and nothing of it is drawn; edges are rounded to dots, and one dot too far is forgiven. What stands over something else is not noticed. A `Label` can be cloned: draw what is the same on all once.

- `label.measure(&fonts, words, &text)?` is the `Written` a text would give, not drawn: to put it in the middle of something, or to see before whether it is cut.
- To put a barcode in the middle: `let look = code.fit(&look, 60.0, 203)?; let x = (100.0 - code.size(&look)?.0) / 2.0;`
- `label.size()` is `(width, height)` in millimetres, in whole dots: 71.95 for 72.

| Printer | Call |
| --- | --- |
| Label printers: Zebra, and most others in one of their modes | `zpl(&print)?` |
| TSC and many made in China | `tspl(&print)?` |
| Older small ones of Eltron and Zebra | `epl(&print)?` |
| Receipt printers | `escpos(&receipt)?` |

All send the whole label as pictures of dots, not text and barcodes for the printer to draw. So any language works on any printer, whatever typefaces and version it has, and the preview is right by itself. White bands are left out. A full label of 100 × 150 mm at 203 dots an inch is some 40 KB as `zpl`, which is packed, and 110 to 120 KB as the others, which are not: nothing on USB or a network, many seconds on a serial line.

`Print`, for label printers. What is not set stays as the printer has it; what is set mostly stays so for the labels that follow:

| Field | Without | |
| --- | --- | --- |
| `copies: u32` | 1 | |
| `paper` | `Paper::AsSet` | `Gap(mm)` between the labels, 2 or 3 mostly; `Mark(mm)` for paper with a black mark; `Endless` |
| `dark: Option<u8>` | `None` | Percent of what the printer can; 40 to 60 mostly. Too dark, and thin bars run together |
| `speed: Option<u8>` | `None` | Inches a second, 1 to 14 |
| `after` | `After::AsSet` | `Tear`, `Peel`, `Cut`, if the printer can |
| `turned: bool` | `false` | By half |
| `tag: Option<Epc>` | `None` | Written into the RFID tag in the label. ZPL only, and only for printers with RFID; all copies get the same |

What a language cannot say is an error, not left out: `cannot` with `tag`, and in EPL `speed` and `after`.

`Receipt { cut: bool, drawer: u8, beeps: u8 }`: feeds and cuts but for a thin bridge (a partial cut); opens the drawer for cash, 1 the first, which most have alone, 2 the second, 0 none; beeps so many times, up to 9, for kitchens. Make the label as wide as the printer prints: 72 mm on paper of 80, 48 mm on paper of 58, at 203 dots. Give it more height than it needs, and call `label.trim(below)?` before: it ends so many millimetres below the last black dot; leave 3 or more below a QR code.

How a printer is, before or after: send the question on the same connection, and read the answer.

```rust
use barcode::State;

// `State::ASK_ZPL`, `ASK_TSPL` or `ASK_ESCPOS` was sent, and this came back.
let state = State::of_tspl(&[0x04])?;
assert!(state.no_paper && !state.is_ready());
# Ok::<(), barcode::Error>(())
```

It has `no_paper`, `little_paper`, `no_ribbon`, `open`, `paused`, `stuck`, `heat`, `busy`, `waiting` (until a label is taken off), `fault`, and `left`, how many labels are still to come (ZPL). `of_zpl` wants all three lines, some 80 bytes, `of_escpos` four bytes. A printer that says nothing is off, or does not know the question.

`Text` in full:

| Field | Without | |
| --- | --- | --- |
| `x`, `y` | 0 | |
| `width: Option<f64>` | `None` | How wide a line may be, and in what `align` works. `None`: only the text itself breaks lines |
| `lines: usize` | 1 | Lines at most; `usize::MAX` for as many as it takes, as on a receipt |
| `size: f64` | 10 | Points |
| `least: Option<f64>` | `None` | A text too long for `width` and `lines` is made smaller, down to this. `None`: it stays as large as it is |
| `cut: bool` | `false` | What does not fit even so ends with `…`; `false`: it is `too_long` |
| `instead: Option<char>` | `None` | Stands for a letter no typeface has. `□` is always there; any other has to be in a typeface. `None`: it is `no_glyph` |
| `bold` | `false` | Typefaces without bold letters are made thicker |
| `align` | `Left` | `Left`, `Center`, `Right` |
| `family: String` | empty | One of the families of `Fonts` instead of the first |
| `white` | `false` | White letters, on a bar that is there already |
| `turn: i32` | 0 | Quarters to the right; -1 is one to the left |

- Nothing is left out silently. `Written` has `area: Area`; `size: f64`, how large the letters became; `rest: String`, what was cut off; `missing: Vec<char>`, the letters something stands for. The last two are empty if all is there: look at them when an address is printed.
- A word is broken only if it is wider than a line even at `least`; Chinese and Japanese break between any two characters.
- Chinese, Japanese and Korean have different forms of the same character: name the family you want (`Noto Sans CJK SC`), since a TTC holds all of them. `&[]` takes all families in the order of the files, and `fonts.families()` says which there are.
- Two columns, as on a receipt: write twice at the same `y`, once with `Align::Right`, and go on below the higher of both. Lines of the same `size` stand on one line, whatever typefaces their letters come from.
- Below 6 points letters break at 203 dots an inch: print them at 300.
- The last value of `picture`: `true` makes greys of more or fewer dots, for photographs; `false` makes what is darker than the middle black, for logos.

## Errors

`Error::code()` never changes once published; `to_string()` adds what it holds. The variants are called as the codes are: `bad_length` is `Error::BadLength`. A `match` may name them all: a new one comes only with a new version 0.x.

| Code | Holds | When | What to do |
| --- | --- | --- | --- |
| `empty` | | Nothing to write or read | Ask for it |
| `bad_letter` | `(usize)` | This sort of barcode cannot have the letter at this place | Show the place, or take `Qr` |
| `bad_length` | | Another number of digits is needed; a UPC-A without its check digit | Show it |
| `bad_check_digit` | `(char)` | The check digit should be this one | Typed wrong: ask again. If it was scanned: see "Digits alone" above |
| `too_long` | | Too long for this sort, text that does not fit its place even at `least` (with `cut` not even one letter), or `fit` with too little room | Shorten it, give more room, or `cut` |
| `not_gs1`, `not_bytes` | | `of_gs1` or `of_bytes` for a sort that holds none | Take another sort |
| `unknown_ai` | `(String)` | No element of GS1 has this number: mostly it is no GS1 barcode at all | Treat it as plain text |
| `bad_part` | `{ ai: String, wrong: Wrong }` | An element of GS1 that cannot be so, or is missing for a tag | Show both; `title(ai)` says what it is |
| `bad_field` | `{ name: &str, wrong: Wrong }` | A field of a `Content` that cannot be so, by its name above; of a `Party` `creditor.town` | Show it at that field |
| `no_content` | | `Content::read` of anything else | Treat it as plain text |
| `no_product` | | `product` of what is no GS1 barcode or names none; a link without a GS1 number in it; `Epc::new` without anything that has a number | Say so |
| `bad_tag` | | `Epc::read` of another sort of number, or a spoilt one | Leave the tag aside |
| `bad_size` | | A size, `dpi`, or number of rows, lines or copies that is nought, less, no number, beyond reason, or that this sort does not have; modules below one dot | Fix the call |
| `bad_colours` | | Scanners cannot tell them apart | Darker, or lighter |
| `no_room` | | No room in the middle: no QR code, one too small, or a `level` too low | `Level::Highest` |
| `outside` | | It would stand partly outside the label | Fix the layout, or take a smaller `module` |
| `cannot` | `(&str)` | This printer language has no word for `tag`, `speed` or `after` | Leave it out, or set it at the printer |
| `bad_answer` | | No printer answers so; or not all of it has come | Read on, or ask again |
| `bad_picture` | | Neither PNG nor JPEG, broken, or above 50 million dots | Ask for another |
| `bad_font` | `(usize)` | The typeface at this place is none; 0 also if there is none at all | Fix the file |
| `no_family` | `(String)` | None of the typefaces is of this family | `Fonts::new(files, &[])?.families()` says the names |
| `no_glyph` | `(char)` | No typeface has this letter | Add one that has, or set `instead` |

`Wrong`, each with `code()`: `Length`, `Letter`, `CheckDigit`, `Date`, `Value` (something it cannot say), `Twice` (there twice, with different values; or two of which only one may be).

## Limits

These are fixed, since they come from the barcodes and the printers themselves; beyond them there is an error.

| | At most |
| --- | --- |
| Text in a barcode | What the table of `Kind` says |
| `module` and `height`; sides of a label | 1000 mm; 5000 mm |
| Dots an inch: `png` of a code, `Label::new` | 50 to 2400, 50 to 1200 |
| Dots of the `png` of a code; of a label | 250 million; 100 million |
| Dots of a picture read by `picture` or `scan` | 50 million |
| `Content::read` | 8000 bytes |
| Families in `Fonts` | 32 |

Measured on one core of a laptop (Intel i5-12450H), optimised build; from one run to the next they vary by a tenth, some by more:

| | Time |
| --- | --- |
| Making a code: Code 128, Data Matrix, QR of an address | 0.7 µs, 4.5 µs, 22 µs |
| PDF417, DataBar, Aztec | 5 µs, 14 to 28 µs, 65 µs |
| QR of 900 bytes | 0.15 ms |
| Drawing one: SVG, PNG at 300 dots an inch | 0.02 to 0.07 ms, 0.25 to 1.2 ms |
| `Gs1::read`; `Epc` made and read; `Content::read` of a Swiss bill | 0.8 µs; 2 µs; 1.6 µs |
| `Fonts::new` with a typeface of Chinese, Japanese and Korean (19 MB) | 10 ms |
| A label of 100 × 150 mm at 203 dots, with an address in Chinese and two barcodes | 0.8 ms |
| A full one, with nine texts, four barcodes and a picture | 2.3 ms |
| Its `png`; `zpl`; `tspl`, `epl`, `escpos` | 2.1 ms; 0.3 ms; below 0.1 ms |
| `scan` of 800 × 600 dots, of 12 million: every sort | 65 ms, 1.3 s |
| The same: only goods; only QR, the first | 20 ms, 0.4 s; 13 ms, 0.3 s |

Memory: `Fonts` holds its files, 20 MB for the typeface above, so keep one for the whole program and share it (`&Fonts` works from several threads at once). A label holds one byte a dot, 1 MB at 203 dots an inch. A thousand labels one after another stayed at 30 MB with the typefaces. `scan` takes some five bytes a dot, 59 MB for a photograph of 12 million. Nothing else is kept between calls.

It adds to a program: 0.7 MB to draw, 0.1 MB for `Gs1` or `Epc` alone, 0.5 MB for `Content`; 3 MB with `label`, 2.5 MB with `scan`.

## What it was tried with

- What is drawn was read back by zxing-cpp 3.2, thousands of codes of all sorts it knows, and most sorts were compared with Zint 2.16, too. **`Msi`, `Pharmacode` and those of the mail nothing here could read back**: they are the same as Zint's, module by module, and that is all that is known.
- `zpl`, `tspl` and `epl` were drawn by labelize 1.14: 898 labels, each the same as `png` dot by dot. What only a printer does (darkness, speed, paper, cutting, RFID, beeps), `escpos` and `State` are by the handbooks of the makers.
- `Epc` gives the numbers of the examples in annex E.3 of GS1's standard. `Content` reads what segno, qrbill, vobject and icalendar make, or they read what it makes.
- Spoilt, cut and huge input came back as an error, or as what is still readable: nothing crashed.

**Never tried: a real printer, a scanner held in the hand, an RFID tag, a phone, the app of a bank.** Print and scan one of each before you rely on it, and ask the mail, or the bank for Swiss bills, whether they want to see samples first.

## Why not other libraries

| For | Looked at | Why not |
| --- | --- | --- |
| Bars | barcoders 2, rxing 0.9 | Bars only: no check of what goes in, no digits below, no GS1 |
| QR | qrcode 0.15, fast_qr 0.14 | Took 10 to 20 times and 2 to 3 times as long for codes of the same size; `fast_qr` cannot say that a code is one of GS1 |
| Data Matrix | datamatrix 0.4 | Used |
| Text on labels | cosmic-text 0.19 | Used: breaks lines, takes letters from several typefaces, knows all scripts |
| | fontdue, ab_glyph | Letters one by one: nothing for Arabic, Thai or lines |
| Labels | zpl-builder, printers' own typefaces | Text looks different on each printer, Chinese needs a typeface stored in it, and no preview is sure |
| Finding codes | rxing 0.9 | Used for squares but Aztec, which it misses when it stands askew. Not for bars: of the 455 photographs with bars it reads 189, here 401 are read |
| | zxing-cpp 3.2 | As good, and some ten times as fast. C++: another compiler for every system |

## Licence

Apache-2.0. The file `NOTICE` says which tables come from GS1, Zint and rxing, and where the digits below barcodes and the typefaces of the tests are from.
