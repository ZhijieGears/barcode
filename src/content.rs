//! What QR codes say to phones and banks: payments, networks, people, days, places.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;

use crate::code::{Code, Kind, Level, Make};
use crate::error::{Error, Wrong};
use crate::gs1::{iban, in_digits};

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

/// A transfer in euros.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Payment {
    /// Who gets it, up to 70 letters.
    pub name: String,
    /// The account.
    pub iban: String,
    /// The bank; needed only where it is outside the European Economic Area.
    pub bic: String,
    /// How much, in cents; without, the one who pays says it.
    pub cents: Option<u64>,
    /// Four letters of the list of ISO 20022, `GDDS`.
    pub purpose: String,
    /// A reference that programs read, up to 35 letters: this or `text`.
    pub reference: String,
    /// What it is for, up to 140 letters.
    pub text: String,
    /// A word to the one who pays, up to 70 letters.
    pub note: String,
}

/// The payment part of a Swiss bill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bill {
    /// The account in Switzerland or Liechtenstein.
    pub iban: String,
    /// Who gets it.
    pub creditor: Party,
    /// How much, in hundredths; without, the one who pays says it. 0 is a bill that is not to be paid, and `message` has to say so.
    pub cents: Option<u64>,
    /// `CHF` or `EUR`.
    pub currency: String,
    /// Who pays.
    pub debtor: Option<Party>,
    /// For a QR-IBAN 27 digits, the last of which may be left out: it is reckoned. For another account one that begins with `RF`, or none.
    pub reference: String,
    /// What it is for, up to 140 letters together with `billing`.
    pub message: String,
    /// What programs for accounts read, beginning with `//`.
    pub billing: String,
    /// Other ways to pay, two at most, up to 100 letters each.
    pub others: Vec<String>,
}

/// Somebody on a Swiss bill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Party {
    /// Up to 70 letters.
    pub name: String,
    /// Up to 70 letters.
    pub street: String,
    /// The number of the house, up to 16 letters.
    pub house: String,
    /// Up to 16 letters, without the country.
    pub postcode: String,
    /// Up to 35 letters.
    pub town: String,
    /// Two capital letters.
    pub country: String,
}

/// Fields of EMV: a number from 0 to 99 and what it holds, up to 99 letters. Many hold fields again: write them with [`Fields::inside`], read them with [`Fields::read`].
///
/// 0 (the version) and 63 (the check over all) come by themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields(pub Vec<(u8, String)>);

/// How a wireless network is locked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    /// WPA, WPA2 or WPA3 with a password.
    #[default]
    Wpa,
    /// WEP, long broken.
    Wep,
    /// Not at all.
    Open,
    /// Something else, by its name: `WPA2-EAP`. What it needs goes into `more`.
    Other(String),
}

/// A wireless network. Its password is not shown by `{:?}`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Wifi {
    /// Its name, up to 32 bytes.
    pub name: String,
    /// 8 to 63 letters of ASCII for WPA.
    pub password: String,
    /// How it is locked.
    pub lock: Lock,
    /// It does not say its name by itself.
    pub hidden: bool,
    /// Other fields, by their names: `("I", "user")`.
    pub more: Vec<(String, String)>,
}

impl fmt::Debug for Wifi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let more: Vec<&str> = self.more.iter().map(|m| m.0.as_str()).collect();
        f.debug_struct("Wifi")
            .field("name", &self.name)
            .field("lock", &self.lock)
            .field("hidden", &self.hidden)
            .field("more", &more)
            .finish_non_exhaustive()
    }
}

/// Somebody for the address book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contact {
    /// Given names.
    pub first: String,
    /// The family's name. This, `first` or `company` has to be there.
    pub last: String,
    /// Where he works.
    pub company: String,
    /// As what.
    pub title: String,
    /// Which one it is, `CELL`, `WORK`, `HOME`, `FAX` or nothing, and the number.
    pub phones: Vec<(String, String)>,
    /// Addresses for mail.
    pub mails: Vec<String>,
    /// Addresses in the web.
    pub sites: Vec<String>,
    /// Street and house.
    pub street: String,
    /// The town.
    pub town: String,
    /// The part of the country.
    pub region: String,
    /// The postcode.
    pub postcode: String,
    /// The country by its name.
    pub country: String,
    /// Anything else to know.
    pub note: String,
    /// Lines of a vCard that have no field here, as they are.
    pub more: Vec<String>,
}

/// When something begins or ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    /// A whole day. As an end it is the day after.
    Day(Date),
    /// By the clock where one is.
    Local(DateTime),
    /// The same moment everywhere.
    Moment(Timestamp),
    /// By the clock of a zone, `Europe/Berlin`.
    In(DateTime, String),
}

/// Something for the calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// What it is.
    pub title: String,
    /// When it begins.
    pub start: When,
    /// When it ends.
    pub end: Option<When>,
    /// Where.
    pub place: String,
    /// Anything else to know.
    pub note: String,
    /// Lines of an event that have no field here, as they are.
    pub more: Vec<String>,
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

/// An account in one word, its check digits right.
fn account(text: &str) -> Result<String, Error> {
    let plain: String = text.split_whitespace().collect::<String>().to_uppercase();
    if plain.len() < 11 || plain.len() > 34 {
        return Err(bad("iban", Wrong::Length));
    }
    let country = plain.bytes().take(2).all(|b| b.is_ascii_uppercase());
    if !country || !plain.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(bad("iban", Wrong::Letter));
    }
    if !iban(&plain) {
        return Err(bad("iban", Wrong::CheckDigit));
    }
    Ok(plain)
}

/// A reference of ISO 11649, `RF` in front: 5 to 25 letters and digits, checked as an account is.
fn creditor_reference(plain: &str) -> Result<(), Error> {
    if !(5..=25).contains(&plain.len()) {
        return Err(bad("reference", Wrong::Length));
    }
    if !plain.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(bad("reference", Wrong::Letter));
    }
    if in_digits(&plain.to_uppercase()) != 1 {
        return Err(bad("reference", Wrong::CheckDigit));
    }
    Ok(())
}

/// The last digit of a Swiss reference: modulo 10, recursive.
fn recursive(digits: &str) -> char {
    const TABLE: [u8; 10] = [0, 9, 4, 6, 8, 2, 7, 1, 3, 5];
    let carry = digits.bytes().fold(0, |carry: u8, b| {
        let at = usize::from((carry + (b & 15)) % 10);
        TABLE.get(at).copied().unwrap_or(0)
    });
    char::from(b'0' + (10 - carry) % 10)
}

fn amount(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// A number with up to two decimals, in hundredths.
fn cents(text: &str) -> Option<u64> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "00"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) || whole.len() > 9 || part.len() > 2 {
        return None;
    }
    let part = part.parse::<u64>().ok()? * if part.len() == 1 { 10 } else { 1 };
    Some(whole.parse::<u64>().ok()? * 100 + part)
}

/// The next line, or nothing where there is none.
fn next<'a>(lines: &mut impl Iterator<Item = &'a str>) -> String {
    lines.next().unwrap_or_default().to_owned()
}

impl Payment {
    fn text(&self) -> Result<String, Error> {
        line("name", &self.name, 1, 70)?;
        let iban = account(&self.iban)?;
        let bic = self.bic.trim();
        if !matches!(bic.len(), 0 | 8 | 11) {
            return Err(bad("bic", Wrong::Length));
        }
        if !bic
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return Err(bad("bic", Wrong::Letter));
        }
        let money = match self.cents {
            None => String::new(),
            Some(cents @ 1..=99_999_999_999) => format!("EUR{}", amount(cents)),
            Some(_) => return Err(bad("cents", Wrong::Value)),
        };
        line("purpose", &self.purpose, 0, 4)?;
        line("reference", &self.reference, 0, 35)?;
        if self.reference.starts_with("RF") {
            creditor_reference(&self.reference)?;
        }
        line("text", &self.text, 0, 140)?;
        line("note", &self.note, 0, 70)?;
        if !self.reference.is_empty() && !self.text.is_empty() {
            return Err(bad("text", Wrong::Twice));
        }
        let all = [
            "BCD",
            "002",
            "1",
            "SCT",
            bic,
            &self.name,
            &iban,
            &money,
            &self.purpose,
            &self.reference,
            &self.text,
            &self.note,
        ];
        let text = all.join("\n").trim_end_matches('\n').to_owned();
        if text.len() > 331 {
            Err(Error::TooLong)
        } else {
            Ok(text)
        }
    }

    fn read(text: &str) -> Result<Self, Error> {
        let mut lines = text.lines();
        let head: Vec<&str> = lines.by_ref().take(4).collect();
        if !matches!(head.as_slice(), [_, "001" | "002", _, "SCT"]) {
            return Err(Error::NoContent);
        }
        let bic = next(&mut lines);
        let name = next(&mut lines);
        let iban = account(&next(&mut lines))?;
        let cents = match next(&mut lines).as_str() {
            "" => None,
            money => {
                let money = money.strip_prefix("EUR").and_then(cents);
                Some(money.ok_or(bad("cents", Wrong::Value))?)
            }
        };
        let all = Self {
            name,
            iban,
            bic,
            cents,
            purpose: next(&mut lines),
            reference: next(&mut lines),
            text: next(&mut lines),
            note: next(&mut lines),
        };
        if lines.any(|line| !line.is_empty()) {
            return Err(Error::NoContent);
        }
        all.text()?;
        Ok(all)
    }
}

impl Party {
    fn check(&self, name: &'static str) -> Result<[&str; 7], Error> {
        line(name, &self.name, 1, 70)?;
        line(name, &self.street, 0, 70)?;
        line(name, &self.house, 0, 16)?;
        line(name, &self.postcode, 1, 16)?;
        line(name, &self.town, 1, 35)?;
        if self.country.len() != 2 || !self.country.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(bad(name, Wrong::Value));
        }
        Ok([
            "S",
            &self.name,
            &self.street,
            &self.house,
            &self.postcode,
            &self.town,
            &self.country,
        ])
    }

    fn read<'a>(
        name: &'static str,
        lines: &mut impl Iterator<Item = &'a str>,
    ) -> Result<Option<Self>, Error> {
        let sort = next(lines);
        let all = Self {
            name: next(lines),
            street: next(lines),
            house: next(lines),
            postcode: next(lines),
            town: next(lines),
            country: next(lines),
        };
        match sort.as_str() {
            "S" => all.check(name).map(|_| Some(all.clone())),
            "" if all == Self::default() => Ok(None),
            // Addresses in two lines ended in 2026.
            _ => Err(bad(name, Wrong::Value)),
        }
    }
}

impl Bill {
    /// The text; of one that is read, it is only checked what a bank would refuse.
    fn text(&self, read: bool) -> Result<String, Error> {
        let iban = account(&self.iban)?;
        if iban.len() != 21 || !(iban.starts_with("CH") || iban.starts_with("LI")) {
            return Err(bad("iban", Wrong::Value));
        }
        let creditor = self.creditor.check("creditor")?;
        let money = match self.cents {
            None => String::new(),
            Some(cents @ 0..=99_999_999_999) => amount(cents),
            Some(_) => return Err(bad("cents", Wrong::Value)),
        };
        if !matches!(self.currency.as_str(), "CHF" | "EUR") {
            return Err(bad("currency", Wrong::Value));
        }
        let debtor = match &self.debtor {
            Some(debtor) => debtor.check("debtor")?,
            None => [""; 7],
        };
        let mut reference: String = self.reference.split_whitespace().collect();
        // These accounts take payments with a reference of 27 digits only, and no others do.
        let bank = iban.get(4..9).and_then(|n| n.parse().ok()).unwrap_or(0_u32);
        let sort = if (30_000..32_000).contains(&bank) {
            if !reference.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad("reference", Wrong::Letter));
            }
            let wanted = recursive(reference.get(..26).ok_or(bad("reference", Wrong::Length))?);
            match reference.get(26..) {
                Some("") => reference.push(wanted),
                Some(last) if last.len() > 1 => return Err(bad("reference", Wrong::Length)),
                last if last != Some(wanted.to_string().as_str()) => {
                    return Err(bad("reference", Wrong::CheckDigit));
                }
                _ => {}
            }
            if self.currency != "CHF" && !read {
                return Err(bad("currency", Wrong::Value));
            }
            "QRR"
        } else if reference.is_empty() {
            "NON"
        } else if reference
            .get(..2)
            .is_some_and(|rf| rf.eq_ignore_ascii_case("RF"))
        {
            creditor_reference(&reference)?;
            "SCOR"
        } else {
            return Err(bad("reference", Wrong::Value));
        };
        line("message", &self.message, 0, 140)?;
        if !read {
            line(
                "billing",
                &self.billing,
                0,
                140 - self.message.chars().count(),
            )?;
            if !self.billing.is_empty() && !self.billing.starts_with("//") {
                return Err(bad("billing", Wrong::Value));
            }
            if self.others.len() > 2 {
                return Err(bad("others", Wrong::Length));
            }
            for other in &self.others {
                line("others", other, 1, 100)?;
            }
        }
        let mut all = vec!["SPC", "0200", "1", &iban];
        all.extend(creditor);
        // Who gets it in the end is not used yet.
        all.extend([""; 7]);
        all.extend([money.as_str(), &self.currency]);
        all.extend(debtor);
        all.extend([sort, &reference, &self.message, "EPD"]);
        if !self.billing.is_empty() || !self.others.is_empty() {
            all.push(&self.billing);
        }
        all.extend(self.others.iter().map(String::as_str));
        let text = all.join("\n");
        let known = |c: char| matches!(c, '\n' | ' '..='~' | '\u{A0}'..='\u{17F}' | '\u{218}'..='\u{21B}' | '€');
        if !text.chars().all(known) && !read {
            return Err(Error::BadLetter(
                text.chars().position(|c| !known(c)).unwrap_or(0),
            ));
        }
        if text.chars().count() > 997 {
            return Err(Error::TooLong);
        }
        Ok(text)
    }

    fn read(text: &str) -> Result<Self, Error> {
        let mut lines = text.lines();
        let head: Vec<&str> = lines.by_ref().take(3).collect();
        if !matches!(head.as_slice(), [_, "0200", "1"]) {
            return Err(Error::NoContent);
        }
        let iban = account(&next(&mut lines))?;
        let creditor = Party::read("creditor", &mut lines)?;
        if lines.by_ref().take(7).any(|line| !line.is_empty()) {
            return Err(bad("creditor", Wrong::Twice));
        }
        let cents = match next(&mut lines).as_str() {
            "" => None,
            money => Some(cents(money).ok_or(bad("cents", Wrong::Value))?),
        };
        let currency = next(&mut lines);
        let debtor = Party::read("debtor", &mut lines)?;
        let sort = next(&mut lines);
        let reference = next(&mut lines);
        let message = next(&mut lines);
        if next(&mut lines) != "EPD" {
            return Err(Error::NoContent);
        }
        let billing = next(&mut lines);
        let others = lines.filter(|l| !l.is_empty()).map(str::to_owned).collect();
        let all = Self {
            iban,
            creditor: creditor.ok_or(bad("creditor", Wrong::Length))?,
            cents,
            currency,
            debtor,
            reference,
            message,
            billing,
            others,
        };
        let text = all.text(true)?;
        // What the reference is said to be is what it is, all its digits there.
        if text.lines().nth(27) != Some(&sort) || text.lines().nth(28) != Some(&all.reference) {
            return Err(bad("reference", Wrong::Value));
        }
        Ok(all)
    }
}

impl Fields {
    /// What a field holds.
    pub fn get(&self, number: u8) -> Option<&str> {
        let field = self.0.iter().find(|f| f.0 == number)?;
        Some(&field.1)
    }

    /// These as what another field holds: without version and check.
    pub fn inside(&self) -> Result<String, Error> {
        let mut text = String::new();
        for (n, (number, value)) in self.0.iter().enumerate() {
            line("merchant", value, 1, 99)?;
            if *number > 99 {
                return Err(bad("merchant", Wrong::Value));
            }
            if self.0.iter().take(n).any(|f| f.0 == *number) {
                return Err(bad("merchant", Wrong::Twice));
            }
            text.push_str(&format!("{number:02}{:02}{value}", value.chars().count()));
        }
        Ok(text)
    }

    /// The fields that another one holds.
    pub fn read(text: &str) -> Result<Self, Error> {
        let mut letters = text.chars();
        let mut all = Vec::new();
        while !letters.as_str().is_empty() {
            let mut number = || {
                let two: String = letters.by_ref().take(2).collect();
                let good = two.len() == 2 && two.bytes().all(|b| b.is_ascii_digit());
                two.parse::<u8>().ok().filter(|_| good)
            };
            let (Some(name), Some(long)) = (number(), number()) else {
                return Err(bad("merchant", Wrong::Letter));
            };
            let value: String = letters.by_ref().take(long.into()).collect();
            if value.chars().count() != usize::from(long) {
                return Err(bad("merchant", Wrong::Length));
            }
            all.push((name, value));
        }
        Ok(Self(all))
    }

    fn text(&self) -> Result<String, Error> {
        if self.get(0).is_some() || self.get(63).is_some() {
            return Err(bad("merchant", Wrong::Twice));
        }
        let text = format!("000201{}6304", self.inside()?);
        let text = format!("{text}{:04X}", crc(&text));
        if text.chars().count() > 512 {
            Err(Error::TooLong)
        } else {
            Ok(text)
        }
    }

    fn read_all(text: &str) -> Result<Self, Error> {
        let front = text
            .len()
            .checked_sub(4)
            .and_then(|n| text.split_at_checked(n));
        let (front, check) = front.ok_or(Error::NoContent)?;
        let inner = front
            .strip_prefix("000201")
            .and_then(|t| t.strip_suffix("6304"));
        let inner = inner.ok_or(Error::NoContent)?;
        if !format!("{:04X}", crc(front)).eq_ignore_ascii_case(check) {
            return Err(bad("merchant", Wrong::CheckDigit));
        }
        let all = Self::read(inner)?;
        all.text()?;
        Ok(all)
    }
}

/// CRC-16 with the polynomial 1021, beginning with all ones.
fn crc(text: &str) -> u16 {
    text.bytes().fold(0xFFFF, |mut crc: u16, byte| {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = crc << 1 ^ if crc & 0x8000 == 0 { 0 } else { 0x1021 };
        }
        crc
    })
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

impl Wifi {
    fn text(&self) -> Result<String, Error> {
        if !(1..=32).contains(&self.name.len()) {
            return Err(bad("name", Wrong::Length));
        }
        let password = self.password.as_str();
        let sort = match &self.lock {
            Lock::Wpa => {
                let raw = password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit());
                if !raw && !(8..=63).contains(&password.len()) {
                    return Err(bad("password", Wrong::Length));
                }
                "WPA"
            }
            Lock::Wep if password.is_empty() => return Err(bad("password", Wrong::Length)),
            Lock::Wep => "WEP",
            Lock::Open if !password.is_empty() => return Err(bad("password", Wrong::Value)),
            Lock::Open => "nopass",
            Lock::Other(name) => {
                line("lock", name, 1, 30)?;
                name
            }
        };
        let mut all = vec![("T", sort), ("S", &self.name)];
        if !password.is_empty() {
            all.push(("P", password));
        }
        if self.hidden {
            all.push(("H", "true"));
        }
        for (name, value) in &self.more {
            let good = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric());
            if !good || all.iter().any(|a| a.0 == name) {
                return Err(bad("more", Wrong::Value));
            }
            all.push((name, value));
        }
        let mut text = "WIFI:".to_owned();
        for (name, value) in all {
            if value.chars().any(char::is_control) {
                return Err(bad("name", Wrong::Letter));
            }
            text.push_str(&format!("{name}:{};", guarded(value, "\\;,:\"")));
        }
        text.push(';');
        Ok(text)
    }

    fn read(rest: &str) -> Result<Self, Error> {
        let mut all = Self {
            lock: Lock::Open,
            ..Self::default()
        };
        for (name, value) in pairs(rest) {
            match name.as_str() {
                "T" => {
                    all.lock = match value.to_ascii_uppercase().as_str() {
                        "WPA" | "WPA2" | "WPA3" | "SAE" | "WPA/WPA2" => Lock::Wpa,
                        "WEP" => Lock::Wep,
                        "" | "NOPASS" => Lock::Open,
                        _ => Lock::Other(value),
                    }
                }
                "S" => all.name = value,
                "P" => all.password = value,
                "H" if value.eq_ignore_ascii_case("true") => all.hidden = true,
                "H" if value.eq_ignore_ascii_case("false") => {}
                _ => all.more.push((name, value)),
            }
        }
        if all.name.is_empty() {
            return Err(bad("name", Wrong::Length));
        }
        Ok(all)
    }
}

/// A line of a vCard or an event.
struct Line {
    /// In capital letters, without the name of a group in front.
    name: String,
    /// What is said of it: `TYPE=CELL`, `CELL`.
    how: Vec<String>,
    value: String,
    /// As it was.
    whole: String,
}

/// The lines of a vCard or an event, those broken put together again.
fn card(text: &str) -> Vec<Line> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let quoted = |last: &String| {
            last.ends_with('=') && last.to_ascii_uppercase().contains("QUOTED-PRINTABLE")
        };
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            (None, Some(last)) if quoted(last) => {
                last.pop();
                last.push_str(line);
            }
            _ => lines.push(line.to_owned()),
        }
    }
    let cut = |whole: String| {
        let (front, value) = whole.split_once(':')?;
        let mut parts = front.split(';');
        let name = parts.next()?;
        let name = name.rsplit_once('.').map_or(name, |(_, name)| name);
        let how: Vec<String> = parts.map(str::to_owned).collect();
        let quoted = how
            .iter()
            .any(|h| h.to_ascii_uppercase().ends_with("QUOTED-PRINTABLE"));
        let value = if quoted {
            percent(value, '=')
        } else {
            Some(value.to_owned())
        };
        Some(Line {
            name: name.trim().to_ascii_uppercase(),
            how,
            value: value?,
            whole: whole.clone(),
        })
    };
    let lines = lines.into_iter().filter(|l| !l.trim().is_empty());
    // What is no such line is kept as it is.
    let one = |line: String| {
        cut(line.clone()).unwrap_or(Line {
            name: String::new(),
            how: Vec::new(),
            value: String::new(),
            whole: line,
        })
    };
    lines.map(one).collect()
}

/// A value cut at each of these letters that has no backslash before it, with what a backslash means.
fn cut(value: &str, at: Option<char>) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut letters = value.chars();
    while let Some(c) = letters.next() {
        let c = match c {
            '\\' => match letters.next() {
                Some('n' | 'N') => '\n',
                Some(c) => c,
                None => '\\',
            },
            c if Some(c) == at => {
                all.push(String::new());
                continue;
            }
            c => c,
        };
        if let Some(last) = all.last_mut() {
            last.push(c);
        }
    }
    all
}

/// One value, whole.
fn whole(value: &str) -> String {
    cut(value, None).concat()
}

/// A value with a backslash before what has a meaning.
fn written(text: &str) -> String {
    guarded(text, "\\;,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Lines as they are, which must not end the card.
fn kept(more: &[String]) -> Result<impl Iterator<Item = String>, Error> {
    for own in more {
        line("more", own, 3, 1000)?;
        let good = own.split_once(':').is_some_and(|(name, _)| {
            !name.is_empty() && !matches!(name.to_ascii_uppercase().as_str(), "BEGIN" | "END")
        });
        if !good {
            return Err(bad("more", Wrong::Value));
        }
    }
    Ok(more.iter().cloned())
}

impl Contact {
    fn text(&self) -> Result<String, Error> {
        let full = [self.first.as_str(), &self.last];
        let mut full = full.join(" ").trim().to_owned();
        if full.is_empty() {
            full.clone_from(&self.company);
        }
        if full.trim().is_empty() {
            return Err(bad("last", Wrong::Length));
        }
        let mut lines = vec![
            "BEGIN:VCARD".to_owned(),
            "VERSION:3.0".to_owned(),
            format!("N:{};{};;;", written(&self.last), written(&self.first)),
            format!("FN:{}", written(&full)),
        ];
        let mut put = |name: &str, value: &str| {
            if !value.is_empty() {
                lines.push(format!("{name}:{}", written(value)));
            }
        };
        put("ORG", &self.company);
        put("TITLE", &self.title);
        for (sort, number) in &self.phones {
            if !sort.bytes().all(|b| b.is_ascii_alphanumeric() || b == b',') {
                return Err(bad("phones", Wrong::Letter));
            }
            let name = if sort.is_empty() {
                "TEL".to_owned()
            } else {
                format!("TEL;TYPE={sort}")
            };
            put(&name, number);
        }
        self.mails.iter().for_each(|mail| put("EMAIL", mail));
        // These are no text: what they are is written as it is.
        for site in &self.sites {
            line("sites", site, 1, 2000)?;
            lines.push(format!("URL:{site}"));
        }
        let parts = [
            &self.street,
            &self.town,
            &self.region,
            &self.postcode,
            &self.country,
        ];
        if parts.iter().any(|p| !p.is_empty()) {
            let parts: Vec<String> = parts.iter().map(|p| written(p)).collect();
            lines.push(format!("ADR:;;{}", parts.join(";")));
        }
        if !self.note.is_empty() {
            lines.push(format!("NOTE:{}", written(&self.note)));
        }
        lines.extend(kept(&self.more)?);
        lines.push("END:VCARD".to_owned());
        no_control(&lines, "note")?;
        Ok(lines.join("\r\n"))
    }

    fn read(text: &str) -> Result<Self, Error> {
        let mut all = Self::default();
        let mut full = String::new();
        for line in card(text) {
            let value = line.value.as_str();
            let parts = || cut(value, Some(';')).into_iter();
            match line.name.as_str() {
                "BEGIN" | "END" | "VERSION" => {}
                "N" => {
                    let mut names = parts();
                    all.last = names.next().unwrap_or_default();
                    all.first = names.next().unwrap_or_default();
                    if names.any(|n| !n.is_empty()) {
                        all.more.push(line.whole);
                    }
                }
                "FN" => full = whole(value),
                "ORG" if all.company.is_empty() => {
                    let names: Vec<String> = parts().filter(|p| !p.is_empty()).collect();
                    all.company = names.join(", ");
                }
                "TITLE" if all.title.is_empty() => all.title = whole(value),
                "NOTE" if all.note.is_empty() => all.note = whole(value),
                "TEL" => {
                    let sorts = line.how.iter().flat_map(|how| {
                        let (name, sorts) = how.split_once('=').unwrap_or(("TYPE", how));
                        let sorts = if name.eq_ignore_ascii_case("TYPE") {
                            sorts
                        } else {
                            ""
                        };
                        sorts.trim_matches('"').split(',')
                    });
                    let sorts = sorts.map(str::to_ascii_uppercase);
                    // That it speaks and which is the first says nothing.
                    let sorts = sorts.filter(|s| !matches!(s.as_str(), "" | "VOICE" | "PREF"));
                    let number = whole(value);
                    let number = number.strip_prefix("tel:").unwrap_or(&number);
                    let sorts = sorts.collect::<Vec<_>>().join(",");
                    all.phones.push((sorts, number.to_owned()));
                }
                "EMAIL" => all.mails.push(whole(value)),
                "URL" => all.sites.push(value.to_owned()),
                "ADR"
                    if [&all.street, &all.town, &all.country]
                        .iter()
                        .all(|p| p.is_empty()) =>
                {
                    // A box and what is in the house stand before the street.
                    let mut before = cut(value, Some(';'));
                    let mut rest = before.split_off(before.len().min(3)).into_iter();
                    before.retain(|p| !p.is_empty());
                    let house = usize::from(before.len() > 1);
                    before.rotate_right(house);
                    all.street = before.join(", ");
                    all.town = rest.next().unwrap_or_default();
                    all.region = rest.next().unwrap_or_default();
                    all.postcode = rest.next().unwrap_or_default();
                    all.country = rest.next().unwrap_or_default();
                }
                _ => all.more.push(line.whole),
            }
        }
        if all.first.is_empty() && all.last.is_empty() && full != all.company {
            all.last = full;
        }
        all.done()
    }

    /// One that is read: with a name, and without empty lines.
    fn done(mut self) -> Result<Self, Error> {
        if self.last.is_empty() && self.first.is_empty() && self.company.is_empty() {
            return Err(bad("last", Wrong::Length));
        }
        self.phones.retain(|phone| !phone.1.is_empty());
        self.mails.retain(|mail| !mail.is_empty());
        self.sites.retain(|site| !site.is_empty());
        Ok(self)
    }

    /// The short form of Japan: `MECARD:N:Owen,Sean;TEL:...;;`.
    fn read_short(rest: &str) -> Result<Self, Error> {
        let mut all = Self::default();
        for (name, value) in pairs(rest) {
            match name.to_ascii_uppercase().as_str() {
                "N" => {
                    let (last, first) = value.split_once(',').unwrap_or((&value, ""));
                    (all.last, all.first) = (last.to_owned(), first.trim().to_owned());
                }
                "ORG" => all.company = value,
                "TEL" => all.phones.push((String::new(), value)),
                "EMAIL" => all.mails.push(value),
                "URL" => all.sites.push(value),
                "ADR" => all.street = value,
                "NOTE" | "MEMO" => all.note = value,
                _ => all.more.push(format!("{name}:{value}")),
            }
        }
        all.done()
    }
}

/// Control characters would end a line.
fn no_control(lines: &[String], name: &'static str) -> Result<(), Error> {
    if lines.iter().any(|l| l.chars().any(char::is_control)) {
        return Err(bad(name, Wrong::Letter));
    }
    Ok(())
}

impl When {
    fn put(&self, name: &str) -> String {
        let clock = |t: &DateTime| t.strftime("%Y%m%dT%H%M%S").to_string();
        match self {
            Self::Day(day) => format!("{name};VALUE=DATE:{}", day.strftime("%Y%m%d")),
            Self::Local(time) => format!("{name}:{}", clock(time)),
            Self::Moment(time) => format!("{name}:{}Z", clock(&TimeZone::UTC.to_datetime(*time))),
            Self::In(time, zone) => format!("{name};TZID={zone}:{}", clock(time)),
        }
    }

    fn read(line: &Line) -> Result<Self, Error> {
        let wrong = || bad("start", Wrong::Date);
        let value = line.value.trim();
        if value.len() == 8 {
            let day = Date::strptime("%Y%m%d", value).map_err(|_| wrong())?;
            return Ok(Self::Day(day));
        }
        let (clock, everywhere) = match value.strip_suffix(['Z', 'z']) {
            Some(clock) => (clock, true),
            None => (value, false),
        };
        let time = DateTime::strptime("%Y%m%dT%H%M%S", clock);
        let time = time.or_else(|_| DateTime::strptime("%Y%m%dT%H%M", clock));
        let time = time.map_err(|_| wrong())?;
        if everywhere {
            let moment = TimeZone::UTC.to_timestamp(time).map_err(|_| wrong())?;
            return Ok(Self::Moment(moment));
        }
        let zone = line.how.iter().find_map(|h| h.strip_prefix("TZID="));
        Ok(match zone {
            Some(zone) => Self::In(time, zone.trim_matches('"').to_owned()),
            None => Self::Local(time),
        })
    }
}

impl Event {
    fn text(&self) -> Result<String, Error> {
        if self.title.trim().is_empty() {
            return Err(bad("title", Wrong::Length));
        }
        for when in std::iter::once(&self.start).chain(&self.end) {
            if let When::In(_, zone) = when {
                let good = |b: u8| b.is_ascii_alphanumeric() || b"/_+- ".contains(&b);
                if zone.is_empty() || !zone.bytes().all(good) {
                    return Err(bad("start", Wrong::Letter));
                }
            }
        }
        // Of the same sort they can be compared; days end with the next at least.
        let turned = match (&self.start, &self.end) {
            (When::Day(a), Some(When::Day(b))) => a >= b,
            (When::Local(a), Some(When::Local(b))) => a > b,
            (When::Moment(a), Some(When::Moment(b))) => a > b,
            (When::In(a, one), Some(When::In(b, other))) => one == other && a > b,
            // A day ends with a day.
            (When::Day(_), Some(_)) | (_, Some(When::Day(_))) => true,
            _ => false,
        };
        if turned {
            return Err(bad("end", Wrong::Date));
        }
        let mut lines = vec![
            "BEGIN:VEVENT".to_owned(),
            format!("SUMMARY:{}", written(&self.title)),
            self.start.put("DTSTART"),
        ];
        lines.extend(self.end.as_ref().map(|end| end.put("DTEND")));
        for (name, value) in [("LOCATION", &self.place), ("DESCRIPTION", &self.note)] {
            if !value.is_empty() {
                lines.push(format!("{name}:{}", written(value)));
            }
        }
        lines.extend(kept(&self.more)?);
        lines.push("END:VEVENT".to_owned());
        no_control(&lines, "note")?;
        Ok(lines.join("\r\n"))
    }

    fn read(text: &str) -> Result<Self, Error> {
        let lines = card(text);
        let is = |line: &&Line, name: &str| line.name == name && line.value.trim() == "VEVENT";
        let inside = lines.iter().skip_while(|l| !is(l, "BEGIN")).skip(1);
        let inside = inside.take_while(|l| !is(l, "END"));
        let (mut start, mut end) = (None, None);
        let (mut title, mut place, mut note) = Default::default();
        let mut more = Vec::new();
        for line in inside {
            match line.name.as_str() {
                "SUMMARY" => title = whole(&line.value),
                "LOCATION" => place = whole(&line.value),
                "DESCRIPTION" => note = whole(&line.value),
                "DTSTART" => start = Some(When::read(line)?),
                "DTEND" => end = Some(When::read(line)?),
                _ => more.push(line.whole.clone()),
            }
        }
        Ok(Self {
            title,
            start: start.ok_or(bad("start", Wrong::Length))?,
            end,
            place,
            note,
            more,
        })
    }
}

impl Place {
    fn text(&self) -> Result<String, Error> {
        let fine = |n: f64, most: f64| (-most..=most).contains(&n);
        if !fine(self.latitude, 90.0) || !fine(self.longitude, 180.0) {
            return Err(bad("latitude", Wrong::Value));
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
