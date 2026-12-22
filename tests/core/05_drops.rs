extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
struct D(u8);
impl Drop for D { fn drop(&mut self) { p(self.0); } }
struct It(u8, D);
impl Iterator for It { type Item = D; fn next(&mut self) -> Option<D> { if self.0 < 3 { self.0 += 1; Some(D(b'0' + self.0)) } else { None } } }
fn a() { for x in It(0, D(b'I')) { p(b'['); p(x.0); p(b']'); } p(10); }
fn b() { for x in It(0, D(b'I')) { if x.0 == b'2' { break; } p(b'.'); } p(10); }
fn c() -> u8 { for _ in It(0, D(b'I')) { return 1; } 0 }
fn f(k: bool) -> Result<D, D> { if k { Ok(D(b'k')) } else { Err(D(b'e')) } }
fn g(k: bool) -> Result<u8, D> { let _l = D(b'l'); let x = f(k)?; p(b'<'); Ok(x.0) }
struct E(D);
impl From<D> for E { fn from(d: D) -> E { p(b'F'); E(d) } }
fn h(k: bool) -> Result<u8, E> { let v = f(k)?.0; p(b'<'); Ok(v) }
fn o(k: bool) -> Option<D> { if k { Some(D(b'o')) } else { None } }
fn q(k: bool) -> Option<u8> { let _z = (D(b'y'), o(k)?); p(b'<'); Some(1) }
fn main() { more::run(); a(); b(); c(); p(10); let _ = g(true); p(10); let _ = g(false); p(10); let _ = h(true); p(10); let _ = h(false); p(10); q(true); p(10); q(false); p(10); }
mod more {
    use super::{p, D};
    struct P(D, u8, D);
    struct Two(u8, D);
    impl Iterator for Two { type Item = P; fn next(&mut self) -> Option<P> { if self.0 == 0 { return None; } self.0 -= 1; Some(P(D(b'a' + self.0), self.0, D(b'A' + self.0))) } }
    // Parts of the item, moved out or not bound.
    fn parts() { for P(a, n, _) in Two(3, D(b'T')) { p(b'0' + n); if n == 1 { continue; } let _k = a; p(b','); } p(10); }
    fn moved() -> D { for P(a, _, c) in Two(2, D(b'T')) { if c.0 == b'A' { return a; } } D(b'-') }
    fn nested() { 'o: for x in Two(2, D(b'O')) { for y in Two(2, D(b'I')) { if y.1 == 0 { continue 'o; } if x.1 == 0 { break 'o; } p(b';'); } } p(10); }
    // An iterator that is a variable, by value and by reference.
    fn var() { let it = Two(2, D(b'V')); let mut other = Two(3, D(b'W')); for _ in it {} p(b'|'); for x in &mut other { if x.1 == 1 { break; } } p(b'|'); }
    fn adapters() { let k = D(b'K'); for x in Two(3, D(b'M')).map(|x| { let _ = &k; x.0 }).enumerate() { p(b'0' + x.0 as u8); } p(10); }
    fn err(n: u8) -> Result<D, D> { if n == 0 { Err(D(b'E')) } else { Ok(D(b'0' + n)) } }
    // `?` inside of a loop, of arguments, and of fields that are being built.
    fn in_loop(n: u8) -> Result<u8, D> { let mut i = n; for x in Two(3, D(b'L')) { i -= 1; let v = err(i)?; p(v.0); p(x.1 + b'0'); } Ok(i) }
    fn three(a: D, b: D, c: D) -> u8 { a.0 ^ b.0 ^ c.0 }
    fn args(n: u8) -> Result<u8, D> { Ok(three(D(b'x'), err(1)?, err(n)?)) }
    fn build(n: u8) -> Result<P, D> { Ok(P(D(b'y'), 3, err(n)?)) }
    fn chain(n: u8) -> Option<u8> { let v = err(n).ok()?.0; Some(v) }
    fn closure(n: u8) -> u8 { let f = |n| -> Result<D, D> { let a = D(b'c'); let b = err(n)?; p(a.0); Ok(b) }; match f(n) { Ok(d) => d.0, Err(e) => e.0 } }
    pub fn run() {
        parts(); moved(); p(10); nested(); var(); p(10); adapters();
        for n in [1u8, 2, 4, 5].iter() { let _ = in_loop(*n); p(10); }
        for n in [0u8, 2].iter() { let _ = args(*n); p(b'/'); let _ = build(*n); p(b'/'); chain(*n); p(b'/'); closure(*n); p(10); }
    }
}
