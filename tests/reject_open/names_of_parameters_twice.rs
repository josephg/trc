fn a<T, T>(s: T, u: T) {} //~ ERROR E0403
struct S<T, T>(T); //~ ERROR E0403
struct R<T>(T);
impl<T> R<T> {
    fn b<T>(&self) {} //~ ERROR E0403
    fn c<U>(&self) { fn d<T, U>(_: T, _: U) {} }
}
trait A<const N: usize> {
    fn e<const N: usize>(&self); //~ ERROR E0403
}
fn main() {}
