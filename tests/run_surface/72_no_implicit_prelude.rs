// `#![no_implicit_prelude]`: a program and its modules without the names that all have.
#![no_implicit_prelude]
use ::std::option::Option::{self, Some, None};
trait Iterator { type Item; fn next(&mut self) -> Option<Self::Item>; }
struct Up(u32);
impl Iterator for Up { type Item = u32; fn next(&mut self) -> Option<u32> { if self.0 < 3 { self.0 += 1; Some(self.0) } else { None } } }
trait Clone { fn clone(&self) -> u8; } impl Clone for u8 { fn clone(&self) -> u8 { *self + 1 } }
fn drop(x: u32) -> u32 { x + 1 }
mod with { pub struct Vec(pub u8); mod in_it { pub(super) fn f(x: super::Vec) -> u8 { x.0 } } pub fn g() -> u8 { in_it::f(Vec(3)) } }
#[derive(::std::fmt::Debug, ::std::cmp::PartialEq, ::std::clone::Clone, ::std::marker::Copy, ::std::default::Default)] struct D { a: u32, b: bool }
fn main() {
    let mut u = Up(0); let mut n = 0; while let Some(x) = u.next() { n += x; }
    assert!(n == 6, "hoi"); ::std::assert_eq!(drop(3), 4); ::std::assert_ne!(5u8.clone(), 5);
    let d: D = ::std::default::Default::default(); ::std::assert_eq!(d, D { a: 0, b: false });
    for i in 0..3u32 { n += i; } ::std::println!("{} {:?} {}", n, d, with::g());
    let r = || -> Option<u32> { let x = Up(1).next()?; Some(x + 1) }; if r().is_none() { ::std::unreachable!("no {}", 1); }
}
