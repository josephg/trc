// E0276: a method of the impl has a bound that the trait has not
trait Num {
    fn num(&self) -> i64;
}
trait Tr {
    fn a<T>(&self, t: &T) -> i64;
}
struct S;
impl Tr for S {
    fn a<T: Num>(&self, t: &T) -> i64 {
        t.num()
    }
}
fn main() {}
