// E0599: the same for a bound on the associated type in the trait
mod m {
    pub trait Num {
        fn num(&self) -> i64;
    }
    pub trait Tr {
        type Out: Num;
        fn out(&self) -> Self::Out;
    }
}
fn f<T: m::Tr>(t: &T) -> i64 {
    t.out().num()
}
fn main() {}
