// What variables hold is known in the arguments of macros too.
#![allow(dead_code)]
fn b<T>(x: T) -> T { x }
fn show(_: i128) {}
fn a() { println!("{}", 255u8 + 1); } //~ ERROR this arithmetic operation will overflow
fn c() { println!("{}", { let hi = u8::MAX; hi + 1 }); } //~ ERROR this arithmetic operation will overflow
fn d() { let hi = u8::MAX; println!("{}", hi + 1); } //~ ERROR this arithmetic operation will overflow
fn e() { let hi = u8::MAX; show((hi + 1) as i128); } //~ ERROR this arithmetic operation will overflow
fn m() { let s = 40; println!("{}", 1i32 << s); } //~ ERROR this arithmetic operation will overflow
fn n() { let v = [1, 2, 3]; println!("{}", v[5]); } //~ ERROR this operation will panic at runtime
fn o() { let z = 0; println!("{}", 1 / z); } //~ ERROR this operation will panic at runtime
fn p() { let hi = u8::MAX; println!("{} {}", b(1), hi * 2); } //~ ERROR this arithmetic operation will overflow
fn main() {}
