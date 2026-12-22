// E0364: one private name in a re-exported group
mod a {
    pub fn f() {}
    fn g() {}
    pub mod b {
        pub use super::{
            f,
            g, //~
        };
    }
}
fn main() { a::b::f(); }
