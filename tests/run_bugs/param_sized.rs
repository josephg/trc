// A blanket impl for `T`, which has a size, is none for a parameter that may have none: the method is that of `&T`.
trait S { fn s(&self) -> usize; }
impl<T: AsRef<str>> S for T { fn s(&self) -> usize { std::mem::size_of_val(self) * 100 + self.as_ref().len() } }
trait O { fn o(&self) -> u8; }
impl<T: ?Sized + AsRef<str>> O for T { fn o(&self) -> u8 { self.as_ref().as_bytes()[0] } }
trait M { fn m(&self) -> usize { 7 } }
impl<T: ?Sized> M for T {}
fn f<T: ?Sized + AsRef<str>>(x: &T) -> usize { x.s() }
fn g<T: AsRef<str>>(x: &T) -> usize { x.s() }
fn h<T: ?Sized + AsRef<str>>(x: &T) -> (u8, usize) { (x.o(), x.m()) }
fn b<T: ?Sized + AsRef<str>>(x: Box<T>) -> usize { (&*x).s() }
struct W<T: ?Sized>(T);
impl<T: ?Sized + AsRef<str>> W<T> { fn t(&self) -> usize { (&self.0).s() } }
fn main() {
    println!("{} {} {} {}", f("abc"), f(&String::from("ab")), "abcde".s(), g(&"x"));
    println!("{:?} {:?} {}", h("abc"), h(&String::from("zb")), b(Box::<str>::from("four")));
    println!("{}", W(String::from("ab")).t());
}
