// E0365: `pub use` of a `pub(crate)` struct with fields
mod a {
    pub(crate) struct S { pub x: i32 }
    pub mod b { pub use super::S; } //~
}
fn main() { a::b::S { x: 1 }; }
