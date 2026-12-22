// E0308: a projection is the type of the impl, and no other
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
fn main() {
    let x: bool = S.out();
}
