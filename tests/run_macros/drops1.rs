extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } fn r(&self) -> &D { self } }
macro_rules! id { ($e:expr) => { $e } }
macro_rules! mk { ($n:expr) => { D($n) } }
macro_rules! rf { ($e:expr) => { &$e } }
macro_rules! lt { ($n:ident, $e:expr) => { let $n = $e; } }
macro_rules! two { ($a:expr, $b:expr) => { $a.v() + $b.v() } }
macro_rules! blk { ($e:expr) => { { let d = D(9); $e + d.v() } } }
macro_rules! keep { ($e:expr) => { match $e { d => { out(d.v()); 5 } } } }
fn main() {
    let a = &mk!(1); let b = &id!(D(2)); let c = rf!(D(3)); let d = id!(&D(4)); out(a.v() + b.v() + c.v() + d.v()); ch(10);
    out(id!(D(5)).v()); ch(10); out(two!(D(6), D(7))); ch(10); lt!(e, D(8)); lt!(f, &D(10)); ch(65); out(blk!(D(11).v())); ch(10);
    out(keep!(D(12))); out(keep!(&D(13))); mk!(14); ch(66); let _ = mk!(15); ch(67); let _x = id!(mk!(16)); ch(10);
    if id!(D(17).v() == 17) { ch(68); } while id!(D(18).v() == 1) { } match mk!(19).v() { _ => ch(69) } ch(10);
    let g = &id!((D(20), 1)).0; out(g.v()); let h = (id!(&D(21)), 1); out(h.0.v()); ch(10); { id!(D(22)) }; { mk! { 23 }; } ch(70); out(e.v() + f.v());
}
