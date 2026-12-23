// Pointers to variadic C fns: called from variables, fields, references and generic code, with arguments in registers, on the stack, and of both sorts.
use std::ffi::{c_char, c_double, c_int};
extern "C" { fn snprintf(s: *mut c_char, n: usize, f: *const c_char, ...) -> c_int; fn sprintf(s: *mut c_char, f: *const c_char, ...) -> c_int; fn puts(s: *const u8) -> c_int; fn abs(x: c_int) -> c_int; }
type P = unsafe extern "C" fn(*mut c_char, usize, *const c_char, ...) -> c_int;
#[derive(Clone, Copy)] struct H { a: u8, f: P, g: Option<unsafe extern "C" fn(*mut c_char, *const c_char, ...) -> c_int> }
fn f(s: &str) -> *const c_char { s.as_bytes().as_ptr() as *const c_char }
#[inline(never)] fn by(p: P, b: &mut [u8; 100], i: i32) -> i32 { unsafe { p(b.as_mut_ptr() as *mut c_char, 100, f("%d %s %.2f %lld %c\0"), i, f("abc\0"), 1.5f64, i as i64 * 10_000_000_000, 'x' as c_int) } }
fn many(p: &P, b: &mut [u8; 100]) -> i32 { unsafe { (*p)(b.as_mut_ptr() as *mut c_char, 100, f("%d %d %d %d %d %d %d %d %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f\0"), 1, 2, 3, 4, 5, 6, 7, 8, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.5f64 as c_double) } }
fn gen<T: Copy>(h: &H, b: &mut [u8; 100], x: T, k: fn(T) -> u64) -> i32 { unsafe { (h.f)(b.as_mut_ptr() as *mut c_char, 100, f("%llu %u\0"), k(x), h.a as u32) } }
fn show(b: &[u8; 100]) { unsafe { puts(b.as_ptr()); } }
fn main() {
    let mut b = [0u8; 100];
    let p: P = snprintf;
    assert!(by(p, &mut b, -7) == 26); show(&b);
    by(snprintf, &mut b, 3); show(&b);
    many(&p, &mut b); show(&b);
    let h = H { a: 200, f: p, g: Some(sprintf) };
    gen(&h, &mut b, 'a', |c| c as u64); show(&b);
    gen(&h, &mut b, 5u8, |c| c as u64 + 1); show(&b);
    let n = unsafe { h.g.unwrap()(b.as_mut_ptr() as *mut c_char, f("no more\0")) }; assert!(n == 7); show(&b);
    // Arms of different fns, one of them not variadic.
    let q = if b[0] == b'n' { snprintf } else { p }; assert!(q as usize == p as usize && q == p);
    let r: unsafe extern "C" fn(c_int) -> c_int = abs; assert!(unsafe { r(-3) } == 3);
    let l: [P; 2] = [snprintf, p]; unsafe { for (i, x) in l.iter().enumerate() { x(b.as_mut_ptr() as *mut c_char, 100, f("%d%%\0"), i as c_int); show(&b); } }
}
