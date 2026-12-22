// E0364: `pub use` of a private fn of the root
fn f() {}
mod a { pub use crate::f; } //~
fn main() { a::f(); }
