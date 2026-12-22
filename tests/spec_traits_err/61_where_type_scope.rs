// E0599: the same for a where-clause on a type that is no parameter
mod m {
    pub trait Num {
        fn num(&self) -> i64;
    }
}
struct W<T>(T);
fn f<T>(w: &W<T>) -> i64
where
    W<T>: m::Num,
{
    w.num()
}
fn main() {}
