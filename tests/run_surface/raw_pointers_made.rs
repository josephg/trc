// A pointer that becomes a raw one lends nothing any more; the lifetimes in what it leads to are the same. Structs that nobody uses.
#![allow(warnings)]
use std::cell::Cell;
struct S<'a>(&'a str);
fn a<'a>(s: &S<'a>) -> *const S<'a> { s as *const _ }
fn b<'a>(s: &mut S<'a>) -> *mut S<'a> { s }
fn c() -> *const S<'static> { let s = S("a"); &s as *const S<'static> }
fn d<'a>(s: &'a str) -> *const u8 { let t = S(s); let p = &t as *const S as *const u8; p }
struct G<'a: 'b, 'b>(Cell<&'a u32>, Cell<&'b u32>);
fn e<'a, 'b>(x: &'a u32, y: &'b u32) { let z = 1; G(Cell::new(x), Cell::new(&z)); G(Cell::new(x), Cell::new(x)); }
fn f<'a>(v: &mut Vec<S<'a>>) { let p = v as *mut Vec<S<'a>>; let q: *const [S] = &v[..]; v.push(S("b")); unsafe { (*p).push(S("c")); println!("{}", (&*q).len() > 0); } }
fn main() { let mut v = vec![S("a")]; let r = &v[0] as *const _; f(&mut v); let _ = r; a(&v[0]); b(&mut v[0]); c(); d("x"); e(&1, &2); println!("{}", v[2].0); }
