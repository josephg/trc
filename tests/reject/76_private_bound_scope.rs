mod m {
    pub trait A {
        fn f(&self) {}
    }
    impl A for u8 {}
}
use m::A as B;
fn g<T: A>(t: T) {}
fn main() {}
