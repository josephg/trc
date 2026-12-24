//@ a.rs
#[derive(Clone, Copy)] pub struct V(pub u64);
impl V { pub fn m(&self) -> u64 { self.0 } pub fn r(&self) -> u64 { self.0 + 2 } pub fn i(&mut self) -> u64 { 3 } pub fn own(self) -> u64 { 4 } fn hid(&self) -> u64 { 5 } }
pub struct W<T>(pub T);
impl<T> W<T> { pub fn m(&self) -> u64 { 6 } }
impl W<u8> { pub fn small(&self) -> u64 { 7 } }
//@ b.rs: a
pub trait Later { fn m(self) -> u64; }
impl Later for a::W<u16> { fn m(self) -> u64 { 60 } }
//@ main.rs: a b
// A method of a trait with `self` by value comes before an inherent one with `&self`, also if the type is of a crate that knew no trait with a method of
// this name. Found by cratefuzz.
use a::{V, W};
trait ByVal { fn m(self) -> u64; fn r(&mut self) -> u64; fn i(&self) -> u64; fn own(&self) -> u64; fn hid(&self) -> u64; }
impl ByVal for V { fn m(self) -> u64 { 1000 } fn r(&mut self) -> u64 { 3000 } fn i(&self) -> u64 { 5000 } fn own(&self) -> u64 { 7000 } fn hid(&self) -> u64 { 9000 } }
mod unseen { pub trait No { fn m(self) -> u64; } impl<T> No for a::W<T> { fn m(self) -> u64 { 8 } } }
mod later { use b::Later; pub fn f() -> (u64, u64) { (a::W(1u16).m(), a::W(1u32).m()) } }
trait Small { fn small(&self) -> u64; }
impl Small for W<u16> { fn small(&self) -> u64 { 70 } }
fn main() {
    let mut v = V(5);
    println!("{} {} {} {} {}", v.m(), v.r(), v.i(), v.own(), v.hid());
    println!("{} {} {} {}", (&v).m(), (&mut v).r(), (&mut v).i(), V::m(&v));
    println!("{} {:?} {} {}", W(1u16).m(), later::f(), W(1u8).small(), W(1u16).small());
}
//@ expected
1000 7 5000 4 9000
5 3000 3 5
6 (60, 6) 7 70
