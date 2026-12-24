// A `macro_rules` hides one that the same module has by a `use`, and one of a block that it is in.
#![allow(unused_imports, unused_macros)]
mod o { macro_rules! m { () => { 2 } } pub(crate) use m; }
use o::m;
macro_rules! m { () => { 1 } }
mod a { macro_rules! m { () => { 3 } } pub(crate) use m; pub fn f() -> i32 { m!() } }
fn main() {
    let mut l = vec![a::f()];
    l.push(m!());
    { macro_rules! m { () => { 4 } } l.push(m!()); }
    { fn x() {} use o::m; { macro_rules! m { () => { 5 } } l.push(m!()); x(); } }
    println!("{l:?}");
}
