#![feature(unsize, coerce_unsized)]
use std::marker::Unsize;
trait A { fn n(&self) -> i32; } impl A for i32 { fn n(&self) -> i32 { *self } } impl A for u8 { fn n(&self) -> i32 { 100 + *self as i32 } }
fn call<D: ?Sized, T: Unsize<D>>(t: &T, f: fn(&D) -> i32) -> i32 { let d: &D = t; f(d) }
fn raw<D: ?Sized, T: Unsize<D>>(t: &T) -> usize { let d = t as *const T as *const D; unsafe { size_of_val(&*d) } }
fn boxed<D: ?Sized, T: Unsize<D>>(t: T) -> Box<D> { let b = Box::new(t); b }
struct W<T: ?Sized>(u8, T);
fn main() {
    println!("{}", raw::<[i32], _>(&[1, 2, 3]));
    println!("{} {}", call::<dyn A, _>(&5i32, |d| d.n()), call::<dyn A, _>(&5u8, |d| d.n()));
    println!("{} {}", call::<[u8], _>(&[7u8; 9], |d| d.len() as i32 + d[8] as i32), raw::<dyn A, _>(&1u8));
    println!("{} {}", call::<W<dyn A>, W<i32>>(&W(1, 5i32), |d| d.1.n() + d.0 as i32), raw::<W<[u16]>, W<[u16; 5]>>(&W(1, [0; 5])));
    println!("{}", boxed::<dyn A, _>(6i32).n());
}
