// `p as *mut _`: what comes later says what `_` is, also that it is a slice; if nothing does, it stays what it was.
use std::{any::type_name_of_val, ptr::NonNull};
const fn dangling<T>() -> NonNull<[T]> { NonNull::<[T; 1]>::dangling() }
const C: NonNull<[i32]> = dangling();
fn len(a: *mut [i32]) -> usize { a.len() }
fn main() {
    let mut b = [3i32, 4]; let a: *mut [i32] = &mut [1, 2]; let p = &raw mut b;
    println!("{} {}", a == p as *mut _, p as *mut _ == &mut b[..] as *mut [i32]);
    println!("{}", len(p as *mut _));
    let x = p as *mut _; let y: *mut [i32] = x; println!("{} {}", y.len(), unsafe { (&*y)[1] });
    let x = p as *mut _; let y: *mut u8 = x; println!("{}", unsafe { *y });
    let x = p as *mut _; println!("{}", type_name_of_val(&x));
    let x = a as *const _; println!("{}", type_name_of_val(&x));
    println!("{} {}", C.as_ptr().len(), C.as_ptr() == NonNull::<[i32; 1]>::dangling().as_ptr() as *mut _);
}
