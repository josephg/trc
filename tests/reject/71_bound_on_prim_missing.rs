trait A {}
impl A for u8 {}
fn f<T: A>(t: T) {}
fn main() {
    f(1u16);
}
