struct Holder<T>(T);
impl<T: Copy> Holder<T> {
    fn copied(&self) -> T { self.0 }
}
fn number(again: bool) -> Holder<impl Sized> {
    if again {
        number(false).copied(); //~ ERROR E0599
    }
    Holder(21u32)
}
fn main() {
    number(true);
}
