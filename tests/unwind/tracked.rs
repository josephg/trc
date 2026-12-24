// Fns with `#[track_caller]` take in others that tell their own places, and the other way round.
use std::panic::{self, Location};

static mut SEEN: Vec<String> = vec![];
fn seen() -> &'static mut Vec<String> { unsafe { &mut *std::ptr::addr_of_mut!(SEEN) } }

fn plain(v: &[u32], i: usize) -> u32 { v[i] + 1 }
fn divides(a: u32, b: u32) -> u32 { a / b }
#[track_caller] fn asks() -> u32 { Location::caller().line() }
#[track_caller] fn asks_through() -> (u32, u32) { (asks(), Location::caller().line()) }
fn own_line() -> u32 { asks() }
#[track_caller] fn mixed(v: &[u32], i: usize, o: Option<u32>) -> u32 { let x = plain(v, i); let y = o.unwrap(); divides(x, y) + v[y as usize] }
fn between(v: &[u32], i: usize, o: Option<u32>) -> u32 { mixed(v, i, o) * 2 }
#[track_caller] fn outer(v: &[u32], i: usize, o: Option<u32>) -> (u32, u32) { let a = between(v, i, o); let b = mixed(v, i, o); (a, b) }
#[track_caller] fn lines() -> (u32, u32, (u32, u32)) { (own_line(), asks(), asks_through()) }
#[track_caller] fn first(v: &[u32]) -> u32 { let a = v[0]; plain(v, a as usize) }
struct At(u32);
impl At { #[track_caller] fn get(&self, v: &[u32]) -> u32 { if self.0 > 5 { panic!("too large: {}", self.0) } divides(plain(v, self.0 as usize), self.0) } }
fn powers(n: u64) -> (bool, bool, bool) { (n.is_power_of_two(), (n as u32).is_power_of_two(), n.count_ones() != 1) }

fn tries(name: &str, f: impl Fn() -> u32 + panic::UnwindSafe) {
    let r = panic::catch_unwind(f);
    println!("{name}: {:?} {}", r.ok(), std::mem::take(seen()).join("; "));
}

fn main() {
    panic::set_hook(Box::new(|i| {
        let l = i.location().unwrap();
        let m = i.payload().downcast_ref::<String>().cloned().or(i.payload().downcast_ref::<&str>().map(|s| s.to_string()));
        seen().push(format!("{}:{} {:?}", l.line(), l.column(), m));
    }));
    let v = [1, 2, 0, 4];
    tries("mixed", || mixed(&v, 1, Some(1)));
    tries("index in plain", || mixed(&v, 9, Some(1)));
    tries("unwrap", || mixed(&v, 1, None));
    tries("division", || mixed(&v, 1, Some(0)));
    tries("index", || mixed(&v, 1, Some(7)));
    for (i, o) in [(9, Some(1)), (0, None), (0, Some(0)), (0, Some(7)), (0, Some(3))] { tries("between", || between(&v, i, o)); tries("outer", || outer(&v, i, o).1); }
    tries("first", || first(&v));
    tries("first of none", || first(&v[4..]));
    tries("first too far", || first(&v[3..]));
    for i in [0, 1, 4, 6] { tries("get", || At(i).get(&v)); }
    let p: fn(&[u32], usize, Option<u32>) -> u32 = std::hint::black_box(mixed);
    tries("through a pointer, unwrap", || p(&v, 1, None));
    tries("through a pointer, plain", || p(&v, 9, None));
    let q: fn() -> (u32, u32, (u32, u32)) = std::hint::black_box(lines);
    println!("{:?} {:?} {:?}", lines(), q(), asks_through());
    for n in [0, 1, 2, 3, 4, 6, 7, 8, 1 << 31, 1 << 32, 1 << 63, 3 << 62, u64::MAX, u64::MAX - 1, (1 << 32) + 1, (1 << 40) + 6] { print!("{:?} ", powers(std::hint::black_box(n))); }
    println!("{} {}", (std::hint::black_box(64usize)).is_power_of_two(), std::hint::black_box(12i64).count_ones() == 1);
}
