//! What QR codes say to phones and banks: payments, networks, people, days, places.

mod cards;
mod money;
mod wifi;

pub use cards::{Contact, Event, When};
pub use money::{Bill, Fields, Party, Payment};
pub use wifi::{Lock, Wifi};

use crate::code::{Code, Kind, Level, Make};
use crate::error::{Error, Wrong};

/// More than any barcode holds.
const LONGEST: usize = 8000;

/// What a QR code makes a phone, a banking app or a scanner do. What is empty is left out.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// A transfer in euros, read by banking apps in the SEPA countries that know it ("GiroCode", "Zahlen mit Code"): EPC069-12, version 3.1.
    Payment(Payment),
    /// What stands on every Swiss bill: Swiss Implementation Guidelines QR-bill, version 2.4.
    Bill(Bill),
    /// What shops show to be paid, in many countries of Asia and in Brazil: EMV merchant-presented mode. What each field holds is the scheme's matter.
    Merchant(Fields),
    /// A wireless network to join.
    Wifi(Wifi),
    /// Somebody for the address book: a vCard.
    Contact(Contact),
    /// A day or an hour for the calendar: an event of iCalendar.
    Event(Event),
    /// A place on the map: RFC 5870.
    Place(Place),
    /// A number to call: RFC 3966.
    Phone(String),
    /// A short message to send: RFC 5724.
    Message {
        /// The number.
        to: String,
        /// What to say.
        text: String,
    },
    /// A mail to write: RFC 6068.
    Mail {
        /// The address, or several with commas between.
        to: String,
        /// What it is about.
        subject: String,
        /// What to say.
        body: String,
    },
    /// What suppliers of industry write on their goods: format 06 of ISO/IEC 15434, the name of each field and what it holds, as `("1P", "4711-A")`: `P` the customer's number of the part, `1P` the supplier's, `Q` how many, `1T` the lot, `S` the serial number, `K` the order.
    Goods(Vec<(String, String)>),
}

/// A place on the map, in degrees of WGS 84.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// North, or south below nought.
    pub latitude: f64,
    /// East, or west below nought.
    pub longitude: f64,
    /// Metres above the ellipsoid.
    pub altitude: Option<f64>,
    /// What stands behind it, as it is: `;u=35` for how sure it is, `?q=...` for what some programs for maps read.
    pub more: String,
}

fn bad(name: &'static str, wrong: Wrong) -> Error {
    Error::BadField { name, wrong }
}

/// One line of so many letters.
fn line(name: &'static str, text: &str, least: usize, most: usize) -> Result<(), Error> {
    if text.chars().any(char::is_control) {
        return Err(bad(name, Wrong::Letter));
    }
    if !(least..=most).contains(&text.chars().count()) {
        return Err(bad(name, Wrong::Length));
    }
    Ok(())
}

/// Puts a backslash before what has a meaning.
fn guarded(text: &str, special: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if special.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Fields as in `WIFI:S:name;P:pass;;`, by their names, a backslash before what has a meaning.
fn pairs(text: &str) -> Vec<(String, String)> {
    let mut all = Vec::new();
    let mut letters = text.chars();
    loop {
        let name: String = letters
            .by_ref()
            .take_while(|c| *c != ':' && *c != ';')
            .collect();
        if name.trim().is_empty() {
            return all;
        }
        let (mut value, mut guard, mut plain) = (String::new(), false, String::new());
        while let Some(c) = letters.next() {
            match c {
                '\\' => {
                    guard = true;
                    value.extend(letters.next());
                }
                ';' => break,
                c => {
                    plain.push(c);
                    value.push(c);
                }
            }
        }
        // Quotes around it say only that it is no hexadecimal number.
        let quoted = plain.strip_prefix('"').and_then(|p| p.strip_suffix('"'));
        if let Some(inner) = quoted.filter(|_| !guard) {
            value = inner.to_owned();
        }
        all.push((name.trim().to_owned(), value));
    }
}

impl Place {
    fn text(&self) -> Result<String, Error> {
        let fine = |n: f64, most: f64| (-most..=most).contains(&n);
        if !fine(self.latitude, 90.0) {
            return Err(bad("latitude", Wrong::Value));
        }
        if !fine(self.longitude, 180.0) {
            return Err(bad("longitude", Wrong::Value));
        }
        if !self.altitude.is_none_or(|a| fine(a, 1e7)) {
            return Err(bad("altitude", Wrong::Value));
        }
        let good = self.more.is_empty() || self.more.starts_with([';', '?']);
        if !good || !self.more.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(bad("more", Wrong::Letter));
        }
        let mut text = format!("geo:{},{}", self.latitude, self.longitude);
        if let Some(altitude) = self.altitude {
            text.push_str(&format!(",{altitude}"));
        }
        text.push_str(&self.more);
        Ok(text)
    }

    fn read(rest: &str) -> Result<Self, Error> {
        let at = rest.find([';', '?']).unwrap_or(rest.len());
        let (numbers, more) = rest.split_at_checked(at).unwrap_or((rest, ""));
        let number = |n: &str| {
            let good = n.bytes().all(|b| b.is_ascii_digit() || b"-.".contains(&b));
            n.parse::<f64>().ok().filter(|_| good)
        };
        let numbers: Option<Vec<f64>> = numbers.split(',').map(number).collect();
        let (latitude, longitude, altitude) = match numbers.as_deref() {
            Some([a, b]) => (*a, *b, None),
            Some([a, b, c]) => (*a, *b, Some(*c)),
            _ => return Err(bad("latitude", Wrong::Value)),
        };
        let all = Self {
            latitude,
            longitude,
            altitude,
            more: more.to_owned(),
        };
        all.text()?;
        Ok(all)
    }
}

/// Bytes written as a sign and two hexadecimal digits, `%20`.
fn percent(text: &str, sign: char) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes().iter();
    while let Some(byte) = rest.next() {
        if char::from(*byte) == sign {
            let pair = [*rest.next()?, *rest.next()?];
            let pair = std::str::from_utf8(&pair).ok()?;
            bytes.push(u8::from_str_radix(pair, 16).ok()?);
        } else {
            bytes.push(*byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// Text for a question of an address: only what never has a meaning stays.
fn asked(text: &str) -> String {
    let mut out = String::new();
    for byte in text.replace("\r\n", "\n").replace('\n', "\r\n").bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The questions behind an address, by their names in small letters.
fn questions(text: &str) -> Result<Vec<(String, String)>, Error> {
    let parts = text.split('&').filter(|p| !p.is_empty());
    let one = |part: &str| {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        let value = percent(value, '%')?.replace("\r\n", "\n");
        Some((name.to_ascii_lowercase(), value))
    };
    let all: Option<Vec<_>> = parts.map(one).collect();
    all.ok_or(bad("text", Wrong::Letter))
}

/// The number of a telephone without spaces.
fn telephone(number: &str) -> Result<String, Error> {
    let plain: String = number.split_whitespace().collect();
    let good =
        |(n, b): (usize, u8)| b.is_ascii_digit() || b"-.()*#".contains(&b) || (n, b) == (0, b'+');
    if !plain.bytes().any(|b| b.is_ascii_digit()) || plain.len() > 40 {
        return Err(bad("phone", Wrong::Length));
    }
    if !plain.bytes().enumerate().all(good) {
        return Err(bad("phone", Wrong::Letter));
    }
    Ok(plain.replace('#', "%23"))
}

fn read_telephone(text: &str) -> Result<String, Error> {
    let plain = percent(text, '%').ok_or(bad("phone", Wrong::Letter))?;
    telephone(&plain)?;
    Ok(plain)
}

impl Content {
    /// The text for the code, checked: what a field cannot hold is `bad_field` with its name.
    pub fn text(&self) -> Result<String, Error> {
        let text = match self {
            Self::Payment(payment) => payment.text()?,
            Self::Bill(bill) => bill.text(false)?,
            Self::Merchant(fields) => fields.text()?,
            Self::Wifi(wifi) => wifi.text()?,
            Self::Contact(contact) => contact.text()?,
            Self::Event(event) => event.text()?,
            Self::Place(place) => place.text()?,
            Self::Phone(number) => format!("tel:{}", telephone(number)?),
            Self::Message { to, text } => {
                let to = telephone(to)?;
                if text.is_empty() {
                    format!("sms:{to}")
                } else {
                    format!("sms:{to}?body={}", asked(text))
                }
            }
            Self::Mail { to, subject, body } => {
                let good = |b: u8| b.is_ascii_graphic() && !b"?&%\"<>#".contains(&b);
                if !to.contains('@') || !to.bytes().all(good) {
                    return Err(bad("to", Wrong::Letter));
                }
                let mut text = format!("mailto:{to}");
                let mut sign = '?';
                for (name, value) in [("subject", subject), ("body", body)] {
                    if !value.is_empty() {
                        text.push_str(&format!("{sign}{name}={}", asked(value)));
                        sign = '&';
                    }
                }
                text
            }
            Self::Goods(fields) => {
                let mut text = "[)>\u{1E}06".to_owned();
                if fields.is_empty() {
                    return Err(Error::Empty);
                }
                for (name, value) in fields {
                    let number = name.trim_start_matches(|c: char| c.is_ascii_digit());
                    let good = matches!(number.as_bytes(), [b'A'..=b'Z']) && name.len() <= 4;
                    if !good || !value.bytes().all(|b| (b' '..=b'~').contains(&b)) {
                        return Err(bad("goods", Wrong::Letter));
                    }
                    if value.is_empty() {
                        return Err(bad("goods", Wrong::Length));
                    }
                    text.push_str(&format!("\u{1D}{name}{value}"));
                }
                text.push_str("\u{1E}\u{4}");
                text
            }
        };
        if text.len() > LONGEST {
            Err(Error::TooLong)
        } else {
            Ok(text)
        }
    }

    /// The code for it, as its standard wants it: a QR code of level M, for goods a Data Matrix. A Swiss bill has a cross in the middle, [`Middle::SwissCross`](crate::Middle::SwissCross), and is 46 mm wide without the space around it.
    pub fn code(&self) -> Result<Code, Error> {
        let kind = match self {
            Self::Goods(_) => Kind::DataMatrix,
            _ => Kind::Qr,
        };
        let make = Make {
            level: Level::Medium,
            ..Make::default()
        };
        Code::with(kind, &self.text()?, &make)
    }

    /// What a code says. What is none of these, an address of the web for one, is `no_content`; one of these with something wrong in it is `bad_field`.
    pub fn read(text: &str) -> Result<Self, Error> {
        if text.len() > LONGEST {
            return Err(Error::TooLong);
        }
        let text = text
            .trim_start_matches('\u{FEFF}')
            .trim_matches([' ', '\r', '\n']);
        if text.lines().next() == Some("BCD") {
            return Payment::read(text).map(Self::Payment);
        }
        if text.lines().next() == Some("SPC") {
            return Bill::read(text).map(Self::Bill);
        }
        if text.starts_with("000201") {
            return Fields::read_all(text).map(Self::Merchant);
        }
        if let Some(rest) = text.strip_prefix("[)>") {
            return goods(rest).map(Self::Goods);
        }
        let begins = |name: &str| {
            text.get(..name.len())
                .is_some_and(|t| t.eq_ignore_ascii_case(name))
        };
        if begins("BEGIN:VCARD") {
            return Contact::read(text).map(Self::Contact);
        }
        if begins("BEGIN:VEVENT") || begins("BEGIN:VCALENDAR") {
            return Event::read(text).map(Self::Event);
        }
        let (name, rest) = text.split_once(':').ok_or(Error::NoContent)?;
        match name.to_ascii_lowercase().as_str() {
            "wifi" => Wifi::read(rest).map(Self::Wifi),
            "mecard" => Contact::read_short(rest).map(Self::Contact),
            "geo" => Place::read(rest).map(Self::Place),
            "tel" => read_telephone(rest).map(Self::Phone),
            "sms" | "smsto" | "mms" | "mmsto" => {
                let (to, text) = if let Some((to, asked)) = rest.split_once('?') {
                    let mut all = questions(asked)?;
                    let body = all.iter().position(|q| q.0 == "body");
                    let text = body.map(|n| all.swap_remove(n).1).unwrap_or_default();
                    if !all.is_empty() {
                        return Err(bad("text", Wrong::Value));
                    }
                    (to, text)
                } else {
                    let (to, text) = rest.split_once(':').unwrap_or((rest, ""));
                    (to, text.to_owned())
                };
                let to = read_telephone(to)?;
                Ok(Self::Message { to, text })
            }
            "mailto" => {
                let (to, asked) = rest.split_once('?').unwrap_or((rest, ""));
                let to = percent(to, '%').ok_or(bad("to", Wrong::Letter))?;
                let (mut subject, mut body) = (String::new(), String::new());
                for (name, value) in questions(asked)? {
                    match name.as_str() {
                        "subject" => subject = value,
                        "body" => body = value,
                        // Others would get it, too: that is not left out in silence.
                        _ => return Err(bad("to", Wrong::Value)),
                    }
                }
                Ok(Self::Mail { to, subject, body })
            }
            "matmsg" => {
                let (mut to, mut subject, mut body) = Default::default();
                for (name, value) in pairs(rest) {
                    match name.to_ascii_uppercase().as_str() {
                        "TO" => to = value,
                        "SUB" => subject = value,
                        "BODY" => body = value,
                        _ => return Err(bad("to", Wrong::Value)),
                    }
                }
                Ok(Self::Mail { to, subject, body })
            }
            _ => Err(Error::NoContent),
        }
    }
}

/// Behind `[)>`: the format, and fields between control characters. Some leave out the first one.
fn goods(rest: &str) -> Result<Vec<(String, String)>, Error> {
    let rest = rest.strip_prefix('\u{1E}').unwrap_or(rest);
    let rest = rest.strip_prefix("06").ok_or(Error::NoContent)?;
    let rest = rest.trim_end_matches(['\u{4}', '\u{1E}', '\u{1D}']);
    if rest.contains('\u{1E}') {
        // Several formats in one.
        return Err(bad("goods", Wrong::Twice));
    }
    let one = |field: &str| {
        let long = field.bytes().take_while(u8::is_ascii_digit).count() + 1;
        let (name, value) = field.split_at_checked(long)?;
        let good = name.ends_with(|c: char| c.is_ascii_uppercase()) && !value.is_empty();
        good.then(|| (name.to_owned(), value.to_owned()))
    };
    let fields = rest.split('\u{1D}').filter(|f| !f.is_empty());
    let all: Option<Vec<_>> = fields.map(one).collect();
    let all = all.ok_or(bad("goods", Wrong::Letter))?;
    if all.is_empty() {
        Err(Error::NoContent)
    } else {
        Ok(all)
    }
}
