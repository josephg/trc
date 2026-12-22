// E0364: `pub use` of a `pub(crate)` fn
mod a {
    pub(crate) fn f() {}
    pub mod b { pub use super::f; } //~
}
fn main() { a::b::f(); }
