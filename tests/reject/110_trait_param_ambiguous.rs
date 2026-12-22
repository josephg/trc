trait C<X> {
    fn c(&self) -> X;
}
impl C<u8> for u8 {
    fn c(&self) -> u8 {
        1
    }
}
impl C<bool> for u8 {
    fn c(&self) -> bool {
        true
    }
}
fn main() {
    1u8.c();
}
