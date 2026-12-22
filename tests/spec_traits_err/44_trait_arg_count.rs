// E0107: the trait takes a type argument
trait Conv<T> {
    fn conv(&self) -> T;
}
struct S;
impl Conv for S {
    fn conv(&self) -> i64 {
        1
    }
}
fn main() {}
