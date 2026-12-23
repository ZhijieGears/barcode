//! What lets a barcode be read though parts of it are lost: the correction of Reed and Solomon.

/// Reckoning with as many numbers as so many bits have.
#[derive(Debug)]
pub(crate) struct Field {
    /// Powers of 2, twice one after the other.
    power: Vec<u16>,
    log: Vec<u16>,
    first: usize,
}

impl Field {
    /// `polynomial` says what the highest power becomes; the correction begins with the power `first` of 2.
    pub fn new(bits: u32, polynomial: usize, first: usize) -> Self {
        let size = 1_usize << bits;
        let mut power = Vec::with_capacity(size * 2);
        let mut log = vec![0; size];
        let mut value = 1;
        for n in 0..size - 1 {
            power.push(value as u16);
            if let Some(log) = log.get_mut(value) {
                *log = n as u16;
            }
            value <<= 1;
            if value >= size {
                value ^= polynomial;
            }
        }
        power.extend_from_within(..);
        Self { power, log, first }
    }

    fn log(&self, n: u16) -> usize {
        self.log.get(usize::from(n)).copied().map_or(0, usize::from)
    }

    fn times(&self, a: u16, b: u16) -> u16 {
        if a == 0 || b == 0 {
            return 0;
        }
        let at = self.log(a) + self.log(b);
        self.power.get(at).copied().unwrap_or(0)
    }

    /// What so many correcting numbers are made with: the logarithms of the polynomial, without its first, which is 1.
    pub fn by(&self, count: usize) -> Vec<u16> {
        let mut all = vec![1_u16];
        let powers = self.power.iter().cycle().skip(self.first);
        for root in powers.take(count) {
            let mut next = all.clone();
            next.push(0);
            for (next, coefficient) in next.iter_mut().skip(1).zip(&all) {
                *next ^= self.times(*coefficient, *root);
            }
            all = next;
        }
        all.iter().skip(1).map(|n| self.log(*n) as u16).collect()
    }

    /// The numbers that correct these, by what [`Field::by`] gave.
    pub fn correction(&self, data: impl IntoIterator<Item = u16>, by: &[u16]) -> Vec<u16> {
        let mut rest = vec![0_u16; by.len()];
        for value in data {
            let first = value ^ rest.first().copied().unwrap_or(0);
            rest.rotate_left(1);
            if let Some(last) = rest.last_mut() {
                *last = 0;
            }
            if first == 0 {
                continue;
            }
            // No coefficient is ever 0.
            let powers = self.power.get(self.log(first)..).unwrap_or_default();
            for (rest, by) in rest.iter_mut().zip(by) {
                *rest ^= powers.get(usize::from(*by)).copied().unwrap_or(0);
            }
        }
        rest
    }
}
