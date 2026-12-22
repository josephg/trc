extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: i32) { unsafe { if c > 9 { p(c / 10); } putchar(c % 10 + 48); } }
fn nl() { unsafe { putchar(10); } }
const BASE: i32 = 40; static ST: i32 = 5;
mod m { pub fn far() -> i32 { 6 } pub struct Q(pub i32); macro_rules! imp { ($n:ident) => { fn $n() -> i32 { crate::m::far() + 1 } } } pub(crate) use imp; }
use m::{imp as renamed, far};
trait T { const C: i32; fn t(&self) -> i32; fn twice(&self) -> i32 { self.t() * 2 } }
fn gen<A: T>(a: A) -> i32 {
    let base = 1;
    macro_rules! loc { ($n:ident) => { struct $n<X>(X); impl<X: T> T for $n<X> { const C: i32 = BASE + X::C; fn t(&self) -> i32 { let base = 3; let f = |k: i32| k + base + far(); f(self.0.t()) + ST } } } }
    loc!(W); let w = W(a); w.twice() + base + <W<A> as T>::C
}
impl T for i32 { const C: i32 = 2; fn t(&self) -> i32 { *self } }
fn outer() -> i32 {
    let fa = 100; let x = 7;
    macro_rules! a { ($i:ident $y:ident) => {
        fn $i() -> i32 { let x = 1; macro_rules! b { () => { { fn deep() -> i32 { let x = 2; x + super_far() } fn super_far() -> i32 { far() } deep() + x } } } b!() }
        let $y = x + fa;
    } }
    let x = 8; a!(go y); let r = go() + x; { a!(go2 y); let _ = y; r + go2() + y }
}
fn consts() -> i32 {
    macro_rules! c { ($($n:ident $v:expr),*) => { $( const $n: i32 = { const fn k(i: i32) -> i32 { i + BASE } k($v) }; )* static S: [i32; 2] = [$($n),*]; } }
    c!(A 1, B 2); S[0] + S[1] + A
}
fn shadow() -> i32 { let v = 5; macro_rules! s { () => { fn v2() -> i32 { let v = 3; v * 2 } } } s!(); let mut n = 0; for i in 0..2 { s2(&mut n, i); { macro_rules! s { ($e:expr) => { fn q(z: i32) -> i32 { z + 1 } n += q($e) + v; } } s!(i); } } n + v2() }
fn s2(n: &mut i32, i: i32) { *n += i; }
fn clos() -> i32 { let z = 4; let f = |q: i32| { macro_rules! c { ($e:expr) => {{ struct L(i32); impl L { fn g(&self) -> i32 { let h = |z: i32| z + self.0 + far(); h(1) } } $e + z + L(q).g() }} } c!(z) }; f(10) }
fn main() {
    p(gen(3)); nl(); p(outer()); nl(); p(consts()); nl(); p(shadow()); nl(); p(clos()); nl();
    renamed!(im); p(im()); nl(); m::imp!(im2); p(im2()); nl();
    let k = 1; macro_rules! d { ($t:ident) => { struct $t { k: i32 } impl Drop for $t { fn drop(&mut self) { let k = 9; p(self.k + k); nl(); } } let _g = $t { k }; } } d!(G1); d!(G2);
}
