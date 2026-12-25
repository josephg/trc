// Traits that come from globs under the same name: the first counts, unless one comes under another name too.
mod a { pub trait T { fn x(&self) -> u8 { 1 } } impl T for u8 {} }
mod b { pub trait T { fn y(&self) -> u8 { 2 } } impl T for u8 {} }
mod c { pub struct T; }
mod d { pub use crate::a::T as U; }
mod e { pub use crate::a::*; }
use a::*;
use c::*;
fn main() {
    assert_eq!(1u8.x(), 1);
    { use b::*; assert_eq!(1u8.y() + 1u8.x(), 3); }
    { use b::*; use d::*; assert_eq!(1u8.y() + 1u8.x(), 3); }
    { use a::T; use b::*; assert_eq!(T::x(&1u8), 1); }
    { use e::*; use b::*; assert_eq!(1u8.x(), 1); }
    let _ = size_of::<c::T>();
}
