// E0382
// What is bound before an `@` and behind it.
struct U;
fn main() {}
fn moved() { let a @ ref b = U; } //~ ERROR
fn param(a @ ref b: U) {} //~ ERROR
fn arm(x: Option<U>) { match x { a @ Some(ref b) => {} _ => {} } } //~ ERROR
fn twice(mut x: Option<U>) { let ref mut a @ ref mut b = x; } //~ ERROR
fn both(mut x: Option<U>) { match x { ref mut a @ Some(ref b) => {} _ => {} } } //~ ERROR
