// Structs and unions as arguments behind `...`, as C passes them.
use std::ffi::{c_char, c_int};
#[derive(Copy, Clone)] struct Flags { bits: c_int }
#[repr(C)] #[derive(Copy, Clone, Debug, PartialEq)] struct Two { a: i32, b: i32 }
#[repr(C)] #[derive(Copy, Clone)] struct Sixteen { a: u64, b: u64 }
#[repr(C)] #[derive(Copy, Clone)] struct Floats { a: f64, b: f64 }
#[repr(C)] #[derive(Copy, Clone)] struct Mixed { a: i64, b: f64 }
#[repr(C)] #[derive(Copy, Clone)] union Any { i: i64, p: *const c_char }
extern "C" { fn snprintf(to: *mut c_char, n: usize, f: *const c_char, ...) -> c_int; }
macro_rules! say { ($f:expr, $($a:expr),*) => { unsafe { let mut b = [0u8; 200]; let n = snprintf(b.as_mut_ptr().cast(), 200, $f.as_ptr(), $($a),*); println!("{}", std::str::from_utf8(&b[..n as usize]).unwrap()); } } }
fn main() {
    say!(c"%d %d %d", 1i32, Flags { bits: 7 }, 3i32);
    say!(c"%lx %d", Two { a: 5, b: 1 }, 9i32);
    say!(c"%lu %lu %d", Sixteen { a: 5, b: 1 << 40 }, 9i32);
    say!(c"%.1f %.1f %d %.1f", Floats { a: 1.5, b: 2.5 }, 9i32, 3.5f64);
    say!(c"%ld %.1f %d", Mixed { a: 1, b: 2.5 }, 9i32);
    say!(c"%ld %s %d", Any { i: -4 }, Any { p: c"text".as_ptr() }, 9i32);
    // More than there are registers.
    say!(c"%d %d %d %d %lu %lu %d", 1i32, 2i32, 3i32, 4i32, Sixteen { a: 5, b: 6 }, 7i32);
}
