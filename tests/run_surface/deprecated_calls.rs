// Calls of deprecated fns are told by their paths, in crates with many fns and few types too.
mod old {
    #[deprecated(note = "take `new`")]
    pub fn gone() -> u8 { 1 }
    pub struct S;
    impl S {
        #[deprecated]
        pub fn m(&self) -> u8 { 2 }
        #[deprecated]
        pub fn n() -> u8 { 3 }
    }
    pub trait T {
        #[deprecated]
        fn t(&self) -> u8 { 4 }
    }
    impl T for S {}
}
use old::T;
fn main() {
    println!("{}", old::gone() + old::S.m() + old::S::n() + old::S.t());
    println!("{:?}", " a".trim_left());
}
