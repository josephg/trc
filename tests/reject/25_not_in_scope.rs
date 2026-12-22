mod m {
    pub trait A {
        fn f(&self) {}
    }
    impl A for super::S {}
}
struct S;
fn main() {
    S.f();
}
