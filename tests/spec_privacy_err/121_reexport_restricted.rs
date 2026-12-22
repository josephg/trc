// E0364: `pub(crate) use` of a `pub(super)` fn
mod a {
    pub mod b { pub(super) fn f() {} }
    pub(crate) use b::f; //~
}
fn main() {}
