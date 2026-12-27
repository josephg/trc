// A `*const _` made of a pointer to a parameter that may have no size tells what the result of the fn is.
use std::fmt::Debug;
fn lend7<T: Debug + ?Sized>(x: &T) -> &(impl Debug + ?Sized + use<'_, T>) { let p = x as *const T; let q = p as *const _; unsafe { &*q } }
fn main() { println!("{:?}", lend7("a")); }
