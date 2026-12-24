// What panics print, see messages.sh. One panic per case. Not here: `10i32.pow(20)`, whose message is not rustc's.
#![allow(unconditional_panic, arithmetic_overflow, unused, dead_code)]
use std::panic::Location;
#[derive(Debug, PartialEq, Clone, Copy)] struct P { x: i32, y: u8 }
#[inline(never)] fn id<T>(x: T) -> T { x }
#[track_caller] fn deep(o: Option<u8>) -> u8 { mid(o) }
#[track_caller] #[inline(never)] fn mid(o: Option<u8>) -> u8 { let v = [1u64; 20]; if v[id(3)] == 1 { o.unwrap() } else { 0 } }
#[track_caller] fn idx(a: &[u8], i: usize) -> u8 { a[i] }
#[track_caller] fn here() -> &'static Location<'static> { Location::caller() }
trait T1 { #[track_caller] fn at(&self) -> u32 { Location::caller().line() } #[track_caller] fn no(&self, a: &[u8]) -> u8 { a[9] } fn plain(&self) -> u32 { Location::caller().column() } }
impl T1 for u8 {} impl T1 for i8 { #[track_caller] fn no(&self, a: &[u8]) -> u8 { a[8] / 2 } }
fn gen<X: T1>(x: X) -> u8 { println!("{} {}", x.at(), x.plain()); x.no(&[1, 2]) }
macro_rules! fails { ($e:expr) => { if id(true) { id(200u8) + $e } else { 0 } }; ($a:expr, $b:expr) => { assert!($a == $b); }; (say $($t:tt)*) => { panic!($($t)*) }; (none $o:expr) => { $o.unwrap() } }
struct Bad; impl std::fmt::Debug for Bad { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("bad ")?; None::<std::fmt::Result>.unwrap() } }
struct W(u8); impl std::ops::Index<usize> for W { type Output = u8; fn index(&self, i: usize) -> &u8 { assert!(i < 2, "no {i}"); &self.0 } }
#[track_caller] const fn tracked() -> &'static std::panic::Location<'static> { std::panic::Location::caller() }
const fn nested() -> &'static std::panic::Location<'static> { tracked() }
async fn later(x: u8) -> u8 { x + 1 }
fn poll<F: std::future::Future>(f: std::pin::Pin<&mut F>) { let mut c = std::task::Context::from_waker(std::task::Waker::noop()); let _ = f.poll(&mut c).is_ready(); }
#[cfg(oracle)] fn case() -> u32 { std::env::args().nth(1).unwrap().parse().unwrap() }
#[cfg(not(oracle))] fn case() -> u32 { CASE }
fn main() {
    let z = id(0i32); let s = [1, 2, 3, 4]; let s = id(&s[..]);
    match case() {
        0 => { s[id(7)]; }
        1 => { let a = id(200u8) + id(100); }
        2 => { id(i32::MIN) - id(1); }
        3 => { id(i64::MAX) * id(2); }
        4 => { id(1) / z; }
        5 => { id(1) % z; }
        6 => { id(i32::MIN) / id(-1); }
        7 => { id(i32::MIN) % id(-1); }
        8 => { -id(i32::MIN); }
        9 => { id(1u8) << id(9); }
        10 => { id(1u32) >> id(40); }
        11 => { &s[id(3)..id(1)]; }
        12 => { &s[id(9)..]; }
        13 => { &s[..id(9)]; }
        14 => { None::<u8>.unwrap(); }
        15 => { None::<u8>.expect("no byte"); }
        16 => { Err::<u8, P>(P { x: 1, y: 2 }).unwrap(); }
        17 => { Err::<u8, &str>("bad").expect("it is"); }
        18 => { Ok::<u8, &str>(4).unwrap_err(); }
        19 => { panic!(); }
        20 => { panic!("text"); }
        21 => { panic!("{} and {:?}", z, "x"); }
        22 => { unreachable!(); }
        23 => { unreachable!("why {z}"); }
        24 => { todo!(); }
        25 => { todo!("later"); }
        26 => { unimplemented!(); }
        27 => { unimplemented!("no {}", 1); }
        28 => { assert!(z == 1); }
        29 => { assert!(z == 1, "z is {z}"); }
        30 => { assert_eq!(z, 1); }
        31 => { assert_eq!(z + 5, id(-1)); }
        32 => { assert_eq!(z, 1, "msg {}", 2); }
        33 => { assert_ne!(z, 0); }
        34 => { assert_ne!(z, 0, "ne"); }
        35 => { assert_eq!(P { x: 1, y: 2 }, id(P { x: 1, y: 3 })); }
        36 => { assert_eq!("a\n", id("b")); }
        37 => { assert_eq!(id(1.5f64), 2.5); }
        38 => { assert_eq!(id('a'), 'b'); }
        39 => { assert_eq!(id(true), false); }
        40 => { assert_eq!(id(255u8), 3); }
        41 => { deep(None); }
        42 => { idx(&[1, 2], id(2)); }
        43 => { println!("{} {}", here(), Location::caller()); assert!(std::ptr::eq(here(), here()) || true); println!("{:?}", here().line()); }
        44 => { id(u128::MAX) + id(1); }
        45 => { id(u128::MAX) * id(2); }
        46 => { id(1u128) / id(0); }
        47 => { id(i128::MIN) / id(-1); }
        48 => { id(i128::MIN) % id(-1); }
        49 => { id(1i128) % id(0); }
        50 => { let mut a = id(250u8); a += id(6); }
        51 => { let mut v = [1u8, 2]; v[id(2)] = 3; }
        52 => { let f: fn(Option<u8>) -> u8 = deep; f(Some(1)); let c = |i: usize| s[i]; c(id(4)); }
        53 => { debug_assert!(z > 3 && s.len() < 9); }
        54 => { let x = dbg!(z + 2) * 3; dbg!(); dbg!(x, P { x, y: 1 }); }
        55 => { assert_eq!(Some(1), id(None), "opt"); }
        56 => { id(1i64) << id(64); }
        58 => { id(5u32).ilog2(); id(0u32).ilog10(); }
        59 => { id(3i32).div_euclid(z); }
        60 => { gen(5u8); }
        61 => { gen(5i8); }
        62 => { let d: &dyn T1 = &3u8; println!("{}", d.at()); d.no(&[1, 2, 3]); }
        63 => { fails!(id(56)); }
        64 => { fails!(z, 1); }
        65 => { fails!(say "in a macro {}", 1); }
        66 => { fails!(none None::<u8>); }
        67 => { let x = Some(Bad); println!("{:?}", x); }
        68 => { let mut f = std::pin::pin!(later(1)); poll(f.as_mut()); poll(f.as_mut()); }
        69 => { let v = [1u8, 2, 3]; let n: usize = v.iter().map(|x| *x as usize).sum(); let t = &v[n - 7..]; }
        70 => { let c = std::cell::Cell::new(1u32); c.set(c.get() - id(2)); }
        71 => { let mut a = [[0u8; 2]; 2]; a[id(1)][id(2)] += 1; }
        72 => { for i in (0..id(3usize)).rev() { let x = 1 / (i as i32); } }
        73 => { "a\u{e4}b"[..id(2)].len(); }
        74 => { char::from_digit(1, id(40)); }
        75 => { let mut b = [1u8, 2, 3]; b.copy_from_slice(&[1, 2][..id(2)]); }
        76 => { [1u8, 2, 3].split_at(id(4)); }
        77 => { [1u8].chunks(id(0)); }
        78 => { let w = W(1); w[id(0)] ; w[id(3)]; }
        79 => { println!("{}", stringify!(z == 1)); fails!(say "{}", stringify!(z  +1)); }
        80 => { const A: (u32, u32, u32) = (tracked().line(), nested().line(), std::panic::Location::caller().column()); println!("{A:?} {}", tracked().line()); }
        81 => { println!("{} {}", core::line!(), ::std::column!()); if z == 0 { core::panic!("{}", "a {b}"); } }
        82 => { ::std::assert_eq!(z, 1); }
        83 => { let r: Result<u8, &str> = Err("in a const fn"); said(id(r)); }
        84 => { let f: fn(bool) = ptrd; f(false); f(true); }
        85 => { let d: &dyn Tr = &1u8; println!("{:?}", d.at()); println!("{:?}", d.dflt()); println!("{:?}", Tr::at(&1u8)); let f: fn(&u8) -> (u32, u32) = Tr::at; println!("{:?}", f(&1)); d.no(id(1)); }
        86 => { fn through(f: fn(Option<u8>, &str) -> u8) -> u8 { f(None, "through a pointer") } fn e(x: Option<u8>, s: &str) -> u8 { inner(x, s) } through(e); }
        87 => { extern "Rust" { #[track_caller] #[link_name = "defined_here"] fn declared(x: u8) -> (u32, u32); } println!("{:?}", unsafe { declared(1) }); }
        88 => { let k = std::hint::black_box(2u32); assert_eq!(1u128 << k, 5); }
        89 => { let k = std::hint::black_box(2u32); assert_eq!(7, -1i128 << (k + 70), "k {k}"); }
        90 => { fn f<T: std::ops::Add<Output = T> + PartialEq + std::fmt::Debug + Copy>(a: T, b: T) { assert_eq!(a + b, a); } f(std::hint::black_box(1u128 << 70), 3) }
        // Checks that are the same in each round of a loop: an optimiser makes them before it.
        91 => println!("{}", rounds(id(3), id(1 << 20), id(1 << 20), 2, s, 1)),
        92 => println!("{}", rounds(id(3), 7, 9, id(8), s, 1)),
        93 => println!("{}", rounds(id(3), 7, 9, 2, s, id(4))),
        94 => println!("{}", rounds(id(0), 1 << 20, 1 << 20, 9, s, 7)),
        95 => println!("{}", rounds(id(2), 7, u32::MAX - 60, 3, s, 1)),
        96 => { let mut i = 0; while i < id(3) { let mut j = 0; while j < id(2) { println!("{}", idx(&[1, 2, id(3)], id(i) + 1)); j += 1; } i += 1; } }
        97 => { let (n, k) = (id(3), id(5)); let mut x = 0; for i in 0..n { for j in 0..n { x += s[k - 2] + s[k - 1 + (i & 0)]; } } println!("{x}"); }
        98 => { let (a, b) = (id(40u8), id(7u8)); let mut t = 0u8; loop { t += a; println!("{t}"); if t > a * b { break; } } }
        99 => { unsafe { println!("{}", *(id(0x1001usize) as *const u32)); } }
        100 => { unsafe { *(id(0x1002usize) as *mut u64) = 5; } }
        101 => { let r = unsafe { &*(id(0x1003usize) as *const u16) }; println!("one"); }
        102 => { let r = unsafe { &mut *(id(0usize) as *mut u16) }; println!("one"); }
        103 => { unsafe { *(id(0usize) as *mut u8) = 1; } }
        104 => { let r = unsafe { &*(id(0usize) as *const u8) }; println!("one"); }
        105 => { unsafe { println!("{}", raw(&3u32) + raw(id(0x1006usize) as *const u32)); } }
        106 => { raw(id(0usize) as *const ()); raw(id(0usize) as *const u64); }
        107 => { let (a, mut p) = (7u32, id(0usize) as *const u32); if id(true) { p = &a; } unsafe { println!("{}", *p); p = id(0x1001usize) as *const u32; println!("{}", *p); } }
        108 => { let (a, p) = ([1u64; 4], id(0usize)); for i in 0..3 { let q = if i < 2 { &a[i] as *const u64 } else { p as *const u64 }; if i == 7 { unsafe { println!("{}", *q); } } unsafe { println!("{} {}", *q, *q); } } }
        109 => { let p = id(0x1002usize) as *const u32; unsafe { let q = p as *const u16; let r = &*q; if z == 0 { println!("{}", *p); } } }
        110 => { let p = id(0x1004usize) as *const En2; let q = unsafe { &raw const (*p).1 }; println!("{:?}", q); let q = unsafe { &(*p).1 }; }
        111 => { let e: En = unsafe { std::mem::transmute(id(7u8)) }; println!("one"); }
        112 => { let e: Option<bool> = unsafe { std::mem::transmute(id(3u8)) }; println!("one"); }
        113 => { let e: std::cmp::Ordering = unsafe { std::mem::transmute(id(2i8)) }; println!("one"); }
        114 => { let r = std::panic::catch_unwind(|| unsafe { *(id(0usize) as *const u32) }); println!("never {}", r.is_err()); }
        115 => { let w = id(&Wb { a: 1, b: [2; 23] }); let k = 1 - (&raw const w.b as usize & 1); unsafe { println!("{:x}", *(&raw const w.b[k] as *const u16)); } }
        116 => { let mut a = [0u32; 4]; let p = id((&raw mut a as usize + 1) as *mut u32); unsafe { *p = { *(p as *const u8) as u32 }; } println!("{}", a[0]); }
        _ => {}
    }
}
// What is behind a raw pointer: see core/src/ubchk.rs.
#[inline(never)] fn raw<T: Copy>(p: *const T) -> T { unsafe { *p } }
#[repr(u8)] #[derive(Debug, Clone, Copy)] enum En { A = 1, B = 2, C = 5 }
#[repr(C)] struct En2(u32, u64);
#[repr(C)] struct Wb { a: u8, b: [u8; 23] }
const fn said(x: Result<u8, &'static str>) -> u8 { match x { Ok(v) => v, Err(e) => panic!("{}", e) } }
#[track_caller] fn ptrd(x: bool) { println!("{:?}", place()); let g: fn() -> (u32, u32) = place; println!("{:?} {:?}", g(), place()); assert!(!x, "called through a pointer"); }
#[track_caller]
#[inline(never)] pub(crate) fn place() -> (u32, u32) { let l = std::panic::Location::caller(); (l.line(), l.column()) }
trait Tr { #[track_caller] fn at(&self) -> (u32, u32); #[track_caller] fn dflt(&self) -> (u32, u32) { place() } fn no(&self, x: usize); }
impl Tr for u8 { #[track_caller] fn at(&self) -> (u32, u32) { place() }
    #[track_caller] fn no(&self, x: usize) { [1u8][..x].get(5).expect("of a dyn"); } }
#[inline(never)] fn rounds(n: usize, a: u32, b: u32, c: u32, v: &[i32], i: usize) -> u32 { let (mut k, mut s) = (0, 0); while k < n { println!("{k}"); s ^= a - c; s ^= a * b; s ^= v[i] as u32; s ^= b + 60; k += 1; } s }
#[track_caller] fn inner(x: Option<u8>, s: &str) -> u8 { x.expect(s) }
#[no_mangle] #[track_caller] fn defined_here(_x: u8) -> (u32, u32) { place() }
