// Constant fns with values of any type that they do not drop.
use std::mem::{forget, ManuallyDrop};
struct S<T>(T, u8);
impl<T> S<T> {
    const fn new(a: T) -> S<T> { S(a, 1) }
    const fn first(self) -> T where T: Copy { self.0 }
    const fn by_ref(&self) -> (&T, u8) { (&self.0, self.1) }
}
const fn kept<T>(a: T) -> ManuallyDrop<T> { ManuallyDrop::new(a) }
const fn gone<T>(a: T) { forget(a) }
const fn either<T: Copy>(a: Option<T>, or: T) -> T {
    match a { Some(a) => a, None => or }
}
const fn pair<A, B>(a: A, b: B) -> (B, A) { (b, a) }
const fn none<T>() -> Option<T> { None }
const fn of_ref<'a, T>(a: &'a [T], or: &'a T) -> &'a T { if a.is_empty() { or } else { &a[0] } }
fn main() {
    const P: (u8, &str) = pair("a", 3);
    println!("{} {:?} {}", S::new(5).first(), S::new("x").by_ref(), *kept(7));
    gone(String::from("lost"));
    println!("{} {:?} {:?} {}", either(None, 4), P, none::<u8>(), of_ref(&[], &9));
}
