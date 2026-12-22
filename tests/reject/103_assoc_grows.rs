trait A {
    type T;
}
struct W<X>(X);
impl<X> A for W<X> {
    type T = <W<W<X>> as A>::T;
}
fn main() {
    let x: <W<u8> as A>::T = 1;
}
