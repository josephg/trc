// E0049: the number of type parameters of a method differs from the trait
trait Tr {
    fn a<T>(&self, t: T) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self, t: u8) -> i64 {
        1
    }
}
fn main() {}
