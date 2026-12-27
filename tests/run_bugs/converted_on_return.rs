// `new` gives a pointer to a type with a size, which is converted to one to a `dyn Debug` on return or for a variable:
// the `_` in the closure is that type.
use std::fmt::Debug;

fn new<T, U, F: FnOnce(*mut U) -> *mut T>(value: U, cast: F) -> *mut T {
    cast(Box::into_raw(Box::new(value)))
}
fn converted<R: Debug + 'static>(value: R) -> *mut dyn Debug {
    new(value, |p| p as *mut _)
}
fn itself<T: ?Sized>(p: *const T) -> *const T {
    p
}

fn main() {
    let in_a_variable: *mut dyn Debug = new("x", |p| p as *mut _);
    unsafe { println!("{:?} {:?}", &*converted(5), &*in_a_variable) };
    let n = 7u8;
    let later = &raw const n as *const _;
    let of_later: *const dyn Debug = later;
    let through: *const dyn Debug = itself(&raw const n as *const _);
    unsafe { println!("{:?} {:?}", &*of_later, &*through) };
}
