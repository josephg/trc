// The type to coerce to may be known but for what a closure returns.
use std::{cell::RefCell, rc::Rc};
fn main() {
    let a: Rc<RefCell<dyn FnMut(isize) -> _>> = Rc::new(RefCell::new(|x| (x as u8)));
    println!("{}", a.borrow_mut()(261));
    let b: Box<RefCell<dyn Fn(u8) -> _>> = Box::new(RefCell::new(|x| Some(x)));
    println!("{:?}", b.borrow()(3));
    let c: &RefCell<[_]> = &RefCell::new([1u8, 2]); println!("{:?}", c.borrow());
}
