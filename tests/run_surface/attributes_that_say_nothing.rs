// Attributes that rustc only warns of, and `#[inline]` of a closure.
#![allow(unused_attributes)]
fn main() {
    #[no_mangle]
    let x = 1;
    let f = { #[inline] |y: i32| y + x };
    println!("{}", f(2));
}
