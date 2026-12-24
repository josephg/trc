trait A {
    fn f(self) -> u8
        Self: Sized; //~ ERROR
}
fn main() {}
