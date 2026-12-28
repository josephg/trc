// Before edition 2024 the values without a name of the last expression of a block end behind its variables, also one
// that is only read through its `Deref`; and what a pattern takes of a borrowed value ends with that.
use std::cell::RefCell;
struct N(i32);
fn made() -> N {
    N(1)
}
fn read() -> i32 {
    let a = RefCell::new(1);
    *a.borrow() //~ ERROR `a` does not live long enough
}
fn calculated() -> i32 {
    let b = {
        let a = Box::new(RefCell::new(4));
        *a.borrow() + 1 //~ ERROR `*a` does not live long enough
    };
    b
}
fn set() {
    let a = RefCell::new(1);
    *a.borrow_mut() = 2 //~ ERROR `a` does not live long enough
}
fn by_pattern<'a>() -> &'a i32 {
    let &N(ref x) = &made();
    x //~ ERROR cannot return value referencing temporary value
}
fn changed_constant() -> &'static mut i32 {
    let ref mut x = 12;
    x //~ ERROR cannot return value referencing temporary value
}
fn known_later() {
    let mut last = None;
    let mut i = 0;
    while i < 3 {
        i += 1; //~ ERROR cannot assign to `i` because it is borrowed
        last.insert(&i);
    }
}
fn main() {
    let a = RefCell::new(1);
    let x = *a.borrow() + 1;
    *a.borrow_mut() += x;
    let y = {
        let b = RefCell::new(2);
        let y = *b.borrow();
        y
    };
    let &N(ref z) = &made();
    let ref c = 12;
    println!("{} {} {} {}", a.borrow(), y, z, c);
    println!("{} {} {} {}", read(), calculated(), by_pattern(), changed_constant());
    set();
    known_later();
}
