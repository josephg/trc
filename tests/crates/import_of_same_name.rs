//@ mk.rs
pub mod serialize {
    pub trait Serialize {
        fn n(&self) -> u8;
    }
}
pub mod data {
    pub const X: u8 = 1;
}
pub struct Q;
//@ main.rs: mk
// `pub use serialize::serialize` with a module `serialize` of the crate and one that a glob of a library brings.
pub use driver::parse;
pub use mk::*;
pub use serialize::serialize;
pub mod driver {
    pub fn parse() -> u8 {
        1
    }
}
pub mod serialize {
    pub use mk::serialize::Serialize;
    pub fn serialize<T: Serialize>(t: &T) -> u8 {
        t.n()
    }
}
fn main() {
    struct A;
    impl serialize::Serialize for A {
        fn n(&self) -> u8 {
            7
        }
    }
    println!("{} {}", serialize(&A), parse());
}
//@ expected
7 1
