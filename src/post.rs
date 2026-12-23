//! Barcodes of the post: bars that differ in how far they reach up and down.

use crate::error::Error;

/// How high the bars are, how far apart, and the space around them: in widths of a bar.
#[derive(Clone, Debug)]
pub(crate) struct Post {
    /// Whether each bar reaches up, and down.
    pub bars: Vec<(bool, bool)>,
    /// From the beginning of a bar to that of the next.
    pub apart: f64,
    /// The part all bars have, and how much further some reach.
    pub middle: f64,
    pub reach: f64,
    /// Beside them, and above and below.
    pub quiet: (f64, f64),
}

fn digits(text: &str) -> Result<(), Error> {
    match text.chars().position(|c| !c.is_ascii_digit()) {
        Some(n) => Err(Error::BadLetter(n)),
        None => Ok(()),
    }
}

/// Which of the 65 bars of the Intelligent Mail barcode a bit belongs to: USPS-B-3200, table 22. For each of ten characters its thirteen bits, the lowest first; from 65 on it is the part that reaches up.
const PLACES: [[u8; 13]; 10] = [
    [66, 5, 77, 15, 85, 94, 33, 39, 44, 112, 116, 120, 61],
    [86, 17, 103, 40, 75, 56, 118, 114, 71, 96, 1, 126, 25],
    [104, 34, 121, 51, 113, 6, 23, 81, 67, 62, 93, 43, 76],
    [111, 69, 99, 38, 29, 106, 14, 124, 84, 9, 64, 53, 87],
    [19, 105, 45, 65, 7, 115, 28, 60, 98, 79, 89, 36, 122],
    [50, 24, 83, 128, 55, 3, 108, 95, 27, 35, 46, 10, 70],
    [32, 101, 20, 8, 16, 48, 123, 78, 63, 90, 41, 68, 52],
    [59, 13, 0, 26, 102, 125, 74, 88, 49, 119, 18, 31, 109],
    [91, 110, 129, 58, 30, 11, 80, 42, 54, 4, 73, 21, 100],
    [127, 57, 117, 47, 107, 37, 97, 92, 22, 82, 12, 72, 2],
];

/// All numbers of 13 bits of which so many are set: those that are the same from behind last.
fn thirteen(set: u32) -> Vec<u16> {
    let (mut pairs, mut same) = (Vec::new(), Vec::new());
    for n in 0..1_u16 << 13 {
        let back = n.reverse_bits() >> 3;
        if n.count_ones() != set || back < n {
            continue;
        }
        if back == n {
            same.push(n);
        } else {
            pairs.extend([n, back]);
        }
    }
    pairs.extend(same.into_iter().rev());
    pairs
}

/// Mail in the USA: 20 digits that say who sends it and which piece it is, and the ZIP code with 5, 9 or 11 digits, or without one.
pub(crate) fn usps(text: &str) -> Result<Post, Error> {
    digits(text)?;
    if !matches!(text.len(), 20 | 25 | 29 | 31) {
        return Err(Error::BadLength);
    }
    // The second digit counts to 4 only.
    if text.get(1..2).is_some_and(|d| d > "4") {
        return Err(Error::BadLetter(1));
    }
    let (track, zip) = text.split_at_checked(20).unwrap_or_default();
    let mut value: u128 = zip.parse().unwrap_or(0);
    value += match zip.len() {
        0 => 0,
        5 => 1,
        9 => 100_001,
        _ => 1_000_100_001,
    };
    for (n, digit) in track.bytes().enumerate() {
        value = value * if n == 1 { 5 } else { 10 } + u128::from(digit - b'0');
    }
    // A check of 11 bits over the 102 bits.
    let mut check = 0x7FF_u16;
    for n in (0..102).rev() {
        let bit = (value >> n & 1) as u16 ^ check >> 10 & 1;
        check = (check << 1 & 0x7FF) ^ if bit == 1 { 0xF35 & 0x7FF } else { 0 };
    }
    let mut words = [0_usize; 10];
    for (n, word) in words.iter_mut().enumerate().rev() {
        let by = if n == 9 { 636 } else { 1365 };
        *word = (value % by) as usize;
        value /= by;
    }
    let [first, .., last] = &mut words;
    *last *= 2;
    *first += if check >> 10 == 1 { 659 } else { 0 };
    let table: Vec<u16> = thirteen(5).into_iter().chain(thirteen(2)).collect();
    let mut bars = vec![(false, false); 65];
    for (n, (word, places)) in words.iter().zip(&PLACES).enumerate() {
        let mut bits = table.get(*word).copied().unwrap_or(0);
        if check >> n & 1 == 1 {
            bits ^= 0x1FFF;
        }
        for (n, place) in places.iter().enumerate() {
            if bits >> n & 1 == 1
                && let Some(bar) = bars.get_mut(usize::from(place % 65))
            {
                if *place >= 65 {
                    bar.0 = true;
                } else {
                    bar.1 = true;
                }
            }
        }
    }
    Ok(Post {
        bars,
        apart: 2.25,
        middle: 2.4,
        reach: 2.5,
        quiet: (7.0, 2.0),
    })
}

/// Two of four, by the number they add up to with 4, 2, 1 and 0, where 4 and 2 count as nought.
const TWO: [[bool; 4]; 6] = [
    [false, false, true, true],
    [false, true, false, true],
    [false, true, true, false],
    [true, false, false, true],
    [true, false, true, false],
    [true, true, false, false],
];

/// A postcode and a delivery point in Great Britain (`check`), or an address in the Netherlands, KIX: digits and capital letters.
pub(crate) fn royal(text: &str, check: bool) -> Result<Post, Error> {
    let mut bars = Vec::new();
    let mut sums = (0, 0);
    let mut put = |(up, down): (usize, usize)| {
        let ups = TWO.get(up).copied().unwrap_or_default();
        let downs = TWO.get(down).copied().unwrap_or_default();
        bars.extend(ups.into_iter().zip(downs));
    };
    for (n, letter) in text.chars().enumerate() {
        let value = letter.to_digit(36).filter(|_| !letter.is_ascii_lowercase());
        let value = value.ok_or(Error::BadLetter(n))? as usize;
        put((value / 6, value % 6));
        sums = (sums.0 + value / 6 + 1, sums.1 + value % 6 + 1);
    }
    if text.len() > 50 {
        return Err(Error::TooLong);
    }
    if check {
        put(((sums.0 + 5) % 6, (sums.1 + 5) % 6));
        bars.insert(0, (true, false));
        bars.push((true, true));
    }
    Ok(Post {
        bars,
        apart: 2.25,
        middle: 2.5,
        reach: 3.75,
        quiet: (4.0, 4.0),
    })
}

/// Bars by number: 0 whole, 1 up, 2 down, 3 neither.
fn by_number(numbers: impl IntoIterator<Item = u8>) -> Vec<(bool, bool)> {
    let one = |n: u8| (n < 2, n == 0 || n == 2);
    numbers.into_iter().map(one).collect()
}

/// Letters of the barcode of Australia Post, in the order of what they are worth.
const AUSTRALIA: &str = "ABC DEF#GHIabcdeJKLfMNOgPQRhijklSTUmVWXnYZ0opqrs123t456u789vwxyz";

/// Reckoning with 64 numbers, as the barcode of Australia Post does.
fn times_64(mut a: u8, mut b: u8) -> u8 {
    let mut sum = 0;
    while b > 0 {
        if b & 1 == 1 {
            sum ^= a;
        }
        a <<= 1;
        if a >= 64 {
            a ^= 0x43;
        }
        b >>= 1;
    }
    sum
}

/// An address in Australia: its number of 8 digits, and behind it what the sender wants to know: up to 10 letters or digits, three bars each, or two for each digit where three do not fit.
pub(crate) fn australia(text: &str) -> Result<Post, Error> {
    let (address, own) = text.split_at_checked(8).ok_or(Error::BadLength)?;
    digits(address)?;
    let numbers = own.bytes().all(|b| b.is_ascii_digit());
    // Which form it is, how many bars there are for the own part, and whether they are the shorter digits.
    let (form, room, short) = match own.len() {
        0 => ("11", 1, false),
        1..=5 => ("59", 16, false),
        6..=8 if numbers => ("59", 16, true),
        6..=10 => ("62", 31, false),
        11..=15 if numbers => ("62", 31, true),
        _ => return Err(Error::TooLong),
    };
    let mut bars: Vec<u8> = Vec::new();
    let digit = |b: u8| [(b - b'0') / 3, (b - b'0') % 3];
    bars.extend(form.bytes().chain(address.bytes()).flat_map(digit));
    if short {
        bars.extend(own.bytes().flat_map(digit));
    } else {
        for (n, letter) in own.chars().enumerate() {
            let value = AUSTRALIA.chars().position(|c| c == letter);
            let value = value.ok_or(Error::BadLetter(n + 8))? as u8;
            bars.extend([value / 16, value / 4 % 4, value % 4]);
        }
    }
    bars.resize(20 + room, 3);
    // Four checks, each three bars.
    let threes = bars.as_chunks::<3>().0.iter();
    let data: Vec<u8> = threes.map(|[a, b, c]| a * 16 + b * 4 + c).collect();
    // (x + 2)(x + 4)(x + 8)(x + 16)
    let mut by = vec![1_u8];
    for root in [2, 4, 8, 16] {
        let mut next = by.clone();
        next.push(0);
        for (next, b) in next.iter_mut().skip(1).zip(&by) {
            *next ^= times_64(*b, root);
        }
        by = next;
    }
    let mut rest = [0_u8; 4];
    for value in data {
        let first = value ^ rest[0];
        rest = [rest[1], rest[2], rest[3], 0];
        for (rest, b) in rest.iter_mut().zip(by.iter().skip(1)) {
            *rest ^= times_64(first, *b);
        }
    }
    bars.extend(rest.into_iter().flat_map(|v| [v / 16, v / 4 % 4, v % 4]));
    let all = [1, 3].into_iter().chain(bars).chain([1, 3]);
    Ok(Post {
        bars: by_number(all),
        apart: 2.25,
        middle: 2.5,
        reach: 3.75,
        quiet: (12.0, 4.0),
    })
}

/// Bars of the characters of Japan Post, by what they are worth: digits, the hyphen, and eight that make letters.
const JAPAN: [[u8; 3]; 19] = [
    [0, 3, 3],
    [0, 0, 3],
    [0, 2, 1],
    [2, 0, 1],
    [0, 1, 2],
    [0, 3, 0],
    [2, 1, 0],
    [1, 0, 2],
    [1, 2, 0],
    [3, 0, 0],
    [3, 0, 3],
    [2, 1, 3],
    [2, 3, 1],
    [1, 2, 3],
    [3, 2, 1],
    [1, 3, 2],
    [3, 1, 2],
    [3, 3, 0],
    [0, 0, 0],
];

/// An address in Japan: the postcode of 7 digits without its hyphen, and the numbers of the address with theirs. What is longer than the 20 places is an error.
pub(crate) fn japan(text: &str) -> Result<Post, Error> {
    let mut values: Vec<usize> = Vec::new();
    for (n, letter) in text.chars().enumerate() {
        match letter {
            '0'..='9' => values.push(letter as usize - '0' as usize),
            '-' => values.push(10),
            'A'..='Z' => {
                let place = letter as usize - 'A' as usize;
                values.extend([11 + place / 10, place % 10]);
            }
            _ => return Err(Error::BadLetter(n)),
        }
    }
    if values.len() > 20 {
        return Err(Error::TooLong);
    }
    if text.len() < 7 || !text.bytes().take(7).all(|b| b.is_ascii_digit()) {
        return Err(Error::BadLength);
    }
    values.resize(20, 14);
    let sum: usize = values.iter().sum();
    values.push((19 - sum % 19) % 19);
    let one = |v: &usize| JAPAN.get(*v).copied().unwrap_or_default();
    let all = values.iter().flat_map(one);
    let all = [0, 2].into_iter().chain(all).chain([2, 0]);
    Ok(Post {
        bars: by_number(all),
        apart: 2.0,
        middle: 2.0,
        reach: 2.0,
        quiet: (4.0, 4.0),
    })
}
