// Casts between pointers whose length or vtable is that of a parameter, of an opaque type, or found late.
use std::fmt::Debug;
fn text() -> Box<impl Debug + ?Sized> { let x: Box<str> = "abc".into(); x }
struct Pair<T: ?Sized>(u8, T);
fn end<T: ?Sized>(x: *const Pair<T>) -> *const T { unsafe { &raw const (*x).1 } }
fn swap<T: ?Sized>(x: *const T) -> *mut T { x as *mut T }
fn wrap<T: ?Sized>(x: *const T) -> *const Pair<T> { x as *const Pair<T> }
fn address<T: ?Sized>(x: *const T) -> usize { x as *const u8 as usize }
fn from<T>(x: usize) -> *const T { x as *const T }
fn sized<T: ?Sized>(x: *const T) -> usize where T: Sized { x as usize }
fn main() {
    let a = Box::into_raw(text());
    let b = a as *const _;
    println!("{:?}", unsafe { &*b });
    let mut c = a;
    c = b as *mut _;
    println!("{:?} {}", unsafe { &*c }, a as *const () as usize == address(a));
    let p: &Pair<[u8]> = &Pair(1, [1, 2, 3]);
    println!("{:?} {}", unsafe { &*end(p) }, p.0);
    println!("{:?}", unsafe { &*swap(&[1, 2][..]) });
    let w = wrap(&[1u8, 2, 3][..]);
    println!("{}", address(w) != 0);
    println!("{:?} {}", from::<u8>(5), sized(&5u8) != 0);
    let q = 7u128 as *const u8; println!("{q:?} {}", q as u128);
    late();
}
fn late() {
    let a: *const u8 = &7;
    let b = a as *const _;
    println!("{:?}", unsafe { &*b });
    let mut c = a as *mut u8;
    println!("{}", c.is_null());
    c = b as *mut _;
    let d = c as *const _;
    let e = d as *const _;
    println!("{:?} {:?}", unsafe { &*c }, unsafe { &*e });
}
