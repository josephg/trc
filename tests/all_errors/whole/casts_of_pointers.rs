trait T { type A: ?Sized; }
struct S<X: ?Sized>(u8, X);
fn a<X: ?Sized>(x: usize) -> *const X { x as *const X }
fn b(x: usize) -> *const [u8] { x as *const [u8] }
fn c(x: usize) -> *const dyn Send { x as *const dyn Send }
fn d(x: u8) -> *const str { x as *const str }
fn e<X: T>(x: usize) -> *mut X::A { x as *mut X::A }
fn f<X: ?Sized>(x: usize) -> *mut S<X> { x as *mut S<X> }
fn g() -> *const [u8] { 0 as *const [u8] }
fn h<X: ?Sized>(x: *const X) -> usize { x as usize }
fn i(x: *const [u8]) -> usize { x as usize }
fn j<X: ?Sized>(x: &X) -> usize { x as *const X as usize }
fn k<X>(x: &X) -> usize { x as *const X as usize }
fn l<X: T>(x: *const X::A) -> usize { x as usize }
fn m<X: ?Sized>(x: *const S<X>) -> u64 { x as u64 }
use std::fmt::Debug;
fn n() -> Box<impl Debug + ?Sized> {
    let x: Box<[u8]> = Box::new([0]);
    x
}
fn o() -> Box<impl Debug + ?Sized> {
    let x: Box<str> = "a".into();
    x
}
fn main() {
    let mut a = Box::into_raw(n());
    let b = Box::into_raw(o());
    a = b as *mut _;
    let c = a as *mut [u8];
    let d = a as usize;
}
