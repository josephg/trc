//! Imports with `pub(crate)` and the like that no other module uses.
#![allow(dead_code, unused_macros)]
mod tools {
    pub fn by_path() {} pub fn by_glob() {} pub fn by_use() {} pub fn not() {} pub fn outside() {} pub fn renamed() {}
    pub trait Tr { fn tr(&self) {} } impl Tr for u8 {}
    pub trait Never { fn never(&self) {} } impl Never for u8 {}
    pub mod inner { pub fn deep() {} }
    macro_rules! mac { () => {} }
    macro_rules! idle_mac { () => {} }
    pub(crate) use mac;
    pub(crate) use idle_mac;
}
mod shared {
    pub(crate) use crate::tools::by_path;
    pub(crate) use crate::tools::{by_glob, by_use, not};
    pub(super) use crate::tools::outside;
    pub(crate) use crate::tools::Tr;
    pub(crate) use crate::tools::Never;
    pub(crate) use crate::tools::inner;
    pub(in crate::shared) use crate::tools::renamed as other;
}
mod user {
    use super::shared::*;
    pub fn f() { by_glob(); 1u8.tr(); }
}
mod user2 {
    use crate::shared::{by_use, inner::deep};
    fn outside() {}
    pub fn f() { crate::shared::by_path(); by_use(); deep(); outside(); crate::tools::mac!(); }
}
fn main() { user::f(); user2::f(); }
mod reach { fn lone() {} mod a { pub(super) use super::lone; } mod b { #[allow(unused)] use super::a::*; } mod c { pub(super) use super::lone; } pub mod d { use super::c::*; pub fn go() { lone(); } } }
