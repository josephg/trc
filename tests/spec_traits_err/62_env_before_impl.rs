// E0308: the bound `A<u8>` is chosen before the blanket impl of `A<u16>`, although that would fit
trait A<X> {
    fn a(&self) -> X;
}
impl A<u8> for u8 {
    fn a(&self) -> u8 {
        1
    }
}
impl<T> A<u16> for T {
    fn a(&self) -> u16 {
        1
    }
}
fn f<T: A<u8>>(t: T) -> u16 {
    t.a()
}
fn main() {
    f(1u8);
}
