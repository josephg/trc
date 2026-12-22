// E0599: a parameter supports only what its bounds provide
trait Tr {
    fn m(&self) -> i64;
}
impl Tr for u8 {
    fn m(&self) -> i64 {
        1
    }
}
fn f<T>(t: &T) -> i64 {
    t.m()
}
fn main() {
    f(&1u8);
}
