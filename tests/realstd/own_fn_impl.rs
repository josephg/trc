// Arrays through closures, iterators by value and what is dropped of them, in any order.
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static LOG: AtomicU64 = AtomicU64::new(0);
fn log(n: u64) { LOG.fetch_add(n * n + 1, Relaxed); }

struct Loud(u64);
impl Drop for Loud { fn drop(&mut self) { log(self.0); } }

fn numbers(a: [u64; 8]) -> [u32; 8] { a.map(|x| x as u32 * 3) }
fn louds(a: [u64; 5]) -> [Loud; 5] { a.map(Loud) }
fn back(a: [Loud; 5]) -> [u64; 5] { a.map(|l| l.0 + 1) }

fn stops(n: u64) -> bool {
    std::panic::catch_unwind(|| {
        louds([1, 2, 3, 4, 5]).map(|l| if l.0 == n { panic!("at {n}") } else { Loud(l.0 * 100) }).len()
    }).is_err()
}

fn part(a: [Loud; 5], n: usize) -> u64 { let mut s = 0; for l in a.into_iter().take(n) { s = s * 10 + l.0; } s }

fn cases(s: &str) -> String { s.chars().flat_map(|c| c.to_lowercase()).chain(s.chars().flat_map(|c| c.to_uppercase())).collect() }

struct Holder { it: std::array::IntoIter<u8, 4>, tail: Loud }
fn moved_out(h: Holder, all: bool) -> u32 { let it = h.it; if all { drop(h.tail); } it.map(|b| b as u32).sum() }

fn main() {
    println!("{:?}", numbers(black_box([1, 2, 3, 4, 5, 6, 7, 8])));
    println!("{:?} {}", back(louds(black_box([5, 4, 3, 2, 1]))), LOG.load(Relaxed));
    let last = if cfg!(target_family = "wasm") { 1 } else { 7 };
    for n in 0..last { println!("{n} {} {}", stops(n), LOG.load(Relaxed)); }
    for n in 0..6 { println!("{} {}", part(louds([9, 8, 7, 6, 5]), n), LOG.load(Relaxed)); }
    println!("{}", cases(black_box("Straße ΑΣ İ x")));
    for all in [true, false] { println!("{} {}", moved_out(Holder { it: black_box([1, 2, 3, 4]).into_iter(), tail: Loud(7) }, all), LOG.load(Relaxed)); }
    println!("{:?}", std::array::from_fn::<_, 6, _>(|i| i * i).map(|x| x.to_string()));
}
