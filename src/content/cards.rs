//! People for the address book and events for the calendar: both are cards of lines, `NAME:value`.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;

use super::{bad, guarded, line, pairs, percent};
use crate::error::{Error, Wrong};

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
    pub(super) fn text(&self) -> Result<String, Error> {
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

    pub(super) fn read(text: &str) -> Result<Self, Error> {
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
    pub(super) fn read_short(rest: &str) -> Result<Self, Error> {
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
    pub(super) fn text(&self) -> Result<String, Error> {
        if self.title.trim().is_empty() {
            return Err(bad("title", Wrong::Length));
        }
        for (name, when) in [("start", Some(&self.start)), ("end", self.end.as_ref())] {
            if let Some(When::In(_, zone)) = when {
                let good = |b: u8| b.is_ascii_alphanumeric() || b"/_+- ".contains(&b);
                if zone.is_empty() || !zone.bytes().all(good) {
                    return Err(bad(name, Wrong::Letter));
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

    pub(super) fn read(text: &str) -> Result<Self, Error> {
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
