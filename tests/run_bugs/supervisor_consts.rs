extern "C" { fn putchar(c: i32) -> i32; }
fn num(mut n: i64) { if n < 0 { unsafe { putchar(45); } n = -n; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn out(n: i64) { num(n); unsafe { putchar(32); } }
type Pair<T, const_marker> = (T, Wrap<const_marker>); struct Wrap<T>(T);
struct Tab { f: [u8; LEN], g: [fn(i64) -> i64; Late::Two as usize] }
const LEN: usize = core::mem::size_of::<After>() + E::Last as usize;
enum E { First = E::Last as isize - 1, Mid = Late::Two as isize * 10, Last = 7 }
struct After { a: u32, b: [u16; E::Last as usize] }
enum Late { One = 1, Two }
fn dbl(x: i64) -> i64 { x * 2 } fn neg(x: i64) -> i64 { -x }
trait Ops { const F: [fn(i64) -> i64; 2]; const G: fn(i64) -> i64 = dbl; const N: usize; }
struct A; struct B;
impl Ops for A { const F: [fn(i64) -> i64; 2] = [dbl, neg]; const N: usize = LEN; } impl Ops for B { const F: [fn(i64) -> i64; 2] = [neg, |x| x + 100]; const G: fn(i64) -> i64 = neg; const N: usize = <A as Ops>::N * 2; }
fn run<T: Ops>(x: i64) -> i64 { (T::F[1])((T::F[0])(x)) + (T::G)(1) + T::N as i64 }
const C: i64 = { let a = 10; let b = &a; let mut x = 3; let y = x + { x = 5; x }; *b * y + x };
fn main() {
    let t = Tab { f: [1; LEN], g: [dbl, neg] }; out(t.f.len() as i64); out((t.g[1])(5)); out(LEN as i64); out(E::First as i64); out(E::Mid as i64);
    out(run::<A>(4)); out(run::<B>(4)); out(C); let p: Pair<u8, i64> = (3, Wrap(4)); out(p.0 as i64 + p.1.0); let _ = (E::Last, Late::One, After { a: 0, b: [0; 7] });
}
