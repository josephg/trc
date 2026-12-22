// E0277: the impl of a supertrait is missing
trait Base {
    fn b(&self) -> i64;
}
trait Sub: Base {
    fn s(&self) -> i64 {
        self.b()
    }
}
struct S;
impl Sub for S {}
fn main() {}
