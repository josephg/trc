// `new` gives a pointer to a type with a size, which is converted to one to a `dyn Debug` on return. So that is not what
// `_` stands for in the closure, though we say so.
use std::fmt::Debug;

fn new<T, U, F: FnOnce(*mut U) -> *mut T>(value: U, cast: F) -> *mut T {
    cast(Box::into_raw(Box::new(value)))
}
fn converted<R: Debug + 'static>(value: R) -> *mut dyn Debug {
    new(value, |p| p as *mut _)
}

fn main() {
    let in_a_variable: *mut dyn Debug = new("x", |p| p as *mut _);
    unsafe { println!("{:?} {:?}", &*converted(5), &*in_a_variable) };
}
