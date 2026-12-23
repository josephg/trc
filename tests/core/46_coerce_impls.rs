// Impls of `CoerceUnsized` whose field is a `Box` of a struct that ends in the parameter, or that hold a marker.
#![feature(coerce_unsized, unsize)]
use std::{marker::{PhantomData, Unsize}, ops::CoerceUnsized};
extern "C" { fn putchar(c: i32) -> i32; }
struct In<T: ?Sized> { n: u8, data: T }
struct Out<T: ?Sized> { ptr: Box<In<T>>, m: PhantomData<T> }
impl<T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<Out<U>> for Out<T> {}
fn main() {
    let a: Out<[u8]> = Out { ptr: Box::new(In { n: b'c', data: [b'a', b'b'] }), m: PhantomData };
    for x in &a.ptr.data { unsafe { putchar(*x as i32); } }
    unsafe { putchar(a.ptr.n as i32); putchar(48 + a.ptr.data.len() as i32); }
}
