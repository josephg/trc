// E0433: `as _` brings no name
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
use m::Tr as _;
struct S;
fn main() {
    S.a();
    Tr::a(&S);
}
