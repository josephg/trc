// E0790: a static method of a trait without any self type
trait Tr {
    fn n() -> i64;
}
struct S;
impl Tr for S {
    fn n() -> i64 {
        1
    }
}
fn main() {
    Tr::n();
}
