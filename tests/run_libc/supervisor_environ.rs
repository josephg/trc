// The environment and a static of our own through `extern`, and imports nothing calls.
extern "C" { static environ: *const *const u8; #[link_name = "shared_value"] static mut SV: [i32; 3]; fn putchar(c: i32) -> i32; fn no_such_function_anywhere(x: i32) -> i32; static no_such_static: i32; }
#[no_mangle] pub static mut shared_value: [i32; 3] = [5, 6, 7];
fn never() -> i32 { unsafe { no_such_function_anywhere(no_such_static) } }
static mut T: *const [i32; 3] = &raw const SV;
fn pc(c: u8) { unsafe { putchar(c as i32); } } fn out(n: i32) { if n > 9 { out(n / 10); } pc(b'0' + (n % 10) as u8); }
fn main() { unsafe { SV[1] += 40; out(shared_value[1]); pc(b' '); out((*T)[1]); pc(b' '); shared_value[2] = 9; out(SV[2]); pc(b' '); let e = environ; out(!e.is_null() as i32); let first = *e; out((first.is_null() || *first != b'=') as i32); let f: fn() -> i32 = main2; out(f()); pc(b'\n'); } }
fn main2() -> i32 { 3 }
