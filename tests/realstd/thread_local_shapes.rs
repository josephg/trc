// What copies of thread locals begin with: zeros, pointers, large and aligned values. Those of each thread are its own, and one keeps its address.
#![feature(thread_local)]
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hint::black_box;

static BEHIND: [u32; 3] = [7, 8, 9];
#[repr(align(32))]
struct Wide([u8; 40]);
#[thread_local]
static BLANK: Cell<u64> = Cell::new(0);
#[thread_local]
static LARGE: Cell<[u8; 9000]> = Cell::new([0; 9000]);
#[thread_local]
static LIST: Cell<&'static [u32]> = Cell::new(&BEHIND);
#[thread_local]
static WORDS: [&str; 3] = ["one", "two", "three"];
#[thread_local]
static WIDE: RefCell<Wide> = RefCell::new(Wide([3; 40]));
#[thread_local]
static CALL: Cell<fn(u32) -> u32> = Cell::new(twice);
#[thread_local]
static LAST: Cell<u8> = Cell::new(5);

fn twice(x: u32) -> u32 { x * 2 }
fn thrice(x: u32) -> u32 { x * 3 }

thread_local! {
    static SEEN: RefCell<HashMap<u32, String>> = RefCell::new(HashMap::new());
    static NUMBER: Cell<u32> = const { Cell::new(1) };
}

// Many values are in registers when the address is asked for.
#[inline(never)]
fn among(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, x: f64, y: f64) -> (u64, f64) {
    let z = x * y;
    BLANK.set(BLANK.get() + a);
    let n = NUMBER.get();
    NUMBER.set(n + b as u32);
    LAST.set(LAST.get().wrapping_add(c as u8));
    (a ^ b << 1 ^ c << 2 ^ d << 3 ^ e << 4 ^ f << 5 ^ (n as u64) << 9, z + x - y)
}

fn sum_of_loop(n: u32) -> u32 {
    let mut s = 0;
    for i in 0..n {
        NUMBER.with(|x| x.set(x.get() ^ i));
        s += CALL.get()(i) + NUMBER.get();
    }
    s
}

fn all(n: u8) -> String {
    let mut l = LARGE.get();
    l[n as usize] = n;
    l[8999] += 1;
    LARGE.set(l);
    let of = among(n as u64, 2, 3, 4, 5, 6, 1.5, black_box(2.5));
    if n % 2 == 1 { CALL.set(thrice); LIST.set(&BEHIND[1..]); }
    WIDE.borrow_mut().0[n as usize % 40] += n;
    SEEN.with(|s| s.borrow_mut().insert(n as u32, format!("{:?}", LIST.get())));
    let seen = SEEN.with(|s| { let s = s.borrow(); let mut l: Vec<_> = s.iter().map(|x| format!("{x:?}")).collect(); l.sort(); l.join(",") });
    let wide = WIDE.borrow();
    let r = format!("{n} {of:?} {} {} {} {:?} {} {seen} {} {}", LARGE.get().iter().map(|x| *x as u32).sum::<u32>(), BLANK.get(), WORDS[n as usize % 3], &wide.0[..8], &wide.0 as *const _ as usize % 16, LAST.get(), sum_of_loop(n as u32));
    r
}

fn main() {
    println!("{}", all(1));
    println!("{}", all(2));
    #[cfg(not(target_family = "wasm"))]
    {
        let threads: Vec<_> = (3..9).map(|i| std::thread::spawn(move || { let at = &raw const LAST; let r = all(i) + &all(i + 1); assert!(at == &raw const LAST); r })).collect();
        for t in threads { println!("{}", t.join().unwrap()); }
        let caught = std::thread::spawn(|| std::panic::catch_unwind(|| { LAST.set(77); let v: Vec<u8> = vec![]; v[black_box(3)] }).is_err() as u8 + LAST.get()).join().unwrap();
        println!("{caught}");
    }
    println!("{}", all(10));
}
