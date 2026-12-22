// E0184: the same for an enum
#[derive(Clone, Copy)]
enum E {
    A,
    B(i64),
}
impl Drop for E {
    fn drop(&mut self) {}
}
fn main() {
    let _e = E::B(1);
    let _f = E::A;
}
