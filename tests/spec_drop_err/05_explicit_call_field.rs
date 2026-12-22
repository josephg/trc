// E0040: nor on a field, through a reference
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
struct S {
    d: D,
}
fn f(s: &mut S) {
    s.d.drop();
}
fn main() {
    f(&mut S { d: D(1) });
}
