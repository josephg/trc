// E0061: too few arguments for the trait method
trait Tr {
    fn a(&self, n: i64) -> i64;
}
fn f<T: Tr>(t: &T) -> i64 {
    t.a()
}
fn main() {}
