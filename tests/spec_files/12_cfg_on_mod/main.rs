// flags: --cfg on --cfg 'k="v"'
// A `mod x;` that is off needs no file, and a file that is there is not read; one name with two files, chosen by cfg.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg(off)] mod missing;
#[cfg(off)] mod junk;
#[cfg(off)] mod i { mod missing; fn f() { also_missing() } }
#[cfg(on)] #[path = "sys_on.rs"] mod sys;
#[cfg(not(on))] #[path = "sys_off.rs"] mod sys;
#[path = "sys_off.rs"] #[cfg(k = "w")] mod val;
#[path = "sys_on.rs"] #[cfg(k = "v")] mod val;
#[cfg_attr(on, cfg(off))] mod missing2;
#[cfg(all(on, not(off)))] mod tree;
fn main() { p(sys::n()); p(val::n()); p(tree::n()); }
