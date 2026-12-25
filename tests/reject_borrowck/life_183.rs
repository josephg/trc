// lifetimes
#![allow(warnings)]
fn lt<'a: 'a>() -> &'a () { &() }
fn f<'a, 'b, 'u>(v: bool) where 'u: 'a, 'u: 'b { let _: &'u () = match v { true => lt::<'a>(), false => lt::<'b>() }; } //~ ERROR
fn main() {}
