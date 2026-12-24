// `E::{self}` imports the enum as visible as it was declared, though the path leads over a `use` that fewer may see. Found by filefuzz.
mod facade {
    mod inner { mod deep { pub enum E { A, B(u8) } pub mod m { pub fn f() -> u8 { 7 } } pub trait T { fn t(&self) -> u8 { 9 } } impl T for u8 {} } pub(super) use deep::{E, m, T}; }
    pub use self::inner::E::{self, B as Bee};
    pub use self::inner::m::{self as n};
    pub use self::inner::T::{self};
}
use facade::*;
fn main() { println!("{} {} {} {}", matches!(E::A, facade::E::A), matches!(Bee(1), E::B(1)), n::f(), 1u8.t()); }
