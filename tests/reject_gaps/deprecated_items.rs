// Not only calls: constants, statics, types, traits, modules and variants, of the library too.
#![deny(deprecated)]
#![allow(dead_code)]

use std::u8; //~ ERROR use of deprecated module

mod old {
    #[deprecated(note = "x")]
    pub struct Old;
    #[deprecated]
    pub const C: u8 = 1;
    #[deprecated]
    pub static S: u8 = 1;
    #[deprecated]
    pub type A = u8;
    #[deprecated]
    pub trait T {}
    pub enum E {
        #[deprecated]
        X,
        Y,
    }
}

mod user {
    use super::old;

    pub struct V(pub super::old::Old); //~ ERROR use of deprecated
    impl old::T for V {} //~ ERROR use of deprecated trait
    pub fn g(_: old::A) -> u8 { //~ ERROR use of deprecated type alias
        old::C //~ ERROR use of deprecated constant
    }
}

#[deprecated]
struct Me(u8);
#[deprecated]
fn me() -> u8 {
    old::S //~ ERROR use of deprecated static
}

fn main() {
    let _ = std::i32::MAX; //~ ERROR use of deprecated constant
    let _ = i32::MAX;
    println!("{}", old::C); //~ ERROR use of deprecated constant
    match old::E::Y {
        old::E::X => {} //~ ERROR use of deprecated unit variant
        old::E::Y => {}
    }
}
