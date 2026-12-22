// E0283: two impls fit and nothing decides, up to the end of the body
trait Conv<T> {
    fn conv(&self) -> T;
}
struct S;
impl Conv<u8> for S {
    fn conv(&self) -> u8 {
        1
    }
}
impl Conv<bool> for S {
    fn conv(&self) -> bool {
        true
    }
}
fn main() {
    let x = S.conv();
}
