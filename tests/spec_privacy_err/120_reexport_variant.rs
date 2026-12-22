// E0364: `pub use` of a variant of a private enum
mod a {
    enum E { A }
    pub use self::E::A; //~
    pub fn f() { let _a = A; }
}
fn main() { a::f(); }
