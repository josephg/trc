// E0364: `pub use` of a private import
mod x { pub(crate) fn f() {} }
mod a {
    use crate::x::f;
    pub use self::f as g; //~
}
fn main() {}
