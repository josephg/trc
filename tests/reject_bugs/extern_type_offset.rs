#![feature(extern_types)]
extern "C" { type T; }
struct S { a: i32, t: T }
const C: () = unsafe { let b = [0i32; 4]; let s: &S = &*(&b as *const _ as *const S); let _t = &s.t; };
fn main() { C }
