extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: i32) { unsafe { putchar(c + 48); } }
trait Val { fn val(&self) -> i32; }
macro_rules! mk { ($n:ident, $v:expr) => { struct $n; impl Val for $n { fn val(&self) -> i32 { $v } } } }
macro_rules! two { ($a:ident $b:ident) => { mk!($a, 1); mk!($b, 2); fn helper() -> i32 { 5 } let sum = $a.val() + $b.val(); p(sum); } }
macro_rules! block { ($e:expr) => {{ fn inner(x: i32) -> i32 { x + 1 } const K: i32 = 2; inner($e) * K }} }
macro_rules! id { ($($t:tt)*) => { $($t)* } }
macro_rules! defs { ($($n:ident = $v:expr),*) => { $( fn $n() -> i32 { $v } )* } }
fn a() -> i32 { mk!(A, 7); A.val() }
fn b() -> i32 { mk!(A, 8); let x = A; x.val() }
fn c() { macro_rules! loc { ($n:ident) => { struct $n(i32); } } loc!(S); let s = S(3); p(s.0); { loc!(T); let t = T(4); p(t.0); } }
fn d() { id! { fn q() -> i32 { 6 } enum E { X, Y } } let e = E::Y; match e { E::X => p(0), E::Y => p(q()) } }
fn g<T: Val>(t: T) -> i32 { defs!(one = 1, two = 2); mk!(G, 3); one() + two() + t.val() + G.val() }
struct Z; impl Z { fn m(&self) -> i32 { mk!(In, 9); In.val() } }
mod deep { pub mod er { pub fn f() -> i32 { defs! { zz = 4 } zz() } } }
macro_rules! mkfn { ($f:ident) => { fn $f() -> i32 { defs!(k = 5); block!(k() - 4) } } }
mkfn!(viamac);
const C: i32 = { defs!(); const Q: i32 = 3; Q };
fn main() {
    p(a()); p(b()); c(); d(); two!(M N); let _ = (M, N); p(helper());
    p(block!(2)); let r = [block!(0), block!(1)]; p(r[0]); p(r[1]);
    struct W; mk!(H, 1); p(g(H)); p(Z.m()); p(deep::er::f()); p(viamac()); p(C);
    let _ = W;
    for i in 0..2 { defs!(kk = 1); p(kk() + i); }
    let f = |x: i32| { defs!(cl = 2); cl() + x }; p(f(1));
    mk! { Brace, 6 } p(Brace.val());
}
