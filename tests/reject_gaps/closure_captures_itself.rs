use std::cell::RefCell;
struct A<T: Fn()> { x: RefCell<Option<T>>, b: i32 }
fn main() {
    let p = A { x: RefCell::new(None), b: 4 };
    let q = || { let whole = &p; println!("{}", whole.b); }; //~ ERROR
    *(p.x.borrow_mut()) = Some(q);
}
