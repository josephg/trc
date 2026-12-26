// Without `DerefMut` a change behind a raw pointer goes by `deref`, and asks for no `mut`.
use std::pin::Pin;
use std::rc::Rc;
struct Inner {
    raw: *mut u8,
}
fn by_rc(x: Rc<Inner>) {
    unsafe {
        *x.raw += 1;
    }
}
fn by_pin(x: Pin<&Inner>) {
    unsafe {
        *x.raw += 1;
    }
}
fn by_slice(x: &[*mut u8]) {
    unsafe {
        *x[0] += 1;
    }
}
fn by_value(x: Vec<*mut u8>) {
    let first = x[0];
    unsafe {
        *first += 1;
        *{ x[0] } += 1;
        *(x[0] as *mut i8) += 1;
        *x[0].add(0) += 1;
    }
}
fn main() {
    let mut n = 0;
    let raw = &raw mut n;
    by_rc(Rc::new(Inner { raw }));
    by_pin(Pin::new(&Inner { raw }));
    by_slice(&[raw]);
    by_value(vec![raw]);
    println!("{}", unsafe { *raw });
}
