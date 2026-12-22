extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct T(u8); type A = T; fn f<T>(x: T) -> T { let y: A = super_t(); p(y.0 as isize); x } fn super_t() -> T { T(4) } type AA = [u8; 3]; trait D { fn d() -> isize; } impl D for [u8; 3] { fn d() -> isize { 8 } } fn main() { p(f(5u8) as isize); p(AA::d()); }
