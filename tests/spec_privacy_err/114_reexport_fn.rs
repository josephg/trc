// E0364: `pub use` of a private fn
mod a {
    fn f() {}
    pub use self::f as g; //~
}
fn main() {}
