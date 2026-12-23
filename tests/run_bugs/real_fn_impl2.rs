#![allow(unstable_features)]
use std::panic::AssertUnwindSafe as A;
fn t<R>(f: impl FnOnce() -> R) -> R { f() }
fn main() { let (a, b, c, s) = (1u8, 2u64, 3u128, "ab"); println!("{} {} {} {} {:?}", t(A(move || a)), t(A(move || b)), t(A(move || c + a as u128)), t(A(move || s)), t(A(move || (a, b, c)))); t(A(|| ())); let r = [1u32; 9]; println!("{}", t(A(move || r.len() + r[2] as usize))); let f = A(main2 as fn() -> u8); println!("{}", t(f) + t(A(main2))); }
fn main2() -> u8 { 9 }
