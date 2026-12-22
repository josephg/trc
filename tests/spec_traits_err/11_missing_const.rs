// E0046: an associated const without default is missing in the impl
trait Tr {
    const N: usize;
    const M: usize = 1;
}
struct S;
impl Tr for S {}
fn main() {}
