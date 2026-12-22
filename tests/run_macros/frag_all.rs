extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! k { ($b:block) => {1}; ($l:lifetime) => {2}; ($v:vis struct) => {3}; ($i:item) => {4}; ($t:tt $u:tt) => {5}; ($e:expr) => {6}; }
macro_rules! it { ($($i:item)*) => { $($i)* } }
it! { fn a1() -> i32 { 1 } struct S { x: i32 } impl S { fn g(&self) -> i32 { self.x } } const K: i32 = 7; pub(crate) fn b2() -> i32 { K } }
macro_rules! vis { ($v:vis fn $n:ident() $b:block) => { $v fn $n() -> i32 $b } }
vis!(pub fn v1() { 11 });
vis!(fn v2() { 12 });
vis!(pub(crate) fn v3() { 13 });
macro_rules! lt { ($l:lifetime, $e:expr) => { $l: loop { if $e { break $l; } out(9); break; } } }
macro_rules! ty { ($t:ty, $e:expr) => { { let x: $t = $e; x } } }
macro_rules! path { ($p:path) => { $p(3) } }
macro_rules! meta { ($(#[$m:meta])* $n:ident) => { $(#[$m])* struct $n { a: i32 } } }
meta!(#[derive(Clone, Copy)] #[allow(dead_code)] M);
macro_rules! st { ($($s:stmt;)*) => { $($s;)* } }
macro_rules! lit { ($l:literal) => { $l }; ($($t:tt)*) => { 0 } }
mod m { pub fn f(x: i32) -> i32 { x * 3 } }
fn main() {
    out(k!({ 1 })); out(k!('a)); out(k!(pub struct)); out(k!(fn f() {}));
    out(a1()); out(S { x: 5 }.g()); out(b2()); out(v1() + v2() + v3());
    lt!('a, 1 == 1); lt!('b, false);
    out(ty!(i32, 4)); out(ty!((i32, u8), (4, 5)).0); out(ty!([i32; 2], [1, 2])[1]); out(*ty!(&'static i32, &8));
    out(path!(m::f)); let q = meta_use(); out(q);
    st! { let a = 1; let mut b = a + 1; b += 5; out(b); }
    out(a + b); out(lit!(5)); out(lit!(-5)); out(lit!(x)); strs(lit!("abc")); out(lit!(true) as i32);
}
fn meta_use() -> i32 { let m = M { a: 3 }; let n = m; m.a + n.a }
