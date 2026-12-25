// A field of a union that has no values is not read where it is only lent.
#![allow(dead_code)]
#[derive(Clone, Copy)]
enum No {}
#[derive(Clone, Copy)]
enum E { A(No) }
union U { u: (), e: E }
const C: u8 = { let E::A(ref _a) = unsafe { &(&U { u: () }).e }; 1 };
const D: u8 = { let u = U { u: () }; let _p = unsafe { &raw const u.e }; 2 };
fn main() { println!("{} {}", C, D); }
