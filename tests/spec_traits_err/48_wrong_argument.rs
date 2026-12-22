// E0308: an argument has the wrong type for the trait method
trait Tr {
    fn a(&self, n: i64) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self, n: i64) -> i64 {
        n
    }
}
fn f<T: Tr>(t: &T) -> i64 {
    t.a(true)
}
fn main() {
    f(&S);
}
