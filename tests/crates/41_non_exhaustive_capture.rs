//! A closure that takes a `#[non_exhaustive]` enum apart holds all of it, though it has one variant, in every crate.
//@ lib.rs
pub struct D(pub &'static str);
#[non_exhaustive] pub enum Open { One(i32, D) }
pub enum Closed { One(i32, D) }
//@ main.rs: lib
extern crate lib;
use lib::*;
#[non_exhaustive] enum Mine { One(i32, D) }
impl Drop for W { fn drop(&mut self) { println!("w") } } struct W;
fn main() {
    let (o, c, m) = (Open::One(1, D("a")), Closed::One(2, D("b")), Mine::One(3, D("c")));
    let f = move || match o { Open::One(x, _) => x, _ => 0 }; let g = move || match c { Closed::One(x, _) => x }; let h = move || match m { Mine::One(x, _) => x };
    println!("{} {} {}", std::mem::size_of_val(&f) > 4, std::mem::size_of_val(&g), std::mem::size_of_val(&h) > 4);
    println!("{} {} {}", f(), g(), h()); let _w = W;
}
//@ expected
true 4 true
1 2 3
w
