// What the first operand of an operator is told to be.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// if ge
mod s0 {
use super::*;
pub fn main() { let a = [true, (if true { 3u32 } else { 4 }) >= 3]; say(a[1] as i64); }
}
// if ge else block
mod s1 {
use super::*;
fn f(x: u32) -> bool { (if x > 3 { 3u32 } else { say(4); x }) >= (if true { 0 } else { 4u32 }).wrapping_mul(13) } pub fn main() { say(f(1) as i64); say(f(8) as i64); }
}
// if const false
mod s2 {
use super::*;
fn f(x: u32) -> bool { (if false { 4u32 } else { say(4); u32::MAX }) >= x } pub fn main() { say(f(1) as i64); }
}
// match and block and loop
mod s3 {
use super::*;
fn f(x: u32) -> bool { (match x { 1 => 2u32, _ => 3 }) == 2 } fn g(x: u32) -> bool { ({ let y = x; y }) == 2 } fn h(x: u32) -> bool { (loop { break x; }) == 2 } pub fn main() { say(f(1) as i64); say(g(2) as i64); say(h(2) as i64); }
}
// shift lhs
mod s4 {
use super::*;
fn f(x: u32) -> u64 { ((if x > 1 { x } else { 1 }) as u64) << 3u8 } fn g(x: i64) -> i64 { (if x > 1 { x } else { 1 }) << 3u8 } pub fn main() { say(f(4) as i64); say(g(4)); }
}
// method on paren
mod s5 {
use super::*;
fn f(x: u32) -> bool { (if x > 1 { x } else { 1 }).wrapping_add(1) == 5 } fn g(x: u32) -> bool { (match x { 1 => [1u8, 2], _ => [2, 3] })[0] == 1 } pub fn main() { say(f(4) as i64); say(g(1) as i64); }
}
// field of paren
mod s6 {
use super::*;
struct S { b: bool, n: i64 } fn f(x: u32) -> bool { (if x > 1 { S { b: true, n: 1 } } else { S { b: false, n: 2 } }).b } fn g(x: u32) -> i64 { (if x > 1 { &S { b: true, n: 1 } } else { &S { b: false, n: 2 } }).n } pub fn main() { say(f(4) as i64); say(g(1)); }
}
// nested parens
mod s7 {
use super::*;
fn f(x: u32) -> bool { ((if x > 1 { x } else { 1 })) > 3 } pub fn main() { say(f(4) as i64); }
}
// call of paren
mod s8 {
use super::*;
fn a(x: u8) -> bool { true } fn b(x: u8) -> bool { false } fn f(x: u32) -> bool { (if x > 1 { a as fn(u8) -> bool } else { b })(3) } pub fn main() { say(f(4) as i64); }
}
// cast of paren
mod s9 {
use super::*;
fn f(x: u32) -> u8 { (if x > 1 { x } else { 1 }) as u8 } pub fn main() { say(f(4) as i64); }
}
// in args
mod s10 {
use super::*;
fn t(b: bool, c: u8) -> i64 { b as i64 + c as i64 } pub fn main() { let x = 4u16; say(t((if x > 1 { x } else { 2 }) != 3, (if x > 1 { x } else { 2 }) as u8)); }
}
// in struct and tuple
mod s11 {
use super::*;
struct S { b: bool } pub fn main() { let x = 4u16; let s = S { b: (if x > 1 { x } else { 2 }) != 3 }; let t: (bool, u8) = ((match x { 4 => x, _ => 2 }) == 4, 1); say(s.b as i64 + t.0 as i64); }
}
// in and or
mod s12 {
use super::*;
pub fn main() { let x = 4u16; let b: bool = (if x > 1 { x } else { 2 }) != 3 && (if x > 1 { x } else { 2 }) != 3 || (unsafe { x }) == 3; if (if x > 1 { x } else { 2 }) != 3 { say(1); } while (if x > 1 { x } else { 2 }) == 3 { } say(b as i64); }
}
// unary
mod s13 {
use super::*;
pub fn main() { let x = 4u16; let b: bool = !((if x > 1 { x } else { 2 }) != 3); let c: bool = *(if b { &true } else { &false }); let d: bool = *(match x { 4 => &true, _ => &false }); let e: &bool = &((if x > 1 { x } else { 2 }) != 3); say(b as i64 + c as i64 + d as i64 + *e as i64); }
}
// assign in paren
mod s14 {
use super::*;
pub fn main() { let x = 4u16; let mut b: bool = true; b = (if x > 1 { x } else { 2 }) != 3; b &= (if x > 1 { x } else { 2 }) != 3; let y: u8 = (if x > 1 { [1u8, 2] } else { [3, 4] })[1]; say(b as i64 + y as i64); }
}
// index and deref wants
mod s15 {
use super::*;
pub fn main() { let c = 3; let v: u8 = *(if c > 2 { &3 } else { &4 }); let w: [i64; 2] = [(match c { 3 => 1u8, _ => 2 }) as i64, 4]; let mut a = [1u8, 2]; let mut b = [3u8, 4]; (if c > 2 { &mut a } else { &mut b })[1] = 7; say(v as i64); say(a[1] as i64); say(w[0]); }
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
}
