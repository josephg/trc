// Nothing in this program has a `Drop` but guards of the library, which are only made in passing.
use std::cell::RefCell;
fn lent(c: &RefCell<i32>) { { let _r = c.borrow_mut(); } println!("{}", c.try_borrow().is_ok()); }
fn of<T>(c: &RefCell<i32>, _: T) { *c.borrow_mut() = 2; println!("{}", c.try_borrow().is_ok()); }
fn main() {
    let c = RefCell::new(1);
    lent(&c);
    of(&c, 1);
    { let _r = c.borrow(); }
    println!("{}", c.try_borrow_mut().is_ok());
    let f = || { *c.borrow_mut() += 1; c.try_borrow().is_ok() };
    println!("{} {}", f(), *c.borrow());
}
