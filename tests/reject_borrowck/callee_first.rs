// E0499
// A `FnMut` is borrowed before its arguments are read, and so is a receiver behind an own `Deref` or `Index`.
fn main() {}
fn twice(mut f: impl FnMut(usize) -> usize) { f(f(1)); } //~ ERROR
fn boxed(mut f: Box<dyn FnMut(usize) -> usize>) { f(f(1)); } //~ ERROR
fn closure() { let mut x = 0; let mut f = |n: usize| { x += n; x }; f(f(1)); } //~ ERROR
fn of_slice(mut v: Vec<u8>) { v.swap(v.len(), 1); } //~ ERROR
fn element(mut v: Vec<Vec<u8>>) { v[0].push(v.len() as u8); } //~ ERROR
fn guard(v: &std::cell::RefCell<Vec<u8>>) { let mut b = v.borrow_mut(); b.push(b.len() as u8); } //~ ERROR
