// Names that a glob import, the prelude and other crates have, where only one of them can be meant.
mod a {
    pub mod bar { pub mod bar { pub fn far() -> i32 { 3 } } }
    pub enum Same { Same }
    pub struct Vec(pub i32);
    #[allow(non_snake_case)] pub fn Box() -> i32 { 9 }
    pub use std::fmt;
}
use a::*;
use bar::bar;
use bar::far;
use Same::Same as One;
use fmt::Write;
macro_rules! make {
    () => {
        mod made { pub fn f() -> i32 { 4 } }
        macro_rules! mine { () => { made::f() } }
        #[allow(unused)] pub(crate) use mine;
    };
}
make!();
use made::f;
mod inner {
    pub use super::*;
    pub fn g() -> i32 { f() + mine!() }
}
use inner::g;
mod shadow { macro_rules! vec { () => { 5 } } pub(crate) use vec; }
fn own() -> i32 { use shadow::vec; vec!() }
fn main() {
    let mut s = String::new();
    write!(s, "{} {}", far(), bar::far()).unwrap();
    println!("{s} {} {} {}", Vec(7).0, Box(), matches!(One, a::Same::Same));
    println!("{} {} {} {}", f(), g(), inner::inner::g(), own());
    println!("{:?}", vec![1]);
}
