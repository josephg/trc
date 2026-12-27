// Fns in a circle, each of which needs to know whether the result of the next one has a size.
use std::fmt::Debug;
fn a<A: Debug + Clone>(n: u8, x: A) -> Box<impl Debug + ?Sized> { if n > 0 { let y = b(n - 1, x.clone()); println!("{:?} {}", &*y, std::mem::size_of_val(&*y)); } let x: Box<[A]> = vec![x].into(); x }
fn b<A: Debug + Clone>(n: u8, x: A) -> Box<impl Debug + ?Sized> { if n > 0 { let y = c(n - 1, x.clone()); println!("{:?} {}", &*y, std::mem::size_of_val(&*y)); } let x: Box<str> = "b".into(); x }
fn c<A: Debug + Clone>(n: u8, x: A) -> Box<impl Debug + ?Sized> { if n > 0 { let y = a(n - 1, x.clone()); println!("{:?} {}", &*y, std::mem::size_of_val(&*y)); } let y: Box<dyn Debug> = Box::new(5u64); y }
fn even(n: u8) -> Box<impl Debug + ?Sized> { if n > 0 { println!("{:?}", &*odd(n - 1)); } let x: Box<str> = "even".into(); x }
fn odd(n: u8) -> Box<impl Debug + ?Sized> { if n > 0 { println!("{:?}", &*even(n - 1)); } let x: Box<[u32]> = vec![1].into(); x }
fn main() { println!("{:?} {:?} {:?}", &*a(5, 1u8), &*b(3, "s"), &*c(4, ())); println!("{:?} {:?}", &*even(3), &*odd(3)); }
