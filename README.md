# barcode

Barcodes and labels for programs written in Rust:

- **Draws barcodes** as SVG and PNG: Code 128, GS1-128, EAN-13, EAN-8, UPC-A, UPC-E, ITF-14, ITF, Code 39, QR, Data Matrix. Check digits are reckoned; a wrong one is an error.
- **Reads what GS1 barcodes hold**: product, batch, expiry, quantity, weight, in every form a scanner or a phone gives them, and writes them.
- **Prints labels and receipts** (feature `label`): text in any language, barcodes, lines, pictures, for printers that know ZPL, TSPL or ESC/POS; the preview is what is printed, dot by dot.
- **Finds barcodes in photographs** (feature `scan`).

Everything is a plain function: no file is opened, no network, clock or random source is used. The same input gives the same bytes. There is no `unsafe` code in this crate.

What it does **not** do: PDF417, Aztec, MaxiCode, Han Xin and postal codes; the two or five digits beside an EAN; RFID; send anything to a printer; ask a printer how it is; read what somebody else's ZPL looks like.

```toml
[dependencies]
barcode = { git = "https://github.com/ZhijieGears/barcode", tag = "v0.1.0", features = ["label", "scan"] }
jiff = "1.1" # for the days in GS1 barcodes
```

Lengths are millimetres as `f64`, the size of letters is in points, places in a text are counted from 0.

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
| `Code128` | ASCII, up to 200 letters | Whatever stays in the company: places in a warehouse, orders |
| `Gs1_128` | Elements of GS1, up to 48 letters with their numbers and one between elements of open length: more goes into a second barcode | Boxes and pallets between companies |
| `Ean13`, `Ean8` | 12 or 7 digits, and the check digit | Goods in shops |
| `UpcA`, `UpcE` | 11 digits; 6 or 7 digits; and the check digit | Goods in shops in North America |
| `Itf14` | 13 digits, and the check digit | Boxes of goods, on cardboard |
| `Itf` | Digits, an even number up to 200 | What asks for it |
| `Code39` | Digits, capital letters, `-. $/+%`, up to 200 | What reads nothing else |
| `Qr` | Any text, up to 2331 bytes, 5596 digits | Phones. About 15 % of it may be dirty |
| `Gs1Qr`, `Gs1DataMatrix` | Elements of GS1 | Goods in shops from 2027 on; medicines |
| `DataMatrix` | Any text, up to 1555 bytes, 3116 digits | Small parts: the smallest of all |

`Look { module, height, words, quiet }`:

| Field | Without | |
| --- | --- | --- |
| `module: f64` | 0.33 | How wide the thinnest bar or the smallest square is. 0.25 is the least that a usual printer and a usual scanner get right; for a QR code on paper take 0.4 or more. In dots it becomes a whole number of them, so that all are equal: at 203 dots an inch 0.33 is 3 dots, 0.375 mm |
| `height: Option<f64>` | `None` | How high the bars are. `None`: as GS1 has it for goods, else 50 modules or 15 % of the width. Squares know their height |
| `words: bool` | `true` | Writes below what it says |
| `quiet: bool` | `true` | Leaves the empty space around it without which scanners do not find it |

`Code` can be kept and drawn as often as you like; `kind()` and `text()` say what it is. `size` is exact for `svg`. In dots modules are rounded, 0.33 mm to 0.339 at 300 dots an inch: `code.fit(&look, width, dpi)?` gives the `Look` with the largest module that fits so many millimetres, a whole number of dots, for which `size` is exact there, too.

All types here are `Clone` and `Debug`; all options have `Default`.

## What GS1 barcodes hold

```rust
use barcode::{Code, Gs1, Kind, check_digit, product, title};
use jiff::civil::date;

// As a scanner gives it: elements of open length end with the control character 29.
let read = Gs1::read("0104006381333931172712311 0AB-12\u{1D}37144".replace(' ', "").as_str())?;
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
assert_eq!(check_digit("400638133393"), Some('1'));          // of any of these numbers: for an SSCC of 17 digits, too
assert_eq!(title("17"), Some("USE BY or EXPIRY"));
# Ok::<(), barcode::Error>(())
```

`Gs1::read` takes the raw text of a scanner, with the name of the sort in front (`]C1`, `]d2`, `]Q3`, `]E0`) or not, with http links as well, also those with a path of the shop in front and other questions behind. The number of a product alone, 8, 12, 13 or 14 digits with a right check digit, is read as `(01)`. What is no GS1 barcode at all is an error, mostly `unknown_ai`.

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
| `brackets()`, `raw()`, `link(site)` | The three forms. `link` is `None` if no element can lead one |

All numbers of the GS1 General Specifications of January 2026 are known. Each is checked by itself: letters, length, check digit, date, time. Not checked: whether elements go together (a batch without a product), and what other lists hold (countries, currencies, sorts of packages, coupons). An element said twice alike is there once.

## Labels and receipts

```rust
use barcode::{Align, Code, Error, Fonts, Kind, Label, Look, Text};

// Once, when the program starts: typefaces (TTF, OTF, TTC, OTC), and which families to use in what order.
# let read = |name: &str| std::fs::read(format!("tests/files/{name}")).unwrap();
let fonts = Fonts::new([read("latin.ttf"), read("han.otf")], &["Noto Sans", "Noto Sans CJK SC"])?;

let mut label = Label::new(100.0, 60.0, 203)?; // width, height, dots an inch of the printer
label.bar(0.0, 0.0, 100.0, 9.0)?;              // x, y, width, height: black
label.text(&fonts, "FRAGILE 易碎", &Text { x: 3.0, y: 1.0, size: 16.0, bold: true, white: true, ..Text::default() })?;
let to = label.text(&fonts, "收货人 王小明\nHauptstraße 1, 10115 Berlin", &Text {
    x: 3.0, y: 12.0, width: Some(60.0), lines: 4, size: 14.0, least: 7.0, ..Text::default()
})?;                                           // where it stands: Area { x, y, width, height }
let below = to.y + to.height + 2.0;
label.code(&Code::new(Kind::Code128, "HU 4711")?, &Look::default(), 3.0, below, 0)?; // x, y, quarters to the right
label.code(&Code::new(Kind::Qr, "HU 4711")?, &Look { module: 0.75, ..Look::default() }, 70.0, 12.0, 0)?;
label.frame(68.0, 10.0, 31.0, 31.0, 0.3)?;     // x, y, width, height, how thick
# let logo = read("stamp.png");
label.picture(&logo, 85.0, 45.0, 12.0, 12.0, false)?; // PNG or JPEG; x, y, width, height at most

let shown: Vec<u8> = label.png();              // exactly what is printed
let printed: Vec<u8> = label.zpl(2);           // two copies; send it to the printer as it is
# assert!(shown.starts_with(b"\x89PNG") && printed.starts_with(b"^XA"));
# let _ = Align::Center;
# Ok::<(), Error>(())
```

Places are those of the upper left corner, also of what is turned. Each call draws at once and returns `Result<Area, Error>`: the place it took, for text the whole `width` it was given. What would stand partly outside the label is an error, and nothing of it is drawn; edges are rounded to dots, and one dot too far is forgiven. What stands over something else is not noticed. A `Label` can be cloned: draw what is the same on all once.

- `label.measure(&fonts, words, &text)?` is the `Area` a text would take, not drawn: to put it in the middle of something.
- To put a barcode in the middle: `let look = code.fit(&look, 60.0, 203)?; let x = (100.0 - code.size(&look)?.0) / 2.0;`
- `label.size()` is `(width, height)` in millimetres, in whole dots: 71.95 for 72.

| Printer | Call | |
| --- | --- | --- |
| Label printers: Zebra, and most others in one of their modes | `zpl(copies)` | |
| TSC and many made in China | `tspl(copies, gap)` | `gap`: the space between two labels in millimetres, 0 for paper without |
| Receipt printers | `escpos(cut)` | Make the label as wide as the printer prints: 72 mm on paper of 80, 48 mm on paper of 58, at 203 dots. Give it more height than it needs, and call `trim(below)?` before: it ends so many millimetres below the last black dot; leave 3 or more below a QR code. `cut`: feeds and cuts, but for a thin bridge |

All send the whole label as one picture of dots, not text and barcodes for the printer to draw. So any language works on any printer, whatever typefaces and version it has, and the preview is right by itself. A full label of 100 × 150 mm at 203 dots an inch is some 40 KB as `zpl`, which is packed, and 110 to 120 KB as `tspl` and `escpos`, which are not: nothing on USB or a network, many seconds on a serial line. How dark and how fast it prints is left as the printer has it.

`Text` in full:

| Field | Without | |
| --- | --- | --- |
| `x`, `y` | 0 | |
| `width: Option<f64>` | `None` | How wide a line may be, and in what `align` works. `None`: only the text itself breaks lines |
| `lines: usize` | 1 | Lines at most |
| `size`, `least` | 10, 10 | Points. A text too long for `width` and `lines` is made smaller down to `least`; if it still does not fit, it is `too_long` |
| `bold` | `false` | Typefaces without bold letters are made thicker |
| `align` | `Left` | `Left`, `Center`, `Right` |
| `family: String` | empty | One of the families of `Fonts` instead of the first |
| `white` | `false` | White letters, on a bar that is there already |
| `turn: i32` | 0 | Quarters to the right; -1 is one to the left |

- Chinese, Japanese and Korean have different forms of the same character: name the family you want (`Noto Sans CJK SC`), since a TTC holds all of them, and `&[]` takes the first in the file.
- Two columns, as on a receipt: write twice at the same `y`, once with `Align::Right`, and go on below the higher of both. Lines of the same `size` stand on one line, whatever typefaces their letters come from.
- Below 6 points letters break at 203 dots an inch: print them at 300.
- The last value of `picture`: `true` makes greys of more or fewer dots, for photographs; `false` makes what is darker than the middle black, for logos.

## Find barcodes in a picture

```rust
use barcode::{Code, Kind, Look, scan};

let picture = Code::new(Kind::Qr, "HU 4711")?.png(&Look::default(), 300)?;
let found = scan(&picture)?; // PNG or JPEG
assert_eq!((found[0].kind, found[0].text.as_str()), (Kind::Qr, "HU 4711"));
# Ok::<(), barcode::Error>(())
```

`scan` returns `Vec<Found { kind, text }>`: every sort in the table of `Kind`, each code once, in no order to go by. Those of GS1 have a `text` for `Gs1::read`. Nothing found is an empty list. They may stand in any direction, but not white on black.

- An EAN-13 with a 0 in front is a UPC-A and comes as one, with 12 digits; `product` makes both the same.
- An ITF of fewer than 6 digits is not looked for: its few bars are seen where nothing is. One of 14 digits with a right check digit is `Itf14`.
- What a barcode of bars says has been read alike on several lines across it. In 574 pictures made like photographs (askew, tilted, blurred, noisy, one code each) 566 were found, and none that was not there.

## Errors

`Error::code()` never changes once published; `to_string()` adds what it holds. The variants are called as the codes are: `bad_length` is `Error::BadLength`. A `match` may name them all: a new one comes only with a new version 0.x.

| Code | Holds | When | What to do |
| --- | --- | --- | --- |
| `empty` | | Nothing to write or read | Ask for it |
| `bad_letter` | `(usize)` | This sort of barcode cannot have the letter at this place | Show the place, or take `Qr` |
| `bad_length` | | Another number of digits is needed | Show it |
| `bad_check_digit` | `(char)` | The check digit should be this one | Typed wrong: ask again |
| `too_long` | | Too long for this sort, text that does not fit its place even at `least`, or `fit` with too little room | Shorten it, or give more room |
| `unknown_ai` | `(String)` | No element of GS1 has this number: mostly it is no GS1 barcode at all | Treat it as plain text |
| `bad_part` | `{ ai: String, wrong: Wrong }` | An element of GS1 that cannot be so | Show both; `title(ai)` says what it is |
| `no_product` | | `product` of what is no GS1 barcode or names none; a link without a GS1 number in it | Say so |
| `bad_size` | | A size, height, `dpi` or number of lines that is nought, less, no number or beyond reason; modules below one dot | Fix the call |
| `outside` | | It would stand partly outside the label | Fix the layout, or take a smaller `module` |
| `bad_picture` | | Neither PNG nor JPEG, broken, or above 50 million dots | Ask for another |
| `bad_font` | `(usize)` | The typeface at this place is none; 0 also if there is none at all | Fix the file |
| `no_family` | `(String)` | None of the typefaces is of this family | Fix the name |
| `no_glyph` | `(char)` | No typeface has this letter | Add one that has |

`Wrong`, each with `code()`: `Length`, `Letter`, `CheckDigit`, `Date`, `Value` (something it cannot say), `Twice` (there twice, with different values).

## Limits

These are fixed, since they come from the barcodes and the printers themselves; beyond them there is an error.

| | At most |
| --- | --- |
| Text in a barcode | What the table of `Kind` says |
| `module` and `height`; sides of a label | 1000 mm; 5000 mm |
| Dots an inch: `png` of a code, `Label::new` | 50 to 2400, 50 to 1200 |
| Dots of the `png` of a code; of a label | 250 million; 100 million |
| Dots of a picture read by `picture` or `scan` | 50 million |
| Families in `Fonts` | 32 |

Measured on one core of a laptop (Intel i5-12450H), optimised build:

| | Time |
| --- | --- |
| Making a code: Code 128, Data Matrix, QR of an address | 0.7 µs, 4 µs, 22 µs |
| QR of 900 bytes | 0.17 ms |
| Drawing one: SVG, PNG at 300 dots an inch | 0.03 to 0.07 ms, 0.2 to 1.1 ms |
| `Gs1::read` | 0.7 µs |
| `Fonts::new` with a typeface of Chinese, Japanese and Korean (19 MB) | 10 ms |
| A label of 100 × 150 mm at 203 dots, with an address in Chinese, two barcodes and `zpl` | 0.8 ms |
| A full one, with nine texts, four barcodes and a picture; its `png` | 2.3 ms; 2.1 ms |
| `scan` of a photograph of 1600 × 1200 dots; of 12 million | 0.2 s, 0.5 s at most; 0.7 s |

Memory: `Fonts` holds its files, 20 MB for the typeface above, so keep one for the whole program and share it (`&Fonts` works from several threads at once). A label holds one byte a dot, 1 MB at 203 dots an inch. A thousand labels one after another stayed at 31 MB with the typefaces. `scan` takes some four bytes a dot, 50 MB for a photograph of 12 million. Nothing else is kept between calls.

## Why not other libraries

| For | Looked at | Why not |
| --- | --- | --- |
| Bars | barcoders 2, rxing 0.9 | Bars only: no check of what goes in, no digits below, no GS1 |
| QR | qrcode 0.15, fast_qr 0.14 | Took 10 to 20 times and 2 to 3 times as long for codes of the same size; `fast_qr` cannot say that a code is one of GS1 |
| Data Matrix | datamatrix 0.4 | Used |
| Text on labels | cosmic-text 0.19 | Used: breaks lines, takes letters from several typefaces, knows all scripts |
| | fontdue, ab_glyph | Letters one by one: nothing for Arabic, Thai or lines |
| Labels | zpl-builder, printers' own typefaces | Text looks different on each printer, Chinese needs a typeface stored in it, and no preview is sure |
| Finding codes | rxing 0.9 | Used for squares. Not for bars: in some 80 of the 574 pictures it also saw UPC-E and EAN-8 that were not there, and in GS1-128 it loses where an element ends |
| | zxing-cpp 3 | 534 of the 574, in half the time. C++: another compiler for every system |

## Licence

Apache-2.0. See the file `NOTICE` for the tables of GS1 and the digits below barcodes.
