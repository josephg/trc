// Items behind the `#![..]` of a block, and `Self` in the bounds of an impl that is not generic.
macro_rules! m { ($x:expr) => {{ #![allow(unused_unsafe)]
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(2);
    N.fetch_add(1, Ordering::Relaxed) + $x }} }
trait Foo { fn m(&self) -> u32 { 1 } }
impl Foo for u8 {}
impl dyn Foo where Self: 'static { fn h(&self) -> u32 { self.m() + 1 } }
struct S;
impl S where Self: Sized, Option<Self>: Sized { fn h(&self) -> u32 { 5 } }
fn three() -> u32 { m!(3) }
fn four() -> u32 { m!(4) }
fn g() -> u32 { #![allow(dead_code)] #![allow(unused)] #[inline] fn f() -> u32 { G } const G: u32 = 7; struct T; f() }
fn main() {
    let a = g();
    println!("{} {} {}", a, three(), four());
    let b: Box<dyn Foo> = Box::new(1u8);
    println!("{} {}", b.h(), S.h());
    { #![allow(unused)] enum E { A = 3 } println!("{}", E::A as u32); }
}
