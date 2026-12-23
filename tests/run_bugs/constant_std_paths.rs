#![allow(warnings)]
use std::ptr::eq; extern "C" { fn putchar(c: i32) -> i32; }
#[inline(never)] fn a() -> &'static Option<[u32; 4]> { &::std::option::Option::Some([5, 6, 7, 8]) }
#[inline(never)] fn b() -> &'static ::std::ops::Range<u64> { &::std::ops::Range { start: 3, end: 4 } }
#[inline(never)] fn d() -> (&'static usize, &'static usize) { (&::std::mem::size_of::<u64>(), &::core::mem::align_of::<u16>()) }
#[inline(never)] fn e() -> &'static [Option<u32>] { &[::std::option::Option::None, ::std::option::Option::Some(3)] }
#[inline(never)] fn over(n: u64) -> u64 { let x = [n; 30]; let mut s = 0; for i in x.iter() { s += *i; } s }
fn main() { let x = a(); let y = b(); let w = d(); let v = e(); over(77); assert!(x.unwrap()[3] == 8); assert!(y.start == 3 && y.end == 4); assert!(*w.0 == 8 && *w.1 == 2); assert!(v[1] == Some(3) && v[0].is_none()); unsafe { putchar(65); } }
