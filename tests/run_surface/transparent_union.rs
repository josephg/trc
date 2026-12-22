#![feature(transparent_unions)]
// A union with `repr(transparent)` is passed as its field.
#[repr(transparent)] union M<T: Copy> { a: (), b: T }
fn f(m: M<f64>) -> M<f64> { m }
fn main() { let x = f(M { b: 2.5 }); assert!(unsafe { x.b } == 2.5 && std::mem::size_of::<M<u16>>() == 2); let _ = M::<u8> { a: () }; }
