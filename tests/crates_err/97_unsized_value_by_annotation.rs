// E0277: the type of a variable says that a fn takes a slice as a value, which only the other crate allows
//@ a.rs
#![feature(unsized_fn_params)]
pub fn udrop<T: ?Sized>(_: T) {}
pub fn by_reference<T: ?Sized>(_: &T) {}
//@ main.rs: a
use a::{by_reference, udrop};
fn main() {
    let _f = udrop::<u8>;
    let _g: fn(&str) = by_reference;
    let _f: fn([u8]) = udrop; //~
}
