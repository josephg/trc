// edition: 2021
#![allow(warnings)]
use std::{fmt::Debug, mem::offset_of};
trait Q<T> { type A; } trait D<T> { type E<U>; type F; }
fn a(x: impl Iterator<Item = impl Debug>, y: Vec<impl Debug>, z: (impl Copy, &[impl Copy; 2])) -> impl Fn(u8) -> u8 { |x| x }
fn b() -> Option<impl Iterator<Item = impl Debug + Clone>> { Some([1u8].into_iter()) }
fn c(f: impl Fn(&str) -> Vec<Vec<u8>>, g: fn(u8) -> u8, h: impl Debug) -> (impl Debug, impl Copy) { (1, 2) }
fn d(f: &dyn Fn(u8) -> u8, h: impl Into<Option<Vec<u8>>>, x: impl Debug) -> Box<dyn Debug> { Box::new(1) }
fn e<T>(x: <Vec<T> as IntoIterator>::Item, y: impl Debug) -> impl Iterator<Item = Box<dyn Fn() -> u8>> { vec![].into_iter() }
fn f(x: impl for<'a> Fn(&'a u8) -> &'a u8, y: &mut (impl Debug + ?Sized), z: impl PartialEq<u8>) {}
trait T { fn g(&self, x: impl Debug) -> impl Debug; }
fn h<X: D<u8, F = u8>>(x: X) where X: D<u8, E<u8> = u8> {}
fn i(x: impl Iterator<Item = (impl Debug, impl Iterator<Item = impl Copy>)>) {}
struct S { a: u8, b: (u8, u16), c: [u8] }
fn main() { assert_eq!(offset_of!(S, a) * 0, 0); offset_of!(S, b.1); offset_of!((u8, u16), 1); }
