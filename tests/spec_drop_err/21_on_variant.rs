// E0573: a variant is no type
enum E {
    A(i64),
}
impl Drop for E::A {
    fn drop(&mut self) {}
}
fn main() {
    let _e = E::A(1);
}
