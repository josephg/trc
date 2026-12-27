// Fields that lie 32 to 66 KiB behind the start of their struct: written by value, through references, in closures,
// async fns, generic fns, with enums there and with values that need drop.
use std::cell::Cell;
use std::future::Future;
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};
thread_local!(static DROPS: Cell<u64> = const { Cell::new(0) });
#[derive(Debug, PartialEq, Clone)]
struct Loud(u64);
impl Drop for Loud {
    fn drop(&mut self) { DROPS.set(DROPS.get().wrapping_mul(31).wrapping_add(self.0)) }
}
#[derive(Debug, PartialEq, Clone)]
enum Kind { Empty, Small(u8), Large { a: u64, b: Loud }, Text(&'static str), Pair(u16, f32) }
#[repr(C)]
#[derive(Clone)]
struct Far<const PAD: usize, T> {
    pad: [u8; PAD],
    a: u8, b: u16, c: u32, d: u64, e: u128, f: f32, g: f64, h: bool, i: char,
    text: &'static str,
    kind: Kind,
    option: Option<Loud>,
    result: Result<u32, u8>,
    more: [u16; 5],
    pair: (u8, i64),
    given: T,
    last: i8,
}
fn sum(x: &[u8]) -> u64 { x.iter().fold(7, |s, b| s.wrapping_mul(31).wrapping_add(*b as u64)) }
macro_rules! show {
    ($x:expr) => {{
        let x = &$x;
        println!("{} {} {} {} {} {} {} {} {:?} {} {:?} {:?} {:?} {:?} {:?} {:?} {}", sum(&x.pad), x.a, x.b, x.c, x.d, x.e, x.f, x.g, (x.h, x.i),
            x.text, x.kind, x.option, x.result, x.more, x.pair, x.given, x.last);
    }};
}
fn new<const PAD: usize, T>(given: T, n: u64) -> Box<Far<PAD, T>> {
    Box::new(Far {
        pad: [n as u8; PAD], a: n as u8, b: n as u16 + 1, c: n as u32 + 2, d: n + 3, e: n as u128 + 4, f: n as f32, g: n as f64 / 2., h: n % 2 == 0, i: 'a',
        text: "new", kind: Kind::Small(n as u8), option: None, result: Err(1), more: [n as u16; 5], pair: (1, -1), given, last: -3,
    })
}
#[inline(never)]
fn through<const PAD: usize>(x: &mut Far<PAD, u64>, n: u64) {
    x.a += 1; x.b = n as u16; x.c ^= 0xffff_0000; x.d = n << 40; x.e = (n as u128) << 100 | 5; x.f *= 1.5; x.g -= 1.; x.h = !x.h; x.i = 'z';
    x.text = "through"; x.kind = Kind::Large { a: n, b: Loud(n) }; x.option = Some(Loud(n + 1)); x.result = Ok(n as u32); x.more[n as usize % 5] = 9; x.pair.1 = i64::MIN;
    x.given = x.d + 1; x.last = 5;
}
#[inline(never)]
fn generic<const PAD: usize, T: Clone>(x: &mut Far<PAD, T>, t: T, n: u64) -> T {
    let old = std::mem::replace(&mut x.given, t);
    if let Kind::Large { a, b } = &mut x.kind { *a += n; b.0 += n; } else { x.kind = Kind::Text("generic") }
    if n > 5 { x.option = None } else { x.option.get_or_insert(Loud(n)).0 *= 2 }
    let Far { ref mut more, ref mut last, .. } = *x;
    more[4] = n as u16;
    *last -= 1;
    x.given = old.clone();
    old
}
#[inline(never)]
fn by_value<const PAD: usize>(mut x: Far<PAD, u64>, n: u64) -> Far<PAD, u64> {
    x.e += n as u128;
    x.kind = match x.kind { Kind::Empty => Kind::Small(1), Kind::Small(k) => Kind::Pair(k as u16, 0.5), _ => Kind::Empty };
    x.pair = (3, n as i64);
    Far { last: 77, d: n, ..x }
}
enum Large<const PAD: usize> { No, Yes([u8; PAD], u16, Kind), Other { x: [u16; 9], y: [u8; PAD], z: Option<Loud>, w: u32 } }
fn enums<const PAD: usize>(n: u64) {
    let mut l = Box::new(Large::<PAD>::No);
    for i in 0..3 {
        match &mut *l {
            Large::No => println!("no"),
            Large::Yes(p, a, k) => { *a += 1; p[PAD - 1] = 8; *k = Kind::Pair(*a, 1.); println!("{} {a} {k:?}", sum(p)) }
            Large::Other { x, y, z, w } => { x[8] = 1; y[PAD - 1] = 4; *w -= 1; let old = z.replace(Loud(*w as u64)); println!("{x:?} {} {old:?} {z:?} {w}", sum(y)) }
        }
        *l = if i == 0 { Large::Yes([n as u8; PAD], 3, Kind::Empty) } else { Large::Other { x: [2; 9], y: [1; PAD], z: Some(Loud(n)), w: 100 } };
    }
}
fn parts<const PAD: usize>(n: u64, leave: bool) {
    // Moved out of in parts, with flags for what is left.
    let mut x = *new::<PAD, Loud>(Loud(n), n);
    x.option = Some(Loud(n + 1));
    if leave { drop(x.given); }
    let k = if n % 2 == 0 { x.kind } else { Kind::Empty };
    x.kind = Kind::Large { a: 1, b: Loud(n + 2) };
    if !leave { x.given = Loud(n + 3); }
    println!("{k:?} {:?} {:?} {}", x.option, x.kind, x.last);
}
struct Once(bool);
impl Future for Once {
    type Output = u8;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> { if self.0 { Poll::Ready(3) } else { self.0 = true; Poll::Pending } }
}
async fn waits<const PAD: usize>(n: u64) -> u64 {
    let mut x = *new::<PAD, u64>(1, n);
    x.kind = Kind::Text("before");
    let y = Once(false).await;
    x.b += y as u16; x.kind = Kind::Large { a: x.d, b: Loud(y as u64) }; x.e = u128::MAX; x.last = y as i8; x.option = Some(Loud(50));
    let k = Once(false).await as u16;
    x.more[3] = k; x.given += k as u64; x.option = None; x.text = "behind";
    show!(x);
    Once(false).await;
    x.d + x.given + x.last as u64
}
fn run<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    loop { if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return r } }
}
fn all<const PAD: usize>() {
    println!("-- {PAD}");
    let mut x = new::<PAD, u64>(9, 40);
    show!(x);
    through(&mut x, 11);
    show!(x);
    println!("{}", generic(&mut x, 5, 3));
    show!(x);
    let mut add = |n: u8| { x.a += n; x.kind = Kind::Small(n); x.f += 1.; x.result = Err(n); x.pair.0 += n; x.last += 1; };
    add(2);
    add(3);
    show!(x);
    let mut moved = { let mut x = x.clone(); move |n: u64| { x.d += n; x.more[1] = n as u16; x.option = Some(Loud(n)); x.d + x.more[1] as u64 } };
    println!("{} {}", moved(1), moved(2));
    drop(moved);
    let y = by_value(*x, 4);
    show!(y);
    enums::<PAD>(6);
    parts::<PAD>(8, true);
    parts::<PAD>(9, false);
    println!("{} {}", run(waits::<PAD>(12)), DROPS.get());
}
fn known() {
    // The same without a parameter: the place is known when the body is read.
    let mut x: Far<40_000, String> = *new("s".to_string(), 1);
    x.given.push('t'); x.kind = Kind::Pair(1, 2.); x.d = u64::MAX; x.e = 1 << 127; x.g = 0.1; x.h = true; x.text = "known"; x.result = Ok(4);
    x.option = Some(Loud(2)); x.option = None; x.last = 100;
    let r = &mut x; r.pair = (9, 9); r.more = [1, 2, 3, 4, 5]; r.kind = Kind::Large { a: 5, b: Loud(6) }; r.c += 1;
    println!("{}", generic(r, "u".to_string(), 2));
    show!(x);
}
fn main() {
    all::<32_700>(); all::<32_768>(); all::<40_001>(); all::<65_408>(); all::<65_535>(); all::<65_536>(); all::<66_000>();
    known();
    println!("{}", DROPS.get());
}
