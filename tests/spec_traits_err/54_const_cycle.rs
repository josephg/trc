// E0391: an associated const that is defined by itself
trait Tr {
    const N: usize;
}
struct S;
impl Tr for S {
    const N: usize = <S as Tr>::N + 1;
}
fn main() {
    <S as Tr>::N;
}
