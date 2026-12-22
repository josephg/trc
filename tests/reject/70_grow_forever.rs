trait G {
    fn g(&self, n: u32);
}
struct W<T>(T);
impl G for u8 {
    fn g(&self, n: u32) {}
}
impl<T: G + Copy> G for W<T> {
    fn g(&self, n: u32) {}
}
fn f<T: G + Copy>(t: T, n: u32) {
    f((t, t), n)
}
fn main() {
    f(1u8, 1);
}
