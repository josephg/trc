// The type of a value that is never there is `!` now: what `unsafe` code does with it changed.
use std::{marker, mem, ptr};
unsafe fn make<T>(_: Option<T>) {}
struct Of<T>(marker::PhantomData<T>);
impl<T> Of<T> {
    unsafe fn get(&self) -> T {
        todo!()
    }
}
fn call() {
    if false { unsafe { mem::zeroed() } } else { return; };
}
fn read() {
    if false { unsafe { *ptr::from_ref(&()).cast() } } else { return; };
}
fn argument() {
    if false {
        let x = None;
        unsafe { make(x) }
        x.unwrap()
    } else {
        return;
    };
}
fn method() {
    if false { unsafe { Of(marker::PhantomData).get() } } else { return; };
}
fn known() {
    if true { unsafe { mem::zeroed() } } else { return }
    let _x: u8 = if false { unsafe { mem::zeroed() } } else { return };
}
fn main() {}
