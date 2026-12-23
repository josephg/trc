// The ABI of a foreign fn is that of its block; one that is never called may have any types.
use std::ffi::c_void;
#[allow(dead_code, improper_ctypes)] unsafe extern "C" { fn nobody(s: *mut [c_void], n: &[u8]); fn abs(x: i32) -> i32; }
#[allow(dead_code)] unsafe extern "system" { fn labs(x: isize) -> isize; }
trait N { const N: u8; } impl N for unsafe extern "C" fn(i32) -> i32 { const N: u8 = 1; } impl N for unsafe extern "system" fn(isize) -> isize { const N: u8 = 2; } fn n<T: N>(_: T) -> u8 { T::N }
fn main() { println!("{}", unsafe { abs(-3) }); let f: unsafe extern "system" fn(isize) -> isize = labs; println!("{} {}", n(f), n(abs as unsafe extern "C" fn(i32) -> i32)); println!("{:?}", std::any::type_name::<extern "C-unwind" fn()>()); }
