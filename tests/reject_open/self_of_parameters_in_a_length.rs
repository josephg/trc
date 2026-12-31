struct A<'a>(&'a u8);
impl<'a> A<'a> {
    const LENGTH: usize = 20;
    fn a() -> [u8; Self::LENGTH] { //~ ERROR generic `Self` types are currently not permitted
        [0; Self::LENGTH]
    }
}
struct B;
impl B {
    const LENGTH: usize = 20;
    fn a() -> [u8; Self::LENGTH] { [0; Self::LENGTH] }
}
trait D<T = Self> {}
fn d(_: &dyn D) {} //~ ERROR E0393
fn main() {
    enum E { A { x: u32 } }
    let o = E::A { x: 5 };
    E::A { x: 6, ..o }; //~ ERROR E0436
}
