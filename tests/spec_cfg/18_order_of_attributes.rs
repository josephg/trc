// Several cfgs on one thing are an `and`; other attributes and docs between them.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg(all())] #[allow(dead_code)] #[cfg(any())] fn f() -> i64 { 0 }
/// Docs.
#[inline] #[cfg(all())] /** more */ #[must_use] #[cfg(not(any()))] /* c */ #[doc = "#[cfg(any())]"] fn f() -> i64 { 1 }
#[ cfg ( any ( ) ) ] fn f() -> i64 { 0 }
# [ cfg
(
    all ( not ( any ( ) ) , )
) ]
fn g() -> i64 { 2 }
#[derive(Clone)] #[cfg(any())] #[derive(Copy)] struct S;
#[derive(Clone)] #[cfg(all())] #[derive(Copy)] struct S { v: i64 }
fn main() { p(f()); p(g()); let s = S { v: 3 }; let t = s; p(s.v + t.v); }
