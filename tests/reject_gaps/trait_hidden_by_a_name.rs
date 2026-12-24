mod a {
    pub trait T {
        fn m(&self) {}
    }
    impl T for u8 {}
}

mod b {
    use crate::a::*;
    pub struct T;

    pub fn f() {
        0u8.m(); //~ ERROR
    }
}

fn main() {
    b::f();
}
