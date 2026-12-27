// The type of the impl is one with a parameter, and what the value derefs to holds for every lifetime.
use std::ops::Deref;
struct Outer(Inner<Box<dyn Fn(&u8) -> u8>>);
struct Inner<T: ?Sized>(T);
struct Plain;
impl Deref for Plain {
    type Target = Inner<dyn Fn(&())>;
    fn deref(&self) -> &Self::Target { &Inner(|_: &()| println!("called")) }
}
impl<T> Inner<dyn Fn(T)> {
    fn method(&self) -> usize { std::mem::size_of_val(self) }
}
impl Outer {
    fn call(&self) -> u8 { (self.0.0)(&4) }
}
fn main() {
    println!("{}", Plain.method());
    println!("{}", Outer(Inner(Box::new(|x| x + 1))).call());
}
