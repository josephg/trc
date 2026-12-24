// Names at the start of the path of a macro: from a glob import if nothing else has them, or if it is the same crate.
mod other { pub mod inner { #[macro_export] macro_rules! three { () => { 3 } } pub use three as number; } pub use ::std; }
mod m {
    use crate::other::*;
    pub fn f() -> i32 { std::assert!(true); inner::number!() }
}
mod own {
    #[allow(unused_imports)] use crate::other::*;
    mod std { pub use crate::three as number; }
    pub fn f() -> i32 { std::number!() + 1 }
}
macro_rules! call { () => { inner::number!() + 2 } }
mod late { use crate::other::*; pub fn f() -> i32 { call!() } }
fn main() { assert!(m::f() + own::f() + late::f() == 12); }
