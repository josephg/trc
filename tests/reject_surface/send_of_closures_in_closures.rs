use std::rc::Rc;
fn need<T: Send>(_: T) {}
fn a(r: Rc<u32>) -> impl Iterator<Item = u32> { (0..3).flat_map(move |x| { let r = r.clone(); (0..x).filter(move |d| *d < *r) }) }
fn main() { need(a(Rc::new(2))); } //~ ERROR cannot be sent between threads safely
