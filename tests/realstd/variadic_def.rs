// edition: 2024
// Definitions of C-variadic fns: what is behind the parameters, in registers and on the stack.
use std::ffi::{c_char, c_double, c_int, c_long, CStr, VaList};
unsafe extern "C" fn sum(n: c_int, mut ap: ...) -> i64 { let mut s = 0; for _ in 0..n { s = s * 3 + unsafe { ap.next_arg::<i64>() }; } s }
unsafe extern "C" fn fsum(a: f64, n: u8, mut ap: ...) -> f64 { let mut s = a; for i in 0..n { s = s * 2.0 + if i % 2 == 0 { unsafe { ap.next_arg::<f64>() } } else { unsafe { ap.next_arg::<i32>() as f64 } }; } s }
#[repr(C)] #[derive(Debug, Clone, Copy)] struct Big { a: u64, b: [u32; 5] }
#[repr(C)] #[derive(Debug, Clone, Copy)] struct Small { a: u8, b: u16 }
unsafe extern "C" fn big(x: Big, y: Small, f: f32, mut ap: ...) -> Big { unsafe { println!("{x:?} {y:?} {f} {}", ap.next_arg::<u32>()); Big { a: ap.next_arg(), b: [ap.next_arg::<f64>() as u32; 5] } } }
unsafe extern "C" fn many(a: i32, b: i64, c: i32, d: i64, e: u8, f: u16, g: u32, h: u64, i: u8, j: u16, mut ap: ...) -> u64 { unsafe { a as u64 + b as u64 + c as u64 + d as u64 + e as u64 + f as u64 + g as u64 + h + i as u64 * 100 + j as u64 * 1000 + ap.next_arg::<u64>() * 7 + ap.next_arg::<u32>() as u64 } }
unsafe extern "C" fn text(fmt: *const c_char, mut ap: ...) {
    let copy = ap.clone();
    for c in unsafe { CStr::from_ptr(fmt) }.to_bytes() { match c { b'd' => print!("{} ", unsafe { ap.next_arg::<c_int>() }), b'l' => print!("{} ", unsafe { ap.next_arg::<c_long>() }), b'f' => print!("{:?} ", unsafe { ap.next_arg::<c_double>() }), _ => print!("{:?} ", unsafe { CStr::from_ptr(ap.next_arg()) }) } }
    println!(); unsafe { by_val(copy) };
}
unsafe fn by_val(mut ap: VaList<'_>) { println!("first again: {}", unsafe { ap.next_arg::<c_int>() }); by_ref(&mut ap); by_ref(&mut ap); }
unsafe fn by_ref(ap: &mut VaList) { println!("{:?}", unsafe { ap.next_arg::<f64>() }) }
// Our libc for WASI has no `vsnprintf`.
#[cfg(target_family = "wasm")] unsafe extern "C" fn my_printf(_: *const c_char, mut ap: ...) -> c_int { unsafe { ap.next_arg() } }
#[cfg(not(target_family = "wasm"))] unsafe extern "C" { fn vsnprintf(to: *mut c_char, n: usize, fmt: *const c_char, ap: VaList) -> c_int; }
#[cfg(not(target_family = "wasm"))] unsafe extern "C" fn my_printf(fmt: *const c_char, ap: ...) -> c_int { let mut b = [0u8; 200]; let n = unsafe { vsnprintf(b.as_mut_ptr() as *mut c_char, 200, fmt, ap) }; println!("[{}]", std::str::from_utf8(&b[..n as usize]).unwrap()); n }
unsafe extern "C" fn nothing(_: ...) -> u8 { 7 }
unsafe extern "C-unwind" fn only(mut ap: ...) -> *const u8 { unsafe { ap.next_arg() } }
unsafe extern "C" fn takes(x: c_int, mut a: VaList, mut b: ...) -> (i32, i32) { unsafe { (a.next_arg::<i32>() + x, b.next_arg()) } }
unsafe extern "C" fn gives(ap: ...) -> (i32, i32) { unsafe { takes(1, ap, 2, 3) } }
trait Tr: Sized { fn get(&self) -> i32; unsafe extern "C" fn new_(mut ap: ...) -> i32 { unsafe { ap.next_arg() } } unsafe extern "C" fn me(&self, mut ap: ...) -> i32 { self.get() + unsafe { ap.next_arg::<i32>() } } unsafe extern "C" fn own(self, k: i32, mut ap: ...) -> i32 { self.get() * k + unsafe { ap.next_arg::<i32>() } } }
struct S(i32); impl Tr for S { fn get(&self) -> i32 { self.0 } }
struct W<T>(T); impl<T: Clone + Into<i32>> Tr for W<T> { fn get(&self) -> i32 { self.0.clone().into() } unsafe extern "C" fn new_(mut ap: ...) -> i32 { unsafe { -ap.next_arg::<i32>() } } }
impl S { unsafe extern "C" fn mth(&mut self, mut ap: ...) { self.0 = unsafe { ap.next_arg() }; } }
unsafe fn through<T: Tr>(t: T) -> i32 { unsafe { T::new_(5) * 100 + t.me(1, 2, 3) + t.own(2, 9) } }
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
unsafe extern "C" fn early(n: u8, mut ap: ...) -> i32 { let _d = D(n); if n == 0 { return 0; } let f = move || unsafe { ap.next_arg::<i32>() }; let mut f = f; f() }
fn main() { unsafe {
    println!("{} {}", sum(0), sum(12, 1i64, 2i64, 3i64, 4i64, 5i64, 6i64, 7i64, 8i64, 9i64, 10i64, 11i64, 12i64));
    println!("{}", fsum(1.0, 13, 1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5, 5.5, 6, 6.5, 7, 7.5));
    println!("{}", fsum(0.0, 21, 1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5, 5.5, 6, 6.5, 7, 7.5, 1, 1.0, 2, 2.0, 3, 3.0, 4, 4.0));
    println!("{:?}", big(Big { a: 1, b: [2; 5] }, Small { a: 3, b: 4 }, 0.5, 9u32, 10u64, 11.0f64));
    println!("{}", many(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11u64, 12u32));
    text(c"dfflds".as_ptr(), 1 as c_int, 2.5f64, 3.5f64, 4 as c_long, 5 as c_int, c"six".as_ptr());
    println!("{}", my_printf(c"%d %s %.2f %c %ld %d %d %d %.1f".as_ptr(), 1 as c_int, c"two".as_ptr(), 3.0f64, b'4' as c_int, 5 as c_long, 6 as c_int, 7 as c_int, 8 as c_int, 9.0f64));
    println!("{} {}", nothing(), nothing(1, 2.0));
    let x = 77u8; println!("{} {:?}", *only(&x as *const u8), gives(4));
    println!("{} {}", through(S(3)), through(W(4i8)));
    let mut s = S(1); s.mth(8); println!("{}", s.0);
    let p: unsafe extern "C" fn(i32, ...) -> i64 = sum; println!("{}", p(2, 5i64, 6i64));
    type M<T> = unsafe extern "C" fn(T, ...) -> i32; println!("{} {}", (S::me as M<&S>)(&S(4), 5), (<W<i16> as Tr>::me as M<_>)(&W(6i16), 7));
    println!("{} {}", early(0), early(1, 42));
} }
