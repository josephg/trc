// E0277: the associated type does not meet the bound in the trait
trait Num {
    fn num(&self) -> i64;
}
trait Tr {
    type Out: Num;
}
struct S;
impl Tr for S {
    type Out = bool;
}
fn main() {}
