#![feature(const_trait_impl, const_destruct)]
use std::marker::Destruct;
struct S<T>(T, u8);
const fn a<T: [const] Destruct>(x: Option<T>) -> u8 { 1 }
const fn b<T>(x: S<T>, y: (T, T)) -> u8 where T: Copy + [const] Destruct { x.1 }
const fn c<T: Copy>(x: S<T>) -> u8 { x.1 }
const K: u8 = a(Some(3)) + b(S(1, 2), (1, 2)) + c(S('a', 9));
fn main() { println!("{K}"); }
