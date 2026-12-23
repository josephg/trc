// What a null pointer points to, told by a cast alone, by what is expected behind `as *const _` or `as _`, or by something later on.
use std::{ffi::c_void, ptr::{null, null_mut}};
type A = *const c_void;
fn c(a: A, l: *const A, n: isize, k: *const u8, m: *mut [u8; 3]) -> bool { a.is_null() && l.is_null() && k.is_null() && n == 0 && m.is_null() }
fn byte(p: *const u8) -> bool { p.is_null() }
fn main() {
    println!("{}", c(null() as *const _, null() as *const _, 0, null() as *const _, null_mut() as _));
    let x = null() as *const u8; println!("{}", x.is_null());
    let n = null(); let r = byte(n as *const _); let _: *const u32 = n; println!("{r}");
}
