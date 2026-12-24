// Transmutes between types with parameters whose sizes are sure.
#![allow(dead_code)]
use std::marker::PhantomData;
use std::mem::transmute;
use std::ptr::NonNull;
struct Wrap<T>(T);
#[repr(C)] struct Mark<T>(T, PhantomData<T>);
fn thin<T>(x: &T) -> usize { unsafe { transmute::<&T, usize>(x) } }
fn wide<T: ?Sized>(x: &T) -> Option<NonNull<T>> { unsafe { transmute(x) } }
fn boxed<T: ?Sized>(x: Box<T>) -> Wrap<*mut T> { unsafe { transmute(x) } }
fn back<T: ?Sized>(x: Mark<*mut T>) -> Box<T> { unsafe { transmute(x) } }
fn list<T>(x: Vec<T>) -> [usize; 3] { unsafe { transmute(x) } }
fn slices<T, U>(x: &[T]) -> &[U] { unsafe { transmute(x) } }
fn call<T>(x: fn(T) -> T) -> *const () { unsafe { transmute(x) } }
fn main() {
    let s = "four";
    println!("{} {}", unsafe { wide(s).unwrap().as_ref() }, thin(&7u8) != 0);
    let b = boxed::<[i32]>(vec![1, 2, 3].into_boxed_slice());
    println!("{:?}", back(Mark(b.0, PhantomData)));
    println!("{}", list(Vec::<u16>::new()).contains(&2));
    println!("{:?} {}", slices::<u32, i32>(&[1, !0]), call::<u8>(|x| x).is_null());
}
