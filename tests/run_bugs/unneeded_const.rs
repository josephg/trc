// A constant without a value is an error only if the program needs the fn that it is in.
#![allow(dead_code)]
use std::fmt;
struct Fail<T>(T);
impl<T> Fail<T> { const C: () = panic!("never"); const D: i32 = 1 / (std::mem::size_of::<T>() as i32 - 4); }
struct Small<const N: usize>;
impl<const N: usize> Small<N> { const OK: () = assert!(N < 8); fn len() -> usize { Self::OK; N } }
fn bad<T>() { Fail::<T>::C }
fn far<T>(x: T) -> T { bad::<T>(); x }
fn unused() { bad::<i32>() }
fn unused2() -> i32 { let c = |x: i32| far(x); c(5) + { fn g<T>() -> i32 { Fail::<T>::D } g::<u32>() } }
struct S(u8);
impl fmt::Display for S { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { bad::<String>(); write!(f, "{}", self.0) } }
impl S { fn long(&self) -> usize { Small::<9>::len() } }
fn d<T>() -> i32 { Fail::<T>::D }
fn main() { println!("{} {} {}", Small::<7>::len(), d::<u8>(), d::<[u8; 5]>()); }
