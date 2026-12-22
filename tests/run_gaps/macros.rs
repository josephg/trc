// What tests/run_gaps has, through macros.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// assign expr fragment tuple
mod s0 {
use super::*;
macro_rules! set { ($p:expr, $v:expr) => { $p = $v; }; } pub fn main() { let (mut a, mut b) = (1, 2); set!((a, b), (b, a)); say(a); say(b); set!([a, b], [5, 6]); say(a * 10 + b); set!(a, 9); say(a); set!((a), 4); say(a); }
}
// assign tokens
mod s1 {
use super::*;
macro_rules! swap { ($a:ident, $b:ident) => { ($a, $b) = ($b, $a); }; } pub fn main() { let (mut a, mut b) = (1, 2); swap!(a, b); say(a); say(b); }
}
// assign fragment inside tuple
mod s2 {
use super::*;
macro_rules! two { ($a:expr, $b:expr, $v:expr) => { ($a, $b, _) = $v }; } struct S { x: i64, y: [i64; 2] } pub fn main() { let mut s = S { x: 0, y: [0, 0] }; two!(s.x, s.y[1], (4, 5, 6)); say(s.x); say(s.y[1]); two!((s.x, _), s.y[0], ((7, 8), 9, 1)); say(s.x); say(s.y[0]); }
}
// underscore assign
mod s3 {
use super::*;
macro_rules! ig { ($($e:expr),*) => { $(_ = $e;)* }; } fn f(n: i64) -> i64 { say(n); n } pub fn main() { ig!(f(1), f(2)); let x = 3; ig!(x); }
}
// assign struct
mod s4 {
use super::*;
struct S { x: i64, y: i64 } macro_rules! un { ($t:ident, $a:expr, $b:expr, $v:expr) => { $t { x: $a, y: $b } = $v; $t { x: $a, .. } = $v; }; } pub fn main() { let (mut a, mut b) = (0, 0); un!(S, a, b, S { x: 1, y: 2 }); say(a); say(b); }
}
// assign struct expr fragment
mod s5 {
use super::*;
struct S { x: i64, y: i64 } macro_rules! set { ($p:expr, $v:expr) => { $p = $v; }; } pub fn main() { let (mut a, mut b) = (0, 0); set!(S { x: a, y: b }, S { x: 1, y: 2 }); say(a); say(b); }
}
// hygiene in assign
mod s6 {
use super::*;
macro_rules! h { ($a:ident) => { let mut t = 0; ($a, t) = (t + 5, $a); say(t); }; } pub fn main() { let mut a = 1; let t = 77; h!(a); say(a); say(t); }
}
// assign through macro place
mod s7 {
use super::*;
macro_rules! p { ($s:ident) => { $s.0 }; } pub fn main() { let mut s = (1, 2); let mut b = 0; (p!(s), b) = (3, 4); say(s.0); say(b); }
}
// or fragment with guard
mod s8 {
use super::*;
macro_rules! m { ($e:expr, $p:pat, $x:ident, $g:expr) => { match $e { $p if $g => say($x), _ => say(-1) } }; } pub fn main() { m!((1, 2), (x, _) | (_, x), x, x == 2); m!((1, 2), (x, _) | (_, x), x, x == 1); m!((1, 2), (x, _) | (_, x), x, x == 3); }
}
// nested or fragment with guard
mod s9 {
use super::*;
macro_rules! m { ($e:expr, $p:pat, $x:ident, $g:expr) => { match ($e, 5) { ($p, _) if $g => say($x), _ => say(-1) } }; } pub fn main() { m!((1, 2), (x, _) | (_, x), x, x == 2); m!((1, 2), ((x, _) | (_, x)), x, x == 2); m!((1, 2), (x, _) | (_, x), x, x == 3); }
}
// or from pattern macro with guard
mod s10 {
use super::*;
macro_rules! p { ($x:ident) => { ($x, _) | (_, $x) }; } pub fn main() { match (1, 2) { p!(x) if x == 2 => say(x), _ => say(-1) } match ((1, 2), 3) { (p!(x), _) if x == 2 => say(x), _ => say(-1) } match ((1, 2), 3) { (p!(x), _) | (_, x) if false => say(9), _ => say(-1) } }
}
// pattern macro no alternatives
mod s11 {
use super::*;
macro_rules! p { ($x:ident) => { ($x, _) }; } pub fn main() { match (1, 2) { p!(x) if x == 2 => say(x), p!(x) if x == 1 => say(x + 10), _ => say(-1) } }
}
// pattern macro and alternatives
mod s12 {
use super::*;
macro_rules! p { ($x:pat) => { ($x, 1) }; } pub fn main() { for i in 0..4i64 { match ((i, 1), i) { (p!(1 | 2), x) | (p!(x), 3) if x != 2 => say(x), (p!(0 | 1 | 2), _) => say(50), _ => say(60) } } }
}
// hygienic same names are two
mod s13 {
use super::*;
macro_rules! p { ($a:ident) => { (x, $a) }; } pub fn main() { let p!(x) = (1, 2); say(x); }
}
// hygienic same param
mod s14 {
use super::*;
macro_rules! f { ($a:ident) => { fn g(x: i64, $a: i64) -> i64 { x * 10 + $a } }; } f!(x); pub fn main() { say(g(1, 2)); }
}
// diverge by macro
mod s15 {
use super::*;
macro_rules! ret { ($e:expr) => { return $e }; } fn f(c: bool) -> i64 { let x: i64 = if c { ret!(3); } else { 4 }; x + 1 } fn g() -> i64 { ret!(5); } pub fn main() { say(f(true)); say(f(false)); say(g()); }
}
// panic is never
mod s16 {
use super::*;
fn f(c: bool) -> i64 { if c { 1 } else { panic!("no"); } } fn g(c: bool) -> i64 { let x: i64 = { if !c { unreachable!(); } 7 }; x } fn h(o: Option_) -> i64 { let v = match o { Option_::A(v) => v, Option_::B => { panic!("x {}", 1); } }; v } enum Option_ { A(i64), B } pub fn main() { say(f(true)); say(g(true)); say(h(Option_::A(3))); }
}
// panic then block value
mod s17 {
use super::*;
fn f(c: bool) -> i64 { if c { return 1; } let x: i64 = { panic!(); }; } fn g() -> (i64, u8) { let (a, b) = { todo!() }; (a, b) } pub fn main() { say(f(true)); }
}
// panic argument
mod s18 {
use super::*;
fn f(c: bool) -> i64 { if c { 1 } else { let (a, b): (i64, i64) = unimplemented!("a"); a } } pub fn main() { say(f(true)); }
}
// open operand settled in macro
mod s19 {
use super::*;
trait Conv<T> { fn conv(self) -> T; } impl Conv<u8> for i64 { fn conv(self) -> u8 { 1 } } impl Conv<u16> for i64 { fn conv(self) -> u16 { 2 } } macro_rules! add { ($a:expr, $b:expr) => { { let r = $b; let s: u8 = r; $a + r } }; } fn id<T>(t: T) -> T { t } macro_rules! one { () => { id(1) } } pub fn main() { let x = add!(1u8, 5i64.conv()); say(x as i64); let y = 1u8 + one!(); say(y as i64); }
}
// expected in macro then source operand
mod s20 {
use super::*;
fn d<T: Df>() -> T { T::df() } trait Df { fn df() -> Self; } impl Df for u8 { fn df() -> u8 { 3 } } impl Df for i64 { fn df() -> i64 { 4 } } macro_rules! k { ($e:expr) => { { let q: i64 = $e; q } }; } pub fn main() { let x = 1i64 + k!(d()); say(x); let b = 1i64 < k!(d()) && 2 > 1; say(b as i64); }
}
// holes in macro types
mod s21 {
use super::*;
struct P<T>(T); macro_rules! l { ($t:ty) => { { let P(x): P<$t> = P(3i64); x } }; } macro_rules! h { () => { _ } } pub fn main() { say(l!(_)); let v: (i64, h!()) = (1, 2u8); say(v.1 as i64); }
}
// ctor args in macro
mod s22 {
use super::*;
enum Opt<T> { None, Some(T) } macro_rules! none { ($t:ty) => { Opt::None::<$t> }; } pub fn main() { match none!(u32) { Opt::None => say(1), Opt::Some(x) => say(x as i64) } }
}
// clone impls by macro
mod s23 {
use super::*;
struct A(i64); struct B(u8); macro_rules! cl { ($($t:ident),*) => { $(impl Clone for $t { fn clone(&self) -> $t { say(8); $t(self.0) } })* }; } cl!(A, B); pub fn main() { let a = A(3); say(a.clone().0); say(B(4).clone().0 as i64); }
}
// copy impls by macro
mod s24 {
use super::*;
struct A(i64); macro_rules! cl { ($($t:ident),*) => { $(impl Clone for $t { fn clone(&self) -> $t { *self } } impl Copy for $t {})* }; } cl!(A); pub fn main() { let a = A(3); let b = a; say(a.0 + b.0); }
}
// method value by macro
mod s25 {
use super::*;
macro_rules! w { ($t:ident, $m:ident) => { $t::$m }; ($t:ty) => { <$t>::wrapping_neg } } fn ap(f: fn(i64, i64) -> i64) -> i64 { f(3, 4) } pub fn main() { say(ap(w!(i64, wrapping_mul))); let g = w!(i64); say(g(3)); }
}
// drops guard alternatives
mod s26 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } macro_rules! p { ($x:ident) => { ($x, _) | (_, $x) }; } pub fn main() { match ((D(1), D(2)), D(3)) { (p!(x), _) if x.0 == 2 => say(x.0 + 50), _ => say(99) } }
}
// loop label macro break
mod s27 {
use super::*;
macro_rules! lp { ($e:expr) => { 'a: loop { if $e { break 'a 5; } } }; } pub fn main() { say(lp!(true)); let x: i64 = loop { macro_rules! b { ($v:expr) => { break $v }; } b!(3); }; say(x); }
}
// struct shorthand assign
mod s28 {
use super::*;
struct S { x: i64, y: i64 } macro_rules! sh { ($x:ident) => { S { $x, .. } = S { x: 6, y: 7 }; }; } pub fn main() { let mut x = 0; sh!(x); say(x); }
}
// path fragment ctor assign
mod s29 {
use super::*;
struct S(i64, i64); macro_rules! sh { ($p:path, $x:ident) => { $p($x, _) = S(6, 7); }; } pub fn main() { let mut x = 0; sh!(S, x); say(x); }
}
fn main() {
    s0::main(); ch(10);
    s1::main(); ch(10);
    s2::main(); ch(10);
    s3::main(); ch(10);
    s4::main(); ch(10);
    s5::main(); ch(10);
    s6::main(); ch(10);
    s7::main(); ch(10);
    s8::main(); ch(10);
    s9::main(); ch(10);
    s10::main(); ch(10);
    s11::main(); ch(10);
    s12::main(); ch(10);
    s13::main(); ch(10);
    s14::main(); ch(10);
    s15::main(); ch(10);
    s16::main(); ch(10);
    s17::main(); ch(10);
    s18::main(); ch(10);
    s19::main(); ch(10);
    s20::main(); ch(10);
    s21::main(); ch(10);
    s22::main(); ch(10);
    s23::main(); ch(10);
    s24::main(); ch(10);
    s25::main(); ch(10);
    s26::main(); ch(10);
    s27::main(); ch(10);
    s28::main(); ch(10);
    s29::main(); ch(10);
}
