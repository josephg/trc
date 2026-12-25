struct Bar<T>(T);
impl<T> Bar<T> {
    fn f() -> [u8; std::mem::size_of::<Self>()] { loop {} }
}
fn main() {}
