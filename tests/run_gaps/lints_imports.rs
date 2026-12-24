// Imports that are used, each in another way: no lint.
#![deny(unused_imports)]
use shapes::{area, Named, Square as Box4, LIMIT};
use shapes::inner::{self, deep};
use shapes::Loud as _;
use std::fmt::{self, Write};

mod shapes {
    pub const LIMIT: u8 = 9;
    pub struct Square(pub u32);
    pub trait Named { fn name(&self) -> &'static str { "square" } }
    pub trait Loud { fn shout(&self) -> &'static str { "SQUARE" } }
    impl Named for Square {}
    impl Loud for Square {}
    pub fn area(s: &Square) -> u32 { s.0 * s.0 }
    pub mod inner {
        use super::LIMIT;
        pub fn deep() -> u8 { LIMIT + 1 }
        pub fn other() -> u8 { 2 }
    }
}

mod user {
    use super::*;
    use crate::shapes::Square;
    pub fn sum() -> u32 { area(&Square(2)) + super::area(&Square(1)) }
    pub mod below {
        pub fn again() -> u32 { crate::shapes::area(&super::Square(5)) }
    }
}

macro_rules! call { () => { helper() } }
mod tools { pub fn helper() -> u8 { 7 } }
use tools::helper;

struct Wrapped;
impl fmt::Display for Wrapped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("wrapped") }
}

fn main() {
    use shapes::inner::other;
    let s = Box4(3);
    println!("{} {} {}", area(&s), s.name(), s.shout());
    println!("{LIMIT} {} {} {}", inner::other(), deep(), other());
    println!("{} {} {}", user::sum(), user::below::again(), call!());
    let mut text = String::new();
    write!(text, "{}", Wrapped).unwrap();
    println!("{text}");
}
