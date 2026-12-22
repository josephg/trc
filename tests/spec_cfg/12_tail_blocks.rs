// Blocks with cfg as the value of a fn: the ones that are off stand in front.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn a() -> i64 { #[cfg(off)] { nope } #[cfg(not(off))] { 1 } }
fn b() -> i64 { #[cfg(off)] { return 9; } #[cfg(off)] { return 8; } 2 }
fn c() -> i64 { #[cfg(off)] { return 9; } #[cfg(not(off))] { return 3; } #[allow(unreachable_code)] 5 }
fn d() { #[cfg(off)] { nope } #[cfg(all())] { p(4) } }
fn main() { p(a()); p(b()); p(c()); d(); }
