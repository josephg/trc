// E0326: an associated const has another type than in the trait
trait Tr {
    const N: usize;
}
struct S;
impl Tr for S {
    const N: i64 = 1;
}
fn main() {}
