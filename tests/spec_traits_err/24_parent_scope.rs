// E0599: an import of the parent module does not count in the child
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
use m::Tr;
pub struct S;
mod child {
    pub fn f(s: &super::S) -> i64 {
        s.a()
    }
}
fn main() {
    S.a();
    child::f(&S);
}
