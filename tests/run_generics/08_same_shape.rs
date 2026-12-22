// Instances whose types agree in size, alignment or class, but not in all that generated code depends on.
extern "C" { fn putchar(c: i32) -> i32; }
fn put(c: u8) { unsafe { putchar(c as i32); } }
fn pu(n: u64) { if n >= 10 { pu(n / 10); } put(b'0' + (n % 10) as u8); }
fn p(n: i64) { if n < 0 { put(b'-'); pu((n as u64).wrapping_neg()); } else { pu(n as u64); } put(b'\n'); }

#[derive(Clone, Copy)]
struct Pair<A, B> { a: A, b: B }
#[derive(Clone, Copy)]
struct Two { x: u32, y: u32 }
#[derive(Clone, Copy)]
struct One { x: u64 }
#[derive(Clone, Copy)]
struct Empty;
#[derive(Clone, Copy)]
enum Opt<T> { No, Yes(T) }
#[derive(Clone, Copy)]
struct Wrap<T> { n: u8, p: Pair<T, u8>, m: u16 }

trait Num: Copy { const K: i64; fn get(self) -> i64; fn twice(self) -> i64 { self.get() * 2 + Self::K } }
impl Num for u8 { const K: i64 = 1; fn get(self) -> i64 { self as i64 } }
impl Num for i8 { const K: i64 = 2; fn get(self) -> i64 { self as i64 } }
impl Num for bool { const K: i64 = 3; fn get(self) -> i64 { if self { 1 } else { 0 } } }
impl Num for u32 { const K: i64 = 4; fn get(self) -> i64 { self as i64 } }
impl Num for i32 { const K: i64 = 5; fn get(self) -> i64 { self as i64 } }
impl Num for char { const K: i64 = 6; fn get(self) -> i64 { self as u32 as i64 } }
impl Num for u64 { const K: i64 = 7; fn get(self) -> i64 { self as i64 } }
impl Num for i64 { const K: i64 = 8; fn get(self) -> i64 { self } }
impl Num for One { const K: i64 = 9; fn get(self) -> i64 { self.x as i64 } }
impl Num for Two { const K: i64 = 10; fn get(self) -> i64 { self.x as i64 * 1000 + self.y as i64 } }
impl Num for [u8; 8] { const K: i64 = 11; fn get(self) -> i64 { self[0] as i64 * 10 + self[7] as i64 } }
impl Num for [u32; 2] { const K: i64 = 12; fn get(self) -> i64 { self[0] as i64 * 10 + self[1] as i64 } }
impl Num for () { const K: i64 = 13; fn get(self) -> i64 { 77 } }
impl Num for Empty { const K: i64 = 14; fn get(self) -> i64 { 78 } }
impl Num for &'static str { const K: i64 = 15; fn get(self) -> i64 { self.len() as i64 } }
impl Num for &'static [u16] { const K: i64 = 16; fn get(self) -> i64 { self.len() as i64 * 100 + self[1] as i64 } }
impl Num for (u64, u64) { const K: i64 = 17; fn get(self) -> i64 { (self.0 * 3 + self.1) as i64 } }
impl Num for &'static u32 { const K: i64 = 18; fn get(self) -> i64 { *self as i64 } }

fn id<T>(x: T) -> T { let y = x; y }
fn pick<T: Copy>(a: T, b: T, first: bool) -> T { let l = [a, b]; if first { l[0] } else { l[1] } }
fn swap<A: Copy, B: Copy>(p: Pair<A, B>) -> Pair<B, A> { Pair { a: p.b, b: p.a } }
fn second<A: Copy, B: Num>(p: &Pair<A, B>) -> i64 { p.b.get() }
fn wrapped<T: Num>(t: T) -> i64 { let w = Wrap { n: 1, p: Pair { a: t, b: 2 }, m: 3 }; w.p.a.twice() + w.n as i64 * 100000 + w.p.b as i64 * 1000000 + w.m as i64 * 10000000 }
fn opt<T: Num>(o: Opt<T>) -> i64 { match o { Opt::No => -1, Opt::Yes(t) => t.get() } }
fn tup<T: Num>(t: T) -> i64 { let x = (1u8, t, 5u16, t); x.1.get() + x.3.get() + x.2 as i64 + x.0 as i64 }
fn by_ref<T: Num>(t: &T) -> i64 { let r = &t; (**r).get() }
fn size<T>(_: T) -> i64 { core::mem::size_of::<T>() as i64 }

fn all<T: Num>(a: T, b: T) {
    p(id(a).get()); p(pick(a, b, true).get()); p(pick(a, b, false).twice());
    p(second(&swap(Pair { a: b, b: 1u8 }))); p(second(&swap(Pair { a, b: 1u32 }))); p(second(&swap(Pair { a, b: Empty })));
    p(second(&swap(swap(Pair { a: 9u16, b })))); p(wrapped(b)); p(opt(Opt::Yes(a))); p(opt::<T>(Opt::No)); p(tup(b)); p(by_ref(&a)); p(size(a)); p(size(Pair { a, b: 1u8 }));
}
fn main() {
    all(200u8, 3); all(-100i8, 3); all(true, false); all(4000000000u32, 7); all(-5i32, 7); all('x', 'y');
    all(1u64 << 40, 8); all(-9i64, 8); all(One { x: 5 }, One { x: 6 }); all(Two { x: 5, y: 6 }, Two { x: 7, y: 8 });
    all([1u8, 2, 3, 4, 5, 6, 7, 8], [9; 8]); all([1u32, 2], [3, 4]); all((), ()); all(Empty, Empty);
    all("abc", "defgh"); let (s1, s2): (&'static [u16], &'static [u16]) = (&[1, 2, 3], &[4, 5]); all(s1, s2); all((1u64, 2u64), (3, 4)); all(&17u32, &18);
    p(second(&Pair { a: 1u8, b: 2u32 })); p(second(&Pair { a: 1u32, b: 2u8 })); p(second(&Pair { a: 1u16, b: 2u8 })); p(second(&Pair { a: 1u8, b: 2u8 }));
}
