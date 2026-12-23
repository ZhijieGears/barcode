//! Payments: transfers in euros, Swiss bills, and what shops show to be paid.

use super::{bad, line};
use crate::error::{Error, Wrong};
use crate::gs1::{iban, in_digits};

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
    pub(super) fn text(&self) -> Result<String, Error> {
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

    pub(super) fn read(text: &str) -> Result<Self, Error> {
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

/// What a wrong field of a [`Party`] is called: the party itself, and its fields in order.
type Names = [&'static str; 7];

const CREDITOR: Names = [
    "creditor",
    "creditor.name",
    "creditor.street",
    "creditor.house",
    "creditor.postcode",
    "creditor.town",
    "creditor.country",
];

const DEBTOR: Names = [
    "debtor",
    "debtor.name",
    "debtor.street",
    "debtor.house",
    "debtor.postcode",
    "debtor.town",
    "debtor.country",
];

/// Whether all letters are of those that Swiss bills may have.
fn swiss(name: &'static str, text: &str) -> Result<(), Error> {
    let known =
        |c: char| matches!(c, ' '..='~' | '\u{A0}'..='\u{17F}' | '\u{218}'..='\u{21B}' | '€');
    if text.chars().all(known) {
        Ok(())
    } else {
        Err(bad(name, Wrong::Letter))
    }
}

impl Party {
    /// `read`: letters that a bill should not have are no error in one that is there.
    fn check(&self, names: Names, read: bool) -> Result<[&str; 7], Error> {
        let [_, name, street, house, postcode, town, country] = names;
        for (name, text, least, most) in [
            (name, &self.name, 1, 70),
            (street, &self.street, 0, 70),
            (house, &self.house, 0, 16),
            (postcode, &self.postcode, 1, 16),
            (town, &self.town, 1, 35),
        ] {
            line(name, text, least, most)?;
            if !read {
                swiss(name, text)?;
            }
        }
        if self.country.len() != 2 {
            return Err(bad(country, Wrong::Length));
        }
        if !self.country.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(bad(country, Wrong::Letter));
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
        names: Names,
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
            "S" => all.check(names, true).map(|_| Some(all.clone())),
            "" if all == Self::default() => Ok(None),
            // Addresses in two lines ended in 2026.
            _ => Err(bad(names[0], Wrong::Value)),
        }
    }
}

impl Bill {
    /// The text; of one that is read, it is only checked what a bank would refuse.
    pub(super) fn text(&self, read: bool) -> Result<String, Error> {
        let iban = account(&self.iban)?;
        if iban.len() != 21 || !(iban.starts_with("CH") || iban.starts_with("LI")) {
            return Err(bad("iban", Wrong::Value));
        }
        let creditor = self.creditor.check(CREDITOR, read)?;
        let money = match self.cents {
            None => String::new(),
            Some(cents @ 0..=99_999_999_999) => amount(cents),
            Some(_) => return Err(bad("cents", Wrong::Value)),
        };
        if !matches!(self.currency.as_str(), "CHF" | "EUR") {
            return Err(bad("currency", Wrong::Value));
        }
        let debtor = match &self.debtor {
            Some(debtor) => debtor.check(DEBTOR, read)?,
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
            swiss("message", &self.message)?;
            swiss("billing", &self.billing)?;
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
                swiss("others", other)?;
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
        if text.chars().count() > 997 {
            return Err(Error::TooLong);
        }
        Ok(text)
    }

    pub(super) fn read(text: &str) -> Result<Self, Error> {
        let mut lines = text.lines();
        let head: Vec<&str> = lines.by_ref().take(3).collect();
        if !matches!(head.as_slice(), [_, "0200", "1"]) {
            return Err(Error::NoContent);
        }
        let iban = account(&next(&mut lines))?;
        let creditor = Party::read(CREDITOR, &mut lines)?;
        if lines.by_ref().take(7).any(|line| !line.is_empty()) {
            return Err(bad("creditor", Wrong::Twice));
        }
        let cents = match next(&mut lines).as_str() {
            "" => None,
            money => Some(cents(money).ok_or(bad("cents", Wrong::Value))?),
        };
        let currency = next(&mut lines);
        let debtor = Party::read(DEBTOR, &mut lines)?;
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

    pub(super) fn text(&self) -> Result<String, Error> {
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

    pub(super) fn read_all(text: &str) -> Result<Self, Error> {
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
