trait A {
    fn f(self) -> u8 //~ ERROR
        Self: Sized;
}
fn main() {}
