// edition: 2021
#![feature(adt_const_params, fn_static)]
#![allow(incomplete_features)]
use std::ops::FnPtr;
trait Names { type Name; }
impl Names for u8 { type Name = i32; }
const C: <u8 as Names>::Name = 5;
fn f<const N: <i32 as Id>::Id>() -> i32 { N }
trait Id { type Id; }
impl<T> Id for T { type Id = T; }
fn next(x: u64) -> u64 { x + 1 }
fn main() {
    assert_eq!((f::<12>(), f::<C>(), C), (12, 5, 5));
    let p: fn(u64) -> u64 = next;
    assert_eq!(unsafe { <fn(u64) -> u64>::from_ptr(p.as_ptr()) }(41), 42);
}
