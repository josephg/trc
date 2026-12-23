// What the target sets. Printed only where all targets of this compiler agree or as one of the alternatives.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn one(l: &[bool]) -> i64 { let mut n = 0; for i in 0..l.len() { n += l[i] as i64; } n }
fn main() {
    p(one(&[cfg!(target_os = "macos"), cfg!(target_os = "linux"), cfg!(target_os = "wasi"), cfg!(target_os = "unknown"), cfg!(target_os = "freebsd")]));
    p(one(&[cfg!(target_arch = "aarch64"), cfg!(target_arch = "x86_64"), cfg!(target_arch = "wasm32")]));
    p(one(&[cfg!(target_pointer_width = "64"), cfg!(target_pointer_width = "32"), cfg!(target_pointer_width = "16")]));
    p(cfg!(target_endian = "little") as i64); p(cfg!(target_endian = "big") as i64); p((cfg!(unix) == cfg!(target_family = "unix")) as i64); p(cfg!(windows) as i64); p(cfg!(test) as i64); p(cfg!(debug_assertions) as i64);
    p(cfg!(target_pointer_width = "64") as i64 * 8 + cfg!(target_pointer_width = "32") as i64 * 4 - core::mem::size_of::<usize>() as i64);
    p((cfg!(panic = "unwind") != cfg!(target_arch = "wasm32") && cfg!(panic = "abort") == cfg!(target_arch = "wasm32")) as i64); p(cfg!(unwind) as i64); p(cfg!(target_has_atomic = "8") as i64); p(cfg!(target_has_atomic = "ptr") as i64); p(cfg!(proc_macro) as i64);
}
