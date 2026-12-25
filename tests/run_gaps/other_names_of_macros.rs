// Attributes, derives and macros of the library under other names, and a macro under its own.
use std::fmt::{self, Debug as D}; use std::prelude::v1::derive as d; 
#[d(D, Clone)] struct S; impl fmt::Display for S { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("S") } } use Clone as C;
#[derive(C)]
struct T;
use line as line;
use assert_eq;
mod m {
    use super::line;
    pub fn f() -> u32 { line!() }
}
fn main() {
    let _ = T.clone();
    assert_eq!(m::f() + 4, line!());
    println!("{:?} {}", S.clone(), S); }
