// `let .. else`.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// simple
mod s0 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { return -1; }; x + 1 } pub fn main() { say(f(Some(3))); say(f(None)); }
}
// in loop
mod s1 {
use super::*;
pub fn main() { let mut i = 0; let mut s = 0; loop { i += 1; let 1..=5 = i else { break }; let (1 | 3) = i else { continue; }; s += i; } say(s); say(i); }
}
// enum and tuple
mod s2 {
use super::*;
enum E { A(i64, u8), B, C { x: i64 } } fn f(e: E, b: bool) -> i64 { let (E::A(x, y), true) = (e, b) else { return 0; }; x * 10 + y as i64 } fn g(e: &E) -> i64 { let E::C { x } = e else { return -1 }; *x } pub fn main() { say(f(E::A(1, 2), true)); say(f(E::A(1, 2), false)); say(f(E::B, true)); say(g(&E::C { x: 7 })); say(g(&E::B)); }
}
// outer name in else
mod s3 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f(x: Option<i64>) -> i64 { let y = 5; let Some(y) = x else { return y; }; y } pub fn main() { say(f(Some(1))); say(f(None)); }
}
// drop order value
mod s4 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D), B(D) } fn mk(b: bool) -> E { if b { E::A(D(1)) } else { E::B(D(2)) } } fn f(b: bool) { let k = D(9); let E::A(d) = mk(b) else { say(50); return; }; say(60); say(d.0); } pub fn main() { f(true); f(false); }
}
// drop order temporaries
mod s5 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } impl D { fn get(&self) -> Option<i64> { if self.0 > 5 { Some(self.0) } else { None } } } fn f(n: i64) { let k = D(100); let Some(x) = D(n).get() else { say(50); return; }; say(60); say(x); } pub fn main() { f(7); f(3); }
}
// by ref extended
mod s6 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D), B(D) } fn mk(b: bool) -> E { if b { E::A(D(1)) } else { E::B(D(2)) } } fn f(b: bool) { let k = D(9); let E::A(ref d) = mk(b) else { say(50); return; }; say(60); say(d.0); } pub fn main() { f(true); f(false); }
}
// reference extended
mod s7 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D), B(D) } fn mk(b: bool) -> E { if b { E::A(D(1)) } else { E::B(D(2)) } } fn f(b: bool) { let k = D(9); let E::A(d) = &mk(b) else { say(50); return; }; say(60); say(d.0); } pub fn main() { f(true); f(false); }
}
// place stays
mod s8 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D), B(D) } fn mk(b: bool) -> E { if b { E::A(D(1)) } else { E::B(D(2)) } } fn f(b: bool) { let e = mk(b); let E::A(d) = e else { say(50); return; }; say(60); say(d.0); } pub fn main() { f(true); f(false); }
}
// place used in else
mod s9 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D), B(D) } fn mk(b: bool) -> E { if b { E::A(D(1)) } else { E::B(D(2)) } } fn eat(e: E) { say(70); } fn f(b: bool) { let e = mk(b); let E::A(d) = e else { eat(e); say(50); return; }; say(60); say(d.0); } pub fn main() { f(true); f(false); }
}
// partial moves
mod s10 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn f(n: i64) { let (a, _, 1) = (D(1), D(2), n) else { say(50); return; }; say(60); say(a.0); } pub fn main() { f(1); f(2); }
}
// irrefutable
mod s11 {
use super::*;
pub fn main() { let x = 5 else { return; }; say(x); let (a, b) = (1, 2) else { return }; say(a + b); }
}
// paren before else
mod s12 {
use super::*;
struct S { x: i64 } pub fn main() { let S { x: 1 } = (S { x: 1 }) else { return }; say(1); }
}
// lazy bool in parens
mod s13 {
use super::*;
pub fn main() { let true = (true && false) else { say(3); return }; say(1); }
}
// lazy or nested
mod s14 {
use super::*;
fn t(b: bool) -> bool { b } pub fn main() { let true = t(true && true) else { say(3); return }; say(1); let true = !false | (false || true) else { return }; say(2); }
}
// with type
mod s15 {
use super::*;
pub fn main() { let 1u8 = 1 else { return }; let (a, 2): (i64, i64) = (1, 2) else { say(9); return }; say(a); }
}
// generic
mod s16 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f<T>(o: Option<T>, d: T) -> T { let Some(x) = o else { return d; }; x } struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } pub fn main() { say(f(Some(3), 4)); say(f(None, 4u8) as i64); say(f(None, D(5)).0); say(f(Some(D(6)), D(7)).0); }
}
// closure
mod s17 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; pub fn main() { let f = |o: Option<i64>| { let Some(x) = o else { return -5; }; x }; say(f(Some(2))); say(f(None)); }
}
// captures in closure
mod s18 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; pub fn main() { let k = 7; let f = |o: Option<i64>| { let Some(x) = o else { return k; }; x + k }; say(f(Some(2))); say(f(None)); }
}
// same name shadow in closure
mod s19 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; pub fn main() { let x = 7; let f = move |o: Option<i64>| -> i64 { let Some(x) = o else { return x; }; x }; say(f(Some(2))); say(f(None)); }
}
// macro
mod s20 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; macro_rules! get { ($p:pat, $e:expr, $x:expr) => { let $p = $e else { return $x; }; }; } fn f(o: Option<i64>) -> i64 { get!(Some(y), o, 3); y } pub fn main() { say(f(Some(2))); say(f(None)); }
}
// macro hygiene
mod s21 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; macro_rules! get { ($e:expr, $x:ident) => { let Some(t) = $e else { return $x; }; let $x = t; }; } fn f(o: Option<i64>, t: i64) -> i64 { get!(o, t); t } pub fn main() { say(f(Some(2), 4)); say(f(None, 5)); }
}
// macro stmt fragment
mod s22 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; macro_rules! s { ($s:stmt) => { $s; }; } fn f(o: Option<i64>) -> i64 { s!(let Some(y) = o else { return 1 }); y } pub fn main() { say(f(None)); }
}
// else is endless
mod s23 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { loop {} }; x } pub fn main() { say(f(Some(3))); }
}
// else panics
mod s24 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { panic!("no") }; x } pub fn main() { say(f(Some(3))); }
}
// else diverges by if
mod s25 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>, b: bool) -> i64 { let Some(x) = o else { if b { return 1 } else { return 2 } }; x } pub fn main() { say(f(None, true)); say(f(None, false)); say(f(Some(5), false)); }
}
// never init
mod s26 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f() -> i64 { let Some(x) = (return 3) else { return 4 }; x } pub fn main() { say(f()); }
}
// question in struct shorthand
mod s27 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; struct P { x: i64, y: Option<i64> } fn f(p: P) -> i64 { let P { x, y: Some(y) } = p else { return 0 }; x * 10 + y } pub fn main() { say(f(P { x: 1, y: Some(2) })); say(f(P { x: 1, y: None })); }
}
// nested else
mod s28 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; fn f(a: Option<i64>, b: Option<i64>) -> i64 { let Some(x) = a else { let Some(y) = b else { return 0 }; return y; }; x } pub fn main() { say(f(None, None)); say(f(None, Some(2))); say(f(Some(1), None)); }
}
// drops in else locals
mod s29 {
use super::*;
enum Option<T> { None, Some(T) } use Option::*; struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn f(o: Option<D>) { let a = D(1); let Some(x) = o else { let b = D(2); let c = D(3); return; }; let z = D(4); } pub fn main() { f(Some(D(10))); f(None); }
}
// drops in loop
mod s30 {
use super::*;
enum Result<T, E> { Ok(T), Err(E) } use Result::*; struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn mk(i: i64) -> Result<D, D> { if i % 2 == 0 { Ok(D(i)) } else { Err(D(i + 100)) } } pub fn main() { for i in 0..5 { let Ok(d) = mk(i) else { say(-1); continue }; say(-2); } let mut i = 0; loop { i += 1; let Err(d) = mk(i) else { break }; } }
}
// or pattern drops
mod s31 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D), B(D), C } fn f(e: E) { let (E::A(d) | E::B(d)) = e else { say(-1); return }; say(d.0 + 100); } pub fn main() { f(E::A(D(1))); f(E::B(D(2))); f(E::C); }
}
// assign else
mod s32 {
use super::*;
pub fn main() { let mut x = 1; let 1 = x else { return }; x = 2; let 1 = x else { say(x); return }; }
}
// base rest fail
mod s33 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(b: bool) -> bool { b } fn f(b: bool) { let (G { x, y }, true) = (G { x: D(1), ..G { x: D(2), y: D(3) } }, t(b)) else { say(50); return; }; say(60); } pub fn main() { f(true); f(false); }
}
// base rest fail ref
mod s34 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(b: bool) -> bool { b } fn f(b: bool) { let (G { ref x, y }, true) = (G { x: D(1), ..G { x: D(2), y: D(3) } }, t(b)) else { say(50); return; }; say(60); } pub fn main() { f(true); f(false); }
}
// plain let ref
mod s35 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(b: bool) -> bool { b } fn f(b: bool) { let (G { ref x, y }, _) = (G { x: D(1), ..G { x: D(2), y: D(3) } }, t(b)); say(60); } pub fn main() { f(true); f(false); }
}
// plain let
mod s36 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(b: bool) -> bool { b } fn f(b: bool) { let (G { x, .. }, _) = (G { x: D(1), ..G { x: D(2), y: D(3) } }, t(b)); say(60); } pub fn main() { f(true); f(false); }
}
// arg temp ref
mod s37 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(d: &D) -> bool { d.0 > 5 } fn f(b: i64) { let (G { ref x, y }, true) = (G { x: D(1), y: D(3) }, t(&D(b))) else { say(50); return; }; say(60); } pub fn main() { f(7); f(3); }
}
// arg temp borrowed extended
mod s38 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(d: &D) -> bool { d.0 > 5 } fn f(b: i64) { let (r, true) = (&G { x: D(1), y: D(3) }, t(&D(b))) else { say(50); return; }; say(60); } pub fn main() { f(7); f(3); }
}
// arg temp value
mod s39 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct G { x: D, y: D } fn t(d: &D) -> bool { d.0 > 5 } fn f(b: i64) { let (G { x, y }, true) = (G { x: D(1), y: D(3) }, t(&D(b))) else { say(50); return; }; say(60); } pub fn main() { f(7); f(3); }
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
    s30::main(); ch(10);
    s31::main(); ch(10);
    s32::main(); ch(10);
    s33::main(); ch(10);
    s34::main(); ch(10);
    s35::main(); ch(10);
    s36::main(); ch(10);
    s37::main(); ch(10);
    s38::main(); ch(10);
    s39::main(); ch(10);
}
