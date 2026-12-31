// What is wrong with one declaration hides nothing that is wrong with another, nor in the bodies.
struct S<T>(T, Missing); //~ ERROR
struct U<T>(u8); //~ ERROR
fn first(a: Vec<Unknown>, b: Option<u8, u8>) -> u8 { //~ ERROR
    a.len()
}
fn second(a: S<u8>) -> u8 {
    a.0 + "x" //~ ERROR
}
trait Tr: NoTrait { //~ ERROR
    type A;
    fn f(&self) -> Self::B; //~ ERROR
}
impl Tr for u8 {
    type A = NoType; //~ ERROR
    fn f(&self) -> u8 {
        *self
    }
}
enum E {
    One(Nothing), //~ ERROR
    Two { a: Self::X }, //~ ERROR
}
fn main() {
    let x: u8 = "y"; //~ ERROR
    let y: u8 = first(vec![], None);
    second(1u8); //~ ERROR
}
