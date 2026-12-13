use std::{fs::File, io::BufReader, time::Instant};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Counts live heap bytes and their peak, so each pass's heap use can be measured.
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() { let now = LIVE.fetch_add(l.size(), Relaxed) + l.size(); PEAK.fetch_max(now, Relaxed); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) }; LIVE.fetch_sub(l.size(), Relaxed); }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            if n > l.size() { let now = LIVE.fetch_add(n - l.size(), Relaxed) + n - l.size(); PEAK.fetch_max(now, Relaxed); }
            else { LIVE.fetch_sub(l.size() - n, Relaxed); }
        }
        q
    }
}
#[global_allocator]
static A: Counting = Counting;
fn kb(b: usize) -> f64 { b as f64 / 1024.0 }
use docspec_core::EventSource;
fn main() {
    let mut a = std::env::args().skip(1);
    let mode = a.next().unwrap();
    let path = a.next().unwrap();
    let t = Instant::now();
    if mode == "run" {
        use docspec_oxa_reader::{FirstPass, SecondPass};
        let first = match a.next().unwrap().as_str() {
            "struson" => FirstPass::Struson, "serde" => FirstPass::Serde, "jep" => FirstPass::JsonEventParser,
            "actson" => FirstPass::Actson, "scanner" => FirstPass::Scanner, x => panic!("{x}"),
        };
        let second = match a.next().unwrap().as_str() {
            "struson" => SecondPass::Struson, "jep" => SecondPass::JsonEventParser, "actson" => SecondPass::Actson, x => panic!("{x}"),
        };
        let base = LIVE.load(Relaxed);
        PEAK.store(base, Relaxed);
        let mut r = docspec_oxa_reader::OxaReader::with_passes(BufReader::new(File::open(&path).unwrap()), first, second).unwrap();
        let p1 = t.elapsed();
        // Pass 1 peak; what stays live afterwards is the recorded headers plus pass 2's reader.
        let peak1 = PEAK.load(Relaxed) - base;
        let kept = LIVE.load(Relaxed) - base;
        PEAK.store(LIVE.load(Relaxed), Relaxed);
        let mut n = 0u64;
        while let Some(e) = r.next_event().unwrap() { std::hint::black_box(e); n += 1; }
        let total = t.elapsed();
        let peak2 = PEAK.load(Relaxed) - base;
        println!("{:.3} {:.3} {:.3} {n} heap_peak_pass1={:.1}KB kept={:.1}KB heap_peak_pass2={:.1}KB", p1.as_secs_f64(), (total - p1).as_secs_f64(), total.as_secs_f64(), kb(peak1), kb(kept), kb(peak2));
        return;
    }
    if mode == "skip" {
        use struson::reader::{JsonReader, JsonStreamReader};
        let mut j = JsonStreamReader::new(BufReader::new(File::open(&path).unwrap()));
        j.skip_value().unwrap();
        println!("struson skip {:?}", t.elapsed());
        return;
    }
    if mode == "skip-nopath" {
        use struson::reader::{JsonReader, JsonStreamReader, ReaderSettings};
        let mut j = JsonStreamReader::new_custom(BufReader::new(File::open(&path).unwrap()), ReaderSettings { track_path: false, ..Default::default() });
        j.skip_value().unwrap();
        println!("struson skip no path {:?}", t.elapsed());
        return;
    }
    if mode == "ignored" {
        let _: serde::de::IgnoredAny = serde_json::from_reader(BufReader::new(File::open(&path).unwrap())).unwrap();
        println!("serde ignored {:?}", t.elapsed());
        return;
    }
    if mode == "slice" {
        let bytes = std::fs::read(&path).unwrap();
        let t = Instant::now();
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        std::hint::black_box(&v);
        println!("serde tree from slice {:?}", t.elapsed());
        return;
    }
    if mode.starts_with("mem-") {
        let bytes = std::fs::read(&path).unwrap();
        let fp = if mode == "mem-serde" { docspec_oxa_reader::FirstPass::Serde } else { docspec_oxa_reader::FirstPass::Struson };
        let t = Instant::now();
        let mut r = docspec_oxa_reader::OxaReader::with_first_pass(std::io::Cursor::new(bytes), fp).unwrap();
        let p1 = t.elapsed();
        while let Some(e) = r.next_event().unwrap() { std::hint::black_box(e); }
        println!("pass1 {p1:?}, total {:?}", t.elapsed());
        return;
    }
    if mode == "ignored-mem" {
        let bytes = std::fs::read(&path).unwrap();
        let t = Instant::now();
        let _: serde::de::IgnoredAny = serde_json::from_reader(std::io::Cursor::new(&bytes)).unwrap();
        println!("serde ignored mem-reader {:?}", t.elapsed());
        let t = Instant::now();
        let _: serde::de::IgnoredAny = serde_json::from_slice(&bytes).unwrap();
        println!("serde ignored slice {:?}", t.elapsed());
        return;
    }
    if mode == "tree" {
        let v: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&path).unwrap())).unwrap();
        std::hint::black_box(&v);
        println!("tree parsed in {:?}", t.elapsed());
    } else {
        let fp = if mode == "serde" { docspec_oxa_reader::FirstPass::Serde } else { docspec_oxa_reader::FirstPass::Struson };
        let mut r = docspec_oxa_reader::OxaReader::with_first_pass(BufReader::new(File::open(&path).unwrap()), fp).unwrap();
        let p1 = t.elapsed();
        println!("{r:?}");
        let mut n = 0u64;
        while let Some(e) = r.next_event().unwrap() { std::hint::black_box(e); n += 1; }
        println!("events {n}, pass1 {p1:?}, total {:?}", t.elapsed());
    }
}
