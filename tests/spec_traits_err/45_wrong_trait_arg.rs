// E0277: implemented for another argument of the trait
trait Conv<T> {
    fn conv(&self) -> T;
}
struct S;
impl Conv<i64> for S {
    fn conv(&self) -> i64 {
        1
    }
}
fn f<T: Conv<bool>>(t: &T) -> bool {
    t.conv()
}
fn main() {
    f(&S);
}
