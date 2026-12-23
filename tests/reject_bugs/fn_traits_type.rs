#![feature(fn_traits)]
fn f<T: FnOnce() -> u8>(t: T) -> u8 { let g: <T as FnOnce<()>>::Output = t(); g }
fn main() { println!("{}", f(|| 3)); }
