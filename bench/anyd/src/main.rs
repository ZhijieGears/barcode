use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            ALLOCATED.fetch_add(l.size(), Relaxed);
            LIVE.fetch_add(l.size() as isize, Relaxed);
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            ALLOCATED.fetch_add(l.size(), Relaxed);
            LIVE.fetch_add(l.size() as isize, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        LIVE.fetch_sub(l.size() as isize, Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            ALLOCATED.fetch_add(new, Relaxed);
            LIVE.fetch_add(new as isize - l.size() as isize, Relaxed);
        }
        q
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

struct Input {
    pix: Vec<u8>,
    width: usize,
    height: usize,
    partial: bool,
    want: String,
}

fn cpu_ns() -> u128 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes the timespec it is given.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    t.tv_sec as u128 * 1_000_000_000 + t.tv_nsec as u128
}

fn load(dir: &str, part: &str) -> Vec<Input> {
    let manifest = std::fs::read_to_string(format!("{dir}/manifest.tsv")).expect("manifest");
    let mut out = Vec::new();
    for line in manifest.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] != part {
            continue;
        }
        let want = (0..f[5].len() / 2).map(|i| u8::from_str_radix(&f[5][2 * i..2 * i + 2], 16).expect("hex")).collect();
        out.push(Input {
            pix: std::fs::read(format!("{dir}/{}", f[1])).expect("image"),
            width: f[2].parse().expect("width"),
            height: f[3].parse().expect("height"),
            partial: f[4] == "1",
            want: String::from_utf8(want).expect("want"),
        });
    }
    out
}

fn read(input: &Input) -> Vec<anyd::Symbol> {
    match anyd::image::GrayFrame::new(&input.pix, input.width, input.height) {
        Ok(frame) => anyd::pipeline::scan_image(&frame),
        Err(_) => Vec::new(),
    }
}

fn texts(symbols: &[anyd::Symbol]) -> Vec<String> {
    let mut out: Vec<String> = symbols
        .iter()
        .filter_map(|s| {
            let t = s.text()?;
            Some(if s.symbology == anyd::Symbology::UpcE && t.len() == 8 { upce_to_gtin13(&t) } else { t })
        })
        .map(|t| if t.len() == 12 && t.bytes().all(|b| b.is_ascii_digit()) { format!("0{t}") } else { t })
        .collect();
    out.sort();
    out
}

// GS1 General Specifications 24.0 figure 5.2.2.4.2-2, as bench/compare's upcEToGTIN13.
fn upce_to_gtin13(e: &str) -> String {
    let d = &e[1..7];
    let (mfr, item) = match d.as_bytes()[5] {
        b'0' | b'1' | b'2' => (format!("{}{}00", &d[0..2], &d[5..6]), format!("00{}", &d[2..5])),
        b'3' => (format!("{}00", &d[0..3]), format!("000{}", &d[3..5])),
        b'4' => (format!("{}0", &d[0..4]), format!("0000{}", &d[4..5])),
        _ => (d[0..5].to_string(), format!("0000{}", &d[5..6])),
    };
    format!("0{}{mfr}{item}{}", &e[0..1], &e[7..8])
}

fn passes(input: &Input, symbols: &[anyd::Symbol]) -> bool {
    let mut got = texts(symbols);
    if !input.partial {
        return got.join("\0") == input.want;
    }
    for w in input.want.split('\0') {
        match got.iter().position(|g| g == w) {
            Some(i) => {
                got.remove(i);
            }
            None => return false,
        }
    }
    true
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: anyd-read INPUTS-DIR PART");
        std::process::exit(2);
    }
    let count: usize = std::env::var("GEARBENCH_COUNT").ok().and_then(|c| c.parse().ok()).unwrap_or(1).max(1);
    let mem = std::env::var("GEARBENCH_MEM").is_ok_and(|m| m == "1");

    let inputs = load(&args[1], &args[2]);
    if inputs.is_empty() {
        eprintln!("no inputs for part {:?}", args[2]);
        std::process::exit(2);
    }
    let loaded = LIVE.load(Relaxed);
    let passed = inputs.iter().filter(|i| passes(i, &read(i))).count();
    if mem {
        println!("mem {}", (LIVE.load(Relaxed) - loaded).max(0));
    }
    let n = inputs.len() as u128;
    for _ in 0..count {
        let (a0, c0, t0) = (ALLOCATED.load(Relaxed), cpu_ns(), Instant::now());
        for i in &inputs {
            std::hint::black_box(read(i));
        }
        let ns = t0.elapsed().as_nanos();
        let (cpu, alloc) = (cpu_ns() - c0, ALLOCATED.load(Relaxed) - a0);
        println!("value {} {} {}", ns / n, cpu / n, alloc as u128 / n);
    }
    println!("cases {passed}/{}", inputs.len());
}
