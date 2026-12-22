// E0599: `T::Out: Num` proves the bound, but only parameters get methods from bounds: here `Num` must be in scope
mod m {
    pub trait Num {
        fn num(&self) -> i64;
    }
    pub trait Tr {
        type Out;
        fn out(&self) -> Self::Out;
    }
}
fn f<T: m::Tr>(t: &T) -> i64
where
    T::Out: m::Num,
{
    t.out().num()
}
fn main() {}
