// Expressions of type `!`, and what diverges.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// let tuple of never, used
mod s0 {
use super::*;
fn f() { let (a, b) = return; let c: u8 = a; let d: u16 = b; }

pub fn main() {}
}
// let struct of never
mod s1 {
use super::*;
struct S { x: u8, y: u16 } fn f() { let S { x, y } = return; let z = x; }

pub fn main() {}
}
// match never
mod s2 {
use super::*;
enum O<T> { N, S(T) } fn f() -> u8 { match ({ return 3; }) { O::S(x) => x, O::N => 4 } } pub fn main() { say(f() as i64); }
}
// match never binding
mod s3 {
use super::*;
fn f() -> u8 { match return 3 { x => 1 } } pub fn main() { say(f() as i64); }
}
// match never literal
mod s4 {
use super::*;
fn f() -> u8 { match return 3 { 1 => 1, _ => 2 } } pub fn main() { say(f() as i64); }
}
// match never bool
mod s5 {
use super::*;
fn f() -> u8 { match return 3 { true => 1, false => 2 } } pub fn main() { say(f() as i64); }
}
// match never empty
mod s6 {
use super::*;
fn f() -> u8 { match return 3 { } } pub fn main() { say(f() as i64); }
}
// if let never
mod s7 {
use super::*;
enum O<T> { N, S(T) } fn f() -> u8 { if let O::S(x) = return 3 { x } else { 7 } } pub fn main() { say(f() as i64); }
}
// let x = never; assign
mod s8 {
use super::*;
fn f() -> u8 { let mut x = return 3; x = 5u8; x } pub fn main() { say(f() as i64); }
}
// never ==
mod s9 {
use super::*;
fn f() -> bool { 1u8 == return true } pub fn main() { say(f() as i64); }
}
// not never
mod s10 {
use super::*;
fn f() -> i8 { !return 2 } pub fn main() { say(f() as i64); }
}
// not never bool
mod s11 {
use super::*;
fn f() -> bool { !return true } pub fn main() { say(f() as i64); }
}
// ref never
mod s12 {
use super::*;
fn f() -> bool { &return true; false } pub fn main() { say(f() as i64); }
}
// ref never let
mod s13 {
use super::*;
fn f() -> bool { let x = &return true; false } pub fn main() { say(f() as i64); }
}
// tuple never
mod s14 {
use super::*;
fn f() -> bool { (return true, 1u8); false } pub fn main() { say(f() as i64); }
}
// tuple never let
mod s15 {
use super::*;
fn f() -> bool { let (a, b) = (return true, 1u8); let c: u8 = a; false } pub fn main() { say(f() as i64); }
}
// tuple never let 2
mod s16 {
use super::*;
fn f() -> bool { let t = (1u8, return true); t.0 == 1 } pub fn main() { say(f() as i64); }
}
// tuple mid with ok rest
mod s17 {
use super::*;
fn f() -> (u8, u16) { (return (1, 2), 3) } pub fn main() { say(f().1 as i64); }
}
// array never
mod s18 {
use super::*;
fn f() -> bool { let a = [return true, 1u8]; a[0] == 1u8 } pub fn main() { say(f() as i64); }
}
// array never last
mod s19 {
use super::*;
fn f() -> bool { let a = [1u8, return true]; a[0] == 1u8 } pub fn main() { say(f() as i64); }
}
// array all never
mod s20 {
use super::*;
fn f() -> bool { let a = [return true]; false } pub fn main() { say(f() as i64); }
}
// array repeat never
mod s21 {
use super::*;
fn f() -> bool { let a = [return true; 3]; false } pub fn main() { say(f() as i64); }
}
// cast never
mod s22 {
use super::*;
fn f() -> u8 { (return 2) as u8 } pub fn main() { say(f() as i64); }
}
// generic call never
mod s23 {
use super::*;
fn id<T>(x: T) -> T { x } fn f() -> u8 { id(return 2); 3 } pub fn main() { say(f() as i64); }
}
// closure returning never
mod s24 {
use super::*;
pub fn main() { let f = || loop {}; if false { f() } }
}
// closure returning never 2
mod s25 {
use super::*;
fn f(c: bool) -> i32 { let g = || -> i32 { return 5; }; g() } pub fn main() { say(f(true) as i64); }
}
// closure return and never
mod s26 {
use super::*;
pub fn main() { let f = |c: bool| { if c { return 3u8; } loop {} }; say(f(true) as i64); }
}
// return in && right
mod s27 {
use super::*;
fn f() -> i32 { let a = true && return 2; 5 }  pub fn main() { say(f() as i64); }
}
// return in && left
mod s28 {
use super::*;
fn f() -> i32 { let a = (return 2) && true; }  pub fn main() { say(f() as i64); }
}
// for never
mod s29 {
use super::*;
fn f() -> i32 { for i in 0..return 2 { } 4 } pub fn main() { say(f() as i64); }
}
// for never lo
mod s30 {
use super::*;
fn f() -> i32 { for i in (return 2)..5 { } 4 } pub fn main() { say(f() as i64); }
}
// struct base never
mod s31 {
use super::*;
struct S { x: u8, y: u16 } fn f() -> S { S { x: 1, ..return S { x: 1, y: 2 } } } pub fn main() { say(f().y as i64); }
}
// struct field never
mod s32 {
use super::*;
struct S { x: u8, y: u16 } fn f() -> S { S { x: return S { x: 1, y: 2 }, y: 5 } } pub fn main() { say(f().y as i64); }
}
// unit struct
mod s33 {
use super::*;
struct S(); fn f() -> S { S { ..return S() } } pub fn main() { f(); say(2); }
}
// block value
mod s34 {
use super::*;
fn f() -> u8 { let x: u16 = { return 3; }; 5 } pub fn main() { say(f() as i64); }
}
// block value break
mod s35 {
use super::*;
fn f() -> u8 { loop { let x: u16 = { break; }; } 5 } pub fn main() { say(f() as i64); }
}
// break value from diverging
mod s36 {
use super::*;
fn f() -> u8 { let y: u16 = loop { break ({ break 7; }); }; y as u8 } pub fn main() { say(f() as i64); }
}
// break value from diverging inferred
mod s37 {
use super::*;
fn f() -> u8 { let y = loop { break ({ break 7u16; }); }; y as u8 } pub fn main() { say(f() as i64); }
}
// break only diverging
mod s38 {
use super::*;
fn f() -> u8 { let y = loop { break ({ return 7; }); }; 4 } pub fn main() { say(f() as i64); }
}
// break only diverging expected
mod s39 {
use super::*;
fn f() -> u8 { let y: u16 = loop { break ({ return 7; }); }; 4 } pub fn main() { say(f() as i64); }
}
// break only diverging expected tail
mod s40 {
use super::*;
fn f() -> u8 { loop { break ({ return 7; }); } } pub fn main() { say(f() as i64); }
}
// nested blocks
mod s41 {
use super::*;
fn f() -> u8 { let y: u16 = { { { return 7; } } }; 4 } pub fn main() { say(f() as i64); }
}
// diverge then item
mod s42 {
use super::*;
fn f() -> u8 { { return 7; let x = 1; } } pub fn main() { say(f() as i64); }
}
// diverge then stmt block;
mod s43 {
use super::*;
fn f() -> u8 { { return 7; {}; } } pub fn main() { say(f() as i64); }
}
// unsafe block
mod s44 {
use super::*;
fn f() -> u8 { let x: u16 = unsafe { return 7; }; 1 } pub fn main() { say(f() as i64); }
}
// label
mod s45 {
use super::*;
fn f() -> u8 { let x: u16 = 'a: loop { loop { break 'a ({ return 5; }); } }; 1 } pub fn main() { say(f() as i64); }
}
// never fn
mod s46 {
use super::*;
fn n() -> ! { loop {} } fn f(c: bool) -> u8 { let x: u16 = if c { n() } else { 4 }; x as u8 } pub fn main() { say(f(false) as i64); }
}
// never fn stmt
mod s47 {
use super::*;
fn n() -> ! { loop {} } fn f(c: bool) -> u8 { if c { n(); } else { return 4; } } pub fn main() { say(f(false) as i64); }
}
// never fn arg
mod s48 {
use super::*;
fn n() -> ! { loop {} } fn g(a: u8, b: u8) -> u8 { a } fn f(c: bool) -> u8 { if c { g(n(), 3) } else { return 4; } } pub fn main() { say(f(false) as i64); }
}
// never fn arg end
mod s49 {
use super::*;
fn n() -> ! { loop {} } fn g(a: u8, b: u8) -> u8 { a } fn f(c: bool) -> u8 { if c { g(n(), 3); } else { return 4; } } pub fn main() { say(f(false) as i64); }
}
// never == never
mod s50 {
use super::*;
fn f() -> bool { (return true) == (return false) } pub fn main() { say(f() as i64); }
}
// = never
mod s51 {
use super::*;
fn f(mut a: u8) -> u8 { a = return 3; 5 } pub fn main() { say(f(1) as i64); }
}
// a < never
mod s52 {
use super::*;
fn f(a: u8) -> u8 { let b = a < return 3; 5 } pub fn main() { say(f(1) as i64); }
}
// ptr == never
mod s53 {
use super::*;
fn f(a: *const u8) -> u8 { let b = a == return 3; 5 } pub fn main() { say(f(0 as *const u8) as i64); }
}
// cast never to ptr 2
mod s54 {
use super::*;
fn f(a: *const u8) -> u8 { let b = (return 3) as *const u8; 5 } pub fn main() { say(f(0 as *const u8) as i64); }
}
// cast never to char
mod s55 {
use super::*;
fn f(a: *const u8) -> u8 { let b = (return 3) as char; 5 } pub fn main() { say(f(0 as *const u8) as i64); }
}
// neg block never
mod s56 {
use super::*;
fn f() -> i8 { -{ return 2 } }

pub fn main() {}
}
// not block never
mod s57 {
use super::*;
fn f() -> i8 { !{ return 2 } } pub fn main() { say(f() as i64); }
}
// ref block never expected
mod s58 {
use super::*;
fn g(a: &u8) {} fn f() -> i8 { g(&{ return 2 }); 1 } pub fn main() { say(f() as i64); }
}
// never expected slice
mod s59 {
use super::*;
fn g(a: &[u8]) {} fn f() -> i8 { g({ return 2 }); 1 } pub fn main() { say(f() as i64); }
}
// let ref never typed
mod s60 {
use super::*;
fn f() -> i8 { let x: &u8 = &{ return 2 }; 1 } pub fn main() { say(f() as i64); }
}
// let var used as method later
mod s61 {
use super::*;
fn f() -> i8 { let x = { return 2; }; let y: i32 = x; y.wrapping_add(1); 1 } pub fn main() { say(f() as i64); }
}
// if with never arm then use
mod s62 {
use super::*;
fn f(c: bool) -> i8 { let x = if c { return 2 } else { loop { } }; x }  pub fn main() { say(f(true) as i64); }
}
// let x; never
mod s63 {
use super::*;
fn f(c: bool) -> i8 { let x; x = return 4; x }  pub fn main() { say(f(true) as i64); }
}
// let x; never only
mod s64 {
use super::*;
fn f(c: bool) -> i8 { let x; x = return 4; 3 }  pub fn main() { say(f(true) as i64); }
}
// closure arg
mod s65 {
use super::*;
fn c<T, F: FnOnce() -> T>(f: F) -> u8 { 5 } pub fn main() { say(c(|| loop {}) as i64); say(c(|| -> i32 { loop {} }) as i64); }
}
// closure arg call never fn
mod s66 {
use super::*;
fn n() -> ! { loop {} } fn c<T, F: FnOnce() -> T>(f: F) -> u8 { 5 } pub fn main() { say(c(|| n()) as i64); say(c(|| { n(); }) as i64); say(c(n) as i64); }
}
// closure return unit default sizeof
mod s67 {
use super::*;
fn c<T, F: FnOnce() -> T>(f: F) -> u8 { core::mem::size_of::<T>() as u8 } pub fn main() { say(c(|| loop {}) as i64); }
}
// closure as fn pointer
mod s68 {
use super::*;
pub fn main() { let f: fn() -> u8 = || loop {}; let g: fn(u8) -> u16 = |x| return 5; say(g(1) as i64); }
}
// match arms all never let pattern
mod s69 {
use super::*;
fn f(c: u8) -> u8 { let (a, b): (u8, u16) = match c { 0 => return 1, _ => return 2 }; a } pub fn main() { say(f(0) as i64); say(f(1) as i64); }
}
// range index with never
mod s70 {
use super::*;
fn f(c: usize) -> u8 { let a = [1u8, 2]; let b = &a[..{ return 5; }]; 1 } pub fn main() { say(f(0) as i64); }
}
// range index with never lo
mod s71 {
use super::*;
fn f(c: usize) -> u8 { let a = [1u8, 2]; let b = &a[{ return 5 }..]; 1 } pub fn main() { say(f(0) as i64); }
}
// guard never
mod s72 {
use super::*;
fn f(c: usize) -> u8 { match c { 0 if return 3 => 1, _ => 2 } } pub fn main() { say(f(0) as i64); say(f(1) as i64); }
}
// guard never all
mod s73 {
use super::*;
fn f(c: usize) -> u8 { let x = match c { 0 if { return 3; } => { 1 } _ => return 4 }; x } pub fn main() { say(f(0) as i64); say(f(1) as i64); }
}
// diverging guard then block
mod s74 {
use super::*;
fn f(c: usize) -> u8 { match c { 0 if { return 3; } => { } _ => return 4 }; }

pub fn main() {}
}
// cond diverges chain
mod s75 {
use super::*;
fn f(c: bool) -> u8 { if c { return 1; } else if { return 2 } { } else { }; } pub fn main() { say(f(true) as i64); say(f(false) as i64); }
}
// nested match div
mod s76 {
use super::*;
fn f(c: bool) -> u8 { match c { true => { return 1; } false => { if c { return 2; } else { loop {} } } }; } pub fn main() { say(f(true) as i64); }
}
// div in loop
mod s77 {
use super::*;
fn f(c: bool) -> u8 { loop { if c { return 1; } }; } pub fn main() { say(f(true) as i64); }
}
// div after 2
mod s78 {
use super::*;
fn f(c: bool) -> u8 { return 1; loop { break; }; while c {}; } pub fn main() { say(f(true) as i64); }
}
// let init diverges
mod s79 {
use super::*;
fn f(c: bool) -> u8 { let x: u8 = return 5; } pub fn main() { say(f(true) as i64); }
}
// arg diverges
mod s80 {
use super::*;
fn g(x: u8) {} fn f(c: bool) -> u8 { g(return 5); } pub fn main() { say(f(true) as i64); }
}
// sizeof
mod s81 {
use super::*;
fn g<T>(x: T) -> T { say(core::mem::size_of::<T>() as i64); x } fn f(c: bool) -> u8 { let x = g(return 2); 3 } pub fn main() { say(f(true) as i64); }
}
// T: Copy
mod s82 {
use super::*;
fn g<T: Copy>(x: T) -> T { x } fn f(c: bool) -> u8 { g(return 2); 3 } pub fn main() { say(f(true) as i64); }
}
// arm open
mod s83 {
use super::*;
fn g<T: Copy>() -> T { say(1); loop {} } fn f(c: bool) -> u8 { let x = if c { g() } else { return 2 }; 3 } pub fn main() { say(f(false) as i64); }
}
// arm open 2
mod s84 {
use super::*;
fn g<T: Copy>() -> T { say(1); loop {} } fn f(c: bool) -> u8 { let x = if !c { return 2 } else { g() }; 3 } pub fn main() { say(f(false) as i64); }
}
// never types
mod s85 {
use super::*;
fn g<T: Copy>(x: T) -> T { x } fn a(x: !) -> u8 { x } fn b() -> ! { loop {} } pub fn main() { let f: fn(!) -> u8 = a; if false { g(b()); g::<!>(b()); let x: ! = b(); f(x); } say(core::mem::size_of::<!>() as i64); }
}
// impl for never
mod s86 {
use super::*;
trait A { fn a(&self) -> u8 { 3 } } impl A for ! {} impl A for () {} fn g<T: A>(f: fn() -> T) -> u8 { 4 } fn t() -> ! { loop {} } pub fn main() { say(g(t) as i64); }
}
// diverging break value
mod s87 {
use super::*;
fn f(c: bool) -> u8 { let x: u16 = loop { if c { break { return 3; } } }; } pub fn main() { say(f(true) as i64); }
}
// diverging break value 2
mod s88 {
use super::*;
fn f(c: bool) -> u8 { loop { if c { break return 3 } else { break (return 4, 5).1 } }; } pub fn main() { say(f(true) as i64); say(f(false) as i64); }
}
// div in inner closure
mod s89 {
use super::*;
fn f(c: bool) -> u8 { let f = || { return 3; }; f(); if c { return 5 } 4 } pub fn main() { say(f(true) as i64); }
}
// div in const array length
mod s90 {
use super::*;
fn f(c: bool) -> u8 { let a = [0u8; { 3 }]; return a[0]; } pub fn main() { say(f(true) as i64); }
}
// big tuple then return
mod s91 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } }
fn mk(n: i64) -> [D; 6] { [D(n), D(n+1), D(n+2), D(n+3), D(n+4), D(n+5)] }
fn f(k: i64) -> i64 { let a = [k; 4]; let b = [k + 1; 4]; let t = (mk(10), if k > 0 { return a[0] + a[3] + b[0] + b[3] } else { 1 }); t.1 }
fn g(k: i64) -> i64 { let a = [k; 4]; let b = [k + 1; 4]; let t = (mk(10), return a[0] + a[3] + b[0] + b[3]); 1 }
pub fn main() { say(f(3)); say(g(4)); }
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
    s40::main(); ch(10);
    s41::main(); ch(10);
    s42::main(); ch(10);
    s43::main(); ch(10);
    s44::main(); ch(10);
    s45::main(); ch(10);
    s46::main(); ch(10);
    s47::main(); ch(10);
    s48::main(); ch(10);
    s49::main(); ch(10);
    s50::main(); ch(10);
    s51::main(); ch(10);
    s52::main(); ch(10);
    s53::main(); ch(10);
    s54::main(); ch(10);
    s55::main(); ch(10);
    s56::main(); ch(10);
    s57::main(); ch(10);
    s58::main(); ch(10);
    s59::main(); ch(10);
    s60::main(); ch(10);
    s61::main(); ch(10);
    s62::main(); ch(10);
    s63::main(); ch(10);
    s64::main(); ch(10);
    s65::main(); ch(10);
    s66::main(); ch(10);
    s67::main(); ch(10);
    s68::main(); ch(10);
    s69::main(); ch(10);
    s70::main(); ch(10);
    s71::main(); ch(10);
    s72::main(); ch(10);
    s73::main(); ch(10);
    s74::main(); ch(10);
    s75::main(); ch(10);
    s76::main(); ch(10);
    s77::main(); ch(10);
    s78::main(); ch(10);
    s79::main(); ch(10);
    s80::main(); ch(10);
    s81::main(); ch(10);
    s82::main(); ch(10);
    s83::main(); ch(10);
    s84::main(); ch(10);
    s85::main(); ch(10);
    s86::main(); ch(10);
    s87::main(); ch(10);
    s88::main(); ch(10);
    s89::main(); ch(10);
    s90::main(); ch(10);
    s91::main(); ch(10);
}
