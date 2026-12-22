// E0599: a path `S::new` needs the trait in scope as well
mod m {
    pub trait Tr {
        fn new() -> Self;
    }
    impl Tr for super::S {
        fn new() -> super::S {
            super::S
        }
    }
}
struct S;
fn main() {
    S::new();
}
