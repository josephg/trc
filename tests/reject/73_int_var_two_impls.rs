trait A {}
impl A for u8 {}
impl A for u16 {}
fn f<T: A>(t: T) {}
fn main() {
    f(1);
}
