// const fn: in consts, statics, lengths, discriminants and at run time; loops, &mut, generic ones, methods.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn say(n: i64) { if n < 0 { p(b'-'); say(-n); return; } num(n); p(b' '); }
fn num(n: i64) { if n > 9 { num(n / 10); } p(b'0' + (n % 10) as u8); }
const fn fib(n: u32) -> u64 { if n < 2 { n as u64 } else { fib(n - 1) + fib(n - 2) } }
const fn sum(a: &[i32]) -> i32 { let mut i = 0; let mut s = 0; while i < a.len() { s += a[i]; i += 1; } s }
const fn table() -> [u32; 256] { let mut t = [0; 256]; let mut i = 0; while i < 256 { let mut c = i as u32; let mut j = 0; while j < 8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; j += 1; } t[i] = c; i += 1; } t }
static CRC: [u32; 256] = table();
const F20: u64 = fib(20);
struct P { x: i32, y: i32 }
impl P { const fn new(x: i32, y: i32) -> P { P { x, y } } const fn add(&self, o: &P) -> P { P { x: self.x + o.x, y: self.y + o.y } } const fn bump(&mut self, n: i32) -> &mut P { self.x += n; self } const fn x(self) -> i32 { self.x } const ORIGIN: P = P::new(1, 2); }
const Q: P = P::ORIGIN.add(&P::new(3, 4));
const R: i32 = { let mut p = P::new(5, 6); p.bump(10).bump(1); p.x() };
const fn pick<T: Copy>(a: &[T], i: usize) -> T { a[i] }
const fn pair<A: Copy, B: Copy>(a: A, b: B) -> (B, A) { (b, a) }
const fn wrap<T>(x: T) -> Option<T> { Some(x) }
const PK: u8 = pick(&[1, 2, 3], 1);
const PR: (&str, P) = { let (a, b) = pair("hey", 7i32); (b_(b), P::new(a, a)) };
const fn b_<'a>(s: &'a str) -> &'a str { s }
const LEN: usize = "hello".len();
const fn longer(a: &'static str, b: &'static str) -> &'static str { if a.len() > b.len() { a } else { b } }
static NAME: &str = longer("ab", "abc");
const fn arr<T: Copy>(x: T) -> [T; 3] { [x; 3] }
const AR: [u16; 3] = arr(9);
fn local() -> [u8; size(3)] { const fn sq(n: usize) -> usize { n * n } const K: usize = sq(4); let a = [1u8; sq(2)]; say(a.len() as i64); say(K as i64); [7; size(3)] }
const fn size(n: usize) -> usize { n + 1 }
struct A8 { d: [u8; size(7)] }
enum E { A = size(2) as isize, B, C = fib(10) as isize }
const fn opt(o: Option<u32>) -> u32 { match o { Some(x) => x, None => panic!("none") } }
const O: u32 = opt(Some(4)) + opt(wrap(5));
const fn gcd(mut a: u32, mut b: u32) -> u32 { loop { if b == 0 { return a; } let t = a % b; a = b; b = t; } }
static mut M: [i32; 2] = [sum(&[1, 2, 3]), gcd(48, 36) as i32];
trait T2 { const V: u64; } struct X; impl T2 for X { const V: u64 = fib(12); }
struct G<T>(T); impl<T: T2> G<T> { const D: u64 = dbl(T::V); }
const fn dbl(x: u64) -> u64 { x * 2 }
const unsafe fn un(p: *const i32) -> i32 { *p } const UN: i32 = unsafe { un(&33) };
const FP: fn(u32) -> u64 = fib;
const extern "C" fn ce(x: i32) -> i32 { x + 1 } const CE: i32 = ce(1);
static S1: i32 = 5; static S2: &i32 = &S1; const S3: i32 = S1 + 1;
const fn swap(a: &mut i32, b: &mut i32) { let t = *a; *a = *b; *b = t; }
const SW: (i32, i32) = { let mut x = (1, 2); swap(&mut x.0, &mut x.1); x };
fn main() {
    say(CRC[1] as i64); say(CRC[255] as i64); say(F20 as i64); say(Q.x as i64); say(Q.y as i64); say(R as i64); say(PK as i64); say(PR.0.len() as i64); say(PR.1.x as i64); p(10);
    say(LEN as i64); say(NAME.len() as i64); say(AR[2] as i64); say(local().len() as i64); say(core::mem::size_of::<A8>() as i64); say(E::B as i64); say(E::C as i64); say(O as i64); unsafe { say(M[0] as i64); say(M[1] as i64); } p(10);
    say(G::<X>::D as i64); say(UN as i64); say(FP(9) as i64); say(CE as i64); say(*S2 as i64); say(S3 as i64); say(SW.0 as i64); say(fib(7) as i64); say(sum(&[4, 5]) as i64); p(10);
    let mut v = P::new(1, 1); v.bump(3); say(v.x() as i64);
}
