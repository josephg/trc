// E0185: a receiver where the trait has none
trait Tr {
    fn a() -> i64;
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
