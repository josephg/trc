// E0277: a fn that is told to take a slice as a value, only named, which only the other crate allows
//@ a.rs
#![feature(unsized_fn_params)]
pub fn udrop<T: ?Sized>(_: T) {}
pub fn by_reference<T: ?Sized>(_: &T) {}
//@ main.rs: a
use a::{by_reference, udrop};
fn main() {
    let _f = udrop::<u8>;
    let _g: fn(&str) = by_reference;
    let _f = udrop::<[u8]>; //~
}
