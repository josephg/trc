// E0308: `&Self` is one type: another implementor does not fit
trait Tr {
    fn same(&self, other: &Self) -> bool {
        true
    }
}
struct A;
struct B;
impl Tr for A {}
impl Tr for B {}
fn main() {
    A.same(&B);
}
