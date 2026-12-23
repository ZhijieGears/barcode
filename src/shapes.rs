//! What a barcode is made of, and how it becomes a drawing.

use crate::draw::{ADVANCE, Drawing, Words};
use crate::error::Error;
use crate::linear::Linear;
use crate::look::{Look, Middle};
use crate::post::Post;
use crate::qr;

/// Rows one above the other, each of them bars; squares, if every row is one module high.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rows {
    pub columns: usize,
    /// Whether each module is dark, row after row.
    pub dark: Vec<bool>,
    /// How high each row is, in modules; empty: all of them one.
    pub high: Vec<f64>,
    /// The space it needs, on the left and right, and above and below, in modules.
    pub quiet: (f64, f64),
    /// Of a QR code, how much is corrected, 0 to 3: only these may have something in the middle.
    pub level: Option<usize>,
}

impl Rows {
    pub fn new(columns: usize, quiet: (f64, f64)) -> Self {
        Self {
            columns,
            quiet,
            ..Self::default()
        }
    }

    /// Puts a row below the others; what is shorter than they are is light at its end.
    pub fn add(&mut self, row: &[bool], high: f64) {
        self.dark.extend(row.iter().take(self.columns));
        self.high.push(high);
        self.dark.resize(self.high.len() * self.columns, false);
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Bars(Linear),
    Rows(Rows),
    Post(Post),
}

impl Shape {
    /// Rows all one module high.
    pub fn squares((columns, dark): (usize, Vec<bool>), quiet: f64, level: Option<usize>) -> Self {
        Self::Rows(Rows {
            columns,
            dark,
            high: Vec::new(),
            quiet: (quiet, quiet),
            level,
        })
    }

    /// As it is drawn, with modules of so many millimetres; `words` stand below rows.
    pub fn drawing(&self, words: Option<&str>, look: &Look, module: f64) -> Result<Drawing, Error> {
        let mut out = match self {
            Self::Bars(bars) => draw_bars(bars, look, module),
            Self::Rows(rows) => draw_rows(rows, words, look, module)?,
            Self::Post(post) => draw_post(post, look, module),
        };
        if look.middle != Middle::Nothing && !matches!(self, Self::Rows(_)) {
            return Err(Error::NoRoom);
        }
        if !look.title.is_empty() {
            write(&mut out, &look.title, true);
        }
        Ok(out)
    }
}

/// Runs of dark modules: where each begins, and how long it is.
fn runs(line: &[bool]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut at = 0;
    line.chunk_by(|a, b| a == b).filter_map(move |run| {
        let from = at;
        at += run.len();
        run.first()
            .is_some_and(|dark| *dark)
            .then_some((from, run.len()))
    })
}

/// What stands in the middle of a QR code, and the space for it.
fn put_middle(out: &mut Drawing, rows: &Rows, look: &Look) -> Result<(), Error> {
    if look.middle == Middle::Nothing {
        return Ok(());
    }
    let level = rows.level.ok_or(Error::NoRoom)?;
    let room = |part: usize| qr::room(rows.columns, level, part) as f64;
    let (x, y) = (out.width / 2.0, out.height / 2.0);
    // A square in the middle, so wide and so high.
    let at = |width: f64, height: f64| [x - width / 2.0, y - height / 2.0, width, height];
    if let Some(picture) = look.picture()? {
        let room = room(2);
        if room < 3.0 {
            return Err(Error::NoRoom);
        }
        out.over.push((at(room, room), false));
        // Half a module stays free around it.
        let (wide, high) = (picture.width as f64, picture.height as f64);
        let by = (room - 1.0) / wide.max(high);
        out.picture = Some((at(wide * by, high * by), picture));
    } else {
        // Of a code of 46 millimetres: a light square of 7, in it a dark one of 6 and the cross, as wide and as long as on the flag.
        let side = rows.columns as f64 / 46.0;
        // Its size is not ours to choose.
        if side * 7.0 > room(1) {
            return Err(Error::NoRoom);
        }
        for (width, height, dark) in [
            (7.0, 7.0, false),
            (6.0, 6.0, true),
            (7.0 / 6.0, 35.0 / 9.0, false),
            (35.0 / 9.0, 7.0 / 6.0, false),
        ] {
            out.over.push((at(width * side, height * side), dark));
        }
    }
    Ok(())
}

fn draw_rows(rows: &Rows, words: Option<&str>, look: &Look, module: f64) -> Result<Drawing, Error> {
    let (beside, above) = if look.quiet { rows.quiet } else { (0.0, 0.0) };
    // The lines between the rows stay as they are.
    let usual = |high: f64| if high > 1.0 { high } else { 0.0 };
    let bars: f64 = rows.high.iter().map(|h| usual(*h)).sum();
    let between: f64 = rows.high.iter().sum::<f64>() - bars;
    let by = match look.height {
        Some(mm) if bars > 0.0 => ((mm / module - between) / bars).max(1.0 / bars),
        _ => 1.0,
    };
    let mut out = Drawing {
        width: rows.columns as f64 + 2.0 * beside,
        height: above,
        ..Drawing::default()
    };
    for (y, row) in rows.dark.chunks(rows.columns.max(1)).enumerate() {
        let high = rows.high.get(y).copied().unwrap_or(1.0);
        let high = if high > 1.0 { high * by } else { high };
        for (x, long) in runs(row) {
            out.bars
                .push([x as f64 + beside, out.height, long as f64, high]);
        }
        out.height += high;
    }
    out.height += above;
    put_middle(&mut out, rows, look)?;
    if let Some(text) = words.filter(|_| look.words) {
        write(&mut out, text, false);
    }
    Ok(out)
}

fn draw_post(post: &Post, look: &Look, module: f64) -> Drawing {
    let (beside, above) = if look.quiet { post.quiet } else { (0.0, 0.0) };
    let usual = post.middle + 2.0 * post.reach;
    let by = look.height.map_or(1.0, |mm| mm / module / usual);
    let (middle, reach) = (post.middle * by, post.reach * by);
    let one = |(n, (up, down)): (usize, &(bool, bool))| {
        let top = if *up { 0.0 } else { reach };
        let below = if *down { reach } else { 0.0 };
        [
            beside + n as f64 * post.apart,
            above + top,
            1.0,
            reach - top + middle + below,
        ]
    };
    Drawing {
        width: (post.bars.len().max(1) - 1) as f64 * post.apart + 1.0 + 2.0 * beside,
        height: usual * by + 2.0 * above,
        bars: post.bars.iter().enumerate().map(one).collect(),
        ..Drawing::default()
    }
}

/// How high digits are, of their square.
const TALL: f64 = 0.73;

/// The square of a digit that is as wide as its seven modules.
const EM: f64 = 7.0 / ADVANCE;

/// Writes below a drawing or above it, in the middle: in letters ten modules high, smaller if it is too wide, in several lines if they would be too small.
fn write(drawing: &mut Drawing, text: &str, above: bool) {
    /// How far letters reach below their line.
    const DEEP: f64 = 0.22;
    /// The smallest letters that are still read well.
    const LEAST: f64 = 6.0;
    let wide = |lines: &[String]| lines.iter().map(|l| l.len()).max().unwrap_or(1).max(1);
    let size = |lines: &[String]| (drawing.width / (wide(lines) as f64 * ADVANCE)).min(10.0);
    let mut lines = vec![text.to_owned()];
    // A line ends after a word; before an element of GS1, or else after its number.
    let marks: &[char] = if above { &[' '] } else { &['(', ')'] };
    let room = (drawing.width / (LEAST * ADVANCE)) as usize;
    for mark in marks {
        if size(&lines) >= LEAST {
            break;
        }
        let old = std::mem::take(&mut lines);
        for piece in old.iter().flat_map(|l| split(l, *mark)) {
            match lines.last_mut() {
                Some(last) if last.len() + piece.trim_end().len() <= room => last.push_str(piece),
                _ => lines.push(piece.to_owned()),
            }
        }
    }
    lines
        .iter_mut()
        .for_each(|l| l.truncate(l.trim_end().len()));
    let em = size(&lines);
    let mut line = em * TALL;
    if above {
        // All that is there goes down.
        drawing.lower(line + (lines.len() - 1) as f64 * em + em * DEEP + 1.0);
    } else {
        line += drawing.height + 2.0;
        drawing.height = line + (lines.len() - 1) as f64 * em + em * DEEP;
    }
    for text in lines {
        let long = text.len() as f64 * ADVANCE * em;
        drawing.words.push(Words {
            x: (drawing.width - long) / 2.0,
            text,
            line,
            em,
        });
        line += em;
    }
}

/// Before each opening bracket, or behind each of the other marks.
fn split(text: &str, mark: char) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let from = usize::from(mark == '(');
        let end = rest.get(from..)?.find(mark).map_or(rest.len(), |n| n + 1);
        let (one, after) = rest.split_at_checked(end)?;
        rest = after;
        (!one.is_empty()).then_some(one)
    })
}

fn draw_bars(linear: &Linear, look: &Look, module: f64) -> Drawing {
    let wide = linear.bars.len() as f64;
    let high = match (look.height, linear.height) {
        (Some(mm), _) => (mm / module).max(1.0),
        (None, Some(modules)) => f64::from(modules),
        (None, None) => (wide * 0.15).max(50.0).round(),
    };
    let quiet = |n: u32| if look.quiet { f64::from(n) } else { 0.0 };
    let frame = f64::from(linear.frame);
    // What stands beside the bars needs its space in any case.
    let beside = |left: bool| {
        let over = linear
            .digits
            .iter()
            .map(|(_, x)| if left { 3.5 - x } else { x + 3.5 - wide });
        if look.words {
            over.fold(0.0, f64::max)
        } else {
            0.0
        }
    };
    let left = quiet(linear.quiet.0).max(beside(true)) + frame;
    let right = quiet(linear.quiet.1).max(beside(false)) + frame;
    let width = left + wide + right;
    let mut bars = Vec::new();
    let long = |at: usize| look.words && linear.long.iter().any(|r| r.contains(&at));
    // The digits beside goods stand above their bars.
    let down = if look.words { EM * TALL + 1.0 } else { 0.0 };
    for (x, run) in runs(&linear.bars) {
        let (from, to) = if linear.beside.is_some_and(|b| x >= b) {
            (
                down.min(high - 1.0),
                if look.words { high + 5.0 } else { high },
            )
        } else {
            (0.0, if long(x) { high + 5.0 } else { high })
        };
        bars.push([x as f64 + left, frame + from, run as f64, to - from]);
    }
    if frame > 0.0 {
        bars.push([0.0, 0.0, width, frame]);
        bars.push([0.0, frame + high, width, frame]);
        bars.push([0.0, frame, frame, high]);
        bars.push([width - frame, frame, frame, high]);
    }
    let mut out = Drawing {
        width,
        height: high + 2.0 * frame,
        bars,
        ..Drawing::default()
    };
    if look.words && linear.digits.is_empty() {
        write(&mut out, &linear.text, false);
    } else if look.words {
        let line = out.height + 1.0 + EM * TALL;
        for (digit, x) in &linear.digits {
            let above = linear.beside.is_some_and(|b| *x >= b as f64);
            out.words.push(Words {
                text: digit.to_string(),
                x: left + x - 3.5,
                line: if above { EM * TALL } else { line },
                em: EM,
            });
        }
        out.height = line + 1.0;
    }
    out.height = out.height.ceil();
    out
}
