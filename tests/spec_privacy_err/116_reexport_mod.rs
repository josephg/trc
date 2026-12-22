// E0365: `pub use` of a private module
mod a {
    mod b { pub fn f() {} }
    pub use self::b as c; //~
}
fn main() {}
