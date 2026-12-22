// E0277: no impl of the trait for the type argument
trait Tr {
    fn m(&self) -> i64;
}
struct S;
struct Other;
impl Tr for Other {
    fn m(&self) -> i64 {
        1
    }
}
fn need<T: Tr>(t: &T) -> i64 {
    t.m()
}
fn main() {
    need(&S);
}
