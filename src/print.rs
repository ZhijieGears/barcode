//! The languages of printers.

use std::io::Write as _;

use crate::epc::Epc;
use crate::error::Error;
use crate::label::Label;

/// What a graphic field of ZPL holds at most, in bytes.
const FIELD: usize = 99_999;

/// More rows of white than these make two pictures shorter than one, where it is not packed.
const APART: usize = 8;

/// What is between the labels on a roll.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Paper {
    /// As the printer is set, or found out itself.
    #[default]
    AsSet,
    /// Labels with so many millimetres between them, 2 or 3 mostly.
    Gap(f64),
    /// Paper with a black mark on the back, so many millimetres high.
    Mark(f64),
    /// Paper without an end.
    Endless,
}

/// What a label printer does behind a label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum After {
    /// As the printer is set.
    #[default]
    AsSet,
    /// Moves on, so that it can be torn off.
    Tear,
    /// Peels it from its paper, and waits until it is taken.
    Peel,
    /// Cuts.
    Cut,
}

/// How a label printer prints. What is `None` or `AsSet` stays as the printer has it; anything else stays so in most printers for the labels that follow.
#[derive(Clone, Debug, PartialEq)]
pub struct Print {
    /// How many alike.
    pub copies: u32,
    /// What is between the labels.
    pub paper: Paper,
    /// How dark, in percent of what the printer can. Too dark makes thin bars run together, too light tears them: try it, 40 to 60 mostly.
    pub dark: Option<u8>,
    /// How fast, in inches a second, 1 to 14. EPL has no number that means the same everywhere: there it is `cannot`.
    pub speed: Option<u8>,
    /// What happens behind each label. In EPL that is a setting of the printer: `cannot`.
    pub after: After,
    /// Turned by half: the end that came last comes first.
    pub turned: bool,
    /// Written into the tag in the label, by RFID printers that know ZPL; the others `cannot`. All copies get the same.
    pub tag: Option<Epc>,
}

impl Default for Print {
    fn default() -> Self {
        Self {
            copies: 1,
            paper: Paper::AsSet,
            dark: None,
            speed: None,
            after: After::AsSet,
            turned: false,
            tag: None,
        }
    }
}

impl Print {
    fn check(&self, copies: u32) -> Result<(), Error> {
        let high = match self.paper {
            Paper::Gap(high) | Paper::Mark(high) => high,
            _ => 1.0,
        };
        let good = (1..=copies).contains(&self.copies)
            && high > 0.0
            && high <= 100.0
            && self.dark.is_none_or(|d| d <= 100)
            && self.speed.is_none_or(|s| (1..=14).contains(&s));
        if good { Ok(()) } else { Err(Error::BadSize) }
    }

    /// How dark, in steps of the printer up to this one.
    fn steps(&self, most: u32) -> Option<u32> {
        self.dark.map(|dark| (u32::from(dark) * most + 50) / 100)
    }
}

/// How a receipt printer prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Receipt {
    /// Moves on until the end is past the knife, and cuts but for a thin bridge.
    pub cut: bool,
    /// Opens the drawer for cash before it prints: 1 the first, which most have alone, 2 the second, 0 none.
    pub drawer: u8,
    /// Beeps so many times behind it, up to 9: for printers in kitchens. Not those of Epson, which are set for it.
    pub beeps: u8,
}

/// A part of the label with something black on it.
struct Piece {
    top: usize,
    height: usize,
    /// In bytes.
    left: usize,
    width: usize,
}

impl Label {
    fn rows(&self) -> std::slice::Chunks<'_, u8> {
        self.dots.chunks(self.row)
    }

    /// What there is to send: white edges and bands higher than `apart` rows are left out, and none has more than so many bytes.
    fn pieces(&self, apart: usize, most: usize) -> Vec<Piece> {
        let mut out: Vec<Piece> = Vec::new();
        for (y, row) in self.rows().enumerate() {
            let Some(from) = row.iter().position(|b| *b != 0) else {
                continue;
            };
            let to = row.iter().rposition(|b| *b != 0).unwrap_or(from) + 1;
            if let Some(last) = out.last_mut() {
                let height = y + 1 - last.top;
                let left = last.left.min(from);
                let width = to.max(last.left + last.width) - left;
                if height - last.height <= apart && height * width <= most {
                    (last.height, last.left, last.width) = (height, left, width);
                    continue;
                }
            }
            out.push(Piece {
                top: y,
                height: 1,
                left: from,
                width: to - from,
            });
        }
        out
    }

    fn part(&self, piece: &Piece) -> impl Iterator<Item = &[u8]> {
        let (left, width) = (piece.left, piece.width);
        let rows = self.rows().skip(piece.top).take(piece.height);
        rows.map(move |row| row.get(left..left + width).unwrap_or_default())
    }

    /// For label printers that know ZPL: Zebra, and most others in one of their modes. Send it as it is, to port 9100 for one.
    pub fn zpl(&self, print: &Print) -> Result<Vec<u8>, Error> {
        print.check(99_999_999)?;
        // Writing to memory does not fail.
        let mut out = Vec::new();
        if let Some(dark) = print.steps(30) {
            let _ = writeln!(out, "~SD{dark:02}");
        }
        let _ = write!(out, "^XA^PW{}^LL{}^LH0,0^LS0", self.width, self.height);
        let _ = write!(out, "^PO{}", if print.turned { 'I' } else { 'N' });
        out.extend_from_slice(match print.paper {
            Paper::AsSet => b"",
            Paper::Gap(_) => b"^MNY",
            Paper::Mark(_) => b"^MNM",
            Paper::Endless => b"^MNN",
        });
        out.extend_from_slice(match print.after {
            After::AsSet => b"",
            After::Tear => b"^MMT",
            After::Peel => b"^MMP",
            After::Cut => b"^MMC",
        });
        if let Some(speed) = print.speed {
            let _ = write!(out, "^PR{speed}");
        }
        out.push(b'\n');
        if let Some(tag) = &print.tag {
            // 12 bytes are the usual ones; for more the tag has to be told how many there are, which newer printers do.
            let bank = if tag.bytes().len() == 12 { "" } else { ",,,A" };
            let _ = writeln!(out, "^RS8^RFW,H{bank}^FD{}^FS", tag.hex());
        }
        // White is packed to nothing: one picture is the shortest.
        for piece in self.pieces(usize::MAX, FIELD) {
            let (wide, bytes) = (piece.width, piece.width * piece.height);
            let left = piece.left * 8;
            let _ = write!(out, "^FO{left},{}^GFA,{bytes},{bytes},{wide},", piece.top);
            let mut before: &[u8] = &[];
            for row in self.part(&piece) {
                // The same as the row above.
                if row == before {
                    out.push(b':');
                    continue;
                }
                hex(&mut out, row);
                before = row;
            }
            out.extend_from_slice(b"^FS\n");
        }
        let _ = writeln!(out, "^PQ{}^XZ", print.copies);
        Ok(out)
    }

    /// For label printers that know TSPL: TSC, and many made in China.
    pub fn tspl(&self, print: &Print) -> Result<Vec<u8>, Error> {
        print.check(999_999_999)?;
        if print.tag.is_some() {
            return Err(Error::Cannot("tag"));
        }
        let (wide, high) = self.size();
        let mut out = format!("SIZE {wide:.2} mm,{high:.2} mm\r\n").into_bytes();
        let _ = match print.paper {
            Paper::AsSet => Ok(()),
            Paper::Gap(high) => write!(out, "GAP {high:.2} mm,0 mm\r\n"),
            Paper::Mark(high) => write!(out, "BLINE {high:.2} mm,0 mm\r\n"),
            Paper::Endless => write!(out, "GAP 0,0\r\n"),
        };
        // One way excludes the others.
        out.extend_from_slice(match print.after {
            After::AsSet => b"",
            After::Tear => b"SET CUTTER OFF\r\nSET PEEL OFF\r\nSET TEAR ON\r\n",
            After::Peel => b"SET CUTTER OFF\r\nSET TEAR OFF\r\nSET PEEL ON\r\n",
            After::Cut => b"SET PEEL OFF\r\nSET TEAR OFF\r\nSET CUTTER 1\r\n",
        });
        if let Some(dark) = print.steps(15) {
            let _ = write!(out, "DENSITY {dark}\r\n");
        }
        if let Some(speed) = print.speed {
            let _ = write!(out, "SPEED {speed}\r\n");
        }
        let turned = u8::from(!print.turned);
        let _ = write!(out, "DIRECTION {turned}\r\nREFERENCE 0,0\r\nCLS\r\n");
        for piece in self.pieces(APART, FIELD) {
            let (top, left) = (piece.top, piece.left * 8);
            let _ = write!(
                out,
                "BITMAP {left},{top},{},{},0,",
                piece.width, piece.height
            );
            for row in self.part(&piece) {
                // 0 is black there.
                out.extend(row.iter().map(|b| !b));
            }
            out.extend_from_slice(b"\r\n");
        }
        let _ = write!(out, "PRINT 1,{}\r\n", print.copies);
        Ok(out)
    }

    /// For older label printers that know EPL2: Eltron, the small ones of Zebra, and what was made to replace them.
    pub fn epl(&self, print: &Print) -> Result<Vec<u8>, Error> {
        print.check(65_535)?;
        for (asked, name) in [
            (print.tag.is_some(), "tag"),
            (print.speed.is_some(), "speed"),
            (print.after != After::AsSet, "after"),
        ] {
            if asked {
                return Err(Error::Cannot(name));
            }
        }
        let dots = |mm: f64| (mm * f64::from(self.dpi) / 25.4).round();
        // What was left unfinished ends; the memory for the picture is emptied.
        let mut out = format!("\nN\nq{}\n", self.width).into_bytes();
        let high = self.height;
        let _ = match print.paper {
            Paper::AsSet => Ok(()),
            Paper::Gap(gap) => writeln!(out, "Q{high},{}", dots(gap)),
            Paper::Mark(mark) => writeln!(out, "Q{high},B{},0", dots(mark)),
            Paper::Endless => writeln!(out, "Q{high},0"),
        };
        if let Some(dark) = print.steps(15) {
            let _ = writeln!(out, "D{dark}");
        }
        let _ = writeln!(out, "Z{}", if print.turned { 'B' } else { 'T' });
        for piece in self.pieces(APART, FIELD) {
            let (top, left) = (piece.top, piece.left * 8);
            let _ = write!(out, "GW{left},{top},{},{},", piece.width, piece.height);
            for row in self.part(&piece) {
                out.extend(row.iter().map(|b| !b));
            }
            out.push(b'\n');
        }
        let _ = writeln!(out, "P{}", print.copies);
        Ok(out)
    }

    /// For receipt printers, which know ESC/POS.
    pub fn escpos(&self, print: &Receipt) -> Result<Vec<u8>, Error> {
        if print.drawer > 2 || print.beeps > 9 {
            return Err(Error::BadSize);
        }
        let mut out = b"\x1B@".to_vec();
        if print.drawer > 0 {
            // 50 thousandths of a second on, 500 off.
            out.extend_from_slice(&[0x1B, b'p', print.drawer - 1, 25, 250]);
        }
        // Few rows at once: small printers keep no more.
        const ROWS: usize = 128;
        let mut put = |rows: &[&[u8]]| {
            let wide = |row: &&[u8]| row.iter().rposition(|b| *b != 0).map_or(1, |n| n + 1);
            // White needs one byte a row.
            let width = rows.iter().map(wide).max().unwrap_or(1);
            out.extend_from_slice(b"\x1Dv0\0");
            out.extend_from_slice(&(width as u16).to_le_bytes());
            out.extend_from_slice(&(rows.len() as u16).to_le_bytes());
            for row in rows {
                out.extend_from_slice(row.get(..width).unwrap_or_default());
            }
        };
        let rows: Vec<&[u8]> = self.rows().collect();
        let mut from = 0;
        for piece in self.pieces(APART, usize::MAX) {
            let white = rows.get(from..piece.top).unwrap_or_default();
            white.chunks(ROWS).for_each(&mut put);
            from = piece.top + piece.height;
            let black = rows.get(piece.top..from).unwrap_or_default();
            black.chunks(ROWS).for_each(&mut put);
        }
        let white = rows.get(from..).unwrap_or_default();
        white.chunks(ROWS).for_each(&mut put);
        if print.cut {
            out.extend_from_slice(b"\x1DVB\0");
        }
        if print.beeps > 0 {
            // Each 200 thousandths of a second.
            out.extend_from_slice(&[0x1B, b'B', print.beeps, 4]);
        }
        Ok(out)
    }
}

/// How a printer is, by what it answers when it is asked. Send the question, `ASK_ZPL`, `ASK_TSPL` or `ASK_ESCPOS`, on the connection the labels go by, read what comes back, and give it to the function for the language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct State {
    /// It has no paper.
    pub no_paper: bool,
    /// The roll is near its end. Receipt printers with a sensor for it only.
    pub little_paper: bool,
    /// It has no ribbon. Label printers only.
    pub no_ribbon: bool,
    /// Its cover or its head is open.
    pub open: bool,
    /// Somebody pressed its button for a pause, or it paused itself.
    pub paused: bool,
    /// The paper, or the knife, is stuck.
    pub stuck: bool,
    /// It is too hot, or too cold, and goes on by itself later.
    pub heat: bool,
    /// It is printing, or takes no more at the moment.
    pub busy: bool,
    /// It waits until the label is taken off.
    pub waiting: bool,
    /// It does not print for another reason: a fault, or somebody presses its button.
    pub fault: bool,
    /// How many labels of the last lot are still to come. ZPL only.
    pub left: u32,
}

impl State {
    /// Asks a printer that knows ZPL.
    pub const ASK_ZPL: &[u8] = b"~HS\r\n";
    /// Asks a printer that knows TSPL: it answers with one byte, even if it cannot print.
    pub const ASK_TSPL: &[u8] = b"\x1B!?";
    /// Asks a receipt printer that knows ESC/POS: it answers with four bytes, even if it cannot print.
    pub const ASK_ESCPOS: &[u8] = b"\x10\x04\x01\x10\x04\x02\x10\x04\x03\x10\x04\x04";

    /// Whether it prints what is sent now, without anybody going there. While it is busy it does so later.
    pub fn is_ready(&self) -> bool {
        !(self.no_paper || self.no_ribbon || self.open || self.paused || self.stuck || self.fault)
    }

    /// The answer to `ASK_ZPL`: three lines, between the control characters 2 and 3. The third may be missing.
    pub fn of_zpl(answer: &[u8]) -> Result<Self, Error> {
        let lines = answer.split(|b| *b == 2).skip(1);
        let lines: Option<Vec<Vec<&str>>> = lines
            .map(|line| {
                let line = line.split(|b| *b == 3).next()?;
                Some(
                    std::str::from_utf8(line)
                        .ok()?
                        .split(',')
                        .map(str::trim)
                        .collect(),
                )
            })
            .collect();
        let lines = lines.ok_or(Error::BadAnswer)?;
        let [first, second, ..] = lines.as_slice() else {
            return Err(Error::BadAnswer);
        };
        if first.len() < 12 || second.len() < 9 {
            return Err(Error::BadAnswer);
        }
        let number = |line: &[&str], n: usize| {
            line.get(n)
                .and_then(|n| n.parse::<u32>().ok())
                .ok_or(Error::BadAnswer)
        };
        let is = |line: &[&str], n: usize| Ok(number(line, n)? != 0);
        Ok(Self {
            no_paper: is(first, 1)?,
            little_paper: false,
            no_ribbon: is(second, 3)?,
            open: is(second, 2)?,
            paused: is(first, 2)?,
            stuck: false,
            heat: is(first, 10)? || is(first, 11)?,
            busy: is(first, 5)? || number(first, 4)? > 0 || number(second, 8)? > 0,
            waiting: is(second, 7)?,
            // What it was set to is lost.
            fault: is(first, 9)?,
            left: number(second, 8)?,
        })
    }

    /// The answer to `ASK_TSPL`: one byte.
    pub fn of_tspl(answer: &[u8]) -> Result<Self, Error> {
        let [byte] = answer else {
            return Err(Error::BadAnswer);
        };
        let is = |bit: u8| byte >> bit & 1 == 1;
        Ok(Self {
            open: is(0),
            stuck: is(1),
            no_paper: is(2),
            no_ribbon: is(3),
            paused: is(4),
            busy: is(5),
            // The seventh bit has no meaning everywhere: whatever it is, it is said.
            fault: is(6) || is(7),
            ..Self::default()
        })
    }

    /// The answer to `ASK_ESCPOS`: four bytes.
    pub fn of_escpos(answer: &[u8]) -> Result<Self, Error> {
        let [printer, offline, fault, paper] = answer else {
            return Err(Error::BadAnswer);
        };
        // Some bits are always the same.
        if answer.iter().any(|byte| byte & 0x93 != 0x12) {
            return Err(Error::BadAnswer);
        }
        let is = |byte: &u8, bits: u8| byte & bits != 0;
        let mut all = Self {
            open: is(offline, 0x04),
            no_paper: is(offline, 0x20) || is(paper, 0x60),
            little_paper: is(paper, 0x0C),
            stuck: is(fault, 0x08),
            heat: is(fault, 0x40),
            fault: is(fault, 0x20),
            ..Self::default()
        };
        // It says that it does not print, and nothing of why.
        all.fault |= is(printer, 0x08) && !all.heat && all.is_ready();
        Ok(all)
    }
}

/// A row in hexadecimal digits, with ZPL's short forms: G to Y are 1 to 19 times the next digit, g to z 20 to 400 times; a comma is white to the end, ! black.
fn hex(out: &mut Vec<u8>, row: &[u8]) {
    let digit = |n: usize| {
        row.get(n / 2)
            .map(|b| if n.is_multiple_of(2) { b >> 4 } else { b & 15 })
    };
    let count = row.len() * 2;
    let mut at = 0;
    while let Some(now) = digit(at) {
        let mut long = 1;
        while digit(at + long) == Some(now) {
            long += 1;
        }
        at += long;
        if at == count && (now == 0 || now == 15) {
            out.push(if now == 0 { b',' } else { b'!' });
            return;
        }
        let letter = b"0123456789ABCDEF"
            .get(usize::from(now))
            .copied()
            .unwrap_or(b'0');
        while long > 0 {
            if long < 3 {
                out.extend(std::iter::repeat_n(letter, long));
                break;
            }
            let much = long.min(419);
            if much >= 20 {
                out.push(b'f' + (much / 20) as u8);
            }
            if !much.is_multiple_of(20) {
                out.push(b'F' + (much % 20) as u8);
            }
            out.push(letter);
            long -= much;
        }
    }
}
