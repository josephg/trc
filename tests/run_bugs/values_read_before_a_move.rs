// Fields written in another order than declared, where a later one moves the whole; `-f()?`; methods of bounds of projections; `match ::std::m!()`.
use std::ops::Sub;
mod nt { use std::ops::Sub; pub trait WSub: Sized + Sub<Self, Output = Self> { fn wsub(&self, v: &Self) -> Self; } impl WSub for u32 { fn wsub(&self, v: &u32) -> u32 { self.wrapping_sub(*v) } } impl WSub for u64 { fn wsub(&self, v: &u64) -> u64 { self.wrapping_sub(*v) } }
 pub trait As<T: 'static + Copy>: 'static + Copy { fn as_(self) -> T; } impl As<u64> for u32 { fn as_(self) -> u64 { self as u64 } } impl As<u32> for u64 { fn as_(self) -> u32 { self as u32 } } }
use nt::{WSub, As};
trait R: Copy { type B: 'static + Copy + nt::As<Self::D> + nt::WSub + From<bool>; type D: 'static + Copy + nt::As<Self::B> + nt::WSub + From<Self::B> + PartialOrd;
 fn s(l: Self::B, r: Self::B, b: &mut Self::B) -> Self::B { let mut x = Self::D::from(l); x = x.wsub(&Self::D::from(r)).wsub(&(*b).as_()); *b = Self::B::from(x >= Self::D::from(r)); x = x.wsub(&(b.as_())); x.as_() } }
#[derive(Clone, Copy)] struct Z; impl R for Z { type B = u32; type D = u64; }
#[derive(Clone, Copy)] struct Lim<'a, T> { r: &'a [T], count: u32 } struct It<'a, T> { sec: Lim<'a, T>, rem: u32, end: bool }
trait Fr<'a>: Sized {} impl<'a> Fr<'a> for u8 {} impl<'a, T> IntoIterator for Lim<'a, T> where T: Fr<'a> { type Item = u8; type IntoIter = It<'a, T>; fn into_iter(self) -> It<'a, T> { It { rem: self.count, sec: self, end: false } } } impl<'a, T> Iterator for It<'a, T> { type Item = u8; fn next(&mut self) -> Option<u8> { if self.rem == 0 { None } else { self.rem -= 1; Some(1) } } }
fn p<T: std::str::FromStr>(s: &str) -> Result<T, T::Err> { s.parse() }
fn q(s: &str) -> Result<i32, Box<dyn std::error::Error>> { let v: i64 = -p(s)?; Ok(i32::try_from(v)?) }
fn main() { let mut b = 3; println!("{} {b}", Z::s(9, 2, &mut b)); println!("{}", Lim { r: &[1u8], count: 4 }.into_iter().count()); println!("{:?}", q("2147483648").unwrap()); match ::std::format_args!("{}", 1) { x => println!("{x}") } }
