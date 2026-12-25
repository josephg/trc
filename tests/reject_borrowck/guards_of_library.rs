// E0506
use std::cell::RefCell;
use std::sync::RwLock;
fn main() {
    let (mut c, l) = (RefCell::new(vec![1]), RwLock::new(1));
    let read = l.read().unwrap();
    let r = std::cell::Ref::map(c.borrow(), |x| &x[0]);
    c = RefCell::new(vec![]); //~ ERROR
    println!("{r} {read}");
}
