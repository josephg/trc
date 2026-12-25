// E0506
// It is copied into the closure by `&`, as the closure takes the reference itself.
fn change<'a, T: ?Sized>(mut s: &'a T, other: &'a T) -> bool {
    let c = || std::ptr::eq(&s, &s);
    s = other; //~ ERROR
    c()
}
fn main() { change::<str>("a", "b"); }
