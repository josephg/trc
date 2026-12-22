// Type arguments after a constructor.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// targs on unit variant
mod s0 {
use super::*;
enum Opt<T> { None, Some(T) } pub fn main() { let x = Opt::None::<u8>; let y = Opt::Some::<u16>(3); say(core::mem::size_of::<Opt<u16>>() as i64); }
}
// targs settle
mod s1 {
use super::*;
enum Opt<T> { None, Some(T) } fn f<T>(x: Opt<T>) -> i64 { core::mem::size_of::<T>() as i64 } pub fn main() { say(f(Opt::None::<u32>)); say(f(Opt::<u16>::None)); }
}
// glob
mod s2 {
use super::*;
enum Opt<T> { None, Some(T) } use Opt::*; fn f<T>(x: Opt<T>) -> i64 { core::mem::size_of::<T>() as i64 } pub fn main() { say(f(None::<u32>)); say(f(Some::<u16>(4))); say(f(self::None::<u8>)); }
}
// use names
mod s3 {
use super::*;
enum Opt<T> { None, Some(T) } use Opt::{None, Some}; fn f<T>(x: Opt<T>) -> i64 { core::mem::size_of::<T>() as i64 } pub fn main() { say(f(None::<u32>)); say(f(Some::<u16>(4))); say(f(self::None::<u8>)); }
}
// use module
mod s4 {
use super::*;
mod m { pub enum Opt<T> { None, Some(T) } } use m::Opt::{None, Some}; use m::Opt; fn f<T>(x: Opt<T>) -> i64 { core::mem::size_of::<T>() as i64 } pub fn main() { say(f(None::<u32>)); say(f(Some::<u16>(4))); say(f(m::Opt::None::<u8>)); say(f(m::Opt::<u64>::None)); }
}
// pattern
mod s5 {
use super::*;
enum Opt<T> { None, Some(T) } pub fn main() { let x = Opt::Some(3u8); match x { Opt::None::<u8> => say(1), Opt::Some::<u8>(y) => say(y as i64) } }
}
// pattern glob
mod s6 {
use super::*;
enum Opt<T> { None, Some(T) } use Opt::*; pub fn main() { let x = Some(3u8); match x { None::<u8> => say(1), Some::<u8>(y) => say(y as i64) } if let Some::<u8>(z) = Some(5) { say(z as i64); } }
}
// as fn value
mod s7 {
use super::*;
enum Opt<T> { None, Some(T) } use Opt::*; fn ap<T, F: Fn(T) -> Opt<T>>(f: F, x: T) -> Opt<T> { f(x) } pub fn main() { if let Some(x) = ap(Some::<u16>, 7) { say(x as i64); } if let Some(x) = ap(Opt::Some::<u16>, 7) { say(x as i64); } }
}
// struct variant
mod s8 {
use super::*;
enum E<T> { A { x: T }, B } pub fn main() { let x = E::A::<u16> { x: 3 }; let y = E::<u16>::A { x: 3 }; match x { E::A::<u16> { x } => say(x as i64), E::B => {} } }
}
// struct ctor
mod s9 {
use super::*;
struct S<T>(T); struct U<T> { x: T } pub fn main() { let x = S::<u16>(3); let y = U::<u16> { x: 4 }; let f = S::<u8>; say(f(3).0 as i64); let S::<u16>(z) = x; let U::<u16> { x: q } = y; say(z as i64 + q as i64); }
}
// Self
mod s10 {
use super::*;
enum Opt<T> { None, Some(T) } impl<T> Opt<T> { fn n() -> Self { Self::None } fn m(self) -> i64 { core::mem::size_of::<T>() as i64 } } pub fn main() { say(Opt::<u8>::n().m()); say(Opt::None::<u32>.m()); }
}
// alias
mod s11 {
use super::*;
enum Opt<T> { None, Some(T) } type O = Opt<u8>; pub fn main() { let x = O::None; let y = O::Some(4); if let O::Some(x) = y { say(x as i64); } }
}
// underscore
mod s12 {
use super::*;
enum Opt<T> { None, Some(T) } pub fn main() { let mut x = Opt::None::<_>; x = Opt::Some(4u8); if let Opt::Some(z) = x { say(z as i64); } }
}
// targs on type and variant expr with field access
mod s13 {
use super::*;
enum Opt<T> { None, Some(T) } use Opt::*; impl<T> Opt<T> { fn isn(&self) -> bool { match self { None => true, _ => false } } } pub fn main() { say(None::<u8>.isn() as i64); say(Opt::None::<u8>.isn() as i64); say(if None::<u8>.isn() { 4 } else { 5 }); }
}
// const args list
mod s14 {
use super::*;
enum Opt<T> { None, Some(T) } use Opt::*; pub fn main() { let a = [None::<u8>, None, Some(3)]; let (b, c) = (None::<u8>, 4); let mut n = 0; for i in 0..3usize { if let Some(x) = a[i] { n += x as i64; } } say(n); }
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
}
