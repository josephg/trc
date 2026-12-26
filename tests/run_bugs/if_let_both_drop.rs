// edition: 2024
// The variable of an `if let` borrows from a temporary of its condition, and both have destructors: since 2024 the
// temporary ends with the branch, but after the variable.
use std::cell::{Ref, RefCell};
struct Outer(RefCell<Inner>);
struct Inner(RefCell<u8>);
impl Outer {
    fn borrow(&self) -> Ref<'_, Inner> {
        self.0.borrow()
    }
}
impl Inner {
    fn get(&self) -> Option<Ref<'_, u8>> {
        Some(self.0.borrow())
    }
}
struct Noisy<'a>(&'static str, &'a u8);
impl Drop for Noisy<'_> {
    fn drop(&mut self) {
        println!("drop {} {}", self.0, self.1);
    }
}
impl Noisy<'_> {
    fn inner(&self) -> Option<Noisy<'_>> {
        Some(Noisy("inner", self.1))
    }
}
fn returned(o: &Outer) -> u8 {
    if let Some(e) = o.borrow().get() {
        return *e;
    }
    0
}
fn chained(o: &Outer) -> u8 {
    if let Some(e) = o.borrow().get() && let Some(n) = Noisy("temporary", &e).inner() {
        *n.1 + 1
    } else {
        0
    }
}
fn main() {
    let o = Outer(RefCell::new(Inner(RefCell::new(4))));
    println!("{} {}", returned(&o), chained(&o));
    let x = Box::new(7);
    if let Some(e) = Noisy("temporary", &x).inner() {
        println!("in {}", e.0);
    } else {
        println!("none");
    }
    while let Some(e) = Noisy("condition", &x).inner() {
        println!("in {}", e.0);
        break;
    }
}
