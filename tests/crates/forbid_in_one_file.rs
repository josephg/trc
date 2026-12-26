//@ m/a.rs
#![forbid(missing_docs)]
pub struct A;
pub mod inner { pub struct C; }
//@ m/b.rs
#![allow(missing_docs)]
pub struct B;
//@ main.rs
//! A `forbid` at the start of a file holds to the end of that file, not in the files behind it.
#![deny(missing_docs)]
#[path = "m/a.rs"]
mod a;
#[path = "m/b.rs"]
mod b;
fn main() {
    let _ = (a::A, a::inner::C, b::B);
    println!("ok");
}
//@ expected
ok
