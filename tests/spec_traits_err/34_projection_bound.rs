// E0277: a where-clause on a projection that the argument does not meet
trait Num {
    fn num(&self) -> i64;
}
trait Tr {
    type Out;
    fn out(&self) -> Self::Out;
}
struct S;
impl Tr for S {
    type Out = bool;
    fn out(&self) -> bool {
        true
    }
}
fn f<T: Tr>(t: &T) -> i64
where
    T::Out: Num,
{
    t.out().num()
}
fn main() {
    f(&S);
}
