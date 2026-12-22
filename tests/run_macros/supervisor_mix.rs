extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn sp(n: i64) { num(n); ch(32); }
fn st(s: &str) { let b = s.as_bytes(); let mut i = 0; while i < b.len() { ch(b[i] as i32); i += 1; } ch(10); }
struct D(i64);
impl Drop for D { fn drop(&mut self) { ch(100); sp(self.0); } }
macro_rules! count { () => { 0i64 }; ($h:tt $($t:tt)*) => { 1i64 + count!($($t)*) }; }
macro_rules! swap { ($a:ident, $b:ident) => { let t = $a; $a = $b; $b = t; } }
macro_rules! twice { ($e:expr) => { $e * 2 } }
macro_rules! named { ($($v:vis struct $n:ident { $($f:ident : $t:ty = $d:expr),* $(,)? })*) => { $($v struct $n { $($f: $t),* } impl $n { fn new() -> $n { $n { $($f: $d),* } } const FIELDS: i64 = count!($($f)*); })* } }
named! { pub struct A { x: i64 = 3, y: (i64, D) = (4, D(5)), } struct B { q: i64 = twice!(1 + 2) } }
trait Size { const S: i64; fn show(&self) -> i64; }
macro_rules! sizes { ($($t:ty => $s:literal),+ $(,)?) => { $(impl Size for $t { const S: i64 = $s; fn show(&self) -> i64 { Self::S + *self as i64 } })+ } }
sizes!(u8 => 1, i32 => 4, i64 => 8,);
macro_rules! make { ($name:ident, $($k:pat => $v:expr),*) => { macro_rules! $name { ($e:expr) => { match $e { $($k => $v),* } } } } }
make!(kind, 0 => 10i64, 1 | 2 => 20, 500..=600 => 500, _ => -1);
macro_rules! brk { ($l:lifetime, $c:expr) => { if $c { break $l; } } }
macro_rules! nest { ($($g:ident: [$($i:expr),*]);* $(;)?) => { $( let $g = [$($i),*]; let mut s = 0i64; for_each!(x in $g => { s += x; }); sp(s); )* } }
macro_rules! for_each { ($p:ident in $a:expr => $b:block) => {{ let arr = &$a; let mut i = 0; while i < arr.len() { let $p = arr[i]; $b i += 1; } }} }
macro_rules! rev { ([] $($r:expr),*) => { [$($r),*] }; ([$h:expr $(, $t:expr)*] $($r:expr),*) => { rev!([$($t),*] $h $(, $r)*) }; }
macro_rules! maxm { ($x:expr) => { $x }; ($x:expr, $($r:expr),+) => {{ let a = $x; let b = maxm!($($r),+); if a > b { a } else { b } }} }
fn gen<T: Size>(t: T) -> i64 { let f = |k: i64| maxm!(t.show(), k, T::S); f(6) }
fn side(n: &mut i64) -> i64 { *n += 1; *n }
mod m { macro_rules! inner { () => { 77i64 } } pub fn f() -> i64 { inner!() } pub(crate) use inner; }
use m::inner as other;
fn main() {
    sp(count!(a (b c) [d] {} + ,)); let mut p = 1i64; let mut q = 2i64; let t = 9i64; swap!(p, q); sp(p); sp(q); sp(t); ch(10);
    let a = A::new(); let b = B::new(); sp(a.x + a.y.0 + (a.y.1).0); sp(b.q); sp(A::FIELDS); ch(10);
    sp(3u8.show()); sp(gen(5i32)); sp(gen(0u8)); sp(kind!(2i64)); sp(kind!(500i64)); sp(kind!(7i64)); ch(10);
    let mut i = 0i64; 'o: loop { loop { i += 1; brk!('o, i > 5); } } sp(i);
    nest! { u: [1i64, 2, 3]; v: [twice!(4 + 1), -3]; }
    let r = rev!([1i64, 2, 3 + 4]); sp(r[0]); sp(r[2]); ch(10);
    let mut n = 0; sp(maxm!(side(&mut n), side(&mut n), 1)); sp(n);
    let z = match D(40) { ref d if matches!(d.0, 1..=50) => twice!(d.0 - 1), _ => 0 }; sp(z);
    { let _g = D(twice!(D(1).0)); assert!(_g.0 == 2); assert_eq!(D(3).0, 3, "x"); ch(33); } ch(10);
    st(stringify!(a + b)); st(concat!("x", 1, true, 'c')); sp(line!() as i64); sp(other!() + m::f()); ch(10);
    let c = if cfg!(debug_assertions) { 1 } else { 0 }; sp(c); let u: i64 = if n > 100 { unreachable!() } else { todo_or(n) }; sp(u); ch(10);
    let bad = [1, 2]; let ix = n as usize; if ix > 1 { panic!("bye"); } sp(bad[ix]);
}
fn todo_or(n: i64) -> i64 { if n < 0 { todo!() } n }
