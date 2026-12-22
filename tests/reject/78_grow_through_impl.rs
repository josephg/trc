trait G {
    fn g(&self, n: u32);
}
#[derive(Clone, Copy)]
struct W<T>(T);
impl G for u8 {
    fn g(&self, _: u32) {}
}
impl<T: G + Copy> G for W<T> {
    fn g(&self, n: u32) {
        f(W(*self), n)
    }
}
fn f<T: G + Copy>(t: T, n: u32) {
    if n > 0 {
        t.g(n - 1)
    }
}
fn main() {
    f(W(1u8), 3);
}
