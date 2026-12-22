// E0599: the trait is not in scope
mod m {
    pub trait Tr {
        fn a(&self) -> i64;
    }
    impl Tr for super::S {
        fn a(&self) -> i64 {
            1
        }
    }
}
struct S;
fn main() {
    S.a();
}
