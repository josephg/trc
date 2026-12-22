// E0053: `&mut self` where the trait has `&self`
trait Tr {
    fn a(&self) -> i64;
}
struct S;
impl Tr for S {
    fn a(&mut self) -> i64 {
        1
    }
}
fn main() {}
