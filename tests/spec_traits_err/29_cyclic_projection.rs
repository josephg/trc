// E0275: a projection that is defined by itself
trait Tr {
    type Out;
}
struct S;
impl Tr for S {
    type Out = <S as Tr>::Out;
}
fn main() {}
