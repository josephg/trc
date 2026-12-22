// E0186: no receiver where the trait has one
trait Tr {
    fn a(&self) -> i64;
}
struct S;
impl Tr for S {
    fn a() -> i64 {
        1
    }
}
fn main() {}
