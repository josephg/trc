// E0308: under a bound an associated type is no known type, whatever the impls say
trait Tr {
    type Out;
    fn out(&self) -> Self::Out;
}
struct S;
impl Tr for S {
    type Out = i64;
    fn out(&self) -> i64 {
        1
    }
}
fn f<T: Tr>(t: &T) -> i64 {
    t.out()
}
fn main() {
    f(&S);
}
